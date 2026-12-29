// Two routes of one app: a relay of every path under a prefix, which says `unchecked_origin` on the side
// that has the word, and an API's staged GET, which no change names.
use corten::{
    http::{header, Body, HeaderMap, HeaderValue, StatusCode},
    prelude::*,
    Relay, RelayRequest,
};

#[cfg(corten_unchecked_origin)]
#[corten::routes]
mod url {
    #[route("/left/{*rest}", any = crate::leave, unchecked_origin)]
    pub struct Left<'a> {
        pub rest: &'a str,
    }
}

#[cfg(not(corten_unchecked_origin))]
#[corten::routes]
mod url {
    #[route("/left/{*rest}", any = crate::leave)]
    pub struct Left<'a> {
        pub rest: &'a str,
    }
}

#[corten::routes(api = Root)]
mod api {
    #[route("/api")]
    pub struct Root;

    #[route("/api/sum", get = crate::sum)]
    pub struct Sum {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

/// No other server is asked: the answer is made here and says the cookie it was given to pass on.
async fn leave(_: Params<url::Left<'_>>, request: RelayRequest) -> corten::Result<Relay> {
    let body = Body::from(request.headers[header::COOKIE].as_bytes().to_vec());
    let mut answered = HeaderMap::new();
    answered.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    Ok(Relay::new(StatusCode::OK, answered, body))
}

/// Takes the body too, so no plan answers it and it runs the stages.
async fn sum(Params(at): Params<api::Sum>, body: String) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + body.len() as i64).to_string()
}

/// Refuses to start unless the allocator PROBE_ALLOCATOR names is the one in use.
fn check_allocator() -> Result<(), Box<dyn std::error::Error>> {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let found = if maps.contains("libjemalloc") { "jemalloc" } else { "glibc" };
    eprintln!("ALLOCATOR {found}");
    match std::env::var("PROBE_ALLOCATOR") {
        Ok(asked) if asked != found => Err(format!("PROBE_ALLOCATOR={asked}, but the allocator is {found}").into()),
        _ => Ok(()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = std::env::args().nth(1).ok_or("usage: probe <port>")?.parse()?;
    check_allocator()?;
    let app = App::new(url::router()).dev(false).api(api::api);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}