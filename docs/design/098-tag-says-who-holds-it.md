# <a id="choice-tag-says-who-holds-it"></a>**An answer's tag says whether a shared cache may hold it.**

[Back to the design index](../design.md#choices)

A cache that gets a `304` adds its headers to the copy the tag names, and a header the `304`
lacks stays on that copy ([RFC 9111 section 4.3.4](https://www.rfc-editor.org/rfc/rfc9111.html#section-4.3.4)).
A `Public` page has the same bytes for everyone, but an answer to a visitor who is signed in
carries what is theirs: `private`, and the cookies the app sets. So the tag Corten makes takes in
whether a shared cache may hold the answer, as its headers say once they are settled: it may
unless its one `Cache-Control` says a plain `private` or `no-store` and no header a CDN reads
first is beside it (a `private` on a second line, or after a quoted value, does not count).
Everyone's copy and one visitor's then never stand for each other, in either direction, for a
`GET`, a `HEAD` and a page the app keeps. The browser of a visitor whose session is renewed on
every answer still gets a `304` for its own copy, with the cookie. The usual answer,
`private, no-cache`, adds nothing to the hash.

Corten cannot do that for a tag it did not make: an app's own, a static file's, a relayed
answer's. There, and where an answer has no tag, the three answers a cache joins to a copy it
holds (a `304`, a `206`, the answer to a `HEAD`) lose their cookies when the answer, apart from
them, is one a shared cache may hold. A `304` or a `200` then says of caching what everyone's
says, so the copy a cache holds stays one it may give to everyone, unless Corten keeps it private
for another reason: a `Public` answer to a request with credentials, a caller read for it, or a
`HEAD`'s `200` the tag stage leaves without a tag, which is settled before that is known. An
app's own `206` goes out `private`, since its bytes may be the visitor's. A whole answer to a
`GET` keeps its cookies, and so does one that is private for everyone. For a static file asked
for with a condition the final status is not known yet, so the rule holds for each such answer.

An app's own `304` that says nothing of caching is taken as private, by the default: most apps
say nothing on their `200` either. One whose `200` is `public` has to repeat it
([RFC 9110 section 15.4.5](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.4.5)), since a
cache adds that `304`, its cookie included, to the copy it holds under the tag.

The price is one whole answer where a browser's copy changes sides: the first `Public` page after
signing in or out. A cache in front that holds a `Public` page gets whole answers for the
visitors who are signed in, which it does not keep, where it got a `304`.

Not chosen: no `304` for an answer that sets a cookie, since an app that renews its session on
every answer would never send one; taking the cookies off every `304`, which would stop that
renewal for a visitor who only reads pages that do not change; a tag for each visitor, which
would cost each request a look at who asks for nothing more; and changing the app's own tags,
which the app compares itself.

Stands on: platform (RFC 9111 sections 3.4, 4.3.4 and 4.3.5, on what a cache joins to a stored
answer; RFC 9110 section 15.4.5, on what a `304` repeats); reasoned (every answer that keeps a
cookie is settled `private`, so the settled headers tell the two apart); measured
(`bench/request-cost`, instructions a request: 7 more of 11,818 for a short API answer, 67 of
205,721 for a compressed page with the default headers, 280 of 70,286 for its `304`, and 40 to
169 of 19,232 to 29,728 for a kept page, with a copy of the kit whose `Public` page the app
keeps); bet (few apps count on a cookie of a `304` for a public answer they tag themselves).

Revisit when: Corten tags static files or API answers through the same step; an app needs the
cookie on a `304` with its own tag; or a cache standard lets a `304` name what a cache may add.

Last checked: 2026-12-25, on `7b9cb39905` with this change, by
`crates/corten/src/tests/shared_copies.rs`.
