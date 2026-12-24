# Pages, routes, messages and data screens

## A page

```rust
use corten::prelude::*;

#[corten::routes]
pub mod url {
    #[route("/items/{id}", get = show)]
    pub struct Item<'a> {
        pub id: &'a str,
    }
}

async fn show(req: Req, Params(at): Params<url::Item<'_>>) -> HtmlResult {
    // Any std::error::Error converts with `?` (a 500 and the error page). For a 404:
    // .ok_or_else(corten::Error::not_found)?
    let item = load(&at.id).await?;
    let head = html! { <meta name="description" content={&item.summary}> };
    req.page(html! {
        <Layout req={&req} title={&item.title} head={head}>
            <h1>{&item.title}</h1>
            <a href={url::Item { id: &item.related }}>"Related"</a>
        </Layout>
    })
}
```

1. Every route is a struct in the `#[corten::routes]` module that names its handlers,
   `#[route("/items/{id}", get = show, post = save)]` (a route without one does not compile; a
   page's several writes are posts of its own route, `post(price) = set_price`, posted to
   `action={at.price()}`, see forms.md),
   named from where the module is declared: put a handler's `use` above `mod url`, never inside it;
   `App::new(url::router())`. Handlers that share something take it as `State<Db>`, with
   `#[corten::routes(state = Db)]` and `url::router(db)`; for several parts, `#[derive(Clone, FromRef)] struct Shared { db: Db, market: Market }` and handlers take `State<Market>` (a hand-written `impl FromRef` only for a part computed from the state, not one that clones a field). Link with the struct (a page costly to draw is `#[route("/..", get = show, prefetch = false)]`, so hovering its links does not start it; one costly only for some URLs names a function of the route, `prefetch = cheap` with `fn cheap(at: &url::Export<'_>) -> bool` beside `mod url` as a handler is, true where a hover may fetch it; never `data-no-prefetch` by hand on a route's link); a component several pages draw takes its links as `&'a dyn Href` props, and a value that is one of several routes is a `#[derive(Href)]` enum whose variants each hold one (or, when that enum would join separate feature modules, a `Box<dyn Href + 'a>` a function prop returns, written as `href={link(by)}`), never a `String` built from a route. Fields not in the path are query parameters (`pub tab: Option<&'a str>`). A file's extension after a parameter is part of the route (`#[route("/sitemap/{page}.xml")]` with `pub page: u32`): never take the whole segment as text and strip or parse the extension in the handler. A path parameter's value is never `.` or `..`, a `{*rest}` value never has such a segment, and neither is empty (even between two segments): a browser resolves a dot segment away, so a debug build panics on such a link and a release build logs an error (once per route and field) and its link is a 400; validate slugs, user names and file keys where the app stores them, never strip or rewrite them when linking. A handler reads them back as the route's `Params<url::Item<'_>>` (the fields owned: `at.id` is a `String`); a handler of a route with a path parameter that does not take its own `Params` does not compile, so never read a route's path or query with axum's `Path` or `Query`, or declare a second struct for its query. `Params` refuses (at compile time) a route with a serde key links do not follow (`alias`, `flatten`, `skip`, `with`, a struct-level `default`) and a borrowed `#[route(query)]` set: keep those keys off route structs and make query sets owned. An enum field (`pub tab: Option<Tab>`) derives `UrlValue` (which implements its `Deserialize` too; never derive serde's beside it), never a hand-written `Display`: it writes the words it reads. A word it no longer has (an old bookmark) reads as `None` or the field's default, so never keep a filter as a `String` to be lenient.
   Redirect with `req.redirect(&url::Item { id })`; a page that moved for good (an old slug)
   answers `req.moved(&url::Item { id })`, a 301. A place on another site's page is
   `corten::Elsewhere::at(&uri, "id")`, never a `Location` header set by hand. An area's routes are a module of their own,
   `#[corten::routes(area = Admin, caller = Staff)] mod admin` whose routes name their handlers
   the same way, mounted with `.area(admin::area)`; an API's are a `#[corten::routes(api = ApiRoot)]`
   module, `.api(api::api)`. APIs nest as areas do: a feature with JSON routes under a shared `/api`
   gives them their own `#[corten::routes(api = Orders)]` module at `/api/orders`, mounted next to
   the app's `/api` one, rather than adding them to the app's module or with `Api::route`; every
   path under `/api/orders` is then that API's.
   A handler's return type is what the route answers: `HtmlResult` (a page, a patch, a
   redirect; failures are the app's error page), `JsonResult<T>` (failures are JSON), or
   `Public<..>` of either for an answer a CDN may share. For one nothing may keep, the route says
   `no_store` (`#[route("/statement", get = statement, no_store)]`; the handler keeps its
   `HtmlResult` and its `?`; `no_store(post)` when only the write's answer is secret), or a
   handler added by hand returns `NoStore<..>`.
   `Response` or `impl IntoResponse` there does not compile. `App::new` takes only a routes
   module's `router()` (`Routes`), and `Area::route`/`Api::route` only Corten's `get(h)`,
   `post(h)`, ... (`Methods`), which check handlers the same way: never build an axum `Router`. Every
   route names its handler except an area's or API's prefix route, which may name none; an
   area's prefix with no handler is not a link (no `href`), so never declare a link-only struct
   outside the module for it.
2. `req.page` takes the whole document: the app's `Layout` (in `src/views.rs`, the app's code)
   with the page as its children. The title and the page's head tags (description, canonical,
   social) are the layout's props. Never build a document outside a layout component. A page
   showing a read that has not caught up with a write yet adds
   `ReadAgain { after: Duration::from_secs(2) }` to its head tags while it is behind (and stops
   after a time limit); the runtime reads it again in place however it was reached (after a `data-patch` write's
   redirect, whole, so the layout's values are drawn as the reads find them; with the page's
   notice sent back, so `req.notice()` draws it again and the read is not a change). A
   `data-patch` answer in the same state puts `{ReadAgain { after }.from(route)}` in the patch,
   where `route` carries the write's receipt, says `patches` (`#[route("/alerts", get = alerts,
   patches)]`) and its `get` handler returns `HtmlResult<Patches>`, answering `req.patch_or(..)`
   (the part, or the page without JavaScript): `ReadAgain::from` takes no other route, and a page
   or redirect outside `patch_or` there does not compile, nor does mounting that route by hand
   (`Area::route`) with a `get` that is not `HtmlResult<Patches>` (that one fails at
   `cargo build`, not `cargo check`). An answer type of the app's own says
   `type Kind = AnyAnswer;`; never claim `Patches`. A write route whose handler answers only
   `req.patch_or(..)`, `action.patch(..)` or `req.invalid(..)` (a `data-patch` form's, its page
   inside `patch_or`) returns `HtmlResult<Patches>` too, the cheaper path in an app with layout
   reads (below); keep every other handler `HtmlResult`;
   never redirect only to show "saving". A slow part the page does not wait for (a slow read)
   is drawn waiting with `{ReadAgain::now(url::Home::default())}` inside the waiting element (the
   page's own route, which says `patches`; the element needs the `#[derive(Id)]` id the part's
   patch replaces, and is the only one the read marks busy or failed), and that route's handler
   answers both:
   `req.patch_or_with(|action| async move { action.patch(Part { .. }) }, || async { req.page(..) }).await`,
   each side a closure that reads only what it draws; never a `<corten-live>` stream for it, and
   use the checked builder only on the part side; the page closure gets no builder and draws
   the full page or a redirect. When both closures use owned read state, borrow that state
   before the part's `async move` rather than cloning or moving it away from the page.
   Tags naming one address share one read, so each waits for the slowest: give independent slow
   parts a query field each (each its own address on the same route). A page in a `Public` has its
   part answered to everyone, so a part read for one visitor there gets a route of its own that
   says `patches`, named in its `ReadAgain::now`; otherwise no second route. Its waiting line has a
   link to the page with the part read in (a query field the handler reads it in for,
   `rel="nofollow"`), hidden only under the part's `[aria-busy]` (`[aria-busy] > .show`), which
   the runtime's part module sets while its read is on its way, so the link shows without
   JavaScript, when the module does not load and once the read failed (no patch, an error, a
   redirect: the link follows it; the part is then `[data-corten-read-failed]`); never hide it
   under `@media (scripting: enabled)`. A part waiting in a part's answer is marked failed, not
   read: reads do not chain (a part a form's answer, a part read again or a script draws in the same moment is still read, even at the same address). A page that reads itself again (`ReadAgain`) needs an interval
   longer than its slow part takes.
   Never a `Refresh` header. Structured data is `JsonLd { value: &product }` among the head tags, never
   `raw` or an expression inside `<script>` (that does not compile).
3. A client navigation gets only the `<title>`, the head tags, `<main>`'s children and the layout's
   elements marked `page`; the rest of the layout renders on full loads. Mark `page` an element
   beside `<main>` that depends on the page (a section's nav: `<nav page id={SectionNavId}>` with a
   `#[derive(Id)]` id, on every page, empty where there is no section); never move such a nav into
   `<main>` or write a layout per section for it. A value only the layout shows that needs its own read (a
   cart count) is a `LayoutRead` registered with `App::layout_read(..)` and drawn where the layout
   writes `{later::<CartCount>()}` (outside `<main>`): Corten starts it beside the handler for a
   whole document and draws its `view` there, so no handler or helper takes it; a page that has the
   value gives it, `req.page(..)?.give::<CartCount>(v)`, and its route says so in the routes module,
   `#[route("/cart", get = cart, gives(CartCount))]`, so the read is not started for it (never
   check the path in `start` to skip it). The view is display markup (no component
   script, no `style={..}`), and a `Public` page draws nothing there. The error page draws it
   too for a failure the request is at fault for (a 404, a 405, the router's 501 for a method no
   route has, a refusal other than a 429, a request that does not parse): never read it again in the error page. Its `start` returns
   `None` when there is nothing to read (no session), so an unknown URL costs no read. Never pass
   it through handlers with an extractor, never read it after the page's own reads (a full load then waits for both), and do
   not fetch it from a script on every load to draw it the first time. A write that changes it and redirects needs nothing more: the runtime fetches the page a
   write sends it to whole and draws the layout again. One that answers with its own page (a form
   drawn again, a partial result) needs nothing more either: a write's `req.page(..)` is whole in
   every mode, `Mode::Action` included, its reads start once the handler has answered with it, and
   the runtime draws the layout again (a layout value is a `LayoutRead`, never an `Ahead`, which starts before the handler, on every write, and may not see it);
   give the value it read after the write with `.give::<CartCount>(n)`. A patch is not a page and
   fills no layout read (a `later` in it is a debug error), so a write whose answer must change one
   answers its page, never a patch of the read's view. An `HtmlResult` write route copies the
   request's head for the page it may answer, on every runtime write, patch or not; one that
   answers patches alone (`patch_or`, `action.patch`, `invalid`) returns `HtmlResult<Patches>` (above)
   and skips the typed route's copy. A badge drawn as a component with its own id can take a
   value read by the write and passed to `action.patch(Badge { count })`.
   Write each nav link from
   one mention of its route, `<a {..req.nav(&url::Item { id })}>` (`href`, `data-nav` and
   `aria-current` on its own page; `req.nav_section(..)` for a section), never `href` and
   `aria-current` separately.
4. Read everything from `req` before building the view: `html!` views render once and own what
   they capture (`let t = req.t();` first, then `<Layout req={&req} ..>`).

Routes that carry the same query parameters (a list's filters on its live, bulk and confirm
routes) share one `#[derive(Route)] #[route(query)] struct ItemQuery { .. }` as a
`#[route(query)] filters: ItemQuery` field; handlers read it as their route's `Params` field (`at.filters`). Never repeat the
filter fields in each route. A set whose value is a rule over what
was sent (every `listing` sent must agree, a flag set by any `dimension.*`) implements
`corten::route::FromQuery` with two derived sets of the same names: `type Link<'a>` (writes links,
as narrow as the value, via `link`) and `type Read` (owned, `Vec` fields, read back and turned into
the value by `from_query`; an older name it still reads but links never write is a
`#[route(read_only)]` field on `Read` alone, which only a `Read` set may have); never
implement `QueryParams` by hand or reach into
`corten::route::__private`, and keep a set of plain fields derived. Parameters whose names are data (an option per dimension) are a
`#[route(prefix = "dimension.")] dimensions: &BTreeMap<String, String>` field, never a query string
built by hand. A parameter whose URL name is not the field's (`?priceMin=`) is renamed with serde
(`#[serde(rename_all = "camelCase")]` or `#[serde(rename = "..")]`), which the link follows; never
implement `QueryParams` by hand for it.

A GET form that changes some of a route's query fields wraps its controls in
`{keep_query(&at, &html! { <select name={f.grade}>..</select> })}` (from `corten::form`): every
query key the controls do not name is kept as a hidden input. Lent, the controls borrow the locals
they use. Fields the form resets are cleared on the route it is given (`..at.clone()`). Never write the other fields as
hidden inputs by hand.

## A component

```rust
#[component]
pub fn Price(amount: &str) -> impl Render {
    html! { <td>{amount}</td> }   // classes come from the component's CSS file, see styles.md
}
// <Price amount={&row.price} />
```

Text in `{...}` and attribute values are escaped. `raw(..)` is the only way around escaping;
use it only for HTML the app produced itself. Markup a view rendered ahead (a page's body that is
also a live stream's fragment) is `req.rendered(view)`, placed through a reference (`let placed = &body;`, `{placed}`), which keeps the sizes
and scripts its render noted; `raw` keeps neither. A view that is one component and passes it
something it builds makes it in the markup: `html! { let title = format!(..); <Dialog title={&title} /> }`.

## Messages

```rust
corten::i18n::messages! {
    pub struct Msg { "en" => "locales/en.json", "fr" => "locales/fr.json" }
}
// locales/en.json: { "item": { "show_all_offers": "Show all {count} offers" } }

let t: Msg = req.t();                         // the request's locale
html! { <button>{t.item_show_all_offers(offers.len())}</button> }
```

Every locale must have every key of the first with the same arguments, or the crate does not
compile. Pass `t: Msg` into components that show text. A message with two or more arguments takes
them by name, in the catalog's module (`msg` for `Msg`):
`t.pager_summary(msg::PagerSummary { range_start, range_end, total })`, never by position.

`req.t()` follows `Accept-Language`. A `Public` page in an app with several locales takes its
locale from its URL instead, so a cache keys it on the URL: a `corten::i18n::Locale<Msg>` route
field (`#[route("/{lang}/items/{id}", ..)]`) and `req.set_locale(at.lang)` first in the handler;
`req.t()`, `req.lang()` and the page's `Vary` follow it (call it before either reads the locale).
Give the page's form and stream routes the field too, or their answers negotiate. Link to it with
`Locale::of(t)`. Never read the locale from a path string by hand.

When an API answers with a message key and its arguments, show it with
`t.by_key(&row.title_key, &row.title_params)` (an `Option`: `None` for an unknown key or a missing
argument; choose the fallback). Never write a `match` from key strings to methods.

Numbers, money and dates come from `t` too, never `format!` or a `"%"` of your own: `t.number(n)`,
`t.percent(Decimal::new(bps, 4), 2)` (a ratio, at most 2 fraction digits; `t.change(..)` for a move, `+0.60%`), `t.money(Minor(cents),
USD)` or `t.money(Decimal::parse(&api.amount)?, USD)` (`const USD: Currency = Currency::new("USD")`;
never a float), `t.date(at, DateStyle::Medium)` (or `MonthStyle::Long` for `March 2026`, `DayStyle::Short` for `Mar 2`; never a month table of the app's), `t.time(at, TimeStyle::Short)` and
`t.date_time(at, DateStyle::Medium, TimeStyle::Short)` (UTC unless `.zone(..)`;
`corten::i18n::parse_timestamp` reads an API's RFC 3339 text). A time relative to now ("in 10
hours") is `t.relative(at, now, RelativeStyle::Long)` inside `corten_ui::RelativeTime`, which
keeps it current in the browser; never redraw a live part on a timer to move one. Each is a message
argument too
(`corten::i18n::Arg`: text, an integer, or these; a float does not compile, so it goes through
`t.number`). Money a form posts is read with `t.parse_money(&input.price, USD)`
(`Option<Minor<u64>>`, in the reader's locale), never `parse::<f64>()` or a parser of your own. A
script gets the same formats from `t.js()` (`references/scripts.md`).

## A data screen

A screen that native clients or agents also read derives `ToJson`, and its fields are the
whole view model, formatted text included:

```rust
#[derive(ToJson)]
pub struct Home { stocks: Vec<Stock>, message: String }

async fn home(req: Req, State(m): State<Market>) -> HtmlResult {
    let home = Home::new(&m, String::new());
    let view = home_view(&home);
    req.screen(&home, html! { <Layout req={&req} title="Watchlist" head="">{view}</Layout> })   // HTML, or {"title","data"}
}
```

A screen whose data a page's script reads names it on its route, `#[route("/sets/{set}", get = set, data = SetListing)]`,
and its handler returns `HtmlResult<corten::Screen<SetListing>>` (only `req.screen` with a `SetListing`, or a `&`, `Box`, `Rc` or `Arc` of one, makes one; `Screen` is not in the prelude);
such a route says neither `patches` nor `rows`, and mounted again by hand it takes only a `get` that answers that data (else it does not compile);
the script reads it with `read()` ([scripts.md](scripts.md), A screen's data).

## A route with no screen

Webhooks, OAuth callbacks, calls from other services and public APIs answer only JSON: their
handlers return `JsonResult<T>`, so every failure of the route is JSON wherever it is. Routes
that share a prefix and its settings (a partner site's CORS) go in a module of their own; their
paths stay whole, so route structs still work:

```rust
#[corten::routes(api = ApiRoot, state = Db)]
pub mod api {
    #[route("/api")]                                  // the prefix: the one route without a handler
    pub struct ApiRoot;

    #[route("/api/items/{id}/price", get = price)]
    pub struct PriceApi<'a> { pub id: &'a str }
}

async fn price(Params(at): Params<api::PriceApi<'_>>) -> JsonResult<Price> {
    let price = load(&at.id).await?.ok_or_else(|| Error::new(format!("no item {}", at.id)).with_status(StatusCode::NOT_FOUND))?;
    Ok(Json(price))
}

App::new(pages)
    .api(|routes| api::api(routes, db))   // .allow_origin(..) in the chain for a partner site
```

A value a client should read as an integer (a count) is an integer field in the response type,
never an `f64` (a whole float is written `2.0`); text that must match another service's byte for
byte is `json::Raw`.

A JSON handler `?`s its input's check as well: `check(&input)?` in a `JsonResult<T>` handler
answers 422 with the fields (its error is a `JsonError`, an `Error` or the `Errors`). A page
does not: there `?` on `Errors` does not compile, and the form answers with `req.invalid`.

A route outside the prefix, or one without a handler, does not compile. An endpoint built from a
value (the MCP endpoint) is added with `Api::route`: `mcp::api(routes).route::<mcp::Mcp>(tools.route())`.
A tool takes its caller as a route's handler does, `|Caller(agent): Caller<Agent>, input: In|`,
found by `Agent`'s `Identify` (reading `corten::caller::bearer(&parts.headers)`) with the routes'
state: `tools.route::<S>().with_state(state)`. Every tool of an endpoint takes the same caller (or
`()` for anyone), it is found once for every request, `tools/list` included, and its `Refused` is
the answer. Its tokens from an OAuth server: `Tools::new(..).authorization(Authorization::new::<mcp::Mcp>(&origin, issuer))`,
and Corten serves the RFC 9728 metadata and adds it to the `Identify`'s 401 challenge; the
`Identify` compares the audience with `authorization.resource()`; a token missing a scope is
`ToolError::InsufficientScope("a b".into())`, a 403. A request other than `initialize` whose
`MCP-Protocol-Version` names a revision outside `agent::PROTOCOL_VERSIONS` is a 400 once its
caller is found; one without the header is read as `2025-03-26`.

`Json` is the prelude's `corten::Json`: a reader that refuses as axum's did (415, 400, 422, 413
over the body limit, 2 MiB unless `App`, `Area` or `Api::body_limit` sets one, each a
`corten::extract::BodyRejection`), and a response written in one buffer. The response type
derives `ToJson` (`#[derive(ToJson)] struct Price ..`; `Serialize` only if the app's own code also
writes it with serde or it is a feed row, and an agent tool's output needs none); it reads the
same `#[serde(...)]` attributes, and one it cannot write as serde does is a compile error.
Every failure under the prefix is an RFC 9457 Problem Details document (`application/problem+json`,
`{"title","status","detail"}`) whatever the client accepts;
a 4xx message is sent, so write it for the client. Validation is `Errors` as the error. There
is no document; a handler that needs to know who calls takes a `Caller` (an API key's partner
type), and a refusal is a JSON 401, 403 or 404. An API that must answer in another protocol's error
shape sets `.errors(|status, message| MyError { .. })` (a `ToJson`) on it, so keep key checks in
`Identify` rather than in handlers. Do not add an API route for a screen: a native client reads the page with
`req.screen`.

An API that partners or a client generator read gets an OpenAPI 3.1 document of its routes (feature
`types`): `#[corten::routes(api = ApiRoot, openapi = ApiDoc)]` and a route of the module with no
handler, `#[route("/api/openapi.json")] pub struct ApiDoc;`. It is generated from the routes, the
handlers' argument and answer types and each route's doc comment (its first paragraph is the
summary), so never write or edit an OpenAPI file by hand. An extractor of the app's own (a `Caller`'s
type) implements `corten::openapi::Argument` (`operation.bearer("..")` for a key or token, as the
401's `Challenge::bearer(realm)` names it; `operation.api_key("x-api-key", "..")` only for an
existing API's own header, `operation.header(..)` for another header it reads,
empty otherwise), and an answer type of the app's own implements
`corten::openapi::Answers`; without it the handler does not compile. A test keeps a copy beside the
code with `corten::openapi::sync(path, doc.text())`.

A WebSocket is a route whose handler takes `corten::upgrade::Upgrade` and returns
`upgrade.websocket(|stream, signal| async move { .. })`; read the frames with a library
(`tokio_tungstenite::WebSocketStream::from_raw_socket(stream, Role::Server, config)`) and end on
`signal.aborted()` and on a deadline from the last frame heard, with pings so a client that only
listens answers (as `examples/watchlist`'s `socket.rs` does): an open socket counts against
`App::max_connections` until the route drops it. Its handshake is checked as a write (another
site's page gets a 403), so do not add an `Origin` check of your own. A request that does not
ask to switch (HTTP/1.0 never does), or a connection that cannot switch (HTTP/2,
`app.test()`), gets a 400 without `Upgrade`. A WebSocket handshake of another version, or of
none, gets a 426 with `Sec-WebSocket-Version: 13`, `Upgrade: websocket` and
`Connection: upgrade`, including on an error page or JSON failure. A URL that is also a page or
a relayed answer takes `Option<Upgrade>` and returns `corten::Result<SwitchOr<A>>`. A route
that passes another server's answer on returns
`corten::Relay::new(status, headers, body)`, never a `Response`; never merge a router after
`app.router()` for either. A JSON route that answers some requests itself and relays the rest
returns `Result<JsonResponse, JsonError>`: `Ok(Json(value).into())` or `Ok(relay.into())`. One
that refuses in another server's error shape `?`s a `JsonResponse` (`Err(refused(status, msg))?`,
a 4xx or 5xx): it is answered as written. A refusal is that `Err`, not an `Ok`. When a body it
cannot read is refused in that shape too, it takes `corten::http::Request` and reads the body
with `corten::extract::bytes_up_to(request.into_body(), max)` (`None` when over), not
`Json<T>`. Do not box it
or write an error enum of your own for clippy's `result_large_err`.

A binary or XML body, a webhook (check its signature on the bytes `bytes_up_to` read, then parse)
and GraphQL are routes under `App::api` whose handler takes `Request`; the answer is
`Media::new(type, bytes)` or JSON. A body too large to hold (a file `PUT` to a store) is read as it
arrives with `pieces_up_to(request.into_body(), max)` and `chunk()` (a `BodyError` over `max`, when
the client stalls, or when it breaks), under an API whose `deadline` leaves time for it. gRPC (HTTP/2, which Corten does not serve) and a raw TCP or UDP
listener run in an `App::task`, their socket bound before `serve` where `main` builds the app (so a
taken port fails at startup, and the app tests build binds none) and ending when the signal aborts.
A webhook that needs `Api::allow_origin` gets an API of its own. Never start a second server or
merge a router for any of them (the app guide, Other protocols).

A time shown where the visitor is needs their time zone: turn on Corten's `zones` feature and set
`App::zoned_dates()`. Dates then render in the visitor's zone on
their own (no zone argument, no zone prop); a form's date and time is drawn in `DrawZone::from(req.zone())` (`DrawZone::from(Utc)` on a `Public` page) and read in the `FormZone` it posts back, and a picked day in that form begins at `day.start(&input.zone)` ([forms.md](forms.md)), for which `App::client_zone()` is enough alone; a date the
first page shows goes in `corten_ui::LocalTime`. A `Public` page is the same for everyone, so its
dates are UTC: draw each in `LocalTime`, which writes it again in the browser's zone. A value that
is a day, not an instant (a report window, a week's start, an API's `"2026-09-02"`), is a
`corten::i18n::Day` (it parses, and reads JSON and serde, as that text), which `t.date(day, style)`
writes as that day in every zone; never turn it into midnight UTC to format it. Never add a
time zone crate, a `Zone` newtype or a page script that converts dates. A date rendered once and
kept across requests takes `.zone(..)`.

## Routes only some callers may use

A handler that needs to know who is asking takes `Caller<T>`; `T`'s `Identify` finds the caller
(the session store, an API key) or refuses, and Corten answers in each request mode (303 to sign
in, `corten-location` for a patch, JSON 401 for data and JSON routes, the error page for a
refusal). The lookup runs only when a handler reads it, once per request, and makes the answer
private:

```rust
#[derive(Clone, Hash)]
pub struct Staff { pub id: u64, pub editor: bool }

impl Identify<Db> for Staff {
    async fn identify(parts: &Parts, db: &Db) -> Result<Self, Refused> {
        let Some(session) = cookie::get(&parts.headers, "session") else {
            return Err(Refused::sign_in(&url::SignIn { next: Some(parts.uri.path()) }));
        };
        match db.staff_for(session).await {
            Ok(Some(staff)) => Ok(staff),
            Ok(None) => Err(Refused::forbidden()),
            Err(error) => Err(Refused::unavailable(error)),   // the store is down: a 503, not sign-in
            // An API key, read with corten::caller::bearer(&parts.headers) (never parse
            // Authorization by hand): when it is None, Err(Refused::unauthorized(Challenge::bearer("partners"))),
            // a 401 whose WWW-Authenticate names how to send one; for a key the app does not know,
            // the same with .param("error", "invalid_token"); and after too many failures (the app
            // counts them) Err(Refused::too_many(wait)): a 429 with Retry-After.
        }
    }
}

#[corten::routes(state = Db, area = Admin, caller = Staff)]
mod admin {
    #[route("/admin", get = dashboard)]
    pub struct Admin;

    #[route("/admin/users/{id}", get = user, post = save_user)]
    pub struct AdminUser<'a> { pub id: &'a str }
}

async fn save_user(req: Req, Caller(staff): Caller<Staff>, Form(input): Form<UserInput>) -> HtmlResult {
    if !staff.editor {
        return Err(Refused::forbidden().into());
    }
    ..
}

App::new(url::router(db.clone())).area(|area| admin::area(area, db))
```

`caller = Staff` holds every handler in the module to taking `Caller<Staff>`: one added later
without it does not compile. The area's prefix (`Admin`, a plain path, no parameters) and each
of its routes are route types: a route outside the prefix, or a prefix with a parameter, does
not build. A page that shows something either way (a layout's "Sign in") takes
`Option<Caller<Viewer>>`. A caller type that is a rule over another (`Staff` over `Viewer`)
reads it in its `identify` with `Caller::<Viewer>::find(parts, state).await?`, never by calling
`Viewer::identify`, so the request reads the session once, the error page's caller included.
The page key takes a caller's value, not its type: a rule that holds only the viewer
(`Staff<R>(Viewer, PhantomData<R>)`) keys as the viewer, so pages behind different rules for one
person navigate on the client; data a rule adds (an org) is in the key too, and so is which
rules refused. Caller types with ids that can be equal (`Viewer(5)`, `Tenant(5)`) hash a tag too.
Reads and writes at one URL are separate handlers (`get = show,
post = save`), so each takes what it needs. A private app puts `caller = Staff` on its routes
module and the sign-in route in a module without it. A route in an area that another caller may
use (a review form under `/account/purchases/{id}` that needs another permission) is a second
module in the same area with that caller, `#[corten::routes(area = super::orders::Purchases,
caller = Reviewer)]`, passed in one call, `.area(|area| reviews::area(orders::area(area)))`;
never pick the permission from the path in `identify`. A caller that depends on a team or tenant in
the address (`Member` of `/t/{team}`) reads it typed in its `identify`,
`let Params(at) = Params::<url::Team<'_>>::of(parts)?;`, on `/t/{team}` and every route under it
(another route, or a `Team` with a required query field, is a logged 500), never from `parts.uri`;
it answers a team that is not theirs and a missing one from one query, both `Err(Refused::not_found())`, a 404. A check that needs the record (only its
author may edit it) stays in the handler as `Err(Refused::forbidden())?`, answered as an
extractor's refusal (never `Error::status(StatusCode::FORBIDDEN)` for it, which is a failure that
may be the app's own and draws the error page without the layout's reads). Signing in
sets the session cookie on the answer, `Ok(req.redirect(&next)?.with_cookie(SetCookie::new("session",
&token)))` (`SetCookie::remove("session")` signs out); never append a `Set-Cookie` header by hand.
A token from another service goes through `SetCookie::try_new`, so a value a cookie cannot carry is
an error the handler answers (a 502), not a panic.
A page whose address carries a secret (a consent token, a reset or invitation link) gets an area
with `.policy(|p| p.referrer(Referrer::NoReferrer))` (`corten::security::Referrer`), so the
address is not sent with its requests; never set `Referrer-Policy` or `<meta name="referrer">`
by hand. To see what the CSP blocks (a third-party script writing markup, a fetch to an unlisted
origin), give `Policy::report_to(&url::CspReports)` a `POST` route in a module without `caller =` whose
handler takes `corten::security::Violations` (feature `json`) and no `Caller` and logs them as debug text (`?v.blocked_url`);
never read the body as `Json<Vec<_>>` (WebKit posts each report alone as
`application/csp-report`), and never write `report-to`, `report-uri` or `Reporting-Endpoints`
by hand.

## Data from another service

A page built from another service's JSON reads the response into structs holding only the fields the
page reads, not a `serde_json::Value`, with `corten::json::from_slice` on a type that derives
`FromJson`, which writes its serde `Deserialize` too (do not derive both; a `Fields` or `UrlValue`
type is a `FromJson` already, so do not add it there either). The other fields are skipped without
building them; for the example item page's 55 KB response that is a quarter of the work of a
`Value`, and a fifth less than serde_json into the same structs. `#[serde(default)]` keeps a missing
field from failing the page; a field that may be null is an `Option`, and one the service sends as
either a string or a number can stay a `Value`:

```rust
#[derive(FromJson, Default)]
#[serde(default)]
struct ApiListing { listing_id: String, price_amount: serde_json::Value }

let body = client.get(url).send().await?.error_for_status()?.bytes().await?;
let listings: Vec<ApiListing> = corten::json::from_slice(&body)?;
```

Convert those into the view model once, where the data is loaded, so views read plain fields.

## Caching

Everything the app renders is `private, no-cache` unless the handler says otherwise; static
files and the runtime are cached forever by their versioned URLs. A page or JSON that is the same
for every visitor says so in its type, and a CDN may share it:

```rust
async fn home(req: Req) -> Public<HtmlResult> {
    let page = req.page(html! { <Layout req={&req} title="Home" head="">{view}</Layout> });
    Public::new(Duration::from_secs(60), page).stale_while_revalidate(Duration::from_secs(600))
}
```

Its handler may only take inputs that cannot tell who is asking (`Params`, `Form`,
`State`, `Req`, ...): a `Caller`, a `HeaderMap` or a cookie there does not compile, and neither does
`with_cookie` on its page (the page is `HtmlResponse<ForAll>`; a helper that wraps one in `Public`
takes `corten::Result<HtmlResponse<ForAll>>`). `App` still
sends it `private, no-cache` when the request has a cookie or `Authorization`, the response sets
a cookie or the layout took `req.nonce()`; a client navigation or a data request gets `private`
with the same lifetime. `.shared(Duration)` gives shared caches a longer lifetime than the
browser's (`s-maxage`; a private answer drops it, and a shared cache that follows RFC 9111 serves no stale copy past it).
`.stale_while_revalidate(Duration)` and `.stale_if_error(Duration)` let a cache serve an expired copy
while it fetches a fresh one or while the app answers 5xx. Only a success or a redirect is shared. For one-time secrets the route says `#[route("/statement", get = statement, no_store)]` (or `no_store(post)` when only the write's answer carries the secret and the page is ordinary) and the handler keeps `HtmlResult` and its `?` (never move a handler's body into an `async` block to wrap it in `NoStore<..>`); it holds for the failures the handler returns (the error page is `no-store` too). The app keeps a `Public` page itself, and a `Public` JSON, text or file body (`Media`, a sitemap) of 1,024 bytes or more and of a type it compresses (a CSV or an SVG, not a PNG) in a build with the `compress` feature, and gives it again to requests without credentials until its shared lifetime ends (`s-maxage`, else `max-age`), after the middleware and in the place of the handler, so a `Public` handler does not run for every request: do no counting or other work in one that must happen each time (a middleware runs each time), and pick the lifetime as how stale the page may be. A page or body is kept only when its handler takes Corten's own inputs (`Params`, `Form`, `State`, `Req`, `Signal`, `Method`, `Uri`): one that takes an `Anonymous` extractor of the app's own is made each time. Once the kept pages are within an eighth of the bound (`App::kept_answers`, 32 MiB unless set), an answer is kept only when its URL was asked for before, so a page's handler runs twice before its page is kept. A write to a page's path drops every page kept there (any query), whatever it is answered, and one that goes through drops the page at the path it redirects to; a handler or app task whose change shows at another path names that route once readers can see the change: build the app with `App::with_kept_invalidation(|kept| App::new(routes(kept)))`, give the handle (a `kept: KeptAnswers` field of a `#[derive(Clone, FromRef)]` state, taken as `State(kept): State<KeptAnswers>`) only to the state of the routes that write, an area's or an API's own state (`#[corten::routes(area = super::Admin, state = Editing)]`) or `.with_state(..)` on a route's `Methods`, because the router clones a route's whole state for every request and each clone of the handle writes a count every worker shares (in the app's shared state it costs every request), or capture it in a task's closure, and call `kept.changed(&items::List)` with the typed route, never a string; it drops every query and `Accept-Language` variant of that path, but a `/{lang}/..` page has one path per language to name; it reaches this process only. A change made in another instance or a CDN purge shows when the lifetime ends, so pick the lifetime for that. An app's tests keep pages too: set `.kept_answers(0)` in a test that changes a `Public` page's data without a write through the app or `kept.changed`. `App::kept_answers(bytes)` bounds what is kept (32 MiB unless set, `0` keeps none; nothing is kept under `corten dev`). Do not build a page cache of the app: a page for one visitor is never kept, so cache the data it reads instead.
A page route's `GET` already carries a weak `ETag` of its body for a request that reaches the app accepting a content coding (as every browser asks) or naming a tag, and answers a matching `If-None-Match` with `304` (the page is still rendered, unless it is a `Public` page the app kept), so do not set an `ETag` or check `If-None-Match` in a page handler. A page whose layout takes `req.nonce()`, or that draws a `SubmitKey::field`, is never tagged.
