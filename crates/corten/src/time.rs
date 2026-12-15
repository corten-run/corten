//! Corten's time: [`sleep`], [`sleep_until`], [`timeout`], [`timeout_at`], [`interval`] and
//! [`interval_at`], on Tokio's [`Instant`], for an app's own waits.
//!
//! Anywhere Tokio's timer works these do too, and off a per-core worker they are Tokio's. On a
//! [per-core worker](crate::App::per_core) on Linux they are the worker's own, as are the timers
//! Corten keeps for a connection there (its deadlines, its send and body-read timeouts, its
//! event-stream keep-alive). Tokio's timer counts whole milliseconds: it rounds a deadline up to
//! the next one, and a runtime with nothing to run sleeps whole milliseconds counted from the one
//! it went idle in, so a wait ends about a millisecond late, and on a busy runtime all the waits
//! due in one millisecond end at once and then run one after another. A worker keeps its waits in
//! a queue and ends the due ones each time it is about to wait for I/O and each time it wakes;
//! while it is idle a kernel timer (a Linux `timerfd` its I/O driver reads with its sockets) ends
//! the wait for I/O at the earliest deadline, no sooner than 0.1 ms ahead, so deadlines that close
//! end in one wake. A wait ends within about 0.1 ms of its deadline on an idle worker; on a busy
//! one, when the worker next checks its I/O, as Tokio's timer would.
//!
//! A wait never ends before its deadline. Under Tokio's paused test clock these are Tokio's.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

pub use tokio::time::Instant;

/// How close two deadlines must be to end in one wake of an idle worker: its timer is never set
/// for less than this ahead, so it wakes the worker at most 10,000 times a second.
#[cfg(target_os = "linux")]
const GRAIN: Duration = Duration::from_micros(100);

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
/// As `tokio::time::sleep` does, off a per-core worker on a runtime with no timer.
#[track_caller]
pub fn sleep(duration: Duration) -> Sleep {
    sleep_until(after(duration))
}

/// Waits until `deadline`. See [`sleep`].
#[track_caller]
pub fn sleep_until(deadline: Instant) -> Sleep {
    let state = if worker::here() && !crate::exp::internal_tokio() {
        State::New { deadline }
    } else {
        State::Tokio { sleep: tokio::time::sleep_until(deadline) }
    };
    Sleep { state }
}

/// EXPERIMENT: the worker's own whatever `CORTEN_EXP_INTERNAL` says.
pub(crate) fn sleep_own(duration: Duration) -> Sleep {
    let deadline = after(duration);
    let state = if worker::here() { State::New { deadline } } else { State::Tokio { sleep: tokio::time::sleep_until(deadline) } };
    Sleep { state }
}

/// EXPERIMENT: a timeout on `sleep_own`.
pub(crate) fn timeout_own<F: Future>(duration: Duration, future: F) -> Timeout<F> {
    Timeout { future, sleep: sleep_own(duration) }
}

/// EXPERIMENT: the park hooks' work, for `crate::exp`'s hooks.
pub(crate) fn end_due() {
    #[cfg(target_os = "linux")]
    worker::end_due();
}

/// EXPERIMENT: sets the worker's timer for Tokio's next millisecond.
pub(crate) fn tick_arm() {
    #[cfg(target_os = "linux")]
    worker::tick_arm();
}

/// EXPERIMENT: where Tokio's clock on this worker starts, just after its runtime is built.
pub(crate) fn set_origin() {
    #[cfg(target_os = "linux")]
    worker::ORIGIN.set(Some(std::time::Instant::now()));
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
pub fn timeout<F: Future>(duration: Duration, future: F) -> Timeout<F> {
    timeout_at(after(duration), future)
}

/// Runs `future` until `deadline` at most. See [`timeout`].
#[track_caller]
pub fn timeout_at<F: Future>(deadline: Instant, future: F) -> Timeout<F> {
    Timeout { future, sleep: sleep_until(deadline) }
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
                MissedTickBehavior::Delay => now + self.period,
                MissedTickBehavior::Skip => {
                    let behind = (now - due).as_nanos() % self.period.as_nanos();
                    now + self.period - Duration::from_nanos(behind.try_into().unwrap_or(u64::MAX))
                }
                // Burst, and any Tokio adds later.
                _ => due.checked_add(self.period).unwrap_or_else(|| now + FAR),
            }
        } else {
            due.checked_add(self.period).unwrap_or_else(|| now + FAR)
        };
        self.sleep.as_mut().reset(next);
        Poll::Ready(due)
    }

    /// Starts again: the next tick is one period from now.
    pub fn reset(&mut self) {
        self.reset_at(after(self.period));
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

    /// Whether the deadline has passed.
    pub fn is_elapsed(&self) -> bool {
        match &self.state {
            State::Done { .. } => true,
            State::Tokio { sleep } => sleep.is_elapsed(),
            State::New { deadline } | State::Queued { deadline, .. } => Instant::now() >= *deadline,
        }
    }

    /// Moves the deadline, earlier or later, even after it has passed. As with Tokio's, the task
    /// that last polled the wait is woken at the new deadline without polling it again first,
    /// unless the wait had ended.
    pub fn reset(self: Pin<&mut Self>, deadline: Instant) {
        let mut state = self.project().state;
        match state.as_mut().project() {
            Now::Tokio { sleep } => sleep.reset(deadline),
            Now::Queued { entry, deadline: queued } => {
                if entry.reset(deadline.into_std()) {
                    *queued = deadline;
                } else {
                    // Not this thread's queue: Tokio's timer once it is next polled.
                    state.as_mut().project_replace(State::New { deadline });
                }
            }
            Now::New { .. } | Now::Done { .. } => {
                state.as_mut().project_replace(State::New { deadline });
            }
        }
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
        loop {
            let next = match state.as_mut().project() {
                Now::Done { .. } => return Poll::Ready(()),
                Now::Tokio { sleep } => return sleep.poll(cx),
                Now::Queued { entry, deadline } => match entry.poll(deadline.into_std(), cx) {
                    Some(Poll::Ready(())) => State::Done { deadline: *deadline },
                    Some(Poll::Pending) => return Poll::Pending,
                    // Moved off its worker: Tokio's timer from here on. The worker's queue frees
                    // its place when the deadline passes.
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

    /// The future it runs, to take back once the time has run out.
    pub fn into_inner(self) -> F {
        self.future
    }
}

impl<F: Future> Future for Timeout<F> {
    type Output = Result<F::Output, Elapsed>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        if let Poll::Ready(output) = this.future.poll(cx) {
            return Poll::Ready(Ok(output));
        }
        this.sleep.poll(cx).map(|()| Err(Elapsed(())))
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

/// Marks the calling thread as a per-core worker's: waits made there are queued there.
pub(crate) fn on_worker_thread() {
    worker::mark();
}

/// A per-core worker's runtime: ends its due waits as it is about to wait for I/O and as it
/// wakes. Elsewhere it does nothing.
pub(crate) fn worker_hooks(builder: &mut tokio::runtime::Builder) -> &mut tokio::runtime::Builder {
    #[cfg(target_os = "linux")]
    builder.on_thread_park(worker::end_due).on_thread_unpark(worker::end_due);
    builder
}

/// The waits queued on this thread so far, and those in its queue now.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn queued_here() -> (u64, usize) {
    worker::queued_here()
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

    pub(super) fn mark() {}
}

#[cfg(target_os = "linux")]
mod worker {
    use super::GRAIN;
    use std::cell::{Cell, RefCell};
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    use std::future::Future;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::pin::Pin;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::sync::Arc;
    use std::task::{Context, Poll, Waker};
    use std::time::{Duration, Instant};
    use tokio::io::unix::AsyncFd;

    thread_local! {
        static ON_WORKER: Cell<bool> = const { Cell::new(false) };
        static QUEUE: RefCell<Option<Queue>> = const { RefCell::new(None) };
        pub(super) static ORIGIN: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    /// EXPERIMENT: sets the timer for Tokio's next millisecond on this worker, starting the queue.
    pub(super) fn tick_arm() {
        let Some(origin) = ORIGIN.get() else { return };
        let _ = QUEUE.try_with(|queue| {
            let Ok(mut queue) = queue.try_borrow_mut() else { return };
            if queue.is_none() {
                if tokio::runtime::Handle::try_current().is_err() {
                    return;
                }
                match Queue::start() {
                    Ok(started) => *queue = Some(started),
                    Err(_) => return,
                }
            }
            let Some(queue) = queue.as_mut() else { return };
            let now = Instant::now();
            let ms = u64::try_from(now.saturating_duration_since(origin).as_millis()).unwrap_or(u64::MAX - 1) + 1;
            let at = origin + Duration::from_millis(ms) + Duration::from_micros(20);
            if queue.armed.is_some_and(|armed| armed <= at && armed > now) {
                return;
            }
            if set(queue.timer.get_ref(), at - now).is_ok() {
                queue.armed = Some(at);
            }
        });
    }

    #[cfg(test)]
    thread_local! {
        static QUEUED: Cell<u64> = const { Cell::new(0) };
    }

    #[cfg(test)]
    pub(super) fn queued_here() -> (u64, usize) {
        (QUEUED.get(), QUEUE.with(|queue| queue.borrow().as_ref().map_or(0, |queue| queue.live)))
    }

    /// Tells the queues apart, so a wait polled on another thread is not looked up in its queue.
    static QUEUES: AtomicU64 = AtomicU64::new(1);

    pub(super) fn here() -> bool {
        ON_WORKER.get()
    }

    pub(super) fn mark() {
        ON_WORKER.set(true);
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

        /// Queues the wait again for `deadline` with the waker it had; `false` if this thread's
        /// queue does not hold it.
        pub(super) fn reset(&mut self, deadline: Instant) -> bool {
            match reset(self.0, deadline) {
                Some(key) => {
                    self.0 = key;
                    true
                }
                None => false,
            }
        }
    }

    impl Drop for Entry {
        fn drop(&mut self) {
            remove(self.0);
        }
    }

    /// A queued wait: its queue, place and the place's generation when it was queued.
    #[derive(Clone, Copy)]
    struct Key {
        queue: u64,
        place: u32,
        generation: u32,
    }

    struct Place {
        generation: u32,
        /// `None` while the place is free.
        waker: Option<Waker>,
    }

    struct Queue {
        id: u64,
        /// Deadlines with their place and its generation; one whose generation has moved on was
        /// dropped or ended, and is skipped.
        heap: BinaryHeap<Reverse<(Instant, u32, u32)>>,
        places: Vec<Place>,
        free: Vec<u32>,
        live: usize,
        timer: Arc<AsyncFd<OwnedFd>>,
        /// When the timer is set to go off, `None` when it is not set.
        armed: Option<Instant>,
    }

    fn insert(deadline: Instant, waker: Waker) -> Option<Key> {
        if !ON_WORKER.get() {
            return None;
        }
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            if queue.is_none() {
                // Polled on the worker's thread but outside its runtime (another executor's
                // `block_on`): no queue to start, Tokio's timer as anywhere else.
                tokio::runtime::Handle::try_current().ok()?;
                match Queue::start() {
                    Ok(started) => *queue = Some(started),
                    Err(error) => {
                        tracing::warn!(%error, "corten: could not start a worker's timer; its waits use Tokio's");
                        ON_WORKER.set(false);
                        return None;
                    }
                }
            }
            queue.as_mut()?.insert(deadline, waker)
        })
    }

    fn poll(key: Key, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            let queue = queue.as_mut().filter(|queue| queue.id == key.queue)?;
            if Instant::now() >= deadline {
                queue.release(key);
                return Some(Poll::Ready(()));
            }
            let entry = &mut queue.places[key.place as usize];
            if entry.generation != key.generation {
                // Ended by a queue that is gone, yet not due: Tokio's timer from here on.
                return None;
            }
            match &mut entry.waker {
                Some(waker) if waker.will_wake(cx.waker()) => {}
                waker => *waker = Some(cx.waker().clone()),
            }
            Some(Poll::Pending)
        })
    }

    fn reset(key: Key, deadline: Instant) -> Option<Key> {
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            let queue = queue.as_mut().filter(|queue| queue.id == key.queue)?;
            let waker = queue.places[key.place as usize]
                .waker
                .clone()
                .filter(|_| queue.places[key.place as usize].generation == key.generation)?;
            queue.release(key);
            queue.insert(deadline, waker)
        })
    }

    fn remove(key: Key) {
        let _ = QUEUE.try_with(|queue| {
            if let Ok(mut queue) = queue.try_borrow_mut() {
                if let Some(queue) = queue.as_mut().filter(|queue| queue.id == key.queue) {
                    queue.release(key);
                }
            }
        });
    }

    /// The worker's park hooks: ends the waits that are due and sets the timer for the next.
    pub(super) fn end_due() {
        let mut wakers = Vec::new();
        let _ = QUEUE.try_with(|queue| {
            if let Ok(mut queue) = queue.try_borrow_mut() {
                if let Some(queue) = queue.as_mut().filter(|queue| !queue.heap.is_empty()) {
                    queue.fire(Instant::now(), &mut wakers);
                }
            }
        });
        // Woken with the queue released: a wake that polls in place cannot find it borrowed.
        wakers.into_iter().for_each(Waker::wake);
    }

    impl Queue {
        fn start() -> io::Result<Queue> {
            // Deprecated in Tokio 1.53.3 for a type whose descriptor can change under it; an
            // `OwnedFd` cannot. Its replacement, `register_with_interest`, is not in 1.47.
            #[allow(deprecated)]
            let timer = Arc::new(AsyncFd::with_interest(timerfd()?, tokio::io::Interest::READABLE)?);
            tokio::spawn(Backstop { timer: timer.clone() });
            Ok(Queue {
                id: QUEUES.fetch_add(1, Relaxed),
                heap: BinaryHeap::new(),
                places: Vec::new(),
                free: Vec::new(),
                live: 0,
                timer,
                armed: None,
            })
        }

        fn insert(&mut self, deadline: Instant, waker: Waker) -> Option<Key> {
            let place = match self.free.pop() {
                Some(place) => place,
                None => {
                    let place = u32::try_from(self.places.len()).ok()?;
                    self.places.push(Place { generation: 0, waker: None });
                    place
                }
            };
            let entry = &mut self.places[place as usize];
            entry.waker = Some(waker);
            let generation = entry.generation;
            self.heap.push(Reverse((deadline, place, generation)));
            self.live += 1;
            #[cfg(test)]
            QUEUED.set(QUEUED.get() + 1);
            self.arm(deadline, Instant::now());
            Some(Key { queue: self.id, place, generation })
        }

        /// Frees the wait's place, if it still has it.
        fn release(&mut self, key: Key) {
            let entry = &mut self.places[key.place as usize];
            if entry.generation != key.generation || entry.waker.is_none() {
                return;
            }
            entry.waker = None;
            entry.generation = entry.generation.wrapping_add(1);
            self.free.push(key.place);
            self.live -= 1;
            // Waits dropped long before their deadline stay in the heap until it: drop them in
            // one pass once they are most of it.
            if self.heap.len() > 2 * self.live + 1024 {
                let places = &self.places;
                self.heap.retain(|Reverse((_, place, generation))| places[*place as usize].generation == *generation);
            }
        }

        /// Sets the timer for `next`, or for one grain from `now` if `next` is sooner, unless it
        /// is already set for no later than that, or has gone off and its waits have not been
        /// ended yet: setting it then would clear the readiness the worker has not read, and
        /// the backstop would not wake. Whatever ends those waits sets it again.
        fn arm(&mut self, next: Instant, now: Instant) {
            let at = crate::exp::grid(next.max(now + crate::exp::grain(GRAIN)));
            // `at` is after `now`, so a timer that has gone off is set no later.
            if self.armed.is_some_and(|armed| armed <= at) {
                return;
            }
            match set(self.timer.get_ref(), at - now) {
                Ok(()) => self.armed = Some(at),
                Err(error) => tracing::warn!(%error, "corten: could not set a worker's timer"),
            }
        }

        /// Takes the wakers of the waits due by `now` and sets the timer for the next.
        fn fire(&mut self, now: Instant, wakers: &mut Vec<Waker>) {
            if self.armed.is_some_and(|armed| armed <= now) {
                self.armed = None;
            }
            while let Some(&Reverse((deadline, place, generation))) = self.heap.peek() {
                let entry = &mut self.places[place as usize];
                if entry.generation != generation || entry.waker.is_none() {
                    self.heap.pop();
                    continue;
                }
                if deadline > now {
                    self.arm(deadline, now);
                    return;
                }
                self.heap.pop();
                wakers.extend(entry.waker.take());
                entry.generation = entry.generation.wrapping_add(1);
                self.free.push(place);
                self.live -= 1;
            }
        }
    }

    /// The worker's task that ends due waits while the worker is too busy to wait for I/O, which
    /// is when its park hooks run: Tokio checks I/O, and so the timer, after every 61 tasks.
    struct Backstop {
        timer: Arc<AsyncFd<OwnedFd>>,
    }

    impl Future for Backstop {
        type Output = ();

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            loop {
                match self.timer.poll_read_ready(cx) {
                    // Setting the timer again clears it; it is not read.
                    Poll::Ready(Ok(mut ready)) => ready.clear_ready(),
                    Poll::Ready(Err(error)) => {
                        tracing::warn!(%error, "corten: a worker's timer failed; its waits use Tokio's");
                        ON_WORKER.set(false);
                        return Poll::Ready(());
                    }
                    Poll::Pending => break,
                }
            }
            let mut wakers = Vec::new();
            let fired = QUEUE.with(|queue| match queue.try_borrow_mut() {
                Ok(mut queue) => {
                    if let Some(queue) = queue.as_mut() {
                        queue.fire(Instant::now(), &mut wakers);
                    }
                    true
                }
                Err(_) => false,
            });
            if !fired {
                // The queue is in use further up this thread's stack: look again next turn.
                cx.waker().wake_by_ref();
            }
            wakers.into_iter().for_each(Waker::wake);
            Poll::Pending
        }
    }

    impl Drop for Backstop {
        // The worker's runtime is ending: its waits are woken to end on Tokio's timer (or be
        // dropped with their tasks), and a new runtime on this thread starts a queue of its own.
        fn drop(&mut self) {
            let mut wakers = Vec::new();
            let _ = QUEUE.try_with(|queue| {
                if let Ok(mut queue) = queue.try_borrow_mut() {
                    if let Some(gone) = queue.take() {
                        wakers.extend(gone.places.into_iter().filter_map(|place| place.waker));
                    }
                }
            });
            wakers.into_iter().for_each(Waker::wake);
        }
    }

    fn timerfd() -> io::Result<OwnedFd> {
        // SAFETY: no pointers are passed; a non-negative result is a new descriptor of ours.
        let fd = unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `fd` was just opened and nothing else owns it.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    /// Sets the timer to go off once, `after` from now (`CLOCK_MONOTONIC`, as `Instant`).
    fn set(timer: &OwnedFd, after: Duration) -> io::Result<()> {
        let after = after.max(Duration::from_nanos(1));
        let value = libc::itimerspec {
            it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: libc::timespec {
                tv_sec: after.as_secs().try_into().unwrap_or(libc::time_t::MAX),
                tv_nsec: after.subsec_nanos().into(),
            },
        };
        // SAFETY: `timer` is an open timerfd, `value` lives across the call, and no old value
        // is asked for.
        if unsafe { libc::timerfd_settime(timer.as_raw_fd(), 0, &value, std::ptr::null_mut()) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
