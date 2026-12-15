// The multiworker example's short GET on one app shared by both workers, read with a new
// connection for each request (the plan sends `Connection: close`). build.rs picks the accept
// mode: per_core_sockets where the side's Corten has it, otherwise per_core's shared queue.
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

#[corten::routes]
mod url {
    #[route("/unstaged", get = crate::unstaged, unstaged)]
    pub struct Unstaged;

    #[route("/workers", get = crate::workers, unstaged)]
    pub struct Workers;
}

async fn unstaged() -> &'static str {
    MINE.with(|count| count.store(count.load(Relaxed) + 1, Relaxed));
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
    match std::env::var("PROBE_ALLOCATOR") {
        Ok(asked) if asked != found => Err(format!("PROBE_ALLOCATOR={asked}, but the allocator is {found}").into()),
        _ => Ok(()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = std::env::args().nth(1).ok_or("usage: probe <port>")?.parse()?;
    check_allocator()?;
    if std::thread::available_parallelism()?.get() != 2 {
        return Err("multiworker unavailable: expected two server CPUs".into());
    }
    #[cfg(per_core_sockets)]
    let app = App::new(url::router()).dev(false).per_core_sockets(true);
    #[cfg(not(per_core_sockets))]
    let app = App::new(url::router()).dev(false).per_core();
    eprintln!("ACCEPT {}", if cfg!(per_core_sockets) { "per_core_sockets" } else { "per_core" });
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
