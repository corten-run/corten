// The example's short GET on one app shared by both workers.
use corten::prelude::*;

#[corten::routes]
mod url {
    #[route("/unstaged", get = crate::unstaged, unstaged)]
    pub struct Unstaged;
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
    let port: u16 = std::env::args().nth(1).ok_or("usage: probe <port>")?.parse()?;
    check_allocator()?;
    if std::thread::available_parallelism()?.get() != 2 {
        return Err("multiworker unavailable: expected two server CPUs".into());
    }
    let app = App::new(url::router()).dev(false).per_core();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
