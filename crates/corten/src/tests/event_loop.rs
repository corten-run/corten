//! [`App::own_loop`]: connections served on Corten's own event loops, with their waits on the
//! loop's timers and Tokio calls on the runtime that called `serve`. Margins are seconds: how late a
//! wait ends under load is measured, not tested here.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const WAIT: Duration = Duration::from_secs(5);

fn on_a_loop() -> bool {
    std::thread::current().name().is_some_and(|name| name.starts_with("corten-loop-"))
}

async fn answer(stream: &mut tokio::net::TcpStream) -> (String, String) {
    tokio::time::timeout(WAIT, super::server::read_answer(stream)).await.expect("the loop answered")
}

/// Serves `routes` with `own_loop` (and `app`'s settings) on a port of its own until the returned
/// sender is used or dropped.
async fn serve(
    routes: Table,
    app: impl FnOnce(App) -> App,
) -> (std::net::SocketAddr, tokio::sync::oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = app(App::new(Routes::from(routes)).own_loop());
    let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    (addr, stop, server)
}

#[tokio::test]
async fn a_loop_serves_kept_alive_and_pipelined_requests_on_its_own_thread() {
    let routes = Table::new().route("/", get(|| async { std::thread::current().name().unwrap_or("").to_owned() }));
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let thread = answer(&mut stream).await.1;
    assert!(thread.starts_with("corten-loop-"), "{thread}");
    // Three in one write: answered in order, on the same loop.
    stream.write_all(&b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n".repeat(3)).await.unwrap();
    for _ in 0..3 {
        assert_eq!(answer(&mut stream).await.1, thread);
    }
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
    assert_eq!(tokio::time::timeout(WAIT, stream.read(&mut [0])).await.unwrap().unwrap(), 0, "shutdown closed it");
    assert!(tokio::net::TcpStream::connect(addr).await.is_err(), "the socket is closed");
}

#[tokio::test]
async fn a_loops_waits_end_after_their_deadline_on_the_loop() {
    let routes = Table::new().route(
        "/",
        get(|| async {
            let start = crate::time::Instant::now();
            crate::time::sleep(Duration::from_millis(20)).await;
            let waited = start.elapsed();
            let queued = crate::time::queued_here().0;
            format!("{} {} {}", on_a_loop(), waited >= Duration::from_millis(20) && waited < WAIT, queued > 0)
        }),
    );
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut streams = Vec::new();
    for _ in 0..16 {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
        streams.push(stream);
    }
    for stream in &mut streams {
        assert_eq!(answer(stream).await.1, "true true true");
    }
    drop(stop);
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// A handler's Tokio calls reach the runtime that called `serve`: a spawned task runs there, and
/// Tokio's own timer and sockets wake the loop's task from it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_handlers_tokio_calls_reach_the_runtime_that_called_serve() {
    let echo = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let echo_addr = echo.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = echo.accept().await.unwrap();
            tokio::spawn(async move {
                let mut byte = [0u8; 1];
                while socket.read_exact(&mut byte).await.is_ok() {
                    let _ = socket.write_all(&byte).await;
                }
            });
        }
    });
    let routes = Table::new().route(
        "/",
        get(move || async move {
            let spawned = tokio::spawn(async { on_a_loop() }).await.unwrap();
            tokio::time::sleep(Duration::from_millis(5)).await;
            let mut socket = tokio::net::TcpStream::connect(echo_addr).await.unwrap();
            socket.write_all(b"x").await.unwrap();
            let mut byte = [0u8; 1];
            socket.read_exact(&mut byte).await.unwrap();
            format!("{} {} {}", on_a_loop(), spawned, byte[0] as char)
        }),
    );
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    assert_eq!(answer(&mut stream).await.1, "true false x");
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// An answer larger than the socket takes at once waits for room and goes out whole; a body larger
/// than one read comes in whole.
#[tokio::test]
async fn a_loop_sends_and_reads_what_does_not_fit_in_one_call() {
    let routes = Table::new()
        .route("/big", get(|| async { "x".repeat(8 << 20) }))
        .route("/len", crate::router::post(|body: String| async move { body.len().to_string() }));
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET /big HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    // Let the socket fill before reading.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let (_, body) = answer(&mut stream).await;
    assert_eq!(body.len(), 8 << 20);
    let sent = vec![b'y'; 512 << 10];
    let head =
        format!("POST /len HTTP/1.1\r\nhost: localhost\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n", sent.len());
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&sent).await.unwrap();
    let (head, body) = answer(&mut stream).await;
    assert_eq!(body, (512 << 10).to_string(), "{head}");
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// The cap holds across loops, and a connection that closes gives its place back.
#[tokio::test]
async fn a_loops_connections_are_held_to_the_cap() {
    let routes = Table::new().route("/", get(|| async { "ok" }));
    let (addr, stop, server) = serve(routes, |app| app.max_connections(2)).await;
    let ask = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let mut held = Vec::new();
    for _ in 0..2 {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(ask).await.unwrap();
        assert_eq!(answer(&mut stream).await.1, "ok");
        held.push(stream);
    }
    let mut next = tokio::net::TcpStream::connect(addr).await.unwrap();
    next.write_all(ask).await.unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(100), next.read_u8()).await.is_err(), "over the cap");
    drop(held.pop());
    assert_eq!(answer(&mut next).await.1, "ok");
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// A connection still answering when shutdown begins is cut once the grace has passed, and the
/// loop's end drops it there (its socket closes).
#[tokio::test]
async fn a_loop_cuts_a_connection_still_answering_after_the_grace() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let routes = Table::new().route(
        "/",
        get(move || {
            counted.fetch_add(1, SeqCst);
            async {
                crate::time::sleep(Duration::from_secs(3600)).await;
                "late"
            }
        }),
    );
    let (addr, stop, server) = serve(routes, |app| app.deadline(None).shutdown_grace(Duration::from_millis(50))).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    while calls.load(SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
    let mut rest = Vec::new();
    let read = tokio::time::timeout(WAIT, stream.read_to_end(&mut rest)).await.unwrap();
    assert!(read.is_err() || rest.is_empty(), "closed without an answer");
}

/// A loop with nothing to do waits in the kernel: it takes no CPU time.
#[tokio::test]
async fn an_idle_loop_takes_no_cpu_time() {
    let routes = Table::new().route("/", get(|| async { "ok" }));
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    answer(&mut stream).await;
    let ticks = || {
        let mut total = 0u64;
        for task in std::fs::read_dir("/proc/self/task").unwrap() {
            let path = task.unwrap().path();
            let comm = std::fs::read_to_string(path.join("comm")).unwrap_or_default();
            if comm.starts_with("corten-loop") {
                let stat = std::fs::read_to_string(path.join("stat")).unwrap_or_default();
                let fields: Vec<&str> = stat.rsplit(')').next().unwrap().split_whitespace().collect();
                if fields.len() < 13 {
                    continue; // The thread ended as it was read.
                }
                total += fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
            }
        }
        total
    };
    let before = ticks();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let after = ticks();
    assert!(after - before < 20, "the loops took {} ticks in 2 s", after - before);
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// Where the loops are asked to use an io_uring (`CORTEN_EXP_LOOP_URING=1`) and the kernel allows
/// one, connections go through it; otherwise through epoll.
#[tokio::test]
async fn a_loop_uses_the_io_it_was_asked_for() {
    let routes = Table::new().route("/", get(|| async { crate::event_loop::on_ring().to_string() }));
    let (addr, stop, server) = serve(routes, |app| app).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
    let ring = answer(&mut stream).await.1 == "true";
    assert!(ring || !crate::event_loop::ring_asked() || std::env::var("CORTEN_EXP_LOOP_URING_OPTIONAL").is_ok());
    assert!(!ring || crate::event_loop::ring_asked());
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}
