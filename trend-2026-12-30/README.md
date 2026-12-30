# The trend's run of 2026-12-30

Placement trend 2026-12-30: 60b9ea013ff8eb736268950fcb4b6776ce5aeced against 1c5427afa28656eea06b7c5cfeeab6844b510a20 (exit 3). Started 2026-12-30T02:41:22Z, ended 2026-12-30T17:00:02Z. The row from
`node bench/placement/trend.mjs` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-30 | v0.7.2 [`1c5427afa`](https://github.com/corten-run/corten/commit/1c5427afa28656eea06b7c5cfeeab6844b510a20) | [`60b9ea013`](https://github.com/corten-run/corten/commit/60b9ea013ff8eb736268950fcb4b6776ce5aeced) | `plain` +0.85% to +1.50%, median +1.17%, K = 28, A/A resolved, answers differ as recorded; `unstaged` not read: the pilot did not size K for the gated part<br>Previous head (2026-12-23, [`d7ba133c9`](https://github.com/corten-run/corten/commit/d7ba133c9f929ec71b6db745e5b92b47db789505)): `plain` -0.11% to +0.71%, median +0.18%, K = 42, A/A resolved, answers differ as recorded; `unstaged` -0.50% to +0.39%, median -0.25%, K = 26, A/A resolved | Release: not read: `unstaged`<br>Previous head: no rise above +0.50% shown |

Screen: `placement-trend/6` in `bench/placement/trend-screen.mjs`. 46615 files, 13995 in Git, 32620 archive-only, 6518 omission records.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-30/trend-2026-12-30.tar.gz) adds the captures, turn and server logs,
counter CSVs and linker maps listed by hash, size and path
in `outside.tsv`. It is not the original host bundle.

`omitted.tsv` records omitted originals by digest and size, and screened
replacements by path and reason only (- marks a build or source directory or a replaced
file, whose original digest would confirm a guess at what was masked). Wrappers,
binaries and each part's `work/` tree are excluded; that tree is `git archive` of
a commit the row names. The screen masks the local paths, accounts, hosts,
mirrors and addresses it has rules for; any other form it recognizes stops the
export rather than being published.

After verifying and extracting the archive, run `sha256sum -c files.sha256`
inside `trend-2026-12-30`. It checks the screened files including `outside.tsv`, except this README, `.gitattributes`,
`omitted.tsv` and the checksum list itself.

To replay a part, copy its `results/`, restore `probe/src/main.rs` there from
`bench/placement/example/probe/src/main.rs` at the measured head, check its
digest against `omitted.tsv` and run `node bench/placement/report.mjs` on the copy.
Compare its report with the saved one.

SHA-256: 95550f48db03730da7985f30b8dd46502ad4ef147d69bae80e91383cfad149d5 (23775404 bytes)
