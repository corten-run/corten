// The example's short GET, and an API's planned JSON and text reads, on one app shared by the
// per-core workers. Adapted for the JSON size readings: `/api/rows` and `/api/value` answer a
// derived type and a `serde_json::Value` of 50 rows (about 4 KB), and their `-mixed` forms one of
// 10 to 100 rows, a different count each answer a worker serves. The `-mix` forms answer by a fixed
// sequence of the worker's answers, the same in every binary: 50 rows for each worker's first
// eight, so two answers to the kit's checks on a fresh start agree, then 10 to 100 rows.
use corten::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::LazyLock;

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

    #[route("/api/rows", get = crate::rows)]
    pub struct RowsRead;

    #[route("/api/rows-mixed", get = crate::rows_mixed)]
    pub struct RowsMixedRead;

    #[route("/api/value", get = crate::value)]
    pub struct ValueRead;

    #[route("/api/value-mixed", get = crate::value_mixed)]
    pub struct ValueMixedRead;

    #[route("/api/rows-mix", get = crate::rows_mix)]
    pub struct RowsMixRead;

    #[route("/api/value-mix", get = crate::value_mix)]
    pub struct ValueMixRead;
}

#[derive(ToJson)]
struct Row {
    id: usize,
    name: &'static str,
    price: usize,
    tags: [&'static str; 2],
}

#[derive(ToJson)]
struct Rows {
    items: Vec<Row>,
    count: usize,
}

fn make_rows(count: usize) -> Rows {
    let items = (0..count).map(|id| Row { id, name: "A row of the JSON listing", price: 100 + id, tags: ["one", "two"] }).collect();
    Rows { items, count }
}

/// The same rows as a `serde_json::Value`, made once for each count from 10 to 100.
static VALUES: LazyLock<Vec<serde_json::Value>> = LazyLock::new(|| {
    (10..=100)
        .map(|count| {
            let items: Vec<_> = (0..count)
                .map(|id| serde_json::json!({ "id": id, "name": "A row of the JSON listing", "price": 100 + id, "tags": ["one", "two"] }))
                .collect();
            serde_json::json!({ "items": items, "count": count })
        })
        .collect()
});

thread_local! {
    static TURN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 10 to 100, stepping by 37 rows a turn on this worker, so each answer differs from the last.
fn mixed_count() -> usize {
    TURN.with(|turn| {
        let next = (turn.get() + 37) % 91;
        turn.set(next);
        10 + next
    })
}

/// Each worker's answers to a `-mix` route before its sizes start to vary.
const STEADY: usize = 8;

thread_local! {
    static MIX: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The count of this worker's next `-mix` answer: 50 for its first `STEADY` answers, then 10 to
/// 100, stepping by 37 rows an answer, a sequence of the answer's place alone.
fn mix_count() -> usize {
    MIX.with(|served| {
        let n = served.get();
        served.set(n + 1);
        if n < STEADY { 50 } else { 10 + (37 * (n + 1 - STEADY)) % 91 }
    })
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

async fn rows() -> Json<Rows> {
    served();
    Json(make_rows(50))
}

async fn rows_mixed() -> Json<Rows> {
    served();
    Json(make_rows(mixed_count()))
}

async fn value() -> Json<&'static serde_json::Value> {
    served();
    Json(&VALUES[50 - 10])
}

async fn value_mixed() -> Json<&'static serde_json::Value> {
    served();
    Json(&VALUES[mixed_count() - 10])
}

async fn rows_mix() -> Json<Rows> {
    served();
    Json(make_rows(mix_count()))
}

async fn value_mix() -> Json<&'static serde_json::Value> {
    served();
    Json(&VALUES[mix_count() - 10])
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
