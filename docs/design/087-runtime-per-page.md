# <a id="choice-runtime-per-page"></a>**A page says it loads a smaller build of the runtime, with handlers and views alone: `<Corten handlers />`. Its links and forms work as plain HTML, and what has no such fallback gives the page the whole runtime as it renders, with nothing scanned.**

[Back to the design index](../design.md#choices)

`npm run build:js` builds the runtime twice from one source: `dist/corten.js`, and
`dist/handlers.js` with a build constant that drops navigation, `data-patch` submits, patches,
`<corten-live>`, feeds, part reads, prefetch and scroll keeping. It keeps handlers, refs, views,
typed events, the page's notice, the dev checks, the client zone, the service worker and the
fill of an empty submit key (`SubmitKey::template_field`) as a form is sent, which a document
submit needs as much as a patch. The handlers build exports `keep` and `ready` only. A document whose `<head>` says `<Corten handlers />` loads it;
`<Corten />` loads the whole runtime, as every page did.

A link or a form needs nothing of the runtime to work: without it a link loads a whole page and
a form submits as a document, which the server answers as it answers a browser without
JavaScript, and a form a script submits on such a page goes the same way (the watchlist smoke
checks both). So a handlers page keeps its links and forms, written in its markup or made by a
script, and they work as plain HTML. What has no plain HTML to fall back to is a
`<corten-live>`, a part or page to read again, a layout read's place, and a script that reaches
more of `corten` than `keep` and `ready`. `html!` refuses the first two where it can see them,
in the document's own markup (a `<corten-live>` or a `data-corten-` attribute; `compile_fail`
doctests on `Corten`); a typed spread such as `{..req.nav(&News)}` writes none of the runtime's
attributes and is not refused. What it cannot see, the page notes as it renders: `<corten-live>`
drawn by `html!`, `ReadAgain` and its forms, a `data-corten-` attribute from a spread of pairs,
the URL of a script module of the app's own that needs the whole runtime (`req.asset`, written
or formatted while the page renders, in a document's markup, a component's body or the props a
page gives its layout; a stylesheet or a module that needs only the handlers build gives the
page nothing), and `corten::runtime_path()` (an inline module script importing the runtime),
beside the layout places and the modules the render already collects. A script module needs the
whole runtime when it, or a module it reaches, takes from `corten` a name the handlers build
lacks (a namespace, a default or a dynamic import of `corten` takes all of it), computes the
name of a module it imports, or names one the app does not serve: at startup Corten reads every
served module's imports as it links them (static imports, `export .. from` and literal
`import(..)`), in one pass, and then walks back along the imports from each module that needs
the whole runtime itself, so each module and each import is visited once (relative paths, nested
and `../` ones included, and Corten's own modules); what it cannot follow counts as needing the
whole runtime, and the answer is kept on the module's tag. A page that says
`<Corten handlers />` and has any of these gets the whole runtime, in a release build too, noted
in a byte beside where the page wrote `<Corten />`, in the two words a render already cleared as
it started and read as it ended. A module's URL is not looked up as it is written: a file's
constant (`Static::APP_JS`, a `const fn`) says as it is made whether it is a `.js` or `.mjs`
file, and the URL carries that in the variant of its path, copied with no branch, so the URL of
any other file (a stylesheet, an image) notes nothing; a module's path is kept, once, in a list
of the render's own, and a page that says `<Corten handlers />` looks those up as it ends; a URL
found by a name from data (`find_asset`) was looked up already and notes the byte. The constant
is four words, as on `main`, its owner a thin reference, so a release build still refuses a
PWA's file of another directory at startup; the URL is five, one more than on `main`, since a
thin reference to its prefix made each URL the markup writes dearer (below). The head's tags
take the runtime's URL and the scripts' directory from a pair per build the app made at startup,
indexed by the build, with no branch. So a page that says `<Corten />` clears and takes what it
did before, keeps each module's path once, and looks nothing up. What that costs is below
(Stands on: `router_cost`, `asset_url_cost` and `render_cost`). A URL formatted into a string
before the page renders (in the handler, before `req.page`) is a string by then and says
nothing: the page loads the handlers runtime, the module loads the whole one beside it, which
hands its calls to the first, and `corten dev` warns of that script. The handlers build marks
the slot it fills as its own, so a call it has no export for throws an error that says the page
loaded the handlers-only runtime and to write the module's URL with `req.asset` in the page's
markup, not in the handler, not to reload.

Raw HTML (`raw`), an app's own `Attrs` and a component's own attribute are not read as the
page renders. The handlers build finds them instead: as it starts, one `querySelector` of the
marks only the whole runtime acts on (`js/marks.js`) and of the whole runtime's own script
after its own. A test reads both builds and holds every attribute, custom element, `<meta>`
name and `corten:` event the whole build acts on and the handlers build does not to one of
three lists there: a mark the handlers build hands over for, one only navigation reads, or one
that works as plain HTML on a page loaded whole (a `data-patch` form, a patch's own marks, the
events of requests it does not make); it fails on the build that left an empty submit key
unfilled, which now fills one as a form is sent. When
it finds one it imports the whole runtime and hands the page to it, a second request, which
the server's notes spare every page they see. The whole build drops the check, so a page that
says `<Corten />` loads none of it. Under `corten dev` the server logs a warning naming what
it found, and the runtime's dev checks warn of a hand-over, of a mark a script draws later
(the handlers build looks once) and of a script that loads the whole runtime beside the
handlers one. A second build on a page runs nothing and hands each call to the first's
exports, through the slot [Choice 86](086-modules-by-url.md) describes, so a script works
whichever build it imports (an inline script that imports `corten::handlers_path()` on a page
the server gave the whole runtime, before or after it); a build that hands the page over
leaves the slot empty until the whole runtime fills it.

Scripts import Corten's modules by URL ([Choice 86](086-modules-by-url.md)), so a module's
URL names the runtime it links to: `App` serves each module that imports `corten` again under
`corten-handlers/`, linked to the handlers runtime, and serves every other file there as the
same file, so a copy's relative URLs (a sibling module, `new URL("./x.wasm", import.meta.url)`,
a JSON or CSS import) resolve. Such a page loads `handlers.js` and its modules from there. The
CSP, the answer's headers and a kept answer are the same as any page's. A navigation swap
names no runtime: the document keeps the one it loaded, and only the whole runtime navigates.
Both builds are served immutable; a `Pwa` precaches both runtimes, but nothing under
`corten-handlers/`, which it caches as a page first fetches it, so a handlers page whose
scripts were never fetched online does not run them offline (whether an app has a handlers
page is not known at startup, since the page says it as it renders).
Two earlier prototypes split the runtime and loaded the rest later.
[#3294 A page that uses only views and handlers loads the whole runtime: 19.2 KB brotli against Solid's 4.5 KB in a js-framework-benchmark entry (measured)](https://github.com/corten-run/corten/issues/3294)
loaded it on first use and missed a form a script submitted in the same turn;
[#3298 Measure a synchronous runtime core that defers everything but navigation and form handling](https://github.com/corten-run/corten/issues/3298)
kept forms ready but cost a page that used both parts another request and 1,507 bytes, and its
first patch 1.30 ms instead of 0.20. A declared build avoids both: nothing is deferred, and a
page that says it needs nothing else gets nothing else. Not chosen: refusing links and forms
on such a page (an earlier version of this choice), which work as plain HTML, so the refusal
kept pages from the smaller build for nothing, and what a component drew could be checked only
under `corten dev`, leaving a release build to serve a page its runtime could not run;
deciding as each page
renders by scanning its markup and its scripts' words (a first version of this choice), which
cost every rendered page 11% more instructions and the default error page 24% (`router_cost`,
against a counted budget of 0.5%) to help only pages with no link or form, none of which the
example apps have, and whose word scan of scripts could miss a path it did not read; a route
attribute (`html!` cannot see a route, so the compiler could check nothing); an app setting
(one page with a link would need the whole runtime for all).

Stands on: measured (`dist/handlers.js` 11,829 bytes, 4,911 gzipped and 4,395 Brotli 11, against
the whole runtime's 50,237, 18,321 and 16,563, at `a444d19843`, gzip at its default level 6
throughout, as the guides give it, and KB of 1,024 bytes; the whole runtime is 119 bytes, 64
gzipped and 80 Brotli larger than on `main` at `c5158b9719`, chiefly the error that names the
handlers runtime and the slot's mark for it ([Choice 86](086-modules-by-url.md)), and the
handlers build carries that Choice's hand-over to the first runtime, about 180 bytes, and the
fill of an empty submit key, 205); measured (the keyed js-framework-benchmark entry, by that
benchmark's own size run at its commit 6f78e67416: 57.5 KB uncompressed and 19.2 KB compressed
with the whole runtime of `6ab6a7d699`, 19.3 KB and 7.1 KB with the handlers runtime at
`87f8507229`, one run each, the same bytes as its server counts them, 58,847 and 19,634 bytes
against 19,771 and 7,240; about 7.7 KB with this build, estimated from the 638 more Brotli
bytes, not run again); measured (instructions a request, callgrind, three runs a side within 0.5
of each other, the test file of `c9ad61c2ae` on both sides: by `router_cost` in process, at
`c9ad61c2ae` against `main` at `c5158b9719`, the default error page 19,544.9 to 19,558.4 and a
rendered page 20,870.5 to 20,883.6, 13.4 and 13.1 more, and with the table made by a match that
names each build (`7a2f6c5171`, measured at `fa7491c5e1` once a side, not three times),
19,545.1 to 19,559.6 and 20,870.4 to 20,880.5, 14.5 and 10.1 more; with the head's tags
choosing the runtime's URL and the scripts' directory as each page is written (`22e59eaddf`),
19,565.0 and 20,891.5, 20.1 and 21.0 more, and with two thread-locals in place of the marks' one
cell (`c2773a3d50`), 22 and 23 more; on the error page, by function: 5.0 in the answer, whose
render clears and takes the byte of what the page asked beside where it wrote `<Corten />`, 3.0
in writing the head's tags, and 5.3 in `memcmp`, called from the request's code inlined into the
router's future the same 4 times a request on both sides (callgrind's callers split two deep),
each dearer on average by 1.3, so no comparison was added; by `asset_url_cost`, at `0809da59fb`
against `c5158b9719`, a page that says `<Corten />` and writes 16 URLs from its markup, each
made where it is written: a stylesheet's 17,679.6 a page to 17,745.6, 66.0 more, 2.9 a URL past
the page's own 18.9, and a script module's 17,350.7 to 17,684.9, 334.2 more, 19.7 a URL, the
first keeping the module's path and each after it noting it; with the URL's prefix a thin
reference to its `String` (the URL a word smaller, at `a444d19843`), 17,816.6 and 17,756.0, 71
more a page each; a loop of the app's own that writes one URL 100 times, a module's 106.9
instructions a URL to 143.1 (36.2 more) and a stylesheet's 126.5 to 143.5 (17.0 more), and 16
different modules' URLs, each the first of its path, 124.4 to 245.2, 120.8 more, the path kept
in the render's list; the same page with no URL written, which makes 17 such URLs, 16,221.7 to
16,220.7. The file's constant says whether it is a module (`40db385391`): against `84a62e7b0b`
on the same base, which asked each URL's path, the loop's module URL 148.7 to 141.6, its
stylesheet URL 158.3 to 147.3 and a first module URL 250.9 to 235.3. What a stylesheet's URL
still pays in the loop is the note, inlined into the loop's code though it does nothing for a
stylesheet: at `299b1cfe9f`, 147.3 with it and 131.4 with no note at all, 2.1 over `main`; with
the note after the write, 149.3; out of line behind a test of a field, 145.2; with the path
apart from the note, 146.2); measured (callgrind as above, at `9eed1188d8` against `19d2882733`:
a kept page 14,833 to 14,552, where the kept path does no less work, so the drop is code layout
and reads as unchanged; by the request-cost probe on a kept connection, `page` 28,508 to 28,525,
`page-public` 33,340 to 33,355, `page-browser` 206,177 to 206,215, `text` 14,753 to 14,754 and
`get` 13,365 to 13,373, all under the 0.5% budget, with the same allocations a request in each
and the same growth of live allocator bytes idle, 31,978,400 over 5,000 connections, in three
runs a side); measured (card-market's `render_cost` of the item page, which writes `req.asset`
URLs on a page that says `<Corten />`, release, ten alternating runs a side on one CPU, at
`0809da59fb` against `c5158b9719`, with a fixture of the 12 demo items repeated to 500:
rendering `<main>` 0.6 us in every run of both, the whole document 2.3 us median (2.3 to 2.4)
before and 2.3 us in every run after, a navigation's 2.2 us in every run of both, and the
document with Brotli 1,482 bytes before and 1,483 after, differences no larger than a run's
spread, which the tool's 0.1 us cannot resolve); measured (`size_of` on x86-64, at `9eed1188d8`
against `19d2882733`, a module's tags 56 to 88 and `Assets` 352 to 408; at `0aa1ebd0b7` against
`c5158b9719`, a test build with all features, the app's shared state 448 to 488, which holds
each build's runtime URL and scripts' directory (472 with the two directories alone); the three
one each per app and per module; and at `0809da59fb` against `c5158b9719`, by a test that holds
them to it, a file's constant 32 to 32 (four words, its owner a thin reference) and an asset's
URL 32 to 40; by their types, the thread-local a page's render clears at its start and reads at
its end 16 to 16, the byte of what it asked folded into it, and two new thread-locals, the
module paths a page wrote and the last of them, 32 and 16 bytes); measured (startup's walk back
along the imports, release, a generated graph of 2,000 modules of which 1,169 need the whole
runtime: 1.00 to 1.04 ms in three runs); measured (card-market in release, 20 alternating starts
a side, at `87f8507229` against `ae102c7b3a` merged with `main`: spawn to first answer, median
5.91 ms (5.48 to 10.51) before and 6.08 ms (5.69 to 7.21) after, startup reading each module's
imports as well, and resident memory two seconds idle, median 8,988 KB (8,860 to 9,052) and
8,992 KB (8,824 to 9,116)); measured (the watchlist smoke's handlers page loads only
`handlers.js`, whose `corten` module has only `keep` and `ready` and no `<corten-live>`; its
handler keeps state, draws rows from a view, says a typed event the page hears and imports a
module beside its script from `corten-handlers/`; its link, its form and a form a script adds
load as documents, and a form a script copies from a template posts the submit key the handlers
runtime filled (a build without the fill posted it empty and was refused, 422); a page with a
component's own `data-corten-read-again` and one with a `<corten-live>` written as raw HTML load
`handlers.js`, which hands each to the whole runtime; a second runtime a script loads there runs
nothing and its `keep()` gives the page's state, as does the handlers build an inline script
imports before or after the whole one; a page with a form that says `<Corten />` sends a form a
script submits as a patch in the same turn; a call the handlers runtime has no export for says
to write the module's URL with `req.asset` in the page's markup; in Chromium, Firefox and
WebKit, on `0aa1ebd0b7`, and the dev smoke's warnings of a hand-over and of a `<corten-live>` a
script draws there); measured (a router test, on `0b77ebe5ec` and against `223a1735a0`: a
document whose body formats a module's URL before its markup and a page component that gives its
layout one as a prop get the whole runtime, and with a module that needs only the handlers build
keep it; on `223a1735a0`, which set the bit as the document's markup started, both got the
handlers runtime; a page rendered inside another's render, a component that calls `req.page`,
takes the marks its `<Corten />` left, so the outer page fails, at `22e59eaddf`, with an error
that says its head has no `<Corten />` or a page was rendered inside this one at `476f35e421`,
where with the marks read and left in place it rendered with its head's tags at the inner page's
place); value (fewer bytes for the pages that need fewer features, Values 1, for about 13
instructions on each rendered page that does not say so, under a tenth of a percent, and 13 on
the default error page: the byte of what the page asked, the build's entry in the head's tags
and comparisons that read other bytes; about 20 a URL when the markup writes a module's URL 16
times, the first keeping its path and the rest noting it, and 121 the first time a page writes
each module's URL in a loop, with no lookup either way; 3 for a stylesheet's or an image's URL
in markup, which notes nothing; in a loop that writes one URL many times, 36 a module's URL and
17 another file's, the note inlined into the loop).

Revisit when: an app's handlers-only page needs a feature of the whole runtime its author did
not see coming (a report), which would ask for a build between the two; the whole runtime
comes within 2 KB (Brotli 11) of the handlers build, so one file would do again.

Last checked: 2026-12-16 at `fa7491c5e1`, `router_cost` once a side and the router tests, at
`c9ad61c2ae` `router_cost` three times a side, at `0aa1ebd0b7` the `size_of` of the
app's shared state and the smoke tests, at `0809da59fb` `asset_url_cost`, `render_cost` and the
`size_of` of a file's URL and constant, and at `a444d19843` the sizes; 2026-12-16 at
`299b1cfe9f`, the loop variants of the note; 2026-12-15 at `0b77ebe5ec`, the router tests;
2026-12-15 at `9eed1188d8`, the request-cost probe and the other `size_of` figures; 2026-12-15
at `099b9047a1`, the import walk; 2026-12-15 at `87f8507229`, startup, memory and the jsfb
entry.
