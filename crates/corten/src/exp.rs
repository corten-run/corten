//! EXPERIMENT ONLY (perf/timer-overshoot, time-one-way lane, never merged): knobs for the per-core
//! workers and a probe of where a sleep's lateness goes, read from the environment at startup.
//!
//! `CORTEN_EXP_MODE`: `hooks` (default, the park hooks end due waits) or `task` (only the timer's
//! task does, as #3366's head). `CORTEN_EXP_GRAIN_US`: the worker timer's grain.
//! `CORTEN_EXP_SLEEP`: `tokio` (default) or `own`, what [`sleep`] and the timeouts use.
//! `CORTEN_EXP_INTERNAL`: `own` (default) or `tokio`, what Corten's own connection timers use.
//! `CORTEN_EXP_TICK=1`: a parking worker sets its timer for Tokio's next millisecond, so Tokio's
//! timer fires on time (the transparent experiment).
//! `CORTEN_EXP_PROBE=1`: [`sleep`] records, per worker thread, the timer's fire time against the
//! deadline, the task's resume after the fire, the answer's first write after the resume, bursts
//! of fires and parks. `CORTEN_EXP_HEARTBEAT=1`: each worker runs loops of 1 s, 100 ms and 25 ms
//! waits (with the `CORTEN_EXP_SLEEP` timer) and records how late each ends.
use std::cell::{Cell, OnceCell};
use std::future::{poll_fn, Future};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

static PROBE: AtomicBool = AtomicBool::new(false);
static OWN_SLEEP: AtomicBool = AtomicBool::new(false);
static INTERNAL_TOKIO: AtomicBool = AtomicBool::new(false);
static TICK: AtomicBool = AtomicBool::new(false);
static HEARTBEAT: AtomicBool = AtomicBool::new(false);
static GRAIN_NS: AtomicU64 = AtomicU64::new(0);
/// 0 hooks, 1 task.
static MODE: AtomicU8 = AtomicU8::new(0);

/// `CORTEN_EXP_GRAIN_US`: the worker timer's grain in place of `time::GRAIN`.
pub(crate) fn grain(default: Duration) -> Duration {
    match GRAIN_NS.load(Relaxed) {
        0 => default,
        ns => Duration::from_nanos(ns),
    }
}

static GRID_NS: AtomicU64 = AtomicU64::new(0);
static GRID_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// `CORTEN_EXP_GRID_US`: rounds a worker timer's time up to a multiple of this from a process-wide
/// origin, so waits due within one step share a wake and an unchanged step is not set again.
pub(crate) fn grid(at: Instant) -> Instant {
    match GRID_NS.load(Relaxed) {
        0 => at,
        ns => {
            let origin = *GRID_ORIGIN.get_or_init(Instant::now);
            let since = at.saturating_duration_since(origin).as_nanos() as u64;
            origin + Duration::from_nanos(since.div_ceil(ns) * ns)
        }
    }
}

/// Whether Corten's own timers are Tokio's (`CORTEN_EXP_INTERNAL=tokio`).
pub(crate) fn internal_tokio() -> bool {
    INTERNAL_TOKIO.load(Relaxed)
}

static BASE: OnceLock<Instant> = OnceLock::new();
static THREADS: Mutex<Vec<(String, Arc<Stats>)>> = Mutex::new(Vec::new());
static WORKERS: Mutex<Vec<tokio::runtime::Handle>> = Mutex::new(Vec::new());

const BINS: usize = 2000;
/// 5 µs bins: 10 ms.
const BIN_NS: u64 = 5_000;
const SERIES: [&str; 9] = ["fire_late", "queue", "write", "resume_late", "burst", "park", "hb1000", "hb100", "hb25"];
const FIRE: usize = 0;
const QUEUE: usize = 1;
const WRITE: usize = 2;
const RESUME: usize = 3;
const BURST: usize = 4;
const PARK: usize = 5;
const HB: [(usize, u64); 3] = [(6, 1000), (7, 100), (8, 25)];

struct Stats {
    bins: Vec<AtomicU64>,
    requests: AtomicU64,
    early: AtomicU64,
    fired_parked: AtomicU64,
    fired_running: AtomicU64,
    parks: AtomicU64,
}

thread_local! {
    static MINE: OnceCell<Arc<Stats>> = const { OnceCell::new() };
    static PARKED: Cell<Option<Instant>> = const { Cell::new(None) };
    static RESUMED: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST_FIRE: Cell<(Option<Instant>, u64)> = const { Cell::new((None, 0)) };
}

fn base() -> Instant {
    *BASE.get_or_init(Instant::now)
}

fn with_stats(f: impl FnOnce(&Stats)) {
    MINE.with(|mine| {
        let stats = mine.get_or_init(|| {
            let stats = Arc::new(Stats {
                bins: (0..BINS * SERIES.len()).map(|_| AtomicU64::new(0)).collect(),
                requests: AtomicU64::new(0),
                early: AtomicU64::new(0),
                fired_parked: AtomicU64::new(0),
                fired_running: AtomicU64::new(0),
                parks: AtomicU64::new(0),
            });
            let name = std::thread::current().name().unwrap_or("?").to_string();
            THREADS.lock().unwrap().push((name, stats.clone()));
            stats
        });
        f(stats)
    })
}

impl Stats {
    fn add(&self, series: usize, bin: u64, weight: u64) {
        let bin = (bin as usize).min(BINS - 1);
        self.bins[series * BINS + bin].fetch_add(weight, Relaxed);
    }
    fn time(&self, series: usize, d: Duration) {
        self.add(series, d.as_nanos() as u64 / BIN_NS, 1);
    }
}

/// Whether the probe is on.
pub fn enabled() -> bool {
    PROBE.load(Relaxed)
}

fn on(name: &str, value: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v == value)
}

fn parked() {
    if enabled() {
        PARKED.set(Some(Instant::now()));
    }
    if TICK.load(Relaxed) {
        crate::time::tick_arm();
    }
    if MODE.load(Relaxed) == 0 {
        crate::time::end_due();
    }
}

fn unparked() {
    if enabled() {
        if let Some(at) = PARKED.take() {
            with_stats(|s| {
                s.parks.fetch_add(1, Relaxed);
                s.time(PARK, at.elapsed());
            });
        }
    }
    if MODE.load(Relaxed) == 0 {
        crate::time::end_due();
    }
}

/// The per-core workers' builder settings from the environment, with the park hooks.
pub(crate) fn knobs(builder: &mut tokio::runtime::Builder) {
    let read = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    if let Some(n) = read("CORTEN_EXP_EVENT_INTERVAL") {
        builder.event_interval(n);
    }
    if let Some(us) = read("CORTEN_EXP_GRID_US") {
        GRID_ORIGIN.get_or_init(Instant::now);
        GRID_NS.store(u64::from(us) * 1000, Relaxed);
    }
    if let Some(us) = read("CORTEN_EXP_GRAIN_US") {
        GRAIN_NS.store(u64::from(us) * 1000, Relaxed);
    }
    MODE.store(u8::from(on("CORTEN_EXP_MODE", "task")), Relaxed);
    OWN_SLEEP.store(on("CORTEN_EXP_SLEEP", "own"), Relaxed);
    INTERNAL_TOKIO.store(on("CORTEN_EXP_INTERNAL", "tokio"), Relaxed);
    TICK.store(on("CORTEN_EXP_TICK", "1"), Relaxed);
    HEARTBEAT.store(on("CORTEN_EXP_HEARTBEAT", "1"), Relaxed);
    if on("CORTEN_EXP_PROBE", "1") {
        base();
        PROBE.store(true, Relaxed);
    }
    builder.on_thread_park(parked).on_thread_unpark(unparked);
}

pub(crate) fn workers(handles: &[tokio::runtime::Handle]) {
    WORKERS.lock().unwrap().extend(handles.iter().cloned());
    if HEARTBEAT.load(Relaxed) {
        base();
        for handle in handles {
            for (series, ms) in HB {
                handle.spawn(async move {
                    loop {
                        let period = Duration::from_millis(ms);
                        let start = Instant::now();
                        plain_sleep(period).await;
                        let late = start.elapsed().saturating_sub(period);
                        with_stats(|s| s.time(series, late));
                    }
                });
            }
        }
    }
}

/// Called after each write that went through.
#[inline]
pub(crate) fn wrote() {
    if !enabled() {
        return;
    }
    if let Some(resumed) = RESUMED.take() {
        with_stats(|s| s.time(WRITE, resumed.elapsed()));
    }
}

struct Fired {
    at: AtomicU64,
    inner: Mutex<Option<Waker>>,
}

impl Wake for Fired {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        let now = Instant::now();
        if self.at.load(Relaxed) == 0 {
            self.at.store((now - base()).as_nanos() as u64, Relaxed);
            let parked = PARKED.get().is_some();
            with_stats(|s| {
                if parked {
                    s.fired_parked.fetch_add(1, Relaxed);
                } else {
                    s.fired_running.fetch_add(1, Relaxed);
                }
                let (last, count) = LAST_FIRE.get();
                match last {
                    Some(last) if now.saturating_duration_since(last) < Duration::from_micros(20) => {
                        LAST_FIRE.set((Some(now), count + 1));
                    }
                    _ => {
                        if count > 0 {
                            s.add(BURST, count, count);
                        }
                        LAST_FIRE.set((Some(now), 1));
                    }
                }
            });
        }
        if let Some(waker) = self.inner.lock().unwrap().as_ref() {
            waker.wake_by_ref();
        }
    }
}

async fn plain_sleep(duration: Duration) {
    if OWN_SLEEP.load(Relaxed) {
        crate::time::sleep_own(duration).await
    } else {
        tokio::time::sleep(duration).await
    }
}

/// The entry's sleep: Tokio's or Corten's (`CORTEN_EXP_SLEEP`), recorded when the probe is on.
pub async fn sleep(duration: Duration) {
    if !enabled() {
        return plain_sleep(duration).await;
    }
    if OWN_SLEEP.load(Relaxed) {
        let sleep = crate::time::sleep_own(duration);
        let deadline = sleep.deadline().into_std();
        return probed(sleep, deadline).await;
    }
    let sleep = tokio::time::sleep(duration);
    let deadline = sleep.deadline().into_std();
    probed(sleep, deadline).await
}

/// A timeout around a wait that never ends: `true` once it ran out.
pub async fn timeout_fires(duration: Duration) -> bool {
    let never = std::future::pending::<()>();
    if OWN_SLEEP.load(Relaxed) {
        crate::time::timeout_own(duration, never).await.is_err()
    } else {
        tokio::time::timeout(duration, never).await.is_err()
    }
}

/// A one-second timeout around a `duration` wait, which ends first: `true` when it did.
pub async fn timeout_holds(duration: Duration) -> bool {
    if OWN_SLEEP.load(Relaxed) {
        crate::time::timeout_own(Duration::from_secs(1), crate::time::sleep_own(duration)).await.is_ok()
    } else {
        tokio::time::timeout(Duration::from_secs(1), tokio::time::sleep(duration)).await.is_ok()
    }
}

async fn probed(sleep: impl Future<Output = ()>, deadline: Instant) {
    let fired = Arc::new(Fired { at: AtomicU64::new(0), inner: Mutex::new(None) });
    let waker = Waker::from(fired.clone());
    let mut sleep = pin!(sleep);
    poll_fn(|cx: &mut Context<'_>| {
        *fired.inner.lock().unwrap() = Some(cx.waker().clone());
        let mut ours = Context::from_waker(&waker);
        match sleep.as_mut().poll(&mut ours) {
            Poll::Ready(()) => Poll::Ready(()),
            Poll::Pending => Poll::Pending,
        }
    })
    .await;
    let resumed = Instant::now();
    let at = fired.at.load(Relaxed);
    with_stats(|s| {
        s.requests.fetch_add(1, Relaxed);
        s.time(RESUME, resumed.saturating_duration_since(deadline));
        if at != 0 {
            let fire = base() + Duration::from_nanos(at);
            if fire < deadline {
                s.early.fetch_add(1, Relaxed);
            }
            s.time(FIRE, fire.saturating_duration_since(deadline));
            s.time(QUEUE, resumed.saturating_duration_since(fire));
        }
    });
    RESUMED.set(Some(resumed));
}

/// The probe's counts as JSON, and zeroes them when `reset`.
pub fn snapshot(reset: bool) -> String {
    let take = |a: &AtomicU64| if reset { a.swap(0, Relaxed) } else { a.load(Relaxed) };
    let mut out = format!("{{\"at\":{:.3},\"bin_ns\":{BIN_NS},\"threads\":[", base().elapsed().as_secs_f64());
    for (i, (name, s)) in THREADS.lock().unwrap().iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"name\":\"{name}\",\"requests\":{},\"early\":{},\"fired_parked\":{},\"fired_running\":{},\"parks\":{}",
            take(&s.requests),
            take(&s.early),
            take(&s.fired_parked),
            take(&s.fired_running),
            take(&s.parks)
        ));
        for (k, series) in SERIES.iter().enumerate() {
            out.push_str(&format!(",\"{series}\":["));
            let mut first = true;
            for b in 0..BINS {
                let n = take(&s.bins[k * BINS + b]);
                if n != 0 {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    out.push_str(&format!("[{b},{n}]"));
                }
            }
            out.push(']');
        }
        out.push('}');
    }
    out.push_str("],\"workers\":[");
    for (i, h) in WORKERS.lock().unwrap().iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let m = h.metrics();
        out.push_str(&format!(
            "{{\"parks\":{},\"park_unparks\":{},\"busy_ns\":{},\"tasks\":{}}}",
            m.worker_park_count(0),
            m.worker_park_unpark_count(0),
            m.worker_total_busy_duration(0).as_nanos(),
            m.num_alive_tasks()
        ));
    }
    out.push_str("]}");
    out
}
