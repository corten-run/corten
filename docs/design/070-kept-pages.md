# <a id="choice-kept-pages"></a>**The app keeps its own `Public` pages, where the handler stands.**

[Back to the design index](../design.md#choices)

A page whose route says its answer is the same for everyone told every shared
cache to keep it, and the app kept none: each request without credentials ran the handler,
the render, the tag's hash and the compression again. The whole document a `Public` page's
handler made for a `GET` that shows nothing about who asks is now kept for its shared
lifetime (`s-maxage`, else `max-age`, RFC 9111 section 4.2.1) and given to the next such
request with an `Age` ([caching](../guide/app.md#the-pages-the-app-keeps),
`crates/corten/src/kept.rs`). The hash of its body and its bytes in each coding are made
once and stay with it, so the tag and the compression after the handler cost a kept page a
lookup. It is on unless the app says otherwise, holds at most 32 MiB
(`App::kept_answers`), and is off under `corten dev`. There the store stands but keeps and
gives nothing, so the code that decides what a release build keeps still runs, and each
`Public` route says in the log whether that build would keep its answer while its store has
room, and if not the first reason that code found (a bound of 0 among them), once for each
route and verdict
([#1801 Nothing tells an author whether a Public page is kept, or why not](https://github.com/corten-run/corten/issues/1801)):
a page that is not kept looks the same from outside save for a missing `Age`, so without it
an author first met the difference in production. It says no more than that the answer may be
kept: the store under `corten dev` is never full, and a full one keeps only a URL asked for
before, so that the answer is kept, or given again, is not promised. Of a body not held whole
it says so only as the body ends; the body is not read to say it, which would hold it from the
middleware, drop its trailers and what came before a failure and keep a slow one from the
client, but watched as whatever reads it next pulls each frame (one held whole, which a
release build takes without reading, at once), and one dropped before its end says nothing.
That watch is passive, so it says only what `corten dev` saw: a release build reads the body
before the answer leaves, within the route's deadline and before the request's signal ends,
and `corten dev` after, so a body that read whole is said to be kept if that build reads it
whole within its deadline (a slow one may not be) and the final write check passes. A failure
is described as `corten dev` saw it, with no status that build answers (one that fails only once the
signal has ended reads whole there). Reading it the release way under `corten dev` would tell
more and change the answer the app's middleware and the client see. The reasons come from the code
that decides, not from a second list of its rules, which could drift from what the build does.
That code is compiled twice, the route's and its answer's checks alike (`Keeping` and
`Missed::keep`, by a `TELL` parameter): `corten dev`'s copy records each refusal, a drawn
submit key from the same marks and at the same return as a release build (the answer's mark,
read before `Missed::keep`, and the request's signal, which `Missed::keep` reads first, each
said as `Verdict::DrewKey`; so a key drawn as the body is read is said by neither), counts
the head of an answer whose locale was chosen late as a release build names it, from a copy,
so the answer the app's middleware sees is the one it saw with no store, and leaves an answer
it would keep for its body to be watched; a release build's copy does none of this. In
`router_cost` (callgrind, three rounds each, against
`c46092aeb`, rustc 1.100.0) a kept page given again costs what it did (14,559.9 to 14,560.1
instructions a request), a `Public` page that is not kept 3 more (21,238.0 to 21,240.7) and
one that is made and stored 32 more (28,589.6 to 28,621.6). With rustc 1.99.1 the three are 9,
3 and 12 more (14,874.5 to 14,883.7, 21,628.5 to 21,631.1, 28,904.8 to 28,916.3), the kept
page's 9 all in `memcmp`, whose count turns on where the bytes it compares lie. The release
copy does no more work; with a second copy in the program the compiler no longer inlines
putting the kept entry on the answer (about 29 of those 32 under rustc 1.100.0) and lays out
the rest slightly otherwise, and the ways tried to keep one copy as it was cost more than
these. `corten dev`'s copy runs no watch of its own: the handler is watched inside the route's
own answer future, the same future in both builds (`8ae94288d`), and both read the marks that
watch and a render leave. The copy main had when this change merged it (`027178adf`, which
dropped it) watched the handler through a borrow, a type of its own, since sharing the release
copy's watch made the compiler stop inlining it there, 23 more on each page not kept or stored.

It stands at the handler's place, not in front of the app. What makes a kept answer safe to
give to anyone is the rule checked when the app compiles, that a `Public` handler takes only
inputs that cannot tell who asks, and that rule covers the handler alone. A middleware may
refuse a request (a rate limit, an allow-list, a maintenance switch), send it elsewhere or
stamp its answer, and a store in front of it would pass each of those by for a kept page and
replay one request's headers to the next. Here every stage runs for every request: the
middleware meets it and sees the `200` with the whole body, as
[the request path](../guide/app.md#your-own-middleware) says it does, and the security headers,
`Cache-Control`, the tag and the compression treat a kept page as the handler's answer, so no
rule about what may be shared is written twice. Only a route typed `Public` whose answer is
a page, or JSON, text or a file, asks the store at all, which is known when the route is made, so no
other route's `GET` pays for it. A write pays a hash of its path and a count, and only in an
app with such a route that has made an answer it may keep: whether an app has such a route
is known when the router is made, and an app with none makes no store and counts no writes;
one that has such a route and has made no such answer pays for no count by path (below).

"Cannot tell who asks" is less than a key needs: an extractor of the app's own may be
`Anonymous` and read the browser's `User-Agent` or a country header a proxy set. So a page
is kept only when each input of its handler is one of Corten's own whose reading of a page's
request is known (`Params`, `Form`, `State`, `Req`, `Signal`, `Method`, `Uri`), which is
also known when the route is made (`Anonymous::KEYED`, whose type an app cannot name, so
an extractor of the app's own cannot claim it). Each is keyed only as Corten fills it: the
trait that reads a route's path for `Params`, the one part of it given the whole request, is
sealed; `Params` and `Form` are keyed only within the bounds of Corten's extractor for them,
so one the app could fill with an extractor of its own is not; a `Form` counts only as the
handler's last argument, the one place Corten reads it; and an `Option` of one, which
Corten never fills, is not keyed
([#1803 A hand-written impl of a doc-hidden route trait can read a header under `Params`](https://github.com/corten-run/corten/issues/1803)).
For `State<T>`, the type alone cannot decide: `Anonymous::KEYED` does not see the router's state.
So a handler is also asked which implementation fills each of its arguments
(`Handler::FILLED_BY_CORTEN`, from each extractor's `handler::Filled`, which an app cannot name),
a constant of the route the router's state type chooses when the route is built. Corten's own
implementation through `FromRef` can let the store keep the page; an app's own for the same
`State<T>` cannot, even one that returns a constant
([#2031 An app can fill `State<T>` with an extractor of its own and read a header under a kept page](https://github.com/corten-run/corten/issues/2031)).
This decides only whether the store may answer in the handler's place; what reaches a shared
cache is decided as for any route (below).
A page whose handler takes another is made for every request. What those inputs read of the whole document's `GET` is the key:
the `Host`, the path and the query, and the `Accept-Language` when the page's `Vary` names
it (`App::messages`, or a locale negotiated from it, named in `Vary` once the handler's answer is finished and before it is kept, however late the read), and the locale a
middleware chose before the handler ran (`Req::set_locale`), which no header of the request
may say. The header is compared as it was
sent, as a CDN compares it ([Choice 22](022-locale-in-url.md)), with at most eight copies
for a URL, a new one in the place of one not read since it was kept or since room was last
made. The request must be at the URL the router matched (a route's parameters are read
from the path as it was matched), with no cookie but the time zone's, no `Authorization`, no
caller read by a middleware and no body. The answer must be a `200` of a known size with a
lifetime that sets no cookie, drew neither the request's nonce nor a value made for this
request, varies on nothing else, has at most 1,024 header names, and carries exactly the
marks a page is known to carry: one added later that this code does not know is not
replayed by mistake, the page is simply not kept.

An eligible `HEAD` dispatched to the route's `GET` handler can read that same entry
([#1797 A `HEAD` for a kept page runs the handler](https://github.com/corten-run/corten/issues/1797)).
The matched route records the selection before middleware; an explicit `HEAD` or a method
rewritten to or from `HEAD` after the route was picked does not use the entry. The router
drops the content after coding, so the length is that of the negotiated `GET` representation
(RFC 9110 section 9.3.2). An otherwise taggable `HEAD` sends a validator even for identity.
An older untagged `GET` cannot match it on length alone (RFC 9111 section 4.3.5);
tagging an unconditional identity `GET` to achieve that would pay for a validator the
client did not ask for. So neither filling nor reading the store changes the request's
tag rule, including for a data client. Only when the ordinary stages need a tag does
the entry hash the body. It reuses the finished validator for those same bytes and the
same ordered `Content-Type` and `corten-*` fields, separately by the no-transform bit.
Changes to those fields use the body hash but not the finished validator; another body
hashes its own bytes. On a miss, the handler sees `HEAD`; its answer may differ from a `GET` (the handler can
read the method and the layout does not start its reads). The miss never inserts an entry,
trains the full store's URL marks, or advances a body route's run of misses.

Past its lifetime an answer is given for as long as its `stale-while-revalidate` and
`stale-if-error` let a shared cache give it (RFC 5861), never with `s-maxage` (RFC 9111
section 5.2.2.10), and its `Age` goes on
([#1796 `stale-while-revalidate` and `stale-if-error` are not served from the kept page](https://github.com/corten-run/corten/issues/1796)).
Within the first it is given at once, and a `GET` starts one run of the handler for that
copy, on a task shutdown waits for, with a signal of its own that knows the locale a
middleware chose, whether it was read from `Accept-Language`, and nothing else of who asked.
The run ends at the route's deadline, the
window's end, shutdown or when the copy leaves the store, whichever is first, and what it
makes is kept only while its copy is, with no write to the path since the run began. A run that
fails leaves the copy, and its task keeps the copy's claim for a second more, so a handler
that keeps failing is not run by every request; nothing else reads the claim, and shutdown ends
that wait. Past the first window and
within the other, a `GET` runs the handler as a miss does, and the copy is given where that
answers `500`, `502`, `503` or `504`, makes a body that cannot be read to be kept, panics or
passes its deadline. The deadline is the stages' own, which began at the request's first wait,
a middleware's too: a poll that waits for such a handler is marked, and when the timer fires on
a marked poll the request is polled once more, which gives the copy. Any other answer replaces
the copy or ends it. An answer that took its lifetime or longer to make is kept while a window
is left to give it in. A failure that read who
asks or drew a key is sent as it is. All of this is at the handler's place too: the copy given
for a failure goes back through the middleware, and a middleware's own panic or passed
deadline is sent as the failure, since the copy would leave without what that middleware does
to an answer. The handler's panic and deadline are not the answer's own word, so the
copy given for one is for that request alone (`private, no-store`, with no CDN's header).
Neither a run nor a waiting request holds the copy, so its bytes are freed when room is made.

While the store has room every such answer is kept, the first time it is made. Once it is
full (the bytes kept within an eighth of the bound, which is the largest answer that is
kept), keeping an answer may drop another page, and an answer is kept then only when its
URL (host, path and query) was asked for before, as far back as the marks below go. A URL
asked for once paid for a copy of its body, its head and its key and a turn under the
store's lock, and took the room of a page that may be asked for again: a crawler walking
more URLs than the bound has room for, or searches no one repeats, turned the store over
for pages no one is given. So in a full store a request no kept answer stands for leaves
a mark for its URL, and its answer is kept when the mark was there already; otherwise the
answer is the handler's and is not copied. With room nothing is asked of the marks and
none are made: an app whose kept pages stay under seven eighths of the bound, those past
their lifetime counted, keeps them as it did. It is the doorkeeper of TinyLFU (Einziger,
Friedman and Manes, "TinyLFU: A Highly Efficient Cache Admission Policy", ACM
Transactions on Storage 13(4), 2017), a filter before a cache that lets an item in at its
second request and is reset as it fills, here asked only when the store is full.

A mark is one bit, found by a hash of the URL, in a table of about a bit for every 32
bytes of the bound (a 2,048th of the bound in words of 64, rounded up to a power of two:
1,048,576 marks in 128 KiB for the 32 MiB an app keeps unless it says otherwise), made
when the store first fills. No other URL unsets a bit, so a URL asked for before is
known. The rule so errs toward keeping, where the next visitor is given the page, and not
toward the handler, which an app's reads may make far dearer than a copy: a URL not asked
for before whose bit is another's is taken for known and its answer kept the first time,
as with room. Once an eighth of the marks are set all are cleared, which holds that to
one new URL in eight at most and about one in sixteen over time, and after which a page
asked for again when its kept copy has gone has its handler run once more than it had
to. A mark does not age. A URL asked for again, however long after, is known until the
marks are cleared, which at 32 MiB is after 131,072 new URLs: a crawler's second walk
over fewer URLs than that is copied into the store as every answer was before this rule,
and a URL asked for once in each lifetime of its page pays for the copy from its second
request on. What the rule spares is the copy for a URL's first request, and for URLs
that outnumber what the marks remember. The marks are each host's own, so one host's
answers do not show what was asked of another, and a URL's in any language. No list of
URLs is held, a request whose answer is not kept takes no lock but the read lock of the
lookup, and the hash needs no key of the process's: a client that chooses URLs sharing a
mark gains an answer kept the first time, and one that asks for enough new URLs to clear
the marks gains one more run of each page's handler, with requests that each ran a
handler.

The price is one more run of the handler for a URL whose first request in a full store
no kept answer stood for and that is asked for again: a new page, and also a page kept
while there was room, or last asked for before the marks were cleared, the next time its
copy has gone. A store that has filled is seldom not full again, since a page that no
longer stands is counted until room is made or its URL's answer is kept anew; when it
is, answers are kept the first time until it fills. So an app whose URLs once outgrew
the bound pays that price from then on. What an `Age` shows a client grows by this: in a
full store the second of two requests for a URL has one when the URL was asked for since
the marks were last cleared, or shares a mark, where the first had one only while a kept
page stood. What the rule buys depends on how the URLs an app is asked for are spread,
which no round here shows; the simulation below gives it for some spreads, and the one
where the rule loses.

A route whose answer is JSON, text or a file (`Media`, or a sitemap or `robots.txt` of
`seo`) is kept the same way from a size
([#1794 `Public` text, JSON and files are not kept](https://github.com/corten-run/corten/issues/1794),
[#1877 The tag's hash is a third of a request for a file the app does not compress: about 2.5 instructions a byte, made again for every answer that is not kept](https://github.com/corten-run/corten/issues/1877)):
its whole body, by a page's key and under a page's rules, when it is 1,024 bytes or more
and has no coding of its own, whatever its type and whether or not the build has the
`compress` feature. What a kept body saves is its
handler, its writing, its compression where the app compresses it, and the hash of its
tag. The rule was first "where the app compresses it", drawn from requests that named no
coding: there, with nothing compressed, keeping saved the benchmark's JSON
3.9% of its cycles and cost a body from a handler that makes nothing 13.8% more (below). A
browser names a coding, and for such a request the app tags the answer whether or not it
compresses it, reading the whole body for the hash ([Limit 21](../design.md#limit-etag)), so a body
that was not kept paid that for every request: a third of the request for a PNG of 8,000
bytes. A kept body is hashed once.
With a browser's four codings named, a kept PNG of 8,000 bytes took 8.9% fewer cycles a
request than one made each time, a CSV in a build without `compress` 8.1% fewer and a
PNG of 1 MiB 47.7% fewer; one of 1,024 bytes, the least kept, took the same (below).
Once kept, a body is given to a request that accepts
no coding too. In the measurements below that request got no tag, so it saved nothing
by the tag where its handler made nothing and paid for asking the store. In a build with `compress` that was 1.3%
more cycles for a PNG of 8,000 bytes (1.2% fewer to 4.0% more) and 3.0% more for one of
1,024 (0.3% fewer to 7.8% more), the means and ranges of five builds of the same code each
run on two CPUs, the second at the 3% set for it and over it by 0.02 of a point (below). A body's size is known only once it is made, so a route whose bodies are
all too small would ask the store and have each refused: after 64 answers in a row of
which none was kept, with none between given from the store, the route's requests are its
handler's as before, but for about one in 256, drawn on each thread, which asks and so
finds out a route whose bodies grew. An answer left out for another reason (a failure, a
submit key) counts as one too small does, since asking for it gained as little, so 64
failures in a row from a route with bodies kept make it leave too, until the request that
asks is one for a body kept or worth keeping. A request for a URL not asked for before in
a full store is not counted: what was refused there is the URL, and a walk over new URLs
would otherwise make a route leave that has bodies kept, so a route of small bodies asked
for ever new URLs in a full store asks for each. The
request that asks is drawn and not counted: a count of a thread's requests comes round in
step with clients that ask in a pattern, and one route of two would never be the one to
ask. A route that answers some of each keeps asking while an answer kept or given comes
between; one where fewer than about one request in twelve is for a body worth keeping
(reasoned from the run of 64 and the one in 256, not measured) leaves more often than not
and gives up what those would have saved. While a route leaves the store out, a body it
kept earlier stays, and may be given after a newer one its handler made, within the
lifetime and windows the route wrote, as two instances may answer. An app whose only `Public` routes
answer JSON, text or files has a store,
also when every body turns out too small, which is
known only as each is made: an app whose one `Public` route is a short `robots.txt`, or a
picture at a URL that names its content, has one and keeps nothing in it.
Its writes are counted by path once it has made an answer it may keep, and not before
([#1874 A write is counted for the app's store before anything is kept: an app whose `Public` routes keep nothing pays about 1,080 instructions a write](https://github.com/corten-run/corten/issues/1874)):
a store can stay empty for as long as the app runs, and its writes then paid for counts
nothing read. The counts by path are made by the first answer that may be kept, where the
first request that asked made them before. Until they are there a write reads nothing of
its path and adds one to a count of all such writes when it is answered or dropped, as work
it left does when it ends, and an answer stands only while that count is as its request
found it. So a write that began before the counts and ends after drops every answer kept
by then, where a count by path drops its own path's: only a write under way when the
first such answer is made can, and what it drops was made while it ran. Work such a write
left (`Signal::finish`) drops them again each time some ends, since nothing of its path was
read to count by: a task that keeps that write's `Signal` and finishes work on it again and
again empties the store each time, for as long as it does. None is known, and the count by
path it would need is the hash of the path, 486 of the 979 instructions this saves a write
at the harness's path of 13 bytes (below). That first answer
makes the counts whether or not it is then kept (a write may have gone through while its
handler read), so an app whose writes never pause still comes to keep its pages. A page
route's writes are counted the same way until its first page is made.
Which answers are whole bodies is known
when the route is made (`Answer::WHOLE`, of a type an app cannot name, as `KEYED` is), so the
route of a relay, a live stream, a feed or an answer type of the app's own asks the store
nothing. A file is a whole body by its type, and which files are kept is settled as each
is made, by the rule for any body and nothing of a file's own: one sent as a stream
(`Media::stream`) has no size and carries a mark the store does not replay; a picture of a
type no build compresses (a PNG, a JPEG) is kept from the same size as any body, as it
is, and the app then holds its bytes a second time while it is kept (past its lifetime too,
until its room is needed), within the bound,
so one larger than an eighth of the bound is not kept, as a page that large is not.
Eight files near that size fill the default bound and turn pages out, and each query
string asked for is a copy of its own: no bound apart from the pages' is set for files,
which is accepted with the rule and named below as a reason to revisit it;
and a file at a URL that names its content (`Public::immutable`) says no
lifetime for the app, as before this, and is left to the caches that keep it for a year.
A route of streams or of such files leaves the store out after its first 64 answers, as a route of small
bodies does. A kept file is sent with the headers its handler gave it, its
`Content-Disposition` among them, and an unstaged route's file is never kept: its handler is routed
with no stage to ask the store, and counts for nothing in whether the app has one. What a page route answers in a page's place is kept as the page would be, as it was
before this: a file of a known size from a route that says it answers a page or a file
(`PageOr`), and an answer type of the app's own that says it is a page. So a file is kept
by its route's rule: from a route of files from 1,024 bytes, and from a page
route also under that, as the page at that URL is. A small file typed
`PageOr` is therefore kept where the same file from a route of files is not, and a
request for data is kept for a route of files and not for a page route, which
this leaves as it was.
One thing differs from a page. A page route has three answers at its URL (the document, its
swap and its data) and only the document is kept; a JSON, text or file route has one, so a request
that asks for JSON first is kept too. A handler that takes `Req` can read which of the two
asked (`req.mode`), and whether it does is not in its type, so the two are kept apart and a
route asked both ways holds its body twice. It can read the request's language too
(`req.t()`, `req.lang()`), and a body is kept for the header as it was sent and names it
in `Vary`, as a page is. With both, a URL's eight copies are shared by the ways of asking
times the languages asked in. An answer may hold markup its handler rendered, and one with a
form's new submit key is the request's alone: not kept, and sent `private, no-cache` without
a CDN's caching header, as a page whose render drew the key is, and without a tag it was
given (the app's, a middleware's or a relayed upstream's): that tag names a body whose key a
browser may have sent already, and a `304` to it would keep that body. The store reads the
request's signal before it keeps an answer, so one whose key `req.rendered` drew on a thread
the handler's watch did not poll is not kept either. That read costs a request that misses
the store 5.0 more instructions in `router_cost`'s `unkept` (`c0da2d63c` against
`186572163`, all of it in `Keeping<false>::call::{closure#2}`, where `Missed::keep` is
inlined) and 3.6 to 6.2 more in its `inserted`; a store hit (`router_cost`'s `kept`,
`what_settling_a_page_costs`'s `public`) and an answer that returns before `Missed::keep`
(its `keyed`) cost none more, and its `json` 7.0 fewer, all in glibc's `memcmp`, whose
count turns on where the bytes it compares lie. Its cycles were not run. A lifetime a middleware
or the app gave it goes too, so the browser asks again before it shows a key it may have sent:
a plain `private, max-age=60` goes out `private, no-cache`, and one with a `no-store`
(`private, no-store, max-age=60`) `private, no-store`, which `b910dedf7` sent as written
(`cache::tests::an_answer_that_drew_a_submit_key_is_not_shared` fails there); the scan of its
`Cache-Control` for a `no-store` that decides which (`cache::keyed_private`) is made only on
an answer that drew a key and whose header is a plain `private` already. A page's render marks the key it drew; markup rendered any other way (into JSON,
text or a file, or to a string a page holds as `raw` markup)
carries no mark, so the handler of every route whose answer may be `Public` is watched (its
own polls) for one being drawn, and the watch marks the answer (`cache::Unrepeatable`) as a
page's render does. It cannot tell a key placed in the answer from one drawn and dropped, so
either makes the answer private.
Which answers may be `Public` is known from the answer's type when the crate compiles, by a
hidden function of `IntoResponse` with no arguments, `may_share`, whose body a release build
folds where it is read: `Public` says yes, and so do a page and a JSON answer
(`HtmlResponse`, `JsonResponse`), whose `DerefMut` lets a handler put any response in their
place, a `Public` one it converted among them (`*answer = Public::new(..).into_response()`:
`e4a2e3db1`, which said no for them, sent such an `App::api` answer and such a page
`public, max-age=60` with the key in them, and
`tests::cache::a_public_answer_put_in_another_answer_s_place_is_watched_for_a_submit_key`
fails there), and what holds one (`HtmlResult`, `PageOr`, `JsonError`, whose own refusal is a
`JsonResponse`, and so `JsonResult<T>`); each of Corten's other answers says no (text,
`Json<T>` alone, whose `ToJson` writes its value and no more: the response it is sent in
(`ToJson::__into_response`) has a type an app cannot name, so an app's own `ToJson` cannot
hand back a `Public` response it converted, which an override did at `b910dedf7` (a
`compile_fail` doctest); a status, a file, a relay, a live stream, a feed), and
one that holds another (`Result`, `NoStore`, a status or headers before it, `SwitchOr`) says
what that one does, a tuple what each part's refusal does too, since a part that refuses
answers in the body's place. A raw HTTP response says yes: it can be a converted `Public`
answer even when it is the error type of a tuple part. (`NoStore` is not a no: a `no-store` leaves a CDN's own caching
header where it was, so the watch must still see a `Public` answer under it); a type of the app's own always says yes, since Corten cannot see what its
`into_response` makes (an enum with a `Public` variant beside a private one), and the type
it returns is one an app cannot name, so it cannot say no, nor return what one of Corten's
does (`compile_fail` doctests). It is a function that needs `Self: Sized`, not an associated
constant: a constant would make `dyn IntoResponse` fail to compile, and with it an app's own
trait over `IntoResponse` that answers from a box (`self: Box<Self>`), both of which compiled
before the watch (a doctest); such a box is a type of the app's own, so it is watched.
A `Relay` and headers alone say no. An array of headers as a tuple part can refuse with a
raw `Response`, so that tuple is watched even when header conversion succeeds. A handler
returning a raw `Response` directly is watched too, including on an unstaged route.
The watch wraps a route whose answer type says yes in every build and whatever
the store does (none kept, `corten dev`, a body route that leaves the store out, a build
without `compress`), staged or `unstaged`: an unstaged route has no stage to settle its
caching, so one whose handler drew a key is made `private, no-cache` there, with no caching
header a CDN reads first and no tag, as one that sets a cookie is, and it carries a mark of
that as such a one does, for an app that relays it inline (the lane's pass over one
that sets a cookie keeps a plain `private` beside its `no-store`, so the watch's
`private, no-store` stays as written); any other unstaged handler is routed
as it was, with nothing around it. Refusing `Public` on an unstaged route was not chosen: the
guide names it as how an unstaged answer that changes says so, and covering it costs no other
unstaged route anything. On any route whose answer cannot be `Public` the watch compiles away.
A render that draws a key and reads for itself that it did (a page's, a patch's, the layout
reads', and one made with `req.rendered`, wherever that one is placed) also marks the
request's signal (a bit beside the notice's, in
the byte that held it); a key drawn any other way (a field's `to_html`) is seen only by a
watch around its handler or, on a staged route, at the end of the stages' chain (below), and
one a live stream's fragment draws by neither (below). The
stages read the signal
before they settle the answer, so a middleware of the
app's that makes a new response of the one it was given, with its body and headers and none
of its extensions, does not take the mark away; a layer around the app (`App::layer`) still
runs after the answer is settled. A middleware can also give `next` a request rebuilt
without the first one's extensions, or with a signal of its own, and a render then marks a
signal the stages do not read (or none), so the stages mark their own signal as the route's
answer comes back past the middleware. The route's side of the chain (`middleware::handle`,
which no middleware can stand in for) looks at the answer as it comes back
(`middleware::Keyed`) and, when it has the mark, whoever put it on, marks the stages' own
signal before any middleware sees the answer. A render made with `req.rendered` and placed
in an answer no watch is around (text, `Json<T>`) marks only the signal of the `Req` it is
called on, so for a rebuilt request with a different signal `handle` checks that signal. A
request with no signal does not get substitute context: `Req` needs the context carried by its
stage ([Choice 28](028-fixed-stages.md)). It can still carry privacy marks separately (below),
and the handler watch and `Keyed` still mark what comes back. `handle` carries marks back
in a box of its own (the box a layout read's
fill takes holds no signal): every staged request pays a look for its signal in its
extensions, compared by pointer, and looks for a layout read's fill only in an app with layout
reads, the one place the stages start it, and the route's future is the size it was (costs
below). Before this a middleware that passed text or
`Json<T>` such a request sent that key with its own lifetime and CDN caching headers
(`tests::cache::an_answer_a_middleware_rebuilt_from_a_rebuilt_request_keeps_its_submit_key_from_shared_caches`
fails at `b910dedf7` for `/rendered-text` and `/rendered-json`). The stages hold the route and a reference to
their signal in one place (`middleware::Ends`), and each link of the chain carries a
reference to it, so the route goes down the chain as one pointer where it was two, and the
signal with it. A
middleware is given the rest of the chain as a `Next`, which promises no `'static`, so it
cannot hand the route's future to a task of its own, but it may call it or poll it on a
scoped thread of its own (a `Next` and its future are `Send`); the mark is the signal's, not
a thread's, so it reaches the stages from there too. So a middleware that rebuilds both the
request and the response does not take the mark away either, on whatever thread it polled
`next`. That holds for an answer that comes back through the `next` of the request the
stages gave: a middleware that asks another router for an answer on its own and makes a new
response of that one without its extensions takes the mark away, and the guide says to keep
them.

A route's own extractors and handler can do the same to the request they are given. An
extractor of the app's own receives its parts or the whole of it
([Choice 21](021-own-extractors.md)) and can put another signal in its extensions or take the
stages' out, and a handler that takes the whole request can make a `Req` of it with another
that carries the page context; a render through such a `Req` into text or `Json<T>` then marks
a signal the stages do not read directly, as do a caller read and a locale negotiated through it
([#2205 An extractor that replaces the request's submit-key signal after dispatch reads it lets a keyed text or Json answer stay shareable](https://github.com/corten-run/corten/issues/2205)).
No place in the request's extensions is out of an extractor's reach, so the stages' signal is
not only carried there: the end of the chain (`middleware::Keyed`), which holds it by
reference, keeps custody of each poll of the route's work (`signal::Custody`). Every mark that
decides how an answer is cached also notes a mark of the thread's: a form's new submit key
drawn (`SubmitField`'s render, with any request's signal or none, so a field's `to_html` in
text too, and a `Rendered` that holds one as it is placed, wherever it was rendered), a caller
read (`Signal::mark_personal`, `Signal::mark_caller`, and a read of `Caller` or
`ConnectionInfo` that finds no signal to mark at all) and a locale negotiated
from `Accept-Language` (`Signal::ask_language`). `Keyed` clears that mark before it
polls the route and gives the stages' signal what it finds after. A poll runs on one thread
from start to end, so it does not matter which signal a mark went to, nor which thread a
middleware polled `next` on: the mark is read on the thread the route's work ran on and given
to the signal there, unlike the earlier head below, which read a flag of the thread the stages
ran on. The route's extractors and its handler run inside these polls.

Work the handler moves elsewhere (a task it spawns and awaits, `spawn_blocking`, a thread of
its own) marks off the poll, where the thread's mark is not read. A `Req` that keeps the
request's signal marks it wherever it is used. One made in a poll with another signal (by an
extractor of the app's own that replaced the request's with one carrying page context, or by
a handler of the whole request) is tied to the stages' signal: `Req`'s extractor compares its signal with the stages'
address, which `Custody` leaves on the thread for the poll (an address, never read through),
and one that differs is kept on the thread until the poll ends, when it is kept on the stages'
signal (in its `found` list, with a bit of `drawn` saying so, so the signal is no larger). The
app reads the tied signals' marks onto the stages' (`Signal::gather`) once the route has
answered, before it reads the stages' marks, so a mark the moved work made before the handler
returned reaches the answer, as one through the request's own signal does. A signal made in
a poll (`Signal::default()`: an extractor of the app's own that puts it in the request, a
handler that gives it to the whole request or its parts) is tied the same way when it is
made (`Signal::default` takes it as `Req`'s extractor takes its signal), so a caller read
from those parts in a task still marks the answer
([#3106 Marks made in a task from a request or parts the handler moved there with another signal stay out of the answer's caching](https://github.com/corten-run/corten/issues/3106)).
A default signal is not stage context for `Req` or `Signal` ([Choice 28](028-fixed-stages.md)).
Corten's own signals (a write's `finish`, an upgraded connection's work, a rebuilt request's
privacy carrier, a task's) are made untied (`Signal::untied`), and the usual request makes
none in its polls, so it pays nothing for this. A signal made in a poll for work that answers
no request is tied as well, and its marks, if that work makes any before the answer is
settled, make the answer private: never the other way round. When middleware replaces the
request's signal, the end of the chain carries its key, caller and locale marks back to the
stages in the poll in custody (`Signal::carry`; a middleware that gives every request one
signal it keeps would carry one request's marks into later answers, which only makes them
private). When middleware rebuilds a request without a signal, a caller or connection value
read can instead mark `signal::Detached`, which carries privacy marks but supplies no stage
context. As before, no carrier is made for an empty set of extensions, in an app with no
layout reads, when the selected handler discards the request without extraction. These marks
reach the answer even if a handler moves the request it was given to a task. What stays
unseen has no link to the route: a bare render (`to_html()`) in a moved task, whose text is
placed, as the handler's watch does not see it either (above), since the text is a `String`,
which carries no mark, and the task's thread is not the route's poll (a `Rendered` made there
and placed, or `req.rendered` through a moved `Req`, carries it); and a caller or connection
read in a moved task from parts with neither a signal nor the separate carrier, or a read
through a replacement signal not tied to the request or carried by middleware.
Seeing those would take a link
Corten does not have: a second copy of the stages' signal in the request's extensions, under a
type of Corten's own an app cannot name (one allocation more on every staged request, and
still gone where the app rebuilds the extensions), or a count of such marks shared across
requests (which would make other requests' answers private, an app's tests' among them).
Neither can it be refused: a draw or a read in a task cannot tell whether what it makes will be
placed in a route's answer, and both are fine in work that answers no request. Each needs a
handler that moves the request itself and gives it no signal, or one made in the task; the guide
says to make the `Req` and read the caller in the handler and move those, and to render with
a moved `Req` (`req.rendered`) and place what it gives. Marks made after the answer was settled (a task not
awaited, a body sent later) are not seen by any watch, here or on main. The thread's mark is left set where it
was before or the poll made it, also when the poll unwinds, so a route polled inside another
(a handler that answers a request of another app in process) marks the outer one too: an answer
made private that could have been shared, never the other way round. Only `Keyed` and the
error page's custody (below) read the mark, and clear it first, so one that an app's
middleware or another request left on the thread counts for no route. An unstaged route has
no stages and keeps its watch alone (above).

The app's error page (`ErrorPageFn`) runs after the route, outside `Keyed`, and its extractors
see the request again (`page::Asked`, with the request's signal), so one of the app's own
could replace or take that signal there, and a caller read then went unseen (a key drawn
there was already seen by the error page's own watch, which reads the thread's draw whatever
the signal). An error page in place of a handler's own failure goes out with the
`Cache-Control`, tag and date it writes, unless the failure names `private` or `no-store` in its
own caching headers or another Corten app this one relays inline marked it as one visitor's
(`cache::Marks`), so such a page did reach a shared cache
(`tests::cache::marks_an_error_page_made_through_a_replaced_signal_reach_the_answer` fails at
`49712a33d` for a caller read through a replaced or removed signal, which went out
`public, max-age=60` with the CDN headers, and shows a page that reads nothing kept shared
there and here; its rows for a key passed at both before `Req` required stage context. An
error page that removes the context before taking `Req` now uses the unshared fallback.
The test also fails there for a locale negotiated in a task through a signal made in the
error page's poll, behind a route and behind a write
refused as cross-site, whose refusal reads the marks itself). Its work is polled in
custody of the request's signal too, by a future that wraps it in its box
(`signal::InCustody`, made in `page::error_page_fn` with the request's signal from its
extensions), which gathers the signals tied to it as it ends, before the app reads the marks
it settles the error page by. Holding the custody in `page::error_page`'s own poll instead
(around the submit-key watch it already makes) put the signal in that future, which a staged
request's future holds whether it fails or not, and cost every ordinary request 44 to 56
instructions (0.41% to 0.52%, counted as below); in the box only error pages pay, measured
below.

The first fix for that issue (`9049646e4`, not merged) instead made private, with no tag, every
answer of a staged route whose handler took an extractor of the app's own, drew or not, since
nothing could prove which request a nested extraction used. That left a handler's own `Req`
of the whole request uncovered, and cost every such route shared caching and `304`s, with one
allocation and 172 bytes more a request: a `Public` text through an app's own `State` that
returned a constant went 200/200/304 to 200/200/200 over a GET, a repeat and a revalidation,
and ran its handler three times where it ran once. The custody covers both paths and leaves
a route that draws nothing as it was. It does not make the kept store safe for an extractor of
the app's own (the #2031 case above): what one reads is not in a kept page's key, so that
stays decided by which implementation fills each argument (above).

Measured on 2026-12-11 under callgrind and DHAT (Valgrind 3.26.0, Rust 1.100.1, an Ubuntu
26.04 container), as the difference between 1,200 and 200 requests through the router in
process, one at a time, behind a middleware that marks every answer `public, max-age=60` with
a tag (a scratch loop, not committed), at main (`f0cbf9be6`), the first fix (`9049646e4`) and
this change (`29513b88f`), instructions a request: a handler taking a `Req` that answers text
15,120, 15,120 and 15,129 (+0.06%); one whose text holds a new submit key (`req.rendered`)
18,775, 18,775 and 18,814 (+0.21%); a handler that also takes an extractor of the app's own
and draws nothing 15,244, 16,550 (+8.6%, made private with no tag) and 15,254 (+0.07%, still
shared with its tag); and that one drawing a key 18,896, 19,133 (+1.25%) and 18,935 (+0.21%).
Each count is the same within 1.1 in a second round in the opposite order. Allocations a
request are the same at all three, but for the first fix's route that draws nothing, 19
blocks and 5,886 bytes where main and this change take 17 and 5,706. The 9 instructions more
on every staged request are the thread's mark cleared and read around each poll of the route;
the 39 on a keyed answer add the mark where the key is drawn and giving it to the stages'
signal, an answer that goes out private either way. No future is larger: the custody is a
local of `Keyed`'s poll. These are instruction counts, not cycles.

Tying a `Req`'s signal to the stages' and noting a read that finds no signal (above) came
after those counts, and were counted the same way with another scratch loop (so compare
within each set), on 2026-12-11 at main (`14397b31e`), the custody alone (`98713f30c`) and with
them (`116063087`), instructions a request: a handler taking a `Req` that answers text
12,703, 12,712 and 12,738 (+0.28% on main); its text holding a new submit key 16,007, 16,047
and 16,102 (+0.6%); a handler that also takes an extractor of the app's own and draws nothing
12,684, 12,693 and 12,719 (+0.28%), and drawing a key 16,091, 16,131 and 16,187 (+0.6%); and
one whose extractor of the app's own puts another signal in the request and draws nothing
13,327, 13,336 and 14,149 (+6.2%). Each is the same within 1.1 in a second round in the
opposite order. Allocations a request are the same at all three (16 blocks for the text),
but for the route whose extractor puts another signal in, which takes 23 blocks and 5,651
bytes where main takes 19 and 5,427: its `Req`'s signal is kept on the stages' signal (an
entry in its list and the list itself) for as long as that signal lives, until the response body
ends or longer while the app holds a clone of it. The 26 instructions more
on every staged request than the custody alone are the stages' address left on the thread
for each poll and compared by each `Req`, and the look for tied signals before the answer is
settled. A request rebuilt without the page context now fails to extract `Req`, rather than
tying a synthetic signal. That missing-context path was not counted.

Tying a signal made in a poll and keeping the error page in custody (above, #3106) were
counted on 2026-12-11 with `crates/corten/tests/router_cost.rs`
(release, Rust 1.100.1) under callgrind and memcheck (Valgrind 3.26.0, an Ubuntu 26.04
container), as the difference between 1,200 and 200 requests divided by 1,000, in two rounds
in opposite orders, at main (`49712a33d`) and this change (`445befaa8`), instructions a
request: a staged `GET` whose handler answers text 10,815.1 and 10,815.0; a text answer under
an API 8,510.0 and 8,510.0;
a write to an app that keeps pages 11,265.9 and 11,265.9; a 404 drawn by the default error
page 17,063.7 and 17,238.8 (+175, +1.03%); and a 405 drawn by a rendered error page
(`rendered_method_refusal_cost`) 18,059.0 and 18,236.0 (+177, +0.98%). Each is the same
within 1.1 in the second round. Allocations a request are the same at both (17, 13, 19, 25
and 28 blocks); an error page takes 8 bytes more (8,358 against 8,350 for the 404, 9,114
against 9,106 for the 405), the request's signal held in its box. The error page's 175 are
the wrapper's: the signal found in the request's extensions and cloned, the larger box
filled, and the custody started and ended around each poll, with the tied signals gathered
as it ends. The staged future is the same size at both (2,472 bytes,
`router::tests::staged_page_future_sizes`). An earlier head that held the custody in
`page::error_page`'s own poll (`b58c0a4db`) counted 10,858.9 for the `GET` (+0.41%), 8,554.0
under an API (+0.52%), 11,321.9 for the write (+0.50%), 17,183.6 for the 404 and 18,167.1
for the 405, its staged future 2,744 bytes against 2,472, over that test's bound. None of
these requests passes a middleware, so carrying a rebuilt request's marks (`Signal::carry`,
a call and three atomic loads on a request a middleware rebuilt, whose answer is already
boxed) was not counted. These are instruction counts, not cycles.

The error page still pays for custody, but preparing the head its extractors read offsets
part of that cost. `Asked::parts` reserves for the headers present and moves each straight
into the head, without building and walking an array of header names and values. An app
without layout reads kept no layout starter, even on a forwarded request, so the error
page need not look one up. The counts are for the two changes together.
Counted as above on 2026-12-11 (two opposite-order rounds, base `49712a33d`, custody
`582f7bf1f`, which differs from `445befaa8` only in this document, then `64215f507`):
the 404 took 17,064, 17,239 and 17,137 instructions a
request, the 405 took 18,059, 18,236 and 18,135 (rounded; both rounds). That leaves 73
(+0.43%) and 76 (+0.42%) over base. The ordinary text, API and write controls stayed within
one instruction of base. The error pages still take 25 and 28 allocations and the same
extra eight bytes as the custody wrapper. Neither these counts nor the controls establish a
cycle or latency change; none of the five cases starts layout reads.

A keyed answer also loses a date it was given (`Last-Modified`), as it loses a tag: Corten
answers no `If-Modified-Since` itself, but a `304` the app or a middleware gave to one would
keep a body whose key the browser may already have sent
(`tests::cache::marks_made_through_a_replaced_signal_reach_the_stages` fails on main for it).

An earlier head (`cf2ea1a01`) set a flag of the thread's there instead, which each
poll of the stages' chain read and reset: a middleware that polled `next` on a scoped thread
and rebuilt both sides sent a keyed `Public` answer as `public, max-age=60`
(`tests::cache::an_answer_a_middleware_rebuilt_on_a_thread_of_its_own_keeps_its_submit_key_from_shared_caches`
fails there). The watch marks the answer alone: every
staged route's answer comes back that way, so an earlier head's mark on the request's signal
from the watch as well was a second of the same, which no test needed, and it held the
request's signal in every watched route's future. An earlier head (`9c8cd07e7`) gave the
stages' signal to the route's side of the chain in the futures `next` makes, a pointer
more in each: 87 instructions a request were copies of that larger future and 66 polling the
one that held the signal. Here the route's future holds the signal once, in `Keyed`, and the
404 for a path under an API that a route outside it matched is made as that future is
polled rather than held in it from the start, so the future is a few words where it held a
whole response: with the response held and the signal beside it, the stages' poll called
`memcpy` four times a request where main calls it once (87 instructions more on the settle
test's `Public` page, callgrind), and once again with the 404 made as it is polled. Making the
404 as it is polled is cheaper with or without the mark, so main given only that change is
the control the counts below compare with as well. The mark costs the usual request a look
for it in the answer's extensions, which the usual answer has none of, and a read of the
signal's byte before settling. The notice and the key share that byte, each set with an
atomic `or` where main stored the notice with a plain atomic store: the key is set on
whatever thread polled the answer and the notice on whatever task renders, and nothing orders
the two, so a store of one bit could clear the other; a byte of the key's own would make every
signal 8 bytes larger without `zones` (its shared state 136 bytes, 144 with one more, read
with `size_of` at main). So this change to the request path is measured, not counted
([CONTRIBUTING](../../CONTRIBUTING.md#pull-requests), item 2): the notice's store became an `or`
(`fetch_or`), the key's `or` is new on a request whose answer drew one, and the key's relaxed
read is new on every staged request. Request provenance that
survives a rebuilt request was to come from
[#1890 Drop CDN caching headers from answers that are one visitor's alone and from unanswered failures](https://github.com/corten-run/corten/pull/1890),
which marks its failures on the answer instead and has none, so this is the watch's own.
Held beside the handler's work in the future the route already makes, the watch adds a read and
a reset of a thread's mark around each poll. A request answered in process from inside a
handler (one that polls another route on its own stack) is polled within the outer watch, so
a key the inner answer drew marks the outer one private too, even when the handler drops the
inner answer: a private answer that could have been shared, never the other way round; the
inner request's own answer is marked through its own signal. Measured on 2026-11-26 with
`tests::cache::what_settling_a_page_costs` under callgrind (Last checked), instructions a
request at main (`9b8834fcc`), at main with only the 404 made as it is polled (`da6420d62`,
the control, not for merge) and with this change (`d10bedc5f`): a `Public` page given from
the store 16,044, 15,991 and 16,009 (-0.22% against main, +0.11% against the control); one
made for each request (`kept_answers(0)`) 19,015, 18,962 and 18,976 (-0.21%, +0.07%); a
`Public` JSON body given 15,580, 15,527 and 15,545 (-0.22%, +0.12%), made for each 54,247,
54,194 and 54,163 (-0.15%, -0.06%); a `Public` text body from an unstaged route 7,736, 7,736
and 7,764 (+0.36%), which no stage runs, so the 404 changes nothing there and the 28 are the
watch around its handler (by function at `613ced773`); text from an unstaged route that is
not `Public` 6,439, 6,439 and 6,438; a private page, whose form draws a key, 17,537, 17,484
and 17,591 (+0.31%, +0.61%);
and a `Public` page with a keyed form 21,391, 21,338 and 21,508 (+0.55%, +0.80%). Each count
is the same within 1.2 in two rounds in opposite orders. By function, against the control,
the page given from the store counts 24 more in the stages' future, which read the signal's
byte and settle with it, 8 in `page::run`, which polls `Keyed`, and 5 in settling, less 18
polling and dropping the futures around it; the 53 by which the control is under main are
building, moving and dropping the route's side of the chain, which held a whole response (24
dropping it, 18 in `page::run`, 15 in `middleware::handle`). The private page
adds the look for the mark the stages make (`cache::unrepeatable`, 59), 35 in `page::run`
where `Keyed` finds the mark and marks the signal, 27 in the stages' future and 7 reading the
mark's type, with settling 7 fewer; the keyed page, whose watch marks the answer too, looks
for the mark once more (118 in all), and its settling and watch count the rest. At
`613ced773`, with `Keyed`'s poll `#[inline]` rather than `#[inline(always)]`, the page given
from the store counted 40 more, the private page 36 and the keyed one 35. Against the same
main, `cf2ea1a01`, the thread's flag in place of the signal, counted 16,098 for the page given
from the store, 19,065 for one made for each request, 15,633 and 54,252 for the JSON, 7,770
for the unstaged text body, 17,676 for the private page and 21,593 for the keyed one, and
`66d66c28e`, the signal without the 404 made as it is polled, 16,142, 19,109, 15,678, 54,297,
7,764, 17,724 and 21,641 (+0.61% for the page given from the store, the three more calls to
`memcpy` above); `9c8cd07e7` counted 16,198 for the page given
from the store (+0.96%), 19,166 for one made for each request, 15,734 and 54,354 for the JSON,
7,766 for the unstaged text body, 17,886 for the private page (+1.99%) and 21,807 for the
keyed one (+1.94%); `7a7ac7aa8`, whose watch marked the request's signal as well, counted 34
more than `9c8cd07e7` for the page made for each request, 20 for the JSON made for each and
44 for the keyed page, the signal each watched route's future held, and the other cases
within about 1. No `may_share` is left in the release build's symbols, so saying whether an
answer may be `Public` is not a call. These are instruction counts, not cycles, and the
shared byte's `or` and read are among them only as instructions: what they cost under load on
a quiet host is not measured here. With
`bench/request-cost` (Last checked), instructions a request, median of three, main, the
control and this change read `get` 18,335, 18,284 and 18,224 (-0.61% against main), `post`
22,785, 22,735 and 22,673, `text` 17,181, 17,131 and 17,073, `page` 43,222, 43,172 and 43,146
(-0.18%), `get-browser` 23,875, 23,825 and 23,764, `text-browser` 25,827, 25,777 and 25,721,
`page-browser` 221,837, 221,787 and 221,762, at a depth of 16 `get` 16,200, 16,150 and
16,089 and `text` 15,056, 15,007 and 14,949, and `unstaged` and `pipeline` within 2, with the
same allocations and answers; `cf2ea1a01` read `get` 18,316, `page` 43,240, `66d66c28e`
`get` 18,346 and `page` 43,271, and `9c8cd07e7` `get` +77 against main, `text` +90 and
`page` +111. The future a staged page's stages run is 2,472 bytes at main and the control,
2,480 with this change (the reference to `middleware::Ends` that `Next` carries) and was
2,488 at `9c8cd07e7`, the handler's 760 at all of them (`staged_page_future_sizes`); with
`Ends` owning the stages' hold on their signal in place of the reference (`273e27b05`) it
was 2,480 too, and `bench/request-cost` read 7, 5 and 8 more than `66d66c28e` for `get`,
`post` and `page`. Watching a page's and a JSON answer's handler too adds the watch to a
page route that had none (an `HtmlResult` handler): `bench/request-cost` (Last checked,
2026-11-26), `e4a2e3db1`, whose counts are `d10bedc5f`'s above, against `6fbba4f8d`, reads
`page` 43,146 and 43,173 (+27, +0.06%; -0.12% against main's 43,223) and `page-browser`
221,762 and 221,788 (+26), the read and reset of the thread's mark around the handler's
polls, every other case within 1, at a depth of 16 too, with the same allocations and
answers; the futures are the same size, 2,480 and 760 bytes in release and 3,152 and 760 in
a debug build. In `what_settling_a_page_costs`, whose `Public` answers were watched already
and whose private page is routed by Corten's own `router::get`, which is never watched, every
case is within 2.4 of `e4a2e3db1` in both rounds (the page given from the store 16,009 there
and 16,010 and 16,011 here, one made for each request 18,975 and 18,976 there and 18,977
here) but one: a `Public` JSON body made
for each request counts 54,164 and 54,188 (+25), which by function is `Json`'s
`into_response` no longer folded into `Public`'s (96 more there, 72 fewer in `Public`'s), an
optimizer's choice in that binary rather than work the request does. The review's later
changes were counted on 2026-11-27 (Last checked) at `e4a2e3db1`, at `b910dedf7` and with
them (`3431fd85b`), in two rounds in opposite orders, each count the same within 1.6, with a
plain `JsonResult` route added to `what_settling_a_page_costs` (`json-private`, made with
`route::get` and so watched since `6fbba4f8d`): it counts 50,427.3, 50,434.3 and 50,479.3
(+52, +0.10% against `e4a2e3db1`), the same made for each request, so its watch is 7 and the
rest is the look for the request's signal that `middleware::handle` makes on every staged
request, which adds 38 to 45 to each case (a `Public` page given from the store 15,995.0,
16,002.0 and 16,040.1; a `Public` JSON body 15,532.2, 15,532.6 and 15,576.6; the private
page, whose key is settled where `cache::keyed_private` is, 17,585.7, 17,585.7 and 17,629.7;
one behind a middleware that reads the caller 20,385.9, 20,386.9 and 20,430.9). A page in an
app with layout reads counts 37,009.0, 37,009.0 and 37,077.5 (+68.5), 58 of them in `handle`,
which looks for both there; with the signal in the fill's box (`792100504`) it was +143, the
box's future 63 more. With `bench/request-cost`, `b910dedf7` and `3431fd85b` read `get`
18,224 and 18,268 (+44, +0.24%), `post` 22,674 and 22,717, `text` 17,074 and 17,118, `page`
43,173 and 43,219 (+0.11%), `get-browser` 23,764 and 23,808, `text-browser` 25,723 and
25,766, `page-browser` 221,790 and 221,837, at a depth of 16 `get` 16,090 and 16,133 and
`text` 14,950 and 14,993, and `unstaged` and `pipeline` within 1, with the same allocations
and answers and 8,470 to 8,471 bytes for each idle connection at both; by function
(`792100504`, whose `get` read 18,266) the look is 35 in `handle` and 7 reading the signal's
type. Looking for a layout read's fill in every app as well, as `b910dedf7` did, counted
about 20 more (`899e8dd13`, `get` 18,286). The futures are 2,480 and 760 bytes at all three
(`staged_page_future_sizes`, release). A `req.rendered` adds a read of the flag its render
set and a branch, and the signal's `or` only when it drew a key. The scan of
`Cache-Control` for a `no-store` (`cache::keyed_private`) is made only on an answer that
drew a key and whose header is a plain `private`; on one with a `no-store` too it takes the
place of the branch that answer took before. These are instructions, not cycles. A first
version, a router endpoint around the handler, cost the page made for each request 149 more
and the private page 24, from a second copy of the answer and a second form of every route's
call. A render that reads
the mark for itself (a page's, a patch's, one made with `req.rendered`) leaves a key drawn
before it for the watch, also when it fails: a field rendered to a string and placed in a
page as markup. The watch does not see a key drawn outside the handler's polls, or on another
thread during one (by a task it spawned, a render it handed to a blocking task, a thread of
its own): one a bare render (`to_html()`) draws there is kept with the answer and sent
`public`, as its route wrote. A render that marks the signal itself (a page's, a patch's,
one made with `req.rendered`) does not rely on the watch and is seen on whatever thread it
runs. Nor is a key
drawn as a body is sent after the handler returned (`Media::stream`, a relay's body whose
code renders as it is read, a live stream's fragments), one already in bytes the app relays,
or one in a feed's rows, snapshot or replay: the guides say such an answer is not `Public`
and a per-visitor key never goes in a feed. Making the
mistake a compile error instead (a key field that renders only into something that carries
the mark) was looked at and not done
([#1863 A `Public` answer with a submit key its handler rendered to a string is sent to shared caches as one any visitor may be given](https://github.com/corten-run/corten/issues/1863)):
a key is drawn inside an outer view (a form, a component, a branch taken at run time), and
that view's `to_html()` gives a plain string, so the mark would have to be in every view's
type through `html!`, components, `dyn Render` and an app's own `Render`, whose
`render(&self, &mut String)` writes any field to a plain string; and it would refuse what
apps use, a live stream's fragment that draws a form (`Fragment::new(view.to_html())`) and
a view rendered to text for a test or an agent's tool result. `Json` of bytes the app holds (`json::Raw`) is
left out by its type: it keeps its compressed forms itself, so the store would refuse
every one. In a build without `compress` it holds none and is left out all the same, so
outside an API its tag is hashed for each request there, as before this. An API's `Access-Control-Allow-Origin` is
written from the request's `Origin` by the stage after the handler, so it is no part of a
kept answer and no site is sent another's. Outside an API the stages send a request that
asks for JSON first for the browser alone (`private`), as one form of a page's URL; the app
still keeps the handler's answer for it, since its own key knows the form.

A write drops what is kept at its path, whatever the query, since a named post is
`?do=name` at its page's path, whatever it is answered. That is wider than RFC 9111
section 4.4 asks (a write that did not fail): a handler that answered `4xx` or `5xx`,
passed its deadline (a `503`, or a `408` while it waited for the body) or lost its client
may have written first, and its status does not say; work that outlives its request
(`Signal::finish`) counts again when it ends. The router's own `405` and `501` count as
well: a middleware met the request first and may have taken the write itself, and leaving
them out by a mark the router set was tried and left a page stale in that case. The price is
that any client can have a kept page made again: one write to a path drops every copy kept
there (each query, host and language), and each is made again by the next request for it.
Each costs what the page cost before the app kept pages and the copy into the store. Only
a write that does not reach the app's middleware is not counted: one another site sent, one
for a host the app does not answer, or one a layer in front (`App::layer`) answered
itself. A write that went through also drops the place on
the site its `Location` or `Content-Location` names. A write is counted when it is answered or dropped, so one whose
effect lands later (a task the handler did not wait for, a store whose readers lag) can
leave a page as it was for its lifetime and its windows past it, which the route wrote and the
guide says.
Writes are counted by a hash of the path with its escapes decoded, and a kept page stands
only while the count is the one its request found before its handler ran: a write takes no
lock and searches nothing, and a page whose handler was reading while the write went
through is not kept. The store checks the count before reading the body and again after
reading it, under the lock that serializes replacements. If the count changed while the
body was read, the original request still gets its answer, but that answer is not kept
and cannot evict a copy made since the write. A write after the last check makes the
entry fail the lookup's existing count check; a newer fill cannot enter the store until
the older one releases the lock. Neither the body read nor the write takes that lock.
There are 65,536 counts (256 KiB, made with the first answer the app may keep,
so an app that makes none holds none), and a write to another path drops a
given kept page early once in 65,536 times, which costs that page a render.
`KeptAnswers::changed` lets a handler or an opted-in app task count an explicit local
change after it becomes readable. It uses the same path count (or the early count when
the per-path counts do not exist yet), so the same checks reject a late fill. App setup
opts in once and passes the handle to route state or tasks; the completed router binds it
to its own store without making the handle keep it alive. A clone of the handle writes a
reference count every worker shares, and the router clones a route's whole state for each
request, so a handle in a state adds that write to every request of every route under it.
The guide gives it only to the state of the routes that write (an area's or an API's own
state, or `Methods::with_state`). Not chosen: a `Copy` handle, which needs an allocation
leaked for each app built (tests build many). It adds no request extension,
including on rebuilt requests, and a forwarded request does not carry the sending app's handle.
A change in another instance, a purge at a CDN in front, and a request's `Cache-Control: no-cache`
do not drop a kept answer here.
The lifetime and the windows past it still bound what this process can give again if it is not
told of a change.

Not chosen: in front of the middleware, for the reasons above, though it would save the
stages too; holding a page's whole render buffer, which is an eighth larger than the page
and as large as the last page rendered, or asking the allocator to shrink it to the page,
which jemalloc does by moving the page for most lengths (above); asking the marks whether
or not the store has room, which spares the copy for every URL asked for once and makes the second visitor of every page wait for its
handler in an app whose pages all fit; a mark that holds part of a hash of its URL, which
another URL takes, so that the rule fails toward an answer that is not kept and a store
with more pages than marks forgets them; a mark that ages (an answer kept only when its
URL was last asked for within the answer's lifetime), which spares the copy for a URL
asked for less often than its page lasts and gives up kept answers to do it
([counts for both alternatives](https://github.com/corten-run/corten/blob/160e1bf8c8c1ba83b6c644f038cee5b195dc7b2a/docs/design.md#L9355-L9361)); a count of asks with a threshold above two, for a gain no round has shown; a mark
for each language, which costs a second run for each of a page's copies; a mark for a
URL whatever its host, which shows one host's visitors, by an `Age`, what was asked of
another; marks that are never cleared, which say nothing once most are set; a table of
one size whatever the bound, since the rule runs only in a full store and what a full
store holds follows its bound; a list of the URLs asked for, which grows with what
clients send; leaving out a write by its status (a `4xx`, a `501`) or by a mark the router
set on the ones it refuses, each of which left a page stale in a case a review found; off unless asked for, which leaves the cost on every app that already said its
pages are public; a page for one visitor kept by caller, where a mistake in the key shows
one user's page to another ([architecture](../architecture.md#what-belongs-in-the-framework));
honoring a request's `no-cache`; a way for an extractor of the app's own to say it reads only
the URL ([#1799 A page whose handler takes an extractor of the app's own is never kept](https://github.com/corten-run/corten/issues/1799)),
a second way to read what a route's query fields (a `FromQuery` type for a rule over the
fields it declares) and `Uri` already read, with which a page stays eligible to be kept; removing a written path's pages by a search of the store or
a second index by path, which a write would pay for under the store's lock; a sweep that
removes pages as their lifetimes end, since a page that no longer stands is replaced when it
is next asked for and goes when room is made; and, left for changes of their own,
every `Public` body kept whatever its size
(what this first did, for the 3.9% and at the price of the 13.8% below), a least size other than the one the
compressor starts at (by instruction counts a body asked for with a coding named gains from about 350 bytes, and at 1,024 it gained nothing shown in cycles; no size under 1,024 was run), a way for a route to say its bodies are
worth keeping (a second way to say what `Public` says, until an app shows the handler it
would be for), a count over all of a route's answers in place of a run (a route whose
bodies grew would wait on its past), one copy
of a body for both ways of asking where its handler does not take `Req`, a bound on the runs
that make answers again beside the one for each copy kept, a run of the middleware for them
(it would meet a request no client sent), one render for requests that miss together, and one
copy for each locale rather than for each `Accept-Language` sent.

Counted for [#3200 Answer an implicit HEAD from the kept GET response](https://github.com/corten-run/corten/pull/3200)
with the same `router_cost` probe at base `f97c73753` and `e4e33be97`, release, all features,
x86-64 Linux, Rust 1.100.1, Callgrind and DHAT 3.24.0. Medians of three alternating pairs,
subtracting 200 requests from 1,200: an identity GET hit went from 17,779 to 17,798 instructions
and stayed at 22 allocations; identity HEAD went from 24,732 to 20,676 and from 29 allocations
to 23. With a gzip offer (page below the coding threshold) GET went from 21,333 to 20,237
and HEAD from 24,722 to 20,664. A plain staged GET went from 12,066 to 12,079, still 17
allocations. A fresh identity fill went from 29,950 to 30,024, still 37.006 allocations per
request, 64 fewer bytes. A data client's kept identity GET went from 18,219 to 18,237, still
25 allocations. Neither asks for a tag. The small increases are outside the base windows:
dispatch records the HEAD selection and the store checks it; the smaller fresh entry also
changed allocator work. These are not cycle or contention readings: HEAD now takes the store's read lock.

Stands on: measured (giving back the catalog page rather than running its handler saved
14.5% of cycles without compression and 46.3% with compression, the medians within 12
alternating pairs for each. Both were lower in every pair; the one-sided 95% bounds were
12.7% and 43.2% fewer. Bodies matched; the headers differed in `Age` and, with compression,
the tag. This was `44323327e` against `60a77b231`,
one server CPU, 64 connections, 500 unevenly requested URLs. It does not establish a gain
on private requests. Reading the headers in one pass and reserving room in the copied
response head together cost 44,221 rather than
45,170 instructions per hit in the catalog probe, `a383ca3d8` against `13b1252a9`
under callgrind, 1,300 requests less 300);
measured (admission changes when the store fills. On a dedicated Xeon 8280, four starts
of ten alternating pairs, checking for a second request to a new URL cost 17.1% fewer
cycles than keeping every answer when each URL was requested once, but 11.2% more when
each was requested twice, `89ca521ca` against `ab2082b3b`. There is no measured
distribution for apps in use. In the simulation at `16f2f5480`, with 4,000 popular URLs
and three requests in ten from a crawler visiting new URLs once, the rule copied 2.1%
of answers instead of 38.7%; when every URL was requested twice together, it ran the
handler for 96.9% rather than 50.0%. The size of the first-visit penalty with room is
not settled. At the keep-every-answer baseline, before the cuts to a miss, a new URL cost
108,731 cycles against 68,006 with the store off (30 pairs). Fault counts suggest first
touches of memory contribute; they do not isolate their cost);
measured (the byte bound covers the accounted bytes of kept entries and their coded
forms, not the index tables or process RSS. Three passes
over 40,000 catalog URLs with a 32 MiB bound settled 57.8 MiB above baseline with glibc
and 35.2 MiB with jemalloc. For a 6,124-byte page, keeping a compact head, entry and key
held 7,112 bytes in ten allocations rather than 7,648 in eleven under jemalloc 5.3.0
at `23a98a7e9` against `a02c81e86`. All four +1% cycle bounds passed on the dedicated
Xeon 8280, 100 fresh-start pairs each, `d3bb2e0e4` against `04530f7e0`; even a private
control with unchanged instructions ran 1.94% fewer cycles, so the cut earns no claim
of a cycle saving. Copying the page to length remains preferable to shrinking its buffer:
jemalloc at `bfb957ebb` spent 497 to 665 extra instructions at seven of nine lengths,
where shrinking moved the allocation. Larger pages and multi-core contention remain unmeasured);
measured (without a route that can keep a page, no write needs a count: 15,787.4
instructions with the store on or off in four paired in-process callgrind rounds at
`6984b2ac4`; on the Xeon 8358, 140 pairs against `fc86d8eff` ran 2.8% fewer cycles.
Even with a public route, delaying per-path counts until an answer can be kept saved
979 instructions on a write to the 13-byte path when the only public body was too small,
at `aa34d8d78` against `1091ae766` (three callgrind rounds). Once a page was kept a
write cost 20 more instructions and a hit five more; no cycle difference is established);
measured (for bodies, the 1,024-byte floor avoids storing cheap constants; it is not a
measured crossover for every handler. Keeping all bodies with compression off saved
3.9% of cycles for generated JSON but cost 13.8% for a constant at `8ef8ee2ad`.
With a browser's codings, keeping the catalog JSON saved 48.1% versus its handler at
`69c8fb1bf` against `c26cbdb5a` (Xeon 8280, six starts of eight pairs); a generated
sitemap saved 84.7% at `05ead69a7` against `73f38661f` on the same protocol. The body
need not compress to benefit: reusing the tag of an in-memory PNG with four codings
offered saved 8.9% at 8,000 bytes and 47.7% at 1 MiB; at the floor the 0.6% difference
matched the same-build control, so no gain was resolved
(`af70bde86` against `e133aae42`, six starts of eight pairs per case). With no coding,
the 8,000-byte PNG cost 5.0% more; a CSV without the compression feature cost 3.8% more,
both outside the declared 3% margin. After reducing the work per hit, the identity PNG
against its handler still cost 1.3% more at 8,000 bytes and missed the 3% margin by
0.02 points at 1,024 (five placements on each of the Xeon 8358 and 8280,
`evidence/cheaper-ask-1925`). The tag's hash read every byte then; it takes about half the
instructions since [Choice 101](101-page-tag.md), so reusing it saves about half as much, by
those counts: these runs were not taken again. The floor stays at 1,024: it was set to keep
cheap constants out, not at a crossover, no gain was resolved there before, and what a kept
body saves besides, its handler, writing and compression, has not changed. Shorter bodies,
handlers waiting for storage, cookie traffic, and files competing with pages for space could
change the tradeoff);
measured (on a hit, reusing the cache mark and writing a small `Age` without allocating
took the 8,000-byte PNG from 28 allocations to 25 and from 38,736 instructions to 37,412
on one connection with browser headers, `0a2dc9b32` against `7794749ad`. Placement and
process starts varied by as much as the cycle differences. The four-digit decimal table
is 38,890 bytes. At age 1,005 it saved 1,056 instructions and two allocations over a
three-digit table for 36,032 extra bytes of read-only data (`48df6c67c` and `c25d263a9`,
glibc, one callgrind count per age and form). The smaller forms did not meet the target
of about 100 instructions from the table. Past its end, a proposed buffer saved an
allocation but did not pass its cycle gate: on the Xeon 8280 with jemalloc, 30 placements
of eight pairs, the upper bound at 10,005 seconds was +1.10% and the control itself did
not resolve +1% (`8d02090bf` against `14126d2a8`). The buffer did not ship.
The [full measurements and their limits](https://github.com/corten-run/corten/blob/160e1bf8c8c1ba83b6c644f038cee5b195dc7b2a/docs/design.md#L9125-L9928)
record the controls, code placements and allocator results; the evidence tags and
dated protocols are under Last checked); platform (a shared cache may keep
an answer for `s-maxage` and else `max-age`, sends its `Age`, and invalidates the target and the
`Location` of a write that did not fail: RFC 9111 sections 4.2.1, 5.1 and 4.4; a recipient
counts an answer's lifetime less its `Age`, section 4.2.3; for HTTP/1.1 an absolute-form target
supplies its own authority, RFC 9112 section 3.2.2; a stale answer may be given while it is made
again or in place of a `500`, `502`, `503` or `504` for the seconds it names, RFC 5861
sections 3 and 4, and never with `s-maxage`, RFC 9111 section 5.2.2.10); reasoned (the connection to the app
speaks HTTP/1.1 ([Limit 14](../design.md#limit-http1)); the store answers only origin-form requests,
whose target is a path and query and whose host comes from `Host`, and invalidates using the
authority the write requested; the inputs a kept page's handler may take read, of a whole
document's `GET` without credentials, its URL, its `Host` and, for its language,
`Accept-Language`, which is the key, and of a body's `GET` those and whether JSON was asked
for first, which is in its key too; the stages after the handler read the request and the
answer and nothing the handler held, so they treat a kept answer as its own); bet (an app that
marks a page `Public` means the lifetime it wrote also with no CDN in front, an app's
`Public` bodies are asked for mostly by clients that name a coding and carry no cookie
but the time zone's (a browser with a session, consent or analytics cookie is its
handler's, as for a page, and gains nothing by this), and
are worth a second copy in memory while kept, and the hour
`seo` writes for a sitemap or `robots.txt` where it wrote none, and does in its
handler nothing that must happen for every request; markup with a form's new submit key
that only the watch sees (a bare `to_html()`) is rendered by the handler itself on the
thread that runs it before it returns, not by a task it spawned, one it handed a render to,
a thread of its own, a body sent after it returned or a feed's rows; an app's own answer type is rare,
so the watch its route always runs costs an app little; no app finishes work again and again on the
`Signal` of a write from before its first answer that may be kept; an app's kept answers
are given again at ages of 1,000 to 9,999 seconds, which a lifetime of an hour reaches,
often enough to be worth the 36,000 bytes of the table's fourth digit); value (fast and proven fast; standards
first, the app being a shared cache as RFC 9111 describes one; mistakes fail at compile time,
what may be kept being known from the route's types, and which of a body route's answers
are, as each is made; good defaults, easy overrides, with one
setting for the bound, README Values).

Revisit when: apps report pages shown past what they meant, so the default should be off
or the lifetime the app's to set apart from `s-maxage`; the runs that make answers again are
found taking an app's database or CPUs from its requests (many copies past their lifetime
asked for together), so they should have a bound; an app's `Public` handler is found needing
what its middleware sets outside the request (a task-local), which such a run does not have; an app's handler for bodies under
1,024 bytes waits on a
database or another service, so keeping them would save more than asking costs and the
rule should be the route's to widen; a kept body near 1,024 bytes whose handler makes nothing
is measured costing more than its handler, now that the hash it spares is halved, so the floor
should rise; an app's kept pictures or downloads turn its pages
out of its store, or hold more memory than its handler's own copy of them is worth, so
files should have a bound or a rule of their own; most requests for an app's kept files
name no coding (a CDN or a client that asks for none), and a kept hit still costs more
than the handler's own answer, so the rule should read how a route's files are asked for; most
of an app's visitors carry a cookie, so its kept files are given to few of them and the
second copy is held for little; an app's page route answers pictures or small files
in its page's place (`PageOr`) often enough that keeping them, which the page's rule does
whatever their type, costs more than their handler saves, so a file there should be kept
by the rule for a file; apps report a sitemap or `robots.txt` an hour behind their data
with no CDN in front, so `seo`'s hour should not be the app's too; a route's profile shows its few large bodies made
for each request among many small ones, so a run is the wrong measure; an app's profile shows the copies
for URLs asked for once in a store with room, so the rule should start before the store
is full; an app's pages are made twice in a full store at a cost above the copies saved
(its URLs are each asked for a few times together, the spread where the simulation's
rule loses), so which request keeps a page should be the app's to say; a crawler's
repeated walks turn an app's store over, so a mark should age; an app must drop a page for a
change made by another instance or by a purge; the stages around the handler
become most of a kept page's cost on a measured app, so a place further out is worth its
rules; a multi-core measurement shows requests waiting on the store's lock; a count of
cycles under jemalloc shows shrinking a page's buffer beating the copy for the page lengths
apps send, those over 16 KiB above all; writes no
handler takes (a scanner's `POST /`) make kept pages again often enough to show, so the
router's own refusals are worth leaving out where the request met no middleware; the connection speaks HTTP/2, where a request's target carries its authority; an app
is found finishing work again and again on the `Signal` of a write from before its first
answer that may be kept, which empties its store each time, so such a write should keep
its path to count by; a kept answer given again with a head of many names or many values
of one name is measured costing more than its handler's map cost to clone, so the head
should be held as a map past some size; an app
is found rendering a form's submit key with a bare `to_html()` in a task its `Public` handler spawned, on a
thread of the handler's own or in a body it streams, which the watch does not see; an
app's own answer type, which is always watched, is found on a hot path where the watch's
cost shows, so such a type should be able to say it is never `Public`; an app's binary is held to a
size where 36,000 bytes count and its answers are kept for under 16 minutes 39 seconds,
so the table of ages should be of three digits; or the rule for a touched request comes
to tell where a build's code sits from what the change costs, so an older answer's
digits written to a buffer can be read again. That rule is now
[design Choice 72](072-placement-runs.md) (2026-11-23), and the buffer was read under it
(`8d02090bf`, above;
[#1983 An older kept answer's Age written to a buffer missed the cycle margins on single builds; read it across placements](https://github.com/corten-run/corten/issues/1983)):
the run did not resolve +1% on an answer past the table, the buffer's bound there was over
it, and under load it ran no fewer instructions with jemalloc and 27 to 51 fewer with
glibc's allocator. So what would have it read again is now an app found giving answers that
old, with a count under its own load and allocator that shows the buffer saving what
callgrind counts. A reading after that would take more placements than the 30 that did not
resolve that answer ([Pull requests, item 2](../../CONTRIBUTING.md#pull-requests) gives the sizing
rule and [design Choice 72](072-placement-runs.md) its assumptions), and its plan puts to
its reviewer first whether a pass can make the form against the sentence that a placement
run declared after a single-build miss does not
clear it.

Last checked: 2026-12-23 for the locale a middleware chose, on main `f9c83febc9` with that part
of the key added: `tests::cache::a_locale_a_middleware_chose_has_a_kept_copy_of_its_own` fails
before it and passes with it, and with `tests/router_cost.rs` under callgrind (release, 1,200
requests less 200) a kept page given again took 13,291 instructions (13,514 before), one made
and kept 26,128 (26,107) and one made and not kept 19,292 (19,281); 2026-12-22 for an answer
past its lifetime, `e28a3e780` against main `b18c6eaa4c`,
rustc 1.100.1, release, all features: with `tests/router_cost.rs` under callgrind (valgrind
3.26.0, 1,200 requests less 200), a kept page given again took 14,219 instructions (14,212
before), one made and kept 27,208 (27,197), one made and not kept 20,303 (20,297), an
unknown URL 17,608 (17,603) and a route with no `Public` answer 11,025 (11,019). A kept
answer's entry is 368 bytes (360), which with its `Arc`'s
counts is in the same 384-byte class of jemalloc, and the future that makes and keeps a page
1,192 (1,200). A placement run at `37f617f4d4` against `0561029779` on a dedicated Xeon Platinum
8280 read a kept page at +0.17% cycles a request (bound +0.52%) and a page not kept at -0.03%
(bound +0.15%), so both meet +2%, with each A/A resolved (tag `evidence/stale-windows-run`,
`stale-windows-plans/run/`). Giving an answer past its lifetime was not counted or timed;
2026-12-12 for `HEAD` reuse: the HTTP/1.1 parity regression
`a_kept_page_head_has_its_get_headers_and_no_content` fails at `dca15c95d` and passes at
`e4e33be97` with the ordinary identity tag rule, with cache tests for dispatch, invalidation,
refusal and miss bookkeeping. At that head, `a_kept_validator_follows_the_response_out_of_middleware`
compares the kept answer to a fresh render after the same middleware edits;
2026-12-11 for the route custody: the counts above, and
`tests::cache::marks_made_through_a_replaced_signal_reach_the_stages`, which fails at main
`142d89462` for every keyed path (`/rendered`, whose key marks the request's own signal, only
by the `Last-Modified` it keeps) and for the locale's `Vary`, keeping every quiet path shared,
and passes at `29513b88f`; 2026-12-11 for the tie and the reads with no signal: the second set
of counts above, and the same test's rows for a key in a placed fragment, a `Req` moved to a
spawned or blocking task, reads of a caller, `ClientIp`, `ClientZone` and `ConnectionInfo`
with the signal taken away, and a locale negotiated in a spawned task, which fail at
`98713f30c` and pass at `116063087`, before `ClientIp` and `ClientZone` required the scope's
context; 2026-12-11 for a request moved to a task and the error page: the third set of counts
above, the same test's rows for a request or parts moved to a spawned or blocking task with
a signal made in the poll, and for a rebuilt request's caller and locale read in a task, and
`tests::cache::marks_an_error_page_made_through_a_replaced_signal_reach_the_answer`, which
fail at `49712a33d` and pass at `445befaa8`. In the current tests, the moved-task rows that
tie a replacement signal by hand exercise the tie machinery only, not automatic tying;
2026-12-11 for preparing the error page's head, the two-round comparison above at
`64215f507`; 2026-12-02 for the earlier rebuilt-request signal skip, main `8c9f4e93e7` against
`4d8dae4860` with Rust 1.99.1 and Valgrind 3.24.0. Five normalized socket replies matched
before counting, then two opposite-order rounds of 1,000 requests per case and build. A
rebuilt request to a handler with no arguments saved five allocations and about 958
instructions for plain JSON, and five allocations and about 936 instructions for keyed JSON.
The ordinary plain, keyed and unstaged keyed controls each moved by less than one
instruction per request with allocations unchanged. These counts do not measure cycles;
2026-12-02 at `517685aa3` for a late fill: the router sequence covered by the test
`a_body_read_across_a_write_does_not_displace_the_fresh_answer` holds the old body after
admission, finishes a same-path write and observes a fresh fill and hit before releasing it.
The next GET remains a hit rather than rendering and filling again;
2026-11-26 with http 1.5.0 for a write with an absolute-form target: the router test
`an_absolute_form_write_drops_the_page_named_by_a_matching_location` checks which `Location`
invalidates the kept page; 2026-11-23 for the buffer past the table read across placements, `8d02090bf`
against `14126d2a8` on the Xeon Platinum 8280 with jemalloc 5.3.0, rustc 1.100.0 and Linux
6.12.117, the plan under the tag `evidence/ca2af2ab` and the results under
`evidence/0c0c599c`, and for its instructions, `149e0f5b4` against `a03547c3c` under
callgrind (valgrind 3.19.0, glibc 2.36) with rustc 1.99.1 in a Debian 12 container, kept
under the tag `evidence/149e0f5b`; 2026-11-23 for the cycles of the cut of what a kept
answer holds, `d3bb2e0e4`
against `04530f7e0` on the Xeon Platinum 8280 with jemalloc 5.3.0, kept under the tag
`evidence/611749e1`; 2026-11-23 for what a kept answer holds, `23a98a7e9` against `a02c81e86`
under jemalloc 5.3.0, and for its instructions, `4e53ff290` against `04530f7e0` under
callgrind (valgrind 3.19.0), with rustc 1.100.0 in a Debian 12 container; 2026-11-22 for the forms of a kept answer's `Age`, `48df6c67c`, `c25d263a9`,
`77dde53d6` and `09cddd7f1` (this choice's `0a2dc9b32` with each form and the benchmark's
PNG kept for four hours), and for an older answer's, `9b0f2e6aa` (main's `fef1f83de` with
the file routes and that lifetime) and `b0bc7ae32` (the buffer past the table on it, not
made), kept under the tag
`evidence/age-forms-1964`; 2026-11-22 for the cuts to a kept answer given again, `7794749ad` (main's
`7a275ef15` with five file routes and a kept page in the catalog benchmark) and `0a2dc9b32`
(this change's `a0267d8a6` with them), and for where the code sits `abbd6113f`, `9f628467d`
and `ba72c5f23` (those two, and the second with no body kept, each with a block of bytes
whose size is set when it is built), kept under the tag `evidence/cheaper-ask-1925`;
2026-11-22 for a body kept whatever its type and its build, `e133aae42` (main's
`090b3048e` with five file routes in the catalog benchmark) and `af70bde86` (this change's
`86be6a024` with them), kept under the tag `evidence/keep-any-body-1877`; 2026-11-26 for the stages' mark
past the middleware, the probe of `bench/request-cost` at `d10bedc5f` (this change as it was
then, before its later production changes: the count for that head, which has no `Public`
route, so the store's later read of the signal was counted with `router_cost` instead,
below), the control `da6420d62`, `273e27b05`,
`66d66c28e` and `cf2ea1a01` against `9b8834fcc` (`9c8cd07e7` in an earlier run), built
one after another in one directory with rustc 1.100.0, counted with valgrind 3.24.0 and
`--cpu 2` in a `rust:1-trixie` container on a 12-CPU workstation, answers compared first
with no difference; 2026-11-26 for the watch for a submit key, `d10bedc5f` (this change),
the control `da6420d62` (kept under the tag `evidence/api-404-control-1863`), `66d66c28e` and
`cf2ea1a01` against main's `9b8834fcc`
(`613ced773`, `9c8cd07e7` and `7a7ac7aa8` in earlier rounds), each with the same
`tests::cache::what_settling_a_page_costs` (the function, its doc and its two unstaged routes
as at `9c8cd07e7`, which the others have unchanged, applied to `9b8834fcc` and the control),
built at one path with rustc 1.100.0 in release with all features and counted under callgrind
(valgrind 3.24.0, Debian's `libjemalloc2`, in a `rust:1-trixie` container), each count the
difference of a run of 1,200 requests and one of 200, eight cases in two rounds in opposite
orders of the builds (the control in a pair of its own), every count within 1.2 instructions
of the other round's, the counts by function read with `callgrind_annotate` for three of the
cases and the callers of `memcpy`
for one, `613ced773` with `Keyed`'s poll `#[inline]` counted once for four, the future
sizes from `staged_page_future_sizes` in the same builds (2,472 bytes at main with default
features and `log` too, where the signal's shared state was read with `size_of`), and no
cycles under load measured for it; 2026-11-27 for the review's later changes to it, `3431fd85b` (this
change) against `b910dedf7` and `e4a2e3db1` (`792100504` and `899e8dd13` in earlier
rounds), each with the `json-private` case of `what_settling_a_page_costs`, built in
release with all features and rustc 1.99.1, each in a target directory of its own, and counted
as above (valgrind 3.24.0, Debian's `libjemalloc2`) for seven cases in two rounds in opposite
orders, `fill` read by function, with the future sizes from the same builds, and the probe of
`bench/request-cost` at `3431fd85b` and `b910dedf7`, built one after another in one
directory with rustc 1.100.0 and counted with valgrind 3.24.0, answers compared first with no
difference, idle memory in two rounds, and no cycles measured; 2026-11-27 for the store's
read of the request's signal (the review's round 12), `c0da2d63c` against `186572163`, each
built from its own `git archive` tree at one path with rustc 1.99.1 in release with all
features, `router_cost`'s `unkept`, `inserted` and `kept` and
`what_settling_a_page_costs`'s `public`, `json` and `keyed` counted under callgrind as
the difference of a run of 1,200 requests and one of 200, in two rounds in opposite orders,
the counts by function compared for `unkept` (no other function moved by 0.5 or more) and
`json`, and no cycles measured; 2026-11-21 for a kept file, `73f38661f` (main's `e7e89add8` with three file routes in the catalog
benchmark) and `05ead69a7` (this change's `8db0885c7` with them), kept under the tag
`evidence/kept-file-1794`; 2026-11-21 for when a write is counted by path, `1091ae766` (main's `e7e89add8` with the
request-cost harness's write cases and two routes in the catalog benchmark) for the counts,
and for the run under load its parent `3d23cf64f` and `48ef77477` (this change's
`3f86d3992` with those routes), kept under the tag `evidence/early-writes-1874`; 2026-11-21 for a kept body, `c26cbdb5a` (main's `564034b86` with the catalog
benchmark's JSON route marked `Public` for a minute and two routes that make nothing, of 2
bytes and of 2,000) against `69c8fb1bf` (the same on this change), built with rustc 1.99.1
with the app's default features, and without them for the build that does not compress:
each count the difference of a run of 1,300 requests and one of 300 under callgrind
(valgrind 3.19.0), asked for one at a time with the fifteen headers a browser sends,
`Accept: application/json` and `Accept-Encoding: gzip, deflate, br, zstd` or `identity`,
`5112aa392` counted the same way against `69c8fb1bf`,
and the cycles on a cloud host with eight dedicated CPUs (Xeon Platinum 8280, Linux 6.12,
`wrk` 4.1.0) that ran nothing else of its own, the app on one CPU and `wrk` with 64
connections on two others, each pair of builds started six times for eight pairs of
three seconds (four pairs of two seconds where the store was to keep its room, under a
bound of 6 GiB), the order turned about from each pair to the next, the app's cycles and
instructions counted by `perf stat` and divided by the requests answered, with one of
500 URLs asked for unevenly, one URL, or a new URL for every request, and the same
binary started twice as the measure of what two starts differ by; 2026-11-21 for a write's count, the callgrind rounds above at `fc86d8eff` and
`6984b2ac4`, and the cycles of the same write from the two builds, built with rustc 1.100.0
on a dedicated 8-CPU cloud host (Xeon Platinum 8358, one thread a core) with nothing else
running, started once on one CPU, loaded in turn for three seconds each by `wrk` with 64
connections on two other CPUs, the order of the two turned about from each pair to the next,
the app's cycles counted by `perf stat` over each turn and divided by the requests answered; 2026-11-21, a
page made and kept with room at `df1856704` under glibc, and at `92a745a63`, `bfb957ebb`, `1f248f657`, `3278beb10`, `09170f7ec` and `eb20c55bb` under
glibc and under jemalloc, for pages of 5,208 to 7,979 bytes, with the
[kept-with-room callgrind protocol](https://github.com/corten-run/corten/blob/160e1bf8c8c1ba83b6c644f038cee5b195dc7b2a/docs/design.md#L9200-L9206) in
`rust:1-trixie`, with the faults counted from `/proc/self/stat` over 5,000 requests and the
calls to the allocator from callgrind's call counts; 2026-11-21, a page and a JSON body made
and kept with room at `b573520d1` against `04c209fca` under glibc and under jemalloc with
that kept-with-room protocol, the JSON in a build with the `json` and `compress` features; 2026-11-22, the same at
`63ec8bd65` against `a0eeeacca`; 2026-11-22, the cycles of a page and a JSON body at `30ff52ca0`
against `e7e89add8` on the dedicated Xeon Platinum 8280 with jemalloc 5.3.0
([host and protocol](https://github.com/corten-run/corten/blob/160e1bf8c8c1ba83b6c644f038cee5b195dc7b2a/docs/design.md#L9273-L9286)); 2026-11-22,
the cycles of the same at `4e87017b9` against `a0eeeacca` on a second such host (Xeon
Platinum 8358, Linux 6.12.117, rustc 1.100.0), once with each build started once and once,
for a kept page and a page not `Public`, with every turn on a newly started build; 2026-11-21, the
historical pair `30b39d455` and `45489ced9`, by callgrind alone; 2026-11-21, the rule for a full store with rustc 1.100.0: each count the
difference of a run of 1,300 requests and one of 300 under callgrind, a new URL each, of
which the first 28 or so fill a bound of 256 KiB, and for the second request the
difference of such runs over 1,000 URLs less its 700 first requests, the simulation with
Node.js 24, and the cycles on a cloud host with eight dedicated CPUs (Xeon Platinum
8280, Linux 6.12, `wrk` 4.1.0) that ran nothing else of its own, the app on one CPU and
`wrk` with 64 connections on two others, each pair of builds started four times for ten
pairs of three seconds (three times for the builds set beside earlier ones, and ten
times for three pairs where the store was to keep its room), the order turned about
from each pair to the next within a start, which began with the build compared
against, so that 20 of the 30 pairs with room ran it first, the app's cycles and
instructions counted by `perf stat` and divided by the requests answered, with a new
URL for every request or for every second one or with one of 500 kept pages, the store
off by `kept_answers(0)`, and the page faults counted the same way on the machine of
the counts above.
2026-11-21, the pass over the headers with rustc 1.100.0: the counts under
callgrind, and the cycles from the two builds started once on one CPU, its core's other thread
left idle, and loaded in turn for three seconds each by `wrk` with 64 connections on the two
CPUs of another core, 500 URLs asked for unevenly and uncompressed, the order of the two
turned about from each pair to the next, the app's cycles counted by `perf stat` and divided
by the requests answered. 2026-11-20, the other rounds above with rustc 1.99.1, the app on one
CPU under `wrk` with 64 connections on three others, one of them the other thread of the
app's core, 500 URLs asked for unevenly, the app's cycles and instructions counted by
`perf stat` and divided by the requests answered. The bodies of the two builds' answers were
identical in each coding, and the headers differed by the kept page's `Age` and, where
compressed, the tag. The commits after `f7e53a594` up to `24e61b4b0` change which writes count
and nothing a page's `GET` runs. `tests/kept_memory.rs` at this change, with all features and
with none.
