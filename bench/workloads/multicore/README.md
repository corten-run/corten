# Multicore deployment candidates

These are separate candidates for future application-vCPU scaling. Nothing here changes the
single-vCPU baseline, launches an official group, or qualifies a configuration for timing.

For every candidate below, qualification needs the exact app image, same-run kernel quota,
process affinity and topology observations, and native parity for every workload the candidate
proposes to time at each allocation under both fixture and HTTP upstream. A candidate for
both Catalog page and JSON API must qualify both. Verify companion services' resource bounds
and parity separately. Passing a topology check alone does not admit a candidate to timing.

### Check one live container before timing

On the Linux Docker host with the full cgroup v2 hierarchy mounted, run the
read-only topology check against a container you already started and its
expected immutable image. Pass the intended budget, not Docker's reported
settings. For example, for one application process on CPUs 0 and 1:

```sh
node bench/workloads/multicore/topology.mjs "$container_id" "$expected_image_id" 2 0-1 1073741824 0
```

The last argument is the number of direct worker processes: zero for a
single process, or the vCPU count for a primary plus workers. The probe
checks kernel quota and CPU set, the cgroup hard memory limit (`memory.max`),
and every observed thread's affinity. It refuses paused, restarting or frozen
observations, nested app cgroups, parent CPU quota or hard memory limits, and
differences in container identity or process/thread census observed between the
two samples. This is not an atomic or continuous observation. It does not
check swap limits or reclaim throttling (`memory.high`). A Docker Desktop or
delegated cgroup view is not a substitute for the host hierarchy. Keep the
output with the untimed parity observation. Establish actual core utilization,
runtime-specific worker settings, process roles, and the bounds of companions
such as the upstream separately.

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
requested group and counts listening workers; it does not verify the app profile.

## Gin with a bounded Go scheduler

For Catalog page and JSON API, use the normal Gin image and its `/app/itempage`
entrypoint. Keep one application process at every point, including one vCPU. Set
`GOMAXPROCS` to `1`, `2`, `4` or `8`, matching the app container's CPU quota and
affinity. For example, the two-vCPU app container gets `--cpus=2`, two assigned
CPUs in `--cpuset-cpus` and `--env GOMAXPROCS=2`. Keep `PROFILE=catalog-lean` for
Catalog page and the ordinary empty profile for JSON API; preserve the source,
fixture and upstream configuration for the selected workload.

`GOMAXPROCS` bounds simultaneous execution of Go code, not the number of Linux
threads. With the current Gin binary built using Go 1.27.5, use `GODEBUG=schedtrace=100` in an
**untimed** control to observe `gomaxprocs` from the scheduler; leave the trace off
in any timed run. Independently observe `cpu.max`, `cpuset.cpus.effective`, the
server's process affinity and the aggregate app memory limit. A scheduler trace
does not prove any of those bounds. See the [Go runtime environment documentation](https://pkg.go.dev/runtime#hdr-Environment_Variables)
(checked 2026-12-02).

## Drogon with quota-aware I/O threads

For Catalog page and JSON API's `catalog-v1` payload, use the checked-in Drogon image and its
`/app/server` command. Keep one process from the one-vCPU reference through 2, 4 and 8 vCPUs.
The [launcher](../../fullstack/apps/drogon/src/main.cc) sets the I/O thread count to the
smaller of the affinity width and the cgroup CPU quota rounded up, with a minimum of one.
It passes that count to
[`setThreadNum` in the pinned Drogon source](https://github.com/drogonframework/drogon/blob/571161281fb14bc583a33d84b527985cb7b084cf/lib/src/HttpAppFrameworkImpl.cc#L348-L357)
(checked 2026-12-07). The launcher does not change the process's affinity.
Do not use fractional quotas or a wider affinity set for this series:
set both to the intended allocation, for example `--cpus=2 --cpuset-cpus=0-1` for two vCPUs.
Keep one aggregate 1 GiB app memory limit. Use `PROFILE=catalog-lean` for the Catalog page
and the ordinary empty profile for `catalog-v1` JSON. Preserve the fixture and upstream
settings; account for the upstream in its own CPU and memory budget.

In an untimed control, read `cpu.max`, `cpuset.cpus.effective` and `memory.max` and check the
process census and every app thread's affinity before and after requests. Count
`DrogonIoLoop` threads separately from all app threads: the I/O setting is not a thread limit.
[Local built-image checks on #1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445#issuecomment-7446772046)
saw one process and N I/O threads for N vCPUs. Fixture reads left
N+1 threads including the main thread. HTTP-backed reads left N+13, still within the same
affinity and shared app budget. These are local observations, not guarantees about other
hosts or a measurement of core utilization. A non-series control with two eligible CPUs
but only one vCPU of quota saw one I/O thread; affinity alone would give the wrong count.
The checks covered representative page and JSON reads, missing records and HTTP upstream
errors, not full native parity or admission to timing. Use the full host topology check and
native parity before a comparative run.

## Corten with a bounded Tokio scheduler

For Catalog page and JSON API's `catalog-v1` payload, use the checked-in
Catalog Corten image recipe and its `/server` command. Keep one
application process at every point, including one vCPU. Set `TOKIO_WORKER_THREADS`
to `1`, `2`, `4` or `8`, and separately give the app the matching CPU quota and
affinity. For example, use `--cpus=2 --cpuset-cpus=0-1 --env TOKIO_WORKER_THREADS=2`
for a two-vCPU candidate on CPUs 0 and 1. Keep a single app memory limit across
its threads. The pinned [Tokio 1.54.1 runtime builder](https://github.com/tokio-rs/tokio/blob/tokio-1.54.1/tokio/src/runtime/builder.rs#L529-L545)
uses this variable for the multi-thread scheduler unless the application overrides
its worker count; the benchmark uses `#[tokio::main]` without an override
(checked 2026-12-03).

Keep the two workload builds distinct. Use `CATALOG_LEAN=1` at build and
`PROFILE=catalog-lean` at run for Catalog page. Use the default feature build
and empty `PROFILE` for `catalog-v1` JSON API. The `marketplace-v2` JSON payload
uses a different image and was not checked. Do not use the ordinary default
deployment as the one-CPU result for this series. Preserve the workload's fixture
or HTTP upstream settings, and account for the API upstream separately under its
own CPU and memory limits.

For an untimed Linux cgroup v2 check, observe `cpu.max`, `cpuset.cpus.effective`
and `memory.max` in the app container. Check the server's process tree and each
thread's `Cpus_allowed_list`, not just the container launch flags. The local
startup and read control checks `/proc/1/task/*/comm` for the main `server`
thread and the requested number of `tokio-rt-worker` threads. JSON API also
has one `corten-clock` thread for connection timeouts; the lean profile
disables both timeouts so it has no clock thread. Count that thread in the
app's shared CPU and memory budget, not as another Tokio worker. Treat thread
names only as a sanity check: even an untimed request can start a blocking
thread with the same name, for example to resolve an upstream hostname. The
local API read control used a numeric upstream IP. These observations do not
establish per-worker utilization or scaling.

## axum + Maud with a bounded Tokio scheduler

For Catalog page and JSON API's `catalog-v1` payload, use the checked-in
[axum + Maud image](../../fullstack/apps/axum-maud/Dockerfile) and its normal
`/app/server` command. It uses `#[tokio::main]` without a worker-count override.
Use the same Tokio 1.54.1 scheduler setting as the Corten candidate:
`TOKIO_WORKER_THREADS=N` for N = 1, 2, 4 or 8. Set the app quota and affinity
separately to match N; for example, `--cpus=2 --cpuset-cpus=0-1` for N = 2.
Use one aggregate 1 GiB app memory limit at every point. Keep
`PROFILE=catalog-lean` for the page and an empty profile for JSON. Preserve the
fixture or API source, and account for the API upstream under its own budget.

On the [2026-12-07 source](https://github.com/corten-run/corten/tree/881a67093658e438769bc26f818696ae67466648/bench/fullstack/apps/axum-maud),
an untimed Linux Docker Desktop control saw one app process and N Tokio
workers plus the main thread in both samples of all 16 allocation, profile
and source combinations. The sampled app cgroup quota, effective CPU set,
hard memory limit and each app thread's affinity matched the intended bounds.
A known and a missing record returned HTTP 200 and 404 respectively, and the
shared HTTP source counted the API reads. The control used a numeric upstream
address; at other settings a Tokio blocking thread can share a worker's name.

This is a new candidate, not a replacement for the existing one-vCPU baseline.
These are local observations of app threads and representative reads, not
full Linux host-hierarchy admission, native parity, proof of core utilization
or scaling measurements. Run the host topology and companion-service checks
and full parity before timing.

## Spring Boot with a bounded JVM processor count

For Catalog page and JSON API's `catalog-v1` payload, use the normal Spring
image and its `java -jar app.jar` entrypoint. Keep one JVM at every point,
including one vCPU. Set `JAVA_TOOL_OPTIONS=-XX:ActiveProcessorCount=N` for
`N` equal to `1`, `2`, `4` or `8`, with the matching container quota and
affinity. For example, give the two-vCPU app `--cpus=2 --cpuset-cpus=0-1`
and `--env JAVA_TOOL_OPTIONS=-XX:ActiveProcessorCount=2`. Use the ordinary
empty profile for JSON API and preserve the usual fixture or HTTP upstream
settings. The Spring Catalog page is a standalone read control: Spring is
not in the grouped Catalog page roster, and setting `PROFILE=catalog-lean`
does not make its Catalog implementation lean or establish parity. Keep one
aggregate 1 GiB app memory limit and account for the upstream separately under
its own CPU and memory limits.

The current Spring Boot 4.1.2 recipe runs Temurin 27.0.1.1. The
[Java 27 launcher documentation](https://docs.oracle.com/en/java/javase/27/docs/specs/man/java.html#advanced-runtime-options-for-java)
describes how this option sets the processor count the VM uses to size pools
such as garbage collection and ForkJoinPool (checked 2026-12-04). It does not
fix the number of Tomcat threads or bind them to CPUs. For an untimed control,
put `-XX:+PrintFlagsFinal -XshowSettings:system` before `-jar app.jar`. Check
that `ActiveProcessorCount` was set to `N` and that the effective CPU count
matches. The effective count alone can match without the override. Independently
check `cpu.max`, `cpuset.cpus.effective`, `memory.max`, the JVM's process and
thread affinity, and the actual JVM and Tomcat thread topology before
qualification. Leave the startup diagnostics out of timing. Do not use the
ordinary default launch as the one-vCPU point for this series.

## ASP.NET Core with fixed workstation GC

For a separate Catalog page and `catalog-v1` JSON API candidate, use the checked-in
[ASP.NET Core image](../../fullstack/apps/aspnet/Dockerfile) and its normal
`dotnet ItemPage.dll` command. Keep one JIT/Kestrel process and one aggregate 1 GiB app
memory limit at every point. At N = 1, 2, 4 or 8 app vCPUs, set
`DOTNET_PROCESSOR_COUNT=N` and `DOTNET_gcServer=0`. Set the app CPU quota and affinity
separately to match N. Use `PROFILE=catalog-lean` for Catalog page and the ordinary
empty profile for JSON API. Keep the fixture and HTTP upstream settings, and account for the
upstream under its own CPU and memory limits.

Microsoft documents the [processor-count override](https://learn.microsoft.com/en-us/dotnet/core/compatibility/core-libraries/6.0/environment-processorcount-on-windows)
and [workstation and server GC settings](https://learn.microsoft.com/en-us/dotnet/core/runtime-config/garbage-collector)
(checked 2026-12-07). The processor count the runtime sees is not a kernel resource bound.
In a two-vCPU control with default GC and CPUs 0-1, a server-GC thread was pinned to CPU 0.
That stayed inside the budget but did not satisfy the existing full-affinity-mask check.
The separate workstation-GC candidate passed that predicate at both local samples in all
16 allocation, workload and source combinations. An untimed startup diagnostic observed
.NET 11.0.0, the requested runtime processor count and workstation GC at all four allocations.
See the control receipt on
[#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445#issuecomment-7474162822)
for quotas, thread counts and representative native read checks.

Use this configuration only as its own series, including its one-vCPU reference. Do not
replace the ordinary ASP.NET deployment, treat workstation GC as the best production setting
or apply this result to the separate Native AOT adapter. The local observations do not prove
core use, native parity, full host-topology admission or scaling. Leave the diagnostic out
of timing and pass the normal host, companion-service and parity gates before comparison.

## ASP.NET Native AOT without GC thread pinning

For a separate JSON API series, use the checked-in
[Native AOT image](../../fullstack/apps/aspnet-aot/Dockerfile) and its
`/app/ItemJson` entrypoint. This adapter serves `catalog-v1` and
`marketplace-v2` JSON, not Catalog pages. Keep one process and one aggregate
1 GiB hard memory limit at every width, including the one-vCPU reference.
Set quota and affinity to the same width (1, 2, 4 or 8 vCPUs) and use
`DOTNET_GCNoAffinitize=1` at all four points. For example, on CPUs 0 and 1
use `--cpus=2 --cpuset-cpus=0-1 --memory=1g --env DOTNET_GCNoAffinitize=1`.
Preserve the workload's source settings and account for the HTTP upstream
under its own CPU and memory limits.

[.NET's GC settings](https://learn.microsoft.com/en-us/dotnet/core/runtime-config/garbage-collector#affinitize)
document that this setting disables server-GC thread pinning without forcing
workstation GC (checked 2026-12-09). At one vCPU the runtime can select
workstation GC itself. The local untimed Docker Desktop recheck at
`748fbed19870866bc5a3f278ba26a5bfd3512b54`, recorded in
[#3027 Document a separate Native AOT multicore JSON candidate](https://github.com/corten-run/corten/pull/3027),
used SDK 11.0.101 and sampled one process with the expected container quota,
CPU set and hard memory limit before and after representative reads. At 2, 4
and 8 vCPUs the stock image had 2, 4 and 8 named server-GC threads with narrower
masks inside the assigned CPUs. Those six width/source cells did not meet the
full-mask predicate. With only this setting changed, all eight width/source
cells met it at both samples, and the server-GC thread counts at 2, 4 and 8
did not change. Both configurations returned the expected GET body, empty
HEAD body and missing-record 404 for each JSON family. Per cell, the fixture
made no upstream calls and HTTP mode made eight, including one upstream
503 per family that the app reported as 500.

These container-local samples do not establish host hierarchy admission,
full native parity, how many CPUs were busy, or scaling. Before timing,
qualify both JSON payloads for both sources at every tested width, and
run the host topology and companion-service checks. Keep the stock
deployment and its saved results separate.

## FastAPI worker topology is not yet comparable

The [documented Uvicorn worker command](https://fastapi.tiangolo.com/deployment/server-workers/)
does not keep the same topology from one to several workers. In the pinned
[Uvicorn 0.55.0 launcher](https://github.com/encode/uvicorn/blob/0.55.0/uvicorn/main.py),
one worker serves directly; more than one uses a supervisor. In the 2026-12-02
[local control for #1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445#issuecomment-7357715913),
the built FastAPI image ran `PROFILE=catalog-lean`, `CATALOG_SOURCE=fixture` and
`uvicorn app.main:app --host 0.0.0.0 --port 8080 --no-access-log --workers N` from
`/app`. With one vCPU pinned to CPU 0 and `N=1`, PID 1 served directly and had no
children. With two vCPUs pinned to CPUs 0-1 and `N=2`, PID 1 supervised two serving
processes and a resource tracker. This command does not use the image's default
`fastapi run` branch.

Keep this deployment out of a scaling series that requires a fixed topology;
this does not say FastAPI cannot scale. The ordinary launch and results are
unchanged. A different supported policy needs its own one-vCPU reference and
parity evidence.

Tracked by [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445).
