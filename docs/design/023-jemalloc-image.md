# <a id="choice-jemalloc-image"></a>**The image `corten new` writes preloads jemalloc, an image package, not a crate, with its background thread and a 512 KiB thread cache.**

[Back to the design index](../design.md#choices)

glibc's allocator
keeps memory a burst of connections freed, and each burst grows what it keeps. Eight floods of
4,000 unfinished 30 KiB request heads (`bench/fullstack/flood-memory.mjs`, card-market at
`81f1f8ef`, `--cpus 1 --memory 1g`, three runs each, the cgroup's `memory.current` 35 seconds
after the last flood, its anonymous memory in brackets) left 406 to 455 MiB (398 to 446) on
glibc's allocator, climbing 31 to 38 MiB a flood. Its own settings did not stop that: two arenas
or one left 382 to 452 MiB (376 to 439), and two with a 16 KiB mmap threshold 177 to 184 (172 to
177), still climbing 20 MiB a flood. jemalloc as Debian builds it left 118 to 139 MiB (114 to
128), since it returns memory only while the app allocates, and with `background_thread:true` 7
to 11 (4 to 8), and 13 to 16 (4 to 9) with a 64 KiB thread cache too, with no climb. Sampled a
second before each hold ended, the highest was 187 to 197 MiB with the background thread, 217 to
227 without it and 418 to 466 on glibc. The thread costs nothing seen at rest: an app that had
served no request took 87 to 112 ms of CPU a minute with the tuned settings (the background
thread and a 64 KiB thread cache, as the image then set; so the tuned image below) and 83 to 91
without them (`alloc-faults.mjs` with `IDLE_SECONDS=60`, cgroup `usage_usec`, three rounds,
[`results/alloc-idle`](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/results/alloc-idle)), with three more threads; capping them at one (`max_background_threads:1`)
left one more thread and 79 to 113 ms, so the image leaves jemalloc's default. A flooded app's
idle time, while the thread returns the flood's memory, was not measured
([Performance](../performance.md#memory-after-a-flood-of-heads),
[#852 Memory a flood of unfinished request heads takes is not given back when the connections close, and each flood grows it further (217 to 464 MiB over eight)](https://github.com/corten-run/corten/issues/852),
[#1011 Design Choice 23's jemalloc default rests on one flood run each and CPU rounds on a shared desktop; brotli and glibc's own tunables were never measured](https://github.com/corten-run/corten/issues/1011)).
jemalloc's thread cache stops at 32 KiB unless set, and a brotli response, which a client
without zstd gets, allocates buffers above that, so jemalloc maps them again for every one: the
item page sent with brotli took 19.3 to 19.4 minor page faults a request with jemalloc's
defaults, its background thread, no decay, `retain:false` or `thp:never`, and none with
`tcache_max` at 64 KiB or 8 MiB, as on glibc (`bench/fullstack/alloc-faults.mjs`, the server's
`minflt` over 2,000 requests, three rounds, `results/alloc-faults-br`); with `identity` or zstd
jemalloc's defaults, the tuned image and glibc took none (`results/alloc-faults`). On a
quiet Linux host the image's settings, with the 512 KiB limit below, are not shown to cost a
request more than glibc's allocator. One card-market image of `928ec03291` ran under both, with
`LD_PRELOAD` and `MALLOC_CONF` emptied for glibc's, by the protocol of the second declared run
below: 200 pairs on the 9,715-byte item page in each encoding, each after glibc's against itself
under two labels, and 40 on a page of 32,423 bytes, with a plan written before the run
([#1011 Design Choice 23's jemalloc default rests on one flood run each and CPU rounds on a shared desktop; brotli and glibc's own tunables were never measured](https://github.com/corten-run/corten/issues/1011#issuecomment-7952843491)).
User and kernel cycles a request, the image's against glibc's, with one-sided 95% bounds:

| Page | `Accept-Encoding` | glibc's against itself, each way | Change, median | From | To |
|---|---|---|---|---|---|
| 9,715 | `identity` | +0.03%, +0.33% | -0.83% | -1.12% | -0.56% |
| 9,715 | `gzip, deflate, br, zstd` | +0.16%, +0.39% | -0.28% | -0.49% | +0.13% |
| 9,715 | `br` | +0.10%, +0.22% | -0.66% | -0.80% | -0.55% |
| 32,423 | `br` | not run | -0.04% | -0.57% | +0.58% |
| 32,423 | `gzip, deflate, br, zstd` | not run | -0.19% | -0.58% | +0.35% |

The short page's bounds are all under the +1% the plan asked. The longer page was read without a
comparison of glibc's with itself, so its rows are indicative. User instructions fell by 2.78%,
0.65% and 0.43% on the short page. The image grows by 1.8 MB (84.1 against 82.3). A
`#[global_allocator]` crate in the app would do the same in the program, but it compiles C into
every build and binds the app to it outside Docker too; the image's three lines are the app's,
which it removes to run on glibc's, and card-market's image has them too
([#886 The template's image runs glibc's allocator, which keeps what a flood of unfinished heads freed; preloading jemalloc gives it back, unmeasured for throughput](https://github.com/corten-run/corten/issues/886)).

The limit was 64 KiB until
[#1979 Keep brotli's buffers for a long page with a 512 KiB jemalloc thread cache in the starter's image](https://github.com/corten-run/corten/pull/1979),
which the item page above fits and a longer page does not: brotli 1's buffers grow with the body.
That met the first condition this Choice then had to revisit it (a run on a quiet Linux host that
shows a cost per request or no gain with brotli), and the limit here is its answer. On a quiet
Linux host (a DigitalOcean c-16, a Xeon Platinum 8280) card-market's image of `bcf4aa073` (its
server the same, byte for byte, as a build of that commit's tree made on the host afterwards;
`--cpus 1`; its smoke fixture's item page, made longer by repeating the item's contents and field
values under varied names; asked with `Accept-Encoding: br` 2,000 times over 8 connections after
300, or 600 times for the two longest pages, the server's `minflt` and CPU ticks read before and
after as `alloc-faults.mjs` reads them; three rounds, the median; no request failed) took, in
minor page faults a request by the limit:

| Page (bytes) | Sent (bytes) | 64 KiB | 128 KiB | 256 KiB | 512 KiB | 1 MiB | 2 MiB | 4 MiB | glibc |
|---|---|---|---|---|---|---|---|---|---|
| 9,793 | 2,475 | 0 | 0 | 0 | 0 | 0 | not run | 0 | 2.01 |
| 12,177 | 2,796 | 0 | 0 | 0 | 0 | 0 | not run | 0 | 6.01 |
| 14,501 | 3,100 | 0 | 0 | 0 | 0 | 0 | not run | 0 | 0 |
| 20,461 | 3,401 | 36.40 | 0 | 0 | 0 | 0 | not run | 0 | 0 |
| 32,501 | 4,440 | 37.85 | 0 | 0 | 0 | 0 | not run | 0 | 0 |
| 56,521 | 6,506 | 74.92 | 72.35 | 0 | 0 | 0 | not run | 0 | 0 |
| 104,621 | 10,669 | 147.75 | 145.33 | 141.74 | 0 | 0 | not run | 0 | 0 |
| 202,041 | 18,428 | 153.77 | 151.02 | 151.03 | 0 | 0 | not run | 0 | 0 |
| 495,521 | 41,428 | 160.65 | not run | not run | 11.12 | 0.01 | 0.01 | 0.01 | 0 |
| 984,641 | 79,285 | 170.03 | not run | not run | 20.36 | 20.36 | 0.01 | 0.01 | 0 |

8 MiB, run for the two longest pages, took 0.01 at both. The rounds' faults agreed to 0.1 a
request. That probe's CPU time, counted in 10 ms ticks, put the 32,501-byte page at 345
microseconds a request with 64 KiB against 265 with 512 KiB and 260 on glibc, the 104,621-byte
page at 835 with 256 KiB against 615 with 512 KiB, the 202,041-byte page at 1,250 with 64 KiB
against 1,085 with 512 KiB (1,020 to 1,105), 1,010 with 1 MiB and 1,005 on glibc (995 to 1,035),
and the 495,521-byte page at 2,550 with 64 KiB against 2,283 with 512 KiB (2,217 to 2,400), 2,267
with 1 MiB (2,167 to 2,417) and 2,250 on glibc; at 984,641 bytes 64 KiB, 512 KiB, 1 MiB and glibc
took 4,050 to 4,517. With `gzip, deflate, br, zstd` or `identity` pages of 9,793, 32,501 and
202,041 bytes took 0.01 a request or none at 64 KiB, at 512 KiB, at 1 MiB and on glibc, and with
`gzip` alone, flate2's at that commit, 1.61, 2.37 and 7.66 at 64 KiB and none at 512 KiB or at
1 MiB.

Under load, as paired cycles ([Pull requests](../../CONTRIBUTING.md#pull-requests), item 2) with the
plan written before the run, that one image ran under a 64 KiB and a 512 KiB limit (the app on
one CPU, `wrk -t2 -c64` on two others and `perf stat` from a fourth, each turn a freshly started
container, 2 s of warm-up and a 3 s load inside 3.4 s counted, the limits' order turned every
pair; the two limits' answers the same but `Date` and `ETag` before each workload). With `br` the
32,501-byte page took 782,770 user and kernel cycles a request against 1,136,220 at the medians:
31.26% fewer at the median of 40 pairs (20.43% to 35.52% fewer), with a one-sided 95% bound of
30.70% fewer against the 5% the plan asked (kernel cycles 79,493 against 313,730, user 703,185
against 823,919). The 202,041-byte page took 3,513,268 against 4,329,420: 18.88% fewer (14.61% to
23.54%), with a bound of 18.67% (kernel 162,918 against 921,148). The 495,521-byte page took
7,769,051 against 8,500,170: 8.48% fewer (1.13% to 13.88%), with a bound of 7.58% (kernel 344,958
against 1,032,748). Held to +1% over 60 pairs each, the 9,793-byte page took 0.10% more with a
bound of 0.46% with `br` and 0.05% more with a bound of 0.73% with `gzip, deflate, br, zstd`.
With `identity` it took 0.42% more at the median (11.08% fewer to 16.12% more) with a bound of
1.98%, so that margin was not met, on the same instructions (76,957 against 76,957 a request;
user cycles 51,461 against 51,148, kernel 55,498 against 55,578). No request failed and every
counter ran for all of every turn. An earlier run under the same protocol against 1 MiB, the
limit this change first set, had the 32,501-byte page 31.08% fewer (bound 30.44%), the
202,041-byte page 17.88% fewer (bound 17.59%), and the 9,793-byte page with bounds of 0.27%,
0.68% and, with `identity`, 0.57% more; its script compared the answers without excepting the
`ETag` and reported a difference for the compressed workloads, and a comparison made afterwards
found each one's answers the same but `Date` and `ETag`. The plan said a no-regression margin
that is not met stops the change, so by its own plan this run does not carry the limit: an
uncompressed page is not shown to be as fast as it was. A diagnostic declared after that result,
which tests nothing against a margin and clears nothing, ran the uncompressed page again over
100 pairs each: 512 KiB against 64 KiB took 0.06% more at the median (11.97% fewer to 15.84%
more) with a bound of 1.40% more, and 64 KiB against itself under two labels took 1.56% fewer
(12.75% fewer to 18.34% more) with a bound of 0.53% fewer, lower under the second label in 65
pairs of 100, each on the same instructions. So on that workload this protocol on this host
read one setting as 1.56% apart from itself, and its bound there does not hold to 1%; the
earlier run's 0.57% stands on the same footing. These are cycles on one runtime, not latency; a
client with gzip alone, pages past 496 KB and more than one runtime were not run under load,
and a long page with a browser's encodings or uncompressed was not until the third run below.

A second declared run changed one thing in the protocol and compared a setting with itself
before each comparison on the short page. The maintainer asked its author for it after that result, in the
session that wrote this change; the request is not on the pull request, and asking for a run
is not deciding what it settles. First, what the first
protocol could not tell apart was looked for with one setting (64 KiB, the uncompressed page, a
c-16 with a Xeon Platinum 8280, 30 turns a mode, card-market's image of main `14126d2a8`): the
cycles a request varied from turn to turn with a standard deviation of 3.99% of the mean behind
a published port with a fresh start each turn, as the first run measured, 2.51% behind the
port in one start, 1.56% on the host's network with fresh starts and 0.91% on the host's
network in one start, on 76,922 to 76,972 user instructions a request in every turn. So most
of it came from the published port, Docker's proxy and bridge between `wrk` and the app. The
second plan, in the pull request before its run, is the first's with the app on the host's
network (`--network host`), 200 recorded pairs a comparison on the 9,793-byte page, and before
each of those 64 KiB against itself under two labels, read as recorded and with the labels
swapped, the workload not resolved if either bound is at or above +1%. It ran on three c-16s,
two with a Xeon Platinum 8280 and one with an 8358 (the plan named no CPU), on card-market's
image built on each from `faba240cd`, this change with main `14126d2a8` merged, whose server
is one binary on the three. 64 KiB against itself: with `identity` 0.02% more at the median of
200 pairs with a bound of 0.43% more (0.20% with the labels swapped), with
`gzip, deflate, br, zstd` 0.05% more with 0.36% (0.20%), and with `br` 0.07% fewer with 0.13%
more (0.17%), so each workload resolved 1%. 512 KiB against 64 KiB on that page: with
`identity` 92,115 user and kernel cycles a request against 92,321 at the medians, 0.01% more
at the median of 200 pairs (4.56% fewer to 7.44% more) with a bound of 0.20% more, on the same
instructions (76,930 against 76,930); with `gzip, deflate, br, zstd` 200,467 against 200,200,
0.00% at the median (13.62% fewer to 5.83% more) with a bound of 0.41% more; with `br` 227,950
against 228,162, 0.19% fewer (12.91% fewer to 13.22% more) with a bound of 0.06% fewer. So all
three margins were met. With `br` over 40 pairs each, the 32,501-byte page took 747,324
against 1,068,776: 30.09% fewer (24.36% to 33.49%) with a bound of 29.30% (kernel 66,812
against 284,204, user 679,838 against 782,802); the 202,041-byte page 3,382,601 against
4,160,992: 18.79% fewer (16.21% to 20.74%) with a bound of 18.39% (kernel 136,578 against
864,152); and the 495,521-byte page 5,342,588 against 6,173,144: 13.42% fewer (9.95% to
15.66%) with a bound of 13.13% (kernel 247,214 against 908,617). No request failed, no counter
ran for less than all of a turn, no pair was dropped, and each comparison's answers were the
same but `Date` and `ETag`. The comparisons ran once each, in the plan's order.

A third declared run read what the review of that record found missing: every margin above
that holds a workload to no regression is on the 9,793-byte page, which takes no page fault
at either limit, while the limit keeps any buffer of 64 to 512 KiB. Its plan was in the pull
request eight seconds before the run started, with no trial of the script this time, and is
the second run's protocol and scripts unchanged on the two hosts with a Xeon Platinum 8280
and the image they had built: the 202,041-byte page with `identity` on one and with
`gzip, deflate, br, zstd` on the other, 200 recorded pairs after one that is not, each held
to +1% with no floor, and before each 64 KiB against itself as above. 64 KiB against itself:
with `identity` 0.02% more at the median with a bound of 0.30% more (0.25% with the labels
swapped), and with `gzip, deflate, br, zstd` 0.05% more with 0.20% (0.07%), so both resolved
1%. 512 KiB against 64 KiB: with `identity` 620,974 user and kernel cycles a request against
635,169 at the medians, 2.26% fewer at the median of 200 pairs (9.76% fewer to 17.76% more)
with a bound of 2.07% fewer, on 0.33% fewer user instructions (1,086,786 against 1,090,241);
with `gzip, deflate, br, zstd`, which this server answers with zstd, 1,572,721 against
1,585,423, 0.88% fewer (7.01% fewer to 5.73% more) with a bound of 0.69% fewer, on 0.19%
fewer instructions. Both margins were met; no request failed, no counter ran for less than
all of a turn and no pair was dropped. So a long page sent uncompressed or as zstd is not
shown to cost more with this limit, and on these hosts cost a little less. One page length,
one CPU model and one runtime; the plan said beforehand that this run does not bear on the
first run's miss or decide whether the change merges.

The first run's miss is not undone by the second, and by the rules it still binds: its plan
said a missed margin stops the change, Pull requests holds a touched workload to +1% with no
floor and says a declaration is never added after a run to clear its result, and nothing
there lets a later run under another protocol stand in for the one that missed
(the [fresh-start comparison](https://github.com/corten-run/corten/blob/160e1bf8c8c1ba83b6c644f038cee5b195dc7b2a/docs/design.md#L9305-L9333) for
[Choice 70](070-kept-pages.md) says its rerun is another protocol, not a
repeat, and does not clear the first run's misses, and took it as the merge gate "as a
judgment, not a result of either run"). So no run here carries the limit by the rules.
Whether the later runs are taken as the gate despite the first plan is such a judgment, and
it is the maintainer's. The maintainer was asked on 2026-11-23, after the third run, with
the first run's miss, the later runs' bounds on the uncompressed page and the review's
finding that only the maintainer's decision could do it, whether the second and third
declared runs are taken as the merge gate, and answered yes; the pull request records the
question and the answer. So, as a judgment and not a result of any run, those two runs are
the merge gate for the uncompressed page. The first run's miss is not cleared: it stays here
as a bound of 1.98% more by a protocol that read one setting as 1.56% apart from itself, and
a later run that can tell 1% and shows the page costing more reopens this Choice (Revisit
when). What can be
said for taking them: the first protocol was shown, by its own same-setting diagnostic, unable
to tell 1% on the workload it missed; most of its turn-to-turn spread was found to come from
the published port and was removed before the second plan was written, by turns of one
setting; and the second plan could not count a comparison whose own same-setting reading did
not resolve 1% first. What weakens it: the first self-comparison's lean, lower under the
second label in 65 pairs of 100, is not explained by the spread that was removed; and a trial
of the scripts ran on one host for 72 seconds, ending 18 seconds before the second plan was
posted, one pair
of 512 KiB against 64 KiB with `br` on each of the four page lengths and two pairs of 64 KiB
against itself with `identity`. It ran no pair of the change with `identity` or a browser's
encodings, and one pair does not read 1%, but the plan was not in the pull request before
any turn of the change on the host's network.

What a larger limit costs is memory, since a thread's cache keeps buffers its thread used.
jemalloc 5.3.0 keeps up to 20 objects of a large size class in a thread's cache and trims a cache
as its thread allocates, not by time (`opt_tcache_nslots_large` and `opt_tcache_gc_incr_bytes` in
its `src/tcache.c`), so an idle thread keeps what it had. By the size classes its manual lists,
20 of each from 80 KiB to 512 KiB come to 57 MiB a thread, and up to 1 MiB to 122 MiB: a ceiling
reasoned from those numbers, not one measured. Measured, with eight CPUs and 64 connections
asking 20,000 times with `br` (three rounds, no request failed), the cgroup's `memory.current` in
MiB as the load ended, then 35 seconds later:

| Pages asked | 64 KiB | 512 KiB | 1 MiB | glibc |
|---|---|---|---|---|
| one of 202,041 bytes | 15.8 to 17.0, then 7.8 to 8.3 | 23.3 to 23.8, then 22.0 to 22.8 | 23.0 to 23.8, then 22.3 to 23.0 | 20.7 to 21.0, then 20.3 to 21.0 |
| nine of 9,793 to 495,527 bytes, in turn | 29.1 to 31.0, then 14.2 to 14.5 | 56.5 to 57.5, then 38.0 to 40.1 | 83.7 to 88.8, then 51.6 to 54.5 | 34.6 to 35.1, then 34.1 to 35.3 |

So with 512 KiB an app whose brotli pages run to hundreds of KB keeps 24 to 26 MiB more at rest
on eight CPUs than with 64 KiB, about 3 MiB a CPU and 3 to 6 MiB above what glibc's allocator
keeps, and an idle app does not give it back; 1 MiB keeps 13 to 17 MiB more than that. On one
CPU the 9,793-byte page left the app's resident memory at 10.4 to 10.6 MiB at every limit (the
rounds' medians). The limit keeps any buffer of 64 to 512 KiB, not brotli's alone, so a burst in
those sizes was run too: eight floods of 2,000 connections that each ask for one of those nine
pages with `identity` and read nothing for 5 seconds, so the app holds what the sockets do not
take (eight CPUs, three runs, every connection answered). At the highest, a second before a
hold ended, the app held 430 to 437 MiB with 64 KiB, 444 to 493 with 512 KiB and 503 to 531 on
glibc, and 35 seconds after the last flood 15.5 to 16.5 MiB with 64 KiB, 40.1 to 54.3 with
512 KiB and 399 to 426 on glibc: 24 to 39 MiB more than 64 KiB keeps, 3 to 5 MiB a CPU. No run
was built to reach the 57 MiB a thread the rule above allows, and none came near it. More CPUs,
other mixes of pages and request bodies of those sizes were not measured, nor was a live
stream's gzip state, 352,232 bytes that Corten itself allocates in the range this limit
starts to keep ([Choice 32](032-stream-coding.md)).
Eight floods as above on that host and image left 8.9 to 9.7 MiB with 64 KiB (six runs), 9.3 to
10.3 with 512 KiB (three), 9.4 to 10.0 with 1 MiB (six) and 329 to 354 on glibc (three), and the
highest held a second before a hold ended was 190 to 205, 181 to 199, 188 to 220 and 335 to 360
MiB. An app that had served no request took 44 to 46 ms of CPU a minute at 64 KiB, at 512 KiB and
at 1 MiB, with six threads (three rounds each).

512 KiB is the smallest limit measured that took no fault up to a page of 202,041 bytes: 256 KiB
took 142 to 151 a request from 104,621 bytes. 1 MiB took none at 495,521 bytes, where 512 KiB
took 11 that the probe's CPU time did not show (their rounds overlap), and kept more memory, so
the limit stops at 512 KiB; a page of 984,641 bytes took 20 at both.

Not weighed when the setting was chosen: keeping the encoder's buffers between responses in
`compress.rs` and leaving the allocator's limit alone, which would reach an app on its own image
and keep no other buffer; it was not built or measured for the pages above. It has since been
built for small bodies only (below).

The receipt is commit `a362507a3`, kept under the tag `evidence/thread-cache-1979-diagnostic`:
the plans, the scripts as run and every result file. Its parent `5b38611b5`, under
`evidence/thread-cache-1979`, is the receipt as it stood before the diagnostic, the bursts and
the 512 KiB fault counts with other encodings were run. The second run's receipt is commit
`431fe209d`, under `evidence/thread-cache-1979-second-trial`: its plan, the one-setting turns
looked at before it, the scripts, every log, the readings and the script trial's logs; its parent
`5fcf9d73b`, under `evidence/thread-cache-1979-second`, is that receipt before the trial's logs
were added. The third run's is commit `e3cdc9658`, under `evidence/thread-cache-1979-third`: its
plan, its script, both hosts' logs and the readings. The run against glibc's allocator is the tag
`evidence/jemalloc-glibc-1011`: the scripts as run, every log and the host's versions.

Revisited for small Brotli responses: `compress.rs` now keeps its own scratch for whole bodies
up to 16 KiB at quality 1. On `a59d0b1656` it retained 180,727 requested heap bytes on one
thread after encoding lengths from 1,024 through 16,384 bytes, and none after that thread
exited (Rust allocation counter, not RSS). Keep the image setting: the 32,501-, 202,041- and
495,521-byte pages on which the larger cache saved cycles above still take the original path.
The short-body measurement does not establish the image's RSS after a mixed workload.

Revisited for gzip before Brotli ([Choice 82](082-request-gzip-first.md)): a client that offers
gzip and Brotli at one weight and not zstd, which got Brotli 1 when this limit was set, now gets
Corten's own gzip 1 for a body up to 16 KiB and still Brotli 1 past it. The gzip coder, about
332 KiB, is made once a thread and kept, so the thread cache does not decide whether it is
mapped again, and the thread keeps its output space up to 64 KiB; a longer answer, which only a
client that ranks gzip first or takes no Brotli gets, has its output grown past that and freed
after it, which this limit keeps up to 512 KiB, as it kept Brotli's. Brotli 1's buffers past
16 KiB serve the same clients as when the runs above asked (`br`), so their numbers stand for
the long pages. Keep the setting; gzip's page faults with each limit were not measured. The
small Brotli scratch above, for bodies up to 16 KiB, now serves only a client that takes Brotli
without gzip or ranks Brotli above gzip, since gzip takes the tie there; it stays, as a thread
keeps it only once it has served such a client, and is not measured again for them.

Stands on: measured (memory after eight floods, three runs each, seven allocator settings; page
faults a request, repeatable to 0.1 in every round; idle CPU, three rounds; user and kernel
cycles a request against glibc's allocator on one host, one CPU and one runtime, 200 pairs an
encoding on the short page, each after glibc's against itself, and 40 on a longer one; for the
limit, page faults a request by page length and limit, three rounds; cycles under load, 40 and 60
pairs a workload on one host and one runtime, which met five of the six margins their plan
declared and missed the uncompressed page's, and a second declared run on three hosts with the
app on the host's network, 200 and 40 pairs a workload, each short-page workload first read
against itself, which met all six, and a third on two of those hosts, 200 pairs a workload on the
202,041-byte page uncompressed and as zstd, each first read against itself, which met both;
memory after floods on that host, three or six runs a setting, with eight CPUs, three rounds, and
after bursts of slow readers, three runs); platform (Debian 13's `libjemalloc2`, 5.3.0, has
`background_thread` off and a 32 KiB `tcache_max` unless set, and takes these option names;
jemalloc 5.3.0's `src/tcache.c` and its manual's size classes for what a thread's cache may
keep); bet (an app's image is Debian with that package; a page compressed per request is seldom
past 200 KB, where this limit stops holding every buffer; an app's container has room for what
its threads' caches keep, 3 to 5 MiB a CPU here; enough of an app's long pages go to a client
without zstd, which gets Brotli 1 past 16 KiB unless it ranks gzip above Brotli
([Choice 82](082-request-gzip-first.md)), to be worth that memory; the first declared run's miss
on the uncompressed page was its protocol's spread and not a cost of this limit, which is this
Choice's bet on the two later runs; the maintainer's judgment was on the gate alone, and no rule
clears the miss); reasoned (an image package binds only the image, where a `#[global_allocator]`
crate compiles C into every build).

Revisit when: an app is measured to hold more than 5 MiB a CPU at rest above what it holds with a
64 KiB limit (3 MiB here after brotli pages of nine lengths and up to 4.9 after bursts of slow
readers, on eight CPUs); a run that can tell 1% on an uncompressed page shows it taking more
cycles a request with this limit than with 64 KiB (the second declared run, which read 64 KiB
against itself within 0.43%, had a bound of 0.20% more; the first's was 1.98% more, by a protocol
that read 64 KiB as 1.56% apart from itself); `compress.rs` starts keeping the encoder's buffers
for the longer pages that benefit from this limit; a run that can tell 1% shows the image's
settings taking more cycles a request than glibc's allocator (the short page's upper bounds were
0.56% fewer, 0.13% more and 0.55% fewer, and the longer page was held to no margin); brotli pages
past 200 KB are common enough to want 1 MiB; the brotli encoder or its level changes what it
allocates (the table is brotli 1's, of the `brotli` crate 9.1.3); no client that matters takes
Brotli without gzip or ranks Brotli above gzip, so the small Brotli scratch serves none and can
go, or such clients are shown common enough that its 180,727 bytes a thread should be measured
for them again; Debian's jemalloc changes its thread cache's default, how many objects a cache
keeps or when it trims, or drops `background_thread`; or an allocator Debian ships returns a
flood's memory with no settings.

Last checked: 2026-11-08, the floods and the page faults, images of `81f1f8ef` (but for the tuned
image in `results/alloc-faults` and `alloc-idle`, a build whose commit was not recorded);
2026-11-19, Debian's libjemalloc2 5.3.0 (package 5.3.0-3) in `debian:trixie-slim` on amd64, its
defaults printed by `MALLOC_CONF=stats_print:true`; 2026-11-23, the limit (the page faults, the
cycles, the floods, the bursts, the memory with eight CPUs and the idle CPU), card-market's image
of `bcf4aa073` on a DigitalOcean c-16 with a Xeon Platinum 8280, Linux 6.8.0-149, Docker 29.10.0,
perf 6.8.12, `wrk` 4.1.0, libjemalloc2 5.3.0 and `brotli` 9.1.3, with jemalloc 5.3.0's
`src/tcache.c` and the size classes in jemalloc's manual as they read that day; 2026-11-23, the
second declared run, card-market's image of `faba240cd` on three DigitalOcean c-16s (two with a
Xeon Platinum 8280, one with an 8358), with that kernel, Docker, perf and `wrk`, and the third on
the two with an 8280, the same image; 2026-12-09, the small-body scratch bound and the unchanged
path for larger bodies on `a59d0b1656` with `brotli` 9.1.3 and 9.1.5; 2026-12-12, which clients
get Brotli 1 and what gzip's path allocates, read in `compress.rs` at `c013c3c4f4` (not
measured); 2026-12-12, which clients the small Brotli scratch serves, read in `compress.rs` at
`ebbf6e5f98` (not measured); 2026-12-22, the image's settings against glibc's, card-market's
image of `928ec03291` on a DigitalOcean c-16 with a Xeon Platinum 8280, Linux 6.8.0-155, Docker
29.10.2, perf 6.8.12, `wrk` 4.1.0, libjemalloc2 5.3.0-3 and libc6 2.41-12+deb13u6.
