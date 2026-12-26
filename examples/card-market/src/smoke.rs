//! What only the browser test serves, built in with `CARD_MARKET_SMOKE=1` or the `smoke` feature
//! (`build.rs`, `app::app_with`): a count of the requests that reach the server for each URL under
//! `/smoke` and at `/mcp`, read at `/smoke/requests`, so the test counts on the server what a
//! navigation under the service worker sends; a one-time link under a `network_only` prefix, as an
//! OAuth callback or a magic link is, that redirects to a page; that page, which the worker
//! answers as any page; whether the worker's request for the offline page had a cookie; a page
//! that is the same for everyone (`Public`), which Back shows from
//! the browser's cache while its lifetime lasts, and asks the server for again after a write (one
//! answered `204` too); and a page with another layout, which the runtime loads in full.
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use corten::{
    http::{HeaderMap, Request, Response, StatusCode, header},
    prelude::*,
};

use crate::views::{Layout, Static};

#[corten::routes(area = Smoke, state = Requests)]
pub mod url {
    #[route("/smoke")]
    pub struct Smoke;

    /// How many requests reached the server for each counted URL, one `count url` a line.
    #[route("/smoke/requests", get = requests)]
    pub struct Counted;

    /// A one-time link under a `network_only` prefix: a redirect to [`Landed`], for a form posted
    /// to it too.
    #[route("/smoke/once", get = once, post = once)]
    pub struct Once;

    /// The page the link lands on, which is not network-only.
    #[route("/smoke/landed", get = landed)]
    pub struct Landed;

    /// A page that is the same for everyone, kept for a minute, and a write to it answered `204`.
    #[route("/smoke/shared", get = shared, post = saved)]
    pub struct Shared;

    /// A page in another layout than [`Shared`]'s, so a client navigation between them loads the
    /// page in full.
    #[route("/smoke/apart", get = apart)]
    pub struct Apart;
}

/// The requests counted so far, by [`key`].
#[derive(Clone, Default)]
pub struct Requests(Arc<Mutex<BTreeMap<String, u32>>>);

impl Middleware for Requests {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        if let Some(key) = key(req.uri().path(), req.uri().query()) {
            self.count(key);
        }
        next.run(req).await
    }
}

impl Requests {
    fn count(&self, key: String) {
        *self.0.lock().unwrap().entry(key).or_default() += 1;
    }
}

/// The app's error page, counting the PWA's offline page as it draws it: the worker asks for that
/// one as it installs, at a path outside the routes [`Requests`] is on.
pub async fn error_page(failure: Failure, State(seen): State<Requests>, headers: HeaderMap, req: Req) -> HtmlResult {
    if matches!(failure, Failure::Offline) {
        let cookie = if headers.contains_key(header::COOKIE) { "?cookie" } else { "" };
        seen.count(format!("/offline{cookie}"));
    }
    crate::views::error_page(failure, req).await
}

/// The paths the test sends, and the queries it adds to them, each naming the engine it runs in.
const PATHS: [&str; 4] = ["/mcp", "/smoke/once", "/smoke/landed", "/smoke/shared"];
const QUERIES: [&str; 7] = ["code", "again", "offline", "back", "write", "saved", "reload"];
const ENGINES: [&str; 3] = ["Chromium", "Firefox", "WebKit"];

/// What a request is counted as: its path and query when they are ones the test sends, `other`
/// (or `{path}?other`) when not, so the count holds a few dozen keys whatever reaches it; none for
/// the reading of the count itself.
fn key(path: &str, query: Option<&str>) -> Option<String> {
    if path == url::Counted::PATH {
        return None;
    }
    if !PATHS.contains(&path) {
        return Some("other".into());
    }
    Some(match query.map(|query| query.split_once('=')) {
        None => path.into(),
        Some(Some((name, engine))) if QUERIES.contains(&name) && ENGINES.contains(&engine) => format!("{path}?{name}={engine}"),
        Some(_) => format!("{path}?other"),
    })
}

async fn requests(State(seen): State<Requests>) -> String {
    let seen = seen.0.lock().unwrap();
    seen.iter().map(|(url, count)| format!("{count} {url}\n")).collect()
}

async fn once(req: Req) -> HtmlResult {
    req.redirect(&url::Landed)
}

// Test fixture text, not a message: the browser test reads "Landed", and only its image serves it.
async fn landed(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Landed" head="">
            <h1>"Landed"</h1>
        </Layout>
    })
}

// Test fixture text, not a message, as above.
async fn shared(req: Req) -> Public<HtmlResult> {
    let page = req.page(html! {
        <Layout req={&req} title="Shared" head="">
            <h1>"Shared"</h1>
        </Layout>
    });
    Public::new(Duration::from_secs(60), page)
}

async fn saved() -> StatusCode {
    StatusCode::NO_CONTENT
}

// Test fixture text, not a message, as above.
async fn apart(req: Req) -> HtmlResult {
    req.page(html! {
        <Bare req={&req}>
            <h1>"Apart"</h1>
        </Bare>
    })
}

/// A document with nothing around `<main>` (no site header), so its shell is not [`Layout`]'s, and
/// the app's script, which marks when the runtime is ready.
#[component]
fn Bare(req: &Req, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Apart | Card Market"</title>
                <Corten />
                <script type="module" src={req.asset(Static::APP_JS)}></script>
            </head>
            <body>
                <main>{children}</main>
            </body>
        </html>
    }
}

#[cfg(test)]
mod tests {
    use super::key;

    #[test]
    fn the_count_keeps_the_urls_the_test_sends_and_folds_the_rest() {
        assert_eq!(key("/mcp", None).as_deref(), Some("/mcp"));
        assert_eq!(key("/smoke/once", Some("code=WebKit")).as_deref(), Some("/smoke/once?code=WebKit"));
        assert_eq!(key("/smoke/once", Some("code=anything")).as_deref(), Some("/smoke/once?other"));
        assert_eq!(key("/smoke/landed", Some("a=1&b=2")).as_deref(), Some("/smoke/landed?other"));
        assert_eq!(key("/smoke/shared", Some("back=Firefox")).as_deref(), Some("/smoke/shared?back=Firefox"));
        assert_eq!(key("/smoke/shared", Some("write=WebKit")).as_deref(), Some("/smoke/shared?write=WebKit"));
        assert_eq!(key("/smoke/shared", Some("saved=Chromium")).as_deref(), Some("/smoke/shared?saved=Chromium"));
        assert_eq!(key("/smoke/shared", Some("reload=Firefox")).as_deref(), Some("/smoke/shared?reload=Firefox"));
        assert_eq!(key("/smoke/nowhere", None).as_deref(), Some("other"));
        assert_eq!(key("/smoke/requests", None), None, "reading the count is not counted");
    }
}
