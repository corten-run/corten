# Contributing to Corten

Thanks for helping. Open an issue to discuss a change before a large pull request; a small fix
can go straight to a pull request. Every change follows the [values](README.md#values), and
when two conflict, the order given there decides. A change that adds a dependency or a new
concept needs a reason a smaller change cannot meet. The checks below prove a change builds and
its tests pass; the [review](#review) decides whether it should land.

## Layout

```text
crates/
  corten/            The framework: App, Req, html!, components, the HTTP server, the runtime (js/corten.js)
                     Put new crate-level tests in the area's file under crates/corten/src/tests/.
  corten-macros/     html!, #[component], #[event], script!, messages!, tokens!, derives (Fields, Route), on proc_macro alone (no syn)
  corten-cli/        The corten command, standard library only
  corten-feed/       Live feeds: rows, numbered patches, replay, resume
  corten-protocol/   Wire types and Replica (the client side), no web or async dependencies
  corten-cluster/    One feed across instances: Postgres outbox, NATS JetStream relay
  corten-ui/         Optional headless components: number field, combobox, tabs, menu button
examples/watchlist/  A stock watchlist: live prices, news, alerts; scripts/smoke.mjs tests the runtime against it
examples/card-market/ A trading-card store (home, categories, item pages) with every production module on; smoke.mjs tests it
examples/seller-desk/ A seller's inventory desk: a client-heavy screen built with handlers
examples/listings-feed/ A seller's listings kept live by a feed on corten-cluster, served by several instances, and the failover benchmark; smoke.mjs tests the page
examples/ui-gallery/ corten-ui and every UI kit component; smoke.mjs tests them in a browser
examples/corten-site/ Corten's own site, a page that demonstrates itself, with the files that deploy it; smoke.mjs tests it
docs/              Guides (docs/guide), Choice index, rules and limits (design.md), surfaces (architecture.md),
                   ideas measured and left out (experiments.md)
  design/          One file per Choice (NNN-short-name.md). Add it to the index in docs/design.md.
skills/corten/     The agent skill for building apps on Corten
scripts/           Commands people type, and two files whose paths main's CI reads (benchmark-scope.mjs, benchmark-evidence-git.sh)
  checks/            What npm run check runs over the repository
  ci/                What only a workflow runs
bench/fullstack/     Historical marketplace implementations and diagnostic scripts; localization work differs
bench/marketplace/   Equivalent-localization marketplace v2, the nightly workload from official r17
bench/catalog/       Optional locale-neutral record detail and JSON diagnostic, with a separate baseline
bench/live/          Live updates to 10,000 clients in six frameworks, and the recovery journeys' apps
bench/nodelay/       Recorded results: a burst of small live events through nginx, with and without TCP_NODELAY
bench/request-cost/  Instructions and allocations a request costs over a socket, and the memory an idle connection holds
```

Dependencies of `corten`: `httparse` and `httpdate` (HTTP/1.x request heads and answer dates),
`http` (the HTTP types apps name as `corten::http`), `http-body` (the shared body trait),
`bytes` (bodies and multipart pieces),
`matchit` (the router's path matching) and `percent-encoding` (its parameters, and the escapes
in a route's query), `tokio`
(sockets, signals, timers), `socket2` (in Tokio's tree: the one kernel read the connection makes as it closes a TCP connection), `futures-util`, `pin-project-lite` (bodies and streams without
`unsafe`), `tower-layer` and `tower-service` (at the edges: `App::layer`, and `corten::Router` as a `Service`), `getrandom`
(CSP nonces), `zmij` (float digits), `memchr` (searching a multipart body for its boundary),
`form_urlencoded` (forms and other query strings), `serde`, `tracing` and `corten-macros` (no
dependencies). Hyper and its Tokio adapter are dev-dependencies for the HTTP/1.1 differential gate.
No web framework: [design Choice 25](docs/design/025-axum-router.md).
Optional: `serde`'s derive, `serde_json` and `serde_path_to_error` (`json`), `typeid` (`types`), `zstd`,
`brotli`, `flate2` (`compress`), `jiff` (`zones`), `corten-feed` (`feed`). Apps need no JavaScript dependencies; `package.json` here is tooling for
the framework itself.

## Tooling

Corten apps require TypeScript 6.0 or later. Framework CI pins the root `typescript` to 7.1.2,
npm's `latest` verified on 2026-12-21, and also type-checks `jsconfig.json` with TypeScript
6.0.3 installed outside the repository. `corten check` finds the compiler as it does for any
app: `node_modules/.bin/tsc`, then the PATH, with the minimum checked. The parser checks use
7.1.2's parser API, pinned exactly ([Choice 5](docs/design/005-handlers-checked-where-called.md)).

- Rust (stable; the supported floor is 1.89), with the `clippy`, `rustfmt` and `llvm-tools` components (`rustup component add llvm-tools`: the `corten` command's tests run a profile-guided build, which merges its profile with the toolchain's `llvm-profdata`). On Windows the tests run in Docker, because the host cannot link `windows-sys`.
- Node (use the framework CI version in [`.node-version`](.node-version)), for the runtime's
  type check, its minified build and the browser smoke tests: `npm ci`, then
  `npx playwright install chromium firefox webkit` (the core and `corten-ui` smoke tests run
  in all three).
- Docker, for the example images the smoke tests run against.
- For measuring (Pull requests, item 2): valgrind, on Linux or in the `rust:1-trixie`
  container after `apt-get update && apt-get install -y valgrind`, and for
  `bench/fullstack/count.mjs` a Linux host with `perf`, root and cgroup v2. [`bench/request-cost`](bench/request-cost/README.md)
  lists what it needs beside valgrind.

Use Cargo 1.100 or later when changing Rust dependencies. The checkout's `.cargo/config.toml`
asks Cargo to pass over registry versions published less than three days ago when resolving
dependencies. This gives a bad release time to be noticed and yanked, not a guarantee that old
versions are safe. It does not reject versions already in `Cargo.lock`, cover versions without a
registry publish time, or apply to an install from the registry (`cargo install corten-cli`);
`cargo install --path` and an app inside the checkout do read it. A new resolution fails when no
version old enough meets a requirement. Cargo 1.89 ignores the setting; Cargo 1.99.1 ignores it
with a warning.

<a id="waiting-period"></a>**Waiting period.** A refresh in any ecosystem takes only versions
published at least three days earlier, and, for ecosystems checked by hand, its pull request gives
each new version's publish time. [Comparison apps](#comparison-apps) that meet their conditions are
the exception for ordinary refreshes. Cargo enforces this through `.cargo/config.toml`. npm, PyPI,
NuGet, Hex, Packagist, RubyGems, Maven Central, the Go proxy, container registries and pinned GitHub
Actions are checked by hand. Unpinned OS packages installed at build time and the `stable` toolchain
installs are not covered. The wait gives a compromised or broken release time to be noticed and
pulled; it does not show that an older version is safe. A security fix under the conditions below is
the other standing exception. Elsewhere, an upstream fix with no advisory, for data loss or a broken
installation, waits too unless the maintainer authorized to make the merge decision approves
skipping the wait in its pull request. It then meets items 3, 4 and 6 below, with the upstream
release notes in place of the advisory, and its title and description say it skips the wait without
an advisory.

<a id="comparison-apps"></a>**Comparison apps.** A benchmark app of another framework takes a
release as soon as it is out: its packages, its runtime and its base images. No user is served by
these apps, no Corten release contains them, and an old competitor makes an unfair comparison. The
machine that builds them still needs guarding, so all of these must hold:

1. The app's packages are installed, built and run only in containers: in hosted CI, on the
   benchmark machine and locally, where an app's guide may show commands without one. Those
   containers get no credentials, no Docker socket, no writable mount of the checkout and no build
   cache shared with anything but comparison apps. Update the lock in one too and copy it out,
   except with `cargo update`, which runs no package code. The app's pages also run in the checks'
   Chromium, which may be on the machine itself or have the Docker socket; that is accepted.
2. Versions are pinned in the lock or manifest, and images by digest. The pull request gives each new
   version's publish time and names every new dependency and install script, from the resolved
   package list where the app has no lock. The reviewer reads the whole change.
3. The app's parity checks pass on the new versions. Run them locally where hosted CI does not.

For Cargo, set `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` for the one `cargo update` command in
the app's directory. The wait still covers the workspace, Corten's own benchmark apps, the benchmark
runner and its tools, GitHub Actions, and a version or image pin that must move together with one of
those. It also covers what does not meet item 1 in hosted CI today: Client Heavy's packages in
`bench/browser`, which are installed on the machine itself; the Next.js and Express apps, which test
steps install and run on the runner; and both Fullstack ASP.NET apps, which test steps build in a
writable mount.

<a id="security-fixes"></a>**Security fixes.** A version that fixes a published vulnerability
skips the wait when all of these hold:

1. An advisory from a source the package's publisher cannot write alone names the vulnerability
   and the fixed version: a GitHub-reviewed entry in the GitHub Advisory Database, a RustSec
   advisory, or an entry in the ecosystem's own advisory database (PyPA, Go vulndb, RubySec). A
   repository advisory, CVE or release note from the project alone does not count until one of
   those has published it.
2. You take the fixed version the advisory names, or a later release in the same line that is
   itself past the wait, not simply the newest release.
3. The release checks out against its source. It is tagged in the project's own repository and,
   where the registry records a publisher or provenance, was published by an account that published
   earlier releases. The diff of the package as published (not only the repository) from the version
   you leave holds the fix and release bookkeeping only. The tag and publisher checks catch a new
   publisher, not a hijacked account; the diff review is what catches that. A new install or build
   script, a new dependency or a change the advisory does not explain sends the release back to the
   full wait, and the pull request says why. A runtime or base image (Node, Debian, OTP) whose
   security release bundles other changes qualifies instead as an image from the vendor's official
   namespace, pinned by digest, whose release notes name the advisory.
4. Only what the fix needs moves. For Cargo, set `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` for
   the one command `cargo update -p <crate> --precise <version>`; elsewhere, use the ecosystem's
   exact-version update. Read the whole lockfile diff. Other packages move only where the fixed
   version requires it, each to a version past the wait and named in the pull request; anything
   else that moves waits for an ordinary refresh.
5. The pull request title says it is a security fix. The description links the advisory, records
   the checks in item 3, and says which of Corten's code reaches the vulnerable path, or that none
   does.
6. The independent reviewer repeats the checks in item 3.

Start the fix the day the repository learns of the advisory (an alert, a scan or a report), and
merge it as soon as its review and checks pass. A move confined to the workspace `Cargo.lock` is a
[compatible lock refresh](#compatible-lock-refreshes) and is counted. A raised requirement is
outside that exception and is counted or measured by the kinds in [Pull requests](#pull-requests)
item 2, like any change. A miss can merge under [accepting a correctness
cost](#accepting-a-correctness-cost), including its recorded decision. When the vulnerable code is
reachable through a published Corten crate, also raise that crate's minimum version requirement past
the vulnerable releases and ship it as an [urgent patch](docs/releasing.md#urgent-patches). An app's own
`cargo update` already picks up the fix; the raised requirement keeps a vulnerable version from
staying in an app's lock when it updates Corten. If the fixed version needs a newer compiler,
[Choice 51](docs/design/051-msrv.md) is reopened in the same pull request; if the fix exists only
in a new major line, say so in Corten's security advisory and track the move. Benchmark apps,
examples and tools take the fix by the same rule and need no release; a
[comparison app](#comparison-apps) that meets its own conditions follows those instead.

<a id="compromised-releases"></a>**Compromised releases.** When a version in any of the
repository's locks, pins or images is reported malicious, or pulled because its publisher was
compromised:

1. Go back to the newest release published before the compromise began, or remove the dependency,
   in one pull request that merges as soon as its review and checks pass. That release needs no
   wait.
2. Find every CI run and image build that installed it since it entered a lock, and tell the
   maintainers which secrets those environments could read, so they can rotate them. Ask
   contributors and agents who built in that window to report it; the repository cannot find
   local builds itself.
3. Delete what was built from it: built images, the cache mounts of the builders that built them, and
   every CI cache saved while it was in a lock, not only entries that name it.
4. If a published Corten release shipped it (a release binary, or the `Cargo.lock` packaged with
   `corten-cli`), publish a [security advisory](SECURITY.md) and a patch release built without it,
   delete the affected binaries from their GitHub release and say so in its notes, and yank the
   affected `corten-cli` version on crates.io. If the site was deployed from a lock that held it,
   replace its machine through the Site machine workflow and rotate its deploy key. Raise a
   requirement only when a later clean release exists and the registry still serves the bad one.
5. Record the timeline, what ran it and what was rotated in an issue once the fix has merged.

A workspace `Cargo.lock` refresh also moves the standalone Corten benchmark locks
(`bench/catalog/corten`, `bench/marketplace/corten` and `bench/live/apps/corten`),
so each uses the workspace's locked version of a registry crate their trees share where the app's
own requirements allow it:
`cargo update --manifest-path <app>/Cargo.toml -p <crate>@<locked version> --precise <version>`,
then `cargo check --locked --manifest-path <app>/Cargo.toml`. A crate a benchmark manifest pins
exactly (`=`) keeps its pin, and any other divergence is named in the pull request rather than
forced.
The [counted refresh rule](#compatible-lock-refreshes) covers the workspace lock and these matching
benchmark lock moves; a benchmark lock refreshed on its own follows that benchmark's procedure.

CI sets `CARGO_BUILD_WARNINGS=deny` only on the stable, all-feature, all-target Clippy step
so Cargo lint warnings, including `unused_dependencies` and `unused_workspace_dependencies`,
fail the check without adding lint keys Rust 1.89 does not know. Cargo 1.100's
`unused_dependencies` lint does not cover dev-dependencies.
The stable Rust checks also run `cargo clippy --locked -p corten-run --all-targets -- -D warnings`
with default features, so the published crate's own default-feature test targets stay clean.

## Checks

Reproduce a bug locally when feasible and run the focused checks that exercise the change.
Before merge, cover every applicable check below. A successful hosted run for the current PR
head (or its test merge) counts for the commands it actually ran: link the run rather than
repeating those commands locally. Run applicable checks that CI does not cover separately and
report their results. A skipped step, a scoped no-op, or a run for another head is not evidence
for that check. Local results do not replace required GitHub checks. This changes neither the
review nor the release checks.

The `corten-run` library needs Tokio 1.53. CI checks that floor in the starter app it
generates outside the workspace: after the `compress-rust` check it runs
`cargo update -p tokio --precise 1.53.0` and `cargo check --locked -p corten-run --lib`
there. Only the starter's lock changes. The crate's own tests need no later Tokio than the
library and normally run with the workspace lock. To try their floor in a disposable
checkout, run `cargo update -p tokio --precise 1.53.0`.

A draft pull request runs only CI's `rust-checks` and `msrv`. The `smoke` groups (with
`npm run check` and the browser smokes), `rust-release`, `Request Cost`, `Catalog Contract` and
`Benchmark Evidence` skip it, and the required `rust`, `browser` and `request-cost` verdicts fail
on a draft's run, since a skipped required job would pass. Marking the pull request ready for
review starts a run with every check; a rerun of a draft's run is still a draft's run. If a
draft's run started just before marking it ready ends up cancelling the ready run, rerun all of
the ready run's jobs, which keeps it a ready run, or push again.

Hosted runners are shared by every run in the repository, and each push to a pull request cancels
its run and queues its checks again behind the others. A draft's push queues only the fast checks
above, so open a pull request as a draft and push to it as often as is useful while the work
changes. Run the focused local checks before marking it ready, and after that push a complete
change, such as a set of review fixes, rather than each step of one.

Native benchmark evidence controls also run in the separate
`Benchmark Evidence` workflow: `npm run check:groups:evidence:contracts` and `npm run check:groups:evidence:browser`.
On pull requests that are not drafts and pushes to `main`, its scope job starts the suites
only when the benchmark, tooling, workflow or committed source-custody inputs change. These inputs
include `docs/` (except the release archives in `docs/changelog/` and `docs/releasing.md`),
`crates/`, and the Cargo manifests and locks for the portable suites.
The native Linux job scopes separately to benchmark, scripts, tooling and workflow inputs.
Changes confined to the watchlist's browser helpers in `scripts/smoke/` run the browser
checks and portable evidence suites, but do not start the native benchmark fixtures.
A push that reaches scope with no usable base commit runs all Evidence jobs.
Evidence is not a publication gate; Release calls CI only.
They need Node 24 or later, the installed pinned Playwright Chromium, current Git,
and the full repository history.
The scope and portable jobs run on hosted Ubuntu 26.04. The portable jobs use the
existing Git-capable Noble Playwright image and serial test files;
they do not mount a Docker socket or qualify native framework images. The separate native
Linux job checks Mixed source mounts and JSON resource reads on disposable Docker fixtures.
Editing the author-side Request Cost reader or its unit test selects portable evidence but not
that native job. The browser suite runs a [Fullstack Browser](bench/fullstack-browser/README.md)
journey against a local test page and checks Client Heavy.
Neither portable nor kernel fixtures qualify a benchmark. Use the [remote runner guide](bench/REMOTE.md)
for remote groups, or run each group’s own local entry point.

`Catalog Contract` runs the harness and Corten parity for framework-only changes; app
changes run the harness and the affected apps, including consumers of shared drivers.
The Catalog guide (`bench/catalog/README.md`), the server dependency refresh note
(`bench/fullstack/server-refresh.md`), the workload overview
(`bench/workloads/README.md`), and the Corten Live and Marketplace apps' `Cargo.toml` and `Cargo.lock` files
keep the harness, Corten's root-context build and both JSON jobs, but do not select unrelated
app builds. Changes to the workload registry still select all adapters.
Browser CI omits the workload fixture suite, Marketplace browser oracle and
native workload apparatus on a pull request only when the verified merge diff changes one or more
of the three exact test drivers in `scripts/ci/workload-scope.mjs` and no other files except
optional changelog notes or the no-JavaScript Watchlist driver's own unit test with that driver.
It still runs the ordinary Rust and example-browser gates and remaining host fixture checks.
The Fullstack guide and the
paired-counter files listed in the [Catalog guide](bench/catalog/README.md) have the same scope;
the counter tests run in `npm run check`. Unlisted workload files can be shared parity inputs. Other files
beside these Cargo files can be shared drivers. Benchmark Evidence selection is unchanged.
The [listed standalone Live app files](bench/catalog/README.md#running-it) do not select Catalog
harness, parity or JSON jobs; the scope job still runs. The separate `bench/fullstack/apps`
locks still select their respective adapters.
Changes to shared benchmark inputs or the workflow, and manual runs, test all 20 parity
apps and both JSON jobs. Unknown app directories and files directly in `bench/fullstack/apps/`
also select everything. An `aspnet-aot` change or an ntex `Cargo.lock` change runs the JSON
jobs without selecting unrelated Catalog adapters. The JSON harness does not build ntex;
validate its app separately when changing that lock.
Run `node --test scripts/benchmark-scope.test.mjs` to check both selectors, including
the imports of the Catalog parity commands for each app. The test also works when a
worktree links its root and benchmark installs to their counterparts in another checkout.
Both scope jobs compare a pull request merge commit with its first parent, using the full Git
diff rather than GitHub's path-filter file list. Newer pull request runs still cancel earlier
runs of the same workflow. Pushes to `main` have separate groups: GitHub can admit them out of
push order, so even a shared group that does not cancel running jobs could discard a pending
tip run. A first-attempt main push reads the live tip before starting heavy jobs. If the tip
differs, the run stops with a notice and a non-success status so it cannot be used as a base.
If the tip cannot be read, the run checks its original commit. Work already admitted is not
cancelled by another push, and a rerun checks its original commit without the tip check.

On `main`, each scope job and CI's bench size check look at up to 100 successful runs of that
workflow. A base must be a strict ancestor of the push and use the cumulative workflow command
at that commit. A legacy green run checked only its own push and is not a coverage base.
Scope includes changed and restored paths, mainline merges against their first parent, and
topic merge resolutions, without counting the older main paths a topic merely imported.
Catalog and Evidence use push successes only. The first cumulative push, a push whose base
is outside the new tip's first-parent history, or any push without a usable base runs every
job in that workflow.

CI instead fails the bench size base step without guessing. To bootstrap after rollout, or
recover when a rewrite or the bounded lookup leaves no cumulative ancestor, first verify
bench size history through an earlier commit that is an ancestor of the current `main`. Then
dispatch CI on `main` with that exact full SHA as `base` (`gh workflow run ci.yml --ref main -f
base=VERIFIED_ANCESTOR_SHA`). CI validates the ancestry and checks every outstanding commit;
the supplied base is the operator's assertion of prior coverage. If the dispatch fails or
the anchor is no longer an ancestor, it establishes no coverage. A successful dispatch checks
its exact commit and supplies a base for **later** pushes, not a rerun at the same SHA. Rerun a
failed push after a transient lookup error only when an eligible ancestor exists. These CI
checks establish no Catalog or Evidence coverage.

These are the local commands for the checks above. When running one locally, run it separately (shown for
PowerShell from the repository root; in another shell use `$PWD` for `${PWD}`,
`checkout=$(basename "$PWD")` for the first line, and, for the three lines from `$env:SITE_HELD` to
`Remove-Item`, the one line
`SITE_HELD=1 node examples/corten-site/smoke.mjs http://localhost:18488 chromium`).

Each checkout builds into its own volumes, named after its folder (`corten-target-<folder>`,
`corten-msrv-target-<folder>`), so two checkouts or worktrees never share one: every checkout is
mounted at `/src`, and cargo could take one checkout's build for another's and stop with an error
the code does not have. The folder name must be one Docker accepts in a volume name (letters,
digits, `_`, `.` and `-`). The registry volume, `corten-cargo`, holds only downloaded crates and
is shared. When you remove a checkout, remove its two volumes too.

For a new contributor-tool test that runs on any checkout without extra setup, put a
`*.test.mjs` file beside what it tests in `scripts/checks/` (what `npm run check` runs),
`scripts/ci/` (what only workflows run) or `scripts/lib/` (what other scripts import).
`npm run check` runs those files without a change to `package.json`. Keep tests that need a
browser, Docker, a particular platform or a benchmark fixture in the suite that provides it.

For portable smoke tests that use stand-ins rather than launching a browser, name the file
`scripts/smoke/<name>.unit.test.mjs`. The same command picks it up without a manifest edit.
Keep browser-backed smoke tests in their browser job.

`npm run check` fails on a commit the Markdown cites that is not on the checkout's history or
under `refs/tags/evidence/` (`scripts/checks/design-refs.mjs`), so it needs the whole history and those
tags, which keep cited commits no branch has. A plain `git clone` of corten-run/corten has both,
but a fork's clone may lack the tags, and `git fetch` brings a new one only with `--tags`; when
the check names a commit, run
`git fetch https://github.com/corten-run/corten.git "+refs/tags/evidence/*:refs/tags/evidence/*"`
(in a shallow clone, with `--unshallow`).

The placement tests (`bench/placement/*.test.mjs`) read their fixtures' historical base commits,
such as the example plan's, from the checkout, since the kit refuses a fixed-class plan 1 whose
base it cannot read. Run them in a full clone, or fetch those commits first.

The hosted Rust checks also build the public API docs with warnings denied. Run the same check
on Linux with `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`.

```powershell
$checkout = Split-Path -Leaf $PWD
docker run --rm -v "${PWD}:/src" -v corten-cargo:/usr/local/cargo/registry -v "corten-target-${checkout}:/target" -e CARGO_TARGET_DIR=/target -w /src rust:1-trixie sh -c "rustup component add clippy rustfmt llvm-tools >/dev/null 2>&1; cargo fmt --all --check && cargo run -q -p corten-cli -- fmt --check crates examples bench && CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-features --all-targets -- -D warnings && cargo clippy --locked -p corten-run --all-targets -- -D warnings && cargo test --workspace --all-features && cargo test --release --workspace --all-features --all-targets"
docker run --rm -v "${PWD}:/src" -v corten-cargo:/usr/local/cargo/registry --tmpfs /usr/local/cargo/registry/src:exec -v "corten-target-${checkout}:/target" -e CARGO_TARGET_DIR=/target -w /src rust:1-trixie sh -c "rustup component add clippy rustfmt >/dev/null 2>&1; cargo test -p corten-run --no-default-features && cargo test -p corten-run --no-default-features --features compress-rust,json,feed,types,agent,zones,log && cargo test -p corten-run --no-default-features --features json --tests && cargo check -p corten-run --no-default-features --features agent,feed && cargo build -q -p corten-cli && /target/debug/corten new /tmp/app --corten-path /src/crates/corten && cd /tmp/app && /target/debug/corten check --no-script-types && /target/debug/corten ui init && /target/debug/corten ui add --all && /target/debug/corten check --no-script-types && sed -i 's/compress\x22/compress-rust\x22/' Cargo.toml && CC=false CXX=false CARGO_TARGET_DIR=/tmp/no-c cargo check --all-targets && ! cargo tree --target all --prefix none --format {p} | grep -E '^cc v' && cd /src && ! cargo tree -p corten-run -e no-dev --target all --no-default-features --features compress-rust,json,feed,types,agent,zones,log --prefix none --format {p} | grep -E '^cc v' && CARGO_TARGET_DIR=/tmp/publish cargo publish --workspace --dry-run --locked --allow-dirty"
docker run --rm -v "${PWD}:/src" -v corten-cargo:/usr/local/cargo/registry -v "corten-msrv-target-${checkout}:/target" -e CARGO_TARGET_DIR=/target -w /src rust:1.89-trixie cargo check --locked --workspace --all-features --all-targets
npm run check
docker build -f examples/watchlist/Dockerfile -t corten-watchlist .
docker run -d --name corten-watchlist -p 18480:8080 -e SMOKE_TRUSTED_TYPES=1 corten-watchlist
npm run smoke -- http://localhost:18480
docker rm -f corten-watchlist
docker run -d --name corten-watchlist-dev -p 18483:8080 -e CORTEN_DEV=1 -e SMOKE_TRUSTED_TYPES=1 corten-watchlist
node scripts/smoke-dev.mjs http://localhost:18483 corten-watchlist-dev
docker rm -f corten-watchlist-dev
docker build --build-arg CARD_MARKET_SMOKE=1 -f examples/card-market/Dockerfile -t corten-card-market .
docker run -d --name corten-card-market -p 18481:8080 -e ITEM_SOURCE=fixture -e FIXTURE_PATH=/fixtures/smoke.json -e AGENT_ORIGINS=http://127.0.0.1:18481 -e EMBED_ORIGINS=http://127.0.0.1:18481 -e PROXIES=172.16.0.0/12,192.168.0.0/16 -e API_KEYS=dev=dev-key -e AGENT_TOKENS=dev-token -v "${PWD}/examples/card-market/fixtures:/fixtures:ro" corten-card-market
node examples/card-market/smoke.mjs http://localhost:18481
docker rm -f corten-card-market
docker build -f examples/ui-gallery/Dockerfile -t corten-ui-gallery .
docker run -d --name corten-ui-gallery -p 18482:8080 corten-ui-gallery
node examples/ui-gallery/smoke.mjs http://localhost:18482
docker rm -f corten-ui-gallery
docker build -f examples/corten-site/Dockerfile -t corten-site .
docker run -d --name corten-site -p 18488:8080 corten-site
node examples/corten-site/smoke.mjs http://localhost:18488
docker rm -f corten-site
docker run -d --name corten-site --cpus 1 --memory 512m -p 18488:8080 corten-site
$env:SITE_HELD = "1"
node examples/corten-site/smoke.mjs http://localhost:18488 chromium
Remove-Item Env:SITE_HELD
docker rm -f corten-site
docker build -f examples/seller-desk/Dockerfile -t corten-seller-desk .
docker run -d --name corten-seller-desk -p 18484:8080 corten-seller-desk
node examples/seller-desk/smoke.mjs http://localhost:18484
docker rm -f corten-seller-desk
docker build -f examples/deck-builder/Dockerfile -t corten-deck-builder .
docker run -d --name corten-deck-builder -p 18487:8080 corten-deck-builder
node examples/deck-builder/smoke.mjs http://localhost:18487
node examples/deck-builder/preview-smoke.mjs http://localhost:18487
docker rm -f corten-deck-builder
docker build -f examples/auction-room/Dockerfile -t corten-auction-room .
docker run -d --name corten-auction-room -p 18486:8080 -e HOUSE_KEY=smoke-house corten-auction-room
node examples/auction-room/smoke.mjs http://localhost:18486 smoke-house
docker rm -f corten-auction-room
docker network create feeds
docker run -d --name feeds-pg --network feeds -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=feeds postgres:19-alpine
docker run -d --name feeds-nats --network feeds nats:2-alpine -js
docker build -f examples/listings-feed/Dockerfile -t corten-listings-feed .
docker run -d --name corten-listings-feed --network feeds -p 18485:8080 -e DATABASE_URL=postgres://postgres:postgres@feeds-pg/feeds -e NATS_URL=nats://feeds-nats:4222 corten-listings-feed
node examples/listings-feed/smoke.mjs http://localhost:18485
docker rm -f -v corten-listings-feed feeds-pg feeds-nats
docker network rm feeds
```

The first command also compiles every `rust` code block in `README.md` and `docs/guide/` as a
doctest. The app and its smoke checks use Corten's own connection. Hyper is used only for
the HTTP/1.1 differential tests ([Choice 78](docs/design/078-own-http1.md)). Mark a fragment that cannot compile on
its own `rust,ignore`, and a complete program
that serves forever `rust,no_run`. The second's `corten check` runs `--no-script-types`, since
the Rust image has no Node; CI's `rust-checks` job installs TypeScript and type-checks the new app's
scripts. It then checks the app with `compress-rust` in place of `compress` and `CC=false`, in a
target of its own, so a dependency that compiles C fails it. The second ends by packaging every published crate and
building each from its `.crate` file, as crates.io will (`cargo publish --dry-run`). It unpacks
sources into a throwaway `--tmpfs` over the registry's `src`: the dry run unpacks Corten's own
crates there too, and since their version never changes, a shared copy would be the first one
any checkout unpacked. It builds them in a target directory of its own for the same reason:
cargo treats a registry crate as unchanged as long as its version stays the same, so the
checkout's target volume would hand the dry run an earlier run's build of `corten`. The third
builds on the oldest supported Rust, `rust-version` in the root `Cargo.toml`. The `CI` workflow
(`.github/workflows/ci.yml`) runs the checks on pull requests and on pushes to `main` that
pass the tip check described above. Later runs cover outstanding changes, not the skipped
commit itself. To check that exact commit, rerun its workflow. Jobs run side by side on
their own runners: the release tests apart from the other Rust checks, which alone run the doc
tests (in debug), and the browser smokes in three groups, one engine of the watchlist's smoke
in each. The Rust jobs
restore `main`'s build cache for their toolchain when it has one, and only `main` saves one: a
pull request's own would be readable by that pull request alone and would push `main`'s out of
the repository's cache. The required checks `rust` and `browser` pass only when every job
under them ran and passed, with one exception. A pull request that changes only files under
`bench/` and changelog notes, into `main`, skips both Rust jobs and the three example groups, because none
of them reads those files: they would test `main`'s own inputs again. What they do read there
still runs everything: Rust sources (`corten fmt`), a `rustfmt.toml`, any link and
`bench/results/` (the Site's tests). The `scope` job decides it from the merge commit's diff
against `main`, whatever the branch is called; pushes, releases and manual runs skip nothing.
`npm run check`, the benchmark groups, `msrv`, Catalog Contract, Benchmark Evidence and Request
Cost keep their own rules. A change that makes a Rust job or an example smoke read another file
under `bench/` adds the file to the `scope` job's list; `scripts/benchmark-scope.test.mjs` fails on a
path it finds that is not there.

`msrv` checks the supported Rust floor.
`request-cost`, the verdict job of the `Request Cost` workflow
(`.github/workflows/request-cost.yml`), is required too (Pull requests, item 2.1, Counted).
A new smoke step names
its part in its condition and in exactly one group's `parts`, or `browser` fails.
When it runs, `rust-release` runs [the HTTP/1.1 differential gate's long test](docs/design/078-own-http1.md)
after the release suite, with no separate path filter. It requires one passing test and its report of
fixed and 250,000 seeded streams for each of two builds: the release suite's `--all-features`
build and the framework library with default features. A pull request that changes either
connection reports the seed, stream counts and listed-difference totals from its candidate's CI log.
The same step logs a numeric trace for each listed difference. Compare the tested base and
candidate logs by `stream=` rather than line order, which can vary with worker scheduling.
The test pins those totals class by class, exactly, with the refusals a replay held, for both
feature sets. Since hyper 1.13.1 the two builds list the same totals: hyper 1.12.0 dropped the
part of a refusal it had not flushed behind an unused `Upgrade`, and `compress` changed the
bytes of the answers before it. The current totals were measured for both builds on a Linux host
with 32 CPUs, and are checked again in this job on its hosted runner. After it the job
runs the same gate at nine more fixed seeds, 30,000 streams made at random at each, and requires
one passing test and one report of 30,000 streams for each of those seeds and no other: no
failure at any seed, the bound of the head-limit and switch classes at each and the stricter
classes' and the tenth class's bounds over the nine together, with no totals pinned. It sends
30,000 and not fewer so that it reaches the three streams a review found at three of those seeds,
which 7,000 did not; that takes from as long as the long run's step to 1.7 times as long (the
account gives both),
and a gate that catches what it was added for is worth it.

Hosted coverage starts when the change adding this step merges. The required `rust` check runs
  the gate on each non-exempt pull request's candidate merge as of the run and again on tested `main` tips.
A `rust` result from before the step existed does not cover the long run. If the base advances
without another PR run, CI can catch a difference after landing when it checks the `main` tip;
it cannot prevent that merge. A local run does not replace the hosted check.

The long run tests both connections on the tree as it stands. A pass on `main` is evidence about
the tested tip's tree, not about each change in it: a difference one change brings and a later
one removes before a tip is tested is never seen. It does not
cover an untested tip. The pull request that made Corten's connection the default had to pass
the long run on its candidate before merging, and on `main` at its exact merge commit.
Do not cut a release from `main` without a passing long run on that exact tip
([Prepare the candidate](docs/releasing.md#prepare-the-candidate)).

The three example groups use the pinned Playwright image directly. Two more groups run the
benchmark checks beside them: `benchmark-checks` runs the `npm-check` part, and
`benchmark-apparatus` runs the marketplace browser oracle and the native workload group
apparatus, so neither waits for the other under its 30-minute bound. Only
`benchmark-apparatus` builds the Git-capable test-tools image. For the verified test-only pull
requests above, that group reports both parts as scoped out and does not install dependencies or
pull or build an image. Otherwise the apparatus runs as the checkout owner with
fingerprint-checked Git and immutable-source checks. The browser verdict still waits for the
matrix and fails if a required group fails.

Add new watchlist runtime checks to the matching area in [`scripts/smoke/`](scripts/smoke/),
and new gallery checks to the matching widget or area in [`examples/ui-gallery/smoke/`](examples/ui-gallery/smoke/).
The entry points order the areas, including those that share pages, routes, or listeners.
Name and bound browser-driver setup and cleanup calls. Put a case's private page in an owned
context with `withPage`; remove its routes before closing it, even when the check fails. A case
using a shared page should remove only its own fixtures, not close the shared page.

A browser smoke that goes five minutes without reporting progress stops itself (`scripts/lib/stall.mjs`),
printing the last check or named step and, for the runtime's smoke, the requests still loading.
Give a new smoke script's `check` the same watchdog. A long check made of individually bounded
steps can report their names as it advances, as the Watchlist startup probes do; this does not
extend any step's own timeout. Each smoke launches its browser through `steady` (`scripts/lib/steady.mjs`), which
retries a page's `goto` or `reload` once on `net::ERR_NETWORK_CHANGED` alone: Chromium aborts a
navigation when Docker changes the machine's network interfaces, which says nothing about the app.
A resource the page loads can be aborted the same way, and the page's console listeners are not
told of the error Chromium logs for it (the exact text
`Failed to load resource: net::ERR_NETWORK_CHANGED`); a check that needed the resource still fails
on its own, and what the runtime logs for a loss it recovers from is still seen.
When the Gallery's first scripted `End` assertion returns false, the integer-step report gives each
fixture script's last observed HTTP status and first browser failure category, including
`network-changed` when Chromium reports it. The status and failure may come from different requests.
The report logs neither script URLs nor raw browser error text.

So that the runner's changing interfaces cannot abort the Gallery's script loads this way, the
hosted Gallery browser joins only the Gallery app's Docker network namespace, not the runner's
network. It still tests a secure loopback page and explicitly uses the app's non-loopback
address for the plain-HTTP notice-cookie case. None of the assertions are retried or omitted by
this isolation.

The watchlist and ui-gallery smokes gate the initial HTTP navigation on each new Linux WebKit
page, including new tabs in an existing context. A fast `Cross-Origin-Opener-Policy: same-origin`
response can otherwise start a process swap before WebKit handles the original process's
provisional-load start, then that late start cancels the swap
([WebKit bug 325840](https://bugs.webkit.org/show_bug.cgi?id=325840)). The one-shot request route
lets the start reach the UI process before the request goes to the server. It keeps existing
fixture routes and the real response. Playwright bypasses the HTTP cache while the route is
installed. The gate waits at most five seconds each for route setup and cleanup, without retrying
the navigation or extending its timeout. If setup or navigation already failed, cleanup cannot
replace that error; after a successful navigation, failed cleanup fails the smoke. Remove the gate
when Playwright's pinned WebKit includes the upstream fix. On 2026-12-21 the
[WebKit/WebKit #75569 \[PSON\] Late DidStartProvisionalLoadForFrame cancels COOP process-swapped navigation](https://github.com/WebKit/WebKit/pull/75569)
was still open, so the gate stays for Playwright 1.66.1's WebKit 27.2 (revision 2413).

The version alone does not identify [WebKit bug 327212](https://bugs.webkit.org/show_bug.cgi?id=327212).
With `style-src 'self'` on Linux, one parsed and four script-created `<select>` elements logged
five violations in revision 2370 and none in 2388, 2405 or 2413. All four report 27.2 and all four
logged a real inline style on the select. The smokes no longer set that error aside.

In Playwright 1.64.1, Firefox sometimes acknowledged a click tens of seconds late on a heavily
loaded Windows machine, with no Corten on the page: a static form reproduces it, with or without
form validation
([#712 ui-gallery smoke: on a loaded Windows machine a page stops making progress for 30 s about one full run in three, with the server answering in under 210 ms](https://github.com/corten-run/corten/issues/712)).
In a Linux container on the same machine, under the same load, 12 rounds of 200 clicks had none
over 10 s, which suggests but does not prove that the stall is specific to Windows. In ui-gallery
it has shown at the "List for sale" step. A Firefox-only click timeout there, with nothing still
loading, is that stall: rerun the smoke in Firefox alone
(`node examples/ui-gallery/smoke.mjs <url> firefox`) once the machine is quiet, and treat a
failure on the rerun, or the same step failing in Chromium or WebKit, as real. Nothing retries
the step or waits longer for it.

A Firefox page load that runs past its 30 s timeout on such a machine, with the stall report
saying the browser held its requests, is the same kind of stall. On a workstation with all 16
CPUs busy and 60 to 170 threads waiting for one, the server answered every request of such a load
within a millisecond, through Docker Desktop's own port forwarding as through WSL's localhost
relay; the page's own timing had its document in after 0.1 s and `DOMContentLoaded` 9 to 28 s
later. Firefox's network log of one such load had the document's whole answer in its parent
process at once, then nothing from that process's main thread for 56 s while its socket thread
went on reading, so the answer reached the page only then. Independent Firefox instances loading
pages at the same moment stalled together, whether each page had a browser context of its own or
not
([#1149 Smoke and check failures under load remain after the #1053 and #1102 fixes: a fixed 4 s wait on the formaction post, page loads past their 30 s timeout, and builds.test's touch case](https://github.com/corten-run/corten/issues/1149)).
Rerun it as above.

The watchlist's waiting-submit and submit-key cases press their buttons in the page
(`button.click()`), so each submit runs before the test changes the form's values, presses
again or releases its held answer. A loaded browser can acknowledge Playwright's click before
dispatching that submit: waiting for the answer alone does not prove that the first write used
the old values or that the second press met it still pending. A press that must meet a request
still on its way holds that request's answer until the case has made it, never for a fixed time,
and the cases count their submits, so a press meant to send nothing is seen to have been made.
The other checks that act while a request is out (a busy mark, a navigation before a write's
page, a script's `replaceState` during a read) hold it the same way. The busy mark's write check
sees each post where the page calls `fetch`, since a route hears of a request only some time
after the browser sends it: it requires the waiting button's post sent only once the held answer
is drawn, the two posts and their answers in the route's log, and the waiting post's own answer
drawn within five seconds of the release. The `replaceState` check loads the page with the
document the server draws for the write's receipt, with its status line and its head's read-again
tag put in place as the server draws them while the write has not landed, so the page comes in
waiting whether or not the store had the write by the time the test asked for that document; a
fixture that draws no page for the write fails the check rather than skipping it. The page is
loaded after a blank one, and the runtime's reads of a page are recorded from the start of that
document whatever their address. Its first read of the alerts page is held from before the load,
so the read held is the first however soon it comes, and it must be the document's first read, at
the receipt's address. The check requires the navigation reading it to be still on its way when
the script replaces the address, the replaceState to cancel that navigation, and the held read to
fail after the replaceState while it is still held (not before it, and not once it is let go); then
every later read made at its address with only `shown` changed, one of them answered with success,
`Saved.` drawn in the same document, and the page left at that address. A wait for a request that
a held answer lets out starts when that answer is let go. The check of a navigation started before
a write's page comes requires the write's request, the navigation's request read whole and the
Stocks page drawn in the same document (its title and its watch form in `<main>`), five seconds
each; each press shares its five seconds with the wait for the request it sends, so a press that
stalls fails the check too. Without one it fails and does no more work on its page, and the next
check starts from the News page it left, gone back to within ten seconds. The way back starts once
the page it is on has loaded (the runtime handles navigations only then), may load the News page in
full, and ends once that page has loaded; a read of the page that fails while it loads means only
not yet. A check that stops before its first press never left the page and does not go back. Only a
page that does not get back stops the smoke, after the check's hold, listeners and the News page's
route are removed.
The check that navigating away abandons a held write requires that write to
fail while it is still held, within five seconds of the page's leaving. The check of a navigation
during a patch's stylesheet load holds the one stylesheet the patch links until the runtime has
read the navigation's answer, and requires that
the page did not swap while it was held and that the browser requested it once while it was
held. It runs twice: once the load succeeds, and the page swaps in with the area's rules applied,
the stylesheet requested once in all; once it fails, and the page loads in full, as a navigation
whose own stylesheet fails does, which may request the stylesheet again. Its steps before the
stylesheet is let go share 15 seconds, and each arm's steps after it 10. A step that fails, runs
out of that time or settles only after it fails the check, and no page work starts after it; a
handle a wait returns is read in a step of its own, so no read of it starts once the time is up.
Its page is closed however the check ends.
Only the failed load tells a navigation that shares the load from one that took the patch's link
for a loaded stylesheet whatever the
page's handler modules do, since those also hold the swap: with a module held past the
stylesheet, a runtime that skips the shared load still swaps in styled, but on the failed load it
swaps in unstyled instead of loading in full.
The watch form's other presses (watching and unwatching a stock, the submit the network fails
and the formaction button) are made in the page too, as a loaded Firefox's click on them can miss.
The multipart rejection case presses its button in the page and waits for its POST under one
five-second deadline. It then gives the expected title and heading five seconds to appear.
With JavaScript disabled, each account, watch and alert form uses a native Enter press after the
preceding document has loaded. The press, matching main-frame POST and destination load share 30 seconds.
The POST response is checked only if that same request led to the loaded document, directly or
through a redirect. No missing post is retried.
The two Firefox failures in
[#2014 Firefox smoke fails a different waiting-submit or template-copy case on two commits that touch neither the runtime nor the watchlist](https://github.com/corten-run/corten/issues/2014)
each logged only that an expected post was never sent. A loaded Firefox reproduction of those
cases showed one way that happens: Playwright's click reached the page after it had checked what
was under its point, the page's live updates had moved the button by then, and the click landed
on `<main>` or a `<div>` beside it. The CI logs do not show whether that is what happened there.
The cases still wait for their output condition, then check the busy mark sampled while the
answer was held, the exact sends and the renewed submit key. The first request is captured
before editing its fields. An error a case waits for is its form's own. The check of a submit the
network fails presses its button in the page task that starts listening for the error and its
six-second timer, so its six seconds start at the press, and its handler fails an error heard
after them even if the timer has not run yet. The other checks that wait for a form's
error (the submit that waited for a failed write, the submit keys, the template copies and the
cut connections) listen from before the press but start their six seconds once the press has
returned, or, for the held failure, once its answer is let go; a case whose error does not come
in that time fails and stops, without making its retry. Output is polled on a timer, independent
of animation frames, and output that comes only after its bound fails the check. The 205 check's
waiting submit counts by when its request was seen, so one seen after its six seconds fails the
check whichever of it and the timer is handled first. Each of these checks reads its outcome,
then removes the listeners, routes and holds it installed however it ends, a press that throws or a
wait that times out included. The cut-connection and template-copy checks set up inside that guard
too, so a setup step that fails part way is undone, and each of their removals runs even when
another fails. Neither the six-second outcome bound nor the window for detecting forbidden sends is
extended.

The watchlist's first-change-after-a-link field check starts on `/smoke/quoted`, which has the
same shell key as `/smoke/fields` and no field arguments. `/news` has another shell key, so a
link from it loads the document in full instead of swapping the page. A visible control on that
full load can precede its scripts, when events correctly get the browser's default. The check
holds the field module's response, verifies that the control is not inserted while it waits,
then checks the first change and that the document stayed the same. Its five-second output
bound is unchanged.

### Building the CI image locally

When you need a local replay with the Git-capable CI image, run `npm ci` at the repository
root, then:

```sh
version=$(node -p 'require("@playwright/test/package.json").version') &&
  docker build --build-arg PLAYWRIGHT_IMAGE="mcr.microsoft.com/playwright:v${version}-noble" \
    -f bench/workloads/test-tools.Dockerfile -t corten-evidence-tools .
```

The [Dockerfile](bench/workloads/test-tools.Dockerfile) has no default base. It uses the
signed upstream Git verifier; update both the source pin and final image version check
together. The compiler and source stay in the build stage. The final partial-clone check
proves that a missing blob cannot be fetched with `--no-lazy-fetch` but can without it,
using neither a network nor a Docker socket.

The hosted Benchmark Evidence suites share just the compiled Git install within one
workflow run, by immutable artifact ID. Its receipt binds the archive bytes, the
Playwright base digest and platform, the exact checkout and run, and the build recipe,
verifier, lock and build-context rules. Each suite still builds the final image and runs
the partial-clone check. The artifact name records a key for the declared recipe
inputs and Playwright base digest, plus the run attempt. A matching name does not
establish who built it or whether a fresh build would resolve the same APT packages.
A missing download takes the signed-source build; a downloaded
install with a mismatched receipt is refused. No PR artifact seeds another run. To
force a cold setup for comparison or after a tooling security refresh, dispatch that
workflow with `cold_tools`.

The hosted browser tools' cold build and the Native AOT app's builder share a script that
retries the full signed APT update once if the mirror's index size disagrees with its
signed metadata. Each attempt has a 90-second
deadline plus up to five seconds to stop. A persistent mismatch, signature error or
deadline stops the build before install. A loopback fixture in Benchmark Evidence
checks these outcomes without using a mirror. Neither builder skips its own source and
signing checks. This does not change benchmark guest bootstrap.

Framework CI's browser benchmark apparatus and direct Benchmark Evidence pull requests
search for that same recipe key and accept only artifacts from completed, successful
Benchmark Evidence runs on this repository's `main` pushes. They download by immutable run
and artifact ID. Framework CI requires the download action's digest check; Benchmark
Evidence checks the retained ZIP against the digest from the verified run's artifact
metadata before extracting the single install. A downloaded archive that fails this
check is refused, not rebuilt cold. Both rebuild the final image and run its partial-clone
check. A different base digest or declared recipe misses the old key, so the first PR
with a changed key needs a fresh same-run signed export. If a download is unavailable,
each suite builds from signed Git source within its existing deadline. A PR that reuses
a main install does not export it again. Direct main pushes continue producing independent
signed exports. No PR or dispatched artifact can seed another run. Dispatch CI on
`main` with `cold_apparatus_tools` to force its signed
build even when a matching artifact exists; cold apparatus CI does not publish an
install. Neither setup path skips browser or saved-source checks.

## Cluster integration tests

`corten-cluster`'s tests run against real Postgres and NATS JetStream when two variables are
set, and are skipped otherwise (`$checkout` as in [Checks](#checks)):

```powershell
$checkout = Split-Path -Leaf $PWD
docker network create corten-test
docker run -d --name corten-test-pg --network corten-test -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=feeds postgres:19-alpine
docker run -d --name corten-test-nats --network corten-test nats:2-alpine -js
docker run --rm --network corten-test -v "${PWD}:/src" -v corten-cargo:/usr/local/cargo/registry -v "corten-target-${checkout}:/target" -e CARGO_TARGET_DIR=/target -e CORTEN_TEST_DATABASE_URL=postgres://postgres:postgres@corten-test-pg/feeds -e CORTEN_TEST_NATS_URL=nats://corten-test-nats:4222 -w /src rust:1-trixie cargo test -p corten-cluster -- --test-threads=1
docker rm -f -v corten-test-pg corten-test-nats
docker network rm corten-test
```

The standard command skips the opt-in TLS regression. To run it, keep
`CORTEN_TEST_DATABASE_URL` set to Postgres and `CORTEN_TEST_NATS_URL` set to a known-good
plaintext broker. Also set `CORTEN_TEST_NATS_TLS_URL` to a `tls://` URL for a TLS-enabled
JetStream listener whose certificate matches the URL's host, and `CORTEN_TEST_NATS_CA_FILE`
to its CA PEM file (mount it and use its container path if running in Docker). With all four
variables available to the test process, run:

```text
cargo test --locked -p corten-cluster a_cluster_client_with_a_root_ca_requires_tls -- --nocapture
```

This checks that the client refuses plaintext with a CA configured and delivers a committed
feed patch over TLS. It does not test TLS discovery or failover.

Set `CORTEN_TEST_NATS_CAPPED_URL` to a separate JetStream broker configured with
`max_subscriptions: 3` to also check that the relay retires a partially acknowledged batch
after reconnecting with a 64-entry subscription queue. CI's `rust-checks` job runs this test against
such a broker; the other broker-backed integration tests remain opt-in.

The failover benchmark is `node examples/listings-feed/bench/run.mjs`; see its header.

## Benchmark results

For fresh runs from the simple remote runner, follow the [group results publication guide](bench/results/README.md).
Commit the report, measured commit, host size/date and small inputs needed to regenerate it. Keep
raw results local. Review the tables against the source output, including failures and limits, and
check that no logs, private host identifiers or other raw evidence enter Git. The older publication
routes below apply to legacy results, not these new group reports.

A normal full clone fetches every version of a committed file still reachable in history, even
after a later commit deletes it, so a benchmark commits its evidence, not its raw data. Committed evidence is the report, the provenance
and, where it is small and approved for public disclosure, the summary: small enough to diff and
review. A summary or other file left out is recorded in the provenance by its SHA-256. Raw data (per-request logs, traces, captures, a
round's archive) stays outside the tree. A maintainer chooses where it is kept and publishes it
there, and the committed provenance records a locator it can be fetched from and its SHA-256. A
digest alone is not a locator: it checks a copy but does not say where one is (a group result's
`provenance.json` records the digest as `archiveSha256`).

For a result collected by the grouped workload controller, an original with private control
material may stay at its controlled location. Do not copy it to a publication store, even a
private one. In Git, record only a stable, opaque custody reference. Keep the access instructions
in the controlled location, where a maintainer can arrange read-only access for authorized
reviewers. Before publication, an independent reviewer rehashes the original, verifies that the
replay inputs came from those exact archive bytes, and runs the unchanged native checks at the
measured commit. If the reviewer cannot reach or verify the original, do not publish.

For this route, keep the original's SHA-256 in provenance, but do not give an export as its
locator. Record a separate, maintainer-approved export locator and SHA-256 in provenance.
Document how the export selects the inputs needed to recompute each headline result and
comparison, retaining the measured group and profile, pass counts, failures and eligibility.
Do not copy raw records. The independent results review regenerates the export from the verified
evidence, fetches and hashes it at the final locator, and recomputes the reported results and
comparisons. Bind the measured commit, original archive, published report and export digests in
the review. Check every published file, including the export and provenance, for private data;
publish no credentials, custody instructions or local control metadata. The export is for
checking reported numbers, not for native replay or qualifying a group. The original stays
available in custody for later authorized reviews. This exception changes only grouped results
publication, not collection, validation, or any other benchmark's publishing procedure.

A benchmark's `.gitignore` keeps part of its default raw output out of `git add`, not all of it.
`bench/fullstack` ignores historical packed archives but not loose counter output.
The standalone round packer is retired. Catalog, Marketplace, Live Delivery and Recoverable Live
ignore their results directories. An output path given explicitly is used as given.

`npm run check` runs `scripts/checks/bench-size.mjs`, which keeps raw data out of what a pull request
merges. It does not publish, fetch or verify an archive.

1. A file under `bench/` whose name ends in `.tar`, `.tgz`, `.gz`, `.xz`, `.zst`, `.bz2`,
   `.zip` or `.7z` (in any case), or that is larger than 256 KiB, fails unless
   `scripts/checks/bench-size.allow` lists its path with its exact blob ID. The name is matched, not the
   contents: an archive under another name is not necessarily found by the check, and review has to.
   Source documentation has no byte limit: a regular `.md` or `.markdown` file (in any case)
   containing UTF-8 text without NUL bytes is exempt outside `results/` and `evidence/` directories. Those
   directories hold benchmark output, including reports; their size rule is unchanged.
   Review still distinguishes authored prose from raw data saved under a documentation name.
2. The list holds the files that were in the tree when the check came. They stay where they are:
   removing one at the tip shrinks no full clone, since its blobs stay reachable in history, and
   their paths are cited. The list only shrinks: each line must be in the base's list at the same
   path and blob, so a new or changed line fails, even in the pull request that adds the file. The
   one exception is the list's first appearance: when the base has no list, each line must name a
   file already in the base's tree at that path and blob. A listed file that changes
   fails, and a line whose file is gone or no longer needs it fails until the line is removed.
3. Every commit the pull request brings is checked, not only its last one, since a merge commit
   keeps them all: a file added in one commit and deleted or shrunk in the next still fails, and
   the problem names the commit.
4. A dependency lock file larger than 256 KiB is source input, not output. It passes only at a
   path listed in `LOCKS` in `scripts/checks/bench-size.mjs` (today the Fullstack Laravel and Nuxt locks
   and the Live Laravel lock), and only when it and the manifest `LOCKS` names are regular files
   in the same directory of the same commit (a directory, submodule or symbolic link named like the
   manifest does not count), in every commit the pull request brings that changes either of them.
   A listed lock may change blob, as a dependency update does, without an edit to `LOCKS`. Any
   other lock file over the limit fails until its path is added to `LOCKS` in the script, where
   review sees it: a file named like a lock beside one named like its manifest proves neither that
   it is a lock nor that an app builds from it.
5. A path under `bench/` that is not valid UTF-8, has a control character (a newline or a tab
   among them) or has a name starting or ending with white space fails as unsupported.

The base is the commit the change merges into: `--base <revision>`, else `CORTEN_BENCH_SIZE_BASE`,
else the merge base with `origin/main`, also when the checked commit is a merge commit: a topic
that has merged `main` keeps its own earlier commits behind its first parent, and they are part of
what it brings. For a topic aimed at another branch, give that branch with `--base`. An all-zero base, which GitHub gives a push that creates a branch or tag (a release
tag's first push among them), means the merge base with `origin/main` as it is when the check
runs. That is not a replay of the range the push brought: a rerun after `main` advances can check
a different range, a tag on a commit already on `main` checks its tree with no history, and a push
that creates `main` itself has none. A release needs green CI on the exact commit before it is
tagged ([docs/releasing.md](docs/releasing.md)), which is its history check; the tag's check is in addition.
CI supplies the base explicitly: a pull request uses its merge commit's first parent; a main
push uses an earlier successful main CI commit as described in [Checks](#checks); a Release
tag push uses its `before`; and manual dispatch uses the validated `base` input. In GitHub
Actions the check fails without a base, as does the CI step for an event it has no base for.
A shallow clone fails too, since the commits it lacks would go unread: fetch the whole history
(`git fetch --unshallow`). When no base resolves, the check fails and says how to give one.

## Pull requests

For new performance evidence, use [the remote runner](bench/REMOTE.md) and the
[native workload instructions](bench/workloads/README.md#explicit-execution).
For Localized Marketplace, retain capability evidence for every selected candidate and both
sources and every browser/content profile for each admitted app before load. Per source and
pass, the identity comparison times one page profile cycling through `en-US`, `fr-FR`, `de-DE`
and one neutral JSON profile. Report medians, ranges and headroom limits. Compare only
compatible results. The [old nightly procedure](bench/marketplace/nightly.md) describes
historical Marketplace rounds starting at r17; r16 and Catalog c1 are different workloads.
Historical build, browser, byte and instruction evidence remains under its original workload
labels. The tools below still serve focused measurements not yet covered by the v2 nightly.
Keep framework feature claims separate from speed; unequal historical localization does not
establish a general ranking.

1. One change per pull request, with a test for each behavior: a Rust test, a `compile_fail`
   doctest for a compile-time guarantee, an `@ts-expect-error` line in
   `scripts/checks/typecheck-fixture.js` for a typing guarantee, and a browser smoke check for anything
   the runtime does.
2. A change to rendering, the runtime or the request path is measured before and after, with
   the number that can see the change. Before a change made for speed, read
   [Experiments not taken](docs/experiments.md); one dropped for its measurement gets a row there.
   The numbers:
   1. Work done in process (rendering, serialization, a handler's own code): instructions per
      request under callgrind (`valgrind --tool=callgrind`). Count a test that sends 1,200
      requests through the router in process with `oneshot` and one that
      sends 200: the difference over 1,000 leaves out startup and setup. Over a real socket,
      `bench/fullstack/count.mjs` counts with `perf stat`. The optional per-crate and
      per-default tools are retired. Use [Request Cost](bench/request-cost/README.md)
      for the whole request under callgrind, allocations and idle memory, or the
      [paired counter](bench/fullstack/README.md#the-catalog-count-and-its-aa) for the item page
      and JSON. Neither attributes costs by crate or by removing defaults. A count barely moves with other load
      on the machine, so it shows a difference of a few percent that times on a laptop or
      Docker Desktop hide. Reading JSON: `read_cost` in `examples/card-market` reads the
      fixture's 500 item API responses once each, and its doc comment gives the command.

      Work around the handler (routing, middleware and other stages, headers read or
      written, future sizes, allocations or copies per request) is counted by default. Use
      the measured way for the kinds below, and read `main` for what adds up (Trend;
      [design Choice 76](docs/design/076-counted-or-measured.md)). The description says
      which on a line of its own, `Request path: counted` or `Request path: measured`. A plan
      or reading declared before this policy reaches `main` finishes and is read under the
      rules it was declared under. Keep it with the description; do not redeclare it or use
      a later count to erase its verdict.

      A count cannot judge these kinds of change. Take the measured way, except as
      noted below for [compatible lock refreshes](#compatible-lock-refreshes):

      1. A lock taken, or a shared atomic read or written, where a request did not before, or
         one added or changed. Include the [`multiworker` workload](bench/placement/README.md#two-workers)
         with its own same-run A/A as well as the applicable controls. Use a request that
         reaches the changed lock or atomic. An unavailable CPU pair gives no reading. Not this
         kind: a change to an existing atomic that changes only its type or the arithmetic around it
         and keeps everything a second worker contends on: the same loads, read-modify-writes and
         compare-and-swap loops, with the same orderings, on the same shared locations, from the
         same call sites, as many times on every request or stream that reaches them, with no
         operation moved to a path that runs more often. The description says so, and the
         independent reviewer confirms it from the code of base and head.
      2. A change to when a task is woken, a timer is set or a system call is made. Also a change
         whose native syscall report trips the threshold below, or that changes a connection's
         socket handling and leaves a case without both figures. These are triggers to measure,
         not proof that system calls changed.
      3. A change to the size or layout of a structure a request touches. A future is one only
         when its size is shown to have changed: where a change edits an `async` body, the
         description gives the stage's and the handler's for base and for head, as the test
         `staged_page_future_sizes` (`crates/corten/src/router.rs`, built on x86-64 Linux
         only) prints them. Use **Staged request future sizes** in successful [CI runs](https://github.com/corten-run/corten/actions/workflows/ci.yml)
         for the exact base and the checked candidate tree. Pull request CI checks the
         merge tree, not the PR head in isolation; name what you compared and use the
         same compiler, target, profile and features on both sides. If a matching run
         is unavailable, run locally on x86-64 Linux with the codegen units CI's release job uses
         (its summary names them):
         `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 cargo test --locked --release --workspace --all-features --lib -- router::tests::staged_page_future_sizes --exact --nocapture`.
         A future that test does not print is taken as unchanged.
      4. A change of allocator, toolchain or build profile.
      5. A change whose changed code no case of the kit runs as the requests it is for do.
         Hold a change to Corten's HTTP/1.1 connection to this whole list as any other
         change. On a native-only comparison the kit uses Corten's connection on both builds
         in every case, including the unsuffixed cases that were hyper controls. The old
         switch exception ended with the native default ([Choice 76](docs/design/076-counted-or-measured.md)).
         The historical waivers ([Choice 78](docs/design/078-own-http1.md)) do not change
         which later changes are measured or how they are read.
      6. A count over budget, a rise in allocations or idle memory, or a case the kit cannot
         count (below). Keep the counted result and investigate it in the measured way. A counted
         miss is decided by a new head within budget or the maintainer's recorded decision, not
         by a placement pass or a green hosted job under `measured`. The only prospective
         exception is an instruction
         movement within base's three-window span on a case the change cannot reach. To use it,
         the kit must print a reach map from both builds' counted windows, matching function
         machine bytes, and show that no function with changed, added, removed or unmatched bytes
         has instructions in that case on either build. Show the case, both medians and base's
         windows; an independent reviewer verifies the map, the threshold and that the change's
         affected paths are otherwise covered. A missing figure, answer, allocation or idle-memory
         miss is not excused. **The kit does not yet print this map, so no case can use the
         exception.** A source diff or flat instructions is not proof.
      7. A change whose reason is a win in cycles, time or requests a second. A performance-only
         change that claims only fewer instructions a request, as the kit counts them, is not
         this kind: it is counted when it is none of the others, and claims its saving in
         instructions (Counted, below). It claims no cycle, time or throughput win.

      <a id="compatible-lock-refreshes"></a>**Compatible lock refreshes.** A pull request
      that only takes compatible releases into the workspace `Cargo.lock`, with the matching
      [benchmark lock moves](#tooling) that refresh requires, is counted with
      Request Cost. For each upstream change of kind 1, 2, 3 or 5, name the change and
      the kind in the description. Leave the cycle reading to the next
      [standing trend row](bench/placement/trend/README.md) on `main` instead of running
      placements for the refresh. An app resolves its own lock, so waiting delays Corten's
      checks without keeping the release from the app. If the row shows a regression traced
      to the refresh, file it against the refresh. You can hold back that crate with a reason.

      A counted miss still takes the measured way: a count over budget, a rise in allocations
      or idle memory, or a case the kit cannot count (kind 6). The exception does not cover
      a pull request that changes a version requirement in any manifest, adds a dependency,
      changes features or Corten source, or changes the allocator, toolchain or build
      profile (kind 4), or one whose reason is a win in cycles, time or throughput (kind 7).
      One source change stays inside it: lowering a test's pinned measurement, such as a
      future size, to what the refreshed crates give, as that test directs, with its
      assertions, margins and logic unchanged. The description gives each measurement's base
      and head figures. A measurement that would have to rise takes the measured way.

      **Counted.** The hosted `Request Cost` workflow takes these counts for a pull request that
      changes what the probe is built from or counted with, pairing base and head on the same CPU
      for each reading. Its verdict job writes every figure and verdict to its summary, so the
      author prepares no host ([The hosted job](bench/request-cost/README.md#the-hosted-job)). Its
      green check is evidence for a reviewer to read, not an attestation: the counts are of
      the pull request's own tree, by its own workflow, scope, kit and comparison, so a pull
      request that changes any of those has that change reviewed for what it does to the
      verdict. The check is required on `main` (Checks), and being required makes it no more
      than that evidence: the way, its line and what the measured way then gives are still the
      review's to accept. [The hosted job](bench/request-cost/README.md#the-hosted-job) says what
      the job passes and fails, which run reads a line added later and decides, and when a run
      may be run again. On a host of one's own, build base and head with
      [`bench/request-cost`](bench/request-cost/README.md) and take each count under
      [Running it](bench/request-cost/README.md#running-it) on both, as that page says: one
      directory, one checkout of the kit, the answers compared first. The change passes when no
      case's instructions a request rise by more than +0.5% of base's (the budget, by the
      medians the kit prints), no case's allocations a request rise, and idle memory does not
      rise: each idle reading is taken three times on each build, all six with the same
      connections, case, requests and page size (each run prints them) and the same `--addresses`
      (which it does not print, so the description names it), over at least as many connections as
      the page has bytes (the default 5,000 with 4,096-byte pages; 65,536 or more with 65,536-byte
      pages, over `--addresses 16`), so four pages are at most four bytes a connection, since a reading over
      fewer decides nothing ([`idleRise`](bench/request-cost/figures.mjs) refuses it); a reading
      that ends more than five seconds after its first connection opened has no figure
      ([`timely`](bench/request-cost/figures.mjs) refuses it, as a connection of Corten's own HTTP/1.1
      frees its buffers past six, and the kit opens the connections 64 at a time to finish
      first); and the median of head's three growths of
      allocator live bytes (`idle.mjs --allocator`) is not above base's by more
      than the larger of base's three-run span and four pages (16,384 bytes with 4,096-byte
      pages, under 3.3 bytes a connection over the default 5,000). Turnover allocation rows compare
      exact totals from paced windows, which make watch-list growth unlikely. A reading has no figure
      if any allocator function's calls, on the serving thread or across all threads, are not a
      whole multiple of the requests counted. The rule cannot tell uneven work that sums to a
      multiple from even work: twice on half the requests can pass. After one retry, a row still
      without a figure fails the hosted check for two distinct binaries with `Request path: counted`;
      the check names the row. Run the job again first to fill the missing row, not to replace a
      decided miss. A change that really allocates unevenly takes the measured way.
      For `body-reset-own` or `reset-own`, if either build's instruction windows span more than the
      same +0.5% budget against the base median, the row is inconclusive: it cannot pass as
      counted even when the medians are close. Keep the figures and take the measured way,
      not another collection to find a favorable spread. Measured cycles decide this
      inconclusive instruction row; this is not a waiver for a decided counted miss. The kit
      checks each window's serving-thread sequence
      ([#3097 Make Request Cost's body-reset-own windows count the same work, so its noise stops sending unrelated counted changes to the measured way](https://github.com/corten-run/corten/issues/3097),
      [#3515 Make Request Cost's reset-own windows count the same work, so its noise stops failing unrelated counted changes](https://github.com/corten-run/corten/issues/3515)),
      so a wide spread should be rare.
      Requested and usable allocator bytes and native syscall counts by name are separate,
      report-only readings after the verdict. None adds a budget or changes a retry, and the
      hosted job decides nothing from them, but the review reads the syscall totals, since the
      count sees none of the kernel's work. A case whose head **Total** is at least 10 calls in
      1,000 requests above base's in the same run is a reason to measure (the second kind listed
      above), not proof of what changed: the change takes the measured way, whose cycles include
      the kernel's, and the measured way decides it; or a correctness fix records the cost under the
      [correctness-cost policy](#accepting-a-correctness-cost). It is not a counted miss (the
      sixth kind). A smaller difference is left to calls that follow timing rather than the
      request, and never excuses a change the second kind already names. Identical binaries give one
      `observed` total, with nothing to compare. If either build of a case is `unavailable`,
      run the report again once; a case still without both figures decides nothing, except that
      a change to how a connection's socket is read, written, polled, timed or closed then takes
      the measured way. Both triggers follow the same [lock refresh exception](#compatible-lock-refreshes)
      as the rest of kind 2. The description gives the totals the run printed, `unavailable` where
      it printed that. Allocator bytes decide nothing; the description names a rise in a case's
      usable bytes a request and its cause.
      [Design Choice 76](docs/design/076-counted-or-measured.md) gives the reasons.
      Report resident growth from
      every run alongside live growth; it does not decide. Missing live bytes mean no figure,
      never a comparison of resident memory instead. The four-page floor comes from the prior resident rule:
      [design Choice 76](docs/design/076-counted-or-measured.md) gives the readings it rests
      on, whose cause was not established, and what it gives up, a cost under about 3.3 bytes a
      connection at the default, where 8 bytes more a connection is 40,000 bytes by arithmetic,
      which no run has read. The
      hosted job decides each idle reading so, from each run's growth and page size, and at its
      fixed 5,000 connections a runner whose page has more bytes than that leaves the reading
      not decided, a case that cannot be counted. The description gives every figure of every run for both builds, each idle run's whole line as
      `idle.mjs` printed it (its growth and settings, which decide; the hosted job's summary gives each run's before, after, growth and page size, which stands in for it), and says why
      the counted way applies, which the review accepts. To get the hosted table, native syscall
      totals and requested and usable allocator bytes for the description, run
      `node scripts/request-cost-record.mjs PR_NUMBER [ATTEMPT]` with an authenticated GitHub CLI.
      It reads the latest attempt by default and lists commands for the run's other attempts.
      Give an attempt number to read that attempt instead.
      It prints the table whether it passed or missed and appends both reports from the same
      attempt, without editing the PR. It checks each against the checksum of the runner's
      summary file before GitHub processes it for display. A mismatch stops the record.
      It notes a missing, skipped or unavailable report and points to the job summary for
      older reports not in the log. It reads the merge base from the parents of the PR merge that the job
      actually checked out, not from the potentially older base on the run's PR link.
      For older verdicts without a checksum or
      when GitHub no longer links a run to its PR, copy the hosted job summary instead.
      Report each run and attempt separately.
      No run is taken again for its result. A run the kit refuses gave no figure, so
      it may be taken again, and the description gives the refusal and the kit's reason for
      it; a case that still cannot be counted sends the change to measured. A cost inside the
      budget is weighed in review against what the change is for. A saving is claimed in
      instructions, not as a CPU-cost win. A change that stays counted under point 2.1 needs no
      cycle reading or plan. Points 2.2 to 2.4 still apply.

      **Measured.** Give the counted figures alongside user and kernel cycles per request under
      equivalent load on a quiet Linux bench host. Name the affected workloads, including any
      uncovered path that sent the change here; a nearby unaffected route does not count. Give
      base and head, answers and their intentional differences, failed requests, the cycle split
      and per-pair results as below. The plan, its addenda and its notes belong to this way
      alone; the trend's standing plan is separate. Once declared, a plan stays measured.

      <a id="fixed-placement-gates"></a>**New measured plans.** Before any turns, declare
      the fixed PR class for each affected workload from
      [Choice 72](docs/design/072-placement-runs.md). A new plan is `"plan": 2` and declares
      a shuffled class (`ordinary-shuffled`, `pipeline-shuffled` or `delay-shuffled`) or
      `brotli`; it declares a class of pads alone (`ordinary`, `pipeline` or `delay`) only
      where a side has code aligned beyond 16 bytes, which the kit checks from each side's
      record and refuses otherwise. A plan 1 with a fixed class is refused where its base's kit
      already has plan 2 or the checkout cannot read the base. A plan written as plan 1 with
      `"pilot"` or a number reads at the trend's +1% margin and is not a counted pull request
      reading. A reading already decided stands under the class it was read with.
      State why the actual request and server work fit the class. The
      [placement kit](bench/placement/README.md#fixed-pr-classes) resolves K from the class;
      there is no separate pilot or earlier sizing result. Use four recorded pairs, three-second
      turns and the same-run A/A in both directions. Record the CPU model drawn; do not choose
      hosts by their model or by a reading. The plan still verifies answers, pins separate CPUs,
      and records and checks all scheduled placements and counters as below. If no class fits,
      the current rule has no placement reading for that workload: report it and take it to the
      maintainer, not to a smaller or unrelated class.

      The margin is **+2% in user plus kernel cycles per request**. Both A/A upper bounds and
      the change's one-sided 95% upper bound must be strictly below +2%; equality does not
      pass. A missing bound or unresolved A/A is not a pass. The report also gives +2% of total
      cycles as a fraction of base's user cycles, assuming unchanged kernel cycles; it is not
      a second threshold. A CPU-cost win still requires the predeclared worthwhile reduction,
      the change's bound at or below its negative, and both same-run A/A lower bounds above
      that negative. Retain all figures. For a fixed class, at most one retry is allowed. Declare
      the retry before the first plan's first turn. Run it only when the first run is complete
      and its A/A reads `not resolved`; an incomplete run goes to the maintainer. Use the same
      plan with `retry: true` on the affected workload (1.5 times its class K, rounded up) and
      resolve it with `--retry-from` to bind the first report's digest. Keep both reports. An
      unresolved reading without this retry needs the maintainer's recorded decision, not a
      counted pass.
      The [correctness-cost policy](#accepting-a-correctness-cost) is unchanged.

      For a new plan, the placement comparison reads the affected path directly; a single-build
      layout floor or default band cannot clear it. Keep applicable catalog comparisons and
      their own A/A as below. Where a catalog target has a predeclared matching workload, its
      +2% placement pass may stand in for a catalog result inside the band or with an unresolved
      but complete A/A; the catalog's +1% threshold and outside-band miss still bind, and a
      missing bound is still a failure. Report the affected-route, memory and waiting readings
      as applicable. The older single-build and pilot rules below are retained for already
      declared readings; they do not size a fixed-class gate or a new trend run.

      <a id="accepting-a-correctness-cost"></a>**Accepting a correctness cost.** Correctness,
      security, privacy and reliability come before performance. Under item 2, a necessary fix
      can merge or ship when it misses a performance target or cannot establish a pass. This
      applies to ordinary as well as exceptional paths. Use the smallest fix that preserves
      the guarantee; this policy does not cover features, performance-only changes, or unrelated
      regressions.

      Show a regression test that fails on base and passes on head. Verify behavior on both
      builds and compare equivalent workloads before and after: the affected case, its nearest
      unaffected counterpart, and ordinary paths through any shared code. Name the paths those
      controls cover. Report the tools, runs, costs, misses and what the evidence cannot show.
      Keep `Request path: measured` for a request-path change using this policy. An instruction
      count can show an instruction cost; it cannot pass a cycle margin or establish a speedup.

      An independent reviewer checks the fix, its scope and the evidence. Before merge, the
      maintainer authorized to make the merge decision may accept a bounded, non-material cost
      without separate approval or a dedicated cycle study. Document the decision on the PR for
      the exact reviewed head: what cost is accepted, on which paths, why the fix needs it, and
      what remains unknown. If the available evidence cannot bound the likely user impact, or
      the regression is material on any affected path, obtain explicit project maintainer
      approval for that tradeoff before proceeding. How often users take the path informs the
      decision but does not remove that approval. Record what further evidence is needed or
      why the risk of waiting warrants shipping first. Missing or inconclusive evidence is not
      a pass.

      In the decision, link a follow-up for each accepted regression or unresolved performance
      target. In the issue, name the affected workload, the measurements or uncertainty, and
      what to measure to verify recovery without backing out the fix. Do not change the reported
      benchmark verdict. Required checks, independent review, release safeguards and the trend
      still apply. For an embargoed fix, record the decision, evidence and follow-up privately
      as described in [Urgent patches](docs/releasing.md#urgent-patches).

      **Trend.** The maintainers own the weekly run; the coordinator runs it and handles
      investigation with them. Read `main` across placements against the last release weekly
      ([the standing plan and command](bench/placement/README.md#the-trend),
      [saved rows](bench/placement/trend/README.md)). A workload is flagged when its lower bound
      is at or above +2%. A pass says no such rise was shown; it does not establish that the cost
      is under +2%. An unread workload is not a pass. The row gates no PR; only a release
      candidate from `main` needs release evidence, under
      [Release readiness](docs/releasing.md#readiness-checkpoints). No row reads an untested commit
      or a workload outside its plan.

      The release comparison can miss a step after earlier savings and cannot separate one
      merge from another. The same run compares the standing workloads with the newest
      previous row's exact head when it differs. Both pairs use K = 69 for `plain` and 49 for
      `unstaged`, without a pilot. Each pair's own A/A must resolve below +1% both ways;
      when that head is the release's own commit, the release pair is that comparison, read
      under both rules.
      A lower bound strictly above +0.5% flags release readiness, not a pull request. Do not
      subtract two release-relative rows or call an unavailable comparison clear.
      The maintainer investigates a flagged step; when its row-over-row lower bound is at
      least +1%, bisect the first-parent merges between the two exact heads with the same
      workload and a resolved A/A at each measured midpoint. Keep the run records, confirm the
      smallest narrowed interval with a direct comparison, and do not classify an unresolved
      midpoint. For smaller or diffuse drift, triage counted deltas and affected paths across
      the period instead of attributing the sum to one merge, from the counted tables in-scope
      merged pull requests record; a pull request out of Request Cost's scope has none, which is
      missing evidence, not a zero. The standing weekly set stays `plain` and `unstaged`:
      Request Cost counts JSON, POST, pipelined and compressed requests on every pull request in
      its scope, and measured changes to locks or shared atomics use
      [`multiworker`](bench/placement/README.md#two-workers) (a change that keeps an atomic's
      operations, as item 2's first kind says, is not one)
      ([design Choice 76](docs/design/076-counted-or-measured.md) says why, and when that
      changes). Bisect is manual, by the procedure above.

      The temporary pilot-sized +1% fallback for new plans would have applied only if the
      previous-head comparison missed its deadline: the fourth weekly row or 35 days after
      the policy merged, whichever came first. The comparison ran in the fourth row
      (2026-12-14), so the fallback never took effect. That is separate from the release
      decision on the unread `plain` comparison. Do not change a plan already declared.

      A reading published under the rule as it stood before this paragraph was on `main` stays
      published, is never withdrawn and is read by the rule it was made under. One that was not
      decided (inside the spread or the band, or an A/A not resolved) does not keep its pull
      request from being counted. A decided miss keeps its pull request measured, unless the
      maintainer decides otherwise on that pull request, in the maintainer's own words. The
      description shows the reading as published beside what decides the change now.

      One decided miss keeps no pull request measured, whenever it was published (the
      maintainer's decision of 2026-11-29;
      [design Choice 76](docs/design/076-counted-or-measured.md) has the words): an idle
      reading that missed by resident growth, which decided before allocator live bytes did, on
      a pull request whose head has since been counted against its base with live bytes
      unchanged. Unchanged means every idle reading the hosted job takes was compared, and in
      each the median of head's three growths of allocator live bytes equals base's. An idle
      case that still has no valid comparison (not compared, or refused with no run taken in
      its place) is not an unchanged one, and neither is a rise inside
      the allowance: those wait for the maintainer's word on that pull request. The miss keeps
      its verdict, stays published and is shown in the description; it is only no longer a
      reason for the measured way. Every other reason stands: a kind of change above, a miss of
      instructions or allocations, a declared plan.

      The rest of this point is the measured way's.

      For changes exercised by the catalog item page or item JSON, use
      [`bench/fullstack/count-pairs.mjs`](bench/fullstack/count-pairs.mjs). It runs
      [`bench/fullstack/count.mjs`](bench/fullstack/count.mjs) with target `page` or `json`, three
      counted loads per invocation in one container and a fresh round name each time, reads each
      invocation from the least of its three loads in user plus kernel cycles a request, records
      all three and reports, for each side, how many loads were more than 10% above their own
      invocation's least and how many invocations' least was more than 10% above the side's
      median least, tags each build in turn with the
      image name that script expects, and runs, beside the change's pairs and in the same run, an
      A/A of the count's own: the base's image against itself under the same two names. Until a
      run's own A/A resolves, the count neither holds nor clears. The A/A resolves when both of
      its bounds, as recorded and with its labels swapped, less +1%, are inside the default band
      (below). Where the A/A is complete, with both bounds, and does not resolve, the change's
      reading on that target is "not decided", read as one inside the band is, whatever the
      change's own bound. This changes what passes: a miss whose run's A/A does not resolve no
      longer holds the pull request by itself, and is reported as not decided. Where the A/A has
      no bound (an invocation that failed, pair 0's included, too few pairs), the count failed, as one whose change
      has no bound has: it returns to the maintainer and does not pass until the maintainer
      decides. A plan declared before this rule was on `main` is read by the rule as it then
      stood. The A/A doubles a run's time. Its page
      ([The catalog count and its A/A](bench/fullstack/README.md#the-catalog-count-and-its-aa))
      says why: the count read `json` a miss for an image against itself
      ([#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)).
      Each invocation is read from the least of three loads because a whole load now and then
      runs far slower than the rest, and one such load in one invocation could decide a pair
      ([design Choice 72](docs/design/072-placement-runs.md)); a count a plan declared
      before this was on `main` is taken with one load, as declared. The least does not see a
      change that only makes slow loads more frequent, so where the change's slow loads, `head`
      less `base`, are more than 1.75 times the square root of the recorded pairs, rounded up
      (10 loads at 30 pairs; derived in
      [`evidence/catalog-least-of-three-margin-2`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin-2/catalog-least-of-three-margin-2)),
      the count reports that with its verdict and goes to the maintainer: a reading that would
      pass is not decided and does not pass on its own, and a miss still holds.
      How the two targets are read under a plan that reads the change across placements on a
      probe is said with the default band, below. Otherwise, measure the affected route with an
      equivalent under-load test; an unaffected route does not count. Alternate the two
      release builds, verify the response bytes and headers before measuring, and report any
      failed requests.

      Compare the change in **user plus kernel cycles per request within each pair** against
      the smallest worthwhile reduction, declared before running. A run's plan, with everything
      item 2 has declared before a run, is declared when it is posted on its pull request or
      issue, or pushed under a tag, and names the commits it reads (a change's base and head); a
      plan older than this sentence on `main` is declared as it was. Report the number of pairs,
      best, median and range, and the per-pair changes. Report the user and kernel split and,
      when adding or moving code, user L1 instruction-cache misses per request as diagnostics.
      The counter records perf's running percentage and requires a reported 100% for every
      counter it uses. Do not claim a CPU-cost win if either cycle count is missing or unusable
      (`null`) in either build, or if the bound on the paired changes does not establish the
      predeclared margin. Say what the run did not resolve. Retired instructions measure work,
      not speed; fewer cycles per request show lower CPU cost, not lower request latency.

      The no-regression margin is separate from that smallest worthwhile reduction: a workload the
      change should leave as fast as it was is held to +1%, declared before the run. Read on one
      build of each side, if the one-sided 95% upper bound on the median per-pair change in user
      plus kernel cycles per request is under +1%, the margin is met. If it is at or above +1%,
      the margin is not met, with one exception, for a negative control: a workload the run's
      plan (its `margin.md`) names before the run as one whose code paths the change does not
      touch, with the reason, which the pull request's review accepts. A workload the change
      touches is held to +1% with no floor, however flat its instructions, and so is a workload
      not named so before the run; a declaration is never added or changed after a run to clear
      its result, and a plan that made +1% decisive before this exception existed stays bound by
      it. This single-build reading and the CPU-win rule above do not decide a touched workload
      whose single-build bound's distance from its threshold is inside its recorded placement
      spread or, where none applies, the default band, or one read across placements (a
      threshold one build read outside stays as that build read it in a pull request's
      comparison); both are decided as described below.

      A negative control whose bound is at or above +1% but under the layout floor that applies
      to it may go ahead when its user instructions pass a screen: the median of the paired
      changes in user instructions per request is between -0.02% and +0.02% and its one-sided 95%
      upper bound is at or below +0.02%, compared unrounded. The pull request reports it as
      "missed +1%; placement and regression not distinguished", not as having met the margin or
      as unchanged speed, with its user and kernel split. This is a screening rule, not an
      equivalence test: it does not show that the control's instructions or CPU cost are
      unchanged. The exception never covers a bound at or above the floor or a regression other
      evidence corroborates, and does not replace the affected-route measurement above or the
      memory and waiting measurements below.

      A floor applies to a negative control in one of two ways; with neither, the control is held
      to +1%.

      The recorded floor, +1.62% ([design Choice 71](docs/design/071-layout-floor.md)),
      applies to one workload, the one it was calibrated on: `plain`, a `GET /private` with no
      request header of its own to the probe app the Choice names, answered `200` with the record
      page for one visitor. It applies to no other workload or request, and only to a run that
      records a setup matching the calibration's in every item below. Any VM counts if it matches;
      a difference in any item means no recorded floor.

      1. CPU: Xeon Platinum 8358, one thread a core.
      2. Kernel: Linux 6.12.117 (Debian's `6.12.117+deb13-amd64`).
      3. Allocator: jemalloc 5.3.0 by `LD_PRELOAD=libjemalloc.so.2`, with
         `MALLOC_CONF=background_thread:true,tcache_max:65536` exactly: the starter image's
         setting when the floor was measured. The image now sets 512 KiB
         ([design Choice 23](docs/design/023-jemalloc-image.md)), and a run with that has no
         recorded floor.
      4. Pinning: the server on one CPU, the load on two others and the driver and `perf` on a
         fourth, all four distinct.
      5. Build: rustc 1.100.0 and LLD 23.1.5; the probe built as the receipt's `build.sh` builds it,
         with the repository's release profile (`opt-level = 3`, thin LTO, one codegen unit),
         features `json` and `compress`, and zstd linked to the system's `libzstd`
         (`ZSTD_SYS_USE_PKG_CONFIG=1`); the same third-party crate versions as the receipt's
         `probe/Cargo.lock` and Debian's `libzstd1` 1.5.7+dfsg-1.
      6. Load: `wrk` 4.1.0 with `-t2 -c64` and 3 s turns; every turn, warm-up included, on a
         freshly started build; the two builds' order turned every pair; 100 recorded pairs after
         one that is not; the bound the 59th of the 100 sorted per-pair changes.

      Any other negative control, and `plain` on any other setup, gets a floor only from its own
      A/A layout control in the same run, under the run's protocol and measured on each negative
      control whose miss it would waive, named in the run's plan before the run and built from the
      candidate's base commit with the candidate's build inputs. On each such workload it makes
      three comparisons: main
      against main built twice, and main against main with each of the receipt's two pads (one
      never-called function of 40 bytes, and one of 3,100 bytes, `variants/pad40.diff` and
      `pad3100.diff`). Each is 100 recorded pairs after one that is not, read with the
      candidate's statistic: the one-sided 95% upper bound on the median per-pair change in user
      plus kernel cycles per request, the 59th of the 100 sorted changes. A comparison with fewer
      than 100 valid pairs gives no bound, and the control gives no floor. If the control
      qualifies, the larger of its two pad bounds on a workload is that workload's floor if it is
      at or below +2%. A layout bound above +2%
      gives no floor, not a floor of +2%: that run holds every workload to +1%. A negative control
      without its own qualifying A/A in that run is held to +1%.

      A layout control, the recorded one or a same-run one, qualifies only if the run records that
      it passes every check below. If any check fails, the control gives no floor and the run
      holds every workload to +1%.

      1. Each comparison's two builds answer the workload's request with byte-identical status,
         headers but `Date`, and body, compared with only the `Date` header removed. (The
         recorded control passed this as its kit compared, with more normalized; the Choice says
         why that is accepted for its receipt alone.)
      2. Main built twice is byte-identical and meets +1% on that workload.
      3. The pad is present in the padded binary and moved code: the count of function symbols in
         both binaries whose addresses changed is above zero.
      4. Every counter ran 100% of every turn, and the load tool reported no error in any turn.
      5. Each pad comparison passes the user-instruction screen above, as a candidate must: its
         median between -0.02% and +0.02% and its bound at or below +0.02%.

      A layout floor never applies to the benefit side: it cannot establish a CPU-cost win, which
      the rule above decides as before.

      A workload the change touches may instead be read across placements, when the run's plan
      names it before the run with the numbers below
      ([design Choice 72](docs/design/072-placement-runs.md)). Builds of one commit whose code
      sits at different places have differed by up to about 4% in a touched request's cycles
      either way (one start each, so placement and the process's start were not told apart there),
      so a single build of each side can pass or miss +1%, or show a CPU-cost win, by where the
      linker put the code. That Choice
      records a placement spread for a workload (the lowest and highest placement median of its
      A/A across placements, as the Choice prints them to two decimals) and the setup it was
      measured on. A spread applies only to a run that matches that setup in each of: the probe
      program and its features, the workload's request and the configuration it is sent to, the
      allocator, its settings and any other library preloaded beside it, the turn protocol (every
      turn on a freshly started build, the
      server, the load and the driver with `perf` each pinned to CPUs of their own, `wrk -t2 -c64`
      and 3 s turns) and the CPU model (each recorded spread names its own: a Xeon Platinum 8358
      for the first run's two, an 8280 for the second's one). A
      run that differs in any has no recorded spread for the workload
      until a placement run on its setup records one. The number of pads is not part of the
      setup: recorded spreads apply to one- and two-pad runs, and an eligible one-pad A/A
      can size a two-pad run. Where no recorded spread applies, use the
      **default band**: from the lowest low end to the highest high end among the spreads the
      Choice records, as the Choice prints the band on `main` when the plan is declared (-2.98%
      to +3.33% today), whatever a later run records and whatever reads the workload,
      the catalog count (`bench/fullstack/count-pairs.mjs`) as much as a probe. The test is one: a single-build bound's
      distance from its threshold (the bound less +1% for the margin; the bound plus the smallest
      worthwhile reduction for a CPU-cost win) is **inside** the spread that applies, or the
      default band where none does, when it is at
      or above its lowest and at or below its highest, and **outside** otherwise. Inside
      does not decide, a pass as much as a miss, and a win no more than a loss: the pull request
      reports it as "inside the placement spread: not decided" (or "inside the default band"),
      which does not pass and claims no
      win, and reads the workload across placements in a run whose plan is written before that
      run. Outside, the single-build bound is
      the reading by the rules above, binding by policy, not because placement is shown unable to
      move it. Each threshold a plan declared for a workload, its margin and a reduction, is
      tested on its own distance: one outside stays as one build read it, whatever a placement
      run then reads, and that run reads only those left inside, but for the case that follows.
      One case is read otherwise, the catalog's `page` and `json`, since no tool reads the image
      `count.mjs` starts across placements
      ([design Choice 72](docs/design/072-placement-runs.md)). Where a plan reads one or more
      workloads across placements on a probe, each on the path the change touches (an unaffected
      route does not count, as above), all the workloads it reads so are what item 2 asks of the
      change's cycles, each held as the plan declares it and as this item says: no margin, A/A
      or placement is loosened. The plan also names before the run, for each of `page` and
      `json` the change exercises, which of those workloads runs the changed code that target's
      request runs, with the reason, which the pull request's review accepts. A target the plan
      names no such workload for, as where its probe has no request that runs that code, is not
      under this case until a plan of the pull request names one; a workload named for a target
      is not replaced after it is read. Until one is named the target is held as any other
      workload is, and inside does not pass. For this case a workload on that path may be read
      across placements whatever a single build of it read. Where one build read it outside its
      spread or the band, that reading still binds, as above: the reading across placements then
      changes nothing for the workload, and brings the target it is named for, which is
      otherwise held as any other workload is, under the case only if its A/A resolves and its
      bound is under +1%.
      `page` and `json`, whichever the change exercises, are still counted, once
      for that plan, with `count-pairs.mjs`: one build of each side, declared in the plan with its
      pairs and its checks before the plan's first turn and before the count is taken, and each
      bound reported with where its distance from +1% lands against the default band as `main`
      prints it when the plan is declared, beside its own A/A's two bounds; a count an earlier
      plan of the pull request declared and took is this plan's too and is not taken again.
      Where the count's own A/A resolves, outside the band binds for the margin, as above: a
      distance above it is a miss, and one below it meets the margin. Where the A/A has both
      bounds and does not resolve, the count is not decided: it holds and clears nothing, and is
      read as one inside the band is, so a miss there does not by itself keep the pull request
      from passing. Where the A/A has no bound, the count failed, as below. Inside is reported as
      "inside the default band: not decided" and, for these two workloads under such a plan, does
      not keep the pull request from passing. No win is claimed from either count. A count is not
      taken again for its result, and one that fails (a failed request or invocation, pair 0's
      as much as a recorded pair's, a counter under 100%, too few pairs, in the change's pairs or
      its A/A's, so that either has no bound)
      returns to the maintainer and does not pass until the maintainer decides; the author runs
      nothing again. A plan declared before this case was on
      `main` is read by the rule as it then stood (the four pull requests named in the Choice's
      linked catalog decision follow that decision as posted), and one
      declared before the count had its own A/A by the rule as it stood then, without one.
      In a pull request's comparison, a workload with no single-build bound (a run that failed,
      too few pairs) does not pass, as before, and a control the plan declared keeps
      [design Choice 71](docs/design/071-layout-floor.md)'s rule. Item 2's other requirements
      apply to a run read across placements as to any other: every counter at 100%; the user and
      kernel split and, when the change adds or moves code, user L1 instruction-cache misses per
      request, reported across placements as cycles are; and the affected-route, memory and
      waiting measurements. The plan states (with the exceptions for balanced-phase blocks below):

      1. Placements: each side is compiled once, and its K placements are that build's final link
         run again with one more object, a function of a declared size that nothing calls (a pad),
         placed first in `.text` by `-Wl,--symbol-ordering-file`, so every other function moves by
         the pad and keeps its order and its neighbours. The plan lists every such pad's size,
         spread across the phases of a 64-byte line and a 4 KiB page and up to about 40,000 bytes.
         Placement i of the change is base with pad p_i against head with pad p_i. Before
         anything is measured, the run records that the link run again without a pad is
         byte-identical to the build's own binary; that each placement has exactly that binary's
         functions and the pad, the pad first, every function moved by exactly the pad's size (so
         the placement has the line and page phase the plan declared; with code aligned beyond 16
         bytes on either side, the fifth point's check instead) and every pair of neighbours
         still next to each other in order; that each placement of one build has a SHA-256 no
         other placement of that build has (base and head at one pad may be one binary, when the
         change compiles to the same code); and that each answers the workload's requests as the unpadded binary does: status, headers but
         `Date`, and body as received. Only between binaries with different digests does the kit
         [normalize each answer's own shell key](bench/placement/README.md#shell-key)
         in the final header and exact copies of Corten's tag. A plan can mask no body bytes and only the header values
         it names, each one that differs between two starts of one binary (a keyed
         `ETag`). A header value the workload's cost depends on, as `kept`'s depends on `Age`, is
         masked for that comparison only if it can differ between starts, and is then checked
         separately against the value or range the plan states, not accepted as any number.
         The run also records, from the unpadded link's map, what the fifth point asks of every
         run, with code aligned beyond 16 bytes or without.
         A class read with a shuffled link order ([Choice 72](docs/design/072-placement-runs.md))
         varies the neighbours too: each placement is its pad and a link order, every `.text.*`
         input section after the pad in the order LLD's seeded shuffle gives for a seed derived
         from the plan's seed and the pad's size. Base and head at one pad share that seed, which
         gives them one order only when their lists of `.text.*` sections match (any change to the
         list gives them unrelated orders), and the A/A's two sides never share one. The kit lays
         each link twice and stops the build when the two are not byte-identical; the run records
         each placement's link seed (`link-orders.txt`) and, in place of "every function moved by
         exactly the pad's size" and every neighbour kept, its layout check: that each function
         lies after the pad at its unpadded address modulo 16 (or
         its input section's alignment, when that is less) and that at most half of the
         neighbours are still next to each other in order. Its other checks stand. Such a class
         takes no second pad, so a side with code aligned beyond 16 bytes is read with a class of
         pads alone.
      2. Pairs: R recorded pairs per placement after one that is not, every turn on a freshly
         started build, as above, so a placement and a process start are told apart.
      3. The statistic: per placement, the median of its R per-pair changes in user plus kernel
         cycles per request; across placements, the median of the K placement medians and its
         one-sided 95% upper bound, the j-th smallest of them, j the smallest rank with
         P(Binomial(K, 1/2) >= j) <= 5% (the 20th of 30, as the 59th of 100 is for pairs). K is
         one that has such a rank, at least 5. Its 95% is nominal: it holds if the placement
         medians are independent draws with a common median, and the plan's pads are a declared,
         phase-balanced set rather than a random sample of the builds a change can land in, so
         the bound reads the change across those placements, not across every placement.
      4. Resolution: the same run reads an A/A on the workload: the change's base commit against
         itself, compiled once with the change comparison's build inputs and run with its probe
         program, workload and load inputs, with the same K, R and statistic, base with pad p_i
         against base with pad q_i from a second list of sizes, no size in both lists, chosen so the
         pairs themselves differ in phase: across the K pairs, the 64-byte-line phases of p_i and
         q_i (each size mod 64, in steps of 16) take all 16 ordered combinations (K distinct ones
         when K is under 16), and q_i - p_i mod 4096 takes K distinct values, at least
         floor(K / 8) of them in each quarter of a page, which the plan lists and the run
         records. The A/A is read twice from the same pairs: as recorded, and with its lists' labels swapped (each
         per-pair change B / A - 1 read as A / B - 1), since a list whose placements happened to
         run faster would lower one reading's bound and raise the other's. Its bounds in the two
         readings are what the run can resolve, and its lowest and highest placement median as
         recorded are the spread the Choice records for the workload, if the plan declares
         before the run that it records one. If either bound is at or
         above +1%, the workload is **not resolved**, and not resolved does not pass, whatever the
         change's own bound. Only a complete, resolved A/A records or replaces a spread, through a
         pull request that changes the Choice. A pull request that records or replaces a spread
         restates the default band in the Choice and in this item. A run reads the spread
         recorded in the Choice on `main` when its plan is declared, whatever a later run records.
      5. Nothing about code aligned beyond 16 bytes, which the run records and checks. C code a
         dependency compiles can align input sections of `.text` to 32 or 64 bytes, and a pad can
         then move some functions, and the data after `.text`, by other than its size
         (see the transition below for pull requests whose placement runs predate this point).
         In every placement run the unpadded link the first point compares with the build's own
         binary is made with LLD's map (`-Wl,-Map`). Before anything is measured, the run records
         from that map, and the pull request reports, each input section of `.text` aligned beyond 16 bytes, in order with
         its alignment, and every symbol the map lists in `.text` from the first of them on (the
         side's list of functions: the map gives a symbol no type), by symbol, archive and archive
         member, or object file where it is in no archive, as the map names them, less directories;
         each side's map is kept with the run's results. A run whose plan was declared before this
         point was on `main` is read by the rule as it then stood, and any other without that record
         has no reading across placements. A plan may not build the C code with flags chosen for
         the measurement that leave no such section, to be read under the first point alone. A
         probe built without the feature that links it is another program: it cannot stand in
         for a request that needs the feature or whose affected path changes when it is compiled
         in. Where either side has such a section, the rest of this point holds for both, in the
         change comparison and the A/A; a pilot, an A/A with a plan of its own, is held to it by
         what its own sides show.

         Every placement then has a second pad, whose size no plan lists: a function nothing calls,
         aligned to 16 bytes, that the ordering file does not name and the link line gives last, so
         it is laid last in `.text`. One rule sizes it: `.data`'s offset in a 64-byte line is the
         unpadded link's plus the first pad's size, mod 64. The run links each placement with second
         pads of 16, 32, 48 and 64 bytes, keeps the smallest whose map shows `.data` there, and
         records a line a placement with that size and `.data`'s address.

         Each placement's measured binary is linked with its map, checked against the unpadded
         link's in place of "every function moved by exactly the pad's size": `.text` begins where
         it did and holds the first pad's section, of the plan's size, then the unpadded link's
         input sections in its order, each with its size and alignment, then the second pad's
         section, of one of the four sizes; in both links every input section begins at the first
         multiple of its alignment at or after the end of the one before it; every symbol of `.text`
         is in the same input section in both links, as far from its start; and `.data` is where the
         rule says. The first point's other checks stand, with both pads among a placement's
         functions and the first pad first.

         A side with no reading across placements does not pass and shows no win. A side has none,
         for any workload, in three cases: an input section of its `.text` is aligned beyond 64
         bytes; an input section whose name begins `.text.` and matches
         `\.(_R[A-Za-z0-9_.$]+|_ZN[A-Za-z0-9_.$]*17h[0-9a-f]{16}E(\.llvm\.\d+)?)$`, so ends in a
         Rust-mangled symbol (`_R...`, or the legacy `_ZN...17h<hash>E`), lies at or after the first
         section aligned beyond 16 bytes, or in another output section (Rust code under a name that
         is not mangled is not seen); or none of the four sizes puts a placement's `.data` where the
         rule says. The pads do not vary where a function on a side's list lies in a 64-byte line
         as they vary the code before it: from the first section aligned to 64 bytes on, a function
         is in every placement where the side's unpadded link has it, and one listed
         before that section, or on a side with none, is there or 32 bytes from there. That is a
         limit of the reading and refuses none: what one such place costs a request no reading says,
         and each side's list in the pull request shows which functions the limit covers.

         **Transition for previously measured aligned code.** A pull request with such code on
         either side got no bound from padded turns under the old check. Its first plan after
         this point reached `main` is read only if it changes from the prior plan only what
         this point or a rule merged since requires, and is declared before any further padded
         cycle turn, including a pilot's and on any head. The condition is tested once per
         pull request; if missed, the pull request has no reading across placements. It does
         not apply if the earlier plan had counted no such turn. If the intervening sizing rule
         requires a new K, declare both parts before the first pilot turn: an A/A pilot at 100,
         followed by the gated comparison at each workload's smallest passing K from that
         pilot, using the lists from `pads.mjs` at `evidence/placement-sizing-1999`. Publish each
         K and its lists before any gated turn. A workload this pilot does not size has no
         reading across placements for that pull request; there is no second pilot under this
         transition. A binding single-build miss is not cleared.

      **Balanced-phase blocks.** A workload's new plan may declare `"balancedPhase": true` before
      its pilot's first turn, with a link to the earlier ordinary pilot and its diagnostic and the
      pilot record's SHA-256 in `phaseFrom`. Supply `--phase-from <ordinary pilot results dir>`
      when resolving every non-dry balanced part, pilot or gated. The kit verifies the same setup,
      workload and R, eligibility, no K through 254 and a positive descriptive line-phase screen.
      The screen holds out one placement at a time and predicts its median with the arithmetic
      mean of the other medians in its ordered pad-phase cell. Each of the 16 cells needs at
      least three placements. The predictor must remove at least half the squared error of
      predicting from the mean of all other medians regardless of phase. Replay re-verifies admission only
      if given the ordinary pilot results with `report.mjs --phase-from`; otherwise it labels the
      admission as recorded at resolution. The author cites the maintainer's approval; reviewers
      check approval, publication before the first turn and no earlier binding miss.
      Never run the candidate to choose the protocol. A prior gated reading or binding
      single-build miss stands. K is 5 to 254 **blocks** per
      comparison, each four placement pairs. The change and its same-run A/A use the same pad
      pairs in the same seeded order; run both comparisons at each placement before moving on.
      The base uses list p, and the head and the A/A's second side use list q.
      Each side visits phases 0, 16, 32 and 48 once per block; the offset
      difference visits each page quarter once. In pad-list order, each four-block rotation covers
      all 16 ordered combinations and each 64-block cycle uses all 256 aligned differences once.
      These cycles are not prefixes of seeded execution order; pad sizes never repeat in either order.
      For each of the R recorded repetitions, average each side's four costs per request before
      taking their ratio, then take the median of those R changes per block. Use block medians
      for the unchanged sizing and bounds, including the same-run A/A in both directions. Size
      only from a balanced-phase A/A checked by the kit; report the four phases separately as
      diagnostics, not as bounds or alternate readings. If a block verdict passes, identify any
      same-phase cycle median at or above +1% beside that verdict without changing the verdict.
      An incomplete block gives its comparison no bound; continue in the declared order without
      rerunning or replacing placements. Do not declare a block A/A as recording a single-placement
      spread. Budget host time before the pilot; decline a sized run that will not fit instead
      of lowering K.

      The margin stays +1% with no floor: the workload meets it when the change's bound across
      placements is under +1% and its A/A resolves. A placement that fails a check above, or has
      fewer than R valid pairs, leaves its comparison with no bound, which does not pass; no
      placement is rerun, replaced or dropped for its result. A layout floor never applies to a
      workload read across placements. In a pull request's comparison, a single-build run
      stays valid, and binding for each
      workload its plan read that way whose distance from its threshold is outside the spread or
      the default band, by the test above, or that had no spread that applied under a plan
      declared before the Choice on `main` gave a default band, which the band does not test
      (a control
      keeps [design Choice 71](docs/design/071-layout-floor.md)'s rule): a placement
      run declared after it does not clear such a miss. The benefit side may use the same protocol
      if the plan declares it, with its smallest worthwhile reduction, before the run: a CPU-cost
      win then needs the change's upper bound across placements at or below minus that reduction,
      and its A/A's one-sided 95% lower bound (the (K + 1 - j)-th smallest placement median, the
      11th of 30) above it in both readings, and the A/A resolved as above: a run whose A/A is
      not resolved establishes no win either. The reading measures the change across the plan's
      placements, not the release binary, which has a placement of its own: the unpadded build,
      which no comparison the gate reads includes (the runs so far read it only in a
      diagnostic).
      A run of K = 30 placements of R = 8 pairs, for the
      change and the A/A on `kept` and an A/A on `plain`, takes about 2 hours on a c-8 (the first
      run: 99 minutes of turns after 2 minutes of checks, besides setup and builds). That size is
      the first run's, not one to assume: in the second run one of two A/As of that size did not
      resolve, its placement medians spreading 1.97% where the other's spread 1.17%, and the
      Choice works out, on a model of its own, that an A/A of 30 placements fails one of its two
      readings more often than not at the first figure and about one time in five at the first
      run's own. More placements generally narrow the bound wherever the spread comes from, though not
      at every step of K (the bound is an order statistic), and the plan
      sizes each workload's K before the run from an eligible A/A on the same setup (the spread
      matching criteria above), workload and R. An A/A is eligible only if all declared
      placements have all R pairs, the execution order uses a declared seed saved with the
      results, and the kit's diagnostics do not reject independence or stability over time
      (lag-1 autocorrelation and Spearman correlation with run order, each a permutation test
      at p < 0.05). Its two-sided interval from rank K + 1 - j to j must contain zero.
      Whether it resolved +1% does not decide eligibility.

      Without an eligible A/A, first declare a separate pilot with the same setup, workload
      and R and a declared, saved execution-order seed. Use 100 for its K unless the plan
      justifies another K of at least 30 that the pads allow. It reads only the spread of
      its medians; it never runs beside a change comparison, and its turns do not count in
      the gated run. An ineligible pilot sizes nothing; except under the aligned-code transition
      above, a new plan can run another pilot at larger K or with the cause of ineligibility
      changed.

      The kit estimates the chance that an A/A fails either reading, using normal medians
      centred on zero at the eligible A/A's standard deviation and a smoothed resample of
      its medians centred on their median in each reading. Keep both models unless
      Shapiro-Wilk or Anderson-Darling rejects normality at 5%; then keep only the resample.
      Check the exact declared K, not a rounded-up minimum, for every workload and each
      retained model. For ordinary placements use the kit's sizing calculation
      `sizePilot(readPilot(dir), { K: [K], draws: 200000, seed: 1983 })` in `size.mjs`:
      compare each model's failing draw count in `rows` (`Math.round(rate * draws)`) with
      10,000, not the printed rounded rates or minimum K. Use the corresponding kit sizing
      for blocks. The declared K must meet 5% under each model used and admit the required
      pad lists; ordinary lists need 2K distinct sizes in multiples of 16, with at most 256
      distinct aligned page differences (the kit supplies lists through K = 254).
      If no allowed K meets the test, declare none; only a new eligible A/A at another R
      or on another setup can then size an ordinary run. An ordinary pilot's sizing refusal
      can support a balanced-phase plan only under the conditions above. No plan takes a
      smaller K than the models ask. The size is that setup, workload and R's, not a constant
      (the Choice's fourth run took 100 placements on
      `old`, and its medians, at a standard deviation of 2.05%, give an estimated 69 by the
      smoothed resample, where the normal model, which they reject, gives 91); K = 30 is not to be
      used by default; and the run's own A/A still decides.

      <a id="workloads-on-separate-hosts"></a>**Workloads on separate hosts.** A new measured
      plan may run its across-placement workloads at the same time on separate quiet, dedicated
      Linux hosts ([design Choice 72](docs/design/072-placement-runs.md)). This does not split
      single-build comparisons or their [Choice 71](docs/design/071-layout-floor.md) layout
      controls. A plan run on one machine posts no host assignment and may reboot between parts.
      If any part runs on another machine, whether for a split plan or for a gate run on another
      machine of the pilot's CPU model, post each machine's machine ID fingerprint and Linux
      boot ID before its first turn under the plan, including a dry-run turn. A part whose saved
      IDs do not match the posted IDs for its machine is not read.

      Never run the candidate to choose the hosts. For a split plan, assign each workload to
      a host label in the posted plan before the plan's first turn anywhere, even if its
      workloads run serially. Declare the common setup, including one exact CPU model for all
      hosts (`"split": true` and the full `cpuModel` in `plan.json`'s `host`). Declare any
      differences in kernel or microcode by host and report the observed versions with the
      results. The differences do not relax the setup matching required for sizing. The
      [placement kit](bench/placement/README.md#what-it-does-not-do) gives the command for
      recording the IDs before a turn.

      A split plan keeps a workload's pilot and gated part on its assigned machine and boot.
      No part, placement or pair is split, and no bounds or spreads are pooled. K can still
      come from an earlier eligible A/A on the same setup, workload and R, as above; the gate
      needs its own two-direction A/A. Run only one part at a time on a host and leave it alone
      while it runs. Before and after each part record that the host was reserved for it, with
      no other job or load on the pinned CPUs. Check the host record, CPU pinning, builds,
      answers and counters as item 2 requires; the kit does not check quiet. Report each part's
      run ID and, where assigned, its host label with its `host.txt` and `host-id.txt` receipts.

      A host assigned to a workload may be replaced only before the plan's first turn, if it
      is lost or fails those checks. Keep the refusal or loss record, qualify the replacement
      and post the amended assignment before any host turns. After the first turn the workload
      assignments are fixed, even for a workload that has not started. Keep a refusal before a
      part's first turn. The part may start in a new work directory on the same machine (and
      boot, if posted) after the refusal is corrected and the host checks pass, but only if the
      record shows that part turned nothing. If a host is lost, reboots or fails its checks and
      cannot continue under these rules, keep what it left: unstarted parts are not read and
      failed or incomplete comparisons have no bound. An unread workload does not pass unless
      the maintainer accepts it as unread. An unresolved A/A does not pass. No part is moved off
      its assigned host under that plan. A later plan may read the workload elsewhere only
      where item 2 already permits a new reading. Where the ineligible-pilot rule above permits
      a new plan, the maintainer must accept the stated cause and how a change of host addresses
      it before a new host is used. Keep the original refusal and follow the assignment rules
      above for the new plan.

      For a catalog count not already taken, name its host before the plan's first turn and
      before taking the count. Post its machine ID fingerprint and boot ID at that time only
      if the count uses a host the placement parts do not use. Run the count and its image A/A
      alone on that host under the catalog rule above. It must use the plan's CPU model and
      pass the applicable host checks, but need not use the host of the probe workload named for
      that target. At the start and end of `count-pairs.mjs` (including the image A/A), capture
      `sh run.sh --host-id` from the placement kit on the count's host and the UTC time
      (`date -u +%FT%TZ`). Keep both records with the count's results. If the two host records
      do not match each other or their IDs do not match the posted IDs when required, the count
      is not read and goes back to the maintainer. A count an earlier plan declared and took is
      not taken again.
      Plans already declared before this rule is on `main` are read as declared. The choice of
      counted or measured, the coverage owed and the trend's standing plan do not change.
   2. Memory (allocation, buffer sizes, copies, data layout): the count and times, because a
      count does not see cache misses or memory stalls, and the same count can take longer.
      For the item page, `render_cost` in `examples/card-market` prints the times of building,
      rendering and serving it, and the bytes:
      `CORTEN_FIXTURE=/abs/path/items.json cargo test --release -p card-market -- --ignored render_cost --nocapture`
      in the Linux container, with the fixture `bench/fullstack/fixtures/fetch.mjs` writes from
      the item API on `:18400`.
   3. Waiting and concurrency (I/O, locks, channels, timers, feeds, streaming, startup): time,
      because a count does not see waiting or how well work overlaps. The standalone latency
      A/B and cold-start tools are retired. Use comparable [group results](bench/results/README.md)
      for load and cold start, and [placement](bench/placement/README.md) for weekly and release
      trends instead of the retired Fullstack trend. Take times on a quiet Linux host: on
      Docker Desktop one image's throughput moved by up to 25% between rounds.
   4. What the client receives: bytes shipped (the document, patches, the minified runtime,
      assets), raw and compressed. `render_cost` gives the page's per encoding, and
      [Fullstack Browser](bench/fullstack-browser/README.md) records encoded and decoded
      resource sizes where available. The standalone asset byte tool is retired.

   Measure release builds and alternate runs of the two. Give the tool, the number of runs and
   their median and range; when one build's runs vary more than the two builds differ, say so
   instead of reporting a difference.
   A number cited in the repository's Markdown names the commit it ran on, in backticks. A commit
   no branch that merges will keep (a prototype's, or one on a branch remade before it merged) is
   pushed to corten-run/corten as an annotated tag `evidence/<name>` (usually the commit's short
   name) saying what it backs, since `npm run check` fails on a cited commit that is not on the
   checkout's history or under an evidence tag. The check runs on the pull request's merge with
   `main`, so a commit of the pull request's own passes there; a pull request that cites one is
   merged with a merge commit, which keeps it on `main`'s history, or pushes an evidence tag for
   it first, since a squash or rebase merge leaves it out.
3. Update the guide in `docs/guide/` that describes the behavior and add a file in
   [`changelog.d/`](changelog.d/) instead of editing `CHANGELOG.md`. Name it
   `pr-<PR-number>-<entry>.md`, using the pull request number, not the issue number, and a
   different positive integer suffix for each entry in the pull request. Before you have a PR
   number, use `branch-<unique-slug>-<entry>.md`. Pick a branch slug unique in this repository
   (lowercase letters, digits and hyphens; add the fork owner or another discriminator if needed).
   Keep that filename when the PR opens. Release preparation collects both forms; no rename
   or second push is needed just to add a PR number.
   Say what changed for an app author in one to three lines and link the issue or pull request.
   A change no app author can see (`bench/`, CI, tests, repository tooling) needs no entry; the
   pull request says so.
   Put measurements, reasoning and edge cases in the guide, pull request description or design
   Choice, not in the entry.
   Each file holds one top-level `- ` bullet: one to four spaces after the hyphen, then a
   paragraph of visible text. Indent continuation lines with spaces to at least the start of the
   first line's text. No blank lines or nested blocks. Start the bullet's text with
   `**Breaking:**` followed by a space for a breaking change.
   Use only single-line `[label](https://host/path)` links with a text label and a bare absolute
   HTTPS destination, without a title. Percent-encode any parentheses in the destination.
   These links work in both the pending file and the released changelog.
   Use emphasis and single-line code spans for prose; put literal brackets, angle brackets,
   backslashes, URLs, and link examples inside code spans. Do not use raw HTML, character
   references, images, or reference links or definitions. `npm run check` validates this format, but
   not that the note links its issue or pull request: release preparation lists the notes that do not.
   It caps entries at 400 visible characters only in `branch-*` files and in numbered fragments
   for pull requests after [#1736 Keep changelog entries short and move released sections to their own files](https://github.com/corten-run/corten/pull/1736).
   Count Unicode code points, including spaces and
   emphasis marks, but not the bullet, Markdown indentation (ASCII spaces and tabs), trailing
   ASCII spaces, code-span delimiters, or link syntax and destinations. Each line wrap counts as
   one space. Count code-span contents after Markdown removes a matching pair of leading and
   trailing ASCII padding spaces from a span that is not all spaces.
4. Commit messages say what changed and why, in plain sentences.
5. The description says what changed and why, with the checks, results and measurements above.
   For a new public API or default, explain [why it belongs](docs/architecture.md#what-belongs-in-the-framework):
   say which standard applies, if any, why existing tools fall short, and what it replaces, if anything.

## Review

Every pull request is reviewed against the [values](README.md#values) before it merges, by
someone who did not write it: another person, or, when an agent wrote the change, a new agent
that starts from the diff and these documents rather than from the author's reasoning. The
reviewer reads the change as an adversary and looks for the way it breaks a value; where values
conflict, the order in the README decides. What to look for:

- Correctness, security, privacy and reliability: an input, failure, cancellation, retry or
   concurrent request it gets wrong; a security boundary or private data it exposes; a behavior
   with no test, or a test that would still pass if the behavior broke.
- Performance at the user's end: a cost added to every request, render or page (instructions,
   allocation, bytes shipped, a round trip) with no before-and-after number, or a number taken
   with a measurement that cannot see the change. When performance is the reason for harder-to-read
   framework code, check what it saves over the clearer version. If the measurements show no
   meaningful difference, ask for the clearer version that preserves the same compile-time
   guarantees and uses the same primitives.
- Compile-time safety and one way to do things: a mistake left to startup or to a request that
   the compiler could catch, a guarantee with no `compile_fail` doctest or `@ts-expect-error`
   line, a string at a seam (a URL, a ref, a class, a message key), or a second way to do
   something that already has one ([design rules](docs/design.md#rules)).
- Standards: a header, wire format or file format of Corten's own where a standard exists,
   with no Choice in `docs/design/` saying why ([design rule 10](docs/design.md#rule-standard-formats)),
   or something the browser or HTTP already provides built again.
- Premises: a change that makes a Choice's "Revisit when" condition true, or takes away a
   premise it stands on, and leaves the Choice as it was; a change that measures or probes a
   Choice's evidence again and leaves its "Last checked" date, or moves the date without doing so;
   a new or rewritten Choice without the three, or with a premise its evidence does not meet
   (measured with no number, or with no word on how often it was taken; an untested assumption
   called reasoned). Appending a run to a Choice instead of replacing the evidence it supersedes
   is also a finding ([design, Choices](docs/design.md#choices)).
- The other values: a dependency or concept a smaller change would avoid, a page that stops
   working without JavaScript, a default that is not production-ready, a guide or changelog
   that no longer matches.
- Maintenance: link to a rule or procedure rather than copy it. Combine duplicate tests or CI
   checks when the same failures are still caught at the same boundaries. For a benchmark, ask
   what decision would lose evidence without it.

Findings come first, the most severe first, each with its file and line and the value it
breaks. The author fixes each one or answers on the pull request why it stands. The pull
request merges when every finding is resolved and the checks pass. A review that finds nothing
says so, and names what it could not check.

## Releasing

Maintainers follow the [release policy and runbook](docs/releasing.md).
