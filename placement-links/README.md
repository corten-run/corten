# Shuffled link order: the five runs and the 12-seed relink

Evidence for design Choice 72's shuffled classes (`docs/design.md#choice-placement-runs`). This
commit's parent is the placement kit the five runs were made with (`eddf416f6a`); replay a run
from this commit with `node bench/placement/report.mjs placement-links/runs/<run>`. A later kit
gives the shuffled classes another K and refuses these runs by it.

## runs/

Each directory is the `results/` of one run's archive, unchanged, every run on its own fresh
c-16 (rustc 1.100.1 and its LLD, Debian 13, Linux 6.12.117), base `5d34fe2454` throughout:

| Directory | Head | Plan | Class, K | CPU |
| --- | --- | --- | --- | --- |
| `spin90` | `64bb5a0221`, a 90-step spin on every planned read | `links-control-spin90` | `ordinary-shuffled`, 51 | Xeon Platinum 8168 |
| `spin165` | `cae8d1b314`, 165 steps | `links-control-spin165` | `ordinary-shuffled`, 51 | Xeon Platinum 8168 |
| `spin275` | `c777ad8b14`, 275 steps | `links-control-spin275` | `ordinary-shuffled`, 51 | Xeon Platinum 8358 |
| `pair-shuffled` | `cd869d77e3`, #3360's pair | `links-demo-3360` | `pipeline-shuffled`, 60 | Xeon Platinum 8168 |
| `pair-pads` | `cd869d77e3`, the same pair and host | `links-demo-3360-pads` | `pipeline`, 33 | Xeon Platinum 8168 |

The three spin commits are base with a fixed spin of dependent multiply-rotate steps, made for
these controls and not merged; each is kept by its own `evidence/` tag, as is `cd869d77e3`.

## relink/

The diagnostic relink of #3360's `pipelined` pair on one c-16-intel host on 2026-12-16 that
Choice 72's link-order spread comes from.

1. `rowsAll.txt`: every row the session recorded, one counter a line: the turn's tag, the binary,
   the event, its count per request and the share of the turn it ran. The 12 seeds are the
   groups `G11` to `G16` and `G21` to `G26`, three alternated pairs each, base and head relinked
   with the group's seed (`base-s<seed>`, `head-s<seed>`). The other groups are diagnostics of
   the same session (the pair as built, and variants without copies or with the start-up code
   kept) that Choice 72 does not cite.
2. `gseeds.mjs`: `node gseeds.mjs rowsAll.txt` prints each seed's three changes and median, and
   each side's per-seed spread (1.76% base, 1.50% head).
3. `shuf.sh`: captures a binary's final link and lays it again with LLD's
   `--shuffle-sections=.text*=<seed>`. That pattern also takes the plain `.text` section, which
   the kit's `.text.*` leaves in place.
4. `dx.sh`: builds the binaries and records each turn's row (`turn`, `rounds`).

Before publishing, every text file here was searched for host names, network addresses and
local paths; none was found and nothing was changed. `.gitattributes` keeps every file byte for
byte (the raw headers end their lines with CRLF). Paths under `/root/` are the guests'.
