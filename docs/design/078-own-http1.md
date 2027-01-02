# <a id="choice-own-http1"></a>**Corten's own HTTP/1.1 connection serves `App` and standalone `Server` by default. It reads requests and bodies, keeps the documented HTTP/1.0 behavior, and commits only explicitly enabled protocol switches and `CONNECT` tunnels. There is no runtime fallback to hyper.**

[Back to the design index](../design.md#choices)

Hyper and its Tokio adapter remain dev-dependencies for the
differential reference. The app guide is the client-facing contract; `h1.rs`, its head and
body modules, and the fixed tests own implementation bounds.

The native writer may use the planned JSON and text path described by [Choice 28](028-fixed-stages.md).
It emits the same fixed policy fields, one negotiated `Content-Encoding` where compression
applies, and the ordinary length, date and close rules. A response outside the eligible shape
uses the ordinary encoder. App and standalone services share framing, request-target and
transport checks, but standalone has no App host allowlist, same-origin policy, response
policy or deadline. Standalone here is a tower service on a `Server`: an `App`, its
`Router` or an API with no `App` (`Router::of`) given to a `Server` is served as `serve` serves an
app, on the app's side of every sentence below. Readiness is required before dispatch. While readiness is pending, a
finished answer may flush; at shutdown or idle expiry a still-pending readiness sends empty
503 with private no-store and closes. A complete head that is ready on the boundary may
dispatch. Corten drops response trailers and uses standard reason phrases. It never changes a
raw 101 into a switch without the required acceptance: CONNECT gets 501, and any other
request an empty 500 and a closing connection, whether it offered a switch or not. The only
101 sent is a committed switch, by one rule for App and standalone: a 101 to a client that
asked for no switch names a protocol nobody will speak. Standalone makes the same offer, and
a Corten router inside the service is what can take it. The offer is made before the connection
can know whether a route takes it, so one that nothing takes costs a tower service 1,353
instructions and four allocations more than when standalone made none. That missed the counted
budget and, at +4.27% cycles, the +2% margin, and the maintainer accepted it on 2026-12-29
([#3821 Switch protocols for a tower service on a Server](https://github.com/corten-run/corten/pull/3821)).

Batching is the default. `App::strict_pipelining(true)` makes each next handler wait for the
previous final answer to be written and flushed. It does not prove that the client read the
answer or prevent retries. CONNECT is app-wide opt-in, after normal checks and middleware,
always in document mode. The target is host and port only. A path, absolute URL or `*`, bad
framing, an unadmitted success, a 101 or a 2xx without `Connect::tunnel` is refused. A
`Connect` is what the endpoint admitted, given to the handler of `App::connect` and to nothing
else, so a claim is written nowhere but there. It is no reader, which any route could ask for
and be refused on each request. Only an
admitted final 2xx hands over the flushed socket and buffered suffix without HTTP content or
framing headers. Standalone refuses CONNECT ([Limit 13](../design.md#limit-protocol-switch)). Every refusal
closes without another request.
The gate requires no unadmitted tunnel.

<a id="own-http1-half-close"></a>**Half-close and FIN.** A clean FIN alone does not cancel a
complete request (RFC 9112 section 9.6). The ordinary rule remains for finite answers and
unmarked streams, server-sent events included. An open-ended body marked with
`Body::ends_with_client` may be cut only after EOF, while the producer is pending and all output
is flushed. Corten marks the streams of its own that wait for their client to leave: a started
feed subscription (`FeedResponse` or `Body::wrap_feed`), `live_watch`, whose client gives up the
later values and the `end` sent if the channel's sender is dropped, and `corten dev`'s reload
stream. A `corten::live` stream is not marked, since it may be finite (a part sent when it is
ready); an app marks an endless one with `LiveResponse::ends_with_client`, which keeps the
response's extensions, and any other body with `Body::ends_with_client`. A generic body
replacement does not inherit the mark. Declared-length, whole, empty and `HEAD` bodies are
unaffected. A client that closes the whole plain TCP connection on Linux
is distinguished from a half-close only before an answer begins, after the request body is no
longer held, and when a handler is waiting behind known EOF. Corten flushes one `100 Continue`
of its own, once a connection, then asks the socket for a reset after 1 ms and at doubling waits
to the quiet bound. A reset drops the handler; a client still reading receives the `100` and its
answer, or two where it asked with `Expect: 100-continue` and its handler waits after reading
the body. The probe is not used
for HTTP/1.0, TLS, other transports, incomplete or active uploads, buffered hidden FINs,
relays that keep Corten's socket open, or browsers reaching examples through Docker's relay.
It is fixed-test evidence, not a browser or Mixed Production result. Cancelling on every FIN,
an app option for either rule, reading again for the reset, and waiting on an unprovided error
event were rejected because they either violate the half-close decision or need a second
transport path. The body mark is not cancellation on every FIN: every marked stream passes
the same response-started, pending-producer, flushed-output gate. Marking every
`corten::live` stream was rejected: its browser reader, an `EventSource`, never half-closes,
but another client that does would lose a finite stream's tail.

**Answer, framing and differential rules.** The gate compares Corten with hyper on the same
stream, including follow-up and close, masking only `Date`. Outside its listed differences,
bytes, status, acceptance, panic and liveness must match. Its listed classes are the bounded
head and body framing refusals, strict trailer and simultaneous length/coding handling,
capped empty lines and long methods, refused upgrades or CONNECT, complete answers after a
half-close, narrowly proved answers after hyper closes, the HTTP/1.0 final-answer token
difference, and the current transfer-coding refusals. A no-content `HEAD` or `304` with a
nondecimal `Content-Length` is refused when it would reach the wire; an HTTP/1.1 304 with no
body drops its lengths before the wire. Equal lengths are written once, and an HTTP/1.0
final-answer difference is allowed only after both sides accepted the complete request and
are independently committed to close. The transfer-coding rule accepts only a final bare
`chunked` item; a length alongside coding, HTTP/1.0 coding, another final item or an empty
leading item is refused. Head-limit 400 and 431 outcomes must close from the snapshot that
justifies them, and a complete HTTP/2 preface within the head budget closes silently.
Captured-input classes use bytes
accepted by that pipe, not bytes another pipe parsed; an isolated replay is not an original
capture. Hyper 1.13.1 is the reference. The judge owns exact predicates, pins and replay
requirements. It requires a whole valid answer, at most one decimal Content-Length and no
transfer coding in the HTTP/1.0 difference. Corten's own transfer coding is preserved rather
than decoded or relabelled.

Fixed tests cover larger buffers, bodied switches, injected IO errors, close and shutdown,
multiple connections, the committed CONNECT boundary, head-limit timing and the boundaries
the generator cannot reach. Generated streams do not cover every framing composition, split,
long body, malformed app response, arbitrary switched traffic, real scheduling, IO read
errors on hyper or a real TLS handshake and shutdown. The wrapped IO test is not TLS;
`h1_tls.rs` runs rustls. The hosted long gate uses seed 20261124 and nine additional
30,000-stream seeds for both feature sets, with the release suite and Request Cost checks on
the exact base and candidate trees.
A green constituent is not a green merge. There is no fallback now: a native failure is fixed
or the change causing it is reverted, and a release requires a passing long run on that
`main` tip. [#2365 The own HTTP/1.1 connection has no test over a real TLS handshake and shutdown](https://github.com/corten-run/corten/issues/2365)
tracked the boundaries the gate does not reach. Its last two are fixed tests: real TLS
(`h1_tls.rs`: the handshake, a request, a pipelined pair, a client's end with and without
`close_notify`, and the server's shutdown), and a binary body across reads (`h1_body.rs`).
Real scheduling stays outside the gate.

**Default conditions and accepted evidence.** Keep bounded handler run-ahead, body reads on
Corten's connection, independent security review with no open finding, the differential gate,
fixed boundary tests, no process-memory rise under the pipelining flood, common kernel socket
rules and limits, recorded container peak, and no attack above run-to-run variation. The
maintainer accepted the shared kernel rule and hyper's largest observed socket, not a common
measured per-socket maximum ([#2360 Corten's own HTTP/1.1 connection runs up to 219 handlers ahead of a client that reads nothing, and holds more memory under a pipelining flood: bound it by a count of requests before the switch can be the default](https://github.com/corten-run/corten/issues/2360)). Turn the default off if a condition fails. Remove the connection if an unholdable difference remains, hyper reaches the cost that justified the second connection, or one year passes after reversal without an app asking for it or progress toward the conditions.

On `4614847263`, HttpArena measured the pipelining-flood peak at 2,706 MiB for Corten and
2,564 MiB for hyper, and the tiny-chunk flood at 2,283 and 3,156 MiB, seven interleaved runs
each. The slowest new client in two liveness runs took 2.8 seconds with Corten against 1.6
and 1.8 with hyper. This is neither a latency win nor the original memory threshold.
[#2644 A new client waits longer under a flood of one-byte chunks on Corten's own connection](https://github.com/corten-run/corten/issues/2644)
tracked that wait and closed on 2026-12-12, once [#3104 Give the app at most two body pieces a poll on Corten's own connection](https://github.com/corten-run/corten/pull/3104)
had brought it below hyper's. The current fairness bound is two body pieces per poll (`PIECES`), with the
body end not counted as a piece. A piece also takes in the small chunks already read behind it,
up to `GATHER`, 64 bytes counted with their framing, and then fills the poll's count by itself.

**Growing the answer buffer.** When a copied piece does not fit, reserve for the new length
or twice the bytes already buffered, whichever is larger, rounding up to 256 bytes.
Leave the chunk ending out of the reservation to keep ordinary copies cheap, even though
appending those last two or seven bytes can double the buffer at a rounding boundary.
Cap the doubling at `OUT_KEPT` (16 KiB) so that `rest` need not free a buffer
that body pieces grew for a batch that fits. An answer's head is still written through
`Vec`, whose own doubling can pass 16 KiB and lose the buffer of some batches that fit. With a 310-byte head the 5,880- and 5,984-byte Marketplace
replies both fit in 6,400 bytes. Doubling the previous answer's room took 12,380 instead.

`FLUSH_AT` bounds **unsent** bytes before the next piece, not the length of the vector.
A partial write can leave a sent prefix shorter than `FLUSH_AT` until `poll_out` drains it.
Once the buffered length reaches 16 KiB, grow to room for two flushes or the actual need,
whichever is larger. Small pieces then reach the flush without growing every 256 bytes.

**Idle connections.** A connection that has waited for a request past `FREE_AFTER`, 6 seconds,
frees its two buffers where nothing is unread or unsent. The clock thread marks it, so a kept
request pays only for a look at the mark. Per-thread lists of freed buffers were rejected:
they save 320 to about 750 instructions on a connection that comes back and cost a median 55
on a new one, so they come out ahead only above about one return for every 6 to 14 new
connections, which no app is known to see.

**Memory and release waiver.** The controlled release comparison retained the six-slot small
response map and saved 656 live requested bytes per idle socket after one unstaged answer;
the other 56 historical bytes were wake, pending-write and shutdown-waker guarantees, not a
current object-size estimate. The concurrent-wake, flush and shutdown controls remain
required. On 2026-12-05 the maintainer waived the dedicated-host cycle reading for the default
at `3064be1fda`. That hosted Request Cost report measured `get` 16,625 versus 17,852
instructions and 13 versus 15 allocations, `post` 19,363 versus 22,512, `pipeline` 9,368
versus 10,678, and `close` 25,289 versus 27,226. It refused other allocation windows, so the
waiver is not a pass for the whole kit. The same head measured 35,338,400 versus 101,899,424
live bytes after one request and 22,621,024 versus 93,581,024 before any byte over 5,000 idle
connections. The earlier dedicated-host reading measured `post` -11.64% and `switch` -5.63%
and left `get` unread because its A/A pilot was ineligible. The deferred `get` condition later
passed at `fc9f13cc68` at -8.32% cycles, upper bound -8.01%, over 42 placements, establishing
the 3% reduction for that workload only. The maintainer also waived shipping a release before
removal ([#2846 Decide whether to remove hyper as a runtime dependency now that Corten's own connection is the default](https://github.com/corten-run/corten/issues/2846)).
These waivers do not change later request-path measurement rules.

`Conn::poll_head` and `Conn::poll_body` are `#[inline(always)]`. A connection loop is compiled
for each service type on each kind of stream. With one service in the binary each of the two
has one caller and the compiler inlines it; with a second service on `Server` it kept one
shared copy of each and called it, on `App`'s path too. On `main` at `b955dc5a11`, Request
Cost's probe with a tower service and a bare router on `Server` beside its `App` counted
`get` at 11,998 instructions a request against 11,919 without them, `pipeline` at 8,573
against 8,494 and `post` at 9,962 against 9,918. With both attributes the same probe counts
11,922, 8,496 and 9,917, and of the kit's 133 cases none is more than 0.08% above the probe
without the two services (`close`), with the allocations of every case equal
and the idle readings' live bytes equal over 5,000 connections. The connection's future is
632 bytes and a `Server` connection's task 1,272 with them, as the crate's tests print in a
debug build; the two functions are not `async`, so a future's layout does not depend on them.
At `d639d3f344` the attribute on `poll_head` alone left 29 of the 79 and on `poll_body`
alone 55, and `#[inline]` on both left all of them. The attributes add 7,968 bytes to the
probe's 8.8 million for its two further loops, so about 4 KB for each further service an app
serves on one stream type.
The kit's `server-tower-get` and `server-router-get` keep a second service in the probe, so
the figures of its other plain TCP cases show a call that comes back. The budget of 0.5% alone
does not always: by the counts above, losing `poll_body`'s attribute adds 27 instructions,
0.23% of `get` and 0.32% of `pipeline`, and losing `poll_head`'s adds 53, 0.62% of `pipeline`.
[The earlier Choice 78 text at the immutable measured commit](https://github.com/corten-run/corten/blob/928ec03291fb177c41103ba9617edd229735cccc/docs/design.md#L14946-L16229)
holds the run history, including superseded experiments, exact seed traces and per-pull
measurements.

Stands on: measured (at `200d049db6`, model one pass from each of the 500 starting
positions in `bench/marketplace/fixtures.mjs`, with a 310-byte head and 1 KiB to start.
Of powers of two from 64 to 4,096 bytes, 256 was the smallest rounding with one growth
in every pass: 500 growths in all against 635 at 128 bytes);
measured (the hosted Request Cost comparison at `3064be1fda`: fewer
instructions in `get`, `post`, `pipeline` and `close`, fewer allocations in `get`, and
fewer live bytes over 5,000 idle connections); measured (the earlier dedicated-host
placement run at `4614847263`: `post` and `switch` cost fewer cycles, and that run had no
qualifying `get` reading); measured (the deferred `get` gate on `fc9f13cc68`: -8.32% cycles
per request, upper bound -8.01%, A/A resolved over 42 placements after a sizing pilot);
measured (2026-12-16, Request Cost diagnostic windows at `800bf6458e` and `01c1b5a5b5`,
both with lock blob 84ed19d3b6 including `http` 1.6.0, repeat count not recorded:
self instructions per request in `HeaderName::from_bytes` fell from 147 on
`static-stale-range`, 333 on `switch` and 78 on
`json-write-browser` to zero on each. Zero means no separate self count, not necessarily
no inlined work); measured (both pinned long differential runs at `3064be1fda`);
measured (2026-12-26, Request Cost on one host, callgrind 3.26 and rustc 1.100.1: at
`b955dc5a11` the two always-inlined reads, three windows a case over the kit's 133 cases
with and without a second service in the probe, and the idle readings; at `d639d3f344` each
attribute alone over eleven cases, the cost by function of `get`, `pipeline` and `post`,
and the sizes the crate's tests print);
measured (the interleaved HttpArena comparisons at `4614847263`: lower sampled process
memory in the pipelining flood,
higher peak container memory in that flood, and the separate tiny-chunk-flood liveness result,
as reported above); measured (the tiny-chunk flood's new-client wait at `41a8bd30e` against
`9c117adaa` and v0.3.2 and at `84157f40c` against v0.3.2, and the request-cost counts of
`84157f40c` against `14397b31e` and of `41a8bd30e` against `9c117adaa`, as reported above);
measured (the request-cost counts of `a8af721afd`, gathering, against `6a5eb77a27`,
`49712a33d6` and `14397b31e`, and the tiny-chunk flood's new-client wait with gathering at 64
bytes against v0.3.2 and `49712a33d6`, and at 128 and 256 bytes, as reported above);
measured (`perf` of `fcff7788a7` against v0.3.2 under two header floods; the floods' new-client
wait, peak memory and `perf` cycles a request of `319eba147d` against main `0eabea992c`, with a
same-run A/A of main against itself; and request-cost's idle readings and counts of
`319eba147d` and `05e8fc00d5` against `0eabea992c`, with a local long-head case, and the
counts and syscalls of `9b626b97a6` against `33b9624579` and v0.3.2 with a local
`redos-headers` case, and `redos-headers`' new-client wait and peak memory of `d0dded91aa`
against `33b9624579` and v0.3.2 with a same-run A/A, as reported above);
measured (request-cost's kept and turnover counts, allocations and idle readings of
`bb6151f79b`, which frees the buffers of connections idle past `FREE_AFTER`, against `main` at
`67df237c33`, three runs each, and of the thread lists' version `598f3109b1` against the same
base, as reported above); measured (the idle readings past the mark of `bb6151f79b` against
`67df237c33`, and the instructions and allocations of a request on a connection that comes
back after the mark, as reported above); measured (the time the kit took to open its idle
connections in six hosted runs and locally, as reported above); measured (Chromium 160's gaps between an answer
and the next request on one connection, on the watchlist example at `83cb5c0896`, as reported
above); platform (Chromium keeps a used idle connection 300 seconds,
`g_used_idle_socket_timeout_s` in `net/socket/client_socket_pool.cc`, and Firefox 115,
`network.http.keep-alive.timeout`); bet (a connection that waits past the mark mostly waits on
until the header timeout closes it, or, behind a proxy that pools connections to an app with
`header_timeout(None)`, for as long as the proxy keeps it, which no reading of real clients'
or proxies' idle times shows);
measured (DHAT 3.24 of `f357a37284` on one worker, without jemalloc so that it sees every
allocation: the heap at its peak with 1,500 connections held less with 500, per connection,
5,560 bytes in 10 blocks, 3,584 of them the two buffers, one run of each count); measured (the
placement reading of the look at the mark on two per-core workers and on one at `3c803650a6`,
whose look and clock are this version's, as reported above); measured (the peak resident
memory of 5,000 connections past the mark and 5,000 active after them, `bb6151f79b`,
`598f3109b1` and `67df237c33`, two runs each, as reported above); measured, for the version
not chosen (the placement reading of the thread's lists on a connection for each request,
`39d967d4cf` against `5c80bf6485`, as reported above);
measured (handler dispatch counts show strict pipelining waits for the
complete write and transport flush); measured (paired wire and middleware tests for CONNECT,
summarized below); reasoned (readiness gates dispatch, not a connection's sending and
header watch; the public-server regressions cover both waits);
measured (an `Upgrade: websocket` that a service with no Corten router answers `200`, counted
with a copy of the request-cost kit, medians of five windows, `3fd35f1782` against
`eaa42406a7`: 8,176 to 9,529 instructions and 3 to 7 allocations); bet (no app relies on a
handler's own `101` to a request that offered no switch, and a tunnel's handler needs nothing
of its request but its `Connect` and readers of the head);
measured (a quiet `live_watch` stream over loopback at `d639d3f344`, from its client's close
to its drop: 29.901 s unmarked and under 1 ms with its body marked, two rounds of each);
reasoned (which streams Corten marks: a `live_watch` stream ends by itself only once its
channel's sender is dropped, where the type of a `corten::live` stream does not say whether
it ends);
platform (RFC 9110 and RFC 9112 for the tunnel boundary and differences
from hyper, and RFC 9931 for closing refused CONNECT); platform (RFC 9110 section 7.8: a server
must not switch to a protocol the client did not offer, and ignores `Upgrade` in an HTTP/1.0
request); platform (RFC 9110 section 15.2 and
RFC 1122 section 4.2.2.13 for the FIN probe, and Linux's `tcp_reset`, which leaves `EPIPE` in
`SO_ERROR` for a socket that has read its peer's FIN); platform (RFC 9112 sections 6.3 and
9.6 and RFC 9110 section 8.6 for the answer heads tightened past the reference); reasoned
(a handler's own `gzip` transfer coding is kept as labelled: the encoder cannot tell a body
the app coded from one it only named, `chunked` stays the final coding so a wrong label
fails decoding at the client and not framing, and the deploy guide keeps an app's own
transfer coding); reasoned (the release waiver rests
on native behavior and differential checks rather than first publishing the default);
platform (the look before a
handler without a waker, in Tokio 1.55.0, and in 1.53.0 and 1.53.1, the least the crate
allows: the I/O driver sets a socket's readiness from each epoll event before it wakes any
waker, so it records an edge no waker waits for; `Registration::try_io` returns `WouldBlock`
without a call where it holds no read readiness, and clears what it read only when its
closure returns `WouldBlock`, by a clear checked against the readiness's tick;
`PollEvented::poll_read` clears readiness after a short read (from 1.55.0, one under 1 GiB,
since the system can cap a longer one), on epoll and kqueue alike
unless `mio_unsupported_force_poll_poll` is set); measured (the placement readings of the
look, each at its own head: plan 1, `unstaged` and `pipelined`, at `873593888b` against
`2f2f139a92`; plan 2, `multiworker` (kind 1), at `7242a556db` against `46ac20be9d`; plan 3,
`unstaged` and `pipelined`, at `0f1e80de64` against `5ff590ad49`; its Request Cost counts at
`7242a556db` and `0f1e80de64`; and the `epoll_wait` counts of 64 connections writing 16
requests at a time with and without the look before the yield, in
[#3462 Look before a handler on a plain socket without leaving the
waker](https://github.com/corten-run/corten/pull/3462));
value (proven user performance, correctness and deliberate dependencies, with the direct
`socket2` use already in Tokio's dependency tree); value (memory held by connections that
wait for their client, which the app guide budgets, set against the work of a connection
that comes back after the mark, and the few instructions a kept request pays to look at it;
and work that every new connection pays, set against work that only a connection back after
six idle seconds saves, which decided against the thread's lists).

Revisit when: any rotation of those 500 replies needs more than one growth, or the
one-byte unframed stream needs more than five growths before a flush;
an app needs CONNECT across HTTP versions or the differential gate finds a
different tunnel boundary; an app is found to rely on a handler's own `101` where the client
offered no switch (the looser rule is weighed again for App and standalone at once); a tunnel's
handler needs something that its `Connect` and a reader of the head cannot give it; the
toolchain the kit builds with changes (count `get`, `pipeline`
and `post` without the attributes on `Conn::poll_head` and `Conn::poll_body`, and take them
out if nothing moves), or the connection loop stops being compiled once for each service
(take them out);
the weekly trend run or a later HttpArena run shows a throughput
or latency regression attributable to the connection, or the long gate fails (fix the native
path or revert the change that introduced the failure before release); a change to when the
connection writes, or to how much it offers a socket in one write, which takes the flood's
reading again; strict pipelining is proposed as the default, which requires both the flood
and request-cost readings in that mode;
a kernel is found to take a write past the send buffer
otherwise than the archived trace at `11c2397fa`; a request-cost or cycles reading shows the answer count changes
the existing batching benefit; the gate meets a difference that is not on its list, which
is fixed or argued here before the list grows; a client is found that needs a non-decimal
or repeated length where no content follows, or that the `500`'s `connection: close`
misleads; an app needs Corten to apply a transfer coding it names, which reopens the kept
`gzip` label;
hyper changes how it reads a head, writes one, frames or reads a body, answers an `Expect`,
cuts an unread body or flushes (a new hyper is read against `crates/corten/src/h1/head.rs`
and `crates/corten/src/h1/body.rs`, and the gate run on it); hyper refuses a head with both
a `Content-Length` and a `Transfer-Encoding`, which takes the gate's third class off its
list; hyper again cuts a refusal behind an upgrade it holds, which the gate now fails on, or
the fourth class's judging is taken out; hyper refuses or decodes earlier
transfer codings, or Corten implements another one; `httparse` in hyper's
tree and Corten's part versions; hyper changes HTTP/1.0 persistence or close-delimited
answers, or offers a constructor for `Upgraded`;
HTTP/2 changes which transport supplies switched streams; body prefetch for an admitted
handler is proposed, the one-read admission probe needs to read past buffered input, or a
reset hidden by that buffer holds a connection often enough to change the admission bound;
any of these reopens what a connection holds for a body no handler reads; a current
native build's peak memory or new-client latency under a repeatable flood worsens beyond
run-to-run variation against a checked native baseline; a change to how many pieces of a
body that has arrived one poll gives the app (`PIECES`), or to how many bytes a piece
gathers or what it gathers (`GATHER`), which takes the tiny-chunk flood's new-client wait and
the chunked request-cost rows again; the extra copy of a
bodiless request's head returns or starting the body grows the serving future beyond its
bound; a write or flush stalls past its send timeout, a quiet handler or stream waits past
that timeout after a known EOF or the discard cap, a live pipeline is cut by the quiet
timer, or the bound cuts off useful half-closed answers often enough to change policy;
a client is found that half-closes a `live_watch` stream and still needs its later values, or
`corten::live` comes to know whether its stream ends (mark the endless ones there);
a client that half-closes is found that cannot take the FIN probe's unrequested `100`, a
common proxy or middlebox is found not to return its reset, another platform is shown to
keep the reset in `SO_ERROR` the same way (extend the probe there), or Tokio offers a wait
for a socket's error without a second registration (wait for it instead of looking), or the
browser smoke tests reach an example server without a relay (hold the probe there);
a FIN still hidden by buffered input or an active upload leaves abandoned work often
enough, or clients are found holding handlers with a byte sent behind their requests, to
reopen the read-ahead rule; the 60-second floor under `send_timeout(None)` cuts
useful answers to clients that half-close and wait longer; a live client that reaches the
discard cap gets the 503 often enough to reopen the cap's bound, or a reset in its place
often enough to drain behind it; a 503 from the quiet bound is
found to mislead a client or cache more than a bare close; the closing drain drops a
complete reply or holds connections too long; a Tokio release reads the socket in
`try_read` whatever its cached readiness, or the close read can be made without
`socket2`, `unsafe` or a duplicated descriptor, which takes the direct dependency out;
Tokio moves to another `socket2` major, which would leave Corten's `socket2` as a second
copy in the tree; a runtime with no clock is found to be one apps run on, or a server is
found started and stopped often enough that asking for a clock once a server is not once;
an app is found whose connections come back after the mark more than about once for every 6
to 14 new connections (where the thread's lists, which save 320 to about 750 instructions a
return and cost a median 55 a new connection, come out ahead), or an allocator for
which a buffer freed and made again costs more than jemalloc's, either of which reopens the
freeing of idle buffers and the lists Not chosen; browsers, or
a client that apps serve, are found sending requests on one connection more than half of
`FREE_AFTER` (3 seconds) apart while a page is in use, the header timeout's default comes near the
mark, or Request Cost's idle reading comes to need more than 5 seconds after the first of its
connections opened (`IDLE_READ_WITHIN` in its `figures.mjs`, which refuses a later one), as a
reading in 65,536-byte pages would, any of which reopens `FREE_AFTER`; a Request Cost reading of a
kept case counts the look at the clock's mark as more than 0.5%;
hyper changes what its `half_close` setting does, or the gate stops comparing with hyper,
which takes the ninth class off its list; a current native-only request-cost or placement
run misses a threshold in [Choice 76](076-counted-or-measured.md), or a candidate-versus-tag
comparison finds a wire difference the release oracle does not explain;
`http` changes how a `HeaderName` is made or compared, or gains a constant for a name on the
list; a browser sends a name on most requests that the ordinary browser list lacks, or
no longer sends one it has; `HeaderName::from_bytes` matches any of the six write, range
and switch names as cheaply, or the kit stops counting the requests that use it (give
that name back to `http`); one of the front ends named in the archived header-name
comparison changes the case it writes a name in; hyper is fixed
where the gate met it, which lets the gate send bodies over pipes that hold
little; or hyper flushes a 101 before it fulfills the upgrade, which changes what
`a_switch_over_a_stalled_transport_starts_after_its_101_on_the_own_connection` records of
hyper's connection; a Tokio release changes how `try_io` reads or clears readiness, whether
the driver records an event with no waker, how `poll_read` clears readiness after a short
read, or the tick its clear is checked against (the look without a waker, which nests a
`try_io` and returns `WouldBlock` after a read, is read against it again), or offers a read
without a waker that clears readiness after a short read (use it instead); an app is found
to need the plain look on a kqueue platform (read Tokio's guard there and measure it).

Last checked: 2027-01-02, answer-buffer rounding over the Marketplace fixture at
`200d049db6`; 2026-12-29, RFC 9110 section 7.8 for the one rule for a `101`, as built at
`733793ce7e`; 2026-12-29, an offer that nothing takes, counted at `3fd35f1782`; 2026-12-26, the
two always-inlined reads at `b955dc5a11`, each attribute alone,
the cost by function and the sizes at `d639d3f344`, and how long a `live_watch` stream
outlives its client, unmarked and marked, at `d639d3f344`; 2026-12-25, the marked-body FIN controls and wrapper propagation for [#3699 A relayed event stream keeps its upstream request open for up to a minute after the client closes, and an app cannot say that the stream ends with its client](https://github.com/corten-run/corten/issues/3699) at `f76e1cf57859`; 2026-12-05,
the default waiver, hosted Request Cost and live-byte comparison at
`3064be1fda`, and the dedicated-host placement at `4614847263`; 2026-12-06, the differential,
gate tightening, CONNECT and strict-order controls at `91a0cb2e9e`, `1fae14c577` and
`595d2d4704`; 2026-12-02, HttpArena memory and liveness at `4614847263`; 2026-12-18, idle
freeing and turnover readings at `bb6151f79b` and `598f3109b1`; 2026-12-23, Tokio's readiness
in 1.55.0; 2026-12-19, Tokio readiness
and socket behavior in 1.54.2, 1.53.1 and 1.53.0; 2026-12-16, the native writer,
transfer-coding and gate rules at `7fb5e9366e`, `bc8818d14f` and `95bcd11922`.
