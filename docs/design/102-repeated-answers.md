# <a id="choice-repeated-answers"></a>**An answer that comes out the same again is sent with the bytes it was compressed to before.**

[Back to the design index](../design.md#choices)

A page that is not `Public` is made for every request, and zstd was 72% of what a browser's
request for one cost. Each thread that answers remembers the tags of the last answers it
compressed, 64 at most. The second time a tag is seen it holds the body and its compressed
form, and from then on sends that form where the whole body is the same, byte for byte. It holds
up to 1 MiB, `App::repeated_answers(bytes)` sets that and `0` holds none, and no answer takes
more than an eighth of it. Apps answered on one thread share what it holds, and each makes room
down to its own bound when it adds an answer. A tag has one place among the 64, so two answers
with the same place that are sent in turn are compressed each time.
`crates/corten/src/compress/repeated.rs` is all of it.

What it holds are answers made for one visitor, in memory after they are sent. The handler and
every stage run for each request as before, and only then is the body they made looked for, so
what one visitor may see is decided as it was and nobody is sent a body their own request did
not make. The tag's hash only picks the place: a collision costs a compression. Only an answer
the tag stage gave its tag is held, so none that says `no-store`, none with a tag of the app's
own, and none of an API's, with an `App` or without one (`Router::of`). A line for CDNs alone
(`CDN-Cache-Control: no-store`, RFC 9213) does not count: it is not said to the server that
wrote it, and the browser may keep that answer too. The compression takes less time for a body
the thread sent lately, so a client that can have the server make a guess of another visitor's
whole page for it could time whether the guess was sent; it would have to know every byte of
that page. An app that wants no answer in memory sets the bound to `0`.

Not chosen: a store all threads share, which takes a lock where a request took none; the kept
`Public` answers' store ([Choice 70](070-kept-pages.md)), which is found by URL and shared by
visitors, and whose rules are what may be given without the handler; holding a page the first
time, which copies every page that never repeats; and matching by the tag alone, which 64 bits
do not carry for another visitor's page. A cheaper zstd was measured too: without its coding of
literals, compressing takes about 30% fewer instructions and three of card-market's pages are
22% to 27% larger. [Choice 101](101-page-tag.md) keeps no last page to save the tag's hash: it
would hold a body for each URL and visitor to save a tenth of this, and the hash is what finds
the answer here.

Stands on: bet (enough requests for pages that are not `Public` get the bytes a thread sent
lately: reloads, and pages the same for everyone that do not say so); measured (Request Cost's
cases by callgrind, the median of three counts a build: `page-browser`, one page again and
again, 190,987 instructions before and 55,100 after, and 17 allocations and 15;
`page-caller-browser`, the same for a page that reads its visitor, 194,347 and 58,477, and 22
and 20; `page-new-browser`, a page no request had before, 191,132 and 191,543;
`page-304-browser` 55,744 and 55,842; nine others within 13. The second time an answer is sent
it is copied, which the kit has no case of: on the prototype about 1.3% more instructions by
`perf stat`, the median of 10 runs a build on a host others shared); measured (cycles across
53 placements, each case on a dedicated host, the median and its upper bound, under
[`evidence/page-repeat-runs`](https://github.com/corten-run/corten/tree/evidence/page-repeat-runs/page-repeat-plans/runs):
a page of 11 KB sent again and again -39.93% and -39.57%, the page answered `304` -0.75% and
+0.26%, a two-byte text +0.04% and +0.22%, and pages that are each sent twice and never again,
where every answer held is a copy for nothing, +1.52% and +2.09%, which misses the margin of
+2%); measured (zstd's settings by `perf stat`, the least of seven batches a page); reasoned (who is sent what, and
what a collision costs, by reading the module); value (Value 1, and Value 6: no lock, no
dependency).

Revisit when: an app reports pages that repeat and are not held, or the memory; a page that is
new on every request costs over 0.5% more for it; Corten has a store of private answers to
share between threads; or browsers send a dictionary for a page's compression
(RFC 9842) and pages are compressed against their last form.

Last checked: 2026-12-30, the counts at `5b0bd4a470` against `823437e39d` with zstd 1.5.7, the
cycles at `26bd4f91eb` against `fed3278bad`, and zstd's settings on 1.6.0 at `42292a84c1`.
