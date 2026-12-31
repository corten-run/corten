# <a id="choice-request-values"></a>**A middleware provides a typed value for the request on its `Signal`, any `Req` for it reads it, and reading it makes the answer that visitor's.**

[Back to the design index](../design.md#choices)

A
middleware (or an extractor) calls `signal.provide(value)` on the request's `Signal`, one
value of each type, a later one replacing it; `req.provided::<T>()` reads a clone, `None`
where nothing provided one. It answers
[#3481 A document component cannot draw `<html>` from a value read for the request (a color-mode cookie), so apps scope it through a tokio task-local](https://github.com/corten-run/corten/issues/3481):
a layout draws `<html data-theme>` from a cookie, and a 404 drawn by `App::error_page` must
draw it too. The value is kept in the signal's typed list of the request's lookups, the one
`Caller` lookups use, so `Req` and the signal grow by nothing and a request whose middleware
provides nothing allocates nothing. It is on the signal rather than in the request's
extensions because the error page's `Req` is made from the request as it reached the router
(with only its signal carried over), so a value a middleware put in the extensions would not
reach it, and a middleware would have to set it again after `next` for every failure.

Any read, with a value or without, marks the answer personal, as reading the visitor's zone
does (`req.zone()`): `private, no-cache`, without the caching headers a CDN
reads first, never kept by `App::kept_answers`, and not part of the page's key, so a
navigation keeps the `<html>` drawn with the value it had and a write that changes it
redirects to a page that loads in full (when the layout writes the attribute for every value:
the runtime keeps one the new page stops writing). A read with no value is private too,
because a middleware may provide the value from a header a shared cache does not vary on, so
no value is no proof the page is everyone's. That has a cost: a layout that draws the value on
every page makes every page private, an anonymous visitor's with no cookie too, which until
then went out as its route asked (a full document with `Vary: Cookie`) and which a shared
cache or a CDN could keep; those pages lose that caching, and an app that wants them shared
draws them without the value. A read while a live part's fragments are drawn, as its stream is
read, comes after the answer's head was sent and cannot make it private; the value belongs in
the page. A `Public` answer that reads it goes out private,
and a debug build logs that a page meant for everyone should draw the default instead. The
zone is hidden from a `Public` answer rather than making it private, but that needs the
request to know its answer is `Public`, which only the `zones` feature records in a release
build: recording it for every `Public` answer would cost each of them a lookup and a store
whether or not the app provides anything, and the signal has no spare byte for it. Making it
private fails closed the same way a `Caller` a middleware read does, and a page that is the
same for everyone has no reason to read a visitor's value. A request the middleware never ran
for has no value: a route that says `unstaged`, a write another site sent (refused before the
middleware), and, for a value an area's or an API's middleware provides, an unknown URL
outside its prefix. The app's own middleware runs for an unknown URL before its 404, so that
page has it.

Not chosen: a task-local the app scopes in its middleware and again in its error page (the
issue's workaround, which leaves the caching to the app: `Vary: Cookie` by hand, and a
`Public` or kept answer that reads it is shared); `Vary` on the header the value came from,
which a cookie makes nearly unique per visitor, so a shared cache keeps a copy per visitor
where `private` keeps none, and which a kept answer cannot key on; a trait the layout calls
to read the value from the request's head while it renders, which the error page's request,
rebuilt with only `Cookie`, `Authorization` and `Accept-Language`, would answer for some
headers and not others; a `LayoutRead`, which draws its value later, into a place the layout
leaves in the `<body>` around `<main>`, and cannot set an attribute on `<html>`; and a value
typed into each layout's props, which every handler and the error page would pass again, as
the issue describes. A compile-time refusal in a `Public`
answer, as Values 4 asks of a handler that reads who is asking, would need `Req` to carry the
answer's kind in its type, which a layout shared by both kinds of page does not have.

Stands on: reasoned (the error page's `Req` is built from the request's parts taken before
the middleware ran, with the request's signal inserted, in `page::Asked::parts`; a personal
mark makes an answer private, strips CDN caching headers in `cache::settle` and refuses to
keep it in `kept`; the `Public` mark exists in a release build only with `zones`; the stages
read the personal mark once, before the answer's head goes out, in `App`'s request path); bet
(an app that draws such a value draws it in its layout and accepts private pages for it, as it
does for a signed-in visitor, giving up shared and CDN caching of its anonymous pages, or draws
a default on the pages it means to share); value (a `Public` or kept answer is never one visitor's, Values order 1,
before the cost of recording `Public` on every request, Values 1; one typed mechanism for any
such value, not a color-mode feature, Values 5 and 6).

Revisit when: an app needs a `Public` page that draws a provided value for everyone (then
hide it there, as the zone is, at the cost above); a release build records an answer's
`Public` kind for every request for another reason, so hiding it costs nothing more; or the
error page's request comes to carry the extensions a middleware set, so a value there would
reach it without the signal.

Last checked: 2026-12-19, `Signal`, `Req`, `page::Asked::parts`, `cache::settle`, `kept`'s
refusal of a personal answer and where `App` reads the personal mark read at `076bcf5b5a`.
