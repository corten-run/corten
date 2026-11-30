# Own HTTP/1.1 on against off, and browser request header names

The two on-against-off plans read the cycles condition in [Choice 78](https://github.com/corten-run/corten/blob/main/docs/design.md#choice-own-http1) for
[#2361 Retire hyper: serve HTTP/1.1 on Corten's own connection alone, in stages](https://github.com/corten-run/corten/issues/2361).
The header-names plan is a separate comparison with the switch on at both revisions. It is
evidence for [#2233 Take the header names a browser usually sends by their bytes on Corten's own HTTP/1.1 connection](https://github.com/corten-run/corten/pull/2233),
not a gate on that change.

| Plan | Base and head | Declaration and reading | CPU model and kernel (`results/host-id.txt`) |
| --- | --- | --- | --- |
| `own-http1-on-browser` | `34701528250c6f72051926218bfeaffadf218bd1` (off) / `9373ed7e7dec088e555064ae61f2df40cc23af95` (on) | [Declared](https://github.com/corten-run/corten/issues/2361#issuecomment-7255138048), [as read](https://github.com/corten-run/corten/issues/2361#issuecomment-7262046928) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |
| `own-http1-on-browser-2` | The same base and head, `getbrowser` alone | [Declared](https://github.com/corten-run/corten/issues/2361#issuecomment-7262071003), [as read](https://github.com/corten-run/corten/issues/2361#issuecomment-7266474893) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |
| `own-http1-head-names` | `371e7aea5c0c88ba67ad1073750ad462671ade76` / `24af1bcbf59a620351b5ced69b33c4f719f5612f` (on in both) | [Declared](https://github.com/corten-run/corten/pull/2233#issuecomment-7253668477), [as read](https://github.com/corten-run/corten/pull/2233#issuecomment-7265567314) | Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |

The head of the first two plans changes only the default for the measurement. It is the parent
of this evidence commit, not a decision to change the default. Both comparisons use bodyless
requests with one outstanding at a time per connection, over loopback. They do not measure
latency, throughput, memory, TLS, pipelining or what another CPU model would read on the same
comparison.

## How the plans read

Changes are measured user-plus-kernel cycles a request, median of placement medians with the
nominal one-sided 95% order-statistic bounds across placements. Each A/A column gives the
measured upper bound; both must be below +1% to resolve the A/A for the margin. Gated K is the
number of placements read. `pagebrowser` is the staged page with a zstd answer, `getbrowser` is
the staged API `GET` with the same browser lines, and `get` is the bare API `GET`.

| Plan | Workload | Pilot K and eligibility | Gated K | A/A upper, as recorded / swapped | Change median (lower to upper) | Reading |
| --- | --- | --- | ---: | --- | --- | --- |
| `own-http1-on-browser` | [`getbrowser`](own-http1-on-browser/log/getbrowser-pilot.pilot.out) | 100, not eligible | none | none | none | unread |
| `own-http1-on-browser` | [`pagebrowser`](own-http1-on-browser/run/pagebrowser-gated/results/report.md) | 100, eligible | 13 | +0.12% / +0.70% | -4.02% (-4.16% to -3.50%) | meets +1%; no reduction declared |
| `own-http1-on-browser` | [`get`](own-http1-on-browser/run/get-gated/results/report.md) | 100, eligible | 26 | +0.84% / +0.20% | -8.05% (-8.34% to -7.69%) | meets +1%; 3% reduction established |
| `own-http1-on-browser-2` | [`getbrowser`](own-http1-on-browser-2/run/getbrowser-gated/results/report.md) | 150, eligible | 35 | +0.08% / +0.73% | -7.43% (-8.13% to -7.15%) | meets +1%; 2% reduction established |
| `own-http1-head-names` | [`getbrowser`](own-http1-head-names/run/getbrowser-gated/results/report.md) | 100, eligible | 93 | +0.21% / +0.43% | -2.45% (-2.91% to -2.17%) | meets +1%; 2% reduction established |
| `own-http1-head-names` | [`pagebrowser`](own-http1-head-names/run/pagebrowser-gated/results/report.md) | 100, eligible | 33 | +0.64% / +0.26% | -0.80% (-1.02% to -0.39%) | meets +1%; no reduction declared |
| `own-http1-head-names` | [`get`](own-http1-head-names/run/get-gated/results/report.md) | 100, eligible | 53 | +0.35% / +0.68% | -0.75% (-1.16% to -0.14%) | meets +1%; no reduction declared |

The first `getbrowser` pilot was not eligible: measured lag-1 autocorrelation r1 was -0.22
with p = 0.028. The run-order and zero-inside checks passed. The pilot compares the base with
itself, so it reads nothing about the change. The second plan, declared before its turns,
read `getbrowser` with a larger pilot and a new seed. No recorded turn in the gated parts had
a failed request and every counter ran 100% of its turn.

## Deviations

The two on-against-off readings report none known. The launcher waited 350 s before the
first plan's first part and 310 s before the second plan's pilot for the launching session to
end; no turn overlapped it. During the runs only single connection attempts to the
end-of-run port were made.

The header-names declaration said the gated K, pad lists and ranks would be published before
gated turns. The kit fixed and sealed them from each pilot before gated turns, but they were
not posted first. No placement was rerun or replaced. The launcher also waited 350 s for a
login session to end before the first pilot; no turn overlapped it.

## What is here

Each plan's directory holds its collected archive as the kit left it, except for the file
listed below. `plan.json` is the declared plan. `log/` holds the pilot outputs, gated reports,
build and plan logs and status. `run/` has each part's `results/` and the other records that
were collected with it: the schedules and sealed inputs, per-pair figures, answers, layout
and build receipts, and the checkouts where the archive includes them.
The parts under `run/` are named `<workload>-pilot` and `<workload>-gated`; the ineligible
first `getbrowser` pilot has no gated part.

| Plan | SHA-256 of `plan.json` | SHA-256 of collected archive |
| --- | --- | --- |
| `own-http1-on-browser` | `6bcb895ba4f4730e7a8ed81cbf9a96c3512a088da57fdde629ad3666b5f6643a` | `943481b28173f0c19e921d9affd88ec30b105e475b2627774f787a0052c27ebe` |
| `own-http1-on-browser-2` | `def7d307a115b9f2d910556ebab3feddfcc4c37a51df415405e96026992523e5` | `3a1cd4b86d5815a0a008ae8c3fed599c8a30f6a1766ff72e65fffc695d67798e` |
| `own-http1-head-names` | `e475d20fb874094da543d0ed72e1a5785ac52d0d495a54a8b27a7a7bfc94a348` | `a4c681052523af889fc36ae04d24b583ff1ea0ddf33526e0d6b0026ac56bf45a` |

`files.sha256` gives the SHA-256 of every kept record, taken from the verified archives; it
excludes itself, `omitted.tsv`, `.gitattributes` and this page. Run `sha256sum -c files.sha256`
from this directory to check the copies. `.gitattributes` keeps their original line endings.

## What is left out

`omitted.tsv` lists `own-http1-head-names/setup.out`, the output of the host's preparation,
by SHA-256, measured size in bytes and path. It names the hosting provider. No record needed
to check the readings is left out, and no kept record was edited.

## How to read a part again

Use the placement kit at `34701528250c6f72051926218bfeaffadf218bd1` for the on-against-off
plans and at `24af1bcbf59a620351b5ced69b33c4f719f5612f` for the header-names plan. From that
checkout, run `node bench/placement/report.mjs <a part's results>` on a copy of the part's
`results/`. It prints the part's page again and writes `report.json` in the copy.
