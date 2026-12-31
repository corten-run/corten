# The trend's run of 2026-12-31

Placement trend 2026-12-31: 28736569ef7941a16c988f1ffb4d305e9f6eb458 against 42292a84c1a119fad434e5fc0660c6e82065c2d2 (exit 3). Started 2026-12-31T03:48:23Z, ended 2026-12-31T18:38:40Z. The row from
`node bench/placement/trend.mjs` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-31 | v0.8.0 [`42292a84c`](https://github.com/corten-run/corten/commit/42292a84c1a119fad434e5fc0660c6e82065c2d2) | [`28736569e`](https://github.com/corten-run/corten/commit/28736569ef7941a16c988f1ffb4d305e9f6eb458) | `plain` not read: the pilot did not size K for the gated part; `unstaged` -0.91% to -0.16%, median -0.70%, K = 35, A/A resolved<br>Previous head (2026-12-30, [`60b9ea013`](https://github.com/corten-run/corten/commit/60b9ea013ff8eb736268950fcb4b6776ce5aeced)): `plain` -0.38% to +0.25%, median -0.16%, K = 53, A/A resolved; `unstaged` -0.81% to +0.11%, median -0.29%, K = 21, A/A resolved | Release: not read: `plain`<br>Previous head: no rise above +0.50% shown |

Screen: `placement-trend/6` in `bench/placement/trend-screen.mjs`. 48418 files, 14483 in Git, 33935 archive-only, 6650 omission records.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](https://github.com/corten-run/corten-evidence/releases/download/trend-2026-12-31/trend-2026-12-31.tar.gz) adds the captures, turn and server logs,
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
inside `trend-2026-12-31`. It checks the screened files including `outside.tsv`, except this README, `.gitattributes`,
`omitted.tsv` and the checksum list itself.

To replay a part, copy its `results/`, restore `probe/src/main.rs` there from
`bench/placement/example/probe/src/main.rs` at the measured head, check its
digest against `omitted.tsv` and run `node bench/placement/report.mjs` on the copy.
Compare its report with the saved one.

SHA-256: 6ddf1fd69288b2e7496cd8eaacf2e371ef9308436f8d13f45400be19d2084c0c (24333533 bytes)
