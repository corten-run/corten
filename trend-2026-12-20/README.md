# The trend's run of 2026-12-20

Placement trend 2026-12-20: 7ac04ffbc3d53ccda1479daab908396d757c1ee6 against 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe (exit 0). Started 2026-12-20T17:41:32Z, ended 2026-12-21T10:39:22Z. The row from
`node bench/placement/trend.mjs` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-20 | v0.5.0 [`6ab6a7d69`](https://github.com/corten-run/corten/commit/6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe) | [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | `plain` -2.69% to -1.99%, median -2.34%, K = 53, A/A resolved, answers differ as recorded; `unstaged` -1.95% to -0.87%, median -1.39%, K = 21, A/A resolved<br>Previous head (2026-12-15, [`6ab6a7d69`](https://github.com/corten-run/corten/commit/6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe)): `plain` -4.35% to -2.82%, median -3.64%, K = 49, A/A resolved, answers differ as recorded; `unstaged` -1.87% to -1.15%, median -1.65%, K = 21, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |

Screen: `placement-trend/4` in `bench/placement/trend-screen.mjs`. 61818 files, 15888 in Git, 45930 archive-only, 8559 omission records.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-20/trend-2026-12-20.tar.gz) adds the captures, turn and server logs,
counter CSVs, linker maps and source exports listed by hash, size and path
in `outside.tsv`. It is not the original host bundle.

`omitted.tsv` records omitted originals by digest and size, and screened
replacements by path and reason only (- marks a build directory or a replaced
file, whose original digest would confirm a guess at what was masked). Wrappers,
binaries and selected source files are excluded. The screen masks the local
paths, accounts, hosts, mirrors and addresses it has rules for; any other form
it recognizes stops the export rather than being published.

After verifying and extracting the archive, run `sha256sum -c files.sha256`
inside `trend-2026-12-20`. It checks the screened files including `outside.tsv`, except this README, `.gitattributes`,
`omitted.tsv` and the checksum list itself.

To replay a part, copy its `results/`, restore `probe/src/main.rs` there from
`bench/placement/example/probe/src/main.rs` at the measured head, check its
digest against `omitted.tsv` and run `node bench/placement/report.mjs` on the copy.
Compare its report with the saved one.

SHA-256: 480964d5b35f4e3df0f69c985d5d3ffc674e33a634171e01278e5c7e14ba4b72 (43170157 bytes)
