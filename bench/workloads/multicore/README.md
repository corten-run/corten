# Multicore deployment candidates

These are separate candidates for future application-vCPU scaling. Nothing here changes the
single-vCPU baseline, launches an official group, or qualifies a configuration for timing.

## Express with Node cluster

For Catalog page and JSON API only, keep the selected Express image, middleware, source and
environment, and use the benchmark's `express.mjs` launcher instead of the image's default
`node server.mjs` command. The launcher runs **one primary and N identical application workers**,
using Node's round-robin connection distribution. Use that topology at **every** point, including
one vCPU. A worker exiting invalidates the candidate process rather than starting a replacement.
Ordinary single-process results are not the one-vCPU baseline for this series.
For a clean shutdown, send SIGTERM to the primary only (the normal container stop).
SIGINT in the primary or a worker cancels the candidate (exit 130); a worker crash still
reports failure (exit 1), even if cancellation or clean shutdown was already requested.

In an isolated local control, mount this directory's `express.mjs` read-only at
`/opt/express-cluster.mjs` and invoke it from the image's `/app` working directory:

```sh
PROFILE=catalog-lean node /opt/express-cluster.mjs catalog-page 2
```

Set the container quota and affinity independently to the same profile (1, 2, 4 or 8 vCPUs).
The count in the launch command is not proof of either limit. Allocate one aggregate app
memory budget, not a fresh allowance per worker. Count the primary along with the workers;
report supporting services separately under their own bounds. Do not extend this process
model to in-memory live subscriptions or other stateful workloads without proving their
cross-worker behavior.

The checked-in Express image currently pins Node 26.13.1. See the
[Express production guide on clustering](https://expressjs.com/en/advanced/best-practice-performance.html#run-your-app-in-a-cluster)
and [Node cluster documentation](https://nodejs.org/docs/latest-v26.x/api/cluster.html)
(checked 2026-12-01). Use an empty `PROFILE` for JSON API and retain the ordinary source,
fixture and upstream settings for the selected workload. The launcher's marker names the
requested group and counts listening workers; it does not verify the app profile. Qualification
still needs the exact app image, same-run kernel quota, process affinity and topology
observations, Catalog and JSON API native parity for each deployment under both sources, and
the companion workers' resource and parity evidence. No scaling comparison or workload timing
is recorded here.

Tracked by [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445).
