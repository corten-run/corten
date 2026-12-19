# Client Heavy

Run `node bench/remote.mjs --group client-heavy` from the repository root.
See the [remote runner guide](../REMOTE.md) for setup and collection.
Publish the downloaded directory with
`node bench/results/publish.mjs client-heavy <run-directory>`.

## What runs

The launcher installs the [locked browser dependencies](../browser/README.md),
Rust and Chromium. The runner builds Corten, React, Vue, Solid, Svelte and Remix
from that checkout. Corten's Rust generator renders the screen and writes the
views module. The other adapters use their production compilers. A loopback
server serves the resulting files. The runner checks the loaded bytes against
the build, not just the server's status code.

All six apps get the same seeded fixture: 100 initial rows, 100 appended rows,
a 1,000-row create and 200 dashboard cards. The [oracle](../workloads/client.mjs)
checks the loaded data and visible DOM, including row and card identity, after
real clicks and input events. It rejects missing or reordered actions, incorrect
updates, browser errors and network work during local operations. After unmount,
a further tick must leave the DOM unchanged and no subscriptions, connections,
listeners, timers or pending tasks. Cleanup has a two-second bound and a
100 ms observation interval. Each journey has a 30-second deadline.

Each built adapter must pass a separate untimed qualification. Three measurement
blocks then rotate the roster by two positions at a time. Every sample gets a
fresh browser context and the same checks. A failed sample stays in its block,
without a retry. The runner stops if it cannot confirm context closure. It also
checks browser and server shutdown before writing the result.

## Reading results

`results/result.json` records the measured commit, versions, workload, build
outcomes, per-app samples and cleanup under `client-heavy-native/v4`. A missing,
failed or unsupported app remains visible. Only a full set of three successful
measurements passes a cell. The published table shows the count of passing
samples and their median [minimum–maximum] for mount-ready and large create.
The browser clock runs from mount or dispatch through settling, not through
the subsequent DOM checks for an action. These ranges are not confidence
intervals. Fresh contexts do not reset browser or host caches.

Exit 2 means the diagnostic completed successfully, not that the apps are
ranked or ready for load. Exit 1 means failure. The old browser rounds used
different fixtures and are not comparable.

## Browser inputs

The [2026-12-14 npm observation](../workloads/latest-stable.json) records Solid,
`@solidjs/web` and the [compiler](https://registry.npmjs.org/@solidjs/compiler/2.0.4).
The build uses Solid, web and the transitive Signals runtime at 2.0.5 with
compiler 2.0.4. The [compiler checks](compiler.mjs) bind the package manifests,
native addon and the runtime files in esbuild's production input list to the
integrity-checked npm archives. The historical Solid 1 check still
[requires Babel 7](../fullstack/refresh-node-runtime.md#babel-8-is-blocked).

The build uses Svelte 5.61.1, published on December 15 and eligible after the
three-day freshness wait. The separate [Svelte check](https://registry.npmjs.org/svelte)
on December 16 recorded that release, so the freshness check no longer reports
Svelte as behind. This changes no earlier result.

## Checks

`npm run check:client-heavy` exercises the observer, comparison and cleanup.
After the locked install, `node --test bench/client-heavy/dependency-smoke.test.mjs`
checks compiler inputs and drives all five JavaScript adapters in Chromium.
`native.test.mjs` uses `CLIENT_NATIVE_DIR` pointing at a built native directory
for the six-app control and deliberate DOM, network, timeout and leak failures.
On Linux, `CLIENT_LINUX_CONTROLS=1` enables the process-image and browser
controls in `linux-controls.test.mjs`. These tests do not publish results.
