# <a id="choice-work-where-fastest"></a>**Work happens where it is fastest for the user.**

[Back to the design index](../design.md#choices)

The server renders the first page, so it
arrives finished, and answers what only it can: a write, and data the page does not have. What
the page can do with what it already has (sorting, filtering, selecting, a total, showing and
hiding) is a handler, since no render is faster than no round trip; a view makes even 1,000
rows fast to change ([performance](../performance.md#client-heavy-screens)). Rust renders on the server
because it is the fastest renderer there, and plain JavaScript runs in the browser because no
framework or WASM layer is faster than the platform's own DOM calls. The scripts guide has the
table for choosing ([Server or browser](../guide/scripts.md#server-or-browser)).

Stands on: measured (views take over 1,000 server-rendered rows in 10.2 ms, ahead of the client
frameworks measured, Solid next at 16.2 ms; the client-heavy table in performance.md, median of
30 loads, round browser-4. That is one round of a number that has moved between runs (browser-2
measured 29.5 ms, three reruns of it 4.9, 20.7 and 6.3), and it rose from browser-3's 6.0 ms
on another CPU, Chromium and runtime while about half the loads now have a long frame of
rendering before views are ready and the page is ready after Svelte's and Vue's. Part of that
rise was the runtime's own evaluation at load, measured with `bench/browser/ssr.mjs` on one
Intel Core i9-10885H laptop with browser-4's Chromium (156.0.8078.4): taking turns with
`77002fe`, the round's commit took over 4.24 ms slower (standard deviation 1.03) in 8 pairs of
30 loads and 2.96 ms slower (0.62) in 4 more, and its evaluation was 9.4 ms against 5.9 (+3.5 ms,
medians of the loads with no long frame, no spread recorded); the round's median load had a long
frame, which probably accounts for part of the rest.
[#1246 Runtime: cut startup work on a long page (#1222)](https://github.com/corten-run/corten/pull/1246) cut evaluation by 4.14 ms (standard deviation 0.16, 6 runs of 30 loads) in another session
on the same laptop and Chromium, from a base (`8c2a1b71`) with the round's runtime at 10.15 ms to
the change's 6.00; the sessions' levels differ, so their differences compare. The next browser
round measures takeover again
([#1222 Taking over 1,000 server-rendered rows rose from 6.0 to 10.2 ms in round browser-4 while Solid's, Svelte's, Vue's and React's fell](https://github.com/corten-run/corten/issues/1222)));
value (Values 1: the work goes where it is fastest for the user).

Revisit when: Values 1 changes. A case measured against the scripts guide's table (Server or
browser) moves that case and the table, not this choice.

Last checked: 2026-11-11, round browser-4 on a Xeon Platinum 8358, on `3fb4b1ac`; 2026-10-23,
round browser-3 on a Xeon Platinum 8280, on `77002fe`; 2026-10-23, browser-2 and its three
reruns, recorded in the browser benchmark's README at `0cda9827`; 2026-11-11, an A/B of
`3fb4b1ac` against `77002fe` with `bench/browser/ssr.mjs` on an Intel Core i9-10885H laptop,
Chromium 156.0.8078.4; 2026-11-11, paired runs of `8c2a1b71` against `8c9e84fd` (the startup
change), the same laptop and Chromium.
