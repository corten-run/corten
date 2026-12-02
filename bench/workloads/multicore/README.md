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

## Gin with a bounded Go scheduler

For Catalog page and JSON API, use the normal Gin image and its `/app/itempage`
entrypoint. Keep one application process at every point, including one vCPU. Set
`GOMAXPROCS` to `1`, `2`, `4` or `8`, matching the app container's CPU quota and
affinity. For example, the two-vCPU app container gets `--cpus=2`, two assigned
CPUs in `--cpuset-cpus` and `--env GOMAXPROCS=2`. Keep `PROFILE=catalog-lean` for
Catalog page and the ordinary empty profile for JSON API; preserve the source,
fixture and upstream configuration for the selected workload.

`GOMAXPROCS` bounds simultaneous execution of Go code, not the number of Linux
threads. With the current Gin binary built using Go 1.27.4, use `GODEBUG=schedtrace=100` in an
**untimed** control to observe `gomaxprocs` from the scheduler; leave the trace off
in any timed run. Independently observe `cpu.max`, `cpuset.cpus.effective`, the
server's process affinity and the aggregate app memory limit. A scheduler trace
does not prove any of those bounds. See the [Go runtime environment documentation](https://pkg.go.dev/runtime#hdr-Environment_Variables)
(checked 2026-12-02).

## FastAPI worker topology is not yet comparable

The [documented Uvicorn worker command](https://fastapi.tiangolo.com/deployment/server-workers/)
does not keep the same topology from one to several workers. In the pinned
[Uvicorn 0.55.0 launcher](https://github.com/encode/uvicorn/blob/0.55.0/uvicorn/main.py),
one worker serves directly; more than one uses a supervisor. Local controls in
the built FastAPI image confirmed this at one and two vCPUs. Keep this deployment
out of a scaling series that requires a fixed topology; this does not say FastAPI
cannot scale. The ordinary launch and results are unchanged. A different supported
policy needs its own one-vCPU reference and parity evidence.

Tracked by [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445).
