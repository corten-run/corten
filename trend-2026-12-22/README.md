# The trend's run of 2026-12-22

Placement trend 2026-12-22: 6f9c562ea181e8c0319b916b88441c8e40febd91 against 7ac04ffbc3d53ccda1479daab908396d757c1ee6 (exit 0). Started 2026-12-22T13:48:47Z, ended 2026-12-22T20:37:48Z. The row from
`node bench/placement/trend.mjs` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-22 | v0.6.0 [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | [`6f9c562ea`](https://github.com/corten-run/corten/commit/6f9c562ea181e8c0319b916b88441c8e40febd91) | `plain` -0.59% to +0.09%, median -0.38%, K = 26, A/A resolved, answers differ as recorded; `unstaged` -0.02% to +0.82%, median +0.15%, K = 13, A/A resolved<br>Previous head (2026-12-20, [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6)): previous head is the release commit; read from the release pair | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |

Screen: `placement-trend/5` in `bench/placement/trend-screen.mjs`. 26406 files, 6696 in Git, 19710 archive-only, 3994 omission records.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-22/trend-2026-12-22.tar.gz) adds the captures, turn and server logs,
counter CSVs, linker maps and source exports listed by hash, size and path
in `outside.tsv`. It is not the original host bundle.

`omitted.tsv` records omitted originals by digest and size, and screened
replacements by path and reason only (- marks a build directory or a replaced
file, whose original digest would confirm a guess at what was masked). Wrappers,
binaries and selected source files are excluded. The screen masks the local
paths, accounts, hosts, mirrors and addresses it has rules for; any other form
it recognizes stops the export rather than being published, except the IPv4
loopback address in exported source, which names no host and stays as written.

After verifying and extracting the archive, run `sha256sum -c files.sha256`
inside `trend-2026-12-22`. It checks the screened files including `outside.tsv`, except this README, `.gitattributes`,
`omitted.tsv` and the checksum list itself.

To replay a part, copy its `results/`, restore `probe/src/main.rs` there from
`bench/placement/example/probe/src/main.rs` at the measured head, check its
digest against `omitted.tsv` and run `node bench/placement/report.mjs` on the copy.
Compare its report with the saved one.

SHA-256: 4085f8b4965bbee31b2ef31ec3b1d9459cf87d151c056fcff7825da9a1a180e9 (21542059 bytes)
