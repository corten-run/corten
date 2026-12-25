//! Postgres: per-feed sequence numbers, the outbox, idempotency keys and the relay lease. A write
//! changes the app's rows, takes the feed's next sequence number and stores the patch in the
//! outbox in one transaction, so a patch exists if and only if its change committed.

use std::{collections::HashMap, time::Duration};

use corten::feed::{Change, Row};
use serde::Serialize;
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, Transaction};

use crate::{check_key, now_ms, Error, Source};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS corten_feeds (
    key text PRIMARY KEY,
    generation text NOT NULL,
    seq bigint NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS corten_outbox (
    id bigserial PRIMARY KEY,
    feed text NOT NULL,
    generation text NOT NULL,
    seq bigint NOT NULL,
    body text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    published_at timestamptz,
    UNIQUE (feed, seq)
);
CREATE INDEX IF NOT EXISTS corten_outbox_pending ON corten_outbox (id) WHERE published_at IS NULL;
CREATE TABLE IF NOT EXISTS corten_idempotency (
    key text PRIMARY KEY,
    feed text NOT NULL,
    seq bigint,
    committed_at bigint,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE IF NOT EXISTS corten_relay_lease (
    id int PRIMARY KEY CHECK (id = 1),
    holder text,
    holder_pid int,
    expires_at timestamptz NOT NULL DEFAULT '-infinity'
);
INSERT INTO corten_relay_lease (id) VALUES (1) ON CONFLICT DO NOTHING;
-- Wakes the relay. Notifications are delivered at commit, once per transaction.
CREATE OR REPLACE FUNCTION corten_outbox_notify() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('corten_outbox', '');
    RETURN NULL;
END $$;
CREATE OR REPLACE TRIGGER corten_outbox_notify AFTER INSERT ON corten_outbox
    FOR EACH STATEMENT EXECUTE FUNCTION corten_outbox_notify();
";

/// Creates the cluster's tables. Safe to run from every instance at once.
pub async fn migrate(pool: &PgPool) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('corten-cluster-migrate'))").execute(&mut *tx).await?;
    sqlx::raw_sql(SCHEMA).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Creates feed `key` if it does not exist, inside the caller's transaction (so it can insert the
/// feed's first rows in the same commit). Returns true when it was created. A key that breaks
/// Corten's subject rules is [`InvalidFeedKey`](crate::InvalidFeedKey), refused before any SQL, so
/// the transaction stays usable.
pub async fn create_feed(conn: &mut PgConnection, key: &str) -> Result<bool, Error> {
    check_key(key)?;
    // The generation becomes the epoch in client cursors: ASCII letters, digits, '.' and '_'.
    let generation = format!("{:x}", now_ms());
    let created = sqlx::query("INSERT INTO corten_feeds (key, generation) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(key)
        .bind(generation)
        .execute(conn)
        .await?
        .rows_affected();
    Ok(created == 1)
}

/// A feed as of one consistent read: generation, sequence, rows, and the patches that led up to
/// them (oldest first, at most `recent`) for the replay log.
pub(crate) struct Loaded<T> {
    pub generation: String,
    pub seq: u64,
    pub rows: Vec<T>,
    pub recent: Vec<String>,
}

pub(crate) async fn load<S: Source>(
    pool: &PgPool,
    source: &S,
    key: &str,
    recent: usize,
) -> Result<Option<Loaded<S::Row>>, Error> {
    let mut tx = pool.begin().await?;
    // One snapshot for every read: the sequence, the rows and the recent patches agree.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await?;
    let feed: Option<(String, i64)> =
        sqlx::query_as("SELECT generation, seq FROM corten_feeds WHERE key = $1").bind(key).fetch_optional(&mut *tx).await?;
    let Some((generation, seq)) = feed else { return Ok(None) };
    let rows = source.rows(&mut tx, key).await?;
    let recent: Vec<String> =
        sqlx::query_scalar("SELECT body FROM corten_outbox WHERE feed = $1 AND generation = $2 AND seq > $3 ORDER BY seq")
            .bind(key)
            .bind(&generation)
            .bind(seq - recent as i64)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Some(Loaded { generation, seq: seq as u64, rows, recent }))
}

/// The feed's last committed sequence number, `None` for an unknown feed.
pub async fn seq(pool: &PgPool, key: &str) -> Result<Option<u64>, Error> {
    let seq: Option<i64> =
        sqlx::query_scalar("SELECT seq FROM corten_feeds WHERE key = $1").bind(key).fetch_optional(pool).await?;
    Ok(seq.map(|s| s as u64))
}

/// What a committed write produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Written {
    /// The patch's sequence number; `None` when the write changed no rows.
    pub seq: Option<u64>,
    /// When the commit returned (or, for a replay, when the original did), Unix ms.
    pub committed_at: u64,
    /// True when the idempotency key had already committed: nothing was written this time.
    pub replayed: bool,
}

/// The result of [`begin`].
pub enum Begin {
    /// Make the change with [`Write::conn`], then [`Write::commit`].
    New(Write),
    /// This idempotency key already committed; here is what it wrote. Answer as if it just did.
    Done(Written),
}

/// Starts a write to feed `key`. With an idempotency key (from the client, one per user intent),
/// a retry that races the original waits for it, and while the store keeps the key (until
/// [`prune`] drops it) a retry of a write that already committed gets [`Begin::Done`] instead of
/// writing twice. An idempotency key is unique across the whole cluster store, not per feed: while
/// it is kept, one already used for a write to another feed is
/// [`IdempotencyKeyReused`](crate::IdempotencyKeyReused) and nothing is written. A feed key that breaks Corten's subject rules is
/// [`InvalidFeedKey`](crate::InvalidFeedKey), refused before a transaction starts.
pub async fn begin(pool: &PgPool, key: &str, idempotency_key: Option<&str>) -> Result<Begin, Error> {
    check_key(key)?;
    let mut tx = pool.begin().await?;
    if let Some(idem) = idempotency_key {
        // A concurrent insert of the same key blocks here until the other transaction ends.
        let inserted = sqlx::query("INSERT INTO corten_idempotency (key, feed) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(idem)
            .bind(key)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if inserted == 0 {
            let (feed, seq, committed_at): (String, Option<i64>, Option<i64>) =
                sqlx::query_as("SELECT feed, seq, committed_at FROM corten_idempotency WHERE key = $1")
                    .bind(idem)
                    .fetch_one(&mut *tx)
                    .await?;
            tx.rollback().await?;
            if feed != key {
                return Err(crate::IdempotencyKeyReused.into());
            }
            let written = Written { seq: seq.map(|s| s as u64), committed_at: committed_at.unwrap_or(0) as u64, replayed: true };
            return Ok(Begin::Done(written));
        }
    }
    Ok(Begin::New(Write { tx, feed: key.to_string(), idempotency_key: idempotency_key.map(str::to_string) }))
}

/// An open write transaction for one feed.
pub struct Write {
    tx: Transaction<'static, Postgres>,
    feed: String,
    idempotency_key: Option<String>,
}

impl Write {
    /// The transaction, for the app's own statements. Lock rows in a fixed order (by id) so
    /// concurrent writers cannot deadlock.
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// Appends `changes` as the feed's next patch (when there are any) and commits. Taking the
    /// sequence number is the last statement: it locks the feed row until commit, so a feed's
    /// patches commit in sequence order, and the lock is held only for that statement and the
    /// commit.
    /// If an upsert's key differs from its row's id, rolls back without appending a patch.
    pub async fn commit<T: Row>(mut self, changes: &[Change<'_, T>]) -> Result<Written, Error> {
        if changes.iter().any(|change| matches!(change, Change::Upsert { id, value } if *id != value.id())) {
            self.tx.rollback().await?;
            return Err("a feed upsert key must match its row id".into());
        }
        let seq = if changes.is_empty() { None } else { Some(append(&mut self.tx, &self.feed, encode_changes(changes)?).await?) };
        let committed_at = now_ms();
        if let Some(idem) = &self.idempotency_key {
            sqlx::query("UPDATE corten_idempotency SET seq = $2, committed_at = $3 WHERE key = $1")
                .bind(idem)
                .bind(seq.map(|s| s as i64))
                .bind(committed_at as i64)
                .execute(&mut *self.tx)
                .await?;
        }
        self.tx.commit().await?;
        Ok(Written { seq, committed_at: now_ms(), replayed: false })
    }
}

// Keep the generic serializer separate from the async transaction; inlining it into commit
// made the ordinary multi-row path take more instructions.
#[inline(never)]
fn encode_changes<T: Row>(changes: &[Change<'_, T>]) -> Result<String, serde_json::Error> {
    serde_json::to_string(changes)
}

/// Takes the feed's next sequence number and stores the patch in the outbox. The body is
/// `corten::feed::patch_json`'s exact shape with the sequence filled in by Postgres.
async fn append(conn: &mut PgConnection, feed: &str, changes: String) -> Result<u64, Error> {
    let seq: Option<i64> = sqlx::query_scalar(
        "WITH next AS (UPDATE corten_feeds SET seq = seq + 1 WHERE key = $1 RETURNING seq, generation),
              saved AS (
                INSERT INTO corten_outbox (feed, generation, seq, body)
                SELECT $1, generation, seq, '{\"seq\":' || seq || ',\"changes\":' || $2 || '}' FROM next
                RETURNING seq)
         SELECT seq FROM saved",
    )
    .bind(feed)
    .bind(changes)
    .fetch_optional(conn)
    .await?;
    seq.map(|s| s as u64).ok_or_else(|| format!("no feed named {feed}; create it with create_feed").into())
}

/// Pending outbox rows, oldest first.
pub(crate) struct Pending {
    pub id: i64,
    pub feed: String,
    pub generation: String,
    pub seq: i64,
    pub body: String,
}

pub(crate) async fn pending(db: impl PgExecutor<'_>, limit: i64) -> Result<Vec<Pending>, Error> {
    let rows: Vec<(i64, String, String, i64, String)> = sqlx::query_as(
        "SELECT id, feed, generation, seq, body FROM corten_outbox WHERE published_at IS NULL ORDER BY id LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id, feed, generation, seq, body)| Pending { id, feed, generation, seq, body }).collect())
}

const MARK_PUBLISHED: &str = "UPDATE corten_outbox SET published_at = clock_timestamp()
          WHERE id = ANY($1) AND published_at IS NULL";

/// Marks acknowledged patches done. True if any were still pending.
pub(crate) async fn mark_published(db: impl PgExecutor<'_>, ids: &[i64]) -> Result<bool, Error> {
    let updated = sqlx::query(MARK_PUBLISHED).bind(ids).execute(db).await?.rows_affected();
    Ok(updated != 0)
}

/// Marks a batch with exceptional rows done, returning their IDs for one-time diagnostics.
pub(crate) async fn mark_published_returning(db: impl PgExecutor<'_>, ids: &[i64]) -> Result<Vec<i64>, Error> {
    let sql = format!("{MARK_PUBLISHED} RETURNING id");
    Ok(sqlx::query_scalar(&sql).bind(ids).fetch_all(db).await?)
}

/// What a relay's last release left in the lease row, to tell whether anything happened since.
pub(crate) struct Released {
    term: String,
    /// The release's `expires_at`, in seconds since 1970.
    at: f64,
}

/// Takes the relay lease on `conn` (a dedicated connection) and returns the term to send under
/// ([`crate::term`]), or `None` while another holds it. The lease is free when it expired or when
/// the connection that holds it is gone, so a crashed relay is replaced as soon as Postgres
/// notices, and a frozen one (connection open, process stalled) after `lease`.
///
/// The term is a new random one, unless the row is still as this relay's last release left it.
/// Then the relay keeps its term, so its retries keep their message ids. Whatever it published
/// was committed before that release, so a database that has the release has those rows too: after
/// a failover that lost a commit, or a restore, the term is new and no id is used for two rows.
///
/// The statement that takes the row also takes the term's lock, on the same server connection, and
/// never waits for it. An error means that another session has it: the row is given up again.
pub(crate) async fn lease(
    conn: &mut PgConnection,
    holder: &str,
    lease: Duration,
    last: Option<&Released>,
) -> Result<Option<String>, Error> {
    let taken: Option<(String, bool)> = sqlx::query_as(&format!(
        "WITH taken AS (UPDATE corten_relay_lease
            SET holder = $1 || '#' || CASE
                    WHEN holder = $1 || '#' || $3 AND holder_pid IS NULL AND extract(epoch FROM expires_at)::float8 = $4
                    THEN $3 ELSE left(replace(gen_random_uuid()::text, '-', ''), 16) END,
                holder_pid = pg_backend_pid(), expires_at = clock_timestamp() + make_interval(secs => $2)
          WHERE id = 1 AND (
                holder_pid = pg_backend_pid()
             OR expires_at < clock_timestamp()
             OR NOT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = corten_relay_lease.holder_pid))
          RETURNING right(holder, 16) AS term)
         SELECT term, pg_try_advisory_lock({}) FROM taken",
        TERM_LOCK.replace("$1", "('x' || term)::bit(64)")
    ))
    .bind(holder)
    .bind(lease.as_secs_f64())
    .bind(last.map(|last| &*last.term))
    .bind(last.map(|last| last.at))
    .fetch_optional(&mut *conn)
    .await?;
    match taken {
        Some((term, false)) => {
            // If this fails too, the row expires as a crashed relay's does.
            let _ = tokio::time::timeout(lease, release(conn, &term)).await;
            Err("another session holds the lock of this relay's term".into())
        }
        taken => Ok(taken.map(|(term, _)| term)),
    }
}

/// The advisory lock of a term: the term and the lease table's OID, because a schema can be copied
/// inside one database.
const TERM_LOCK: &str = "$1::bigint # 'corten_relay_lease'::regclass::oid::bigint";

/// A term as a number; `None` when it is not one that [`lease`] made.
fn term_number(term: &str) -> Option<i64> {
    let digits = term.len() == 16 && term.bytes().all(|b| b.is_ascii_hexdigit());
    u64::from_str_radix(term, 16).ok().filter(|_| digits).map(|n| n as i64)
}

/// Whether a relay connected to this database holds `term`. The exclusive lock is the relay's;
/// followers ask with a shared one, which ends with the statement, so they do not see each other.
pub(crate) async fn holds(pool: &PgPool, term: &str) -> Result<bool, Error> {
    let Some(term) = term_number(term) else { return Ok(false) };
    let free: bool =
        sqlx::query_scalar(&format!("SELECT pg_try_advisory_xact_lock_shared({TERM_LOCK})")).bind(term).fetch_one(pool).await?;
    Ok(!free)
}

/// Renews the lease `conn` holds under `term`. False when another has taken it.
pub(crate) async fn renew(conn: &mut PgConnection, term: &str, lease: Duration) -> Result<bool, Error> {
    let renewed = sqlx::query(
        "UPDATE corten_relay_lease SET expires_at = clock_timestamp() + make_interval(secs => $2)
          WHERE id = 1 AND holder_pid = pg_backend_pid() AND right(holder, 17) = '#' || $1",
    )
    .bind(term)
    .bind(lease.as_secs_f64())
    .execute(conn)
    .await?
    .rows_affected();
    Ok(renewed == 1)
}

/// Releases the lease if it is held under `term`, so a clean shutdown hands over at once. `None`
/// when it was not, or when this session did not have the term's lock: behind a pooler that shares
/// server connections the lock can stay on another one, and the term cannot be taken again.
pub(crate) async fn release(conn: &mut PgConnection, term: &str) -> Result<Option<Released>, Error> {
    let at: Option<f64> = sqlx::query_scalar(
        "UPDATE corten_relay_lease SET expires_at = clock_timestamp(), holder_pid = NULL
          WHERE id = 1 AND right(holder, 17) = '#' || $1
          RETURNING extract(epoch FROM expires_at)::float8",
    )
    .bind(term)
    .fetch_optional(&mut *conn)
    .await?;
    let unlocked: bool =
        sqlx::query_scalar(&format!("SELECT pg_advisory_unlock({TERM_LOCK})")).bind(term_number(term)).fetch_one(conn).await?;
    Ok(at.filter(|_| unlocked).map(|at| Released { term: term.into(), at }))
}

/// The lease while a relay of 0.7.0 or older holds it: such a relay writes its name without a term.
#[derive(Debug)]
pub(crate) struct Unmarked {
    pub holder: String,
    pub pid: i32,
    /// When the lease expires, in seconds since 1970, and how long that is from now.
    pub expires: f64,
    pub left: Duration,
}

pub(crate) async fn unmarked(pool: &PgPool) -> Result<Option<Unmarked>, Error> {
    let lease: Option<(String, i32, f64, f64)> = sqlx::query_as(
        "SELECT coalesce(holder, ''), holder_pid, extract(epoch FROM expires_at)::float8,
                extract(epoch FROM expires_at - now())::float8
           FROM corten_relay_lease WHERE holder_pid IS NOT NULL AND expires_at > now()",
    )
    .fetch_optional(pool)
    .await?;
    Ok(lease.filter(|(holder, ..)| holder.rsplit_once('#').and_then(|(_, term)| term_number(term)).is_none()).map(
        |(holder, pid, expires, left)| Unmarked {
            holder,
            pid,
            expires,
            left: Duration::try_from_secs_f64(left).unwrap_or_default(),
        },
    ))
}

/// The generation and last committed sequence of each of `keys` that exists.
pub(crate) async fn positions(pool: &PgPool, keys: &[String]) -> Result<HashMap<String, (String, u64)>, Error> {
    let rows: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT key, generation, seq FROM corten_feeds WHERE key = ANY($1)").bind(keys).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(key, generation, seq)| (key, (generation, seq as u64))).collect())
}

/// Deletes done outbox rows and idempotency keys older than `age`. Keeps every feed's last
/// `keep` patches, which a freshly started instance loads into its replay log.
pub async fn prune(pool: &PgPool, age: Duration, keep: u64) -> Result<u64, Error> {
    let secs = age.as_secs_f64();
    let outbox = sqlx::query(
        "DELETE FROM corten_outbox o USING corten_feeds f
          WHERE o.feed = f.key AND o.published_at IS NOT NULL
            AND o.created_at < clock_timestamp() - make_interval(secs => $1)
            AND (o.generation <> f.generation OR o.seq <= f.seq - $2)",
    )
    .bind(secs)
    .bind(keep as i64)
    .execute(pool)
    .await?
    .rows_affected();
    let keys = sqlx::query("DELETE FROM corten_idempotency WHERE created_at < clock_timestamp() - make_interval(secs => $1)")
        .bind(secs)
        .execute(pool)
        .await?
        .rows_affected();
    Ok(outbox + keys)
}
