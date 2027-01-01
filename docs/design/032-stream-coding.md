# <a id="choice-stream-coding"></a>**A compressed stream is zstd, else gzip, never brotli.**

[Back to the design index](../design.md#choices)

A
live stream, a feed and a streamed `Media` are compressed as one stream per connection,
flushed after each event or chunk with the context kept, so the client decodes each at once
and a redraw costs about what changed. An app response with a `Content-Digest` or
`Repr-Digest` header, or one that names either in `Trailer`, is not recoded, for the same
reason as a held response
([Limit 21](../design.md#limit-etag)). Nor is one with a `Content-Range`, held or streamed: its
positions count the bytes of the whole as sent, so coding the part would corrupt what a client
joins it to ([#3874 A streamed Media answer that carries Content-Range is gzip- or zstd-coded and keeps its range, so a resumed download gets compressed bytes labelled as a slice of the file](https://github.com/corten-run/corten/issues/3874)). Playwright's WebKit (27.2, on Windows) dispatches a
flushed brotli event that decodes to more than 16 KiB only once more of the body arrives, so the
last change before a quiet spell showed one event late: an event of 16,385 bytes showed only
when the next chunk came, with Corten's encoder and with Node's at quality 4 and 11, and with
empty blocks after it (the issue saw a 17 KB event from Node's encoder on time; that was not
seen again). Replaying a stream's captured chunks one a second from a Node server, gzip and
identity were on time at every size tried, to 200 KB, in all three engines
([#1131 Brotli-compressed SSE delays final events in WebKit](https://github.com/corten-run/corten/issues/1131)).
The watchlist smoke holds the fix: an event that decodes to 52,395 bytes with nothing after it
must be dispatched within 5 s in each engine (Chromium and Firefox get zstd there, WebKit
gzip), and a build whose streams are brotli fails it in Playwright's WebKit on Windows; CI's
Linux WebKit asks for no brotli over the plain HTTP its smoke uses, so there the rule is held by the negotiation tests and the smoke's
HTTP checks, which ask for each coding themselves.
So a client that accepts zstd gets zstd 1 as before, any other that accepts gzip gets gzip 3
(sync-flushed, its window kept), and one that accepts only brotli gets the stream as it is, even
if it says `identity;q=0` (RFC 9110 section 12.4.1 lets a server disregard the field when nothing
it has is acceptable, as a stream past the budget already does, rather than answer 406). A
streamed `Media` follows the same rule though a download ends, so its tail is never held for
long: one rule for every stream, at the cost of gzip's bytes for a client without zstd.
A build with `compress-rust` alone has no zstd, so it streams gzip 3 to every client that
accepts gzip, zstd's included ([Choice 83](083-compress-rust.md)).
Gzip sends more than brotli 4 did, most for a large region (`what_a_redraw_sends`, ten redraws
of a list with one row changed): of 40 rows (2.7 KB) 60 to 69 bytes against 20 to 40, of 250 (17
KB) 477 to 524 against 23 to 91, and of 640 (45 KB, past deflate's 32 KiB window, so most of the
event before is out of reach) 6,203 to 6,214 against 44 to 2,029. Level 3, not 1: at 1 the
redraws are 129 to 453 bytes, 2,188 to 2,684 and 7,238 to 7,330. A gzip stream holds 352,232 bytes and reserves 360
KiB (`tests/stream_memory.rs`, the bytes asked of the system allocator; jemalloc, which the
template's image preloads, rounds them up to its size classes, which is not measured), where
brotli reserved 1,000 KiB. It costs more CPU: an event of the 2.7 KB redraw, made and sent
through the compression layer, is about 286,650 instructions against brotli's 213,720 (zstd 1:
100,470, unchanged).
Every open compressed stream reserves what its coder may allocate (480 KiB for zstd, 360 KiB for
gzip) from one budget for the process, from when its answer is wrapped for streaming, before its
first byte is sent, until it ends, and a stream that would pass the budget is sent as it is, as
above. The budget is 256 MiB unless the app sets it, `App::compressed_streams(bytes)` (`0`
compresses no stream): 546 zstd or 728 gzip streams. 256 MiB came with stream compression itself
(`59ee0051`), with no measurement behind the figure; it stays the default so an app that sets
nothing compresses the streams it did. A stream holds less resident than it reserves: the site's
deploy README measured about 130 KiB for a zstd stream and 270 KiB for a gzip one, so the
default's 728 gzip streams hold about 191 MiB more than the same streams sent as they are, more
than a 128 MiB container has in all, and such an app sets the budget below its memory with room
for the rest of what it holds ([the app guide](../guide/app.md#stream-coders)). The budget is the
process's: building an app's router sets it if the app does, so with more than one `App` in a
process the last one built that sets it decides it for all of their streams, and an app that
sets none leaves it as it is. One atomic holds the room left: a stream takes its share with one
compare-and-swap loop, as it did before the budget could be set, and adds it back as it ends.
Setting the budget adds the change to the room, under a lock only that path takes, so open
streams keep their shares and a budget lowered under what they hold leaves the room below zero,
sending new streams as they are until enough of them end.
Not chosen: brotli with an empty block or a keepalive after each event (WebKit held the event
back with empty blocks after it); a gzip-only client getting the stream as it is, as before (a
redraw's saved bytes are why streams are compressed); the budget's default derived from the
cgroup's `memory.max` at startup (Linux alone, and how much of that memory the app's other
work takes is the app's to know, as it is for `App::max_connections`); a budget for each app
in a process (the memory is the process's, and one count of the room left is what keeps a
stream's reservation one atomic operation).

Stands on: platform (Playwright's WebKit on Windows holds back a flushed brotli event of more
than 16 KiB and sends `deflate, gzip, br`, no zstd; its Linux build, which CI's smoke runs
over plain HTTP, sends `gzip, deflate` there, so the smoke cannot see the holdback, and
sends `gzip, deflate, br` over HTTPS. There a flushed brotli event over 16 KiB did arrive
at once, reopening this Choice, but another the size of the smoke's event did not arrive
within 5 s. Keep gzip for clients without zstd: the last event must arrive even when the
stream goes quiet. The rule is held by
`compress.rs`'s tests and [`tests/bodies.rs`](../../crates/corten/src/tests/bodies.rs); the 16 KiB edge matches libcurl's write size, the
Windows build's network stack, but that does not explain the Linux result;
Chromium and Firefox send zstd, which arrives at once there; no WebKit that accepts zstd was
tried, and Safari, whose network stack is not Playwright's and which caniuse lists as sending
zstd over HTTPS from 26.3, was not tried at all); measured (bytes a redraw by `what_a_redraw_sends`, one run, the counts fixed
by the encoders; a gzip stream's memory by `tests/stream_memory.rs`; what a stream holds
resident by the site's `hold.mjs`, as its deploy README records; the large event on a
quiet stream by the watchlist smoke; instructions an event by callgrind,
`what_an_event_stream_costs` at 2,000 and 12,000 events, three runs each, within 20
instructions); reasoned (a sync flush ends deflate's output on a byte boundary with everything
sent so far decodable, so a decoder has the whole event); bet (that an app which sets no
budget has room for 256 MiB of streams' reservations, a figure no measurement chose); value
(an event on time at the user's end before the bytes brotli saves, Values 1; a bound an app
sets in a line, Values 7).

Revisit when: Playwright's WebKit dispatches flushed brotli events consistently on a quiet
stream, including the 16,385- and 52,395-byte cases below, or sends zstd (then check a
flushed zstd event there); Safari is tried and shows a large event late under zstd or
gzip, or on time under brotli (then compare it with both WebKit builds); apps send redraws
over 32 KB to clients without zstd often enough that gzip's bytes show in a round; or a
stream's coder reserves a different share, or what a stream holds resident is measured again
and differs (then choose the default budget from the new figures).

Last checked: 2026-12-18, the budget on `2524e6b7a2`: `tests/stream_budget_set.rs` sets
two streams' shares with `App::compressed_streams`, finds the third sent as it is and the next
compressed once one closes, lowers the budget under the two open streams and finds new streams
sent as they are until both close, and `tests/stream_budget.rs` fills the default, with zstd
and with gzip (`compress-rust` alone); 2026-11-12, what a stream holds resident, from the deploy
README's table measured at `ff2fca828` with `hold.mjs` (546 zstd and 728 gzip streams, two
runs each) and divided out in `8e545bfe6f`; 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2
(Playwright 1.66.0 on
Linux), the offers over HTTP and HTTPS again. A loopback HTTPS server wrote one `data:` event
with Node 26.15.0's brotli encoder, flushed it and left the stream open. In three consecutive
trials at the default quality with random bytes as base64, WebKit dispatched 43,700 decoded
bytes including framing in 90 ms, missed 5 s at 52,395 bytes and dispatched 43,700 bytes in
99 ms. With repeated text at quality 4, 16,385 and 52,395 bytes each missed 5 s in WebKit
and arrived within 44 ms in Chromium and Firefox (one pair per engine). WebKit dispatched
the 52,395 bytes with gzip in 10 ms (one trial). Times from opening `EventSource`;
2026-12-11, at `960704ec3`, a held body of type `text/event-stream` kept the original bytes and digest header,
while the same response without a digest was gzipped and decoded to those bytes;
2026-11-08, WebKit 27.2, Chromium 156 and Firefox 157: the late brotli event
against `c65c10ec`'s streams and Node's encoder, by replaying a stream's captured chunks one a
second from a Node server (the issue's Isolation), and each engine's `Accept-Encoding`;
2026-11-08, the callgrind counts on `c65c10ec` (brotli 4, zstd) and `541fc59b` (gzip 3, zstd);
2026-11-08, the bytes, miniz_oxide 0.9.1 and brotli 9.0.0, on `202f6427` with
`what_a_redraw_sends`; 2026-11-08, the memory on `a4958acb` with `tests/stream_memory.rs` (test
profile, printed with `--nocapture`, the same in two runs); 2026-11-09, the watchlist smoke's
large event, against a server built from `0b9a134c`, in Chromium, Firefox and WebKit (two
runs, all on time, 10 to 22 ms; the second, which reads the route's answer, saw 200 with zstd,
zstd and gzip, and failed only WebKit's busy-mark check, the flake of
[#1108 The smoke's busy-mark check failed once in WebKit: the replaced button A was still marked busy while B's submit was on its way](https://github.com/corten-run/corten/issues/1108)),
and in WebKit again with the check's bounded fetch (`228dba80`, gzip, 32 ms),
all on Windows; 2026-11-09, the smoke against `022c3282` with `c65c10ec`'s `compress.rs`
and `answer.rs`, whose streams are brotli, in WebKit on Windows (one run: the route
answered 200 with `br`, and no event came in 5 s), and the same build on `535b22f9` in
Playwright 1.64.1's Linux image, as CI runs it (one run: the route answered 200 uncompressed,
so that WebKit did not ask for brotli or zstd, its header not logged, and the event came in
18 ms); 2026-11-09, the whole smoke against a server built from `0b9a134c` in that Linux image
(one run, all passed; Chromium and Firefox got zstd, WebKit gzip, the large event in 7 to
17 ms); 2026-11-09, the memory again on `022c3282`, which counts only the
test's thread (352,232 bytes, the same); 2026-11-23, each engine's `Accept-Encoding` on
Linux over HTTP and HTTPS, by Playwright 1.65.1 (Chromium 159, Firefox 159, WebKit 27.2;
tag `evidence/stage-header-checks-2002`, `browser-lines/`).
