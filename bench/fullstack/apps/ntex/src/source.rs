use serde::de::DeserializeOwned;
use std::{collections::HashMap, sync::Arc, time::Duration};

pub enum Source<T> {
    Fixture(HashMap<String, Arc<T>>),
    Api(reqwest::Client, reqwest::Url, &'static str),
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
        // Reqwest's retry policy does not control Hyper's retry on canceled pooled requests.
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(0)
            .retry(reqwest::retry::never())
            .build()
            .expect("HTTP client");
        Self::Api(client, base.parse().expect("upstream URL"), name)
    }

    pub async fn get(&self, id: &str) -> Result<Option<Arc<T>>, Box<dyn std::error::Error>> {
        match self {
            Self::Fixture(records) => Ok(records.get(id).cloned()),
            Self::Api(client, base, name) => {
                let mut url = base.clone();
                url.path_segments_mut().expect("hierarchical upstream URL").pop_if_empty().extend([*name, "records", id]);
                let reply = client.get(url).send().await?;
                if reply.status() == reqwest::StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !reply.status().is_success() {
                    return Err(format!("upstream returned {}", reply.status()).into());
                }
                Ok(Some(Arc::new(reply.json::<T>().await?)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    #[ntex::test]
    async fn native_json_does_not_reuse_upstream_connections() {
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
        assert_eq!(server.join().unwrap(), [(0, line.to_string()), (1, line.to_string())]);
    }
}
