// The probe of the page-repeat plans, built against the base's and the head's trees (build.sh puts
// each at ../work). It names nothing the change adds, so both build it.
//
// Usage: <bin> <port> pages
//   GET /same     an HTML document of about 11 KB, the same for every request; a 304 with If-None-Match
//   GET /twice    the same document with a number in it, each number sent twice and never again
//   GET /short    a short text, on the same stages
// The documents are the app's own bytes, not `req.page`'s: a page carries a key made from the
// executable, which differs in every link, and once compressed the kit cannot mask it. The answers
// meet the same tag stage and the same compression a page does.
// PROBE_ALLOCATOR=jemalloc (or glibc) makes the probe refuse to start unless /proc/self/maps shows
// that allocator.
use std::fmt::Write;
use std::sync::atomic::{AtomicU32, Ordering};

use corten::prelude::*;
use corten::Media;

#[corten::routes]
mod url {
    #[route("/same", get = crate::same)]
    pub struct Same;

    #[route("/twice", get = crate::twice)]
    pub struct Twice;

    #[route("/short", get = crate::short)]
    pub struct Short;
}

fn document(number: u32) -> Media {
    let mut html = String::with_capacity(16 * 1024);
    let _ = write!(html, "<!DOCTYPE html><html lang=\"en\"><head><title>Items</title></head><body><h1>Items {number}</h1><table>");
    for n in 0..120u32 {
        let _ = write!(
            html,
            "<tr><td>{n}</td><td>A row of the page, about as long as a row of a listing is</td><td>{}</td></tr>",
            n * 7
        );
    }
    html.push_str("</table></body></html>");
    Media::new("text/html; charset=utf-8", html)
}

async fn same() -> Media {
    document(1_000_000)
}

/// The server runs on one thread, so two requests in a row get one number.
async fn twice() -> Media {
    static SENT: AtomicU32 = AtomicU32::new(0);
    document(1_000_000 + SENT.fetch_add(1, Ordering::Relaxed) / 2)
}

async fn short() -> &'static str {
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
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: <port> pages";
    let port: u16 = args.get(1).ok_or(usage)?.parse()?;
    if args.get(2).map(String::as_str) != Some("pages") {
        return Err(usage.into());
    }
    check_allocator()?;
    let app = App::new(url::router()).dev(false);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!("READY pages on {port}");
    corten::serve_on(vec![listener], app).await?;
    Ok(())
}
