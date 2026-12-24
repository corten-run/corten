# The trend's run of 2026-12-23

Placement trend 2026-12-23: d7ba133c9f929ec71b6db745e5b92b47db789505 against 7ac04ffbc3d53ccda1479daab908396d757c1ee6 (exit 0). Started 2026-12-23T13:45:26Z, ended 2026-12-24T00:42:23Z. The row from
`node bench/placement/trend.mjs` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-23 | v0.6.0 [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | [`d7ba133c9`](https://github.com/corten-run/corten/commit/d7ba133c9f929ec71b6db745e5b92b47db789505) | `plain` -0.89% to -0.39%, median -0.64%, K = 11, A/A resolved, answers differ as recorded; `unstaged` -0.69% to +0.32%, median +0.02%, K = 11, A/A resolved<br>Previous head (2026-12-22, [`6f9c562ea`](https://github.com/corten-run/corten/commit/6f9c562ea181e8c0319b916b88441c8e40febd91)): `plain` -0.82% to +0.49%, median +0.06%, K = 13, A/A resolved; `unstaged` -0.10% to +0.73%, median +0.32%, K = 8, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |

Screen: `placement-trend/5` in `bench/placement/trend-screen.mjs`. 47960 files, 12046 in Git, 35914 archive-only, 7637 omission records.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-23/trend-2026-12-23.tar.gz) adds the captures, turn and server logs,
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
inside `trend-2026-12-23`. It checks the screened files including `outside.tsv`, except this README, `.gitattributes`,
`omitted.tsv` and the checksum list itself.

To replay a part, copy its `results/`, restore `probe/src/main.rs` there from
`bench/placement/example/probe/src/main.rs` at the measured head, check its
digest against `omitted.tsv` and run `node bench/placement/report.mjs` on the copy.
Compare its report with the saved one.

SHA-256: 9ed3b38fd36c2456dde8935e9016af4fb73d662510e6174c65b68528128a07d8 (42664692 bytes)
