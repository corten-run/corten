# Placement noise at two turn shapes

Main at `c9f3d7c90e9d97751eb13f56a6bc09785ce618c2`, the parent of this evidence commit,
was read against itself on the switch-on `get` workload on 2026-12-01. The host had eight
CPUs, an Intel Xeon Platinum 8168 and kernel `6.12.117+deb13-amd64`. Each block read
K = 30 placements from the same 30 pad pairs, with a fresh server every turn. The order
was `normal-a`, `fast-a`, `fast-b`, `normal-b`. The first launch stopped at its budget guard
after `fast-a`; the second completed the two remaining blocks. No block was retried.

## How the blocks read

| Block | Turn seconds | Pairs per placement | Measured SD of placement medians | Measured host seconds per placement | Including block overhead |
| --- | ---: | ---: | ---: | ---: | ---: |
| `normal-a` | 3 | 8 | 1.377% | 77.13 | 85.43 |
| `fast-a` | 1 | 4 | 2.146% | 23.47 | 40.17 |
| `fast-b` | 1 | 4 | 1.965% | 23.40 | 36.27 |
| `normal-b` | 3 | 8 | 1.384% | 77.23 | 86.37 |

With block overhead included, the estimated fast-to-normal spread ratio at equal host time
was 0.99 (bootstrap 95% interval [0.77, 1.27], holding observed costs fixed). All four blocks
were eligible: no lag-1 autocorrelation or run-order trend was detected, and zero lay within
each block's central order statistics. The placement-median SD of user instructions per
request was at most 0.004%. With the cross term split equally, 56.961% to 62.035% of the
within-pair cycle variance was assigned to the user side.

The shorter shape did not show a saving at equal host time once overhead was counted. On
2026-12-01 the maintainer kept three-second turns and eight pairs per placement. This
base-against-base reading does not size or decide a gated run.

## What is here

The four plan files, [full reading](read-noise.out), [reader](read-noise.mjs), launch records
and `run/` retain the collected archive as the run left it, subject to the omissions below.
`run/` holds the plan and build logs and each block's results, including the schedule,
sealed input list, per-pair figures, answers, layout and build receipts, and saved report.
The separately supplied plans, reading and reader matched the archived copies byte for byte.

| Block or archive | SHA-256 |
| --- | --- |
| `normal-a.json` | `79b049dbc9ae64eb7ad98d1d6f5f9794c26850cf0386299a311e3da2802759d7` |
| `fast-a.json` | `504413c8ee1b6099b82cddb5294b92faffef02da40d325dec9b5a57d38676021` |
| `fast-b.json` | `68c5db5c0b0dfedfa576df610edc8945f77426b82a5071bb25e6e81dab9161c8` |
| `normal-b.json` | `c52329222c1f374aef65f363bb4a58d4480515f63d87c67a1417cb94f220e12a` |
| `noise-evidence.tgz` | `66ed504636cb07f097bcc36368d2ccd38cd6f3f2f2a52789b714787617554d2f` |

`files.sha256` gives the SHA-256 of every kept record, taken from the verified archive; it
excludes itself, `omitted.tsv`, `.gitattributes` and this page. Run `sha256sum -c files.sha256`
from this directory to check the copies. `.gitattributes` keeps their original line endings.

## What is left out

`omitted.tsv` lists the build-input captures left out by path, byte count, SHA-256 and reason.
The archive packing exclusions are listed by class: those files were not present to count
or hash. Loopback addresses and the run and build paths under `/root/` are kept. No kept
record was edited.
