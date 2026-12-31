# Releasing Corten

Maintainers own the release decision, approval and verification. Every published crate in
`crates/` ships at the same workspace version on crates.io; the examples have `publish = false`.
The [Release workflow](../.github/workflows/release.yml) also publishes the prebuilt `corten` command
on GitHub.

## Readiness checkpoints

At each checkpoint, compare the candidate on `main` with the last published release. Skip when
there is nothing useful to ship, a gate below is not met, or no maintainer can approve the run
and verify its outputs. A checkpoint is a decision, not a deadline or a publish trigger.

**Proposed cadence, pending maintainer approval:** try Tuesday and Thursday checkpoints for
four weeks. Then review fix-to-release delay, maintainer effort and follow-up regressions before
keeping or changing the cadence. No schedule is in effect until approved.

1. Resolve known applicable P0/P1 defects and address regressions against the last release. For
   each known regression, fix it, leave the change out, or record why its user impact is acceptable;
   that last option does not waive an applicable P0/P1. Backlog priority alone is not a release
   gate: a P1 enhancement or administrative issue does not block a candidate it does not affect.
2. Require passing [checks](../CONTRIBUTING.md#checks), [independent review](../CONTRIBUTING.md#review)
   and [performance evidence](../CONTRIBUTING.md#pull-requests) where a change affects rendering,
   the runtime or the request path. Apply these to the changes being shipped, not only the
   version bump. A necessary correctness, security, privacy or reliability fix can ship with an
   [accepted performance cost](../CONTRIBUTING.md#accepting-a-correctness-cost). Record the decision
   for the candidate and link the recovery issue in the release-preparation pull request, or
   keep the record private under [Urgent patches](#urgent-patches). This does not waive review,
   required checks, candidate-versus-tag evidence below, publication approval or any applicable
   P0/P1 defect. For a release from `main`, take the
   [standing trend](../bench/placement/trend/README.md) row for the candidate against the last
   release's tag. New runs use K = 69 for `plain` and 49 for `unstaged`, without a pilot.
   Normally every workload in that comparison must be read, its A/A must resolve below
   +1% both ways, and no lower bound may reach +2%. Read older rows under their saved plans.

   At the release checkpoint, read the previous-head reading in every trend row of the
   interval, through the candidate's row inclusive. The interval starts after the row the last
   release from `main` kept for its candidate; a patch from a release tag reads no row and
   starts no interval. Where that release kept no row, start at the first row whose run
   completed after its tag was created. Completion decides, not the row's date, which is the
   run's start: compare the end instant in UTC recorded with the run's evidence against the
   tag's creation time, and include a row with no such record. The 2026-11-26 row started at
   18:03 UTC, before `v0.3.0` was tagged at 22:30 UTC, and ended at 00:52 UTC the next day, so
   it falls after `v0.3.0`. A row in the interval counts with its whole previous-head reading,
   even when the row it was compared with falls before the interval. Do not skip intervening
   rows that name a different release baseline.

   Check each reading's predecessor against the published history. The row it names must be
   the row directly below it on the trend page of a freshly fetched `origin/main`, with the
   candidate's row placed by its date if it is not published yet: the same date and the same
   full head SHA. For a row that says it has the same head as its predecessor, the row below it
   must have that date and a full head SHA equal to this row's own. A reading that names any
   other row, a same-head claim whose predecessor's SHA differs, or a claim of no previous row
   while one is below it, was taken against the wrong head: treat it as unread. `trend.mjs`
   refuses a page that lacks a row `origin/main`'s page has when it starts, but cannot see a
   row published during its run.

   Each required comparison must pass for every workload, or have a recorded maintainer
   decision in the release record for each exception: accept a flag (a lower bound strictly
   above +0.5%) with a linked recovery issue, or accept an unread workload with the reason.
   A later row never clears an earlier row's flag or unread reading. A row with no
   predecessor or the same head as its predecessor needs no previous-head comparison and
   is not a pass for any other row. If a historical row lacks a comparison it would have
   needed, treat it as unread; do not infer it from release-relative figures. A row whose
   previous head is the release commit, read from the release pair, has that comparison: its
   release pair is the previous-head pair, read under the previous head's rule.

   The candidate's row must name that exact commit and release tag, except for the
   preparation-only allowance below. Keep the row and its receipts with the release record
   before tagging; do not advance the candidate by merging its results into `main` first.
   Publish the row to the trend page
   separately. Request Cost's counts do not replace the row. An unread release comparison
   may be taken again on a later date only if no workload was flagged; keep both rows.

   For an urgent patch prepared on `main` or a fix there with an accepted correctness cost, still
   take and record the row. An unread or flagged row goes to the maintainer for a recorded
   decision rather than automatically blocking release. For an accepted correctness cost, the
   exception covers only the cost accepted under the correctness-cost policy; unrelated findings
   still block. If the patch cannot wait for the turns to finish, record the row as unread at the
   decision and attach its result when it finishes. Record why shipping without a pass is
   necessary, with the evidence and follow-up as above. If a row finishes after shipping and is
   flagged, open the performance follow-up. For an embargoed fix keep the row, receipts,
   decision and follow-up in the private record until disclosure.

   For a patch from a release tag, use
   [Request Cost's release comparison](../bench/request-cost/README.md#compare-a-release-with-its-candidate)
   of the candidate and the last release's tag and record both commits and the results in the
   release record, or record that its probe does not build against that tag. Compare only
   equivalent rows. For an intentional wire change, give both checked expectations and why
   the row was not compared. An unexplained missing or different answer, missing figure, or
   failed tool is incomplete evidence, not a release comparison. Report a `sameProbeInconsistent`
   row as a disagreement between counts of identical probes, not a release regression. A case
   that counts over 2% more reopens [Choice 76](design.md#choice-counted-or-measured); it
   does not by itself establish a regression in cycles.
3. Make the changelog explain what users get and what they need to do. Ship related breaking
   changes as one coherent upgrade, with updated guides and migration steps, not successive
   releases that leave users between APIs. Before 1.0, a release that changes the API bumps the
   minor version; a compatible fix can ship in a patch release.
4. For a minor release, look among the [open issues](https://github.com/corten-run/corten/issues)
   for a simplification that would save repeated work. If any need a decision, take the one
   with the clearest cost. On that issue, name who will do it and when, explain why to keep what
   exists, or say what would make it worth revisiting. The cleanup need not block the release.

### Urgent patches

Do not wait for a checkpoint for a security vulnerability, data loss, broken installation or
another serious regression in a published version. Keep the candidate focused on the fix; an
unrelated P1 need not delay it, but review, checks and human approval still apply. The fix ships
as a patch of the newest published minor version, as [SECURITY.md](../SECURITY.md#supported-versions)
promises for security fixes. If `main` has no unshipped API changes, prepare the patch on `main`.
If it does, do not ship them in a patch: prepare the patch from the newest release's tag with only
the fix ([Patch from a release tag](#patch-from-a-release-tag)).

For a [privately reported vulnerability](../SECURITY.md), develop and review the fix in the
advisory's temporary private fork and run applicable checks privately before merging. Merge from
the [GitHub advisory page](https://docs.github.com/en/code-security/tutorials/fix-reported-vulnerabilities/collaborate-in-a-fork#merging-changes-in-a-security-advisory),
not from a public pull request. Verify the fix is on `main` and the release candidate passes the
normal gates. Publish the advisory only after the fix is on `main` and the maintainer approves
publication. Coordinate disclosure with the fixed release so users know what to install.
While a fix is embargoed, record any accepted performance cost, its evidence and a recovery
task in the private advisory before merge. This satisfies the follow-up requirement without
opening a public issue or linking private details from a public pull request. After coordinated
disclosure, open and link the public performance follow-up using only details cleared for
publication.

## Prepare the candidate

1. Check that every crate in `crates/` is already on crates.io and that its publishing and
   ownership settings match [the safeguards below](#publishing-and-ownership). For a crate not
   yet on crates.io, plan the [bootstrap](#before-a-release-that-adds-a-crate) before proceeding.
   Open its temporary token window only after validating the candidate and before pushing the tag.
2. Open one release-preparation pull request. Set `version` in `[workspace.package]` and the same
   exact requirement (for example `version = "=0.4.0"`) on every `corten*` entry in
   `[workspace.dependencies]` in `Cargo.toml`. A published sibling needs the crate it was built
   with, not a newer compatible release already on the registry. CI checks the requirements
   before verifying the actual package tarballs. Update
   `Cargo.lock` and the benchmark app lockfiles that build from `crates/`: `bench/catalog/corten`
   and `bench/marketplace/corten` (built with `--locked`) and `bench/live/apps/corten`.
   `cargo metadata --manifest-path <app>/Cargo.toml` rewrites an app's lockfile. Update
   `crates/corten/tests/openapi.json` (the test that checks it rewrites it) and the README's Status where the version shown there changes.
3. Run `node scripts/changelog.mjs release X.Y.Z YYYY-MM-DD` with the release version and date.
   It puts fragments starting with `**Breaking:**` first, then the rest, in filename order within
   each group. It moves any inline Unreleased entries after them without reordering and keeps the
   pending-notes link under `## Unreleased`. It moves the previous release to
   `docs/changelog/X.Y.Z.md` and adds its link under `## Release archive`.
   The archive preserves the release text and its line endings, but its relative links are
   rewritten for that folder, and it ends with one newline instead of the blank lines that
   separated sections in the index.
   If archive creation succeeded but the index is unchanged after a failure, rerun the same
   command. It reuses byte-identical archives and refuses to overwrite a differing archive.
   It names the notes that link no issue, pull request or advisory: where one is public, add the
   link in the new section of `CHANGELOG.md`.
   Review the changelog diff and include the archive and fragment deletions in the preparation
   pull request. Repoint links that named the moved headings in `CHANGELOG.md`; `npm run check`
   checks anchors in both the current changelog and archives, accepting known anchors and skipping
   unmatched ones only if the target file has a heading whose anchor cannot be determined.
   Check the new section contains any upgrade instructions. Get the preparation pull request
   independently reviewed and merge after its required checks pass.
4. Record the resulting commit SHA on `main`. Confirm the release gates against that exact
   commit, including green CI, a passing
   [long HTTP/1.1 differential gate](design.md#choice-own-http1) on that `main` tip,
   the workspace publish dry run in the checks, the trend evidence from
   [Readiness checkpoints](#readiness-checkpoints), and `node scripts/changelog.mjs --check-release`
   from a clean checkout of that SHA. For the trend only, a row on the preparation merge's
   first parent may stand for the candidate if the preparation PR changed no request-path
   code or other input that could change the standing workloads' measurements. Record both
   SHAs and why the row still applies. The command
   fails if any fragments or inline Unreleased entries remain. The pending-notes link may stay.
   If a fragment or an inline entry lands after collection, rerun preparation from the updated
   base. If preparation already merged, restore its consumed fragments and prior inline
   Unreleased entries, remove its untagged version section (leaving the archive and its links
   alone), and rerun step 3 in a follow-up preparation PR, keeping any notes that arrived since
   the original cut. A check on the pull
   request head or a later tip is not a check on this candidate. If the candidate changes,
   repeat validation on the new SHA before tagging it, except for the trend allowance above.

### Patch from a release tag

Use this only for an urgent patch when `main` has unshipped API changes. It is a short-lived
branch for one patch, not a maintained release branch.

1. Merge the fix to `main` first (for a private advisory, from the advisory page as above).
2. Create a branch for the new patch version `X.Y.Z` from `vX.Y.W`, the tag of the newest
   published release (the latest patch of the newest minor version), and push it:
   `git switch -c patch/X.Y.Z vX.Y.W` and `git push origin patch/X.Y.Z`.
3. Open the release-preparation pull request against that branch. Cherry-pick the fix from
   `main` (`git cherry-pick -x <fix-commit>`) and apply steps 2 and 3 above to the files the patch
   tree has (a lockfile or example added on `main` since the tag is not added). For step 3, put
   only the fix's own note in `changelog.d/`, even if it was inline on `main`. If the tag
   predates the fragment script, put that note under `## Unreleased` in `CHANGELOG.md` instead,
   rename the heading to `## X.Y.Z (YYYY-MM-DD)`, and put a new empty `## Unreleased` above it.
   Also carry `main`'s `SECURITY.md` (the tag's may name an older supported version) and its current
   `.github/workflows/release.yml` and the scripts it runs, including the current
   `scripts/changelog.mjs` for its pending-notes check, with `scripts/changelog.test.mjs`, since the
   tag's own test may expect an older script. GitHub runs the workflow as the
   tagged commit has it, so an older tag's workflow would publish without the attestation and
   checksum gates the [verification](#verify-what-users-received) below expects.
   Keep the tag's own `ci.yml`, which `release.yml` calls: it checks the tree it was written
   for, and `main`'s expects files the tag lacks. If `release.yml` needs anything from `ci.yml` the
   tag's copy lacks, add only that to the patch branch's `ci.yml`, reviewed in the same pull
   request, so the fix still ships as the patch `SECURITY.md` promises. It gets the same review and
   checks; CI runs on pull requests to any branch.
4. Record the merged commit's SHA on the patch branch as the candidate. At that SHA, confirm
   `git diff origin/main CANDIDATE_SHA -- .github/workflows/release.yml` prints nothing and
   `git diff vX.Y.W CANDIDATE_SHA -- .github/workflows/ci.yml` prints nothing beyond what step 3
   added. Run `node scripts/changelog.mjs --check-release` and the
   [patch candidate checks](#patch-candidate-checks) at that SHA. The Release run still reuses
   CI on the tagged commit before anything publishes. Confirm `vX.Y.W` is still the newest
   published release: check the [`corten-run` versions on crates.io](https://crates.io/api/v1/crates/corten-run/versions)
   and take the highest version that is not yanked. This is the framework package users install. If a
   newer minor shipped meanwhile, patch from its tag instead. Prepare one release at a time, so a
   patch and a minor are never tagged in parallel. Then [publish](#publish) that SHA.
5. After the release, add its versioned section to `main` in a pull request, keeping only the
   newest release in `CHANGELOG.md`. Move the older section into its own `docs/changelog/X.Y.Z.md`,
   following the archive rule in [Prepare the candidate](#prepare-the-candidate), and link it
   under `## Release archive` in version order. Remove the
   fix's pending entry from `changelog.d/` (or from `## Unreleased` if it was an inline entry)
   so it is not released twice.
6. Confirm that the live site names the patch version, as step 4 of
   [Verify what users received](#verify-what-users-received) describes. Its served heat is a commit
   on `main`; the patch tag itself is not. Record the run and the live-site result on step 5's pull request.

### Patch candidate checks

CI does not start on a patch branch push. If the candidate's CI supports the `candidate` input,
dispatch its read-only preflight instead of running the same matrix locally:

```sh
gh workflow run ci.yml --ref patch/X.Y.Z -f candidate=CANDIDATE_SHA
```

Omit `base`, which is only for `main` dispatches. Confirm that the workflow and its
`patch-preflight` job both succeeded for the requested SHA. It checks the branch tip before
and after the ordinary Rust, MSRV and browser gates, including the locked package dry run,
without creating a tag or accessing the release environment. If the branch moves, dispatch
for the new candidate after review. For a retry at the same SHA, dispatch fresh or use
**Re-run all jobs** so both tip checks run; rerunning selected or failed jobs alone may reuse
the earlier admission check.

If the candidate's CI predates the `candidate` input, run the applicable
[checks](../CONTRIBUTING.md#checks) from the candidate's tree locally on the exact merged SHA.

## Publish

Before every tag push, check that the protected `release` environment exists, has at least one
required reviewer and allows deployments only from tags matching `v*`:

```sh
gh api repos/corten-run/corten/environments/release --jq '.protection_rules'
gh api repos/corten-run/corten/environments/release/deployment-branch-policies --jq '.branch_policies'
```

The first must list a `required_reviewers` rule with a reviewer and a `branch_policy` rule; the
second must list exactly one policy, `v*` with type `tag`, and nothing else (a branch policy or a
broader pattern would let something other than a release tag deploy). If either command fails
(a 404 means the environment is missing), any rule is absent, or there is another policy, stop
and do not push the tag. GitHub creates an environment a
workflow names without protection rules, so `publish` would run with no approval. A repository
admin restores the protection first.

For a candidate prepared on `patch/X.Y.Z`, run
`git ls-remote --exit-code origin refs/heads/patch/X.Y.Z` with the actual patch ref immediately
before tagging. Stop if the remote lookup fails or returns a SHA different from `CANDIDATE_SHA`.

Then replace `X.Y.Z` and `CANDIDATE_SHA` below, tag the validated commit explicitly and push
only that tag:

```sh
git tag -a vX.Y.Z CANDIDATE_SHA -m "Corten X.Y.Z"
git push origin vX.Y.Z
```

1. The tag push starts `Release`. It reuses `CI`; its `version` job checks the tag against the
   `corten-run` version, refuses a tagged commit with pending fragments and extracts the
   matching, nonempty `CHANGELOG.md` section. After both jobs pass, `binaries` builds the five
   locked release binaries and uploads their archives:
   Linux musl x86_64 and aarch64, macOS x86_64 and aarch64, and Windows x86_64.
2. `attest` signs build provenance in a separate job that builds nothing; the archive builders
   do not hold an OIDC token. `verify-archives` requires exactly the five expected archives,
   verifies each attestation against this workflow, commit and tag, and produces `SHA256SUMS`
   and its digest. Failure stops the run before publish approval.
3. A maintainer who is a required reviewer of the protected `release` environment confirms the
   run is for the validated SHA and tag, the upstream jobs passed, and the publishing settings
   are right for this run. Only then approve. `publish` authenticates through
   `rust-lang/crates-io-auth-action` unless `CARGO_REGISTRY_TOKEN` is set for a new-crate
   bootstrap, and runs `cargo publish --workspace --locked` in dependency order.
4. After `publish` succeeds, `github-release` checks the downloaded `SHA256SUMS` against the
   digest from `verify-archives` and the archives against exactly the checksums it lists. It
   creates the GitHub release with those archives, `SHA256SUMS` and the extracted release notes.
   If the section exceeds 125,000 bytes, the workflow attaches `CHANGELOG-X.Y.Z.md` and links to
   it and the tagged changelog from the notes instead.

## Verify what users received

These are maintainer checks after publication, not jobs in the workflow. A green run is not a
substitute for checking the public outputs.

1. On crates.io, confirm that every published workspace package has the expected version and
   it is not yanked: currently `corten-run`, `corten-macros`, `corten-cli`, `corten-feed`,
   `corten-protocol`, `corten-cluster` and `corten-ui`.
2. Check that the GitHub release is public, is on the expected tag and has the expected notes
   and any notes attachment. Download all five CLI archives and `SHA256SUMS` from that release.
   Check the file list against the workflow's `ARCHIVES` and run
   `sha256sum --check --strict SHA256SUMS` with all five present. Follow
   [Verify a prebuilt binary](guide/getting-started.md#verify-a-prebuilt-binary)
   for each archive, adding `--source-digest <candidate-sha>` to the attestation check. The
   checksum detects changed bytes; only the attestation identifies the build. Extract the
   verified archives and run `corten --version` on matching platforms to confirm the binaries
   run and report the release version. Record which targets were run; a checksum is not a run
   on that platform. `cargo binstall` checks HTTPS only, not this provenance
   ([Choice 49](design.md#choice-release-verification)).
3. In a clean directory outside the checkout, install the published CLI with
   `cargo install corten-cli --version X.Y.Z --locked --root ./release-check`. Use the installed
   binary from `release-check/bin`, not a copy already on `PATH`, and check `corten --version`.
   Run `corten new release-smoke` without `--corten-path`. In the generated app, resolve the
   release with `cargo update -p corten-run --precise X.Y.Z` and confirm `Cargo.lock` has the
   expected crates.io versions of the Corten packages it uses. Run `corten check` with
   [supported TypeScript](guide/getting-started.md#install-and-create-an-app) and no skips.
   Then build the app's image with a profile, with the script from
   [A profile-guided build](guide/deploy.md#a-profile-guided-build) saved in the app as
   `train.sh`: `docker build --progress=plain --build-arg PROFILE_FROM=train.sh .`. This is the one place the
   Dockerfile's install line runs as written, since it names the release just published: the
   build fails if that release's `corten build` has no `--profile-from`, and its output names
   the four steps of a profiled build when it has.
4. The site names the last published release, from a deploy the [Site drift workflow](../.github/workflows/site-drift.yml)
   starts when the Release run ends. That deploy fails unless the live site names the release it was
   built with. Once it is done, run the check again, since GitHub starts none after a deploy a
   workflow started: `gh workflow run site-drift.yml`. Confirm that it passed and that the live site
   names the new version; if a deploy already running at the publication kept the old one, this
   check starts another.
   For a release prepared from `main`, also confirm that its served heat is the candidate commit or
   a later commit on `main`. Record the candidate SHA, run, version and live-site result in the
   release-preparation pull request. Treat a missing or failing output as incomplete and use the
   recovery below.

## Recover a failed release

First record the run, tag, failed job and versions actually visible on crates.io. Check for
registry indexing delay before concluding an upload did not reach the registry. Do not announce
completion while a registry package or a release asset is missing.

- **Nothing published:** for a transient failure, [rerun the failed jobs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs)
  on the same SHA and tag, with approval when requested. If the release adds a crate, its
  bootstrap exception was closed after the failed run, and a rerun without the secret would use
  trusted publishing, which cannot publish the new crate. Never rerun such a release that way:
  first get the maintainer's approval to reopen the exception, repeat bootstrap steps 1 and 2
  with a new short-lived token, rerun, then close it again (step 4) whatever the outcome. If
  source or workflow code needs a change, prepare and validate a new candidate at an unused
  version and tag; do not move the pushed tag.
- **Only some crates published:** do not rerun `cargo publish --workspace --locked` expecting it
  to skip existing versions, or finish with ad hoc local uploads. Fix the cause, prepare the
  next coordinated version (normally a patch) and release it through the same gates. Record
  which versions escaped and consider yanking only where they are unsafe or unusable.
- **All crates published, GitHub release or assets missing:** if `publish` succeeded and the
  release does not exist, rerun only `github-release` for the same tag if its verified artifacts
  are still available. If `publish` failed despite the uploads, the workflow cannot reach
  `github-release`; use a corrective version rather than bypassing the failed job.
  If the release already exists and GitHub permits asset repair, a maintainer may approve
  attaching only the missing, original verified assets from that run. Check the checksum
  file's digest against the run's verified digest and verify archive checksums and provenance
  first. If the failed upload left a draft, publish it only with maintainer approval after
  checking the tag, notes and complete asset set. Do not overwrite an existing asset with
  different bytes. If the original verified bytes are unavailable or the release cannot be
  repaired, cut a corrective version. Repeat the public verification after recovery.
- **Defective release:** document the affected versions, impact and upgrade or mitigation.
  Publish a corrective release; crates.io versions cannot be overwritten, and a public tag is
  not moved. With maintainer approval, yank an affected crate version
  (`cargo yank --version X.Y.Z <crate>`) when new resolutions must avoid it, for example for data
  loss, a serious security defect or a broken build. Check the effect on dependent Corten crates;
  prefer making the fixed version available first when safe. A yank does not remove the crate
  or update existing lockfiles; users still need the mitigation or upgrade
  ([Cargo's yank behavior](https://doc.rust-lang.org/cargo/reference/publishing.html#cargo-yank)).

## Publishing and ownership

Every published crate has one trusted publisher (GitHub, repository `corten-run/corten`,
workflow `release.yml`, environment `release`) and accepts trusted publishing only after any
new-crate bootstrap. Only that workflow, approved in the protected environment, publishes
routine versions. Keep both a user owner and the `github:corten-run:maintainers` team as
owners, so publishing or yanking does not depend on one account. Team owners cannot change
crate ownership; that stays with user owners.

The framework's package is `corten-run` and its library is `corten` (`[lib] name` in
`crates/corten/Cargo.toml`), so apps and the paths `corten-macros` generates still name it
`corten`. The `corten` name on crates.io is someone else's placeholder; crates.io does not
transfer it without its owner
([#835 The main crate cannot be published: corten on crates.io is an empty 2022 placeholder, so choose its package name (corten-run) or wait for crates.io](https://github.com/corten-run/corten/issues/835)).
If crates.io frees the name, take it only so no one else can, and keep publishing `corten-run`:
moving back would be a second rename for every app. The `corten` command still reads an app's pin
under the old name (`PACKAGES` in `crates/corten-cli/src/pin.rs`).

### Before a release that adds a crate

crates.io allows trusted publishing only for a crate that already exists. A first publication
needs a one-time API token. The maintainer approves this exception and the same release gate
still applies. Prepare the candidate before opening the token window.

1. Sign in to crates.io with the GitHub account that will own the crates (an admin of
   `corten-run/corten`). Confirm that the `release` environment has a required human reviewer.
   In that environment only, add the secret `CARGO_REGISTRY_TOKEN`: a crates.io token with
   `publish-new` and `publish-update` scopes, expiring in a few days.
2. Allow token publishing temporarily on each already-published crate in the release. With
   the secret set, the workflow skips trusted-publishing authentication and uses that token for
   the entire workspace, not only the new crate. A crate set to trusted publishing only would
   refuse it and could stop the run partway through.
3. Follow [Publish](#publish) with the protected environment approval. Check what actually
   reached crates.io, even if the run failed. For each newly published crate, set the trusted
   publisher above. Correct or remove any wrong publisher on existing crates as well. If the team
   is missing as an owner, add it while keeping a user owner:
   `cargo owner --add github:corten-run:maintainers <crate>` with a `change-owners` token.
   crates.io adds a team only for a member of it and only after crates.io has been granted access
   to the `corten-run` organization on GitHub.
4. Restore trusted-publishing-only on all affected crates, including any newly published ones,
   delete the environment secret and revoke the bootstrap token. Close the exception even on a
   failed run. A retry reopens it only with the maintainer's approval, as
   [the recovery procedure](#recover-a-failed-release) describes. Later routine releases use
   trusted publishing with no stored token. Finish the public verification above.
