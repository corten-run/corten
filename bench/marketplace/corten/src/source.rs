use crate::model::Record;
use std::{collections::HashMap, sync::Arc, time::Duration};

/// How long a connection to the upstream may sit idle in the page and alert pool before a
/// request opens a new one instead. The marketplace fixture (`bench/marketplace/upstream.mjs`,
/// on Node 26) answers with `Keep-Alive: timeout=5` and closes a connection idle for its 5 s keep-alive timeout plus
/// Node's 1 s buffer. A request written to a pooled connection as the fixture closes it fails in
/// the send (reqwest keeps an idle connection for 90 s unless told otherwise), so the pool drops a
/// connection a second before the shortest time the fixture advertises.
pub const UPSTREAM_IDLE: Duration = Duration::from_secs(4);
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub enum Source {
    Fixture(Arc<HashMap<String, Arc<Record>>>),
    Api { client: reqwest::Client, native: crate::source_http::Pool, native_timeout: Duration, base: reqwest::Url },
}
impl Source {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        if std::env::var("MARKETPLACE_SOURCE").as_deref() == Ok("fixture") {
            let path = std::env::var("MARKETPLACE_FIXTURE_PATH").unwrap_or_else(|_| "/fixtures/marketplace.json".into());
            return Ok(Self::Fixture(Arc::new(serde_json::from_slice(&std::fs::read(path)?)?)));
        }
        let base = std::env::var("API_BASE").unwrap_or_else(|_| "http://localhost:8080".into());
        Self::api(&base)
    }

    /// The records of the API at `base`.
    pub fn api(base: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::api_pooled(base, Some(UPSTREAM_IDLE))
    }

    /// [`Source::api`] with `idle` as the pool's idle bound. `None` leaves reqwest's default of 90 s,
    /// the policy before #1893, which a test keeps as the control that fails.
    pub(crate) fn api_pooled(base: &str, idle: Option<Duration>) -> Result<Self, Box<dyn std::error::Error>> {
        let builder = || reqwest::Client::builder().timeout(UPSTREAM_TIMEOUT).redirect(reqwest::redirect::Policy::none());
        let mut client = builder();
        if let Some(idle) = idle {
            client = client.pool_idle_timeout(idle);
        }
        Ok(Self::Api {
            client: client.build()?,
            native: Default::default(),
            native_timeout: UPSTREAM_TIMEOUT,
            base: base.parse()?,
        })
    }
    pub async fn record(&self, id: &str, traceparent: Option<&str>) -> corten::Result<Option<Arc<Record>>> {
        self.fetch(id, traceparent, false).await
    }

    pub async fn native_record(&self, id: &str, traceparent: Option<&str>) -> corten::Result<Option<Arc<Record>>> {
        self.fetch(id, traceparent, true).await
    }

    async fn fetch(&self, id: &str, traceparent: Option<&str>, native_json: bool) -> corten::Result<Option<Arc<Record>>> {
        let (client, native, native_timeout, base) = match self {
            Self::Fixture(records) => return Ok(records.get(id).cloned()),
            Self::Api { client, native, native_timeout, base } => (client, native, native_timeout, base),
        };
        let mut url = base.clone();
        url.path_segments_mut().map_err(|_| corten::Error::new("API_BASE must be hierarchical"))?.pop_if_empty().extend([
            "marketplace",
            "records",
            id,
        ]);
        let parent = crate::trace::parent(traceparent);
        let (status, bytes) = if native_json {
            native.get(&url, parent.as_deref(), *native_timeout, UPSTREAM_IDLE).await?
        } else {
            let mut request = client.get(url);
            if let Some(parent) = parent {
                request = request.header("traceparent", parent);
            }
            let response = request.send().await.map_err(upstream_error)?;
            let status = response.status();
            (status, if status.is_success() { response.bytes().await.map_err(upstream_error)? } else { Default::default() })
        };
        if !status.is_success() {
            if status == reqwest::StatusCode::NOT_FOUND {
                return Ok(None);
            }
            return Err(corten::Error::new(format!("marketplace API returned {status}")));
        }
        let record = corten::json::from_slice(&bytes)?;
        Ok(Some(Arc::new(record)))
    }
}

fn upstream_error(error: reqwest::Error) -> corten::Error {
    let status = if error.is_timeout() {
        corten::http::StatusCode::GATEWAY_TIMEOUT
    } else {
        corten::http::StatusCode::INTERNAL_SERVER_ERROR
    };
    corten::Error::new(error).with_status(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::ErrorKind,
        net::{TcpListener, TcpStream},
        time::Instant,
    };

    fn accept_get(listener: &TcpListener) -> TcpStream {
        let deadline = Instant::now() + Duration::from_secs(5);
        let socket = loop {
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
        socket
    }

    #[tokio::test]
    async fn native_missing_and_failed_exchanges_are_not_retried() {
        use std::io::{BufRead, BufReader, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let source = Source::api(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let upstream = std::thread::spawn(move || {
            for (id, reply) in [
                ("complete", &b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"[..]),
                ("truncated", &b"HTTP/1.1 404 Not Found\r\nContent-Length: 64\r\nConnection: close\r\n\r\n{}"[..]),
                (
                    "redirect",
                    &b"HTTP/1.1 302 Found\r\nLocation: /not-followed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"[..],
                ),
                ("disconnect", &b""[..]),
            ] {
                let mut socket = accept_get(&listener);
                socket.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
                let mut request = BufReader::new(&mut socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(request.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with(&format!("GET /marketplace/records/{id} HTTP/1.1\r\n")));
                socket.write_all(reply).unwrap();
            }
            listener
        });
        let complete = source.native_record("complete", None).await;
        let truncated = source.native_record("truncated", None).await;
        let redirected = source.native_record("redirect", None).await;
        let disconnected = source.native_record("disconnect", None).await;
        let listener = upstream.join().unwrap();
        assert!(complete.unwrap().is_none());
        assert!(truncated.is_err(), "truncated upstream 404 must not establish a missing record");
        assert!(redirected.is_err());
        assert!(disconnected.is_err());
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    }

    #[tokio::test]
    async fn a_reused_connection_lost_after_the_get_is_not_replayed() {
        use std::io::{BufRead, BufReader, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let source = Source::api(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let upstream = std::thread::spawn(move || {
            let mut socket = accept_get(&listener);
            socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            for id in ["warm", "lost"] {
                let mut reader = BufReader::new(&mut socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with(&format!("GET /marketplace/records/{id} HTTP/1.1\r\n")));
                if id == "warm" {
                    socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").unwrap();
                }
            }
            // The peer received the second GET but closes before responding.
            listener
        });
        assert!(source.native_record("warm", None).await.unwrap().is_none());
        assert!(source.native_record("lost", None).await.is_err());
        assert_eq!(upstream.join().unwrap().accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    }

    #[tokio::test]
    async fn native_timeout_closes_upstream_before_returning() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            sync::mpsc,
            time::Duration,
        };
        let mut closed_without_executor = Vec::new();
        for partial in [None, Some(&b"HTTP/1.1 404 Not Found\r\nContent-Length: 64\r\n\r\n{}"[..])] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let (send, closed) = mpsc::sync_channel(1);
            let peer = std::thread::spawn(move || {
                let mut socket = accept_get(&listener);
                socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                // A complete 404 leaves this very connection available for the stalled read.
                let mut warm = BufReader::new(&mut socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(warm.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with("GET /marketplace/records/warm HTTP/1.1\r\n"));
                socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\n{}").unwrap();
                let mut req = BufReader::new(&mut socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(req.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with("GET /marketplace/records/item_1 HTTP/1.1\r\n"));
                let headers: Vec<_> = head.lines().skip(1).filter(|line| !line.is_empty()).map(str::to_ascii_lowercase).collect();
                assert_eq!(headers.len(), 2, "{headers:?}");
                assert!(headers.contains(&format!("host: {addr}")));
                assert!(headers.contains(&"accept: */*".to_owned()));
                if let Some(partial) = partial {
                    socket.write_all(partial).unwrap();
                }
                assert_eq!(socket.read(&mut [0]).unwrap(), 0, "expected the local client to close eventually");
                send.send(()).unwrap();
            });
            let client = reqwest::Client::new();
            let source = Source::Api {
                client,
                native: Default::default(),
                native_timeout: Duration::from_millis(200),
                base: format!("http://{addr}").parse().unwrap(),
            };
            assert!(source.native_record("warm", None).await.unwrap().is_none());
            let error = source.native_record("item_1", None).await.unwrap_err();
            assert_eq!(error.status_code(), corten::http::StatusCode::GATEWAY_TIMEOUT);
            // Do not poll Tokio (or its HTTP driver) again while the peer observes the close.
            closed_without_executor.push(closed.recv_timeout(Duration::from_millis(300)).is_ok());
            tokio::task::spawn_blocking(move || peer.join().unwrap()).await.unwrap();
        }
        assert_eq!(
            closed_without_executor,
            [true, true],
            "the timeout must not leave an upstream socket for Tokio to close later (waiting for headers, reading partial body)"
        );
    }

    #[tokio::test]
    async fn whole_read_timeouts_are_gateway_timeouts_and_close_the_source() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            time::Duration,
        };
        for body in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let thread = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    head.push(byte[0]);
                }
                if body {
                    socket
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 10000\r\n\r\n{\"id\":")
                        .unwrap();
                }
                let mut byte = [0];
                assert_eq!(socket.read(&mut byte).unwrap(), 0, "timed-out upstream was not closed");
            });
            let client = reqwest::Client::builder().timeout(Duration::from_millis(200)).build().unwrap();
            let source = Source::Api {
                client,
                native: Default::default(),
                native_timeout: UPSTREAM_TIMEOUT,
                base: format!("http://{addr}").parse().unwrap(),
            };
            let error = source.record("item_1", None).await.unwrap_err();
            assert_eq!(error.status_code(), corten::http::StatusCode::GATEWAY_TIMEOUT);
            tokio::task::spawn_blocking(move || thread.join().unwrap()).await.unwrap();
        }
    }

    #[tokio::test]
    async fn http_records_are_fetched_once_and_parsed_on_each_request() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let thread = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for (index, parent) in [
                Some("00-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-bbbbbbbbbbbbbbbb-00"),
                Some("00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-aaaaaaaaaaaaaaaa-00"),
                None,
                None,
                None,
            ]
            .into_iter()
            .enumerate()
            {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap();
                let actual = head.lines().find_map(|line| line.strip_prefix("traceparent: "));
                assert_eq!(actual, parent);
                paths.push(head.lines().next().unwrap().to_string());
                let mut record: Record = serde_json::from_str(include_str!("../tests/marketplace.json")).unwrap();
                record.title = format!("Fresh {index}");
                let (status, body) = match index {
                    0 | 1 => ("200 OK", serde_json::to_string_pretty(&record).unwrap()),
                    2 => ("404 Not Found", "{}".into()),
                    3 => ("503 Service Unavailable", "{}".into()),
                    _ => ("200 OK", "{\"title\":\"incomplete\"}".into()),
                };
                write!(socket, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            paths
        });
        let source = Source::api(&format!("http://{addr}/root/")).unwrap();
        // The first future is not polled until another request's distinct context completes.
        let delayed = source.record("id /?", Some("00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-aaaaaaaaaaaaaaaa-00"));
        let current = source.record("id /?", Some("00-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-bbbbbbbbbbbbbbbb-00"));
        assert_eq!(current.await.unwrap().unwrap().title, "Fresh 0");
        assert_eq!(delayed.await.unwrap().unwrap().title, "Fresh 1");
        assert!(source.record("missing", None).await.unwrap().is_none());
        assert!(source.record("failure", None).await.is_err());
        assert!(source.record("bad-json", None).await.is_err());
        let paths = thread.join().unwrap();
        assert_eq!(paths.len(), 5);
        assert_eq!(paths[0], "GET /root/marketplace/records/id%20%2F%3F HTTP/1.1");
        assert_eq!(paths[0], paths[1]);
    }
}
