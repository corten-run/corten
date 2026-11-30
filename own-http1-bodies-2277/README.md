# Request bodies on Corten's own HTTP/1.1 connection

These plans read cycles for [#2277 Read request bodies on Corten's own HTTP/1.1 connection when an app asks (App::own_http1)](https://github.com/corten-run/corten/pull/2277).
The switch was on in both builds. The base handed the `POST` to hyper; the head read it
on Corten's connection. The bodyless requests stayed on Corten's connection in both builds.

| Plan | Base and head | Declaration and reading | CPU model and kernel (`results/host-id.txt`) |
| --- | --- | --- | --- |
| `own-http1-bodies-chunked` | `1160f8d104cd359027235aad08c0200ad3c22958` / `00d419ec57e274524560bfbfff5bde158cf106c8` | [Declared](https://github.com/corten-run/corten/pull/2277#issuecomment-7261011588), [as read](https://github.com/corten-run/corten/pull/2277#issuecomment-7264412878) | Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |
| `own-http1-bodies` | `ace12e5c2efabbdc8033f9062724eb062ce9f025` / `659be93f1d2110c2a646877c865fab4029051025` | [Declared](https://github.com/corten-run/corten/pull/2277#issuecomment-7258420115), [as read](https://github.com/corten-run/corten/pull/2277#issuecomment-7269787866) | Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, `6.12.117+deb13-amd64` |

The chunked head is the parent of this evidence commit. `git diff --stat 659be93f1 00d419ec5 -- crates`
shows only test files changed under `crates/` between the two heads. The chunked reading
covers per-chunk handling, not bulk transfer, chunk extensions, trailers or chunked
`Expect: 100-continue`. Neither plan reads large bodies, browser headers, memory, latency,
throughput, TLS, another CPU model or the switch on against off.

## How the plans read

Changes are measured user-plus-kernel cycles a request, median of placement medians with
nominal one-sided 95% order-statistic bounds across placements. The A/A columns give the
measured upper bounds; both must be below +1% to resolve A/A for the margin. Gated K is the
number of placements read. `postchunked` is one staged `POST` with 18 one-byte chunks;
`post` is one staged `POST` with a two-byte fixed-length body. `get` is one staged bodyless
`GET`, and `pipeline` is 16 bodyless `GET`s written together.

| Plan | Workload | Pilot K and eligibility | Gated K | A/A upper, as recorded / swapped | Change median (lower to upper) | Reading |
| --- | --- | --- | ---: | --- | --- | --- |
| `own-http1-bodies-chunked` | [`postchunked`](own-http1-bodies-chunked/run/postchunked-gated/results/report.md) | 100, eligible | 28 | +0.36% / +0.58% | -29.84% (-30.24% to -29.53%) | meets +1%; 10% reduction established |
| `own-http1-bodies` | [`post`](own-http1-bodies/run/post-gated/results/report.md) | 100, eligible | 44 | -0.05% / +0.78% | -12.73% (-13.65% to -12.20%) | meets +1%; 3% reduction established |
| `own-http1-bodies` | [`get`](own-http1-bodies/run/get-gated/results/report.md) | 100, eligible | 37 | +0.10% / +0.34% | +0.47% (-0.05% to +0.70%) | meets +1%; no reduction declared |
| `own-http1-bodies` | [`pipeline`](own-http1-bodies/run/pipeline-gated/results/report.md) | 100, eligible | 67 | +0.30% / +0.36% | -0.23% (-0.48% to +0.18%) | meets +1%; no reduction declared |

`get` meets the margin with its median above zero and with user cycles up +1.04% (lower
bound +0.63%). Every part ran to completion without failed requests, every counter ran 100%
of its turn, and nothing was run again.

## Deviations

For the chunked plan the session that launched the run stayed logged in for 350 s. The
launcher waited for it to end before the pilot's first turn; no turn overlapped it.
For the fixed-length and bodyless plan a login occurred at about 15:52 UTC on 2026-11-29,
during the first part's build and before the `post` pilot's turns began at 15:53:34 UTC.
The launcher found no session left and waited 0 s. During the runs only single connection
attempts to the end-of-run port were made.

## What is here

Each plan directory holds the collected archive as the kit left it, subject to the omissions
listed below. `plan.json` is the declared plan. `log/` holds the pilot outputs, gated reports,
plan and build logs and status. `run/` holds the `<workload>-pilot` and `<workload>-gated`
parts: each part's `results/` includes its schedules, sealed inputs, per-pair figures, answers,
layout and build receipts, and other records collected with it. The fixed-length archive also
contains the connection-mode and request checks and the collected build and checkout records.

| Plan | SHA-256 of `plan.json` | SHA-256 of collected archive |
| --- | --- | --- |
| `own-http1-bodies-chunked` | `5507f698f884ac32382dcbd2acf5f284f7627b447e12b30e32855670f8b215c1` | `58d1c2d93d6df259f88c62f956760deb757edcdd38ac79b2a646330b346b1c90` |
| `own-http1-bodies` | `032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e` | `1e7f452e3ca5b4f979295c67be8ce807ba399c3db1d9fd3e2293e69c5f34b9d4` |

`files.sha256` gives the SHA-256 of every kept record, taken from the verified archives; it
excludes itself, `omitted.tsv`, `.gitattributes` and this page. Run `sha256sum -c files.sha256`
from this directory to check the copies. `.gitattributes` keeps their original line endings.

## What is left out

No files were omitted; `omitted.tsv` is empty. Loopback and unspecified addresses in the
kit's records are kept. No kept record was edited.

## How to read a part again

Use the placement kit at `1160f8d104cd359027235aad08c0200ad3c22958` for the chunked plan
and at `ace12e5c2efabbdc8033f9062724eb062ce9f025` for the fixed-length and bodyless plan.
From that checkout, run `node bench/placement/report.mjs <a part's results>` on a copy of
the part's `results/`. It prints the part's page again and writes `report.json` in the copy.
