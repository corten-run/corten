# The runs of the plans in this folder

For [#3587 Fold a long page before its tag's hash reads it](https://github.com/corten-run/corten/pull/3587). The plans were declared at `4a56d7e89417ad7f9ff54f54fedc75c4c3072d2c`, this commit's parent, before any host existed. Each workload ran once, on a fresh c-16 host of its own (16 dedicated vCPUs, Debian 13), whose IDs were posted on the pull request before its first turn. While it ran, a login read its progress a few times and once a minute its state. Each host was deleted once its results were copied and their digest checked.

Every run is complete: 53 placements, every one read with all its pairs. Every A/A resolved, so no declared retry ran.

| Workload | CPU | A/A bounds, both directions | Change: median | Upper bound | Lower bound | Reading | User cycles | Kernel cycles | User instructions |
| --- | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| [`page`](page/results/report.md) | Xeon Platinum 8280 | +0.60% / +0.74%, resolved | -4.00% | -3.68% | -4.60% | meets +2% | -5.10% | -0.07% | -5.84% |
| [`revalidated`](revalidated/results/report.md) | Xeon Platinum 8168 | +1.73% / +0.40%, resolved | -5.67% | -4.54% | -6.70% | meets +2% | -9.02% | -0.08% | -11.51% |
| [`text`](text/results/report.md) | Xeon Platinum 8168 | +0.68% / +0.24%, resolved | +0.10% | +0.32% | -0.16% | meets +2% | +0.22% | -0.02% | +0.22% |

Cycles are user and kernel together, a request, base `42292a84c1` against head `24694bf9e6`; the median is the median of the placement medians. A workload passes when its A/A resolves and the change's upper bound is under +2%. User and kernel cycles and instructions are diagnostics and decide nothing. The plans declare no reduction, so the falls on `page` and `revalidated` are what the runs read and not a claimed win.

Each folder has the kit's `results` without its per-turn records, link maps and answers, and the guest's own log and host record in `guest`. The per-turn records are in [an archive outside Git](https://github.com/corten-run/corten-evidence/releases/download/page-tag-reading-2026-12-31/page-tag-reading-2026-12-31.tar.gz), SHA-256 `041520d8dfb55ee7e9b38e1625cb389ed741b561d69b1c332e280f14388fcaa2`. Set-up logs were left out of both.
