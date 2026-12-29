# Fullstack apps and instruction counts

The [apps](apps/) are inputs to several workload groups, not a separate benchmark.
Run a group with `node bench/remote.mjs --group <name>` ([remote guide](../REMOTE.md)).
See [published results](../results/README.md) for the measured commits, workloads and outcomes.
[Reviewing an app](REVIEW.md) explains how to propose a correction.

## Running it

For regressions, use [Request Cost](../request-cost/README.md), the weekly and release
[placement trend](../placement/README.md), and the [paired catalog count](#the-catalog-count-and-its-aa).
The old Fullstack round, trend and developer-loop tools are retired. Group results do not
measure editor diagnostics, rebuilds or save-to-reload time.

## Instruction counts

The counter needs a dedicated Linux host with hardware counters, root, cgroup v2 and
`perf`. The fixture is not in Git. With the external item API on port 18400,
`node bench/fullstack/fixtures/fetch.mjs` writes `fixtures/items.json` for the counter.
Use the same fixture for both builds. Start a new prefix if the kit, host or fixture changes.

`count.mjs` uses `perf stat` to count the app container's user and
kernel instructions while 4 users make 5,000 requests (items in memory) after a 30 s warmup;
three repeats by default. User and kernel instructions come from two passes, each its own load of 5,000
requests: two independent loads drawn from the same request mix (`ssr-load.js` picks each
request's item at random), the kernel instructions' load later on the same app. The first
counts user instructions, user and kernel cycles and user L1i misses
(`cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u`, the set `bench/placement` counts),
the second `instructions:k` alone, since one `perf` session that counts `instructions:u` and
`instructions:k` together stops a Xeon Platinum 8358 guest as a whole, with `-C` or `-p`
([#2151 Two bench hosts on a Xeon Platinum 8358 stopped as a whole within 30 s of the lockup settings, software watchdog and Docker setup, and did not restart](https://github.com/corten-run/corten/issues/2151)).
Each count a request is over its own pass's requests, and the row records the second pass's
requests and failures as `kernelPass`; kernel instructions are not from the load the cycles
are. When user instructions are unusable in the first pass and its load had no failures,
it is repeated with `instructions:u` alone; the second pass is not repeated. A count is kept
only when each load's k6 summary gives its requests, failed requests and a status check a
request, both loads made 5,000 requests, the second had no failure, and the first no more
failed status checks than failed requests (its row records only the requests). A load that ran is
checked whole before anything else is read from it, so a first load short of
its requests is refused rather than repeated; the repeat is for counters, never for a load.
Each load is taken as counted whole on `perf`'s acknowledgments, not on a wait: `perf` starts with its events
disabled (`--delay=-1`), the load starts only once `perf` has acknowledged `enable` on its
control descriptor (`--control fd:3,4`), and once the load has ended `perf` must not have exited
and must acknowledge `disable` before it is asked to stop, each within 10 s, one
acknowledgment to each command in turn; a `perf` that ends before its load did, does not
acknowledge, or acknowledges a command it was not given (or writes anything else there,
including part of a line before the command it would answer), fails that pass
([#2183 The catalog count reads a perf that ended before its load did as one that counted the whole load](https://github.com/corten-run/corten/issues/2183)).
`perf` is given its CPUs as `-a` or `-C` with a CPU list and nothing else, and prints each
CPU's count on a row of its own (`-A`), which `count.mjs` sums: `perf` 6.1 goes on past a CPU
whose counter it could not enable, and its own total sums the enabled and running times of every
CPU, so a total at 100% does not show that each CPU counted. An event is usable only when every
CPU `perf` was given (`-C`'s list, or every online CPU for `-a`) gave it one row with a whole
count, a running time above zero and 100% of its enabled time (read from the digits perf
printed: a percentage above 100 is refused, not read as 100, and one just below 100 is not taken
as 100), and no other CPU did. The user L1i row is read by the name asked for,
`L1-icache-load-misses:u`, or by either of two aliases: `L1-icache-load-misses` and
`L1-icache-load-misses [cpu]`. In the `perf` 6.8.12 captures on x86 with one core PMU, `perf`
omits `:u` and adds `[cpu]` with `-A`; the same names were reported on 6.12.118
([#2232 The catalog count reads no L1i row since perf is run with -A: perf names the row with a suffix, so every invocation is not valid](https://github.com/corten-run/corten/issues/2232)).
In the source for x86 with one core PMU and `-A`, v6.1 to v6.7 leave the name bare, v6.8 to
v6.12 add `[cpu]`, v6.13 and v6.14 use `cpu/L1-icache-load-misses/`, and v6.15 and v6.16
exempt legacy cache events from renaming. The v6.8 to v6.12 bracketed name can instead be an
Arm PMU's; v6.8's source uses PMU-qualified names (`cpu_core/.../`, `cpu_atom/.../`) for
hybrid Intel. A name the count does not recognize gives it no L1i row: a round can keep its
other events. If the row is missing at startup, `count-pairs.mjs` refuses the paired run before
its first invocation. If it first goes missing later, the affected invocation is refused at its
own probe. An alias is added only from a captured row.
A CPU the
app never ran on during the load gives no running time either and cannot be told from one whose
counter was not enabled, so it fails the count too: on a bench host the app is pinned to the one
CPU it is counted on (`BENCH_APP_CPUS=1`); an unpinned local count with `-a` is kept only where
the app ran on every online CPU.
On a bench host the counters are on the app's pinned cores only (`-C` with
`BENCH_APP_CPUS`, not `-a`): the container runs nowhere else, so the count should be the same,
with a counter on one core instead of one per core. Three rounds' droplets restarted as
counting began, and the counters on the load generator's cores, switched at its every context
switch, are a suspect
([#812 count.mjs restarts the bench droplet in some rounds (r8, r12, aot1), so those rounds have no instruction counts](https://github.com/corten-run/corten/issues/812));
r16's counts are compared with r15's. An app that cannot be counted is
recorded as failed and the others are still counted. Standalone `count.mjs` writes
`instructions.json` after each app, merging only the selected targets.

Before loading the app, the counter writes the running kernel (and any package waiting for a reboot) and the CPU model to
`count-kernel.txt` and has `perf` count an idle second on the count's CPUs with each event set
a count gives it, a row a CPU (`-A`) as a count asks, one at a time (`instructions:u`,
`instructions:k`, then the first pass's whole set), each in a process group of its own that is killed after 30 s (never once its
leader has exited, when the group's number may be another's) and given up as no answer 5 s
after that rather than waited out; a probe whose `perf` exits while something it started
holds its output open is given up 5 s after the exit, its cleanup unconfirmed. It stops with
the reason when `perf` does not fit that kernel, a required event (`instructions:u` or
`instructions:k`) has no row or has even one row without a whole count, `perf` prints a row
whose event name is unknown to the kit, or `perf` does not answer. A recognized event outside
the requested set is not flagged just for being outside it.
A fault the default probe checks in the first pass's whole set that `perf` answered for is
noted, not refused: the count goes on with the events it reads and repeats that load with
`instructions:u` alone where that is unusable. A recognized optional row with
`<not supported>` can pass the default probe without a note.
`count-pairs.mjs` sets `BENCH_COUNT_EVERY_EVENT=1` for every invocation, requiring every
event at the probe. An optional event that passes the probe but fails under load can still
produce a null count, which the paired runner marks not valid. `count-kernel.txt` records
this mode when enabled; for a direct `count.mjs` the variable must be `1` or unset.
Before the first scheduled invocation, the paired runner probes those same event sets on the
count's CPUs in strict mode. A missing or unreadable counter stops the run before it tags an
image or starts a count. For an unfamiliar name, capture the printed probe command's output
to check an alias, or use a host whose perf gives the required row. After a confirmed refusal,
retry with the same prefix only if the recorded host, kit and settings are unchanged; use a
new prefix for a different host or perf version. If the preflight's end is unknown, the ledger retains `probe.pending`;
use a fresh host and prefix rather than rerunning it. A fault that appears only at a later
invocation still invalidates that invocation before load, with its own log, and the runner
continues after a confirmed refusal. The probe checks names and counts only;
one row a CPU and the running times are the count's checks. Each set is written
to `count-kernel.txt` before it runs, so a host that stops during one leaves its name. A host
that stops cannot record a refusal. A count's
`perf` that does not exit within 30 s of being asked to stop, nor 5 s after it is killed, fails
the count as no answer. A `perf`, probe or count, whose end is not seen may still count or be
stuck in the kernel, so the count is not retried and no further load runs: `count.mjs` exits 4,
whatever writing its diagnostics does then, and without waiting on Docker (it starts the
container's removal and does not wait for it),
and `count-pairs.mjs` stops its run there and refuses to go on with it, so the rest is counted
on a fresh host under a new prefix; a `count.mjs` stopped by a signal did not see its `perf`s
end either, and is taken the same way. `count-pairs.mjs` writes `count.mjs`'s exit to its ledger
before anything else it does for that invocation, so a 4 is kept whatever fails after it, and
past a 4 or a signal it asks Docker only to remove its lock, killed after 10 s and not waited
for past then, so a Docker client stuck in the kernel does not hold up the halt; run again, it
reads that halt from its ledger and refuses before it asks Docker anything.

### The catalog count and its A/A

A change the catalog's item page or item JSON exercises is counted on one build of each side
([CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests), item 2) with `count-pairs.mjs`, which
runs `count.mjs <round> 3 corten <target>` once an invocation, the side's image tagged
`cb-corten` first by the image ID pinned when the run started: three counted loads in one
container after one warm-up, each with its kernel instructions' load, the invocation read from
the one with the least user plus kernel cycles a request
([Why the least of three loads](#why-the-least-of-three-loads)). It runs beside the change's
pairs an A/A of its own: the same two side names, `base` and `head`, with the base's image under
both, in the same run. At the count's start and end, record the UTC time and the output of
`sh bench/placement/run.sh --host-id` on the count's host. Keep both records with the results.
A count whose host receipt does not match is not read and goes back to the maintainer; see the
[assignment and receipt rules](../../CONTRIBUTING.md#workloads-on-separate-hosts).

```sh
BENCH_APP_CPUS=1 BENCH_LOAD_CPUS=4-7 node bench/fullstack/count-pairs.mjs <prefix> cb-corten-base cb-corten-head [pairs=100] [page,json]
```

Pair 0 of each target is not recorded and pairs 1 to 100 are; pair 0 gives no sample, but an
invocation of it that is not valid fails its comparison as any other does. A pair is four invocations: the
change's two and its A/A's two, the side named `base` and the A/A first in odd pairs, `head` and
the change first in even ones. Each comparison's bound is the 59th smallest of its 100 changes in
user plus kernel cycles a request, each side's its invocation's least load, `head` over `base`
less 1, and the A/A is read as recorded and
with its labels swapped. The changes are ordered, and each bound less +1% is read against the
band, exactly from the whole cycle counts a request (`count-perf.mjs` rounds each to a whole
number), so a bound at an end of the band is inside. The pair count is a whole number from 5, the
fewest that give a 95% bound, to 999, so every round name has one length, and each target is
named once; anything else is refused before a lock is taken or Docker is called.

Its records are in `results/<prefix>/`: `run.json`, written before the first invocation, with both
images' IDs, the ordered schedule, what `count.mjs` is given (its arguments and the kit's `BENCH_*`
settings, including the runner's `BENCH_COUNT_EVERY_EVENT=1` in `env`), the SHA-256 and size of
 each file the count runs (`count.mjs` and every module it imports, the k6 script,
`fixtures/items.json` it mounts into the app, and `count-pairs.mjs` and its imports), and the
host as the count's environment reaches it (the Docker daemon's ID, version
and name, `DOCKER_HOST` and `DOCKER_CONTEXT`, the `docker` and `perf` the count's PATH gives with
their versions, the kernel, Node and the k6 image by digest); `invocations.jsonl`, each invocation
as it starts and as it ends, with the SHA-256 and size of the eight files it is read from (its
`instructions.json` rows, the k6 summaries of its six loads and `count-images.json`), and between
those, as `count.mjs` is started and as it exits (its exit status written before the image read
and the seals, which can fail; past an exit 4 or a signal neither is made); each invocation's log under
`inv/`; and `report.json`. A wrapper that starts `count-pairs.mjs`, as a kit's `run.sh` does, is
not among the files it binds; what it runs is. Each invocation's own output is
`results/<round>/` as `count.mjs` writes it, and must not exist before it runs, since `count.mjs`
merges into an `instructions.json` it finds: the run refuses to start if any does, and an
invocation whose path appeared since is recorded as not valid and not run. An invocation is valid
only when its tag succeeded and named the side's image before and after it, the container
`count.mjs` counted was started from the side's image by ID (`count.mjs` records it in
`count-images.json` before the warmup), `count.mjs` exited 0,
and each of its three rows has 5,000 requests in each of its two loads (`requests` and
`kernelPass`), none failed, each of its five counts a whole number with
perf's running percentage at 100% (user plus kernel cycles at most 2^53 - 1, so their sum is
exact; both are from the first load), all of k6's checks passed in both loads, each load's k6
summary gives the requests and failed requests its part of the row records, and the eight files it is read
from are the bytes sealed when it ended: one replaced, removed or never written leaves it not
valid. A load that is not valid leaves its whole invocation not valid, named by the load: no
load is dropped so that the other two are read. The side's image is the ID `run.json` pins for the side of the invocation's slot in the
schedule; a replay reads each record against that, not against the image the record names.
`count.mjs` attaches `perf` to the counted container by the ID `docker run` gave and removes
it by that ID. k6 reaches it by its name, `fsw-corten`, which Docker's DNS answers for every
running container on the load's network that has it as its name or an alias, in any case
(`FSW-CORTEN` too), so before `perf`
attaches and again once it stops, `count.mjs` lists the network's containers and records the
count failed unless exactly one answers to `fsw-corten` and it is that ID. It reads each
container's endpoint by the network's name, as Docker keys it, even where `BENCH_NETWORK` gives
the network's ID. A container that joins
and leaves the network between those two checks is not seen. An invocation that was started is never started again: the command run again goes on from
the first one not started, and refuses where `count.mjs` was started for one and its end was not
recorded (its exit not kept may have been 4, and one kept was not sealed) or where it exited 4 or
was stopped by a signal, or if the images' IDs, the schedule, a setting, a file the
count runs or the host differ from `run.json`, or the host cannot be established; one
interrupted leaves its comparison with no bound. A stop asked for after the last invocation is
honored before the report is written. `run.lock` in the ledger and, on the Docker daemon, a
container named `corten-count-pairs-lock` (made from the base's image, with no network, and
running `sleep` for seven days, so `docker container prune`, which
removes stopped containers, leaves it while a run goes on) keep two runners apart, whatever directory each starts from: the daemon makes that container for one
runner only, and the lock stands for its `cb-corten` tag and the `fsw-corten` container
`count.mjs` starts. Each lock is made only where none is and removed only by the runner that made
it (the container by the ID it was made with), so one left by a runner that was killed is removed
by hand (`docker rm -f`), as its message says. Other tools that tag `cb-corten` do not take it.
Before each invocation, as each ends and before the report, the runner checks that
`corten-count-pairs-lock` is still the container it made and still running (a hand can remove
it and another runner make its own) and that each file `run.json` binds still has its bytes. Where either does
not, it stops, naming the lost lock or the file, with no further invocation and no report, and
exits 2; an invocation that ran while it changed is recorded as not valid. The report gives each comparison's bounds and, as diagnostics, each
side's median user cycles, kernel cycles, user and kernel instructions and user L1
instruction-cache misses a request, each from the load its invocation is read from, with the
median per-pair change in each; each side's slow loads, how many of its valid recorded
invocations' loads were more than 10% above their own invocation's least, so a change that
makes slow loads more frequent shows there though the bound reads the least; each side's slow
invocations, how many of them were read from a least more than 10% above the side's median
least (all three of their loads slow, which the slow loads cannot count, as each load is read
against its own invocation's least); each comparison's median per-pair change read from each
invocation's median load instead of its least; and each pair not valid, named by its
comparison, pair and side. It closes with the run's slow invocations, every target and side
together, and whether they are more than one in eight. Where the change's slow loads, `head`
less `base`, are more than 1.75 times the square root of the recorded pairs, rounded up (7 loads
at 16 pairs, 10 at 30, 18 at 100), the report says so with the verdict and the count goes to the
maintainer: a reading that would pass is not decided and does not pass on its own, and a miss
still holds ([Why the least of three loads](#why-the-least-of-three-loads) gives how often that
is estimated to happen). `report.json` keeps every load's counts, which load each invocation was
read from, how many of its loads were slow, each side's slow invocations, the change's
slow-load difference with its margin, and the median-load changes.

The supported procedure needs, for the run's whole length, a resumed run included, a Docker
host and network the run has to itself and a private checkout no one changes. The checks above
are made at their checkpoints and no more: the lock keeps out another `count-pairs.mjs`, not
other tools; the network check sees a container answering to `fsw-corten` only while it is there
at a check; and the kit's hashes detect a change to a file that is still present when the next
check reads it, not one made and undone between two checks. A run's records (`run.json`,
`invocations.jsonl`, `inv/` and `report.json`) and each invocation's `results/<round>/` are
kept together, as one run's: the seals tie each invocation's files to the ledger's lines, and
nothing ties a ledger to its run, so another run's ledger and outputs put in their place pass
them.

Until a run's own A/A resolves, the count neither holds nor clears. The A/A resolves when both of
its bounds, less +1%, are inside the default band (-2.98% to +3.33%, as
[design Choice 72](../../docs/design.md#choice-placement-runs) prints it); then the change's bound
is read against the band as item 2 reads it: above, a miss; below, it meets +1%; inside, not
decided. Where the A/A has both bounds and either is outside the band, the change is "not
decided", read as one inside the band is, whatever its own bound: a miss there no longer holds
the pull request by itself. Where the A/A has no bound (an invocation that failed, pair 0's included, too few
pairs), the count failed, as one whose change has no bound has: it returns to the maintainer and
does not pass until the maintainer decides. The A/A doubles a run's time: 808 invocations for
both targets where the change alone is 404, about 7.8 hours at the 34.8 s an invocation of one
load took on the host of
[#2066 Poll a connection's wait for shutdown only when the wait was woken, not at every wake of its task](https://github.com/corten-run/corten/pull/2066)
(measured per invocation there; the total is estimated), and about 9.0 hours at the 40.1 s an
invocation of three loads took on a c-16 (measured on one A/A, below; the total is estimated).
It shows only whether this run's two
base-against-base bounds landed inside the band; it does not say why when they did not.

Why: on that host (8 CPUs of a Xeon Platinum 8168 as `lscpu` prints them, one thread a core, the
app on CPU 1 and k6 on CPUs 4 to 7) the count of the base's image against itself read `json`'s
bound at +9.85%, outside the band, and `page`'s at +1.34%
([#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)).
What that A/A run's posted pairs show, and what they do not. Each figure below is worked from its
100 recorded pairs of each target (`page` then `json` in each pair, the base first in odd pairs),
except where it says it is read from the kit's posted tables:

1. Label swaps. Each recorded A/A pair of a target has its two values swapped with probability
   one half, independently, and each draw is read by the actual rule: both bounds, as drawn and
   with its labels swapped, the 59th smallest of 100, less +1%, inside the default band.
   Of 100,000 draws (mulberry32, seed 2150), 49.3% for `json` and 19.6% for `page` do not resolve;
   the drawn bound alone is outside in 24.8% and 9.8%. With these pairs' spread, that host did not
   reliably resolve the band for an image against itself.
2. Spread. One image's 200 recorded A/A values of a target (both sides) range up to 1.78 times
   their least for `json` and 1.68 for `page`, and 77 and 72 of them are within 10% of their
   least. User instructions a request stay within 0.8% across one image's invocations in the
   posted tables, so user instructions did not change in number as the cycles did; that does not
   rule out more work in the kernel, whose cycles a request ran from 53,720 to 80,815 on the
   A/A's `json` (posted tables). Whether user and kernel cycles rise in the same invocations is
   not in the posted tables.
3. Order in time. Over the 400 recorded A/A invocations in run order, the logarithm of each value
   over its target's median has a lag-1 Pearson correlation of -0.02. That says one invocation's
   value does not predict the next's linearly; it does not show the invocations are independent.
4. Names and order within a pair. Nothing `count.mjs` or the kit's `run.sh`
   (`plan-2066/catalog-kit/catalog/run.sh` under the tag `evidence/shutdown-poll-plan`) does differs by
   the side's name in an A/A: the image tagged is one image, and the name reaches only the
   round's name (`base` and `head` are four letters each) and the directories and labels made
   from it. The side run second was higher in 57 of 100 `page` pairs and 56 of 100 `json` pairs
   (exact binomial test at one half, one-sided, P = 0.097 and 0.136). `head` was higher than
   `base` in 62 of 100 `json` pairs (exact binomial, two-sided, P = 0.021), for one of two targets
   read (`page`: 45 of 100). The median of `json`'s `head` values over the median of its `base`
   values, less 1, is +11.62%; the label-swap draws above reach a difference at least that large
   either way in 18.7% of draws.

Those pairs did not show what sets an invocation's level. They left two hypotheses: where a
fresh container's code and data land, or another CPU on the app's physical core being busy for
that invocation. A later count's records answered where the variation is, though not its cause:
it is in single loads, not in containers (below).

#### Why the least of three loads

The catalog count taken for
[#3013 Write compiled security fields directly for private buffered API answers](https://github.com/corten-run/corten/pull/3013)
([its report](https://github.com/corten-run/corten/pull/3013#issuecomment-7656422000)), 248
invocations of one load each on one c-16 host (a Xeon Platinum 8168, the kit at `8acda93d09`),
was read again for where its spread comes from. Measured from its records:

1. The spread is a one-sided tail of whole loads of 5,000 requests (about 0.35 s each) above a
   tight core. Of each target's 120 recorded loads, 24 (`page`) and 33 (`json`) were more than
   10% above their image's median and none more than 5% below; the largest were +50.0% and
   +61.0% above it.
2. A slow load does the same work more slowly. User instructions a request stayed within 0.2%
   (`page`); a slow load's instructions per cycle fell as low as 0.59 (`page`) and 0.54
   (`json`) times the others'; kernel cycles rose with user cycles (Pearson r 0.99); user L1i
   misses barely rose; and slow loads took longer by the clock as well (Spearman rho of cycles
   with requests a second -0.68 and -0.73).
3. It is a transient of one load, not of a container or a side. The kernel instructions' load
   that follows in the same container, 0.02 s later, and the 30-second warm-up before it do not
   go with it; 23.0% of loads were slow overall and 24.6% of those after a slow load; order, the
   side's name and drift across the run show no effect, and no saturated warm-up was slow.
4. One such load decides a pair. `page`'s bound was the 20th of 30 changes, so 11 changes above
   +4.33% made a miss: it had exactly 11, ten of them a slow `head` load against a normal `base`
   one. At `page`'s slow share of 20%, ten or more slow loads of 30 occur with probability
   0.061 (P(Binomial(30, 0.2) >= 10), worked out, not measured).

What makes a load slow is not shown. Ruled out by those records: counter granularity, the
request mix, frequency changes, order, names and drift, and where in the guest the helpers ran.
Not supported: a background task of the app. Disfavored: per-container allocator or page-cache
state, and sharing a last-level cache with k6. Supported but not separated: the cost of the
app's vCPU idling and waking under the light four-user load in a KVM guest (halt exits, the
host's halt polling and idle states, vCPU migration, the VM-entry mitigations an 8168 needs,
perf's counters reprogrammed per cgroup). Counting context switches, task-clock and ref-cycles,
and reading CPU 1's interrupts, `/proc/stat` and cpuidle use a load at a time, would separate
them; the count does not record them, as they are not in the counted perf session.

Those figures and the estimates below are read again by the scripts under
[`evidence/catalog-least-of-three`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three/catalog-least-of-three),
which keeps that count's `report.json` as their input.

So each invocation counts three loads in one container after its warm-up and is read from the
least, each load's row kept: a slow load moves its invocation only when all three are slow.
Resampled from those 248 invocations' recorded loads (`resample.mjs` there, seed 2150, 20,000
simulated runs a cell, loads drawn independently; estimated, not measured):

| reading, 30 pairs | `page` A/A not resolved / no-change run read a miss | `page` read a miss at +3% / +5% | `json` A/A not resolved / no-change run read a miss |
| --- | ---: | ---: | ---: |
| one load (before) | 12.8% / 5.6% | 53% / 86% | 40.9% / 12.2% |
| least of three | 0.0% / 0.0% | 8% / 99.9% | 0.0% / 0.0% |
| median of three | 0.7% / 0.3% | 34% / 99% | 14.3% / 6.0% |
| one load, 100 pairs | 0.0% / 0.0% | 21% / 99.9% | 0.5% / 0.2% |

At a 50% slow share, as on the c-8 host of
[#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150),
the least of three is estimated to leave 0.6% (`page`) and 1.2% (`json`) of A/As unresolved
and the least of five none; at 60% it leaves 9.0% and 12.4%, at 70% 41.4% and 48.7%.

The least reads the core's level, so a change that only makes slow loads more frequent does not
move the bound. The report's slow loads, each side's count of loads more than 10% above their
own invocation's least, see it, but cannot see an invocation whose three loads were all slow:
read against its own least, it has none. So that count stays under half whatever the share,
estimated at 42% where half the loads are slow and at most about 49%, near 70%, where the
least of three no longer resolves the A/A in nearly half of runs. The report also counts each
side's slow invocations, those read from a least more than 10% above the side's median least:
estimated at 1% to 3% of a run's invocations at a 20% to 30% share of slow loads and 12.9% at
50%. [Design Choice 72](../../docs/design.md#choice-placement-runs) is reopened when more than
one in eight of a complete run's recorded invocations are such: estimated, for a 30-pair run of
both targets, to happen in 0.1% of runs at a 40% share, 52% at 50% and every run at 60%, where an
A/A of either target does not resolve in 20% of runs.

A count does not pass on the least alone where its slow loads rise: where the change's slow
loads, `head` less `base`, are more than 1.75 sqrt(pairs) loads, rounded up (10 at 30 pairs),
the count goes to the maintainer with its verdict. The A/A takes no part: with no change its
difference centres on 0 as the change's does, so subtracting it only adds its spread. A change
with fewer slow loads on its head is never sent, as the least reads it whole. The margin is
resampled from the same loads by `margin.mjs` under
[`evidence/catalog-least-of-three-margin-2`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin-2/catalog-least-of-three-margin-2)
(as `resample.mjs` draws them, seed 2150, 20,000 runs a cell, at 16, 30 and 100 pairs only;
estimated, not measured): with no change,
the change's difference passes it in 1.9% to 3.0% of 30-pair runs at every slow share from 20%
to 80% and at each target's own (2.1% to 3.5% at 16 pairs, 2.5% to 3.6% at 100), and 1.46 to
1.75 times sqrt(pairs) is the least whole margin that keeps each of those cells at 5% or under,
1.75 at 16 pairs. A change that raises the slow share and nothing else is sent at 30 pairs in
30% of runs for +10 points and 74% for +20 from `page`'s own share (20%), 26% and 65% from
`json`'s (27.5%), and 29% and 75% from a set 20%; about 10% and 14% to 19% from 50%; and no
more than 5% from 60% up, where the slow-load count, read against each invocation's own least,
barely moves. At 16 pairs it is 17% to 20% and 42% to 50% from the targets' own shares, at 100
pairs 65.5% to 75.1% and 99.2% to 99.7%. The first margin, over the A/A's difference
(`margin.mjs` under
[`evidence/catalog-least-of-three-margin`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin/catalog-least-of-three-margin)),
needed 14 loads at 30 pairs and sent 16% to 18% and 40% to 48% from the targets' own shares;
and a split wider either way than the A/A's, with no margin, would send 46% to 49% of no-change
runs.

Two costs neither the bound nor the slow-load count shows. A cost under 10% of a load that only
some loads carry: +5% in half of the head's loads moves the 30-pair bound by an estimated +1.8%
read from the least, +3.4% from one load, and the least reads most of it (+3.8%) only where it
hits about three loads in four. And a wider spread of the core reads as faster: the least of
three draws sits about 0.85 standard deviations below their middle (-3 / (2 sqrt(pi)) for a
normal spread). The report gives, for both, each comparison's median per-pair change read from
each invocation's median load beside the bound. Not
chosen: 100 pairs (3.3 times the time, and that issue's 100-pair run still read +9.85%); longer
windows, more warm-up or pinning; a counted load that saturates the app, promising but another
workload, for a declared diagnostic first; and deciding on instructions, which is
[design Choice 76](../../docs/design.md#choice-counted-or-measured)'s to say. The evidence is one
run on one 8168 host, and the mechanism is not proven.

One A/A was taken with this reading before it went in, measured on one c-16 host (a Xeon Platinum
8280, not the 8168 above), kit and image at `25cc2268ca`: the image against itself under a
second image ID (its layers, with a label added), so the run's change was an A/A too, 16 pairs
of each target (the droplet-hour cap of that run allowed no more; the bound is the 12th of 16).
Read from the least of three, all four comparisons resolved: `page` +1.89% and +0.77% (its
A/A, as recorded and swapped) and +0.70% and +2.62% (its change, both ways); `json` +1.48% and
+1.22%, and +0.69% and +1.07%. Read from the first load of each invocation alone, the one load
a count read before, the same invocations resolved none of the four: the larger bound of each
was +8.29% and +17.71% (`page`), +17.34% and +12.35% (`json`). Slow loads were 121 of the 384
loads of recorded invocations, 25% to 44% a side (12 to 21 of 48), on a host other than the
one the estimates came from. The least does not remove every outlier: each comparison's
smallest per-pair change was still -9.2% to -15.5%. Read with the report's later
diagnostics, worked out from the slow counts `aa.mjs` under the same tag prints, 5 of the 128
recorded invocations were slow invocations, no side more than one of its 16; neither target's
change had more slow loads on its head than the margin of 7 at 16 pairs, so neither would have
gone to the maintainer on that. Slow loads, `head` less `base`, were -5 (`page`) and -2
(`json`) for the change and +5 and -9 for the A/A: -9 is past 7, but in the direction that is
never referred, and with no change the resample puts a difference beyond 7 either way in about
4% to 7% of 16-pair comparisons (estimated: twice the one side `margin.mjs` gives, 2.1% to 3.5%,
as both sides draw alike). Read from each invocation's
median load the per-pair changes' medians were -4.13% and +0.08% (`page`, change and A/A) and
-1.44% and -0.39% (`json`). An invocation took 40.1 s (median of 136, from 39.9 to 40.3 s).
The run's `report.json` and ledger are under that tag.

## Rust Build Caches

The Rust app Dockerfiles under `bench/` that cache compiled artifacts (all but ntex and Proa) give
each build path a distinct target-cache id with `sharing=locked`. Different apps do not warm each
other's compiled artifacts or wait for each other's target lock; two builds of the same app still
take turns. Corten's historical live and native parity Dockerfiles have separate ids. The live
Leptos and Topcoat images keep their existing distinct ids. Each target cache stores its own
compiled dependencies; old id-less caches remain on the builder until the operator prunes them.

Downloaded crates share `/var/cache/cargo`, mounted as the whole `CARGO_HOME`, including Cargo's
`.package-cache` lock, not just `registry/`. The comparison apps share one such cache
(`bench-comparison.cargo`) and Corten's builds another, so what a comparison app's build leaves
there reaches [no build of Corten's](../../CONTRIBUTING.md#comparison-apps). Rustup stays at the
toolchain image's location. CLI installs use `--root /usr/local/cargo`, keeping their pinned
binaries in the tools image and on its `PATH`, outside the mount. Do not put credentials, global
configuration or executables in the shared home; use secret mounts or registry-token environment
variables for credentials.

## Results

The [historical tables and method](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#results) and
[round files](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/results) describe the retired comparison.
Corten formatted values per request while other apps used stored strings.
Do not rank frameworks from those numbers or compare them to the current Catalog or
Marketplace groups. The archive commit locates the files; each measurement keeps its own commit.

### Corten's item API path

[Typed and untyped item reads](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#cortens-item-api-path) compared the page and JSON
routes with an HTTP upstream.

### What a browser's request costs Corten (callgrind, 2026-11-06)

The [encoding and tag measurements](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#what-a-browsers-request-costs-corten-callgrind-2026-11-06)
counted the in-process router, not the socket or kernel.

### The matched tier

The [profile comparison](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#the-matched-tier) distinguished production defaults
from apps started with `PROFILE=matched` and `MAX_CONNECTIONS`. The counter still keeps
matched and default counts separate. Review the [inventory](inventory.mjs) and
[app arguments](apps.mjs) for image names and profiles.

### Paired save to visible reload

The [paired reload procedure](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#paired-save-to-visible-reload) is historical only.

## Caveats

1. The [historical passes](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#caveats) show why one run cannot resolve small differences.
2. The data is synthetic (generated catalog items), sized like a production marketplace's item
   pages. The item API is a stand-in that serves the same responses as the production API (a
   Rust service with Postgres and Redis, not in this repository).
3. These historical JavaScript builds pinned each `package.json` without lockfiles, so
   transitive versions could drift. The current JavaScript apps use committed npm lockfiles
   and `npm ci`; see the [refresh record](refresh-js.md). This does not requalify old results.
   Python's `requirements.txt` pins only the packages it names, so its transitive versions
   can still drift; the other apps have lockfiles.
4. The page is small. Apps with large client-side state (a seller grid of live rows) are a
   different test; see [bench/live](../live/README.md) for pushing updates.
5. Each framework runs its production defaults with the worker count its docs give for one CPU, in
   one CPU and 1 GiB. Nothing is tuned to get an app through a test: one that cannot start or cannot
   serve the fixed rate (more than 5% of it never sent, or more than 1% errors) is marked failed.
   Each could be tuned further (caching, streaming, more workers). None of the apps cache rendered
   pages: Corten keeps a `Public` page by default, and its app turns that off
   (`App::kept_answers(0)`). Gin runs `gin.Default()`, so it logs every request, as Rails and Phoenix do at their
   default level and FastAPI does (`fastapi run` keeps uvicorn's access log). Drogon runs one IO
   thread per core, as its docs advise, and counts its cores from its CPU affinity capped by the
   container's CPU quota, since its own count (`0`) sees every core of the host. FastAPI runs
   `fastapi run`, one uvicorn process: its container guide gives one process a container where the
   container is given its CPUs, and the live stream needs every client in one process. Express runs
   one Node process with `NODE_ENV=production`, as its production guide says, which caches compiled
   views; FastAPI's templates are Starlette's `Jinja2Templates` as created, which checks each
   template file's time on every render (Jinja's default, which FastAPI's docs do not change). Four
   settings differ from a library's default so that the item API source does the same work in every
   app: Gin keeps as many idle connections to the item API as its transport allows (Go's default
   keeps two per host; reqwest, .NET and Node have no per-host cap), FastAPI's httpx clients have no
   connection cap (httpx's default keeps 20 idle and allows 100 in all), Phoenix's Req client uses
   a Finch pool of 1,024 connections to the item API, opened as needed (Req's own pool holds Finch's
   50 per host), and Drogon keeps one `HttpClient` (one connection) per request in flight on each
   thread. No app in this matrix reuses a pooled upstream connection idle for 5 s: the item API and
   the catalog and marketplace fixtures are Node HTTP servers that answer `Keep-Alive: timeout=5`
   and close an idle connection after those 5 s plus Node's 1 s buffer, and a request written to a
   connection as it closes can be lost before the upstream sees it. Where a client's default keeps
   idle connections longer, the app does not reuse one idle for 4 s: reqwest (Corten, axum + Maud,
   topcoat, Leptos), Go's transport (Gin), httpx (FastAPI, whose default is the advertised 5 s),
   .NET's `SocketsHttpHandler` (both ASP.NET apps) and Finch (Phoenix, `conn_max_idle_time`)
   close it. The native record JSON pools in Corten, axum + Maud and ntex check the age at checkout
   instead of scheduling an idle timer; urllib3 under `requests` (Django, which otherwise keeps a connection until it sees
   the close) and Drogon's clients skip it when they next take a connection from the pool. The JDK
   client (Spring) gets 1 s, since it drops an expired connection late (with 4 s set, it reused
   connections idle 4.8 to 5.3 s in four of five runs of the [old check](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/idle-close.mjs)). Node's `fetch` (the JavaScript apps) and Rails' `Net::HTTP` (2 s by
   default) already stay under 5 s, and Laravel's client opens a connection per request. None of
   these adds a retry. Spring's JDK client disables automatic reconnect and replay. Gin's page
   transport can still replay a request lost on a reused connection; its JSON handlers use a
   separate client that does not reuse upstream connections. The
   [archived idle-connection probe](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/idle-close.mjs)
   checked whether connections were dropped before the upstream closed them, not the exact
   configured expiry time. See the [historical caveats](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#caveats) for the full method.
