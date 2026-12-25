# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.7.0 (2026-12-23)

0.7.0 lets a route be an agent tool: name the tool on the route, and a call runs the route itself,
through its middleware and its own caller, so an action is written once. A tool can also have a
view for hosts that show MCP Apps, written with `html!`. Back and forward return to where each page
was left, as full page loads do. A `Public` answer the app keeps can be given past its lifetime
while its handler makes it again, or in place of a failure. A read that offers compression, as a
browser's does, takes fewer instructions in most cases, signed in or not, and so does such a JSON
write to an `Api` route; a page route's failure takes a few hundred more, for a `Vary` it did not
send before. 0.7.0 includes the security fix in
[0.6.1](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.6.1.md), for
[GHSA-h2xw-h585-w2gh An error page could let a shared cache keep one visitor's failure](https://github.com/corten-run/corten/security/advisories/GHSA-h2xw-h585-w2gh). The one breaking
note comes first under All changes.

### Upgrading from 0.6

Set `version = "0.7"` for `corten-run` and every other Corten crate in `Cargo.toml`, and run
`cargo update -p corten-run`, naming the others in the same command (`-p corten-ui`). Install the
matching command with `cargo install corten-cli --version 0.7.0 --locked`, also where a Dockerfile
or CI job pins it, then run `corten check`.

Nothing in the public API of `corten-run` is gone, and every signature still accepts what it
accepted (the generated references of 0.6.1 and 0.7.0, with all features, compared). So the compiler
does not point at the changes to what an existing app does:

- **Older answers.** The app itself now follows `.stale_while_revalidate(..)` for the `Public` answers
  it keeps: with a lifetime of 60 seconds and 600 more, one can be 11 minutes old. Shorten the
  directive where that is too old.
- **Hidden failures.** Within `.stale_while_revalidate(..)` or `.stale_if_error(..)`, the kept answer
  goes out where the handler's `500`, `502`, `503` or `504`, panic or passed deadline did. Watch the
  log for these failures, not only the status.
- **Background runs.** The run that makes a kept answer again does not pass your middleware. Leave
  `.stale_while_revalidate(..)` out where the handler reads a task-local set there.
- **Turning this off.** `Public` has no setting that keeps the app's answer fresh while a CDN may serve
  it stale, and with `.shared(..)` the app gives it as fresh for all of `s-maxage`. Leave the directives
  out, or set `App::kept_answers(0)`, which keeps nothing in the whole app
  ([Past its lifetime](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#past-its-lifetime)).
- **Clients that ask for JSON.** A `GET` or `HEAD` whose `Accept` starts with `application/json` and
  admits no HTML (`application/json, */*` admits it) no longer gets a page without data: it gets a
  `406`, or Problem Details at the page's own `4xx` or `5xx`. Corten's default log leaves the `406`
  out, and `App::access_log(true)` shows it. Have such clients accept `text/html`, or answer with
  `req.screen`.
- **`Vary`.** More failures outside an `Api`, and the redirect to sign in, now name `corten, accept`.
  Update tests that compare the whole header.
- **Scrolling.** A page opened from a link starts at its top in Chromium before 149 too, and Back and
  forward return to the place left in more cases. `navigatesuccess` now follows that scroll; in
  Chromium 148, the one browser measured, it came before. Remove code of yours that made up for these.
- **MCP hosts.** `agent::Authorization::new` and `::server` now panic at startup for a host that ends in
  a number and is no IPv4 address (`https://cards.123`), and both write `https://10.1` as
  `https://10.0.0.1`, in `resource()` and in the issuers the metadata names. Check that your tokens'
  audience and issuer match.
- **MCP output.** A release build now refuses a tool's output whose flattened, hand-written
  `ToJsonMembers` writes broken JSON, as a debug build did. Call such tools in a test.

### All changes

- **Breaking:** A `GET` or `HEAD` that asks for `application/json` from a page without data now gets
  `406 Not Acceptable` as Problem Details instead of the HTML document, unless its `Accept` admits
  `text/html` too; use `req.screen` to give such clients data.
  [#3525 A data client on a route without data gets its success as HTML and every failure as JSON, so asking for JSON does not get JSON](https://github.com/corten-run/corten/issues/3525)

- A route can be an MCP tool: name it on the route (`tool = "name"`) and add it with `Tools::from_route`; a call is a request to the route, with the headers the client sent, through every middleware and its own `Identify`, marked `agent::ToolCall`. [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)

- A form's handler can answer a route tool's call with data: `Req::patch_or_with_data` writes its patch, page and data sides into `Mixed<T>`, which `tool_output` names, and `req.invalid` refuses into `Mixed<T>` through the `RefusingKind` bound. [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)

- A route tool can say what it does with `tool_description = ".."` where the route's doc comment describes its page, and the write of a route that also has a `get` leaves the page's optional query parameters out of its input. [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)

- With `App::access_log` on, a route an agent calls through a route tool writes an event of its own, target `corten::access::tool`: the tool, and the method, path, route and status it reached. [#3560 A route an agent calls through a route tool writes no access line, so its write is logged only as POST /mcp](https://github.com/corten-run/corten/issues/3560)

- A tool's output that flattens a type whose `ToJsonMembers` an app wrote by hand is now parsed before
  it is sent in a release build too, so members written wrong are the tool's error, not a broken answer.
  [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)

- Give an agent tool a view with `Tools::ui(Ui::new(..).shows(tool))`: the MCP endpoint serves it
  as an MCP Apps `ui://` resource and names it in the tool's `_meta.ui`, and hosts that do not
  render views still get the tool's result.
  [#3518 The MCP endpoint serves no ui:// resources and writes no _meta.ui on tools, so an MCP Apps host cannot find a tool's view](https://github.com/corten-run/corten/issues/3518)

- `agent::Ui::view` writes a tool's MCP Apps view from an `html!` document: one file with its
  styles, scripts and policy that loads nothing. Its scripts reach the host with `corten/host`, typed
  by the `Tools` interface `corten::types` writes. A `#fragment` link scrolls the view, and any other link
  opens through the host. The app does not start with a view whose origin is wrong or whose own policy would block what it loads.
  [App](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes),
  [#3519 Render an html! view as a self-contained MCP App document that works under the host's sandbox and declared CSP](https://github.com/corten-run/corten/issues/3519),
  [#3520 A view in an MCP Apps host has no typed bridge to its tool's input, result and other tools](https://github.com/corten-run/corten/issues/3520),
  [#3538 Ui::view checks the app's origin with its own parser, so a plain-HTTP public origin or a port past 65535 starts, and the view's links then open over HTTP or throw](https://github.com/corten-run/corten/issues/3538)

- `Authorization::new` and `::server` refuse a host ending in a number that is no IPv4 address (`https://cards.123`), and write IPv4 as browsers do: `https://10.1` becomes `https://10.0.0.1` in `resource()`.
  [#3538 Ui::view checks the app's origin with its own parser, so a plain-HTTP public origin or a port past 65535 starts, and the view's links then open over HTTP or throw](https://github.com/corten-run/corten/issues/3538)

- Back and forward return to where each page was left when the page between was shorter (Firefox) or had been scrolled (Chromium), as full page loads do. [#3577 Back in Firefox returns to the wrong place after a link to a shorter page](https://github.com/corten-run/corten/issues/3577)

- A page opened from a link starts at its top in Chromium before 149 too, where it stayed scrolled as far down as the page left, and Back could then miss that page's place. [#3572 A page opened from a link stays scrolled down in Chromium 148 and older, and Back can then miss its place](https://github.com/corten-run/corten/issues/3572)

- Back and forward to a page the runtime draws now end only once its current nav links are in view, its scroll is restored and focus is back, so `navigation.transition.finished` and `navigatesuccess` see the page as it stays, with no timer or frame loop; a hidden tab does not wait for a frame. [#3503 Expose a post-traversal stabilization signal for public page restoration](https://github.com/corten-run/corten/issues/3503)

- A `Public` answer the app keeps is now given past its lifetime: at once within
  `stale_while_revalidate`, while its handler makes it again, and in place of a failure within
  `stale_if_error`. Answers with `shared` are never given stale
  ([#1796 `stale-while-revalidate` and `stale-if-error` are not served from the kept page](https://github.com/corten-run/corten/issues/1796)).

- A page route's failure, and one at an address no route has outside an `Api`, names `corten, accept` in `Vary` wherever they chose it: a data client's Problem Details (a `406` included) and what others get in their place (an error page's redirect included), on a route `without(error_pages)` too; a relayed or as-is failure names neither. [#3532 A data client's Problem Details from a page route does not name Accept in Vary, while the browser's error page does](https://github.com/corten-run/corten/issues/3532)

- An answer to a request that accepts compression, as nearly every browser's does, now takes its fixed security and `Cache-Control` lines as one block made at startup. So does one read from who asks: by `Caller`, `ClientIp`, `ConnectionInfo`, the visitor's zone, `req.provided()`, `req.notice()` or a layout read. What is sent is the same; `Policy::without_default_cache_control` apps are unchanged. [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path)

- A page that sets a cookie now takes its security lines from the block made at startup, as other pages do, so a signed-in page that renews its session costs the server less. What is sent is the same, and such a page is still `private`. [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path)

- Without the `compress` feature, an API read that offers a coding, as every browser's `fetch` does, takes the same short path as in a build with it: about 42% fewer instructions for a small JSON read. [#3569 Two planned-read tests fail in builds with JSON but no compression, and CI never runs them there](https://github.com/corten-run/corten/issues/3569)

- A write to an `Api` route that offers a compression coding, as every browser's `fetch` does, now takes the planned path a write without an offer takes, with the same answer. [#3571 A browser's JSON write takes every stage because it offers a coding: 24,700 instructions and 15 allocations, against 12,600 and 6 without the offer](https://github.com/corten-run/corten/issues/3571)

- On Corten's own connection, a page's text, JSON or other buffered answer that sets no header but its
  type now has its security lines and default `Cache-Control` written with the head, from lines made
  at startup, and an API's has its `Cache-Control` written so too. So is `Vary: accept-encoding` for a
  request that accepts no coding. The bytes sent are the same, a nonce is still new for each request,
  and middleware and layers see the headers they saw.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path),
  [#3512 Write a page scope's security lines as one block](https://github.com/corten-run/corten/pull/3512),
  [#3566 Write a staged answer's Cache-Control in its scope's compiled block](https://github.com/corten-run/corten/pull/3566),
  [#3573 Write compression's Vary with a staged answer's compiled block](https://github.com/corten-run/corten/pull/3573)

- A request that sends only its `Host` line now costs fewer instructions on a staged route. Answers are the same.
  [#3561 Skip a staged Host-only head's offer and credential lookups](https://github.com/corten-run/corten/pull/3561)

- The benchmark comparison apps and the contributor tools took dependency refreshes; earlier benchmark
  results keep their measured inputs. If you copied the example Site's deployment, its machine
  configuration now locks the DigitalOcean provider at 2.113.0, with every platform's hashes.
  [#3506 Live Leptos and Topcoat still lock hyper 1.12.0 and tokio 1.54.1, and five Fullstack Rust locks trail crates past the 3-day age, with no open issue since the workspace lock refresh](https://github.com/corten-run/corten/issues/3506),
  [#3542 CI, the browser smokes and the root benchmark checkers run Playwright 1.66.0 while 1.66.1 (Chromium 161, Firefox 162.0.1, WebKit r2413) has been stable since 2026-12-17](https://github.com/corten-run/corten/issues/3542),
  [#3537 Check scripts with TypeScript 7.1.2 through its released parser API](https://github.com/corten-run/corten/pull/3537),
  [#3543 Cargo.lock and the Catalog and Marketplace locks build cc 1.14.0 while 1.15.0 has cleared the 3-day publish age](https://github.com/corten-run/corten/issues/3543),
  [#3514 The Site machine's DigitalOcean provider lock is 2.111.0 while 2.112.1 and 2.113.0 are out](https://github.com/corten-run/corten/issues/3514)

## Release archive

- [0.6.1](CHANGELOG.0.6.1.md)
- [0.6.0](CHANGELOG.0.6.0.md)
- [0.5.0](CHANGELOG.0.5.0.md)
- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
