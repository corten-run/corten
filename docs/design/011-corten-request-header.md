# <a id="choice-corten-request-header"></a>**A request says what it is with a `corten` header, not `Accept` or `Sec-Fetch-*`.**

[Back to the design index](../design.md#choices)

A
navigation and an action both answer HTML, so no registered media type tells them apart, and
`Accept` already chooses the format: `application/json` asks for a page's data
(`Mode::Data`). Carrying the mode there too would need a media type parameter of Corten's own
(`text/html;corten=nav`), as private as a header but mixed into the format choice that data
clients, caches and proxies read as content negotiation. `Sec-Fetch-Mode` and `Sec-Fetch-Dest`
tell a navigation from a `fetch` but not a navigation from an action, a script cannot set
them, and data clients do not send them. With a header of its own, its absence is the safe
answer: a browser request without it (and not asking for JSON) gets the whole document, as a
browser without JavaScript needs. The page the runtime fetches whole after a write asks with
`corten: page`: it is the whole document too, but a redirect to a place or to another site is
named to it in `corten-location`, as to a navigation, since `fetch` follows a 303 without its
`#id` and cannot read another origin's answer. So a redirect varies on `corten`, and an
answer to that fetch is the browser's alone, as a navigation's is. The mode would move to a
standard header that says "part of a page" and that a script may set.

A write the runtime sends also says that it draws its own page whole
([Choice 66](066-write-own-page-whole.md)), and says it in the standard header for that, as an
HTTP preference (RFC 7240): `Prefer: corten-draws=whole`. A preference is what this is, one the
server may ignore, and RFC 7240 has a server that does not know one ignore it, which is the
deploy crossing both ways: a runtime from before (a tab open across a deploy) sends none and gets
`<main>` alone, an answer it draws, and a server from before reads the request as it did. A
header of Corten's own (`corten-draws: whole`, as this was first written) would do the same, and
a new value of `corten` would not, since a server that does not know a value of `corten` reads
the request as a whole document's. Not `return=representation`: it asks for the resource's state
after a successful request, where a refused form (422) is the answer that most needs the whole
page, and `<main>` and the whole document are both representations of the page; what the runtime
says is what it can draw, so the preference is one Corten names. It is not in RFC 7240's registry
(a specification is required, and an unregistered preference is ignored as an unknown one is,
as the RFC's own examples show); neither is `corten`. Weighed and not a reason against it: it adds
no CORS preflight, since `Prefer` is not a safelisted header but `corten` beside it is not either,
so a submit to another origin was preflighted already (and the app's pages refuse cross-site
writes); an intermediary may act on a preference it defines (`respond-async`), not on one it does
not know; the server reads it only for a write the runtime sent: the line the runtime sends,
`corten-draws=whole` alone, is compared whole, which costs a write no more than looking up a
header of its own did (a patch took 62 instructions less, within the runs' range), and any other
line is split at the commas and semicolons outside quotes (`cache::split_unquoted`, as
`Cache-Control` is read), about 820 instructions more
([Choice 66](066-write-own-page-whole.md) has the numbers). No `Preference-Applied` is sent: RFC
7240 (3) keeps it for when it is not apparent whether a preference was applied, and here the
answer says what it is (`corten-shell` and no `corten-page` on a whole page, `corten-page` on
every `<main>`, a navigation's too, as the runtime reads them), so it would add its bytes to every
whole page and change nothing the runtime does. No `Vary` names it: RFC 7240 asks for one where
applying a preference can vary what a cache does, and here none can. Only a write's answer
varies with it, never a `GET`'s or `HEAD`'s (`page::own_page_whole`); a cache sends a `POST` on
to the server, whatever it stored (RFC 9111, 4: an unsafe request is written through), and reuses
a `POST`'s answer only for a later `GET` of its address, and only when it has explicit freshness
and a `Content-Location` naming that address (RFC 9110, 9.3.3), which a page's answer does not
(it is private and `no-cache` unless the app says otherwise, and Corten sends no
`Content-Location`); and the PWA's worker passes every request but a `GET` to the network
(`pwa.rs`).

The preference is sent by the runtime and by the module it loads to send a progress upload
(`corten-upload`), and a server answers a module's address, whatever version it names, with its
own bytes, so across a deploy a runtime may load the other version's module. A module the runtime
loads keeps its signature compatible from one version to the next: the upload module keeps its
arguments in their old order and takes the runtime's headers last, so a runtime from before,
passing none, sends the action header alone and is answered with `<main>`, and a runtime from
after, handed the module from before, sends the upload without the preference and draws the
`<main>` it gets. The watchlist smoke checks both.

Stands on: platform (no registered media type tells a navigation from an action; a script cannot
set `Sec-Fetch-*`, and data clients send none; a server answers any version's module address with
its own bytes); reasoned (a media type parameter would mix the
mode into content negotiation; RFC 7240: a server ignores a preference it does not
know, `Preference-Applied` only where it is not apparent, `Vary` only where a cache's handling
can vary; RFC 9110, 9.3.3 and RFC 9111, 4: a `POST`'s answer never answers a `POST`, and a `GET`
only with freshness and `Content-Location`); measured (the preference's cost on a write, by
callgrind).

Revisit when: a standard header says "part of a page" and a script may set it; or a registered
preference says what a client can draw of an answer, which would replace `corten-draws`.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a `fetch` that set `Sec-Fetch-Mode: navigate` and `Sec-Fetch-Dest: document` arrived as
`cors` and `empty`;
2026-10-30, no registered media type for a request's mode, as written at
`1e5c56e2`; 2026-11-06, a script's `Sec-Fetch-Mode` and `Sec-Fetch-Dest` replaced by the
browser's, probed in Chromium 156, Firefox 157 and WebKit 27.2; 2026-11-15, `Prefer` weighed
against a header of Corten's own, RFC 7240's text and its registry of preferences (`respond-async`,
`return`, `wait`, `handling` and others, none about what a client draws) read, the CORS
safelist (`Accept`, `Accept-Language`, `Content-Language`, `Content-Type`, `Range`) checked,
and the cost of reading it measured by callgrind on `914f4781e`, with and without the whole
line compared first (as `70b69a3db` has it), against `5d0bf7599`, three alternating rounds;
2026-11-16, the upload module called with an older runtime's arguments and the runtime handed the
older module, both passing in the watchlist smoke in Chromium, Firefox and WebKit on `3587a1b18`,
and the same two cases by a one-off probe in Chromium against that build (not a repository
check), each failing with `3dc461f6e`'s module or runtime served in its place: called the older
way, that module throws, and that runtime handed the older module sends no upload.
