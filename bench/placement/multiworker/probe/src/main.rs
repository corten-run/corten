// The example's short GET, an API's planned JSON and text reads, and a live stream of one
// item, on one app shared by the per-core workers.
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

    #[route("/live", get = crate::live)]
    pub struct Live;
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

// A live stream of one fragment, which then ends: what a request does as it makes a stream
// (it asks for the server that accepted it), without holding the connection.
async fn live(since: corten::LiveSince) -> corten::LiveResponse {
    served();
    let (sender, one) = tokio::sync::watch::channel(1u64);
    drop(sender);
    corten::live_watch(one, since, |n| *n, |_| r#"<p id="n">1</p>"#.to_owned())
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

/// `probe <port> [workers] [router]`: the server CPUs it expects, and so its per-core workers,
/// two unless given (one for a plan read on one server CPU). With `router`, the app's router is
/// served alone on a `Server`, which has a stop of its own, where the app is served by
/// `serve_on`, whose stop is the process's drain: a stream made under such a server asks for
/// its server as it is made, and under `serve_on` none does.
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().ok_or("usage: probe <port> [workers] [router]")?.parse()?;
    let workers: usize = args.next().map_or(Ok(2), |n| n.parse())?;
    let router = match args.next().as_deref() {
        None => false,
        Some("router") => true,
        Some(other) => return Err(format!("usage: probe <port> [workers] [router], not {other}").into()),
    };
    check_allocator()?;
    if !(1..=2).contains(&workers) || std::thread::available_parallelism()?.get() != workers {
        return Err(format!("multiworker unavailable: expected {workers} server CPUs").into());
    }
    let app = App::new(url::router()).dev(false).api(api::api).per_core();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    if router {
        let server = corten::Server::default().per_core();
        server.serve_on(vec![listener], app.router(), corten::shutdown_signal()).await?;
    } else {
        corten::serve_on(vec![listener], app).await?;
    }
    Ok(())
}
