# The runs of the plans in this folder

For [#3821 Switch protocols for a tower service on a Server](https://github.com/corten-run/corten/pull/3821). The plans were declared at `8ceb00111199af9abbd22e500699c08134c0df80`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. Nobody logged in between that and the run's end. Each host was deleted at its end.

Every run is complete: every placement was read with all its pairs, and no request failed. Every A/A resolved, so no declared retry ran.

| Workload | Placements | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | Base, cycles | Head, cycles | User cycles | Kernel cycles | User instructions | Host hours |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`tower`](tower/results/report.md) | 53 | +0.96% / +0.34%, resolved | -0.44% | +0.06% | -1.10% | meets +2% | 27,986 | 27,905 | -2.21% | -0.06% | -1.75% | 1.631 |
| [`offer`](offer/results/report.md) | 53 | +0.33% / +0.33%, resolved | +4.27% | +4.69% | +3.90% | misses +2% | 28,326 | 29,535 | +17.05% | +1.31% | +18.01% | 1.582 |

Cycles are user and kernel together, a request; "median" is the median of the placement medians, and the two cycle columns are medians of the placements' figures. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing.

Each folder has the kit's `results` without its per-turn records, link maps and answers, the guest's own log and host record in `guest`, the host's `lifecycle.json`, and in `archive.sha256` the digest of the whole archive as it was checked when it was copied off the host.
