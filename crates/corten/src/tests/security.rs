use super::api::api_module;
use super::*;

/// A DNS-rebound page names a host the app is not: every route, in every mode, answers 421 and
/// runs nothing of the app's, not even its error page.
#[tokio::test]
async fn a_request_for_another_host_is_misdirected_in_every_mode() {
    let routes = Table::new().route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }));
    let router = App::new(Routes::from(routes))
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiRates>(crate::Methods::reads(get(|| async { "rates" }))))
        .router();
    let rebound = "rebound.attacker.example:3917";
    for (uri, extra) in [
        ("/", &[][..]),
        ("/", &[("corten", "nav")][..]),
        ("/", &[("accept", "application/json")][..]),
        ("/missing", &[("accept", "text/html")][..]),
        ("/api/rates", &[][..]),
        ("/health/live", &[][..]),
    ] {
        let mut req = Request::get(uri).header("host", rebound);
        for (name, value) in extra {
            req = req.header(*name, *value);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let (parts, body) = res.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        assert_eq!(
            (parts.status, body.as_ref()),
            (StatusCode::MISDIRECTED_REQUEST, &b"Misdirected request."[..]),
            "{uri} {extra:?}"
        );
        assert_eq!(parts.headers[header::CONTENT_SECURITY_POLICY], "default-src 'none'; frame-ancestors 'none'");
        assert!(!parts.headers.contains_key(header::X_FRAME_OPTIONS));
        assert!(!parts.headers.contains_key(header::REFERRER_POLICY));
    }
    for host in ["localhost:3917", "127.0.0.1:3917", "[::1]:3917", ""] {
        assert_eq!(for_host(&router, "/", host, &[]).await.0, StatusCode::OK, "{host:?}");
    }
    // A `Host` that is no host, or a second one, is not a request HTTP allows: a 400 the same
    // way, an app that answers to any host included. (A request the server read off a
    // connection is the test below.)
    let named = App::new(Routes::from(Table::new().route("/", get(|| async { "home" }))))
        .policy(crate::security::Policy::new().host("shop.example"))
        .router();
    assert_eq!(for_host(&named, "/", "shop.example", &[]).await.0, StatusCode::OK);
    assert_eq!(for_host(&named, "/", "www.shop.example", &[]).await.0, StatusCode::MISDIRECTED_REQUEST);
    let any = App::new(Routes::from(Table::new().route("/", get(|| async { "home" }))))
        .policy(crate::security::Policy::new().any_host())
        .router();
    assert_eq!(for_host(&any, "/", rebound, &[]).await.0, StatusCode::OK);
    for uri in ["/", "/missing", "/api/rates", "/health/live"] {
        for (host, extra) in [
            ("localhost:3917/path", &[][..]),
            ("user@localhost", &[][..]),
            ("localhost, rebound.attacker.example", &[][..]),
            ("localhost", &[("host", "localhost")][..]),
            ("shop.example", &[("host", "shop.example"), ("accept", "text/html")][..]),
        ] {
            for router in [&router, &named, &any] {
                let (status, body) = for_host(router, uri, host, extra).await;
                assert_eq!((status, body.as_str()), (StatusCode::BAD_REQUEST, "Bad request."), "{uri} {host:?} {extra:?}");
            }
        }
    }
}

/// A route through the stages that takes any one segment, as a path with a byte outside ASCII
/// would be, and one outside the stages.
#[crate::routes]
mod wire_url {
    #[route("/{word}", get = wire_word)]
    pub struct Word<'a> {
        pub word: &'a str,
    }

    #[route("/lane/{word}", get = wire_lane, unstaged)]
    pub struct Lane<'a> {
        pub word: &'a str,
    }
}

/// How many requests reached a handler of `wire_url`.
static WIRE_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

async fn wire_word(at: crate::Params<wire_url::Word<'_>>) -> String {
    WIRE_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("word {}", at.word)
}

async fn wire_lane(at: crate::Params<wire_url::Lane<'_>>) -> String {
    WIRE_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("lane {}", at.word)
}

/// A connection to a server, for requests written out byte by byte.
struct Wire {
    stream: tokio::net::TcpStream,
    unread: Vec<u8>,
}

impl Wire {
    async fn to(addr: std::net::SocketAddr) -> Wire {
        Wire { stream: tokio::net::TcpStream::connect(addr).await.unwrap(), unread: Vec::new() }
    }

    /// More of what the server sent, or `false` once it has closed the connection.
    async fn more(&mut self) -> bool {
        use tokio::io::AsyncReadExt;
        let mut piece = [0; 4096];
        let read = tokio::time::timeout(Duration::from_secs(10), self.stream.read(&mut piece));
        let n = read.await.expect("the server neither answers nor closes").unwrap();
        self.unread.extend_from_slice(&piece[..n]);
        n > 0
    }

    /// Sends `request` as written and reads one answer on the same connection: its status, its
    /// head, and the body its `Content-Length` says.
    async fn ask(&mut self, request: &[u8]) -> (u16, String, String) {
        use tokio::io::AsyncWriteExt;
        let asked = String::from_utf8_lossy(request).into_owned();
        self.stream.write_all(request).await.unwrap();
        let end = loop {
            match self.unread.windows(4).position(|window| window == b"\r\n\r\n") {
                Some(at) => break at + 4,
                None => assert!(self.more().await, "the connection closed with no answer to {asked:?}"),
            }
        };
        let head = String::from_utf8(self.unread.drain(..end).collect()).unwrap();
        let length = head.lines().find_map(|line| line.strip_prefix("content-length: ")).map_or(0, |n| n.parse().unwrap());
        while self.unread.len() < length {
            assert!(self.more().await, "the connection closed in the answer to {asked:?}");
        }
        let body = String::from_utf8_lossy(&self.unread.drain(..length).collect::<Vec<_>>()).into_owned();
        (head[9..12].parse().unwrap(), head, body)
    }
}

/// `app` served on a free port of `127.0.0.1` until its sender is used.
pub(super) async fn on_the_wire<M: crate::Middleware>(
    app: App<M>,
) -> (std::net::SocketAddr, tokio::sync::oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>) {
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    (addr, stop, server)
}

#[tokio::test]
async fn a_host_refusal_does_not_advertise_the_routes_methods() {
    for own in [false, true] {
        let app = App::new(wire_url::router()).policy(crate::security::Policy::new().host("shop.example")).test_connection(own);
        let (addr, stop, server) = on_the_wire(app).await;
        for path in ["/spec", "/lane/spec"] {
            for (host, expected_status, expected_allow) in [("shop.example", 405, Some("GET,HEAD")), ("other.example", 421, None)]
            {
                let request = format!("OPTIONS {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
                let (status, head, _) = Wire::to(addr).await.ask(request.as_bytes()).await;
                let allow = head.lines().filter_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("allow").then(|| value.trim())
                });
                assert_eq!(status, expected_status, "{own} {host} {path}");
                assert!(allow.eq(expected_allow), "unexpected Allow header: {own} {host} {path}");
            }
        }
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
    }
}

/// What RFC 9112 3.2 has a server answer `400`, sent over a connection byte for byte: an
/// HTTP/1.1 request with no `Host` line, any with more than one, or with one that is not a host
/// and maybe a port. Each is refused before anything of the app runs, at a route through the
/// stages and at one outside them, and the connection answers the next request: the server
/// read the whole message, so nothing asks it to close (9.3); where the message's body has not
/// arrived, the connection ends after the answer. A request-target that names its own host is
/// held to the same, by Corten's choice: its host and port are read where `Host` would be, and
/// one with a user, a port that is no number or an address in brackets that is not IPv6 is
/// refused. Of the rest of a request-target, one with a byte outside ASCII and `*` with a method
/// that is not `OPTIONS` are refused the same way (3.2, 3.2.4); `OPTIONS *` is answered for the
/// server (`204`, with the methods it has), and a `CONNECT` to a host and port with a `501` once
/// its `Host` is one. Each on hyper's connection and on Corten's own.
#[tokio::test]
async fn a_request_http_does_not_allow_is_a_400_and_its_connection_goes_on() {
    for own in [false, true] {
        http_does_not_allow(own).await;
    }
}

async fn http_does_not_allow(own: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    const GOOD: &[u8] = b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n";
    WIRE_RUNS.store(0, Relaxed);
    let app = App::new(wire_url::router()).error_page(test_error_page, ()).test_connection(own);
    let (addr, stop, server) = on_the_wire(app).await;
    let refused: &[&[u8]] = &[
        // No `Host` line; two that differ; two the same.
        b"GET /spec HTTP/1.1\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nHost: other.example.com\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nHost: 127.0.0.1:8080\r\n\r\n",
        // Not a host and maybe a port: a user, a path, nothing, a list.
        b"GET /spec HTTP/1.1\r\nHost: user@127.0.0.1:8080\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1:8080/path\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: \r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1:8080, other.example.com\r\n\r\n",
        // The same at a route outside the stages.
        b"GET /lane/spec HTTP/1.1\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nHost: other.example.com\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nHost: 127.0.0.1:8080\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: user@127.0.0.1:8080\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: 127.0.0.1:8080/path\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: \r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: 127.0.0.1:8080, other.example.com\r\n\r\n",
        // More of each kind: a third line, a port that is no number, a second colon, an address
        // that is not IPv6 in brackets, a second `Host` beside a target of its own kind, and a
        // target that names the host with no `Host` line beside it, or with one that is no host.
        b"GET /spec HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\nhost: localhost\r\nHOST: localhost\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: localhost:http\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: localhost:80:80\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: [localhost]\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: [::1\r\n\r\n",
        b"GET /caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\nHost: localhost\r\n\r\n",
        b"DELETE * HTTP/1.1\r\n\r\n",
        b"GET http://localhost/spec HTTP/1.1\r\n\r\n",
        b"GET http://localhost/spec HTTP/1.1\r\nHost: localhost/spec\r\n\r\n",
        b"GET http://user@localhost/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // A target's own host and port are held to what a `Host` is, beside a `Host` that is
        // one: a port that is no number, an address in brackets that is not IPv6, one with a
        // zone, and a host alone that is none, at a route through the stages and outside them.
        b"GET http://localhost:abc/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET http://[v1.x]/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET http://[fe80::1%25eth0]/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET http://localhost:abc/lane/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET http://[v1.x]/lane/spec HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET localhost:abc HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // No `Host` among other lines, where the first line is not the place to look.
        b"GET /spec HTTP/1.1\r\nAccept: */*\r\nUser-Agent: probe\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\n\r\n",
        // A body the server has read is left behind with its request.
        b"GET /spec HTTP/1.1\r\nHost: a, b\r\nContent-Length: 5\r\n\r\nhello",
        // A target with a byte outside ASCII, in a path or a query, at a route through the
        // stages and outside them, where no URI holds one.
        b"GET /caf\xC3\xA9 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n",
        b"GET /lane/caf\xC3\xA9 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n",
        b"GET /spec?q=caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET /lane/spec?q=caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // The same in a target that names its host, as sent.
        b"GET http://localhost/caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"GET http://127.0.0.1:8080/lane/spec?q=caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // `*` with a method that is not `OPTIONS`.
        b"GET * HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n",
        b"DELETE * HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // A tunnel is held to the same before it is refused as one: no `Host`, one that is no
        // host, two, and a target that is no host and port.
        b"CONNECT localhost:443 HTTP/1.1\r\n\r\n",
        b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost/path\r\n\r\n",
        b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\nHost: example.com:443\r\n\r\n",
        b"CONNECT localhost:abc HTTP/1.1\r\nHost: localhost\r\n\r\n",
        // And to a port, which a tunnel's target must have, of no more than 65535.
        b"CONNECT localhost: HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"CONNECT localhost HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"CONNECT localhost:65536 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        b"CONNECT [::1] HTTP/1.1\r\nHost: localhost\r\n\r\n",
    ];
    let mut wire = Wire::to(addr).await;
    for request in refused {
        let asked = format!("{} (own {own})", String::from_utf8_lossy(request));
        let (status, head, body) = wire.ask(request).await;
        assert_eq!((status, body.as_str()), (400, "Bad request."), "{asked:?}: {head}");
        assert!(head.contains("\r\ncontent-type: text/plain; charset=utf-8\r\n"), "{asked:?}: {head}");
        assert!(head.contains("\r\nx-content-type-options: nosniff\r\n"), "{asked:?}: {head}");
        assert!(head.contains("\r\ncache-control: private, no-cache\r\n"), "{asked:?}: {head}");
        assert_eq!(WIRE_RUNS.load(Relaxed), 0, "{asked:?} reached a handler");
        if request.starts_with(b"CONNECT ") {
            assert!(head.contains("\r\nconnection: close\r\n"), "{asked:?}: {head}");
            assert!(!wire.more().await, "open after a refused CONNECT: {asked:?}");
            wire = Wire::to(addr).await;
        } else {
            assert!(!head.contains("\r\nconnection:"), "{asked:?}: {head}");
        }
        // Only a CONNECT refusal requires a new connection for the next request.
        let (status, _, body) = wire.ask(GOOD).await;
        assert_eq!((status, body.as_str()), (200, "word spec"), "after {asked:?}");
        assert_eq!(WIRE_RUNS.swap(0, Relaxed), 1);
    }
    // HTTP/1.0 may leave `Host` out, but not send a wrong one or two; the server closes after an
    // HTTP/1.0 answer, so each has a connection of its own.
    for request in [
        &b"GET /spec HTTP/1.0\r\nHost: 127.0.0.1:8080, other.example.com\r\n\r\n"[..],
        b"GET /lane/spec HTTP/1.0\r\nHost: localhost\r\nHost: localhost\r\n\r\n",
    ] {
        let (status, head, body) = Wire::to(addr).await.ask(request).await;
        assert_eq!((status, body.as_str()), (400, "Bad request."), "{head}");
    }
    assert_eq!(WIRE_RUNS.load(Relaxed), 0);
    // A target that is not UTF-8 fails in the wire parser: an empty `400` and a closed
    // connection, without reaching the app.
    let mut unparsed = Wire::to(addr).await;
    let (status, head, body) = unparsed.ask(b"GET /caf\xE9 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n").await;
    assert_eq!((status, body.as_str()), (400, ""), "{head}");
    assert!(!unparsed.more().await, "open after a request-line that does not parse");

    // What does not change. Each on the one connection, with the answer it had before.
    let answered: &[(&[u8], u16, &str)] = &[
        (GOOD, 200, "word spec"),
        // `Host` after other lines, as some clients write it.
        (b"GET /spec HTTP/1.1\r\nAccept: */*\r\nUser-Agent: probe\r\nHost: localhost\r\n\r\n", 200, "word spec"),
        (b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\nHost: localhost\r\n\r\n", 200, "lane spec"),
        // And there it is held to the app's names as on the first line.
        (b"GET /spec HTTP/1.1\r\nAccept: */*\r\nHost: other.example\r\n\r\n", 421, "Misdirected request."),
        (
            b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\nUser-Agent: probe\r\nHost: other.example\r\n\r\n",
            421,
            "Misdirected request.",
        ),
        (b"GET /lane/spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 200, "lane spec"),
        // The header's name in any case, the host's too; a port, none, or an empty one.
        (b"GET /spec HTTP/1.1\r\nhOsT: LocalHost:8080\r\n\r\n", 200, "word spec"),
        (b"GET /lane/spec HTTP/1.1\r\nHOST: LOCALHOST\r\n\r\n", 200, "lane spec"),
        (b"GET /spec HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, "word spec"),
        (b"GET /spec HTTP/1.1\r\nHost: localhost:\r\n\r\n", 200, "word spec"),
        (b"GET /spec HTTP/1.1\r\nHost: app.localhost:8080\r\n\r\n", 200, "word spec"),
        (b"GET /spec HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", 200, "word spec"),
        // An IPv6 address, in brackets.
        (b"GET /spec HTTP/1.1\r\nHost: [::1]:8080\r\n\r\n", 200, "word spec"),
        (b"GET /lane/spec HTTP/1.1\r\nHost: [::1]\r\n\r\n", 200, "lane spec"),
        (b"GET /spec HTTP/1.1\r\nHost: [2001:db8::7]:8080\r\n\r\n", 200, "word spec"),
        // A target that names the host: it is the one asked for, whatever `Host` names.
        (b"GET http://127.0.0.1:8080/spec HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 200, "word spec"),
        (b"GET http://localhost/lane/spec HTTP/1.1\r\nHost: other.example.com\r\n\r\n", 200, "lane spec"),
        (b"GET http://other.example.com/ HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 421, "Misdirected request."),
        // A host that is one, and not the app's, is still the 421.
        (b"GET /spec HTTP/1.1\r\nHost: rebound.attacker.example:8080\r\n\r\n", 421, "Misdirected request."),
        (b"GET /lane/spec HTTP/1.1\r\nHost: rebound.attacker.example\r\n\r\n", 421, "Misdirected request."),
        (b"GET /spec HTTP/1.1\r\nHost: a.example,b.example\r\n\r\n", 421, "Misdirected request."),
        // A path percent-encoded, as a browser sends one, and a query.
        (b"GET /caf%C3%A9 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 200, "word caf\u{e9}"),
        (b"GET /lane/caf%C3%A9 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 200, "lane caf\u{e9}"),
        (b"GET /spec?q=caf%C3%A9 HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, "word spec"),
        // A fragment is taken off by `http` before the check reads the target, a byte outside
        // ASCII in it included: the path is what is answered.
        (b"GET /spec#caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, "word spec"),
        (b"GET /lane/spec?q=1#caf\xC3\xA9 HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, "lane spec"),
        // `OPTIONS *` asks what the server supports: no handler runs.
        (b"OPTIONS * HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 204, ""),
        // A tunnel is not made, whatever host it names, nor is its `Host` held to the app's names.
        (b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n", 501, "Not implemented."),
        (b"CONNECT 127.0.0.1:8080 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n", 501, "Not implemented."),
        (b"CONNECT [::1]:65535 HTTP/1.1\r\nHost: localhost\r\n\r\n", 501, "Not implemented."),
        (b"CONNECT localhost:0 HTTP/1.1\r\nHost: localhost\r\n\r\n", 501, "Not implemented."),
        // A wire CONNECT must name an authority even when its path would have matched a route.
        (b"CONNECT /spec HTTP/1.1\r\nHost: localhost\r\n\r\n", 400, "Bad request."),
    ];
    let mut runs = 0;
    for (request, status, body) in answered {
        let asked = format!("{} (own {own})", String::from_utf8_lossy(request));
        let (answered, head, text) = wire.ask(request).await;
        assert_eq!(answered, *status, "{asked:?}: {head}{text}");
        if !body.is_empty() {
            assert_eq!(text, *body, "{asked:?}");
        }
        runs += usize::from(*status == 200);
        assert_eq!(WIRE_RUNS.load(Relaxed), runs, "{asked:?}");
        if request.starts_with(b"CONNECT ") {
            assert!(!wire.more().await, "open after a refused CONNECT: {asked:?}");
            wire = Wire::to(addr).await;
        }
    }
    // `OPTIONS *` says the methods the app's routes have, and every app has `GET`, `HEAD` and
    // `OPTIONS`; `*` with no `Host` is refused as any request with none is.
    let (status, head, _) = wire.ask(b"OPTIONS * HTTP/1.1\r\nHost: localhost\r\n\r\n").await;
    assert_eq!(status, 204, "own {own}: {head}");
    assert!(head.contains("\r\nallow: GET,HEAD,OPTIONS\r\n"), "own {own}: {head}");
    let (status, head, _) = wire.ask(b"OPTIONS * HTTP/1.1\r\n\r\n").await;
    assert_eq!(status, 400, "own {own}: {head}");
    // HTTP/1.0 has no `Host` to send, and is answered as before, at both routes; a tunnel with
    // none is refused as one.
    for (request, status, body) in [
        (&b"GET /spec HTTP/1.0\r\n\r\n"[..], 200, "word spec"),
        (b"GET /lane/spec HTTP/1.0\r\n\r\n", 200, "lane spec"),
        (b"CONNECT localhost:443 HTTP/1.0\r\n\r\n", 501, "Not implemented."),
    ] {
        let (answered, head, text) = Wire::to(addr).await.ask(request).await;
        assert_eq!((answered, text.as_str()), (status, body), "own {own}: {head}");
    }
    // A refused request whose body has not arrived: the server cannot tell where the next
    // request starts, so after the `400` the connection ends, at both routes.
    WIRE_RUNS.store(0, Relaxed);
    for request in [
        &b"GET /spec HTTP/1.1\r\nHost: a, b\r\nContent-Length: 5\r\n\r\n"[..],
        b"POST /lane/spec HTTP/1.1\r\nContent-Length: 5\r\n\r\n",
    ] {
        let mut unread = Wire::to(addr).await;
        let (status, head, body) = unread.ask(request).await;
        assert_eq!((status, body.as_str()), (400, "Bad request."), "{head}");
        assert!(!unread.more().await, "open after a refused request whose body did not arrive: {head}");
    }
    assert_eq!(WIRE_RUNS.load(Relaxed), 0);
    drop(wire);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    // An app that answers to any host reads the same rules: what it gives up is the names.
    WIRE_RUNS.store(0, Relaxed);
    let any = App::new(wire_url::router()).policy(crate::security::Policy::new().any_host()).test_connection(own);
    let (addr, stop, server) = on_the_wire(any).await;
    let mut wire = Wire::to(addr).await;
    for request in [
        &b"GET /spec HTTP/1.1\r\n\r\n"[..],
        b"GET /lane/spec HTTP/1.1\r\n\r\n",
        b"GET /spec HTTP/1.1\r\nHost: shop.example\r\nHost: shop.example\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nHost: user@shop.example\r\n\r\n",
        b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\nHost: shop.example/x\r\n\r\n",
        b"GET http://shop.example:abc/spec HTTP/1.1\r\nHost: shop.example\r\n\r\n",
        b"GET http://[v1.x]/lane/spec HTTP/1.1\r\nHost: shop.example\r\n\r\n",
        b"GET /lane/caf\xC3\xA9 HTTP/1.1\r\nHost: shop.example\r\n\r\n",
        b"PUT * HTTP/1.1\r\nHost: shop.example\r\n\r\n",
    ] {
        let (status, head, body) = wire.ask(request).await;
        assert_eq!((status, body.as_str()), (400, "Bad request."), "{head}");
    }
    assert_eq!(WIRE_RUNS.load(Relaxed), 0);
    for (request, body) in [
        (&b"GET /spec HTTP/1.1\r\nHost: shop.example:8443\r\n\r\n"[..], "word spec"),
        (b"GET /lane/spec HTTP/1.1\r\nHost: rebound.attacker.example\r\n\r\n", "lane spec"),
        (b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\nHost: other.example\r\n\r\n", "lane spec"),
        (b"GET /lane/caf%C3%A9 HTTP/1.1\r\nHost: shop.example\r\n\r\n", "lane caf\u{e9}"),
    ] {
        let (status, head, text) = wire.ask(request).await;
        assert_eq!((status, text.as_str()), (200, body), "{head}");
    }
    drop(wire);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    // A layer of the app's that gives each request another body and runs it on a task of its
    // own takes nothing from this: the server marked the request it read, and the mark goes
    // where the request goes.
    WIRE_RUNS.store(0, Relaxed);
    let layered = App::new(wire_url::router())
        .layer(OuterFn(|req: crate::http::Request, next: crate::Router| async move {
            let req = req.map(|body| Body::new(http_body_util::Limited::new(body, 1 << 20)));
            tokio::spawn(next.oneshot(req)).await.unwrap().unwrap()
        }))
        .test_connection(own);
    let (addr, stop, server) = on_the_wire(layered).await;
    let mut wire = Wire::to(addr).await;
    for request in [&b"GET /spec HTTP/1.1\r\n\r\n"[..], b"GET /lane/spec HTTP/1.1\r\nAccept: */*\r\n\r\n"] {
        let (status, head, body) = wire.ask(request).await;
        assert_eq!((status, body.as_str()), (400, "Bad request."), "{head}");
    }
    assert_eq!(WIRE_RUNS.load(Relaxed), 0);
    let (status, head, body) = wire.ask(GOOD).await;
    assert_eq!((status, body.as_str()), (200, "word spec"), "{head}");
    let (status, head, body) = Wire::to(addr).await.ask(b"GET /lane/spec HTTP/1.0\r\n\r\n").await;
    assert_eq!((status, body.as_str()), (200, "lane spec"), "{head}");
    drop(wire);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Turns away a request that says `x-flood`, as a rate limit does.
struct Flood;

impl crate::Middleware for Flood {
    async fn call(&self, req: crate::http::Request, next: impl crate::middleware::Next) -> crate::http::Response {
        if req.headers().contains_key("x-flood") {
            return crate::http::IntoResponse::into_response(crate::Refused::too_many(Duration::from_secs(30)));
        }
        next.run(req).await
    }
}

/// The methods the app has are the `Allow` of its `204` to `OPTIONS *` alone, those of every
/// route (a `POST` and a `PUT` here, beside the `GET`, `HEAD` and `OPTIONS` every app has): a
/// refusal of the same request, the host check's `421` or `400` or a middleware's `429`, carries
/// none. On hyper's connection and on Corten's own.
#[tokio::test]
async fn only_the_answer_to_options_star_says_what_the_server_allows() {
    for own in [false, true] {
        let routes = Table::new()
            .route("/", get(|| async { "home" }))
            .route("/save", crate::router::post(|| async { "saved" }))
            .route("/swap", crate::router::put(|| async { "swapped" }));
        let app = App::new(Routes::from(routes)).middleware(Flood).test_connection(own);
        let (addr, stop, server) = on_the_wire(app).await;
        let mut wire = Wire::to(addr).await;
        for (request, status) in [
            (&b"OPTIONS * HTTP/1.1\r\nHost: localhost\r\n\r\n"[..], 204),
            (b"OPTIONS * HTTP/1.1\r\nHost: other.example\r\n\r\n", 421),
            (b"OPTIONS * HTTP/1.1\r\n\r\n", 400),
            (b"OPTIONS * HTTP/1.1\r\nHost: localhost\r\nx-flood: 1\r\n\r\n", 429),
        ] {
            let (answered, head, _) = wire.ask(request).await;
            assert_eq!(answered, status, "own {own}: {head}");
            let allow = head.contains("\r\nallow: GET,HEAD,POST,PUT,OPTIONS\r\n");
            assert_eq!((allow, head.contains("\r\nallow:")), (status == 204, status == 204), "own {own}: {head}");
        }
        drop(wire);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
    }
}

/// A layout with an inline script of its own, which takes the request's nonce.
#[crate::component]
fn Inline<'a>(req: &'a Req) -> impl Document + 'a {
    html! {
        <html>
            <head>
                <title>"Inline"</title>
                <Corten />
                <script nonce={req.nonce()}>"1"</script>
            </head>
            <body><main></main></body>
        </html>
    }
}

/// A page in the `Inline` layout, marked for shared caches.
pub(super) async fn inline_page(req: Req) -> Public<HtmlResult> {
    Public::new(std::time::Duration::from_secs(60), req.page(Inline { req: &req }))
}

/// The same page with the default caching.
pub(super) async fn inline_default_page(req: Req) -> HtmlResult {
    req.page(Inline { req: &req })
}

#[tokio::test]
async fn the_csp_allows_no_inline_script_and_a_nonce_only_when_the_shell_asks() {
    let (_, headers, body) = call(app(routes(), None), "GET", None).await;
    let csp = headers["content-security-policy"].to_str().unwrap();
    // The page has no inline script for the policy to allow: scripts import Corten's modules by URL.
    assert!(csp.contains("script-src 'self';") && !csp.contains("nonce"), "{csp}");
    assert!(!body.contains("importmap") && !body.contains("<script>"), "{body}");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["cross-origin-opener-policy"], "same-origin");
    let (_, again, same) = call(app(routes(), None), "GET", None).await;
    assert_eq!(
        (again["content-security-policy"].clone(), same),
        (headers["content-security-policy"].clone(), body),
        "the same bytes"
    );

    let inline = || App::new(Routes::from(Table::new().route("/", get(inline_page)))).router();
    let (_, headers, body) = call(inline(), "GET", None).await;
    let csp = headers["content-security-policy"].to_str().unwrap();
    let nonce = csp.split("'nonce-").nth(1).unwrap().split('\'').next().unwrap();
    assert!(body.contains(&format!(r#"<script nonce="{nonce}">1</script>"#)), "{body}");
    let (_, again, _) = call(inline(), "GET", None).await;
    assert_ne!(again["content-security-policy"], headers["content-security-policy"], "a fresh nonce per request");
    let popups = App::new(Routes::from(routes())).policy(crate::security::Policy::new().allow_popups()).router();
    let (_, popups, _) = call(popups, "GET", None).await;
    assert_eq!(popups["cross-origin-opener-policy"], "same-origin-allow-popups");
}

#[tokio::test]
async fn the_app_refuses_cross_site_writes() {
    let router = app(routes(), None);
    let req = |site: &'static str| {
        Request::post("/").header("sec-fetch-site", site).header("corten", "action").body(Body::empty()).unwrap()
    };
    assert_eq!(router.clone().oneshot(req("cross-site")).await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(router.oneshot(req("same-origin")).await.unwrap().status(), StatusCode::OK);
}

/// A proxy may forward the whole target. The port is part of its authority, rather than
/// the port of the connection to the proxy or the value of the separate Host line.
#[tokio::test]
async fn absolute_target_names_the_origin_of_a_write() {
    use crate::security::Policy;
    for (policy, path_status) in
        [(Policy::new(), StatusCode::MISDIRECTED_REQUEST), (Policy::new().any_host(), StatusCode::NO_CONTENT)]
    {
        let routes = Table::new().route("/", crate::router::post(|| async { StatusCode::NO_CONTENT }));
        let router = App::new(Routes::from(routes)).policy(policy).router();
        // The in-process router did not read an HTTP/1.1 message from a connection. No Host
        // line is required here, but the authority is still available to the origin check.
        let no_line = Request::post("http://localhost/").header("origin", "http://localhost").body(Body::empty()).unwrap();
        assert_eq!(router.clone().oneshot(no_line).await.unwrap().status(), StatusCode::NO_CONTENT);
        let path = Request::post("/").header("host", "proxy.example").body(Body::empty()).unwrap();
        assert_eq!(router.clone().oneshot(path).await.unwrap().status(), path_status);
        for (target, origin, site, expected) in [
            ("http://localhost/", "http://localhost", None, StatusCode::NO_CONTENT),
            ("http://localhost/", "http://proxy.example", None, StatusCode::FORBIDDEN),
            ("http://localhost:8000/", "http://localhost:8000", None, StatusCode::NO_CONTENT),
            ("http://localhost:8000/", "http://localhost", None, StatusCode::FORBIDDEN),
            ("http://localhost:80/", "http://localhost", None, StatusCode::NO_CONTENT),
            ("https://localhost/", "https://localhost:443", None, StatusCode::NO_CONTENT),
            ("http://localhost/", "http://localhost", Some("cross-site"), StatusCode::FORBIDDEN),
            ("http://localhost/", "http://localhost", Some("same-origin"), StatusCode::NO_CONTENT),
        ] {
            let mut req = Request::post(target).header("host", "proxy.example").header("origin", origin);
            if let Some(site) = site {
                req = req.header("sec-fetch-site", site);
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), expected, "{target} {origin} {site:?}");
        }
    }
}

#[tokio::test]
async fn an_absolute_form_write_over_a_connection_reaches_the_named_route() {
    let routes = Table::new().route("/", crate::router::post(|| async { StatusCode::NO_CONTENT }));
    let (addr, stop, server) = on_the_wire(App::new(Routes::from(routes))).await;
    let mut wire = Wire::to(addr).await;
    let (status, _, _) = wire
        .ask(b"POST http://localhost/ HTTP/1.1\r\nHost: proxy.example\r\nOrigin: http://localhost\r\nContent-Length: 0\r\n\r\n")
        .await;
    assert_eq!(status, 204);
    let (status, _, _) = wire
        .ask(b"POST http://localhost/ HTTP/1.1\r\nHost: proxy.example\r\nOrigin: http://other.example\r\nContent-Length: 0\r\n\r\n")
        .await;
    assert_eq!(status, 403);
    drop(wire);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[test]
fn an_authority_form_target_supplies_the_origin_comparisons_port() {
    let policy = crate::security::Policy::new();
    let req = Request::builder()
        .method(http::Method::CONNECT)
        .uri("shop.example:8443")
        .header("origin", "https://shop.example:8443")
        .header("host", "shop.example")
        .body(())
        .unwrap();
    assert!(policy.same_origin(req.method(), req.uri(), req.headers()));
}

#[test]
fn an_https_only_policy_checks_the_origin_against_the_supplied_target() {
    let policy = crate::security::Policy::new().hsts();
    let uri = http::Uri::from_static("https://shop.example/");
    for (origin, allowed) in [("https://shop.example", true), ("http://shop.example", false)] {
        let req = Request::post(uri.clone()).header("origin", origin).header("host", "proxy.example").body(()).unwrap();
        assert_eq!(policy.same_origin(req.method(), req.uri(), req.headers()), allowed, "{origin}");
    }
}

/// A write redirected to an origin the form's page does not allow in `form-action` is an error in
/// a debug build, as the browser stops it there; one the policy allows, a path, a page's own
/// host and a `GET` are not, and an area's policy or the sending page's counts.
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_write_redirected_outside_form_action_is_an_error_in_debug_builds() {
    use crate::security::Policy;
    let to = |uri: &'static str| {
        crate::router::post(move |req: Req| async move {
            let uri: http::Uri = uri.parse().unwrap();
            req.redirect::<()>(&uri)
        })
    };
    let routes = Table::new()
        .route("/sibling", to("http://localhost:9999/account"))
        .route("/pay", to("https://pay.example/checkout?o=1"))
        .route("/sub", to("https://id.shop.example/login"))
        .route("/own", to("http://app.localhost/done"))
        .route("/path", to("/done"))
        .route("/public", to("https://app.localhost/done"))
        .route("/else", to("https://else.example/x"))
        .route(
            "/relay",
            crate::router::post(|| async {
                let mut headers = http::HeaderMap::new();
                headers.insert(http::header::LOCATION, http::HeaderValue::from_static("https://upstream.example/x"));
                crate::Relay::new(StatusCode::FOUND, headers, Body::empty())
            }),
        )
        .route(
            "/read",
            get(|req: Req| async move { req.redirect::<()>(&"https://else.example/".parse::<http::Uri>().unwrap()) }),
        );
    let policy = Policy::new()
        .form_action("https://pay.example")
        .form_action("https://*.shop.example")
        .allow_origin("https://idp.example");
    let router = App::new(Routes::from(routes))
        .policy(policy)
        .area(|area| checkout_url::area(area).policy(|p| p.form_action("http://localhost:9999")))
        .router();
    let send = |path: &'static str, method: &'static str, headers: &'static [(&'static str, &'static str)]| {
        let router = router.clone();
        async move {
            let mut req = Request::builder().method(method).uri(path).header("accept", "text/html");
            for (name, value) in headers {
                req = req.header(*name, *value);
            }
            let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            let status = res.status();
            let body = crate::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            (status, String::from_utf8(body.to_vec()).unwrap())
        }
    };
    for mode in [&[][..], &[("corten", "action")][..], &[("corten", "action"), ("sec-fetch-mode", "cors")][..]] {
        let (status, _) = send("/else", "POST", mode).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{mode:?}");
    }
    let (status, _) = send("http://app.localhost/own", "POST", &[("host", "proxy.example")]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "a redirect to the target's own host is 'self'");
    // Without a Referer the form may be on any of the app's pages: the checkout area allows this.
    let (status, _) = send("/sibling", "POST", &[]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "some page of the app allows it");
    // A script's own fetch is held to connect-src, not form-action.
    let (status, _) = send("/sibling", "POST", &[("sec-fetch-mode", "cors"), ("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "a fetch");
    // A relayed answer is passed on as it came.
    let (status, _) = send("/relay", "POST", &[]).await;
    assert_eq!(status, StatusCode::FOUND, "a relay");
    // Behind a proxy that rewrites Host, the page's origin is the browser's Origin.
    const PROXIED: &[(&str, &str)] =
        &[("host", "127.0.0.1:3000"), ("origin", "https://app.localhost"), ("sec-fetch-site", "same-origin")];
    let (status, _) = send("/public", "POST", PROXIED).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the page's own origin");
    const PLAIN: &[(&str, &str)] =
        &[("host", "app.localhost"), ("origin", "http://app.localhost"), ("sec-fetch-site", "same-origin")];
    let (status, _) = send("/public", "POST", PLAIN).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "an http page may go to its https origin");
    const SECURE: &[(&str, &str)] =
        &[("host", "app.localhost"), ("origin", "https://app.localhost"), ("sec-fetch-site", "same-origin")];
    let (status, _) = send("/own", "POST", SECURE).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "an https page's form may not go to http");
    for path in ["/pay", "/sub", "/path"] {
        let (status, _) = send(path, "POST", &[]).await;
        assert!(status == StatusCode::SEE_OTHER, "{path}: {status}");
    }
    let (status, _) = send("/own", "POST", &[("host", "app.localhost")]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the request's own host is 'self'");
    let (status, _) = send("/own", "POST", &[]).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "with no Host, an address is another origin");
    let (status, _) = send("/read", "GET", &[]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "a GET is not held to form-action");
    // An area's policy holds a write at its path, and the page the form was on counts too.
    let (status, _) = send("/checkout/go", "POST", &[]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the area allows it");
    const FROM_AREA: &[(&str, &str)] = &[("host", "app.localhost"), ("referer", "http://app.localhost/checkout?step=2")];
    let (status, _) = send("/sibling", "POST", FROM_AREA).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the form's page, in the area, allows it");
    // A post from another site's page (an identity provider's form_post) is that page's policy's.
    const IDP: &[(&str, &str)] =
        &[("host", "app.localhost"), ("origin", "https://idp.example"), ("sec-fetch-site", "cross-site")];
    assert_eq!(send("/else", "POST", IDP).await.0, StatusCode::SEE_OTHER, "cross-site");
    const IDP_OLD: &[(&str, &str)] = &[("host", "app.localhost"), ("origin", "https://idp.example")];
    assert_eq!(send("/else", "POST", IDP_OLD).await.0, StatusCode::SEE_OTHER, "another origin, no Sec-Fetch-Site");
    // A test that names no host and sends the form's page is held to that page's policy.
    let (status, _) = send("/sibling", "POST", &[("referer", "http://app.localhost/news")]).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "the Referer alone says the page");
    const FROM_NEWS: &[(&str, &str)] = &[("host", "app.localhost"), ("referer", "http://app.localhost/news")];
    let (status, _) = send("/sibling", "POST", FROM_NEWS).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "the news page does not allow it");
    // A Referer of `/` is what any page under a referrer policy that sends only the origin sends
    // (one the page set itself included): it names no page.
    const ROOT: &[(&str, &str)] = &[("host", "app.localhost"), ("referer", "http://app.localhost/")];
    let (status, _) = send("/sibling", "POST", ROOT).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "a Referer of / may be any page");
    // Other ways a browser says the page is not one of the app's, and the bodies a form sends.
    for site in ["same-site", "none"] {
        let headers: &'static [(&'static str, &'static str)] = match site {
            // Allowed by `allow_origin`, else the write is refused before the check.
            "same-site" => &[("host", "app.localhost"), ("origin", "https://idp.example"), ("sec-fetch-site", "same-site")],
            _ => &[("host", "app.localhost"), ("origin", "http://app.localhost"), ("sec-fetch-site", "none")],
        };
        assert_eq!(send("/else", "POST", headers).await.0, StatusCode::SEE_OTHER, "{site}");
    }
    for body in ["multipart/form-data; boundary=x", "text/plain"] {
        let headers: &'static [(&'static str, &'static str)] = match body {
            "text/plain" => &[("content-type", "text/plain")],
            _ => &[("content-type", "multipart/form-data; boundary=x")],
        };
        assert_eq!(send("/else", "POST", headers).await.0, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    }
    // An https page's Origin and a Host that writes its default port are the same origin.
    const PORT: &[(&str, &str)] =
        &[("host", "app.localhost:443"), ("origin", "https://app.localhost"), ("sec-fetch-site", "same-origin")];
    assert_eq!(send("/public", "POST", PORT).await.0, StatusCode::SEE_OTHER, "Host with :443");
    // A browser that does not say the page's origin is not checked.
    const NULL: &[(&str, &str)] = &[("host", "127.0.0.1:3000"), ("origin", "null"), ("sec-fetch-site", "same-origin")];
    let (status, _) = send("/else", "POST", NULL).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "Origin: null");
    // A Host with its scheme's default port is the same host.
    let (status, _) = send("/own", "POST", &[("host", "app.localhost:80")]).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "Host with :80");
    // Only the form's page's policy counts, not the one at the path it posts to.
    const FROM_HOME: &[(&str, &str)] = &[
        ("host", "app.localhost"),
        ("origin", "http://app.localhost"),
        ("sec-fetch-site", "same-origin"),
        ("referer", "http://app.localhost/news"),
    ];
    let (status, _) = send("/checkout/go", "POST", FROM_HOME).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "the news page does not allow it");
    // A browser that sends no page (no-referrer) may be on any of the app's pages.
    const NO_PAGE: &[(&str, &str)] =
        &[("host", "app.localhost"), ("origin", "http://app.localhost"), ("sec-fetch-site", "same-origin")];
    let (status, _) = send("/sibling", "POST", NO_PAGE).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "some page of the app allows it");
    let (status, _) = send("/pay", "POST", NO_PAGE).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
}

/// The 500 says which origin and what allows it, under `corten dev`; a sign-in on another origin
/// is checked as a redirect is.
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_redirect_outside_form_action_names_the_origin_and_a_sign_in_is_checked() {
    let routes = Table::new()
        .route(
            "/go",
            crate::router::post(|req: Req| async move {
                req.redirect::<()>(&"https://else.example/x?y=1".parse::<http::Uri>().unwrap())
            }),
        )
        .route("/account", crate::router::post(|_: Caller<Elsewhere>| async { "saved" }))
        .route(
            "/cookie",
            crate::router::post(|| async {
                use crate::http::header;
                use crate::http::HeaderValue;
                use crate::response::IntoResponse;
                let mut res = StatusCode::SEE_OTHER.into_response();
                let headers = res.headers_mut();
                headers.insert(header::LOCATION, HeaderValue::from_static("//user:pw@else.example/secret?token=abc"));
                headers.append(header::SET_COOKIE, HeaderValue::from_static("a=1"));
                headers.append(header::SET_COOKIE, HeaderValue::from_static("b=2"));
                res
            }),
        );
    let dev = App::new(Routes::from(routes.clone())).dev(true).router();
    let (status, _, body) = call_with(dev.clone(), "POST", "/go", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains("https://else.example") && body.contains("Policy::form_action"), "{body}");
    assert!(!body.contains("/x?y=1"), "the origin alone: {body}");
    assert!(body.contains("send a Host in the test"), "no host is known: {body}");
    let (status, headers, body) = call_with(dev.clone(), "POST", "/cookie", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let cookies: Vec<_> = headers.get_all("set-cookie").iter().collect();
    assert_eq!(cookies, ["a=1", "b=2"], "the handler's cookies are kept");
    assert!(!headers.contains_key("location"));
    assert!(body.contains("else.example") && !body.contains("token") && !body.contains("pw@"), "the origin alone: {body}");
    let (status, _, body) = call_with(dev, "POST", "/account", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert!(body.contains("https://id.example") && body.contains("Policy::form_action"), "{body}");
    let allowed = App::new(Routes::from(routes.clone())).policy(crate::security::Policy::new().form_action("https://id.example"));
    let (status, ..) = call_with(allowed.router(), "POST", "/account", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "allowed, it is the sign-in redirect");
    let (status, _, body) =
        call_with(App::new(Routes::from(routes.clone())).router(), "POST", "/go", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains("https://else.example") && body.contains("Policy::form_action"), "outside dev too: {body}");
    let (status, _, body) =
        call_with(App::new(Routes::from(routes.clone())).router(), "POST", "/account", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains("https://id.example"), "a sign-in's outside dev too: {body}");
    // A report-only policy stops nothing.
    let watching = App::new(Routes::from(routes)).policy(crate::security::Policy::new().report_only());
    let (status, ..) = call_with(watching.router(), "POST", "/go", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "report-only");
}

/// `resend_to` answers a write with a 307 to a page of the app in every mode, so the browser (or a
/// `data-patch` form's fetch, which follows it) sends the same form there with the cookie set
/// beside it; on a `GET` it is an error that says to redirect (#717).
#[tokio::test]
async fn a_write_resends_its_form_with_a_307_in_every_mode() {
    #[derive(crate::Route)]
    #[route("/items/{id}")]
    struct Item<'a> {
        id: &'a str,
    }
    async fn start(req: Req) -> HtmlResult {
        let to = crate::Local::parse("/start/again?x=1").unwrap();
        Ok(req.resend_to(&to)?.with_cookie(crate::security::cookie::SetCookie::new("guest", "g1")))
    }
    let routes = Table::new()
        .route("/start", get(start).post(start))
        .route("/item", crate::router::post(|req: Req| async move { req.resend_to::<()>(&Item { id: "7" }) }));
    let router = App::new(Routes::from(routes)).router();
    for mode in [None, Some("action")] {
        let (status, headers, _) = call_with(router.clone(), "POST", "/start", mode, None).await;
        assert_eq!(
            (status, &headers["location"]),
            (StatusCode::TEMPORARY_REDIRECT, &"/start/again?x=1".parse().unwrap()),
            "{mode:?}"
        );
        assert!(headers["set-cookie"].to_str().unwrap().starts_with("guest=g1;"), "{mode:?}");
        assert!(!headers.contains_key("corten-location"), "a fetch follows a 307 itself: {mode:?}");
        let (status, headers, _) = call_with(router.clone(), "POST", "/item", mode, None).await;
        assert_eq!(
            (status, &headers["location"]),
            (StatusCode::TEMPORARY_REDIRECT, &"/items/7".parse().unwrap()),
            "a typed route: {mode:?}"
        );
    }
    for mode in [None, Some("nav")] {
        let (status, headers, _) = call_with(router.clone(), "GET", "/start", mode, None).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "a GET is redirected, not resent: {mode:?}");
        assert!(!headers.contains_key("location") && !headers.contains_key("set-cookie"), "{mode:?}");
    }
    // A catch-all value that begins with `/` stays a path on this site (`/%2F..`, #727), so the
    // form goes there. A PUT, which the debug build's form-action check does not read. An address
    // a hand-written Route writes off the site is refused: a_path_that_starts_with_a_parameter_...
    #[derive(crate::Route)]
    #[route("/{*rest}")]
    struct Rest<'a> {
        rest: &'a str,
    }
    let off = Table::new()
        .route("/off", crate::router::put(|req: Req| async move { req.resend_to::<()>(&Rest { rest: "/evil.example/x" }) }));
    let (status, headers, _) = call_with(App::new(Routes::from(off)).router(), "PUT", "/off", None, None).await;
    assert_eq!((status, &headers["location"]), (StatusCode::TEMPORARY_REDIRECT, &"/%2Fevil.example/x".parse().unwrap()));
}

/// Only a form's post is checked (a form sends nothing else), a test's request is on the app's
/// own names, and a page whose policy sends only its origin as `Referer` may be any page.
#[cfg(debug_assertions)]
#[tokio::test]
async fn only_a_form_post_is_checked_against_form_action() {
    use crate::security::{Policy, Referrer};
    let to = |uri: &'static str| {
        move |req: Req| async move {
            let uri: http::Uri = uri.parse().unwrap();
            req.redirect::<()>(&uri)
        }
    };
    let routes = Table::new()
        .route("/else", crate::router::post(to("https://else.example/x")).put(to("https://else.example/x")))
        .route("/canonical", crate::router::post(to("https://app.example/done")))
        .route("/sibling", crate::router::post(to("http://localhost:9999/account")));
    let router = App::new(Routes::from(routes))
        .policy(Policy::new().host("app.example").referrer(Referrer::StrictOrigin))
        .area(|area| checkout_url::area(area).policy(|p| p.form_action("http://localhost:9999")))
        .router();
    let send = |method: &'static str, path: &'static str, headers: &'static [(&'static str, &'static str)]| {
        let router = router.clone();
        async move {
            let mut req = Request::builder().method(method).uri(path).header("accept", "text/html");
            for (name, value) in headers {
                req = req.header(*name, *value);
            }
            router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
        }
    };
    assert_eq!(send("POST", "/else", &[]).await, StatusCode::INTERNAL_SERVER_ERROR, "a form's post");
    const FORM: &[(&str, &str)] = &[("content-type", "application/x-www-form-urlencoded; charset=utf-8")];
    assert_eq!(send("POST", "/else", FORM).await, StatusCode::INTERNAL_SERVER_ERROR, "a form's body");
    assert_eq!(send("PUT", "/else", &[]).await, StatusCode::SEE_OTHER, "no form sends a PUT");
    const JSON: &[(&str, &str)] = &[("content-type", "application/json")];
    assert_eq!(send("POST", "/else", JSON).await, StatusCode::SEE_OTHER, "no form sends JSON");
    assert_eq!(send("POST", "/canonical", &[]).await, StatusCode::SEE_OTHER, "the app's own name, with no Host");
    // Under strict-origin every page's Referer is `/`: the form may be on the checkout page.
    const ROOT: &[(&str, &str)] = &[
        ("host", "app.example"),
        ("origin", "https://app.example"),
        ("sec-fetch-site", "same-origin"),
        ("referer", "https://app.example/"),
    ];
    assert_eq!(send("POST", "/sibling", ROOT).await, StatusCode::SEE_OTHER, "a Referer of / is not the page");
}

/// Someone signed in on another origin's sign-in page.
#[cfg(debug_assertions)]
#[derive(Clone, Hash)]
struct Elsewhere;

#[cfg(debug_assertions)]
impl<S: Sync> crate::Identify<S> for Elsewhere {
    async fn identify(_: &http::request::Parts, _: &S) -> std::result::Result<Self, crate::Refused> {
        Err(crate::Refused::sign_in(&"https://id.example/sign-in".parse::<http::Uri>().unwrap()))
    }
}

#[cfg(debug_assertions)]
#[crate::routes(area = Checkout)]
mod checkout_url {
    #[route("/checkout")]
    pub struct Checkout;

    #[route("/checkout/go", post = checkout_go)]
    pub struct Go;
}

#[cfg(debug_assertions)]
async fn checkout_go(req: Req) -> HtmlResult {
    req.redirect(&"http://localhost:9999/paid".parse::<http::Uri>().unwrap())
}

#[tokio::test]
async fn a_handler_that_takes_the_nonce_gets_the_one_in_the_csp() {
    let routes = Table::new().route(
        "/raw",
        get(|nonce: crate::security::Nonce| async move {
            ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], format!(r#"<script nonce="{}">1</script>"#, nonce.0))
        }),
    );
    let (_, headers, body) = call_with(App::new(Routes::from(routes)).router(), "GET", "/raw", None, None).await;
    let nonce = body.split(r#"nonce=""#).nth(1).unwrap().split('"').next().unwrap();
    assert!(headers["content-security-policy"].to_str().unwrap().contains(&format!("'nonce-{nonce}'")));
}

#[crate::routes]
pub(super) mod policy_url {
    #[route("/", get = policy_page)]
    pub struct Home;

    #[route("/csp-reports", post = policy_reports)]
    pub struct CspReports;
}

/// Where the tests' pages send what their CSP blocks.
async fn policy_reports(_: bytes::Bytes) -> StatusCode {
    StatusCode::NO_CONTENT
}

#[crate::routes(area = Pay)]
mod pay_url {
    #[route("/pay")]
    pub struct Pay;

    #[route("/pay/card", get = policy_page)]
    pub struct Card;
}

/// An area inside `/pay` that adds to it.
#[crate::routes(area = Charts)]
mod charts_url {
    #[route("/pay/charts")]
    pub struct Charts;

    #[route("/pay/charts/week", get = policy_page)]
    pub struct Week;
}

async fn policy_page(req: Req) -> HtmlResult {
    req.test_page("Page", html! { <p>"page"</p> })
}

fn policy_app() -> Router {
    App::new(policy_url::router())
        .policy(crate::security::Policy::new().img_src("https://img.example"))
        .area(|area| pay_url::area(area).policy(|p| p.script_src("https://js.stripe.com").frame_src("https://js.stripe.com")))
        .area(|area| charts_url::area(area).policy(|p| p.allow_style_attributes().script_src("https://js.stripe.com")))
        .router()
}

/// What a page answers: its CSP and its shell key.
async fn csp_and_shell(router: &Router, path: &str) -> (StatusCode, String, String) {
    let res = router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status();
    let csp = res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string();
    let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    let shell = body.split(r#"name="corten-shell" content=""#).nth(1).map_or("", |rest| &rest[..16]).to_string();
    (status, csp, shell)
}

/// No one may frame a page by default, which it says twice (`frame-ancestors 'none'`,
/// `X-Frame-Options: DENY`). An area that lets another origin frame its pages lists it and sends
/// no `X-Frame-Options`, which cannot name one, while the app's other pages keep the denial; an
/// area inside it adds its own; `'self'` alone is `SAMEORIGIN` (#1129).
#[tokio::test]
async fn an_area_lets_the_origins_it_names_frame_its_pages() {
    let framing = |router: &Router, path: &'static str| {
        let router = router.clone();
        async move {
            let res = router.oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
            let csp = res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
            let ancestors = csp.split("; ").find_map(|d| d.strip_prefix("frame-ancestors ")).unwrap().to_string();
            (ancestors, res.headers().get(header::X_FRAME_OPTIONS).map(|v| v.to_str().unwrap().to_string()))
        }
    };
    let router = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.frame_ancestors("https://partner.example")))
        .area(|area| charts_url::area(area).policy(|p| p.frame_ancestors("'self'")))
        .router();
    assert_eq!(framing(&router, "/").await, ("'none'".into(), Some("DENY".into())));
    assert_eq!(framing(&router, "/pay/card").await, ("https://partner.example".into(), None));
    assert_eq!(framing(&router, "/pay/charts/week").await, ("https://partner.example 'self'".into(), None));
    // An unknown URL in the area is answered under its policy, as its pages are.
    assert_eq!(framing(&router, "/pay/nothing").await, ("https://partner.example".into(), None));
    let own = App::new(policy_url::router()).policy(crate::security::Policy::new().frame_ancestors("'self'")).router();
    assert_eq!(framing(&own, "/").await, ("'self'".into(), Some("SAMEORIGIN".into())));
}

/// Who may frame a page another origin may frame stays enforced where its CSP is not: a relayed
/// page that brings its own CSP, or a report-only policy, gets the origins as an enforced
/// `frame-ancestors` of its own. The policy decides `X-Frame-Options` whatever a handler set, and
/// a response that is never a page is framed by no one (#1129).
#[tokio::test]
async fn who_may_frame_a_page_is_enforced_whatever_else_its_answer_or_policy_does() {
    let relayed = || {
        let mut headers = http::HeaderMap::new();
        headers.insert("content-type", "text/html".parse().unwrap());
        headers.insert("content-security-policy", "frame-ancestors *".parse().unwrap());
        headers.insert("x-frame-options", "SAMEORIGIN".parse().unwrap());
        crate::Relay::new(StatusCode::OK, headers, Body::from("<p>upstream</p>"))
    };
    let app = |policy: crate::security::Policy| {
        App::new(Routes::from(
            Table::new()
                .route("/", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], "<p>home</p>") }))
                .route(
                    "/own",
                    get(|| async {
                        ([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::X_FRAME_OPTIONS, "DENY")], "<p>own</p>")
                    }),
                )
                .route("/relayed", get(move || async move { relayed() })),
        ))
        .policy(policy)
        .api::<ApiRoot>(|api| {
            api.route::<ApiRates>(crate::Methods::reads(get(|| async { "rates" })))
                .route::<ApiItems>(crate::Methods::reads(get(|| async { ([(header::X_FRAME_OPTIONS, "SAMEORIGIN")], "items") })))
                .route::<ApiDown>(crate::Methods::reads(get(move || async move { relayed() })))
        })
        .router()
    };
    let all = |headers: &http::HeaderMap, name: http::HeaderName| -> Vec<String> {
        headers.get_all(name).iter().map(|v| v.to_str().unwrap().to_string()).collect()
    };
    let partner = || crate::security::Policy::new().frame_ancestors("https://partner.example");

    let router = app(partner());
    let (_, headers, _) = call_with(router.clone(), "GET", "/relayed", None, Some("text/html")).await;
    assert_eq!(
        all(&headers, header::CONTENT_SECURITY_POLICY),
        ["frame-ancestors *", "frame-ancestors https://partner.example"],
        "the upstream's policy, and the app's origins enforced beside it"
    );
    assert!(!headers.contains_key(header::X_FRAME_OPTIONS), "nor does the upstream's");
    let (_, headers, _) = call_with(router.clone(), "GET", "/own", None, None).await;
    assert!(!headers.contains_key(header::X_FRAME_OPTIONS), "a handler's DENY would block the partner");
    assert_eq!(all(&headers, header::CONTENT_SECURITY_POLICY).len(), 1, "an enforced policy needs no second line");
    let (_, headers, _) = call_with(router.clone(), "GET", "/api/rates", None, None).await;
    assert_eq!(headers["content-security-policy"], "default-src 'none'; frame-ancestors 'none'");
    assert!(!headers.contains_key(header::X_FRAME_OPTIONS), "the enforced CSP denies framing");
    assert!(!headers.contains_key(header::REFERRER_POLICY), "the browser default suffices");
    let (_, headers, _) = call_with(router, "GET", "/api/down", None, None).await;
    assert_eq!(
        all(&headers, header::CONTENT_SECURITY_POLICY),
        ["frame-ancestors *", "frame-ancestors 'none'"],
        "nor by the sites a relayed one names"
    );

    // An upstream's policy cannot widen who frames a page no one may.
    let (_, headers, _) = call_with(app(crate::security::Policy::new()), "GET", "/relayed", None, Some("text/html")).await;
    assert_eq!(all(&headers, header::CONTENT_SECURITY_POLICY), ["frame-ancestors *", "frame-ancestors 'none'"]);
    assert_eq!(headers["x-frame-options"], "DENY");

    let router = app(partner().report_only());
    let (_, headers, _) = call_with(router.clone(), "GET", "/relayed", None, Some("text/html")).await;
    assert_eq!(all(&headers, header::CONTENT_SECURITY_POLICY), ["frame-ancestors *", "frame-ancestors https://partner.example"]);
    assert!(headers["content-security-policy-report-only"].to_str().unwrap().starts_with("default-src 'self'"));
    let (_, headers, _) = call_with(router.clone(), "GET", "/", None, None).await;
    assert!(headers["content-security-policy-report-only"]
        .to_str()
        .unwrap()
        .contains("frame-ancestors https://partner.example;"));
    assert_eq!(all(&headers, header::CONTENT_SECURITY_POLICY), ["frame-ancestors https://partner.example"]);
    assert!(!headers.contains_key(header::X_FRAME_OPTIONS));

    let (_, headers, _) = call_with(router.clone(), "GET", "/api/rates", None, None).await;
    assert_eq!(headers["content-security-policy-report-only"], "default-src 'none'; frame-ancestors 'none'");
    assert!(!headers.contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY", "the only enforced framing denial");
    assert!(!headers.contains_key(header::REFERRER_POLICY));

    let (status, headers, _) = call_with(router.clone(), "GET", "/api/items", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!headers.contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(all(&headers, header::X_FRAME_OPTIONS), ["DENY"], "replaces the handler's SAMEORIGIN");

    let (status, headers, _) = call_with(router.clone(), "GET", "/api/down", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_SECURITY_POLICY_REPORT_ONLY], "default-src 'none'; frame-ancestors 'none'");
    assert_eq!(all(&headers, header::CONTENT_SECURITY_POLICY), ["frame-ancestors *", "frame-ancestors 'none'"]);
    assert_eq!(all(&headers, header::X_FRAME_OPTIONS), ["DENY"], "report-only keeps the fallback even beside enforced CSP");

    let request = Request::get("/api/rates").header(header::HOST, "elsewhere.example").body(Body::empty()).unwrap();
    let refusal = router.oneshot(request).await.unwrap();
    assert_eq!(refusal.status(), StatusCode::MISDIRECTED_REQUEST);
    assert!(!refusal.headers().contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(refusal.headers()[header::X_FRAME_OPTIONS], "DENY");

    // Without another origin, X-Frame-Options enforces it, and the policy's value replaces a handler's.
    let (_, headers, _) = call_with(app(crate::security::Policy::new().report_only()), "GET", "/", None, None).await;
    assert!(!headers.contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(headers["x-frame-options"], "DENY");
    let router = app(crate::security::Policy::new().frame_ancestors("'self'"));
    let (_, headers, _) = call_with(router, "GET", "/own", None, None).await;
    assert_eq!(headers["x-frame-options"], "SAMEORIGIN");
}

/// An area's policy adds to the app's on its pages only, nested areas add up, and a page whose
/// policy differs has another shell key, so a client navigation to it loads the document in full.
#[tokio::test]
async fn an_area_adds_to_the_policy_of_its_pages_only() {
    let router = policy_app();
    let (status, home, home_shell) = csp_and_shell(&router, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(home.contains("img-src 'self' data: https: https://img.example;") && home.contains("frame-src 'none';"), "{home}");
    assert!(!home.contains("stripe") && !home.contains("style-src-attr"), "{home}");
    let (_, card, card_shell) = csp_and_shell(&router, "/pay/card").await;
    assert!(card.contains(" https://js.stripe.com; style-src") && card.contains("frame-src https://js.stripe.com;"), "{card}");
    assert!(card.contains("https://img.example") && !card.contains("style-src-attr"), "the app's sources stay: {card}");
    let (_, week, week_shell) = csp_and_shell(&router, "/pay/charts/week").await;
    assert!(week.contains("frame-src https://js.stripe.com;") && week.ends_with("; style-src-attr 'unsafe-inline'"), "{week}");
    assert_eq!(week.matches("https://js.stripe.com").count(), 2, "a source both areas add is listed once: {week}");
    assert!(
        home_shell != card_shell && card_shell != week_shell && home_shell != week_shell,
        "{home_shell} {card_shell} {week_shell}"
    );
    // An unknown URL in the area is answered under its policy, as its pages are.
    let res = router.clone().oneshot(Request::get("/pay/nothing").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap(), card);
    // A write another site sent to the area is refused under the area's policy too.
    let cross = Request::post("/pay/card").header("sec-fetch-site", "cross-site").body(Body::empty()).unwrap();
    let res = router.clone().oneshot(cross).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap(), card);
    // A page outside every area that adds keeps the shell key it had without any.
    let img = || crate::security::Policy::new().img_src("https://img.example");
    let plain = App::new(policy_url::router()).policy(img()).router();
    assert_eq!(csp_and_shell(&plain, "/").await, (StatusCode::OK, home.clone(), home_shell.clone()));
    // An area that adds only what the app has keeps the app's policy and shell key: a navigation
    // into it is not a full load.
    let same = App::new(policy_url::router())
        .policy(img())
        .area(|area| pay_url::area(area).policy(|p| p.img_src("https://img.example")))
        .router();
    assert_eq!(csp_and_shell(&same, "/pay/card").await, (StatusCode::OK, home, home_shell));
}

/// A document keeps the opener policy and the referrer policy it loaded with. So two areas that
/// both differ from the app, and from each other in one of those alone, have a shell key each: a
/// client navigation from one to the other loads the document in full.
#[tokio::test]
async fn areas_that_differ_in_a_header_that_is_not_the_csp_have_a_shell_key_each() {
    use crate::security::{Referrer, Sources};
    type Set = fn(Sources) -> Sources;
    let pairs: [(&str, Set, Set); 2] = [
        ("the opener policy", |p| p.allow_popups(), |p| p.allow_cross_origin_opener()),
        ("the referrer policy", |p| p.referrer(Referrer::StrictOrigin), |p| p.referrer(Referrer::NoReferrer)),
    ];
    for (what, outer, inner) in pairs {
        let router = App::new(policy_url::router())
            .area(move |area| pay_url::area(area).policy(outer))
            .area(move |area| charts_url::area(area).policy(inner))
            .router();
        let (_, app_csp, app) = csp_and_shell(&router, "/").await;
        let (_, card_csp, card) = csp_and_shell(&router, "/pay/card").await;
        let (_, week_csp, week) = csp_and_shell(&router, "/pay/charts/week").await;
        assert!(app_csp == card_csp && card_csp == week_csp, "{what} is not in the CSP");
        assert!(app != card && card != week && app != week, "{what}: {app} {card} {week}");
    }
}

/// An area that lets a script make its own Trusted Types policy names it on its pages only, which
/// therefore have another shell key; every page requires Trusted Types and allows the runtime's.
#[tokio::test]
async fn an_area_allows_a_trusted_types_policy_on_its_pages_only() {
    let router =
        App::new(policy_url::router()).area(|area| pay_url::area(area).policy(|p| p.trusted_types_policy("stripe"))).router();
    let (_, home, home_shell) = csp_and_shell(&router, "/").await;
    assert!(home.ends_with("; require-trusted-types-for 'script'; trusted-types corten"), "{home}");
    let (_, card, card_shell) = csp_and_shell(&router, "/pay/card").await;
    assert!(card.ends_with("; require-trusted-types-for 'script'; trusted-types corten stripe"), "{card}");
    assert_ne!(home_shell, card_shell);
}

/// Every denied feature, as the app sends them on a full document.
const DENIED: &str = "accelerometer=(), bluetooth=(), camera=(), display-capture=(), geolocation=(), gyroscope=(), \
     hid=(), idle-detection=(), local-fonts=(), magnetometer=(), microphone=(), midi=(), payment=(), serial=(), usb=(), \
     window-management=()";

/// The `Permissions-Policy` of `GET path`, sent in `mode` (`corten: nav`, or `accept` JSON for
/// data).
async fn features<S>(router: &S, path: &str, mode: Option<&str>) -> Option<String>
where
    S: tower::Service<Request<Body>, Response = crate::response::Response, Error: std::fmt::Debug> + Clone,
{
    let mut req = Request::get(path);
    match mode {
        // A data client that takes HTML too: one that does not gets 406 from a page without data.
        Some("data") => req = req.header("accept", "application/json, text/html"),
        Some(mode) => req = req.header("corten", mode),
        None => {}
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    res.headers().get("permissions-policy").map(|value| value.to_str().unwrap().to_string())
}

/// A relayed page that brings a `Permissions-Policy` of its own.
pub(super) async fn relayed_page() -> crate::Relay {
    let mut headers = http::HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, http::HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert("permissions-policy", http::HeaderValue::from_static("camera=(self)"));
    crate::Relay::new(StatusCode::OK, headers, Body::from("<!doctype html><title>Relayed</title>"))
}

/// A relayed page with none, its type written in capitals.
async fn relayed_bare() -> crate::Relay {
    let mut headers = http::HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, http::HeaderValue::from_static("Text/HTML"));
    crate::Relay::new(StatusCode::OK, headers, Body::from("<!doctype html><title>Relayed</title>"))
}

/// `Policy::report_to`: every page's CSP names the endpoint, an area's too, and a full document
/// and the service worker's script say where it is, beside the app's own endpoints; an answer
/// drawn into a page, plain text, a relayed page and an API do not get it, and an API's CSP,
/// which allows nothing, names none.
#[tokio::test]
async fn a_report_endpoint_is_named_by_every_page_s_csp_and_sent_with_a_document() {
    use crate::security::{Feature, Policy};
    let extra = Table::new()
        .route("/text", get(|| async { "plain" }))
        .route("/relayed", get(relayed_page))
        .route(
            "/own",
            get(|req: Req| async move {
                let mut res = req.test_page("Own", html! { <p>"own"</p> }).into_response();
                res.headers_mut().append("reporting-endpoints", http::HeaderValue::from_static(r#"default="/r""#));
                res
            }),
        )
        .route(
            "/own-csp",
            get(|req: Req| async move {
                let mut res = req.test_page("Own", html! { <p>"own"</p> }).into_response();
                res.headers_mut().append("reporting-endpoints", http::HeaderValue::from_static(r#"csp="/elsewhere""#));
                res
            }),
        );
    let mut routes = policy_url::router();
    routes.0 = routes.0.merge(extra);
    let router = App::new(routes)
        .policy(Policy::new().report_to(&policy_url::CspReports))
        .area(|area| pay_url::area(area).policy(|p| p.allow_feature(Feature::Payment)))
        .api(|routes| api_module::api(routes, 100))
        .pwa(crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A")))
        .router();
    let ours = r#"csp="/csp-reports""#;
    let get_with = |path: &'static str, mode: Option<&'static str>| {
        let router = router.clone();
        async move {
            let mut req = Request::get(path);
            if let Some(mode) = mode {
                req = req.header("corten", mode);
            }
            let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            let csp = res.headers().get(header::CONTENT_SECURITY_POLICY).map(|v| v.to_str().unwrap().to_string());
            let sent: Vec<String> =
                res.headers().get_all("reporting-endpoints").iter().map(|v| v.to_str().unwrap().to_string()).collect();
            (csp.unwrap_or_default(), sent)
        }
    };
    for path in ["/", "/pay/card", "/nothing", "/service-worker.js"] {
        let (csp, sent) = get_with(path, None).await;
        assert!(csp.ends_with("; report-to csp"), "{path}: {csp}");
        assert_eq!(sent, [ours], "{path}");
    }
    for (path, mode) in [("/", Some("nav")), ("/", Some("action")), ("/text", None)] {
        let (csp, sent) = get_with(path, mode).await;
        assert!(csp.ends_with("; report-to csp") && sent.is_empty(), "{path} {mode:?} keeps the page's: {sent:?}");
    }
    let (csp, sent) = get_with("/relayed", None).await;
    assert!(sent.is_empty(), "a relayed page keeps its own: {csp} {sent:?}");
    let (csp, sent) = get_with("/v1/items/7", None).await;
    assert!(!csp.contains("report-to") && sent.is_empty(), "an API: {csp} {sent:?}");
    let (_, sent) = get_with("/own", None).await;
    assert_eq!(sent, [r#"default="/r""#, ours], "beside the app's own");
    let (_, sent) = get_with("/own-csp", None).await;
    assert_eq!(sent, [r#"csp="/elsewhere""#], "an answer that names its own csp endpoint keeps it");
    // Under `report_only`, the policy tried names the endpoint, which is what a trial is for.
    let trial = App::new(policy_url::router()).policy(Policy::new().report_only().report_to(&policy_url::CspReports)).router();
    let res = trial.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    let tried = res.headers()[header::CONTENT_SECURITY_POLICY_REPORT_ONLY].to_str().unwrap();
    assert!(tried.ends_with("; report-to csp") && !res.headers().contains_key(header::CONTENT_SECURITY_POLICY), "{tried}");
    assert_eq!(res.headers().get_all("reporting-endpoints").iter().collect::<Vec<_>>(), [ours]);
    // Without it, nothing is named and nothing sent.
    let plain = App::new(policy_url::router()).router();
    let res = plain.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    assert!(!res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("report-to"));
    assert!(!res.headers().contains_key("reporting-endpoints"));
}

/// A URL a browser would send no report to is refused at startup; the app's own route is taken
/// (a route without a `post` does not compile: `Policy::report_to`'s doctest).
#[test]
fn a_report_endpoint_a_browser_would_not_use_is_refused() {
    use crate::security::Policy;
    let takes = |url: &'static str| {
        let uri: http::Uri = url.parse().expect("a URI");
        std::panic::catch_unwind(|| Policy::new().report_to(&uri)).is_ok()
    };
    assert!(std::panic::catch_unwind(|| Policy::new().report_to(&policy_url::CspReports)).is_ok());
    for url in [
        "https://reports.example.com/csp?app=1",
        "http://localhost:3000/r",
        "http://app.localhost/r",
        "http://127.0.0.1/r",
        "http://127.8.0.1/r",
        "http://[::1]:8080/r",
    ] {
        assert!(takes(url), "{url}");
    }
    for url in [
        // A path is the app's route, which is checked as one.
        "/csp-reports",
        "http://reports.example.com/csp",
        "http://127.0.0.1@evil.example/r",
        "http://127.evil.example/r",
        "https://user:pw@reports.example.com/r",
        "http://10.0.0.1/r",
        "ftp://reports.example.com/r",
        "//reports.example.com",
        // A port with no host parses, with an empty host.
        "https://:443/r",
        "csp-reports",
        // A path a Uri holds that the header's quoted string cannot.
        "https://c.example/r\"x",
        "https://c.example/a\\b",
        "https://c.example/é",
    ] {
        assert!(!takes(url), "{url}");
    }
}

/// A full document denies the powerful features, an area allows one on its pages only (with its
/// own shell key, since a document keeps the policy it loaded with), and an answer drawn into a
/// page, plain text or a relayed page's own policy is left alone.
#[tokio::test]
async fn a_full_document_denies_powerful_features_and_an_area_allows_one() {
    use crate::security::Feature;
    let router =
        App::new(policy_url::router()).area(|area| pay_url::area(area).policy(|p| p.allow_feature(Feature::Payment))).router();
    assert_eq!(features(&router, "/", None).await.as_deref(), Some(DENIED));
    assert_eq!(features(&router, "/nothing", None).await.as_deref(), Some(DENIED), "the error page is a document too");
    assert_eq!(features(&router, "/", Some("nav")).await, None, "a navigation is drawn into a page that has its own");
    assert_eq!(features(&router, "/", Some("action")).await, None, "so is a patch");
    assert_eq!(
        features(&router, "/", Some("data")).await.as_deref(),
        Some(DENIED),
        "a data client that takes HTML asked a page, which answers the document"
    );
    let pay = DENIED.replace("payment=(), ", "");
    assert_eq!(features(&router, "/pay/card", None).await, Some(pay.clone()));
    assert_eq!(features(&router, "/pay/nothing", None).await, Some(pay), "an unknown URL in the area");
    assert_ne!(csp_and_shell(&router, "/").await.2, csp_and_shell(&router, "/pay/card").await.2);
    // An area that allows only what the app allows keeps the app's policy and shell key.
    let same = App::new(policy_url::router())
        .policy(crate::security::Policy::new().allow_feature(Feature::Payment))
        .area(|area| pay_url::area(area).policy(|p| p.allow_feature(Feature::Payment)))
        .router();
    assert_eq!(csp_and_shell(&same, "/").await.2, csp_and_shell(&same, "/pay/card").await.2);
    assert_eq!(features(&same, "/", None).await, features(&same, "/pay/card", None).await);

    let other = App::new(Routes::from(
        Table::new()
            .route("/text", get(|| async { "plain" }))
            .route("/relayed", get(relayed_page))
            .route("/bare", get(relayed_bare))
            .route("/file.html", get(|| async { ([(header::CONTENT_TYPE, "text/html")], "<!doctype html><title>F</title>") }))
            .route("/icon.svg", get(|| async { ([(header::CONTENT_TYPE, "image/svg+xml")], "<svg/>") }))
            .route("/feed.xml", get(|| async { ([(header::CONTENT_TYPE, "application/atom+xml")], "<feed/>") }))
            .route("/data.xml", get(|| async { ([(header::CONTENT_TYPE, "Text/XML; charset=utf-8")], "<a/>") }))
            .route("/says-swap", get(|| async { ([("content-type", "text/html"), ("corten-page", "1")], "<p>x</p>") }))
            .route(
                "/patch",
                get(|req: Req| async move {
                    let answer: HtmlResult =
                        req.action().ok_or_else(crate::Error::not_found)?.patch(html! { <p id={QtyId}>"3 left."</p> });
                    answer
                }),
            ),
    ))
    .router();
    assert_eq!(features(&other, "/text", None).await, None, "only a document has features to deny");
    assert_eq!(features(&other, "/relayed", None).await.as_deref(), Some("camera=(self)"), "a relayed page keeps its own");
    assert_eq!(features(&other, "/bare", None).await.as_deref(), Some(DENIED), "the type is read without case");
    assert_eq!(features(&other, "/file.html", None).await.as_deref(), Some(DENIED), "an HTML file the app serves");
    assert_eq!(features(&other, "/icon.svg", None).await.as_deref(), Some(DENIED), "an SVG opened on its own runs scripts");
    assert_eq!(features(&other, "/feed.xml", None).await.as_deref(), Some(DENIED), "a +xml type the browser may draw as XML");
    assert_eq!(features(&other, "/data.xml", None).await.as_deref(), Some(DENIED), "so can text/xml");
    assert_eq!(
        features(&other, "/file.html", Some("nav")).await.as_deref(),
        Some(DENIED),
        "decided by the answer: a navigation fetched an HTML file the browser may load from its cache as the page"
    );
    assert_eq!(features(&other, "/says-swap", Some("nav")).await, None, "the runtime draws it into its page");
    assert_eq!(features(&other, "/patch", Some("action")).await, None, "a patch is drawn into the page too");
    assert_eq!(features(&other, "/patch", None).await.as_deref(), Some(DENIED), "unless a browser loaded it as the page");
    assert_eq!(
        features(&other, "/says-swap", None).await.as_deref(),
        Some(DENIED),
        "a browser's own request loads whatever comes back as the page"
    );

    // Two areas whose policies differ only in a feature have different shell keys.
    let nested = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.allow_feature(Feature::Payment)))
        .area(|area| charts_url::area(area).policy(|p| p.allow_feature(Feature::Camera)))
        .router();
    let (_, pay_csp, pay_shell) = csp_and_shell(&nested, "/pay/card").await;
    let (_, charts_csp, charts_shell) = csp_and_shell(&nested, "/pay/charts/week").await;
    assert_eq!(pay_csp, charts_csp);
    assert_ne!(pay_shell, charts_shell);
    assert_eq!(
        features(&nested, "/pay/charts/week", None).await,
        Some(DENIED.replace("camera=(), ", "").replace("payment=(), ", ""))
    );
}

/// A header of the app's own middleware is kept, every line of it, after Corten's: it denies more
/// than `Feature` names, and the browser reads a feature's last entry.
struct DenyMore;

impl crate::Middleware for DenyMore {
    async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> crate::response::Response {
        let mut res = next.run(req).await;
        res.headers_mut().append("permissions-policy", http::HeaderValue::from_static("fullscreen=()"));
        res.headers_mut().append("permissions-policy", http::HeaderValue::from_static("camera=()"));
        res
    }
}

/// A refused write's error page, saying `text`.
fn refused_page(req: &Req, text: String) -> HtmlResult {
    req.page(html! {
        <html>
            <head>
                <title>"Error"</title>
                <Corten />
            </head>
            <body><main>{text}</main></body>
        </html>
    })
}

/// A refused write's request ends as every other request's does: its signal aborts once the
/// error page is sent, so work its page started cannot outlive it; and under `App::client_zone`
/// the page reads the visitor's zone.
#[tokio::test]
async fn a_refused_write_s_signal_ends_with_its_page_and_holds_the_visitor_s_zone() {
    let (sent, ended) = tokio::sync::oneshot::channel();
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Some(sent)));
    let router = App::new(policy_url::router())
        .error_page(
            move |failure: Failure, req: Req| {
                let sent = sent.clone();
                async move {
                    if let Some(sent) = sent.lock().unwrap().take() {
                        let signal = req.signal().clone();
                        tokio::spawn(async move {
                            let _ = sent.send(signal.aborted().await);
                        });
                    }
                    refused_page(&req, failure.status().as_str().to_string())
                }
            },
            (),
        )
        .router();
    let refused = || {
        Request::post("/")
            .header("origin", "https://evil.example")
            .header("sec-fetch-site", "cross-site")
            .header("accept", "text/html")
            .body(Body::empty())
            .unwrap()
    };
    let res = router.oneshot(refused()).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let _ = res.into_body().collect().await.unwrap();
    let why = tokio::time::timeout(Duration::from_secs(5), ended).await.expect("the signal ended").unwrap();
    assert_eq!(why, crate::Abort::Responded);

    #[cfg(feature = "zones")]
    {
        use crate::i18n::Zone as _;
        // 2026-03-22T15:04:05Z: Chicago is on daylight time (UTC-5) since March 8.
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_774_191_845);
        let router = App::new(policy_url::router())
            .client_zone()
            .error_page(
                move |_: Failure, req: Req| async move {
                    let offset = req.zone().offset(at).to_string();
                    refused_page(&req, offset)
                },
                (),
            )
            .router();
        let mut req = refused();
        req.headers_mut().insert("cookie", http::HeaderValue::from_static("corten-zone=America/Chicago"));
        let res = router.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(body.contains("<main>-18000</main>"), "{body}");
    }
}

/// A cross-site write a browser sent is refused with the error page, a full document; a route's
/// own document gets the header too, a page swap it says it is does not; and an app's own header is kept.
#[tokio::test]
async fn a_refused_write_the_app_s_policy_and_its_own_header_send_permissions_policy() {
    let router = App::new(policy_url::router()).router();
    let req = Request::post("/")
        .header("origin", "https://evil.example")
        .header("sec-fetch-site", "cross-site")
        .header("accept", "text/html")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(res.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
    assert_eq!(res.headers()["permissions-policy"], DENIED);
    // The runtime's refused patch is drawn into its page: none.
    let req = Request::post("/")
        .header("origin", "https://evil.example")
        .header("sec-fetch-site", "cross-site")
        .header("corten", "action")
        .body(Body::empty())
        .unwrap();
    let res = App::new(policy_url::router()).router().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers().get("permissions-policy"), None, "a refused patch");

    let applied = App::new(Routes::from(
        Table::new()
            .route("/", get(|| async { ([("content-type", "text/html; charset=utf-8")], "<!doctype html><title>A</title>") }))
            .route("/says-swap", get(|| async { ([("content-type", "text/html"), ("corten-page", "1")], "<p>x</p>") })),
    ))
    .router();
    assert_eq!(features(&applied, "/", None).await.as_deref(), Some(DENIED));
    assert_eq!(
        features(&applied, "/", Some("nav")).await.as_deref(),
        Some(DENIED),
        "an answer that is not a corten-page swap is a document, whatever the request"
    );
    assert_eq!(features(&applied, "/says-swap", Some("nav")).await, None);
    assert_eq!(features(&applied, "/says-swap", None).await.as_deref(), Some(DENIED), "the request was the browser's own");

    let own = App::new(policy_url::router()).middleware(DenyMore).router();
    let res = own.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    let lines: Vec<_> = res.headers().get_all("permissions-policy").iter().map(|v| v.to_str().unwrap().to_string()).collect();
    assert_eq!(lines, [DENIED, "fullscreen=()", "camera=()"]);

    // A relayed page that brought no header gets Corten's first too; one that brought its own keeps it.
    let relayed = App::new(Routes::from(Table::new().route("/bare", get(relayed_bare)).route("/relayed", get(relayed_page))))
        .middleware(DenyMore)
        .router();
    for (path, first) in [("/bare", DENIED), ("/relayed", "camera=(self)")] {
        let res = relayed.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        let lines: Vec<_> = res.headers().get_all("permissions-policy").iter().map(|v| v.to_str().unwrap().to_string()).collect();
        assert_eq!(lines, [first, "fullscreen=()", "camera=()"], "{path}");
    }
}

/// A page large enough to compress.
pub(super) async fn big_policy_page(req: Req) -> HtmlResult {
    let text = "x".repeat(2048);
    req.test_page("Page", html! { <p>{text}</p> })
}

/// A header of the app's own, as a request id is.
struct AddRequestId;

impl crate::Middleware for AddRequestId {
    async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> crate::response::Response {
        let mut res = next.run(req).await;
        res.headers_mut().insert("x-request-id", http::HeaderValue::from_static("0123456789abcdef"));
        res
    }
}

/// An error page large enough to compress.
async fn big_error_page(_: Failure, req: Req) -> HtmlResult {
    let text = "x".repeat(2048);
    req.test_page("Error", html! { <p>{text}</p> })
}

/// A text or bytes answer's header map starts with room for the headers the app adds under the
/// default policy (`APP_HEADERS`), so the security headers, `Cache-Control`, `Vary`, its tag and a
/// compressed body's `Content-Encoding` go in without growing it, with HSTS too. A map its first
/// header made holds six and grows to the same size, so the starting capacity is what tells them
/// apart.
#[tokio::test]
async fn a_text_answer_s_header_map_holds_the_app_s_headers_without_growing() {
    let routes = Table::new()
        .route("/text", get(|| async { "text ".repeat(400) }))
        .route("/bytes", get(|| async { crate::Media::new("image/svg+xml", "<svg/>".repeat(300)) }));
    let router = App::new(Routes::from(routes)).policy(crate::security::Policy::new().hsts()).router();
    let reserved = http::HeaderMap::<http::HeaderValue>::with_capacity(crate::response::APP_HEADERS).capacity();
    assert_eq!("".into_response().headers().capacity(), reserved, "a text answer starts with room for them");
    assert_eq!(crate::Media::new("image/png", "").into_response().headers().capacity(), reserved);
    let chunks = futures_util::stream::empty::<Result<crate::http::Bytes, std::io::Error>>();
    assert_eq!(crate::Media::stream("text/csv", chunks).into_response().headers().capacity(), reserved);
    // An SVG can be a document, so it gets `Permissions-Policy` too: the most the default policy leaves.
    // Without `compress` nothing adds `Content-Encoding` or `Vary`.
    let compressed = cfg!(feature = "compress-rust");
    let coded = if compressed { 2 } else { 0 };
    for (path, held) in [("/text", 9 + coded), ("/bytes", crate::response::APP_HEADERS - 2 + coded)] {
        let req = Request::get(path).header("accept-encoding", "br").body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        let headers = res.headers();
        assert_eq!(headers.contains_key("content-encoding"), compressed, "{path}");
        assert!(headers.contains_key("strict-transport-security"), "{path}");
        assert_eq!((headers.keys_len(), headers.capacity()), (held, reserved), "{path}: {headers:?}");
    }
}

/// A page's header map starts at the capacity 13 slots give (24), and with HSTS and compression the
/// headers each case holds need no more: a compressed page (13 headers, with its `ETag`), the
/// default error page (12, uncompressed), a compressed app error page (13, with `X-Robots-Tag`)
/// and a page with a header of the app's own (14); none holds a `Content-Length`, which the
/// server writes into the head it sends. A map of 12 that grew once also ends at 24, so the starting
/// capacity is what tells them apart.
#[tokio::test]
async fn a_page_s_header_map_holds_permissions_policy_without_growing() {
    use crate::security::{Feature, Policy};
    async fn capacity(policy: Policy, path: &str, own: bool, big_error: bool) -> (usize, bool, usize, bool) {
        let routes = Routes::from(Table::new().route("/", get(big_policy_page)));
        let mut app = App::new(routes).policy(policy.hsts());
        if big_error {
            app = app.error_page(big_error_page, ());
        }
        let router = if own { app.middleware(AddRequestId).router() } else { app.router() };
        let req = Request::get(path).header("accept-encoding", "br").body(Body::empty()).unwrap();
        let res = router.oneshot(req).await.unwrap();
        let headers = res.headers();
        (
            headers.capacity(),
            headers.contains_key("permissions-policy"),
            headers.keys_len(),
            headers.contains_key("content-encoding"),
        )
    }
    let every = [
        Feature::Accelerometer,
        Feature::Bluetooth,
        Feature::Camera,
        Feature::DisplayCapture,
        Feature::Geolocation,
        Feature::Gyroscope,
        Feature::Hid,
        Feature::IdleDetection,
        Feature::LocalFonts,
        Feature::Magnetometer,
        Feature::Microphone,
        Feature::Midi,
        Feature::Payment,
        Feature::Serial,
        Feature::Usb,
        Feature::WindowManagement,
    ];
    let none = || every.into_iter().fold(Policy::new(), Policy::allow_feature);
    let reserved = http::HeaderMap::<http::HeaderValue>::with_capacity(13).capacity();
    // A page starts with this capacity, so ending with it means the map never grew (12 slots grown
    // once end at the same size).
    let start =
        crate::page::html_response(StatusCode::OK, String::new(), None, http::HeaderValue::from_static(crate::page::VARY));
    assert_eq!(start.headers().capacity(), reserved);
    // Without `compress` nothing is compressed and each sends one header fewer.
    let zipped = cfg!(feature = "compress-rust");
    let less = usize::from(!zipped);
    for (case, path, own, big_error, names, compressed) in [
        ("a compressed page", "/", false, false, 13 - less, zipped),
        ("the default error page", "/nothing", false, false, 12, false),
        ("a compressed app error page", "/nothing", false, true, 13 - less, zipped),
        ("a page with the app's own header", "/", true, false, 14 - less, zipped),
    ] {
        let (with, sent, count, encoded) = capacity(Policy::new(), path, own, big_error).await;
        let (without, not_sent, ..) = capacity(none(), path, own, big_error).await;
        assert!(sent && !not_sent, "{case}");
        assert_eq!(count, names, "{case}");
        assert_eq!(encoded, compressed, "{case} compressed");
        assert_eq!((with, without), (reserved, reserved), "{case}");
    }
}

/// A page whose policy lets scripts load from another host allows the `default` Trusted Types
/// policy and makes it in a script at `<Corten />`, allowed by its hash, so a script can set such
/// a URL (an SDK's loader, and the SDK loading its parts); a page whose app makes `default`
/// itself, or that loads only from its own origin, a keyword or a scheme, does not. A page that
/// makes it and one that does not never share a shell key, as a document keeps the policy it
/// loaded with.
#[tokio::test]
async fn a_page_that_loads_scripts_from_another_host_makes_the_default_policy() {
    let tag = format!("<script>{}</script>", crate::security::SCRIPT_LOADS);
    let hash = crate::security::hash_source(crate::security::SCRIPT_LOADS);
    let page = |router: Router, path: &'static str| {
        let tag = tag.clone();
        async move {
            let res = router.oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
            let csp = res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string();
            let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
            let shell = body.split(r#"name="corten-shell" content=""#).nth(1).map_or("", |rest| &rest[..16]).to_string();
            (csp, body.contains(&tag), shell)
        }
    };
    let router = policy_app();
    let (home, home_makes, home_shell) = page(router.clone(), "/").await;
    assert!(home.ends_with("trusted-types corten") && !home.contains(&hash) && !home_makes, "{home}");
    let (card, card_makes, card_shell) = page(router.clone(), "/pay/card").await;
    assert!(card.ends_with("trusted-types corten default") && card.contains(&hash) && card_makes, "{card}");
    assert_ne!(home_shell, card_shell);
    // A keyword, a nonce, a hash or a scheme alone names no host.
    for source in ["'wasm-unsafe-eval'", "data:", "https:"] {
        let router = App::new(policy_url::router()).policy(crate::security::Policy::new().script_src(source)).router();
        let (csp, makes, _) = page(router, "/").await;
        assert!(csp.ends_with("trusted-types corten") && !csp.contains(&hash) && !makes, "{source}: {csp}");
    }
    // Under 'strict-dynamic' the browser ignores the hosts listed, so nothing would hold the load.
    for keyword in ["'strict-dynamic'", "'Strict-Dynamic'"] {
        let dynamic = crate::security::Policy::new().script_src("https://js.stripe.com").script_src(keyword);
        let (csp, makes, _) = page(App::new(policy_url::router()).policy(dynamic).router(), "/").await;
        assert!(csp.ends_with("trusted-types corten") && !csp.contains(&hash) && !makes, "{keyword}: {csp}");
    }
    // An app that allows `default` by name makes it: no page of its makes it too.
    let stripe = || crate::security::Policy::new().script_src("https://js.stripe.com");
    let own = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.script_src("https://js.stripe.com").trusted_types_policy("default")))
        .router();
    let (csp, makes, _) = page(own, "/pay/card").await;
    assert!(csp.ends_with("trusted-types corten default") && !csp.contains(&hash) && !makes, "{csp}");
    // App-wide, every page; an area of it that makes its own has another policy and shell key.
    let app = App::new(policy_url::router())
        .policy(stripe())
        .area(|area| pay_url::area(area).policy(|p| p.trusted_types_policy("default")))
        .router();
    let (csp, makes, app_shell) = page(app.clone(), "/").await;
    assert!(csp.ends_with("trusted-types corten default") && csp.contains(&hash) && makes, "{csp}");
    let (csp, makes, own_shell) = page(app, "/pay/card").await;
    assert!(!csp.contains(&hash) && !makes && own_shell != app_shell, "{csp}");
    // And so does an inner area that makes its own, under one whose pages the runtime's covers.
    let nested = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.script_src("https://js.stripe.com")))
        .area(|area| charts_url::area(area).policy(|p| p.trusted_types_policy("default")))
        .router();
    let (_, outer_makes, outer_shell) = page(nested.clone(), "/pay/card").await;
    let (_, inner_makes, inner_shell) = page(nested, "/pay/charts/week").await;
    assert!(outer_makes && !inner_makes && outer_shell != inner_shell, "{outer_shell} {inner_shell}");
}

/// An area relaxes the opener policy on its pages only (Stripe's Connect embedded components
/// sign in through a popup that needs `unsafe-none`), and a page under another one has another
/// shell key, since a document keeps the opener policy it loaded with.
#[tokio::test]
async fn an_area_relaxes_the_opener_policy_of_its_pages_only() {
    async fn opener(router: &Router, path: &str) -> (StatusCode, String, String) {
        let res = router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        let opener = res.headers()["cross-origin-opener-policy"].to_str().unwrap().to_string();
        let (status, _, shell) = csp_and_shell(router, path).await;
        (status, opener, shell)
    }
    let router =
        App::new(policy_url::router()).area(|area| pay_url::area(area).policy(|p| p.allow_cross_origin_opener())).router();
    let (_, home, home_shell) = opener(&router, "/").await;
    assert_eq!(home, "same-origin");
    let (_, card, card_shell) = opener(&router, "/pay/card").await;
    assert_eq!(card, "unsafe-none");
    assert_ne!(home_shell, card_shell, "a navigation into the area loads the document in full");
    assert_eq!(csp_and_shell(&router, "/").await.1, csp_and_shell(&router, "/pay/card").await.1, "the CSP is the app's");
    // An unknown URL in the area is answered under its policy, as its pages are.
    assert_eq!(opener(&router, "/pay/nothing").await.1, "unsafe-none");
    // Only relaxing: an area's allow_popups under an app that allows any opener changes nothing,
    // and one the app already has keeps the app's shell key.
    let open = App::new(policy_url::router())
        .policy(crate::security::Policy::new().allow_cross_origin_opener())
        .area(|area| pay_url::area(area).policy(|p| p.allow_popups()))
        .router();
    let (_, open_home, open_shell) = opener(&open, "/").await;
    assert_eq!(
        (open_home.as_str(), opener(&open, "/pay/card").await),
        ("unsafe-none", (StatusCode::OK, "unsafe-none".into(), open_shell))
    );
    // Nested areas add up: one inside an area that loosens it keeps the looser value, and a
    // write another site sent there is refused under it too.
    let nested = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.allow_cross_origin_opener()))
        .area(|area| charts_url::area(area).policy(|p| p.allow_popups().script_src("https://js.stripe.com")))
        .router();
    assert_eq!(opener(&nested, "/pay/charts/week").await.1, "unsafe-none");
    let cross = Request::post("/pay/charts/week").header("sec-fetch-site", "cross-site").body(Body::empty()).unwrap();
    let refused = nested.clone().oneshot(cross).await.unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(refused.headers()["cross-origin-opener-policy"], "unsafe-none");
    let popups = App::new(policy_url::router())
        .policy(crate::security::Policy::new().allow_popups())
        .area(|area| pay_url::area(area).policy(|p| p.allow_popups()))
        .router();
    let (_, popups_home, popups_shell) = opener(&popups, "/").await;
    assert_eq!(popups_home, "same-origin-allow-popups");
    assert_eq!(opener(&popups, "/pay/card").await.2, popups_shell);
}

#[crate::routes]
mod referrer_url {
    #[route("/relayed/{policy}", get = relayed)]
    pub struct Relayed<'a> {
        pub policy: &'a str,
    }
}

/// An answer that brings a policy of its own, as a relayed service's does.
async fn relayed(Params(at): Params<referrer_url::Relayed<'_>>) -> crate::Result<crate::Relay> {
    let mut headers = http::HeaderMap::new();
    // `|` between lines of their own.
    for line in at.policy.split('|') {
        headers.append(header::REFERRER_POLICY, http::HeaderValue::from_str(line).unwrap());
    }
    headers.insert(header::LOCATION, http::HeaderValue::from_static("https://elsewhere.example/cb?code=1"));
    Ok(crate::Relay::new(StatusCode::FOUND, headers, Body::empty()))
}

/// An area or the app makes `Referrer-Policy` stricter, never looser; an area that changes it has
/// its own shell key (a document keeps the policy it loaded with); and an answer that brings a
/// stricter one keeps it, while a looser one is replaced.
#[tokio::test]
async fn an_area_or_an_answer_makes_the_referrer_policy_stricter_only() {
    use crate::security::{Policy, Referrer};
    async fn referrer(router: &Router, path: &str) -> String {
        let res = router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        res.headers()[header::REFERRER_POLICY].to_str().unwrap().to_string()
    }
    let router =
        App::new(policy_url::router()).area(|area| pay_url::area(area).policy(|p| p.referrer(Referrer::NoReferrer))).router();
    assert_eq!(referrer(&router, "/").await, "strict-origin-when-cross-origin");
    assert_eq!(referrer(&router, "/pay/card").await, "no-referrer");
    assert_eq!(referrer(&router, "/pay/nothing").await, "no-referrer", "an unknown URL in the area too");
    assert_ne!(csp_and_shell(&router, "/").await.2, csp_and_shell(&router, "/pay/card").await.2);
    // An API inside the area keeps its own CSP and sends the area's referrer policy, an unknown URL
    // in it too.
    let api = App::new(policy_url::router())
        .area(|area| pay_url::area(area).policy(|p| p.referrer(Referrer::NoReferrer).allow_popups()))
        .api::<PayApi>(|api| api.route::<PayApiGo>(crate::Methods::reads(get(|| async { "go" }))))
        .router();
    assert_eq!(referrer(&api, "/pay/api/go").await, "no-referrer");
    assert_eq!(referrer(&api, "/pay/api/nope").await, "no-referrer");
    assert_eq!(referrer(&api, "/").await, "strict-origin-when-cross-origin");
    // The area's opener policy is its pages' alone: its API's answers keep the app's.
    for (path, opener) in [("/pay/card", "same-origin-allow-popups"), ("/pay/api/go", "same-origin"), ("/", "same-origin")] {
        let (_, headers, _) = call_with(api.clone(), "GET", path, None, None).await;
        assert_eq!(headers["cross-origin-opener-policy"], opener, "{path}");
    }
    // Two that each send less somewhere send the least of both: strict-origin to this site and
    // nothing to others has no name, so it is nothing.
    let nested = App::new(policy_url::router())
        .policy(Policy::new().referrer(Referrer::StrictOrigin))
        .area(|area| pay_url::area(area).policy(|p| p.referrer(Referrer::SameOrigin)))
        .router();
    assert_eq!(referrer(&nested, "/").await, "strict-origin");
    assert_eq!(referrer(&nested, "/pay/card").await, "no-referrer");
    // Two policies that both send nothing are one: the area keeps the app's shell key.
    let nothing = App::new(policy_url::router())
        .policy(Policy::new().referrer(Referrer::StrictOrigin).referrer(Referrer::SameOrigin))
        .area(|area| pay_url::area(area).policy(|p| p.referrer(Referrer::NoReferrer)))
        .router();
    assert_eq!(referrer(&nothing, "/").await, "no-referrer");
    assert_eq!(csp_and_shell(&nothing, "/").await.2, csp_and_shell(&nothing, "/pay/card").await.2);
    // The same value the app has is no change, and keeps the app's shell key.
    let same = App::new(policy_url::router())
        .policy(Policy::new().referrer(Referrer::SameOrigin))
        .area(|area| pay_url::area(area).policy(|p| p.referrer(Referrer::SameOrigin)))
        .router();
    assert_eq!(csp_and_shell(&same, "/").await.2, csp_and_shell(&same, "/pay/card").await.2);
    // An answer's own policy is kept when it is stricter, and the stricter of both otherwise.
    let relay = App::new(referrer_url::router()).router();
    for (brought, sent) in [
        ("no-referrer", "no-referrer"),
        ("same-origin", "same-origin"),
        ("unsafe-url", "strict-origin-when-cross-origin"),
        ("x-unknown", "strict-origin-when-cross-origin"),
        // `origin` sends only the origin to this site too.
        ("origin", "strict-origin"),
        ("unsafe-url, strict-origin", "strict-origin"),
        // The browser skips a token it does not know and uses the last one it does.
        ("no-referrer, x-future-policy", "no-referrer"),
        // Several lines are one list.
        ("unsafe-url|no-referrer", "no-referrer"),
        ("same-origin|unsafe-url", "strict-origin-when-cross-origin"),
    ] {
        let path = referrer_url::Relayed { policy: brought }.href();
        assert_eq!(referrer(&relay, &path).await, sent, "{brought}");
    }
    let strict = App::new(referrer_url::router()).policy(Policy::new().referrer(Referrer::StrictOrigin)).router();
    let path = referrer_url::Relayed { policy: "same-origin" }.href();
    assert_eq!(referrer(&strict, &path).await, "no-referrer", "the least of the app's and the answer's");

    // An API does not add the default line to a bare answer, but still bounds any line it brings.
    let api = lines_app(Policy::new(), false).router();
    assert_eq!(referrer(&api, "/closed/no-referrer").await, "no-referrer");
    assert_eq!(referrer(&api, "/closed/every-referrer").await, "strict-origin-when-cross-origin");
    assert_eq!(referrer(&api, "/walled/api/every-referrer").await, "no-referrer");
    let (_, headers, _) = call_with(api, "GET", "/closed/framed", None, None).await;
    assert!(!headers.contains_key(header::X_FRAME_OPTIONS), "a handler cannot set framing options here");
    assert!(!headers.contains_key(header::REFERRER_POLICY), "also on the path that settles the handler's headers");
}

// ---- A scope's lines given to an answer in one pass, against each line inserted into it ----

paths! {
    LinesClosed = "/closed",
    ClosedCaller = "/closed/caller",
    ClosedUncoded = "/closed/uncoded",
    LinesOpen = "/open",
    LinesArea = "/walled",
    LinesWalled = "/walled/api",
}

/// The answer `kind` names ([`lines_answer`]) in an API.
#[derive(crate::Route)]
#[route("/closed/{kind}")]
struct ClosedAnswer<'a> {
    kind: &'a str,
}

/// The same in an API another origin may read.
#[derive(crate::Route)]
#[route("/open/{kind}")]
struct OpenAnswer<'a> {
    kind: &'a str,
}

/// The same in an area with a policy of its own.
#[derive(crate::Route)]
#[route("/walled/{kind}")]
struct AreaAnswer<'a> {
    kind: &'a str,
}

/// A document in that area at a path no other scope's can be, so its route's scope is fixed.
#[derive(crate::Route)]
#[route("/walled/document")]
struct AreaDocument;

/// The same in an API inside that area, which sends the area's referrer policy and not the app's.
#[derive(crate::Route)]
#[route("/walled/api/{kind}")]
struct WalledAnswer<'a> {
    kind: &'a str,
}

/// Every answer [`lines_answer`] makes.
const LINES_KINDS: [&str; 51] = [
    "text",
    "created",
    "missing",
    "failed",
    "long",
    "json",
    "png",
    "svg",
    "html",
    "nothing",
    "no-content",
    "teapot",
    "two",
    "no-store",
    "shared",
    "no-transform",
    "typed",
    "vary",
    "vary-coding",
    "vary-all",
    "screen",
    "problem",
    "policy",
    "report-only-policy",
    "no-referrer",
    "every-referrer",
    "framed",
    "opener",
    "sniffed",
    "transport",
    "features",
    "endpoints",
    "cdn",
    "cookie",
    "encoded",
    "ranged",
    "tagged",
    "relayed",
    "relayed-bare",
    "relayed-page",
    "stream",
    "events",
    "style",
    "keyed",
    "keyed-cdn",
    "worker",
    "xml",
    "alone",
    "empty-text",
    "bare-no-store",
    "bare-public",
];

/// An answer by name: what a handler, a middleware or an upstream can leave on one that the
/// stages read when they give it the scope's lines.
fn lines_answer(kind: &str) -> Response {
    let own = |name: &'static str, value: &'static str| ([(name, value)], "own").into_response();
    let relayed = |lines: &[(&'static str, &'static str)]| {
        let mut headers = http::HeaderMap::new();
        for (name, value) in lines {
            headers.append(*name, http::HeaderValue::from_static(value));
        }
        crate::Relay::new(StatusCode::OK, headers, Body::from("<!doctype html><title>Relayed</title>")).into_response()
    };
    let chunks = || futures_util::stream::iter([Ok::<_, std::io::Error>(crate::http::Bytes::from_static(b"a,b\n1,2\n"))]);
    match kind {
        "text" => "ok".into_response(),
        "untyped-buffer" => Response::new(Body::from(crate::http::Bytes::from_static(b"\x00\xff"))),
        // A short text with another status, which a stage may come to read.
        "created" => (StatusCode::CREATED, "made").into_response(),
        "missing" => (StatusCode::NOT_FOUND, "none").into_response(),
        "failed" => (StatusCode::INTERNAL_SERVER_ERROR, "down").into_response(),
        "long" => "long ".repeat(400).into_response(),
        // What a handler's `Json` is, where the build has it.
        #[cfg(feature = "json")]
        "json" => crate::Json(vec![7_u32; 800]).into_response(),
        #[cfg(not(feature = "json"))]
        "json" => ([("content-type", "application/json")], r#"{"a":1}"#.repeat(200)).into_response(),
        "png" => crate::Media::new("image/png", "png").into_response(),
        "svg" => crate::Media::new("image/svg+xml", "<svg/>".repeat(300)).into_response(),
        "html" => ([("content-type", "text/html; charset=utf-8")], "<!doctype html><title>A</title>").into_response(),
        "nothing" => ().into_response(),
        "unshared-bare" => crate::cache::unshared(Response::new(Body::empty())),
        // What another Corten app settled as one visitor's, relayed by a middleware here.
        "personal-bare" => {
            let mut res = Response::new(Body::empty());
            res.extensions_mut().insert(crate::cache::Personal);
            res
        }
        "no-content" => StatusCode::NO_CONTENT.into_response(),
        "teapot" => (StatusCode::IM_A_TEAPOT, "short and stout").into_response(),
        "two" => own("x-own", "1"),
        "no-store" => own("cache-control", "no-store"),
        "shared" => own("cache-control", "public, max-age=60"),
        "no-transform" => own("cache-control", "no-transform"),
        "typed" => {
            let mut res = "typed ".repeat(400).into_response();
            Cache::public(Duration::from_secs(60)).apply(&mut res);
            res
        }
        "vary" => own("vary", "origin"),
        "vary-coding" => own("vary", "Accept-Encoding"),
        "vary-all" => own("vary", "*"),
        // A screen's data, and a data client's Problem Details from a page route: a type and the
        // page's `Vary` (#3532).
        "screen" => {
            ([("content-type", "application/json"), ("vary", "corten, accept")], r#"{"title":"A","data":1}"#).into_response()
        }
        "problem" => (
            StatusCode::NOT_FOUND,
            [("content-type", "application/problem+json"), ("vary", "corten, accept")],
            r#"{"type":"about:blank","title":"Not Found","status":404}"#,
        )
            .into_response(),
        "policy" => own("content-security-policy", "sandbox"),
        "report-only-policy" => own("content-security-policy-report-only", "default-src 'self'"),
        "no-referrer" => own("referrer-policy", "no-referrer"),
        "every-referrer" => own("referrer-policy", "unsafe-url"),
        "framed" => own("x-frame-options", "SAMEORIGIN"),
        "opener" => own("cross-origin-opener-policy", "unsafe-none"),
        "sniffed" => own("x-content-type-options", "sniff"),
        "transport" => own("strict-transport-security", "max-age=1"),
        "features" => ([("content-type", "text/html"), ("permissions-policy", "fullscreen=()")], "<p>own</p>").into_response(),
        "endpoints" => ([("content-type", "text/html"), ("reporting-endpoints", r#"app="https://r.example/a""#)], "<p>own</p>")
            .into_response(),
        "cdn" => own("cdn-cache-control", "max-age=60"),
        "cookie" => own("set-cookie", "a=b"),
        "encoded" => own("content-encoding", "gzip"),
        "ranged" => (StatusCode::PARTIAL_CONTENT, [("content-range", "bytes 0-2/9")], "own").into_response(),
        "tagged" => own("etag", "\"mine\""),
        "relayed" => relayed(&[("content-type", "text/html"), ("content-security-policy", "script-src 'nonce-upstream'")]),
        "relayed-bare" => relayed(&[("content-type", "text/plain; charset=utf-8")]),
        "relayed-page" => relayed(&[("content-type", "text/html"), ("permissions-policy", "camera=(self)"), ("vary", "cookie")]),
        "stream" => crate::Media::stream("text/csv", chunks()).into_response(),
        // An event stream's type on held bytes, which compression reads as a stream.
        "events-held" => ([("content-type", "text/event-stream")], "data: 1\n\n").into_response(),
        "events" => ([("content-type", "text/event-stream")], Body::from_stream(chunks())).into_response(),
        // What `Req::page` leaves on a page with a style block, and on one that drew a submit key.
        "style" => {
            let mut res =
                ([("content-type", "text/html; charset=utf-8")], "<!doctype html><title>Styled</title>").into_response();
            res.extensions_mut().insert(crate::security::StyleBlock("'sha256-c3R5bGU='".to_string()));
            res
        }
        "keyed" | "keyed-cdn" => {
            let mut res = "keyed".into_response();
            if kind == "keyed-cdn" {
                res.headers_mut().insert("surrogate-control", http::HeaderValue::from_static("max-age=60"));
            }
            res.extensions_mut().insert(crate::cache::Unrepeatable);
            res
        }
        // The service worker's script, as its route marks it, and a document that is not HTML.
        "worker" => {
            let mut res = ([("content-type", "text/javascript; charset=utf-8")], "self.skipWaiting()").into_response();
            res.extensions_mut().insert(crate::pwa::WorkerScript);
            res
        }
        "xml" => ([("content-type", "Application/Atom+XML ; charset=utf-8")], "<feed/>").into_response(),
        // One line that is not its type, and a type on an answer with no body to compress.
        "alone" => {
            let mut res = ().into_response();
            res.headers_mut().insert("cache-control", http::HeaderValue::from_static("no-store"));
            res
        }
        "empty-text" => (StatusCode::NO_CONTENT, "").into_response(),
        // A `Cache` answer whose header a middleware took out: settled by its mark.
        "bare-no-store" | "bare-public" => {
            let mut res = "bare".into_response();
            let cache = if kind == "bare-no-store" { Cache::no_store() } else { Cache::public(Duration::from_secs(60)) };
            cache.apply(&mut res);
            res.headers_mut().remove("cache-control");
            res
        }
        other => panic!("no answer named {other}"),
    }
}

async fn lines_named(Num(kind): Num<String>) -> Response {
    lines_answer(&kind)
}

async fn lines_shared_page(req: Req) -> Public<HtmlResult> {
    Public::new(
        Duration::from_secs(60),
        req.page(Shell { req: &req, title: "Shared", head: "", children: html! { <p>"all"</p> } }),
    )
}

async fn lines_keyed_page(req: Req) -> HtmlResult {
    req.test_page("Keyed", html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> })
}

async fn lines_viewer_page(Caller(viewer): Caller<Viewer>, req: Req) -> HtmlResult {
    req.test_page("Mine", html! { <p>{viewer.0.repeat(400)}</p> })
}

/// A page that sets two cookies.
async fn lines_cookie_page(req: Req) -> HtmlResult {
    use crate::security::cookie::SetCookie;
    let page = req.test_page("Cookies", html! { <p>{"set ".repeat(400)}</p> })?;
    Ok(page.with_cookie(SetCookie::new("a", "1")).with_cookie(SetCookie::new("b", "2")))
}

/// A page that renews its caller's session.
async fn lines_renewed_page(Caller(viewer): Caller<Viewer>, req: Req) -> HtmlResult {
    let page = req.test_page("Renewed", html! { <p>{viewer.0.repeat(400)}</p> })?;
    Ok(page.with_cookie(crate::security::cookie::SetCookie::new("session", viewer.0)))
}

async fn lines_moved(req: Req) -> HtmlResult {
    req.redirect(&Done)
}

/// Gives the answer to a request that asks for it (`x-each`, which nothing else reads) a line no
/// stage reads, as a request id is given: with it an answer has more than its type, so each of
/// its scope's lines is inserted.
struct OneMore;

impl crate::Middleware for OneMore {
    async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
        let asked = req.headers().contains_key("x-each");
        let mut res = next.run(req).await;
        if asked {
            res.headers_mut().insert("x-one-more", http::HeaderValue::from_static("1"));
        }
        res
    }
}

/// What the area of a [`lines_app`] adds to the app's policy: its referrer policy among it, the
/// one line an API inside the area takes from it.
fn lines_area_policy(sources: crate::security::Sources) -> crate::security::Sources {
    let sources = sources.script_src("https://js.example").frame_ancestors("https://frames.example");
    sources.referrer(crate::security::Referrer::NoReferrer)
}

/// Pages, an API, an API another origin may read, an area with its own policy and an API inside
/// that area, each with every answer [`lines_answer`] makes.
fn lines_app(policy: crate::security::Policy, dev: bool) -> App {
    let pages = Table::new()
        .route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }))
        .route("/big", get(big_policy_page))
        .route("/inline", get(inline_page))
        .route("/keyed", get(lines_keyed_page))
        .route("/shared", get(lines_shared_page))
        .route("/mine", get(lines_viewer_page))
        .route("/cookies", get(lines_cookie_page))
        .route("/renewed", get(lines_renewed_page))
        .route("/moved", get(lines_moved))
        .route("/fails", get(|| async { Err::<Response, _>(Error::new("down")) }))
        // An answer with its type alone whose handler took the request's nonce.
        .route(
            "/nonced",
            get(|nonce: crate::security::Nonce| async move {
                ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], format!("nonce {}", nonce.0))
            }),
        )
        .route("/a/{kind}", get(lines_named).post(lines_named));
    App::new(Routes::from(pages))
        .policy(policy)
        .dev(dev)
        .error_page(test_error_page, ())
        .api::<LinesClosed>(|api| {
            api.route::<ClosedAnswer>(crate::Methods::reads(get(lines_named).post(|body: crate::http::Bytes| async { body })))
                .route::<ClosedCaller>(crate::Methods::reads(get(|Caller(viewer): Caller<Viewer>| async move { viewer.0 })))
                // The long answer on a route without compression (`__without(4)`, as the macro
                // writes it): never coded, whatever the request offers.
                .route::<ClosedUncoded>(crate::Methods::reads(get(|| async { lines_answer("long") })).__without(4))
        })
        .api::<LinesOpen>(|api| {
            api.route::<OpenAnswer>(crate::Methods::reads(get(lines_named))).allow_origin("https://partner.example")
        })
        .area::<LinesArea>(|area| {
            area.route::<AreaAnswer>(crate::Methods::reads(get(lines_named)))
                .route::<AreaDocument>(crate::Methods::reads(get(|| async { lines_answer("html") })))
                .policy(lines_area_policy)
        })
        .api::<LinesWalled>(|api| api.route::<WalledAnswer>(crate::Methods::reads(get(lines_named))))
}

/// Each policy the answers are compared under: what it is, the policy, and whether its app runs
/// under `corten dev`.
fn lines_policies() -> Vec<(&'static str, crate::security::Policy, bool)> {
    use crate::security::{Feature, Policy, Referrer};
    let every = [
        Feature::Accelerometer,
        Feature::Bluetooth,
        Feature::Camera,
        Feature::DisplayCapture,
        Feature::Geolocation,
        Feature::Gyroscope,
        Feature::Hid,
        Feature::IdleDetection,
        Feature::LocalFonts,
        Feature::Magnetometer,
        Feature::Microphone,
        Feature::Midi,
        Feature::Payment,
        Feature::Serial,
        Feature::Usb,
        Feature::WindowManagement,
    ];
    let reports = crate::http::Uri::from_static("https://reports.example/csp");
    let allowed = || every.into_iter().fold(Policy::new(), Policy::allow_feature);
    vec![
        ("the default policy", Policy::new(), false),
        ("under corten dev", Policy::new(), true),
        ("HSTS", Policy::new().hsts(), false),
        ("report-only", Policy::new().report_only(), false),
        ("framed by another origin", Policy::new().frame_ancestors("https://frames.example"), false),
        (
            "framed by another origin, report-only",
            Policy::new().frame_ancestors("https://frames.example").report_only().hsts(),
            false,
        ),
        ("framed by itself", Policy::new().frame_ancestors("'self'"), false),
        ("every feature allowed", allowed(), false),
        ("a report endpoint", Policy::new().report_to(&reports), false),
        // No feature to deny, and still a line of a document's own.
        ("every feature allowed, and a report endpoint", allowed().report_to(&reports), false),
        ("a referrer policy and popups", Policy::new().referrer(Referrer::SameOrigin).allow_popups(), false),
        ("without security headers", Policy::new().without_security_headers(), false),
        ("without security headers, HSTS kept", Policy::new().without_security_headers().hsts(), false),
        ("without the default Cache-Control", Policy::new().without_default_cache_control(), false),
        ("without either, HSTS kept", Policy::new().without_security_headers().without_default_cache_control().hsts(), false),
    ]
}

/// An answer's header lines in the order they are sent.
fn lines_of(headers: &http::HeaderMap) -> Vec<(String, Vec<u8>)> {
    headers.iter().map(|(name, value)| (name.as_str().to_string(), value.as_bytes().to_vec())).collect()
}

/// [`Applied::ready`](crate::security::Applied::ready) gives an answer exactly what the stages it
/// stands in for would: under each policy, for an API's answers, a page scope's, an area's with a
/// policy of its own and those of an API inside that area, every answer [`lines_answer`] makes is
/// either left untouched, or has the same lines in the same order as the same answer given to
/// `Applied::headers`, `Applied::document` and `cache::settle`, whatever the request was (its
/// nonce taken or not, the runtime's or not, whoever asked).
#[test]
fn an_answer_s_lines_given_in_one_pass_are_the_ones_the_stages_insert() {
    use crate::cache::Seen;
    use crate::security::{Applied, NonceSlot, Sources};
    let (mut given, mut left) = (0, 0);
    for (name, policy, _) in lines_policies() {
        let area = lines_area_policy(Sources::default());
        let applied = Applied::new(policy, &[("/walled", &area)]);
        let cache_default = applied.cache_default();
        let anyone = || Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false };
        let (walled, _) = applied.csp_for("/walled/text");
        assert!(!Arc::ptr_eq(&walled, &applied.csp), "{name}: the area has a policy of its own");
        let scopes = [
            ("an API", &*applied.csp, false),
            ("pages", &*applied.csp, true),
            ("an area", &*walled, true),
            ("an API in the area", &*walled, false),
        ];
        for (scope, csp, page) in scopes {
            let lines = crate::security::Lines::from(&applied.lines(csp, page));
            // One case of one answer: whether it was given the lines.
            let mut ready = |kind: &str, taken: bool, swap: bool, seen: Seen| {
                let slot = page.then(|| NonceSlot::new(7, false));
                if let (Some(slot), true) = (&slot, taken) {
                    slot.get();
                }
                let (mut one, mut each) = (lines_answer(kind), lines_answer(kind));
                let said = format!("{name}, {scope}: {kind}, nonce taken {taken}, the runtime's {swap}");
                // Without a default `Cache-Control`, the app leaves an answer that read a caller
                // to the stages, which make it private.
                let skipped = !cache_default && seen.caller;
                if skipped || applied.ready(&mut one, &lines, slot.as_ref(), csp, seen.caller, None).is_none() {
                    assert_eq!(lines_of(one.headers()), lines_of(each.headers()), "{said}: left as it was");
                    left += 1;
                    return false;
                }
                // As the app reads it: a nonce taken from the request's slot (an API's has none).
                let seen = Seen { nonce: slot.as_ref().is_some_and(|slot| slot.taken().is_some()), ..seen };
                applied.headers(&mut each, slot.as_ref(), csp, false);
                if page {
                    applied.document(&mut each, csp, swap);
                }
                let caller = seen.caller;
                crate::cache::settle_drawn(&mut each, seen, "/a/path", false, cache_default);
                assert_eq!(lines_of(one.headers()), lines_of(each.headers()), "{said}");
                let personal = |res: &Response| res.extensions().get::<crate::cache::Personal>().is_some();
                assert_eq!(personal(&one), personal(&each), "{said}, caller {caller}: Personal mark");
                if kind == "unshared-bare" {
                    assert_eq!(personal(&each), caller, "{said}: keep the caller mark");
                    for answer in [&one, &each] {
                        assert!(answer.extensions().get::<crate::cache::Unshared>().is_some(), "{said}: keep Unshared");
                    }
                }
                if kind == "personal-bare" {
                    assert!(personal(&one) && personal(&each), "{said}: keep the Personal mark");
                }
                assert_eq!(one.extensions().len(), each.extensions().len(), "{said}: what is left on it");
                // Room is left for one more line (`Vary`, where the answer is compressed), as the
                // stages leave it, so the map does not grow again for it: compression adds to a
                // `Vary` the answer brought.
                let varied = lines_answer(kind).headers().contains_key(header::VARY);
                assert!(varied || one.headers().capacity() > one.headers().len(), "{said}: room for one more line");
                given += 1;
                true
            };
            for kind in LINES_KINDS.into_iter().chain(["unshared-bare", "personal-bare"]) {
                for (taken, swap) in [(false, false), (false, true), (true, false), (true, true)] {
                    let personal = Seen { credentials: true, caller: true, partial: true, nonce: false, dev: true };
                    let was = ready(kind, taken, swap, anyone());
                    let personal_given = ready(kind, taken, swap, personal);
                    // A caller's answer goes to the stages without a default.
                    assert_eq!(personal_given, was && cache_default, "{name}, {scope}: {kind}, whoever asked");
                }
            }
            // The answers the pass is for are given their lines, so it cannot quietly stop.
            for kind in [
                "text",
                "created",
                "missing",
                "failed",
                "long",
                "json",
                "png",
                "nothing",
                "teapot",
                "vary",
                "vary-coding",
                "vary-all",
                "screen",
                "problem",
                "keyed",
                "unshared-bare",
                "personal-bare",
            ] {
                // Without a default `Cache-Control`, an answer marked as one visitor's (a drawn
                // submit key, never shared, personal) goes to the stages.
                let given = cache_default || !matches!(kind, "keyed" | "unshared-bare" | "personal-bare");
                assert_eq!(ready(kind, false, false, anyone()), given, "{name}, {scope}: {kind}");
                // A page's request that took its nonce names it in the policy.
                assert_eq!(ready(kind, true, false, anyone()), !page && given, "{name}, {scope}: {kind}, its nonce taken");
            }
            for kind in ["two", "no-store", "policy", "cookie", "alone", "relayed", "bare-no-store", "bare-public"] {
                assert!(!ready(kind, false, false, anyone()), "{name}, {scope}: {kind}");
            }
            // A document gets lines of its own after the policy's, unless the policy has none for it.
            let plain = name == "every feature allowed" || !applied.sends_security_headers();
            assert_eq!(ready("html", false, false, anyone()), !page || plain, "{name}, {scope}: a document");
            assert_eq!(ready("style", false, false, anyone()), !page, "{name}, {scope}: a style block");
        }
    }
    assert!(given > 1000 && left > 1000, "{given} given their lines, {left} left to the stages");
}

/// A document says where its CSP's reports go when its policy has no feature to deny, too. The
/// line is the document stage's own (`Applied::document`), and the one pass leaves a document to
/// that stage, so it is held here by what is sent, not by which answers the pass takes: a page, a
/// handler's document with its type alone, and the same in an area have it; a text and an API's
/// answer do not.
#[tokio::test]
async fn a_document_whose_policy_denies_no_feature_still_says_where_its_reports_go() {
    let named = "every feature allowed, and a report endpoint";
    let (_, policy, dev) = lines_policies().into_iter().find(|(name, ..)| *name == named).expect(named);
    let router = lines_app(policy, dev).router();
    let asked = [("/", true), ("/a/html", true), ("/walled/html", true), ("/a/text", false), ("/closed/html", false)];
    for (path, document) in asked {
        let (status, lines, _) = lines_sent(&router, "GET", path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        let of = |asked: &str| -> Vec<String> {
            let found = lines.iter().filter(|(name, _)| name == asked);
            found.map(|(_, value)| String::from_utf8_lossy(value).into_owned()).collect()
        };
        let ours = if document { vec![r#"csp="https://reports.example/csp""#] } else { Vec::new() };
        assert_eq!(of("reporting-endpoints"), ours, "{path}");
        assert!(of("permissions-policy").is_empty(), "{path}: the policy has no feature to deny");
    }
}

/// A page scope's two blocks are indexes alone ([`crate::security::Deferral::Page`]), so the
/// deferral a scope's stage holds is no larger than an API's wire, as with one block.
#[test]
fn a_page_scope_s_two_blocks_take_no_more_room_than_an_api_s_wire() {
    use crate::security::{Deferral, Wire};
    let (deferral, wire) = (std::mem::size_of::<Option<Deferral>>(), std::mem::size_of::<Wire>());
    assert!(deferral <= wire, "a scope's deferral takes {deferral} bytes, an API's wire {wire}");
}

#[test]
fn deferring_policy_keeps_the_whole_body_box_and_binds_it_only_once() {
    use crate::security::{Applied, Deferral, Lines, Policy, Wire, WirePolicies};

    let mut policies = WirePolicies::default();
    let mut answer = |policy| {
        let applied = Applied::new(policy, &[]);
        let lines = Lines::from(&applied.lines(&applied.csp, false));
        let wire = Deferral::Api(Wire::of(&lines, &mut policies).unwrap());
        let mut res = "original".into_response();
        let before = std::ptr::from_ref(res.body().held().unwrap());
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            assert_eq!(res.body().boxed_size(), if cfg!(debug_assertions) { 48 } else { 40 });
            assert_eq!(std::mem::size_of::<Body>(), 16);
        }
        assert!(applied.ready(&mut res, &lines, None, &applied.csp, false, wire.ready(&lines, false)).is_some());
        assert_eq!(std::ptr::from_ref(res.body().held().unwrap()), before);
        res.into_body()
    };
    let mut first = answer(Policy::new());
    let second = answer(Policy::new().report_only());
    let original = first.policy().unwrap();
    let other = second.policy().unwrap();
    assert_ne!(policies.get(original).as_bytes(), policies.get(other).as_bytes());
    assert!(!first.defer_policy(other));
    assert_eq!(first.policy(), Some(original));
    assert!(!Body::empty().defer_policy(other));
    assert!(!Body::received("incoming".into()).defer_policy(other));
    // Corten's own JSON takes a policy as any other body does. Its bytes handed out to change, it
    // is known as JSON no more, and the policy stays.
    #[cfg(feature = "agent")]
    {
        let mut json = in_a_tool_s_call(|| Body::json::<u8>("1"));
        assert!(json.json_well_formed() && json.policy().is_none());
        #[cfg(feature = "compress-rust")]
        assert!(json.vary_policy().is_none());
        assert!(json.defer_policy(original) && !json.defer_policy(other));
        assert_eq!((json.policy(), json.json_well_formed()), (Some(original), true));
        #[cfg(feature = "compress-rust")]
        assert_eq!((json.vary_policy(), json.json_well_formed()), (Some(original.varied()), true));
        let owed = json.policy();
        *json.held_mut().unwrap() = "{".into();
        assert_eq!((json.policy(), json.json_well_formed()), (owed, false));
    }
    // An answer with its type alone takes the block its `Cache-Control` ends.
    let block = policies.get(original);
    assert!(block.settled() && block.as_bytes().ends_with(b"\r\ncache-control: private, no-cache\r\n"));
    // Compression's `Vary` turns it into the same lines with that one after them, in the same box.
    #[cfg(feature = "compress-rust")]
    {
        let before = std::ptr::from_ref(first.held().unwrap());
        let varied = first.vary_policy().unwrap();
        assert_eq!((first.policy(), std::ptr::from_ref(first.held().unwrap())), (Some(varied), before));
        assert_eq!(policies.get(varied).as_bytes(), [block.as_bytes(), b"vary: accept-encoding\r\n"].concat());
        assert!(policies.get(varied).settled());
        for mut none in [Body::empty(), Body::from("no policy"), Body::received("incoming".into())] {
            assert!(none.vary_policy().is_none() && none.policy().is_none());
        }
    }
}

/// Compression names the coding in the block an answer that brought its type at most left its
/// scope's lines to, and nowhere in its map. It names it in the map of an answer with a `Vary` of
/// its own, after that one, and of an event stream, and nowhere for a type it leaves alone or a
/// route without it. The bytes each is sent as are compared below
/// (`a_native_api_s_policy_is_identical_with_and_without_deferral`,
/// `a_page_scope_s_answer_is_identical_with_its_lines_as_one_block`).
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn compression_s_vary_is_in_a_staged_answer_s_block_and_not_its_map() {
    let router = lines_app(crate::security::Policy::new(), false).access_log(false).build_router(true);
    const CACHE: &[u8] = b"\r\ncache-control: private, no-cache\r\n";
    const VARIED: &[u8] = b"\r\ncache-control: private, no-cache\r\nvary: accept-encoding\r\n";
    for (path, end, in_map) in [
        ("/closed/text", Some(VARIED), 0),
        ("/closed/long", Some(VARIED), 0),
        ("/closed/untyped-buffer", Some(CACHE), 0),
        ("/closed/png", Some(CACHE), 0),
        ("/closed/uncoded", Some(CACHE), 0),
        ("/closed/events-held", Some(CACHE), 1),
        ("/closed/vary", None, 2),
        ("/a/text", Some(VARIED), 0),
        ("/a/json", Some(VARIED), 0),
        ("/a/png", Some(CACHE), 0),
        ("/a/vary", None, 2),
    ] {
        let req = Request::get(path).header(header::HOST, "localhost").body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        let block = router.wire_policy(res.body().policy().expect("a deferred answer"));
        assert_eq!(block.settled(), end.is_some(), "{path}");
        assert!(
            end.is_none_or(|end| block.as_bytes().ends_with(end)),
            "{path}: {block}",
            block = block.as_bytes().escape_ascii()
        );
        assert_eq!(res.headers().get_all(header::VARY).iter().count(), in_map, "{path}: {:?}", res.headers());
    }
}

/// Edits an answer's own `Content-Type` or `Cache-Control` as the request asks (`x-edit`), and
/// says in the body what it read of the two, so a line it could not see shows.
async fn edit_lines(asked: Option<http::HeaderValue>, mut res: Response) -> Response {
    let Some(asked) = asked else { return res };
    let value = http::HeaderValue::from_static;
    let read = |res: &Response| {
        let line = |name| res.headers().get(name).map_or("none", |v| v.to_str().unwrap()).to_owned();
        format!("type {}; cache {}", line(header::CONTENT_TYPE), line(header::CACHE_CONTROL))
    };
    let said = read(&res);
    let headers = res.headers_mut();
    match asked.to_str().unwrap() {
        "read" => {}
        "replace the type" => drop(headers.insert(header::CONTENT_TYPE, value("text/x-own"))),
        "remove the type" => drop(headers.remove(header::CONTENT_TYPE)),
        "a second type" => drop(headers.append(header::CONTENT_TYPE, value("text/x-second"))),
        "replace the cache" => drop(headers.insert(header::CACHE_CONTROL, value("no-store"))),
        "a cache line, removed" => {
            headers.insert(header::CACHE_CONTROL, value("no-store"));
            headers.remove(header::CACHE_CONTROL);
        }
        "no-transform" => drop(headers.insert(header::CACHE_CONTROL, value("no-transform"))),
        "a second cache line" => drop(headers.append(header::CACHE_CONTROL, value("no-transform"))),
        "remove the cache" => drop(headers.remove(header::CACHE_CONTROL)),
        "a line of its own" => drop(headers.insert("x-own", value("1"))),
        "a Vary" => drop(headers.append(header::VARY, value("origin"))),
        other => panic!("no edit named {other}"),
    }
    *res.body_mut() = Body::from(format!("{said}; {}", "long ".repeat(400)));
    res
}

const LINE_EDITS: [&str; 11] = [
    "read",
    "replace the type",
    "remove the type",
    "a second type",
    "replace the cache",
    "a cache line, removed",
    "no-transform",
    "a second cache line",
    "remove the cache",
    "a line of its own",
    "a Vary",
];

struct EditLines;

impl crate::Middleware for EditLines {
    async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> Response {
        let asked = req.headers().get("x-edit").cloned();
        edit_lines(asked, next.run(req).await).await
    }
}

/// A middleware that reads, replaces, removes or adds an answer's `Content-Type` or
/// `Cache-Control` sees the lines it saw, and its answer is sent byte for byte as with every line
/// inserted, in an API and in a page scope, with and without a coding offered, on a connection
/// kept, closed and over HTTP/1.0. An outer layer is given the whole map, the scope's
/// `Cache-Control` in it, and what it leaves is what is sent.
#[tokio::test]
async fn an_edit_of_a_staged_answer_s_type_or_cache_line_is_sent_as_with_each_line_inserted() {
    use super::h1::find;
    let app = || lines_app(crate::security::Policy::new().hsts(), false).middleware(EditLines);
    let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
    let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
    let mut taken = Vec::new();
    for path in ["/closed/text", "/a/text", "/a/json"] {
        for edit in LINE_EDITS {
            for (version, lines) in
                [("1.1", "Connection: close\r\n"), ("1.1", "Accept-Encoding: gzip\r\nConnection: close\r\n"), ("1.0", "")]
            {
                let request = format!("GET {path} HTTP/{version}\r\nHost: localhost\r\nX-Edit: {edit}\r\n{lines}\r\n");
                let (actual, used) = page_wire(direct, &request).await;
                let (expected, eager_used) = page_wire(eager, &request).await;
                assert_eq!(eager_used, 0, "{path}: {edit}");
                assert_eq!(
                    String::from_utf8_lossy(&actual),
                    String::from_utf8_lossy(&expected),
                    "{path}: {edit}, HTTP/{version} {lines:?}"
                );
                if used == 1 && !taken.contains(&edit) {
                    taken.push(edit);
                }
                if !lines.contains("gzip") {
                    let read = find(&actual, b"\r\n\r\ntype ").is_some() && find(&actual, b"; cache none; long ").is_some();
                    assert!(read, "{path}: {edit}: the middleware reads the handler's answer, before the scope's lines");
                }
            }
        }
    }
    // Those that leave the answer its type at most, or its type and a `Vary`, take the block.
    assert_eq!(
        taken,
        ["read", "replace the type", "remove the type", "a cache line, removed", "remove the cache", "a Vary"],
        "which edits leave an answer the block takes"
    );
    stop_direct.send(()).unwrap();
    stop_eager.send(()).unwrap();
    serve_direct.await.unwrap().unwrap();
    serve_eager.await.unwrap().unwrap();

    let layered = lines_app(crate::security::Policy::new().hsts(), false).layer(OuterFn(
        |req: crate::http::Request, next: Router| async move {
            let asked = req.headers().get("x-edit").cloned();
            let res = next.oneshot(req).await.unwrap();
            assert!(res.body().policy().is_none(), "an answer an outer layer is given holds all its lines");
            edit_lines(asked, res).await
        },
    ));
    let (addr, stop, server) = on_the_wire(layered).await;
    for path in ["/closed/text", "/a/text"] {
        for edit in LINE_EDITS {
            let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nX-Edit: {edit}\r\nConnection: close\r\n\r\n");
            let (wire, used) = page_wire(addr, &request).await;
            let wire = String::from_utf8_lossy(&wire).into_owned();
            assert_eq!(used, 0, "{path}: {edit}");
            assert!(wire.contains("type text/plain; charset=utf-8; cache private, no-cache; long"), "{path}: {edit}: {wire}");
            let head = wire.split("\r\n\r\n").next().unwrap();
            let count = |name: &str| head.lines().filter(|line| line.starts_with(name)).count();
            let (types, caches) = match edit {
                "remove the type" => (0, 1),
                "a second type" => (2, 1),
                "a second cache line" => (1, 2),
                "remove the cache" | "a cache line, removed" => (1, 0),
                _ => (1, 1),
            };
            assert_eq!((count("content-type: "), count("cache-control: ")), (types, caches), "{path}: {edit}: {wire}");
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[cfg(debug_assertions)]
#[tokio::test]
#[should_panic(expected = "deferred policy belongs to another dispatch")]
async fn a_policy_slot_is_not_interchangeable_between_identical_apps() {
    let app = || lines_app(crate::security::Policy::new(), false).access_log(false).build_router(true);
    let (issuer, other) = (app(), app());
    let req = Request::get("/closed/text").header(header::HOST, "localhost").body(Body::empty()).unwrap();
    let answer = issuer.clone().oneshot(req).await.unwrap();
    let index = answer.body().policy().expect("a deferred answer");
    issuer.wire_policy(index);
    other.wire_policy(index);
}

/// A per-core worker's copy of the routes (`Router::for_worker`) resolves the policies its
/// answers defer, from the table it shares with the app's routes.
#[tokio::test]
async fn a_worker_s_copy_resolves_the_policies_its_answers_defer() {
    let router = lines_app(crate::security::Policy::new(), false).access_log(false).build_router(true);
    let copy = router.for_worker();
    let req = Request::get("/closed/text").header(header::HOST, "localhost").body(Body::empty()).unwrap();
    let answer = copy.clone().oneshot(req).await.unwrap();
    let index = answer.body().policy().expect("a deferred answer");
    assert_eq!(copy.wire_policy(index).as_bytes(), router.wire_policy(index).as_bytes());
}

/// Both arms use the native connection. Its head writer counts deferred policies on this
/// test's current-thread runtime, since wire equality alone cannot prove it used them.
#[tokio::test]
async fn a_native_api_s_policy_is_identical_with_and_without_deferral() {
    use super::h1::{find, statuses, undated};
    use crate::{h1::DEFERRED, security::Policy};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // serve_wrapped_with installs process-wide logging and shutdown handlers.
    const CHILD: &str = "CORTEN_TEST_WRAPPED_POLICY_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let test = concat!(module_path!(), "::a_native_api_s_policy_is_identical_with_and_without_deferral");
        let (_, test) = test.split_once("::").unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(child.status.success(), "{}{}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
        assert!(String::from_utf8_lossy(&child.stdout).contains("1 passed"), "child must actually run the test");
        return;
    }

    let capture = async |addr, request: &str| {
        let before = DEFERRED.get();
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(request.as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        tokio::time::timeout(Duration::from_secs(10), client.read_to_end(&mut bytes)).await.unwrap().unwrap();
        (undated(&bytes), DEFERRED.get() - before)
    };
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    let post = "POST /closed/text HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 3\r\n\r\nabc";
    let keep10 = "GET /closed/text HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n";
    let close10 = "GET /closed/relayed-bare HTTP/1.0\r\nHost: localhost\r\n\r\n";
    let first11 = "GET /closed/text HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let nested = "GET /walled/api/text HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let head = "HEAD /closed/text HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    let coding = "GET /closed/long HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAccept-Encoding: br\r\n\r\n";
    let uncoded = "GET /closed/uncoded HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAccept-Encoding: br\r\n\r\n";
    let events_coded =
        "GET /closed/events-held HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAccept-Encoding: gzip\r\n\r\n";
    // The Viewer fixture's header lets the handler read a Caller without cookies or Authorization.
    let caller = "GET /closed/caller HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nViewer: Pat\r\n\r\n";
    // An upgrade the route does not take: the deferred answer passes the connection's switch
    // check, which must keep its policy.
    let upgrade = "GET /closed/text HTTP/1.1\r\nHost: localhost\r\nConnection: Upgrade, close\r\nUpgrade: websocket\r\n\r\n";
    let ok: &[u16] = &[200];
    let hsts_cases = [
        ("HTTP/1.1 close", get("/closed/text"), ok, 1),
        ("JSON", get("/closed/json"), ok, 1),
        ("POST", post.into(), ok, 1),
        ("buffer without Content-Type", get("/closed/untyped-buffer"), ok, 1),
        ("buffered relay", get("/closed/relayed-bare"), ok, 1),
        ("nested API", get("/walled/api/text"), ok, 1),
        ("upgrade offered, not taken", upgrade.into(), ok, 1),
        ("HTTP/1.0 close", close10.into(), ok, 1),
        ("HTTP/1.0 keep-alive", format!("{keep10}{close10}"), &[200, 200], 2),
        ("HTTP/1.1 pipeline", format!("{first11}{first11}{}", get("/closed/stream")), &[200, 200, 200], 2),
        ("alternating scopes", format!("{first11}{nested}{}", get("/closed/text")), &[200, 200, 200], 3),
        ("coding offer", coding.into(), ok, 1),
        // A route without compression reads no offer: its answer takes the block, as if none came.
        ("coding offer, route without compression", uncoded.into(), ok, 1),
        ("CORS scope", get("/open/text"), ok, 0),
        ("HEAD", head.into(), ok, 0),
        ("header of its own", get("/closed/no-referrer"), ok, 0),
        // Its type and a `Vary`: the policy goes after the `Vary`, before `Cache-Control`.
        ("a Vary of its own", get("/closed/vary"), ok, 1),
        ("a screen's data", get("/closed/screen"), ok, 1),
        ("held bytes of an event stream's type", get("/closed/events-held"), ok, 1),
        ("a type compression leaves alone", get("/closed/png"), ok, 1),
        ("held bytes of an event stream's type, a coding offered", events_coded.into(), ok, 1),
        ("a long text, no coding offered", get("/closed/long"), ok, 1),
        ("no content", get("/closed/no-content"), &[204], 0),
        ("Problem Details", get("/closed/problem"), &[404], 0),
        ("stream", get("/closed/stream"), ok, 0),
        ("unboxed empty body", get("/closed/nothing"), ok, 0),
        ("buffered 201", get("/closed/created"), &[201], 0),
        ("Caller read", caller.into(), ok, 1),
    ];
    for (policy, access_log, cases) in [
        (Policy::new().hsts(), false, &hsts_cases[..]),
        (Policy::new().hsts(), true, &[("access logging", get("/closed/text"), ok, 0)]),
        (Policy::new().hsts().report_only(), false, &[("report-only CSP", get("/closed/text"), ok, 1)]),
    ] {
        let app = || lines_app(policy.clone(), false).access_log(access_log);
        let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
        let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
        for &(name, ref request, expected_statuses, deferred) in cases {
            let (actual, used) = capture(direct, request).await;
            let (expected, eager_used) = capture(eager, request).await;
            assert_eq!(used, deferred, "{name}: deferred answers");
            assert_eq!(eager_used, 0, "{name}: the eager arm must not defer");
            let wire = String::from_utf8_lossy(&actual);
            assert_eq!(statuses(&wire).as_slice(), expected_statuses, "{name}: {wire}");
            assert_eq!(actual, expected, "{name}:\n{wire}\n!=\n{}", String::from_utf8_lossy(&expected));
            if name == "alternating scopes" {
                // Only the nested scope sets a stricter referrer policy.
                assert_eq!(wire.matches("\r\nreferrer-policy: no-referrer\r\n").count(), 1, "{wire}");
                // ConnectionInfo selects Informed, which must resolve each index through its inner router.
                let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
                let addr = listeners[0].local_addr().unwrap();
                let wrapped = crate::serve_wrapped_with(
                    listeners,
                    |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, "http/1.1"))),
                    app(),
                );
                let (informed, used) = tokio::select! {
                    result = wrapped => panic!("wrapped server stopped: {result:?}"),
                    answer = capture(addr, request) => answer,
                };
                assert_eq!(used, deferred, "ConnectionInfo: deferred answers");
                assert_eq!(informed, expected, "ConnectionInfo: {wire}");
            }
            if name == "buffer without Content-Type" {
                let head_end = find(&actual, b"\r\n\r\n").unwrap();
                assert!(find(&actual[..head_end], b"\r\ncontent-type:").is_none());
                assert_eq!(&actual[head_end + 4..], b"\x00\xff");
            }
            if name == "report-only CSP" {
                assert!(find(&actual, b"\r\ncontent-security-policy-report-only: ").is_some(), "{name}: {wire}");
            }
        }
        stop_direct.send(()).unwrap();
        stop_eager.send(()).unwrap();
        serve_direct.await.unwrap().unwrap();
        serve_eager.await.unwrap().unwrap();
    }
}

/// The private native optimization is invisible to a public router and to an outer Tower
/// layer that reads and edits the policy. Compare every line, including its position.
#[tokio::test]
async fn a_native_api_s_policy_is_the_public_routers_even_through_an_outer_layer() {
    let app = || lines_app(crate::security::Policy::new().hsts(), false);
    for layered in [false, true] {
        let router = app().router();
        let req = Request::get("/closed/text").header(header::HOST, "localhost").body(Body::empty()).unwrap();
        let public = router.clone().oneshot(req).await.unwrap();
        assert!(public.body().policy().is_none());
        assert!(public.headers().contains_key(header::STRICT_TRANSPORT_SECURITY));
        let app = if layered {
            app().layer(OuterFn(|req: crate::http::Request, next: Router| async move {
                let mut res = next.oneshot(req).await.unwrap();
                assert!(res.body().policy().is_none());
                assert!(res.headers().contains_key(header::STRICT_TRANSPORT_SECURITY));
                // An API answer no longer brings a default Referrer-Policy; edit a line every one has.
                assert!(res
                    .headers_mut()
                    .insert(header::STRICT_TRANSPORT_SECURITY, http::HeaderValue::from_static("max-age=60"))
                    .is_some());
                res
            }))
        } else {
            app()
        };
        let (addr, stop, server) = on_the_wire(app).await;
        let mut wire = Wire::to(addr).await;
        for path in
            ["/closed/text", "/walled/api/text", "/closed/nothing", "/closed/no-referrer", "/closed/no-store", "/open/text"]
        {
            let (_, mut expected, body) = lines_sent(&router, "GET", path, &[("host", "localhost")]).await;
            if layered {
                expected.iter_mut().find(|(n, _)| n == "strict-transport-security").unwrap().1 = b"max-age=60".to_vec();
            }
            let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
            let (status, head, got) = wire.ask(req.as_bytes()).await;
            assert_eq!(status, 200, "{path}: {head}");
            let fields: Vec<_> = head
                .lines()
                .skip(1)
                .filter_map(|line| line.split_once(": "))
                .filter(|(name, _)| !matches!(*name, "date" | "content-length"))
                .map(|(name, value)| (name.to_owned(), value.as_bytes().to_vec()))
                .collect();
            assert_eq!(fields, expected, "{path}: layered {layered}");
            assert_eq!(got.as_bytes(), body, "{path}");
        }
        drop(wire);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
    }
}

/// A page scope's document on Corten's own connection is sent byte for byte as the stages send
/// it, whether the native writer writes the scope's document lines from bytes compiled at
/// startup ([`crate::security::Wire::document`]) or the stages insert them: under each policy,
/// to a plain `GET`, one with a language, a cookie or a browser's navigation lines, over HTTP/1.0
/// and in a pipeline, one that offers a coding, from a caller, one whose page sets cookies, and in
/// an area with a policy of its own. What it does not take is sent as it was too, the writer given
/// no lines: a notice's page, a `HEAD`, a
/// conditional `GET` (its `304` too), the runtime's navigation and action and a request for
/// data, a public or keyed page, a redirect, the error page, a style block, a relayed page and
/// HTML of another type. Only `Date` and a request's nonce are masked; `ETag`, `Cache-Control`,
/// the policy and `Content-Length` are compared as sent.
#[tokio::test]
async fn a_native_page_s_policy_is_identical_with_and_without_deferral() {
    use super::h1::{find, statuses};
    let capture = page_wire;
    let get = |path: &str, lines: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{lines}Connection: close\r\n\r\n");
    let kept = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
    let keep10 = "GET / HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n";
    let close10 = "GET /big HTTP/1.0\r\nHost: localhost\r\n\r\n";
    let browser = "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nSec-Fetch-Site: none\r\n";
    let notice = format!("Cookie: __Host-corten-notice=p={}&m=Saved\r\n", crate::page::path_key("/"));
    let (mut deferred_total, mut compared) = (0, 0);
    for (name, policy, dev) in lines_policies() {
        // `corten dev` defers nothing. A policy with no default `Cache-Control` leaves the native
        // writer nothing, and so does one that sends no security headers, unless it keeps HSTS.
        let sends = policy.cache_default() && (policy.sends_security_headers() || policy.sends_hsts());
        let page = usize::from(!dev && sends);
        let ok: &[u16] = &[200];
        let cases: Vec<(&str, String, Option<&[u16]>, usize)> = vec![
            ("page", get("/", ""), Some(ok), page),
            ("big page", get("/big", ""), Some(ok), page),
            ("a language asked for", get("/", "Accept-Language: fr-FR,fr;q=0.5\r\n"), Some(ok), page),
            ("a browser's navigation, uncompressed", get("/", browser), Some(ok), page),
            ("a cookie", get("/", "Cookie: viewer=ann\r\n"), Some(ok), page),
            // A document the policy gives a line of its own defers its document lines; one it
            // gives none takes its scope's lines as one block, as any other answer does.
            ("a handler's document", get("/a/html", ""), Some(ok), page),
            ("an area's document", get("/walled/document", ""), Some(ok), page),
            // A route whose requests may be in the API inside the area finds its scope by path.
            ("an area's route by path", get("/walled/html", ""), Some(ok), 0),
            ("HTTP/1.0 keep-alive", format!("{keep10}{close10}"), Some(&[200, 200]), 2 * page),
            ("pipeline", format!("{}{}{}", kept("/"), kept("/a/text"), get("/big", "")), Some(&[200, 200, 200]), 3 * page),
            ("HEAD", "HEAD / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".into(), Some(ok), 0),
            ("If-None-Match: *", get("/", "If-None-Match: *\r\n"), Some(&[304]), 0),
            ("a stale If-None-Match", get("/", "If-None-Match: \"stale\"\r\n"), Some(ok), 0),
            ("a coding offered", get("/big", "Accept-Encoding: gzip\r\n"), Some(ok), page),
            ("a coding refused", get("/big", "Accept-Encoding: gzip;q=0\r\n"), Some(ok), page),
            (
                "a coding offered and a stale If-None-Match",
                get("/big", "Accept-Encoding: gzip\r\nIf-None-Match: \"a\"\r\n"),
                Some(ok),
                0,
            ),
            (
                "a coding offered and If-None-Match: *",
                get("/big", "Accept-Encoding: gzip\r\nIf-None-Match: *\r\n"),
                Some(&[304]),
                0,
            ),
            ("a caller's page", get("/mine", "Viewer: Pat\r\n"), Some(ok), page),
            ("a caller's page, a coding offered", get("/mine", "Viewer: Pat\r\nAccept-Encoding: gzip\r\n"), Some(ok), page),
            ("a refused caller, a coding offered", get("/mine", "Accept-Encoding: gzip\r\n"), Some(&[303]), 0),
            ("a page that sets cookies", get("/cookies", ""), Some(ok), page),
            ("a page that sets cookies, a coding offered", get("/cookies", "Accept-Encoding: gzip\r\n"), Some(ok), page),
            ("a page that sets cookies, If-None-Match: *", get("/cookies", "If-None-Match: *\r\n"), None, 0),
            ("a renewed session's page", get("/renewed", "Viewer: Pat\r\n"), Some(ok), page),
            (
                "a renewed session's page, a coding offered",
                get("/renewed", "Viewer: Pat\r\nAccept-Encoding: gzip\r\n"),
                Some(ok),
                page,
            ),
            // Its cookie's removal comes with a `corten-notice` line, which the block does not take.
            ("a notice's page", get("/", &notice), Some(ok), 0),
            ("the runtime's full page", get("/", "corten: page\r\n"), Some(ok), page),
            ("the runtime's navigation", get("/", "corten: nav\r\n"), None, 0),
            ("the runtime's action", get("/", "corten: action\r\n"), None, 0),
            ("data", get("/", "Accept: application/json\r\n"), None, 0),
            ("data that takes HTML", get("/", "Accept: application/json, text/html\r\n"), None, 0),
            ("public page", get("/inline", ""), Some(ok), 0),
            ("shared page", get("/shared", ""), Some(ok), 0),
            ("redirect", get("/moved", ""), None, 0),
            ("error page", get("/fails", ""), Some(&[500]), 0),
            ("unknown URL", get("/unknown", ""), Some(&[404]), 0),
            ("style block", get("/a/style", ""), Some(ok), 0),
            ("relayed page", get("/a/relayed-page", ""), Some(ok), 0),
            ("a Cache mark", get("/a/typed", ""), Some(ok), 0),
            ("HTML of another type", get("/a/features", ""), Some(ok), 0),
            ("a nonce taken", get("/nonced", ""), Some(ok), 0),
        ];
        let app = || lines_app(policy.clone(), dev);
        let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
        let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
        for (case, request, expected_statuses, deferred) in &cases {
            let said = format!("{name}: {case}");
            let (actual, used) = capture(direct, request).await;
            let (expected, eager_used) = capture(eager, request).await;
            let wire = String::from_utf8_lossy(&actual);
            assert_eq!(used, *deferred, "{said}: deferred answers\n{wire}");
            assert_eq!(eager_used, 0, "{said}: the eager arm must not defer");
            if let Some(expected_statuses) = expected_statuses {
                assert_eq!(statuses(&wire).as_slice(), *expected_statuses, "{said}: {wire}");
            }
            // Under `corten dev` each server has its own shell key and reload id, and neither defers.
            if dev {
                assert_eq!(statuses(&wire), statuses(&String::from_utf8_lossy(&expected)), "{said}");
            } else {
                assert_eq!(wire, String::from_utf8_lossy(&expected), "{said}");
            }
            deferred_total += used;
            compared += 1;
        }
        // A keyed page draws a new submit key for each request, so its body differs; it is not
        // deferred, and is sent with the same lines.
        let (keyed, used) = capture(direct, &get("/keyed", "")).await;
        assert_eq!(used, 0, "{name}: a keyed page");
        if !dev {
            let head = |bytes: &[u8]| bytes[..find(bytes, b"\r\n\r\n").unwrap()].to_vec();
            let (eager_keyed, _) = capture(eager, &get("/keyed", "")).await;
            assert_eq!(head(&keyed), head(&eager_keyed), "{name}: a keyed page's lines");
        }
        stop_direct.send(()).unwrap();
        stop_eager.send(()).unwrap();
        serve_direct.await.unwrap().unwrap();
        serve_eager.await.unwrap().unwrap();
    }
    assert!(deferred_total > 100 && compared > 250, "{deferred_total} deferred of {compared} compared");
}

/// A page scope's answer other than its document that brings its type at most is sent byte for
/// byte as the stages send it, whether the native writer writes the scope's lines before
/// `Cache-Control` from one block compiled at startup ([`crate::security::Wire::lines`]) or the
/// stages insert them: under each policy [`lines_policies`] lists and one with sources of its
/// own, for each answer of a handler's it takes (text, JSON, a long text, a buffer with no type, a buffered relay, a type with one `Vary` of its own, a screen's data,
/// HTML and a worker's script where the policy gives
/// neither a line of its own), on a plain `GET`, one that closes, one with a cookie, one that
/// offers an upgrade the route does not take, one that offers a coding, over HTTP/1.0 and in a
/// pipeline. What it leaves is sent as it was, the writer given no lines: a `HEAD`, a `POST`, a
/// request that names a tag (its `304` too), an answer with a line of its own, another status,
/// a stream, no body, a `Cache` mark and a request that took its nonce. Only `Date` and a nonce
/// are masked.
#[tokio::test]
async fn a_page_scope_s_answer_is_identical_with_its_lines_as_one_block() {
    use super::h1::statuses;
    use crate::security::Policy;
    let get = |path: &str, lines: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{lines}Connection: close\r\n\r\n");
    let kept = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
    let mut policies = lines_policies();
    policies.push((
        "sources of its own",
        Policy::new()
            .script_src("https://js.example")
            .style_src("https://css.example")
            .img_src("https://img.example")
            .connect_src("https://api.example")
            .hsts(),
        false,
    ));
    let (mut deferred_total, mut compared) = (0, 0);
    for (name, policy, dev) in policies {
        let sends = policy.cache_default() && (policy.sends_security_headers() || policy.sends_hsts());
        let block = usize::from(!dev && sends);
        // A document or a worker's script the policy gives a line of its own (a feature to deny,
        // where reports go) is left to the stages, or, for a page's own document, its own block.
        let own_lines = policy.sends_security_headers() && name != "every feature allowed";
        let html = if own_lines { usize::from(!dev && policy.cache_default()) } else { block };
        let worker = if own_lines { 0 } else { block };
        let ok: &[u16] = &[200];
        let cases: Vec<(&str, String, &[u16], usize)> = vec![
            ("text", get("/a/text", ""), ok, block),
            ("text, kept open", format!("{}{}", kept("/a/text"), get("/a/text", "")), &[200, 200], 2 * block),
            ("text with a cookie", get("/a/text", "Cookie: viewer=ann\r\n"), ok, block),
            ("an upgrade offered, not taken", get("/a/text", "Upgrade: websocket\r\nConnection: Upgrade\r\n"), ok, block),
            ("HTTP/1.0", "GET /a/text HTTP/1.0\r\nHost: localhost\r\n\r\n".into(), ok, block),
            ("JSON", get("/a/json", ""), ok, block),
            ("a long text, no coding offered", get("/a/long", ""), ok, block),
            ("a buffer with no type", get("/a/untyped-buffer", ""), ok, block),
            ("a buffered relay", get("/a/relayed-bare", ""), ok, block),
            // Its type and a `Vary`: the block goes after the `Vary`, before `Cache-Control`.
            ("a Vary of its own", get("/a/vary", ""), ok, block),
            ("a screen's data", get("/a/screen", ""), ok, block),
            ("held bytes of an event stream's type", get("/a/events-held", ""), ok, block),
            ("a type compression leaves alone", get("/a/png", ""), ok, block),
            ("no content", get("/a/no-content", ""), &[204], 0),
            ("Problem Details", get("/a/problem", ""), &[404], 0),
            ("HTML", get("/a/html", ""), ok, html),
            ("a worker's script", get("/a/worker", ""), ok, worker),
            ("pipeline", format!("{}{}{}", kept("/a/text"), kept("/a/json"), get("/a/two", "")), &[200, 200, 200], 2 * block),
            ("HEAD", "HEAD /a/text HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".into(), ok, 0),
            ("POST", "POST /a/text HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(), ok, 0),
            ("If-None-Match: *", get("/a/text", "If-None-Match: *\r\n"), &[304], 0),
            ("a stale If-None-Match", get("/a/text", "If-None-Match: \"stale\"\r\n"), ok, 0),
            ("a coding offered", get("/a/long", "Accept-Encoding: gzip\r\n"), ok, block),
            ("a line of its own", get("/a/no-referrer", ""), ok, 0),
            ("another status", get("/a/created", ""), &[201], 0),
            ("a stream", get("/a/stream", ""), ok, 0),
            ("no body", get("/a/nothing", ""), ok, 0),
            ("a Cache mark", get("/a/typed", ""), ok, 0),
            ("a nonce taken", get("/nonced", ""), ok, 0),
        ];
        let app = || lines_app(policy.clone(), dev);
        let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
        let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
        for (case, request, expected_statuses, deferred) in &cases {
            let said = format!("{name}: {case}");
            let (actual, used) = page_wire(direct, request).await;
            let (expected, eager_used) = page_wire(eager, request).await;
            let wire = String::from_utf8_lossy(&actual);
            assert_eq!(used, *deferred, "{said}: deferred answers\n{wire}");
            assert_eq!(eager_used, 0, "{said}: the eager arm must not defer");
            assert_eq!(statuses(&wire).as_slice(), *expected_statuses, "{said}: {wire}");
            if dev {
                assert_eq!(statuses(&wire), statuses(&String::from_utf8_lossy(&expected)), "{said}");
            } else {
                assert_eq!(wire, String::from_utf8_lossy(&expected), "{said}");
            }
            deferred_total += used;
            compared += 1;
        }
        stop_direct.send(()).unwrap();
        stop_eager.send(()).unwrap();
        serve_direct.await.unwrap().unwrap();
        serve_eager.await.unwrap().unwrap();
    }
    assert!(deferred_total > 100 && compared > 300, "{deferred_total} deferred of {compared} compared");
}

/// Every answer [`lines_answer`] makes, in every scope, to a request that offers a coding or
/// refuses one is sent byte for byte the same with its scope's lines as a block and with each
/// inserted, whether compression changes its body in place, puts a coded stream in its place or
/// leaves it.
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn an_answer_to_a_coding_offer_is_identical_with_and_without_a_block() {
    use super::h1::{find, statuses};
    let app = || lines_app(crate::security::Policy::new().hsts(), false);
    let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
    let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
    let (mut blocks, mut coded, mut coded_streams) = (0, 0, 0);
    for scope in ["/a", "/closed", "/open", "/walled", "/walled/api"] {
        for kind in LINES_KINDS.into_iter().chain(["events-held", "untyped-buffer"]) {
            for offer in ["gzip, deflate, br, zstd", "gzip", "br", "gzip;q=0"] {
                for version in ["1.1", "1.0"] {
                    let request = format!(
                        "GET {scope}/{kind} HTTP/{version}\r\nHost: localhost\r\nAccept-Encoding: {offer}\r\nConnection: close\r\n\r\n"
                    );
                    let (actual, used) = page_wire(direct, &request).await;
                    let (expected, eager_used) = page_wire(eager, &request).await;
                    let said = format!("{scope}/{kind} over HTTP/{version}, {offer}");
                    assert_eq!(actual, expected, "{said}: {}\n!=\n{}", actual.escape_ascii(), expected.escape_ascii());
                    assert_eq!(eager_used, 0, "{said}: the eager arm must not defer");
                    let head = String::from_utf8_lossy(&actual[..find(&actual, b"\r\n\r\n").unwrap()]).into_owned();
                    if used == 1 {
                        assert_eq!(statuses(&head), [200], "{said}");
                        blocks += 1;
                        if head.contains("\r\ncontent-encoding: ") {
                            coded += 1;
                            coded_streams += usize::from(kind == "events-held");
                        }
                    }
                }
            }
        }
    }
    stop_direct.send(()).unwrap();
    stop_eager.send(()).unwrap();
    serve_direct.await.unwrap().unwrap();
    serve_eager.await.unwrap().unwrap();
    assert!(blocks > 200 && coded > 40, "{blocks} from a block, {coded} of them coded");
    // Two offers and two versions, in each scope that has a block and finds it by its route.
    assert!(coded_streams >= 8, "{coded_streams} held event streams coded with their lines as a block");
}

/// Whatever body goes out in place of one that took its scope's block has that block, and is
/// framed as it would be without it: a body with room for it, one with none (a stream) and an
/// empty one.
#[test]
fn a_body_put_in_place_of_one_that_took_a_policy_has_that_policy() {
    use crate::body::Framing;
    use crate::security::{Applied, Lines, Owed, Policy, Wire, WirePolicies};
    use http_body::Body as _;
    let applied = Applied::new(Policy::new(), &[]);
    let lines = Lines::from(&applied.lines(&applied.csp, false));
    let mut policies = WirePolicies::default();
    let run = Wire::lines(&lines, &mut policies).unwrap();
    let chunks = || futures_util::stream::iter([Ok::<_, std::io::Error>(crate::http::Bytes::from_static(b"piece"))]);
    let framed = |body: &Body| match body.framing() {
        Framing::Ordinary(known, _) => known,
        _ => panic!("an ordinary body"),
    };
    type Made = Box<dyn Fn() -> Body>;
    let bodies: [(&str, Made); 5] = [
        ("empty", Box::new(Body::empty)),
        ("held", Box::new(|| Body::from("held"))),
        ("received", Box::new(|| Body::received("received".into()))),
        ("a stream", Box::new(move || Body::from_stream(chunks()))),
        ("an app's own", Box::new(|| Body::new(http_body_util::Full::new(crate::http::Bytes::from_static(b"own"))))),
    ];
    for (name, make) in &bodies {
        let mut res = crate::http::Response::new(Body::from("original"));
        let owed = applied.ready(&mut res, &lines, None, &applied.csp, false, Some((run, &crate::cache::PRIVATE))).unwrap();
        let block = res.body().policy();
        assert!(block.is_some(), "{name}");
        let mut body = owed.hold(res).through(|res| res.map(|_| make())).into_body();
        assert_eq!(body.policy(), block, "{name}");
        let plain = make();
        assert!(framed(&body) == framed(&plain), "{name}: framed as it was");
        assert_eq!(body.size_hint().exact(), plain.size_hint().exact(), "{name}");
        assert_eq!(body.held(), plain.held(), "{name}");
        assert!(body.stream_state() == plain.stream_state(), "{name}");
        // It already has one: nothing is put around it again.
        let size = body.boxed_size();
        body.keep_policy(run);
        assert_eq!(body.boxed_size(), size, "{name}");
        // One that took none leaves none.
        let none = Owed::NOTHING.hold(crate::http::Response::new(Body::from("original"))).through(|res| res.map(|_| make()));
        assert!(none.body().policy().is_none(), "{name}");
    }
}

/// What `request` gets from the server at `addr` on this test's thread, until it closes the
/// connection, with `Date` and any nonce blanked, and how many answers the native writer gave
/// deferred lines.
async fn page_wire(addr: std::net::SocketAddr, request: &str) -> (Vec<u8>, usize) {
    use super::h1::{find, undated};
    use crate::h1::DEFERRED;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let before = DEFERRED.get();
    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    client.write_all(request.as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), client.read_to_end(&mut bytes)).await.unwrap().unwrap();
    let mut bytes = undated(&bytes);
    // A nonce differs on every request, so it is blanked where one was taken: in the policy, in a
    // page and in the text that shows it.
    for mark in [&b"'nonce-"[..], b"nonce=\"", b"nonce "] {
        let mut from = 0;
        while let Some(at) = find(&bytes[from..], mark) {
            let start = from + at + mark.len();
            let end = start + bytes[start..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
            bytes[start..end].fill(b'-');
            from = end;
        }
    }
    (bytes, DEFERRED.get() - before)
}

/// A count a page's layout shows ([`crate::LayoutRead`]), counting its reads.
#[derive(Clone, Default)]
struct LinesCount(Arc<std::sync::atomic::AtomicUsize>);

impl crate::LayoutRead for LinesCount {
    type Value = u32;

    fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Some(async { 3 })
    }

    fn view(count: &u32) -> impl Render + '_ {
        html! { <span>{*count}</span> }
    }
}

/// A layout with the count in its header.
#[crate::component]
fn CountedLayout(req: &Req, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Counted"</title>
                <Corten />
            </head>
            <body>
                <header>"Cart "{crate::later::<LinesCount>()}</header>
                <main>{children}</main>
            </body>
        </html>
    }
}

/// A page in a layout that reads a value is sent the same with its scope's document lines
/// deferred as with them inserted, and its read runs once for each full page either way; the
/// runtime's navigation, which the layout is not drawn for, reads nothing and defers nothing.
#[tokio::test]
async fn a_page_in_a_layout_with_a_read_is_sent_the_same_with_its_lines_deferred() {
    let count = LinesCount::default();
    let app = || {
        let page =
            get(|req: Req| async move { req.page::<ForOne>(CountedLayout { req: &req, children: html! { <p>"home"</p> } }) });
        App::new(Routes::from(Table::new().route("/", page))).layout_read(count.clone())
    };
    let (direct, stop_direct, serve_direct) = on_the_wire(app()).await;
    let (eager, stop_eager, serve_eager) = on_the_wire(app().test_eager_policy(true)).await;
    let reads = || count.0.load(std::sync::atomic::Ordering::SeqCst);
    for (lines, deferred, read) in [("", 1, 1), ("corten: nav\r\n", 0, 0)] {
        let request = format!("GET / HTTP/1.1\r\nHost: localhost\r\n{lines}Connection: close\r\n\r\n");
        let before = reads();
        let (actual, used) = page_wire(direct, &request).await;
        let (expected, eager_used) = page_wire(eager, &request).await;
        let wire = String::from_utf8_lossy(&actual);
        assert_eq!((used, eager_used), (deferred, 0), "{lines}: deferred answers\n{wire}");
        assert_eq!(reads() - before, 2 * read, "{lines}: layout reads");
        assert!(wire.starts_with("HTTP/1.1 200 OK\r\n"), "{wire}");
        if read == 1 {
            assert!(wire.contains("Cart <span>3</span>"), "{wire}");
        }
        assert_eq!(wire, String::from_utf8_lossy(&expected), "{lines}");
    }
    stop_direct.send(()).unwrap();
    stop_eager.send(()).unwrap();
    serve_direct.await.unwrap().unwrap();
    serve_eager.await.unwrap().unwrap();
}

/// A deferred page answer never reaches an outer layer: the layer reads and edits its whole
/// policy, as it does on a public router, and the wire sends what the layer left.
#[tokio::test]
async fn a_native_page_s_policy_is_the_public_routers_even_through_an_outer_layer() {
    let app = || lines_app(crate::security::Policy::new().hsts(), false);
    let router = app().router();
    let layered = app().layer(OuterFn(|req: crate::http::Request, next: Router| async move {
        let mut res = next.oneshot(req).await.unwrap();
        assert!(res.body().policy().is_none());
        assert!(res.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        assert!(res
            .headers_mut()
            .insert(header::STRICT_TRANSPORT_SECURITY, http::HeaderValue::from_static("max-age=60"))
            .is_some());
        res
    }));
    let (addr, stop, server) = on_the_wire(layered).await;
    let mut wire = Wire::to(addr).await;
    for path in ["/", "/big", "/walled/document"] {
        let (_, mut expected, body) = lines_sent(&router, "GET", path, &[("host", "localhost")]).await;
        assert!(expected.iter().any(|(name, _)| name == "content-security-policy"), "{path}");
        expected.iter_mut().find(|(n, _)| n == "strict-transport-security").unwrap().1 = b"max-age=60".to_vec();
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let (status, head, got) = wire.ask(req.as_bytes()).await;
        assert_eq!(status, 200, "{path}: {head}");
        let fields: Vec<_> = head
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(": "))
            .filter(|(name, _)| !matches!(*name, "date" | "content-length"))
            .map(|(name, value)| (name.to_owned(), value.as_bytes().to_vec()))
            .collect();
        assert_eq!(fields, expected, "{path}");
        assert_eq!(got.as_bytes(), body, "{path}");
    }
    drop(wire);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// What a page scope's document leaves to the native writer
/// ([`crate::security::Applied::defer_document`]): the lines [`crate::security::Applied::headers`]
/// and [`crate::security::Applied::document`] add to the answer `Req::page` makes, compiled once,
/// for that answer on a request that took no nonce, and nothing for any other, which it leaves
/// as it was.
#[test]
fn only_a_page_s_own_document_defers_its_lines() {
    use crate::security::{Applied, NonceSlot, StyleBlock, Wire, WirePolicies};
    let page = || {
        let mut res = crate::page::html_response(
            StatusCode::OK,
            "<!doctype html><title>A</title>".into(),
            None,
            http::HeaderValue::from_static(crate::page::VARY),
        );
        res.headers_mut().insert(crate::page::SHELL_HEADER, http::HeaderValue::from_static("0"));
        res
    };
    let mut policies = WirePolicies::default();
    let mut refused = 0;
    for (name, policy, _) in lines_policies() {
        let applied = Applied::new(policy, &[]);
        // A policy with no default `Cache-Control`, or one that sends no security headers and no
        // HSTS, leaves a document no run of lines to defer.
        let Some(run) = Wire::document(&applied, &applied.csp, &mut policies) else {
            let none = !applied.sends_security_headers() && !applied.sends_hsts();
            assert!(none || !applied.cache_default(), "{name}: a run of lines to defer");
            continue;
        };
        let slot = NonceSlot::new(7, false);
        // The lines are the two stages' own, in their order.
        let mut each = page();
        let own = each.headers().len();
        applied.headers(&mut each, Some(&slot), &applied.csp, true);
        applied.document(&mut each, &applied.csp, false);
        let added: Vec<u8> = each
            .headers()
            .iter()
            .skip(own)
            .flat_map(|(line, value)| [line.as_str().as_bytes(), b": ", value.as_bytes(), b"\r\n"].concat())
            .collect();
        assert_eq!(policies.get(run).as_bytes(), added, "{name}");
        let mut res = page();
        res.headers_mut().insert(header::CONTENT_LANGUAGE, http::HeaderValue::from_static("fr"));
        assert!(applied.defer_document(&mut res, Some(&slot), run).is_some(), "{name}");
        assert_eq!(res.body().policy(), Some(run), "{name}");
        assert_eq!(res.headers().len(), 4, "{name}: no line added");
        // A cookie's lines stay in the map, where the cache stage looks for them.
        let mut res = page();
        for cookie in ["a=1", "b=2"] {
            res.headers_mut().append(header::SET_COOKIE, http::HeaderValue::from_static(cookie));
        }
        let own = lines_of(res.headers());
        assert!(applied.defer_document(&mut res, Some(&slot), run).is_some(), "{name}: cookies");
        assert_eq!((res.body().policy(), lines_of(res.headers())), (Some(run), own), "{name}: cookies");
        let taken = NonceSlot::new(7, false);
        taken.get();
        type Change = fn(&mut Response);
        let changes: [(&str, Change); 12] = [
            ("JSON", |res| {
                res.headers_mut().insert(header::CONTENT_TYPE, http::HeaderValue::from_static("application/json"));
            }),
            ("HTML of another type", |res| {
                res.headers_mut().insert(header::CONTENT_TYPE, http::HeaderValue::from_static("text/html"));
            }),
            ("a line of its own", |res| {
                res.headers_mut().insert("x-own", http::HeaderValue::from_static("1"));
            }),
            ("a line of its own after cookies", |res| {
                for cookie in ["a=1", "b=2"] {
                    res.headers_mut().append(header::SET_COOKIE, http::HeaderValue::from_static(cookie));
                }
                res.headers_mut().insert("x-own", http::HeaderValue::from_static("1"));
            }),
            ("its type twice", |res| {
                let kind = res.headers()[header::CONTENT_TYPE].clone();
                res.headers_mut().append(header::CONTENT_TYPE, kind);
            }),
            ("a second type", |res| {
                res.headers_mut().append(header::CONTENT_TYPE, http::HeaderValue::from_static("text/plain"));
            }),
            ("a Cache-Control", |res| {
                res.headers_mut().insert(header::CACHE_CONTROL, http::HeaderValue::from_static("no-store"));
            }),
            // `remove` moves the map's last line into the place it empties.
            ("a Cache-Control right after its type", |res| {
                res.headers_mut().insert(header::CACHE_CONTROL, http::HeaderValue::from_static("no-store"));
                res.headers_mut().remove(header::VARY);
                assert_eq!(res.headers().keys().nth(1), Some(&header::CACHE_CONTROL));
            }),
            ("a style block", |res| {
                res.extensions_mut().insert(StyleBlock("'sha256-c3R5bGU='".to_string()));
            }),
            ("a Cache mark", |res| {
                Cache::public(Duration::from_secs(60)).apply(res);
                res.headers_mut().remove(header::CACHE_CONTROL);
            }),
            ("the runtime's patch", |res| {
                res.headers_mut().insert(crate::page::PATCH_HEADER, http::HeaderValue::from_static("1"));
            }),
            ("a streamed body", |res| {
                let chunks = futures_util::stream::iter([Ok::<_, std::io::Error>(crate::http::Bytes::from_static(b"<p>"))]);
                *res.body_mut() = Body::from_stream(chunks);
            }),
        ];
        let mut check = |said: &str, res: &mut Response, nonce: Option<&NonceSlot>| {
            let (lines, marks) = (lines_of(res.headers()), res.extensions().len());
            assert!(applied.defer_document(res, nonce, run).is_none(), "{name}: {said}");
            assert_eq!(lines_of(res.headers()), lines, "{name}: {said}");
            assert_eq!(res.extensions().len(), marks, "{name}: {said}");
            assert!(res.body().policy().is_none(), "{name}: {said}");
            refused += 1;
        };
        for (said, change) in changes {
            let mut res = page();
            change(&mut res);
            check(said, &mut res, Some(&slot));
        }
        check("no nonce slot", &mut page(), None);
        check("a nonce taken", &mut page(), Some(&taken));
    }
    assert!(refused > 100, "{refused}");
}

/// An answer as it leaves the app: its status, its header lines in the order they are sent, and
/// its body. The request's nonce, where one was taken, is blanked in both.
type LinesSent = (StatusCode, Vec<(String, Vec<u8>)>, Vec<u8>);

/// An answer's lines as compared: under a policy that opts out of the security headers or the
/// default `Cache-Control` (`opted_out`), a `304` in name order. It drops its type with
/// `HeaderMap::remove`, which moves the map's last line into that place; with no default line
/// last, the line the test's middleware adds (and the comparison leaves out) changes which line
/// moves, and nothing else differs. Under every other policy the order is compared as sent.
fn in_order(mut sent: LinesSent, opted_out: bool) -> (StatusCode, Vec<(String, Vec<u8>)>) {
    if opted_out && sent.0 == StatusCode::NOT_MODIFIED {
        sent.1.sort_by(|a, b| a.0.cmp(&b.0));
    }
    (sent.0, sent.1)
}

async fn lines_sent(router: &Router, method: &str, path: &str, headers: &[(&str, &str)]) -> LinesSent {
    let mut req = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let (parts, body) = res.into_parts();
    let mut body = body.collect().await.unwrap().to_bytes().to_vec();
    let mut lines = lines_of(&parts.headers);
    let nonce = lines
        .iter()
        .find_map(|(_, value)| {
            let at = value.windows(7).position(|window| window == b"'nonce-")? + 7;
            Some(value.get(at..at + 32)?.to_vec())
        })
        // With no CSP to name it (`Policy::without_security_headers`), the body does: an attribute
        // (`nonce="…"`) or a handler's text (`nonce …`).
        .or_else(|| {
            let at = body.windows(6).position(|window| window == b"nonce=" || window == b"nonce ")? + 6;
            let at = at + usize::from(body.get(at) == Some(&b'"'));
            Some(body.get(at..at + 32)?.to_vec())
        });
    if let Some(nonce) = nonce {
        let blank = |bytes: &mut Vec<u8>| {
            let mut from = 0;
            while let Some(at) = bytes[from..].windows(32).position(|window| window == nonce) {
                bytes[from + at..from + at + 32].fill(b'-');
                from += at + 32;
            }
        };
        blank(&mut body);
        lines.iter_mut().for_each(|(_, value)| blank(value));
    }
    (parts.status, lines, body)
}

/// The requests each path of a [`lines_app`] is asked with: a method and header lines.
const LINES_REQUESTS: [(&str, &[(&str, &str)]); 15] = [
    ("GET", &[]),
    (
        "GET",
        &[
            ("accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"),
            ("accept-language", "fr-FR,fr;q=0.5"),
            ("accept-encoding", "gzip, deflate, br, zstd"),
            ("sec-fetch-site", "none"),
        ],
    ),
    ("GET", &[("accept-encoding", "gzip")]),
    ("GET", &[("if-none-match", "*")]),
    ("HEAD", &[]),
    ("GET", &[("corten", "nav"), ("accept-encoding", "br")]),
    ("GET", &[("accept", "application/json")]),
    // A data client that takes HTML too: a page without data answers it the document.
    ("GET", &[("accept", "application/json, text/html")]),
    ("GET", &[("cookie", "viewer=ann")]),
    ("GET", &[("authorization", "Bearer t"), ("accept-encoding", "zstd")]),
    ("GET", &[("origin", "https://partner.example"), ("accept-encoding", "br")]),
    ("OPTIONS", &[("origin", "https://partner.example"), ("access-control-request-method", "GET")]),
    ("POST", &[("origin", "https://evil.example"), ("sec-fetch-site", "cross-site"), ("accept", "text/html")]),
    ("POST", &[("sec-fetch-site", "same-origin")]),
    ("GET", &[("host", "rebound.attacker.example:3917")]),
];

/// The app sends an answer given its scope's lines in one pass as it sends the same answer with
/// each line inserted. Every answer of a [`lines_app`], under each policy and in each scope, to
/// each request, is compared with the same app's to the same request when its middleware gives
/// the answer one more line ([`OneMore`]), which no stage reads and which leaves each of the
/// scope's lines to be inserted: the status, the lines in the order they are sent but for that
/// one, and the body are the same, and so is the answer to the same request asked again with
/// its tag.
#[tokio::test]
async fn an_answer_given_its_scope_s_lines_in_one_pass_is_sent_as_one_each_line_is_inserted_into() {
    let mut paths: Vec<String> = [
        "/",
        "/big",
        "/inline",
        "/keyed",
        "/shared",
        "/moved",
        "/fails",
        "/nonced",
        "/unknown",
        "/closed/unknown/url",
        "/health/live",
    ]
    .map(String::from)
    .to_vec();
    for scope in ["/a", "/closed", "/open", "/walled", "/walled/api"] {
        paths.extend(LINES_KINDS.iter().map(|kind| format!("{scope}/{kind}")));
    }
    let less = |mut sent: LinesSent| {
        let had = sent.1.len();
        sent.1.retain(|(name, _)| name != "x-one-more");
        (had - sent.1.len(), sent)
    };
    let (mut compared, mut marked) = (0, 0);
    for (policy, made, dev) in lines_policies() {
        let opted_out = !made.sends_security_headers() || !made.cache_default();
        let app = lines_app(made, dev).middleware(OneMore).router();
        for path in &paths {
            for (method, headers) in LINES_REQUESTS {
                let said = format!("{policy}: {method} {path} {headers:?}");
                let mut asks = headers.to_vec();
                asks.push(("x-each", "1"));
                let (none, one_sent) = less(lines_sent(&app, method, path, headers).await);
                let (more, each_sent) = less(lines_sent(&app, method, path, &asks).await);
                assert_eq!(none, 0, "{said}");
                marked += more;
                // A submit key is drawn for each request: its page is as long either way.
                let drawn = path == "/keyed";
                let body = |sent: &LinesSent| if drawn { sent.2.len().to_string().into_bytes() } else { sent.2.clone() };
                assert_eq!(body(&one_sent), body(&each_sent), "{said}");
                assert_eq!(in_order(one_sent.clone(), opted_out), in_order(each_sent, opted_out), "{said}");
                compared += 1;
                // The same request again, by the tag it was given.
                let Some((_, tag)) = one_sent.1.iter().find(|(name, _)| name == "etag") else { continue };
                let tag = std::str::from_utf8(tag).unwrap();
                let mut again = headers.to_vec();
                again.push(("if-none-match", tag));
                let (_, one_again) = less(lines_sent(&app, method, path, &again).await);
                again.push(("x-each", "1"));
                let (_, each_again) = less(lines_sent(&app, method, path, &again).await);
                assert_eq!(in_order(one_again, opted_out), in_order(each_again, opted_out), "{said}, asked again with its tag");
                compared += 1;
            }
        }
    }
    // The middleware ran for most answers, so most were compared with each line inserted.
    assert!(marked * 2 > compared && compared > 20_000, "{marked} of {compared} answers had the one more line");
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn buffered_coding_preserves_vary_with_or_without_scope_defaults() {
    let app = lines_app(crate::security::Policy::default(), false).router();
    let values = |sent: &LinesSent, name: &str| {
        sent.1.iter().filter(|(key, _)| key == name).map(|(_, value)| value.clone()).collect::<Vec<_>>()
    };
    // zstd where the build has it (`compress`, not `compress-rust` alone).
    let coding = if cfg!(feature = "compress") { "zstd" } else { "gzip" };
    let coded = [("accept-encoding", coding)];
    let small = lines_sent(&app, "GET", "/closed/text", &coded).await;
    assert!(values(&small, "content-encoding").is_empty());
    assert_eq!(values(&small, "vary"), [b"accept-encoding"]);
    assert_eq!(small.2, b"ok");

    let identity = lines_sent(&app, "GET", "/open/long", &[("origin", "https://partner.example")]).await;
    let compressed = lines_sent(&app, "GET", "/open/long", &coded).await;
    for sent in [&identity, &compressed] {
        assert_eq!(values(sent, "vary"), [b"origin".as_slice(), b"accept-encoding"]);
    }
    assert!(values(&identity, "content-encoding").is_empty());
    assert_eq!(values(&compressed, "content-encoding"), [coding.as_bytes()]);
    assert_eq!(identity.2, b"long ".repeat(400));
    #[cfg(feature = "compress")]
    let decoded = zstd::bulk::decompress(&compressed.2, identity.2.len()).unwrap();
    #[cfg(not(feature = "compress"))]
    let decoded = {
        use std::io::Read;
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&compressed.2[..]).read_to_end(&mut out).unwrap();
        out
    };
    assert_eq!(decoded, identity.2);

    for kind in ["png", "empty-text", "relayed-bare", "no-transform", "ranged", "encoded"] {
        let answer = lines_sent(&app, "GET", &format!("/closed/{kind}"), &coded).await;
        // A part names what its whole varies by, which would be coded (RFC 9110 §15.3.7).
        let vary: &[&[u8]] = if kind == "ranged" { &[b"accept-encoding"] } else { &[] };
        assert_eq!(values(&answer, "vary"), vary, "{kind}");
        if kind == "encoded" {
            assert_eq!(values(&answer, "content-encoding"), [b"gzip"]);
        } else {
            assert!(values(&answer, "content-encoding").is_empty(), "{kind}");
        }
    }
}

/// What [`crate::cache::tag`] makes of an answer: its status, its lines in the order they are
/// sent and its body. `given` is what its scope's lines say of a tag when it was given them in
/// one pass, so `None` has every line of it searched.
async fn tag_sent(res: Response, has: &[http::HeaderValue], given: Option<crate::cache::BesideATag>) -> LinesSent {
    let (parts, body) = crate::cache::tag(res, has, given.as_ref(), crate::stage::Words::NONE, false).await.into_parts();
    (parts.status, lines_of(&parts.headers), body.collect().await.unwrap().to_bytes().to_vec())
}

/// The tag among an answer's lines.
fn tag_of(sent: &LinesSent) -> Option<http::HeaderValue> {
    let (_, tag) = sent.1.iter().find(|(name, _)| name == "etag")?;
    Some(http::HeaderValue::from_bytes(tag).unwrap())
}

/// An answer given its scope's lines in one pass is tagged without a search of its lines
/// ([`crate::cache::tag`]), and is tagged as it would be with one: under each policy, with each
/// scope's lines, which the test makes itself by the calls `Scopes::new` makes them by (the
/// app's, which are also those of Corten's own routes, an area's, an API's and those of an API
/// in the area), every answer [`lines_answer`]
/// makes that the pass takes is the same answer, byte for byte, its `ETag` among its lines,
/// whether its lines are searched or not, and the same as that answer given each line by the
/// stages and searched; so is its `304` to a request that names its tag, and its answer to one
/// that names another. The app tags only a page scope's answers; an API's and its own routes'
/// lines are held to the same here.
#[tokio::test]
async fn an_answer_given_its_scope_s_lines_in_one_pass_is_tagged_as_one_whose_lines_are_searched() {
    use crate::cache::Seen;
    use crate::security::{Applied, NonceSlot, Sources};
    let (mut tagged, mut untagged) = (0, 0);
    for (name, policy, _) in lines_policies() {
        let area = lines_area_policy(Sources::default());
        let applied = Applied::new(policy, &[("/walled", &area)]);
        let (walled, _) = applied.csp_for("/walled/text");
        let scopes = [
            ("the app's pages and Corten's own routes", &*applied.csp, true),
            ("an area", &*walled, true),
            ("an API", &*applied.csp, false),
            ("an API in the area", &*walled, false),
        ];
        for (scope, csp, page) in scopes {
            let lines = applied.lines(csp, page);
            // No scope has a line that leaves an answer untagged or is part of its tag, so each
            // one's answers are tagged without the search. A line that changes that sends them to
            // the search (the test below), which this then says, where only a count would.
            let beside = crate::cache::BesideATag::of(&lines);
            let lines = crate::security::Lines::from(&lines);
            assert!(beside.holds(), "{name}, {scope}");
            for kind in LINES_KINDS {
                for caller in [false, true] {
                    let slot = page.then(|| NonceSlot::new(7, false));
                    // The answer as the pass leaves it, or none when the pass leaves it alone.
                    // Without a default `Cache-Control` the app leaves a caller's answer to the stages.
                    let one = || {
                        let mut res = lines_answer(kind);
                        let skipped = caller && !applied.cache_default();
                        (!skipped && applied.ready(&mut res, &lines, slot.as_ref(), csp, caller, None).is_some()).then_some(res)
                    };
                    // The same answer with each line inserted by the stages.
                    let each = || {
                        let mut res = lines_answer(kind);
                        applied.headers(&mut res, slot.as_ref(), csp, false);
                        if page {
                            applied.document(&mut res, csp, false);
                        }
                        let cache_default = applied.cache_default();
                        let seen = Seen { credentials: false, caller, partial: false, nonce: false, dev: false };
                        crate::cache::settle_drawn(&mut res, seen, "/a/path", false, cache_default);
                        res
                    };
                    let Some(first) = one() else { continue };
                    let said = format!("{name}, {scope}: {kind}, a caller read {caller}");
                    let short = tag_sent(first, &[], Some(beside)).await;
                    assert_eq!(short, tag_sent(one().unwrap(), &[], None).await, "{said}");
                    assert_eq!(short, tag_sent(each(), &[], None).await, "{said}: against the stages'");
                    let Some(tag) = tag_of(&short) else {
                        untagged += 1;
                        continue;
                    };
                    tagged += 1;
                    let other = http::HeaderValue::from_static(r#"W/"0000000000000000", "another""#);
                    for (has, status) in [(tag, StatusCode::NOT_MODIFIED), (other, StatusCode::OK)] {
                        let has = [has];
                        let short = tag_sent(one().unwrap(), &has, Some(beside)).await;
                        assert_eq!(short.0, status, "{said}: asked with {has:?}");
                        assert_eq!(short, tag_sent(one().unwrap(), &has, None).await, "{said}: asked with {has:?}");
                        assert_eq!(short, tag_sent(each(), &has, None).await, "{said}: asked with {has:?}, against the stages'");
                    }
                }
            }
        }
    }
    assert!(tagged > 500 && untagged > 500, "{tagged} answers tagged, {untagged} left without a tag");
}

/// What keeps the tag of an answer given its scope's lines in one pass true to those lines:
/// whether they are beside a tag is read from the lines themselves when the router is built
/// ([`crate::cache::BesideATag::of`], by the two tests `cache::tag` makes of an answer's lines).
/// A scope whose lines came to hold one that leaves an answer untagged (a tag, an encoding or a
/// range of its own, a `Cache-Control` that says `no-store` or `immutable`) or one that is part
/// of a tag (a `corten-` line, a `Content-Type`) says so, and its answers are searched: each is
/// the answer the search gives, where the same answer tagged as a scope's whose lines are beside
/// a tag would be another.
#[tokio::test]
async fn a_scope_line_that_leaves_an_answer_untagged_or_is_part_of_its_tag_has_its_answers_searched() {
    use crate::cache::BesideATag;
    use crate::security::{Applied, NonceSlot, Policy};
    type Change = fn(&mut http::HeaderMap, http::HeaderName, http::HeaderValue);
    let (add, set): (Change, Change) = (
        |lines, name, value| {
            lines.append(name, value);
        },
        |lines, name, value| {
            lines.insert(name, value);
        },
    );
    let applied = Applied::new(Policy::new(), &[]);
    let csp = &*applied.csp;
    let slot = NonceSlot::new(7, false);
    let plain = applied.lines(csp, true);
    let beside = BesideATag::of(&plain);
    assert!(beside.holds());
    // The answer of `kind` as the pass leaves it with `lines`.
    let one = |kind: &str, lines: &http::HeaderMap| {
        let mut res = lines_answer(kind);
        let lines = crate::security::Lines::from(lines);
        assert!(applied.ready(&mut res, &lines, Some(&slot), csp, false, None).is_some(), "{kind}: given its lines in one pass");
        res
    };
    // The scope's lines themselves: all an answer that brought none has.
    let fixed = one("nothing", &plain).headers().clone();
    let cases: [(&str, Change, &'static str, &'static str); 11] = [
        ("a corten- line", add, "corten-notice", "m=Saved"),
        ("another corten- line", add, "corten-build", "7"),
        ("a type", add, "content-type", "text/plain; charset=utf-8"),
        ("a tag", add, "etag", "\"fixed\""),
        ("an encoding", add, "content-encoding", "identity"),
        ("a range", add, "content-range", "bytes 0-1/2"),
        ("a second Cache-Control line that says no-store", add, "cache-control", "no-store"),
        ("a Cache-Control that says no-store", set, "cache-control", "private, no-store"),
        ("a Cache-Control that says it in capitals", set, "cache-control", "no-cache, No-Store"),
        ("a Cache-Control that says immutable", set, "cache-control", "public, max-age=31536000, immutable"),
        ("a second Cache-Control line that says immutable", add, "cache-control", "Immutable"),
    ];
    for (case, change, name, value) in cases {
        let mut lines = fixed.clone();
        change(&mut lines, http::HeaderName::from_static(name), http::HeaderValue::from_static(value));
        let says = BesideATag::of(&lines);
        assert!(!says.holds(), "{case}");
        for kind in ["text", "long", "json", "png", "nothing"] {
            for has in [&[][..], &[http::HeaderValue::from_static("*")][..]] {
                let said = format!("{case}: {kind}, asked with {has:?}");
                let searched = tag_sent(one(kind, &lines), has, None).await;
                assert_eq!(tag_sent(one(kind, &lines), has, Some(says)).await, searched, "{said}");
                // Tagged as an answer whose scope's lines are beside a tag, which these are not,
                // an answer with a type of its own is another: the line decides something.
                if kind != "nothing" {
                    assert_ne!(tag_sent(one(kind, &lines), has, Some(beside)).await, searched, "{said}: not searched");
                }
            }
        }
    }
    // A line that does neither leaves the scope's lines beside a tag.
    let mut more = fixed.clone();
    more.append("x-served-by", http::HeaderValue::from_static("a"));
    more.append("cache-control", http::HeaderValue::from_static("no-transform"));
    more.append("x-served-by", http::HeaderValue::from_static("a"));
    assert!(BesideATag::of(&more).holds());
    let sent = one("nothing", &more);
    assert_eq!(sent.headers().iter().collect::<Vec<_>>(), more.iter().collect::<Vec<_>>());
}

/// The settings a debug build warns about on an app that sends no security headers.
#[cfg(debug_assertions)]
#[test]
fn settings_that_shape_no_header_are_named_when_the_headers_are_off() {
    use crate::security::{Feature, Policy, Referrer};
    let reports = crate::http::Uri::from_static("https://reports.example/csp");
    let shaped = || {
        Policy::new()
            .script_src("https://js.example")
            .style_src("https://css.example")
            .img_src("https://img.example")
            .connect_src("https://api.example")
            .frame_src("https://pay.example")
            .font_src("https://fonts.example")
            .form_action("https://pay.example")
            .frame_ancestors("https://partner.example")
            .allow_style_attributes()
            .trusted_types_policy("sanitizer")
            .allow_feature(Feature::Geolocation)
            .allow_popups()
            .referrer(Referrer::NoReferrer)
            .report_to(&reports)
            .report_only()
    };
    let named = [
        "script_src",
        "style_src",
        "img_src",
        "connect_src",
        "frame_src",
        "font_src",
        "form_action",
        "frame_ancestors",
        "allow_style_attributes",
        "trusted_types_policy",
        "allow_feature",
        "allow_popups",
        "referrer",
        "report_to",
        "report_only",
        "an area's sources (Area::policy)",
    ];
    assert!(shaped().unsent_settings(true).is_empty(), "the headers go out");
    assert_eq!(shaped().without_security_headers().unsent_settings(true), named);
    let opener = Policy::new().allow_cross_origin_opener().without_security_headers();
    assert_eq!(opener.unsent_settings(false), ["allow_cross_origin_opener"]);
    // The settings that stay: HSTS, the hosts, the proxies and the origins a write may come from.
    let kept = Policy::new().hsts().host("shop.example").proxy("10.0.0.0/8").allow_origin("https://admin.example");
    assert!(kept.without_security_headers().unsent_settings(false).is_empty());
}

/// `Policy::without_security_headers` and `without_default_cache_control`: a page, an API's JSON
/// and the API's `404` carry no security line, and the first two no `Cache-Control`; Corten's own
/// `404`, a write the same-origin check refuses and an answer that sets a cookie
/// or draws a form's submit key is still `private, no-cache`; under `hsts` that line stays. The default app keeps every line.
#[tokio::test]
async fn a_policy_without_security_headers_or_default_caching_sends_only_the_answer_s_own_lines() {
    use crate::security::Policy;
    let app = |policy: Policy| {
        let routes = Table::new()
            .route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }))
            .route("/cookie", get(|| async { ([(header::SET_COOKIE, "a=1; Path=/")], "set") }))
            .route("/keyed", get(|| async { crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html() }));
        App::new(Routes::from(routes))
            .policy(policy)
            .api::<ApiRoot>(|api| {
                // JSON without the `json` feature, so the test runs in every build.
                api.route::<ApiRates>(crate::Methods::reads(get(|| async {
                    ([("content-type", "application/json")], r#"{"rate":1}"#)
                })))
            })
            .router()
    };
    const SECURITY: [&str; 7] = [
        "content-security-policy",
        "x-content-type-options",
        "x-frame-options",
        "referrer-policy",
        "cross-origin-opener-policy",
        "permissions-policy",
        "strict-transport-security",
    ];
    let send = |router: crate::Router, uri: &'static str, accept: &'static str| async move {
        let req = Request::get(uri).header("accept", accept).body(Body::empty()).unwrap();
        router.oneshot(req).await.unwrap()
    };
    let bare = app(Policy::new().without_security_headers().without_default_cache_control());
    for (uri, accept) in [("/", "text/html"), ("/api/rates", "application/json"), ("/api/missing", "application/json")] {
        let res = send(bare.clone(), uri, accept).await;
        for name in SECURITY {
            assert!(!res.headers().contains_key(name), "{uri}: {name} in {:?}", res.headers());
        }
        // Corten's own failure (the API's `404`) is never shared, so it stays private.
        let cache = res.headers().get(header::CACHE_CONTROL);
        if uri == "/api/missing" {
            assert_eq!(cache.unwrap(), "private, no-cache", "{uri}");
        } else {
            assert!(cache.is_none(), "{uri}: {:?}", res.headers());
        }
        assert!(res.headers().contains_key(header::CONTENT_TYPE), "{uri}");
    }
    let res = send(bare.clone(), "/cookie", "text/plain").await;
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache", "it sets a cookie");
    // A body that drew a form's submit key is this visitor's alone, though it sets no line.
    let res = send(bare.clone(), "/keyed", "text/plain").await;
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache", "it drew a submit key");
    // A write the same-origin check turns away keeps its own private line.
    let req = Request::post("/api/rates").header("origin", "https://elsewhere.example").body(Body::empty()).unwrap();
    let res = bare.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(res.headers()[header::CACHE_CONTROL].to_str().unwrap().starts_with("private"), "{:?}", res.headers());
    let hsts = app(Policy::new().without_security_headers().hsts());
    let res = send(hsts, "/api/rates", "application/json").await;
    assert!(res.headers().contains_key(header::STRICT_TRANSPORT_SECURITY));
    assert!(!res.headers().contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache", "the default stays without the word");
    let default = app(Policy::new());
    for (uri, accept) in [("/", "text/html"), ("/api/rates", "application/json")] {
        let res = send(default.clone(), uri, accept).await;
        for name in ["content-security-policy", "x-content-type-options", "cross-origin-opener-policy", "cache-control"] {
            assert!(res.headers().contains_key(name), "{uri}: {name}");
        }
    }
}
