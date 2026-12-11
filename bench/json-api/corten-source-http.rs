use http_body_util::{BodyExt, Empty};
use hyper::{Request, StatusCode, body::Bytes, client::conn::http1, header};
use hyper_util::rt::TokioIo;
use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Waker},
    time::{Duration, Instant},
};
use tokio::net::TcpStream;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Body = Empty<Bytes>;

struct Connection {
    sender: http1::SendRequest<Body>,
    driver: Pin<Box<http1::Connection<TokioIo<TcpStream>, Body>>>,
}

impl Connection {
    // Run Hyper once before reuse: a peer close or unsolicited input can arrive while idle.
    // No request has been submitted, and we never replay one if the peer closes after this check.
    fn ready(&mut self) -> bool {
        self.driver.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending() && self.sender.is_ready()
    }
}

struct Idle {
    since: Instant,
    authority: String,
    connection: Connection,
}

/// Each source has one origin. Only completed idle connections are shared, never an in-flight driver.
#[derive(Clone, Default)]
pub struct Pool(Arc<Mutex<VecDeque<Idle>>>);

impl Pool {
    fn take(&self, authority: &str, max_idle: Duration) -> Option<Connection> {
        loop {
            let idle = self.0.lock().unwrap().pop_back()?;
            let mut connection = idle.connection;
            if idle.authority == authority && idle.since.elapsed() < max_idle && connection.ready() {
                return Some(connection);
            }
        }
    }

    pub async fn get(
        &self,
        url: &reqwest::Url,
        traceparent: Option<&str>,
        deadline: Duration,
        max_idle: Duration,
    ) -> corten::Result<(StatusCode, Bytes)> {
        match tokio::time::timeout(deadline, self.exchange(url, traceparent, max_idle)).await {
            Ok(response) => response.map_err(corten::Error::new),
            Err(error) => Err(corten::Error::new(error).with_status(StatusCode::GATEWAY_TIMEOUT)),
        }
    }

    async fn exchange(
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
        let mut request = Request::get(path).header(header::HOST, &authority).header(header::ACCEPT, "*/*");
        if let Some(parent) = traceparent {
            request = request.header("traceparent", parent);
        }
        let request = request.body(Body::new())?;
        let mut connection = match self.take(&authority, max_idle) {
            Some(connection) => connection,
            None => {
                let socket = TcpStream::connect((host.trim_matches(['[', ']']), url.port().unwrap_or(80))).await?;
                socket.set_nodelay(true)?;
                let (sender, driver) = http1::handshake(TokioIo::new(socket)).await?;
                Connection { sender, driver: Box::pin(driver) }
            }
        };
        // As before, the request future owns the socket during the entire exchange. No spawned
        // driver can outlive a cancellation, timeout or incomplete body.
        let response = {
            let read = read(&mut connection.sender, request);
            tokio::pin!(read);
            tokio::select! {
                response = &mut read => response?,
                result = &mut connection.driver => { result?; return read.await; }
            }
        };
        if connection.ready() {
            let mut idle = self.0.lock().unwrap();
            while idle.front().is_some_and(|entry| entry.since.elapsed() >= max_idle) {
                idle.pop_front();
            }
            if idle.len() < 256 {
                idle.push_back(Idle { since: Instant::now(), authority, connection });
            }
        }
        Ok(response)
    }
}

async fn read(sender: &mut http1::SendRequest<Body>, request: Request<Body>) -> Result<(StatusCode, Bytes), Error> {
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
