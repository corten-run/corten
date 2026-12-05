use http_body_util::{BodyExt, Empty};
use hyper::{Request, StatusCode, body::Bytes, client::conn::http1, header};
use hyper_util::rt::TokioIo;
use std::time::Duration;
use tokio::net::TcpStream;

pub async fn get(url: &reqwest::Url, traceparent: Option<&str>, deadline: Duration) -> corten::Result<(StatusCode, Bytes)> {
    match tokio::time::timeout(deadline, exchange(url, traceparent)).await {
        Ok(response) => response.map_err(corten::Error::new),
        Err(error) => Err(corten::Error::new(error).with_status(StatusCode::GATEWAY_TIMEOUT)),
    }
}

async fn exchange(
    url: &reqwest::Url,
    traceparent: Option<&str>,
) -> Result<(StatusCode, Bytes), Box<dyn std::error::Error + Send + Sync>> {
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err("native record source requires direct HTTP without credentials".into());
    }
    let host = url.host_str().ok_or("native record source requires a host")?;
    let authority = url.port().map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
    let path = url.query().map_or_else(|| url.path().to_owned(), |query| format!("{}?{query}", url.path()));
    let mut request =
        Request::get(path).header(header::HOST, authority).header(header::ACCEPT, "*/*").header(header::CONNECTION, "close");
    if let Some(parent) = traceparent {
        request = request.header("traceparent", parent);
    }
    let request = request.body(Empty::<Bytes>::new())?;
    let socket = TcpStream::connect((host.trim_matches(['[', ']']), url.port().unwrap_or(80))).await?;
    socket.set_nodelay(true)?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(socket)).await?;
    let read = async {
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
    };
    tokio::pin!(read, connection);
    // Drive the connection here, not in a spawned task. Either return or deadline drops its socket.
    tokio::select! {
        response = &mut read => response,
        result = &mut connection => { result?; read.await }
    }
}
