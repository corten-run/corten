//! The server side of a live feed: a keyed set of rows with a snapshot and an ordered patch stream.
//!
//! Pages stay server-rendered. When rows on a page change live (a seller grid), the server keeps
//! the rows in a [`Feed`], writes go through [`Feed::write`], and every write becomes one
//! numbered patch. Two routes per feed:
//!
//! | Route | Response |
//! |---|---|
//! | `GET {url}` | [`Feed::snapshot`]: `{"epoch":"e","seq":N,"rows":[...]}` (compressible JSON) |
//! | `GET {url}/live?since=e-N` | [`Feed::live`]: server-sent events after `N` |
//!
//! Events on the live stream (types in `corten-protocol`):
//!
//! ```text
//! event: patch   id: e-N   data: {"seq":N,"changes":[{"op":"upsert","id":"a","value":{...}},{"op":"remove","id":"b"}]}
//! event: sync    data: {"reason":"cursor-expired"|"replay-backpressure"}   (then the stream ends)
//! ```
//!
//! `sync` tells the client to fetch a new snapshot: its cursor is from another server process
//! (`epoch`), older than the replay buffer, or the client fell too far behind. The browser
//! client is `subscribe()` in `corten.js` and the Rust client is `corten_protocol::Replica`;
//! both also resync when they see a gap in `seq`. The wire types live in `corten-protocol`,
//! which has no server dependencies, so native apps and agents share them.
//!
//! A feed either owns its rows ([`Feed::new`] + [`Feed::write`], one process) or follows a log
//! written elsewhere ([`Feed::follow`] + [`Feed::apply`]): every server instance applies the same
//! numbered patches, and the epoch is a generation stored with the data instead of a process id,
//! so a cursor from one instance resumes on another. A follower that loads its rows after other
//! instances served the feed calls [`Feed::backfill`] with the log's recent patches, so clients
//! that move to it (their instance died) resume instead of loading a new snapshot.
//!
//! Authorization is the route's job: check that the user may read the feed before calling
//! [`Feed::snapshot`] or [`Feed::live`]. A cursor only positions a client inside a feed it was
//! already allowed to read, so cursors need no signature. Cap open streams per user with a
//! [`Limiter`] and [`Feed::live_with`]. A page that follows several feeds opens one stream per
//! feed; over HTTP/2 those share one connection.

#![forbid(unsafe_code)]

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    convert::Infallible,
    future::{poll_fn, Future},
    marker::PhantomData,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    task::{Context, Poll, Waker},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use corten_protocol::{apply_ops, check_seq, Op, Patch, SnapshotRef};
pub use corten_protocol::{patch_json, Applied, ApplyError, Change, Cursor, Row, SyncReason};
use futures_util::{stream, Stream, StreamExt};
use http::{header, request::Parts, HeaderName, HeaderValue, Response};
use http_body::{Frame, SizeHint};
use serde::{de::DeserializeOwned, Deserialize};
use tokio::{
    sync::{
        broadcast::{
            self,
            error::{RecvError, TryRecvError},
        },
        futures::Notified,
        Notify,
    },
    time::{sleep_until, Instant, Sleep},
};

/// Patches kept for clients that reconnect or subscribe right after a snapshot...
pub const REPLAY: usize = 1_024;
/// ...and at most this many bytes of them, so memory stays bounded at any write rate.
pub const REPLAY_BYTES: usize = 8 << 20;
/// Patches a live client may fall behind before it is told to resync. The broadcast ring holds
/// this many batches, so it also bounds per-feed memory.
pub const BACKLOG: usize = 1_024;
/// A comment line goes out after this long without a patch, so proxies keep the stream open.
const KEEP_ALIVE: Duration = Duration::from_secs(15);
/// Most patches sent in one chunk to a client that is behind.
const COALESCE: usize = 64;
/// First bytes of every live stream: `EventSource` reconnects after 1 s instead of its default.
const OPEN: &[u8] = b"retry: 1000\n\n";
/// How far a cursor may be ahead of this feed. Followers apply the same log a few milliseconds
/// apart, so a client whose snapshot came from one instance can open its stream on another that
/// has not caught up yet; the stream waits for it instead of forcing a resync.
pub const AHEAD: u64 = 1_024;

/// Set by [`drain`], which then wakes every live stream in the process through [`DRAIN`].
static DRAINING: AtomicBool = AtomicBool::new(false);
static DRAIN: Notify = Notify::const_new();

/// Ends every live stream in this process and refuses new ones (they end at once). Call it when
/// the server starts shutting down: open streams would otherwise keep their connections, and a
/// graceful shutdown, alive forever. Clients reconnect with their cursor and resume on another
/// instance (or this one, after a restart) without a snapshot.
pub fn drain() {
    tracing::info!(target: "corten::feed", "ending live streams for shutdown");
    DRAINING.store(true, Ordering::Release);
    DRAIN.notify_waiters();
}

/// A keyed set of rows with numbered patches. Cheap to clone; clones share the rows.
pub struct Feed<T: Row> {
    inner: Arc<Inner<T>>,
}

impl<T: Row> Clone for Feed<T> {
    fn clone(&self) -> Self {
        Feed { inner: self.inner.clone() }
    }
}

struct Inner<T> {
    /// Identifies this process's sequence, so a cursor from before a restart is rejected.
    epoch: String,
    state: Mutex<State<T>>,
    tx: broadcast::Sender<Arc<Batch>>,
}

struct State<T> {
    seq: u64,
    // Keep the touched keys until commit, including on a panic during an existing unwind
    // that does not poison the mutex.
    write_keys: Option<Vec<String>>,
    rows: BTreeMap<String, T>,
    log: VecDeque<Arc<Batch>>,
    log_bytes: usize,
    snapshot: Cached,
}

/// The last snapshot's body, kept until the rows or `seq` change. `version` counts the changes,
/// so a body serialized while a write happened is not kept.
#[derive(Default)]
struct Cached {
    version: u64,
    body: Option<Bytes>,
}

impl Cached {
    fn stale(&mut self) {
        self.version += 1;
        self.body = None;
    }
}

/// One write, encoded once as a complete SSE frame. Every subscriber sends the same bytes.
/// `ends` marks a reset: the frame is a `sync` event and the stream closes after it.
struct Batch {
    seq: u64,
    frame: Bytes,
    ends: bool,
}

fn check_patch_row_ids<T: Row>(patch: &Patch<T>) -> Result<(), ApplyError> {
    if patch.changes.iter().any(|op| matches!(op, Op::Upsert { id, value } if id != value.id())) {
        return Err(ApplyError::RowIdMismatch);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum RetainedOp<'a, T> {
    Upsert {
        #[serde(borrow)]
        id: Cow<'a, str>,
        value: T,
    },
    Remove {
        #[serde(borrow, rename = "id")]
        _id: Cow<'a, str>,
    },
}

#[derive(Deserialize)]
struct RetainedPatch<'a, T> {
    seq: u64,
    #[serde(borrow)]
    changes: Vec<RetainedOp<'a, T>>,
}

fn retained_seq<T: Row + DeserializeOwned>(json: &str) -> Result<u64, ApplyError> {
    if json.contains('\n') || json.contains('\r') {
        return Err(ApplyError::Invalid("patch JSON must be one line".into()));
    }
    // Backfill keeps the original JSON, not these temporary operation keys. Deserialize all
    // the changes and trailing input before calling the app's row accessor.
    let patch: RetainedPatch<'_, T> = serde_json::from_str(json).map_err(|e| ApplyError::Invalid(e.to_string()))?;
    if patch.changes.iter().any(|op| matches!(op, RetainedOp::Upsert { id, value } if id != value.id())) {
        return Err(ApplyError::RowIdMismatch);
    }
    Ok(patch.seq)
}

impl<T: Row> Feed<T> {
    pub fn new(rows: impl IntoIterator<Item = T>) -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        Self::follow(format!("{:x}", nanos as u64), 0, rows)
    }

    /// A feed that mirrors a log kept elsewhere: `rows` as of `seq`, and `generation` naming the
    /// log. Every instance that follows the same log with the same generation accepts the same
    /// cursors. Changes arrive through [`Feed::apply`].
    ///
    /// A generation is one or more ASCII letters, digits, `.` and `_` (`deploy.3`, a hex time):
    /// it is the cursor's epoch, which a client writes into a URL (`?since=`) and the server into
    /// each event's `id:` line, so it holds nothing an encoder escapes, no `-` (the cursor's
    /// separator) and no line break.
    ///
    /// # Panics
    ///
    /// When `generation` is empty or holds anything else, at the line that set it rather than as a
    /// feed that never goes live.
    pub fn follow(generation: impl Into<String>, seq: u64, rows: impl IntoIterator<Item = T>) -> Self {
        let epoch = generation.into();
        assert!(
            !epoch.is_empty() && epoch.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_'),
            "a feed generation is ASCII letters, digits, '.' and '_', not {epoch:?}"
        );
        let rows = rows.into_iter().map(|r| (r.id().to_string(), r)).collect();
        let (tx, _) = broadcast::channel(BACKLOG);
        let state = State { seq, write_keys: None, rows, log: VecDeque::new(), log_bytes: 0, snapshot: Cached::default() };
        Feed { inner: Arc::new(Inner { epoch, state: Mutex::new(state), tx }) }
    }

    /// The generation (the `epoch` in cursors).
    pub fn generation(&self) -> &str {
        &self.inner.epoch
    }

    fn lock(&self) -> MutexGuard<'_, State<T>> {
        match self.inner.state.lock() {
            Ok(state) if state.write_keys.is_none() => state,
            Ok(state) => self.recover_state(state),
            Err(error) => self.recover_state(error.into_inner()),
        }
    }

    #[cold]
    fn recover_state<'a>(&self, mut state: MutexGuard<'a, State<T>>) -> MutexGuard<'a, State<T>> {
        // An interrupted write can leave changed rows behind. Without a write marker,
        // recovering a poisoned lock does not need to call Row::id.
        let ids_agree = state
            .write_keys
            .as_ref()
            .is_none_or(|keys| keys.iter().all(|id| state.rows.get(id).is_none_or(|row| id == row.id())));
        assert!(ids_agree, "a feed with a changed row id must be reset");
        state.write_keys = None;
        self.inner.state.clear_poison();
        state
    }

    /// Reads the current rows (for server-rendering the first page, for example).
    ///
    /// The rows and [`Feed::seq`] are separate reads, and a write can land between them. To tell
    /// whether the rows have reached a given write, read `seq` first: while the feed only moves
    /// forward (writes, [`Feed::apply`], [`Feed::recover`]), the rows read after it are at least
    /// that new, so `seq >= written` means they hold the write or a later change to the same rows.
    /// [`Feed::reset`] (which a cluster uses to clear a feed it replaces with a new generation)
    /// can install other rows at any sequence, so this holds within one generation, not across one.
    pub fn read<R>(&self, f: impl FnOnce(&BTreeMap<String, T>) -> R) -> R {
        f(&self.lock().rows)
    }

    /// The last committed sequence, available even if an interrupted write requires recovery.
    /// Read it before [`Feed::read`] when the rows must hold the writes it counts.
    pub fn seq(&self) -> u64 {
        self.inner.state.lock().unwrap_or_else(|error| error.into_inner()).seq
    }

    /// Open live streams on this feed.
    pub fn subscribers(&self) -> usize {
        self.inner.tx.receiver_count()
    }

    /// Changes rows and publishes the result as one patch. Every row the closure inserted,
    /// removed or borrowed mutably is sent with its final value (or as a removal). Returns the
    /// closure's result. Writes are serialized, so read-modify-write is safe.
    ///
    /// # Panics
    ///
    /// If a row still in the feed returns a different id from its key, the write panics before
    /// publishing. The feed will not serve those rows; replace them with [`Feed::recover`]
    /// or start a new generation. An exhausted cursor panics before calling the closure; the
    /// current rows remain readable, but further writes need a new generation.
    pub fn write<R>(&self, f: impl FnOnce(&mut Tx<'_, T>) -> R) -> R {
        let mut state = self.lock();
        let state = &mut *state;
        let seq = state.seq.checked_add(1).expect("feed cursor exhausted; start a new generation");
        let mut tx = Tx {
            rows: &mut state.rows,
            touched: Touched { snapshot: &mut state.snapshot, ids: state.write_keys.insert(Vec::new()), seen: HashSet::new() },
        };
        let out = f(&mut tx);
        let Tx { rows, touched } = tx;
        if touched.ids.is_empty() {
            state.write_keys = None;
            return out;
        }
        let changes: Vec<Change<'_, T>> = touched
            .ids
            .iter()
            .map(|id| match rows.get(id) {
                Some(value) => {
                    assert!(id == value.id(), "remove and insert a feed row to change its id");
                    Change::Upsert { id, value }
                }
                None => Change::Remove { id },
            })
            .collect();
        let json = patch_json(seq, &changes);
        self.publish(state, seq, &json);
        state.write_keys = None;
        out
    }

    /// Applies one patch from the log this feed follows, as written by [`patch_json`]. The JSON is
    /// sent to clients byte for byte, so every instance streams identical events. A patch at or
    /// below the current `seq` is a duplicate and is ignored; one further ahead is a gap, and the
    /// caller should load fresh rows and call [`Feed::reset`]. If an upsert in the next patch
    /// has a different key from the row's id, the whole patch is invalid and nothing changes.
    pub fn apply(&self, json: &str) -> Result<Applied, ApplyError>
    where
        T: DeserializeOwned,
    {
        let patch: Patch<T> = Patch::parse(json)?;
        let mut state = self.lock();
        if check_seq(state.seq, patch.seq)? == Applied::Duplicate {
            return Ok(Applied::Duplicate);
        }
        check_patch_row_ids(&patch)?;
        // Before the rows change, as in a write.
        state.snapshot.stale();
        apply_ops(&mut state.rows, patch.changes);
        self.publish(&mut state, patch.seq, json);
        Ok(Applied::Applied)
    }

    /// Replaces every row (after a gap, for example). Live clients get `sync` and load a snapshot.
    /// The new rows are indexed before the feed's lock is taken and the old ones freed after it is
    /// let go, so a large reset holds up readers and writers only for the swap.
    /// To replace committed rows in this generation, pass a sequence later than the last
    /// published sequence, so a disconnected client must fetch those rows too.
    pub fn reset(&self, seq: u64, rows: impl IntoIterator<Item = T>) {
        let rows: BTreeMap<String, T> = rows.into_iter().map(|r| (r.id().to_string(), r)).collect();
        let old = {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            self.replace_rows(&mut state, seq, rows)
        };
        drop(old);
    }

    /// Replaces the rows after an interrupted write and advances the cursor. Take `expected`
    /// from [`Feed::seq`] before loading trusted replacement rows. Returns false without changing
    /// the feed if no write is interrupted, the sequence differs, or it cannot be advanced.
    /// Two recovery calls for the same sequence cannot install different rows at the same cursor.
    pub fn recover(&self, expected: u64, rows: impl IntoIterator<Item = T>) -> bool {
        let Some(next) = expected.checked_add(1) else { return false };
        let rows: BTreeMap<String, T> = rows.into_iter().map(|r| (r.id().to_string(), r)).collect();
        let old = {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.seq != expected || state.write_keys.is_none() {
                return false;
            }
            self.replace_rows(&mut state, next, rows)
        };
        drop(old);
        true
    }

    fn replace_rows(
        &self,
        state: &mut State<T>,
        seq: u64,
        rows: BTreeMap<String, T>,
    ) -> (BTreeMap<String, T>, VecDeque<Arc<Batch>>) {
        let old = (std::mem::replace(&mut state.rows, rows), std::mem::take(&mut state.log));
        state.seq = seq;
        state.write_keys = None;
        state.snapshot.stale();
        state.log_bytes = 0;
        self.inner.state.clear_poison();
        let _ = self.inner.tx.send(Arc::new(Batch { seq, frame: sync_frame(SyncReason::CursorExpired), ends: true }));
        old
    }

    /// Adds patches the rows already include (as [`patch_json`] wrote them, oldest first) to the
    /// front of the replay log, so a cursor from before this feed was loaded still resumes. They
    /// must be consecutive and end right before the oldest patch in the log (at `seq` when the log
    /// is empty). Every upsert's key must match the id of its decoded row. An invalid batch is
    /// refused without changing replay history. Returns how many were kept; the log's limits
    /// still apply, newest first.
    pub fn backfill(&self, patches: impl IntoIterator<Item = String>) -> Result<usize, ApplyError>
    where
        T: DeserializeOwned,
    {
        let mut parsed = Vec::new();
        for json in patches {
            parsed.push((retained_seq::<T>(&json)?, json));
        }
        let mut state = self.lock();
        if parsed.is_empty() {
            return Ok(0);
        }
        let end = state.log.front().map_or(state.seq, |b| b.seq - 1);
        let start = end.checked_sub((parsed.len() - 1) as u64).filter(|s| *s > 0);
        let consecutive = parsed.iter().zip(start.into_iter().flat_map(|s| s..=end)).all(|((seq, _), want)| *seq == want);
        if start.is_none() || !consecutive {
            let (first, last) = (parsed[0].0, parsed[parsed.len() - 1].0);
            return Err(ApplyError::Invalid(format!("backfill {first}..={last} does not end at {end}")));
        }
        let mut kept = 0;
        for (seq, json) in parsed.into_iter().rev() {
            let frame = self.backfill_frame(seq, &json);
            if state.log.len() >= REPLAY || state.log_bytes + frame.len() > REPLAY_BYTES {
                break;
            }
            state.log_bytes += frame.len();
            state.log.push_front(Arc::new(Batch { seq, frame, ends: false }));
            kept += 1;
        }
        Ok(kept)
    }

    fn frame(&self, seq: u64, json: &str) -> Bytes {
        // `patch_json` writes one line and `Patch::parse` takes no other, so it fits one `data:`.
        Bytes::from(format!("event: patch\nid: {}-{seq}\ndata: {json}\n\n", self.inner.epoch))
    }

    fn backfill_frame(&self, seq: u64, json: &str) -> Bytes {
        use std::fmt::Write as _;

        let prefix = "event: patch\nid: -\ndata: \n\n";
        let digits = 1 + seq.checked_ilog10().unwrap_or_default() as usize;
        let mut frame = String::with_capacity(prefix.len() + digits + self.inner.epoch.len() + json.len());
        write!(frame, "event: patch\nid: {}-{seq}\ndata: {json}\n\n", self.inner.epoch).expect("writing a string cannot fail");
        Bytes::from(frame)
    }

    /// Records patch `seq` (already applied to the rows) and sends it to live clients.
    fn publish(&self, state: &mut State<T>, seq: u64, json: &str) {
        let batch = Arc::new(Batch { seq, frame: self.frame(seq, json), ends: false });
        state.seq = seq;
        state.snapshot.stale();
        state.log_bytes += batch.frame.len();
        state.log.push_back(batch.clone());
        while state.log.len() > REPLAY || (state.log_bytes > REPLAY_BYTES && state.log.len() > 1) {
            if let Some(old) = state.log.pop_front() {
                state.log_bytes -= old.frame.len();
            }
        }
        // No subscribers is fine; the batch stays in the replay log.
        let _ = self.inner.tx.send(batch);
    }

    /// `GET {url}`: every row with the epoch and sequence number they are current at. The body is
    /// kept until the next change, so the snapshots between two writes share one serialization.
    pub fn snapshot(&self) -> FeedResponse<T> {
        // Clone under the lock and serialize outside it, so large snapshots do not block writes.
        let (version, seq, rows) = {
            let state = self.lock();
            if let Some(body) = &state.snapshot.body {
                return FeedResponse::new(snapshot_response(body.clone()));
            }
            (state.snapshot.version, state.seq, state.rows.values().cloned().collect::<Vec<_>>())
        };
        let body = Bytes::from(
            serde_json::to_string(&SnapshotRef { epoch: &self.inner.epoch, seq, rows: &rows })
                .expect("feed rows serialize to JSON"),
        );
        drop(rows);
        self.keep_snapshot(version, &body);
        FeedResponse::new(snapshot_response(body))
    }

    /// Keeps a snapshot body written from the rows at `version`, unless they changed since.
    fn keep_snapshot(&self, version: u64, body: &Bytes) {
        let mut state = self.inner.state.lock().unwrap_or_else(|error| error.into_inner());
        if state.write_keys.is_none() && state.snapshot.version == version {
            state.snapshot.body = Some(body.clone());
        }
    }

    /// `GET {url}/live`: patches after the client's cursor, then new patches as they happen.
    pub fn live(&self, since: Since) -> FeedResponse<T> {
        self.live_with(since, ())
    }

    /// [`Feed::live`] that keeps `guard` (a [`Permit`], say) alive until the stream ends.
    pub fn live_with(&self, since: Since, guard: impl Send + 'static) -> FeedResponse<T> {
        let state = self.lock();
        let rx = self.inner.tx.subscribe();
        let last = state.seq;
        let start = match since.0 {
            Some(Cursor { epoch, seq }) if epoch == self.inner.epoch && seq > last => {
                if seq - last > AHEAD {
                    Err(SyncReason::CursorExpired)
                } else {
                    Ok((Vec::new(), seq))
                }
            }
            Some(Cursor { epoch, seq }) if epoch == self.inner.epoch => {
                let before_oldest = state.log.front().map_or(last, |b| b.seq.saturating_sub(1));
                if seq < before_oldest {
                    Err(SyncReason::CursorExpired)
                } else {
                    Ok((state.log.iter().filter(|b| b.seq > seq).cloned().collect::<Vec<_>>(), last))
                }
            }
            _ => Err(SyncReason::CursorExpired),
        };
        drop(state);
        let (first, last, done) = match start {
            // `retry` first: it also tells the client the stream is open when there is no replay.
            Ok((replay, from)) => {
                let mut chunk = OPEN.to_vec();
                for b in &replay {
                    chunk.extend_from_slice(&b.frame);
                }
                (chunk.into(), from, false)
            }
            Err(reason) => (sync_frame(reason), last, true),
        };
        let rest = stream::unfold(StreamState { rx, last, done, idle: None, drain: Drain::new() }, next_chunk);
        let chunks = stream::iter([first]).chain(rest).map(move |chunk| {
            let _held = &guard;
            chunk
        });
        let mut res = Response::new(FeedBody(Kind::Live(Box::pin(chunks), !done)));
        let headers = res.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        // A proxy in front (nginx) passes each frame on as it is written, not when its buffer
        // fills: see `corten`'s live streams.
        headers.insert(HeaderName::from_static("x-accel-buffering"), HeaderValue::from_static("no"));
        FeedResponse::new(res)
    }
}

/// A feed's snapshot ([`Feed::snapshot`]) or live stream ([`Feed::live`]) of `T` rows: a
/// response a route names by its type, so a handler that returns one says it serves a feed and
/// which rows (`-> FeedResponse<Level>`). `corten` sends it as it sends any answer.
pub struct FeedResponse<T>(Response<FeedBody>, PhantomData<fn() -> T>);

impl<T> FeedResponse<T> {
    fn new(response: Response<FeedBody>) -> Self {
        FeedResponse(response, PhantomData)
    }

    /// The response's body.
    pub fn into_body(self) -> FeedBody {
        self.0.into_body()
    }

    /// The response, for a server to send.
    pub fn into_http(self) -> Response<FeedBody> {
        self.0
    }
}

/// A feed response's body ([`FeedResponse`]): a snapshot's JSON, whole, or a live stream's events
/// as they are written. An HTTP body (`http_body::Body`) that never fails.
pub struct FeedBody(Kind);

enum Kind {
    Whole(Option<Bytes>),
    Live(Pin<Box<dyn Stream<Item = Bytes> + Send>>, bool),
}

impl FeedBody {
    /// Whether this producer is an open subscription, not a finite snapshot or resync.
    #[doc(hidden)]
    pub fn is_subscription(&self) -> bool {
        matches!(self.0, Kind::Live(_, true))
    }
}

impl http_body::Body for FeedBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match &mut self.0 {
            Kind::Whole(bytes) => Poll::Ready(bytes.take().map(|bytes| Ok(Frame::data(bytes)))),
            Kind::Live(events, _) => events.as_mut().poll_next(cx).map(|chunk| chunk.map(|chunk| Ok(Frame::data(chunk)))),
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self.0, Kind::Whole(None))
    }

    fn size_hint(&self) -> SizeHint {
        match &self.0 {
            Kind::Whole(bytes) => SizeHint::with_exact(bytes.as_ref().map_or(0, |bytes| bytes.len() as u64)),
            Kind::Live(..) => SizeHint::default(),
        }
    }
}

/// Caps how many live streams one key (a user, an account) holds open on this instance.
/// Cheap to clone; clones share the counts.
#[derive(Clone)]
pub struct Limiter {
    max: usize,
    open: Arc<Mutex<HashMap<String, usize>>>,
}

impl Limiter {
    pub fn new(max_per_key: usize) -> Self {
        Limiter { max: max_per_key, open: Arc::default() }
    }

    /// A permit for one more stream, or `None` when `key` already has the maximum (answer 429).
    pub fn acquire(&self, key: &str) -> Option<Permit> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        let count = open.entry(key.to_string()).or_insert(0);
        if *count >= self.max {
            tracing::debug!(target: "corten::feed", key, max = self.max, "live stream refused: limit reached");
            return None;
        }
        *count += 1;
        Some(Permit { key: key.to_string(), open: self.open.clone() })
    }

    /// Streams `key` has open.
    pub fn open(&self, key: &str) -> usize {
        self.open.lock().unwrap_or_else(|e| e.into_inner()).get(key).copied().unwrap_or(0)
    }
}

/// One open stream for a key; released when dropped (the stream ended or the client left).
pub struct Permit {
    key: String,
    open: Arc<Mutex<HashMap<String, usize>>>,
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(count) = open.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.key);
            }
        }
    }
}

/// One live stream's position: its receiver, the last seq sent, whether it has ended, and what
/// else can wake it. Those last as long as the stream, since making and dropping a timer or a
/// drain waiter takes a lock that streams share, and doing it for every patch made them wait.
struct StreamState {
    rx: broadcast::Receiver<Arc<Batch>>,
    last: u64,
    done: bool,
    /// The keep-alive's timer, made at the first wait (it needs a runtime) and moved on by each.
    idle: Option<Pin<Box<Sleep>>>,
    drain: Drain,
}

/// A stream's place among those [`drain`] wakes.
struct Drain {
    told: Pin<Box<Notified<'static>>>,
    /// Who `told` wakes. Polling it takes a lock every stream in the process shares, so it is
    /// polled again only for a different task.
    waker: Option<Waker>,
}

impl Drain {
    fn new() -> Self {
        Drain { told: Box::pin(DRAIN.notified()), waker: None }
    }

    /// Ready once the process is draining. A drain between the look at the flag and the return
    /// wakes `told`, which hears every drain since it was made, so none is missed.
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if DRAINING.load(Ordering::Acquire) {
            return Poll::Ready(());
        }
        if !self.waker.as_ref().is_some_and(|waker| waker.will_wake(cx.waker())) {
            let told = self.told.as_mut().poll(cx);
            self.waker = Some(cx.waker().clone());
            return told;
        }
        Poll::Pending
    }
}

/// The next bytes for one live client: the next patch, plus any patches already waiting for it,
/// so a client that fell behind catches up in one write. `None` ends the stream.
async fn next_chunk(mut s: StreamState) -> Option<(Bytes, StreamState)> {
    if s.done || DRAINING.load(Ordering::Acquire) {
        return None;
    }
    let last = s.last;
    let first = loop {
        let quiet = Instant::now() + KEEP_ALIVE;
        let idle = match &mut s.idle {
            Some(idle) => {
                idle.as_mut().reset(quiet);
                idle
            }
            none => none.insert(Box::pin(sleep_until(quiet))),
        };
        // In this order, so a patch that is ready goes before a comment that is due.
        let next = tokio::select! {
            biased;
            () = poll_fn(|cx| s.drain.poll(cx)) => return None,
            next = s.rx.recv() => next,
            () = idle => return Some((Bytes::from_static(b":\n\n"), s)),
        };
        match next {
            Ok(b) if b.ends => {
                s.done = true;
                return Some((b.frame.clone(), s));
            }
            Ok(b) if b.seq <= last => continue,
            Ok(b) => break b,
            Err(RecvError::Lagged(_)) => {
                s.done = true;
                return Some((sync_frame(SyncReason::ReplayBackpressure), s));
            }
            Err(RecvError::Closed) => return None,
        }
    };
    let mut last = first.seq;
    let mut more = Vec::new();
    let mut lagged = false;
    while more.len() < COALESCE {
        match s.rx.try_recv() {
            Ok(b) if b.ends => {
                more.push(b);
                lagged = true; // ends the stream after this chunk; the reset frame is already in it
                break;
            }
            Ok(b) if b.seq <= last => {}
            Ok(b) => {
                last = b.seq;
                more.push(b);
            }
            Err(TryRecvError::Lagged(_)) => {
                lagged = true;
                break;
            }
            Err(_) => break,
        }
    }
    if more.is_empty() && !lagged {
        s.last = last;
        return Some((first.frame.clone(), s));
    }
    let mut chunk = first.frame.to_vec();
    for b in &more {
        chunk.extend_from_slice(&b.frame);
    }
    if lagged && !more.last().is_some_and(|b| b.ends) {
        chunk.extend_from_slice(&sync_frame(SyncReason::ReplayBackpressure));
    }
    s.last = last;
    s.done = lagged;
    Some((chunk.into(), s))
}

/// Also the feed's one observable event: a client sent back for a fresh snapshot. Logged with
/// `tracing` (target `corten::feed`, field `reason`), so an app's subscriber can count it; a rising
/// rate means a replay log too small for the write rate or clients that cannot keep up.
fn sync_frame(reason: SyncReason) -> Bytes {
    tracing::debug!(target: "corten::feed", reason = reason.as_str(), "client resyncs from a snapshot");
    Bytes::from(format!("event: sync\ndata: {{\"reason\":\"{}\"}}\n\n", reason.as_str()))
}

fn snapshot_response(body: Bytes) -> Response<FeedBody> {
    let mut res = Response::new(FeedBody(Kind::Whole(Some(body))));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

/// Rows inside [`Feed::write`]. Reads are free; anything that may change a row marks it.
pub struct Tx<'a, T> {
    rows: &'a mut BTreeMap<String, T>,
    touched: Touched<'a>,
}

struct Touched<'a> {
    snapshot: &'a mut Cached,
    ids: &'a mut Vec<String>,
    seen: HashSet<String>,
}

impl Touched<'_> {
    fn mark(&mut self, id: &str) {
        if self.seen.insert(id.to_string()) {
            self.ids.push(id.to_string());
            // Before the row changes: a closure that panics still leaves no stale snapshot.
            self.snapshot.stale();
        }
    }
}

impl<T: Row> Tx<'_, T> {
    pub fn get(&self, id: &str) -> Option<&T> {
        self.rows.get(id)
    }

    /// A row to change. It is published even if the closure leaves it as it was. Do not change
    /// its id in place; remove it under the old id and insert it under the new one instead.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut T> {
        let row = self.rows.get_mut(id)?;
        self.touched.mark(id);
        Some(row)
    }

    /// Inserts or replaces the row with the same id.
    pub fn insert(&mut self, row: T) {
        let id = row.id().to_string();
        self.touched.mark(&id);
        self.rows.insert(id, row);
    }

    pub fn remove(&mut self, id: &str) -> Option<T> {
        let row = self.rows.remove(id)?;
        self.touched.mark(id);
        Some(row)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// The client's cursor: the `Last-Event-ID` header (an `EventSource` reconnecting) or the
/// `since` query parameter (a new subscription after a snapshot), as `epoch-seq`. The parameter
/// is read as written, not percent-decoded: a feed's generation ([`Feed::follow`]) holds nothing
/// a URL encoder escapes.
pub struct Since(pub Option<Cursor>);

impl Since {
    /// The cursor `parts` carries, if any. A handler takes `Since` as an argument through
    /// `corten`, which reads it with this.
    pub fn read(parts: &Parts) -> Since {
        let header = parts.headers.get("last-event-id").and_then(|v| v.to_str().ok()).and_then(Cursor::parse);
        let query = || parts.uri.query()?.split('&').find_map(|pair| pair.strip_prefix("since=")).and_then(Cursor::parse);
        Since(header.or_else(query))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use http_body_util::BodyExt;
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
    struct Item {
        id: String,
        n: i32,
    }

    impl Row for Item {
        fn id(&self) -> &str {
            &self.id
        }
    }

    fn feed() -> Feed<Item> {
        Feed::new((1..=3).map(|n| Item { id: format!("i{n}"), n }))
    }

    async fn body_text<T>(res: FeedResponse<T>) -> String {
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    }

    /// Reads SSE text until `events` events arrived or the stream went quiet.
    async fn read_events(body: &mut FeedBody, events: usize) -> String {
        let mut text = String::new();
        while text.matches("\n\n").count() < events {
            match tokio::time::timeout(Duration::from_millis(500), body.frame()).await {
                Ok(Some(Ok(frame))) => {
                    if let Some(data) = frame.data_ref() {
                        text.push_str(std::str::from_utf8(data).unwrap());
                    }
                }
                _ => break,
            }
        }
        text
    }

    fn cursor(feed: &Feed<Item>, seq: u64) -> Since {
        Since(Some(Cursor::new(feed.inner.epoch.clone(), seq)))
    }

    #[tokio::test(start_paused = true)]
    async fn a_comment_follows_15_quiet_seconds() {
        let feed = feed();
        let mut body = feed.live(cursor(&feed, 0)).into_body();
        let start = Instant::now();
        let mut next = async || {
            let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
            (start.elapsed().as_secs(), String::from_utf8(frame.to_vec()).unwrap())
        };
        assert_eq!(next().await, (0, "retry: 1000\n\n".into()));
        let ((at, patch), ()) = tokio::join!(next(), async {
            tokio::time::sleep(Duration::from_secs(10)).await;
            feed.write(|tx| tx.get_mut("i1").unwrap().n = 10);
        });
        assert!(at == 10 && patch.contains("event: patch"), "{at} {patch}");
        assert_eq!(next().await, (25, ":\n\n".into()), "15 seconds after the patch, not after the stream opened");
        assert_eq!(next().await, (40, ":\n\n".into()));
        // A patch that is ready when a comment falls due goes in its place.
        assert!(tokio::time::timeout(Duration::ZERO, next()).await.is_err());
        tokio::time::advance(KEEP_ALIVE).await;
        feed.write(|tx| tx.get_mut("i1").unwrap().n = 11);
        let (at, patch) = next().await;
        assert!(at == 55 && patch.contains("event: patch"), "{at} {patch}");
        assert_eq!(next().await, (70, ":\n\n".into()));
    }

    #[tokio::test]
    async fn snapshot_has_epoch_seq_and_rows() {
        let feed = feed();
        feed.write(|tx| tx.get_mut("i2").unwrap().n = 20);
        let json: serde_json::Value = serde_json::from_str(&body_text(feed.snapshot()).await).unwrap();
        assert_eq!(json["seq"], 1);
        assert_eq!(json["epoch"], feed.inner.epoch.as_str());
        assert_eq!(json["rows"][1], serde_json::json!({ "id": "i2", "n": 20 }));
    }

    fn kept(feed: &Feed<Item>) -> bool {
        feed.lock().snapshot.body.is_some()
    }

    /// The rows a snapshot sends, and its seq.
    async fn snapshot_of(feed: &Feed<Item>) -> (u64, Vec<Item>) {
        let snap: corten_protocol::Snapshot<Item> = serde_json::from_str(&body_text(feed.snapshot()).await).unwrap();
        (snap.seq, snap.rows)
    }

    #[tokio::test]
    async fn a_snapshot_is_kept_until_the_rows_or_seq_change() {
        let feed = feed();
        let first = body_text(feed.snapshot()).await;
        assert!(kept(&feed));
        assert_eq!(body_text(feed.snapshot()).await, first);
        // A write that touches nothing publishes nothing and keeps it.
        feed.write(|tx| assert_eq!(tx.get("i1").unwrap().n, 1));
        assert!(kept(&feed));
        feed.write(|tx| tx.get_mut("i2").unwrap().n = 20);
        assert!(!kept(&feed));
        assert_eq!(snapshot_of(&feed).await.1[1].n, 20);
        feed.write(|tx| tx.insert(Item { id: "i4".into(), n: 4 }));
        assert_eq!(snapshot_of(&feed).await.1.len(), 4);
        feed.write(|tx| tx.remove("i1"));
        let (seq, rows) = snapshot_of(&feed).await;
        assert_eq!((seq, rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>()), (3, vec!["i2", "i3", "i4"]));
        // A write that panics after changing a row leaves the row changed, as the feed serves it.
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            feed.write(|tx| {
                tx.get_mut("i2").unwrap().n = 99;
                panic!("mid-write");
            })
        }));
        assert!(panicked.is_err());
        assert_eq!(snapshot_of(&feed).await.1[0].n, 99);
    }

    #[tokio::test]
    async fn changing_a_stored_row_id_cannot_publish_a_patch_or_snapshot() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let feed = feed();
        feed.write(|tx| tx.get_mut("i1").unwrap().n = 10);
        let _ = body_text(feed.snapshot()).await;
        let mut live = feed.live(cursor(&feed, 1)).into_body();
        assert_eq!(read_events(&mut live, 1).await, "retry: 1000\n\n");
        let write = catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("i2").unwrap().id = "moved".into());
        }));
        assert!(write.is_err(), "an in-place id change must be refused");
        let committed = feed.seq();
        assert_eq!(committed, 1);
        assert!(catch_unwind(AssertUnwindSafe(|| feed.snapshot())).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| feed.live(cursor(&feed, committed)))).is_err());

        assert!(feed.recover(committed, [Item { id: "restored".into(), n: 2 }]));
        let events = read_events(&mut live, 1).await;
        assert!(events.contains("event: sync"), "{events}");
        assert!(!events.contains("event: patch"), "{events}");
        assert!(body_text(feed.live(cursor(&feed, committed))).await.contains("cursor-expired"));
        assert_eq!(snapshot_of(&feed).await, (2, vec![Item { id: "restored".into(), n: 2 }]));
        feed.write(|tx| tx.get_mut("restored").unwrap().n = 3);
        assert_eq!(snapshot_of(&feed).await, (3, vec![Item { id: "restored".into(), n: 3 }]));
    }

    #[tokio::test]
    async fn two_recoveries_do_not_use_the_same_cursor_for_different_rows() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let feed = feed();
        assert!(catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("i2").unwrap().id = "moved".into());
        }))
        .is_err());
        let first = feed.seq();
        let second = feed.seq();
        assert!(!feed.recover(first + 1, [Item { id: "stale".into(), n: 0 }]));
        assert!(feed.recover(first, [Item { id: "first".into(), n: 1 }]));
        let (seq, rows) = snapshot_of(&feed).await;
        assert_eq!(seq, first + 1);
        assert!(!feed.recover(second, [Item { id: "second".into(), n: 2 }]));
        assert!(!feed.recover(seq, [Item { id: "third".into(), n: 3 }]), "no write is interrupted now");
        let (after, current) = snapshot_of(&feed).await;
        assert_eq!((seq, rows), (after, current));
    }

    #[test]
    fn recovery_refuses_when_the_cursor_cannot_advance() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let feed = Feed::follow("test", u64::MAX, [Item { id: "old".into(), n: 0 }]);
        assert!(catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("old").unwrap().id = "moved".into());
        }))
        .is_err());
        assert!(!feed.recover(u64::MAX, [Item { id: "replacement".into(), n: 1 }]));
        assert_eq!(feed.seq(), u64::MAX);
        assert!(feed.read(|rows| rows.contains_key("old")));
    }

    #[tokio::test]
    async fn recovery_to_the_last_cursor_expires_the_old_stream() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let previous = u64::MAX - 1;
        let feed = Feed::follow("test", previous, [Item { id: "old".into(), n: 0 }]);
        assert!(catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("old").unwrap().id = "moved".into());
        }))
        .is_err());
        assert!(feed.recover(previous, [Item { id: "replacement".into(), n: 1 }]));
        assert!(body_text(feed.live(cursor(&feed, previous))).await.contains("cursor-expired"));
        let mut terminal = feed.live(cursor(&feed, u64::MAX)).into_body();
        assert_eq!(read_events(&mut terminal, 1).await, "retry: 1000\n\n");
        assert!(catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("replacement").unwrap().n = 2);
        }))
        .is_err());
        assert_eq!(snapshot_of(&feed).await, (u64::MAX, vec![Item { id: "replacement".into(), n: 1 }]));
    }

    #[derive(Clone, Serialize)]
    struct CheckedRow {
        key: &'static str,
        #[serde(skip)]
        checks: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Row for CheckedRow {
        fn id(&self) -> &str {
            self.checks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.key
        }
    }

    #[test]
    fn a_panicking_read_does_not_recheck_row_ids() {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

        let checks = Arc::new(AtomicUsize::new(0));
        let feed = Feed::new(["a", "b"].map(|key| CheckedRow { key, checks: checks.clone() }));
        assert!(catch_unwind(AssertUnwindSafe(|| feed.read(|_| panic!("read failed")))).is_err());
        let before = checks.load(Relaxed);
        assert_eq!(feed.read(|rows| rows.len()), 2);
        assert_eq!(checks.load(Relaxed), before);
    }

    #[test]
    fn changing_an_id_before_unwinding_still_refuses_to_serve_the_split_row() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let feed = feed();
        let write = catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| {
                tx.get_mut("i2").unwrap().id = "moved".into();
                panic!("mid-write");
            })
        }));
        assert!(write.is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| feed.read(|rows| rows.len()))).is_err());
    }

    #[test]
    fn changing_an_id_during_an_outer_unwind_still_refuses_the_split_row() {
        use std::{
            cell::Cell,
            panic::{catch_unwind, AssertUnwindSafe},
        };

        struct WriteDuringUnwind<'a>(&'a Feed<Item>, &'a Cell<bool>);

        impl Drop for WriteDuringUnwind<'_> {
            fn drop(&mut self) {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    self.0.write(|tx| tx.get_mut("i2").unwrap().id = "moved".into());
                }));
                self.1.set(result.is_err());
            }
        }

        let feed = feed();
        let refused = Cell::new(false);
        let outer = catch_unwind(AssertUnwindSafe(|| {
            let _during_unwind = WriteDuringUnwind(&feed, &refused);
            panic!("outer unwind");
        }));
        assert!(outer.is_err());
        assert!(refused.get(), "the split write must panic");
        assert!(catch_unwind(AssertUnwindSafe(|| feed.read(|rows| rows.len()))).is_err());
    }

    #[test]
    fn an_interrupted_write_rechecks_only_its_touched_keys() {
        use std::{
            panic::{catch_unwind, AssertUnwindSafe},
            sync::atomic::{AtomicUsize, Ordering::Relaxed},
        };

        let touched = Arc::new(AtomicUsize::new(0));
        let untouched = Arc::new(AtomicUsize::new(0));
        let feed = Feed::new([
            CheckedRow { key: "touched", checks: touched.clone() },
            CheckedRow { key: "untouched", checks: untouched.clone() },
        ]);
        touched.store(0, Relaxed);
        untouched.store(0, Relaxed);
        assert!(catch_unwind(AssertUnwindSafe(|| feed.write(|_| panic!("before a change")))).is_err());
        assert_eq!(feed.read(|rows| rows.len()), 2);
        assert_eq!(touched.load(Relaxed), 0);
        assert!(catch_unwind(AssertUnwindSafe(|| feed.write(|tx| {
            assert!(tx.get_mut("touched").is_some());
            panic!("after borrowing a row");
        })))
        .is_err());
        assert!(feed.read(|rows| rows.contains_key("touched")));
        assert_eq!(touched.load(Relaxed), 1);
        assert_eq!(untouched.load(Relaxed), 0);
        assert_eq!(feed.read(|rows| rows.len()), 2);
        assert_eq!(touched.load(Relaxed), 1, "a successful recovery clears the interrupted write");
    }

    #[tokio::test]
    async fn removing_and_inserting_under_a_new_id_publishes_both_in_one_patch() {
        let feed = feed();
        let mut live = feed.live(cursor(&feed, 0)).into_body();
        assert_eq!(read_events(&mut live, 1).await, "retry: 1000\n\n");
        feed.write(|tx| {
            let mut row = tx.remove("i2").unwrap();
            row.id = "moved".into();
            tx.insert(row);
        });
        let events = read_events(&mut live, 1).await;
        let patch = Patch::<Item>::parse(events.lines().find_map(|line| line.strip_prefix("data: ")).unwrap()).unwrap();
        assert_eq!(patch.seq, 1);
        assert_eq!(
            patch.changes,
            [
                corten_protocol::Op::Remove { id: "i2".into() },
                corten_protocol::Op::Upsert { id: "moved".into(), value: Item { id: "moved".into(), n: 2 } },
            ]
        );
        assert_eq!(snapshot_of(&feed).await.1.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["i1", "i3", "moved"]);
    }

    #[tokio::test]
    async fn a_follower_s_snapshot_follows_apply_and_reset() {
        let (feed, _) = followers();
        assert_eq!(snapshot_of(&feed).await.0, 10);
        feed.apply(&patch(11, "i1", 100)).unwrap();
        assert_eq!(
            snapshot_of(&feed).await,
            (11, vec![Item { id: "i1".into(), n: 100 }, Item { id: "i2".into(), n: 2 }, Item { id: "i3".into(), n: 3 },])
        );
        // A duplicate changes nothing and keeps it.
        feed.apply(&patch(11, "i1", 7)).unwrap();
        assert!(kept(&feed));
        // A reset to the same seq with other rows is a change all the same.
        feed.reset(11, [Item { id: "z".into(), n: 0 }]);
        assert!(!kept(&feed));
        assert_eq!(snapshot_of(&feed).await, (11, vec![Item { id: "z".into(), n: 0 }]));
    }

    #[test]
    fn a_snapshot_written_while_the_rows_changed_is_not_kept() {
        let feed = feed();
        let version = feed.lock().snapshot.version;
        // A write lands between reading the rows and keeping the body.
        feed.write(|tx| tx.get_mut("i1").unwrap().n = 10);
        feed.keep_snapshot(version, &Bytes::from_static(b"old rows"));
        assert!(!kept(&feed));
        let version = feed.lock().snapshot.version;
        feed.keep_snapshot(version, &Bytes::from_static(b"current rows"));
        assert!(kept(&feed));
    }

    #[test]
    fn an_in_flight_snapshot_is_not_kept_after_a_refused_write() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let feed = feed();
        let version = feed.lock().snapshot.version;
        // The write lands after the snapshot has cloned valid rows but before it keeps the body.
        assert!(catch_unwind(AssertUnwindSafe(|| {
            feed.write(|tx| tx.get_mut("i1").unwrap().id = "moved".into());
        }))
        .is_err());
        feed.keep_snapshot(version, &Bytes::from_static(b"old rows"));
        let state = feed.inner.state.lock().unwrap_or_else(|error| error.into_inner());
        assert!(state.snapshot.body.is_none());
        assert!(state.write_keys.is_some());
    }

    #[test]
    fn write_publishes_final_values_once_per_row_and_skips_empty_writes() {
        let feed = feed();
        let mut rx = feed.inner.tx.subscribe();
        feed.write(|tx| {
            tx.get_mut("i1").unwrap().n = 10;
            tx.get_mut("i1").unwrap().n = 11;
            tx.remove("i3");
            tx.insert(Item { id: "i4".into(), n: 4 });
        });
        let version = feed.lock().snapshot.version;
        feed.write(|tx| {
            assert!(tx.get("i1").is_some());
            assert!(tx.get_mut("missing").is_none());
        });
        assert_eq!(feed.lock().snapshot.version, version);
        let batch = rx.try_recv().unwrap();
        let epoch = &feed.inner.epoch;
        assert_eq!(
            std::str::from_utf8(&batch.frame).unwrap(),
            format!(
                "event: patch\nid: {epoch}-1\ndata: {}\n\n",
                r#"{"seq":1,"changes":[{"op":"upsert","id":"i1","value":{"id":"i1","n":11}},{"op":"remove","id":"i3"},"#
                    .to_string()
                    + r#"{"op":"upsert","id":"i4","value":{"id":"i4","n":4}}]}"#
            )
        );
        assert!(rx.try_recv().is_err(), "a write that touches nothing publishes nothing");
        assert_eq!(feed.seq(), 1);
    }

    #[tokio::test]
    async fn live_replays_after_the_cursor_then_streams_new_writes() {
        let feed = feed();
        for n in 1..=3 {
            feed.write(|tx| tx.get_mut("i1").unwrap().n = n * 100);
        }
        let res = feed.live(cursor(&feed, 1)).into_http();
        assert!(res.body().is_subscription());
        assert_eq!(res.headers()["x-accel-buffering"], "no", "a proxy passes each frame on");
        let mut body = res.into_body();
        feed.write(|tx| tx.get_mut("i2").unwrap().n = 7);
        let text = read_events(&mut body, 4).await;
        assert!(text.starts_with("retry: 1000\n\n"));
        let ids: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("id: ")).collect();
        let epoch = &feed.inner.epoch;
        assert_eq!(ids, vec![format!("{epoch}-2"), format!("{epoch}-3"), format!("{epoch}-4")]);
        assert!(text.contains(r#"data: {"seq":4,"changes":[{"op":"upsert","id":"i2","value":{"id":"i2","n":7}}]}"#));
    }

    #[tokio::test]
    async fn unknown_or_expired_cursors_get_sync() {
        let feed = feed();
        feed.write(|tx| tx.get_mut("i1").unwrap().n = 1);
        for since in [Since(None), Since(Some(Cursor::new("other", 1))), cursor(&feed, 2 + AHEAD)] {
            let response = feed.live(since);
            assert!(!response.0.body().is_subscription(), "a finite sync is not a subscription");
            let text = body_text(response).await;
            assert_eq!(text, "event: sync\ndata: {\"reason\":\"cursor-expired\"}\n\n", "stream ends after sync");
        }
        for n in 0..REPLAY as i32 + 1 {
            feed.write(|tx| tx.get_mut("i2").unwrap().n = n);
        }
        assert!(body_text(feed.live(cursor(&feed, 0))).await.contains("cursor-expired"), "older than the replay log");
    }

    #[tokio::test]
    async fn a_cursor_slightly_ahead_waits_for_the_feed_to_catch_up() {
        let feed = feed();
        let mut body = feed.live(cursor(&feed, 2)).into_body();
        assert_eq!(read_events(&mut body, 1).await, "retry: 1000\n\n");
        for n in 1..=3 {
            feed.write(|tx| tx.get_mut("i1").unwrap().n = n);
        }
        let text = read_events(&mut body, 1).await;
        assert!(text.starts_with(&format!("event: patch\nid: {}-3\n", feed.inner.epoch)), "{text}");
    }

    #[tokio::test]
    async fn a_client_that_falls_behind_gets_sync() {
        let feed = feed();
        let mut body = feed.live(cursor(&feed, 0)).into_body();
        for n in 0..BACKLOG as i32 + 10 {
            feed.write(|tx| tx.get_mut("i1").unwrap().n = n);
        }
        let text = read_events(&mut body, 2).await;
        let text = text.strip_prefix("retry: 1000\n\n").expect("the retry line comes first");
        assert!(text.starts_with("event: sync\ndata: {\"reason\":\"replay-backpressure\"}"), "{}", &text[..80.min(text.len())]);
    }

    #[tokio::test]
    async fn a_client_that_is_behind_gets_waiting_patches_in_one_chunk() {
        let feed = feed();
        let mut body = feed.live(cursor(&feed, 0)).into_body();
        let open = body.frame().await.unwrap().unwrap();
        assert_eq!(open.data_ref().unwrap().as_ref(), OPEN);
        for n in 1..=5 {
            feed.write(|tx| tx.get_mut("i1").unwrap().n = n);
        }
        let chunk = body.frame().await.unwrap().unwrap();
        let text = std::str::from_utf8(chunk.data_ref().unwrap()).unwrap();
        assert_eq!(text.matches("event: patch\n").count(), 5, "{text}");
        assert!(text.ends_with(
            "data: {\"seq\":5,\"changes\":[{\"op\":\"upsert\",\"id\":\"i1\",\"value\":{\"id\":\"i1\",\"n\":5}}]}\n\n"
        ));
    }

    #[tokio::test]
    async fn since_prefers_last_event_id() {
        let req = http::Request::builder().uri("/feed/live?since=aa-3").header("last-event-id", "bb-7").body(()).unwrap();
        let (parts, _) = req.into_parts();
        let since = Since::read(&parts);
        assert_eq!(since.0, Some(Cursor::new("bb", 7)));
        let (parts, _) = http::Request::builder().uri("/x?a=1&since=aa-3").body(()).unwrap().into_parts();
        assert_eq!(Since::read(&parts).0, Some(Cursor::new("aa", 3)));
    }

    /// Every kind of generation `Feed::follow` takes goes live from the cursor its own snapshot
    /// gives, sent as it is: what `subscribe()`'s `encodeURIComponent` writes for these bytes, as
    /// every URL encoder does (they are all unreserved), so the stream is the feed's (`retry:`),
    /// not `sync` (#1067).
    #[tokio::test]
    async fn every_generation_follow_takes_goes_live_from_its_own_cursor() {
        for generation in ["g7", "deploy.3", "v1_2", "A.b_9", "0"] {
            let feed = Feed::follow(generation, 4, std::iter::empty::<Item>());
            let uri = format!("/feed/live?since={generation}-4");
            let (parts, _) = http::Request::builder().uri(uri).body(()).unwrap().into_parts();
            let since = Since::read(&parts);
            let text = read_events(&mut feed.live(since).into_body(), 1).await;
            assert_eq!(text, "retry: 1000\n\n", "{generation}");
        }
    }

    /// A generation a cursor cannot carry as it is (one `encodeURIComponent` escapes, the
    /// cursor's `-`, a line break that would end an event's `id:` line) is refused where it is
    /// set, not served as a feed that answers every stream with `sync` (#1067).
    #[test]
    fn a_generation_a_cursor_cannot_carry_is_refused_where_it_is_set() {
        for generation in ["", "deploy:3", "v 1", "ab+c", "b64/x=", "a-b", "g\nevent: x", "caf\u{e9}", "a%20b"] {
            let refused = std::panic::catch_unwind(|| Feed::follow(generation, 0, std::iter::empty::<Item>()));
            let message =
                refused.err().and_then(|e| e.downcast::<String>().ok()).unwrap_or_else(|| panic!("{generation:?} was taken"));
            assert!(message.contains("a feed generation is ASCII letters, digits, '.' and '_'"), "{message}");
        }
    }

    fn followers() -> (Feed<Item>, Feed<Item>) {
        let rows = || (1..=3).map(|n| Item { id: format!("i{n}"), n });
        (Feed::follow("g7", 10, rows()), Feed::follow("g7", 10, rows()))
    }

    fn patch(seq: u64, id: &str, n: i32) -> String {
        let item = Item { id: id.into(), n };
        patch_json(seq, &[Change::Upsert { id, value: &item }])
    }

    #[tokio::test]
    async fn followers_stream_identical_bytes_and_accept_each_others_cursors() {
        let (a, b) = followers();
        for seq in 11..=13 {
            let json = patch(seq, "i1", seq as i32);
            assert_eq!(a.apply(&json), Ok(Applied::Applied));
            assert_eq!(b.apply(&json), Ok(Applied::Applied));
        }
        // A client that saw patch 12 on `a` resumes on `b` with the same cursor.
        let mut on_a = a.live(Since(Some(Cursor::new("g7", 11)))).into_body();
        let from_a = read_events(&mut on_a, 3).await;
        let mut on_b = b.live(Since(Some(Cursor::new("g7", 12)))).into_body();
        let from_b = read_events(&mut on_b, 2).await;
        assert!(from_b.starts_with("retry: 1000\n\nevent: patch\nid: g7-13\n"), "{from_b}");
        assert!(from_a.ends_with(&from_b["retry: 1000\n\n".len()..]), "same frame bytes on both instances");
        let json: serde_json::Value = serde_json::from_str(&body_text(b.snapshot()).await).unwrap();
        assert_eq!((json["epoch"].as_str(), json["seq"].as_u64()), (Some("g7"), Some(13)));
        assert_eq!(json["rows"][0]["n"], 13);
    }

    #[test]
    fn apply_ignores_duplicates_and_reports_gaps() {
        let (a, _) = followers();
        assert_eq!(a.apply(&patch(11, "i2", 1)), Ok(Applied::Applied));
        assert_eq!(a.apply(&patch(11, "i2", 99)), Ok(Applied::Duplicate));
        assert_eq!(a.apply(&patch(9, "i2", 99)), Ok(Applied::Duplicate));
        assert_eq!(a.apply(&patch(14, "i2", 99)), Err(ApplyError::Gap { have: 11, got: 14 }));
        assert!(matches!(a.apply("{\"seq\":12}"), Err(ApplyError::Invalid(_))));
        assert_eq!(a.read(|rows| rows["i2"].n), 1);
        assert_eq!(a.seq(), 11);
    }

    #[tokio::test]
    async fn replay_boundary_follower_refuses_an_entire_split_patch() {
        let (feed, _) = followers();
        let before = snapshot_of(&feed).await;
        let cached_version = feed.lock().snapshot.version;
        let good = Item { id: "i1".into(), n: 20 };
        let split = Item { id: "new".into(), n: 21 };
        let invalid = patch_json(11, &[Change::Upsert { id: "i1", value: &good }, Change::Upsert { id: "old", value: &split }]);
        assert_eq!(feed.apply(&invalid), Err(ApplyError::RowIdMismatch));
        assert_eq!(snapshot_of(&feed).await, before);
        assert_eq!(
            feed.read(|rows| rows.get("i1").map(|row| row.n)),
            before.1.iter().find(|row| row.id == "i1").map(|row| row.n)
        );
        assert!(feed.read(|rows| !rows.contains_key("old") && !rows.contains_key("new")));
        assert!(feed.lock().log.is_empty());
        assert_eq!(feed.lock().snapshot.version, cached_version);
        assert_eq!(feed.apply(&patch(11, "i1", 20)), Ok(Applied::Applied));
        assert_eq!(feed.apply(&invalid), Ok(Applied::Duplicate));
    }

    #[tokio::test]
    async fn replay_boundary_backfill_refuses_a_split_patch_without_losing_good_history() {
        let feed = Feed::follow("g7", 12, [Item { id: "i1".into(), n: 12 }]);
        let newest = patch(13, "i1", 13);
        assert_eq!(feed.apply(&newest), Ok(Applied::Applied));
        let split = patch_json(12, &[Change::Upsert { id: "old", value: &Item { id: "new".into(), n: 12 } }]);
        assert_eq!(feed.backfill([patch(11, "i1", 11), split]), Err(ApplyError::RowIdMismatch));
        assert_eq!(snapshot_of(&feed).await, (13, vec![Item { id: "i1".into(), n: 13 }]));
        assert!(body_text(feed.live(cursor(&feed, 10))).await.contains("cursor-expired"));
        let mut replay = feed.live(cursor(&feed, 12)).into_body();
        assert!(read_events(&mut replay, 2).await.contains(&newest));
        assert_eq!(feed.backfill([patch(11, "i1", 11), patch(12, "i1", 12)]), Ok(2));
    }

    #[test]
    fn replay_boundary_malformed_patch_does_not_read_any_row_id() {
        #[derive(Clone, Serialize, Deserialize)]
        struct GuardedRow {
            id: String,
        }

        impl Row for GuardedRow {
            fn id(&self) -> &str {
                assert_ne!(self.id, "unreachable", "malformed history must not call Row::id");
                &self.id
            }
        }

        let feed = Feed::<GuardedRow>::follow("g7", 12, []);
        for tail in [r#",{"op":"invalid"}]}"#, r#",{"op":"upsert","id":"later","value":{}}]}"#, r#"],"seq":12}"#, r#"]} null"#] {
            let malformed =
                format!(r#"{{"seq":12,"changes":[{{"op":"upsert","id":"unreachable","value":{{"id":"unreachable"}}}}{tail}"#);
            assert!(matches!(feed.backfill([malformed]), Err(ApplyError::Invalid(_))), "{tail}");
            assert!(feed.lock().log.is_empty(), "{tail}");
        }
        let valid = r#"{"seq":12,"changes":[{"op":"upsert","id":"ok","value":{"id":"ok"}}]}"#;
        assert_eq!(feed.backfill([valid.into()]), Ok(1));
    }

    /// JSON text a row keeps as its sender wrote it (`RawValue`) may break its lines, and an
    /// event's `data:` ends at each: a subscriber gets the patch whole, listening or resuming.
    #[tokio::test]
    async fn a_line_break_in_a_rows_raw_json_does_not_cut_its_patch() {
        #[derive(Clone, Serialize)]
        struct Doc {
            id: String,
            body: Box<serde_json::value::RawValue>,
        }

        impl Row for Doc {
            fn id(&self) -> &str {
                &self.id
            }
        }

        for gap in ["\n", "\n\n", "\r", "\r\n"] {
            let feed = Feed::<Doc>::follow("g7", 0, []);
            let since = || Since(Some(Cursor::new("g7", 0)));
            let mut listening = feed.live(since()).into_body();
            assert_eq!(read_events(&mut listening, 1).await, "retry: 1000\n\n");
            let body = serde_json::from_str(&format!(r#"{{"note":"hi",{gap}"n":1}}"#)).unwrap();
            feed.write(|tx| tx.insert(Doc { id: "d1".into(), body }));
            let event = concat!(
                "event: patch\nid: g7-1\n",
                r#"data: {"seq":1,"changes":[{"op":"upsert","id":"d1","value":{"id":"d1","body":{"note":"hi","n":1}}}]}"#,
                "\n\n"
            );
            assert_eq!(read_events(&mut listening, 1).await, event, "{gap:?}");
            assert_eq!(read_events(&mut feed.live(since()).into_body(), 2).await, format!("retry: 1000\n\n{event}"), "{gap:?}");
        }
    }

    /// Nor does a follower take one from a log written elsewhere, whichever character breaks it.
    #[test]
    fn a_follower_refuses_a_patch_of_two_lines() {
        for end in ["\n", "\r"] {
            let (feed, _) = followers();
            let refused = Err(ApplyError::Invalid("patch JSON must be one line".into()));
            let at = |seq| patch(seq, "i1", 5).replace(",\"changes\"", &format!(",{end}\"changes\""));
            assert_eq!(feed.apply(&at(11)), refused, "{end:?}");
            assert_eq!(feed.backfill([at(10)]).map(|_| Applied::Applied), refused, "{end:?}");
            assert!(feed.lock().log.is_empty());
        }
    }

    /// serde reads a change's value through a buffer `RawValue` cannot be read from, so a follower
    /// takes no patch of a row that has one, live or from the log, though the row alone reads. That
    /// is how it has been, held here since the guide says it, and not what it ought to be.
    #[test]
    fn a_follower_refuses_a_patch_whose_row_has_raw_json() {
        #[derive(Clone, Serialize, Deserialize)]
        struct Doc {
            id: String,
            body: Box<serde_json::value::RawValue>,
        }

        impl Row for Doc {
            fn id(&self) -> &str {
                &self.id
            }
        }

        let row = r#"{"id":"d1","body":{"n":1}}"#;
        let doc: Doc = serde_json::from_str(row).unwrap();
        let json = patch_json(1, &[Change::Upsert { id: "d1", value: &doc }]);
        assert_eq!(json, format!(r#"{{"seq":1,"changes":[{{"op":"upsert","id":"d1","value":{row}}}]}}"#));
        let feed = Feed::<Doc>::follow("g7", 0, []);
        assert!(matches!(feed.apply(&json), Err(ApplyError::Invalid(_))));
        assert!(matches!(feed.backfill([json]), Err(ApplyError::Invalid(_))));
        assert_eq!(feed.seq(), 0);
        assert!(feed.lock().log.is_empty());
    }

    #[test]
    fn retained_keys_borrow_plain_strings_and_keep_patch_acceptance() {
        let plain = r#"{"seq":12,"changes":[{"op":"upsert","id":"i1","value":{"id":"i1","n":3}}]}"#;
        let patch: RetainedPatch<'_, Item> = serde_json::from_str(plain).unwrap();
        assert!(matches!(patch.changes.as_slice(), [RetainedOp::Upsert { id: Cow::Borrowed("i1"), .. }]));
        for json in [
            plain,
            r#"{"changes":[{"value":{"id":"i1","n":3},"id":"i\u0031","op":"upsert"}],"seq":12}"#,
            r#"[12,[{"op":"remove","id":"i1","value":{"ignored":true}}]]"#,
            r#"{"seq":12,"changes":[{"op":"upsert","id":"split","value":{"id":"i1","n":3}}]}"#,
            r#"{"seq":12,"changes":[{"op":"remove","id":"i1","id":"i2"}]}"#,
            r#"{"seq":12,"changes":[{"op":"remove"}]}"#,
        ] {
            let owned = Patch::<Item>::parse(json).and_then(|p| check_patch_row_ids(&p).map(|()| p.seq));
            match owned {
                Err(ApplyError::Invalid(_)) => {
                    assert!(matches!(retained_seq::<Item>(json), Err(ApplyError::Invalid(_))), "{json}")
                }
                _ => assert_eq!(retained_seq::<Item>(json), owned, "{json}"),
            }
        }
    }

    #[test]
    fn replay_boundary_backfill_frame_matches_live_published_bytes() {
        let feed = Feed::<Item>::follow("long_epoch", u64::MAX, []);
        let short = r#"{"seq":12,"changes":[]}"#;
        let large = format!(r#"{{"seq":12,"changes":[{{"op":"remove","id":"{}"}}]}}"#, "\u{5b57}".repeat(8192));
        for seq in [0, 1, 9, 10, 999, 1000, u64::MAX] {
            for json in [short, &large] {
                assert_eq!(feed.backfill_frame(seq, json), feed.frame(seq, json));
            }
        }
    }

    /// Backfill takes what [`Feed::apply`] would have: patches of one line.
    #[test]
    fn a_backfilled_patch_is_one_line() {
        let feed = Feed::<Item>::follow("g7", 1, []);
        let split = "{\"seq\":1,\n\"changes\":[]}";
        assert!(matches!(feed.backfill([split.into()]), Err(ApplyError::Invalid(_))));
        assert!(feed.lock().log.is_empty());
        assert_eq!(feed.backfill([patch(1, "i1", 1)]), Ok(1));
    }

    #[test]
    fn replay_boundary_empty_backfill_at_the_last_sequence() {
        let feed = Feed::<Item>::follow("g7", u64::MAX, []);
        assert_eq!(feed.backfill([]), Ok(0));
    }

    #[tokio::test]
    async fn replay_boundary_backfill_keeps_noncanonical_json_bytes() {
        let feed = Feed::follow("g7", 12, [Item { id: "i1".into(), n: 3 }]);
        let json = r#"{ "changes": [{"value":{"n":3,"id":"i1"},"id":"i\u0031","op":"upsert"}], "seq":12 }"#;
        assert_eq!(feed.backfill([json.into()]), Ok(1));
        let mut replay = feed.live(cursor(&feed, 11)).into_body();
        assert_eq!(read_events(&mut replay, 2).await, format!("retry: 1000\n\nevent: patch\nid: g7-12\ndata: {json}\n\n"));
    }

    #[tokio::test]
    async fn replay_boundary_backfill_replays_a_suffix_ending_at_the_last_sequence() {
        let feed = Feed::follow("g7", u64::MAX, [Item { id: "i1".into(), n: 13 }]);
        let before = patch(u64::MAX - 1, "i1", 12);
        let last = patch(u64::MAX, "i1", 13);
        assert_eq!(feed.backfill([before.clone(), last.clone()]), Ok(2));
        let mut replay = feed.live(cursor(&feed, u64::MAX - 2)).into_body();
        let replay = read_events(&mut replay, 3).await;
        assert!(replay.contains(&before) && replay.contains(&last), "{replay}");
    }

    #[tokio::test]
    async fn reset_sends_sync_and_ends_live_streams() {
        let (a, _) = followers();
        let mut body = a.live(Since(Some(Cursor::new("g7", 10)))).into_body();
        assert_eq!(read_events(&mut body, 1).await, "retry: 1000\n\n");
        a.reset(20, [Item { id: "z".into(), n: 0 }]);
        assert_eq!(read_events(&mut body, 1).await, "event: sync\ndata: {\"reason\":\"cursor-expired\"}\n\n");
        assert!(body.frame().await.is_none(), "stream ends after sync");
        assert_eq!((a.seq(), a.read(|r| r.len())), (20, 1));
    }

    #[tokio::test]
    async fn a_late_follower_backfills_recent_patches_and_resumes_older_cursors() {
        let (a, _) = followers();
        let patches: Vec<String> = (11..=14).map(|seq| patch(seq, "i1", seq as i32)).collect();
        for json in &patches {
            a.apply(json).unwrap();
        }
        // `late` loads its rows at 14, after `a` served patches 11..=14.
        let late = Feed::follow("g7", 14, a.read(|rows| rows.values().cloned().collect::<Vec<_>>()));
        let cursor = || Since(Some(Cursor::new("g7", 12)));
        assert!(body_text(late.live(cursor())).await.contains("cursor-expired"), "nothing to replay yet");
        assert!(late.backfill(patches[..3].to_vec()).is_err(), "must end at the feed's seq");
        assert!(late.backfill([patches[1].clone(), patches[3].clone()]).is_err(), "must be consecutive");
        assert_eq!(late.backfill(patches[2..].to_vec()), Ok(2));
        assert_eq!(late.backfill(patches[..2].to_vec()), Ok(2), "older ones go in front");
        let mut from_a = a.live(cursor()).into_body();
        let mut from_late = late.live(cursor()).into_body();
        let (from_a, from_late) = (read_events(&mut from_a, 3).await, read_events(&mut from_late, 3).await);
        assert!(from_late.starts_with("retry: 1000\n\nevent: patch\nid: g7-13\n"), "{from_late}");
        assert_eq!(from_late, from_a, "the late follower replays the same bytes");
    }

    #[tokio::test]
    async fn a_limiter_caps_streams_per_key_until_they_end() {
        let feed = feed();
        let limiter = Limiter::new(2);
        let first = feed.live_with(Since(None), limiter.acquire("u1").unwrap());
        let second = limiter.acquire("u1").unwrap();
        assert!(limiter.acquire("u1").is_none(), "third stream for u1 refused");
        assert!(limiter.acquire("u2").is_some(), "other keys are independent");
        assert_eq!(limiter.open("u1"), 2);
        drop(second);
        assert_eq!(limiter.open("u1"), 1);
        drop(first);
        assert_eq!(limiter.open("u1"), 0, "dropping the response body releases its permit");
        assert!(limiter.open.lock().unwrap().is_empty(), "a key with no stream open is not remembered");
    }
}
