//! Corten's time: [`sleep`], [`sleep_until`], [`timeout`], [`timeout_at`], [`interval`] and
//! [`interval_at`], on Tokio's [`Instant`], for an app's own waits. Each has the signature of
//! Tokio's function of that name, and its type the methods of Tokio's, but for the error a timeout
//! gives: [`Elapsed`] is Corten's own, since Tokio's cannot be made outside Tokio.
//!
//! Anywhere Tokio's timer works these do too, and off a per-core worker they are Tokio's. On a
//! [per-core worker](crate::App::per_core) on Linux they are the worker's own. The timers Corten
//! keeps for a connection (its deadlines, its send and body-read timeouts, its event-stream
//! keep-alive) stay on Tokio's timer everywhere: they need no finer time than Tokio's, and a
//! worker's queue would cost every request they guard (`docs/design.md#choice-worker-timer`).
//!
//! Tokio's timer counts whole milliseconds: it rounds a deadline up to
//! the next one, and a runtime with nothing to run sleeps whole milliseconds counted from the one
//! it went idle in, so a wait ends about a millisecond late, and on a busy runtime all the waits
//! due in one millisecond end at once and then run one after another. A worker keeps its waits in
//! a queue, started at its first wait, and ends the due ones each time it is about to wait for I/O
//! and each time it wakes;
//! while it is idle a kernel timer (a Linux `timerfd` its I/O driver reads with its sockets) ends
//! the wait for I/O at the earliest deadline, no sooner than 0.1 ms ahead, rounded up to the next
//! 0.05 ms step every worker shares, so waits due within one step end in one wake. On an idle
//! worker the timer goes off at most 0.15 ms after a deadline (the 0.1 ms grain and the 0.05 ms
//! step), and the wait ends as soon after that as the kernel wakes the worker; that bound is what
//! the grain and step imply, not a reading. A busy worker runs no park hooks: it
//! checks its I/O, and so its timer, between runs of up to 61 tasks, so there a wait can end later,
//! by as long as those tasks take.
//!
//! On a clock that is not paused, a wait never ends before its deadline. Off a worker these are
//! Tokio's, so a test that pauses Tokio's clock, which runs off a worker, sees them follow it. On a
//! worker whose runtime's clock is paused, the worker's queue still reads the system's clock, so a
//! wait there can end before the paused clock reaches its deadline, and also long after it: Tokio's
//! auto-advance and `advance` do not see the queue, so moving the paused clock past a deadline
//! does not end the wait, which ends when the system's clock reaches it. No test covers that. A
//! wait polled away from the worker it was made on is
//! Tokio's from then on, and must be polled on a thread with a Tokio runtime: polled first off any
//! runtime, it panics, as a Tokio wait made there would.
use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

pub use tokio::time::Instant;

/// How soon an idle worker's timer may go off: never sooner than this ahead, so it wakes the worker
/// at most 10,000 times a second.
#[cfg(target_os = "linux")]
const GRAIN: Duration = Duration::from_micros(100);

/// The steps an idle worker's timer goes off on, counted from a start every worker shares: waits
/// due within one step end in one wake, and a timer already set for a step is not set again. A
/// closed loop of waits falls into step with it, so a worker wakes once for many waits.
#[cfg(target_os = "linux")]
const STEP: Duration = Duration::from_micros(50);

/// About thirty years: as Tokio does, a later deadline than an `Instant` can hold waits this long.
const FAR: Duration = Duration::from_secs(86_400 * 365 * 30);

/// Waits until `duration` has passed. See [the module](self) for how precisely.
///
/// ```
/// # tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
/// use std::time::Duration;
/// let start = corten::time::Instant::now();
/// corten::time::sleep(Duration::from_millis(10)).await;
/// assert!(start.elapsed() >= Duration::from_millis(10));
/// # });
/// ```
///
/// # Panics
///
/// As `tokio::time::sleep` does, off a per-core worker on a runtime with no timer. A wait made on
/// a per-core worker and not yet ended there panics when polled on a thread with no Tokio runtime:
/// away from its worker it becomes Tokio's, which needs one.
#[track_caller]
pub fn sleep(duration: Duration) -> Sleep {
    sleep_until(after(duration))
}

/// Waits until `deadline`. See [`sleep`].
#[track_caller]
pub fn sleep_until(deadline: Instant) -> Sleep {
    let state = if worker::here() { State::New { deadline } } else { State::Tokio { sleep: tokio::time::sleep_until(deadline) } };
    Sleep { state }
}

/// Runs `future` for at most `duration`: its output, or [`Elapsed`] if the time ran out first.
///
/// ```
/// # tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
/// use std::time::Duration;
/// let never = std::future::pending::<()>();
/// assert!(corten::time::timeout(Duration::from_millis(5), never).await.is_err());
/// assert_eq!(corten::time::timeout(Duration::from_secs(5), async { 7 }).await, Ok(7));
/// # });
/// ```
#[track_caller]
pub fn timeout<F: IntoFuture>(duration: Duration, future: F) -> Timeout<F::IntoFuture> {
    timeout_at(after(duration), future)
}

/// Runs `future` until `deadline` at most. See [`timeout`].
#[track_caller]
pub fn timeout_at<F: IntoFuture>(deadline: Instant, future: F) -> Timeout<F::IntoFuture> {
    Timeout { future: future.into_future(), sleep: sleep_until(deadline) }
}

/// Ticks now and every `period` after. See [`interval_at`].
///
/// # Panics
///
/// If `period` is zero, and as [`sleep`] does.
#[track_caller]
pub fn interval(period: Duration) -> Interval {
    interval_at(Instant::now(), period)
}

/// Ticks at `start` and every `period` after it. A tick that comes more than 5 ms late (the task
/// was busy) is followed as [`MissedTickBehavior`] says, [`Burst`](MissedTickBehavior::Burst)
/// unless set: the ticks it missed come at once. As Tokio's `interval_at`.
///
/// ```
/// # tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
/// use std::time::Duration;
/// let start = corten::time::Instant::now();
/// let mut every = corten::time::interval_at(start, Duration::from_millis(5));
/// assert_eq!(every.tick().await, start);
/// assert_eq!(every.tick().await, start + Duration::from_millis(5));
/// assert!(start.elapsed() >= Duration::from_millis(5));
/// # });
/// ```
///
/// # Panics
///
/// If `period` is zero, and as [`sleep`] does.
#[track_caller]
pub fn interval_at(start: Instant, period: Duration) -> Interval {
    assert!(period > Duration::ZERO, "`period` must be non-zero.");
    Interval { sleep: Box::pin(sleep_until(start)), period, missed: MissedTickBehavior::Burst }
}

pub use tokio::time::MissedTickBehavior;

/// The ticks [`interval`] and [`interval_at`] make.
#[derive(Debug)]
pub struct Interval {
    sleep: Pin<Box<Sleep>>,
    period: Duration,
    missed: MissedTickBehavior,
}

impl Interval {
    /// Waits for the next tick: when it was due.
    pub async fn tick(&mut self) -> Instant {
        std::future::poll_fn(|cx| self.poll_tick(cx)).await
    }

    /// The next tick when it is due, and wakes the task then otherwise.
    pub fn poll_tick(&mut self, cx: &mut Context<'_>) -> Poll<Instant> {
        if self.sleep.as_mut().poll(cx).is_pending() {
            return Poll::Pending;
        }
        let due = self.sleep.deadline();
        let now = Instant::now();
        let next = if now > due + Duration::from_millis(5) {
            match self.missed {
                MissedTickBehavior::Delay => now.checked_add(self.period).unwrap_or_else(|| now + FAR),
                MissedTickBehavior::Skip => {
                    let behind = (now - due).as_nanos() % self.period.as_nanos();
                    // Under a period, which a `Duration` holds.
                    let behind = Duration::from_nanos(behind.try_into().unwrap_or(u64::MAX));
                    now.checked_add(self.period - behind).unwrap_or_else(|| now + FAR)
                }
                // Burst, and any Tokio adds later.
                _ => due.checked_add(self.period).unwrap_or_else(|| now + FAR),
            }
        } else {
            due.checked_add(self.period).unwrap_or_else(|| now + FAR)
        };
        // As Tokio's interval does: the next wait is not given to a timer, nor the task's waker
        // kept, until the next `tick` polls it, so a task that stops ticking is not woken.
        self.sleep.as_mut().reset_without_timer(next);
        Poll::Ready(due)
    }

    /// Starts again: the next tick is one period from now.
    pub fn reset(&mut self) {
        self.reset_at(after(self.period));
    }

    /// Starts again: the next tick is now.
    pub fn reset_immediately(&mut self) {
        self.reset_at(Instant::now());
    }

    /// Starts again: the next tick is `after` from now.
    pub fn reset_after(&mut self, after: Duration) {
        self.reset_at(self::after(after));
    }

    /// Starts again: the next tick is at `deadline`.
    pub fn reset_at(&mut self, deadline: Instant) {
        self.sleep.as_mut().reset(deadline);
    }

    /// The time between ticks.
    pub fn period(&self) -> Duration {
        self.period
    }

    /// What a late tick is followed by.
    pub fn missed_tick_behavior(&self) -> MissedTickBehavior {
        self.missed
    }

    /// Sets what a late tick is followed by.
    pub fn set_missed_tick_behavior(&mut self, behavior: MissedTickBehavior) {
        self.missed = behavior;
    }
}

fn after(duration: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(duration).unwrap_or_else(|| now + FAR)
}

pin_project_lite::pin_project! {
    /// The future [`sleep`] and [`sleep_until`] return: `()` once its deadline has passed.
    #[must_use = "futures do nothing unless you `.await` or poll them"]
    pub struct Sleep {
        #[pin]
        state: State,
    }
}

pin_project_lite::pin_project! {
    #[project = Now]
    #[project_replace = Was]
    enum State {
        // Made on a per-core worker, not polled since it was made or its deadline moved.
        New { deadline: Instant },
        // In the queue of the worker that polled it.
        Queued { entry: worker::Entry, deadline: Instant },
        // Off a worker, or polled away from the worker whose queue holds it. Kept once it has
        // ended, as Tokio's can be moved and waited on again on its own runtime.
        Tokio { #[pin] sleep: tokio::time::Sleep },
        // Ended in a worker's queue.
        Done { deadline: Instant },
    }
}

impl Sleep {
    /// When the wait ends.
    pub fn deadline(&self) -> Instant {
        match &self.state {
            State::New { deadline } | State::Queued { deadline, .. } | State::Done { deadline } => *deadline,
            State::Tokio { sleep } => sleep.deadline(),
        }
    }

    /// Whether the wait has ended. As with Tokio's, a wait not polled since it was made or its
    /// deadline moved has not, even past its deadline. One in a worker's queue has once its
    /// deadline has passed, which can be up to 0.15 ms before the worker ends it, where Tokio's
    /// reads `true` only once its timer has gone off.
    pub fn is_elapsed(&self) -> bool {
        match &self.state {
            State::Done { .. } => true,
            State::Tokio { sleep } => sleep.is_elapsed(),
            State::New { .. } => false,
            State::Queued { deadline, .. } => Instant::now() >= *deadline,
        }
    }

    /// Moves the deadline, earlier or later, even after it has passed. As with Tokio's, the task
    /// that last polled the wait is woken at the new deadline without polling it again first,
    /// unless the wait had ended. On a worker, reset on another thread, a wait in the worker's
    /// queue leaves it: the worker is woken to let go of it and wakes the task that last polled
    /// it, which queues the wait again for the new deadline when it polls it. That task is woken
    /// at the new deadline, as with Tokio's, and also once before, when the worker lets go.
    pub fn reset(self: Pin<&mut Self>, deadline: Instant) {
        let mut state = self.project().state;
        match state.as_mut().project() {
            Now::Tokio { sleep } => sleep.reset(deadline),
            Now::Queued { entry, deadline: queued } => {
                if entry.reset(deadline.into_std()) {
                    *queued = deadline;
                } else {
                    // Not this thread's queue: dropping the entry has its worker let go of it and
                    // wake the task, whose next poll queues the wait for the new deadline.
                    state.as_mut().project_replace(State::New { deadline });
                }
            }
            Now::New { .. } | Now::Done { .. } => {
                state.as_mut().project_replace(State::New { deadline });
            }
        }
    }

    /// Moves an ended wait's deadline as `reset` does, but gives it to no timer and keeps no
    /// waker until it is polled again, as Tokio's interval does with its own wait.
    fn reset_without_timer(self: Pin<&mut Self>, deadline: Instant) {
        let mut state = self.project().state;
        let next = match state.as_mut().project() {
            // Unpolled, Tokio's registers with its timer only at its first poll.
            Now::Tokio { .. } => State::Tokio { sleep: tokio::time::sleep_until(deadline) },
            Now::Queued { .. } | Now::New { .. } | Now::Done { .. } => State::New { deadline },
        };
        state.project_replace(next);
    }
}

impl std::fmt::Debug for Sleep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sleep").field("deadline", &self.deadline()).finish_non_exhaustive()
    }
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let mut state = self.project().state;
        if let Now::Tokio { sleep } = state.as_mut().project() {
            // Tokio's spends the task's budget itself.
            return sleep.poll(cx);
        }
        // As Tokio's does: a task whose budget is spent yields before its wait is looked at.
        let coop = std::task::ready!(tokio::task::coop::poll_proceed(cx));
        loop {
            let next = match state.as_mut().project() {
                Now::Done { .. } => {
                    coop.made_progress();
                    return Poll::Ready(());
                }
                Now::Tokio { sleep } => {
                    // Given back: Tokio's spends the budget itself.
                    drop(coop);
                    return sleep.poll(cx);
                }
                Now::Queued { entry, deadline } => match entry.poll(deadline.into_std(), cx) {
                    Some(Poll::Ready(())) => State::Done { deadline: *deadline },
                    Some(Poll::Pending) => return Poll::Pending,
                    // Moved off its worker: Tokio's timer from here on. The entry dropped here
                    // leaves it to its worker to let go of (`AWAY`).
                    None => State::Tokio { sleep: tokio::time::sleep_until(*deadline) },
                },
                Now::New { deadline } => {
                    let deadline = *deadline;
                    if Instant::now() >= deadline {
                        State::Done { deadline }
                    } else {
                        match worker::Entry::insert(deadline.into_std(), cx.waker().clone()) {
                            Some(entry) => State::Queued { entry, deadline },
                            None => State::Tokio { sleep: tokio::time::sleep_until(deadline) },
                        }
                    }
                }
            };
            state.as_mut().project_replace(next);
        }
    }
}

pin_project_lite::pin_project! {
    /// The future [`timeout`] and [`timeout_at`] return.
    #[must_use = "futures do nothing unless you `.await` or poll them"]
    #[derive(Debug)]
    pub struct Timeout<F> {
        #[pin]
        future: F,
        #[pin]
        sleep: Sleep,
    }
}

impl<F> Timeout<F> {
    /// The future it runs.
    pub fn get_ref(&self) -> &F {
        &self.future
    }

    /// The future it runs, to change.
    pub fn get_mut(&mut self) -> &mut F {
        &mut self.future
    }

    /// The future it runs, to take back once the time has run out.
    pub fn into_inner(self) -> F {
        self.future
    }
}

impl<F: Future> Future for Timeout<F> {
    type Output = Result<F::Output, Elapsed>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        let had_budget = tokio::task::coop::has_budget_remaining();
        if let Poll::Ready(output) = this.future.poll(cx) {
            return Poll::Ready(Ok(output));
        }
        let elapsed = if had_budget && !tokio::task::coop::has_budget_remaining() {
            // The future spent the task's budget: the deadline is looked at regardless, as
            // Tokio's timeout does, or a future that always spends it would never time out.
            std::pin::pin!(tokio::task::coop::unconstrained(this.sleep)).poll(cx)
        } else {
            this.sleep.poll(cx)
        };
        elapsed.map(|()| Err(Elapsed(())))
    }
}

/// What a [`timeout`] gives when the time ran out first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elapsed(());

impl std::fmt::Display for Elapsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("deadline has elapsed")
    }
}

impl std::error::Error for Elapsed {}

impl From<Elapsed> for std::io::Error {
    fn from(_: Elapsed) -> std::io::Error {
        std::io::ErrorKind::TimedOut.into()
    }
}

/// Marks the calling thread as a per-core worker's, whose runtime is `runtime`: waits made there
/// under that runtime are queued there.
pub(crate) fn on_worker_thread(runtime: &tokio::runtime::Handle) {
    worker::mark(runtime.id());
}

/// A per-core worker's runtime: ends its due waits as it is about to wait for I/O and as it
/// wakes. Elsewhere it does nothing.
pub(crate) fn worker_hooks(builder: &mut tokio::runtime::Builder) -> &mut tokio::runtime::Builder {
    #[cfg(target_os = "linux")]
    builder.on_thread_park(worker::park).on_thread_unpark(worker::unpark);
    builder
}

/// When this thread's worker timer is set to go off.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn armed_here() -> Option<std::time::Instant> {
    worker::armed_here()
}

/// Makes this thread's worker timer fail to be set from now on.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn fail_timer_sets_here() {
    worker::fail_timer_sets_here();
}

/// The waits queued on this thread so far, and those in its queue now.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn queued_here() -> (u64, usize) {
    worker::queued_here()
}

/// Whether this thread has a worker's queue of waits.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn started_here() -> bool {
    worker::started_here()
}

/// How many backstop tasks this thread's queues have started that have not yet dropped.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn backstops_here() -> usize {
    worker::backstops_here()
}

/// How many times this thread's queues have taken the lock on the waits let go of elsewhere.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn let_goes_here() -> u64 {
    worker::let_goes_here()
}

/// The first of a worker timer's steps, counted from `start`, at or after `at`.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn step_after(start: std::time::Instant, at: std::time::Instant) -> std::time::Instant {
    worker::step_after(start, at)
}

/// Keeps this thread's worker timer from going off from now on: only the park hooks end its waits.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn quiet_timer_here() {
    worker::quiet_timer_here();
}

/// How many times this thread's worker timer has been set.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn timer_sets_here() -> u64 {
    worker::timer_sets_here()
}

/// Off Linux a worker has no timer of its own: every wait is Tokio's.
#[cfg(not(target_os = "linux"))]
mod worker {
    use std::task::{Context, Poll, Waker};
    use std::time::Instant;

    pub(super) enum Entry {}

    impl Entry {
        pub(super) fn insert(_: Instant, _: Waker) -> Option<Entry> {
            None
        }

        pub(super) fn poll(&mut self, _: Instant, _: &mut Context<'_>) -> Option<Poll<()>> {
            match *self {}
        }

        pub(super) fn reset(&mut self, _: Instant) -> bool {
            match *self {}
        }
    }

    pub(super) fn here() -> bool {
        false
    }

    pub(super) fn mark(_: tokio::runtime::Id) {}
}

#[cfg(target_os = "linux")]
mod worker {
    use super::{GRAIN, STEP};
    use rustix::time::{timerfd_create, timerfd_settime, Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec};
    use std::cell::{Cell, RefCell};
    use std::future::Future;
    use std::io;
    use std::os::fd::OwnedFd;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::task::{Context, Poll, Waker};
    use std::time::{Duration, Instant};
    use tokio::io::unix::AsyncFd;

    thread_local! {
        static ON_WORKER: Cell<bool> = const { Cell::new(false) };
        /// The worker's own runtime: only a wait polled under it starts the queue.
        static RUNTIME: Cell<Option<tokio::runtime::Id>> = const { Cell::new(None) };
        static QUEUE: RefCell<Option<Queue>> = const { RefCell::new(None) };
    }

    #[cfg(test)]
    thread_local! {
        static QUEUED: Cell<u64> = const { Cell::new(0) };
        static SETS: Cell<u64> = const { Cell::new(0) };
        static FAIL_SET: Cell<bool> = const { Cell::new(false) };
        static QUIET: Cell<bool> = const { Cell::new(false) };
        static BACKSTOPS: Cell<usize> = const { Cell::new(0) };
        static LET_GOES: Cell<u64> = const { Cell::new(0) };
    }

    #[cfg(test)]
    pub(super) fn backstops_here() -> usize {
        BACKSTOPS.get()
    }

    #[cfg(test)]
    pub(super) fn let_goes_here() -> u64 {
        LET_GOES.get()
    }

    #[cfg(test)]
    pub(super) fn quiet_timer_here() {
        QUIET.set(true);
    }

    #[cfg(test)]
    pub(super) fn timer_sets_here() -> u64 {
        SETS.get()
    }

    #[cfg(test)]
    pub(super) fn queued_here() -> (u64, usize) {
        (QUEUED.get(), QUEUE.with(|queue| queue.borrow().as_ref().map_or(0, |queue| queue.heap.len())))
    }

    #[cfg(test)]
    pub(super) fn started_here() -> bool {
        QUEUE.with(|queue| queue.borrow().is_some())
    }

    #[cfg(test)]
    pub(super) fn armed_here() -> Option<Instant> {
        QUEUE.with(|queue| queue.borrow().as_ref().and_then(|queue| queue.armed))
    }

    #[cfg(test)]
    pub(super) fn fail_timer_sets_here() {
        FAIL_SET.set(true);
    }

    /// Tells the queues apart, so a wait polled on another thread is not looked up in its queue.
    static QUEUES: AtomicU64 = AtomicU64::new(1);

    /// The waits polled, dropped or reset on another thread than their queue's, which their queue
    /// lets go of at its next park or when its backstop task is woken for them, waking the task
    /// that last polled each, and the queues still running.
    static AWAY: Mutex<Away> = Mutex::new(Away { running: Vec::new(), waits: Vec::new() });

    struct Away {
        running: Vec<Running>,
        waits: Vec<Key>,
    }

    /// A running queue, as other threads see it.
    struct Running {
        id: u64,
        /// Its backstop task's waker, once that task has been polled.
        backstop: Option<Waker>,
        /// Set while `waits` holds one of this queue's: only that queue's worker looks at
        /// `AWAY` as it parks, so a wait let go of elsewhere costs no other worker the lock.
        away: Arc<AtomicBool>,
    }

    fn away() -> std::sync::MutexGuard<'static, Away> {
        AWAY.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The first step at or after `at`, the steps counted from `start`. A time more than about
    /// 584 years on (`u64::MAX` nanoseconds, less a step) is taken as that, so rounding up to the
    /// next step cannot overflow; a deadline is never more than about 30 years on (`FAR`).
    pub(super) fn step_after(start: Instant, at: Instant) -> Instant {
        let step = STEP.as_nanos() as u64;
        let since = u64::try_from(at.saturating_duration_since(start).as_nanos()).unwrap_or(u64::MAX).min(u64::MAX - step);
        start + Duration::from_nanos(since.div_ceil(step) * step)
    }

    /// When the steps every worker's timer goes off on are counted from.
    static START: OnceLock<Instant> = OnceLock::new();

    pub(super) fn here() -> bool {
        ON_WORKER.get()
    }

    pub(super) fn mark(runtime: tokio::runtime::Id) {
        ON_WORKER.set(true);
        RUNTIME.set(Some(runtime));
    }

    /// This worker's queue, started at its first wait: a worker that never waits has no queue,
    /// `timerfd` or backstop task, and its park hooks find nothing to look at.
    fn start_in(queue: &mut Option<Queue>) -> Option<&mut Queue> {
        if queue.is_none() {
            // Polled on the worker's thread but outside its runtime (another executor's
            // `block_on`, or another Tokio runtime entered there): no queue to start, Tokio's
            // timer as anywhere else. Once the queue has started this is not looked at again, so
            // a wait first polled there under another runtime after that is queued, and ends
            // only when the worker's own runtime next parks or wakes.
            let current = tokio::runtime::Handle::try_current().ok()?;
            if Some(current.id()) != RUNTIME.get() {
                return None;
            }
            match Queue::start() {
                Ok(started) => *queue = Some(started),
                Err(error) => {
                    tracing::warn!(%error, "corten: could not start a worker's timer; its waits use Tokio's");
                    ON_WORKER.set(false);
                    return None;
                }
            }
        }
        queue.as_mut()
    }

    /// A queued wait, which leaves the queue when dropped.
    pub(super) struct Entry(Key);

    impl Entry {
        pub(super) fn insert(deadline: Instant, waker: Waker) -> Option<Entry> {
            insert(deadline, waker).map(Entry)
        }

        /// `None` when the wait is polled away from its queue's thread.
        pub(super) fn poll(&mut self, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
            poll(self.0, deadline, cx)
        }

        /// Moves the wait to `deadline`, keeping the waker it had; `false` if this thread's queue
        /// does not hold it.
        pub(super) fn reset(&mut self, deadline: Instant) -> bool {
            reset(self.0, deadline)
        }
    }

    impl Drop for Entry {
        fn drop(&mut self) {
            remove(self.0);
        }
    }

    /// A queued wait: its queue, place and the place's generation when it was queued. A `u64` of
    /// generations does not wrap: a key held across them all cannot name a later wait.
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Key {
        queue: u64,
        place: u32,
        generation: u64,
    }

    struct Place {
        generation: u64,
        /// `None` while the place is free.
        waker: Option<Waker>,
        /// Where the wait is in the heap, while the place is taken.
        slot: usize,
    }

    struct Queue {
        id: u64,
        /// The waits by deadline, soonest first, each with its place. A wait dropped or moved on
        /// the worker's thread leaves at once; one dropped, polled or reset on another thread
        /// stays until the worker lets go of it (`AWAY`).
        heap: Vec<(Instant, u32)>,
        places: Vec<Place>,
        free: Vec<u32>,
        timer: Arc<AsyncFd<OwnedFd>>,
        /// When the timer is set to go off, `None` when it is not set.
        armed: Option<Instant>,
        /// The steps' start, read once from `START`.
        start: Instant,
        /// The timer could not be set: the queue gives its waits to Tokio's timer and ends.
        failed: bool,
        /// Set while `AWAY` holds one of this queue's waits (`Running::away`).
        away: Arc<AtomicBool>,
    }

    fn insert(deadline: Instant, waker: Waker) -> Option<Key> {
        if !ON_WORKER.get() {
            return None;
        }
        let mut gone = Vec::new();
        let key = QUEUE.with(|slot| {
            let mut slot = slot.try_borrow_mut().ok()?;
            let queue = start_in(&mut slot)?;
            let key = queue.insert(deadline, waker);
            if queue.failed {
                end(&mut slot, &mut gone);
                return None;
            }
            Some(key)
        });
        gone.into_iter().for_each(Waker::wake);
        key
    }

    fn poll(key: Key, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            let queue = queue.as_mut().filter(|queue| queue.id == key.queue)?;
            if Instant::now() >= deadline {
                queue.release(key);
                return Some(Poll::Ready(()));
            }
            let place = &mut queue.places[key.place as usize];
            if place.generation != key.generation {
                // Ended by a queue that is gone, yet not due: Tokio's timer from here on.
                return None;
            }
            match &mut place.waker {
                Some(waker) if waker.will_wake(cx.waker()) => {}
                waker => *waker = Some(cx.waker().clone()),
            }
            Some(Poll::Pending)
        })
    }

    fn reset(key: Key, deadline: Instant) -> bool {
        let mut gone = Vec::new();
        let moved = QUEUE.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else { return false };
            let Some(queue) = slot.as_mut().filter(|queue| queue.id == key.queue) else { return false };
            if !queue.reset(key, deadline) {
                return false;
            }
            if queue.failed {
                end(&mut slot, &mut gone);
            }
            true
        });
        gone.into_iter().for_each(Waker::wake);
        moved
    }

    fn remove(key: Key) {
        let here = QUEUE.try_with(|queue| match queue.try_borrow_mut() {
            Ok(mut queue) => match queue.as_mut().filter(|queue| queue.id == key.queue) {
                Some(queue) => {
                    queue.release(key);
                    true
                }
                None => false,
            },
            Err(_) => false,
        });
        if here != Ok(true) {
            // Another thread's queue, or this one in use further up the stack, if it is still
            // running: it lets go of the wait and wakes the task that last polled it, which may
            // be waiting on a deadline this thread moved. Its backstop task is woken for that, as
            // the worker may be idle with its timer set far off or not at all.
            let backstop = {
                let mut away = away();
                let Some(running) = away.running.iter().find(|running| running.id == key.queue) else { return };
                let backstop = running.backstop.clone();
                running.away.store(true, Relaxed);
                away.waits.push(key);
                backstop
            };
            // Not yet polled, the backstop is still to run, and lets go then.
            if let Some(backstop) = backstop {
                backstop.wake();
            }
        }
    }

    /// Ends the queue: its waits are woken, to go on with Tokio's timer, and the thread's later
    /// waits are Tokio's. Its backstop task is woken to end, which closes the `timerfd`.
    fn end(slot: &mut Option<Queue>, wakers: &mut Vec<Waker>) {
        if let Some(gone) = slot.take() {
            // The failed set has said why (`set_for`).
            ON_WORKER.set(false);
            let backstop = gone.close(wakers);
            wakers.extend(backstop);
        }
    }

    /// The worker's park hook: ends the waits that are due and sets the timer for the next, or
    /// clears it when nothing is waiting.
    pub(super) fn park() {
        settle(true);
    }

    /// The worker's unpark hook: ends the waits that are due, and sets the timer for the next if
    /// it went off.
    pub(super) fn unpark() {
        settle(false);
    }

    fn settle(parking: bool) {
        let mut wakers = Vec::new();
        let _ = QUEUE.try_with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut() {
                let Some(queue) = slot.as_mut() else { return };
                if parking && queue.away.load(Relaxed) {
                    queue.let_go_of_away(&mut wakers);
                }
                if queue.heap.is_empty() && queue.armed.is_none() {
                    return;
                }
                let now = Instant::now();
                queue.fire(now, &mut wakers);
                if parking || queue.armed.is_none_or(|armed| armed <= now) {
                    let next = queue.heap.first().map(|&(next, _)| queue.step_after(next.max(now + GRAIN)));
                    queue.set_for(next, now);
                }
                if queue.failed {
                    end(&mut slot, &mut wakers);
                }
            }
        });
        // Woken with the queue released: a wake that polls in place cannot find it borrowed.
        wakers.into_iter().for_each(Waker::wake);
    }

    impl Queue {
        fn start() -> io::Result<Queue> {
            // Deprecated since Tokio 1.53.3 (tokio-rs/tokio#8587): for a `T` whose descriptor can be
            // closed or replaced while it is registered. Its replacements, `register` and
            // `register_with_interest`, are `unsafe`, which Corten's code does not have, and are not
            // in 1.53.0; no safe constructor is left (read in 1.54.2). Here the `OwnedFd` is never
            // replaced, taken back or closed before the `AsyncFd` drops: it is behind an `Arc`, and
            // only `get_ref` reads it, which keeps the contract `register_with_interest` asks for.
            #[allow(deprecated)]
            let timer = Arc::new(AsyncFd::with_interest(timerfd()?, tokio::io::Interest::READABLE)?);
            let id = QUEUES.fetch_add(1, Relaxed);
            let away = Arc::new(AtomicBool::new(false));
            self::away().running.push(Running { id, backstop: None, away: away.clone() });
            tokio::spawn(Backstop { id, timer: timer.clone(), waker: None });
            #[cfg(test)]
            BACKSTOPS.set(BACKSTOPS.get() + 1);
            Ok(Queue {
                id,
                heap: Vec::new(),
                places: Vec::new(),
                free: Vec::new(),
                timer,
                armed: None,
                start: *START.get_or_init(Instant::now),
                failed: false,
                away,
            })
        }

        fn insert(&mut self, deadline: Instant, waker: Waker) -> Key {
            let place = match self.free.pop() {
                Some(place) => place,
                None => {
                    // A `u32` of places is more waits than memory holds.
                    let place = self.places.len() as u32;
                    self.places.push(Place { generation: 0, waker: None, slot: 0 });
                    place
                }
            };
            let generation = self.places[place as usize].generation;
            self.places[place as usize].waker = Some(waker);
            self.heap.push((deadline, place));
            self.up(self.heap.len() - 1);
            #[cfg(test)]
            QUEUED.set(QUEUED.get() + 1);
            self.arm_sooner(deadline, Instant::now());
            Key { queue: self.id, place, generation }
        }

        /// Moves a waiting wait to `deadline`; `false` if it has ended.
        fn reset(&mut self, key: Key, deadline: Instant) -> bool {
            let place = &self.places[key.place as usize];
            if place.generation != key.generation || place.waker.is_none() {
                return false;
            }
            let slot = place.slot;
            self.heap[slot].0 = deadline;
            let slot = self.up(slot);
            self.down(slot);
            self.arm_sooner(deadline, Instant::now());
            true
        }

        /// Takes a waiting wait out of the queue, if it is still there, giving back its waker.
        fn release(&mut self, key: Key) -> Option<Waker> {
            let place = &self.places[key.place as usize];
            if place.generation != key.generation || place.waker.is_none() {
                return None;
            }
            let slot = place.slot;
            self.take(slot)
        }

        /// Takes the wait at `slot` out of the heap and frees its place, giving back its waker.
        fn take(&mut self, slot: usize) -> Option<Waker> {
            let (_, place) = self.heap.swap_remove(slot);
            if slot < self.heap.len() {
                let moved = self.heap[slot].1;
                self.places[moved as usize].slot = slot;
                let slot = self.up(slot);
                self.down(slot);
            }
            let entry = &mut self.places[place as usize];
            entry.generation = entry.generation.wrapping_add(1);
            self.free.push(place);
            entry.waker.take()
        }

        /// Lets go of this queue's waits that were polled, dropped or reset on another thread,
        /// giving the wakers of those still waiting to be woken: a task whose wait was reset
        /// there polls it again and queues it for its new deadline; to any other the wake is
        /// one more poll.
        ///
        /// Called only while this queue's flag is set, so a worker with nothing away takes no
        /// lock. The other queues' waits stay where they are, and this one's are let go of once
        /// the lock is given back.
        fn let_go_of_away(&mut self, wakers: &mut Vec<Waker>) {
            #[cfg(test)]
            LET_GOES.set(LET_GOES.get() + 1);
            let mut mine = Vec::new();
            {
                let mut away = away();
                // Cleared under the lock, which every thread that sets it holds too.
                self.away.store(false, Relaxed);
                away.waits.retain(|&key| {
                    let other = key.queue != self.id;
                    if !other {
                        mine.push(key);
                    }
                    other
                });
            }
            wakers.extend(mine.into_iter().filter_map(|key| self.release(key)));
        }

        /// The first step at or after `at`.
        fn step_after(&self, at: Instant) -> Instant {
            step_after(self.start, at)
        }

        /// Sets the timer sooner for a wait queued for `next`, unless it is already set for no
        /// later than that step, or has gone off and its waits have not been ended yet: setting
        /// it then would clear the readiness the worker has not read, and the backstop would not
        /// wake. Whatever ends those waits sets it again.
        fn arm_sooner(&mut self, next: Instant, now: Instant) {
            let at = self.step_after(next.max(now + GRAIN));
            // `at` is after `now`, so a timer that has gone off is set no later.
            if self.armed.is_some_and(|armed| armed <= at) {
                return;
            }
            self.set_for(Some(at), now);
        }

        /// Sets the timer for `at`, or clears it, unless it is so already. Only once the waits due
        /// by `now` have been ended.
        fn set_for(&mut self, at: Option<Instant>, now: Instant) {
            if self.armed == at || (at.is_none() && self.armed.is_some_and(|armed| armed <= now)) {
                // A timer that has gone off is not set again to be cleared: it will not go off.
                self.armed = at;
                return;
            }
            let after = at.map_or(Duration::ZERO, |at| at.saturating_duration_since(now).max(Duration::from_nanos(1)));
            match set(self.timer.get_ref(), after) {
                Ok(()) => {
                    self.armed = at;
                    #[cfg(test)]
                    SETS.set(SETS.get() + 1);
                }
                Err(error) => {
                    tracing::warn!(%error, "corten: could not set a worker's timer; its waits use Tokio's");
                    self.failed = true;
                }
            }
        }

        /// Takes the wakers of the waits due by `now`.
        fn fire(&mut self, now: Instant, wakers: &mut Vec<Waker>) {
            if self.armed.is_some_and(|armed| armed <= now) {
                self.armed = None;
            }
            while self.heap.first().is_some_and(|&(deadline, _)| deadline <= now) {
                wakers.extend(self.take(0));
            }
        }

        /// The queue is ending: every waiting wait's waker, and it stops being looked for. Gives
        /// back its backstop task's waker, if that task has been polled.
        fn close(self, wakers: &mut Vec<Waker>) -> Option<Waker> {
            wakers.extend(self.places.into_iter().filter_map(|place| place.waker));
            let mut away = away();
            away.waits.retain(|key| key.queue != self.id);
            let at = away.running.iter().position(|running| running.id == self.id)?;
            away.running.swap_remove(at).backstop
        }

        /// Moves the wait at `slot` toward the top while it is due sooner than its parent; where
        /// it ends up.
        fn up(&mut self, mut slot: usize) -> usize {
            while slot > 0 {
                let parent = (slot - 1) / 2;
                if self.heap[parent].0 <= self.heap[slot].0 {
                    break;
                }
                self.swap(slot, parent);
                slot = parent;
            }
            self.places[self.heap[slot].1 as usize].slot = slot;
            slot
        }

        /// Moves the wait at `slot` toward the bottom while a child is due sooner.
        fn down(&mut self, mut slot: usize) {
            loop {
                let left = 2 * slot + 1;
                let sooner =
                    [left, left + 1].into_iter().filter(|&child| child < self.heap.len()).min_by_key(|&child| self.heap[child].0);
                match sooner {
                    Some(child) if self.heap[child].0 < self.heap[slot].0 => {
                        self.swap(slot, child);
                        slot = child;
                    }
                    _ => break,
                }
            }
            self.places[self.heap[slot].1 as usize].slot = slot;
        }

        fn swap(&mut self, a: usize, b: usize) {
            self.heap.swap(a, b);
            self.places[self.heap[a].1 as usize].slot = a;
            self.places[self.heap[b].1 as usize].slot = b;
        }
    }

    /// The worker's task that ends due waits while the worker is too busy to wait for I/O, which
    /// is when its park hooks run: Tokio checks I/O, and so the timer, after every 61 tasks. It
    /// also lets go of the waits another thread dropped, polled or reset, when that thread wakes
    /// it, and ends when its queue has ended, closing the `timerfd`.
    struct Backstop {
        id: u64,
        timer: Arc<AsyncFd<OwnedFd>>,
        /// The waker last left in `AWAY` for this task.
        waker: Option<Waker>,
    }

    impl Future for Backstop {
        type Output = ();

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            let this = self.get_mut();
            if this.waker.as_ref().is_none_or(|waker| !waker.will_wake(cx.waker())) {
                let mut away = away();
                let Some(running) = away.running.iter_mut().find(|running| running.id == this.id) else {
                    // The queue has ended (its timer could not be set): nothing left to end.
                    return Poll::Ready(());
                };
                running.backstop = Some(cx.waker().clone());
                this.waker = Some(cx.waker().clone());
            }
            loop {
                match this.timer.poll_read_ready(cx) {
                    // Setting the timer again clears it; it is not read.
                    Poll::Ready(Ok(mut ready)) => ready.clear_ready(),
                    Poll::Ready(Err(error)) => {
                        tracing::warn!(%error, "corten: a worker's timer failed; its waits use Tokio's");
                        let mut wakers = Vec::new();
                        QUEUE.with(|slot| {
                            if let Ok(mut slot) = slot.try_borrow_mut() {
                                if slot.as_ref().is_some_and(|queue| queue.id == this.id) {
                                    ON_WORKER.set(false);
                                    if let Some(queue) = slot.take() {
                                        // This task's own waker: it ends here.
                                        let _ = queue.close(&mut wakers);
                                    }
                                }
                            }
                        });
                        wakers.into_iter().for_each(Waker::wake);
                        return Poll::Ready(());
                    }
                    Poll::Pending => break,
                }
            }
            let mut wakers = Vec::new();
            let fired = QUEUE.with(|slot| match slot.try_borrow_mut() {
                Ok(mut slot) => {
                    let Some(queue) = slot.as_mut().filter(|queue| queue.id == this.id) else {
                        return Some(false);
                    };
                    let mut released = Vec::new();
                    if queue.away.load(Relaxed) {
                        // Woken, perhaps, by a thread that dropped, polled or reset a wait.
                        queue.let_go_of_away(&mut released);
                    }
                    let now = Instant::now();
                    queue.fire(now, &mut wakers);
                    if !wakers.is_empty() || queue.armed.is_none() {
                        // The timer went off and no park hook ended its waits (the worker is busy,
                        // and checks its I/O only between runs of tasks), or it went off with
                        // nothing due: set it for the next wait.
                        let next = queue.heap.first().map(|&(next, _)| queue.step_after(next.max(now + GRAIN)));
                        queue.set_for(next, now);
                    }
                    wakers.append(&mut released);
                    if queue.failed {
                        end(&mut slot, &mut wakers);
                        return Some(false);
                    }
                    Some(true)
                }
                Err(_) => None,
            });
            wakers.into_iter().for_each(Waker::wake);
            match fired {
                // The queue is gone (its timer failed): nothing left to end, and the `timerfd`
                // closes as this task drops.
                Some(false) => Poll::Ready(()),
                Some(true) => Poll::Pending,
                None => {
                    // The queue is in use further up this thread's stack: look again next turn.
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            }
        }
    }

    impl Drop for Backstop {
        // The worker's runtime is ending: its waits are woken to end on Tokio's timer (or be
        // dropped with their tasks), and a new runtime on this thread starts a queue of its own.
        // A runtime dropped on another thread drops this task there, where the queue is not in
        // the slot, so the queue's `AWAY` entry stays; Corten drops each worker's runtime on the
        // worker's own thread, so only a runtime moved off its thread leaves one.
        fn drop(&mut self) {
            #[cfg(test)]
            let _ = BACKSTOPS.try_with(|count| count.set(count.get().saturating_sub(1)));
            let mut wakers = Vec::new();
            let _ = QUEUE.try_with(|slot| {
                if let Ok(mut slot) = slot.try_borrow_mut() {
                    if slot.as_ref().is_some_and(|queue| queue.id == self.id) {
                        if let Some(queue) = slot.take() {
                            // This task's own waker: it is dropping.
                            let _ = queue.close(&mut wakers);
                        }
                    }
                }
            });
            wakers.into_iter().for_each(Waker::wake);
        }
    }

    fn timerfd() -> io::Result<OwnedFd> {
        Ok(timerfd_create(TimerfdClockId::Monotonic, TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC)?)
    }

    /// Sets the timer to go off once, `after` from now (`CLOCK_MONOTONIC`, as `Instant`), or
    /// clears it for zero.
    fn set(timer: &OwnedFd, after: Duration) -> io::Result<()> {
        #[cfg(test)]
        if FAIL_SET.get() {
            return Err(io::ErrorKind::Other.into());
        }
        #[cfg(test)]
        if QUIET.get() {
            return Ok(());
        }
        let value = Itimerspec {
            it_interval: Timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: Timespec {
                tv_sec: after.as_secs().try_into().unwrap_or(i64::MAX),
                // Under a billion, which an `i32` holds, and so every target's nanoseconds.
                tv_nsec: i32::try_from(after.subsec_nanos()).unwrap_or(999_999_999).into(),
            },
        };
        timerfd_settime(timer, TimerfdTimerFlags::empty(), &value)?;
        Ok(())
    }
}
