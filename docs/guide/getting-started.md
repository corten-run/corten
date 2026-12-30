# Getting started

[Back to the guides](../../README.md#documentation)

Corten is the web layer of a server-rendered Rust app: pages, forms, plain-JavaScript behavior,
live data, and their production defaults.

See the [framework ownership table](../architecture.md#what-belongs-in-the-framework) before
choosing integrations for identity, persistence or background work.

## Install and create an app

Use Rust 1.89 or later. This is the oldest compiler Corten promises to build on, not a
recommendation to avoid newer stable Rust. The [MSRV policy](../design.md#choice-msrv)
records when that floor moves.

```sh
cargo install corten-cli    # or cargo binstall corten-cli, for the prebuilt binary
npm install --global typescript    # TypeScript 6.0 or later; needs Node.js
corten new my-app
cd my-app
corten dev        # http://localhost:3000, rebuilds on save, open pages reload
```

Apps with scripts need TypeScript 6.0 or later. The install above uses npm's newest stable release.
The minimum is stable 6.0.0: a 6.0.0 prerelease is below it.

`cargo binstall` checks the prebuilt binary's download only by HTTPS; to check it against its
build first, download it as in [Verify a prebuilt binary](#verify-a-prebuilt-binary), using GitHub
artifact attestations and `SHA256SUMS`, not a minisign signature
([Choice 49](../design.md#choice-release-verification)).

`corten new` writes a working app: a page, a form that patches part of the page, a component
with a script, a
test and a Dockerfile.

The starter enables Corten's `compress` feature. A local build normally needs a C compiler for
`zstd-sys`, the starter's only C dependency. To build without one, change `"compress"` to
`"compress-rust"` in the `corten` dependency in `Cargo.toml`: the same compression without zstd,
so a browser that offers zstd gets gzip or Brotli, which sends it more bytes and costs the server
more CPU a page. See [Response compression](deploy.md#response-compression) for the measured costs,
the Docker build and the codecs.

| Command | What it does |
|---|---|
| `corten new <dir>` | Creates an app that depends on the release matching the command's version, as `corten = { package = "corten-run", version = ".." }`: the package is `corten-run` and the library `corten`, so the app's code names it `corten`. `--name` sets the crate name, `--corten-path` uses a local checkout instead (the repository's root or its `crates/corten`; another directory is refused before anything is written). |
| `corten dev` | Builds and runs the app, rebuilds and restarts on every change in the app's directory or a local package its build reads, like a workspace's shared crate (a failed build keeps the last good server running), and reloads open pages. The port is `--port <port>` (or `--port=<port>`), a number from 1 to 65535, else `PORT`, else 3000; any other argument is refused. |
| `corten stub <source.rs> <Component>::<handler> [--write]` | [Preview a JavaScript handler](scripts.md#starting-a-handler) from its markup; `--write` creates or appends it. |
| `corten fmt` | Runs `cargo fmt`, then lays out the markup inside `html!`, which rustfmt leaves alone, so it fixes what `corten check` reports (`--check` only reports; given paths, only their markup). |
| `corten check` | `corten fmt --check` (rustfmt's and the markup's), that every component with a stylesheet, script or view is named in a list in its crate or in a member that depends on it, `cargo clippy -D warnings`, `cargo build --all-targets` (so a route only a binary's `main` mounts is checked as `cargo build` checks it, which clippy and the tests do not), `cargo test`, then `tsc` over the app's scripts, after the tests have written `types/app.d.ts`. An app with scripts needs TypeScript 6.0 or later installed (`npm install --global typescript`, or in its `package.json`): without `tsc` the check fails rather than pass with the scripts unchecked. It uses the app's `node_modules/.bin/tsc`, then the one on the PATH; the `corten: script types:` line shows which compiler was selected. `corten check --no-script-types` skips that step and says so, for a machine that cannot run it; the app's CI should not. At a workspace root, each member that depends on `corten` is checked. |
| `corten build` | Cargo's release build (`cargo build --release`). With `--profile-from <command>`, that build made with a profile of the app at work: an instrumented copy is built under `target/corten-profile` and started on a free port (or the one `--port <port>` names before `--profile-from`, for an app that binds a port of its own), `<command>` sends it requests (the port is in `PORT`), and the release (in `target/release`, Cargo's default) is built with the profile the copy wrote ([Deploying](deploy.md#a-profile-guided-build)). With `--profile-from` it needs the toolchain's `llvm-tools` component and a Unix system. Cargo's `--features` (`-F`), `--all-features`, `--no-default-features`, `--locked`, `--package` (`-p`) and `--bin`, given before `--profile-from` if it is there, reach each build as written; any other argument is refused. |
| `corten ui init`, `corten ui add <name>..`, `corten ui list` | The [UI kit](kit.md): theme tokens, then styled components copied into `src/ui/` as source the app owns. |

Every command accepts `--help` or `-h`, including kit subcommands such as `corten ui add --help`:
it prints that command's usage and exits successfully without inspecting or changing the app.
`corten help <command>` does the same, and refuses a command it does not know. `corten --help`,
or `corten help` alone, prints all commands. A `--help` that is the value of an option that takes one
(`corten new`'s `--name` and `--corten-path`) is that value, not a request for help; `--` does not end a
command's options, so a `--help` after it still asks for help. Help is answered before anything else
is checked; otherwise `--name` or `--corten-path` given twice is refused.

`corten build` and `corten dev` are the exceptions: they read their arguments as they run with them,
and read `--port` the same way. Help counts in place of a value too (`--port --help`, and for
`corten build` a Cargo argument's, as in `--bin --help`); an argument the command refuses (`--`, a
misspelled flag, a value that reads as a flag, a `--port` that is no port number, a second `--port`
with a value)
stops the reading there, and that argument is refused even with a `--help` after it; and for
`corten build`, everything after `--profile-from`, a `-h` included, is the command's.

`corten check` names each step on stderr before running it, then reports its elapsed time and
whether it finished or failed, even when output is redirected. Cargo's own output still goes
through unchanged; the progress messages add nothing to stdout.

The CLI is a convenience over cargo, not a build system: an app is an ordinary crate, and
`cargo run` works too.

`corten check` first reads Cargo metadata with `--locked`, then holds lint, build and tests to
that lock too. A missing or stale `Cargo.lock` fails before formatting or compiling; the check
never repairs it. `corten new` writes the lock with the app (`cargo update --workspace`, run in
the app's directory, so Cargo's configuration there applies, offline included), and `corten ui
add` updates it when it adds `corten-ui` to the manifest, so `corten check` passes straight after
either; when Cargo cannot write it, the command fails and says what to run. After changing
dependencies yourself, run `cargo build` or `corten dev`, then commit `Cargo.lock` alongside the
manifest change. In a workspace, Cargo uses the lock at the workspace root, including when
checking a library member from its own directory; a member needs no lock of its own, and an app
created inside a workspace adds itself to the root lock without moving the versions already in
it. Local `corten dev`, `corten build` and ordinary Cargo builds still create or update the lock,
so editing dependencies needs no extra flag. The image build also uses `--locked`
([Building the image](deploy.md#building-the-image)). This is always checked, not a CI-only
opt-in ([Choice 65](../design.md#choice-locked-check)).

`corten dev`, `fmt` and `check` format and check the way the corten they were built from does, so
they compare it with the one the app's `Cargo.lock` pins (a release, or a git revision): when they
differ, a note before the command's output names both and the `cargo install` line for the
matching command (`--rev` for a pinned revision). `corten ui` prints the note too, since the kit is
the command's own (`ui diff` compares the copies with it), and `corten ui add` and `ui init`
refuse to copy it into such an app: a kit from another corten may not build against the pinned
one, and `--force` would put back components older than the copies it replaces. Install the
matching command, or move the app to the command's corten first. `corten --version` prints the
commit the command was built from; check it after the install, because a target directory that
another revision's install used can hand back that build (with `CARGO_TARGET_DIR` or
`CARGO_BUILD_TARGET_DIR` set, the printed line builds in a directory of its own under it). While
a pin is being bumped (`Cargo.toml` asks for another revision than the lock was written for, until
cargo resolves it), the note compares the command with the revision `Cargo.toml` asks for, and
says nothing for a new tag or branch. A path dependency (a checkout of corten) is not compared.

## Verify a prebuilt binary

The [GitHub releases](https://github.com/corten-run/corten/releases) have `corten-<target>.tgz`
archives (Linux and macOS) and `corten-x86_64-pc-windows-msvc.zip` (Windows). Releases built by
the current workflow include `SHA256SUMS` and GitHub build provenance for every archive; older
releases may have neither. Download your archive and `SHA256SUMS` from the same release into
one directory. Before extracting or running the binary, use the
[GitHub CLI](https://cli.github.com/manual/gh_attestation_verify) (signed in with
`gh auth login`; it reads the attestation through GitHub's API) to verify the archive against
its build, then check its checksum. Substitute your archive's name and the release's tag:

```sh
gh attestation verify corten-x86_64-unknown-linux-musl.tgz -R corten-run/corten \
  --signer-workflow corten-run/corten/.github/workflows/release.yml \
  --source-ref refs/tags/vX.Y.Z
sha256sum -c SHA256SUMS --ignore-missing
```

On macOS, check the checksum with `shasum -a 256 -c --ignore-missing SHA256SUMS`; a `shasum`
too old to know `--ignore-missing` can print the archive's digest with
`shasum -a 256 corten-aarch64-apple-darwin.tgz` to compare with its line in `SHA256SUMS`.

Both checks must succeed. `--ignore-missing` skips the other platforms' archives, not a bad
checksum. The attestation shows that this repository's release workflow built the archive from
that tag. The checksum only shows the archive matches the `SHA256SUMS` downloaded beside it,
which catches a damaged download; it says nothing about who built either file.

In PowerShell, verify provenance the same way and compare the selected archive's checksum:

```powershell
$archive = 'corten-x86_64-pc-windows-msvc.zip'
gh attestation verify $archive -R corten-run/corten `
    --signer-workflow corten-run/corten/.github/workflows/release.yml `
    --source-ref refs/tags/vX.Y.Z
if ($LASTEXITCODE -ne 0) { throw 'Build provenance verification failed' }
$entry = @(Get-Content SHA256SUMS | Where-Object { ($_ -split '  ', 2)[1] -eq $archive })
if ($entry.Count -ne 1) { throw "Expected one checksum for $archive" }
$expected = ($entry[0] -split '  ', 2)[0]
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $expected) {
    throw "Checksum verification failed for $archive"
}
```

`cargo binstall` does not consume `SHA256SUMS` or GitHub attestations, so today it checks the
download only by HTTPS: its
[supported metadata](https://github.com/cargo-bins/cargo-binstall/blob/main/SUPPORT.md) has no
checksum-file setting, and its [signature support](https://github.com/cargo-bins/cargo-binstall/blob/main/SIGNING.md)
uses minisign, not GitHub attestations. Corten deliberately keeps no minisign signing key
([Choice 49](../design.md#choice-release-verification)). To verify
a prebuilt binary before installing it,
download and verify it as above, then extract it and put `corten` (`corten.exe` on Windows) in
a directory on your `PATH`. Alternatively, `cargo install corten-cli` builds from the source
crate whose checksum crates.io stores.

## What `corten new` writes

| Path | What |
|---|---|
| `src/lib.rs` | the app: the routes (`#[corten::routes] mod url`), their handlers, `app()` and the tests. A library, so a test target (`tests/`), an example and `main.rs` all reach it; modules are declared here only |
| `src/main.rs` | `main`, which serves `my_app::app()` (the crate's name); it declares no modules, since one declared in both is a second copy of its components, which fails to build |
| `src/views.rs` | the layout (the whole document), the error page and the pages, in `html!` |
| `src/click_counter.js`, `.css` | the `ClickCounter` component's handlers and stylesheet, next to it |
| `static/` | the app's own CSS (element defaults, the layout), its favicon (`favicon.svg`, Corten's mark until you replace it; also answered at `/favicon.ico`), images; compiled into the program (`embed!`, a constant per file) and served at versioned URLs |
| `AGENTS.md` | the rules for an AI agent working on the app |
| `Dockerfile` | a release build in a slim image that preloads jemalloc, which gives back memory a burst of connections took (remove its three lines to run on glibc's allocator); zstd is linked to the build image's libzstd, so the server needs `libzstd.so.1` where it runs (the slim image has it; for one without it, distroless or scratch, remove the `ZSTD_SYS_USE_PKG_CONFIG` line); the build keeps the app's compiled crates in a cache of its own, named for the app, so other apps on the same Docker host build alongside it ([Building the image](deploy.md#building-the-image)); the server runs as an unprivileged user, `USER 10001:10001` (by number, so a cluster that requires non-root containers starts it; the server writes no file, and an app whose server does gives that user a directory) |

## Laying out an app

The template is the starting point. Keep the app as one library crate and add modules as its
responsibilities grow. This is the recommended layout:

| Path | What goes there |
|---|---|
| `src/lib.rs` | The template's app entry point: `#[corten::routes] mod url`, routes, handlers, `app()` and library tests. Declare modules here. |
| `src/main.rs` | Only `main`, which serves `my_app::app()`. It does not declare a second copy of the app's modules. |
| `src/app.rs` | When the app grows, move routes and handlers here. Keep the `#[corten::routes] mod url` beside the handlers it names. The larger examples use this module. |
| `src/views.rs` | The layout, error page and page-level views in `html!`. |
| `src/views/<component>.rs`, `.css`, `.js` | A component's Rust view, scoped stylesheet and browser behavior. Keep the files beside one another and list components in `App::components` when needed. |
| `src/<data>.rs` | The app's data access and domain data. `auction-room` uses `store.rs` for SQLite sessions, lots and bids, and `room.rs` for in-memory live standings and notices. `card-market` uses `model.rs` for typed item data and `source.rs` for the API, fixture and demo catalog. |
| The caller's module | Put the `Identify` implementation next to the caller type. `auction-room` keeps `Bidder`, `Buyer`, `Auctioneer` and their implementations in `src/app.rs`. |
| `src/text.rs`, `locales/` | Message types and locale catalogs. `auction-room` keeps its `Msg` definition in `text.rs` and English messages in `locales/en.json`. |
| `static/` | App-wide CSS, the favicon and other files embedded and served as assets. Component styles stay beside their components. |
| Library tests and `tests/` | Unit and request tests stay with the library modules or in a library test target. Keep tests close to the route, data or component they exercise. |
| `smoke.mjs` | A browser smoke test when the app has a browser journey. The examples name this file consistently. |

[`auction-room`](../../examples/auction-room) follows this split of modules (`app.rs`, `views.rs`
and `views/`, `store.rs`, `room.rs`, `text.rs`, `locales/`, `smoke.mjs`). It is a single binary, so
it declares its modules in `main.rs`; an app with a test target or an example that uses its code
keeps them in `src/lib.rs`, as the template does. Its README gives the commands that run it,
its Rust tests and its browser smoke ([Test it](../../examples/auction-room/README.md#test-it)).

For a page route, the `GET` handler reads and builds the page data, then renders it. A write goes
in the `POST` handler of that same route when the page owns both operations. Refusals and field
errors use the request mode, so the same form works as a page, patch or JSON answer. See
[Requests and forms](requests-and-forms.md) and the [Persistence row in the framework ownership
table](../architecture.md#what-belongs-in-the-framework) for the boundaries around writes and data.

An app that has routes with no screen can use `App::api` with a
`#[corten::routes(api = ApiRoot)]` module and handlers returning `JsonResult<T>`. Every failure
under that prefix, including an unknown URL, is JSON. See the app guide's
[JSON-only routes](app.md#json-only-routes). It also documents
[`Server::default().serve_on`](app.md#serve-without-an-app), which given a tower service is
transport only and does not provide an `App`'s production defaults, and given an `App` serves
it as `serve` does with a stop of your own. The remaining question of building those defaults from
public primitives is tracked in
[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030).

This layout does not standardize several valid choices. Several crates are left to an app whose
boundaries or release process need them. A service or repository layer is left to an app whose
domain needs that indirection. A database library is left to the app because persistence and its
vendor are app decisions. A folder per feature or per kind is left to the app because either can
be clear at a different size.

Corten remains the web layer. Databases and persistence, queues and background jobs, mailers and
notifications, and domain policy remain app concerns, as the [framework ownership table](../architecture.md#what-belongs-in-the-framework)
and [design Choice 89](../design.md#choice-background-work-app) record.

This layout is revisited when the examples or pilot apps need the same new boundary, or when a
module split repeatedly moves files without clarifying ownership. Its success signal is pilot
apps and examples keeping this layout without adding an app-owned layer, together with a shorter
time from `corten new` to a first deployed production-shaped screen.

`corten new` does not set a dependency publish-age policy. Apps using Cargo 1.100 or later can
set their own [minimum publish age](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age)
in `.cargo/config.toml`; older supported Cargo versions do not enforce it, and Cargo 1.99.1
warns about the setting.

## A whole app in one file

Every route is a struct in the routes module, and its attribute names the handler for each method
(`get = home, post = greet`). Every page is a handler that returns `req.page(document)`, the app's
layout with the page in it. Start with a form that returns a page too: the `GET` shows the
empty form and the `POST` shows the same form with a greeting.
The form posts to its page's own route, so that page is at an address that answers a `GET` and
can be bookmarked and shared; a write with a path of its own redirects once it is done
([the rule](requests-and-forms.md#where-a-form-posts)).

```rust,no_run,edition2024
use corten::prelude::*;

# corten::assets::embed! { pub struct Static = "src/assets/fixture"; }
// The files in `static/`, compiled into the program (`corten new` writes this in `views.rs`):
// corten::assets::embed! { pub struct Static = "static"; }

#[corten::routes]
mod url {
    #[route("/", get = home, post = greet)]
    pub struct Home;
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = App::new(url::router()).assets(Static).error_page(error_page, ());
    corten::serve(app).await
}

async fn home(req: Req) -> HtmlResult {
    req.page(home_page(&req, ""))
}

#[derive(Fields)]
struct GreetForm { name: String }

async fn greet(req: Req, Form(form): Form<GreetForm>) -> HtmlResult {
    req.page(home_page(&req, &form.name))
}

fn home_page(req: &Req, name: &str) -> impl Document {
    let f = GreetForm::FIELDS;
    html! {
        <Layout req={req} title="Home">
            <h1>"Welcome"</h1>
            <form method="post" action={url::Home}>
                <label>"Your name" <input name={f.name} value={name} required></label>
                <button>"Greet me"</button>
            </form>
            if !name.is_empty() {
                <p>"Hello, " {name} "!"</p>
            }
        </Layout>
    }
}

/// The whole document. `<Corten />` is where Corten adds the runtime and the page's scripts and
/// stylesheets; a client navigation gets only the `<title>` and `<main>`'s children.
#[component]
fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}>
                <title>{title}</title>
                <Corten />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

/// The page for a failed request, in the layout: an unknown URL, a handler's error or panic.
/// `corten new` writes one that names every `Failure`. It takes extractors as a handler does
/// (`viewer: Option<Caller<Viewer>>` to draw it for who is asking).
async fn error_page(failure: Failure, req: Req) -> HtmlResult {
    let (title, text) = match failure {
        Failure::NotFound
        | Failure::WrongMethod
        | Failure::UnknownMethod
        | Failure::CrossSite
        | Failure::Refused { .. }
        | Failure::Unidentified { .. }
        | Failure::Rejected { .. }
        | Failure::Failed { .. }
        | Failure::Panicked { .. }
        | Failure::TimedOut
        | Failure::Offline => failure.default_text(),
    };
    req.page(html! { <Layout req={&req} title={title}><h1>{title}</h1><p>{text}</p></Layout> })
}
```

The browser submits this form and loads the returned page, with or without JavaScript.
The input shows the submitted name because the page sets `value={name}`.
Adding `data-patch` lets the runtime submit the form instead. The same `req.page` still sends a
whole page: the runtime replaces the contents of `<main>` and updates the layout around it where
it changed. To leave the form in place and send just the greeting, pair `data-patch` with
[`req.patch_or`, as in the README](../../README.md#example).

This app uses Corten's text for every failure. To customize a case, give it its own arm.
Keep the match exhaustive, without a catch-all, so the compiler points here if Corten adds
a variant ([Error pages](app.md#error-pages)).

Handlers are async functions whose arguments are extractors (Corten's `Req`, `Form`, `Caller`,
`State`, ..., or the app's own, `corten::extract`) and whose return type says what the route
answers: `HtmlResult` for a page, a patch or a redirect, `JsonResult<T>` for JSON. The routes
module checks both when the app compiles, and `App` adds everything a production app needs around them. A route names its
handler from where the module is declared (`home` beside `mod url`), so a `use` that brings a
handler in goes above the module; one inside it is a compile error that says so.

Next: [Start here](../start/README.md) has a short page for each kind of app (a form, a sign-in, an
API, a live page) and says which guide answers what. The guides are for looking things up; you do
not need to read them first.
