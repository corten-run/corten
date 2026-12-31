# <a id="choice-corten-answer-headers"></a>**An answer to the runtime says what it is with `corten-*` headers, not `Location`, a media type or `ETag`.**

[Back to the design index](../design.md#choices)

Only the runtime reads them, on answers to its own requests
([Choice 11](011-corten-request-header.md)), and nothing outside the framework may depend on
them. A navigation sent somewhere else within the app is a redirect with `Location` (a 303, or a
301 from `req.moved`): `fetch` follows it, and the runtime reads where it went from
`response.url`. Three cases go in `corten-location` instead, and the runtime navigates there
itself: a place on a page (`#id`), which `fetch` drops from `response.url`; an absolute address,
which may be another origin `fetch` refuses (the CSP's `connect-src`, else CORS); and a form
patch sent somewhere after its write, which is a new page loaded whole so its layout is drawn
again, where a followed 303 would fetch it with the patch's own `corten: action`.
`redirect: "manual"` cannot hand the runtime the place instead, since it gives an opaque response
with no `Location`. A form sent on to another handler (`req.resend_to`) is the one write answered
with `Location`: a 307, which `fetch` follows with the same body, since only a redirect the browser
follows keeps it; where it went does not matter, as its answer is drawn as the write's own. A
swap (`corten-page`) and a patch (`corten-patch`) are both `text/html`, and, as in [Choice 11](011-corten-request-header.md), a
media type parameter of Corten's own would mix into content negotiation; a document a cache
handed to a navigation fetch by mistake carries neither, so the runtime loads the URL in full. It
does that by a navigation of the browser's own, before the address changes, so the page left and
the page loaded are two documents and Back between them is the browser's own
([#3711 Back pressed before a page's load event changes the address but leaves the old page on screen, because the runtime skips a same-document traversal until load](https://github.com/corten-run/corten/issues/3711)).
An address that differs by its fragment alone is reloaded instead, as such a navigation would stay in the
document. So is one whose fetch failed after a write: a reload asks the server, where a
navigation could be answered with the HTTP cache's copy from before the write.
`corten-shell` is the key of the page around `<main>`, compared with the one the page loaded
with, not a validator of the answer, so it is not an `ETag`, which caches and conditional
requests read (a page's `ETag` is its body's, beside it). `corten-notice` hands the runtime a
redirect's notice (`req.redirect_with_notice`) the page it swaps in (a navigation's answer, or
the document after a write) did not draw, which it dispatches as `corten:notice`; the notice
itself rides to the page in the `__Host-corten-notice` cookie, since `fetch` follows the redirect
(in `corten-notice`, read only without `Sec-Fetch-Site`, for a write from a plain `http://`
origin off loopback, which refuses a `Secure` cookie; never with `Policy::hsts`). Corten would
move to `Location` once `fetch` can read a redirect's target without following it, except for
a write sent with its progress by `XMLHttpRequest` ([Choice 29](029-upload-xhr.md)), which
cannot read it either and keeps `corten-location` until it is sent by `fetch`. The runtime
sends `corten-notice` back, with the page's path, when a page it swapped in reads itself again
(`ReadAgain`): the cookie is gone by then, and without the notice the read would differ from the
page on screen and replace it, losing what the user typed. Only a `GET` for that path not from
another site is read for it, and its answer varies by it. For a page it loads in full in place of
one that drew the notice ([Choice 20](020-layout-reads.md)), a load no header can be sent with, it
writes the cookie again, with the page's path as it is where the server writes its hash.

`corten-cookies` says that the answer to a form changed a cookie the browser sends, which may
have signed someone in or out: `fetch` hides `Set-Cookie` from a script, and no standard header
says it. `Clear-Site-Data: "cookies"` clears them rather than reporting a change, and counts as
one here. The value of each cookie set is compared with the request's, so a session sent again as
it was with a later expiry, and a notice, say nothing; one that removes the cookie (`Max-Age` of
zero or less, an `Expires` that has passed) is a change when the request had it, and one whose
expiry cannot be read always is: a browser may read it otherwise, and a change too many costs one
full load. The header names no cookie. It goes with every form's answer, since the server does not
know what the layout on screen holds; the runtime uses it only while that layout may hold a stream
([Choice 20](020-layout-reads.md)). A write a navigation cut off, or whose answer `fetch` refused
(the network failed, or a redirect led to another site), counts as one that changed a cookie, since
its answer was not read, and so does one whose answer came by a redirect `fetch` follows
(`req.resend_to`, or one the handler makes itself), since what the redirect said is lost. Where that
redirect led to a page of a `GET` (`corten-page: 1`), its error page too, that page itself loads in
full. A form sent on is answered as the write it is, and the page after it does; its error page says
`corten-page: write`, since it is no page at an address. The header takes about 300 more
instructions (1.7%) for a small patch or a write's own page. A patch that sets a
cookie, whose value it compares, takes about 2,300 more (10%) and one more allocation than before
0.7.1, most of it for this. A cookie set by a
Tower layer around the app (`App::layer`) or by the error page itself is added after this, an
API's answer is made without the mode, and the answer of a route that says `without(error_pages)`
goes out as it was made, so none of the four is seen. Such a route's handler takes no `Req`, so
it draws nothing for a form of the runtime's: a cookie there is a middleware's or a JSON answer's.
Nor is a cookie seen that the answer of a `without(same_origin)` route removes, since the route
gets the request without its cookies, nor one a relay that says `unchecked_origin` removes, whose
cookies its handler alone finds; one it sets always counts as changed.

Stands on: platform (`fetch` follows a 303 itself, drops the fragment from `response.url` and
refuses another origin the CSP's `connect-src` or CORS does not allow, and `redirect: "manual"`
gives an opaque response with no `Location`); reasoned (a followed redirect keeps the patch's
mode header, and a media type parameter would mix into content negotiation, as in
[Choice 11](011-corten-request-header.md)); platform (`fetch` gives a script no `Set-Cookie`,
and the Cookie Store API's `change` event says nothing of an `HttpOnly` cookie); measured
(callgrind, the shipped release profile, one round: a small patch goes from 18,725 to 19,037
instructions and a write's own page from 20,301 to 20,635; the request-cost kit's
`patch-cookie`, three runs each: 23,631 instructions and 16 allocations at `59e7abfc65`, before
0.7.1's changes, and 25,889 and 17 at `b3b0f3d4a8`).

Revisit when: `fetch` in a browser can read a redirect's target without following it, when the
three cases that use `corten-location` move to `Location`; or a browser tells a page that a
cookie no script may read changed, when `corten-cookies` goes. The open proposal that would show
`Location` on a manual redirect, [whatwg/fetch#1946 Fetch
Posture](https://github.com/whatwg/fetch/issues/1946), is for runtimes outside the browser and
leaves browsers as they are.

Last checked: 2026-12-25, in Chromium, Firefox and WebKit (Playwright 1.66.1), a missing page
header, a shell change and a fetch failure used separate documents when their target address
differed, while a fragment-only target committed and reloaded. A same-document traversal before
load reloaded in full, and the focused history smoke passed the new cases in all three engines;
2026-12-23, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), an answer that set an `HttpOnly` cookie and one a script may read: `fetch` showed no
`Set-Cookie`, and `cookieStore`'s `change` named only the second; 2026-12-25, the first two
counts, on `7b9cb39905` and with the header added to it; 2026-12-26, `patch-cookie`, at
`59e7abfc65` and `b3b0f3d4a8`; 2026-12-14, in Chromium 160,
Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a followed 303 lost its fragment from `response.url`. A manual one gave `opaqueredirect`,
status 0 and no `Location`;
2026-11-06, a 303 followed with its fragment dropped, refused across origins
without CORS, and opaque with `redirect: "manual"`, probed in Chromium 156, Firefox 157 and
WebKit 27.2; 2026-11-06, the Fetch Posture proposal, read at `62eb57f7`.
