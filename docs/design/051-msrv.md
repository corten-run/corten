# <a id="choice-msrv"></a>**The Rust floor moves for a needed dependency fix, not for freshness alone.**

[Back to the design index](../design.md#choices)

The minimum supported Rust version (MSRV) is the oldest compiler Corten promises to
build on, including the workspace's examples and all-feature/all-target CI check. It is
not a recommendation to stay off newer stable Rust. Move it when a dependency release
Corten needs for correctness, security or a maintained line requires a newer compiler,
and record that dependency and need here. Keep the new floor at a Rust release at least
about six months old at the time of the move. An urgent correctness or security fix that
needs a newer compiler reopens this Choice rather than silently bypassing that guard.

The floor is now Rust 1.89, released 2025-08-07, more than six months before this move.
async-nats moves from 0.50.0 to 0.52.0: a received carriage return in a header value
could panic a subscriber's connection task, so a publisher could stop its subscribers.
0.52 fixes that; 0.51 also fixes spurious missing heartbeats and pull-consumer hot loops
and bounds JetStream API requests. These affect the cluster's feed path. Both releases
require Rust 1.89. There is no claim that 0.50 is abandoned: its missing fixes suffice.
async-nats 0.53 keeps Rust 1.89 and fixes how the client requires TLS and trusts server
discovery. `Cluster::start` takes the app's `async_nats::Client`, so staying on 0.52
would prevent an app from taking those fixes.
SQLx stays on 0.8.6. None of the Postgres, pool or TLS fixes in 0.9.0 is needed on
corten-cluster's paths (Stands on, reasoned), but 0.9.1 fixes a pool race that applies
to listings-feed. Returning a connection makes it available before incrementing the idle
count. A concurrent checkout can decrement a zero count, and if maintenance reads the
wrapped count, it spins on a runtime worker
([#1673 SQLx 0.8.6 can spin a listings-feed worker in pool maintenance](https://github.com/corten-run/corten/issues/1673)).
Only that maintenance loops on the count, and a pool with neither an idle nor a lifetime
limit never starts it. So listings-feed, auction-room and the start pages open their pools
with both limits off, and [the guide](../guide/app.md#sqlx-pool-sweep) tells an app to. For a
database server it checks the limits as a connection is taken instead, so an idle one past
them stays open until then. That costs an app a few lines,
where the fixed release would cost every app a newer compiler and a private fork would be
Corten's to maintain. SQLx 0.9.1 or later, once the floor can move to Rust 1.94, or a
backport that builds on the floor, takes those lines out again.

auction-room keeps SQLx's bundled SQLite, which RUSTSEC-2026-0459 reports: SQLite before
3.54.0 can return stale process memory when a process opens a database file together with
a `-wal` file that a less trusted party wrote. auction-room opens only the file its
operator names in `DATABASE_URL`, never one a user supplies, so it is not exposed, and its
README says not to copy it to open such files.
SQLx 0.9.1 now allows the fixed bundled libsqlite3-sys, but requires Rust 1.94.
Keep the workspace floor at 1.89: although 1.94 meets the age guard, this example does
not open untrusted database files, and upgrading it would raise the floor even if
corten-cluster stayed on SQLx 0.8. Linking a system SQLite 3.54.1 built from sqlite.org
was tried and rejected: it cost libclang, a C build and a download in every CI job and a
patched SQLite for every contributor, and a version-only scan still flagged the crate.
A scan of `Cargo.lock` reports the advisory; this paragraph is the exception, not an audit ignore.

Stands on: platform (crates.io declares Rust 1.89.0 for async-nats 0.51.0 through 0.53.0,
and Rust 1.94.0 for SQLx 0.9.0 and 0.9.1; the
[async-nats changelog](https://github.com/nats-io/nats.rs/blob/async-nats/v0.52.0/async-nats/CHANGELOG.md)
describes the header panic and JetStream fixes, and the
[0.53.0 release notes](https://github.com/nats-io/nats.rs/releases/tag/async-nats%2Fv0.53.0)
describe the TLS and discovery fixes); platform (sqlx-sqlite 0.8.6 requires
libsqlite3-sys 0.30.1 and [0.9.1 allows `>=0.30.1, <0.41.0`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/Cargo.toml); the
[SQLite advisory](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) fixes the bundled
source in libsqlite3-sys 0.39.0 / SQLite 3.54.0 and exposes only a process that opens a
database, with its `-wal`, that a less trusted party could have written); bet (apps can
move to a compiler about six months old at little cost but should not be forced onto a
just-released one by a routine dependency refresh; nothing here measured that);
reasoned (requiring a named fix keeps the build promise useful without making it a
reason to retain a known failure; auction-room's only database is the file its operator
names in `DATABASE_URL`, `src/main.rs` and its Dockerfile; corten-cluster needs none of
the Postgres, pool or TLS fixes in the [SQLx 0.9.0 changelog](https://github.com/launchbadge/sqlx/blob/v0.9.0/CHANGELOG.md)
(numbers are SQLx pull requests): it takes the app's `PgPool` and never calls `Pool::close` (#3952, close returning before its
connections closed), builds no connect options (#3800, escaping `PgConnectOptions::options`),
decodes no `rust_decimal` or JSON (#3919 and #4158, panics on an overflowing decimal and a
bad JSONB version byte), takes no `PgAdvisoryLock` (#4199; its migration lock is
`pg_advisory_xact_lock` in a transaction) and prepares only persistent statements
(#3863); #4006 (SCRAM's SHA-256 moved off the async executor) and #4201 (SASLprep, so some
non-ASCII passwords are accepted) touch only opening a connection, which it does at start,
on relay election and when the pool grows: without them a runtime worker is held for one
hash, and such a password is refused at start, where its operator sees it; it enables no TLS feature, so #4251 (a TLS socket that could wait on one
direction forever, reported on MySQL over TLS on macOS) is not in its build, but an app
that reaches Postgres over TLS enables that feature itself and, because `Cluster::start`
takes SQLx 0.8's `PgPool`, stays on 0.8 without it; the remaining Postgres entries cover
geometric types, `.pgpass` handling and query macros, which it does not use);
platform (SQLx 0.8.6's [return and checkout](https://github.com/transact-rs/sqlx/blob/v0.8.6/sqlx-core/src/pool/inner.rs#L192-L213)
can underflow `num_idle`, and its [maintenance sweep](https://github.com/transact-rs/sqlx/blob/v0.8.6/sqlx-core/src/pool/inner.rs#L539-L555)
uses the count as its loop bound and [is not started without a limit](https://github.com/transact-rs/sqlx/blob/v0.8.6/sqlx-core/src/pool/inner.rs#L503-L523);
[transact-rs/sqlx #4289 fix(pool): prevent num_idle underflow that wedges maintenance in a CPU spin](https://github.com/transact-rs/sqlx/pull/4289)
shipped in 0.9.1); measured (a program apart from Corten: SQLx 0.8.6, two connections, 64 tasks
taking and returning them on 24 worker threads and 3 CPUs for 5 s, then 2 s idle. With a sweep
asked for every 50 µs, in place of the default 10 minutes, one core stayed busy after the load in
9 of 9 runs on SQLite in memory and 1 of 6 on PostgreSQL 19. With both limits off, none did in 6
runs on each, nor in 8 and 6 with a check like the guide's. The count still wrapped in those
SQLite runs, and nothing looped on it);
value (small surface and deliberate dependencies, verified rather than assumed: Values 6
and 9).

Revisit when: a SQLx release that builds on the Rust floor allows libsqlite3-sys 0.39 or
later, any Corten crate or example opens a database another party could write, another
advisory is published against the bundled SQLite auction-room builds, SQLx's TLS hang
(#4251) is reported on Postgres, a pool without the two limits spins,
a maintained backport of the pool fix builds on the floor, the floor reaches 1.94,
an app on corten-cluster needs another SQLx 0.9 fix, or a held dependency line needs a
correctness or security fix or loses maintenance, the Rust floor moves for another needed
dependency, or an urgent fix requires a compiler less than about six months old. Re-read
release notes, compiler requirements and advisories before moving either driver, and
record the reason and the new floor here with its checked build.

Last checked: 2026-11-18, crates.io metadata for async-nats 0.53.0 and SQLx 0.9.1,
sqlx-sqlite 0.9.1's manifest, RUSTSEC-2026-0459 and async-nats 0.53.0's release notes;
2026-12-25, crates.io's SQLx releases (no 0.8 after 0.8.6; 0.9.1 the newest, on Rust 1.94),
the 0.8.6 pool's source and the runs above, on `5f7fe21d3`;
2026-11-14, crates.io metadata for SQLx 0.8.6 and 0.9.0, sqlx-sqlite 0.8.6
and 0.9.0 and async-nats 0.51.0 and 0.52.0, their release notes, Rust 1.89.0's release
date and RUSTSEC-2026-0459, against `7d232f93d`; 2026-11-14, the SQLx 0.9.0 changelog's
Postgres, pool and TLS fixes against corten-cluster's SQLx use, on `f776b350d`.
