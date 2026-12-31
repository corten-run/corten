//! Typed routes: a struct per URL, so a link cannot point at a route that does not exist or miss
//! one of its parameters.
//!
//! ```ignore
//! #[derive(Route)]
//! #[route("/items/{id}")]
//! pub struct ItemRoute<'a> { pub id: &'a str, pub tab: Option<&'a str> }
//!
//! // #[corten::routes]: #[route("/items/{id}", get = show)] pub struct ItemRoute<'a> { .. }
//! html! { <a href={ItemRoute { id: &item.id, tab: None }}>{item.title}</a> }
//! req.redirect(&ItemRoute { id, tab: Some("offers") })            // "/items/x?tab=offers"
//! ```
//!
//! Fields named in the path fill it, percent-encoded (`{*rest}` keeps its slashes, except one that
//! would make the path start with `//`, another site's address, which is `%2F`); every other
//! field is a query parameter, left out when it is `None`; a list (`Vec` or a slice) is the
//! parameter once per item, `?condition=nm&condition=lp`, and left out when empty (what
//! [`Params`] reads back into a `Vec`); a map marked `#[route(prefix = "dim.")]` is a parameter
//! per entry, `?dim.form=graded` ([`Pairs`]). Field types only need `Display`, so a
//! link borrows (`&str`) and copies nothing. The derive checks the path when it compiles: a
//! parameter without a field, text before a parameter in its segment, or a character that would
//! need escaping is an error. Renaming the route's path changes every link with it.
//!
//! A link never opens another page than the one its values name, so a value the path cannot
//! carry is refused as it is written: `.` or `..`, which a browser resolves away (`%2e` too), a
//! `{*rest}` value with such a segment, and an empty value where the router has no segment for it.
//! A debug build panics, naming the route by its module path and the field; a release build
//! writes `%FF` after the value, which the route answers with a 400, and logs it once for each
//! route and field (docs/design.md#limit-path-values). A value that only contains dots is
//! written as it is.
//!
//! A parameter may be followed by plain text in its segment, a file's extension: `{page}.xml`.
//! A request whose segment does not end in the text, or is only the text, is a 404 before the
//! handler runs, and [`Params`] reads the parameter without it, as its type:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/sitemap/{kind}/{page}.xml")]
//! struct SitemapPage<'a> { kind: &'a str, page: u32 }
//!
//! assert_eq!(SitemapPage { kind: "items", page: 3 }.href(), "/sitemap/items/3.xml");
//! ```
//!
//! The router matches such a segment whole, so two routes of one module that differ only in the
//! text after a parameter do not compile:
//!
//! ```compile_fail
//! use corten::Params;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/feeds/{name}.rss", get = rss)]
//!     pub struct Rss<'a> { pub name: &'a str }
//!
//!     #[route("/feeds/{name}.atom", get = atom)]
//!     pub struct Atom<'a> { pub name: &'a str }
//! }
//! async fn rss(_: Params<url::Rss<'_>>) -> &'static str { "" }
//! async fn atom(_: Params<url::Atom<'_>>) -> &'static str { "" }
//! # fn main() {}
//! ```
//!
//! Text goes after a parameter, in its segment, and only one parameter is in a segment; a
//! `{*rest}`, which takes the rest of the path, has nothing after it:
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("/files/{*path}.xml")]
//! struct File { path: String }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("/files/{name}.{ext}")]
//! struct File { name: String, ext: String }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("/items/item_{id}")]
//! struct Item { id: u32 }
//! ```
//!
//! A path starts with exactly one `/`, since a browser reads `//..` as another site:
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("//evil.example/{id}")]
//! struct Item { id: u32 }
//! ```
//!
//! Nor has it a `.` or `..` segment, or that text after a parameter, which a browser resolves
//! away before it asks, so no link would reach the route:
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("/items/../{id}")]
//! struct Item { id: u32 }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::Route)]
//! #[route("/files/{name}.")]
//! struct File { name: String }
//! ```
//!
//! Nor does a route with a parameter where another of the module has its catch-all, after the same
//! segments, which the router cannot hold (`/docs/{name}.md` can sit beside `/{*page}`, which has
//! its catch-all where the other has `docs`):
//!
//! ```compile_fail
//! use corten::Params;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/{name}.txt", get = text)]
//!     pub struct Text<'a> { pub name: &'a str }
//!
//!     #[route("/{*page}", get = page)]
//!     pub struct Page<'a> { pub page: &'a str }
//! }
//! async fn text(_: Params<url::Text<'_>>) -> &'static str { "" }
//! async fn page(_: Params<url::Page<'_>>) -> &'static str { "" }
//! # fn main() {}
//! ```
//!
//! ```
//! use corten::Params;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/docs/{name}.md", get = doc)]
//!     pub struct Doc<'a> { pub name: &'a str }
//!
//!     #[route("/{*page}", get = page)]
//!     pub struct Page<'a> { pub page: &'a str }
//! }
//! async fn doc(_: Params<url::Doc<'_>>) -> &'static str { "" }
//! async fn page(_: Params<url::Page<'_>>) -> &'static str { "" }
//! # fn main() { let _ = corten::App::new(url::router()).router(); }
//! ```
//!
//! (Either feed route alone compiles, as does `/files/{name}.xml`:)
//!
//! ```
//! #[derive(corten::Route)]
//! #[route("/files/{name}.xml")]
//! struct File { name: String }
//! ```
//!
//! ```
//! use corten::Params;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/feeds/{name}.rss", get = rss)]
//!     pub struct Rss<'a> { pub name: &'a str }
//! }
//! async fn rss(_: Params<url::Rss<'_>>) -> &'static str { "" }
//! # fn main() {}
//! ```
//!
//! A route's handler reads the same parameters back as [`Params`]: the struct's fields, owned, so a
//! link and its handler cannot disagree about a parameter. A route struct says where a link goes;
//! that a handler is registered at `PATH` is the router's job (and its tests').
//!
//! A query parameter is named as serde reads the field: `#[serde(rename_all = "camelCase")]` on the
//! struct and `#[serde(rename = "..")]` on a field rename it in links too, so addresses that
//! already exist (`?priceMin=`) keep working and the link and the handler cannot disagree:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/search")]
//! #[serde(rename_all = "camelCase")]
//! struct Search {
//!     price_min: Option<u32>,
//!     in_stock: Option<bool>,
//!     #[serde(rename = "q")]
//!     text: Option<String>,
//! }
//!
//! let link = Search { price_min: Some(5), in_stock: Some(true), text: Some("pika".into()) };
//! assert_eq!(link.href(), "/search?priceMin=5&inStock=true&q=pika");
//! ```
//!
//! A path parameter keeps the name the path gives it, so a field serde reads by another name does
//! not compile, and neither does a name a URL would have to escape:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/items/{item_id}")]
//! #[serde(rename_all = "camelCase")]
//! struct Item { item_id: String }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/search")]
//! struct Search { #[serde(rename = "price min")] price_min: Option<u32> }
//! ```
//!
//! ```
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/items/{id}")]
//! struct ItemRoute<'a> { id: &'a str, tab: Option<&'a str> }
//!
//! let link = html! { <a href={ItemRoute { id: "a b", tab: Some("offers") }}>"Item"</a> };
//! assert_eq!(link.to_html(), r#"<a href="/items/a%20b?tab=offers">Item</a>"#);
//! ```
//!
//! A path parameter the struct has no field for does not compile:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/items/{id}")]
//! struct ItemRoute<'a> { slug: &'a str }
//! ```
//!
//! Nor does a link that leaves a parameter out, or a redirect to a path typed as text:
//!
//! ```compile_fail
//! fn done(req: corten::Req) -> corten::HtmlResult {
//!     req.redirect("/done")
//! }
//! ```
//!
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/items/{id}")]
//! struct ItemRoute<'a> { id: &'a str }
//!
//! let link = html! { <a href={ItemRoute {}}>"Item"</a> };
//! ```

use std::fmt;

/// Derives [`Route`](trait@Route) for a struct: `#[derive(Route)] #[route("/items/{id}")]`.
pub use corten_macros::Route;

/// Derives `Display`, `AsRef<str>` and [`AttrValue`](crate::view::AttrValue) for an enum of unit
/// variants as the words serde reads for them, so a route field of that type (a tab, a sort, a
/// filter, what a redirect says happened) writes the word its handler reads back, and the words are
/// written once, in `#[serde(rename_all)]` and `#[serde(rename)]`. A form field of that type
/// works the same way:
/// an `<option value={Condition::NearMint}>` (or corten-ui's `Choice`) posts the word its
/// handler's `condition: Condition` reads, and a form with any other word is refused (422), as one
/// with a value of the wrong kind is. It implements the enum's `Deserialize`, and with the `json`
/// feature its `FromJson` (and with `types` its schema), so `FromJson` beside it is a second impl
/// (E0119). An enum with a `#[serde(other)]` variant reads any other word as that variant, from
/// JSON too, and is described as any string.
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Clone, Copy, UrlValue)]
/// #[serde(rename_all = "kebab-case")]
/// enum Tab { Open, AwaitingLabel, #[serde(rename = "done")] Shipped }
///
/// #[derive(Route)]
/// #[route("/orders")]
/// struct Orders { tab: Option<Tab> }
///
/// assert_eq!(Orders { tab: Some(Tab::AwaitingLabel) }.href(), "/orders?tab=awaiting-label");
/// assert_eq!(Orders { tab: Some(Tab::Shipped) }.href(), "/orders?tab=done");
/// assert_eq!(Tab::Open.as_ref(), "open");
/// ```
///
/// It is an attribute's value too, so an `Option` of it writes the word or leaves the attribute
/// out:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Clone, Copy, UrlValue)]
/// #[serde(rename_all = "kebab-case")]
/// enum Finish { Weathered, CharcoalGray }
///
/// let shown = |finish: Option<Finish>| html! { <div data-finish={finish}></div> }.to_html();
/// assert_eq!(shown(Some(Finish::CharcoalGray)), r#"<div data-finish="charcoal-gray"></div>"#);
/// assert_eq!(shown(None), "<div></div>");
/// assert_eq!(html! { <div data-finish={Finish::Weathered}></div> }.to_html(), r#"<div data-finish="weathered"></div>"#);
/// ```
///
/// A variant with fields is not one word, and one serde does not read would make a link its
/// handler refuses; neither compiles:
///
/// ```compile_fail
/// #[derive(corten::UrlValue)]
/// enum Sort { Price { descending: bool } }
/// ```
///
/// ```compile_fail
/// #[derive(corten::UrlValue)]
/// enum Tab { Open, #[serde(skip_deserializing)] Draft }
/// ```
///
/// Nor do two variants written as one word, since a link to one would read back as the other:
///
/// ```compile_fail
/// #[derive(corten::UrlValue)]
/// #[serde(rename_all = "lowercase")]
/// enum Plan { Ab, AB }
/// ```
///
/// Nor does an attribute that changes the words in a way it does not follow:
///
/// ```compile_fail
/// #[derive(corten::UrlValue)]
/// #[serde(rename_all(deserialize = "kebab-case"))]
/// enum Tab { Open, AwaitingLabel }
/// ```
pub use corten_macros::UrlValue;

/// The app's routes in one module, each with the handlers that serve it.
///
/// Each `#[route("/..", get = show)]` struct in the module is a typed route (it gets
/// `#[derive(Route)]`) served by the handlers it names, one per method (`get`, `post`, `put`,
/// `delete`, `patch`, `head`, `options`, `trace`). Handlers are functions, named from where
/// the module is declared, so the module needs no `use super::*`. `router()` puts each one at its
/// route's path, for [`crate::App::new`]:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
///
///     #[route("/items/{id}", get = item, post = save)]
///     pub struct Item<'a> {
///         pub id: &'a str,
///     }
/// }
///
/// async fn home() -> &'static str {
///     "home"
/// }
/// async fn item(item: Params<url::Item<'_>>) -> String {
///     item.id.clone()
/// }
/// async fn save(item: Params<url::Item<'_>>) -> String {
///     format!("saved {}", item.id)
/// }
///
/// let app = App::new(url::router());
/// # let _ = app.router();
/// assert_eq!(url::Item { id: "a b" }.to_string(), "/items/a%20b");
/// ```
///
/// Handlers that share something (a database pool, a client) take it as `State`: the module
/// names its type, `#[corten::routes(state = Db)]`, and `router` takes it,
/// `App::new(url::router(db))`, so it cannot be forgotten. An area's routes and an API's go in a
/// module of their own, `#[corten::routes(area = Admin)]` or `#[corten::routes(api = ApiRoot)]`,
/// whose `area` or `api` function [`crate::App::area`] or [`crate::App::api`] takes; an API's
/// prefix route is the one route that may name no handler:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/items/{id}", get = item)]
///     pub struct Item<'a> {
///         pub id: &'a str,
///     }
/// }
///
/// async fn item(item: Params<api::Item<'_>>) -> String {
///     format!("item {}", item.id)
/// }
///
/// let app = App::new(Routes::new()).api(api::api);
/// # let _ = app.router();
/// ```
///
/// Any other route without a handler does not compile:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/items/{id}")]
///     pub struct Item<'a> {
///         pub id: &'a str,
///     }
/// }
/// ```
///
/// nor does a route outside the API's prefix:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/apis/items", get = items)]
///     pub struct Items;
/// }
///
/// async fn items() -> &'static str {
///     "items"
/// }
/// ```
///
/// and a module's routes are in an area or an API, not both:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes(area = Admin, api = Admin)]
/// mod admin {
///     #[route("/admin", get = dashboard)]
///     pub struct Admin;
/// }
///
/// async fn dashboard() -> &'static str {
///     "admin"
/// }
/// ```
///
/// What each handler returns names what the route answers ([`crate::answer`]): `HtmlResult`,
/// `JsonResult<T>`, text, or `Public<..>` of one; a `Response` or `impl IntoResponse`, which
/// hides it, does not compile.
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Clone)]
/// struct Db;
///
/// #[corten::routes(state = Db)]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(State(_db): State<Db>) -> &'static str {
///     "home"
/// }
///
/// let app = App::new(url::router(Db));
/// # let _ = app.router();
/// ```
///
/// A route without a handler does not compile:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/about")]
///     pub struct About;
/// }
/// ```
///
/// Nor does a handler whose arguments a request cannot fill:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(_: u32) -> &'static str {
///     "home"
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Nor two routes a request could not tell apart, which the router would refuse when the app starts:
///
/// ```compile_fail
/// # async fn item() {}
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = item)]
///     pub struct Item<'a> { pub id: &'a str }
///
///     #[route("/items/{slug}", get = item)]
///     pub struct ItemBySlug<'a> { pub slug: &'a str }
/// }
/// ```
///
/// Nor a struct that derives `Route` itself in the module, the way a link-only route used to be
/// written:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[derive(corten::Route)]
///     #[route("/admin")]
///     pub struct Admin;
/// }
/// ```
///
/// A page with several writes names each one, `post(hold) = hold`, beside its `get`: each is sent
/// to the page's own address with `do=hold` (`page.hold()`, a form's `action` or a button's
/// `formaction`), so its handler reads the page's query and redirects back to the same view. See
/// [`Action`]. A route keeps one `post = ..` too, for a post that names none.
///
/// A route whose answers nothing may keep (a statement, a one-time code) says `no_store` after its
/// handlers: each handler answers as [`crate::NoStore`] would make it, keeps its own result and
/// its `?`, and a request its extractors refuse is `no-store` too. Use it in a routes module, and
/// `NoStore<..>` for a handler added by hand (`Api::route`, `Area::route`); a handler that
/// returns `NoStore<..>` on a `no_store` route says it twice, which does no harm.
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/statement", get = statement, no_store)]
///     pub struct Statement;
/// }
///
/// async fn balance() -> corten::Result<u32> {
///     Ok(12)
/// }
///
/// async fn statement(req: Req) -> HtmlResult {
///     let balance = balance().await?;
///     req.page(html! { <html><head><title>"Statement"</title><Corten /></head><body><main>{balance}</main></body></html> })
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A route whose page is ordinary but whose write's answer carries a secret (a new key shown once)
/// names the methods it covers, `no_store(post)`: the page is cached as any page is (`private,
/// no-cache` when it reads a caller, so the back/forward cache keeps it until it shows such an
/// answer), and only the write's answers, and a write its extractors refuse, are `no-store`:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/account/key", get = page, post = rotate, no_store(post))]
///     pub struct Key;
/// }
///
/// async fn page(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Key"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn new_secret() -> corten::Result<String> {
///     Ok("k_1".into())
/// }
///
/// async fn rotate(req: Req) -> HtmlResult {
///     let secret = new_secret().await?;
///     req.page(html! { <html><head><title>"Key"</title><Corten /></head><body><main>{secret}</main></body></html> })
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// It names only methods the route has a handler for:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/account/key", get = page, no_store(post))]
///     pub struct Key;
/// }
///
/// async fn page(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Key"</title><Corten /></head><body><main></main></body></html> })
/// }
/// # fn main() {}
/// ```
///
/// Not on a route whose answer is the same for everyone, all of it or the methods named:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use std::time::Duration;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home, no_store(get))]
///     pub struct Home;
/// }
///
/// async fn home(req: Req) -> Public<HtmlResult> {
///     Public::new(Duration::from_secs(60), req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main></main></body></html> }))
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use std::time::Duration;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home, no_store)]
///     pub struct Home;
/// }
///
/// async fn home(req: Req) -> Public<HtmlResult> {
///     Public::new(Duration::from_secs(60), req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main></main></body></html> }))
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// and only on a route with a handler, an area's own route included:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes(area = Admin)]
/// mod admin {
///     #[route("/admin", no_store)]
///     pub struct Admin;
///
///     #[route("/admin/users", get = users)]
///     pub struct Users;
/// }
///
/// async fn users(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Users"</title><Corten /></head><body><main></main></body></html> })
/// }
/// # fn main() {}
/// ```
///
/// A route whose page always gives a layout read's value itself ([`crate::LayoutRead`],
/// [`crate::HtmlResponse::give`]) names it, `gives(CartCount)`, so Corten does not start the read
/// for it (it starts before the handler, so its query would run and be dropped):
///
/// ```
/// # use std::future::Future;
/// use corten::{http::request::Parts, prelude::*, LayoutRead};
///
/// struct CartCount;
/// impl LayoutRead for CartCount {
///     type Value = u32;
///     fn start(&self, _: &Parts) -> Option<impl Future<Output = u32> + Send + 'static> {
///         Some(async { 3 }) // a real read asks the cart store
///     }
///     fn view(count: &u32) -> impl Render + '_ {
///         html! { {*count} }
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/cart", get = cart, gives(CartCount))]
///     pub struct Cart;
/// }
///
/// async fn cart(req: Req) -> HtmlResult {
///     let lines = 2; // the cart the page read
///     Ok(req.page(html! { <html><head><title>"Cart"</title><Corten /></head><body><header>{later::<CartCount>()}</header><main></main></body></html> })?.give::<CartCount>(lines))
/// }
/// # fn main() { let _ = corten::App::new(url::router()).layout_read(CartCount); }
/// ```
///
/// Each type it names is a layout read, and the route has a `get`:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// struct NotARead;
///
/// #[corten::routes]
/// mod url {
///     #[route("/cart", get = cart, gives(NotARead))]
///     pub struct Cart;
/// }
///
/// async fn cart(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Cart"</title><Corten /></head><body><main></main></body></html> })
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
/// # use std::future::Future;
/// # use corten::{http::request::Parts, LayoutRead};
/// # struct CartCount;
/// # impl LayoutRead for CartCount {
/// #     type Value = u32;
/// #     fn start(&self, _: &Parts) -> Option<impl Future<Output = u32> + Send + 'static> { Some(async { 3 }) }
/// #     fn view(count: &u32) -> impl Render + '_ { html! { {*count} } }
/// # }
///
/// #[corten::routes]
/// mod url {
///     #[route("/cart", post = add, gives(CartCount))]
///     pub struct Cart;
/// }
///
/// async fn add(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Cart"</title><Corten /></head><body><main></main></body></html> })
/// }
/// # fn main() {}
/// ```
///
/// A route a part of a page is read from ([`crate::ReadAgain::from`], [`crate::ReadAgain::now`]) says `patches`: the
/// runtime reads it with `corten: action` and can apply nothing but a patch, so its `get`
/// handler returns `HtmlResult<Patches>` ([`crate::Patches`]), which only `action.patch`,
/// `action.patch_with_status`, `req.patch_or`, `req.patch_or_with`, `req.invalid` and
/// `req.invalid_with` make, and the route is then one `ReadAgain::from` and `ReadAgain::now`
/// take ([`PatchRoute`]):
///
/// ```
/// use std::time::Duration;
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", get = alerts, patches)]
///     pub struct Alerts {
///         pub saved: Option<u64>,
///     }
/// }
///
/// #[derive(Id)]
/// struct ListId;
///
/// async fn alerts(req: Req, Params(at): Params<url::Alerts>) -> HtmlResult<Patches> {
///     let again = at.saved.map(|saved| ReadAgain { after: Duration::from_secs(1) }.from(url::Alerts { saved: Some(saved) }));
///     let list = html! { <ul id={ListId}></ul> {again} };
///     req.patch_or(list, || async {
///         req.page(html! { <html><head><title>"Alerts"</title><Corten /></head><body><main>"Alerts"</main></body></html> })
///     })
///     .await
/// }
/// # let _ = App::new(url::router()).router();
/// ```
///
/// Its `get` handler is held to that, so one that may answer its page does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", get = alerts, patches)]
///     pub struct Alerts;
/// }
///
/// async fn alerts(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Alerts"</title><Corten /></head><body><main>"Alerts"</main></body></html> })
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A route without a `get` has nothing to say it of, an `unstaged` route's handler takes no
/// `Req` to answer a patch with, and a route with a type parameter cannot be named for the check,
/// so each of these does not compile, with a message that says which
/// (`tests/handler_message.rs` holds the three):
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", post = save, patches)]
///     pub struct Alerts;
/// }
///
/// async fn save(req: Req) -> HtmlResult<Patches> {
///     req.action().ok_or_else(corten::Error::not_found)?.patch(html! {})
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", get = alerts, unstaged, patches)]
///     pub struct Alerts;
/// }
///
/// async fn alerts() -> &'static str {
///     "alerts"
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", get = alerts, patches)]
///     pub struct Alerts<T> {
///         pub after: Option<T>,
///     }
/// }
///
/// async fn alerts(req: Req) -> HtmlResult<Patches> {
///     req.action().ok_or_else(corten::Error::not_found)?.patch(html! {})
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A route whose answer must cost as little as the server allows, and is the same for everyone
/// who can reach it (a public figure a CDN fronts, a value clients poll), says `unstaged`: it goes through
/// none of the app's stages ([`crate::middleware`]), so no same-origin check, no signal or
/// deadline, no middleware (the app's, an area's or an API's), no error page, security headers,
/// `Cache-Control`, tag or compression. The router runs what it keeps around its handler in their
/// place: the host check every request meets (`421` for a name the app does not answer to, `400` for a
/// request HTTP does not allow), `X-Content-Type-Options:
/// nosniff` and `Content-Security-Policy: sandbox` on its answer, a panic answered `500`, and,
/// under an API's prefix, the API's JSON for a failure. Its handler's answer is otherwise sent as
/// it made it, a raw [`crate::response::Response`] too, and every route beside it keeps every
/// stage. It answers `get` only, and its handler takes only the request's method and URL
/// ([`crate::answer::Unstaged`]). It is said in any routes module, the app's, an area's or an
/// API's:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged)]
///     pub struct Ping;
///
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, unstaged)]
///     pub struct Figure;
/// }
///
/// async fn ping() -> corten::http::Response {
///     let text = "text/plain; charset=utf-8";
///     corten::http::Response::builder().header("content-type", text).body("pong".into()).unwrap()
/// }
///
/// async fn figure() -> corten::http::Response {
///     let json = "application/json";
///     corten::http::Response::builder().header("content-type", json).body("42".into()).unwrap()
/// }
///
/// async fn home(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main></main></body></html> })
/// }
/// # fn main() { let _ = App::new(url::router()).api(api::api).router(); }
/// ```
///
/// A handler there that reads what a stage gives (`Req`, `Signal`, `Nonce`, `Caller`, `ClientIp`)
/// does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping(_: Req) -> &'static str {
///     "pong"
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Nor one that reads the headers, which carry the visitor's cookies and credentials:
///
/// ```compile_fail,E0277
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping(_: corten::http::HeaderMap) -> &'static str {
///     "pong"
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Nor one that reads the body (`Bytes`, `Form`, `Json`, `Upload`), which no deadline would end
/// there and no same-origin check would keep another site from posting:
///
/// ```compile_fail,E0277
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping(_: corten::http::Bytes) -> &'static str {
///     "took"
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// It answers reads only (`get`, which `HEAD` takes too), since no same-origin check keeps
/// another site from sending it a write, and a link to it is never prefetched, since it is not a
/// page:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, post = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, prefetch = false, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// Nor is it in a module whose `caller = ..` every route must take:
///
/// ```compile_fail
/// use corten::{http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Staff;
///
/// impl<S: Sync> Identify<S> for Staff {
///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         Err(Refused::forbidden())
///     }
/// }
///
/// #[corten::routes(caller = Staff)]
/// mod url {
///     #[route("/ping", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// Nor one whose path can answer at a path of Corten's own, as far as the path alone shows: a
/// first segment that is a parameter or catch-all (which can stand at `/corten/`), a path under
/// `/corten`, or a parameter after `/health`. The app refuses the rest when it starts (a path
/// under its assets' prefix, the PWA's files, an API's or area's companion routes), and with them
/// an unstaged route declared outside the module of the innermost area or API whose prefix holds
/// its path, one whose parameter can reach an area's or API's prefix, and one whose path another
/// module routes too:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/{section}/ping", get = ping, unstaged)]
///     pub struct Ping<'a> {
///         pub section: &'a str,
///     }
/// }
///
/// async fn ping(_: corten::Params<url::Ping<'_>>) -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/corten/ping", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/health/{check}", get = ping, unstaged)]
///     pub struct Check<'a> {
///         pub check: &'a str,
///     }
/// }
///
/// async fn ping(_: corten::Params<url::Check<'_>>) -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/health/live", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/health/ready", get = ping, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/{*rest}", get = ping, unstaged)]
///     pub struct Rest<'a> {
///         pub rest: &'a str,
///     }
/// }
///
/// async fn ping(_: corten::Params<url::Rest<'_>>) -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// `unstaged` takes no value, and it is not said with what only a stage applies (`no_store`,
/// `rows`, `gives(..)`), twice, or without a handler:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged = true)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, no_store, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, rows = u32, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// # use std::future::Future;
/// use corten::{http::request::Parts, prelude::*, LayoutRead};
///
/// struct CartCount;
/// impl LayoutRead for CartCount {
///     type Value = u32;
///     fn start(&self, _: &Parts) -> Option<impl Future<Output = u32> + Send + 'static> {
///         Some(async { 3 })
///     }
///     fn view(count: &u32) -> impl Render + '_ {
///         html! { {*count} }
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, gives(CartCount), unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     #[route("/ping", get = ping, unstaged, unstaged)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// #[corten::routes(area = Admin)]
/// mod admin {
///     #[route("/admin", unstaged)]
///     pub struct Admin;
///
///     #[route("/admin/ping", get = ping)]
///     pub struct Ping;
/// }
///
/// async fn ping() -> &'static str {
///     "pong"
/// }
/// # fn main() {}
/// ```
///
/// The routes of an [`crate::App::area`] are a module of their own, `#[corten::routes(area =
/// Admin)]`, where `Admin` is the route at the area's prefix. Its `area(area)` (`area(area,
/// state)` with `state = ..`) mounts each route in the area, with its stylesheet, so every route
/// the area's pages link to has a handler there too. `caller = Staff` holds every handler in the
/// module to taking `Caller<Staff>` ([`crate::Caller`]), so a route added to the area later cannot
/// forget who may use it:
///
/// ```
/// use corten::{http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Staff;
///
/// impl<S: Sync> Identify<S> for Staff {
///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         Err(Refused::forbidden())
///     }
/// }
///
/// #[corten::routes(area = Admin, caller = Staff)]
/// mod admin {
///     #[route("/admin", get = dashboard)]
///     pub struct Admin;
///
///     #[route("/admin/users/{id}", get = user)]
///     pub struct User<'a> {
///         pub id: &'a str,
///     }
/// }
///
/// async fn dashboard(_: Caller<Staff>) -> &'static str {
///     "admin"
/// }
/// async fn user(_: Caller<Staff>, user: Params<admin::User<'_>>) -> String {
///     user.id.clone()
/// }
///
/// let app = App::new(Routes::new()).area(admin::area);
/// # let _ = app.router();
/// ```
///
/// A handler there that does not take it does not compile:
///
/// ```compile_fail,E0277
/// # use corten::{http::request::Parts, prelude::*};
/// # #[derive(Clone, Hash)]
/// # struct Staff;
/// # impl<S: Sync> Identify<S> for Staff {
/// #     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> { Err(Refused::forbidden()) }
/// # }
/// #[corten::routes(area = Admin, caller = Staff)]
/// mod admin {
///     #[route("/admin", get = dashboard)]
///     pub struct Admin;
/// }
///
/// async fn dashboard() -> &'static str {
///     "open to anyone"
/// }
/// # fn main() { let _ = corten::App::new(Routes::new()).area(admin::area); }
/// ```
///
/// A page in the area that another caller may use is a module of its own in the same area, passed
/// in the same call (`.area(|area| audit::area(admin::area(area)))`); each module's handlers are
/// held to its own caller, so one there that takes the other module's does not compile:
///
/// ```compile_fail,E0631
/// # use corten::{http::request::Parts, prelude::*};
/// # #[derive(Clone, Hash)]
/// # struct Staff;
/// # impl<S: Sync> Identify<S> for Staff {
/// #     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> { Err(Refused::forbidden()) }
/// # }
/// # #[derive(Clone, Hash)]
/// # struct Auditor;
/// # impl<S: Sync> Identify<S> for Auditor {
/// #     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> { Err(Refused::forbidden()) }
/// # }
/// #[corten::routes(area = Admin, caller = Staff)]
/// mod admin {
///     #[route("/admin", get = dashboard)]
///     pub struct Admin;
/// }
///
/// #[corten::routes(area = super::admin::Admin, caller = Auditor)]
/// mod audit {
///     #[route("/admin/audit", get = audit_log)]
///     pub struct AuditLog;
/// }
///
/// async fn dashboard(_: Caller<Staff>) -> &'static str {
///     "admin"
/// }
/// async fn audit_log(_: Caller<Staff>) -> &'static str {
///     "the staff's caller, in the auditors' module"
/// }
/// # fn main() { let _ = corten::App::new(Routes::new()).area(|area| audit::area(admin::area(area))); }
/// ```
///
/// An API's module whose handlers need no app says `standalone`: a [`crate::Router::of`] serves it with
/// no [`crate::App`], and an app mounts it as any other. Its handlers take what
/// [`crate::stage::Standalone`] lists and answer no page, live stream, feed or relay:
///
/// ```
/// use corten::{prelude::*, security::Policy, Router};
///
/// #[corten::routes(api = Prices, standalone)]
/// mod prices {
///     #[route("/prices")]
///     pub struct Prices;
///
///     #[route("/prices/{id}", get = price)]
///     pub struct Price { pub id: u32 }
/// }
///
/// async fn price(price: Params<prices::Price>) -> String {
///     format!("{} costs $0.50", price.id)
/// }
/// # fn main() {
/// let router = Router::of(Policy::new().host("prices.example")).api(prices::api);
/// # let _ = router.router();
/// # }
/// ```
///
/// A route of the module outside the area's prefix does not compile:
///
/// ```compile_fail
/// # async fn page() {}
/// #[corten::routes(area = Admin)]
/// mod admin {
///     #[route("/admin", get = page)]
///     pub struct Admin;
///
///     #[route("/admins/list", get = page)]
///     pub struct Admins;
/// }
/// ```
pub use corten_macros::routes;

/// A route whose answers nothing may keep wraps each handler's answer in this, as
/// [`crate::NoStore`] wraps it (`__private::no_store_get` and the other methods).
#[derive(Clone, Copy)]
pub(crate) struct NoStoreHandler<H>(pub(crate) H);

impl<H: crate::handler::Handler<T, S>, T, S> crate::handler::Handler<T, S> for NoStoreHandler<H> {
    type Output = crate::response::Response;

    const FILLED_BY_CORTEN: bool = H::FILLED_BY_CORTEN;

    #[inline]
    fn call(
        self,
        req: crate::http::Request,
        state: S,
    ) -> impl std::future::Future<Output = crate::response::Response> + Send + 'static {
        fn apply(mut res: crate::response::Response) -> crate::response::Response {
            crate::cache::Cache::no_store().apply(&mut res);
            res
        }
        futures_util::FutureExt::map(self.0.call(req, state), apply as fn(_) -> _)
    }
}

/// A URL built from a typed value. Implemented by `#[derive(Route)]`, together with `Render`,
/// `AttrValue` (so `href={route}` works) and `Display` (the plain URL).
pub trait Route {
    /// The path as the router matches it: `"/items/{id}"`. A parameter followed by text in its segment
    /// (`#[route("/sitemap/{page}.xml")]`) is matched as the whole segment (`"/sitemap/{page}"`),
    /// and Corten checks the text.
    const PATH: &'static str;

    /// The path as written, `"/sitemap/{page}.xml"`, when a parameter is followed by text in its
    /// segment; otherwise [`Route::PATH`]. A request whose segment does not end in the text is a 404
    /// before the handler runs, and `Params` reads the parameter without it.
    #[doc(hidden)]
    const WRITTEN: &'static str = Self::PATH;

    /// Whether the route says `patches` in its routes module, which tells `#[derive(Route)]` so:
    /// [`crate::Area::route`] and [`crate::Api::route`] then take it only with a `get` handler
    /// that answers a patch ([`crate::Patches`]). Not a public API.
    #[doc(hidden)]
    const PATCHES: bool = false;

    /// What the route's screen answers a data client: [`NoData`], or [`HasData<SetListing>`] for
    /// a route that says `data = SetListing` in its routes module, which tells `#[derive(Route)]`
    /// so. [`crate::Area::route`] and [`crate::Api::route`] then take it only with a `get`
    /// handler that answers a screen of that data ([`crate::Screen`]), checked when the crate
    /// compiles. A `Route` written by hand says `type Data = corten::route::NoData;`.
    type Data;

    /// Whether the runtime may fetch this URL ahead of a click (on a hover): `false` for a route
    /// declared `#[route("/..", prefetch = false)]`, a page costly to draw, so a link to it
    /// (`href={..}`, a nav's `{..req.nav(..)}` and `req.nav_of`, a `&dyn Href` prop) is written
    /// with `data-no-prefetch` and only a click starts its work. A route costly only for some of
    /// its URLs names a function of the route instead, `prefetch = cheap`, true where a hover may
    /// fetch the URL: every link to the route follows it, wherever it is written.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[derive(Route)]
    /// #[route("/reports/suggested", prefetch = false)]
    /// struct Suggested;
    ///
    /// #[derive(Route)]
    /// #[route("/reports")]
    /// struct Reports;
    ///
    /// let links = html! { <a href={Suggested}>"Suggested"</a><a href={Reports}>"Reports"</a> };
    /// assert_eq!(links.to_html(), r#"<a href="/reports/suggested" data-no-prefetch>Suggested</a><a href="/reports">Reports</a>"#);
    /// // As a prop too, where the link is any route.
    /// let to: &dyn Href = &Suggested;
    /// assert_eq!(html! { <a href={to}>"Suggested"</a> }.to_html(), r#"<a href="/reports/suggested" data-no-prefetch>Suggested</a>"#);
    /// // A form's action is never prefetched, so it carries nothing.
    /// assert_eq!(html! { <form action={Suggested}></form> }.to_html(), r#"<form action="/reports/suggested"></form>"#);
    /// ```
    ///
    /// In a routes module it goes after the handlers:
    ///
    /// ```
    /// use corten::{prelude::*, route::Route};
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/reports/suggested", get = suggested, prefetch = false)]
    ///     pub struct Suggested;
    /// }
    ///
    /// async fn suggested() -> &'static str {
    ///     "42 seconds of pricing"
    /// }
    ///
    /// fn main() {
    ///     assert!(!url::Suggested.may_prefetch());
    ///     let _ = App::new(url::router());
    /// }
    /// ```
    ///
    /// Decided per URL: the export's pull-sheet step reads another service, so only a click
    /// fetches it, and its other steps are prefetched.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[derive(Route)]
    /// #[route("/export", prefetch = cheap)]
    /// struct Export<'a> {
    ///     step: Option<&'a str>,
    /// }
    ///
    /// fn cheap(at: &Export<'_>) -> bool {
    ///     at.step != Some("pull-sheet")
    /// }
    ///
    /// #[component]
    /// fn StepLink<'a>(to: &'a dyn Href, label: &'a str) -> impl Render {
    ///     html! { <a href={to}>{label}</a> }
    /// }
    ///
    /// let html = html! {
    ///     <StepLink to={&Export { step: Some("pull-sheet") }} label="Pull sheet" />
    ///     <StepLink to={&Export { step: Some("print") }} label="Print" />
    /// }
    /// .to_html();
    /// assert_eq!(html, r#"<a href="/export?step=pull-sheet" data-no-prefetch>Pull sheet</a><a href="/export?step=print">Print</a>"#);
    /// ```
    ///
    /// The value is `false` or a function's path:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = 0)]
    /// struct Reports;
    /// ```
    ///
    /// and the function takes the route and answers a `bool` (an error at its name says so):
    ///
    /// ```compile_fail,E0308
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = cheap)]
    /// struct Reports;
    ///
    /// fn cheap(_: &str) -> bool {
    ///     true
    /// }
    /// ```
    ///
    /// ```compile_fail,E0308
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = cheap)]
    /// struct Reports;
    ///
    /// fn cheap(_: &Reports) {}
    /// ```
    ///
    /// and the default is not written out, so there is one way to say it:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = true)]
    /// struct Reports;
    /// ```
    ///
    /// A value is given, and it is not a closure:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch)]
    /// struct Reports;
    /// ```
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = |_: &Reports| true)]
    /// struct Reports;
    /// ```
    ///
    /// After the path a route takes only `prefetch`, and a value with commas of its own is still
    /// one value:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = false, get)]
    /// struct Reports;
    /// ```
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = false,,)]
    /// struct Reports;
    /// ```
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = move |_: &Reports, _: u8| true)]
    /// struct Reports;
    /// ```
    ///
    /// The same holds in a routes module:
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/reports", get = reports, prefetch = true)]
    ///     pub struct Reports;
    /// }
    ///
    /// async fn reports() -> &'static str {
    ///     "42 seconds of pricing"
    /// }
    ///
    /// fn main() {}
    /// ```
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/reports", get = reports, prefetch =)]
    ///     pub struct Reports;
    /// }
    ///
    /// async fn reports() -> &'static str {
    ///     "42 seconds of pricing"
    /// }
    ///
    /// fn main() {}
    /// ```
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/reports", get = reports, prefetch = |_: &Reports| true)]
    ///     pub struct Reports;
    /// }
    ///
    /// async fn reports() -> &'static str {
    ///     "42 seconds of pricing"
    /// }
    ///
    /// fn main() {}
    /// ```
    ///
    /// It is said once:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = false, prefetch = false)]
    /// struct Reports;
    /// ```
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/reports", get = reports, prefetch = false, prefetch = false)]
    ///     pub struct Reports;
    /// }
    ///
    /// async fn reports() -> &'static str {
    ///     "42 seconds of pricing"
    /// }
    ///
    /// fn main() {}
    /// ```
    ///
    /// A handler is named only in a routes module:
    ///
    /// ```compile_fail
    /// #[derive(corten::Route)]
    /// #[route("/reports", prefetch = false, get = reports)]
    /// struct Reports;
    /// ```
    ///
    /// In a routes module the function is checked the same way (an error at its name):
    ///
    /// ```compile_fail,E0308
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/export", get = export, prefetch = cheap)]
    ///     pub struct Export;
    /// }
    ///
    /// async fn export() -> &'static str {
    ///     "a sheet"
    /// }
    ///
    /// fn cheap(_: &str) -> bool {
    ///     true
    /// }
    ///
    /// fn main() {}
    /// ```
    #[inline]
    fn may_prefetch(&self) -> bool {
        true
    }

    /// Writes the URL. A route written by hand writes it plain, as a request asks for it (each value
    /// percent-encoded, `&` between query pairs), and may leave `html` unread: Corten asks for it with
    /// `html` false, and escapes it where it goes into a page. With `html`, `#[derive(Route)]` writes
    /// it escaped (`&` as `&amp;`).
    fn write_href(&self, out: &mut String, html: bool);

    /// Writes the URL escaped for HTML, whatever [`Route::write_href`] does with its `html`.
    /// `#[derive(Route)]` writes it in one pass.
    #[doc(hidden)]
    fn __write_href_html(&self, out: &mut String) {
        let start = out.len();
        self.write_href(out, false);
        crate::view::escape_from(out, start);
    }

    /// The URL as a string, for redirects, canonical links and tests.
    fn href(&self) -> String {
        let mut out = String::with_capacity(Self::PATH.len() + 16);
        self.write_href(&mut out, false);
        out
    }

    /// This URL with a place on its page: the element with `id`, a `#[derive(Id)]` type, the
    /// one its markup prints (`<li id={ReviewId(&review.id)}>`). A redirect after a write
    /// (`req.redirect(&account.at(ReviewId(&id)))`) or a link brings the browser back to it.
    /// The markup and the URL cannot spell the id differently, and the browser scrolls to it on
    /// a full load and after a client navigation alike. A link to a place on the page it is in is
    /// [`Id::fragment`](crate::view::Id::fragment).
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[derive(Route)]
    /// #[route("/accounts/{slug}")]
    /// struct Account<'a> { slug: &'a str, reported: Option<&'a str> }
    ///
    /// #[derive(Id)]
    /// struct ReviewId<'a>(&'a str);
    ///
    /// let account = Account { slug: "ada", reported: Some("7") };
    /// assert_eq!(account.at(ReviewId("7")).href(), "/accounts/ada?reported=7#review-7");
    /// // Escaped once for the attribute; percent-encoded in the fragment, as the browser reads it.
    /// let link = html! { <a href={account.at(ReviewId("7 & 8"))}>"Review"</a> };
    /// assert_eq!(link.to_html(), r#"<a href="/accounts/ada?reported=7#review-7%20%26%208">Review</a>"#);
    /// ```
    ///
    /// A place is an element id, so text does not compile:
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[derive(Route)]
    /// #[route("/accounts")]
    /// struct Accounts;
    ///
    /// let _ = Accounts.at("feedback");
    /// ```
    fn at<I: crate::view::Id>(&self, id: I) -> At<'_, Self, I> {
        At { route: self, id }
    }
}

/// A borrowed route is the same URL, so an API that takes a route by value
/// (`ReadAgain::from(route)`) takes `&route` as well.
impl<R: Route + ?Sized> Route for &R {
    const PATH: &'static str = R::PATH;
    const WRITTEN: &'static str = R::WRITTEN;
    const PATCHES: bool = R::PATCHES;
    type Data = R::Data;

    fn write_href(&self, out: &mut String, html: bool) {
        (**self).write_href(out, html);
    }

    fn __write_href_html(&self, out: &mut String) {
        (**self).__write_href_html(out);
    }

    #[inline]
    fn may_prefetch(&self) -> bool {
        (**self).may_prefetch()
    }
}

/// What a route's screen answers a data client ([`Route::Data`]) when the route names no data:
/// any `get` handler may serve it.
pub struct NoData;

/// What a route's screen answers a data client ([`Route::Data`]) when the route says
/// `data = T`: only a `get` handler that answers a screen of `T` ([`crate::Screen<T>`]) may
/// serve it, wherever it is mounted.
pub struct HasData<T: ?Sized>(std::marker::PhantomData<fn(&T)>);

/// A route whose `get` handler answers a patch whenever the runtime asks
/// ([`crate::Patches`]): what [`crate::ReadAgain::from`] reads. `#[corten::routes]` makes a route
/// one when it says `patches` ([`crate::routes`]), and checks its `get` handler returns
/// `HtmlResult<Patches>` (or `Public<..>` or `NoStore<..>` of it). No other route is one: the
/// compiler cannot tie a route given by hand (a `#[derive(Route)]` struct) to the handler that
/// serves it. Such a route mounted by hand (`Area::route`, `Api::route`) takes only a `get`
/// handler that answers a patch too ([`Methods`]).
///
/// Both checks read the `get` handler's [`crate::Answer::Kind`], so they agree. Only
/// Corten's patch answers can say `Patches`, so an answer of the app's own that holds one
/// is not the `get` of such a route:
///
/// ```compile_fail,E0277
/// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, prelude::*, Answer};
///
/// #[corten::routes]
/// mod url {
///     #[route("/alerts", get = alerts, patches)]
///     pub struct Alerts;
/// }
///
/// #[derive(Id)]
/// struct ListId;
///
/// struct Mine(HtmlResult<Patches>);
///
/// impl IntoResponse for Mine {
///     fn into_response(self) -> Response {
///         self.0.into_response()
///     }
/// }
///
/// impl Answer for Mine {
///     const FORMAT: Format = Format::Html;
///     type Inputs = AnyInputs;
///     type Rows = NotAFeed;
///     type Kind = Patches;
/// }
///
/// async fn alerts(req: Req) -> Mine {
///     Mine(match req.action() {
///         Some(action) => action.patch(html! { <ul id={ListId}></ul> }),
///         None => Err(corten::Error::not_found()),
///     })
/// }
///
/// fn main() {
///     let _ = App::new(url::router());
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a route `ReadAgain::from` can read: nothing holds its get handler to answering a patch",
    label = "its route does not say `patches`",
    note = "say `patches` on the route in its #[corten::routes] module, #[route(\"/alerts\", get = alerts, patches)], and return HtmlResult<Patches> from its get handler (req.patch_or, with the page for a browser without JavaScript)"
)]
pub trait PatchRoute: Route + patch_route::Sealed {}

mod patch_route {
    pub trait Sealed {}
}

impl<R: Route + __private::AnswersPatch + ?Sized> patch_route::Sealed for R {}
impl<R: Route + __private::AnswersPatch + ?Sized> PatchRoute for R {}

/// The path an area or an API is under (`#[corten::routes(area = Docs)]`'s `Docs`): every
/// [`Route`], for an area with a page at its prefix, and the prefix route of an area's module
/// that names no handler, which is a prefix and nothing more. Nothing is served at such a prefix,
/// so it is not a link:
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// #[corten::routes(area = Docs)]
/// mod docs {
///     #[route("/docs")]
///     pub struct Docs;
///
///     #[route("/docs/{page}", get = doc)]
///     pub struct DocPage<'a> { pub page: &'a str }
/// }
///
/// async fn doc(req: Req) -> HtmlResult {
///     req.page(html! { <main>"A page"</main> })
/// }
///
/// fn main() {
///     let _ = docs::Docs.href(); // no page is at /docs
/// }
/// ```
///
/// Such a prefix has no fields, since no URL is built from it:
///
/// ```compile_fail
/// #[corten::routes(area = Docs)]
/// mod docs {
///     #[route("/docs")]
///     pub struct Docs { pub section: u32 }
/// }
/// # fn main() {}
/// ```
///
/// and no page to prefetch, so it says nothing about prefetching:
///
/// ```compile_fail
/// #[corten::routes(area = Docs)]
/// mod docs {
///     #[route("/docs", prefetch = false)]
///     pub struct Docs;
/// }
/// # fn main() {}
/// ```
///
/// A type that is no route has no path to be under, so an area or an API of it does not compile,
/// also where no app has it yet:
///
/// ```compile_fail,E0277
/// pub struct Docs; // no #[route("/docs")]
///
/// #[corten::routes(area = Docs)]
/// mod docs {
///     use super::Docs;
///
///     #[route("/docs/all", get = all)]
///     pub struct All;
/// }
///
/// async fn all() -> &'static str {
///     "all of them"
/// }
/// # fn main() {}
/// ```
pub trait Prefix {
    /// The path, plain (no `{param}`): `"/docs"`.
    const PREFIX: &'static str;
}

impl<R: Route + ?Sized> Prefix for R {
    const PREFIX: &'static str = R::PATH;
}

/// A route and a place on its page, made by [`Route::at`]: what a redirect, `Req::moved`, a
/// current-page check and `href={..}` take, written `/path?query#id`.
pub struct At<'a, R: ?Sized, I> {
    route: &'a R,
    id: I,
}

impl<R: Route + ?Sized, I: crate::view::Id> At<'_, R, I> {
    fn write_href(&self, out: &mut String, html: bool) {
        write_route(self.route, out, html);
        out.push('#');
        write_fragment(&self.id, out);
    }

    /// The URL as a string.
    pub fn href(&self) -> String {
        let mut out = String::with_capacity(R::PATH.len() + 24);
        self.write_href(&mut out, false);
        out
    }
}

/// Writes `id` as a fragment: the id as the element's markup has it, percent-encoded, which the
/// browser decodes to find the element. `write_id` escapes for an attribute (`&amp;`), so an id
/// with a character the URL must encode is unescaped first; most ids (`review-7`) need neither.
pub(crate) fn write_fragment(id: &(impl crate::view::Id + ?Sized), out: &mut String) {
    let start = out.len();
    id.write_id(out);
    if out.as_bytes()[start..].iter().all(|&b| KEEP[b as usize] & SEGMENT != 0) {
        return;
    }
    let escaped = out.split_off(start);
    let text =
        escaped.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    Encode { out, keep: SEGMENT }.push(&text);
}

impl<R: Route + ?Sized, I: crate::view::Id> Href for At<'_, R, I> {
    fn write_link(&self, out: &mut String, html: bool) {
        self.write_href(out, html)
    }

    fn __write_link_html(&self, out: &mut String) {
        self.write_href(out, true)
    }

    fn prefetch(&self) -> bool {
        self.route.may_prefetch()
    }
}

impl<R: Route + ?Sized, I: crate::view::Id> crate::view::Render for At<'_, R, I> {
    fn render(&self, out: &mut String) {
        self.write_href(out, true)
    }
}

impl<R: Route + ?Sized, I: crate::view::Id> crate::view::AttrValue for At<'_, R, I> {
    fn write_attr(&self, name: &str, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        self.write_href(out, true);
        out.push('"');
        no_prefetch(name, self.route.may_prefetch(), out);
    }
}

impl<R: Route + ?Sized, I: crate::view::Id> fmt::Display for At<'_, R, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.href())
    }
}

/// Where one of a page's posts goes: the page's own address with `do=` and the post's name, made
/// by the method `#[corten::routes]` gives a page route for each `post(name) = handler` it names.
/// A screen with several writes posts each to its own page, where the page's query (a filter, a
/// view, a page number) is already in the address, so each handler reads it with the page's
/// [`Params`] and redirects back to the same view, and no write has a route of its own to declare
/// the query again (docs/design.md#choice-page-actions).
///
/// The name is in the address, not the body, so the router picks the handler before anything
/// reads the body: a urlencoded form and a multipart upload go the same way, and the handler's
/// extractor still owns the body and its limit. A browser without JavaScript sends it as the
/// form's `action` or the pressed button's `formaction` says, and the runtime does the same for a
/// `data-patch` form. The page's other posts are untouched: `post = ..` still answers a post with
/// no `do`.
///
/// ```
/// use corten::{http::StatusCode, prelude::*};
///
/// #[derive(Route, Clone, Copy, Default)]
/// #[route(query)]
/// pub struct View {
///     pub page: Option<u32>,
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(reprice) = reprice, post(hold) = hold)]
///     pub struct Pricing {
///         #[route(query)]
///         pub view: super::View,
///     }
/// }
///
/// #[derive(Fields)]
/// struct Sku {
///     sku: String,
/// }
///
/// async fn pricing(req: Req, Params(at): Params<url::Pricing>) -> HtmlResult {
///     let f = Sku::FIELDS;
///     req.page(html! {
///         <html><head><title>"Pricing"</title><Corten /></head><body><main>
///             <form method="post" action={at.reprice()}>
///                 <input name={f.sku}>
///                 <button>"Reprice"</button>
///                 <button formaction={at.hold()}>"Hold"</button>
///             </form>
///         </main></body></html>
///     })
/// }
///
/// async fn reprice(req: Req, Params(at): Params<url::Pricing>, Form(_): Form<Sku>) -> HtmlResult {
///     req.redirect(&at)
/// }
///
/// async fn hold(req: Req, Params(at): Params<url::Pricing>, Form(_): Form<Sku>) -> HtmlResult {
///     req.redirect(&at)
/// }
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() {
/// let at = url::Pricing { view: View { page: Some(3) } };
/// assert_eq!(at.reprice().to_string(), "/pricing?page=3&do=reprice");
/// assert_eq!(url::Pricing { view: View::default() }.hold().to_string(), "/pricing?do=hold");
///
/// let app = App::new(url::router()).test();
/// let page = app.get(&at).await;
/// assert!(page.text().contains(r#"action="/pricing?page=3&amp;do=reprice""#));
/// assert!(page.text().contains(r#"formaction="/pricing?page=3&amp;do=hold""#));
/// // Each post goes to its handler, which redirects back to the view it was sent from.
/// let held = app.post(&at.hold()).field(Sku::FIELDS.sku, "A-1").await;
/// assert_eq!((held.status(), held.headers()["location"].to_str().unwrap()), (StatusCode::SEE_OTHER, "/pricing?page=3"));
/// // A name the page has no post for is refused; a GET of the address draws the page.
/// let unknown = app.post(&corten::Local::parse("/pricing?do=sell").unwrap()).field(Sku::FIELDS.sku, "A-1").await;
/// assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
/// assert_eq!(app.get(&at.hold()).await.status(), StatusCode::OK);
/// # }
/// ```
///
/// An action's address is not a link to a page, so nothing redirects to it:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(hold) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing.hold())
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// nor links to it (`href`, `src` and the other URL attributes but a form's `action` and a
/// button's `formaction`):
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(hold) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main>
///         <a href={url::Pricing.hold()}>"Hold"</a>
///     </main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A page names only the actions it has a handler for:
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(hold) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main>
///         <form method="post" action={url::Pricing.reprice()}><button>"Reprice"</button></form>
///     </main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// and has one handler for each:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(hold) = hold, post(hold) = release)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
///
/// async fn release(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A name is ASCII, since the address carries it as written:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(réserver) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Nor is it a Rust keyword, since the address is a method of that name:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(move) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// An action posts to a page, so its route draws one (`get`), and is in no API's module:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", post(hold) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/pricing", get = price, post(hold) = hold)]
///     pub struct Pricing;
/// }
///
/// async fn price() -> &'static str {
///     "{}"
/// }
///
/// async fn hold() -> &'static str {
///     "{}"
/// }
/// # fn main() {}
/// ```
///
/// None of the route's own query parameters is `do`, which its actions' addresses write:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/pricing", get = pricing, post(hold) = hold)]
///     pub struct Pricing {
///         #[serde(rename = "do")]
///         pub task: Option<u32>,
///     }
/// }
///
/// async fn pricing(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Pricing"</title><Corten /></head><body><main></main></body></html> })
/// }
///
/// async fn hold(req: Req) -> HtmlResult {
///     req.redirect(&url::Pricing { task: None })
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// A page drawn at an action's address (a write it refused, `req.invalid`, without JavaScript)
/// stays there, so a post form in it with no `action` would send its post to that action again: a
/// page with actions writes each form's `action`. A debug build answers such a page with an error
/// that says so (docs/design.md#limit-page-action-address).
///
/// The prelude leaves out [`crate::Action`], the checked patch builder, so a bare `Action` here
/// is not ambiguous when both are glob-imported:
///
/// ```
/// use corten::prelude::*;
/// use corten::route::*;
///
/// fn address<R: Route>(post: Action<'_, R>) -> String {
///     post.to_string()
/// }
/// ```
pub struct Action<'a, R: ?Sized> {
    route: &'a R,
    name: &'static str,
}

impl<'a, R: Route + ?Sized> Action<'a, R> {
    /// Used by `#[corten::routes]`: the page's post `name`. Not a public API.
    #[doc(hidden)]
    #[inline]
    pub fn __new(route: &'a R, name: &'static str) -> Self {
        Action { route, name }
    }

    fn write(&self, out: &mut String, html: bool) {
        let start = out.len();
        write_route(self.route, out, html);
        // A route's address has no `#`, and its query (if any) is its own parameters.
        out.push_str(match (out[start..].contains('?'), html) {
            (false, _) => "?",
            (true, true) => "&amp;",
            (true, false) => "&",
        });
        out.push_str(ACTION_KEY);
        out.push('=');
        out.push_str(self.name);
    }
}

/// The query parameter that names one of a page's posts: `?do=hold`.
pub(crate) const ACTION_KEY: &str = "do";

impl<R: Route + ?Sized> crate::view::Render for Action<'_, R> {
    fn render(&self, out: &mut String) {
        self.write(out, true)
    }
}

/// A form's `action` and a button's `formaction`: never prefetched, so it says nothing about it.
impl<R: Route + ?Sized> crate::view::AttrValue for Action<'_, R> {
    fn write_attr(&self, name: &str, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        self.write(out, true);
        out.push('"');
    }
}

impl<R: Route + ?Sized> fmt::Display for Action<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::with_capacity(R::PATH.len() + 16);
        self.write(&mut out, false);
        f.write_str(&out)
    }
}

/// Query parameters that several routes carry: a list's filters, which its live rows, its bulk
/// preview and its confirm need too. Declared once with `#[derive(Route)] #[route(query)]`, and
/// included in a route with `#[route(query)]` on a field, which writes each of them as the route's
/// own parameters. A route that must carry them cannot leave one out, and making one route's URL
/// from another's copies one value. A route's handler reads them back with the route's other
/// parameters, [`Params`].
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Clone, Default, Route, Fields)]
/// #[route(query)]
/// struct ItemQuery { search: Option<String>, page: Option<u32> }
///
/// #[derive(Route)]
/// #[route("/items")]
/// struct Items { #[route(query)] filters: ItemQuery }
///
/// #[derive(Route)]
/// #[route("/items/live")]
/// struct ItemsLive { #[route(query)] filters: ItemQuery, since: Option<u64> }
///
/// let filters = ItemQuery { search: Some("red & blue".into()), page: Some(2) };
/// assert_eq!(Items { filters: filters.clone() }.href(), "/items?search=red%20%26%20blue&page=2");
/// assert_eq!(ItemsLive { filters, since: Some(7) }.href(), "/items/live?search=red%20%26%20blue&page=2&since=7");
/// assert_eq!(Items { filters: ItemQuery::default() }.href(), "/items");
///
/// // A route's handler reads them back as the field of its `Params<Items>`, each by its key as
/// // the route reads its own. The filter form that posts the same names (`Fields`) is read as a
/// // form:
/// let read: ItemQuery = corten::form::from_bytes(b"search=red%20%26%20blue&page=2").unwrap();
/// assert_eq!((read.search.as_deref(), read.page), (Some("red & blue"), Some(2)));
/// ```
///
/// A `#[route(query)]` field whose type is not a set of query parameters does not compile:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/items")]
/// struct Items { #[route(query)] search: Option<String> }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a set of query parameters a link writes",
    note = "a link's set is `#[derive(Route)] #[route(query)]` or a corten::route::FromQuery set; one with a #[route(read_only)] name is a FromQuery set's Read, which nothing writes"
)]
pub trait QueryParams: __private::ReadKeys {
    /// Writes each parameter as `?key=value` or `&key=value` (`&amp;` with `html`), `first`
    /// saying which. Implemented by `#[derive(Route)] #[route(query)]` (not for a set with a
    /// `#[route(read_only)]` name), and for a [`FromQuery`] set by its link.
    fn write_params(&self, first: &mut bool, html: bool, out: &mut String);
}

/// A `#[route(query)]` set whose value is a rule over what was sent, for a set the derive cannot
/// read as the value itself: one that counts only when every value sent for a key agrees (a link
/// edited by hand sends one twice, which a plain field refuses), or that looks across keys
/// (`filtered` when any `dimension.*` has a value).
///
/// Two derived sets carry its names. Its [`Link`](FromQuery::Link) writes its links, as narrow as
/// the value (one listing), so a link cannot write what the value cannot hold. Its
/// [`Read`](FromQuery::Read) is what the derive reads back, every value sent (`Vec` fields), and
/// [`from_query`](FromQuery::from_query) turns it into the value, so every handler gets the rule
/// already applied. The two must write the same names, and a route that includes the set checks
/// them against its own, when the crate compiles. `from_query` must give back the value `link`
/// wrote, so a link and its handler agree: test that round trip through the app's router. A
/// derived set reads itself, so implementing this for one does not compile.
///
/// ```
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// /// What the buyer chose: a listing only when every `listing` sent names the same one.
/// #[derive(Debug, Default, PartialEq)]
/// pub struct Choice { pub listing: Option<String>, pub options: Vec<(String, String)> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceLink<'a> {
///     pub listing: Option<&'a str>,
///     #[route(prefix = "dimension.")]
///     pub options: &'a [(String, String)],
/// }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceRead {
///     pub listing: Vec<String>,
///     #[route(prefix = "dimension.")]
///     pub options: Vec<(String, String)>,
/// }
///
/// impl FromQuery for Choice {
///     type Link<'a> = ChoiceLink<'a>;
///     type Read = ChoiceRead;
///
///     fn link(&self) -> ChoiceLink<'_> {
///         ChoiceLink { listing: self.listing.as_deref(), options: &self.options }
///     }
///
///     fn from_query(read: ChoiceRead) -> Result<Self, FormError> {
///         let mut listings = read.listing.into_iter().filter(|l| !l.is_empty());
///         let first = listings.next();
///         let listing = if listings.all(|l| Some(&l) == first.as_ref()) { first } else { None };
///         Ok(Choice { listing, options: read.options })
///     }
/// }
///
/// #[derive(Route)]
/// #[route("/items/{slug}")]
/// pub struct Item<'a> { pub slug: &'a str, #[route(query)] pub choice: Choice }
///
/// let choice = Choice { listing: Some("l1".into()), options: vec![("form".into(), "graded".into())] };
/// assert_eq!(Item { slug: "pika", choice }.href(), "/items/pika?listing=l1&dimension.form=graded");
///
/// // A handler of the route reads it as its `Params` field, through `Read` and `from_query`:
/// async fn item(Params(item): Params<Item<'_>>) -> String {
///     format!("{} {:?}", item.slug, item.choice.listing)
/// }
/// # let _ = item;
/// ```
///
/// A read set with a name its link does not write (or the other way) does not compile:
///
/// ```compile_fail,E0080
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceLink<'a> { pub listing: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceRead { pub listng: Vec<String> }
///
/// pub struct Choice { pub listing: Option<String> }
///
/// impl FromQuery for Choice {
///     type Link<'a> = ChoiceLink<'a>;
///     type Read = ChoiceRead;
///     fn link(&self) -> ChoiceLink<'_> { ChoiceLink { listing: self.listing.as_deref() } }
///     fn from_query(read: ChoiceRead) -> Result<Self, FormError> {
///         Ok(Choice { listing: read.listng.into_iter().next() })
///     }
/// }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { #[route(query)] pub choice: Choice }
/// ```
///
/// Nor does one whose name is a prefix where the link's is a parameter:
///
/// ```compile_fail,E0080
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceLink<'a> { pub listing: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceRead { #[route(prefix = "listing")] pub listing: Vec<(String, String)> }
///
/// pub struct Choice { pub listing: Option<String> }
///
/// impl FromQuery for Choice {
///     type Link<'a> = ChoiceLink<'a>;
///     type Read = ChoiceRead;
///     fn link(&self) -> ChoiceLink<'_> { ChoiceLink { listing: self.listing.as_deref() } }
///     fn from_query(read: ChoiceRead) -> Result<Self, FormError> {
///         Ok(Choice { listing: read.listing.into_iter().next().map(|(_, v)| v) })
///     }
/// }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { #[route(query)] pub choice: Choice }
/// ```
///
/// A name the read set reads and the link never writes, an older name of a parameter that links
/// now write another way (so an address shared before the rename still reads), is
/// `#[route(read_only)]` on the read set's field. No link writes it, and a route that includes the
/// set counts it with its own names, so no other parameter can have it:
///
/// ```
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsLink<'a> { pub q: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { pub q: Vec<String>, #[route(read_only)] pub search: Vec<String> }
///
/// pub struct Terms(pub Option<String>);
///
/// impl FromQuery for Terms {
///     type Link<'a> = TermsLink<'a>;
///     type Read = TermsRead;
///     fn link(&self) -> TermsLink<'_> { TermsLink { q: self.0.as_deref() } }
///     fn from_query(read: TermsRead) -> Result<Self, FormError> {
///         // `q`, or the older `search` when there is no `q`.
///         Ok(Terms(read.q.into_iter().chain(read.search).find(|t| !t.is_empty())))
///     }
/// }
///
/// #[derive(Route)]
/// #[route("/search")]
/// pub struct Search { #[route(query)] pub terms: Terms }
///
/// assert_eq!(Search { terms: Terms(Some("pika".into())) }.href(), "/search?q=pika");
/// ```
///
/// ```compile_fail,E0080
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsLink<'a> { pub q: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { pub q: Vec<String>, #[route(read_only)] pub search: Vec<String> }
///
/// pub struct Terms(pub Option<String>);
///
/// impl FromQuery for Terms {
///     type Link<'a> = TermsLink<'a>;
///     type Read = TermsRead;
///     fn link(&self) -> TermsLink<'_> { TermsLink { q: self.0.as_deref() } }
///     fn from_query(read: TermsRead) -> Result<Self, FormError> { Ok(Terms(read.q.into_iter().next())) }
/// }
///
/// // `search` is the set's older name, so the route cannot have a parameter of its own by it.
/// #[derive(Route)]
/// #[route("/search")]
/// pub struct Search<'a> { pub search: Option<&'a str>, #[route(query)] pub terms: Terms }
/// ```
///
/// Only a set's Read has one: a route writes each of its own names, so its field cannot be one,
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/search")]
/// pub struct Search { pub q: Option<String>, #[route(read_only)] pub search: Option<String> }
/// ```
///
/// and a set with one is not a set a link or a route writes (`QueryParams`), since nothing
/// would write that name:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { pub q: Vec<String>, #[route(read_only)] pub search: Vec<String> }
///
/// #[derive(Route)]
/// #[route("/search")]
/// pub struct Search { #[route(query)] pub terms: TermsRead }
/// ```
///
/// A read-only name is one query parameter's, not a set or a prefix:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct Paging { pub page: Option<u32> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { #[route(read_only)] #[route(query)] pub paging: Paging }
/// ```
///
/// ```compile_fail
/// use std::collections::BTreeMap;
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { #[route(read_only)] #[route(prefix = "dim.")] pub dims: BTreeMap<String, String> }
/// ```
///
/// and a field's `#[route(..)]` is one of the three, so a misspelt one does not compile:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { pub q: Vec<String>, #[route(read_onyl)] pub search: Vec<String> }
/// ```
///
/// nor does one that names none:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct TermsRead { pub q: Vec<String>, #[route = "read_only"] pub search: Vec<String> }
/// ```
///
/// The route checks its own names against the set's, so a route that writes `listing` itself
/// beside it does not compile:
///
/// ```compile_fail,E0080
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceLink<'a> { pub listing: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct ChoiceRead { pub listing: Vec<String> }
///
/// pub struct Choice { pub listing: Option<String> }
///
/// impl FromQuery for Choice {
///     type Link<'a> = ChoiceLink<'a>;
///     type Read = ChoiceRead;
///     fn link(&self) -> ChoiceLink<'_> { ChoiceLink { listing: self.listing.as_deref() } }
///     fn from_query(read: ChoiceRead) -> Result<Self, FormError> {
///         Ok(Choice { listing: read.listing.into_iter().next() })
///     }
/// }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { pub listing: Option<String>, #[route(query)] pub choice: Choice }
/// ```
///
/// A derived set, which writes and reads itself, cannot implement it too (a borrowed one
/// included):
///
/// ```compile_fail,E0119
/// use corten::{form::FormError, prelude::*, route::FromQuery};
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct Paging<'a> { pub page: Option<&'a str> }
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct PagingRead { pub page: Vec<String> }
///
/// impl FromQuery for Paging<'static> {
///     type Link<'a> = Paging<'a>;
///     type Read = PagingRead;
///     fn link(&self) -> Paging<'_> { Paging { page: self.page } }
///     fn from_query(_: PagingRead) -> Result<Self, FormError> { Ok(Paging { page: None }) }
/// }
/// ```
pub trait FromQuery: Sized + 'static {
    /// The derived `#[route(query)]` set that writes its links.
    type Link<'a>: QueryParams
    where
        Self: 'a;

    /// The derived, owned `#[route(query)]` set read back from the request, writing the names
    /// the link writes (and reading any it marks `#[route(read_only)]`): every value sent, for
    /// [`from_query`](FromQuery::from_query) to judge.
    type Read: __private::ReadKeys;

    /// The link's set for this value.
    fn link(&self) -> Self::Link<'_>;

    /// The value, from what the request sent. A failure refuses the page with a 400, as a
    /// parameter that does not read does; make one with `serde::de::Error::custom`, its message
    /// starting with the parameter's name as a field's does (`"listing: two different listings"`).
    /// It is the `detail` a JSON client reads; `fields` names only a parameter Corten refuses.
    fn from_query(read: Self::Read) -> Result<Self, crate::form::FormError>;
}

impl<T: FromQuery> __private::ReadKeys for T {
    const __KEYS: &'static [__private::Key] = {
        use __private::ReadKeys;
        __private::same_keys(<T::Link<'static> as ReadKeys>::__KEYS, <T::Read as ReadKeys>::__KEYS);
        // The read set's: the names links write and any it only reads, which no other may take.
        <T::Read as ReadKeys>::__KEYS
    };

    #[inline]
    fn __describe(parameters: &mut __private::Parameters) {
        <T::Read as __private::ReadKeys>::__describe(parameters)
    }
}

impl<T: FromQuery> QueryParams for T {
    #[inline]
    fn write_params(&self, first: &mut bool, html: bool, out: &mut String) {
        self.link().write_params(first, html, out)
    }
}

/// Query parameters whose names are data: a filter per attribute, an option per product
/// dimension, where the keys come from the data, not the code. A field marked
/// `#[route(prefix = "dim.")]` writes each entry as `dim.<key>=<value>`, in order, the key and
/// the value percent-encoded; an empty one writes nothing. A `BTreeMap`, a `Vec` or slice of
/// pairs, or a reference to one; not a `HashMap`, whose order would make the same link differ
/// from one render to the next.
///
/// ```
/// use std::collections::BTreeMap;
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/items/{slug}")]
/// struct Item<'a> {
///     slug: &'a str,
///     #[route(prefix = "dimension.")]
///     dimensions: &'a BTreeMap<String, String>,
/// }
///
/// let dimensions = BTreeMap::from([("form".to_string(), "graded".to_string()), ("grade".to_string(), "PSA 8".to_string())]);
/// let link = Item { slug: "pika", dimensions: &dimensions };
/// assert_eq!(link.href(), "/items/pika?dimension.form=graded&dimension.grade=PSA%208");
///
///
/// // Its handler reads them back with the other parameters, the prefix taken off:
/// async fn item(Params(item): Params<Item<'_>>) -> String {
///     format!("{} {:?}", item.slug, item.dimensions) // dimensions: BTreeMap<String, String>
/// }
/// # let _ = item;
/// ```
///
/// A prefix another parameter's name starts with would read that parameter as one of the family,
/// so it does not compile; nor does a prefix with a character a URL would have to escape:
///
/// ```compile_fail
/// use std::collections::BTreeMap;
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/items")]
/// struct Items<'a> {
///     #[route(prefix = "dim")]
///     dimensions: &'a BTreeMap<String, String>,
///     dimmed: Option<bool>,
/// }
/// ```
///
/// ```compile_fail
/// use std::collections::BTreeMap;
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/items")]
/// struct Items<'a> {
///     #[route(prefix = "dim[")]
///     dimensions: &'a BTreeMap<String, String>,
/// }
/// ```
///
/// And a `HashMap` is not one:
///
/// ```compile_fail
/// use std::collections::HashMap;
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/items")]
/// struct Items<'a> {
///     #[route(prefix = "dim.")]
///     dimensions: &'a HashMap<String, String>,
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "a #[route(prefix = ..)] field is a BTreeMap or a list of (key, value) pairs, not {Self}",
    note = "a HashMap's order changes from one render to the next, so the same link would differ: use a BTreeMap"
)]
pub trait Pairs {
    #[doc(hidden)]
    fn write_pairs(&self, prefix: &str, first: &mut bool, html: bool, out: &mut String);
}

impl<K: fmt::Display, V: fmt::Display> Pairs for std::collections::BTreeMap<K, V> {
    fn write_pairs(&self, prefix: &str, first: &mut bool, html: bool, out: &mut String) {
        for (key, value) in self {
            __private::keyed(prefix, key, value, first, html, out);
        }
    }
}

impl<K: fmt::Display, V: fmt::Display> Pairs for [(K, V)] {
    fn write_pairs(&self, prefix: &str, first: &mut bool, html: bool, out: &mut String) {
        for (key, value) in self {
            __private::keyed(prefix, key, value, first, html, out);
        }
    }
}

impl<K: fmt::Display, V: fmt::Display> Pairs for Vec<(K, V)> {
    fn write_pairs(&self, prefix: &str, first: &mut bool, html: bool, out: &mut String) {
        self.as_slice().write_pairs(prefix, first, html, out)
    }
}

impl<T: Pairs + ?Sized> Pairs for &T {
    fn write_pairs(&self, prefix: &str, first: &mut bool, html: bool, out: &mut String) {
        (**self).write_pairs(prefix, first, html, out)
    }
}

/// Where a redirect or a current-page check points: a typed route, a place on its page
/// ([`Route::at`]), a return address checked to be on this site ([`Local`]), or an
/// `corten::http::Uri` for a URL the app does not route (a payment page, a sign-in provider). Text is none of them, so a path typed as a string does not compile. Used by
/// [`crate::Req::redirect`] and [`crate::Req::is_current`].
///
/// It is also a link a view writes, `href={..}`: a component several pages draw takes where its
/// links and forms go as `&dyn Href`, so each page passes its own typed route, and an enum
/// whose variants each hold a route (an app's screens) derives it:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Route)] #[route("/inventory")] struct Inventory;
/// #[derive(Route)] #[route("/pull-sheet/{id}")] struct PullSheet<'a> { id: &'a str, sort: Option<&'a str> }
///
/// #[derive(Href)]
/// enum Screen<'a> { Inventory(Inventory), PullSheet(PullSheet<'a>), Given(&'a dyn Href) }
///
/// #[component]
/// fn Filter<'a>(action: &'a dyn Href) -> impl Render {
///     html! { <form method="get" action={action}><input name="q"></form> }
/// }
///
/// let to = Screen::PullSheet(PullSheet { id: "7", sort: Some("a&b") });
/// assert_eq!(html! { <a href={to}>"Pull sheet"</a> }.to_html(), r#"<a href="/pull-sheet/7?sort=a%26b">Pull sheet</a>"#);
/// let here = PullSheet { id: "7", sort: None };
/// assert_eq!(Filter { action: &here }.to_html(), r#"<form method="get" action="/pull-sheet/7"><input name="q"></form>"#);
/// assert_eq!(Screen::Inventory(Inventory).with_href(str::to_owned), "/inventory");
/// // A prop a component was given goes in one too, and `link` reads any of them.
/// assert_eq!(corten::route::link(&Screen::Given(&here)), "/pull-sheet/7");
/// ```
///
/// Each variant holds one link; a unit variant has no URL:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)] #[route("/inventory")] struct Inventory;
///
/// #[derive(Href)]
/// enum Screen { Inventory(Inventory), Settings }
/// # fn main() {}
/// ```
///
/// Nor is a variant that holds a link and more (the data belongs in the route):
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(Route)] #[route("/inventory")] struct Inventory;
///
/// #[derive(Href)]
/// enum Screen { Inventory(Inventory, u32) }
/// # fn main() {}
/// ```
///
/// Where one enum of every page's route would join code that should stay apart (a shared
/// component whose pages live in separate feature modules), its prop is a function that returns a
/// boxed link, and `href={..}` takes the box as it is. The link's own lifetime (`'h`) lets it borrow
/// what the page's data holds, apart from the function's:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Route)] #[route("/pull-sheet")] struct PullSheet<'a> { sort: Option<&'a str> }
///
/// #[component]
/// fn SortLinks<'a, 'h>(link: &'a dyn Fn(&'static str) -> Box<dyn Href + 'h>) -> impl Render {
///     html! { <a href={link("price")}>"Price"</a> <a href={&link("name")}>"Name"</a> }
/// }
///
/// let link = |sort| Box::new(PullSheet { sort: Some(sort) }) as Box<dyn Href>;
/// assert_eq!(
///     SortLinks { link: &link }.to_html(),
///     r#"<a href="/pull-sheet?sort=price">Price</a><a href="/pull-sheet?sort=name">Name</a>"#
/// );
/// ```
///
/// A value that is neither text nor a link is an error about the attribute:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// struct Sort;
/// let _ = html! { <a href={Sort}>"Price"</a> };
/// ```
///
/// Text is not a link, so a `&str` is not a `&dyn Href`:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[component]
/// fn Filter<'a>(action: &'a dyn Href) -> impl Render {
///     html! { <form action={action}></form> }
/// }
///
/// let _ = Filter { action: &"/pull-sheet/7" };
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a link",
    label = "a link goes here",
    note = "a link is a `#[derive(Route)]` value, `route.at(id)`, a `&dyn Href`, a `Box<dyn Href>`, an `Elsewhere`, a `Uri` or a `Local`, each itself or by reference, or a `#[derive(Href)]` enum of routes; of any other link a reference, as a component's prop is, is passed as `to as &dyn Href`",
    note = "text is not a link: a path from outside the code is `Local::parse(text)` (`None` when it is not a path on this site); a `Box` of a route is passed as the route itself, or boxed as `Box<dyn Href>`"
)]
pub trait Href {
    /// Writes the URL; with `html`, escaped for an attribute's value (`&` as `&amp;`). Where a link
    /// goes into a page, Corten asks one written by hand with `html` false and escapes what it wrote.
    fn write_link(&self, out: &mut String, html: bool);

    /// Writes the URL escaped for HTML, whatever [`Href::write_link`] does with its `html`.
    #[doc(hidden)]
    fn __write_link_html(&self, out: &mut String) {
        let start = out.len();
        self.write_link(out, false);
        crate::view::escape_from(out, start);
    }

    /// Calls `f` with the URL.
    fn with_href<T>(&self, f: impl FnOnce(&str) -> T) -> T
    where
        Self: Sized,
    {
        match self.as_text() {
            Some(text) => f(text),
            None => f(&link(self)),
        }
    }

    /// The URL, when the link holds it as text already (a [`Local`]), so a redirect reads it
    /// without writing it again.
    #[doc(hidden)]
    fn as_text(&self) -> Option<&str> {
        None
    }

    /// Whether the runtime may fetch the URL ahead of a click: a route's [`Route::may_prefetch`].
    fn prefetch(&self) -> bool {
        true
    }
}

/// After `href="..."`, the opt-out a link to a page not to prefetch carries. Only for `href`: a
/// form's `action` is never prefetched.
#[doc(hidden)]
#[inline]
pub fn no_prefetch(name: &str, prefetch: bool, out: &mut String) {
    if !prefetch && name == " href" {
        out.push_str(" data-no-prefetch");
    }
}

/// `link`, known only by its bound, as the attribute `name` (with its leading space), escaped as a
/// handler's argument is: its plain URL is written, and copied only if it needs an escape.
pub(crate) fn write_link_attr(link: &(impl Href + ?Sized), name: &str, out: &mut String) {
    out.push_str(name);
    out.push_str("=\"");
    let start = out.len();
    link.write_link(out, false);
    if crate::ascii::any(&out.as_bytes()[start..], crate::ascii::html) {
        let url = out.split_off(start);
        crate::view::escape_into(&url, out);
    }
    out.push('"');
    no_prefetch(name, link.prefetch(), out);
}

/// The URL of any [`Href`] as a header value: `Location` for a redirect.
pub(crate) fn header_value(to: &(impl Href + ?Sized)) -> Result<http::HeaderValue, http::header::InvalidHeaderValue> {
    // A Uri can hold UTF-8 in its path or query. Keep those bytes as sent before http 1.6,
    // while still refusing invalid header bytes. Borrow the text: a String with room to spare
    // would cost Bytes an allocation of its own.
    match to.as_text() {
        Some(text) => http::HeaderValue::from_bytes(text.as_bytes()),
        None => http::HeaderValue::from_bytes(link(to).as_bytes()),
    }
}

pub use corten_macros::Href;

/// The URL of any [`Href`], a `dyn Href` included, not escaped: `link(to)` where a `Sized` value
/// would call [`Href::with_href`].
pub fn link(to: &(impl Href + ?Sized)) -> String {
    let mut out = String::with_capacity(32);
    to.write_link(&mut out, false);
    out
}

/// A link held by reference is one, as a component's prop is, so an enum of links can hold it and a
/// handler's call can take it. Each type alone: one for every `&L` would meet the one for routes.
macro_rules! held_by_reference {
    ($([$($generics:tt)*] $ty:ty),* $(,)?) => {$(
        impl<$($generics)*> Href for &$ty {
            fn write_link(&self, out: &mut String, html: bool) {
                (**self).write_link(out, html)
            }

            fn __write_link_html(&self, out: &mut String) {
                (**self).__write_link_html(out)
            }

            fn as_text(&self) -> Option<&str> {
                (**self).as_text()
            }

            fn prefetch(&self) -> bool {
                (**self).prefetch()
            }
        }
    )*};
}
held_by_reference!(
    [] (dyn Href + '_),
    [] (dyn Href + Send + '_),
    [] (dyn Href + Send + Sync + '_),
    [] Box<dyn Href + '_>,
    [] Box<dyn Href + Send + '_>,
    [] Box<dyn Href + Send + Sync + '_>,
    [R: Route + ?Sized, I: crate::view::Id] At<'_, R, I>,
    [] Local,
    [] http::Uri,
    [] Elsewhere<'_>,
);

macro_rules! dyn_href {
    ($($ty:ty),*) => {$(
        impl crate::view::AttrValue for $ty {
            fn write_attr(&self, name: &str, out: &mut String) {
                out.push_str(name);
                out.push_str("=\"");
                self.__write_link_html(out);
                out.push('"');
                no_prefetch(name, self.prefetch(), out);
            }
        }

        impl Href for Box<$ty> {
            fn write_link(&self, out: &mut String, html: bool) {
                (**self).write_link(out, html)
            }

            fn __write_link_html(&self, out: &mut String) {
                (**self).__write_link_html(out)
            }

            fn as_text(&self) -> Option<&str> {
                (**self).as_text()
            }

            fn prefetch(&self) -> bool {
                (**self).prefetch()
            }
        }

        /// A boxed link (one a shared component's function prop returns) is written as the
        /// link it holds: `href={(paging.link)(by)}`.
        impl crate::view::AttrValue for Box<$ty> {
            fn write_attr(&self, name: &str, out: &mut String) {
                (**self).write_attr(name, out)
            }
        }
    )*};
}
dyn_href!(dyn Href + '_, dyn Href + Send + '_, dyn Href + Send + Sync + '_);

/// A path on this site taken from outside the code, a return address above all
/// (`/sign-in?next=/account/cart`): what [`Local::parse`] accepts can only lead to this site, so
/// `req.redirect(&next)` cannot send the user elsewhere (an open redirect). Whether the app has a
/// route a redirect can land on there is [`crate::Req::serves`]. `to_string()` gives the whole
/// address, query and fragment included.
///
/// ```
/// use corten::Local;
///
/// assert_eq!(Local::parse("/account/cart?step=2#pay").unwrap().path(), "/account/cart");
/// // Each of these leads a browser to another site, or is not a path: none is a Local.
/// for other in ["//evil.example", "/\\evil.example", "/\t/evil.example", "https://evil.example", "account", ""] {
///     assert!(Local::parse(other).is_none(), "{other:?}");
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local(String);

impl Local {
    /// `text` when it is a path on this site: it starts with one `/`, not `//` or `/\` (which a
    /// browser reads as another host), and is printable ASCII without `\`, so no control
    /// character or space a browser drops can turn it into one. Two more are refused because the
    /// browser would ask for another path than the one [`crate::Req::serves`] checks: a `.` or
    /// `..` segment, which it resolves away, and in the path a percent-escaped letter, digit or
    /// `-._~` (`%61`, `%2e`), which a browser may send as the plain character (WebKit does).
    /// Anything else, a full URL included, is `None`: send the user to the fallback.
    pub fn parse(text: &str) -> Option<Local> {
        let bytes = text.as_bytes();
        let path = bytes.first() == Some(&b'/') && !matches!(bytes.get(1), Some(b'/' | b'\\'));
        let printable = bytes.iter().all(|&b| b.is_ascii_graphic() && b != b'\\');
        let route = text.split(['?', '#']).next().unwrap_or("");
        let dots = route.split('/').any(|segment| segment == "." || segment == "..");
        (path && printable && !dots && !escapes_unreserved(route)).then(|| Local(text.to_string()))
    }

    /// The path, without the query or fragment: what the app's routes are matched against.
    pub fn path(&self) -> &str {
        self.0.split(['?', '#']).next().unwrap_or("")
    }
}

/// Whether `path` has a percent escape of an unreserved character, a letter, a digit, `-`, `.`, `_`
/// or `~` (`%61`, `%2e`), which a browser may ask for as the plain character while its
/// `location.pathname` keeps the escape (WebKit does). No link Corten writes has one: a typed route
/// writes those characters as they are, [`Local::parse`] refuses a path with one, and a nav entry's
/// other address with one, once its `.` and `..` segments are resolved, is left out
/// ([`crate::NavTo::also`]).
#[inline(always)]
pub(crate) fn escapes_unreserved(path: &str) -> bool {
    // A loop over the bytes, always inlined, not `split` and `any`: shared, those adapters were left
    // out of line and `Local::parse` measured about 18 instructions a call more than with them
    // written in it, and this measured about 17 fewer than that.
    let bytes = path.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'%' {
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                let b = (high * 16 + low) as u8;
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

impl std::fmt::Display for Local {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Href for Local {
    fn write_link(&self, out: &mut String, html: bool) {
        write_text(&self.0, out, html)
    }

    fn as_text(&self) -> Option<&str> {
        Some(&self.0)
    }
}

impl Local {
    /// The whole address, as text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// `route`'s URL, escaped for HTML with `html`.
#[inline]
fn write_route(route: &(impl Route + ?Sized), out: &mut String, html: bool) {
    if html {
        route.__write_href_html(out)
    } else {
        route.write_href(out, false)
    }
}

/// A URL that is already text, escaped for an attribute with `html`.
fn write_text(url: &str, out: &mut String, html: bool) {
    if html {
        crate::view::escape_into(url, out)
    } else {
        out.push_str(url)
    }
}

/// A byte a route's path has as text, which a browser sends as it is.
const fn plain(c: u8) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, b'-' | b'.' | b'_' | b'~' | b'!' | b'$' | b'*' | b'+' | b',' | b';' | b'=' | b':' | b'@')
}

/// Whether `path` has the shape `#[derive(Route)]` writes, checked when the app compiles so a
/// `Route` written by hand is held to it too: each segment is `{name}` (lowercase letters, digits
/// and `_`), `{*name}` as the last, or text a browser sends as it is (letters, digits and
/// `-._~!$*+,;=:@`) other than `.` and `..`, which it resolves away; [`with_suffixes`] adds a
/// route with text after a parameter (`{name}.xml`), and [`chosen`] matches both shapes, as the
/// router does. (The derive also refuses a name used twice; that changes no route's match, so it
/// is not checked here.)
pub(crate) const fn route_shaped(path: &str) -> bool {
    const fn name(c: u8, first: bool) -> bool {
        c.is_ascii_lowercase() || c == b'_' || (!first && c.is_ascii_digit())
    }
    let b = path.as_bytes();
    // `//..` is another site's address to a browser.
    if b.is_empty() || b[0] != b'/' || (b.len() > 1 && b[1] == b'/') {
        return false;
    }
    let mut start = 1;
    while start <= b.len() {
        let mut end = start;
        while end < b.len() && b[end] != b'/' {
            end += 1;
        }
        if end > start && b[start] == b'{' {
            let mut j = start + 1;
            if j < end && b[j] == b'*' {
                if end != b.len() {
                    return false;
                }
                j += 1;
            }
            if b[end - 1] != b'}' || j >= end - 1 || !name(b[j], true) {
                return false;
            }
            while j < end - 1 {
                if !name(b[j], false) {
                    return false;
                }
                j += 1;
            }
        } else {
            // `.` or `..`, which a browser resolves away.
            if end > start && b[start] == b'.' && (end == start + 1 || (end == start + 2 && b[start + 1] == b'.')) {
                return false;
            }
            let mut j = start;
            while j < end {
                if !plain(b[j]) {
                    return false;
                }
                j += 1;
            }
        }
        start = end + 1;
    }
    true
}

#[cfg(test)]
#[test]
fn a_route_path_has_the_shape_the_derive_writes() {
    for ok in [
        "/",
        "/items",
        "/items/{id}",
        "/items/{id}/edit",
        "/files/{*rest}",
        "/a//b",
        "/a.b~c",
        "/{a_1}",
        "/.well-known/{x}",
        "/a/...",
    ] {
        assert!(route_shaped(ok), "{ok}");
    }
    for bad in [
        "",
        "items",
        "/item_{id}",
        "/{id}x",
        "/a}",
        "/{}",
        "/{*}",
        "/{a/b}",
        "/{*x}/y",
        "/{Id}",
        "/{1a}",
        "/a|b",
        "/a%20b",
        "/caf\u{e9}",
        "/{{x}}",
        "/{",
        "/{*",
        "/{a",
        "/{*x}/",
        "//evil.example/{x}",
        "//",
        "/a/..",
        "/./x",
        "/a/./{x}",
        "/../{*rest}",
    ] {
        assert!(!route_shaped(bad), "{bad}");
    }
}

/// Of `routes` (each pattern, and whether it has a `GET` handler), the one the router picks for
/// `path`: of those that match, the one whose segments are most specific from the left, text
/// before `{name}` before `{*rest}`, as matchit tries them.
pub(crate) fn chosen(routes: &[(&'static str, bool)], path: &str) -> Option<(&'static str, bool)> {
    // Each segment's rank, compared from the left without collecting them.
    fn preference(pattern: &str) -> impl Iterator<Item = u8> + '_ {
        pattern.split('/').map(|s| {
            if s.starts_with("{*") {
                0
            } else if s.starts_with('{') {
                1
            } else {
                2
            }
        })
    }
    // The router picks by each segment's shape (it matches `{page}.xml` as `{page}`); a route with
    // text after a parameter then answers 404 when the segment lacks it, so the path is not served.
    routes
        .iter()
        .copied()
        .filter(|(pattern, _)| segments_match(pattern, path, false))
        .max_by(|(a, _), (b, _)| preference(a).cmp(preference(b)))
        .filter(|(pattern, _)| routes_path(pattern, path))
}

/// Whether `path` is one `pattern` routes, as the router (matchit) matches it: `{name}` is one
/// nonempty segment (`/items//edit` does not match `/items/{id}/edit`);
/// `{*rest}` is the rest of the path (not empty); `{name}text` is a segment that
/// ends in the text with something before it (Corten checks the text, as the router matches `{name}`);
/// and the text is compared as it is written, so `/items/` is not `/items`. These are all the
/// shapes a route macro takes.
pub(crate) fn routes_path(pattern: &str, path: &str) -> bool {
    segments_match(pattern, path, true)
}

/// [`routes_path`], with the text after a parameter required (`text`) or not (as the router matches).
fn segments_match(pattern: &str, path: &str, text: bool) -> bool {
    let (mut pattern, mut path) = (pattern.split('/'), path.split('/'));
    loop {
        match (pattern.next(), path.next()) {
            (None, None) => return true,
            (Some(want), Some(got)) if want.starts_with("{*") => {
                return !got.is_empty() || path.next().is_some();
            }
            (Some(want), Some(got)) if want.starts_with('{') => {
                let after = if text { want.split_once('}').map_or("", |(_, after)| after) } else { "" };
                if got.is_empty() {
                    return false;
                }
                if !after.is_empty() {
                    // The text must end the segment as written, not as the tail of an escape
                    // (`a%2e` does not end in `e`: it is `a.`).
                    let Some(head) = got.strip_suffix(after).filter(|head| !head.is_empty()) else {
                        return false;
                    };
                    let head = head.as_bytes();
                    if head.ends_with(b"%") || (head.len() >= 2 && head[head.len() - 2] == b'%') {
                        return false;
                    }
                }
            }
            (Some(want), Some(got)) if want == got => {}
            _ => return false,
        }
    }
}

#[cfg(test)]
mod local_tests {
    use super::{chosen, routes_path, Local};

    #[test]
    fn a_path_matches_a_pattern_as_the_router_matches_it() {
        for (pattern, path, want) in [
            ("/", "/", true),
            ("/", "/a", false),
            ("/items", "/items", true),
            ("/items", "/items/", false),
            ("/items/{id}", "/items/7", true),
            ("/items/{id}", "/items/", false),
            ("/items/{id}/edit", "/items//edit", false),
            ("/a/{x}/{y}", "/a//", false),
            ("/a/{x}/{y}", "/a//2", false),
            ("/items/{id}", "/items/7/edit", false),
            ("/items/{id}/edit", "/items/7/edit", true),
            ("/files/{*rest}", "/files/a/b", true),
            ("/files/{*rest}", "/files/a/", true),
            ("/files/{*rest}", "/files/", false),
            ("/files/{*rest}", "/files", false),
            ("/a/{x}/{y}", "/a/1/2", true),
            ("/{*rest}", "/", false),
            ("/{*rest}", "/a", true),
            ("/items/{id}", "/items/%2F", true),
            ("/check", "/%63heck", false),
            ("/sitemap/{page}.xml", "/sitemap/3.xml", true),
            ("/sitemap/{page}.xml", "/sitemap/3", false),
            ("/sitemap/{page}.xml", "/sitemap/.xml", false),
            ("/sitemap/{page}.xml", "/sitemap/3.xml.bak", false),
            ("/x/{n}e", "/x/a%2e", false),
            ("/x/{n}ab", "/x/a%ab", false),
            ("/x/{n}e", "/x/a%25e", true),
            ("/sitemap/{page}.xml/x", "/sitemap/3.xml/x", true),
        ] {
            assert_eq!(routes_path(pattern, path), want, "{pattern} {path}");
        }
        for (path, written, want) in [
            ("/items/{id}", "/items/{id}", true),
            ("/sitemap/{kind}/{page}", "/sitemap/{kind}/{page}.xml", true),
            ("/s/{a}/{b}", "/s/{a}.x/{b}.y", true),
            ("/s/{a}", "/s/{a}.x/y", false),
            ("/s/{a}", "/s/{b}.x", false),
            ("/s/x", "/s/x.y", false),
            ("/f/{*rest}", "/f/{*rest}.xml", false),
            ("/s/{a}", "/s/{a}.{b}", false),
            ("/s/{a}/b", "/s/{a}/b", true),
            // Only the text a browser sends as it is.
            ("/s/{a}", "/s/{a}.x|y", false),
            ("/s/{a}/b", "/s/{a}?x/b", false),
            ("/s/{a}", "/s/{a}%20", false),
            // `.` or `..` after a parameter is a dot segment for a value of dots or none.
            ("/s/{a}", "/s/{a}.", false),
            ("/s/{a}", "/s/{a}..", false),
            ("/s/{a}/b", "/s/{a}../b", false),
            ("/s/{a}/b", "/s/{a}./b", false),
            ("/s/{a}", "/s/{a}...", true),
            ("/s/{a}/b", "/s/{a}.x/b", true),
            ("/s/{a}/b", "/s/{a}..x/b", true),
        ] {
            assert_eq!(super::written_fits(path, written), want, "{path} {written}");
        }
        for (a, b, want) in [
            ("/feeds/{name}.rss", "/feeds/{id}.atom", true),
            ("/feeds/{name}.rss", "/feeds/{name}.rss", false),
            ("/feeds/{name}.rss", "/feeds/{id}.rss", false),
            ("/feeds/{name}.rss", "/feeds/{name}", true),
            ("/feeds/{name}.rss", "/feeds/{*rest}", false),
            ("/feeds/{name}.rss", "/other/{name}.atom", false),
            ("/a/{x}.r/b", "/a/{y}.s/b", true),
            ("/a/{x}.r/b", "/a/{y}.s/c", false),
            ("/a/{x}", "/a/{y}", false),
        ] {
            assert_eq!(super::clash(a, b), want, "{a} {b}");
            assert_eq!(super::clash(b, a), want, "{b} {a}");
        }
        for (path, other, beside) in [
            ("/{name}.txt", "/{*page}", true),
            ("/docs/{name}.md", "/docs/{*rest}", true),
            ("/{kind}.x/{name}", "/{a}/{*rest}", true),
            ("/docs/{name}.md", "/{*page}", false),
            ("/docs/{name}.md", "/blog/{*rest}", false),
            ("/{*page}", "/{*page}", false),
        ] {
            assert_eq!(super::beside_catch_all(path, other), beside, "{path} beside {other}");
        }
    }

    #[test]
    fn the_route_the_router_picks_decides() {
        let routes = [
            ("/cart/{id}", true),
            ("/cart/add", false),
            ("/{*page}", true),
            ("/items/{id}", true),
            ("/items/{id}/{*rest}", false),
        ];
        for (path, want) in [
            ("/cart/7", Some(("/cart/{id}", true))),
            ("/cart/add", Some(("/cart/add", false))),
            ("/about/team", Some(("/{*page}", true))),
            ("/items/7", Some(("/items/{id}", true))),
            ("/items/7/x", Some(("/items/{id}/{*rest}", false))),
            ("/", None),
        ] {
            assert_eq!(chosen(&routes, path), want, "{path}");
        }
    }

    #[test]
    fn only_a_path_on_this_site_is_local() {
        for ok in [
            "/",
            "/a",
            "/a?b=c&d=%2F%2F",
            "/a#x",
            "/%2F%2Fevil.example",
            "/a//b",
            "/a/.b",
            "/a/b..",
            "/a?x=/../",
            "/a?q=%61",
            "/a%20b",
            "/a%2fb",
            "/50%",
            "/a%2",
        ] {
            assert_eq!(Local::parse(ok).map(|l| l.to_string()).as_deref(), Some(ok), "{ok:?}");
        }
        for bad in [
            "",
            "a",
            "//evil",
            "/\\evil",
            "/a\\b",
            "/\t/evil",
            "/\n/evil",
            "/a b",
            "/caf\u{e9}",
            "/\x7f",
            "http://evil",
            " /a",
            "/a/./b",
            "/a/..",
            "/./a",
            "/a/%2e%2E/b",
            "/a/.%2E",
            "/items/..",
            "/cart/%61dd",
            "/%7Euser",
            "/a%2Db",
            "/a%5Fb",
            "/%31",
            // An escape after a `%` without two hex digits is one still: WebKit asks for
            // `/a/%7%33x` as `/a/%73x`.
            "/a/%7%33x",
            "/a/%%41",
        ] {
            assert!(Local::parse(bad).is_none(), "{bad:?}");
        }
        assert_eq!(Local::parse("/a/b?c#d").unwrap().path(), "/a/b");
        assert_eq!(Local::parse("/a#d?x").unwrap().path(), "/a");
    }

    /// A link written as `dyn Href` is escaped for the attribute, whatever it holds.
    #[test]
    fn a_dyn_href_is_escaped_for_its_attribute() {
        use super::{link, Href};
        use crate::view::AttrValue;
        let local = Local::parse("/a?q=\"x\"&b='<y>'").unwrap();
        let uri = http::Uri::from_static("https://example.com/p?a=1&b=2");
        for (to, want) in [
            (&local as &dyn Href, r#" href="/a?q=&quot;x&quot;&amp;b=&#39;&lt;y&gt;&#39;""#),
            (&uri as &dyn Href, r#" href="https://example.com/p?a=1&amp;b=2""#),
        ] {
            let mut out = String::new();
            to.write_attr(" href", &mut out);
            assert_eq!(out, want);
            assert!(!link(to).contains("&amp;"), "plain for a redirect");
        }
    }
}

impl Href for http::Uri {
    fn write_link(&self, out: &mut String, html: bool) {
        write_text(&self.to_string(), out, html)
    }
}

/// A place on a page outside the app: an address the app does not route (another site, another
/// app of the same product) and the id of an element there, which that page's markup owns. An
/// `corten::http::Uri` cannot hold a `#fragment` (it drops one it parses), so this is what a
/// redirect to such a place takes:
///
/// ```
/// use corten::{http::Uri, prelude::*, route::Elsewhere};
///
/// let compare = Uri::from_static("https://example.com/compare?x=1");
/// let to = Elsewhere::at(&compare, "fee-calculator");
/// // In a handler: req.moved(&to), req.redirect(&to).
/// assert_eq!(to.href(), "https://example.com/compare?x=1#fee-calculator");
/// // The id as the element has it, percent-encoded as the browser decodes it.
/// assert_eq!(Elsewhere::at(&compare, "fees & taxes").href(), "https://example.com/compare?x=1#fees%20&%20taxes");
/// ```
///
/// A place on one of the app's own pages is [`Route::at`], whose id the markup and the URL share,
/// so the address is a full URL (a scheme and a host); a path is a mistake a debug build reports.
pub struct Elsewhere<'a> {
    uri: &'a http::Uri,
    id: &'a str,
}

impl<'a> Elsewhere<'a> {
    /// The element with `id` on the page at `uri`.
    pub fn at(uri: &'a http::Uri, id: &'a str) -> Self {
        debug_assert!(
            uri.scheme().is_some() && uri.authority().is_some(),
            "corten: Elsewhere::at takes a full URL outside the app ({uri}); a place on the app's own page is route.at(Id)"
        );
        Elsewhere { uri, id }
    }

    /// The URL as a string: the address, `#`, and the id.
    pub fn href(&self) -> String {
        let mut out = self.uri.to_string();
        out.push('#');
        Encode { out: &mut out, keep: FRAGMENT }.push(self.id);
        out
    }
}

impl Href for Elsewhere<'_> {
    fn write_link(&self, out: &mut String, html: bool) {
        write_text(&self.href(), out, html)
    }
}

impl<R: Route + ?Sized> Href for R {
    fn write_link(&self, out: &mut String, html: bool) {
        write_route(self, out, html)
    }

    fn __write_link_html(&self, out: &mut String) {
        self.__write_href_html(out)
    }

    fn prefetch(&self) -> bool {
        self.may_prefetch()
    }
}

/// A link to a page of this app: a typed route, a place on one (`route.at(id)`), a [`Local`]
/// return address, or a `#[derive(Href)]` enum whose variants all are. Taken where only a page of
/// the app's own works: [`crate::Req::redirect_with_notice`] (a notice is shown by the app's page),
/// and a web app manifest's `id` and shortcuts ([`crate::pwa::Manifest::id`],
/// [`crate::pwa::Shortcut::new`]), which a browser drops when they are on another origin. An
/// `corten::http::Uri`, a string or an [`Elsewhere`] is not one. Sealed: Corten and the derive
/// implement it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a page of this app",
    label = "not a typed route, `route.at(id)`, `Local` or `#[derive(Href)]` enum of those",
    note = "only a page of this app fits here: name it by its route (to send a request to another site, use `req.redirect`)"
)]
pub trait OnSite: Href + on_site::Sealed {}

#[doc(hidden)]
pub mod on_site {
    /// Keeps [`super::OnSite`] to the links Corten knows are the app's; `#[derive(Href)]`
    /// implements it for an enum whose variants all are.
    pub trait Sealed {}
}

impl<R: Route + ?Sized> on_site::Sealed for R {}
impl<R: Route + ?Sized> OnSite for R {}

impl<R: Route + ?Sized, I: crate::view::Id> on_site::Sealed for At<'_, R, I> {}
impl<R: Route + ?Sized, I: crate::view::Id> OnSite for At<'_, R, I> {}

impl on_site::Sealed for Local {}
impl OnSite for Local {}

/// For each byte, `SEGMENT` when it is written as it is in a path segment or query value
/// (unreserved: letters, digits, `-._~`), `REST` when it is in a `{*rest}` value (those and
/// `/`), and `FRAGMENT` when it is in another site's `#fragment` (those, `/`, `?`, `:`, `@` and
/// the sub-delimiters `!$&'()*+,;=`); everything else is %XX. Every byte but `.` also has
/// `DOTLESS`, so the pass [`Encode::push`] makes over a value says whether it has a dot.
static KEEP: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut b = 0;
    while b < 256 {
        let c = b as u8;
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~') {
            table[b] = SEGMENT | REST | FRAGMENT;
        }
        if matches!(c, b'/' | b'?' | b':' | b'@' | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=') {
            table[b] = FRAGMENT;
        }
        b += 1;
    }
    table[b'/' as usize] = REST | FRAGMENT;
    let mut b = 0;
    while b < 256 {
        if b != b'.' as usize {
            table[b] |= DOTLESS;
        }
        b += 1;
    }
    table
};
const SEGMENT: u8 = 1;
const REST: u8 = 2;
const FRAGMENT: u8 = 4;
const DOTLESS: u8 = 8;

/// A route-derived MCP tool's argument written into `out` where its route's path has the
/// parameter, as a link writes it: `rest` for a `{*rest}`, slashes kept, and `text` where text
/// follows it in its segment (`{page}.xml`). `false`, with nothing written, for a value the path
/// cannot carry: an empty one where the router needs a segment, or a `.` or `..` segment, which a
/// client resolves away (docs/design.md#limit-path-values).
#[cfg(feature = "agent")]
pub(crate) fn write_tool_segment(value: &str, rest: bool, text: bool, out: &mut String) -> bool {
    let refused = if rest {
        value.is_empty() || value.split('/').any(|segment| segment == "." || segment == "..")
    } else if text {
        value.is_empty()
    } else {
        matches!(value, "" | "." | "..")
    };
    if !refused {
        Encode { out, keep: if rest { REST } else { SEGMENT } }.push(value);
    }
    !refused
}

/// Percent-encodes what is written to it into `out`. `keep` is `SEGMENT`, `REST` or `FRAGMENT`.
struct Encode<'a> {
    out: &'a mut String,
    keep: u8,
}

impl Encode<'_> {
    /// A value with nothing to encode (most ids and slugs) is one copy, found by ANDing every
    /// byte's table entry, with no branch per byte. Otherwise each run of bytes kept as they are is
    /// copied at once. A run is ASCII; between two encoded bytes of one character it is empty, and
    /// is skipped there, since that index is not a character boundary. Returns that AND, whose
    /// `DOTLESS` bit says whether `s` has no `.`.
    #[inline]
    fn push(&mut self, s: &str) -> u8 {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let bytes = s.as_bytes();
        let all = bytes.iter().fold(self.keep | DOTLESS, |all, &b| all & KEEP[b as usize]);
        if all & self.keep != 0 {
            self.out.push_str(s);
            return all;
        }
        let mut start = 0;
        while let Some(at) = bytes[start..].iter().position(|&b| KEEP[b as usize] & self.keep == 0) {
            let i = start + at;
            let b = bytes[i];
            if at > 0 {
                self.out.push_str(&s[start..i]);
            }
            self.out.push('%');
            self.out.push(HEX[(b >> 4) as usize] as char);
            self.out.push(HEX[(b & 15) as usize] as char);
            start = i + 1;
        }
        self.out.push_str(&s[start..]);
        all
    }
}

impl fmt::Write for Encode<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push(s);
        Ok(())
    }
}

/// A route's parameters, read from the request: what a handler of a route with parameters
/// takes, `Params<url::Item<'_>>`. It has the route's fields, owned (a `&'a str` or `Cow<'a, str>`
/// is a `String`, a `&'a [T]` a `Vec<T>`, any other `&'a T` a `T`), filled the way a link writes them:
/// a path parameter from its segment, percent-decoded; a query parameter by the name serde reads
/// (`None`, or empty for a list, when the query leaves it out; a field with `#[serde(default)]`
/// its default); a `#[route(query)]` field's set each of its fields the same way; a
/// `#[route(prefix = "dim.")]` field from each parameter with the prefix, taken off. A word an
/// enum does not have (an old bookmark) reads as missing, and a prefixed entry holding one is
/// left out; a request whose parameters otherwise do not fit is a `400 Bad Request`, whose Problem
/// Details, for a JSON client, name the first of them and what was expected in `fields`.
///
/// A route that owns its fields comes as itself, with what it derives and its links:
/// `req.redirect(&url::Items { page: None, ..at.clone() })`. One that borrows any (`&'static str`
/// too) comes as a struct of the same fields. A request makes the route, its private fields included,
/// so holding one proves nothing about who built it.
///
/// So the link and the handler cannot disagree about a parameter's name or type, and a handler
/// of a route with a parameter in its path must take the route's `Params`: in a
/// `#[corten::routes]` module, one that reads another route's, or none, does not compile.
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> {
///         pub id: &'a str,
///         pub tab: Option<&'a str>,
///     }
/// }
///
/// async fn show(item: Params<url::Item<'_>>) -> String {
///     format!("{} on {}", item.id, item.tab.as_deref().unwrap_or("details"))
/// }
///
/// let app = App::new(url::router());
/// # let _ = app;
/// assert_eq!(url::Item { id: "a/b", tab: Some("offers") }.href(), "/items/a%2Fb?tab=offers");
/// ```
///
/// A route names its handler from where the module is declared, so a `use` inside the module
/// that brings one in does not compile, and the error is at the `use`:
///
/// ```compile_fail
/// mod page {
///     pub async fn show() -> &'static str {
///         "hi"
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     use super::page::{show as home};
///
///     #[route("/", get = home)]
///     pub struct Home;
/// }
/// # fn main() {}
/// ```
///
/// and neither does a handler written inside the module:
///
/// ```compile_fail
/// #[corten::routes]
/// mod url {
///     async fn home() -> &'static str {
///         "hi"
///     }
///
///     #[route("/", get = home)]
///     pub struct Home;
/// }
/// # fn main() {}
/// ```
///
/// A `use` the module needs for itself (a field's type, here a module a handler is also named
/// through) is left alone:
///
/// ```
/// mod page {
///     pub async fn show() -> &'static str {
///         "hi"
///     }
///     pub type Tab = u8;
/// }
/// use page::show as home;
///
/// #[corten::routes]
/// mod url {
///     use super::page;
///
///     #[route("/", get = home)]
///     pub struct Home;
///
///     #[route("/page", get = page::show)]
///     pub struct Page {
///         pub tab: Option<page::Tab>,
///     }
/// }
/// # fn main() {
/// #     let _ = url::router();
/// # }
/// ```
///
/// A handler that reads its parameters some other way, or another route's, does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// /// A reader of the path that is not Corten's, as another framework's `Path` is.
/// struct Path<T>(T);
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> { pub id: &'a str }
/// }
///
/// async fn show(Path(id): Path<String>) -> String {
///     id
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> { pub id: &'a str }
///
///     #[route("/sellers/{seller}", get = seller)]
///     pub struct Seller<'a> { pub seller: &'a str }
/// }
///
/// async fn show(item: Params<url::Seller<'_>>) -> String {
///     item.seller.clone()
/// }
///
/// async fn seller(seller: Params<url::Seller<'_>>) -> String {
///     seller.seller.clone()
/// }
/// # fn main() {}
/// ```
///
/// `any = relay` serves every method (a relay to another server behind a catch-all), so it is the
/// route's only handler:
///
/// ```compile_fail
/// use corten::{http::Request, prelude::*, route::FromUrl};
///
/// #[corten::routes]
/// mod url {
///     #[route("/{*rest}", get = relay, any = relay)]
///     pub struct Elsewhere<'a> { pub rest: &'a str }
/// }
///
/// async fn relay<R: FromUrl>(_: Params<R>, _: Request) -> &'static str {
///     "upstream"
/// }
/// # fn main() {}
/// ```
///
/// A handler that is a type's own is named by the type. A module of routes has no `Self`, even
/// inside an `impl`'s function, so `Self::..` does not compile, also where every type has a handler
/// of that name:
///
/// ```compile_fail
/// use std::future::{ready, Ready};
///
/// trait Shown {
///     const SHOW: fn() -> Ready<&'static str> = || ready("shown");
/// }
///
/// impl<T> Shown for T {}
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = Self::SHOW)]
///     pub struct Home;
/// }
/// # fn main() {}
/// ```
///
/// A generic handler is named without type arguments: each route picks it by the `Params` it
/// takes, so `any = relay::<..>` does not compile:
///
/// ```compile_fail
/// use corten::{http::Request, prelude::*, route::FromUrl};
///
/// #[corten::routes]
/// mod url {
///     #[route("/{*rest}", any = relay::<Elsewhere<'static>>)]
///     pub struct Elsewhere<'a> { pub rest: &'a str }
/// }
///
/// async fn relay<R: FromUrl>(_: Params<R>, _: Request) -> &'static str {
///     "upstream"
/// }
/// # fn main() {}
/// ```
///
/// A field `Params` has no owned form for (a borrowed `#[route(query)]` set) or a `#[serde(..)]`
/// key it does not follow (`alias`, `with`, `flatten`, `skip`, a container `default`, ...),
/// on the route or on a query set it includes, leaves the route's links as they are, and a handler that
/// takes its `Params` does not compile, rather than read the parameters differently from how
/// links write them:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route(query)]
/// pub struct Filters<'a> { pub q: Option<&'a str> }
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> { pub id: &'a str, #[route(query)] pub filters: super::Filters<'a> }
/// }
///
/// async fn show(item: Params<url::Item<'_>>) -> String {
///     item.id.clone()
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// pub struct Filters { #[serde(alias = "query")] pub q: Option<String> }
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> { pub id: &'a str, #[route(query)] pub filters: super::Filters }
/// }
///
/// async fn show(item: Params<url::Item<'_>>) -> String {
///     item.id.clone()
/// }
/// # fn main() {}
/// ```
///
/// A set's container `#[serde(default)]` is refused the same way: a link of a set whose default
/// has `sort: Some("name")` writes no `sort` for `None`, which the default would read back as
/// `Some("name")`. A field's own `#[serde(default)]` is followed.
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// #[serde(default)]
/// pub struct Paging { pub limit: Option<String> }
///
/// #[corten::routes]
/// mod url {
///     #[route("/orders", get = list)]
///     pub struct Orders { #[route(query)] pub paging: super::Paging }
/// }
///
/// async fn list(orders: Params<url::Orders>) -> String {
///     orders.paging.limit.clone().unwrap_or_default()
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<'a> { pub id: &'a str, #[serde(alias = "t")] pub tab: Option<&'a str> }
/// }
///
/// async fn show(item: Params<url::Item<'_>>) -> String {
///     item.id.clone()
/// }
/// # fn main() {}
/// ```
///
/// A route with a type parameter cannot be named for the check, so in a routes module one with a
/// parameter in its path does not compile, with a message that says so (it never could be routed:
/// the module names each route without arguments):
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/items/{id}", get = show)]
///     pub struct Item<T: std::fmt::Display> { pub id: T }
/// }
///
/// async fn show() -> &'static str {
///     "item"
/// }
/// # fn main() {}
/// ```
///
/// A link writes `Some("")` as `?tab=`, which reads back as `None` (a blank form field is no
/// value); and a `#[route(prefix = ..)]` map keeps the last value of a key sent twice, as a
/// `BTreeMap` does. A name that a route's field and its `#[route(query)]` set both write, or a
/// set's prefix that one of the route's names starts with, does not compile:
///
/// ```compile_fail,E0080
/// use std::collections::BTreeMap;
/// use corten::prelude::*;
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// pub struct Filters { #[route(prefix = "f")] pub facets: BTreeMap<String, String> }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { pub from: Option<u32>, #[route(query)] pub filters: Filters }
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// pub struct Paging { pub page: Option<u32> }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { pub page: Option<u32>, #[route(query)] pub paging: Paging }
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// pub struct Paging { pub page: Option<u32> }
///
/// #[derive(Default, Route)]
/// #[route(query)]
/// pub struct Filters { pub page: Option<u32>, #[route(query)] pub paging: Paging }
///
/// #[derive(Route)]
/// #[route("/items")]
/// pub struct Items { #[route(query)] pub filters: Filters }
/// ```
pub struct Params<R: FromUrl + ?Sized>(pub R::Params);

impl<R: FromUrl + ?Sized> std::ops::Deref for Params<R> {
    type Target = R::Params;

    fn deref(&self) -> &R::Params {
        &self.0
    }
}

impl<R: FromUrl + ?Sized> std::ops::DerefMut for Params<R> {
    fn deref_mut(&mut self) -> &mut R::Params {
        &mut self.0
    }
}

impl<R: Route + FromUrl + ?Sized> Params<R>
where
    R::Path: __private::ReadPath,
{
    /// The path parameters of `R`, read from a request for `R` or for any route under it, for an
    /// [`crate::Identify`] whose caller depends on the address (a member of the team in
    /// `/t/{team}`, on every page of the team):
    ///
    /// ```
    /// use corten::{http::request::Parts, prelude::*};
    ///
    /// #[corten::routes(caller = Member)]
    /// mod url {
    ///     #[route("/t/{team}", get = home)]
    ///     pub struct Team<'a> { pub team: &'a str }
    ///
    ///     #[route("/t/{team}/board/{id}", get = board)]
    ///     pub struct Board<'a> { pub team: &'a str, pub id: u32 }
    /// }
    ///
    /// #[derive(Clone, Hash)]
    /// struct Member { team: String }
    ///
    /// impl<S: Sync> Identify<S> for Member {
    ///     async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
    ///         let Params(at) = Params::<url::Team<'_>>::of(parts)?;
    ///         // A real app asks its store whether the viewer is in this team.
    ///         if at.team == "red" { Ok(Member { team: at.team }) } else { Err(Refused::not_found()) }
    ///     }
    /// }
    ///
    /// async fn home(Caller(member): Caller<Member>, _: Params<url::Team<'_>>) -> String {
    ///     member.team
    /// }
    ///
    /// async fn board(Caller(member): Caller<Member>, board: Params<url::Board<'_>>) -> String {
    ///     format!("{} {}", member.team, board.id)
    /// }
    /// # let _ = App::new(url::router()).router();
    /// ```
    ///
    /// The route matched must be written as `R` is, then nothing or more segments, with the same
    /// parameter names: `/t/{team}/board/{id}` is under `/t/{team}`, `/team/{x}` and
    /// `/t/{slug}/board` are not. The values are the matched path's, as the handler's own
    /// [`Params`] reads them, whatever a middleware did to `parts.uri` since, so read the address
    /// with this and not from there. `R`'s query fields are read as if none were sent: the query is
    /// the matched route's.
    ///
    /// 1. On a route that is not under `R` it is a refusal no request can mend, the app's mistake:
    ///    a 500 that `Option<Caller<T>>` answers too, with the reason in the log. So it is in a
    ///    layer outside the app, which runs before a route is matched, for an `R` that needs a
    ///    query field, and on a request whose [`Signal`](crate::Signal) an extractor or a
    ///    middleware took out or replaced. In an app that another app's handler hands its request
    ///    to, a layer outside it reads the other app's address: read it there only for an app that
    ///    is not served that way. An `unstaged` route of such an app has the other's signal, so an
    ///    extractor of your own there reads no caller ([`Unstaged`](crate::answer::Unstaged)).
    /// 2. A value that is not its parameter's type (`/orgs/seven` for a `u32`) names nothing, so
    ///    it is [`Refused::not_found`](crate::Refused::not_found), as a value that names no record
    ///    is. A handler whose own `Params` comes before its `Caller` answers its 400 first.
    /// 3. With no route matched (an unknown URL, which a middleware sees too) it is
    ///    `Refused::not_found` as well. The error page's request has no matched route either: its
    ///    `Option<Caller<T>>` is the caller the handler or a middleware found, and `None` when
    ///    neither looked.
    ///
    /// A route with no parameters has none to read:
    ///
    /// ```compile_fail,E0599
    /// use corten::{http::request::Parts, prelude::*};
    ///
    /// #[derive(Route)]
    /// #[route("/teams")]
    /// struct Teams;
    ///
    /// fn read(parts: &Parts) {
    ///     let _ = Params::<Teams>::of(parts);
    /// }
    /// ```
    pub fn of(parts: &http::request::Parts) -> Result<Self, crate::Refused> {
        let signal = parts.extensions.get::<crate::Signal>();
        let Some(matched) = parts.extensions.get::<crate::router::MatchedPath>() else {
            return Err(match signal {
                Some(_) => crate::Refused::not_found(),
                None => crate::Refused::misplaced(format!(
                    "Params::of reads the parameters of {:?} from the route the app matched, and this request has none: it was read in a layer outside the app",
                    R::WRITTEN
                )),
            });
        };
        // Without it a lookup is kept with the request, which another app may be handed next, and
        // the route is not known as the app writes it.
        let Some(shared) = signal.and_then(crate::Signal::shared) else {
            return Err(crate::Refused::misplaced(format!(
                "Params::of reads the parameters of {:?} from a request that has its app's Signal, and this one's is gone: an extractor or a middleware took it out or replaced it, or the route's handler runs outside the app's stages",
                R::WRITTEN
            )));
        };
        // As the app writes it: the router matches a route without the text after its parameters.
        let route =
            shared.text_after.iter().copied().find(|route| written_fits(matched.as_str(), route)).unwrap_or(matched.as_str());
        let Some(own) = matched.under(R::WRITTEN, route) else {
            return Err(crate::Refused::misplaced(format!(
                "Params::of reads the parameters of {:?} on the route {route:?}, which is not under it: a caller found by an address is for the routes that start with it",
                R::WRITTEN
            )));
        };
        let path = <R::Path as __private::ReadPath>::from_match(&own).map_err(|_| crate::Refused::not_found())?;
        R::__read(path, "").map(Params).map_err(|error| match error.is_in_path() {
            true => crate::Refused::not_found(),
            false => crate::Refused::misplaced(format!(
                "Params::of reads the path of {:?} and not a query, which it needs: {error}",
                R::WRITTEN
            )),
        })
    }
}

impl<R: FromUrl + ?Sized, S: Send + Sync> crate::extract::FromRequestParts<S> for Params<R>
where
    R::Path: __private::ReadPath,
    R::Params: Send,
{
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = ParamsRejection;
    const URL_ONLY: crate::handler::UrlOnly<Self> = crate::handler::UrlOnly(Some(|matched| {
        let path = <R::Path as __private::ReadPath>::from_match(matched)?;
        R::__read(path, matched.matched().query().unwrap_or_default()).map(Params).map_err(ParamsRejection::query)
    }));

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, ParamsRejection> {
        let path = <R::Path as __private::ReadPath>::read(parts).await?;
        R::__read(path, parts.uri.query().unwrap_or_default()).map(Params).map_err(ParamsRejection::query)
    }
}

/// Why [`Params`] refused a request: a path or query parameter that does not fit its field, a
/// 400 in plain text, as axum's rejections are, which a JSON client gets as Problem Details with the
/// parameter's name and what was expected of it in `fields`. Boxed, so a request that fits moves nothing large.
#[derive(Debug)]
pub struct ParamsRejection(Box<crate::response::Response>);

impl ParamsRejection {
    #[cold]
    fn query(error: crate::form::FormError) -> Self {
        use crate::response::IntoResponse as _;
        let status = http::StatusCode::BAD_REQUEST;
        // A path parameter is said as axum's `Path` said it, a query one as its `Query` did.
        let what = if error.is_in_path() { "Invalid URL" } else { "Failed to deserialize query string" };
        let parameter = error.parameter().cloned();
        let mut res = crate::form::FormRejection::invalid(status, what, error).into_response();
        // For the failure as JSON ([`crate::api::render_json_failure`]).
        if let Some(parameter) = parameter {
            parameter.refuse(&mut res);
        }
        ParamsRejection(Box::new(res))
    }

    /// The route's parameters cannot be read from the request as it now is: the app's fault.
    #[cold]
    fn unreadable(why: String) -> Self {
        use crate::response::IntoResponse as _;
        tracing::error!("corten: {why}");
        let status = http::StatusCode::INTERNAL_SERVER_ERROR;
        ParamsRejection(Box::new(crate::cache::unshared((status, format!("corten: {why}")).into_response())))
    }
}

/// A route's path parameters as `T`, a tuple in the order its path names them, from what the
/// router matched ([`crate::middleware::MatchedPath`]): each percent-decoded, then read as its
/// type (a 400 when it is not one).
pub(crate) fn read_path<T: serde::de::DeserializeOwned>(parts: &http::request::Parts) -> Result<T, ParamsRejection> {
    read_matched_path(parts.extensions.get::<crate::router::MatchedPath>())
}

fn read_matched_path<T: serde::de::DeserializeOwned>(matched: Option<&crate::router::MatchedPath>) -> Result<T, ParamsRejection> {
    crate::router::path_params(matched).map_err(|error| match error {
        crate::router::PathError::Invalid(error) => ParamsRejection::query(error),
        crate::router::PathError::Unreadable(why) => ParamsRejection::unreadable(why),
    })
}

impl crate::response::IntoResponse for ParamsRejection {
    #[inline]
    fn may_share() -> crate::answer::sealed::MayShare {
        crate::answer::sealed::MayShare::NO
    }

    fn into_response(self) -> crate::response::Response {
        *self.0
    }
}

/// A route whose parameters a handler reads back, as [`Params`]. Implemented by
/// `#[derive(Route)]` for a struct with fields. Not a public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no parameters for `Params` to read",
    note = "Params<R> reads the parameters of a #[derive(Route)] struct with fields, each owned or a reference (&'a str, &'a [T], &'a T)"
)]
pub trait FromUrl {
    /// The route itself when it owns its fields, else a struct of them, owned.
    type Params;
    /// Its path parameters, in the order the path names them ([`__private::ReadPath`]).
    type Path;
    /// The names its path and query read, a `#[route(query)]` set's as the set: what a
    /// route-derived MCP tool's body may not also name, checked when the crate compiles. Written by
    /// the derive for a route that names a tool (`#[route(.., tool = "..")]`), empty for another.
    const __URL_KEYS: &'static [__private::Key] = &[];
    /// The fields, from the path's parameters and the query string.
    fn __read(path: Self::Path, query: &str) -> Result<Self::Params, crate::form::FormError>;

    /// Its parameters as an OpenAPI document describes them (`corten::openapi`), and as a
    /// route-derived MCP tool's input takes them: each path parameter, query parameter and set's,
    /// with its field's doc comment. Written by the derive.
    #[inline]
    fn __describe(_: &mut __private::Parameters) {}
}

/// A route's handlers, one per method: `get(show)`, `get(show).post(save)`. What
/// [`crate::Area::route`] and [`crate::Api::route`] take, and what `#[corten::routes]` builds for
/// each route it names. Each handler is checked when the crate compiles, as a routes module checks
/// it: its arguments are extractors a request fills, and its result is an [`Answer`](crate::Answer)
/// (`HtmlResult`, `JsonResult<T>`, `Public<..>` of one, ...), so a handler that hides what it
/// answers does not compile:
///
/// ```compile_fail,E0277
/// use corten::{http::Response, prelude::*};
///
/// async fn rates() -> Response {
///     Response::default()
/// }
/// let _ = get(rates);
/// ```
///
/// and neither does a `Public` answer whose handler may read who is asking:
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{http::HeaderMap, prelude::*};
///
/// async fn rates(headers: HeaderMap) -> Public<&'static str> {
///     let _ = headers.get("x-api-key");
///     Public::new(Duration::from_secs(60), "rates")
/// }
/// let _ = get(rates);
/// ```
///
/// Nor does a router of its own (another app's finished routes), whose handlers were checked for
/// that app, not this route:
///
/// ```compile_fail,E0308
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// let other = App::new(Routes::new()).router();
/// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Admin>(other));
/// ```
///
/// `S` is the state its handlers take (`State<S>`), given with [`Methods::with_state`].
///
/// `K` is what its `get` handler's answer is ([`crate::Answer::Kind`]): [`crate::Patches`] for
/// one that returns `HtmlResult<Patches>`, [`crate::AnyAnswer`] for any other and for handlers with no
/// `get` among them. A route that says `patches`, mounted by hand, takes only the first, so the
/// handler the runtime's read of it reaches answers a patch as its routes module said
/// ([`PatchRoute`]):
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// #[corten::routes]
/// mod url {
///     #[route("/admin/status", get = status, patches)]
///     pub struct Status;
/// }
///
/// #[derive(Id)]
/// struct StatusId;
///
/// async fn status(req: Req) -> HtmlResult<Patches> {
///     req.patch_or(html! { <p id={StatusId}>"Saved"</p> }, || async { status_page(&req) }).await
/// }
///
/// async fn saved(req: Req) -> HtmlResult<Patches> {
///     req.patch_or(html! { <p id={StatusId}>"Saved again"</p> }, || async { status_page(&req) }).await
/// }
///
/// // Without JavaScript, the page the part is in.
/// fn status_page(req: &Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Status"</title><Corten /></head><body><main>"Saved"</main></body></html> })
/// }
///
/// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Status>(get(saved)));
/// # let _ = (app.router(), status);
/// ```
///
/// A `get` handler that may answer the page or a redirect does not compile there (an error when
/// the app is built, as the path checks above are):
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// #[corten::routes]
/// mod url {
///     #[route("/admin/status", get = status, patches)]
///     pub struct Status;
/// }
///
/// #[derive(Id)]
/// struct StatusId;
///
/// async fn status(req: Req) -> HtmlResult<Patches> {
///     let page = || async { req.page(html! { <html><head><title>"Status"</title><Corten /></head><body><main>"Saved"</main></body></html> }) };
///     req.patch_or(html! { <p id={StatusId}>"Saved"</p> }, page).await
/// }
///
/// async fn page(req: Req) -> HtmlResult {
///     req.page(html! { <html><head><title>"Status"</title><Corten /></head><body><main>"Saved"</main></body></html> })
/// }
///
/// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Status>(get(page)));
/// # let _ = (app.router(), status);
/// ```
///
/// It also knows whether one of its handlers is for `GET`, so [`crate::Req::serves`] counts only
/// routes a redirect can land on.
pub struct Methods<S = (), K = crate::AnyAnswer>(
    pub(crate) crate::router::MethodSet<S>,
    pub(crate) bool,
    pub(crate) Option<Companion>,
    pub(crate) std::marker::PhantomData<fn() -> K>,
);

/// A route Corten serves with one an app mounts, at a path made from that route's: an MCP
/// endpoint's protected-resource metadata (`agent::Authorization`). Given the
/// route's path, it answers the companion's path and handlers.
#[derive(Clone)]
pub(crate) struct Companion(pub(crate) std::sync::Arc<dyn Fn(&'static str) -> (String, crate::router::MethodSet) + Send + Sync>);

impl<S: Clone + Send + Sync + 'static, K> Methods<S, K> {
    /// The handlers with the state they take (`State<S>`), for a router without it:
    /// `get(item_json).with_state(source)`.
    pub fn with_state<S2>(self, state: S) -> Methods<S2, K> {
        Methods(self.0.with_state(state), self.1, self.2, std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]`: a route's handlers for two sets of methods, of any kind until
    /// `__patches` says otherwise. Not a public API.
    #[doc(hidden)]
    pub fn __merge<K2>(self, other: Methods<S, K2>) -> Methods<S> {
        Methods(self.0.merge(other.0), self.1 || other.1, self.2.or(other.2), std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]`: `gives(CartCount)`, the layout reads the route's `GET` page
    /// gives itself, so none of them is started for it. Not a public API.
    #[doc(hidden)]
    pub fn __gives(self, gives: &'static [fn() -> std::any::TypeId]) -> Self {
        Methods(self.0.gives(gives), self.1, self.2, std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]` for a route that says `patches`, once it has checked the
    /// route's `get` handler answers one (`__private::patches`). Not a public API.
    #[doc(hidden)]
    pub fn __patches(self) -> Methods<S, crate::Patches> {
        Methods(self.0, self.1, self.2, std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]` for a route that says `data = T`, once it has checked the
    /// route's `get` handler answers a screen of `T` (`__private::screen`), so the route's other
    /// methods (`__merge`) keep its `get`'s kind. Not a public API.
    #[doc(hidden)]
    pub fn __screen<T: ?Sized + 'static>(self) -> Methods<S, crate::answer::Screen<T>> {
        Methods(self.0, self.1, self.2, std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]`: the `post` handler of these methods as the page's post
    /// `name` (`post(name) = ..`), which a post whose `do` names it reaches ([`Action`]). Not a
    /// public API.
    #[doc(hidden)]
    pub fn __named(self, name: &'static str) -> Self {
        Methods(self.0.named(name), self.1, self.2, std::marker::PhantomData)
    }

    /// Used by `#[corten::routes]` for a route that says `without(..)`, once it has checked each of
    /// the route's handlers against those words (`__private::without`): the stages the route
    /// goes without, a bit each ([`crate::stage`]). It checks nothing itself: the handlers' types
    /// are gone from the methods, so a call written by hand has only what startup refuses. Not a
    /// public API.
    #[doc(hidden)]
    pub fn __without(mut self, words: u8) -> Self {
        self.0.words = crate::stage::Words::of(words);
        // Held here too: the check's word is for a form's post, whoever wrote the call.
        assert!(
            !self.0.words.has(crate::stage::Words::SAME_ORIGIN) || self.0.posts_alone(),
            "corten: a route says without(same_origin), which lets a form on any site post to it, so post is its only handler"
        );
        assert!(!self.0.words.has(crate::stage::Words::UNCHECKED_ORIGIN), "corten: unchecked_origin is no word of without(..)");
        self
    }

    /// Used by `#[corten::routes]` for a route that says `unchecked_origin`, once it has checked the
    /// route's handler (`__private::unchecked_origin`): the server behind the route makes the
    /// same-origin check. Like `__without`, it checks nothing of the handler itself, whose type is
    /// gone from the methods: a call written by hand gives any handler, one that answers for itself
    /// too, other sites' writes with the visitor's cookies and credentials. Not a public API.
    #[doc(hidden)]
    pub fn __unchecked_origin(self) -> Self {
        assert!(
            self.0.any_alone() && self.0.words.is_empty(),
            "corten: a route says unchecked_origin, which goes with any = .., the route's only handler, and with no without(..)"
        );
        Methods(self.0.unchecked(), self.1, self.2, std::marker::PhantomData)
    }
}

impl<S: Clone + Send + Sync + 'static> Methods<S> {
    /// Handlers built here by hand, among them one for `GET`.
    #[cfg(test)]
    pub(crate) fn reads(methods: crate::router::MethodSet<S>) -> Self {
        Methods(methods, true, None, std::marker::PhantomData)
    }

    /// Handlers built here by hand, none of them for `GET`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn writes(methods: crate::router::MethodSet<S>) -> Self {
        Methods(methods, false, None, std::marker::PhantomData)
    }
}

/// A route's handlers given by hand at `R` ([`crate::Area::route`], [`crate::Api::route`]) and
/// by `#[corten::routes]` (`Routes::__route`): a route that says `patches` takes only a `get`
/// that answers one (`K`, [`Methods`]), and one that says `data = T` only a `get` that answers
/// a screen of `T` (`K: DataMatches<R::Data>`, which the callers' signatures carry), both
/// checked when the crate compiles. Its routes module checks its own `get` before this, with an
/// error at the handler's name.
#[inline]
pub(crate) fn mounted_with<R: Route + ?Sized, S, K: crate::answer::AnswerKind + __private::DataMatches<R::Data>>(
    _: &Methods<S, K>,
) {
    const {
        assert!(
            !R::PATCHES || K::PATCHES,
            "corten: the route named in mounted_with::<..> below says `patches`, and the handlers it is mounted with have no get that answers a patch (no get, or one that may answer the runtime's read with a page or a redirect): give it a get that returns HtmlResult<Patches> (req.patch_or), as its routes module does"
        )
    };
}

/// The handler for `get` requests to a route, checked when the crate compiles; see [`Methods`],
/// which carries what its answer is ([`crate::Answer::Kind`]).
#[inline]
pub fn get<H, T, S>(handler: H) -> Methods<S, <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Kind>
where
    H: __private::RouteHandler<T, S> + crate::answer::Signature<T>,
    <H as __private::RouteHandler<T, S>>::Handler: crate::handler::Handler<T, S>,
    <H as crate::answer::Signature<T>>::Out: crate::answer::Answer + 'static,
    <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
        crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
    T: 'static,
    S: Clone + Send + Sync + 'static,
{
    Methods(
        crate::router::get(__private::endpoint(
            handler,
            <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<
                <H as crate::answer::Signature<T>>::Args,
            >>::SHARED,
        )),
        true,
        None,
        std::marker::PhantomData,
    )
}

impl<S: Clone + Send + Sync + 'static, K> Methods<S, K> {
    /// This route's handler for `get` requests too, checked as [`get()`] checks it.
    #[inline]
    pub fn get<H, T>(self, handler: H) -> Methods<S, <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Kind>
    where
        H: __private::RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as __private::RouteHandler<T, S>>::Handler: crate::handler::Handler<T, S>,
        <H as crate::answer::Signature<T>>::Out: crate::answer::Answer + 'static,
        <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
            crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
        T: 'static,
    {
        Methods(
            self.0.get(__private::endpoint(
                handler,
                <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<
                    <H as crate::answer::Signature<T>>::Args,
                >>::SHARED,
            )),
            true,
            self.2,
            std::marker::PhantomData,
        )
    }
}

// Every method but `get`, whose handler's answer is no route's `Kind`.
macro_rules! methods {
    ($($method:ident),*) => {
        $(
            #[doc = concat!("The handler for `", stringify!($method), "` requests to a route, checked when the crate compiles; see [`Methods`].")]
            #[inline]
            pub fn $method<H, T, S>(handler: H) -> Methods<S>
            where
                H: __private::RouteHandler<T, S> + crate::answer::Signature<T>,
                <H as __private::RouteHandler<T, S>>::Handler: crate::handler::Handler<T, S>,
                <H as crate::answer::Signature<T>>::Out: crate::answer::Answer + 'static,
                <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
                    crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
                T: 'static,
                S: Clone + Send + Sync + 'static,
            {
                Methods(crate::router::$method(__private::endpoint(handler, <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>>::SHARED)), false, None, std::marker::PhantomData)
            }
        )*

        impl<S: Clone + Send + Sync + 'static, K> Methods<S, K> {
            $(
                #[doc = concat!("This route's handler for `", stringify!($method), "` requests too, checked as [`", stringify!($method), "()`] checks it.")]
                #[inline]
                pub fn $method<H, T>(self, handler: H) -> Self
                where
                    H: __private::RouteHandler<T, S> + crate::answer::Signature<T>,
                    <H as __private::RouteHandler<T, S>>::Handler: crate::handler::Handler<T, S>,
                    <H as crate::answer::Signature<T>>::Out: crate::answer::Answer + 'static,
                    <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
                        crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
                    T: 'static,
                {
                    Methods(self.0.$method(__private::endpoint(handler, <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>>::SHARED)), self.1, self.2, std::marker::PhantomData)
                }
            )*
        }
    };
}
methods!(post, put, delete, patch, head, options, trace);

/// The app's routes, each at its path with its handlers: what [`crate::App::new`] takes, made by a
/// `#[corten::routes]` module's `router()`. An app whose every route is under
/// [`crate::App::api`] or [`crate::App::area`] starts from `Routes::new()`, which has none.
///
/// It is the only thing `App::new` takes, so no route reaches the app without its handler checked:
/// not another app's finished router, for one.
///
/// ```compile_fail,E0308
/// use corten::prelude::*;
///
/// let other = App::new(Routes::new()).router();
/// let app = App::new(other);
/// ```
#[derive(Default)]
pub struct Routes(pub(crate) crate::router::Table, pub(crate) Vec<(&'static str, bool)>, pub(crate) UnstagedRoutes);

/// The routes that say `unstaged`, which `App` serves outside its stages: each one's path as
/// written, the path it is routed at, its handlers, which `App::router` routes through the
/// route's [`Lane`], and the prefix of the area or API whose module declares it (none for the app's).
/// The app's, its areas' and its APIs' are gathered here.
/// Beside them, the routes that say `without(..)`, which the stages serve with the stages they
/// keep, held at startup to the same limits (docs/router-layers.md, guarantee 9): each one's path
/// as written, the module that declares it and its words.
#[derive(Default)]
pub(crate) struct UnstagedRoutes(pub(crate) Vec<UnstagedRoute>, pub(crate) Vec<NamedRoute>);

pub(crate) struct UnstagedRoute {
    pub(crate) written: &'static str,
    pub(crate) path: &'static str,
    pub(crate) methods: crate::router::MethodSet,
    pub(crate) declared_in: Option<&'static str>,
}

/// A route that says `without(..)` or `unchecked_origin`: where it is written and declared, and what
/// it goes without.
pub(crate) struct NamedRoute {
    pub(crate) written: &'static str,
    pub(crate) declared_in: Option<&'static str>,
    pub(crate) words: crate::stage::Words,
}

impl NamedRoute {
    /// How it says so, for a refusal at startup.
    pub(crate) fn says(&self) -> String {
        format!("says {}", self.words.written())
    }

    /// It says `unchecked_origin`: a relay, which leaves every path of another scope to that scope
    /// as it answers ([`crate::app::Scopes::yields`]), so it may be written to match some.
    pub(crate) fn relays(&self) -> bool {
        self.words.has(crate::stage::Words::UNCHECKED_ORIGIN)
    }
}

impl UnstagedRoutes {
    pub(crate) fn add<R: Route + ?Sized>(&mut self, methods: __private::UnstagedMethods, declared_in: Option<&'static str>) {
        written_checked::<R>();
        self.0.push(UnstagedRoute { written: R::WRITTEN, path: R::PATH, methods: methods.0, declared_in });
    }

    /// `methods` at `R`, declared in the module of `declared_in` (the app's for none), when they
    /// name words.
    pub(crate) fn named<R: Route + ?Sized, S>(
        &mut self,
        methods: &crate::router::MethodSet<S>,
        declared_in: Option<&'static str>,
    ) {
        if !methods.words.is_empty() {
            self.1.push(NamedRoute { written: R::WRITTEN, declared_in, words: methods.words });
        }
    }

    /// Both lists of `other` after this one's.
    pub(crate) fn append(&mut self, other: &mut UnstagedRoutes) {
        self.0.append(&mut other.0);
        self.1.append(&mut other.1);
    }

    /// Each one's path as written.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.iter().map(|route| route.written)
    }

    /// Each route that says `without(..)` or `unchecked_origin`.
    pub(crate) fn named_routes(&self) -> impl Iterator<Item = &NamedRoute> {
        self.1.iter()
    }
}

impl Routes {
    /// No routes.
    pub fn new() -> Self {
        Routes::default()
    }

    /// Used by `#[corten::routes]`: `R`'s handlers at its path. Not a public API.
    #[doc(hidden)]
    pub fn __route<R: Route>(
        self,
        methods: Methods<(), impl crate::answer::AnswerKind + __private::DataMatches<R::Data>>,
    ) -> Self {
        mounted_with::<R, _, _>(&methods);
        let mut paths = self.1;
        paths.push((R::WRITTEN, methods.1));
        let mut held = self.2;
        held.named::<R, _>(&methods.0, None);
        Routes(written::<R, ()>(self.0, methods.0), paths, held)
    }

    /// Used by `#[corten::routes]`: `R`'s handlers at its path, a route that says `unstaged`,
    /// which `App` serves outside its stages. It is not a page (`Req::serves`): no stage gives its
    /// answer the app's layout. Its handlers are [`__private::UnstagedMethods`], which only the
    /// `__unstaged_route`s take, so the checks a `Methods` carries are not skipped anywhere else.
    /// Not a public API.
    #[doc(hidden)]
    pub fn __unstaged_route<R: Route>(mut self, methods: __private::UnstagedMethods) -> Self {
        self.1.push((R::WRITTEN, false));
        self.2.add::<R>(methods, None);
        self
    }
}

/// Whether `written` is `path` with text after some of its `{name}` parameters (in their segment),
/// as `#[derive(Route)]` writes the two. Text that is `.` or `..` does not fit: with a value of
/// dots, or none, the segment is one a browser resolves away (docs/design.md#limit-path-values).
const fn written_fits(path: &str, written: &str) -> bool {
    const fn dots(w: &[u8], from: usize, to: usize) -> bool {
        (to == from + 1 && w[from] == b'.') || (to == from + 2 && w[from] == b'.' && w[from + 1] == b'.')
    }
    let (p, w) = (path.as_bytes(), written.as_bytes());
    let (mut i, mut j) = (0, 0);
    // Just past a `{name}` (not a `{*rest}`, which nothing follows), and inside a `{*..}`.
    let (mut closed, mut rest) = (false, false);
    while i < p.len() {
        if j >= w.len() {
            return false;
        }
        if closed && p[i] == b'/' && w[j] != b'/' {
            // Text after a parameter, up to the segment's end.
            let from = j;
            while j < w.len() && w[j] != b'/' {
                if !plain(w[j]) {
                    return false;
                }
                j += 1;
            }
            if dots(w, from, j) {
                return false;
            }
            closed = false;
            continue;
        }
        if p[i] != w[j] {
            return false;
        }
        if p[i] == b'*' && i > 0 && p[i - 1] == b'{' {
            rest = true;
        }
        closed = p[i] == b'}' && !rest;
        if p[i] == b'}' {
            rest = false;
        }
        i += 1;
        j += 1;
    }
    // Text after the last parameter, to the end.
    let from = j;
    while closed && j < w.len() {
        if !plain(w[j]) {
            return false;
        }
        j += 1;
    }
    j == w.len() && !dots(w, from, j)
}

/// Whether routes written `a` and `b` are one path to the router but not the same route: each
/// segment the same text or the same kind of parameter (`{name}`, `{*rest}`, whatever its name),
/// and the text after some parameter different (`/feeds/{name}.rss` and `/feeds/{id}.atom`).
/// Compares in place, with nothing allocated.
pub(crate) fn clash(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (a.split('/'), b.split('/'));
    let mut differ = false;
    loop {
        match (a.next(), b.next()) {
            (None, None) => return differ,
            (Some(x), Some(y)) => match (x.strip_prefix('{'), y.strip_prefix('{')) {
                (Some(x), Some(y)) => {
                    if x.starts_with('*') != y.starts_with('*') {
                        return false;
                    }
                    differ |= text_after(x) != text_after(y);
                }
                (None, None) if x == y => {}
                _ => return false,
            },
            _ => return false,
        }
    }
}

/// The text after a parameter's `}` in its segment (`.xml` for `page}.xml`).
fn text_after(segment: &str) -> &str {
    segment.find('}').map_or("", |n| &segment[n + 1..])
}

/// Two routes of the app (in any module, area or API) that differ only in the text after a
/// parameter, which the router matches as one path: a startup panic naming both, since only one could
/// be reached (a `#[corten::routes]` module already refuses them when it compiles). Routes that
/// differ only in their parameters' names are left to the router, which refuses them itself. So
/// is a route with text beside a catch-all where it has its parameter, which the router would refuse
/// naming the path without the text. Only a route with text after a parameter can clash, so each
/// of those is compared with the others, and an app with none compares nothing.
pub(crate) fn assert_no_clash(written: &[&str]) {
    for (i, a) in written.iter().enumerate().filter(|(_, a)| has_text_after(a)) {
        for other in written[..i].iter().chain(&written[i + 1..]) {
            check(other, a);
        }
    }
}

/// Refuses `a` beside `b`, one of them having text after a parameter: the two differ only in that text,
/// or one has a parameter where the other has its catch-all (`/{name}.txt` and `/{*page}`), which
/// the router would refuse naming `/{name}`.
fn check(a: &str, b: &str) {
    if clash(a, b) {
        refuse(a, b);
    }
    if (a.contains("{*") || b.contains("{*")) && (beside_catch_all(a, b) || beside_catch_all(b, a)) {
        panic!(
            "corten: the routes {a:?} and {b:?} have a parameter where the other has its catch-all, which the router cannot hold together: give the parameter's route a segment of its own"
        )
    }
}

/// Whether `path` has a parameter where `other` has its catch-all, after segments the router
/// matches alike (the same text, or a parameter in each, with or without text after it).
pub(crate) fn beside_catch_all(path: &str, other: &str) -> bool {
    let param = |s: &str| s.starts_with('{');
    let mut ours = path.split('/');
    for theirs in other.split('/') {
        let Some(mine) = ours.next() else { return false };
        if theirs.starts_with("{*") {
            return param(mine) && !mine.starts_with("{*");
        }
        if !(mine == theirs || param(mine) && param(theirs)) {
            return false;
        }
    }
    false
}

/// [`assert_no_clash`] for one route `new`, as an area or an API adds it: against every earlier
/// route when `new` has text after a parameter, else against the earlier ones that have
/// (`with_text`).
pub(crate) fn assert_no_clash_with(earlier: &[&str], with_text: &[&str], new: &str) {
    let against = if has_text_after(new) { earlier } else { with_text };
    for other in against {
        check(other, new);
    }
}

/// Whether a route written `written` has text after one of its parameters.
pub(crate) fn has_text_after(written: &str) -> bool {
    written.split('/').any(|segment| segment.starts_with('{') && !text_after(segment).is_empty())
}

fn refuse(a: &str, b: &str) -> ! {
    panic!(
        "corten: the routes {a:?} and {b:?} differ only in the text after a parameter, which the router does not tell apart: give one a segment of its own"
    )
}

/// `methods` at `R`'s path in `table`: when a parameter of it is followed by text (`{page}.xml`),
/// a request whose segment does not end in that text is a 404 before a handler runs, whatever its
/// method. The route still takes every path of its shape from the router, so another route (a
/// `/{*page}` catch-all) does not answer `/sitemap/about` either, and the 404 has the route's
/// [`crate::middleware::MatchedPath`].
///
/// A `WRITTEN` path that is not `PATH` with text after some parameters does not build:
///
/// ```compile_fail,E0080
/// # use corten::prelude::*;
/// #[derive(Route)]
/// #[route("/feeds")]
/// struct Feeds;
///
/// struct Feed;
/// impl corten::Route for Feed {
///     type Data = corten::route::NoData;
///     const PATH: &'static str = "/feeds/{name}";
///     const WRITTEN: &'static str = "/feeds/{name}.x/extra";
///     fn write_href(&self, out: &mut String, _: bool) {
///         out.push_str("/feeds/a.x/extra");
///     }
/// }
///
/// let app = App::new(Routes::new()).area::<Feeds>(|feeds| feeds.route::<Feed>(get(|| async { "feed" })));
/// # let _ = app.router();
/// ```
///
/// Nor does text after a parameter that is `.` or `..`, which with a value of dots, or none, is a
/// segment a browser resolves away (docs/design.md#limit-path-values):
///
/// ```compile_fail,E0080
/// # use corten::prelude::*;
/// #[derive(Route)]
/// #[route("/feeds")]
/// struct Feeds;
///
/// struct Feed;
/// impl corten::Route for Feed {
///     type Data = corten::route::NoData;
///     const PATH: &'static str = "/feeds/{name}";
///     const WRITTEN: &'static str = "/feeds/{name}.";
///     fn write_href(&self, out: &mut String, _: bool) {
///         out.push_str("/feeds/a.");
///     }
/// }
///
/// let app = App::new(Routes::new()).area::<Feeds>(|feeds| feeds.route::<Feed>(get(|| async { "feed" })));
/// # let _ = app.router();
/// ```
///
/// (with `WRITTEN` `"/feeds/{name}.x"` it builds:)
///
/// ```
/// # use corten::prelude::*;
/// #[derive(Route)]
/// #[route("/feeds")]
/// struct Feeds;
///
/// struct Feed;
/// impl corten::Route for Feed {
///     type Data = corten::route::NoData;
///     const PATH: &'static str = "/feeds/{name}";
///     const WRITTEN: &'static str = "/feeds/{name}.x";
///     fn write_href(&self, out: &mut String, _: bool) {
///         out.push_str("/feeds/a.x");
///     }
/// }
///
/// let app = App::new(Routes::new()).area::<Feeds>(|feeds| feeds.route::<Feed>(get(|| async { "feed" })));
/// # let _ = app.router();
/// ```
pub(crate) fn written<R: Route + ?Sized, S: Clone + Send + Sync + 'static>(
    table: crate::router::Table<S>,
    methods: crate::router::MethodSet<S>,
) -> crate::router::Table<S> {
    written_checked::<R>();
    table.written(R::PATH, R::WRITTEN, methods)
}

/// Holds `R`'s written path to its routed one, when the app compiles.
fn written_checked<R: Route + ?Sized>() {
    const {
        assert!(
            written_fits(R::PATH, R::WRITTEN),
            "corten: a route's WRITTEN path is its PATH with text after some parameters (`/sitemap/{{page}}.xml` for `/sitemap/{{page}}`)"
        )
    };
}

/// What a route that says `unstaged` goes through in place of the app's stages, which
/// `App::router` gives it: the router's own `404` for a segment without the text it writes after
/// a parameter, its `405`, and its handler's answer all meet it. The host check every request
/// meets comes first (a name the app does not answer to gets a `421`, a request HTTP does not
/// allow a `400`, and nothing else runs). Every
/// answer then gets `X-Content-Type-Options: nosniff`, so a browser takes it only as the type it
/// says (a page of the app's cannot load it as a script, since `script-src 'self'` trusts every
/// URL of the app's), and a `Content-Security-Policy: sandbox` of its own beside any policy the
/// handler set, since a browser enforces each: whatever its type, a document it sends (an uploaded
/// SVG) runs no script on the app's origin. Neither reads the answer's type or policy, so none fools
/// them; an unstaged route is for data, and an answer whose script must run is not one. An answer
/// that sets a cookie is `private, no-cache` (`private, no-store` when it says `no-store`), with no CDN's own
/// caching header, so no shared cache hands one visitor's cookie to another, and is marked as that
/// visitor's, as a staged one is, for an app that relays it inline. A handler that panics
/// is logged with the route's path and answered `500`, as a staged one is, rather than dropping
/// the connection. A handler whose answer may be `Public` is watched for a form's new submit key
/// ([`Watched`]), and an answer whose handler drew one is shared with no cache either. In an app
/// whose policy says [`crate::security::Policy::hsts`] (`HSTS`, fixed when the app is built, so a
/// lane without it tests nothing), every answer the router makes at its path, the host check's
/// refusal, the router's `404`, `405` and `501` and a panic's `500` included, carries
/// `Strict-Transport-Security`, as a staged answer does. Under an API's
/// prefix a failure after the host check is the API's JSON, as every failure there is. It wraps
/// the handler's boxed future in one box of its own ([`laned`]); only a failure under an API boxes
/// the JSON it writes.
pub(crate) struct Lane<const HSTS: bool> {
    pub(crate) hosts: crate::security::HostCheck,
    /// Under an API's prefix: how the API writes a failure, and whether the app runs under
    /// `corten dev`, where a 5xx's detail is shown.
    pub(crate) json: Option<(Option<crate::api::ErrorShape>, bool)>,
    /// The route's path as written, for the log of a panic.
    pub(crate) written: &'static str,
    /// Under `HSTS`, where Corten's own connection writes the app's answers with nothing between
    /// (no layer, no access log, not `corten dev`): [`HSTS_LINES`] as one block of the router's
    /// (`crate::security::WirePolicies::lines`), which a plain answer takes in place of inserting
    /// them ([`wired`]). `None` otherwise.
    pub(crate) wire: Option<crate::security::PolicyIndex>,
}

/// The lines [`unstaged_headers`] gives an answer in a lane under `hsts` that brings none of them,
/// in its order. A second copy of its values, kept equal by
/// `an_unstaged_lane_s_lines_are_identical_with_and_without_deferral` (`tests/unstaged.rs`).
pub(crate) const HSTS_LINES: [(http::HeaderName, http::HeaderValue); 3] = [
    (http::header::X_CONTENT_TYPE_OPTIONS, http::HeaderValue::from_static("nosniff")),
    (http::header::CONTENT_SECURITY_POLICY, http::HeaderValue::from_static("sandbox")),
    (http::header::STRICT_TRANSPORT_SECURITY, crate::security::HSTS),
];

/// The lane of the unstaged route written `written`: `floor`, the stack that keeps no layer
/// (`crate::app::Floor`), as the router runs it. One that adds `Strict-Transport-Security` when
/// the floor says `hsts` (the app's policy says [`crate::security::Policy::hsts`]), and one that
/// has no step for it when not. The floor's block is the lane's ([`Lane::wire`]), read only under
/// `hsts`.
pub(crate) fn lane(floor: crate::app::Floor, written: &'static str) -> std::sync::Arc<dyn crate::router::Stages> {
    let crate::app::Floor { hosts, json, hsts, block } = floor;
    if hsts {
        std::sync::Arc::new(Lane::<true> { hosts, json, written, wire: block })
    } else {
        std::sync::Arc::new(Lane::<false> { hosts, json, written, wire: None })
    }
}

impl<const HSTS: bool> crate::router::Stages for Lane<HSTS> {
    #[inline]
    fn run(self: std::sync::Arc<Self>, req: crate::http::Request, route: &crate::router::Route) -> crate::router::Answering {
        if let Some(mut res) = self.hosts.asked(&req).refusal() {
            res.headers_mut().insert(http::header::CACHE_CONTROL, crate::cache::PRIVATE);
            return Box::pin(std::future::ready(unstaged_headers::<HSTS>(res, true)));
        }
        if HSTS {
            // Only a `GET`'s answer reaches the writer with the body the block rides on: the
            // router empties a `HEAD`'s (`crate::router::Fix`), the other read a route here answers.
            if let Some(wire) = self.wire.filter(|_| *req.method() == http::Method::GET) {
                return Box::pin(laned(self, route.call(req), wire));
            }
        }
        // Its answer, unlike a `GET`'s whole one, may be joined to one a cache holds.
        if *req.method() == http::Method::HEAD {
            return Box::pin(laned(self, route.call(req), OfHead));
        }
        Box::pin(laned(self, route.call(req), ()))
    }
}

/// How [`laned`] gives an answer the lane's lines: inserted by [`unstaged_headers`] (`()`), or as
/// the lane's block where the answer can take it ([`wired`], the block's index). A type, not a
/// value read for each answer, so a lane that never writes the block (every lane without `hsts`)
/// has the future it had before there was one: a step or a field in `laned` cost the kit's
/// `unstaged` and `pipeline` cases 26 to 29 instructions a request (counted).
trait LaneLines: Send + 'static {
    fn give<const HSTS: bool>(self, res: crate::response::Response) -> crate::response::Response;
}

impl LaneLines for () {
    #[inline]
    fn give<const HSTS: bool>(self, res: crate::response::Response) -> crate::response::Response {
        unstaged_headers::<HSTS>(res, true)
    }
}

/// The lines of `()`, for the answer to a `HEAD`.
struct OfHead;

impl LaneLines for OfHead {
    #[inline]
    fn give<const HSTS: bool>(self, res: crate::response::Response) -> crate::response::Response {
        unstaged_headers::<HSTS>(res, false)
    }
}

impl LaneLines for crate::security::PolicyIndex {
    #[inline]
    fn give<const HSTS: bool>(self, res: crate::response::Response) -> crate::response::Response {
        wired::<HSTS>(res, self)
    }
}

/// `answering` in `lane`: its answer with the lane's lines as `lines` gives them ([`LaneLines`]),
/// or a `500` when the handler panics, and under an API's prefix a failure as the API's JSON.
async fn laned<F, L: LaneLines, const HSTS: bool>(
    lane: std::sync::Arc<Lane<HSTS>>,
    answering: F,
    lines: L,
) -> crate::response::Response
where
    F: std::future::Future<Output = crate::response::Response>,
{
    use std::{panic::AssertUnwindSafe, task::Poll};
    let mut answering = std::pin::pin!(answering);
    let polled = std::future::poll_fn(|cx| match std::panic::catch_unwind(AssertUnwindSafe(|| answering.as_mut().poll(cx))) {
        Ok(Poll::Pending) => Poll::Pending,
        Ok(Poll::Ready(res)) => Poll::Ready(Some(res)),
        Err(panic) => {
            let message = crate::task::panic_message(&*panic);
            tracing::error!("corten: {} (unstaged) panicked: {message}", lane.written);
            Poll::Ready(None)
        }
    })
    .await;
    let res = polled.unwrap_or_else(|| {
        crate::cache::unshared(crate::response::IntoResponse::into_response((
            http::StatusCode::INTERNAL_SERVER_ERROR,
            "Internal Server Error",
        )))
    });
    let res = lines.give::<HSTS>(res);
    match &lane.json {
        Some((shape, dev)) if res.status().is_client_error() || res.status().is_server_error() => {
            crate::api::json_failure(res, *dev, shape.as_ref())
        }
        _ => res,
    }
}

/// `res` with the lane's lines ([`HSTS_LINES`]) as `wire`, the block Corten's own connection
/// writes right after the answer's `Content-Type`, when `res` is a `200` that brings at most that
/// `Content-Type`, is not kept out of every cache, and has a whole body the block can ride on.
/// Those are the answers whose bytes, in their order, are then the ones [`unstaged_headers`]
/// gives, as the stages decide for their own block (`crate::security::Applied::ready`). Any other
/// answer is given the lines by [`unstaged_headers`].
fn wired<const HSTS: bool>(mut res: crate::response::Response, wire: crate::security::PolicyIndex) -> crate::response::Response {
    let headers = res.headers();
    let plain = res.status() == http::StatusCode::OK
        && (headers.is_empty() || headers.len() == 1 && headers.contains_key(http::header::CONTENT_TYPE))
        && !crate::cache::Typed::is_no_store(&res);
    if plain && res.body_mut().defer_policy(wire) {
        #[cfg(any(debug_assertions, test))]
        res.extensions_mut().insert(crate::security::PolicyOwed(wire));
        return res;
    }
    unstaged_headers::<HSTS>(res, true)
}

/// `res` with `nosniff`, `sandbox`, `Strict-Transport-Security` in a lane whose app says
/// [`crate::security::Policy::hsts`] (`HSTS`), and no shared caching when it sets a cookie or is a
/// [`crate::NoStore`] answer (a relayed upstream's caching headers included). One that sets a
/// cookie is marked [`crate::cache::Personal`] too, as a staged answer that sets one is: a staged
/// middleware of another Corten app that relays it inline and takes the cookie off still settles it
/// as one visitor's. Where a cache could join the answer to one it gives everyone
/// ([`crate::cache::joins_shared`], which `whole` is for) it loses the cookie, and a `304` or a
/// `HEAD`'s `200` then goes out as everyone's does.
pub(crate) fn unstaged_headers<const HSTS: bool>(mut res: crate::response::Response, whole: bool) -> crate::response::Response {
    use http::header;
    use http::HeaderValue;
    let kept_out = crate::cache::Typed::is_no_store(&res);
    let mut cookie = res.headers().contains_key(header::SET_COOKIE);
    if cookie && crate::cache::joins_shared(&res, whole, true) {
        cookie = crate::cache::drop_joined_cookies(&mut res);
    }
    let headers = res.headers_mut();
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.append(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox"));
    // A const, so a lane without it has no step for it: a flag read for each answer, or a step in
    // `laned` itself, cost the kit's `unstaged` cases, which set no `hsts`, instructions on every
    // request (counted in https://github.com/corten-run/corten/pull/3219).
    if HSTS {
        headers.insert(header::STRICT_TRANSPORT_SECURITY, crate::security::HSTS);
    }
    if kept_out || cookie {
        unshared(headers, kept_out);
    }
    if cookie {
        res.extensions_mut().insert(crate::cache::Personal);
    }
    res
}

/// `headers` of an answer no shared cache may keep: `Cache-Control: private, no-cache`, or
/// `private, no-store` when it names `no-store` or is kept out of every cache (`no_store`, a
/// [`crate::NoStore`] answer whatever its header says), and none of the caching headers a CDN
/// reads first.
fn unshared(headers: &mut http::HeaderMap, no_store: bool) {
    use http::header;
    crate::cache::restrict_private(headers, no_store);
    // A CDN reads its own before `Cache-Control`: any `*cache-control`, as a [`crate::Public`]
    // answer may not set, and the others Corten names ([`crate::cache::CDN_CACHING`]).
    let cdn: Vec<header::HeaderName> = headers
        .keys()
        .filter(|name| {
            let name = name.as_str();
            (name.ends_with("cache-control") && name != "cache-control") || crate::cache::CDN_CACHING.contains(&name)
        })
        .cloned()
        .collect();
    for name in cdn {
        headers.remove(name);
    }
}

/// An unstaged route's handler whose answer may be `Public` (`IntoResponse::may_share`: a
/// `Public` answer, or a type of the app's own, which may hold one), watched for a form's new
/// submit key in its polls as a staged one is
/// (`answer::Made`). No stage settles an unstaged answer's caching, so one whose handler drew a
/// key is made private here: `private, no-cache` (`private, no-store` where it names `no-store`),
/// with no caching header a CDN reads first and no tag. Chosen by the answer's type when the route is made,
/// so the handler of any other unstaged route is the one it was, with nothing around it.
#[derive(Clone)]
pub(crate) struct Watched<H>(pub(crate) H);

impl<H: crate::handler::Handler<T, S>, T, S> crate::handler::Handler<T, S> for Watched<H> {
    type Output = crate::response::Response;

    const FILLED_BY_CORTEN: bool = H::FILLED_BY_CORTEN;

    #[inline]
    fn call(
        self,
        req: crate::handler::Request,
        state: S,
    ) -> impl std::future::Future<Output = crate::response::Response> + Send + 'static {
        WatchedAnswer { made: self.0.call(req, state), watch: crate::form::KeyWatch::default() }
    }
}

pin_project_lite::pin_project! {
    /// [`Watched`]'s answer as its handler makes it.
    struct WatchedAnswer<F> {
        #[pin]
        made: F,
        watch: crate::form::KeyWatch,
    }
}

impl<F: std::future::Future<Output = crate::response::Response>> std::future::Future for WatchedAnswer<F> {
    type Output = crate::response::Response;

    #[inline]
    fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let this = self.project();
        let mut polled = this.watch.poll(this.made, cx);
        if let std::task::Poll::Ready(res) = &mut polled {
            if this.watch.drew() {
                drew_key(res);
            }
        }
        polled
    }
}

/// An unstaged answer whose handler drew a form's new submit key, made the browser's alone, with
/// no tag it was given (`crate::cache::drop_keyed_reuse`), and marked so
/// ([`crate::cache::Unrepeatable`]), as a staged one is, for an app that relays it inline: that
/// app's stages keep it from shared caches whatever its middleware writes on it, as they do one
/// that sets a cookie.
#[cold]
#[inline(never)]
pub(crate) fn drew_key(res: &mut crate::response::Response) {
    let headers = res.headers_mut();
    unshared(headers, false);
    crate::cache::drop_keyed_reuse(headers);
    crate::cache::unrepeatable(res);
}

/// The crate's tests build routes by hand, to test what `App` does with any response.
#[cfg(test)]
impl From<crate::router::Table> for Routes {
    fn from(table: crate::router::Table) -> Self {
        Routes(table, Vec::new(), UnstagedRoutes::default())
    }
}

/// Used by the code `#[derive(Route)]` generates. Not a public API.
#[doc(hidden)]
pub mod __private {
    use std::{
        borrow::Cow,
        fmt::{self, Display, Write as _},
    };

    use crate::handler::Handler;

    use super::{Encode, Methods, DOTLESS, REST, SEGMENT};

    // `#[corten::routes]` names each handler through one of these, so a handler that cannot serve
    // the route is an error that says why, at the handler's name in `#[route(..)]`: its arguments
    // a request cannot fill, a result that is not an `Answer`, an input a `Public` answer may not
    // read, a module's `caller = ..` it does not take (`R`, `()` for none), the route's own
    // `Params` when its path has a parameter (`P`, `()` for none), or rows other than the ones the
    // route names (`D`: `rows = Level` on its `get`, `NotAFeed` otherwise).
    // `super::get` and the others are the same check without a caller.
    macro_rules! methods {
        ($($method:ident),*) => {
            $(
                #[inline]
                pub fn $method<H, T, S, R, I, P, J, D>(handler: H) -> Methods<S>
                where
                    H: RouteHandler<T, S> + crate::answer::Signature<T>,
                    <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
                    <H as crate::answer::Signature<T>>::Out: crate::answer::Answer + 'static,
                    <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Rows: RowsAre<D>,
                    <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
                        crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
                    <H as crate::answer::Signature<T>>::Args: crate::answer::Holds<R, I> + crate::answer::Holds<P, J>,
                    T: 'static,
                    S: Clone + Send + Sync + 'static,
                {
                    Methods(crate::router::$method(endpoint(handler, <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>>::SHARED)), matches!(stringify!($method), "get" | "any"), None, std::marker::PhantomData)
                }
            )*

        };
    }
    // `any`: every method, those the app never names included (a relay to another server).
    methods!(get, post, put, delete, patch, head, options, trace, any);

    // A route that says `no_store`: the same checks, made against the answer as `NoStore<..>`
    // makes it (so a `Public` one does not compile), and the handler's answer wrapped so. The
    // handler stays the user's own, so an error about it reads as it would on any route.
    macro_rules! no_store_methods {
        ($($name:ident => $method:ident),*) => {
            $(
                #[inline]
                pub fn $name<H, T, S, R, I, P, J, D>(handler: H) -> Methods<S>
                where
                    H: RouteHandler<T, S> + crate::answer::Signature<T>,
                    <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
                    crate::NoStore<<H as crate::answer::Signature<T>>::Out>: crate::answer::Answer + 'static,
                    <crate::NoStore<<H as crate::answer::Signature<T>>::Out> as crate::answer::Answer>::Rows: RowsAre<D>,
                    <crate::NoStore<<H as crate::answer::Signature<T>>::Out> as crate::answer::Answer>::Inputs:
                        crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
                    <H as crate::answer::Signature<T>>::Args: crate::answer::Holds<R, I> + crate::answer::Holds<P, J>,
                    T: 'static,
                    S: Clone + Send + Sync + 'static,
                {
                    let endpoint: crate::answer::Endpoint<_, crate::NoStore<<H as crate::answer::Signature<T>>::Out>> = crate::answer::Endpoint {
                        handler: super::NoStoreHandler(handler.into_handler()),
                        answer: std::marker::PhantomData,
                        // Never `Public`: the bound above refuses it.
                        shared: false,
                        keyed: false,
                    };
                    Methods(crate::router::$method(endpoint), matches!(stringify!($method), "get" | "any"), None, std::marker::PhantomData)
                }
            )*
        };
    }
    no_store_methods!(
        no_store_get => get,
        no_store_post => post,
        no_store_put => put,
        no_store_delete => delete,
        no_store_patch => patch,
        no_store_head => head,
        no_store_options => options,
        no_store_trace => trace,
        no_store_any => any
    );

    // A route that says `unstaged`: no stage runs, so the handler takes only what the request
    // itself carries (`crate::answer::Unstaged`), and what it answers is sent as it is, a raw
    // `Response` too, with what the route's lane (`super::Lane`) does in place of the stages. Its
    // route's `Params` (`P`) is still required, as on any route.

    /// An unstaged route's handlers: only the `__unstaged_route`s of `Routes`, `Area` and `Api`
    /// take them, so a handler checked for its arguments alone cannot reach `Area::route` or
    /// `Api::route`, which take `Methods`. The app routes them through the route's lane
    /// in place of its stages.
    pub struct UnstagedMethods<S = ()>(pub(crate) crate::router::MethodSet<S>);

    impl<S: Clone + Send + Sync + 'static> UnstagedMethods<S> {
        /// The handlers with the state they take, as [`Methods::with_state`].
        pub fn with_state<S2: 'static>(self, state: S) -> UnstagedMethods<S2> {
            UnstagedMethods(self.0.with_state(state))
        }
    }

    /// An unstaged route's `get`, its only method. A handler whose answer may be `Public` is
    /// watched for a form's new submit key; any other is routed as it is.
    #[inline]
    pub fn unstaged_get<H, T, S, P, J>(handler: H) -> UnstagedMethods<S>
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Args: crate::answer::AllUnstaged + crate::answer::Holds<P, J>,
        <H as crate::answer::Signature<T>>::Out: crate::response::IntoResponse,
        T: 'static,
        S: Clone + Send + Sync + 'static,
    {
        let handler = handler.into_handler();
        // Known from the answer's type, folded in a release build.
        if <<H as crate::answer::Signature<T>>::Out as crate::response::IntoResponse>::may_share().0 {
            UnstagedMethods(crate::router::get(super::Watched(handler)))
        } else if <<H as crate::answer::Signature<T>>::Out as crate::response::IntoResponse>::uses_compact_headers() {
            UnstagedMethods(crate::router::get(crate::handler::Unstaged(handler)))
        } else {
            UnstagedMethods(crate::router::get(handler))
        }
    }

    /// A handler's rows (`Self`, [`crate::answer::Answer::Rows`]) are the ones its route names
    /// (`D`).
    #[diagnostic::on_unimplemented(
        message = "the route's rows are {D}, and this handler answers with rows {Self}",
        label = "this handler's rows",
        note = "a route whose get serves a feed names its rows, #[route(\"/feed/levels\", get = levels, rows = Level)] for a handler that returns FeedResponse<Level>; a route that serves no feed (NotAFeed) names none"
    )]
    pub trait RowsAre<D> {}
    impl<T> RowsAre<T> for T {}

    /// A route whose `get` serves a feed of `Row`s (`rows = Level`): what a script's
    /// `FeedUrl<Level>` parameter takes.
    #[diagnostic::on_unimplemented(
        message = "{Self} is not the URL of a feed of {Row} rows",
        label = "the handler's JSDoc says FeedUrl<{Row}>, and this route names other rows or none",
        note = "a feed's route names its rows, #[route(\"/feed/levels\", get = levels, rows = Level)], and the script's parameter names the same type, @param {{FeedUrl<Level>}} feed"
    )]
    pub trait FeedRows<Row> {}

    /// The type of a route's data (`data = SetListing`), written by its routes module where the
    /// type is in scope, for the route's `Route::Data`.
    pub trait RouteData {
        /// `HasData<SetListing>`.
        type Data;
    }

    /// The handlers' answer kind `Self` serves a route whose screen answers `Data`
    /// ([`super::Route::Data`]): any kind a route with no data ([`super::NoData`]), and only
    /// `Screen<T>` one that says `data = T` ([`super::HasData<T>`]).
    #[diagnostic::on_unimplemented(
        message = "the handlers mounted here may not serve the route, which names `{Data}` (their kind is `{Self}`: no get, or a get that may answer a page, a redirect or other data)",
        label = "these handlers cannot serve this route",
        note = "a route that says `data = T` takes a get that returns HtmlResult<corten::Screen<T>>, from req.screen, as its routes module does",
        note = "code generic over the route it mounts handlers at bounds it `R: corten::Route<Data = corten::route::NoData>`, a route that names no data"
    )]
    pub trait DataMatches<Data> {}
    impl<K> DataMatches<super::NoData> for K {}
    impl<T: ?Sized> DataMatches<super::HasData<T>> for crate::answer::Screen<T> {}

    /// A route whose `get` answers a screen of `Data` (`data = SetListing`): what a script's
    /// `ScreenUrl<SetListing>` parameter takes.
    #[diagnostic::on_unimplemented(
        message = "{Self} is not the URL of a screen whose data is {Data}",
        label = "the handler's JSDoc says ScreenUrl<{Data}>, and this route names other data or none",
        note = "a screen's route names its data, #[route(\"/sets/{{set}}\", get = set, data = SetListing)], its get handler returns HtmlResult<Screen<SetListing>>, and the script's parameter names the same type, @param {{ScreenUrl<SetListing>}} set"
    )]
    pub trait ScreenData<Data: ?Sized> {}

    /// The kind of an answer that is a screen of `D` ([`crate::answer::Screen`]), which only
    /// `req.screen` makes given a `D`: what the `get` handler of a route that says `data = D`
    /// returns, checked by its routes module on its [`crate::Answer::Kind`].
    #[diagnostic::on_unimplemented(
        message = "the route says `data = {D}`, and its get handler's answer is not a screen of {D} (its kind is `{Self}`)",
        label = "this handler",
        note = "return `HtmlResult<Screen<{D}>>`, which only req.screen and req.screen_with_status make, given a {D}; a page or a redirect would answer a script's read with no data"
    )]
    pub trait ScreenOf<D: ?Sized> {}
    impl<D: ?Sized> ScreenOf<D> for crate::answer::Screen<D> {}

    /// `data = D`: the route's `get` handler answers a screen of `D` ([`ScreenOf`]). A `const`
    /// with nothing to run: the bounds are the check, at the handler's name in `#[route(..)]`.
    #[inline]
    pub const fn screen<H, T, S, D: ?Sized>(_: &H)
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Out: crate::Answer,
        <<H as crate::answer::Signature<T>>::Out as crate::Answer>::Kind: ScreenOf<D>,
    {
    }

    /// A route with a `post` (or `any`) handler in a module that requires no caller: one a
    /// browser can post a report to (`Policy::report_to`).
    pub trait Posts {}

    /// A route that serves its API's OpenAPI document (`openapi = ApiDoc` on its module), which
    /// another module of the API may add its operations to.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` does not serve an OpenAPI document",
        label = "openapi names the route that serves the API's document",
        note = "the module that declares it says so: #[corten::routes(api = ApiRoot, openapi = ApiDoc)], and the API's other modules name it by its path, openapi = crate::api::ApiDoc"
    )]
    pub trait ServesDocument {}

    /// A route that says `patches`, whose `get` handler [`patches`] checked: what
    /// [`super::PatchRoute`] is made of.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` is not a route `ReadAgain::from` can read: nothing holds its get handler to answering a patch",
        label = "its route does not say `patches`",
        note = "say `patches` on the route in its #[corten::routes] module, #[route(\"/alerts\", get = alerts, patches)], and return HtmlResult<Patches> from its get handler (req.patch_or, with the page for a browser without JavaScript)"
    )]
    pub trait AnswersPatch {}
    impl<R: AnswersPatch + ?Sized> AnswersPatch for &R {}

    /// `patches`: the route's `get` handler answers a patch whenever the runtime asks
    /// ([`crate::Patches`]). A `const` with nothing to run: the bounds are the check, at the
    /// handler's name in `#[route(..)]`. It reads the answer's [`crate::Answer::Kind`], as a
    /// mount reads its [`crate::Methods`]'s, so the two agree, and only Corten's patch answers
    /// can say `Patches` ([`crate::answer::KindOf`]).
    #[inline]
    pub const fn patches<H, T, S>(_: &H)
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Out: crate::Answer,
        <<H as crate::answer::Signature<T>>::Out as crate::Answer>::Kind: crate::answer::sealed::PatchKind,
    {
    }

    /// `without(..)`: a handler of the route takes only what a route without those stages may
    /// read (`DEADLINE`, `ERROR_PAGES`, `SAME_ORIGIN`: [`crate::stage::WithoutDeadline`],
    /// [`crate::stage::WithoutErrorPages`], [`crate::stage::WithoutSameOrigin`]) beside its route's
    /// `P`, reads no body where the deadline is gone, and does not answer what keeps the first two
    /// ([`crate::Answer::KEEPS_STAGES`]). A `const` that runs nothing but its assertion: the
    /// bounds are the check, at the handler's name in `#[route(..)]`, and the answer's when the
    /// const is evaluated, which `cargo check` does too.
    #[inline]
    pub const fn without<H, T, S, P, J, const DEADLINE: bool, const ERROR_PAGES: bool, const SAME_ORIGIN: bool>(_: &H)
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Out: crate::Answer,
        <H as crate::answer::Signature<T>>::Args:
            crate::stage::AllRead<DEADLINE, ERROR_PAGES> + crate::stage::AllCross<SAME_ORIGIN> + crate::answer::Holds<P, J>,
        (S, T): crate::stage::ReadsNoBody<DEADLINE>,
    {
        assert!(
            !((DEADLINE || ERROR_PAGES) && <<H as crate::answer::Signature<T>>::Out as crate::Answer>::KEEPS_STAGES),
            "corten: the route says without(deadline) or without(error_pages), and its handler answers a document, a live stream, a feed, a relay or a switch, which keeps them (Answer::KEEPS_STAGES): answer text, JSON or a file, or leave those words out"
        );
    }

    /// `unchecked_origin`: the route's handler passes the request on to the server that makes the
    /// check, takes only what says nothing of who is asking beside it
    /// ([`crate::stage::UncheckedOrigin`]), and its route's `P`. A `const` that runs nothing, as
    /// [`without`] is. What it answers is held where `RelayRequest`'s handlers are.
    #[inline]
    pub const fn unchecked_origin<H, T, S, P, J>(_: &H)
    where
        T: crate::stage::PassesOn,
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Args: crate::stage::AllUnchecked + crate::answer::Holds<P, J>,
    {
    }

    /// `standalone`: a handler of the module takes only what a request has without an app
    /// ([`crate::stage::Standalone`]) beside its route's `P`, and answers no document, live stream,
    /// feed or relay ([`crate::Answer::STANDALONE`]). Checked as [`without`] is.
    #[inline]
    pub const fn standalone<H, T, S, P, J>(_: &H)
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as RouteHandler<T, S>>::Handler: Handler<T, S>,
        <H as crate::answer::Signature<T>>::Out: crate::Answer,
        <H as crate::answer::Signature<T>>::Args: crate::stage::AllStandalone + crate::answer::Holds<P, J>,
    {
        assert!(
            <<H as crate::answer::Signature<T>>::Out as crate::Answer>::STANDALONE.0,
            "corten: the module says standalone, and this handler answers a document, a live stream, a feed or a relay, which only an App serves (Answer::KEEPS_STAGES): answer text, JSON, a file or a protocol switch, or leave standalone out"
        );
    }

    /// A routes module's `prefetch = cheap`: the function, named where the module is declared (as
    /// its handlers are), that says which of the route's URLs a hover may fetch.
    pub trait PrefetchBy {
        fn prefetch_by(&self) -> bool;
    }

    /// What a routes module's route asks for `prefetch = cheap`.
    #[inline]
    pub fn prefetch_by<R: PrefetchBy + ?Sized>(route: &R) -> bool {
        route.prefetch_by()
    }

    pub use crate::form::de::{with_sorted_pairs, Pair};
    use crate::form::FormError;

    /// A path parameter followed by text in its segment (`{page}.xml`), read without the text,
    /// then as its type. The router has checked the text is there.
    fn unsuffixed<T: serde::de::DeserializeOwned>(text: &str, suffix: &str) -> Result<T, FormError> {
        let value =
            text.strip_suffix(suffix).ok_or_else(|| FormError::in_path(format!("`{text}` does not end in `{suffix}`")))?;
        crate::form::de::in_path(value).map_err(|e| crate::form::de::not_in_path("", value, std::any::type_name::<T>(), e))
    }

    /// The error of [`Unsuffixed::unsuffixed`], given its parameter's name.
    #[cold]
    pub fn of_parameter(error: FormError, name: &'static str) -> FormError {
        match error.parameter().map(|parameter| parameter.message.clone()) {
            Some(message) => error.about(name, message),
            None => error,
        }
    }

    /// `T`, named with a lifetime of the `FromUrl` impl, so a bound on it (that a field reads
    /// back) is checked where `Params` is used, not where the route is declared: a link needs
    /// only `Display`.
    pub struct Later<'a, T: ?Sized>(std::marker::PhantomData<Mark<'a, T>>);

    /// Names `'a` and `T` without requiring `T: 'a` (`T` may borrow for another lifetime).
    type Mark<'a, T> = fn(&'a ()) -> *const T;

    /// A field `Params` has no owned form for: a borrowed query set (`ItemQuery<'a>`), `&'a mut T`.
    #[diagnostic::on_unimplemented(
        message = "`Params` cannot read a route field borrowed this way: `{Self}`",
        note = "a field Params reads back is owned, a reference (&'a str, &'a [T], &'a T) or a Cow<'a, T>: make a #[route(query)] set an owned struct"
    )]
    pub trait Owned {}

    /// A `#[serde(..)]` key on a route that `Params` does not follow, by name.
    #[allow(non_camel_case_types)]
    pub mod serde_key {
        pub struct alias;
        pub struct deserialize_with;
        pub struct with;
        pub struct flatten;
        pub struct skip;
        pub struct skip_deserializing;
        pub struct borrow;
        pub struct default;
        pub struct deny_unknown_fields;
        pub struct from;
        pub struct try_from;
        pub struct transparent;
    }

    /// Never implemented: a route or query set with a serde key `Params` does not follow has no
    /// `Params`.
    #[diagnostic::on_unimplemented(
        message = "`Params` reads a route's parameters by the names its links write, and does not follow this #[serde(..)] key: `{Self}`",
        note = "remove the key from the route struct, or from the #[route(query)] set that has it"
    )]
    pub trait Followed {}

    /// A query parameter's name as a route or set reads it: a key, a `#[route(prefix)]` family,
    /// a `#[route(query)]` set's own, or one read and never written.
    pub enum Key {
        Name(&'static str),
        Prefix(&'static str),
        Set(&'static [Key]),
        /// Names a request may leave out: an `Option`'s, a list's, one with a serde default.
        Optional(&'static [Key]),
        /// A name read and never written (`#[route(read_only)]`): no other parameter may have it,
        /// but a link does not write it.
        ReadOnly(&'static str),
    }

    impl Key {
        /// `keys`, as names a request may leave out unless `required`.
        pub const fn when(required: bool, keys: &'static [Key]) -> Key {
            if required {
                Key::Set(keys)
            } else {
                Key::Optional(keys)
            }
        }
    }

    /// The names a `#[route(query)]` set reads, which a route that includes it checks against its
    /// own when it compiles: those it writes and any it only reads (`#[route(read_only)]`, a
    /// `FromQuery` set's Read, which is not a `QueryParams`, so no link or route writes it).
    /// Written by the derive. Named in an error for a `#[route(query)]` field that is not a set, as
    /// `QueryParams` requires it, and for a `FromQuery` Read that is not one, so its message fits both.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` is not a `#[route(query)]` set",
        note = "a set is `#[derive(Route)] #[route(query)]` or a corten::route::FromQuery set"
    )]
    pub trait ReadKeys {
        const __KEYS: &'static [Key];

        /// The set's query parameters as an OpenAPI document describes them. Written by the derive.
        #[inline]
        fn __describe(_: &mut Parameters) {}
    }

    /// A route's parameters as an OpenAPI document describes them, collected by
    /// `FromUrl::__describe` (feature `types`; without it, nothing is kept).
    #[derive(Default)]
    pub struct Parameters {
        #[cfg(feature = "types")]
        pub(crate) generator: crate::json::schema::Generator,
        #[cfg(feature = "types")]
        pub(crate) list: Vec<serde_json::Value>,
        /// `#[route(prefix = ..)]` families, which no OpenAPI parameter describes.
        #[cfg(feature = "types")]
        pub(crate) prefixes: Vec<&'static str>,
        /// Keep no query parameter a request may leave out, nor describe its type: those are the
        /// page's on a route whose write is an MCP tool.
        #[cfg(feature = "types")]
        pub(crate) required_only: bool,
    }

    /// How a parameter's value is described: its type's JSON Schema (feature `types`). A type
    /// with none is recorded as a miss, so the document fails to build naming it, as a body's
    /// does, rather than describing it as any text (an enum's values would be lost).
    #[derive(Clone, Copy)]
    pub struct Schema(#[cfg(feature = "types")] fn(&mut crate::json::schema::Generator) -> serde_json::Value);

    /// A parameter of type `T`, which has no JSON Schema.
    #[cfg(feature = "types")]
    fn missed<T: ?Sized>(generator: &mut crate::json::schema::Generator) -> serde_json::Value {
        generator.miss(std::any::type_name::<T>(), true);
        serde_json::json!({ "type": "string" })
    }

    /// A parameter with its field's doc comment as its description, unless it has none.
    #[cfg(feature = "types")]
    fn described(mut parameter: serde_json::Value, doc: &str) -> serde_json::Value {
        let doc = doc.trim_ascii();
        if !doc.is_empty() {
            parameter["description"] = doc.into();
        }
        parameter
    }

    impl Parameters {
        /// `{name}` in the path, whose field's doc comment is `doc`.
        #[cfg_attr(not(feature = "types"), allow(unused_variables))]
        pub fn path(&mut self, name: &'static str, doc: &'static str, schema: Schema) {
            #[cfg(feature = "types")]
            {
                let schema = (schema.0)(&mut self.generator);
                let parameter = serde_json::json!({ "name": name, "in": "path", "required": true, "schema": schema });
                self.list.push(described(parameter, doc));
            }
        }

        /// `name=` in the query, whose field's doc comment is `doc`: `required` when a request
        /// without it is refused, a list as one `name=` per item.
        #[cfg_attr(not(feature = "types"), allow(unused_variables))]
        pub fn query(&mut self, name: &'static str, required: bool, doc: &'static str, schema: Schema) {
            #[cfg(feature = "types")]
            {
                if self.required_only && !required {
                    return;
                }
                let schema = (schema.0)(&mut self.generator);
                let mut parameter = serde_json::json!({ "name": name, "in": "query", "schema": schema });
                if required {
                    parameter["required"] = serde_json::Value::Bool(true);
                }
                self.list.push(described(parameter, doc));
            }
        }

        /// A `#[route(prefix = ..)]` family, `dim.<key>=<value>`.
        #[cfg_attr(not(feature = "types"), allow(unused_variables))]
        pub fn prefix(&mut self, prefix: &'static str) {
            #[cfg(feature = "types")]
            self.prefixes.push(prefix);
        }
    }

    /// The derive's probe for a parameter's type, `(&&&&Probe::<T>::new()).__schema()`: its JSON
    /// Schema when it has one, found before the fallback that records a miss, which takes `Probe`
    /// itself (the levels, first found first: an optional `UrlValue`'s words or a list of a
    /// `UrlValue`'s, a `UrlValue`'s words or an `Option`'s value's schema, the type's own schema,
    /// the miss; an `Option` of a list of a `UrlValue` takes the list's JSON schema); and
    /// `Probe::<T>::__REQUIRED`, false for an `Option` or a list, which a request may leave out.
    pub struct Probe<T: ?Sized>(std::marker::PhantomData<fn() -> T>);

    impl<T: ?Sized> Probe<T> {
        #[allow(clippy::new_without_default)]
        #[inline]
        pub const fn new() -> Self {
            Probe(std::marker::PhantomData)
        }
    }

    pub trait SchemaText {
        fn __schema(&self) -> Schema;
    }

    impl<T: ?Sized> SchemaText for Probe<T> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(
                #[cfg(feature = "types")]
                missed::<T>,
            )
        }
    }

    pub trait SchemaOwn {
        fn __schema(&self) -> Schema;
    }

    #[cfg(feature = "types")]
    impl<T: crate::json::schema::FromJsonSchema + ?Sized> SchemaOwn for &Probe<T> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(T::json_schema)
        }
    }

    /// The words a `#[derive(UrlValue)]` enum is written as, for its parameter's schema (feature
    /// `types`); none for one whose serde reads other words too (`alias`, `other`), which is any
    /// text. Written by the derive.
    pub trait UrlWords {
        const __WORDS: &'static [&'static str];
    }

    #[cfg(feature = "types")]
    fn words<T: UrlWords + ?Sized>(_: &mut crate::json::schema::Generator) -> serde_json::Value {
        match T::__WORDS {
            [] => serde_json::json!({ "type": "string" }),
            words => serde_json::json!({ "type": "string", "enum": words }),
        }
    }

    /// A `UrlValue` enum's parameter is one of its words: a level above `SchemaOwn`, so the enum,
    /// which the derive also makes a `FromJson`, is described as a URL writes it.
    pub trait SchemaWords {
        fn __schema(&self) -> Schema;
    }

    #[cfg(feature = "types")]
    impl<T: UrlWords> SchemaWords for &&Probe<T> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(words::<T>)
        }
    }

    // Above `SchemaInner`: an optional `UrlValue`, which is a `FromJson` too, is its words.
    #[cfg(feature = "types")]
    impl<T: UrlWords> SchemaWords for &&&Probe<Option<T>> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(words::<T>)
        }
    }

    // A list of a `UrlValue` is a list of its words, as for an optional one.
    #[cfg(feature = "types")]
    impl<T: UrlWords> SchemaWords for &&&Probe<Vec<T>> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(|g| serde_json::json!({ "type": "array", "items": words::<T>(g) }))
        }
    }

    /// An `Option`'s parameter is its value's, since leaving it out is the `None`: one level above
    /// `SchemaOwn`.
    pub trait SchemaInner {
        fn __schema(&self) -> Schema;
    }

    #[cfg(feature = "types")]
    impl<T: crate::json::schema::FromJsonSchema> SchemaInner for &&Probe<Option<T>> {
        #[inline]
        fn __schema(&self) -> Schema {
            Schema(T::json_schema)
        }
    }

    /// Whether a request must send a parameter of this type: true for every type but the two whose
    /// own constants below are found first.
    pub trait Required {
        const __REQUIRED: bool = true;
    }

    impl<T: ?Sized> Required for Probe<T> {}

    impl<T> Probe<Option<T>> {
        pub const __REQUIRED: bool = false;
    }

    impl<T> Probe<Vec<T>> {
        pub const __REQUIRED: bool = false;
    }

    /// How many names `keys` has, sets flattened; only those a link writes when `written`.
    const fn count(keys: &[Key], written: bool) -> usize {
        let (mut n, mut i) = (0, 0);
        while i < keys.len() {
            n += match &keys[i] {
                Key::Set(inner) | Key::Optional(inner) => count(inner, written),
                Key::ReadOnly(_) if written => 0,
                _ => 1,
            };
            i += 1;
        }
        n
    }

    /// The `n`th name, sets flattened: `(is a prefix, text)`; of those a link writes when `written`.
    const fn nth(keys: &[Key], mut n: usize, written: bool) -> Option<(bool, &'static str)> {
        let mut i = 0;
        while i < keys.len() {
            match &keys[i] {
                Key::Set(inner) | Key::Optional(inner) => {
                    let c = count(inner, written);
                    if n < c {
                        return nth(inner, n, written);
                    }
                    n -= c;
                }
                Key::ReadOnly(_) if written => {}
                Key::Name(name) | Key::ReadOnly(name) if n == 0 => return Some((false, *name)),
                Key::Prefix(prefix) if n == 0 => return Some((true, *prefix)),
                _ => n -= 1,
            }
            i += 1;
        }
        None
    }

    const fn starts_with(text: &str, prefix: &str) -> bool {
        let (text, prefix) = (text.as_bytes(), prefix.as_bytes());
        if prefix.len() > text.len() {
            return false;
        }
        let mut i = 0;
        while i < prefix.len() {
            if text[i] != prefix[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Fails to compile a `FromQuery` set whose link and read sets do not write the same names
    /// (a `#[route(read_only)]` name the read set has besides is not written).
    pub const fn same_keys(link: &[Key], read: &[Key]) {
        const fn has(keys: &[Key], prefix: bool, text: &str) -> bool {
            let mut i = 0;
            while let Some((p, t)) = nth(keys, i, true) {
                if p == prefix && t.len() == text.len() && starts_with(t, text) {
                    return true;
                }
                i += 1;
            }
            false
        }
        let total = count(link, true);
        let mut same = total == count(read, true);
        let mut i = 0;
        while same && i < total {
            let (Some((lp, lt)), Some((rp, rt))) = (nth(link, i, true), nth(read, i, true)) else { unreachable!() };
            same = has(read, lp, lt) && has(link, rp, rt);
            i += 1;
        }
        if !same {
            panic!(
                "a FromQuery set's Link and Read write different names: give the two sets the same fields' names and prefixes, and mark a name the Read set only reads #[route(read_only)]"
            );
        }
    }

    /// Fails to compile a route with actions (`post(name) = ..`) one of whose parameters, its own
    /// or its sets', is `do`, which its actions' addresses write, or a prefix `do` starts with.
    pub const fn check_action_key(keys: &[Key]) {
        let key = super::ACTION_KEY;
        let mut i = 0;
        while let Some((prefix, text)) = nth(keys, i, false) {
            if (prefix && starts_with(key, text)) || (!prefix && text.len() == key.len() && starts_with(text, key)) {
                panic!("this route has actions (post(name) = ..), whose addresses name them with the query parameter do, and one of its own query parameters, or its #[route(query)] sets', is do or a #[route(prefix)] that do starts with: rename that parameter");
            }
            i += 1;
        }
    }

    /// Fails to compile a route whose parameters, its own and its sets', could be read back as
    /// each other's: two with one name, or a prefix another's name starts with.
    pub const fn check_keys(keys: &[Key]) {
        let total = count(keys, false);
        let mut a = 0;
        while a < total {
            let mut b = a + 1;
            while b < total {
                let (Some((a_prefix, a_text)), Some((b_prefix, b_text))) = (nth(keys, a, false), nth(keys, b, false)) else {
                    unreachable!()
                };
                let clash = match (a_prefix, b_prefix) {
                    (false, false) => starts_with(a_text, b_text) && a_text.len() == b_text.len(),
                    (true, false) => starts_with(b_text, a_text),
                    (false, true) => starts_with(a_text, b_text),
                    (true, true) => starts_with(a_text, b_text) || starts_with(b_text, a_text),
                };
                if clash {
                    panic!("two of this route's query parameters, its own or its #[route(query)] sets', have one name, or a #[route(prefix)] starts another's name, so a parameter read back could be either's");
                }
                b += 1;
            }
            a += 1;
        }
    }

    /// A query parameter read by serde, by its key.
    pub trait Deserialized {
        type T;
        fn field(pairs: &[Pair<'_>], key: &str, default: Option<fn() -> Self::T>) -> Result<Self::T, FormError>;
    }

    /// A path parameter followed by text in its segment (`{page}.xml`), read without the text,
    /// then as its type; through `Later`, so a route used only for links needs only `Display`.
    pub trait Unsuffixed {
        type T;
        fn unsuffixed(text: &str, suffix: &str) -> Result<Self::T, FormError>;
    }

    impl<T: serde::de::DeserializeOwned> Unsuffixed for Later<'_, T> {
        type T = T;

        #[inline]
        fn unsuffixed(text: &str, suffix: &str) -> Result<T, FormError> {
            unsuffixed(text, suffix)
        }
    }

    impl<T: serde::de::DeserializeOwned> Deserialized for Later<'_, T> {
        type T = T;

        #[inline]
        fn field(pairs: &[Pair<'_>], key: &str, default: Option<fn() -> T>) -> Result<T, FormError> {
            crate::form::de::field(pairs, key, default)
        }
    }

    /// A `#[route(query)]` set read back for `Params`: each of its fields by the key its links
    /// write, as a route reads its own (a prefix field by its prefix, a set inside it as a set).
    /// `'c` names the `FromUrl` impl's lifetime, so a field that cannot be read is an error where
    /// `Params` is used, not where the set is declared.
    #[diagnostic::on_unimplemented(
        message = "`Params` cannot read this #[route(query)] set back: `{Self}`",
        note = "a set Params reads is `#[derive(Route)] #[route(query)]` with no lifetime parameters, its fields owning their values (String, not &'a str), or one that implements corten::route::FromQuery with such a set as its Read"
    )]
    pub trait ReadQuery<'c>: Sized {
        fn read_query(pairs: &[Pair<'_>]) -> Result<Self, FormError>;
    }

    impl<'c, T: super::FromQuery> ReadQuery<'c> for T
    where
        T::Read: ReadQuery<'c>,
    {
        #[inline]
        fn read_query(pairs: &[Pair<'_>]) -> Result<Self, FormError> {
            T::from_query(T::Read::read_query(pairs)?)
        }
    }

    /// A `#[route(prefix = "dim.")]` field: a `BTreeMap` or a `Vec` of pairs.
    pub trait Prefixed {
        type T;
        fn prefixed(pairs: &[Pair<'_>], prefix: &str) -> Result<Self::T, FormError>;
    }

    impl<K: serde::de::DeserializeOwned + Ord, V: serde::de::DeserializeOwned> Prefixed
        for Later<'_, std::collections::BTreeMap<K, V>>
    {
        type T = std::collections::BTreeMap<K, V>;

        fn prefixed(pairs: &[Pair<'_>], prefix: &str) -> Result<Self::T, FormError> {
            crate::form::de::prefixed(pairs, prefix)
                .filter_map(|(k, v)| crate::form::de::entry(prefix, k, v).transpose())
                .collect()
        }
    }

    impl<K: serde::de::DeserializeOwned, V: serde::de::DeserializeOwned> Prefixed for Later<'_, Vec<(K, V)>> {
        type T = Vec<(K, V)>;

        fn prefixed(pairs: &[Pair<'_>], prefix: &str) -> Result<Self::T, FormError> {
            crate::form::de::prefixed(pairs, prefix)
                .filter_map(|(k, v)| crate::form::de::entry(prefix, k, v).transpose())
                .collect()
        }
    }

    /// A route's path parameters, read for [`super::Params`]: `()` when its path has none.
    ///
    /// It is given the whole request, so it is sealed: `Params` counts as an input whose reading a
    /// kept page's key covers (`corten::answer::Anonymous`), which holds only while what reads a
    /// route's path is Corten's own. An impl written by hand, which could read a header, does not
    /// compile:
    ///
    /// ```compile_fail,E0277
    /// use corten::route::{ParamsRejection, __private::ReadPath};
    ///
    /// struct Agent;
    ///
    /// impl ReadPath for Agent {
    ///     fn from_match(_: &corten::middleware::MatchedPath) -> Result<Self, ParamsRejection> {
    ///         Ok(Agent)
    ///     }
    ///
    ///     fn read(
    ///         parts: &mut corten::http::request::Parts,
    ///     ) -> impl std::future::Future<Output = Result<Self, ParamsRejection>> + Send {
    ///         let _ = parts.headers.get("user-agent");
    ///         std::future::ready(Ok(Agent))
    ///     }
    /// }
    /// ```
    pub trait ReadPath: Sized + Send + read_path::Sealed {
        fn from_match(matched: &crate::router::MatchedPath) -> Result<Self, super::ParamsRejection>;

        fn read(
            parts: &mut http::request::Parts,
        ) -> impl std::future::Future<Output = Result<Self, super::ParamsRejection>> + Send;
    }

    mod read_path {
        /// Keeps [`super::ReadPath`] to the readers Corten writes.
        pub trait Sealed {}
    }

    impl read_path::Sealed for () {}
    impl<T> read_path::Sealed for InPath<T> {}

    impl ReadPath for () {
        fn from_match(_: &crate::router::MatchedPath) -> Result<Self, super::ParamsRejection> {
            Ok(())
        }

        #[inline]
        fn read(_: &mut http::request::Parts) -> impl std::future::Future<Output = Result<Self, super::ParamsRejection>> + Send {
            std::future::ready(Ok(()))
        }
    }

    /// The path's parameters as a tuple, in the order the path names them.
    pub struct InPath<T>(pub T);

    impl<T: serde::de::DeserializeOwned + Send> ReadPath for InPath<T> {
        fn from_match(matched: &crate::router::MatchedPath) -> Result<Self, super::ParamsRejection> {
            super::read_matched_path(Some(matched)).map(InPath)
        }

        #[inline]
        fn read(
            parts: &mut http::request::Parts,
        ) -> impl std::future::Future<Output = Result<Self, super::ParamsRejection>> + Send {
            std::future::ready(super::read_path(parts).map(InPath))
        }
    }

    /// `gives(CartCount)`: each type named is a [`crate::LayoutRead`], or the route does not
    /// compile (registering it with `App::layout_read` is the app's, as for `later`).
    #[inline]
    pub fn gives<T: crate::LayoutRead>() -> std::any::TypeId {
        std::any::TypeId::of::<T>()
    }

    /// The handler with its answer in its type, so a JSON route's failures are marked as JSON, and
    /// whether the answer is the same for everyone (`Public`, known when the crate compiles).
    #[inline]
    pub(crate) fn endpoint<H, T, S>(
        handler: H,
        shared: bool,
    ) -> crate::answer::Endpoint<H::Handler, <H as crate::answer::Signature<T>>::Out>
    where
        H: RouteHandler<T, S> + crate::answer::Signature<T>,
        <H as crate::answer::Signature<T>>::Out: crate::answer::Answer,
        <<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs:
            crate::answer::Accepts<<H as crate::answer::Signature<T>>::Args>,
    {
        let keyed = <<<H as crate::answer::Signature<T>>::Out as crate::answer::Answer>::Inputs as crate::answer::Accepts<
            <H as crate::answer::Signature<T>>::Args,
        >>::KEYED;
        crate::answer::Endpoint { handler: handler.into_handler(), answer: std::marker::PhantomData, shared, keyed }
    }

    /// A handler a route names: an async function whose arguments a request fills (extractors,
    /// `Req`, `State<..>` of the routes module's state) and whose result is a response.
    /// A wrapper's declared answer must be the concrete handler future's output, before
    /// conversion to an HTTP response. Even two types that both send text are not interchangeable:
    ///
    /// ```compile_fail,E0271
    /// use corten::{answer::Signature, route::__private::RouteHandler};
    /// use std::future::{ready, Ready};
    /// struct Text;
    /// impl Signature<((),)> for Text {
    ///     type Args = ();
    ///     type Out = String;
    /// }
    /// impl RouteHandler<((),), ()> for Text {
    ///     type Handler = fn() -> Ready<&'static str>;
    ///     fn into_handler(self) -> Self::Handler { || ready("hello") }
    /// }
    /// ```
    ///
    /// So must its declared arguments, which a route's checks read (`without(..)`, `unstaged`, a
    /// module's `caller`). One that says what its handler takes is a handler:
    ///
    /// ```
    /// use corten::{answer::Signature, extract::FromRequest, route::__private::RouteHandler, Signal};
    /// use std::future::{ready, Ready};
    /// struct Waits;
    /// impl<M> Signature<(M, Signal)> for Waits {
    ///     type Args = (Signal,);
    ///     type Out = &'static str;
    /// }
    /// impl<M: 'static> RouteHandler<(M, Signal), ()> for Waits
    /// where
    ///     Signal: FromRequest<(), M>,
    /// {
    ///     type Handler = fn(Signal) -> Ready<&'static str>;
    ///     fn into_handler(self) -> Self::Handler { |_| ready("hello") }
    /// }
    /// ```
    ///
    /// And one that leaves an argument out is not:
    ///
    /// ```compile_fail,E0271
    /// use corten::{answer::Signature, extract::FromRequest, route::__private::RouteHandler, Signal};
    /// use std::future::{ready, Ready};
    /// struct Waits;
    /// impl<M> Signature<(M, Signal)> for Waits {
    ///     type Args = ();
    ///     type Out = &'static str;
    /// }
    /// impl<M: 'static> RouteHandler<(M, Signal), ()> for Waits
    /// where
    ///     Signal: FromRequest<(), M>,
    /// {
    ///     type Handler = fn(Signal) -> Ready<&'static str>;
    ///     fn into_handler(self) -> Self::Handler { |_| ready("hello") }
    /// }
    /// ```
    #[diagnostic::on_unimplemented(
        message = "`{Self}` cannot serve this route",
        label = "not a handler for these routes",
        note = "a handler is an async fn whose arguments are extractors (Req, Params, Form, ..), with a State<T> only for the module's #[corten::routes(state = T)], and whose result is a response (`Relay` or a `Result` of one where it takes `RelayRequest`)"
    )]
    pub trait RouteHandler<T, S>: crate::answer::Signature<T> {
        type Handler: Handler<T, S, Output = Self::Out> + crate::answer::Signature<T, Args = Self::Args>;
        fn into_handler(self) -> Self::Handler;
    }

    // One impl per arity, with the bounds of Corten's `Handler` written out (and `S: Clone`, which
    // every route already asks of its state), rather than one over every `Handler`: a handler
    // that misses one of them then fails this trait, in its words, instead of the `Handler` bound,
    // which the compiler would report for a blanket impl.
    impl<F, Fut, S, Res> RouteHandler<((),), S> for F
    where
        F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
        Fut: std::future::Future<Output = Res> + Send + 'static,
        S: Clone + Send + Sync + 'static,
        Res: crate::response::IntoResponse,
    {
        type Handler = F;
        #[inline(always)]
        fn into_handler(self) -> F {
            self
        }
    }

    macro_rules! route_handlers {
        ([$($ty:ident),*], $last:ident) => {
            impl<F, Fut, S, Res, M, $($ty,)* $last> RouteHandler<(M, $($ty,)* $last,), S> for F
            where
                F: FnOnce($($ty,)* $last,) -> Fut + Clone + Send + Sync + 'static,
                Fut: std::future::Future<Output = Res> + Send + 'static,
                S: Clone + Send + Sync + 'static,
                Res: crate::response::IntoResponse,
                M: 'static,
                $( $ty: crate::extract::FromRequestParts<S> + Send + 'static, )*
                $last: crate::extract::FromRequest<S, M> + Send + 'static,
            {
                type Handler = F;
                #[inline(always)]
                fn into_handler(self) -> F {
                    self
                }
            }

            impl<S, M: crate::stage::FromTheHead<S, $last>, $($ty,)* $last> crate::stage::ReadsNoBody<true>
                for (S, (M, $($ty,)* $last,))
            {
            }
        };
    }
    route_handlers!([], T1);
    route_handlers!([T1], T2);
    route_handlers!([T1, T2], T3);
    route_handlers!([T1, T2, T3], T4);
    route_handlers!([T1, T2, T3, T4], T5);
    route_handlers!([T1, T2, T3, T4, T5], T6);
    route_handlers!([T1, T2, T3, T4, T5, T6], T7);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7], T8);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8], T9);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9], T10);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10], T11);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11], T12);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12], T13);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13], T14);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14], T15);
    route_handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15], T16);

    // A path parameter: one segment, percent-encoded (a `/` in the value is `%2F`), or a
    // `{*rest}`, the rest of the path, slashes kept; then held to what its place in the path can
    // carry (`Param`). A text field is encoded straight from the string; any other `Display`
    // field through its `Display` output. The derive calls `(&Segment(&field)).__segment(..)`, so
    // the text impls, which take `Segment` itself, are found before the one for `&Segment`.
    pub struct Segment<'a, T: ?Sized>(pub &'a T);

    /// A path parameter of a route: the route's path (`shop::url::Item`, its module and its name)
    /// and the field's name, for the error a value its path cannot carry is, and where it sits
    /// (`PLACE`, one of [`place`]), which decides those values (docs/design.md#limit-path-values).
    /// The place is a constant of the type, so each parameter's link compiles in only its own
    /// place's check.
    pub struct Param<const PLACE: u8> {
        pub route: &'static str,
        pub field: &'static str,
    }

    /// Where a path parameter sits in its route's path.
    pub mod place {
        /// A whole segment, wherever it is in the path (`/{user}/posts`, `/items/{id}/offers`,
        /// `/items/{id}`): the router matches no empty value there.
        pub const WHOLE: u8 = 0;
        /// Followed by text in its segment (`{page}.xml`), so never a dot segment; an empty value
        /// leaves the text alone, which the route does not read.
        pub const TEXT: u8 = 1;
        /// `{*rest}`: the rest of the path, slashes kept, each segment of it read as one.
        pub const REST: u8 = 2;
    }

    impl<const PLACE: u8> Param<PLACE> {
        const KEEP: u8 = if PLACE == place::REST { REST } else { SEGMENT };

        /// Whether the path cannot carry `value`: a browser resolves a `.` or `..` segment away,
        /// and an empty value where the router has no segment does not read back. `value` is the
        /// value as written or the text it was written from, which decide alike: writing changes
        /// only the bytes other than `-._~`, letters and digits (and `/` in a `{*rest}`), each
        /// into a `%XX` that is no dot. `dotless` is whether it has no `.`, from the pass that wrote
        /// it. A whole-segment value of three bytes or more passes on its length, and a `{*rest}`
        /// value on that bit unless it has a dot ([`dot_segment`]).
        #[inline(always)]
        fn refuses(value: &[u8], dotless: bool) -> bool {
            match PLACE {
                place::WHOLE => value.len() <= 2 && matches!(value, b"" | b"." | b".."),
                place::TEXT => value.is_empty(),
                _ => value.is_empty() || (!dotless && dot_segment(value)),
            }
        }
    }

    /// A value the path cannot carry: a debug build panics, naming the route and the field; a
    /// release build writes `%FF` after the value ([`unreadable`]), so the link opens no other
    /// page, and logs that as an error the first time for each route and field, so a list that
    /// links a stored value on every row and every render is one line, not one per link. A
    /// refusal is counted only when the subscriber takes an error event here, so one written
    /// before the app's subscriber is installed does not use up the line. The list of those
    /// logged is read before it is written, so refusals of a route and field already logged do
    /// not wait on each other.
    /// It takes the parameter by reference, a constant the derive writes, so a link's call to it
    /// is three arguments and the link stays small enough to be inlined where it is written.
    #[cold]
    #[inline(never)]
    fn refuse<const PLACE: u8>(param: &Param<PLACE>, out: &mut String, start: usize) {
        use std::sync::{PoisonError, RwLock};
        // One list for every place: a static in a generic function is not one per instance.
        static LOGGED: RwLock<Vec<(&str, &str)>> = RwLock::new(Vec::new());
        let message = || {
            format!(
                "corten: a link to {} cannot carry {} = {:?}: a browser resolves a . or .. segment away, and the router requires a nonempty path parameter, so the link would open another page or none. Refuse such a value where the app stores it (docs/design.md#limit-path-values); a release build writes %FF after it, which the route answers with a 400",
                param.route,
                param.field,
                &out[start..]
            )
        };
        if cfg!(debug_assertions) {
            panic!("{}", message());
        }
        let key = (param.route, param.field);
        // `event_enabled!`, not `enabled!`: a subscriber that takes events alone, such as
        // Corten's own, answers no to a callsite that may be a span. It names the `message`
        // field the `error!` below has, so a filter directive on that field agrees.
        let first = tracing::event_enabled!(tracing::Level::ERROR, message)
            && !LOGGED.read().unwrap_or_else(PoisonError::into_inner).contains(&key)
            && {
                let mut logged = LOGGED.write().unwrap_or_else(PoisonError::into_inner);
                let first = !logged.contains(&key);
                if first {
                    logged.push(key);
                }
                first
            };
        if first {
            tracing::error!("{} (logged once for this route and field)", message());
        }
        unreadable(out, start);
    }

    /// Whether `value`, a `{*rest}` value with a dot, has a `.` or `..` segment: a dot that starts
    /// a segment and is followed by its end, or by another dot and then its end. Whether a dot does
    /// depends on the bytes beside it, which the pass that wrote the value does not keep, so this
    /// reads it again, eight bytes at a time (a word whose bytes are compared with `.` at once),
    /// and checks the bytes beside each dot it finds (docs/design.md#limit-path-values gives the
    /// count).
    #[inline(never)]
    fn dot_segment(value: &[u8]) -> bool {
        let starts = |dot: usize| {
            let end = if value.get(dot + 1) == Some(&b'.') { dot + 2 } else { dot + 1 };
            (dot == 0 || value[dot - 1] == b'/') && (end == value.len() || value[end] == b'/')
        };
        if value.len() < 8 {
            return (0..value.len()).any(|i| value[i] == b'.' && starts(i));
        }
        const LOW: u64 = 0x7f7f_7f7f_7f7f_7f7f;
        const DOTS: u64 = 0x2e2e_2e2e_2e2e_2e2e;
        let mut at = 0;
        loop {
            // The last word ends with the value, overlapping the one before it.
            let word = at.min(value.len() - 8);
            let x = u64::from_le_bytes(value[word..word + 8].try_into().unwrap()) ^ DOTS;
            // The high bit of each byte that is a dot (zero once XORed), exactly: adding 0x7f to
            // its low seven bits sets the high bit of every other byte, and carries into none.
            let mut dots = !(((x & LOW) + LOW) | x | LOW);
            while dots != 0 {
                if starts(word + (dots.trailing_zeros() / 8) as usize) {
                    return true;
                }
                dots &= dots - 1;
            }
            if word + 8 == value.len() {
                return false;
            }
            at = word + 8;
        }
    }

    /// Writes `%FF` after the value written into `out` from `start` when it is empty, and after
    /// each of its `.` and `..` segments: a browser keeps such a segment as it is, and no parameter
    /// reads a value that is not UTF-8 (a 400).
    fn unreadable(out: &mut String, start: usize) {
        let value = out.split_off(start);
        if value.is_empty() {
            out.push_str("%FF");
            return;
        }
        for (n, segment) in value.split('/').enumerate() {
            if n > 0 {
                out.push('/');
            }
            out.push_str(segment);
            if segment == "." || segment == ".." {
                out.push_str("%FF");
            }
        }
    }

    pub trait SegmentText {
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String);
    }

    impl SegmentText for Segment<'_, &str> {
        #[inline]
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String) {
            text(self.0, param, out);
        }
    }

    impl SegmentText for Segment<'_, String> {
        #[inline]
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String) {
            text(self.0, param, out);
        }
    }

    impl SegmentText for Segment<'_, Cow<'_, str>> {
        #[inline]
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String) {
            text(self.0, param, out);
        }
    }

    /// A text value, encoded and held to its place by its text. A whole-segment value is refused
    /// only when it is empty or dots, which are written as they are, so where it starts is found
    /// from its length then, and an id or a slug pays a comparison of the length it already has
    /// (and one of two bytes or fewer, of its first byte): one that is empty or starts with a dot
    /// there is looked at out of line ([`short`]), which keeps the link small enough to be inlined
    /// where it is written.
    #[inline(always)]
    fn text<const PLACE: u8>(value: &str, param: &Param<PLACE>, out: &mut String) {
        if PLACE == place::REST {
            let start = out.len();
            let all = Encode { out: &mut *out, keep: REST }.push(value);
            if Param::<PLACE>::refuses(value.as_bytes(), all & DOTLESS != 0) {
                refuse(param, out, start);
            }
        } else {
            Encode { out: &mut *out, keep: SEGMENT }.push(value);
            if value.len() <= 2 && value.as_bytes().first().is_none_or(|&b| b == b'.') {
                short(value.as_bytes(), param, out);
            }
        }
    }

    /// A whole-segment or text-followed value of two bytes or fewer, just written to the end of
    /// `out` as it is: refused when it is one the path cannot carry.
    #[inline(never)]
    fn short<const PLACE: u8>(value: &[u8], param: &Param<PLACE>, out: &mut String) {
        if Param::<PLACE>::refuses(value, true) {
            refuse(param, out, out.len() - value.len());
        }
    }

    pub trait SegmentValue {
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String);
    }

    impl<T: Display + ?Sized> SegmentValue for &Segment<'_, T> {
        /// `Display` may write the value in pieces, so it is held to its place as written, read
        /// for dots again.
        #[inline]
        fn __segment<const PLACE: u8>(&self, param: &Param<PLACE>, out: &mut String) {
            let start = out.len();
            let _ = write!(Encode { out: &mut *out, keep: Param::<PLACE>::KEEP }, "{}", self.0);
            if Param::<PLACE>::refuses(&out.as_bytes()[start..], false) {
                refuse(param, out, start);
            }
        }
    }

    /// Keeps the path written from `at` (one that starts with a `{*rest}`) to a path on this
    /// site: a value that made it start with `//`, which a browser reads as another host, has
    /// that second `/` encoded (`/%2Fevil.example/x`), which reads back as the same value. The
    /// derive calls it only when the path starts with `//`. (An empty first parameter, the other
    /// way to write `//`, is refused as it is written: `Param`.)
    #[cold]
    pub fn one_slash(out: &mut String, at: usize) {
        out.replace_range(at + 1..at + 2, "%2F");
    }

    fn separator(first: &mut bool, html: bool, out: &mut String) {
        out.push_str(match (*first, html) {
            (true, _) => "?",
            (false, true) => "&amp;",
            (false, false) => "&",
        });
        *first = false;
    }

    fn pair(key: &str, value: &dyn Display, first: &mut bool, html: bool, out: &mut String) {
        separator(first, html, out);
        out.push_str(key);
        let _ = fmt::write(&mut Encode { out, keep: SEGMENT }, format_args!("{value}"));
    }

    /// `{prefix}{key}={value}`, the key and value encoded (the prefix is checked when it compiles).
    pub(super) fn keyed(prefix: &str, key: &dyn Display, value: &dyn Display, first: &mut bool, html: bool, out: &mut String) {
        separator(first, html, out);
        out.push_str(prefix);
        let _ = fmt::write(&mut Encode { out, keep: SEGMENT }, format_args!("{key}"));
        out.push('=');
        let _ = fmt::write(&mut Encode { out, keep: SEGMENT }, format_args!("{value}"));
    }

    // `Option` fields are left out when `None`, lists write one pair per item; any other `Display`
    // field is always written.
    pub struct Query<'a, T: ?Sized>(pub &'a T);

    pub trait QueryOption {
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String);
    }

    impl<T: Display> QueryOption for Query<'_, Option<T>> {
        #[inline]
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String) {
            if let Some(value) = self.0 {
                pair(key, value, first, html, out)
            }
        }
    }

    impl<T: Display> QueryOption for Query<'_, Vec<T>> {
        #[inline]
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String) {
            for value in self.0 {
                pair(key, value, first, html, out)
            }
        }
    }

    impl<T: Display> QueryOption for Query<'_, &[T]> {
        #[inline]
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String) {
            for value in *self.0 {
                pair(key, value, first, html, out)
            }
        }
    }

    pub trait QueryValue {
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String);
    }

    impl<T: Display + ?Sized> QueryValue for &Query<'_, T> {
        #[inline]
        fn __query(&self, key: &str, first: &mut bool, html: bool, out: &mut String) {
            pair(key, &self.0, first, html, out)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{self as corten, route::Route, view::Render};

    #[derive(corten::Route)]
    #[route("/")]
    struct Home;

    #[derive(corten::Route)]
    #[route("/items/{id}/offers")]
    struct Offers<'a> {
        id: &'a str,
        page: Option<u32>,
        sort: &'a str,
    }

    #[derive(corten::Route)]
    #[route("/files/{*path}")]
    struct File {
        path: String,
    }

    #[test]
    fn routes_fill_their_path_and_query() {
        assert_eq!(Home::PATH, "/");
        assert_eq!(Home.href(), "/");
        assert_eq!(Offers::PATH, "/items/{id}/offers");
        let offers = Offers { id: "a b/c?", page: Some(2), sort: "price&desc" };
        assert_eq!(offers.href(), "/items/a%20b%2Fc%3F/offers?page=2&sort=price%26desc");
        assert_eq!(offers.to_html(), "/items/a%20b%2Fc%3F/offers?page=2&amp;sort=price%26desc");
        assert_eq!(Offers { id: "x", page: None, sort: "new" }.href(), "/items/x/offers?sort=new");
        assert_eq!(File { path: "a/b c.txt".into() }.to_string(), "/files/a/b%20c.txt");
        let link = crate::html! { <a href={Offers { id: "x", page: Some(1), sort: "new" }}>"x"</a> }.to_html();
        assert_eq!(link, r#"<a href="/items/x/offers?page=1&amp;sort=new">x</a>"#);
    }

    #[derive(corten::Route)]
    #[route("/n/{n}/{name}/{label}")]
    struct Mixed<'a> {
        n: u32,
        name: std::borrow::Cow<'a, str>,
        label: &'a String,
    }

    macro_rules! words {
        ($($name:ident = $rule:literal),*) => {$(
            #[derive(Clone, Copy, PartialEq, Debug, corten::UrlValue)]
            #[serde(rename_all = $rule)]
            #[allow(clippy::upper_case_acronyms)]
            enum $name {
                Open,
                AwaitingLabel,
                HTTPCode,
                XRay2,
                #[serde(rename = "kept-as-is")]
                Renamed,
                #[serde(alias = "old")]
                Aliased,
            }

            impl $name {
                const ALL: [Self; 6] = [Self::Open, Self::AwaitingLabel, Self::HTTPCode, Self::XRay2, Self::Renamed, Self::Aliased];
            }
        )*};
    }

    words!(
        Lower = "lowercase",
        Upper = "UPPERCASE",
        Pascal = "PascalCase",
        Camel = "camelCase",
        Snake = "snake_case",
        ScreamingSnake = "SCREAMING_SNAKE_CASE",
        Kebab = "kebab-case",
        ScreamingKebab = "SCREAMING-KEBAB-CASE"
    );

    #[derive(corten::UrlValue, Clone, Copy, PartialEq, Debug)]
    enum Plain {
        Open,
        AwaitingLabel,
    }

    /// The derive names the primitive `str` by its full path, so an app's type of that name (or a
    /// raw identifier) is not mistaken for it.
    #[test]
    fn url_value_derives_for_an_enum_named_str() {
        #[allow(non_camel_case_types)]
        #[derive(corten::UrlValue, Clone, Copy)]
        enum r#str {
            r#type,
            Sand,
        }
        assert_eq!(r#str::r#type.as_ref(), "type");
        assert_eq!(r#str::Sand.to_string(), "Sand");
    }

    /// A word written in an attribute is escaped as text is, whichever way it gets there.
    #[test]
    fn a_url_value_in_an_attribute_is_escaped() {
        use crate::prelude::*;
        #[derive(corten::UrlValue, Clone, Copy)]
        enum Odd {
            #[serde(rename = "a\"b&c")]
            Quoted,
        }
        let direct = html! { <i title={Odd::Quoted}></i> }.to_html();
        let some = html! { <i title={Some(Odd::Quoted)}></i> }.to_html();
        assert_eq!(direct, r#"<i title="a&quot;b&amp;c"></i>"#);
        assert_eq!(some, direct);
    }

    /// Each word `UrlValue` writes is the one serde reads back as the same variant, under every
    /// rule, through the reader `Params` uses.
    #[test]
    fn url_values_are_the_words_serde_reads() {
        fn round_trip<E: std::fmt::Display + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug + Copy>(
            all: &[E],
        ) -> Vec<String> {
            #[derive(serde::Deserialize)]
            struct Back<E> {
                v: E,
            }
            all.iter()
                .map(|value| {
                    let word = value.to_string();
                    let back: Back<E> = crate::form::from_bytes(format!("v={word}").as_bytes()).unwrap();
                    assert_eq!(back.v, *value, "{word}");
                    word
                })
                .collect()
        }
        assert_eq!(round_trip(&Kebab::ALL), ["open", "awaiting-label", "h-t-t-p-code", "x-ray2", "kept-as-is", "aliased"]);
        assert_eq!(round_trip(&Camel::ALL), ["open", "awaitingLabel", "hTTPCode", "xRay2", "kept-as-is", "aliased"]);
        round_trip(&Lower::ALL);
        round_trip(&Upper::ALL);
        round_trip(&Pascal::ALL);
        round_trip(&Snake::ALL);
        round_trip(&ScreamingSnake::ALL);
        round_trip(&ScreamingKebab::ALL);
        assert_eq!(round_trip(&[Plain::Open, Plain::AwaitingLabel]), ["Open", "AwaitingLabel"]);
    }

    #[test]
    fn text_and_display_parameters_encode_the_same() {
        let label = "~a.b-c_d é".to_string();
        let mixed = Mixed { n: 7, name: "é/x%".into(), label: &label };
        assert_eq!(mixed.href(), "/n/7/%C3%A9%2Fx%25/~a.b-c_d%20%C3%A9");
        assert_eq!(File { path: "/é//".into() }.href(), "/files//%C3%A9//");
    }

    #[derive(corten::Route, serde::Deserialize)]
    #[route("/search")]
    struct Search {
        q: Option<String>,
        #[serde(default)]
        condition: Vec<String>,
    }

    #[derive(corten::Route)]
    #[route("/compare")]
    struct Compare<'a> {
        ids: &'a [&'a str],
    }

    #[derive(corten::Route)]
    #[route("/items/{slug}")]
    struct Variant<'a> {
        slug: &'a str,
        sort: Option<&'a str>,
        #[route(prefix = "dimension.")]
        dimensions: &'a std::collections::BTreeMap<&'a str, &'a str>,
    }

    #[derive(corten::Route)]
    #[route("/items")]
    struct Pairs {
        #[route(prefix = "d.")]
        options: Vec<(String, u32)>,
    }

    #[test]
    fn prefixed_parameters_write_each_entry_in_order_encoded() {
        let dimensions = std::collections::BTreeMap::from([("grade", "PSA 8"), ("form", "a&b/c=d")]);
        let link = Variant { slug: "pika", sort: Some("new"), dimensions: &dimensions };
        assert_eq!(link.href(), "/items/pika?sort=new&dimension.form=a%26b%2Fc%3Dd&dimension.grade=PSA%208");
        assert_eq!(link.to_html(), "/items/pika?sort=new&amp;dimension.form=a%26b%2Fc%3Dd&amp;dimension.grade=PSA%208");
        let empty = std::collections::BTreeMap::new();
        assert_eq!(Variant { slug: "pika", sort: None, dimensions: &empty }.href(), "/items/pika");
        let keys = std::collections::BTreeMap::from([("a b", "x"), ("é=", "y")]);
        assert_eq!(
            Variant { slug: "p", sort: None, dimensions: &keys }.href(),
            "/items/p?dimension.a%20b=x&dimension.%C3%A9%3D=y"
        );
        let pairs = Pairs { options: vec![("z".into(), 2), ("a".into(), 1), ("z".into(), 3)] };
        assert_eq!(pairs.href(), "/items?d.z=2&d.a=1&d.z=3", "a list keeps its order and its repeats");
    }
    #[test]
    fn a_list_is_the_parameter_once_per_item_and_reads_back() {
        let search = Search { q: Some("charizard ex".into()), condition: vec!["nm".into(), "lp&mp".into()] };
        assert_eq!(search.href(), "/search?q=charizard%20ex&condition=nm&condition=lp%26mp");
        assert_eq!(search.to_html(), "/search?q=charizard%20ex&amp;condition=nm&amp;condition=lp%26mp");
        assert_eq!(Search { q: None, condition: vec![] }.href(), "/search");
        assert_eq!(Compare { ids: &["a", "b"] }.href(), "/compare?ids=a&ids=b");
        let query = search.href();
        let back: Search = crate::form::from_bytes(query.split_once('?').unwrap().1.as_bytes()).unwrap();
        assert_eq!((back.q.as_deref(), back.condition), (Some("charizard ex"), vec!["nm".to_string(), "lp&mp".to_string()]));
    }

    /// Every byte, alone and inside kept text, at every position of short and long values, encodes
    /// as RFC 3986 says: unreserved bytes (and `/` in a rest value) as they are, the rest %XX.
    #[test]
    fn every_byte_encodes_at_every_position() {
        use super::{Encode, REST, SEGMENT};
        fn reference(s: &str, rest: bool) -> String {
            s.bytes()
                .map(|b| {
                    if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || (rest && b == b'/') {
                        (b as char).to_string()
                    } else {
                        format!("%{b:02X}")
                    }
                })
                .collect()
        }
        let mut values: Vec<String> = vec![String::new(), "é".into(), "日本語".into(), "a/é b".into()];
        for b in 0u8..128 {
            for len in [1, 2, 7, 8, 9, 17] {
                for at in [0, len / 2, len - 1] {
                    let mut v = vec![b'k'; len];
                    v[at] = b;
                    values.push(String::from_utf8(v).unwrap());
                }
            }
        }
        for v in &values {
            for (keep, rest) in [(SEGMENT, false), (REST, true)] {
                let mut out = String::new();
                Encode { out: &mut out, keep }.push(v);
                assert_eq!(out, reference(v, rest), "{v:?}");
                // So no link a typed route writes has an escaped unreserved character, which WebKit
                // would ask for decoded (`NavTo::also` leaves out an address with one).
                assert!(!super::escapes_unreserved(&out), "{v:?} as {out}");
            }
        }
    }

    #[derive(corten::Route)]
    #[route("/items/{id}")]
    struct Item<'a> {
        id: &'a str,
    }

    #[derive(corten::Route)]
    #[route("/{user}/posts")]
    struct Posts<'a> {
        user: &'a str,
    }

    #[derive(corten::Route)]
    #[route("/{*page}")]
    struct Page<'a> {
        page: &'a str,
    }

    #[derive(corten::Route)]
    #[route("/feeds/{name}.xml")]
    struct Feed<'a> {
        name: &'a str,
    }

    #[derive(corten::Route)]
    #[route("/shelves/{id}/")]
    struct Shelf<'a> {
        id: &'a str,
    }

    /// A browser resolves a `.` or `..` segment away before it asks (the URL Standard, which reads
    /// `%2e` as a dot there too), so `/items/..` opens `/` and `/files/a/../b` opens `/files/b`;
    /// and an empty value where the router has no segment for it does not read back (`//posts` is
    /// another host, `/items/` matches no `{id}`). No link carries either
    /// (docs/design.md#limit-path-values): a debug build refuses it, naming the route and the
    /// field, and a release build writes `%FF` after it, which no browser resolves and no route
    /// reads (a 400, `a_value_no_link_carries_is_a_400` in `tests/dispatch.rs`).
    #[test]
    fn a_value_a_path_cannot_carry_is_never_written_as_it_is() {
        let (a, dots) = ("a".to_string(), "..".to_string());
        type Link<'a> = Box<dyn Fn() -> String + 'a>;
        let refused: Vec<(Link, &str, &str)> = vec![
            (Box::new(|| Item { id: "." }.href()), "/items/.%FF", "Item cannot carry id = \".\""),
            (Box::new(|| Item { id: ".." }.href()), "/items/..%FF", "Item cannot carry id = \"..\""),
            (Box::new(|| Item { id: "" }.href()), "/items/%FF", "Item cannot carry id = \"\""),
            (
                Box::new(|| Offers { id: "..", page: None, sort: "new" }.href()),
                "/items/..%FF/offers?sort=new",
                "Offers cannot carry id",
            ),
            (Box::new(|| Mixed { n: 1, name: ".".into(), label: &a }.href()), "/n/1/.%FF/a", "Mixed cannot carry name"),
            (Box::new(|| Mixed { n: 1, name: "a".into(), label: &dots }.href()), "/n/1/a/..%FF", "Mixed cannot carry label"),
            (Box::new(|| Posts { user: "" }.href()), "/%FF/posts", "Posts cannot carry user"),
            (Box::new(|| Posts { user: ".." }.href()), "/..%FF/posts", "Posts cannot carry user"),
            (Box::new(|| Feed { name: "" }.href()), "/feeds/%FF.xml", "Feed cannot carry name"),
            (Box::new(|| Shelf { id: ".." }.href()), "/shelves/..%FF/", "Shelf cannot carry id"),
            (Box::new(|| Shelf { id: "" }.href()), "/shelves/%FF/", "Shelf cannot carry id"),
            (
                Box::new(|| Offers { id: "", page: None, sort: "new" }.href()),
                "/items/%FF/offers?sort=new",
                "Offers cannot carry id",
            ),
            (
                Box::new(|| File { path: "public/../private/report.pdf".into() }.href()),
                "/files/public/..%FF/private/report.pdf",
                "File cannot carry path = \"public/../private/report.pdf\"",
            ),
            (Box::new(|| File { path: "a/./b".into() }.href()), "/files/a/.%FF/b", "File cannot carry path"),
            (Box::new(|| File { path: "../../x y".into() }.href()), "/files/..%FF/..%FF/x%20y", "File cannot carry path"),
            (Box::new(|| File { path: "a/..".into() }.href()), "/files/a/..%FF", "File cannot carry path"),
            (Box::new(|| File { path: String::new() }.href()), "/files/%FF", "File cannot carry path"),
            (Box::new(|| Page { page: "" }.href()), "/%FF", "Page cannot carry page"),
            (Box::new(|| Page { page: ".." }.href()), "/..%FF", "Page cannot carry page"),
            // Refused though `one_slash` would write `/%2F..`, one segment no browser resolves:
            // a dot segment after the empty one a leading `/` starts is refused as any other is
            // (docs/design.md#limit-path-values).
            (Box::new(|| Page { page: "/.." }.href()), "/%2F..%FF", "Page cannot carry page"),
            (Box::new(|| Page { page: "//../x" }.href()), "/%2F/..%FF/x", "Page cannot carry page"),
        ];
        // A dot segment as the URL Standard reads one, `%2e` for a dot included.
        let dot = |s: &str| matches!(s.to_ascii_lowercase().as_str(), "." | "%2e" | ".." | ".%2e" | "%2e." | "%2e%2e");
        for (link, release, named) in &refused {
            match (std::panic::catch_unwind(std::panic::AssertUnwindSafe(link)), cfg!(debug_assertions)) {
                (Ok(href), false) => {
                    assert_eq!(href, *release);
                    let path = href.split('?').next().unwrap();
                    assert!(!path.split('/').any(dot), "{href} has no dot segment");
                    assert!(!super::escapes_unreserved(path), "{href} has no escaped unreserved character");
                }
                (Err(panic), true) => {
                    let message = panic.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
                    // The route is named by its module path, as the derive writes it.
                    let named = format!("a link to {}::{named}", module_path!());
                    assert!(message.contains(&named), "{named}: {message}");
                    assert!(message.contains("docs/design.md#limit-path-values"), "{message}");
                }
                (Ok(href), true) => panic!("a debug build refuses the link it would write as {release}, not {href}"),
                (Err(panic), false) => {
                    panic!("a release build writes {release}, and panicked: {:?}", panic.downcast_ref::<String>())
                }
            }
        }
        // A value that only contains dots is no dot segment and is written as it is.
        for (href, want) in [
            (Item { id: "a.b" }.href(), "/items/a.b"),
            (Item { id: "..." }.href(), "/items/..."),
            (Item { id: ".hidden" }.href(), "/items/.hidden"),
            (Item { id: "a.." }.href(), "/items/a.."),
            (Item { id: "en" }.href(), "/items/en"),
            (Item { id: "a." }.href(), "/items/a."),
            (Posts { user: "x" }.href(), "/x/posts"),
            (Item { id: "%2e" }.href(), "/items/%252e"),
            (Item { id: "./" }.href(), "/items/.%2F"),
            (Posts { user: "..." }.href(), "/.../posts"),
            (Feed { name: "." }.href(), "/feeds/..xml"),
            (Feed { name: ".." }.href(), "/feeds/...xml"),
            (File { path: "a/.../b".into() }.href(), "/files/a/.../b"),
            (File { path: ".well-known/a.b".into() }.href(), "/files/.well-known/a.b"),
            (File { path: "a//b/".into() }.href(), "/files/a//b/"),
            (File { path: "/a".into() }.href(), "/files//a"),
            (Page { page: "/x" }.href(), "/%2Fx"),
        ] {
            assert_eq!(href, want);
        }
    }

    /// Two routes of one name in two modules, refused only by
    /// `a_link_a_release_build_refuses_is_logged_once`, which needs the first refusals of their
    /// fields in the process.
    #[cfg(not(debug_assertions))]
    mod logged {
        pub mod one {
            #[derive(crate::Route)]
            #[route("/logged/one/{*path}")]
            pub struct Logged {
                pub path: String,
            }
        }
        pub mod two {
            #[derive(crate::Route)]
            #[route("/logged/two/{*path}")]
            pub struct Logged {
                pub path: String,
            }
        }
    }

    /// A release build does not panic on a value its path cannot carry, so it logs the refusal as
    /// an error, naming the route by its module path and the field, beside the `%FF` it writes:
    /// once for each route and field, though each link it refuses has its `%FF`, and two routes
    /// of one name in two modules once each. A refusal while no subscriber would log the error is
    /// not counted, so it does not use up the line.
    #[cfg(not(debug_assertions))]
    #[test]
    fn a_link_a_release_build_refuses_is_logged_once() {
        use crate::tests::{log_to, Lines};
        use logged::{one, two};
        let lines = Lines(std::sync::Arc::default());
        let unheard =
            tracing::dispatcher::with_default(&tracing::Dispatch::none(), || one::Logged { path: "unheard/..".into() }.href());
        assert_eq!(unheard, "/logged/one/unheard/..%FF");
        let hrefs = {
            let _logging = log_to(&lines);
            [
                one::Logged { path: "public/../private/x".into() }.href(),
                one::Logged { path: "a/..".into() }.href(),
                two::Logged { path: "b/./c".into() }.href(),
                two::Logged { path: "..".into() }.href(),
                Item { id: "a.b" }.href(),
            ]
        };
        assert_eq!(
            hrefs,
            [
                "/logged/one/public/..%FF/private/x",
                "/logged/one/a/..%FF",
                "/logged/two/b/.%FF/c",
                "/logged/two/..%FF",
                "/items/a.b"
            ]
        );
        let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        // One line for each route, for the first value refused while the subscriber listened.
        assert_eq!(logged.lines().count(), 2, "{logged}");
        for (line, (module, value)) in logged.lines().zip([("one", "public/../private/x"), ("two", "b/./c")]) {
            let named = format!("a link to {}::logged::{module}::Logged cannot carry path = {value:?}", module_path!());
            assert!(line.contains("ERROR") && line.contains(&named), "{named}: {line}");
            assert!(line.contains("logged once for this route and field"), "{line}");
            assert!(line.contains("docs/design.md#limit-path-values"), "{line}");
        }
    }
}
