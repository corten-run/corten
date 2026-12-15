//! Waits that end at their deadline: [`sleep`] and [`sleep_until`].
//!
//! Tokio's timer counts in whole milliseconds. It rounds a deadline up to the next millisecond,
//! and a runtime with nothing to run sleeps a whole number of milliseconds counted from the
//! millisecond it went idle in, so `tokio::time::sleep(10 ms)` ends about 11 ms after it began on
//! a quiet runtime. On a busy one every wait due in the same millisecond ends at once, and the
//! tasks behind them wait for each other. On a [per-core worker](crate::App::per_core), these
//! waits are the worker's own instead: it keeps them in a queue and sets a timer of the kernel's
//! (a Linux `timerfd`, read by the worker's I/O driver with its sockets) for the earliest. A wait
//! ends within 0.1 ms of its deadline on an idle worker, and when the worker next looks at its I/O
//! on a busy one. Anywhere else, on another runtime or off Linux, they are
//! `tokio::time::sleep_until`.
//!
//! A wait never ends before its deadline.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

/// How far apart a worker's timer wakes it at the closest: waits due within this of each other
/// end together. A wake costs the worker a few system calls; this bounds them to 10,000 a second.
#[cfg(target_os = "linux")]
const GRAIN: Duration = Duration::from_micros(100);

/// Waits until `duration` has passed. On a [per-core worker](crate::App::per_core) the wait ends
/// within 0.1 ms of its deadline when the worker is idle; see [the module](self).
///
/// ```
/// # tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
/// use std::time::{Duration, Instant};
/// let start = Instant::now();
/// corten::time::sleep(Duration::from_millis(10)).await;
/// assert!(start.elapsed() >= Duration::from_millis(10));
/// # });
/// ```
pub fn sleep(duration: Duration) -> Sleep {
    let now = Instant::now();
    // As Tokio does, a duration past what an `Instant` can hold is about thirty years.
    let deadline = now.checked_add(duration).unwrap_or_else(|| now + Duration::from_secs(86_400 * 365 * 30));
    sleep_until(deadline)
}

/// Waits until `deadline`. See [`sleep`].
pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep { deadline, state: State::New }
}

/// The future [`sleep`] and [`sleep_until`] return: `()` once its deadline has passed.
#[must_use = "futures do nothing unless you `.await` or poll them"]
pub struct Sleep {
    deadline: Instant,
    state: State,
}

enum State {
    /// Not polled yet.
    New,
    /// In the queue of the worker that first polled it.
    #[cfg(target_os = "linux")]
    Queued(worker::Key),
    /// Off a worker, or polled away from the worker whose queue holds it.
    Tokio(Pin<Box<tokio::time::Sleep>>),
    Done,
}

impl Sleep {
    /// When the wait ends.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Whether the deadline has passed.
    pub fn is_elapsed(&self) -> bool {
        matches!(self.state, State::Done) || Instant::now() >= self.deadline
    }
}

impl std::fmt::Debug for Sleep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sleep").field("deadline", &self.deadline).finish_non_exhaustive()
    }
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = &mut *self;
        loop {
            match &mut this.state {
                State::Done => return Poll::Ready(()),
                State::Tokio(sleep) => {
                    std::task::ready!(sleep.as_mut().poll(cx));
                    this.state = State::Done;
                    return Poll::Ready(());
                }
                #[cfg(target_os = "linux")]
                State::Queued(key) => match worker::poll(*key, this.deadline, cx) {
                    Some(Poll::Ready(())) => {
                        this.state = State::Done;
                        return Poll::Ready(());
                    }
                    Some(Poll::Pending) => return Poll::Pending,
                    // Moved off its worker: Tokio's timer from here on. The worker's queue frees
                    // its place when the deadline passes.
                    None => this.state = State::Tokio(Box::pin(tokio::time::sleep_until(this.deadline.into()))),
                },
                State::New => {
                    if Instant::now() >= this.deadline {
                        this.state = State::Done;
                        return Poll::Ready(());
                    }
                    #[cfg(target_os = "linux")]
                    if let Some(key) = worker::insert(this.deadline, cx.waker()) {
                        this.state = State::Queued(key);
                        return Poll::Pending;
                    }
                    this.state = State::Tokio(Box::pin(tokio::time::sleep_until(this.deadline.into())));
                }
            }
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let State::Queued(key) = self.state {
            worker::remove(key);
        }
    }
}

/// Marks the calling thread as a per-core worker's: [`sleep`] queues its waits there.
pub(crate) fn on_worker_thread() {
    #[cfg(target_os = "linux")]
    worker::ON_WORKER.set(true);
}

/// The waits queued on this thread so far, and those in its queue now.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn queued_here() -> (u64, usize) {
    worker::queued_here()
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
        pub(super) static ON_WORKER: Cell<bool> = const { Cell::new(false) };
        static QUEUE: RefCell<Option<Queue>> = const { RefCell::new(None) };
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

    /// A queued wait: its queue, place and the place's generation when it was queued.
    #[derive(Clone, Copy)]
    pub(super) struct Key {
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
        /// When the timer is set to go off, `None` when it is not set or has gone off.
        armed: Option<Instant>,
    }

    pub(super) fn insert(deadline: Instant, waker: &Waker) -> Option<Key> {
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
            let queue = queue.as_mut()?;
            let place = match queue.free.pop() {
                Some(place) => place,
                None => {
                    queue.places.push(Place { generation: 0, waker: None });
                    u32::try_from(queue.places.len() - 1).ok()?
                }
            };
            let entry = &mut queue.places[place as usize];
            entry.waker = Some(waker.clone());
            let generation = entry.generation;
            queue.heap.push(Reverse((deadline, place, generation)));
            queue.live += 1;
            #[cfg(test)]
            QUEUED.set(QUEUED.get() + 1);
            queue.arm(deadline, Instant::now());
            Some(Key { queue: queue.id, place, generation })
        })
    }

    /// `None` when the wait is polled away from its queue's thread.
    pub(super) fn poll(key: Key, deadline: Instant, cx: &mut Context<'_>) -> Option<Poll<()>> {
        QUEUE.with(|queue| {
            let mut queue = queue.try_borrow_mut().ok()?;
            let queue = queue.as_mut().filter(|queue| queue.id == key.queue)?;
            if Instant::now() >= deadline {
                queue.release(key);
                return Some(Poll::Ready(()));
            }
            let entry = &mut queue.places[key.place as usize];
            if entry.generation != key.generation {
                // Not due, yet its place has moved on: Tokio's timer from here on.
                return None;
            }
            match &mut entry.waker {
                Some(waker) if waker.will_wake(cx.waker()) => {}
                waker => *waker = Some(cx.waker().clone()),
            }
            Some(Poll::Pending)
        })
    }

    pub(super) fn remove(key: Key) {
        let _ = QUEUE.try_with(|queue| {
            if let Ok(mut queue) = queue.try_borrow_mut() {
                if let Some(queue) = queue.as_mut().filter(|queue| queue.id == key.queue) {
                    queue.release(key);
                }
            }
        });
    }

    impl Queue {
        fn start() -> io::Result<Queue> {
            // Deprecated in Tokio 1.53.3 for a type whose descriptor can change under it; an
            // `OwnedFd` cannot. Its replacement, `register_with_interest`, is not in 1.47.
            #[allow(deprecated)]
            let timer = Arc::new(AsyncFd::with_interest(timerfd()?, tokio::io::Interest::READABLE)?);
            tokio::spawn(Driver { timer: timer.clone() });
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
        /// is already set for no later than that.
        fn arm(&mut self, next: Instant, now: Instant) {
            let at = next.max(now + GRAIN);
            if let Some(armed) = self.armed {
                // Set no later, or gone off and not yet read: the driver sets it again.
                if armed <= at || armed <= now {
                    return;
                }
            }
            match set(self.timer.get_ref(), at - now) {
                Ok(()) => self.armed = Some(at),
                Err(error) => tracing::warn!(%error, "corten: could not set a worker's timer"),
            }
        }

        /// Takes the wakers of the waits due by `now` and sets the timer for the next.
        fn fire(&mut self, now: Instant, wakers: &mut Vec<Waker>) {
            self.armed = None;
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

    /// The worker's task that ends the waits its timer went off for.
    struct Driver {
        timer: Arc<AsyncFd<OwnedFd>>,
    }

    impl Future for Driver {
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
            QUEUE.with(|queue| {
                if let Ok(mut queue) = queue.try_borrow_mut() {
                    if let Some(queue) = queue.as_mut() {
                        queue.fire(Instant::now(), &mut wakers);
                    }
                }
            });
            // Woken with the queue released: a wake that polls in place cannot find it borrowed.
            wakers.into_iter().for_each(Waker::wake);
            Poll::Pending
        }
    }

    impl Drop for Driver {
        // The worker's runtime is ending: its waits end with it, and a new runtime on this
        // thread starts a queue of its own.
        fn drop(&mut self) {
            let _ = QUEUE.try_with(|queue| {
                if let Ok(mut queue) = queue.try_borrow_mut() {
                    *queue = None;
                }
            });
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
