//! Corten's time: [`sleep`], [`sleep_until`], [`timeout`], [`timeout_at`], [`interval`] and
//! [`interval_at`], on Tokio's [`Instant`], for an app's own waits. Each has the signature of
//! Tokio's function of that name, and its type the methods of Tokio's, but for the error a timeout
//! gives: [`Elapsed`] is Corten's own, since Tokio's cannot be made outside Tokio.
//!
//! Anywhere Tokio's timer works these do too, and off a per-core worker they are Tokio's. On a
//! [per-core worker](crate::App::per_core) on Linux they are the worker's own. The timers Corten
//! keeps for a connection (its deadlines, its send and body-read timeouts, its event-stream
//! keep-alive) stay on Tokio's timer everywhere: they need no finer time than Tokio's, and a
//! worker's queue would cost every request they guard (`docs/design/088-worker-timer.md`).
//!
//! Tokio's timer counts whole milliseconds: it rounds a deadline up to the next one. On Linux and
//! wherever else the kernel's wait counts them too, a runtime with nothing to run then sleeps whole
//! milliseconds counted from the one it went idle in, so a wait ends about a millisecond late, and
//! on a busy runtime all the waits due in one millisecond end at once and then run one after
//! another. A worker keeps its waits in
//! a queue, started at its first wait, and ends the due ones each time it is about to wait for I/O
//! and each time it wakes;
//! while it is idle a kernel timer (a Linux `timerfd` its I/O driver reads with its sockets) ends
//! the wait for I/O at the earliest deadline, no sooner than 0.1 ms ahead, rounded up to the next
//! 0.05 ms step every worker shares, so waits due within one step end in one wake. On an idle
//! worker the timer goes off at most 0.15 ms after a deadline (the 0.1 ms grain and the 0.05 ms
//! step), and the wait ends as soon after that as the kernel wakes the worker; that bound is what
//! the grain and step imply, not a reading. A busy worker runs no park hooks: it
//! checks its I/O, and so its timer, between runs of up to 61 tasks. Once it has gone a millisecond
//! without looking at its queue, a wait being queued has it look, so there a wait ends up to about
//! a millisecond late and then waits for its task's turn, as long as the tasks queued ahead take.
//!
//! A wait made for a duration reads the clock once, for its deadline; queueing and ending it read
//! none. A worker's queue reads the clock at each look, and as a wait is queued or moved only when the
//! timer has to be set sooner for it. So a wait whose deadline has passed by its first poll ends at
//! that poll when the queue knows the time has passed (by its own last reading, or the one this
//! thread took for a deadline), and otherwise at the queue's next look: the timer is then set for
//! a step no later than the one that deadline falls in, or has gone off already.
//!
//! On a clock that is not paused, a wait never ends before its deadline. Off a worker these are
//! Tokio's, so a test that pauses Tokio's clock, which runs off a worker, sees them follow it. On a
//! worker whose runtime's clock is paused, the worker's queue still reads the system's clock, and
//! a wait made there for a duration counts it on that clock, as an interval's start,
//! `reset_immediately` and `is_elapsed` read it; so a wait there can end before the paused clock
//! reaches its deadline, and also long after it: Tokio's auto-advance and `advance` do not see the
//! queue, so moving the paused clock past a deadline does not end the wait, which ends when the
//! system's clock reaches it. A wait polled away from the worker it was made on is Tokio's from
//! then on, and must be polled on a thread with a Tokio runtime: polled first off any runtime, it
//! panics, as a Tokio wait made there would.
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

/// How long a worker goes without looking at its queue before a wait being queued has it look. A
/// worker looks each time it parks and each time it wakes, so one that has not for this long has
/// been busy that long, and checks its timer only between runs of tasks: the waits due meanwhile
/// would end behind every task already waiting to run. Tokio's timer, too, ends a busy runtime's
/// waits a millisecond's worth at a time.
#[cfg(target_os = "linux")]
const BUSY: Duration = Duration::from_millis(1);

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
    interval_at(now(), period)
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
        let now = now();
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
        self.reset_at(now());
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
    let now = now();
    now.checked_add(duration).unwrap_or_else(|| now + FAR)
}

/// The clock a deadline is counted on and held against, which a worker's queue is told
/// (`read_for_a_deadline`). On a worker it is the system's: Tokio's, paused, can be ahead of it.
fn now() -> Instant {
    let now = if worker::here() { Instant::from_std(std::time::Instant::now()) } else { Instant::now() };
    worker::read_for_a_deadline(now.into_std());
    now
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
            State::Queued { deadline, .. } => now() >= *deadline,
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
                    match worker::Entry::insert(deadline.into_std(), cx.waker()) {
                        worker::Queued::Here(entry) => {
                            // The queue has this poll's waker: nothing more to look at.
                            state.as_mut().project_replace(State::Queued { entry, deadline });
                            return Poll::Pending;
                        }
                        worker::Queued::Due => State::Done { deadline },
                        worker::Queued::Elsewhere => State::Tokio { sleep: tokio::time::sleep_until(deadline) },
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
/// PROTOTYPE (`host.rs`): this thread's loop waits for its queue itself. `waker` ends that wait.
#[cfg(all(target_os = "linux", tokio_unstable, feature = "io-uring"))]
pub(crate) fn on_hosted_thread(runtime: &tokio::runtime::Handle, waker: std::task::Waker) -> Hosted {
    worker::host(waker);
    worker::mark(runtime.id());
    Hosted
}

/// Ends the thread's queue when dropped, as the end of a runtime's backstop task does elsewhere.
#[cfg(all(target_os = "linux", tokio_unstable, feature = "io-uring"))]
pub(crate) struct Hosted;

#[cfg(all(target_os = "linux", tokio_unstable, feature = "io-uring"))]
impl Drop for Hosted {
    fn drop(&mut self) {
        worker::unhost();
    }
}

/// Ends the waits that are due. Called inside a tick.
#[cfg(all(target_os = "linux", tokio_unstable, feature = "io-uring"))]
pub(crate) fn host_look() {
    crate::later::waits();
    worker::park();
}

/// How long the loop may wait for this thread's next wait: `None` when nothing waits.
#[cfg(all(target_os = "linux", tokio_unstable, feature = "io-uring"))]
pub(crate) fn host_next() -> Option<Duration> {
    worker::host_next()
}

pub(crate) fn worker_hooks(builder: &mut tokio::runtime::Builder) -> &mut tokio::runtime::Builder {
    #[cfg(target_os = "linux")]
    builder.on_thread_park(|| {
        crate::later::waits();
        worker::park();
    }).on_thread_unpark(worker::unpark);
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

/// How many times this thread's queues have read the clock.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn clock_reads_here() -> u64 {
    worker::clock_reads_here()
}

/// The waits this thread's queue holds by the step they are due by, and those it holds in its
/// heap, further off.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn filed_here() -> (usize, usize) {
    worker::filed_here()
}

/// Off Linux a worker has no timer of its own: every wait is Tokio's.
#[cfg(not(target_os = "linux"))]
mod worker {
    use std::task::{Context, Poll, Waker};
    use std::time::Instant;

    pub(super) enum Entry {}

    // Off Linux nothing is queued, so nothing is found due either.
    #[allow(dead_code)]
    pub(super) enum Queued {
        Here(Entry),
        Due,
        Elsewhere,
    }

    impl Entry {
        pub(super) fn insert(_: Instant, _: &Waker) -> Queued {
            Queued::Elsewhere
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

    pub(super) fn read_for_a_deadline(_: Instant) {}

    pub(super) fn mark(_: tokio::runtime::Id) {}
}

#[cfg(target_os = "linux")]
mod worker {
    use super::{BUSY, GRAIN, STEP};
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
        /// The clock as this thread last read it for a deadline (`read_for_a_deadline`).
        static LATEST: Cell<Option<Instant>> = const { Cell::new(None) };
        /// PROTOTYPE: what ends the wait of the loop that runs on this thread and is its queue's timer.
        static HOST: RefCell<Option<Waker>> = const { RefCell::new(None) };
    }

    #[cfg(all(tokio_unstable, feature = "io-uring"))]
    pub(super) fn host(waker: Waker) {
        HOST.set(Some(waker));
    }

    /// The loop has ended: what still waits is woken to go on with Tokio's timer, and the queue
    /// leaves `AWAY`.
    #[cfg(all(tokio_unstable, feature = "io-uring"))]
    pub(super) fn unhost() {
        let _ = HOST.try_with(|host| host.take());
        let mut wakers = Vec::new();
        let _ = QUEUE.try_with(|slot| {
            if let Some(queue) = slot.try_borrow_mut().ok().and_then(|mut slot| slot.take()) {
                let _ = queue.close(&mut wakers);
            }
        });
        wakers.into_iter().for_each(Waker::wake);
    }

    #[cfg(all(tokio_unstable, feature = "io-uring"))]
    pub(super) fn host_next() -> Option<Duration> {
        QUEUE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let queue = slot.as_mut()?;
            if queue.away.load(Relaxed) {
                return Some(Duration::ZERO);
            }
            if queue.waiting == 0 {
                queue.armed = None;
                return None;
            }
            let now = queue.now();
            let next = queue.next()?;
            if next <= now / STEP_NS {
                return Some(Duration::ZERO);
            }
            let at = next.max(grain(now));
            queue.armed = Some(at);
            Some(Duration::from_nanos(at * STEP_NS - now))
        })
    }

    #[cfg(test)]
    thread_local! {
        static QUEUED: Cell<u64> = const { Cell::new(0) };
        static SETS: Cell<u64> = const { Cell::new(0) };
        static FAIL_SET: Cell<bool> = const { Cell::new(false) };
        static QUIET: Cell<bool> = const { Cell::new(false) };
        static BACKSTOPS: Cell<usize> = const { Cell::new(0) };
        static LET_GOES: Cell<u64> = const { Cell::new(0) };
        static READS: Cell<u64> = const { Cell::new(0) };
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
        (QUEUED.get(), QUEUE.with(|queue| queue.borrow().as_ref().map_or(0, |queue| queue.waiting)))
    }

    #[cfg(test)]
    pub(super) fn clock_reads_here() -> u64 {
        READS.get()
    }

    /// The waits this thread's queue holds by their step, and those it holds in its heap.
    #[cfg(test)]
    pub(super) fn filed_here() -> (usize, usize) {
        QUEUE.with(|queue| queue.borrow().as_ref().map_or((0, 0), |queue| (queue.waiting - queue.far.len(), queue.far.len())))
    }

    #[cfg(test)]
    pub(super) fn started_here() -> bool {
        QUEUE.with(|queue| queue.borrow().is_some())
    }

    #[cfg(test)]
    pub(super) fn armed_here() -> Option<Instant> {
        QUEUE.with(|queue| {
            queue.borrow().as_ref().and_then(|queue| Some(queue.start + Duration::from_nanos(queue.armed? * STEP_NS)))
        })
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
    #[cfg(test)]
    pub(super) fn step_after(start: Instant, at: Instant) -> Instant {
        start + Duration::from_nanos(since(start, at).div_ceil(STEP_NS) * STEP_NS)
    }

    const STEP_NS: u64 = STEP.as_nanos() as u64;
    const GRAIN_NS: u64 = GRAIN.as_nanos() as u64;
    const BUSY_NS: u64 = BUSY.as_nanos() as u64;

    /// `at` in nanoseconds from `start`, which is how a queue keeps time: zero before `start`, and
    /// at most a step under what a `u64` holds, so the step after it is a `u64` of nanoseconds too.
    fn since(start: Instant, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(start).as_nanos()).unwrap_or(u64::MAX).min(u64::MAX - STEP_NS)
    }

    /// The step a timer set at `now` may go off at soonest: `GRAIN` on, rounded up.
    fn grain(now: u64) -> u64 {
        now.saturating_add(GRAIN_NS).min(u64::MAX - STEP_NS).div_ceil(STEP_NS)
    }

    /// How many steps ahead of its cursor a queue keeps waits by their step: 204.8 ms. A wait
    /// further off than that waits in the queue's heap until it is this close.
    const NEAR: usize = 64 * 64;

    /// No place: an empty step, and what marks a wait in the heap.
    const NONE: u32 = u32::MAX;

    /// When the steps every worker's timer goes off on are counted from.
    static START: OnceLock<Instant> = OnceLock::new();

    pub(super) fn here() -> bool {
        ON_WORKER.get()
    }

    /// Keeps a reading of the system's clock this thread took for a deadline: a lower bound of
    /// the time from then on, which the queue takes as a wait is queued (`Queue::insert`).
    pub(super) fn read_for_a_deadline(now: Instant) {
        LATEST.set(Some(now));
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

    /// What became of a wait given to this thread's queue.
    pub(super) enum Queued {
        Here(Entry),
        /// Its deadline has passed: it was not queued.
        Due,
        /// This thread has no queue for it: Tokio's timer.
        Elsewhere,
    }

    impl Entry {
        pub(super) fn insert(deadline: Instant, waker: &Waker) -> Queued {
            insert(deadline, waker)
        }

        /// `None` when the wait is polled away from its queue's thread.
        pub(super) fn poll(&mut self, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
            let polled = poll(self.0, deadline, cx);
            if polled == Some(Poll::Ready(())) {
                // Out of the queue: dropping the entry has nothing to take out.
                self.0.queue = 0;
            }
            polled
        }

        /// Moves the wait to `deadline`, keeping the waker it had; `false` if this thread's queue
        /// does not hold it.
        pub(super) fn reset(&mut self, deadline: Instant) -> bool {
            reset(self.0, deadline)
        }
    }

    impl Drop for Entry {
        fn drop(&mut self) {
            if self.0.queue != 0 {
                remove(self.0);
            }
        }
    }

    /// A queued wait: its queue (never zero, which marks an entry whose wait has ended), place
    /// and the place's generation when it was queued. A `u64` of generations does not wrap: a key
    /// held across them all cannot name a later wait.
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
        /// The wait's deadline (`since`), while the place is taken.
        at: u64,
        /// While the place is taken, where the wait is. Filed by its step, these are the places
        /// before and after it in the step's ring of waits, itself when it is alone there. In
        /// the heap, `after` is `NONE` and `before` is its slot there.
        before: u32,
        after: u32,
    }

    /// A worker's waits. A wait dropped or moved on the worker's thread leaves at once; one
    /// dropped, polled or reset on another thread stays until the worker lets go of it (`AWAY`).
    ///
    /// A wait due within `NEAR` steps of `cursor` is filed by the step it is due by, the step
    /// its timer would go off at: queued, dropped and ended in a few instructions however many
    /// wait, and a step's waits end together. One further off waits in a heap, as every wait
    /// did until this was written, and is filed by its step once a look finds it that close.
    struct Queue {
        id: u64,
        places: Vec<Place>,
        free: Vec<u32>,
        /// The waits filed by step: slot `step % NEAR` has the first place of that step's ring,
        /// or `NONE`. Every such wait is due by a step from `cursor` to `NEAR` short of it on,
        /// so no two steps with waits share a slot.
        near: Box<[u32]>,
        /// A bit for each slot of `near` that has waits, and in `words` a bit for each of these
        /// that is not zero: the next step with waits is found in two looks.
        filled: [u64; NEAR / 64],
        words: u64,
        /// The waits further off, soonest first: each one's deadline and place.
        far: Vec<(u64, u32)>,
        /// The first step not yet wholly past at the last look: no wait is filed under an
        /// earlier one, and one due sooner is filed under this.
        cursor: u64,
        /// The clock as last read (`since`): it is no earlier than this now.
        seen: u64,
        /// When the queue last looked for due waits (`since`).
        looked: u64,
        /// Kept for the wakers of the waits a look ends as a wait is queued, so that look
        /// allocates nothing.
        spare: Vec<Waker>,
        /// How many waits are waiting, by step or in the heap.
        waiting: usize,
        /// `None` where the thread's loop waits for the queue itself (`HOST`).
        timer: Option<Arc<AsyncFd<OwnedFd>>>,
        /// The step the timer is set to go off at, `None` when it is not set.
        armed: Option<u64>,
        /// The steps' start, read once from `START`.
        start: Instant,
        /// The timer could not be set: the queue gives its waits to Tokio's timer and ends.
        failed: bool,
        /// Set while `AWAY` holds one of this queue's waits (`Running::away`).
        away: Arc<AtomicBool>,
    }

    fn insert(deadline: Instant, waker: &Waker) -> Queued {
        if !ON_WORKER.get() {
            return Queued::Elsewhere;
        }
        let mut gone = Vec::new();
        let queued = QUEUE.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else { return Queued::Elsewhere };
            if slot.is_none() && read() >= deadline {
                // A wait that is over starts no queue.
                return Queued::Due;
            }
            let Some(queue) = start_in(&mut slot) else { return Queued::Elsewhere };
            let Some(key) = queue.insert(deadline, waker, &mut gone) else { return Queued::Due };
            if queue.failed {
                end(&mut slot, &mut gone);
                return Queued::Elsewhere;
            }
            Queued::Here(Entry(key))
        });
        if gone.capacity() != 0 {
            // Woken with the queue released, and the buffer given back for the next look.
            gone.drain(..).for_each(Waker::wake);
            QUEUE.with(|slot| {
                if let Ok(mut slot) = slot.try_borrow_mut() {
                    if let Some(queue) = slot.as_mut() {
                        queue.spare = gone;
                    }
                }
            });
        }
        queued
    }

    /// The clock. A wait reads it once as it is made, for its deadline; after that the queue
    /// reads it once a look, and as a wait is queued or moved only when that wait is due before
    /// the timer is set to go off (or no timer is set), where the timer has to be set sooner.
    fn read() -> Instant {
        #[cfg(test)]
        READS.set(READS.get() + 1);
        Instant::now()
    }

    fn poll(key: Key, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            let queue = queue.as_mut().filter(|queue| queue.id == key.queue)?;
            let place = &mut queue.places[key.place as usize];
            if place.generation != key.generation {
                // The queue ended it, which it does only past the deadline (`fire`): nothing
                // else takes a wait out while its entry is on this thread to be polled. No clock
                // is read to say so again.
                debug_assert!(Instant::now() >= deadline, "a wait its queue ended is due");
                return Some(Poll::Ready(()));
            }
            if place.at <= queue.seen {
                // Due by the last reading of the clock, and no look has ended it yet.
                queue.take(key.place);
                return Some(Poll::Ready(()));
            }
            // Not known to be due: the next look ends it if it is, and wakes this waker.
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
                if queue.waiting == 0 && queue.armed.is_none() {
                    return;
                }
                let now = queue.now();
                queue.fire(now, &mut wakers);
                // A timer that had gone off by `now` reads as not set since `fire`.
                if parking || queue.armed.is_none() {
                    queue.set_for(queue.next().map(|next| next.max(grain(now))), now);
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
            // in 1.53.0; no safe constructor is left (read in 1.55.0). Here the `OwnedFd` is never
            // replaced, taken back or closed before the `AsyncFd` drops: it is behind an `Arc`, and
            // only `get_ref` reads it, which keeps the contract `register_with_interest` asks for.
            let host = HOST.with_borrow(Clone::clone);
            #[allow(deprecated)]
            let timer = match host {
                Some(_) => None,
                None => Some(Arc::new(AsyncFd::with_interest(timerfd()?, tokio::io::Interest::READABLE)?)),
            };
            let id = QUEUES.fetch_add(1, Relaxed);
            let away = Arc::new(AtomicBool::new(false));
            self::away().running.push(Running { id, backstop: host, away: away.clone() });
            if let Some(timer) = &timer {
                tokio::spawn(Backstop { id, timer: timer.clone(), waker: None });
                #[cfg(test)]
                BACKSTOPS.set(BACKSTOPS.get() + 1);
            }
            Ok(Queue {
                id,
                places: Vec::new(),
                free: Vec::new(),
                near: vec![NONE; NEAR].into_boxed_slice(),
                filled: [0; NEAR / 64],
                words: 0,
                far: Vec::new(),
                cursor: 0,
                seen: 0,
                looked: 0,
                spare: Vec::new(),
                waiting: 0,
                timer,
                armed: None,
                start: *START.get_or_init(Instant::now),
                failed: false,
                away,
            })
        }

        /// Reads the clock (`since`).
        fn now(&mut self) -> u64 {
            // The clock does not go back; `max` keeps `seen` from doing so whatever it does.
            self.seen = self.seen.max(since(self.start, read()));
            self.seen
        }

        /// Queues a wait for `deadline`, unless that has passed. The clock is read only for a
        /// wait due before the timer is set to go off, or with no timer set, since the timer is
        /// then set for it. Any other wait is due no sooner than the timer's step, so the look
        /// that step brings ends it: one already due is queued all the same when the timer is
        /// set for its own step (under `STEP` off) or has gone off with its look still to come,
        /// and ends at that look.
        ///
        /// The reading this thread last took for a deadline, as a rule this wait's own, is a
        /// lower bound of the time. By it, a queue that has not looked for `BUSY` looks now, and
        /// gives the wakers of the waits that are due in `due`: its worker has been too busy to
        /// park, and its timer is read only between runs of tasks.
        fn insert(&mut self, deadline: Instant, waker: &Waker, due: &mut Vec<Waker>) -> Option<Key> {
            let at = since(self.start, deadline);
            if let Some(read) = LATEST.get() {
                self.seen = self.seen.max(since(self.start, read));
            }
            if self.waiting != 0 && self.seen.saturating_sub(self.looked) >= BUSY_NS {
                *due = std::mem::take(&mut self.spare);
                // A timer that has gone off stays as it is: its readiness brings the backstop
                // task, which sets it for the next wait.
                self.end_due(self.seen, due);
            }
            if at <= self.seen {
                return None;
            }
            let step = at.div_ceil(STEP_NS);
            let sooner = self.armed.is_none_or(|armed| step < armed);
            if sooner {
                let now = self.now();
                if at <= now {
                    return None;
                }
                if self.waiting == 0 {
                    // Nothing is filed: the steps count from now, so a wait made after a long
                    // quiet is filed by its step and not in the heap.
                    self.cursor = self.cursor.max(now / STEP_NS + 1);
                }
            }
            let place = match self.free.pop() {
                Some(place) => place,
                None => {
                    // A `u32` of places is more waits than memory holds.
                    let place = self.places.len() as u32;
                    self.places.push(Place { generation: 0, waker: None, at: 0, before: NONE, after: NONE });
                    place
                }
            };
            let entry = &mut self.places[place as usize];
            entry.waker = Some(waker.clone());
            entry.at = at;
            let generation = entry.generation;
            self.file(place);
            self.waiting += 1;
            #[cfg(test)]
            QUEUED.set(QUEUED.get() + 1);
            if sooner {
                self.arm_sooner(step, self.seen);
            }
            Some(Key { queue: self.id, place, generation })
        }

        /// Moves a waiting wait to `deadline`; `false` if it has ended.
        fn reset(&mut self, key: Key, deadline: Instant) -> bool {
            let place = &self.places[key.place as usize];
            if place.generation != key.generation || place.waker.is_none() {
                return false;
            }
            self.unfile(key.place);
            let at = since(self.start, deadline);
            self.places[key.place as usize].at = at;
            self.file(key.place);
            let step = at.div_ceil(STEP_NS);
            if self.armed.is_none_or(|armed| step < armed) {
                let now = self.now();
                self.arm_sooner(step, now);
            }
            true
        }

        /// Takes a waiting wait out of the queue, if it is still there, giving back its waker.
        fn release(&mut self, key: Key) -> Option<Waker> {
            let place = &self.places[key.place as usize];
            if place.generation != key.generation || place.waker.is_none() {
                return None;
            }
            self.take(key.place)
        }

        /// Takes the waiting wait at `place` out of the queue and frees the place, giving back
        /// its waker.
        fn take(&mut self, place: u32) -> Option<Waker> {
            self.unfile(place);
            self.vacate(place)
        }

        /// Frees the place of a wait that is filed nowhere any more, giving back its waker.
        fn vacate(&mut self, place: u32) -> Option<Waker> {
            let entry = &mut self.places[place as usize];
            entry.generation = entry.generation.wrapping_add(1);
            self.free.push(place);
            self.waiting -= 1;
            entry.waker.take()
        }

        /// The step the wait at `place` is filed under: the one it is due by, or `cursor` for
        /// one due sooner. A wait filed under an earlier cursor's step was ended as the cursor
        /// passed it, so this is where a waiting one was filed however long ago.
        fn step_of(&self, place: u32) -> u64 {
            self.places[place as usize].at.div_ceil(STEP_NS).max(self.cursor)
        }

        /// Files the wait at `place` by its deadline: last in its step's ring, so a step's waits
        /// are woken in the order they were queued, or in the heap when it is too far off.
        fn file(&mut self, place: u32) {
            let step = self.step_of(place);
            if step - self.cursor >= NEAR as u64 {
                let slot = self.far.len();
                self.far.push((self.places[place as usize].at, place));
                self.places[place as usize].after = NONE;
                self.up(slot);
                return;
            }
            let slot = (step % NEAR as u64) as usize;
            let first = self.near[slot];
            if first == NONE {
                self.near[slot] = place;
                self.filled[slot / 64] |= 1 << (slot % 64);
                self.words |= 1 << (slot / 64);
                let entry = &mut self.places[place as usize];
                (entry.before, entry.after) = (place, place);
            } else {
                let last = std::mem::replace(&mut self.places[first as usize].before, place);
                self.places[last as usize].after = place;
                let entry = &mut self.places[place as usize];
                (entry.before, entry.after) = (last, first);
            }
        }

        /// Takes the wait at `place` out of its step's ring, or out of the heap.
        fn unfile(&mut self, place: u32) {
            let Place { before, after, .. } = self.places[place as usize];
            if after == NONE {
                let slot = before as usize;
                self.far.swap_remove(slot);
                if slot < self.far.len() {
                    let slot = self.up(slot);
                    self.down(slot);
                }
                return;
            }
            let slot = (self.step_of(place) % NEAR as u64) as usize;
            if after == place {
                self.empty(slot);
                return;
            }
            self.places[before as usize].after = after;
            self.places[after as usize].before = before;
            if self.near[slot] == place {
                self.near[slot] = after;
            }
        }

        /// Marks `slot` of `near` as having no waits.
        fn empty(&mut self, slot: usize) {
            self.near[slot] = NONE;
            self.filled[slot / 64] &= !(1 << (slot % 64));
            if self.filled[slot / 64] == 0 {
                self.words &= !(1 << (slot / 64));
            }
        }

        /// The first step, from `cursor` on, that has waits filed under it.
        fn next_near(&self) -> Option<u64> {
            let from = (self.cursor % NEAR as u64) as usize;
            let (word, bit) = (from / 64, from % 64);
            let rest = self.filled[word] & (!0 << bit);
            let slot = if rest != 0 {
                word * 64 + rest.trailing_zeros() as usize
            } else {
                // The words after this one, then round to those before it and to this one's
                // slots before `from`: steps `NEAR` short of the cursor's slot on at most.
                let after = self.words & (!0 << word << 1);
                let round = if after != 0 { after } else { self.words };
                if round == 0 {
                    return None;
                }
                let word = round.trailing_zeros() as usize;
                word * 64 + self.filled[word].trailing_zeros() as usize
            };
            Some(self.cursor + ((slot + NEAR - from) % NEAR) as u64)
        }

        /// The step the soonest wait is due by. Every wait in the heap is due after every one
        /// filed by step: it was `NEAR` steps or more from the cursor of the last look, and a
        /// wait is filed by step only short of that.
        fn next(&self) -> Option<u64> {
            self.next_near().or_else(|| self.far.first().map(|&(at, _)| at.div_ceil(STEP_NS)))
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

        /// Sets the timer sooner for a wait queued for `step`, unless it is already set for no
        /// later than that step, or has gone off and its waits have not been ended yet: setting
        /// it then would clear the readiness the worker has not read, and the backstop would not
        /// wake. Whatever ends those waits sets it again.
        fn arm_sooner(&mut self, step: u64, now: u64) {
            let at = step.max(grain(now));
            // `at` is after `now`, so a timer that has gone off is set no later.
            if self.armed.is_some_and(|armed| armed <= at) {
                return;
            }
            self.set_for(Some(at), now);
        }

        /// Sets the timer for the step `at`, or clears it, unless it is so already. Only once the
        /// waits due by `now` have been ended.
        fn set_for(&mut self, at: Option<u64>, now: u64) {
            if self.armed == at || (at.is_none() && self.armed.is_some_and(|armed| armed <= now / STEP_NS)) {
                // A timer that has gone off is not set again to be cleared: it will not go off.
                self.armed = at;
                return;
            }
            let Some(timer) = &self.timer else {
                self.armed = at;
                return;
            };
            let after = at.map_or(Duration::ZERO, |at| Duration::from_nanos((at * STEP_NS).saturating_sub(now).max(1)));
            match set(timer.get_ref(), after) {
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

        /// Takes the wakers of the waits due by `now`, soonest step first. A timer that has gone
        /// off by `now` reads as not set from here on, for the caller to set for the next wait.
        fn fire(&mut self, now: u64, wakers: &mut Vec<Waker>) {
            if self.armed.is_some_and(|armed| armed <= now / STEP_NS) {
                self.armed = None;
            }
            self.end_due(now, wakers);
        }

        /// Takes the wakers of the waits due by `now`, and leaves the timer as it is.
        fn end_due(&mut self, now: u64, wakers: &mut Vec<Waker>) {
            self.looked = now;
            // The last step wholly past: every wait filed under it or an earlier one is due.
            let past = now / STEP_NS;
            while let Some(step) = self.next_near().filter(|&step| step <= past) {
                let slot = (step % NEAR as u64) as usize;
                let first = self.near[slot];
                self.empty(slot);
                let mut place = first;
                loop {
                    let after = self.places[place as usize].after;
                    if let Some(waker) = self.vacate(place) {
                        wakers.push(waker);
                    }
                    if after == first {
                        break;
                    }
                    place = after;
                }
            }
            self.cursor = self.cursor.max(past + 1);
            // The heap's waits that have come within `NEAR` steps are filed by step: a step
            // under the cursor's when due already.
            while let Some(&(at, place)) = self.far.first() {
                if at.div_ceil(STEP_NS).max(self.cursor) - self.cursor >= NEAR as u64 {
                    break;
                }
                self.unfile(place);
                self.file(place);
            }
            // The step under way, where a wait due sooner is filed too: those of its waits
            // whose own deadline has passed. `last` is where its ring ends as the walk starts.
            let mut place = self.near[(self.cursor % NEAR as u64) as usize];
            if place != NONE {
                let last = self.places[place as usize].before;
                loop {
                    let Place { at, after, .. } = self.places[place as usize];
                    if at <= now {
                        wakers.extend(self.take(place));
                    }
                    if place == last {
                        break;
                    }
                    place = after;
                }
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

        /// Moves the heap's wait at `slot` toward the top while it is due sooner than its parent;
        /// where it ends up.
        fn up(&mut self, mut slot: usize) -> usize {
            while slot > 0 {
                let parent = (slot - 1) / 2;
                if self.far[parent].0 <= self.far[slot].0 {
                    break;
                }
                self.swap(slot, parent);
                slot = parent;
            }
            // A `u32` of places is more waits than memory holds, so of slots too.
            self.places[self.far[slot].1 as usize].before = slot as u32;
            slot
        }

        /// Moves the heap's wait at `slot` toward the bottom while a child is due sooner.
        fn down(&mut self, mut slot: usize) {
            loop {
                let left = 2 * slot + 1;
                let sooner =
                    [left, left + 1].into_iter().filter(|&child| child < self.far.len()).min_by_key(|&child| self.far[child].0);
                match sooner {
                    Some(child) if self.far[child].0 < self.far[slot].0 => {
                        self.swap(slot, child);
                        slot = child;
                    }
                    _ => break,
                }
            }
            self.places[self.far[slot].1 as usize].before = slot as u32;
        }

        fn swap(&mut self, a: usize, b: usize) {
            self.far.swap(a, b);
            self.places[self.far[a].1 as usize].before = a as u32;
            self.places[self.far[b].1 as usize].before = b as u32;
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
                    let now = queue.now();
                    queue.fire(now, &mut wakers);
                    if !wakers.is_empty() || queue.armed.is_none() {
                        // The timer went off and no park hook ended its waits (the worker is busy,
                        // and checks its I/O only between runs of tasks), or it went off with
                        // nothing due: set it for the next wait.
                        queue.set_for(queue.next().map(|next| next.max(grain(now))), now);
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

    /// A queue for a test to drive with made-up times: in no thread's slot, so nothing looks at
    /// it but the test, its timer never set and its clock never read. Times are nanoseconds from
    /// its start, as a queue keeps them (`since`).
    #[cfg(test)]
    pub(crate) struct Driven(Queue);

    #[cfg(test)]
    impl Driven {
        /// Under a Tokio runtime, which the queue's `timerfd` is registered with.
        pub(crate) fn start() -> Driven {
            Driven(Queue::start().expect("a timerfd"))
        }

        /// Files a wait due at `at` in a place of its own, as `Queue::insert` does: its place.
        pub(crate) fn file(&mut self, at: u64, waker: &Waker) -> u32 {
            let place = self.0.places.len() as u32;
            self.0.places.push(Place { generation: 0, waker: Some(waker.clone()), at, before: NONE, after: NONE });
            self.0.file(place);
            self.0.waiting += 1;
            place
        }

        /// Takes the wait at `place` out, as dropping it does (`Queue::take`): `false` if it had
        /// ended or been taken out already.
        pub(crate) fn cancel(&mut self, place: u32) -> bool {
            self.0.places[place as usize].waker.is_some() && self.0.take(place).is_some()
        }

        /// A look at `now` (`Queue::end_due`), which wakes the waits it ends in the order it
        /// ends them.
        pub(crate) fn look(&mut self, now: u64) {
            let mut wakers = Vec::new();
            self.0.end_due(now, &mut wakers);
            wakers.into_iter().for_each(Waker::wake);
        }

        /// The step the soonest wait is due by (`Queue::next`).
        pub(crate) fn next(&self) -> Option<u64> {
            self.0.next()
        }

        /// The waits filed by their step, and those in the heap.
        pub(crate) fn filed(&self) -> (usize, usize) {
            (self.0.waiting - self.0.far.len(), self.0.far.len())
        }

        /// Ends the queue, so other threads stop looking for it.
        pub(crate) fn close(self) {
            let mut wakers = Vec::new();
            let backstop = self.0.close(&mut wakers);
            backstop.into_iter().for_each(Waker::wake);
        }
    }
}

/// A worker's queue for a test to drive with made-up times (`tests/time.rs`).
#[cfg(all(test, target_os = "linux"))]
pub(crate) use worker::Driven;
