# The gated run of the cpu-headers placement plan 3

corten-run/corten#3447's placement plan 3 (tag `evidence/cpu-headers-plans-3`, `plan.json` SHA-256
`72dfcfdec1da78bedb8e3813f51d657fcb617ac6d668706e92d35db2527e6649`), run once by the kit in
`bench/placement` at the reworked code `aaa1d76b1a`, in which a connection that fills a head it
held holds no head again. Base `5c80bf6485`, head `aaa1d76b1a`. Each workload ran on a fresh
DigitalOcean `c-8` of its own (8 CPUs, one thread a core, Debian 13, kernel 6.12.121) with nothing
else on it and no login from the first build to the end, its change and its A/A on that host.

| Workload | Host CPU | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | --- | ---: | ---: | ---: | --- |
| `mixed` | Xeon Platinum 8358 | complete | change 62 of 62, A/A 62 of 62 | +0.46% | +0.73% | +0.66%, -0.13% | meets +2% |
| `unstaged` | Xeon Platinum 8168 | complete | change 53 of 53, A/A 53 of 53 | +0.33% | +0.91% | +0.79%, +0.05% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved, so neither predeclared
retry applies. The kit's A/A pilot diagnostics (not a second gate) read "eligible: yes" for
`unstaged` and "eligible: no" for `mixed`, whose A/A as recorded put zero below its 25th to 38th
sorted medians (+0.13% to +0.66%).

Context, not a reading:

1. `mixed`: the change's user instructions a request +0.33% (placements +0.32% to +0.33%), its
   user cycles +0.62% (bound +1.47%), its kernel cycles +0.24% (bound +0.52%) and its user L1
   instruction-cache misses +0.63% (bound +1.15%). Plan 2 read the same workload at
   `1dc8d812aa`, before the rework, at +3.58% (bound +4.08%), user instructions +3.22%.
2. `unstaged`: the change's user instructions a request +0.27% (placements +0.25% to +0.33%), its
   user cycles +1.10% (bound +2.59%) and its kernel cycles -0.04% (bound +0.58%).

## Files

1. `mixed/` and `unstaged/`: each part's `results/` files as the kit wrote them, with its `plan/`
   directory.
2. `mixed-guest/` and `unstaged-guest/`: each run's own log, the host record taken before the
   first turn, `lscpu`, the sibling list, the counter check, the commits the checkout held, and
   the `plan.mjs`, `build.sh` and `run.sh` output.
3. `mixed-archive-SHA256SUMS` and `unstaged-archive-SHA256SUMS`: the SHA-256 of every file each run
   left. The per-turn records are kept outside Git in one archive a run, `results.tgz`: `mixed`
   SHA-256 `3c9cf4b27abe3fbde2186666880a3dca133e469b41f65948ad2bc0cadfd9dbdc`, `unstaged`
   SHA-256 `5180296d7d1b23b14c71f68206f4bbce36059754501711c504103aca58b32533`.
