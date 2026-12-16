# Benchmark workloads

## Explicit execution

Run one group from the repository root. The [remote runner](../REMOTE.md) handles
the host, records the measured commit and downloads the results.

| Group | Command |
| --- | --- |
| [Catalog page](../catalog/README.md) | `node bench/remote.mjs --group catalog-page` |
| [JSON API](../json-api/README.md) | `node bench/remote.mjs --group json-api` |
| [Localized marketplace](../marketplace/README.md) | `node bench/remote.mjs --group localized-marketplace` |
| [Mixed production](../mixed-production/README.md) | `node bench/remote.mjs --group mixed-production` |
| [Full-stack browser](../fullstack-browser/README.md) | `node bench/remote.mjs --group fullstack-browser` |
| [Client-heavy screens](../client-heavy/README.md) | `node bench/remote.mjs --group client-heavy` |
| [Live delivery](../live/README.md) | `node bench/remote.mjs --group live-delivery` |
| [Recoverable live](../recoverable-live/README.md) | `node bench/remote.mjs --group recoverable-live` |
| [Hardening](../hardening/README.md) | `node bench/remote.mjs --group hardening` |

Publish the download with [publish.mjs](../results/publish.mjs) as described in
[Benchmark results](../results/README.md). For regressions, see
[Request Cost](../request-cost/README.md) and the [placement trend](../placement/README.md).

## Reading the challenger lists

The [registry](registry.mjs) selects Corten and two sets of challengers for each
workload: widely used frameworks and performance-oriented alternatives. These
labels explain selection, not rank. Compare native implementations doing the
same observable work. Use the measured commit for the intended roster and the
published result for what actually ran and passed. A missing app has no score.

**Record sources.** Where a group compares listing or item sources, the fixture
serves records from memory and the API serves them over HTTP. These rows compare
application work with and without an upstream request. An adapter may still use
a database during that work: in Mixed Production, Django writes alerts to SQLite
through its ORM and reads them back. The result includes that work but does not
isolate its cost. Do not use these rows to rank ORMs or predict the latency of a
database-backed search.

See [benchmark images](deployments.md) for how to check build tool versions.
