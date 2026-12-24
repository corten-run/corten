//! Corten's own HTTP/1.1 connection behind a real TLS library, as an app serves HTTPS: rustls,
//! by tokio-rustls's acceptor, is the step [`crate::serve_wrapped`] runs on each connection, and
//! the client is rustls too, over a socket on the loopback. What each side sends is the
//! library's: its handshake, its records and its `close_notify`. `h1` has the stand-ins, whose
//! errors and stalls a test chooses.

use super::h1::{dateless, several, statuses, Served, BOTH, GET, SOON};
use super::*;
use bytes::Bytes;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_rustls::rustls::{self, pki_types};

type Client = tokio_rustls::client::TlsStream<TcpStream>;

/// A certificate for `localhost` that signs itself, and its P-256 key, which guards nothing. They
/// are files, since making them here would take one more crate. The certificate cannot expire: it
/// is valid from 2000 to 9999-12-31 23:59:59, the date RFC 5280 (section 4.1.2.5) gives a
/// certificate with no end.
const CERTIFICATE: &[u8] = include_bytes!("tls_cert.der");
const KEY: &[u8] = include_bytes!("tls_key.der");

/// rustls's cryptography, by ring. rustls deprecates it for having no post-quantum key exchange, which
/// nothing over a test's own loopback needs, and offers no other way to name ring.
#[expect(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// [`Served`] over TLS: `serve_wrapped`'s own serving, with a stop of the test's.
async fn serve(table: Table, own: bool) -> Served {
    let key = pki_types::PrivateKeyDer::Pkcs8(KEY.into());
    let mut config = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![CERTIFICATE.into()], key)
        .unwrap();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let app = App::new(Routes::from(table)).test_connection(own);
    let server = tokio::spawn(crate::app::run_wrapped(listeners, move |tcp| acceptor.accept(tcp), app, async {
        let _ = stopped.await;
    }));
    Served { addr, stop, server }
}

/// A client whose handshake is done: it trusts [`CERTIFICATE`] alone and checks it for `localhost`,
/// as rustls checks any server's.
async fn connect(server: &Served) -> Client {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CERTIFICATE.into()).unwrap();
    let mut config = rustls::ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tcp = TcpStream::connect(server.addr).await.unwrap();
    let handshake = tokio_rustls::TlsConnector::from(Arc::new(config)).connect("localhost".try_into().unwrap(), tcp);
    let client = tokio::time::timeout(SOON, handshake).await.expect("the handshake ends").expect("the handshake is done");
    let session = client.get_ref().1;
    assert_eq!(session.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_3));
    assert_eq!(session.alpn_protocol(), Some(&b"http/1.1"[..]));
    client
}

/// Sends `bytes` in one write, which rustls makes one record of where they are no more than 16 KiB.
async fn send(client: &mut Client, bytes: &[u8]) {
    client.write_all(bytes).await.unwrap();
    client.flush().await.unwrap();
}

/// Sends a `close_notify` and leaves the socket open, so the server's TLS library alone can tell
/// it of the end.
async fn close_notify(client: &mut Client) {
    client.get_mut().1.send_close_notify();
    client.flush().await.unwrap();
}

/// The rest of what the server sends, after which it must have ended both layers in order: a
/// `close_notify`, without which rustls gives the read an `UnexpectedEof`, then the socket's end,
/// and no reset.
async fn rest(mut client: Client) -> String {
    let mut got = String::new();
    let read = tokio::time::timeout(SOON, client.read_to_string(&mut got)).await.expect("the server ends the connection");
    read.unwrap_or_else(|error| panic!("no close_notify after {got:?}: {error}"));
    let (mut tcp, _) = client.into_inner();
    let read = tokio::time::timeout(SOON, tcp.read(&mut [0; 1])).await.expect("the server closes the socket");
    assert_eq!(read.expect("the socket ends without a reset"), 0);
    got
}

/// The test's side of the one request a route at `/wait` answers.
struct Waiting {
    /// The handler is running.
    entered: oneshot::Receiver<()>,
    /// The connection has read its client's clean end with the handler still waiting; an error
    /// where the handler was dropped first.
    ended: oneshot::Receiver<()>,
    /// Lets the handler answer.
    release: oneshot::Sender<()>,
}

/// `/`, answered at once, and `/wait`, answered when the test says so.
fn waits() -> (Table, Waiting) {
    let (enter, entered) = oneshot::channel();
    let (end, ended) = oneshot::channel();
    let (release, mut released) = oneshot::channel::<()>();
    let once = Arc::new(std::sync::Mutex::new(Some(async move {
        // The server runs on the test's own thread, where the connection counts the clean ends it
        // reads, and reading one polls this again.
        let before = crate::h1::ENDS_SEEN.get();
        enter.send(()).unwrap();
        let mut end = Some(end);
        std::future::poll_fn(|cx| {
            if crate::h1::ENDS_SEEN.get() > before {
                if let Some(end) = end.take() {
                    end.send(()).unwrap();
                }
            }
            std::future::Future::poll(std::pin::Pin::new(&mut released), cx)
        })
        .await
        .unwrap();
        "waited"
    })));
    let wait = move || {
        let once = once.lock().unwrap().take().expect("one request");
        once
    };
    (Table::new().route("/", get(|| async { "hi" })).route("/wait", get(wait)), Waiting { entered, ended, release })
}

const WAIT: &str = "GET /wait HTTP/1.1\r\nhost: localhost\r\n\r\n";

/// A handshake, a request, and a pipelined pair in one record are answered in order, with the
/// bytes hyper's connection answers. The pair's first request has a body longer than the
/// connection reads at once, so the rest of it and the whole request behind it wait in the TLS
/// library, where no event of the socket tells of them. After the answer to a request that asks
/// to close, the server ends TLS with a `close_notify` of its own, and then the socket.
#[tokio::test]
async fn a_request_and_a_pipelined_pair_are_answered_over_tls() {
    const BODY: usize = 12_000;
    let last = "GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    let pair = format!("POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: {BODY}\r\n\r\n{}{GET}", "x".repeat(BODY));
    assert!(BODY > crate::h1::KEPT_READ && pair.len() <= 16 * 1024, "one record, and more than one read");
    let mut answers = Vec::new();
    for own in BOTH {
        let table = Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/read", crate::router::post(|body: Bytes| async move { format!("read {}", body.len()) }));
        let server = serve(table, own).await;
        let mut client = connect(&server).await;
        send(&mut client, GET.as_bytes()).await;
        let one = several(&mut client, 1).await;
        assert!(statuses(&one) == [200] && one.ends_with("\r\n\r\nhi"), "own: {own}: {one}");
        send(&mut client, pair.as_bytes()).await;
        let two = several(&mut client, 2).await;
        assert_eq!(statuses(&two), [200; 2], "own: {own}: {two}");
        assert!(two.contains(&format!("\r\n\r\nread {BODY}HTTP/1.1 ")) && two.ends_with("\r\n\r\nhi"), "own: {own}: {two}");
        send(&mut client, last.as_bytes()).await;
        let closing = rest(client).await;
        assert!(statuses(&closing) == [200] && closing.ends_with("\r\n\r\nhi"), "own: {own}: {closing}");
        assert!(closing.contains("\r\nconnection: close\r\n"), "own: {own}: {closing}");
        answers.push(dateless(&(one + &two + &closing)));
        server.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// A client that ends with a `close_notify` has ended in order: a connection that waits for a
/// request sends nothing more, and one whose handler still runs sends every answer whole. Each
/// then ends TLS with its own `close_notify` and closes the socket, which the client had left open.
#[tokio::test]
async fn a_tls_client_that_sends_close_notify_gets_its_answers_and_a_close_notify() {
    let (table, waiting) = waits();
    let server = serve(table, true).await;
    let mut client = connect(&server).await;
    send(&mut client, GET.as_bytes()).await;
    assert_eq!(statuses(&several(&mut client, 1).await), [200]);
    close_notify(&mut client).await;
    assert_eq!(rest(client).await, "", "a connection that waits for a request");

    let mut client = connect(&server).await;
    send(&mut client, format!("{GET}{WAIT}").as_bytes()).await;
    tokio::time::timeout(SOON, waiting.entered).await.expect("the second handler runs").unwrap();
    close_notify(&mut client).await;
    let ended = tokio::time::timeout(SOON, waiting.ended).await.expect("the connection reads the close_notify");
    ended.expect("the handler goes on behind a clean end");
    waiting.release.send(()).unwrap();
    let got = rest(client).await;
    assert_eq!(statuses(&got), [200; 2], "{got}");
    assert!(got.contains("\r\n\r\nhiHTTP/1.1 ") && got.ends_with("\r\n\r\nwaited"), "{got}");
    server.stop().await;
}

/// A socket that ends with no `close_notify` may have been cut by someone other than the client
/// (RFC 8446, section 6.1), and the TLS library gives the connection an error, not an end. One
/// that waits for a request sends nothing more. One whose handler still runs has sent the answer
/// before it, drops the handler and answers nothing in its place. Each still tells the client of
/// its own end with a `close_notify`, and closes the socket.
#[tokio::test]
async fn a_tls_client_that_leaves_without_close_notify_is_not_answered_further() {
    let (table, waiting) = waits();
    let server = serve(table, true).await;
    let mut client = connect(&server).await;
    send(&mut client, GET.as_bytes()).await;
    assert_eq!(statuses(&several(&mut client, 1).await), [200]);
    client.get_mut().0.shutdown().await.unwrap();
    assert_eq!(rest(client).await, "", "a connection that waits for a request");

    let mut client = connect(&server).await;
    send(&mut client, format!("{GET}{WAIT}").as_bytes()).await;
    let first = several(&mut client, 1).await;
    assert!(statuses(&first) == [200] && first.ends_with("\r\n\r\nhi"), "{first}");
    tokio::time::timeout(SOON, waiting.entered).await.expect("the second handler runs").unwrap();
    client.get_mut().0.shutdown().await.unwrap();
    let ended = tokio::time::timeout(SOON, waiting.ended).await.expect("the connection finds its client gone");
    assert!(ended.is_err() && waiting.release.is_closed(), "the handler is dropped, not told of a clean end");
    assert_eq!(rest(client).await, "", "a connection whose handler runs");
    server.stop().await;
}

/// A server told to stop ends a connection its client keeps open, with no request in progress, as
/// it ends any other: nothing more of HTTP, a `close_notify`, then the socket's end. The same on
/// both connections.
#[tokio::test]
async fn a_server_that_stops_ends_a_kept_tls_connection_with_a_close_notify() {
    for own in BOTH {
        let server = serve(Table::new().route("/", get(|| async { "hi" })), own).await;
        let mut client = connect(&server).await;
        send(&mut client, GET.as_bytes()).await;
        assert_eq!(statuses(&several(&mut client, 1).await), [200], "own: {own}");
        let ((), got) = tokio::join!(server.stop(), rest(client));
        assert_eq!(got, "", "own: {own}");
    }
}
