# <a id="choice-layout-reads"></a>**A value only the layout shows is read beside the handler and drawn into the finished page, not passed through handlers.**

[Back to the design index](../design.md#choices)

Markup renders synchronously inside the handler, so a value the
layout draws must be awaited before the page is built. Passed as a prop, one cart count put an
extractor on 172 handlers, lent it to 80 helpers and made closures take the awaited value in a
real app
([#580 A layout value read the guide's way is passed through every handler and helper that can draw the layout, so one cart count touched 172 handlers in a real app](https://github.com/corten-run/corten/issues/580)),
and a second such value would double that. Awaited before the handler instead (by a middleware,
or by the App ahead of the route, with the value on the request for the layout to read
synchronously), no handler passes anything either, and every error page, refusal and answer a
middleware makes would find the value in; but a full load would wait for the read and then the
handler, their sum, where beside the handler it waits for the longer of the two. In the Chase
Sets pilot the request that serves the cart count its layout draws took 60.4 ms and its
`/account` page 56.2 ms (medians of 12, debug build, one app), so that shape could add up to as
much again to a full load's server time
([#534 A layout value read the way the guide shows starts after the page's own reads, so a full load waits for both, and an extractor cannot read Mode to start it early](https://github.com/corten-run/corten/issues/534)).
What running beside the handler costs instead is code in Corten, and 0.3% to 0.9% of the item
page's instructions (below), well under a microsecond against tens of milliseconds: each case it
brought, a read for an error page or one a page did not need, has a fix and a test (the four are
listed in
[#959 Design Choice 20 does not weigh awaiting a layout read before the handler, which would end its error-page cases at a latency cost; every app pays 0.3% to 0.9% a request for the current shape](https://github.com/corten-run/corten/issues/959)),
and none costs the user time, which the values put first (Values 1). An async render would make
every `html!` a future for the sake of a few values; streaming the value in later is the trade
[Choice 7](007-whole-pages.md) declines. So a `LayoutRead` is started as a page route (one whose
answer is a page) is called for a whole document's `GET`, after the middleware and beside the
handler, the layout writes `later::<T>()` where it goes, and once the handler has answered Corten
awaits the read and draws its view in that place, before the app's middleware, compression, the
ETag and any header see the page. The page is still sent whole: a failure is still an error page,
which starts, waits for or draws the reads by whether the request is at fault
([the views guide](../guide/views.md#the-document) gives each case), and a redirect drops (and
stops) a read still running. Two things follow from a navigation not starting the read. A caller
only the read looked up makes the page private but stays out of its key, or a full load and a
navigation would get different keys and every navigation would load in full; and the view is
display markup only, since the page's head (its modules, its `style` hash) is written before the
view is drawn. A place is noted by its offset as the page renders, so text that looks like one
(`raw(..)`) is never filled; a page Corten does not fill (a navigation, a data client, a `Public`
answer) has its places removed as it renders. A place for a read the app does not register cannot
be found until a page draws it, so it is a debug build's error on that page rather than a startup
check ([Rule 8](../design.md#rule-compile-errors)).

The layout is one visitor's all the same: an element that is the same for everyone keeps the
stream it opened for whoever was asking. So the page after a write that changed a cookie
([Choice 15](015-corten-answer-headers.md)) loads in full while the layout has, beside `<main>`, a
`<corten-live>` or an element an `on:connect` of the app's own ran for, whether or not that holds a
stream: a script's `EventSource` or WebSocket cannot be seen. corten-ui's handlers open none, so
those do not count: the macro ends each script of that crate with an export that says so
(`$opensNoStream`), and one without it, of another library or an older corten-ui, counts, which costs
a full load too many at worst. That load is a navigation in the entry's place, not a reload,
which would put back the scroll of the page left and, in Firefox, what was typed in it (measured
in three engines); any other full load of the page at the address is a reload, which keeps the
visitor's place, and one of a page at another address is the browser's own navigation, before the
address changes ([Choice 15](015-corten-answer-headers.md)). Back and forward ask the server for a
page drawn before such a write, in any layout, streaming or not
([Choice 91](091-no-page-snapshot.md)). While the page opened anew is on its way no page reads
itself again, since WebKit drops the load for that navigation, and every engine does where that read
is itself a full load, as after a sign-out (checked by a page 3.5 s on its way). So it is for every
link the runtime leaves to the browser because it leads to a page in another layout, with or without
a write and whatever the layout holds; a download or a `204`, which leaves the page as it is, holds
nothing back. The wait ends when the browser says the load was given up, when another navigation
takes its place (an address a script changes does not), when Back shows the page left, from a
document the browser kept, and after 5 minutes at the latest. After 30 seconds it ends for a load
nothing may say was given up: a plain reload, any load without the Navigation API, and one an
app's `beforeunload` may prompt about, since Firefox does not say that the user stayed. The
runtime cannot tell a theme, or the same visitor's session with a new value, from a sign-out, and
a full load that was not needed is the safe side. Where none of these is, a cookie decides
nothing; a stream a script opened as its module loaded or on a click is then kept, which the
guide says.

For a sign-in or a sign-out that changes no cookie, a filled page also names who its reads looked
up in its head (`<meta name="corten-callers">`, mixed from the hashes the key is mixed from; one
name for no one, whichever lookups were refused), and in the same layouts the page a write leads
to loads in full when it names others than the last page that named anyone, two pages whose reads
look up different callers included. A write's own page, and a page reading itself again, is drawn
with its layout all the same, and leaves the full load to the next navigation: it would take what
the user typed. The name is in the page, not a header, since a page can read none of the headers
it was loaded with but `Server-Timing`. A page whose reads looked no one up, one a read is missing
from and a `Public` one name no one: their place for it is blank. What the runtime is not told of
is in [the views guide](../guide/views.md#the-document).

Not chosen: reconnecting the layout's streams after every write, which makes every write pay, and
leaves a script's own subscription; the cookie alone, which leaves the stream open after a session
ended on the server; names that match keeping the document when a cookie changed, which would
spare the full load after a theme, but a page whose reads look up only a tenant, around a stream
for a viewer, has one name for two viewers of that tenant, and the handler's caller need not be
the stream's either; sets of names, where a page whose reads look up fewer callers would still
match, and the one it leaves out may be the one that changed; or letting the browser load the next
page itself where a cookie decides already, which spares the page read, dropped and drawn again:
tried, it took 114 more bytes of runtime and failed a browser check.

A name costs a page with places 55 bytes before compression, and about 760 instructions (2.0%)
and one allocation on a full load of a small page with two reads. A full load after a write costs
far more than that: the runtime has read the page whole to compare it, so the server draws it a
second time (39.6k instructions there), and the browser starts the page's scripts and streams
again. An app that gives its session a new value on every write pays that after each, in a layout
with one of those elements.

An app without layout reads pays a few extension lookups
and a larger request future, 0.3% to 0.9% of the item page's instructions per request (callgrind,
three alternating pairs; the counts are in
[#857 Layout reads: a value only the layout shows is read beside the page, by no handler (#580)](https://github.com/corten-run/corten/pull/857)),
and the reads' state is boxed only in an app with them, since held inline it cost every request
about 9.5k instructions; most of the cost that remains is the app's request future
(`Wrapped::call`), which the reads' checks grew, and the app renders a page as it did before. In
an app with them, a whole document pays the reads' start and a copy of the page's body: a small
page drawing a count read takes 42.5k instructions where the same page drawing a value its
handler awaited takes 28.8k (counted before a page named who its reads looked up). A `PageOr`
or `SwitchOr` that answers a file or an upgrade
starts the reads, since either may answer a page: each read's `start` runs (a read that looks up the caller starts that lookup)
and the reads are polled with the handler, then dropped unused, since the answer has no places. A
`Public` answer draws none of their values however they were started. A route whose page always
gives a read's value says `gives(CartCount)` in its routes module, so the read is not started for
it; the read starts before the handler, so only the route can say this in time
([#869 A page that gives a layout read's value still starts the read, so its query runs and is dropped](https://github.com/corten-run/corten/issues/869)).
The route marks the request with the reads it names (a layer on its handlers; a route without
`gives` pays one extension lookup per page `GET`), and a page that does not give one is a debug
build's error rather than a compile-time one, since whether a page gives a value is known only
once it answers.

Stands on: measured, runs not recorded (a small page drawing a count read takes 42.5k
instructions where the same page drawing a value its handler awaited takes 28.8k); bet (passing a
value as a prop grows with the handlers that can draw the layout: one cart count touched 172
handlers in one app outside this repository); bet (an app's layout read takes about as long as
its page: in one app outside this repository the request serving its read took 60.4 ms and its
page 56.2 ms, medians of 12, debug build, so awaiting the read before the handler could add up to
as much again to a full load); measured (callgrind, release, three alternating pairs of runs: an
app without layout reads pays 0.3% to 0.9% of the item page's instructions); measured (callgrind,
the shipped release profile, one round: naming who the reads looked up takes a full load from
38,876 to 39,635 instructions); reasoned (markup
renders synchronously, so a value must be awaited before the page is built); platform (a script
reads no header of the answer its document came with but `Server-Timing`, and nothing else in the
browser says a stream's session ended); bet (few apps with a `<corten-live>` or an `on:connect` of
their own in the layout change a cookie, for no change of visitor, often enough for the full load
after it to be noticed); value
(time at the user's end before code in Corten, Values 1).

Revisit when: the cost to an app without layout reads grows past 1% of the item page's
instructions; `html!` can render asynchronously at no measured cost to a page that awaits
nothing, when a layout value could be awaited where it is drawn; a stream's own answer says who it
is for, when each could be compared with the page it stays on, and the cookie would decide
nothing; a full load after a cookie changed for no change of visitor is reported as a cost in an
app; or a release-build measurement of an app's layout read shows it under a tenth of its page's
server time, when awaiting it before
the handler would cost little and end the error-page cases.

Last checked: 2026-12-25, the 38,876 count, on `7b9cb39905`, and the 39,635 one, with the name
added to it; 2026-11-04, the 42.5k and 28.8k counts, on `a398ea95`; 2026-11-04, the callgrind
pairs, `efa7503b` against `2293663a`; 2026-11-01, the pilot's read and page times, as reported in
[#534 A layout value read the way the guide shows starts after the page's own reads, so a full load waits for both, and an extractor cannot read Mode to start it early](https://github.com/corten-run/corten/issues/534)
(`chase-sets/chase-sets@162ed0c298`, the commit the issue links).
