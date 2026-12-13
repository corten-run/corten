use crate::native_pool::Pool;
use http_body_util::Empty;
use hyper::{Request, StatusCode, body::Bytes, header};
use serde::de::DeserializeOwned;
use std::{collections::HashMap, error::Error, sync::Arc, time::Duration};
use url::Position;

const UPSTREAM_IDLE: Duration = Duration::from_secs(4);
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);

pub enum Source<T> {
    Fixture(HashMap<String, Arc<T>>),
    Api(reqwest::Url, &'static str, Pool),
}

impl<T: DeserializeOwned> Source<T> {
    pub fn load(name: &'static str) -> Self {
        let key = name.to_ascii_uppercase();
        if std::env::var(format!("{key}_SOURCE")).as_deref() == Ok("fixture") {
            let path = std::env::var(format!("{key}_FIXTURE_PATH")).unwrap_or_else(|_| format!("/fixtures/{name}.json"));
            return Self::Fixture(serde_json::from_slice(&std::fs::read(path).expect("fixture file")).expect("typed fixture"));
        }
        Self::api(&std::env::var("API_BASE").unwrap_or_else(|_| "http://localhost:8080".into()), name)
    }

    fn api(base: &str, name: &'static str) -> Self {
        Self::Api(base.parse().expect("upstream URL"), name, Pool::default())
    }

    pub async fn get(&self, id: &str) -> Result<Option<Arc<T>>, Box<dyn std::error::Error>> {
        match self {
            Self::Fixture(records) => Ok(records.get(id).cloned()),
            Self::Api(base, name, pool) => {
                let mut url = base.clone();
                url.path_segments_mut().expect("hierarchical upstream URL").pop_if_empty().extend([*name, "records", id]);
                let (status, bytes) =
                    tokio::time::timeout(UPSTREAM_TIMEOUT, exchange(pool, &url)).await?.map_err(|e| e as Box<dyn Error>)?;
                if status == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !status.is_success() {
                    return Err(format!("upstream returned {status}").into());
                }
                Ok(Some(Arc::new(serde_json::from_slice(&bytes)?)))
            }
        }
    }
}

async fn exchange(pool: &Pool, url: &reqwest::Url) -> Result<(StatusCode, Bytes), Box<dyn Error + Send + Sync>> {
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err("native record source requires direct HTTP without credentials".into());
    }
    let request = Request::get(&url[Position::BeforePath..Position::AfterQuery])
        .header(header::ACCEPT, "*/*")
        .header(header::HOST, &url[Position::BeforeHost..Position::AfterPort])
        .body(Empty::<Bytes>::new())?;
    pool.exchange(url, request, UPSTREAM_IDLE).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, ErrorKind, Read, Write},
        net::TcpListener,
        time::Instant,
    };

    #[ntex::test]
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
        let source = Source::<serde_json::Value>::api(&base, "marketplace");
        assert!(source.get("warm").await.unwrap().is_none());
        assert!(source.get("lost").await.is_err());
        let listener = peer.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    async fn check_timeout_closes_socket(prefix: &'static [u8]) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let authority = listener.local_addr().unwrap();
        let source = Source::<serde_json::Value>::api(&format!("http://{authority}/root/?key=value"), "marketplace");
        let (returned, wait) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let accept_until = std::time::Instant::now() + Duration::from_secs(12);
            let socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock && std::time::Instant::now() < accept_until => {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    Err(err) => panic!("upstream did not accept the GET: {err}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            let mut socket = BufReader::new(socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(socket.read_line(&mut head).unwrap(), 0);
            }
            assert_eq!(head.lines().next().unwrap(), "GET /root/marketplace/records/probe?key=value HTTP/1.1");
            let headers: Vec<_> = head.lines().skip(1).filter(|line| !line.is_empty()).map(str::to_ascii_lowercase).collect();
            assert_eq!(headers.len(), 2, "{headers:?}");
            assert!(headers.contains(&format!("host: {authority}")));
            assert!(headers.contains(&"accept: */*".to_owned()));
            socket.get_mut().write_all(prefix).unwrap();
            wait.recv_timeout(Duration::from_secs(13)).unwrap();
            socket.read(&mut [0])
        });
        let error = source.get("probe").await.unwrap_err();
        let _ = returned.send(());
        // Do not yield to an HTTP driver task after the source future returns.
        let observed = server.join().unwrap();
        assert!(error.is::<tokio::time::error::Elapsed>());
        assert!(matches!(observed, Ok(0)), "upstream socket still open when the deadline returned: {observed:?}");
    }

    #[ntex::test]
    async fn native_timeout_closes_socket_before_headers() {
        check_timeout_closes_socket(b"").await;
    }

    #[ntex::test]
    async fn native_timeout_closes_socket_mid_body() {
        check_timeout_closes_socket(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n{").await;
    }

    #[ntex::test]
    async fn native_not_found_requires_a_complete_upstream_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let source = Source::<serde_json::Value>::api(&format!("http://{}", listener.local_addr().unwrap()), "catalog");
        let server = std::thread::spawn(move || {
            for (id, length) in [("complete", 2), ("truncated", 64)] {
                let deadline = Instant::now() + Duration::from_secs(5);
                let mut socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error) if error.kind() == ErrorKind::WouldBlock => {
                            assert!(Instant::now() < deadline, "no GET arrived");
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("accept failed: {error}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut request = BufReader::new(&mut socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(request.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with(&format!("GET /catalog/records/{id} HTTP/1.1\r\n")));
                write!(socket, "HTTP/1.1 404 Not Found\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{{}}").unwrap();
            }
        });
        let complete = source.get("complete").await;
        let truncated = source.get("truncated").await;
        server.join().unwrap();
        assert!(complete.unwrap().is_none());
        assert!(truncated.is_err(), "truncated upstream 404 must not establish a missing record");
    }

    #[ntex::test]
    async fn native_json_reuses_the_socket_and_reads_each_record() {
        #[derive(serde::Deserialize)]
        struct Record {
            title: String,
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let source = Source::<Record>::api(&format!("http://{}", listener.local_addr().unwrap()), "catalog");
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for connection in 0..2 {
                let (socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                socket.set_write_timeout(Some(Duration::from_secs(10))).unwrap();
                let mut socket = BufReader::new(socket);
                while requests.len() < 2 {
                    let mut request = String::new();
                    if socket.read_line(&mut request).unwrap() == 0 {
                        break;
                    }
                    assert!(request.ends_with("\r\n"));
                    let mut header = String::new();
                    loop {
                        header.clear();
                        assert_ne!(socket.read_line(&mut header).unwrap(), 0);
                        if header == "\r\n" {
                            break;
                        }
                    }
                    let body = format!(r#"{{"title":"Fresh {}"}}"#, requests.len());
                    requests.push((connection, request));
                    write!(
                        socket.get_mut(),
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                }
                if requests.len() == 2 {
                    break;
                }
            }
            requests
        });
        for i in 0..2 {
            assert_eq!(source.get("record_1").await.unwrap().unwrap().title, format!("Fresh {i}"));
        }
        let line = "GET /catalog/records/record_1 HTTP/1.1\r\n";
        assert_eq!(server.join().unwrap(), [(0, line.to_string()), (0, line.to_string())]);
    }
}
