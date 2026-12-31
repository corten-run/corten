# <a id="choice-plain-request-patch"></a>**Building a patch directly requires a checked Action; a debug check still catches overrides and raw responses to a browser's plain request.**

[Back to the design index](../design.md#choices)

`Req::action() -> Option<Action<'_>>` returns
`Some` only in the current effective `Mode::Action`. Only its opaque borrowed `Action`
has `patch` and `patch_with_status`; the unchecked `Req` methods are removed.
`patch_or`, `invalid` and `invalid_with` keep their mode-selecting contracts and check
internally. `patch_or_with` passes the checked `Action<'r>` to its part closure
(`FnOnce(Action<'r>) -> PartFut`), not its page closure, and keeps both sides lazy. It
shares the sealed `PatchingKind` bound with `patch_or`. This follows `invalid_with`'s
`FormPatch` precedent without a new response
kind, wire format or dependency. `Action` consumes itself, has no public constructor or
`Clone`/`Copy`, and its borrow prevents writing the request's mode while it still has a
subsequent use. Compile-fail doctests pin these guarantees, the removed methods, and that an
app can neither construct an `HtmlResponse` nor recast a page's kind to `Patches`. The builder
is `corten::Action`, left out of the prelude: `route::Action` already names a post's address,
and an app that glob-imports `route` with the prelude would get an ambiguous name.
The sealed `PatchingKind` still permits `AnyAnswer` and `Patches`, not `Screen<T>`;
`Public` and `NoStore` keep their inference. Patch content, live SSE fragments and feed
protocol values are not HTTP patch answers and need no token.

The check reads the app's writable `req.mode`, including a deliberate override, as
[Choice 50](050-patch-routes.md) requires. It proves a typed patch was built on a checked
path, not that the original wire request asked for one, nor that every possible response
is a typed patch. A boolean mode test alone cannot refine Rust's `Req`; binding the
capability makes the unchecked builder unavailable in every build. `patch_or` remains
the ordinary two-mode answer and constructs its patch before making its future, so a
view of non-Send references does not make the handler future non-Send. A `patches`
route's fallback kind conversion stays private to the mode-selecting combinators.
This is the breaking construction change in
[#1532 A patch can be made without checking the request's mode: req.action() could hand out the only way to make one, as invalid_with's FormPatch does](https://github.com/corten-run/corten/issues/1532).

Keep the debug check at the response boundary. The runtime's `data-patch` fetch
(`corten: action`) applies the fragment; a browser that asked by itself shows it as the
whole document, without layout, stylesheets or navigation. The check uses the original
request, before an app override: an HTML `Mode::Document` request not fetched by the
runtime, whose fetch metadata where present says top-level navigation (`navigate` to
`document`), gets a 500 if the final response has `corten-patch`. This catches explicit
mode overrides, raw marked responses and replacements through `DerefMut` after app steps.
It names the method and route pattern (or raw path), recommends `patch_or` or `action`,
and preserves `Set-Cookie` and `Clear-Site-Data`. No guard or diagnostic method clone is
compiled into release builds. A relay remains exempt: its upstream owns the contract.
Tests retain both the mode-override and raw-response cases, in debug and release.

Weighed in README order: correctness favors rejecting unchecked typed construction in
every build rather than only in plain-request tests; performance adds only a borrowed
token to the existing mode check, with the small instruction differences measured below;
compile-time safety and one way to do
things favor the capability over a second unchecked route to the same answer. The
framework owns this mode-dependent rendering contract, not the handler's domain writes
or its choice of fallback. Do not require Action for low-level HTTP or live feeds, or
pretend the type proves an unmodified final response. Not chosen: a public kind cast,
deprecating but retaining unchecked builders, a second mode enum, or a dev.js-only warning
that cannot run without JavaScript.

What it does not see: a request whose fetch metadata says it is not a top-level navigation (a
page's own `fetch` that asks for HTML, an `<iframe>`'s load), whose answer is not shown as the
tab's page; a navigation a service worker passes on with `fetch(event.request)`, which reaches
the server as `navigate` to `empty` whether it was the tab's or a frame's, so it cannot be
told from a frame's and is not checked, though the worker may show its answer as the tab's
page (a known gap: Corten's own worker passes one on only when the browser sent no navigation
preload for it, as when the worker was not yet active as the navigation began; an app's own
worker may pass on every one); an `unstaged` route, which skips the stages it runs in; a fragment sent
without `corten-patch` (a response built by hand, or one put in place of the handler's through
`DerefMut`), which is not a patch to it; a relayed upstream answer (a `Relay`'s), checked by
the upstream; and a release build. A request the runtime makes is
never checked, its `corten: page` fetch of a whole page included. Browsers send fetch metadata
only to a secure context (HTTPS or `localhost`), so a debug build opened over plain HTTP at
another address (a phone on the LAN) gets none, and both checks take a page's own `fetch` that
asks for `text/html` there for a navigation: a false 500, which opening the app over HTTPS or
at `localhost` avoids.

For the checked construction, release callgrind 3.19.0 with rustc 1.99.1 and jemalloc
counted main `bbd9d7432` against this change merged with it, `abbdf9831`: each built alone
(`--all-features --lib`, the release profile), three alternating rounds of 1,200 less 200
requests, divided by 1,000. Medians (ranges), instructions per request:

| Answer | Before | Checked Action |
|---|---|---|
| `patch_or`, `AnyAnswer`, Action | 17,984.501 (17,984.469-17,984.576) | 17,988.603 (17,988.477-17,988.605) |
| `patch_or`, `Patches`, Action | 17,984.590 (17,984.494-17,984.607) | 17,988.405 (17,987.066-17,988.497) |
| `patch_or`, `AnyAnswer`, Document | 18,403.771 (18,403.722-18,403.805) | 18,403.761 (18,403.724-18,403.777) |
| `patch_or`, `Patches`, Document | 18,403.770 (18,403.708-18,403.797) | 18,403.604 (18,402.128-18,403.693) |
| Direct small component, Action | 17,539.291 (17,539.284-17,539.291) | 17,549.334 (17,549.306-17,549.428) |
| `patch_or_with`, slow part read | 17,770.887 (17,770.815-17,770.894) | 17,770.835 (17,770.775-17,770.885) |

The page side and the lazy read are unchanged. The `patch_or` Action case counts about four
more (0.02%) and the direct patch about ten more (0.06%); a per-function comparison of the
first round's profiles places both. All four of `patch_or`'s are in the benchmark, not the
request path: the test's check after each response, `headers.contains_key("corten-patch")`,
makes one `memcmp` call a request in both builds, which takes 22 instructions instead of 18,
while the framework's own header lookups on that route count what they did. Eight of the
direct route's ten are on the request path, in `Mode::asked`'s two header lookups a request:
the same number of `memcmp` calls, each 22 instructions instead of 18, though the same
function on the `patch_or` route of the same binary counts what it did before. The other two
are in the direct handler itself, its mode check, which the unchecked baseline did not make.
`Action::patch` counts what the baseline's unchecked builder did and nothing calls `memcmp`
more often. Why those calls take glibc's longer path was not traced; `memcmp`'s cost depends on where the
compared bytes lie, which a rebuild can move (reasoned). The token is a borrow and allocates
nothing.

Stands on: platform (a browser shows an HTML response to a navigation or a form submit as the
document, whatever its markup); platform (the
[Fetch Metadata](https://www.w3.org/TR/fetch-metadata/) headers a browser sends, on which both
checks' "top-level navigation" stands: `Sec-Fetch-Mode: navigate` with
`Sec-Fetch-Dest: document` for a link, a reload or a form it submits, `navigate` with
`iframe` for a frame's load, `cors` (or `same-origin`) with `empty` for a page's `fetch`,
and none to a URL that is not potentially trustworthy, so none over plain HTTP except to
`localhost`; probed in Chromium 156: each of those values at `localhost`, and no
`Sec-Fetch-*` header at all over plain HTTP to the machine's LAN address. That a script cannot
set them is [Choice 11](011-corten-request-header.md)'s probe); platform (what a navigation
a service worker answers carries: the request navigation preload sends keeps the navigation's
destination, `document` or `iframe`, and adds `Service-Worker-Navigation-Preload: true`, so
it is judged as the browser's own; one the worker passes on with `fetch(event.request)` is a
new request, which the
[Fetch Request constructor](https://fetch.spec.whatwg.org/#dom-request) gives no destination,
and arrives as `navigate` to `empty`, with no `Sec-Fetch-User` and no preload header, for
the tab's navigation and a frame's alike; probed in Chromium 156 and WebKit 27.2 at
`localhost`, a link, a reload and a frame's load through a worker of each kind. Taking
`navigate` to `empty` for the tab's would answer a frame's patch, passed on, with a false
500; a header Corten's worker added to say which it was would be a format of Corten's own for
one worker's case, and an app's own worker would still pass on navigations unmarked); reasoned (every
patch-making method sets `corten-patch` through one constructor, `html_response`, and the app cannot make an `HtmlResponse` but
through the request APIs);
measured (callgrind, release, instructions per request through a route's `patch_or` in
process, 1,200 requests less 200 over 1,000, with the `#[ignore]` test
`what_a_patch_or_request_costs` in [`tests/patches.rs`](../../crates/corten/src/tests/patches.rs), alternate runs, the median
and the range: `55757d723` (before, six runs) against `55757d723` with only this change's
`crates/corten/src/page.rs` (three runs), the patch (`Mode::Action`) 17,969.79 (17,969.76 to
17,969.80) and 17,969.83 (17,969.83 to 17,969.87), the page (`Mode::Document`) 18,382.70
(18,382.68 to 18,382.82) and 18,382.72 (18,382.71 to 18,382.76), the same within a tenth of an
instruction; the whole change (three runs), whose other files are tests, an example and
documents, 17,974.49 (17,974.48 to 17,975.89) and 18,388.71 (18,388.59 to 18,388.78), about
five and six more, which the build with `page.rs` alone does not show. Those come from the
tests: `55757d723` with only the then-unsplit test file as at `019058f59` (three runs,
alternating with three of `55757d723` rebuilt) counts 17,975.85 (17,975.82 to 17,975.88)
and 18,388.76 (18,388.73 to 18,388.76) against 17,969.86 (17,969.78 to 17,969.86) and
18,382.79 (18,382.69 to 18,382.84), six more in each mode with no line of the request path
changed. The `tests` module is `#[cfg(test)]`, compiled into the same test binary as the code it
counts, and the release profile builds that binary as one codegen unit with thin LTO, so more
tests in it can move what the optimizer inlines and lays out (reasoned; which functions moved
was not traced); an app's binary does not include the test module.
The counted page asks for no HTML, which in a release build reaches the
same code, since the check and the method it clones are not compiled there);
measured (the checked-construction comparison above, `abbdf9831` against `bbd9d7432`,
its medians, ranges and the per-function profile comparison); value (Values 3, a
form works without JavaScript; Values 9, the developer sees it in a test).

Revisit when: `req.mode` ceases to be an application override, or the low-level response
escape paths change, when the remaining debug check's coverage should be reconsidered;
or an app needs a fragment answered to a top-level navigation on purpose, which
would need a way to say so; or the runtime stops marking its own
requests with the `corten` header ([Choice 11](011-corten-request-header.md)), on which "the
runtime did not fetch it" stands; or a browser changes the fetch metadata it sends (a
navigation without `navigate` and `document`, a frame or a script's fetch with them, or the
headers sent over plain HTTP too), on which "a top-level navigation" stands; or a navigation
a service worker passes on can be told from a frame's (a browser keeping its destination, or
an app needing the case checked), when the known gap above closes.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), over loopback HTTP the server saw `navigate` and `document` for both form encodings and a
reload, `navigate` and `iframe` for a frame, `cors` and `empty` for `fetch`;
2026-11-16, the router test
`a_patch_answering_a_browsers_plain_request_is_an_error_in_debug_builds` and its release
counterpart (the release build's run with `--release`), on `855797ab6`; 2026-11-16, the callgrind runs on
`4060b8b27` and, of the tests alone, on `019058f59`'s `tests.rs`; 2026-11-16, the reading of
`html_response`'s callers in `crates/corten/src/page.rs` that the reasoned premise rests on, on
`855797ab6`; 2026-11-16, the fetch metadata a page's navigation, form submit, `<iframe>` and
`fetch` (with `Accept: text/html`) send, probed in Chromium 156 at `localhost` and over plain
HTTP at a LAN address, against the Fetch Metadata Working Draft of 21 September 2026;
2026-11-16, the fetch metadata of navigations a service worker answers from navigation preload
and passes on with `fetch(event.request)`, probed in Chromium 156 and WebKit 27.2 (Firefox was
not run); 2026-11-17, the checked Action's six compile-fail doctests, positive example,
four-mode/GET/await/status test and release wire-guard regressions, and a callgrind
comparison then, on `b77577301` against `2292cd604`; 2026-11-17, the checked Action,
`patch_or_with` part token and the callgrind comparison above, on `abbdf9831` against
`bbd9d7432`; 2026-11-27, `html_response`'s callers read again on `754397356`, where each began
to give it the answer's `Vary`: the two patch makers still set `corten-patch` through it, and
a page is its only other caller.
