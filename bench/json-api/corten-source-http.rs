use http_body_util::{BodyExt, Empty};
use hyper::{Request, StatusCode, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use std::{
    collections::VecDeque,
    future::{Future, poll_fn},
    pin::{Pin, pin},
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
use tokio::net::TcpStream;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Body = Empty<Bytes>;
type Answer = (StatusCode, Bytes);
// The matched profile admits 1,000 connections. This counts idle sockets, not active requests.
const MAX_IDLE: usize = 1_000;

struct Connection {
    sender: http1::SendRequest<Body>,
    driver: Pin<Box<http1::Connection<TokioIo<TcpStream>, Body>>>,
}
impl Connection {
    fn ready(&mut self) -> bool {
        self.driver.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending() && self.sender.is_ready()
    }
}

/// A pool belongs to one source with one immutable HTTP origin. Active reads are never shared.
#[derive(Clone, Default)]
pub struct Pool(Arc<Mutex<VecDeque<(Instant, Connection)>>>);

impl Pool {
    fn take(&self, max_idle: Duration) -> Option<Connection> {
        loop {
            let (since, mut conn) = self.0.lock().unwrap().pop_back()?;
            if since.elapsed() < max_idle && conn.ready() {
                return Some(conn);
            }
        }
    }

    fn put(&self, conn: Connection, max_idle: Duration, limit: usize) {
        let mut idle = self.0.lock().unwrap();
        let now = Instant::now();
        let expired = if idle.front().is_some_and(|(since, _)| now.duration_since(*since) >= max_idle) {
            idle.partition_point(|(since, _)| now.duration_since(*since) >= max_idle)
        } else {
            0
        };
        // Take the short path when nothing expired. Socket destructors run after unlocking.
        let retired: Vec<_> = idle.drain(..expired).collect();
        if idle.len() < limit {
            idle.push_back((Instant::now(), conn));
        }
        drop(idle);
        drop(retired);
    }

    pub async fn exchange(&self, url: &reqwest::Url, request: Request<Body>, max_idle: Duration) -> Result<Answer, Error> {
        let conn = match self.take(max_idle) {
            Some(conn) => conn,
            None => {
                let host = url.host_str().ok_or("native record source requires a host")?;
                let socket = TcpStream::connect((host.trim_matches(['[', ']']), url.port().unwrap_or(80))).await?;
                socket.set_nodelay(true)?;
                let (sender, driver) = http1::handshake(TokioIo::new(socket)).await?;
                Connection { sender, driver: Box::pin(driver) }
            }
        };
        self.send(conn, request, max_idle).await
    }

    async fn send(&self, mut conn: Connection, request: Request<Body>, max_idle: Duration) -> Result<Answer, Error> {
        let answer = {
            let mut read = pin!(read(&mut conn.sender, request));
            let done = poll_fn(|cx| {
                if let Poll::Ready(result) = read.as_mut().poll(cx) {
                    return Poll::Ready(result.map(Some));
                }
                conn.driver.as_mut().poll(cx).map(|result| result.map(|()| None).map_err(Error::from))
            })
            .await?;
            match done {
                Some(answer) => answer,
                None => {
                    // Hyper can finish on an idle peer close without taking the queued GET. Dropping
                    // its receiver settles the response future immediately; never replay that GET.
                    drop(conn.driver);
                    return read.await;
                }
            }
        };
        if conn.ready() {
            self.put(conn, max_idle, MAX_IDLE);
        }
        Ok(answer)
    }
}

async fn read(sender: &mut http1::SendRequest<Body>, request: Request<Body>) -> Result<Answer, Error> {
    let response = sender.send_request(request).await?;
    let status = response.status();
    let mut body = response.into_body();
    if status.is_success() {
        Ok((status, body.collect().await?.to_bytes()))
    } else {
        while let Some(frame) = body.frame().await {
            frame?;
        }
        Ok((status, Bytes::new()))
    }
}

impl Pool {
    pub async fn get(
        &self,
        url: &reqwest::Url,
        traceparent: Option<&str>,
        deadline: Duration,
        max_idle: Duration,
    ) -> corten::Result<(StatusCode, Bytes)> {
        match tokio::time::timeout(deadline, self.get_inner(url, traceparent, max_idle)).await {
            Ok(response) => response.map_err(corten::Error::new),
            Err(error) => Err(corten::Error::new(error).with_status(StatusCode::GATEWAY_TIMEOUT)),
        }
    }

    async fn get_inner(
        &self,
        url: &reqwest::Url,
        traceparent: Option<&str>,
        max_idle: Duration,
    ) -> Result<(StatusCode, Bytes), Error> {
        if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
            return Err("native record source requires direct HTTP without credentials".into());
        }
        let host = url.host_str().ok_or("native record source requires a host")?;
        let authority = url.port().map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
        let path = url.query().map_or_else(|| url.path().to_owned(), |query| format!("{}?{query}", url.path()));
        let mut request = Request::get(path).header(hyper::header::HOST, &authority).header(hyper::header::ACCEPT, "*/*");
        if let Some(parent) = traceparent {
            request = request.header("traceparent", parent);
        }
        let request = request.body(Body::new())?;
        self.exchange(url, request, max_idle).await
    }
}

#[cfg(test)]
mod pool_tests {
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

    #[tokio::test]
    async fn close_between_checkout_and_first_read_is_not_a_deadline() {
        let pool = Pool::default();
        let (conn, peer, observer) = idle_connection().await;
        // Hyper distinguishes EOF before the first response (an error) from EOF after a
        // completed exchange (a clean driver exit). Exercise the latter, as the source does.
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let mut peer = BufReader::new(peer);
        let warm = async {
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(peer.read_line(&mut head).await.unwrap(), 0);
            }
            peer.get_mut().write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await.unwrap();
        };
        let request = Request::get("/warm").body(Body::new()).unwrap();
        let (answer, ()) = tokio::join!(pool.send(conn, request, IDLE), warm);
        assert_eq!(answer.unwrap().0, StatusCode::OK);
        let conn = pool.take(IDLE).expect("the completed first exchange was reusable");
        drop(peer);
        assert_eq!(observer.peek(&mut [0]).await.unwrap(), 0);
        let answer = pool.send(conn, Request::get("/").body(Body::new()).unwrap(), IDLE);
        assert!(tokio::time::timeout(Duration::from_secs(1), answer).await.expect("closed exchange must settle").is_err());
        assert!(pool.take(IDLE).is_none());
    }

    #[tokio::test]
    async fn unsolicited_bytes_disqualify_an_idle_socket() {
        let pool = Pool::default();
        let (conn, peer, observer) = idle_connection().await;
        pool.put(conn, IDLE, MAX_IDLE);
        peer.writable().await.unwrap();
        assert_eq!(peer.try_write(b"x").unwrap(), 1);
        assert_eq!(observer.peek(&mut [0]).await.unwrap(), 1);
        assert!(pool.take(IDLE).is_none());
    }

    #[tokio::test]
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
}
