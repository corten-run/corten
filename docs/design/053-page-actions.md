# <a id="choice-page-actions"></a>**A page's several writes are named posts of its own route, chosen by a `do` parameter in the address each form posts to, not by the pressed button's name in the body or a route per write.**

[Back to the design index](../design.md#choices)

A path takes one `POST`, so a screen with several writes gave each a route of its
own, and each such route declared the page's query set again so its handler could redirect
back to the view it was sent from: 53 times in one port of a marketplace's seller screens
([#1403](https://github.com/corten-run/corten/issues/1403)). A route now names its writes
beside its plain `post`, `post(price) = set_price`, and the routes module gives the route a
method per name, `at.price()`: an `Action` whose address is the page's own with `do=price`,
which renders as an attribute value (`action={at.price()}`, `formaction={at.price()}`) and is
not an `Href`, so nothing links or redirects to it. At a route with named posts, and only
there, the router's `POST` handler reads `do` from the request's query and calls the handler
it names, or the plain `post` when it names none, and answers 400 with the names the page has
otherwise; a `GET` or `HEAD` of the same address draws the page. Each handler takes the
page's `Params`, so the query set is said once and reaches every write and its redirect.

The address carries the name because a browser sends a form to the pressed button's
`formaction`, else the form's `action`, query kept, in both of a post's encodings, with or
without JavaScript, and the runtime's `data-patch` send reads the same two attributes, so the
runtime did not change. The query is read before the body, so a multipart upload is chosen as
a urlencoded form is, and the chosen handler's extractor keeps the body: its limit, its
streaming and its errors. Enter in a field presses the form's first submit button, so it
sends where that button does, and `requestSubmit()` with no submitter sends to the form's
`action`: each goes where the markup says, as a click does.

Not chosen: the pressed button's `name` and `value` in the body, HTML's own way to say which
control submitted a form (Rails' `commit`, Django's submit names). Routing on it reads the
body before routing: a urlencoded body is buffered, parsed and handed on, and a multipart one
is read until the submitter's part, which a browser writes in tree order among the others
(after a file input above it), so the router would hold the files ahead of it under a limit of
its own or take the body from the handler's `Upload`, and every post to such a route would pay
that read. A route per write with a shared query set, what apps wrote: correct, and still a
route and a `Params` per write that each say the page's query, the duplication the issue
counts. A `back` parameter or the `Referer` to redirect to: the handler would redirect wherever
a request says, an open redirect to guard, and still could not read the page's view as typed
`Params`. A path per write under the page (`/inventory/price`): a route of its own again.

`do` is a query parameter of Corten's own on an address users see
([Rule 10](../design.md#rule-standard-formats)). The standard way to name the pressed control is its name
and value in the body, which does not fit for the reasons above; what carries Corten's
parameter, a `formaction` or an `action` with a query, is HTML's own, and Corten moves to the
submitter if a browser ever sends it where a server can read it before the body. A route with
a query parameter of its own named `do` does not compile, nor does a post named for one of a
route's own methods (`href`, `at`) or with a name that is not ASCII, which a browser would send
percent-encoded. What it leaves open is a form with no `action` on a page drawn at a post's
address, which posts there again ([Limit 29](../design.md#limit-page-action-address)).

What it costs, in instructions per request on the request path (the release test
`what_a_page_with_posts_costs`, callgrind, the difference between 1,200 and 200 requests):
a write that is a named post, `/desk?page=3&do=price`, is 22,928 where the same write at a
route of its own, `/desk/price?page=3`, was 21,882 before this change, 1,046 (4.8%) more: the
router finding and reading `do` (about 190 of it when the name was compared undecoded, 78 more
to decode it as `Params` does) and the rest the handler's `Params` decoding one more query
pair, which it reads and drops. The page's plain `post` beside named posts is 22,010 against
21,805 (205 more, the router reading the query), and drawing the page, whose forms now write
`/desk?page=3&amp;do=price` where they wrote `/desk/price?page=3`, 22,321 against 22,230 (91
more). A post to a route with no named post, mounted as before, is 21,893 against 21,882 (11
more, with none of this change's code on its path). The runtime is unchanged.

A route's query has since been read in one pass that decodes only a key or a value with a
`%` or a `+` in it, without the decoder
([#2169 A route's query is run through the form decoder even when it holds nothing to decode, about 260 instructions a request](https://github.com/corten-run/corten/issues/2169)),
which lowers the last part of that cost, the one more pair `Params` reads and drops. With
that change, at `449fcdf9c`, the named post is 20,872 where the route of its own is 20,154,
718 (3.6%) more; at its base, `0ccda3bc9`, they were 21,472 and 20,436, 1,036 more. The
cases whose query is `page=3` each read 282 fewer than at that base, and the named post,
whose query is `page=3&do=price`, 600 fewer.

Stands on: measured (instructions per request under callgrind, three runs of each case alternating between the
two builds, every run within 2 of the others); platform (a form's submission goes to its submitter's
`formaction`, else its `action`, query kept, for `application/x-www-form-urlencoded` and
`multipart/form-data`, where only a `GET` replaces the query (HTML's form submission
algorithm); the smoke's urlencoded and multipart named posts with and without JavaScript, and
a `data-patch` one, in Chromium, Firefox and WebKit); reasoned (the router reads the request's
query, which it already holds, and no body, and a route with no named post is mounted as before;
the `do` key and its name are percent-decoded as `Params` reads the query's other keys, so an
address names one post however it is spelled, and only a pair with a `%` pays to decode); value (a
screen's view is said once and every write goes back to it, and a post a page does not have is
a compile error, README Value 4; it works without JavaScript and in both encodings, Value 3; a
page's writes are its route's, one concept rather than a route per write, Values 5 and 6).

Revisit when: a browser sends the submitter where a server can read it before the body (a
header), when routing on the standard submitter would cost no body read; an app needs one of a
page's named posts sent from another page's form, which a path of its own still serves; or an
app needs a query parameter named `do` on a page with posts.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a multipart post used the submitter's `formaction` query and a urlencoded post kept the
form's `action` query. Neither encoding sent a clicked button's value in a header;
2026-11-15, instructions per request on `e69833f2c` against `dea1788d2`, three
runs of each case alternating between the two; 2026-11-15, three runs of each case on
`bd92c7435`, which decodes `do`, against those of `dea1788d2`, every run within 2 of the
others; 2026-11-15, the watchlist and ui-gallery smokes on `bd92c7435` in Chromium 156,
Firefox 157 and WebKit 27.2 (Playwright 1.64.1); 2026-11-26, instructions per request of the
four cases on `449fcdf9c` against `0ccda3bc9`, three rounds alternating between the two,
every run within 0.1 of the others but one of the base's, 1.2 over (rustc 1.100.0, valgrind
3.24.0, jemalloc 5.3.0 preloaded; the browsers were not run again).
