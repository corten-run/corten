//! The io_uring connection against a plain Tokio client. Each test notes and skips where the
//! kernel refuses a ring (a seccomp profile that blocks io_uring, or a kernel before 6.1).
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn pair() -> (Stream, tokio::net::TcpStream) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (client, accepted) = tokio::join!(tokio::net::TcpStream::connect(listener.local_addr().unwrap()), listener.accept());
    (Stream::new(accepted.unwrap().0).unwrap(), client.unwrap())
}

macro_rules! ringed {
    ($stream:expr) => {
        if !matches!($stream, Stream::Ring(_)) {
            eprintln!("corten::uring: no io_uring on this system; skipped");
            return;
        }
    };
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|at| (at as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[tokio::test]
async fn a_connection_reads_what_arrives_and_its_writes_reach_the_client() {
    let (mut server, mut client) = pair().await;
    ringed!(server);
    client.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    let mut buf = [0; 64];
    let n = server.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"GET / HTTP/1.1\r\n\r\n");
    server.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
    server.flush().await.unwrap();
    let mut answer = [0; 19];
    client.read_exact(&mut answer).await.unwrap();
    assert_eq!(&answer, b"HTTP/1.1 200 OK\r\n\r\n");
    // Several writes before the first send completes go out in order.
    for piece in [&b"one "[..], b"two ", b"three"] {
        server.write_all(piece).await.unwrap();
    }
    server.flush().await.unwrap();
    let mut three = [0; 13];
    client.read_exact(&mut three).await.unwrap();
    assert_eq!(&three, b"one two three");
}

#[tokio::test]
async fn a_read_takes_what_several_receives_brought_into_a_small_buffer() {
    let (mut server, mut client) = pair().await;
    ringed!(server);
    let sent = pattern(10_000, 7);
    client.write_all(&sent).await.unwrap();
    let mut got = Vec::new();
    let mut small = [0; 100];
    while got.len() < sent.len() {
        let n = server.read(&mut small).await.unwrap();
        assert!(n > 0);
        got.extend_from_slice(&small[..n]);
    }
    assert_eq!(got, sent);
}

#[tokio::test]
async fn a_large_answer_reaches_a_client_that_reads_slowly() {
    let (mut server, mut client) = pair().await;
    ringed!(server);
    let sent = pattern(3 << 20, 3);
    let reader = tokio::spawn(async move {
        let mut got = Vec::new();
        let mut chunk = vec![0; 64 * 1024];
        loop {
            let n = client.read(&mut chunk).await.unwrap();
            if n == 0 {
                break got;
            }
            got.extend_from_slice(&chunk[..n]);
            if got.len() < 1 << 20 {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        }
    });
    for piece in sent.chunks(100_000) {
        server.write_all(piece).await.unwrap();
    }
    server.flush().await.unwrap();
    server.shutdown().await.unwrap();
    let got = reader.await.unwrap();
    assert_eq!(got.len(), sent.len());
    assert!(got == sent);
}

#[tokio::test]
async fn the_ends_of_each_side_are_seen() {
    let (mut server, mut client) = pair().await;
    ringed!(server);
    client.write_all(b"last").await.unwrap();
    client.shutdown().await.unwrap();
    let mut got = Vec::new();
    server.read_to_end(&mut got).await.unwrap();
    assert_eq!(got, b"last");
    server.write_all(b"bye").await.unwrap();
    server.shutdown().await.unwrap();
    let mut answer = Vec::new();
    client.read_to_end(&mut answer).await.unwrap();
    assert_eq!(answer, b"bye");
}

#[tokio::test]
async fn a_dropped_connection_closes_its_socket() {
    let (server, mut client) = pair().await;
    ringed!(server);
    drop(server);
    let mut buf = [0; 8];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), client.read(&mut buf)).await.unwrap().unwrap_or(0);
    assert_eq!(n, 0);
}

/// A connection that leaves more than `HELD_MOST` buffers unread has its receive paused and taken
/// up again as it reads, and loses nothing.
#[tokio::test]
async fn a_connection_that_does_not_read_pauses_its_receive_and_loses_nothing() {
    let (mut server, mut client) = pair().await;
    ringed!(server);
    let sent = pattern(HELD_MOST * BUF_LEN * 8, 11);
    let writer = {
        let sent = sent.clone();
        tokio::spawn(async move {
            client.write_all(&sent).await.unwrap();
            client
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let mut got = vec![0; sent.len()];
    server.read_exact(&mut got).await.unwrap();
    assert!(got == sent);
    drop(writer.await.unwrap());
}

/// More connections hold data unread than the worker has buffers: those that find none receive
/// into a buffer of their own (`ENOBUFS`), and every byte arrives.
#[tokio::test]
async fn connections_that_find_no_buffer_receive_into_their_own() {
    let mut pairs = Vec::new();
    for _ in 0..usize::from(BUFS) / 2 + 64 {
        pairs.push(pair().await);
    }
    ringed!(pairs[0].0);
    let sent = pattern(2 * BUF_LEN + 100, 5);
    for (_, client) in &mut pairs {
        client.write_all(&sent).await.unwrap();
    }
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    for (server, _) in &mut pairs {
        let mut got = vec![0; sent.len()];
        server.read_exact(&mut got).await.unwrap();
        assert!(got == sent);
    }
}

/// The kernel sets the task-run flag when a receive completes, which is how an idle driver knows
/// to enter without a system call to ask.
#[tokio::test]
async fn a_completed_receive_raises_the_task_run_flag() {
    let (server, mut client) = pair().await;
    ringed!(server);
    // Let the driver take the receive to the kernel and go idle.
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    client.write_all(b"x").await.unwrap();
    let start = std::time::Instant::now();
    let raised = loop {
        let flag = RING.with(|cell| cell.borrow_mut().as_mut().unwrap().uring.submission().taskrun());
        if flag || start.elapsed() > std::time::Duration::from_secs(2) {
            break flag;
        }
        std::thread::yield_now();
    };
    assert!(raised);
    drop(server);
}

/// A keep-alive client as the arena entry's build trains with, on its own thread: a GET, a POST
/// with a length and a chunked POST whose head, chunk and end arrive as separate writes, in turn
/// on one connection, each answered before the next is sent.
#[tokio::test]
async fn a_served_connection_answers_requests_whose_bodies_arrive_in_pieces() {
    use http_body_util::BodyExt;
    use std::io::{Read, Write};
    let (probe, _) = pair().await;
    ringed!(probe);
    drop(probe);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let service = tower::service_fn(|request: crate::handler::Request| async move {
        let body = request.into_body().collect().await.map(|body| body.to_bytes()).unwrap_or_default();
        Ok::<_, std::convert::Infallible>(crate::response::Response::new(format!("{}", body.len()).into()))
    });
    let server = tokio::spawn(crate::Server::default().serve_wrapped(
        vec![listener],
        |tcp| std::future::ready(Stream::new(tcp)),
        service,
        async {
            let _ = stopped.await;
        },
    ));
    let client = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let mut tcp = std::net::TcpStream::connect(addr).unwrap();
        tcp.set_nodelay(true).unwrap();
        tcp.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
        let mut pending = Vec::new();
        for i in 0..300 {
            let (pieces, want): (Vec<&[u8]>, &str) = match i % 3 {
                0 => (vec![b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"], "0"),
                1 => (vec![b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n20"], "2"),
                _ => (
                    vec![b"POST / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n", b"2\r\n20\r\n", b"0\r\n\r\n"],
                    "2",
                ),
            };
            for piece in pieces {
                tcp.write_all(piece).unwrap();
                std::thread::sleep(std::time::Duration::from_micros(300));
            }
            // One answer: its head, then the body its length names.
            let mut chunk = [0; 4096];
            let (head, body) = loop {
                if let Some(end) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&pending[..end]).to_ascii_lowercase();
                    let len: usize = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .map(|len| len.trim().parse().unwrap())
                        .unwrap_or(0);
                    if pending.len() >= end + 4 + len {
                        let body = String::from_utf8_lossy(&pending[end + 4..end + 4 + len]).into_owned();
                        pending.drain(..end + 4 + len);
                        break (head, body);
                    }
                }
                match tcp.read(&mut chunk) {
                    Ok(0) => return Err(format!("request {i}: closed")),
                    Ok(n) => pending.extend_from_slice(&chunk[..n]),
                    Err(error) => return Err(format!("request {i} (kind {}): {error}", i % 3)),
                }
            };
            if !head.starts_with("http/1.1 200") || body != want {
                return Err(format!("request {i}: {head:?} {body:?}"));
            }
        }
        Ok(())
    });
    let outcome = client.await.unwrap();
    stop.send(()).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
    outcome.unwrap();
}

/// A ring is made only where epoll reports its descriptor for each receive that completes into
/// deferred work (the driver's wait); this kernel does, or `Stream::new` gives back the TCP stream.
#[tokio::test]
async fn a_ring_is_made_only_where_epoll_reports_its_receives() {
    let (server, _client) = pair().await;
    ringed!(server);
    let made = RING.with(|cell| cell.borrow().is_some());
    assert!(made);
}