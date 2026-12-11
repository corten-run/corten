use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use http_body_util::{BodyExt, Empty};
use hyper::{Request, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use serde::{Serialize, de::DeserializeOwned};
use std::{error::Error, sync::Arc, time::Duration};
use tokio::net::TcpStream;
use url::Position;

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a connection to an upstream may sit idle in the pool before a request opens a new one
/// instead (this client and the item API's, `items.rs`). The catalog and marketplace fixtures
/// (`bench/catalog/upstream.mjs`, `bench/marketplace/upstream.mjs`) and the item API
/// (`bench/fullstack/item-api/server.mjs`), all Node HTTP servers, answer with
/// `Keep-Alive: timeout=5` and close a connection idle for their 5 s keep-alive timeout plus
/// Node's 1 s buffer. A request written to a
/// pooled connection as the fixture closes it fails in the send (reqwest keeps an idle connection
/// for 90 s unless told otherwise), so the pool drops a connection a second before the shortest
/// time the fixtures advertise.
pub const UPSTREAM_IDLE: Duration = Duration::from_secs(4);

pub fn page_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(UPSTREAM_TIMEOUT)
        .pool_idle_timeout(UPSTREAM_IDLE)
        .build()
        .expect("pooled record HTTP client")
}

pub async fn native_json<T: DeserializeOwned>(url: &reqwest::Url, name: &str) -> Result<Option<Arc<T>>, String> {
    let (status, bytes) = native_get(url).await.map_err(|error| error.to_string())?;
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("{name} API returned {status}"));
    }
    serde_json::from_slice(&bytes).map(|record| Some(Arc::new(record))).map_err(|error| error.to_string())
}

type Exchange = Result<(StatusCode, Bytes), Box<dyn Error + Send + Sync>>;

async fn native_get(url: &reqwest::Url) -> Exchange {
    tokio::time::timeout(UPSTREAM_TIMEOUT, exchange(url)).await?
}

async fn exchange(url: &reqwest::Url) -> Exchange {
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err("native record source requires direct HTTP without credentials".into());
    }
    let host = url.host_str().ok_or("native record source requires a host")?;
    let request = Request::get(&url[Position::BeforePath..Position::AfterQuery])
        .header(header::ACCEPT, "*/*")
        .header(header::HOST, &url[Position::BeforeHost..Position::AfterPort])
        .body(Empty::<Bytes>::new())?;
    let socket = TcpStream::connect((host.trim_matches(['[', ']']), url.port().unwrap_or(80))).await?;
    socket.set_nodelay(true)?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(socket)).await?;
    let read = async {
        let reply = sender.send_request(request).await?;
        let status = reply.status();
        let mut body = reply.into_body();
        if status.is_success() {
            Ok((status, body.collect().await?.to_bytes()))
        } else {
            while let Some(frame) = body.frame().await {
                frame?;
            }
            Ok((status, Bytes::new()))
        }
    };
    // Keep the HTTP driver in this future, so returning or being dropped also drops the socket.
    tokio::pin!(read, connection);
    tokio::select! {
        response = &mut read => response,
        result = &mut connection => { result?; read.await }
    }
}

pub fn problem(status: StatusCode) -> Response {
    #[derive(Serialize)]
    struct Problem {
        title: &'static str,
        status: u16,
    }
    (
        status,
        [(header::CONTENT_TYPE, "application/problem+json")],
        Json(Problem { title: status.canonical_reason().unwrap_or("Error"), status: status.as_u16() }),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use tokio::{
        io::{AsyncBufReadExt, BufReader},
        net::TcpListener,
    };

    async fn check_timeout_closes_socket(prefix: &[u8]) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let authority = listener.local_addr().unwrap();
        let url = format!("http://{authority}/catalog/records/probe?key=value").parse::<reqwest::Url>().unwrap();
        let read = native_get(&url);
        let peer = async {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = BufReader::new(socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(socket.read_line(&mut head).await.unwrap(), 0);
            }
            assert_eq!(head.lines().next().unwrap(), "GET /catalog/records/probe?key=value HTTP/1.1");
            let headers: Vec<_> = head.lines().skip(1).filter(|line| !line.is_empty()).map(str::to_ascii_lowercase).collect();
            assert_eq!(headers.len(), 2, "{headers:?}");
            assert!(headers.contains(&format!("host: {authority}")));
            assert!(headers.contains(&"accept: */*".to_owned()));
            let mut socket = socket.into_inner().into_std().unwrap();
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            socket.write_all(prefix).unwrap();
            socket
        };
        let (result, mut socket) =
            tokio::time::timeout(Duration::from_secs(13), async { tokio::join!(read, peer) }).await.unwrap();
        assert!(result.unwrap_err().is::<tokio::time::error::Elapsed>());
        // Do not yield to an HTTP driver task after the source future returns.
        let observed = socket.read(&mut [0]);
        assert!(matches!(observed, Ok(0)), "upstream socket still open when the deadline returned: {observed:?}");
    }

    #[tokio::test]
    async fn native_timeout_closes_socket_before_headers() {
        check_timeout_closes_socket(b"").await;
    }

    #[tokio::test]
    async fn native_timeout_closes_socket_mid_body() {
        check_timeout_closes_socket(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n{").await;
    }
}
