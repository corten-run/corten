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
                if let Poll::Ready(result) = conn.driver.as_mut().poll(cx) {
                    return Poll::Ready(result.map(|()| None).map_err(Error::from));
                }
                read.as_mut().poll(cx).map(|result| result.map(Some))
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

#[cfg(test)]
#[path = "native_pool_tests.rs"]
mod pool_tests;
