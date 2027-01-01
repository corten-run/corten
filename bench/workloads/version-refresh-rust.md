# Rust benchmark version refresh

Checked 2026-11-13 against crates.io, upstream release/source tags and Docker Hub.
This is a new-round comparison input, not a rewrite or requalification of any
saved round. Keep previous results, image identities and version receipts intact.
No contender/group membership, native wire format, alert store, tracing policy,
validator or production feature gate changes belong to this dependency refresh.

## Rust 1.100.1 patch refresh

| Checked | Before | Selected | Evidence and reason |
| --- | --- | --- | --- |
| 2026-12-07 | `rust:1.100.0-trixie` at `sha256:e19840879045c951c905d0eaa9887f3439c62000e429963371b376bac8d38c31` | `rust:1.100.1-trixie` at `sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2` | [Rust 1.100.1](https://github.com/rust-lang/rust/releases/tag/1.100.1) fixes an Iterator inference regression. The [official image tag](https://hub.docker.com/v2/repositories/library/rust/tags/1.100.1-trixie) was rebuilt after the audit; the selected index is the 2026-12-04 build and its linux/amd64 config records `RUST_VERSION=1.100.1`. |

The first refresh covered ten benchmark build Dockerfiles, the standalone build
and cost tools, and the future Live deployment labels. The placement example
and trend plans use Rust 1.100.1 for both sides of a new comparison.

On 2026-12-13, Fullstack Leptos and Marketplace Corten moved to the same
Rust 1.100.1 index above, completing the twelve recipes. The
[Browser journeys](../fullstack-browser/README.md) now check what users see
and do, not the paths or digests of generated JavaScript and Wasm.

The Debian builder layers changed with the image; the separate final runtime
image pins and package locks did not. Earlier rounds stay on their recorded
source and images. Registry metadata verifies the input, not app builds,
parity, or performance; qualify newly built images through the normal gates.

## Selected inputs

| Input | Before | Selected | Evidence and reason |
|---|---|---|---|
| Topcoat and CLI | 0.11.0 | 0.12.1 | [crate registry](https://crates.io/api/v1/crates/topcoat), [CLI registry](https://crates.io/api/v1/crates/topcoat-cli), [release](https://github.com/tokio-rs/topcoat/releases/tag/v0.12.1): newest non-yanked stable, published November 10; Rust minimum 1.99. Keep native routing, templates, runtime, assets, sessions, SSE and Tower adapter. |
| cargo-leptos | 0.3.11 installer | 0.3.12, locked crates.io install | [registry](https://crates.io/api/v1/crates/cargo-leptos), [source tag](https://github.com/leptos-rs/cargo-leptos/tree/v0.3.12): newest stable, published November 9; Rust minimum 1.82.0. No GitHub release installer was available for this version when checked, so do not manufacture a download URL. |
| reqwest | 0.12.28 in catalog/marketplace Corten, Leptos and Topcoat; 0.13.5 in axum + Maud | =0.13.5 in all five manifests | [registry](https://crates.io/api/v1/crates/reqwest), [release](https://github.com/seanmonstar/reqwest/releases/tag/v0.13.5): current stable major and patch, Rust minimum 1.85.0. Retain `default-features = false`, `json`, and Leptos's server-only optional dependency. Existing upstreams use HTTP, not a newly enabled TLS backend. |
| Rust build image | floating rust:1-bookworm | rust:1.100.0-trixie | [Rust release](https://github.com/rust-lang/rust/releases/tag/1.100.0), [Docker Hub tag](https://hub.docker.com/v2/repositories/library/rust/tags/1.100.0-trixie): current stable compiler, satisfies Topcoat 1.99 minimum; same exact build input for all seven assigned Dockerfiles, including the later live Corten Dockerfile-only extension. |
| Runtime image | debian:bookworm-slim | debian:trixie-20261104-slim | [Docker Hub tag](https://hub.docker.com/v2/repositories/library/debian/tags/trixie-20261104-slim), [Debian support](https://www.debian.org/releases/trixie/): Debian 13 regular security support to August 9, 2028. Build/runtime distributions move together, avoiding a newer-glibc build on an older runtime. |

The pinned multi-platform image digests are:

```text
rust:1.100.0-trixie@sha256:e19840879045c951c905d0eaa9887f3439c62000e429963371b376bac8d38c31
debian:trixie-20261104-slim@sha256:a72b4433de1cf7d6bae0c4cee74d0547f58601a643b3375f070c51600d63b6b2
```

Docker Hub's corresponding linux/amd64 manifest digests are
`sha256:ebc54bef33ec8f9a5cd05799366010f35efbb73b354fb4f2cb086ec6b9460ef5`
and `sha256:7378260c0a098d27ac206225db5e7d92b8c7c84ea7afccc86eeb513756bbd392`.
The round must still record its actual built application images and resolved OS
packages. Debian packages installed by the Corten Dockerfiles are not snapshot
pinned. Compiler, glibc, OS packages, CLI output/runtime assets and reqwest's
dependency graph are changed compatibility inputs; no historical speed delta
is implied. No allocator is added or changed in application source here.
Bookworm's regular Debian security coverage ended July 11, 2026, but its
[LTS window](https://www.debian.org/releases/bookworm/) continues to June 30,
2028. The selection is a coherent move to the current regular-support window,
not a claim that all bookworm security support has ended.
Topcoat 0.12's native link prefetch defaults and destination-script fallback are
also upstream behavior inputs; this migration neither replaces nor disables them.

Already current and retained in the fullstack locks: axum 0.8.9, Maud 0.27.0,
Leptos 0.8.23, leptos_axum 0.8.10, leptos_meta 0.8.7 and leptos_router 0.8.17
(their individual crates.io `max_stable_version` values checked on the same date).
No unrelated lockfile-wide update is intended. reqwest updates are targeted;
Topcoat's companion crates move with its required minor release.
The resolved Topcoat default graph removes its unused mail/lettre branch and
adds asset grammar/macros and metadata crates. No app feature is disabled to
obtain that change; the app retains Topcoat's upstream defaults plus `sse,tower`.

## Integration boundaries

Developed in an unpublished integration worktree; intermediate local commits are
not public evidence citations. The directory object identities below bind the
actual application source used for the recorded image checks.
Upstream rules were also read at `f12d3daa3`; a main-checkout fast-forward was
refused because preexisting local edits would be overwritten, and none were
stashed or reverted. The exact REST issue bodies and all comments were read with
paginated requests for
[#1378 The image corten new writes, every example and the Rust bench apps run on Debian 12, which left Debian's regular security support on 2026-07-11](https://github.com/corten-run/corten/issues/1378)
and
[#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

Scope is manifests, locks and Dockerfiles under the three Rust fullstack apps,
catalog/marketplace Corten and nodelay, plus this note. A later authorized
exception includes only `bench/live/apps/corten/Dockerfile`, using the same two
pinned bases; no live Corten code or other live files are owned here. The authorized extension
also covers the fullstack Topcoat native API migration and its local tests.
Live Topcoat remains separately owned. The shared `bench/fullstack/builds.mjs`
axum + Maud tool-image recipe follows its pinned Dockerfile base. The parent must
reconcile Corten's recipe with the separately owned example Dockerfile (both
still name bookworm at the assigned base), other
Rust images and campaign provenance before a uniform new round. Root framework,
examples, template, CI, shared runners and validators are deliberately unchanged.

The refresh does not qualify only a convenient subset: preserve every selected
competitor and every required group case. A build or unit test is not native
browser/parity qualification, and a prior image's receipt cannot qualify a new
one. Any missing native check or failed gate remains missing or failed.

## Qualification record

Focused baseline and refreshed checks are recorded here as they complete.
The pinned build image was run directly: rustc 1.100.0
`(0ef1bc386 2026-11-09)`, cargo 1.100.0 `(3acc79c0c 2026-11-05)`,
Debian 13.7 trixie, glibc 2.41-12+deb13u4. This verifies the chosen base,
not any application image or its parity.

Baseline: before changing Topcoat's manifest/lock, `cargo test --locked
--manifest-path bench/fullstack/apps/topcoat/Cargo.toml` passed all 10 tests
with Topcoat 0.11.0 and reqwest 0.12.28. These cover native session/cookie
isolation/concurrency/expiry, locale and exact alert amounts, HTTP source
freshness/errors, numeric JSON, escaping and view row limits.

The new Leptos `tools` stage resolved the pinned Rust base, installed its WASM
standard library and downloaded cargo-leptos 0.3.12 using `cargo install
cargo-leptos --version =0.3.12 --locked`. The source install was deliberately
cancelled while still compiling to bound the initial check. That attempt did
not report an installation or application-build success and is not qualification.
The subsequent existing-Dockerfile production build completed installation of
cargo-leptos 0.3.12 (`Finished release ... in 109m 31s`, then `Installed package`).
At the frozen implementation handoff, its optimized WASM compile also completed
(`wasm-release` in 17m 41s); the CLI installed wasm-bindgen 0.2.130 selected from the locked app
and started installing its requested wasm-opt `version_123`. The CLI advertised
newer wasm-opt `version_133`, but no override or opportunistic upgrade was made.
Its existing `metadata.leptos.env` key is reported as ignored; the Dockerfile
still invokes a release build and sets the runtime's production environment.
The production image, SSR release completion, final generated assets and browser
hydration are still unverified at this checkpoint. The 16 passing native SSR
tests and the explicit reqwest SSR tree check above are separate completed gates,
not substitutes for this production-image gate. No official round may proceed
on the strength of this incomplete build.

A temporary functional driver passes against the pre-refresh
`compiled-alerts-leptos` image in defaults and matched profiles: actual JS/WASM/CSS
requests and hydration, native sorting/show-all/server action/related navigation,
JS/no-JS routes, the shared catalog contract and CSS, JSON, 404 and SSE. This is
driver baseline evidence only, not qualification of the new source or assets.
The existing shared `check-alerts.mjs leptos IMAGE PROFILE all` must also run
against the new immutable image in both profiles after it exists.

### Topcoat native migration

Initially, the same native `cargo test --locked --manifest-path
bench/fullstack/apps/topcoat/Cargo.toml` after the manifest update failed with
exit 101, 20 compiler errors and 5 resulting unused-import warnings. That was not
a passing upgrade. This reproduced the source incompatibilities before migration:

- `src/main.rs:34,73`: `RouterBuilderRuntimeExt` and `.runtime()` no longer exist.
- `src/main.rs:119,145,401,406,421,436,470,485` and
  `src/marketplace_view.rs:70,193`: native component/page/procedure/route macros
  require `cx: &Cx` as their first parameter.
- `src/catalog_view.rs:24,66`: `path_param::<Id>(cx)` is no longer a function;
  `src/catalog_view.rs:38,54`: the existing `href!` calls fail expansion.

The subsequently authorized fullstack-only migration follows the upstream
[0.12 upgrade guide](https://github.com/tokio-rs/topcoat/releases/tag/v0.12.0):
explicit `cx: &Cx` parameters, `RuntimeLayer::new()` at the existing runtime layer
position, named `id(cx)`/`locale(cx)` accessors and named `href!` parameters.
No native components, routes, procedure, shards, asset declarations, request
memoization, session storage or native locale formatting are replaced.
The existing view test adds only its required `cx` argument; every assertion is
retained. The same test command now passes all 10 tests with Topcoat 0.12.1 and
reqwest 0.13.5. CLI bundle/image and actual browser checks remain separate gates.
The pinned Topcoat tools stage subsequently completed its locked 0.12.1 CLI
installation, production release and asset bundle. Actual image checks and the
separate matched-profile repair are recorded below.
The separately owned live Topcoat app is not edited or qualified here.

The first reqwest tree loop stopped at Leptos because its dependency is optional
and the default feature set does not enable SSR (`package ID specification
reqwest did not match any packages`, exit 101). The server graph must be checked
with `--features ssr`; a disabled optional dependency is not successful evidence
of the server's client major. That corrected SSR check now passes:
`cargo tree --locked --features ssr --invert reqwest --depth 1` from the Leptos
app lists `reqwest v0.13.5` with `item-page-leptos` as its dependent. The catalog,
marketplace, axum + Maud and Topcoat locked dependency-tree checks likewise
resolve reqwest 0.13.5. No second reqwest major is selected by these app graphs.

Refreshed locked native tests completed so far: catalog Corten 3, marketplace
Corten 9 (including W3C parent validation and whole-read timeout tests), axum +
Maud 8 unit plus 7 HTTP integration tests, and Topcoat 10. Nodelay compiles and
its test harness passes (0 tests). Topcoat `cargo fmt --check` passes.
Leptos SSR passes 10 unit tests, 1 native JSON integration test and 5 native POST/
security integration tests. These initially totaled 53 passing focused native
tests; nodelay has no
test cases. This is not a whole-repository check-suite or grouped-round receipt.
The development context's live Corten port also passed four native parity tests
with its locked manifest. That port's source and lock changes are not included
in this scoped release; those four tests are historical development evidence,
not verification of this release's live Corten app. This release changes only
that app's Dockerfile bases. The focused total for the released applications is
54 after the later Topcoat cache-policy regression, including all original ten
Topcoat tests plus the new test. Topcoat formatting also passes.
Topcoat's local `tests/check-native.mjs` exercises its actual CLI-built assets,
catalog contract, typed links/404s/JSON, native SSE, sorting and offer shards,
procedure confirmation and JS/no-JS fallback. The existing
`../gin/check-alerts.mjs` is the separate fixture/API session/locale browser gate.
The new local driver was also run successfully against the existing
`compiled-alerts-topcoat` image
`sha256:a858ebb9ba9eed29a79efff88802d4dfefeab083b2100cd636b38c9f171fbbf9`
in defaults and matched profiles, including both JS modes. That is driver
baseline evidence only, not qualification or source provenance for this refresh.
That baseline reports one cold home-to-item document load and no further document
loads for sorting, offers, procedure submission or the warmed related-item link.
Topcoat's documented [native link behavior](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/runtime/link.md#navigation-behavior)
permits a normal load when the destination needs scripts not yet loaded. The
driver counts actual document requests, not History API changes; a first attempt
to count `framenavigated` events incorrectly included same-document navigation.

Implementation includes targeted dependency updates, image/CLI pins, the native
Topcoat migration and local driver, strengthened warm-navigation measurement,
live Corten Dockerfile-only bases, and the native readback cache-policy repair
and regression test. Intermediate development history is not required to
reproduce the final application directories below.
The committed app Git-tree identities after the migration are:

| Source directory | Git tree |
|---|---|
| `bench/fullstack/apps/axum-maud` | `git-tree-sha1:fc5d18579258d47952d3f88852603decd5db2bad` |
| `bench/fullstack/apps/leptos` | `git-tree-sha1:e3147b26e9d51e2cceaeb4115c08267ca968af79` |
| `bench/fullstack/apps/topcoat` | `git-tree-sha1:68171323ecca77cb73d46aef2c3b57b46080ee03` |
| `bench/catalog/corten` | `git-tree-sha1:6206a1c50467f09e6a5cb7a700a628a610c6278e` |
| `bench/marketplace/corten` | `git-tree-sha1:d08bdaa998213e9b4ad89ae48a75a8c321c3e22b` |
| `bench/nodelay/app` | `git-tree-sha1:43eb1091b9b500ba77d2aab6c0bc2fdb62e48764` |
| `bench/live/apps/corten` (only Dockerfile changed here) | `git-tree-sha1:da13aa226ca20fc7d56c0edabfa135eeadf1ae21` |

These are Git SHA-1 tree objects, not commits or application image identities.
The earlier live-port development context instead had tree
`git-tree-sha1:28cbd3e34189c5abe2f433d9ffa8a5ee4856dc22`. Its four parity tests
do not qualify the different live Corten source shipped here. No new live Corten
image/browser qualification is claimed by this Dockerfile-only refresh.
The development context's existing marketplace `tests/image-source.mjs` helper
recorded a clean relevant source set (661 files)
and SHA-256 `b1c75c9094be1c41db8cdb99890303dc39f42855fc6f9be14baadff0a0ac44ec`.
That original context's shared `crates` Git tree was
`git-tree-sha1:eee398b148c41c92805dac48cd83b90fa87eba74`; its root Cargo inputs were
unchanged by this refresh. Integration onto newer main changes whole-repository
provenance even when these application directories are identical. A campaign
must bind its own measured commit, source and images, not reuse this context hash.

### Actual Topcoat image checks and matched-profile failure

The first refreshed production image built successfully with the pinned trixie
Dockerfile, installed Topcoat CLI 0.12.1 and completed `topcoat asset bundle
--release`. Its image ID is
`sha256:44685deeea87ebd747bfd337c3504a8c60bc4d4fa2135024ccc7f4b58e352fe3`.
Runtime: Debian 13.7 and glibc 2.41. `/app/server` SHA-256 is
`22b1bd5ab202420af8f92131e45500b4255095989f2c25289af19ac783f8d550`;
the served native runtime asset SHA-256 is
`f8e40bad0d18978eb3f8db9b1747df76eecb9dc9142d9d81eb30a5aff67b73a6`.

The local native driver passes against that immutable image in both defaults
and matched profiles: actual bundle assets and immutable caching, the shared
catalog contract/CSS, typed navigation, JSON/404 routes, SSE, native shards and
procedure, JS/no-JS fallback, and escaping. It measures one cold document load
and no warmed document loads, consistent with the baseline. The existing
`check-alerts.mjs topcoat IMAGE defaults all` also passes its full fixture/API,
JS/no-JS, locale, exact money, session isolation, guards and concurrent-write
checks.

The matched alert driver **failed**, not passed: `/api/alerts` returns
`Cache-Control: private, no-cache, no-store` while the existing unchanged gate
requires exactly `no-store`. The same driver reproduces this exact failure on
the pre-refresh `compiled-alerts-topcoat` image identified above. It is a
preexisting profile/header interaction, not evidence of a new reqwest regression.
The new local regression test
`alerts::tests::readback_no_store_precedes_matched_profile_fallback` reproduces
it with native router/layer handling: exit 101, actual header values
`["private, no-cache", "no-store"]`, expected `["no-store"]`.

The repair keeps Topcoat's native `Json` serializer and
returns its cache policy in the native response-header tuple, so Tower's
if-not-present fallback sees it. It does not bypass the matched security or
timeout layer, alter cookie/session behavior, or change the shared validator.
The pre-repair refreshed image is retained locally as
`refresh-rust-topcoat-pre-no-store-fix` for reproduction, not qualification.

The repaired production image was built from the Topcoat source tree
`git-tree-sha1:68171323ecca77cb73d46aef2c3b57b46080ee03` identified above, using the same
Dockerfile's installed CLI, optimized release build and actual asset bundling.
Its image ID is
`sha256:130b43a28a113b4fc28b3f4a165b253d931b7cefb29948eb6ae09dd2a6971a04`.
Its runtime reports Debian 13.7 and glibc 2.41; server SHA-256 is
`4f76e6ef836575dddfcbd53e821ebbabe1547856d56e2cc3b8b7aac952b1923a`.
The native runtime and other bundled asset hashes are unchanged from the first
refreshed image; no client behavior was rewritten to repair the response header.

Both exact-image commands pass in each of `defaults` and `matched` profiles:

```sh
node bench/fullstack/apps/topcoat/tests/check-native.mjs IMAGE PROFILE
node bench/fullstack/apps/gin/check-alerts.mjs topcoat IMAGE PROFILE all
```

The local driver passes actual assets/immutable caching, catalog contract/CSS,
JSON/404 routes, SSE, native shards/procedure, escaping and JS/no-JS navigation.
The unchanged shared alert driver passes both fixture/API sources and both JS
modes, all three locales, exact money confirmation/readback including values
above 2^53 and i64 bounds, cookie/session isolation, rejected inputs, guards,
source errors and concurrent writes. In particular, its previously failing
matched `Cache-Control: no-store` assertion now passes. The original failure is
not reclassified as a passing run.

### Actual Leptos production image qualification

The existing production build subsequently completed with exit 0, without a
replacement build or changes to the frozen application source. Its optimized
WASM compile reported 17m 41s and the SSR release compile reported 32m 40s. The
CLI completed actual front-end JS/WASM generation with wasm-bindgen 0.2.130 and
its requested wasm-opt `version_123`, then the Dockerfile copied the server and
generated site into the pinned trixie runtime. These are diagnostic build times,
not benchmark throughput measurements. The earlier cancellation and incomplete
checkpoint above remain historical, not retrospectively passing checks.

The built Leptos source tree is
`git-tree-sha1:e3147b26e9d51e2cceaeb4115c08267ca968af79`, unchanged between the
build's initial image-pin revision and the frozen implementation. The immutable
image ID is
`sha256:4ef5422fed98c25751c2fb4b3e5f2ed79350f3ad8f3cf029fcdd9b9c0b25a681`.
Its runtime reports Debian 13.7 and glibc 2.41. SHA-256 identities measured
inside that image are:

| Built file | SHA-256 |
|---|---|
| `/app/server` | `88d15587c80d5cd636bd882ed94e2a1525227c625bd1dda785959a241de5752b` |
| `/app/site/pkg/item_page.wasm` | `574547d5dab4e80b6cce28888c5bfc812c8be860d42703ac98b66ed9d97ebb4b` |
| `/app/site/pkg/item_page.js` | `1bd840656b25e9eb39a9efaafcd168df601611b33a013893ca5aafaa67631600` |
| `/app/site/pkg/item_page.css` | `b8ef1f53bd08c2da9526e39a3656fc01849bd2d85d35f6b88267a0a610f91881` |

The same temporary native driver used for the old-image baseline passes against
this exact new image in both `defaults` and `matched` profiles. It observes actual
nonempty JS/WASM/CSS responses and successful browser hydration, checks native
sorting/show-all, the hydrated server action and related-item navigation without
document reloads, and checks JS/no-JS routes and fallback navigation. The shared
catalog smoke contract passes, including byte-identical catalog CSS, escaping,
prefix filtering, retained form input, empty containers, related links, fixture
JSON and 404s. Item JSON/404 and native SSE publication checks also pass. The
temporary driver's SHA-256 is
`c76722287214ed23cd2184ccd1536a25e5a116f58ca51906d57986234649079e`;
it is removed after verification rather than becoming an additional benchmark
runner or a change to the frozen Leptos source.

The existing unchanged command also exits 0 in each profile:

```sh
node bench/fullstack/apps/gin/check-alerts.mjs leptos IMAGE PROFILE all
```

It passes both fixture/API sources and JS/no-JS modes, all three locales, paired
exact money confirmation/readback including values above 2^53 and i64 bounds,
native forms and server action, session ordering/isolation and cookie attributes,
rejected inputs, origin guards, malformed/source errors and concurrent writes.
This completes the new-image Leptos production/assets checks that were missing
at the frozen handoff; it does not substitute for the parent's integrated review
or qualify any separately owned live Topcoat image.

This note is not an official grouped-run receipt or a performance measurement.
Independent review and the parent's integrated checks remain required before
the official grouped run. Guide/changelog integration outside this scope stays
with the parent.

## Debian 13.8 refresh, 2026-11-26

From main `e8734f929`, the dated Debian runtime and build bases move from `trixie-20261104`
(Debian 13.7) to `trixie-20261123` (Debian 13.8), by digest
([#2093 Benchmarks pin nginx 1.31.9 and Debian trixie-20261104 while nginx 1.31.10 (CVE-2026-132779 fix) and trixie-20261123 (Debian 13.8) are out](https://github.com/corten-run/corten/issues/2093)).
The sections above record the earlier refresh as it was done; their digests and image
checks are not rewritten.

| Exact official image | Verified index digest |
|---|---|
| `debian:trixie-20261123-slim` | `sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0` |
| `debian:trixie-20261123` | `sha256:3cda3ca472ce45507a5109c6a3907093e24d9ae67d55954c9a07a45665dafba2` |

`docker buildx imagetools inspect` and Docker Hub's tag records gave the same index digests on
2026-11-26; Docker Hub lists `trixie-20261123` as the newest dated trixie tag.

What moved: the sixteen `FROM` lines that named `trixie-20261104` (the runtime of catalog and
marketplace Corten, nodelay, live Corten and its parity image, fullstack axum + Maud, fullstack
and live Gin, Leptos and Topcoat, and both stages of fullstack and live Drogon), the
`cold-start.mjs` probe image and the pin `bench/live/runtime-pins.test.mjs` asserts. Fullstack
Drogon's two lines named the date tag without a digest; they take the digest now.
`debian:trixie-slim` pinned by the old digest in the Phoenix Dockerfiles is a different, undated
tag, and is not part of this refresh.

Checked on one Windows workstation with Docker Desktop, linux/amd64 only. The slim image
reports Debian 13.8 and glibc 2.41-12+deb13u5, and has bash's `/dev/tcp` and GNU
`date +%s%N`, which the cold-start probe uses. Drogon's runtime packages install in it
(OpenSSL 3.5.9-1~deb13u1, ICU 76.1-4, JsonCpp 1.9.6-3), and its build stage's packages
resolve in the full image. Fullstack Gin's image builds on the new base and reports 13.8.
No other app image was rebuilt, and no browser or parity check was run on new images.

**Comparison note (2026-11-26).** The base image is a comparison input that changed at this
commit: OS packages move to their Debian 13.8 versions (glibc stays 2.41). Groups measured
from it record the new images; earlier rounds, saved reservations and their job bytes keep
what they recorded, since no cloud job names these images. No speedup or slowdown is measured
or implied.

## Debian security refresh, 2026-12-24

The dated Debian bases move from `trixie-20261123` to `trixie-20261218`, and the Rust builder to
the same tag's rebuild on that base, by digest
([#3664 Every Debian-based benchmark runtime pins trixie-20261123 while trixie-20261218 carries the OpenSSL, glibc, zstd and shadow security updates, and the Python, Ruby, Elixir and Rust pins are builds on the old base](https://github.com/corten-run/corten/issues/3664)).
The sections above keep the digests they recorded.

| Exact official image | Verified index digest | Pushed (UTC) |
|---|---|---|
| `debian:trixie-20261218-slim` | `sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979` | 2026-12-20 20:24 |
| `debian:trixie-20261218` | `sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c` | 2026-12-20 20:24 |
| `rust:1.100.1-trixie` | `sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f` | 2026-12-19 22:44 |

All three had cleared the three-day wait. The base carries these security updates:

| Package | Before | After | Advisory |
|---|---|---|---|
| openssl | 3.5.9-1~deb13u1 | 3.5.10-1~deb13u1 | [DSA-6682-1](https://security-tracker.debian.org/tracker/DSA-6682-1) |
| glibc | 2.41-12+deb13u5 | 2.41-12+deb13u6 | [DSA-6693-1](https://security-tracker.debian.org/tracker/DSA-6693-1) |
| libzstd | 1.5.7+dfsg-1 | 1.5.7+dfsg-1+deb13u1 | [DSA-6657-1](https://security-tracker.debian.org/tracker/DSA-6657-1) |
| shadow | 1:4.17.4-2 | 1:4.17.5-0+deb13u1 | [DSA-6714-1](https://security-tracker.debian.org/tracker/DSA-6714-1) |

What moved: the runtime stage of fifteen Dockerfiles, Drogon's tools stage, eleven Rust build
stages and the pins two tests assert. The Python, Ruby and Elixir images were rebuilt on this
base too, but their rebuilds had not cleared the wait; they move in a later refresh.

**Comparison note (2026-12-24).** The base image is a comparison input that changed at this
commit. Groups measured from it record the new images; earlier rounds keep what they recorded.
No speedup or slowdown is measured or implied.

## cargo-leptos 0.3.14, 2026-12-26

Both Leptos builds move from cargo-leptos 0.3.12 to
[0.3.14](https://github.com/leptos-rs/cargo-leptos/releases/tag/v0.3.14) (2026-12-23T18:03Z), with the
same locked crates.io install. 0.3.13 deprecates `site-pkg-dir` for Leptos 0.9; both apps are on 0.8
and set it to its default, `pkg`. It is a build tool: earlier results keep the one they recorded.

## Cookie 0.18.3

The fullstack Leptos and Topcoat apps and the live Topcoat app now lock `cookie` 0.18.3
instead of 0.18.2 for [RUSTSEC-2026-0594](https://rustsec.org/advisories/RUSTSEC-2026-0594.html).
This changes a dependency input for new builds, not the inputs or results of earlier rounds.
It does not establish that the apps used the affected feature or that their performance changed.

## Rust 1.101.0

Every Rust benchmark image now builds on the official `rust:1.101.0-trixie` in place of
`rust:1.100.1-trixie`
([#3801 Every Rust benchmark image builds on rust:1.100.1 while 1.101.0 has an official trixie image since 2026-12-29](https://github.com/corten-run/corten/issues/3801)):
Corten's three apps, and Axum with Maud, Leptos, ntex, proa and Topcoat, all in one change, so that no
row compares two compilers. The index digest is
`sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be`, pushed 2026-12-29 01:46 (UTC).
The locks and the Debian runtime bases do not move.

The compiler is a comparison input of every Rust row. Rounds measured from this change record the new
images, and earlier rounds keep what they recorded, so a difference across it is not evidence that
Corten or a comparison app became faster or slower.
