//! `#[corten::routes]` on a module of routes: each `#[route("/..", get = show)]` struct in it is a
//! typed route (`#[derive(Route)]`) with the handlers that serve it, so a route with no handler
//! does not compile; `router()` puts each handler at its route's path, or with
//! `#[corten::routes(area = Admin)]`, `area(area)` does in that area, and with
//! `#[corten::routes(api = ApiRoot)]`, `api(api)` in that API, which a router without an app may
//! serve too when the module says `standalone`. An area's or API's own prefix
//! route may have no handler. An area's is then only the prefix its routes are under, with no
//! `href`; an API's stays a route, for an endpoint added at it by hand (`Api::route`).

use proc_macro::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};

use crate::tokens::{err, is_ident, is_punct, q, stream, Error};

/// The methods a route names a handler for (axum's `routing` functions); `any` is every method,
/// and the route's only handler.
const METHODS: &[&str] = &["get", "post", "put", "delete", "patch", "head", "options", "trace", "any"];

/// A route the module routes: its struct's name, path and handlers.
struct Routed {
    name: Ident,
    path: String,
    span: Span,
    /// Each method with the path of its handler, as written.
    handlers: Vec<(Ident, TokenStream)>,
    /// The struct's arguments when it is named here (`<'_>`, or nothing); `None` when it has a
    /// type parameter, which the module cannot name.
    args: Option<String>,
    /// The rows its `get` serves when that is a feed (`rows = Level`), as written.
    rows: Option<TokenStream>,
    /// The data its `get` answers a data client with when it is a screen a script reads
    /// (`data = SetListing`), as written.
    data: Option<TokenStream>,
    /// `prefetch = cheap`, as written.
    prefetch: Option<TokenStream>,
    /// `no_store`: which handlers' answers are kept by no cache, as `NoStore` would make them.
    no_store: NoStore,
    /// Its doc comment, a line per `///`, for its operations in an OpenAPI document.
    doc: String,
    /// `gives(CartCount)`: the layout reads its `GET` page gives itself, as written.
    gives: Vec<TokenStream>,
    /// `unstaged`: served outside the stages, where it is written.
    unstaged: Option<Span>,
    /// `patches`: its `get` handler answers a patch whenever the runtime asks, where it is written.
    patches: Option<Span>,
    /// `post(sku) = set_sku`: each action's name with the path of its handler, as written.
    actions: Vec<(Ident, TokenStream)>,
    /// `without(deadline, compression)`: the stages it goes without.
    without: Option<Without>,
    /// `unchecked_origin`: the server its handler passes requests on to makes the same-origin check;
    /// where it is written.
    unchecked: Option<Span>,
    /// `tool = ".."`: the MCP tool of its one write, or of its `get` without one.
    tool: NamedTool,
    /// `tool(get) = ".."`: the MCP tool of its `get` beside a write.
    read_tool: NamedTool,
    /// The struct has no fields (`struct Save;`, `struct Save {}`), so no `FromUrl`.
    unit: bool,
}

/// What a route says of an MCP tool derived from it.
#[derive(Default)]
struct NamedTool {
    /// Its name, and where `tool` is written.
    name: Option<(String, Span)>,
    /// `tool(idempotent)`.
    idempotent: bool,
    /// `tool_output = T`: its typed output.
    output: Option<TokenStream>,
    /// `tool_description = ".."`: what it does, a string literal as written, for a route whose doc
    /// comment says something else.
    description: Option<TokenTree>,
}

/// What a route names in `without(..)` (docs/router-layers.md): four stages, each with a word because
/// a route that named it alone measured fewer cycles a request, and one check of the floor's,
/// `same_origin`, which a sign-in provider's form post from a site not known in advance cannot pass.
#[derive(Clone)]
struct Without {
    /// Where `without` is written.
    at: Span,
    words: Vec<Ident>,
}

/// Why `word` is not one of `without(..)`'s: the floor's, a stage with no word, or no stage.
fn unworded(word: &str, names: &str) -> String {
    match word {
        "unchecked_origin" => format!("{word} is no word of without(..): it goes beside the route's any = .., #[route(\"/auth/{{*rest}}\", any = pass_on, unchecked_origin)], and only where the server behind checks other sites' writes itself"),
        "host" => format!("{word} has no word: it is the floor's, kept by every route that names its stages (without(..) names one of {names})"),
        "middleware" | "security_headers" | "cache_rule" => format!(
            "{word} has no word: a route that went without it measured no saving, so every route keeps it (without(..) names one of {names}); a route that keeps no stage at all says unstaged"
        ),
        _ => format!("{word} is not a stage a route can go without: one of {names}"),
    }
}

/// The words, a bit each as `corten::stage::Words` reads them.
const WORDS: &[(&str, u8)] =
    &[("deadline", 1), ("error_pages", 2), ("compression", 4), ("allowed_origins", 8), ("same_origin", 16)];

impl Without {
    fn has(&self, word: &str) -> bool {
        self.words.iter().any(|w| w.to_string() == word)
    }

    fn word(&self, word: &str) -> Span {
        self.words.iter().find(|w| w.to_string() == word).map_or(self.at, Ident::span)
    }

    fn bits(&self) -> u8 {
        WORDS.iter().filter(|(word, _)| self.has(word)).map(|(_, bit)| bit).sum()
    }
}

/// Which of a route's handlers answer as `NoStore` would make them: none, every one (`no_store`),
/// or those of the methods named (`no_store(post)`).
#[derive(Default, Clone)]
enum NoStore {
    #[default]
    Not,
    All(Span),
    Only(Vec<Ident>),
}

impl NoStore {
    fn said(&self) -> bool {
        self.at().is_some()
    }

    /// Where the route says it.
    fn at(&self) -> Option<Span> {
        match self {
            NoStore::Not => None,
            NoStore::All(at) => Some(*at),
            NoStore::Only(methods) => methods.first().map(Ident::span),
        }
    }

    fn covers(&self, method: &Ident) -> bool {
        match self {
            NoStore::Not => false,
            NoStore::All(_) => true,
            NoStore::Only(methods) => methods.iter().any(|m| m.to_string() == method.to_string()),
        }
    }
}

/// What a struct's `#[route(..)]` says beyond its path.
#[derive(Default)]
struct Serves {
    handlers: Vec<(Ident, TokenStream)>,
    /// `rows = Level`: the rows of the feed its `get` serves.
    rows: Option<TokenStream>,
    /// `data = SetListing`: the data of the screen its `get` answers (`HtmlResult<Screen<..>>`).
    data: Option<TokenStream>,
    /// `prefetch = cheap`: the function of the route that says which URLs a hover may fetch.
    prefetch: Option<TokenStream>,
    /// Where `prefetch = ..` is, whatever its value (`false` too).
    prefetch_at: Option<Span>,
    /// `no_store` or `no_store(post)`: what those handlers answer is kept by no cache.
    no_store: NoStore,
    /// `gives(CartCount)`: the layout reads its `GET` page gives itself.
    gives: Vec<TokenStream>,
    /// Where `gives(..)` is.
    gives_at: Option<Span>,
    /// `unstaged`: no stage runs for it; where it is written.
    unstaged: Option<Span>,
    /// `patches`: its `get` answers `HtmlResult<Patches>`; where it is written.
    patches: Option<Span>,
    /// `post(sku) = set_sku`: the page's named posts, each sent to its address with `do=sku`.
    actions: Vec<(Ident, TokenStream)>,
    /// `without(compression)`: the stages it goes without.
    without: Option<Without>,
    /// `unchecked_origin`: the server behind the route makes the same-origin check; where it is
    /// written.
    unchecked: Option<Span>,
    tool: NamedTool,
    read_tool: NamedTool,
}

/// What `#[corten::routes(..)]` says: what the handlers share (`state = Db`), the area the
/// routes are in (`area = Admin`, the route at its prefix) or the API (`api = ApiRoot`), and the
/// caller every handler takes (`caller = Viewer`, as `Caller<Viewer>`).
#[derive(Default)]
struct Args {
    state: Option<TokenStream>,
    area: Option<TokenStream>,
    api: Option<TokenStream>,
    caller: Option<TokenStream>,
    /// The route that serves the API's OpenAPI document: one of this module's (`openapi = ApiDoc`),
    /// or another module's by its path (`openapi = crate::api::ApiDoc`).
    openapi: Option<TokenStream>,
    /// `standalone`: the API's handlers need no app, so `Router::of` may serve them; where it is
    /// written.
    standalone: Option<Span>,
}

/// Where a module's routes go: the app, an area or an API.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Area,
    Api,
    /// An API whose module says `standalone`: a router without an app may serve it too.
    Standalone,
}

/// The container `area = ..` or `api = ..` names, with the route at its prefix.
fn container(area: Option<TokenStream>, api: Option<TokenStream>, standalone: Option<Span>) -> Option<(Kind, TokenStream)> {
    let kind = if standalone.is_some() { Kind::Standalone } else { Kind::Api };
    area.map(|a| (Kind::Area, a)).or_else(|| api.map(|a| (kind, a)))
}

/// Reads the arguments into `out`, which keeps those before a mistake.
fn parse_args(args: TokenStream, out: &mut Args) -> Result<(), Error> {
    const USAGE: &str = "#[corten::routes] takes the state the handlers share, the area or API the routes are in, the caller every handler takes and an API's OpenAPI document route, if any: #[corten::routes(state = Db, area = Admin, caller = Staff)] or #[corten::routes(api = ApiRoot, openapi = ApiDoc)]; an API that a router without an app may serve (Router::of) says so: #[corten::routes(api = ApiRoot, standalone)]";
    let tokens: Vec<TokenTree> = args.into_iter().collect();
    for part in tokens.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
        match part {
            [] => {}
            [TokenTree::Ident(word)] if word.to_string() == "standalone" => {
                if out.standalone.replace(word.span()).is_some() {
                    return err(word.span(), "standalone is given twice");
                }
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), value @ ..] if eq.as_char() == '=' && !value.is_empty() => {
                let slot = match key.to_string().as_str() {
                    "state" => &mut out.state,
                    "area" => &mut out.area,
                    "api" => &mut out.api,
                    "caller" => &mut out.caller,
                    "openapi" => &mut out.openapi,
                    _ => return err(key.span(), USAGE),
                };
                if slot.is_some() {
                    return err(key.span(), format!("{key} is given twice"));
                }
                *slot = Some(stream(value.iter().cloned()));
            }
            [first, ..] => return err(first.span(), USAGE),
        }
    }
    if let (None, Some(at)) = (&out.api, out.standalone) {
        return err(
            at,
            "standalone says a router without an app may serve the module's routes, which only an API's can be, so it goes with api: #[corten::routes(api = ApiRoot, standalone)]",
        );
    }
    if let (None, Some(document)) = (&out.api, &out.openapi) {
        let span = document.clone().into_iter().next().map_or(Span::call_site(), |t| t.span());
        return err(
            span,
            "openapi names the route an API serves its OpenAPI document at, so it goes with api: #[corten::routes(api = ApiRoot, openapi = ApiDoc)]",
        );
    }
    if let (Some(_), Some(api)) = (&out.area, &out.api) {
        let span = api.clone().into_iter().next().map_or(Span::call_site(), |t| t.span());
        return err(
            span,
            "a module's routes are in an area or in an API, not both: an API's routes have no pages, so no stylesheet",
        );
    }
    Ok(())
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream, Error> {
    let mut given = Args::default();
    parse_args(args, &mut given)?;
    let Args { state, area, api, caller, openapi, standalone } = given;
    let document_name = openapi.as_ref().map(|d| d.to_string().replace(' ', ""));
    // The routes' container: an area or an API, with the struct at its prefix.
    let within = container(area, api, standalone);
    let prefix_name = within.as_ref().map(|(_, p)| p.to_string().replace(' ', ""));
    let tokens: Vec<TokenTree> = item.into_iter().collect();
    let Some(TokenTree::Group(body)) = tokens.last().cloned().filter(|_| is_mod(&tokens)) else {
        let span = tokens.first().map_or(Span::call_site(), TokenTree::span);
        return err(
            span,
            "#[corten::routes] goes on a module of routes: #[corten::routes] mod url { #[route(\"/\", get = home)] pub struct Home; }",
        );
    };
    let TokenTree::Ident(module) = tokens[tokens.len() - 2].clone() else { unreachable!("is_mod checked") };
    let area = matches!(within, Some((Kind::Area, _)));
    let (mut items, routed) = scan(body.stream(), prefix_name.as_deref(), area, document_name.as_deref())?;
    if matches!(within, Some((Kind::Api | Kind::Standalone, _))) {
        if let Some((action, _)) = routed.iter().flat_map(|r| &r.actions).next() {
            return err(
                action.span(),
                "an API's routes draw no page, so none has a page's named posts: give the write a route of its own, post = ..",
            );
        }
    }
    // The document's route: one of the module's, serving nothing but the document.
    // Another module's is named by its path, and this module's operations go in that document.
    let mut document = None;
    let elsewhere = openapi.clone().filter(|_| document_name.as_ref().is_some_and(|name| name.contains("::")));
    if let (Some(name), Some(given), None) = (&document_name, &openapi, &elsewhere) {
        let span = given.clone().into_iter().next().map_or(Span::call_site(), |t| t.span());
        match routed.iter().find(|r| &r.name.to_string() == name) {
            None => {
                return err(
                    span,
                    format!("openapi = {name} names a route of this module, with no handler, where the document is served: #[route(\"/api/openapi.json\")] pub struct {name}; a module whose routes go in another module's document names that route by its path: openapi = crate::api::{name}"),
                )
            }
            Some(route) if !route.handlers.is_empty() || route.path.contains('{') || prefix_name.as_deref() == Some(name.as_str()) => {
                return err(
                    route.span,
                    format!("{name} serves the OpenAPI document, so it has no handler or parameters and is not the API's prefix: #[route(\"/api/openapi.json\")] pub struct {name};"),
                )
            }
            Some(route) => document = Some(route.name.clone()),
        }
    }
    let described = document.is_some() || elsewhere.is_some();
    let mut operations = TokenStream::new();
    // Handlers are named from where the module is declared, so one a `use` inside it brings in is
    // not found there: say so at the `use`, not as "cannot find value" at each handler.
    // Only a private `use` the module itself never names is meant for a handler: one the module
    // uses (a field's type, a `pub use`, a `#[cfg(test)]` import) is its own business. A handler
    // written inside the module is the same mistake.
    let (imported, defined) = used_names(body.stream());
    let named = names_outside_routes(body.stream());
    for (_, handler) in routed.iter().flat_map(|r| r.handlers.iter().chain(&r.actions)) {
        let Some(TokenTree::Ident(first)) = handler.clone().into_iter().next() else { continue };
        let first = first.to_string();
        if let Some(name) = imported.iter().find(|i| i.to_string() == first && named.iter().filter(|n| **n == first).count() == 1)
        {
            return err(
                name.span(),
                format!(
                    "{first} is brought in inside the module, but a #[corten::routes] module names its handlers from where it is declared: move this use above mod {module}"
                ),
            );
        }
        if let Some(name) = defined.iter().find(|i| i.to_string() == first && named.iter().filter(|n| **n == first).count() == 1)
        {
            return err(
                name.span(),
                format!(
                    "{first} is written inside the module, but a #[corten::routes] module names its handlers from where it is declared: move it above mod {module}"
                ),
            );
        }
    }
    for (i, a) in routed.iter().enumerate() {
        if let Some(b) = routed[..i].iter().find(|b| same_pattern(&a.path, &b.path)) {
            return err(
                a.span,
                format!("{} and {} have the same path, {}: a request could only reach one", b.name, a.name, a.path),
            );
        }
        // axum matches `{page}.xml` as `{page}`, so two paths that differ only in such text are one
        // to it.
        let matched = crate::route::suffixed(&a.path).0;
        if let Some(b) = routed[..i].iter().find(|b| same_pattern(&matched, &crate::route::suffixed(&b.path).0)) {
            return err(
                a.span,
                format!(
                    "{} ({}) and {} ({}) differ only in the text after a parameter, which the router does not tell apart: give one a segment of its own, like /feeds/rss/{{name}}",
                    b.name, b.path, a.name, a.path
                ),
            );
        }
        // The router holds no parameter where another route has its catch-all (and would name
        // `{page}` for `{page}.xml` in saying so): say it here, with the paths as written.
        if let Some(b) = routed[..i].iter().find(|b| {
            let theirs = crate::route::suffixed(&b.path).0;
            beside_catch_all(&matched, &theirs) || beside_catch_all(&theirs, &matched)
        }) {
            return err(
                a.span,
                format!(
                    "{} ({}) and {} ({}) have a parameter where the other has its catch-all, which the router cannot hold together: give the parameter's route a segment of its own, like /sitemap/{{page}}.xml",
                    b.name, b.path, a.name, a.path
                ),
            );
        }
    }
    // The area's or API's prefix, when its route is in the module: each route is checked against
    // it here, where the error can point at the route (`Area::route` and `Api::route` check every
    // route when the app builds).
    if let (Some((kind, _)), Some(name)) = (&within, &prefix_name) {
        if let Some(prefix) = routed.iter().find(|r| &r.name.to_string() == name) {
            if let Some(outside) = routed.iter().find(|r| !under(&prefix.path, &r.path)) {
                let what = if *kind == Kind::Area { "area" } else { "API" };
                return err(
                    outside.span,
                    format!(
                        "{} is in the {what} {} ({}), so its path is at or under {}: {}",
                        outside.name, prefix.name, prefix.path, prefix.path, outside.path
                    ),
                );
            }
        }
    }
    // The router is written where the module is declared, so a handler is named from there, where
    // handlers live (`get = home`), with no `use super::*` in the module. It is an impl of a trait
    // the module declares: `super::` cannot reach a function body the module is declared in (a
    // test's), and an impl applies wherever it is written.
    // Each handler is checked against the module's state, named for every call, so one that wants
    // another state is an error at its name rather than a mismatch between routers.
    let state_ty = state.clone().unwrap_or_else(|| q("()", &[]));
    // An unstaged route looks up no caller, which a module's `caller = ..` holds every route to.
    if let (Some(route), true) = (routed.iter().find(|r| r.unstaged.is_some()), caller.is_some()) {
        return err(
            route.unstaged.unwrap_or(route.span),
            format!("{} says unstaged, which reads no caller, and this module's caller = .. holds every route to taking one: put it in a routes module without caller", route.name),
        );
    }
    // Any site can write to it, so its handler learns nothing of who is asking, which a module's
    // `caller = ..` has each take.
    if let (Some((_, at)), true) = (routed.iter().find_map(|r| r.unchecked.map(|at| (r, at))), caller.is_some()) {
        return err(at, "the handler of a route that says unchecked_origin learns nothing of who is asking, and this module's caller = .. holds every route to taking one: put it in a routes module of the same area without caller, or leave unchecked_origin out, and Corten checks");
    }
    // The words a route's scope has: an API's failure is the floor's JSON, which no word takes
    // away, and only an API has allowed origins. Outside one, the app's error page answers a
    // deadline (a document drawn for who is asking), so a route without the deadline goes without
    // the error page too (docs/router-layers.md, guarantee 6).
    let in_api = matches!(within, Some((Kind::Api | Kind::Standalone, _)));
    for route in &routed {
        let Some(without) = &route.without else { continue };
        let name = &route.name;
        // An API says which other sites may write to it, and no sign-in provider's form needs more.
        if in_api && without.has("same_origin") {
            return err(
                without.word("same_origin"),
                format!("{name} is in an API, which says itself which sites may write to it (Api::allow_origin, or Api::allow_any_origin for every one): leave same_origin out, or declare the route a sign-in provider's form posts to in a routes module outside the API"),
            );
        }
        // Any site can post to it, so nothing on it may act on who the browser says is asking
        // (guarantee 1), which a module's `caller = ..` has each handler take.
        if without.has("same_origin") && caller.is_some() {
            return err(
                without.word("same_origin"),
                format!("{name} says without(same_origin), so any site can post to it as the visitor, and this module's caller = .. holds every route to reading who that is: put it in a routes module without caller"),
            );
        }
        if in_api && without.has("error_pages") {
            return err(
                without.word("error_pages"),
                format!("{name} is in an API, whose failure is the floor's JSON, which every route keeps: leave error_pages out"),
            );
        }
        if !in_api && without.has("allowed_origins") {
            return err(
                without.word("allowed_origins"),
                format!("allowed origins are an API's, and {name} is not in an API's module: leave allowed_origins out"),
            );
        }
        if !in_api && without.has("deadline") && !without.has("error_pages") {
            return err(without.word("deadline"), format!("outside an API, the app's error page answers a deadline, and {name} would have no deadline stage around it: say without(deadline, error_pages)"));
        }
    }
    // Each handler of a module with `caller = Viewer` takes `Caller<Viewer>`, checked at its name.
    let required = match &caller {
        Some(caller) => q("::corten::Caller<__A0>", std::slice::from_ref(caller)),
        None => q("()", &[]),
    };
    let mut calls = TokenStream::new();
    // `patches`: each such route's `get` handler checked to answer `HtmlResult<Patches>`, at its
    // name, by a `const` that runs nothing.
    let mut checks = TokenStream::new();
    for route in routed.iter().filter(|r| !r.handlers.is_empty()) {
        // A route with a parameter in its path: each handler takes its `Params`.
        let params = match &route.args {
            Some(args) if route.path.contains('{') => {
                let args: TokenStream = args.parse().expect("lifetime arguments parse");
                q(
                    "::corten::route::Params<__A0::__A1 __A2>",
                    &[TokenTree::Ident(module.clone()).into(), TokenTree::Ident(route.name.clone()).into(), args],
                )
            }
            None if route.path.contains('{') => {
                return err(
                    route.span,
                    format!("{} has a type parameter, so its handlers cannot be held to taking its Params: give its fields concrete types", route.name),
                );
            }
            _ => q("()", &[]),
        };
        let mut methods = TokenStream::new();
        // The route's handlers, then its actions, each checked as a `post` handler is.
        let all = route
            .handlers
            .iter()
            .map(|(method, handler)| (method.clone(), None, handler))
            .chain(route.actions.iter().map(|(action, handler)| (Ident::new("post", action.span()), Some(action), handler)));
        for (i, (method, action, handler)) in all.enumerate() {
            let method = &method;
            let at = handler.clone().into_iter().last().map_or(method.span(), |t| t.span());
            // The rows the route names are its `get`'s; every other handler serves no feed.
            let rows = match &route.rows {
                Some(rows) if method.to_string() == "get" => rows.clone(),
                _ => q("::corten::answer::NotAFeed", &[]),
            };
            // `no_store`: the method's no-store form, which checks the handler as one that
            // answers `NoStore<..>` and wraps its answer so, so the handler keeps its own result
            // type and its `?`.
            let function = if route.unstaged.is_some() {
                Ident::new(&format!("unstaged_{method}"), method.span())
            } else if route.no_store.covers(method) {
                Ident::new(&format!("no_store_{method}"), method.span())
            } else {
                method.clone()
            };
            // An unstaged route's checks take no caller and no rows: it is in no `caller = ..`
            // module and names none.
            let call = if route.unstaged.is_some() {
                respan(
                    q(
                        "::corten::route::__private::__A0::<_, _, __A1, __A2, _>",
                        &[TokenTree::Ident(function).into(), state_ty.clone(), params.clone()],
                    ),
                    at,
                )
            } else {
                respan(
                    q(
                        "::corten::route::__private::__A0::<_, _, __A1, __A2, _, __A3, _, __A4>",
                        &[TokenTree::Ident(function).into(), state_ty.clone(), required.clone(), params.clone(), rows.clone()],
                    ),
                    at,
                )
            };
            if let (true, Some(args)) = (described, &route.args) {
                // The operation, described by the handler's argument and answer types: one the
                // document cannot describe is an error at the handler's name, as `call` is.
                let id = handler.clone().into_iter().last().map(|t| t.to_string()).unwrap_or_default();
                let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
                let mut describe = respan(
                    q(
                        "::corten::openapi::__private::operation::<__A0, _, _, __A1, __A2, _>",
                        &[ty, state_ty.clone(), params.clone()],
                    ),
                    at,
                );
                let reference = q("&__A0", std::slice::from_ref(handler));
                describe.extend([TokenTree::Group(Group::new(
                    Delimiter::Parenthesis,
                    q(
                        "&mut *__A5, __A0, __A1, __A2, __A3, __A4",
                        &[
                            TokenTree::Literal(proc_macro::Literal::string(&method.to_string())).into(),
                            TokenTree::Literal(proc_macro::Literal::string(&id)).into(),
                            TokenTree::Literal(proc_macro::Literal::string(&route.name.to_string())).into(),
                            TokenTree::Literal(proc_macro::Literal::string(&route.doc)).into(),
                            reference,
                            bound("document"),
                        ],
                    ),
                ))]);
                operations.extend(describe);
                operations.extend(q(";", &[]));
            } else if described {
                return err(
                    route.span,
                    format!(
                        "{} has a type parameter, so its operation cannot be described: give its fields concrete types",
                        route.name
                    ),
                );
            }
            let mut call = call;
            call.extend([TokenTree::Group(Group::new(Delimiter::Parenthesis, handler.clone()))]);
            // `data = SetListing`: the `get` handler answers a screen of that data, checked at its
            // name as `patches` is.
            if let (Some(data), "get") = (&route.data, method.to_string().as_str()) {
                let mut check = respan(
                    q("const _: () = ::corten::route::__private::screen::<_, _, __A0, __A1>", &[state_ty.clone(), data.clone()]),
                    at,
                );
                let mut argument = respan(q("&", &[]), at);
                argument.extend(handler.clone());
                let mut argument = Group::new(Delimiter::Parenthesis, argument);
                argument.set_span(at);
                check.extend([TokenTree::Group(argument)]);
                check.extend(respan(q(";", &[]), at));
                checks.extend(check);
            }
            // An action's handler is the route's post for its `do`.
            if let Some(action) = action {
                call = q(
                    "::corten::Methods::__named(__A0, __A1)",
                    &[call, TokenTree::Literal(proc_macro::Literal::string(&action.to_string())).into()],
                );
            }
            // `without(..)`: each of the route's handlers checked against the words, at its name as
            // `patches` is: what it reads, and what it answers.
            if let Some(without) = &route.without {
                let flag = |word| TokenTree::Ident(Ident::new(if without.has(word) { "true" } else { "false" }, at));
                let mut check = respan(
                    q(
                        "const _: () = ::corten::route::__private::without::<_, _, __A0, __A1, _, __A2, __A3, __A4>",
                        &[
                            state_ty.clone(),
                            params.clone(),
                            flag("deadline").into(),
                            flag("error_pages").into(),
                            flag("same_origin").into(),
                        ],
                    ),
                    at,
                );
                let mut argument = respan(q("&", &[]), at);
                argument.extend(handler.clone());
                let mut argument = Group::new(Delimiter::Parenthesis, argument);
                argument.set_span(at);
                check.extend([TokenTree::Group(argument)]);
                check.extend(respan(q(";", &[]), at));
                checks.extend(check);
            }
            // `unchecked_origin`: the handler checked, at its name too, to pass the request on and to
            // read nothing of who is asking.
            if route.unchecked.is_some() {
                let mut check = respan(
                    q(
                        "const _: () = ::corten::route::__private::unchecked_origin::<_, _, __A0, __A1, _>",
                        &[state_ty.clone(), params.clone()],
                    ),
                    at,
                );
                let mut argument = respan(q("&", &[]), at);
                argument.extend(handler.clone());
                let mut argument = Group::new(Delimiter::Parenthesis, argument);
                argument.set_span(at);
                check.extend([TokenTree::Group(argument)]);
                check.extend(respan(q(";", &[]), at));
                checks.extend(check);
            }
            // `standalone`: every handler of the module checked, at its name too, to take and answer
            // only what a router without an app has.
            if standalone.is_some() {
                let mut check = respan(
                    q(
                        "const _: () = ::corten::route::__private::standalone::<_, _, __A0, __A1, _>",
                        &[state_ty.clone(), params.clone()],
                    ),
                    at,
                );
                let mut argument = respan(q("&", &[]), at);
                argument.extend(handler.clone());
                let mut argument = Group::new(Delimiter::Parenthesis, argument);
                argument.set_span(at);
                check.extend([TokenTree::Group(argument)]);
                check.extend(respan(q(";", &[]), at));
                checks.extend(check);
            }
            if route.patches.is_some() && method.to_string() == "get" {
                let mut check = respan(
                    q("const _: () = ::corten::route::__private::patches::<_, _, __A0>", std::slice::from_ref(&state_ty)),
                    at,
                );
                // The argument at the handler's name too, so an error about it points there.
                let mut argument = respan(q("&", &[]), at);
                argument.extend(handler.clone());
                let mut argument = Group::new(Delimiter::Parenthesis, argument);
                argument.set_span(at);
                check.extend([TokenTree::Group(argument)]);
                check.extend(respan(q(";", &[]), at));
                checks.extend(check);
            }
            if i > 0 {
                methods.extend([
                    TokenTree::Punct(Punct::new('.', Spacing::Alone)),
                    TokenTree::Ident(Ident::new("__merge", Span::call_site())),
                ]);
                methods.extend([TokenTree::Group(Group::new(Delimiter::Parenthesis, call))]);
            } else {
                methods.extend(call);
            }
        }
        // `gives(CartCount)`: the route's methods, marked with the reads its page gives.
        if !route.gives.is_empty() {
            let mut list = TokenStream::new();
            for given in &route.gives {
                let at = given.clone().into_iter().last().map_or(route.span, |t| t.span());
                list.extend(respan(q("::corten::route::__private::gives::<__A0>,", std::slice::from_ref(given)), at));
            }
            methods = q("::corten::Methods::__gives(__A0, &[__A1])", &[methods, list]);
        }
        // `patches`: its `get` checked above, the methods say so, as `get` of such a handler does.
        if route.patches.is_some() {
            methods = q("::corten::Methods::__patches(__A0)", &[methods]);
        }
        // `data = SetListing`: likewise, the methods answer a screen of it, as its `get` does.
        if let Some(data) = &route.data {
            methods = q("::corten::Methods::__screen::<__A1>(__A0)", &[methods, data.clone()]);
        }
        // `without(..)`: the methods say which stages the route goes without, a bit each.
        if let Some(without) = &route.without {
            let bits = TokenTree::Literal(proc_macro::Literal::u8_unsuffixed(without.bits()));
            methods = q("::corten::Methods::__without(__A0, __A1)", &[methods, bits.into()]);
        }
        // `unchecked_origin`: the methods say so.
        if route.unchecked.is_some() {
            methods = q("::corten::Methods::__unchecked_origin(__A0)", &[methods]);
        }
        // An unstaged route is added apart from the others, in an area's or API's module too: the
        // app serves it outside the stages, its host check aside.
        let template = if route.unstaged.is_some() {
            ".__unstaged_route::<__A0::__A1>(::corten::route::__private::UnstagedMethods::with_state(__A2, __A3.clone()))"
        } else if standalone.is_some() {
            ".__standalone_route::<__A0::__A1>(::corten::Methods::with_state(__A2, __A3.clone()))"
        } else if within.is_some() {
            ".route::<__A0::__A1>(::corten::Methods::with_state(__A2, __A3.clone()))"
        } else {
            ".__route::<__A0::__A1>(::corten::Methods::with_state(__A2, __A3.clone()))"
        };
        calls.extend(q(
            template,
            &[TokenTree::Ident(module.clone()).into(), TokenTree::Ident(route.name.clone()).into(), methods, bound("state")],
        ));
    }
    // A feed's route says what its rows are, where its handlers are named (and the rows' type
    // with them), for a script's `FeedUrl<Level>` parameter.
    let mut feeds = TokenStream::new();
    feeds.extend(checks);
    for route in &routed {
        // An impl for each tool the route names, and the calls that add them to an endpoint.
        let (mut tool_impls, mut adds, mut tool_ty) = (TokenStream::new(), TokenStream::new(), None);
        for (tool, read) in [(&route.read_tool, true), (&route.tool, false)] {
            let Some((name, at)) = &tool.name else { continue };
            // The handler the tool calls: the route's one write, or its `get` (validated).
            let Some((method, handler)) = route
                .handlers
                .iter()
                .find(|(method, _)| !read && method.to_string() != "get")
                .or_else(|| route.handlers.iter().find(|(method, _)| method.to_string() == "get"))
            else {
                continue;
            };
            let get = method.to_string() == "get";
            let Some(args) = &route.args else {
                return err(
                    *at,
                    format!("{} has a type parameter, so it cannot be a tool: give its fields concrete types", route.name),
                );
            };
            let output = tool.output.as_ref().or(route.data.as_ref()).expect("validated route tool output");
            let ty: TokenStream =
                format!("{module}::{}{}", route.name, route_tool_type_args(args)).parse().expect("route tool type parses");
            let (which, input) = if read { ("Read", "GetInput") } else { ("Own", "Input") };
            let which = q(&format!("::corten::agent::__{which}Tool"), &[]);
            let method_name = Ident::new(&method.to_string().to_uppercase(), method.span());
            let idempotent = Ident::new(if get || tool.idempotent { "true" } else { "false" }, *at);
            // A write beside a `get`: the route's optional query is its page's.
            let beside = !get && route.handlers.iter().any(|(method, _)| method.to_string() == "get");
            let beside = Ident::new(if beside { "true" } else { "false" }, *at);
            let description =
                tool.description.clone().unwrap_or_else(|| TokenTree::Literal(proc_macro::Literal::string(route.doc.trim_end())));
            // A route with no fields has no `FromUrl`, so no parameters.
            let (keys, describe) = if route.unit {
                (q("&[]", &[]), TokenStream::new())
            } else {
                (
                    q("<__A0 as ::corten::route::FromUrl>::__URL_KEYS", std::slice::from_ref(&ty)),
                    q("<Self as ::corten::route::FromUrl>::__describe(__d);", &[]),
                )
            };
            // The call's path and the handler point an error at `tool`; the parameter it is given
            // keeps the span it is declared with, so it is found from a `macro_rules!` that passes
            // `tool = ..` in.
            let body = if get {
                q("::core::option::Option::None", &[])
            } else {
                let call = respan(q("::corten::agent::__route_body::<_, _, __A0>", std::slice::from_ref(&state_ty)), *at);
                let handler = respan(q("&__A0", std::slice::from_ref(handler)), *at);
                q("__A0(__A1, __A2)", &[call, handler, bound("schema")])
            };
            let mut tool_impl = q(
                "#[automatically_derived]
                impl ::corten::agent::RouteToolOf<__A12> for __A0 {
                    const __NAME: &'static str = __A1;
                    const __DESCRIPTION: &'static str = __A2;
                    const __INPUT_NAME: &'static str = __A3;
                    const __IDEMPOTENT: bool = __A4;
                    const __BESIDE_GET: bool = __A11;
                    const __SCREEN: bool = ::corten::agent::__route_output_screen::<_, _, __A5, __A6>(&__A7);
                    fn __method() -> ::corten::http::Method { ::corten::http::Method::__A8 }
                    fn __describe(__d: &mut ::corten::route::__private::Parameters) { let _ = &__d; __A9 }
                    fn __body(__A13: &mut ::corten::json::schema::Generator) -> ::core::option::Option<(bool, ::corten::json::schema::__private::JsonValue)> { let _ = &__A13; __A10 }
                    fn __output_schema() -> ::corten::json::schema::__private::JsonValue { ::corten::agent::__route_output_schema::<__A6>() }
                    fn __output_type(__g: &mut ::corten::json::schema::Generator) -> ::corten::json::schema::__private::JsonValue {
                        <__A6 as ::corten::json::schema::ToJsonSchema>::json_schema(__g)
                    }
                }",
                &[
                    ty.clone(),
                    TokenTree::Literal(proc_macro::Literal::string(name)).into(),
                    description.into(),
                    TokenTree::Literal(proc_macro::Literal::string(&format!("{}{input}", route.name))).into(),
                    TokenTree::Ident(idempotent).into(),
                    state_ty.clone(),
                    output.clone(),
                    handler.clone(),
                    TokenTree::Ident(method_name).into(),
                    describe,
                    body,
                    TokenTree::Ident(beside.clone()).into(),
                    which.clone(),
                    bound("schema"),
                ],
            );
            // A name of the tool's path or query its body also reads is an error when the crate compiles.
            if !get {
                tool_impl.extend(respan(
                    q(
                        "const _: () = ::corten::agent::__route_input_check::<_, _, __A0>(__A1, __A3, &__A2);",
                        &[state_ty.clone(), keys, handler.clone(), TokenTree::Ident(beside).into()],
                    ),
                    *at,
                ));
            }
            tool_impls.extend(tool_impl);
            adds.extend(q(".__add_route_tool::<Self, __A0>()", &[which]));
            tool_ty = Some(ty);
        }
        if let Some(ty) = tool_ty {
            feeds.extend(q(
                "::corten::__if_agent! {
                    __A0
                    #[automatically_derived]
                    impl ::corten::agent::RouteTool for __A1 {
                        fn __add<__T: ::core::marker::Send + 'static>(__t: ::corten::agent::Tools<__T>) -> ::corten::agent::Tools<__T> { __t __A2 }
                    }
                }",
                &[tool_impls, ty, adds],
            ));
        }
        if let Some(prefetch) = &route.prefetch {
            let Some(args) = &route.args else {
                return err(
                    prefetch.clone().into_iter().last().map_or(route.span, |t| t.span()),
                    format!(
                        "{} has a type parameter, so its prefetch function cannot be named here: give its fields concrete types",
                        route.name
                    ),
                );
            };
            let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
            let call = prefetch_call(prefetch.clone());
            feeds.extend(q(
                "#[automatically_derived]
                impl ::corten::route::__private::PrefetchBy for __A0 {
                    #[inline]
                    fn prefetch_by(&self) -> bool { __A1 }
                }",
                &[ty, call],
            ));
        }
        // A route that takes a post from anyone (no `caller` on the module): what
        // `Policy::report_to` takes, so a report route without a `post` does not compile.
        let posts = route.handlers.iter().any(|(method, _)| matches!(method.to_string().as_str(), "post" | "any"));
        if let (true, None, Some(args)) = (posts, &caller, &route.args) {
            let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
            feeds.extend(q(
                "#[automatically_derived]
                impl ::corten::route::__private::Posts for __A0 {}",
                &[ty],
            ));
        }
        if let (Some(rows), Some(args)) = (&route.rows, &route.args) {
            let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
            feeds.extend(q(
                "#[automatically_derived]
                impl ::corten::route::__private::FeedRows<__A1> for __A0 {}",
                &[ty, rows.clone()],
            ));
        }
        // A screen's route says what its data is, for a script's `ScreenUrl<SetListing>`
        // parameter; its `get` handler was checked above to answer that data.
        if let (Some(data), Some(args)) = (&route.data, &route.args) {
            let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
            feeds.extend(q(
                "#[automatically_derived]
                impl ::corten::route::__private::ScreenData<__A1> for __A0 {}
                #[automatically_derived]
                impl ::corten::route::__private::RouteData for __A0 {
                    type Data = ::corten::route::HasData<__A1>;
                }",
                &[ty, data.clone()],
            ));
        }
        // Each action's address, a method of the route named for it: `page.save()`, for a form's
        // `action` or a button's `formaction` (`scan` refused actions on a route it cannot name).
        if let (false, Some(args)) = (route.actions.is_empty(), &route.args) {
            feeds.extend(addresses(&module, &route.name, args, &route.actions));
        }
        // A route that says `patches`, its `get` handler checked above: what `ReadAgain::from`
        // takes.
        if let (Some(_), Some(args)) = (&route.patches, &route.args) {
            let ty: TokenStream = format!("{module}::{}{args}", route.name).parse().expect("a route's type parses");
            feeds.extend(q(
                "#[automatically_derived]
                impl ::corten::route::__private::AnswersPatch for __A0 {}",
                &[ty],
            ));
        }
    }
    if let Some(name) = &document {
        // Built once, with the routes, from the handlers' types; titled by the app's crate.
        let names = [
            TokenTree::Ident(module.clone()).into(),
            TokenTree::Ident(name.clone()).into(),
            operations,
            bound("built"),
            bound("document"),
        ];
        calls.extend(q(
            ".__openapi::<__A0::__A1>(::corten::__openapi_document!({
                let mut __A3 = ::corten::openapi::__private::document(::core::env!(\"CARGO_PKG_NAME\"), ::core::env!(\"CARGO_PKG_VERSION\"));
                let __A4 = &mut __A3;
                __A2
                __A3
            }))",
            &names,
        ));
        feeds.extend(q(
            "#[automatically_derived]
            impl ::corten::route::__private::ServesDocument for __A0::__A1 {}",
            &names,
        ));
    } else if let Some(document) = elsewhere {
        // Named in the module, so its path is read from there, as `api = ..` is; and at the path as
        // written, so a route that serves no document is an error there.
        let at = document.clone().into_iter().last().map_or_else(Span::call_site, |t| t.span());
        items.extend(q("#[doc(hidden)] pub type __CortenDocument = __A0;", &[document]));
        let name = respan(q("__A0::__CortenDocument", &[TokenTree::Ident(module.clone()).into()]), at);
        calls.extend(respan(q(".__more_operations::", &[]), at));
        calls.extend(q(
            "<__A0>(::corten::__openapi_document!(|__A2: &mut ::corten::openapi::Document| { __A1 }))",
            &[name, operations, bound("document")],
        ));
    } else if in_api && routed.iter().any(|r| !r.handlers.is_empty()) {
        // Only an API with a document says anything of it.
        calls.extend(q(
            ".__undescribed(::core::concat!(::core::module_path!(), \"::\", __A0))",
            &[TokenTree::Literal(proc_macro::Literal::string(&module.to_string())).into()],
        ));
    }
    let mut out = finish(within, tokens, &body, items, &module, calls, state);
    out.extend(feeds);
    Ok(out)
}

/// What stands in for a module that is refused, beside its error: its structs as routes and the
/// function that gives its routes, with none in them, so the app's links and the call that adds the
/// module are not reported as wrong too. What it does not stand in for is still reported where the
/// app uses it, such as a route's tool (`Tools::from_route`) or a module argument after a wrong one.
pub fn stand_in(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut given = Args::default();
    let _ = parse_args(args, &mut given);
    let Args { state, area, api, standalone, .. } = given;
    let within = container(area, api, standalone);
    let tokens: Vec<TokenTree> = item.into_iter().collect();
    let Some(TokenTree::Group(body)) = tokens.last().cloned().filter(|_| is_mod(&tokens)) else { return TokenStream::new() };
    let TokenTree::Ident(module) = tokens[tokens.len() - 2].clone() else { unreachable!("is_mod checked") };
    let (items, actions) = bare(body.stream(), &module);
    let mut out = finish(within, tokens, &body, items, &module, TokenStream::new(), state);
    out.extend(actions);
    out
}

/// The items of `module` with each `#[route("/..", ..)]` cut to its path and its struct deriving
/// `Route`, and the addresses of the posts those routes name.
fn bare(body: TokenStream, module: &Ident) -> (TokenStream, TokenStream) {
    let tokens: Vec<TokenTree> = body.into_iter().collect();
    let (mut out, mut actions) = (Vec::new(), TokenStream::new());
    let mut derives = false;
    // Where the item's `#[route(..)]` is in `out`, and the posts it names.
    let mut route = None;
    let mut named: Vec<(Ident, TokenStream)> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match (&tokens[i], tokens.get(i + 1)) {
            (TokenTree::Punct(p), Some(TokenTree::Group(attr)))
                if p.as_char() == '#' && attr.delimiter() == Delimiter::Bracket =>
            {
                derives |= derives_route(attr);
                if let Some((path, rest)) = route_path(attr) {
                    (route, named) = (Some(out.len()), posts(&rest));
                    out.extend(q("#[route(__A0)]", &[TokenTree::Literal(path).into()]));
                } else {
                    out.extend([tokens[i].clone(), tokens[i + 1].clone()]);
                }
                i += 2;
                continue;
            }
            (TokenTree::Ident(id), Some(TokenTree::Ident(name))) if id.to_string() == "struct" => {
                if let (false, Some(args)) = (named.is_empty(), lifetime_args(tokens.get(i + 2..).unwrap_or_default())) {
                    actions.extend(addresses(module, name, &args, &named));
                }
                if let (Some(at), false) = (route, derives) {
                    out.splice(at..at, q("#[derive(::corten::Route)]", &[]));
                }
                (derives, route, named) = (false, None, Vec::new());
            }
            _ => {}
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    (out.into_iter().collect(), actions)
}

/// The path of a `#[route("/..", ..)]`, and what follows it. `None` for another attribute, and for
/// one whose path is not a string.
fn route_path(attr: &Group) -> Option<(proc_macro::Literal, Vec<TokenTree>)> {
    let inner: Vec<TokenTree> = attr.stream().into_iter().collect();
    let [TokenTree::Ident(name), TokenTree::Group(args)] = inner.as_slice() else { return None };
    if name.to_string() != "route" || args.delimiter() != Delimiter::Parenthesis {
        return None;
    }
    let mut args = args.stream().into_iter();
    let Some(TokenTree::Literal(path)) = args.next() else { return None };
    crate::tokens::string_value(&path)?;
    Some((path, args.collect()))
}

/// The posts a refused route names that can be methods of it, each once.
fn posts(route: &[TokenTree]) -> Vec<(Ident, TokenStream)> {
    let mut out: Vec<(Ident, TokenStream)> = Vec::new();
    for part in route.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
        let [TokenTree::Ident(method), TokenTree::Group(name), TokenTree::Punct(_), handler @ ..] = part else { continue };
        let name: Vec<TokenTree> = name.stream().into_iter().collect();
        let [TokenTree::Ident(name)] = name.as_slice() else { continue };
        let text = name.to_string();
        if method.to_string() == "post" && refused_action(&text).is_none() && out.iter().all(|(n, _)| n.to_string() != text) {
            out.push((name.clone(), stream(handler.iter().cloned())));
        }
    }
    out
}

/// The address of each of a page's posts, a method of its route `module::name` named for it.
fn addresses(module: &Ident, name: &Ident, args: &str, actions: &[(Ident, TokenStream)]) -> TokenStream {
    let ty: TokenStream = format!("{module}::{name}{args}").parse().expect("a route's type parses");
    let mut addresses = TokenStream::new();
    for (action, handler) in actions {
        let doc = format!(
            " Where this page's post `{action}` goes (`post({action}) = {}`): the page's own address with `do={action}`, for a form's `action` or a button's `formaction`. Not a link, and nothing redirects to it.",
            handler.to_string().replace(' ', "")
        );
        addresses.extend(q(
            "#[doc = __A0]
            #[inline]
            #[allow(dead_code)]
            pub fn __A1(&self) -> ::corten::route::Action<'_, Self> {
                ::corten::route::Action::__new(self, __A2)
            }",
            &[
                TokenTree::Literal(proc_macro::Literal::string(&doc)).into(),
                TokenTree::Ident(action.clone()).into(),
                TokenTree::Literal(proc_macro::Literal::string(&action.to_string())).into(),
            ],
        ));
    }
    q("#[automatically_derived] impl __A0 { __A1 }", &[ty, addresses])
}

/// The module with `items` and the function that gives its routes, which `calls` adds: `router`, or
/// `area` or `api` for one `within` an area or an API.
fn finish(
    within: Option<(Kind, TokenStream)>,
    mut tokens: Vec<TokenTree>,
    body: &Group,
    mut items: TokenStream,
    module: &Ident,
    calls: TokenStream,
    state: Option<TokenStream>,
) -> TokenStream {
    if let Some((kind, prefix)) = within {
        return expand_within(kind, tokens, body, items, module, calls, prefix, state);
    }
    let router = match &state {
        None => q(
            "/// The routes of this module, each at its path with its handlers: what `App::new` takes.
            #[allow(dead_code)]
            pub fn router() -> ::corten::Routes {
                <__CortenRoutes as __CortenRouter<()>>::__routes(())
            }",
            &[],
        ),
        // The state's type is written where the module is declared, so it is named there, in the
        // impl; `S` here is the one type that impl is for.
        Some(_) => q(
            "/// The routes of this module, each at its path with its handlers, which share `state`
            /// (`State<..>` in a handler): what `App::new` takes.
            #[allow(dead_code)]
            pub fn router<S>(state: S) -> ::corten::Routes
            where
                __CortenRoutes: __CortenRouter<S>,
            {
                <__CortenRoutes as __CortenRouter<S>>::__routes(state)
            }",
            &[],
        ),
    };
    items.extend(router);
    items.extend(q(
        "#[doc(hidden)]
        pub struct __CortenRoutes;

        #[doc(hidden)]
        pub trait __CortenRouter<S> {
            fn __routes(state: S) -> ::corten::Routes;
        }",
        &[],
    ));
    let mut module_body = Group::new(Delimiter::Brace, items);
    module_body.set_span(body.span());
    *tokens.last_mut().expect("the module body") = TokenTree::Group(module_body);
    let mut out: TokenStream = tokens.into_iter().collect();
    let state = state.unwrap_or_else(|| q("()", &[]));
    out.extend(q(
        "#[automatically_derived]
        impl __A0::__CortenRouter<__A2> for __A0::__CortenRoutes {
            #[allow(unused_variables)]
            fn __routes(__A3: __A2) -> ::corten::Routes {
                ::corten::Routes::new() __A1
            }
        }",
        &[TokenTree::Ident(module.clone()).into(), calls, state, bound("state")],
    ));
    out
}

/// The module of an area's or an API's routes: `area(area)` (or `area(area, state)`) adds each
/// route to the `Area` that `App::area` gives, where the area's stylesheet and settings apply to
/// it, and `api(api)` likewise to the `Api` that `App::api` gives, where every failure is JSON.
#[allow(clippy::too_many_arguments)]
fn expand_within(
    kind: Kind,
    mut tokens: Vec<TokenTree>,
    body: &Group,
    mut items: TokenStream,
    module: &Ident,
    calls: TokenStream,
    prefix: TokenStream,
    state: Option<TokenStream>,
) -> TokenStream {
    let (container, function, doc) = match kind {
        Kind::Area => ("Area", "area", "in their area, each at its path with its handlers: `.area(admin::area)`, `.area(|area| admin::area(area).components(&[..]))`. A route outside the area's prefix is a compile error."),
        Kind::Standalone => ("Api", "api", "in their API, each at its path with its handlers, every failure answered as JSON, in an app or served without one: `App::new(pages).api(prices::api)`, `Router::of(policy).api(prices::api)`. A route outside the API's prefix is a compile error."),
        Kind::Api => ("Api", "api", "in their API, each at its path with its handlers, every failure answered as JSON: `.api(prices::api)`, `.api(|api| prices::api(api).allow_origin(..))`. A route outside the API's prefix is a compile error."),
    };
    let container = Ident::new(container, Span::call_site());
    let function = Ident::new(function, Span::call_site());
    let at = prefix.clone().into_iter().last().map_or_else(Span::call_site, |t| t.span());
    // A `standalone` module's function takes its API wherever it is served, so it has a parameter
    // for where (`Api`'s second); any other's takes an app's, which is the default. Named as the
    // state's is, since a generic parameter has no hygiene.
    let (place, places) = match kind {
        Kind::Standalone => (q(", __CortenPlace", &[]), q("<__CortenPlace>", &[])),
        Kind::Area | Kind::Api => Default::default(),
    };
    let names = [
        TokenTree::Ident(container.clone()).into(),
        TokenTree::Ident(function.clone()).into(),
        prefix.clone(),
        place.clone(),
        places.clone(),
    ];
    let doc = TokenTree::Literal(proc_macro::Literal::string(&format!("The routes of this module {doc}")));
    let mut item = q("#[doc = __A0]", &[doc.into()]);
    item.extend(match &state {
        None => q(
            "#[allow(dead_code)]
            pub fn __A1 __A4(routes: ::corten::__A0<__A2 __A3>) -> ::corten::__A0<__A2 __A3> {
                <__CortenRoutes as __CortenWithin<(), ::corten::__A0<__A2 __A3>>>::__within(routes, ())
            }",
            &names,
        ),
        Some(_) => q(
            "#[allow(dead_code)]
            pub fn __A1<__CortenState __A3>(routes: ::corten::__A0<__A2 __A3>, state: __CortenState) -> ::corten::__A0<__A2 __A3>
            where
                __CortenRoutes: __CortenWithin<__CortenState, ::corten::__A0<__A2 __A3>>,
            {
                <__CortenRoutes as __CortenWithin<__CortenState, ::corten::__A0<__A2 __A3>>>::__within(routes, state)
            }",
            &names,
        ),
    });
    items.extend(item);
    // Named in the module, so its path is read from there, as the function's is.
    items.extend(q("#[doc(hidden)] pub type __CortenPrefix = __A0;", &[prefix]));
    items.extend(q(
        "#[doc(hidden)]
        pub struct __CortenRoutes;

        #[doc(hidden)]
        pub trait __CortenWithin<S, R> {
            fn __within(routes: R, state: S) -> R;
        }",
        &[],
    ));
    let mut module_body = Group::new(Delimiter::Brace, items);
    module_body.set_span(body.span());
    *tokens.last_mut().expect("the module body") = TokenTree::Group(module_body);
    let mut out: TokenStream = tokens.into_iter().collect();
    let state = state.unwrap_or_else(|| q("()", &[]));
    // The container's own check (`Area::route`, `Api::route`) holds each route under its prefix,
    // which is the module's `__CortenPrefix` here: a generic parameter has no hygiene, so a handler
    // or a state could mean it by a type's name. The bound's place is the prefix's as written, so
    // that is where one that is no route is an error, not at the calls below.
    let is_prefix = respan(q("__A0::__CortenPrefix: ::corten::Prefix", &[TokenTree::Ident(module.clone()).into()]), at);
    out.extend(q(
        "#[automatically_derived]
        impl __A8 __A0::__CortenWithin<__A2, ::corten::__A3<__A0::__CortenPrefix __A7>> for __A0::__CortenRoutes
        where
            __A6,
        {
            #[allow(unused_variables)]
            fn __within(
                __A4: ::corten::__A3<__A0::__CortenPrefix __A7>,
                __A5: __A2,
            ) -> ::corten::__A3<__A0::__CortenPrefix __A7> {
                __A4 __A1
            }
        }",
        &[
            TokenTree::Ident(module.clone()).into(),
            calls,
            state,
            TokenTree::Ident(container).into(),
            bound("routes"),
            bound("state"),
            is_prefix,
            place,
            places,
        ],
    ));
    out
}

/// The names the module's own private `use` items without attributes bring in (`use
/// super::page::{show, edit as change};` brings in `show` and `change`), and the functions it
/// declares, each with the span to point at.
fn used_names(body: TokenStream) -> (Vec<Ident>, Vec<Ident>) {
    let tokens: Vec<TokenTree> = body.into_iter().collect();
    let (mut names, mut fns) = (Vec::new(), Vec::new());
    let mut i = 0;
    // Whether the current item has an attribute or a visibility, which keeps its `use` out.
    let mut marked = false;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Punct(p) if p.as_char() == '#' => marked = true,
            TokenTree::Ident(id) if id.to_string() == "pub" => marked = true,
            TokenTree::Ident(id) if id.to_string() == "use" => {
                let end = tokens[i..]
                    .iter()
                    .position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ';'))
                    .map_or(tokens.len(), |at| i + at);
                if !marked {
                    crate::tokens::use_tree(&tokens[i + 1..end], None, &mut names);
                }
                i = end;
                marked = false;
            }
            TokenTree::Ident(id) if id.to_string() == "fn" => {
                if let Some(TokenTree::Ident(name)) = tokens.get(i + 1) {
                    fns.push(name.clone());
                }
                marked = false;
            }
            TokenTree::Punct(p) if p.as_char() == ';' => marked = false,
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => marked = false,
            _ => {}
        }
        i += 1;
    }
    (names, fns)
}

/// Every identifier in the module, at any depth, but inside `#[route(..)]`: a name the module
/// uses is there more than once (its `use` and the use).
fn names_outside_routes(body: TokenStream) -> Vec<String> {
    let mut out = Vec::new();
    let tokens: Vec<TokenTree> = body.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Ident(id) => out.push(id.to_string()),
            TokenTree::Group(g) => {
                let route = g.delimiter() == Delimiter::Bracket
                    && matches!(tokens.get(i.wrapping_sub(1)), Some(TokenTree::Punct(p)) if p.as_char() == '#')
                    && matches!(g.stream().into_iter().next(), Some(TokenTree::Ident(id)) if id.to_string() == "route");
                if !route {
                    out.extend(names_outside_routes(g.stream()));
                }
            }
            _ => {}
        }
    }
    out
}

/// `path` is `prefix` or under it, a segment at a time (`/admin` holds `/admin/users`, not
/// `/admins`).
fn under(prefix: &str, path: &str) -> bool {
    prefix == "/" || path == prefix || path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/'))
}

/// The body that calls a route's prefetch function `path`, `fn(&Route) -> bool`, through a
/// pointer of that type, so a function of another shape is an error at its name that says which
/// it must be.
pub(crate) fn prefetch_call(path: TokenStream) -> TokenStream {
    let at = path.clone().into_iter().last().map_or_else(Span::call_site, |t| t.span());
    let mut body = respan(q("let __corten_prefetch: fn(&Self) -> bool =", &[]), at);
    body.extend(path);
    body.extend(respan(q("; __corten_prefetch(self)", &[]), at));
    let mut block = Group::new(Delimiter::Brace, body);
    block.set_span(at);
    TokenTree::Group(block).into()
}

/// A name the generated code binds where it also writes a path of the app's, a handler's above all.
/// Hygiene keeps it out of that path's reach: a handler called `state` is the app's function in the
/// registration, as it is in the `const` that checked it, and not the state beside it.
fn bound(name: &str) -> TokenStream {
    TokenTree::Ident(Ident::new(&format!("__corten_{name}"), Span::mixed_site())).into()
}

/// The tokens with every span set to `span`, so an error in them points there.
fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut token| {
            if let TokenTree::Group(g) = &token {
                let mut copy = Group::new(g.delimiter(), respan(g.stream(), span));
                copy.set_span(span);
                token = TokenTree::Group(copy);
            } else {
                token.set_span(span);
            }
            token
        })
        .collect()
}

/// `[attributes] [pub[(..)]] mod name { .. }`.
fn is_mod(tokens: &[TokenTree]) -> bool {
    let n = tokens.len();
    n >= 3
        && matches!(&tokens[n - 3], TokenTree::Ident(i) if i.to_string() == "mod")
        && matches!(&tokens[n - 2], TokenTree::Ident(_))
}

/// The module's items with `#[derive(::corten::Route)]` on each routed struct and its
/// `#[route(..)]` cut to the path, and those structs with their handlers. `prefix` is the
/// struct an area or API module is under, the one route that may name no handler. An area's
/// (`area`) is then a prefix and nothing more (`::corten::Prefix`, no `href`), since no page is
/// at its URL; an API's stays a route, which an endpoint built from a value (the MCP endpoint) is
/// added at by hand.
fn scan(
    body: TokenStream,
    prefix: Option<&str>,
    area: bool,
    document: Option<&str>,
) -> Result<(TokenStream, Vec<Routed>), Error> {
    let tokens: Vec<TokenTree> = body.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut routed = Vec::new();
    // Where the current item's attributes start in `out`, whether one derives `Route`, and its
    // route's path and what it serves.
    let mut start = None;
    let mut derives = None;
    // The current item's doc comment.
    let mut docs = String::new();
    let mut route: Option<(String, Span, Serves)> = None;
    // Where the current item's `#[route(..)]` is in `out`, and the prefix's impl, if any.
    let mut route_at = None;
    let mut prefix_impl = TokenStream::new();
    let mut i = 0;
    while i < tokens.len() {
        match (&tokens[i], tokens.get(i + 1)) {
            (TokenTree::Punct(p), Some(TokenTree::Group(g))) if p.as_char() == '#' && g.delimiter() == Delimiter::Bracket => {
                start.get_or_insert(out.len());
                if derives_route(g) {
                    derives = Some(g.span());
                }
                if let [TokenTree::Ident(key), TokenTree::Punct(eq), TokenTree::Literal(text)] =
                    g.stream().into_iter().collect::<Vec<_>>().as_slice()
                {
                    if key.to_string() == "doc" && eq.as_char() == '=' {
                        if let Some(text) = crate::tokens::string_value(text) {
                            docs.push_str(text.strip_prefix(' ').unwrap_or(&text));
                            docs.push('\n');
                        }
                    }
                }
                let attr = match route_attr(g)? {
                    Some((path, span, serves, cut)) => {
                        route = Some((path, span, serves));
                        route_at = Some(out.len());
                        cut
                    }
                    None => g.clone(),
                };
                out.extend([tokens[i].clone(), TokenTree::Group(attr)]);
                i += 2;
                continue;
            }
            (TokenTree::Ident(id), next) if id.to_string() == "pub" => {
                start.get_or_insert(out.len());
                out.push(tokens[i].clone());
                i += 1;
                if let Some(TokenTree::Group(g)) = next {
                    if g.delimiter() == Delimiter::Parenthesis {
                        out.push(tokens[i].clone());
                        i += 1;
                    }
                }
                continue;
            }
            (TokenTree::Ident(id), Some(TokenTree::Ident(name))) if id.to_string() == "struct" => {
                if let Some((path, span, serves)) = route.take() {
                    if let Some(derive) = derives {
                        return err(
                            derive,
                            format!(
                                "in a #[corten::routes] module the module derives Route for {name}: remove #[derive(Route)] (a route another module serves is declared in that module)"
                            ),
                        );
                    }
                    if let Some(at) = serves.gives_at {
                        if !serves.handlers.iter().any(|(m, _)| ["get", "any"].contains(&m.to_string().as_str())) {
                            return err(at, format!("gives(..) names the layout reads {name}'s GET page gives itself, and it has no get or any: #[route(\"{path}\", get = .., gives(CartCount))]"));
                        }
                    }
                    // An action is one of a page's posts, sent to the page's own address: a route with
                    // one draws that page.
                    if let Some((action, _)) = serves.actions.first() {
                        if !serves.handlers.iter().any(|(m, _)| m.to_string() == "get") {
                            return err(
                                action.span(),
                                format!("post({action}) = .. is one of {name}'s page's posts, sent to the page's own address, and it has no get to draw that page: #[route(\"{path}\", get = show, post({action}) = ..)], or a post-only route of its own, post = .."),
                            );
                        }
                        if serves.unstaged.is_some() {
                            return err(action.span(), format!("unstaged serves {name} with no same-origin check, so it answers reads only: serve post({action}) on a route without unstaged"));
                        }
                    }
                    if serves.no_store.said() && serves.handlers.is_empty() {
                        return err(span, format!("no_store says what {name}'s handlers answer, and it has none: #[route(\"{path}\", get = .., no_store)]"));
                    }
                    if let Some(at) = serves.patches {
                        if !serves.handlers.iter().any(|(m, _)| m.to_string() == "get") {
                            return err(
                                at,
                                format!("patches says what {name}'s get answers when the runtime reads it, and it has no get: #[route(\"{path}\", get = .., patches)]"),
                            );
                        }
                    }
                    if let Some(at) = serves.unstaged {
                        if serves.handlers.is_empty() {
                            return err(at, format!("unstaged says how {name}'s handlers are served, and it has none: #[route(\"{path}\", get = .., unstaged)]"));
                        }
                        // It reads only its URL, and no same-origin check covers it: it answers a
                        // read (`get`, which `HEAD` takes too), never another site's write.
                        if let Some((method, _)) = serves.handlers.iter().find(|(m, _)| m.to_string() != "get") {
                            return err(method.span(), format!("unstaged serves {name} with no same-origin check, so it answers reads only: give it get = .. alone, and serve {method} on a route without unstaged"));
                        }
                        // What the path alone says: a parameter or catch-all as the first segment
                        // can stand at Corten's own `/corten/`, and `/corten/..`, `/health/live`,
                        // `/health/ready` and `/health/{..}` are Corten's; the paths an app adds
                        // (assets, the PWA's, an API's or area's companions) are checked when it
                        // starts.
                        let mut segments = path.trim_start_matches('/').split('/');
                        let first = segments.next().unwrap_or("");
                        if first.contains('{') {
                            return err(at, format!("unstaged serves {name} outside the stages, and \"{path}\" starts with a parameter, which can stand at Corten's own /corten/: give it a first segment of its own text"));
                        }
                        let second = segments.next();
                        let health = first == "health"
                            && second
                                .is_some_and(|s| s.contains('{') || ((s == "live" || s == "ready") && segments.next().is_none()));
                        if first == "corten" || health {
                            return err(at, format!("unstaged serves {name} outside the stages, and \"{path}\" can answer at a path of Corten's own (/corten/.., /health/live, /health/ready): give it a first segment of its own text"));
                        }
                        // Each of these is done by a stage, which an unstaged route does not have.
                        let said = if serves.no_store.said() {
                            Some("no_store")
                        } else if serves.rows.is_some() {
                            Some("rows")
                        } else if serves.gives_at.is_some() {
                            Some("gives(..)")
                        } else {
                            None
                        };
                        if let Some(said) = said {
                            let hint = if said == "no_store" {
                                " (an unstaged handler that must not be kept returns NoStore<..> itself)"
                            } else {
                                ""
                            };
                            return err(at, format!("unstaged sends {name}'s answer as its handler made it, with no stage to apply {said}: say unstaged or {said}, not both{hint}"));
                        }
                        if let Some(patches) = serves.patches {
                            return err(patches, format!("unstaged serves {name} with a handler that takes no Req, so it cannot answer a patch: say unstaged or patches, not both"));
                        }
                        if let Some(data) = &serves.data {
                            let at = data.clone().into_iter().last().map_or(span, |t| t.span());
                            return err(at, format!("unstaged serves {name} with a handler that takes no Req, so it cannot answer a screen's data: say unstaged or data, not both"));
                        }
                    }
                    if let Some(at) = serves.unchecked {
                        if path.trim_start_matches('/').split('/').next() == Some("corten") {
                            return err(at, format!("{name} says unchecked_origin, which passes requests on to another server, and \"{path}\" is under a path of Corten's own (/corten/..): give it a first segment of its own text"));
                        }
                    }
                    if let Some(without) = &serves.without {
                        if serves.unstaged.is_some() {
                            return err(without.at, format!("unstaged serves {name} without every stage, so it names none: say unstaged or without(..), not both"));
                        }
                        if serves.handlers.is_empty() {
                            return err(without.at, format!("without(..) says which stages {name}'s handlers go without, and it has none: #[route(\"{path}\", get = .., without(compression))]"));
                        }
                        // A form sends a GET or a POST; another method from another site's page is a
                        // script's, which asks first (CORS). A read never meets the check.
                        if without.has("same_origin") {
                            if let Some((any, _)) = serves.handlers.iter().find(|(m, _)| m.to_string() == "any") {
                                return err(any.span(), format!("without(same_origin) is for the one post = .. of a form on any site. A relay that leaves the check to the server behind it says unchecked_origin: #[route(\"{path}\", any = pass_on, unchecked_origin)]"));
                            }
                            if let Some((method, _)) = serves.handlers.iter().find(|(m, _)| m.to_string() != "post") {
                                return err(method.span(), format!("without(same_origin) lets a form on any site post to {name}, so post = .. is its only handler: serve {method} on a route of its own, at another path"));
                            }
                            if let Some((_, at)) = &serves.tool.name {
                                return err(*at, format!("{name} says without(same_origin), which takes a form post from any site and never learns who sent it, so it is no agent's tool: leave tool out"));
                            }
                        }
                    }
                    if serves.handlers.is_empty()
                        && prefix != Some(name.to_string().as_str())
                        && document != Some(name.to_string().as_str())
                    {
                        return err(
                            span,
                            format!(
                                "{name} has no handler: name the one that serves it, #[route(\"{path}\", get = {})]; a route an API serves goes in its #[corten::routes(api = ..)] module",
                                crate::names::snake(&name.to_string())
                            ),
                        );
                    }
                    if serves.handlers.is_empty() && area {
                        // The area's prefix with no page at its URL: no link to it can compile.
                        if !matches!(tokens.get(i + 2), Some(TokenTree::Punct(p)) if p.as_char() == ';') {
                            return err(
                                name.span(),
                                format!("{name} is the prefix, with no page at {path}, so it has no fields: pub struct {name};"),
                            );
                        }
                        if let Some(at) = serves.prefetch_at {
                            return err(
                                at,
                                format!(
                                    "{name} is the prefix, with no page at {path}, so nothing prefetches it: leave prefetch out"
                                ),
                            );
                        }
                        let at = route_at.expect("the route attribute was read");
                        out.drain(at..at + 2);
                        prefix_impl.extend(q(
                            "#[automatically_derived]
                            impl ::corten::Prefix for __A0 {
                                const PREFIX: &'static str = __A1;
                            }",
                            &[
                                TokenTree::Ident(name.clone()).into(),
                                TokenTree::Literal(proc_macro::Literal::string(&path)).into(),
                            ],
                        ));
                        routed.push(Routed {
                            name: name.clone(),
                            path,
                            span,
                            handlers: Vec::new(),
                            args: None,
                            rows: None,
                            data: None,
                            prefetch: None,
                            no_store: NoStore::Not,
                            doc: std::mem::take(&mut docs),
                            gives: Vec::new(),
                            unstaged: None,
                            patches: None,
                            actions: Vec::new(),
                            without: None,
                            unchecked: None,
                            tool: NamedTool::default(),
                            read_tool: NamedTool::default(),
                            unit: false,
                        });
                        start = None;
                        docs.clear();
                        derives = None;
                        route_at = None;
                        out.push(tokens[i].clone());
                        i += 1;
                        continue;
                    }
                    let at = start.unwrap_or(out.len());
                    let derive: Vec<TokenTree> = q("#[derive(::corten::Route)]", &[]).into_iter().collect();
                    out.splice(at..at, derive);
                    let args = lifetime_args(tokens.get(i + 2..).unwrap_or_default());
                    if let Some(at) = serves.patches {
                        if args.is_none() {
                            return err(
                                at,
                                format!("{name} has a type parameter, so it cannot say patches: give its fields concrete types"),
                            );
                        }
                    }
                    if let (Some((action, _)), None) = (serves.actions.first(), &args) {
                        return err(
                            action.span(),
                            format!("{name} has a type parameter, so its actions' addresses cannot be named: give its fields concrete types"),
                        );
                    }
                    if let Some(rows) = &serves.rows {
                        let at = rows.clone().into_iter().last().map_or(span, |t| t.span());
                        if !serves.handlers.iter().any(|(m, _)| m.to_string() == "get") {
                            return err(
                                at,
                                format!("rows name what {name}'s get serves: #[route(\"{path}\", get = .., rows = ..)]"),
                            );
                        }
                        if args.is_none() {
                            return err(
                                at,
                                format!(
                                    "{name} has a type parameter, so it cannot name its rows: give its fields concrete types"
                                ),
                            );
                        }
                    }
                    if let Some(data) = &serves.data {
                        let at = data.clone().into_iter().last().map_or(span, |t| t.span());
                        if !serves.handlers.iter().any(|(m, _)| m.to_string() == "get") {
                            return err(
                                at,
                                format!("data names what {name}'s get answers a data client with: #[route(\"{path}\", get = .., data = ..)]"),
                            );
                        }
                        if args.is_none() {
                            return err(
                                at,
                                format!(
                                    "{name} has a type parameter, so it cannot name its data: give its fields concrete types"
                                ),
                            );
                        }
                    }
                    routed.push(Routed {
                        name: name.clone(),
                        path,
                        span,
                        handlers: serves.handlers,
                        args,
                        rows: serves.rows,
                        data: serves.data,
                        prefetch: serves.prefetch,
                        no_store: serves.no_store,
                        doc: std::mem::take(&mut docs),
                        gives: serves.gives,
                        unstaged: serves.unstaged,
                        patches: serves.patches,
                        actions: serves.actions,
                        without: serves.without,
                        unchecked: serves.unchecked,
                        tool: serves.tool,
                        read_tool: serves.read_tool,
                        unit: match tokens.get(i + 2) {
                            Some(TokenTree::Punct(end)) => end.as_char() == ';',
                            Some(TokenTree::Group(body)) => body.delimiter() == Delimiter::Brace && body.stream().is_empty(),
                            _ => false,
                        },
                    });
                }
            }
            _ => {}
        }
        start = None;
        docs.clear();
        derives = None;
        route = None;
        route_at = None;
        out.push(tokens[i].clone());
        i += 1;
    }
    out.extend(prefix_impl);
    Ok((out.into_iter().collect(), routed))
}

/// `#[route("/..", get = show, post = save)]`: the path, its span, what it serves, and the attribute cut to `#[route("/..")]` for `#[derive(Route)]`. `None` for
/// another attribute, and for `#[route(query)]`, which has no path.
fn route_attr(attr: &Group) -> Result<Option<(String, Span, Serves, Group)>, Error> {
    let inner: Vec<TokenTree> = attr.stream().into_iter().collect();
    let [TokenTree::Ident(name), TokenTree::Group(args)] = inner.as_slice() else { return Ok(None) };
    if name.to_string() != "route" || args.delimiter() != Delimiter::Parenthesis {
        return Ok(None);
    }
    let args: Vec<TokenTree> = args.stream().into_iter().collect();
    let Some(TokenTree::Literal(lit)) = args.first() else { return Ok(None) };
    let text = lit.to_string();
    let Some(path) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else {
        return err(lit.span(), "a route's path is a string: #[route(\"/items/{id}\", get = show)]");
    };
    let mut serves = Serves::default();
    // `prefetch = false`, kept for `#[derive(Route)]`, which reads it.
    let mut keep: Vec<TokenTree> = Vec::new();
    let mut rest = &args[1..];
    while let Some(first) = rest.first() {
        if !matches!(first, TokenTree::Punct(p) if p.as_char() == ',') {
            return err(first.span(), "expected a comma, then a handler: get = show");
        }
        rest = &rest[1..];
        let end = rest.iter().position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')).unwrap_or(rest.len());
        let (part, after) = rest.split_at(end);
        rest = after;
        match part {
            [] => {}
            [TokenTree::Ident(key)] if key.to_string() == "no_store" => {
                if serves.no_store.said() {
                    return err(key.span(), "no_store is named twice");
                }
                serves.no_store = NoStore::All(key.span());
            }
            // `no_store(post)`: only the answers of the methods named.
            [TokenTree::Ident(key), TokenTree::Group(list)]
                if key.to_string() == "no_store" && list.delimiter() == Delimiter::Parenthesis =>
            {
                if serves.no_store.said() {
                    return err(key.span(), "no_store is named twice");
                }
                let mut methods: Vec<Ident> = Vec::new();
                let items: Vec<TokenTree> = list.stream().into_iter().collect();
                for item in items.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
                    match item {
                        [] => {}
                        [TokenTree::Ident(method)] if METHODS.contains(&method.to_string().as_str()) => {
                            if methods.iter().any(|m| m.to_string() == method.to_string()) {
                                return err(method.span(), format!("{method} is named twice in no_store(..)"));
                            }
                            methods.push(method.clone());
                        }
                        // `no_store(post get)`: a method, then more before the comma.
                        [TokenTree::Ident(method), next, ..] if METHODS.contains(&method.to_string().as_str()) => {
                            return err(next.span(), format!("expected a comma between the methods: no_store({method}, ..)"));
                        }
                        [other, ..] => {
                            return err(
                                other.span(),
                                format!("no_store(..) names methods, one of {}: #[route(\"{path}\", get = show, post = save, no_store(post))]", METHODS.join(", ")),
                            );
                        }
                    }
                }
                if methods.is_empty() {
                    return err(list.span(), format!("no_store(..) names the methods whose answers nothing keeps, or no_store alone covers every one: #[route(\"{path}\", get = show, post = save, no_store(post))]"));
                }
                serves.no_store = NoStore::Only(methods);
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), ..] if eq.as_char() == '=' && key.to_string() == "no_store" => {
                return err(key.span(), format!("no_store takes no value: #[route(\"{path}\", get = show, no_store)], or the methods it covers, no_store(post)"));
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), value @ ..] if eq.as_char() == '=' && key.to_string() == "prefetch" => {
                if serves.prefetch_at.is_some() {
                    return err(key.span(), "prefetch is named twice");
                }
                serves.prefetch_at = Some(key.span());
                keep.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
                keep.extend(part[..2].iter().cloned());
                match value {
                    [TokenTree::Ident(word)] if word.to_string() == "false" => keep.extend(value.iter().cloned()),
                    [TokenTree::Ident(word)] if word.to_string() == "true" => {
                        return err(word.span(), "a route is prefetched unless it says otherwise: leave prefetch = true out");
                    }
                    // A function of the route is named from where the module is declared, as its
                    // handlers are (`prefetch = cheap` beside `get = show`): the route asks an
                    // impl written there.
                    path if is_path(path) => {
                        serves.prefetch = Some(stream(path.iter().cloned()));
                        let at = path.last().map_or(key.span(), TokenTree::span);
                        keep.extend(respan(q("::corten::route::__private::prefetch_by", &[]), at));
                    }
                    _ => {
                        return err(
                            value.first().map_or(key.span(), TokenTree::span),
                            "prefetch takes false, or a function of the route that says which URLs may be fetched ahead of a click: prefetch = false, or prefetch = cheap with fn cheap(at: &Export) -> bool",
                        );
                    }
                }
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), rows @ ..] if eq.as_char() == '=' && key.to_string() == "rows" => {
                if serves.rows.is_some() {
                    return err(key.span(), "rows is named twice");
                }
                if rows.is_empty() || !is_path(rows) {
                    let span = rows.first().map_or(key.span(), TokenTree::span);
                    return err(span, "rows name the feed's row type: rows = Level (a path, as FeedResponse<Level> names it)");
                }
                serves.rows = Some(stream(rows.iter().cloned()));
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), data @ ..] if eq.as_char() == '=' && key.to_string() == "data" => {
                if serves.data.is_some() {
                    return err(key.span(), "data is named twice");
                }
                if data.is_empty() || !is_path(data) {
                    let span = data.first().map_or(key.span(), TokenTree::span);
                    return err(span, "data names the screen's data type: data = SetListing (a path, as HtmlResult<Screen<SetListing>> names it)");
                }
                serves.data = Some(stream(data.iter().cloned()));
            }
            [TokenTree::Ident(key), rest @ ..]
                if matches!(key.to_string().as_str(), "tool" | "tool_output" | "tool_description") =>
            {
                tool_key(&mut serves, key, rest)?;
            }
            // `unstaged`: the route is served outside the app's stages.
            [TokenTree::Ident(key), ..] if key.to_string() == "unstaged" => {
                if part.len() > 1 {
                    return err(part[1].span(), format!("unstaged takes no value: #[route(\"{path}\", get = ping, unstaged)]"));
                }
                if serves.unstaged.is_some() {
                    return err(key.span(), "unstaged is named twice");
                }
                serves.unstaged = Some(key.span());
            }
            // `without(compression)`: the stages the route goes without, by their words.
            [TokenTree::Ident(key), TokenTree::Group(list)]
                if key.to_string() == "without" && list.delimiter() == Delimiter::Parenthesis =>
            {
                if serves.without.is_some() {
                    return err(key.span(), "without is named twice: name every stage the route goes without in one without(..)");
                }
                let names = WORDS.iter().map(|(word, _)| *word).collect::<Vec<_>>().join(", ");
                let mut words: Vec<Ident> = Vec::new();
                let items: Vec<TokenTree> = list.stream().into_iter().collect();
                for item in items.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
                    match item {
                        [] => {}
                        [TokenTree::Ident(word)] => {
                            let text = word.to_string();
                            if !WORDS.iter().any(|(known, _)| *known == text) {
                                return err(word.span(), unworded(&text, &names));
                            }
                            if words.iter().any(|w| w.to_string() == text) {
                                return err(word.span(), format!("{text} is named twice in without(..)"));
                            }
                            words.push(word.clone());
                        }
                        [TokenTree::Ident(word), next, ..] => {
                            return err(next.span(), format!("expected a comma between the stages: without({word}, ..)"));
                        }
                        [other, ..] => {
                            return err(other.span(), format!("without(..) names the stages the route goes without, of {names}: #[route(\"{path}\", get = show, without(compression))]"));
                        }
                    }
                }
                if words.is_empty() {
                    return err(list.span(), format!("without(..) names the stages the route goes without, of {names}; a route that names none keeps them all, so leave it out"));
                }
                serves.without = Some(Without { at: key.span(), words });
            }
            [TokenTree::Ident(key), ..] if key.to_string() == "without" => {
                return err(key.span(), format!("without names the stages the route goes without in parentheses: #[route(\"{path}\", get = show, without(compression))]"));
            }
            // `unchecked_origin`: the server the route's handler passes requests on to makes the check.
            [TokenTree::Ident(key), ..] if key.to_string() == "unchecked_origin" => {
                if part.len() > 1 {
                    return err(part[1].span(), format!("unchecked_origin takes no value: #[route(\"{path}\", any = pass_on, unchecked_origin)]"));
                }
                if serves.unchecked.is_some() {
                    return err(key.span(), "unchecked_origin is named twice");
                }
                serves.unchecked = Some(key.span());
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), ..] if eq.as_char() == '=' && key.to_string() == "relay" => {
                return err(
                    key.span(),
                    "write any = pass_on, where Corten refuses other sites' writes, or any = pass_on, unchecked_origin, where the server behind the route must check them itself",
                );
            }
            // `patches`: the route's `get` answers a patch whenever the runtime asks.
            [TokenTree::Ident(key), ..] if key.to_string() == "patches" => {
                if part.len() > 1 {
                    return err(part[1].span(), format!("patches takes no value: #[route(\"{path}\", get = show, patches)]"));
                }
                if serves.patches.is_some() {
                    return err(key.span(), "patches is named twice");
                }
                serves.patches = Some(key.span());
            }
            [TokenTree::Ident(key), TokenTree::Punct(eq), ..] if eq.as_char() == '=' && key.to_string() == "gives" => {
                return err(
                    key.span(),
                    format!("gives names its layout reads in parentheses: #[route(\"{path}\", get = show, gives(CartCount))]"),
                );
            }
            [TokenTree::Ident(method), TokenTree::Punct(eq), handler @ ..] if eq.as_char() == '=' => {
                let key = method.to_string();
                if !METHODS.contains(&key.as_str()) {
                    return err(method.span(), format!("{key} is not a method: one of {}", METHODS.join(", ")));
                }
                if serves.handlers.iter().any(|(m, _)| m.to_string() == key) {
                    return err(method.span(), format!("{key} is named twice: a route has one handler per method"));
                }
                if !serves.handlers.is_empty() && (key == "any" || serves.handlers.iter().any(|(m, _)| m.to_string() == "any")) {
                    return err(
                        method.span(),
                        "any = .. serves every method, so it is the route's only handler: #[route(\"/{*rest}\", any = relay)]",
                    );
                }
                serves.handlers.push((method.clone(), handler_path(&key, method.span(), handler)?));
            }
            // `post(sku) = set_sku`: one of the page's posts, sent to its address with `do=sku`.
            [TokenTree::Ident(method), TokenTree::Group(named), TokenTree::Punct(eq), handler @ ..]
                if eq.as_char() == '=' && named.delimiter() == Delimiter::Parenthesis =>
            {
                if method.to_string() != "post" {
                    return err(
                        method.span(),
                        format!("only a post names an action, which a form sends to the page's own address: #[route(\"{path}\", get = show, post(sku) = set_sku)]"),
                    );
                }
                let inside: Vec<TokenTree> = named.stream().into_iter().collect();
                let [TokenTree::Ident(action)] = inside.as_slice() else {
                    return err(named.span(), format!("post(..) names one action, a word: #[route(\"{path}\", get = show, post(sku) = set_sku)]"));
                };
                let text = action.to_string();
                if let Some(why) = refused_action(&text) {
                    return err(action.span(), why);
                }
                if serves.actions.iter().any(|(a, _)| a.to_string() == text) {
                    return err(action.span(), format!("post({text}) is named twice: a page has one handler per action"));
                }
                let key = format!("post({text})");
                serves.actions.push((action.clone(), handler_path(&key, method.span(), handler)?));
            }
            // `gives(CartCount, Unread)`: the layout reads the route's `GET` page gives itself.
            [TokenTree::Ident(key), TokenTree::Group(list)]
                if key.to_string() == "gives" && list.delimiter() == Delimiter::Parenthesis =>
            {
                if serves.gives_at.is_some() {
                    return err(key.span(), "gives is named twice: name every read in one gives(..)");
                }
                serves.gives_at = Some(key.span());
                let items: Vec<TokenTree> = list.stream().into_iter().collect();
                for item in items.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
                    match item {
                        [] => {}
                        read if is_path(read) => {
                            let read = stream(read.iter().cloned());
                            if serves.gives.iter().any(|g| g.to_string() == read.to_string()) {
                                return err(item[0].span(), format!("{read} is named twice in gives(..)"));
                            }
                            serves.gives.push(read);
                        }
                        [other, ..] => {
                            return err(
                                other.span(),
                                format!("gives(..) names layout read types: #[route(\"{path}\", get = show, gives(CartCount))]"),
                            );
                        }
                    }
                }
                if serves.gives.is_empty() {
                    return err(list.span(), format!("gives(..) names the layout reads the page gives itself: #[route(\"{path}\", get = show, gives(CartCount))]"));
                }
            }
            [TokenTree::Ident(key), ..] if key.to_string() == "gives" => {
                return err(
                    key.span(),
                    format!("gives names its layout reads in parentheses: #[route(\"{path}\", get = show, gives(CartCount))]"),
                );
            }
            [TokenTree::Ident(key), ..] if key.to_string() == "no_store" => {
                return err(key.span(), format!("no_store is alone, or names its methods in parentheses: #[route(\"{path}\", get = show, no_store)] or no_store(post)"));
            }
            _ => {
                return err(
                    part[0].span(),
                    "expected a handler (get = show, post(sku) = set_sku), rows = .., data = .., prefetch = .., no_store, no_store(post), gives(CartCount), unstaged, patches, without(compression) or unchecked_origin",
                )
            }
        }
    }
    // Each method `no_store(..)` names is one the route has a handler for (`post` covers its
    // actions too).
    if let NoStore::Only(methods) = &serves.no_store {
        for method in methods {
            let named = method.to_string() == "post" && !serves.actions.is_empty();
            if !named && !serves.handlers.iter().any(|(m, _)| m.to_string() == method.to_string()) {
                return err(method.span(), format!("no_store({method}) names a method this route has no handler for: #[route(\"{path}\", {method} = .., no_store({method}))]"));
            }
        }
    }
    check_unchecked_origin(&serves, path)?;
    check_tools(&serves)?;
    // A screen's data is one answer of its `get`: `req.screen`'s, not a patch the runtime
    // applies nor a feed's rows, so a route says `data` alone of the three.
    if let Some(data) = &serves.data {
        if let Some(patches) = serves.patches {
            return err(patches, format!("data says the get of \"{path}\" answers a screen with its data, and patches that it answers the runtime's read with a patch: a route is one or the other, so say data or patches, not both"));
        }
        if let Some(rows) = &serves.rows {
            let at = rows
                .clone()
                .into_iter()
                .next()
                .map_or_else(|| data.clone().into_iter().next().map_or(Span::call_site(), |t| t.span()), |t| t.span());
            return err(at, format!("data says the get of \"{path}\" answers a screen with its data, and rows that it is a feed: a route is one or the other, so say data or rows, not both"));
        }
    }
    // An unstaged route is not a page, so a link to it is not fetched ahead of a click: it says
    // `prefetch = false` for `#[derive(Route)]`, and refuses a `prefetch` of its own.
    if serves.unstaged.is_some() {
        if let Some(at) = serves.prefetch_at {
            return err(
                at,
                format!(
                    "unstaged serves \"{path}\" as data, not a page, and a link to it is never prefetched: leave prefetch out"
                ),
            );
        }
        keep.extend(q(", prefetch = false", &[]));
    }
    // `patches`, right after the path, for `#[derive(Route)]`: the route's `Route::PATCHES`, which
    // `Area::route` and `Api::route` hold the `get` they are given to.
    // `actions` likewise, for its check that no query parameter of its own is `do`.
    let mut marked: Vec<TokenTree> = Vec::new();
    if serves.patches.is_some() {
        marked.extend(q(", __patches", &[]));
    }
    if !serves.actions.is_empty() {
        marked.extend(q(", __actions", &[]));
    }
    // `data = SetListing`, likewise: the route's `Route::Data`, which `Area::route` and
    // `Api::route` require the `get` they are given to answer. The type is named where the routes
    // module is declared, in `RouteData` (below), since the module may be declared in a function,
    // whose items no path from inside it reaches.
    if serves.data.is_some() {
        marked.extend(q(", __data", &[]));
    }
    if serves.tool.name.is_some() || serves.read_tool.name.is_some() {
        marked.extend(q(", __tool", &[]));
    }
    marked.append(&mut keep);
    keep = marked;
    let mut cut_args = Group::new(Delimiter::Parenthesis, stream(std::iter::once(TokenTree::Literal(lit.clone())).chain(keep)));
    cut_args.set_span(attr.span());
    let mut cut = Group::new(Delimiter::Bracket, stream([TokenTree::Ident(name.clone()), TokenTree::Group(cut_args)]));
    cut.set_span(attr.span());
    Ok(Some((path.to_string(), lit.span(), serves, cut)))
}

/// Reads `tool = ".."`, `tool_output = T` or `tool_description = ".."` into the route's own tool,
/// or, written `tool(get) = ".."`, into its read's. `rest` is what follows `key`.
fn tool_key(serves: &mut Serves, key: &Ident, rest: &[TokenTree]) -> Result<(), Error> {
    let mut said = key.to_string();
    let (words, rest) = match rest {
        [TokenTree::Group(words), rest @ ..] if words.delimiter() == Delimiter::Parenthesis => (Some(words), rest),
        _ => (None, rest),
    };
    let (mut read, mut idempotent) = (false, false);
    if let Some(words) = words {
        let inside: Vec<TokenTree> = words.stream().into_iter().collect();
        match inside.as_slice() {
            [word] if is_ident(Some(word), "get") => read = true,
            [word] if said == "tool" && is_ident(Some(word), "idempotent") => idempotent = true,
            _ => {
                let at = inside.last().map_or(words.span(), TokenTree::span);
                return err(at, match said.as_str() {
                    "tool" => "tool(..) takes one word: get, for the tool of a get beside a write (always idempotent), or idempotent, for a write that a repeated call leaves as one call would; a write's tool is otherwise tool = \"name\"".to_owned(),
                    _ => format!("{said}(..) takes only get, for the tool that tool(get) names; the route's own is {said} = .."),
                });
            }
        }
    }
    let tool = if read { &mut serves.read_tool } else { &mut serves.tool };
    if read {
        said.push_str("(get)");
    }
    let value = match rest {
        [eq, value @ ..] if is_punct(Some(eq), '=') => value,
        _ => &[],
    };
    let at = value.first().map_or(key.span(), TokenTree::span);
    let twice = match key.to_string().as_str() {
        "tool" => {
            let text = if let [TokenTree::Literal(name)] = value { name.to_string() } else { String::new() };
            let Some(text) = text.strip_prefix('"').and_then(|text| text.strip_suffix('"')) else {
                return err(at, format!("{said}'s name is a string: {said} = \"items.get\""));
            };
            if text.is_empty() {
                return err(at, format!("{said}'s name is not empty"));
            }
            tool.idempotent = idempotent;
            tool.name.replace((text.to_owned(), key.span())).is_some()
        }
        "tool_output" => {
            if !is_path(value) {
                return err(at, format!("{said} names the tool's output type: {said} = AlertSet"));
            }
            tool.output.replace(stream(value.iter().cloned())).is_some()
        }
        _ => {
            let written = if let [TokenTree::Literal(text)] = value { text.to_string() } else { String::new() };
            if !(written.starts_with('"') || written.starts_with("r\"") || written.starts_with("r#")) {
                return err(at, format!("{said} is a string: {said} = \"Sets a price alert.\""));
            }
            if written.trim_start_matches('r').trim_matches('#') == "\"\"" {
                return err(
                    at,
                    format!("{said} is not empty: leave it out and the route's doc comment is the tool's description"),
                );
            }
            tool.description.replace(value[0].clone()).is_some()
        }
    };
    if twice {
        return err(key.span(), format!("{said} is named twice"));
    }
    Ok(())
}

/// Holds a route that says `unchecked_origin` to one handler for every method and to none of the
/// words that say something of an answer of the app's own: a relay's answer is another server's, and
/// it keeps every stage but the one check.
fn check_unchecked_origin(serves: &Serves, path: &str) -> Result<(), Error> {
    let Some(at) = serves.unchecked else { return Ok(()) };
    if !matches!(serves.handlers.as_slice(), [(method, _)] if method.to_string() == "any") || !serves.actions.is_empty() {
        return err(at, "unchecked_origin goes with any = .., the route's only handler: #[route(\"/auth/{*rest}\", any = pass_on, unchecked_origin)], and only where the server behind checks other sites' writes itself");
    }
    if let Some(without) = &serves.without {
        return err(without.at, format!("unchecked_origin leaves the same-origin check of \"{path}\" to the server behind it, and the route keeps every other stage: leave without(..) out"));
    }
    if let Some(at) = serves.unstaged {
        return err(at, format!("unchecked_origin leaves the same-origin check of \"{path}\" to the server behind it, and the route keeps every other stage: leave unstaged out"));
    }
    let tool = |tool: &NamedTool| {
        let output = tool.output.clone().and_then(|output| output.into_iter().next()).map(|token| token.span());
        tool.name.as_ref().map(|(_, at)| *at).or(output).or(tool.description.as_ref().map(TokenTree::span))
    };
    let of_an_answer =
        |word: &Option<TokenStream>| word.clone().and_then(|word| word.into_iter().next()).map(|token| token.span());
    for (word, said) in [
        ("tool", tool(&serves.tool).or_else(|| tool(&serves.read_tool))),
        ("data", of_an_answer(&serves.data)),
        ("rows", of_an_answer(&serves.rows)),
        ("patches", serves.patches),
        ("gives(..)", serves.gives_at),
        ("no_store", serves.no_store.at()),
    ] {
        if let Some(said) = said {
            return err(said, format!("unchecked_origin says the answers of \"{path}\" are another server's, passed on as they come, and {word} says what an answer of the app's own is: leave {word} out"));
        }
    }
    Ok(())
}

/// Refuses a tool the route's handlers cannot be, and what is said of a tool it does not name.
fn check_tools(serves: &Serves) -> Result<(), Error> {
    let get = serves.handlers.iter().any(|(method, _)| method.to_string() == "get");
    let writes = serves.handlers.len() - usize::from(get);
    for (tool, read, of) in [(&serves.read_tool, true, "(get)"), (&serves.tool, false, "")] {
        let Some((_, at)) = &tool.name else {
            if let Some(output) = &tool.output {
                let at = output.clone().into_iter().next().map_or(Span::call_site(), |token| token.span());
                return err(at, format!("tool_output{of} belongs to a route with tool{of} = \"name\""));
            }
            if let Some(description) = &tool.description {
                return err(description.span(), format!("tool_description{of} belongs to a route with tool{of} = \"name\""));
            }
            continue;
        };
        // An unstaged route reads no caller and no body; a tool's call goes through the stages.
        if serves.unstaged.is_some() {
            return err(
                *at,
                "an unstaged route cannot be a tool: its handler reads no caller and no body, which a tool's call sends",
            );
        }
        if let Some((method, _)) = serves
            .handlers
            .iter()
            .find(|(method, _)| !matches!(method.to_string().as_str(), "get" | "post" | "put" | "patch" | "delete"))
        {
            return err(method.span(), format!("a route tool calls a get, post, put, patch or delete handler, not {method}"));
        }
        if read && !get {
            return err(
                *at,
                "tool(get) names the tool of the route's get, and this route has no get: a write's tool is tool = \"name\"",
            );
        }
        if read && writes == 0 {
            return err(*at, "this get has no post, put, patch or delete beside it, so its tool is tool = \"name\": tool(get) is for a get beside a write");
        }
        if !read && writes > 1 {
            return err(*at, "a route tool calls one handler, and this route has several writes: split it. Beside several writes only a get is a tool, tool(get) = \"name\"");
        }
        if !read && writes == 1 {
            if tool.output.is_none() {
                return err(*at, "a route tool that writes names its output: tool_output = T");
            }
        } else if !get {
            return err(*at, "a route tool calls the route's get or its one write, and this route has neither");
        } else if serves.data.is_none() && tool.output.is_none() {
            return err(*at, format!("a get route tool names its output: data = T, or tool_output{of} = T"));
        }
    }
    if let (Some((read, at)), Some((own, _))) = (&serves.read_tool.name, &serves.tool.name) {
        if read == own {
            return err(*at, format!("tool(get) and tool are both named \"{own}\": give each tool its own name"));
        }
    }
    Ok(())
}

/// A handler as `key = ..` names it: a function's path, without type arguments, and not through
/// `Self`, which where the macro writes the path would be a type of the macro's own.
fn handler_path(key: &str, at: Span, handler: &[TokenTree]) -> Result<TokenStream, Error> {
    if handler.iter().any(|t| is_punct(Some(t), '<')) {
        return err(
            handler[0].span(),
            format!("{key} = names a handler without type arguments: a generic handler's route is picked by the Params it takes, and a route without a parameter takes a handler of its own ({key} = relay_here) that calls the shared code"),
        );
    }
    if handler.is_empty() || !is_path(handler) {
        let span = handler.first().map_or(at, TokenTree::span);
        return err(span, format!("name a handler function: {key} = show (a path, not a closure)"));
    }
    if handler[0].to_string() == "Self" {
        return err(
            handler[0].span(),
            format!("a module of routes has no Self, even inside an impl's function: name the handler's type itself, {key} = Shop::show"),
        );
    }
    Ok(stream(handler.iter().cloned()))
}

/// Names an action cannot have: the route's own methods (`Route`, `Render`, `AttrValue`,
/// `Display`), which the action's method of the same name would hide.
const RESERVED_ACTIONS: &[&str] = &["href", "at", "may_prefetch", "write_href", "render", "write_attr", "fmt", "to_string"];

/// Why a post cannot be named `text`, if it cannot: `post(move)`, `post(r#type)`, `post(href)`.
fn refused_action(text: &str) -> Option<String> {
    let name = text.strip_prefix("r#").unwrap_or(text);
    // `gen` is a keyword since edition 2024 alone, and a macro cannot see the edition: in an older one
    // `post(gen)` is a name as any other.
    let keyword = crate::names::KEYWORDS.contains(&name) && text != "gen";
    if keyword || ["self", "Self", "super", "crate", "true", "false"].contains(&name) {
        return Some(format!(
            "{name} is a Rust keyword, so it cannot name a post: the post's address is a method of that name on the route; name the post with another word for what it does, post(save_draft) = .."
        ));
    }
    if name != text {
        return Some(format!("a post is named without r#: post({name}) = .."));
    }
    if RESERVED_ACTIONS.contains(&text) {
        return Some(format!(
            "{text} cannot name an action: the route's {text}() would be the action's address, not what a route's {text}() is; name it for what it does, post(save_draft) = .."
        ));
    }
    if !text.is_ascii() {
        return Some(format!(
            "{text} cannot name an action: its address carries the name as written, which a browser sends percent-encoded; name it in ASCII"
        ));
    }
    None
}

/// `show`, `items::show`, `crate::items::show`, `::items::show`: identifiers joined by `::`.
pub(crate) fn is_path(tokens: &[TokenTree]) -> bool {
    let colons = |a: &TokenTree, b: &TokenTree| matches!((a, b), (TokenTree::Punct(a), TokenTree::Punct(b)) if a.as_char() == ':' && b.as_char() == ':');
    let mut rest = match tokens {
        [a, b, tail @ ..] if colons(a, b) => tail,
        _ => tokens,
    };
    loop {
        match rest {
            [TokenTree::Ident(_)] => return true,
            [TokenTree::Ident(_), a, b, tail @ ..] if colons(a, b) => rest = tail,
            _ => return false,
        }
    }
}

/// A struct's generics, written as arguments that name it in a function body: `<'_, '_>` for its
/// lifetimes, nothing when it has none, and `None` when it has a type parameter.
fn lifetime_args(after_name: &[TokenTree]) -> Option<String> {
    if !matches!(after_name.first(), Some(TokenTree::Punct(p)) if p.as_char() == '<') {
        return Some(String::new());
    }
    let mut depth = 0;
    let mut params = vec![Vec::new()];
    for token in after_name {
        if let TokenTree::Punct(p) = token {
            match p.as_char() {
                '<' => {
                    depth += 1;
                    if depth == 1 {
                        continue;
                    }
                }
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                ',' if depth == 1 => {
                    params.push(Vec::new());
                    continue;
                }
                _ => {}
            }
        }
        params.last_mut().expect("one at least").push(token.clone());
    }
    params.retain(|p| !p.is_empty());
    let lifetimes = params.iter().all(|p| matches!(p.first(), Some(TokenTree::Punct(q)) if q.as_char() == '\''));
    lifetimes.then(|| format!("<{}>", vec!["'_"; params.len()].join(", ")))
}

/// A route struct's lifetime arguments as the tool's impl names them, `'static` each (`<'_>` is
/// `<'static>`): an impl outside a function cannot name the elided ones.
fn route_tool_type_args(args: &str) -> String {
    let mut out = String::with_capacity(args.len());
    let mut chars = args.chars().peekable();
    while let Some(ch) = chars.next() {
        out.push(ch);
        if ch == '\'' {
            while let Some(next) = chars.peek().copied() {
                if next.is_ascii_alphanumeric() || next == '_' {
                    chars.next();
                } else {
                    break;
                }
            }
            out.push_str("static");
        }
    }
    out
}

/// `#[derive(.., Route, ..)]`, by any path ending in `Route`.
fn derives_route(attr: &Group) -> bool {
    let inner: Vec<TokenTree> = attr.stream().into_iter().collect();
    match inner.as_slice() {
        [TokenTree::Ident(name), TokenTree::Group(list)] if name.to_string() == "derive" => {
            list.stream().into_iter().any(|t| matches!(t, TokenTree::Ident(id) if id.to_string() == "Route"))
        }
        _ => false,
    }
}

/// Whether `path` has a parameter where `other` has its catch-all, after the same segments
/// (`/{name}` and `/{*page}`), which axum's router refuses to hold together.
fn beside_catch_all(path: &str, other: &str) -> bool {
    let param = |s: &str| s.starts_with('{') && s.ends_with('}');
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

/// Two paths a request matches the same way: equal once each `{param}` is just a parameter.
fn same_pattern(a: &str, b: &str) -> bool {
    fn shape(path: &str) -> String {
        let mut out = String::new();
        let mut in_param = false;
        for c in path.chars() {
            match c {
                '{' => {
                    in_param = true;
                    out.push('{');
                }
                '}' => {
                    in_param = false;
                    out.push('}');
                }
                '*' if in_param => out.push('*'),
                _ if in_param => {}
                _ => out.push(c),
            }
        }
        out
    }
    shape(a) == shape(b)
}

#[cfg(test)]
mod tests {
    use super::{beside_catch_all, refused_action};

    #[test]
    fn a_post_s_name_is_refused_for_what_is_wrong_with_it() {
        for (name, why) in [
            ("move", "move is a Rust keyword, so it cannot name a post"),
            ("r#move", "move is a Rust keyword, so it cannot name a post"),
            ("true", "true is a Rust keyword"),
            ("r#gen", "gen is a Rust keyword"),
            ("r#save", "a post is named without r#: post(save) = .."),
            ("href", "href cannot name an action: the route's href()"),
            ("größe", "name it in ASCII"),
        ] {
            let said = refused_action(name).unwrap_or_default();
            assert!(said.contains(why), "{name}: {said}");
        }
        for name in ["save", "place", "moved", "type_of", "gen"] {
            assert_eq!(refused_action(name), None, "{name}");
        }
    }

    #[test]
    fn a_parameter_beside_a_catch_all_is_found() {
        for (path, other, beside) in [
            ("/{name}", "/{*page}", true),
            ("/docs/{name}", "/docs/{*rest}", true),
            ("/{kind}/{name}", "/{a}/{*rest}", true),
            ("/{name}/more", "/{*page}", true),
            ("/{kind}/{name}", "/{*page}", true),
            ("/docs/{name}", "/{*page}", false),
            ("/docs/{name}", "/blog/{*rest}", false),
            ("/docs", "/{*page}", false),
            ("/{*page}", "/{*page}", false),
            ("/docs/{name}", "/docs/{id}", false),
        ] {
            assert_eq!(beside_catch_all(path, other), beside, "{path} beside {other}");
        }
    }
}
