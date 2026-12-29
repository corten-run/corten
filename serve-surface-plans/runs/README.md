# The runs of the plans in this folder

For [#3799 Let a Server take an App or its Router, with its switches, tunnels and stop](https://github.com/corten-run/corten/pull/3799). The plans were declared at `05010594cc`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. Nobody logged in between that and the run's end. Each host was deleted at its end.

Every run is complete: every placement was read with all its pairs, and no request failed. Every A/A resolved, so no declared retry ran.

| Workload | Placements | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | Base, cycles | Head, cycles | User cycles | Kernel cycles | User instructions | Host hours |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`router`](router/results/report.md) | 53 | -0.16% / +0.82%, resolved | -1.68% | -1.06% | -2.24% | meets +2% | 38,082 | 37,403 | -4.59% | -0.48% | -5.45% | 1.646 |
| [`routerpipe`](routerpipe/results/report.md) | 62 | +0.24% / +0.71%, resolved | -4.06% | -3.89% | -4.78% | meets +2% | 7,168 | 6,877 | -5.01% | -0.51% | -5.65% | 1.765 |
| [`app`](app/results/report.md) | 53 | +0.24% / +0.55%, resolved | -0.28% | +0.03% | -0.61% | meets +2% | 34,737 | 34,622 | -1.22% | +0.17% | +0.08% | 1.578 |
| [`apppipe`](apppipe/results/report.md) | 62 | +0.07% / +0.85%, resolved | -0.25% | +0.51% | -1.03% | meets +2% | 6,142 | 6,144 | -0.14% | +0.04% | +0.10% | 1.776 |
| [`layered`](layered/results/report.md) | 53 | +0.25% / +0.28%, resolved | +0.02% | +0.49% | -0.27% | meets +2% | 36,137 | 36,066 | +0.63% | +0.03% | +0.11% | 1.592 |
| [`tower`](tower/results/report.md) | 53 | +0.44% / +0.39%, resolved | +0.45% | +0.78% | -0.19% | meets +2% | 28,472 | 28,540 | +1.19% | -0.04% | +0.60% | 1.643 |
| [`multiworker`](multiworker/results/report.md) | 53 | +1.32% / +0.37%, resolved | +2.85% | +3.35% | +2.60% | misses +2% | 44,901 | 46,264 | +5.72% | +0.96% | +1.08% | 1.711 |
| [`live`](live/results/report.md) | 53 | +0.85% / +0.47%, resolved | +0.02% | +0.98% | -0.11% | meets +2% | 43,709 | 44,017 | +0.91% | -0.15% | +0.73% | 1.566 |

Cycles are user and kernel together, a request; "median" is the median of the placement medians, and the two cycle columns are medians of the placements' figures. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing.

Each folder has the kit's `results` without its per-turn records, link maps and answers, the guest's own log and host record in `guest`, the host's `lifecycle.json`, and in `archive.sha256` the digest of the whole archive as it was checked when it was copied off the host.
