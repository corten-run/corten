# <a id="choice-cluster-feed-subjects"></a>**Cluster feed keys use literal NATS subjects, not encoded names; the relay drops invalid legacy keys and publishes reload markers for size refusals.**

[Back to the design index](../design.md#choices)

Corten requires nonempty dot-separated tokens
without whitespace, control characters, `*` or `>`. This is stricter than the broker: it may
accept an embedded `*` or a non-breaking space, but the documented naming rules reserve
wildcards and exclude whitespace. Control characters are not useful in names, and Postgres
cannot store NUL. UTF-8 and multiple tokens are allowed. The existing subjects for valid keys
do not change.

Keys are limited to 1,024 bytes and the subject prefix to 255. These bounds leave room
for a 2,729-byte custom reply inbox prefix, a dot and a 22-byte token, and 64 bytes of
publish framing in NATS's default 4,096-byte control line. The key fits the feed primary
key and the outbox `(feed, seq)` entry under the
Postgres B-tree limit on standard 8 KB pages without depending on compression.
`create_feed` and `begin` return `InvalidFeedKey` before doing SQL. `Cluster::feed` checks
before loading an uncached key, returning `None` for an invalid one; only validated keys
get cache entries. `Cluster::start` checks both the subject prefix and the generated reply
inbox before changing the database or starting background work. NATS does not advertise
its control-line limit, so deployments that change it set `Options::max_control_line` to
match the lowest server limit the client can encounter.

The control-line budget is separate from the payload limit. Starting with async-nats
0.53, the client's cached payload limit follows later server INFO messages as well as
the handshake. The client cannot ask for a fresh limit, and an INFO is not a per-publish
measurement of what JetStream will accept.

The relay uses the same check, independent of the client or broker, for rows that an old
version or external SQL could have queued. It marks an invalid row done with the existing
`published_at` marker, logs the row ID and key at error level, and continues without
sending the patch. The marker means done, not delivered, in this case. Ordinary pruning
can remove the row; the app's committed data is not changed. A server with a lower
control-line limit than the one configured in Corten can still reject a publish.

JetStream's `10054` acknowledgement and the client's `MaxPayloadExceeded` before
sending both identify one refused publish. Neither requires giving up notification
delivery, even when the connection's limit is stale and the broker would accept the
patch. The relay sends an empty message on the patch's subject with its `Feed-Generation`
and `Nats-Msg-Id`, and a `Corten-Reload` header containing the decimal feed sequence.
NATS provides headers and deduplication but no feed invalidation signal; the single
cluster-only header carries that signal without changing the feed's patch or SSE format.
A same-generation marker at or below the follower's loaded sequence is redundant;
otherwise it reloads from Postgres, including when the marker arrives during a load.
An old follower drops a same-generation marker as invalid JSON and can stay stale until
a gap or other reload. Other generations still use the existing generation mismatch path.

The relay sends markers after the batch's patch attempts, so a later patch may already
have revealed the gap. It marks acknowledged rows done in one batch, even when another
row's marker cannot be sent or acknowledged. Marker sends and acknowledgements share a
deadline of half the lease from its last renewal, leaving time to retire acknowledged rows.
The failed row stays pending and takes one slot on a retry; a full batch with nothing to
retire can stall the queue. The broker and stream limits must fit the longest key plus up
to 152 bytes of marker headers, the relay's term
([Choice 99](099-cluster-relay-terms.md)) among them. Within JetStream's configured
deduplication window from first acceptance, the shared ID deduplicates retries of either the original patch or its
marker. A duplicate acknowledgement retires the row but does not identify which
representation was first accepted; outside the window both can be stored. The
application write remains committed and the outbox body stays available for replay
and inspection until ordinary pruning.

The relay pipelines a batch of up to 256 patches, even when every patch belongs to one
feed, draining ready acknowledgements while it sends. It uses one NATS reply subscription
while holding the relay lease, allocating a distinct range of reply slots to each patch or
marker batch. Replies do not have to arrive in order. Successful batches reuse the
subscription without another subscribe or flush; a batch with unresolved replies closes
the inbox before a retry can use a new one. Losing the lease or cancelling the relay also
closes the inbox. No unanswered publish leaves a registration in the client's multiplexer.
The longest slot suffix fits in the existing control-line reserve.
The client does not expose its subscription capacity. A tiny queue can drop replies
during a burst. If some patch replies arrive but others time out, the whole pipelined
selection is retried, adding broker work even when JetStream deduplicates by message ID
within its configured window. For the rest of that relay publisher's lifetime, patch
batches keep only one reply outstanding, which fits any positive queue capacity without
using more broker subscriptions. A serial pass uses the renewal interval to limit new
sends, bounds in-flight waits by the lease, and retires acknowledged rows before
continuing the pending rows on later passes. Marker batches can also retire replies
that arrived without waiting for an identically sized retry to succeed.
A broker's connection-wide `Maximum Payload Violation`
or disconnect identifies no publish; the relay retries all selected rows on a pipelined send
or acknowledgement failure and does not force a reconnect. Later patches can overtake a
failed one in JetStream; followers recover as described in the
[relay stream-order limit](../design.md#limit-relay-stream-order).

Not chosen: encoding arbitrary keys (a new wire mapping and migration of valid subjects),
restricting keys to ASCII, or introducing a separate quarantine and repair path for rows
no supported app can publish. Checking only new keys leaves the pre-upgrade relay failure
in place. Using async-nats 0.53's JetStream publish acknowledgements retains one reply
registration per unanswered publish, even after the acknowledgement future is
dropped. Subscribing per batch adds subscribe and unsubscribe commands even for a single
update; subscribing per reply slot can exceed the broker's connection subscription limit.
Using `Subject::is_valid` would copy the key
and accept whitespace outside the framing bytes. Dropping a refused notification leaves a
loaded feed stale if no later patch arrives; retrying the same oversized body can keep the
feed stale and block the relay's ordinary pending scan. A per-feed hold adds an index to
every append and can make selecting work for unrelated feeds slow. A separate queue would
not put a patch back in its original stream position. Refreshing a shared client to confirm its
cached limit disrupts followers and other publishers, and a fresh connection's limit
would still not be an acknowledgement. Discarding the queued publishes on connection loss
is not an operation async-nats 0.53 exposes. Dropping a handle does not cancel the connection
task, `force_reconnect` queues a command, and `drain` flushes pending work. A fresh client
per lease or batch would need the caller's connection configuration and still would not
prevent its queue from crossing a socket failure. `max_reconnects(0)` means unlimited;
positive limits count consecutive connection attempts and reset after success.
Waiting for an acknowledgement between rows of the same feed serializes a hot backlog on
broker round trips. JetStream's `Nats-Expected-Last-Subject-Sequence`
compares the most recent stored message on a subject by its stream-wide sequence, not by
Corten's feed sequence or message ID. Unrelated publishes can advance the stream, so the
relay still needs the preceding patch's or marker's actual broker sequence before it can
guard the next one. It would have to track that sequence per subject and recover it after
failover or retention. The subject check can also reject a retry before message-ID
deduplication sees it. `Nats-Expected-Last-Msg-Id` checks the entire stream, not one feed.

Stands on: platform (the [NATS subject rules](https://docs.nats.io/nats-concepts/subjects)
exclude whitespace and reserve wildcards for subscriptions, the
[NATS server configuration](https://docs.nats.io/reference/config/) defaults to a 4 KB
control line, [JetStream message deduplication](https://docs.nats.io/learn/jetstream/publishing#avoiding-duplicate-writes)
uses a configured window, and [Postgres B-tree entries](https://www.postgresql.org/docs/16/btree-intro.html)
fit only about a third of a page;
[JetStream's size check](https://github.com/nats-io/nats-server/blob/v2.15.2/server/stream.go#L6663-L6674)
returns `10054` on that publish; its
[subject expectation check](https://github.com/nats-io/nats-server/blob/v2.15.2/server/stream.go#L6774-L6797)
uses the stored stream sequence and precedes
[message-ID deduplication](https://github.com/nats-io/nats-server/blob/v2.15.2/server/stream.go#L7020-L7044);
the [NATS broker](https://github.com/nats-io/nats-server/blob/v2.15.2/server/client.go#L2617-L2621)
sends a connection error without a subject or reply ID, and
[async-nats 0.53](https://docs.rs/crate/async-nats/0.53.0/source/src/connector.rs)
caches the limit from its handshake and later INFOs, and its
[publish queue](https://docs.rs/crate/async-nats/0.53.0/source/src/lib.rs) survives reconnect;
zero [maps to no reconnect limit](https://docs.rs/crate/async-nats/0.53.0/source/src/options.rs);
[client drain](https://docs.rs/crate/async-nats/0.53.0/source/src/client.rs) flushes pending work;
the connection handler drops messages when a subscription's queue is full);
reasoned (retrying cannot repair a key that fails a pure check; the compact marker fits
limits that refuse larger patches, provided they can carry the headers; the durable
app state does not depend on the delta being sent, and followers can reload it even
without a later patch); value (correctness and reliability first, early failure and a
small surface: README Values 4 and 6).

Revisit when: an app needs arbitrary text as a cluster key, the NATS server's default
control line or documented grammar changes, clients can identify an individual broker
refusal or reliably refresh the cached limit without reconnecting, JetStream provides a
standard invalidation signal, supported limits cannot carry the marker, or deployments need every
delta delivered or immediate recovery on old followers, the NATS client can abandon queued
publishes on socket loss, deployments need raw stream ordering, or JetStream can guard a
subject by a publisher-supplied predecessor ID without first waiting for the predecessor's
stream sequence. If the client exposes subscription capacity, bound the number of
outstanding replies directly. Use the client's JetStream publish API again when a released version
reclaims unanswered publish registrations without a healthy-path regression
([nats-io/nats.rs #1641 Prune abandoned requests from the multiplexer](https://github.com/nats-io/nats.rs/pull/1641)).

Last checked: 2026-12-16, the `corten-cluster` integration tests at `5647a65f20` on
PostgreSQL 19.0 and NATS 2.15.3 with async-nats 0.53.0 and the ordinary, TLS and capped
brokers set: 41 passed, and recovery after a partial timeout on the three-subscription broker
passed 20 runs in a row once its test proxy closed both sockets on the first EOF
([#3390 corten-cluster's capped-subscription retry test fails about two runs in five](https://github.com/corten-run/corten/issues/3390));
2026-11-20, the `corten-cluster` integration tests at `4225a2837` on
PostgreSQL 19.0 and NATS 2.15.3 with async-nats 0.53.0 and SQLx 0.8.6: 36 passed, the opt-in
TLS and capped-subscription tests among them returning early without their brokers, and the
four `#[ignore]`d benchmarks not run. A generated 1,024-byte key was inserted into both
`corten_feeds` and `corten_outbox`, both types of size refusals reloaded followers, and a
follower recovered after a broker disconnect;
2026-11-19, async-nats 0.53.0's reply map and subscription cleanup,
real JetStream retries with publish acknowledgements suppressed and then restored, a full
batch on a 64-reply subscription, recovery after a partial timeout with a three-subscription
broker limit and a 64-reply queue, and the relay throughput, follower latency and
missing-ack RSS tests;
2026-11-18, async-nats 0.53.0's INFO and reconnect handling and the
`corten-cluster` integration tests on Postgres 16.13 and NATS 2.15.2 with 0.53.0,
including both types of size refusals and follower recovery after a broker disconnect;
2026-11-18, `corten-cluster` integration tests on Postgres 16.13 and
NATS 2.15.2 with async-nats 0.52.0: both refusals publish markers while retaining the
patch in Postgres. Ready and loading followers reload a refused tail, then apply the
next patch normally, while a cold follower reads the committed state. A refused marker does
not stop unrelated rows crossing a batch boundary. With one marker acknowledgement
withheld, the acknowledged rows retire first. A retry retires the remaining row once
acknowledgements resume. The longest marker overhead measured 135 bytes. Retries
deduplicate in both orders without reconnecting. After a real broker disconnect, the batch
remains pending for retry and a queued later patch reaches JetStream before retry. The
follower reloads from Postgres, ignores a stored repeat and at-or-behind markers, and
delivers the next write as a normal patch on its live stream;
2026-11-17 at `056964945`, subject rules and control-line configuration.
