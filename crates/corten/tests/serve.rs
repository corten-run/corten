//! `corten::serve_on` against real sockets and a real `SIGTERM`, in a process of its own (the
//! shutdown it starts is the process's): a listener type of the app's own, two of them, a live
//! stream that shutdown ends, then both listeners closed, for an app on hyper's HTTP/1.1
//! connection and one on Corten's, each set explicitly, under the same signal.
#![cfg(unix)]

use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use corten::App;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// A listener of the app's own (as a TLS acceptor would be), counting the connections it accepts.
struct Counted(TcpListener, Arc<AtomicUsize>);

impl corten::Listener for Counted {
    type Io = TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (TcpStream, SocketAddr) {
        let accepted = corten::Listener::accept(&mut self.0).await;
        self.1.fetch_add(1, Ordering::SeqCst);
        accepted
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.0.local_addr()
    }
}

#[corten::routes]
mod url {
    #[route("/", get = home)]
    pub struct Home;

    #[route("/live", get = stream)]
    pub struct Live;
}

async fn home() -> &'static str {
    "hi"
}

/// A live stream that would never end by itself.
async fn stream() -> corten::LiveResponse {
    corten::live(futures_util::stream::pending::<String>())
}

async fn get_text(addr: SocketAddr, path: &str) -> TcpStream {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

/// An app served on two listeners of its own type, with hyper's HTTP/1.1 connection or Corten's
/// (`own`), and a live stream open on its second listener once each listener has answered.
struct Served {
    own: bool,
    addrs: Vec<SocketAddr>,
    live: TcpStream,
    server: tokio::task::JoinHandle<std::io::Result<()>>,
}

async fn served(own: bool) -> Served {
    let accepted = Arc::new(AtomicUsize::new(0));
    let mut listeners = Vec::new();
    for _ in 0..2 {
        listeners.push(Counted(TcpListener::bind("127.0.0.1:0").await.unwrap(), accepted.clone()));
    }
    let addrs: Vec<SocketAddr> = listeners.iter().map(|l| l.0.local_addr().unwrap()).collect();
    let server = tokio::spawn(corten::serve_on(listeners, App::new(url::router()).own_http1(own)));

    // Each listener serves the app.
    for addr in &addrs {
        let mut stream = get_text(*addr, "/").await;
        let mut head = [0u8; 15];
        stream.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200 OK", "{addr}, own_http1({own})");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 2, "the app's own listener type accepted them, own_http1({own})");

    // A live stream that would never end by itself.
    let mut live = get_text(addrs[1], "/live").await;
    let mut head = [0u8; 15];
    live.read_exact(&mut head).await.unwrap();
    assert_eq!(&head, b"HTTP/1.1 200 OK", "own_http1({own})");
    Served { own, addrs, live, server }
}

/// On each HTTP/1.1 connection an app can choose, served side by side in this process, so that
/// the one `SIGTERM` the process can take ends both.
#[tokio::test]
async fn shutdown_ends_live_streams_then_every_listener() {
    let mut apps = vec![served(false).await, served(true).await];

    let killed = std::process::Command::new("kill").args(["-TERM", &std::process::id().to_string()]).status().unwrap();
    assert!(killed.success());

    for Served { own, addrs, live, server } in &mut apps {
        let mut rest = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), live.read_to_end(&mut rest))
            .await
            .unwrap_or_else(|_| panic!("shutdown did not end the live stream, own_http1({own})"))
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap_or_else(|_| panic!("serve_on did not return after the live stream ended, own_http1({own})"))
            .unwrap()
            .unwrap();
        for addr in addrs.iter() {
            assert!(TcpStream::connect(addr).await.is_err(), "{addr} still accepts after shutdown, own_http1({own})");
        }
    }
}
