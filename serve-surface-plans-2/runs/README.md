# The runs of the plans in this folder

For [#3799 Let a Server take an App or its Router, with its switches, tunnels and stop](https://github.com/corten-run/corten/pull/3799). The plans were declared at `00ea4daf76`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. Nobody logged in between that and the run's end. Each host was deleted at its end.

Every run is complete: every placement was read with all its pairs, and no request failed. Every A/A resolved, so no declared retry ran.

| Workload | Placements | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | Base, cycles | Head, cycles | User cycles | Kernel cycles | User instructions | Host hours |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`multiworker`](multiworker/results/report.md) | 53 | +0.00% / +0.76%, resolved | +0.81% | +1.29% | +0.26% | meets +2% | 44,901 | 45,182 | +1.16% | +0.53% | +1.06% | 1.699 |
| [`live`](live/results/report.md) | 53 | +0.58% / +0.22%, resolved | +0.81% | +1.39% | +0.35% | meets +2% | 43,547 | 43,915 | +1.70% | +0.38% | +0.76% | 1.567 |

Cycles are user and kernel together, a request; "median" is the median of the placement medians, and the two cycle columns are medians of the placements' figures. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing.

Each folder has the kit's `results` without its per-turn records, link maps and answers, the guest's own log and host record in `guest`, the host's `lifecycle.json`, and in `archive.sha256` the digest of the whole archive as it was checked when it was copied off the host.
