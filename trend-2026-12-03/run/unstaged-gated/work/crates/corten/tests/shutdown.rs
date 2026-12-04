//! `corten::shutdown` against a real server, in a process of its own (the shutdown it begins is
//! the process's): a route asks for it and is answered, then the app's task is told, a live stream
//! ends, a request in progress finishes, and `serve_on` returns.

use std::{net::SocketAddr, time::Duration};

use corten::{
    http::{HeaderMap, StatusCode},
    upgrade::{Switch, Upgrade},
    Abort, App, Signal,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::mpsc,
};

#[corten::routes]
mod url {
    #[route("/stop", post = stop)]
    pub struct Stop;

    #[route("/live", get = stream)]
    pub struct Live;

    #[route("/slow", get = slow)]
    pub struct Slow;

    #[route("/switch", get = switch)]
    pub struct SwitchProtocol;
}

async fn switch(upgrade: Upgrade) -> Switch {
    upgrade.switch(HeaderMap::new(), |mut stream, signal| async move {
        assert_eq!(signal.aborted().await, Abort::Shutdown);
        stream.write_all(b"draining").await.unwrap();
        // The public server must return before the client lets this work finish.
        assert_eq!(stream.read_u8().await.unwrap(), b'x');
        stream.shutdown().await.unwrap();
    })
}

/// What a supervisor calls: the shutdown begins, and this answer is still sent.
async fn stop() -> StatusCode {
    corten::shutdown();
    corten::shutdown();
    StatusCode::ACCEPTED
}

/// A live stream that would never end by itself.
async fn stream() -> corten::LiveResponse {
    corten::live(futures_util::stream::pending::<String>())
}

/// A request still in progress when the shutdown begins.
async fn slow() -> &'static str {
    tokio::time::sleep(Duration::from_millis(500)).await;
    "done"
}

async fn send(addr: SocketAddr, request: &str) -> TcpStream {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

async fn head(stream: &mut TcpStream) -> String {
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).await.unwrap();
    String::from_utf8_lossy(&head).into_owned()
}

#[tokio::test]
async fn the_app_begins_the_shutdown_a_signal_would() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (told, mut heard) = mpsc::unbounded_channel();
    let app = App::new(url::router()).own_http1(false).task("watch", move |signal: Signal| async move {
        let _ = told.send(signal.aborted().await);
    });
    let server = tokio::spawn(corten::serve_on(vec![listener], app));
    let native = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let native_addr = native.local_addr().unwrap();
    let native_server = tokio::spawn(corten::serve_on(vec![native], App::new(url::router()).own_http1(true)));

    let mut switched = Vec::new();
    for addr in [addr, native_addr] {
        let mut stream =
            send(addr, "GET /switch HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: echo\r\n\r\n").await;
        let response = tokio::time::timeout(Duration::from_secs(5), async {
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                bytes.push(stream.read_u8().await.unwrap());
            }
            bytes
        })
        .await
        .unwrap();
        assert!(response.starts_with(b"HTTP/1.1 101 "), "{response:?}");
        switched.push(stream);
    }

    let mut live = send(addr, "GET /live HTTP/1.1\r\nhost: localhost\r\n\r\n").await;
    assert_eq!(head(&mut live).await, "HTTP/1.1 200");
    let mut slow = send(addr, "GET /slow HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut asked = send(addr, "POST /stop HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\n\r\n").await;
    assert_eq!(head(&mut asked).await, "HTTP/1.1 202", "the route that asks is answered");

    let told = tokio::time::timeout(Duration::from_secs(5), heard.recv()).await.expect("the task was not told");
    assert_eq!(told, Some(Abort::Shutdown));
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), live.read_to_end(&mut rest))
        .await
        .expect("the live stream did not end")
        .unwrap();
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(5), slow.read_to_string(&mut answer)).await.expect("the slow request").unwrap();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("done"), "a request in progress finishes: {answer}");
    for server in [server, native_server] {
        tokio::time::timeout(Duration::from_secs(5), server).await.expect("serve_on did not return").unwrap().unwrap();
    }
    assert!(TcpStream::connect(addr).await.is_err(), "the listener is closed");
    assert!(TcpStream::connect(native_addr).await.is_err(), "the native listener is closed");
    for mut stream in switched {
        tokio::time::timeout(Duration::from_secs(5), async {
            let mut notice = [0; 8];
            stream.read_exact(&mut notice).await.unwrap();
            assert_eq!(&notice, b"draining");
            stream.write_all(b"x").await.unwrap();
            assert_eq!(stream.read(&mut notice).await.unwrap(), 0);
        })
        .await
        .expect("switched work is told to stop but does not hold up shutdown");
    }
}
