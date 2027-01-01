# <a id="choice-slow-part-link"></a>**A slow part is read by the page's own handler once the page is on the screen (`ReadAgain::now`, `req.patch_or_with`), by a script module only such a page loads; where no read brings it, it is a link the app writes to its own page with a query field that reads the part in, not a marker Corten reads.**

[Back to the design index](../design.md#choices)

A page that should not wait for a slow read
(a visitor's picks, a partner's prices) draws the part waiting with `{ReadAgain::now(route)}`
inside it (`<p id="picks">Finding picks...<template data-corten-read-now data-from="/"></template></p>`):
the part is the element the tag is in, which needs the id its patch replaces, so the tag and
its part leave and arrive together, and a `<template>` is allowed in every element a part may
be (`ul`, `table`, `tr`). Once the page is on the screen, and when a page's or a form's
answer puts such a tag on it, the runtime fetches `data-from` as a part read again is (a GET
with `corten: action`) and applies the patch it answers. A page the browser prerenders reads
its parts once it is shown, not before: the server's slow read is for a page someone sees. The
route is the page's own and says `patches` ([Choice 50](050-patch-routes.md)), and its
handler answers both with `req.patch_or_with(part, page)`: two closures, of which
`Mode::Action` runs the part's and every other mode the page's, so neither runs a read only
the other draws. Before, the part was a `<corten-live>` stream of one item: a route of its
own, a handler that repeated what the page reads (the visitor, the list) and a second waiting
state, the stream's
([#1400 A slow part costs a second route, a stream handler that repeats the page's read and two waiting states, where one handler could answer the page and its part](https://github.com/corten-run/corten/issues/1400)),
and a `patches` route could not answer a part that needs a read of its own without building
a patch it would not send
([#1462 A patches route's handler whose part needs its own read cannot answer its page without building a patch it will not send: only patch_or turns a page into HtmlResult<Patches>, and it takes the patch already built](https://github.com/corten-run/corten/issues/1462)).
The part closure receives the checked `Action` and builds its patch with `action.patch`
or `action.patch_with_status`; the page closure receives no builder. The result keeps the
sealed patch-answer kinds, `AnyAnswer` or `Patches`, never a data screen. This closes the
unchecked page-side construction gap shared with `patch_or`
([Choice 58](058-plain-request-patch.md)), without changing the runtime's read or the
page's fallback. Deliberate mode overrides and raw responses still meet the debug check.
Tags with the same `data-from` in one page or patch are read once, so two parts one read
draws share it and its patch replaces both; each then waits for the slowest of what that read
does, so independent slow parts take a query field each, one address each. A page in a
`Public`, which shared caches give to anyone, has its part read for anyone too, so a part read
for one visitor there is read from a route of its own. The answer varies on `corten`, as every
page and patch does, so a cache keeps it apart from the page at the same URL, and a prefetch (a
link's, Speculation Rules) gets the page, which reads no part. The read is a `fetch` from the
page's own origin, which the CSP's `default-src 'self'` allows, and the tag is a
`<template>`, not a script.

The reads are `js/part.js`, served beside the runtime (`/corten/{version}/part.js`, versioned
and cached with it, and precached by an app's service worker), not in the runtime every page
loads: rendering the tag notes the module (`script::uses`, as a format argument notes
`corten-format`), so the page's head preloads it with the runtime, its preload marked
`data-corten-part`, and a navigation's answer carries the preload, which the runtime moves into
the head. The runtime holds only what starts the module: when the page loads with that mark in
its head, or when markup the server sent or a script's `patch` has a tag (a search of its
text for the attribute's name in any case, made as the runtime parses it: the server's goes
through the runtime's Trusted Types policy, a script's `TrustedHTML` a policy the page allows
made, which the runtime does not put through its own), it imports the module, whose fetch the
preload has already started, and hands it the two things only the runtime has: the function
that draws a patch through that policy (`trusted-types corten` admits one policy, the
runtime's, so the module cannot draw markup itself) and the busy marks it shares with forms.
From then on the module finds every tag itself, with a `MutationObserver` of the page: a
navigation's page, a form's answer, a `<corten-live>` fragment, a layout element a write's page
draws again in place. Served beside the runtime, not with the app's scripts, so an app with no
static files or components has it too. The runtime is 15,612 bytes gzipped and 14,100 brotli
at `051f040ef` (15,568 and 14,060 on main at `7d9bbbf1e`, so 44 and 40 more), and the module 1,534 and 1,359; those 44 bytes are the import, the hand-over, the search
of a markup's text (the server's or a script's patch), the query of the head on load and the
call that shows a part's read what its `apply` parsed (`own`, below), which every page
runs (a search of text already in hand, one query of the head, one test of an argument) and
which a page without a slow part ends there. The same code was 57 and 63 more at `2d697e24d`
than main at `b0c2abd4d`, before main's runtime read the DOM through its prototypes
([#1567 Protect runtime DOM access from form controls named after members](https://github.com/corten-run/corten/pull/1567));
it compresses better beside that code, not smaller. Against that main, the figures that follow:
without that call it would be 55 and 49 more than main; a method `o` of the call's signal (round 16) cost 59 and 51, but a script's `patch()`
passes its own signal, so a script's signal with an `o` refused the patch or was shown its
markup (round 17); the parsed patch kept on `apply` for the module to read after the call
(round 15) cost 59 bytes gzipped (56 brotli) but was shared by every call, a seventh parameter
of `apply` 61 and 59, a test of `own` as a function in `apply` rather than in its parse 61 and
60, a key of a `WeakMap` the runtime hands the module 68 and 55, a private `Symbol` 73 and 70, a
method named `parsed` 60 and 58, a variable of the runtime read through a function handed to
the module 69 and 69, a call into the module with it 73 and 73, and a second read of a part
read's `signal.aborted` once its answer was drawn (round 14) 63 and 68 with the search; a search for the name only after a space or a `/` cost 5 bytes more than one
for the name alone, and missed one written straight after a quoted value, which HTML also
reads as an attribute; measured the same way. A name in the text that is no tag (a page that
shows the markup) only fetches the module, which finds nothing to read. With
the module's discovery and its failure marks in the runtime instead, as at `73279ab7a`, it was
15,631 and 14,094, and with the reads in it too, 16,685 and 15,059 at `cd6861c76` (Stands
on). A page without a slow part fetches nothing more, except once, when a PWA's service worker
installs and precaches the module with the runtime. A stub that started the fetch before the
module arrived was not needed: the module is preloaded with the page that needs it.

The read depends on its part alone: a patch of another element meanwhile (the next cell of a
grid, a live row of the same list, another part read first) changes nothing. While the read is
on its way the module marks the part `aria-busy="true"`, as the runtime does a form and a
navigation, and takes its mark away when the read ends, unless a submit marked it since
(whoever marked an element last clears it, as between a submit and a navigation). Every part
still on the page when its read ends was not drawn, and is marked `data-corten-read-failed`:
offline, the server unreachable, an error page, a page, a patch without it, or a redirect. A
read is its tag's at its address: it stops once one of its tags leaves the page (a form's
answer replaced its part, a page was swapped in, or a layout element kept in place, a live
region, took new children with a new tag) or is drawn again with another `data-from` (a
layout element keeps the tag and draws its attributes again, as when a form's whole page
switches the account the part is for). Its fetch ends, its answer is not drawn over what is
there now, even once its stylesheets load, its other parts are marked at once, and a tag at
a new address is read there, whatever the old one's read did (a failure at the old address
does not stop the new). The runtime's `apply` reads its signal's `aborted` once, right
before it draws, after the patch's stylesheets have loaded; the module's signal looks then
whether every tag is still on the page at its address, so an answer drawn first in the same
task (a form's, waiting for the same stylesheet, that replaced the part) stops it before any
observer could hear of it. A part a layout element holds with the same tag at the same
address keeps its read, and one whose read failed there stays failed, even when the element
draws the part's own attributes again and so takes away the marks the module put on it: the
module knows each tag's read and failed address, and puts the busy or failed mark back rather
than read it again. A redirect (a sign-in's `corten-location`) is not followed: the part is
marked and its link, a navigation, follows it, as without JavaScript. Following it would take
a user who is typing elsewhere on the page away unasked, from a read that only the page's own
stage or extractor could redirect (the part side answers `HtmlResult<Patches>`, which cannot),
and which answered the page itself a moment before; and it needed the runtime to know whether
a navigation had started since the read began (a `beforeunload` listener while a read lasted,
counts in its navigations, Firefox's ends of a page's fetches as it begins to leave), the
source of most of the edge cases the review of
[#1483 One handler answers a page and its slow part: ReadAgain::now and Req::patch_or_with](https://github.com/corten-run/corten/pull/1483)
found. A read the browser ended by hiding the page (its back-forward cache) is made again
once the page is shown, if its parts are still there at their addresses. A tag in an element
with no id, which no patch could replace, is logged and that element marked, as the runtime
logs a patch's element with no id.

Reads do not chain: a part waiting in the answer to a part's read is marked failed rather than
read, so two parts whose answers draw each other waiting cannot read each other without end
with no delay; a part's own slow part is read in by the link's page. The module knows which
tags an answer drew from the elements of its markup, before anything else can run: the
runtime's `apply` parses a patch as soon as it is called and, before it links a stylesheet or
loads a module the patch needs, hands what it parsed to its `own` argument when that is a
function, which only a part's read passes: the module has `apply` from the runtime, which never
exports it, and a script's `patch()` passes `false`, its signal only a signal, whatever
properties it has. A part's read passes a function that takes the waiting tags in that markup (those
in its elements and in the content of a template that appends, not those in any other
template's content, which never joins the page). The markup goes from the call to its own read
and nowhere else, so nothing keeps it once the call is over (drawn, cancelled, aborted, or
with no target on the page). Those elements, and no others, are marked failed when the page
gains them; a part anything else draws waiting is read, whatever its address and whenever it
joins the page: one a form's answer or a part read again
draws in the same task right after it (both waiting for one stylesheet), in place of a tag the
part's answer drew or beside it once it removed it, one at an address only a template's
content in the part's answer names, and one a script draws while the answer is drawn, from a
callback its drawing runs (`focusin` as the focus moves to the answer's field, a custom
element's `connectedCallback`, even a stylesheet link's in the answer, which runs as the
runtime links it, before the answer waits for it). Not chosen: every change in the observer's next batch counted
as the answer's, which marked such a form's part failed without reading it (the review of
[#1483 One handler answers a page and its slow part: ReadAgain::now and Req::patch_or_with](https://github.com/corten-run/corten/pull/1483),
round 13); the addresses of the tags the answer's text writes, the first tag the page gained
at each counted as the answer's, which counted a newer answer's tag at the same address, or one
at an address only template content in the answer wrote, as the part's answer's, and marked it
failed unread (round 14); and the changes the page made between a read of the answer's
`signal.aborted` right before it is drawn and a second right after, counted as the answer's
because no other answer runs in that task, which also counted what scripts the drawing calls
back draw in it, synchronously, as the answer's (round 15); and the patch `apply` parsed last,
kept on `apply` and read by the module right after its call, which a script's patch made from
a stylesheet link's `connectedCallback` as `apply` linked it had already replaced, and which
kept a cancelled answer's markup until the next patch (round 16); and a method `o` of the
call's signal, which a script's `patch()` passes as the script gave it (round 17). A part a periodic read's answer (`ReadAgain::from`), a `<corten-live>` fragment or a
script's `patch` draws waiting is read, as one a form's answer draws is: what draws it is not
a part's read, so it sets the pace (its interval, a stream's fragments, a user's submits), and
one that draws the part again ends the read the one before started, so one read at most is on
its way for a part. A page whose head asks to be read again (`ReadAgain`) is read on its
interval, whatever its parts' reads: read whole with a changed `<main>`, the page draws its
part waiting again, which ends the read on its way and reads the part again, so a part slower
than the interval never comes, and the page's interval is chosen with room for it. Putting
the page's read off once while a part's is on its way, as the runtime did before, cost every
page 33 bytes gzipped (9 brotli) more, measured with `scripts/build-js.mjs`'s esbuild and terser
settings and Node's `zlib`; reading a page again faster than its own slow part is the app's
interval to change.
A part's answer that asks to be read again (`ReadAgain::from`) places its tag as any patch's
is (in place of the tag beside what it drew, or kept off the page and still read), so such a
page goes on being read whole too; placing it inside the part, so the page knew, and hardening
`ReadAgain::from`'s own reads (stopping a read whose parts left, a check after its
stylesheets load) are changes to `ReadAgain::from` of their own, not this Choice's. Not
`aria-busy="false"` for a failure: busy says whether an element is being updated, and false
is also the state of every element that is not, so it would say no more than the mark's
removal does. A `data-` attribute, as Values 2 extends a standard: the waiting element is the
app's, any element, where an attribute of Corten's own like `<corten-live>`'s `status` is
valid only on Corten's element; `corten-` is the runtime's prefix, as on the tag.

The waiting part holds a link to the page's own route with a query field whose handler branch
reads the part in (`url::Home { picks: Some(true) }`, `rel="nofollow"`), as an address already
says what a page reads (the receipt a page waits for): nothing of Corten's own in the URL. The
link shows unless a read is bringing the part: the component's CSS hides it, and shows the line
saying the part is on its way, under the part's `[aria-busy]`, which only the part module sets.
So it shows without JavaScript, when the runtime or the module never runs (blocked by an
extension or the CSP, a 503 for `part.js`) and once the read has failed, with no code of the
runtime's for any of them, and in every browser, as no media query decides it. The cost is the
link drawn from the first paint until the module marks the part busy, a moment on a load, as
the module runs once the page is parsed; in the line's place (one grid cell of the part in the
watchlist's CSS, both there, the hidden one with `visibility: hidden`), the swap moves nothing
around it. Corten draws no link: the server would draw it from a
label only the app has, which is the link the app writes; and a query parameter Corten reads
on every page would be a second way for an address to say what a page reads. The cost is one
field plus one handler branch per page with a slow part (other links name the page through its
route's `Default`, `url::Home::default()`), and the address the link opens waits for the slow
read wherever it is opened, with JavaScript too. One case is left with the line and no link: a
read the server never answers, which stays busy as a form's submit does, since Corten sets no
timeout of its own.

Not chosen: a `<corten-live>` stream of one item, the shape before, which also left a
stream that ended after a fragment that failed to apply, or was dropped each time before the
part was sent, with the line and no link; the tag beside the part naming it by its
`#[derive(Id)]` type (`data-part`), which kept a typed name but let tag and part leave the page
apart, so a read had to track which of them was still there and where an answer's tag went;
the elements with an id beside the tag as its part, as `ReadAgain::from` reads them, which in
a grid of cells made every cell busy and showed the failure link for good when any cell was
patched during the read; the reads in the runtime, which every page would load for the few
with a slow part (Values 1); the runtime finding the tags itself (a query of `<main>` and the
layout elements it drew on each swap, a search of each patch's text) and marking every part
failed when the module did not load, 224 bytes gzipped (169 brotli) on every page at
`73279ab7a`, with the link hidden under `@media (scripting: enabled)` and shown again under
`[data-corten-read-failed]`, which needed that mark from the runtime and showed a browser
without the `scripting` media feature both the line and the link; following a part read's
redirect (above); a header of Corten's own
for the part's read, where `corten: action` already asks for a patch; the link in a
`<noscript>`, which a browser with scripting on never draws, so it would never show for a read
that failed; declarative shadow DOM, whose slots place a part streamed later without a
script only at a slot of a shadow tree around the page, as a child of a host still open
([Choice 7](007-whole-pages.md)); and Chromium's `<template for>`, which places a part
streamed later in the page's response anywhere in its markup but in Chromium alone: without a
script, Firefox and WebKit keep the part's fallback for good, so the page would still need the
link this Choice draws (Values 3), the part would cost the page its status and headers, and
the runtime would have to place it itself in those engines and on its navigations, which no
engine's default streaming setter does yet ([Choice 7](007-whole-pages.md)).

Stands on: bet (an app has a slow part on few of its pages, so a field on each of those costs
less than a marker Corten reads on every request); measured (`npm run build:js`'s
`js/dist/corten.js` and `js/dist/part.js`, gzip level 6 and brotli level 11 by Node's
`zlib`: the runtime 15,612 and 14,100 bytes and the module 1,534 and 1,359 at `051f040ef`,
against 15,568 and 14,060 for the runtime on main at `7d9bbbf1e`, so a page without a slow
part loads 44 bytes gzipped more than on main; and against 15,407 and 13,925 on main at
`b0c2abd4d`, 15,464 and 13,988 at `2d697e24d` (57 more), 15,631 and 14,094 with the discovery
in the runtime at `73279ab7a`, and 16,685 and 15,059 with the reads in it too at `cd6861c76`,
224 and 1,278 more); platform (`aria-busy` means the element is being updated, WAI-ARIA
1.2; the elements a patch draws are the ones its parse made, moved into the page, not copies,
so the objects the module takes before the patch is drawn are the ones the page gains, and a
`<template>`'s content is a fragment of its own, which no query of the patch's elements
enters, DOM standard; a page drawn in one task is not drawn by its answer alone, since the
drawing calls back into the page's scripts (focus events, custom element reactions, among
them a customized built-in stylesheet link's as `apply` links it, before its first `await`),
which may draw too, so only what is handed from one call to its own read is that read's,
HTML standard; continuations waiting for one
promise run in one microtask checkpoint, so another answer waiting for the same stylesheet
draws right after it, before the observer is told, ECMAScript jobs); reasoned (the runtime's read sends `corten: action`, which is `Mode::Action`, so a handler that picks its
side by mode answers the read with the part and every other request with the page; the page's
handler can call the read the part's side calls, so reading the part in is a branch on the
field; the link is in the markup with JavaScript too, and shown unless the module marks its
part busy, so no runtime step draws, removes or shows it);
value (a page works without a script, Values 3, where a part only a script reads would never
come; one handler serves the page and its part, with one waiting state, Values 5).

Revisit when: the repository's examples and the Chase Sets pilot between them write such a
field and handler branch on three or more routes (one, watchlist's home, in this repository);
or the link drawn before the module marks its part busy is seen on a load (a smoke check or a
report of it), when the part's waiting state would be the runtime's to draw again; or Firefox and WebKit, as Chromium does, place a part
streamed later with HTML alone inside the page's own markup ([Choice 7](007-whole-pages.md)).

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), `scripts/dsd-probe.mjs` with scripting off placed the late part inside the cell with
`<template for>` only in Chromium;
2026-11-16, the picks read once on load and again after a navigation back, busy
while their read is on its way, a patch that leaves them as they were, a failed read, an error
page and a redirect marked with the link shown and the page left where it was, the link's page with the
picks read in, the part module fetched once by the page with the picks and never by one
without, two parts one read draws and one of them removed while it is on its way (the other
marked at once), a part replaced while its answer's stylesheet loads, a part a patch appends,
only the part busy with a cell and a live row beside it patched during its read and a form
whose controls shadow what the runtime reads drawn as a part, a part waiting in a part's answer
marked failed and not read and one in a part read again read, a part a form's answer draws
waiting in the task a part's answer is drawn (one stylesheet held for both) read and the one
the part's answer draws not, a tag in an element with no id
logged and its element marked, a page read again on its interval while its part's read never
ends, its part drawn waiting again and read again, a read cut by a hidden page read again when shown
and not over a part a form replaced meanwhile (`pagehide` and `pageshow` dispatched by the
test), a client navigation away leaving nothing marked, a page left whole and come back to with
its part, a part in a layout element that is the page's, a part in a live region around
`<main>` drawn in place by a write's page and by its read again with `<main>` unchanged, a
part that is itself a live region kept in place with a new tag while its first read is held
(the new tag read, the first read cancelled and its late answer not drawn), a part a kept
element holds as it was keeping its read and a failed one staying failed, and the same with
the part's own attributes drawn again (busy while its read is held, or failed, and not read
twice), a part's answer and a newer patch that replaced the part waiting for one stylesheet
(the newer drawn, the answer not), a part replaced while its answer's stylesheet is held
ending its read before the stylesheet loads, a tag a kept element draws again with another
address read there (its held read at the old address cancelled and its answer not drawn, and
a failed read at the old address not stopping it), a part a script draws as a part's answer
is drawn, at once from the `focusin` of the focus it moves to the answer's field or from a
custom element in the answer's `connectedCallback`, a microtask later, or with a patch of its
own, read (2026-11-17), one a script's patch draws from the `connectedCallback` of the
answer's stylesheet link (a customized built-in, in Chromium and Firefox; WebKit has none)
read and the answer's own still marked failed, and no parsed patch kept by anything once its
part left while it waited for its stylesheet, its signal had aborted, or its element had no
target (Chromium's heap after a collection) (2026-11-17), a script's `patch` whose tag's attribute follows a newline, or a tab
in capitals, loading the module (2026-11-17), a part a form's answer draws in place of
one a part's answer drew waiting at the same address, or at that address once it removed it,
one a part read again draws in its place, and one at an address only a template's content in
a part's answer names, each in the task the part's answer is drawn (one stylesheet held for
both), read (2026-11-17), a script's `patch` drawing the first waiting part of a page whose
head did not preload the module loading it and its part read (2026-11-17), the part module refused with a 503 and the
part's link shown with no line and no mark, a part a `<corten-live>` fragment draws and a
later fragment draws again while the first read is held (the first cancelled, the second
drawn), a prerendered page read once shown
(`document.prerendering` and `prerenderingchange` stood in for: Playwright's headless Chromium
156 did not prerender a Speculation Rules page in a probe), and the link shown and the line
hidden with JavaScript off (`javaScriptEnabled` in Playwright 1.64.1), in Chromium 156,
Firefox 157 and WebKit 27.2 by `scripts/smoke.mjs`.
