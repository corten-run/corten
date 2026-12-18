// The arena's async request, a 10 ms wait and a short answer, on one app shared by two per-core
// workers: the multiworker probe with its GET replaced by the wait. The side with corten::time
// waits with it, the side without with tokio::time (build.rs), as an app on each would.
use corten::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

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

const WAIT: Duration = Duration::from_millis(10);

#[corten::routes]
mod url {
    #[route("/delay", get = crate::delay, unstaged)]
    pub struct Delay;

    #[route("/workers", get = crate::workers, unstaged)]
    pub struct Workers;
}

#[cfg(corten_time)]
async fn wait() {
    corten::time::sleep(WAIT).await;
}

#[cfg(not(corten_time))]
async fn wait() {
    tokio::time::sleep(WAIT).await;
}

async fn delay() -> &'static str {
    wait().await;
    served();
    "ok"
}

async fn workers() -> String {
    format!("{} {}", SERVED[0].0.load(Relaxed), SERVED[1].0.load(Relaxed))
}

/// Refuses to start unless the allocator PROBE_ALLOCATOR names is the one in use.
fn check_allocator() -> Result<(), Box<dyn std::error::Error>> {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let found = if maps.contains("libjemalloc") { "jemalloc" } else { "glibc" };
    eprintln!("ALLOCATOR {found}");
    eprintln!("WAIT {}", if cfg!(corten_time) { "corten::time" } else { "tokio::time" });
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
    let app = App::new(url::router()).dev(false).per_core();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
