# The gated run of json-size-value-2

corten-run/corten#3429's amended plan, `../plan.json` (SHA-256
`5d468a368332bc009bd88e82c0388d4db542f8b93f45a9c6a09913a2aea3e6e6`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8358, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from go to
the end. The two workloads ran one after another in 2.9 hours.

| Workload | Outcome | Change, median of medians | Bound | Lower bound | A/A | Margin (+2%) |
| --- | --- | ---: | ---: | ---: | --- | --- |
| `valueone` | complete | -2.98% | -2.14% | -3.63% | resolved | pass |
| `valuemix` | complete | -2.90% | -2.41% | -3.84% | resolved | pass |

Cycles a request, user and kernel, head against base, K = 53 each. The plan declares no reduction,
so no CPU-cost win is read.

Before go, on the same host, `pre-checks/` holds the kit's verification of `rowsmix` and `valuemix`
from dry-run builds (no turn), and a check outside the kit: each side's unpadded binary started on
one worker, its first 300 answers to the mix route on one connection hashed. Base and head gave the
same bytes for each route (`host.log`'s `SEQ` lines; `*-seq.counts` lists each answer's row count).
The answers themselves are in the archive below.

## Files

1. `valueone/`, `valuemix/`: each part's `results/` files as the kit wrote them and its `plan/`
   directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the counter
   check, the commits the checkout held, and each part's `plan.mjs` and `run.sh` output.
3. `pre-checks/`: the checks before go.
4. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records and the
   hashed answers are kept outside Git in one archive, `results.tgz`, SHA-256
   `07b788710c111a0c36ccdd4147dea0cbf9e242cc1326c0137a193d4ad0edeec1`.
