# The trend: `main` against the last release and the previous head

One row a run, the newest first. A run reads `main` across placements against the last release
and, when different, the newest previous row's exact head, so earlier savings cannot hide a
new cost
([CONTRIBUTING.md](../../../CONTRIBUTING.md#pull-requests), Pull requests, item 2.1, Trend;
[design Choice 76](../../../docs/design.md#choice-counted-or-measured)). It is made with the
[placement kit](../README.md#the-trend) from the one plan in [`plan.json`](plan.json), by one
command, `node bench/placement/trend.mjs <run dir>`, which adds the row. A table with no row
means no run's row has been published here, not that nobody has made a run.

A row gates no pull request. A release from `main` uses the row for its candidate;
[Release readiness](../../../docs/releasing.md#readiness-checkpoints) says which candidate it reads
and when an unread or flagged row goes to the maintainer for a decision.
For a workload it reads, the row compares the two trees it names, every difference between them
together, and attributes a cost to none of them. Neither `v0.3.1` nor `v0.3.2` is an ancestor
of the heads compared with it below, so those differences need not be only what `main` merged
after the release.

| Column | What it is |
| --- | --- |
| run | The date the run started, in UTC. One run a date: each workload's seed is that date and the workload's place in the plan, and the command refuses a date that is not later than the table's newest row, as the run's checkout has the table. |
| base | The last release: the highest tag `vX.Y.Z` when the run started, and its commit, linked by its full id. |
| head | The commit the run's checkout has as `origin/main` when the run starts, linked by its full id. It can trail the remote: the run of 2026-12-10 kept the commit chosen before its host was prepared, though `main` had moved on by the start, as its evidence tag records. |
| workloads | For each workload, first against the release and then against the linked previous head if compared: the change in user plus kernel cycles a request across K placements, from the lower bound to the bound (each one-sided, 95% nominal, as defined in [Pull requests, item 2](../../../CONTRIBUTING.md#pull-requests)), then the median of the placement medians and K, the number of placements per comparison. "A/A resolved" says the pair's base against itself read under +1% both ways. "answers differ as recorded" is explained below. When the previous head is the release's commit, its part still links that row and says "previous head is the release commit; read from the release pair": its figures are the release pair's. |
| reading | `Release`: `pass` means every release comparison was read and no lower bound reached +2%; `past` names workloads whose lower bounds met or exceeded it. A +1.9% lower bound and +5% upper bound pass against the release, but do not establish that the cost is below +2%. `Previous head`: a lower bound strictly above +0.5% is a release-readiness flag. `not read` names unread workloads for either pair; the workloads cell says why. A pass against the release does not clear an unread or flagged comparison with the previous head. |

"answers differ as recorded" applies to either pair: its base and `main` answer the workload's request
differently, so part of the change may be what the answer now holds and not the path to it.
The kit does not judge that difference. It found it before any turn, by starting each side once,
and recorded it; a wrong answer that `main` gives every time with the expected status would be
recorded like any other. An A/A placement has the pair's base on both sides, which
must answer alike. A placement of the change, the base against `main`, is held to what was
recorded, after the [shell key check](../README.md#shell-key) in both pairs:

1. The status line and every header line but `Date`, after the plan's mask (the plan masks no
   header): the lines that differ, with both sides' values, are the ones recorded and no others.
2. The two bodies' lengths in bytes and their SHA-256s, the base's and `main`'s, or the one
   body's when the two are the same. An A/A placement must show the base's on
   both sides.

The kit's `turns.sh` holds a placement of the change to both before its turns: the recorded
difference is its plan's expected one, and ends with a bodies line of both bodies' lengths and
SHA-256s, or of the one body's when the headers alone differ, so it binds the body even then. An A/A placement has none, and `turns.sh` holds its two sides to each
other; the command then holds every placement to the bodies it recorded, by the first 16
hexadecimal digits of each SHA-256, which `turns.sh` keeps for each placement. A placement that
fails any of them makes its workload "not read". Each pair's directory keeps the difference
(`expect-<workload>.txt`) and the digests (`bodies-<workload>.txt`) for whoever reads the row.

The release-relative threshold is the plan's, +2% on the lower bound. It was a proposal until 2026-11-27, when
the maintainer settled it at that figure, given the 2026-11-26 row below
([design Choice 76](../../../docs/design.md#choice-counted-or-measured) records the ruling). It
rests on two things. In the first run, of 2026-11-26, both A/As resolved: each A/A's bound, as
recorded and with its labels swapped, was +0.62% and +0.31% on `plain` at K = 60 and +0.47% and
+0.61% on `unstaged` at K = 28, under the +1% the kit asks of an A/A, so +2% is over three times
what that run read between two builds that are the same. And 2% is the figure the maintainer
accepted on 2026-11-25, as a proposal, for what a release may carry over the one before it,
there of the request-cost kit's counts of instructions in a case and not of cycles. Those are
the first run's bounds, not a limit on what a run of this plan can show.

The four-row review on 2026-12-14 kept +2%. Of eight release comparisons, seven were read:
the 2026-12-03 `plain` pilot sized no K. All seven A/As resolved. The largest upper bound
in either direction rounded to +0.62%. All seven changes had upper bounds below zero, so
none tests what rise a release can carry.

The eight-row review on 2026-12-24 kept +2% again. Fifteen of the sixteen release comparisons
were read and their A/As resolved, the largest A/A bound in either direction at +0.84%. No change
had a lower bound above zero, and the largest upper bound was +0.82%, so still none tests what
rise a release can carry. Another count of rows would not either: revisit +2% when a release
comparison first has a lower bound above zero.

The 2026-12-30 row was the first with one: `plain` at +0.85% to +1.50% against v0.7.2. The
review on that day kept +2%. The lower bound is just above the largest A/A bound of any release
comparison (+0.84%), and the upper bound is under +2%. One pair does not establish the size of a
rise: the two pairs of 2026-12-20 below read the same commits 1.3 points apart. Revisit when two
releases in a row read a lower bound above zero on the same workload; an unread comparison
neither counts nor starts the count again, and one row with such a bound is enough for its
release.

For runs after 2026-12-31, K is 69 for `plain` and 49 for `unstaged`, for the A/A and the
change alike. The [archived spreads](../../../docs/design.md#choice-placement-runs) set those
counts. There is no pilot. The runner prints the same-run A/A's eligibility diagnostics for
review. They cannot veto a reading. Earlier rows keep their own pilot decisions and counts.

The trend still requires a +1% two-direction A/A; its +2% flag is on the lower
bound. The separate [new PR gate](../README.md#fixed-pr-classes) uses +2% on the upper
bound. For a run past the threshold the command drafts an issue with the pull requests merged
since the row before it, or since the release when the draft says so, and opens nothing.

The previous-head comparison uses the same workloads, seeds and counts, but its own
A/A and receipts under `previous-head/` in the run directory. With no previous row the
second pair is `not compared`. When the newest row has the same head, the run names that row
by date and records no previous-head comparison. When the newest row's head is the release's
own commit (the full commit ids are compared, not the names), the second pair would compare the
same two commits as the first, so the run measures one pair and reads it under both rules: +2%
on the lower bound against the release, and a lower bound strictly above +0.5% against the
previous head. A workload that pair leaves unread is unread in both comparisons. The 2026-12-15
and 2026-12-20 rows, made before this rule, measured both pairs on the same two commits. On
2026-12-20 the two pairs' `plain` intervals do not overlap
(-2.69% to -1.99% and -4.35% to -2.82%): the page's only direct reading of the spread between
two pairs of one comparison in one run. A missing previous commit, wrong placement count, unresolved A/A,
unreadable report or placement that differs from what the pair recorded leaves the affected
workload `not read`. Thresholds use the unrounded lower bound.

The first such comparison, on 2026-12-14, ran both heads on the same Xeon Gold 6548N, not
the Xeon Platinum 8358 used on 2026-12-10. It read `unstaged` directly. For `plain`, the
client runtime changed: only its hashed URL, the shell key and the Content Security Policy
hash of the inline import map differed between answers. Under the rule then in force, any
such difference stopped this pair before the pilot. The release decision in
[#3188 Release Corten 0.4.0](https://github.com/corten-run/corten/pull/3188#issuecomment-7705611023)
accepted this gap and the two earlier rows' missing comparisons. None becomes a pass.

The shell key now includes a hash of the executable, so even a pad would change the
`plain` answer. Between binaries with different SHA-256s the kit replaces only the digits of each answer's own key
in its final header and every exact copy of Corten's tag carrying that key. The kit refuses
the [reserved marker](../README.md#shell-key) in a raw final header block or body. This leaves
tag count and position in the comparison without having to interpret HTML. The key must
stay fixed on one server, across both starts, and between byte-identical binaries on
different ports. After identical binaries answer alike, the body digest for comparison
against other placements still accounts for the pad changing the key. The previous-head pair
records any remaining difference before its first turn, just as the release pair does.

At [release readiness](../../../docs/releasing.md#readiness-checkpoints), read each row's
previous-head reading from the row after the last `main` release's candidate row, or from the
first row whose run completed after that release's tag, through the candidate's row. A row's
date is when its run started: the run's recorded end decides which side of a tag it falls on,
and a row without one is included. Every required comparison must pass for all workloads, or
have a recorded maintainer decision for each flag (with a recovery issue) or unread workload
(with a reason). A later row never clears either, even if it names the same head. A reading
whose named previous row is not the one directly below it in `origin/main`'s page is unread.
Where an older row lacks a required comparison, it is unread; subtracting release-relative
figures does not supply it. A row whose previous head is the release commit and that says it was
read from the release pair has that comparison: the same pair, the previous head's base, read
under the previous head's rule, not figures inferred from another row.

## Keep the evidence

1. On the prepared host, use a private, otherwise empty directory outside the checkout
   (`$work`, an absolute path). Keep setup and host receipts there. Run the
   [trend](../README.md#the-trend) undisturbed, then bundle it from the checkout:

   ```sh
   date -u +%FT%TZ >"$work/started.utc"
   status=0
   node bench/placement/trend.mjs "$work/run" >"$work/run.out" 2>&1 || status=$?
   printf '%s\n' "$status" >"$work/run.exit"
   date -u +%FT%TZ >"$work/ended.utc"
   node bench/placement/trend-export.mjs --bundle "$work" "$work-transfer"
   ```

2. Bring back **only as private input** `host.tar.gz` from the new transfer directory.
   It contains `host-manifest.tsv` and keeps the `bin/` text and JSON receipts, including
   `layout/*.txt`, but not executables, object files, static archives or `target-*` trees.
   Each part's `work/` holds a measured commit's own files; the export names it and leaves
   it out, since Git has them. Do not exclude `bin/` yourself.
   Extract in an empty private directory. From the checkout run the exporter with the extracted directory, a new output directory and the row's UTC date:

   ```sh
   node bench/placement/trend-export.mjs /path/to/host /path/to/output --date YYYY-MM-DD
   ```

3. It verifies the transfer, applies the [versioned screen](../trend-screen.mjs) and
   prints publication steps. A refusal needs inspection, not a hand-edited manifest.
   Check the row and receipts in `export/trend-<date>/` and verify `files.sha256` there.
   Publish **only** the screened `trend-<date>.tar.gz` with `release-body.txt`. Check
   the download against the digest in `tag-message.txt`. In a detached checkout of the
   measured head, commit just the contents of `git/` at the root (including ignored
   receipts), annotate the evidence tag with that message and push only that tag.
   Open the row PR with the row from `run/row.md`. The exporter publishes nothing.

A row's figures are read from the run's directory, each part's `results` as the kit leaves
them. The tag `evidence/trend-<the run's date>` keeps the reports, per-placement summaries,
plan, row, answer-check results and run logs. Raw captures and per-turn logs go in an archive
outside Git, in a store the maintainer chooses (currently [corten-evidence](https://github.com/corten-run/corten-evidence)).
The tag's README records the archive's download location and SHA-256, as
[Benchmark results](../../../CONTRIBUTING.md#benchmark-results) requires. The tags for
2026-11-26 and 2026-12-03 predate this archive arrangement.

Check the archive SHA-256 against the evidence tag before extraction and restore
omitted probe inputs as the tag directs. On a copy of a pre-v2 part, use
`node bench/placement/report.mjs --legacy <results dir>` or add
`--recompute-digest` to check the digest without writing. This explicitly selects
main's historical checks, not v2 guarantees. Use the original kit for a digest
that predates a report format change. New trend runs accept only sealed-v2.

| run | base | head | workloads: lower bound to bound, `main` against the release | reading |
| --- | --- | --- | --- | --- |
| 2026-12-31 | v0.8.0 [`42292a84c`](https://github.com/corten-run/corten/commit/42292a84c1a119fad434e5fc0660c6e82065c2d2) | [`28736569e`](https://github.com/corten-run/corten/commit/28736569ef7941a16c988f1ffb4d305e9f6eb458) | `plain` not read: the pilot did not size K for the gated part; `unstaged` -0.91% to -0.16%, median -0.70%, K = 35, A/A resolved<br>Previous head (2026-12-30, [`60b9ea013`](https://github.com/corten-run/corten/commit/60b9ea013ff8eb736268950fcb4b6776ce5aeced)): `plain` -0.38% to +0.25%, median -0.16%, K = 53, A/A resolved; `unstaged` -0.81% to +0.11%, median -0.29%, K = 21, A/A resolved | Release: not read: `plain`<br>Previous head: no rise above +0.50% shown |
| 2026-12-30 | v0.7.2 [`1c5427afa`](https://github.com/corten-run/corten/commit/1c5427afa28656eea06b7c5cfeeab6844b510a20) | [`60b9ea013`](https://github.com/corten-run/corten/commit/60b9ea013ff8eb736268950fcb4b6776ce5aeced) | `plain` +0.85% to +1.50%, median +1.17%, K = 28, A/A resolved, answers differ as recorded; `unstaged` not read: the pilot did not size K for the gated part<br>Previous head (2026-12-23, [`d7ba133c9`](https://github.com/corten-run/corten/commit/d7ba133c9f929ec71b6db745e5b92b47db789505)): `plain` -0.11% to +0.71%, median +0.18%, K = 42, A/A resolved, answers differ as recorded; `unstaged` -0.50% to +0.39%, median -0.25%, K = 26, A/A resolved | Release: not read: `unstaged`<br>Previous head: no rise above +0.50% shown |
| 2026-12-23 | v0.6.0 [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | [`d7ba133c9`](https://github.com/corten-run/corten/commit/d7ba133c9f929ec71b6db745e5b92b47db789505) | `plain` -0.89% to -0.39%, median -0.64%, K = 11, A/A resolved, answers differ as recorded; `unstaged` -0.69% to +0.32%, median +0.02%, K = 11, A/A resolved<br>Previous head (2026-12-22, [`6f9c562ea`](https://github.com/corten-run/corten/commit/6f9c562ea181e8c0319b916b88441c8e40febd91)): `plain` -0.82% to +0.49%, median +0.06%, K = 13, A/A resolved; `unstaged` -0.10% to +0.73%, median +0.32%, K = 8, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |
| 2026-12-22 | v0.6.0 [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | [`6f9c562ea`](https://github.com/corten-run/corten/commit/6f9c562ea181e8c0319b916b88441c8e40febd91) | `plain` -0.59% to +0.09%, median -0.38%, K = 26, A/A resolved, answers differ as recorded; `unstaged` -0.02% to +0.82%, median +0.15%, K = 13, A/A resolved<br>Previous head (2026-12-20, [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6)): previous head is the release commit; read from the release pair | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |
| 2026-12-20 | v0.5.0 [`6ab6a7d69`](https://github.com/corten-run/corten/commit/6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe) | [`7ac04ffbc`](https://github.com/corten-run/corten/commit/7ac04ffbc3d53ccda1479daab908396d757c1ee6) | `plain` -2.69% to -1.99%, median -2.34%, K = 53, A/A resolved, answers differ as recorded; `unstaged` -1.95% to -0.87%, median -1.39%, K = 21, A/A resolved<br>Previous head (2026-12-15, [`6ab6a7d69`](https://github.com/corten-run/corten/commit/6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe)): `plain` -4.35% to -2.82%, median -3.64%, K = 49, A/A resolved, answers differ as recorded; `unstaged` -1.87% to -1.15%, median -1.65%, K = 21, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |
| 2026-12-15 | v0.4.0 [`0b961beb8`](https://github.com/corten-run/corten/commit/0b961beb8a5537f2de275a64f3bac686b011f489) | [`6ab6a7d69`](https://github.com/corten-run/corten/commit/6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe) | `plain` -0.72% to +0.07%, median -0.23%, K = 42, A/A resolved; `unstaged` -0.97% to -0.20%, median -0.62%, K = 30, A/A resolved<br>Previous head (2026-12-14, [`0b961beb8`](https://github.com/corten-run/corten/commit/0b961beb8a5537f2de275a64f3bac686b011f489)): `plain` -0.36% to +0.21%, median -0.01%, K = 51, A/A resolved; `unstaged` -0.24% to +0.42%, median +0.11%, K = 21, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: no rise above +0.50% shown |
| 2026-12-14 | v0.3.2 [`124aafa8c`](https://github.com/corten-run/corten/commit/124aafa8c937672c9bdc8f856751e51b8bb8a7ec) | [`0b961beb8`](https://github.com/corten-run/corten/commit/0b961beb8a5537f2de275a64f3bac686b011f489) | `plain` -9.06% to -8.00%, median -8.63%, K = 8, A/A resolved, answers differ as recorded; `unstaged` -9.27% to -8.80%, median -9.20%, K = 13, A/A resolved<br>Previous head (2026-12-10, [`940e4df7f`](https://github.com/corten-run/corten/commit/940e4df7f97254624cc2f5b06c687a49f13ae02f)): `plain` not read: answers differ from the previous head; `unstaged` -0.84% to +0.79%, median +0.06%, K = 11, A/A resolved | Release: pass: no rise of +2.00% shown<br>Previous head: not read: `plain` |
| 2026-12-10 | v0.3.2 [`124aafa8c`](https://github.com/corten-run/corten/commit/124aafa8c937672c9bdc8f856751e51b8bb8a7ec) | [`940e4df7f`](https://github.com/corten-run/corten/commit/940e4df7f97254624cc2f5b06c687a49f13ae02f) | `plain` -7.78% to -6.97%, median -7.43%, K = 62, A/A resolved, answers differ as recorded; `unstaged` -8.74% to -8.12%, median -8.38%, K = 37, A/A resolved | pass: no rise of +2.00% shown |
| 2026-12-03 | v0.3.1 [`907da923b`](https://github.com/corten-run/corten/commit/907da923b9088fde5f433be20d61613e41d91777) | [`380ead3e1`](https://github.com/corten-run/corten/commit/380ead3e1af3b3a5dd54561882cfe887e2ddd688) | `plain` not read: the gated part was not resolved: plain-pilot/results sizes no K for plain: the workload is not read across placements under this plan; `unstaged` -1.67% to -0.78%, median -1.26%, K = 26, A/A resolved | not read: `plain` |
| 2026-11-26 | v0.2.0 [`a833b4e3e`](https://github.com/corten-run/corten/commit/a833b4e3e55033c5fa179f50cb9291d190aeedfb) | [`056aba61c`](https://github.com/corten-run/corten/commit/056aba61c56cce4b2672b8f299b4961e476654ef) | `plain` -6.53% to -5.77%, median -6.17%, K = 60, A/A resolved, answers differ as recorded; `unstaged` -1.84% to -0.96%, median -1.62%, K = 28, A/A resolved | pass: no rise of +2.00% shown |
