# The runs of the plans in this folder

For [#3797 Let a relay leave the cross-site write check to the server behind it](https://github.com/corten-run/corten/pull/3797). The plans were declared at `f2021c2050`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. Nobody logged in between that and the run's end. Each host was deleted at its end.

Every run is complete: every placement was read with all its pairs, and no request failed. Every A/A resolved, so no declared retry ran.

| Workload | Placements | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | Base, cycles | Head, cycles | User cycles | Kernel cycles | User instructions | Host hours |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`relayleft`](relayleft/results/report.md) | 53 | +1.01% / -0.07%, resolved | +3.61% | +4.39% | +3.04% | misses +2% | 40,250 | 41,771 | +8.51% | +0.85% | +5.83% | 1.601 |

Cycles are user and kernel together, a request; "median" is the median of the placement medians, and the two cycle columns are medians of the placements' figures. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing.

Each folder has the kit's `results` without its per-turn records, link maps and answers, the guest's own log and host record in `guest`, the host's `lifecycle.json`, and in `archive.sha256` the digest of the whole archive as it was checked when it was copied off the host.
