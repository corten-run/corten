# Experiments not taken

[Back to the README](../README.md)

Performance and composability work that was built or measured and then left out. Read it before you
start a performance change, so that nobody measures the same idea twice. What did ship is in the
[Choices](design.md#choices) and the changelog. An idea ruled out while a Choice was being made is
in that Choice, under "Not chosen"; [the last section](#in-the-choices) says which hold the most.

A row is not a ban. Each says what would make the idea worth another look. A figure says what was
true of the commit it names, and code has moved since, so measure again when a condition is met.

Add a row when a pull request is closed for its measurement, or when a prototype is dropped: what
was tried, the figure, the commit, the reason, and what would reopen it. When an idea here ships,
take its row out in the same pull request. A prototype worth reading again is kept under a tag
`evidence/<short commit>` ([CONTRIBUTING](../CONTRIBUTING.md#pull-requests), item 2).

"Arena" is [HttpArena](https://github.com/http-arena/HttpArena), and `baseline`, `async`,
`limited-conn`, `json` and `json-comp` are its tests. Instruction counts are user-space
instructions for one request, counted with Callgrind. Everything is measured unless it says
estimated.

The commit in a row is the build that was measured, and "against" names the build it was compared
with. A row with a pull request and no commit takes its figures from there, where the builds are
named. A few rows from before this page have neither, and say where their figures are from or that
the build was not recorded. A new row always names its commit, under a tag when `main` does not
have it.

## The kernel and the event loop

On the arena's `baseline`, 68% of the cycles were the kernel's (`d5b692a2cc`, 2026-12-31), so these
were the largest ideas. None was worth what it cost.

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| A batched io_uring driver on Tokio's per-core workers (`099050b692` in run one, `af9a8e851b` in runs two and three, against `4710bf56bc`, 2026-12-15) | Three runs of three rounds. `baseline` requests a second +1.5%, +1.7% and -9.6%; `async` -1.3%, -4.2% and -3.6%; `limited-conn` -0.5%, -4.1% and -1.3%; memory 34% to 112% more. System calls fell from 2.03 to 0.035 a request. | Fewer system calls did not become more requests. It needs `unsafe`, and a ring made with `DEFER_TASKRUN` missed wakes under epoll on Linux 6.18 and 7.0. | Tokio has a stable io_uring driver of its own for sockets |
| io_uring with one submit for each operation (`613728e548` against `6ab6a7d699`, 2026-12-15) | `baseline` -3.9% | The same work with a dearer call | Never: the batched form above is the better version |
| The runtimes monoio and compio, as small servers of their own beside one on Tokio (2026-12-17) | monoio against Tokio: `baseline` 1.006, `limited-conn` 1.045, `json` 1.156 times the rate. compio was slower than monoio. | Handlers would have to stop being `Send`, every timer would change, and Docker's default seccomp profile blocks io_uring | The plain request path is no longer where the time goes |
| An event loop of Corten's own for each core, with Tokio beside it (`6150f8817c` against `5d34fe2454`, 2026-12-16) | A handler that sleeps 10 ms on `tokio::time` cost 19.9% more CPU at 64 connections and 73.8% more at 4,096, against a limit of 20% set before the run. Handlers that wait for nothing, or on a channel, cost less than before. | Apps use Tokio's timers, and they cannot be redirected | Never in this form: the two rows below put Tokio on the loop's own thread, which this could not |
| Each per-core worker on Tokio's `EventLoop` ([tokio-rs/tokio#8479 rt: add `EventLoop` and `LocalEventLoop` driven by a host event loop](https://github.com/tokio-rs/tokio/pull/8479)), its one wait covering the sockets, Tokio's timers and `corten::time`'s, with no `timerfd` (`263842ed74` with the loop on and `tokio_unstable` set, against the same commit without either, 2027-01-02) | Six rounds of 16 loads at 16 server CPUs, two ways of waiting with `ppoll` on Tokio's epoll descriptor, the second looking once more before it waits. `baseline` at 4,096 connections: CPU a request +1.9% and +2.1%. 10 ms on `corten::time`: -2.7% and -3.1% at 4,096 connections, +3.6% and +4.0% at 16,384. 10 ms on `tokio::time` at 64 connections: +31.5% and +35.3%. | Little to save: under load the worker's `timerfd` is set 0.003 to 0.05 times a request. Neither way saved 3% in five of the six rounds, which the rule set before the run asked for, and both passed its limit of 2% more than the spread on light waits on `tokio::time`. The prototype's `ppoll` is `unsafe` too. | `corten::time`'s timer becomes a cost that shows under load |
| The same loop waiting in io_uring, which also reads and writes the connections, with `DEFER_TASKRUN` (`263842ed74` as above, 2027-01-02) | The same run. At 4,096 connections `baseline` had 16.9% more requests a second for 14.6% less CPU each, and JSON 10.1% more for 9.3% less; at 16,384, waits of 10 ms had 4.9% to 7.1% more. System calls on `baseline` fell from 1.90 to 0.034 a request. CPU a request rose by 35.0% for 10 ms on `tokio::time` at 64 connections, by 6.7% for a round trip to another runtime at 64, and by 6.4% for 10 ms on `corten::time` at 4,096. | It missed the limit in the row above on those three loads. It also needs `unsafe`, `--cfg tokio_unstable` in every app's build, and io_uring, which Docker's default seccomp profile blocks. | `EventLoop` is stable. Start with the wait on `tokio::time` at light load: a separate run with `perf stat` counted 1.66 `io_uring_enter` calls a request there, against 0.96 `epoll_wait` calls on Tokio's own loop, calls that do not block included. The next row has what was tried since. |
| The io_uring loop above, tuned (`adcb55ce2d`, and `833e74586c` for writes straight to the socket, against `263842ed74` without the loop, 2027-01-02) | Three runs of two or three rounds, to choose a setting and not to decide on one; figures are each run's median CPU a request. With Tokio's next wait rounded up to a millisecond, as Tokio rounds it, 10 ms on `tokio::time` at 64 connections cost 0.3%, 8.0% and 5.4% more; without that, 24.7% in the first run. `baseline` at 4,096 kept its saving, 14.2%, 17.3% and 15.4%. A round trip to another runtime at 64 still cost 8.2%, 6.9% and 8.3% more, and 10 ms on `corten::time` at 4,096 6.2%, 3.4% and 5.6%. Waiting up to 50 microseconds for more to arrive mended neither. Submitting sends sooner cut the saving on `baseline` or turned it into a loss, and with writes straight to the socket 1.3% was left. | Two loads still lose. The saving seems to come from sending through the ring in batches, and that is where buffers handed to the kernel have to be kept alive with `unsafe`. What the row above needs is still needed. | Tokio's `EventLoop` is stable. Mend two things in the prototype first: it ignores Tokio's cooperative budget, and slow clients can hold all of a worker's receive buffers. |
| Sending answers together without a ring or `unsafe`: a busy per-core worker lets the tasks that are ready run before it sends an answer, so the answers of several connections go out one after another (`4514b39bac` against `60ecb29397`, 2027-01-02) | Six rounds of 20 loads at 16 server CPUs. `baseline` had 4.2% more requests a second at 512 connections and 7.6% more at 4,096, and JSON 4.1% more at 4,096, with about as many system calls. With one handler in four computing for 200 microseconds, at 1,024 connections, p99 was 26.7% worse, against a limit of 14.7% by the rule set before the run. | A quick answer can wait behind another connection's slow handler. Two ways to stop that were tried, in three rounds each. (1) Only after 16 answers that took no more than 500 microseconds (`11528f3546`), or 350 in a variant of it: with one slow handler in 16 at 4,096 connections, p99 was 21.2% and 46.0% worse. (2) Only after 32, 128 or 512 such runs in a row, or 32 of 350 microseconds (`2c698d2b97`, which reads both settings from the environment): p99 with slow handlers was back within the spread, but on `baseline` at 16,384 it was 14.7% to 24.0% worse by setting, and the rate at 4,096 rose by 2.3% at most. | An app whose handlers are all quick keeps its workers full and asks for it, or a worker can know that a handler is slow before an answer waits behind it |
| Tokio's `event_interval` at 16 and 256 in place of 61 (`ccfc636b8d`, 2026-12-18) | No gain overall. 256 saved 1.5% of the CPU a request on `async` at 2,000 connections and lost `baseline` rate elsewhere. | No one value is better, so there is nothing for a rule to choose | Tokio changes its scheduler |
| A worker that never sleeps (`ccfc636b8d`, 2026-12-18) | `async` +6%, and `baseline` +23% at one connection, for 6 to 344 times the CPU a request at light load | Burns a core to answer little | A real app needs it, and the spin is bounded by how often requests arrive |
| Encryption in the kernel (kTLS) for `json-tls` (`fb8d5c44bf`, 2026-12-16) | Estimated from the cost of a record, at one worker: 1.2 microseconds more CPU a response when the kernel only sends, 2.4 both ways. Not built into Corten. | The kernel's cost for each record is more than rustls's | Network cards that encrypt are a target |

## Accepting connections and overload

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| A busy worker leaves a new connection to a less busy one (`3412c888bc` on `e43df9a240`, 2026-12-18) | Spread kept-alive connections evenly, but `limited-conn` fell to 0.11 to 0.29 of its rate | Each accept waits, which ruins short connections | A connection can be handed to another worker after it is accepted |
| Taking more connections a turn while the queue is full (`8686f402b6` on `e43df9a240`, 2026-12-18) | 9% more good answers at eight times the load; p99 46% worse at normal load on a shared socket | Slows the ordinary case on a shared socket | It is limited to workers with a socket of their own ([Choice 79](design/079-per-core.md)) |
| Answering 503 when a worker's queue is slow, by CoDel's rule (`117c65420d` on `e43df9a240`, 2026-12-18) | Refusals fed more refusals, and `json` was refused at normal load | It sheds work the server could do | A rule that separates overload from a long handler |

Growing the descriptor table before serving is in [Choice 34](design/034-listen-backlog.md).

## The request path

A few hundred instructions fewer seldom showed in CPU time. Read [the lessons](#lessons) before
taking on another cut of this size.

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| Three ways to make middleware, cancellation and error handling cheaper (on `adfa0f177a`, 2026-12-10; the prototypes' commits were not recorded) | 205 instructions and one allocation fewer; CPU -0.23%, lower in 5 of 8 pairs | Too small to tell from chance | A change there is needed for another reason |
| Keeping a request's boxed state and header map for the connection's next request (`79a2ffe058`, 2026-12-10) | 12 allocations to 6 and 808 instructions fewer; CPU 0.5% to 2.0% *more* at 24 workers, in 5 of 6 pairs, and 3,996 bytes more for each idle connection | Slower, and holds memory | The allocator is much dearer than jemalloc |
| The header map part of that alone (`673a9e3e9a`, 2026-12-10) | 2 allocations fewer; CPU +0.94% at one worker and -0.26% at 24, where the same program twice differed by 0.43% | No gain shown. A bounded spare for each thread shipped later, as part of `fe2383bbe8`. | Not needed now |
| Moving `FIELDS`, the header fields a planned answer adds, out of its thread-local (a patch on `65e919f03a`, 2026-12-21) | 28 to 123 instructions *more* in the two forms tried | Costs more than it saves | A form that does not add a copy |
| Passing the request on with fewer moves (a patch on `65e919f03a`, 2026-12-21) | 16 instructions fewer; none of the 13 copies went away | The compiler keeps the copies | A stage is being rewritten anyway |
| Passing the stop signal and the matched route beside the request, not boxed in its extensions (a patch on `65e919f03a`, 2026-12-21) | `get` -216 instructions (-1.7%), with a stale `Signal` in the prototype | It changes what middleware can read, and a mistake drops a privacy mark without a word | The public request type changes for another reason |
| Remembering the host check for a connection (a patch on main after `fd25b4f1fe`, 2026-12-21) | 36 to 44 instructions fewer with the answer kept for a thread, which is the most a connection's own copy could save | Security state for very little, and requests through the stages would not find it. Reading the host faster shipped instead ([#3508 Read an IPv4 Host a part at a time, and 127.0.0.1 as one word](https://github.com/corten-run/corten/pull/3508)). | The check gets dearer |
| A direct reader for a short query of whole numbers ([#3562 Read a short query of whole numbers without the general reader](https://github.com/corten-run/corten/pull/3562); a later version that was not pushed, against `c597889dd2`) | 270 instructions fewer where it applies (-2.2% to -3.3%); up to 964 more (+7.0%) where it gives up | No ceiling on what it costs other queries, and a second reader to keep right | The general reader itself can be made cheaper |
| Leaving out `Vary: accept-encoding` on an answer too short to compress ([#3510 Name no coding in Vary on an answer too short to code](https://github.com/corten-run/corten/pull/3510)) | Not measured | Wrong behind nginx with `gzip on`, which compresses from 20 bytes and adds no `Vary` by default | Never: a cache could mix the two |
| Leaving a connection's deadline timer set between requests ([#3276 Leave a connection's deadline timer set between requests](https://github.com/corten-run/corten/pull/3276)) | Ordinary requests unchanged, `post-chunked` -77 | Tokio already leaves the entry in its wheel, so there was little to save | A profile shows `Sleep::reset` in it |
| One buffer for the start of an answer, shared by idle connections ([#3007 Share the initial answer buffer while connections are idle](https://github.com/corten-run/corten/pull/3007)) | The page count's upper bound was +7.9% against a limit of +1% | Failed its limit. Idle buffers are freed after some seconds instead ([#3435 Free an idle connection's read and answer buffers after six seconds](https://github.com/corten-run/corten/pull/3435)). | Not needed now |
| The early return before compression for an API's short text, the part of [#3067 Finish ordinary API text from its compiled scope policy](https://github.com/corten-run/corten/pull/3067) that has not shipped | The whole draft (`02c0382ce6` against `e9f8cd962b`) took 3.8% off the cycles of a text answer. What is left was not measured on later code. | The rest of the draft shipped in smaller pull requests | A profile of API text shows the compression stage |
| The headers written for every answer, dropped to shorten it ([#3363 Let an app turn off the security headers and the default Cache-Control](https://github.com/corten-run/corten/pull/3363)) | 318 to 141 bytes an answer and no change in `baseline`'s rate | Bytes that small are not what limits it. It shipped as an opt-out, not for speed. | Answers cross a slow network in the test |
| `panic = "abort"` with x86-64-v3 (on `6ab6a7d699`, 2026-12-15) | +1.3% requests a second, on the edge of what the run could tell | Abort ends the process where a panic is now one 500 | Never, for the abort |
| mimalloc in place of jemalloc (on `6ab6a7d699`, 2026-12-15) | +2.4% CPU | Dearer | A new major version of either |

## Compression and JSON

`json-comp` spends 64% of its cycles in the gzip coder (`d5b692a2cc`, 2026-12-31), and the arena's
score is the rate times the square of the size ratio, so bytes count there as well as time.

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| A gzip coder that inserts fewer positions and looks one byte ahead ([#3427 Write the gzip coder's own bytes: a table sized to the body, one lazy step, fewer inserts](https://github.com/corten-run/corten/pull/3427)) | 9% to 11% less CPU on `json-comp` at 24 workers, but text bodies 2.9% larger over 642 bodies, 89% of them larger. Each form that kept text small lost the saving. | Real pages would get bigger for a benchmark | A match finder that keeps both |
| Looking one byte ahead with two candidates for each match (a copy of the coder at `d5b692a2cc`, 55 bodies, 2026-12-31) | Arena answers 6.8% smaller for about 40% more coder time. With one candidate 3.6% smaller there, and up to 9.7% larger on other bodies. | The time costs more than the bytes gain | The coder's match search gets much faster |
| The work of libdeflate's level 5 (the same bodies) | Arena answers 10% smaller for about 85% more coder time | The time costs more than the bytes gain | The coder's match search gets much faster |
| Keeping a Brotli 5 copy of a kept page ([#1846 Send a kept page in brotli 5, made off the request once its due spreads the encoding's CPU](https://github.com/corten-run/corten/pull/1846)) | 1,818 bytes of zstd to 1,634 of Brotli for a page of 6,124, first made after 26,564 compressed answers to clients that take Brotli as readily as anything else | Background work for a small gain | Apps show pages kept long enough to repay it |
| Corten's own reader and writer for `serde_json::Value` (`543daae1f4` against `c996d50ee7`, 2026-12-31) | `json` -8.2% instructions in an ordinary build and no gain in a profile-guided one | The arena's entry and [the guide's fastest build](guide/deploy.md) are profile-guided | Profile-guided builds are not available to the apps that use `Value`, or the arena refuses them |
| A JSON document type of Corten's own, in one buffer | Not built | A new concept no app has asked for | An app asks |

C libdeflate and `zlib-rs` are in [Choice 82](design/082-request-gzip-first.md), and zstd without C
is in [Choice 83](design/083-compress-rust.md).

## Kept pages

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| Running the handler once for requests that miss the store together ([#1829 Run a kept page's handler once for requests that miss its copy together](https://github.com/corten-run/corten/pull/1829)) | Upper bounds +1.54% on a hit and +1.47% on a page that is not kept, against +1% | Everyone pays for a rare case, and a request cannot know that the answer it waits for will be public | A form that costs other requests nothing |
| Recognizing a `Public` answer's `Cache-Control` without reading it again ([#1865 Send a Public answer's Cache-Control without reading it again or making it per answer](https://github.com/corten-run/corten/pull/1865)) | Three comparisons missed their limit | No gain shown | The header's reader shows in a profile |
| A faster hash for an answer's tag ([#1897 Read a body for its tag sixteen bytes a multiply (not merged: measured and closed)](https://github.com/corten-run/corten/pull/1897)) | With one key fast enough, but the key can be worked out from tags. With two keys safe, and 3.8% fewer cycles against a goal of 5%. | The fast one is unsafe and the safe one too slow. Folding long pages shipped later ([Choice 101](design/101-page-tag.md)). | A keyed hash with a proof and no `unsafe` |

## In the browser

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| Not touching the class of a new row that is not selected ([#3359 Skip a new row's off class switch in a view's fill](https://github.com/corten-run/corten/pull/3359)) | Script time lower in all 16 pairs that make rows, by less than each build varied; total time moved both ways | No change a user waits less for | Script time is a larger part of a row |
| Sharing one parsed `data-on` value, arguments too ([#3365 Parse each data-on text once for the elements that carry it](https://github.com/corten-run/corten/pull/3365)) | No difference beyond the spread | A handler that changes its argument would change it for other rows. Sharing what cannot be changed shipped in [#3369 Share a data-on text's parse among the elements that carry it](https://github.com/corten-run/corten/pull/3369). | Never, for the arguments |

## Composability

[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)
has the whole list with its counts, and the rows here without a commit take theirs from it. What
ships is in [Choice 25](design/025-axum-router.md) and [Choice 28](design/028-fixed-stages.md).

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| The handler compiled into the stages' own future (`1ccbd3a3d8` against `25c2e3cf6d`) | A plain request 446 instructions more, the card-market program 2.2 MB larger | Worse on both. Only the first middleware is compiled in ([#3819 Run the first middleware of an area or API in the stages' own future](https://github.com/corten-run/corten/pull/3819)). | The compiler stops copying large futures |
| A scope's middleware joined into one chain by type (`144636084f` against `25c2e3cf6d`) | Nothing with one middleware; 465 instructions fewer with three and 963 with five | `.middleware((A, B, C))` already saves 461 and 962 | Never: pass them as a tuple |
| The page layer behind a crate feature (`4dc8040c7f`) | A program of one JSON API went from 3,379 to 2,514 kB, one bare route by 904 bytes | One crate in a build could switch another app's answers. A program with no `App` leaves the pages out by itself ([#3847 Leave an app's pages out of a program that serves an API with no App](https://github.com/corten-run/corten/pull/3847)). | Not needed now |
| `Server::drive`, for an accept loop of the program's own | 14,094 instructions a connection from Tokio's listener, 14,211 with a `Listener` around it, 15,958 through a channel | A `Listener` does it with what is public | A loop that cannot be a `Listener` |
| Writing the lines of `stage::Floor` from a compiled block | At most 765 of 8,199 instructions | The block lives in a router's table, which a service alone does not have | A service alone needs it |
| Holding a one-line offer to switch protocols, other than to WebSocket, without a `Vec` (`1d310708a0` against `f3cc3c8fba`) | 316 to 319 instructions and one allocation fewer for an offer nobody takes, with a larger struct. Reading the offer only when a handler asks was not built; it could save about 1,400 to 1,700 more (estimated). | Only requests that carry such an offer gain | An app's clients send offers it does not take |

## Lessons

1. **Instructions are not time.** Cuts of 200 to 800 instructions did not reliably lower CPU, and
   one raised it. Say before the run what would count as a win
   ([Choice 76](design/076-counted-or-measured.md)).
2. **Where the linker puts code moves cycles too,** by about 4% in one placement and by more in
   others. One build against another shows that as if it were the change. Use the placement runs ([Choice 72](design/072-placement-runs.md)).
3. **A single short load can be far slower for no reason in the code.** 23% of loads on one shared
   host were, so the catalog count takes the least of three.
4. **Decide on the build people run.** Several gains were there in an ordinary build and gone in a
   profile-guided one.
5. **Look at the distribution, and past the load you aim at.** Spreading
   connections and taking more a turn each won the number they were for, and lost another test or
   the p99.
6. **Measure the whole entry before a submission.** The arena's tests showed no difference between
   0.9.0 and 0.6.0 (`d5b692a2cc` and `v0.6.0`, one host of 48 CPUs, 24 for the server, six rounds,
   two for a million connections, 2026-12-31), although many cuts between them had counted as
   savings.

## In the Choices

These Choices hold the most ideas measured and not chosen:
[25, the router and the connection](design/025-axum-router.md),
[28, the stages](design/028-fixed-stages.md),
[34, the listen queue](design/034-listen-backlog.md),
[70, kept pages](design/070-kept-pages.md),
[79, per-core workers](design/079-per-core.md),
[82, gzip](design/082-request-gzip-first.md) and
[88, a worker's timers](design/088-worker-timer.md).
