// The probe of the cpu-headers placement plan: one app on one worker with an API whose JSON read
// and JSON write a plan answers, as Request Cost's `json-read` configuration has them, a short
// text through the app's stages, and a route that says `unstaged`.
//
// Usage: <bin> <port>
//   GET  /api/read/{id}   the id as JSON, a read the API's plan answers
//   POST /api/sum/{id}    the id plus the JSON number in the body, a write the API's plan answers
//   GET  /text            a short text through the app's stages, no plan
//   GET  /unstaged        a route that says `unstaged`, a short str out
// PROBE_ALLOCATOR=jemalloc (or glibc) makes the probe refuse to start unless /proc/self/maps shows
// that allocator.
use corten::prelude::*;

#[corten::routes]
mod url {
    #[route("/text", get = crate::text)]
    pub struct Text;

    #[route("/unstaged", get = crate::unstaged, unstaged)]
    pub struct Unstaged;
}

#[corten::routes(api = Root)]
mod api {
    #[route("/api")]
    pub struct Root;

    #[route("/api/read/{id}", get = crate::read)]
    pub struct Read {
        pub id: u32,
    }

    #[route("/api/sum/{id}", post = crate::sum)]
    pub struct Sum {
        pub id: u32,
    }
}

async fn read(Params(at): Params<api::Read>) -> Json<u32> {
    Json(at.id)
}

/// The id plus the number in the JSON body.
async fn sum(Params(at): Params<api::Sum>, Json(n): Json<u32>) -> Json<u32> {
    Json(at.id + n)
}

async fn text() -> &'static str {
    "ok"
}

async fn unstaged() -> &'static str {
    "ok"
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
    let port: u16 = std::env::args().nth(1).ok_or("usage: <port>")?.parse()?;
    check_allocator()?;
    let app = App::new(url::router()).dev(false).api(api::api);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!("READY on {port}");
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
