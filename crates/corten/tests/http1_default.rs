//! The public server's default, with Corten built as an app dependency rather than for its unit tests.

use corten::App;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

#[corten::routes]
mod url {
    #[route("/", get = trailed, unstaged)]
    pub struct Root;
}

async fn trailed() -> ([(&'static str, &'static str); 2], &'static str) {
    ([("transfer-encoding", "chunked"), ("trailer", "x-test")], "ok")
}

#[tokio::test]
async fn the_public_server_defaults_to_cortens_connection_and_can_use_hyper() {
    for (app, trailer) in [(App::new(url::router()), false), (App::new(url::router()).own_http1(false), true)] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(corten::serve_on(vec![listener], app));
        let answer = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
            let mut answer = String::new();
            client.read_to_string(&mut answer).await.unwrap();
            answer
        })
        .await;
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        let answer = answer.expect("the server did not answer and close");
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200 "), "{answer:?}");
        assert_eq!(body, "2\r\nok\r\n0\r\n\r\n");
        // Hyper announces the trailer; Corten's connection drops the header.
        assert_eq!(head.lines().any(|line| line.eq_ignore_ascii_case("trailer: x-test")), trailer, "{answer:?}");
    }
}
