//! Screen only (scale-overload): a per-core worker's queue delay, and shedding on it.
//!
//! A worker that starts [`BUSY_AFTER`] requests without parking wakes its probe. The probe
//! measures how long a task woken now waits for its turn: it notes the time, yields (Tokio puts
//! it behind every task already queued, after the next look at the sockets) and notes it again.
//! It goes on measuring once a cycle while the worker stays busy, and rests once a cycle comes
//! back shorter than [`EMPTY`], so an idle or lightly loaded worker pays nothing but a count a
//! request. From the measured delays it keeps CoDel's state as folly's `Codel` does: a worker is
//! overloaded once the shortest delay of a whole [`INTERVAL`] stayed above the target, and while
//! it is, a request that would wait more than twice the target is answered 503 at once.
use std::cell::Cell;
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

/// Requests a worker starts without parking before it measures its queue.
const BUSY_AFTER: u32 = 64;
/// A cycle this short means the queue is all but empty: the probe rests.
const EMPTY: Duration = Duration::from_micros(200);
/// CoDel's interval (folly's `codel_interval`, 100 ms).
const INTERVAL: Duration = Duration::from_millis(100);

struct State {
    started: Cell<u32>,
    awake: Cell<bool>,
    waker: Cell<Option<Waker>>,
    target: Cell<Duration>,
    end: Cell<Option<Instant>>,
    least: Cell<Duration>,
    overloaded: Cell<bool>,
    shed: Cell<bool>,
}

thread_local! {
    static STATE: State = const {
        State {
            started: Cell::new(0),
            awake: Cell::new(false),
            waker: Cell::new(None),
            target: Cell::new(Duration::ZERO),
            end: Cell::new(None),
            least: Cell::new(Duration::ZERO),
            overloaded: Cell::new(false),
            shed: Cell::new(false),
        }
    };
}

/// A request starts on this thread: counts it, and wakes the probe once the worker has gone
/// [`BUSY_AFTER`] requests without parking. Whether to answer it 503 at once.
#[inline(always)]
pub(crate) fn start() -> bool {
    STATE.with(|state| {
        let n = state.started.get().wrapping_add(1);
        state.started.set(n);
        if n == BUSY_AFTER {
            if let Some(waker) = state.waker.take() {
                state.awake.set(true);
                waker.wake();
            }
        }
        state.shed.get()
    })
}

/// The worker parks: its queue is empty.
pub(crate) fn parked() {
    STATE.with(|state| state.started.set(0));
}

fn rest(state: &State) {
    state.awake.set(false);
    state.started.set(0);
    state.end.set(None);
    state.overloaded.set(false);
    state.shed.set(false);
}

/// The worker's probe, which runs for as long as the worker: sheds above `target`.
pub(crate) async fn probe(target: Duration) {
    STATE.with(|state| state.target.set(target));
    loop {
        std::future::poll_fn(|cx| {
            STATE.with(|state| {
                if state.awake.get() {
                    Poll::Ready(())
                } else {
                    state.waker.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })
        })
        .await;
        loop {
            let began = Instant::now();
            tokio::task::yield_now().await;
            let now = Instant::now();
            let delay = now.saturating_duration_since(began);
            let rested = STATE.with(|state| {
                if delay < EMPTY {
                    rest(state);
                    return true;
                }
                let target = state.target.get();
                match state.end.get() {
                    Some(end) if now < end => state.least.set(state.least.get().min(delay)),
                    Some(_) => {
                        state.overloaded.set(state.least.get() > target);
                        state.end.set(Some(now + INTERVAL));
                        state.least.set(delay);
                    }
                    None => {
                        state.end.set(Some(now + INTERVAL));
                        state.least.set(delay);
                    }
                }
                state.shed.set(state.overloaded.get() && delay > target * 2);
                false
            });
            if rested {
                break;
            }
        }
    }
}
