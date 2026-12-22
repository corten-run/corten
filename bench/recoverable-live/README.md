# Recoverable Live

Whether a live screen ends up right after things go wrong. Each app shows the same keyed list in a
real browser and must pass six journeys. The result is pass or fail; nothing here is a timing.
[Live Delivery](../live/README.md) measures speed and load.

```sh
node bench/remote.mjs --group recoverable-live
```

That builds Corten, Phoenix, Rails, Laravel, ASP.NET Core, Leptos and Topcoat from
`bench/live/apps` on a throwaway droplet (see the [remote runner](../REMOTE.md)). Locally,
`node bench/recoverable-live/run.mjs <round>` does the same with Docker and Playwright's Chromium.

## The journeys

Every journey starts from five rows and publishes 1,044 numbered changes: upserts, removals and
reinsertions. One delivery in each is sent twice and must apply once.

1. **Normal:** every change arrives once and in order.
2. **Disconnect:** one change is published while the client is away.
3. **Missed updates:** three are.
4. **Expired history:** 1,027 are, more than the server keeps, so the client must load a new snapshot.
5. **Gap:** the server drops one delivery. The client must notice and recover.
6. **Slow reader:** the app's own queue is held until it overflows its 1,024 changes. The client
   must be told and load a new snapshot. This holds the queue inside the app, not the network.

A journey passes when the rows on screen, the count of applied changes and the order are right, the
browser's own network records agree with what the page reports, recovery took at most 10 seconds,
and leaving the page releases the subscription within 5 seconds. Each app has one CPU and 1 GiB.
The apps do not log in, run on several nodes or survive a restart here.

## Results

`results/<round>/coverage.json` lists every app and journey. Each journey's capture is next to it as
`<app>-<journey>.json.gz`, including one that failed. A journey that did not run is reported as not
run, never as a pass. The [port contract](../live/PORTS.md) says what an app must provide.
