# <a id="choice-whole-pages"></a>**A page is sent whole, not streamed in parts.**

[Back to the design index](../design.md#choices)

Streaming a slow section later in the same
response sends the status and headers before that section exists, so a failure in it can no
longer become an error page or a redirect; and with the data fetched together (`tokio::join!`)
and rendering in microseconds, the most it saves is the slowest source's wait. Two ways place a
part streamed later with HTML alone, with JavaScript off. Chromium's out-of-order streaming
(Declarative Partial Updates, on by default since Chrome 150) places it anywhere in the page's
own markup: a `<?start name>` processing instruction marks its place, a fallback up to `<?end>`,
and a `<template for>` sent later replaces that. Firefox and WebKit parse the marker as a comment
and leave the template inert, so there the fallback stays and the part never shows. Only Chromium
lets a script parse a stream into the page as the parser does (the streaming setters, including
`streamHTMLUnsafe`), now without a flag. In the other two engines the runtime's navigations, which
swap `<main>` in from a fetched answer, could not place a part that comes later without a script
of their own doing what the parser does. Declarative shadow DOM, in all three, places it only at
a slot: a `<slot name>` in a `<template shadowrootmode="open">` shows its fallback, and an
element with that `slot` sent later as a child of the same host replaces it. With the whole page
in the shadow root, the page is out of the document's reach: `document.getElementById` does not
find its elements, a `#fragment` link does not scroll to one, and the document's stylesheets do
not apply (a label's `for` still works). With only a layout in the shadow root (a default slot
for the page and a named one for the part) the page, as the host's own children, keeps its ids,
fragment links and styles, but the part can go only where that layout put a slot: its place and
every element around it are in the shadow tree, which the document's stylesheets and ids do not
reach, and it must be a child of the host, which stays open until the part arrives, so the page's
markup after it waits inside that element. A part sent inside the page's own markup (a cell of a
grid in `<main>`) is not placed: it stays where it is sent and the slot keeps its fallback. So no
page of Corten's is in a shadow root or streamed in parts. A part that is slow and optional is
drawn waiting and read once the page is on the screen (`ReadAgain::now`, answered by the page's
own handler with `req.patch_or_with`), anywhere in the page, in every engine, after a full load
and a navigation alike; where no read brings it, its waiting line links to the page with it read
in ([Choice 44](044-slow-part-link.md)).

Reopened by
[#1483 One handler answers a page and its slow part: ReadAgain::now and Req::patch_or_with](https://github.com/corten-run/corten/pull/1483),
since Chromium now places a part streamed out of order inside the page's own markup, which was
this Choice's Revisit-when, and kept: in one engine of three it would be a second way to bring
a slow part (Values 5) that, without a script, Firefox and WebKit never show (Values 3, which
the waiting line's link meets in all three), and that the runtime would have to apply itself
in those engines and on its own navigations, a script in every page's runtime for what the
platform does not yet do (Values 1 and 2); and the part would still cost the page its status
and headers.

Stands on: bet (a page's sources are fetched together and the slowest is rarely slow enough for a
part sent later to be worth its costs); measured (an uncompressed, untagged whole item page request
takes 47 µs of CPU in the server benchmark, median of three load passes); platform (with
JavaScript off, Chromium 160 applies a `<template for>` sent later to a `<?start name>` range
inside the page's own markup, and Firefox 162 and WebKit 27.2 do not, keeping its fallback;
only Chromium has the streaming setters on by default;
a slot in a declarative shadow root shows its fallback until a child of its host for it
arrives later in the response; a shadow root keeps the document's ids, fragments and
stylesheets out of what it holds; an element for the slot sent elsewhere is not placed);
reasoned (the status and headers go before a streamed part exists, so its failure cannot
become an error page or a redirect); value (a page works without a script, Values 3, where a
part a script places would land at the end of the page without one, a part streamed with
`<template for>` never shows in two engines, and a page in a shadow root would lose its ids,
links and styles).

Revisit when: Firefox and WebKit apply `<template for>` by default and every engine has a
streaming setter on by default, so a full load and a navigation alike could place a part
streamed later without a script of Corten's own; then a part in the page's response is weighed
against its status and headers, and against a part read once the page is on the screen. Or an
app measures a first paint that streaming would bring forward by more than a part read once
the page is on the screen does.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), `node scripts/dsd-probe.mjs` again, with the same slot, id, style and fragment results.
Only Chromium applied `<template for>` with scripting off. It exposed the streaming setters
without a flag, and writing to `streamHTMLUnsafe()` produced a paragraph;
2026-11-16 for `<template for>` and declarative shadow DOM (the whole page in the
shadow root, a layout's slots, a part sent inside the page's cell), in Chromium 156 with and
without `--enable-experimental-web-platform-features`, Firefox 157 and WebKit 27.2 (Playwright
1.64.1, JavaScript off for placing the part, on for the rest), by `node scripts/dsd-probe.mjs`
at `a1436d473`, and [Chrome 150's release notes](https://developer.chrome.com/release-notes/150) for
`<template for>` on by default; 2026-11-06 for the item page's time, round
r16, three load passes, on `eea6adb`.
