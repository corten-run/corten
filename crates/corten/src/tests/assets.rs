use super::security::policy_url;
use super::url::leading_url;
use super::*;

#[tokio::test]
async fn runtime_is_served_at_a_versioned_immutable_url() {
    assert!(runtime_path().starts_with(&format!("/corten/{}/", runtime_version())));
    let res = app(routes(), None).oneshot(Request::get(runtime_path()).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["cache-control"], "public, max-age=31536000, immutable");
}

#[tokio::test]
async fn the_pwa_links_its_manifest_and_corten_answers_offline() {
    let pwa = crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A").theme_color("#123"));
    let router = App::new(Routes::from(routes())).pwa(pwa).router();
    let (_, _, body) = call(router.clone(), "GET", None).await;
    assert!(body.contains(r##"<link rel="manifest" href="/manifest.webmanifest"><meta name="theme-color" content="#123">"##));
    assert!(body.contains(r#"<meta name="corten-sw" content="/service-worker.js">"#));
    let (status, headers, body) = call_with(router.clone(), "GET", "/offline", None, None).await;
    assert_eq!((status, &headers["x-robots-tag"]), (StatusCode::OK, &"noindex".parse().unwrap()));
    assert!(body.contains("Check your connection"), "{body}");
    let (status, _, _) = call_with(router.clone(), "GET", "/manifest.webmanifest", None, None).await;
    assert_eq!(status, StatusCode::OK);
    // The worker runs under the pages' CSP, Trusted Types included, so its imports go through a
    // policy of its own.
    let (status, headers, _) = call_with(router, "GET", "/service-worker.js", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let csp = headers["content-security-policy"].to_str().unwrap();
    assert!(csp.ends_with("; require-trusted-types-for 'script'; trusted-types corten"), "{csp}");
}
crate::assets::embed!(struct SvgIconStatic = "src/assets/favicon-svg");

#[crate::routes]
mod favicon_url {
    #[route("/favicon.ico", get = own_icon)]
    pub struct OwnIcon;
}

#[crate::routes(api = RootApi)]
mod root_api {
    #[route("/")]
    pub struct RootApi;

    #[route("/v1/ping", get = root_ping)]
    pub struct RootPing;
}

async fn root_ping() -> &'static str {
    "pong"
}

#[crate::routes(api = IconApiRoot)]
mod icon_api {
    #[route("/")]
    pub struct IconApiRoot;

    #[route("/favicon.ico", get = own_icon)]
    pub struct ApiIcon;
}

async fn own_icon() -> &'static str {
    "the app's own"
}

/// `/favicon.ico`, which browsers ask for on their own, is the static directory's icon at a fixed
/// path: its `favicon.ico` when it has one, else its `favicon.svg`, each as its type with a
/// day's cache and its ETag, and a 304 for a cache that has it. No page is drawn (#1056).
#[tokio::test]
async fn the_favicon_path_is_the_static_directory_s_icon() {
    let ico = App::new(policy_url::router()).assets(IconStatic).router();
    let svg = App::new(policy_url::router()).assets(SvgIconStatic).router();
    for (router, kind, bytes) in [
        (ico, "image/x-icon", &include_bytes!("../assets/favicon-ico/favicon.ico")[..]),
        (svg, "image/svg+xml", &include_bytes!("../assets/favicon-svg/favicon.svg")[..]),
    ] {
        let res = router.clone().oneshot(Request::get("/favicon.ico").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{kind}");
        assert_eq!(res.headers()[header::CONTENT_TYPE], kind);
        assert_eq!(res.headers()[header::CACHE_CONTROL], "public, max-age=86400", "{kind}");
        let etag = res.headers()[header::ETAG].clone();
        assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], bytes, "{kind}");
        // Compared weakly: the tag as sent, marked weak by a proxy, in a list, or `*`.
        let tag = etag.to_str().unwrap();
        let strong = tag.strip_prefix("W/").unwrap_or(tag);
        let weak = format!("W/{strong}");
        let listed = format!(r#""other", {}"#, etag.to_str().unwrap());
        for tag in [tag, strong, &weak, &listed, "*"] {
            let again = Request::get("/favicon.ico").header(header::IF_NONE_MATCH, tag).body(Body::empty()).unwrap();
            assert_eq!(router.clone().oneshot(again).await.unwrap().status(), StatusCode::NOT_MODIFIED, "{kind}: {tag}");
        }
        let head = router.oneshot(Request::head("/favicon.ico").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(
            (head.status(), &head.headers()[header::CONTENT_TYPE]),
            (StatusCode::OK, &kind.parse::<header::HeaderValue>().unwrap())
        );
        assert!(head.into_body().collect().await.unwrap().to_bytes().is_empty(), "{kind}: HEAD has no body");
    }
}

/// Through the app, a range of a static file's versioned URL is the bytes asked for and a range
/// past its end is a bare 416 naming the file's length, not the app's error page, whatever the
/// client accepts; the favicon's URL, which may name other bytes after a deploy, is sent whole
/// (#1133).
#[tokio::test]
async fn a_range_through_the_app_is_answered_as_the_file_server_answers_it() {
    let router = App::new(policy_url::router()).assets(RefusedStatic).error_page(asset_error_page, ()).router();
    let bytes = &include_bytes!("../assets/fixture/style.css")[..];
    // The stylesheet's versioned URL, from the error page its layout draws.
    let refused = Request::post("/")
        .header("origin", "https://evil.example")
        .header("sec-fetch-site", "cross-site")
        .header("accept", "text/html")
        .body(Body::empty())
        .unwrap();
    let page = router.clone().oneshot(refused).await.unwrap().into_body().collect().await.unwrap().to_bytes();
    let page = String::from_utf8(page.to_vec()).unwrap();
    let href = page.split(r#"<link rel="stylesheet" href=""#).nth(1).and_then(|rest| rest.split('"').next()).unwrap();
    let ranged = |url: &str, range: &'static str| {
        let req = Request::get(url).header(header::RANGE, range).header(header::ACCEPT, "text/html");
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let part = ranged(href, "bytes=2-3").await.unwrap();
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.headers()[header::CONTENT_RANGE], format!("bytes 2-3/{}", bytes.len()));
    assert_eq!(&part.into_body().collect().await.unwrap().to_bytes()[..], &bytes[2..4]);
    let past = ranged(href, "bytes=100-").await.unwrap();
    assert_eq!(past.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(past.headers()[header::CONTENT_RANGE], format!("bytes */{}", bytes.len()));
    assert!(past.into_body().collect().await.unwrap().to_bytes().is_empty(), "no error page");
    let icon = App::new(policy_url::router()).assets(IconStatic).router();
    let req = Request::get("/favicon.ico").header(header::RANGE, "bytes=2-3").body(Body::empty()).unwrap();
    let whole = icon.oneshot(req).await.unwrap();
    assert_eq!(whole.status(), StatusCode::OK, "the favicon's URL is sent whole");
    let icon_bytes = &include_bytes!("../assets/favicon-ico/favicon.ico")[..];
    assert_eq!(whole.into_body().collect().await.unwrap().to_bytes().len(), icon_bytes.len());
}

#[tokio::test]
async fn a_rebuilt_static_refusal_does_not_draw_the_error_page() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ERROR_PAGES: AtomicUsize = AtomicUsize::new(0);

    async fn count_error(failure: Failure, req: Req) -> HtmlResult {
        ERROR_PAGES.fetch_add(1, Ordering::Relaxed);
        asset_error_page(failure, req).await
    }

    struct Rebuild;
    impl crate::Middleware for Rebuild {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let (mut parts, body) = next.run(req).await.into_parts();
            parts.extensions.clear();
            Response::from_parts(parts, body)
        }
    }

    let css = App::new(policy_url::router()).assets(RefusedStatic).middleware(Rebuild).error_page(count_error, ()).router();
    let icon = App::new(policy_url::router()).assets(IconStatic).middleware(Rebuild).error_page(count_error, ()).router();
    for (app, path) in [(css, "/assets/000000000000/style.css"), (icon, "/favicon.ico")] {
        let request = || Request::get(path).header(header::ACCEPT, "text/html");
        let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        let tag = whole.headers()[header::ETAG].clone();
        let req = request().header(header::IF_MATCH, "\"earlier-file\"").body(Body::empty()).unwrap();
        let refused = app.oneshot(req).await.unwrap();
        assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(refused.headers()[header::ETAG], tag);
        assert_eq!(refused.headers()[header::CACHE_CONTROL], "private, no-store");
        assert!(refused.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
    assert_eq!(ERROR_PAGES.load(Ordering::Relaxed), 0);
}

#[cfg(feature = "compress")]
struct Captions;

#[cfg(feature = "compress")]
impl crate::assets::Embed for Captions {
    const DIR: &'static str = "";
    const OWNER: &'static str = "tests::assets::Captions";
    const FILES: &'static [(&'static str, &'static [u8])] = &[("captions.vtt", &[b'x'; 2048])];
}

#[cfg(feature = "compress")]
const CAPTIONS_URL: &str = "/assets/000000000000/captions.vtt";

#[cfg(feature = "compress")]
#[tokio::test]
async fn a_matching_static_range_agrees_with_the_late_app_path() {
    const BYTES: [u8; 2048] = {
        let mut bytes = [0; 2048];
        let mut i = 0;
        while i < bytes.len() {
            bytes[i] = (i % 251) as u8;
            i += 1;
        }
        bytes
    };
    const RANGE: &str = "bytes=157-1180";
    struct Pattern;
    impl crate::assets::Embed for Pattern {
        const DIR: &'static str = "";
        const OWNER: &'static str = "tests::assets::Pattern";
        const FILES: &'static [(&'static str, &'static [u8])] = &[("captions.vtt", &BYTES)];
    }

    struct Pass;
    impl crate::Middleware for Pass {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let identity_range = !req.headers().contains_key(header::ACCEPT_ENCODING)
                && req.headers().get(header::RANGE).is_some_and(|range| range == RANGE);
            let response = next.run(req).await;
            if identity_range {
                assert_eq!(response.status(), StatusCode::OK);
                assert!(!response.headers().contains_key(header::CONTENT_RANGE));
            }
            response
        }
    }

    let plain = App::new(policy_url::router()).assets(Pattern).router();
    let staged = App::new(policy_url::router()).assets(Pattern).middleware(Pass).router();
    let whole = plain.clone().oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let tag = &whole.headers()[header::ETAG];
    for (offer, range, status) in [
        (None, RANGE, StatusCode::PARTIAL_CONTENT),
        (Some("identity"), RANGE, StatusCode::PARTIAL_CONTENT),
        (Some("zstd;q=0"), RANGE, StatusCode::PARTIAL_CONTENT),
        (Some("zstd"), RANGE, StatusCode::PRECONDITION_FAILED),
        (None, "bytes=4096-", StatusCode::RANGE_NOT_SATISFIABLE),
    ] {
        let request = || {
            let mut req = Request::get(CAPTIONS_URL).header(header::IF_MATCH, tag).header(header::RANGE, range);
            if let Some(offer) = offer {
                req = req.header(header::ACCEPT_ENCODING, offer);
            }
            req.body(Body::empty()).unwrap()
        };
        let early = plain.clone().oneshot(request()).await.unwrap();
        let late = staged.clone().oneshot(request()).await.unwrap();
        assert_eq!((early.status(), late.status()), (status, status), "{offer:?}/{range}");
        for name in [header::ETAG, header::CACHE_CONTROL, header::CONTENT_RANGE, header::CONTENT_ENCODING, header::VARY] {
            assert!(early.headers().get_all(&name).iter().eq(late.headers().get_all(&name).iter()), "{offer:?}/{range}: {name}");
        }
        let bytes: &[u8] = if status == StatusCode::PARTIAL_CONTENT {
            for headers in [early.headers(), late.headers()] {
                assert_eq!(headers[header::CONTENT_RANGE], "bytes 157-1180/2048");
                assert_eq!(headers[header::CONTENT_TYPE], "text/vtt; charset=utf-8");
                assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
                assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
            }
            &BYTES[157..1181]
        } else {
            &[]
        };
        let early = early.into_body().collect().await.unwrap().to_bytes();
        let late = late.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&early[..], bytes);
        assert_eq!(&late[..], bytes);
    }
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn a_matching_static_range_has_its_headers_and_bytes_on_the_connection() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use tokio::time::{timeout, Duration};

    const WAIT: Duration = Duration::from_secs(5);
    struct Pass;
    impl crate::Middleware for Pass {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            next.run(req).await
        }
    }

    async fn ask(addr: std::net::SocketAddr, fields: &str) -> (String, Vec<u8>) {
        timeout(WAIT, async {
            let mut client = TcpStream::connect(addr).await.unwrap();
            let request = format!("GET {CAPTIONS_URL} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n{fields}\r\n");
            client.write_all(request.as_bytes()).await.unwrap();
            let mut answer = Vec::new();
            client.read_to_end(&mut answer).await.unwrap();
            let end = answer.windows(4).position(|window| window == b"\r\n\r\n").unwrap();
            (String::from_utf8(answer[..end].to_vec()).unwrap(), answer[end + 4..].to_vec())
        })
        .await
        .expect("asset response ends")
    }

    fn field<'a>(head: &'a str, name: &str) -> Option<&'a str> {
        head.split("\r\n")
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| value.trim_ascii()))
    }

    for (own, middleware) in [(false, false), (false, true), (true, false), (true, true)] {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let app = App::new(policy_url::router()).assets(Captions).own_http1(own);
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let stop = async {
                let _ = stopped.await;
            };
            if middleware {
                crate::app::run(listeners, crate::app::plain, app.middleware(Pass), stop).await
            } else {
                crate::app::run(listeners, crate::app::plain, app, stop).await
            }
        });

        let (whole, _) = ask(addr, "").await;
        assert!(whole.starts_with("HTTP/1.1 200 "));
        let tag = field(&whole, "etag").unwrap();
        let (range, body) = ask(addr, &format!("if-match: {tag}\r\nrange: bytes=157-1180\r\n")).await;
        assert!(range.starts_with("HTTP/1.1 206 "));
        assert_eq!(field(&range, "content-range"), Some("bytes 157-1180/2048"));
        assert_eq!(field(&range, "content-length"), Some("1024"));
        assert_eq!(field(&range, "content-encoding"), None);
        assert_eq!(field(&range, "content-type"), Some("text/vtt; charset=utf-8"));
        assert_eq!(field(&range, "cache-control"), Some("no-cache"));
        assert_eq!(field(&range, "x-content-type-options"), Some("nosniff"));
        assert_eq!(field(&range, "vary"), Some("accept-encoding"));
        assert_eq!(field(&range, "etag"), Some(tag));
        assert_eq!(&body[..], &[b'x'; 1024]);

        stop.send(()).unwrap();
        timeout(WAIT, server).await.expect("shutdown ends").unwrap().unwrap();
    }
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn a_matching_static_range_still_obeys_middleware_and_other_validators() {
    struct RemoveRange;
    impl crate::Middleware for RemoveRange {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> Response {
            req.headers_mut().remove(header::RANGE);
            next.run(req).await
        }
    }

    let plain = App::new(policy_url::router()).assets(Captions).router();
    let staged = App::new(policy_url::router()).assets(Captions).middleware(RemoveRange).router();
    let whole = plain.clone().oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let tag = &whole.headers()[header::ETAG];
    let range = || Request::get(CAPTIONS_URL).header(header::IF_MATCH, tag).header(header::RANGE, "bytes=0-1023");

    let partial = plain.clone().oneshot(range().body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(partial.headers()[header::CONTENT_RANGE], "bytes 0-1023/2048");

    for (app, request, status, length) in [
        (staged, range(), StatusCode::OK, 2048),
        (plain.clone(), range().header(header::IF_NONE_MATCH, tag), StatusCode::NOT_MODIFIED, 0),
        (plain, range().header(header::IF_RANGE, "\"an-old-tag\""), StatusCode::OK, 2048),
    ] {
        let response = app.oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::ETAG], tag);
        assert!(!response.headers().contains_key(header::CONTENT_RANGE));
        assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), vec![b'x'; length]);
    }
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn a_late_static_range_does_not_slice_a_wrapped_body() {
    struct Wrap;
    impl crate::Middleware for Wrap {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let (parts, mut body) = next.run(req).await.into_parts();
            assert!(body.take_asset_match().is_none(), "the stages take the check before middleware sees the body");
            // Change how the same bytes are held, not the representation or its tag.
            let bytes = body.collect().await.unwrap().to_bytes();
            Response::from_parts(parts, Body::new(http_body_util::Full::new(bytes)))
        }
    }

    let app = App::new(policy_url::router()).assets(Captions).middleware(Wrap).router();
    let whole = app.clone().oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let tag = &whole.headers()[header::ETAG];
    let request =
        Request::get(CAPTIONS_URL).header(header::IF_MATCH, tag).header(header::RANGE, "bytes=2-4").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::ETAG], tag);
    assert!(!response.headers().contains_key(header::CONTENT_RANGE));
    assert_eq!(&response.into_body().collect().await.unwrap().to_bytes()[..], &[b'x'; 2048]);
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn late_static_refusals_cannot_be_shared() {
    let app = App::new(policy_url::router())
        .assets(Captions)
        .middleware(super::cache::CdnRecaches(Some("public, max-age=60")))
        .error_page(asset_error_page, ())
        .router();
    let ask = || Request::get(CAPTIONS_URL).header(header::ACCEPT, "text/html");
    let whole = app.clone().oneshot(ask().body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(whole.status(), StatusCode::OK);
    assert_eq!(whole.headers()["cdn-cache-control"], "public, max-age=60");
    let tag = whole.headers()[header::ETAG].clone();

    for (req, status, cache, range) in [
        (ask().header(header::IF_MATCH, "\"an-old-tag\""), StatusCode::PRECONDITION_FAILED, "private, no-store", None),
        (
            ask().header(header::IF_MATCH, &tag).header(header::RANGE, "bytes=4096-"),
            StatusCode::RANGE_NOT_SATISFIABLE,
            "private, no-cache",
            Some("bytes */2048"),
        ),
    ] {
        let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), status);
        assert_eq!(res.headers()[header::CACHE_CONTROL], cache);
        assert_eq!(res.headers().get(header::CONTENT_RANGE).map(|value| value.to_str().unwrap()), range);
        assert!(!res.headers().contains_key("cdn-cache-control"));
        assert!(res.extensions().get::<crate::cache::Unshared>().is_some());
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn if_match_uses_the_static_representation_the_app_will_send() {
    use ::http::Method;

    let app = App::new(policy_url::router()).assets(Captions).error_page(asset_error_page, ()).router();
    let ask = |method, headers: &[(http::HeaderName, &str)]| {
        let mut req = Request::builder().method(method).uri(CAPTIONS_URL);
        for (name, value) in headers {
            req = req.header(name, *value);
        }
        app.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let identity = ask(Method::GET, &[]).await.unwrap();
    assert_eq!(identity.status(), StatusCode::OK);
    let identity_tag = identity.headers()[header::ETAG].to_str().unwrap();
    let zstd = ask(Method::GET, &[(header::ACCEPT_ENCODING, "zstd")]).await.unwrap();
    assert_eq!(zstd.headers()[header::CONTENT_ENCODING], "zstd");
    let zstd_tag = zstd.headers()[header::ETAG].to_str().unwrap();
    assert_eq!(zstd_tag.strip_prefix("W/"), Some(identity_tag));

    for method in [Method::GET, Method::HEAD] {
        for tag in [identity_tag, zstd_tag] {
            let res = ask(
                method.clone(),
                &[(header::ACCEPT_ENCODING, "zstd"), (header::IF_MATCH, tag), (header::IF_NONE_MATCH, identity_tag)],
            )
            .await
            .unwrap();
            assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED, "{method} {tag}");
            assert_eq!(res.headers()[header::ETAG], zstd_tag);
            assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
            assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty(), "no file or error page");
        }
    }
    let whole = ask(Method::GET, &[(header::ACCEPT_ENCODING, "zstd"), (header::IF_MATCH, "*")]).await.unwrap();
    assert_eq!(whole.status(), StatusCode::OK);
    assert_eq!(whole.headers()[header::CONTENT_ENCODING], "zstd");
    for range in [
        [(header::RANGE, "items=0-1"), (header::IF_RANGE, identity_tag)],
        [(header::RANGE, "bytes=0-1023"), (header::IF_RANGE, "\"stale\"")],
        [(header::RANGE, "bytes=0-1023"), (header::IF_RANGE, identity_tag)],
        [(header::RANGE, "bytes=4096-"), (header::IF_RANGE, identity_tag)],
    ] {
        let headers = [(header::ACCEPT_ENCODING, "zstd"), (header::IF_MATCH, identity_tag), range[0].clone(), range[1].clone()];
        let refused = ask(Method::GET, &headers).await.unwrap();
        assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(refused.headers()[header::ETAG], zstd_tag);
    }

    let range = ask(Method::GET, &[(header::IF_MATCH, identity_tag), (header::RANGE, "bytes=0-1023")]).await.unwrap();
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    assert!(!range.headers().contains_key(header::CONTENT_ENCODING));
    assert_eq!(range.headers()[header::ETAG], identity_tag);
    assert_eq!(range.into_body().collect().await.unwrap().to_bytes().as_ref(), &[b'x'; 1024]);
    for wildcard in [false, true] {
        let mut headers = vec![(header::ACCEPT_ENCODING, "zstd"), (header::RANGE, "bytes=0-1023")];
        if wildcard {
            headers.push((header::IF_MATCH, "*"));
        }
        let part = ask(Method::GET, &headers).await.unwrap();
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 0-1023/2048");
        assert!(!part.headers().contains_key(header::CONTENT_ENCODING));
    }
    let unsatisfied = ask(Method::GET, &[(header::IF_MATCH, identity_tag), (header::RANGE, "bytes=4096-")]).await.unwrap();
    assert_eq!(unsatisfied.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(unsatisfied.headers()[header::CONTENT_RANGE], "bytes */2048");
    assert!(unsatisfied.into_body().collect().await.unwrap().to_bytes().is_empty());
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn a_wildcard_revalidation_uses_the_selected_files_tag() {
    let app = App::new(Routes::new()).assets(Captions).router();
    let request = || Request::get(CAPTIONS_URL).header(header::ACCEPT_ENCODING, "zstd");
    let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(whole.headers()[header::CONTENT_ENCODING], "zstd");
    let tag = &whole.headers()[header::ETAG];
    let revalidate = request().header(header::IF_MATCH, "*").header(header::IF_NONE_MATCH, tag).body(Body::empty()).unwrap();
    let res = app.oneshot(revalidate).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(&res.headers()[header::ETAG], tag);
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn if_match_respects_the_assets_actual_coding_after_middleware() {
    struct AdjustCoding {
        strip_request: bool,
    }
    impl crate::Middleware for AdjustCoding {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> Response {
            if self.strip_request {
                req.headers_mut().remove(header::ACCEPT_ENCODING);
            }
            let mut res = next.run(req).await;
            if !self.strip_request {
                res.headers_mut().insert(header::CACHE_CONTROL, "no-cache, no-transform".parse().unwrap());
            }
            res
        }
    }

    let mut outcomes = Vec::new();
    for strip_request in [true, false] {
        let app = App::new(Routes::new()).assets(Captions).middleware(AdjustCoding { strip_request }).router();
        let identity = app.clone().oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
        let identity = &identity.headers()[header::ETAG];
        let request = || Request::get(CAPTIONS_URL).header(header::ACCEPT_ENCODING, "zstd");
        let ordinary = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(ordinary.headers().contains_key(header::CONTENT_ENCODING), strip_request);
        let ask = request().header(header::IF_MATCH, identity).body(Body::empty()).unwrap();
        let res = app.oneshot(ask).await.unwrap();
        outcomes.push((res.status(), res.headers()[header::ETAG] == ordinary.headers()[header::ETAG]));
    }
    assert_eq!(
        outcomes,
        [(StatusCode::PRECONDITION_FAILED, true), (StatusCode::OK, true)],
        "the identity tag holds only when the response keeps its identity coding and tag",
    );
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn middleware_content_does_not_inherit_an_asset_precondition() {
    struct ReplaceBody;
    impl crate::Middleware for ReplaceBody {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            *res.body_mut() = Body::from("middleware answer");
            res.headers_mut().remove(header::ETAG);
            res
        }
    }

    let app = App::new(Routes::new()).assets(Captions).middleware(ReplaceBody).router();
    let req = Request::get(CAPTIONS_URL)
        .header(header::ACCEPT_ENCODING, "zstd")
        .header(header::IF_MATCH, "\"other-file\"")
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "middleware answer");
}

#[cfg(feature = "compress")]
#[tokio::test]
async fn wrapping_or_rebuilding_the_same_response_keeps_the_assets_conditions() {
    struct WrapBody {
        rebuild: bool,
    }
    impl crate::Middleware for WrapBody {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let (mut parts, body) = next.run(req).await.into_parts();
            if self.rebuild {
                parts.extensions.clear();
            }
            Response::from_parts(parts, Body::from_stream(body.into_data_stream()))
        }
    }

    for rebuild in [false, true] {
        let app = App::new(Routes::new()).assets(Captions).middleware(WrapBody { rebuild }).router();
        let request = || Request::get(CAPTIONS_URL);
        let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        let tag = whole.headers()[header::ETAG].clone();
        assert_eq!(whole.into_body().collect().await.unwrap().to_bytes().as_ref(), &[b'x'; 2048]);
        for (name, value, status) in [
            (header::IF_MATCH, "\"other-file\"".parse().unwrap(), StatusCode::PRECONDITION_FAILED),
            (header::IF_NONE_MATCH, tag.clone(), StatusCode::NOT_MODIFIED),
        ] {
            let mut req = request().header(&name, value);
            if name == header::IF_NONE_MATCH {
                req = req.header(header::IF_MATCH, "*");
            }
            let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), status);
            assert_eq!(res.headers()[header::ETAG], tag);
            assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
        }
        for wildcard in [false, true] {
            let mut req = request().header(header::RANGE, "bytes=0-1023");
            if wildcard {
                req = req.header(header::IF_MATCH, "*");
            }
            let part = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
            assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 0-1023/2048");
            assert_eq!(part.into_body().collect().await.unwrap().to_bytes().as_ref(), &[b'x'; 1024]);
        }
    }
}

/// An API at `/` leaves `/favicon.ico` to Corten, the icon or the empty 404 whatever the client
/// accepts, unless the API has a route there (#1056).
#[tokio::test]
async fn an_api_at_the_root_leaves_the_favicon_path_to_corten_unless_it_has_a_route_there() {
    let icon = App::new(Routes::new()).assets(IconStatic).api(root_api::api).router();
    let (status, headers, _) = call_with(icon, "GET", "/favicon.ico", None, Some("application/json")).await;
    assert_eq!(
        (status, &headers[header::CONTENT_TYPE]),
        (StatusCode::OK, &"image/x-icon".parse::<header::HeaderValue>().unwrap())
    );
    for accept in ["text/html", "application/json"] {
        // The API's own settings (its middleware here) are not Corten's route's, as for the
        // health checks.
        let none = App::new(Routes::new()).api(|routes| root_api::api(routes).middleware(Stamp)).router();
        let (status, headers, body) = call_with(none.clone(), "GET", "/favicon.ico", None, Some(accept)).await;
        assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, ""), "{accept}");
        assert!(!headers.contains_key(header::CONTENT_TYPE), "{accept}: not the API's problem document");
        assert!(!headers.contains_key("x-request-id"), "{accept}: the API's middleware does not run");
        let (_, headers, _) = call_with(none, "GET", "/v1/ping", None, Some(accept)).await;
        assert_eq!(headers["x-request-id"], "r-1", "{accept}: it does for the API's routes");
    }
    let (_, _, body) = call_with(App::new(Routes::new()).api(root_api::api).router(), "GET", "/nope", None, None).await;
    assert!(body.starts_with('{'), "another unknown URL is the API's: {body}");
    let own = App::new(Routes::new()).assets(IconStatic).api(icon_api::api).router();
    let (status, _, body) = call_with(own, "GET", "/favicon.ico", None, None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "the app's own"));
}

/// A route of the app's that matches `/favicon.ico` by a parameter or a catch-all takes it too,
/// as the router would pick it with no route of Corten's there (#1056).
#[tokio::test]
async fn a_catch_all_route_keeps_the_favicon_path() {
    let router = App::new(leading_url::router()).assets(IconStatic).router();
    let (status, _, body) = call_with(router, "GET", "/favicon.ico", None, None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "favicon.ico"));
}

/// A route of the app's at `/favicon.ico` answers it, not Corten's (#1056).
#[tokio::test]
async fn an_app_route_at_the_favicon_path_takes_it() {
    let router = App::new(favicon_url::router()).assets(IconStatic).router();
    let (status, _, body) = call_with(router, "GET", "/favicon.ico", None, None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "the app's own"));
}

/// An error page whose layout names a static file, as an app's does.
async fn asset_error_page(failure: Failure, req: Req) -> HtmlResult {
    let status = failure.status();
    let style = req.asset(RefusedStatic::STYLE_CSS).to_string();
    req.page(html! {
        <html>
            <head>
                <title>"Error"</title>
                <link rel="stylesheet" href={style}>
                <Corten />
            </head>
            <body><main>{status.as_str()}</main></body>
        </html>
    })
}

/// A cross-site write is refused before the handler's request is set up, and its error page is
/// still drawn with the app's state: the static files its layout names, not a panic.
#[tokio::test]
async fn a_refused_write_s_error_page_names_the_app_s_static_files() {
    let router = App::new(policy_url::router()).assets(RefusedStatic).error_page(asset_error_page, ()).router();
    let req = Request::post("/")
        .header("origin", "https://evil.example")
        .header("sec-fetch-site", "cross-site")
        .header("accept", "text/html")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let page = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    // The versioned URL the app's static directory gives: `/assets/{12 hex digits}/style.css`.
    let href = page.split(r#"<link rel="stylesheet" href=""#).nth(1).and_then(|rest| rest.split('"').next()).unwrap_or("");
    let version = href.strip_prefix("/assets/").and_then(|rest| rest.strip_suffix("/style.css")).unwrap_or("");
    assert!(version.len() == 12 && version.bytes().all(|b| b.is_ascii_hexdigit()), "{href}: {page}");
    assert!(page.contains("<main>403</main>"), "{page}");
}
