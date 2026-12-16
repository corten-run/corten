//! Corten's own per-core event loop ([`crate::App::own_loop`], Linux): one thread a core, each with
//! a run queue of its own, an epoll instance and the waits of [`crate::time`], and nothing else.
//!
//! **A turn.** The loop ends the waits that are due, runs up to [`BUDGET`] tasks (the tasks other
//! threads woke first), then waits in epoll for as long as the nearest wait leaves, which it hands
//! the kernel with the wait itself (`epoll_pwait2`, nanoseconds; whole milliseconds rounded up
//! where the kernel lacks it). No timer descriptor is set: the wait for I/O is the timer. Tasks
//! left over after a turn's budget make the next wait a look that does not block.
//!
//! **Tasks.** A task is a future and a state word in one allocation. A wake on the loop's own
//! thread puts it at the back of the run queue; a wake from another thread puts it in the loop's
//! remote queue and, if the loop is waiting, writes its eventfd. Each task's poll runs under
//! Tokio's cooperative budget, which the loop's sockets spend as Tokio's do, so a connection that
//! always has more to read yields as it would on Tokio.
//!
//! **Sockets.** Each socket is registered once, edge-triggered, for reading and writing; the loop
//! records which became ready and wakes the task waiting for it. A read or write that the kernel
//! answers with less than was asked for (or with `EAGAIN`) clears the readiness, as Tokio's does, so
//! the next one waits for the next edge instead of asking again.
//!
//! **Tokio.** The loop enters the runtime that called `serve`: `tokio::spawn` in a handler starts
//! the task there, and `tokio::time` and `tokio::net` use that runtime's timer and reactor, whose
//! wakes reach the loop through its remote queue. Corten's own waits ([`crate::time`]) and its
//! connections' timers are the loop's.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::VecDeque;
use std::future::Future;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures_util::task::{waker_ref, ArcWake, AtomicWaker};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

mod ring;

/// Whether this thread's loop reads and writes through an io_uring.
#[cfg(test)]
pub(crate) fn on_ring() -> bool {
    with_local(|local| local.ring.is_some()) == Some(true)
}

/// Whether loops are asked to use an io_uring.
#[cfg(test)]
pub(crate) fn ring_asked() -> bool {
    uring_asked()
}

/// Whether loops use an io_uring for their sockets (PROTOTYPE: `CORTEN_EXP_LOOP_URING=1`).
fn uring_asked() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("CORTEN_EXP_LOOP_URING").is_ok_and(|v| v == "1"))
}

/// Whether a remote wake clears the loop's sleeping flag as it writes the eventfd, so the wakes
/// that follow before the loop runs write nothing (PROTOTYPE: `CORTEN_EXP_LOOP_WAKE_ONCE=1`).
fn wake_once() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("CORTEN_EXP_LOOP_WAKE_ONCE").is_ok_and(|v| v == "1"))
}

/// Tasks a turn runs before the loop looks at its sockets and timers again: Tokio's
/// `event_interval`.
const BUDGET: usize = 61;

/// Events one wait takes.
const EVENTS: usize = 1024;

/// The epoll key of the loop's eventfd.
const WAKE_KEY: u64 = u64::MAX;

thread_local! {
    /// The loop running on this thread, while it runs.
    static LOCAL: Cell<*const Local> = const { Cell::new(std::ptr::null()) };
}

fn with_local<R>(f: impl FnOnce(&Local) -> R) -> Option<R> {
    let local = LOCAL.with(Cell::get);
    // SAFETY: set only while `run` holds the `Local` on this thread's stack, and cleared before
    // it returns or unwinds (`Entered`).
    (!local.is_null()).then(|| f(unsafe { &*local }))
}

/// The part of a loop other threads reach: its remote queue and its eventfd.
pub(crate) struct Shared {
    remote: Mutex<Vec<Arc<dyn Run>>>,
    has_remote: AtomicBool,
    /// Set while the loop waits, or is about to: a remote wake then writes the eventfd.
    sleeping: AtomicBool,
    wake_once: bool,
    eventfd: OwnedFd,
    stop: AtomicBool,
    /// Sockets dropped on another thread, whose places the loop frees.
    dropped: Mutex<Vec<u64>>,
}

impl Shared {
    fn new() -> io::Result<Arc<Self>> {
        // SAFETY: no pointers; a non-negative result is a new descriptor of ours.
        let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Arc::new(Shared {
            remote: Mutex::new(Vec::new()),
            has_remote: AtomicBool::new(false),
            sleeping: AtomicBool::new(false),
            wake_once: wake_once(),
            // SAFETY: just opened and owned by nothing else.
            eventfd: unsafe { OwnedFd::from_raw_fd(fd) },
            stop: AtomicBool::new(false),
            dropped: Mutex::new(Vec::new()),
        }))
    }

    fn push_remote(&self, task: Arc<dyn Run>) {
        self.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(task);
        self.has_remote.store(true, Ordering::SeqCst);
        self.notify();
    }

    fn notify(&self) {
        // With `wake_once`, the first wake after the loop set the flag clears it: one write wakes
        // the loop, which then takes every task queued since. The flag's store and the
        // `has_remote` store before it are ordered against the loop's own pair (SeqCst), so a
        // wake that finds the flag clear is one the loop sees before it waits.
        let wake = if self.wake_once { self.sleeping.swap(false, Ordering::SeqCst) } else { self.sleeping.load(Ordering::SeqCst) };
        if wake {
            let one = 1u64;
            // SAFETY: writes 8 bytes from a live `u64` to our eventfd. Every write wakes the
            // loop's edge-triggered registration; the counter is never read, and cannot fill.
            unsafe { libc::write(self.eventfd.as_raw_fd(), (&raw const one).cast(), 8) };
        }
    }
}

/// Starts `future` on the loop `shared` runs, from any thread.
pub(crate) fn spawn_on<F: Future<Output = ()> + Send + 'static>(shared: &Arc<Shared>, future: F) {
    let task = Arc::new(Task {
        state: AtomicU8::new(SCHEDULED),
        listed: std::sync::atomic::AtomicUsize::new(UNLISTED),
        shared: shared.clone(),
        future: UnsafeCell::new(Some(future)),
    });
    match with_local(|local| Arc::ptr_eq(&local.shared, shared)) {
        Some(true) => with_local(|local| local.queue.borrow_mut().push_back(task)).unwrap_or(()),
        _ => shared.push_remote(task),
    }
}

/// Starts `future` on this thread's loop, or on Tokio's runtime off a loop.
pub(crate) fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    let shared = with_local(|local| local.shared.clone());
    match shared {
        Some(shared) => spawn_on(&shared, future),
        None => drop(tokio::spawn(future)),
    }
}

const IDLE: u8 = 0;
const SCHEDULED: u8 = 1;
const RUNNING: u8 = 2;
/// Woken while it ran: scheduled again once its poll returns.
const NOTIFIED: u8 = 3;
const DONE: u8 = 4;

pub(crate) trait Run: Send + Sync {
    fn run(self: Arc<Self>);
    /// Drops the future, on the loop's thread as it ends.
    fn cancel(&self);
}

/// Not yet in its loop's list of tasks.
const UNLISTED: usize = usize::MAX;

struct Task<F> {
    state: AtomicU8,
    /// Where the loop lists it (`Local::tasks`), touched only on the loop's thread.
    listed: std::sync::atomic::AtomicUsize,
    shared: Arc<Shared>,
    /// Polled and dropped only by the loop thread while the task is `RUNNING` (or as the loop
    /// ends), never by a waker.
    future: UnsafeCell<Option<F>>,
}

// SAFETY: `future` is reached only by the loop's thread, one run at a time (the state word
// orders the runs); everything else is atomic or `Sync`.
unsafe impl<F: Send> Sync for Task<F> {}

impl<F: Future<Output = ()> + Send + 'static> ArcWake for Task<F> {
    fn wake_by_ref(task: &Arc<Self>) {
        let mut state = task.state.load(Ordering::Acquire);
        loop {
            let next = match state {
                IDLE => SCHEDULED,
                RUNNING => NOTIFIED,
                _ => return,
            };
            match task.state.compare_exchange_weak(state, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                Err(now) => state = now,
            }
        }
        if state == IDLE {
            let run: Arc<dyn Run> = task.clone();
            let here = with_local(|local| {
                if Arc::ptr_eq(&local.shared, &task.shared) {
                    local.queue.borrow_mut().push_back(run.clone());
                    true
                } else {
                    false
                }
            });
            if here != Some(true) {
                task.shared.push_remote(run);
            }
        }
    }
}

impl<F: Future<Output = ()> + Send + 'static> Run for Task<F> {
    fn run(self: Arc<Self>) {
        if self.state.load(Ordering::Acquire) == DONE {
            return;
        }
        self.state.store(RUNNING, Ordering::Release);
        if self.listed.load(Ordering::Relaxed) == UNLISTED {
            let run: Arc<dyn Run> = self.clone();
            if let Some(index) = with_local(|local| local.list(run)) {
                self.listed.store(index, Ordering::Relaxed);
            }
        }
        let waker = waker_ref(&self);
        let mut cx = Context::from_waker(&waker);
        // SAFETY: only this thread reaches the future, and only here and at the loop's end.
        let slot = unsafe { &mut *self.future.get() };
        let Some(future) = slot.as_mut() else { return };
        // SAFETY: the future is never moved out of its slot until it is dropped there.
        let future = unsafe { Pin::new_unchecked(future) };
        let polled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut future = std::pin::pin!(tokio::task::coop::cooperative(future));
            future.as_mut().poll(&mut cx)
        }));
        match polled {
            Ok(Poll::Pending) => {
                if self.state.compare_exchange(RUNNING, IDLE, Ordering::AcqRel, Ordering::Acquire).is_err() {
                    // Woken while it ran.
                    self.state.store(SCHEDULED, Ordering::Release);
                    let run: Arc<dyn Run> = self;
                    with_local(|local| local.queue.borrow_mut().push_back(run));
                }
            }
            // Done, or panicked: the panic hook has reported it, and the task ends as Tokio ends
            // a task that panics.
            _ => {
                self.state.store(DONE, Ordering::Release);
                *slot = None;
                let index = self.listed.swap(UNLISTED, Ordering::Relaxed);
                if index != UNLISTED {
                    with_local(|local| local.unlist(index));
                }
            }
        }
    }

    fn cancel(&self) {
        self.state.store(DONE, Ordering::Release);
        // SAFETY: on the loop's thread, which is not running the task.
        let slot = unsafe { &mut *self.future.get() };
        // Dropped where it is: the future is pinned there, and a timer inside it (Tokio's links
        // its entries by address) must be dropped at the address it was polled at.
        *slot = None;
    }
}

/// A loop's thread-local state.
struct Local {
    shared: Arc<Shared>,
    queue: RefCell<VecDeque<Arc<dyn Run>>>,
    epoll: OwnedFd,
    regs: RefCell<Regs>,
    pwait2: Cell<bool>,
    /// The loop's io_uring, when it has one: its sockets' I/O and its wait.
    ring: Option<RefCell<ring::Ring>>,
    /// Every task started and not done, so the loop's end can drop their futures here.
    tasks: RefCell<Tasks>,
}

#[derive(Default)]
struct Tasks {
    slots: Vec<Option<Arc<dyn Run>>>,
    free: Vec<usize>,
}

#[derive(Default)]
struct Regs {
    slots: Vec<(u32, Option<Arc<Reg>>)>,
    free: Vec<u32>,
}

impl Regs {
    fn insert(&mut self, reg: Arc<Reg>) -> u64 {
        let index = match self.free.pop() {
            Some(index) => index,
            None => {
                self.slots.push((0, None));
                (self.slots.len() - 1) as u32
            }
        };
        let slot = &mut self.slots[index as usize];
        slot.1 = Some(reg);
        u64::from(slot.0) << 32 | u64::from(index)
    }

    fn get(&self, key: u64) -> Option<&Arc<Reg>> {
        let (generation, reg) = self.slots.get((key & u64::from(u32::MAX)) as usize)?;
        (u64::from(*generation) == key >> 32).then_some(reg.as_ref()).flatten()
    }

    fn remove(&mut self, key: u64) {
        let index = (key & u64::from(u32::MAX)) as u32;
        if let Some(slot) = self.slots.get_mut(index as usize) {
            if u64::from(slot.0) == key >> 32 && slot.1.take().is_some() {
                // 29 bits, so a key fits above an io_uring operation's three.
                slot.0 = slot.0.wrapping_add(1) & 0x1FFF_FFFF;
                self.free.push(index);
            }
        }
    }
}

/// Clears `LOCAL` as `run` returns or unwinds.
struct Entered;

impl Drop for Entered {
    fn drop(&mut self) {
        LOCAL.with(|local| local.set(std::ptr::null()));
    }
}

/// A started loop: other threads spawn on it and stop it through this.
#[derive(Clone)]
pub(crate) struct Handle {
    pub(crate) shared: Arc<Shared>,
}

impl Handle {
    pub(crate) fn spawn<F: Future<Output = ()> + Send + 'static>(&self, future: F) {
        spawn_on(&self.shared, future);
    }
}

/// One loop a thread, stopped and joined when dropped.
pub(crate) struct Pool {
    pub(crate) handles: Vec<Handle>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Pool {
    /// `count` loops, each entering `tokio` (the runtime that called `serve`) for the Tokio calls
    /// its tasks make.
    pub(crate) fn start(count: usize, tokio: Option<tokio::runtime::Handle>) -> io::Result<Pool> {
        let mut pool = Pool { handles: Vec::with_capacity(count), threads: Vec::with_capacity(count) };
        for n in 0..count {
            let shared = Shared::new()?;
            let (ready, started) = std::sync::mpsc::channel();
            let (thread_shared, tokio) = (shared.clone(), tokio.clone());
            let thread = std::thread::Builder::new().name(format!("corten-loop-{n}")).spawn(move || {
                let _tokio = tokio.as_ref().map(tokio::runtime::Handle::enter);
                if let Err(error) = run(thread_shared, &ready) {
                    let _ = ready.send(Err(error));
                }
            })?;
            pool.threads.push(thread);
            started.recv().map_err(|_| io::Error::other("corten: a loop ended as it started"))??;
            pool.handles.push(Handle { shared });
        }
        Ok(pool)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        for handle in &self.handles {
            handle.shared.stop.store(true, Ordering::SeqCst);
            handle.shared.sleeping.store(true, Ordering::SeqCst);
            handle.shared.notify();
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn epoll_add(epoll: &OwnedFd, fd: RawFd, events: u32, key: u64) -> io::Result<()> {
    let mut event = libc::epoll_event { events, u64: key };
    // SAFETY: `event` lives across the call; the descriptors are open.
    if unsafe { libc::epoll_ctl(epoll.as_raw_fd(), libc::EPOLL_CTL_ADD, fd, &mut event) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Runs a loop on this thread until its `stop` is set; tells `ready` once it is running.
fn run(shared: Arc<Shared>, ready: &std::sync::mpsc::Sender<io::Result<()>>) -> io::Result<()> {
    // SAFETY: no pointers; a non-negative result is a new descriptor of ours.
    let fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: just opened, owned by nothing else.
    let epoll = unsafe { OwnedFd::from_raw_fd(fd) };
    epoll_add(&epoll, shared.eventfd.as_raw_fd(), (libc::EPOLLIN | libc::EPOLLET) as u32, WAKE_KEY)?;
    let local = Local {
        shared: shared.clone(),
        queue: RefCell::new(VecDeque::with_capacity(1024)),
        epoll,
        regs: RefCell::new(Regs::default()),
        pwait2: Cell::new(true),
        ring: if uring_asked() {
            match ring::Ring::new(shared.eventfd.as_raw_fd()) {
                Ok(ring) => Some(RefCell::new(ring)),
                Err(error) => {
                    static ONCE: std::sync::Once = std::sync::Once::new();
                    ONCE.call_once(|| tracing::warn!(%error, "corten: no io_uring for the event loops; they use epoll"));
                    None
                }
            }
        } else {
            None
        },
        tasks: RefCell::new(Tasks::default()),
    };
    LOCAL.with(|slot| slot.set(&raw const local));
    let entered = Entered;
    crate::time::on_loop_thread();
    let _ = ready.send(Ok(()));
    let mut events: Vec<libc::epoll_event> = Vec::with_capacity(EVENTS);
    loop {
        let now = Instant::now();
        crate::time::loop_fire(now);
        local.take_remote();
        let mut ran = 0;
        while ran < BUDGET {
            let next = local.queue.borrow_mut().pop_front();
            match next {
                Some(task) => task.run(),
                None => break,
            }
            ran += 1;
        }
        if shared.stop.load(Ordering::Acquire) {
            break;
        }
        let busy = !local.queue.borrow().is_empty();
        let timeout = if busy {
            Some(Duration::ZERO)
        } else {
            shared.sleeping.store(true, Ordering::SeqCst);
            if shared.has_remote.load(Ordering::SeqCst) || shared.stop.load(Ordering::SeqCst) {
                Some(Duration::ZERO)
            } else {
                let now = Instant::now();
                crate::time::loop_next(now).map(|at| at.saturating_duration_since(now))
            }
        };
        if let Some(ring) = &local.ring {
            let (wakes, polled) = {
                let mut ring = ring.borrow_mut();
                ring.turn(true, timeout);
                (std::mem::take(&mut ring.wakes), std::mem::take(&mut ring.polled))
            };
            shared.sleeping.store(false, Ordering::Relaxed);
            for (key, events) in polled {
                let reg = local.regs.borrow().get(key).cloned();
                if let Some(reg) = reg {
                    reg.ready(events & !ring::ENDED);
                    if events & ring::ENDED != 0 {
                        ring.borrow_mut().repoll(reg.fd, key);
                    }
                }
            }
            for waker in wakes {
                waker.wake();
            }
            local.free_dropped();
            continue;
        }
        let n = local.wait(&mut events, timeout);
        shared.sleeping.store(false, Ordering::Relaxed);
        let n = match n {
            Ok(n) => n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => 0,
            Err(error) => {
                tracing::error!(%error, "corten: a loop's wait for events failed");
                return Err(error);
            }
        };
        // SAFETY: the kernel wrote `n` events.
        unsafe { events.set_len(n) };
        {
            let regs = local.regs.borrow();
            for event in &events {
                let key = event.u64;
                if key == WAKE_KEY {
                    continue;
                }
                if let Some(reg) = regs.get(key) {
                    reg.ready(event.events);
                }
            }
        }
        events.clear();
        local.free_dropped();
    }
    // Ends every task here, on its thread: a task waiting on a socket is held by that socket's
    // registration, which its own future holds, so nothing else would.
    let tasks = std::mem::take(&mut *local.tasks.borrow_mut());
    for task in tasks.slots.into_iter().flatten() {
        task.cancel();
    }
    // A task started from another thread and never run holds the loop's shared part, which holds
    // it: end those too.
    let remote = std::mem::take(&mut *shared.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    for task in remote {
        task.cancel();
    }
    let queue = std::mem::take(&mut *local.queue.borrow_mut());
    for task in &queue {
        task.cancel();
    }
    drop(queue);
    drop(entered);
    Ok(())
}

impl Local {
    fn list(&self, task: Arc<dyn Run>) -> usize {
        let mut tasks = self.tasks.borrow_mut();
        match tasks.free.pop() {
            Some(index) => {
                tasks.slots[index] = Some(task);
                index
            }
            None => {
                tasks.slots.push(Some(task));
                tasks.slots.len() - 1
            }
        }
    }

    fn unlist(&self, index: usize) {
        let gone = {
            let mut tasks = self.tasks.borrow_mut();
            let gone = tasks.slots.get_mut(index).and_then(Option::take);
            if gone.is_some() {
                tasks.free.push(index);
            }
            gone
        };
        drop(gone);
    }

    fn take_remote(&self) {
        if self.shared.has_remote.load(Ordering::Acquire) {
            self.shared.has_remote.store(false, Ordering::SeqCst);
            let remote = std::mem::take(&mut *self.shared.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            self.queue.borrow_mut().extend(remote);
        }
    }

    fn free_dropped(&self) {
        let dropped = std::mem::take(&mut *self.shared.dropped.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let mut regs = self.regs.borrow_mut();
        for key in dropped {
            regs.remove(key);
        }
    }

    fn wait(&self, events: &mut Vec<libc::epoll_event>, timeout: Option<Duration>) -> io::Result<usize> {
        let spare = events.spare_capacity_mut();
        let max = spare.len() as libc::c_int;
        let ptr = spare.as_mut_ptr().cast::<libc::epoll_event>();
        if self.pwait2.get() {
            let spec = timeout.map(|t| libc::timespec {
                tv_sec: t.as_secs().try_into().unwrap_or(libc::time_t::MAX),
                tv_nsec: i32::try_from(t.subsec_nanos()).unwrap_or(999_999_999).into(),
            });
            let spec_ptr = spec.as_ref().map_or(std::ptr::null(), |spec| spec as *const libc::timespec);
            // SAFETY: `ptr` has room for `max` events; `spec` lives across the call.
            let n = unsafe {
                libc::syscall(
                    libc::SYS_epoll_pwait2,
                    self.epoll.as_raw_fd(),
                    ptr,
                    max,
                    spec_ptr,
                    std::ptr::null::<libc::sigset_t>(),
                    0usize,
                )
            };
            if n >= 0 {
                return Ok(n as usize);
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ENOSYS) {
                return Err(error);
            }
            self.pwait2.set(false);
        }
        // Whole milliseconds, rounded up, so the wait never ends before the deadline.
        let millis = timeout.map_or(-1, |t| {
            let ms = t.as_nanos().div_ceil(1_000_000);
            libc::c_int::try_from(ms).unwrap_or(libc::c_int::MAX)
        });
        // SAFETY: `ptr` has room for `max` events.
        let n = unsafe { libc::epoll_wait(self.epoll.as_raw_fd(), ptr, max, millis) };
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(n as usize)
    }
}

const READ: u64 = 1;
const WRITE: u64 = 2;
/// Each event adds one to the count above the two readiness bits, so a clear does not erase
/// readiness that arrived after the look it was based on.
const TICK: u64 = 4;

/// A registered socket's readiness and the tasks waiting for it.
pub(crate) struct Reg {
    /// The socket, for an io_uring poll the kernel ended and the loop sets again.
    fd: RawFd,
    ready: AtomicU64,
    reader: AtomicWaker,
    writer: AtomicWaker,
}

impl Reg {
    fn ready(&self, events: u32) {
        let mut add = 0;
        if events & (libc::EPOLLIN | libc::EPOLLRDHUP | libc::EPOLLHUP | libc::EPOLLERR | libc::EPOLLPRI) as u32 != 0 {
            add |= READ;
        }
        if events & (libc::EPOLLOUT | libc::EPOLLHUP | libc::EPOLLERR) as u32 != 0 {
            add |= WRITE;
        }
        let mut now = self.ready.load(Ordering::Acquire);
        loop {
            let next = (now | add).wrapping_add(TICK);
            match self.ready.compare_exchange_weak(now, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                Err(seen) => now = seen,
            }
        }
        if add & READ != 0 {
            self.reader.wake();
        }
        if add & WRITE != 0 {
            self.writer.wake();
        }
    }

    /// Clears `bit` unless an event came after `seen`.
    fn clear(&self, seen: u64, bit: u64) {
        let _ = self.ready.compare_exchange(seen, seen & !bit, Ordering::AcqRel, Ordering::Relaxed);
    }

    /// The readiness word once `bit` is set, registering `cx` to be woken when it is not.
    fn poll_ready(&self, bit: u64, cx: &mut Context<'_>) -> Poll<u64> {
        let now = self.ready.load(Ordering::Acquire);
        if now & bit != 0 {
            return Poll::Ready(now);
        }
        let waiter = if bit == READ { &self.reader } else { &self.writer };
        waiter.register(cx.waker());
        let now = self.ready.load(Ordering::Acquire);
        if now & bit != 0 {
            return Poll::Ready(now);
        }
        Poll::Pending
    }
}

/// A socket registered with this thread's loop: its readiness, its key in the loop, and the loop.
struct Registration {
    reg: Arc<Reg>,
    key: u64,
    shared: Arc<Shared>,
}

impl Registration {
    /// Registers `fd` with this thread's loop, `None` off a loop.
    fn new(fd: BorrowedFd<'_>, ready: u64) -> Option<io::Result<Registration>> {
        with_local(|local| {
            let reg = Arc::new(Reg {
                fd: fd.as_raw_fd(),
                ready: AtomicU64::new(ready),
                reader: AtomicWaker::new(),
                writer: AtomicWaker::new(),
            });
            let key = local.regs.borrow_mut().insert(reg.clone());
            if let Some(ring) = &local.ring {
                ring.borrow_mut().poll(fd.as_raw_fd(), key);
                return Ok(Registration { reg, key, shared: local.shared.clone() });
            }
            let events = (libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP | libc::EPOLLET) as u32;
            match epoll_add(&local.epoll, fd.as_raw_fd(), events, key) {
                Ok(()) => Ok(Registration { reg, key, shared: local.shared.clone() }),
                Err(error) => {
                    local.regs.borrow_mut().remove(key);
                    Err(error)
                }
            }
        })
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let here = with_local(|local| {
            if Arc::ptr_eq(&local.shared, &self.shared) {
                // Not while the loop holds its registrations to report events: a task never
                // runs then, so this is only ever a task's drop.
                if let Ok(mut regs) = local.regs.try_borrow_mut() {
                    regs.remove(self.key);
                    if let Some(Ok(mut ring)) = local.ring.as_ref().map(RefCell::try_borrow_mut) {
                        ring.unpoll(self.key);
                    }
                    return true;
                }
            }
            false
        });
        if here != Some(true) {
            self.shared.dropped.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(self.key);
        }
    }
}

/// A TCP connection on a loop: read and written with non-blocking system calls as its loop reports
/// the socket ready, or through the loop's io_uring where it has one.
pub(crate) struct Stream {
    kind: Kind,
}

enum Kind {
    // Declared first: the registration leaves the loop before the socket closes.
    Epoll {
        io: Registration,
        fd: OwnedFd,
    },
    /// A slot of the loop's ring, which owns and closes the socket once the stream is dropped and
    /// nothing in flight names it.
    /// `fd` stays open while the stream lives: the ring closes it only after the stream is gone.
    Ring {
        idx: u32,
        fd: BorrowedFd<'static>,
        shared: Arc<Shared>,
    },
}

impl Stream {
    /// The socket, as `socket2` reads it.
    pub(crate) fn sock(&self) -> socket2::SockRef<'_> {
        match &self.kind {
            Kind::Epoll { fd, .. } => socket2::SockRef::from(fd),
            Kind::Ring { fd, .. } => socket2::SockRef::from(fd),
        }
    }

    fn poll_io<T>(
        io: &Registration,
        fd: &OwnedFd,
        bit: u64,
        cx: &mut Context<'_>,
        mut call: impl FnMut(RawFd) -> io::Result<(T, bool)>,
    ) -> Poll<io::Result<T>> {
        let coop = std::task::ready!(tokio::task::coop::poll_proceed(cx));
        loop {
            let seen = std::task::ready!(io.reg.poll_ready(bit, cx));
            match call(fd.as_raw_fd()) {
                Ok((done, short)) => {
                    if short {
                        // The kernel took or gave less than asked: the next call would find nothing.
                        io.reg.clear(seen, bit);
                    }
                    coop.made_progress();
                    return Poll::Ready(Ok(done));
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => io.reg.clear(seen, bit),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    coop.made_progress();
                    return Poll::Ready(Err(error));
                }
            }
        }
    }

    /// `f` on this stream's slot of its loop's ring.
    fn ring<T>(
        idx: u32,
        shared: &Arc<Shared>,
        f: impl FnOnce(&mut ring::Ring, u32) -> Poll<io::Result<T>>,
    ) -> Poll<io::Result<T>> {
        with_local(|local| match &local.ring {
            Some(ring) if Arc::ptr_eq(&local.shared, shared) => f(&mut ring.borrow_mut(), idx),
            _ => Poll::Ready(Err(io::Error::other("corten: a loop's connection was used off its loop"))),
        })
        .unwrap_or_else(|| Poll::Ready(Err(io::Error::other("corten: a loop's connection was used off its loop"))))
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Kind::Ring { idx, shared, .. } = &self.kind {
            // Off its loop (or as the loop ends and its ring is gone) the slot is left: the ring
            // closes what it holds as it drops.
            with_local(|local| {
                if let Some(ring) = &local.ring {
                    if Arc::ptr_eq(&local.shared, shared) {
                        if let Ok(mut ring) = ring.try_borrow_mut() {
                            ring.drop_slot(*idx);
                        }
                    }
                }
            });
        }
    }
}

fn result(n: isize) -> io::Result<usize> {
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}

impl AsyncRead for Stream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match &self.get_mut().kind {
            Kind::Epoll { io, fd } => {
                // SAFETY: the kernel only writes into the unfilled part, which is then marked filled.
                let unfilled = unsafe { buf.unfilled_mut() };
                let len = unfilled.len();
                let ptr = unfilled.as_mut_ptr();
                let n = std::task::ready!(Stream::poll_io(io, fd, READ, cx, |fd| {
                    // SAFETY: `ptr` has room for `len` bytes.
                    let n = result(unsafe { libc::recv(fd, ptr.cast(), len, 0) })?;
                    Ok((n, n < len))
                }))?;
                // SAFETY: the kernel wrote `n` bytes.
                unsafe { buf.assume_init(n) };
                buf.advance(n);
                Poll::Ready(Ok(()))
            }
            Kind::Ring { idx, shared, .. } => {
                let coop = std::task::ready!(tokio::task::coop::poll_proceed(cx));
                let read = Stream::ring(*idx, shared, |ring, idx| ring.read(idx, cx, buf));
                if read.is_ready() {
                    coop.made_progress();
                }
                read
            }
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        self.poll_write_vectored(cx, &[io::IoSlice::new(data)])
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        match &self.get_mut().kind {
            Kind::Epoll { io, fd } => {
                let total: usize = bufs.iter().map(|buf| buf.len()).sum();
                let count = bufs.len().min(libc::UIO_MAXIOV as usize) as libc::c_int;
                Stream::poll_io(io, fd, WRITE, cx, |fd| {
                    let n = if count == 1 {
                        // SAFETY: the slice is live for the call.
                        result(unsafe { libc::send(fd, bufs[0].as_ptr().cast(), bufs[0].len(), libc::MSG_NOSIGNAL) })?
                    } else {
                        // SAFETY: `IoSlice` is `iovec` on Unix, and `bufs` is live for the call.
                        result(unsafe { libc::writev(fd, bufs.as_ptr().cast(), count) })?
                    };
                    Ok((n, n < total))
                })
            }
            Kind::Ring { idx, shared, .. } => {
                let coop = std::task::ready!(tokio::task::coop::poll_proceed(cx));
                let wrote = Stream::ring(*idx, shared, |ring, idx| ring.write(idx, cx, bufs));
                if wrote.is_ready() {
                    coop.made_progress();
                }
                wrote
            }
        }
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &self.get_mut().kind {
            Kind::Epoll { .. } => Poll::Ready(Ok(())),
            Kind::Ring { idx, shared, .. } => Stream::ring(*idx, shared, |ring, idx| ring.flush(idx, cx)),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &self.get_mut().kind {
            Kind::Epoll { fd, .. } => {
                // SAFETY: an open socket.
                let done = unsafe { libc::shutdown(fd.as_raw_fd(), libc::SHUT_WR) };
                Poll::Ready(if done < 0 { Err(io::Error::last_os_error()) } else { Ok(()) })
            }
            Kind::Ring { idx, shared, .. } => Stream::ring(*idx, shared, |ring, idx| ring.shutdown(idx, cx)),
        }
    }
}
/// A listening TCP socket's copy on one loop, registered on its first accept.
pub(crate) struct Listener {
    fd: OwnedFd,
    io: Option<Registration>,
    stopping: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Listener {
    /// A copy of `socket` (the same listening socket), for one loop.
    pub(crate) fn new(socket: BorrowedFd<'_>, stopping: Box<dyn Fn() -> bool + Send + Sync>) -> io::Result<Listener> {
        Ok(Listener { fd: socket.try_clone_to_owned()?, io: None, stopping })
    }

    fn poll_accept(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<(Stream, std::net::SocketAddr)>> {
        if self.io.is_none() {
            let registered = Registration::new(self.fd.as_fd(), READ)
                .unwrap_or_else(|| Err(io::Error::other("corten: a loop's listener polled off its loop")));
            match registered {
                Ok(io) => self.io = Some(io),
                Err(error) => return Poll::Ready(Err(error)),
            }
        }
        let reg = &self.io.as_ref().expect("registered above").reg;
        loop {
            let seen = std::task::ready!(reg.poll_ready(READ, cx));
            let mut storage = MaybeUninit::<libc::sockaddr_storage>::zeroed();
            let mut len = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
            // SAFETY: `storage` has room for `len` bytes, which the kernel updates.
            let fd = unsafe {
                libc::accept4(
                    self.fd.as_raw_fd(),
                    storage.as_mut_ptr().cast(),
                    &mut len,
                    libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
                )
            };
            if fd < 0 {
                let error = io::Error::last_os_error();
                match error.kind() {
                    io::ErrorKind::WouldBlock => reg.clear(seen, READ),
                    io::ErrorKind::Interrupted => {}
                    _ => return Poll::Ready(Err(error)),
                }
                continue;
            }
            // SAFETY: a new descriptor of ours.
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            // SAFETY: the kernel filled `len` bytes of an address of the listener's family.
            let addr = unsafe { socket_addr(storage.as_ptr()) };
            let _ = socket2::SockRef::from(&fd).set_tcp_nodelay(true);
            if with_local(|local| local.ring.is_some()) == Some(true) {
                let raw = fd.as_raw_fd();
                let added = with_local(|local| {
                    let ring = local.ring.as_ref().expect("checked above");
                    (ring.borrow_mut().add(fd), local.shared.clone())
                });
                let (idx, shared) = added.expect("on the loop, checked above");
                // SAFETY: the ring owns the descriptor now and closes it only after the stream is
                // dropped.
                let fd = unsafe { BorrowedFd::borrow_raw(raw) };
                return Poll::Ready(Ok((Stream { kind: Kind::Ring { idx, fd, shared } }, addr)));
            }
            let io = match Registration::new(fd.as_fd(), WRITE) {
                Some(Ok(io)) => io,
                Some(Err(error)) => return Poll::Ready(Err(error)),
                None => return Poll::Ready(Err(io::Error::other("corten: a loop's listener polled off its loop"))),
            };
            return Poll::Ready(Ok((Stream { kind: Kind::Epoll { io, fd } }, addr)));
        }
    }
}

/// The address `storage` holds.
///
/// # Safety
///
/// `storage` holds an `AF_INET` or `AF_INET6` address the kernel wrote.
unsafe fn socket_addr(storage: *const libc::sockaddr_storage) -> std::net::SocketAddr {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
    // SAFETY: the caller's.
    unsafe {
        match i32::from((*storage).ss_family) {
            libc::AF_INET6 => {
                let addr = &*storage.cast::<libc::sockaddr_in6>();
                std::net::SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::from(addr.sin6_addr.s6_addr),
                    u16::from_be(addr.sin6_port),
                    addr.sin6_flowinfo,
                    addr.sin6_scope_id,
                ))
            }
            _ => {
                let addr = &*storage.cast::<libc::sockaddr_in>();
                std::net::SocketAddr::V4(SocketAddrV4::new(
                    Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr)),
                    u16::from_be(addr.sin_port),
                ))
            }
        }
    }
}

impl crate::Listener for Listener {
    type Io = Stream;
    type Addr = std::net::SocketAddr;

    async fn accept(&mut self) -> (Stream, std::net::SocketAddr) {
        loop {
            match std::future::poll_fn(|cx| self.poll_accept(cx)).await {
                Ok(accepted) => return accepted,
                Err(error) => crate::listener::retry_tcp_accept(error, &*self.stopping).await,
            }
        }
    }

    fn local_addr(&self) -> io::Result<std::net::SocketAddr> {
        socket2::SockRef::from(&self.fd).local_addr()?.as_socket().ok_or_else(|| io::Error::other("not an IP socket"))
    }
}
