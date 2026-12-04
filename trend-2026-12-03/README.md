# The trend's run of 2026-12-03

The second run of `bench/placement/trend.mjs`: `main` against the last release, the workloads
`plain` and `unstaged`, by the plan in `bench/placement/trend/plan.json` as `main` had it at the
head measured. The row it wrote is on `bench/placement/trend/README.md`.

| | |
| --- | --- |
| base | `v0.3.1`, `907da923b9088fde5f433be20d61613e41d91777` |
| head | `main` at `380ead3e1af3b3a5dd54561882cfe887e2ddd688` |
| command | `node bench/placement/trend.mjs <run dir>`, once, after the kit's `setup.sh` and one dry run (`DRYRUN=1`) |
| started | 2026-12-03T18:33:28Z (`started.utc`) |
| ended | 2026-12-04T00:17:25Z (`ended.utc`) |
| exit | 3 (`run.exit`): `plain` was not read |

`plain` was not read: its pilot read all 100 placements, but was not eligible to size a K (lag-1
autocorrelation of its placement medians in run order -0.21, permutation p = 0.045, under the
0.05 the kit asks), so no gated part of `plain` was planned (`run/log/plain-gated-plan.out`).
`unstaged` was read.

The host was left alone from the start to the end: no login and no ping. The end was looked for by
a TCP connect to one port every ten minutes, which nothing listened on until the command had
ended. The tag cannot show this; whoever made the run records it.

## What is here

- `run/`: the run's directory as the command left it.
  - The parts, each with its `results` as the kit leaves them: `plain-pilot`, `unstaged-pilot`
    and `unstaged-gated`. There is no `plain-gated`.
  - The two answer checks, `check-plain` and `check-unstaged`. They are not parts: each keeps its
    builds' logs and the compared answers under `compare/answers/`, and no `results/`.
  - `plan.json`, `row.md`, `declared.txt`, `check.json`, the expected differences of
    `plain`'s answers (`expect-plain.txt`), the bodies' sizes and hashes, the probe's sources
    (`probe/`) and each step's output (`log/`).
  - A part's or a check's `work/` is the source tree that `build.sh` exports with `git archive`
    of the plan's paths, for each side in turn, each replacing the one before. It holds the last
    side built, and it is not a git checkout.
- `run.out`: what the command printed. `started.utc`, `ended.utc` and `run.exit` were written
  by the line that started the command.
- `dry.out` and `dry.exit`: what the one dry run printed, and its exit (0).
- `files.sha256`: the SHA-256 of 20462 files, taken on the host before the copy. That is every
  file here except itself, `omitted.tsv`, `.gitattributes` and this page.
  `sha256sum -c files.sha256`, run from this directory, checks those files and no others.
- `.gitattributes`: every file is stored byte for byte, with no line-ending conversion.

## What is left out

- The built binaries, the build directories and the linker's captured inputs: 5954 files of
  `run/`. `omitted.tsv` lists each by its SHA-256, its size in bytes and its path. The kit
  builds them again from the plan and the two commits.
- The dry run's directory. It adds no row and reads nothing.
- The output of the host's preparation (`setup.sh`), which names the machine it ran on.

## How the row reads from it

`unstaged`'s figures in the row are the ones in `run/unstaged-gated/results/report.json`.
`plain`'s reason is the one `run/log/plain-gated-plan.out` gives, from
`run/plain-pilot/results`. `node bench/placement/report.mjs <a part's results>` prints a part's
page again from the same files.
