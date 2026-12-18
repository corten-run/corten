# The gated run of json-size-per-thread

corten-run/corten#3428, "Keep each JSON type's size per worker thread, not in one shared atomic": the
plan in `../plan.json` (SHA-256 `386e83ad33e1e593ca0827b37bcaa42e465fe69f16fdd9a0f767ce0400a1deec`),
run once, by the kit in `bench/placement` at this tag's parent commit, on one DigitalOcean `c-8`
(Intel Xeon Platinum 8358, one thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else
on it. The three workloads ran one after another on that host, each in its own work directory, after
the plan, the host and its IDs were posted on the pull request. No login was made on the host from
the first build until every workload had ended.

| Workload | Outcome | Change, median of medians | Bound | A/A | Margin (+2%) |
| --- | --- | ---: | ---: | --- | --- |
| `rowstwo` | complete | +0.25% | +0.91% | resolved | pass |
| `rowsmixed` | verify-failed, no turn run | | | | no reading |
| `rowsone` | complete | -0.12% | +0.26% | resolved | pass |

`rowsmixed` stopped at verification before any turn: its route answers 10 to 100 rows, a different
count each answer, so two answers of one binary differ in their bodies, which the kit refuses
(`rowsmixed/verify.log`). The plan declared a workload the kit cannot read, so it has no reading.

## Files

1. `<workload>/`: each part's `results/` files as the kit wrote them (`report.md`, `report.json`, the
   host and build records, the schedule, `progress.log`, `verify.log`, the file digests in
   `sha256.txt`) and its `plan/` directory.
2. `guest/`: the run's own log (`host.log`), the host record taken before the first turn, `lscpu`,
   the counter check, the commits the checkout held, and each part's `plan.mjs` and `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left, per-turn records included. Those
   records are kept outside Git in one archive, `results.tgz`, SHA-256
   `e3e85e25808ea6c1f740cfdb700f54e450a6176f8a2933ca88d0b175e8912eb5`. The probe's source as
   built is `../probe` at this commit.
