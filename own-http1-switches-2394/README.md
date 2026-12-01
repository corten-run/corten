# Protocol switches on Corten's own HTTP/1.1 connection

These plans read cycles for [#2394 Switch protocols on Corten's own HTTP/1.1 connection (App::own_http1)](https://github.com/corten-run/corten/pull/2394).
The switch was on in both builds for `on-get`, `on-post` and `on-pipeline`, and off
in both builds for the first run's `off-get` control. These workloads read the cost
of ordinary HTTP/1.1 requests around the changed loop, not the cost of switching protocols.

| Run | Base and head | Declaration and reading | CPU model and kernel (`results/host-id.txt`) |
| --- | --- | --- | --- |
| `first-run` | `c9f3d7c90e9d97751eb13f56a6bc09785ce618c2` / `66beb9449504e50e162f98877abde9861d32a6d5` | [Declared, switch on](https://github.com/corten-run/corten/pull/2394#issuecomment-7277896049), [declared, switch off](https://github.com/corten-run/corten/pull/2394#issuecomment-7277896899), [as read](https://github.com/corten-run/corten/pull/2394#issuecomment-7302642679) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |
| `rerun` | `c9f3d7c90e9d97751eb13f56a6bc09785ce618c2` / `f370cc06f15f77453bd71af60b3951e6b61b2fba` | [Declared](https://github.com/corten-run/corten/pull/2394#issuecomment-7302643486), [correction](https://github.com/corten-run/corten/pull/2394#issuecomment-7302724116), [as read](https://github.com/corten-run/corten/pull/2394#issuecomment-7313622969) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |

The rerun head is the parent of this evidence commit. The first measured head is its ancestor.
The rerun carried the first run's declared placement counts into the switch-on workloads.

## How the plans read

Changes are measured user-plus-kernel cycles a request, median of placement medians with
nominal one-sided 95% order-statistic bounds across placements. The A/A columns give the
measured upper bounds; both must be below +1% to resolve A/A for the margin. Gated K is the
number of placements read. `get` is a staged bodyless GET; `post` is a staged POST with a
two-byte fixed-length body; `pipeline` is 16 bodyless GETs written together.

| Run | Workload | Gated K | A/A upper, as recorded / swapped | Change median (lower to upper) | Reading |
| --- | --- | ---: | --- | --- | --- |
| `first-run` | [`on-get`](first-run/run/on/get-gated/results/report.md) | 51 | +0.68% / -0.08% | +0.38% (-0.30% to +0.71%) | meets +1% |
| `first-run` | [`on-post`](first-run/run/on/post-gated/results/report.md) | 49 | +0.20% / +0.49% | +0.40% (+0.17% to +0.81%) | meets +1% |
| `first-run` | [`on-pipeline`](first-run/run/on/pipeline-gated/results/report.md) | 42 | +0.14% / +0.64% | +1.55% (+0.90% to +1.98%) | misses +1% |
| `first-run` | [`off-get`](first-run/run/off/get-gated/results/report.md) | 44 | +0.34% / +0.61% | -0.36% (-0.47% to +0.14%) | meets +1% |
| `rerun` | [`pipeline`](rerun/run/on/pipeline-gated/results/report.md) | 42 | +0.53% / +0.19% | +1.20% (+0.76% to +1.69%) | misses +1% |
| `rerun` | [`get`](rerun/run/on/get-gated/results/report.md) | 51 | +0.48% / +0.09% | +0.31% (+0.09% to +0.76%) | meets +1% |
| `rerun` | [`post`](rerun/run/on/post-gated/results/report.md) | 49 | +0.45% / +0.19% | -0.07% (-0.49% to +0.25%) | meets +1% |

See the [pipeline cause](https://github.com/corten-run/corten/pull/2394#issuecomment-7311668609)
and the maintainer's [acceptance of the miss](https://github.com/corten-run/corten/pull/2394#issuecomment-7311858452).

## Deviations

`rerun/aborted-1/` holds the first rerun attempt, stopped by a host fault before any turn
was read, as recorded in the correction. It does not contribute to the figures above.
[`rerun/launch-checks.txt`](rerun/launch-checks.txt) lists the host's timers as the declaration says.

## What is here

Each run directory holds the collected archive as the kit left it, subject to the omissions
listed below. `log/` holds status and plan and build logs. `run/` holds the workload parts:
each completed part's `results/` includes its schedule, sealed input list, per-pair figures,
answers, layout and build receipts, and the saved report.

| Run or plan | SHA-256 of `plan.json` | SHA-256 of collected archive |
| --- | --- | --- |
| `first-run`, switch on | `d4c214f3083173ec426347c232fd613ca1ed97904983021325133fc4ba02f59a` | `0690b7e262b02de49293cd353bd1cf4069c452f2aee093b5921f2c8c77505dba` |
| `first-run`, switch off | `f5c4b8fef2f80276be160a60145144fb0877921862c93906b4450e3eb8224ef4` | same first-run archive |
| `rerun` | `89a8d5685224d88f8e4ca9ff00bd3b252340681ccf7bee4259200346edc5e370` | `5031b5e50def8e907dfc503ee3dc5d374c0002265c54c50c6c85893a8e369f23` |

`files.sha256` gives the SHA-256 of every kept record, taken from the verified archives; it
excludes itself, `omitted.tsv`, `.gitattributes` and this page. Run `sha256sum -c files.sha256`
from this directory to check the copies. `.gitattributes` keeps their original line endings.

## What is left out

`omitted.tsv` lists build-input captures and compiler outputs left out of this tag by path,
byte count, SHA-256 and reason. The archive packing exclusions are listed by class: those
files were not present to count or hash. Loopback and unspecified addresses and `/root/`
paths in the kit's records are kept. No kept record was edited.

## How to read a part again

Use the placement kit at `c9f3d7c90e9d97751eb13f56a6bc09785ce618c2`. Its report does not read
build-input captures or compiler objects. The archives were already packed without `*/probe`,
including the sealed probe inputs: restore those exact inputs to a copy of a part's `results/`
using its `plan/inputs.sha256` before running `node bench/placement/report.mjs <a part's results>`.
The saved reports are linked above and can be read without restoring anything.
