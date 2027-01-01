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
`limited-conn`, `json` and `json-comp` are its tests. Instructions are user instructions a request
under callgrind. Everything is measured unless it says estimated.

## The kernel and the event loop

On the arena's `baseline`, 68% of the cycles were the kernel's (`d5b692a2cc`, 2026-12-31), so these
were the largest ideas. None paid.

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| A batched io_uring driver on Tokio's per-core workers (`307c1de3e1` on `248c6e9059`, 2026-12-15) | Three runs of three rounds. `baseline` requests a second +1.5%, +1.7% and -9.6%; `async` -1.3%, -4.2% and -3.6%; `limited-conn` -0.5%, -4.1% and -1.3%; memory 34% to 112% more. System calls fell from 2.03 to 0.035 a request. | Fewer system calls did not become more requests. It needs `unsafe`, and a ring made with `DEFER_TASKRUN` missed wakes under epoll on Linux 6.18 and 7.0. | Tokio has a stable io_uring driver of its own for sockets |
| io_uring with one submit for each operation (2026-12-15, commit not recorded) | `baseline` -3.9%, `async` -4.1%, CPU +6% | The same work with a dearer call | Not worth repeating: the batched form above is the better version |
| The runtimes monoio and compio, as small servers of their own beside one on Tokio (2026-12-17) | monoio against Tokio: `baseline` 1.006, `limited-conn` 1.045, `json` 1.156 times the rate. compio was slower than monoio. | Handlers would have to stop being `Send`, every timer would change, and Docker's default seccomp profile blocks io_uring | The plain request path is no longer where the time goes |
| An event loop of Corten's own for each core, with Tokio beside it (`6150f8817c` on `903be76c95`, 2026-12-16) | A handler that waits on `tokio::time` cost 19.9% more CPU at 64 connections and 73.8% more at 4,096, against a limit of 20% set before the run. `baseline` -5.9%. | Apps use Tokio's timers, and they cannot be redirected | Tokio's `EventLoop`, which a program's own loop drives, is stable. Since 1.55.0 it is there under `tokio_unstable` ([tokio-rs/tokio#8479 rt: add `EventLoop` and `LocalEventLoop` driven by a host event loop](https://github.com/tokio-rs/tokio/pull/8479)), and has not been tried here. |
| Tokio's `event_interval` at 16 and 256 in place of 61 (`e43df9a240`, 2026-12-18) | No gain at any load | 61 was as good or better everywhere | Tokio changes its scheduler |
| A worker that never sleeps (`e43df9a240`, 2026-12-18) | `async` +6%, and `baseline` +23% at one connection, for 6 to 344 times the CPU a request at light load | Burns a core to answer little | A real app needs it, and the spin is bounded by how often requests arrive |
| Encryption in the kernel (kTLS) for `json-tls` (`fb8d5c44bf`, 2026-12-16) | 1.2 to 2.4 microseconds more a response | The kernel's cost for each record is more than rustls's | Network cards that encrypt are a target |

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
| Three ways to make middleware, cancellation and error handling cheaper (2026-12-10, commit not recorded) | 205 instructions and one allocation fewer; CPU -0.23%, in 5 of 8 pairs | Not told from noise | A change there is needed for another reason |
| Keeping a thread's request state to use again (2026-12-10, commit not recorded) | 12 allocations to 6 and 808 instructions fewer; CPU 0.5% to 2.0% *more* at 24 workers, and 3,996 bytes more for each idle connection | Slower, and holds memory | An allocator that is much dearer than jemalloc |
| Keeping only the header map to use again (2026-12-10, commit not recorded) | 2 allocations fewer; CPU +0.94% at one worker, -0.26% at 24, where the same program twice differed by 0.43% | No gain | The same |
| Moving `FIELDS`, the header fields a planned answer adds, out of its thread-local (`65e919f03a`, 2026-12-21) | 28 to 123 instructions *more* | Dearer | Never, in this form |
| Passing the request on with fewer moves (`65e919f03a`, 2026-12-21) | 16 instructions fewer; none of the 13 copies went away | The compiler keeps the copies | A stage is being rewritten anyway |
| Passing the stop signal and the matched route beside the request, not boxed in its extensions (`65e919f03a`, 2026-12-21) | `get` -216 instructions (-1.7%), with a stale `Signal` in the prototype | It changes what middleware can read, and a mistake drops a privacy mark without a word | The public request type changes for another reason |
| Remembering the host check for a connection (after `fd25b4f1fe`, 2026-12-21) | 36 to 44 instructions fewer | Security state for a connection, for very little. Reading the host faster shipped instead ([#3508 Read an IPv4 Host a part at a time, and 127.0.0.1 as one word](https://github.com/corten-run/corten/pull/3508)). | The check gets dearer |
| A direct reader for a short query of whole numbers ([#3562 Read a short query of whole numbers without the general reader](https://github.com/corten-run/corten/pull/3562), `c597889dd2`) | 270 fewer where it applies (-2.2% to -3.3%); up to 964 more (+7.0%) where it gives up | No ceiling on what it costs other queries, and a second reader to keep right | The general reader itself can be made cheaper |
| Leaving out `Vary: accept-encoding` on an answer too short to compress ([#3510 Name no coding in Vary on an answer too short to code](https://github.com/corten-run/corten/pull/3510)) | Not measured | Wrong behind nginx with `gzip on`, which compresses from 20 bytes and adds no `Vary` by default | Never: a cache could mix the two |
| The empty body of a request without one, not boxed ([#1810 Hand a bodyless request the unboxed empty body, and pin a page request's allocations](https://github.com/corten-run/corten/pull/1810)) | One allocation and about 140 instructions fewer; cycles not resolved | No speedup shown | Corten's own connection changes its body type |
| Leaving a connection's deadline timer set between requests ([#3276 Leave a connection's deadline timer set between requests](https://github.com/corten-run/corten/pull/3276)) | Ordinary requests unchanged, `post-chunked` -77 | Tokio already leaves the entry in its wheel, so there was little to save | A profile shows `Sleep::reset` in it |
| One buffer for the start of an answer, shared by idle connections ([#3007 Share the initial answer buffer while connections are idle](https://github.com/corten-run/corten/pull/3007)) | The page count's upper bound was +7.9% against a limit of +1% | Failed its limit. Idle buffers are freed after some seconds instead ([#3435 Free an idle connection's read and answer buffers after six seconds](https://github.com/corten-run/corten/pull/3435)). | Not needed now |
| Finishing an API's text answer from its scope's policy ([#3067 Finish ordinary API text from its compiled scope policy](https://github.com/corten-run/corten/pull/3067)) | No reading of the whole | Nearly all of it shipped in smaller pull requests | Not needed now |
| The headers written for every answer, dropped to shorten it ([#3363 Let an app turn off the security headers and the default Cache-Control](https://github.com/corten-run/corten/pull/3363)) | 318 to 141 bytes an answer and no change in `baseline`'s rate | Bytes that small are not what limits it. It shipped as an opt-out, not for speed. | Answers cross a slow network in the test |
| `panic = "abort"` with x86-64-v3, and mimalloc (2026-12-15, commit not recorded) | +1.3% requests a second; +2.4% CPU | Abort ends the process where a panic is now one 500. mimalloc was dearer than jemalloc. | A new major version of an allocator |

## Compression and JSON

`json-comp` spends 64% of its cycles in the gzip coder (`d5b692a2cc`, 2026-12-31), and the arena's
score is the rate times the square of the size ratio, so bytes count there as well as time.

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| A gzip coder that inserts fewer positions and looks one byte ahead ([#3427 Write the gzip coder's own bytes: a table sized to the body, one lazy step, fewer inserts](https://github.com/corten-run/corten/pull/3427)) | 9% to 11% less CPU on `json-comp`, but text bodies 2.9% larger over 642 bodies, 89% of them larger. Each form that kept text small lost the saving. | Real pages would get bigger for a benchmark | A match finder that keeps both |
| Looking one byte ahead with two candidates for each match (55 bodies, `d5b692a2cc`, 2026-12-31) | Arena answers 6.8% smaller for about 40% more coder time. With one candidate 3.6% smaller, but 41 of the 55 bodies larger, by up to 9.7%. | The time costs more than the bytes gain | The coder's match search gets much faster |
| The work of libdeflate's level 5 (the same bodies) | 10% smaller for about 85% more coder time | The same | The same |
| Keeping a Brotli 5 copy of a kept page ([#1846 Send a kept page in brotli 5, made off the request once its due spreads the encoding's CPU](https://github.com/corten-run/corten/pull/1846)) | 184 bytes off a page of 6,124, first made after 26,564 hits | Background work for a small gain | Apps show pages kept long enough to repay it |
| Corten's own reader and writer for `serde_json::Value` (`543daae1f4` on `c996d50ee7`, 2026-12-31) | `json` -8.2% instructions in an ordinary build and no gain in a profile-guided one | The arena's entry and [the guide's fastest build](guide/deploy.md) are profile-guided | Profile-guided builds are not available to the apps that use `Value`, or the arena refuses them |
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
has the whole list with its counts. What ships is in [Choice 25](design/025-axum-router.md) and
[Choice 28](design/028-fixed-stages.md).

| Tried | Result | Why not | Look again when |
|---|---|---|---|
| The handler compiled into the stages' own future (`1ccbd3a3d8` on `9ce3c56350`) | A plain request 446 instructions more, the card-market program 2.2 MB larger | Worse on both. Only the first middleware is compiled in ([#3819 Run the first middleware of an area or API in the stages' own future](https://github.com/corten-run/corten/pull/3819)). | The compiler stops copying large futures |
| A scope's middleware joined into one chain by type (`144636084f` on `9ce3c56350`) | Nothing with one middleware; 465 fewer with three and 963 with five | `.middleware((A, B, C))` already saves 461 and 962 | Never: pass them as a tuple |
| The page layer behind a crate feature (`4dc8040c7f` on `18247eb5ea`) | Measured, then replaced | One crate in a build could switch another app's answers. A program with no `App` leaves the pages out by itself ([#3847 Leave an app's pages out of a program that serves an API with no App](https://github.com/corten-run/corten/pull/3847)). | Not needed now |
| `Server::drive`, for an accept loop of the program's own | 14,094 instructions a connection from Tokio's listener, 14,211 with a `Listener` around it, 15,958 through a channel | A `Listener` does it with what is public | A loop that cannot be a `Listener` |
| Writing the lines of `stage::Floor` from a compiled block | At most 765 of 8,199 instructions | The block lives in a router's table, which a service alone does not have | A service alone needs it |
| Reading an offer to switch protocols only when a handler asks for it | 316 to 319 instructions fewer for an offer nobody takes, with a larger struct | Only requests that carry such an offer gain | An app's clients send offers it does not take |

## Lessons

1. **Instructions are not time.** Cuts of 200 to 800 instructions moved CPU by less than one
   program differs from itself. Say before the run what would count as a win
   ([Choice 76](design/076-counted-or-measured.md)).
2. **Where the linker puts code moves cycles by up to 4%.** One build against another shows that
   too. Use the placement runs ([Choice 72](design/072-placement-runs.md)).
3. **A single short load can be far slower for no reason in the code.** 23% of loads on one shared
   host were, so the catalog count takes the least of three.
4. **Decide on the build people run.** Several gains were there in an ordinary build and gone in a
   profile-guided one.
5. **Look at the distribution, and past the load you aim at.** The accept and overload experiments
   each won the number they were for and lost p99 or another test.
6. **Measure the whole entry before a submission.** 0.9.0 was level with 0.6.0 on every arena test
   (one host of 48 CPUs, 24 for the server, six rounds, 2026-12-31), although many cuts between
   them had counted as savings.

## In the Choices

These Choices hold the most ideas measured and not chosen:
[25, the router and the connection](design/025-axum-router.md),
[28, the stages](design/028-fixed-stages.md),
[34, the listen queue](design/034-listen-backlog.md),
[70, kept pages](design/070-kept-pages.md),
[79, per-core workers](design/079-per-core.md),
[82, gzip](design/082-request-gzip-first.md) and
[88, a worker's timers](design/088-worker-timer.md).
