# <a id="choice-no-page-snapshot"></a>**The runtime keeps no copy of the pages it drew: Back, forward and a return to a `Public` page are the browser's HTTP cache, which the runtime asks to check with the server after a write.**

[Back to the design index](../design.md#choices)

The runtime asks for a page, on a link, on Back and forward and on a hover's prefetch, with a
plain `fetch`, and the answer to it is a normal HTTP answer: a `Public` route's goes out
`private` with the route's `max-age` and `stale-while-revalidate`, and varies on `corten`,
`accept`, `cookie` and `accept-encoding` (with `accept-language` where the app has messages,
unless the handler took the locale from the URL), never on `Purpose`. So the browser's own
cache already does what a page snapshot in the runtime would ([Back and forward always wait on
a full server read, so a public page left a moment ago cannot be shown at once and read
again](https://github.com/corten-run/corten/issues/3484)): within the page's `max-age` it is
drawn at once with no request, and within `stale-while-revalidate` after that the kept copy is
drawn at once while the browser revalidates it for the next visit. What it keeps fails closed
as HTTP does: a page that is not `Public` is `private, no-cache` and asked for again, and so is
a `Public` answer to a request with a cookie. A kept one varies on `cookie`, so Chromium and
Firefox ask again after a cookie changes. WebKit does not match `Vary: cookie` for a cookie a
script or the test harness set, and shows the copy kept before it until its `max-age` ends;
a cookie the server sets at a sign-in is expected to be the same there, which was not
measured. That copy is what a `Public` handler made for a request with no credentials, which
by its type reads none of Corten's inputs about who is asking (an extractor of the app's own
reads there only when the app marks it `Anonymous`, the app vouching for it), so it holds
nothing private. A runtime snapshot would be a second cache beside the browser's, with a key,
lifetime, bound and drop rules of its own that the server could no longer set per answer, and
a second way for an app to say how long a page may be shown.

A write changes that for the visitor who sent it. Once a write the runtime sent (a
`data-patch` form) goes out, whatever answers it (a page, a patch, a redirect, a `204` or
`205` with nothing to draw, a failure, or nothing, when a navigation cuts it off), the runtime's
next read of each page, a navigation's or a prefetch's, is a `fetch` with
`cache: "no-cache"`: the browser asks the server with the tag it kept (a 304 when the page is
unchanged) and keeps the answer, and a later read of that page takes the copy it refreshed.
The runtime counts a write where it already drops the pages it prefetched, as it is sent and as
its answer comes, since any write can change any page. It keeps only which pages it has read
since (by URL and `corten` header, at most 64, past which it asks again), not their answers,
and only a page's answer counts (one with `corten-page`, `corten-shell` or `corten-location`,
not a proxy's `204` to a prefetch, which leaves the kept page as it was). No read counts, and
none read before does either, while the write's change may still be on its way (a write a
navigation cut off, one that failed on its way, or one whose page is not drawn yet). This is
that issue's fourth requirement for a write.

The HTTP cache outlives a document, so a write whose answer loads a new document in full (a
page in another layout, on the write's own answer or on the page it redirects to, as a sign-in
that changes the header may) would leave the next document's first link to a `Public` page kept
before the write taking that copy. A document that has sent a write and loads a page in full
leaves a mark in session storage, as it already keeps a notice that page did not draw, and the
document that loads starts as one that wrote. Naming this path as an exception beside the plain
post was the other choice; the mark was taken because it is a few lines of the runtime and the
case it closes is a sign-in, the one most likely to change what a page shows. It is left by any
full load the runtime starts after a write, not only the write's own, which at worst asks the
server once more for each page. A write the runtime did not send leaves no mark. An aborted
fetch leaves no answer a cache may reuse for it (RFC 9111 section 3.3), so a read a write cuts
off needs nothing more. It costs the visitor who wrote one conditional request for each page
they return to, and costs nothing to a visit with no write.

Not built, from that issue's requirements: an opt-in per route with a key, lifetime and bound of
its own (1 and 2), since `Public` with `max_age` and `stale_while_revalidate` is that opt-in
and the browser's cache keys, times and bounds it; and showing the page as last drawn, marking
`main` `aria-busy` and swapping a fresh read in over it on the same visit (3). Within
`stale-while-revalidate` the browser already shows the kept copy at once and reads a fresh one
for the next visit. Swapping that read in on the same visit would ask the server on every
return, within `max-age` too, where a return now costs it nothing, take two fetches (one that
may only read the cache, `force-cache`, then one that asks) and two draws of `<main>` per
return, and redraw the page under a visitor who has started reading, after the runtime has put
back their scroll and focus (requirement 5 keeps those). A page that must not be shown old
says so with a shorter `max_age` or by not being `Public`.

Measured on card-market's `Public` category pages (`public, max-age=60,
stale-while-revalidate=600`), each request to a page delayed 700 ms by a counting proxy, in a
profile on disk with no service worker; "read" is a request that reached the server:

| Case | Chromium | Firefox | WebKit |
| --- | --- | --- | --- |
| Back, forward, a link back, within `max-age` | no read, 1-2 ms | no read, 2-5 ms | no read, 1 ms |
| Back past `max-age`, within `stale-while-revalidate` | drawn in 3 ms, one revalidation (304) | drawn in 8 ms, one revalidation (304) | drawn in 4 ms, one revalidation (304) |
| Back to a private page (`no-cache`) | read (304), 707 ms | read (304), 708 ms | read (304), 705 ms |
| Back to a `Public` page after a cookie is set | read (304), 706 ms | read (304), 707 ms | no read, 1-2 ms |
| Back to the page first loaded in full | read, 711 ms | read, 707 ms | read, 703 ms |
| Hover prefetch, then the click | no further read, 49 ms | no further read, 38 ms | no further read, 45 ms |
| Hover prefetch, a link to it 11 s later (the runtime's entry gone) | no read, 2 ms | no read, 6 ms | no read, 3 ms |

WebKit asks again for every such `fetch` while a service worker controls the page and does not
answer it (card-market's PWA worker leaves these to the network: 2 reads of 2 at each step
measured, and 3 of 3 with a minimal worker that answers only navigations), and in Playwright's
ephemeral contexts it sent every read to the server with no tag, which is taken to mean it
keeps no HTTP cache there (inferred from those requests, not read from WebKit's code). So the
smoke runs each engine in a profile on disk and WebKit without the worker. Chromium and Firefox
reuse under the worker. The card-market smoke checks the write in each engine the same way, on
its own `Public` pages: after a `data-patch` post that redirects, and after one answered
`204`, Back to the page kept before it reaches the server once, and the next Back does not;
and after a write in a document a navigation to another layout loaded in full, a link to a
page kept before it, from the document a second such navigation loads, reaches the server
once, and the next link does not.

Applications asking to seed, await or watch the runtime's prefetch ([Expose bounded
navigation-prefetch readiness and reuse to
applications](https://github.com/corten-run/corten/issues/3483)) are covered as far as anything
measured: a tap while the prefetch is still on its way is answered by that request. Driven with
Playwright's `page.tap` on a link in a context with `hasTouch` (its `touchstart` starts the
prefetch, then the click), the page's request held 700 ms by `page.route`, three times in each
of Chromium, Firefox and WebKit, the server counted one request, the prefetch's, every time,
and the page was drawn in the same document 770 to 773 ms after the tap in Chromium, 771 to
779 in Firefox and 951 to 1,009 in WebKit, and a `Public` page prefetched stays in the HTTP cache for its `max-age`
after the runtime drops its 10-second entry (the table's last row). The reporter's duplicate
request was not reproduced. The runtime's code shows where a tap reads twice: without the
Navigation API, `prefetch` returns before it fetches (`if (!("navigation" in window)) return`)
and the click is a full load; outside `FULL && ALONE` (the handlers-only runtime, or a second
runtime on the page) nothing prefetches or takes the click; and before the first document's
`load`, a `touchstart` already prefetches while the runtime leaves the click to the browser, a
full load that asks again, which fits a tap shortly after first paint. That last one was read
from the code, not measured. Nothing measured needs an API to put a page in or to watch one,
and an app that rendered a page's data cannot vouch for the runtime's answer for it, so none
is added.

What this does not do: it never swaps a fresh read in over the copy it drew (the revalidated
answer is the next visit's); the first Back to a page loaded in full reads it (the document
the browser kept is another variant, `Vary: corten`); a request with any cookie but the time
zone's (a signed-in visitor, a site that sets a session cookie for everyone) gets no reuse of
a `Public` page; and a write the runtime did not send (a plain post, which starts a new
document, a script's own `fetch`, another tab's or another visitor's) leaves a kept `Public`
page shown until its `max-age` ends, as the route said it may (in WebKit a sign-in that is
not a `data-patch` form too). So does a full load the runtime does not start after a write
(the browser's reload, a `data-reload` link, Back to a page the runtime replaced in full): it
starts without the session mark, so its reads take the kept copy; keeping the mark for
the whole tab would close it at the cost of one revalidation per page in every later
document. So, too, does a revalidation the browser began before a write and
stores after it. The runtime has a race of the same kind: a read of a page it sent before a
write, still on its way when the first read after the write is stored, may be stored after it,
and the next read of that page, which counts the page as read, then takes the older copy. Both
need a read of the same page on its way across a write; closing them would mean asking the
server on every read after a write.

The document itself is the browser's to keep (its back/forward cache), and the browser asks only
the answer it loaded the document from. So where the document holds an answer nothing may keep
(`NoStore`) that the runtime drew, the runtime empties it as the visitor leaves, once the app's
own listeners for that have run, and loads the page again when it is shown again; a prefetched
page is dropped as the visitor leaves any document, and a `NoStore` answer that arrives in a
document left since it was asked for is not drawn. A page that says nothing of the kind is kept
as before, also in the place of one that did, unless such an answer drew something beside
`<main>`, which nothing after it is sure to replace. It costs a visitor who comes back to such a
page one read of it and what they typed there, as Firefox costs them for one loaded in full. The
emptied document stays as tall as the page was, so the reload puts back their place.
A document Firefox kept is also loaded again when its history entry is not the page it shows, which
is Firefox's own fault on a Back by several pages at once (seen with the runtime blocked too): the
page asked for comes without what was typed in it, where the wrong page would have stayed.
Not built: emptying it only as it is shown again (Firefox showed the old page for a frame in one
of five returns measured on a screen), keeping the document out of the browser's cache (no way to
do so works in each engine, and it would cost the ordinary pages drawn into it), and loading
such a page in full (it reads the page twice, and does not cover a patch). What a script draws
from its own `fetch` or a stream is not counted, as the browser does not count it either.

A write that changed a cookie, or may have ([Choice 15](015-corten-answer-headers.md)), makes
every page drawn before it one the server is asked for again, for the visitor may be another. The
browser would show those in two ways: the document it kept, or, where it kept none, a new one
made from the answer it still has (its HTTP cache), which Back takes without asking whatever the
answer's `no-cache` says. So such a write leaves a mark in local storage, its time with a random
part, new each time. A document knows the mark its layout was drawn under and compares it as it is
shown again. One made again looks for its address, since that is what the browser keeps an answer
by, among those of the pages drawn under the mark, layout included, which the tab's session
storage holds. Where that says the page is from before, it is taken off the document and opened
anew in its entry's place ([Choice 20](020-layout-reads.md)), as a reload would put back in
Firefox what was typed. The page opened is a navigation of its own, not one made again, so it asks
once, whatever other tabs write meanwhile.

The mark is the origin's, not the tab's, as cookies are: a write in one tab makes the pages the
other tabs drew before it ask too, one conditional request each on the way back, and what was typed
there is gone. A document Firefox kept goes on reading the session storage as it was when it was
left (measured), and local storage as it is, so the mark could not be in the first alone. What is
not known counts as drawn before: an address past the last 100, a page asked for before the mark
was left and drawn after it, and, where the browser refuses the storage, each page in another
document, with or without a write. When a page was asked for is told by the clock the mark is by:
`performance.timeOrigin` is by one Firefox sets as it starts, so once the machine's clock was moved
forward each page would look older than the mark. Where that clock is set back, the pages drawn
until it passes the mark ask. Where a script cleared the mark, a document that saw it leaves a new
one as it is left itself. A page with the handlers runtime does
the same. Before the first such write, or the first page after a write that names someone else,
there is no mark, and pages come back as they were left.

Its limits: a document that did not send the write learns of it only as it is shown again, so a
kept one can be on the screen for a frame in Firefox, and one made again is drawn before a module
script runs: a small page was there for one or two frames in Firefox (5 to 19 ms) and one in
WebKit (3 and 4 ms), and none in Chromium, with the runtime in the browser's cache; without it,
for as long as the runtime takes to come. A write by a form the browser sends itself, or by a
script's own `fetch`, leaves no mark. A page opened by a link that cuts the write off counts as
drawn after it, since the mark is left first: always where the runtime follows the link, and in 47
of 72 tries in Firefox where the browser does. Where local storage has no room, the session storage
tells the tab that wrote alone and another tab asks nothing; where neither has room only the
document that wrote asks.
And since the page opened is a navigation, one sent with a `max-age` of its own can still come from
the browser's cache until that has passed. It costs the whole runtime 1,225 bytes and the handlers
runtime 1,340 before compression.
Not built: a mark in the document alone, which a document made again does not have, and which
leaves out a page left before the document that sent the write; a count for each tab, which needs
a name for the tab and leaves out a write in another; `Vary: cookie` on each page
(Chromium and Firefox then ask on every Back to a document they did not keep, with no cookie
changed, and WebKit on none, measured); `no-store` on each page, or `Clear-Site-Data`, which cost
every Back or every asset; and an inline script in each page's head that hides one made again
before it is drawn, which every page and its CSP would carry for those frames.

Stands on: measured (the table, card-market at `6249a56f60`, each case once per engine in
a profile on disk, and every case again in Playwright's ephemeral Chromium and Firefox contexts
and under card-market's service worker with the same reads; the writes and the tap at the
commits below, the write, the `204` write and the write before a full load once per engine by
the smoke, and the tap three times per engine; Back to a document made again, in the three
engines, with the server's requests counted, also in WebKit's ephemeral contexts, where the
runtime's own reads carry no tag; its frames in five returns in Firefox, two in WebKit and two in
Chromium, against a debug build of the watchlist on one Linux machine); platform (`fetch` in its default mode follows RFC 9111 and
RFC 5861 in Chromium and Firefox, under a service worker too, and in WebKit with no worker,
which does not match `Vary: cookie` for a cookie a script or the test harness set; the Fetch
standard's `no-cache` mode sends a conditional request and stores what it gets; RFC 9111
section 3.3 on an incomplete answer); reasoned (a snapshot in the runtime would be a second
cache with rules of its own, keyed apart from the cookie that decides what a visitor may see;
a kept `Public` answer holds nothing private because its handler cannot read who is asking
through Corten's inputs; WebKit treats a cookie the server sets as it does one a script sets;
WebKit keeps no HTTP cache in Playwright's ephemeral contexts, inferred from the requests it
sends there; a write whose answer loads a page in full is shown by the same smoke case as any
other full load after a write, since both leave the same mark; a tap before `load` reads
twice; a swap on the same visit costs what is said above);
value (standards first, build only what the platform lacks, and one way to say how long a page
may be shown, Values 2 and 5, a small surface, Value 6, and correctness and privacy ahead of
speed in the order: the visitor who wrote pays one conditional request a page rather than see
what they wrote missing).

Revisit when: a browser lets a page say that what it keeps of the pages before a write is not to
be shown (the mark goes); the frame a page made again is on the screen is
shown to matter to an app (the script in its head is weighed again); an engine the repository's
Playwright runs sends the runtime's `fetch` to the
server within a `Public` page's `max-age` in a profile on disk with no service worker, or
does not after a write (the card-market smoke checks Back in each); an app measures a need to
show a stale page and swap the server's fresh read in over it on the same visit; the
conditional reads after a write are shown to cost an app's users (a visitor who writes often
and returns to costly pages); WebKit's reads under a service worker are shown to cost a PWA's
users in a measured app; an app measures a duplicate request the prefetch should have
answered; or a `Public` answer could hold something of one visitor's.

Last checked: 2026-12-19, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), the table against card-market at `6249a56f60`, the tap at `a0e252592b`, and the
write, the `204` write and the write before a full load at `389cfbc10d`; 2026-12-25, in
Chromium 161, Firefox 162 and WebKit revision 2413 (Playwright 1.66.1 on Linux), Back to a page
drawn before a write.
