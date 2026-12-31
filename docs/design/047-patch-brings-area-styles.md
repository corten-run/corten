# <a id="choice-patch-brings-area-styles"></a>**A patch ends with the section stylesheet links of its handler's path, and the runtime loads the ones the page lacks before it puts the patch in place; the server is not told the page the patch lands on.**

[Back to the design index](../design.md#choices)

A page links the stylesheets of the areas its path is
under (`Area::components`, [Limit 9](../design.md#limit-stylesheet-support)), and a navigation's answer
carries the same links for the runtime to load before it swaps the page in. A patch carried
none and the runtime's `apply()` loaded none, so a `data-patch` form on `/search` answered by
a handler at `/items/{slug}/save` drew the `/items` area's dialog unstyled, while the debug
check passed because it read the handler's path
([#1366 A patch answered by another area's handler draws that area's components unstyled: the runtime's patch loads no section stylesheet and check_rendered reads the handler's path](https://github.com/corten-run/corten/issues/1366)).
Now `Action::patch` (and a refused form's patch) ends with the links of the handler's path, after
the patch's elements, and `apply()` loads those the document lacks with the patch's modules,
through the function a navigation uses (`stylesOf`). A patch whose first element is a `<col>`
loses them, since the runtime's parse then keeps only `<col>`s and `<template>`s, which a debug
build refuses ([Limit 2](../design.md#limit-whole-element-patches)). A component a patch renders is then
listed where its handler is, as a page's components are listed where the page is, and the
debug check's path is the right one. A stylesheet that fails to load is taken out of the
head again and the patch goes in unstyled, where a navigation loads the page in full: a
patch is often a write's answer, which a reload would lose, and the next patch that links the
stylesheet tries again. A second answer that links a stylesheet still loading (two patches in
flight, a patch and a navigation) waits for the same load rather than take the link in the
head for a loaded stylesheet. One that neither loads nor fails holds the answer as it holds a
navigation's, and holds every later answer that links it too, each later patch from the
area's handlers and each later navigation into the area, until the page is loaded again:
Corten sets no timeout of its own, as the browser sets none on a page's stylesheets.

Every cost it adds, and who pays it. First, the runtime is 53 bytes larger with gzip and 49
with brotli, paid by every user of every Corten app, apps with no areas too, once a release,
since the runtime's URL is versioned and cached for good. Second, a patch from a handler
outside every area of an app with area stylesheets costs 95.1 instructions a request more
(18,709.4 against 18,614.3), the area check (`section_links` and `memcmp`); in an app whose
areas have no stylesheets a patch costs nothing measurable (18,559.0 against 18,562.5), since
the check returns at once. Third, a patch whose handler is under an area with a stylesheet,
wherever it lands and whatever it renders, is the link longer (88 bytes for the watchlist's
`/smoke` area, sent as they are, since a patch under 1 KiB is not compressed) and costs
633.5 instructions more in the harness (19,193.0 against 18,559.5). About 120 of those find
and write the link (`section_links` +104, `memcmp` +18); about 510 are the harness patch's
buffer growing to hold it (`realloc`, `finish_grow`, the copy and the allocator's own frames,
by the per-function counts of one run of each). That patch's 27-byte body leaves its buffer
at 32 bytes, and the 87-byte link, pushed whole, makes it grow once more, to 114 bytes
(reasoned from the lengths and `String`'s growth to the larger of double and what is
needed); a patch whose buffer has room for the link pays about the 120, as a patch drawn by a
bare `html!` does, whose string starts at its call site's last size and never below 256
bytes (the harness patch is a component, whose string starts empty). Fourth, on
a page that lacks the area's stylesheet, the page fetches it and the answer waits for it,
even when the patch renders none of the area's components (one that only removes a row, or
renders components from `App::components`): the link goes by the handler's path, not by what
the patch drew. That costs the stylesheet's bytes once a page (the watchlist's
`sections/smoke.css` is 62 bytes, sent as they are, measured) and one request's wait
(reasoned: the stylesheet's own fetch, which a warm cache may answer). On a page that has
the stylesheet, the same-area case, the runtime finds the link in the head and fetches
nothing.

Weighed: all four are the README's conflict order, 2, performance at the user's end. What
they buy is in its 1, correctness and reliability: without them a patch from another area's
handler is drawn unstyled with no error, in release as in debug. Correctness comes first in
that order, so the costs are paid. They are also small where they fall most: by the bet
below, most patches land in their handler's area, where the change costs the link's bytes
and the instructions above and no request, and the case it fixes, a patch landing outside
its handler's area, is the minority. Giving a component's string a size of its own, as an
`html!` call site's has, takes the 510 of growth off the harness patch and saves more than
the links cost:
[#1418 Size a component's string from its own last render, as an html! call site's is](https://github.com/corten-run/corten/pull/1418)
measures a small component's patch at 17,537.5 instructions a request against 18,734.5 on
main `0ff569c6` (1,197 fewer) and a 4 KiB one's at 26,695.9 against 32,414.8, with its own
harness; the string then starts at 256 bytes, room for the 88-byte link. It is a change of
its own, not part of this one; its head is not on this history, so it is cited by the pull
request.
The stylesheet a patch brings is loaded under the policy of the page it lands on, not the
area's: an image or font it loads from a source only `Area::policy` adds is refused on a page
outside the area. An area stylesheet that needs such a source does not carry over to patches
answered outside the area; the source goes on the app's policy, or the handler moves to the
page's side.

Not chosen: the runtime telling the server the page's path (a request header of Corten's own
beside `corten: action`, [Choice 11](011-corten-request-header.md)), which would let the server
leave out a link the page has or, as the issue's second option, refuse the patch in a debug
build. Leaving links out saves the same-area patch its link bytes, but every patch request
carries the header, a response that depends on it needs `Vary` on it, and a script's
`patch()` or a `ReadAgain` read has no page path to send that the server could trust more
than the document's own head; refusing in a debug build leaves a release build drawing the
patch unstyled and makes the app list the component in both areas (a shared file) or in
`App::components`, which every page then links, the pilot's workaround. `Referer` is not
used for the same purpose, since an area may set a referrer policy that sends less, and a
proxy may drop it. Recording which components a patch rendered, so only their sections are
linked (and a patch that draws none of them links none), would make every release render keep
that record, which [Limit 9](../design.md#limit-stylesheet-support) rules out. A live fragment
(`corten::live`) is drawn without a request's path and still carries no links: a stream that
renders an area's component on a page outside the area lists it where its pages are.

Stands on: measured (callgrind, release, `tests::what_a_patch_in_an_area_costs` at 200 and
1,200 requests with jemalloc, its three `PATCH_WHERE` cases, three runs of each build
alternated, before at `d1cb28f9` (main) with the test as at `43e7e8a1` added and after at
`43e7e8a1`, every run of a build within 1.6 instructions of the others; the runtime's
minified size with Node's gzip and brotli at their defaults, once, at `bccc912f` (this change
merged onto main) against main `0ff569c6`; the patch's and the stylesheet's bytes from the
watchlist, once); platform (a
`<link rel="stylesheet">` added to `<head>` fires `load` once its rules apply and `error` when
it fails, `style-src 'self'` allows it under the policy the document loaded with, and its
subresources are under that policy too; the load, the failure and a second patch waiting for
a load are checked in Chromium, Firefox and WebKit by `scripts/smoke.mjs`, and a navigation
waiting for a patch's load in Chromium and Firefox (the older WebKit run had no Navigation API); a
`<template>` whose first element is a `<col>` keeps only `<col>`s and `<template>`s, the HTML
standard's "in column group" insertion mode, checked in the three by `scripts/smoke.mjs`
against `crates/corten/src/patch-parsing.json`); reasoned (a
handler's path decides its area, as a page's does, so the links need nothing the request does
not have; the runtime already skips a stylesheet the head has, by its URL; the wait a page
outside the area pays is one request; the harness patch's buffer grows once more for the link,
from its 27-byte body's 32 bytes); bet (a patch from an area's handler, a write's answer
or a `ReadAgain` read of a part under the area, mostly lands on a page in the same area, where
the links are bytes and no request; a part polled under an area sends the link with every
read, and writes and reads are few enough a visit that those bytes do not show beside its
pages); value (a patch drawn unstyled with no error is wrong output, which the README's
conflict order puts first, 1, correctness and reliability, above the costs weighed above,
which are its 2, performance at the user's end; an area's rules still load only where they are
used rather than on every page, README Value 1, Fast; a component is listed in its own area
for patches as for pages, README Value 5, One way to do each thing).

Revisit when: an app in the repository or the Chase Sets pilot sends patches or `ReadAgain`
reads under an area whose link bytes reach a tenth of its patch bytes on a screen people use
for many writes, or watch through many reads, in a row (a patch-heavy desk, a part polled
every few seconds); patches from an area's handlers are found landing mostly on pages outside
it, where each first one waits for the stylesheet; the runtime starts sending the page's path
for another reason, when the server could leave out the links the page has; a live
fragment is found drawing an area's component unstyled on a page outside it; or
[#1418 Size a component's string from its own last render, as an html! call site's is](https://github.com/corten-run/corten/pull/1418)
closes unmerged, when a linked component patch, whose string starts empty, keeps the 510 of
growth and the weighing above loses its offset.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a stylesheet linked under `style-src 'self'` had applied at `load`, a 404 fired `error`,
and a template starting with `<col>` dropped a following `<div>`. All three exposed the
Navigation API on Linux;
2026-11-13, the callgrind runs on `d1cb28f9` against `43e7e8a1`, with valgrind
3.19.0; 2026-11-13, the runtime's size at `bccc912f` against main `0ff569c6`; 2026-11-13, the patch's link and `sections/smoke.css` from the watchlist at `43e7e8a1`;
2026-11-13, the patch's link loaded, failed, kept and waited for in Chromium 156.0.8078.4,
Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1) by `scripts/smoke.mjs`, and a navigation
waiting for a patch's load in Chromium and Firefox; 2026-11-13, both of those waits drawn
unstyled, and those two checks alone failing, in Chromium and Firefox with round 1's
`stylesOf` (`9c722e27`) put back in this head's runtime; 2026-11-16, a leading `<col>`'s
patch losing its stylesheet link, a case of `crates/corten/src/patch-parsing.json` that
`scripts/smoke.mjs` loaded on `1f0bc47b7`, in Chromium 156.0.8078.80, Firefox 157.0 and
WebKit 27.2 (Playwright 1.64.1); 2026-11-24, a navigation drawn only after the patch's held
stylesheet loads, and loading the page in full when that load fails, in Chromium 159.0.8154.6
and Firefox 159.0 (Playwright 1.65.1) by the checks of `scripts/smoke/styles.mjs` on
`c54b76f16`: with `stylesOf`'s shared-load return removed and the news page's handler module
(`news_filter.js`) held 2 s, the held load's check passed (the page swapped in styled) and the
failed load's check failed (the page swapped in instead of loading in full), in both, and with
that return removed and the module not held, both checks failed in both (the page swapped in
unstyled while the stylesheet was held).
