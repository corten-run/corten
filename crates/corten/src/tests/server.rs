use super::*;

#[cfg(target_os = "linux")]
const PER_CORE_WAIT: Duration = Duration::from_secs(5);

#[cfg(target_os = "linux")]
fn own_tcp_listener_inodes(port: u16) -> std::collections::HashSet<u64> {
    let sockets: std::collections::HashSet<_> = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = std::fs::read_link(entry.path()).ok()?;
            let path = path.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?;
            path.parse::<u64>().ok()
        })
        .collect();
    std::fs::read_to_string("/proc/self/net/tcp")
        .unwrap()
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let local_port = fields.get(1)?.rsplit_once(':')?.1;
            let state = fields.get(3)?;
            let inode = fields.get(9)?.parse().ok()?;
            (u16::from_str_radix(local_port, 16).ok() == Some(port) && *state == "0A" && sockets.contains(&inode))
                .then_some(inode)
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn listener_is_listening(listener: &std::net::TcpListener) -> bool {
    socket2::SockRef::from(listener).is_listener().unwrap()
}

#[cfg(target_os = "linux")]
async fn worker_answer(stream: &mut tokio::net::TcpStream) -> (String, String) {
    tokio::time::timeout(PER_CORE_WAIT, read_answer(stream)).await.expect("worker answered")
}

#[cfg(target_os = "linux")]
fn small_tcp_listener(backlog: i32) -> std::io::Result<tokio::net::TcpListener> {
    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    socket.set_reuse_address(true)?;
    socket.bind(&"127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap().into())?;
    socket.listen(backlog)?;
    socket.set_nonblocking(true)?;
    tokio::net::TcpListener::from_std(socket.into())
}

#[cfg(target_os = "linux")]
fn backlog_probe_supported(probe: usize, name: &str) -> bool {
    let somaxconn = match std::fs::read_to_string("/proc/sys/net/core/somaxconn") {
        Ok(value) => match value.trim().parse::<usize>() {
            Ok(value) => value,
            Err(error) => {
                println!("skipping {name}: invalid somaxconn value: {error}");
                return false;
            }
        },
        Err(error) => {
            println!("skipping {name}: cannot read somaxconn: {error}");
            return false;
        }
    };
    let open_files = match std::fs::read_to_string("/proc/self/limits").ok().and_then(|limits| {
        limits
            .lines()
            .find(|line| line.starts_with("Max open files"))
            .and_then(|line| line.split_whitespace().nth(3))
            .and_then(|limit| limit.parse::<usize>().ok())
    }) {
        Some(value) => value,
        None => {
            println!("skipping {name}: process open-file limit is unavailable");
            return false;
        }
    };
    if open_files < probe + 8 {
        println!("skipping {name}: process open-file limit {open_files} is below the {probe}-connection probe");
        return false;
    }
    if somaxconn < probe {
        println!("skipping {name}: somaxconn {somaxconn} is below the {probe}-connection probe");
        return false;
    }
    true
}

#[cfg(target_os = "linux")]
async fn connect_backlog_probe(addr: std::net::SocketAddr, probe: usize, name: &str) -> Vec<tokio::net::TcpStream> {
    let wait = Duration::from_millis(900);
    let mut clients = Vec::with_capacity(probe);
    for n in 1..=probe {
        clients.push(
            tokio::time::timeout(wait, tokio::net::TcpStream::connect(addr))
                .await
                .unwrap_or_else(|_| panic!("{name}: connection {n}/{probe} was not held by the raised queue"))
                .unwrap_or_else(|error| panic!("{name}: connection {n}/{probe} failed: {error}")),
        );
    }
    clients
}

pub(super) fn on_per_core_worker() -> bool {
    std::thread::current().name().is_some_and(|name| name.starts_with("corten-core-"))
}

#[tokio::test]
async fn public_server_serves_a_plain_service() {
    use crate::http::{Request, Response};
    use std::convert::Infallible;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let service = tower::service_fn(|req: Request| async move {
        assert_eq!(on_per_core_worker(), cfg!(target_os = "linux"));
        assert_eq!(req.uri().path(), "/plain");
        Ok::<_, Infallible>(Response::new("plain".into()))
    });
    let service = tower::util::BoxCloneService::new(service);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(crate::Server::default().per_core().max_connections(1).serve_tcp(vec![listener], service, async {
        let _ = stopped.await;
    }));
    let wait = Duration::from_secs(5);
    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    client.write_all(b"GET /plain HTTP/1.1\r\nHost: app.example.test\r\nConnection: close\r\n\r\n").await.unwrap();
    let (head, body) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
    assert!(!head.contains("cache-control:"), "the transport is not the App");
    assert_eq!(body, "plain");
    assert_eq!(tokio::time::timeout(wait, client.read(&mut [0])).await.unwrap().unwrap(), 0);
    for bad in [
        &b"GET /not-dispatched HTTP/1.1\r\n\r\n"[..],
        b"GET /not-dispatched HTTP/1.1\r\nHost: first.test\r\nHost: second.test\r\n\r\n",
        b"GET /not-dispatched HTTP/1.1\r\nHost: user@second.test\r\n\r\n",
        b"GET * HTTP/1.1\r\nHost: app.example.test\r\n\r\n",
    ] {
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(bad).await.unwrap();
        let (head, _) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with("http/1.1 400 "), "malformed request reached the service: {head}");
        assert!(head.contains("cache-control: private, no-store\r\n"), "{head}");
        assert_eq!(tokio::time::timeout(wait, client.read(&mut [0])).await.unwrap().unwrap(), 0);
    }
    stop.send(()).unwrap();
    tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
}

/// `Server::serve_tcp` owns supplied listeners for shutdown, but must not resize their queue.
/// The first request holds the one connection permit, so the supplied listener remains in the
/// shared path while the test watches for an attempted resize. The old preparation called the
/// resize helper here even though `Server` did not bind this listener.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn public_server_keeps_the_supplied_shared_listener_backlog() {
    use crate::http::{Request, Response};
    use std::convert::Infallible;
    use tokio::io::AsyncWriteExt;

    const BIND_DEPTH: i32 = 1_024;
    let listener = small_tcp_listener(BIND_DEPTH).unwrap();
    let addr = listener.local_addr().unwrap();
    crate::app::test_watch_backlog_raise(&listener);
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let service = tower::service_fn({
        let started = started.clone();
        let release = release.clone();
        move |_request: Request| {
            started.notify_one();
            let release = release.clone();
            async move {
                release.notified().await;
                Ok::<_, Infallible>(Response::new("ok".into()))
            }
        }
    });
    let service = tower::util::BoxCloneService::new(service);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(crate::Server::default().per_core().max_connections(1).serve_tcp(vec![listener], service, async {
        let _ = stopped.await;
    }));
    let mut held = tokio::net::TcpStream::connect(addr).await.unwrap();
    held.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    tokio::time::timeout(PER_CORE_WAIT, started.notified()).await.unwrap();

    assert!(!crate::app::test_backlog_raise_attempted(), "Server::serve_tcp resized a supplied listener");
    stop.send(()).unwrap();
    release.notify_one();
    drop(held);
    server.await.unwrap().unwrap();
    crate::app::test_clear_backlog_raise_watch();
}

/// The wait for shutdown a server is given is polled when it wakes, not at each connection the
/// listener accepts on the same task, and the server still stops as soon as it ends, with an
/// idle connection open.
#[tokio::test]
async fn the_wait_for_shutdown_is_polled_when_it_wakes_not_at_each_accept() {
    use crate::http::{Request, Response};
    use std::{
        convert::Infallible,
        sync::atomic::{AtomicUsize, Ordering::Relaxed},
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, mut stopped) = tokio::sync::oneshot::channel::<()>();
    let polls = Arc::new(AtomicUsize::new(0));
    let counted = polls.clone();
    let wait = std::future::poll_fn(move |cx| {
        counted.fetch_add(1, Relaxed);
        std::future::Future::poll(std::pin::Pin::new(&mut stopped), cx).map(drop)
    });
    let service = tower::service_fn(|_: Request| async { Ok::<_, Infallible>(Response::new("ok".into())) });
    // The server runs on this test's thread, as its runtime has one.
    crate::app::HEARD_POLLS.set(0);
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, wait));
    let limit = Duration::from_secs(5);
    for _ in 0..20 {
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut wire = String::new();
        tokio::time::timeout(limit, client.read_to_string(&mut wire)).await.unwrap().unwrap();
        assert!(wire.starts_with("HTTP/1.1 200 "), "{wire}");
    }
    let before = polls.load(Relaxed);
    assert!((1..=2).contains(&before), "{before} polls of the wait for 20 connections");
    // The accept loop's own wait for shutdown, and the one beside it that runs the app's wait,
    // each polled once, at first.
    assert_eq!(crate::app::HEARD_POLLS.get(), 2, "the waits for shutdown polled through a Hearing");
    // A connection kept open after its answer, idle when shutdown begins.
    let mut idle = tokio::net::TcpStream::connect(addr).await.unwrap();
    idle.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
    let (head, body) = tokio::time::timeout(limit, read_answer(&mut idle)).await.unwrap();
    assert!(head.starts_with("http/1.1 200 "), "{head}");
    assert_eq!(body, "ok");
    stop.send(()).unwrap();
    tokio::time::timeout(limit, server).await.unwrap().unwrap().unwrap();
    assert!(polls.load(Relaxed) > before);
    assert_eq!(tokio::time::timeout(limit, idle.read(&mut [0])).await.unwrap().unwrap(), 0);
}

/// A server polled in one task and then moved to another hears its stop with no connection open:
/// its waits for shutdown left the first task's waker, and are heard anew in the second.
#[tokio::test]
async fn a_server_moved_to_another_task_still_hears_its_stop() {
    use crate::http::{Request, Response};
    use std::convert::Infallible;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let service = tower::service_fn(|_: Request| async { Ok::<_, Infallible>(Response::new("ok".into())) });
    let mut server = Box::pin(crate::Server::default().serve_on(vec![listener], service, async {
        let _ = stopped.await;
    }));
    let pending =
        std::future::poll_fn(|cx| std::task::Poll::Ready(std::future::Future::poll(server.as_mut(), cx).is_pending())).await;
    assert!(pending, "the server serves until it is stopped");
    let server = tokio::spawn(server);
    // Polled in its own task, and idle there, before the stop.
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!server.is_finished());
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("the moved server stopped").unwrap().unwrap();
}

#[tokio::test]
async fn public_server_refuses_connect_without_dispatch() {
    use crate::http::{Request, Response};
    use std::convert::Infallible;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    async fn unexpected(_: Request) -> Result<Response, Infallible> {
        panic!("a refused request must not dispatch");
    }
    let service = tower::service_fn(unexpected);
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, async {
        let _ = stopped.await;
    }));
    for (head, status) in [
        ("CONNECT dest.test:443 HTTP/1.1\r\nHost: localhost\r\n\r\n", 501),
        ("CONNECT dest.test:443 HTTP/1.1\r\n\r\n", 400),
        ("CONNECT dest.test HTTP/1.1\r\nHost: localhost\r\n\r\n", 400),
        ("CONNECT /path HTTP/1.1\r\nHost: localhost\r\n\r\n", 400),
        ("CONNECT http://dest.test:443/path HTTP/1.1\r\nHost: localhost\r\n\r\n", 400),
        ("CONNECT * HTTP/1.1\r\nHost: localhost\r\n\r\n", 400),
        ("CONNECT dest.test:443 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 4\r\n\r\n", 400),
        ("CONNECT dest.test:443 HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n", 400),
    ] {
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(head.as_bytes()).await.unwrap();
        let mut wire = String::new();
        tokio::time::timeout(Duration::from_secs(5), client.read_to_string(&mut wire)).await.unwrap().unwrap();
        assert!(wire.starts_with(&format!("HTTP/1.1 {status} ")), "{head:?}: {wire}");
        assert!(wire.contains("\r\ncache-control: private, no-store\r\n"), "{head:?}: {wire}");
    }
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}

#[tokio::test]
async fn public_server_ignores_upgrade_offers_and_refuses_service_switches() {
    use crate::http::{Request, Response, StatusCode};
    use std::convert::Infallible;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let service = tower::service_fn(|req: Request| async move {
        let answer = if req.uri().path() == "/switch" {
            Response::builder()
                .status(StatusCode::SWITCHING_PROTOCOLS)
                .header("upgrade", "test")
                .body(crate::body::Body::empty())
                .unwrap()
        } else {
            assert!(req.headers().contains_key(http::header::UPGRADE));
            Response::new("ordinary answer".into())
        };
        Ok::<_, Infallible>(answer)
    });
    let wait = Duration::from_secs(5);
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, async {
        let _ = stopped.await;
    }));
    for (version, offer) in [("1.0", "websocket"), ("1.1", "websocket"), ("1.1", "h2c")] {
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client
            .write_all(
                format!("GET /offer HTTP/{version}\r\nHost: localhost\r\nConnection: upgrade\r\nUpgrade: {offer}\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let (head, body) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with(&format!("http/{version} 200 ")), "{head}");
        assert_eq!(body, "ordinary answer");
    }
    for offer in ["", "Connection: upgrade\r\nUpgrade: test\r\n"] {
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(format!("GET /switch HTTP/1.1\r\nHost: localhost\r\n{offer}\r\n").as_bytes()).await.unwrap();
        let (head, body) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with("http/1.1 500 "), "{head}");
        assert!(head.contains("cache-control: private, no-store\r\n"), "{head}");
        assert!(!head.contains("upgrade:"), "{head}");
        assert!(body.is_empty(), "{body}");
        assert_eq!(tokio::time::timeout(wait, client.read(&mut [0])).await.unwrap().unwrap(), 0);
    }
    stop.send(()).unwrap();
    tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
}

#[tokio::test]
async fn public_server_refuses_a_service_switch_after_reading_a_body() {
    use crate::http::{Request, Response, StatusCode};
    use http_body_util::BodyExt;
    use std::convert::Infallible;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let service = tower::service_fn(|req: Request| async move {
        let body = req.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body, &b"body"[..]);
        let answer = Response::builder().status(StatusCode::SWITCHING_PROTOCOLS).header("upgrade", "test");
        Ok::<_, Infallible>(answer.body(crate::body::Body::empty()).unwrap())
    });
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, async {
        stopped.await.unwrap();
    }));
    let wait = Duration::from_secs(5);
    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    client
        .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n")
        .await
        .unwrap();
    let mut interim = [0; b"HTTP/1.1 100 Continue\r\n\r\n".len()];
    tokio::time::timeout(wait, client.read_exact(&mut interim)).await.unwrap().unwrap();
    assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
    client.write_all(b"4\r\nbody\r\n0\r\n\r\n").await.unwrap();
    let (head, body) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
    assert!(head.starts_with("http/1.1 500 "), "{head}");
    assert!(head.contains("cache-control: private, no-store\r\n"), "{head}");
    assert!(!head.contains("upgrade:"), "{head}");
    assert!(body.is_empty(), "{body}");
    assert_eq!(tokio::time::timeout(wait, client.read(&mut [0])).await.unwrap().unwrap(), 0);
    stop.send(()).unwrap();
    tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
}

mod admission {
    use super::*;
    use crate::http::{Request, Response};
    use std::{
        convert::Infallible,
        future::{Future, Ready},
        pin::Pin,
        sync::Mutex,
        task::Poll,
    };
    use tokio::{
        io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
        sync::{mpsc, oneshot, Notify, OwnedSemaphorePermit, Semaphore},
        time::timeout,
    };

    #[derive(Clone)]
    struct Gated {
        before_gate: Option<usize>,
        ready: bool,
        next: Arc<Mutex<oneshot::Receiver<()>>>,
        waiting: Arc<Notify>,
        only_first: Option<Arc<std::sync::atomic::AtomicBool>>,
    }
    impl Gated {
        fn after(calls: usize) -> (oneshot::Sender<()>, Self) {
            let (permit, next) = oneshot::channel();
            (
                permit,
                Self {
                    before_gate: Some(calls),
                    ready: false,
                    next: Arc::new(Mutex::new(next)),
                    waiting: Arc::new(Notify::new()),
                    only_first: None,
                },
            )
        }
    }

    impl tower_service::Service<Request> for Gated {
        type Response = Response;
        type Error = Infallible;
        type Future = Pin<Box<dyn Future<Output = Result<Response, Infallible>> + Send>>;

        fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> Poll<Result<(), Infallible>> {
            if self.only_first.take().is_some_and(|seen| seen.swap(true, std::sync::atomic::Ordering::Relaxed)) {
                self.before_gate = None;
            }
            if self.before_gate == Some(0) {
                self.waiting.notify_one();
                std::task::ready!(Pin::new(&mut *self.next.lock().unwrap()).poll(cx)).unwrap();
                self.before_gate = None;
            }
            self.ready = true;
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, req: Request) -> Self::Future {
            assert!(std::mem::take(&mut self.ready), "dispatch requires its own permit");
            if let Some(left) = &mut self.before_gate {
                *left -= 1;
            }
            Box::pin(async move {
                let body = if req.uri().path() == "/body" {
                    use http_body_util::BodyExt;
                    req.into_body().collect().await.unwrap().to_bytes().into()
                } else {
                    req.uri().path().to_owned().into()
                };
                Ok(Response::new(body))
            })
        }
    }

    struct ObservedPipe {
        io: tokio::io::DuplexStream,
        eof: Option<Arc<Notify>>,
        pause_at_shutdown: bool,
    }

    impl tokio::io::AsyncRead for ObservedPipe {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            let before = buf.filled().len();
            let result = Pin::new(&mut self.io).poll_read(cx, buf);
            if matches!(result, Poll::Ready(Ok(()))) && buf.filled().len() == before {
                if let Some(eof) = &self.eof {
                    eof.notify_one();
                }
            }
            result
        }
    }

    impl tokio::io::AsyncWrite for ObservedPipe {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
            Pin::new(&mut self.io).poll_write(cx, buf)
        }
        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            Pin::new(&mut self.io).poll_flush(cx)
        }
        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            if std::mem::take(&mut self.pause_at_shutdown) {
                // The header clock uses real time; only the closing drain uses Tokio time.
                tokio::time::pause();
            }
            Pin::new(&mut self.io).poll_shutdown(cx)
        }
    }

    struct OnePermit {
        shared: Arc<Semaphore>,
        permit: Option<OwnedSemaphorePermit>,
    }

    impl Clone for OnePermit {
        fn clone(&self) -> Self {
            Self { shared: self.shared.clone(), permit: None }
        }
    }

    impl tower_service::Service<Request> for OnePermit {
        type Response = Response;
        type Error = Infallible;
        type Future = Ready<Result<Response, Infallible>>;

        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> Poll<Result<(), Infallible>> {
            // There is no permit to wait for in a passing run; the only request must get it first.
            if self.permit.is_none() {
                self.permit = self.shared.clone().try_acquire_owned().ok();
            }
            if self.permit.is_some() {
                Poll::Ready(Ok(()))
            } else {
                Poll::Pending
            }
        }

        fn call(&mut self, req: Request) -> Self::Future {
            drop(self.permit.take().expect("one permit gates this call"));
            std::future::ready(Ok(Response::new(req.uri().path().to_owned().into())))
        }
    }

    #[tokio::test]
    async fn public_server_idle_connection_does_not_reserve_the_service() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let accepted = Arc::new(Notify::new());
        let observed = accepted.clone();
        let service = OnePermit { shared: Arc::new(Semaphore::new(1)), permit: None };
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(None).serve_wrapped(
            vec![Piped(pipes)],
            move |io| {
                observed.notify_one();
                std::future::ready(Ok::<_, Infallible>(io))
            },
            service,
            async {
                let _ = stopped.await;
            },
        ));
        let (idle, io) = tokio::io::duplex(512);
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), accepted.notified()).await.unwrap();
        tokio::task::yield_now().await;
        let (mut next, io) = tokio::io::duplex(512);
        next.write_all(b"GET /next HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        assert_eq!(
            timeout(Duration::from_secs(2), read_answer(&mut next)).await.expect("the idle connection held the permit").1,
            "/next"
        );
        drop(idle);
        stop.send(()).unwrap();
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_bad_host_does_not_wait_for_readiness() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, service) = Gated::after(0);
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().serve_on(vec![Piped(pipes)], service, async {
            let _ = stopped.await;
        }));
        let (mut client, io) = tokio::io::duplex(512);
        client.write_all(b"GET / HTTP/1.1\r\nHost: bad/host\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        let (head, _) =
            timeout(Duration::from_secs(2), read_answer(&mut client)).await.expect("transport refusal waited for readiness");
        assert!(head.starts_with("http/1.1 400 "), "{head}");
        stop.send(()).unwrap();
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    }

    fn unavailable((head, body): (String, String)) {
        assert!(head.starts_with("http/1.1 503 "), "{head}");
        assert!(head.contains("cache-control: private, no-store\r\n"), "{head}");
        assert!(body.is_empty(), "{body}");
    }

    #[tokio::test]
    async fn public_server_answers_a_half_closed_request_after_admission() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (permit, service) = Gated::after(0);
        let waiting = service.waiting.clone();
        let eof = Arc::new(Notify::new());
        let observe = eof.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().serve_wrapped(
            vec![Piped(pipes)],
            move |io| {
                std::future::ready(Ok::<_, Infallible>(ObservedPipe { io, eof: Some(observe.clone()), pause_at_shutdown: false }))
            },
            service,
            async {
                let _ = stopped.await;
            },
        ));
        let (mut client, io) = tokio::io::duplex(512);
        client.write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        client.shutdown().await.unwrap();
        timeout(Duration::from_secs(2), eof.notified()).await.unwrap();
        permit.send(()).unwrap();
        assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "/held");
        assert_eq!(timeout(Duration::from_secs(2), client.read(&mut [0])).await.unwrap().unwrap(), 0);
        stop.send(()).unwrap();
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_a_held_body_does_not_desynchronize_the_next_head() {
        use super::super::h1_fuzz::Piped;
        const NEXT: &[u8] = b"GET /next HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        for (framing, body, expect) in [
            ("Content-Length: 4\r\n", &b"body"[..], false),
            ("Transfer-Encoding: chunked\r\n", &b"4\r\nbody\r\n0\r\n\r\n"[..], false),
            ("Content-Length: 4\r\nExpect: 100-continue\r\n", &b"body"[..], true),
        ] {
            let (accept, pipes) = mpsc::unbounded_channel();
            let (permit, service) = Gated::after(0);
            let waiting = service.waiting.clone();
            let (stop, stopped) = oneshot::channel();
            let server = tokio::spawn(crate::Server::default().serve_on(vec![Piped(pipes)], service, async {
                let _ = stopped.await;
            }));
            let (mut client, io) = tokio::io::duplex(512);
            let head = format!("POST /body HTTP/1.1\r\nHost: localhost\r\n{framing}\r\n");
            client.write_all(head.as_bytes()).await.unwrap();
            accept.send(io).unwrap();
            timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
            let upload: Vec<_> = [body, NEXT].concat();
            if expect {
                assert!(std::future::poll_fn(|cx| Poll::Ready(
                    Pin::new(&mut client).poll_read(cx, &mut tokio::io::ReadBuf::new(&mut [0]))
                ))
                .await
                .is_pending());
                permit.send(()).unwrap();
                let mut interim = [0; b"HTTP/1.1 100 Continue\r\n\r\n".len()];
                timeout(Duration::from_secs(2), client.read_exact(&mut interim)).await.unwrap().unwrap();
                assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
                client.write_all(&upload).await.unwrap();
            } else {
                client.write_all(&upload).await.unwrap();
                tokio::task::yield_now().await;
                permit.send(()).unwrap();
            }
            assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "body", "{framing}");
            assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "/next", "{framing}");
            stop.send(()).unwrap();
            timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
        }
    }

    struct ClosingTcp {
        io: tokio::net::TcpStream,
        head_left: usize,
        writes_to_wait: u8,
        shut: bool,
        tail_queued: Arc<Notify>,
        drained: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl AsyncRead for ClosingTcp {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            // Keep the tail in the kernel until write shutdown. A peek proves it is queued
            // and updates Tokio's read readiness without taking a byte from the socket.
            if !self.shut && self.head_left == 0 {
                let mut byte = [0];
                if matches!(self.io.poll_peek(cx, &mut tokio::io::ReadBuf::new(&mut byte)), Poll::Ready(Ok(1))) {
                    self.tail_queued.notify_one();
                }
                return Poll::Pending;
            }
            let before = buf.filled().len();
            let result = Pin::new(&mut self.io).poll_read(cx, buf);
            let count = buf.filled().len() - before;
            if self.shut {
                self.drained.fetch_add(count, std::sync::atomic::Ordering::Relaxed);
            } else {
                self.head_left -= count;
            }
            result
        }
    }

    impl tokio::io::AsyncWrite for ClosingTcp {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
            // Stay pending through the first poll and Watched's immediate retry, so delivery
            // really takes the blocked-write path and looks for a read error.
            if self.writes_to_wait != 0 {
                self.writes_to_wait -= 1;
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            Pin::new(&mut self.io).poll_write(cx, buf)
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            Pin::new(&mut self.io).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            std::task::ready!(Pin::new(&mut self.io).poll_shutdown(cx))?;
            self.shut = true;
            Poll::Ready(Ok(()))
        }
    }

    async fn abandon_with_unread_tcp_input(head: &'static [u8], tail: Vec<u8>, at_stop: bool) {
        use std::sync::atomic::Ordering::Relaxed;
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (_permit, service) = Gated::after(0);
        let waiting = service.waiting.clone();
        let drained = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let read = drained.clone();
        let tail_queued = Arc::new(Notify::new());
        let queued = tail_queued.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(
            crate::Server::default().header_timeout((!at_stop).then_some(Duration::from_millis(240))).serve_wrapped(
                vec![listener],
                move |io| {
                    std::future::ready(Ok::<_, Infallible>(ClosingTcp {
                        io,
                        head_left: head.len(),
                        writes_to_wait: 2,
                        shut: false,
                        tail_queued: queued.clone(),
                        drained: read.clone(),
                    }))
                },
                service,
                async {
                    stopped.await.unwrap();
                },
            ),
        );
        let wait = Duration::from_secs(5);
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(head).await.unwrap();
        timeout(wait, waiting.notified()).await.unwrap();
        client.write_all(&tail).await.unwrap();
        client.shutdown().await.unwrap();
        timeout(wait, tail_queued.notified()).await.expect("the reader saw the unconsumed TCP tail");
        let mut stop = Some(stop);
        if at_stop {
            stop.take().unwrap().send(()).unwrap();
        }
        unavailable(timeout(wait, read_answer(&mut client)).await.expect("the complete 503 arrives"));
        assert_eq!(timeout(wait, client.read(&mut [0])).await.unwrap().unwrap(), 0);
        if let Some(stop) = stop {
            stop.send(()).unwrap();
        }
        timeout(wait, server).await.unwrap().unwrap().unwrap();
        assert_eq!(drained.load(Relaxed), tail.len(), "after the complete 503 the TCP tail is drained");
    }

    #[tokio::test]
    async fn public_server_expiry_flushes_a_blocked_503_then_drains_queued_requests() {
        const HEAD: &[u8] = b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\n";
        abandon_with_unread_tcp_input(HEAD, HEAD.repeat(180), false).await;
    }

    #[tokio::test]
    async fn public_server_expiry_drains_an_unfinished_held_upload() {
        const HEAD: &[u8] = b"POST /body HTTP/1.1\r\nHost: localhost\r\nContent-Length: 16384\r\n\r\n";
        abandon_with_unread_tcp_input(HEAD, vec![b'b'; 8192], false).await;
    }

    #[tokio::test]
    async fn public_server_stop_drains_an_unfinished_held_upload() {
        const HEAD: &[u8] = b"POST /body HTTP/1.1\r\nHost: localhost\r\nContent-Length: 16384\r\n\r\n";
        abandon_with_unread_tcp_input(HEAD, vec![b'b'; 8192], true).await;
    }

    #[tokio::test]
    async fn public_server_answers_503_when_buffered_readiness_times_out() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, service) = Gated::after(0);
        let waiting = service.waiting.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(Duration::from_millis(180)).serve_on(
            vec![Piped(pipes)],
            service,
            async {
                let _ = stopped.await;
            },
        ));
        let (mut client, io) = tokio::io::duplex(512);
        client
            .write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\nGET /buffered HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        unavailable(
            timeout(Duration::from_secs(2), read_answer(&mut client)).await.expect("buffered input hid the header timeout"),
        );
        assert_eq!(timeout(Duration::from_secs(2), client.read(&mut [0])).await.unwrap().unwrap(), 0);
        stop.send(()).unwrap();
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_a_second_head_waits_only_for_the_remaining_idle_time() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, service) = Gated::after(1);
        let waiting = service.waiting.clone();
        let (stop, stopped) = oneshot::channel();
        let idle = Duration::from_millis(600);
        let server = tokio::spawn(crate::Server::default().header_timeout(idle).serve_on(vec![Piped(pipes)], service, async {
            stopped.await.unwrap();
        }));
        let (mut client, io) = tokio::io::duplex(512);
        client.write_all(b"GET /first HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "/first");
        // Spend half the idle interval after the first reply flushes, before sending a new head.
        tokio::time::sleep(idle / 2).await;
        client
            .write_all(b"GET /second HTTP/1.1\r\nHost: localhost\r\n\r\nGET /buffered HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        timeout(idle / 4, waiting.notified()).await.expect("the second head reached admission before expiry");
        unavailable(timeout(idle * 3 / 4, read_answer(&mut client)).await.expect("the second head got a fresh idle timeout"));
        assert_eq!(timeout(Duration::from_secs(2), client.read(&mut [0])).await.unwrap().unwrap(), 0);
        stop.send(()).unwrap();
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_answers_503_for_buffered_readiness_at_stop() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, service) = Gated::after(0);
        let waiting = service.waiting.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(None).shutdown_grace(Duration::from_secs(5)).serve_on(
            vec![Piped(pipes)],
            service,
            async {
                let _ = stopped.await;
            },
        ));
        let (mut client, io) = tokio::io::duplex(512);
        client
            .write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\nGET /buffered HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        stop.send(()).unwrap();
        unavailable(timeout(Duration::from_secs(2), read_answer(&mut client)).await.expect("buffered input hid shutdown"));
        assert_eq!(timeout(Duration::from_secs(2), client.read(&mut [0])).await.unwrap().unwrap(), 0);
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_answers_a_complete_head_ready_when_stop_is_published() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (permit, service) = Gated::after(0);
        let waiting = service.waiting.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(None).serve_on(vec![Piped(pipes)], service, async {
            stopped.await.unwrap();
            // On this current-thread runtime, this poll wakes readiness, then publishes stop
            // before yielding to the connection task.
            permit.send(()).unwrap();
        }));
        let (mut client, io) = tokio::io::duplex(512);
        client.write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        stop.send(()).unwrap();
        let (head, body) = timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with("http/1.1 200 "), "{head}");
        assert_eq!(body, "/held");
        assert_eq!(timeout(Duration::from_secs(2), client.read(&mut [0])).await.unwrap().unwrap(), 0);
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_answers_a_head_arriving_on_the_same_wake_as_stop() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, service) = Gated::after(1);
        let stepped = Arc::new(Notify::new());
        let observed = stepped.clone();
        let (stop, stopped) = oneshot::channel();
        let (client, io) = tokio::io::duplex(512);
        let (mut read, mut write) = tokio::io::split(client);
        let server = tokio::spawn(crate::Server::default().header_timeout(None).serve_wrapped(
            vec![Piped(pipes)],
            move |io| {
                observed.notify_one();
                std::future::ready(Ok::<_, Infallible>(io))
            },
            service,
            async move {
                stopped.await.unwrap();
                // The empty pipe accepts this whole head without yielding before stop is published.
                write.write_all(b"GET /arriving HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
            },
        ));
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), stepped.notified()).await.unwrap();
        stop.send(()).unwrap();
        let (head, body) = timeout(Duration::from_secs(2), read_answer(&mut read)).await.unwrap();
        assert!(head.starts_with("http/1.1 200 "), "{head}");
        assert_eq!(body, "/arriving");
        assert_eq!(timeout(Duration::from_secs(2), read.read(&mut [0])).await.unwrap().unwrap(), 0);
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_a_reset_during_admission_releases_the_connection() {
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (_permit, mut service) = Gated::after(0);
        service.only_first = Some(Arc::default());
        let waiting = service.waiting.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(None).max_connections(1).serve_on(
            vec![listener],
            service,
            async {
                stopped.await.unwrap();
            },
        ));
        let wait = Duration::from_secs(5);
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        timeout(wait, waiting.notified()).await.unwrap();
        socket2::SockRef::from(&client).set_linger(Some(Duration::ZERO)).unwrap();
        drop(client);

        // Unlike a clean FIN, the reset releases this connection's cap without a permit,
        // header timeout, or server stop. The next accepted connection can answer now.
        let mut next = tokio::net::TcpStream::connect(addr).await.unwrap();
        next.write_all(b"GET /next HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        let (head, body) = timeout(wait, read_answer(&mut next)).await.expect("a reset left the first connection held");
        assert!(head.starts_with("http/1.1 200 "), "{head}");
        assert_eq!(body, "/next");
        stop.send(()).unwrap();
        timeout(wait, server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_releases_a_tower_permit_before_the_socket_finishes_draining() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (_permit, mut service) = Gated::after(0);
        service.only_first = Some(Arc::default());
        let waiting = service.waiting.clone();
        let service = tower::limit::ConcurrencyLimit::new(service, 1);
        let mut other = service.clone();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().header_timeout(None).serve_wrapped(
            vec![Piped(pipes)],
            |io| std::future::ready(Ok::<_, Infallible>(ObservedPipe { io, eof: None, pause_at_shutdown: true })),
            service,
            async {
                let _ = stopped.await;
            },
        ));
        let (mut first, io) = tokio::io::duplex(512);
        first
            .write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\nGET /unread HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        stop.send(()).unwrap();
        unavailable(timeout(Duration::from_secs(2), read_answer(&mut first)).await.unwrap());
        assert_eq!(timeout(Duration::from_secs(2), first.read(&mut [0])).await.unwrap().unwrap(), 0);
        // The write side is closed, but unread input and an open client writer leave the
        // socket in its 50 ms closing drain. An independent clone must acquire capacity now.
        timeout(Duration::from_millis(25), std::future::poll_fn(|cx| tower_service::Service::poll_ready(&mut other, cx)))
            .await
            .expect("the closing drain held the Tower permit")
            .unwrap();
        first.write_all(b"still draining").await.expect("the first socket must still be open for reads");
        drop(first);
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_send_timeout_releases_a_stalled_reply() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let called = Arc::new(Notify::new());
        let observed = called.clone();
        let service = tower::service_fn(move |req: Request| {
            let body = if req.uri().path() == "/stalled" {
                observed.notify_one();
                "a".repeat(8192)
            } else {
                "next".to_string()
            };
            std::future::ready(Ok::<_, Infallible>(Response::new(body.into())))
        });
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(
            crate::Server::default().max_connections(1).header_timeout(None).send_timeout(Duration::from_millis(150)).serve_on(
                vec![Piped(pipes)],
                service,
                async {
                    let _ = stopped.await;
                },
            ),
        );
        let (mut blocked, io) = tokio::io::duplex(512);
        blocked.write_all(b"GET /stalled HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), called.notified()).await.unwrap();
        let (mut next, io) = tokio::io::duplex(512);
        next.write_all(b"GET /next HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        assert_eq!(
            timeout(Duration::from_secs(2), read_answer(&mut next)).await.expect("stalled reply held the only connection slot").1,
            "next"
        );
        drop(blocked);
        stop.send(()).unwrap();
        timeout(Duration::from_secs(2), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_returns_an_expired_in_memory_connection_slot() {
        use super::super::h1_fuzz::Piped;
        let (accept, pipes) = mpsc::unbounded_channel();
        let (permit, service) = Gated::after(0);
        let (stop, stopped) = oneshot::channel();
        let server = crate::Server::default().max_connections(1).header_timeout(Duration::from_millis(100));
        let server = tokio::spawn(server.serve_on(vec![Piped(pipes)], service, async {
            let _ = stopped.await;
        }));
        let (mut idle, io) = tokio::io::duplex(512);
        accept.send(io).unwrap();
        let eof = timeout(Duration::from_secs(2), idle.read(&mut [0])).await;
        // Release the fixture's service independently of whether the timeout check succeeded.
        permit.send(()).unwrap();
        assert_eq!(eof.expect("the transport's idle bound does not require a service permit").unwrap(), 0);
        let (mut next, io) = tokio::io::duplex(512);
        next.write_all(b"GET /next HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        let mut answer = String::new();
        timeout(Duration::from_secs(2), next.read_to_string(&mut answer)).await.unwrap().unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 ") && answer.ends_with("/next"), "{answer}");
        stop.send(()).unwrap();
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn public_server_flushes_an_earlier_reply_while_readiness_and_input_wait() {
        use super::super::h1_fuzz::Piped;
        let (permit, service) = Gated::after(1);
        let waiting = service.waiting.clone();
        let (accept, pipes) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::Server::default().serve_on(vec![Piped(pipes)], service, async {
            let _ = stopped.await;
        }));
        let (mut client, io) = tokio::io::duplex(512);
        client.write_all(b"GET /one HTTP/1.1\r\nHost: localhost\r\n\r\nGET /two HTTP/1.1\r\nHost: localhost\r\n\r\nGET /buffered HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        accept.send(io).unwrap();
        timeout(Duration::from_secs(2), waiting.notified()).await.unwrap();
        let first = timeout(Duration::from_secs(2), read_answer(&mut client)).await;
        permit.send(()).unwrap();
        assert_eq!(first.expect("the first reply does not need a second permit").1, "/one");
        assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "/two");
        assert_eq!(timeout(Duration::from_secs(2), read_answer(&mut client)).await.unwrap().1, "/buffered");
        stop.send(()).unwrap();
        timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    }
}

#[tokio::test]
async fn public_server_passes_connection_metadata_to_a_plain_service() {
    use crate::http::{Request, Response};
    use tokio::io::AsyncWriteExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let service = tower::service_fn(|req: Request| async move {
        assert_eq!(on_per_core_worker(), cfg!(target_os = "linux"));
        let info = req.extensions().get::<crate::ConnectionInfo<&str>>().unwrap();
        Ok::<_, std::convert::Infallible>(Response::new(info.0.into()))
    });
    let server = tokio::spawn(crate::Server::default().per_core().serve_wrapped_with(
        vec![listener],
        |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, "worker"))),
        service,
        async {
            let _ = stopped.await;
        },
    ));
    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    client.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
    let wait = Duration::from_secs(5);
    assert_eq!(tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap().1, "worker");
    stop.send(()).unwrap();
    tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
}

/// A listener supplied by an app (also the HTTPS case) uses the per-core pool; a connection
/// never moves, the limit is taken before its handshake, and stopping the app drains all workers.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_serves_one_listener_with_one_limit_and_one_shutdown() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let calls = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let routes = Table::new()
        .route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }))
        .route("/kept", crate::route::get(|| async { Public::new(Duration::from_secs(60), "kept".repeat(300)) }).0);
    let app = App::new(Routes::from(routes)).per_core().max_connections(2);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let handshakes = calls.clone();
    let idle = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let other = idle.local_addr().unwrap();
    let server = tokio::spawn(crate::app::run(
        vec![idle, listener],
        move |io| {
            handshakes.fetch_add(1, Ordering::SeqCst);
            crate::app::plain(io)
        },
        app,
        async {
            let _ = stopped.await;
        },
    ));
    let ask = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let mut held = Vec::new();
    for n in 0..2 {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(ask).await.unwrap();
        let worker = worker_answer(&mut stream).await.1;
        assert!(worker.starts_with("corten-core-"));
        stream.write_all(ask).await.unwrap();
        assert_eq!(worker_answer(&mut stream).await.1, worker);
        stream.write_all(b"GET /kept HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let (headers, body) = worker_answer(&mut stream).await;
        assert_eq!(body, "kept".repeat(300));
        assert_eq!(headers.contains("\r\nage:"), n != 0, "one kept store for the app");
        held.push(stream);
    }
    let mut next = tokio::net::TcpStream::connect(other).await.unwrap();
    next.write_all(ask).await.unwrap();
    let wait = tokio::time::timeout(Duration::from_millis(100), next.read_u8()).await;
    assert!(wait.is_err());
    assert_eq!(calls.load(Ordering::SeqCst), 2, "no handshake past the cap");
    drop(held.pop());
    worker_answer(&mut next).await;
    held.push(next);
    stop.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap().unwrap();
    for mut stream in held {
        assert_eq!(tokio::time::timeout(PER_CORE_WAIT, stream.read(&mut [0])).await.unwrap().unwrap(), 0);
    }
    assert!(tokio::net::TcpStream::connect(addr).await.is_err());
}

/// A worker accepts at most eight ready connections in a row before its connection tasks run,
/// and 64 from a queue of its own.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_yields_during_ready_accepts_without_waiting_for_wrappers() {
    use crate::app::{prepare_supplied, serve_per_core, Connections, WorkerPlan, WorkerPool};
    use std::{
        future::pending,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use tokio::{
        io::{duplex, DuplexStream},
        sync::{mpsc, oneshot},
        time::timeout,
    };

    // More than two turns from a queue of its own, with every wrapping step still pending.
    const ARRIVALS: usize = 130;
    struct ReadyListener {
        accepts: Arc<AtomicUsize>,
        wait: Option<(usize, oneshot::Receiver<()>)>,
    }
    impl crate::Listener for ReadyListener {
        type Io = DuplexStream;
        type Addr = ();

        async fn accept(&mut self) -> (Self::Io, Self::Addr) {
            let accepted = self.accepts.load(Ordering::Relaxed);
            if accepted == ARRIVALS {
                return pending().await;
            }
            if self.wait.as_ref().is_some_and(|(after, _)| *after == accepted) {
                self.wait.take().unwrap().1.await.unwrap();
            }
            self.accepts.fetch_add(1, Ordering::Relaxed);
            (duplex(1).0, ())
        }

        fn local_addr(&self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // The plan `serve_per_core` makes for this listener, or one as if each worker had a queue of
    // its own (Corten opens one only beside a TCP listener).
    fn plan<const OWN: bool>(
        listeners: Vec<ReadyListener>,
        workers: &[tokio::runtime::Handle],
        watch: crate::app::ClosingWatch,
        queues: bool,
    ) -> WorkerPlan<DuplexStream, ()> {
        WorkerPlan { own: OWN, ..prepare_supplied(listeners, workers, watch, queues) }
    }

    async fn observe<const OWN: bool>(wait_after: Option<usize>) -> Vec<usize> {
        let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
        let handles = pool.handles.clone();
        let accepts = Arc::new(AtomicUsize::new(0));
        let (stop, stopped) = oneshot::channel();
        let (resume, waiting) = oneshot::channel();
        let mut resume = Some(resume);
        let (started, mut wrapping) = mpsc::unbounded_channel();
        let server = tokio::spawn(serve_per_core(
            vec![ReadyListener { accepts: accepts.clone(), wait: wait_after.map(|after| (after, waiting)) }],
            move |_| {
                let _ = started.send(accepts.load(Ordering::Relaxed));
                pending::<std::io::Result<(DuplexStream, ())>>()
            },
            App::new(Routes::new()).router(),
            Connections { header_timeout: None, ..Connections::default() },
            async {
                let _ = stopped.await;
            },
            |_| Ok(handles),
            plan::<OWN>,
        ));
        let mut observed = Vec::with_capacity(ARRIVALS);
        for i in 0..ARRIVALS {
            observed
                .push(timeout(PER_CORE_WAIT, wrapping.recv()).await.expect("pending wrappers do not throttle accepts").unwrap());
            if wait_after == Some(i + 1) {
                // The listener and wrappers share the worker. Release the accept after the waiting
                // listener has handed the worker to all the wrappers started before the wait.
                resume.take().unwrap().send(()).unwrap();
            }
        }
        stop.send(()).unwrap();
        timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
        assert_eq!(wrapping.try_recv(), Err(mpsc::error::TryRecvError::Disconnected));
        observed
    }

    for turn in [8, 64] {
        let observed = if turn == 64 { observe::<true>(None).await } else { observe::<false>(None).await };
        assert_eq!(observed[0], turn, "the first wrapper runs after a whole turn of accepts");
        for (i, accepted) in observed.into_iter().enumerate() {
            let bound = turn * (i / turn + 1);
            assert!(accepted <= bound, "wrapper {i} ran after {accepted} ready accepts (bound: {bound})");
        }
    }

    const WAIT_AFTER: usize = 3;
    let observed = observe::<false>(Some(WAIT_AFTER)).await;
    assert_eq!(&observed[..WAIT_AFTER], &[WAIT_AFTER; WAIT_AFTER]);
    assert_eq!(observed[WAIT_AFTER], WAIT_AFTER + 8, "the first batch after a natural wait gets all eight accepts");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_strict_pipelining_flushes_before_the_next_handler() {
    use super::h1::{assert_every_previous_answer_flushed, mark_handler_start, PipelineIo, PipelineWrites};
    use super::h1_fuzz::Piped;
    use crate::app::{prepare_supplied, serve_per_core, Connections, WorkerPool};
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let writes = Arc::new(Mutex::new(PipelineWrites::with_flush_credit(usize::MAX)));
    let starts = Arc::new(Mutex::new(Vec::new()));
    let answer = {
        let (writes, starts) = (writes.clone(), starts.clone());
        move || {
            assert!(on_per_core_worker());
            mark_handler_start(&writes, &starts);
            async { "ok" }
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", get(answer)))).router();
    let connections = Connections { strict_pipelining: true, ..Connections::default() };
    let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
    let handles = pool.handles.clone();
    let (mut client, pipe) = tokio::io::duplex(8 * 1024);
    // Both small requests must already be readable, so a wait for input cannot force a flush.
    client
        .write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    let (connect, accept) = tokio::sync::mpsc::unbounded_channel();
    connect.send(pipe).unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve_per_core(
        vec![Piped(accept)],
        move |pipe| std::future::ready(Ok::<_, std::convert::Infallible>((PipelineIo::wrap(pipe, writes.clone()), ()))),
        router,
        connections,
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        prepare_supplied,
    ));
    let mut wire = String::new();
    tokio::time::timeout(PER_CORE_WAIT, client.read_to_string(&mut wire)).await.unwrap().unwrap();
    stop.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    assert_eq!(wire.matches("HTTP/1.1 200 ").count(), 2);
    assert_every_previous_answer_flushed(&starts.lock().unwrap(), &wire);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_reclaims_workers_after_a_partial_start() {
    use crate::app::WorkerPool;
    let (built, first) = std::sync::mpsc::channel();
    let error = WorkerPool::start(2, move |n| {
        if n == 1 {
            return Err(std::io::Error::other("injected runtime build failure"));
        }
        let runtime = WorkerPool::runtime()?;
        built.send(runtime.handle().clone()).unwrap();
        Ok(runtime)
    })
    .err()
    .expect("startup reports an error instead of panicking");
    assert_eq!(error.to_string(), "injected runtime build failure");
    let first = first.try_recv().expect("one worker built its runtime before the failure");
    let task = tokio::time::timeout(PER_CORE_WAIT, first.spawn(async {})).await.unwrap();
    assert!(task.unwrap_err().is_cancelled(), "the first runtime was shut down");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_serves_on_the_caller_after_a_thread_spawn_failure_and_retries() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, WorkerPool};
    use tokio::io::AsyncWriteExt;

    let slot = Arc::new(std::sync::Mutex::new(None));
    let (built, first) = std::sync::mpsc::channel();
    let caller = tokio::runtime::Handle::current().id().to_string();
    let routes = Table::new().route("/", get(|| async { tokio::runtime::Handle::current().id().to_string() }));
    let router = App::new(Routes::from(routes)).router();
    for fail in [true, false] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let (server_slot, built) = (slot.clone(), built.clone());
        let server = tokio::spawn(serve_per_core(
            vec![listener],
            plain,
            router.clone(),
            Connections::default(),
            async {
                let _ = stopped.await;
            },
            move |clock| {
                assert!(clock.is_some(), "the configured header/send clock exists before workers are attempted");
                WorkerPool::get_or_start(&server_slot, || {
                    if !fail {
                        return WorkerPool::start(1, |_| WorkerPool::runtime());
                    }
                    let mut spawned = 0;
                    WorkerPool::start_with(
                        2,
                        move |_| {
                            let runtime = WorkerPool::runtime()?;
                            built.send(runtime.handle().clone()).unwrap();
                            Ok(runtime)
                        },
                        |thread, run| {
                            spawned += 1;
                            if spawned == 2 {
                                return Err(std::io::ErrorKind::WouldBlock.into());
                            }
                            thread.spawn(run)
                        },
                    )
                })
            },
            prepare_supplied,
        ));
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let answering = worker_answer(&mut client).await.1;
        if fail {
            assert_eq!(answering, caller, "the caller serves after startup fails");
            let first = first.try_recv().expect("one worker started before the spawn failed");
            let task = tokio::time::timeout(PER_CORE_WAIT, first.spawn(async {})).await.unwrap();
            assert!(task.unwrap_err().is_cancelled(), "the first worker was shut down");
        } else {
            assert_ne!(answering, caller);
            let handles = WorkerPool::get_or_start(&slot, || panic!("the successful retry installed the pool")).unwrap();
            assert_eq!(answering, handles[0].id().to_string(), "the later server ran on the retried worker");
        }
        stop.send(()).unwrap();
        tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn per_core_drain_timer_spawn_failure_does_not_signal_expiry() {
    use std::{
        future::Future,
        task::{Context, Waker},
    };

    let timer = std::pin::pin!(crate::app::worker_drain_timeout(std::time::Instant::now(), &[], |_, _| {
        Err(std::io::ErrorKind::WouldBlock.into())
    }));
    assert!(timer.poll(&mut Context::from_waker(Waker::noop())).is_pending());
}

/// With no thread to be had and no clock on the runtime, nothing can time the drain: what it
/// bounds goes on to its own end, neither cut at once nor ended by the timer's panic.
#[cfg(target_os = "linux")]
#[test]
fn a_drain_timer_with_neither_a_thread_nor_a_clock_leaves_the_drain_to_end() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
    runtime.block_on(async {
        let here = [tokio::runtime::Handle::current()];
        let drain = async {
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
        };
        tokio::select! {
            biased;
            () = crate::app::worker_drain_timeout(std::time::Instant::now(), &here, |_, _| {
                Err(std::io::ErrorKind::WouldBlock.into())
            }) => panic!("nothing timed the drain"),
            () = drain => {}
        }
    });
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_drain_timer_falls_back_to_a_worker_that_can_poll() {
    use crate::app::{worker_drain_timeout, WorkerPool};
    use std::time::Instant;

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let (blocked, blocking) = tokio::sync::oneshot::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let blocker = pool.handles[0].spawn(async move {
        blocked.send(()).unwrap();
        let _ = released.recv_timeout(2 * PER_CORE_WAIT);
    });
    tokio::time::timeout(PER_CORE_WAIT, blocking).await.unwrap().unwrap();
    let workers = pool.handles.clone();
    let (cancel, cancelled) = tokio::sync::oneshot::channel::<()>();
    let mut clockless = tokio::task::spawn_blocking(move || {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
            let deadline = Instant::now() + Duration::from_millis(50);
            let timer = worker_drain_timeout(deadline, &workers, |_, _| Err(std::io::ErrorKind::WouldBlock.into()));
            tokio::select! {
                () = timer => assert!(Instant::now() >= deadline, "failed thread creation did not shorten the drain"),
                _ = cancelled => panic!("the second worker's timer did not wake the clockless caller"),
            }
        });
    });
    let result = tokio::time::timeout(PER_CORE_WAIT, &mut clockless).await;
    drop(cancel);
    if result.is_err() {
        let _ = clockless.await;
    }
    result.expect("the second worker enforces the outer deadline").unwrap();
    release.send(()).expect("the first worker is still blocked");
    blocker.await.unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_expires_partial_heads_on_both_workers_and_a_request_deadline() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, WorkerPool};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let handles = pool.handles.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Connections { header_timeout: Some(Duration::from_millis(200)), ..Connections::default() };
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let (accept, mut accepted) = tokio::sync::mpsc::unbounded_channel();
    let server = tokio::spawn(async move {
        let routes = Table::new().route("/wait", get(std::future::pending::<&'static str>));
        let router = App::new(Routes::from(routes)).deadline(Duration::from_millis(100)).router();
        serve_per_core(
            vec![listener],
            move |io| {
                accept.send(tokio::runtime::Handle::current().id()).unwrap();
                plain(io)
            },
            router,
            connections,
            async {
                let _ = stopped.await;
            },
            |_| Ok(handles),
            // One queue for both workers, so while one is blocked the other takes every connection.
            |listeners, workers, watch, _| prepare_supplied(listeners, workers, watch, false),
        )
        .await;
    });
    let expire = async |accepted: &mut tokio::sync::mpsc::UnboundedReceiver<_>| {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n").await.unwrap();
        let worker = tokio::time::timeout(PER_CORE_WAIT, accepted.recv()).await.unwrap().unwrap();
        assert_eq!(tokio::time::timeout(PER_CORE_WAIT, stream.read(&mut [0])).await.unwrap().unwrap(), 0);
        worker
    };
    let first = expire(&mut accepted).await;
    let (blocked, blocking) = tokio::sync::oneshot::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let worker = pool.handles.iter().find(|worker| worker.id() == first).unwrap();
    let blocker = worker.spawn(async move {
        blocked.send(()).unwrap();
        let _ = released.recv_timeout(2 * PER_CORE_WAIT);
    });
    tokio::time::timeout(PER_CORE_WAIT, blocking).await.unwrap().unwrap();
    let second = expire(&mut accepted).await;
    assert_ne!(first, second, "the other worker accepts from the same TCP socket");
    assert!(pool.handles.iter().any(|worker| worker.id() == second));

    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET /wait HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let deadline_worker = tokio::time::timeout(PER_CORE_WAIT, accepted.recv()).await.unwrap().unwrap();
    assert_eq!(deadline_worker, second);
    let mut answer = String::new();
    tokio::time::timeout(PER_CORE_WAIT, stream.read_to_string(&mut answer)).await.unwrap().unwrap();
    assert!(answer.starts_with("HTTP/1.1 503"), "the deadline fired on that worker: {answer}");
    release.send(()).unwrap();
    blocker.await.unwrap();
    stop.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_drains_a_request_in_flight_at_shutdown() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        sync::Notify,
    };
    let (started, mut running) = tokio::sync::mpsc::unbounded_channel();
    let release = Arc::new(Notify::new());
    let routes = Table::new().route(
        "/",
        get({
            let (started, release) = (started.clone(), release.clone());
            move || {
                let (started, release) = (started.clone(), release.clone());
                async move {
                    let _ = started.send(tokio::task::id());
                    release.notified().await;
                    "finished"
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let app = App::new(Routes::from(routes)).per_core();
    let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let busy = tokio::time::timeout(PER_CORE_WAIT, running.recv()).await.unwrap().unwrap();
    // The listener stopping does not tell us when this connection has seen the notice.
    let (began, draining) = tokio::sync::oneshot::channel();
    crate::app::DRAIN_WAITERS.lock().unwrap().push((busy, began));
    stop.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, async {
        while tokio::net::TcpStream::connect(addr).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the listener stops before the in-flight request finishes");
    tokio::time::timeout(PER_CORE_WAIT, draining).await.expect("the busy connection sees shutdown").unwrap();
    assert!(!server.is_finished());
    release.notify_one();
    let mut answer = String::new();
    tokio::time::timeout(PER_CORE_WAIT, stream.read_to_string(&mut answer)).await.unwrap().unwrap();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("finished"), "{answer}");
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap().unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_shutdown_is_bounded_when_another_server_blocks_the_worker() {
    use crate::app::{plain, prepare_owned_tcp, serve_per_core, Connections, Drain, WorkerPool};
    use tokio::io::AsyncWriteExt;
    #[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
    let logs = Lines(Arc::default());
    let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
    let grace = Duration::from_millis(50);
    let connections = Connections { drain: Drain { grace, most: grace, each: false }, ..Connections::default() };
    let serve = async |routes: Table, clockless| {
        let handles = pool.handles.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let listener = listener.into_std().unwrap();
        let probe = listener.try_clone().unwrap();
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let run = async move {
            serve_per_core(
                vec![listener],
                plain,
                App::new(Routes::from(routes)).router(),
                connections,
                async {
                    let _ = stopped.await;
                },
                |_| Ok(handles),
                prepare_owned_tcp,
            )
            .await;
        };
        let server = if clockless {
            #[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
            let logs = logs.clone();
            tokio::task::spawn_blocking(move || {
                #[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
                let _logging = log_to(&logs);
                tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap().block_on(run)
            })
        } else {
            tokio::spawn(run)
        };
        (addr, probe, stop, server)
    };
    // Only the workers have a Tokio time driver, and the only worker will be blocked.
    let (idle, idle_probe, stop_idle, idle_server) = serve(Table::new().route("/", get(|| async { "ready" })), true).await;
    let ask = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let mut stream = tokio::net::TcpStream::connect(idle).await.unwrap();
    stream.write_all(ask).await.unwrap();
    assert_eq!(worker_answer(&mut stream).await.1, "ready");
    drop(stream);

    let started = Arc::new(tokio::sync::Notify::new());
    let (release, released) = std::sync::mpsc::channel::<()>();
    let routes = Table::new().route(
        "/",
        get({
            let started = started.clone();
            let released = Arc::new(std::sync::Mutex::new(released));
            move || {
                let (started, released) = (started.clone(), released.clone());
                async move {
                    started.notify_one();
                    let _ = released.lock().unwrap().recv_timeout(2 * PER_CORE_WAIT);
                    "unblocked"
                }
            }
        }),
    );
    let (busy, _busy_probe, stop_busy, busy_server) = serve(routes, false).await;
    let mut busy = tokio::net::TcpStream::connect(busy).await.unwrap();
    busy.write_all(ask).await.unwrap();
    tokio::time::timeout(PER_CORE_WAIT, started.notified()).await.unwrap();
    let began = std::time::Instant::now();
    stop_idle.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, idle_server)
        .await
        .expect("the idle server does not wait for the blocked worker")
        .unwrap();
    assert!(began.elapsed() >= grace, "the idle server gave the worker its grace");
    #[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
    {
        let logs = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
        assert!(logs.contains("the connection close count may be incomplete"), "{logs}");
    }
    assert!(!listener_is_listening(&idle_probe), "even its duplicate TCP socket stopped listening");
    release.send(()).expect("the worker was still blocked when the idle server returned");
    assert_eq!(worker_answer(&mut busy).await.1, "unblocked");
    stop_busy.send(()).unwrap();
    tokio::time::timeout(PER_CORE_WAIT, busy_server).await.unwrap().unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_public_serve_stops_its_own_socket_before_a_blocked_worker_returns() {
    use std::{io, net::SocketAddr, process::Stdio};
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpStream,
        process::Command,
    };

    // HOST, PORT and the public shutdown signal are process-wide; keep them out of other tests.
    const CHILD: &str = "CORTEN_TEST_PUBLIC_SERVE_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let test = concat!(module_path!(), "::per_core_public_serve_stops_its_own_socket_before_a_blocked_worker_returns");
        let (_, test) = test.split_once("::").unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", test, "--nocapture"])
            .env_clear()
            .envs([(CHILD, "1"), ("HOST", "127.0.0.1"), ("PORT", "0")])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut stderr = child.stderr.take().unwrap();
        let mut out = String::new();
        let mut err = Vec::new();
        let interact = async {
            let mut connected = false;
            while let Some(line) = stdout.next_line().await? {
                out.push_str(&line);
                out.push('\n');
                if let Some((_, addr)) = line.split_once("corten: listening on http://") {
                    let addr: SocketAddr = addr.parse().map_err(io::Error::other)?;
                    let mut client = TcpStream::connect(addr).await?;
                    let request = format!("GET /{} HTTP/1.1\r\nhost: localhost\r\n\r\n", addr.port());
                    client.write_all(request.as_bytes()).await?;
                    connected = true;
                }
            }
            Ok::<_, io::Error>(connected)
        };
        let exchange = tokio::time::timeout(3 * PER_CORE_WAIT, async {
            tokio::try_join!(interact, stderr.read_to_end(&mut err), child.wait())
        })
        .await;
        if !matches!(&exchange, Ok(Ok((true, _, status))) if status.success() && out.contains("1 passed")) {
            // Kill also waits to reap the child, and is a no-op if wait already finished.
            child.kill().await.expect("could not kill and reap the public server child");
            panic!("public server exchange failed: {exchange:?}\n{out}{}", String::from_utf8_lossy(&err));
        }
        return;
    }

    let (entered, mut handler) = tokio::sync::mpsc::unbounded_channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let released = Arc::new(std::sync::Mutex::new(released));
    let routes = Table::new().route(
        "/{port}",
        get(move |req: Req| {
            let (entered, released) = (entered.clone(), released.clone());
            async move {
                assert!(std::thread::current().name().unwrap().starts_with("corten-core-"));
                let port: u16 = req.path()[1..].parse().unwrap();
                entered.send(port).unwrap();
                released.lock().unwrap().recv_timeout(2 * PER_CORE_WAIT).unwrap();
                "unblocked"
            }
        }),
    );
    let app = App::new(Routes::from(routes)).per_core().deadline(None).shutdown_grace(Duration::from_millis(50));
    let server = tokio::spawn(crate::serve(app));
    let port = tokio::time::timeout(PER_CORE_WAIT, handler.recv()).await.unwrap().unwrap();
    let inodes = own_tcp_listener_inodes(port);
    assert!(!inodes.is_empty(), "the public server did not expose its own listening socket");
    crate::shutdown();
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap().unwrap();
    assert!(own_tcp_listener_inodes(port).is_disjoint(&inodes), "the public server's own socket still listens");
    release.send(()).expect("the worker had not returned when the socket stopped listening");
}

#[cfg(all(target_os = "linux", any(feature = "log", feature = "agent", not(debug_assertions))))]
#[tokio::test]
async fn per_core_does_not_log_an_accept_error_from_stopping_its_socket() {
    use crate::app::{prepare_owned_tcp, prepare_owned_tcp_with, stop_worker_sockets, Closing, Connections, Stop};

    for fallback in [false, true] {
        for (notify, cancel) in [(false, false), (true, false), (false, true)] {
            let logs = Lines(Arc::default());
            let _logging = log_to(&logs);
            let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let (stop, stopped) = crate::app::Stop::channel(crate::task::Serves::NONE);
            let workers = [tokio::runtime::Handle::current()];
            let mut plan = if fallback {
                prepare_owned_tcp_with(vec![socket], &workers, stopped, |_, _| None)
            } else {
                prepare_owned_tcp(vec![socket], &workers, stopped, true)
            };
            // Poll after closing the socket, as if the worker had just checked for shutdown.
            if notify {
                Stop::begin(&stop, Closing { began: tokio::time::Instant::now(), drain: Connections::default().drain });
            }
            if cancel {
                drop(stop);
            }
            assert_eq!(plan.watch.borrow().is_begun(), notify);
            assert_eq!(plan.watch.has_changed().is_err(), cancel);
            stop_worker_sockets(&plan.owned);
            let error = tokio::time::timeout(PER_CORE_WAIT, plan.owned[0].accept()).await.unwrap().unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
            let accepted = crate::Listener::accept(&mut plan.listeners[0]);
            assert!(tokio::time::timeout(Duration::from_millis(100), accepted).await.is_err());
            let logs = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
            assert_eq!(logs.contains("accepting a connection failed"), !notify && !cancel, "{logs}");
        }
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_owned_tcp_duplication_failure_keeps_serving_on_shared_accepts() {
    check_per_core_stops_owned_sockets(true, false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_dropping_the_server_stops_its_sockets_while_the_worker_is_blocked() {
    for fallback in [false, true] {
        check_per_core_stops_owned_sockets(fallback, true).await;
    }
}

#[cfg(target_os = "linux")]
async fn check_per_core_stops_owned_sockets(fallback: bool, abort: bool) {
    use crate::app::{
        bind, plain, prepare_owned_tcp, prepare_owned_tcp_with, serve_per_core, Connections, Drain, WorkerListener, WorkerPool,
    };
    use tokio::{io::AsyncWriteExt, net::TcpStream, sync::oneshot, time::timeout};

    // A loopback address of each case's own: another test's `127.0.0.1:0` may be given a port the
    // moment it is free, and the ports freed below are bound again (#3529).
    let host = format!("127.0.{}.{}", 1 + u8::from(fallback), 1 + u8::from(abort));
    let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
    let mut listeners = bind(Some(&host), 0).await.unwrap();
    listeners.extend(bind(Some(&host), 0).await.unwrap());
    let mut probes = Vec::with_capacity(listeners.len());
    let listeners = listeners
        .into_iter()
        .map(|listener| {
            let listener = listener.into_std().unwrap();
            let address = listener.local_addr().unwrap();
            probes.push((address, listener.try_clone().unwrap()));
            tokio::net::TcpListener::from_std(listener).unwrap()
        })
        .collect::<Vec<_>>();
    let addresses: Vec<_> = probes.iter().map(|(address, _)| *address).collect();
    let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
    let grace = Duration::from_millis(50);
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles.clone();
    let server = tokio::spawn(serve_per_core(
        listeners,
        plain,
        App::new(Routes::from(routes)).router(),
        Connections { drain: Drain { grace, most: grace, each: false }, ..Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        if fallback {
            |listeners, workers, watch, _| {
                let plan = prepare_owned_tcp_with(listeners, workers, watch, |_, _| None);
                assert!(matches!(plan.listeners.as_slice(), [WorkerListener::Shared(_)]));
                plan
            }
        } else {
            |listeners, workers, watch, queues| {
                let plan = prepare_owned_tcp(listeners, workers, watch, queues);
                assert!(matches!(plan.listeners.as_slice(), [WorkerListener::Local(_)]));
                plan
            }
        },
    ));
    for &address in &addresses {
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(address)).await.unwrap().unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let (headers, body) = worker_answer(&mut client).await;
        assert!(headers.starts_with("http/1.1 200"), "{headers}");
        assert_eq!(body, "corten-core-0");
    }

    // The worker cannot drop its listener while blocked, even after the caller returns.
    let (entered, blocked) = oneshot::channel();
    let (release, released) = std::sync::mpsc::channel();
    let blocker = pool.handles[0].spawn(async move {
        entered.send(()).unwrap();
        let _ = released.recv_timeout(4 * PER_CORE_WAIT);
    });
    timeout(PER_CORE_WAIT, blocked).await.unwrap().unwrap();
    if abort {
        server.abort();
        assert!(timeout(PER_CORE_WAIT, server).await.unwrap().unwrap_err().is_cancelled());
    } else {
        stop.send(()).unwrap();
        timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    }
    for (address, probe) in probes {
        timeout(PER_CORE_WAIT, async {
            assert!(!listener_is_listening(&probe), "the owned socket still listens");
            bind(Some(&host), address.port()).await.expect("can rebind while the worker is blocked");
        })
        .await
        .expect("the owned socket stopped listening before the worker was released");
    }
    release.send(()).expect("the worker was still blocked when both sockets stopped listening");
    timeout(PER_CORE_WAIT, blocker).await.unwrap().unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_leaves_an_independently_held_listener_copy_usable() {
    for abort in [false, true] {
        check_per_core_leaves_supervisor_socket_usable(abort).await;
    }
}

#[cfg(target_os = "linux")]
async fn check_per_core_leaves_supervisor_socket_usable(abort: bool) {
    use tokio::{
        io::AsyncWriteExt,
        net::{TcpListener, TcpStream},
    };
    let supervisor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let addr = supervisor.local_addr().unwrap();
    let supplied = TcpListener::from_std(supervisor.try_clone().unwrap()).unwrap();
    let supervisor = TcpListener::from_std(supervisor).unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
    let app = App::new(Routes::from(routes)).per_core();
    // Each accept loop holds the wrapper. Once its last copy drops, no worker can take the probe.
    let (wrappers, alive) = tokio::sync::watch::channel(());
    let wrap = move |io| {
        let _ = &alive;
        crate::app::plain(io)
    };
    let server = tokio::spawn(crate::app::run(vec![supplied], wrap, app, async {
        let _ = stopped.await;
    }));
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    assert!(worker_answer(&mut client).await.1.starts_with("corten-core-"));
    if abort {
        server.abort();
        assert!(tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap_err().is_cancelled());
    } else {
        stop.send(()).unwrap();
        tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap().unwrap();
    }
    tokio::time::timeout(PER_CORE_WAIT, async {
        wrappers.closed().await;
        let next = TcpStream::connect(addr).await.expect("the listening socket still accepts connections");
        let (_, peer) = supervisor.accept().await.unwrap();
        assert_eq!(peer, next.local_addr().unwrap());
    })
    .await
    .expect("the workers leave the listening socket usable by the supervisor");
}

/// With [`App::per_core_sockets`] each worker accepts from a queue of its own: the first from the
/// socket `serve` opened, the other from one Corten opened beside it with `SO_REUSEPORT`, and
/// the system gives connections to both. Once the server stops, neither listens (#2835).
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_gives_each_worker_a_listening_socket_of_its_own() {
    use crate::app::{bind, plain, prepare_owned_tcp, serve_per_core, Connections, Drain, WorkerPool};
    use std::io::ErrorKind;
    use tokio::{io::AsyncWriteExt, net::TcpStream, sync::oneshot, time::timeout};

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let listeners = bind(Some("127.0.0.1"), 0).await.unwrap();
    let address = listeners[0].local_addr().unwrap();
    let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
    let grace = Duration::from_millis(50);
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles.clone();
    let server = tokio::spawn(serve_per_core(
        listeners,
        plain,
        App::new(Routes::from(routes)).router(),
        Connections { drain: Drain { grace, most: grace, each: false }, sockets: Some(true), ..Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        |listeners, workers, watch, queues| {
            assert!(queues, "no connection limit");
            let plan = prepare_owned_tcp(listeners, workers, watch, queues);
            assert_eq!(plan.siblings.len(), 1, "one socket of its own for the second worker");
            plan
        },
    ));
    // Each connection comes from a port of its own, which the system hashes to one of the two
    // queues: 64 all reaching one worker would be a chance of one in 2^63.
    let mut workers = std::collections::BTreeSet::new();
    for _ in 0..64 {
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(address)).await.unwrap().unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let (headers, body) = worker_answer(&mut client).await;
        assert!(headers.starts_with("http/1.1 200"), "{headers}");
        workers.insert(body);
        if workers.len() == 2 {
            break;
        }
    }
    assert_eq!(workers.into_iter().collect::<Vec<_>>(), ["corten-core-0", "corten-core-1"]);
    // `SO_REUSEPORT` admits only a socket that sets it too: a second copy of the app is refused.
    let refused = bind(Some("127.0.0.1"), address.port()).await.expect_err("a second server took the address");
    assert_eq!(refused.kind(), ErrorKind::AddrInUse);
    let inodes = own_tcp_listener_inodes(address.port());
    assert_eq!(inodes.len(), 2, "one listening socket for each worker");
    stop.send(()).unwrap();
    timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    assert!(own_tcp_listener_inodes(address.port()).is_disjoint(&inodes), "a worker socket still listens");
}

/// On a listener the app supplies, [`App::per_core_sockets`] gives the second worker a socket of
/// its own, and both take connections. That socket is Corten's to stop: once the server stops,
/// every new connection reaches the app's own copy, which a supervisor may go on accepting from.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_stops_its_own_sockets_beside_a_supplied_listener() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, Drain, WorkerPool};
    use tokio::{
        io::AsyncWriteExt,
        net::{TcpListener, TcpStream},
        sync::oneshot,
        time::timeout,
    };

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let supervisor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let addr = supervisor.local_addr().unwrap();
    let supplied = TcpListener::from_std(supervisor.try_clone().unwrap()).unwrap();
    let supervisor = TcpListener::from_std(supervisor).unwrap();
    let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
    let grace = Duration::from_millis(50);
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles.clone();
    let server = tokio::spawn(serve_per_core(
        vec![supplied],
        plain,
        App::new(Routes::from(routes)).router(),
        Connections { drain: Drain { grace, most: grace, each: false }, sockets: Some(true), ..Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        |listeners, workers, watch, queues| {
            assert!(queues, "asked for and no connection limit");
            let plan = prepare_supplied(listeners, workers, watch, queues);
            assert_eq!(plan.siblings.len(), 1, "one socket of its own for the second worker");
            plan
        },
    ));
    let mut workers = std::collections::BTreeSet::new();
    for _ in 0..64 {
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        workers.insert(worker_answer(&mut client).await.1);
        if workers.len() == 2 {
            break;
        }
    }
    assert_eq!(workers.into_iter().collect::<Vec<_>>(), ["corten-core-0", "corten-core-1"]);
    stop.send(()).unwrap();
    timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    for _ in 0..16 {
        let next = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().expect("the supplied socket still listens");
        let (_, peer) = timeout(PER_CORE_WAIT, supervisor.accept()).await.expect("the supervisor's copy takes it").unwrap();
        assert_eq!(peer, next.local_addr().unwrap());
    }
}

/// Workers share one queue unless the app asks for sockets of their own, and under a connection
/// limit even then: a worker takes its permit before it accepts.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_shares_one_queue_unless_asked_and_under_a_connection_limit() {
    use crate::app::{bind, plain, prepare_owned_tcp_for_serve, serve_per_core, Connections, Drain, WorkerListener, WorkerPool};
    use tokio::{io::AsyncWriteExt, net::TcpStream, sync::oneshot, time::timeout};

    let grace = Duration::from_millis(50);
    let drain = Drain { grace, most: grace, each: false };
    for connections in [
        Connections { drain, ..Connections::default() },
        Connections { drain, sockets: Some(true), max: Some(8), ..Connections::default() },
    ] {
        let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
        let listeners = bind(Some("127.0.0.1"), 0).await.unwrap();
        let address = listeners[0].local_addr().unwrap();
        let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
        let (stop, stopped) = oneshot::channel();
        let handles = pool.handles.clone();
        let server = tokio::spawn(serve_per_core(
            listeners,
            plain,
            App::new(Routes::from(routes)).router(),
            connections,
            async {
                let _ = stopped.await;
            },
            |_| Ok(handles),
            |listeners, workers, watch, queues| {
                assert!(!queues, "one queue");
                let plan = prepare_owned_tcp_for_serve(listeners, workers, watch, queues);
                assert!(plan.siblings.is_empty(), "no socket beside the listener");
                assert!(plan.listeners.iter().all(|listener| matches!(listener, WorkerListener::Local(_))));
                plan
            },
        ));
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(address)).await.unwrap().unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        assert!(worker_answer(&mut client).await.1.starts_with("corten-core-"));
        stop.send(()).unwrap();
        timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    }
}

/// Without [`App::per_core_sockets`], connections still waiting in a supplied listener's queue
/// when the server stops stay there for a supervisor's copy: none is reset. A connection limit of
/// one, held by a request in progress, keeps the workers from accepting them until the stop is
/// stored, and the place it frees then takes none of them, though no worker's wait has been woken:
/// the channel wakes its waits one after another, every open connection's among them.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_leaves_connections_queued_at_shutdown_to_the_supervisor() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, Drain, WorkerPool};
    use std::{
        future::Future,
        sync::{mpsc, Mutex},
        task::{Context, Wake, Waker},
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::{oneshot, Notify},
        time::timeout,
    };

    /// The first time it is woken, keeps the stop from going on to the waits after its own.
    struct Hold(Mutex<Option<(oneshot::Sender<()>, mpsc::Receiver<()>)>>);
    impl Wake for Hold {
        fn wake(self: Arc<Self>) {
            if let Some((stored, go_on)) = self.0.lock().unwrap().take() {
                let _ = stored.send(());
                let _ = go_on.recv_timeout(2 * PER_CORE_WAIT);
            }
        }
    }
    static HOLD: Mutex<Option<Waker>> = Mutex::new(None);
    // Two workers, and a thread of its own for the server, which the hold blocks. Made before the
    // hold's channel, so a failure drops that first and joins no blocked thread.
    let pool = WorkerPool::start(3, |_| WorkerPool::runtime()).unwrap();
    let (stored, is_stored) = oneshot::channel();
    let (go_on, waiting) = mpsc::channel();
    *HOLD.lock().unwrap() = Some(Arc::new(Hold(Mutex::new(Some((stored, waiting))))).into());

    let supervisor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    supervisor.set_nonblocking(true).unwrap();
    let addr = supervisor.local_addr().unwrap();
    let supplied = TcpListener::from_std(supervisor.try_clone().unwrap()).unwrap();
    let supervisor = TcpListener::from_std(supervisor).unwrap();
    let (started, began) = tokio::sync::mpsc::unbounded_channel();
    let release = Arc::new(Notify::new());
    let routes = Table::new().route(
        "/hold",
        get({
            let release = release.clone();
            move || {
                let (started, release) = (started.clone(), release.clone());
                async move {
                    let _ = started.send(());
                    release.notified().await;
                    "drained"
                }
            }
        }),
    );
    let mut began = began;
    let grace = Duration::from_secs(5);
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles[..2].into();
    let server = pool.handles[2].spawn(serve_per_core(
        vec![supplied],
        plain,
        App::new(Routes::from(routes)).router(),
        Connections { drain: Drain { grace, most: grace, each: false }, max: Some(1), ..Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        |listeners, workers, watch, queues| {
            // Ahead of the workers' waits. The channel keeps waits in eight lists, each in one at
            // random, and wakes list after list: with this many the first one woken is held.
            let hold = HOLD.lock().unwrap().take().unwrap();
            for _ in 0..256 {
                let mut watch = watch.clone();
                let mut wait = Box::pin(async move { _ = watch.changed().await });
                assert!(wait.as_mut().poll(&mut Context::from_waker(&hold)).is_pending());
                std::mem::forget(wait); // dropped, it would leave its list
            }
            let plan = prepare_supplied(listeners, workers, watch, queues);
            assert!(plan.siblings.is_empty());
            plan
        },
    ));
    let mut held = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
    held.write_all(b"GET /hold HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    timeout(PER_CORE_WAIT, began.recv()).await.unwrap().unwrap();
    // The system finishes their handshakes and queues them; no worker can accept them.
    let mut queued = Vec::new();
    for _ in 0..4 {
        queued.push(timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap());
    }
    stop.send(()).unwrap();
    timeout(PER_CORE_WAIT, is_stored).await.expect("the stop is stored").unwrap();
    release.notify_one();
    let mut answer = String::new();
    timeout(PER_CORE_WAIT, held.read_to_string(&mut answer)).await.unwrap().unwrap();
    assert!(answer.ends_with("drained"), "{answer}");
    // Time for a worker to take the place, and a connection with it.
    tokio::time::sleep(Duration::from_millis(50)).await;
    go_on.send(()).unwrap();
    timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    let mut peers = std::collections::BTreeSet::new();
    for _ in 0..queued.len() {
        let (mut taken, peer) = timeout(PER_CORE_WAIT, supervisor.accept()).await.expect("still queued").unwrap();
        taken.write_all(b"x").await.unwrap();
        peers.insert(peer);
    }
    let expected: std::collections::BTreeSet<_> = queued.iter().map(|client| client.local_addr().unwrap()).collect();
    assert_eq!(peers, expected);
    for client in &mut queued {
        let mut byte = [0; 1];
        timeout(PER_CORE_WAIT, client.read_exact(&mut byte)).await.unwrap().expect("not reset");
        assert_eq!(&byte, b"x");
    }
}

/// [`App::per_core`] gives workers sockets of their own from 32 of them, unless the app chose,
/// and never under a connection limit.
#[test]
fn per_core_chooses_sockets_of_their_own_by_worker_count_unless_set() {
    use crate::app::{own_sockets, OWN_SOCKETS_FROM};
    assert_eq!(OWN_SOCKETS_FROM, 32);
    assert!(!own_sockets(None, 31, false));
    assert!(own_sockets(None, 32, false));
    assert!(own_sockets(None, 64, false));
    assert!(!own_sockets(Some(false), 64, false), "the app chose one socket");
    assert!(own_sockets(Some(true), 2, false), "the app chose sockets of their own");
    assert!(!own_sockets(Some(true), 64, true), "a connection limit");
    assert!(!own_sockets(None, 64, true), "a connection limit");
}

/// A listener's bind-time queue is sized by the workers that drain it
/// (`docs/design/034-listen-backlog.md`).
#[test]
fn a_listeners_bind_queue_is_sized_by_the_workers_that_drain_it() {
    use crate::app::backlog;
    assert_eq!(backlog(0), 1_024, "at least one worker");
    assert_eq!(backlog(1), 1_024);
    assert_eq!(backlog(4), 4_096);
    assert_eq!(backlog(31), 31_744);
    let own = if cfg!(target_os = "linux") { 1_024 } else { 32 * 1_024 };
    assert_eq!(backlog(32), own, "from 32, on Linux, each per-core worker's socket is its own");
    assert_eq!(backlog(usize::MAX), if cfg!(target_os = "linux") { 1_024 } else { u32::MAX });
}

#[tokio::test(flavor = "current_thread")]
async fn the_runtime_worker_count_matches_a_current_thread_runtime() {
    assert_eq!(crate::app::runtime_workers(), 1);
}

/// A framework-owned listener really holds the raised queue, not only the policy value. The
/// listener starts with a deliberately small queue, then a four-worker raise must hold a burst
/// that would overflow that bind-time depth without accepting anything first.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_framework_listener_raises_its_shared_queue() {
    const BIND_DEPTH: i32 = 8;
    const WORKERS: usize = 4;
    const PROBE: usize = 32;
    let somaxconn = match std::fs::read_to_string("/proc/sys/net/core/somaxconn") {
        Ok(value) => match value.trim().parse::<usize>() {
            Ok(value) => value,
            Err(error) => {
                println!("skipping raised backlog probe: invalid somaxconn value: {error}");
                return;
            }
        },
        Err(error) => {
            println!("skipping raised backlog probe: cannot read somaxconn: {error}");
            return;
        }
    };
    let open_files = match std::fs::read_to_string("/proc/self/limits").ok().and_then(|limits| {
        limits
            .lines()
            .find(|line| line.starts_with("Max open files"))
            .and_then(|line| line.split_whitespace().nth(3))
            .and_then(|limit| limit.parse::<usize>().ok())
    }) {
        Some(value) => value,
        None => {
            println!("skipping raised backlog probe: process open-file limit is unavailable");
            return;
        }
    };
    if open_files < PROBE + 8 {
        println!("skipping raised backlog probe: process open-file limit {open_files} is below the {PROBE}-connection probe");
        return;
    }
    if somaxconn < PROBE {
        println!("skipping raised backlog probe: somaxconn {somaxconn} is below the {PROBE}-connection probe");
        return;
    }
    let listener = match (|| -> std::io::Result<_> {
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
        socket.set_reuse_address(true)?;
        socket.bind(&"127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap().into())?;
        socket.listen(BIND_DEPTH)?;
        socket.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(socket.into())
    })() {
        Ok(listener) => listener,
        Err(error) => {
            println!("skipping raised backlog probe: cannot create the small listener: {error}");
            return;
        }
    };
    let listeners = [listener];
    let raised = crate::app::shared_backlog(WORKERS);
    crate::app::raise_shared_backlog(&listeners, WORKERS, BIND_DEPTH as u32).unwrap();
    let addr = listeners[0].local_addr().unwrap();
    println!("raised backlog probe: bind={BIND_DEPTH}, workers={WORKERS}, requested={raised}, connections={PROBE}");
    let wait = Duration::from_millis(900);
    let mut clients = Vec::with_capacity(PROBE);
    for n in 1..=PROBE {
        clients.push(
            tokio::time::timeout(wait, tokio::net::TcpStream::connect(addr))
                .await
                .unwrap_or_else(|_| panic!("{addr}: connection {n}/{PROBE} was not held by the raised queue"))
                .unwrap_or_else(|error| panic!("{addr}: connection {n}/{PROBE} failed: {error}")),
        );
    }
    for n in 1..=PROBE {
        tokio::time::timeout(wait, listeners[0].accept())
            .await
            .unwrap_or_else(|_| panic!("{addr}: queued connection {n}/{PROBE} was not accepted"))
            .unwrap();
    }
    println!("raised backlog probe: held and accepted {PROBE} connections without overflow");
}

#[cfg(not(target_os = "linux"))]
#[test]
fn a_framework_listener_raises_its_shared_queue() {
    println!("skipping raised backlog probe: Linux listen backlog resizing is unavailable");
}

/// Serving raises the process's soft open-file limit to its hard one, whichever function serves the
/// `App` and for a `Server` too. Limits that are equal already stay as they are, with no warning.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn serving_raises_the_soft_open_file_limit() {
    use rustix::process::{getrlimit, Resource};

    // The limit is the process's: each way to serve gets a child of its own, started with a low one.
    const CHILD: &str = "CORTEN_TEST_OPEN_FILES_CHILD";
    let Ok(way) = std::env::var(CHILD) else {
        if getrlimit(Resource::Nofile).maximum.is_some_and(|hard| hard < 1024) {
            println!("skipping the open-file test: the hard limit is below 1,024");
            return;
        }
        for (way, limits, after) in [
            ("serve", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
            ("per_core", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
            ("serve_on", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
            ("serve_wrapped", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
            ("serve_wrapped_with", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
            ("serve_on", "ulimit -Sn 256 && ulimit -Hn 256", 256),
            ("server", "ulimit -Sn 256 && ulimit -Hn 1024", 1024),
        ] {
            let child = tokio::process::Command::new("sh")
                .args(["-c", &format!("{limits} && exec \"$0\" \"$@\"")])
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", "tests::server::serving_raises_the_soft_open_file_limit", "--nocapture"])
                .envs([(CHILD, way), ("HOST", "127.0.0.1"), ("PORT", "0")])
                .kill_on_drop(true)
                .output();
            let output = tokio::time::timeout(Duration::from_secs(15), child).await.expect("the child settled").unwrap();
            let out = String::from_utf8_lossy(&output.stdout);
            let shown = format!("{way} after {limits}: {out}{}", String::from_utf8_lossy(&output.stderr));
            assert!(output.status.success() && out.contains("1 passed"), "{shown}");
            assert!(out.contains(&format!("open files: 256 then {after}\n")), "{shown}");
            assert!(!out.contains("could not raise the soft limit"), "{shown}");
        }
        return;
    };

    let before = getrlimit(Resource::Nofile);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let app = App::new(Routes::from(Table::new()));
    let server = match way.as_str() {
        "serve" => tokio::spawn(crate::serve(app)),
        "per_core" => tokio::spawn(crate::serve(app.per_core())),
        "serve_on" => tokio::spawn(crate::serve_on(vec![listener], app)),
        "serve_wrapped" => tokio::spawn(crate::serve_wrapped(vec![listener], |tcp| async { Ok::<_, std::io::Error>(tcp) }, app)),
        "serve_wrapped_with" => {
            tokio::spawn(crate::serve_wrapped_with(vec![listener], |tcp| async { Ok::<_, std::io::Error>((tcp, ())) }, app))
        }
        "server" => {
            let service = tower::service_fn(|_: Request<Body>| async {
                Ok::<_, std::convert::Infallible>(crate::http::Response::new("ok".into()))
            });
            tokio::spawn(crate::Server::default().serve_on(vec![listener], service, crate::shutdown_signal()))
        }
        _ => unreachable!("{way}"),
    };
    let raised = async {
        while getrlimit(Resource::Nofile).current != before.maximum {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), raised).await;
    crate::shutdown();
    server.await.unwrap().unwrap();
    println!("open files: {} then {}", before.current.unwrap(), getrlimit(Resource::Nofile).current.unwrap());
}

/// A refused raise is one warning that names both limits. The hard limit asked for is past what Linux
/// gives any process, root included, so the shared test process keeps its own. Its soft one is not
/// compared: a test beside this one may raise it by serving.
#[cfg(all(target_os = "linux", any(feature = "log", feature = "agent", not(debug_assertions))))]
#[test]
fn a_refused_open_file_limit_is_one_warning() {
    use rustix::process::{getrlimit, Resource, Rlimit};
    let hard = getrlimit(Resource::Nofile).maximum;
    let lines = Lines(Arc::default());
    let logging = log_to(&lines);
    crate::app::raise_open_files(Rlimit { current: Some(256), maximum: Some(1 << 40) });
    drop(logging);
    assert_eq!(getrlimit(Resource::Nofile).maximum, hard);
    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("WARN") && text.contains("soft=256") && text.contains("hard=1099511627776"), "{text}");
}

/// The post-bind tail used by [`crate::serve`] raises both the default shared listener and the
/// shared listener behind [`App::max_connections`] before serving requests.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn serve_raises_the_shared_listener_before_default_and_limited_serving() {
    const BIND_DEPTH: i32 = 8;

    let listener = small_tcp_listener(BIND_DEPTH).unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(crate::app::serve_after_bind(
        vec![listener],
        App::new(Routes::from(Table::new().route("/", get(|| async { "ok" })))).shutdown_grace(Duration::from_millis(50)),
        async {
            let _ = stopped.await;
        },
        BIND_DEPTH as u32,
    ));
    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio::io::AsyncWriteExt::write_all(&mut client, b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    assert!(read_answer(&mut client).await.1.ends_with("ok"));
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    const PROBE: usize = 32;
    if !backlog_probe_supported(PROBE, "serve max_connections backlog") {
        return;
    }
    let listener = small_tcp_listener(BIND_DEPTH).unwrap();
    let addr = listener.local_addr().unwrap();
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let routes = Table::new().route(
        "/",
        get({
            let started = started.clone();
            let release = release.clone();
            move || {
                let (started, release) = (started.clone(), release.clone());
                async move {
                    started.notify_one();
                    release.notified().await;
                    "ok"
                }
            }
        }),
    );
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(crate::app::serve_after_bind(
        vec![listener],
        App::new(Routes::from(routes)).header_timeout(None).max_connections(1).shutdown_grace(Duration::from_millis(50)),
        async {
            let _ = stopped.await;
        },
        BIND_DEPTH as u32,
    ));
    let mut held = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio::io::AsyncWriteExt::write_all(&mut held, b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    tokio::time::timeout(PER_CORE_WAIT, started.notified()).await.unwrap();
    let queued = connect_backlog_probe(addr, PROBE, "serve max_connections backlog").await;
    stop.send(()).unwrap();
    release.notify_one();
    drop(held);
    drop(queued);
    server.await.unwrap().unwrap();
}

/// The owned-listener preparation raises the original socket when duplication chooses the
/// shared-accept fallback, rather than only selecting shared [`WorkerListener`] values.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_owned_tcp_shared_preparation_raises_the_listener() {
    const BIND_DEPTH: i32 = 8;
    const PROBE: usize = 32;
    if !backlog_probe_supported(PROBE, "per-core shared preparation backlog") {
        return;
    }
    let listener = small_tcp_listener(BIND_DEPTH).unwrap();
    let workers = vec![tokio::runtime::Handle::current(); crate::app::cores().min(31).saturating_add(1)];
    let (_, stopped) = crate::app::Stop::channel(crate::task::Serves::NONE);
    let mut plan = crate::app::prepare_owned_tcp_for_serve(vec![listener], &workers, stopped, false);
    assert!(!plan.own);
    assert!(plan.siblings.is_empty());
    let addr = plan.owned[0].local_addr().unwrap();
    let clients = connect_backlog_probe(addr, PROBE, "per-core shared preparation backlog").await;
    for _ in 0..PROBE {
        tokio::time::timeout(PER_CORE_WAIT, crate::Listener::accept(&mut plan.listeners[0]))
            .await
            .expect("the raised queue accepted a connection");
    }
    drop(clients);
}

/// A per-core worker-start failure uses the same shared-listener raise before its caller-runtime
/// fallback begins accepting.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_fallback_raises_the_shared_listener() {
    const BIND_DEPTH: i32 = 8;
    const PROBE: usize = 32;
    if !backlog_probe_supported(PROBE, "per-core fallback backlog") {
        return;
    }
    let listener = small_tcp_listener(BIND_DEPTH).unwrap();
    let addr = listener.local_addr().unwrap();
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let routes = Table::new().route(
        "/",
        get({
            let started = started.clone();
            let release = release.clone();
            move || {
                let (started, release) = (started.clone(), release.clone());
                async move {
                    started.notify_one();
                    release.notified().await;
                    "ok"
                }
            }
        }),
    );
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let drain = crate::app::Drain { grace: Duration::from_millis(50), most: Duration::from_millis(50), each: false };
    let server = tokio::spawn(crate::app::serve_per_core_with_fallback(
        vec![listener],
        crate::app::plain,
        App::new(Routes::from(routes)).router(),
        crate::app::Connections { drain, max: Some(1), ..crate::app::Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Err(std::io::Error::other("test worker-start failure")),
        crate::app::prepare_owned_tcp,
        |listeners, workers| crate::app::raise_shared_backlog_after_per_core_fallback(listeners, workers, BIND_DEPTH as u32),
    ));
    let mut held = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio::io::AsyncWriteExt::write_all(&mut held, b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    tokio::time::timeout(PER_CORE_WAIT, started.notified()).await.unwrap();
    let queued = connect_backlog_probe(addr, PROBE, "per-core fallback backlog").await;
    stop.send(()).unwrap();
    release.notify_one();
    drop(held);
    drop(queued);
    server.await.unwrap();
}

/// `serve_per_core` makes that choice by its number of workers: 31 share the listener, 32 each
/// get a socket of their own, and both serve. The workers are one runtime given 31 or 32 times,
/// so the test does not start 63 threads beside the others.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_gives_32_workers_sockets_of_their_own_and_31_one() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, Drain, WorkerPool};
    use tokio::{io::AsyncWriteExt, net::TcpStream, sync::oneshot, time::timeout};

    let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
    for count in [31, 32] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap().to_owned() }));
        let grace = Duration::from_millis(50);
        let (stop, stopped) = oneshot::channel();
        let handles: Arc<[_]> = vec![pool.handles[0].clone(); count].into();
        let server = tokio::spawn(serve_per_core(
            vec![listener],
            plain,
            App::new(Routes::from(routes)).router(),
            Connections { drain: Drain { grace, most: grace, each: false }, ..Connections::default() },
            async {
                let _ = stopped.await;
            },
            |_| Ok(handles),
            |listeners, workers, watch, queues| {
                let own = workers.len() >= 32;
                assert_eq!(queues, own, "{} workers", workers.len());
                let plan = prepare_supplied(listeners, workers, watch, queues);
                assert_eq!((plan.own, plan.siblings.len()), (own, if own { workers.len() - 1 } else { 0 }));
                plan
            },
        ));
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        assert!(worker_answer(&mut client).await.1.starts_with("corten-core-"));
        stop.send(()).unwrap();
        timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
    }
}

/// With sockets of their own, the connections waiting in a worker's socket when the server stops
/// are taken and answered, not reset by its closing; those waiting in a supplied listener stay
/// there for a supervisor. Both workers are blocked, so every new connection waits in a queue.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_answer_the_connections_waiting_in_them_at_shutdown() {
    check_waiting_connections_answered::<true>(false).await;
}

/// On the sockets `serve` opened, the first worker's queue is one of them: it is emptied too, and
/// every waiting connection is answered.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_answer_the_connections_waiting_in_serves_own_socket_at_shutdown() {
    check_waiting_connections_answered::<false>(false).await;
    check_waiting_connections_answered::<false>(true).await;
}

/// The same with a step that, as a TLS handshake does, answers the client and waits for its reply
/// before the request: each taken connection has its step, then its request is read and answered.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_give_waiting_connections_their_handshake_at_shutdown() {
    check_waiting_connections_answered::<true>(true).await;
}

/// A connection taken at shutdown that sends nothing does not hold up the others taken with it:
/// each of those is answered at once with `Connection: close` and closed; the silent one closes
/// at the shutdown's grace, and shutdown ends then, not at the drain's longest bound.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_close_a_silent_taken_connection_at_the_grace() {
    check_silent_taken_connection(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n", false).await;
}

/// The same with two requests written together on each connection that asks: the first is
/// answered with `Connection: close`, and its client reads the answer rather than a reset.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_answer_a_pipelined_taken_connection_before_closing_it() {
    check_silent_taken_connection(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET / HTTP/1.1\r\nhost: localhost\r\n\r\n", false)
        .await;
}

/// The same with one more taken connection whose next request reaches the server while its first
/// is answered, after the connection's last read, so its runtime has not heard of it when the
/// connection closes: the close looks at the socket itself, reads past what is there and closes
/// cleanly, and the client, reading a while later, has its answer and no reset.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_answer_a_taken_connection_whose_next_request_comes_as_it_closes() {
    check_silent_taken_connection(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n", true).await;
}

/// With `behind`, a client whose request's handler writes the client's next request into its
/// socket (as `a_closing_tcp_probe_sees_queued_bytes_before_tokio_is_notified` does in `h1`).
#[cfg(target_os = "linux")]
async fn check_silent_taken_connection(request: &'static [u8], behind: bool) {
    use crate::app::{bind, plain, prepare_owned_tcp, serve_per_core, Connections, Drain, WorkerPool};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        sync::oneshot,
        time::timeout,
    };

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let listeners = bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (started, mut began) = tokio::sync::mpsc::unbounded_channel();
    let released = Arc::new(AtomicBool::new(false));
    let next: Arc<std::sync::Mutex<Option<std::net::TcpStream>>> = Arc::default();
    let write_next = {
        let next = next.clone();
        move || {
            let next = next.lock().unwrap().take();
            async move {
                // In the handler's first poll, after the connection's read of this request.
                if let Some(mut client) = next {
                    std::io::Write::write_all(&mut client, b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").unwrap();
                }
                "answered"
            }
        }
    };
    let routes = Table::new().route("/", get(|| async { "answered" })).route("/next", get(write_next)).route(
        "/block",
        get({
            let released = released.clone();
            move || {
                let (started, released) = (started.clone(), released.clone());
                async move {
                    let _ = started.send(std::thread::current().name().unwrap().to_owned());
                    while !released.load(Ordering::Acquire) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    "released"
                }
            }
        }),
    );
    let (grace, most) = (Duration::from_secs(2), Duration::from_secs(10));
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles.clone();
    let server = tokio::spawn(serve_per_core(
        listeners,
        plain,
        App::new(Routes::from(routes)).router(),
        Connections {
            drain: Drain { grace, most, each: false },
            sockets: Some(true),
            header_timeout: None,
            ..Connections::default()
        },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        prepare_owned_tcp,
    ));
    async fn ask(mut client: TcpStream, request: &'static [u8]) -> (String, Instant) {
        client.write_all(request).await.unwrap();
        let mut got = String::new();
        client.read_to_string(&mut got).await.expect("not reset");
        (got, Instant::now())
    }
    let mut blockers = Vec::new();
    let mut blocked = std::collections::BTreeSet::new();
    while blocked.len() < 2 {
        assert!(blockers.len() < 64, "both workers took a blocking request");
        let client = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
        blockers.push(tokio::spawn(ask(client, b"GET /block HTTP/1.1\r\nhost: localhost\r\n\r\n")));
        if let Ok(worker) = timeout(Duration::from_millis(200), began.recv()).await {
            blocked.insert(worker.unwrap());
        }
    }
    // Waiting in the two queues: one that sends nothing, and eight that ask.
    let mut silent = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
    let mut asking = Vec::new();
    for _ in 0..8 {
        let client = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
        asking.push(tokio::spawn(ask(client, request)));
    }
    let mut asks_next = None;
    if behind {
        let client = std::net::TcpStream::connect(addr).unwrap();
        *next.lock().unwrap() = Some(client.try_clone().unwrap());
        client.set_nonblocking(true).unwrap();
        let mut client = TcpStream::from_std(client).unwrap();
        client.write_all(b"GET /next HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        asks_next = Some(client);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let stopping = Instant::now();
    stop.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    released.store(true, Ordering::Release);
    if let Some(mut client) = asks_next {
        // Long enough for a reset to arrive before the client reads.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut got = String::new();
        timeout(PER_CORE_WAIT, client.read_to_string(&mut got)).await.unwrap().expect("not reset");
        assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("answered") && got.matches("HTTP/1.1").count() == 1, "{got:?}");
        assert!(got.to_ascii_lowercase().contains("\r\nconnection: close\r\n"), "{got:?}");
        assert!(next.lock().unwrap().is_none(), "the handler wrote the next request");
        // A reset that comes after the server's FIN lets the reads end as cleanly, but leaves its
        // error on the socket (`EPIPE` on Linux, which has had the FIN).
        let error = client.take_error().unwrap();
        assert!(error.is_none(), "reset: {error:?}");
    }
    for client in asking {
        let (got, at) = timeout(PER_CORE_WAIT, client).await.unwrap().unwrap();
        assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("answered") && got.matches("HTTP/1.1").count() == 1, "{got:?}");
        assert!(got.to_ascii_lowercase().contains("\r\nconnection: close\r\n"), "{got:?}");
        assert!(at - stopping < grace / 2, "answered {:?} after shutdown began, not at once", at - stopping);
    }
    let mut rest = Vec::new();
    timeout(grace * 2, silent.read_to_end(&mut rest)).await.expect("the silent connection is closed at the grace").unwrap();
    let closed = stopping.elapsed();
    assert!(rest.is_empty() && closed >= grace - Duration::from_millis(200), "closed {closed:?} after shutdown began");
    timeout(grace, server).await.expect("shutdown ends at the grace").unwrap();
    assert!(stopping.elapsed() < grace + Duration::from_secs(1), "shutdown took {:?}", stopping.elapsed());
    for blocker in blockers {
        let _ = timeout(PER_CORE_WAIT, blocker).await;
    }
}

/// On a listener supplied (`SUPPLIED`) or opened as `serve` opens its own.
#[cfg(target_os = "linux")]
async fn check_waiting_connections_answered<const SUPPLIED: bool>(handshake: bool) {
    use crate::app::{bind, prepare_owned_tcp, prepare_supplied, serve_per_core, Connections, Drain, WorkerPool};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::oneshot,
        time::timeout,
    };

    // The client's side of the step after its first message ("hello", sent on connecting, as a
    // ClientHello is): the server's "ready", then its own "done" with the request.
    async fn ask(mut client: TcpStream, handshake: bool, request: &'static [u8]) -> std::io::Result<String> {
        let mut sent = Vec::new();
        if handshake {
            let mut ready = [0; 5];
            client.read_exact(&mut ready).await?;
            assert_eq!(&ready, b"ready");
            sent.extend_from_slice(b"done");
        }
        sent.extend_from_slice(request);
        client.write_all(&sent).await?;
        let mut got = String::new();
        client.read_to_string(&mut got).await?;
        Ok(got)
    }
    async fn connect(addr: std::net::SocketAddr, handshake: bool) -> TcpStream {
        let mut client = timeout(PER_CORE_WAIT, TcpStream::connect(addr)).await.unwrap().unwrap();
        if handshake {
            client.write_all(b"hello").await.unwrap();
        }
        client
    }

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let (listeners, supervisor) = if SUPPLIED {
        let supervisor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        supervisor.set_nonblocking(true).unwrap();
        let supplied = TcpListener::from_std(supervisor.try_clone().unwrap()).unwrap();
        (vec![supplied], Some(TcpListener::from_std(supervisor).unwrap()))
    } else {
        (bind(Some("127.0.0.1"), 0).await.unwrap(), None)
    };
    let addr = listeners[0].local_addr().unwrap();
    let (started, mut began) = tokio::sync::mpsc::unbounded_channel();
    let released = Arc::new(AtomicBool::new(false));
    let routes = Table::new().route("/", get(|| async { "answered" })).route(
        "/block",
        get({
            let released = released.clone();
            move || {
                let (started, released) = (started.clone(), released.clone());
                async move {
                    let _ = started.send(std::thread::current().name().unwrap().to_owned());
                    // Block the worker's thread, so it accepts nothing until released.
                    while !released.load(Ordering::Acquire) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    "released"
                }
            }
        }),
    );
    let grace = Duration::from_secs(5);
    let (stop, stopped) = oneshot::channel();
    let handles = pool.handles.clone();
    let server = tokio::spawn(serve_per_core(
        listeners,
        move |mut io: TcpStream| async move {
            if handshake {
                let mut hello = [0; 5];
                io.read_exact(&mut hello).await?;
                io.write_all(b"ready").await?;
                let mut done = [0; 4];
                io.read_exact(&mut done).await?;
            }
            Ok::<_, std::io::Error>((io, ()))
        },
        App::new(Routes::from(routes)).router(),
        Connections { drain: Drain { grace, most: grace, each: false }, sockets: Some(true), ..Connections::default() },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        |listeners, workers, watch, queues| {
            assert!(queues);
            let plan = if SUPPLIED {
                prepare_supplied(listeners, workers, watch, queues)
            } else {
                prepare_owned_tcp(listeners, workers, watch, queues)
            };
            assert_eq!(plan.siblings.len(), 1);
            plan
        },
    ));
    // Block both workers: a connection hashed to a blocked one waits, so try new ones.
    let mut blocked = std::collections::BTreeSet::new();
    let mut blockers = Vec::new();
    while blocked.len() < 2 {
        assert!(blockers.len() < 64, "both workers took a blocking request");
        let client = connect(addr, handshake).await;
        blockers.push(tokio::spawn(ask(client, handshake, b"GET /block HTTP/1.1\r\nhost: localhost\r\n\r\n")));
        if let Ok(worker) = timeout(Duration::from_millis(200), began.recv()).await {
            blocked.insert(worker.unwrap());
        }
    }
    // The system finishes their handshakes and queues them by hash on the two sockets.
    let mut queued = Vec::new();
    for _ in 0..16 {
        let client = connect(addr, handshake).await;
        queued.push(tokio::spawn(ask(client, handshake, b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n")));
    }
    stop.send(()).unwrap();
    // Shutdown has begun, on this runtime, while both workers are blocked.
    tokio::time::sleep(Duration::from_millis(100)).await;
    released.store(true, Ordering::Release);
    let supervised = async {
        let mut supervised = 0;
        let Some(supervisor) = supervisor else { return 0 };
        while let Ok(taken) = timeout(Duration::from_millis(500), supervisor.accept()).await {
            let (mut taken, _) = taken.unwrap();
            supervised += 1;
            if handshake {
                let mut hello = [0; 5];
                taken.read_exact(&mut hello).await.unwrap();
                taken.write_all(b"ready").await.unwrap();
            }
            // Read the request first: closing a socket with unread data resets it.
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0; 1];
                timeout(PER_CORE_WAIT, taken.read_exact(&mut byte)).await.unwrap().unwrap();
                head.push(byte[0]);
            }
            taken.write_all(b"x").await.unwrap();
        }
        supervised
    };
    let (served, supervised) = tokio::join!(timeout(PER_CORE_WAIT, server), supervised);
    served.unwrap().unwrap();
    let mut answered = 0;
    for client in queued {
        let got = timeout(PER_CORE_WAIT, client).await.unwrap().unwrap().expect("not reset");
        if got != "x" {
            assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("answered"), "{got:?}");
            answered += 1;
        }
    }
    if SUPPLIED {
        // Sixteen connections all hashed to one socket would be a chance of one in 2^15.
        assert!(answered > 0 && supervised > 0, "answered {answered}, left to the supervisor {supervised}");
    } else {
        assert_eq!(answered, 16, "every waiting connection is answered");
    }
    for blocker in blockers {
        let _ = timeout(PER_CORE_WAIT, blocker).await;
    }
}
/// When Linux refuses a socket of its own for a worker, partway through or at the first, Corten
/// closes those it opened, restores the listener's `SO_REUSEPORT` setting and lets every worker
/// accept from the listener.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_falls_back_to_one_queue_and_restores_the_listener() {
    use crate::app::{sibling, worker_tcp_with, WorkerPool};
    use socket2::SockRef;
    let pool = WorkerPool::start(3, |_| WorkerPool::runtime()).unwrap();
    for (had, opened_before_failing) in [(false, 0), (false, 1), (true, 1)] {
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        socket.set_reuse_port(had).unwrap();
        socket.bind(&"127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap().into()).unwrap();
        socket.listen(16).unwrap();
        socket.set_nonblocking(true).unwrap();
        let listener = tokio::net::TcpListener::from_std(socket.into()).unwrap();
        let mut opened = 0;
        let (local, siblings) = worker_tcp_with(std::iter::once(&listener), &pool.handles, true, |socket| {
            if opened == opened_before_failing {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            opened += 1;
            sibling(socket)
        })
        .expect("every worker accepts from the listener instead");
        assert!(siblings.is_empty());
        assert_eq!(local.len(), 3);
        assert_eq!(SockRef::from(&listener).reuse_port().unwrap(), had, "the listener's own setting is back");
        let address = listener.local_addr().unwrap();
        // The listener alone holds the address: nothing Corten opened for it still listens.
        drop(local);
        drop(listener);
        std::net::TcpListener::bind(address).expect("no socket Corten opened still holds the address");
    }
}

/// A worker's own socket takes the listener's IPv6-only setting, so it listens on the same
/// addresses: an IPv6-only listener's sibling takes no IPv4 connection, a dual-stack one's does.
/// Only the unspecified address can be dual-stack; Linux makes a socket bound to any other IPv6
/// address IPv6-only.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_copy_the_listeners_ipv6_only_setting() {
    use crate::app::sibling;
    use socket2::SockRef;
    for only_v6 in [true, false] {
        let socket = socket2::Socket::new(socket2::Domain::IPV6, socket2::Type::STREAM, None).unwrap();
        socket.set_only_v6(only_v6).unwrap();
        socket.set_reuse_port(true).unwrap();
        if let Err(error) = socket.bind(&"[::]:0".parse::<std::net::SocketAddr>().unwrap().into()) {
            eprintln!("skipped: no IPv6 loopback here ({error})");
            return;
        }
        socket.listen(16).unwrap();
        socket.set_nonblocking(true).unwrap();
        let listener = tokio::net::TcpListener::from_std(socket.into()).unwrap();
        assert_eq!(SockRef::from(&listener).only_v6().unwrap(), only_v6);
        let own = sibling(&listener).unwrap();
        assert_eq!(own.local_addr().unwrap(), listener.local_addr().unwrap());
        assert_eq!(SockRef::from(&own).only_v6().unwrap(), only_v6);
    }
}

/// A worker's own socket takes the listener's bound device, so a listener on one interface does
/// not gain a sibling listening on every interface.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_sockets_copy_the_listeners_bound_device() {
    use crate::app::sibling;
    use socket2::SockRef;
    for device in [None, Some(&b"lo"[..])] {
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        if let Err(error) = socket.bind_device(device) {
            // Before Linux 5.7 binding to a device needs CAP_NET_RAW, and so would the sibling's.
            eprintln!("skipped: cannot bind to a device here ({error})");
            return;
        }
        socket.set_reuse_port(true).unwrap();
        socket.bind(&"127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap().into()).unwrap();
        socket.listen(16).unwrap();
        socket.set_nonblocking(true).unwrap();
        let listener = tokio::net::TcpListener::from_std(socket.into()).unwrap();
        let own = sibling(&listener).unwrap();
        assert_eq!(SockRef::from(&own).device().unwrap().as_deref(), device);
    }
}

/// The guide's accept loop of the program's own: a task that accepts, turns some away and hands the
/// others over a channel, whose receiver is the listener. The server's cap, the client's address and
/// the stop, which ends the loop and closes its port, are what they are on a socket.
#[tokio::test]
async fn an_accept_loop_of_the_programs_own_hands_its_connections_over() {
    use std::net::SocketAddr;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::mpsc,
    };
    struct Handed(mpsc::Receiver<(TcpStream, SocketAddr)>, SocketAddr);
    impl crate::Listener for Handed {
        type Io = TcpStream;
        type Addr = SocketAddr;

        async fn accept(&mut self) -> (TcpStream, SocketAddr) {
            match self.0.recv().await {
                Some(next) => next,
                None => std::future::pending().await,
            }
        }

        fn local_addr(&self) -> std::io::Result<SocketAddr> {
            Ok(self.1)
        }
    }
    const ASK: &[u8] = b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    async fn rest(client: &mut TcpStream) -> String {
        let mut answer = String::new();
        // A connection turned away with a request unread may be reset.
        let _ = tokio::time::timeout(Duration::from_secs(10), client.read_to_string(&mut answer)).await.expect("it ends");
        answer
    }

    let mut listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (hand, handed) = mpsc::channel(1);
    let (tell, mut told) = tokio::sync::watch::channel(0);
    let accepting = tokio::spawn(async move {
        let mut seen = 0;
        while let Ok(room) = hand.reserve().await {
            tokio::select! {
                (stream, addr) = crate::Listener::accept(&mut listener) => {
                    seen += 1;
                    // The program's own rule: the second connection is turned away.
                    if seen != 2 {
                        room.send((stream, addr));
                    }
                    tell.send_replace(seen);
                }
                () = hand.closed() => break,
            }
        }
        seen
    });
    let routes = Table::new().route("/", get(|crate::ClientIp(ip): crate::ClientIp| async move { ip.to_string() }));
    let app = App::new(Routes::from(routes)).max_connections(1);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = app.server();
    let serving = tokio::spawn(async move {
        let stop = async {
            let _ = stopped.await;
        };
        server.serve_on(vec![Handed(handed, addr)], app, stop).await
    });

    // The first holds the server's one place without asking anything.
    let mut first = TcpStream::connect(addr).await.unwrap();
    let mut turned_away = TcpStream::connect(addr).await.unwrap();
    assert_eq!(rest(&mut turned_away).await, "");
    let mut third = TcpStream::connect(addr).await.unwrap();
    third.write_all(ASK).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(10), told.wait_for(|seen| *seen == 3)).await.expect("it is handed over");
    let waits = tokio::time::timeout(Duration::from_millis(100), third.read_u8()).await;
    assert!(waits.is_err(), "the cap holds for a connection handed over");
    first.write_all(ASK).await.unwrap();
    for client in [&mut first, &mut third] {
        let answer = rest(client).await;
        assert!(answer.starts_with("HTTP/1.1 200 ") && answer.ends_with("\r\n\r\n127.0.0.1"), "{answer}");
    }
    // One is in the server's place and one in the channel at the stop: neither is left open.
    let (mut held, mut queued) = (TcpStream::connect(addr).await.unwrap(), TcpStream::connect(addr).await.unwrap());
    queued.write_all(ASK).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(10), told.wait_for(|seen| *seen == 5)).await.expect("it is handed over");
    let waits = tokio::time::timeout(Duration::from_millis(100), queued.read_u8()).await;
    assert!(waits.is_err(), "it waits for the place");
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), serving).await.expect("the server stops").unwrap().unwrap();
    let seen = tokio::time::timeout(Duration::from_secs(10), accepting).await.expect("the loop ends with the server").unwrap();
    assert_eq!(seen, 5);
    for client in [&mut held, &mut queued] {
        assert_eq!(rest(client).await, "");
    }
    assert!(TcpStream::connect(addr).await.is_err(), "its port is closed");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_custom_listeners_keep_pending_accepts_when_another_address_wins() {
    use crate::app::{plain, prepare_supplied, serve_per_core, Connections, WorkerPool};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{unix::SocketAddr, UnixStream},
        sync::{mpsc, Notify},
    };
    struct CustomListener {
        address: u8,
        entered: mpsc::UnboundedSender<u8>,
        pending: mpsc::UnboundedReceiver<UnixStream>,
    }
    impl crate::Listener for CustomListener {
        type Io = UnixStream;
        type Addr = SocketAddr;

        async fn accept(&mut self) -> (Self::Io, Self::Addr) {
            self.entered.send(self.address).unwrap();
            let io = self.pending.recv().await.expect("the fixture keeps the sender open");
            let peer = io.peer_addr().unwrap();
            (io, peer)
        }

        fn local_addr(&self) -> std::io::Result<Self::Addr> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
    }
    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let handles = pool.handles.clone();
    let (entered, mut accepts) = mpsc::unbounded_channel();
    let mut arrivals = Vec::new();
    let listeners: Vec<_> = (0..2)
        .map(|address| {
            let (arrival, pending) = mpsc::unbounded_channel();
            arrivals.push(arrival);
            CustomListener { address, entered: entered.clone(), pending }
        })
        .collect();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let (started, mut running) = tokio::sync::mpsc::unbounded_channel();
    let release = Arc::new(Notify::new());
    let routes = Table::new()
        .route(
            "/",
            get(|crate::ClientIp(ip): crate::ClientIp| async move { format!("{} {ip}", std::thread::current().name().unwrap()) }),
        )
        .route(
            "/hold",
            get({
                let (started, release) = (started.clone(), release.clone());
                move || {
                    let (started, release) = (started.clone(), release.clone());
                    async move {
                        let _ = started.send(tokio::task::id());
                        release.notified().await;
                        "drained"
                    }
                }
            }),
        );
    let server = tokio::spawn(async move {
        let router = App::new(Routes::from(routes)).policy(crate::security::Policy::new().proxy("127.0.0.0/8")).router();
        let connections = Connections { max: Some(1), ..Connections::default() };
        serve_per_core(
            listeners,
            plain,
            router,
            connections,
            async {
                let _ = stopped.await;
            },
            |_| Ok(handles),
            prepare_supplied,
        )
        .await;
    });
    let mut pending = [0; 2];
    for _ in 0..2 {
        let address = tokio::time::timeout(PER_CORE_WAIT, accepts.recv()).await.unwrap().unwrap();
        pending[usize::from(address)] += 1;
    }
    assert_eq!(pending, [1, 1], "both accepts are pending");
    let (mut client, io) = UnixStream::pair().unwrap();
    arrivals[1].send(io).unwrap();
    client
        .write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\nx-forwarded-for: 192.0.2.7\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut answer = String::new();
    tokio::time::timeout(PER_CORE_WAIT, client.read_to_string(&mut answer)).await.unwrap().unwrap();
    assert!(
        answer.starts_with("HTTP/1.1 200") && answer.contains("\r\n\r\ncorten-core-") && answer.ends_with("192.0.2.7"),
        "{answer}"
    );
    assert_eq!(tokio::time::timeout(PER_CORE_WAIT, accepts.recv()).await.unwrap(), Some(1), "only the completed accept restarts");

    let (mut client, io) = UnixStream::pair().unwrap();
    arrivals[0].send(io).unwrap();
    client.write_all(b"GET /hold HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let busy = tokio::time::timeout(PER_CORE_WAIT, running.recv()).await.unwrap().unwrap();
    let (mut queued, io) = UnixStream::pair().unwrap();
    arrivals[1].send(io).unwrap();
    queued.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(100), queued.read_u8()).await.is_err(), "the cap holds across addresses");
    // The queued socket closing does not tell us when the active connection has seen the notice.
    let (began, draining) = tokio::sync::oneshot::channel();
    crate::app::DRAIN_WAITERS.lock().unwrap().push((busy, began));
    stop.send(()).unwrap();
    assert!(
        tokio::time::timeout(PER_CORE_WAIT, queued.read_u8()).await.unwrap().is_err(),
        "the queued socket closes before the active request finishes"
    );
    tokio::time::timeout(PER_CORE_WAIT, draining).await.expect("the active connection sees shutdown").unwrap();
    release.notify_one();
    answer.clear();
    tokio::time::timeout(PER_CORE_WAIT, client.read_to_string(&mut answer)).await.unwrap().unwrap();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("drained"), "{answer}");
    tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap();
}

/// Whether this system has an IPv6 loopback address to listen on.
fn has_ipv6_loopback() -> bool {
    std::net::TcpListener::bind("[::1]:0").is_ok()
}

/// A burst finishes connecting before the server accepts one, on a listener bound to an
/// explicit host and on each of the loopback pair. Linux queues one more than the effective
/// backlog, so this checks the largest burst the requested depth (1,024 for each CPU below 32),
/// the OS cap and the client ports allow: each connection holds one, left in `TIME_WAIT` after
/// the test drops it, and a machine with many CPUs and a raised `somaxconn` could queue more
/// than the range has, so the bursts to all the listeners together leave a quarter of it for the
/// rest of the machine.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_burst_of_connections_waits_in_the_queue_not_for_a_retransmit() {
    let somaxconn: usize = std::fs::read_to_string("/proc/sys/net/core/somaxconn").unwrap().trim().parse().unwrap();
    let range = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").unwrap();
    let ports = match range.split_whitespace().map(|n| n.parse::<usize>().unwrap()).collect::<Vec<_>>()[..] {
        [low, high] => high + 1 - low,
        _ => panic!("ip_local_port_range: {range}"),
    };
    let sets = [crate::app::bind(Some("127.0.0.1"), 0).await.unwrap(), crate::app::bind(None, 0).await.unwrap()];
    let count = sets.iter().map(Vec::len).sum::<usize>();
    let depth = crate::app::backlog(crate::app::cores()) as usize;
    let burst = (somaxconn.min(depth) + 1).min(ports * 3 / 4 / count);
    // Shown with `--nocapture`, so a run says which burst it checked.
    println!("{burst} connections to each of {count} listeners (depth {depth}, somaxconn {somaxconn}, {ports} ports)");
    for listeners in sets {
        for listener in &listeners {
            let addr = listener.local_addr().unwrap();
            let wait = Duration::from_millis(900);
            for n in 1..=burst {
                let connected = tokio::time::timeout(wait, tokio::net::TcpStream::connect(addr))
                    .await
                    .unwrap_or_else(|_| panic!("{addr}: connection {n}/{burst} waited for a retransmission"))
                    .unwrap_or_else(|error| {
                        if error.kind() == std::io::ErrorKind::AddrNotAvailable {
                            panic!("{addr}: ran out of client ports at connection {n}/{burst}: {error}");
                        }
                        panic!("{addr}: connection {n}/{burst} failed: {error}");
                    });
                // Closing the client sends a FIN but leaves the connection queued for accept.
                // This doesn't need a client descriptor for every slot in the queue.
                drop(connected);
            }
            for n in 1..=burst {
                tokio::time::timeout(wait, listener.accept())
                    .await
                    .unwrap_or_else(|_| panic!("{addr}: connection {n} was not queued"))
                    .unwrap();
            }
        }
    }
}

/// A connection Corten accepts from a TCP listener has Nagle's algorithm off, so a streamed
/// answer's small writes are not held for the acknowledgement of the one before
/// (`docs/design/041-tcp-nodelay.md`). The serving loop only sees a listener's `Io` as
/// `AsyncRead + AsyncWrite`, so a listener of the app's own keeps what it set.
#[tokio::test]
async fn a_tcp_connection_is_accepted_with_nagle_off() {
    let mut listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let _client = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
    let (stream, _) = crate::Listener::accept(&mut listener).await;
    assert!(stream.nodelay().unwrap(), "TCP_NODELAY is set on the accepted connection");
}

/// Without `HOST`, `localhost` is both loopback addresses on one port, so a browser that tries
/// `::1` first is answered at once, not after a fallback; stopping ends both.
#[tokio::test]
async fn without_a_host_the_app_listens_on_both_loopback_addresses() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listeners = crate::app::bind(None, 0).await.unwrap();
    let addrs: Vec<_> = listeners.iter().map(|l| l.local_addr().unwrap()).collect();
    assert!(addrs[0].is_ipv4() && addrs[0].ip().is_loopback(), "{addrs:?}");
    assert_eq!(addrs.len(), if has_ipv6_loopback() { 2 } else { 1 }, "{addrs:?}");
    assert!(addrs.iter().all(|a| a.ip().is_loopback() && a.port() == addrs[0].port()), "{addrs:?}");

    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let routes = Table::new().route("/", get(|| async { "hi" }));
    let server =
        tokio::spawn(crate::app::serve_router(listeners, crate::app::plain, Router::from(routes), Default::default(), async {
            let _ = stopped.await;
        }));
    for addr in &addrs {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("hi"), "{addr}: {answer}");
    }
    stop.send(()).unwrap();
    server.await.unwrap();
}

/// A server for `app` on a free port of `127.0.0.1` until `stop` is sent.
async fn served<M: crate::Middleware>(
    app: App<M>,
) -> (tokio::sync::oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>) {
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    (stop, server)
}

/// What a request over TCP costs, for callgrind: `TCP_REQUESTS` (200) requests for a small JSON
/// answer through Corten's listeners and accept loop, one after another on one keep-alive
/// connection, or with `TCP_CONNECTIONS=1` each on a connection of its own; with
/// `TCP_MAX_CONNECTIONS=n`, under `App::max_connections(n)`. Counting it at two
/// numbers of requests gives the difference per request: `cargo test --release -p corten-run --lib
/// --no-run`, then `TCP_REQUESTS=1200 valgrind --tool=callgrind <that binary> --ignored --exact
/// tests::server::what_a_request_over_tcp_costs` and again at 200.
///
/// With glibc's allocator the keep-alive count has two levels about 370 instructions apart, set
/// by how the one heap the client and the server share here is laid out and not by what a
/// request does: at `8d5160be2` (glibc 2.41) one allocation of 25 to 40 bytes held for the
/// connection moved it from 20,662 to 21,032 or more, and one of any other size tried, from 1 to
/// 4,096 bytes, did not move it. With jemalloc preloaded (`LD_PRELOAD=libjemalloc.so.2`) each of
/// those sizes counted within 9.1 of none. So a difference between two builds read here with
/// glibc's allocator is counted again with jemalloc preloaded before it is believed.
#[tokio::test(flavor = "current_thread")]
#[ignore]
async fn what_a_request_over_tcp_costs() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const BODY: &str = r#"{"id":7,"name":"Lot 7","price":1250}"#;
    let requests: usize = std::env::var("TCP_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let routes = Table::new().route("/", get(|| async { ([(http::header::CONTENT_TYPE, "application/json")], BODY) }));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut app = App::new(Routes::from(routes));
    if let Some(max) = std::env::var("TCP_MAX_CONNECTIONS").ok().and_then(|n| n.parse().ok()) {
        app = app.max_connections(max);
    }
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    if std::env::var("TCP_CONNECTIONS").is_ok_and(|each| each == "1") {
        for _ in 0..requests {
            assert!(raw_get(addr, "/", "").await.ends_with(BODY));
        }
    } else {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let (mut answer, mut piece) = (Vec::new(), [0; 1024]);
        for _ in 0..requests {
            stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
            answer.clear();
            while !answer.ends_with(BODY.as_bytes()) {
                let n = stream.read(&mut piece).await.unwrap();
                assert!(n > 0, "the connection closed before the answer");
                answer.extend_from_slice(&piece[..n]);
            }
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// `App::header_timeout` closes a connection that never finishes its request head, and
/// `App::max_connections` accepts no more connections than it allows until one closes.
#[tokio::test]
async fn a_connection_is_held_only_as_long_and_as_many_as_the_app_allows() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let serve = |app: App| async move {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        (addr, stop, server)
    };
    let routes = || {
        Routes::from(Table::new().route("/", get(|| async { "hi" })).route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(700)).await;
                "slow"
            }),
        ))
    };

    let (addr, stop, server) = serve(App::new(routes()).header_timeout(Duration::from_millis(300))).await;
    let mut slow = tokio::net::TcpStream::connect(addr).await.unwrap();
    slow.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n").await.unwrap();
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), slow.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "an unfinished head is not held past the timeout");
    assert!(raw_get(addr, "/", "").await.ends_with("hi"), "a request that finishes its head is answered");
    assert!(raw_get(addr, "/slow", "").await.ends_with("slow"), "a handler may take longer than the head's timeout");
    let mut idle = tokio::net::TcpStream::connect(addr).await.unwrap();
    idle.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let mut answered = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), idle.read_to_end(&mut answered)).await;
    assert!(closed.is_ok(), "an idle keep-alive connection is closed after the timeout");
    assert!(String::from_utf8_lossy(&answered).ends_with("hi"), "after its answer");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    let (addr, stop, server) = serve(App::new(routes()).header_timeout(None).max_connections(1)).await;
    let mut held = tokio::net::TcpStream::connect(addr).await.unwrap();
    held.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let mut first = [0u8; 12];
    held.read_exact(&mut first).await.unwrap();
    assert_eq!(&first, b"HTTP/1.1 200");
    let second = tokio::spawn(raw_get(addr, "/", ""));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!second.is_finished(), "a second connection waits while the first is open");
    drop(held);
    let answer = tokio::time::timeout(Duration::from_secs(3), second).await.expect("answered once the first closes").unwrap();
    assert!(answer.ends_with("hi"), "{answer}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// `App::max_request_head`: a head that reaches it unfinished, in a cookie here, is answered 431
/// and its connection closed, without waiting for the rest of it; one within it is answered; the
/// app can raise it, here past the 408 KiB at which hyper's read buffer once stopped.
#[tokio::test]
async fn a_request_head_is_held_only_as_large_as_the_app_allows() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let serve = |app: App| async move {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        (addr, stop, server)
    };
    let routes = || Routes::from(Table::new().route("/", get(|| async { "hi" })));
    // A finished head with a cookie of `bytes`, or an unfinished head of exactly `bytes` (so the
    // server, refusing it, leaves nothing unread and closes without a reset); the answer as text.
    let send = |addr, bytes: usize, finish: bool| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let start = "GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\ncookie: c=";
        let head = if finish {
            format!("{start}{}\r\n\r\n", "x".repeat(bytes))
        } else {
            format!("{start}{}", "x".repeat(bytes - start.len()))
        };
        stream.write_all(head.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        let read = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
        assert!(read.is_ok(), "the connection closes, well before the header timeout");
        String::from_utf8_lossy(&answer).into_owned()
    };

    let (addr, stop, server) = serve(App::new(routes())).await;
    let answer = send(addr, 30 * 1024, true).await;
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("hi"), "a 30 KiB head is answered: {answer}");
    assert!(answer.contains("x-content-type-options: nosniff"), "by the app: {answer}");
    // One the client never finishes is answered once it reaches the limit.
    let answer = send(addr, 32 * 1024, false).await;
    assert!(answer.starts_with("HTTP/1.1 431 "), "{answer}");
    assert!(!answer.contains("x-content-type-options"), "the server's answer, not the app's: {answer}");
    assert!(send(addr, 0, true).await.ends_with("hi"), "the server still answers");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    let (addr, stop, server) = serve(App::new(routes()).max_request_head(512 * 1024)).await;
    assert!(send(addr, 40 * 1024, true).await.ends_with("hi"), "a raised limit holds a 40 KiB head");
    // Past 408 KiB, where hyper's read buffer once refused a head unless raised: a head held
    // unfinished at 450 KiB gets no answer until it is finished, then the page.
    let mut held = tokio::net::TcpStream::connect(addr).await.unwrap();
    let start = "GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\ncookie: c=";
    held.write_all(format!("{start}{}", "x".repeat(450 * 1024)).as_bytes()).await.unwrap();
    let mut first = [0u8; 1];
    let early = tokio::time::timeout(Duration::from_millis(500), held.read(&mut first)).await;
    assert!(early.is_err(), "no answer to an unfinished 450 KiB head: {early:?}");
    held.write_all(b"\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), held.read_to_end(&mut answer)).await.expect("answered").unwrap();
    assert!(String::from_utf8_lossy(&answer).ends_with("hi"), "answered once finished");
    assert!(send(addr, 512 * 1024, false).await.starts_with("HTTP/1.1 431 "), "and refuses one at it");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// `App::send_timeout`: a client that stops reading an answer has its connection closed once a
/// write has waited that long, for an endless stream or a body already in memory. A stream that
/// waits between its own chunks while the client reads is not cut; `None` holds the stalled
/// connection, past the header timeout too.
#[tokio::test]
async fn an_answer_waits_for_its_client_only_as_long_as_the_app_allows() {
    use crate::body::Body;
    use bytes::Bytes;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let serve = |app: App| async move {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        (addr, stop, server)
    };
    let routes = || {
        Routes::from(
            Table::new()
                // An answer with no end: only the client stopping, or the server closing, ends it.
                .route(
                    "/endless",
                    get(|| async {
                        let chunk = Bytes::from(vec![b'x'; 64 * 1024]);
                        Body::from_stream(futures_util::stream::repeat_with(move || Ok::<_, std::io::Error>(chunk.clone())))
                    }),
                )
                // 32 MiB, more than the socket buffers hold, so its writes wait on the reader.
                .route("/big", get(|| async { vec![b'x'; 32 << 20] }))
                // Three chunks 400 ms apart, longer than the send timeout below.
                .route(
                    "/paced",
                    get(|| async {
                        Body::from_stream(futures_util::stream::unfold(0, |sent| async move {
                            if sent == 3 {
                                return None;
                            }
                            tokio::time::sleep(Duration::from_millis(400)).await;
                            Some((Ok::<_, std::io::Error>(Bytes::from_static(b"tick")), sent + 1))
                        }))
                    }),
                ),
        )
    };
    let endless = |addr| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET /endless HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        stream
    };
    // A client reads the start of `/big`, then stops. The body is already in memory; sending the
    // rest waits on the client (#1746).
    let whole = |addr| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let mut head = [0u8; 12];
        stream.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        stream
    };
    // Reads what is left; Ok with how much once the server has closed, Err while it still sends
    // after 3 s.
    let drain = |mut stream: tokio::net::TcpStream| async move {
        let mut buf = vec![0u8; 256 * 1024];
        tokio::time::timeout(Duration::from_secs(3), async move {
            let mut total = 0;
            while let Ok(read) = stream.read(&mut buf).await {
                if read == 0 {
                    break;
                }
                total += read;
            }
            total
        })
        .await
    };

    let (addr, stop, server) = serve(App::new(routes()).send_timeout(Duration::from_millis(300))).await;
    let stalled = endless(addr).await;
    let stalled_whole = whole(addr).await;
    // Long enough for the socket's buffers to fill and the timeout to pass, with room for a
    // slow machine: the connection is closed by then, so what is left ends.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(drain(stalled).await.is_ok(), "a client that stops reading is closed");
    let read = drain(stalled_whole).await.expect("a client that stops reading a whole body is closed");
    assert!(read < 32 << 20, "before it is sent the rest: {read} bytes");
    let mut paced = tokio::net::TcpStream::connect(addr).await.unwrap();
    paced.write_all(b"GET /paced HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    paced.read_to_end(&mut answer).await.unwrap();
    let ticks = answer.windows(4).filter(|w| w == b"tick").count();
    assert_eq!(ticks, 3, "a stream that waits between chunks is not cut: {}", String::from_utf8_lossy(&answer));
    // A reader that pauses 10 ms between reads takes longer than the timeout in all, and its
    // writes wait each time the buffers fill, but each wait ends in time: it gets everything.
    let mut slow = tokio::net::TcpStream::connect(addr).await.unwrap();
    slow.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let started = std::time::Instant::now();
    let (mut got, mut buf) = (0, vec![0u8; 256 * 1024]);
    loop {
        let read = tokio::time::timeout(Duration::from_secs(5), slow.read(&mut buf)).await.expect("reads").unwrap_or(0);
        if read == 0 {
            break;
        }
        got += read;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(got > 32 << 20, "a reader that keeps reading gets the whole answer: {got} bytes");
    assert!(started.elapsed() > Duration::from_millis(300), "over longer than the timeout");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    let header = Duration::from_millis(300);
    let (addr, stop, server) = serve(App::new(routes()).send_timeout(None).header_timeout(header)).await;
    let stalled = endless(addr).await;
    let stalled_whole = whole(addr).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(drain(stalled).await.is_err(), "without the timeout it is held, and still sending");
    // A whole body's too: the header timeout bounds only what comes before a request, so the
    // client gets the rest when it reads again, and the connection is closed once idle.
    let read = drain(stalled_whole).await.expect("closed once idle");
    assert!(read > 32 << 20, "without the timeout a whole body is held, then sent in full: {read} bytes");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A stand-in for a TLS stream, as tokio-rustls's acts: it takes up to [`Held::ROOM`] bytes of
/// the answer and moves them to the socket as the client makes room, but its write stays pending
/// until it has room for more, and its flush until everything it holds has gone. It notes, for
/// its connection (by the client's port), how long each flush that waited took, and when it was
/// dropped and whether a flush was waiting then.
pub(super) struct Held {
    tcp: tokio::net::TcpStream,
    held: Vec<u8>,
    flushing: Option<std::time::Instant>,
    port: u16,
    seen: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u16, HeldFlushes>>>,
}

#[derive(Default)]
struct HeldFlushes {
    /// How long each flush that waited took, in order.
    waited: Vec<Duration>,
    /// When the connection was dropped, and whether a flush was waiting then.
    dropped: Option<(std::time::Instant, bool)>,
}

impl Held {
    const ROOM: usize = 256 << 10;

    /// One whose notes nobody reads, for a test that needs only an IO that holds what it is
    /// written.
    pub(super) fn unseen(tcp: tokio::net::TcpStream) -> Held {
        let port = tcp.peer_addr().map_or(0, |addr| addr.port());
        Held { tcp, held: Vec::new(), flushing: None, port, seen: Default::default() }
    }

    /// Moves what it holds to the socket while the socket takes it.
    fn send(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        use tokio::io::AsyncWrite;
        while !self.held.is_empty() {
            match std::task::ready!(std::pin::Pin::new(&mut self.tcp).poll_write(cx, &self.held))? {
                0 => return std::task::Poll::Ready(Err(std::io::ErrorKind::WriteZero.into())),
                sent => drop(self.held.drain(..sent)),
            }
        }
        std::task::Poll::Ready(Ok(()))
    }
}

impl tokio::io::AsyncRead for Held {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().tcp).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for Held {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        use std::task::Poll;
        let this = self.get_mut();
        loop {
            // What it has room for goes in first, then out as far as the socket takes it.
            let took = buf.len().min(Held::ROOM - this.held.len());
            this.held.extend_from_slice(&buf[..took]);
            return match this.send(cx) {
                Poll::Ready(Err(error)) => Poll::Ready(Err(error)),
                Poll::Pending if took == 0 => Poll::Pending,
                Poll::Ready(Ok(())) if took == 0 && !buf.is_empty() => continue,
                _ => Poll::Ready(Ok(took)),
            };
        }
    }

    fn poll_flush(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let sent = this.send(cx);
        if sent.is_pending() {
            this.flushing.get_or_insert_with(std::time::Instant::now);
            return sent;
        }
        if let Some(since) = this.flushing.take() {
            this.seen.lock().unwrap().entry(this.port).or_default().waited.push(since.elapsed());
        }
        std::task::ready!(sent)?;
        std::pin::Pin::new(&mut this.tcp).poll_flush(cx)
    }

    fn poll_shutdown(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        std::task::ready!(this.send(cx))?;
        std::pin::Pin::new(&mut this.tcp).poll_shutdown(cx)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let dropped = (std::time::Instant::now(), self.flushing.is_some());
        self.seen.lock().unwrap().entry(self.port).or_default().dropped = Some(dropped);
    }
}

/// `App::send_timeout` over `corten::serve_wrapped`, with an IO that holds part of the answer as
/// a TLS stream does ([`Held`]): a client reading steadily but slower than the server writes
/// keeps its connection past several send timeouts while its own last flush waits on it for longer
/// than one, and gets the whole answer; a client that stops reading during that flush is still
/// closed within twice the send timeout of the stop, while that flush waits (#1742).
#[tokio::test]
async fn a_flush_that_waits_while_its_bytes_go_out_is_held_only_to_the_send_timeout() {
    check_held_flush(false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_holds_wrapped_connections_to_the_send_timeout() {
    check_held_flush(true).await;
}

async fn check_held_flush(per_core: bool) {
    use std::time::Instant;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const BODY: usize = 768 << 10;
    const CHUNK: usize = 8 << 10;
    const PACE: Duration = Duration::from_millis(25);
    // When the client that stops does: by then the server has handed the whole body to `Held`,
    // which holds more than the socket buffers, so its flush is what waits.
    const STOP: usize = 560 << 10;
    let send = Duration::from_millis(400);
    let byte = |at: usize| (at % 251) as u8;
    let routes = Table::new().route("/big", get(move || async move { (0..BODY).map(byte).collect::<Vec<u8>>() }));
    // Small buffers both sides, so the client's pace is what the server sees.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_send_buffer_size(16 << 10).unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let listener = socket.listen(16).unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let step = {
        let seen = seen.clone();
        move |tcp: tokio::net::TcpStream| {
            let port = tcp.peer_addr().unwrap().port();
            let held = Held { tcp, held: Vec::new(), flushing: None, port, seen: seen.clone() };
            std::future::ready(Ok::<_, std::convert::Infallible>((held, ())))
        }
    };
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).send_timeout(send);
    let app = if per_core { app.per_core() } else { app };
    let server = tokio::spawn(crate::app::run(vec![listener], step, app, async {
        let _ = stopped.await;
    }));
    // Asks for `/big` and reads `CHUNK` every `PACE` until it has `until` bytes, the connection
    // ends or no byte comes for 5 s. Returns the answer's bytes (head included) and what ended it.
    let read = |until: usize| async move {
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.set_recv_buffer_size(16 << 10).unwrap();
        let mut stream = socket.connect(addr).await.unwrap();
        stream.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let (mut got, mut buf) = (Vec::new(), vec![0u8; CHUNK]);
        let ended = loop {
            if got.len() >= until {
                break String::new();
            }
            match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
                Err(_) => break "no byte for 5 s".to_string(),
                Ok(Ok(0)) => break "closed".to_string(),
                Ok(Err(error)) => break format!("failed: {error}"),
                Ok(Ok(read)) => got.extend_from_slice(&buf[..read]),
            }
            tokio::time::sleep(PACE).await;
        };
        (stream, got, ended)
    };
    let steady = async {
        let started = Instant::now();
        let (stream, got, ended) = read(usize::MAX).await;
        let port = stream.local_addr().unwrap().port();
        let took = started.elapsed();
        let head = got.windows(4).position(|w| w == b"\r\n\r\n").expect("an answer's head") + 4;
        let body = &got[head..];
        assert!(body.len() == BODY, "the steady reader got {} of {BODY} body bytes in {took:?}: {ended}", body.len());
        assert!(body.iter().enumerate().all(|(at, &b)| b == byte(at)), "the body arrived as it was sent");
        assert!(took > 4 * send, "over several send timeouts: {took:?}");
        port
    };
    let stops = async {
        let (mut stream, got, ended) = read(STOP).await;
        let stopped = Instant::now();
        assert!(ended.is_empty(), "the reader that stops read {} bytes before it stopped: {ended}", got.len());
        // It reads nothing for well past the timeout, then takes what is left: the server closed
        // it by then, before sending the rest.
        tokio::time::sleep(4 * send).await;
        let mut rest = Vec::new();
        let drained = tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut rest)).await;
        assert!(drained.is_ok(), "a reader that stops is closed");
        assert!(got.len() + rest.len() < BODY, "before the rest is sent: {} bytes", got.len() + rest.len());
        (stream.local_addr().unwrap().port(), stopped)
    };
    let (steady, (stops, stopped)) = tokio::join!(steady, stops);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    let last = seen[&steady].waited.last().copied().unwrap_or_default();
    let (dropped, waiting) = seen[&stops].dropped.expect("the stopped reader's connection was dropped");
    let closed = dropped.saturating_duration_since(stopped);
    eprintln!("steady reader's flushes waited {:?}; stopped reader closed {closed:?} after the stop", seen[&steady].waited);
    assert!(last > send, "the steady reader's own last flush waited longer than the send timeout: {last:?}");
    assert!(waiting, "the client that stopped was closed while a flush waited");
    assert!(closed <= 2 * send, "the client that stopped was closed within twice the send timeout: {closed:?}");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_reports_the_connection_cut_at_the_drain_deadline() {
    use std::time::Instant;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpSocket, TcpStream},
    };

    async fn cut_one_connection() {
        let socket = TcpSocket::new_v4().unwrap();
        socket.set_send_buffer_size(16 << 10).unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let listener = socket.listen(16).unwrap();
        let addr = listener.local_addr().unwrap();
        let grace = Duration::from_millis(80);
        let routes = Table::new().route("/", get(|| async { vec![b'x'; 1 << 20] }));
        let app = App::new(Routes::from(routes)).per_core().deadline(None).shutdown_grace(grace).send_timeout(None);
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        let socket = TcpSocket::new_v4().unwrap();
        socket.set_recv_buffer_size(16 << 10).unwrap();
        let mut client: TcpStream = socket.connect(addr).await.unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let mut head = [0u8; 12];
        tokio::time::timeout(PER_CORE_WAIT, client.read_exact(&mut head)).await.unwrap().unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");

        // The reader stays connected but takes nothing else until the worker reports its cut.
        let began = Instant::now();
        stop.send(()).unwrap();
        tokio::time::timeout(PER_CORE_WAIT, server).await.unwrap().unwrap().unwrap();
        assert!(began.elapsed() >= grace);
    }

    #[cfg(not(any(feature = "log", feature = "agent", not(debug_assertions))))]
    cut_one_connection().await;
    #[cfg(any(feature = "log", feature = "agent", not(debug_assertions)))]
    for attempt in 1..=3 {
        let logs = Lines(Arc::default());
        let _logging = log_to(&logs);
        cut_one_connection().await;
        let logs = String::from_utf8(std::mem::take(&mut *logs.0.lock().unwrap())).unwrap();
        let incomplete = logs.contains("stopped waiting for per-core workers");
        let counts: Vec<_> = logs.lines().filter(|line| line.contains(" connection(s) still answering")).collect();
        // A worker that missed the collection margin may not have reported its cut yet.
        if incomplete && counts.is_empty() && attempt < 3 {
            eprintln!("attempt {attempt}: the worker missed the collection margin; trying again");
            continue;
        }
        assert!(
            matches!(counts.as_slice(), [line] if line.contains("closed 1 connection(s) still answering")),
            "attempt {attempt}: {logs}"
        );
        assert!(!incomplete, "attempt {attempt}: {logs}");
        break;
    }
}

/// Shutdown gives connections the longer of the grace and the longest deadline: a request in
/// progress past the grace, within its deadline, is answered in full, and an answer its client has
/// stopped reading is closed then, with no send timeout to close it before (#858).
#[tokio::test]
async fn shutdown_closes_connections_still_answering_once_the_grace_and_deadline_have_passed() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let started = std::sync::Arc::new(tokio::sync::Notify::new());
    let routes = Table::new()
        // 32 MiB, more than the socket buffers hold, so its writes wait on the reader.
        .route("/big", get(|| async { vec![b'x'; 32 << 20] }))
        // Longer than the grace, within the deadline.
        .route(
            "/slow",
            get({
                let started = started.clone();
                move || async move {
                    started.notify_one();
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    "done"
                }
            }),
        );
    let app = App::new(Routes::from(routes))
        .send_timeout(None)
        .shutdown_grace(Duration::from_millis(200))
        .deadline(Duration::from_secs(1));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));

    let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
    stalled.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    // The answer has started; from here the client reads no more.
    let mut head = [0u8; 12];
    stalled.read_exact(&mut head).await.unwrap();
    assert_eq!(&head, b"HTTP/1.1 200");
    let mut slow = tokio::net::TcpStream::connect(addr).await.unwrap();
    slow.write_all(b"GET /slow HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    started.notified().await;
    let began = std::time::Instant::now();
    stop.send(()).unwrap();

    let mut answer = String::new();
    slow.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("done"), "a request in progress has its deadline: {answer}");
    // Without the drain's bound this waits for the client, which never reads.
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
    assert!(began.elapsed() >= Duration::from_secs(1), "held for the deadline, the longer: {:?}", began.elapsed());
    let mut rest = vec![0u8; 256 * 1024];
    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        while let Ok(read) = stalled.read(&mut rest).await {
            if read == 0 {
                break;
            }
        }
    });
    assert!(closed.await.is_ok(), "the stalled connection was closed");
}

/// Shutdown gives each connection its own request's deadline, not the longest in the app: a page
/// whose client stopped reading is closed at the page's, while a request to an area with an
/// hour's deadline, in progress past the page's, is answered in full (#887).
#[tokio::test]
async fn shutdown_holds_a_connection_to_its_own_requests_deadline() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // 32 MiB, more than the socket buffers hold, so its writes wait on the reader.
    const BIG: usize = 32 << 20;
    let started = std::sync::Arc::new(tokio::sync::Notify::new());
    let serve = || async {
        let routes = Table::new().route("/big", get(|| async { vec![b'x'; BIG] }));
        let job = get({
            let started = started.clone();
            move || async move {
                started.notify_one();
                tokio::time::sleep(Duration::from_secs(2)).await;
                "done"
            }
        });
        let app = App::new(Routes::from(routes))
            .send_timeout(None)
            .shutdown_grace(Duration::from_millis(100))
            .deadline(Duration::from_millis(600))
            .area::<Admin>(|admin| admin.route::<AdminSlow>(crate::Methods::reads(job)).deadline(Duration::from_secs(3600)));
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        // A client that reads the answer's first bytes, then no more.
        let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
        stalled.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let mut head = [0u8; 12];
        stalled.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        (addr, stop, server, stalled)
    };
    // How much of the answer the client gets when it reads again: all of it if its connection was
    // still open, so its writes went on.
    let rest = |mut stalled: tokio::net::TcpStream| async move {
        let mut buf = vec![0u8; 256 * 1024];
        let mut total = 0;
        while let Ok(read) = stalled.read(&mut buf).await {
            if read == 0 {
                break;
            }
            total += read;
        }
        total
    };

    // The page's client alone: shutdown ends at the page's deadline, not the grace or the hour.
    let (_, stop, server, stalled) = serve().await;
    stop.send(()).unwrap();
    let began = std::time::Instant::now();
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
    let took = began.elapsed();
    assert!(took >= Duration::from_millis(600), "not before the page's deadline: {took:?}");
    let read = tokio::time::timeout(Duration::from_secs(5), rest(stalled)).await.expect("closed");
    assert!(read < BIG, "the stalled connection was closed, not sent the rest: {read}");

    // With the area's request in progress: it is answered past the page's deadline, and the page's
    // connection was closed before it.
    let (addr, stop, server, stalled) = serve().await;
    let mut job = tokio::net::TcpStream::connect(addr).await.unwrap();
    job.write_all(b"GET /admin/slow HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    started.notified().await;
    stop.send(()).unwrap();
    let mut answer = String::new();
    job.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("done"), "the area's request in progress has its hour: {answer}");
    let read = tokio::time::timeout(Duration::from_secs(5), rest(stalled)).await.expect("closed");
    assert!(read < BIG, "the page's connection was closed before the job's answer: {read}");
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
}

/// The same for a request to an area whose own middleware runs in its stages (`Steps::around`):
/// they tell its connection the area's deadline, which is shorter than the app's here.
#[tokio::test]
async fn shutdown_holds_a_connection_to_the_deadline_of_an_area_with_middleware() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // 32 MiB, more than the socket buffers hold, so its writes wait on the reader.
    let big = get(|| async { vec![b'x'; 32 << 20] });
    let app = App::new(Routes::new())
        .send_timeout(None)
        .shutdown_grace(Duration::from_millis(100))
        .deadline(Duration::from_secs(3600))
        .area::<Admin>(|admin| {
            let admin = admin.route::<AdminSlow>(crate::Methods::reads(big));
            admin.deadline(Duration::from_millis(600)).middleware(Step("admin", false))
        });
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    // A client that reads the answer's first bytes, then no more.
    let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
    let began = std::time::Instant::now();
    stalled.write_all(b"GET /admin/slow HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let mut head = [0u8; 12];
    stalled.read_exact(&mut head).await.unwrap();
    assert_eq!(&head, b"HTTP/1.1 200");
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends at the area's deadline").unwrap().unwrap();
    assert!(began.elapsed() >= Duration::from_millis(500), "not cut at the grace: {:?}", began.elapsed());
}

/// At shutdown a connection whose request's head was still arriving has the grace, and the
/// deadline of the request once it has arrived: one never finished is closed after the grace,
/// one that finishes as a request to an area with an hour's deadline is answered (#887).
#[tokio::test]
async fn a_request_still_arriving_at_shutdown_has_its_own_deadline() {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let job = get(|| async {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        "done"
    });
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "home" }))))
        .header_timeout(None)
        .shutdown_grace(Duration::from_millis(300))
        .deadline(Duration::from_millis(300))
        .area::<Admin>(|admin| admin.route::<AdminSlow>(crate::Methods::reads(job)).deadline(Duration::from_secs(3600)));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    // Both send part of a head.
    let mut never = tokio::net::TcpStream::connect(addr).await.unwrap();
    never.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    let mut late = tokio::net::TcpStream::connect(addr).await.unwrap();
    late.write_all(b"GET /admin/slow HTTP/1.1\r\n").await.unwrap();
    // A connection made after them answered, so the server has taken theirs: it takes them in
    // the order they came.
    let mut after = tokio::net::TcpStream::connect(addr).await.unwrap();
    after.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let mut answer = String::new();
    after.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("home"), "{answer}");
    stop.send(()).unwrap();
    let began = std::time::Instant::now();
    // The rest of the head once shutdown has begun, which closes the listener: the connection
    // read no deadline when it began.
    while tokio::net::TcpStream::connect(addr).await.is_ok() {
        tokio::task::yield_now().await;
    }
    late.write_all(b"host: localhost\r\nconnection: close\r\n\r\n").await.unwrap();

    let mut answer = String::new();
    late.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("done"), "the request that arrived has the area's hour: {answer}");
    let mut rest = Vec::new();
    let _ =
        tokio::time::timeout(Duration::from_secs(3), never.read_to_end(&mut rest)).await.expect("the unfinished head is closed");
    // Held for the hour, the unfinished head would keep shutdown waiting.
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
    assert!(began.elapsed() >= Duration::from_millis(1400), "the job was waited for: {:?}", began.elapsed());
}

/// A server dropped without a shutdown (its future aborted) closes a connection still answering at
/// once, an hour-long area's included (#887 review).
#[tokio::test]
async fn a_server_dropped_without_a_shutdown_closes_its_connections() {
    dropped_server_closes_its_connections(false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_closes_an_active_connection_when_the_server_is_dropped() {
    dropped_server_closes_its_connections(true).await;
}

async fn dropped_server_closes_its_connections(per_core: bool) {
    use tokio::io::AsyncWriteExt;
    let (started, mut running) = tokio::sync::mpsc::channel(1);
    let job = get(move || {
        let started = started.clone();
        async move {
            let _ = started.send(on_per_core_worker()).await;
            std::future::pending::<&'static str>().await
        }
    });
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "home" }))))
        .shutdown_grace(Duration::from_secs(60))
        .area::<Admin>(|admin| admin.route::<AdminSlow>(crate::Methods::reads(job)).deadline(Duration::from_secs(3600)));
    let app = if per_core { app.per_core() } else { app };
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (_stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    conn.write_all(b"GET /admin/slow HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let on_worker = tokio::time::timeout(Duration::from_secs(5), running.recv()).await.expect("the job runs").unwrap();
    assert_eq!(on_worker, per_core, "the job runs on the selected runtime");
    server.abort();
    assert_eq!(sent_until_closed(&mut conn, "busy").await, "");
}

/// What `client` is sent until its connection closes, which it must within five seconds: well
/// inside the grace the tests below give, so a connection held for the grace fails them.
async fn sent_until_closed(client: &mut tokio::net::TcpStream, who: &str) -> String {
    use tokio::io::AsyncReadExt;
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), client.read_to_end(&mut rest)).await;
    // A connection the server reset is closed too.
    let _ = closed.unwrap_or_else(|_| panic!("{who}: not closed, after {:?}", String::from_utf8_lossy(&rest)));
    String::from_utf8(rest).unwrap()
}

/// Shutdown reaches a connection whose task has woken many times since it began to wait for it
/// (the task polls its wait again only when the wait's own waker has fired, and asks at each
/// wake only whether it has): one idle after its requests closes at once, one that never sent a
/// byte closes at once, and one whose handler is still at work answers, says that it closes, and
/// closes, and only then is the server done. A server that is gone without a shutdown closes all
/// three at once.
#[tokio::test]
async fn shutdown_reaches_a_connection_long_after_its_task_began_to_wait_for_it() {
    long_waiting_connections_hear_of_shutdown(1, false).await;
}

/// The same where `serve` runs, on a runtime of several threads: the word of shutdown is sent
/// from one thread while the connections' tasks are polled on others.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shutdown_reaches_such_a_connection_whose_task_runs_on_another_thread() {
    long_waiting_connections_hear_of_shutdown(8, false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_long_waiting_connections_hear_of_shutdown() {
    long_waiting_connections_hear_of_shutdown(1, true).await;
}

/// `rounds` servers stopped and as many dropped, each with three connections as above.
async fn long_waiting_connections_hear_of_shutdown(rounds: usize, per_core: bool) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const GET: &[u8] = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    for gone in [false, true].repeat(rounds) {
        let (started, mut running) = tokio::sync::mpsc::channel(1);
        let release = std::sync::Arc::new(tokio::sync::Notify::new());
        let slow = get({
            let release = release.clone();
            move || {
                let (started, release) = (started.clone(), release.clone());
                async move {
                    let _ = started.send((on_per_core_worker(), tokio::task::id())).await;
                    release.notified().await;
                    "late"
                }
            }
        });
        let routes = Table::new().route("/", get(|| async { "hi" })).route("/slow", slow);
        // A grace no connection here may be held for: each closes because of what it is doing.
        let app = App::new(Routes::from(routes)).shutdown_grace(Duration::from_secs(60));
        let app = if per_core { app.per_core() } else { app };
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let mut server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        let mut idle = tokio::net::TcpStream::connect(addr).await.unwrap();
        let mut busy = tokio::net::TcpStream::connect(addr).await.unwrap();
        // One still in a worker's queue when shutdown begins is served apart, under the grace. The
        // others are accepted by then, as they are answered.
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let (accepted, taken) = tokio::sync::oneshot::channel();
        crate::app::ACCEPT_WAITERS.lock().unwrap().push((socket.local_addr().unwrap(), accepted));
        let mut silent = socket.connect(addr).await.unwrap();
        tokio::time::timeout(Duration::from_secs(20), taken).await.expect("the silent connection is accepted").unwrap();
        let mut piece = [0u8; 1024];
        for _ in 0..40 {
            for client in [&mut idle, &mut busy] {
                client.write_all(GET).await.unwrap();
                let mut answer = Vec::new();
                while !answer.ends_with(b"hi") {
                    let read = tokio::time::timeout(Duration::from_secs(5), client.read(&mut piece))
                        .await
                        .expect("the server answers")
                        .unwrap();
                    assert!(read > 0, "closed after {:?}", String::from_utf8_lossy(&answer));
                    answer.extend_from_slice(&piece[..read]);
                }
                assert!(answer.starts_with(b"HTTP/1.1 200"), "{:?}", String::from_utf8_lossy(&answer));
            }
        }
        busy.write_all(b"GET /slow HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let (on_worker, busy_task) =
            tokio::time::timeout(Duration::from_secs(5), running.recv()).await.expect("the slow handler runs").unwrap();
        assert_eq!(on_worker, per_core, "the slow handler runs on the selected runtime");
        if gone {
            // The server's future is dropped where it waits, and the word of shutdown with it.
            server.abort();
            for (client, who) in [(&mut idle, "idle"), (&mut silent, "silent"), (&mut busy, "busy")] {
                assert_eq!(sent_until_closed(client, who).await, "", "{who}: closed with nothing more, the server gone");
            }
            continue;
        }
        // Closing other connections does not tell us when this one has seen the notice.
        let (began, draining) = tokio::sync::oneshot::channel();
        crate::app::DRAIN_WAITERS.lock().unwrap().push((busy_task, began));
        stop.send(()).unwrap();
        for (client, who) in [(&mut idle, "idle"), (&mut silent, "silent")] {
            assert_eq!(sent_until_closed(client, who).await, "", "{who}: closed with nothing more");
        }
        tokio::time::timeout(Duration::from_secs(5), draining).await.expect("the busy connection sees shutdown").unwrap();
        let waited = tokio::time::timeout(Duration::from_millis(200), &mut server).await;
        assert!(waited.is_err(), "the server waits for the request still being answered");
        release.notify_one();
        let answer = sent_until_closed(&mut busy, "busy").await;
        assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("late"), "the request in progress is answered: {answer}");
        assert!(answer.contains("\r\nconnection: close\r\n"), "and says its connection closes: {answer}");
        tokio::time::timeout(Duration::from_secs(5), server).await.expect("shutdown ends").unwrap().unwrap();
    }
}

/// A connection hears of shutdown when its task had spent tokio's cooperative budget by the time
/// it first waited for it. A wait the budget puts off leaves its waker with no one: it wakes
/// that waker itself, to be polled again, so the task must poll the wait again when the wait's
/// own waker fires, and not only when the channel has something to say. The step before HTTP
/// spends the budget here, in the poll that ends it.
#[tokio::test]
async fn a_connection_whose_task_had_spent_its_budget_still_hears_of_shutdown() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stepped = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let step = {
        let stepped = stepped.clone();
        move |tcp: tokio::net::TcpStream| {
            let stepped = stepped.clone();
            async move {
                // Never pending: asked before each unit is taken.
                while tokio::task::coop::has_budget_remaining() {
                    tokio::task::coop::consume_budget().await;
                }
                stepped.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok::<_, std::convert::Infallible>((tcp, ()))
            }
        }
    };
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })))).shutdown_grace(Duration::from_secs(60));
    let server = tokio::spawn(crate::app::run(vec![listener], step, app, async {
        let _ = stopped.await;
    }));
    let mut silent = tokio::net::TcpStream::connect(addr).await.unwrap();
    while stepped.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    // Its task has been polled again since, with a budget to read with, and waits for a request.
    tokio::time::sleep(Duration::from_millis(50)).await;
    stop.send(()).unwrap();
    assert_eq!(sent_until_closed(&mut silent, "silent").await, "");
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("shutdown ends").unwrap().unwrap();
}

/// A connection whose step before HTTP ends in the poll shutdown begins in (one accepted as the
/// server stops) is closed at once, whether or not shutdown had begun before its task first
/// waited for it: one that sent nothing gets nothing, and one whose request had arrived is either
/// closed unread or answered in full, never held or cut. Which of the two is not promised, and
/// this test holds neither.
#[tokio::test]
async fn a_connection_whose_step_ends_as_shutdown_begins_is_closed() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stepping = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let release = std::sync::Arc::new(tokio::sync::Notify::new());
    let step = {
        let (stepping, release) = (stepping.clone(), release.clone());
        move |tcp: tokio::net::TcpStream| {
            let (stepping, release) = (stepping.clone(), release.clone());
            async move {
                stepping.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                release.notified().await;
                Ok::<_, std::convert::Infallible>((tcp, ()))
            }
        }
    };
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })))).shutdown_grace(Duration::from_secs(60));
    let server = tokio::spawn(crate::app::run(vec![listener], step, app, {
        let release = release.clone();
        async move {
            let _ = stopped.await;
            // In the poll that begins shutdown, before it does: both steps end, and each task is
            // polled next with shutdown begun (the test's runtime has one thread).
            release.notify_waiters();
        }
    }));
    let mut silent = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut asked = tokio::net::TcpStream::connect(addr).await.unwrap();
    asked.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    while stepping.load(std::sync::atomic::Ordering::SeqCst) < 2 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    // Both steps have been polled, and wait.
    tokio::time::sleep(Duration::from_millis(50)).await;
    stop.send(()).unwrap();
    assert_eq!(sent_until_closed(&mut silent, "silent").await, "");
    let answer = sent_until_closed(&mut asked, "asked").await;
    assert!(
        answer.is_empty() || (answer.starts_with("HTTP/1.1 200") && answer.ends_with("hi")),
        "closed unread or answered in full: {answer}"
    );
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("shutdown ends").unwrap().unwrap();
}

/// `App::send_timeout` holds on a switched connection too: a socket whose client stops reading
/// has its route's write fail with `TimedOut`.
#[tokio::test]
async fn a_switched_connection_is_held_to_the_send_timeout() {
    use crate::upgrade::Upgrade;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (failed, failure) = tokio::sync::mpsc::channel::<std::io::ErrorKind>(1);
    let routes = Table::new().route(
        "/ws",
        get(move |upgrade: Upgrade| {
            let failed = failed.clone();
            async move {
                upgrade.websocket(move |mut stream: crate::upgrade::Stream, _: crate::Signal| async move {
                    let chunk = vec![b'x'; 64 * 1024];
                    loop {
                        if let Err(error) = stream.write_all(&chunk).await {
                            let _ = failed.send(error.kind()).await;
                            return;
                        }
                    }
                })
            }
        }),
    );
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).send_timeout(Duration::from_millis(300));
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        .await
        .unwrap();
    let mut first = [0u8; 12];
    stream.read_exact(&mut first).await.unwrap();
    assert_eq!(&first, b"HTTP/1.1 101");
    // Reads nothing more.
    let mut failure = failure;
    let kind = tokio::time::timeout(Duration::from_secs(5), failure.recv()).await.expect("the route's write fails");
    assert_eq!(kind, Some(std::io::ErrorKind::TimedOut));
    drop(stream);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// `App::max_connections` counts a switched connection for as long as its route holds it: with one
/// allowed, a second connection waits while a WebSocket is open after its `101`, and is served
/// once the WebSocket closes (#1249). A tunnel's case is in
/// `a_connect_tunnel_outlives_the_header_timeout_and_a_refused_connect_does_not`.
#[tokio::test]
async fn a_switched_connection_counts_against_max_connections_until_it_closes() {
    use crate::upgrade::{Switch, Upgrade};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    async fn echo(upgrade: Upgrade) -> crate::Result<Switch> {
        upgrade.websocket(|mut stream: crate::upgrade::Stream, _: crate::Signal| async move {
            let mut buf = [0u8; 64];
            loop {
                match stream.read(&mut buf).await {
                    Ok(0) | Err(_) => return,
                    Ok(n) if stream.write_all(&buf[..n]).await.is_err() => return,
                    Ok(_) => {}
                }
            }
        })
    }
    let routes = Table::new().route("/ws", get(echo)).route("/", get(|| async { "hi" }));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).max_connections(1);
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
    socket
        .write_all(b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        .await
        .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(socket.read_u8().await.expect("the switch's head"));
    }
    assert!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
    // An echo shows the route holds the socket.
    let mut echoed = [0u8; 4];
    socket.write_all(b"ping").await.unwrap();
    socket.read_exact(&mut echoed).await.unwrap();
    assert_eq!(&echoed, b"ping");

    let second = tokio::spawn(raw_get(addr, "/", ""));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!second.is_finished(), "a second connection waits while a WebSocket is open");
    socket.write_all(b"pong").await.unwrap();
    socket.read_exact(&mut echoed).await.unwrap();
    assert_eq!(&echoed, b"pong", "the WebSocket is still open");
    drop(socket);
    let answer = tokio::time::timeout(Duration::from_secs(3), second).await.expect("served once the WebSocket closes").unwrap();
    assert!(answer.ends_with("hi"), "{answer}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A switched connection counts until its route drops the socket, not until the client closes
/// it: a route that returns after one echo gives its place back while the client still holds its
/// TCP connection open, and the next connection is served (#1249).
#[tokio::test]
async fn a_switched_connection_stops_counting_when_its_route_drops_the_socket() {
    use crate::upgrade::{Switch, Upgrade};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    async fn once(upgrade: Upgrade) -> crate::Result<Switch> {
        upgrade.websocket(|mut stream: crate::upgrade::Stream, _: crate::Signal| async move {
            let mut buf = [0u8; 4];
            if stream.read_exact(&mut buf).await.is_ok() {
                let _ = stream.write_all(&buf).await;
            }
        })
    }
    let routes = Table::new().route("/ws", get(once)).route("/", get(|| async { "hi" }));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).max_connections(1);
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
    socket
        .write_all(b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        .await
        .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(socket.read_u8().await.expect("the switch's head"));
    }
    assert!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
    socket.write_all(b"ping").await.unwrap();
    let mut echoed = [0u8; 4];
    socket.read_exact(&mut echoed).await.unwrap();
    assert_eq!(&echoed, b"ping");
    // The route has returned and dropped its stream; the client keeps its end open.
    let answer = tokio::time::timeout(Duration::from_secs(3), raw_get(addr, "/", ""))
        .await
        .expect("served once the route dropped the socket, with the client's end still open");
    assert!(answer.ends_with("hi"), "{answer}");
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), socket.read_to_end(&mut rest)).await;
    assert!(matches!(closed, Ok(Ok(0))), "the server closed its end when the route dropped it: {closed:?}");
    drop(socket);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Over `corten::serve_wrapped`, a connection that switches after its step holds its place under
/// `App::max_connections` as a plain one does: the next connection waits while the WebSocket is
/// open and is served once it closes (#1249).
#[tokio::test]
async fn a_switched_connection_after_a_step_counts_against_max_connections() {
    use crate::upgrade::{Switch, Upgrade};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // A stand-in for a handshake: the client sends "hello\n" first.
    async fn hello(mut tcp: tokio::net::TcpStream) -> std::io::Result<(tokio::net::TcpStream, ())> {
        let mut greeting = [0u8; 6];
        tcp.read_exact(&mut greeting).await?;
        match &greeting {
            b"hello\n" => Ok((tcp, ())),
            _ => Err(std::io::Error::other("not a greeting")),
        }
    }
    async fn hold(upgrade: Upgrade) -> crate::Result<Switch> {
        upgrade.websocket(|mut stream: crate::upgrade::Stream, _: crate::Signal| async move {
            let mut buf = [0u8; 64];
            while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {}
        })
    }
    let routes = Table::new().route("/ws", get(hold)).route("/", get(|| async { "hi" }));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).max_connections(1);
    let server = tokio::spawn(crate::app::run(listeners, hello, app, async {
        let _ = stopped.await;
    }));
    let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
    socket
        .write_all(b"hello\nGET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        .await
        .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(socket.read_u8().await.expect("the switch's head"));
    }
    assert!(head.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
    let second = tokio::spawn(async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"hello\nGET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        answer
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!second.is_finished(), "a second connection waits while a WebSocket after a step is open");
    drop(socket);
    let answer = tokio::time::timeout(Duration::from_secs(3), second).await.expect("served once the WebSocket closes").unwrap();
    assert!(answer.ends_with("hi"), "{answer}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[tokio::test]
async fn handed_off_work_observes_process_drain() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn open(addr: std::net::SocketAddr, request: &[u8], status: &[u8]) -> tokio::net::TcpStream {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(request).await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(stream.read_u8().await.unwrap());
        }
        assert!(head.starts_with(status), "{head:?}");
        stream
    }

    // Draining is process-wide. Keep this check in an isolated test child.
    const CHILD: &str = "CORTEN_TEST_HANDOFF_DRAIN_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = tokio::time::timeout(
            Duration::from_secs(15),
            tokio::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::server::handed_off_work_observes_process_drain"])
                .env(CHILD, "1")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .expect("handoff shutdown test child settled")
        .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    const CONNECT: &[u8] = b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n";
    const EARLY: &[u8] = b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\nx-return: yes\r\n\r\n";
    struct Lookup(bool);
    let (started, mut starts) = tokio::sync::mpsc::unbounded_channel();
    let (ended, mut ends) = tokio::sync::mpsc::unbounded_channel();
    const WS: &[u8] = b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
    let (switched, mut switches) = tokio::sync::mpsc::unbounded_channel();
    let routes = Table::new().route(
        "/ws",
        get(move |upgrade: crate::upgrade::Upgrade| {
            let switched = switched.clone();
            async move {
                upgrade.websocket(move |_stream, signal| async move {
                    let retained = signal.clone();
                    let (check, after_drain) = tokio::sync::oneshot::channel::<()>();
                    let task = tokio::spawn(async move {
                        after_drain.await.unwrap();
                        retained.reason()
                    });
                    switched.send((signal.reason(), check, task)).unwrap();
                })
            }
        }),
    );
    let tunnel = move |connect: crate::upgrade::Connect, headers: http::HeaderMap| {
        let (started, ended) = (started.clone(), ended.clone());
        async move {
            let deny = headers.contains_key("x-refuse");
            let early = headers.contains_key("x-return");
            let mut answer = connect
                .tunnel(move |mut stream, signal| async move {
                    // Caller lookups use this same typed slot. Two handoffs must not share it.
                    let value = signal.found::<Lookup>().get_or_init(|| async { Lookup(early) }).await.0;
                    started.send((deny, value, signal.reason(), signal.clone())).unwrap();
                    if early {
                        return;
                    }
                    let reason = signal.aborted().await;
                    stream.shutdown().await.unwrap();
                    ended.send(reason).unwrap();
                })
                .into_response();
            if deny {
                *answer.status_mut() = StatusCode::FORBIDDEN;
            }
            answer
        }
    };
    let app = App::new(Routes::from(routes)).connect(tunnel, ());
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));

    let mut refused = tokio::net::TcpStream::connect(addr).await.unwrap();
    refused.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\nx-refuse: yes\r\n\r\n").await.unwrap();
    let mut refusal = String::new();
    refused.read_to_string(&mut refusal).await.unwrap();
    assert!(refusal.starts_with("HTTP/1.1 403"), "{refusal:?}");

    let mut ws = open(addr, WS, b"HTTP/1.1 101").await;
    let (before, check, task) = switches.recv().await.unwrap();
    assert_eq!(before, None);
    assert_eq!(ws.read(&mut [0]).await.unwrap(), 0, "switch callback returned before drain");
    let mut early = open(addr, EARLY, b"HTTP/1.1 200").await;
    let (denied, value, reason, retained) = starts.recv().await.unwrap();
    assert!(!denied, "refused CONNECT must not start");
    assert_eq!((value, reason), (true, None));
    assert_eq!(early.read(&mut [0]).await.unwrap(), 0, "early callback returned");
    assert!(!retained.is_aborted(), "returning is not process drain");
    let mut stream = open(addr, CONNECT, b"HTTP/1.1 200").await;
    let (denied, value, reason, _) = starts.recv().await.unwrap();
    assert!(!denied, "refused CONNECT must not start");
    assert!(!value, "separate callbacks must not share their lookup state");
    assert_eq!(reason, None);

    crate::shutdown();
    crate::shutdown_signal().await;
    check.send(()).unwrap();
    assert_eq!(task.await.unwrap(), Some(crate::Abort::Shutdown), "retained switch signal observes drain");
    assert_eq!(ends.recv().await, Some(crate::Abort::Shutdown));
    assert_eq!(stream.read(&mut [0]).await.unwrap(), 0);
    assert_eq!(retained.reason(), Some(crate::Abort::Shutdown), "retained tunnel signal observes drain");
    assert!(retained.is_aborted());
    assert_eq!(retained.aborted().await, crate::Abort::Shutdown);
    // The test owns the server's stop future, so it can force a handoff after process drain.
    // Both drain and this non-yielding callback are ready on its first poll.
    let mut ws = open(addr, WS, b"HTTP/1.1 101").await;
    let (at_start, check, task) = switches.recv().await.unwrap();
    assert_eq!(at_start, Some(crate::Abort::Shutdown));
    check.send(()).unwrap();
    assert_eq!(task.await.unwrap(), at_start);
    assert_eq!(ws.read(&mut [0]).await.unwrap(), 0);
    let mut late = open(addr, CONNECT, b"HTTP/1.1 200").await;
    let (denied, value, reason, _) = starts.recv().await.unwrap();
    assert_eq!((denied, value, reason), (false, false, Some(crate::Abort::Shutdown)));
    assert_eq!(ends.recv().await, Some(crate::Abort::Shutdown));
    assert_eq!(late.read(&mut [0]).await.unwrap(), 0);
    assert!(starts.try_recv().is_err(), "only the successful CONNECT started");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// An app served with a stop of the test's own, so the server stops with no process drain, whose
/// switch and tunnel callbacks say how their `Signal` began and ended and hold their socket until
/// the test lets go of it.
mod own_stop {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::{mpsc, oneshot};

    pub(super) const WS: &[u8] = b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
    pub(super) const CONNECT: &[u8] = b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n";
    pub(super) const WAIT: Duration = Duration::from_secs(5);
    /// Longer than any wait here: a server that returned sooner did not wait for a callback.
    pub(super) const GRACE: Duration = Duration::from_secs(60);

    /// A callback that started: its signal's reason then, a clone of the signal, kept after the
    /// callback has returned, and what lets the callback drop its socket.
    pub(super) struct Started {
        pub(super) at_start: Option<crate::Abort>,
        pub(super) kept: crate::Signal,
        pub(super) release: oneshot::Sender<()>,
    }

    pub(super) struct Served {
        pub(super) addr: std::net::SocketAddr,
        stop: Option<oneshot::Sender<()>>,
        pub(super) server: tokio::task::JoinHandle<std::io::Result<()>>,
        pub(super) started: mpsc::UnboundedReceiver<Started>,
        /// What each callback's wait on its signal ended with.
        pub(super) ended: mpsc::UnboundedReceiver<crate::Abort>,
        /// Lets one handler, held before it answers, make its switch or accept its tunnel.
        pub(super) answer: Arc<tokio::sync::Semaphore>,
        /// A handler is being held.
        pub(super) held: mpsc::UnboundedReceiver<()>,
    }

    impl Served {
        /// Resolves the server's `stop` future; the process does not drain.
        pub(super) fn stop(&mut self) {
            self.stop.take().expect("stopped once").send(()).unwrap();
        }
    }

    pub(super) async fn work(
        stream: crate::upgrade::Stream,
        signal: crate::Signal,
        started: mpsc::UnboundedSender<Started>,
        ended: mpsc::UnboundedSender<crate::Abort>,
    ) {
        let (release, released) = oneshot::channel();
        started.send(Started { at_start: signal.reason(), kept: signal.clone(), release }).unwrap();
        let reason = signal.aborted().await;
        drop(signal);
        let _ = ended.send(reason);
        let _ = released.await;
        drop(stream);
    }

    /// How a test's app is served.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub(super) enum By {
        /// As `serve` does, with a stop of the test's own (`app::run`).
        Run,
        /// The public way to the same: `app.server().serve_on(listeners, app, stop)`.
        Server,
        /// Its router taken out of it, on that same server.
        Bare,
        /// That router as a tower service there, as it is inside a service of the program's own.
        Tower,
    }

    /// With `hold`, a handler waits for a permit of `Served::answer` before it answers.
    pub(super) async fn serve(per_core: bool, hold: bool, settings: impl FnOnce(App) -> App) -> Served {
        serve_by(By::Run, per_core, hold, settings).await
    }

    pub(super) async fn serve_by(by: By, per_core: bool, hold: bool, settings: impl FnOnce(App) -> App) -> Served {
        let (started, starts) = mpsc::unbounded_channel();
        let (ended, ends) = mpsc::unbounded_channel();
        let (holding, held) = mpsc::unbounded_channel();
        let answer = Arc::new(tokio::sync::Semaphore::new(if hold { 0 } else { tokio::sync::Semaphore::MAX_PERMITS }));
        let gate = {
            let answer = answer.clone();
            move || {
                let (answer, holding) = (answer.clone(), holding.clone());
                async move {
                    let _ = holding.send(());
                    answer.acquire().await.unwrap().forget();
                }
            }
        };
        let routes = Table::new().route("/", get(|| async { "hi" })).route(
            "/ws",
            get({
                let (started, ended, gate) = (started.clone(), ended.clone(), gate.clone());
                move |upgrade: crate::upgrade::Upgrade| {
                    let (started, ended, gate) = (started.clone(), ended.clone(), gate.clone());
                    async move {
                        gate().await;
                        upgrade.websocket(move |stream, signal| work(stream, signal, started, ended))
                    }
                }
            }),
        );
        let app = App::new(Routes::from(routes)).shutdown_grace(GRACE).connect(
            move |connect: crate::upgrade::Connect| {
                let (started, ended, gate) = (started.clone(), ended.clone(), gate.clone());
                async move {
                    gate().await;
                    connect.tunnel(move |stream, signal| work(stream, signal, started, ended))
                }
            },
            (),
        );
        let app = settings(if per_core { app.per_core() } else { app });
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let server = match by {
            By::Run => tokio::spawn(crate::app::run(listeners, crate::app::plain, app, stopped)),
            By::Server => tokio::spawn(app.server().serve_on(listeners, app, stopped)),
            By::Bare | By::Tower => {
                let (server, router) = (app.server(), app.router());
                if by == By::Bare {
                    tokio::spawn(server.serve_on(listeners, router, stopped))
                } else {
                    let service = tower::ServiceExt::map_err(router, std::convert::Infallible::from);
                    tokio::spawn(server.serve_on(listeners, service, stopped))
                }
            }
        };
        Served { addr, stop: Some(stop), server, started: starts, ended: ends, answer, held }
    }

    pub(super) async fn send(addr: std::net::SocketAddr, request: &[u8]) -> tokio::net::TcpStream {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(request).await.unwrap();
        stream
    }

    pub(super) async fn head(stream: &mut tokio::net::TcpStream, status: &[u8]) {
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(tokio::time::timeout(WAIT, stream.read_u8()).await.expect("an answer's head").unwrap());
        }
        assert!(head.starts_with(status), "{}", String::from_utf8_lossy(&head));
    }

    /// A WebSocket and a tunnel on `served`, with what their callbacks reported at their start.
    pub(super) async fn open(served: &mut Served) -> [(tokio::net::TcpStream, Started); 2] {
        let switched = open_switch(served).await;
        let mut tunnel = send(served.addr, CONNECT).await;
        head(&mut tunnel, b"HTTP/1.1 200").await;
        let tunnelled = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the tunnel's callback").unwrap();
        [switched, (tunnel, tunnelled)]
    }

    /// The WebSocket alone, for a server that opens no tunnel.
    pub(super) async fn open_switch(served: &mut Served) -> (tokio::net::TcpStream, Started) {
        let mut ws = send(served.addr, WS).await;
        head(&mut ws, b"HTTP/1.1 101").await;
        let switch = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the switch's callback").unwrap();
        (ws, switch)
    }

    pub(super) fn untold(served: &mut Served, work: &[(tokio::net::TcpStream, Started)], who: &str) {
        for (_, started) in work {
            assert_eq!((started.at_start, started.kept.reason(), started.kept.is_aborted()), (None, None, false), "{who}");
        }
        assert!(served.ended.try_recv().is_err(), "{who}: no callback's wait has ended");
    }

    /// Both callbacks' waits ended with `Shutdown`, and so do their kept clones, asked now.
    pub(super) async fn told(served: &mut Served, work: &[(tokio::net::TcpStream, Started)], who: &str) {
        for _ in work {
            let ended = tokio::time::timeout(WAIT, served.ended.recv()).await;
            assert_eq!(ended.unwrap_or_else(|_| panic!("{who}: a callback was not told")), Some(crate::Abort::Shutdown), "{who}");
        }
        for (_, started) in work {
            assert_eq!((started.kept.reason(), started.kept.is_aborted()), (Some(crate::Abort::Shutdown), true), "{who}");
            assert_eq!(tokio::time::timeout(WAIT, started.kept.aborted()).await.ok(), Some(crate::Abort::Shutdown), "{who}");
        }
    }

    /// The callbacks still hold their sockets, and each closes once its callback drops it.
    pub(super) async fn closes_when_dropped(work: impl IntoIterator<Item = (tokio::net::TcpStream, Started)>, who: &str) {
        for (mut socket, started) in work {
            let open = tokio::time::timeout(Duration::from_millis(100), socket.read(&mut [0])).await;
            assert!(open.is_err(), "{who}: the callback holds its socket: {open:?}");
            started.release.send(()).unwrap();
            let closed = tokio::time::timeout(WAIT, socket.read(&mut [0])).await;
            assert!(matches!(closed, Ok(Ok(0))), "{who}: the socket closes when the callback drops it: {closed:?}");
        }
    }

    /// The threads of this process that tick a server's clock.
    #[cfg(target_os = "linux")]
    pub(super) fn clock_threads() -> usize {
        std::fs::read_dir("/proc/self/task")
            .unwrap()
            .filter_map(Result::ok)
            .filter(|task| std::fs::read_to_string(task.path().join("comm")).is_ok_and(|name| name.trim() == "corten-clock"))
            .count()
    }
}

/// A server that stops while the process goes on tells the work it handed sockets to: with no
/// process drain, each callback's `Signal` aborts with `Abort::Shutdown`, for code that waits on
/// it and for a clone asked after the server has returned. The server returns inside its grace
/// without the callbacks, which still hold their sockets; each socket closes when its callback
/// drops it. A second server in the process that has not stopped leaves its own callbacks'
/// signals as they were, until it stops in turn
/// ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
#[tokio::test]
async fn a_stopped_server_tells_the_work_it_handed_off() {
    a_stopped_server_tells_its_handed_off_work(false, true).await;
}

/// The reference connection, hyper's, is given its server's stop as Corten's own is, so the
/// tests that hold the two connections equal compare the same signal: its work is not told
/// before the stop, and is told at it.
#[tokio::test]
async fn the_reference_connection_tells_the_work_it_handed_off() {
    a_stopped_server_tells_its_handed_off_work(false, false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_a_stopped_server_tells_the_work_it_handed_off() {
    a_stopped_server_tells_its_handed_off_work(true, true).await;
}

async fn a_stopped_server_tells_its_handed_off_work(per_core: bool, native: bool) {
    use own_stop::*;
    let served = || serve(per_core, false, move |app| app.test_connection(native));
    let (mut first, mut second) = (served().await, served().await);
    let (work, others) = (open(&mut first).await, open(&mut second).await);
    untold(&mut first, &work, "before the stop");
    let began = std::time::Instant::now();
    first.stop();
    tokio::time::timeout(WAIT, &mut first.server).await.expect("the server returns without its callbacks").unwrap().unwrap();
    assert!(began.elapsed() < GRACE);
    told(&mut first, &work, "the stopped server").await;
    untold(&mut second, &others, "the server that has not stopped");
    closes_when_dropped(work, "after the server returned").await;
    // The second still serves, and its callbacks are told when it stops.
    assert!(raw_get(second.addr, "/", "").await.ends_with("hi"));
    untold(&mut second, &others, "the server that has not stopped, after the first's sockets closed");
    second.stop();
    tokio::time::timeout(WAIT, &mut second.server).await.expect("the second server returns").unwrap().unwrap();
    told(&mut second, &others, "the second server").await;
    closes_when_dropped(others, "after the second server returned").await;
}

/// A server whose serving future is dropped without a stop tells its handed-off work as a stop
/// does, and a second server's is left as it was.
#[tokio::test]
async fn a_dropped_server_tells_the_work_it_handed_off() {
    a_dropped_server_tells_its_handed_off_work(false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_a_dropped_server_tells_the_work_it_handed_off() {
    a_dropped_server_tells_its_handed_off_work(true).await;
}

async fn a_dropped_server_tells_its_handed_off_work(per_core: bool) {
    use own_stop::*;
    let (mut first, mut second) = (serve(per_core, false, |app| app).await, serve(per_core, false, |app| app).await);
    let (work, others) = (open(&mut first).await, open(&mut second).await);
    untold(&mut first, &work, "before the drop");
    first.server.abort();
    assert!((&mut first.server).await.unwrap_err().is_cancelled());
    told(&mut first, &work, "the dropped server").await;
    untold(&mut second, &others, "the server that was not dropped");
    closes_when_dropped(work, "after the server was dropped").await;
    second.stop();
    tokio::time::timeout(WAIT, &mut second.server).await.expect("the second server returns").unwrap().unwrap();
}

/// A switch or a tunnel committed while its server drains still starts, with a `Signal` that has
/// aborted already: the request was in progress when the stop came, the drain let it finish, and
/// its answer handed the socket off. The connection's task had heard the closing before the
/// handoff, so its receiver had seen it and shows no change; the connection says so itself
/// (`Offered::stopping`), and the work is given a signal that has aborted.
#[tokio::test]
async fn work_handed_off_while_its_server_drains_starts_aborted() {
    handed_off_during_the_drain(false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_work_handed_off_while_its_server_drains_starts_aborted() {
    handed_off_during_the_drain(true).await;
}

async fn handed_off_during_the_drain(per_core: bool) {
    use own_stop::*;
    use tokio::io::AsyncReadExt;
    let mut served = serve(per_core, true, |app| app).await;
    let (mut ws, mut tunnel) = (send(served.addr, WS).await, send(served.addr, CONNECT).await);
    for _ in 0..2 {
        tokio::time::timeout(WAIT, served.held.recv()).await.expect("both handlers are held").unwrap();
    }
    served.stop();
    // The server tells its connections of the stop before it stops listening, so a connection
    // refused shows the drain has begun.
    let refused = async {
        while tokio::net::TcpStream::connect(served.addr).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WAIT, refused).await.expect("the stopped server stops listening");
    assert!(!served.server.is_finished(), "the drain waits for the two requests in progress");
    served.answer.add_permits(2);
    head(&mut ws, b"HTTP/1.1 101").await;
    head(&mut tunnel, b"HTTP/1.1 200").await;
    // The two callbacks start in either order, so a socket here is not paired with its own.
    let mut work = Vec::new();
    for socket in [ws, tunnel] {
        let started = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the work still starts").unwrap();
        assert_eq!(started.at_start, Some(crate::Abort::Shutdown));
        work.push((socket, started));
    }
    told(&mut served, &work, "handed off during the drain").await;
    tokio::time::timeout(WAIT, &mut served.server).await.expect("the server returns once both have handed off").unwrap().unwrap();
    let mut sockets = Vec::new();
    for (socket, started) in work {
        started.release.send(()).unwrap();
        sockets.push(socket);
    }
    for mut socket in sockets {
        let closed = tokio::time::timeout(WAIT, socket.read(&mut [0])).await;
        assert!(matches!(closed, Ok(Ok(0))), "{closed:?}");
    }
}

/// A switch on a request whose body the handler leaves unread, on a server that is not stopping,
/// either starts with a signal that has not aborted or is refused and starts nothing. The
/// connection tells its work that the stop has begun by the flag that closes it after its answer
/// (`unkept`), which a body left unread sets too; that never reaches a committed switch, since
/// a connection such a body ends commits none. A body the connection has whole and reads past
/// leaves the switch to be committed (101); one too long to read past, or not all there, ends
/// the connection, and its switch is refused (400). The two CONNECT cases are refused for their
/// framing, before any of that (`upgrade::tunnel_framing`: a CONNECT has no content), so they
/// never reach the condition on a connection that has ended, and no tunnel follows an unread body.
#[tokio::test]
async fn a_switch_with_an_unread_body_starts_unaborted_or_is_refused() {
    use own_stop::*;
    use tokio::io::AsyncReadExt;
    let ws = String::from_utf8_lossy(WS).into_owned();
    let connect = String::from_utf8_lossy(CONNECT).into_owned();
    for (request, fields, body, expected) in [
        (&ws, "content-length: 4\r\n", "body".to_owned(), "HTTP/1.1 101"),
        (&ws, "content-length: 60000\r\n", "x".repeat(60000), "HTTP/1.1 400"),
        (&ws, "content-length: 4\r\n", "bo".to_owned(), "HTTP/1.1 400"),
        (&ws, "content-length: 200000\r\n", "x".repeat(70000), "HTTP/1.1 400"),
        (&ws, "transfer-encoding: chunked\r\n", "4\r\nbody\r\n0\r\n\r\n".to_owned(), "HTTP/1.1 101"),
        (&ws, "transfer-encoding: chunked\r\n", "4\r\nbody\r\n".to_owned(), "HTTP/1.1 400"),
        (&connect, "content-length: 4\r\n", "body".to_owned(), "HTTP/1.1 400"),
        (&connect, "content-length: 60000\r\n", "x".repeat(60000), "HTTP/1.1 400"),
    ] {
        let case = format!("{} with {fields:?} and {} bytes sent", &request[..request.find(' ').unwrap()], body.len());
        let mut served = serve(false, false, |app| app).await;
        let asked = request.replace("\r\n\r\n", &format!("\r\n{fields}\r\n")) + &body;
        let mut socket = send(served.addr, asked.as_bytes()).await;
        let mut status = [0; 12];
        let answered = tokio::time::timeout(WAIT, socket.read_exact(&mut status)).await;
        assert!(matches!(answered, Ok(Ok(_))), "{case}: no answer: {answered:?}");
        assert_eq!(String::from_utf8_lossy(&status), expected, "{case}");
        if expected.ends_with("101") {
            let work = tokio::time::timeout(WAIT, served.started.recv())
                .await
                .unwrap_or_else(|_| panic!("{case}: no callback"))
                .unwrap();
            assert_eq!((work.at_start, work.kept.reason(), work.kept.is_aborted()), (None, None, false), "{case}");
            assert!(served.ended.try_recv().is_err(), "{case}: the callback's wait has not ended");
        } else {
            // A refusal drops the offer before its answer is written, so nothing starts after it.
            assert!(served.started.try_recv().is_err(), "{case}: refused, so nothing starts");
        }
        served.server.abort();
    }
}
/// A connection taken from a worker's queue at shutdown hears of the stop only at the grace, so
/// that its request is read and answered. A switch it makes is committed all the same, and its
/// work is told at its start, not at the grace: the server has been stopping since before it
/// took the connection. Both workers are blocked, so the two upgrades wait in a queue.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_connection_taken_at_shutdown_hands_off_work_that_starts_aborted() {
    use crate::app::{bind, plain, prepare_owned_tcp, serve_per_core, Connections, Drain, WorkerPool};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::{io::AsyncReadExt, sync::mpsc, time::timeout};

    let pool = WorkerPool::start(2, |_| WorkerPool::runtime()).unwrap();
    let listeners = bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (blocking, mut began) = mpsc::unbounded_channel();
    let released = Arc::new(AtomicBool::new(false));
    let (started, mut starts) = mpsc::unbounded_channel();
    let (ended, mut ends) = mpsc::unbounded_channel();
    let routes = Table::new()
        .route(
            "/block",
            get({
                let released = released.clone();
                move || {
                    let (blocking, released) = (blocking.clone(), released.clone());
                    async move {
                        let _ = blocking.send(std::thread::current().name().unwrap().to_owned());
                        while !released.load(Ordering::Acquire) {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        "released"
                    }
                }
            }),
        )
        .route(
            "/ws",
            get(move |upgrade: crate::upgrade::Upgrade| {
                let (started, ended) = (started.clone(), ended.clone());
                async move { upgrade.websocket(move |stream, signal| own_stop::work(stream, signal, started, ended)) }
            }),
        );
    // A grace no wait here reaches: work told inside `own_stop::WAIT` was not told at the grace.
    let (grace, most) = (Duration::from_secs(30), Duration::from_secs(60));
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let handles = pool.handles.clone();
    let mut server = tokio::spawn(serve_per_core(
        listeners,
        plain,
        App::new(Routes::from(routes)).router(),
        Connections {
            drain: Drain { grace, most, each: false },
            sockets: Some(true),
            header_timeout: None,
            ..Connections::default()
        },
        async {
            let _ = stopped.await;
        },
        |_| Ok(handles),
        prepare_owned_tcp,
    ));
    let mut blockers = Vec::new();
    let mut blocked = std::collections::BTreeSet::new();
    while blocked.len() < 2 {
        assert!(blockers.len() < 64, "both workers took a blocking request");
        blockers.push(own_stop::send(addr, b"GET /block HTTP/1.1\r\nhost: localhost\r\n\r\n").await);
        if let Ok(worker) = timeout(Duration::from_millis(200), began.recv()).await {
            blocked.insert(worker.unwrap());
        }
    }
    let mut waiting = Vec::new();
    for _ in 0..2 {
        waiting.push(timeout(PER_CORE_WAIT, own_stop::send(addr, own_stop::WS)).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(starts.try_recv().is_err(), "no worker is free to take an upgrade");
    stop.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    released.store(true, Ordering::Release);
    let mut work = Vec::new();
    for socket in &mut waiting {
        own_stop::head(socket, b"HTTP/1.1 101").await;
        let begun = timeout(own_stop::WAIT, starts.recv()).await.expect("the taken connection's work starts").unwrap();
        assert_eq!((begun.at_start, begun.kept.is_aborted()), (Some(crate::Abort::Shutdown), true));
        assert_eq!(timeout(own_stop::WAIT, ends.recv()).await.expect("its wait ends"), Some(crate::Abort::Shutdown));
        work.push(begun);
    }
    for mut blocker in blockers {
        let mut answer = Vec::new();
        let _ = timeout(PER_CORE_WAIT, blocker.read_to_end(&mut answer)).await;
    }
    timeout(own_stop::WAIT, &mut server).await.expect("the server returns without the callbacks, inside its grace").unwrap();
    for begun in work {
        begun.release.send(()).unwrap();
    }
    for mut socket in waiting {
        let closed = timeout(own_stop::WAIT, socket.read(&mut [0])).await;
        assert!(matches!(closed, Ok(Ok(0))), "{closed:?}");
    }
}

/// What a stopped server leaves with a callback that still holds its socket is the socket's
/// alone: the thread of the server's clock ends once the callback drops the stream, though a
/// clone of its `Signal`, which keeps the server's stop, is still held. The stream is one value
/// with the socket, its place under `App::max_connections` and its watch on the clock, so the
/// socket's close (`a_stopped_server_tells_the_work_it_handed_off`) is the permit's release too.
/// In a process of its own: other tests' servers have clocks.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_stopped_servers_clock_ends_when_its_handed_off_socket_is_dropped() {
    const TEST: &str = "tests::server::a_stopped_servers_clock_ends_when_its_handed_off_socket_is_dropped";
    a_stopped_servers_clock_ends(own_stop::By::Run, TEST).await;
}

/// The same for the switch a router inside a tower service made.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_stopped_tower_servers_clock_ends_when_its_switched_socket_is_dropped() {
    const TEST: &str = "tests::server::a_stopped_tower_servers_clock_ends_when_its_switched_socket_is_dropped";
    a_stopped_servers_clock_ends(own_stop::By::Tower, TEST).await;
}

#[cfg(target_os = "linux")]
async fn a_stopped_servers_clock_ends(by: own_stop::By, test: &str) {
    use own_stop::*;
    const CHILD: &str = "CORTEN_TEST_HANDOFF_CLOCK_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = tokio::time::timeout(
            Duration::from_secs(30),
            tokio::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", test])
                .env(CHILD, "1")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .expect("the test's child settled")
        .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    assert_eq!(clock_threads(), 0);
    // A new thread has its parent's name until it first runs, and an old one ends at its next tick.
    let clocks = |expected: usize| async move {
        while clock_threads() != expected {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    // A tick every 100 ms.
    let quick = |app: App| app.header_timeout(Duration::from_secs(1)).max_connections(4);
    let mut served = serve_by(by, false, false, quick).await;
    let work = if by == By::Tower { vec![open_switch(&mut served).await] } else { open(&mut served).await.into() };
    tokio::time::timeout(WAIT, clocks(1)).await.expect("the server's clock has a thread");
    served.stop();
    tokio::time::timeout(WAIT, &mut served.server).await.expect("the server returns").unwrap().unwrap();
    told(&mut served, &work, "the stopped server").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(clock_threads(), 1, "the sockets the callbacks hold are still watched");
    let kept: Vec<_> = work.iter().map(|(_, started)| started.kept.clone()).collect();
    closes_when_dropped(work, "after the server returned").await;
    tokio::time::timeout(WAIT, clocks(0)).await.expect("the clock's thread ends with the last watched socket");
    assert!(kept.iter().all(crate::Signal::is_aborted));
}

/// A `2xx` to `CONNECT` switches the connection to a tunnel, as a `101` does, so
/// `App::header_timeout` no longer bounds it: a tunnel carrying bytes both ways stays open past
/// twice the timeout, and so does one where neither side sends (its idle time is the route's), and
/// `App::send_timeout` still ends a write its client makes no room for. The tunnel still counts
/// against `App::max_connections`: with one allowed, the next connection waits while it is open
/// and is served once it closes (#1249).
/// A refused `CONNECT` sends its 403 and closes the connection (RFC 9931 section 8).
#[tokio::test]
async fn a_connect_tunnel_outlives_the_header_timeout_and_a_refused_connect_closes() {
    use std::time::{Duration, Instant};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (failed, mut failure) = tokio::sync::mpsc::channel::<std::io::ErrorKind>(1);
    let tunnel = move |connect: crate::upgrade::Connect, headers: http::HeaderMap| {
        let failed = failed.clone();
        async move {
            if headers.contains_key("x-refuse") {
                return Err(Error::status(StatusCode::FORBIDDEN));
            }
            let flood = headers.contains_key("x-flood");
            connect.tunnel(move |mut io, _| async move {
                if flood {
                    let chunk = vec![b'x'; 64 * 1024];
                    loop {
                        if let Err(error) = io.write_all(&chunk).await {
                            let _ = failed.send(error.kind()).await;
                            return;
                        }
                    }
                }
                // Relays the client's bytes back to it.
                let mut buf = [0u8; 64];
                loop {
                    match io.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) if io.write_all(&buf[..n]).await.is_err() => return,
                        Ok(_) => {}
                    }
                }
            })
        }
    };
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let timeout = Duration::from_millis(600);
    let app = App::new(Routes::new())
        .connect(tunnel, ())
        .header_timeout(timeout)
        .send_timeout(Duration::from_millis(300))
        .max_connections(1);
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    // The answer's head, a byte at a time so nothing after it is taken.
    async fn head(stream: &mut tokio::net::TcpStream) -> String {
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(stream.read_u8().await.expect("an answer's head"));
        }
        String::from_utf8(head).unwrap()
    }

    let mut tunnel = tokio::net::TcpStream::connect(addr).await.unwrap();
    tunnel.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let answer = head(&mut tunnel).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let opened = Instant::now();
    let mut sent = 0u32;
    while opened.elapsed() < timeout * 5 / 2 {
        let ping = format!("ping {sent}\n");
        tunnel.write_all(ping.as_bytes()).await.unwrap();
        let mut echo = vec![0u8; ping.len()];
        let read = tokio::time::timeout(Duration::from_secs(3), tunnel.read_exact(&mut echo)).await;
        match read {
            Ok(Ok(_)) => assert_eq!(echo, ping.as_bytes()),
            Ok(Err(error)) => panic!("the tunnel closed {:?} after it opened: {error}", opened.elapsed()),
            Err(_) => panic!("no echo {:?} after the tunnel opened", opened.elapsed()),
        }
        sent += 1;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Then neither side sends for longer than twice the timeout, and the tunnel still relays.
    tokio::time::sleep(timeout * 5 / 2).await;
    tunnel.write_all(b"after a quiet spell\n").await.unwrap();
    let mut echo = [0u8; 20];
    let read = tokio::time::timeout(Duration::from_secs(3), tunnel.read_exact(&mut echo)).await;
    assert!(matches!(read, Ok(Ok(_))), "an idle tunnel is held past the header timeout: {read:?}");
    assert_eq!(&echo, b"after a quiet spell\n");

    // With one connection allowed, the next waits in the listener's queue while the tunnel is
    // open, and is served once the tunnel closes (#1249). Nothing of its answer has arrived, so
    // dropping the first read takes nothing.
    let mut flood = tokio::net::TcpStream::connect(addr).await.unwrap();
    flood.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\nx-flood: 1\r\n\r\n").await.unwrap();
    let waited = tokio::time::timeout(Duration::from_millis(300), head(&mut flood)).await;
    assert!(waited.is_err(), "a second connection waits while a tunnel is open: {waited:?}");
    drop(tunnel);
    let answer = tokio::time::timeout(Duration::from_secs(3), head(&mut flood)).await.expect("served once the tunnel closes");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    // The send timeout on a tunnel, which held before the fix too: a client that reads nothing
    // more has the route's write fail.
    let kind = tokio::time::timeout(Duration::from_secs(5), failure.recv()).await.expect("the tunnel's write fails");
    assert_eq!(kind, Some(std::io::ErrorKind::TimedOut));
    drop(flood);

    let mut refused = tokio::net::TcpStream::connect(addr).await.unwrap();
    refused.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\nx-refuse: 1\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), refused.read_to_end(&mut answer)).await.unwrap().unwrap();
    let answer = String::from_utf8_lossy(&answer);
    assert!(answer.starts_with("HTTP/1.1 403") && answer.contains("connection: close\r\n"), "{answer}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A `2xx` to `CONNECT` whose handler says `Content-Length` (as one that writes `0` itself,
/// `Media::stream_sized` or a `Relay` of an upstream's `2xx` may) is sent without it, as RFC 9110
/// 9.3.6 asks, and opens its tunnel: hyper refuses to send a head that has it, which left the
/// client a closed connection and no answer (#1915).
#[tokio::test]
async fn a_connect_answered_with_a_length_is_sent_without_it() {
    a_tunnel_answered_with(header::CONTENT_LENGTH, "0").await;
}

/// As `a_connect_answered_with_a_length_is_sent_without_it`, for `Transfer-Encoding`.
#[tokio::test]
async fn a_connect_answered_chunked_is_sent_without_transfer_encoding() {
    a_tunnel_answered_with(header::TRANSFER_ENCODING, "chunked").await;
}

/// Asks over a socket for a tunnel whose route answers `200` with `name: value`, and checks that
/// the head arrives with neither `Content-Length` nor `Transfer-Encoding` and the tunnel echoes.
async fn a_tunnel_answered_with(name: http::HeaderName, value: &'static str) {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let said = name.clone();
    let tunnel = move |connect: crate::upgrade::Connect| {
        let name = said.clone();
        async move {
            let tunnel = connect.tunnel(|mut io, _| async move {
                let mut buf = [0u8; 64];
                loop {
                    match io.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) if io.write_all(&buf[..n]).await.is_err() => return,
                        Ok(_) => {}
                    }
                }
            });
            tunnel.map(|tunnel| tunnel.header(name, http::HeaderValue::from_static(value)))
        }
    };
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::new()).connect(tunnel, ());
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));

    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    // The head, a byte at a time so nothing after it is taken.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let byte = tokio::time::timeout(Duration::from_secs(3), stream.read_u8()).await.expect("an answer in time");
        let byte = byte
            .unwrap_or_else(|error| panic!("{name}: the connection closed ({error}) after {:?}", String::from_utf8_lossy(&head)));
        head.push(byte);
    }
    let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200"), "{name}: {head}");
    assert!(!head.contains("\r\ncontent-length:") && !head.contains("\r\ntransfer-encoding:"), "{name}: {head}");
    stream.write_all(b"through the tunnel\n").await.unwrap();
    let mut echo = [0u8; 19];
    tokio::time::timeout(Duration::from_secs(3), stream.read_exact(&mut echo)).await.expect("an echo").unwrap();
    assert_eq!(&echo, b"through the tunnel\n", "{name}");
    drop(stream);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// `corten::serve_wrapped`: the app's step on each connection before HTTP (a TLS handshake) runs
/// in the connection's own task, counts against `App::max_connections` and is closed at
/// `App::header_timeout` when it stalls; a step that fails closes the connection.
#[tokio::test]
async fn a_step_before_http_is_counted_and_timed_as_the_connection() {
    use std::time::{Duration, Instant};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // A stand-in for a handshake: the client sends "hello\n" first, anything else fails it.
    async fn hello(
        mut tcp: tokio::net::TcpStream,
    ) -> std::io::Result<(tokio::net::TcpStream, crate::ConnectionInfo<&'static str>)> {
        let mut greeting = [0u8; 6];
        tcp.read_exact(&mut greeting).await?;
        match &greeting {
            b"hello\n" => Ok((tcp, crate::ConnectionInfo("verified"))),
            _ => Err(std::io::Error::other("not a greeting")),
        }
    }
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let routes = Routes::from(Table::new().route("/", get(|| async { "hi" })));
    // Long enough that the two clocks below differ by far more than a loaded machine's delay.
    let app = App::new(routes).header_timeout(Duration::from_millis(600)).max_connections(1);
    let server = tokio::spawn(crate::app::run(listeners, hello, app, async {
        let _ = stopped.await;
    }));
    let request = |greeting: &'static [u8]| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let mut sent = greeting.to_vec();
        sent.extend_from_slice(b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
        // A failed step may close the connection before all of it is read.
        let _ = stream.write_all(&sent).await;
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer).await;
        answer
    };
    assert!(request(b"hello\n").await.ends_with("hi"), "after its step, the connection is HTTP");
    assert_eq!(request(b"howdy\n").await, "", "a step that fails closes the connection");

    // A client that opens a connection and never finishes its step holds the only slot, until
    // the header timeout closes it.
    let started = Instant::now();
    let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
    stalled.write_all(b"hel").await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let next = tokio::spawn(request(b"hello\n"));
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!next.is_finished(), "a connection in its step counts against max_connections");
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), stalled.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "a stalled step is not held past the header timeout");
    // The clock closes it within a tick (a tenth of the timeout, 60 ms) of 600 ms from the accept,
    // either way, and earlier by as much as the clock's thread ran late on a loaded machine, as
    // idle time is counted from its last tick: 400 ms leaves 140 ms for that, well after the
    // check at 200 ms.
    assert!(started.elapsed() >= Duration::from_millis(400), "{:?}", started.elapsed());
    let answer = tokio::time::timeout(Duration::from_secs(3), next).await.expect("answered once it closes").unwrap();
    assert!(answer.ends_with("hi"), "{answer}");

    // A step that takes half the timeout leaves the rest for the head: the timeout counts from
    // the accept, not from earlier.
    let mut half = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    half.write_all(b"hello\nGET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let mut answer = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(3), half.read_to_string(&mut answer)).await;
    assert!(answer.ends_with("hi"), "a head sent after a step is answered: {answer:?}");

    // One clock from the accept to the head: a step that takes most of the timeout leaves the
    // rest for the head, not the whole timeout again. It closes within a tick (60 ms) of 600 ms
    // from the accept; a second clock would close it within a tick of 1,000 ms. The bound leaves
    // about 190 ms after the first and 90 ms before the second, so a loaded machine's delay does
    // not fail it (#594).
    let started = Instant::now();
    let mut slow = tokio::net::TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    slow.write_all(b"hello\n").await.unwrap();
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), slow.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "a connection with no head after its step is closed");
    assert!(started.elapsed() < Duration::from_millis(850), "at the header timeout from the accept: {:?}", started.elapsed());

    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    // Shutdown ends a step in progress, with no header timeout to end it otherwise.
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let routes = Routes::from(Table::new().route("/", get(|| async { "hi" })));
    let server = tokio::spawn(crate::app::run(listeners, hello, App::new(routes).header_timeout(None), async {
        let _ = stopped.await;
    }));
    let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
    stalled.write_all(b"hel").await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), server).await.expect("shutdown does not wait for a step").unwrap().unwrap();
    let mut rest = Vec::new();
    assert_eq!(stalled.read_to_end(&mut rest).await.map(|_| rest.len()).unwrap_or(0), 0, "and closes it");
}

/// A route that takes `Upgrade` switches the connection: a WebSocket handshake from the page's own
/// origin or from a client that is not a browser gets its 101 and then the bytes, one from another
/// site is refused as a cross-site write is, and a request that does not ask to switch is a 400,
/// or, where the route takes `Option<Upgrade>`, its other answer.
#[tokio::test]
async fn an_upgrade_route_switches_for_its_own_origin_and_refuses_other_sites() {
    use crate::upgrade::{Switch, SwitchOr, Upgrade};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    async fn echo(mut stream: crate::upgrade::Stream, _: crate::Signal) {
        let mut buf = [0u8; 64];
        while let Ok(n @ 1..) = stream.read(&mut buf).await {
            if stream.write_all(&buf[..n]).await.is_err() {
                break;
            }
        }
    }
    let routes = Table::new()
        .route("/ws", get(|upgrade: Upgrade| async move { upgrade.websocket(echo) }))
        .route(
            "/ws-400",
            get(|upgrade: Upgrade| async move { upgrade.websocket(echo).map_err(|e| e.with_status(StatusCode::BAD_REQUEST)) }),
        )
        .route(
            "/ws-404",
            get(|upgrade: Upgrade| async move { upgrade.websocket(echo).map_err(|e| e.with_status(StatusCode::NOT_FOUND)) }),
        )
        // `Error::new` on a `corten::Error` keeps its source, here a wrong version, at 500.
        .route("/ws-500", get(|upgrade: Upgrade| async move { upgrade.websocket(echo).map_err(crate::Error::new) }))
        .route(
            "/tunnel",
            get(|upgrade: Upgrade| async move {
                let mut headers = http::HeaderMap::new();
                headers.insert("x-upstream", "yes".parse().unwrap());
                Ok::<Switch, crate::Error>(upgrade.switch(headers, echo))
            }),
        )
        .route(
            "/either",
            get(|upgrade: Option<Upgrade>| async move {
                match upgrade {
                    Some(upgrade) => Ok::<_, crate::Error>(upgrade.websocket(echo)?.into()),
                    None => Ok(SwitchOr::Answer("not a socket")),
                }
            }),
        );
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::from(routes)).error_page(test_error_page, ()).api::<ApiRoot>(|api| {
        api.route::<ApiWs>(crate::Methods::reads(get(|upgrade: Upgrade| async move { upgrade.websocket(echo) })))
            .allow_origin("https://partner.example")
    });
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    // The answer's head, and the connection for what follows it.
    let handshake = |path: &'static str, protocol: &'static str, extra: &'static str| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let request = format!(
            "GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: keep-alive, Upgrade\r\nupgrade: {protocol}\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n{extra}\r\n"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0u8; 1];
            if stream.read(&mut byte).await.unwrap() == 0 {
                break;
            }
            head.push(byte[0]);
        }
        (String::from_utf8(head).unwrap().to_ascii_lowercase(), stream)
    };
    let echoes = |mut stream: tokio::net::TcpStream| async move {
        stream.write_all(b"ping").await.unwrap();
        let mut back = [0u8; 4];
        stream.read_exact(&mut back).await.unwrap();
        &back == b"ping"
    };

    let (head, stream) = handshake("/ws", "websocket", "origin: http://localhost\r\nsec-fetch-site: same-origin\r\n").await;
    assert!(head.starts_with("http/1.1 101"), "{head}");
    assert!(head.contains("sec-websocket-accept: s3pplmbitxaq9kygzzhzrbk+xoo="), "{head}");
    assert!(echoes(stream).await, "the switched connection carries bytes both ways");

    let (head, stream) = handshake("/ws", "websocket", "").await;
    assert!(head.starts_with("http/1.1 101"), "a client that is not a browser switches: {head}");
    assert!(echoes(stream).await);

    let (head, _) = handshake("/ws", "websocket", "origin: https://evil.example\r\nsec-fetch-site: cross-site\r\n").await;
    assert!(head.starts_with("http/1.1 403"), "another site's page cannot open it with the user's cookies: {head}");
    let (head, _) = handshake("/ws", "websocket", "origin: https://evil.example\r\n").await;
    assert!(head.starts_with("http/1.1 403"), "nor an older browser's, by its Origin alone: {head}");

    let (head, _) = handshake("/ws", "chat", "").await;
    assert!(head.starts_with("http/1.1 400"), "only a WebSocket handshake is accepted as one: {head}");

    // Another version, or none (taken as one it does not support): a 426 that says which.
    for version in ["sec-websocket-version: 8\r\n", ""] {
        for path in ["/ws", "/either", "/api/ws"] {
            for accept in ["text/html", "application/json"] {
                let refused = raw_get(
                    addr,
                    path,
                    &format!("connection: upgrade\r\nupgrade: websocket\r\n{version}sec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\naccept: {accept}\r\n"),
                )
                .await;
                let head = refused.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
                assert!(head.starts_with("http/1.1 426"), "{refused}");
                assert!(head.lines().any(|line| line == "sec-websocket-version: 13"), "{refused}");
                assert!(head.lines().any(|line| line == "upgrade: websocket"), "{refused}");
                assert!(connection_upgrade(&head), "{refused}");
                if path == "/api/ws" || accept == "application/json" {
                    assert!(head.contains("content-type: application/problem+json"), "{refused}");
                }
                if path == "/ws" && accept == "text/html" {
                    assert!(refused.contains("Something went wrong"), "the custom error page keeps the headers: {refused}");
                }
            }
        }
    }
    // A handler that answers it at another status still says which version (RFC 6455, 4.2.2),
    // but only a 426 names a protocol to switch to.
    let refused = raw_get(
        addr,
        "/ws-400",
        "connection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 8\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n",
    )
    .await;
    let head = refused.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 400"), "{refused}");
    assert!(head.lines().any(|line| line == "sec-websocket-version: 13"), "{refused}");
    assert!(!head.contains("\r\nupgrade:") && !connection_upgrade(&head), "{refused}");
    // Any other status says nothing of the socket: a 404 that hides it, or a 500.
    for (path, status) in [("/ws-404", "404"), ("/ws-500", "500")] {
        let refused = raw_get(
            addr,
            path,
            "connection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 8\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n",
        )
        .await;
        let head = refused.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
        assert!(head.starts_with(&format!("http/1.1 {status}")), "{refused}");
        assert!(!head.contains("\r\nsec-websocket-version:"), "{refused}");
        assert!(!head.contains("\r\nupgrade:") && !connection_upgrade(&head), "{refused}");
    }

    // The connection a 426 went out on (with `Connection: upgrade`) serves the next request.
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /ws HTTP/1.1\r\nhost: localhost\r\nconnection: keep-alive, upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 8\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        .await
        .unwrap();
    let (head, _) = read_answer(&mut stream).await;
    assert!(head.starts_with("http/1.1 426") && connection_upgrade(&head), "{head}");
    stream.write_all(b"GET /either HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let (head, body) = read_answer(&mut stream).await;
    assert!(head.starts_with("http/1.1 200") && body == "not a socket", "{head}{body}");

    // HTTP/1.0 cannot switch, so its `Upgrade` is ignored (RFC 9110, 7.8): `/either` answers its
    // page, and a route that only switches a plain 400.
    let http10 = |path: &'static str| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let request = format!(
            "GET {path} HTTP/1.0\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        answer
    };
    let answer = http10("/either").await;
    assert!(answer.starts_with("HTTP/1.") && answer.contains(" 200 ") && answer.ends_with("not a socket"), "{answer}");
    let answer = http10("/ws").await;
    assert!(answer.contains(" 400 ") && !answer.to_ascii_lowercase().contains("\r\nupgrade:"), "{answer}");

    for path in ["/ws", "/tunnel"] {
        let plain = raw_get(addr, path, "").await;
        assert!(plain.starts_with("HTTP/1.1 400"), "{plain}");
        assert!(!plain.to_ascii_lowercase().contains("\r\nupgrade:"), "the route's protocol is not known: {plain}");
    }

    let (head, stream) = handshake("/either", "websocket", "").await;
    assert!(head.starts_with("http/1.1 101"), "{head}");
    assert!(echoes(stream).await);
    let plain = raw_get(addr, "/either", "").await;
    assert!(plain.starts_with("HTTP/1.1 200") && plain.ends_with("not a socket"), "{plain}");
    let (head, _) = handshake("/either", "websocket", "origin: https://evil.example\r\nsec-fetch-site: cross-site\r\n").await;
    assert!(head.starts_with("http/1.1 403"), "a switch it asks for is held to what Upgrade is: {head}");

    // An API's allowed site may open its sockets, as it may write to it, but not with cookies.
    let partner = "origin: https://partner.example\r\nsec-fetch-site: cross-site\r\n";
    let (head, stream) = handshake("/api/ws", "websocket", partner).await;
    assert!(head.starts_with("http/1.1 101"), "{head}");
    assert!(echoes(stream).await);
    let (head, _) = handshake(
        "/api/ws",
        "websocket",
        "origin: https://partner.example\r\nsec-fetch-site: cross-site\r\ncookie: session=abc\r\n",
    )
    .await;
    assert!(head.starts_with("http/1.1 403"), "{head}");
    let (head, _) = handshake("/ws", "websocket", partner).await;
    assert!(head.starts_with("http/1.1 403"), "the pages' sockets still refuse the partner: {head}");

    let (head, stream) = handshake("/tunnel", "remote", "").await;
    assert!(head.starts_with("http/1.1 101") && head.contains("x-upstream: yes") && head.contains("upgrade: remote"), "{head}");
    assert!(echoes(stream).await);

    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Whether a lowercased response head has `upgrade` among its `Connection` tokens.
fn connection_upgrade(head: &str) -> bool {
    head.lines()
        .filter_map(|line| line.strip_prefix("connection: "))
        .flat_map(|line| line.split(','))
        .any(|token| token.trim() == "upgrade")
}

/// One answer read from a kept-alive connection: its lowercased head and its body, which must
/// have a `Content-Length`.
pub(super) async fn read_answer(stream: &mut (impl tokio::io::AsyncRead + Unpin)) -> (String, String) {
    use tokio::io::AsyncReadExt;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        assert_eq!(stream.read(&mut byte).await.unwrap(), 1, "the connection closed: {}", String::from_utf8_lossy(&head));
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
    let length: usize = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .unwrap_or_else(|| panic!("no content-length: {head}"))
        .trim()
        .parse()
        .unwrap();
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body).await.unwrap();
    (head, String::from_utf8(body).unwrap())
}

/// An API's own error shape (`Api::errors`) keeps a 426's headers.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_wrong_websocket_version_keeps_its_headers_in_an_apis_error_shape() {
    use crate::upgrade::Upgrade;
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = App::new(Routes::new()).api::<ApiRoot>(|api| {
        api.route::<ApiWs>(crate::Methods::reads(get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) })))
            .errors(|status, message| ShapedError {
                r#type: "error",
                error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
            })
    });
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let refused = raw_get(
        addr,
        "/api/ws",
        "connection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 8\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n",
    )
    .await;
    let (head, body) = refused.split_once("\r\n\r\n").unwrap();
    let head = head.to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 426"), "{refused}");
    assert!(head.lines().any(|line| line == "content-type: application/json"), "{refused}");
    assert!(body.starts_with(r#"{"type":"error","error":{"code":426,"#), "the API's own shape: {refused}");
    assert!(head.lines().any(|line| line == "sec-websocket-version: 13"), "{refused}");
    assert!(head.lines().any(|line| line == "upgrade: websocket"), "{refused}");
    assert!(connection_upgrade(&head), "{refused}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[derive(crate::Route)]
#[route("/api/ws")]
struct ApiWs;

#[tokio::test]
async fn an_upgrade_without_a_switchable_connection_is_a_400_without_upgrade() {
    use crate::upgrade::Upgrade;
    let routes =
        || Routes::from(Table::new().route("/ws", get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) })));
    let router = App::new(routes()).router();
    for version in [http::Version::HTTP_11, http::Version::HTTP_2] {
        let req = Request::get("/ws")
            .version(version)
            .header("connection", "upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
            .body(Body::empty())
            .unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        assert!(!res.headers().contains_key(header::UPGRADE));
        assert!(!res.headers().contains_key(header::CONNECTION));
    }
    let client = App::new(routes()).test();
    let res = client
        .get(&crate::Local::parse("/ws").unwrap())
        .header(header::CONNECTION, "upgrade")
        .header(header::UPGRADE, "websocket")
        .header(header::SEC_WEBSOCKET_VERSION, "13")
        .header(header::SEC_WEBSOCKET_KEY, "dGhlIHNhbXBsZSBub25jZQ==")
        .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert!(!res.headers().contains_key(header::UPGRADE));
    assert!(!res.headers().contains_key(header::CONNECTION));
}

/// A handshake with no `Sec-Fetch-Site` (what Chromium and Firefox send) is held to its `Origin`
/// against the requested authority, scheme included once the app says it is HTTPS only: a plain-http page on the
/// app's host cannot open a socket to the HTTPS app with the user's `Secure` cookies (#1212).
/// Allowed, a oneshot answers 400, since it cannot switch; refused, 403.
#[tokio::test]
async fn a_handshake_without_sec_fetch_site_is_held_to_the_scheme_under_hsts() {
    use crate::security::Policy;
    use crate::upgrade::Upgrade;
    async fn nothing(_: crate::upgrade::Stream, _: crate::Signal) {}
    let app = |policy: Policy| {
        App::new(Routes::from(Table::new().route("/ws", get(|upgrade: Upgrade| async move { upgrade.websocket(nothing) }))))
            .policy(policy.host("app.example"))
    };
    let at = |router: crate::Router, uri: &'static str, origin: &'static str, host: &'static str| async move {
        let req = Request::get(uri)
            .header("host", host)
            .header("origin", origin)
            .header("connection", "upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
            .body(Body::empty())
            .unwrap();
        router.oneshot(req).await.unwrap().status()
    };
    let (open, refused) = (StatusCode::BAD_REQUEST, StatusCode::FORBIDDEN);
    let router = app(Policy::new()).router();
    for (origin, expected) in [("http://localhost", open), ("http://proxy.example", refused)] {
        assert_eq!(at(router.clone(), "http://localhost/ws", origin, "proxy.example").await, expected, "{origin}");
    }
    struct PathOnly;
    impl crate::Middleware for PathOnly {
        async fn call(&self, mut req: crate::http::Request, next: impl crate::Next) -> crate::response::Response {
            *req.uri_mut() = http::Uri::from_static("/ws");
            let host = crate::security::request_host(req.uri(), || req.headers().get(header::HOST));
            assert_eq!(host.and_then(|h| h.text()), Some("proxy.example"), "authority available to the extractor");
            next.run(req).await
        }
    }
    let rewritten = app(Policy::new()).middleware(PathOnly).router();
    assert_eq!(
        at(rewritten, "http://localhost/ws", "http://localhost", "proxy.example").await,
        refused,
        "admission used the target, but the extractor no longer has its authority"
    );
    let status = |router, origin, host| at(router, "/ws", origin, host);
    let https_only = app(Policy::new().hsts()).router();
    let either = app(Policy::new()).router();
    assert_eq!(status(https_only.clone(), "http://app.example", "app.example").await, refused, "a plain-http page");
    assert_eq!(status(https_only.clone(), "https://app.example", "app.example").await, open);
    assert_eq!(status(https_only.clone(), "https://app.example", "app.example:443").await, open, "the default port");
    assert_eq!(status(https_only.clone(), "https://app.example", "app.example:8443").await, refused, "another port");
    // Loopback is secure over plain http, and Chromium sends no `Sec-Fetch-Site` on a handshake there.
    assert_eq!(status(https_only.clone(), "http://localhost:3000", "localhost:3000").await, open, "loopback");
    assert_eq!(status(https_only.clone(), "http://192.168.1.5", "192.168.1.5").await, refused, "a LAN page");
    assert_eq!(status(https_only, "capacitor://localhost", "localhost").await, refused, "an app's own scheme");
    // Without hsts the app cannot tell its public scheme behind a proxy that ends TLS.
    assert_eq!(status(either.clone(), "http://app.example", "app.example").await, open);
    assert_eq!(status(either.clone(), "http://192.168.1.5", "192.168.1.5").await, open);
    assert_eq!(status(either.clone(), "https://app.example", "app.example").await, open);
    assert_eq!(status(either.clone(), "http://app.example", "app.example:80").await, open, "the default port");
    assert_eq!(status(either, "http://app.example:443", "app.example").await, refused, "not http's default port");
}

/// `corten::serve` gives each request its connection's peer, which `ClientIp` reads. A proxy's `X-Forwarded-For` is followed only when the
/// app trusts the peer, and the answer is private to the address.
#[tokio::test]
async fn the_client_ip_is_the_peer_or_what_a_trusted_proxy_forwards() {
    let app = |policy: crate::security::Policy| {
        let routes = Table::new().route("/ip", get(|crate::ClientIp(ip): crate::ClientIp| async move { ip.to_string() }));
        App::new(Routes::from(routes)).policy(policy)
    };
    let body = |answer: &str| answer.rsplit("\r\n").next().unwrap().to_string();
    let forwarded = "x-forwarded-for: 1.1.1.1, 198.51.100.7\r\n";

    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app(crate::security::Policy::new()), async {
        let _ = stopped.await;
    }));
    let answer = raw_get(addr, "/ip", forwarded).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(body(&answer), "127.0.0.1", "without a trusted proxy the header is anyone's");
    assert!(answer.to_ascii_lowercase().contains("cache-control: private"), "{answer}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let behind = app(crate::security::Policy::new().proxy("127.0.0.0/8"));
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, behind, async {
        let _ = stopped.await;
    }));
    assert_eq!(body(&raw_get(addr, "/ip", forwarded).await), "198.51.100.7");
    assert_eq!(body(&raw_get(addr, "/ip", "").await), "127.0.0.1");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn a_unix_listener_has_no_client_ip_unless_a_trusted_proxy_forwards_one() {
    use crate::security::Policy;
    use tokio::{
        io::AsyncWriteExt,
        net::{UnixListener, UnixStream},
    };

    let dir = Scratch::new("unix-ip");
    std::fs::create_dir(&dir).unwrap();
    for (name, policy, expected) in
        [("direct", Policy::new(), "none"), ("proxy", Policy::new().proxy("127.0.0.0/8"), "198.51.100.7")]
    {
        let path = dir.join(name);
        let listener = UnixListener::bind(&path).unwrap();
        let routes = Table::new().route(
            "/ip",
            get(|ip: Option<crate::ClientIp>| async move { ip.map_or_else(|| "none".to_owned(), |ip| ip.0.to_string()) }),
        );
        let app = App::new(Routes::from(routes)).policy(policy);
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
            let _ = stopped.await;
        }));
        let mut client = UnixStream::connect(path).await.unwrap();
        client
            .write_all(b"GET /ip HTTP/1.1\r\nHost: localhost\r\nX-Forwarded-For: 198.51.100.7\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let wait = Duration::from_secs(5);
        let (head, body) = tokio::time::timeout(wait, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with("http/1.1 200 "), "{head}");
        assert_eq!(body, expected);
        stop.send(()).unwrap();
        tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
    }
}

/// Without a connection (a test's `oneshot`), `ClientIp` is a 500 that says why and
/// `Option<ClientIp>` is `None`; a layer that gives the request its peer gives it one.
#[tokio::test]
async fn without_a_connection_there_is_no_client_ip() {
    let routes = || {
        Table::new()
            .route("/ip", get(|crate::ClientIp(ip): crate::ClientIp| async move { ip.to_string() }))
            .route("/maybe", get(|ip: Option<crate::ClientIp>| async move { format!("{ip:?}") }))
    };
    let router = App::new(Routes::from(routes())).router();
    let (status, _, _) = call_with(router.clone(), "GET", "/ip", None, None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let (status, _, body) = call_with(router, "GET", "/maybe", None, None).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "None"));
    let mocked = App::new(Routes::from(routes())).router().layer(peer(std::net::SocketAddr::from(([203, 0, 113, 9], 4711))));
    let (status, _, body) = call_with(mocked, "GET", "/ip", None, None).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "203.0.113.9"));
}

/// A task of the app's is told when shutdown begins, and `serve` waits for it to finish what it
/// was writing before it returns.
#[tokio::test]
async fn shutdown_tells_the_tasks_and_waits_for_them() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let written = Arc::new(AtomicBool::new(false));
    let (reason_tx, reason) = tokio::sync::oneshot::channel();
    let journal = written.clone();
    let app = App::new(Routes::new()).task("journal", move |signal: Signal| async move {
        let why = signal.aborted().await;
        // The write in progress when the signal came.
        tokio::time::sleep(Duration::from_millis(100)).await;
        journal.store(true, Ordering::SeqCst);
        let _ = reason_tx.send(why);
    });
    let (stop, server) = served(app).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!server.is_finished() && !written.load(Ordering::SeqCst));
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    assert!(written.load(Ordering::SeqCst), "serve returned before the task finished");
    assert_eq!(reason.await.unwrap(), crate::Abort::Shutdown);
}

/// A task that ignores the signal is ended at the grace, so it cannot hold the process; one that
/// panics ends alone, and the app keeps serving.
#[tokio::test]
async fn a_task_past_the_grace_is_ended_and_one_that_panics_ends_alone() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    struct Dropped(Arc<AtomicBool>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    let dropped = Arc::new(AtomicBool::new(false));
    let guard = Dropped(dropped.clone());
    let routes = Routes::from(Table::new().route("/", get(|| async { "hi" })));
    let app = App::new(routes)
        .shutdown_grace(Duration::from_millis(50))
        .task("stuck", move |_signal: Signal| async move {
            let _guard = guard;
            std::future::pending::<()>().await
        })
        .task("broken", |_signal: Signal| async move { panic!("the task failed") });
    let (stop, server) = served(app).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!server.is_finished(), "a task that panicked took the server with it");
    let started = std::time::Instant::now();
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("a stuck task held serve").unwrap().unwrap();
    assert!(started.elapsed() >= Duration::from_millis(50), "serve did not wait the grace");
    tokio::time::timeout(Duration::from_secs(1), async {
        while !dropped.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the stuck task was left running");
}

/// A `[::1]` port another process holds is an error, not a server only `127.0.0.1` reaches:
/// `http://localhost` would get the other process.
#[tokio::test]
async fn a_taken_ipv6_loopback_port_is_an_error() {
    if !has_ipv6_loopback() {
        return;
    }
    // The test needs the number it takes on `::1` free on `127.0.0.1`, which nothing reserves: a
    // test running beside it may hold it there (#1203), so a number busy there is tried again. The
    // probe cannot be held through the test: `bind(None, ..)` would then fail on `127.0.0.1`, not on
    // the `::1` port this is about, so a number taken in between is caught by the retry instead.
    let mut busy = "";
    for _ in 0..8 {
        let taken = std::net::TcpListener::bind("[::1]:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
            busy = "before the test";
            continue;
        }
        let error = crate::app::bind(None, port).await.expect_err("the port is taken on ::1");
        assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
        match crate::app::bind(Some("127.0.0.1"), port).await {
            Ok(listeners) => {
                assert_eq!(listeners.len(), 1, "HOST names one address");
                return;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => busy = "by the time HOST bound it",
            Err(error) => panic!("{error}"),
        }
    }
    panic!("each of 8 ports taken on ::1 was busy on 127.0.0.1 too, the last {busy}");
}

/// Work a handler finishes (`Signal::finish`) runs past the handler being dropped: its slow step
/// sees why it should stop, and what follows it (a release) runs, whether the client left, the
/// deadline passed or the server is shutting down, which waits for it.
#[tokio::test]
async fn finished_work_releases_what_it_holds_when_the_handler_is_dropped() {
    use std::{sync::Mutex, time::Duration};
    use tokio::io::AsyncWriteExt;
    let released: Arc<Mutex<Vec<(&'static str, crate::Abort)>>> = Arc::default();
    let routes = {
        let released = released.clone();
        Routes::from(Table::new().route(
            "/{name}",
            get(move |signal: crate::Signal, Num(name): Num<String>| {
                let released = released.clone();
                async move {
                    let name: &'static str = Box::leak(name.into_boxed_str());
                    signal
                        .finish(move |signal| async move {
                            // The slow call, which only the signal ends.
                            let reason = signal.aborted().await;
                            // A release that outlasts the connection: `/slow-release` takes 500 ms.
                            let release = if name == "gone" { 500 } else { 30 };
                            tokio::time::sleep(Duration::from_millis(release)).await;
                            released.lock().unwrap().push((name, reason));
                            "done"
                        })
                        .await
                }
            }),
        ))
    };
    // Long enough that only `/late` meets it on a loaded machine.
    let app = App::new(routes).deadline(Some(Duration::from_secs(1))).shutdown_grace(Duration::from_secs(2));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let wait_for = |name: &'static str| {
        let released = released.clone();
        async move {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Some((_, reason)) = released.lock().unwrap().iter().find(|(n, _)| *n == name) {
                        return *reason;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap_or_else(|_| panic!("{name}: the release never ran"))
        }
    };

    // The client leaves mid-call. A clean close first looks like closing only the sending side,
    // which HTTP can still answer (RFC 9112 9.6, `docs/design/078-own-http1.md#own-http1-half-close`). On
    // Linux the connection's probe draws the closed socket's reset and drops the call at once
    // (`docs/design/078-own-http1.md#own-http1-half-close`); elsewhere it runs until the deadline. Either way
    // the work still releases.
    let mut left = tokio::net::TcpStream::connect(addr).await.unwrap();
    left.write_all(b"GET /left HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop(left);
    let left_reason = if cfg!(target_os = "linux") { crate::Abort::Disconnected } else { crate::Abort::Deadline };
    assert_eq!(wait_for("left").await, left_reason);

    // The deadline passes: the client gets 503 and the work still releases.
    let answer = raw_get(addr, "/late", "").await;
    assert!(answer.starts_with("HTTP/1.1 503"), "{answer}");
    assert_eq!(wait_for("late").await, crate::Abort::Deadline);

    // Shutdown during two calls: one whose client is still there is told (`Shutdown`) and
    // answers; one whose client left is still releasing, and serve waits for it.
    let kept = tokio::spawn(raw_get(addr, "/kept", ""));
    let mut gone = tokio::net::TcpStream::connect(addr).await.unwrap();
    gone.write_all(b"GET /gone HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop(gone);
    let began = std::time::Instant::now();
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("serve returned").unwrap().unwrap();
    assert!(began.elapsed() >= Duration::from_millis(400), "serve did not wait for the release: {:?}", began.elapsed());
    let done: Vec<_> = released.lock().unwrap().clone();
    // Its client left as shutdown began: either is the first reason, and either way it released.
    assert!(done.iter().any(|(name, _)| *name == "gone"), "serve returned before the work it had to finish: {done:?}");
    assert!(done.contains(&("kept", crate::Abort::Shutdown)), "{done:?}");
    assert!(kept.await.unwrap().ends_with("done"), "the client that stayed got its answer");
}

/// A panic in work a handler finishes is the handler's: the request answers 500 and the server
/// goes on.
#[tokio::test]
async fn a_panic_in_finished_work_is_the_handlers() {
    let router = App::new(Routes::from(Table::new().route(
        "/",
        get(|signal: crate::Signal| async move {
            signal.finish(|_signal| async move { panic!("the release failed") }).await;
            "never"
        }),
    )))
    .router();
    let (status, _, _) = call(router.clone(), "GET", None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let (status, _, _) = call(router, "GET", None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "the server goes on after it");
}

/// A `2xx` to `CONNECT` is a tunnel, so the router sends it with no body, whatever the handler
/// wrote, and without any `Content-Length` or `Transfer-Encoding` it said (RFC 9110 9.3.6,
/// #1915); a refusal keeps its body and its length.
#[tokio::test]
async fn a_connect_answered_with_success_has_no_body() {
    let routes = Table::new().route(
        "/",
        crate::router::any(|req: Request<Body>| async move {
            use crate::response::IntoResponse;
            if req.headers().contains_key("x-refuse") {
                return (StatusCode::FORBIDDEN, [(header::CONTENT_LENGTH, "6")], "tunnel").into_response();
            }
            if req.headers().contains_key("x-unframed") {
                return (StatusCode::OK, "tunnel").into_response();
            }
            (StatusCode::OK, [(header::CONTENT_LENGTH, "6"), (header::TRANSFER_ENCODING, "chunked")], "tunnel").into_response()
        }),
    );
    let (status, headers, body) = call(routes.clone(), "CONNECT", None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, ""));
    assert!(!headers.contains_key(header::CONTENT_LENGTH) && !headers.contains_key(header::TRANSFER_ENCODING), "{headers:?}");
    // A body with neither framing header is emptied for its size alone.
    let req = Request::builder().method("CONNECT").uri("/").header("x-unframed", "1").body(Body::empty()).unwrap();
    let res = Router::from(routes.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key(header::CONTENT_LENGTH) && !res.headers().contains_key(header::TRANSFER_ENCODING));
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "");
    let req = Request::builder().method("CONNECT").uri("/").header("x-refuse", "1").body(Body::empty()).unwrap();
    let res = Router::from(routes).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(res.headers()[header::CONTENT_LENGTH], "6");
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "tunnel");
}

/// The deadline of the app [`waiting`] makes.
const LIMIT: Duration = Duration::from_millis(300);
/// How long after its time a deadline's answer may reach a test's client on a busy machine.
const SLACK: Duration = Duration::from_millis(900);

/// What [`waiting`]'s handlers tell a test: that one began, and how its request's signal ended.
#[derive(Debug, PartialEq)]
enum Told {
    Began,
    Ended(crate::Abort),
}

/// An app whose deadline is [`LIMIT`]: `/quick` answers at once, `/wait` after 40 ms, `/never`
/// never, `/read` with its body once that has arrived, and `/admin/slow`, in an area whose
/// deadline is an hour, after twice `LIMIT`. `/wait` and `/never` tell `told` how their request's
/// signal ended, and `/never` and `/admin/slow` that they began.
fn waiting(told: tokio::sync::mpsc::UnboundedSender<Told>) -> App {
    type Tx = tokio::sync::mpsc::UnboundedSender<Told>;
    fn report(signal: crate::Signal, told: Tx) {
        tokio::spawn(async move {
            let _ = told.send(Told::Ended(signal.aborted().await));
        });
    }
    let wait = {
        let told = told.clone();
        move |signal: crate::Signal| {
            report(signal, told.clone());
            async {
                tokio::time::sleep(Duration::from_millis(40)).await;
                "done"
            }
        }
    };
    let never = {
        let told = told.clone();
        move |signal: crate::Signal| {
            report(signal, told.clone());
            let _ = told.send(Told::Began);
            std::future::pending::<&'static str>()
        }
    };
    let slow = move || {
        let _ = told.send(Told::Began);
        async {
            tokio::time::sleep(LIMIT * 2).await;
            "slow"
        }
    };
    let routes = Table::new()
        .route("/quick", get(|| async { "quick" }))
        .route("/wait", get(wait))
        .route("/never", get(never))
        .route("/read", crate::router::post(|body: String| async move { body }));
    App::new(Routes::from(routes))
        .deadline(LIMIT)
        .area::<Admin>(|admin| admin.route::<AdminSlow>(crate::Methods::reads(get(slow))).deadline(Duration::from_secs(3600)))
}

/// A server for `app` on a free port of `127.0.0.1`: its address, what stops it, and its task.
async fn listening(
    app: App,
) -> (std::net::SocketAddr, tokio::sync::oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>) {
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    (addr, stop, server)
}

/// Sends a request with no body on a connection and reads its answer: the status, the body, and
/// how long the answer took from before the request was written. An answer that has not come in
/// 20 s, many times the longest any of these tests waits for, fails the test (a wake that was
/// missed, which would otherwise hang it).
async fn asked(stream: &mut tokio::net::TcpStream, line: &str) -> (u16, String, Duration) {
    let answer = tokio::time::timeout(Duration::from_secs(20), answered(stream, line)).await;
    answer.unwrap_or_else(|_| panic!("{line}: no answer in 20 s"))
}

/// [`asked`] with no bound on the wait, for a runtime with no clock to bound it by.
async fn answered(stream: &mut tokio::net::TcpStream, line: &str) -> (u16, String, Duration) {
    use tokio::io::AsyncWriteExt;
    let began = std::time::Instant::now();
    stream.write_all(format!("{line} HTTP/1.1\r\nhost: localhost\r\naccept: text/html\r\n\r\n").as_bytes()).await.unwrap();
    let (head, body) = read_answer(stream).await;
    (head[9..12].parse().expect("a status"), body, began.elapsed())
}

/// [`asked`] for a request [`waiting`]'s deadline answers: the 503 with the error page, no
/// earlier than [`LIMIT`] after the request was written.
async fn late(stream: &mut tokio::net::TcpStream, line: &str) {
    let (status, body, took) = asked(stream, line).await;
    assert_eq!(status, 503, "{line}: {body}");
    assert!(body.contains("<!DOCTYPE html>"), "{line}: the error page: {body}");
    assert!(took >= LIMIT && took < LIMIT + SLACK, "{line}: at its own deadline, {LIMIT:?}: {took:?}");
}

/// Every request of a kept-alive connection has the whole deadline, counted from when its own
/// handler first waits, whatever the requests before it on the connection did: a handler that
/// finishes first answers and its signal ends `Responded`; one that does not is answered 503 with
/// the error page at the deadline and its signal ends `Deadline`; a deadline that fired, a
/// connection idle for longer than the deadline, and a request to an area with a longer deadline
/// leave the next request its own.
#[tokio::test]
async fn every_request_of_a_connection_has_its_own_deadline() {
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let (addr, stop, server) = listening(waiting(told)).await;
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    async fn done(conn: &mut tokio::net::TcpStream, heard: &mut tokio::sync::mpsc::UnboundedReceiver<Told>) {
        let (status, body, took) = asked(conn, "GET /wait").await;
        assert_eq!((status, body.as_str()), (200, "done"));
        assert!(took < LIMIT + SLACK, "{took:?}");
        assert_eq!(heard.recv().await, Some(Told::Ended(crate::Abort::Responded)));
    }
    async fn never(conn: &mut tokio::net::TcpStream, heard: &mut tokio::sync::mpsc::UnboundedReceiver<Told>) {
        late(conn, "GET /never").await;
        assert_eq!(heard.recv().await, Some(Told::Began));
        assert_eq!(heard.recv().await, Some(Told::Ended(crate::Abort::Deadline)));
    }
    // Handlers that finish first, one after another, and one that does not wait at all.
    for _ in 0..4 {
        done(&mut conn, &mut heard).await;
    }
    assert_eq!(asked(&mut conn, "GET /quick").await.1, "quick");
    // The deadline, counted from each request, and a handler that finishes first after it.
    for _ in 0..3 {
        never(&mut conn, &mut heard).await;
        done(&mut conn, &mut heard).await;
    }
    // Idle past the deadline an earlier request had: the next handler to wait is not cut short.
    tokio::time::sleep(LIMIT * 2).await;
    done(&mut conn, &mut heard).await;
    never(&mut conn, &mut heard).await;
    // An area's longer deadline lets its handler wait past the app's, and the app's routes have
    // the app's again after it.
    let (status, body, took) = asked(&mut conn, "GET /admin/slow").await;
    assert_eq!((status, body.as_str()), (200, "slow"));
    assert!(took >= LIMIT * 2, "{took:?}");
    assert_eq!(heard.recv().await, Some(Told::Began));
    never(&mut conn, &mut heard).await;
    done(&mut conn, &mut heard).await;
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A body that stops arriving is the client's 408 at the deadline on a connection whose earlier
/// requests waited too, counted from that request, and the connection is closed after it.
#[tokio::test]
async fn a_body_that_stalls_after_requests_that_waited_is_the_clients_408_at_its_own_deadline() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (told, _heard) = tokio::sync::mpsc::unbounded_channel();
    let (addr, stop, server) = listening(waiting(told)).await;
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    for _ in 0..3 {
        assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
    }
    // A body that arrives whole is answered.
    conn.write_all(b"POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nwhole").await.unwrap();
    assert_eq!(read_answer(&mut conn).await.1, "whole");
    let began = std::time::Instant::now();
    conn.write_all(b"POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 10\r\n\r\npart").await.unwrap();
    let (head, _) = read_answer(&mut conn).await;
    let took = began.elapsed();
    assert!(head.starts_with("http/1.1 408"), "{head}");
    assert!(took >= LIMIT && took < LIMIT + SLACK, "at its own deadline: {took:?}");
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), conn.read_to_end(&mut rest)).await;
    assert!(closed.is_ok(), "the connection is closed after the 408");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Shutdown treats a connection whose requests have waited as any other: an idle one closes at
/// once, one whose handler is past the grace has its request's deadline and is then answered
/// 503, and one whose request is in an area with an hour's deadline is answered in full.
#[tokio::test]
async fn shutdown_holds_a_connection_whose_requests_waited_to_its_requests_deadline() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let (addr, stop, server) = listening(waiting(told).shutdown_grace(Duration::from_millis(20))).await;
    let mut conns = Vec::new();
    for _ in 0..3 {
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        for _ in 0..3 {
            assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
        }
        conns.push(conn);
    }
    let [mut idle, mut never, mut slow] = <[tokio::net::TcpStream; 3]>::try_from(conns).unwrap();
    let asked_never = std::time::Instant::now();
    never.write_all(b"GET /never HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    slow.write_all(b"GET /admin/slow HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    // Both handlers have begun.
    let mut began = 0;
    while began < 2 {
        began += usize::from(heard.recv().await == Some(Told::Began));
    }
    let stopped = std::time::Instant::now();
    stop.send(()).unwrap();
    let mut rest = Vec::new();
    idle.read_to_end(&mut rest).await.unwrap();
    assert!(rest.is_empty() && stopped.elapsed() < LIMIT + SLACK, "the idle connection closes at once: {:?}", stopped.elapsed());
    let mut answer = String::new();
    never.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 503"), "past the grace, the request has its deadline: {answer}");
    assert!(asked_never.elapsed() >= LIMIT, "not before its deadline, shutdown or not: {:?}", asked_never.elapsed());
    assert!(stopped.elapsed() < LIMIT + SLACK, "{:?}", stopped.elapsed());
    let mut answer = String::new();
    slow.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("slow"), "the area's request is answered in full: {answer}");
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
}

/// A deadline that waits on its connection's timer when shutdown begins fires at its own time:
/// the timer's wake reaches the connection's task after shutdown has begun as before it. The test
/// above cannot tell: there the request's deadline and the time its connection is held to once
/// shutdown has begun (shutdown's start and that deadline's length) are milliseconds apart, and the
/// task's wait for that time wakes it and polls the connection, so a timer whose wake was lost
/// would be answered 503 within the slack all the same. Here shutdown begins half a deadline after
/// the request, so the connection is held to half a deadline after the request's own time, and an
/// answer that came only with that wait would come a whole deadline after shutdown began, or
/// later. Each half is [`SLACK`]; a machine so slow that the request's deadline has passed before
/// shutdown begins fails the test, which could not have told.
#[tokio::test]
async fn a_deadline_on_a_connections_timer_fires_at_its_own_time_once_shutdown_has_begun() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const LONG: Duration = Duration::from_millis(1800);
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let app = waiting(told).deadline(LONG).shutdown_grace(Duration::from_millis(20));
    let (addr, stop, server) = listening(app).await;
    let before = taken();
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    for _ in 0..3 {
        assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
    }
    assert_eq!(timers(), 1, "the connection has made its timer, and the next deadline to wait takes it");
    let asked_never = std::time::Instant::now();
    conn.write_all(b"GET /never HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    while heard.recv().await.expect("the app holds the sender") != Told::Began {}
    tokio::time::sleep(SLACK.saturating_sub(asked_never.elapsed())).await;
    assert_eq!(taken() - before, 2, "the third to wait took the connection's timer, and this request's deadline has it now");
    let stopped = std::time::Instant::now();
    stop.send(()).unwrap();
    assert!(asked_never.elapsed() < LONG, "shutdown began after the deadline: {:?}", asked_never.elapsed());
    let mut answer = String::new();
    conn.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 503"), "the request has its deadline: {answer}");
    assert!(asked_never.elapsed() >= LONG, "not before its deadline, shutdown or not: {:?}", asked_never.elapsed());
    assert!(stopped.elapsed() < LONG, "at its deadline, not when its connection's time was up: {:?}", stopped.elapsed());
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
}

/// A thread that serves one runtime and then another (a test's, or an app that builds its own)
/// serves each as if it were the first: nothing a connection of the first runtime kept for its
/// deadlines is used on the second, also when the first ended with its connections open.
#[test]
fn a_thread_that_serves_one_runtime_after_another_holds_each_to_the_deadline() {
    for round in 0..3 {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let open = runtime.block_on(async {
            let (told, heard) = tokio::sync::mpsc::unbounded_channel();
            let (addr, stop, server) = listening(waiting(told)).await;
            let mut conns = Vec::new();
            for _ in 0..4 {
                let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
                for _ in 0..3 {
                    assert_eq!(asked(&mut conn, "GET /wait").await.1, "done", "round {round}");
                }
                late(&mut conn, "GET /never").await;
                assert_eq!(asked(&mut conn, "GET /wait").await.1, "done", "round {round}");
                conns.push(conn);
            }
            // One connection is in a request whose handler waits when the runtime ends.
            use tokio::io::AsyncWriteExt;
            conns[0].write_all(b"GET /never HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
            tokio::time::sleep(Duration::from_millis(20)).await;
            (conns, stop, server, heard)
        });
        // The runtime ends with the server running and its connections open.
        drop(runtime);
        drop(open);
    }
}

/// A handler that serves a request on a runtime of its own (it blocks on one, inside
/// `block_in_place`) and drops that runtime: the inner request has its deadline every time, on a
/// connection whose earlier requests did the same, so nothing the connection keeps for its
/// deadlines belongs to a runtime that is gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_served_on_another_runtime_inside_a_handler_has_its_deadline() {
    let (told, _heard) = tokio::sync::mpsc::unbounded_channel();
    let inner = waiting(told).router();
    let relay = |path: &'static str| {
        let inner = inner.clone();
        get(move || {
            let inner = inner.clone();
            async move {
                tokio::task::block_in_place(move || {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                    let res = runtime.block_on(inner.oneshot(Request::get(path).body(Body::empty()).unwrap())).unwrap();
                    res.status().as_u16().to_string()
                })
            }
        })
    };
    let routes = Table::new().route("/inner/wait", relay("/wait")).route("/inner/never", relay("/never"));
    let (addr, stop, server) = listening(App::new(Routes::from(routes))).await;
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    for round in 0..3 {
        for _ in 0..3 {
            assert_eq!(asked(&mut conn, "GET /inner/wait").await.1, "200", "round {round}");
        }
        let (status, body, took) = asked(&mut conn, "GET /inner/never").await;
        assert_eq!((status, body.as_str()), (200, "503"), "round {round}");
        assert!(took >= LIMIT && took < LIMIT + SLACK, "round {round}: at the inner deadline: {took:?}");
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// How many connections' timers this thread has made and not dropped (`crate::deadline`).
fn timers() -> isize {
    crate::deadline::LIVE.get()
}

/// Waits until this thread's connections have `count` timers, which a closed connection's task
/// takes a moment to reach.
async fn timers_reach(count: isize) {
    let reached = tokio::time::timeout(Duration::from_secs(10), async {
        while timers() != count {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    assert!(reached.await.is_ok(), "{} timers, not {count}", timers());
}

/// A connection keeps one timer for its requests' deadlines, made once two requests of its have
/// waited, and the timer is dropped with the connection: one whose handlers never wait has none,
/// nor has one a single request of whose has waited, many requests make no more, and connections
/// that close (their client gone between requests or while a handler waits, or at shutdown) leave
/// none behind.
#[tokio::test]
async fn a_connections_timer_is_made_once_and_dropped_with_the_connection() {
    use tokio::io::AsyncWriteExt;
    const OPEN: usize = 40;
    let routes = Table::new()
        .route("/quick", get(|| async { "quick" }))
        .route(
            "/wait",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(2)).await;
                "done"
            }),
        )
        .route("/never", get(std::future::pending::<&'static str>));
    let (addr, stop, server) = listening(App::new(Routes::from(routes)).deadline(LIMIT)).await;
    let mut conns = Vec::new();
    for _ in 0..OPEN {
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        assert_eq!(asked(&mut conn, "GET /quick").await.1, "quick");
        conns.push(conn);
    }
    assert_eq!(timers(), 0, "a connection whose handlers have not waited has none");
    for conn in &mut conns {
        assert_eq!(asked(conn, "GET /wait").await.1, "done");
        assert_eq!(asked(conn, "GET /quick").await.1, "quick");
    }
    assert_eq!(timers(), 0, "nor has one a single request of whose has waited");
    for waited in 2..6 {
        for conn in &mut conns {
            assert_eq!(asked(conn, "GET /wait").await.1, "done");
        }
        assert_eq!(timers(), OPEN as isize, "one a connection after {waited} requests that waited");
    }
    for conn in &mut conns[..4] {
        late(conn, "GET /never").await;
        assert_eq!(asked(conn, "GET /wait").await.1, "done");
    }
    assert_eq!(timers(), OPEN as isize, "also once a deadline has fired");
    // Clients that leave between requests.
    conns.truncate(15);
    timers_reach(15).await;
    // Connections that come, wait once, twice (which makes the timer) or three times (which uses
    // it), and go.
    for n in 0..300 {
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        for _ in 0..1 + n % 3 {
            assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
        }
    }
    timers_reach(15).await;
    // Clients that leave while their handler waits on the connection's timer.
    for mut conn in conns.drain(..5) {
        conn.write_all(b"GET /never HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    timers_reach(10).await;
    // Shutdown closes the rest, idle.
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    assert_eq!(timers(), 0);
}

/// A runtime that ends with connections open drops their timers, and the thread that ran it ends
/// without a panic.
#[test]
fn a_runtime_that_ends_drops_its_connections_timers() {
    let thread = std::thread::spawn(|| {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let open = runtime.block_on(async {
            let (told, heard) = tokio::sync::mpsc::unbounded_channel();
            let (addr, stop, server) = listening(waiting(told)).await;
            let mut conns = Vec::new();
            for _ in 0..8 {
                let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
                for _ in 0..3 {
                    assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
                }
                conns.push(conn);
            }
            (conns, stop, server, heard)
        });
        let before = timers();
        drop(runtime);
        let after = timers();
        drop(open);
        (before, after)
    });
    assert_eq!(thread.join().expect("the thread ends"), (8, 0));
}

/// A connection's first deadline to wait makes its own timer and leaves the connection none; the
/// second makes its own too and has the connection make one; each deadline after them waits on
/// that one, a second deadline in the same request on its own, and the connection has its timer
/// back, set, when the deadline is dropped.
#[tokio::test(start_paused = true)]
async fn a_deadline_waits_on_its_connections_timer_from_the_third_that_waits() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let limit = Duration::from_secs(30);
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let mut first = pin!(Timer::Unset);
            assert!(first.as_mut().poll(limit, cx).is_pending());
            let mut second = pin!(Timer::Unset);
            assert!(second.as_mut().poll(limit, cx).is_pending());
            kept.push((first.is_kept(), second.is_kept()));
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(conn.as_mut().poll(&mut cx).is_pending());
        assert_eq!((timers(), conn.kept_until()), (0, None), "one deadline has waited: no timer");
        assert!(conn.as_mut().poll(&mut cx).is_pending());
        assert_eq!(timers(), 1);
        assert!(conn.kept_until().is_some_and(|until| until > tokio::time::Instant::now() + limit), "made, not set yet");
        for _ in 0..3 {
            tokio::time::advance(Duration::from_secs(1)).await;
            assert!(conn.as_mut().poll(&mut cx).is_pending());
            assert_eq!((timers(), conn.kept_until()), (1, Some(tokio::time::Instant::now() + limit)));
        }
    }
    assert_eq!(kept, [(false, false), (false, false), (true, false), (true, false), (true, false)]);
    assert_eq!(timers(), 0, "dropped with the connection");
}

/// A connection one of whose deadlines has waited, polled again with no deadline waiting for the
/// first time (its handler is still waiting, or its later requests do not wait), stays as it is:
/// it makes its timer only when a second deadline waits.
#[tokio::test(start_paused = true)]
async fn a_connection_makes_its_timer_only_when_a_second_deadline_waits() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let limit = Duration::from_secs(30);
    let mut polls = 0;
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            polls += 1;
            // Deadlines wait in the first, the sixth and the seventh poll.
            if matches!(polls, 1 | 6 | 7) {
                let mut timer = pin!(Timer::Unset);
                assert!(timer.as_mut().poll(limit, cx).is_pending());
                kept.push(timer.is_kept());
            }
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..5 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
            assert_eq!((timers(), conn.kept_until()), (0, None));
        }
        for _ in 0..2 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
            assert_eq!(timers(), 1);
        }
    }
    assert_eq!(kept, [false, false, true]);
}

/// The first number a connection is given is none of the values that say how many of a
/// connection's deadlines have waited. A connection numbered as one of those would be taken for
/// one that has made no timer, lend none, and make another timer at each later poll in which a
/// deadline waits. Whichever test's connection took the process's first number, this one reads
/// what that number was, after a connection of its own has taken one.
#[tokio::test(start_paused = true)]
async fn the_first_number_a_connection_is_given_is_none_of_the_states() {
    use crate::deadline::{first_number_is_no_state, Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = pin!(Timer::Unset);
        assert!(timer.as_mut().poll(Duration::from_secs(30), cx).is_pending());
        Poll::<()>::Pending
    })));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    for _ in 0..2 {
        assert!(conn.as_mut().poll(&mut cx).is_pending());
    }
    assert!(conn.kept_until().is_some(), "the connection has made its timer, so a number has been given");
    assert_eq!(first_number_is_no_state(), Some(true));
}

/// A connection that is done in the poll its second deadline waited in makes no timer on its way
/// out.
#[tokio::test(start_paused = true)]
async fn a_connection_done_where_its_second_deadline_waited_makes_no_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let mut polls = 0;
    let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = pin!(Timer::Unset);
        assert!(timer.as_mut().poll(Duration::from_secs(30), cx).is_pending());
        polls += 1;
        if polls == 2 {
            Poll::Ready(timer.is_kept())
        } else {
            Poll::Pending
        }
    })));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(conn.as_mut().poll(&mut cx).is_pending());
    assert_eq!(conn.as_mut().poll(&mut cx), Poll::Ready(false));
    assert_eq!((timers(), conn.kept_until()), (0, None));
}

/// A deadline dropped anywhere but in its connection's poll drops the timer it had, and the
/// connection, which makes its timer once, has none from then on: its deadlines make their own.
#[tokio::test]
async fn a_timer_whose_deadline_is_dropped_away_from_its_connection_is_dropped() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let limit = Duration::from_secs(30);
    let away = std::cell::RefCell::new(None);
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let mut timer = Box::pin(Timer::Unset);
            assert!(timer.as_mut().poll(limit, cx).is_pending());
            kept.push(timer.is_kept());
            if timer.is_kept() {
                // As a layer that moves its call to another task does.
                *away.borrow_mut() = Some(timer);
            }
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..3 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
        }
        assert_eq!((timers(), conn.kept_until()), (1, None), "the deadline has it");
        drop(away.borrow_mut().take());
        assert_eq!(timers(), 0, "dropped, not kept on the thread");
        for _ in 0..2 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
        }
        assert_eq!((timers(), conn.kept_until()), (0, None));
    }
    assert_eq!(kept, [false, false, true, false, false]);
}

/// A connection polled inside another's poll (a handler that blocks on a runtime of its own that
/// serves one) has its own timer and gives the thread back the outer connection's: each has its
/// own again afterwards, set by its own deadline.
#[tokio::test(start_paused = true)]
async fn a_connection_polled_inside_anothers_poll_keeps_its_own_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let (short, long) = (Duration::from_secs(10), Duration::from_secs(20));
    let mut kept = Vec::new();
    let inners = std::cell::Cell::new(false);
    let mut inner = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = pin!(Timer::Unset);
        assert!(timer.as_mut().poll(long, cx).is_pending());
        inners.set(timer.is_kept());
        Poll::<()>::Pending
    })));
    {
        let mut outer = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(short, cx).is_pending());
            assert!(inner.as_mut().poll(cx).is_pending());
            let inner = inners.get();
            // A deadline after the inner connection's poll finds the outer's timer taken, not
            // the inner's.
            let mut after = pin!(Timer::Unset);
            assert!(after.as_mut().poll(long, cx).is_pending());
            kept.push((timer.is_kept(), inner, after.is_kept()));
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..4 {
            assert!(outer.as_mut().poll(&mut cx).is_pending());
        }
        assert_eq!(outer.kept_until(), Some(tokio::time::Instant::now() + short));
        assert_eq!(timers(), 2);
    }
    assert_eq!(inner.kept_until(), Some(tokio::time::Instant::now() + long));
    assert_eq!(kept, [(false, false, false), (false, false, false), (true, true, false), (true, true, false)]);
    assert_eq!(timers(), 1, "the inner connection's, still");
}

/// How many deadlines have taken a connection's timer on this thread (`crate::deadline`).
fn taken() -> usize {
    crate::deadline::TAKEN.get()
}

/// The requests a connection is served wait on its timer once two of them have waited: the first
/// two to wait make their own, each after them takes the connection's, the one whose deadline
/// fires and the one after that too; a handler that does not wait takes none, and another
/// connection starts with its own first.
#[tokio::test]
async fn a_served_request_waits_on_its_connections_timer() {
    let (told, _heard) = tokio::sync::mpsc::unbounded_channel();
    let (addr, stop, server) = listening(waiting(told)).await;
    let before = taken();
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
    assert_eq!((taken() - before, timers()), (0, 0), "the connection's first to wait makes its own");
    assert_eq!(asked(&mut conn, "GET /quick").await.1, "quick");
    assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
    assert_eq!((taken() - before, timers()), (0, 1), "and its second, at which the connection makes its timer");
    for waited in 1..=4 {
        assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
        assert_eq!(taken() - before, waited);
    }
    assert_eq!(asked(&mut conn, "GET /quick").await.1, "quick");
    assert_eq!(taken() - before, 4, "a handler that does not wait takes none");
    late(&mut conn, "GET /never").await;
    assert_eq!(asked(&mut conn, "GET /wait").await.1, "done");
    assert_eq!(taken() - before, 6, "the deadline that fired, and the request after it");
    let mut other = tokio::net::TcpStream::connect(addr).await.unwrap();
    assert_eq!(asked(&mut other, "GET /wait").await.1, "done");
    assert_eq!(taken() - before, 6, "another connection's first makes its own");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A connection is polled with what it keeps for its deadlines while it drains at shutdown too: a
/// request whose head was still arriving when shutdown began, the connection's first and its
/// last, has the connection make its timer once a second deadline of its has waited, as it would
/// have before. One request has two deadlines here: its own, and that of a request its handler
/// serves through the app's router once it has waited itself.
#[tokio::test]
async fn a_connection_draining_at_shutdown_makes_its_timer_as_before() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let inner = waiting(told.clone()).router();
    let twice = get(move || {
        let (inner, told) = (inner.clone(), told.clone());
        async move {
            let _ = told.send(Told::Began);
            tokio::time::sleep(Duration::from_millis(20)).await;
            let _ = told.send(Told::Began);
            let res = inner.oneshot(Request::get("/wait").body(Body::empty()).unwrap()).await.unwrap();
            res.status().as_u16().to_string()
        }
    });
    let routes = Table::new().route("/quick", get(|| async { "quick" })).route("/twice", twice);
    let (addr, stop, server) = listening(App::new(Routes::from(routes))).await;
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    conn.write_all(b"GET /twice HTTP/1.1\r\n").await.unwrap();
    // A connection made after it has been answered, so the server has taken the first.
    let mut after = tokio::net::TcpStream::connect(addr).await.unwrap();
    assert_eq!(asked(&mut after, "GET /quick").await.1, "quick");
    stop.send(()).unwrap();
    // The rest of the head once shutdown has begun, which closes the listener.
    let closed = tokio::time::timeout(Duration::from_secs(10), async {
        while tokio::net::TcpStream::connect(addr).await.is_ok() {
            tokio::task::yield_now().await;
        }
    });
    closed.await.expect("shutdown closes the listener");
    assert_eq!(timers(), 0);
    conn.write_all(b"host: localhost\r\n\r\n").await.unwrap();
    // The handler says it began in the poll it first waits in, and this task runs after that poll.
    assert_eq!(heard.recv().await, Some(Told::Began));
    assert_eq!(timers(), 0, "one deadline of the connection's has waited");
    // And again in the poll the request it serves first waits in.
    assert_eq!(heard.recv().await, Some(Told::Began));
    assert_eq!(timers(), 1, "made in the poll its second deadline first waited in");
    let mut answer = String::new();
    conn.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("200"), "{answer}");
    tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
    assert_eq!(timers(), 0);
}

/// On a runtime with no clock a handler that waits is answered 500, as it was when every deadline
/// made its own timer (making one panics, inside the handler's catch), and the connection goes on
/// serving: it makes no timer of its own, which nothing would catch.
#[test]
fn a_runtime_with_no_clock_answers_500_and_goes_on_serving_the_connection() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
    runtime.block_on(async {
        let (told, _heard) = tokio::sync::mpsc::unbounded_channel();
        let (addr, _stop, server) = listening(waiting(told)).await;
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        for _ in 0..3 {
            let (status, body, _) = answered(&mut conn, "GET /never").await;
            assert_eq!(status, 500, "{body}");
        }
        assert_eq!(answered(&mut conn, "GET /quick").await.1, "quick");
        assert_eq!(timers(), 0);
        assert!(!server.is_finished());
    });
}

/// A connection polled where there is no clock, whose handler made its deadline's timer on a
/// runtime it had entered: the connection makes no timer (making one, at its second deadline to
/// wait, panics, and its poll catches that), and its deadlines go on making their own.
#[test]
fn a_connection_polled_where_there_is_no_clock_makes_no_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let entered = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let _entered = entered.enter();
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(Duration::from_secs(30), cx).is_pending());
            kept.push(timer.is_kept());
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..4 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
            assert_eq!((timers(), conn.kept_until()), (0, None));
        }
    }
    assert_eq!(kept, [false, false, false, false]);
}

/// A connection whose poll panics while a deadline has its timer has the timer back, and the
/// thread is as it was before the poll: a deadline polled next, where no connection is, makes its
/// own, and the connection's next deadline takes the connection's.
#[tokio::test(start_paused = true)]
async fn a_connection_whose_poll_panics_has_its_timer_back() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, panic::AssertUnwindSafe, pin::pin, task::Poll};
    let limit = Duration::from_secs(30);
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(limit, cx).is_pending());
            kept.push(timer.is_kept());
            assert_ne!(kept.len(), 3, "the third poll panics, as a handler no catch is around");
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        // Two deadlines that make their own, after which the connection has its timer.
        for _ in 0..2 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(std::panic::catch_unwind(AssertUnwindSafe(|| conn.as_mut().poll(&mut cx).is_pending())).is_err());
        let set = Some(tokio::time::Instant::now() + limit);
        assert_eq!((timers(), conn.kept_until()), (1, set), "back, as the deadline that panicked set it");
        let mut outside = pin!(Timer::Unset);
        assert!(outside.as_mut().poll(limit, &mut cx).is_pending());
        assert!(!outside.is_kept(), "no connection is being polled");
        assert!(conn.as_mut().poll(&mut cx).is_pending());
        assert_eq!((timers(), conn.kept_until()), (1, set));
    }
    assert_eq!(kept, [false, false, true, true]);
}

/// A deadline with one connection's timer, dropped inside another connection's poll, drops the
/// timer: it goes back only to the connection that made it, also where the connection being
/// polled has a number and its own timer is out with a deadline.
#[tokio::test(start_paused = true)]
async fn a_timer_dropped_in_another_connections_poll_is_not_given_to_that_connection() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let limit = Duration::from_secs(30);
    // The first connection's deadline with its timer, and the second's.
    let (away, held) = (std::cell::RefCell::new(None), std::cell::RefCell::new(None));
    let mut first = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = Box::pin(Timer::Unset);
        assert!(timer.as_mut().poll(limit, cx).is_pending());
        if timer.is_kept() {
            *away.borrow_mut() = Some(timer);
        }
        Poll::<()>::Pending
    })));
    let mut second = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = Box::pin(Timer::Unset);
        assert!(timer.as_mut().poll(limit * 2, cx).is_pending());
        if timer.is_kept() {
            *held.borrow_mut() = Some(timer);
        } else if held.borrow().is_some() {
            // The second connection's timer is out with its deadline; the first's is dropped here.
            drop(away.borrow_mut().take());
        }
        Poll::<()>::Pending
    })));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    for _ in 0..3 {
        assert!(first.as_mut().poll(&mut cx).is_pending());
        assert!(second.as_mut().poll(&mut cx).is_pending());
    }
    assert!(away.borrow().is_some() && held.borrow().is_some());
    assert_eq!((timers(), first.kept_until(), second.kept_until()), (2, None, None), "each deadline has its connection's");
    assert!(second.as_mut().poll(&mut cx).is_pending());
    assert!(away.borrow().is_none());
    assert_eq!((timers(), second.kept_until()), (1, None), "dropped, not given to the connection being polled");
    drop(held.borrow_mut().take());
    assert_eq!(timers(), 0);
}

/// A connection that has made no timer, polled inside the poll of one that has: its first two
/// deadlines make their own and do not take the outer connection's timer, which is the thread's
/// while the outer connection is polled.
#[tokio::test(start_paused = true)]
async fn a_new_connection_polled_inside_anothers_poll_does_not_take_its_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let (short, long) = (Duration::from_secs(10), Duration::from_secs(20));
    let inners = std::cell::Cell::new(None);
    let mut inner = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = pin!(Timer::Unset);
        assert!(timer.as_mut().poll(long, cx).is_pending());
        inners.set(Some(timer.is_kept()));
        Poll::<()>::Pending
    })));
    {
        let mut polls = 0;
        let mut outer = pin!(Keeps::new(std::future::poll_fn(|cx| {
            polls += 1;
            if polls <= 2 {
                // The outer connection's first two deadlines, the second of which has it make its
                // timer.
                let mut timer = pin!(Timer::Unset);
                assert!(timer.as_mut().poll(short, cx).is_pending());
            } else {
                assert!(inner.as_mut().poll(cx).is_pending());
            }
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..2 {
            assert!(outer.as_mut().poll(&mut cx).is_pending());
        }
        let unset = outer.kept_until();
        assert!(unset.is_some_and(|until| until > tokio::time::Instant::now() + long), "made, not set");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some(false), "the inner connection's first deadline makes its own");
        assert_eq!((timers(), outer.kept_until()), (1, unset), "the outer connection's timer is as it was");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some(false), "and so does its second, at which it makes its timer");
        assert_eq!((timers(), outer.kept_until()), (2, unset), "the outer connection's timer is as it was");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some(true), "the inner connection's third takes the inner's");
        assert_eq!(outer.kept_until(), unset);
    }
    assert_eq!(inner.kept_until(), Some(tokio::time::Instant::now() + long));
    assert_eq!(timers(), 1, "the inner connection's");
}

/// Two deadlines that first wait in one poll of such a connection (a handler that joins two
/// calls), inside the poll of a connection that has made its timer: the second finds the thread
/// told that a deadline has waited in this poll, and makes its own as the first did. Neither
/// takes the outer connection's timer.
#[tokio::test(start_paused = true)]
async fn two_deadlines_in_one_poll_of_a_new_connection_do_not_take_another_connections_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let (short, long) = (Duration::from_secs(10), Duration::from_secs(20));
    let inners = std::cell::Cell::new(None);
    let mut inner = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let (mut first, mut second) = (pin!(Timer::Unset), pin!(Timer::Unset));
        assert!(first.as_mut().poll(long, cx).is_pending());
        assert!(second.as_mut().poll(long, cx).is_pending());
        inners.set(Some((first.is_kept(), second.is_kept())));
        Poll::<()>::Pending
    })));
    {
        let mut polls = 0;
        let mut outer = pin!(Keeps::new(std::future::poll_fn(|cx| {
            polls += 1;
            if polls <= 2 {
                let mut timer = pin!(Timer::Unset);
                assert!(timer.as_mut().poll(short, cx).is_pending());
            } else {
                assert!(inner.as_mut().poll(cx).is_pending());
            }
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..2 {
            assert!(outer.as_mut().poll(&mut cx).is_pending());
        }
        let unset = outer.kept_until();
        assert!(unset.is_some_and(|until| until > tokio::time::Instant::now() + long), "made, not set");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some((false, false)), "both make their own in the inner connection's first poll");
        assert_eq!((timers(), outer.kept_until()), (1, unset), "the outer connection's timer is as it was");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some((false, false)), "and in its second, at which it makes its timer");
        assert_eq!((timers(), outer.kept_until()), (2, unset), "the outer connection's timer is as it was");
        assert!(outer.as_mut().poll(&mut cx).is_pending());
        assert_eq!(inners.get(), Some((true, false)), "then one takes the inner connection's and the other makes its own");
        assert_eq!(outer.kept_until(), unset);
    }
    assert_eq!(inner.kept_until(), Some(tokio::time::Instant::now() + long));
    assert_eq!(timers(), 1, "the inner connection's");
}

/// A deadline of the longest `Duration` there is sets its connection's timer 30 years off, as far
/// as tokio's own `sleep` waits, where that length added to the time would overflow and panic.
#[tokio::test(start_paused = true)]
async fn a_deadline_of_the_longest_duration_sets_the_connections_timer_30_years_off() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    let mut kept = Vec::new();
    {
        let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(Duration::MAX, cx).is_pending());
            kept.push(timer.is_kept());
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..2 {
            assert!(conn.as_mut().poll(&mut cx).is_pending());
        }
        // So that the time the third deadline sets is not the one the timer was made with.
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(conn.as_mut().poll(&mut cx).is_pending());
        let set = tokio::time::Instant::now() + Duration::from_secs(86400 * 365 * 30);
        assert_eq!((timers(), conn.kept_until()), (1, Some(set)));
    }
    assert_eq!(kept, [false, false, true]);
}

/// A deadline that has its connection's timer and is then polled somewhere else (a layer moved its
/// call to another task) is woken there when the timer fires: the timer keeps the waker of its
/// last poll, not the connection's.
#[tokio::test(start_paused = true)]
async fn a_kept_timer_wakes_what_polled_it_last() {
    use crate::deadline::{Keeps, Timer};
    use std::{
        future::Future,
        pin::pin,
        sync::atomic::{AtomicUsize, Ordering::Relaxed},
        task::Poll,
    };
    struct Woken(AtomicUsize);
    impl std::task::Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Relaxed);
        }
    }
    let limit = Duration::from_secs(30);
    let (conns, elsewhere) = (Arc::new(Woken(AtomicUsize::new(0))), Arc::new(Woken(AtomicUsize::new(0))));
    let away = std::cell::RefCell::new(None);
    let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
        let mut timer = Box::pin(Timer::Unset);
        assert!(timer.as_mut().poll(limit, cx).is_pending());
        if timer.is_kept() {
            *away.borrow_mut() = Some(timer);
        }
        Poll::<()>::Pending
    })));
    let waker = std::task::Waker::from(conns.clone());
    let mut cx = std::task::Context::from_waker(&waker);
    for _ in 0..3 {
        assert!(conn.as_mut().poll(&mut cx).is_pending());
    }
    let mut moved = away.borrow_mut().take().expect("the third deadline has the connection's timer");
    let waker = std::task::Waker::from(elsewhere.clone());
    let mut cx = std::task::Context::from_waker(&waker);
    assert!(moved.as_mut().poll(limit, &mut cx).is_pending());
    tokio::time::advance(limit + Duration::from_millis(1)).await;
    for _ in 0..3 {
        tokio::task::yield_now().await;
    }
    assert_eq!((conns.0.load(Relaxed), elsewhere.0.load(Relaxed)), (0, 1), "woken where it was polled last");
    assert!(moved.as_mut().poll(limit, &mut cx).is_ready());
}

/// A connection's timer that is left set, with no deadline having it (the connection sits idle,
/// or serves requests that do not wait), wakes the connection once when its time comes, not
/// before and not again, and the next deadline to wait sets it from then.
#[tokio::test(start_paused = true)]
async fn a_timer_left_set_wakes_its_connection_once_when_its_time_comes() {
    use crate::deadline::{Keeps, Timer};
    use std::{
        future::Future,
        pin::pin,
        sync::atomic::{AtomicUsize, Ordering::Relaxed},
        task::Poll,
    };
    struct Woken(AtomicUsize);
    impl std::task::Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Relaxed);
        }
    }
    async fn settled() {
        for _ in 0..3 {
            tokio::task::yield_now().await;
        }
    }
    let limit = Duration::from_secs(30);
    let woken = Arc::new(Woken(AtomicUsize::new(0)));
    let waits = std::cell::Cell::new(3);
    let mut conn = pin!(Keeps::new(std::future::poll_fn(|cx| {
        if waits.get() > 0 {
            waits.set(waits.get() - 1);
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(limit, cx).is_pending());
        }
        Poll::<()>::Pending
    })));
    let waker = std::task::Waker::from(woken.clone());
    let mut cx = std::task::Context::from_waker(&waker);
    for _ in 0..3 {
        assert!(conn.as_mut().poll(&mut cx).is_pending());
    }
    assert_eq!(conn.kept_until(), Some(tokio::time::Instant::now() + limit), "set by the third deadline");
    tokio::time::advance(limit - Duration::from_millis(2)).await;
    settled().await;
    assert_eq!(woken.0.load(Relaxed), 0, "not before its time");
    tokio::time::advance(Duration::from_millis(4)).await;
    settled().await;
    assert_eq!(woken.0.load(Relaxed), 1, "once, at its time");
    // Polls in which no deadline waits, then three deadlines' length of time.
    for _ in 0..5 {
        assert!(conn.as_mut().poll(&mut cx).is_pending());
    }
    tokio::time::advance(limit * 3).await;
    settled().await;
    assert_eq!(woken.0.load(Relaxed), 1, "and not again");
    waits.set(1);
    assert!(conn.as_mut().poll(&mut cx).is_pending());
    assert_eq!(conn.kept_until(), Some(tokio::time::Instant::now() + limit));
}

/// Deadlines on four threads: 64 connections, each a task that serves 40 requests one after
/// another, half with a handler that finishes first under a long limit and half with one that
/// never does under a short one; some deadlines are moved to another task after their first poll
/// and some connections are polled inside another's. Then 64 more that serve 80 requests each
/// under one limit a connection (4 to 7 ms), three with a handler that finishes 1 to 2 ms before
/// the limit and then one whose handler never does: each of those deadlines moves a timer that is
/// still set to a later time, which takes no lock and races with the timer driver reaching the
/// old time. No deadline fires before its limit, and every deadline whose handler never finishes
/// fires. (That a handler which finishes under its limit is answered is not held here: a thread
/// stalled for the limit between the handler's poll and the timer's has the timer fire, with a
/// timer a request too.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deadlines_on_four_threads_fire_and_none_before_its_limit() {
    use crate::deadline::{Keeps, Timer};
    use std::{future::Future, pin::pin, task::Poll};
    /// A request: how long it took when its deadline fired, `None` when its handler finished.
    async fn request(limit: Duration, work: Option<Duration>) -> Option<Duration> {
        let began = tokio::time::Instant::now();
        let mut handler = pin!(async move {
            match work {
                Some(work) => tokio::time::sleep(work).await,
                None => std::future::pending().await,
            }
        });
        let mut timer = pin!(Timer::Unset);
        std::future::poll_fn(|cx| {
            if handler.as_mut().poll(cx).is_ready() {
                return Poll::Ready(None);
            }
            timer.as_mut().poll(limit, cx).map(|()| Some(began.elapsed()))
        })
        .await
    }
    /// A connection's request `n`: odd ones finish first, even ones never finish.
    async fn one(conn: usize, n: usize) {
        if n % 2 == 1 {
            let fired = request(Duration::from_secs(600), Some(Duration::from_millis(1))).await;
            assert_eq!(fired, None, "connection {conn}, request {n}: before its limit");
            return;
        }
        let limit = Duration::from_millis(1 + ((conn + n) % 4) as u64);
        let mut never = Box::pin(request(limit, None));
        let first = std::future::poll_fn(|cx| Poll::Ready(never.as_mut().poll(cx))).await;
        let fired = match first {
            Poll::Ready(fired) => fired,
            // Moved to another task after its first poll here, as a layer may move its call.
            Poll::Pending if conn % 8 == 2 && n == 20 => tokio::spawn(never).await.unwrap(),
            Poll::Pending => never.await,
        };
        assert!(fired.is_some_and(|took| took >= limit), "connection {conn}, request {n}: {fired:?} of {limit:?}");
    }
    async fn served(conn: usize) {
        for n in 0..40 {
            one(conn, n).await;
            // A connection polled inside this one's poll.
            if conn % 8 == 1 && n % 10 == 4 {
                Keeps::new(async move {
                    for n in 0..4 {
                        one(conn, n).await;
                    }
                })
                .await;
            }
        }
    }
    /// A connection all of whose requests have one limit: three handlers that finish just under
    /// it, then one that never does.
    async fn steady(conn: usize) {
        let limit = Duration::from_millis(4 + (conn % 4) as u64);
        for n in 0..80 {
            let work = (n % 4 != 3).then(|| limit - Duration::from_micros(1000 + ((conn * 7 + n * 131) % 1000) as u64));
            let fired = request(limit, work).await;
            assert!(fired.is_none_or(|took| took >= limit), "connection {conn}, request {n}: {fired:?} of {limit:?}");
            assert!(work.is_some() || fired.is_some(), "connection {conn}, request {n}: its deadline fires");
        }
    }
    let conns: Vec<_> = (0..64).map(|conn| tokio::spawn(Keeps::new(served(conn)))).collect();
    let all = async {
        for conn in conns {
            conn.await.unwrap();
        }
    };
    tokio::time::timeout(Duration::from_secs(60), all).await.expect("every deadline fired");
    let conns: Vec<_> = (0..64).map(|conn| tokio::spawn(Keeps::new(steady(conn)))).collect();
    let all = async {
        for conn in conns {
            conn.await.unwrap();
        }
    };
    tokio::time::timeout(Duration::from_secs(60), all).await.expect("every deadline under one limit fired");
}

/// An inner request on a handler's own runtime can borrow the connection's timer, which belongs
/// to the runtime that polls the connection. If that runtime shuts down while the deadline waits
/// on the timer, its next poll panics inside the handler's catch. The inner request is answered
/// 500, not the 503 this request, which has no body, would get if its deadline fired
/// (`docs/design/077-deadline-timer.md`, cost 6).
#[test]
fn a_request_on_a_handlers_own_runtime_is_answered_500_once_the_connections_runtime_has_shut_down() {
    use std::{
        future::{poll_fn, Future},
        pin::pin,
        task::Poll,
        time::Instant,
    };
    use tokio::io::AsyncWriteExt;
    const WAIT: Duration = Duration::from_secs(10);
    const DEADLINE: Duration = Duration::from_secs(60);
    let outer = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let (armed, mut arming) = tokio::sync::mpsc::unbounded_channel();
    // The inner answer cannot be sent to the client once the outer runtime is gone.
    let (saw, seen) = std::sync::mpsc::channel();
    // Dropped when the test ends, also when it fails: an inner request still waiting then gives
    // up, so its thread does not stay blocked on a timer nothing will fire.
    let (over, gone) = tokio::sync::watch::channel(());
    let inner_routes = Table::new().route("/never", get(std::future::pending::<&'static str>));
    let inner = App::new(Routes::from(inner_routes)).deadline(DEADLINE).dev(true).router();
    let relay = get(move || {
        let (inner, armed, saw, mut gone) = (inner.clone(), armed.clone(), saw.clone(), gone.clone());
        async move {
            tokio::task::block_in_place(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                let answered = runtime.block_on(async {
                    let request = Request::get("/never").header("accept", "text/html").body(Body::empty()).unwrap();
                    let mut gone = pin!(gone.changed());
                    let began = Instant::now();
                    let before = taken();
                    let mut armed = Some(armed);
                    let mut answer = pin!(async move {
                        let mut head = pin!(inner.oneshot(request));
                        let res = poll_fn(|cx| {
                            let polled = head.as_mut().poll(cx);
                            if let Some(armed) = armed.take() {
                                assert!(polled.is_pending(), "the inner request waits on its deadline");
                                assert_eq!(taken() - before, 1, "the inner deadline borrowed the connection's timer");
                                // Counted at reset, and the request's pending poll has now armed it.
                                let _ = armed.send(());
                            }
                            polled
                        })
                        .await
                        .unwrap();
                        // Timed where it was answered, not where the test's thread reads it.
                        let took = began.elapsed();
                        let status = res.status().as_u16();
                        let body = res.into_body().collect().await.unwrap().to_bytes();
                        (status, body, took)
                    });
                    poll_fn(|cx| {
                        let polled = answer.as_mut().poll(cx);
                        // The answer first: the test's end never takes one that is ready away.
                        if polled.is_pending() && gone.as_mut().poll(cx).is_ready() {
                            return Poll::Ready(None);
                        }
                        polled.map(Some)
                    })
                    .await
                });
                let Some((status, body, took)) = answered else { return String::new() };
                let _ = saw.send((status, body, took));
                status.to_string()
            })
        }
    });
    let warm_up = get(|| async {
        let (counted, waited) = tokio::sync::oneshot::channel();
        crate::deadline::WAITED_POLL.set(Some(counted));
        waited.await.expect("the connection counted this deadline in a pending poll");
        "done"
    });
    let routes = Table::new().route("/wait", warm_up).route("/inner/never", relay);
    let (open, borrowed) = outer.block_on(async {
        let (addr, stop, server) = listening(App::new(Routes::from(routes))).await;
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        // Each answer is held until its deadline's wait counts. Only then send the next request.
        for _ in 0..2 {
            let (status, body, _) = asked(&mut conn, "GET /wait").await;
            assert_eq!((status, body.as_str()), (200, "done"));
        }
        conn.write_all(b"GET /inner/never HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let borrowed = tokio::time::timeout(WAIT, arming.recv()).await;
        ((conn, stop, server), borrowed)
    });
    outer.shutdown_background();
    borrowed.expect("the inner request armed the connection's timer in time").expect("the inner request reports arming");
    let (status, body, took) =
        seen.recv_timeout(WAIT).expect("the inner request answered after the connection's runtime shut down");
    assert!(took < DEADLINE, "the inner request answered before its deadline: {took:?}");
    assert_eq!(status, 500, "answered 500 once the connection's runtime has shut down");
    let body = String::from_utf8_lossy(&body);
    // The first is what tokio 1.54.1 panics with here, at the timer's check that its runtime is
    // running. The second is its error for a timer whose driver has shut down, which this test
    // was not seen to reach: allowed for a tokio that reports the shutdown through the timer's
    // result instead.
    assert!(
        body.contains("the handler panicked: A Tokio 1.x context was found, but it is being shutdown.")
            || body.contains("the handler panicked: timer error: the timer is shutdown"),
        "{body}"
    );
    drop((open, over));
}

/// A deadline polled while its thread ends, after the thread's place for a connection's timer is
/// gone (a connection kept in a thread-local and polled by that thread-local's destructor), makes
/// its own timer, as one does wherever its connection's is not to be had.
#[test]
fn a_deadline_polled_while_its_thread_ends_makes_its_own_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{cell::RefCell, future::Future, pin::pin, task::Poll};
    struct AtEnd(RefCell<Option<Box<dyn FnOnce()>>>);
    impl Drop for AtEnd {
        fn drop(&mut self) {
            if let Some(run) = self.0.get_mut().take() {
                run();
            }
        }
    }
    thread_local!(static AT_END: AtEnd = const { AtEnd(RefCell::new(None)) });
    let (said, heard) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        // A thread's locals are destroyed last made first: tokio's is made here, then this
        // test's, and the one a connection's timer is lent to at the connection's third poll
        // below, so that one is gone when this test's destructor runs and tokio's is not.
        drop(runtime.enter());
        AT_END.with(|_| ());
        let kept = said.clone();
        let mut conn = Box::pin(Keeps::new(std::future::poll_fn(move |cx| {
            let mut timer = pin!(Timer::Unset);
            assert!(timer.as_mut().poll(Duration::from_secs(30), cx).is_pending());
            let _ = kept.send(timer.is_kept());
            Poll::<()>::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        {
            let _entered = runtime.enter();
            for _ in 0..3 {
                assert!(conn.as_mut().poll(&mut cx).is_pending());
            }
        }
        AT_END.with(|at_end| {
            *at_end.0.borrow_mut() = Some(Box::new(move || {
                let _entered = runtime.enter();
                let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
                let polled = conn.as_mut().poll(&mut cx).is_pending();
                let _ = said.send(polled);
                drop(conn);
            }));
        });
    });
    thread.join().expect("the thread ends without a panic");
    let all: Vec<bool> = heard.try_iter().collect();
    // Its own, its own, the connection's, and its own while the thread ends; then that the
    // connection's poll came back.
    assert_eq!(all, [false, false, true, false, true]);
}

/// A deadline that has its connection's timer and is dropped in the connection's poll while the
/// thread ends, after the thread's place for that timer is gone, drops the timer: there is
/// nowhere left to give it back to.
#[test]
fn a_deadline_dropped_while_its_thread_ends_drops_its_connections_timer() {
    use crate::deadline::{Keeps, Timer};
    use std::{
        cell::{Cell, RefCell},
        future::Future,
        rc::Rc,
        task::Poll,
    };
    struct AtEnd(RefCell<Option<Box<dyn FnOnce()>>>);
    impl Drop for AtEnd {
        fn drop(&mut self) {
            if let Some(run) = self.0.get_mut().take() {
                run();
            }
        }
    }
    thread_local!(static AT_END: AtEnd = const { AtEnd(RefCell::new(None)) });
    let (said, heard) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        // tokio's local, then this test's, then (at the connection's third poll) the one its timer
        // is lent to, which is therefore gone when this test's destructor runs.
        drop(runtime.enter());
        AT_END.with(|_| ());
        // The deadline that has the connection's timer, and whether the thread is ending.
        let (away, ending) = (Rc::new(RefCell::new(None)), Rc::new(Cell::new(false)));
        let (held, ends) = (away.clone(), ending.clone());
        let mut conn = Box::pin(Keeps::new(std::future::poll_fn(move |cx| {
            if ends.get() {
                drop(held.borrow_mut().take());
                return Poll::<()>::Pending;
            }
            let mut timer = Box::pin(Timer::Unset);
            assert!(timer.as_mut().poll(Duration::from_secs(30), cx).is_pending());
            if timer.is_kept() {
                *held.borrow_mut() = Some(timer);
            }
            Poll::Pending
        })));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        {
            let _entered = runtime.enter();
            for _ in 0..3 {
                assert!(conn.as_mut().poll(&mut cx).is_pending());
            }
        }
        let _ = said.send((away.borrow().is_some(), timers()));
        AT_END.with(|at_end| {
            *at_end.0.borrow_mut() = Some(Box::new(move || {
                let _entered = runtime.enter();
                ending.set(true);
                let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
                assert!(conn.as_mut().poll(&mut cx).is_pending());
                let _ = said.send((away.borrow().is_some(), timers()));
                drop(conn);
            }));
        });
    });
    thread.join().expect("the thread ends without a panic");
    let all: Vec<(bool, isize)> = heard.try_iter().collect();
    // The deadline has the connection's one timer; dropped while the thread ends, so is the timer.
    assert_eq!(all, [(true, 1), (false, 0)]);
}

/// How late a deadline's answer is, for a comparison of two builds: 200 requests whose handler
/// never answers, one after another on one kept-alive connection, each answered at the deadline
/// (50 ms); prints the least, the median and the most its answer took past that. `cargo test
/// --release -p corten-run --lib -- --ignored --exact --nocapture
/// tests::server::how_late_a_deadlines_answer_is`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore]
async fn how_late_a_deadlines_answer_is() {
    const EACH: Duration = Duration::from_millis(50);
    let routes = Table::new()
        .route(
            "/wait",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(1)).await;
                "done"
            }),
        )
        .route("/never", get(std::future::pending::<&'static str>));
    let (addr, stop, server) = listening(App::new(Routes::from(routes)).deadline(EACH)).await;
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut past = Vec::new();
    for _ in 0..200 {
        asked(&mut conn, "GET /wait").await;
        let (status, _, took) = asked(&mut conn, "GET /never").await;
        assert_eq!(status, 503);
        past.push(took.checked_sub(EACH).expect("not before the deadline"));
    }
    past.sort();
    println!("past the deadline: least {:?}, median {:?}, most {:?}", past[0], past[past.len() / 2], past[past.len() - 1]);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A request's extension map that its extractors give back is kept for the next request read on
/// the thread, empty: the values it held are dropped as it is given back. One that holds seven
/// entries is kept and one that holds eight is not; neither is one whose value panics as it is
/// dropped, nor an empty one where a spare was kept before it, which stays in place; an empty
/// one is kept where none is.
#[test]
fn a_given_back_extension_map_comes_back_empty() {
    use crate::h1::head::{give_back_extensions, spare_extensions, KEPT_EXTENSIONS};
    use std::sync::Arc;
    #[derive(Clone)]
    struct Mark(#[allow(dead_code)] Arc<()>);
    #[derive(Clone)]
    struct PanicsAsDropped;
    impl Drop for PanicsAsDropped {
        fn drop(&mut self) {
            panic!("an extension's drop");
        }
    }
    let kept = || KEPT_EXTENSIONS.with(std::cell::Cell::get);
    let held = Arc::new(());
    let mut used = spare_extensions();
    used.insert(Mark(held.clone()));
    let before = kept();
    give_back_extensions(used);
    assert_eq!(kept(), before + 1, "kept");
    assert_eq!(Arc::strong_count(&held), 1, "its value dropped as it was given back");
    let spare = spare_extensions();
    assert!(spare.is_empty() && spare.get::<Mark>().is_none());
    assert_eq!(kept(), before + 1);
    // Seven entries, as many as the table a map grows to at its fourth holds, are kept; eight are
    // not.
    let mut seven = spare;
    seven.insert(Mark(held.clone()));
    seven.insert(1u8);
    seven.insert(1u16);
    seven.insert(1u32);
    seven.insert(1u64);
    seven.insert(1u128);
    seven.insert(1i8);
    give_back_extensions(seven);
    assert_eq!((kept(), Arc::strong_count(&held)), (before + 2, 1), "kept, and its values dropped");
    let mut many = spare_extensions();
    assert!(many.is_empty());
    many.insert(Mark(held.clone()));
    many.insert(1u8);
    many.insert(1u16);
    many.insert(1u32);
    many.insert(1u64);
    many.insert(1u128);
    many.insert(1i8);
    many.insert(1i16);
    give_back_extensions(many);
    assert_eq!((kept(), Arc::strong_count(&held)), (before + 2, 1), "not kept, and dropped");
    assert!(spare_extensions().is_empty());
    // An empty map given back, with no table or with one, does not take the place of the spare
    // that was kept before it.
    let mut kept_one = spare_extensions();
    kept_one.insert(1u8);
    give_back_extensions(kept_one);
    assert_eq!(kept(), before + 3);
    give_back_extensions(http::Extensions::new());
    let mut emptied = http::Extensions::new();
    emptied.insert(1u8);
    emptied.remove::<u8>();
    give_back_extensions(emptied);
    assert_eq!(kept(), before + 3, "the spare kept before them stays");
    let mut panics = http::Extensions::new();
    panics.insert(Mark(held.clone()));
    panics.insert(PanicsAsDropped);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| give_back_extensions(panics))).is_err());
    // Whether its other value is dropped depends on the order the map drops them in.
    assert_eq!(kept(), before + 3, "not kept");
    let next = spare_extensions();
    assert!(next.is_empty() && next.get::<Mark>().is_none());
    // Where the thread keeps none, an empty map is kept: a planned answer's map comes back so.
    give_back_extensions(next);
    assert_eq!(kept(), before + 4, "kept where none was");
    give_back_extensions(http::Extensions::new());
    assert_eq!(kept(), before + 4, "the empty one kept stays");
}

/// A route's extractor that takes the router's value out of the request's extension map and puts
/// one of its own in, so the map holds as many values as the router left in it.
struct Marks;

/// How many values [`Marks`] has put in a request's map that are not dropped yet.
static MARKS_HELD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many values the last request [`Marks`] read held in its map.
static MARKS_FOUND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Mark;

impl Clone for Mark {
    fn clone(&self) -> Self {
        Mark::new()
    }
}

impl Mark {
    fn new() -> Self {
        MARKS_HELD.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Mark
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        MARKS_HELD.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl<S: Sync> crate::extract::FromRequestParts<S> for Marks {
    type Rejection = std::convert::Infallible;

    /// Under a path ending `/panics` it panics after putting its value in.
    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        MARKS_FOUND.store(parts.extensions.len(), std::sync::atomic::Ordering::SeqCst);
        assert!(parts.extensions.get::<Mark>().is_none(), "a value of an earlier request");
        let matched = parts.extensions.remove::<crate::router::MatchedPath>().expect("the router's own");
        assert_eq!(matched.as_str(), parts.uri.path(), "this request's route");
        parts.extensions.insert(Mark::new());
        if parts.uri.path().ends_with("/panics") {
            panic!("an extractor");
        }
        Ok(Marks)
    }
}

/// Requests read one after another on one thread each find their extension map holding only what
/// was put in it for them, whatever the request before put in its own, including one whose
/// extractor panicked with its value in the map; the values are dropped with each request.
#[tokio::test(flavor = "current_thread")]
async fn a_request_finds_no_value_of_an_earlier_one_in_its_extension_map() {
    use crate::h1::head::KEPT_EXTENSIONS;
    use std::sync::atomic::Ordering::SeqCst;
    let routes = Table::new()
        .route("/marks", get(|_: Marks| async { "marked" }))
        .route("/marks/panics", get(|_: Marks| async { "never" }));
    let (addr, stop, server) = listening(App::new(Routes::from(routes))).await;
    let kept = || KEPT_EXTENSIONS.with(std::cell::Cell::get);
    let json = "accept: application/json\r\n";
    let before = kept();
    for _ in 0..3 {
        assert!(raw_get(addr, "/marks", json).await.starts_with("HTTP/1.1 200"));
        assert_eq!(MARKS_HELD.load(SeqCst), 0);
    }
    let found = MARKS_FOUND.load(SeqCst);
    assert_eq!(kept(), before + 3, "each map, of {found} values, was kept for the next request");
    assert!(raw_get(addr, "/marks/panics", json).await.starts_with("HTTP/1.1 500"));
    assert_eq!((kept(), MARKS_HELD.load(SeqCst)), (before + 3, 0), "not kept");
    for _ in 0..2 {
        assert!(raw_get(addr, "/marks", json).await.starts_with("HTTP/1.1 200"));
    }
    assert_eq!((kept(), MARKS_HELD.load(SeqCst)), (before + 5, 0));
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A request written behind a compact answer's, on one connection and in one write, is read in
/// maps that held the requests before it; its extractors find only what is its own there: its
/// own route, its own header fields, as a request alone on a connection finds them.
#[tokio::test(flavor = "current_thread")]
async fn a_request_behind_a_compact_answer_finds_nothing_of_the_ones_before() {
    use crate::h1::head::{KEPT_EXTENSIONS, KEPT_HEADERS};
    use tokio::io::AsyncWriteExt;
    let (addr, stop, server) = listening(App::new(compact_then_fields::router())).await;
    let fields = "GET /fields HTTP/1.1\r\nhost: localhost\r\nx-second: 2\r\n\r\n";
    let mut alone = tokio::net::TcpStream::connect(addr).await.unwrap();
    alone.write_all(fields.as_bytes()).await.unwrap();
    let (head, expected) = read_answer(&mut alone).await;
    assert!(head.starts_with("http/1.1 200") && expected.contains("x-second=2"), "{head}{expected}");
    let kept = || (KEPT_HEADERS.with(std::cell::Cell::get), KEPT_EXTENSIONS.with(std::cell::Cell::get));
    let before = kept();
    let ping = |extra: &str| format!("GET /ping HTTP/1.1\r\nhost: localhost\r\n{extra}\r\n");
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    conn.write_all(format!("{}{}{fields}", ping(""), ping("x-first: 1\r\n")).as_bytes()).await.unwrap();
    for at in 1..=2 {
        assert_eq!(read_answer(&mut conn).await.1, "pong", "ping {at}");
    }
    let (head, seen) = read_answer(&mut conn).await;
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert_eq!(seen, expected, "nothing of the pings");
    let after = kept();
    assert!(after.0 > before.0 && after.1 > before.1, "the pings gave their maps back: {before:?} {after:?}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// A URL-only route whose plain answer is compact, beside one whose extractor reads a request's
/// header fields and extension map.
#[crate::routes]
mod compact_then_fields {
    #[route("/ping", get = compact_ping, unstaged)]
    pub struct Ping;

    #[route("/fields", get = fields_seen)]
    pub struct Fields;
}

async fn compact_ping() -> &'static str {
    "pong"
}

async fn fields_seen(Seen(seen): Seen) -> String {
    seen
}

/// What a request's extractors find of it: the number of values in its extension map, the route
/// among them, and its header fields.
struct Seen(String);

impl<S: Sync> crate::extract::FromRequestParts<S> for Seen {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        let route = parts.extensions.get::<crate::router::MatchedPath>().map(|matched| matched.as_str().to_owned());
        let mut fields: Vec<_> =
            parts.headers.iter().map(|(name, value)| format!("{name}={}", String::from_utf8_lossy(value.as_bytes()))).collect();
        fields.sort();
        Ok(Seen(format!("{} {route:?} {}", parts.extensions.len(), fields.join(","))))
    }
}

/// A request's header map given back with exactly an answer's room comes back empty, with that
/// room, for the next answer made on the thread, and only once; a map given back while one is
/// kept, or with other room, is not kept, and an answer with none kept gets a new map of the
/// same room.
#[test]
fn a_given_back_header_map_is_the_next_answers_once() {
    use crate::h1::head::{answer_headers, give_back_headers, KEPT_HEADERS};
    use crate::response::{APP_HEADERS, COMPACT_HEADERS};
    let kept = || KEPT_HEADERS.with(std::cell::Cell::get);
    let before = kept();
    let mut used = answer_headers();
    assert_eq!((used.capacity(), used.len()), (APP_HEADERS, 0), "a new map has an answer's room");
    used.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    used.append(header::VARY, HeaderValue::from_static("accept"));
    used.append(header::VARY, HeaderValue::from_static("cookie"));
    give_back_headers(used);
    assert_eq!(kept(), before + 1);
    let mut second = HeaderMap::with_capacity(APP_HEADERS);
    second.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    give_back_headers(second);
    assert_eq!(kept(), before + 1, "one map is kept at a time");
    let again = answer_headers();
    assert_eq!((again.capacity(), again.len(), again.iter().count()), (APP_HEADERS, 0, 0), "emptied");
    assert_eq!(answer_headers().capacity(), APP_HEADERS, "taken once; then a new one");
    let mut wide = HeaderMap::with_capacity(APP_HEADERS + 1);
    wide.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    for other in [HeaderMap::new(), HeaderMap::with_capacity(3), wide] {
        assert!(![APP_HEADERS, COMPACT_HEADERS].contains(&other.capacity()));
        give_back_headers(other);
    }
    assert_eq!(kept(), before + 1, "a map with other room is freed");
    assert_eq!((answer_headers().capacity(), answer_headers().len()), (APP_HEADERS, 0));
}

/// A request's header map given back with a compact answer's room comes back empty, with that
/// room, for the next compact answer made on the thread, and only once, apart from the maps kept
/// for ordinary answers; with none kept, a compact answer's map has no room until its first
/// header gives it that room.
#[test]
fn a_given_back_compact_header_map_is_the_next_compact_answers_once() {
    use crate::h1::head::{answer_headers, compact_headers, give_back_headers, KEPT_HEADERS};
    use crate::response::COMPACT_HEADERS;
    let kept = || KEPT_HEADERS.with(std::cell::Cell::get);
    let mut first = compact_headers();
    assert_eq!(first.capacity(), 0, "none kept yet");
    first.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    assert_eq!(first.capacity(), COMPACT_HEADERS, "its first header gives a compact answer's room");
    let before = kept();
    give_back_headers(first);
    let mut second = HeaderMap::with_capacity(COMPACT_HEADERS);
    second.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    give_back_headers(second);
    assert_eq!(kept(), before + 1, "one compact map is kept at a time");
    assert_eq!(answer_headers().len(), 0);
    assert_ne!(answer_headers().capacity(), COMPACT_HEADERS, "not an ordinary answer's");
    let again = compact_headers();
    assert_eq!((again.capacity(), again.len(), again.iter().count()), (COMPACT_HEADERS, 0, 0), "emptied");
    assert_eq!(compact_headers().capacity(), 0, "taken once");
}

/// On one connection, a staged route's body reader and URL reader give the request's header map
/// back, the answer takes it, and the body reader gives its extension map back for the next
/// request; each answer is the one the first request on the connection got, made in a new map.
#[tokio::test(flavor = "current_thread")]
async fn a_staged_reader_gives_the_request_s_maps_back() {
    use crate::h1::head::{KEPT_EXTENSIONS, KEPT_HEADERS, TAKEN_HEADERS};
    let routes = Table::new()
        .route("/text", get(|body: String| async move { format!("read {}", body.len()) }))
        .route("/url", get(|uri: crate::http::Uri| async move { format!("at {}", uri.path()) }));
    let (addr, stop, server) = listening(App::new(Routes::from(routes))).await;
    let kept = || (KEPT_HEADERS.with(std::cell::Cell::get), KEPT_EXTENSIONS.with(std::cell::Cell::get));
    /// The answer to `GET path` on `conn`, its head without its date.
    async fn ask(conn: &mut tokio::net::TcpStream, path: &str) -> (String, String) {
        use tokio::io::AsyncWriteExt;
        let request = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\naccept: text/plain\r\n\r\n");
        conn.write_all(request.as_bytes()).await.unwrap();
        let (head, body) = read_answer(conn).await;
        (head.lines().filter(|line| !line.starts_with("date: ")).collect::<Vec<_>>().join("\n"), body)
    }
    for path in ["/text", "/url"] {
        let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
        // The first request is decoded in a new map, which grows to less than an answer's room.
        let first = ask(&mut conn, path).await;
        assert!(first.0.starts_with("http/1.1 200"), "{path}: {first:?}");
        let (headers, extensions) = kept();
        let taken = TAKEN_HEADERS.with(std::cell::Cell::get);
        for at in 1..=3 {
            assert_eq!(ask(&mut conn, path).await, first, "{path}");
            assert_eq!(kept().0, headers + at, "{path}: the request's map was given back");
            assert_eq!(TAKEN_HEADERS.with(std::cell::Cell::get), taken + at, "{path}: the answer took it");
        }
        if path == "/text" {
            assert!(kept().1 > extensions, "{path}: the extension map was kept");
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// An unstaged route whose handler reads only the URL gives back a request's map with an answer's
/// room, or a compact answer's, before it runs, and its plain answer takes it: the answer is the
/// one a request decoded in a small map gets, which is made in a small map.
#[tokio::test(flavor = "current_thread")]
async fn an_unstaged_url_reader_gives_an_answer_s_map_back() {
    use crate::h1::head::{KEPT_HEADERS, TAKEN_HEADERS};
    let (addr, stop, server) = listening(App::new(super::unstaged::unstaged_url::router())).await;
    let counts = || (KEPT_HEADERS.with(std::cell::Cell::get), TAKEN_HEADERS.with(std::cell::Cell::get));
    /// The answer to `GET /ping` with `fields` on `conn`, its head without its date.
    async fn ask(conn: &mut tokio::net::TcpStream, fields: &str) -> (String, String) {
        use tokio::io::AsyncWriteExt;
        let request = format!("GET /ping HTTP/1.1\r\nhost: localhost\r\n{fields}\r\n");
        conn.write_all(request.as_bytes()).await.unwrap();
        let (head, body) = read_answer(conn).await;
        (head.lines().filter(|line| !line.starts_with("date: ")).collect::<Vec<_>>().join("\n"), body)
    }
    // One field: decoded in a new map with less than an answer's room, so nothing is given back.
    let mut small = tokio::net::TcpStream::connect(addr).await.unwrap();
    let before = counts();
    let narrow = ask(&mut small, "").await;
    assert!(narrow.0.starts_with("http/1.1 200") && narrow.1 == "pong", "{narrow:?}");
    assert_eq!(counts(), before, "a small map is not given back");
    // Behind it the connection decodes each request in that answer's map, which has a compact
    // answer's room: given back, and taken by the next compact answer. The handler reads nothing,
    // so the request's extension map, which holds the route it matched, is the next request's.
    let extensions = || crate::h1::head::KEPT_EXTENSIONS.with(std::cell::Cell::get);
    let kept_extensions = extensions();
    for at in 1..=2 {
        assert_eq!(ask(&mut small, "").await, narrow, "small request {at}");
        assert_eq!(counts(), (before.0 + at, before.1 + at), "small request {at}: given back and taken");
        assert_eq!(extensions(), kept_extensions + at, "small request {at}: its extension map was kept");
    }
    let before = counts();
    // Eight fields: decoded in a new map with exactly an answer's room, given back, and taken;
    // after that the connection decodes each request in the answer's map, which has that room.
    let wide = "accept: text/plain\r\naccept-language: en\r\ncache-control: no-cache\r\npragma: no-cache\r\n\
                user-agent: test\r\nx-one: 1\r\nx-two: 2\r\n";
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    for (at, fields) in [(1, wide), (2, ""), (3, wide)] {
        assert_eq!(ask(&mut conn, fields).await, narrow, "request {at}");
        assert_eq!(counts(), (before.0 + at, before.1 + at), "request {at}: given back and taken");
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// The public way to serve an app with a stop of its own, `app.server().serve_on(listeners, app,
/// stop)`, is the server `serve` gives it: its switch and its tunnel are handed off, and their
/// work is told when that server stops, while a second server's is left alone.
#[tokio::test]
async fn an_app_on_its_own_server_tells_the_work_it_handed_off() {
    use own_stop::*;
    let (mut first, mut second) =
        (serve_by(By::Server, false, false, |app| app).await, serve_by(By::Server, false, false, |app| app).await);
    let (work, others) = (open(&mut first).await, open(&mut second).await);
    untold(&mut first, &work, "before the stop");
    first.stop();
    tokio::time::timeout(WAIT, &mut first.server).await.expect("the server returns without its callbacks").unwrap().unwrap();
    told(&mut first, &work, "the stopped server").await;
    untold(&mut second, &others, "the server that has not stopped");
    closes_when_dropped(work, "after the server returned").await;
    second.stop();
    tokio::time::timeout(WAIT, &mut second.server).await.expect("the second server returns").unwrap().unwrap();
    told(&mut second, &others, "the second server").await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_an_app_on_its_own_server_tells_the_work_it_handed_off() {
    use own_stop::*;
    let mut served = serve_by(By::Server, true, false, |app| app).await;
    let work = open(&mut served).await;
    untold(&mut served, &work, "before the stop");
    served.stop();
    tokio::time::timeout(WAIT, &mut served.server).await.expect("the server returns without its callbacks").unwrap().unwrap();
    told(&mut served, &work, "the stopped server").await;
}

/// A router taken out of its app and given to a `Server` is served on Corten's own connection:
/// its route that takes `Upgrade` switches, and the work is told when that server stops, from
/// the first day it can switch there. It offers no tunnel, which is an app's setting: its
/// `CONNECT` is the `501` a tower service's is, and the endpoint's handler, which may open its
/// connection to the target before it asks for the tunnel, does not run.
#[tokio::test]
async fn a_bare_router_on_a_server_switches_tells_its_work_and_offers_no_tunnel() {
    a_router_on_a_server_switches(own_stop::By::Bare, false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_a_bare_router_on_a_server_switches_tells_its_work_and_offers_no_tunnel() {
    a_router_on_a_server_switches(own_stop::By::Bare, true).await;
}

/// The same where the router is behind a tower service, whose connection makes the offer and
/// commits the switch by the same rule.
#[tokio::test]
async fn a_router_behind_a_service_on_a_server_switches_tells_its_work_and_offers_no_tunnel() {
    a_router_on_a_server_switches(own_stop::By::Tower, false).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_a_router_behind_a_service_on_a_server_switches_tells_its_work_and_offers_no_tunnel() {
    a_router_on_a_server_switches(own_stop::By::Tower, true).await;
}

async fn a_router_on_a_server_switches(by: own_stop::By, per_core: bool) {
    use own_stop::*;
    use tokio::io::AsyncReadExt;
    let (mut first, mut second) =
        (serve_by(by, per_core, false, |app| app).await, serve_by(by, per_core, false, |app| app).await);
    let mut open = Vec::new();
    for served in [&mut first, &mut second] {
        let mut tunnel = send(served.addr, CONNECT).await;
        head(&mut tunnel, b"HTTP/1.1 501").await;
        let mut rest = Vec::new();
        tokio::time::timeout(WAIT, tunnel.read_to_end(&mut rest)).await.expect("a refused CONNECT closes").unwrap();
        assert!(served.held.try_recv().is_err(), "the endpoint's handler does not run");
        assert!(served.started.try_recv().is_err(), "a refused tunnel starts nothing");
        let elsewhere = String::from_utf8(WS.to_vec()).unwrap().replacen("\r\n", "\r\norigin: https://elsewhere.test\r\n", 1);
        head(&mut send(served.addr, elsewhere.as_bytes()).await, b"HTTP/1.1 403").await;
        assert!(served.held.try_recv().is_err(), "another site's page does not reach the handler");
        let mut ws = send(served.addr, WS).await;
        head(&mut ws, b"HTTP/1.1 101").await;
        let switch = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the switch's callback").unwrap();
        open.push([(ws, switch)]);
    }
    let (others, work) = (open.pop().unwrap(), open.pop().unwrap());
    untold(&mut first, &work, "before the stop");
    first.stop();
    tokio::time::timeout(WAIT, &mut first.server).await.expect("the server returns without its callback").unwrap().unwrap();
    for (_, started) in &work {
        let ended = tokio::time::timeout(WAIT, first.ended.recv()).await.expect("the callback is told");
        assert_eq!(ended, Some(crate::Abort::Shutdown));
        assert_eq!((started.kept.reason(), started.kept.is_aborted()), (Some(crate::Abort::Shutdown), true));
    }
    closes_when_dropped(work, "after the server returned").await;
    untold(&mut second, &others, "the server that has not stopped");
    second.stop();
    tokio::time::timeout(WAIT, &mut second.server).await.expect("the second server returns").unwrap().unwrap();
}

/// A tower service's connection tells the work it handed off as an app's does: of its serving
/// future dropped without a stop, and, for a switch committed while the server drains, of a
/// stop that has begun.
#[tokio::test]
async fn a_router_behind_a_service_tells_its_work_of_a_dropped_server_and_of_the_drain() {
    use own_stop::*;
    let mut served = serve_by(By::Tower, false, false, |app| app).await;
    let mut ws = send(served.addr, WS).await;
    head(&mut ws, b"HTTP/1.1 101").await;
    let switch = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the switch's callback").unwrap();
    let work = [(ws, switch)];
    untold(&mut served, &work, "before the drop");
    served.server.abort();
    assert!((&mut served.server).await.unwrap_err().is_cancelled());
    told(&mut served, &work, "the dropped server").await;

    let mut served = serve_by(By::Tower, false, true, |app| app).await;
    let mut ws = send(served.addr, WS).await;
    tokio::time::timeout(WAIT, served.held.recv()).await.expect("the handler is held").unwrap();
    served.stop();
    let refused = async {
        while tokio::net::TcpStream::connect(served.addr).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WAIT, refused).await.expect("the stopped server stops listening");
    served.answer.add_permits(1);
    head(&mut ws, b"HTTP/1.1 101").await;
    let started = tokio::time::timeout(WAIT, served.started.recv()).await.expect("the work still starts").unwrap();
    assert_eq!(started.at_start, Some(crate::Abort::Shutdown));
    tokio::time::timeout(WAIT, &mut served.server).await.expect("the server returns once it has handed off").unwrap().unwrap();
}

/// What a tower service holds for a call ends with the answer, not with the socket: with one
/// permit for all connections, a switch waits for it as any request does, and once its `101` is
/// out the next connection's request is answered while the switched socket stays open. What the
/// client sent behind its head while it waited is the switched stream's, and nothing else is.
#[tokio::test]
async fn a_switch_waits_for_a_services_permit_and_gives_it_back_with_its_socket_open() {
    use own_stop::{head, send, work, WAIT, WS};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (started, mut starts) = tokio::sync::mpsc::unbounded_channel();
    let (ended, _ends) = tokio::sync::mpsc::unbounded_channel();
    let (holding, mut held) = tokio::sync::mpsc::unbounded_channel();
    let (read, mut reads) = tokio::sync::mpsc::unbounded_channel();
    let go = Arc::new(tokio::sync::Semaphore::new(0));
    let slow = {
        let go = go.clone();
        get(move || {
            let (go, holding) = (go.clone(), holding.clone());
            async move {
                holding.send(()).unwrap();
                go.acquire().await.unwrap().forget();
                "slow"
            }
        })
    };
    let ws = get(move |upgrade: crate::upgrade::Upgrade| {
        let (started, ended, read) = (started.clone(), ended.clone(), read.clone());
        async move {
            upgrade.websocket(move |mut stream, signal| async move {
                let mut early = [0; 16];
                let len = stream.read(&mut early).await.unwrap();
                read.send(early[..len].to_vec()).unwrap();
                work(stream, signal, started, ended).await;
            })
        }
    });
    let router =
        App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })).route("/slow", slow).route("/ws", ws))).router();
    let service = tower::limit::ConcurrencyLimit::new(tower::ServiceExt::map_err(router, std::convert::Infallible::from), 1);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, async {
        let _ = stopped.await;
    }));
    let mut first = send(addr, b"GET /slow HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await;
    tokio::time::timeout(WAIT, held.recv()).await.expect("the first request holds the permit").unwrap();
    let mut switched = send(addr, WS).await;
    let early = tokio::time::timeout(Duration::from_millis(100), switched.read(&mut [0])).await;
    assert!(early.is_err() && starts.try_recv().is_err(), "the switch waits for the permit: {early:?}");
    switched.write_all(b"\0early").await.unwrap();
    let early = tokio::time::timeout(Duration::from_millis(100), switched.read(&mut [0])).await;
    assert!(early.is_err() && reads.try_recv().is_err(), "bytes behind the head do not end the wait: {early:?}");
    go.add_permits(1);
    head(&mut first, b"HTTP/1.1 200").await;
    head(&mut switched, b"HTTP/1.1 101").await;
    let work = tokio::time::timeout(WAIT, starts.recv()).await.expect("the switch's callback").unwrap();
    assert_eq!(reads.try_recv().unwrap(), b"\0early");
    let answer = tokio::time::timeout(WAIT, raw_get(addr, "/", "")).await.expect("the switched socket holds no permit");
    assert!(answer.ends_with("hi"), "{answer}");
    let open = tokio::time::timeout(Duration::from_millis(100), switched.read(&mut [0])).await;
    assert!(open.is_err(), "the callback holds its socket: {open:?}");
    work.release.send(()).unwrap();
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// A head that offers a switch and is still waiting for its service at the stop, or when its idle
/// time is up, is the `503` any waiting head is, and the service is never asked, so nothing starts.
#[tokio::test]
async fn an_offer_still_waiting_for_its_service_at_the_stop_or_its_idle_expiry_is_a_503() {
    use own_stop::{send, WAIT, WS};
    use tokio::io::AsyncReadExt;
    #[derive(Clone)]
    struct Never(Arc<tokio::sync::Notify>);
    impl tower_service::Service<Request<Body>> for Never {
        type Response = Response;
        type Error = std::convert::Infallible;
        type Future = std::future::Ready<Result<Response, std::convert::Infallible>>;
        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
            self.0.notify_one();
            std::task::Poll::Pending
        }
        fn call(&mut self, _: Request<Body>) -> Self::Future {
            panic!("a service that is not ready is not called")
        }
    }
    for expires in [false, true] {
        let asked = Arc::new(tokio::sync::Notify::new());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = crate::Server::default().header_timeout(if expires { Duration::from_secs(1) } else { WAIT * 4 });
        let server = tokio::spawn(server.serve_on(vec![listener], Never(asked.clone()), async {
            let _ = stopped.await;
        }));
        let mut client = send(addr, WS).await;
        tokio::time::timeout(WAIT, asked.notified()).await.expect("the head waits for the service");
        let stop = if expires {
            Some(stop)
        } else {
            stop.send(()).unwrap();
            None
        };
        let (head, body) = tokio::time::timeout(WAIT, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with("http/1.1 503 ") && head.contains("cache-control: private, no-store\r\n"), "{expires}: {head}");
        assert!(body.is_empty(), "{expires}: {body}");
        assert_eq!(tokio::time::timeout(WAIT, client.read(&mut [0])).await.unwrap().unwrap(), 0, "{expires}");
        if let Some(stop) = stop {
            stop.send(()).unwrap();
        }
        tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
    }
}

/// A service with no Corten router takes no socket. The `Upgrade` extractor it may call answers
/// `500`, for want of the stages that hold a switch to the app's origins, and the connection
/// stays HTTP; a `101` it writes itself is the empty `500` that closes, on HTTP/1.0 too.
#[tokio::test]
async fn a_service_with_no_router_cannot_switch() {
    use crate::extract::FromRequestParts;
    use own_stop::{send, WAIT, WS};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let service = tower::service_fn(|req: Request<Body>| async move {
        let answer = match req.uri().path() {
            "/ws" => {
                let (mut parts, _) = req.into_parts();
                match crate::upgrade::Upgrade::from_request_parts(&mut parts, &()).await {
                    Ok(_) => panic!("a service with no router was given a switch"),
                    Err(refused) => refused.into_response(),
                }
            }
            "/bare" => StatusCode::SWITCHING_PROTOCOLS.into_response(),
            _ => "http".into_response(),
        };
        Ok::<_, std::convert::Infallible>(answer)
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::Server::default().serve_on(vec![listener], service, async {
        let _ = stopped.await;
    }));
    let mut client = send(addr, WS).await;
    let (head, _) = tokio::time::timeout(WAIT, read_answer(&mut client)).await.unwrap();
    assert!(head.starts_with("http/1.1 500 "), "{head}");
    client.write_all(b"GET /next HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let (head, body) = tokio::time::timeout(WAIT, read_answer(&mut client)).await.unwrap();
    assert!(head.starts_with("http/1.1 200 ") && body == "http", "{head}{body}");
    for version in ["1.0", "1.1"] {
        let request = format!("GET /bare HTTP/{version}\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: echo\r\n\r\n");
        let mut client = send(addr, request.as_bytes()).await;
        let (head, body) = tokio::time::timeout(WAIT, read_answer(&mut client)).await.unwrap();
        assert!(head.starts_with(&format!("http/{version} 500 ")) && body.is_empty(), "{head}{body}");
        assert_eq!(tokio::time::timeout(WAIT, client.read(&mut [0])).await.unwrap().unwrap(), 0, "{version}");
    }
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// Nothing a layer does to a request gives a bare router's `CONNECT` to the endpoint: this one
/// takes every extension off it and calls the router on a task of its own, where neither the
/// request nor the thread says what the connection offers. The connection has refused it by
/// then, by its framing as a tower service's is. The same app given to its own server runs the
/// handler, so the layer is one the endpoint can be reached through.
#[tokio::test]
async fn no_layer_gives_a_bare_routers_connect_to_its_endpoint() {
    use own_stop::{head, send, WAIT};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let ran = Arc::new(AtomicUsize::new(0));
    let app = || {
        let ran = ran.clone();
        App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
            .connect(
                move |_: crate::upgrade::Connect| {
                    ran.fetch_add(1, Ordering::SeqCst);
                    async { StatusCode::FORBIDDEN }
                },
                (),
            )
            .layer(tower::layer::layer_fn(|inner: crate::Router| {
                tower::service_fn(move |mut req: Request<Body>| {
                    let inner = inner.clone();
                    async move {
                        req.extensions_mut().clear();
                        tokio::spawn(tower::ServiceExt::oneshot(inner, req)).await.unwrap()
                    }
                })
            }))
    };
    for given_app in [false, true] {
        let app = app();
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let serving = match given_app {
            true => tokio::spawn(app.server().serve_on(listeners, app, stopped)),
            false => tokio::spawn(crate::Server::default().serve_on(listeners, app.router(), stopped)),
        };
        assert!(raw_get(addr, "/", "").await.ends_with("hi"), "the layer passes requests on");
        let cases = [("", 501), ("content-length: 4\r\n", 400), ("expect: 100-continue\r\n", 417)];
        for (fields, refused) in cases {
            let mut client =
                send(addr, format!("CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n{fields}\r\n").as_bytes()).await;
            let status = if given_app && fields.is_empty() { 403 } else { refused };
            head(&mut client, format!("HTTP/1.1 {status}").as_bytes()).await;
        }
        assert_eq!(ran.load(Ordering::SeqCst), usize::from(given_app), "given the app: {given_app}");
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
    }
}

/// An app given to a server whose settings differ from one the app named is refused as the
/// server starts, by the name of the setting; one written out with its default value counts as
/// named. A setting the app did not name is the server's to set.
#[tokio::test]
async fn an_app_given_to_a_server_with_another_setting_is_refused_as_it_starts() {
    use own_stop::WAIT;
    let app = || App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))));
    /// The panic's message when the server refuses the app, and `None` when it served a request.
    async fn refused(app: App, server: crate::Server) -> Option<String> {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let mut serving = tokio::spawn(server.serve_on(listeners, app, async {
            let _ = stopped.await;
        }));
        tokio::select! {
            ended = &mut serving => {
                let panic = ended.expect_err("a server that ends before its stop was refused").into_panic();
                Some(panic.downcast_ref::<String>().cloned().unwrap_or_else(|| panic.downcast_ref::<&str>().unwrap().to_string()))
            }
            // A refused server's listener is gone before its task is seen to end: a request that
            // fails waits for that.
            answer = async {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let asked = async {
                    let mut stream = tokio::net::TcpStream::connect(addr).await?;
                    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await?;
                    let mut answer = String::new();
                    stream.read_to_string(&mut answer).await?;
                    std::io::Result::Ok(answer)
                };
                match asked.await {
                    Ok(answer) if !answer.is_empty() => answer,
                    _ => std::future::pending().await,
                }
            } => {
                assert!(answer.ends_with("hi"), "{answer}");
                stop.send(()).unwrap();
                tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
                None
            }
        }
    }
    let default = crate::Server::default;
    let says = |refusal: Option<String>, name: &str| {
        let refusal = refusal.unwrap_or_else(|| panic!("{name}: served"));
        assert!(refusal.contains(&format!("the App sets {name},")) && refusal.contains("app.server()"), "{refusal}");
    };
    says(refused(app().max_connections(5), default()).await, "max_connections");
    says(refused(app().header_timeout(Duration::from_secs(30)), default().header_timeout(None)).await, "header_timeout");
    says(refused(app().send_timeout(None), default()).await, "send_timeout");
    says(refused(app().max_request_head(1024), default()).await, "max_request_head");
    says(refused(app().shutdown_grace(Duration::from_secs(1)), default()).await, "shutdown_grace");
    says(refused(app().strict_pipelining(true), default()).await, "strict_pipelining");
    says(refused(app().per_core(), default()).await, "per_core");
    says(refused(app().per_core_sockets(false), default().per_core_sockets(true)).await, "per_core_sockets");
    // Named and the same, unnamed and different, and the app's own server with one more setting.
    assert_eq!(
        refused(app().shutdown_grace(Duration::from_secs(1)), default().shutdown_grace(Duration::from_secs(1))).await,
        None
    );
    assert_eq!(
        refused(app(), default().header_timeout(None).max_connections(3).shutdown_grace(Duration::from_secs(1))).await,
        None
    );
    let named = app().max_connections(5).send_timeout(None);
    let server = named.server().header_timeout(Duration::from_secs(9));
    assert_eq!(refused(named, server).await, None);
}

/// A server given the app runs its tasks and stops them at its stop. Given the app's router it
/// runs none, and says so once as it starts, naming both ways; a router whose app has no task
/// says nothing.
#[tokio::test]
async fn a_server_runs_an_apps_tasks_and_says_that_a_bare_routers_do_not_run() {
    use own_stop::WAIT;
    let app = |ran: tokio::sync::mpsc::UnboundedSender<Option<crate::Abort>>| {
        App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })))).task("ticks", move |signal: Signal| async move {
            let _ = ran.send(None);
            let _ = ran.send(Some(signal.aborted().await));
        })
    };
    for given_app in [true, false] {
        let (ran, mut runs) = tokio::sync::mpsc::unbounded_channel();
        let app = app(ran);
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let serving = if given_app {
            tokio::spawn(app.server().serve_on(listeners, app, stopped))
        } else {
            tokio::spawn(crate::Server::default().serve_on(listeners, app.router(), stopped))
        };
        assert!(raw_get(addr, "/", "").await.ends_with("hi"));
        if given_app {
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.expect("the task starts"), Some(None));
        }
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
        let rest: Vec<_> = std::iter::from_fn(|| runs.try_recv().ok()).collect();
        assert_eq!(rest, if given_app { vec![Some(crate::Abort::Shutdown)] } else { vec![] }, "given the app: {given_app}");
    }
    #[cfg(feature = "log")]
    {
        let (ran, _runs) = tokio::sync::mpsc::unbounded_channel();
        let lines = Lines(Arc::default());
        {
            let _logging = log_to(&lines);
            let _ = crate::app::Started::bare(app(ran.clone()).router(), crate::Server::default().0);
            let _ = crate::app::Started::bare(App::new(Routes::new()).router(), crate::Server::default().0);
            // Inside a layer of the app's, and behind its access log, the router still says it.
            let layered = app(ran.clone()).layer(tower_layer::Identity::new()).router();
            let _ = crate::app::Started::bare(layered, crate::Server::default().0);
            let _ = crate::app::Started::bare(app(ran.clone()).access_log(true).router(), crate::Server::default().0);
            // Both: the route's name is recorded inside the layer, by one more router around it.
            let both = app(ran).access_log(true).layer(tower_layer::Identity::new()).router();
            let _ = crate::app::Started::bare(both, crate::Server::default().0);
        }
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert_eq!(text.matches("which do not run here").count(), 4, "{text}");
        assert!(
            text.contains("Give this Server the App itself") && text.contains("a second listener of an app served elsewhere"),
            "{text}"
        );
    }
}

/// A router taken out of its app keeps its requests' deadline on a `Server`: a request in
/// progress when the server stops is answered past the server's grace, as `serve` lets it. The
/// same router as a tower service has the grace alone, and its request is cut.
#[tokio::test]
async fn a_bare_router_on_a_server_drains_to_its_requests_deadline() {
    use own_stop::{send, WAIT};
    use tokio::io::AsyncReadExt;
    use tower::ServiceExt;
    for bare in [true, false] {
        let (entered, mut enters) = tokio::sync::mpsc::unbounded_channel();
        let routes = Table::new().route(
            "/slow",
            get(move || {
                let entered = entered.clone();
                async move {
                    let _ = entered.send(());
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    "done"
                }
            }),
        );
        let router = App::new(Routes::from(routes)).router();
        let server = crate::Server::default().shutdown_grace(Duration::from_millis(50));
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let serving = if bare {
            tokio::spawn(server.serve_on(listeners, router, stopped))
        } else {
            tokio::spawn(server.serve_on(listeners, router.map_err(std::convert::Infallible::from), stopped))
        };
        let mut socket = send(addr, b"GET /slow HTTP/1.1\r\nhost: localhost\r\n\r\n").await;
        tokio::time::timeout(WAIT, enters.recv()).await.expect("the handler runs").unwrap();
        stop.send(()).unwrap();
        let mut answer = Vec::new();
        let _ = tokio::time::timeout(WAIT, socket.read_to_end(&mut answer)).await.expect("the connection closes");
        let answer = String::from_utf8_lossy(&answer);
        if bare {
            assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("done"), "{answer}");
        } else {
            assert!(!answer.contains("done"), "a tower service has the server's grace alone: {answer}");
        }
        tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
    }
}

/// `Server::serve_tcp` takes an app as it takes a tower service.
#[tokio::test]
async fn serve_tcp_serves_an_app() {
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(app.server().serve_tcp(listeners, app, async {
        let _ = stopped.await;
    }));
    assert!(raw_get(addr, "/", "").await.ends_with("hi"));
    stop.send(()).unwrap();
    tokio::time::timeout(own_stop::WAIT, serving).await.expect("the server returns").unwrap().unwrap();
}

/// A relay is given the same request, and its answer reaches the client the same, whatever
/// serves the app: `serve`'s own start, the app on its own server, its router on a server, and
/// that router as a tower service on a server. The lines said to the connection, the lines a
/// client writes about itself, the visitor's address and the body are read the same on each.
#[tokio::test]
async fn a_relay_reads_the_same_request_however_its_app_is_served() {
    use http_body_util::BodyExt;
    use own_stop::WAIT;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tower::ServiceExt;
    const REQUEST: &[u8] =
        b"POST /old/path?q=1 HTTP/1.1\r\nhost: localhost\r\nconnection: close, x-named\r\nx-named: 1\r\nte: trailers\r\n\
        x-forwarded-for: 203.0.113.9\r\nx-forwarded-host: other.example\r\ncookie: a=b\r\nauthorization: Bearer t\r\n\
        content-type: text/plain\r\ncontent-length: 5\r\n\r\nhello";
    let mut seen = Vec::new();
    for kind in 0..4 {
        let (gave, mut given) = tokio::sync::mpsc::unbounded_channel();
        let relay = move |request: crate::RelayRequest| {
            let gave = gave.clone();
            async move {
                let crate::RelayRequest { method, uri, host, client, headers, body, .. } = request;
                let mut lines: Vec<String> = headers.iter().map(|(name, value)| format!("{name}: {value:?}")).collect();
                lines.sort_unstable();
                let body = body.collect().await.map(|body| body.to_bytes()).map_err(|_| "unread");
                let _ = gave.send(format!("{method} {uri} {host:?} {client:?} {lines:?} {body:?}"));
                let mut headers = http::HeaderMap::new();
                headers.insert("x-upstream", HeaderValue::from_static("1"));
                crate::Relay::new(StatusCode::CREATED, headers, Body::from("the upstream's"))
            }
        };
        let routes = Table::new().route("/{*rest}", crate::router::any(relay));
        let app = App::new(Routes::from(routes)).policy(crate::security::Policy::new().any_host());
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let serving = match kind {
            0 => tokio::spawn(crate::app::run(listeners, crate::app::plain, app, stopped)),
            1 => tokio::spawn(app.server().serve_on(listeners, app, stopped)),
            2 => tokio::spawn(crate::Server::default().serve_on(listeners, app.router(), stopped)),
            _ => tokio::spawn(crate::Server::default().serve_on(
                listeners,
                app.router().map_err(std::convert::Infallible::from),
                stopped,
            )),
        };
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(REQUEST).await.unwrap();
        let mut answer = String::new();
        tokio::time::timeout(WAIT, stream.read_to_string(&mut answer)).await.expect("the answer").unwrap();
        let answer: Vec<&str> = answer.split("\r\n").filter(|line| !line.starts_with("date:")).collect();
        assert!(answer[0].starts_with("HTTP/1.1 201") && answer.last() == Some(&"the upstream's"), "{kind}: {answer:?}");
        let given = given.try_recv().expect("the relay ran");
        assert!(given.starts_with("POST /old/path?q=1 Some(\"localhost\") Some(127.0.0.1) "), "{kind}: {given}");
        assert!(
            given.contains("cookie") && given.contains("authorization") && given.ends_with("Ok(b\"hello\")"),
            "{kind}: {given}"
        );
        for out in ["x-named", "\"te\"", "te:", "x-forwarded", "connection"] {
            assert!(!given.contains(out), "{kind}: {out} in {given}");
        }
        seen.push((given, answer.join("\n")));
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
    }
    for (kind, other) in seen.iter().enumerate().skip(1) {
        assert_eq!(&seen[0], other, "served the {kind}th way");
    }
}

/// What a `Server` given an app or a router alone keeps for each of them, where a router is
/// `Clone` and may be on several servers.
mod composed {
    use super::own_stop::{send, WAIT};
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::sync::{mpsc, oneshot};

    type Serving = (std::net::SocketAddr, oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>);

    async fn router_on(router: crate::Router, server: crate::Server) -> Serving {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = tokio::spawn(server.serve_on(listeners, router, async {
            let _ = stopped.await;
        }));
        (addr, stop, serving)
    }

    /// `/finish` says it began, then answers what its finishing work ended with: done after
    /// `ms`, or the abort it was told.
    fn finishing(ms: u64, began: mpsc::UnboundedSender<()>) -> App {
        App::new(Routes::from(Table::new().route(
            "/finish",
            get(move |signal: Signal| {
                let began = began.clone();
                async move {
                    signal
                        .finish(move |signal| async move {
                            let _ = began.send(());
                            tokio::select! {
                                biased;
                                why = signal.aborted() => format!("told {why:?}"),
                                _ = tokio::time::sleep(Duration::from_millis(ms)) => "done".to_owned(),
                            }
                        })
                        .await
                }
            }),
        )))
    }

    async fn finished(addr: std::net::SocketAddr) -> String {
        raw_get(addr, "/finish", "").await.rsplit("\r\n").next().unwrap().to_owned()
    }

    /// Clones of one router on two servers: the stop of one does not tell the work of the
    /// other's requests, and the same router served again after a stop begins afresh.
    #[tokio::test]
    async fn the_work_a_routers_handlers_finish_is_told_of_its_own_servers_stop_alone() {
        let (began, _begun) = mpsc::unbounded_channel();
        let router = finishing(50, began).router();
        let (a, stop_a, serving_a) = router_on(router.clone(), crate::Server::default()).await;
        let (b, stop_b, serving_b) = router_on(router.clone(), crate::Server::default()).await;
        assert_eq!((finished(a).await, finished(b).await), ("done".to_owned(), "done".to_owned()));
        stop_a.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_a).await.expect("a returns").unwrap().unwrap();
        assert_eq!(finished(b).await, "done", "a has stopped, b has not");
        stop_b.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_b).await.expect("b returns").unwrap().unwrap();
        let (c, stop_c, serving_c) = router_on(router, crate::Server::default()).await;
        assert_eq!(finished(c).await, "done", "served again after both stopped");
        stop_c.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_c).await.expect("c returns").unwrap().unwrap();
    }

    /// A kept page follows the same rule: a router served again after a stop makes a page it
    /// kept again apart from the request, which a stop that stayed with the router would refuse.
    #[tokio::test]
    async fn a_router_served_again_after_a_stop_makes_its_kept_pages_again() {
        let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let page = {
            let runs = runs.clone();
            move |req: Req| {
                let run = runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                async move {
                    let page = req.test_page_for("Made", html! { <p>{format!("made {run}")}</p> });
                    crate::Public::new(Duration::from_secs(1), page).stale_while_revalidate(Duration::from_secs(60))
                }
            }
        };
        let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
        let (a, stop_a, serving_a) = router_on(router.clone(), crate::Server::default()).await;
        assert!(raw_get(a, "/", "").await.contains("made 1"));
        let kept = raw_get(a, "/", "").await;
        assert!(kept.contains("made 1") && kept.contains("\r\nage: 0\r\n"), "kept: {kept}");
        stop_a.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_a).await.expect("a returns").unwrap().unwrap();
        tokio::time::sleep(Duration::from_millis(1100)).await;
        let (b, stop_b, serving_b) = router_on(router, crate::Server::default()).await;
        let stale = raw_get(b, "/", "").await;
        assert!(stale.contains("made 1"), "given past its lifetime: {stale}");
        let made_again = async {
            while !raw_get(b, "/", "").await.contains("made 2") {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(WAIT, made_again).await.expect("made again on the second server");
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 2);
        stop_b.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_b).await.expect("b returns").unwrap().unwrap();
    }

    /// An idle server returns at its stop while another server of the same router has work
    /// under way, which goes on untold; that work is told when its own server stops, which
    /// waits for the request that awaits it.
    #[tokio::test]
    async fn a_server_tells_and_waits_for_the_work_of_its_own_requests_alone() {
        let (began, mut begun) = mpsc::unbounded_channel();
        let router = finishing(3000, began).router();
        let (_a, stop_a, serving_a) = router_on(router.clone(), crate::Server::default()).await;
        let (b, stop_b, serving_b) = router_on(router, crate::Server::default()).await;
        let asked = tokio::spawn(finished(b));
        tokio::time::timeout(WAIT, begun.recv()).await.expect("the work begins").unwrap();
        stop_a.send(()).unwrap();
        tokio::time::timeout(Duration::from_millis(700), serving_a)
            .await
            .expect("an idle server does not wait")
            .unwrap()
            .unwrap();
        assert!(!asked.is_finished(), "b's work goes on untold");
        stop_b.send(()).unwrap();
        assert_eq!(tokio::time::timeout(WAIT, asked).await.expect("b's work is told").unwrap(), "told Shutdown");
        tokio::time::timeout(WAIT, serving_b).await.expect("b returns").unwrap().unwrap();
    }

    /// A request that outlives its server is not the next server's. Here the serving future is
    /// dropped, as in a `select!`, with a request under way, and the next server starts before
    /// that request's connection is polled for the last time; the work the request finishes
    /// in that poll is not counted with the next server, which does not wait for it at its
    /// stop. (The work is told that its client left as the connection closes, so a stop after
    /// that tells it nothing either way.)
    ///
    /// There are two numbers here: that connection holds the first until it ends, so the next
    /// server has the second, and one more does not start until the connection has ended.
    #[tokio::test]
    async fn a_request_that_outlives_its_server_is_not_counted_with_the_next() {
        let _table = crate::task::SmallTable::of(2);
        let (arrived, mut arrives) = mpsc::unbounded_channel();
        let (ended, mut ends) = mpsc::unbounded_channel();
        let go = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let router = {
            let go = go.clone();
            App::new(Routes::from(Table::new().route(
                "/finish",
                get(move |signal: Signal| {
                    let (arrived, ended, go) = (arrived.clone(), ended.clone(), go.clone());
                    async move {
                        let _ = arrived.send(());
                        // Ready at the first poll after `go`, with no wake of its own: the poll
                        // a connection gets as its server is gone.
                        std::future::poll_fn(|_| match go.load(std::sync::atomic::Ordering::SeqCst) {
                            true => std::task::Poll::Ready(()),
                            false => std::task::Poll::Pending,
                        })
                        .await;
                        signal
                            .finish(move |_| async move {
                                tokio::time::sleep(Duration::from_millis(1500)).await;
                                let _ = ended.send(());
                            })
                            .await;
                        "finished"
                    }
                }),
            )))
            .router()
        };
        let serve = |router: crate::Router, listeners, stopped: oneshot::Receiver<()>| {
            Box::pin(crate::Server::default().serve_on(listeners, router, async {
                let _ = stopped.await;
            }))
        };
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let a = listeners[0].local_addr().unwrap();
        let (_stop_a, stopped_a) = oneshot::channel();
        let mut serving_a = serve(router.clone(), listeners, stopped_a);
        let asked = tokio::spawn(finished(a));
        tokio::select! {
            _ = &mut serving_a => panic!("a returns"),
            arrived = tokio::time::timeout(WAIT, arrives.recv()) => arrived.expect("the request arrives").unwrap(),
        }
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let (stop_b, stopped_b) = oneshot::channel();
        let mut serving_b = serve(router.clone(), listeners, stopped_b);
        let mut more = Vec::new();
        for _ in 0..2 {
            more.push(crate::app::bind(Some("127.0.0.1"), 0).await.unwrap());
        }
        // No await between these, so the request's connection is polled after b began.
        go.store(true, std::sync::atomic::Ordering::SeqCst);
        drop(serving_a);
        tokio::select! {
            biased;
            _ = &mut serving_b => panic!("b returns"),
            () = std::future::ready(()) => {}
        }
        // Refused in its first poll, so this waits for nothing either.
        let mut refused = serve(router.clone(), more.pop().unwrap(), oneshot::channel().1);
        let refused = tokio::time::timeout(WAIT, &mut refused).await.expect("refused, or stopped as it starts");
        let refused = refused.expect_err("each number is held").to_string();
        assert!(refused.contains("servers with a stop of their own"), "{refused}");
        let _ = tokio::time::timeout(WAIT, asked).await.expect("the connection of a server that is gone closes");
        let mut serving_c = serve(router, more.pop().unwrap(), oneshot::channel().1);
        let started = tokio::time::timeout(WAIT, &mut serving_c).await.expect("c's stop is a sender that is gone");
        started.expect("the connection has ended, so its number is free");
        stop_b.send(()).unwrap();
        tokio::time::timeout(Duration::from_millis(700), serving_b)
            .await
            .expect("b does not wait for the work of a request it never accepted")
            .unwrap();
        assert!(ends.try_recv().is_err(), "the work goes on");
        tokio::time::timeout(WAIT, ends.recv()).await.expect("the work ends").unwrap();
    }

    /// `/leave` starts finishing work and answers without it, so its handler is gone while the
    /// work waits for a permit of `gate`, whatever it is told; then it says that it ended.
    fn leaving(gate: Arc<tokio::sync::Semaphore>, ended: mpsc::UnboundedSender<()>) -> App {
        let leave = move |signal: Signal| {
            let (gate, ended) = (gate.clone(), ended.clone());
            async move {
                let mut work = Box::pin(signal.finish(move |_| async move {
                    gate.acquire().await.unwrap().forget();
                    let _ = ended.send(());
                }));
                // Its first poll starts the work.
                let begun = std::future::poll_fn(|cx| std::task::Poll::Ready(std::future::Future::poll(work.as_mut(), cx)));
                assert!(begun.await.is_pending());
                "left"
            }
        };
        App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })).route("/leave", get(leave)))).deadline(None)
    }

    /// A server given a router waits for the work a handler of its own left behind, with no
    /// request and no connection left to wait for, and another server of the same router does
    /// not.
    #[tokio::test]
    async fn a_routers_server_waits_for_work_whose_handler_is_gone() {
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let (ended, mut ends) = mpsc::unbounded_channel();
        let router = leaving(gate.clone(), ended).router();
        let server = || crate::Server::default().shutdown_grace(Duration::from_secs(60));
        let (_a, stop_a, serving_a) = router_on(router.clone(), server()).await;
        let (b, stop_b, mut serving_b) = router_on(router, server()).await;
        assert!(raw_get(b, "/leave", "").await.ends_with("left"));
        stop_a.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_a).await.expect("a left no work").unwrap().unwrap();
        stop_b.send(()).unwrap();
        let returned = tokio::time::timeout(Duration::from_millis(500), &mut serving_b).await;
        assert!(returned.is_err() && ends.try_recv().is_err(), "b waits for the work");
        gate.add_permits(1);
        tokio::time::timeout(WAIT, serving_b).await.expect("b returns once the work has ended").unwrap().unwrap();
        assert_eq!(ends.try_recv(), Ok(()));
    }

    /// A stop needs neither a clock (a runtime with `enable_io()` alone) nor a grace that can be
    /// added to the time it began, and on such a runtime the grace still bounds the wait for
    /// work a handler left behind.
    #[test]
    fn a_routers_server_stops_with_no_clock_and_with_no_bound() {
        let short = Duration::from_millis(300);
        for (clock, grace, path) in [
            (false, WAIT, "/"),
            (true, Duration::MAX, "/"),
            (false, Duration::MAX, "/"),
            (true, short, "/leave"),
            (false, short, "/leave"),
        ] {
            let (done, returned) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut runtime = tokio::runtime::Builder::new_current_thread();
                runtime.enable_io();
                if clock {
                    runtime.enable_time();
                }
                let took = runtime.build().unwrap().block_on(async {
                    let app = leaving(Arc::new(tokio::sync::Semaphore::new(0)), mpsc::unbounded_channel().0);
                    let server = crate::Server::default().shutdown_grace(grace);
                    let (addr, stop, serving) = router_on(app.router(), server).await;
                    let ask = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
                    let mut answer = String::new();
                    send(addr, ask.as_bytes()).await.read_to_string(&mut answer).await.unwrap();
                    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
                    let began = std::time::Instant::now();
                    stop.send(()).unwrap();
                    serving.await.unwrap().unwrap();
                    began.elapsed()
                });
                let _ = done.send(took);
            });
            let case = format!("clock: {clock}, grace: {grace:?}, {path}");
            let took = returned.recv_timeout(2 * WAIT).unwrap_or_else(|_| panic!("{case}: the server returns"));
            assert!(if path == "/leave" { took >= short } else { took < WAIT }, "{case}: {took:?}");
        }
    }

    /// A live stream ends at the stop of the server that accepted its connection, as it ends
    /// when the process drains: for an app with a stop of its caller's own, on its own server,
    /// and for its router alone on a server. The stream ends without its `end` event, so the
    /// browser reconnects, and the server returns well inside its grace and the deadline.
    async fn a_live_stream_ends_at_the_stop(per_core: bool) {
        let app = || {
            App::new(Routes::from(Table::new().route(
                "/live",
                get(|| async {
                    crate::live(futures_util::StreamExt::chain(
                        futures_util::stream::iter([String::from(r#"<p id="n">first</p>"#)]),
                        futures_util::stream::pending(),
                    ))
                }),
            )))
        };
        a_stream_ends_at_the_stop(per_core, app, "first").await;
    }

    /// `/live` of `app`, read until `first`, ends at the stop of each kind of server (`run`
    /// with a stop, the app on its own server, its router alone on a server), without an `end`
    /// event, and the server returns well inside its grace and the request's deadline.
    async fn a_stream_ends_at_the_stop(per_core: bool, app: impl Fn() -> App, first: &str) {
        for kind in 0..3 {
            let app = app();
            let app = if per_core && kind != 2 { app.per_core() } else { app };
            let server = if per_core { crate::Server::default().per_core() } else { crate::Server::default() };
            let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
            let addr = listeners[0].local_addr().unwrap();
            let (stop, stopped) = oneshot::channel::<()>();
            let stopped = async {
                let _ = stopped.await;
            };
            let serving = match kind {
                0 => tokio::spawn(crate::app::run(listeners, crate::app::plain, app, stopped)),
                1 => tokio::spawn(app.server().serve_on(listeners, app, stopped)),
                _ => tokio::spawn(server.serve_on(listeners, app.router(), stopped)),
            };
            let mut stream = send(addr, b"GET /live HTTP/1.1\r\nhost: localhost\r\n\r\n").await;
            let mut got = Vec::new();
            while !String::from_utf8_lossy(&got).contains(first) {
                assert!(stream.read_buf(&mut got).await.unwrap() > 0, "kind {kind}");
            }
            stop.send(()).unwrap();
            let ended = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut got)).await;
            ended.unwrap_or_else(|_| panic!("kind {kind}: the stream ends at the stop")).unwrap();
            let got = String::from_utf8_lossy(&got);
            assert!(got.ends_with("0\r\n\r\n") && !got.contains("event: end"), "kind {kind}: {got}");
            tokio::time::timeout(Duration::from_secs(2), serving).await.expect("the server returns").unwrap().unwrap();
        }
    }

    #[tokio::test]
    async fn a_live_stream_ends_at_the_stop_of_the_server_that_accepted_it() {
        a_live_stream_ends_at_the_stop(false).await;
    }

    #[tokio::test]
    async fn per_core_a_live_stream_ends_at_the_stop_of_the_server_that_accepted_it() {
        a_live_stream_ends_at_the_stop(true).await;
    }

    /// An app whose `/live` is a feed's open stream, which has sent its first lines and then
    /// waits for a change that does not come.
    #[cfg(feature = "feed")]
    fn following() -> App {
        let feed = Followed::feed();
        App::new(Routes::from(Table::new().route("/live", get(move || std::future::ready(Followed::open(&feed))))))
    }

    #[cfg(feature = "feed")]
    #[derive(Clone, serde::Serialize)]
    struct Followed;

    #[cfg(feature = "feed")]
    impl corten_feed::Row for Followed {
        fn id(&self) -> &str {
            "test"
        }
    }

    #[cfg(feature = "feed")]
    impl Followed {
        /// A feed nothing is written to. Its streams stay open while it is held.
        fn feed() -> corten_feed::Feed<Followed> {
            corten_feed::Feed::follow("test", 0, std::iter::empty::<Followed>())
        }

        fn open(feed: &corten_feed::Feed<Followed>) -> corten_feed::FeedResponse<Followed> {
            feed.live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0))))
        }
    }

    /// A server whose stop is the process's drain gives a request no stop to ask for, since a
    /// stream hears the drain by itself, and so the stream pays for no wait; a server with a
    /// stop of its own gives one. `serve` and `serve_on` say which an app is, as this does.
    #[tokio::test]
    async fn only_a_server_with_a_stop_of_its_own_gives_a_stream_one() {
        for drains in [true, false] {
            let (asked, mut answers) = mpsc::unbounded_channel();
            let app = App::new(Routes::from(Table::new().route(
                "/",
                get(move || {
                    let _ = asked.send(crate::task::Finishing::stop_here().is_some());
                    std::future::ready("ok")
                }),
            )));
            let app = app.test_drains(drains);
            let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
            let addr = listeners[0].local_addr().unwrap();
            let (stop, stopped) = oneshot::channel::<()>();
            let serving = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
                let _ = stopped.await;
            }));
            assert!(raw_get(addr, "/", "").await.contains("ok"));
            assert_eq!(answers.recv().await, Some(!drains), "drains: {drains}");
            stop.send(()).unwrap();
            tokio::time::timeout(WAIT, serving).await.expect("the server returns").unwrap().unwrap();
        }
    }

    /// Each of the four functions that serve an app until the process is asked to stop, in a
    /// process of its own, since the drain is the process's: a request finds no stop of a
    /// server's to ask for (the function says its stop is the drain), and at `corten::shutdown()`
    /// an open live stream and a feed's open stream, which were open until then, end whole and
    /// without an `end` event, and the function returns.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_four_ways_to_serve_an_app_give_no_stop_and_end_streams_at_the_drain() {
        const CHILD: &str = "CORTEN_TEST_DRAINS_CHILD";
        if let Ok(way) = std::env::var(CHILD) {
            return serve_until_the_drain(&way).await;
        }
        for way in ["serve", "serve_per_core", "serve_on", "serve_on_per_core", "serve_wrapped", "serve_wrapped_with"] {
            let mut child = tokio::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::server::composed::the_four_ways_to_serve_an_app_give_no_stop_and_end_streams_at_the_drain",
                    "--nocapture",
                ])
                .env_clear()
                .envs([(CHILD, way), ("HOST", "127.0.0.1"), ("PORT", "0")])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .unwrap();
            let mut stderr = child.stderr.take().unwrap();
            let stderr = tokio::spawn(async move {
                let mut said = String::new();
                let _ = stderr.read_to_string(&mut said).await;
                said
            });
            let mut said = String::new();
            let asked = ask_until_the_drain(way, &mut child, &mut said).await;
            // Kills and reaps a child that is still running, and is a no-op for one that was waited for.
            child.kill().await.expect("could not kill and reap the child");
            let shown = format!("{way}: {asked:?}\n{said}{}", stderr.await.unwrap());
            assert!(asked.is_ok_and(|status| status.success()) && said.contains("1 passed"), "{shown}");
        }
    }

    /// `step` within the time a step has, or which one did not end.
    #[cfg(target_os = "linux")]
    async fn within<T>(what: &str, step: impl std::future::Future<Output = std::io::Result<T>>) -> Result<T, String> {
        match tokio::time::timeout(2 * WAIT, step).await {
            Ok(ended) => ended.map_err(|error| format!("{what}: {error}")),
            Err(_) => Err(format!("{what}: did not end")),
        }
    }

    /// The parent's half: the client of the server the child says the address of. Gives how the
    /// child ended, with what it printed in `said`.
    #[cfg(target_os = "linux")]
    async fn ask_until_the_drain(
        way: &str,
        child: &mut tokio::process::Child,
        said: &mut String,
    ) -> Result<std::process::ExitStatus, String> {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let holds = |held: bool, what: String| if held { Ok(()) } else { Err(what) };
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let addr = loop {
            let from = said.len();
            holds(within("the address", stdout.read_line(said)).await? > 0, "ended before it said its address".into())?;
            if let Some((_, addr)) = said[from..].split_once("corten: listening on http://") {
                break addr.trim().parse::<std::net::SocketAddr>().map_err(|error| format!("{addr}: {error}"))?;
            }
        };
        let get = |path: &'static str| async move {
            let mut stream = tokio::net::TcpStream::connect(addr).await?;
            stream.write_all(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes()).await?;
            std::io::Result::Ok(stream)
        };
        let whole = |path: &'static str| async move {
            let mut answer = Vec::new();
            let mut stream = tokio::net::TcpStream::connect(addr).await?;
            let ask = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
            stream.write_all(ask.as_bytes()).await?;
            stream.read_to_end(&mut answer).await?;
            std::io::Result::Ok(String::from_utf8_lossy(&answer).into_owned())
        };
        let answer = within("/stop", whole("/stop")).await?;
        let (stop, thread) = answer.rsplit("\r\n").next().and_then(|said| said.split_once(' ')).unwrap_or_default();
        holds(stop == "false", format!("its stop is the drain, so it gives none: {answer}"))?;
        holds(thread.starts_with("corten-core-") == way.ends_with("per_core"), format!("served on another thread: {answer}"))?;
        let mut streams = Vec::new();
        for (path, first) in [("/live", r#"<p id="n">first</p>"#), ("/feed", "retry:")] {
            if path == "/feed" && !cfg!(feature = "feed") {
                continue;
            }
            let mut stream = within(path, get(path)).await?;
            let mut got = Vec::new();
            while !String::from_utf8_lossy(&got).contains(first) {
                let read = within(path, stream.read_buf(&mut got)).await?;
                holds(read > 0, format!("{path} ended before its first event: {}", String::from_utf8_lossy(&got)))?;
            }
            streams.push((path, stream, got));
        }
        for (path, stream, got) in &mut streams {
            // What was still on its way of the first events, and then nothing.
            while let Ok(read) = tokio::time::timeout(Duration::from_millis(100), stream.read_buf(got)).await {
                holds(read.is_ok_and(|n| n > 0), format!("{path} ended before the drain"))?;
            }
        }
        let answer = within("/shutdown", whole("/shutdown")).await?;
        holds(answer.ends_with("down"), format!("/shutdown: {answer}"))?;
        for (path, mut stream, mut got) in streams {
            within(path, stream.read_to_end(&mut got)).await?;
            let got = String::from_utf8_lossy(&got);
            let ended = got.starts_with("HTTP/1.1 200 ") && got.ends_with("\r\n0\r\n\r\n") && !got.contains("event: end");
            holds(ended, format!("{path} did not end whole and without an `end` event: {got}"))?;
        }
        within("what it prints", stdout.read_to_string(said)).await?;
        within("the child", child.wait()).await
    }

    /// The child's half: serves by `way` until `/shutdown` asks the process to stop.
    #[cfg(target_os = "linux")]
    async fn serve_until_the_drain(way: &str) {
        let routes = Table::new()
            .route(
                "/live",
                get(|| async {
                    crate::live(futures_util::StreamExt::chain(
                        futures_util::stream::iter([String::from(r#"<p id="n">first</p>"#)]),
                        futures_util::stream::pending(),
                    ))
                }),
            )
            .route(
                "/stop",
                get(|| async {
                    let stop = crate::task::Finishing::stop_here().is_some();
                    format!("{stop} {}", std::thread::current().name().unwrap_or("unnamed"))
                }),
            )
            .route(
                "/shutdown",
                get(|| async {
                    crate::shutdown();
                    "down"
                }),
            );
        #[cfg(feature = "feed")]
        let routes = {
            let feed = Followed::feed();
            routes.route("/feed", get(move || std::future::ready(Followed::open(&feed))))
        };
        let app = App::new(Routes::from(routes));
        let app = if way.ends_with("per_core") { app.per_core() } else { app };
        let serving = if way.starts_with("serve_on") || way.starts_with("serve_wrapped") {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            println!("corten: listening on http://{}", listener.local_addr().unwrap());
            match way {
                "serve_wrapped" => {
                    tokio::spawn(crate::serve_wrapped(vec![listener], |tcp| async { Ok::<_, std::io::Error>(tcp) }, app))
                }
                "serve_wrapped_with" => {
                    let step = |tcp| async { Ok::<_, std::io::Error>((tcp, ())) };
                    tokio::spawn(crate::serve_wrapped_with(vec![listener], step, app))
                }
                _ => tokio::spawn(crate::serve_on(vec![listener], app)),
            }
        } else {
            tokio::spawn(crate::serve(app))
        };
        tokio::time::timeout(6 * WAIT, serving).await.expect("the function returns").unwrap().unwrap();
    }

    /// An app served as `serve_on` serves it beside a server with a stop of its own, in one
    /// process: the second server's stop ends its own stream and leaves the app's open, and
    /// the app's stream is the drain's to end, not its server's stop, which in `serve_on` comes
    /// only after the drain.
    #[tokio::test]
    async fn an_app_under_serve_and_a_server_with_its_own_stop_each_keep_to_their_own() {
        let app = || {
            App::new(Routes::from(Table::new().route(
                "/live",
                get(|| async {
                    crate::live(futures_util::StreamExt::chain(
                        futures_util::stream::iter([String::from(r#"<p id="n">first</p>"#)]),
                        futures_util::stream::pending(),
                    ))
                }),
            )))
        };
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let a = listeners[0].local_addr().unwrap();
        let (stop_a, stopped_a) = oneshot::channel::<()>();
        let serving_a = tokio::spawn(crate::app::run(listeners, crate::app::plain, app().test_drains(true), async {
            let _ = stopped_a.await;
        }));
        let (b, stop_b, serving_b) = router_on(app().router(), crate::Server::default()).await;
        let mut streams = Vec::new();
        for addr in [a, b] {
            let mut stream = send(addr, b"GET /live HTTP/1.1\r\nhost: localhost\r\n\r\n").await;
            let mut got = Vec::new();
            while !String::from_utf8_lossy(&got).contains("first") {
                assert!(stream.read_buf(&mut got).await.unwrap() > 0);
            }
            streams.push((stream, got));
        }
        let (mut on_b, mut got_b) = streams.pop().unwrap();
        let (mut on_a, mut got_a) = streams.pop().unwrap();
        stop_b.send(()).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(2), on_b.read_to_end(&mut got_b)).await;
        ended.expect("the second server's stream ends at its stop").unwrap();
        tokio::time::timeout(Duration::from_secs(2), serving_b).await.expect("the second server returns").unwrap().unwrap();
        let more = tokio::time::timeout(Duration::from_millis(400), on_a.read_buf(&mut got_a)).await;
        assert!(more.is_err(), "the app's stream goes on: {more:?}");
        stop_a.send(()).unwrap();
        let more = tokio::time::timeout(Duration::from_millis(400), on_a.read_buf(&mut got_a)).await;
        assert!(more.is_err(), "the app's stream is the drain's to end: {more:?}");
        serving_a.abort();
    }

    /// The stream's wait for its server's stop is what ends it when the connection is not what
    /// polls it: an app that forwards its feed through a channel, say. Here the handler polls
    /// the stream first, with a waker that wakes nothing, and a task of its own polls it from
    /// then on, so the wait has to be made and has to follow the stream to the second waker.
    /// The connection's own poll at the stop looks at a channel and learns nothing from it.
    #[cfg(feature = "feed")]
    #[tokio::test]
    async fn a_feed_stream_polled_by_another_task_ends_at_its_servers_stop() {
        type Failed = Box<dyn std::error::Error + Send + Sync>;
        let app = || {
            let feed = Followed::feed();
            App::new(Routes::from(Table::new().route(
                "/live",
                get(move || {
                    let opened = Followed::open(&feed);
                    async move {
                        let mut body = crate::body::Body::wrap_feed(opened.into_body(), std::convert::identity);
                        let mut nobody = std::task::Context::from_waker(std::task::Waker::noop());
                        let mut first = Vec::new();
                        while let std::task::Poll::Ready(Some(Ok(frame))) =
                            http_body::Body::poll_frame(std::pin::Pin::new(&mut body), &mut nobody)
                        {
                            first.push(Ok::<_, Failed>(frame.into_data().unwrap()));
                        }
                        let (frames, mut forwarded) = mpsc::unbounded_channel();
                        tokio::spawn(async move {
                            while let Some(frame) =
                                std::future::poll_fn(|cx| http_body::Body::poll_frame(std::pin::Pin::new(&mut body), cx)).await
                            {
                                let _ = frames.send(frame.map(|frame| frame.into_data().unwrap()));
                            }
                        });
                        let rest = futures_util::stream::poll_fn(move |cx| forwarded.poll_recv(cx));
                        let mut res = crate::http::Response::new(crate::body::Body::from_stream(futures_util::StreamExt::chain(
                            futures_util::stream::iter(first),
                            rest,
                        )));
                        res.headers_mut().insert("content-type", crate::http::HeaderValue::from_static("text/event-stream"));
                        res
                    }
                }),
            )))
        };
        a_stream_ends_at_the_stop(false, app, "retry").await;
    }

    /// A feed's open stream ends at the stop of the server that accepted its connection, as a
    /// live stream does: the feed itself watches the process's drain alone, which a stop of a
    /// server's own never is, so the server would wait out the request's deadline.
    #[cfg(feature = "feed")]
    #[tokio::test]
    async fn a_feed_stream_ends_at_the_stop_of_the_server_that_accepted_it() {
        a_stream_ends_at_the_stop(false, following, "retry").await;
    }

    #[cfg(feature = "feed")]
    #[tokio::test]
    async fn per_core_a_feed_stream_ends_at_the_stop_of_the_server_that_accepted_it() {
        a_stream_ends_at_the_stop(true, following, "retry").await;
    }

    /// The stop of one server of a router leaves a feed stream on another server of the same
    /// router open; that stream ends at its own server's stop.
    #[cfg(feature = "feed")]
    #[tokio::test]
    async fn a_feed_stream_on_another_server_of_the_same_router_goes_on() {
        let router = following().router();
        let (_a, stop_a, serving_a) = router_on(router.clone(), crate::Server::default()).await;
        let (b, stop_b, serving_b) = router_on(router, crate::Server::default()).await;
        let mut stream = send(b, b"GET /live HTTP/1.1\r\nhost: localhost\r\n\r\n").await;
        let mut got = Vec::new();
        while !String::from_utf8_lossy(&got).contains("retry") {
            assert!(stream.read_buf(&mut got).await.unwrap() > 0);
        }
        stop_a.send(()).unwrap();
        tokio::time::timeout(WAIT, serving_a).await.expect("a returns").unwrap().unwrap();
        let more = tokio::time::timeout(Duration::from_millis(400), stream.read_buf(&mut got)).await;
        assert!(more.is_err(), "b's stream goes on: {:?} {}", more, String::from_utf8_lossy(&got));
        stop_b.send(()).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut got)).await;
        ended.expect("b's stream ends at b's stop").unwrap();
        assert!(String::from_utf8_lossy(&got).ends_with("0\r\n\r\n"));
        tokio::time::timeout(Duration::from_secs(2), serving_b).await.expect("b returns").unwrap().unwrap();
    }

    /// A kept page made again apart from its request is counted with the work of the server
    /// that accepted the request, and ends at that server's stop, where a run counted with the
    /// router's app would go on untold to its deadline.
    #[tokio::test]
    async fn a_kept_page_made_again_ends_at_its_servers_stop() {
        /// Says when the run that holds it is over, dropped or returned.
        struct Over(mpsc::UnboundedSender<&'static str>);

        impl Drop for Over {
            fn drop(&mut self) {
                let _ = self.0.send("over");
            }
        }

        let (told, mut tells) = mpsc::unbounded_channel();
        let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let page = move |req: Req| {
            let run = runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let told = told.clone();
            async move {
                if run == 2 {
                    let _ = told.send("began");
                    let _over = Over(told);
                    req.signal().aborted().await;
                }
                let page = req.test_page_for("Made", html! { <p>{format!("made {run}")}</p> });
                crate::Public::new(Duration::from_secs(1), page).stale_while_revalidate(Duration::from_secs(60))
            }
        };
        let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
        let (a, stop_a, serving_a) = router_on(router, crate::Server::default()).await;
        assert!(raw_get(a, "/", "").await.contains("made 1"));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert!(raw_get(a, "/", "").await.contains("made 1"), "given past its lifetime, and made again apart");
        assert_eq!(tokio::time::timeout(WAIT, tells.recv()).await.expect("the second run begins").unwrap(), "began");
        stop_a.send(()).unwrap();
        let over = tokio::time::timeout(Duration::from_secs(2), tells.recv()).await;
        assert_eq!(over.expect("the run ends at its server's stop").unwrap(), "over");
        tokio::time::timeout(WAIT, serving_a).await.expect("a returns").unwrap().unwrap();
    }

    /// The line about tasks that do not run is logged where the program set a subscriber, and
    /// written to standard error where it set none: a server given a router alone sets up no
    /// log of its own.
    #[test]
    fn a_warning_that_has_to_be_seen_goes_to_standard_error_without_a_subscriber() {
        let mut written = Vec::new();
        tracing::subscriber::with_default(tracing::subscriber::NoSubscriber::default(), || {
            crate::app::warn_seen(crate::app::TASKS_NOT_RUN, |line| written.push(line.to_owned()));
        });
        assert_eq!(written, [crate::app::TASKS_NOT_RUN]);
        #[cfg(feature = "log")]
        {
            let lines = Lines(Arc::default());
            let mut written = Vec::new();
            {
                let _logging = log_to(&lines);
                crate::app::warn_seen(crate::app::TASKS_NOT_RUN, |line| written.push(line.to_owned()));
            }
            let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
            assert!(written.is_empty() && text.contains("which do not run here"), "{written:?} {text}");
        }
    }

    /// A server's settings and grace are those of an app that names none: its limit on a
    /// request's head refuses a larger one, and its grace ends a task that does not stop.
    #[tokio::test]
    async fn a_servers_settings_and_grace_reach_an_app_that_names_none() {
        let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
            .task("slow to stop", |_signal: Signal| async { tokio::time::sleep(Duration::from_secs(4)).await });
        let server = crate::Server::default().max_request_head(512).shutdown_grace(Duration::from_millis(100));
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = tokio::spawn(server.serve_on(listeners, app, async {
            let _ = stopped.await;
        }));
        assert!(raw_get(addr, "/", "").await.starts_with("HTTP/1.1 200"));
        let long = format!("x-long: {}\r\n", "a".repeat(1000));
        assert!(raw_get(addr, "/", &long).await.starts_with("HTTP/1.1 431"), "the server's limit on the head");
        let at = std::time::Instant::now();
        stop.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), serving)
            .await
            .expect("the server's grace, not the app's default")
            .unwrap()
            .unwrap();
        assert!(at.elapsed() >= Duration::from_millis(100), "{:?}", at.elapsed());
    }

    /// A router alone keeps that its areas have deadlines of their own: at its server's stop a
    /// connection has the deadline of the request it is answering, not the grace and not the
    /// longest deadline of the app.
    #[tokio::test]
    async fn a_bare_router_on_a_server_holds_a_connection_to_its_own_requests_deadline() {
        use tokio::io::AsyncWriteExt;
        // More than the socket buffers hold, so its writes wait on the reader.
        const BIG: usize = 32 << 20;
        let routes = Table::new().route("/big", get(|| async { vec![b'x'; BIG] }));
        let router = App::new(Routes::from(routes))
            .send_timeout(None)
            .deadline(Duration::from_millis(600))
            .area::<Admin>(|admin| {
                admin.route::<AdminSlow>(crate::Methods::reads(get(|| async { "slow" }))).deadline(Duration::from_secs(3600))
            })
            .router();
        let server = crate::Server::default().send_timeout(None).shutdown_grace(Duration::from_millis(100));
        let (addr, stop, serving) = router_on(router, server).await;
        let mut stalled = tokio::net::TcpStream::connect(addr).await.unwrap();
        stalled.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        let mut head = [0u8; 12];
        stalled.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        let at = std::time::Instant::now();
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, serving).await.expect("not the area's hour").unwrap().unwrap();
        assert!(at.elapsed() >= Duration::from_millis(500), "not the grace alone: {:?}", at.elapsed());
    }
}
