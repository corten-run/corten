# Live Delivery

Run the group with `node bench/remote.mjs --group live-delivery` (see the
[remote runner](../REMOTE.md)). The driver builds Corten, ASP.NET Core, Express,
Phoenix, Rails, Gin, Drogon and Leptos from source. [Recoverable Live](../recoverable-live/README.md)
uses the same driver with a different roster and additional recovery checks.

## What is exercised

`bench/workloads/live.mjs` supplies the versioned fixture and validates actual browser
observations: five initial keyed rows, 1,044 numbered upserts/removals/reinsertions, plus a
post-detach publication. Initial/recovery snapshots read the authoritative native state,
replace the displayed rows, and report materialization work. Effect IDs and a separately
incremented visible effect counter detect replayed side effects. Captured application rows
are read back from the DOM, not calculated by the reference-state helper.

Delivery runs normal and held-consumer overflow journeys. Recovery adds forced disconnect,
missed writes, expired history and a dropped native update followed by gap detection. Replay
includes a retained boundary event, and every journey injects a real duplicate transport
event. Expired cursors, gaps and overflow cause authoritative snapshots. Faults are explicit
native benchmark control endpoints, not production features or silently repaired traces.

The slow-consumer test holds the **native queue consumer**, fills its 1,024-event queue, and
publishes once more. The overflow notification contains counters taken at saturation, before
the queue is released; the browser then resnapshots. Queue and history peaks are
updated on mutation, including between observations. This
is not a TCP slow-reader, proxy, kernel socket-memory or fan-out load test. ASP.NET and Gin
retain one in-flight frame outside the queue. Express records writable-buffer
bytes/peak and destroys an over-budget writer; ASP.NET awaits Kestrel's writer and Gin flushes
each frame synchronously. Replay copies, overflow slots, wake signals, live tasks, state rows,
snapshot reads, native CPU/memory counters and emitted bytes are inventoried in raw evidence.
Express counts SSE frame bytes; ASP.NET/Gin count JSON payload bytes, not framing overhead.
Default transport buffers and kernel memory are not presented as measured queue bounds.

The publisher's acknowledged write is recorded before the application's queued effect is
applied. This explicit correctness barrier avoids confusing an SSE event arriving before its
HTTP publish response with an unacknowledged write. `receivedAt` and raw Chromium native SSE
messages retain actual arrival observations separately. Setup/recovery durations and native
CPU/memory/byte observations include the probes' instrumentation and this barrier; they are
not standalone production latency/efficiency numbers. Each app container has one CPU and
1 GiB with no extra swap; only one correctness browser journey is active. A journey has a 180-second deadline,
individual waits are bounded, startup is bounded, and owned containers are removed
in `finally`. The local browser runs outside that app budget and is explicitly inventoried.
Chromium is owned by one adapter at a time: it starts after the app is ready and closes before
the next adapter. A disconnect remains a case failure with its browser stage, not an app crash
or a retried success. Cooperative cancellation stops the run instead of opening another
browser. The runner saves the attempted scenario and fan-out prefixes in the usual manifests,
including failures; unattempted cases have no synthetic receipts and a cancelled round never qualifies. This does not recover writes interrupted by an abrupt process or host loss.

The lifecycle test in `browser-lifetime.test.mjs` drives the production adapter loop with
bundled Chromium and the ASP.NET and Express clients on loopback. It deliberately closes the
first browser, checks the recorded failure, and verifies that the next adapter completes its
normal journey. Cancellation tests exercise the same loop without starting app images or timing fan-out.

Each final detach closes the real EventSource and waits for the native subscription, writer
task and queue to reach zero. The independent post-detach write is acknowledged, followed
by another zero-resource observation and unchanged DOM/effects after at least 150 ms.
Retained history may remain at its finite bound; no service is shared between apps. No authentication, multi-node or process-restart durability is claimed.

## Bounded fan-out

The driver runs the actual keyed application at 1, 2 and 4 simultaneous browser screens on
one native app instance, after all of that app's group-specific correctness scenarios pass.
Every level resets the same five-row state, publishes the same 60 upserts/removals/reinserts
at an offered 20 events/second, and checks every native wire delivery, DOM state and effect.
More than 500 ms publisher schedule lag fails the level; a snapshot concealing loss fails it.
Each level has a 90-second hard bound, and includes a duplicate native delivery plus final
detach, post-detach publication and zero-resource observation. Native ports cap readers at 16.

On a schedule-lag refusal, the `native-live-fanout-failure/v1` artifact can include
`publisherLag`: the one-based attempted `sequence` (not sent), `lagMs` from its scheduled
time to the refusal check, and `previousSendMs`, the preceding awaited browser publish
duration, or `null` at sequence 1. The durations use the existing monotonic clock readings,
are not rounded, and do not isolate server or transport time. An invalid or inconsistent
reading omits the diagnostic, not the failure. Successful levels do not write these fields.

Browser context closure and any follow-up reader probe share one 5-second cleanup bound.
The runner confirms every context close; a rejection or unconfirmed close stops the run
without probing and records `context-close` beside the original failure. After a failed
level with confirmed closes, the runner reads `GET /parity/resources` in the time left
before starting another level on that instance.
Only a direct HTTP 200 with numeric `connections: 0` and `subscriptions: 0` within that
bound permits the next level. Valid nonzero counts can settle; a fetch error, malformed or
unavailable response, or timeout stops the run. The original failure is kept with a fixed
`teardownFailure` code (`fetch`, `malformed`, `unavailable`, or `timeout`), not response
text.
Later levels are unattempted, not replaced with failure artifacts or eligible for
qualification. Successful levels make no extra requests; the rate and lag gate are unchanged.

Arrival latency runs from the publisher browser's actual publication start to `receivedAt`
in each subscriber, with Chromium time origins retained. Each client reads `receivedAt` at the
earliest point its framework gives it: before the update is applied, except in Phoenix (after
LiveView patches the page) and Laravel (after the follow-up request that renders the update),
which therefore read high. The browser frame observations retain the first animation frame
seeing a version and the following one, as evidence that every update could be drawn. They are
not a latency: the 50 ms publish interval is exactly three 60 Hz frames, so a pass keeps
whatever frame phase it started with, and that phase moved a p95 by up to 15 ms between passes
of the same build ([#3416 Live Delivery: Corten's p95 at four clients trails Gin's on five consecutive runs, and its memory sample is above Gin's on three](https://github.com/corten-run/corten/issues/3416)).
Server cost uses actual cgroup CPU usage and current/peak memory,
including all processes in the declared container topology. Memory peak is explicitly since
container start, including qualification/setup; it is not relabeled as an isolated level peak.
Browser process costs are separately retained, outside the server's one-CPU/1-GiB budget.

## Results

A round is five passes of everything above. Each pass gives every app a fresh container and
browser and starts one app further down the roster. The report shows each figure as the median
and range of the passes, and treats one app as ahead of another only when their ranges do not
overlap. A failed pass is counted in the report, not retried or dropped.

The runner writes a `coverage.json` naming the passes under
`bench/live/results/parity/remote`, and each pass's own `coverage.json` and native receipts
under `pass-1` to `pass-5`. [Validation](VALIDATION.md) describes which
measurements can be published and what a failed or incomplete run means.
See the [port contract](PORTS.md) for application and resource requirements.
