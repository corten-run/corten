# <a id="choice-feed-reconnect"></a>**A live feed gets one immediate retry; spread the retries that follow.**

[Back to the design index](../design.md#choices)

`subscribe()` uses `EventSource` to parse SSE, but closes the failed source and reopens at
its last applied cursor. The native retry waits for the server's `retry: 1000` even on an
isolated drop. The server still sends that hint for consumers that use native reconnect.
Once a stream has opened, its first drop schedules a zero-delay timer. A new patch or at
least one second open restores that retry. A loaded snapshot resets the failure count
before the immediate retry, but neither restores that retry nor resets the count after it:
empty streams alternating with `sync` cannot start a fast snapshot loop. The subscription's
signal owns both the source and the timer.

The old 20 to 80 ms spread charged even an isolated drop a median 50 ms of requested
delay. We cannot keep it just for restarts: shutdown ends the stream without a distinct
event. A `sync` instead means the cursor needs a fresh snapshot and keeps its own handling.
If a restart drops N healthy subscriptions, all N can now retry together. If those requests
fail, spread the second attempt over 1,000 to 1,250 ms after failure. Keep the existing
1, 1, 1, 2, 2, 4, 4 s backoff for stream and snapshot failures, adding a fresh uniform
0 to 250 ms only after the immediate retry is spent. Cap the sum at 30 s. This leaves
cold starts alone and gives retries a wider spread without adding another fast attempt.
Browser timers can coalesce and the cap removes jitter: this is not a server load bound.

Stands on: measured (12 alternating drops per build in Chromium with a routed Watchlist
feed, from stream error to replayed patch: median 51.85 ms at `9c1f109edc` (24.4 to
77.3), 0.9 ms at `02cdc5bf7` (0.6 to 1.2). In one simulated shared drop per build,
500 subscriptions with stub sources and timers requested at most 93 first retries in a
10 ms bin before, all 500 at zero after. With all immediate attempts failing together,
the busiest 10 ms bin held 27 second retries. These are requested delays, not arrivals.
Separately, one Node process opened 500 idle Watchlist feeds at once over loopback at
`02cdc5bf7`. All 500 readers registered in each of three bursts; median time to the
last opening frame was 42 ms (38 to 120). This tests local acceptance, not a production
restart, snapshot load or a new Recoverable Live result); bet (one burst is worth
avoiding the wait on every isolated drop).

Revisit when: a shared drop overloads a recovering server, shutdown acquires a distinct
signal, or quiet streams repeatedly back off despite replay being available.

Last checked: 2026-12-13, Watchlist at `9c1f109edc` and `02cdc5bf7`, Playwright 1.65.1.
