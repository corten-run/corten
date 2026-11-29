# Ordinary pilots and a balanced-phase look-back

These are the four base/base placement pilots discussed in
[#2337 A Brotli answer's cycles spread 4.6% across placements on two CPU models, so no change to that path can be read under the placement rule](https://github.com/corten-run/corten/issues/2337).
All read `9fb04bdfa95dd0371d2647e81774e7fb74f38a7e`, 100 placements of 8 recorded pairs each.
The sealed plan (SHA-256 `06ede30a05089f1d16acb39b594c2d9d4165f9fafef04ca5bf39c7d273df6ba5`)
lists the candidate too, but no pilot ran it. Both sides of each `gzbr` pilot served Brotli.
The sibling workload pilots used separately linked executables, so they do not isolate coding.

The four ordinary directories contain unchanged copies, each verified against the original
collection's SHA-256 list before copying. They include the plan and inputs, CPU and run receipts,
the original reports and schedules, all 400 placement records and counter CSVs, and both saved
response headers at each placement. Those four directories omit build and host logs, response
bodies, binaries and linker maps. They are receipts for the statistical look-back, not complete
run replays.

| Original pilot | CPU model | SHA-256 of original collection's hash list |
| --- | --- | --- |
| `gzbr-pilot` | Xeon Platinum 8280 | `34f7d0f5e83f973dbaf7b59fee379bcad35015607e221e0a0feae876209a5800` |
| `gzbr-pilot-2` | Xeon Platinum 8168 | `33d6c4d0205d06a0b44177b011394c1f595079889b3ba57ff2d1e77f51e2257f` |
| `zstd-pilot` | Xeon Platinum 8168 | `8c15d5cb123f728ae674314c4f0c524edbfa2a25c025e971e75ef17c659805b8` |
| `plain-pilot` | Xeon Platinum 8168 | `dad12cf84e513b76a3b4924c2b5a626c1ebf986ef6adb54d1ffe38c87f5e3686` |

Run `sha256sum -c files.sha256` here to check the copies. Run
`node replay.mjs <path-to-bench/placement>` using the kit that introduced `balancedPhase` to
verify the hashes and reproduce the table below with its CSV reader, statistic, phase diagnostic and
sizing models. Within each rotation the script zips the four phase cells in placement-index order,
discarding only the four unmatched pairs per pilot in this look-back, not in any run. It evaluates
both models at K = 50 as an illustration, not as an eligibility check. The four placements in a
retrospective block did not run together or under the new pad recipe. These figures size nothing,
record no spread and clear no refusal.

| Pilot | Coding | Placement SD | Phase predictor | Blocks | Block SD | K=50 normal failures | K=50 smoothed failures | Median placement seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gzbr-pilot | br | 4.61% | 90.94% | 24 | 1.11% | 329 | 6127 | 77 |
| gzbr-pilot-2 | br | 4.64% | 85.27% | 24 | 1.19% | 977 | 1940 | 77 |
| zstd-pilot | zstd | 1.94% | -13.99% | 24 | 1.17% | 822 | 1875 | 78 |
| plain-pilot | identity | 1.90% | -3.35% | 24 | 1.65% | 25269 | 8019 | 78 |

Model counts are out of 200,000 each. A negative predictor value means the ordered phase cell
predicts worse than ignoring phase. The placement spreads and durations are measured; the block
spreads are retrospectives of those measured turns, and failure counts are model estimates.

## The predeclared balanced-phase pilot

`gzbr-balanced-pilot` is the fresh A/A [declared before the run](https://github.com/corten-run/corten/issues/2337#issuecomment-7252636698)
with the kit at `ac9317bcf3cca735e83aeb8eb9e206ed31b20a46`. It ran
`9fb04bdfa95dd0371d2647e81774e7fb74f38a7e` against itself, a Brotli 1 response to `GET /private`
with `Accept-Encoding: gzip, br`, on a Xeon Platinum 8168 at R = 8. Run ID:
`4e471be2-f639-4787-b6e0-5eac02299275`. Plan SHA-256:
`3dbaf79d6725b5111f08a5043b9739c76f8be000d4748997bb336076ec763472`. Inputs list SHA-256:
`60981131ca4fc7fa4b221ebaca4d01c3cc85d53cbe22adeef812993ec8e2cc57`.

The [published reading](https://github.com/corten-run/corten/issues/2337#issuecomment-7259647953)
was 100 of 100 complete blocks. The cycles-per-request block medians had a standard deviation
of 0.75% (0.75% with labels swapped), versus 4.64% across ordinary placement medians in the
qualifying pilot. The balanced pilot was eligible and sized K = 16 blocks (64 placement pairs):
4,759 normal and 5,948 smoothed failures in 200,000 draws per model. K is a model estimate. This
was not a candidate comparison or a gated run, and its bounds decide nothing.

The additions to `files.sha256` cover unchanged copies of the declared plan and inputs, run and
CPU receipts, placement and counter records, saved response headers and verdicts, unpadded maps
and layout receipts needed for replay, the reports, and the status log. The balanced files were
checked against the collected archive (SHA-256
`db2de487acc03545c974d3f575d0d81e4638d0b612b077afa8f77ad2937ec262`). The `phase-from/`
subdirectory keeps the inputs and receipts the kit needs to replay `gzbr-pilot-2` for admission,
checked against that ordinary pilot's original collection manifest. No executables, build or
host logs, or response bodies are kept. The kit reads the original GET answer verdicts; it does
not replay their mask check.

From this directory, with `kit` set to the absolute path to `bench/placement` from the declared
commit, replay from a copy so `report.mjs` does not rewrite the saved JSON:

```sh
sha256sum -c files.sha256
scratch=$(mktemp -d)
cp -R gzbr-balanced-pilot "$scratch/results"
node "$kit/pilot.mjs" "$scratch/results"
node "$kit/report.mjs" "$scratch/results" --phase-from "$scratch/results/phase-from"
```

The report should print `Admission re-verified by this replay` for the ordinary pilot record
`82a8413c2de8cea7d1248b47970a03803386fb26e403cabe85608bf07364a87e`. Compare its reading with
[`log/report.md`](gzbr-balanced-pilot/log/report.md), the saved replay that also used `--phase-from`.
