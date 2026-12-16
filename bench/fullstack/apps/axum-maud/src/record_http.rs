use crate::native_pool::Pool;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use http_body_util::Empty;
use hyper::{Request, body::Bytes};
use serde::{Serialize, de::DeserializeOwned};
use std::{error::Error, sync::Arc, time::Duration};
use url::Position;

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);

/// Stay below the Node fixtures' five-second advertised keep-alive. The reqwest page and item
/// clients expire idle sockets on a timer; the native JSON pool skips them at checkout and
/// prunes expired entries when returning a healthy connection. Neither reuses one idle four seconds.
pub const UPSTREAM_IDLE: Duration = Duration::from_secs(4);

pub fn page_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(UPSTREAM_TIMEOUT)
        .pool_idle_timeout(UPSTREAM_IDLE)
        .build()
        .expect("pooled record HTTP client")
}

pub async fn native_json<T: DeserializeOwned>(pool: &Pool, url: &reqwest::Url, name: &str) -> Result<Option<Arc<T>>, String> {
    let (status, bytes) = native_get(pool, url).await.map_err(|error| error.to_string())?;
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("{name} API returned {status}"));
    }
    serde_json::from_slice(&bytes).map(|record| Some(Arc::new(record))).map_err(|error| error.to_string())
}

type Exchange = Result<(StatusCode, Bytes), Box<dyn Error + Send + Sync>>;

async fn native_get(pool: &Pool, url: &reqwest::Url) -> Exchange {
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err("native record source requires direct HTTP without credentials".into());
    }
    let request = Request::get(&url[Position::BeforePath..Position::AfterQuery])
        .header(header::ACCEPT, "*/*")
        .header(header::HOST, &url[Position::BeforeHost..Position::AfterPort])
        .body(Empty::<Bytes>::new())?;
    tokio::time::timeout(UPSTREAM_TIMEOUT, pool.exchange(url, request, UPSTREAM_IDLE)).await?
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

    #[tokio::test]
    async fn a_reused_connection_lost_after_the_get_is_not_replayed() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let peer = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut reader = BufReader::new(socket);
            for id in ["warm", "lost"] {
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with(&format!("GET /marketplace/records/{id} HTTP/1.1\r\n")));
                if id == "warm" {
                    reader.get_mut().write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").unwrap();
                }
            }
            // Drop the socket after consuming the second GET but before sending its headers.
            listener
        });
        let pool = Pool::default();
        let url = |id| format!("{base}/marketplace/records/{id}").parse().unwrap();
        assert!(native_json::<serde_json::Value>(&pool, &url("warm"), "marketplace").await.unwrap().is_none());
        assert!(native_json::<serde_json::Value>(&pool, &url("lost"), "marketplace").await.is_err());
        let listener = peer.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    async fn check_timeout_closes_socket(prefix: &[u8]) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let authority = listener.local_addr().unwrap();
        let url = format!("http://{authority}/catalog/records/probe?key=value").parse::<reqwest::Url>().unwrap();
        let pool = Pool::default();
        let read = native_get(&pool, &url);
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
