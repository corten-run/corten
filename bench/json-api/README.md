# Native JSON API Group

This explicit, independent native runner implements the registry's `json-api` matrix:
Corten, ordinary ASP.NET, FastAPI, Express, Spring, axum/Maud, Drogon, Gin, ASP.NET AOT and ntex.
No app is filtered, substituted or borrowed from another framework. Both `catalog-v1`
(strings-only records) and `marketplace-v2` (rich machine-numeric records) are measured in
fixture and API modes. The four cases have `target: "json"` and `locale: null`.

Use the [remote runner](../REMOTE.md) for measurements:

```sh
node bench/remote.mjs --group json-api
```

Publish with [`bench/results/publish.mjs`](../results/publish.mjs). To inspect a current
summary without running anything, use `node bench/json-api/report.mjs <summary.json>`.
Add `--require-complete` to require a full baseline. The runner checks raw observations
as it captures them. The report reads only the summary, not old Git trees or raw files.

## Functional Gate

`check.mjs` calls the shared `bench/workloads/json-check.mjs::checkJsonApp` with a required
observer. It retains actual application/control responses in `responses.jsonl`, including
failed probes. The runner checks complete sweeps, schemas, mutations, one read per request,
404/error responses and control resets from those raw observations. No page, form, browser
or visual check is required or launched. The shared checker's functional result always keeps
`nativeSerializationVerified: false` and `readyForLoad: false`.

For fixture cases the wrapper additionally resets the owned upstream before the shared gate
and captures its counters afterward. The complete sweep plus missing-record request must
produce zero upstream reads. These extra raw controls are checked at capture; a functional
result without the zero-read observations cannot qualify.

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
cold results, k6 summaries, CPU counters and utilization samples remain available for diagnosis.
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

Each pass starts a fresh native container and probes only `/api/catalog/record_1` or
`/api/marketplace/item_1`. Cold time is Docker-host container-start to the first complete
200, not process exec. Warmup defaults to 30 seconds, then 60-second fixed-rate (150/s),
64-user and 256-user phases. `--passes` is 1, 3 or 5; `--duration`, `--warmup`, `--rate`,
`--startup-timeout` are bounded and recorded. Requests use identity encoding and no validators.
The official timing command on this checkout passes `--pace-api-warmup`. It keeps
the 32 API warmup users but
sets a 214 ms minimum iteration duration, about 150 iterations/s after the initial
burst. The runner checks the setting against the inspected load container.
The count check uses the whole observed k6 interval; it cannot distinguish starts
before the actual stop from time spent draining, and does not validate a nominal rate.
Fixture warmup, all three measured phases and both upstream CPU checks are unchanged.
API load phases check upstream reads against successful and total requests. Fixture cold,
warmup and load phases require zero upstream reads; API cold reads must fit the successful probe's
attempt count. Both sources retain before/after counter observations, never a null placeholder.
The timing order is pass, explicit registry profile, then app. App order rotates by
`floor((pass - 1) * appCount / passes)`, the existing native marketplace convention; the
three-pass offsets for ten apps are 0, 3 and 6. Every pass covers all 40 cells.
The runner saves and consumes the exact effective schedule in `summary.timingPlan`; the
report rejects a missing or changed schedule. A saved plan alone is not execution evidence.

CPU quotas are app 1, load 4 before placement, upstream 2 cores; memory limits are app 1 GiB, load 2 GiB,
each upstream 512 MiB. `JSON_API_APP_CPUS`, `JSON_API_LOAD_CPUS`, `JSON_API_API_CPUS` optionally
pin disjoint CPU sets. Legacy tier/subset and catalog CPU selectors cannot change this group.
The CPU sidecar reads cgroup v2 counters. Docker stats provide app and upstream
CPU/memory samples. New load-generator samples read the live container's cgroup directly.
Each payload uses [Catalog's fixed pair of Node workers](../catalog/README.md#fixed-upstream-workers)
and coordinator inside that same upstream budget. No extra runner flag is needed.
Low app utilization or a busy upstream can limit throughput, not establish app capacity.

After functional qualification, immediately before the first API case of each
payload in pass 1, k6 reads that upstream directly for five seconds with 64 users.
The preceding fixture cases have finished and the API app has not started its
cold probe. This happens once per pair, not before each app or pass. Check-only
runs skip it. The two primes add ten seconds of untimed load plus container
overhead. The measured phases and the 80% per-worker limit do not change.

The low-rate warmup and fixed traffic can leave one worker with little work
before the first sustained load. Local V8 traces and an interleaved c-32
experiment suggest that compiling cold code contributed to the early CPU peak.
The January 2 nightly did not trace compilation. In the experiment, the first
burst exceeded 80% on ten of ten unprimed pairs and none of ten primed pairs.

`summary.untimedPriming` records the duration, users, k6 exit code and completed
reads per worker. A k6 threshold miss (exit 99) alone does not stop the run:
a client check can fail even when the upstream finished the response. Both
workers must serve reads, finish every read with 200 and return empty counters
in the next epoch on the same processes. A failed prime stops the matrix
before that API case.

#### Remote c-32 load placement

The preserved r93 c-16 fixture warmups for Corten and axum reached k6 CPU upper
bounds of 983.13% and 974.46%, respectively, against the 960% fence. The apps
counted 94% and 95% of their one-core budgets, with no failed HTTP requests in
those warmups. `JSON_API_LOAD_LAYOUT=json-c32-generator-v1` requires at least
32 available logical CPUs and the same app and upstream pins as c-16, with
`JSON_API_LOAD_CPUS=4-23` for k6 at quota 20. CPU 0 remains for host work and CPUs
24-31 are not assigned to benchmark containers. The cold probe and counter reader
stay on 4-7. The sampler accounts for all 20 load CPUs; the same 80%-per-core
fence now requires below 1600%. Upstream bounds, rates, warmups and scenarios are
unchanged. The report requires the exact marker and its CPU and generator records.

#### Load resource acquisition

The scheduled sampler requires the Linux Docker host's PID and cgroup namespaces
with the full cgroup v2 mount. A Docker socket mounted into a build container does
not provide those namespaces. Live Docker inspection by exact container ID is the
PID authority. The read-only sampler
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
acquisition. The upper bound
includes the complete final millisecond and must fit in Docker's nanosecond
lifetime, with no grace. Slots start one second after the rounded-up Docker start
timestamp. The runner derives the schedule from the exact lifetime and requires a
complete acquisition for each full slot. A final partial slot can contribute a
sample only if the entire acquisition fits. A successful read that may have
started before exit but whose bracket crosses it can be omitted only after its
identity, clocks and CPU counter agree with the preceding read. A completed read
whose bracket starts at or after exit fails the phase. A process gone before the
read, or the same process exiting before or during it, can end sampling; counters
from an unfinished read are discarded. This requires an exact, clean Docker exit
for the same start, a matching final receipt, and no missing full slot. A read
that fails while that process is alive fails the phase, and no wall-clock
inference excuses it. The attached client's exit stops new reads without waiting
for its output pipes to close. A late scheduler wake without a read is acceptable
only if no full slot is missing. The existing five-second bound applies at both
edges and across gaps. At least two observations are needed for a timed phase to
qualify; a very short diagnostic run may end too early to prove headroom.
CPU is the upper bound on percent of a core: the difference in cgroup
`usage_usec` divided by the shortest possible elapsed interval (times 100 after
unit conversion). The first observation anchors CPU without inventing a value
and still supplies memory. This is not Docker's host CPU-counter/online-CPU
calculation or rounded CLI output. Memory subtracts cgroup v2 `inactive_file`
from `memory.current` only when it is strictly smaller, matching Docker's cache
rule, but uses unrounded bytes and separate reads, not an atomic snapshot.
Memory must be positive and below budget. The CPU upper bound must stay strictly
below 80% of quota for load headroom. No missing read is skipped.

An initial record-sweep violation may instead produce `functional.json.failure.json`.
Its `record-json-attempt/v1` observations bind the canonical fixture hash, ordered request
intents, response bytes and complete request boundaries. The runner derives the violation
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
## Timed Outcomes

The summary uses `json-api-results/v2`. Its producer record describes the scheduled
load sampler and socket policy (`json-api-producer/v3`); it is not a summary version.
For HTTP-upstream profiles, the current producer also sets the same two client
socket overrides already used by k6: `net.ipv4.ip_local_port_range=1024 65535`
and `net.ipv4.tcp_tw_reuse=1`. It sets them only in each app container's Docker
network namespace, for every adapter and payload, including functional and cold runs.
Fixture app containers get no overrides. The runner checks the Docker-inspected sysctl
map in functional, cold and timed receipts.

The range offers at most 64,512 candidate local ports for one local address and
upstream address/port, before reservations and other sockets. TIME_WAIT reuse is
conditional on Linux's safety checks. This adds room for successive connections;
it does not guarantee that the app cannot exhaust its ports.

Fixed phases stream the full stock JSON output. Closed phases use `timed-load.js`.
The native command and inspected environment, starts, iterations, requests, checks,
error counts, thresholds and normal exit 0/99 must agree. The runner computes latency
quantiles from the complete fixed stream and checks stderr length before parsing.

Client timeouts, HTTP 429s and 5xx responses count as failed requests, not missing
measurements. A timed phase with those failures and a matching k6 exit 99 stays in
the comparison. The headline counts failures across all passes and loads (fixed,
64 and 256 users) beside the 64-user rate, which includes failed requests. The
Timed Outcomes table breaks them down by load and shows successful requests per
second. Later phases and cells continue. Warmup
failure, abnormal/signal/expired/interrupted exits, I/O/output/marshal faults, bad parity,
source evidence, runtime or cleanup remain apparatus/incomplete failures, never app blame.
The report derives pass counts, aggregates and ranges from the retained phase metrics.
When the report-wide checks pass, a saved timing mismatch excludes only its app.
`comparisonEligibleApps` lists apps with complete measurements, not just those
with zero failed requests. Report-wide problems, including load-generator or upstream evidence,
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
stay below its memory budget, using cgroup-based observations. App and upstream
Docker stats report observed memory, not an extra memory-cap gate; Docker OOM failures still refuse.
Counted app CPU and, for API mode, upstream CPU stay mandatory. Observed generator peak CPU
must be below 80% of its configured quota.
For API attribution, each worker and the coordinator must stay below 80% of one core,
both at the sampled peak and by counted CPU over k6's duration. The coordinator samples
its own process and each worker samples itself every 500 ms. The runner requires all three
identities across the load, with ticks 450 to 750 ms apart and continuous
process counters across phases and cases. To prove CPU progress, two readings
and the tick preceding them must fall inside the load lifetime. Very short runs
can lack that evidence. Capture allows 1,800 ms after k6 exits for two delayed
ticks and the recorder's short tail. The runner requires both ticks and at least 1,300 ms.
The final, possibly merged interval must start after load so it cannot hide a peak.
Whole-container sampled and counted CPU must also stay below 160% (80% of two cores). An idle worker
cannot offset a busy one. This per-process bound is what covers an uneven split: the coordinator
hands the workers whole connections in turn, not requests, so an app that reads mostly over a few of
its connections can still leave one worker with most or all reads. That worker then reaches its own bound first. A busy upstream row received
while stopping the sampler can fail headroom without contributing to the reported statistics.
The runner refuses, before it creates a result folder or container, a `JSON_API_API_CPUS`
naming fewer than two CPUs, or an unpinned host with fewer than two: two workers sharing
one CPU each stay near 50% of a core and would pass every upstream bound while saturated.
It also refuses a pin that names a CPU the host does not have.
A CPU observation still active 49 seconds after the requested load length makes the
workers throw, and the upstream container exits. The runner begins the observation just
before k6 and sends its end as soon as k6 settles, without waiting for the CPU counters or
samplers. That end comes after the begin request, k6's 25-second timeout, the runner's
stop grace, the delayed ticks and the end request (`upstream.test.mjs` checks the sum and
the order), so a k6 timeout fails only its own cell rather than the payload's shared upstream.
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
form reads keep their existing pooled clients. Gin also pools native JSON record
connections with a four-second idle limit at checkout and does not retry a lost GET.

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

The workers count record starts, finished responses by HTTP status and aborts locally.
Control and health requests are not counted. A control GET freezes both workers and
sums their per-record counters. A successful reset begins a new epoch on both.
The runner checks each worker as well as the sum, in phase, functional and cold observations.
Each functional control POST must move both workers exactly one epoch and answer empty,
with the status and configuration it posted; each counter read stays in that epoch, and
every worker finished each of its reads with the expected status and no abort. A failed
functional sweep is checked the same way for either source: an empty opening reset, then
its counter read on the same processes in the same epoch, and for an API sweep a closing
reset exactly one epoch later. During the matrix, only the untimed prime above
starts a new epoch between cases. The cold probe's reads must stay in one epoch at the default
configuration on the same processes as the previous case and the warmup, and each worker must
finish every read the probe started with a 200. A read still pending on a worker when the
probe starts, from an earlier phase in the same epoch, may finish with 200 or abort during
it; no other status may grow, and no worker may finish more reads than the probe started
plus those pending. Before, after and settled phase observations must
show only completed 200s, one per cumulative read, with no abort or pending read.
An app request can fail before it makes an upstream read.
Server-side finish is not a claim that the client received every byte.

Read counters must join cold → warmup → all phases → teardown, across the actual ordered
matrix, and to a final upstream observation. Fresh app containers, unchanged participating
identities and no overlapping timing cells are checked, not inferred from the saved plan.
Counter movement between phases/cases or during/after teardown invalidates the attempt.
A client timeout tells us the client stopped waiting, not when the handler stopped.
A structured k6 `Request Failed` warning counts against observed timeouts only when
its error is `request timeout` or Go's `Get "<HTTP(S) URL>": request timeout` form.
Neither form changes the status or threshold checks, and rejection messages omit the target.

Fixed nominal arrivals, all observed starts/offers and observed endpoint variation remain
separate. A late ordinary start is not rejected at zero nanoseconds or nominal-plus-N.
The conditional last-start count check is an evidence-consistency check, not a wall-to-
monotonic conversion or scheduler-stop proof. Fixed drops lack stock monotonic last-offer/
stop observations and remain incomplete/unattributed even with plausible load pressure.
Completion grace is never an offered-arrival budget.

Capture hard-caps stdout at 512 MiB (fixed) / 2 MiB (closed), stderr at 4 MiB; any cap/write
fault invalidates the retained prefix. Summary/clock admission caps are 2 MiB each after
timing. At least 528 MiB free disk is checked before each phase; this is not a filesystem
reservation. Fixed capture uses 64 KiB chunks/lines, at most 2,000,000 events / 128 metrics,
and a growing typed latency vector capped at 16 MiB final size (under 32 MiB across growth
allocations). Original bytes are never decompressed: no gzip is accepted on this path.
At defaults, 120 fixed captures can retain at most **60 GiB of admitted raw streams**;
stderr/auxiliary/raw-JSON/stat/app logs are additional. This is an evidence cap, not an
estimate of native output or generator memory. Disk exhaustion or incomplete samples
cannot qualify.
