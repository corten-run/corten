# Node runtime refresh

## Node 26.15.1 refresh, 2026-12-22

`.node-version` and every Node image in `bench/` and `examples/` move together
from 26.15.0 to [Node 26.15.1](https://github.com/nodejs/node/releases/tag/v26.15.1),
released 2026-12-17. Its notes list no security fix. Docker Hub's three indexes
all cleared the 72-hour wait by 2026-12-22T17:40Z:

| Image | Previous index | New index | Pushed |
|---|---|---|---|
| `trixie-slim` | `sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818` | `sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e` | 2026-12-19T08:41Z |
| `trixie` | `sha256:dbb2466ce9312874d6fb2e7424c0b85a11ba3da17d1c322d0760c78c47d031ff` | `sha256:92161bd46fb90ae229ff170d73c37f231bb152f52d2264b72b8ac5d00c760f21` | 2026-12-19T17:40Z |
| `alpine3.25` | `sha256:86e5f875d14818ce8131f24a3e8936c20694140045b8f03b645e60534852424e` | `sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33` | 2026-12-17T20:40Z |

The [remote launcher](../remote.mjs) reads `.node-version`, so the drivers and the
upstreams move with the apps. A comparison across this boundary names both Node
versions. Earlier results keep the inputs they were measured with, and this makes
no performance claim. The Playwright image is not part of it.

## Bun 1.5.0, 2026-12-22

The Express Bun deployment uses `oven/bun:1.5.0` by its verified Docker Hub
index. Bun 1.5.0 was released at 2026-12-18T22:02:22Z and the image index was
pushed at 2026-12-18T22:09Z. The release notes describe production defaults for
`Bun.serve()` and `bun build`, and an async assertion change in `bun test`.
The Express adapter uses none of those paths, so its ordinary conformance
check is the compatibility gate. Earlier results keep their measured inputs.

## Fullstack Browser, 2026-12-13

Astro, Next.js, Nuxt, React Router, both SvelteKit recipes, TanStack Start,
the standalone Node build tools and Browser's numeric API now use the
Node 26.15.0 trixie-slim index in the 2026-12-11 table below. Laravel's
Livewire asset stage needs Git and keeps the full trixie variant:

| Previous image | New image |
|---|---|
| `node:26.13.1-trixie@sha256:f8e5d4bb28fa55c74f1345166a082a10b7c68f22304350c1ce0d18358ae94996` | `node:26.15.0-trixie@sha256:dbb2466ce9312874d6fb2e7424c0b85a11ba3da17d1c322d0760c78c47d031ff` |

The [Browser journeys](../fullstack-browser/README.md) check the rendered
pages and interactions rather than matching emitted assets by digest.
These are new build and runtime inputs, not a requalification of past rounds.

## Node 26.15.0 refresh, 2026-12-11

This partial refresh for [#2684 Framework CI and every Node benchmark image pin Node 26.13.1 while 26.14.0, the newest LTS release, has had official images since 2026-12-01](https://github.com/corten-run/corten/issues/2684)
moves `.node-version`, the Fullstack and Live Express images, the Live Laravel
asset stage, and non-Browser tools, upstreams, and probes to Node 26.15.0.
It skips the original 26.14.0 target because
[Node 26.15.0 is a security release](https://github.com/nodejs/node/releases/tag/v26.15.0),
also marked `security: true` in the [official release index](https://nodejs.org/dist/index.json).
Playwright is outside this refresh.

| Previous image | Previous index digest | New image | Verified new index digest |
|---|---|---|---|
| `node:26.13.1-trixie-slim` | `sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067` | `node:26.15.0-trixie-slim` | `sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818` |
| `node:26.13.1-alpine` (3.24) | `sha256:6bd9ab43c0ec0190ca7b2d193906cb8b7edf6e7f4afa43ddeccd6452710bffb5` | `node:26.15.0-alpine3.25` | `sha256:86e5f875d14818ce8131f24a3e8936c20694140045b8f03b645e60534852424e` |

Checked the official `library/node` repository via the Docker Hub Registry v2 API.
For each new tag, the SHA-256 of the returned index matched `Docker-Content-Digest`.
The linux/amd64 manifest and config bytes matched their descriptors, and both
configs declared `NODE_VERSION=26.15.0`. Their manifest digests are
`sha256:162e49f454d1aae9f0eaf79a79b81d26bb1adc3f0a8d696c1edeee2247bd5ca3`
(trixie-slim) and
`sha256:1901ffc4729c63a7d7da13cd16ed929906263dae22d7f6dad02bdbb0dd4ecad8`
(alpine3.25). This verifies registry metadata, not a container or app build.

The standalone Fullstack Browser driver also moves from Node 26.13.1 to 26.15.0.
The [remote launcher](../remote.mjs) reads `.node-version` from the selected commit.
Rendering the job without launching selected `node-v26.15.0-linux-x64.tar.xz` (previously
`node-v26.13.1-linux-x64.tar.xz`) for `node bench/fullstack-browser/run.mjs w1 --build`.
Comparisons across this boundary must name the driver version, even when
the app and upstream pins are unchanged.

Fullstack Browser builds Astro, Next.js, Nuxt, React Router, SvelteKit Marketplace,
TanStack Start, and Laravel from their shared Fullstack app recipes. Those Dockerfiles,
the companion SvelteKit Dockerfile, their standalone build toolchains, and Browser's
upstream stayed on 26.13.1 in this first step. The driver update did not change
the app asset inputs. The rendered job at that point pulled
`node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067`
for the upstream.
Check future recipe changes with the [Browser journeys](../fullstack-browser/README.md).

**Comparison note.** New builds and runs using the refreshed inputs have a different
Node runtime and base layers. The Alpine probes also move to Alpine 3.25, changing
their musl and OS package inputs. Verify new app images and run the affected suites'
conformance and correctness checks before new measurements. No performance change
is inferred. Existing evidence stays bound to its measured checkout and image.

## Debian 13 refresh, 2026-11-24

A later refresh, from main `799c6e56d`, moves bench's remaining Debian 12 images to
Debian 13 by digest
([#1704 bench's Node images and the Gin item-page app still run on Debian 12 after the template and examples moved to Debian 13](https://github.com/corten-run/corten/issues/1704)).
The Node version stays 26.13.1. The rest of this note records the earlier Bookworm
refresh as it was done; its Bookworm digest and results are not rewritten.

| Exact official image | Verified index digest |
|---|---|
| `node:26.13.1-trixie-slim` | `sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067` |
| `debian:trixie-20261104-slim` | `sha256:a72b4433de1cf7d6bae0c4cee74d0547f58601a643b3375f070c51600d63b6b2` |

`docker buildx imagetools inspect` on 2026-11-24 listed linux/amd64 and linux/arm64
images in both indexes. The Debian digest is the one the live Gin app and the Rust bench
apps already run on ([version-refresh-rust.md](../workloads/version-refresh-rust.md)).
On 2026-11-26 Gin and the cold-start probe moved on with them to `trixie-20261123-slim`
([Debian 13.8 refresh](../workloads/version-refresh-rust.md#debian-138-refresh-2026-11-26)).

What moved:

1. Every use of `node:26.13.1-bookworm-slim` by digest becomes `node:26.13.1-trixie-slim`
   by digest: the seven fullstack JS apps' Dockerfiles and SvelteKit's
   `Dockerfile.marketplace`, the live Express and Laravel Dockerfiles, the Express/Bun
   deployment pin, both [builds](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/builds.mjs) recipes, and the helper images of catalog, JSON API,
   marketplace, hardening, mixed production, the native browser group, [conform](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/conform.mjs),
   [harden](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/harden.mjs), [run-all](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/run-all.mjs), `bench/live/run.mjs` and the Django qualifier.
2. The script-started `node:24-bookworm-slim` images (the browser suite's item API in
   the former launcher and the listings-feed failover client) and the `node:24-bookworm` default
   of `fixture-publication.test.mjs` take the same slim image. That test's container runs
   only `sh`, `mkdir`, `cp` and `node`, which the slim image has; nothing in it needed
   the full image.
3. The Gin item-page app's runtime and [cold-start](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/cold-start.mjs)'s probe move from unpinned
   `debian:bookworm-slim` to `debian:trixie-20261104-slim` by digest. Gin's binary is
   built with `CGO_ENABLED=0` on Alpine, so it does not depend on the runtime's glibc; the
   probe still has bash's `/dev/tcp` and GNU `date +%s%N`.
4. A new cloud reservation saves `trixieUpstream: true` and its job pulls the Debian 13
   image; a reservation saved before keeps the job bytes it uploaded, which pull the
   Debian 12 one (the former cloud guide).

The two old pins that [Scope and integration](#scope-and-integration) left to other owners
are resolved: the former launcher moves here, and the Django qualifier, which already ran
Node 26.13.1 by digest (that table's `node:24-bookworm-slim` was stale), moves here too.

**Comparison note (2026-11-24).** These base images are comparison inputs that changed at
this commit. Groups measured from it record the Debian 13 images; earlier rounds keep the
images they recorded. Debian 13 brings a different glibc (2.41 against 2.36) and OS
packages. No speedup or slowdown is measured or implied.

Not changed: historical results, [archived Live evidence](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/live/evidence), recorded job
fixtures (`bench/workloads/test-fixtures/`), and the lines in `CHANGELOG.0.2.0.md`,
`docs/design.md`, `docs/guide/deploy.md` and `bench/http2/README.md` that record where an
earlier measurement was taken.

### Debian 13 verification

Run from commit `ecd96fa15` on one Windows workstation with Docker Desktop, linux/amd64
only; no arm64 image was built. These are build and correctness checks, not timing.

1. All eleven changed Dockerfiles built: the seven fullstack JS apps, SvelteKit's
   `Dockerfile.marketplace`, Gin, and the live Express and Laravel apps. The Node images
   and live Express report Debian 13.8 and Node v26.13.1; Gin and the Laravel final
   stage report Debian 13.7. The Express/Bun image built from `pins.json` reports
   Debian 13.8, Node v26.13.1 and Bun 1.4.5.
2. In `node:26.13.1-trixie-slim`, the fast unit files (those that need no running server
   or browser) passed 93 of 93: Astro 13, Next.js 26, Nuxt 13, React Router 14, SvelteKit
   13, TanStack Start 14. Express's marketplace, request-lifetime and traceparent files
   passed 36 of 36 inside its built image; its `htmx.test.mjs` reads the Spring app's
   Dockerfile, which is outside the image, and was not run there. After a build, the
   Astro, Nuxt and SvelteKit `marketplace-http.test.mjs` files passed 3 of 3 each, and
   React Router's `alerts-http.test.mjs` passed 2 of 2 against its built image with the
   fixture source. The other alert, browser and Next.js production suites were not run.
3. The unchanged `bench/marketplace/check.mjs` oracle passed against the rebuilt Express
   image with the fixture source: 500 records, 264 pages, 12 of 12 profiles. No other
   app/source pair was run.
4. The Debian 13 Gin container answered the [cold-start](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/cold-start.mjs) probe's bash `/dev/tcp`
   request with 200, and GNU `date +%s%N` ran in the probe image. `go test ./...` in
   Gin's Alpine build stage, which this refresh does not change, failed
   `TestNativeProductionBoundsAndFollowup` five times of five with a connection reset by
   peer. It runs in the unchanged build stage on unchanged sources, so the runtime image
   is not its cause; it was not diagnosed.
5. In `node:26.13.1-trixie` (Node v26.13.1) without a Docker CLI or systemd, these passed:
   `npm run check` (341 and 35), `check:catalog` (348, 1 skipped), `check:json-api` (92),
   `check:workloads` (1,524, 7 skipped), `check:groups:host` (215, 1 skipped; 8; 18),
   `check:groups:browser` (641, 12 skipped), `check:groups:evidence:core` (837),
   `check:groups:evidence:contracts` (418), `check:groups:evidence:browser` (503,
   1 skipped; 134) and `check:client-heavy` (117). The skips are opt-in Linux or Docker
   tests. The first `evidence:core` run failed 31 tests because a diagnostic report
   file had been left in the checkout; with the checkout clean it passed.
   `check:marketplace` passed 267 and failed 1: its former droplet launcher's systemd unit
   check, which spawns `systemd-analyze`, absent from the container; neither that test
   nor its contract changes here.
6. `native-controls.test.mjs` failed both tests in that container. Its Docker ledger test
   passed 1 of 1 against host Docker with the Debian 13 image. Its Chromium worker test,
   which does not use the image, fails with `native-target-discovery-command-missing` in
   that container and on the workstation, from this commit and from base `799c6e56d`
   alike, so the image change does not cause it.
7. The opt-in Docker test of `fixture-publication.test.mjs` passed 1 of 1 with the
   slim default: Gin's uid 65534 and Rails's uid 1000 read the published fixtures, and
   private evidence stayed unreadable.

## Historical Node 26.13.1 release scope

This focused release starts from fetched main `5696f124e5c2db21dbb7b3b78d9bf7d7ec1fb954`.
It imports only the 22 authorized production pin, test and note paths from the
frozen author lane, plus the two explicitly authorized Node recipe pins in
[builds](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/builds.mjs). The separate parent companion patch is not imported.
It changes benchmark Node runtime inputs, not framework APIs, benchmark workloads,
historical results, htmx, root tooling or CI. Integration and independent review are pending.

## Current official metadata

Checked 2026-11-13, after reading GitHub REST issue metadata and every comment using
paginated REST requests for
[#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)
and
[#1385 bench/browser and client-heavy build Remix 3.0.0, Solid, Svelte and Vue a release behind, with @babel/core 7.28.5 carrying a published advisory](https://github.com/corten-run/corten/issues/1385).
The latter's latest comment explicitly targets Babel 8, not the newest Babel 7 patch.

The [official Node release index](https://nodejs.org/dist/index.json) lists
**26.13.1**, dated 2026-11-10, as the newest non-prerelease. Its newer 27 entries are
alpha releases. Selection is by newest stable version, not by support term.
The version's [official checksums](https://nodejs.org/dist/v26.13.1/SHASUMS256.txt)
were also used to verify the Node executable used for host-side checks.

Docker's official registry returned these multi-platform index digests; both include
Linux amd64 and arm64 images. Application build and production stages use the same
Bookworm reference, preserving their existing distribution. Alpine helpers retain Alpine.

| Exact official image | Verified index digest |
|---|---|
| `node:26.13.1-bookworm-slim` | `sha256:5df79989ed685e09f0a98019db4cebfb22fb9df1a53c0161664a011f7ff6b0f1` |
| `node:26.13.1-alpine` | `sha256:6bd9ab43c0ec0190ca7b2d193906cb8b7edf6e7f4afa43ddeccd6452710bffb5` |

Primary image sources: [Docker Official Node image](https://hub.docker.com/_/node),
[Node Docker definitions](https://github.com/nodejs/docker-node).
The complete `tag@sha256` references are committed, not floating major tags.

## Babel 8 is blocked

Rechecked 2026-12-14 for [Client Heavy](../client-heavy/README.md#browser-inputs).
The historical Solid 1.9.19 build now calls
[`babel-plugin-jsx-dom-expressions` 0.40.14](https://registry.npmjs.org/babel-plugin-jsx-dom-expressions/0.40.14)
directly. It requires `@babel/core ^7.20.12`, so the install keeps 7.29.13
rather than 8.1.7. Revisit when the plugin accepts Babel 8 or the historical
build is retired. The Solid 2 adapter uses its own compiler, not Babel.

### Earlier preset check

Official npm `latest` metadata returned:

| Direct browser input | Current stable |
|---|---|
| `@babel/core` | 8.1.2, Node `^22.18.0 || >=24.11.0` |
| `babel-preset-solid`, `solid-js` | 1.9.19 |
| `remix` | 3.2.0, Node `>=24.3.0` |
| `svelte` | 5.57.3 |
| `vue` | 3.5.45 |
| `react`, `react-dom` | 19.3.1 |
| `esbuild` | 0.28.2 |

Primary metadata: [Babel](https://registry.npmjs.org/@babel%2fcore/latest),
[Solid preset](https://registry.npmjs.org/babel-preset-solid/latest),
[Solid](https://registry.npmjs.org/solid-js/latest), [Remix](https://registry.npmjs.org/remix/latest),
[Svelte](https://registry.npmjs.org/svelte/latest), [Vue](https://registry.npmjs.org/vue/latest),
[React](https://registry.npmjs.org/react/latest), [React DOM](https://registry.npmjs.org/react-dom/latest),
[esbuild](https://registry.npmjs.org/esbuild/latest).

Stable `babel-preset-solid@1.9.19` declares peer `@babel/core: ^7.0.0`.
It depends on `babel-plugin-jsx-dom-expressions: ^0.40.14`. The requested Babel 8
does not satisfy the preset's published contract. With the browser's complete direct
dependency set copied into a scratch package, changing only Babel to 8.1.2,
Node 26.13.1 / npm 11.20.0 returned exit 1 for
`npm install --package-lock-only --ignore-scripts --no-audit --no-fund`:

```text
npm error code ERESOLVE
npm error ERESOLVE unable to resolve dependency tree
npm error Found: @babel/core@8.1.2
npm error Could not resolve dependency:
npm error peer @babel/core@"^7.0.0" from babel-preset-solid@1.9.19
```

The browser manifest and lock therefore remain unchanged, including Babel 7.29.13
and the previously refreshed stable renderers. This is an unresolved Babel 8 upgrade,
not a claim that Babel 7 meets the latest-stable target. No force, legacy-peer-deps,
peer override, vendored patch, replacement renderer, compiler filtering or weakened
gate was used. Revisit when stable Solid publishes a Babel 8-compatible preset.
Client-heavy compiler/proof changes belong to the independent compiler owner.

## Scope and integration

Owned image changes cover Astro, Express, Next.js, Nuxt, React Router, SvelteKit
(both Dockerfiles) and TanStack Start. Framework dependencies, APIs, templates and
lockfiles stay as already merged. Express's htmx ADD input is unchanged.
For the htmx owner's combined retake, the fullstack Express runtime proof is bound
to the Express directory content identity below: Node 26.13.1 with the Bookworm digest above, native Express sources
unchanged, and the existing htmx 2.0.11 ADD/checksum. It does not certify the parent's
newer htmx 4 input. The owners must combine those inputs and retake native proof
without changing CSP, boost controls or the existing gates.
Eligible helper pins were updated in catalog, JSON API, marketplace raw contracts,
live, nodelay and fullstack diagnostics. A focused test checks exact digest references
in every owned application stage and eligible helper.

Other owners were to reconcile these discovered old pins; they were not edited here.
Both are resolved by the Debian 13 refresh above:

| File | Existing input | Owner boundary | Resolution |
|---|---|---|---|
| `the former Fullstack cloud launcher` | `node:24-bookworm-slim` for the browser item API | Cloud owner | `node:26.13.1-trixie-slim` by digest, 2026-11-24 |
| `bench/fullstack/apps/django/qualify-production.mjs` | `node:24-bookworm-slim` for upstream (already `node:26.13.1-bookworm-slim` by digest; this entry was stale) | Server owner | `node:26.13.1-trixie-slim` by digest, 2026-11-24 |

The search also covered the removed cloud controller, the former launcher and
the former isolated controller tree; no additional literal Node image pins were found there at the base.
Those paths and all other server/.NET/Rust application subtrees remain untouched.
Historical result files are not refresh targets. The descriptive Node 24 references
in the fullstack and JSON API READMEs remain an integration documentation follow-up.

The two shared [builds](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/builds.mjs) recipe pins now use the same exact Bookworm reference.
Only those two string values change in that file. No Rust recipe, dependency/build
command, htmx input, registry, root package or CI configuration changes here.

### Deferred parent integration

The separate twelve-path companion patch remains in the original author worktree
for parent integration. It covers the parent's newer native live Express port,
Express/Bun deployment pin and newer helper runners/tests, which are absent from
this main-line base. Neither that patch nor any parent ancestry is included here.
Its native live smoke and deployment identity checks remain separate author-lane
evidence, not qualification of this release or of the complete live/deployment
scenario matrices. Combined htmx 4 and client-heavy compiler proof remain separately owned.

## Verification

The following native production/build/browser results are retained author-run
evidence, not new runs on the release commit. Their source content is mapped below;
release preparation separately reruns root, recipe and native unit checks. No Node 24
application build or old-image qualification was repeated. The host-side checks and
actual application containers report Node 26.13.1. No load or performance ranking is
claimed, and no historical evidence is rewritten.

### Source identity mapping

`git-tree:` identifies a directory's Git content object, not a private commit or
an image. Each application directory, including its manifest, lock, Dockerfile,
native source and local tests, was compared byte-for-byte with the frozen author
inputs before release preparation. All seven matched. These identities will be
reachable as source directories in the release, without importing author history.
The image identities bind the earlier actual production runs, not rebuilt images.

| Application directory under `bench/fullstack/apps/` | Source identity | Earlier production image identity |
|---|---|---|
| `express` | `git-tree:91f4af663a99cb746f3e5248aca100be101c330f` | `sha256:277a8f2998611010bf2712660aaabb76dd8135a9d7a7a3a6916c63c6ee2726ea` |
| `astro` | `git-tree:e79152f96f1b0d5382935e313255f3823130ec34` | `sha256:08d2c2fa66dddb1aa97a11903d5c17b7d8d5c8fb4c89312f48ee79da00c0caa5` |
| `nextjs` | `git-tree:2ed621c6c21a44f6895ec436ddbb10e482998250` | `sha256:36c5ca88b994e6b4685b638235b546d028fdaa0ee71652a25aaa662114b2d37e` |
| `nuxt` | `git-tree:533d2f5faa585a068ee26833575d91ac686d9b1f` | `sha256:f5fdbc9d3ac72edb1f02ab22458ec5e2b9beea1611cc21d0d1fbfeaeabfd461d` |
| `react-router` | `git-tree:70c5bb54f6933b4d7af388060b775c2eca39e07e` | `sha256:409b2d14147e4cdd2ff5870f12a93cc4082edd48226adbe9bb2e21f8cf75f0d4` |
| `sveltekit` | `git-tree:518a1fa6998cf540c2bc9c39e5ce9e4deabd79bd` | `sha256:4f86fa6501ac2151b2a4a69b35826a0afdeb116bd61d3408ac474bc25e05527a` (marketplace Dockerfile) |
| `tanstack-start` | `git-tree:4f6a669c7a6cb75f29f6e1b07675e305a4d7f413` | `sha256:fb839cb6ade76f47bbec9646bb9b63d19ffc14bec74c9fbf0621c0eeba8c66e3` |

The complete unchanged browser directory is
`git-tree:e8e1ffff5e3612e1df5f0f25bfdabb32eff666aa`. The native oracle and both
source implementations were also checked identical:

| Path | Content identity |
|---|---|
| `bench/marketplace/check.mjs` | `git-blob:6ea95a606b513723cc20d67a151c90734d52fe9c` |
| `bench/marketplace/fixtures.mjs` | `git-blob:7e103569d08693c630281996d0961f89dcebcbc7` |
| `bench/marketplace/upstream.mjs` | `git-blob:06be5d7dee25de0889651ee63ea6152e87bd44a3` |

Original local build logs, original failure logs, complete retake receipts and
browser outputs are preserved in the author worktree. They have not been moved,
rewritten or relabeled. Equality of these inputs is not a full rebuilt-release
qualification, performance comparison, independent review or proof of the deferred
parent patch. The existing SvelteKit legacy Dockerfile built separately; only its
marketplace image was used by the retained marketplace browser proof.

### Native checks

All eight production Dockerfiles built successfully on the exact new Bookworm image:
Express, Astro, React Router, both SvelteKit Dockerfiles, Nuxt, TanStack Start and
Next.js. Builds used their existing native production commands, without template,
compiler or dependency changes. This is build evidence, not a whole-group qualification.

All seven application unit suites passed on Node 26: 100 tests, no skips. This includes
39 Astro/Nuxt/SvelteKit tests, 54 React Router/TanStack/Next tests and seven Express
tests in its real production image. Native source reads, locale formatting, alert
stores, exact cents, invalid writes, redirects and deadlines retain their existing
assertions. No framework API migration was needed by these checks.

The independent, unchanged `bench/marketplace/check.mjs` oracle was run against
each actual production image with both deterministic fixtures and a real independent
HTTP source. Each complete app/source case checks 500 canonical numeric JSON records,
264 pages and 12 locale/device/JS profiles, including valid and invalid alert forms.
The six component-framework apps additionally run their unchanged
`alerts-http.test.mjs` and `alerts-browser.test.mjs` against each source, including
independent cookie-jar readback and JavaScript-on/off forms. SvelteKit parity uses its
existing separate marketplace Dockerfile/origin, not a changed legacy origin.

Three first attempts failed and remain failure evidence, not silently converted passes:

1. Astro/fixture returned `TypeError: fetch failed` before browser parity. Its server
   log showed normal startup. A fresh complete case, on the same image and with the
   unchanged oracle/alert suites, passed all 500 records, 264 pages, 12 profiles and
   nine native alert tests. The original transport failure was not diagnosed further.
2. React Router/API failed the browser oracle at the French invalid-price POST with
   JavaScript disabled. The captured response was 200 and the visible message was
   `Saisissez un prix cible supérieur à zéro.`, but the POST/navigation observation
   still failed. A fresh complete case on the same image passed all 500 records,
   264 pages, 12 profiles, upstream freshness/failure probes and nine native alert
   tests. The first wrapper did not retain the underlying error cause; no root cause
   or flakiness fix is claimed. No timeouts, assertions or gates were weakened.
3. Next.js/API failed at the German JavaScript-disabled invalid-price POST. The
   response was 200 and contained `Geben Sie einen Zielpreis über null ein.`, but
   the POST/navigation observation failed. The original wrapper did not retain
   the underlying error cause. A fresh complete case on the same image passed all
   500 records, 264 pages, 12 profiles, upstream freshness/failure probes and nine
   native alert tests, without changing assertions or timeouts. No root cause or
   flakiness fix is claimed.

The original 14-case matrix finished with eleven passes and three failures. All
three separate full-case retakes passed. A separate result audit checked each
retake's image ID against its failed original and required all 14 distinct
app/source pairs to report Node 26.13.1, 500 records, 264 pages and 12 passing profiles.
These completed cases total 7,000 canonical JSON comparisons, 3,696 pages and 168
profiles. This is not a clean first-pass matrix or a diagnosed flakiness fix.

| Application | Fixture case | Independent HTTP source | Native alert tests across both sources |
|---|---|---|---|
| Express | Pass | Pass | Covered by the oracle and seven separate unit tests |
| Astro | Pass on complete retake | Pass | 18 passed |
| React Router | Pass | Pass on complete retake | 18 passed |
| SvelteKit marketplace | Pass | Pass | 18 passed |
| Nuxt | Pass | Pass | 18 passed |
| TanStack Start | Pass | Pass | 30 passed |
| Next.js | Pass | Pass on complete retake | 18 passed |

The unchanged component-framework alert suites therefore passed 120 tests, with no
skips. TanStack has 15 tests per source, including its existing HEAD/method guards;
the other five have nine per source. This count was checked from the native suite
outputs, not assumed uniform. Original failure JSON, server logs, retake results,
build logs and the separately checked result audit remain local verification receipts.

### Browser compiler checks

The unchanged, installable browser lock passed `npm ci`, and its full build passed
under Node 26.13.1, including real Rust generation and all Solid/Remix/React/Svelte/Vue
client, server-rendered and dashboard variants. This validates the retained Babel 7
configuration only, not the blocked Babel 8 target. No compiler adapter or client-heavy
producer/verifier was edited.

1. `list-check.mjs`: 3,000 random edits, zero failures.
2. `view-check.mjs`: 3,000 random edits, zero failures.
3. `state-check.mjs`: all checks passed.
4. `run.mjs --iterations 1 --rounds 1`: all nine default candidates, all 12 operations
   each, zero page/console errors and all existing DOM assertions passed. Existing
   per-operation iteration overrides and warmup were retained.
5. `ssr.mjs --loads 1`: all eight candidates, 1,000 rows at ready, zero rows added or
   removed, zero errors; existing interaction assertions passed.
6. `dashboard.mjs --iterations 1`: all eight candidates, zero errors and existing
   dashboard assertions passed.
7. Browser `npm audit`: zero findings.

Saved JSON outputs were parsed separately to assert candidate counts, operation
counts, zero errors and SSR row conservation. These are shared-host correctness
diagnostics, not performance measurements or client-heavy qualification.

### Retained helper checks

1. Focused exact image-pin tests: two passed, no skips.
2. Catalog/JSON API/shared-build regression run: 133 tests, 129 passed, two failed,
   two skipped. Both failures were the author lane's then-parent-owned Node 24
   recipe mismatch, now corrected by this release's two authorized pin edits.
   The skipped checks are the opt-in Linux owned-container cleanup and native
   systemd syntax validation, not silently counted as passes.
3. Marketplace regression run with the new pin tests: 186 tests, 183 passed,
   zero failed, three skipped. Skips are remote-shell/systemd native syntax, the
   opt-in real k6 mock producer, and Windows SIGHUP. Unit mocks are not native image
   qualification or fabricated workload evidence.
4. The exact pinned Alpine helper image was pulled and actually reported
   `v26.13.1`; production app containers use the verified Bookworm image.
5. Author-lane documentation/link and design-reference checks passed after its evidence update:
   80 Markdown files, 1,710 table rows and 607 relative links; 192 design citations
   of 82 items and 365 citations of 186 commits.

### Focused release checks

The two shared Node recipe pins are reconciled with all eight production Dockerfiles.
Fresh checks against this focused release's exact inputs used Node 26.13.1:

1. Root `npm run check`: 211 tests, 210 passed, zero failed, one skipped. The skipped
   hardening observer requires `/proc/net/tcp`; it is not counted as a pass.
   TypeScript, minified runtime freshness, wire/event/OpenAPI/formatter checks,
   documentation/Choices/design citations and every subsequent root test stage passed.
2. Focused recipe/pin tests: 21 passed, zero failures or skips. The two previous
   shared-recipe failures are resolved without changing assertions or other recipes.
3. Current native unit checks: 128 passed, zero failures or skips. These comprise
   39 Astro/Nuxt/SvelteKit tests, 54 React Router/TanStack/Next tests and 35 Express
   tests. Express includes its native socket parser timeout/disconnect checks in
   both production profiles and its trace-context checks, not only its seven
   marketplace tests. Expected native timeout diagnostics were emitted by those
   lifetime tests; the complete suites exited successfully.
4. Scope/content audit: exactly 23 changed paths, the 22 authorized imports plus
   [builds](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/builds.mjs); that file differs only by two exact Node image strings. All seven
   application trees, the browser directory and the three oracle/source blobs
   match the retained author inputs. The source/image identity table was checked
   against the original results, not inferred from matching version labels.

The retained native matrix above is not relabeled as a fresh run. No production
image was rebuilt during release preparation, no old-runtime matrix was repeated,
and no new browser or full-group qualification is claimed for this release.

The first root check passed TypeScript but stopped at runtime-build dependency
resolution because the shared dependency directory lacked `terser`.
The unchanged root lock was then installed into this
release worktree for a fresh complete check; no root dependency version was edited.

The complete CONTRIBUTING framework/example battery, before/after performance work,
companion-patch runner qualification, independent review and release integration
are not completed by this bounded lane. No cloud,
push, pull request, merge, root/CI edit or other owner's application edit was made.
