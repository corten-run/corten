//! Routes that name the stages they go without (`without(..)`, `crate::stage`): each word empties
//! its own stage and no other, on a write as on a read, the readers and answers are held to the
//! tables in docs/router-layers.md, and the startup refusals of guarantees 5 and 9.

use super::*;
use crate::stage::{Standalone, UncheckedOrigin, WithoutDeadline, WithoutErrorPages, WithoutSameOrigin};

/// An API whose routes name each word, beside one that names none.
#[crate::routes(api = WordsApi)]
mod words_api {
    #[route("/api")]
    pub struct WordsApi;

    #[route("/api/kept", get = words_slow)]
    pub struct Kept;

    #[route("/api/unbounded", get = words_slow, without(deadline))]
    pub struct Unbounded;

    #[route("/api/long", get = words_long)]
    pub struct Long;

    #[route("/api/uncoded", get = words_long, without(compression))]
    pub struct Uncoded;

    #[route("/api/near", get = words_text)]
    pub struct Near;

    #[route("/api/own", get = words_text, without(allowed_origins))]
    pub struct Own;
}

/// Answers after the API's deadline.
async fn words_slow() -> &'static str {
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    "late"
}

/// A body long enough that the compression stage codes it.
async fn words_long() -> String {
    "x".repeat(2048)
}

async fn words_text() -> &'static str {
    "ok"
}

/// The app's own routes: one without the error page and the deadline, beside one that keeps them.
#[crate::routes]
mod words_pages {
    #[route("/gone", get = words_gone)]
    pub struct Gone;

    #[route("/gone-plain", get = words_gone, without(deadline, error_pages))]
    pub struct GonePlain;

    #[route("/boom-plain", get = words_boom, without(error_pages))]
    pub struct BoomPlain;

    #[route("/long-plain", get = words_long, without(compression))]
    pub struct LongPlain;

    #[route("/figure", get = words_figure)]
    pub struct Figure;

    #[route("/figure-plain", get = words_figure, without(error_pages))]
    pub struct FigurePlain;

    #[route("/held-html", get = words_held_html, without(error_pages))]
    pub struct HeldHtml;
}

/// A JSON route's failure.
#[cfg(feature = "json")]
async fn words_figure() -> crate::JsonResult<u32> {
    Err(crate::Error::not_found().into())
}
#[cfg(not(feature = "json"))]
async fn words_figure() -> &'static str {
    "figure"
}

/// A failure: the error's own plain text without the error page, the app's page with it.
async fn words_gone() -> Result<&'static str, crate::Error> {
    Err(crate::Error::new("a failure the visitor is not shown").with_status(StatusCode::NOT_FOUND))
}

/// A handler-made failure with an opaque held body, not a `Failed` marker or plain text.
struct HeldHtml(crate::response::Response);

impl crate::response::IntoResponse for HeldHtml {
    fn into_response(self) -> crate::response::Response {
        self.0
    }
}

impl crate::answer::Answer for HeldHtml {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    const KEEPS_STAGES: bool = false;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::answer::AnyAnswer;
}

async fn words_held_html() -> HeldHtml {
    let response = crate::response::Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(http::header::CONTENT_TYPE, "text/html")
        .body(crate::body::Body::from("<p>opaque failure</p>"))
        .unwrap();
    HeldHtml(response)
}

/// A handler for any route with a parameter.
async fn words_at<R: crate::route::FromUrl>(_: crate::Params<R>) -> &'static str {
    "at"
}

async fn words_boom() -> &'static str {
    if true {
        panic!("a handler without the error page")
    } else {
        "never"
    }
}

fn words_app() -> Router {
    App::new(words_pages::router())
        .error_page(test_error_page, ())
        .deadline(std::time::Duration::from_millis(50))
        .api(|api| words_api::api(api.allow_origin("https://near.example")))
        .router()
}

async fn words_call(router: &Router, method: &str, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, http::HeaderMap, String) {
    let mut req = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
    (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
}

#[tokio::test]
async fn a_route_without_the_deadline_answers_past_it_and_one_beside_it_does_not() {
    let router = words_app();
    let (status, _, body) = words_call(&router, "GET", "/api/unbounded", &[]).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "late"));
    let (status, _, _) = words_call(&router, "GET", "/api/kept", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "the route beside it keeps the API's deadline");
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn a_route_without_compression_is_never_coded_and_does_not_vary_on_the_offer() {
    let router = words_app();
    let offer = [("accept-encoding", "gzip, br")];
    let (status, headers, body) = words_call(&router, "GET", "/api/uncoded", &offer).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 2048));
    assert!(!headers.contains_key("content-encoding"), "{headers:?}");
    let vary = headers.get_all("vary").iter().map(|v| v.to_str().unwrap().to_ascii_lowercase()).collect::<Vec<_>>();
    assert!(!vary.iter().any(|v| v.contains("accept-encoding")), "{vary:?}");
    let (_, headers, _) = words_call(&router, "GET", "/api/long", &offer).await;
    assert!(headers.contains_key("content-encoding"), "the route beside it is coded: {headers:?}");
}

#[tokio::test]
async fn a_route_without_allowed_origins_answers_no_preflight_and_names_no_origin() {
    let router = words_app();
    let from = [("origin", "https://near.example")];
    let (status, headers, body) = words_call(&router, "GET", "/api/own", &from).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "ok"));
    assert!(!headers.contains_key("access-control-allow-origin"), "{headers:?}");
    let varies = |headers: &http::HeaderMap| headers.get_all("vary").iter().any(|v| v.to_str().unwrap().contains("origin"));
    assert!(!varies(&headers), "its answer is the same for every origin: {headers:?}");
    let (_, headers, _) = words_call(&router, "GET", "/api/near", &from).await;
    assert!(varies(&headers), "{headers:?}");
    assert_eq!(headers["access-control-allow-origin"], "https://near.example", "the route beside it keeps the API's origins");
    let preflight = [("origin", "https://near.example"), ("access-control-request-method", "GET")];
    let (status, headers, _) = words_call(&router, "OPTIONS", "/api/own", &preflight).await;
    assert!(!headers.contains_key("access-control-allow-origin"), "{status}: {headers:?}");
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "its OPTIONS is the route's own 405");
    let (status, headers, _) = words_call(&router, "OPTIONS", "/api/near", &preflight).await;
    assert!(status.is_success() && headers.contains_key("access-control-allow-origin"), "{status}: {headers:?}");
    // A route that takes `OPTIONS` runs its handler, and Corten adds no origin to the answer.
    let router = words_write_app().router();
    for path in ["/api/any", "/api/options"] {
        let ran = WORDS_WRITTEN.get();
        let (status, headers, body) = words_send(&router, "OPTIONS", path, &preflight, "").await;
        assert_eq!((status, body.as_str(), WORDS_WRITTEN.get() - ran), (StatusCode::OK, "ok", 1), "{path}");
        assert!(!headers.contains_key("access-control-allow-origin"), "{path}: {headers:?}");
    }
}

/// An API's WebSockets: one a site the API names may open, and one for the app's own pages.
#[crate::routes(api = WordsSockets)]
mod words_sockets {
    #[route("/live")]
    pub struct WordsSockets;

    #[route("/live/near", get = words_socket)]
    pub struct Near;

    #[route("/live/own/{room}", get = words_room, without(allowed_origins))]
    pub struct Own {
        pub room: u32,
    }
}

async fn words_socket(upgrade: crate::upgrade::Upgrade) -> crate::Result<crate::upgrade::Switch> {
    upgrade.websocket(|stream, _| async move { drop(stream) })
}

async fn words_room(
    _: crate::Params<words_sockets::Own>,
    upgrade: crate::upgrade::Upgrade,
) -> crate::Result<crate::upgrade::Switch> {
    words_socket(upgrade).await
}

/// A WebSocket's handshake is checked where its handler takes it, after the stages: a route without
/// the API's allowed origins switches for the app's own pages and those of the sites its policy
/// names, not for the API's, nor for any site where the API allows every one.
#[tokio::test]
async fn a_route_without_allowed_origins_does_not_switch_for_its_api_s_sites() {
    words_switches(|api| api.allow_origin("https://near.example"), "403").await;
    words_switches(|api| api.allow_any_origin(), "101").await;
}

/// Asks for each switch as a page of each site does, in an API that `allows` them; `other_near`
/// is what a site nothing names gets where the route reads the API's origins, without cookies.
async fn words_switches(
    allows: fn(crate::Api<words_sockets::WordsSockets>) -> crate::Api<words_sockets::WordsSockets>,
    other_near: &str,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::new())
        .policy(crate::security::Policy::new().allow_origin("https://house.example"))
        .api(move |api| words_sockets::api(allows(api)));
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let near = "origin: https://near.example\r\nsec-fetch-site: cross-site\r\n";
    let house = "origin: https://house.example\r\nsec-fetch-site: cross-site\r\n";
    let other = "origin: https://other.example\r\nsec-fetch-site: cross-site\r\n";
    let other_known = "origin: https://other.example\r\nsec-fetch-site: cross-site\r\ncookie: s=1\r\n";
    let same = "origin: http://localhost\r\nsec-fetch-site: same-origin\r\n";
    for (path, from, expected) in [
        ("/live/near", near, "101"),
        ("/live/near", other, other_near),
        ("/live/near", other_known, "403"),
        ("/live/own/7", near, "403"),
        ("/live/own/7", other, "403"),
        ("/live/own/7", house, "101"),
        ("/live/own/7", same, "101"),
        ("/live/own/7", "", "101"),
    ] {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let handshake = format!(
            "GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n{from}\r\n"
        );
        stream.write_all(handshake.as_bytes()).await.unwrap();
        let mut status = [0; 12];
        stream.read_exact(&mut status).await.unwrap();
        assert_eq!(std::str::from_utf8(&status).unwrap(), format!("HTTP/1.1 {expected}"), "{path} {from:?}");
    }
    let _ = stop.send(());
    let _ = server.await;
}

#[tokio::test]
async fn a_route_without_the_error_page_sends_its_failure_as_made_and_keeps_the_floor() {
    let router = words_app();
    let html = [("accept", "text/html")];
    let (status, headers, body) = words_call(&router, "GET", "/gone-plain", &html).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, "Not Found"), "the error as it made itself, not the page");
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/plain"), "{headers:?}");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert!(headers.contains_key("cache-control"), "the cache rule is kept: {headers:?}");
    let (status, _, body) = words_call(&router, "GET", "/gone", &html).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("Not found") && body.contains("<html"), "the route beside it draws the error page: {body}");
    // A panic is still the floor's 500.
    let (status, _, _) = words_call(&router, "GET", "/boom-plain", &html).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
}

/// A write the runtime sends has its page filled late where the layout has a read. On a route
/// without the error page its failure goes out as made too: the refusal of a method no route of the
/// app takes (a `501`), and what the route's own write answers.
#[tokio::test]
async fn a_write_to_a_route_without_the_error_page_fails_as_made_in_a_layout_with_reads() {
    struct Three;

    impl crate::LayoutRead for Three {
        type Value = u32;

        fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
            Some(std::future::ready(3))
        }

        fn view(count: &u32) -> impl Render + '_ {
            html! { <span>{*count}</span> }
        }
    }

    let router = App::new(words_pages::router()).error_page(test_error_page, ()).layout_read(Three).router();
    let whole = [("accept", "text/html"), ("corten", "action"), ("prefer", "corten-draws=whole")];
    let (status, _, body) = words_call(&router, "POST", "/gone-plain", &whole).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_IMPLEMENTED, "Not Implemented"));
    let router = App::new(words_forms::router()).error_page(test_error_page, ()).layout_read(Three).router();
    let (status, _, body) = words_call(&router, "POST", "/note-plain?do=gone", &whole).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, "Not Found"));
    let (status, _, body) = words_call(&router, "POST", "/note?do=gone", &whole).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("<h1>Not found</h1>"), "the route beside it draws the error page: {body}");
}

#[cfg(feature = "json")]
#[tokio::test]
async fn a_route_without_allowed_origins_takes_the_planned_read_in_an_api_that_names_one() {
    let app = || App::new(Routes::new()).dev(false).api(|api| words_api::api(api.allow_origin("https://near.example")));
    let native = app().build_router(true);
    let req = |uri| Request::builder().uri(uri).header("host", "localhost").body(Body::empty()).unwrap();
    let own = native.clone().oneshot(req("/api/own")).await.unwrap();
    assert!(own.body().read_fields().is_some(), "without the API's origins its read is planned");
    let near = native.oneshot(req("/api/near")).await.unwrap();
    assert!(near.body().read_fields().is_none(), "the route beside it keeps the origins and the stage future");
}

// Guarantee 5: middleware may read what the deadline guards, and no word removes it.

#[derive(Clone, Copy)]
struct WordsStep;

impl crate::Middleware for WordsStep {
    async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
        next.run(req).await
    }
}

#[test]
#[should_panic(expected = "says without(deadline), and its requests go through middleware")]
fn a_route_without_the_deadline_under_the_app_s_middleware_does_not_start() {
    let _ = App::new(Routes::new()).middleware(WordsStep).api(words_api::api).router();
}

#[test]
#[should_panic(expected = "says without(deadline), and its requests go through middleware")]
fn a_route_without_the_deadline_under_its_api_s_middleware_does_not_start() {
    let _ = App::new(Routes::new()).api(|api| words_api::api(api.middleware(WordsStep))).router();
}

#[test]
fn a_route_without_other_words_under_middleware_starts() {
    let _ = App::new(Routes::new())
        .middleware(WordsStep)
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(words_long)).__without(4)))
        .router();
}

/// An API whose first middleware runs in its stages' own future (`Steps::around`).
#[crate::routes(api = SteppedApi)]
mod stepped_api {
    #[route("/api")]
    pub struct SteppedApi;

    #[route("/api/long", get = words_long)]
    pub struct Long;

    #[route("/api/uncoded", get = words_long, without(compression))]
    pub struct Uncoded;

    #[route("/api/slow", get = words_slow)]
    pub struct Slow;

    #[route("/api/boom", get = words_boom)]
    pub struct Boom;
}

/// Those stages keep the API's deadline, the panic catch and the words its routes name.
#[tokio::test]
async fn an_api_s_middleware_leaves_its_deadline_its_panics_and_its_words() {
    let router = App::new(Routes::new())
        .api(|api| stepped_api::api(api.middleware(WordsStep)).deadline(std::time::Duration::from_millis(50)))
        .router();
    let (status, _, _) = words_call(&router, "GET", "/api/slow", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "past the API's deadline");
    let (status, _, body) = words_call(&router, "GET", "/api/boom", &[]).await;
    assert_eq!((status, body.as_str()), (StatusCode::INTERNAL_SERVER_ERROR, r#"{"title":"Internal Server Error","status":500}"#));
    let offer = [("accept-encoding", "gzip, br")];
    let (status, headers, body) = words_call(&router, "GET", "/api/uncoded", &offer).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 2048));
    assert!(!headers.contains_key("content-encoding"), "{headers:?}");
    let (_, headers, _) = words_call(&router, "GET", "/api/long", &offer).await;
    assert_eq!(headers.contains_key("content-encoding"), cfg!(feature = "compress-rust"), "{headers:?}");
}

// Guarantee 9: the limits an unstaged route has.

#[test]
#[should_panic(expected = "says without(allowed_origins) in an API that allows no other origin")]
fn a_route_without_allowed_origins_in_an_api_that_names_none_does_not_start() {
    let _ = App::new(Routes::new()).api(words_api::api).router();
}

/// `Methods::__without` is public for the macro, which never names a word outside its scope; one
/// built by hand that does is refused when the app starts, not served with an empty slot.
#[test]
#[should_panic(
    expected = "names a word its scope does not have: error_pages or same_origin in an API, or allowed_origins outside one"
)]
fn a_word_named_by_hand_outside_its_scope_does_not_start() {
    let methods = crate::Methods::reads(get(|| async { "ok" })).__without(8);
    let _ = App::new(Routes::from(Table::new().route("/hand", methods.0))).router();
}

/// So no API's write, planned or not, goes without the check.
#[test]
#[should_panic(
    expected = "names a word its scope does not have: error_pages or same_origin in an API, or allowed_origins outside one"
)]
fn the_same_origin_word_named_by_hand_in_an_api_does_not_start() {
    let posts = crate::Methods::writes(crate::router::post(|| async { "ok" })).__without(16);
    let _ = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<ApiPost>(posts)).router();
}

/// A bit that is no word's is refused where the route is made.
#[test]
#[should_panic(expected = "names a stage that has no word")]
fn a_word_that_does_not_exist_is_refused() {
    let _: crate::Methods = crate::Methods::reads(get(|| async { "ok" })).__without(1 << 7);
}

/// A startup refusal quotes a route's words as its author wrote them.
#[test]
fn a_routes_words_are_written_as_the_route_says_them() {
    use crate::stage::Words;
    for (word, name) in [
        (Words::DEADLINE, "deadline"),
        (Words::ERROR_PAGES, "error_pages"),
        (Words::COMPRESSION, "compression"),
        (Words::ALLOWED_ORIGINS, "allowed_origins"),
        (Words::SAME_ORIGIN, "same_origin"),
    ] {
        assert_eq!(Words::of(word).written(), format!("without({name})"));
    }
    let all = Words::DEADLINE | Words::ERROR_PAGES | Words::COMPRESSION | Words::ALLOWED_ORIGINS | Words::SAME_ORIGIN;
    assert_eq!(Words::of(all).written(), "without(deadline, error_pages, compression, allowed_origins, same_origin)");
    assert_eq!(Words::of(Words::UNCHECKED_ORIGIN).written(), "unchecked_origin");
}

#[crate::routes(area = WordsShop)]
mod words_shop {
    #[route("/shop")]
    pub struct WordsShop;

    #[route("/shop/cart", get = words_text, without(compression))]
    pub struct Cart;
}

#[crate::routes]
mod words_again {
    #[route("/shop/cart", post = words_text)]
    pub struct Cart;
}

#[test]
#[should_panic(expected = "says without(compression) and its path is routed again in another module")]
fn a_named_path_routed_again_elsewhere_is_refused_at_startup() {
    let _ = App::new(words_again::router()).area(words_shop::area).router();
}

#[crate::routes]
mod words_outside {
    #[route("/shop/plain", get = words_text, without(compression))]
    pub struct Plain;
}

#[test]
#[should_panic(
    expected = "says without(compression) and is declared in the app's routes, but its path is under the module of \"/shop\""
)]
fn a_named_route_declared_outside_its_area_is_refused_at_startup() {
    let _ = App::new(words_outside::router()).area(words_shop::area).router();
}

#[crate::routes]
mod words_slug {
    #[route("/{slug}/plain", get = words_at, without(compression))]
    pub struct Slug<'a> {
        pub slug: &'a str,
    }
}

#[test]
#[should_panic(expected = "says without(compression) and can answer under \"/shop\"")]
fn a_named_route_that_reaches_another_prefix_is_refused_at_startup() {
    let _ = App::new(words_slug::router()).area(words_shop::area).router();
}

#[crate::routes]
mod words_health {
    #[route("/health/{check}", get = words_at, without(compression))]
    pub struct Check<'a> {
        pub check: &'a str,
    }
}

#[test]
#[should_panic(expected = "says without(compression) and can answer at \"/health/")]
fn a_named_route_at_corten_s_own_paths_is_refused_at_startup() {
    let _ = App::new(words_health::router()).router();
}

// The tables (docs/router-layers.md, Readers and Answers).

/// Whether a reader implements each word's trait, by an inherent `const` that its bound selects
/// over a trait's fallback for a concrete type.
trait Keeps {
    const WITHOUT_DEADLINE: bool = false;
    const WITHOUT_ERROR_PAGES: bool = false;
    const WITHOUT_SAME_ORIGIN: bool = false;
    const UNCHECKED_ORIGIN: bool = false;
    const STANDALONE: bool = false;
}

struct Deadline<T: ?Sized>(std::marker::PhantomData<T>);
#[allow(dead_code)]
impl<T: ?Sized + WithoutDeadline> Deadline<T> {
    const WITHOUT_DEADLINE: bool = true;
}
impl<T: ?Sized> Keeps for Deadline<T> {}

struct Pages<T: ?Sized>(std::marker::PhantomData<T>);
#[allow(dead_code)]
impl<T: ?Sized + WithoutErrorPages> Pages<T> {
    const WITHOUT_ERROR_PAGES: bool = true;
}
impl<T: ?Sized> Keeps for Pages<T> {}

struct Site<T: ?Sized>(std::marker::PhantomData<T>);
#[allow(dead_code)]
impl<T: ?Sized + WithoutSameOrigin> Site<T> {
    const WITHOUT_SAME_ORIGIN: bool = true;
}
impl<T: ?Sized> Keeps for Site<T> {}

struct Unchecked<T: ?Sized>(std::marker::PhantomData<T>);
#[allow(dead_code)]
impl<T: ?Sized + UncheckedOrigin> Unchecked<T> {
    const UNCHECKED_ORIGIN: bool = true;
}
impl<T: ?Sized> Keeps for Unchecked<T> {}

struct Lone<T: ?Sized>(std::marker::PhantomData<T>);
#[allow(dead_code)]
impl<T: ?Sized + Standalone> Lone<T> {
    const STANDALONE: bool = true;
}
impl<T: ?Sized> Keeps for Lone<T> {}

/// `(WithoutDeadline, WithoutErrorPages, WithoutSameOrigin, UncheckedOrigin, Standalone)` for a
/// reader.
type Row = (bool, bool, bool, bool, bool);

/// A reader's [`Row`].
macro_rules! row {
    ($ty:ty) => {
        (
            Deadline::<$ty>::WITHOUT_DEADLINE,
            Pages::<$ty>::WITHOUT_ERROR_PAGES,
            Site::<$ty>::WITHOUT_SAME_ORIGIN,
            Unchecked::<$ty>::UNCHECKED_ORIGIN,
            Lone::<$ty>::STANDALONE,
        )
    };
}

/// The crate's own impls of `trait_name` for a type, by the type's last path segment without its
/// arguments (`&'static str` as written), outside tests and doc comments.
fn impls_of(trait_names: &[&str]) -> std::collections::BTreeSet<String> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    walk(&path, out);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut found = std::collections::BTreeSet::new();
    for file in files {
        for line in std::fs::read_to_string(&file).unwrap().lines() {
            let line = line.trim_start();
            if !line.starts_with("impl") {
                continue;
            }
            let Some((head, ty)) = line.rsplit_once(" for ") else { continue };
            // The trait is what follows the impl's own generics (`impl<O: Answer> Future for ..`
            // implements `Future`), its last path segment without its arguments.
            let mut rest = head.trim_start_matches("impl");
            if rest.starts_with('<') {
                let (mut depth, mut previous) = (0, ' ');
                for (at, c) in rest.char_indices() {
                    match c {
                        '<' => depth += 1,
                        '>' if previous != '-' => depth -= 1,
                        _ => (),
                    }
                    previous = c;
                    if depth == 0 {
                        rest = &rest[at + 1..];
                        break;
                    }
                }
            }
            let implemented = rest.trim().split('<').next().unwrap().rsplit("::").next().unwrap().trim();
            if !trait_names.contains(&implemented) {
                continue;
            }
            let ty = ty.trim_end_matches('{').trim();
            let ty = ty.strip_suffix(" where").unwrap_or(ty);
            let name = if ty.starts_with('&') {
                ty.to_string()
            } else {
                ty.split('<').next().unwrap().rsplit("::").next().unwrap().to_string()
            };
            found.insert(name);
        }
    }
    found
}

#[test]
fn every_reader_has_its_row_and_its_row_is_what_it_implements() {
    // (reader, a route without the deadline may take it, one without the error page may, one
    // without the same-origin check may, one that leaves that check to the server behind it may, a
    // `standalone` module may).
    #[cfg_attr(not(feature = "feed"), allow(unused_mut))]
    let mut rows: Vec<(&str, Row)> = vec![
        ("Params", row!(crate::Params<ApiItem<'static>>)),
        ("State", row!(crate::extract::State<()>)),
        ("Method", row!(http::Method)),
        ("Uri", row!(http::Uri)),
        ("Version", row!(http::Version)),
        ("Signal", row!(crate::Signal)),
        ("Bytes", row!(bytes::Bytes)),
        ("String", row!(String)),
        ("Body", row!(crate::http::Body)),
        ("Form", row!(crate::Form<()>)),
        ("Upload", row!(crate::Upload<()>)),
        ("HeaderMap", row!(http::HeaderMap)),
        ("Request", row!(crate::handler::Request)),
        ("RelayRequest", row!(crate::RelayRequest)),
        ("Caller", row!(crate::Caller<Viewer>)),
        ("ConnectionInfo", row!(crate::ConnectionInfo<u8>)),
        ("ClientIp", row!(crate::ClientIp)),
        ("ClientZone", row!(crate::ClientZone)),
        ("Nonce", row!(crate::security::Nonce)),
        ("Req", row!(crate::Req)),
        ("Upgrade", row!(crate::upgrade::Upgrade)),
        ("LiveSince", row!(crate::LiveSince)),
        // `Option<T>` and `Result<T, _>` keep what `T` keeps.
        ("Option", row!(Option<http::Method>)),
        ("Result", row!(Result<crate::Signal, std::convert::Infallible>)),
        // A reader of the head is a reader of the whole request too (`FromRequest` for every
        // `FromRequestParts`), and its row is its own.
        ("T", (true, true, true, false, false)),
    ];
    #[cfg(feature = "json")]
    rows.extend([("Json", row!(crate::Json<()>)), ("Violations", row!(crate::security::Violations))]);
    #[cfg(feature = "feed")]
    rows.push(("Since", row!(corten_feed::Since)));
    // But for the closed list of what a relay's handler takes, which has the readers alone.
    assert_eq!(row!(Option<crate::Signal>), (false, true, true, false, true));
    assert_eq!(row!(Option<crate::Req>), row!(crate::Req));
    assert_eq!(row!(Result<http::Uri, std::convert::Infallible>), (true, true, true, false, true));
    assert_eq!(row!(Option<crate::Caller<Viewer>>), row!(crate::Caller<Viewer>));
    let expected: Vec<(&str, Row)> = vec![
        ("Params", (true, true, true, true, true)),
        ("State", (true, true, true, true, true)),
        ("Method", (true, true, true, true, true)),
        ("Uri", (true, true, true, true, true)),
        ("Version", (true, true, true, true, true)),
        ("Signal", (false, true, true, true, true)),
        ("Bytes", (false, true, true, false, true)),
        ("String", (false, true, true, false, true)),
        ("Body", (false, true, true, false, true)),
        ("Form", (false, true, true, false, true)),
        ("Upload", (false, true, true, false, true)),
        ("HeaderMap", (true, true, false, false, true)),
        ("Request", (false, false, false, false, true)),
        ("RelayRequest", (false, false, false, true, false)),
        ("Caller", (true, false, false, false, true)),
        ("ConnectionInfo", (true, true, false, false, true)),
        ("ClientIp", (false, true, false, false, true)),
        ("ClientZone", (false, true, false, false, false)),
        ("Nonce", (false, true, true, false, false)),
        ("Req", (false, false, true, false, false)),
        ("Upgrade", (false, false, false, false, true)),
        ("LiveSince", (false, false, false, false, false)),
        ("Option", (true, true, true, false, true)),
        ("Result", (false, true, true, false, true)),
        ("T", (true, true, true, false, false)),
        ("Json", (false, true, true, false, true)),
        ("Violations", (false, true, true, false, false)),
        ("Since", (false, false, false, false, false)),
    ];
    for (reader, row) in &rows {
        let (_, want) = expected.iter().find(|(name, _)| name == reader).expect("every row is in the table");
        assert_eq!(
            row, want,
            "{reader}: (without deadline, without error pages, without the same-origin check, unchecked_origin, served alone)"
        );
    }
    // Of Corten's readers of the head, those an error page's request keeps the visitor's address for:
    // they read it, or have the app's code read the head (`Filled`). Add a new reader of the head here.
    macro_rules! address {
        ($trait:ident: $($ty:ty),*) => { [$(<$ty as crate::extract::$trait<()>>::__FILLED.1),*] };
    }
    let item = address!(FromRequestParts: crate::Params<ApiItem<'static>>, crate::extract::State<()>);
    let plain = address!(FromRequestParts: http::Method, http::Uri, http::Version, crate::Signal, http::HeaderMap,
        crate::ConnectionInfo<u8>, Option<crate::ClientZone>, crate::security::Nonce, crate::Req, crate::upgrade::Upgrade,
        crate::LiveSince);
    assert!(!item.contains(&true) && !plain.contains(&true), "{item:?} {plain:?}");
    let reads = address!(FromRequestParts: crate::ClientIp, Option<crate::ClientIp>, crate::Caller<Viewer>,
        Option<crate::Caller<Viewer>>, Result<crate::ClientIp, crate::response::Response>);
    assert!(!reads.contains(&false), "{reads:?}");
    let mut found = impls_of(&["FromRequest", "FromRequestParts", "OptionalFromRequestParts"]);
    // The one reader that implements none of them: only a handler that answers a `Relay` takes it.
    assert!(found.insert("RelayRequest".to_string()));
    let listed: std::collections::BTreeSet<String> = expected.iter().map(|(name, _)| name.to_string()).collect();
    assert_eq!(found, listed, "a reader added without a row in docs/router-layers.md (Readers), or a row without its reader");
}

#[test]
fn every_answer_has_its_row_and_keeps_what_its_row_says() {
    use crate::Answer;
    type Page = crate::HtmlResponse;
    /// Whether an answer keeps the stages, and whether a `standalone` module's handler may answer it.
    macro_rules! kept {
        ($ty:ty) => {
            (<$ty as Answer>::KEEPS_STAGES, <$ty as Answer>::STANDALONE.0)
        };
    }
    let mut rows: Vec<(&str, (bool, bool))> = vec![
        ("&'static str", kept!(&'static str)),
        ("String", kept!(String)),
        ("StatusCode", kept!(StatusCode)),
        ("Media", kept!(crate::Media)),
        ("File", kept!(crate::seo::File)),
        ("HtmlResponse", kept!(Page)),
        ("PageOr", kept!(crate::PageOr<crate::Media>)),
        ("LiveResponse", kept!(crate::LiveResponse)),
        ("Relay", kept!(crate::Relay)),
        ("Switch", kept!(crate::upgrade::Switch)),
        ("SwitchOr", kept!(crate::upgrade::SwitchOr<&'static str>)),
        // The wrappers keep what they wrap.
        ("NoStore", kept!(crate::NoStore<&'static str>)),
        ("Result", kept!(crate::Result<Page>)),
    ];
    const {
        assert!(<crate::Result<Page> as Answer>::KEEPS_STAGES && !<crate::Result<String> as Answer>::KEEPS_STAGES);
        assert!(<crate::NoStore<Page> as Answer>::KEEPS_STAGES);
        assert!(<crate::Public<String> as Answer>::KEEPS_STAGES == <String as Answer>::KEEPS_STAGES);
        assert!(<crate::Public<crate::HtmlResult> as Answer>::KEEPS_STAGES);
        // A switch is served alone, and so is one beside an answer that is: not one beside a page or a relay.
        assert!(<crate::Result<crate::upgrade::Switch> as Answer>::STANDALONE.0);
        assert!(<crate::NoStore<crate::upgrade::SwitchOr<String>> as Answer>::STANDALONE.0);
        assert!(!<crate::upgrade::SwitchOr<Page> as Answer>::STANDALONE.0);
        assert!(!<crate::Result<crate::upgrade::SwitchOr<crate::Relay>> as Answer>::STANDALONE.0);
    }
    #[cfg(feature = "json")]
    {
        rows.extend([
            ("Json", kept!(crate::Json<u8>)),
            ("JsonResponse", kept!(crate::JsonResponse)),
            ("Public", kept!(crate::Public<crate::Json<u8>>)),
        ]);
        const { assert!(!<crate::JsonResult<u8> as Answer>::KEEPS_STAGES) };
    }
    #[cfg(not(feature = "json"))]
    rows.push(("Public", kept!(crate::Public<String>)));
    #[cfg(feature = "feed")]
    rows.push(("FeedResponse", kept!(corten_feed::FeedResponse<u8>)));
    let expected = [
        ("&'static str", (false, true)),
        ("String", (false, true)),
        ("StatusCode", (false, true)),
        ("Media", (false, true)),
        ("File", (false, true)),
        ("Json", (false, true)),
        ("JsonResponse", (false, true)),
        ("HtmlResponse", (true, false)),
        ("PageOr", (true, false)),
        ("LiveResponse", (true, false)),
        ("FeedResponse", (true, false)),
        ("Relay", (true, false)),
        ("Switch", (true, true)),
        ("SwitchOr", (true, true)),
        ("NoStore", (false, true)),
        ("Result", (true, false)),
        ("Public", (false, true)),
    ];
    for (answer, keeps) in &rows {
        let (_, want) = expected.iter().find(|(name, _)| name == answer).expect("every row is in the table");
        assert_eq!(keeps, want, "{answer}: (keeps the stages, served alone)");
    }
    let found = impls_of(&["Answer"]);
    let listed: std::collections::BTreeSet<String> = expected.iter().map(|(name, _)| name.to_string()).collect();
    assert_eq!(found, listed, "an answer added without a row in docs/router-layers.md (Answers), or a row without its answer");
}

/// A page without compression codes nothing, but a browser that offers a coding still asks for the
/// tag it revalidates with: the page keeps its `ETag`, and its `304` names no coding in `Vary`.
#[tokio::test]
async fn a_page_without_compression_keeps_its_tag_and_its_304_names_no_coding() {
    let router = words_app();
    let offer = ("accept-encoding", "gzip, br");
    let (status, headers, body) = words_call(&router, "GET", "/long-plain", &[offer]).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 2048));
    assert!(!headers.contains_key("content-encoding"), "{headers:?}");
    let tag = headers.get("etag").unwrap_or_else(|| panic!("the page keeps its tag: {headers:?}")).to_str().unwrap().to_owned();
    let (status, headers, _) = words_call(&router, "GET", "/long-plain", &[offer, ("if-none-match", &tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED, "{headers:?}");
    let vary = headers.get_all("vary").iter().map(|v| v.to_str().unwrap().to_ascii_lowercase()).collect::<Vec<_>>();
    assert!(!vary.iter().any(|v| v.contains("accept-encoding")), "{vary:?}");
}

/// `without(error_pages)` takes the app's page and nothing else: a JSON route's failure is the same
/// problem JSON with the page or without it.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_json_route_without_the_error_page_keeps_its_json_failure() {
    let router = words_app();
    let html = [("accept", "text/html")];
    let kept = words_call(&router, "GET", "/figure", &html).await;
    let plain = words_call(&router, "GET", "/figure-plain", &html).await;
    assert_eq!(plain.0, StatusCode::NOT_FOUND);
    assert_eq!(plain.1["content-type"], "application/problem+json", "{:?}", plain.1);
    assert_eq!((plain.0, plain.1["content-type"].clone(), plain.2), (kept.0, kept.1["content-type"].clone(), kept.2));
}

/// A JSON route's failure is the same JSON whatever the request asked for, so its `Vary` names
/// neither the mode header nor `Accept`, as a data client's failure from a page route does (#3532).
#[cfg(feature = "json")]
#[tokio::test]
async fn a_json_routes_failure_varies_on_neither_mode_nor_accept() {
    let router = words_app();
    for accept in ["application/json", "text/html"] {
        let (status, headers, _) = words_call(&router, "GET", "/figure", &[("accept", accept)]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{accept}");
        assert_eq!(headers["content-type"], "application/problem+json", "{accept}");
        let vary = headers.get_all("vary").iter().map(|v| v.to_str().unwrap()).collect::<Vec<_>>().join(", ");
        assert!(!vary.contains("corten") && !vary.split(", ").any(|name| name == "accept"), "{accept}: {vary}");
    }
}

/// A request for data (`Accept: application/json`) is answered a failure in problem JSON with the
/// page or without it, as a JSON route is: the word takes the page, which such a request is never
/// drawn, and nothing else.
#[tokio::test]
async fn a_request_for_data_gets_the_same_json_failure_without_the_error_page() {
    let router = words_app();
    let data = [("accept", "application/json")];
    let kept = words_call(&router, "GET", "/gone", &data).await;
    let plain = words_call(&router, "GET", "/gone-plain", &data).await;
    assert_eq!(plain.0, StatusCode::NOT_FOUND);
    assert!(plain.1["content-type"].to_str().unwrap().contains("json"), "{:?}: {}", plain.1, plain.2);
    assert_eq!((plain.0, plain.1["content-type"].clone(), plain.2), (kept.0, kept.1["content-type"].clone(), kept.2));
}

/// On a route without the error page, a data client's Problem Details and the failure as made
/// that any other client gets in its place were chosen by the mode header and `Accept`, so each
/// names them in `Vary` once (#3532): a handler's `Error`, a panic and the router's `501` for a
/// method no route has. A failure every client gets alike, a JSON route's, names neither.
#[tokio::test]
async fn a_failure_without_the_error_page_varies_where_a_data_client_gets_json() {
    let router = words_app();
    let names = |headers: &http::HeaderMap, name: &str| {
        headers
            .get_all("vary")
            .iter()
            .flat_map(|line| line.to_str().unwrap().split(','))
            .filter(|each| each.trim() == name)
            .count()
    };
    let mut cases = vec![("GET", "/gone-plain", 404), ("GET", "/boom-plain", 500), ("POST", "/gone-plain", 501)];
    if cfg!(feature = "json") {
        cases.push(("GET", "/figure-plain", 404));
    }
    for (method, path, status) in cases {
        for accept in ["application/json", "text/html", "*/*"] {
            let at = format!("{method} {path} {accept}");
            let (got, headers, body) = words_call(&router, method, path, &[("accept", accept)]).await;
            assert_eq!(got.as_u16(), status, "{at}: {body}");
            let ty = headers["content-type"].to_str().unwrap();
            let json_route = path == "/figure-plain";
            let problem = accept == "application/json" || json_route;
            assert_eq!(ty == "application/problem+json", problem, "{at}: {headers:?}");
            assert!(problem || ty.starts_with("text/plain"), "{at}: {headers:?}");
            let once = usize::from(!json_route);
            assert_eq!((names(&headers, "corten"), names(&headers, "accept")), (once, once), "{at}: {headers:?}");
        }
    }
    for accept in ["application/json", "text/html"] {
        let at = format!("GET /held-html {accept}");
        let (status, headers, body) = words_call(&router, "GET", "/held-html", &[("accept", accept)]).await;
        assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, "<p>opaque failure</p>"), "{at}");
        assert_eq!((names(&headers, "corten"), names(&headers, "accept")), (0, 0), "{at}: {headers:?}");
    }
}

/// A failure Corten makes with no body, here the router's `501` for a method no route has, says its
/// status in plain text without the page, as an `Error` does, rather than going out empty.
#[tokio::test]
async fn a_method_no_route_has_says_its_status_without_the_error_page() {
    let router = words_app();
    let html = [("accept", "text/html")];
    let (status, headers, body) = words_call(&router, "POST", "/gone-plain", &html).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_IMPLEMENTED, "Not Implemented"));
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/plain"), "{headers:?}");
    let (status, _, body) = words_call(&router, "POST", "/gone", &html).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert!(body.contains("<html"), "the route beside it draws the error page: {body}");
}

/// A cross-site write refused before the handler is refused as made on a route without the error
/// page, as its other failures are, not drawn in the app's page.
#[tokio::test]
async fn a_cross_site_write_to_a_route_without_the_error_page_is_refused_as_made() {
    let router = words_app();
    let cross = [
        ("accept", "text/html"),
        ("origin", "https://elsewhere.example"),
        ("sec-fetch-site", "cross-site"),
        ("content-type", "application/x-www-form-urlencoded"),
    ];
    let (status, headers, body) = words_call(&router, "POST", "/gone-plain", &cross).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        headers["content-type"].to_str().unwrap().starts_with("text/plain") && !body.contains("<html"),
        "{headers:?}: {body}"
    );
    let (status, _, body) = words_call(&router, "POST", "/gone", &cross).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains("<html"), "the route beside it draws the error page: {body}");
}

// Writes and bodies on a named stack (docs/router-layers.md, step 6). Apart from `words_app`, whose
// tests ask for a method no route has.

/// An API whose writes name each word, beside one that names none.
#[crate::routes(api = WritesApi)]
mod words_writes {
    #[route("/api")]
    pub struct WritesApi;

    #[route("/api/kept", post = words_echo, put = words_long_write)]
    pub struct Kept;

    #[route("/api/uncoded", post = words_echo, put = words_long_write, without(compression))]
    pub struct Uncoded;

    #[route("/api/own", post = words_echo, put = words_long_write, without(allowed_origins))]
    pub struct Own;

    #[route("/api/both", post = words_echo, without(compression, allowed_origins))]
    pub struct Both;

    /// A write that reads no body, which may go without the deadline.
    #[route("/api/unbounded", post = words_slow_write, without(deadline))]
    pub struct Unbounded;

    #[route("/api/least", post = words_write, without(deadline, compression, allowed_origins))]
    pub struct Least;

    #[route("/api/any", any = words_write, without(allowed_origins))]
    pub struct Any;

    #[route("/api/options", options = words_write, without(allowed_origins))]
    pub struct Options;
}

/// The app's own writes, one with a named post.
#[crate::routes]
mod words_forms {
    #[route("/note", get = words_text, post = words_echo, post(gone) = words_gone)]
    pub struct Note;

    #[route("/note-plain", get = words_text, post = words_echo, post(gone) = words_gone, without(error_pages))]
    pub struct NotePlain;

    #[route("/note-least", post = words_write, without(deadline, error_pages, compression))]
    pub struct NoteLeast;
}

std::thread_local! {
    /// The writes whose handler ran on this thread.
    static WORDS_WRITTEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

async fn words_echo(body: String) -> String {
    WORDS_WRITTEN.set(WORDS_WRITTEN.get() + 1);
    body
}

async fn words_long_write(body: bytes::Bytes) -> String {
    WORDS_WRITTEN.set(WORDS_WRITTEN.get() + 1);
    "x".repeat(2048 + body.len())
}

async fn words_write() -> &'static str {
    WORDS_WRITTEN.set(WORDS_WRITTEN.get() + 1);
    "ok"
}

/// Answers after the scope's deadline.
async fn words_slow_write() -> &'static str {
    WORDS_WRITTEN.set(WORDS_WRITTEN.get() + 1);
    words_slow().await
}

/// The writes, whose bodies end at 16 bytes and whose deadline is 50 ms.
pub(super) fn words_write_app() -> App {
    App::new(words_forms::router())
        .dev(false)
        .error_page(test_error_page, ())
        .policy(crate::security::Policy::new().hsts())
        .deadline(std::time::Duration::from_millis(50))
        .body_limit(16)
        .api(|api| words_writes::api(api.allow_origin("https://near.example")))
}

async fn words_send(
    router: &Router,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (StatusCode, http::HeaderMap, String) {
    let mut req = Request::builder().method(method).uri(uri).header("host", "localhost");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let (parts, body) = router.clone().oneshot(req.body(Body::from(body.to_owned())).unwrap()).await.unwrap().into_parts();
    (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
}

/// No other word touches the same-origin check: whatever stages a write names, one from another
/// site's page never runs, and its refusal carries every line of its scope's that a route naming
/// none sends.
#[tokio::test]
async fn a_cross_site_write_to_a_named_stack_is_refused_with_its_scope_s_full_lines() {
    let router = words_write_app().router();
    let same = [("sec-fetch-site", "same-origin")];
    let sites: &[&[(&str, &str)]] = &[
        &[("origin", "https://elsewhere.example"), ("sec-fetch-site", "cross-site")],
        &[("sec-fetch-site", "cross-site"), ("cookie", "session=1")],
        &[("origin", "null")],
    ];
    let api: &[&str] = &[
        "content-security-policy",
        "x-content-type-options",
        "cross-origin-opener-policy",
        "strict-transport-security",
        "cache-control",
    ];
    let app: &[&str] = &[
        "content-security-policy",
        "x-content-type-options",
        "cross-origin-opener-policy",
        "strict-transport-security",
        "cache-control",
        "referrer-policy",
        "x-frame-options",
    ];
    // What a refusal's `Vary` names, sorted.
    let varies = |headers: &mut http::HeaderMap| {
        let mut names: Vec<String> = headers
            .get_all("vary")
            .iter()
            .flat_map(|line| line.to_str().unwrap().split(',').map(|name| name.trim().to_lowercase()))
            .collect();
        names.sort();
        headers.remove("vary");
        names
    };
    // Each with the names its words take out of `Vary`.
    for (kept, named, body, lines, gone) in [
        ("/api/kept", "/api/uncoded", "note", api, &["accept-encoding"][..]),
        ("/api/kept", "/api/own", "note", api, &[]),
        ("/api/kept", "/api/both", "note", api, &["accept-encoding"]),
        ("/api/kept", "/api/unbounded", "", api, &[]),
        ("/api/kept", "/api/least", "", api, &["accept-encoding"]),
        ("/note", "/note-plain", "note", app, &[]),
        ("/note", "/note-plain?do=gone", "", app, &[]),
        ("/note", "/note-least", "", app, &["accept-encoding"]),
    ] {
        for site in sites {
            let at = format!("{named} from {site:?}");
            let ran = WORDS_WRITTEN.get();
            // A client that asks for no page, so an app's route is refused in plain text with the
            // error page or without it.
            let (status, mut headers, answer) = words_send(&router, "POST", named, site, body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{at}: {answer}");
            let (_, mut full, expected) = words_send(&router, "POST", kept, site, body).await;
            let (vary, mut full_vary) = (varies(&mut headers), varies(&mut full));
            // A build that codes nothing names no coding.
            #[cfg(feature = "compress-rust")]
            for name in gone {
                assert!(full_vary.iter().any(|each| each == name), "{at}: {kept} names no {name} to take out");
            }
            full_vary.retain(|name| !gone.contains(&name.as_str()));
            assert_eq!(vary, full_vary, "{at}: what Vary names");
            assert_eq!((&headers, &answer), (&full, &expected), "{at}: the lines a route naming no word sends");
            for line in lines {
                assert!(headers.contains_key(*line), "{at}: {line} in {headers:?}");
            }
            assert!(headers["cache-control"].to_str().unwrap().starts_with("private"), "{at}: {headers:?}");
            assert_eq!(WORDS_WRITTEN.get(), ran, "{at}: the handler ran");
        }
        if !named.contains("?do=") {
            let ran = WORDS_WRITTEN.get();
            let (status, _, answer) = words_send(&router, "POST", named, &same, body).await;
            assert_eq!((status, WORDS_WRITTEN.get() - ran), (StatusCode::OK, 1), "{named}: the app's own page's write: {answer}");
        }
    }
}

/// An API's allowed origins widen the same-origin check, so on a write `without(allowed_origins)`
/// is the narrower check: the app's own pages, and clients that are no browser.
#[tokio::test]
async fn a_write_without_allowed_origins_is_refused_from_one() {
    let router = words_write_app().router();
    let near = [("origin", "https://near.example"), ("sec-fetch-site", "cross-site")];
    for (method, path) in [("POST", "/api/own"), ("PUT", "/api/own"), ("POST", "/api/both"), ("POST", "/api/least")] {
        let ran = WORDS_WRITTEN.get();
        let (status, headers, _) = words_send(&router, method, path, &near, "").await;
        assert_eq!((status, WORDS_WRITTEN.get() - ran), (StatusCode::FORBIDDEN, 0), "{method} {path}");
        assert!(!headers.contains_key("access-control-allow-origin"), "{method} {path}: {headers:?}");
        let (status, _, _) = words_send(&router, method, path, &[], "").await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: a client that is no browser");
    }
    for path in ["/api/kept", "/api/uncoded"] {
        let (status, headers, body) = words_send(&router, "POST", path, &near, "note").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "note"), "{path} keeps the API's origins");
        assert_eq!(headers["access-control-allow-origin"], "https://near.example", "{path}");
    }
}

/// Each handler of a route goes without what the route names, whatever its method.
#[tokio::test]
async fn every_write_of_a_route_goes_without_the_stages_it_names() {
    let router = words_write_app().router();
    #[cfg(feature = "compress-rust")]
    {
        let offer = [("accept-encoding", "gzip, br")];
        let (status, headers, body) = words_send(&router, "PUT", "/api/uncoded", &offer, "").await;
        assert_eq!((status, body.len()), (StatusCode::OK, 2048));
        assert!(!headers.contains_key("content-encoding"), "{headers:?}");
        assert_eq!(headers["vary"], "origin", "its API's origins alone: {headers:?}");
        let (_, headers, _) = words_send(&router, "PUT", "/api/kept", &offer, "").await;
        assert!(headers.contains_key("content-encoding"), "the route beside it is coded: {headers:?}");
    }
    let (status, _, body) = words_send(&router, "POST", "/api/unbounded", &[], "").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "late"), "no deadline ends it");
    let html = [("accept", "text/html")];
    let (status, _, body) = words_send(&router, "POST", "/note-plain?do=gone", &html, "").await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, "Not Found"), "a named post's failure as made");
    let (status, _, body) = words_send(&router, "POST", "/note?do=gone", &html, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("<html"), "the route beside it draws the error page: {body}");
}

/// A body on a named stack ends at its scope's limit, and is refused as the route's failures go.
#[tokio::test]
async fn a_body_on_a_named_stack_ends_at_its_scope_s_limit() {
    let router = words_write_app().router();
    let html = [("accept", "text/html")];
    let (whole, over) = ("0123456789abcdef", "0123456789abcdefg");
    for (path, kind) in [
        ("/api/kept", "application/problem+json"),
        ("/api/uncoded", "application/problem+json"),
        ("/api/own", "application/problem+json"),
        ("/api/both", "application/problem+json"),
        ("/note", "text/html; charset=utf-8"),
        ("/note-plain", "text/plain; charset=utf-8"),
    ] {
        let (status, _, body) = words_send(&router, "POST", path, &html, whole).await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, whole), "{path}");
        let ran = WORDS_WRITTEN.get();
        let (status, headers, _) = words_send(&router, "POST", path, &html, over).await;
        assert_eq!((status, WORDS_WRITTEN.get() - ran), (StatusCode::PAYLOAD_TOO_LARGE, 0), "{path}");
        assert_eq!(headers["content-type"], kind, "{path}: {headers:?}");
    }
}

/// A body that stops arriving on a named stack is the client's `408` at the scope's deadline, over
/// a socket: the stage that ends the read is one no route with a body reader can go without.
#[tokio::test(start_paused = true)]
async fn a_body_that_stops_arriving_on_a_named_stack_ends_at_its_deadline() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (addr, stop, server) = super::security::on_the_wire(words_write_app()).await;
    for path in ["/api/kept", "/api/uncoded", "/api/own", "/api/both", "/note", "/note-plain"] {
        for (lines, sent) in [("content-length: 2\r\n", "h"), ("transfer-encoding: chunked\r\n", "")] {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let began = tokio::time::Instant::now();
            let request = format!("POST {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n{lines}\r\n{sent}");
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut read = Vec::new();
            // Of the paused clock, so a body nothing ends fails here and does not hang.
            let closed = tokio::time::timeout(std::time::Duration::from_secs(600), stream.read_to_end(&mut read)).await;
            closed.expect("a deadline ends the read").expect("the answer, then the connection closed");
            let got = String::from_utf8_lossy(&read);
            assert!(got.starts_with("HTTP/1.1 408"), "{path} with {lines:?}: {got}");
            assert_eq!(began.elapsed(), std::time::Duration::from_millis(50), "{path} with {lines:?}: at the deadline");
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Answers for everyone the app keeps, with writes at their paths.
#[crate::routes]
mod words_kept {
    #[route("/listing", get = words_listing, post = words_save, without(compression))]
    pub struct Listing;

    #[route("/figures", get = words_figures, post = words_save, without(deadline, error_pages, compression))]
    pub struct Figures;
}

async fn words_listing(req: Req) -> crate::Public<HtmlResult> {
    let text = "kept ".repeat(400);
    crate::Public::new(std::time::Duration::from_secs(60), req.test_page_for("Listing", html! { <p>{text}</p> }))
}

async fn words_figures() -> crate::Public<String> {
    crate::Public::new(std::time::Duration::from_secs(60), "42 ".repeat(800))
}

/// A write that waits for as long as its client does where it is told to.
async fn words_save(headers: http::HeaderMap) -> StatusCode {
    if headers.contains_key("x-wait") {
        std::future::pending::<()>().await;
    }
    StatusCode::NO_CONTENT
}

/// A write on a named stack is counted as any route's: it drops the answer kept at its path when
/// it is answered, and when it is dropped before that. One the floor refuses is not counted.
#[tokio::test]
async fn a_write_on_a_named_stack_drops_what_is_kept_at_its_path_answered_or_dropped() {
    let router = App::new(words_kept::router()).router();
    let same = [("sec-fetch-site", "same-origin")];
    for path in ["/listing", "/figures"] {
        let kept = |why: &'static str| {
            let router = router.clone();
            async move {
                let (status, headers, _) = words_send(&router, "GET", path, &[], "").await;
                assert_eq!(status, StatusCode::OK, "{path}, {why}");
                headers.contains_key("age")
            }
        };
        assert!(!kept("the first").await && kept("the second").await, "{path}: the answer is kept");
        let (status, _, _) = words_send(&router, "POST", path, &[("sec-fetch-site", "cross-site")], "").await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(kept("after a refused write").await, "{path}: another site's write drops nothing");
        let (status, _, _) = words_send(&router, "POST", path, &same, "").await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(!kept("after a write").await, "{path}: an answered write drops it");
        assert!(kept("made again").await, "{path}");
        {
            let waiting = [("sec-fetch-site", "same-origin"), ("x-wait", "1")];
            let mut write = std::pin::pin!(words_send(&router, "POST", path, &waiting, ""));
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            assert!(std::future::Future::poll(write.as_mut(), &mut cx).is_pending(), "{path}: the write waits in its handler");
        }
        assert!(!kept("after a dropped write").await, "{path}: a write dropped before its answer drops it");
    }
}

/// A named write takes the planned write where the same route naming nothing would, and one
/// without the API's origins where that route could not (the plan has none to add to its answer).
#[tokio::test(flavor = "current_thread")]
async fn a_named_write_takes_the_planned_write() {
    let native = words_write_app().build_router(true);
    for (path, planned) in [
        ("/api/own", 1),
        ("/api/both", 1),
        // The API names an origin, so a route that reads it has no plan.
        ("/api/kept", 0),
        ("/api/uncoded", 0),
    ] {
        let plans = crate::app::PLANNED_WRITE_RUNS.get();
        let (status, _, body) = words_send(&native, "POST", path, &[("accept-encoding", "gzip")], "note").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "note"), "{path}");
        assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, planned, "{path}: planned");
    }
}

/// Posts another site's form sends (`without(same_origin)`), each beside one that keeps the check.
#[crate::routes]
mod words_returns {
    #[route("/return", post = words_returned, without(same_origin))]
    pub struct Return;

    #[route("/return-kept", post = words_returned)]
    pub struct ReturnKept;

    #[route("/return-fails", post = words_return_fails, without(same_origin))]
    pub struct ReturnFails;

    #[route("/return-fails-kept", post = words_return_fails)]
    pub struct ReturnFailsKept;

    #[route("/return-draws", post = words_return_draws, without(same_origin))]
    pub struct ReturnDraws;

    #[route("/return-draws-kept", post = words_return_draws)]
    pub struct ReturnDrawsKept;

    #[route("/return-sets", post = words_return_sets, without(same_origin))]
    pub struct ReturnSets;

    #[route("/return-sets-kept", post = words_return_sets)]
    pub struct ReturnSetsKept;
}

/// Every word that goes with it, in an app of its own: no deadline, so no body and no middleware.
#[crate::routes]
mod words_returns_least {
    #[route("/return-least", post = words_write, without(deadline, error_pages, compression, same_origin))]
    pub struct ReturnLeast;
}

/// A route for each tenant's provider, with text of its own before the parameter and without.
#[crate::routes]
mod words_returns_tenant {
    #[route("/sso/{tenant}/acs", post = words_acs, without(same_origin))]
    pub struct Acs {
        pub tenant: String,
    }
}

#[crate::routes]
mod words_returns_bare_tenant {
    #[route("/{tenant}/saml/acs", post = words_bare_acs, without(same_origin))]
    pub struct Acs {
        pub tenant: String,
    }
}

async fn words_acs(crate::Params(at): crate::Params<words_returns_tenant::Acs>) -> String {
    at.tenant
}

async fn words_bare_acs(crate::Params(at): crate::Params<words_returns_bare_tenant::Acs>) -> String {
    at.tenant
}

/// The `viewer` cookie and `Authorization` as an extractor of the app's own reads them, though the
/// app says of it that it reads neither.
struct Seen(String);

impl<S: Sync> crate::extract::FromRequestParts<S> for Seen {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Self::Rejection> {
        Ok(Seen(words_who(&parts.headers)))
    }
}

impl WithoutSameOrigin for Seen {}

/// Who the head's lines say is asking.
fn words_who(headers: &http::HeaderMap) -> String {
    let cookies = headers.get_all("cookie").iter().count();
    let viewer = crate::security::cookie::get(headers, "viewer").unwrap_or("no one");
    format!("{viewer} by {cookies} cookie lines, {}", if headers.contains_key("authorization") { "a credential" } else { "none" })
}

/// What a middleware provided of who is asking ([`crate::Signal::provide`]).
#[derive(Clone)]
struct Provided(String);

struct Providing;

impl crate::Middleware for Providing {
    async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
        let who = words_who(req.headers());
        req.extensions().get::<crate::Signal>().expect("the request's signal").provide(Provided(who));
        next.run(req).await
    }
}

/// Checks nothing, and says who it could have acted for.
async fn words_returned(req: Req, Seen(seen): Seen, body: String) -> String {
    WORDS_WRITTEN.set(WORDS_WRITTEN.get() + 1);
    let Provided(provided) = req.provided::<Provided>().expect("the middleware ran");
    format!("{body}: {seen}; {provided}")
}

async fn words_return_fails(_: Req) -> Result<&'static str, crate::Error> {
    Err(crate::Error::new("a signature that does not match").with_status(StatusCode::FORBIDDEN))
}

/// A layout's read of who is asking, on the page the post draws.
struct WordsAsking;

impl crate::LayoutRead for WordsAsking {
    type Value = String;

    fn start(&self, parts: &http::request::Parts) -> Option<impl std::future::Future<Output = String> + Send + 'static> {
        let who = words_who(&parts.headers);
        Some(async move { who })
    }

    fn view(who: &String) -> impl Render + '_ {
        html! { <b>{who}</b> }
    }
}

async fn words_return_draws(req: Req) -> HtmlResult {
    let mut errors = crate::Errors::new();
    errors.add_form("a signature that does not match");
    let page = || async {
        req.page(html! {
            <html>
                <head>
                    <title>"Refused"</title>
                    <Corten />
                </head>
                <body>
                    <header>{crate::later::<WordsAsking>()}</header>
                    <main>"Refused"</main>
                </body>
            </html>
        })
    };
    req.invalid(&errors, html! { <p id={MsgId}>"refused"</p> }, page).await
}

/// Sets the cookie `a` to the body, or removes it for an empty one.
async fn words_return_sets(req: Req, body: String) -> HtmlResult {
    use crate::security::cookie::SetCookie;
    let cookie = if body.is_empty() { SetCookie::remove("a") } else { SetCookie::new("a", &body) };
    Ok(req.redirect(&words_returns::ReturnSets)?.with_cookie(cookie))
}

fn words_returns_app() -> App<Providing> {
    App::new(words_returns::router())
        .dev(false)
        .error_page(test_error_page, ())
        .policy(crate::security::Policy::new().hsts().host("localhost"))
        .body_limit(16)
        .layout_read(WordsAsking)
        .middleware(Providing)
}

/// As a browser sends a form another site's page posts, by what it says of the site.
const WORDS_SITES: &[&[(&str, &str)]] = &[
    &[("origin", "https://elsewhere.example"), ("sec-fetch-site", "cross-site"), ("sec-fetch-mode", "navigate")],
    // From a page that names no referrer, and from a browser that sends no fetch metadata.
    &[("origin", "null"), ("sec-fetch-site", "cross-site")],
    &[("origin", "https://elsewhere.example")],
    &[("origin", "null")],
];

/// `without(same_origin)` lets a form on any site post to its route, and no other route's.
#[tokio::test]
async fn a_post_from_any_site_reaches_the_route_that_says_so_and_no_other() {
    let router = App::new(words_returns::router()).dev(false).middleware(Providing).router();
    for site in WORDS_SITES {
        for (path, status) in [("/return", StatusCode::OK), ("/return-kept", StatusCode::FORBIDDEN)] {
            let ran = WORDS_WRITTEN.get();
            let (got, headers, body) = words_send(&router, "POST", path, site, "note").await;
            assert_eq!(got, status, "{path} from {site:?}: {body}");
            assert_eq!(WORDS_WRITTEN.get() - ran, usize::from(status == StatusCode::OK), "{path} from {site:?}: the handler");
            assert!(!headers.contains_key("access-control-allow-origin"), "{path}: a post let in is not read out: {headers:?}");
        }
    }
    let router = App::new(words_returns_least::router()).dev(false).router();
    let (status, _, body) = words_send(&router, "POST", "/return-least", WORDS_SITES[0], "").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "ok"), "beside every other word");
}

/// Bodies read into a type on routes that say `without(..)`, another site's form's among them.
#[cfg(feature = "json")]
#[crate::routes]
mod words_nested {
    #[route("/nested-json", post = words_nested_json, without(same_origin))]
    pub struct Json;

    #[route("/nested-form", post = words_nested_form, without(same_origin, compression))]
    pub struct Form;

    #[route("/nested-named", get = words_text, post(save) = words_nested_form, without(error_pages))]
    pub struct Named;
}

/// Two types to an array, which ends: without the bound a deep one reads.
#[cfg(feature = "json")]
#[derive(crate::FromJson)]
struct WordsTree(#[allow(dead_code)] Option<Vec<WordsTree>>);

#[cfg(feature = "json")]
#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct WordsNested {
    at: Option<In31<u32>>,
    past: Option<In32<u32>>,
}

#[cfg(feature = "json")]
async fn words_nested_json(_: crate::Json<WordsTree>) -> &'static str {
    "read"
}

#[cfg(feature = "json")]
async fn words_nested_form(_: crate::Form<WordsNested>) -> &'static str {
    "read"
}

/// A word empties its own stage alone: what a body is read through stays bounded.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_route_that_goes_without_a_stage_still_bounds_how_deep_its_body_nests() {
    let router = App::new(words_nested::router()).dev(false).router();
    let arrays = |n: usize| "[".repeat(n) + &"]".repeat(n);
    let (json, form) = (("content-type", "application/json"), ("content-type", "application/x-www-form-urlencoded"));
    let own: &[(&str, &str)] = &[("origin", "https://localhost"), ("sec-fetch-site", "same-origin")];
    for (path, site, kind, body, status, says) in [
        ("/nested-json", WORDS_SITES[0], json, arrays(64), StatusCode::OK, "read"),
        ("/nested-json", WORDS_SITES[0], json, arrays(65), StatusCode::BAD_REQUEST, "a value nests at most 128 types deep"),
        ("/nested-form", WORDS_SITES[0], form, "at=1".to_owned(), StatusCode::OK, "read"),
        ("/nested-form", WORDS_SITES[0], form, "past=1".to_owned(), StatusCode::UNPROCESSABLE_ENTITY, "types deep"),
        ("/nested-named?do=save", own, form, "at=1".to_owned(), StatusCode::OK, "read"),
        ("/nested-named?do=save", own, form, "past=1".to_owned(), StatusCode::UNPROCESSABLE_ENTITY, "types deep"),
    ] {
        let headers = [site, &[kind]].concat();
        let (got, _, text) = words_send(&router, "POST", path, &headers, &body).await;
        assert_eq!(got, status, "{path}: {text}");
        assert!(text.contains(says), "{path}: {text}");
    }
}

/// Nothing on such a route finds who is asking, whatever the browser sent and whichever site the
/// form was on: not an extractor of the app's own, a middleware or what it provides, a layout's
/// read, nor the error page's `Caller`. The route beside it finds each.
#[tokio::test]
async fn a_post_any_site_may_send_is_no_one_s() {
    let router = words_returns_app().router();
    let who = [("cookie", "viewer=ann"), ("cookie", "more=1"), ("authorization", "Basic YTpi")];
    let own: &[(&str, &str)] = &[("origin", "https://localhost"), ("sec-fetch-site", "same-origin")];
    let no_one = "no one by 0 cookie lines, none";
    for site in WORDS_SITES.iter().copied().chain([own, &[]]) {
        let headers = [site, &who].concat();
        let (status, _, body) = words_send(&router, "POST", "/return", &headers, "note").await;
        assert_eq!((status, body), (StatusCode::OK, format!("note: {no_one}; {no_one}")), "{site:?}");
        let html = [&headers[..], &[("accept", "text/html")]].concat();
        let (status, _, body) = words_send(&router, "POST", "/return-fails", &html, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(body.contains("<html") && !body.contains("Signed in as"), "{site:?}: the error page: {body}");
        let (_, _, body) = words_send(&router, "POST", "/return-draws", &html, "").await;
        assert!(body.contains(&format!("<b>{no_one}</b>")), "{site:?}: the layout's read: {body}");
    }
    let headers = [own, &who].concat();
    let (status, _, body) = words_send(&router, "POST", "/return-kept", &headers, "note").await;
    let ann = "ann by 2 cookie lines, a credential";
    assert_eq!((status, body), (StatusCode::OK, format!("note: {ann}; {ann}")), "the route that keeps the check");
    let html = [&headers[..], &[("accept", "text/html")]].concat();
    let (_, _, body) = words_send(&router, "POST", "/return-fails-kept", &html, "").await;
    assert!(body.contains("Signed in as ann"), "{body}");
    let (_, _, body) = words_send(&router, "POST", "/return-draws-kept", &html, "").await;
    assert!(body.contains(&format!("<b>{ann}</b>")), "{body}");
}

/// The runtime is told of a changed cookie by what the request sent, which such a route does not
/// see: one its answer sets counts as changed, whatever it was, and one it removes is not seen.
#[tokio::test]
async fn a_post_any_site_may_send_counts_each_cookie_it_sets_as_changed() {
    let router = words_returns_app().router();
    let form = [("sec-fetch-site", "same-origin"), ("corten", "action"), ("cookie", "a=1")];
    for (path, body, says) in [
        ("/return-sets", "1", Some("changed")),
        ("/return-sets", "", None),
        ("/return-sets-kept", "1", None),
        ("/return-sets-kept", "", Some("changed")),
    ] {
        let (_, headers, _) = words_send(&router, "POST", path, &form, body).await;
        assert!(headers.contains_key("set-cookie"), "{path} {body:?}: {headers:?}");
        let said = headers.get("corten-cookies").map(|said| said.to_str().unwrap());
        assert_eq!(said, says, "{path} {body:?}: {headers:?}");
    }
}

/// The word takes the one check from the one method: the host check, the body limit and every line
/// of the answer stay, another site's request of any other method is refused, and a method the
/// route has no handler for is its `405`.
#[tokio::test]
async fn a_post_any_site_may_send_keeps_every_other_check() {
    let router = words_returns_app().router();
    let far = WORDS_SITES[0];
    for method in ["PUT", "DELETE", "PATCH"] {
        let (status, _, _) = words_send(&router, method, "/return", far, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} from another site");
    }
    let (status, headers, _) = words_send(&router, "GET", "/return", far, "").await;
    assert_eq!((status, &headers["allow"]), (StatusCode::METHOD_NOT_ALLOWED, &http::HeaderValue::from_static("POST")));
    let (status, _, _) = words_send(&router, "POST", "/return", far, "0123456789abcdefg").await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let rebound = Request::post("/return").header("host", "rebound.example").body(Body::empty()).unwrap();
    assert_eq!(router.clone().oneshot(rebound).await.unwrap().status(), StatusCode::MISDIRECTED_REQUEST);
    let same = [("sec-fetch-site", "same-origin")];
    let (_, crossed, _) = words_send(&router, "POST", "/return", far, "note").await;
    let (_, kept, _) = words_send(&router, "POST", "/return-kept", &same, "note").await;
    let but_length = |mut headers: http::HeaderMap| {
        headers.remove("content-length");
        headers
    };
    assert_eq!(but_length(crossed), but_length(kept), "the lines a route naming no word sends");
}

/// A provider's route for each tenant starts beside an area when its first segment is text.
#[tokio::test]
async fn a_post_any_site_may_send_can_name_its_tenant_after_a_segment_of_text() {
    let router = App::new(words_returns_tenant::router()).dev(false).area(words_shop::area).router();
    let (status, _, body) = words_send(&router, "POST", "/sso/acme/acs", WORDS_SITES[0], "").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "acme"));
}

/// With the tenant first it starts in no app, one with neither an area nor an API among them: it
/// could answer under Corten's own `/corten/`.
#[test]
#[should_panic(expected = "says without(same_origin) and can answer at \"/corten\"")]
fn a_post_any_site_may_send_does_not_start_with_its_tenant_first() {
    let _ = App::new(words_returns_bare_tenant::router()).router();
}

/// The macro gives the word to one `post` alone, and so does the method it writes, called by hand.
#[test]
#[should_panic(expected = "says without(same_origin), which lets a form on any site post to it, so post is its only handler")]
fn the_same_origin_word_named_by_hand_on_a_read_does_not_start() {
    let _: crate::Methods = crate::Methods::reads(get(|| async { "ok" })).__without(16);
}

/// Handlers and types named as the code the macro writes might name its own: the check and the
/// registration of a route mean the app's handler by them.
mod words_named {
    use super::*;

    /// A state that would serve as a handler too, one that reads the body.
    type Taker = fn(String) -> std::future::Ready<String>;

    #[crate::routes(state = Taker)]
    mod plain {
        #[route("/state", post = state, without(deadline, error_pages))]
        pub struct AtState;

        #[route("/routes", get = routes)]
        pub struct AtRoutes;
    }

    #[crate::routes(api = NamedApi, state = Taker)]
    mod api {
        #[route("/api")]
        pub struct NamedApi;

        #[route("/api/state", post = state, without(deadline))]
        pub struct AtState;

        #[route("/api/routes", get = routes)]
        pub struct AtRoutes;

        #[route("/api/own", post = __P::HANDLER, without(deadline))]
        pub struct AtOwn;
    }

    /// A state, an area and a handler whose types have one letter.
    #[crate::routes(area = S, state = P)]
    mod letters {
        #[route("/s", get = P::answer)]
        pub struct S;
    }

    mod inside {
        #[derive(crate::Route)]
        #[route("/s/inside")]
        pub struct Inside;
    }

    /// An area inside that one, whose prefix the module brings in, and a state of the type `__P`.
    #[crate::routes(area = Inside, state = __P)]
    mod nested {
        use super::inside::Inside;

        #[route("/s/inside/typed", get = __P::answer)]
        pub struct Typed;
    }

    /// An API whose prefix has the name a state's type parameter might have.
    #[crate::routes(api = __S, state = P)]
    mod stated {
        #[route("/stated")]
        pub struct __S;

        #[route("/stated/answer", get = P::answer)]
        pub struct Answer;
    }

    /// A type named as a generic parameter around the registration would be.
    #[derive(Clone)]
    #[allow(non_camel_case_types)]
    struct __P;

    impl __P {
        const HANDLER: fn(http::HeaderMap) -> std::future::Ready<&'static str> = |_| std::future::ready("its own");

        async fn answer(crate::extract::State(_): crate::extract::State<__P>) -> &'static str {
            "__P::answer"
        }
    }

    /// What every type has by the name of `__P`'s handler, a generic parameter too: it reads the body.
    trait Takes {
        const HANDLER: Taker = |body| std::future::ready(format!("every type's read {body}"));
    }

    impl<T> Takes for T {}

    #[derive(Clone)]
    struct P;

    impl P {
        async fn answer(crate::extract::State(_): crate::extract::State<P>) -> &'static str {
            "P::answer"
        }
    }

    async fn state(_: http::HeaderMap) -> &'static str {
        "the function"
    }

    async fn routes() -> &'static str {
        "the routes"
    }

    #[tokio::test]
    async fn a_handler_is_the_one_its_route_names_and_no_name_of_the_macros() {
        let taker: Taker = |body| std::future::ready(format!("the state read {body}"));
        let router = App::new(plain::router(taker))
            .area(|area| letters::area(area, P))
            .area(|area| nested::area(area, __P))
            .api(|api| api::api(api, taker))
            .api(|api| stated::api(api, P))
            .router();
        // `Takes` is one a handler could be taken from.
        assert_eq!(<P as Takes>::HANDLER("a body".into()).await, "every type's read a body");
        for (method, path, answer) in [
            ("POST", "/state", "the function"),
            ("POST", "/api/state", "the function"),
            ("GET", "/routes", "the routes"),
            ("GET", "/api/routes", "the routes"),
            ("POST", "/api/own", "its own"),
            ("GET", "/s", "P::answer"),
            ("GET", "/s/inside/typed", "__P::answer"),
            ("GET", "/stated/answer", "P::answer"),
        ] {
            let (status, _, body) = words_send(&router, method, path, &[], if method == "POST" { "a body" } else { "" }).await;
            assert_eq!((status, body.as_str()), (StatusCode::OK, answer), "{method} {path}");
        }
    }
}
