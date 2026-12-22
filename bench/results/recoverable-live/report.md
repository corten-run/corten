# recoverable-live

Measured commit: `8d0802448f58d2934a09f6a17482f6b4a23cc89b`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T14:33:58Z

Runner exit: 1

5 passes, each with a fresh container and browser per app and a different app first. Figures are median [min–max] over the passes that measured that level. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

CPU is whole-container time divided by the updates delivered. Arrival is from the start of a publication until its update reaches the subscriber's page, before the page draws it. Phoenix's is taken after LiveView has patched the page, so it reads high. Laravel's is taken after the page's follow-up request has rendered the update, so it reads high. Current memory is a container sample, not a peak. `summary.json` has every pass and level. These are not saturation measurements. The selected group did not complete all parity and measurement gates in every pass. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measured passes | CPU µs per update (4 clients) | Arrival p50 ms (1 client) | Arrival p50 ms (2 clients) | Arrival p50 ms (4 clients) | Arrival p95 ms (4 clients) | Current MiB (4 clients) |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | 5/5 | 194 [187–199] | 2.2 [2.1–2.3] | 2.3 [2.2–2.3] | 2.3 [2.3–2.4] | 3.0 [2.9–3.1] | 4.3 [3.9–9.5] |
| phoenix | passed (6/6) | 5/5 | 969 [947–991] | 5.4 [5.2–5.5] | 5.0 [4.8–5.3] | 4.6 [4.5–4.9] | 7.2 [7.2–7.3] | 132.4 [126.1–134.5] |
| rails | passed (6/6) | 5/5 | 1353 [1180–1376] | 2.7 [2.7–2.8] | 3.0 [2.9–3.1] | 3.6 [3.5–3.8] | 6.2 [5.3–7.0] | 105.7 [102.8–106.9] |
| laravel | passed (6/6) | 3/5 | 13787 [13685–14547] (3/5) | 22.1 [21.7–22.6] | 160.4 [81.0–599.2] | 215.4 [136.3–265.8] (3/5) | 728.8 [402.4–1198.0] (3/5) | 170.5 [168.1–175.7] (3/5) |
| aspnet | passed (6/6) | 5/5 | 797 [630–1467] | 2.7 [2.5–2.8] | 2.7 [2.6–2.8] | 2.7 [2.6–2.9] | 3.3 [3.2–3.7] | 44.9 [44.8–47.1] |
| leptos | passed (6/6) | 5/5 | 194 [191–198] | 2.1 [2.1–2.3] | 2.1 [2.1–2.3] | 2.3 [2.2–2.4] | 2.9 [2.6–3.9] | 9.9 [7.7–10.2] |
| topcoat | passed (6/6) | 5/5 | 464 [453–474] | 4.3 [4.2–4.4] | 4.3 [4.0–4.4] | 4.4 [4.3–4.4] | 5.7 [5.2–5.9] | 10.8 [10.5–20.0] |
