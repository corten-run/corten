# The trend's run of 2026-12-14

The fourth run of `bench/placement/trend.mjs`: `main` against the last release and, separately,
against the previous row's head, on `plain` and `unstaged`. The plan is
`bench/placement/trend/plan.json` at the measured head. The row the command wrote is in
`run/row.md` and belongs in `bench/placement/trend/README.md`.

| | |
| --- | --- |
| base | `v0.3.2`, `124aafa8c937672c9bdc8f856751e51b8bb8a7ec` |
| head | `0b961beb8a5537f2de275a64f3bac686b011f489`, the 0.4.0 release candidate, merge of [#3188 Release Corten 0.4.0](https://github.com/corten-run/corten/pull/3188) |
| previous head | `940e4df7f97254624cc2f5b06c687a49f13ae02f`, the 2026-12-10 row |
| command | `node bench/placement/trend.mjs <run dir>` after the kit's `setup.sh` |
| started | 2026-12-14T07:08:47Z (`started.utc`) |
| ended | 2026-12-14T15:13:15Z (`ended.utc`) |
| exit | 3 (`run.exit`): both release comparisons passed. Against the previous head, the kit read `unstaged` but did not read `plain` because the answers differed. |

The launch fetch and the pinned head agree (`refs.txt`). The host ran Debian 13 on x86-64,
kernel `6.12.117+deb13-amd64`, with 16 logical CPUs. **The CPU model changed**: Intel Xeon
Gold 6548N here, Xeon Platinum 8358 on 2026-12-10. Both comparisons in this row ran on the
Gold 6548N. Subtracting the two dates' release-relative results is not the previous-head comparison.

The top-level `host.txt` records the CPU and kernel. The six parts' `results/host.txt` files
agree on rustc 1.100.1, LLVM and LLD 23.1.5, perf 6.12.121, wrk debian/4.1.0-4+b1,
GNU assembler 2.44, GCC 14.2.0, curl 8.14.1 and Node v20.19.2.

## What is in Git

- `run/` and `run/previous-head/`: the plans, declarations, schedules, checks, reports,
  per-placement summaries and receipts, answer verdicts, differences, body sizes and digests.
  There are four release parts and two previous-head parts. The `check-plain` and
  `check-unstaged` directories are answer checks, not measured parts. The tag also keeps
  `run/row.md`, step, build and progress logs and the probe files that passed screening.
- `run.out`, the start, end and exit receipts, `refs.txt`, `setup.out`, `setup.exit` and
  `host.txt`: command and setup output, selected revisions and host details.
- `files.sha256`: SHA-256 of 36,461 files in the full screened export, including `outside.tsv`.
  Only `.gitattributes`, `README.md`, `files.sha256` and `omitted.tsv` are excluded.
  `.gitattributes` suppresses line-ending conversion.
- `outside.tsv`: SHA-256, byte count and relative path of each of the 27,366 files present
  only in the archive. `omitted.tsv` records omitted or replaced originals separately.

## What is in the archive

The [corten-run/corten-evidence release asset](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-14/trend-2026-12-14.tar.gz)
contains the full screened export, not the original host bundle. The archive's README refers to
the evidence tag for the digest and size of the enclosing archive.

- SHA-256: `92111f4598c097739db6d637afd95ad1a6d8f8d3411c9e13eeb359d31b674863`
- Size: 31,140,528 bytes

Archive-only files include 3,204 raw header captures, 3,204 body captures, 3,192 normalized
header captures, 5,824 recorded and 728 warm-up per-turn tool logs, 1,064 combined turn logs,
1,062 counter CSVs, 2,128 answer-check server logs, 43 linker maps (including compressed
copies) and 6,917 files from the `work/` source exports. The plan identifies the commits for
recovering the source.

`omitted.tsv` has 6,091 entries: 4,861 absent files or directories and 1,230 originals with
screened replacements. The host manifest recorded compiled executables and objects and static
archives by SHA-256 and size, but the 17 build directories only by path. Their two `-` fields
mean unavailable, not zero. The transfer manifest itself is not a run file. Screening excluded
the operator wrappers, opaque binaries, the source paths excluded on 2026-12-10 and additional
source files matching address, path or host patterns. Such patterns include examples in code.
Screened logs and maps replace addresses, local paths, account names and host or mirror names.
The public manifests check the screened bytes, not the absent originals.

## How to check and replay

From an empty directory, download, verify and extract the screened archive:

```sh
curl -fL -o trend-2026-12-14.tar.gz 'https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-14/trend-2026-12-14.tar.gz'
printf '%s  %s\n' '92111f4598c097739db6d637afd95ad1a6d8f8d3411c9e13eeb359d31b674863' 'trend-2026-12-14.tar.gz' | sha256sum -c -
tar -xzf trend-2026-12-14.tar.gz
cd trend-2026-12-14
sha256sum -c files.sha256
```

The manifest also checks a copy of the tag after overlaying only the paths in `outside.tsv`
from the verified archive. All files listed in `files.sha256` that are in Git have the same
bytes there and in the archive.

Each 100-placement pilot sized its own gated part. The `cycles, user and kernel` lower
bound, upper bound and median from each gated `results/report.json` are:

| comparison | workload | K | lower to upper | median |
| --- | --- | ---: | --- | ---: |
| release | `plain` | 8 | -9.06% to -8.00% | -8.63% |
| release | `unstaged` | 13 | -9.27% to -8.80% | -9.20% |
| previous head | `unstaged` | 11 | -0.84% to +0.79% | +0.06% |

All three A/As resolved. Neither release lower bound reached +2.00%. The previous-head
`unstaged` lower bound did not exceed +0.50%. The release comparison allowed the recorded
`plain` difference in `run/expect-plain.txt`; the previous-head comparison requires matching
answers. Its `plain` check exited 4, so there was no pilot or gated reading for that pair.
The release pass does not clear that unread comparison.

In `run/previous-head/check-plain/compare/answers/`, A is the previous head and B the candidate.
Both returned HTTP 200. The raw and normalized headers differ only in `corten-shell` and the
CSP `script-src` hash. Even the raw `Date` lines agree. The bodies are both 6,124 bytes.
Replacing the shell key in the meta tag and the runtime URL in the inline import map and the
module script's `src` makes A's body byte-identical to B's. Each CSP hash matches its own inline
import map. A's repeat agrees with A.

| field | A | B |
| --- | --- | --- |
| shell key | `d5604db1415acd5a` | `c602bb9d6b5fed07` |
| CSP script hash | `sha256-YuqopdgnrdoHaqxuFIc3E8w7JKeaB6EUIpJ1jNckzBE=` | `sha256-jKPNfzerHcl+n0Kk0k6s4vIUl/EETSEwOVzSq9LQYdU=` |
| runtime URL | `/corten/0f9086bac518/corten.js` | `/corten/4b07357463f2/corten.js` |

For report replay, copy an extracted `results/` directory and restore its `probe/src/main.rs`
from `bench/placement/example/probe/src/main.rs` at the measured head. Check its original
digest in `omitted.tsv`. Run `node bench/placement/report.mjs <copied results>` with the kit
at the measured head to recompute that report without making another measurement.
