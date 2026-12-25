//! Behavior in the browser: handlers, plain JavaScript functions that the markup calls with the
//! elements and values they use.
//!
//! ```
//! use corten::prelude::*;
//!
//! // src/views/cart_line.rs
//! #[component(js)]
//! pub fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     let (save, dialog) = refs();
//!     html! {
//!         <li>
//!             <input value={quantity} on:input={js::enable(save)}>
//!             <button ref={save} disabled>"Save"</button>
//!             <button on:click={js::confirm(event, dialog, name)}>"Remove"</button>
//!             <dialog ref={dialog}>"Remove it?"</dialog>
//!         </li>
//!     }
//! }
//!
//! let html = CartLine { name: "Lamp", quantity: 2 }.to_html();
//! assert!(html.contains(r#"<button data-on='click:cart_line.confirm($e,@dialog,"Lamp")'>"#));
//! ```
//!
//! ```js
//! // src/views/cart_line.js
//! /** @param {HTMLButtonElement} save */
//! export function enable(save) {
//!   save.disabled = false;
//! }
//!
//! /** @param {MouseEvent} event @param {HTMLDialogElement} dialog @param {string} name */
//! export function confirm(event, dialog, name) {
//!   event.preventDefault();
//!   dialog.dataset.name = name;
//!   dialog.showModal();
//! }
//! ```
//!
//! - `#[component(js)]` reads the script next to the component (`cart_line.js`, its name in
//!   snake_case) when the crate compiles, and gives the component a module `js` with one Rust
//!   function per `export function`. A call checks the arguments against the handler's JSDoc:
//!   `js::enable(save)` compiles only if `save` is a `<button>` (or the JSDoc says a wider
//!   type), and a missing or misspelled handler does not compile.
//! - `let (save, dialog) = refs();` names elements. Each ref's element type is inferred from the
//!   tag it is put on (`ref={save}` on a `<button>`), and a ref put on elements in a `for` loop is
//!   every one of them, an array in the script. A component with refs has one root element, which
//!   marks where its refs end.
//! - Inside `on:...={..}`, four names are the browser's: `event`, `target` (the element with the
//!   `on:`), `signal` (aborts when that element leaves the page) and `scope` (the root element of
//!   the component that made the handler). Their types come from the event and the tag.
//! - Other arguments are values, sent as JSON: strings, numbers, booleans, links (their URL: a
//!   typed route, a `&dyn Href`), and with feature `json` anything `ToJson`. `data-on` is a
//!   single-quoted attribute, so the JSON's quotes are written as they are, and a list of a few
//!   hundred records for a script (a set it searches and sorts) costs about its JSON's size; only
//!   `&`, `'`, `<` and `>` are written as entities.
//! - `on:connect` runs when the element joins the page (its `signal` aborts when it leaves).
//! - `on:document:keydown` runs for that event anywhere on the page while the element is on it,
//!   after the handlers on the event's path (unless one stopped it), as a listener on the
//!   document would: a screen's shortcuts, whatever has focus. `target` is still the element with
//!   the `on:`, and `event` is typed by the event's name.
//! - A handler is a value: a component takes one as a prop (`on_remove: Handler`) and puts it on
//!   an element (`on:click={on_remove}`); the parent sets it with `on:remove={js::submit(form)}`.
//! - [`script!`] declares a module shared by several components, and [`event`] a typed DOM
//!   event a script dispatches and markup listens for (`on:RowToggled={..}`).
//!
//! Lists and larger components:
//!
//! - **One handler for a list.** `row.closest()` is the element with ref `row` around the event's
//!   target, so `<tbody on:click={js::pick(row.closest())}>` handles a click on any row; the
//!   handler runs only for clicks inside one.
//! - **Groups.** A `@typedef` in the script whose properties include elements becomes a struct,
//!   `js::Selection { rows: row, count }`, built once in the component and passed as one
//!   argument wherever the handlers need the same elements.
//! - **Keys.** `key={item.id}` on the elements of a ref makes a parameter typed
//!   `Map<string, HTMLTableCellElement>` get them by key, for rows a feed updates by id. Every
//!   element of the ref has a key, or the call does not compile ([`Keyed`]).
//! - **Values.** `ref={row.with(cents)}` gives each element of a ref a value, and a parameter
//!   typed `Map<HTMLTableRowElement, number>` gets every one with its value ([`Ref::with`]), for
//!   rows a script sorts or filters by what the server gave them, never a `data-` attribute it
//!   reads by name.
//! - **Typed events.** A parameter typed with a class imported from `"corten/events"` takes only
//!   the `event` of an `on:` for that `#[event]` type (which must be in scope in the
//!   component's module).
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::script::event]
//! pub struct RowToggled {
//!     pub id: String,
//!     pub selected: bool,
//! }
//!
//! // stock_grid.js:
//! //   /** @typedef {object} Selection @property {HTMLTableRowElement[]} rows @property {HTMLOutputElement} count */
//! //   export function toggle(row, sel)     row: HTMLTableRowElement, sel: Selection
//! //   export function toggled(event, sel)  event: RowToggled (from "corten/events")
//! //   export function show(cells, id)      cells: Map<string, HTMLTableCellElement>, id: string
//! #[component(js)]
//! fn StockGrid<'a>(rows: &'a [(&'a str, u32)]) -> impl Render {
//!     let (row, count, qty) = refs();
//!     let sel = js::Selection { rows: row, count };
//!     html! {
//!         <table>
//!             <tbody on:click={js::toggle(row.closest(), sel)} on:RowToggled={js::toggled(event, sel)}>
//!                 for (id, n) in rows.iter() {
//!                     <tr ref={row}><td ref={qty} key={*id}>{*n}</td></tr>
//!                 }
//!             </tbody>
//!             <caption><output ref={count}>"0"</output></caption>
//!             <tfoot on:connect={js::show(qty, "a")}></tfoot>
//!         </table>
//!     }
//! }
//!
//! # fn main() {
//! let html = StockGrid { rows: &[("a", 1)] }.to_html();
//! assert!(html.contains(r#"data-on='click:stock_grid.toggle(^row,{rows:*row,count:@count})"#));
//! assert!(html.contains(r#"<td data-ref="qty" data-key="a">1</td>"#));
//! # }
//! ```
//!
//! The browser gets plain HTML: `data-ref="save"` and `data-on='click:cart_line.enable(@save)'`.
//! One listener per event type on the document runs the handlers; nothing runs per element until
//! an event reaches it.
//!
//! Only `#[component(root)]`, a top-level `refs()` or a script that imports `keep`
//! declares a root. A handler's `scope` uses one; it never adds one. An ordinary
//! variable named `scope` is still just a variable:
//!
//! ```
//! use corten::prelude::*;
//! # #[corten::script::event]
//! # pub struct RowToggled {
//! #     pub id: String,
//! #     pub selected: bool,
//! # }
//!
//! #[component(js, root)]
//! fn StockGrid() -> impl Render {
//!     html! { <table><caption><button on:click={js::clear(scope)}>"Clear"</button></caption></table> }
//! }
//!
//! #[component]
//! fn Mode<'a>(mode: &'a str) -> impl Render {
//!     let scope = mode;
//!     html! {
//!         <dt>"Selection"</dt>
//!         <dd>{scope}</dd>
//!     }
//! }
//!
//! # fn main() {
//! assert!(StockGrid {}.to_html().starts_with(r#"<table data-scope="stock-grid">"#));
//! assert_eq!(Mode { mode: "ids" }.to_html(), "<dt>Selection</dt><dd>ids</dd>");
//! # }
//! ```
//!
//! A part of a component (a sheet, a row, a field drawn by a function of its own) calls its
//! owner's handlers with `#[component(js = Owner)]` (`js = path::to::Owner` from another module
//! that can see it): `js` there is the owner's module, so the page loads the owner's one script,
//! and the part adds none. Its refs are its own, as any component's:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! pub fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     html! { <li>{name}<Quantity quantity={quantity} /></li> }
//! }
//!
//! /// The line's quantity field, with the line's handlers.
//! #[component(js = CartLine)]
//! fn Quantity(quantity: u32) -> impl Render {
//!     let save = refs();
//!     html! {
//!         <span>
//!             <input value={quantity} on:input={js::enable(save)}>
//!             <button ref={save} disabled>"Save"</button>
//!         </span>
//!     }
//! }
//!
//! let html = CartLine { name: "Lamp", quantity: 2 }.to_html();
//! assert!(html.contains(r#"<span data-scope="quantity"><input value="2" data-on='input:cart_line.enable(@save)'>"#), "{html}");
//! ```
//!
//! A rooted component must render its root on every successful return. Put the
//! condition inside the element, or conditionally render the whole component at its caller.
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component(root)]
//! fn Panel(show: bool) -> impl Render {
//!     if !show { return; }
//!     html! { <section></section> }
//! }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component(root)]
//! fn Layout(show: bool) -> impl Document {
//!     if !show { return; }
//!     html! { <html><head><title>"Test"</title><Corten /></head><body><main></main></body></html> }
//! }
//! ```
//!
//! The document's own render closure cannot skip the root either:
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component(root)]
//! fn Layout(show: bool) -> impl Document {
//!     html! {
//!         let true = show else { return; };
//!         <html><head><title>"Test"</title><Corten /></head><body><main></main></body></html>
//!     }
//! }
//! ```
//!
//! A handler of the owner's that takes `scope` gets the owner's root, so the owner has one (a
//! `root` declaration, a ref or a script that keeps state); a part whose owner has none
//! does not compile, and says so:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! pub fn CartLine<'a>(name: &'a str) -> impl Render {
//!     let line = refs();
//!     html! { <li ref={line}>{name}<RemoveButton /></li> }
//! }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     html! { <button type="button" on:click={js::remove(scope)}>"Remove"</button> }
//! }
//!
//! let html = CartLine { name: "Lamp" }.to_html();
//! assert!(html.starts_with(r#"<li data-scope="cart-line""#), "{html}");
//! ```
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[component(js)]
//! pub fn CartLine<'a>(name: &'a str) -> impl Render {
//!     html! { <li>{name}<RemoveButton /></li> }
//! }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     html! { <button type="button" on:click={js::remove(scope)}>"Remove"</button> }
//! }
//! ```
//!
//! A typed helper preserves the argument's requirement. A local root
//! cannot substitute for the script owner's missing root:
//!
//! ```compile_fail,E0277
//! use corten::{component, html, Render, script::{Arg, el}};
//! fn pass<A: Arg<el::HTMLElement>>(a: A) -> A { a }
//! #[component(js)]
//! fn CartLine() -> impl Render { html! { <article></article> } }
//! #[component(js = CartLine, root)]
//! fn Part() -> impl Render {
//!     html! { <button on:click={js::remove(pass(scope))}></button> }
//! }
//! ```
//!
//! The same check applies to a document handler:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[component(js)]
//! pub fn CartLine() -> impl Render {
//!     html! { <li><RemoveButton /></li> }
//! }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     html! { <button type="button" on:document:keydown={js::remove(scope)}>"Remove"</button> }
//! }
//! ```
//!
//! Passing the handler through a macro after a `:` still requires the owner's root:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! macro_rules! control {
//!     (($label:literal): $($attr:tt)+) => { html! { <button type="button" $($attr)+>{$label}</button> } };
//! }
//!
//! #[component(js)]
//! pub fn CartLine() -> impl Render {
//!     html! { <li><RemoveButton /></li> }
//! }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     control!(("Remove"): on:document:keydown={js::remove(scope)})
//! }
//! ```
//!
//! ```compile_fail,E0277
//! # use corten::prelude::*;
//!
//! # macro_rules! control {
//! #     (($label:literal): $($attr:tt)+) => { html! { <button type="button" $($attr)+>{$label}</button> } };
//! # }
//!
//! # #[component(js)]
//! # pub fn CartLine() -> impl Render {
//! #     html! { <li><RemoveButton /></li> }
//! # }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     control!(("Remove"): on:corten-x={js::remove(scope)})
//! }
//! ```
//!
//! ```compile_fail,E0277
//! # use corten::prelude::*;
//!
//! # macro_rules! control {
//! #     (($label:literal): $($attr:tt)+) => { html! { <button type="button" $($attr)+>{$label}</button> } };
//! # }
//!
//! # #[component(js)]
//! # pub fn CartLine() -> impl Render {
//! #     html! { <li><RemoveButton /></li> }
//! # }
//!
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Render {
//!     control!(("Remove"): on:my-event={js::remove(scope)})
//! }
//! ```
//!
//! A nested component declares its own root; its call makes no demand on the outer script:
//!
//! ```
//! use corten::prelude::*;
//! # #[corten::script::event]
//! # pub struct RowToggled {
//! #     pub id: String,
//! #     pub selected: bool,
//! # }
//!
//! #[component(js)]
//! pub fn CartLine() -> impl Render {
//!     html! { <li><Stock /></li> }
//! }
//!
//! #[component(js = CartLine)]
//! fn Stock() -> impl Render {
//!     #[component(js)]
//!     fn StockGrid() -> impl Render {
//!         let grid = refs();
//!         html! { <div ref={grid} on:x-y={js::clear(scope)}></div> }
//!     }
//!     html! { <StockGrid /> }
//! }
//! # fn main() {
//! # let html = CartLine {}.to_html();
//! # assert!(html.starts_with(r#"<li><div data-scope="stock-grid""#), "{html}");
//! # }
//! ```
//!
//! A shared handler needs a root **here**, even in a nested definition, through a
//! macro and under another name for `html!`:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//! use corten::html as markup;
//! corten::script::script!(mod shared = "cart_line.js");
//! macro_rules! button {
//!     () => { markup! { <button on:click={shared::remove(scope)}></button> } };
//! }
//! #[component(root)]
//! fn Outer() -> impl Render {
//!     #[component]
//!     fn Inner() -> impl Render {
//!         let child = button!();
//!         html! { <div>{child}</div> }
//!     }
//!     html! { <section><Inner /></section> }
//! }
//! ```
//!
//! A component body cannot rebind `corten`. Use `::corten::...` or rename the import:
//!
//! ```compile_fail
//! use corten::prelude::*;
//! corten::script::script!(mod shared = "cart_line.js");
//! #[component]
//! fn Panel() -> impl Render {
//!     use ::corten; // error: a component body cannot rebind `corten`
//!     corten::html! { <button on:click={shared::remove(scope)}></button> }
//! }
//! ```
//!
//! The same applies to grouped imports and aliases in nested blocks:
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     { use ::corten::{{self}, Render}; }
//!     ::corten::html! { <button></button> }
//! }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     { use std::{fmt, io as corten}; }
//!     ::corten::html! { <button></button> }
//! }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     extern crate core as corten;
//!     "Panel"
//! }
//! ```
//!
//! A module or type with that name would redirect the same path:
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     mod corten {}
//!     "Panel"
//! }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     struct corten;
//!     "Panel"
//! }
//! ```
//!
//! Absolute paths, renamed imports and value names do not hide the component's declaration:
//!
//! ```
//! use corten::prelude::*;
//! #[component]
//! fn Panel() -> impl Render {
//!     use ::corten::{self as framework, html as markup};
//!     fn corten() -> &'static str { "Save" }
//!     let corten = corten();
//!     let label = markup! { <span>{corten}</span> };
//!     let button = framework::html! { <button>{label}</button> };
//!     ::corten::html! { <section>{button}</section> }
//! }
//! assert_eq!(Panel {}.to_html(), "<section><button><span>Save</span></button></section>");
//! ```
//!
//! Both alternatives of a function pointer must accept the argument. The owner's
//! root suffices for its own handler, not for the shared one. Add `root` to `Part`:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//! # struct Options;
//! corten::script::script!(mod shared = "script/shared.js");
//! #[component(js, root)]
//! fn CartLine() -> impl Render { html! { <li></li> } }
//! #[component(js = CartLine)]
//! fn Part(own: bool) -> impl Render {
//!     let run: fn(_) -> _ = if own { js::remove } else { shared::run };
//!     html! { <button on:click={run(scope)}></button> }
//! }
//! # fn main() {}
//! ```
//!
//! The owner stays marked even when its own button is absent. The replacement
//! addresses that owner by name across a nested root, with or without the button:
//!
//! ```
//! use corten::{prelude::*, Mode};
//! #[derive(Id)] struct ActionId;
//! #[component(root)]
//! fn Pane(children: impl Render) -> impl Render {
//!     html! { <section>{children}</section> }
//! }
//! #[component(js, root)]
//! fn CartLine(show: bool) -> impl Render {
//!     html! {
//!         <article>
//!             if show { <button on:click={js::remove(scope)}></button> }
//!             <Pane><button id={ActionId}></button></Pane>
//!         </article>
//!     }
//! }
//! #[component(js = CartLine)]
//! fn RemoveButton() -> impl Patch {
//!     html! { <button id={ActionId} on:click={(js::remove)(scope)}></button> }
//! }
//! # #[corten::routes] mod url { #[route("/", get=home, post=replace)] pub struct Home; }
//! # async fn home(req: Req) -> HtmlResult {
//! #     req.page(html! { <html><head><title>"Order"</title><Corten /></head>
//! #         <body><main><CartLine show={false} /></main></body></html> })
//! # }
//! # async fn replace(req: Req) -> HtmlResult {
//! #     req.patch_or(RemoveButton {}, || async { req.redirect(&url::Home) }).await
//! # }
//! # fn main() { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
//! for show in [false, true] {
//!     let line = CartLine { show }.to_html();
//!     assert!(line.starts_with(r#"<article data-scope="cart-line">"#));
//!     assert_eq!(line.contains("cart_line.remove($c)"), show);
//! }
//! # let app = App::new(url::router()).components(&[CartLine]).test();
//! # let first = app.get(&url::Home).await;
//! # assert_eq!(first.status(), 200);
//! # assert!(first.text().contains(&CartLine { show: false }.to_html()));
//! # let patch = app.post(&url::Home).mode(Mode::Action).await;
//! # assert_eq!(patch.status(), 200);
//! # assert!(patch.text().contains("cart_line.remove($c/cart-line)"));
//! # }); }
//! ```
//!
//! A declaration needs one local element, not two siblings or a child component:
//!
//! ```compile_fail
//! use corten::prelude::*;
//! #[component(root)]
//! fn Pair() -> impl Render { html! { <div></div><div></div> } }
//! ```
//!
//! The owner has a script, or `js = Owner` does not compile:
//!
//! ```compile_fail,E0432
//! use corten::prelude::*;
//!
//! #[component]
//! fn Plain() -> impl Render {
//!     html! { <li></li> }
//! }
//!
//! #[component(js = Plain)]
//! fn Part() -> impl Render {
//!     html! { <span></span> }
//! }
//! ```
//!
//! A script is served by its name (`scripts/cart_line.js`), so two components with one name in
//! different modules of one crate fail to compile, rather than the app when it starts. `cargo
//! check` reports it too: E0428 at both components, naming `corten__two_scripts_are__cart_line`.
//! In two crates, the program fails to link on every platform and profile once it uses both:
//!
//! ```compile_fail,E0428
//! mod orders {
//!     use corten::prelude::*;
//!     #[component(js)]
//!     pub fn CartLine() -> impl Render {
//!         html! { <li></li> }
//!     }
//! }
//! mod returns {
//!     use corten::prelude::*;
//!     #[component(js)]
//!     pub fn CartLine() -> impl Render {
//!         html! { <li></li> }
//!     }
//! }
//! fn main() {
//!     let _ = (orders::CartLine, returns::CartLine);
//! }
//! ```
//!
//! The same holds for a typed event (`#[event]`): `corten/events` exports one class of a name and
//! the page dispatches one event of a name, so two `RowToggled`s fail to build
//! (`corten__two_events_are__RowToggled`):
//!
//! ```compile_fail,E0428
//! mod orders {
//!     #[corten::script::event]
//!     pub struct RowToggled {
//!         pub id: String,
//!     }
//! }
//! mod returns {
//!     #[corten::script::event]
//!     pub struct RowToggled {
//!         pub id: u32,
//!     }
//! }
//! fn main() {
//!     let _ = (orders::RowToggled, returns::RowToggled);
//! }
//! ```
//!
//! and so do two classes whose events have one name, `UrlChanged` and `URLChanged` (both
//! `url-changed` on the page, `corten__two_events_named__url_changed`):
//!
//! ```compile_fail,E0428
//! #[corten::script::event]
//! pub struct UrlChanged {
//!     pub to: String,
//! }
//! #[corten::script::event]
//! pub struct URLChanged {
//!     pub to: String,
//! }
//! fn main() {
//!     let _ = (UrlChanged { to: String::new() }, URLChanged { to: String::new() });
//! }
//! ```
//!
//! A typed event is named apart from the browser's and the runtime's (`KeyboardEvent`,
//! `CortenError`, `CortenNotice`), since a handler's `@param` naming one of those is checked as
//! that event:
//!
//! ```compile_fail
//! #[corten::script::event]
//! pub struct CortenError {
//!     pub status: u16,
//! }
//! fn main() {}
//! ```
//!
//! A feed's URL carries the feed's rows to the script. The route names them (`rows = Level`),
//! its handler answers with them (`FeedResponse<Level>`), and the handler parameter that takes the
//! route is a `FeedUrl<Level>` (from `corten`; `Level` is the Rust type of that name in the
//! component's module, imported in the script from the generated `types/app` declarations),
//! from which `subscribe()` takes the row type:
//!
//! ```
//! # #[cfg(feature = "feed")]
//! # mod app {
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String, qty: u32 }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> {
//!     feed.snapshot()
//! }
//!
//! // level_feed.js: @param {FeedUrl<Level>} feed
//! #[component(js)]
//! pub fn LevelFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Levels, signal)}></tbody></table> }
//! }
//! # }
//! # fn main() {
//! # use corten::prelude::*;
//! # #[cfg(feature = "feed")]
//! assert!(app::LevelFeed {}.to_html().contains(r#"level_feed.follow(@body,"/feed/levels",$s)"#));
//! # }
//! ```
//!
//! What does not compile:
//!
//! A feed whose route does not name its rows:
//!
//! ```compile_fail
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String }
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Stock { #[row(id)] id: String }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//!
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A handler that answers with other rows than its route names:
//!
//! ```compile_fail
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String }
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Stock { #[row(id)] id: String }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = Stock)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//!
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A route passed for a `FeedUrl<Level>` that is not a feed of `Level` rows (`url::Home` serves a
//! page):
//!
//! ```compile_fail
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String }
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Stock { #[row(id)] id: String }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/", get = home)]
//!     pub struct Home;
//!     #[route("/feed/levels", get = levels, rows = Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//! async fn home() -> &'static str { "home" }
//!
//! #[component(js)]
//! fn LevelFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Home, signal)}></tbody></table> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A feed of another type with the same name (`stock::Level`, where the component's `Level` is
//! this module's):
//!
//! ```compile_fail
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String, qty: u32 }
//! mod stock {
//!     #[derive(Clone, serde::Serialize, corten::feed::Row)]
//!     pub struct Level { #[row(id)] pub id: String, pub name: String }
//! }
//!
//! #[corten::routes(state = Feed<stock::Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = stock::Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<stock::Level>>) -> FeedResponse<stock::Level> { feed.snapshot() }
//!
//! #[component(js)]
//! fn LevelFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Levels, signal)}></tbody></table> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A `Level` the script declares itself (`local_feed.js`:
//! `/** @typedef {{ id: string, invented: boolean }} Level */`) does not compile, even when
//! the route names the Rust `Level`: its shape is not the server's generated declaration.
//!
#![cfg_attr(feature = "feed", doc = "```compile_fail")]
#![cfg_attr(not(feature = "feed"), doc = "```ignore")]
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String, qty: u32 }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//!
//! #[component(js)]
//! pub fn LocalFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Levels, signal)}></tbody></table> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! Nor does a `Level` imported from another module than the generated declarations
//! (`foreign_feed.js`: `/** @import { Level } from "./local_feed.js" */`):
//!
#![cfg_attr(feature = "feed", doc = "```compile_fail")]
#![cfg_attr(not(feature = "feed"), doc = "```ignore")]
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String, qty: u32 }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//!
//! #[component(js)]
//! pub fn ForeignFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Levels, signal)}></tbody></table> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! Nor does a `Level` the script never declares (`undeclared_feed.js`: `FeedUrl<Level>` with no
//! typedef or import of `Level`):
//!
#![cfg_attr(feature = "feed", doc = "```compile_fail")]
#![cfg_attr(not(feature = "feed"), doc = "```ignore")]
//! use corten::{feed::{Feed, FeedResponse, Row}, prelude::*};
//!
//! #[derive(Clone, serde::Serialize, Row)]
//! pub struct Level { #[row(id)] id: String, qty: u32 }
//!
//! #[corten::routes(state = Feed<Level>)]
//! pub mod url {
//!     #[route("/feed/levels", get = levels, rows = Level)]
//!     pub struct Levels;
//! }
//!
//! async fn levels(State(feed): State<Feed<Level>>) -> FeedResponse<Level> { feed.snapshot() }
//!
//! #[component(js)]
//! pub fn UndeclaredFeed() -> impl Render {
//!     let body = refs();
//!     html! { <table><tbody ref={body} on:connect={js::follow(body, url::Levels, signal)}></tbody></table> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A screen's URL carries the screen's data to the script the same way. The route names it
//! (`data = SetListing`), its `get` handler answers with it (`HtmlResult<Screen<SetListing>>`,
//! which only `req.screen` makes, given a `SetListing`), and the handler parameter that takes the
//! route is a `ScreenUrl<SetListing>` (from `corten/read`), from which `read()` takes the data's
//! type:
//!
//! ```
//! # #[cfg(feature = "json")]
//! # mod app {
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! pub struct SetListing { name: String, products: Vec<String> }
//!
//! #[corten::routes]
//! pub mod url {
//!     #[route("/sets/{set}", get = set, data = SetListing)]
//!     pub struct Set<'a> { pub set: &'a str }
//! }
//!
//! async fn set(req: Req, Params(at): Params<url::Set<'_>>) -> HtmlResult<corten::Screen<SetListing>> {
//!     let listing = SetListing { name: at.set.to_string(), products: Vec::new() };
//!     req.screen(&listing, html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> })
//! }
//!
//! // set_reader.js: @param {ScreenUrl<SetListing>} set
//! #[component(js)]
//! pub fn SetReader() -> impl Render {
//!     let out = refs();
//!     html! { <output ref={out} on:connect={js::show(out, url::Set { set: "m21" }, signal)}></output> }
//! }
//! # }
//! # fn main() {
//! # use corten::prelude::*;
//! # #[cfg(feature = "json")]
//! assert!(app::SetReader {}.to_html().contains(r#"set_reader.show(@out,"/sets/m21",$s)"#));
//! # }
//! ```
//!
//! A route passed for a `ScreenUrl<SetListing>` that does not say its data is a `SetListing`
//! (`url::Home` answers a page):
//!
#![cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! pub struct SetListing { name: String, products: Vec<String> }
//!
//! #[corten::routes]
//! pub mod url {
//!     #[route("/", get = home)]
//!     pub struct Home;
//! }
//!
//! async fn home(req: Req) -> HtmlResult {
//!     req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> })
//! }
//!
//! #[component(js)]
//! fn SetReader() -> impl Render {
//!     let out = refs();
//!     html! { <output ref={out} on:connect={js::show(out, url::Home, signal)}></output> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A screen of other data with the same name (`order::SetListing`, where the component's
//! `SetListing` is this module's):
//!
#![cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! pub struct SetListing { name: String, products: Vec<String> }
//! mod order {
//!     #[derive(corten::ToJson)]
//!     pub struct SetListing { pub id: String }
//! }
//!
//! #[corten::routes]
//! pub mod url {
//!     #[route("/sets", get = sets, data = order::SetListing)]
//!     pub struct Sets;
//! }
//!
//! async fn sets(req: Req) -> HtmlResult<corten::Screen<order::SetListing>> {
//!     let listing = order::SetListing { id: "7".into() };
//!     req.screen(&listing, html! { <html><head><title>"Sets"</title><Corten /></head><body><main>"Sets"</main></body></html> })
//! }
//!
//! #[component(js)]
//! fn SetReader() -> impl Render {
//!     let out = refs();
//!     html! { <output ref={out} on:connect={js::show(out, url::Sets, signal)}></output> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A `SetListing` the script declares itself (`local_reader.js`:
//! `/** @typedef {{ name: string, products: string[] }} SetListing */`), where `set_reader.js`
//! names the one `corten::types` writes, for the same route as above:
//!
#![cfg_attr(feature = "json", doc = "```compile_fail")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! pub struct SetListing { name: String, products: Vec<String> }
//!
//! #[corten::routes]
//! pub mod url {
//!     #[route("/sets/{set}", get = set, data = SetListing)]
//!     pub struct Set<'a> { pub set: &'a str }
//! }
//!
//! async fn set(req: Req, Params(at): Params<url::Set<'_>>) -> HtmlResult<corten::Screen<SetListing>> {
//!     let listing = SetListing { name: at.set.to_string(), products: Vec::new() };
//!     req.screen(&listing, html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> })
//! }
//!
//! // local_reader.js: @typedef {{ name: string, products: string[] }} SetListing
//! #[component(js)]
//! pub fn LocalReader() -> impl Render {
//!     let out = refs();
//!     html! { <output ref={out} on:connect={js::show(out, url::Set { set: "m21" }, signal)}></output> }
//! }
//! # fn main() { let _ = url::router; }
//! ```
//!
//! A screen's route says `data` alone: its `get` answers a screen, not a patch the runtime
//! applies (`patches`) nor a feed's rows (`rows`), so the routes module refuses either beside
//! it, saying so.
//!
//! A ref on an element the handler does not take (`enable` takes a `<button>`):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     let save = refs();
//!     html! { <li><input ref={save} on:input={js::enable(save)}></li> }
//! }
//! ```
//!
//! A handler the script does not export:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     let save = refs();
//!     html! { <li><button ref={save} on:click={js::enabel(save)}></button></li> }
//! }
//! ```
//!
//! A value of the wrong type (`name` is a `string`):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     let dialog = refs();
//!     html! { <li><button on:click={js::confirm(event, dialog, quantity)}></button><dialog ref={dialog}></dialog></li> }
//! }
//! ```
//!
//! A ref or handler written as text:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     html! { <li><button ref="save"></button></li> }
//! }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine<'a>(name: &'a str, quantity: u32) -> impl Render {
//!     html! { <li><button data-on="click:cart_line.enable(@save)"></button></li> }
//! }
//! ```
//!
//! A handler for an event anywhere on the page is typed by that event, as on the element
//! (`shortcut` takes a `KeyboardEvent`):
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:keydown={js::shortcut(event, target)}></li> }
//! }
//! # fn main() {
//! assert!(CartLine {}.to_html().contains(r#"data-on='document.keydown:cart_line.shortcut($e,$t)'"#));
//! # }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:click={js::shortcut(event, target)}></li> }
//! }
//! # fn main() {}
//! ```
//!
//! The runtime's own events are named with a colon: `corten:error` on a `data-patch` form whose
//! submit got no answer it can draw (it bubbles, so `on:document:corten:error` hears every form's),
//! and `corten:notice` on the document for a redirect's notice the page did not draw, which only
//! `on:document:corten:notice` hears. A handler takes them as `@param {CortenError} event` and
//! `@param {CortenNotice} event`, which `corten` declares (`/** @import { CortenError } from
//! "corten" */`): `CustomEvent`s whose `detail` is `{ status: number, error?: unknown }` and
//! `{ message: string }`, so the script reads it as the runtime writes it and `tsc` checks that:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:corten:error={js::failed(event, target)}></form></li> }
//! }
//! # fn main() {
//! assert!(CartLine {}.to_html().contains(r#"data-on='corten:error:cart_line.failed($e,$t)'"#));
//! # }
//! ```
//!
//! A handler for another event does not take it (`shortcut` takes a `KeyboardEvent`):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:corten:error={js::shortcut(event, target)}><form></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! Nor does a `CortenError` handler take another event, or the `signal`:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:click={js::failed(event, target)}></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:submit={js::failed(signal, target)}></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A handler that types an event's `detail` itself (`CustomEvent<{ status: number }>`) is checked
//! as a `CustomEvent`: it takes `corten:error`, and not a click:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:corten:error={js::sent(event)}></form></li> }
//! }
//! # fn main() { let _ = CartLine {}.to_html(); }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><button on:click={js::sent(event)}>"Send"</button></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A `CortenNotice` handler takes `corten:notice`, not `corten:error`:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:corten:notice={js::said(event)}></li> }
//! }
//! # fn main() { let _ = CartLine {}.to_html(); }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:corten:error={js::said(event)}></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! `corten:progress` is a `data-patch` form's upload progress: while a multipart write is sent, the
//! form gets the browser's `ProgressEvent` (`loaded`, `total`, `lengthComputable`, counting the
//! whole request's body), and a page with such a form loads the upload module that sends it. It
//! does not bubble, so it is heard on the `<form>` alone:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! {
//!         <li><form data-patch method="post" enctype="multipart/form-data" on:corten:progress={js::progressed(event, bar)}>
//!             <progress ref={bar}></progress>
//!         </form></li>
//!     }
//! }
//! # fn main() {
//! assert!(CartLine {}.to_html().contains(r#"corten:progress:cart_line.progressed($e,"#));
//! # }
//! ```
//!
//! A `ProgressEvent` handler takes nothing else, and another event's handler does not take it:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! { <li><form on:submit={js::progressed(event, bar)}><progress ref={bar}></progress></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form data-patch method="post" enctype="multipart/form-data" on:corten:progress={js::failed(event, target)}></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! Nor is it heard on a form the runtime sends without it (one without `data-patch`, a GET form, or
//! one whose body is not `multipart/form-data`), on another element, or on the document:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! {
//!         <li><form method="post" enctype="multipart/form-data" on:corten:progress={js::progressed(event, bar)}>
//!             <progress ref={bar}></progress>
//!         </form></li>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! {
//!         <li><form data-patch method="get" enctype="multipart/form-data" on:corten:progress={js::progressed(event, bar)}>
//!             <progress ref={bar}></progress>
//!         </form></li>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! {
//!         <li><form data-patch method="dialog" enctype="multipart/form-data" on:corten:progress={js::progressed(event, bar)}>
//!             <progress ref={bar}></progress>
//!         </form></li>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! {
//!         <li><form data-patch method="post" on:corten:progress={js::progressed(event, bar)}>
//!             <progress ref={bar}></progress>
//!         </form></li>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! { <li on:corten:progress={js::progressed(event, bar)}><progress ref={bar}></progress></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! { <li on:document:corten:progress={js::progressed(event, bar)}><progress ref={bar}></progress></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A browser event's handler takes it as lib.dom's `HTMLElementEventMap` types it, except where an
//! element fires a plainer one: an image's or media element's `error`, `abort`, `progress` and
//! `resize` are `Event`s (lib.dom gives them the window's and XMLHttpRequest's types). A form's
//! `formdata`, fired when its entries are read (a submit, `new FormData(form)`), is a
//! `FormDataEvent`, so a handler can change what the form sends without rebuilding the body: here
//! it leaves out blank fields, so a `GET` form's address has only the filters set. It bubbles, so
//! `on:document:formdata` hears every form's:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:formdata={js::tidy(event)}><form on:formdata={js::tidy(event)}></form></li> }
//! }
//! # fn main() {
//! let html = CartLine {}.to_html();
//! assert!(html.contains(r#"data-on='document.formdata:cart_line.tidy($e)'"#), "{html}");
//! assert!(html.contains(r#"data-on='formdata:cart_line.tidy($e)'"#), "{html}");
//! # }
//! ```
//!
//! A `FormDataEvent` handler takes no other event, and another event's handler does not take it:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><form on:click={js::tidy(event)}></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:formdata={js::shortcut(event, target)}><form></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A page's `securitypolicyviolation`, a `SecurityPolicyViolationEvent` for each thing its CSP
//! refused, bubbles to the document (probed for an image the CSP refused, fired at the document):
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:securitypolicyviolation={js::refused(event)}></li> }
//! }
//! # fn main() {
//! assert!(CartLine {}.to_html().contains(r#"data-on='document.securitypolicyviolation:cart_line.refused($e)'"#));
//! # }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:document:click={js::refused(event)}></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A media element's `progress` is a plain `Event`, so a `ProgressEvent` handler does not take it,
//! nor an `ErrorEvent` handler (the window's) an image's `error`:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let bar = refs();
//!     html! { <li><video on:progress={js::progressed(event, bar)}></video><progress ref={bar}></progress></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li><img src="https://cdn.example/a.png" alt="" on:error={js::crashed(event)}></li> }
//! }
//! # fn main() {}
//! ```
//!
//! `on:` takes no other name with a colon, so the same markup with `corten:notice` (no element
//! hears it) or any other does not compile; a component's own event is an `#[event]` type, and
//! another library's is heard by a listener its script adds:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:corten:error={js::remove(target)}><form></form></li> }
//! }
//! # fn main() {
//! assert!(CartLine {}.to_html().contains(r#"data-on='corten:error:cart_line.remove($t)'"#));
//! # }
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:corten:notice={js::remove(target)}><form></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     html! { <li on:corten:saved={js::remove(target)}><form></form></li> }
//! }
//! # fn main() {}
//! ```
//!
//! `on:document:` takes an event of the browser's that bubbles to the document: not `connect`
//! (the element's own), not `focus` (`focusin` is the one that bubbles), and not a typed event
//! (heard on an element it bubbles through):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let save = refs();
//!     html! { <li on:document:connect={js::enable(save)}><button ref={save}></button></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let save = refs();
//!     html! { <li on:document:focus={js::enable(save)}><button ref={save}></button></li> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let save = refs();
//!     html! { <li on:document:RowToggled={js::enable(save)}><button ref={save}></button></li> }
//! }
//! # fn main() {}
//! ```
//!
//! The same markup with an event that bubbles compiles, so each one above fails for its event:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CartLine() -> impl Render {
//!     let save = refs();
//!     html! { <li on:document:focusin={js::enable(save)}><button ref={save}></button></li> }
//! }
//! # fn main() {}
//! ```
//!
//! A parameter typed by a declaration `corten::types` generated (`import("../types/app").Tab`)
//! takes a value of the Rust type of that name in the component's module, so a call cannot pass
//! another value, and a renamed variant fails to build:
//!
#![cfg_attr(feature = "json", doc = "```")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(Clone, Copy, ToJson)]
//! #[serde(rename_all = "kebab-case")]
//! enum Tab { Details, Offers }
//!
//! #[component(js)]
//! fn TabBar() -> impl Render {
//!     html! { <nav on:click={js::show(target, Tab::Offers)}></nav> }
//! }
//! # fn main() {
//! assert!(TabBar {}.to_html().contains(r#"tab_bar.show($t,"offers")"#), "{}", TabBar {}.to_html());
//! # }
//! ```
//!
//! A named handler argument with a hand-written `ToJson` also needs `ToJsonSchema` when the
//! `types` feature is enabled. With only `json`, the same component compiles and renders the call:
//!
#![cfg_attr(feature = "types", doc = "```compile_fail,E0277")]
#![cfg_attr(all(feature = "json", not(feature = "types")), doc = "```")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! struct Tab;
//!
//! impl ToJson for Tab {
//!     fn write_json(&self, out: &mut Vec<u8>) {
//!         out.extend_from_slice(br#""offers""#);
//!     }
//! }
//!
//! #[component(js)]
//! fn TabBar() -> impl Render {
//!     html! { <nav on:click={js::show(target, Tab)}></nav> }
//! }
//! # fn main() {
//! assert!(TabBar {}.to_html().contains(r#"tab_bar.show($t,"offers")"#));
//! # }
//! ```
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[derive(Clone, Copy, ToJson)]
//! enum Tab { Details, Offers }
//!
//! #[component(js)]
//! fn TabBar() -> impl Render {
//!     html! { <nav on:click={js::show(target, "offers")}></nav> }
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[derive(Clone, Copy, ToJson)]
//! enum Tab { Details, Offers }
//!
//! #[component(js)]
//! fn TabBar() -> impl Render {
//!     html! { <nav on:click={js::show(target, 42)}></nav> }
//! }
//! # fn main() {}
//! ```
//!
//! A call takes as many arguments as the function has, each checked against its parameter, the
//! fourteenth as strictly as the first:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn Mixer() -> impl Render {
//!     let (a, b, c, d, e, f, g, h) = refs();
//!     html! {
//!         <div on:connect={js::start(a, b, c, d, e, f, g, h, "i", "j", "k", "l", "m", "n", "o", signal)}>
//!             <canvas ref={a}></canvas><p ref={b}></p><p ref={c}></p><button ref={d}></button>
//!             <input ref={e}><select ref={f}></select><output ref={g}></output><button ref={h}></button>
//!         </div>
//!     }
//! }
//! # fn main() {
//! assert!(Mixer {}.to_html().contains(r#"mixer.start(@a,@b,@c,@d,@e,@f,@g,@h,"i","#));
//! # }
//! ```
//!
//! Past twelve, the arguments are held in halves, each halved again past twelve, so a call of 25
//! (twelve, then six and seven) writes every argument in its place:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn Mixer() -> impl Render {
//!     let (a, b, c, d, e, f, g, h) = refs();
//!     html! {
//!         <div on:connect={js::long(a, b, c, d, e, f, g, h, "1", "2", "3", "4", "5", "6", "7", "8",
//!             "9", "10", "11", "12", "13", "14", "15", "16", signal)}>
//!             <canvas ref={a}></canvas><p ref={b}></p><p ref={c}></p><button ref={d}></button>
//!             <input ref={e}><select ref={f}></select><output ref={g}></output><button ref={h}></button>
//!         </div>
//!     }
//! }
//! # fn main() {
//! let html = Mixer {}.to_html();
//! assert!(html.contains(r#"mixer.long(@a,@b,@c,@d,@e,@f,@g,@h,"1","2","3","4","5","6","7","8","9","10","11","12","13","14","15","16",$s)"#), "{html}");
//! # }
//! ```
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn Mixer() -> impl Render {
//!     let (a, b, c, d, e, f, g, h) = refs();
//!     html! {
//!         <div on:connect={js::start(a, b, c, d, e, f, g, h, "i", "j", "k", "l", "m", 42, "o", signal)}>
//!             <canvas ref={a}></canvas><p ref={b}></p><p ref={c}></p><button ref={d}></button>
//!             <input ref={e}><select ref={f}></select><output ref={g}></output><button ref={h}></button>
//!         </div>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! A call to a handler whose parameter is a string literal union (`@param {"list" | "grid"} mode`)
//! does not compile: the parameter would take any value. Such a name is a Rust enum with a
//! generated declaration, as above. The script itself compiles, so an export that only other
//! scripts import types its parameters as it needs:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn ModeSwitch() -> impl Render {
//!     html! { <nav on:click={js::show(target, "list")}></nav> }
//! }
//! # fn main() {}
//! ```
//!
//! ```
//! use corten::prelude::*;
//!
//! // The same script, its handler not called: it compiles.
//! #[component(js)]
//! fn ModeSwitch() -> impl Render {
//!     html! { <nav></nav> }
//! }
//! # fn main() {}
//! ```
//!
//! Any other JSON shape (`{ count: number }`, `number[]`, `string | null`, a `@typedef` of plain
//! values) has no Rust type the call is checked against, so a call to its handler does not
//! compile either, whatever it passes; type the value with a generated declaration, as above:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CountBadge() -> impl Render {
//!     html! { <p on:click={js::show(target, 42)}></p> }
//! }
//! # fn main() {}
//! ```
//!
//! nor a value of the right shape, since nothing checks the shape:
//!
#![cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! struct Count { count: u32 }
//!
//! #[component(js)]
//! fn CountBadge() -> impl Render {
//!     html! { <p on:click={js::show(target, Count { count: 3 })}></p> }
//! }
//! # fn main() {}
//! ```
//!
//! nor through a `@typedef` of plain values (`counted` takes a `Count`, `{ count: number }`):
//!
#![cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[derive(ToJson)]
//! struct Count { count: u32 }
//!
//! #[component(js)]
//! fn CountBadge() -> impl Render {
//!     html! { <p on:click={js::counted(target, Count { count: 3 })}></p> }
//! }
//! # fn main() {}
//! ```
//!
//! nor a group with a field of such a type (`tally` takes a `Badge`, whose `ids` is `number[]`):
//!
#![cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CountBadge() -> impl Render {
//!     let out = refs();
//!     let badge = js::Badge { out, ids: [1, 2] };
//!     html! { <p on:click={js::tally(badge)}><output ref={out}></output></p> }
//! }
//! # fn main() {}
//! ```
//!
//! A parameter typed `unknown` claims nothing the call does not check: it takes any `ToJson`
//! value, and the script narrows it before using it:
//!
#![cfg_attr(feature = "json", doc = "```")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn CountBadge() -> impl Render {
//!     html! { <p on:click={js::raw(target, 42)}></p> }
//! }
//! # fn main() {
//! assert!(CountBadge {}.to_html().contains("count_badge.raw($t,42)"), "{}", CountBadge {}.to_html());
//! # }
//! ```
//!
//! A typed event's handler on another event (`toggled` takes a `RowToggled`, a click is a
//! `MouseEvent`):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[corten::script::event]
//! pub struct RowToggled {
//!     pub id: String,
//!     pub selected: bool,
//! }
//!
//! #[component(js)]
//! fn StockGrid() -> impl Render {
//!     let (row, count) = refs();
//!     let sel = js::Selection { rows: row, count };
//!     html! {
//!         <table>
//!             <tbody on:click={js::toggled(event, sel)}><tr ref={row}></tr></tbody>
//!             <caption><output ref={count}></output></caption>
//!         </table>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! The same with the class imported for its type alone (`/** @import { RowToggled } from
//! "corten/events" */`, `toggle_note.js`):
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[corten::script::event]
//! pub struct RowToggled {
//!     pub id: String,
//!     pub selected: bool,
//! }
//!
//! #[component(js)]
//! fn ToggleNote() -> impl Render {
//!     html! { <p on:click={js::toggled(event, target)}></p> }
//! }
//! # fn main() {}
//! ```
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::script::event]
//! pub struct RowToggled {
//!     pub id: String,
//!     pub selected: bool,
//! }
//!
//! #[component(js)]
//! fn ToggleNote() -> impl Render {
//!     html! { <p on:RowToggled={js::toggled(event, target)}></p> }
//! }
//! # fn main() {}
//! ```
//!
//! A script that imports an event its component's module does not have: the event is served
//! with the script, so it is the Rust `#[event]` in scope (`stock_grid.js` imports `RowToggled`):
//!
//! ```compile_fail,E0425
//! use corten::prelude::*;
//!
//! #[component(js)]
//! fn StockGrid() -> impl Render {
//!     let (row, count) = refs();
//!     let sel = js::Selection { rows: row, count };
//!     html! {
//!         <table>
//!             <tbody on:click={js::toggle(row.closest(), sel)}><tr ref={row}></tr></tbody>
//!             <caption><output ref={count}></output></caption>
//!         </table>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! A group field on the wrong element (`count` is an `<output>`):
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! #[corten::script::event]
//! pub struct RowToggled {
//!     pub id: String,
//!     pub selected: bool,
//! }
//!
//! #[component(js)]
//! fn StockGrid() -> impl Render {
//!     let (row, count) = refs();
//!     let sel = js::Selection { rows: row, count };
//!     html! {
//!         <table>
//!             <tbody on:click={js::toggle(row.closest(), sel)}><tr ref={row}></tr></tbody>
//!             <caption><span ref={count}></span></caption>
//!         </table>
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! State kept in a `script!` module, which components share (`keep` is one component's, in its
//! own script):
//!
//! ```compile_fail
//! corten::script::script!(mod tally = "script/tally.js");
//! # fn main() {}
//! ```
//!
//! and refs outside a component's body:
//!
//! ```compile_fail
//! use corten::prelude::*;
//!
//! fn helper() -> Ref {
//!     refs()
//! }
//! ```

use std::{
    cell::{Cell, RefCell},
    marker::PhantomData,
};

pub use corten_macros::{event, script};
pub use runtime::{Runtime, HANDLERS_EXPORTS};

use crate::Component;

mod runtime;

/// A script module: the handlers of a `#[component(js)]` or a [`script!`] module.
#[derive(Clone, Copy, Debug)]
pub struct Script {
    /// The module's name in the page, its file's stem: `"cart_line"`.
    pub name: &'static str,
    /// The file, next to the component: `"cart_line.js"`.
    pub file: &'static str,
    /// Its source as the browser receives it, compiled into the binary: the file without its
    /// comments, each line where it was (a licence comment, `/*! .. */` or `//! ..`, stays, as
    /// does `//# sourceMappingURL=`).
    pub source: &'static str,
    /// The functions it exports, which the markup may call.
    pub handlers: &'static [&'static str],
    /// The typed events (`#[event]`) it imports from `corten/events` when it runs. They are
    /// served with it, so an app that lists the script's component has them without listing them.
    pub events: &'static [crate::Component],
    /// The script modules of its directory it imports (`import { load } from "./stripe.js"` is
    /// `"stripe"`): a page that loads it preloads them, and the app must list them.
    pub imports: &'static [&'static str],
    /// The names, declaration paths and schemas of its checked handler argument types.
    #[cfg(feature = "types")]
    #[doc(hidden)]
    pub types: &'static [__private::HandlerType],
}

/// Builds a script literal with the offline metadata only when Corten has the types feature.
#[cfg(feature = "types")]
#[doc(hidden)]
#[macro_export]
macro_rules! __script_literal {
    ({ $($fields:tt)* }, $types:expr) => {
        $crate::script::Script { $($fields)* types: $types }
    };
}

/// Builds a script literal without offline metadata when Corten lacks the types feature.
#[cfg(not(feature = "types"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __script_literal {
    ({ $($fields:tt)* }, $types:expr) => {
        $crate::script::Script { $($fields)* }
    };
}

/// A typed DOM event, from [`event`]: its name in the page and its fields, for the class the
/// browser imports from `corten/events`.
#[derive(Clone, Copy, Debug)]
pub struct EventDef {
    /// The Rust name, also the JavaScript class: `"RowToggled"`.
    pub class: &'static str,
    /// The event's type in the page: `"row-toggled"`.
    pub name: &'static str,
    /// The fields, in order.
    pub fields: &'static [Field],
}

/// A field of an [`EventDef`].
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    #[doc(hidden)]
    pub ts: crate::script::__private::TsType,
}

/// What `#[component(view)]` generates: a class whose properties are the component's holes (a
/// parameter that is the whole text of an element, a whole attribute or a class switch), read from and
/// written to the page. Scripts import it from `corten/views`.
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Row<'a>(id: u32, label: &'a str, selected: bool) -> impl Render {
///     html! {
///         <tr key={id} data-selected={selected}>
///             <td>{id}</td>
///             <td><a>{label}</a></td>
///         </tr>
///     }
/// }
///
/// # fn main() {
/// let view = Row.view.unwrap();
/// assert_eq!(view.class, "Row");
/// // `row.label = "x"` writes the link's text; `row.selected = true` adds the attribute.
/// assert!(view.js.contains("set label(v) { text(this.el.firstElementChild.nextElementSibling.firstElementChild, v); }"));
/// assert!(view.js.contains(r#"set selected(v) { this.el.toggleAttribute("data-selected", v); }"#));
/// assert!(view.ts.contains("label: string;") && view.ts.contains("id: number;"));
/// // `key={id}` keys the rows.
/// assert!(view.js.contains(r#"static key(el) { return el.getAttribute("data-key") ?? ""; }"#));
/// # }
/// ```
///
/// A boolean switches one class. Use the component's own constant, or a fixed outside name
/// (`class={hot.then_some("danger")}`). Handlers write the boolean, not the class name.
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view, css)]
/// fn BadgeList(hot: bool) -> impl Render {
///     html! { <ul class={hot.then_some(Hot)}></ul> }
/// }
///
/// # fn main() {
/// assert_eq!(BadgeList { hot: true }.to_html(), r#"<ul class="badge-list__hot"></ul>"#);
/// assert_eq!(BadgeList { hot: false }.to_html(), "<ul></ul>");
/// let view = BadgeList.view.unwrap();
/// assert!(view.js.contains(r#"this.el.classList.contains("badge-list__hot")"#));
/// assert!(view.ts.contains("hot: boolean;"));
/// # }
/// ```
///
/// A name in the component's sheet is not an outside class, even inside `then_some`:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view, css)]
/// fn BadgeList(hot: bool, count: u32) -> impl Render {
///     html! { <span class={hot.then_some("hot")}>{count}</span> }
/// }
/// ```
///
/// An arbitrary class name is not a hole:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Row<'a>(name: &'a str) -> impl Render {
///     html! { <tr class={name}></tr> }
/// }
/// ```
///
/// Nor is a switch to a name read at run time (`on.then_some(name)`): the server renders it, but
/// a script could not tell which class it switches, so `on` is no property. The switch is a
/// `bool`:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view, css)]
/// fn BadgeList(hot: u32, count: u32) -> impl Render {
///     html! { <ul class={hot.then_some(Hot)}><li>{count}</li></ul> }
/// }
/// ```
///
/// A hole on a `<form>` is read and written through Element's own members, since a form's
/// controls' names shadow its own (`<button name="remove">` is `form.remove`):
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Line(id: u32, busy: bool) -> impl Render {
///     html! {
///         <form key={id} data-busy={busy}>
///             <button name="remove">"Remove"</button>
///         </form>
///     }
/// }
///
/// # fn main() {
/// let js = Line.view.unwrap().js;
/// assert!(js.contains(r#"Element.prototype.hasAttribute.call(this.el, "data-busy")"#), "{js}");
/// assert!(js.contains(r#"set busy(v) { Element.prototype.toggleAttribute.call(this.el, "data-busy", v); }"#), "{js}");
/// assert!(js.contains(r#"if (Element.prototype.hasAttribute.call(el, "data-busy") !== data.busy) Element.prototype.toggleAttribute.call(el, "data-busy", data.busy);"#), "{js}");
/// assert!(js.contains(r#"static key(el) { return Element.prototype.getAttribute.call(el, "data-key") ?? ""; }"#), "{js}");
/// # }
/// ```
///
/// So is a path that starts from a `<form>`, into it or past it, and a form's whole text: a
/// control named `firstElementChild`, `nextElementSibling` or `textContent`, in the form or joined
/// to it by `form=`, is the form's member of that name. Steps from every other element keep the
/// property:
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Notes<'a>(label: &'a str, note: &'a str, text: &'a str) -> impl Render {
///     html! {
///         <div>
///             <form><p><span>{label}</span></p></form>
///             <p>{note}</p>
///             <form>{text}</form>
///         </div>
///     }
/// }
///
/// # fn main() {
/// let js = Notes.view.unwrap().js;
/// let first = r#"Reflect.get(Element.prototype, "firstElementChild", this.el.firstElementChild)"#;
/// assert!(js.contains(&format!("get label() {{ return {first}.firstElementChild.textContent; }}")), "{js}");
/// let past = r#"Reflect.get(Element.prototype, "nextElementSibling", this.el.firstElementChild)"#;
/// assert!(js.contains(&format!("get note() {{ return {past}.textContent; }}")), "{js}");
/// assert!(js.contains(&format!(r#"get text() {{ return Reflect.get(Node.prototype, "textContent", {past}.nextElementSibling); }}"#)), "{js}");
/// assert!(js.contains(&format!("set text(v) {{ text({past}.nextElementSibling, v); }}")), "{js}");
/// # }
/// ```
///
/// An `<input>`'s `value` and `checked` are what it shows now, which the user changes: the view
/// reads and writes them as properties (and writes the default a form reset goes back to).
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Line(qty: u32, gift: bool) -> impl Render {
///     html! {
///         <li><input name="qty" value={qty}><input type="checkbox" checked={gift}></li>
///     }
/// }
///
/// # fn main() {
/// let view = Line.view.unwrap();
/// assert!(view.js.contains("get qty() { return Number(this.el.firstElementChild.value); }"));
/// assert!(view.js.contains("set qty(v) { value(this.el.firstElementChild, String(v)); }"));
/// assert!(view.js.contains("get gift() { return this.el.firstElementChild.nextElementSibling.checked; }"));
/// # }
/// ```
///
/// A `bool` is the word `true` or `false` in a `value`, on any element, as `html!` writes it there,
/// and a boolean in the view. In every other attribute it is the attribute, there or not.
///
/// A number property is a JavaScript number in the page, so debug builds stop a value past 2^53
/// (`Order { id: u64::MAX }` panics), as they do for a handler's number argument:
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Order(id: u64) -> impl Render {
///     html! { <b>{id}</b> }
/// }
///
/// # fn main() {
/// assert_eq!(Order { id: (1 << 53) - 1 }.to_html(), "<b>9007199254740991</b>");
/// # }
/// ```
///
/// A view needs one root element and at least one hole:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Pair<'a>(a: &'a str) -> impl Render {
///     html! { <b>{a}</b><i>"x"</i> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// // `label` is part of a longer text, so a script could not write it alone.
/// #[component(view)]
/// fn Label<'a>(label: &'a str) -> impl Render {
///     html! { <p>"Label: "{label}</p> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// // A view's key is one of its parameters, alone.
/// #[component(view)]
/// fn Keyed<'a>(id: &'a str, label: &'a str) -> impl Render {
///     html! { <li key={id.len()}><b>{label}</b>" #"{id}</li> }
/// }
/// ```
///
/// A key the markup also shows outside its holes (here in a longer text) makes a view whose rows
/// the server makes: its class has `key` but no `keyOf`, so `rows()` cannot `push` or `replace`.
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Line<'a>(id: &'a str, label: &'a str) -> impl Render {
///     html! { <li key={id}><b>{label}</b>" #"{id}</li> }
/// }
///
/// # fn main() {
/// let view = Line.view.expect("a view");
/// assert!(view.js.contains("static key(el)") && !view.js.contains("keyOf"), "{}", view.js);
/// # }
/// ```
///
/// A property that is screen state rather than the row's data (which row is selected) is marked
/// `#[local]`: it lives on the row's element. The server still renders it from the prop and the
/// view keeps its getter and setter, but `fill` does not write it and the data type refuses it
/// (`selected?: never`), so data that carries it does not compile rather than lose it. A row that
/// `push` or `replace` makes is a clone of the template and shows the template's value; a row
/// already on the page that `replace` keeps keeps its own.
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// pub fn Row<'a>(id: u32, label: &'a str, #[local] selected: bool) -> impl Render {
///     html! {
///         <tr key={id} class={selected.then_some("danger")}>
///             <td>{id}</td>
///             <td>{label}</td>
///         </tr>
///     }
/// }
///
/// # fn main() {
/// assert_eq!(Row { id: 1, label: "a", selected: true }.to_html(), r#"<tr data-key="1" class="danger"><td>1</td><td>a</td></tr>"#);
/// let view = Row.view.unwrap();
/// assert!(view.js.contains("set selected(v) {"), "{}", view.js);
/// assert!(!view.js.contains("data.selected"), "fill leaves it alone: {}", view.js);
/// let data = "{ id: number; label: string; selected?: never }";
/// assert!(view.ts.contains(&format!("static fill(el: Element, data: {data}): void;")), "{}", view.ts);
/// assert!(view.ts.contains(&format!("static keyOf(data: {data}): string;")), "{}", view.ts);
/// assert!(view.ts.contains("    selected: boolean;\n"), "{}", view.ts);
/// # }
/// ```
///
/// `#[local]` marks a property: a parameter that is no hole is refused, as is the key, which a new
/// row's data gives it, the attribute on a component that is not a view, the attribute written
/// twice, and arguments to it.
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Row<'a>(id: u32, #[local] label: &'a str) -> impl Render {
///     html! { <tr key={id}><td>{id}</td><td>"Label: "{label}</td></tr> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Row<'a>(#[local] id: u32, label: &'a str) -> impl Render {
///     html! { <tr key={id}><td>{label}</td></tr> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component]
/// fn Row(#[local] selected: bool) -> impl Render {
///     html! { <tr data-selected={selected}></tr> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Row(id: u32, #[local] #[local] selected: bool) -> impl Render {
///     html! { <tr key={id} data-selected={selected}></tr> }
/// }
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Row(id: u32, #[local(page)] selected: bool) -> impl Render {
///     html! { <tr key={id} data-selected={selected}></tr> }
/// }
/// ```
///
/// `corten/views` exports one class of a name, so two views of one name in different modules of
/// one crate fail to compile, rather than the app when it starts. `cargo check` reports it too:
/// E0428 at both views, naming `corten__two_views_are__Row`. In two crates, the program fails to
/// link on every platform once it uses both, in every profile:
///
/// ```compile_fail,E0428
/// mod orders {
///     use corten::prelude::*;
///     #[component(view)]
///     pub fn Row(id: u32) -> impl Render {
///         html! { <tr><td>{id}</td></tr> }
///     }
/// }
/// mod returns {
///     use corten::prelude::*;
///     #[component(view)]
///     pub fn Row(id: u32) -> impl Render {
///         html! { <tr><td>{id}</td></tr> }
///     }
/// }
/// fn main() {
///     let _ = (orders::Row, returns::Row);
/// }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct ViewDef {
    /// The Rust name, also the JavaScript class: `"Row"`.
    pub class: &'static str,
    /// The class, `export class Row { .. }`, which uses the module's helper `text`.
    pub js: &'static str,
    /// Its declaration, for `declare module "corten/views"`.
    pub ts: &'static str,
}

/// The start of `views.js`: `rows()` and the helpers the generated classes call by name
/// (`text`, `value`, `checked`), built from `js/view.js`. Its declarations are `js/views.d.ts`,
/// which ships with the crate: an app's `types/app.d.ts` holds only its own view classes.
const VIEW_HELPERS: &str = concat!(include_str!("../js/dist/view.js"), "export { rows, view };\n");

/// The `corten/views` module: the view class of every listed `#[component(view)]`, or `None`
/// when no component has one. A component listed twice counts once; two different views with one
/// name (`ui::Row` and `Row`) are an error, since a script imports a view by its name.
pub fn views_module(components: &[Component]) -> Result<Option<String>, String> {
    let mut seen: Vec<ViewDef> = Vec::new();
    let mut out = String::new();
    for view in components.iter().filter_map(|c| c.view) {
        if let Some(same) = seen.iter().find(|v| v.class == view.class) {
            if same.js == view.js {
                continue;
            }
            return Err(format!("two views named {}: a script imports a view by its name, so rename one", view.class));
        }
        if out.is_empty() {
            out.push_str(VIEW_HELPERS);
        }
        seen.push(view);
        out.push_str(view.js);
    }
    Ok((!out.is_empty()).then_some(out))
}

/// A script module as Corten serves it: its source, then the lines that hand its exports to the
/// runtime (a `corten:module` event on `document`), so the page can load it with a module script
/// and the runtime finds it without an `import()`. The runtime exports nothing for this: it takes
/// the event only from the module the page's own script tag for that name loaded, once, while the
/// page loads. Those lines import the runtime as `corten`, so a page that serves the result
/// itself passes it through [`link`] as Corten does.
pub fn served(name: &str, source: &str) -> String {
    let mut out = String::with_capacity(source.len() + 200 + 2 * name.len());
    out.push_str(source);
    if !source.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("import \"corten\";\n");
    out.push_str("import * as __corten_self from \"./");
    out.push_str(name);
    out.push_str(".js\";\ndocument.dispatchEvent(new CustomEvent(\"corten:module\", { detail: { name: \"");
    out.push_str(name);
    out.push_str("\", url: import.meta.url, exports: __corten_self } }));\n");
    out
}

/// `source`, a JavaScript module, with each import of one of Corten's modules pointing at the URL
/// `url` gives for its name, so the page needs no import map (an inline script, which a strict
/// `script-src 'self'` refuses). Corten links every script it serves at startup: `corten` becomes
/// the runtime's URL, `corten/views` the views module's. A page served some other way (a static
/// build) links its own scripts with the URLs it serves them at:
///
/// ```
/// let linked = corten::script::link(
///     "import { keep } from \"corten\";\nimport { Row, rows } from 'corten/views';\n",
///     |name| match name {
///         "corten" => Some("./corten.js".into()),
///         "corten/views" => Some("./views.js".into()),
///         _ => None,
///     },
/// );
/// assert_eq!(linked, "import { keep } from \"./corten.js\";\nimport { Row, rows } from './views.js';\n");
/// ```
///
/// An import is the string after `from` or `import` (`import "corten"`, `export { a } from
/// "corten"`, `import("corten")` with a literal), read the way the browser does: a name in a comment,
/// another string, a template literal or a regular expression is none. Only `corten` and the names
/// under it are asked about, and a name `url` gives no URL for is left as written.
///
/// It reads tokens, not the grammar, so three forms are misread, and an import after one may be
/// left as written or a string that is no import linked: a regular expression after `)` (`if (x)
/// /"/.test(s)` reads as a division, so its quote opens a string), a string continued over a CRLF
/// line break (a `\` before `\r\n` leaves the string ended at the line feed), and a `}` in a
/// regular expression inside a template's `${..}` (it ends the expression). `App` warns at startup
/// about a served module that still names one of Corten's modules in a string after linking.
pub fn link(source: &str, url: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut copied = 0;
    scan_imports(source, |found| {
        let Found::Named { at, name, .. } = found else { return };
        let ours = name == "corten" || name.starts_with("corten/");
        if let Some(to) = ours.then(|| url(name)).flatten() {
            out.push_str(&source[copied..at]);
            out.push_str(&to);
            copied = at + name.len();
        }
    });
    if copied == 0 {
        return source.to_string();
    }
    out.push_str(&source[copied..]);
    out
}

/// What a module imports, read as [`link`] reads it: the names it takes from `corten` (`*` for a
/// namespace, a default or a dynamic import of it), the other modules it names, statically or by a
/// literal `import(..)`, and whether it has a dynamic import whose name it computes.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Imports<'a> {
    pub from_corten: Vec<&'a str>,
    pub modules: Vec<&'a str>,
    pub computed: bool,
}

/// [`Imports`] of `source`.
pub(crate) fn imports_of(source: &str) -> Imports<'_> {
    let mut imports = Imports::default();
    scan_imports(source, |found| match found {
        Found::Named { name: "corten", clause, .. } => match clause {
            None => imports.from_corten.push("*"),
            Some(clause) => imports.from_corten.extend(clause_names(clause)),
        },
        Found::Named { name, .. } => imports.modules.push(name),
        Found::Computed => imports.computed = true,
        Found::Export { .. } | Found::Meta => {}
    });
    imports
}

/// The names an import or export clause takes (`{ keep, ready as r }` is `keep` and `ready`), with
/// `*` for a namespace (`* as c`) and `default` for a default binding.
fn clause_names(clause: &str) -> Vec<&str> {
    let clause = clause.trim();
    if clause.contains('*') {
        return vec!["*"];
    }
    let (before, braces) = clause.split_once('{').unwrap_or((clause, ""));
    let mut names = Vec::new();
    if !before.trim().trim_end_matches(',').trim().is_empty() {
        names.push("default");
    }
    let braces = braces.split('}').next().unwrap_or("");
    names.extend(braces.split(',').filter_map(|part| part.split_whitespace().next()));
    names
}

/// An import [`scan_imports`] found.
pub(crate) enum Found<'a> {
    /// A module named by a string: `at` is where the name starts in the source. `clause` is what a
    /// static `import` or `export .. from` takes (empty for `import "x"`), None for `import("x")`.
    /// `keyword` is where the statement's `import` or `export` starts.
    Named {
        at: usize,
        name: &'a str,
        clause: Option<&'a str>,
        #[cfg(feature = "agent")]
        keyword: usize,
    },
    /// An `export` keyword, at `at`: a declaration's, a list's or a re-export's (which is `Named` too).
    Export {
        #[cfg(feature = "agent")]
        at: usize,
    },
    /// `import.meta`.
    Meta,
    /// An `import(..)` whose name is not a literal.
    Computed,
}

/// Calls `each` for every import in `source`, read the way the browser does: a name in a comment,
/// another string, a template literal or a regular expression is none.
pub(crate) fn scan_imports<'a>(source: &'a str, mut each: impl FnMut(Found<'a>)) {
    let bytes = source.as_bytes();
    let mut last = Token::Start;
    // Just past the last `import` or `export` keyword, and where the last `from` starts: the clause
    // between them is what a static import takes.
    let mut statement = 0;
    let mut from_at = 0;
    // How many `.` tokens came last, comments and whitespace skipped: one makes the next word a
    // property (`a.import`, `a?.from`), three a spread (`...from`).
    let mut dots = 0;
    // Where the last whole-number literal ends (`1`, not `1.5`, `0x1F` or `1e5`): a `.` right there
    // is its decimal point (`1.`), not a member's.
    let mut number_end = usize::MAX;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let before = dots;
        if !b.is_ascii_whitespace() && !(b == b'/' && matches!(bytes.get(i + 1), Some(b'/' | b'*'))) {
            dots = 0;
        }
        if last == Token::ImportCall && !matches!(b, b'"' | b'\'' | b'`') && !b.is_ascii_whitespace() && b != b'/' {
            each(Found::Computed);
            last = Token::Punct;
        }
        match b {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i = bytes[i..].iter().position(|&c| c == b'\n').map_or(bytes.len(), |at| i + at);
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = source[i + 2..].find("*/").map_or(bytes.len(), |at| i + 2 + at + 2);
            }
            b'"' | b'\'' | b'`' => {
                let end = if b == b'`' { template_end(bytes, i) } else { string_end(bytes, i) };
                let closed = end > i + 1 && bytes[end - 1] == b;
                // A template literal names a module only in `import(..)`, and only without `${..}`.
                let literal = b != b'`' || !source[i..end].contains("${");
                let named = match b {
                    b'`' => last == Token::ImportCall,
                    _ => matches!(last, Token::From | Token::Import | Token::ImportCall),
                };
                // `import(..)` names the literal only when the literal is its whole first argument:
                // `import("./x.js" + suffix)` computes its name.
                let whole = last != Token::ImportCall
                    || matches!(bytes[end..].iter().find(|c| !c.is_ascii_whitespace()), Some(b')' | b','));
                if named && closed && literal && whole {
                    let clause = match last {
                        Token::From => Some(&source[statement..from_at]),
                        Token::Import => Some(""),
                        _ => None,
                    };
                    each(Found::Named {
                        at: i + 1,
                        name: &source[i + 1..end - 1],
                        clause,
                        #[cfg(feature = "agent")]
                        keyword: statement.saturating_sub("import".len()),
                    });
                } else if last == Token::ImportCall {
                    each(Found::Computed);
                }
                last = Token::Value;
                i = end;
            }
            b'/' if last.starts_expression() => {
                i = regex_end(bytes, i);
                last = Token::Value;
            }
            b'(' => {
                last = if last == Token::Import { Token::ImportCall } else { Token::Punct };
                i += 1;
            }
            b')' | b']' => {
                last = Token::Value;
                i += 1;
            }
            _ if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80 => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'$') || bytes[i] >= 0x80)
                {
                    i += 1;
                }
                let fraction = start > 0 && bytes[start - 1] == b'.';
                let digits = bytes[start].is_ascii_digit() && source[start..i].bytes().all(|c| c.is_ascii_digit() || c == b'_');
                if !fraction && digits {
                    number_end = i;
                }
                // `a.import(..)` and `a.from` are properties, not the keywords.
                let property = before == 1;
                last = match &source[start..i] {
                    _ if property => Token::Value,
                    "from" => {
                        from_at = start;
                        Token::From
                    }
                    // `import.meta`: the module's own URL, not an import.
                    "import" if source[i..].trim_start().starts_with('.') => {
                        each(Found::Meta);
                        Token::Value
                    }
                    "import" => {
                        statement = i;
                        Token::Import
                    }
                    "export" => {
                        statement = i;
                        each(Found::Export {
                            #[cfg(feature = "agent")]
                            at: start,
                        });
                        Token::Punct
                    }
                    "return" | "typeof" | "instanceof" | "in" | "of" | "new" | "delete" | "void" | "throw" | "case" | "do"
                    | "else" | "yield" | "await" => Token::Punct,
                    _ => Token::Value,
                };
            }
            _ if b.is_ascii_whitespace() => i += 1,
            _ => {
                if b == b'.' && i != number_end {
                    dots = before + 1;
                }
                last = Token::Punct;
                i += 1;
            }
        }
    }
}
/// What came before, for [`link`]: what a `/` starts, and whether a string is an import's name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    Start,
    /// An operator, punctuation or a keyword an expression follows: a `/` starts a regular expression.
    Punct,
    /// A name, number, literal or closing bracket: a `/` divides.
    Value,
    From,
    Import,
    /// `import(`: a literal next is the name of a dynamic import.
    ImportCall,
}

impl Token {
    fn starts_expression(self) -> bool {
        !matches!(self, Token::Value)
    }
}

/// Just past the string literal that starts at `at`, or at the line feed that ends one left open.
fn string_end(bytes: &[u8], at: usize) -> usize {
    let quote = bytes[at];
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            c if c == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Just past the template literal that starts at `at`, its `${..}` expressions included.
fn template_end(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => return i + 1,
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                let mut depth = 0usize;
                i += 2;
                while i < bytes.len() {
                    match bytes[i] {
                        b'"' | b'\'' => i = string_end(bytes, i),
                        b'`' => i = template_end(bytes, i),
                        b'{' => {
                            depth += 1;
                            i += 1;
                        }
                        b'}' if depth == 0 => {
                            i += 1;
                            break;
                        }
                        b'}' => {
                            depth -= 1;
                            i += 1;
                        }
                        _ => i += 1,
                    }
                }
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Just past the regular expression literal (and its flags) that starts at `at`.
fn regex_end(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    let mut class = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            b'[' => {
                class = true;
                i += 1;
            }
            b']' => {
                class = false;
                i += 1;
            }
            b'/' if !class => {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                return i;
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

/// A Rust type that is a DOM event: [`event`] implements it.
pub trait DomEvent {
    /// Its type in the page, `"row-toggled"`.
    const NAME: &'static str;
}

/// A named element of a component: `let (rows, rest) = refs();`. `T` is the element's DOM
/// interface, inferred from the tag it is put on. Pass it to a handler (a parameter typed `T` gets
/// the first element with it, `T[]` every one), or to a child component that puts it on one of
/// its elements.
///
/// `V` is what the element holds, for a handler that takes a view's rows
/// (`@param {Holds<Row, HTMLTableSectionElement>} body`): [`RowsOf`] when every child the
/// markup puts in it is that `#[component(view)]` (`for line in lines { <Row .. /> }`, or the one
/// `<Row .. />` of a `<template>`), [`NoRows`] otherwise.
///
/// `W` is the kind of value each element gives its script, for a handler that takes the elements
/// with their values (`@param {Map<HTMLTableRowElement, number>} rows`): [`ts::Number`],
/// [`ts::String`] or [`ts::Boolean`] when the markup puts it on every element with a value,
/// `ref={row.with(cents)}` ([`Ref::with`]), [`NoValue`] when it gives none.
///
/// `K` is whether its elements have keys, for a handler that takes them by key
/// (`@param {Map<string, HTMLTableCellElement>} cells`): [`Keyed`] when the markup puts it on
/// every element with a `key={..}`, [`NoKey`] when on none.
///
/// To write a ref in a standalone patch, declare it at the top of its `#[component(js)]` owner
/// with `let name: Ref<El> = refs();`. The macro makes a `ComponentNameRefs` bundle with a getter
/// for each such declaration. The getter returns a `Ref` whose const parameter is `true`,
/// so its markup always includes the owner name without adding a flag to the value.
/// Pass the bundle to the part from both the owner and the patch
/// handler. Both renders write the owner-qualified name. The part must be under the owner's
/// root, and its patch ID must identify the instance, not just the component type.
///
/// In the owner itself the name is the plain ref its declaration says, so it also fits a child's
/// `Ref<El>` prop:
///
/// ```
/// use corten::{prelude::*, script::Ref};
///
/// #[component]
/// fn Total(total: Ref<el::HTMLOutputElement>) -> impl Render {
///     html! { <output ref={total}></output> }
/// }
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <div><Total total={out} /></div> }
/// }
/// # fn main() {
/// assert_eq!(CountBadge {}.to_html(), r#"<div data-scope="count-badge"><output data-ref="out"></output></div>"#);
/// # }
/// ```
///
/// Only the declaring component's bundle fits a part that takes it:
///
/// ```compile_fail,E0308
/// use corten::{prelude::*, script::Ref};
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <div><output ref={out}></output></div> }
/// }
///
/// #[component(js)]
/// fn ModeSwitch() -> impl Render {
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <div><output ref={out}></output></div> }
/// }
///
/// #[derive(Id)]
/// struct ResultId;
///
/// #[component]
/// fn Part(bundle: CountBadgeRefs) -> impl Patch {
///     html! { <output id={ResultId} ref={bundle.out()}></output> }
/// }
///
/// # fn main() {
/// let _ = Part { bundle: CountBadgeRefs };
/// let _ = Part { bundle: ModeSwitchRefs }; // Same ref name and element type, but the wrong owner.
/// # }
/// ```
///
/// A bundle has no fields you can initialize or assign to, even with a ref of the same type:
///
/// ```compile_fail,E0560
/// # use corten::{prelude::*, script::Ref};
/// # #[component(js)]
/// # fn CountBadge() -> impl Render {
/// #     let out: Ref<el::HTMLOutputElement> = refs();
/// #     html! { <output ref={out}></output> }
/// # }
/// # #[component(js)]
/// # fn ModeSwitch() -> impl Render {
/// #     let out: Ref<el::HTMLOutputElement> = refs();
/// #     html! { <output ref={out}></output> }
/// # }
/// let _ = CountBadgeRefs { out: ModeSwitchRefs.out() };
/// ```
///
/// ```compile_fail,E0615
/// # use corten::{prelude::*, script::Ref};
/// # #[component(js)]
/// # fn CountBadge() -> impl Render {
/// #     let out: Ref<el::HTMLOutputElement> = refs();
/// #     html! { <output ref={out}></output> }
/// # }
/// # #[component(js)]
/// # fn ModeSwitch() -> impl Render {
/// #     let out: Ref<el::HTMLOutputElement> = refs();
/// #     html! { <output ref={out}></output> }
/// # }
/// let mut bundle = CountBadgeRefs;
/// bundle.out = ModeSwitchRefs.out();
/// ```
///
/// An exported ref cannot share its name with another ref declaration in the owner:
///
/// ```compile_fail
/// use corten::{prelude::*, script::Ref};
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     let out: Ref<el::HTMLOutputElement> = refs();
///     let exported = out;
///     let out = refs();
///     html! { <div><output ref={exported}></output><button ref={out}></button></div> }
/// }
/// # fn main() {}
/// ```
///
/// Exported refs cannot have conditional declaration attributes. Put the condition on the
/// component instead:
///
/// ```compile_fail
/// use corten::{prelude::*, script::Ref};
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     #[cfg(all())]
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <output ref={out}></output> }
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// use corten::{prelude::*, script::Ref};
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     #[cfg_attr(all(), cfg(all()))]
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <output ref={out}></output> }
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// use corten::{prelude::*, script::Ref};
///
/// #[component(js)]
/// fn CountBadge() -> impl Render {
///     #[r#cfg(all())]
///     let out: Ref<el::HTMLOutputElement> = refs();
///     html! { <output ref={out}></output> }
/// }
/// # fn main() {}
/// ```
pub struct Ref<T = el::HTMLElement, V = NoRows, W = NoValue, K = NoKey, const EXPORTED: bool = false> {
    scope: &'static str,
    name: &'static str,
    kind: PhantomData<fn() -> (T, V)>,
    value: PhantomData<fn() -> (W, K)>,
}

/// A ref whose element the markup fills with something other than one view's rows.
pub enum NoRows {}

/// A ref whose elements give their script no value: put as `ref={row}`, not `ref={row.with(..)}`.
pub enum NoValue {}

/// A ref whose elements have no `key={..}`, which a `Map<string, El>` parameter does not take.
pub enum NoKey {}

/// A ref whose every element has a `key={..}`, which a handler parameter typed
/// `Map<string, El>` gets by key ([`ts::Map`]). The type a component's prop names for a parent's
/// ref it puts on keyed elements, `Ref<el::HTMLTableCellElement, NoRows, NoValue, Keyed>`:
///
/// ```
/// use corten::prelude::*;
/// use corten::script::{Keyed, NoRows, NoValue};
///
/// #[component]
/// fn QtyCells<'a>(ids: &'a [&'a str], qty: Ref<el::HTMLTableCellElement, NoRows, NoValue, Keyed>) -> impl Render {
///     html! { <tr>for id in ids.iter() { <td ref={qty} key={*id}>"0"</td> }</tr> }
/// }
///
/// // stock_grid.js: export function show(cells, id), cells a Map<string, HTMLTableCellElement>.
/// // Its other handlers take a RowToggled from "corten/events", so the #[event] type is in scope.
/// #[corten::script::event]
/// pub struct RowToggled {
///     pub id: String,
///     pub selected: bool,
/// }
///
/// #[component(js)]
/// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
///     let qty = refs();
///     html! {
///         <table>
///             <tbody><QtyCells ids={ids} qty={qty} /></tbody>
///             <tfoot on:connect={js::show(qty, "a")}></tfoot>
///         </table>
///     }
/// }
///
/// # fn main() {
/// let html = StockGrid { ids: &["a", "b"] }.to_html();
/// assert!(html.contains(r#"<td data-ref="qty" data-key="b">0</td>"#), "{html}");
/// # }
/// ```
///
/// A prop that leaves it out, `Ref<el::HTMLTableCellElement>`, is a ref without keys, and an
/// element with a key does not take it:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[component]
/// fn QtyCells<'a>(ids: &'a [&'a str], qty: Ref<el::HTMLTableCellElement>) -> impl Render {
///     html! { <tr>for id in ids.iter() { <td ref={qty} key={*id}>"0"</td> }</tr> }
/// }
/// # fn main() {}
/// ```
pub enum Keyed {}

/// A ref whose element holds only rows of one `#[component(view)]`, named by [`view_id`] of its
/// name: the type a component's prop names for such a ref,
/// `Ref<el::HTMLTableSectionElement, RowsOf<{ view_id("Row") }>>`.
///
/// A handler that calls `rows(body, OrderRow)` types `body` as
/// `Holds<OrderRow, HTMLTableSectionElement>` (from `corten/views`), and only a ref on an element
/// the markup fills with `OrderRow`s fits it:
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn OrderRow(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// // order_list.js: export function clear(body), body a Holds<OrderRow, HTMLTableSectionElement>.
/// #[component(js)]
/// fn OrderList<'a>(ids: &'a [u32]) -> impl Render {
///     let body = refs();
///     html! {
///         <table>
///             <tbody ref={body} on:dblclick={js::clear(body)}>
///                 for id in ids.iter() { <OrderRow id={*id} /> }
///             </tbody>
///         </table>
///     }
/// }
///
/// # fn main() {
/// assert!(OrderList { ids: &[1, 2] }.to_html().contains(r#"<tr data-key="2"><td>2</td></tr>"#));
/// # }
/// ```
///
/// A list the server draws empty, for the script to fill, keeps its loop, which says whose rows it
/// holds:
///
/// ```
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn OrderRow(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// #[component(js)]
/// fn OrderList() -> impl Render {
///     let body = refs();
///     html! {
///         <table on:dblclick={js::clear(body)}>
///             <tbody ref={body}>for id in [0; 0] { <OrderRow id={id} /> }</tbody>
///         </table>
///     }
/// }
///
/// # fn main() {
/// assert!(OrderList {}.to_html().contains(r#"<tbody data-ref="body"></tbody>"#));
/// # }
/// ```
///
/// and does not compile without it:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn OrderRow(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// #[component(js)]
/// fn OrderList() -> impl Render {
///     let body = refs();
///     html! { <table on:dblclick={js::clear(body)}><tbody ref={body}></tbody></table> }
/// }
/// # fn main() {}
/// ```
///
/// Rows of another view, or anything else beside the rows, do not compile either:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn OrderRow(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// #[component(js)]
/// fn OrderList<'a>(ids: &'a [u32]) -> impl Render {
///     let body = refs();
///     html! {
///         <table>
///             <tbody ref={body} on:dblclick={js::clear(body)}>
///                 for id in ids.iter() { <OrderRow id={*id} /> }
///                 <tr><td>"Total"</td></tr>
///             </tbody>
///         </table>
///     }
/// }
/// # fn main() {}
/// ```
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[component(view)]
/// fn Note(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// #[component(js)]
/// fn OrderList<'a>(ids: &'a [u32]) -> impl Render {
///     let body = refs();
///     html! {
///         <table>
///             <tbody ref={body} on:dblclick={js::clear(body)}>
///                 for id in ids.iter() { <Note id={*id} /> }
///             </tbody>
///         </table>
///     }
/// }
/// # fn main() {}
/// ```
pub struct RowsOf<const VIEW: u64>(());

/// The number [`RowsOf`] names a view by: FNV-1a of its name, the name scripts import it by. A
/// component that puts a parent's ref on the element holding the rows names it with this:
///
/// ```
/// use corten::prelude::*;
/// use corten::script::{RowsOf, view_id};
///
/// #[component(view)]
/// fn OrderRow(id: u32) -> impl Render {
///     html! { <tr key={id}><td>{id}</td></tr> }
/// }
///
/// #[component]
/// fn OrderBody<'a>(ids: &'a [u32], body: Ref<el::HTMLTableSectionElement, RowsOf<{ view_id("OrderRow") }>>) -> impl Render {
///     html! { <tbody ref={body}>for id in ids.iter() { <OrderRow id={*id} /> }</tbody> }
/// }
///
/// // order_list.js: export function clear(body), body a Holds<OrderRow, HTMLTableSectionElement>.
/// #[component(js)]
/// fn OrderList<'a>(ids: &'a [u32]) -> impl Render {
///     let body = refs();
///     html! { <table on:dblclick={js::clear(body)}><OrderBody ids={ids} body={body} /></table> }
/// }
///
/// # fn main() {
/// let html = OrderList { ids: &[1] }.to_html();
/// assert!(html.contains(r#"<tbody data-ref="body"><tr data-key="1">"#), "{html}");
/// # }
/// ```
pub const fn view_id(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

impl<T, V, W, K, const EXPORTED: bool> Clone for Ref<T, V, W, K, EXPORTED> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, V, W, K, const EXPORTED: bool> Copy for Ref<T, V, W, K, EXPORTED> {}

impl<T, V, W, K, const EXPORTED: bool> std::fmt::Debug for Ref<T, V, W, K, EXPORTED> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ref({}/{})", self.scope, self.name)
    }
}

impl<T, V, W, K, const EXPORTED: bool> Ref<T, V, W, K, EXPORTED> {
    /// The element with this ref that holds the event's target, like the DOM's
    /// `event.target.closest(..)`: one handler on a list's container gets the row that was
    /// clicked. A handler with a `closest()` argument runs only for events inside such an
    /// element, so it also says which clicks it is for.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// // stock_grid.js: export function pick(row), row an HTMLTableRowElement. Its other handlers
    /// // take a RowToggled from "corten/events", so the #[event] type is in scope here.
    /// #[corten::script::event]
    /// pub struct RowToggled {
    ///     pub id: String,
    ///     pub selected: bool,
    /// }
    ///
    /// #[component(js)]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let row = refs();
    ///     html! {
    ///         <table>
    ///             <tbody on:click={js::pick(row.closest())}>
    ///                 for id in ids.iter() { <tr ref={row}><td>{id}</td></tr> }
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    ///
    /// # fn main() {
    /// let html = StockGrid { ids: &["a", "b"] }.to_html();
    /// assert!(html.contains(r#"<tbody data-on='click:stock_grid.pick(^row)'>"#));
    /// assert!(html.contains(r#"<tr data-ref="row"><td>a</td></tr>"#));
    /// # }
    /// ```
    pub const fn closest(self) -> Closest<T> {
        Closest(Ref { scope: self.scope, name: self.name, kind: PhantomData, value: PhantomData })
    }

    /// This ref, put on an element with a value for its script: `ref={row.with(cents)}`. A
    /// handler parameter typed `Map<HTMLTableRowElement, number>` (or `string`, or `boolean`) gets
    /// every element with the ref and its value, in the page's order, so rows a script only puts
    /// in another order carry what they sort by without a `data-` attribute the script names as
    /// text. The value is named once, here: the script reads it from the map, and the call is
    /// checked as any ref's is. A number is a number in the script, written as a handler's number
    /// argument is: an integer past 2^53 stops debug builds, and a float that is NaN or infinite
    /// arrives as `null`, since JSON has neither.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// // price_list.js: export function sort(body, rows), body an HTMLTableSectionElement and
    /// // rows a Map<HTMLTableRowElement, number>, each row with the cents it gives its ref.
    /// #[component(js)]
    /// fn PriceList<'a>(prices: &'a [(&'a str, u32)]) -> impl Render {
    ///     let (body, row) = refs();
    ///     html! {
    ///         <table>
    ///             <tbody ref={body} on:dblclick={js::sort(body, row)}>
    ///                 for (name, cents) in prices.iter() {
    ///                     <tr ref={row.with(*cents)}><td>{*name}</td></tr>
    ///                 }
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    ///
    /// # fn main() {
    /// let html = PriceList { prices: &[("Lamp", 1250), ("Rug", 900)] }.to_html();
    /// assert!(html.contains(r#"<tbody data-ref="body" data-on='dblclick:price_list.sort(@body,=row)'>"#), "{html}");
    /// assert!(html.contains(r#"<tr data-ref="row" data-ref-value='1250'><td>Lamp</td></tr>"#), "{html}");
    /// # }
    /// ```
    ///
    /// Every element with the ref gives a value of one kind, which the handler's parameter names.
    /// Rows that give none, or text where the handler takes numbers, do not compile:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[component(js)]
    /// fn PriceList<'a>(prices: &'a [(&'a str, u32)]) -> impl Render {
    ///     let (body, row) = refs();
    ///     html! {
    ///         <table>
    ///             <tbody ref={body} on:dblclick={js::sort(body, row)}>
    ///                 for (name, _) in prices.iter() { <tr ref={row}><td>{*name}</td></tr> }
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// ```compile_fail,E0271
    /// use corten::prelude::*;
    ///
    /// #[component(js)]
    /// fn PriceList<'a>(prices: &'a [(&'a str, u32)]) -> impl Render {
    ///     let (body, row) = refs();
    ///     html! {
    ///         <table>
    ///             <tbody ref={body} on:dblclick={js::sort(body, row)}>
    ///                 for (name, _) in prices.iter() { <tr ref={row.with(*name)}><td>{*name}</td></tr> }
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Nor does a ref given a value on some elements and not on others:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[component(js)]
    /// fn PriceList<'a>(prices: &'a [(&'a str, u32)]) -> impl Render {
    ///     let (body, row) = refs();
    ///     html! {
    ///         <table>
    ///             <tbody ref={body} on:dblclick={js::sort(body, row)}>
    ///                 for (name, cents) in prices.iter() { <tr ref={row.with(*cents)}><td>{*name}</td></tr> }
    ///                 <tr ref={row}><td>"Total"</td></tr>
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The attribute is Corten's, as `data-ref` is: markup that writes it by hand does not compile.
    ///
    /// ```compile_fail
    /// use corten::prelude::*;
    ///
    /// #[component]
    /// fn PriceRow() -> impl Render {
    ///     html! { <tr data-ref-value="1250"><td>"Lamp"</td></tr> }
    /// }
    /// # fn main() {}
    /// ```
    pub fn with<X: RefValue<Kind = W>>(self, value: X) -> Valued<T, V, X, K, EXPORTED> {
        Valued { at: self, value }
    }
}

/// What [`Ref::closest`] returns: the element with the ref around the event's target.
pub struct Closest<T>(Ref<T>);

impl<T> Clone for Closest<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Closest<T> {}

/// What [`Ref::with`] returns: the ref, put on an element with its value.
pub struct Valued<T, V, X: RefValue, K = NoKey, const EXPORTED: bool = false> {
    at: Ref<T, V, X::Kind, K, EXPORTED>,
    value: X,
}

/// A value an element gives its ref's handlers ([`Ref::with`]): a number ([`ts::Number`]), text
/// ([`ts::String`], including the URL of a `&dyn Href`) or a `bool` ([`ts::Boolean`]), the kinds a
/// handler's `Map<El, number>`, `Map<El, string>` or `Map<El, boolean>` takes. It is sealed: an
/// app's own type gives the number or text it stands for.
#[diagnostic::on_unimplemented(
    message = "an element gives its script a number, text or a bool with its ref, not {Self}",
    label = "the value of ref={{row.with(..)}}",
    note = "give the number or text it stands for, the one the script compares"
)]
pub trait RefValue: value::Sealed {
    /// What the handler's parameter calls it.
    type Kind;
    #[doc(hidden)]
    fn write_value(&self, out: &mut String);
}

mod value {
    /// Implemented by the values [`super::RefValue`] is, and nothing outside Corten.
    pub trait Sealed {}
}

macro_rules! ref_values {
    ($kind:ty: $($t:ty),*) => {$(
        impl value::Sealed for $t {}
        impl RefValue for $t {
            type Kind = $kind;
            #[inline]
            fn write_value(&self, out: &mut String) {
                Arg::<$kind>::write_arg(self, &__private::Ctx::UNSCOPED, out)
            }
        }
    )*};
}
ref_values!(ts::Number: u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);
ref_values!(ts::Boolean: bool);
ref_values!(ts::String: String, std::borrow::Cow<'_, str>);

impl value::Sealed for str {}
impl RefValue for str {
    type Kind = ts::String;
    #[inline]
    fn write_value(&self, out: &mut String) {
        __private::json_str(self, out)
    }
}

impl value::Sealed for dyn crate::Href + '_ {}
impl RefValue for dyn crate::Href + '_ {
    type Kind = ts::String;
    #[inline]
    fn write_value(&self, out: &mut String) {
        __private::json_link(self, out);
    }
}

impl<X: RefValue + ?Sized> value::Sealed for &X {}
impl<X: RefValue + ?Sized> RefValue for &X {
    type Kind = X::Kind;
    #[inline]
    fn write_value(&self, out: &mut String) {
        (**self).write_value(out)
    }
}

/// `let (rows, rest) = refs();` at the top of a component's body names the elements its script
/// uses. `#[component]` replaces the call with each ref; anywhere else it does not compile.
pub fn refs<T: __private::Refs>() -> T {
    unreachable!("#[component] replaces refs()")
}

/// A handler call the markup puts on an element: what `js::enable(save)` returns. Components
/// take one as a prop with the type [`Handler`].
pub trait Bind {
    #[doc(hidden)]
    fn write_bind(&self, out: &mut String);
    /// False for a handler that is not there (`None`): its `on:` is left out, and a component
    /// can leave out what only the handler reads.
    fn present(&self) -> bool {
        true
    }
}

/// A handler passed to a component: `#[component] fn Confirm(on_confirm: Handler) -> impl Render`,
/// set by the parent with `<Confirm on:confirm={js::submit(form)} />`.
pub type Handler<'a> = &'a dyn Bind;

impl<T: Bind + ?Sized> Bind for &T {
    fn write_bind(&self, out: &mut String) {
        (**self).write_bind(out)
    }
    fn present(&self) -> bool {
        (**self).present()
    }
}

impl<T: Bind> Bind for Option<T> {
    fn write_bind(&self, out: &mut String) {
        if let Some(bind) = self {
            bind.write_bind(out)
        }
    }
    fn present(&self) -> bool {
        self.as_ref().is_some_and(Bind::present)
    }
}

/// An argument a handler parameter of type `P` accepts. `P` is what the handler's JSDoc says:
/// an element interface (`el::HTMLButtonElement`), `ts::Array<..>` for an array of them, an
/// event interface (`ev::KeyboardEvent`), or one of [`ts`]'s.
#[diagnostic::on_unimplemented(
    message = "this argument does not match the handler's JSDoc type {P}",
    label = "the handler's JSDoc says {P}",
    note = "refs are typed by the tag they are on, event and target by the on: attribute, values by their Rust type",
    note = "a link for a `string` that is a reference, as a component's prop is, may need `to as &dyn Href`"
)]
pub trait Arg<P> {
    #[doc(hidden)]
    fn write_arg(&self, ctx: &__private::Ctx, out: &mut String);
}

/// What a handler parameter needs when its JSDoc type is one no call can be checked against (a set
/// of names written as string literals, a generated declaration inside another type, a JSON shape
/// no Rust type stands for, `{ count: number }`, an element or event type outside the checked
/// forms, `HTMLElementTagNameMap["dialog"]`): nothing has it, so a call does not compile, and the
/// handler's deprecation note says why. The handler
/// itself compiles, so an export only other scripts import is the script's to type. It is sealed:
/// nothing outside Corten can implement it either.
#[diagnostic::on_unimplemented(
    message = "the script types this handler parameter so that no call can be checked against it",
    label = "the warning on this handler says why",
    note = "a set of names, or any other JSON value, is a Rust type with a generated declaration, import(\"../types/app\").Name, and a list or an optional one a Rust type of its own; an element or an event takes an interface the scripts guide lists as checked (several events the one they share, UIEvent or Event); a parameter typed unknown takes any argument but a form field, which takes the control the form draws for it"
)]
pub trait Refused: refused::Sealed {}

mod refused {
    /// Implemented by nothing, so [`super::Refused`] is not either.
    pub trait Sealed {}
}

/// A custom [`Arg`] for an element or `unknown` that does not address a component root.
/// This lets a shared handler or a script with no root take it in place of `scope`.
pub trait NonScope {}

/// DOM element interfaces, named as in TypeScript's lib.dom.
#[allow(clippy::upper_case_acronyms)]
pub mod el {
    /// An element interface.
    pub trait Elem {
        /// Its name in TypeScript: `"HTMLButtonElement"`.
        const TS: &'static str;
    }

    /// `Self` is a `P`: every `HTMLButtonElement` is an `HTMLElement` and an `Element`.
    #[diagnostic::on_unimplemented(
        message = "the handler takes an {P}, and this is an {Self}",
        label = "an {Self}, from the tag its ref is on",
        note = "put the ref on an element the handler takes, or widen the JSDoc type (HTMLElement takes any HTML element)"
    )]
    pub trait SubOf<P> {}

    macro_rules! elements {
        ($name:ident: $($parent:ident),+) => {
            #[doc = concat!("`", stringify!($name), "`.")]
            pub enum $name {}
            impl Elem for $name {
                const TS: &'static str = stringify!($name);
            }
            $(impl SubOf<$parent> for $name {})+
            impl<T: SubOf<$name>, V, W, K> super::__private::RefParam<T, V, W, K> for $name {
                const SIGIL: &'static str = "@";
            }
        };
    }

    elements!(Element: Element);
    elements!(HTMLElement: HTMLElement, Element);
    elements!(HTMLMediaElement: HTMLMediaElement, Element, HTMLElement);
    elements!(SVGElement: SVGElement, Element);
    elements!(SVGSVGElement: SVGSVGElement, Element, SVGElement);
    elements!(HTMLAnchorElement: HTMLAnchorElement, Element, HTMLElement);
    elements!(HTMLAreaElement: HTMLAreaElement, Element, HTMLElement);
    elements!(HTMLAudioElement: HTMLAudioElement, Element, HTMLElement, HTMLMediaElement);
    elements!(HTMLBRElement: HTMLBRElement, Element, HTMLElement);
    elements!(HTMLBaseElement: HTMLBaseElement, Element, HTMLElement);
    elements!(HTMLBodyElement: HTMLBodyElement, Element, HTMLElement);
    elements!(HTMLButtonElement: HTMLButtonElement, Element, HTMLElement);
    elements!(HTMLCanvasElement: HTMLCanvasElement, Element, HTMLElement);
    elements!(HTMLDataElement: HTMLDataElement, Element, HTMLElement);
    elements!(HTMLDataListElement: HTMLDataListElement, Element, HTMLElement);
    elements!(HTMLDetailsElement: HTMLDetailsElement, Element, HTMLElement);
    elements!(HTMLDialogElement: HTMLDialogElement, Element, HTMLElement);
    elements!(HTMLDivElement: HTMLDivElement, Element, HTMLElement);
    elements!(HTMLDListElement: HTMLDListElement, Element, HTMLElement);
    elements!(HTMLEmbedElement: HTMLEmbedElement, Element, HTMLElement);
    elements!(HTMLFieldSetElement: HTMLFieldSetElement, Element, HTMLElement);
    elements!(HTMLFormElement: HTMLFormElement, Element, HTMLElement);
    elements!(HTMLHeadingElement: HTMLHeadingElement, Element, HTMLElement);
    elements!(HTMLHeadElement: HTMLHeadElement, Element, HTMLElement);
    elements!(HTMLHRElement: HTMLHRElement, Element, HTMLElement);
    elements!(HTMLHtmlElement: HTMLHtmlElement, Element, HTMLElement);
    elements!(HTMLIFrameElement: HTMLIFrameElement, Element, HTMLElement);
    elements!(HTMLImageElement: HTMLImageElement, Element, HTMLElement);
    elements!(HTMLInputElement: HTMLInputElement, Element, HTMLElement);
    elements!(HTMLLabelElement: HTMLLabelElement, Element, HTMLElement);
    elements!(HTMLLegendElement: HTMLLegendElement, Element, HTMLElement);
    elements!(HTMLLIElement: HTMLLIElement, Element, HTMLElement);
    elements!(HTMLLinkElement: HTMLLinkElement, Element, HTMLElement);
    elements!(HTMLMapElement: HTMLMapElement, Element, HTMLElement);
    elements!(HTMLMenuElement: HTMLMenuElement, Element, HTMLElement);
    elements!(HTMLMetaElement: HTMLMetaElement, Element, HTMLElement);
    elements!(HTMLMeterElement: HTMLMeterElement, Element, HTMLElement);
    elements!(HTMLModElement: HTMLModElement, Element, HTMLElement);
    elements!(HTMLObjectElement: HTMLObjectElement, Element, HTMLElement);
    elements!(HTMLOListElement: HTMLOListElement, Element, HTMLElement);
    elements!(HTMLOptGroupElement: HTMLOptGroupElement, Element, HTMLElement);
    elements!(HTMLOptionElement: HTMLOptionElement, Element, HTMLElement);
    elements!(HTMLOutputElement: HTMLOutputElement, Element, HTMLElement);
    elements!(HTMLParagraphElement: HTMLParagraphElement, Element, HTMLElement);
    elements!(HTMLPictureElement: HTMLPictureElement, Element, HTMLElement);
    elements!(HTMLPreElement: HTMLPreElement, Element, HTMLElement);
    elements!(HTMLProgressElement: HTMLProgressElement, Element, HTMLElement);
    elements!(HTMLQuoteElement: HTMLQuoteElement, Element, HTMLElement);
    elements!(HTMLScriptElement: HTMLScriptElement, Element, HTMLElement);
    elements!(HTMLSelectElement: HTMLSelectElement, Element, HTMLElement);
    elements!(HTMLSlotElement: HTMLSlotElement, Element, HTMLElement);
    elements!(HTMLSourceElement: HTMLSourceElement, Element, HTMLElement);
    elements!(HTMLSpanElement: HTMLSpanElement, Element, HTMLElement);
    elements!(HTMLStyleElement: HTMLStyleElement, Element, HTMLElement);
    elements!(HTMLTableCaptionElement: HTMLTableCaptionElement, Element, HTMLElement);
    elements!(HTMLTableCellElement: HTMLTableCellElement, Element, HTMLElement);
    elements!(HTMLTableColElement: HTMLTableColElement, Element, HTMLElement);
    elements!(HTMLTableElement: HTMLTableElement, Element, HTMLElement);
    elements!(HTMLTableRowElement: HTMLTableRowElement, Element, HTMLElement);
    elements!(HTMLTableSectionElement: HTMLTableSectionElement, Element, HTMLElement);
    elements!(HTMLTemplateElement: HTMLTemplateElement, Element, HTMLElement);
    elements!(HTMLTextAreaElement: HTMLTextAreaElement, Element, HTMLElement);
    elements!(HTMLTimeElement: HTMLTimeElement, Element, HTMLElement);
    elements!(HTMLTitleElement: HTMLTitleElement, Element, HTMLElement);
    elements!(HTMLTrackElement: HTMLTrackElement, Element, HTMLElement);
    elements!(HTMLUListElement: HTMLUListElement, Element, HTMLElement);
    elements!(HTMLVideoElement: HTMLVideoElement, Element, HTMLElement, HTMLMediaElement);
}

/// DOM event interfaces, named as in TypeScript's lib.dom.
pub mod ev {
    /// An event interface.
    pub trait EventType {
        const TS: &'static str;
    }

    /// `Self` is a `P`: every `PointerEvent` is a `MouseEvent`, a `UIEvent` and an `Event`.
    #[diagnostic::on_unimplemented(
        message = "the handler takes a {P}, and this on: attribute's event is a {Self}",
        label = "a {Self}",
        note = "the event's type comes from the on: attribute's name (on:click is a PointerEvent); widen the JSDoc type to Event to take any"
    )]
    pub trait SubOf<P> {}

    macro_rules! events {
        ($name:ident: $($parent:ident),+) => {
            #[doc = concat!("`", stringify!($name), "`.")]
            pub enum $name {}
            impl EventType for $name {
                const TS: &'static str = stringify!($name);
            }
            $(impl SubOf<$parent> for $name {})+
        };
    }

    events!(Event: Event);
    events!(UIEvent: UIEvent, Event);
    events!(MouseEvent: MouseEvent, UIEvent, Event);
    events!(PointerEvent: PointerEvent, MouseEvent, UIEvent, Event);
    events!(WheelEvent: WheelEvent, MouseEvent, UIEvent, Event);
    events!(DragEvent: DragEvent, MouseEvent, UIEvent, Event);
    events!(KeyboardEvent: KeyboardEvent, UIEvent, Event);
    events!(InputEvent: InputEvent, UIEvent, Event);
    events!(FocusEvent: FocusEvent, UIEvent, Event);
    events!(CompositionEvent: CompositionEvent, UIEvent, Event);
    events!(TouchEvent: TouchEvent, UIEvent, Event);
    events!(SubmitEvent: SubmitEvent, Event);
    events!(FormDataEvent: FormDataEvent, Event);
    events!(SecurityPolicyViolationEvent: SecurityPolicyViolationEvent, Event);
    events!(ToggleEvent: ToggleEvent, Event);
    events!(AnimationEvent: AnimationEvent, Event);
    events!(TransitionEvent: TransitionEvent, Event);
    events!(ClipboardEvent: ClipboardEvent, Event);
    events!(ErrorEvent: ErrorEvent, Event);
    events!(CustomEvent: CustomEvent, Event);
    // The runtime's two events (corten.js declares their `detail`): `corten:error` on a
    // `data-patch` form whose submit got no answer it can draw, `corten:notice` on the document.
    events!(CortenError: CortenError, CustomEvent, Event);
    events!(CortenNotice: CortenNotice, CustomEvent, Event);
    // A `data-patch` form's upload progress (`corten:progress`): the browser's own interface.
    events!(ProgressEvent: ProgressEvent, Event);

    /// A typed event from `#[event]` is an `Event`.
    impl<E: super::DomEvent> SubOf<Event> for E {}
}

/// JSDoc types that are not elements or events.
pub mod ts {
    /// `string`: `&str`, `String`, a link (its URL): a typed route, a `&dyn Href`.
    pub enum String {}
    /// `FeedUrl<Level>` (from `corten`): the URL of a feed of `Level` rows, a route whose
    /// `#[route(..)]` says `rows = Level`. `Level` is the type of that name in the component's
    /// module. `subscribe()` reads the row type from it.
    pub struct FeedUrl<Row>(std::marker::PhantomData<Row>);
    /// `ScreenUrl<SetListing>` (from `corten/read`): the URL of a screen whose data is
    /// `SetListing`, a route whose `#[route(..)]` says `data = SetListing`. `SetListing` is the type
    /// of that name in the component's module. `read()` reads the data's type from it.
    pub struct ScreenUrl<Data>(std::marker::PhantomData<Data>);
    /// A type `corten::types` generated (`import("../types/app").SortBy`): the Rust type of that
    /// name in the component's module, so a call passes one of its values and nothing else.
    pub struct Generated<T>(std::marker::PhantomData<T>);
    /// `number`.
    pub enum Number {}
    /// `boolean`.
    pub enum Boolean {}
    /// `AbortSignal`: the `signal` keyword.
    pub enum AbortSignal {}
    /// Any other type: a JSON value (feature `json`).
    pub enum Any {}
    /// An array: of elements (`HTMLTableRowElement[]`, a ref put on elements in a loop), or of
    /// strings (`string[]`, a slice, an array or a `Vec` of them).
    pub struct Array<T>(std::marker::PhantomData<T>);
    /// Elements by their `key`: `Map<string, HTMLTableCellElement>`, a ref put with
    /// `key={item.id}` on every element ([`Keyed`](super::Keyed)), for rows a feed updates by
    /// id. Two elements with equal keys are one entry, the later in the page's order.
    ///
    /// A ref whose elements have no key does not fit one, and the error says to add `key=`:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// // stock_grid.js: export function show(cells, id), cells a Map<string, HTMLTableCellElement>.
    /// // Its other handlers take a RowToggled from "corten/events", so the #[event] type is in scope.
    /// #[corten::script::event]
    /// pub struct RowToggled {
    ///     pub id: String,
    ///     pub selected: bool,
    /// }
    ///
    /// #[component(js)]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let qty = refs();
    ///     html! {
    ///         <table>
    ///             <tbody>for id in ids.iter() { <tr><td ref={qty}>{*id}</td></tr> }</tbody>
    ///             <tfoot on:connect={js::show(qty, "a")}></tfoot>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// A ref with a key on some elements and not on others does not compile whatever its handlers
    /// take (`El`, `El[]` or a `Map`), since every element fixes the one type that says whether
    /// its elements have keys; here, beside a `Map`:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[corten::script::event]
    /// pub struct RowToggled {
    ///     pub id: String,
    ///     pub selected: bool,
    /// }
    ///
    /// #[component(js)]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let qty = refs();
    ///     html! {
    ///         <table>
    ///             <tbody>
    ///                 for id in ids.iter() { <tr><td ref={qty} key={*id}>{*id}</td></tr> }
    ///                 <tr><td ref={qty}>"Total"</td></tr>
    ///             </tbody>
    ///             <tfoot on:connect={js::show(qty, "a")}></tfoot>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The same holds where no handler takes the elements by key: a ref beside a handler that
    /// takes one element (`pick(row)`, an `HTMLTableRowElement`) compiles with a key on every row,
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[corten::script::event]
    /// pub struct RowToggled {
    ///     pub id: String,
    ///     pub selected: bool,
    /// }
    ///
    /// #[component(js)]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let row = refs();
    ///     html! {
    ///         <table>
    ///             <tbody>
    ///                 for id in ids.iter() { <tr ref={row} key={*id} on:click={js::pick(row)}><td>{*id}</td></tr> }
    ///                 <tr><td>"Total"</td></tr>
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// and not with a key on some and none on another, with that handler or with none:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[corten::script::event]
    /// pub struct RowToggled {
    ///     pub id: String,
    ///     pub selected: bool,
    /// }
    ///
    /// #[component(js)]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let row = refs();
    ///     html! {
    ///         <table>
    ///             <tbody>
    ///                 for id in ids.iter() { <tr ref={row} key={*id} on:click={js::pick(row)}><td>{*id}</td></tr> }
    ///                 <tr ref={row}><td>"Total"</td></tr>
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[component]
    /// fn StockGrid<'a>(ids: &'a [&'a str]) -> impl Render {
    ///     let row = refs();
    ///     html! {
    ///         <table>
    ///             <tbody>
    ///                 for id in ids.iter() { <tr ref={row} key={*id}><td>{*id}</td></tr> }
    ///                 <tr ref={row}><td>"Total"</td></tr>
    ///             </tbody>
    ///         </table>
    ///     }
    /// }
    /// # fn main() {}
    /// ```
    pub struct Map<T>(std::marker::PhantomData<T>);
    /// Elements with their values: `Map<HTMLTableRowElement, number>` (`K` is [`Number`],
    /// [`String`] or [`Boolean`]), a ref put with `ref={row.with(cents)}` on each element.
    pub struct Valued<T, K>(std::marker::PhantomData<(T, K)>);
    /// `Holds<Row, HTMLTableSectionElement>` (from `corten/views`): an element `T` whose children
    /// are rows of the view `Row` ([`super::view_id`] of its name), what `rows(body, Row)` takes.
    pub struct Holds<T, const VIEW: u64>(std::marker::PhantomData<T>);
    /// `Message<"count">` (from `corten`): a message of the app's catalog whose arguments are
    /// exactly these ([`super::message_id`] of the names), unfilled: `t.js().rows_selected()`.
    pub enum Message<const ARGS: u64> {}
    /// `NumberFormat` (from `corten`): the page's number format, `t.js().number()`.
    pub enum NumberFormat {}
    /// `MoneyFormat` (from `corten`): an amount's format in a currency, `t.js().money(USD)`.
    pub enum MoneyFormat {}
    /// `PercentFormat` (from `corten`): the page's percentage format, `t.js().percent(2)`, or its
    /// change format, `t.js().change(2)`.
    pub enum PercentFormat {}
    /// `DateFormat` (from `corten`): a date's format, `t.js().date(DateStyle::Medium)`.
    pub enum DateFormat {}
    /// `ElementId` (from `corten`): an element's id from its `#[derive(Id)]` type, an
    /// [`ElementId`](super::ElementId), never a string.
    pub enum ElementId {}
}

/// An element's id for a script parameter typed `ElementId` (or `ElementId[]`): a script that
/// finds an element elsewhere on the page by its id is given one the markup names by its
/// `#[derive(Id)]` type, so a renamed or misspelled id does not compile where a string would
/// find nothing.
///
/// ```
/// use corten::{prelude::*, script::ElementId};
///
/// #[derive(Id)]
/// struct SalesId;
///
/// assert_eq!(ElementId::of(&SalesId).as_str(), "sales");
///
/// fn takes<A: corten::script::Arg<corten::script::ts::ElementId>>(_: A) {}
/// takes(ElementId::of(&SalesId));
/// fn list<A: corten::script::Arg<corten::script::ts::Array<corten::script::ts::ElementId>>>(_: A) {}
/// list([ElementId::of(&SalesId)]);
/// ```
///
/// A string is not one, alone or in a list:
///
/// ```compile_fail,E0277
/// fn takes<A: corten::script::Arg<corten::script::ts::ElementId>>(_: A) {}
/// takes("sales");
/// ```
///
/// ```compile_fail,E0277
/// fn list<A: corten::script::Arg<corten::script::ts::Array<corten::script::ts::ElementId>>>(_: A) {}
/// list(["sales"]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementId(String);

impl From<ElementId> for String {
    fn from(id: ElementId) -> Self {
        id.0
    }
}

impl ElementId {
    /// The id `id` writes on its element.
    pub fn of(id: &impl crate::view::Id) -> Self {
        let mut out = String::new();
        id.write_id(&mut out);
        // `write_id` escapes for an attribute; the script gets the id itself.
        if out.contains('&') {
            out =
                out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        }
        Self(out)
    }

    /// The id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a `Message<"a" | "b">` parameter and a message with the arguments `a` and `b` are both
/// checked by: FNV-1a of the names, sorted and joined by commas. Used by the code
/// `messages!` and `#[component(js)]` generate.
#[doc(hidden)]
pub const fn message_id(names: &[&str]) -> u64 {
    // Sorted without allocating: each round takes the smallest name above the last one taken.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut last: Option<&str> = None;
    let mut first = true;
    loop {
        let mut next: Option<&str> = None;
        let mut i = 0;
        while i < names.len() {
            let name = names[i];
            let above = match last {
                Some(last) => less(last, name),
                None => true,
            };
            let below = match next {
                Some(next) => less(name, next),
                None => true,
            };
            if above && below {
                next = Some(name);
            }
            i += 1;
        }
        let Some(name) = next else { return hash };
        if !first {
            hash = (hash ^ b',' as u64).wrapping_mul(0x0100_0000_01b3);
        }
        first = false;
        let bytes = name.as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            hash = (hash ^ bytes[j] as u64).wrapping_mul(0x0100_0000_01b3);
            j += 1;
        }
        last = Some(name);
    }
}

/// `a < b`, byte by byte, in a const fn.
const fn less(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
        i += 1;
    }
    a.len() < b.len()
}

// Every deferred view captures its construction owner. Read that pointer
// alone, not a copy of the whole frame, so an immediate draw can fold it away.
struct Scopes {
    /// The nearest root in the output, for refs and handler qualification.
    rendering: Cell<__private::Owner>,
    into: Cell<usize>,
    /// The owner of the view building markup, which may differ from the nearest root.
    building: Cell<__private::Owner>,
}

thread_local! {
    static SCOPES: Scopes = const {
        Scopes { rendering: Cell::new(&None), into: Cell::new(0), building: Cell::new(&None) }
    };
    /// The script modules the page's handlers use, while a page renders.
    static MODULES: RefCell<Option<Vec<&'static str>>> = const { RefCell::new(None) };
}

/// Debug builds: the keys a component's keyed refs have had while it renders, so two elements of
/// one ref whose keys the browser reads as equal, or one whose `key={..}` wrote none (`None`),
/// stop the render, as an integer past 2^53 does. A handler's `Map<string, El>` would hold one
/// entry for the two, or one under `null`. Keys follow the runtime's query for a ref's elements:
/// those in a `<template>`'s or a `<noscript>`'s content are not the page's and are not recorded,
/// and those a view writes into a string of its own (`html! { .. }.to_html()` in an attribute, a
/// component's `children.to_html()`) are not its component's render's. A key is read as the browser reads it when it is written as Corten writes text; one written
/// otherwise (a custom `AttrValue`) is left out rather than guessed at. The page's other renders
/// (a patch, rows a script adds) are not seen. Whether the check runs is `corten-run`'s own
/// debug-assertions setting: the code `html!` writes calls it in every build.
#[cfg(debug_assertions)]
mod keys {
    use std::cell::{Cell, RefCell};
    use std::collections::HashSet;

    /// A ref of a component: its component's name and its own.
    type RefName = (&'static str, &'static str);
    /// A component's refs' keys so far, by ref, each as the browser reads it.
    type Keys = HashSet<(&'static str, String)>;
    /// The string an element or a component's render is written into, by its address.
    type Buffer = usize;
    /// The string a keyed element is written into, and its ref and key (as written,
    /// ` data-key="a"`), while its tag is being written.
    type Tag = (Buffer, Option<RefName>, Option<String>);

    thread_local! {
        /// Each component rendering (`scoped`), innermost last, with the string it is written into
        /// (none known for a bare `scoped`) and its refs' keys.
        static RENDERING: RefCell<Vec<(&'static str, Option<Buffer>, Keys)>> = const { RefCell::new(Vec::new()) };
        /// The keyed elements whose tags are being written, innermost last: a render in a ref's
        /// or a key's expression writes its own above the element's.
        static TAGS: RefCell<Vec<Tag>> = const { RefCell::new(Vec::new()) };
        /// How many `<template>`s' or `<noscript>`s' content is being written.
        static UNQUERIED: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn enter(scope: &'static str, into: Option<Buffer>) {
        RENDERING.with(|r| r.borrow_mut().push((scope, into, HashSet::new())));
    }

    pub(super) fn leave() {
        RENDERING.with(|r| r.borrow_mut().pop());
    }

    /// A keyed element's tag begins: its ref and key are noted on it until it ends.
    pub(super) fn open(into: Buffer) {
        TAGS.with(|t| t.borrow_mut().push((into, None, None)));
    }

    /// Its tag ends: checks its key, or, when a render unwinds (`checked` is false), drops it.
    pub(super) fn close(checked: bool) {
        let tag = TAGS.with(|t| t.borrow_mut().pop());
        if !checked || UNQUERIED.with(Cell::get) > 0 {
            return;
        }
        if let Some((into, Some(at), Some(written))) = tag {
            check(at, &written, into);
        }
    }

    pub(super) fn ref_written(at: RefName) {
        TAGS.with(|t| {
            if let Some(tag) = t.borrow_mut().last_mut() {
                tag.1 = Some(at);
            }
        });
    }

    pub(super) fn key_written(written: &str) {
        TAGS.with(|t| {
            if let Some(tag) = t.borrow_mut().last_mut() {
                tag.2 = Some(written.to_owned());
            }
        });
    }

    /// A `<template>`'s or a `<noscript>`'s content is being written, or is no longer.
    pub(super) fn unqueried(inside: bool) {
        UNQUERIED.with(|t| t.set(if inside { t.get() + 1 } else { t.get().saturating_sub(1) }));
    }

    fn check((scope, name): RefName, written: &str, into: Buffer) {
        // The innermost render of the ref's component holds it, as the page's `data-scope` root
        // nearest the element does, when the element is written into that render's string: one a
        // view writes into a string of its own (an attribute's text, say) is not among its elements.
        let theirs = RENDERING.with(|r| {
            r.borrow().iter().rev().find(|(at, ..)| *at == scope).is_none_or(|(_, own, _)| own.is_none_or(|own| own == into))
        });
        if !theirs {
            return;
        }
        let key = match read(written) {
            Read::Key(key) => key,
            Read::Unknown => return,
            Read::Absent => panic!(
                "an element of ref {name} in {scope} has a key={{..}} that wrote no key (None or false), so a handler's \
                 Map<string, ..> would get it under null: give every element of the ref a key"
            ),
        };
        let repeated = RENDERING.with(|r| {
            r.borrow_mut()
                .iter_mut()
                .rev()
                .find(|(at, ..)| *at == scope)
                .is_some_and(|(.., seen)| !seen.insert((name, key.clone())))
        });
        if repeated {
            panic!(
                "two elements of ref {name} in one {scope} have the key {key:?} as the browser reads it, so a handler's \
                 Map<string, ..> would hold only the later: give each element of the ref a key of its own"
            );
        }
    }

    /// A key as a browser reads it (`getAttribute`).
    #[derive(Debug, PartialEq)]
    pub(super) enum Read {
        /// No attribute: `key={None}` or `key={false}`.
        Absent,
        /// A value Corten's escapers would not write: one not double-quoted, with a `"` inside,
        /// or with an `&` that starts none of their five references. Only a custom `AttrValue`
        /// writes one, and decoding it as a browser does is the HTML standard's character
        /// reference rules, so it is not checked.
        Unknown,
        Key(String),
    }

    /// The references Corten's escapers write (`corten::html::escape`, `escape_into`, `html!`'s
    /// text), with the characters they stand for.
    const REFERENCES: [(&str, char); 5] = [("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"'), ("&#39;", '\'')];

    /// What `getAttribute` returns for a key as written: nothing for no attribute, `""` for one
    /// without a value (`key={true}`), and a value with its line breaks as the parser reads them
    /// (CR LF and CR are LF, NUL is U+FFFD) and Corten's five references decoded.
    pub(super) fn read(written: &str) -> Read {
        if written.is_empty() {
            return Read::Absent;
        }
        let Some((_, value)) = written.split_once('=') else { return Read::Key(String::new()) };
        let Some(value) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else { return Read::Unknown };
        if value.contains('"') {
            return Read::Unknown;
        }
        let value = value.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "\u{FFFD}");
        let mut read = String::with_capacity(value.len());
        let mut rest = value.as_str();
        while let Some(at) = rest.find('&') {
            read.push_str(&rest[..at]);
            rest = &rest[at..];
            let Some((reference, c)) = REFERENCES.into_iter().find(|(reference, _)| rest.starts_with(reference)) else {
                return Read::Unknown;
            };
            read.push(c);
            rest = &rest[reference.len()..];
        }
        read.push_str(rest);
        Read::Key(read)
    }
}
/// The module of numbers, money and dates for a script (`js/format.js`, minified into
/// `js/dist/format.js`): served with the app's scripts, and loaded by the pages whose handlers
/// take a format (`t.js().money(USD)`), not by every page with the runtime. Not a name a
/// component's script can have (they are snake_case).
pub(crate) const FORMAT_MODULE: &str = "corten-format";

/// [`FORMAT_MODULE`]'s source.
pub(crate) const FORMAT_JS: &str = include_str!("../js/dist/format.js");

/// The module that finds the control a handler is given for a form field (`js/field.js`,
/// minified into `js/dist/field.js`): served with the app's scripts, and loaded by the pages
/// whose handlers take a field (`js::fill(f.weight)`), not by every page with the runtime.
pub(crate) const FIELD_MODULE: &str = "corten-field";

/// [`FIELD_MODULE`]'s source.
pub(crate) const FIELD_JS: &str = include_str!("../js/dist/field.js");

/// The module of `shortcut` for a script (`js/keys.js`, minified into `js/dist/keys.js`), which
/// scripts import as `corten/keys`: served with the app's scripts when one imports it (the import
/// map names it then), and preloaded with each script that does. Its name is the one
/// `corten-macros` writes into such a script's imports.
pub(crate) const KEYS_MODULE: &str = "corten-keys";

/// [`KEYS_MODULE`]'s source.
pub(crate) const KEYS_JS: &str = include_str!("../js/dist/keys.js");

/// The module of `read` for a script (`js/read.js`, minified into `js/dist/read.js`), which
/// scripts import as `corten/read`: served and preloaded as [`KEYS_MODULE`] is.
pub(crate) const READ_MODULE: &str = "corten-read";

/// [`READ_MODULE`]'s source.
pub(crate) const READ_JS: &str = include_str!("../js/dist/read.js");

/// The module of a view's side of an MCP Apps host (`js/host.js`), which scripts import as
/// `corten/host`: in a view's document (`agent::Ui::view`) it is part of the runtime the document
/// holds (`js/dist/embed.js`); on a page, where nothing frames it for a host, it is this build of
/// the same functions doing nothing (`js/dist/host.js`), served and preloaded as [`KEYS_MODULE`]
/// is, so a component a page and a view share loads on both.
pub(crate) const HOST_MODULE: &str = "corten-host";

/// [`HOST_MODULE`]'s source, as a page gets it.
pub(crate) const HOST_JS: &str = include_str!("../js/dist/host.js");

/// Corten's modules a script imports by name, each served with the app's scripts only when a
/// listed script imports it (its scripts are linked to it then), and preloaded with each script that
/// does: (the name scripts import, the module it is served as, its source, what it is called in
/// an error). `corten-macros` writes the module's name into such a script's imports.
pub(crate) const IMPORTED: &[(&str, &str, &str, &str)] = &[
    ("corten/keys", KEYS_MODULE, KEYS_JS, "keys"),
    ("corten/read", READ_MODULE, READ_JS, "read"),
    ("corten/host", HOST_MODULE, HOST_JS, "host"),
];

/// The module that sends a `data-patch` form's multipart body by `XMLHttpRequest` to report its
/// progress (`js/upload.js`, minified into `js/dist/upload.js`): served with the app's scripts,
/// and loaded by the pages with a form that has an `on:corten:progress` handler, not by every
/// page with the runtime.
pub(crate) const UPLOAD_MODULE: &str = "corten-upload";

/// [`UPLOAD_MODULE`]'s source.
pub(crate) const UPLOAD_JS: &str = include_str!("../js/dist/upload.js");

/// The reads of the parts a page waits for (`ReadAgain::now`, [`crate::PART_JS`]): noted by the
/// tag that draws one, so the page's head preloads it with the runtime (served beside it, at
/// [`crate::part_path`], not with the app's scripts). Not a name a component's script can have.
pub(crate) const PART_MODULE: &str = "corten-part";

/// Notes that the page rendering uses script module `name`, so its head loads it.
pub(crate) fn uses(name: &'static str) {
    MODULES.with(|m| {
        if let Some(list) = m.borrow_mut().as_mut() {
            if !list.contains(&name) {
                list.push(name);
            }
        }
    });
}

/// Runs `render` and returns the script modules its handlers use, in first-use order.
pub(crate) fn collect<T>(render: impl FnOnce() -> T) -> (T, Vec<&'static str>) {
    let (value, list) = crate::gather(&MODULES, Vec::new(), render);
    (value, list.unwrap_or_default())
}

/// Used by the code `#[component]`, `html!`, `script!` and `#[event]` generate. Not a public API.
#[doc(hidden)]
pub mod __private {
    use super::*;

    /// A form on the page has an `on:corten:progress` handler, so the page loads the upload module.
    #[inline]
    pub fn uses_upload() {
        uses(UPLOAD_MODULE);
    }

    /// Where an argument is written: the component rendering and the one that made the handler.
    pub struct Ctx {
        current: Option<&'static str>,
        home: Option<&'static str>,
        declared_home: bool,
    }

    impl Ctx {
        pub(crate) const UNSCOPED: Self = Self { current: None, home: None, declared_home: false };
    }

    /// An argument, written with the parameter type it was checked against.
    pub trait WriteArg {
        fn write_arg(&self, ctx: &Ctx, out: &mut String);
    }

    /// An argument and its parameter's type.
    pub struct Typed<A, P>(A, PhantomData<fn() -> P>);

    impl<A: Arg<P>, P> Typed<A, P> {
        #[inline]
        pub fn new(arg: A) -> Self {
            Typed(arg, PhantomData)
        }
    }

    impl<A: Arg<P>, P> WriteArg for Typed<A, P> {
        #[inline]
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            self.0.write_arg(ctx, out)
        }
    }

    /// Only `#[component]` makes refs.
    #[diagnostic::on_unimplemented(
        message = "refs() names a component's elements: write `let (rows, rest) = refs();` at the top of a #[component]'s body",
        label = "outside a component's top level"
    )]
    pub trait Refs {}

    /// The arguments of a call: a tuple of up to twelve, and for more, `Both` of two halves, each a
    /// tuple or `Both` again. A tuple's impls stop at a fixed length, so a longer call nests; its
    /// depth (which the compiler's recursion limit bounds) grows with the logarithm of the count,
    /// and a call of twelve or fewer is the tuple it always was. A half is never empty.
    pub trait Args {
        /// The arguments, comma-separated.
        fn write_args(&self, ctx: &Ctx, out: &mut String);

        /// The arguments after others: a comma, then them.
        #[inline]
        fn write_rest(&self, ctx: &Ctx, out: &mut String) {
            out.push(',');
            self.write_args(ctx, out);
        }
    }

    /// The two halves of a call's arguments past twelve.
    pub struct Both<L, R>(pub L, pub R);

    impl<L: Args, R: Args> Args for Both<L, R> {
        #[inline]
        fn write_args(&self, ctx: &Ctx, out: &mut String) {
            self.0.write_args(ctx, out);
            self.1.write_rest(ctx, out);
        }
    }

    macro_rules! args {
        ($(($($name:ident),*)),*) => {$(
            impl<$($name: WriteArg),*> Args for ($($name,)*) {
                #[allow(non_snake_case, unused_variables, unused_assignments, unused_mut)]
                fn write_args(&self, ctx: &Ctx, out: &mut String) {
                    let ($($name,)*) = self;
                    let mut first = true;
                    $(
                        if !first { out.push(','); }
                        first = false;
                        $name.write_arg(ctx, out);
                    )*
                }
            }
        )*};
    }
    // The longest tuple here is corten-macros' `TUPLE` (in its `script.rs`): a call past it is
    // held in `Both`. The two change together.
    args!(
        (),
        (A),
        (A, B),
        (A, B, C),
        (A, B, C, D),
        (A, B, C, D, E),
        (A, B, C, D, E, F),
        (A, B, C, D, E, F, G),
        (A, B, C, D, E, F, G, H),
        (A, B, C, D, E, F, G, H, I),
        (A, B, C, D, E, F, G, H, I, J),
        (A, B, C, D, E, F, G, H, I, J, K),
        (A, B, C, D, E, F, G, H, I, J, K, L)
    );

    /// One field of a group (a JSDoc `@typedef` the markup builds as a Rust struct):
    /// `name:` and the argument, after a comma unless it is the first.
    #[inline]
    pub fn group_field<A: Arg<P>, P>(first: bool, name: &str, arg: &A, ctx: &Ctx, out: &mut String) {
        if !first {
            out.push(',');
        }
        out.push_str(name);
        out.push(':');
        arg.write_arg(ctx, out);
    }

    /// A call of one handler: `module.name(args)`.
    pub struct Call<A> {
        module: &'static str,
        name: &'static str,
        home: Option<&'static str>,
        /// The component script declares its owner, even when called in markup built elsewhere.
        declared_home: bool,
        /// Its script imports `keep`, so the runtime needs its home.
        keeps: bool,
        /// A shared module's own component, marked rendered for the dev check (debug builds).
        #[cfg_attr(not(debug_assertions), allow(dead_code))]
        owner: Option<&'static Component>,
        args: A,
    }

    impl<A> Call<A> {
        #[inline]
        pub fn new(
            module: &'static str,
            name: &'static str,
            home: Option<&'static str>,
            declared_home: bool,
            keeps: bool,
            owner: Option<&'static Component>,
            args: A,
        ) -> Self {
            Call { module, name, home, declared_home, keeps, owner, args }
        }
    }

    /// The scoped component rendering: a `script!` module's or an unscoped component's handlers
    /// belong to it.
    #[inline]
    pub fn current_scope() -> Option<&'static str> {
        SCOPES.with(|s| *s.rendering.get())
    }

    // Materializing a nested view (including Req::rendered) opens a different
    // destination. The active component still owns the call, not that buffer.
    #[inline]
    fn nearest(out: &String) -> Option<&'static str> {
        SCOPES.with(|s| if s.into.get() == buffer(out) { *s.rendering.get() } else { None })
    }

    /// The macro supplies a promoted constant. A snapshot, including the absence of an
    /// owner, takes one non-null pointer rather than a full string slice.
    pub type Owner = &'static Option<&'static str>;

    #[inline]
    pub fn markup_scope() -> Owner {
        SCOPES.with(|s| s.building.get())
    }

    /// Restore only the construction context. Refs and relative handler addresses still
    /// resolve against the nearest root in the output.
    #[inline]
    pub(crate) fn with_markup_scope<T>(owner: Owner, draw: impl FnOnce() -> T) -> T {
        struct Restore(Owner);
        impl Drop for Restore {
            #[inline]
            fn drop(&mut self) {
                SCOPES.with(|s| s.building.set(self.0));
            }
        }
        // When a component builds and renders a view together, inlining can prove
        // the owner is already installed. Equal names at distinct addresses just
        // take the guarded path. Keep one call site for the renderer either way.
        let previous = markup_scope();
        let _restore = if std::ptr::eq(owner, previous) {
            None
        } else {
            SCOPES.with(|s| s.building.set(owner));
            Some(Restore(previous))
        };
        draw()
    }

    impl<A: Args> Bind for Call<A> {
        fn write_bind(&self, out: &mut String) {
            uses(self.module);
            #[cfg(debug_assertions)]
            if let Some(owner) = self.owner {
                crate::style::__private::rendered(owner);
            }
            out.push_str(self.module);
            out.push('.');
            out.push_str(self.name);
            out.push('(');
            let current = nearest(out);
            self.args.write_args(&Ctx { current, home: self.home, declared_home: self.declared_home }, out);
            out.push(')');
            // A parent's handler on a child's element: `/form` names the component it belongs to,
            // whose state `keep` gives it (the element's nearest root is the child's). Only a
            // script that keeps state needs it.
            if let (true, Some(home)) = (self.keeps, self.home) {
                if current != Some(home) {
                    out.push('/');
                    out.push_str(home);
                }
            }
        }
    }

    /// Marks the component whose markup renders while `f` runs.
    #[inline]
    pub fn scoped<T>(scope: Owner, f: impl FnOnce() -> T) -> T {
        scoped_at(scope, None, f)
    }

    /// [`scoped`] for a component's render into `out`, which `f` is given: debug builds count the
    /// keys of its refs' elements written into `out`, not those of a view its markup renders into a
    /// string of its own (`html! { .. }.to_html()` in an attribute). The same buffer
    /// identity decides whether a handler can use a relative address in all builds.
    #[inline]
    pub fn scoped_into<T>(scope: Owner, out: &mut String, f: impl FnOnce(&mut String) -> T) -> T {
        let into = buffer(out);
        scoped_at(scope, Some(into), || f(out))
    }

    /// The string `out` by its address, stable during the exclusive borrow.
    #[inline]
    fn buffer(out: &String) -> usize {
        std::ptr::from_ref(out) as usize
    }

    #[inline]
    fn scoped_at<T>(scope: Owner, into: Option<usize>, f: impl FnOnce() -> T) -> T {
        struct Restore(Owner, usize, Owner);
        impl Drop for Restore {
            #[inline]
            fn drop(&mut self) {
                SCOPES.with(|s| {
                    s.rendering.set(self.0);
                    s.into.set(self.1);
                    s.building.set(self.2);
                });
                #[cfg(debug_assertions)]
                keys::leave();
            }
        }
        #[cfg(debug_assertions)]
        keys::enter(scope.expect("a component scope has a name"), into);
        let _restore = SCOPES
            .with(|s| Restore(s.rendering.replace(scope), s.into.replace(into.unwrap_or_default()), s.building.replace(scope)));
        f()
    }

    /// `let (rows, rest) = refs();`: each name, made by `#[component]`.
    #[inline]
    pub const fn new_ref<T, V, W, K>(scope: &'static str, name: &'static str) -> Ref<T, V, W, K> {
        Ref { scope, name, kind: PhantomData, value: PhantomData }
    }

    /// Carries the declaration's type arguments into the bundle getter without parsing Rust types.
    pub trait ExportRef {
        type Exported;
    }
    impl<T, V, W, K> ExportRef for Ref<T, V, W, K> {
        type Exported = Ref<T, V, W, K, true>;
    }

    /// A bundle getter makes the same ref for page and patch, qualified only in `data-ref`.
    #[inline]
    pub const fn new_exported_ref<T, V, W, K>(scope: &'static str, name: &'static str) -> Ref<T, V, W, K, true> {
        Ref { scope, name, kind: PhantomData, value: PhantomData }
    }

    /// An exported ref as its owner holds it: the plain `Ref` its declaration says.
    #[inline]
    pub const fn own_ref<T, V, W, K>(exported: Ref<T, V, W, K, true>) -> Ref<T, V, W, K> {
        new_ref(exported.scope, exported.name)
    }

    /// A ref of another component's markup is written with its component: `offer-list/rows`.
    fn qualified(out: &mut String, owner: &'static str, current: Option<&'static str>) {
        // A local ref and its root usually share a string literal. Equal names
        // need not share storage, so pointer equality is only a shortcut.
        if !current.is_some_and(|name| std::ptr::eq(name, owner) || name == owner) {
            out.push_str(owner);
            out.push('/');
        }
    }

    /// What `ref={..}` takes on an element with a key (`K` is [`Keyed`]) or without one
    /// ([`NoKey`]): a ref, which gives its element no value, or a ref with one (`row.with(cents)`).
    #[diagnostic::on_unimplemented(
        message = "every element of a ref gives its script a value of one kind or none, and has a key={{..}} or none, and a ref={{..}} here does not: {Self}",
        label = "a ref={{..}} in this markup gives what the ref's other elements or its handlers do not take, or has a key={{..}} they do not",
        note = "a handler parameter typed Map<El, number> takes a ref whose every element gives a number, ref={{row.with(cents)}}; \
                ref={{row}} gives none; Map<string, El> takes a ref whose every element has a key={{..}}, and a component's prop \
                for such a ref names it Ref<El, NoRows, NoValue, Keyed>"
    )]
    pub trait RefAttr<E, V, K> {
        fn write_ref(&self, out: &mut String);
    }
    /// An element that holds `Self` ([`NoRows`] or [`RowsOf`]) takes a ref that says it holds `V`: the
    /// same. A bound of its own, so a list whose loop is missing is told what to write; its one
    /// impl fixes a `V` nothing else has.
    #[diagnostic::on_unimplemented(
        message = "the children of the element with this ref are not what the ref's handlers, or the prop it came in, say they are",
        label = "this element's children are not the loop of <Row .. /> that a Holds<Row, El> takes, or its prop does not say that they are",
        note = "a handler parameter typed Holds<Row, El> takes a ref whose element holds a loop of <Row .. /> and nothing else \
                (a <template> holds one <Row .. />). A list the server draws empty keeps its loop: for id in [0; 0] {{ <Row id={{id}} /> }}",
        note = "a component's prop for such a ref names it Ref<El, RowsOf<{{ view_id(\"Row\") }}>>, and Ref<El> for any other element"
    )]
    pub trait HoldsWhat<V> {}
    impl<V> HoldsWhat<V> for V {}
    /// ` data-ref="rows"`.
    #[inline]
    fn data_ref<T, V, W, K: KeyKind, const EXPORTED: bool>(r: &Ref<T, V, W, K, EXPORTED>, out: &mut String) {
        out.push_str(" data-ref=\"");
        qualified(out, r.scope, if EXPORTED { None } else { nearest(out) });
        out.push_str(r.name);
        out.push('"');
        K::written(r.scope, r.name);
    }
    impl<E, H: HoldsWhat<V>, V, K: KeyKind, const EXPORTED: bool> RefAttr<E, H, K> for Ref<E, V, NoValue, K, EXPORTED> {
        #[inline]
        fn write_ref(&self, out: &mut String) {
            data_ref(self, out)
        }
    }
    /// ` data-ref-value='1250'`: the value as JSON, single-quoted as `data-on` is, so a string
    /// keeps its quotes (`docs/design.md#choice-ref-values`).
    impl<E, H: HoldsWhat<V>, V, K: KeyKind, X: RefValue, const EXPORTED: bool> RefAttr<E, H, K> for Valued<E, V, X, K, EXPORTED> {
        #[inline]
        fn write_ref(&self, out: &mut String) {
            data_ref(&self.at, out);
            out.push_str(" data-ref-value='");
            self.value.write_value(out);
            out.push('\'');
        }
    }

    /// ` data-ref="rows"` on an element of interface `E` that holds `V`, with a key or without
    /// (`K`), which makes `rows` a `Ref<E, V, NoValue, K>` (with ` data-ref-value='..'` for
    /// `rows.with(..)`, whose value fixes its third type).
    #[inline]
    pub fn ref_attr<E, V, K>(r: &impl RefAttr<E, V, K>, out: &mut String) {
        r.write_ref(out)
    }

    /// `ref={trigger as HTMLElement}` on an element of interface `E`: `trigger` is a `Ref<W>`,
    /// and every `E` it is on must be a `W`.
    #[inline]
    pub fn ref_attr_as<E: el::SubOf<W>, W, V, K>(r: &impl RefAttr<W, V, K>, out: &mut String) {
        ref_attr(r, out)
    }

    /// Whether the elements of a ref have keys ([`Keyed`]) or not ([`NoKey`]): debug builds note
    /// a keyed one's element, to check its key ([`key_written`]).
    pub trait KeyKind {
        #[inline]
        fn written(_scope: &'static str, _name: &'static str) {}
    }
    impl KeyKind for NoKey {}
    impl KeyKind for Keyed {
        #[inline]
        fn written(_scope: &'static str, _name: &'static str) {
            #[cfg(debug_assertions)]
            keys::ref_written((_scope, _name));
        }
    }

    /// ` data-key=".."` as written on an element with a keyed ref: debug builds stop when two of
    /// the ref's elements in one render of its component have keys the browser reads as equal,
    /// or one has none. The code `html!` writes calls it between a [`KeyTag`]'s `open` and
    /// `close`, in every build: what it does is decided here, by `corten-run`'s debug-assertions
    /// setting, so the app's own cannot leave half the check on. In a release build it is empty.
    #[inline]
    pub fn key_written(_written: &str) {
        #[cfg(debug_assertions)]
        keys::key_written(_written);
    }

    /// [`key_written`] for a `key={..}`, which `out` holds from `from` on.
    #[inline]
    pub fn key_written_from(_out: &str, _from: usize) {
        #[cfg(debug_assertions)]
        keys::key_written(&_out[_from..]);
    }

    /// The start tag of an element with a keyed ref, written into `out`, held while its attributes
    /// are written, so its ref and key are checked together even when an attribute's expression
    /// renders another view. The code `html!` writes holds it in every build; one dropped without `close` (a
    /// render that unwinds) is let go unchecked. In a release build it is an empty value with no
    /// `Drop`.
    pub struct KeyTag(());

    impl KeyTag {
        #[inline]
        pub fn open(_out: &String) -> Self {
            #[cfg(debug_assertions)]
            keys::open(buffer(_out));
            KeyTag(())
        }

        /// Its attributes are written: checks its key.
        #[inline]
        pub fn close(self) {
            std::mem::forget(self);
            #[cfg(debug_assertions)]
            keys::close(true);
        }
    }

    #[cfg(debug_assertions)]
    impl Drop for KeyTag {
        fn drop(&mut self) {
            keys::close(false);
        }
    }

    /// A `<template>`'s or a `<noscript>`'s content, held while it is written: the runtime's
    /// query for a ref's elements does not reach it, so debug builds record none of its keys. The
    /// code `html!` writes holds it in every build, and `end` or a drop ends the content, a render
    /// that unwinds included. In a release build it is an empty value with no `Drop`.
    pub struct UnqueriedContent(());

    impl UnqueriedContent {
        #[inline]
        pub fn open() -> Self {
            #[cfg(debug_assertions)]
            keys::unqueried(true);
            UnqueriedContent(())
        }

        /// The content is written.
        #[inline]
        pub fn end(self) {}
    }

    #[cfg(debug_assertions)]
    impl Drop for UnqueriedContent {
        fn drop(&mut self) {
            keys::unqueried(false);
        }
    }
    /// ` data-on='click:m.f(..) input:m.g(..)'`, or nothing when no handler is there. Single-quoted,
    /// so the JSON in its arguments keeps its quotes as they are (`docs/design.md#choice-data-on-single-quoted`).
    // At the call site the slice length and usually the handler are known.
    // In particular a single binding needs neither a loop nor a virtual present() call.
    #[inline(always)]
    pub fn data_on(out: &mut String, binds: &[(&str, &dyn Bind)]) {
        let mut first = true;
        for (event, bind) in binds {
            if !bind.present() {
                continue;
            }
            out.push_str(if first { " data-on='" } else { " " });
            first = false;
            out.push_str(event);
            out.push(':');
            bind.write_bind(out);
        }
        if !first {
            out.push('\'');
        }
    }

    /// `event` in an `on:` handler: the event, of type `E`.
    pub struct EventKw<E>(PhantomData<fn() -> E>);
    impl<E> EventKw<E> {
        pub const NEW: Self = EventKw(PhantomData);
    }
    impl<E> Clone for EventKw<E> {
        fn clone(&self) -> Self {
            *self
        }
    }
    impl<E> Copy for EventKw<E> {}
    /// `target`: the element with the `on:`, of interface `T`.
    pub struct TargetKw<T>(PhantomData<fn() -> T>);
    impl<T> TargetKw<T> {
        pub const NEW: Self = TargetKw(PhantomData);
    }
    impl<T> Clone for TargetKw<T> {
        fn clone(&self) -> Self {
            *self
        }
    }
    impl<T> Copy for TargetKw<T> {}
    /// `signal`: aborts when the element with the `on:` leaves the page.
    #[derive(Clone, Copy)]
    pub struct SignalKw;

    // Capture before deferring the view. LOCAL is the supplying component's
    // declaration, not a guess from the owner's name or the current output.
    #[derive(Clone, Copy)]
    pub struct ScopeKw<const LOCAL: bool>(Option<&'static str>);

    impl<const LOCAL: bool> ScopeKw<LOCAL> {
        #[inline]
        pub fn capture() -> Self {
            Self(*markup_scope())
        }
    }
    pub enum Shared {}
    pub enum Rootless {}

    // Only a parameter that accepts scope needs this extra proof. Keep Arg
    // itself open to user implementations and to type-preserving helpers.
    #[diagnostic::on_unimplemented(
        message = "this handler cannot supply the required scope",
        note = "scope requires #[component(root)] on the script owner or, for a shared handler, on the supplying component"
    )]
    pub trait Accepted<Site> {}
    impl<A: super::NonScope, Site> Accepted<Site> for A {}
    impl Accepted<Shared> for ScopeKw<true> {}

    #[cfg(feature = "json")]
    impl<T: crate::json::ToJson> super::NonScope for T {}
    impl<T, V, W, K, const EXPORTED: bool> super::NonScope for Ref<T, V, W, K, EXPORTED> {}
    impl<T> super::NonScope for Closest<T> {}
    impl<T> super::NonScope for TargetKw<T> {}
    impl<E> super::NonScope for EventKw<E> {}
    impl super::NonScope for SignalKw {}

    /// What a parameter type gets for a ref of an `T` that holds `V`, whose elements give values
    /// of kind `W` and have keys or not (`K`): the first element (`@`), every one (`*`), every one
    /// by its key (`#`), or every one with its value (`=`).
    #[diagnostic::on_unimplemented(
        message = "the handler's JSDoc type {Self} does not fit this ref, an {T} that holds {V} and gives {W}",
        label = "a ref of an {T} that holds {V} and gives {W}",
        note = "Holds<Row, ..> takes a ref whose element the markup fills with Row views only (a for loop of <Row .. />, \
                also when the server draws none: for id in [0; 0] {{ <Row id={{id}} /> }}; or one <Row .. /> in a \
                <template>); RowsOf and Holds name the view by view_id(\"Row\"); \
                Map<El, number> takes a ref whose every element gives a number, ref={{row.with(cents)}}"
    )]
    pub trait RefParam<T, V, W, K> {
        const SIGIL: &'static str;
    }
    // An element type takes the first element: `impl RefParam<T, V, W, K> for HTMLButtonElement` and the
    // others, from `el`'s list (one impl each, so a mismatched Holds gets this trait's message).
    impl<T: el::SubOf<P>, P: el::Elem, V, W, K> RefParam<T, V, W, K> for ts::Array<P> {
        const SIGIL: &'static str = "*";
    }
    impl<T: el::SubOf<P>, P: el::Elem, V, W, K: HasKeys> RefParam<T, V, W, K> for ts::Map<P> {
        const SIGIL: &'static str = "#";
    }
    impl<T: el::SubOf<P>, P: el::Elem, V, W, K> RefParam<T, V, W, K> for ts::Valued<P, W> {
        const SIGIL: &'static str = "=";
    }
    impl<T: el::SubOf<P>, P: el::Elem, const VIEW: u64, W, K> RefParam<T, RowsOf<VIEW>, W, K> for ts::Holds<P, VIEW> {
        const SIGIL: &'static str = "@";
    }

    /// A ref whose elements a `Map<string, El>` parameter gets by key: one put with a key on every
    /// element ([`Keyed`]). A bound of its own, so a ref without keys is told what to add.
    #[diagnostic::on_unimplemented(
        message = "the handler takes this ref's elements by key (Map<string, El>), and its elements have no key={{..}}",
        label = "a ref whose elements have no key",
        note = "add key={{..}} beside the ref on each of its elements, <td ref={{cells}} key={{item.id}}>; a component's prop for \
                a parent's keyed ref names it Ref<El, NoRows, NoValue, Keyed>"
    )]
    pub trait HasKeys {}
    impl HasKeys for Keyed {}

    /// A parameter type one element of interface `T` fits.
    pub trait OneParam<T> {}
    impl<T: el::SubOf<P>, P: el::Elem> OneParam<T> for P {}
    impl<T> OneParam<T> for ts::Any {}
    impl<T, V, W, K> RefParam<T, V, W, K> for ts::Any {
        const SIGIL: &'static str = "@";
    }

    /// A parameter type an event of type `E` fits.
    pub trait EventParam<E> {}
    impl<E: ev::SubOf<P>, P: ev::EventType> EventParam<E> for P {}
    impl<E> EventParam<E> for ts::Any {}

    impl<T, V, W, K, P: RefParam<T, V, W, K>, const EXPORTED: bool> Arg<P> for Ref<T, V, W, K, EXPORTED> {
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            out.push_str(P::SIGIL);
            qualified(out, self.scope, ctx.current);
            out.push_str(self.name);
        }
    }
    impl<T, P: OneParam<T>> Arg<P> for Closest<T> {
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            out.push('^');
            qualified(out, self.0.scope, ctx.current);
            out.push_str(self.0.name);
        }
    }
    impl<T, P: OneParam<T>> Arg<P> for TargetKw<T> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            out.push_str("$t");
        }
    }
    impl<P: OneParam<el::HTMLElement>, const LOCAL: bool> Arg<P> for ScopeKw<LOCAL> {
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            out.push_str("$c");
            let home = if ctx.declared_home { ctx.home } else { self.0.or(ctx.home) };
            if let Some(home) = home {
                if ctx.current != Some(home) {
                    out.push('/');
                    out.push_str(home);
                }
            }
        }
    }
    impl<E, P: EventParam<E>> Arg<P> for EventKw<E> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            out.push_str("$e");
        }
    }
    impl Arg<ts::AbortSignal> for SignalKw {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            out.push_str("$s");
        }
    }
    impl Arg<ts::Any> for SignalKw {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            out.push_str("$s");
        }
    }

    /// A parameter type a form field fits (`js::fill(f.weight)`): the controls of the field's
    /// name in the form of the element with the handler, which the runtime finds when the handler
    /// runs and checks are of this kind. The markup that draws them may be another component's,
    /// so the compiler cannot see which kind they are (`docs/design.md#choice-field-arguments`).
    #[diagnostic::on_unimplemented(
        message = "a form field gives its handler an HTMLInputElement, an HTMLSelectElement, an HTMLTextAreaElement or HTMLInputElement[], and this parameter is {Self}",
        label = "a form field, found by its name in the handler's form when the handler runs",
        note = "type the parameter as the control the form draws for the field (HTMLInputElement[] for radios or checkboxes that share its name), or pass a ref"
    )]
    pub trait ControlParam {
        /// The kind written after `~`: one input (`i`), select (`s`) or textarea (`t`), or
        /// every input of the name (`*`).
        const KIND: char;
    }
    impl ControlParam for el::HTMLInputElement {
        const KIND: char = 'i';
    }
    impl ControlParam for el::HTMLSelectElement {
        const KIND: char = 's';
    }
    impl ControlParam for el::HTMLTextAreaElement {
        const KIND: char = 't';
    }
    impl ControlParam for ts::Array<el::HTMLInputElement> {
        const KIND: char = '*';
    }

    /// `~i"weight"`: the field's name as posted (`rules[1].kind` in a row), as a JSON string.
    impl<T, Pl: crate::form::Place, P: ControlParam> Arg<P> for crate::form::FieldName<T, Pl> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            // The runtime finds the control with a module of its own, which this page now loads.
            uses(FIELD_MODULE);
            out.push('~');
            out.push(P::KIND);
            out.push('"');
            let start = out.len();
            self.write_posted(out);
            // A name is letters, digits, `_`, `.`, brackets and a row key's `%` and `-`, unless
            // `#[serde(rename)]` gave it others.
            if !json_plain(&out[start..]) {
                let name = out.split_off(start);
                json_chars(&name, out);
            }
            out.push('"');
        }
    }

    /// `on:RowToggled={..}` names a type made with `#[event]`.
    pub fn is_event<E: DomEvent>() {}

    /// A view's number property: what `#[component(view)]` checks in debug builds, since the
    /// page holds it as a JavaScript number.
    pub trait ViewNumber {
        fn check(&self, name: &str);
    }
    macro_rules! view_numbers {
        ($($t:ty),*) => {$(
            impl ViewNumber for $t {
                #[inline]
                fn check(&self, name: &str) {
                    debug_assert!(
                        (*self as i128).unsigned_abs() <= MAX_SAFE_INTEGER,
                        "view property {name} = {self} is beyond what a JavaScript number holds exactly (2^53 - 1); make it a string"
                    );
                }
            }
        )*};
    }
    view_numbers!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);
    impl ViewNumber for f32 {
        #[inline]
        fn check(&self, _: &str) {}
    }
    impl ViewNumber for f64 {
        #[inline]
        fn check(&self, _: &str) {}
    }
    impl<T: ViewNumber + ?Sized> ViewNumber for &T {
        #[inline]
        fn check(&self, name: &str) {
            (**self).check(name)
        }
    }

    /// JavaScript's `Number.MAX_SAFE_INTEGER`.
    const MAX_SAFE_INTEGER: u128 = (1 << 53) - 1;

    /// Writes `text` as a JSON string, escaped for `data-on`'s single-quoted attribute.
    pub fn json_str(text: &str, out: &mut String) {
        out.push('"');
        json_chars(text, out);
        out.push('"');
    }

    /// Write the URL into the output first; only copy it out if JSON or HTML needs an escape.
    #[inline]
    pub(super) fn json_link(link: &dyn crate::Href, out: &mut String) {
        out.push('"');
        let start = out.len();
        link.write_link(out, false);
        if !json_plain(&out[start..]) {
            let url = out.split_off(start);
            json_chars(&url, out);
        }
        out.push('"');
    }

    /// Writes `text` as the inside of a JSON string, escaped as [`json_str`] escapes it.
    fn json_chars(text: &str, out: &mut String) {
        for c in text.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '\'' => out.push_str("&#39;"),
                c if needs_unicode_escape(c) => {
                    use std::fmt::Write;
                    let _ = write!(out, "\\u{:04x}", c as u32);
                }
                c => out.push(c),
            }
        }
    }

    /// Whether [`json_chars`] writes `c` as `\uXXXX`: a control character or a line separator.
    /// Its own test, run for each character of every string argument, so it stays this cheap.
    fn needs_unicode_escape(c: char) -> bool {
        (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}'
    }

    /// Whether [`json_chars`] writes `c` other than as it is.
    fn needs_escape(c: char) -> bool {
        matches!(c, '"' | '\\' | '&' | '<' | '>' | '\'') || needs_unicode_escape(c)
    }

    /// Whether [`json_chars`] writes `text` as it is.
    fn json_plain(text: &str) -> bool {
        !text.chars().any(needs_escape)
    }

    /// Writes JSON text into `data-on`'s single-quoted attribute: its quotes as they are, and `&`,
    /// `'`, `<` and `>` as entities. `<` and `>` need none in an attribute, but the server's own
    /// readers of its markup (a page's parts, a patch's checks) find tags by them.
    #[cfg(feature = "json")]
    pub fn json_attr(json: &str, out: &mut String) {
        let mut start = 0;
        for (i, byte) in json.bytes().enumerate() {
            let entity = match byte {
                b'&' => "&amp;",
                b'\'' => "&#39;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                _ => continue,
            };
            out.push_str(&json[start..i]);
            out.push_str(entity);
            start = i + 1;
        }
        out.push_str(&json[start..]);
    }

    /// A value as written and behind one or two references (`&&str` from `rows.iter()`).
    macro_rules! values {
        ($p:ty, |$v:ident, $out:ident| $write:expr; $($t:ty),*) => {$(
            impl Arg<$p> for $t {
                #[inline]
                fn write_arg(&self, _: &Ctx, $out: &mut String) {
                    let $v: &$t = self;
                    $write
                }
            }
            impl Arg<$p> for &$t {
                #[inline]
                fn write_arg(&self, ctx: &Ctx, out: &mut String) {
                    Arg::<$p>::write_arg(*self, ctx, out)
                }
            }
            impl Arg<$p> for &&$t {
                #[inline]
                fn write_arg(&self, ctx: &Ctx, out: &mut String) {
                    Arg::<$p>::write_arg(**self, ctx, out)
                }
            }
        )*};
    }
    values!(ts::String, |v, out| json_str(v, out); &str, String, std::borrow::Cow<'_, str>);
    // An integer is written as markup writes one (`Render`), the same digits as `Display` without
    // the formatter: a ref value is one per row.
    values!(ts::Number, |v, out| crate::view::Render::render(v, out); u8, u16, u32, i8, i16, i32);
    // A JavaScript number holds integers exactly up to 2^53; past that the browser would get a
    // different number, silently. Debug builds and tests stop there: pass such a value (a 64-bit
    // id) as a string.
    values!(ts::Number, |v, out| {
        debug_assert!(
            (*v as i128).unsigned_abs() <= MAX_SAFE_INTEGER,
            "handler argument {v} is beyond what a JavaScript number holds exactly (2^53 - 1); pass it as a string"
        );
        crate::view::Render::render(v, out);
    }; u64, usize, i64, isize);
    // JSON has no NaN or infinity.
    values!(ts::Number, |v, out| if v.is_finite() { use std::fmt::Write; let _ = write!(out, "{v}"); } else { out.push_str("null") }; f32, f64);
    values!(ts::Boolean, |v, out| out.push_str(if *v { "true" } else { "false" }); bool);

    /// `[..]` of each string, for a `string[]` parameter.
    fn json_strs<S: AsRef<str>>(items: &[S], out: &mut String) {
        out.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json_str(item.as_ref(), out);
        }
        out.push(']');
    }

    /// A list of strings, `string[]`: `values={&["above", "below"]}`, a `Vec<String>`.
    impl<S: AsRef<str>> Arg<ts::Array<ts::String>> for &[S] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(self, out)
        }
    }
    impl<S: AsRef<str>> Arg<ts::Array<ts::String>> for &&[S] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(self, out)
        }
    }
    impl<S: AsRef<str>, const N: usize> Arg<ts::Array<ts::String>> for [S; N] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(self, out)
        }
    }
    impl<S: AsRef<str>, const N: usize> Arg<ts::Array<ts::String>> for &[S; N] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(*self, out)
        }
    }
    impl<S: AsRef<str>> Arg<ts::Array<ts::String>> for Vec<S> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(self, out)
        }
    }
    impl<S: AsRef<str>> Arg<ts::Array<ts::String>> for &Vec<S> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(self, out)
        }
    }

    values!(ts::ElementId, |v, out| json_str(&v.0, out); super::ElementId);

    /// Element ids, `ElementId[]`: `[ElementId::of(&SalesId)]`, a `Vec` of them.
    impl<const N: usize> Arg<ts::Array<ts::ElementId>> for [super::ElementId; N] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(&self.iter().map(|id| id.as_str()).collect::<Vec<_>>(), out)
        }
    }
    impl<const N: usize> Arg<ts::Array<ts::ElementId>> for &[super::ElementId; N] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(&self.iter().map(|id| id.as_str()).collect::<Vec<_>>(), out)
        }
    }
    impl Arg<ts::Array<ts::ElementId>> for &[super::ElementId] {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(&self.iter().map(|id| id.as_str()).collect::<Vec<_>>(), out)
        }
    }
    impl Arg<ts::Array<ts::ElementId>> for Vec<super::ElementId> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(&self.iter().map(|id| id.as_str()).collect::<Vec<_>>(), out)
        }
    }
    impl Arg<ts::Array<ts::ElementId>> for &Vec<super::ElementId> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_strs(&self.iter().map(|id| id.as_str()).collect::<Vec<_>>(), out)
        }
    }

    /// A message for the script to fill in: its text and argument names, made when the crate compiled.
    impl<const ARGS: u64> Arg<ts::Message<ARGS>> for crate::i18n::Template<ARGS> {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            self.write_wire(out);
        }
    }

    /// A link as its URL. A reference to a route or to a link of Corten's own is one too; to any other
    /// [`crate::Href`] (an enum of links, a type parameter) it is not: `to as &dyn Href` is.
    impl<L: crate::Href> Arg<ts::String> for L {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_link(self, out)
        }
    }

    /// A feed's route, for a parameter that names its rows: written as its URL, as a `string` is.
    impl<R: crate::Route + crate::route::__private::FeedRows<T>, T> Arg<ts::FeedUrl<T>> for R {
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            <R as Arg<ts::String>>::write_arg(self, ctx, out)
        }
    }

    /// A screen's route, for a parameter that names its data: written as its URL, as a `string`
    /// is.
    impl<R: crate::Route + crate::route::__private::ScreenData<T>, T> Arg<ts::ScreenUrl<T>> for R {
        fn write_arg(&self, ctx: &Ctx, out: &mut String) {
            <R as Arg<ts::String>>::write_arg(self, ctx, out)
        }
    }

    /// A value of the Rust type a generated declaration was made from, as JSON.
    #[cfg(feature = "json")]
    impl<T: crate::json::ToJson> Arg<ts::Generated<T>> for T {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_attr(&self.to_json(), out);
        }
    }
    #[cfg(feature = "json")]
    impl<T: crate::json::ToJson> Arg<ts::Generated<T>> for &T {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_attr(&self.to_json(), out);
        }
    }

    /// Any `ToJson` value, as JSON, for a parameter typed `unknown`, which the script narrows.
    #[cfg(feature = "json")]
    impl<T: crate::json::ToJson> Arg<ts::Any> for T {
        fn write_arg(&self, _: &Ctx, out: &mut String) {
            json_attr(&self.to_json(), out);
        }
    }

    /// How `corten::types` describes a type.
    #[cfg(feature = "types")]
    pub type TsType = fn(&mut crate::json::schema::Generator) -> serde_json::Value;
    #[cfg(feature = "types")]
    pub type HandlerType = (&'static str, Option<&'static str>, TsType);
    #[cfg(not(feature = "types"))]
    pub type TsType = ();

    #[cfg(feature = "types")]
    pub const fn ts<T: crate::json::schema::ToJsonSchema + ?Sized>() -> TsType {
        T::json_schema
    }

    #[cfg(not(feature = "types"))]
    pub const fn ts<T: ?Sized>() -> TsType {}
}

#[cfg(test)]
mod tests;
