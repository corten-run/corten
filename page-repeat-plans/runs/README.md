# The runs of the plans in this folder

For [#3836 Send a page that comes out the same again with the bytes it was compressed to](https://github.com/corten-run/corten/pull/3836). The plans were declared at `4bd118bbeb78beab088e659ea588d2d6b65e9a26`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. Nobody logged in between that and the run's end. Each host was deleted at its end.

Every run is complete: every placement was read with all its pairs, and no request failed. Every A/A resolved, so no declared retry ran.

| Workload | Placements | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | Base, cycles | Head, cycles | User cycles | Kernel cycles | User instructions | Host hours |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [`same`](same/results/report.md) | 53 | +0.43% / +1.11%, resolved | -39.93% | -39.57% | -40.23% | meets +2% | 120,071 | 72,114 | -51.11% | -5.71% | -52.66% | 1.564 |
| [`twice`](twice/results/report.md) | 53 | +0.51% / +0.16%, resolved | +1.52% | +2.09% | +1.19% | misses +2% | 120,358 | 122,771 | +1.85% | +0.67% | +0.33% | 1.575 |
| [`revalidated`](revalidated/results/report.md) | 53 | +1.49% / +0.33%, resolved | -0.75% | +0.26% | -1.20% | meets +2% | 66,986 | 66,892 | -1.04% | +0.06% | +0.11% | 1.559 |
| [`short`](short/results/report.md) | 53 | +0.29% / +0.49%, resolved | +0.04% | +0.22% | -0.29% | meets +2% | 33,847 | 33,917 | -0.06% | +0.04% | +0.06% | 1.571 |

`twice` misses its margin: the change's upper bound is +2.09% against +2%, with its A/A resolved. `same` also establishes the reduction of at least 10% its plan declares.

Cycles are user and kernel together, a request; "median" is the median of the placement medians, and the two cycle columns are medians of the placements' figures. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing.

Each folder has the kit's `results` without its per-turn records, link maps and answers, the guest's own log and host record in `guest`, the host's `lifecycle.json`, and in `archive.sha256` the digest of the whole archive as it was checked when it was copied off the host.
