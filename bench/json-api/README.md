# Native JSON API Group

This explicit, independent native runner implements the registry's `json-api` matrix:
Corten, ordinary ASP.NET, FastAPI, Express, Spring, axum/Maud, Drogon, Gin, ASP.NET AOT and ntex.
No app is filtered, substituted or borrowed from another framework. Both `catalog-v1`
(strings-only records) and `marketplace-v2` (rich machine-numeric records) are measured in
fixture and API modes. The four cases have `target: "json"` and `locale: null`.
The nine-app historical contract can still be read; strict qualification uses its
measured checkout, not the ten-app roster.

### Optional transport comparison

For a small **fixture-only diagnostic**, use the already-running native JSON app rather
than a new group. Publish its port 8080 only on loopback; pass the full container ID:

```sh
node bench/json-api/transport.mjs FULL_CONTAINER_ID marketplace-v2 "middleware and gzip level from the measured image, or unknown"
```

Three arms share the same three rotating records, four sequential HTTP/1.1 lanes and
150 scheduled requests/second by default. On a constrained generator, specify 10, 30 or 75
as the final argument for **every** adapter; never pool different rates. Compare persistent identity against persistent gzip to
isolate compression; compare persistent identity against identity with a clean close
every ten requests to isolate connection turnover. There is no fourth combined arm and
no duplicate identity run per question. The driver warms each arm, rotates order over
three passes, and reports each pass separately. Each received body is checked against
the fixture after decoding. No validators, proxy, upstream or output cache should be in
this experiment. Native source review is still required to rule out cached output.

Read wire **body** bytes (not headers), successful throughput, p99, failures, dropped
offers, observed connection counts and counted app CPU together. Wall latency stops at
body receipt, before client decoding; validation still costs generator CPU. CPU brackets
the pass using the container's cgroup v2 counter, including observer overhead. Compare
codec CPU only for matching verified settings; the recorded operator declaration is not proof. Record
the adapter, image, codec settings, host, CPU placement and resource budget when comparing
deployments. A server ignoring gzip is unsupported for that arm; reconnects in a persistent
arm or a generator that misses scheduled work invalidate the comparison. These short,
fixed-rate observations do not establish maximum capacity or an official group result.
The driver withholds ranges and paired deltas on missed offers, event-loop utilization
of 80% or more, or p99 start lag of half a lane interval or more, including warmup.
These checks can rule out a run; passing them does not prove the host was isolated.
The pinned ntex adapter compresses the freshly serialized response in-process:
`ntex 4.11.1`'s `src/http/encoding/encoder.rs` selects flate2's fast (level 1)
for gzip (zlib-rs backend). Corten's dynamic `Json` response also uses in-process
gzip level 1 (`crates/corten/src/compress.rs`), with flate2's default miniz_oxide
backend. These are matched wire codecs and levels, not identical encoders:
attribute a within-app delta to the deployment rather than ranking compressors.
A framework-default axum adapter without a compression layer is unsupported,
not a zero-cost compression result.
The existing identity-only group and native-source gates remain unchanged in purpose.

**Admission pilot, 2026-11-27.** The ntex 4.11.1 release adapter passed all four
functional cases (500 records each, including numeric marketplace records and the
upstream mutation/error checks). Source inspection confirmed fresh serde serialization
and per-request in-process gzip, not pre-encoded fixture bytes. Keep ntex as a JSON
peer, not an HTML or marketplace-page implementation.

On one shared host we also tried the marketplace fixture with Corten and axum from
`468264ace` and the new ntex adapter, each pinned to the same CPU with 1 GiB.
At 30 offers/s (four lanes, 240 measured requests per arm per pass), complete
persistent passes observed four sockets; complete turnover passes observed 24.
The default axum image answered gzip negotiation with identity. Each adapter
had at least one missing offer or inadequate generator headroom in an identity
or comparison pass, so **none produced a three-pass paired estimate**. The pilot
does not support ranking these apps by CPU or latency or quantifying the cost of
reconnecting.

**Paired follow-up, 2026-11-27.** The three release images from `a8ddd78d3`
ran sequentially with the marketplace fixture, the same one-CPU pin and 1 GiB.
Node 26.13.1 ran on two other logical CPUs in Linux (WSL2); the machine was
shared. At 30 offers/s axum completed its supported arms, but Corten and ntex
dropped eight and three identity offers respectively. At **10 offers/s**
(`f8709c010`), all supported arms passed all three rotated passes, with no
failures or drops in warmup or measurement. Each measured pass made 120 GETs:
four sockets with 30 requests each for persistent identity/gzip, versus twelve
with ten each for turnover. All opened sockets closed. The default axum gzip
arm returned correct identity bodies in all 360 measured responses; it is
unsupported, not zero-cost.

Medians [min, max] across those three 10/s passes. Body bytes are per successful
response, excluding headers; CPU is counted app microseconds per success.

| App | Arm | Body bytes | App CPU µs | p99 ms | Successful requests/s |
|---|---|---:|---:|---:|---:|
| Corten | Identity | 5,948 | 530 [446, 552] | 90.0 [22.7, 252.1] | 10.08 [10.07, 10.08] |
| Corten | Gzip | 1,361 | 512 [436, 528] | 139.6 [20.8, 298.4] | 10.07 [10.06, 10.08] |
| Corten | Reconnect | 5,948 | 483 [418, 646] | 25.0 [22.6, 28.8] | 10.08 [10.07, 10.08] |
| axum | Identity | 5,948 | 516 [446, 665] | 41.6 [25.4, 164.6] | 10.08 [10.04, 10.08] |
| axum | Reconnect | 5,948 | 576 [552, 691] | 55.3 [44.5, 66.8] | 10.08 [10.08, 10.08] |
| ntex | Identity | 5,948 | 827 [645, 1,021] | 23.4 [21.5, 44.9] | 10.08 [10.07, 10.08] |
| ntex | Gzip | 1,542 | 855 [692, 864] | 20.1 [17.9, 65.7] | 10.08 [10.05, 10.08] |
| ntex | Reconnect | 5,948 | 850 [800, 1,222] | 20.6 [19.0, 29.9] | 10.08 [10.08, 10.08] |

Gzip saved **77%** of Corten's body bytes and **74%** of ntex's, unchanged
across passes. Its within-pass app CPU differences were −18 [−116, +82] and
+37 [−329, +210] µs/success respectively. Reconnecting instead of keeping the
connection changed app CPU by −29 [−70, +116] for Corten, +105 [−89, +175]
for axum and +155 [−171, +395] for ntex. Those intervals span both directions.
This pilot shows bytes saved and the connections actually replaced; it does
not establish a CPU advantage, a saturation rate or a framework ranking.
The [per-pass summary](transport-pilot-2026-11-27.json) retains both rates,
image identities, failures, paired inputs and generator headroom.

```sh
node --test bench/json-api/*.test.mjs
node bench/json-api/run.mjs j1 --group json-api --build --check-only
node bench/json-api/run.mjs j2 --group json-api --build
# From a checkout of FULL_MEASURED_SHA; tool image references are checked against its pins:
node bench/json-api/report.mjs bench/json-api/results/j2/summary.json --require-complete --commit FULL_MEASURED_SHA
```

Generate the existing fixtures first with `node bench/catalog/fixtures.mjs` and
`node bench/marketplace/fixtures.mjs`. Node 24, Docker with cgroup v2, and the existing
production Dockerfiles are required for actual native execution. No cloud host, nightly
schedule, shared reservation or old runner is changed. Round names are `jN`; existing
result directories are never overwritten. There is no implicit group or `--apps` subset.
Ordinary ASP.NET and AOT always build/run independently. Corten uses its existing separate
catalog and marketplace native binaries, never substitutes one payload for the other.

## Functional Gate

`check.mjs` calls the shared `bench/workloads/json-check.mjs::checkJsonApp` with a required
observer. It retains actual application/control responses in `responses.jsonl`, including
failed probes, and binds a portable observation snapshot by SHA-256 to the case identity.
The report validates complete record sweeps, schemas, mutations, one read per request,
404/error responses and control resets from those raw observations. No page, form, browser
or visual check is required or launched. The shared checker's functional result always keeps
`nativeSerializationVerified: false` and `readyForLoad: false`.

For fixture cases the wrapper additionally resets the owned upstream before the shared gate
and captures its counters afterward. The complete sweep plus missing-record request must
produce zero upstream reads. These extra raw controls are replayed by the report; a functional
result copied from the shared checker without the zero-read observations cannot qualify.

Functional JSON equality and whitespace do not prove native serialization: a
passthrough implementation could pass the HTTP checker. This benchmark measures
observed behavior; it does not certify each adapter's implementation per commit.

Missing images, routes or functional checks keep the selected rows visible and
incomplete. All cases are attempted. **Timing starts only when the full 40-cell
functional matrix passes.** In particular an AOT failure cannot be hidden by an
ordinary ASP.NET result.

## Measurement And Evidence

Images use payload-specific `cb-json-api-<payload>-<app>` tags and immutable IDs, with exact
app/payload/commit/cleanliness/contract/profile labels. Untagged historical images are not
accepted as provenance. Timing requires a clean checkout; HEAD and cleanliness are captured
again after cleanup, and a change fails the result. Payload fixtures, raw checks,
cold results, k6 summaries, CPU counters and utilization samples have
hash-bound portable artifact references. No extra request-time serialization/output cache
is introduced by this runner.
Runtime inspection captures the actual native image, container identity, source/fixture
environment, empty default `PROFILE`, exact owned `API_BASE`, read-only fixture bind source,
network/name/owner and app CPU/memory limits. Expected runtime context comes from the recorded
absolute host checkout and unique run ID.
Functional snapshots also require the observed upstream receipt; cold/load snapshots require
the upstream and probe/load receipts. Those receipts bind actual Node/k6 images, distinct
containers, exact commands, mounts, CPU/memory budgets, and the load generator's target,
payload, duration, mode, rate and users. Every mount is retained and checked against the exact
allowed set; additional root/executable/source overlays or image volumes are not ignored.
Missing or contradictory observations fail closed.

Actual image inspections retain `Entrypoint` and `Cmd`, without image environment values.
Docker may omit either optional field; projections record that absence as explicit `null`. A missing `Config`, malformed command, or empty
effective executable still fails. Container observations normalize the same optional absence
only to `null`, never to a required nonempty command or entrypoint from the image or runner.
Every app receipt must use that image's unmodified default execution; upstream, probe and
load receipts must use their complete fixed native commands and inspected tool entrypoints.
All roles retain and replay the container's actual `Config.Entrypoint`, `Config.Cmd`, `Path`
and `Args`. A same-image replacement command or executable is invalid apparatus, not a
complete observed framework failure. Historical captures without these fields remain incomplete.
Timing execution metadata must match the observed immutable app and tool images.
No default command is invented by the runner.
Both tools are prepared before checks, including check-only and negative attempts. The
pinned k6 executable runs only its version command during preparation, never load before
the full functional/source gate. Missing tool provenance or execution observations block
preparation rather than leaving a mutable entrypoint expectation for timing.

Each pass starts a fresh native container and probes only `/api/catalog/record_1` or
`/api/marketplace/item_1`. Cold time is Docker-host container-start to the first complete
200, not process exec. Warmup defaults to 30 seconds, then 60-second fixed-rate (150/s),
64-user and 256-user phases. `--passes` is 1, 3 or 5; `--duration`, `--warmup`, `--rate`,
`--startup-timeout` are bounded and recorded. Requests use identity encoding and no validators.
The official timing command on this checkout passes `--pace-api-warmup`. It keeps
the 32 API warmup users but
sets a 214 ms minimum iteration duration, about 150 iterations/s after the initial
burst. The runner records and replays the setting against the inspected load container.
The count check uses the whole observed k6 interval; it cannot distinguish starts
before the actual stop from time spent draining, and does not validate a nominal rate.
Fixture warmup, all three measured phases and both upstream CPU checks are unchanged.
Standalone runs without the flag retain the unpaced warmup. Replay older official
groups at their measured checkout; a change to warmup does not establish steady state.
API load phases verify one upstream read per measured request. Fixture cold, warmup and load
phases require zero upstream read deltas; API cold reads must fit the successful probe's
attempt count. Both sources retain before/after counter observations, never a null placeholder.
The timing order is pass, explicit registry profile, then app. App order rotates by
`floor((pass - 1) * appCount / passes)`, the existing native marketplace convention; the
three-pass offsets for ten apps are 0, 3 and 6. Every pass covers all 40 cells.
The runner saves and consumes the exact effective schedule in `summary.timingPlan`; the
report rejects a missing or changed schedule. A saved plan alone is not execution evidence.

CPU quotas are app 1, load 4, upstream 2 cores; memory limits are app 1 GiB, load 2 GiB,
each upstream 512 MiB. `JSON_API_APP_CPUS`, `JSON_API_LOAD_CPUS`, `JSON_API_API_CPUS` optionally
pin disjoint CPU sets. Legacy tier/subset and catalog CPU selectors cannot change this group.
The CPU sidecar reads cgroup v2 counters. Docker stats provide app and upstream
CPU/memory samples. New load-generator samples read the live container's cgroup directly.
Each payload's upstream runs two fixed request workers and a coordinator in that
container ([below](#fixed-upstream-workers)); `json-api-producer/v3` and older evidence used
one Node process, whose CPU limit did not imply parallelism.
Low app utilization or a busy upstream can limit throughput, not establish app capacity.

#### Opt-in c-16 load placement

[#2057 JSON API r67 has insufficient apparatus headroom during fast adapters' warmups](https://github.com/corten-run/corten/issues/2057)
found k6 at its headroom bound during warmup on a `c-8`. `placement.mjs` defines an
opt-in layout, `JSON_API_LOAD_LAYOUT=json-c16-generator-v1`, for a 16-CPU host. It
requires exactly `JSON_API_APP_CPUS=1`, `JSON_API_API_CPUS=2-3` and
`JSON_API_LOAD_CPUS=4-15`, and the runner refuses it before creating a result folder
on a host with fewer than 16 logical CPUs. Only k6 changes: quota 12 on CPUs 4-15.
The app (quota 1 on CPU 1) and the upstream (quota 2 on CPUs 2-3) keep their pins and
quotas. The untimed cold probe stays on CPUs 4-7 at quota 4, and the CPU counter
reader runs at one CPU (`--cpus 1`) on the same CPUs 4-7. The load resource sampler
accounts for all twelve k6 CPUs.

The summary records the layout explicitly: `measurement.loadLayout` and
`measurement.generatorPlacement` (cold probe `{ quota: 4, cpuset: "4-7" }`, load
sampler `{ quota: 12, cpuset: "4-15" }`), beside the usual `measurement.cpus`. The
report accepts a quota-12 load only with that marker and both exact records, checks
the cold probe's participant receipts against the recorded 4-7 budget, and prints a
fixed line naming the layout. An unmarked summary is the default placement, replayed
exactly as before; neither field is ever written without the selector.

No headroom fence changes. The load bound remains below 80% of k6's quota per
allocated core, which is 320% on the default and 960% on c-16. The upstream keeps its
own bounds ([fixed upstream workers](#fixed-upstream-workers)). The layout changes
apparatus placement for future runs only. It does not by itself resolve the separate
upstream peak seen in the Corten API warmups, it is not a measured speedup, and
timings across placements are not comparable. See [the remote runner](../REMOTE.md) for remote execution.

#### Opt-in c-32 load placement

The preserved r93 c-16 fixture warmups for Corten and axum reached k6 CPU upper
bounds of 983.13% and 974.46%, respectively, against the 960% fence. The apps
counted 94% and 95% of their one-core budgets, with no failed HTTP requests in
those warmups. `JSON_API_LOAD_LAYOUT=json-c32-generator-v1` requires at least
32 available logical CPUs and the same app and upstream pins as c-16, with
`JSON_API_LOAD_CPUS=4-23` for k6 at quota 20. CPU 0 remains for host work and CPUs
24-31 are not assigned to benchmark containers. The cold probe and counter reader
stay on 4-7. The sampler accounts for all 20 load CPUs; the same 80%-per-core
fence now requires below 1600%. Upstream bounds, rates, warmups and scenarios are
unchanged. Replay requires the exact marker and its CPU and generator records.
This is apparatus calibration, not a qualified result or a speedup.
The layout is selected by the native runner, not by host size alone.

#### Fixed upstream workers

[#3253 JSON API cannot verify its HTTP-upstream timing because its single Node upstream saturates for Corten, axum + Maud and ntex](https://github.com/corten-run/corten/issues/3253)
found the one Node process per payload at its 80%-of-one-core bound in timed passes
for the fastest adapters. `json-api-producer/v4` runs each payload's upstream as
`node --max-old-space-size=64 /bench/json-api/upstream-workers.mjs PAYLOAD 2`: two
request workers and a coordinator, in the unchanged container (quota 2, 512 MiB,
CPUs 2-3 when pinned). On Linux the coordinator accepts each connection and hands it
to the workers in turn (Node cluster's round-robin); it serves no request. It is the
catalog's fixed worker pool (`bench/catalog/upstream-workers.mjs`) with the JSON
response observer added. There is no respawn: a lost worker stops the coordinator and
its container, which the participant lifetimes already refuse.

Each worker counts its own record reads and, through the preloaded observer, the record
responses it finished by status and those it aborted. Record reads never cross IPC.
A control GET freezes both workers, takes one snapshot from each, sums them and
releases queued requests. The body carries the sums and each worker's receipt
(epoch, status, configuration digest, reads, responses, and its process identity).
A control POST (reset, override or status) applies one new epoch to both workers and
resets both their read counters and their observers before either serves again.
The runner saves the receipts beside every read observation: the functional checks'
counter reads, the cold probe's and each timed phase's. Replay requires two workers
with distinct native process identities that report one boot and one cgroup view, one
epoch and status, and reads and finished responses exactly equal to the workers' sums.
Inside the container those identities are namespaced (`0::/`, small pids), so they do
not name the container; that binding is Docker's inspect of the upstream participant
and its unbroken lifetime, as for every participant. A functional check's counter reads
must come from the same processes at a new epoch after each control POST. The cold
probe and each timed phase must keep one set of processes and one epoch before, after
and once settled, the same through all of a run's phases. The one-read-per-request, completed-200 and
failed-request bounds from [#2412 JSON API r135 cannot pass its native audit for upstream retries and response completion](https://github.com/corten-run/corten/issues/2412)
apply to those sums unchanged. A second worker cannot hide a retry or an unfinished
response: each is counted by the worker that served it. The observer files a response
under the epoch current when its request arrives, while the read is counted when the
record is served; a request queued across a reset would put the two in different
epochs. That can only make reads and finished responses disagree, which refuses; the
runner resets only with the upstream idle.

For HTTP-upstream phases the runner also starts and ends each process's own CPU
sampling (POST `/__catalog/observe` or `/__marketplace/observe`), as the catalog does.
Each process reads its cumulative `process.cpuUsage()` every 500 ms; replay requires
samples bracketing the k6 container's lifetime, no gap over two seconds, and agreeing
monotonic and wall clocks. Headroom then has three parts, each strictly below its bound:

1. Every process's busiest sampled interval, the coordinator's included, below 80% of
   one core, the most its JavaScript thread can use. An idle sibling cannot excuse a
   busy worker.
2. The container's Docker stats peak (and any busy row delivered after k6 exits)
   below 160%, 80% of its two-core quota.
3. The container's cgroup-counted average over k6's measured duration below 160%.

The first bounds skew and single-thread saturation; the other two bound throttling by
the quota. A phase that misses any of them is incomplete
(`upstream-worker-lacks-observed-headroom`, `upstream-container-lacks-observed-headroom`
or `counted-upstream-container-lacks-observed-headroom`), and a warmup that misses one
fails as before. Fixture phases read no upstream and sample no process.

The upstream keeps its two-CPU quota in every layout, one CPU per worker. The runner
refuses a `JSON_API_API_CPUS` that names fewer CPUs than there are workers before it
creates a result folder, and replay refuses such evidence: two workers sharing one CPU
would each sit near half a core and the container near 100%, under every bound, while
that CPU saturated. Unpinned, the quota may use any of the host's CPUs. The app, load
and probe budgets and pins are unchanged, and c-16 has no other free CPU without
taking one from k6. [The measurement](#upstream-worker-headroom-measurement) gives the
margin two workers left for the fastest adapters.

The observation is begun with 20 s more than the phase's length (`phase.mjs`), and the
workers end it 25 s after that (`bench/catalog/upstream-workers.mjs`, at most 325 s), so a
load command stopped at its own 25 s timeout is stopped, and the observation ended,
while the shared upstream still runs. A length the workers could not finish is refused
with a 400 before any process takes it.

Older evidence keeps its rules. `json-api-producer/v3` and `v2` receipts replay with
the single-process command, the one-core bounds and the earlier bytes of the sources
this producer changed. A measured commit that contains `upstream-workers.mjs` requires
v4; its producer receipt adds the digests of that file and of the pool's servers, which
count, barrier and sample (`bench/catalog/upstream-workers.mjs`, `bench/catalog/upstream.mjs`
and `bench/marketplace/upstream.mjs`, named by repository path), and the recorded worker
apparatus.

#### Upstream worker headroom measurement

No full v4 round has run yet; the next nightly JSON API round is the first. These are
diagnostic runs of the HTTP-upstream cells for Corten, axum + Maud and ntex, on a
32-vCPU dedicated-CPU cloud host (one thread per core), with the c-32 layout and
`--pace-api-warmup`. The other apps and the fixture cells were not timed, so neither
run is a round or a baseline.

Three passes at `244ce28bf7`, measured: all twelve functional checks passed, all 18 cold
probes and all 72 timed phases rederived from their saved receipts, and every phase was
complete, with no failed or dropped requests and upstream reads equal to requests. Each
app counted 99.9% to 100% of its core in every saturated phase. Per cell, the highest
value over sat64 and sat256 in passes 1 / 2 / 3, and the range of the busier worker's
share of the reads in those phases:

| Cell | Busiest worker peak | Container peak | Container counted | Busier worker's share |
| --- | ---: | ---: | ---: | ---: |
| Corten catalog | 66.3 / 66.5 / 63.0% | 99.5 / 106.7 / 98.9% | 85.3 / 90.0 / 83.0% | 51-63% |
| Corten marketplace | 58.4 / 53.0 / 55.1% | 84.1 / 82.8 / 81.4% | 67.1 / 65.5 / 68.0% | 56-63% |
| axum + Maud catalog | 60.9 / 57.4 / 59.6% | 91.1 / 96.0 / 92.8% | 75.4 / 75.5 / 73.7% | 54-65% |
| axum + Maud marketplace | 37.7 / 39.1 / 41.5% | 58.6 / 59.1 / 55.4% | 46.4 / 47.2 / 47.2% | 56-68% |
| ntex catalog | 59.0 / 61.9 / 67.3% | 100.0 / 106.1 / 106.5% | 80.3 / 84.1 / 82.2% | 51-61% |
| ntex marketplace | 46.6 / 48.6 / 41.2% | 75.6 / 72.8 / 77.4% | 62.8 / 57.7 / 56.8% | 51-65% |

The bounds are 80% for each worker and 160% for the container. The coordinator peaked
at 3.9%. An earlier single pass at `d8cfb61e9a`, with the same worker pool, peaked
higher: 72.2% for Corten catalog's busier worker, with the container at 113.2%.

So the apps, not the upstream, bounded these passes, and the closest bound is each
worker's: the busiest worker of each pass peaked at 66.3%, 66.5% and 67.3%, at least
12.7 points of a core below it, and 7.8 points in the earlier pass. Corten's catalog
upstream counted up to 90.0% of one core in total, above the old single-process bound.
The margin is narrower than an even split would give, because Node's cluster hands out
connections, not requests, so the split follows how the apps spread their requests
over their pooled upstream connections. At 150 requests per
second one connection carried 99% to 100% of the reads; saturated, the busier worker
took up to 68%. A request-level balance would need a proxy in front of the workers or
forced connection turnover, and either changes what the upstream measures, so the
workers stay on connection round-robin and the per-worker bound is the guard: a run
that trips it reports the phase incomplete, never a saturated upstream as headroom.
A host with faster cores is expected to speed up the app and the upstream alike, so
the measured ratio, not the absolute rate, is the margin.

#### Load resource acquisition

[#2056 JSON API r67 rejects 91 timing attempts on late load-resource rows](https://github.com/corten-run/corten/issues/2056)
tracks why the JSON API runner now brackets load-generator samples. The producer is
`json-api-producer/v3`; older producer evidence keeps its original rules, and the
change does not reclassify saved r67 rows. Run on the Linux Docker host itself,
in the daemon's host PID/cgroup namespaces
with the full cgroup v2 mount. A Docker socket mounted into a build container does
not provide those namespaces. Live Docker inspection by exact container ID is the
PID authority; replay never opens a path from saved data. The read-only sampler
holds the process and cgroup directories open and compares device/inode, PID start
ticks, exact membership path, and populated status across each read. All samples
must belong to the same process and cgroup. This assumes a dedicated host without
privileged process migration or mount manipulation. It cannot see between-read state.

Host timestamps bracket all kernel reads, not stdout arrival. The wall-clock read
and immediately following monotonic reading keep their existing meaning. A preceding
monotonic read checks whether the pair was interrupted. If the bracket takes more
than 1 ms, the sampler tries again, at most three times in all. Even a pair too
wide to save must agree with later readings within their observed brackets and
the existing 2 ms clock tolerance. Failure to pair the clocks refuses the
acquisition; the elapsed agreement and saved replay checks are unchanged. The upper bound
includes the complete final millisecond and must fit in Docker's nanosecond
lifetime, with no grace. Slots start one second after the rounded-up Docker start
timestamp. Replay derives the schedule from the exact lifetime and requires a
complete acquisition for each full slot. A final partial slot can contribute a
sample only if the entire acquisition fits. A successful read that may have
started before exit but whose bracket crosses it can be omitted only after its
identity, clocks and CPU counter agree with the preceding read. A resource read
whose bracket starts at or after exit fails the phase, as does a process or
cgroup disappearance during the read, even in the last partial slot. Before
reading any counters, an absent PID directory or an opening process check that
finds the same process already exiting can end sampling. This requires an exact,
clean Docker exit for the same start, a matching final receipt, and no missing
full slot. No wall-clock inference excuses a failed counter read. The
attached client's exit stops new reads without waiting for its output pipes to
close. A late scheduler wake without a read is acceptable only if no full slot
is missing. The existing
five-second bound applies at both edges and across gaps. At least two observations are needed for a timed
phase to qualify; a very short diagnostic run may end too early to prove headroom.
CPU is the upper bound on percent of a core: the difference in cgroup
`usage_usec` divided by the shortest possible elapsed interval (times 100 after
unit conversion). The first observation anchors CPU without inventing a value
and still supplies memory. This is not Docker's host CPU-counter/online-CPU
calculation or rounded CLI output. Memory subtracts cgroup v2 `inactive_file`
from `memory.current` only when it is strictly smaller, matching Docker's cache
rule, but uses unrounded bytes and separate reads, not an atomic snapshot.
Memory must be positive and below budget. The CPU upper bound must stay strictly
below 80% of quota for load headroom. No missing read is skipped.

After approval for one disposable host probe, set `PROBE_IMAGE_ID` to a locally
present immutable Node image ID. This short synthetic process has no network and
does not run a benchmark. Create it without starting it. The probe checks its
identity and limits, starts it by ID and joins the same sampler the runner uses.
Then remove only that synthetic container.

```sh
docker_local() { docker --host unix:///var/run/docker.sock "$@"; }
id=$(docker_local create --pull=never --network none --cpus 1 --memory 128m \
  --restart=no --label corten.json.resource-probe=1 --entrypoint node "${PROBE_IMAGE_ID:?}" \
  -e 'const mem = Buffer.alloc(8 * 1024 * 1024, 1);
      const work = setInterval(() => {
        const until = performance.now() + 10;
        while (performance.now() < until) mem[0] ^= 1;
      }, 100);
      setTimeout(() => clearInterval(work), 9000);') &&
timeout --kill-after=2s 30s node bench/json-api/load-resource-probe.mjs "$id"
```

The probe replays the captured schedule after exit plus 120 ms. Success prints
the observed sample and interval counts, positive CPU and memory, and
`loadHasHeadroom: true`. Neither this synthetic probe nor fake tests establishes
headroom for k6 in an official run or qualifies historical results.
Hosted probe teardown retries an unavailable inspect of the same full container ID
within its cleanup budget. It searches by the unique attempt label only if create
returned no usable ID, and refuses removal on an ownership mismatch. If removal
times out, a successful exact-ID census can prove absence. If the container is
still listed, cleanup may retry once after rechecking ownership, only when the
earlier inspection left enough budget. If the ownership recheck is unavailable,
one final exact-ID census can confirm absence without sending another removal.
The job fails on unresolved removal.

Every load phase retains host start/end clocks and k6's measured `testRunDurationMs` via
[`handleSummary`](https://grafana.com/docs/k6/latest/results-output/end-of-test/custom-summary/).
The k6 duration must cover the configured interval without exceeding its existing 10-second
graceful stop; the host bracket must contain that duration with at most 10 seconds of control
overhead. Request count/rate must agree with that measured k6 clock. Historical v1 fixed
phases must complete exactly the configured `rate * duration` requests, with no failures
or dropped iterations, not merely report zero failures. V1 has no scheduling observations
that could certify an extra arrival, so its original exact-count rule is unchanged.
Counts below or above that offer fail, even if checks and upstream reads are rewritten
consistently. V2 uses its separate raw scheduling replay, described below, rather than
relaxing historical evidence. Every request still needs both passing named checks and,
in API mode, exactly one upstream read. Retained `iterations` must match the request count
and its rate (if supplied) must match the measured clock; retained dropped counters must be
zero, including their rate if supplied. These optional standard k6 counters are cross-checked
when present, not new mandatory evidence in `json-api-results/v1`. Historical v1 captures
without them retain the request/check/clock/source accounting checks; no independent started
iteration count is inferred from a metric that was not captured.
Docker stats timestamps mark when the runner received a row, so multiple rows can share a
timestamp. A batch, reordered rows or an interior gap does not fail a phase. Only usable rows
inside the window contribute to CPU and memory statistics; there must be a sample within five
seconds of each edge. Missing counters or participating runtime observations still make a run
incomplete.

`json-api-results/v1` and `json-api-group/v1` record the exact registry contract and full
matrix. The read-only report replays raw functional and runtime observations,
recomputes cold/phase metrics from raw artifacts, rejects duplicate/wrong identities and
passes, and rederives every saved fixed/sat64/sat256 aggregate including `passes` and `asked`.
Missing/corrupt/extra evidence cannot establish a complete baseline. Partial reports retain
all selected apps and explicitly label unverified partial numbers rather than zero-filling.
`--require-complete` fails incomplete reports. Check-only runs are not timed baselines.
For an aborted v2 run, use
`node bench/json-api/report.mjs path/to/summary.json --recheck-phases` to rederive each saved
phase and list missing phases without changing the archive. The diagnostic checks the measured
producer in local Git and the retained raw bytes. It sets aside only the retired Docker stats
order/gap refusal; request, upstream and headroom checks still apply. A passing warmup is not
a measured result or qualification.
Functional replay prepares expected record bytes once per case: an exact response match is
already the required JSON value; differing whitespace or key order still takes the full parsed
structural comparison. Every app's identity, status, content type, sweep and source controls
remain independently checked. This is report-side validation work, not application output caching.

An initial record-sweep violation may instead produce `functional.json.failure.json`.
Its `record-json-attempt/v1` observations bind the canonical fixture hash, ordered request
intents, response bytes and complete request boundaries. Saved replay derives the violation
from status/content type/JSON/value, never from the checker's assertion message. The runner
retains the actual normal child exit one and clock alongside raw responses and existing
image/source/CPU/upstream context. Missing responses, timeouts, control failures and errors
outside this bounded sweep remain incomplete attempts, not failed-target qualification.
For a current API sweep, before the checker resets the upstream, the runner takes
one more control reading. Its per-record starts must match the sweep counter, and
the response-finish observer must show one completed 200 for every start and no
aborts. A missing witness, non-200 answer, or unhealthy upstream setting leaves
the observed app responses on disk but cannot establish a target failure.
Every app's four cells are attempted even after a negative cell. Any such negative gates timing globally (`timingDisposition: "gated-functional"`),
with empty runs/aggregates and retained owned-container/network cleanup inventory.
`inspectJson` returns `attemptComplete`, per-app `outcomes` and `comparisonEligibleApps`
separately from `baseline`. A complete functional negative attempt has `baseline: false`, no eligible
comparisons and process exit one. Check-only runs remain functional evidence, not timed baselines.

This implementation has unit/fake-operation and HTTP test coverage, not a measured full-group
native baseline. It makes no independent-review, serialization-audit, deployment-parity,
build-cost, instruction-count or browser-experience claim. The catalog upstream's functional
gate cannot inject redirects; the marketplace gate does exercise refusal of redirects.

## Production V2

New `run.mjs` captures use `json-api-results/v2`. The reader explicitly dispatches
that schema; the standalone reader keeps historical v1 readable with its original
exact fixed-offer and zero-error checks. Current isolated campaigns require v2 evidence;
a self-declared v1 schema cannot bypass the producer-to-measured-commit join.
The current producer binds the load sampler and its replay source to the measured
commit. That commit cannot fall back to the legacy Docker-stats load policy.
For HTTP-upstream profiles, the current producer also sets the same two client
socket overrides already used by k6: `net.ipv4.ip_local_port_range=1024 65535`
and `net.ipv4.tcp_tw_reuse=1`. It sets them only in each app container's Docker
network namespace, for every adapter and payload, including functional and cold runs.
Fixture app containers get no overrides. Strict replay binds the
`appUpstreamSockets` policy to the measured runner and app contract digests.
The verifier requires the exact Docker-inspected sysctl map in the functional,
cold and timed app receipts. The predecessor can still replay without new
fields, but only on its exact runner and app contract pair. Older producers can
replay on their measured checkout. The host settings, request schedules and
HTTP client behavior do not change.

The range offers at most 64,512 candidate local ports for one local address and
upstream address/port, before reservations and other sockets. TIME_WAIT reuse is
conditional on Linux's safety checks. This adds room for successive connections;
it does not guarantee that the app cannot exhaust its ports.

The standalone `--require-complete` report and `inspectJson(summary, { load, commit })`
read the measured Git commit in the repository they run from; an unavailable commit
refuses strict reporting. Report-only inspection without a commit does not consult Git.
Isolated replay instead checks the producer against the campaign's bound source digests.
Thresholds, rates, VUs, durations, budgets and pass rotation are unchanged.
Each selected app still runs the same four profiles.

Production fixed phases use the instrumented fixed script below and retain **all**
original stock JSON stdout, not a selected-event replacement. Closed phases use
`timed-load.js`. The producer receipt binds the verifier-known load source hashes,
exact inspected native commands/environments, unchanged pinned tools and added generator
I/O. Every fixed stream has an independently replayed path/hash/length/event/point/metric/
timestamp receipt; summaries, custom clocks, starts/iterations/requests/classifications,
named checks, thresholds and actual normal exit 0/99 must agree. Stderr UTF-8 byte length
must equal the retained command count before log parsing. Raw fixed latency quantiles
are independently sorted/interpolated using pinned k6 TrendSink semantics.

Normal 99 with coherent classified timeout/429/5xx evidence is saved, not automatically
thrown away as a missing load phase. Later phases and matrix cells continue. Warmup
failure, abnormal/signal/expired/interrupted exits, I/O/output/marshal faults, bad parity,
source evidence, runtime or cleanup remain apparatus/incomplete failures, never app blame.
Every saved metric, aggregate and pass-cell projection is recomputed. Reports retain
failed and missing passes, response counts and min/median/max ranges. Each saved pass
replays on its own, so an invalid pass cannot hide later ones. Phases that independently
replay keep their request counts, including failures. When the report-wide checks pass,
a row with incomplete app attribution or a saved timing mismatch excludes only its app,
as does a supported timed target failure. The report names excluded apps and lists only
apps whose every row passed in `comparisonEligibleApps`, even if the attempt itself is
incomplete. Report-wide problems, including load-generator or upstream evidence,
configuration, provenance, execution continuity (including a missing window), cleanup
or suite outcome, still make the attempt incomplete and every app incomparable.
`--require-complete` still requires the whole group to be a baseline.
When the native load command itself faults (timeout, signal, I/O), the raw phase keeps
its first message line, at most 512 characters, before any capture check it provoked;
the phase stays an apparatus fault with null metrics.

App/upstream/load runtime budgets, executable/mount/ownership/identity and lifetimes are
captured before and after every phase. The upstream's cold identity and start lifetime
must continue through every phase and adjacent timing cell for the same payload. The load
container's nanosecond lifetime must contain the measured k6 duration and all fixed-stream
event timestamps. Docker stats use only rows inside that lifetime. The load generator must
stay below its memory budget, using cgroup-based observations in newer rounds. App and upstream
Docker stats report observed memory, not an extra memory-cap gate; Docker OOM failures still refuse.
Counted app CPU and, for API mode, upstream CPU stay mandatory. Observed generator peak CPU
must be below 80% of its configured quota.
Under `json-api-producer/v4` the upstream is two fixed workers: API attribution requires
every process's sampled peak below 80% of one core and the container's sampled peak and
counted average below 160% ([fixed upstream workers](#fixed-upstream-workers)). Older
evidence's upstream is **one Node process**, not a worker pool, and requires both its
sampled peak and counted average below 80% of one core. A busy upstream row received
while stopping the sampler can fail headroom without contributing to the reported statistics.
The standalone `headroom.mjs` reader shows that same bound while keeping its peak and
estimates based on samples inside the k6 lifetime.
These observations include
the instrumented load's added I/O; synthetic fixtures do not establish native headroom.
Counter windows conservatively include observation overhead; these limits do not prove
CPU saturation or a machine-admission/peak-memory guarantee.

Successful phases require zero upstream reads for fixtures or exactly one read per
API request. Failed API phases retain the same observed bounds
(`successful requests <= reads <= total requests`). These are aggregate counts,
not a proof of per-request retry behavior.

The Corten, axum + Maud and ntex native Catalog and Marketplace record routes send at most one direct HTTP/1.1 GET
and drive its connection in the request future. The existing ten-second deadline
covers connecting and reading. A 404 denotes a missing record only after its HTTP
body is complete; other unsuccessful statuses likewise consume and discard their
bodies. Only a completed HTTP exchange can return its connection to the source's idle pool
(up to 1,000 connections per source, checked for expiry after four seconds at checkout). A failed,
cancelled or timed-out exchange drops its socket without waiting for a background task.
A send that loses a race with a peer close is not retried. This does not prove the peer finished its own work. Page and
form reads keep their existing pooled clients. Gin still opens a fresh connection for each native
JSON read to avoid replay by its Go transport. Its HTTP-source cost therefore includes
connection setup that these Rust adapters now amortize; fixture-source measurements do not.
Remove this caveat once [#3140 Pool Gin's native JSON record client without replaying a fetch, as the other adapters now do](https://github.com/corten-run/corten/issues/3140) lands.

Express's native Catalog and Marketplace record routes discard an upstream 404's
body without buffering it. Only a complete response denotes a missing record;
an incomplete one fails as a source error without retrying.

ASP.NET and ASP.NET AOT's native JSON routes use HTTP/1.1 GETs with explicit empty
content, no Expect handshake and no redirect follow. This keeps connection pooling
but prevents the pinned .NET runtime's automatic replay when the upstream received
the GET and closed before sending response headers. The native controls count
received requests on both a redirect and such a disconnect. HTML routes and saved
results keep their original behavior and inputs.

FastAPI's Catalog and Marketplace record clients pin HTTP Core, retain HTTPX's
proxy selection and disable redirects. FastAPI checks that a refused connection
is attempted once, with or without a configured proxy. The FastAPI and Drogon
fault controls also check that the upstream observes one GET when it closes
before sending headers; a second attempt would get a response.
To check Drogon's exact transport behavior, run
`node bench/fullstack/apps/drogon/tests/json-http.mjs IMAGE` on the candidate
production build and check both API payloads. Catalog parity does not run
that control.

For v2 the runner preloads a JSON-only observer in the two upstream Node processes.
The original control body reports request starts and configured status. On the same
control GET the observer returns actual record responses finished by HTTP status, plus
aborted responses; control and health requests are not counted. A successful control
reset begins a new counter epoch. Before, after and settled phase observations must
show only completed 200s, one per cumulative read, with no abort or pending read.
Without a completed 200 for every API request, the failed load remains observed
but unattributed.
Server-side finish is not a claim that the client received every byte.

Read counters must join cold → warmup → all phases → teardown, across the actual ordered
matrix, and to a final upstream observation. Fresh app containers, unchanged participating
identities and no overlapping timing cells are replayed, not inferred from the saved plan.
Counter movement between phases/cases or during/after teardown invalidates the attempt.
Check-only preparation replays the actual functional attempts and cleanup and requires
empty runs, aggregates and projections with no observed phases. It does not assert that
a timing schedule executed or admit a baseline.
Client timeouts do not observe app-handler completion: their classification is retained,
but attribution remains incomplete, as do later phases with an unresolved server tail.
No quiet interval or favorable counter count is taken as a server-drain proof.
A structured k6 `Request Failed` warning counts against observed timeouts only when
its error is `request timeout` or Go's `Get "<HTTP(S) URL>": request timeout` form.
Neither form changes the status or threshold checks, and rejection messages omit the target.

Fixed nominal arrivals, all observed starts/offers and observed endpoint variation remain
separate. A late ordinary start is not rejected at zero nanoseconds or nominal-plus-N.
The conditional last-start count check is an evidence-consistency check, not a wall-to-
monotonic conversion or scheduler-stop proof. Fixed drops lack stock monotonic last-offer/
stop observations and remain incomplete/unattributed even with plausible load pressure.
Completion grace is never an offered-arrival budget. Neither the standalone prototype nor
the parent-operated tiny native capture alone enables production eligibility.

Capture hard-caps stdout at 512 MiB (fixed) / 2 MiB (closed), stderr at 4 MiB; any cap/write
fault invalidates the retained prefix. Summary/clock admission caps are 2 MiB each after
timing. At least 528 MiB free disk is checked before each phase; this is not a filesystem
reservation. Fixed replay uses 64 KiB chunks/lines, at most 2,000,000 events / 128 metrics,
and a growing typed latency vector capped at 16 MiB final size (under 32 MiB across growth
allocations). Original bytes are never decompressed: no gzip is accepted on this path.
At defaults, 120 fixed captures can retain at most **60 GiB of admitted raw streams**;
stderr/auxiliary/raw-JSON/stat/app logs are additional. This is an evidence cap, not an
estimate of native output or generator/internal-k6 memory. Actual native output, added
CPU, collector/disk behavior and headroom still need measurement with pinned k6 before
any execution/readiness claim. Disk exhaustion or incomplete samples cannot qualify.

## Standalone Experiment

`fixed-probe.mjs ABSOLUTE_PINNED_K6_BINARY NEW_OUTPUT_DIRECTORY` is an operator-run,
local-only stock-k6 clock experiment, **not** the production matrix runner. It verifies
the binary's 2.4.0 version, retains its executable/source hashes, and performs one ordinary
all-200 JSON fixed phase at 150/s for two seconds against an owned loopback fixture. The
fixture is not a native framework or source audit. Production defaults, matrix selection,
CPU allocations, thresholds, VUs and timeout/grace settings are unchanged. No binary is
downloaded and no Docker/cloud/provider is started by the prototype.

The instrumented script imports the original load options and request/check behavior.
It adds exhaustive wire-outcome/start counters, Gauge clock extrema and stock
`--out json=-` output. **This adds generator CPU, allocation, serialization and pipe/disk
I/O.** Its headroom has not been measured under pinned native k6. New Gauges retain only
extrema; they do not add a per-request Trend. Stock k6 still has its existing trends and
output buffers, whose peak memory cannot be established by synthetic Node fixtures.

`events.jsonl` retains the full, unfiltered original output bytes. `capture.json` binds
its SHA-256, byte/event/point/metric counts and exact first/last timestamps, plus normal
exit/host clocks and separate summary, custom-clock and stderr hashes/lengths. There is
no gzip/decompression path. Replay is `node bench/json-api/fixed-prototype.mjs verify
OUTPUT_DIRECTORY`. It streams at 64KiB, with a 64KiB line limit, 512MiB raw limit,
2,000,000 event limit and 128-metric limit. Oversize/partial/malformed output, missing
final newline, I/O errors, output/marshal/write log errors, abnormal exits and inconsistent
count/rate/check/iteration/drop/clock joins invalidate the observation. Limits are evidence
admission safeguards, not workload settings. Capture stops on stdout/stderr cap errors;
any retained prefix is explicitly incomplete, never accepted as the full stream.

The stdout writer cannot write beyond 512MiB; stderr cannot exceed 4MiB. Summary and
clock admission limits are 2MiB each, checked after timing, not hard filesystem quotas.
The collector reserves at least 528MiB free disk before launching. Exact native output
volume/peak heap/CPU at the production defaults is **not measured**; 9000 nominal arrivals
is not a physical scheduler maximum. The fixed caps bound admitted evidence independently
of that unknown cost. The parent-operated tiny probe must retain measured volume and
resource observations before any extrapolation or qualification.

Instance duration is wall-clock based and has a different origin from scenario progress.
Uncapped scenario progress brackets an origin interval; capped progress is not an exact
elapsed time. Conversion uses explicit outward nanosecond enclosures, retaining the
separate millisecond uncertainty of the scenario wall epoch. Built-in drop point times
remain wall observations, **not** a monotonic scheduler-stop proof. Completion grace never
becomes an offered-arrival budget. Nominal count, actual offers and last-start variation
are reported separately; no nominal-plus-one or zero-nanosecond endpoint gate is imposed
by this experiment. Ordinary endpoint variation is retained for native review, not labeled
an application failure. A conditional last-start count check is only a consistency check.

Every replay returns `json-api-fixed-prototype/v1`, `status: "unqualified"`,
`attemptComplete: false`, `targetOutcome: null`, `comparisonEligible: null` and
`scheduling.endpointEligible: null`. A coherent load exit99 preserves classified counts,
not app-failure attribution. The production v1 reader stays zero-error strict; this
prototype cannot opt into it or establish a baseline. Production v2 uses the separate
joins above. This experiment and its synthetic tests do not establish native headroom.

Replay requires the recorded executable's absolute path, SHA-256 and pinned version,
the exact experiment source inventory/hashes and argv matching its fixed configuration,
script and output paths. Source hashes are checked against the verifier's local source
tree by default; portable callers may explicitly supply an independently trusted source
manifest and executable digest to `verifyFixedPrototype`. No saved artifact chooses code
or causes the recorded executable to run. A self-recorded digest is not an independent
executable attestation. Every custom-clock counter count/rate must join the full raw stream,
and latency average must match its raw sum/point count, not just its extrema.

Replay results with the measured checkout so the verifier reads the original
load assets and upstream observer rather than a mutable local producer. Historical
v1 evidence stays on its original verifier.

The disjoint successor `timed-outcomes.mjs` derives complete or incomplete load observations
and projects all requested pass/phase cells with failure counts and ranges. Normal exit99
can retain a complete classified no-drop load observation; it does not itself attribute a
target failure. Fixed dropped work remains incomplete without an observed monotonic last
offer/stop; wall timestamps and completion grace do not fill that gap. Ordinary coherent
late starts are retained without a zero-nanosecond endpoint gate. The closed-only
`timed-load.js` retains success/timeout/429/5xx counters without changing imported load
options or thresholds. Production v2 wires these observations through the separate
runtime/resource/source/cleanup joins described above; this observation module alone
cannot grant app attribution or comparisons. Historical v1 gates remain strict.
