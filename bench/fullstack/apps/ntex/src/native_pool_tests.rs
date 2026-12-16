use super::*;
use tokio::net::TcpListener;

const IDLE: Duration = Duration::from_secs(4);

// The duplicate descriptor lets the test wait for a FIN or data without polling Hyper.
async fn idle_connection() -> (Connection, TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap().into_std().unwrap();
    let observer = TcpStream::from_std(client.try_clone().unwrap()).unwrap();
    let (peer, _) = listener.accept().await.unwrap();
    let (sender, driver) = http1::handshake(TokioIo::new(TcpStream::from_std(client).unwrap())).await.unwrap();
    let mut conn = Connection { sender, driver: Box::pin(driver) };
    assert!(conn.ready());
    (conn, peer, observer)
}

#[ntex::test]
async fn close_between_checkout_and_first_read_is_not_a_deadline() {
    let pool = Pool::default();
    let (conn, peer, observer) = idle_connection().await;
    // Hyper distinguishes EOF before the first response (an error) from EOF after a
    // completed exchange (a clean driver exit). Exercise the latter, as the source does.
    use std::io::{BufRead, BufReader, Write};
    let peer = peer.into_std().unwrap();
    peer.set_nonblocking(false).unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let warm = std::thread::spawn(move || {
        let mut peer = BufReader::new(peer);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(peer.read_line(&mut head).unwrap(), 0);
        }
        peer.get_mut().write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
        peer.into_inner()
    });
    let request = Request::get("/warm").body(Body::new()).unwrap();
    let answer = tokio::time::timeout(IDLE, pool.send(conn, request, IDLE)).await.unwrap();
    let peer = warm.join().unwrap();
    assert_eq!(answer.unwrap().0, StatusCode::OK);
    let conn = pool.take(IDLE).expect("the completed first exchange was reusable");
    drop(peer);
    assert_eq!(observer.peek(&mut [0]).await.unwrap(), 0);
    let answer = pool.send(conn, Request::get("/").body(Body::new()).unwrap(), IDLE);
    assert!(tokio::time::timeout(Duration::from_secs(1), answer).await.expect("closed exchange must settle").is_err());
    assert!(pool.take(IDLE).is_none());
}

#[ntex::test]
async fn unsolicited_bytes_disqualify_an_idle_socket() {
    let pool = Pool::default();
    let (conn, peer, observer) = idle_connection().await;
    pool.put(conn, IDLE, MAX_IDLE);
    peer.writable().await.unwrap();
    assert_eq!(peer.try_write(b"x").unwrap(), 1);
    assert_eq!(observer.peek(&mut [0]).await.unwrap(), 1);
    assert!(pool.take(IDLE).is_none());
}

#[ntex::test]
async fn surplus_idle_sockets_are_closed_not_kept() {
    let pool = Pool::default();
    let (first, _first_peer, _first_observer) = idle_connection().await;
    let (surplus, peer, observer) = idle_connection().await;
    drop(observer);
    // Exercise the actual admission path at a small cap, without opening 1,001 sockets.
    assert_eq!(MAX_IDLE, 1_000);
    pool.put(first, IDLE, 1);
    pool.put(surplus, IDLE, 1);
    assert_eq!(tokio::time::timeout(Duration::from_secs(1), peer.peek(&mut [0])).await.unwrap().unwrap(), 0);
    assert!(pool.take(IDLE).is_some());
    assert!(pool.take(IDLE).is_none());
}

#[ntex::test]
async fn returning_a_connection_closes_expired_idle_sockets() {
    let pool = Pool::default();
    let (first, peer, observer) = idle_connection().await;
    drop(observer);
    let (second, _peer, _observer) = idle_connection().await;
    pool.put(first, IDLE, 2);
    pool.put(second, Duration::ZERO, 2);
    // Before any checkout, the expired first socket is closed and the second remains available.
    assert_eq!(tokio::time::timeout(Duration::from_secs(1), peer.peek(&mut [0])).await.unwrap().unwrap(), 0);
    assert!(pool.take(IDLE).is_some());
    assert!(pool.take(IDLE).is_none());
}
