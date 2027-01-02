//! PROTOTYPE: small answers, timer waits and wakes, for the event-loop experiment.
use std::cell::OnceCell;
use std::sync::OnceLock;
use std::time::Duration;

use corten::prelude::*;
use corten::ToJson;
use tokio::sync::{mpsc, oneshot};

#[corten::routes(api = Root)]
mod url {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", get = baseline_get, post = baseline)]
    pub struct Baseline {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/delay/{ms}", get = delay)]
    pub struct Delay {
        pub ms: u64,
    }

    #[route("/cdelay/{ms}", get = cdelay)]
    pub struct CortenDelay {
        pub ms: u64,
    }

    #[route("/spin/{us}", get = spin)]
    pub struct Spin {
        pub us: u64,
    }

    #[route("/sleep0", get = sleep0)]
    pub struct Sleep0;

    #[route("/mpsc", get = near)]
    pub struct Near;

    #[route("/remote", get = remote)]
    pub struct Remote;

    #[route("/json/{count}", get = json)]
    pub struct JsonItems {
        pub count: u32,
    }
}

async fn baseline_get(Params(at): Params<url::Baseline>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

async fn baseline(Params(at): Params<url::Baseline>, body: String) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + body.trim().parse::<i64>().unwrap_or(0)).to_string()
}

async fn delay(Params(at): Params<url::Delay>) -> String {
    tokio::time::sleep(Duration::from_millis(at.ms)).await;
    at.ms.to_string()
}

async fn cdelay(Params(at): Params<url::CortenDelay>) -> String {
    corten::time::sleep(Duration::from_millis(at.ms)).await;
    at.ms.to_string()
}

/// A handler that computes for as long as asked.
async fn spin(Params(at): Params<url::Spin>) -> String {
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_micros(at.us) {
        std::hint::spin_loop();
    }
    at.us.to_string()
}

async fn sleep0() -> &'static str {
    tokio::time::sleep(Duration::ZERO).await;
    "ok"
}

type Ask = oneshot::Sender<u32>;

async fn answer(mut asked: mpsc::Receiver<Ask>) {
    while let Some(ask) = asked.recv().await {
        let _ = ask.send(42);
    }
}

async fn ask(task: mpsc::Sender<Ask>) -> String {
    let (ask, answered) = oneshot::channel();
    let _ = task.send(ask).await;
    answered.await.unwrap_or(0).to_string()
}

/// A round trip to a task on the same worker.
async fn near() -> String {
    thread_local!(static TASK: OnceCell<mpsc::Sender<Ask>> = const { OnceCell::new() });
    let task = TASK.with(|task| {
        task.get_or_init(|| {
            let (send, asked) = mpsc::channel(1024);
            tokio::spawn(answer(asked));
            send
        })
        .clone()
    });
    ask(task).await
}

static FAR: OnceLock<Vec<mpsc::Sender<Ask>>> = OnceLock::new();

/// A round trip to a task on the runtime that called `serve`, as a client kept there is used.
async fn remote() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let tasks = FAR.get().expect("set in main");
    ask(tasks[NEXT.fetch_add(1, Ordering::Relaxed) % tasks.len()].clone()).await
}

#[derive(ToJson)]
struct Item {
    id: u32,
    name: &'static str,
    price: u32,
    active: bool,
    tags: [&'static str; 3],
}

#[derive(ToJson)]
struct Items {
    items: Vec<Item>,
    count: u32,
}

async fn json(Params(at): Params<url::JsonItems>) -> Json<Items> {
    let item = |id| Item { id, name: "Alpha Widget", price: id * 7, active: id % 2 == 0, tags: ["fast", "new", "sale"] };
    let count = at.count.min(50);
    Json(Items { items: (0..count).map(item).collect(), count })
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let tasks = (0..tokio::runtime::Handle::current().metrics().num_workers()).map(|_| {
        let (send, asked) = mpsc::channel(1024);
        tokio::spawn(answer(asked));
        send
    });
    let _ = FAR.set(tasks.collect());
    let policy = corten::security::Policy::new().without_security_headers().without_default_cache_control();
    let app = App::new(Routes::new()).api(url::api).policy(policy).per_core().per_core_sockets(true);
    let listeners = corten::listeners(8080).await?;
    corten::serve_on(listeners, app).await
}
