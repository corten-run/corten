# recoverable-live

Measured commit: `ba28a7d6c1c4fb02175d79f06b747e97a969ad1f`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T17:16:23Z

Runner exit: 0

Every app passed every journey. Each journey runs once in Chromium and is pass or fail: every update is applied once and in order, the rows end up right, recovery finishes within 10 s, and the server releases the subscription. These are not timings.

| Adapter | Result | Normal | Disconnect | Missed updates | Expired history | Gap | Slow reader |
|---|---|---|---|---|---|---|---|
| corten | Pass | pass | pass | pass | pass | pass | pass |
| phoenix | Pass | pass | pass | pass | pass | pass | pass |
| rails | Pass | pass | pass | pass | pass | pass | pass |
| laravel | Pass | pass | pass | pass | pass | pass | pass |
| aspnet | Pass | pass | pass | pass | pass | pass | pass |
| leptos | Pass | pass | pass | pass | pass | pass | pass |
| topcoat | Pass | pass | pass | pass | pass | pass | pass |
