# Performance

[Back to the README](../README.md)

Speed at the user's end is Corten's first value, so every claim about it has a measured number.
This page gathers the comparisons, and
[the measurements behind the guides](#measurements-behind-the-guides); how each comparison's number
is taken is in the benchmark READMEs it links.

The [benchmark results](../bench/results/README.md) list published runs by workload, measured
commit and date, with host sizes and pass/fail coverage in each report. Compare adapters within
a run, not against the historical tables below.

## Reading the comparisons

No single table establishes overall framework speed. The historical marketplace measures a
richer application, with the work differences stated below. The separate catalog measures a
strings-only page and JSON. [Marketplace v2](../bench/marketplace/README.md) adds a separate
rich-page workload with request-time localization in all twenty adapters, a whole-page
conformance gate and a repeated-pass runner. The qualified production round r20 below starts
its own baseline; historical evidence remains under its original workload and commit. Old marketplace localization was non-equivalent:
Corten formatted values per request while some others used stored strings or non-localized formatting. Those
tables describe historical implementations, not valid general framework speed rankings.

For a lean server-rendered page, the [catalog-page group](../bench/catalog/README.md) includes
Proa. For typed record serialization, the [JSON API group](../bench/json-api/README.md)
includes ntex alongside axum/Maud. Neither addition changes a historical ranking. The
[optional transport comparison](../bench/json-api/README.md#optional-transport-comparison)
isolates gzip and connection reuse without adding cases to the default group.

| Question | Evidence to read |
|---|---|
| How fast does it feel? | Phone interactivity, navigation and form-update latency, transferred bytes |
| What does serving it cost? | CPU per request, CPU and loaded memory at the same fixed rate |
| How much can it handle? | Throughput with a stated latency/error limit and app/upstream headroom |
| What does development cost? | Clean and incremental build times, development rebuilds, CPU and peak memory |

Read throughput alongside CPU utilization and requests per CPU-second: similar req/s can hide
different costs, and an app whose CPU is not busy has not demonstrated its maximum capacity.
A saturated upstream can bound the whole application. Compare repeated passes on one host;
keep medians, ranges, failures and configuration differences visible. The catalog and marketplace reporters
flag these limits and label incomplete data rather than treating missing passes as zeros.

Packet counts move with latency as well as with work. Once replies wait longer than about
40 ms, Linux's shortest delayed-ACK wait, a connection leaves the mode in which a request's
acknowledgement rides on its reply, and each request then gets a pure ACK of its own (reasoned
from counters, not traced). On HttpArena's `async` load against `main` at `1609f40bcf`, with the
server on 4 CPUs, outgoing TCP segments per response were 2.1 at a mean latency of 13 to 17 ms,
2.3 at 37 ms and 3.3 at 90 ms (measured, 2026-12-18; the counts per load are recorded in
[design Choice 34](design.md#choice-listen-backlog), Revisited 2026-12-18). Read a rise in segments or kernel time
per response at those latencies with that in mind.

Features are a different question from speed. The [highlights](../README.md#highlights) link
to Corten's behavior and examples. A future comparison must distinguish built-in support,
support through a named library, and behavior not implemented or not evaluated in an example;
a benchmark omission is not evidence a framework lacks a feature. Do not combine these into
a single performance score.

## From one CPU to eight

What does a server gain from more CPUs? This compares Corten 0.7.1 with nine other servers on 1, 2,
4 and 8 CPUs of one host, over loopback, with 512 open connections that each send the next request
when the last is answered. The servers are the entries their projects or contributors keep in
[HttpArena](https://github.com/http-arena/HttpArena/tree/3ac680ccf916007f59b6ac64cdb870aef9d76641),
as they were at that commit. Corten's is its entry at 0.7.1 without the profile-guided build, served
both on the default runtime and with [`per_core()`](guide/app.md#one-event-loop-per-core); like the
published entry it sends no security headers.

Requests a second for a JSON answer of 8 KB, 50 records built and written for each request:

| Server | 1 CPU | 2 CPUs | 4 CPUs | 8 CPUs | 8 against 1 | p99 ms, 1 / 8 CPUs | CPU µs a request, 1 / 8 CPUs | Widest range |
|---|---|---|---|---|---|---|---|---|
| Corten, `per_core()` | 54,883 | 112,112 | 223,642 | 359,219 | 6.5 | 10.1 / 2.0 | 18.5 / 22.5 | 9% |
| Corten | 52,698 | 104,774 | 200,837 | 322,753 | 6.1 | 70.0 / 3.9 | 19.2 / 25.1 | 4% |
| Proa | 47,179 | 95,654 | 189,290 | 316,954 | 6.7 | 12.0 / 2.5 | 21.5 / 25.5 | 5% |
| ntex | 32,444 | 64,681 | 131,718 | 236,334 | 7.3 | 17.0 / 3.2 | 31.3 / 34.2 | 6% |
| Axum | 27,651 | 54,209 | 108,119 | 187,593 | 6.8 | 68.3 / 6.9 | 36.7 / 43.2 | 6% |
| ASP.NET Core \* | 12,551 | 27,179 | 53,938 | 101,403 | 8.1 | 68.6 / 8.9 | 81.0 / 76.6 | 7% |
| Express | 9,546 | 18,805 | 40,154 | 71,618 | 7.5 | 38.9 / 18.7 | 106.9 / 113.0 | 18% |
| Gin | 12,144 | 20,918 | 39,602 | 69,481 | 5.7 | 76.4 / 69.4 | 83.9 / 102.2 | 19% |
| Spring Boot \* | 3,463 | 9,176 | 38,632 | 64,726 | 18.7 | 1,607 / 22.3 | 384.7 / 134.3 | 7% |
| Drogon | 3,025 | 6,121 | 12,280 | 23,824 | 7.9 | 431 / 47.5 | 337.5 / 340.6 | 2% |
| FastAPI | 2,262 | 4,763 | 9,592 | 19,003 | 8.4 | 2,279 / 29.8 | 451.1 / 426.5 | 6% |

Requests a second for a two-byte answer, the sum of two query parameters:

| Server | 1 CPU | 2 CPUs | 4 CPUs | 8 CPUs | 8 against 1 | p99 ms, 1 / 8 CPUs | CPU µs a request, 1 / 8 CPUs | Widest range |
|---|---|---|---|---|---|---|---|---|
| ntex | 131,612 | 260,749 | 471,587 | 686,090 | 5.2 | 4.3 / 1.0 | 7.7 / 11.8 | 16% |
| Corten, `per_core()` | 100,825 | 209,340 | 399,902 | 616,530 | 6.1 | 5.7 / 1.2 | 10.0 / 13.1 | 6% |
| Proa | 95,206 | 204,224 | 391,518 | 606,735 | 6.4 | 6.0 / 1.2 | 10.6 / 13.3 | 11% |
| Corten | 90,896 | 177,854 | 317,783 | 557,935 | 6.1 | 70.1 / 2.1 | 11.1 / 14.5 | 18% |
| Drogon | 80,834 | 158,613 | 288,271 | 492,853 | 6.1 | 141 / 18.2 | 12.5 / 16.4 | 17% |
| Axum | 67,954 | 131,865 | 248,479 | 405,881 | 6.0 | 72.0 / 3.0 | 14.9 / 19.9 | 16% |
| ASP.NET Core \* | 43,885 | 88,853 | 179,590 | 331,116 | 7.5 | 18.4 / 3.0 | 23.1 / 23.9 | 7% |
| Gin | 37,159 | 62,774 | 136,291 | 239,288 | 6.4 | 24.3 / 13.5 | 27.3 / 30.0 | 23% |
| Express | 20,153 | 34,473 | 76,404 | 127,631 | 6.3 | 26.5 / 18.2 | 50.4 / 62.6 | 28% |
| Spring Boot \* | 5,819 | 18,281 | 77,805 | 113,000 | 19.4 | 3,073 / 9.4 | 206.7 / 60.4 | 7% |
| FastAPI | 6,977 | 15,013 | 31,672 | 60,683 | 8.7 | 89.1 / 9.7 | 145.9 / 133.5 | 16% |

1. On the JSON answer Corten with `per_core()` serves the most at every size. The default runtime
   comes next; on 8 CPUs its rounds and Proa's overlap. On the two-byte answer ntex serves the most
   at every size, 31% more than Corten with `per_core()` on 1 CPU and 11% more on 8.
2. From 1 to 8 CPUs Corten serves 6.1 to 6.5 times as much. Up to 4 CPUs it keeps pace with the
   CPUs with `per_core()` (4.1 and 4.0 times). The step from 4 to 8 costs every server CPU time: a JSON
   answer took Corten with `per_core()` 18.5 µs on 1 CPU, 18.1 on 4 and 22.5 on 8. From 4 to 8 that
   is 24% more; Proa, Axum and ntex took 19, 15 and 11% more, and Drogon and FastAPI, which answer
   the fewest, 3 and 1%. What it goes to was not looked into.
3. On one CPU the default runtime's p99 is 70 ms against 6 to 10 ms with `per_core()`, and Axum's,
   on the same kind of runtime, is alike. The guide says
   [what to do on one CPU](guide/app.md#one-event-loop-per-core).
4. Spring Boot failed 13 of its 5.3 million requests, all on the two-byte answer on 4 and 8 CPUs,
   where it used 6 of the 8. No other request failed.

Each number is the median of three rounds that took the servers and sizes in a different order,
after 4 to 10 seconds of warmup, over 8 seconds. The two marked \* compile while they run and were
still speeding up, so they were measured again with 20 to 60 seconds of warmup, in two rounds, and
the table has those. The widest range is the distance between a server's fastest and slowest round,
against the median, at the size where it was largest: differences smaller than that say nothing.

This is one host (a 48-CPU cloud VM, Xeon Platinum 8280, Linux 7.0), one connection count and two
answers with no database, upstream, TLS or compression. Loopback leaves out the network, and a
client that waits for each answer measures a server that is always busy, not a latency at the rate
an app sees. The entries differ in what they do beyond the answer. FastAPI's entry runs at least four
processes, so on 1 and 2 CPUs they share them. The client had 32 CPUs and used at most 10.2. The
[scripts, every round and the image ids](https://github.com/corten-run/corten/tree/evidence/cpu-scaling-1447/cpu-scaling-1447) are kept.

## Nightly scope

This section describes the historical nightly rounds. New runs use
[the native group launcher](../bench/REMOTE.md).

Starting at official r17, the [nightly procedure](../bench/marketplace/nightly.md) uses only
marketplace v2, not a duplicate catalog run. Later official rounds use fresh `rN` identifiers
with N >= 17; `wN` is for development. V2 has a new baseline: compare only compatible v2
rounds, never calculate an r16 or catalog c1 before/after delta.

The nightly suite measures CPU, memory, load and cold start. Three passes use
`--duration 15 --warmup 10 --rate 150` on a dedicated c-8 with app CPU 1, upstream CPUs 2-3
and load-generator CPUs 4-7. Pages are timed in `en-US`, `fr-FR` and `de-DE`; locale-neutral
JSON is timed once per source per pass, not repeated as a locale control. The pre-load gate
requires every adapter in the reserved [framework group](../bench/marketplace/nightly.md#framework-groups),
both sources and every conformance profile for each feature-qualified candidate. Popular and
performance-oriented shortlists share one deduplicated production run; native capability
probes exclude unsupported peers, with explicit reasons. Axum is not an automatic anchor.
Historical split rounds ran parts on multiple droplets started together. The
current launcher uses one host per group.
A group result does not rank unmeasured apps; only identical groups, admitted sets and
otherwise compatible configurations can be compared. The scoped production checklist's
ETag and downstream-readiness exceptions are disclosed in the group contract.

Report these as short-window medians and ranges, with errors, utilization and headroom limits;
they do not guarantee a finish by 7 am or establish small differences without repeatability.
These historical rounds do not establish whether each adapter, the JIT runtimes in particular,
had stopped changing by the end of the 10-second warmup, or whether any app's memory and tail
latency hold over longer runs. The convergence and soak passes that took screening readings
toward those questions have been retired. The four groups with timed load phases (Catalog,
Localized Marketplace, JSON API and Mixed Production) default to a 30-second warmup ([#1851 Load phases run 15 s after a 10 s warmup, and nothing shows the JIT
runtimes had reached steady state or that any app's memory holds over time](https://github.com/corten-run/corten/issues/1851));
that is a longer warmup, not evidence that any runtime has reached steady state.
Build times, instructions, bytes and interactive timing are not measured by this suite yet.
The older measurements below remain historical evidence for their own workloads, not v2
results. The nonlocalized [catalog](../bench/catalog/README.md) remains an optional, separate
diagnostic. Full-feature claims remain separate from measured speed.

## On the server

Historical round r20 is the **first validated v2 production baseline**, measured on 2026-11-12 (UTC)
at `43550265076e378d2159a9ebc254cf9412a2355a` on one dedicated c-8 (Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz).
It is a saved measurement of that commit, not today's code or a baseline for the newer
workload-group campaign. There is no speed delta from r16, catalog c1/c2 or another workload.

Group `production`, feature profile `marketplace-production/v1`, native
`PROFILE=matched`, connection cap 1000. Corten and ASP.NET Core qualified in both sources
and passed every browser/content gate. Next.js, FastAPI, Express, Topcoat, Leptos were
probed and excluded, not timed. The report preserves each missing requirement and lists all
omitted adapters, which were not tested. These are measured adapter configurations, not claims
about what their frameworks could implement. Conditional GET/ETag and downstream readiness
are disclosed exceptions; logging remains native, not normalized.

The saved runner interval was 73.34 minutes (2026-11-12T15:39:48.785Z to 2026-11-12T16:53:08.923Z);
it is not launch-to-deletion time or a cloud-cost measurement. The app had 1 core and
1 GiB, pinned to CPU 1; the single-process upstream had
2 cores and 512 MiB on CPUs 2-3; the generator used CPUs
4-7, leaving CPU 0 for the system. Pinning and quotas are saved in the summary.

All 2 admitted adapters completed 8 profiles and 3 passes each, with no request
failures, dropped iterations or app stops, including warmup. The qualification table below is
specific to the measured commit, not later adapter repairs. It does not certify the newer
group contracts or change their readiness. Corten's archived `0.1`/`axum` table label is stale
metadata, not measured implementation provenance. The saved build used `corten-run v0.2.0`,
with the hyper-backed Corten at the measured commit; raw labels and generated tables are
preserved unchanged.

No measured HTTP phase reached 80% upstream CPU; the highest phase average was 74.89% of one core. The single-process upstream still has a one-core ceiling despite its two-core quota.

The following tables and pass-specific warnings are generated by the read-only reporter from
[r20's saved summary](../bench/marketplace/results/r20/summary.json), with the
[original report](../bench/marketplace/results/r20/report.md) and
[archive checksum receipt](../bench/marketplace/results/r20/archive-sha256.txt).
Table order is the reserved candidate order, not a speed ranking. Every measured phase keeps
its throughput, latency, fixed-load CPU/memory, counted efficiency and pass ranges.

Commit: `43550265076e378d2159a9ebc254cf9412a2355a`. Schema: `marketplace-results/v5`. CPU: Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz (online CPUs 0-7).
Group: production. Measured adapters: corten, aspnet. Omitted adapters were not tested; this is not a ranking of the full inventory.
Omitted adapters: tanstack-start, sveltekit, react-router, django, rails, laravel, spring, phoenix, astro, nuxt, axum-maud, gin, drogon.
A new localized baseline, not a change from marketplace r16 or catalog c1.

Every number is the median [min-max] of three measured passes, not a confidence interval, except in a row marked stopped, which has fewer: of two passes each number is the lower of the two values in its column, of one pass that pass. Overlapping ranges do not establish a speed difference.
Pages cover all three locales; JSON is locale-neutral and timed once per source/pass. Every measured adapter passes both sources and twelve browser profiles before any load.
Fixed load asks for 150 requests/second. Closed-loop 64/256-user results are observed throughput and latency, not proven maximum capacity. Warmup 10s; each phase 15s; identity encoding.
CPU % is sampled app-container usage (100% = one core). CPU us/request and requests/CPU-second use counted whole-container cgroup CPU, not instructions or handler-only time. CPU % and steady memory average the central 15%-95% of samples; peak memory is the sampled maximum, not an unsampled high-water mark.
These load results do not measure browser interactivity, bytes, build cost or instructions.
A stage marked * is the app's measured outcome under this profile: some requests got an answer other than 200 or timed out (10 s), or the fixed rate could not be started. It is recorded, not retried, and the later phases still ran. Its req/s, latency percentiles and requests/CPU-second count every request sent, failed ones included.
A stage marked (stopped: n of 3 passes) is also the app's outcome: its container exited or was OOM-killed during a load phase (warmup included), and the line below the table says when. That profile's later phases and passes were not run, so the stage's numbers come from the n passes before the stop, or none. A 200 of the wrong content type, an app that stopped during its cold start or before a phase began, or an upstream error fails the run instead.

Feature contract: marketplace-production/v1. Popular and performance-oriented candidate cohorts are deduplicated; candidates are not a current speed ranking. ETag/conditional GET and downstream readiness are not required by this workload, and are not claimed equivalent. Logging remains native, not normalized.

### Feature Qualification

| Candidate | Result | Missing required work |
|---|---|---|
| corten | admitted | none |
| nextjs | excluded, not timed | fixture: pageHeaders; fixture: pageScripts; fixture: host; fixture: live; fixture: unfinishedHead; fixture: connectionCap; api: pageHeaders; api: pageScripts; api: host; api: live; api: deadline; api: unfinishedHead; api: connectionCap |
| aspnet | admitted | none |
| fastapi | excluded, not timed | fixture: bigHead; fixture: live; fixture: unfinishedHead; fixture: connectionCap; api: page500; api: json500; api: bigHead; api: live; api: unfinishedHead; api: connectionCap |
| express | excluded, not timed | fixture: json404; fixture: json405; fixture: host; fixture: live; api: json404; api: json405; api: json500; api: host; api: live |
| topcoat | excluded, not timed | fixture: pageScripts; fixture: json404; fixture: json405; fixture: host; fixture: bigHead; fixture: live; fixture: connectionCap; api: pageScripts; api: page500; api: json404; api: json405; api: json500; api: host; api: bigHead; api: live; api: connectionCap |
| leptos | excluded, not timed | fixture: crossSite; fixture: json404; fixture: json405; fixture: host; fixture: bigHead; fixture: live; fixture: unfinishedHead; fixture: connectionCap; api: crossSite; api: json404; api: json405; api: json500; api: host; api: bigHead; api: live; api: unfinishedHead; api: connectionCap |

Warning: Short 15s phase windows (10s warmup): variability and sampling limits matter; not comparable to manual 60s phases with 30s warmup.

Convergence evidence: none provided to this report (it was run without --convergence), which does not say whether a pass exists. This report does not establish whether this round's 10s timed warmup was sufficient; a convergence pass (steady.mjs) would add a screening reading of throughput, not that conclusion.

### en-US

#### Memory source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 182.00 [176.00-183.00] | 12.22 [11.82-13.41] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1004.00 [977.00-1020.00] | 293.51 [279.91-297.35] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [150.04-150.05] | 0.41 [0.30-0.42] | 0.52 [0.40-0.53] | 0.55 [0.45-0.57] | 3.38 [2.41-3.48] | 228.28 [165.36-234.59] | 11.39 [11.25-11.41] | 11.64 [11.60-11.65] | 4380.64 [4262.83-6047.27] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.04 [149.99-150.04] | 1.67 [1.44-1.98] | 2.81 [2.22-3.19] | 4.45 [3.57-4.53] | 29.81 [25.78-34.96] | 2016.14 [1728.19-2270.98] | 57.79 [57.56-58.42] | 58.81 [58.47-59.59] | 496.00 [440.34-578.64] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 20544.98 [19501.83-21843.88] | 2.20 [2.11-2.33] | 8.12 [7.36-8.34] | 13.93 [13.17-14.44] | 84.94 [84.75-86.55] | 41.58 [39.27-43.30] | 11.77 [11.66-11.77] | 12.16 [12.04-12.18] | 24049.29 [23096.93-25466.49] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1162.00 [1141.08-1198.85] | 56.49 [54.40-56.79] | 81.22 [78.33-85.47] | 108.03 [97.29-116.73] | 100.21 [100.08-100.24] | 859.11 [833.32-875.78] | 59.86 [59.77-59.98] | 61.08 [60.84-61.45] | 1164.00 [1141.84-1200.02] | 0.00 [0.00-0.00] |

Warning: corten fixture-en-US-page sat64 pass 1: app CPU 84.9%; saturation not demonstrated.

Warning: corten fixture-en-US-page sat64 pass 2: app CPU 84.7%; saturation not demonstrated.

Warning: corten fixture-en-US-page sat64 pass 3: app CPU 86.5%; saturation not demonstrated.

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 18327.11 [17688.88-18740.98] | 9.69 [7.67-9.92] | 28.46 [28.30-30.67] | 42.55 [41.05-43.19] | 88.26 [80.96-88.73] | 46.43 [43.92-49.38] | 13.98 [13.96-14.44] | 14.70 [14.60-15.22] | 21537.62 [20251.52-22770.60] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1695.97 [1686.24-1735.46] | 144.92 [144.19-145.12] | 239.97 [234.81-255.56] | 335.51 [324.88-340.95] | 100.02 [100.00-100.07] | 592.22 [575.65-595.78] | 69.89 [69.34-72.75] | 76.38 [76.24-77.96] | 1688.57 [1678.46-1737.16] | 0.00 [0.00-0.00] |

Warning: corten fixture-en-US-page sat256 pass 1: app CPU 81.0%; saturation not demonstrated.

Warning: corten fixture-en-US-page sat256 pass 2: app CPU 88.7%; saturation not demonstrated.

Warning: corten fixture-en-US-page sat256 pass 3: app CPU 88.3%; saturation not demonstrated.

#### HTTP source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 159.00 [158.00-161.00] | 15.63 [14.08-18.05] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 917.00 [913.00-945.00] | 354.24 [345.03-355.04] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [150.04-150.06] | 0.61 [0.59-0.62] | 0.78 [0.74-0.79] | 0.87 [0.82-0.87] | 4.67 [4.66-4.82] | 317.44 [315.24-327.05] | 7.80 [7.52-8.10] | 8.13 [7.67-8.25] | 3150.16 [3057.68-3172.15] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.04 [150.04-150.04] | 2.08 [2.03-2.09] | 3.85 [3.79-3.90] | 5.88 [5.78-5.96] | 34.77 [34.49-35.14] | 2334.02 [2284.01-2373.34] | 52.12 [51.46-53.85] | 53.42 [52.40-54.70] | 428.44 [421.35-437.83] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 6696.24 [6220.59-7233.94] | 9.42 [7.68-10.54] | 13.29 [13.21-13.72] | 15.40 [15.37-15.85] | 101.91 [101.78-102.21] | 149.18 [138.00-160.59] | 9.60 [8.75-9.67] | 10.57 [9.17-10.70] | 6703.50 [6227.00-7246.26] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 705.68 [700.38-714.74] | 87.90 [86.89-88.26] | 115.94 [115.48-124.14] | 155.52 [153.91-158.50] | 100.30 [100.25-100.31] | 1415.90 [1397.43-1426.43] | 61.34 [61.21-61.81] | 64.04 [63.89-64.13] | 706.26 [701.05-715.60] | 0.00 [0.00-0.00] |

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 6053.80 [6025.90-6194.09] | 39.86 [38.07-40.29] | 73.92 [72.88-77.49] | 95.04 [91.48-103.12] | 102.25 [102.06-102.37] | 164.82 [161.00-165.59] | 26.88 [25.49-27.22] | 27.68 [25.99-27.81] | 6067.33 [6038.84-6211.14] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 725.17 [718.75-789.07] | 337.30 [325.36-341.10] | 457.35 [438.56-474.16] | 550.48 [495.58-552.67] | 100.16 [100.04-100.18] | 1375.13 [1266.70-1390.28] | 77.87 [77.50-78.10] | 82.20 [81.63-83.38] | 727.20 [719.28-789.45] | 0.00 [0.00-0.00] |

### fr-FR

#### Memory source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 186.00 [174.00-190.00] | 12.02 [11.60-12.04] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 955.00 [937.00-962.00] | 268.78 [267.31-281.37] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [149.99-150.05] | 0.32 [0.29-0.32] | 0.42 [0.39-0.43] | 0.46 [0.44-0.49] | 2.61 [2.47-2.61] | 177.77 [169.18-178.21] | 11.30 [11.28-11.40] | 11.61 [11.59-11.62] | 5625.14 [5611.24-5910.88] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.03 [149.98-150.04] | 1.42 [1.36-1.51] | 2.41 [2.32-2.45] | 3.67 [3.63-3.71] | 26.07 [23.97-26.79] | 1740.66 [1656.08-1785.59] | 58.39 [57.18-58.48] | 59.46 [58.22-59.66] | 574.49 [560.04-603.84] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 21574.14 [21427.51-21699.30] | 2.13 [2.09-2.13] | 7.76 [7.64-7.86] | 14.00 [13.66-14.05] | 85.68 [84.38-86.13] | 39.41 [38.72-39.77] | 11.62 [11.58-11.80] | 12.11 [12.03-12.21] | 25375.34 [25143.48-25826.66] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1394.34 [1184.67-1409.83] | 43.83 [40.49-54.15] | 80.09 [69.79-80.67] | 101.83 [93.25-111.34] | 100.17 [100.16-100.22] | 720.39 [708.73-843.41] | 61.59 [59.00-62.04] | 65.26 [60.31-65.81] | 1388.13 [1185.66-1410.98] | 0.00 [0.00-0.00] |

Warning: corten fixture-fr-FR-page sat64 pass 1: app CPU 86.1%; saturation not demonstrated.

Warning: corten fixture-fr-FR-page sat64 pass 2: app CPU 85.7%; saturation not demonstrated.

Warning: corten fixture-fr-FR-page sat64 pass 3: app CPU 84.4%; saturation not demonstrated.

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 18678.02 [17981.71-20018.30] | 9.24 [7.89-11.24] | 29.15 [27.94-29.58] | 39.95 [39.55-41.49] | 89.95 [86.54-94.32] | 47.63 [43.14-51.25] | 14.13 [14.01-14.19] | 14.89 [14.81-15.16] | 20997.05 [19513.95-23177.79] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1965.97 [1806.52-2232.62] | 120.51 [107.04-128.66] | 212.12 [199.66-245.35] | 305.46 [289.32-312.61] | 100.10 [100.08-100.13] | 507.90 [446.50-552.22] | 74.40 [74.02-75.12] | 78.12 [77.06-78.93] | 1968.91 [1810.87-2239.62] | 0.00 [0.00-0.00] |

Warning: corten fixture-fr-FR-page sat256 pass 1: app CPU 94.3%; saturation not demonstrated.

Warning: corten fixture-fr-FR-page sat256 pass 2: app CPU 86.5%; saturation not demonstrated.

Warning: corten fixture-fr-FR-page sat256 pass 3: app CPU 90.0%; saturation not demonstrated.

#### HTTP source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 158.00 [156.00-166.00] | 17.56 [14.84-20.64] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 930.00 [923.00-931.00] | 352.25 [351.71-359.60] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [150.05-150.05] | 0.58 [0.58-0.58] | 0.73 [0.73-0.74] | 0.81 [0.80-0.85] | 4.47 [4.34-4.57] | 301.79 [298.97-312.15] | 7.75 [7.32-7.99] | 8.16 [7.53-8.36] | 3313.55 [3203.62-3344.79] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.03 [149.99-150.03] | 2.12 [2.03-2.76] | 3.87 [3.78-4.81] | 6.13 [5.81-7.08] | 34.11 [33.38-44.39] | 2308.15 [2269.93-2928.86] | 51.17 [50.14-51.73] | 52.54 [51.57-53.14] | 433.25 [341.43-440.54] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 7523.12 [6830.80-7734.14] | 7.81 [7.58-8.42] | 13.22 [12.48-13.29] | 15.43 [15.18-15.45] | 101.92 [101.73-101.99] | 132.82 [129.20-146.22] | 9.58 [8.73-10.08] | 10.59 [9.29-11.01] | 7528.73 [6838.83-7739.86] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 667.03 [633.82-688.51] | 91.01 [89.55-97.63] | 135.30 [125.36-149.90] | 156.26 [153.93-175.66] | 100.31 [100.25-100.31] | 1522.48 [1457.71-1576.64] | 59.74 [59.21-60.04] | 62.05 [62.04-63.97] | 656.82 [634.26-686.01] | 0.00 [0.00-0.00] |

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 6251.80 [6146.12-6360.60] | 38.70 [38.20-39.48] | 70.37 [69.26-75.36] | 87.56 [86.33-100.04] | 102.27 [102.17-102.36] | 159.57 [156.72-162.31] | 25.48 [25.47-28.58] | 26.06 [26.04-29.32] | 6266.87 [6161.20-6380.79] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 752.95 [683.60-883.89] | 337.79 [274.50-364.63] | 470.93 [384.56-491.83] | 525.49 [409.98-554.65] | 100.16 [100.09-100.22] | 1332.66 [1148.80-1463.59] | 79.24 [79.12-80.83] | 83.77 [81.88-86.30] | 750.38 [683.25-870.47] | 0.00 [0.00-0.00] |

### de-DE

#### Memory source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 183.00 [182.00-192.00] | 12.10 [11.53-14.62] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 980.00 [961.00-1020.00] | 284.72 [271.54-294.73] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [150.05-150.05] | 0.31 [0.30-0.37] | 0.40 [0.40-0.50] | 0.46 [0.45-0.55] | 2.55 [2.52-3.03] | 175.30 [175.16-201.45] | 11.27 [11.26-11.31] | 11.59 [11.55-11.61] | 5704.50 [4964.10-5709.01] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.04 [150.04-150.05] | 1.45 [1.44-1.74] | 2.18 [2.12-2.69] | 3.53 [3.43-3.86] | 26.02 [25.58-29.75] | 1709.51 [1696.21-2063.47] | 58.35 [57.74-58.53] | 59.20 [58.68-59.82] | 584.96 [484.62-589.55] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 20950.93 [19790.66-21588.27] | 2.21 [2.15-2.45] | 7.76 [7.50-7.81] | 13.48 [13.34-13.89] | 87.10 [86.64-88.40] | 41.03 [39.95-44.08] | 11.69 [11.63-11.70] | 12.05 [11.96-12.20] | 24372.74 [22687.43-25034.06] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1222.76 [1133.35-1352.82] | 54.24 [43.76-58.78] | 77.62 [71.62-82.83] | 108.24 [99.19-111.63] | 100.21 [100.14-100.24] | 822.15 [743.36-886.98] | 59.90 [58.90-60.96] | 60.88 [60.46-64.89] | 1216.33 [1127.43-1345.24] | 0.00 [0.00-0.00] |

Warning: corten fixture-de-DE-page sat64 pass 1: app CPU 86.6%; saturation not demonstrated.

Warning: corten fixture-de-DE-page sat64 pass 2: app CPU 88.4%; saturation not demonstrated.

Warning: corten fixture-de-DE-page sat64 pass 3: app CPU 87.1%; saturation not demonstrated.

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 18963.24 [16029.96-19093.67] | 9.30 [8.80-13.82] | 28.12 [27.27-31.49] | 41.27 [40.32-42.61] | 89.62 [86.73-95.06] | 46.33 [44.86-58.61] | 14.24 [14.11-14.24] | 15.02 [14.93-15.03] | 21584.83 [17062.17-22292.20] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1825.80 [1797.82-2027.30] | 129.67 [114.20-135.86] | 231.82 [225.27-242.89] | 314.01 [264.82-314.07] | 100.11 [100.08-100.15] | 547.15 [491.79-555.22] | 73.33 [72.10-76.29] | 77.37 [76.52-78.56] | 1827.65 [1801.08-2033.40] | 0.00 [0.00-0.00] |

Warning: corten fixture-de-DE-page sat256 pass 1: app CPU 89.6%; saturation not demonstrated.

Warning: corten fixture-de-DE-page sat256 pass 3: app CPU 86.7%; saturation not demonstrated.

#### HTTP source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 158.00 [156.00-166.00] | 17.30 [15.73-19.66] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 946.00 [935.00-1010.00] | 362.37 [358.27-378.88] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [149.98-150.05] | 0.58 [0.58-0.86] | 0.73 [0.72-1.04] | 0.81 [0.79-1.10] | 4.44 [4.38-6.49] | 304.61 [297.85-436.19] | 7.61 [7.58-7.86] | 8.05 [7.87-8.10] | 3282.86 [2292.56-3357.41] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.01 [149.99-150.03] | 2.14 [2.13-2.76] | 4.14 [4.07-4.79] | 6.79 [6.47-7.43] | 36.43 [36.35-44.84] | 2454.48 [2433.41-3087.98] | 51.75 [51.46-56.44] | 53.00 [52.61-58.34] | 407.42 [323.84-410.95] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 6888.38 [6844.66-7175.67] | 8.12 [7.80-8.47] | 13.30 [13.28-13.85] | 15.46 [15.21-16.53] | 101.95 [101.90-102.10] | 145.02 [139.30-145.88] | 8.89 [8.58-9.41] | 9.50 [9.26-10.22] | 6895.84 [6855.03-7178.91] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 694.48 [694.24-788.90] | 89.52 [75.27-90.23] | 120.07 [117.71-120.72] | 151.63 [146.19-156.72] | 100.28 [100.27-100.34] | 1438.86 [1281.30-1439.09] | 61.58 [60.86-62.82] | 63.71 [63.68-63.97] | 695.00 [694.88-780.45] | 0.00 [0.00-0.00] |

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 6104.89 [6062.51-6486.96] | 39.76 [37.02-40.22] | 71.34 [70.94-74.34] | 91.54 [89.27-94.37] | 102.06 [102.01-102.21] | 163.52 [153.83-164.64] | 29.95 [27.42-30.23] | 30.74 [28.18-31.04] | 6115.49 [6073.94-6500.67] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 753.78 [706.52-997.30] | 342.14 [237.16-349.37] | 458.25 [377.98-472.66] | 534.08 [412.28-587.27] | 100.21 [100.13-100.22] | 1324.72 [1016.41-1412.83] | 77.17 [74.29-86.54] | 81.61 [80.68-90.59] | 754.88 [707.80-983.85] | 0.00 [0.00-0.00] |

### Locale-neutral JSON

#### Memory source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 184.00 [177.00-192.00] | 12.37 [12.37-13.15] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 860.00 [808.00-869.00] | 142.45 [137.66-158.93] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 149.99 [149.99-150.05] | 0.27 [0.27-0.31] | 0.37 [0.36-0.44] | 0.42 [0.40-0.49] | 1.98 [1.89-2.28] | 136.06 [130.29-157.91] | 10.67 [10.63-10.69] | 10.94 [10.76-10.98] | 7349.91 [6332.80-7675.05] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.04 [149.99-150.05] | 0.64 [0.57-0.82] | 0.90 [0.75-1.05] | 2.62 [2.62-2.91] | 13.49 [12.28-17.58] | 880.07 [870.35-1108.15] | 49.56 [49.46-51.73] | 51.85 [50.93-53.28] | 1136.27 [902.41-1148.96] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 22218.09 [21286.85-23037.44] | 1.98 [1.84-2.05] | 7.76 [7.62-8.30] | 13.22 [12.91-14.38] | 66.26 [65.23-78.45] | 30.92 [28.56-35.06] | 10.85 [10.85-11.07] | 11.31 [11.30-11.63] | 32345.84 [28524.10-35017.67] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 12547.87 [12522.61-12703.27] | 4.10 [4.10-4.48] | 10.32 [9.97-10.75] | 15.50 [14.73-16.18] | 99.64 [99.38-99.82] | 78.79 [77.73-79.26] | 56.44 [55.31-60.20] | 57.57 [57.50-61.06] | 12692.59 [12616.69-12864.28] | 0.00 [0.00-0.00] |

Warning: corten fixture-neutral-json sat64 pass 1: app CPU 78.5%; saturation not demonstrated.

Warning: corten fixture-neutral-json sat64 pass 2: app CPU 65.2%; saturation not demonstrated.

Warning: corten fixture-neutral-json sat64 pass 3: app CPU 66.3%; saturation not demonstrated.

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 20952.81 [19994.23-21455.74] | 8.22 [7.83-8.26] | 26.03 [24.63-27.13] | 37.55 [37.22-40.49] | 77.39 [76.52-81.29] | 38.09 [36.01-38.76] | 13.15 [12.99-13.16] | 13.51 [13.51-13.79] | 26250.80 [25800.65-27769.96] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 13816.79 [13203.54-13942.92] | 16.78 [16.45-17.56] | 33.74 [33.05-35.07] | 46.68 [46.67-48.58] | 98.87 [98.68-98.98] | 71.19 [70.26-74.45] | 59.27 [58.64-62.44] | 59.74 [59.14-63.00] | 14045.97 [13431.64-14232.83] | 0.00 [0.00-0.00] |

Warning: corten fixture-neutral-json sat256 pass 1: app CPU 77.4%; saturation not demonstrated.

Warning: corten fixture-neutral-json sat256 pass 2: app CPU 76.5%; saturation not demonstrated.

Warning: corten fixture-neutral-json sat256 pass 3: app CPU 81.3%; saturation not demonstrated.

#### HTTP source

##### Cold start

Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.

| Framework | First 200 from container start ms | Successful request ms |
|---|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 163.00 [161.00-165.00] | 13.71 [13.58-14.02] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 792.00 [792.00-823.00] | 225.21 [215.36-225.79] |

##### Fixed 150 req/s

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 150.05 [149.99-150.05] | 0.60 [0.54-0.80] | 0.76 [0.69-0.96] | 0.82 [0.76-1.02] | 4.22 [3.83-5.54] | 286.50 [260.95-375.16] | 7.35 [6.56-7.36] | 7.64 [7.04-7.68] | 3490.44 [2665.51-3832.21] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 150.03 [150.02-150.04] | 1.27 [1.19-1.74] | 2.32 [1.97-2.68] | 5.15 [4.97-5.20] | 21.33 [21.28-27.21] | 1446.30 [1431.08-1788.05] | 44.22 [43.90-46.60] | 47.75 [46.80-50.09] | 691.42 [559.27-698.77] | 0.00 [0.00-0.00] |

##### 64-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 8465.41 [7546.34-8486.89] | 6.58 [6.42-7.97] | 11.43 [11.07-12.47] | 15.89 [15.10-17.11] | 101.46 [101.46-101.67] | 117.74 [117.42-131.97] | 9.44 [8.59-9.62] | 10.23 [9.08-10.42] | 8493.13 [7577.40-8516.78] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 1797.66 [1576.30-1892.03] | 34.35 [33.74-38.42] | 46.66 [46.54-59.79] | 59.99 [57.42-74.60] | 100.49 [100.40-100.51] | 568.40 [531.23-637.70] | 52.26 [51.92-54.51] | 56.89 [53.36-60.30] | 1759.31 [1568.13-1882.43] | 0.00 [0.00-0.00] |

##### 256-user closed loop

| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Corten 0.1 (Rust, axum, html! views) | 7265.19 [7216.04-7921.54] | 31.30 [25.03-31.45] | 65.19 [63.46-66.30] | 81.53 [80.79-83.99] | 102.03 [101.90-102.15] | 137.39 [125.97-138.29] | 27.00 [24.81-29.41] | 27.65 [25.30-29.86] | 7278.57 [7230.98-7938.59] | 0.00 [0.00-0.00] |
| ASP.NET Core 10 Razor Pages (C#, Kestrel, htmx) | 3743.84 [2953.02-4053.72] | 58.45 [56.99-82.00] | 119.72 [104.72-133.05] | 143.68 [121.86-157.89] | 100.60 [100.58-100.63] | 266.83 [250.24-338.08] | 65.01 [63.86-66.46] | 69.29 [66.23-71.05] | 3747.71 [2957.92-3996.24] | 0.00 [0.00-0.00] |

### Limits

single Node process, even with a two-CPU quota; high upstream CPU can limit API-mode throughput; closed-loop VUs alone do not prove app saturation
cgroup v2 usage_usec before/after docker start -a of k6; includes small Docker command/idle windows, not only HTTP handler CPU

## Historical measurements

Measured on one DigitalOcean c-8 droplet (Xeon Platinum 8168) on 2026-11-06 to 2026-11-07 (UTC), three load-test passes
(round r16, the tree at `eea6adb`). The
method, every table and the caveats are in [bench/fullstack](../bench/fullstack/README.md) and
[bench/browser](../bench/browser/README.md).

These are historical marketplace measurements with non-equivalent localization, including
localized prices in Corten's example. The separate [catalog benchmark](../bench/catalog/README.md) measures a strings-only
record-detail page in those eighteen frameworks and FastAPI and Express, with no locale formatting in any app.
It has a separate baseline; its throughput has not been measured yet.

### Historical server

Historical implementations of an item page (listings table, offers, a form that patches)
with unequal localization work, and the same item as JSON in
eighteen apps, each with its usual production settings on one CPU and 1 GiB. Requests a
second are at 64 users; "failed" means the app could not serve the fixed rate (or start) without
tuning. Corten's maintainers wrote every app; none has yet been reviewed in full by its
framework's maintainers, and [REVIEW.md](../bench/fullstack/REVIEW.md) asks them to.

| | Pages/s, no database | JSON/s, no database | Pages/s, item API | Process start to first page | Memory after first request |
|---|---|---|---|---|---|
| axum 0.8 + Maud 0.27 | 27,327 | 16,977 | 1,055 | 6.3 ms | 1.34 MiB |
| **Corten** | **20,705** | **26,385** | **3,669** | **8.6 ms** | **1.277 MiB** |
| Drogon 1.9 | 17,870 | 2,040 | 520 | 31 ms | 3.258 MiB |
| Topcoat 0.11 | 5,647 | 17,790 | 865 | 8.1 ms | 1.5 MiB |
| Gin 1.12 | 4,687 | 4,052 | 761 | 10 ms | 1.941 MiB |
| ASP.NET Core 10 | 4,115 | 12,440 | 1,292 | 724 ms | 30.67 MiB |
| Phoenix 1.8 | 1,478 | 2,150 | 399 | 1.3 s | 125.3 MiB |
| Leptos 0.8 | 1,356 | 15,854 | 747 | 8.0 ms | 1.488 MiB |
| Astro 7 | 1,202 | 1,879 | 461 | 319 ms | 36.5 MiB |
| Spring Boot 4.1 | 1,023 | 6,998 | 500 | 7.5 s | 140.8 MiB |
| SvelteKit 3 | 815 | 3,247 | 378 | 201 ms | 25.63 MiB |
| TanStack Start | 696 | 3,514 | 338 | 237 ms | 27.58 MiB |
| React Router 7 | 530 | 2,313 | 293 | 357 ms | 33.17 MiB |
| Rails 8.1 | 440 | 870 | 307 | 1.1 s | 63.83 MiB |
| Nuxt 4 | 325 | 7,274 | 217 | 348 ms | 36.49 MiB |
| Django 6.1 | 311 | 1,137 | 197 | 1.1 s | 65.66 MiB |
| Next.js 16 | failed (191) | 1,101 | failed (121) | 705 ms | 52.58 MiB |
| Laravel 13 | failed | failed | failed (110) | 863 ms | 96.2 MiB |

The load asks as `curl` does (`Accept-Encoding: identity`, no `If-None-Match`), so no app
compresses its page and Corten does not tag it (SvelteKit and Rails tag every page regardless).
A browser's request costs Corten more than the page. Measured in process on the item page,
hashing its `ETag` adds 27,700 user instructions to the 86,489 of the request the rounds send,
compressing it with zstd a further 230,000, and brotli 1, which a client without zstd was then
sent, about 690,000 in place of zstd's
([details](../bench/fullstack/README.md#what-a-browsers-request-costs-corten-callgrind-2026-11-06)).

With the item API every request fetches and parses about 55 KB of JSON, which bounds every app.
Corten's historical implementation reads only the fields the page uses from that response,
not a `serde_json::Value` ([details](../bench/fullstack/README.md#cortens-item-api-path)).
Its JSON route costs 69,631 user instructions a request against the page's 94,677.
Against r15 the in-memory page rose 37.1% and JSON 17.0%, while the other passing apps' medians
rose 7.0% and 8.6%. This is not an unchanged-app control: every page app's Show all
markup changed, and Corten now sends five offers initially instead of every offer in hidden
templates. It still formats prices per request where some others use stored strings or non-localized formatting. The
page improvement is therefore not a like-for-like rendering speedup. JavaScript got worse,
13,187 to 14,392 gzip bytes (+9.1%); no other Corten regression crosses the thresholds.
Requests a second compare only within a round, since droplets of one size differ; instruction
counts compare across rounds. Pushing live updates to 1,000 and 10,000 clients is
[Live Delivery](../bench/live/README.md)'s own measurement, with its latest table in
[its report](../bench/results/live-delivery/report.md).

### Historical CPU and memory per request

Serving more is half of it; the other half is what each request costs. From the same r16 passes,
items in memory: pages per CPU-second are requests a second at 64 users over the share of its
core each app used, CPU for 300 pages a second is the fixed-rate phase, and pages a second per MiB
divide the 64-user rate by the app's peak memory under that load.

| | Pages per CPU-second | CPU for 300 pages a second | Pages a second per MiB | Peak memory, 64 users |
|---|---|---|---|---|
| axum 0.8 + Maud 0.27 | 28,300 | 3.6% | 1,697 | 16.1 MiB |
| **Corten** | **21,195** | **4.2%** | **1,234** | **16.8 MiB** |
| Drogon 1.9 | 18,069 | 4.3% | 1,407 | 12.8 MiB |
| Topcoat 0.11 | 5,648 | 8.4% | 362 | 15.6 MiB |
| Gin 1.12 | 4,687 | 8.5% | 195 | 24.1 MiB |
| ASP.NET Core 10 | 4,118 | 25% | 47 | 88.3 MiB |
| Phoenix 1.8 | 1,482 | 36% | 5.1 | 285.1 MiB |
| Leptos 0.8 | 1,356 | 25% | 83 | 16.2 MiB |
| Astro 7 | 1,203 | 29% | 8.7 | 137.6 MiB |
| Spring Boot 4.1 | 1,023 | 51% | 2.9 | 360 MiB |
| SvelteKit 3 | 815 | 43% | 5.6 | 144.7 MiB |
| TanStack Start | 696 | 50% | 4.2 | 165.5 MiB |
| React Router 7 | 530 | 61% | 3.6 | 147.8 MiB |
| Rails 8.1 | 440 | 75% | 3.1 | 140.6 MiB |
| Nuxt 4 | 325 | 100%, 291/s served | 2.3 | 142.8 MiB |
| Django 6.1 | 311 | 93% | 0.9 | 346.1 MiB |
| Next.js 16 | failed (191) | failed (89%, 159/s served) | failed (0.9) | 222.6 MiB |
| Laravel 13 | failed | failed | failed | failed |

Corten renders a page from memory with 47 µs of CPU, against ASP.NET Core's 243 µs and Leptos's
737 µs; axum + Maud costs 35 µs and Drogon 55 µs. At 300 pages a second Corten uses
4.2% of its core and serves 1,234 pages a second per MiB. These rows use counted cgroup CPU;
the load sends uncompressed, untagged requests, not the costlier browser request described above.

## In the browser

Historical r16 (`eea6adb`), not v2: the same item page, loaded cold in Chromium 148 from another site, median of 10 loads each. The
phone is the Lighthouse profile: 4x CPU slowdown, 150 ms round trip, 1.6 Mbps down.
"Interactive" is when the page's own code says it is ready; client navigation is the home page to
the item page. Every app ran on one core with items from the item API.

| | Phone: interactive | Phone: largest paint | Phone: client navigation | Desktop: interactive | Desktop: client navigation | JS heap | JavaScript, gzip |
|---|---|---|---|---|---|---|---|
| ASP.NET Core 10 | 447 ms | 436 ms | 242 ms | 52 ms | 17 ms | 1.7 MB | 17.0 KB |
| Drogon 1.9 | 450 ms | 432 ms | 214 ms | 52 ms | 17 ms | 1.7 MB | 17.0 KB |
| Django 6.1 | 451 ms | 428 ms | 248 ms | 53 ms | 20 ms | 1.7 MB | 17.0 KB |
| Topcoat 0.11 | 455 ms | 436 ms | 218 ms | 59 ms | 15 ms | 1.9 MB | 15.0 KB |
| **Corten** | **468 ms** | **460 ms** | **199 ms** | **59 ms** | **13 ms** | **1.6 MB** | **14.1 KB** |
| Spring Boot 4.1 | 642 ms | 484 ms | 243 ms | 65 ms | 33 ms | 1.7 MB | 17.0 KB |
| axum 0.8 + Maud 0.27 | 643 ms | 484 ms | 240 ms | 55 ms | 15 ms | 1.7 MB | 17.0 KB |
| Gin 1.12 | 645 ms | 480 ms | 241 ms | 54 ms | 15 ms | 1.7 MB | 17.0 KB |
| Astro 7 | 683 ms | 524 ms | 228 ms | 65 ms | 16 ms | 1.6 MB | 9.2 KB |
| Laravel 13 | 884 ms | 448 ms | 213 ms | 76 ms | 24 ms | 2.2 MB | 84.3 KB |
| SvelteKit 3 | 887 ms | 484 ms | 294 ms | 126 ms | 33 ms | 2.4 MB | 37.4 KB |
| Phoenix 1.8 | 955 ms | 424 ms | 138 ms | 112 ms | 18 ms | 2.3 MB | 46.2 KB |
| React Router 7 | 1,106 ms | 472 ms | 300 ms | 175 ms | 42 ms | 2.8 MB | 99.2 KB |
| Rails 8.1 | 1,182 ms | 528 ms | 248 ms | 66 ms | 27 ms | 2.1 MB | 40.7 KB |
| Next.js 16 | 1,437 ms | 428 ms | 520 ms | 162 ms | 140 ms | 3.3 MB | 136.2 KB |
| Nuxt 4 | 1,563 ms | 548 ms | 265 ms | 111 ms | 21 ms | 2.9 MB | 72.9 KB |
| Leptos 0.8 | 1,926 ms | 448 ms | 246 ms | 113 ms | 24 ms | 1.9 MB | 7.0 KB + 305 KB WASM |
| TanStack Start | 2,401 ms | 516 ms | 341 ms | 141 ms | 27 ms | 3.1 MB | 110.7 KB |

On a phone, Corten is interactive in 468 ms and on desktop in 59 ms. Its item page loads 14.1 KB of JavaScript (gzip).

## Client-heavy screens

A table of rows a script changes, in Chromium 156 on Linux. Each framework's app is written the
way its keyed [js-framework-benchmark](https://github.com/krausest/js-framework-benchmark) entry
is, built for production, and checked after every operation, so an app that skips work fails
instead of looking fast. Times run from the click to the DOM being updated (the frames that lay
it out and paint it are in the results): the median of 15, the slower of two rounds, or the
range when they disagree. Takeover runs from the HTML being parsed to the app marking itself
ready, for 1,000 rows the server rendered, less any frame the browser paints in between (the
median of 30 loads that take turns between the apps); every framework kept the server's rows.
Plain JavaScript is the floor: hand-written DOM code. Measured in round browser-4 (2026-11-11, at
`3fb4b1ac`, on a DigitalOcean c-8 droplet with a Xeon Platinum 8358;
[how the round ran](../bench/browser/README.md#on-linux-against-the-most-used-frameworks-round-browser-4)).

| | **Corten (views)** | Solid 1.9 | Svelte 5 | Vue 3.5 | React 19 | Remix 3 | Plain JS (floor) |
|---|---|---|---|---|---|---|---|
| Take over 1,000 server-rendered rows | **10.2 ms** | 16.2 ms | 19.3 ms | 21.6 ms | 54.8 ms | 131 ms | 1.1 ms |
| First click on a taken-over row | **1.4 ms** | 1.0 ms | 2.4 ms | 2.2 ms | 4.4 ms | 11.7 ms | 0.3 ms |
| Change 1 row of 10,000 | **0.2 ms** | 0.2 ms | 1.0 ms | 2.4 ms | 8.4 ms | 77.8 ms | 0.2 ms |
| Change 100 rows of 10,000 | **0.5 ms** | 0.7 ms | 1.4 ms | 3.2 ms | 7.4 ms | 78.6 ms | 0.4 ms |
| Update every 10th of 1,000 | **0.6 ms** | 0.5 ms | 0.5 ms | 0.8 ms | 1.6 ms | 7.1 ms | 0.3 ms |
| Select a row | **0.2 ms** | 0.2 ms | 0.6 ms | 0.4 ms | 0.7 ms | 6.8 ms | 0.1 ms |
| Swap two rows | **0.3 ms** | 0.5 ms | 0.5 ms | 0.5 ms | 7.5 ms | 5.9 ms | 0.2 ms |
| Create 1,000 rows | **5.0 ms** | 4.4 ms | 5.8 ms | 8.3 ms | 10.5 ms | 11.6 ms | 3.8 ms |
| Create 10,000 rows | **48.4 ms** | 41.6 ms | 57.7 ms | 85.4 ms | 284 ms | 123 ms | 37.5 ms |
| Dashboard: 200 prices tick | **0.4 ms** | 0.7 ms | 0.8 ms | 1.0 ms | 0.6 ms | 12.6 ms | 0.3 ms |
| Memory per row | **101 B** | 928 B | 1,229 B | 1,876 B | 2,031 B | 2,413 B | 166 B |
| JavaScript, gzip | **17.9 KB** | 6.8 KB | 20.6 KB | 26.2 KB | 68.4 KB | 28.4 KB | 1.1 KB |

Corten's rows are server-rendered `#[component(view)]` components, so taking them over is reading
the page rather than rebuilding it, and a row costs 101 bytes of JavaScript memory against
928-2,413 for the frameworks, which keep each row's data and bookkeeping in JavaScript. Its
takeover is the fastest of the frameworks in this round, but that is one round of a number that
has moved between runs before: round browser-2 measured 29.5 ms for Corten, and three reruns of
that step on one CPU model gave 4.9, 20.7 and 6.3 ms
([browser benchmark](../bench/browser/README.md#on-linux-against-the-most-used-frameworks-round-browser-3)).
It is also slower than in round browser-3 (2026-10-23, at `77002fe`): 10.2 ms against 6.0 then,
while Solid, Svelte, Vue, React and plain JavaScript took over faster in this round than in that
one (Solid 16.2 ms against 19.6) and Remix slower. Two things moved for Corten that did not for
most apps. On about half of its loads (and React's) a long frame rendered between parsing and the
app being ready (the server's rows painted first, or the app's own frames), which takeover leaves out; the median of that rendering, 58 ms, falls
between the loads with the frame and those without and is not the frame's length, where
browser-3's median was none for every app. And while every app was ready sooner after navigation
began than in browser-3 (Corten 105.6 to 89.0 ms, Svelte 123.5 to 39.6, Vue 125.2 to 42.2, plain
JavaScript 98.4 to 21.0), Corten's rank changed: it was ready before every other framework then
and after Svelte and Vue now. The two rounds ran on different CPUs (a Xeon Platinum 8280 then),
different Chromium versions (148 then) and different Corten runtimes, and they do not show which
of those slowed Corten's takeover. An A/B on one Intel Core i9-10885H laptop with browser-4's
Chromium (156.0.8078.4), `bench/browser/ssr.mjs` taking turns between browser-4's commit and
`77002fe`, measured part of it: takeover 4.24 ms slower (standard deviation 1.03) over 8 pairs of 30
loads and 2.96 ms slower (0.62) over 4 more, Solid -0.19 and -0.20 ms, and the runtime's own
evaluation at load, from performance marks in copies of the page over the loads with no long
frame, 9.4 ms against 5.9 (+3.5 ms, no spread recorded), spent in four startup steps that did work
nothing used or did it the slow way. Browser-4's median load had a long frame, on which takeover
reads about 9 ms higher, so part of 6.0 to 10.2 ms is probably that.
[#1246 Runtime: cut startup work on a long page (#1222)](https://github.com/corten-run/corten/pull/1246) cut that evaluation: in another session on the same laptop and Chromium, against a base
(`8c2a1b71`) with browser-4's runtime, evaluation fell 4.14 ms (standard deviation 0.16; base 10.15
ms, 9.90 to 10.70, against 6.00, 5.90 to 6.40, medians of 6 runs of 30 loads each), and the
takeover of the loads with no long frame 3.91 ms (standard deviation 2.40) over 8 pairs of 30
loads, with Solid, the control, at -0.31 ms (standard deviation 0.85). The two sessions measured
the same runtime at 9.4 and 10.15 ms, so their differences compare (+3.5 ms, then -4.14), not
their levels. The 10.2 ms above is browser-4's; the next browser round measures takeover again
([#1222 Taking over 1,000 server-rendered rows rose from 6.0 to 10.2 ms in round browser-4 while Solid's, Svelte's, Vue's and React's fell](https://github.com/corten-run/corten/issues/1222)). Its
JavaScript is the runtime, views and the page's handlers, 17.9 KB gzip, more than Solid's 6.8 KB
and less than the other frameworks'. Creating thousands of rows in the browser is where it trails
Solid and plain JavaScript (48.4 ms against 41.6 and 37.5 ms for 10,000). What is left is mostly
the cost of keeping each row's key and refs in the page, which is what makes takeover and memory
small ([profile](../bench/browser/README.md#creating-many-rows)).

## Measurements behind the guides

The guides give the one figure a choice turns on. The readings behind those figures are here, as
they were taken, with the build and the conditions that were recorded. A reading is not taken again
when the code around it changes, so it says what a change did then, not what a request costs now.
Where a [design Choice](design.md#choices) rests on a reading, the Choice has it.

### Slow readers

How long `App::send_timeout` lets a slow reader go on depends on how it takes bytes from its socket
([the guide](guide/app.md)). Measured with 16 KiB buffers and a 2-second `send_timeout`, 5 tries
each: a tokio-rustls client taking 2 KiB every 125 ms was cut after 5 to 8.5 seconds, while the same
rate taken evenly from the socket was kept past 30 seconds over TLS and plain HTTP; a plain reader
taking 16 KiB once a second, and `curl --limit-rate 16K` over either, were cut. With the 60-second
default, a reader taking 2 KiB
every 4 seconds (512 bytes a second) evenly from its socket was kept past 300 seconds over plain
HTTP, and a tokio-rustls client at that rate, reading whole records, was cut after 123 (one try
each).

### Waiting connections

A connection that has waited for a request for 6 to 7 seconds after short requests frees its read
buffer and its buffer of answers ([the guide](guide/app.md#connection-budget)), and its next
request makes them again, three allocations and about 500 to 1,000 instructions more for that
request. The allocator's live bytes fall by about 3.6 KB for each such connection, and connections
that come later reuse that memory, but the server's resident memory did not fall in readings taken
10 and 25 seconds after the last answer; why is not established
([design Choice 78](design.md#choice-own-http1)).

### Memory after a flood of heads

In the earlier hyper measurement, 4,000 connections each holding a head just under 32 KiB took
card-market from 3.4 to 225 MiB (measured, about 57 KiB a connection), and it was still at
211 MiB after they closed. That is glibc's allocator (Debian's, the Dockerfile's base) keeping
memory the app freed, and each further flood grows what it keeps. Eight floods of 4,000 30 KiB
heads in a row (a separate run, at `e751d127`, `--cpus 1 --memory 1g`, one run per allocator,
`docker stats` on Docker Desktop) reached at least 448 MiB during the last (sampled during
the 12-second hold) and left 419 MiB 35 seconds after it. The same floods with jemalloc
preloaded reached 239 to 275 MiB during each but left 31 to 81 MiB after each, with no climb
from flood to flood, which is how it was told from a leak (no allocation count was taken);
mimalloc left 146 MiB. glibc's `MALLOC_MMAP_THRESHOLD_=16384`
left 167 MiB, still rising about 18 MiB a flood
([#852 Memory a flood of unfinished request heads takes is not given back when the connections close, and each flood grows it further (217 to 464 MiB over eight)](https://github.com/corten-run/corten/issues/852)).
The same floods driven by `bench/fullstack/flood-memory.mjs` (three runs each, the cgroup's
`memory.current` 35 seconds after the last flood) left 406 to 455 MiB on glibc's allocator, and its
tunables did not stop it: two arenas or one left 382 to 452 MiB, and a 16 KiB mmap threshold 177 to
184 MiB, still climbing 20 MiB a flood. jemalloc as it comes left 118 to 139 MiB, since it returns
memory only while the app allocates (more than the earlier run's 45 MiB 35 seconds after the last
flood, taken by `docker stats` on a build of `e751d127`, for a cause not found);
with its background thread
(`MALLOC_CONF=background_thread:true`) the same app idle went back to 7 to 11 MiB
([#1011 Design Choice 23's jemalloc default rests on one flood run each and CPU rounds on a shared desktop; brotli and glibc's own tunables were never measured](https://github.com/corten-run/corten/issues/1011)).
With the background thread, repeated hyper head floods reached 187 to 197 MiB for 4,000
connections, about 48 KiB each (sampled a second before each flood's hold ended). That
compares allocator behavior on the old path; it is not a sizing figure for Corten's own connection.
These floods did not measure the read and write buffers a WebSocket library keeps.

With the starter image's settings (jemalloc with that background thread and a 512 KiB thread cache,
[design Choice 23](design.md#choice-jemalloc-image)), on a quiet Linux host, the floods above left
9.3 to 10.3 MiB where glibc's allocator left 329 to 354 (card-market's image of `bcf4aa073`, three
runs each, as are the figures that follow). The cache holds what its threads used and an idle app
does not give it back: on eight CPUs card-market held 38 to 40 MiB at rest after brotli pages of 9.8
KB to 496 KB, and 40 to 54 after bursts of 2,000 slow readers of those pages uncompressed, where it
held 14 and 16 with a 64 KiB cache (and 34 to 35 and 399 to 426 on glibc's allocator). The 3 to 5
MiB a CPU the guide says to count is what the 512 KiB cache kept above the 64 KiB one after the
bursts: 24 to 39 MiB on the eight CPUs ([Choice 23](design.md#choice-jemalloc-image)). jemalloc's
own rule, up to 20 buffers of each size a thread, allows 57 MiB a thread at the most; no run here
came near that and none was built to reach it.

### Corten's own connection

Corten's connection gives the app at most two pieces of a body each time it runs, then lets other
connections run ([the guide](guide/app.md#cortens-own-connection)).
Under a flood of one-byte chunks, a new client then waited no longer than on hyper's connection
in v0.3.2 when measured, where without the bound it waited about twice as long.

The [request-cost kit](../bench/request-cost/README.md#the-cases) includes native cases to
help evaluate the connection. Its `post-own` row is a request with a body, and `get-handed-own`
the requests without one behind such a request, each read on Corten's connection. The
`unstaged-any-long-split-own` row counts a 4 KiB host name sent in four pieces;
`unstaged-any-long-own` sends the same request whole.

Behind an upload its handler gave up on, Corten can read and discard up to 24 KiB of additional
input to see the client's end. The test with a short head and a large body
sent at once reads 55,808 bytes in all; that total depends on what the preceding reads
brought in.

In the original socket comparison at `568aa8d1a` (release build, jemalloc, one connection),
the shortest request the kit sends went from 10,587 to 9,335 instructions, a staged API `GET`
from 18,354 to 17,096, and a 12 KB page from 33,220 to 32,186, each with three fewer allocations.
With browser headers, instructions were within a third of a percent either way; a request with
a body was still served by hyper in both modes. A head with a 4,096-byte `Host` cost 24,313
instructions against hyper's 22,503: Corten's first read is 2,560 bytes, so it needs a second
read. A waiting connection held 7,424 bytes against hyper's 8,471.

An early build that read bodies (`a5496b2f8`) counted 20,821 instructions and 17 allocations
for a two-byte `POST`, against hyper's 22,839 and 19. The same body sent as one chunk went from
26,427 to 22,973 instructions, and a body of 2,000 one-byte chunks from 5,361,141 to 2,897,164.
A waiting connection held 7,423 bytes against hyper's 8,471, after a request with a body as
well as one without. [Choice 78](design.md#choice-own-http1) gives the readings for the
default decision. The first placement runs predate the revised handoff and the reading of bodies
here. Later plans measured cycles for a small fixed-length body, a body in small chunks and
bodyless requests, and separately for the 16-answer flush limit. None measures latency.

Corten's own connection takes common browser header names by their bytes, without changing
which names it accepts or how an app reads them. In the historical comparison, both builds
used Corten's connection. [`bench/request-cost`](../bench/request-cost/README.md) measured
`dfc2ea497` against `a68bf1b5c`: `get-browser-own` went from 23,497 to 22,172 instructions per
request (5.64% fewer) and 16 to 13 allocations; the compressed `page-browser-own` went from
211,055 to 209,734 instructions (0.63% fewer) and 23 to 20 allocations. The former hyper serving
path did not use this code. The two earlier idle-memory misses stand as published in the
[archived header-name comparison](https://github.com/corten-run/corten/blob/58d5a53290183c0ae31d467e77f671fc899f8b36/docs/design.md#L14329-L14470);
the later allocator live-byte medians were unchanged.
The maintainer's ruling on 2026-11-29 decides the counted lane for the header-name change without
reclassifying either reading
([#2233 Take the header names a browser usually sends by their bytes on Corten's own HTTP/1.1 connection, the comment of 2026-11-29](https://github.com/corten-run/corten/pull/2233#issuecomment-7253336178)).

### A listening socket for each worker

On HttpArena's `limited-conn` load (4,096 clients, a new connection every ten requests, on a
64-CPU machine), sockets of their own served 5-9% more requests than one socket with 32
workers, at a shorter p99 latency (5.5-6.3 ms against 6.8-7.0), and three to five times as many
with 48 or 56, where workers on one socket spent 89-117 µs of CPU a request. Below 32 one socket
did better: with 8 or 16 workers, sockets of their own served 4-7% fewer requests. One socket's
lower p99 there at 4,096 connections left out the clients its full queue turned away, so it does
not count until it is measured again
([design Choice 79](design.md#choice-per-core)).

### The request path

The stages run in one future of Corten's own; axum's `from_fn`, which Corten used before, boxed the
rest of the stack again for every request (about 700 instructions). An app's own middleware that
only passes the request on costs about 230 instructions (its `async fn` moves the request into its
future).

Giving each request its connection's peer costs 44 instructions per request whether a handler
reads it or not (callgrind, release build, keep-alive requests to `serve_on` over TCP, the
difference between 1,200 and 200 requests over 1,000: 54,507 before, 54,551 after). It is not a
request extension: one more of those cost 497.

Measured with callgrind (instructions per request, release build, in-process `oneshot`; `bare
axum` is the same handler with no layers). "Three layers" and "one middleware" are one run each;
the last two columns are the median of 5 runs before and 4 after (range in parentheses), since
the same build moves by up to 2,000 instructions between runs:

| Request | Three layers | One middleware | Before caching | With caching | bare axum |
|---|---|---|---|---|---|
| small JSON handler under `App` (`Accept: application/json`) | 36,324 | 27,584 | 27,551 (27,381-28,007) | 28,255 (27,418-28,531) | 15,039 |
| the same handler under `.api("/api", ..)` | | 27,242 | 27,322 (27,136-27,371) | 27,578 (26,731-28,093) | |
| a small page, full document | 41,280 | 31,742 | 31,757 (31,728-31,814) | 30,912 (29,767-31,773) | |
| unknown URL, JSON 404 | 26,930 | 19,892 | 19,892 (19,876-19,943) | 20,218 (19,899-20,714) | |
| unknown URL, HTML 404 page | 37,130 | 29,325 | 29,325 (29,033-29,900) | 28,376 (27,182-29,333) | |

Caching added one header lookup and insert to every response (`Cache-Control`) and two to read
the request's credentials: a few hundred instructions on JSON. Pages got cheaper, because a
page no longer makes a nonce (16 random bytes, base64, and the CSP string around it). An answer
that brings no header but its `Content-Type` has since been given `Cache-Control` with its
scope's other lines in one pass, without the lookup (the last table of this section).

When the route's answer type, `Caller` and `Middleware` replaced the app's context and guards,
the same requests were measured before and after (callgrind, release build, in-process
`oneshot`, the difference between 1,200 and 200 requests over 1,000, median of three runs;
range in parentheses):

| Request | Before | After |
|---|---|---|
| a small page, full document, with a cookie | 24,021 (24,020-24,327) | 23,525 (23,514-23,555) |
| the same page without a cookie | 23,116 (23,075-23,116) | 22,614 (22,608-22,615) |
| JSON under `App::api` | 19,579 (19,579-19,758) | 19,307 (19,306-19,307) |
| unknown URL, HTML 404 page | 21,849 (21,832-21,987) | 21,125 (21,122-21,157) |
| a path that does not parse under `App::api` (JSON 400) | 27,657 (27,590-27,760) | 27,421 (27,322-27,857) |
| a handler that panics (error page) | 91,926 (91,891-92,015) | 87,631 (87,619-87,658) |
| a page whose handler reads who is asking (before: `App::context`) | 28,104 (27,938-28,237) | 26,315 (26,179-26,331) |
| a page that does not, on an app that can tell | 28,190 (27,843-28,312) | 23,538 (23,516-23,865) |
| a cross-site form post from a browser | 14,159 (14,159-14,165) | 21,339 (21,293-21,456) |

Two changes made with it account for most of the gain on every request: the security headers
reserve room only for what they add, so an error page's header map is no longer reallocated,
and the route is called without an `async` layer around it, which moved the request once more.
A lookup now runs only for a handler that takes a `Caller`. A cross-site post costs more
because a browser now gets the app's error page (`Failure::CrossSite`) instead of a bare 403.

When every route came to go through the same checks (`App::new` taking `Routes`, `Area::route`
and `Api::route` taking `Methods`), the same requests were measured again the same way:

| Request | Before | After |
|---|---|---|
| a small page, full document, with a cookie | 23,530 (23,454-23,882) | 22,954 (22,821-23,186) |
| the same page without a cookie | 22,738 (22,609-22,763) | 21,949 (21,946-21,995) |
| JSON under `App::api` | 19,306 (19,306-19,306) | 19,205 (19,202-19,205) |
| JSON from a routes module (`JsonResult`) | 20,027 (19,964-20,057) | 19,298 (19,287-19,350) |
| unknown URL, HTML 404 page | 21,099 (21,083-21,294) | 21,014 (21,000-21,016) |
| a path that does not parse under `App::api` (JSON 400) | 27,776 (27,742-27,784) | 28,268 (27,965-28,320) |
| a handler that panics (error page) | 87,566 (87,487-87,594) | 86,619 (86,615-86,753) |
| a page whose handler reads who is asking | 26,177 (26,163-26,200) | 26,288 (25,890-26,323) |
| a page that does not, on an app that can tell | 23,525 (23,466-23,885) | 22,902 (22,817-22,970) |
| a cross-site form post from a browser | 21,430 (21,313-21,450) | 20,883 (20,803-20,890) |

The checks happen when the app compiles, so nothing was added to the request path for them. The
JSON 400 costs about 500 more because the API's `get` is now Corten's (before, it was axum's),
which marks a JSON route's failed response with an extension, as a routes module's handler always
did, so the app answers it as JSON wherever the route is mounted. Profiled in an app with only
that route (26,781 before and 27,509 after, medians of three runs), almost all of the difference
is that insert: the extension map's allocation, growth and free, about 550 a request. Only a
failed response from a JSON route pays it. The other differences, a few hundred either way,
were not profiled; the cross-site post among them never reaches a route.

When Corten's own router on matchit replaced axum's `Router` and `MethodRouter`
([design Choice 25](design.md#choice-axum-router), step 2), the same kinds of request were
measured against axum's router (callgrind, release build, jemalloc, in-process `oneshot`, the
difference between 1,200 and 200 requests over 1,000, median of five runs; card-market over one
keep-alive connection, 1,300 less 300 requests, median of three):

| Request | axum's router | Corten's |
|---|---|---|
| card-market's item page | 82,792 (82,790-83,098) | 79,731 (79,618-79,752) |
| card-market's item JSON | 63,008 (62,662-63,203) | 59,754 (59,618-59,862) |
| JSON under `App::api` | 15,726 (15,725-15,726) | 13,112 |
| the same answer from a page route | 21,222 (21,215-21,229) | 18,277 |
| the same with one middleware that only passes it on | 21,466 (21,465-21,472) | 18,562 |
| unknown URL under `App::api` (JSON 404) | 14,094 (14,093-14,094) | 12,171 |
| unknown URL, HTML 404 page | 19,980 (19,979-19,980) | 18,091 |
| an `unstaged` route | 8,479 (8,478-8,479) | 6,932 |

In process the runs of Corten's router did not differ. On the API request most of the difference
is fewer copies of the request and fewer allocations (`memcpy`, `malloc` and `free`, about 1,100
fewer), and the rest is axum's route lookup by id and its futures around the stages. With glibc's
allocator every request in process costs 1,791 to 4,135 less. An unstaged route's checks have
since moved from its handler to the router, which runs them around it, costing 71 to 86 more
([below](#an-unstaged-route)).

A text or bytes answer (`String`, `&'static str`, `Bytes`, a `Media`, a static file) used to
make its header map with its `Content-Type`, with room for six headers, and the security headers
grew it on every request. It now starts with room for twelve, as JSON's map already did (a
page's starts with more): what the default policy leaves such an answer with, HSTS and a
compressed body included (a header beyond those grows the map once, as before). The answer's media
type is also read once where it was read twice. Counted with `crates/corten/tests/router_cost.rs`
(callgrind, release build, in-process `oneshot`, the difference between 1,200 and 200 requests over
1,000, the median of three runs each, which differed by at most 2; before at `9201e6dd0` with the
test as it is at the after commit, `89e1d0f16`):

| Request | Before, glibc | After, glibc | Before, jemalloc | After, jemalloc |
|---|---|---|---|---|
| text from a route with a parameter | 13,045 | 12,600 | 11,475 | 10,675 |
| text answering a `POST` | 13,734 | 13,122 | 11,851 | 11,057 |
| unknown URL, HTML 404 page | 17,687 | 17,680 | 15,328 | 15,321 |
| text from an [`unstaged`](guide/app.md#a-route-outside-the-stages) route (`ROUTER_TARGET=unstaged`) | 5,225 | 5,571 | 4,418 | 4,525 |

The last row was the cost: an unstaged text answer got the same room and held three headers
(its `Content-Type`, `nosniff` and `sandbox`), as an unstaged JSON answer already did, and the
larger block was one glibc's thread cache does not hold. Direct unstaged text and byte answers
now use a smaller header map when the request fit in the small map. If the request map needed
more room, the answer keeps the usual capacity for the connection to reuse. The headers sent
on the wire and the reservation for staged answers do not change.

The last stage used to give every answer each security header and its `Cache-Control` by a
lookup and an insert. Each scope (the app, an area, an API) now keeps the lines those give an
answer that brings none of them, made once when the router is built, and an answer with no header of
its own can be given them in one pass ([the guide](guide/app.md#the-request-path) says which).
The original one-pass change was counted with
`crates/corten/tests/router_cost.rs` the same way (the median of three runs each, which
differed by at most 9; before at `c9666dc96` with the test as it is at the after commit,
`fad2caf29`):

| Request | Before, glibc | After, glibc | Before, jemalloc | After, jemalloc |
|---|---|---|---|---|
| text from a route with a parameter | 12,207 | 11,716 | 10,694 | 10,244 |
| text from a route under an API (`ROUTER_TARGET=api`) | 9,518 | 9,155 | 8,207 | 7,895 |
| text answering a `POST` (`ROUTER_TARGET=write`) | 12,682 | 12,235 | 11,075 | 10,625 |
| unknown URL, HTML 404 page (`ROUTER_TARGET=missing`) | 17,078 | 17,105 | 15,322 | 15,343 |
| text from an [`unstaged`](guide/app.md#a-route-outside-the-stages) route (`ROUTER_TARGET=unstaged`) | 5,330 | 5,332 | 4,523 | 4,523 |

The 404 page is the cost: an answer that is not given its lines this way pays the test that
tells it apart, 21 to 27 instructions here. The first three rows are also what shows that the
pass is taken. What is sent is the same either way, so no test of answers fails when it is not:
a change to the last stage counts these rows again.

An answer given its scope's lines this way brought its `Content-Type` and a `Vary` at most, and
neither `Vary` nor any of the scope's lines is part of an `ETag` or leaves an answer without
one, so its
[`ETag`](guide/app.md#the-pages-the-app-keeps) is made without looking through its lines: the hash
takes its body and its type, as it did. Any other answer's lines are searched as before, and the tag
is the same bytes either way. Counted over a socket with
[`bench/request-cost`](../bench/request-cost/README.md) (instructions a request, the median
of three counts, `e87ad02da` before and `10bfc8a21` after):

| Request | Before | After |
|---|---|---|
| a short text from a page route, a browser's request headers (`text-browser`): tagged, lines given in one pass | 25,840 | 25,275 |
| the same without them (`text`): not tagged | 17,193 | 17,194 |
| a short text from a route under an API (`get`): not tagged | 18,352 | 18,353 |
| a 12 KB page compressed for a browser (`page-browser`): tagged, lines searched | 211,828 | 211,836 |

The cost is one or two instructions on an answer that is not tagged, for the last stage to carry
whether the pass was taken to where the tag is made, and eight on a tagged page.

### An unstaged route

What an [`unstaged`](guide/app.md#a-route-outside-the-stages) route saves, measured with callgrind
on a release build answering the same JSON in process (three runs each with jemalloc and glibc,
every run the same): 7,030 instructions a request unstaged (7,076 in an API's module) with jemalloc,
where a plain axum router takes 7,059 and a service of no framework that only answers the JSON
3,190, and 7,834 unstaged with glibc's allocator (7,882 in an API's module; axum: 8,073; no
framework: 3,568). Through the stages beside it the same answer takes 17,723 (18,985 with glibc).
What the route keeps (the host check, the headers the guide lists, the panic catch and an API's
JSON) the router runs around its handler in place of the stages, so its 404 and 405 meet it as its
handler's answer does; when that was measured it cost 71 instructions more than the same checks
written into the handler (86 in an API's module; 67 and 82 with glibc), and wall times did not tell
them apart. The host check, with what
carries it to the handler, adds 494 to what the route cost without it, about 400 of that the
check's read of `Host` and its match against the app's names. Refusing what HTTP does not allow
([Host names](guide/app.md#host-names)) added to a request whose first header line is not `Host`: 17
to 19 with `Host` second, and 49 to 54 with it last of a browser's eight lines, about where
Playwright's WebKit on Linux writes it (its Chromium and Firefox write it first, and so does
nginx as the deploy guide sets it up). A request with `Host` first is no longer searched for it
and costs 90 to 126 fewer than before in an app that names its hosts. An app that answers to any
host now reads `Host` too, every byte of it, to refuse one that is no host: 111 to 113 more with
it first, of which 34 to 36 find the line and the rest read `localhost:8080`, and 311 to 312 with
it last of eight
(counted over a socket at `5c7b006dc`, each build in turn, each figure the
difference of the two builds' medians of three runs, with main built a
second time counting within 2 of main but for one request, 6 away, so the 49 is not told from
55; [design Choice 28](design.md#choice-fixed-stages)). Since its name is read sixteen bytes at a
look, an unstaged request to it costs 84.5 more than before the refusals with `Host` first
(0.75%), 226.9 with it second and 285.6 with it last of eight, most of that for a later line the
two searches for it, and a `GET` through the stages 84.1 (0.51%) with it first and 283.4 with
it last of eight; an app that names its hosts pays 2 to 9 fewer than with the first reader
(`b52f57475` against `fca4ccd58` and main, measured the same way).
[`bench/request-cost`](../bench/request-cost/README.md) counted an earlier tree of the change,
`ea3983d0b` against `3d84f7de4`, as 17 to 28 fewer a request in an app that answers to any
host and 1 to 9 fewer in one that names its hosts; its hosted job's table counts the change's
last head against its merge base, with names of 6, 40 and 4,096 bytes as well, and a name under
`localhost` in one that names its hosts. Corten's own router
([design Choice 25](design.md#choice-axum-router), step 2) took 1,547 of these from an unstaged
request (1,476 since its checks moved to the router) and about 2,900 from one through the stages,
against axum's router in the same app.

### A routes module

A `#[corten::routes(api = ..)]` module adds the same routes a hand-written `Api::route` would.
Measured with callgrind (instructions per request, release build, in-process
`oneshot`, the difference between 1,200 and 200 requests over 1,000, median of three runs;
range in parentheses), the item page's `/api/items/{id}` under an app with nothing else is
21,913 (21,816-22,228) added by hand and 21,836 (21,808-21,862) from its module.

### The error page

When the error page came to take extractors (callgrind, release build, in-process `oneshot`,
the difference between 1,200 and 200 requests over 1,000, three runs each, a minimal app with
the default error page):

| Request | Before | After |
|---|---|---|
| a small page, full document | 21,100 (20,836-21,155) | 21,201 (21,150-21,203) |
| the same page with a cookie | 21,639 (21,601-21,654) | 22,030 (21,713-22,087) |
| a page whose handler reads who is asking | 24,969 (24,955-24,992) | 25,369 (25,346-25,395) |
| unknown URL, HTML 404 page | 20,650 (20,650-20,716) | 26,122 (26,097-26,150) |

A page keeps the request's credentials for the error page (two header lookups and a reference
count each); a failure rebuilds the request for the error page's extractors and runs them.

An app with a layout read, or whose error page takes `ClientIp`, a `Caller` or an extractor of its
own, also keeps what tells the visitor's address, on every page request. Instructions a request, for a
two-byte answer through the default stages, in process, callgrind (1,200 requests less 200), Rust
1.101.0, `146becd995` before and `5c6b880e6b` after:

| The app's error page | Before | After |
|---|---|---|
| takes none of these | 10,245 | 10,291 |
| takes none of these, behind a listed proxy | 11,106 | 11,145 |
| takes `Option<ClientIp>` or an `Option<Caller<..>>` | 10,246 | 10,480 |
| the same, behind a listed proxy | 11,107 | 11,684 |
| takes `Option<ClientIp>`: a failed request | 20,381 | 21,115 |
| the same, behind a listed proxy | 21,420 | 23,167 |

The first two rows pay for a larger request future: 2,776 bytes, from 2,696, in a debug build.

### JSON held as bytes

A [`corten::json::Raw`](guide/app.md#json-only-routes) sent again is compressed once, at
brotli 9 and gzip 9, and later reads get those forms. Measured on a 79 KB document of two catalogue
items, in a Linux container on a desktop with other builds running (five runs, the coders
alternating within each; the median of the runs' medians, then the lowest and highest):
compressing it on every read takes 162 µs (116 to 197) with zstd 1 for 6,577 bytes, and 634 µs
(444 to 746) with brotli 1 for 7,284, where brotli 2 took 1,754 µs (1,516 to 2,153) for 6,939;
compressing it once at brotli 9 takes 17 ms (14 to 22), and each read then sends 5,655 bytes.
Counted by callgrind, a read is 0.73 million instructions with zstd 1 and 3.14 million with
brotli 1 (12.7 million at brotli 2), and the one compression 15.0 million.

### Reading a form

Measured in a release build (Docker on a Windows workstation, best of five runs): the item page's
two-field alert form reads in 673 ns with `corten::Form` and 871 ns with axum's `Form`, request
included. 200 ids read into a `Vec<String>` in 22.3 µs; one comma-joined field split in the handler
took 6.5 µs, most of the difference being 200 strings instead of one.
