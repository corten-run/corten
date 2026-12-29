use super::*;

const PAGE_VARY: &str = if cfg!(feature = "compress-rust") { "corten, accept, accept-encoding" } else { "corten, accept" };

#[test]
fn a_new_application_build_changes_the_shell_even_without_assets() {
    use crate::page::Shared;

    let key = |build| Shared::for_build(Some(crate::page::Build::Image(build))).key_base;
    assert_eq!(key(17), key(17));
    assert_ne!(key(17), key(18));
}

// Bytes that differ from word to word, so a moved stripe or lane boundary shows.
fn executable_image(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i.wrapping_mul(31) ^ (i >> 7)) as u8).collect()
}

#[test]
fn the_executable_hash_is_xxh64() {
    use crate::page::hash_executable;

    // Published XXH64 values for seed 0.
    assert_eq!(hash_executable(&b""[..], 0), Some(0xEF46_DB37_51D8_E999));
    assert_eq!(hash_executable(&b"abc"[..], 3), Some(0x44BC_2CF5_AD77_0999));
    // Checked against the Python `xxhash` package. 100,003 bytes end 3 bytes past a stripe;
    // two 64 KiB reads plus 31 bytes cross a read boundary and end in three 8-byte words, a
    // 4-byte word and three single bytes, so every tail round is pinned.
    let image = executable_image(100_003);
    assert_eq!(hash_executable(image.as_slice(), image.len() as u64), Some(0x01D9_89A7_B47A_7364));
    let image = executable_image(2 * crate::page::EXECUTABLE_READ + 31);
    assert_eq!(hash_executable(image.as_slice(), image.len() as u64), Some(0x97E4_DE06_7330_E8CC));
}

#[test]
fn the_executable_hash_depends_on_bytes_not_read_boundaries() {
    use crate::page::{hash_executable, EXECUTABLE_READ};
    use std::io::Read;

    struct Short<'a>(&'a [u8]);
    impl Read for Short<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let n = out.len().min(37);
            self.0.read(&mut out[..n])
        }
    }

    let bytes = executable_image(2 * EXECUTABLE_READ + 37);
    for len in [0, 1, 31, 32, 33, EXECUTABLE_READ - 1, EXECUTABLE_READ, EXECUTABLE_READ + 1, bytes.len()] {
        let image = &bytes[..len];
        let expected = hash_executable(image, len as u64).unwrap();
        assert_eq!(hash_executable(Short(image), len as u64), Some(expected), "{len} bytes");
    }
}

#[test]
fn every_changed_executable_byte_changes_the_hash() {
    use crate::page::{hash_executable, EXECUTABLE_READ};

    // 37 = four 8-byte words, a 4-byte word and one byte after the last whole stripe.
    let bytes = executable_image(2 * EXECUTABLE_READ + 37);
    let hash = |bytes: &[u8]| hash_executable(bytes, bytes.len() as u64).unwrap();
    let mut seen = std::collections::HashSet::from([hash(&bytes)]);
    let tail = bytes.len() - 37;
    for at in [0, 7, 8, 31, EXECUTABLE_READ - 1, EXECUTABLE_READ, bytes.len() / 2, tail, tail + 33, tail + 35, bytes.len() - 1] {
        for bit in [0, 7] {
            let mut flipped = bytes.clone();
            flipped[at] ^= 1 << bit;
            assert!(seen.insert(hash(&flipped)), "byte {at} bit {bit}");
        }
    }
    for zeros in [1, 4, 8, 32, 64] {
        let mut longer = bytes.clone();
        longer.resize(bytes.len() + zeros, 0);
        assert!(seen.insert(hash(&longer)), "{zeros} more zeros");
    }
    assert!(seen.insert(hash(&bytes[..bytes.len() - 1])), "one byte fewer");
    assert!(seen.insert(hash(&[0; 33])) && seen.insert(hash(&[0; 32])), "zeros of another length");
}

#[test]
fn an_unreadable_build_keeps_the_same_shell_key_as_before_build_hashing() {
    use crate::page::{hash_executable, Shared, EXECUTABLE_READ};
    use std::hash::{DefaultHasher, Hash, Hasher};

    struct Unreadable;
    impl std::io::Read for Unreadable {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("cannot read the executable"))
        }
    }

    // An unexpected EOF after a full chunk must not contribute a partial digest either.
    let truncated = vec![42; EXECUTABLE_READ];
    assert_eq!(hash_executable(truncated.as_slice(), truncated.len() as u64 + 1), None);
    let unreadable = || hash_executable(Unreadable, 1).map(crate::page::Build::Image);
    assert_eq!(unreadable(), None);
    let first = Shared::for_build(unreadable());
    let mut previous = DefaultHasher::new();
    crate::runtime_version().hash(&mut previous);
    first.runtimes[crate::script::Runtime::Whole as usize].1.hash(&mut previous);
    first.head_extra.hash(&mut previous);
    assert_eq!(first.key_base, previous.finish());
    assert_eq!(first.key_base, Shared::for_build(unreadable()).key_base);
    assert_ne!(first.key_base, Shared::for_build(Some(crate::page::Build::Image(0))).key_base);
}

#[cfg(target_os = "linux")]
mod elf {
    use crate::page::{hash_executable, linux_build, Build, Shared};
    use std::io::Cursor;

    fn note(owner: &[u8], kind: u32, desc: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for word in [owner.len() as u32, desc.len() as u32, kind] {
            bytes.extend(word.to_le_bytes());
        }
        for field in [owner, desc] {
            bytes.extend(field);
            bytes.resize(bytes.len().next_multiple_of(4), 0);
        }
        bytes
    }

    // A PT_LOAD followed by a PT_NOTE, with no section table.
    fn image(class: u8, notes: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; 192];
        bytes[..7].copy_from_slice(&[0x7f, b'E', b'L', b'F', class, 1, 1]);
        bytes[20] = 1;
        if class == 1 {
            bytes[28] = 52;
            bytes[40] = 52;
            bytes[42] = 32;
            bytes[44] = 2;
            bytes[52] = 1;
            bytes[84] = 4;
            bytes[88] = 192;
            bytes[100..104].copy_from_slice(&(notes.len() as u32).to_le_bytes());
        } else {
            bytes[32] = 64;
            bytes[52] = 64;
            bytes[54] = 56;
            bytes[56] = 2;
            bytes[64] = 1;
            bytes[120] = 4;
            bytes[128] = 192;
            bytes[152..160].copy_from_slice(&(notes.len() as u64).to_le_bytes());
        }
        bytes.extend(notes);
        bytes
    }

    fn build(bytes: &[u8]) -> Build {
        linux_build(Cursor::new(bytes), bytes.len() as u64).unwrap()
    }

    fn hash(bytes: &[u8]) -> u64 {
        hash_executable(bytes, bytes.len() as u64).unwrap()
    }

    #[test]
    fn only_the_gnu_build_id_counts_when_present() {
        let mut notes = note(b"AB\0", 3, b"abcde");
        notes.extend(note(b"GNU\0", 1, b"abi"));
        notes.extend(note(b"GNU\0", 3, b"first"));
        for class in [1, 2] {
            let mut bytes = image(class, &notes);
            let first = build(&bytes);
            assert_eq!(first, Build::GnuId(hash(b"first")));
            bytes[180] = 1;
            assert_eq!(build(&bytes), first);
            assert_ne!(build(&image(class, &note(b"GNU\0", 3, b"other"))), first);
        }
        let key = |build| Shared::for_build(Some(build)).key_base;
        assert_ne!(key(Build::GnuId(17)), key(Build::Image(17)));
    }

    #[test]
    fn absent_or_malformed_notes_hash_the_whole_image_from_the_start() {
        let id = note(b"GNU\0", 3, b"abc");
        let fallback = |bytes: &[u8]| assert_eq!(build(bytes), Build::Image(hash(bytes)));
        for class in [1, 2] {
            for notes in [vec![], note(b"GNU!", 3, b"abc"), note(b"GNU\0", 1, b"abc"), note(b"GNU\0", 3, b"")] {
                fallback(&image(class, &notes));
            }
            let valid = image(class, &id);
            for end in 0..valid.len() {
                fallback(&valid[..end]);
            }
            for end in 1..id.len() {
                // A short segment, even if the missing bytes are in the file.
                let mut bytes = image(class, &id[..end]);
                bytes.extend(&id[end..]);
                fallback(&bytes);
            }
            let mut no_note = valid.clone();
            no_note[if class == 1 { 84 } else { 120 }] = 1;
            fallback(&no_note);
            for offset in [0, 4, 5, 6, 20, 192, 196] {
                let mut bytes = valid.clone();
                bytes[offset..offset + 4].fill(0xff);
                fallback(&bytes);
            }
            fallback(&image(class, &[id.as_slice(), &[1]].concat()));
            fallback(&image(class, &[id.as_slice(), &id].concat()));
            assert_eq!(linux_build(Cursor::new(&valid[..100]), valid.len() as u64), None);
        }
        for (at, width) in [(32, 8), (52, 2), (54, 2), (56, 2), (128, 8), (152, 8)] {
            let mut bytes = image(2, &id);
            bytes[at..at + width].fill(0xff);
            bytes[at] = 0xfc;
            fallback(&bytes);
        }
    }
}

#[tokio::test]
async fn a_builtin_error_request_with_no_language_readers_does_not_keep_the_header() {
    let route = get(|req: Request| async move {
        let signal = req.extensions().get::<crate::Signal>().unwrap();
        let mut page = crate::page::RequestPage::read(&req, Some(crate::security::NonceSlot::default()));
        assert_eq!(page.mode.0, crate::Mode::Document, "a page request, not a data client's");
        assert_eq!(req.headers()["accept-language"], "fr");
        let parts = crate::page::Asked::new(&req, signal.shared().unwrap(), &mut page, signal).parts(signal.shared().unwrap());
        assert!(!parts.headers.contains_key("accept-language"));
        "ok"
    });
    let router = App::new(Routes::from(Table::new().route("/", route))).router();
    let res = router.oneshot(Request::get("/").header("accept-language", "fr").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

/// Every reader of the language at the error page still gets the request's: an error page of the
/// app's that reads messages without `App::messages`, Corten's own with it, and a layout read
/// started for Corten's own.
#[tokio::test]
async fn each_reader_of_the_language_at_the_error_page_gets_the_requests() {
    use crate::i18n::Messages as _;
    use std::sync::{Arc, Mutex};
    crate::i18n::messages! { struct ErrorMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    async fn in_lang(_: Failure, req: Req) -> HtmlResult {
        let lang = req.t::<ErrorMsg>().locale();
        req.test_page("Not found", html! { <p>"in "{lang}</p> })
    }
    /// What `Accept-Language` the read was started with.
    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<Option<String>>>>);
    impl crate::LayoutRead for Seen {
        type Value = ();
        fn start(&self, parts: &http::request::Parts) -> Option<impl std::future::Future<Output = ()> + Send + 'static> {
            let asked = parts.headers.get(http::header::ACCEPT_LANGUAGE).map(|v| v.to_str().unwrap().to_string());
            self.0.lock().unwrap().push(asked);
            Some(async {})
        }
        fn view(_: &()) -> impl Render + '_ {
            ""
        }
    }
    let nope = |router: crate::Router| async move {
        let req = Request::get("/nope").header("accept", "text/html").header("accept-language", "fr-CA, en;q=0.5");
        let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let (parts, body) = res.into_parts();
        (parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
    };
    let (plain, body) = nope(App::new(Routes::new()).router()).await;
    assert!(body.contains(r#"<html lang="en">"#));
    assert_eq!(plain[http::header::CACHE_CONTROL], "private, no-cache");
    assert!(!plain.contains_key(http::header::CONTENT_LANGUAGE));
    assert_eq!(plain[http::header::VARY], PAGE_VARY);
    let (_, body) = nope(App::new(Routes::from(Table::new())).error_page(in_lang, ()).router()).await;
    assert!(body.contains("<p>in fr</p>"), "the app's error page, without App::messages: {body}");
    let (headers, body) = nope(App::new(Routes::from(Table::new())).messages::<ErrorMsg>().router()).await;
    assert!(body.contains(r#"<html lang="fr">"#), "Corten's, with locales: {body}");
    assert_eq!(headers[http::header::CONTENT_LANGUAGE], "fr");
    assert_eq!(
        headers[http::header::VARY],
        if cfg!(feature = "compress-rust") {
            "corten, accept, accept-language, accept-encoding"
        } else {
            "corten, accept, accept-language"
        }
    );
    let seen = Seen::default();
    let (_, body) = nope(App::new(Routes::from(Table::new())).layout_read(seen.clone()).router()).await;
    assert!(body.contains(r#"<html lang="en">"#), "{body}");
    assert_eq!(*seen.0.lock().unwrap(), [Some("fr-CA, en;q=0.5".to_string())], "a layout read at Corten's");
}

/// Corten's own error page reads nothing of the language a request asked for in an app without
/// messages or layout reads, which is why its request keeps no `Accept-Language` there
/// (`Shared::error_page_language`): drawn with each of these lines and with none, its answer is
/// the same, headers and body. Given the app's locales it reads the line, and the same comparison
/// tells the answers apart, so a reader added to that page would fail this test.
#[tokio::test]
async fn corten_s_error_page_reads_no_language_without_messages_or_layout_reads() {
    use crate::i18n::Messages as _;
    use crate::page::{default_error_page, error_page_fn, Shared};
    use std::sync::Arc;
    crate::i18n::messages! { struct ErrorMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    let draw = |shared: &Arc<Shared>, asked: Option<&'static str>| {
        let shared = shared.clone();
        async move {
            let (mut parts, ()) = Request::new(()).into_parts();
            parts.uri = "/nope".parse().unwrap();
            if let Some(asked) = asked {
                parts.headers.insert(http::header::ACCEPT_LANGUAGE, http::HeaderValue::from_static(asked));
            }
            parts.extensions.insert(crate::Signal::for_app(shared.clone(), 0));
            let res = (shared.error_page)(Failure::NotFound, parts).await;
            let headers = res.headers().clone();
            (headers, res.into_body().collect().await.unwrap().to_bytes())
        }
    };
    let lines = ["fr", "fr-CA, en;q=0.5", "de", "*", "en"];
    let shared = Arc::new(Shared::new(error_page_fn(default_error_page, ()), None, String::new()));
    assert!(shared.locales.is_none() && shared.layout_reads.is_empty());
    let none = draw(&shared, None).await;
    assert!(String::from_utf8_lossy(&none.1).contains("<h1>"), "the default error page");
    for asked in lines {
        assert_eq!(draw(&shared, Some(asked)).await, none, "{asked}");
    }
    let mut with_locales = Shared::new(error_page_fn(default_error_page, ()), None, String::new());
    with_locales.locales = Some(ErrorMsg::LOCALES);
    let with_locales = Arc::new(with_locales);
    assert_ne!(draw(&with_locales, Some("fr")).await, draw(&with_locales, None).await, "a reader is seen");
}

#[test]
fn error_page_uses_the_original_target_and_nonce_after_dispatch() {
    use crate::page::{default_error_page, error_page_fn, Asked, RequestPage, Shared};
    use crate::security::NonceSlot;
    let shared = std::sync::Arc::new(Shared::new(error_page_fn(default_error_page, ()), None, String::new()));
    let signal = crate::Signal::for_app(shared.clone(), crate::extract::BODY_LIMIT);
    let nonce = NonceSlot::default();
    let mut req = Request::head("/original?part=two").body(Body::empty()).unwrap();
    let mut page = RequestPage::read(&req, Some(nonce.clone()));
    let asked = Asked::new(&req, &shared, &mut page, &signal);
    *req.uri_mut() = "/changed".parse().unwrap();
    *req.method_mut() = http::Method::GET;
    req.extensions_mut().insert(NonceSlot::default());
    drop(req);
    let parts = asked.parts(&shared);
    assert_eq!(parts.uri, "/original?part=two");
    assert_eq!(parts.method, http::Method::HEAD);
    assert!(std::ptr::eq(parts.extensions.get::<NonceSlot>().unwrap().get(), nonce.get()));
}

#[test]
fn an_error_page_without_layout_reads_does_not_keep_a_forwarded_layout_starter() {
    use crate::layout::StartHere;
    use crate::page::{default_error_page, error_page_fn, Asked, RequestPage, Shared};

    let app = || std::sync::Arc::new(Shared::new(error_page_fn(default_error_page, ()), None, String::new()));
    let mut req = Request::new(Body::empty());
    req.extensions_mut().insert(StartHere::new(app(), None));
    let receiving = app();
    let signal = crate::Signal::for_app(receiving.clone(), crate::extract::BODY_LIMIT);
    let mut page = RequestPage::read(&req, Some(crate::security::NonceSlot::default()));
    let parts = Asked::new(&req, &receiving, &mut page, &signal).parts(&receiving);
    assert!(parts.extensions.get::<StartHere>().is_none());
}

async fn render_error_with_policy(page: Box<crate::page::ErrorPage>, failure: Failure) -> crate::response::Response {
    use crate::page::{Asked, RequestPage, Shared};
    let shared = std::sync::Arc::new(Shared::new(page, None, String::new()));
    let signal = crate::Signal::for_app(shared.clone(), crate::extract::BODY_LIMIT);
    let req = Request::new(Body::empty());
    let mut page = RequestPage::read(&req, Some(crate::security::NonceSlot::default()));
    let asked = Asked::new(&req, &shared, &mut page, &signal);
    crate::page::error_page(&shared, asked, failure).await
}

#[tokio::test]
async fn error_page_policy_uses_only_its_own_observation() {
    use crate::cache::{self, Seen, Unrepeatable};
    use crate::form::DREW_KEY;
    use crate::http::header;

    for (observed, control, expected) in [
        (false, "public, max-age=60", "public, max-age=60"),
        (true, "public, max-age=60", "private, no-cache"),
        (true, "private, no-store, max-age=60", "private, no-store"),
    ] {
        let page = crate::page::error_page_fn(
            move |_: Failure, req: Req| async move {
                if observed {
                    // Observe a marker in a nonfinal poll without making a key or rendering any
                    // per-request data.
                    DREW_KEY.set(true);
                    tokio::task::yield_now().await;
                }
                let mut res = req.test_page("Missing", "Constant error content")?;
                let headers = res.headers_mut();
                headers.insert(header::CACHE_CONTROL, http::HeaderValue::from_static(control));
                headers.insert("cdn-cache-control", http::HeaderValue::from_static("max-age=60"));
                headers.insert(header::ETAG, http::HeaderValue::from_static("\"constant\""));
                Ok(res)
            },
            (),
        );
        let before = DREW_KEY.replace(true);
        let mut res = render_error_with_policy(page, Failure::NotFound).await;
        assert!(DREW_KEY.replace(before));
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        assert_eq!(res.headers()["x-robots-tag"], "noindex");
        assert_eq!(res.extensions().get::<Unrepeatable>().is_some(), observed);

        cache::settle(&mut res, Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false }, "", true);
        assert_eq!(res.headers()[header::CACHE_CONTROL], expected);
        for name in [header::ETAG.as_str(), "cdn-cache-control"] {
            assert_eq!(res.headers().contains_key(name), !observed, "{name}");
        }
    }
}

#[tokio::test]
async fn the_router_settles_the_error_pages_own_observation() {
    use crate::http::header;

    for observed in [false, true] {
        let table = Table::new().route("/busy", get(|| async { StatusCode::TOO_MANY_REQUESTS }));
        let router = App::new(Routes::from(table))
            .error_page(
                move |_: Failure, req: Req| async move {
                    let mut res = req.test_page("Busy", "Constant error content")?;
                    if observed {
                        crate::form::DREW_KEY.set(true);
                    }
                    res.headers_mut().insert(header::CACHE_CONTROL, http::HeaderValue::from_static("private, no-cache"));
                    res.headers_mut().insert("cdn-cache-control", http::HeaderValue::from_static("max-age=60"));
                    res.headers_mut().insert(header::ETAG, http::HeaderValue::from_static("\"constant\""));
                    Ok(res)
                },
                (),
            )
            .router();
        let req = Request::get("/busy").header("accept", "text/html").body(Body::empty()).unwrap();
        let res = router.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache");
        assert_eq!(res.headers().contains_key(header::ETAG), !observed);
        assert_eq!(res.headers().contains_key("cdn-cache-control"), !observed);
    }
}

#[tokio::test]
async fn error_page_refusal_keeps_the_observation_on_its_fallback() {
    use crate::cache::{self, Unrepeatable, Unshared};
    use crate::form::DREW_KEY;
    use crate::http::header;

    struct Refuses;
    impl crate::extract::FromRequestParts<()> for Refuses {
        type Rejection = StatusCode;

        async fn from_request_parts(_: &mut http::request::Parts, _: &()) -> Result<Self, Self::Rejection> {
            DREW_KEY.set(true);
            Err(StatusCode::FORBIDDEN)
        }
    }

    let page = crate::page::error_page_fn(|_: Failure, _: Refuses| async { unreachable!() }, ());
    let before = DREW_KEY.get();
    let mut res = render_error_with_policy(page, Failure::CrossSite).await;
    DREW_KEY.set(before);
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers()["x-robots-tag"], "noindex");
    assert!(res.extensions().get::<Unshared>().is_some());
    assert!(res.extensions().get::<Unrepeatable>().is_some());
    cache::settle_refused(&mut res);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache");
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "The page could not be shown.");
}

/// A failure that becomes the error page keeps what the handler and the middleware said besides
/// the body (a request id, `Retry-After`, every `Server-Timing` value, what it varies on beside
/// what the error page does), in every mode; the error page's own type and `Cache-Control` win.
#[tokio::test]
async fn the_error_page_keeps_the_headers_of_the_failure_it_replaces() {
    use crate::http::header;
    async fn must_sign_in() -> crate::Result<&'static str> {
        Err(crate::Refused::sign_in(&caller_url::SignIn))?;
        Ok("never")
    }
    let routes = Table::new()
        .route(
            "/busy",
            get(|| async {
                (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "30"), (header::CONTENT_TYPE, "text/x-old")])
            }),
        )
        .route("/mine", get(must_sign_in));
    let router = App::new(Routes::from(routes)).error_page(test_error_page, ()).middleware(Stamp).router();
    for mode in [None, Some("nav")] {
        for (uri, flood, status, retry) in
            [("/nope", false, 404, None), ("/busy", false, 429, Some("30")), ("/nope", true, 429, Some("7"))]
        {
            let mut req = Request::get(uri).header("accept", "text/html");
            if let Some(mode) = mode {
                req = req.header("corten", mode);
            }
            if flood {
                req = req.header("x-flood", "1");
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            let at = format!("{mode:?} {uri} flood={flood}");
            assert_eq!(res.status().as_u16(), status, "{at}");
            let headers = res.headers();
            assert_eq!(headers["x-request-id"], "r-1", "{at}");
            let timing: Vec<_> = headers.get_all("server-timing").iter().collect();
            assert_eq!(timing, ["app;dur=1", "db;dur=2"], "{at}");
            let vary: Vec<_> = headers.get_all(header::VARY).iter().flat_map(|v| v.to_str().unwrap().split(", ")).collect();
            assert!(vary.contains(&"origin") && vary.contains(&"corten"), "{at}: {vary:?}");
            assert_eq!(headers.get(header::RETRY_AFTER).map(|v| v.to_str().unwrap()), retry, "{at}");
            assert!(headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"), "{at}: {headers:?}");
            assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{at}: an error page is never shared");
            let body = res.into_body().collect().await.unwrap().to_bytes();
            assert!(String::from_utf8_lossy(&body).contains("<h1>"), "{at}: the error page");
        }
        // A refusal that sends the caller to sign in keeps them too, and varies on both, once each.
        let mut req = Request::get("/mine").header("accept", "text/html");
        if let Some(mode) = mode {
            req = req.header("corten", mode);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(
            (res.status(), &res.headers()[header::LOCATION]),
            (StatusCode::SEE_OTHER, &"/sign-in".parse().unwrap()),
            "{mode:?}"
        );
        assert_eq!(res.headers()["x-request-id"], "r-1", "{mode:?}");
        let vary: Vec<_> = res.headers().get_all(header::VARY).iter().flat_map(|v| v.to_str().unwrap().split(", ")).collect();
        assert_eq!(vary.iter().filter(|v| **v == "origin").count(), 1, "{mode:?}: {vary:?}");
        assert_eq!(vary.iter().filter(|v| **v == "corten").count(), 1, "{mode:?}: {vary:?}");
    }
}

/// Every cookie of a failure goes out with the error page, beside those the page sets: the removal
/// of the notice it was sent, and one of its own, which comes last, so a browser keeps the page's
/// where both set the same cookie. Any other header the page sets takes the failure's place.
#[tokio::test]
async fn the_error_page_keeps_the_cookies_of_the_failure_beside_its_own() {
    use crate::security::cookie::SetCookie;
    async fn page(_: Failure, req: Req) -> HtmlResult {
        let page = req.test_page_for("Error", html! { <p>"gone"</p> })?;
        let mut page = page.with_cookie(SetCookie::new("seen", "page"));
        page.headers_mut().insert("server-timing", HeaderValue::from_static("page;dur=1"));
        Ok(page)
    }
    struct Ends;
    impl crate::Middleware for Ends {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            for cookie in [SetCookie::remove("session"), SetCookie::new("seen", "failure")] {
                res.headers_mut().append(header::SET_COOKIE, cookie.header());
            }
            for timing in ["app;dur=1", "db;dur=2"] {
                res.headers_mut().append("server-timing", HeaderValue::from_static(timing));
            }
            res
        }
    }
    let router = App::new(Routes::from(Table::new())).error_page(page, ()).middleware(Ends).router();
    let notice = &*format!("__Host-corten-notice=p={}&m=Item+deleted.", crate::page::path_key("/nope"));
    for (mode, sent) in [(None, None), (None, Some(notice)), (Some("nav"), Some(notice)), (Some("page"), Some(notice))] {
        let mut req = Request::get("/nope").header("accept", "text/html");
        if let Some(mode) = mode {
            req = req.header("corten", mode);
        }
        if let Some(cookie) = sent {
            req = req.header("cookie", cookie);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let set: Vec<_> = res.headers().get_all(header::SET_COOKIE).iter().map(|c| c.to_str().unwrap()).collect();
        let named: Vec<_> = set.iter().map(|cookie| cookie.split(';').next().unwrap()).collect();
        let mut expected = vec!["session=", "seen=failure"];
        expected.extend(sent.map(|_| "__Host-corten-notice="));
        expected.push("seen=page");
        assert_eq!(named, expected, "{mode:?} {sent:?}");
        let timing: Vec<_> = res.headers().get_all("server-timing").iter().collect();
        assert_eq!(timing, ["page;dur=1"], "{mode:?} {sent:?}");
    }
}

/// The error page is drawn in the language the request asked for, as the page it replaces would
/// have been: its `Req` reads the `Accept-Language` the request came with, in every mode.
#[tokio::test]
async fn the_error_page_is_in_the_language_asked_for() {
    crate::i18n::messages! { struct ErrorMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    async fn in_lang(_: Failure, req: Req) -> HtmlResult {
        let lang = req.lang();
        req.test_page("Not found", html! { <p>"in "{lang}</p> })
    }
    let router = App::new(Routes::from(Table::new())).error_page(in_lang, ()).messages::<ErrorMsg>().router();
    for mode in [None, Some("nav")] {
        for (asked, lang) in [("fr-CA, en;q=0.5", "fr"), ("en", "en"), ("de", "en")] {
            let mut req = Request::get("/nope").header("accept", "text/html").header("accept-language", asked);
            if let Some(mode) = mode {
                req = req.header("corten", mode);
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
            let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
            assert!(body.contains(&format!("<p>in {lang}</p>")), "{mode:?} {asked}: {body}");
            if mode.is_none() {
                assert!(body.contains(&format!(r#"<html lang="{lang}">"#)), "{asked}: {body}");
            }
        }
    }
}

/// The `Vary` each HTML answer leaves `Req` with, before the app's own stage settles the language
/// (which would hide a page sent with the fixed line, as a page that reads its locale is named
/// there again): a page ends with what [`Req::vary`] says of the request, a patch and a refused
/// form's patch with the fixed line, even in an app whose pages vary on `Accept-Language`, and
/// each with one line.
#[tokio::test]
async fn a_page_varies_as_its_request_does_and_a_patch_as_every_patch_does() {
    use crate::i18n::Messages as _;
    use crate::page::{default_error_page, error_page_fn, Shared};
    use std::sync::Arc;
    crate::i18n::messages! { struct VaryMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    let req = |locales: bool, mode: Option<&'static str>| {
        let mut shared = Shared::new(error_page_fn(default_error_page, ()), None, String::new());
        if locales {
            shared.locales = Some(VaryMsg::LOCALES);
        }
        let mut req = Request::post("/").header("accept-language", "fr");
        if let Some(mode) = mode {
            req = req.header("corten", mode);
        }
        let (mut parts, ()) = req.body(()).unwrap().into_parts();
        parts.extensions.insert(crate::Signal::for_app(Arc::new(shared), 0));
        async move { <Req as crate::extract::FromRequestParts<()>>::from_request_parts(&mut parts, &()).await.unwrap() }
    };
    let vary = |res: &Response| {
        res.headers().get_all(http::header::VARY).iter().map(|v| v.to_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    // Reads no locale, so only `App::messages` makes it vary on the language.
    let page = |req: &Req| {
        let doc = html! {
            <html>
                <head>
                    <title>"A"</title>
                    <Corten />
                </head>
                <body><main>"a"</main></body>
            </html>
        };
        req.page::<ForOne>(doc).unwrap().0
    };
    let language = ["corten, accept, accept-language"];
    let fixed = ["corten, accept"];
    for mode in [None, Some("nav")] {
        assert_eq!(vary(&page(&req(true, mode).await)), language, "{mode:?}: with messages");
        let chosen = req(true, mode).await;
        chosen.set_locale(crate::i18n::Locale::of(VaryMsg::for_locale("fr")));
        assert_eq!(vary(&page(&chosen)), fixed, "{mode:?}: a locale the URL chose");
        assert_eq!(vary(&page(&req(false, mode).await)), fixed, "{mode:?}: nothing read");
        let read = req(false, mode).await;
        let _: VaryMsg = read.t();
        assert_eq!(vary(&page(&read)), language, "{mode:?}: messages read");
    }
    for locales in [true, false] {
        let action = req(locales, Some("action")).await;
        let res = action
            .patch_or_with::<ForOne, crate::Patches, _, _, _, _>(
                |action| async move { action.patch(html! { <p id={MsgId}>"saved"</p> }) },
                || async { unreachable!("an action draws its patch") },
            )
            .await
            .unwrap();
        assert_eq!(vary(&res.0), fixed, "a patch, messages {locales}");
        let action = req(locales, Some("action")).await;
        let mut errors = crate::Errors::new();
        errors.refuse(crate::Refusal::Conflict, "moved on");
        let res = action
            .invalid_with::<ForOne, crate::Patches, _, _, _, _>(
                &errors,
                |form| async move { form.draw(html! { <p id={MsgId}>"refused"</p> }) },
                || async { unreachable!("an action draws its patch") },
            )
            .await
            .unwrap();
        assert_eq!(vary(&res.0), fixed, "a refused form's patch, messages {locales}");
    }
}

#[tokio::test]
async fn the_app_renders_the_page_s_document_without_an_unused_nonce() {
    let (status, headers, body) = call(app(routes(), None), "GET", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["vary"], PAGE_VARY);
    assert!(body.starts_with(r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">"#), "{body}");
    assert!(body.contains(r#"<title>A &amp; B</title><meta name="description" content="About A" data-corten-head>"#));
    assert!(body.contains(&format!(r#"<script type="module" src="{}"></script>"#, runtime_path())));
    assert!(!body.contains("modulepreload"), "a page without handlers preloads no scripts");
    assert!(body.contains("<p>&lt;script&gt;</p>"), "page text is escaped");
    assert!(!body.contains("nonce"), "the page did not ask for a nonce");
}

#[tokio::test]
async fn navigation_returns_title_head_tags_and_page_only() {
    let (_, headers, body) = call(app(routes(), None), "GET", Some("nav")).await;
    assert_eq!(headers["corten-page"], "1");
    assert!(body.starts_with(r#"<title>A &amp; B</title><meta name="description" content="About A" data-corten-head><p>"#));
    assert!(!body.contains("<html"), "{body}");
}

#[cfg(feature = "json")]
#[derive(crate::json::ToJson)]
struct Data {
    text: &'static str,
}

#[cfg(feature = "json")]
#[tokio::test]
async fn screen_is_html_for_browsers_and_json_for_data_clients() {
    let router = app(
        Table::new().route(
            "/",
            get(|req: Req| async move {
                let data = Data { text: "<b>" };
                req.screen::<ForOne, AnyAnswer, _>(
                    &data,
                    Shell { req: &req, title: "A & B", head: "", children: demo(data.text) },
                )
            }),
        ),
        None,
    );
    let browser = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
    let (_, headers, body) = call_with(router.clone(), "GET", "/", None, Some(browser)).await;
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    assert!(body.starts_with("<!DOCTYPE html>"));
    let (_, headers, body) = call_with(router.clone(), "GET", "/", Some("nav"), Some("application/json")).await;
    assert_eq!(headers["corten-page"], "1", "the runtime's mode header wins over Accept");
    assert!(body.starts_with("<title>"));
    let (status, headers, body) = call_with(router, "GET", "/", None, Some("application/json; charset=utf-8")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "application/json");
    assert_eq!(headers["vary"], PAGE_VARY);
    assert_eq!(body, r#"{"title":"A & B","data":{"text":"<b>"}}"#);
}

#[cfg(feature = "json")]
#[derive(crate::json::ToJson)]
struct Recorded {
    text: String,
}

/// A screen answered as JSON records its data's size on the thread, as `json::to_vec` does, so the
/// next such answer starts from it.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_screen_answered_as_json_records_its_datas_size() {
    let router = app(
        Table::new().route(
            "/",
            get(|req: Req| async move {
                let data = Recorded { text: "x".repeat(1_000) };
                req.screen::<ForOne, AnyAnswer, _>(&data, Shell { req: &req, title: "T", head: "", children: demo("") })
            }),
        ),
        None,
    );
    assert_eq!(crate::json::start_size::<Recorded>(), 128);
    let (status, _, body) = call_with(router, "GET", "/", None, Some("application/json")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.len(), r#"{"title":"T","data":}"#.len() + 1_011);
    assert_eq!(crate::json::start_size::<Recorded>(), 1_011 + 1_011 / 8);
}

/// A page without data answers a data client's `GET` or `HEAD` with the document only when its
/// `Accept` admits `text/html`; otherwise with 406 as Problem Details, the form its failures take
/// (#3525). The most specific range that names HTML decides.
#[tokio::test]
async fn a_page_without_data_answers_a_data_client_with_the_document_only_if_it_accepts_html() {
    let router = app(routes(), None);
    let refused = [
        "application/json",
        "application/json; charset=utf-8",
        "application/json, text/html;q=0",
        "application/json, text/*;q=0, */*",
        "application/json, */*;q=0",
        "application/json, text/html;q=0, */*",
        "application/json, image/*, text/plain",
        "application/json, text/html;q=x",
        "application/json, text/html;level=1",
        "application/json, text/html;charset=iso-8859-1",
        "application/json, text/html;level=1, text/*;q=0",
        "application/json, text/html, text/html;charset=utf-8;q=0",
        "application/json, text/*;charset=iso-8859-1, */*;q=0",
        "application/json, */*;level=1",
        "application/json, text/html; charset = utf-8",
        "application/json, text/html;charset=\"utf-8",
        "application/json, text/html;charset=utf-8 x",
        "application/json, text/html; charset=utf-8 q=0.5, */*;q=0",
        "application/json, text/html;charset=\"utf-8\"x",
    ];
    for accept in refused {
        for method in ["GET", "HEAD"] {
            let (status, headers, body) = call_with(router.clone(), method, "/", None, Some(accept)).await;
            assert_eq!(status, StatusCode::NOT_ACCEPTABLE, "{method} {accept}: {body}");
            assert_eq!(headers["content-type"], "application/problem+json", "{method} {accept}");
            // Like every failure, no cache may reuse it without asking again.
            assert_eq!(headers["cache-control"], "private, no-cache", "{method} {accept}");
            if method == "GET" {
                assert!(body.contains(r#""status":406"#), "{accept}: {body}");
                assert!(body.contains("text/html"), "the detail says what to ask for: {body}");
            } else {
                assert!(body.is_empty(), "{accept}: {body}");
            }
        }
    }
    let admitted = [
        "application/json, text/html",
        "application/json,text/html;q=0.1",
        "application/json, text/*",
        "application/json, */*",
        "application/json, */*;q=0.01, text/plain",
        "application/json, text/*;q=0, text/html",
        "application/json, TEXT/HTML;CHARSET=UTF-8",
        "application/json, Text/Html",
        "application/json, text/html; charset=\"utf-8\"",
        "application/json, text/html;level=1, text/*",
        "application/json, text/html;q=0, text/html;charset=utf-8",
        "application/json, text/html;charset=utf-8;q=0.5, */*;q=0",
        "application/json, text/html;",
        "application/json, text/html; charset=\"utf\\-8\"",
        "application/json, text/*;charset=utf-8, text/*;q=0",
        "application/json, */*;charset=utf-8;q=0.2, */*;q=0",
    ];
    for accept in admitted {
        let (status, headers, body) = call_with(router.clone(), "GET", "/", None, Some(accept)).await;
        assert_eq!(status, StatusCode::OK, "{accept}: {body}");
        assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"), "{accept}");
        assert!(body.starts_with("<!DOCTYPE html>"), "{accept}: {body}");
        let (status, headers, body) = call_with(router.clone(), "HEAD", "/", None, Some(accept)).await;
        assert_eq!(status, StatusCode::OK, "HEAD {accept}");
        assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"), "HEAD {accept}");
        assert!(body.is_empty(), "HEAD {accept}: {body}");
    }
    // A browser's request is unchanged.
    let (status, _, body) = call_with(router, "GET", "/", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.starts_with("<!DOCTYPE html>"));
}

/// The refusal follows the client's own `Accept`: a handler that sets `req.mode` itself, to data
/// or away from it, gets the document (#3525).
#[tokio::test]
async fn a_handler_that_sets_the_mode_itself_gets_the_document() {
    let router = app(
        Table::new()
            .route(
                "/to-data",
                get(|mut req: Req| async move {
                    req.mode = crate::Mode::Data;
                    req.page::<ForOne>(Shell { req: &req, title: "Data", head: "", children: demo("") })
                }),
            )
            .route(
                "/to-document",
                get(|mut req: Req| async move {
                    req.mode = crate::Mode::Document;
                    req.page::<ForOne>(Shell { req: &req, title: "Doc", head: "", children: demo("") })
                }),
            ),
        None,
    );
    for (path, accept) in [("/to-data", "text/plain"), ("/to-document", "application/json")] {
        let (status, headers, body) = call_with(router.clone(), "GET", path, None, Some(accept)).await;
        assert_eq!(status, StatusCode::OK, "{path} {accept}: {body}");
        assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"), "{path}");
    }
}

/// A page answered at a failure's status gives a data client that takes no HTML that failure, at
/// that status, as Problem Details; a write's own page goes to it as the document, as the write has
/// happened (#3525).
#[tokio::test]
async fn a_data_client_gets_a_failure_page_as_its_failure_and_a_writes_page_as_the_document() {
    let router = app(
        Table::new()
            .route(
                "/",
                get(|req: Req| async move {
                    req.page_with_status::<ForOne>(
                        StatusCode::NOT_FOUND,
                        Shell { req: &req, title: "Gone", head: "", children: demo("") },
                    )
                })
                .post(|req: Req| async move {
                    req.page::<ForOne>(Shell { req: &req, title: "Saved", head: "", children: demo("") })
                }),
            )
            .route(
                "/down",
                get(|req: Req| async move {
                    req.page_with_status::<ForOne>(
                        StatusCode::SERVICE_UNAVAILABLE,
                        Shell { req: &req, title: "Down", head: "", children: demo("") },
                    )
                }),
            ),
        None,
    );
    let (status, headers, body) = call_with(router.clone(), "GET", "/down", None, Some("application/json")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(headers["content-type"], "application/problem+json");
    assert!(body.contains(r#""status":503"#), "{body}");
    let (status, headers, body) = call_with(router.clone(), "GET", "/", None, Some("application/json")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(headers["content-type"], "application/problem+json");
    assert!(body.contains(r#""status":404"#), "{body}");
    let (status, headers, body) = call_with(router.clone(), "GET", "/", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    let (status, headers, body) = call_with(router, "POST", "/", None, Some("application/json")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    assert!(body.starts_with("<!DOCTYPE html>"), "{body}");
}

/// Outside `corten dev`, a handler's own error keeps its message out of the error page: only the
/// debug build's errors about the app's code (above) keep theirs.
#[tokio::test]
async fn a_handlers_error_keeps_its_message_off_the_page_outside_dev() {
    let page = |_: Req| async { Err::<Response, _>(Error::new("database password wrong")) };
    let panics = || async {
        if true {
            panic!("the vault key is 1234")
        } else {
            "never"
        }
    };
    let rejects = |Num(n): Num<u32>| async move { n.to_string() };
    let html = Some("text/html");
    for dev in [true, false] {
        let routes = Table::new().route("/", get(page)).route("/panic", get(panics)).route("/n/{n}", get(rejects));
        let router = App::new(Routes::from(routes)).dev(dev).error_page(test_error_page, ()).router();
        for mode in [None, Some("nav")] {
            let (status, _, body) = call_with(router.clone(), "GET", "/", mode, html).await;
            assert_eq!(status, 500, "{body}");
            assert_eq!(body.contains("database password wrong"), dev, "dev {dev} {mode:?}: {body}");
            let (status, _, body) = call_with(router.clone(), "GET", "/panic", mode, html).await;
            assert_eq!(status, 500, "{body}");
            assert_eq!(body.contains("the vault key"), dev, "a panic, dev {dev} {mode:?}: {body}");
            let (status, _, body) = call_with(router.clone(), "GET", "/n/abc", mode, html).await;
            assert_eq!(status, 400, "{body}");
            assert_eq!(body.contains("Invalid URL"), dev, "a rejection, dev {dev} {mode:?}: {body}");
        }
    }
}

/// An error page that fails too (the same unlisted component in the layout) is plain text, which
/// in a debug build keeps what the page's failure says about the app's code, and nothing else.
#[cfg(debug_assertions)]
#[tokio::test]
async fn an_error_page_that_fails_keeps_the_pages_detail_about_the_apps_code_in_its_text() {
    async fn broken(_: Failure, _: Req) -> HtmlResult {
        Err(Error::new("the error page broke"))
    }
    let routes = Table::new()
        .route(
            "/",
            get(|| async {
                Err::<Response, _>(crate::page::unserved(false, "the page draws Meter, which the app does not list".into()))
            }),
        )
        .route("/secret", get(|| async { Err::<Response, _>(Error::new("database password wrong")) }));
    let router = App::new(Routes::from(routes)).dev(false).error_page(broken, ()).router();
    let (status, headers, body) = call_with(router.clone(), "GET", "/", None, Some("text/html")).await;
    assert_eq!(status, 500, "{body}");
    assert!(body.starts_with("The page could not be shown.") && body.contains("the page draws Meter"), "{body}");
    // A data client gets Problem Details in its place, so it varies as the page would (#3532).
    assert_eq!(mode_and_accept(&headers), (1, 1), "{headers:?}");
    let (status, _, body) = call_with(router, "GET", "/secret", None, Some("text/html")).await;
    assert_eq!((status.as_u16(), body.as_str()), (500, "The page could not be shown."));
}

fn failing() -> Table {
    Table::new()
        .route("/", get(|| async { Err::<Response, _>(Error::new("database is down")) }))
        .route("/missing", get(|| async { Err::<Response, _>(Error::status(StatusCode::NOT_FOUND)) }))
        .route("/forbidden", get(|| async { Err::<Response, _>(Error::status(StatusCode::FORBIDDEN)) }))
}

#[tokio::test]
async fn errors_render_in_the_shell_for_each_mode_without_leaking_the_message() {
    let (status, headers, body) = call(app(failing(), None), "GET", None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    assert!(body.contains("<title>Something went wrong</title>"), "{body}");
    assert_eq!(headers["x-robots-tag"], "noindex", "search engines skip every error page");
    assert!(!body.contains("database"), "the error message stays in the log");
    let (_, headers, body) = call(app(failing(), None), "GET", Some("nav")).await;
    assert_eq!(headers["corten-page"], "1");
    assert!(body.starts_with("<title>Something went wrong</title>"));
    let (_, headers, body) = call_with(app(failing(), None), "GET", "/", None, Some("application/json")).await;
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(body, r#"{"title":"Internal Server Error","status":500}"#, "the message stays in the log");
    let (status, _, body) = call_with(app(failing(), None), "GET", "/missing", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("<title>Not found</title>"));
}

/// A page route's failure is the error page for a browser and Problem Details for a data client,
/// chosen by the `corten` header and `Accept`, so both say so in `Vary` (RFC 9110, 12.5.5): a
/// handler's 404 and 500, an unknown URL's 404 and the 406 a page without data gives a data client
/// (#3532).
#[tokio::test]
async fn a_data_clients_failure_varies_as_the_browsers_error_page_does() {
    let vary =
        |headers: &http::HeaderMap| headers.get_all("vary").iter().map(|v| v.to_str().unwrap().to_owned()).collect::<Vec<_>>();
    let failing = || app(failing(), None);
    for (router, path, status) in [
        (failing(), "/missing", StatusCode::NOT_FOUND),
        (failing(), "/", StatusCode::INTERNAL_SERVER_ERROR),
        (failing(), "/nowhere", StatusCode::NOT_FOUND),
        (app(routes(), None), "/", StatusCode::NOT_ACCEPTABLE),
    ] {
        let (got, headers, body) = call_with(router.clone(), "GET", path, None, Some("application/json")).await;
        assert_eq!(got, status, "{path}: {body}");
        assert_eq!(headers["content-type"], "application/problem+json", "{path}");
        assert_eq!(headers["cache-control"], "private, no-cache", "{path}");
        assert_eq!(vary(&headers), [PAGE_VARY], "{path}");
        if status != StatusCode::NOT_ACCEPTABLE {
            let (got, headers, body) = call_with(router, "GET", path, None, Some("text/html")).await;
            assert_eq!(got, status, "{path}: {body}");
            assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"), "{path}");
            assert_eq!(vary(&headers), [PAGE_VARY], "{path}");
        }
    }
    // A failure that brought its own `Vary` keeps it, with the page's names beside it.
    let own = app(
        Table::new().route(
            "/own",
            get(|| async { (StatusCode::NOT_FOUND, [(http::header::VARY, "Cookie, Accept")], "gone").into_response() }),
        ),
        None,
    );
    let (status, headers, body) = call_with(own, "GET", "/own", None, Some("application/json")).await;
    assert_eq!(
        (status, headers["content-type"].to_str().unwrap()),
        (StatusCode::NOT_FOUND, "application/problem+json"),
        "{body}"
    );
    let names: Vec<String> =
        vary(&headers).iter().flat_map(|line| line.split(", ").map(str::to_ascii_lowercase).collect::<Vec<_>>()).collect();
    assert!(names.starts_with(&["cookie".into(), "accept".into()]), "{names:?}");
    assert_eq!(names.iter().filter(|name| *name == "corten" || *name == "accept").count(), 2, "{names:?}");
}

/// The names a failure's `Vary` lines give, in lower case.
fn vary_names(headers: &http::HeaderMap) -> Vec<String> {
    headers
        .get_all("vary")
        .iter()
        .flat_map(|line| line.to_str().unwrap().split(',').map(|name| name.trim().to_ascii_lowercase()).collect::<Vec<_>>())
        .collect()
}

/// A failure's `Vary` lines, as sent.
fn vary_lines(headers: &http::HeaderMap) -> Vec<&str> {
    headers.get_all("vary").iter().map(|line| line.to_str().unwrap()).collect()
}

/// How many times a failure's `Vary` names the mode header and `Accept`.
fn mode_and_accept(headers: &http::HeaderMap) -> (usize, usize) {
    let names = vary_names(headers);
    (names.iter().filter(|name| *name == "corten").count(), names.iter().filter(|name| *name == "accept").count())
}

/// A page route's failure names `corten, accept` in `Vary` exactly where those headers chose
/// between answers at its URL (#3532): Problem Details for a data client (asked for by `Accept`,
/// whatever unknown mode the `corten` header names), the error page for a browser and for the
/// runtime's navigation, the plain text a client that asks for neither is sent, and the redirect a
/// sign-in is, for a handler's failure, a rejection, a panic, the deadline, an unknown URL and a
/// refusal. A failure every client gets alike, one sent as it is or with a body that is not plain
/// text, names neither.
#[tokio::test]
async fn a_failure_names_corten_and_accept_where_they_chose_its_answer() {
    use crate::http::header::CONTENT_TYPE;
    async fn must_sign_in() -> crate::Result<&'static str> {
        Err(crate::Refused::sign_in(&caller_url::SignIn))?;
        Ok("never")
    }
    async fn panics() -> &'static str {
        if true {
            panic!("a page that panics")
        } else {
            "never"
        }
    }
    let routes = Table::new()
        .route("/missing", get(|| async { Err::<Response, _>(Error::status(StatusCode::NOT_FOUND)) }))
        .route("/rejected", get(|| async { (StatusCode::BAD_REQUEST, "no such page number") }))
        .route("/panic", get(panics))
        .route("/slow", get(std::future::pending::<&'static str>))
        .route("/mine", get(must_sign_in))
        .route(
            "/mine-varied",
            get(|| async {
                let mut res = crate::Refused::sign_in(&caller_url::SignIn).into_response();
                res.headers_mut().insert(http::header::VARY, http::HeaderValue::from_static("Accept, Cookie"));
                res
            }),
        )
        .route(
            "/as-is",
            get(|| async {
                let mut res = (StatusCode::NOT_FOUND, "gone").into_response();
                res.extensions_mut().insert(crate::page::AsIs);
                res
            }),
        )
        .route("/html", get(|| async { (StatusCode::NOT_FOUND, [(CONTENT_TYPE, "text/html")], "<p>gone</p>") }));
    let router =
        App::new(Routes::from(routes)).error_page(test_error_page, ()).deadline(std::time::Duration::from_millis(50)).router();
    let json = Some("application/json");
    for (path, status) in [("/missing", 404), ("/rejected", 400), ("/panic", 500), ("/slow", 503), ("/nowhere", 404)] {
        for (mode, accept, ty) in [
            (None, json, "application/problem+json"),
            (Some("data"), json, "application/problem+json"),
            (None, Some("text/html"), "text/html"),
            (Some("nav"), json, "text/html"),
            (None, Some("*/*"), if path == "/rejected" { "text/plain" } else { "text/html" }),
        ] {
            let at = format!("{path} {mode:?} {accept:?}");
            let (got, headers, body) = call_with(router.clone(), "GET", path, mode, accept).await;
            assert_eq!(got.as_u16(), status, "{at}: {body}");
            assert!(headers[CONTENT_TYPE].to_str().unwrap().starts_with(ty), "{at}: {headers:?}");
            assert_eq!(mode_and_accept(&headers), (1, 1), "{at}: {headers:?}");
        }
    }
    // A sign-in: a data client is told 401, a browser is sent to sign in, on the one line a page's
    // answer has rather than the redirect's `corten` and a line of its own for `accept`.
    for (accept, status) in [(json, 401), (Some("text/html"), 303), (None, 303)] {
        let (got, headers, _) = call_with(router.clone(), "GET", "/mine", None, accept).await;
        assert_eq!(got.as_u16(), status, "{accept:?}");
        assert_eq!(mode_and_accept(&headers), (1, 1), "{accept:?}: {headers:?}");
        if status == 303 {
            assert_eq!(vary_lines(&headers), ["corten, accept"], "{accept:?}");
        }
    }
    // A refusal that brought its own `Vary` adds only the names that line lacks, once each.
    for (accept, status) in [(json, 401), (Some("text/html"), 303)] {
        let (got, headers, _) = call_with(router.clone(), "GET", "/mine-varied", None, accept).await;
        assert_eq!(got.as_u16(), status, "{accept:?}");
        assert_eq!(mode_and_accept(&headers), (1, 1), "{accept:?}: {headers:?}");
        assert_eq!(vary_names(&headers).iter().filter(|name| *name == "cookie").count(), 1, "{accept:?}: {headers:?}");
        if status == 303 {
            assert_eq!(vary_lines(&headers), ["corten, accept", "Cookie"], "{accept:?}");
        }
    }
    // Sent as it is, and a body that is not plain text: every client's.
    for (path, ty) in [("/as-is", "text/plain"), ("/html", "text/html")] {
        for (mode, accept) in [(None, json), (None, Some("text/html")), (Some("nav"), None), (None, Some("*/*"))] {
            let at = format!("{path} {mode:?} {accept:?}");
            let (got, headers, body) = call_with(router.clone(), "GET", path, mode, accept).await;
            assert_eq!(got, StatusCode::NOT_FOUND, "{at}: {body}");
            assert!(headers[CONTENT_TYPE].to_str().unwrap().starts_with(ty), "{at}: {headers:?}");
            assert_eq!(mode_and_accept(&headers), (0, 0), "{at}: {headers:?}");
        }
    }
}

/// A redirect the error page gives (`Req::redirect`, `Req::moved`) names `corten, accept`, since a
/// data client gets Problem Details in its place (#3532), on the one line a page's answer has in
/// place of the redirect's `corten`. A page of its own is not looked through: `Req::page` names
/// both, and one the app made without a `Vary` goes out as it made it. A data client's failure
/// names them once.
#[tokio::test]
async fn a_redirect_from_the_error_page_names_corten_and_accept() {
    use crate::http::header::CONTENT_TYPE;
    let routes = || Table::new().route("/missing", get(|| async { Err::<Response, _>(Error::status(StatusCode::NOT_FOUND)) }));
    let redirects = App::new(Routes::from(routes()))
        .error_page(|_: Failure, req: Req| async move { req.redirect(&caller_url::SignIn) }, ())
        .router();
    let moves = App::new(Routes::from(routes()))
        .error_page(|_: Failure, req: Req| async move { req.moved(&caller_url::SignIn) }, ())
        .router();
    let bare = App::new(Routes::from(routes()))
        .error_page(
            |_: Failure| async {
                let res = (StatusCode::OK, [(CONTENT_TYPE, "text/html; charset=utf-8")], "<p>gone</p>").into_response();
                Ok::<_, Error>(crate::answer::HtmlResponse::new(res))
            },
            (),
        )
        .router();
    for (router, status) in [(redirects, 303), (moves, 301), (bare, 404)] {
        let (got, headers, body) = call_with(router.clone(), "GET", "/missing", None, Some("text/html")).await;
        assert_eq!(got.as_u16(), status, "{body}");
        if status == 404 {
            assert_eq!(mode_and_accept(&headers), (0, 0), "{headers:?}");
        } else {
            assert_eq!(vary_lines(&headers), ["corten, accept"], "{status}: {headers:?}");
        }
        let (got, headers, body) = call_with(router, "GET", "/missing", None, Some("application/json")).await;
        assert_eq!((got, headers[CONTENT_TYPE].to_str().unwrap()), (StatusCode::NOT_FOUND, "application/problem+json"), "{body}");
        assert_eq!(mode_and_accept(&headers), (1, 1), "{status}: {headers:?}");
    }
}

#[tokio::test]
async fn page_failure_media_type_uses_the_whole_type_without_case() {
    for (content_type, converted) in [("Text/Plain; charset=utf-8", true), ("text/plain-x", false)] {
        let routes = Table::new().route(
            "/",
            get(move || async move {
                Response::builder()
                    .status(StatusCode::BAD_REQUEST)
                    .header("content-type", content_type)
                    .body(Body::from("bad input"))
                    .unwrap()
            }),
        );
        let router = app(routes, None);
        let (status, headers, body) = call_with(router, "GET", "/", None, Some("text/html")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        if converted {
            assert_eq!(headers["content-type"], "text/html; charset=utf-8");
            assert!(body.contains("<title>Something went wrong</title>"), "{body}");
        } else {
            assert_eq!(headers["content-type"], content_type);
            assert_eq!(body, "bad input");
        }
    }
}

#[tokio::test]
async fn error_page_keeps_the_resource_length_in_a_416_response() {
    for status in [StatusCode::RANGE_NOT_SATISFIABLE, StatusCode::BAD_REQUEST] {
        let routes = Table::new().route(
            "/",
            get(move || async move {
                Response::builder()
                    .status(status)
                    .header("content-type", "Text/Plain")
                    .header("content-range", "bytes */1234")
                    .body(Body::from("invalid range"))
                    .unwrap()
            }),
        );
        let (actual, headers, _) = call_with(app(routes, None), "GET", "/", None, Some("text/html")).await;
        assert_eq!(actual, status);
        assert_eq!(headers["content-type"], "text/html; charset=utf-8");
        assert_eq!(
            headers.get("content-range").map(|v| v.to_str().unwrap()),
            (status == StatusCode::RANGE_NOT_SATISFIABLE).then_some("bytes */1234")
        );
    }
}

#[tokio::test]
async fn an_extractor_rejection_gets_the_error_page_in_a_browser_and_its_text_in_dev() {
    let routes = || Table::new().route("/n/{n}", get(|Num(n): Num<u32>| async move { n.to_string() }));
    let html = Some("text/html,application/xhtml+xml");
    let (status, headers, body) = call_with(app(routes(), None), "GET", "/n/abc", None, html).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    assert!(body.contains("<title>Something went wrong</title>") && !body.contains("parse"), "{body}");
    let (_, headers, body) = call_with(app(routes(), None), "GET", "/n/abc", Some("nav"), None).await;
    assert_eq!(headers["corten-page"], "1", "a navigation swaps the error page in: {body}");
    // The whole page after a write (`fetch` sends `Accept: */*`): the explicit mode wins over Accept.
    for accept in ["*/*", "application/json"] {
        let (status, headers, body) = call_with(app(routes(), None), "GET", "/n/abc", Some("page"), Some(accept)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(headers.contains_key("corten-shell") && !headers.contains_key("corten-page"), "{headers:?}");
        assert!(body.contains("<title>Something went wrong</title>"), "{body}");
    }
    let (_, _, body) = call_with(App::new(Routes::from(routes())).dev(true).router(), "GET", "/n/abc", None, html).await;
    assert!(body.contains("<pre>Invalid URL"), "the default error page shows it: {body}");
    let (status, headers, body) = call_with(app(routes(), None), "GET", "/n/abc", None, Some("application/json")).await;
    assert_eq!((status, headers["content-type"].to_str().unwrap()), (StatusCode::BAD_REQUEST, "application/problem+json"));
    assert!(
        body.starts_with(r#"{"title":"Bad Request","status":400,"detail":"Invalid URL"#),
        "a data client gets the text as JSON: {body}"
    );
    let (_, _, body) = call_with(app(routes(), None), "GET", "/n/abc", None, None).await;
    assert!(body.starts_with("Invalid URL"), "so does a client that does not ask for HTML: {body}");
    let (_, _, body) = call_with(app(routes(), None), "GET", "/n/7", None, None).await;
    assert_eq!(body, "7", "a plain-text success is left alone");
}

#[tokio::test]
async fn dev_mode_shows_errors_and_reloads_pages_when_the_server_restarts() {
    let dev = || {
        App::new(Routes::from(failing().route("/ok", get(|req: Req| async move { req.test_page("ok", html! { "ok" }) }))))
            .dev(true)
    };
    let (_, _, body) = call(dev().router(), "GET", None).await;
    assert!(body.contains("<pre>database is down</pre>"), "{body}");

    let router = dev().router();
    let (_, _, page) = call_with(router.clone(), "GET", "/ok", None, None).await;
    let boot = meta_content(&page, "corten-dev").to_string();
    let res = router.clone().oneshot(Request::get("/corten/dev").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let mut body = res.into_body();
    let mut events = String::new();
    while !events.contains("\n\n") {
        events.push_str(std::str::from_utf8(&body.frame().await.unwrap().unwrap().into_data().unwrap()).unwrap());
    }
    // Each server start has its own boot id; the page compares it to the one it was served with.
    assert!(!boot.is_empty() && events.contains(&format!("data: {boot}\n")), "{events}");
    // The checks a developer needs, which a production page never loads.
    let (status, headers, script) = call_with(router.clone(), "GET", "/corten/dev.js", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "text/javascript; charset=utf-8");
    assert_eq!(headers["cache-control"], "no-store");
    // It imports the page's runtime by its URL, as there is no import map to name it.
    assert!(script.contains(&format!(r#"import {{ ready }} from "{}";"#, crate::runtime_path())), "{script}");
    // And the runtime's modules it imports, as written.
    for (path, export) in [
        ("/corten/on.js", "export function parseOn("),
        ("/corten/field.js", "export function field("),
        ("/corten/marks.js", "export const WHOLE_ONLY ="),
    ] {
        let (status, headers, script) = call_with(router.clone(), "GET", path, None, None).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers["content-type"], "text/javascript; charset=utf-8", "{path}");
        assert!(script.contains(export), "{path}: {script}");
    }

    let prod = App::new(Routes::from(failing())).dev(false).router();
    let (_, _, body) = call(prod.clone(), "GET", None).await;
    assert!(!body.contains("database") && !body.contains("corten-dev"));
    for path in ["/corten/dev", "/corten/dev.js", "/corten/on.js", "/corten/field.js", "/corten/marks.js"] {
        let (status, _, _) = call_with(prod.clone(), "GET", path, None, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn unknown_urls_and_methods_get_the_error_page_and_the_app_can_replace_it() {
    let (status, _, body) = call_with(app(routes(), Some("ada")), "GET", "/nope", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("<title>Not found</title>") && body.contains(">home</a>"), "in the shell: {body}");
    // A method the app implements and the route lacks keeps the route's `Allow`; one no route has
    // is a 501 with none (RFC 9110 9.1). Both are drawn in the error page.
    let (status, headers, body) = call_with(app(routes(), None), "OPTIONS", "/", None, None).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(headers.contains_key("allow") && body.contains("Something went wrong"));
    let (status, headers, body) = call_with(app(routes(), None), "DELETE", "/", None, None).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert!(!headers.contains_key("allow") && body.contains("Something went wrong"));
    let custom = App::new(Routes::from(routes())).error_page(oops, ()).router();
    let (_, _, body) = call_with(custom, "GET", "/nope", None, None).await;
    assert!(body.contains("<title>Oops 404</title>") && body.contains("<h1>Lost?</h1>"));
}

/// An error page of the app's own, with no arguments but the failure and the request.
async fn oops(failure: Failure, req: Req) -> HtmlResult {
    let code = failure.status().as_u16();
    req.page(html! {
        <html>
            <head>
                <title>"Oops "{code}</title>
                <Corten />
            </head>
            <body><main><h1>"Lost?"</h1></main></body>
        </html>
    })
}

#[tokio::test]
async fn a_handler_that_panics_gets_the_error_page_and_the_server_keeps_serving() {
    let routes = Table::new().route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) })).route(
        "/panic",
        get(|| async {
            if true {
                panic!("index out of bounds")
            } else {
                "never"
            }
        }),
    );
    let router = app(routes, None);
    let (status, headers, body) = call_with(router.clone(), "GET", "/panic", None, None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
    assert!(body.contains("<title>Something went wrong</title>") && !body.contains("bounds"), "{body}");
    let (_, headers, body) = call_with(router.clone(), "GET", "/panic", Some("nav"), None).await;
    assert_eq!(headers["corten-page"], "1", "a navigation swaps the error page in: {body}");
    let (status, _, body) = call_with(router.clone(), "GET", "/panic", None, Some("application/json")).await;
    assert_eq!((status, &body[..]), (StatusCode::INTERNAL_SERVER_ERROR, r#"{"title":"Internal Server Error","status":500}"#));
    let (status, _, _) = call(router, "GET", None).await;
    assert_eq!(status, StatusCode::OK, "the next request is served");
    let (_, _, body) = call_with(
        App::new(Routes::from(Table::new().route(
            "/",
            get(|| async {
                if true {
                    panic!("index out of bounds")
                } else {
                    "never"
                }
            }),
        )))
        .dev(true)
        .router(),
        "GET",
        "/",
        None,
        None,
    )
    .await;
    assert!(body.contains("index out of bounds"), "under corten dev the page shows the panic: {body}");
}

/// A second layout, as a marketing page and an account page might have.
#[crate::component]
fn Plain(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! {
        <html lang={req.lang()}>
            <head>
                <title>{title}</title>
                <Corten />
            </head>
            <body>
                <header>"Plain"</header>
                <main>{children}</main>
            </body>
        </html>
    }
}

/// The shell key names the layout that rendered the page: pages in one layout share it, so a
/// navigation between them swaps `<main>`; a page in another layout (or the default error
/// document) has another, so the runtime loads it in full rather than keep the first layout.
#[tokio::test]
async fn a_page_in_another_layout_has_another_shell_key() {
    let routes = Table::new()
        .route("/", get(|req: Req| async move { req.page::<ForOne>(Shell { req: &req, title: "A", head: "", children: "a" }) }))
        .route("/b", get(|req: Req| async move { req.page::<ForOne>(Shell { req: &req, title: "B", head: "", children: "b" }) }))
        .route("/plain", get(|req: Req| async move { req.page::<ForOne>(Plain { req: &req, title: "P", children: "p" }) }));
    let router = app(routes.clone(), None);
    let key = |uri: &'static str, mode: Option<&'static str>| {
        let router = router.clone();
        async move {
            let (status, headers, body) = call_with(router, "GET", uri, mode, None).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            let key = headers["corten-shell"].to_str().unwrap().to_string();
            if mode.is_none() {
                assert_eq!(meta_content(&body, "corten-shell"), key, "{uri}: the document and its header agree");
            }
            key
        }
    };
    let home = key("/", None).await;
    assert_eq!(key("/b", Some("nav")).await, home, "the same layout swaps in");
    let plain = key("/plain", Some("nav")).await;
    assert_ne!(plain, home, "another layout loads in full");
    assert_eq!(key("/plain", None).await, plain, "a layout's key is the same in every mode");

    // An app without an error page: an unknown URL is Corten's plain document, not the layout.
    let bare = App::new(Routes::from(routes)).router();
    let (_, nope, _) = call_with(bare.clone(), "GET", "/nope", Some("nav"), None).await;
    let (_, page, _) = call_with(bare, "GET", "/", Some("nav"), None).await;
    assert_ne!(nope["corten-shell"], page["corten-shell"], "the default error document is another layout");
}

#[tokio::test]
async fn documents_from_one_macro_invocation_have_distinct_shell_keys() {
    #[derive(crate::Route)]
    #[route("/account")]
    struct Account;

    fn account_title() -> String {
        let mut title = String::new();
        account("").render_part(&mut title, crate::view::Part::Title);
        title
    }

    macro_rules! layouts {
        ($($name:ident($title:literal) => $heading:expr),*) => {$(
            fn $name(children: impl Render) -> impl Document {
                html! {
                    <html>
                        <head>
                            <title>{$title}</title>
                            <Corten />
                        </head>
                        <body>
                            <header>{$heading}</header>
                            <main>{children}</main>
                        </body>
                    </html>
                }
            }
        )*};
    }
    layouts!(
        shop("Shop") => html! { "Shop" <a href={&Account}>{account_title()}</a> },
        account("Account") => "Account"
    );
    let routes = Table::new()
        .route("/", get(|req: Req| async move { req.page::<ForOne>(shop("home")) }))
        .route("/item", get(|req: Req| async move { req.page::<ForOne>(shop(html! { <p>"item"</p> })) }))
        .route("/account", get(|req: Req| async move { req.page::<ForOne>(account("profile")) }));
    let router = app(routes, None);
    let (_, home, body) = call_with(router.clone(), "GET", "/", None, None).await;
    assert!(body.contains(r#"<header>Shop<a href="/account">Account</a></header>"#), "{body}");
    assert_eq!(meta_content(&body, "corten-shell"), home["corten-shell"]);
    let (_, item, body) = call_with(router.clone(), "GET", "/item", Some("nav"), None).await;
    assert!(body.contains("<p>item</p>") && !body.contains("<header>"));
    assert_eq!(home["corten-shell"], item["corten-shell"], "the nested title must not replace Shop's key");
    let (_, other, body) = call_with(router.clone(), "GET", "/account", None, None).await;
    assert!(body.contains("<header>Account</header>"));
    let (status, nav, body) = call_with(router, "GET", "/account", Some("nav"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("profile") && !body.contains("<header>"));
    assert_eq!(other["corten-shell"], nav["corten-shell"]);
    assert_ne!(home["corten-shell"], nav["corten-shell"], "the old header must not survive");
}

/// The shell key is written once and carried twice: a whole document's header and its head tag
/// hold the same 16 lowercase hex digits, a page's and an error page's, Corten's and the app's;
/// a navigation's header holds the same digits as the document's.
#[tokio::test]
async fn the_header_and_the_head_carry_the_shell_key_s_same_16_digits() {
    let digits = |key: &str| key.len() == 16 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let routes = || Table::new().route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }));
    for router in
        [App::new(Routes::from(routes())).router(), App::new(Routes::from(routes())).error_page(test_error_page, ()).router()]
    {
        for uri in ["/", "/nope"] {
            let (_, headers, body) = call_with(router.clone(), "GET", uri, None, Some("text/html")).await;
            let key = headers["corten-shell"].to_str().unwrap();
            assert!(digits(key), "{uri}: {key}");
            assert_eq!(meta_content(&body, "corten-shell"), key, "{uri}");
            let (_, nav, _) = call_with(router.clone(), "GET", uri, Some("nav"), None).await;
            assert_eq!(nav["corten-shell"], key, "{uri}: a navigation");
        }
    }
}

#[tokio::test]
async fn a_page_that_reads_again_says_so_in_its_head_on_every_surface() {
    use std::time::Duration;
    let routes = Table::new().route(
        "/",
        get(|req: Req| async move {
            req.page::<ForOne>(Shell {
                req: &req,
                title: "Saving",
                head: ReadAgain { after: Duration::from_secs(2) },
                children: html! { <p>"Saving"</p> },
            })
        }),
    );
    let tag = r#"<noscript data-corten-read-again="2" data-corten-head><meta http-equiv="refresh" content="2"></noscript>"#;
    let (_, headers, document) = call(app(routes.clone(), None), "GET", None).await;
    assert!(
        document.contains(&format!("<title>Saving</title>{tag}")),
        "in <head>, where the browser reads it without JavaScript: {document}"
    );
    assert!(!headers.contains_key("refresh"), "not the header, which outlives the runtime's navigations");
    let (_, _, swap) = call(app(routes, None), "GET", Some("nav")).await;
    assert!(swap.starts_with(&format!("<title>Saving</title>{tag}<p>")), "a navigation's head tags: {swap}");
}

/// `ReadAgain::without_javascript` in the head (#319): the same refresh, without the mark the
/// runtime reads, on a full load and in a navigation's head tags.
#[tokio::test]
async fn a_page_that_reads_again_only_without_javascript_has_no_mark_in_its_head() {
    use std::time::Duration;
    let routes = Table::new().route(
        "/",
        get(|req: Req| async move {
            req.page::<ForOne>(Shell {
                req: &req,
                title: "Saving",
                head: ReadAgain { after: Duration::from_secs(2) }.without_javascript(),
                children: html! { <p>"Saving"</p> },
            })
        }),
    );
    let tag = r#"<noscript data-corten-head><meta http-equiv="refresh" content="2"></noscript>"#;
    let (_, headers, document) = call(app(routes.clone(), None), "GET", None).await;
    assert!(document.contains(&format!("<title>Saving</title>{tag}")), "{document}");
    assert!(!document.contains("data-corten-read-again"), "the runtime finds nothing to read again: {document}");
    assert!(!headers.contains_key("refresh"));
    let (_, _, swap) = call(app(routes, None), "GET", Some("nav")).await;
    assert!(swap.starts_with(&format!("<title>Saving</title>{tag}<p>")), "a navigation's head tags: {swap}");
}

#[test]
fn read_again_is_whole_seconds_and_works_without_javascript() {
    use std::time::Duration;
    let tag = |after| ReadAgain { after }.to_html();
    assert_eq!(
        tag(Duration::from_secs(2)),
        r#"<noscript data-corten-read-again="2"><meta http-equiv="refresh" content="2"></noscript>"#
    );
    assert!(tag(Duration::from_millis(1500)).contains(r#"read-again="2""#), "rounded up");
    assert!(tag(Duration::ZERO).contains(r#"read-again="1""#), "never sooner than a second");
}

/// A route that says `data = ShownListing` (#1399): its routes module mounts it with its `get`,
/// and with a `post` beside it, whose merged methods keep the `get`'s kind.
#[cfg(feature = "json")]
#[crate::routes]
mod url_screen {
    #[route("/listing", get = listing, post = relist, data = ShownListing)]
    pub struct Listing;
}

#[cfg(feature = "json")]
#[derive(crate::json::ToJson)]
pub struct ShownListing {
    name: &'static str,
}

/// The listing's page, titled.
#[cfg(feature = "json")]
fn listing_page(name: &str) -> impl crate::Document + '_ {
    html! {
        <html>
            <head>
                <title>"Listing"</title>
                <Corten />
            </head>
            <body><main>{name}</main></body>
        </html>
    }
}

/// Given the data in an `Arc`, as an app that shares it would: its JSON is the listing's.
#[cfg(feature = "json")]
async fn listing(req: Req) -> HtmlResult<crate::Screen<ShownListing>> {
    let shown = std::sync::Arc::new(ShownListing { name: "Ashen" });
    req.screen(&shown, listing_page(shown.name))
}

#[cfg(feature = "json")]
async fn relist(req: Req) -> HtmlResult {
    req.redirect(&url_screen::Listing)
}

/// Given a reference to the data, as a helper that takes `&ShownListing` would.
#[cfg(feature = "json")]
async fn listing_by_ref(req: Req) -> HtmlResult<crate::Screen<ShownListing>> {
    let shown = ShownListing { name: "Borrowed" };
    let by_ref = &shown;
    req.screen(&by_ref, listing_page(by_ref.name))
}

/// The area a route that says `data` is mounted again in, by hand.
#[cfg(feature = "json")]
#[derive(crate::Route)]
#[route("/listing")]
struct ListingArea;

/// Its routes module mounts it, a `post` beside its `get`; a data client gets the listing's JSON,
/// read from an `Arc` as from the listing itself; and mounted by hand with a `get` that answers
/// a screen of the same data, given by reference, it is the same.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_route_that_says_data_answers_its_data_in_its_module_and_mounted_by_hand() {
    let module = App::new(url_screen::router()).test();
    let read = module.get(&url_screen::Listing).header(http::header::ACCEPT, "application/json").await;
    assert_eq!(read.text(), r#"{"title":"Listing","data":{"name":"Ashen"}}"#);
    let by_hand = App::new(Routes::new())
        .area::<ListingArea>(|area| area.route::<url_screen::Listing>(crate::route::get(listing_by_ref)))
        .test();
    let read = by_hand.get(&url_screen::Listing).header(http::header::ACCEPT, "application/json").await;
    assert_eq!(read.text(), r#"{"title":"Listing","data":{"name":"Borrowed"}}"#);
}

#[cfg(feature = "json")]
#[tokio::test]
async fn a_page_serves_json_for_a_mixed_case_first_media_type_with_or_without_the_store() {
    let app = || {
        let screen = |req: Req| async move {
            let data = ShownListing { name: "Ashen" };
            Public::new(std::time::Duration::from_secs(60), req.screen::<_, AnyAnswer, _>(&data, listing_page(data.name)))
        };
        App::new(Routes::from(Table::new().route("/listing", crate::route::get(screen).0)))
    };
    for (app, keeps) in [(app(), true), (app().kept_answers(0), false)] {
        let client = app.test();
        for hit in [false, keeps] {
            let html = client.get(&url_screen::Listing).header(http::header::ACCEPT, "text/html").await;
            assert_eq!(html.status(), StatusCode::OK);
            assert!(html.text().contains("<title>Listing</title>") && html.text().contains("Ashen</main>"), "{}", html.text());
            assert_eq!(html.headers().contains_key(http::header::AGE), hit);
        }
        // A page's kept document never answers a data request, regardless of its spelling.
        for accept in ["Application/JSON", "application/JSON", "APPLICATION/JSON; q=1, text/html"] {
            let answer = client.get(&url_screen::Listing).header(http::header::ACCEPT, accept).await;
            assert_eq!(answer.headers()[http::header::CONTENT_TYPE], "application/json", "{accept}");
            assert_eq!(answer.text(), r#"{"title":"Listing","data":{"name":"Ashen"}}"#, "{accept}");
            assert!(!answer.headers().contains_key(http::header::AGE), "{accept}");
        }
        for accept in ["Application/JSONx", "text/html, APPLICATION/JSON"] {
            let answer = client.get(&url_screen::Listing).header(http::header::ACCEPT, accept).await;
            assert!(answer.headers()[http::header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"), "{accept}");
            assert_eq!(answer.headers().contains_key(http::header::AGE), keeps, "{accept}");
        }
    }
}

/// Browsers keep a full load's `Refresh` after the runtime navigates away, then load it again.
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_page_with_a_refresh_header_is_an_error_in_debug_builds() {
    let routes = Table::new().route(
        "/",
        get(|req: Req| async move {
            let mut res = req.test_page("Saving", html! { <p>"Saving"</p> })?;
            res.headers_mut().insert("refresh", http::HeaderValue::from_static("2"));
            Ok::<_, crate::Error>(res)
        }),
    );
    for mode in [None, Some("nav")] {
        let res = app(routes.clone(), None).oneshot(request_in(mode)).await.unwrap();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR, "{mode:?}");
        assert!(!res.headers().contains_key("refresh"), "{mode:?}");
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let body = String::from_utf8_lossy(&body);
        assert!(body.contains("sends a Refresh header"), "it names the mistake outside dev too: {body}");
    }
    let api = Table::new().route("/", get(|| async { ([("refresh", "2")], "ok") }));
    assert_eq!(call(app(api, None), "GET", None).await.0, StatusCode::OK, "only pages are checked");
}

#[tokio::test]
async fn error_pages_render_in_the_shell() {
    let (status, _, body) = call_with(app(failing(), Some("ada")), "GET", "/forbidden", None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains(">home</a>") && body.contains("Not allowed"));
}

#[tokio::test]
async fn connect_redirects_are_http_redirects_and_get_actions_still_instruct_the_runtime() {
    use crate::router::any;

    let routes = Table::new()
        .route("/sign-in", any(|| async { crate::Refused::sign_in(&Done.at(MsgId)) }))
        .route("/redirect", any(|req: Req| async move { req.redirect::<()>(&Done.at(MsgId)) }))
        .route("/notice", any(|req: Req| async move { req.redirect_with_notice(&Done.at(MsgId), "Saved.") }))
        .route("/moved", any(|req: Req| async move { req.moved::<()>(&Done.at(MsgId)) }));
    let router = App::new(Routes::from(routes)).router();
    for path in ["/sign-in", "/redirect", "/notice", "/moved"] {
        for mode in [Some("action"), Some("nav"), Some("page"), None] {
            let (status, headers, _) = call_with(router.clone(), "CONNECT", path, mode, Some("application/json")).await;
            assert_eq!(
                status,
                if path == "/moved" { StatusCode::MOVED_PERMANENTLY } else { StatusCode::SEE_OTHER },
                "{path} {mode:?}"
            );
            assert_eq!(headers[header::LOCATION], "/done#msg");
            assert!(!headers.contains_key("corten-location"));
        }
        let (status, headers, _) = call_with(router.clone(), "GET", path, Some("action"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{path}");
        assert_eq!(headers["corten-location"], "/done#msg");
        assert!(!headers.contains_key(header::LOCATION));
    }
}

/// A redirect's notice rides in a cookie for the page it goes to: that page reads it once (the
/// answer removes it, and is private), a navigation's page that did not draw it hands it to the
/// runtime in `corten-notice`, and another page neither sees nor removes it.
#[tokio::test]
async fn a_redirect_notice_is_read_once_by_the_page_it_was_for() {
    let routes = Table::new()
        .route("/", get(|req: Req| async move { req.redirect_with_notice(&Done.at(MsgId), "Batch 3517 deleted; 2 left.") }))
        .route("/long", get(|req: Req| async move { req.redirect_with_notice(&Done, "é".repeat(400)) }))
        .route(
            "/done",
            get(|req: Req| async move {
                let notice = req.notice();
                req.test_page("Done", html! { <p>{notice}</p> })
            }),
        )
        .route("/other", get(|req: Req| async move { req.test_page("Other", "nothing") }));
    let router = app(routes, None);
    let set = |res: &Response| {
        res.headers().get_all(header::SET_COOKIE).iter().map(|c| c.to_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let res = router.clone().oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers()[header::LOCATION], "/done#msg");
    let key = |path: &str| crate::page::path_key(path);
    let cookie = &format!("__Host-corten-notice=p={}&m=Batch+3517+deleted%3B+2+left.", key("/done"));
    assert_eq!(set(&res), [format!("{cookie}; Path=/; SameSite=Lax; Max-Age=60; HttpOnly; Secure")]);
    // The page's path, escapes decoded: the link's `%20` and the browser's `%7B` for a `{` name
    // the same page as the characters.
    assert_eq!(key("/items/a%20b"), key("/items/a b"));
    assert_eq!(key("/a%7Bb%7d"), key("/a{b}"));
    assert_ne!(key("/done"), key("/done/"));
    // An escaped `/` is part of one segment, not a second one.
    assert_ne!(key("/a%2Fb"), key("/a/b"));
    // A broken escape is its bytes as they are.
    assert_ne!(key("/bad%zz"), key("/bad"));
    assert_ne!(key("/bad%4"), key("/bad"));
    let fetch = |uri: &str, mode: Option<&str>| {
        let mut req = Request::get(uri).header(header::COOKIE, format!("a=1; {cookie}"));
        if let Some(mode) = mode {
            req = req.header("corten", mode);
        }
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let gone = "__Host-corten-notice=; Path=/; SameSite=Lax; Max-Age=0; HttpOnly; Secure";
    for mode in [None, Some("nav")] {
        let res = fetch("/done", mode).await.unwrap();
        assert_eq!(set(&res), [gone], "{mode:?}");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache");
        // The page drew it: the answer says so (`&d`), so the runtime keeps it only for a full load
        // in its place. A whole document says it too, for the runtime that fetched it after a write.
        let header = res.headers().get("corten-notice").map(|v| v.to_str().unwrap().to_string());
        assert_eq!(header.as_deref(), Some("m=Batch+3517+deleted%3B+2+left.&d"), "{mode:?}");
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(body.contains("<p>Batch 3517 deleted; 2 left.</p>"), "{body}");
    }
    // As the runtime gives it back for a page it loads in full: the page by its path.
    for (path, drawn) in [("%2Fdone", true), ("%2Fdon%65", true), ("%2Fother", false), ("done", false)] {
        let cookie = format!("__Host-corten-notice=p={path}&m=Deleted.");
        let req = Request::get("/done").header(header::COOKIE, cookie).body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(set(&res), if drawn { vec![gone] } else { vec![] }, "{path}");
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert_eq!(body.contains("<p>Deleted.</p>"), drawn, "{path} {body}");
    }
    let res = fetch("/other", Some("nav")).await.unwrap();
    assert!(set(&res).is_empty() && res.headers().get("corten-notice").is_none(), "another page leaves it");
    // A HEAD request (a link preview) leaves it for the page's GET.
    let req = Request::head("/done").header(header::COOKIE, cookie.as_str()).body(Body::empty()).unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert!(set(&res).is_empty(), "HEAD leaves it");
    // Also when it ends on the error page.
    let missing = cookie.replace(&key("/done"), &key("/missing"));
    let req = Request::head("/missing").header(header::COOKIE, missing).body(Body::empty()).unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert!(set(&res).is_empty(), "HEAD to the error page leaves it");
    let req = Request::get("/missing")
        .header(header::COOKIE, cookie.replace(&key("/done"), &key("/missing")))
        .body(Body::empty())
        .unwrap();
    assert_eq!(set(&router.clone().oneshot(req).await.unwrap()), [gone], "the error page's GET reads it");
    // A navigation's page that does not draw it, or holds it in the layout around `<main>`, which
    // a navigation does not run: the runtime gets it. A full load draws it in the layout.
    let routes = Table::new().route("/done", get(|req: Req| async move { req.test_page("Done", "done") })).route(
        "/done/in-layout",
        get(|req: Req| async move {
            let notice = req.notice();
            req.page::<ForOne>(html! {
                <html>
                    <head>
                        <title>"Done"</title>
                        <Corten />
                    </head>
                    <body>
                        <p id="toast">{notice}</p>
                        <main>"done"</main>
                    </body>
                </html>
            })
        }),
    );
    let layouts = app(routes, None);
    for (path, mode) in [("/done", Some("nav")), ("/done/in-layout", Some("nav")), ("/done/in-layout", None)] {
        let cookie = cookie.replace(&key("/done"), &key(path));
        let mut req = Request::get(path).header(header::COOKIE, cookie);
        if let Some(mode) = mode {
            req = req.header("corten", mode);
        }
        let res = layouts.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(set(&res), [gone], "{path} {mode:?}");
        let header = res.headers().get("corten-notice").map(|v| v.to_str().unwrap().to_string());
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        if mode.is_some() {
            assert_eq!(header.as_deref(), Some("m=Batch+3517+deleted%3B+2+left."), "{path}");
            assert!(!body.contains("Batch 3517"), "{body}");
        } else {
            assert_eq!(header.as_deref(), Some("m=Batch+3517+deleted%3B+2+left.&d"), "drawn in the layout");
            assert!(body.contains(r#"<p id="toast">Batch 3517 deleted; 2 left.</p>"#), "{body}");
        }
    }
    // Cut at 500 bytes, at a character's end.
    let res = router.clone().oneshot(Request::get("/long").body(Body::empty()).unwrap()).await.unwrap();
    let value = set(&res)[0].clone();
    let value = value.split_once('=').unwrap().1.split(';').next().unwrap();
    let text: String = form_urlencoded::parse(value.as_bytes()).find(|(k, _)| k == "m").unwrap().1.into_owned();
    assert_eq!(text, "é".repeat(250));
}

/// The notice a page drew, sent back by the runtime as that page reads itself again: `req.notice()`
/// answers it for that `GET` from the page's own origin (so the read draws the page as it was),
/// the answer removes no cookie, says it drew it, and varies by it. Another site's request and a
/// text past the longest notice are not taken for it, and a notice cookie for the page wins.
#[tokio::test]
async fn a_notice_sent_back_on_a_read_again_is_drawn_again() {
    let page = |req: Req| async move {
        let notice = req.notice();
        req.test_page("Done", html! { <p>{notice}</p> })
    };
    let routes = Table::new().route("/done", get(page).post(page)).route("/other", get(page));
    let router = app(routes, None);
    let at = |method: &str, path: &str, notice: &str, site: Option<&'static str>, cookie: Option<String>| {
        let mut req = Request::builder().method(method).uri(path).header("corten-notice", notice);
        if let Some(site) = site {
            req = req.header("sec-fetch-site", site);
        }
        if let Some(cookie) = cookie {
            req = req.header(header::COOKIE, cookie);
        }
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let read = |notice: &str, site, cookie| at("GET", "/done", notice, site, cookie);
    let body =
        |res: Response| async move { String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap() };
    for site in [Some("same-origin"), None] {
        let res = read("p=%2Fdone&m=Saved+%3Cb%3E", site, None).await.unwrap();
        assert!(res.headers().get_all(header::SET_COOKIE).iter().next().is_none(), "{site:?}");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache");
        assert_eq!(res.headers()[header::VARY], "corten, accept, corten-notice");
        assert_eq!(res.headers()["corten-notice"], "m=Saved+%3Cb%3E&d");
        assert!(body(res).await.contains("<p>Saved &lt;b&gt;</p>"), "{site:?}");
    }
    for site in ["cross-site", "same-site", "none"] {
        let res = read("p=%2Fdone&m=Saved", Some(site), None).await.unwrap();
        assert!(res.headers().get("corten-notice").is_none(), "{site}");
        assert!(body(res).await.contains("<p></p>"), "{site}");
    }
    let long = format!("p=%2Fdone&m={}", "a".repeat(501));
    let res = read(&long, Some("same-origin"), None).await.unwrap();
    assert!(res.headers().get("corten-notice").is_none(), "past the longest notice");
    // For another page (a read again the server redirected there, `fetch` keeping the header), with
    // no path, or on a request that is not a `GET`, it is not the page's.
    for (method, path, notice) in [
        ("GET", "/other", "p=%2Fdone&m=Saved"),
        ("GET", "/done", "m=Saved"),
        ("POST", "/done", "p=%2Fdone&m=Saved"),
        ("HEAD", "/done", "p=%2Fdone&m=Saved"),
    ] {
        let res = at(method, path, notice, Some("same-origin"), None).await.unwrap();
        assert!(res.headers().get("corten-notice").is_none(), "{method} {path} {notice}");
        assert_eq!(res.headers()[header::VARY], PAGE_VARY, "{method} {path} {notice}");
    }
    // The path as the browser escapes it names the same page.
    let routes = Table::new().route("/items/{id}", get(page));
    let res = app(routes, None)
        .oneshot(
            Request::get("/items/a%20b")
                .header("corten-notice", "p=%2Fitems%2Fa%2520b&m=Saved")
                .header("sec-fetch-site", "same-origin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers()["corten-notice"], "m=Saved&d");
    // The page's own cookie wins, and is removed as it is read.
    let cookie = format!("__Host-corten-notice=p={}&m=Deleted.", crate::page::path_key("/done"));
    let res = read("p=%2Fdone&m=Saved", Some("same-origin"), Some(cookie)).await.unwrap();
    assert_eq!(res.headers()["corten-notice"], "m=Deleted.&d");
    assert_eq!(res.headers()[header::VARY], PAGE_VARY);
    assert_eq!(res.headers().get_all(header::SET_COOKIE).iter().count(), 1);
}

/// Which origins a browser refuses a `Secure` cookie from: plain `http://` but for loopback.
#[test]
fn a_plain_origin_is_http_off_loopback() {
    let with = |origin: &str, host: &str, fetch_site: Option<&'static str>| {
        let mut headers = HeaderMap::new();
        headers.insert(header::ORIGIN, HeaderValue::from_str(origin).unwrap());
        headers.insert(header::HOST, HeaderValue::from_str(host).unwrap());
        if let Some(site) = fetch_site {
            headers.insert("sec-fetch-site", HeaderValue::from_static(site));
        }
        crate::page::plain_origin(&http::Uri::default(), &headers)
    };
    let plain = |origin: &str| with(origin, origin.split_once("://").map_or("", |(_, host)| host), None);
    for origin in
        ["http://automation.lan:3001", "http://192.168.1.5", "http://localhost.lan", "http://[fe80::1]:80", "http://10.0.0.127"]
    {
        assert!(plain(origin), "{origin}");
    }
    for origin in [
        "https://automation.lan",
        "http://localhost",
        "http://localhost.:3000",
        "http://LOCALHOST:3000",
        "http://app.localhost:3000",
        "http://127.0.0.2:8080",
        "http://[::1]:3000",
        "http://[::1]",
        "null",
    ] {
        assert!(!plain(origin), "{origin}");
    }
    assert!(!crate::page::plain_origin(&http::Uri::default(), &HeaderMap::new()), "no Origin: not a browser's write");
    // A default port is the same written or left out, as in the same-origin check.
    assert!(with("http://lan", "lan:80", None));
    assert!(with("http://lan:80", "lan", None));
    assert!(!with("http://lan", "lan:8080", None));
    assert!(!with("http://localhost", "localhost:80", None));
    // A browser that counts the origin as secure (a policy for an internal tool) sends
    // `Sec-Fetch-Site`, takes a `Secure` cookie and is not read the plain one.
    assert!(!with("http://automation.lan:3001", "automation.lan:3001", Some("same-origin")));
    // Another origin's write (`Policy::allow_origin`): the response is this host's, not that one's.
    assert!(!with("http://admin.lan", "automation.lan:3001", None));
}

#[tokio::test]
async fn an_absolute_target_chooses_the_notice_cookie_by_its_own_host() {
    let routes =
        Table::new().route("/", crate::router::post(|req: Req| async move { req.redirect_with_notice(&Done, "Saved.") }));
    let router = App::new(Routes::from(routes))
        .policy(crate::security::Policy::new().host("desk.lan").allow_origin("http://desk.lan:3002"))
        .router();
    for (origin, cookie) in [("http://desk.lan:3001", "corten-notice"), ("http://desk.lan:3002", "__Host-corten-notice")] {
        let request = Request::post("http://desk.lan:3001/").header(header::HOST, "desk.lan:3002").header(header::ORIGIN, origin);
        let res = router.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER, "{origin}");
        assert_eq!(res.headers()[header::SET_COOKIE].to_str().unwrap().split_once('=').unwrap().0, cookie, "{origin}");
    }
}

#[tokio::test]
async fn a_notice_after_an_absolute_target_is_rewritten_uses_the_handler_visible_host() {
    struct PathOnly;
    impl crate::Middleware for PathOnly {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> crate::response::Response {
            *req.uri_mut() = http::Uri::from_static("/");
            next.run(req).await
        }
    }
    let app = || {
        let routes =
            Table::new().route("/", crate::router::post(|req: Req| async move { req.redirect_with_notice(&Done, "Saved.") }));
        App::new(Routes::from(routes)).policy(crate::security::Policy::new().host("desk.lan"))
    };
    for (router, cookie) in [(app().router(), "corten-notice"), (app().middleware(PathOnly).router(), "__Host-corten-notice")] {
        let request = Request::post("http://desk.lan:3001/")
            .header(header::HOST, "desk.lan:3002")
            .header(header::ORIGIN, "http://desk.lan:3001")
            .body(Body::empty())
            .unwrap();
        let res = router.oneshot(request).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers()[header::SET_COOKIE].to_str().unwrap().split_once('=').unwrap().0, cookie);
    }
}

/// A write from a plain `http://` origin on the LAN, which a browser does not count as secure and so
/// refuses a `Secure` (and `__Host-`) cookie from, gets its notice in a plain `corten-notice`
/// cookie; the page reads that one only from a request without `Sec-Fetch-Site` (which a browser
/// sends to every secure origin, so on HTTPS another site on the domain cannot plant one) and
/// removes it as it was set.
#[tokio::test]
async fn a_notice_written_over_plain_http_on_the_lan_reaches_its_page() {
    let routes =
        Table::new().route("/", crate::router::post(|req: Req| async move { req.redirect_with_notice(&Done, "Saved.") })).route(
            "/done",
            get(|req: Req| async move {
                let notice = req.notice();
                req.test_page("Done", html! { <p>{notice}</p> })
            }),
        );
    let router = app(routes, None);
    let set = |res: &Response| {
        res.headers().get_all(header::SET_COOKIE).iter().map(|c| c.to_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let value = format!("p={}&m=Saved.", crate::page::path_key("/done"));
    let write = |origin: &str, host: &str| {
        let req = Request::post("/").header("origin", origin).header("host", host);
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let res = write("http://192.168.1.5:3001", "192.168.1.5:3001").await.unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(set(&res), [format!("corten-notice={value}; Path=/; SameSite=Lax; Max-Age=60; HttpOnly")]);
    // A secure origin, loopback over plain `http://` included, keeps the `__Host-` cookie.
    for (origin, host) in [
        ("https://192.168.1.5", "192.168.1.5"),
        ("http://localhost:3000", "localhost:3000"),
        ("http://127.0.0.1:3000", "127.0.0.1:3000"),
    ] {
        let res = write(origin, host).await.unwrap();
        assert_eq!(
            set(&res),
            [format!("__Host-corten-notice={value}; Path=/; SameSite=Lax; Max-Age=60; HttpOnly; Secure")],
            "{origin}"
        );
    }
    let read = |cookie: &str, secure: bool| {
        let mut req = Request::get("/done").header(header::COOKIE, cookie);
        if secure {
            req = req.header("sec-fetch-site", "same-origin");
        }
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let plain = format!("a=1; corten-notice={value}");
    let res = read(&plain, false).await.unwrap();
    assert_eq!(set(&res), ["corten-notice=; Path=/; SameSite=Lax; Max-Age=0; HttpOnly"]);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache");
    let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(body.contains("<p>Saved.</p>"), "{body}");
    // From a secure origin the plain cookie is not the app's: another site on the domain could
    // have set it. It is neither shown nor removed.
    let res = read(&plain, true).await.unwrap();
    assert!(set(&res).is_empty());
    let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(body.contains("<p></p>"), "{body}");
    // With both, the `__Host-` one is the notice, and both go.
    let both = format!("corten-notice=p={}&m=Planted.; __Host-corten-notice={value}", crate::page::path_key("/done"));
    let res = read(&both, false).await.unwrap();
    assert_eq!(
        set(&res),
        [
            "__Host-corten-notice=; Path=/; SameSite=Lax; Max-Age=0; HttpOnly; Secure",
            "corten-notice=; Path=/; SameSite=Lax; Max-Age=0; HttpOnly"
        ]
    );
    let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(body.contains("<p>Saved.</p>"), "{body}");
    // A HEAD request leaves it for the GET.
    let req = Request::head("/done").header(header::COOKIE, plain.as_str()).body(Body::empty()).unwrap();
    assert!(set(&router.clone().oneshot(req).await.unwrap()).is_empty(), "HEAD leaves it");
    // A write that `Sec-Fetch-Site` says comes from a secure page keeps `__Host-`.
    let req = Request::post("/")
        .header("origin", "http://192.168.1.5")
        .header("host", "192.168.1.5")
        .header("sec-fetch-site", "same-origin");
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert!(set(&res)[0].starts_with("__Host-corten-notice="), "{:?}", set(&res));
    // An app that says it is HTTPS only (`Policy::hsts`) never sets nor reads the plain one: the
    // write from a plain-http page that would set it is refused there, as another site's (#1212).
    let https_app = |policy: crate::security::Policy| {
        let routes = Table::new()
            .route("/", crate::router::post(|req: Req| async move { req.redirect_with_notice(&Done, "Saved.") }))
            .route(
                "/done",
                get(|req: Req| async move {
                    let notice = req.notice();
                    req.test_page("Done", html! { <p>{notice}</p> })
                }),
            );
        App::new(Routes::from(routes)).policy(policy.hsts()).router()
    };
    let https = https_app(crate::security::Policy::new());
    let req = Request::post("/").header("origin", "http://192.168.1.5").header("host", "192.168.1.5");
    let res = https.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(set(&res).is_empty(), "{:?}", set(&res));
    // One it allows by name keeps `__Host-`.
    let allowed = https_app(crate::security::Policy::new().allow_origin("http://192.168.1.5"));
    let req = Request::post("/").header("origin", "http://192.168.1.5").header("host", "192.168.1.5");
    let res = allowed.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert!(set(&res)[0].starts_with("__Host-corten-notice="), "{:?}", set(&res));
    let req = Request::get("/done").header(header::COOKIE, plain.as_str()).body(Body::empty()).unwrap();
    let res = https.clone().oneshot(req).await.unwrap();
    assert!(set(&res).is_empty(), "{:?}", set(&res));
}

/// A `Public` page that reads a notice from the plain cookie is sent private, as for the
/// `__Host-` one: the removal is Corten's, not a cookie the app set by mistake.
#[tokio::test]
async fn a_public_page_reading_a_plain_notice_is_private() {
    let minute = std::time::Duration::from_secs(60);
    let routes = Table::new().route(
        "/done",
        get(move |req: Req| async move {
            let notice = req.notice();
            Public::new(minute, req.test_page_for("Done", html! { <p>{notice}</p> }))
        }),
    );
    let router = app(routes, None);
    for cookie in ["corten-notice", "__Host-corten-notice"] {
        let value = format!("{cookie}=p={}&m=Saved.", crate::page::path_key("/done"));
        let req = Request::get("/done").header(header::COOKIE, value).body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache", "{cookie}");
        assert_eq!(res.headers().get_all(header::SET_COOKIE).iter().count(), 1, "{cookie}");
    }
}

#[tokio::test]
async fn only_a_swap_says_it_is_a_page_swap() {
    let (_, headers, _) = call(app(routes(), None), "GET", None).await;
    assert!(!headers.contains_key("corten-page"), "a document a cache hands to a navigation makes the runtime reload");
    let (_, headers, _) = call(app(routes(), None), "GET", Some("nav")).await;
    assert_eq!(headers["corten-page"], "1");
}

#[crate::routes]
mod page_or_url {
    #[route("/runs/{id}", get = page_or_run)]
    pub struct Run<'a> {
        pub id: &'a str,
        pub said: Option<&'a str>,
    }

    #[route("/runs/{id}/download", post = page_or_download)]
    pub struct Download<'a> {
        pub id: &'a str,
    }
}

async fn page_or_run(_: Params<page_or_url::Run<'_>>) -> &'static str {
    "run"
}

/// The file for run 7, the run's page saying why for any other.
async fn page_or_download(req: Req, Params(at): Params<page_or_url::Download<'_>>) -> crate::Result<crate::PageOr<crate::Media>> {
    if at.id != "7" {
        return Ok(req.redirect(&page_or_url::Run { id: &at.id, said: Some("stale") })?.into());
    }
    Ok(crate::Media::new("text/csv", "sku,qty\n").into())
}

/// A route that sends a file answers a redirect or a page instead when it refuses, as a page is:
/// private, with the app's headers.
#[tokio::test]
async fn a_file_route_answers_a_page_when_it_refuses() {
    let router = App::new(page_or_url::router()).router();
    let (status, headers, body) = call_with(router.clone(), "POST", "/runs/7/download", None, None).await;
    assert_eq!(
        (status, headers[header::CONTENT_TYPE].to_str().unwrap(), body.as_str()),
        (StatusCode::OK, "text/csv", "sku,qty\n")
    );
    let (status, headers, _) = call_with(router, "POST", "/runs/8/download", None, None).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(headers[header::LOCATION], "/runs/8?said=stale");
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache");
    assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
}

/// An error's message (`Display`) is its source's, what the log says, and `status_code` the
/// status of the answer it makes, for each way an error is made: checked against the answer, so
/// the two cannot drift apart.
#[test]
fn an_error_says_its_message_and_status() {
    let sign_in: http::Uri = "https://id.example/sign-in".parse().unwrap();
    /// What it is, how it is made, its message and its status.
    type Case = (&'static str, Box<dyn Fn() -> Error>, &'static str, StatusCode);
    let cases: Vec<Case> = vec![
        ("new", Box::new(|| Error::new("no item 7")), "no item 7", StatusCode::INTERNAL_SERVER_ERROR),
        (
            "with_status",
            Box::new(|| Error::new("no item 7").with_status(StatusCode::NOT_FOUND)),
            "no item 7",
            StatusCode::NOT_FOUND,
        ),
        ("not_found", Box::new(Error::not_found), "Not Found", StatusCode::NOT_FOUND),
        ("status", Box::new(|| Error::status(StatusCode::CONFLICT)), "Conflict", StatusCode::CONFLICT),
        (
            "?",
            Box::new(|| std::io::Error::new(std::io::ErrorKind::ConnectionReset, "connection reset").into()),
            "connection reset",
            StatusCode::INTERNAL_SERVER_ERROR,
        ),
        (
            "refused, said",
            Box::new(|| crate::Refused::forbidden().message("not yours").into()),
            "not yours",
            StatusCode::FORBIDDEN,
        ),
        ("refused", Box::new(|| crate::Refused::forbidden().into()), "refused: 403 Forbidden", StatusCode::FORBIDDEN),
        // The log keeps the cause a 404 hides from the client: the app's to send or not.
        (
            "refused, hidden",
            Box::new(|| Error::from(crate::Refused::forbidden()).with_status(StatusCode::NOT_FOUND)),
            "refused: 403 Forbidden",
            StatusCode::NOT_FOUND,
        ),
        (
            "sign-in",
            Box::new(move || crate::Refused::sign_in(&sign_in).into()),
            "refused: 401 Unauthorized",
            StatusCode::UNAUTHORIZED,
        ),
        (
            "too many",
            Box::new(|| crate::Refused::too_many(Duration::from_secs(30)).into()),
            "refused: 429 Too Many Requests",
            StatusCode::TOO_MANY_REQUESTS,
        ),
        (
            "unavailable",
            Box::new(|| crate::Refused::unavailable("sessions are down").into()),
            "who is asking cannot be known: sessions are down",
            StatusCode::SERVICE_UNAVAILABLE,
        ),
    ];
    for (case, error, message, status) in cases {
        assert_eq!((error().to_string().as_str(), error().status_code()), (message, status), "{case}");
        assert_eq!(error().into_response().status(), status, "{case}: the answer has the status read");
    }
}

/// A page rendered inside another's render (a component that calls `req.page`) takes the marks
/// its `<Corten />` left, so the outer page, whose own were cleared, fails with an error that names
/// both causes, rather than writing its head's tags at the inner page's place.
#[tokio::test]
async fn a_page_rendered_inside_another_leaves_the_outer_page_failing_cleanly() {
    struct Inner<'a>(&'a Req);
    impl Render for Inner<'_> {
        fn render(&self, _out: &mut String) {
            let inner: HtmlResult = self.0.page(html! {
                <html>
                    <head>
                        <title>"Inner"</title>
                        <Corten />
                    </head>
                    <body><main><p>"inner"</p></main></body>
                </html>
            });
            assert!(inner.is_ok(), "the inner page renders");
        }
    }
    async fn nested(req: Req) -> String {
        let inner = Inner(&req);
        let outer: HtmlResult = req.page(html! {
            <html>
                <head>
                    <title>"Outer"</title>
                    <Corten />
                </head>
                <body><main>{inner}</main></body>
            </html>
        });
        match outer {
            Ok(_) => "rendered".to_string(),
            Err(error) => error.to_string(),
        }
    }
    let (status, _, body) = call_with(app(Table::new().route("/", get(nested)), None), "GET", "/", None, None).await;
    assert_eq!(
        (status, &body[..]),
        (StatusCode::OK, "corten: the document's <head> has no <Corten />, or a page was rendered inside this one")
    );
}

// ---- A value provided for the request (`Signal::provide`, `Req::provided`) ----

/// The visitor's color mode, which [`Appearance`] provides from the `x-mode` header: a header,
/// not a cookie, so a request's credentials do not make its answer private on their own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ColorMode {
    #[default]
    Light,
    Dark,
}

impl ColorMode {
    fn name(self) -> &'static str {
        match self {
            ColorMode::Light => "light",
            ColorMode::Dark => "dark",
        }
    }
}

/// Provides the request's [`ColorMode`] when it names one, as an app's middleware reads its cookie.
struct Appearance;

impl crate::Middleware for Appearance {
    async fn call(&self, req: Request, next: impl crate::Next) -> Response {
        if let Some(mode) = req.headers().get("x-mode") {
            let mode = if mode == "dark" { ColorMode::Dark } else { ColorMode::Light };
            req.extensions().get::<crate::Signal>().expect("the request's signal").provide(mode);
        }
        next.run(req).await
    }
}

/// Tells a CDN to keep every answer, as a middleware may: a personal answer loses it.
struct CdnKeeps;

impl crate::Middleware for CdnKeeps {
    async fn call(&self, req: Request, next: impl crate::Next) -> Response {
        let mut res = next.run(req).await;
        res.headers_mut().insert("cdn-cache-control", http::HeaderValue::from_static("public, max-age=600"));
        res
    }
}

/// A layout whose `<html>` draws the request's color mode, the app's default where none was provided.
#[crate::component]
fn Themed(req: &Req, title: &str, children: impl Render) -> impl Document {
    let mode = req.provided::<ColorMode>().unwrap_or_default();
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()} data-theme={mode.name()}>
            <head>
                <meta charset="utf-8">
                <title>{title}</title>
                <Corten />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

/// The error page, in the same layout.
async fn themed_error_page(failure: Failure, req: Req) -> HtmlResult {
    req.page(Themed { req: &req, title: "Error", children: html! { <h1>{failure.status().as_str()}</h1> } })
}

/// One request's status, headers and body, sent as a browser asks for a page.
async fn themed_fetch(
    router: &crate::Router,
    method: &str,
    uri: &str,
    headers: &[(&'static str, &'static str)],
) -> (StatusCode, http::HeaderMap, String) {
    let mut req = Request::builder().method(method).uri(uri).header("accept", "text/html");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let (parts, body) = res.into_parts();
    (parts.status, parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

/// A document component reads the value a middleware provided for the request, and the default
/// where none was. Reading it makes the answer that visitor's, with one provided or not: private,
/// and without the caching header a middleware gave it for a CDN, which a page that does not read
/// it keeps, even when the request had a value provided.
#[tokio::test]
async fn a_document_draws_a_value_a_middleware_provided_and_its_answer_is_private() {
    let routes = Table::new()
        .route(
            "/",
            get(|req: Req| async move {
                let page: HtmlResult = req.page(Themed { req: &req, title: "Home", children: html! { <p>"home"</p> } });
                page
            }),
        )
        .route("/plain", get(|req: Req| async move { req.test_page("Plain", html! { <p>"plain"</p> }) }));
    let router = App::new(Routes::from(routes)).middleware((Appearance, CdnKeeps)).router();
    for (asked, drawn) in [(&[("x-mode", "dark")][..], "dark"), (&[("x-mode", "light")][..], "light"), (&[][..], "light")] {
        let (status, headers, body) = themed_fetch(&router, "GET", "/", asked).await;
        assert_eq!(status, StatusCode::OK, "{asked:?}");
        assert!(body.contains(&format!(r#"data-theme="{drawn}""#)), "{asked:?}: {body}");
        assert_eq!(headers[http::header::CACHE_CONTROL], "private, no-cache", "{asked:?}");
        assert!(!headers.contains_key("cdn-cache-control"), "{asked:?}: the read makes it personal: {headers:?}");
    }
    // Provided but not read: nothing about the answer is the visitor's.
    let (status, headers, _) = themed_fetch(&router, "GET", "/plain", &[("x-mode", "dark")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cdn-cache-control"], "public, max-age=600", "{headers:?}");
}

/// A `Public` answer that reads a provided value is that visitor's too: it goes out private, the
/// app does not keep it, so the next visitor gets their own, and a debug build says so. One that
/// does not read it stays shared and kept.
#[tokio::test]
async fn a_public_answer_that_reads_a_provided_value_is_private_and_not_kept() {
    use crate::route::get as typed;
    let minute = Duration::from_secs(60);
    let routes = Table::new()
        .route(
            "/",
            typed(move |req: Req| async move {
                Public::new(minute, req.page(Themed { req: &req, title: "Home", children: html! { <p>"home"</p> } }))
            })
            .0,
        )
        .route(
            "/everyone",
            typed(move |req: Req| async move { Public::new(minute, req.test_page_for("Everyone", html! { <p>"everyone"</p> })) })
                .0,
        );
    let router = App::new(Routes::from(routes)).middleware((Appearance, CdnKeeps)).router();
    #[cfg(all(feature = "log", debug_assertions))]
    let lines = Lines(std::sync::Arc::default());
    #[cfg(all(feature = "log", debug_assertions))]
    let logging = log_to(&lines);
    for (mode, other) in [("dark", "light"), ("light", "dark"), ("dark", "light")] {
        let (status, headers, body) = themed_fetch(&router, "GET", "/", &[("x-mode", mode)]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(&format!(r#"data-theme="{mode}""#)) && !body.contains(other), "{mode}: {body}");
        assert_eq!(headers[http::header::CACHE_CONTROL], "private, no-cache", "{mode}");
        assert!(!headers.contains_key("cdn-cache-control") && !headers.contains_key(http::header::AGE), "{mode}: {headers:?}");
    }
    #[cfg(all(feature = "log", debug_assertions))]
    {
        drop(logging);
        let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("in a Public answer makes it private"), "{logged}");
    }
    // The page that does not read it, for everyone: shared, and given again from the store.
    let (_, headers, _) = themed_fetch(&router, "GET", "/everyone", &[("x-mode", "dark")]).await;
    assert_eq!(headers[http::header::CACHE_CONTROL], "public, max-age=60");
    let (_, headers, _) = themed_fetch(&router, "GET", "/everyone", &[("x-mode", "light")]).await;
    assert!(headers.contains_key(http::header::AGE), "kept: {headers:?}");
}

/// The error page for a request reads what the app's middleware provided for it: for an unknown
/// URL (the app's middleware runs for it before the error page is drawn) and for a handler's own
/// failure. A write another site sent is refused before the middleware, so its error page draws
/// the default. Each is private.
#[tokio::test]
async fn the_error_page_reads_the_value_the_app_s_middleware_provided() {
    let routes = Table::new()
        .route("/", get(|| async { "home" }).post(|| async { "saved" }))
        .route("/gone", get(|| async { Err::<&'static str, Error>(Error::not_found()) }));
    let router = App::new(Routes::from(routes)).middleware(Appearance).error_page(themed_error_page, ()).router();
    let dark = [("x-mode", "dark")];
    for (method, uri, asked, status, drawn) in [
        ("GET", "/nope", &dark[..], StatusCode::NOT_FOUND, "dark"),
        ("GET", "/gone", &dark[..], StatusCode::NOT_FOUND, "dark"),
        ("GET", "/nope", &[][..], StatusCode::NOT_FOUND, "light"),
        (
            "POST",
            "/",
            &[("x-mode", "dark"), ("origin", "https://evil.example"), ("sec-fetch-site", "cross-site")][..],
            StatusCode::FORBIDDEN,
            "light",
        ),
    ] {
        let (answered, headers, body) = themed_fetch(&router, method, uri, asked).await;
        assert_eq!(answered, status, "{method} {uri} {asked:?}");
        assert!(body.contains(&format!(r#"data-theme="{drawn}""#)), "{method} {uri} {asked:?}: {body}");
        assert!(headers[http::header::CACHE_CONTROL].to_str().unwrap().starts_with("private"), "{method} {uri}: {headers:?}");
    }
}

/// Two threads providing a value for a fresh request at once (a middleware, and an extractor on
/// another worker) each finish, and the request keeps one of the two values. Each round starts
/// both on a new signal behind a barrier, so they race to add its value's place.
#[test]
fn two_threads_providing_a_value_for_a_request_at_once_both_finish() {
    const ROUNDS: usize = 20_000;
    let signals: std::sync::Arc<Vec<crate::Signal>> = std::sync::Arc::new((0..ROUNDS).map(|_| crate::Signal::untied()).collect());
    let start = std::sync::Arc::new(std::sync::Barrier::new(2));
    let racer = |value: u32| {
        let (signals, start) = (signals.clone(), start.clone());
        std::thread::spawn(move || {
            let mut panics = 0usize;
            for signal in signals.iter() {
                start.wait();
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| signal.provide(value))).is_err() {
                    panics += 1;
                }
            }
            panics
        })
    };
    let (one, two) = (racer(1), racer(2));
    let panics = one.join().unwrap() + two.join().unwrap();
    assert_eq!(panics, 0, "provide panicked {panics} times in {ROUNDS} rounds");
    for signal in signals.iter() {
        assert!(matches!(signal.provided::<u32>(), Some(1 | 2)));
    }
}

/// `vary_as_the_page` names `corten, accept` once on a failure's answer: on a map with no `Vary`
/// as one line, replacing a lone `corten` line, appending only the name an existing line lacks
/// (names read case-insensitively, across lines and commas), and leaving a `*` or a line set that
/// names both as it is.
#[test]
fn a_failure_s_vary_names_corten_and_accept_once() {
    use crate::http::{header::VARY, HeaderMap, HeaderValue};
    let merged = |lines: &[&'static str]| {
        let mut headers = HeaderMap::new();
        for line in lines {
            headers.append(VARY, HeaderValue::from_static(line));
        }
        crate::page::vary_as_the_page(&mut headers);
        headers.get_all(VARY).iter().map(|line| line.to_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let cases: &[(&[&'static str], &[&str])] = &[
        (&[], &["corten, accept"]),
        (&["corten"], &["corten, accept"]),
        (&["*"], &["*"]),
        (&["origin, *"], &["origin, *"]),
        (&["origin"], &["origin", "corten, accept"]),
        (&["Accept"], &["Accept", "corten"]),
        (&["origin, CORTEN"], &["origin, CORTEN", "accept"]),
        (&["corten", "origin"], &["corten", "origin", "accept"]),
        (&["origin ,accept", " Corten "], &["origin ,accept", " Corten "]),
        (&["accept-language"], &["accept-language", "corten, accept"]),
    ];
    for (lines, want) in cases {
        assert_eq!(merged(lines), *want, "{lines:?}");
    }
}
