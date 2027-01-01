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
async fn a_versioned_asset_resolves_plain_and_percent_encoded_parameters_the_same_way() {
    let routes = Table::new().route("/", get(|req: Req| async move { req.asset(RefusedStatic::STYLE_CSS).to_string() }));
    let router = App::new(Routes::from(routes)).assets(RefusedStatic).router();
    let (status, _, current) = call_with(router.clone(), "GET", "/", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let version_and_path = current.strip_prefix("/assets/").unwrap();
    let escaped = format!("/assets/%{:02x}{}", version_and_path.as_bytes()[0], &version_and_path[1..]);

    let mut tag = None;
    let immutable = "public, max-age=31536000, immutable";
    for (path, cache) in [
        ("/assets/000000000000/style.css", "no-cache"),
        ("/assets/%3000000000000/%73tyle.css?ignored=1", "no-cache"),
        (current.as_str(), immutable),
        (escaped.as_str(), immutable),
    ] {
        let res = router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{path}");
        assert_eq!(res.headers()[header::CACHE_CONTROL], cache, "{path}");
        let etag = res.headers()[header::ETAG].clone();
        assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), &include_bytes!("../assets/fixture/style.css")[..]);
        if let Some(previous) = &tag {
            assert_eq!(previous, &etag);
        }
        tag = Some(etag);
    }
    let bad = router.oneshot(Request::get("/assets/000000000000/%FF.css").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn asset_head_and_preconditions_on_a_kept_connection() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let path = "/assets/000000000000/style.css";
    let bytes = include_bytes!("../assets/fixture/style.css");
    let length = bytes.len().to_string();
    let content_range = format!("bytes 2-3/{}", bytes.len());
    let request = format!(
        "HEAD {path} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=2-3\r\n\r\n\
         HEAD {path} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=2-3\r\nIf-None-Match: *\r\n\r\n\
         HEAD {path} HTTP/1.1\r\nHost: localhost\r\nIf-Match: \"old\"\r\nIf-None-Match: *\r\n\r\n\
         GET {path} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=2-3\r\nConnection: close\r\n\r\n"
    );
    for own in [true, false] {
        let app = App::new(Routes::new()).assets(RefusedStatic).test_connection(own);
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        let wire = tokio::time::timeout(Duration::from_secs(5), async {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut wire = Vec::new();
            stream.read_to_end(&mut wire).await.unwrap();
            wire
        })
        .await
        .unwrap_or_else(|_| panic!("asset replies did not finish (own={own})"));
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();

        let mut remaining = wire.as_slice();
        let mut etag = None;
        for status in [200, 304, 412, 206] {
            // Consume exactly each head. The next status line must start immediately after it.
            assert!(
                remaining.starts_with(b"HTTP/1.1 "),
                "own={own}, expected {status}: {:?}",
                String::from_utf8_lossy(remaining)
            );
            let mut fields = [httparse::EMPTY_HEADER; 32];
            let mut head = httparse::Response::new(&mut fields);
            let httparse::Status::Complete(end) = head.parse(remaining).unwrap() else { panic!("incomplete {status} head") };
            assert_eq!(head.code, Some(status), "own={own}: {head:?}");
            let value = |name| head.headers.iter().find(|field| field.name.eq_ignore_ascii_case(name)).map(|field| field.value);
            let range = (status == 206).then_some(content_range.as_bytes());
            assert_eq!(value("content-range"), range, "own={own}: {head:?}");
            match status {
                // RFC 9110 section 14.2: HEAD ignores Range; only GET can return the slice.
                200 => {
                    assert_eq!(value("content-length"), Some(length.as_bytes()), "own={own}: {head:?}");
                    etag = Some(value("etag").expect("the asset's ETag"));
                }
                304 => assert_eq!(value("content-length"), None, "own={own}: {head:?}"),
                206 => assert_eq!(value("content-length"), Some(&b"2"[..]), "own={own}: {head:?}"),
                _ => {}
            }
            assert_eq!(value("etag"), etag, "own={own}: {head:?}");
            remaining = &remaining[end..];
        }
        assert_eq!(remaining, &bytes[2..4], "own={own}: only the GET sends a body");
    }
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

#[cfg(feature = "compress-rust")]
struct Captions;

#[cfg(feature = "compress-rust")]
impl crate::assets::Embed for Captions {
    const DIR: &'static str = "";
    const OWNER: &'static str = "tests::assets::Captions";
    const FILES: &'static [(&'static str, &'static [u8])] =
        &[("captions.vtt", &[b'x'; 2048]), ("short.vtt", b"WEBVTT\n"), ("picture.png", &[b'x'; 2048])];
}

#[cfg(feature = "compress-rust")]
const CAPTIONS_URL: &str = "/assets/000000000000/captions.vtt";

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn a_matching_static_range_agrees_with_and_without_middleware() {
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
        let plain_reply = plain.clone().oneshot(request()).await.unwrap();
        let staged_reply = staged.clone().oneshot(request()).await.unwrap();
        assert_eq!((plain_reply.status(), staged_reply.status()), (status, status), "{offer:?}/{range}");
        for name in [header::ETAG, header::CACHE_CONTROL, header::CONTENT_RANGE, header::CONTENT_ENCODING, header::VARY] {
            assert!(
                plain_reply.headers().get_all(&name).iter().eq(staged_reply.headers().get_all(&name).iter()),
                "{offer:?}/{range}: {name}"
            );
        }
        let bytes: &[u8] = if status == StatusCode::PARTIAL_CONTENT {
            for headers in [plain_reply.headers(), staged_reply.headers()] {
                assert_eq!(headers[header::CONTENT_RANGE], "bytes 157-1180/2048");
                assert_eq!(headers[header::CONTENT_TYPE], "text/vtt; charset=utf-8");
                assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
                assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
            }
            &BYTES[157..1181]
        } else {
            if status == StatusCode::RANGE_NOT_SATISFIABLE {
                for headers in [plain_reply.headers(), staged_reply.headers()] {
                    assert_eq!(headers[header::CONTENT_RANGE], "bytes */2048");
                    assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache");
                    assert!(!headers.contains_key(header::ETAG));
                    assert!(!headers.contains_key(header::CONTENT_ENCODING));
                }
            }
            &[]
        };
        let plain_reply = plain_reply.into_body().collect().await.unwrap().to_bytes();
        let staged_reply = staged_reply.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&plain_reply[..], bytes);
        assert_eq!(&staged_reply[..], bytes);
    }
}

#[cfg(feature = "compress-rust")]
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

    for middleware in [false, true] {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let app = App::new(policy_url::router()).assets(Captions);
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

// zstd: the coding a file is compressed in as it is sent, never stored.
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
        (plain.clone(), range().header(header::IF_RANGE, "\"an-old-tag\""), StatusCode::OK, 2048),
    ] {
        let response = app.oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::ETAG], tag);
        assert!(!response.headers().contains_key(header::CONTENT_RANGE));
        assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), vec![b'x'; length]);
    }

    let both = range().header(header::IF_NONE_MATCH, tag).header(header::ACCEPT_ENCODING, "zstd");
    let refused = plain.oneshot(both.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(refused.headers()[header::ETAG], format!("W/{}", tag.to_str().unwrap()));
    assert!(!refused.headers().contains_key(header::CONTENT_RANGE));
    assert!(refused.into_body().collect().await.unwrap().to_bytes().is_empty());
}

#[cfg(feature = "compress-rust")]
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

#[cfg(feature = "compress-rust")]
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

// zstd: the coding a file is compressed in as it is sent, never stored.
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

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn revalidation_uses_the_selected_files_tag() {
    let app = App::new(Routes::new()).assets(Captions).router();
    for method in [::http::Method::GET, ::http::Method::HEAD] {
        for coding in [None, Some("identity"), Some("zstd;q=0, br;q=0, gzip;q=0"), Some("zstd")] {
            let request = || {
                let request = Request::builder().method(method.clone()).uri(CAPTIONS_URL);
                if let Some(coding) = coding {
                    request.header(header::ACCEPT_ENCODING, coding)
                } else {
                    request
                }
            };
            let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(whole.status(), StatusCode::OK);
            assert_eq!(
                whole.headers().get(header::CONTENT_ENCODING).and_then(|value| value.to_str().ok()),
                coding.filter(|&coding| coding == "zstd")
            );
            let tag = &whole.headers()[header::ETAG];
            let stale = request().header(header::IF_NONE_MATCH, "\"older\"").body(Body::empty()).unwrap();
            let res = app.clone().oneshot(stale).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            assert_eq!(&res.headers()[header::ETAG], tag);
            for wildcard in [false, true] {
                let mut revalidate = request().header(header::IF_NONE_MATCH, tag);
                if wildcard {
                    revalidate = revalidate.header(header::IF_MATCH, "*");
                }
                let res = app.clone().oneshot(revalidate.body(Body::empty()).unwrap()).await.unwrap();
                assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
                assert_eq!(&res.headers()[header::ETAG], tag);
                assert_eq!(res.headers().get(header::VARY), whole.headers().get(header::VARY));
                assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
            }
        }
    }
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn revalidation_keeps_a_small_or_incompressible_files_strong_tag() {
    let app = App::new(Routes::new()).assets(Captions).router();
    for file in ["short.vtt", "picture.png"] {
        let path = format!("/assets/000000000000/{file}");
        let request = || Request::get(path.as_str()).header(header::ACCEPT_ENCODING, "zstd");
        let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        assert!(!whole.headers().contains_key(header::CONTENT_ENCODING));
        let tag = &whole.headers()[header::ETAG];
        assert!(!tag.as_bytes().starts_with(b"W/"));
        let revalidate = request().header(header::IF_NONE_MATCH, tag).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(revalidate).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(&res.headers()[header::ETAG], tag);
        assert_eq!(res.headers().get(header::VARY), whole.headers().get(header::VARY));
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn asset_revalidation_uses_the_offer_before_middleware() {
    struct RewriteOffer {
        clear_extensions: bool,
    }
    impl crate::Middleware for RewriteOffer {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> Response {
            if req.headers_mut().remove(header::ACCEPT_ENCODING).is_none() {
                req.headers_mut().insert(header::ACCEPT_ENCODING, ::http::HeaderValue::from_static("zstd"));
            }
            if self.clear_extensions {
                // Forward the router's selected path, but not the App's request extensions.
                let matched = req.extensions_mut().remove::<crate::router::MatchedPath>().unwrap();
                req.extensions_mut().clear();
                req.extensions_mut().insert(matched);
            }
            let mut res = next.run(req).await;
            let seen = ::http::HeaderValue::from_static(match res.status() {
                StatusCode::OK => "200",
                StatusCode::NOT_MODIFIED => "304",
                _ => panic!("unexpected asset status"),
            });
            res.headers_mut().insert("x-test-asset-status", seen);
            res
        }
    }

    let cases = [(false, None), (false, Some("zstd;q=0, br;q=0, gzip;q=0")), (false, Some("zstd")), (true, None)];
    for (clear_extensions, offer) in cases {
        let app = App::new(Routes::new()).assets(Captions).middleware(RewriteOffer { clear_extensions }).router();
        let offered = offer == Some("zstd");
        let ask = || {
            let req = Request::get(CAPTIONS_URL);
            if let Some(offer) = offer {
                req.header(header::ACCEPT_ENCODING, offer)
            } else {
                req
            }
        };
        let whole = app.clone().oneshot(ask().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        assert_eq!(whole.headers().contains_key(header::CONTENT_ENCODING), offered);
        let tag = &whole.headers()[header::ETAG];
        assert_eq!(tag.as_bytes().starts_with(b"W/"), offered);
        let req = ask().header(header::IF_NONE_MATCH, tag).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(&res.headers()[header::ETAG], tag);
        assert_eq!(res.headers()["x-test-asset-status"], if offered || clear_extensions { "200" } else { "304" });
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn rebuilt_asset_request_can_replace_the_representation_before_revalidation() {
    struct Replace;

    impl crate::Middleware for Replace {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> Response {
            let matched = req.extensions_mut().remove::<crate::router::MatchedPath>().unwrap();
            let signal = req.extensions_mut().remove::<crate::Signal>().unwrap();
            req.extensions_mut().clear();
            req.extensions_mut().insert(matched);
            req.extensions_mut().insert(signal);
            let res = next.run(req).await;
            if res.status() == StatusCode::OK && res.headers().contains_key(header::ETAG) {
                let mut replacement = crate::response::typed(Body::from("replacement"), "text/plain");
                replacement.headers_mut().insert(header::ETAG, ::http::HeaderValue::from_static("\"replacement\""));
                return replacement;
            }
            res
        }
    }

    let upstream = App::new(Routes::new()).assets(Captions).router();
    let clean = upstream.oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(clean.status(), StatusCode::OK);
    let req = Request::get(CAPTIONS_URL).header(header::IF_NONE_MATCH, &clean.headers()[header::ETAG]);
    let app = App::new(Routes::new()).assets(Captions).middleware(Replace).router();
    let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::ETAG], "\"replacement\"");
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "replacement");
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn static_conditions_respect_the_assets_actual_coding_after_middleware() {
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
        let res = app.clone().oneshot(ask).await.unwrap();
        outcomes.push((res.status(), res.headers()[header::ETAG] == ordinary.headers()[header::ETAG]));
        let tag = &ordinary.headers()[header::ETAG];
        let req = request().header(header::IF_NONE_MATCH, tag).header(header::RANGE, "bytes=0-10").body(Body::empty()).unwrap();
        let not_modified = app.oneshot(req).await.unwrap();
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(&not_modified.headers()[header::ETAG], tag);
        assert!(!not_modified.headers().contains_key(header::CONTENT_RANGE));
        assert!(not_modified.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
    assert_eq!(
        outcomes,
        [(StatusCode::PRECONDITION_FAILED, true), (StatusCode::OK, true)],
        "the identity tag holds only when the response keeps its identity coding and tag",
    );
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn deferred_asset_ranges_and_refusals_with_an_app_transfer_coding_on_http1() {
    use std::io::{Read as _, Write as _};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    struct TransferGzip;
    impl crate::Middleware for TransferGzip {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let gzip = req.headers().get(header::TE).is_some_and(|value| value == "gzip");
            let chunked = req.headers().contains_key("x-test-chunked");
            let mut res = next.run(req).await;
            assert_eq!(res.status(), StatusCode::OK, "the asset must settle after middleware");
            if gzip {
                let body = std::mem::take(res.body_mut()).collect().await.unwrap().to_bytes();
                // Keep the transfer-coded body large enough that the base tries content coding.
                let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::none());
                encoder.write_all(&body).unwrap();
                *res.body_mut() = Body::from(encoder.finish().unwrap());
                res.headers_mut().insert(header::TRANSFER_ENCODING, "gzip, chunked".parse().unwrap());
            } else if chunked {
                res.headers_mut().insert(header::TRANSFER_ENCODING, "chunked".parse().unwrap());
            }
            res
        }
    }

    let identity = App::new(Routes::new())
        .assets(Captions)
        .router()
        .oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let tag = identity.headers()[header::ETAG].to_str().unwrap().to_owned();
    assert!(tag.starts_with('"') && tag.ends_with('"'), "expected a strong asset tag: {tag}");
    let plain = identity.into_body().collect().await.unwrap().to_bytes();

    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::new()).assets(Captions).middleware(TransferGzip);
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let past_end = format!("bytes={}-", plain.len());
    for (accept, transfer, condition, validator, range, status) in [
        ("identity", "", "If-Match", tag.as_str(), "bytes=2-10", 206),
        ("zstd", "TE: gzip\r\n", "If-Match", tag.as_str(), "bytes=2-10", 200),
        ("zstd", "TE: gzip\r\n", "If-None-Match", tag.as_str(), "bytes=2-10", 304),
        ("identity", "", "If-Match", tag.as_str(), past_end.as_str(), 416),
        ("identity", "X-Test-Chunked: yes\r\n", "If-Match", tag.as_str(), past_end.as_str(), 416),
        ("zstd", "TE: gzip\r\n", "If-Match", tag.as_str(), past_end.as_str(), 200),
        ("zstd", "TE: gzip\r\n", "If-Match", "\"different\"", "bytes=2-10", 412),
    ] {
        let request = format!(
            "GET {CAPTIONS_URL} HTTP/1.1\r\nHost: {addr}\r\nConnection: close, TE\r\n{transfer}\
             Accept-Encoding: {accept}\r\n{condition}: {validator}\r\nRange: {range}\r\n\r\n"
        );
        let wire = tokio::time::timeout(Duration::from_secs(5), async {
            let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
            socket.write_all(request.as_bytes()).await.unwrap();
            let mut wire = Vec::new();
            socket.read_to_end(&mut wire).await.unwrap();
            wire
        })
        .await
        .expect("asset reply did not finish");
        let mut fields = [httparse::EMPTY_HEADER; 32];
        let mut head = httparse::Response::new(&mut fields);
        let httparse::Status::Complete(end) = head.parse(&wire).unwrap() else { panic!("incomplete response head") };
        let value = |name| head.headers.iter().find(|field| field.name.eq_ignore_ascii_case(name)).map(|field| field.value);
        let mut body = &wire[end..];
        assert_eq!(head.code, Some(status), "{request}\nwire: {}", wire.escape_ascii());
        assert_eq!(value("etag"), (status != 416).then_some(tag.as_bytes()), "wire: {}", wire.escape_ascii());
        assert_eq!(value("vary"), Some(&b"accept-encoding"[..]), "wire: {}", wire.escape_ascii());
        assert_eq!(value("accept-ranges"), None);
        assert_eq!(value("content-encoding"), None);
        if status != 200 {
            assert_eq!(value("transfer-encoding"), None, "wire: {}", wire.escape_ascii());
            match status {
                206 => {
                    assert_eq!(value("content-range"), Some(format!("bytes 2-10/{}", plain.len()).as_bytes()));
                    assert_eq!(value("content-length"), Some(&b"9"[..]));
                    assert_eq!(body, &plain[2..=10]);
                }
                304 => {
                    assert_eq!(value("content-length"), None, "wire: {}", wire.escape_ascii());
                    assert!(body.is_empty(), "wire: {}", wire.escape_ascii());
                }
                416 => {
                    assert_eq!(value("content-range"), Some(format!("bytes */{}", plain.len()).as_bytes()));
                    assert_eq!(value("content-length"), Some(&b"0"[..]));
                    assert!(body.is_empty());
                }
                412 => {
                    assert_eq!(value("cache-control"), Some(&b"private, no-store"[..]));
                    assert_eq!(value("content-range"), None);
                    assert_eq!(value("content-length"), Some(&b"0"[..]));
                    assert!(body.is_empty());
                }
                _ => unreachable!(),
            }
        } else {
            assert_eq!(value("content-range"), None);
            assert_eq!(value("content-length"), None);
            assert_eq!(value("transfer-encoding"), Some(&b"gzip, chunked"[..]));
            let mut coded = Vec::new();
            loop {
                let end = body.windows(2).position(|part| part == b"\r\n").unwrap();
                let size = usize::from_str_radix(std::str::from_utf8(&body[..end]).unwrap(), 16).unwrap();
                body = &body[end + 2..];
                coded.extend_from_slice(&body[..size]);
                assert_eq!(&body[size..size + 2], b"\r\n");
                body = &body[size + 2..];
                if size == 0 {
                    break;
                }
            }
            assert!(body.is_empty());
            let mut decoded = Vec::new();
            flate2::read::GzDecoder::new(coded.as_slice()).read_to_end(&mut decoded).unwrap();
            assert_eq!(decoded, plain);
        }
    }
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn weak_static_revalidation_accepts_the_same_tag_after_middleware() {
    struct Weaken {
        same: bool,
        no_transform: bool,
    }
    impl crate::Middleware for Weaken {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            let tag = res.headers_mut().get_mut(header::ETAG).unwrap();
            *tag = if self.same {
                format!("W/{}", tag.to_str().unwrap()).parse().unwrap()
            } else {
                "W/\"other-file\"".parse().unwrap()
            };
            if self.no_transform {
                res.headers_mut().insert(header::CACHE_CONTROL, "no-cache, no-transform".parse().unwrap());
            }
            res
        }
    }

    let plain = App::new(Routes::new()).assets(Captions).router();
    let whole = plain.oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let strong = &whole.headers()[header::ETAG];
    let weak = format!("W/{}", strong.to_str().unwrap());
    for (same, no_transform) in [(true, false), (true, true), (false, false)] {
        let app = App::new(Routes::new()).assets(Captions).middleware(Weaken { same, no_transform }).router();
        let request = || Request::get(CAPTIONS_URL).header(header::ACCEPT_ENCODING, "zstd");
        let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        assert_eq!(whole.headers().contains_key(header::CONTENT_ENCODING), !no_transform);
        for wildcard in [false, true] {
            let mut req = request().header(header::IF_NONE_MATCH, weak.as_str());
            if wildcard {
                req = req.header(header::IF_MATCH, "*");
            }
            let res = app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), if same { StatusCode::NOT_MODIFIED } else { StatusCode::OK });
            assert_eq!(res.headers()[header::ETAG], whole.headers()[header::ETAG]);
            assert_eq!(res.into_body().collect().await.unwrap().to_bytes().is_empty(), same);
        }
        if same && !no_transform {
            let req = request()
                .header(header::IF_NONE_MATCH, weak.as_str())
                .header(header::IF_MATCH, strong)
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED, "a weak tag cannot satisfy an exact If-Match");
            assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
            assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
        }
        if same && no_transform {
            let req = request()
                .header(header::IF_MATCH, strong)
                .header(header::IF_RANGE, strong)
                .header(header::RANGE, "bytes=0-10")
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED, "If-Match fails before a deferred range");
            assert!(!res.headers().contains_key(header::CONTENT_RANGE));
            assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
        }
    }
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn streamed_static_revalidation_uses_the_whole_response_tag_without_polling() {
    use crate::http::IntoResponse;
    use futures_util::StreamExt;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    struct Wrap {
        polls: Arc<AtomicUsize>,
        no_transform: bool,
        range: bool,
    }
    impl crate::Middleware for Wrap {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let conditional = req.headers().contains_key(header::IF_NONE_MATCH);
            let mut res = next.run(req).await;
            if res.status() == StatusCode::OK {
                let polls = Arc::clone(&self.polls);
                let data = std::mem::take(res.body_mut()).into_data_stream().inspect(move |_| {
                    polls.fetch_add(1, Ordering::Relaxed);
                });
                let (parts, body) = crate::Media::stream("text/vtt", data).into_response().into_parts();
                res.extensions_mut().extend(parts.extensions);
                *res.body_mut() = body;
                if conditional && self.range {
                    res.headers_mut().insert(header::CONTENT_RANGE, "bytes 0-2047/2048".parse().unwrap());
                }
                if self.no_transform {
                    res.headers_mut().insert(header::CACHE_CONTROL, "no-cache, no-transform".parse().unwrap());
                }
            }
            res
        }
    }

    for (offer, no_transform, encoded, range) in
        [("zstd", true, false, true), ("zstd", false, true, true), ("zstd", false, true, false), ("identity", false, false, true)]
    {
        let polls = Arc::new(AtomicUsize::new(0));
        let app =
            App::new(Routes::new()).assets(Captions).middleware(Wrap { polls: Arc::clone(&polls), no_transform, range }).router();
        let request = || Request::get(CAPTIONS_URL).header(header::ACCEPT_ENCODING, offer);
        let whole = app.clone().oneshot(request().body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        let tag = whole.headers()[header::ETAG].clone();
        assert_eq!(whole.headers().get(header::CONTENT_ENCODING).map(|line| line.to_str().unwrap()), encoded.then_some("zstd"));
        assert_eq!(tag.as_bytes().starts_with(b"W/"), encoded);
        let bytes = whole.into_body().collect().await.unwrap().to_bytes();
        let decoded = if encoded { bytes::Bytes::from(zstd::stream::decode_all(bytes.as_ref()).unwrap()) } else { bytes };
        assert_eq!(decoded.as_ref(), &[b'x'; 2048]);
        assert_eq!(polls.swap(0, Ordering::Relaxed), 1);
        let mut req = request().header(header::IF_NONE_MATCH, &tag);
        if offer == "identity" {
            // The combination of conditions is settled after middleware even with an identity offer.
            req = req.header(header::IF_MATCH, "*");
        }
        let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
        // A range line keeps this answer uncoded, so its tag is the file's strong one.
        let strong = tag.as_bytes().strip_prefix(b"W/").unwrap_or(tag.as_bytes());
        assert_eq!(res.headers()[header::ETAG].as_bytes(), if range { strong } else { tag.as_bytes() });
        assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
        assert!(!res.headers().contains_key(header::CONTENT_RANGE));
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
        assert_eq!(polls.load(Ordering::Relaxed), 0);
    }
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn wildcard_static_revalidation_does_not_need_an_etag_on_the_unchanged_file() {
    struct StripTag {
        copy: bool,
    }
    impl crate::Middleware for StripTag {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            res.headers_mut().remove(header::ETAG);
            if self.copy {
                let body = std::mem::take(res.body_mut());
                let bytes = body.collect().await.unwrap().to_bytes();
                let copy = bytes.to_vec();
                assert_ne!(copy.as_ptr(), bytes.as_ptr());
                *res.body_mut() = Body::from(copy);
            }
            res
        }
    }

    let plain = App::new(Routes::new()).assets(Captions).router();
    let whole = plain.oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let tag = whole.headers()[header::ETAG].to_str().unwrap();
    for copy in [false, true] {
        let app = App::new(Routes::new()).assets(Captions).middleware(StripTag { copy }).router();
        for (condition, status) in [("*", StatusCode::NOT_MODIFIED), (tag, StatusCode::OK)] {
            let req = Request::get(CAPTIONS_URL)
                .header(header::ACCEPT_ENCODING, "zstd")
                .header(header::IF_NONE_MATCH, condition)
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), status, "{condition}, copy={copy}");
            assert!(!res.headers().contains_key(header::ETAG));
            assert_eq!(res.into_body().collect().await.unwrap().to_bytes().is_empty(), status == StatusCode::NOT_MODIFIED);
        }
    }
}

// zstd: the coding a file is compressed in as it is sent, never stored.
#[cfg(feature = "compress")]
#[tokio::test]
async fn middleware_content_does_not_inherit_an_asset_precondition() {
    struct ReplaceBody;
    impl crate::Middleware for ReplaceBody {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            // Different bytes of the same length must not inherit a wildcard match.
            *res.body_mut() = Body::from(vec![b'y'; 2048]);
            res.headers_mut().remove(header::ETAG);
            res.headers_mut().insert(header::CACHE_CONTROL, "no-cache, no-transform".parse().unwrap());
            res
        }
    }

    let app = App::new(Routes::new()).assets(Captions).middleware(ReplaceBody).router();
    let plain = App::new(Routes::new()).assets(Captions).router();
    let whole = plain.oneshot(Request::get(CAPTIONS_URL).body(Body::empty()).unwrap()).await.unwrap();
    let tag = &whole.headers()[header::ETAG];
    let req = Request::get(CAPTIONS_URL)
        .header(header::ACCEPT_ENCODING, "zstd")
        .header(header::IF_MATCH, "\"other-file\"")
        .body(Body::empty())
        .unwrap();
    let revalidate = Request::get(CAPTIONS_URL)
        .header(header::ACCEPT_ENCODING, "zstd")
        .header(header::IF_NONE_MATCH, tag)
        .body(Body::empty())
        .unwrap();
    let wildcard = Request::get(CAPTIONS_URL)
        .header(header::ACCEPT_ENCODING, "zstd")
        .header(header::IF_NONE_MATCH, "*")
        .body(Body::empty())
        .unwrap();
    for request in [req, revalidate, wildcard] {
        let res = app.clone().oneshot(request).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.into_body().collect().await.unwrap().to_bytes().as_ref(), &[b'y'; 2048]);
    }
}

#[cfg(feature = "compress-rust")]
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

/// A served module that names one of Corten's modules in a string the linker did not take for an
/// import (here a computed one) is named at startup: the browser would refuse it with no import
/// map. A linked module, and a name only in a comment, say nothing.
#[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
#[test]
fn startup_warns_about_a_module_that_still_names_corten_after_linking() {
    use bytes::Bytes;
    let lines = Lines(Default::default());
    let _guard = log_to(&lines);
    let files = vec![
        ("linked.js".to_string(), Bytes::from_static(b"import \"corten/events\";\n// import \"corten\"\n")),
        (
            "late.js".to_string(),
            Bytes::from_static(b"const name = \"corten/views\";\nexport const views = () => import(name);\n"),
        ),
    ];
    crate::assets::Assets::build_with(files, &[], &[], "/assets").unwrap();
    let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains("late.js still names \"corten/views\" in a string after its imports were linked"), "{logged}");
    assert!(!logged.contains("linked.js"), "{logged}");
}

/// The PWA's offline page is one copy for whoever uses the browser next, so it is drawn for no one,
/// whoever a middleware found: in the page, by a caller type over another, and with no layout read.
mod offline_page {
    use super::*;
    use crate::{extract::FromRequestParts, http::request::Parts, later, Caller, Identify, LayoutRead, Refused, Signal};

    /// Who a middleware says is connected, provided for the request.
    #[derive(Clone)]
    struct Connected(String);

    /// The caller a middleware provided.
    #[derive(Clone, Hash)]
    struct Named(String);

    impl<S: Sync> Identify<S> for Named {
        async fn identify(parts: &Parts, _: &S) -> std::result::Result<Self, Refused> {
            let connected = parts.extensions.get::<Signal>().and_then(|signal| signal.provided::<Connected>());
            connected.map(|Connected(name)| Named(name)).ok_or_else(Refused::forbidden)
        }
    }

    /// A caller type over [`Viewer`] that takes a visitor it does not know.
    #[derive(Clone, Hash)]
    struct Visitor(Option<Viewer>);

    impl<S: Sync> Identify<S> for Visitor {
        async fn identify(parts: &Parts, state: &S) -> std::result::Result<Self, Refused> {
            Ok(Visitor(Caller::<Viewer>::find(parts, state).await.ok().map(|Caller(viewer)| viewer)))
        }
    }

    /// A [`Viewer`] whose lookup, once it has found one, waits as many times as the `yields` header says.
    #[derive(Clone, Hash)]
    struct Slow(Viewer);

    impl<S: Sync> Identify<S> for Slow {
        async fn identify(parts: &Parts, state: &S) -> std::result::Result<Self, Refused> {
            let found = Viewer::identify(parts, state).await.map(Slow);
            let yields = parts.headers.get("yields").map_or(0, |n| n.to_str().unwrap().parse().unwrap());
            for _ in 0..yields {
                tokio::task::yield_now().await;
            }
            found
        }
    }

    struct SignedIn;

    impl LayoutRead for SignedIn {
        type Value = &'static str;

        fn start(&self, parts: &Parts) -> Option<impl std::future::Future<Output = &'static str> + Send + 'static> {
            let parts = parts.clone();
            Some(async move { Caller::<Slow>::find(&parts, &()).await.map_or("no one", |Caller(Slow(Viewer(name)))| name) })
        }

        fn view(name: &Self::Value) -> impl Render + '_ {
            html! { "read="{*name}";" }
        }
    }

    /// A read of the shop's, the same for everyone.
    struct Motto;

    impl LayoutRead for Motto {
        type Value = &'static str;

        fn start(&self, _: &Parts) -> Option<impl std::future::Future<Output = &'static str> + Send + 'static> {
            Some(async { "open late" })
        }

        fn view(motto: &Self::Value) -> impl Render + '_ {
            html! { "motto="{*motto}";" }
        }
    }

    /// Takes `Req`, which starts the layout's reads, looks the caller up by the `viewer` header and
    /// provides the name, then lets the reads end when `waits`.
    struct Finds {
        waits: bool,
    }

    impl crate::Middleware for Finds {
        async fn call(&self, req: Request, next: impl crate::Next) -> Response {
            let (mut parts, body) = req.into_parts();
            let taken = Req::from_request_parts(&mut parts, &()).await.expect("a request of the app's");
            if let Ok(Caller(Viewer(name))) = Caller::<Viewer>::find(&parts, &()).await {
                taken.signal().provide(Connected(name.to_string()));
            }
            let _ = Caller::<Visitor>::find(&parts, &()).await;
            let _ = Caller::<Named>::find(&parts, &()).await;
            if self.waits {
                tokio::task::yield_now().await;
            }
            next.run(Request::from_parts(parts, body)).await
        }
    }

    async fn error_page(
        _: Failure,
        req: Req,
        viewer: Option<Caller<Viewer>>,
        named: Option<Caller<Named>>,
        Caller(Visitor(visitor)): Caller<Visitor>,
    ) -> HtmlResult {
        let viewer = viewer.map_or("no one", |Caller(Viewer(name))| name);
        let named = named.map_or("no one".to_string(), |Caller(Named(name))| name);
        let visitor = visitor.map_or("a guest", |Viewer(name)| name);
        let connected = req.provided::<Connected>().map_or("no one".to_string(), |Connected(name)| name);
        req.page(html! {
            <html>
                <head>
                    <title>"Not available"</title>
                    <Corten />
                </head>
                <body>
                    <header>{later::<SignedIn>()}{later::<Motto>()}</header>
                    <main>"viewer="{viewer}";named="{named.as_str()}";visitor="{visitor}";"</main>
                    <footer>"provided="{connected.as_str()}";"</footer>
                </body>
            </html>
        })
    }

    /// The page at `path` as `viewer`, whose layout read's lookup waits `yields` times: what it draws,
    /// and its key.
    async fn drawn(waits: bool, yields: usize, path: &str, viewer: Option<&str>) -> (String, String) {
        let router = App::new(Routes::from(routes()))
            .layout_read(SignedIn)
            .layout_read(Motto)
            .middleware(Finds { waits })
            .error_page(error_page, ())
            .pwa(crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A")))
            .router();
        let mut req = Request::get(path).header("accept", "text/html").header("yields", yields);
        if let Some(name) = viewer {
            req = req.header("viewer", name);
        }
        let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert_eq!(parts.status, if path == "/offline" { StatusCode::OK } else { StatusCode::NOT_FOUND }, "{body}");
        assert!(parts.headers["cache-control"].to_str().unwrap().starts_with("private"), "{:?}", parts.headers);
        let between = |start: &str, end: &str| {
            let (_, rest) = body.split_once(start).unwrap_or_else(|| panic!("{start} in {body}"));
            rest.split_once(end).expect("its end").0.to_string()
        };
        (between("<body", "</body>"), between(r#"<meta name="corten-shell" content=""#, "\""))
    }

    #[tokio::test]
    async fn a_caller_lookup_finds_no_one_on_the_offline_page() {
        for (waits, yields) in (0..4).flat_map(|yields| [(false, yields), (true, yields)]) {
            let at = format!("waits: {waits}, yields: {yields}");
            let (page, key) = drawn(waits, yields, "/offline", Some("ann")).await;
            assert!(page.contains("viewer=no one;named=no one;visitor=a guest;"), "{at}: {page}");
            // No read is, one that looks no one up included; what a middleware provides still is.
            assert!(!page.contains("read=") && !page.contains("motto="), "{at}: {page}");
            assert!(page.contains("provided=ann;"), "{at}: {page}");
            // The page's key is the same whoever was found, and not that of a page drawn for them.
            assert_eq!(key, drawn(waits, yields, "/offline", Some("bob")).await.1, "{at}");
            assert_eq!(key, drawn(waits, yields, "/offline", None).await.1, "{at}");
            assert_ne!(key, drawn(waits, yields, "/nope", Some("ann")).await.1, "{at}");
        }
    }

    /// Every other error page is drawn for who is asking, as before.
    #[tokio::test]
    async fn another_error_page_keeps_the_caller_a_middleware_found() {
        let (page, key) = drawn(true, 0, "/nope", Some("ann")).await;
        assert!(page.contains("viewer=ann;named=ann;visitor=ann;"), "{page}");
        assert!(page.contains("read=ann;") && page.contains("motto=open late;") && page.contains("provided=ann;"), "{page}");
        assert_ne!(key, drawn(true, 0, "/nope", Some("bob")).await.1);
    }

    /// A lookup that has found someone and still runs as the offline page begins finds no one, and
    /// the page's key is that of a page drawn for no one.
    #[tokio::test]
    async fn a_lookup_still_running_leaves_the_offline_pages_key() {
        use futures_util::FutureExt;
        let asked = |signal: &Signal| {
            let req = Request::get("/offline").header("viewer", "ann").header("yields", 1);
            req.extension(signal.clone()).body(()).unwrap().into_parts().0
        };
        let (signal, for_no_one) = (Signal::default(), Signal::default());
        let parts = asked(&signal);
        let mut lookup = std::pin::pin!(Caller::<Slow>::find(&parts, &()));
        assert!(lookup.as_mut().now_or_never().is_none());
        signal.draw_for_no_one();
        assert!(lookup.await.is_err());
        for_no_one.draw_for_no_one();
        assert!(Caller::<Slow>::find(&asked(&for_no_one), &()).await.is_err());
        assert_eq!(signal.callers(), for_no_one.callers());
    }

    /// A caller type that expects the app's signal on every request.
    #[derive(Clone, Hash)]
    struct Needs(String);

    impl<S: Sync> Identify<S> for Needs {
        async fn identify(parts: &Parts, _: &S) -> std::result::Result<Self, Refused> {
            let signal = parts.extensions.get::<Signal>().expect("a request of the app's");
            signal.provided::<Connected>().map(|Connected(name)| Needs(name)).ok_or_else(Refused::forbidden)
        }
    }

    fn app() -> App {
        App::new(Routes::from(routes())).pwa(crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A")))
    }

    #[tokio::test]
    async fn a_lookup_that_panics_on_the_offline_page_finds_no_one() {
        async fn optional(_: Failure, req: Req, needs: Option<Caller<Needs>>) -> HtmlResult {
            let name = needs.map_or("no one".to_string(), |Caller(Needs(name))| name);
            req.test_page("Not available", html! { <p>"needs="{name.as_str()}";"</p> })
        }
        async fn required(_: Failure, req: Req, Caller(Needs(name)): Caller<Needs>) -> HtmlResult {
            req.test_page("Not available", html! { <p>"needs="{name.as_str()}";"</p> })
        }
        #[cfg(feature = "log")]
        let lines = Lines(std::sync::Arc::default());
        #[cfg(feature = "log")]
        let _logs = log_to(&lines);
        let (status, _, body) = call_with(app().error_page(optional, ()), "GET", "/offline", None, Some("text/html")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("needs=no one;"), "{body}");
        #[cfg(feature = "log")]
        {
            let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
            assert!(
                logged.contains("Needs panicked on the offline page") && logged.contains("a request of the app's"),
                "{logged}"
            );
        }
        // One that must have a caller cannot be drawn there: plain text in its place, with a status
        // the service worker does not keep, the failed lookup's or the refusal's.
        async fn refused(_: Failure, req: Req, Caller(Named(name)): Caller<Named>) -> HtmlResult {
            req.test_page("Not available", html! { <p>{name.as_str()}</p> })
        }
        let (panics, refuses) = (app().error_page(required, ()), app().error_page(refused, ()));
        for (app, expected) in [(panics, StatusCode::SERVICE_UNAVAILABLE), (refuses, StatusCode::FORBIDDEN)] {
            let (status, headers, body) = call_with(app, "GET", "/offline", None, Some("text/html")).await;
            assert_eq!(status, expected, "{body}");
            assert!(headers["content-type"].to_str().unwrap().starts_with("text/plain"), "{headers:?}");
            assert!(body.starts_with("The page could not be shown."), "{body}");
        }
    }

    /// Draws the request's own headers.
    struct Headers;

    impl LayoutRead for Headers {
        type Value = String;

        fn start(&self, parts: &Parts) -> Option<impl std::future::Future<Output = String> + Send + 'static> {
            let named = ["cookie", "authorization", "x-forwarded-user"];
            let seen: Vec<_> = named.iter().filter_map(|name| parts.headers.get(*name)?.to_str().ok()).collect();
            let seen = seen.join(",");
            Some(async move {
                tokio::task::yield_now().await;
                seen
            })
        }

        fn view(seen: &Self::Value) -> impl Render + '_ {
            html! { "saw="{seen.as_str()}";" }
        }
    }

    /// A layout read that reads the headers itself is not drawn on the offline page, whether or not a
    /// middleware that takes `Req` started it before the page began.
    #[tokio::test]
    async fn no_layout_read_is_drawn_on_the_offline_page() {
        async fn page(_: Failure, req: Req) -> HtmlResult {
            req.page(html! {
                <html>
                    <head>
                        <title>"Not available"</title>
                        <Corten />
                    </head>
                    <body>
                        <header>{later::<Headers>()}</header>
                        <main>"drawn"</main>
                    </body>
                </html>
            })
        }
        for (early, waits) in [(false, false), (true, false), (true, true)] {
            for path in ["/offline", "/nope"] {
                let app = app().layout_read(Headers).error_page(page, ());
                let router = if early { app.middleware(Finds { waits }).router() } else { app.router() };
                let req = Request::get(path).header("accept", "text/html").header("cookie", "viewer=ann");
                let req = req.header("authorization", "Bearer x").header("x-forwarded-user", "ann");
                let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
                let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
                let at = format!("{path}, started by a middleware: {early}, waits: {waits}");
                assert!(body.contains("drawn"), "{at}: {body}");
                if path == "/offline" {
                    assert!(!body.contains("saw=") && !body.contains("ann"), "{at}: {body}");
                } else if early {
                    assert!(body.contains("saw=viewer=ann,Bearer x,ann;"), "{at}: {body}");
                }
            }
        }
    }

    /// The offline page's own request holds neither `Cookie` nor `Authorization`, so a lookup after an
    /// extractor took the request's signal away finds no one either. Another error page's holds both.
    #[tokio::test]
    async fn the_offline_pages_request_has_no_credentials() {
        async fn page(
            _: Failure,
            req: Req,
            headers: http::HeaderMap,
            _: super::super::cache::DropsSignal,
            viewer: Option<Caller<Viewer>>,
        ) -> HtmlResult {
            let viewer = viewer.map_or("no one", |Caller(Viewer(name))| name);
            let held = ["cookie", "authorization"].iter().filter(|name| headers.contains_key(**name)).count();
            req.test_page("Not available", html! { <p>"viewer="{viewer}";held="{held}";"</p> })
        }
        let router = app().error_page(page, ()).router();
        for (path, drawn) in [("/offline", "viewer=no one;held=0;"), ("/nope", "viewer=ann;held=2;")] {
            let req = Request::get(path).header("accept", "text/html").header("cookie", "viewer=ann");
            let req = req.header("authorization", "Bearer x").body(Body::empty()).unwrap();
            let body = router.clone().oneshot(req).await.unwrap().into_body().collect().await.unwrap().to_bytes();
            assert!(std::str::from_utf8(&body).unwrap().contains(drawn), "{path}: {body:?}");
        }
    }
}
