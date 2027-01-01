---
name: corten
description: Build or change web apps on the Corten Rust framework (html! views, typed routes and forms, #[component(js)] handlers in a script next to the component, scoped component CSS, <corten-live> and feeds). Use when a project depends on the corten crate (package corten-run, or corten before the rename) or the task mentions Corten.
---

# Corten

Corten is built for speed at the user's end. Rust renders the first page on the server with
`html!`; in the browser, the handler scripts the page names do everything the page can do with
what it already has, with no request. The server answers writes and data the page lacks, and
live data arrives as patches over server-sent events. One request handler answers a full page,
a client navigation, a form patch and a JSON data request.

Use Rust 1.89 or later; the
[MSRV policy](https://github.com/corten-run/corten/blob/main/docs/design/051-msrv.md) records
the floor and the dependency fixes that can move it.

## Rules

These are what the framework is built around. Code that breaks them fights the framework.

1. **No strings at a seam.** URLs are `#[derive(Route)]` types, form field names come from
   `#[derive(Fields)]`, classes are constants from the component's CSS file, refs come from
   `let (a, b) = refs();`, handlers are `on:event={js::name(..)}` calls checked against the
   script's JSDoc, and user-facing text comes from `messages!`. If you are typing a path, field name, class or key as a string, stop and find
   the typed form. The compiler catches a path as text in `req.redirect`, a current-page check,
   a `&dyn Href` prop, the test client and, in `html!`, an element's URL attribute written as text
   or as one string literal in braces (`href="/items"`, `href={"/items"}`, `action="/watch"`,
   `src="/logo.svg"`). It does not see a path built in braces (`href={format!("/items/{id}")}`, a
   tuple of its parts): never write one. A path on this origin the app does not route (another
   service behind the same proxy) is a `corten::Local` (`Local::parse("/oauth2/sign_out")`), an
   explicit opt-out the compiler takes on trust: never use it for a path the app routes.
2. **Markup is Rust.** Every element comes from `html!`. Scripts never build HTML from strings:
   they clone markup the server rendered (`<template ref={rest}>`, a view's `rows(..).push(..)`)
   and move, show, hide or fill what is on the page. `html!` refuses three kinds of markup a browser
   parses differently from how it is written: an element inside a `<textarea>`, `<title>`, `<script>`, `<style>`, `<iframe>`,
   `<xmp>`, `<noembed>` or `<noframes>` (put it beside, or write the text as a string), a
   `<plaintext>` (write `<pre>`), and a `<div>`, `<p>`, `<span>` and the like straight in an
   `<svg>` (wrap them in `<foreignObject>`) or a `<math>` (wrap them in `<mtext>`). HTML a browser
   rearranges inside HTML still compiles (a `<div>` in a `<p>`, an `<a>` in an `<a>`, a `<div>`
   straight in a `<table>`), so keep that nesting valid yourself. See
   [HTML parse refusals](https://github.com/corten-run/corten/blob/main/docs/design/054-html-parse-refusals.md).
3. **A patched fragment is a component** with an `id`, rendered by the page and by the patch, so
   the two cannot drift.
4. **Work goes where it is fastest.** Sorting, filtering, selecting, totals, showing and hiding
   what the page already has are handlers, not round trips. Writes and data the page does not
   have go to the server. Do not default to a server patch for something the browser can do.
5. **Pages and actions work without JavaScript.** Links are links, and forms post and get the
   whole page back. A handler that makes a server action instant keeps the form that does it
   without, its submit button drawn with scripts on too (not hidden under
   `@media (scripting: enabled)`, which stays true when the module fails to load). Direct patches require `Some(action)` from `req.action()`, then
   `action.patch(view)` or `action.patch_with_status(status, view)`; otherwise return a page
   or redirect. Prefer `req.patch_or(view, page)` when no custom branch is needed. Never
   build a slow part before selecting its mode: `patch_or_with` passes `corten::Action` to its part
   closure, `|action| async move { action.patch(view) }`, and runs only the requested side. Never
   unwrap `req.action()` to avoid writing a fallback; a feature only a browser can provide
   (drag and drop, a canvas) needs JavaScript.
6. **Cleanup is `signal`.** A handler that takes `signal` gets an `AbortSignal` that aborts
   when its element leaves the page; pass it to `addEventListener`, `fetch`, `subscribe` and
   `mount`. On the server, spawned work watches `req.signal()`, and a handler that claims
   something it must release (a lease, a lock) puts the claim, the call and the release in
   `signal.finish(|signal| async move { .. })`, which runs to its end even if the handler is dropped.
7. **Text lives in views or the view model**, never in scripts. A value every surface
   shows (a formatted price) is a field the server fills.
8. **Prefer the platform and its standards.** Use `<dialog>`, `popover`, `<details>`, form
   validation attributes and CSS before writing a handler, and a standard format where one
   exists (Problem Details for a JSON failure) before one of the app's own.

## Decision table

| You need | Use | Recipe |
|---|---|---|
| a page or a link to one | a route in the `#[corten::routes]` module, its handler returning `req.page(<Layout ..>)` | [pages-and-routes.md](references/pages-and-routes.md) |
| text in more than one language | `messages!` and `req.t()` | [pages-and-routes.md](references/pages-and-routes.md) |
| to sort, filter, select or total what the page already shows | a handler, with `#[component(view)]` rows when there are many; no request | [scripts.md](references/scripts.md) |
| a form with a file input | `Upload<T>` with a `Files` field (`next_file`, `bytes_up_to` or `chunk`, then `fields`), `upload.limit(..)` for the body; never `Form` or a raw body; served back as `Media` | [forms.md](references/forms.md) |
| a write that updates part of the page | `data-patch` plus `req.patch_or(view, page)`, `req.invalid` for errors | [forms.md](references/forms.md) |
| a date and time or a day the user picks | `when: Entry<LocalDateTime>` plus `zone: FormZone`: drawn in `DrawZone::from(req.zone())` with `zone.field(f.zone)`, `zone.name()`, `zone.local(at)` for the value and `zone.min(at)`/`zone.max(at)` for the bounds, read with `input.when.at(&input.zone)` (`at_keeping(&input.zone, stored)` in an edit form, the value drawn with `floor_minute`), never in `req.zone()`, and drawn again in `DrawZone::from(&input.zone)`; `Entry<Day>` and `day.start(&input.zone)`; never a `String` parsed by hand with `Zone::offset` | [forms.md](references/forms.md) |
| behavior in the browser | `#[component(js)]`, exported functions in a script next to it | [scripts.md](references/scripts.md) |
| a child that reports to its parent | a `Handler` prop, or an `#[event]` | [scripts.md](references/scripts.md) |
| a slow part the page should not wait for | `{ReadAgain::now(route)}` inside the element drawn waiting (its id is the part's), and `req.patch_or_with(part, page)` in the page's own handler | [pages-and-routes.md](references/pages-and-routes.md) |
| a fragment the server keeps current | `<corten-live src={Route}>` plus `corten::live` | [scripts.md](references/scripts.md) |
| live rows a script updates | a `Feed` plus `subscribe` in an `on:connect` handler (feature `feed`) | [scripts.md](references/scripts.md) |
| many rows a script reads or changes (a grid) | `#[component(view)]` rows, `rows(body, Row)` in the handler | [scripts.md](references/scripts.md) |
| a number field, combobox, tabs, menu button, toast, or a choice that switches parts across the page | `corten-ui` first, the platform otherwise | [scripts.md](references/scripts.md) |
| styles for a component | `#[component(css)]`, a CSS file next to it, design tokens | [styles.md](references/styles.md) |
| JSON for a native client or an agent | `req.screen(&data, doc)` | [pages-and-routes.md](references/pages-and-routes.md) |
| a script that needs another screen's data after the page loaded (another set's rows) | the route says `data = T` and its handler returns `HtmlResult<corten::Screen<T>>` from `req.screen`; the script takes `ScreenUrl<T>` and calls `read(url, { signal })` from `corten/read`. Data the page needs when it loads is a handler argument | [scripts.md](references/scripts.md) |
| a route with no screen (webhook, public API, service call) | handlers return `JsonResult<T>` (every failure is JSON), mounted under `App::api` when they share a prefix | [pages-and-routes.md](references/pages-and-routes.md) |
| routes that need sign-in or a permission | the handler takes `Caller<Viewer>` (`Viewer: Identify`), and an area's routes module says `caller = Viewer` so none can forget it; `Option<Caller<Viewer>>` for a page that shows something either way | [pages-and-routes.md](references/pages-and-routes.md) |
| data from another service's JSON | structs of only the fields you read (`#[derive(FromJson)]` alone, read with `corten::json::from_slice`), not `serde_json::Value` | [pages-and-routes.md](references/pages-and-routes.md) |
| a static file (the stylesheet, the favicon, an image) | `req.asset(Static::STYLE_CSS)`, a constant `corten::assets::embed!(pub struct Static = "static")` makes, the app given `.assets(Static)`; a name from data is `req.find_asset(name)` (an `Option`). Never a path string; `/favicon.ico` needs no route (Corten answers it from `static/favicon.ico` or `favicon.svg`) | the app guide, Static files |
| a page or JSON a CDN may share | return `Public<HtmlResult>` (`Public::new(max_age, page)`); its handler cannot take a `Caller` and its page cannot set a cookie | [pages-and-routes.md](references/pages-and-routes.md) |
| a shared file with a header (`X-Robots-Tag`, `Content-Disposition`) | `Public::new(age, text_or_media).header::<XRobotsTag>(value)` (`corten::answer`); not a `Relay`, which is never compressed | the app guide, Caching |
| a test | `app().test().post(&url::Home).mode(Mode::Action).field(..).await`, typed like a view; with a database, `#[sqlx::test]` and code that takes the connection it writes on | [testing.md](references/testing.md) |
| deploying behind a domain | set `HOSTS=shop.example` (any other `Host` but `localhost` and IP addresses gets 421; never `HOSTS=*` to silence it) | the app guide, Host names |
| a line for each request | `App::access_log(true)`, off unless set (also in the app `corten new` writes): `INFO`, target `corten::access`, final status and bytes (or `"stream"`), the route that answered, duration to response readiness and path without its query; a route tool's call writes its own, target `corten::access::tool`; never an app middleware, which misses refusals and later `304`s. Leave it off where the proxy's logs suffice | the app guide, Access logs |
| the visitor's IP address (an API's per-client limit, a rate limit) | the handler takes `ClientIp`; behind a proxy set `PROXIES` to the proxy's addresses (never read `X-Forwarded-For` yourself) | the app guide, The client's address |
| a value of the app's own read from the request (a visitor's cookie), or a step in every request (a request id, a rate limit) | an extractor implements `corten::extract::FromRequestParts` (`FromRef<S>` for a part of the state), never one for who is asking (that is `Caller` and `Identify`); a `Middleware` takes `corten::http::Request` and answers `corten::http::Response`; a handler that takes the whole `Request` and answers a body over its own limit itself reads it with `corten::extract::bytes_up_to(request.into_body(), max)` (`None` when over), and a body too large to hold (a file `PUT`) piece by piece with `corten::extract::pieces_up_to(request.into_body(), max)` and `chunk()` (a `BodyError`: 413 over `max`, 408 stalled, 400 broken), never `into_data_stream()` counted by hand; never depend on axum for these (a test's stand-in for another service, as a dev-dependency, is the one exception) | the requests and forms guide, HTTP types; the app guide, Your own middleware |
| routes slower than pages (a slow upstream, a report, uploads) | `.deadline(Duration)` on their `Area` or `Api` (`None` for none), never raising `App::deadline` for every page | the cancellation guide |
| HTTPS on the app itself | `corten::serve_wrapped(corten::listeners(3000).await?, move \|tcp\| acceptor.accept(tcp), app)` (the TLS library and its config are the app's; ALPN `http/1.1`), never a listener that runs the handshake itself, which is outside `max_connections` and `header_timeout`; facing browsers directly, only for an app without live streams: one with `<corten-live>` or feeds goes behind a proxy or CDN that serves HTTP/2 or HTTP/3 (it may still end TLS with this behind that proxy; the deploy guide) | the app guide, Your own listeners |
| A Unix socket, a socket handed over | `corten::serve_on(listeners, app)` (`listeners(port)` alone for another default port), never `axum::serve`, which loses the shutdown | the app guide, Your own listeners |
| work on a timer or a child process, outside requests | `App::task("name", \|signal\| ..)`: return when `signal.aborted()` resolves (shutdown), within `App::shutdown_grace`; pass the signal to a step that can take longer; test shutdown with `Signal::task()`; one the configuration turns off is not registered (`if on { app.task(..) } else { app }`), never a task that returns at once | the app guide, Tasks |
| a worker for jobs requests queue | the queue (claim, lease, renew) is the app's SQL; the task races the job's work (whole writes only), its renewal and the signal, drops the work, then releases the claim; writes are fenced by the claim; retry delay is the queue's `run_after`; never a framework queue | the app guide, A queue a request fills |
| work on something the app's data already names that must not run twice (postage for an order, a charge for an invoice, a batch over the same rows); a write only the submission identifies (a new order) takes a `SubmitKey` instead | inside `signal.finish(..)` with a time budget, for each item: a lock in the store every instance shares (Postgres: `pg_try_advisory_xact_lock(kind, key)`) keyed by what must not overlap from server-checked data, a check under it of what is done already, the provider call with a key made from what is bought, the record, the commit; a held lock is `Refusal::Conflict`, a provider that fails or times out `Refusal::Upstream`, both with `req.invalid_with` drawing the current state; a spent budget or an aborted signal stops before the next item and redirects back with a notice; `App::shutdown_grace` and the platform's stop timeout set to fit (the guide gives the timeouts); never a `Mutex` or `AtomicBool` in a static, which one process alone sees; work whose `REPEATABLE READ` snapshot must follow the lock takes a session lock (`pg_try_advisory_lock`) before `BEGIN` on a connection given `close_on_drop()` first (with `idle_session_timeout` and `idle_in_transaction_session_timeout` set on it), unlocks after the commit, then closes it, so a dropped handler never returns a connection holding the lock (or any session state) to the pool | the requests and forms guide, Work that must not run twice at once |
| a scheduled job that must not run twice across instances | every interval started on the clock's marks (`interval_at(next_mark(..), period)`), claim each run in the shared store (`INSERT INTO job_runs (job, mark) .. ON CONFLICT DO NOTHING`, run only when the row was added; every instance claims; the mark is `tick()`'s due time on the wall clock, passed in for paused-clock tests, rounded to the nearest mark (`mark_of`); clocks kept in sync, since a clock ahead of the others makes runs come early and changes the gap at a handover), never a lock alone; jobs that must not overlap each other take one shared lock (a leased claim for work of minutes) before claiming | the app guide, On a schedule |

Read only the recipe the task needs. For concepts, read the guides in the Corten repository's
`docs/guide/`; for exact signatures, read the crate's rustdoc.

## Finish

1. List every component with a script or styles once in `App::components` (an unlisted one is an
   error in a debug build: a router test that renders the page, `cargo run`, `corten dev`). A `#[event]` comes with the component script that imports it.
2. An app with a layout sets `App::error_page` so a failure is drawn in it (a debug build warns at
   startup when an app with a stylesheet has none).
3. Run `corten fmt` (`cargo fmt`, then the markup in `html!`), then `corten check`: `corten fmt
   --check` (both), that each component with a stylesheet, script or view is in a list in its
   crate or a member that depends on it (it names any that is not), clippy with warnings denied, a build of every target (`cargo build --all-targets`, which checks a route only `main` mounts), the tests (which rewrite `types/app.d.ts`; a stale
   one fails once, then passes), and `tsc` over the scripts in `src/` and `static/`. The compiler checks each `js::` call against the script's JSDoc; `tsc` checks the
   function bodies (install TypeScript 6.0 or later: an app with scripts fails `corten check` without it;
   `--no-script-types` skips them and says so, for a machine that cannot run `tsc`). At a workspace root it checks each member that depends on `corten`. When the app's
   `Cargo.lock` pins another corten than the command was built from, `dev`, `fmt`, `check` and
   `ui` first print a note with the `cargo install` line for the matching command (and `ui add`
   and `ui init` refuse); run it, then check `corten --version` names the pin.
4. When behavior changed, load the page in a browser both with JavaScript and without it.
