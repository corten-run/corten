# The trend's run of 2026-12-15

The fifth run of `bench/placement/trend.mjs`: `main` against the last release and, separately,
against the previous row's head, on `plain` and `unstaged`. The plan is
`bench/placement/trend/plan.json` at the measured head. The row the command wrote is in
`run/row.md` and belongs in `bench/placement/trend/README.md`.

| | |
| --- | --- |
| base | `v0.4.0`, `0b961beb8a5537f2de275a64f3bac686b011f489` |
| head | `6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe`, the 0.5.0 release candidate, merge of [#3352 Release Corten 0.5.0](https://github.com/corten-run/corten/pull/3352) |
| previous head | `0b961beb8a5537f2de275a64f3bac686b011f489`, the 2026-12-14 row |
| command | `node bench/placement/trend.mjs <run dir>` after the kit's `setup.sh` |
| started | 2026-12-15T06:51:10Z (`started.utc`) |
| ended | 2026-12-15T23:16:59Z (`ended.utc`) |
| exit | 0 (`run.exit`): both workloads read against both baselines, with no flags. |

The launch fetch and the pinned head agree (`refs.txt`). The host ran Debian 13 on x86-64,
kernel `6.12.117+deb13-amd64`, with 16 logical CPUs. **The CPU model changed**: Intel Xeon
Platinum 8358 here, Xeon Gold 6548N on 2026-12-14. The release and the previous head are
the same commit this time. The kit measured the two comparisons separately on the Platinum
8358. Subtracting the two dates' release-relative results is not the previous-head comparison.

The top-level `host.txt` records the CPU and kernel. The eight parts' `results/host.txt` files
agree on rustc 1.100.1, LLVM and LLD 23.1.5, perf 6.12.121, wrk debian/4.1.0-4+b1,
GNU assembler 2.44, GCC 14.2.0, curl 8.14.1 and Node v20.19.2.

## What is in Git

- `run/` and `run/previous-head/`: the plans, declarations, schedules, checks, reports,
  per-placement summaries and receipts, answer verdicts, differences, body sizes and digests.
  There are four release parts and four previous-head parts. The `check-plain` and
  `check-unstaged` directories are answer checks, not measured parts. The tag also keeps
  `run/row.md`, step, build and progress logs and the probe files that passed screening.
- `run.out`, the start, end and exit receipts, `refs.txt`, `setup.out` and `host.txt`: command
  and setup output, selected revisions and host details. There was no separate `setup.exit`.
- `files.sha256`: SHA-256 of 61,713 files in the full screened export, including `outside.tsv`.
  Only `.gitattributes`, `README.md`, `files.sha256` and `omitted.tsv` are excluded.
  `.gitattributes` suppresses line-ending conversion.
- `outside.tsv`: SHA-256, byte count and relative path of each of the 45,836 files present
  only in the archive. `omitted.tsv` records omitted or replaced originals separately.

## What is in the archive

The [corten-run/corten-evidence release asset](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-15/trend-2026-12-15.tar.gz)
contains the full screened export, not the original host bundle. The archive's README refers to
the evidence tag for the digest and size of the enclosing archive.

- SHA-256: `e811e7877f2bd0cc1041da4858d845b222b929c6b038f94e16498bf7d08a8eb5`
- Size: 41,177,130 bytes

Archive-only files include 5,788 raw header captures, 5,788 body captures, 5,772 normalized
header captures, 11,008 recorded and 1,376 warm-up per-turn tool logs, 1,924 combined turn logs,
1,924 counter CSVs, 3,848 answer-check server logs, 52 linker maps (including compressed
copies) and 8,356 files from the `work/` source exports. The plan identifies the commits for
recovering the source.

`omitted.tsv` has 8,532 entries: 6,402 absent files or directories and 2,130 originals with
screened replacements. Compiled executables, objects and static archives are recorded by SHA-256
and size. The 20 build directories are listed by path. Their two `-` fields mean unavailable,
not zero. The transfer manifest itself is not a run file. The transfer also left out the text
receipts in `bin/`. All 1,368 are restored from matching results or reconstructed from the plan,
the kit's output format and the executable records. Each matches the host SHA-256 and byte count.

Screening excluded the operator wrappers, opaque binaries, the source paths excluded on
2026-12-14 and additional source files matching address, path or host patterns. Such patterns
include examples in code. Screened logs, maps and receipts replace addresses, local paths,
account names and host or mirror names. The public manifests check the screened bytes, not
the absent originals.

## How to check and replay

From an empty directory, download, verify and extract the screened archive:

```sh
curl -fL -o trend-2026-12-15.tar.gz 'https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-15/trend-2026-12-15.tar.gz'
printf '%s  %s\n' 'e811e7877f2bd0cc1041da4858d845b222b929c6b038f94e16498bf7d08a8eb5' 'trend-2026-12-15.tar.gz' | sha256sum -c -
tar -xzf trend-2026-12-15.tar.gz
cd trend-2026-12-15
sha256sum -c files.sha256
```

The manifest also checks a copy of the tag after overlaying only the paths in `outside.tsv`
from the verified archive. All files listed in `files.sha256` that are in Git have the same
bytes there and in the archive.

Each 100-placement pilot sized its own gated part. The `cycles, user and kernel` lower
bound, upper bound and median from each gated `results/report.json` are:

| comparison | workload | K | lower to upper | median | A/A |
| --- | --- | ---: | --- | ---: | --- |
| release | `plain` | 42 | -0.72% to +0.07% | -0.23% | resolved |
| release | `unstaged` | 30 | -0.97% to -0.20% | -0.62% | resolved |
| previous head | `plain` | 51 | -0.36% to +0.21% | -0.01% | resolved |
| previous head | `unstaged` | 21 | -0.24% to +0.42% | +0.11% | resolved |

All four A/As resolved. Neither release lower bound reached +2.00%. Neither previous-head
lower bound exceeded +0.50%. Unlike 2026-12-14, the kit read `plain` against the previous
head. [#3350 Record answer differences against the previous head in the placement trend](https://github.com/corten-run/corten/pull/3350)
normalizes the build-specific shell key across distinct binaries. In
`run/previous-head/check-plain/compare/answers/`, A and B have different raw shell keys.
After normalization their answers agree. This does not change the unread 2026-12-14 result.

For report replay, copy an extracted `results/` directory and restore its `probe/src/main.rs`
from `bench/placement/example/probe/src/main.rs` at the measured head. Check its original
digest in `omitted.tsv`. For example, from the measured checkout, set `evidence` to the
absolute path of the extracted `trend-2026-12-15` directory and run:

```sh
part=run/previous-head/plain-gated/results
scratch=$(mktemp -d)
cp -R "$evidence/$part" "$scratch/results"
mkdir -p "$scratch/results/probe/src"
cp bench/placement/example/probe/src/main.rs "$scratch/results/probe/src/main.rs"
awk -F '\t' -v p="$part/probe/src/main.rs" '$3 == p {print $1 "  bench/placement/example/probe/src/main.rs"}' "$evidence/omitted.tsv" | sha256sum -c -
node bench/placement/report.mjs "$scratch/results"
cmp "$scratch/results/report.json" "$evidence/$part/report.json"
```

This recomputes the report without making another measurement.
