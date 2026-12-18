// The example's short GET, and an API's planned JSON and text reads, on one app shared by the
// per-core workers. The cpu-boxes addendum adds two API routes the plan answers: a planned write
// (`POST /api/sum/{id}`, a `Json<u32>` body and the id, as Request Cost's `json-write`) and a
// planned JSON read long enough to encode (`GET /api/list`, 400 numbers, 1,491 bytes).
use corten::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

// One writer per cache-line-separated slot. No shared increment or lock on the
// measured path. The driver reads both slots only before and after load.
#[repr(align(128))]
struct Served(AtomicU64);

static SERVED: [Served; 2] = [const { Served(AtomicU64::new(0)) }; 2];

thread_local! {
    static MINE: &'static AtomicU64 = match std::thread::current().name() {
        Some("corten-core-0") => &SERVED[0].0,
        Some("corten-core-1") => &SERVED[1].0,
        _ => panic!("expected a per-core worker"),
    };
}

fn served() {
    MINE.with(|count| count.store(count.load(Relaxed) + 1, Relaxed));
}

#[corten::routes]
mod url {
    #[route("/unstaged", get = crate::unstaged, unstaged)]
    pub struct Unstaged;

    #[route("/workers", get = crate::workers, unstaged)]
    pub struct Workers;
}

// Through the stages, each a read the API's plan answers: no middleware, the API's JSON
// failures and the default policy.
#[corten::routes(api = Root)]
mod api {
    #[route("/api")]
    pub struct Root;

    #[route("/api/json", get = crate::json)]
    pub struct JsonRead;

    #[route("/api/text", get = crate::text)]
    pub struct TextRead;

    #[route("/api/sum/{id}", post = crate::sum)]
    pub struct Sum {
        pub id: u32,
    }

    #[route("/api/list", get = crate::list)]
    pub struct ListRead;
}

async fn unstaged() -> &'static str {
    served();
    "ok"
}

async fn json() -> Json<u32> {
    served();
    Json(42)
}

async fn text() -> String {
    served();
    "ok".to_owned()
}

/// The id plus the number in the JSON body.
async fn sum(Params(at): Params<api::Sum>, Json(n): Json<u32>) -> Json<u32> {
    served();
    Json(at.id + n)
}

/// 0 to 399 as a JSON array: 1,491 bytes, past the 1,024 from which a planned answer is encoded
/// for a request that accepts a coding.
async fn list() -> Json<Vec<u32>> {
    served();
    Json((0..400).collect())
}

async fn workers() -> String {
    format!("{} {}", SERVED[0].0.load(Relaxed), SERVED[1].0.load(Relaxed))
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

/// `probe <port> [workers]`: the server CPUs it expects, and so its per-core workers, two unless
/// given (one for a plan read on one server CPU).
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().ok_or("usage: probe <port> [workers]")?.parse()?;
    let workers: usize = args.next().map_or(Ok(2), |n| n.parse())?;
    check_allocator()?;
    if !(1..=2).contains(&workers) || std::thread::available_parallelism()?.get() != workers {
        return Err(format!("multiworker unavailable: expected {workers} server CPUs").into());
    }
    let app = App::new(url::router()).dev(false).api(api::api).per_core();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
