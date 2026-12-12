#[path = "native_pool.rs"]
mod native_pool;
use http_body_util::Empty;
use hyper::{Request, StatusCode, body::Bytes};
pub use native_pool::Pool;
use std::time::Duration;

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
    ) -> Result<(StatusCode, Bytes), Box<dyn std::error::Error + Send + Sync>> {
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
        let request = request.body(Empty::new())?;
        self.exchange(url, request, max_idle).await
    }
}
