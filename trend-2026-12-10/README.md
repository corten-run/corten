# The trend's run of 2026-12-10

The third run of `bench/placement/trend.mjs`: `main` against the last release, on `plain` and
`unstaged`, by the plan in `bench/placement/trend/plan.json` at the measured head. The row it
wrote is in `run/row.md` and on `bench/placement/trend/README.md`.

| | |
| --- | --- |
| base | `v0.3.2`, `124aafa8c937672c9bdc8f856751e51b8bb8a7ec` |
| head | `940e4df7f97254624cc2f5b06c687a49f13ae02f`, selected from `main` before starting the host |
| command | `node bench/placement/trend.mjs <run dir>`, once, after the kit's `setup.sh`; no separate dry run |
| started | 2026-12-10T01:21:30Z (`started.utc`) |
| ended | 2026-12-10T10:46:10Z (`ended.utc`) |
| exit | 0 (`run.exit`): both workloads read with resolved A/As and neither past the trend threshold |

Before launch the clone fetched `origin/main` at `d000391f0dce5f39237e3f0f58513c1fc09fed2d`,
a merge commit whose first parent was the selected head. The operator pinned the disposable
checkout's `origin/main` ref to the earlier selection rather than change the comparison while
preparing the host. `refs.txt` records both revisions. The measured head is not the remote tip
at launch.

The host was a fresh dedicated Debian 13 x86-64 host, with a Xeon Platinum 8358 and Linux
6.12.117. The operator checked for completion by TCP connect to a port that began listening
only after the run and archive preparation ended. The operator also made two read-only SSH
progress checks during the last gated part; the first returned the host time 10:44:34Z and the
second exact time was not recorded. The checks took place near the end, before the 10:46:10Z
finish. The kit read both workloads, but these checks mean uninterrupted host isolation is not
established. The host was destroyed after the run was copied and the archive verified.

## What is in Git

- `run/`: the recorded plan, declaration and schedule, `row.md`, `check.json`, report JSON and
  Markdown, per-placement summaries and receipts for all four parts, and the answer verdicts,
  differences, body sizes and digests. The answer checks under `check-plain` and
  `check-unstaged` are not parts and produce no `results/`. Their raw captures are in the
  archive. The tag also keeps the step, build and progress logs and probe files that passed
  privacy screening.
- `run.out`, the start, end and exit receipts, `refs.txt`, `setup.out`, `setup.exit` and
  `host.txt`: the command and setup output, the selected revisions, and the host's CPU, kernel
  and tool versions.
- `files.sha256`: unchanged checksums of 33,504 files in the full screened export. The original
  export's `.gitattributes`, `README.md`, `files.sha256` and `omitted.tsv` were not listed in it.
  `.gitattributes` suppresses line-ending conversion.
- `outside.tsv`: SHA-256, size in bytes and relative path for each of the 25,638 files present
  only in the archive. `omitted.tsv` separately records the original before privacy screening
  for files that were omitted or sanitized; those originals are not in the archive.

## What is in the archive

[corten-run/corten-evidence release asset](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-10/trend-2026-12-10.tar.gz)
contains the full screened export, including the tagged reports and their raw inputs. It preserves
all the screened files as first exported, including the previous README. It does not contain
the original host archive.

- SHA-256: `9e5e03c55f962de50a2c5cf82d0f99f6e8681b836fea70cfb998dc7fde05bef0`
- Size: 20,543,843 bytes
- Archive-only files include 3,299 raw header captures, 3,299 body captures, 3,291 normalized
  header captures, 6,368 recorded and 796 warm-up per-turn tool logs, combined turn logs,
  per-turn counter CSVs, answer-check server logs, linker maps and the large `work/` source
  exports. The source exports can also be recovered from the commits named by the plan.

`omitted.tsv` lists 11,207 screened originals by SHA-256, size, relative path and reason. Of these,
10,007 are absent from even the full screened archive and 1,200 have a screened replacement
there. Absent files include compiled executables and objects, build directories, captured linker
inputs, and source or opaque files excluded for privacy. The public file manifests check the
screened bytes; they do not authenticate absent originals.

## How to check and replay

From an empty directory, download, verify and extract the screened archive:

```sh
curl -fL -o trend-2026-12-10.tar.gz 'https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-10/trend-2026-12-10.tar.gz'
printf '%s  %s\n' '9e5e03c55f962de50a2c5cf82d0f99f6e8681b836fea70cfb998dc7fde05bef0' 'trend-2026-12-10.tar.gz' | sha256sum -c -
tar -xzf trend-2026-12-10.tar.gz
cd trend-2026-12-10
sha256sum -c files.sha256
```

The checked archive also covers every file listed in `outside.tsv`. The files named by both the
slim tag and `files.sha256` have the same bytes in Git and in the archive. Consequently that
manifest also checks a copy of the tag after overlaying only the paths from `outside.tsv` using
the verified archive.

For each workload, `run/<workload>-gated/results/report.json` gives the `cycles, user and kernel`
change and the resolved A/A. The two eligible 100-placement pilots sized K = 62 and K = 37 for
`plain` and `unstaged` respectively. `run/expect-plain.txt` records the changed shell key, CSP
script hash and body. The `unstaged` answers were the same. The row and reports are unmodified.

For full replay, use a copy of an extracted `results/` directory with its original `probe/src/main.rs`
restored from `bench/placement/example/probe/src/main.rs` at the measured head. `omitted.tsv`
records its original digest. Run `node bench/placement/report.mjs <copied results>` with the kit
at the measured head. This recomputes the report without turning the workload again.
