# <a id="choice-asset-ranges"></a>**A static file answers one range of its bytes at any version's URL, only as it is stored, and never sends `Accept-Ranges`.**

[Back to the design index](../design.md#choices)

A `<video>` asks for
ranges to seek, so a file sent only whole makes a player download what it skips, and Safari on
iOS plays media only from a server that answers ranges. A `GET` of a versioned URL, this
version's or an old one's, for a file sent unencoded answers one range as a `206` with its
`Content-Range`, a range the file cannot hold as a bare `416` (without the discarded body's
transfer coding), and `If-Range` keeps the range only for the tag of the bytes sent, compared
byte for byte. First `If-Match` must hold (RFC 9110): an exact
strong tag of the selected encoding in the list or `*` for an existing file. Otherwise a bare
`412` carries the selected tag and `private, no-store`, drops the discarded body's transfer
coding, and skips the error page. The fixed favicon and a whole file compressed as it is sent
have weak tags, so only `*` can satisfy their `If-Match`. Adding a range cannot make a failed
precondition pass; an unencoded range keeps the unencoded file's strong tag. A stored Brotli
or gzip tag hashes the encoded bytes, since an encoder update can change them without
changing the URL. Automatic compression keeps the same weak validator on a
static `304` as on the whole `200`. A versioned file eligible for automatic compression keeps
its strong identity tag and its weak form in one buffer. A revalidation can reuse the weak
tag once Corten knows the response would be encoded; it still checks the selected response
rather than applying the original file's conditional to a middleware replacement. Middleware
that changes a validator based on the status owns keeping its whole and revalidation answers
consistent.
When the handler already knows the coding, it can settle a conditional before response
middleware. Middleware that changes the validator on that answer owns preserving the settlement.
An old version's URL is answered
from this version's file, `no-cache`, under that file's strong tag, so a page still holding an
old version's URLs after a deploy (a tab left open, a page a cache kept) still plays and seeks
its clip: every deploy renames every file, so refusing those ranges would stop the clip for
every Safari visitor until the page is reloaded, even when its bytes did not change. Sent whole
instead: several ranges or another unit (RFC 9110 lets a server ignore `Range`); a compressed
body, whose offsets are not the file's; a body middleware has transfer-coded (any coding but a
bare `chunked`, which only frames it) before Corten settles a deferred range, since the range
names representation bytes, not wire bytes; and the
favicon, whose URL outlives every deploy under a weak tag. The cost, which this Choice brings:
a server cannot tell an older version's URL from a newer one's, so while a fleet runs two
versions, or when a deploy lands between two ranges of one playback, a file whose bytes changed
can be answered from either version at either URL. A client that sends the old tag in `If-Range`
then gets the whole file; in `If-Match`, it gets a `412`. Without a version check a client may
join ranges of two versions and play neither.
Sending other versions' URLs whole prevented
that, and was traded for Safari playing them; a file whose bytes did not change has the same
tag and bytes in both. No answer advertises ranges: the header is optional and browsers send
`Range` without it. The PWA's worker leaves a range to the network, since its cache holds whole
files and cannot hold a `206`, and an `If-Match` request so the origin can check it. It also
leaves the video or audio a player loads (a request whose destination is `video` or `audio`):
one without a range (Playwright's Linux WebKit sends one
first) would otherwise be stored whole, downloading the whole video, which a player does not
read back from the cache; its captions and poster are cached like any versioned file. Not
chosen: `Accept-Ranges: bytes` on every file (optional, above); an old version's URL sent whole
(Safari on iOS would not play it, above); a URL named by each file's own hash rather than the
app's version (an unchanged clip would keep its URL across deploys and a server would know
which bytes a URL names, but it changes how every asset is named and cached, a change of its
own); multipart ranges (no browser player asks for them, and each would be a body Corten
writes); slicing an encoded body (the client's offsets name the file, not the encoding); the
worker cutting a range from a whole file it cached and answering the `206` itself (code in
every app's worker for offline video, which no app here needs;
[Limit 5](../design.md#limit-offline-fallback) stays).

Stands on: platform (Apple's Safari Web Content Guide, "Creating Video", says a server hosting
media for iOS must answer byte ranges, which iOS uses for random access; with no
`Accept-Ranges`, Chromium and Firefox ask for the clip by a `Range` and play it from the
`206`, and WebKit reads it whole once and then asks for a range from inside it, each seeking,
as card-market's smoke shows on Linux, below; the 8 KB clip comes whole in Chromium's and
Firefox's first range, so the smoke does not show them asking for a range from inside it);
measured (callgrind, `what_serving_a_file_costs`, which sends no `Range`, so its count is what
every file's answer pays, 1,200 requests less 200 over 1,000, five runs each taking turns:
11,826.69 (11,825.27 to 11,826.73) instructions a request on `97a63a92` with the test added
and 12,024.05 (12,024.05 to 12,025.49) on `92d38464`, with ranges at this version's URL only,
+197 (+1.7%); then 12,024.02 (12,023.98 to 12,024.06) on `84719c0f` and 12,026.06 (12,026.01
to 12,026.08) on a build whose request path is `a7b1c808`'s, with old URLs ranged too, +2);
reasoned (one range per answer and a tag naming the bytes sent keep a client that uses a strong
validator in `If-Range` or `If-Match` from joining bytes of two files).

Revisit when: Safari or iOS on real hardware, not tested here, will not play or seek a clip
served this way, or a client that matters will not seek without `Accept-Ranges`; a clip is
reported playing garbled after a deploy (ranges of two versions joined); a player asks for
several ranges; or an app needs a `Media` answer, not a static file, to seek.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), card-market's `condition.webm` played and sought to three seconds without
`Accept-Ranges`. Chromium and Firefox asked for `bytes=0-` and got 206. WebKit fetched the whole
clip. This seek needed no second request;
2026-11-10, Apple's guide read and the crate's asset tests on `112422cb`;
2026-11-10, card-market's smoke in Playwright 1.64.1 against a build of `4ec25ef4`, on Linux
with Chromium, Firefox and WebKit each playing and seeking the clip, and on Windows with
Chromium and Firefox; 2026-11-10, the count on `97a63a92` and `92d38464`; 2026-11-10, the
count on `84719c0f` and `a7b1c808`; 2026-12-11, on `d82effdf87`, the HTTP/1 wire test for
deferred ranges and refusals with an app-supplied transfer coding; 2026-12-11, static
revalidation on the runtime of `27d9f5e9e2`: identity and dynamic coding with and without
middleware, including whole GET and range controls; 2026-12-11, Request Cost's counted cases
on `18471ec1` against `7205a01c`, over a kept socket: a matching range 26,565 to 25,102
instructions and 19 to 16 allocations a request (26,760 to 25,298 and 19 to 16 with
middleware), an ordinary GET within two instructions at 14 allocations (seeking and latency
were not measured again); 2026-12-11, in-process Callgrind and DHAT on `1fa97057f9`
against its main parent `d3053ab76b`: a matching If-Match range 21,651 to 19,913
instructions and 24 to 21 allocations a request (21,848 to 20,110 and 24 to 21 with
middleware), and a plain range 20,208 to 18,732 instructions and 21 to 19 allocations;
2026-12-12, in-process Callgrind and DHAT on `a52ba51158` against its main parent
`633a2f4933`: a matching If-Match with an unsatisfiable range, answered `416`, 20,653 to
20,281 instructions and 21 to 20 allocations a request (20,850 to 20,478 and 21 to 20 with
middleware), with the matching range, whole GET, stale `412` and `304` controls within 0.03%;
2026-12-12, two alternating in-process Callgrind and DHAT pairs on `473774a721` against
`fa2850c08f`: reading the decimal range bounds directly from the header bytes took the same
matching `416` from 20,325 to 20,080 instructions (20,514 to 20,269 with middleware),
at 20 allocations in both. The matching `206` took 300 fewer instructions in both;
2026-12-12, two alternating in-process Callgrind and DHAT pairs on `859fcbd88c` against
`0eabea992c`: reusing the cache-control entry when settling the empty `416` removed
another 92 instructions in both configurations with allocations unchanged at 20.
These counts do not measure seeking or latency.
