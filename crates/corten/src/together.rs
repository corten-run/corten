//! A busy per-core worker sends the answers of several connections one after another, and not
//! each between two handlers ([Choice 79](../../../docs/design/079-per-core.md)).
//!
//! A connection that has answers to send and no more requests to answer lets the tasks that are
//! ready now run first ([`later`]), and sends when its own turn comes round again, among the other
//! connections that did the same. The system calls are the same ones; the code and data of a
//! handler, and those of a send, stay in the CPU's caches from one to the next.
//!
//! The first [`RUN`] answers after the worker has waited are sent at once: a worker with little to do
//! has no run of sends to gain from. So are all of them until [`STREAK`] runs have each taken no longer than
//! [`QUICK`] since one that did: an answer does not wait behind handlers that compute for long, and a
//! worker whose handlers sometimes do does not change its ways from run to run, which would make some
//! answers wait for two rounds of its tasks where the others wait for one. An answer that is put off waits
//! for tasks that are ready, never for time to pass or for the worker to be idle.
//!
//! Only on a worker of `per_core` ([`on_worker_thread`]), whose connections stay on its thread.
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

/// How many answers a worker counts before it decides about as many more.
pub(crate) const RUN: u32 = 16;
/// How many quick runs in a row come before one that is sent together: a few milliseconds of a
/// busy worker's time.
pub(crate) const STREAK: u32 = 32;
/// The longest a quick run takes: 31 microseconds an answer.
/// A small answer takes about half of that, its handler, its system calls and the network's work
/// on the same CPU included.
pub(crate) const QUICK: Duration = Duration::from_micros(500);

#[derive(Clone, Copy)]
struct Worker {
    /// Answers left in this run.
    left: u32,
    /// When this run began: `None` once the worker has waited, until its next answer.
    began: Option<Instant>,
    /// This run's answers are put off.
    together: bool,
    /// Quick runs since the last slow one, as many as [`STREAK`]. A wait leaves it as it is.
    quick: u32,
}

thread_local! {
    /// `None` on a thread that is no worker of `per_core`.
    static WORKER: Cell<Option<Worker>> = const { Cell::new(None) };
    /// How long every run takes, for a test.
    #[cfg(test)]
    pub(crate) static TAKES: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// Marks the calling thread as a per-core worker's.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn on_worker_thread() {
    WORKER.set(Some(Worker { left: 0, began: None, together: false, quick: 0 }));
}

/// This thread's runtime has no task ready and is about to wait.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn waits() {
    if let Some(worker) = WORKER.get() {
        WORKER.set(Some(Worker { left: 0, began: None, together: false, ..worker }));
    }
}

/// Whether a connection with answers to send should let the tasks that are ready run first.
/// Reads the clock once a run.
#[inline]
pub(crate) fn put_off() -> bool {
    let Some(mut worker) = WORKER.get() else { return false };
    if worker.left == 0 {
        let now = Instant::now();
        if let Some(began) = worker.began {
            let took = now.duration_since(began);
            #[cfg(test)]
            let took = TAKES.get().unwrap_or(took);
            worker.quick = if took <= TUNE.0 { (worker.quick + 1).min(TUNE.1) } else { 0 };
            worker.together = worker.quick == TUNE.1;
        }
        worker.began = Some(now);
        worker.left = RUN;
    }
    worker.left -= 1;
    WORKER.set(Some(worker));
    worker.together
}

/// Ready once the tasks that are ready now have run. Not `tokio::task::yield_now`, which comes back
/// only after the runtime has asked the kernel for more, a call for each run of sends.
pub(crate) fn later() -> Later {
    Later(false)
}

pub(crate) struct Later(bool);

impl Future for Later {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) {
            return Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

/// PROTOTYPE: `QUICK` and `STREAK` as the tuning run set them, `CORTEN_EXP_TUNE=<us>,<runs>`.
static TUNE: std::sync::LazyLock<(Duration, u32)> = std::sync::LazyLock::new(|| {
    let tune = std::env::var("CORTEN_EXP_TUNE").unwrap_or_default();
    let (us, runs) = tune.split_once(',').expect("CORTEN_EXP_TUNE=<us>,<runs>");
    (Duration::from_micros(us.parse().expect("a number")), runs.parse().expect("a number"))
});
