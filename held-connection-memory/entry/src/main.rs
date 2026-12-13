//! The HttpArena entry for Corten (https://www.http-arena.com).
//!
//! Requests use Corten's typed routes, `Json` responses and per-request compression.
//! All routes keep Corten's default stages. The entry uses Tokio for waits and to bind
//! the separate TLS listeners, and rustls for TLS.
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use corten::answer::{Answer, AnyAnswer, AnyInputs, Format, NotAFeed};
use corten::http::{Bytes, HeaderMap, IntoResponse, Response, header};
use corten::prelude::*;
use corten::{Media, ToJson};
use serde::Deserialize;

/// One item of /data/dataset.json.
#[derive(Deserialize)]
struct DatasetItem {
    id: i64,
    name: String,
    category: String,
    price: i64,
    quantity: i64,
    active: bool,
    tags: Vec<String>,
    rating: Rating,
}

#[derive(Deserialize, ToJson, Clone, Copy)]
struct Rating {
    score: i64,
    count: i64,
}

/// One item of the /json response: the dataset item and its total.
#[derive(ToJson)]
struct Item<'a> {
    id: i64,
    name: &'a str,
    category: &'a str,
    price: i64,
    quantity: i64,
    active: bool,
    tags: &'a [String],
    rating: Rating,
    total: i64,
}

#[derive(ToJson)]
struct Items<'a> {
    items: Vec<Item<'a>>,
    count: usize,
}

/// The dataset HttpArena mounts, read once.
static DATASET: LazyLock<Vec<DatasetItem>> = LazyLock::new(|| {
    let data = std::fs::read_to_string("/data/dataset.json").unwrap_or_default();
    serde_json::from_str(&data).unwrap_or_default()
});

#[corten::routes(api = Root)]
mod url {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", get = baseline_get, post = baseline)]
    pub struct Baseline {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/pipeline", get = pipeline)]
    pub struct Pipeline;

    #[route("/delay/{ms}", get = delay)]
    pub struct Delay {
        pub ms: u64,
    }

    #[route("/json/{count}", get = json)]
    pub struct JsonItems {
        pub count: usize,
        pub m: Option<i64>,
    }

    #[route("/echo", post = echo)]
    pub struct Echo;

    #[route("/spec", get = spec, post = echo, options = spec_options)]
    pub struct Spec;

    #[route("/spec/headers", get = spec_headers, post = spec_headers)]
    pub struct SpecHeaders;

    #[route("/allocs", get = allocs)]
    pub struct Allocs;
}

/// Measurement only: allocation calls (alloc, alloc_zeroed, realloc) and bytes asked for, counted
/// per thread slot so the count adds no shared cache line to the request path.
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

    #[repr(align(128))]
    pub struct Slot { pub calls: AtomicU64, pub bytes: AtomicU64 }
    pub static SLOTS: [Slot; 128] = [const { Slot { calls: AtomicU64::new(0), bytes: AtomicU64::new(0) } }; 128];
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    thread_local! { static MINE: Cell<usize> = const { Cell::new(usize::MAX) }; }

    fn count(bytes: usize) {
        let i = MINE.try_with(|m| {
            if m.get() == usize::MAX { m.set(NEXT.fetch_add(1, Relaxed) % 128); }
            m.get()
        }).unwrap_or(127);
        SLOTS[i].calls.fetch_add(1, Relaxed);
        SLOTS[i].bytes.fetch_add(bytes as u64, Relaxed);
    }

    pub struct Counting;
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { count(l.size()); unsafe { System.alloc(l) } }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { count(l.size()); unsafe { System.alloc_zeroed(l) } }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { count(n); unsafe { System.realloc(p, l, n) } }
    }

    pub fn totals() -> (u64, u64) {
        SLOTS.iter().fold((0, 0), |(c, b), s| (c + s.calls.load(Relaxed), b + s.bytes.load(Relaxed)))
    }
}

#[global_allocator]
static COUNTING: counting::Counting = counting::Counting;

async fn allocs() -> String {
    let (calls, bytes) = counting::totals();
    format!("{calls} {bytes}")
}

/// baseline, limited-conn and the latency tests, GET: the sum of the query values. A GET sends
/// no body, so this handler takes none and skips reading one.
async fn baseline_get(Params(at): Params<url::Baseline>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

/// The same tests, POST: the sum of the query values plus the number in the body.
async fn baseline(Params(at): Params<url::Baseline>, body: String) -> String {
    let number = body.trim().parse::<i64>().unwrap_or(0);
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + number).to_string()
}

async fn pipeline() -> &'static str {
    "ok"
}

/// async: wait as long as the path says without holding a thread.
async fn delay(Params(at): Params<url::Delay>) -> String {
    if at.ms > 0 {
        tokio::time::sleep(Duration::from_millis(at.ms)).await;
    }
    at.ms.to_string()
}

/// json-comp and json-tls: the first `count` items of the dataset, each with its total.
async fn json(Params(at): Params<url::JsonItems>) -> Json<Items<'static>> {
    let count = at.count.min(DATASET.len());
    let m = at.m.unwrap_or(1);
    let items = DATASET[..count]
        .iter()
        .map(|item| Item {
            id: item.id,
            name: &item.name,
            category: &item.category,
            price: item.price,
            quantity: item.quantity,
            active: item.active,
            tags: &item.tags,
            rating: item.rating,
            total: item.price * item.quantity * m,
        })
        .collect();
    Json(Items { items, count })
}

/// 8gbit and protocol compliance: the body back as it came.
async fn echo(body: Bytes) -> Media {
    Media::new("application/octet-stream", body)
}

async fn spec() -> &'static str {
    "spec ok"
}

struct SpecOptions;

impl IntoResponse for SpecOptions {
    fn into_response(self) -> Response {
        [(header::ALLOW, "GET, HEAD, POST, OPTIONS")].into_response()
    }
}

impl Answer for SpecOptions {
    const FORMAT: Format = Format::Html;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

async fn spec_options(_: Bytes) -> SpecOptions {
    SpecOptions
}

async fn spec_headers(headers: HeaderMap, _: Bytes) -> Media {
    let mut body = Vec::new();
    for (name, value) in &headers {
        body.extend_from_slice(name.as_str().as_bytes());
        body.extend_from_slice(b": ");
        body.extend_from_slice(value.as_bytes());
        body.push(b'\n');
    }
    Media::new("text/plain", body)
}

fn app() -> App {
    App::new(Routes::new()).api(url::api).per_core()
}

fn certs_dir() -> String {
    std::env::var("CERTS").unwrap_or_else(|_| "/certs".into())
}

/// The certificate HttpArena mounts for the profiles over TLS, when it is there.
fn tls() -> Option<tokio_rustls::TlsAcceptor> {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
    let certs = CertificateDer::pem_file_iter(&format!("{}/server.crt", certs_dir())).ok()?.collect::<Result<Vec<_>, _>>().ok()?;
    let key = PrivateKeyDer::from_pem_file(&format!("{}/server.key", certs_dir())).ok()?;
    let mut config = rustls::ServerConfig::builder().with_no_client_auth().with_single_cert(certs, key).ok()?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Some(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

/// Reproduce `corten::listeners(8081)` without reading `PORT`: the profiling copy is given
/// `PORT` for HTTP, and reusing it for TLS would bind the same port twice.
async fn tls_listeners() -> io::Result<Vec<tokio::net::TcpListener>> {
    const PORT: u16 = 8081;
    fn listen(addr: SocketAddr) -> io::Result<tokio::net::TcpListener> {
        let socket = if addr.is_ipv4() { tokio::net::TcpSocket::new_v4()? } else { tokio::net::TcpSocket::new_v6()? };
        #[cfg(unix)]
        socket.set_reuseaddr(true)?;
        socket.bind(addr)?;
        socket.listen(511)
    }

    if let Ok(host) = std::env::var("HOST") {
        let mut last = io::Error::new(io::ErrorKind::InvalidInput, format!("HOST {host} resolves to no address"));
        for addr in tokio::net::lookup_host((host.as_str(), PORT)).await? {
            match listen(addr) {
                Ok(listener) => return Ok(vec![listener]),
                Err(error) => last = error,
            }
        }
        return Err(last);
    }

    let mut listeners = vec![listen(SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?];
    match listen(SocketAddr::from((Ipv6Addr::LOCALHOST, PORT))) {
        Ok(listener) => listeners.push(listener),
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => return Err(error),
        Err(_) => {} // IPv4 is enough on systems without IPv6.
    }
    Ok(listeners)
}

/// HTTP uses PORT (8080 by default); the same app serves TLS on 8081.
#[tokio::main]
async fn main() -> io::Result<()> {
    LazyLock::force(&DATASET);
    eprintln!(
        "sizes: ServerConnection {} TlsStream<TcpStream> {} TcpStream {}",
        std::mem::size_of::<rustls::ServerConnection>(),
        std::mem::size_of::<tokio_rustls::server::TlsStream<tokio::net::TcpStream>>(),
        std::mem::size_of::<tokio::net::TcpStream>()
    );
    let plain = corten::serve_on(corten::listeners(8080).await?, app());
    let Some(acceptor) = tls() else {
        return plain.await;
    };
    let secure = corten::serve_wrapped(tls_listeners().await?, move |tcp| acceptor.accept(tcp), app());
    tokio::try_join!(plain, secure).map(|_| ())
}
