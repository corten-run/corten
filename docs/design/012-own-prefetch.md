# <a id="choice-own-prefetch"></a>**The runtime prefetches links itself, not with Speculation Rules or `rel="prefetch"`.**

[Back to the design index](../design.md#choices)

A
navigation the runtime makes asks with `corten: nav` and gets the title, head tags and
`<main>`, a fraction of the document (all but the one after a write, which is never
prefetched). A Speculation Rules prefetch and a `rel="prefetch"` both fetch the whole document,
sent without `corten: nav`, and answers vary on that header (`Vary: corten, accept`), so the
runtime's request does not take what they fetched: Chromium keeps either in the HTTP cache and
Firefox a `rel="prefetch"`, and each asks again with the document's `ETag`, which the runtime's
answer does not share (Firefox and WebKit sent no Speculation Rules prefetch, and WebKit no
`rel="prefetch"`). Either would download more and still leave the runtime's navigation to fetch
again. Speculation Rules would fit where the browser navigates anyway (full page loads,
browsers without the Navigation API), and the runtime would drop its own once a
prefetch can be asked with the runtime's headers and answer its `fetch`. A prefetch says what
it is with `Purpose: prefetch`, the name Chromium sent before `Sec-Purpose` and server code
already reads (Laravel's `Request::prefetch`), since a script may not set a `Sec-` header.
Only a debug build reads it, to name a slow page; it is sent in a release build too, a few
bytes a hover, so an app's logs can tell what a hover cost. A prefetch the visitor then clicks
is the visit, with no further request, so a server answers it as it answers a click. It cannot
tell which prefetches were followed, so visits are counted in the browser, not from the
requests a server sees, with the header or without. The header goes
when the runtime's prefetch becomes the browser's own, which sends `Sec-Purpose` itself.
Which URLs are prefetched is the route's to say (`prefetch = false`, or a function of the
route), not the handler's: a link to a costly
URL then sends nothing on a hover, where a handler that refused a prefetch (a `204`) would
still be asked, and a cache or a browser's own prefetch could hand that `204` to the click.

Stands on: platform (a Speculation Rules or `rel="prefetch"` response is the whole document,
fetched without the header answers vary on, so the runtime's `fetch` asks again: Chromium and
Firefox revalidate what they kept, and WebKit sent neither); reasoned (either would download
more and still leave the navigation to fetch again).

Revisit when: a browser's own prefetch can be asked with the runtime's headers and answer its
`fetch`; the runtime's prefetch then goes, and `Purpose: prefetch` with it, since the browser
sends `Sec-Purpose`.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a link prefetch in Chromium and Firefox and a Speculation Rules prefetch in Chromium,
neither in WebKit. With `Vary: corten`, a subsequent `fetch` with `corten: nav` reached the server
in every case, with the tag where there was a prefetch;
2026-11-06, each prefetch the engine sends and a `fetch` with `corten: nav` after
it, probed in Chromium 156, Firefox 157 and WebKit 27.2.
