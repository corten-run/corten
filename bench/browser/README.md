# Client Heavy build inputs

This directory holds the [Client Heavy](../client-heavy/README.md) locked npm
install and the [Rust generator](gen/src/bin/client.rs) for Corten's screen.
The current comparison uses the adapters in `bench/client-heavy/apps`, not
the historical apps here.

`npm --prefix bench/browser ci` installs the compiler dependencies. The locked
dependency smoke runs `node bench/browser/build.mjs --check-legacy-solid` to
compile the Solid 1 server, hydration and handwritten entries. This is not the
Solid 2 comparison adapter. Without that argument the build generates the
declarations for `npx tsc -p bench/browser/jsconfig.json`.

The following notes explain the [historical figures](../../docs/performance.md#client-heavy-screens).
The [archived browser rounds](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/browser/results)
measured a different workload.

## On Linux, against the most used frameworks (round browser-4)

The completed browser pass ran on 2026-11-11 at `3fb4b1ac` on a c-8 Xeon
Platinum 8358 with Linux 6.8 and headless Chromium 156.0.8078.4. The original
suite stopped after fixture and build problems. Only the separate run with
Cargo on the path, from 14:58:33 to 15:06:53 UTC, supplied the browser numbers.
All apps passed the DOM checks after each action. Server-rendered apps kept
all 1,000 rows at startup.

## On Linux, against the most used frameworks (round browser-3)

The earlier pass ran on 2026-10-23 at `77002fe` on a c-8 Xeon Platinum 8280
with Ubuntu 24.04 and headless Chromium 148.0.7778.96. The fourteen server apps
had stopped before this pass. It used the same DOM and startup checks.

### Creating many rows

Creating 10,000 rows was profiled against Solid and plain JavaScript on a c-8 droplet (Xeon
Platinum 8280), clearing and creating 60 times per build and alternating builds. Views cost about
27 ms more than Solid; three parts of that were not the DOM work every app does:

| | Cost per 10,000 rows | Now |
|---|---|---|
| The runtime read every `data-ref` of the new rows to learn which ref names joined | about 8 ms | one selector query per name when many rows join one parent |
| `rows().replace` looked up every key in an empty map on a first fill | about 2 ms | skipped when there is nothing to keep |
| `fill` called `toggleAttribute(name, false)` on every new row | about 2 ms | checks `hasAttribute` first |

| Create 10,000 rows (ms, median of 60) | Before | After | Solid | Plain JS |
|---|---|---|---|---|
| Laid out | 89.9 | 78.6 | 63.6 | 61.1 |
| Table hidden (no layout) | 75.8 | 66.5 | 63.7 | 54.2 |

Takeover was the same before and after (5.45 ms each, eight alternating runs of 30 loads), and a
row's heap went from 116 to 101 bytes. With the table hidden, views are within 3 ms of Solid.
What is left is the cost of keeping each row's key and refs in the page: writing `data-key` is
about 4 ms per 10,000 rows and the remaining ref scan 1-2 ms. Moving them out of the page would
give back the takeover and memory that come from reading the page instead of rebuilding it, so
they stay. Building the rows from one HTML string was about twice as slow.
