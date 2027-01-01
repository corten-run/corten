# <a id="choice-cluster-relay-terms"></a>**A cluster follower applies a patch only when its own database shows that its relay sent it.**

[Back to the design index](../design.md#choices)

Two deployments can meet on one JetStream stream, since every app starts with the same stream
and prefix, and one's database can be a restored copy of the other's, with the same feed keys,
generations and sequences. Each time a relay takes the lease, Postgres makes a random term. The
relay writes it after its name in the lease row, holds a session advisory lock on it while it
leads, and ends its message IDs with it, so two databases' patches are never duplicates of each
other to JetStream. A follower that meets a new term asks its database whether that lock is
held. A lock belongs to a session, so no copy has it, however the copy was made and also when it
is loaded under a running app. A follower remembers a proven term, so an ordinary patch costs
17 bytes and a string comparison.

A message under any other term is not applied, because its rows may be another database's, and
not just dropped, because it may be this one's: a relay's last messages can arrive after it gave
the lease up, and Postgres can be slow to answer. A row is committed before it is sent, so the
follower compares the feed with Postgres instead. A task beside the consumer asks about all such
feeds in one query, at most once per quarter of `Options::lease`, and a feed that a quarter
later still lacks what Postgres had then reloads. Another database's messages thus cost a
bounded number of queries, and no reload.

A relay that fails an attempt gives the lease up and may take it again. It keeps its term, so
that JetStream still drops the retry's copies, only if the lease row is exactly as its own
release left it. Another relay, a release that failed, a restore, or a failover that lost the
release makes a new term. So does a lock that another session still holds, for which the relay
does not wait. The relay also reads and retires outbox rows on the connection that holds the
lease and the lock, so it cannot send a new primary's rows under the term it had on the old one. One message ID therefore never names two rows.

A relay of 0.7.0 or older sends no term and writes its name alone. A follower takes unmarked
messages while the lease is such a relay's and has been seen renewed, which a copied one is not.

Not covered: an old primary that lives on after a failover, with its relay connected. Followers
that already knew its term go on taking its patches, as they did before terms.

Not chosen: an owner written in the stream's metadata and checked at startup, or a stored
database ID on each message. Whatever a database stores is in its copy, and what it does not
store (system identifier, OID, timeline, address) is either equal in a snapshot or changed by an
upgrade, a restore or a failover. So a start check either admits the copy or locks out a
database that moved. Nor a term proven by the lease row alone: a copy has the row, and to wait
for a renewal delays every relay change. Nor new default names: in a rolling deploy one relay
would publish to one of the two streams, and the followers on the other would miss every patch.
Refusing to start when another database's patches arrive would let one deployment stop another;
a warning names the stream instead.

Stands on: reasoned (a row is committed before it is sent, so a comparison with Postgres covers
a message that is not applied); measured (the crate's tests; dumps and base backups loaded into
new and into running deployments; a rolling deploy from 0.7.0 and back, with writes throughout;
`relay_throughput` takes as many user instructions as before terms, medians of 13 alternated
runs of each build); platform (Postgres advisory locks end with their session, are local to one
database and are not in dumps, backups or replicas. The session is the relay's own only on a
direct connection or behind a pooler in session mode, which `LISTEN` needed before terms too: in
transaction mode a lock can stay on a server connection the relay does not get again, and the
lease moves on without it. JetStream deduplicates by message ID across a whole stream;
`gen_random_uuid()` is in every supported Postgres); value (correctness first and
nothing to configure: README Values 4 and 6).

Revisit when: relays of 0.7.0 or older no longer need to work beside new ones (unmarked messages
then need no rule of their own), the cluster's defaults change in a release that already breaks
rolling deploys, or JetStream offers a publisher identity that followers can check.

Last checked: 2026-12-25, the `corten-cluster` integration tests on PostgreSQL 19 and NATS
2.15.3.
