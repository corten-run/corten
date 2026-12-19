# The gated run of the cpu-headers placement plan 2

corten-run/corten#3447's placement plan 2 (tag `evidence/cpu-headers-plans-2`, `plan.json` SHA-256
`1f62199d5d1e839d7c0d85b17a264e4391a116c405da915437bce596be844459`), run once by the kit in
`bench/placement` at the pull request's head `1dc8d812aa`. Base `5c80bf6485`, head `1dc8d812aa`.
Each workload ran on a fresh DigitalOcean `c-8` of its own (8 CPUs, one thread a core, Debian 13,
kernel 6.12.121) with nothing else on it and no login from the first build to the end, its change
and its A/A on that host.

| Workload | Host CPU | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | --- | ---: | ---: | ---: | --- |
| `mixed` | Xeon Platinum 8280 | complete | change 62 of 62, A/A 62 of 62 | +3.58% | +4.08% | +0.59%, +0.12% | misses +2% |
| `unstaged` | Xeon Platinum 8168 | complete | change 53 of 53, A/A 53 of 53 | +0.13% | +0.49% | +0.63%, +0.07% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes" for both. Neither predeclared retry applies,
because each is run only when its A/A is not resolved.

Context, not a reading:

1. `mixed`: the change's user instructions a request are +3.22% in every placement (lowest and
   highest +3.22%), its user cycles +5.61% (bound +6.29%), its kernel cycles +1.79% (bound
   +2.34%) and its user L1 instruction-cache misses +6.92% (bound +8.15%). The change's lower
   bound, +3.22%, is above zero.
2. `unstaged`: the change's user instructions a request are +0.23% (placements +0.16% to +0.28%),
   its user cycles +0.66% (bound +2.01%) and its kernel cycles -0.19% (bound +0.01%).

## Files

1. `mixed/` and `unstaged/`: each part's `results/` files as the kit wrote them, with its `plan/`
   directory.
2. `mixed-guest/` and `unstaged-guest/`: each run's own log, the host record taken before the
   first turn, `lscpu`, the sibling list, the counter check, the commits the checkout held, and
   the `plan.mjs`, `build.sh` and `run.sh` output.
3. `mixed-archive-SHA256SUMS` and `unstaged-archive-SHA256SUMS`: the SHA-256 of every file each run
   left. The per-turn records are kept outside Git in one archive a run, `results.tgz`: `mixed`
   SHA-256 `e8f4a19e19c7efaadab70459e64422e80a04a75d56a881ef0ddf8cd5422544a4`, `unstaged`
   SHA-256 `f975ecba583376f94913de822066b2709f2e64ee63a986ab0a829389dd338386`.
