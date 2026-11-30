# The 16-answer limit between HTTP/1.1 flushes

These plans read cycles for [#2387 Hold Corten's own HTTP/1.1 connection to 16 answers between flushes, so handlers cannot run far ahead of a client that reads nothing](https://github.com/corten-run/corten/pull/2387).
The switch was on in both builds. The measured head is the parent of this evidence commit.

| Plan | Base and head | Declaration and reading | CPU model and kernel (`results/host-id.txt`) |
| --- | --- | --- | --- |
| `own-http1-ahead` | `dfc2ea497a032de1af6b994f6e830e4d677376e9` / `91d438cabd0ddf846c4257a2c01bfcb6390caacb` | [Declared](https://github.com/corten-run/corten/pull/2387#issuecomment-7252566930), [as read](https://github.com/corten-run/corten/pull/2387#issuecomment-7263976871) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |
| `own-http1-ahead-2` | The same base and head, `page` alone | [Declared](https://github.com/corten-run/corten/pull/2387#issuecomment-7263977310), [as read](https://github.com/corten-run/corten/pull/2387#issuecomment-7268879331) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |

Both plans use bodyless requests. They do not read the switch off, hyper handoff, bodies,
browser headers, compressed variants, other pipeline depths, clients that do not read,
memory, latency, throughput or another CPU model.

## How the plans read

Changes are measured user-plus-kernel cycles a request, median of placement medians with
nominal one-sided 95% order-statistic bounds across placements. The A/A columns give the
measured upper bounds; both must be below +1% to resolve A/A for the margin. Gated K is the
number of placements read. `deep` and `shallow` write 16 and four `GET /pipeline` requests
together, respectively. `get` and `page` send one staged request at a time.

| Plan | Workload | Pilot K and eligibility | Gated K | A/A upper, as recorded / swapped | Change median (lower to upper) | Reading |
| --- | --- | --- | ---: | --- | --- | --- |
| `own-http1-ahead` | [`deep`](own-http1-ahead/run/deep-gated/results/report.md) | 100, eligible | 69 | +0.52% / +0.21% | -0.80% (-0.97% to -0.47%) | meets +1% |
| `own-http1-ahead` | [`shallow`](own-http1-ahead/run/shallow-gated/results/report.md) | 100, eligible | 28 | +0.55% / +0.57% | +0.25% (-0.30% to +0.58%) | meets +1% |
| `own-http1-ahead` | [`get`](own-http1-ahead/run/get-gated/results/report.md) | 100, eligible | 30 | +0.05% / +0.64% | +0.12% (-0.26% to +0.44%) | meets +1% |
| `own-http1-ahead` | [`page`](own-http1-ahead/log/page-pilot.pilot.out) | 100, not eligible | none | none | none | unread |
| `own-http1-ahead-2` | [`page`](own-http1-ahead-2/run/page-gated/results/report.md) | 150, eligible | 28 | +0.73% / +0.32% | -0.06% (-0.39% to +0.62%) | meets +1% |

The first `page` pilot was not eligible: its measured interval, +0.07% to +0.33%, did not
hold zero. Its other checks passed. The pilot compared the base with itself and read nothing
about the change. The second plan, declared before its turns, read the same workload with
a larger pilot and a new seed. All four workloads now meet +1%; neither plan declared a
reduction. No recorded turn had a failed request, every counter ran 100% of its turn, and
no part was run again.

## Deviations

For the first plan the launching session stayed logged in for 420 s. The launcher waited for
it to end before the first part; no turn overlapped it. The second plan reports no known
deviations: the launcher waited 310 s before the pilot for the launching session to end,
and no turn overlapped it. During the runs only single connection attempts to the end-of-run
port were made.

## What is here

Each plan directory holds the collected archive as the kit left it, subject to the omissions
listed below. `plan.json` is the declared plan. `log/` holds the pilot outputs, gated reports,
build and plan logs and status. `run/` holds the `<workload>-pilot` and `<workload>-gated`
parts: each part's `results/` includes its schedules, sealed inputs, per-pair figures, answers,
layout and build receipts, and other records collected with it. The first plan's ineligible
`page` pilot has no gated part.

| Plan | SHA-256 of `plan.json` | SHA-256 of collected archive |
| --- | --- | --- |
| `own-http1-ahead` | `c21a7bec2e21fa0df613e6dc605657e3823d10c296721a1c04a534923c4850d2` | `8ef1a3d4f938e6dced5b726c965bf46413fb68301ddfeb9dbb7cc56aa351f206` |
| `own-http1-ahead-2` | `1cfbf9f90e45a280e8b72d99206ad941c36f3d2ea2612cd3c4ecc76312e34a2f` | `25f63a3a53287353d0262b18c94095bc68848fc7779b41e8947cb4fdf28d54f7` |

`files.sha256` gives the SHA-256 of every kept record, taken from the verified archives; it
excludes itself, `omitted.tsv`, `.gitattributes` and this page. Run `sha256sum -c files.sha256`
from this directory to check the copies. `.gitattributes` keeps their original line endings.

## What is left out

No files were omitted; `omitted.tsv` is empty. Loopback and unspecified addresses in the
kit's records are kept. No kept record was edited.

## How to read a part again

Use the placement kit at `91d438cabd0ddf846c4257a2c01bfcb6390caacb` for both plans. From
that checkout, run `node bench/placement/report.mjs <a part's results>` on a copy of the
part's `results/`. It prints the part's page again and writes `report.json` in the copy.
