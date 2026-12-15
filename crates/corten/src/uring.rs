//! A per-core worker's TCP connections read and written through one io_uring of its thread
//! (Linux, feature `io-uring`). PROTOTYPE: measured against epoll before it is offered.
//!
//! ```ignore
//! let app = App::new(routes).per_core();
//! corten::serve_wrapped(corten::listeners(8080).await?, |tcp| std::future::ready(corten::uring::Stream::new(tcp)), app)
//! ```
//!
//! **One ring a worker, one enter a turn.** Each worker thread has one ring and one task that
//! drives it. A connection's task never enters the kernel: a write puts a send on the ring's
//! submission queue and a read takes what the ring has already received for it. The driver hands
//! the kernel everything the tasks queued in one `io_uring_enter` (with `GETEVENTS`, which also runs
//! the receives that completed since the last), takes every completion, wakes the tasks they are
//! for and goes behind them in the run queue, so what those tasks write goes in its next enter.
//! When nothing is queued and no receive has completed (the kernel's `IORING_SQ_TASKRUN` flag says
//! so without a system call) the driver waits for the ring's own descriptor to be readable, which the
//! worker's epoll watches as it watches any other descriptor.
//!
//! **Receives.** One multishot receive a connection, armed when it is accepted, takes buffers from
//! a ring of provided buffers ([`BUFS`] of [`BUF_LEN`] bytes a worker) as data arrives, so a waiting
//! connection holds no read buffer and a request costs no receive of its own. A read copies what
//! the buffers hold into the connection's own buffer and gives them back. A connection that holds
//! [`HELD_MOST`] buffers unread has its receive canceled until it has read them; where the ring has
//! no buffer left (`ENOBUFS`) its next receive is a single one into a buffer of its own.
//!
//! **Sends.** A write copies into the connection's send buffer and queues a send; a write while
//! one is in flight is gathered behind it and goes in one send when it completes. A flush is done
//! once nothing the kernel has been handed waits on the socket: a send still queued for this
//! turn's enter counts as taken (as a `send` that the socket's buffer has room for), so a send that
//! has to wait for the client shows at the next flush. A failed send fails the next write or flush.
//!
//! **What stays as it was.** Accepting (Tokio's listener), timers and the clock (Tokio's time
//! driver, which the worker's epoll wait runs), TLS (still Tokio's stream) and shutdown: a dropped
//! connection cancels its receive, and its socket is closed through the ring once nothing in
//! flight names it. A ring that ends with operations in flight leaks their memory instead of
//! freeing what the kernel may still write.
//!
//! **Requirements.** Linux 6.1 (`IORING_SETUP_DEFER_TASKRUN`), io_uring allowed (Docker's default
//! seccomp profile blocks it) and a current-thread runtime (a per-core worker). Where any is
//! missing, [`Stream::new`] gives back the TCP stream as it was, read and written through epoll.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU16, Ordering};
use std::task::{Context, Poll, Waker};

use io_uring::types::{BufRingEntry, Fd};
use io_uring::{cqueue, opcode, squeue, EnterFlags, IoUring};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Submission queue entries; the completion queue has [`CQ_ENTRIES`].
const ENTRIES: u32 = 512;
const CQ_ENTRIES: u32 = 4096;
/// Provided buffers a worker, each [`BUF_LEN`] bytes: 2 MiB.
pub const BUFS: u16 = 512;
pub const BUF_LEN: usize = 4096;
const BGID: u16 = 0;
/// Buffers a connection holds unread before its receive is paused.
pub const HELD_MOST: usize = 4;
/// Bytes a connection may have queued to send before a write waits.
const QUEUED_MOST: usize = 256 * 1024;
/// A send buffer larger than this is given up once it has gone.
const SEND_KEPT: usize = 16 * 1024;
/// The held entry for a single receive into the connection's own buffer.
const OWN: u16 = u16::MAX;

const OP_RECV: u64 = 0;
const OP_SEND: u64 = 1;
const OP_OWN: u64 = 2;
/// Completions nothing waits for: cancels and closes.
const IGNORED: u64 = u64::MAX;

const MSG_NOSIGNAL: i32 = libc::MSG_NOSIGNAL;
const MSG_WAITALL: i32 = libc::MSG_WAITALL;

macro_rules! trace {
    ($($arg:tt)*) => {
        #[cfg(test)]
        if std::env::var_os("URING_TRACE").is_some() {
            eprintln!("uring {:?} {}", std::time::Instant::now(), format!($($arg)*));
        }
    };
}

fn data(idx: u32, op: u64) -> u64 {
    (u64::from(idx) << 2) | op
}

/// One connection's place on its worker's ring.
struct Slot {
    fd: RawFd,
    /// Operations the kernel holds that name this slot (receives and sends): it is closed and
    /// reused only once they have completed.
    ops: u32,
    dropped: bool,
    /// A receive is in flight: multishot, or a single one into `own`.
    armed: bool,
    canceling: bool,
    /// The next receive is a single one into `own`: the ring had no buffer.
    direct: bool,
    own: Vec<u8>,
    /// What was received and not read yet, in order: buffer id (or [`OWN`]) and length.
    held: VecDeque<(u16, u32)>,
    /// How much of the first has been read.
    at: usize,
    eof: bool,
    rerr: Option<i32>,
    reader: Option<Waker>,
    /// A send is in flight, of `out[sent..]`, queued in the driver's turn `turn`.
    sending: bool,
    out: Vec<u8>,
    sent: usize,
    turn: u64,
    /// What was written while the send was in flight.
    more: Vec<u8>,
    serr: Option<i32>,
    writer: Option<Waker>,
}

impl Slot {
    fn new(fd: RawFd) -> Slot {
        Slot {
            fd,
            ops: 0,
            dropped: false,
            armed: false,
            canceling: false,
            direct: false,
            own: Vec::new(),
            held: VecDeque::new(),
            at: 0,
            eof: false,
            rerr: None,
            reader: None,
            sending: false,
            out: Vec::new(),
            sent: 0,
            turn: 0,
            more: Vec::new(),
            serr: None,
            writer: None,
        }
    }
}

struct Ring {
    uring: IoUring,
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// The provided buffers, `BUFS * BUF_LEN` bytes, and the ring of entries that offers them.
    bufs: Box<[u8]>,
    entries: NonNull<BufRingEntry>,
    tail: u16,
    /// Enters made so far.
    entered: u64,
    /// The next turn enters even with nothing queued: an enter was interrupted.
    force: bool,
    /// The driver waits for the ring's descriptor or for a task to queue something.
    parked: bool,
    driver: Option<Waker>,
    driving: bool,
    wakes: Vec<Waker>,
    done: Vec<(u64, i32, u32)>,
}

fn entries_layout() -> std::alloc::Layout {
    std::alloc::Layout::from_size_align(usize::from(BUFS) * std::mem::size_of::<BufRingEntry>(), 4096).expect("a valid layout")
}

impl Ring {
    fn new() -> io::Result<Ring> {
        let uring = IoUring::builder()
            .setup_single_issuer()
            .setup_defer_taskrun()
            .setup_taskrun_flag()
            .setup_cqsize(CQ_ENTRIES)
            .build(ENTRIES)?;
        // SAFETY: the layout's size is not zero.
        let entries = NonNull::new(unsafe { std::alloc::alloc_zeroed(entries_layout()) })
            .ok_or_else(|| io::Error::from(io::ErrorKind::OutOfMemory))?
            .cast::<BufRingEntry>();
        let mut ring = Ring {
            uring,
            slots: Vec::new(),
            free: Vec::new(),
            bufs: vec![0; usize::from(BUFS) * BUF_LEN].into_boxed_slice(),
            entries,
            tail: 0,
            entered: 0,
            force: false,
            parked: false,
            driver: None,
            driving: false,
            wakes: Vec::new(),
            done: Vec::new(),
        };
        // SAFETY: the entries stay allocated, and are leaked rather than freed while the kernel may
        // still read them (`Drop`), until the ring is gone.
        unsafe { ring.uring.submitter().register_buf_ring_with_flags(entries.as_ptr() as u64, BUFS, BGID, 0)? };
        for bid in 0..BUFS {
            ring.offer(bid);
        }
        ring.publish();
        if !ring.wakes_epoll()? {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "this kernel does not wake epoll for a ring's deferred receives"));
        }
        Ok(ring)
    }

    /// Whether epoll reports the ring's descriptor readable each time a receive completes into
    /// deferred work, which an idle driver waits for (Linux 6.18 does not: there neither the ring's
    /// descriptor nor a registered eventfd is woken past the first). A receive on a socket pair,
    /// two bytes sent one at a time, each looked for with an edge-triggered epoll.
    fn wakes_epoll(&mut self) -> io::Result<bool> {
        // Its completions are ignored where the driver takes one after the probe.
        const PROBE: u64 = IGNORED;
        let mut pair = [0; 2];
        // SAFETY: plain system calls; every descriptor is owned as it is made.
        if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0, pair.as_mut_ptr()) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let (ours, theirs) = unsafe { (OwnedFd::from_raw_fd(pair[0]), OwnedFd::from_raw_fd(pair[1])) };
        let epoll = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
        if epoll < 0 {
            return Err(io::Error::last_os_error());
        }
        let epoll = unsafe { OwnedFd::from_raw_fd(epoll) };
        let mut event = libc::epoll_event { events: (libc::EPOLLIN | libc::EPOLLET) as u32, u64: 0 };
        if unsafe { libc::epoll_ctl(epoll.as_raw_fd(), libc::EPOLL_CTL_ADD, self.uring.as_raw_fd(), &mut event) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let reported = || {
            let mut events = [libc::epoll_event { events: 0, u64: 0 }];
            unsafe { libc::epoll_wait(epoll.as_raw_fd(), events.as_mut_ptr(), 1, 50) == 1 }
        };
        let receive = opcode::RecvMulti::new(Fd(ours.as_raw_fd()), BGID).build().user_data(PROBE);
        self.push(&receive);
        self.enter();
        let mut woken = true;
        for _ in 0..2 {
            if unsafe { libc::write(theirs.as_raw_fd(), b"x".as_ptr().cast(), 1) } != 1 {
                return Err(io::Error::last_os_error());
            }
            woken &= reported();
            self.enter();
            self.reap_probe();
        }
        // The receive ends before the socket is closed, so nothing the kernel holds names it.
        let cancel = opcode::AsyncCancel::new(PROBE).build().user_data(PROBE);
        self.push(&cancel);
        let queued = self.uring.submission().len() as u32;
        // SAFETY: no argument.
        unsafe { self.uring.submitter().enter::<libc::sigset_t>(queued, 1, EnterFlags::GETEVENTS.bits(), None)? };
        self.reap_probe();
        Ok(woken)
    }

    /// Takes the probe's completions, giving back any buffer they used.
    fn reap_probe(&mut self) {
        let done: Vec<(i32, u32)> = self.uring.completion().map(|cqe| (cqe.result(), cqe.flags())).collect();
        for (res, flags) in done {
            if res > 0 {
                if let Some(bid) = cqueue::buffer_select(flags) {
                    self.recycle(bid);
                }
            }
        }
    }

    /// Puts buffer `bid` back in the ring; the kernel sees it once the tail is published.
    fn offer(&mut self, bid: u16) {
        let addr = self.bufs[usize::from(bid) * BUF_LEN..].as_mut_ptr() as u64;
        // SAFETY: the index is masked to the ring's size; the setters leave the tail, which
        // overlays the first entry's last field, alone.
        let entry = unsafe { &mut *self.entries.as_ptr().add(usize::from(self.tail & (BUFS - 1))) };
        entry.set_addr(addr);
        entry.set_len(BUF_LEN as u32);
        entry.set_bid(bid);
        self.tail = self.tail.wrapping_add(1);
    }

    fn publish(&self) {
        // SAFETY: the tail is an aligned `u16` in the ring's first entry, which the kernel reads
        // with acquire ordering.
        unsafe { (*BufRingEntry::tail(self.entries.as_ptr()).cast::<AtomicU16>()).store(self.tail, Ordering::Release) };
    }

    fn recycle(&mut self, bid: u16) {
        self.offer(bid);
        self.publish();
    }

    fn push(&mut self, entry: &squeue::Entry) {
        // SAFETY: every buffer an entry names belongs to a slot that is neither reused nor freed
        // until the kernel has completed it (`Slot::ops`), or to the provided buffers.
        while unsafe { self.uring.submission().push(entry) }.is_err() {
            // Full: what is queued goes now; its completions wait for the next turn.
            self.enter();
        }
        if self.parked {
            self.parked = false;
            if let Some(driver) = &self.driver {
                driver.wake_by_ref();
            }
        }
    }

    /// Hands the kernel what is queued and runs the completions it has deferred.
    fn enter(&mut self) {
        let queued = self.uring.submission().len() as u32;
        trace!("enter queued={queued}");
        // SAFETY: no argument.
        match unsafe { self.uring.submitter().enter::<libc::sigset_t>(queued, 0, EnterFlags::GETEVENTS.bits(), None) } {
            Ok(_) => self.entered += 1,
            Err(error) if matches!(error.raw_os_error(), Some(libc::EINTR | libc::EAGAIN | libc::EBUSY)) => self.force = true,
            Err(error) => panic!("corten::uring: io_uring_enter failed: {error}"),
        }
    }

    fn arm(&mut self, idx: u32) {
        trace!("arm {idx}");
        let slot = &mut self.slots[idx as usize];
        slot.armed = true;
        slot.ops += 1;
        let fd = Fd(slot.fd);
        let entry = if slot.direct {
            slot.own.resize(BUF_LEN, 0);
            opcode::Recv::new(fd, slot.own.as_mut_ptr(), BUF_LEN as u32).build().user_data(data(idx, OP_OWN))
        } else {
            opcode::RecvMulti::new(fd, BGID).build().user_data(data(idx, OP_RECV))
        };
        self.push(&entry);
    }

    fn cancel(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        slot.canceling = true;
        let op = if slot.direct { OP_OWN } else { OP_RECV };
        let entry = opcode::AsyncCancel::new(data(idx, op)).build().user_data(IGNORED).flags(squeue::Flags::SKIP_SUCCESS);
        self.push(&entry);
    }

    fn send(&mut self, idx: u32) {
        trace!("send {idx}");
        let slot = &mut self.slots[idx as usize];
        slot.sending = true;
        slot.ops += 1;
        slot.turn = self.entered;
        let rest = &slot.out[slot.sent..];
        let entry = opcode::Send::new(Fd(slot.fd), rest.as_ptr(), rest.len() as u32)
            .flags(MSG_NOSIGNAL | MSG_WAITALL)
            .build()
            .user_data(data(idx, OP_SEND));
        self.push(&entry);
    }

    /// The slot's socket is closed through the ring, and the slot reused.
    fn release(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        let fd = std::mem::replace(&mut slot.fd, -1);
        let mut out = std::mem::take(&mut slot.out);
        *slot = Slot::new(-1);
        if out.capacity() <= SEND_KEPT {
            out.clear();
            slot.out = out;
        }
        self.free.push(idx);
        let entry = opcode::Close::new(Fd(fd)).build().user_data(IGNORED).flags(squeue::Flags::SKIP_SUCCESS);
        self.push(&entry);
    }

    fn complete(&mut self, user_data: u64, res: i32, flags: u32) {
        trace!("complete idx={} op={} res={} flags={:#x}", user_data >> 2, user_data & 3, res, flags);
        if user_data == IGNORED {
            return;
        }
        let idx = (user_data >> 2) as u32;
        let slot = &mut self.slots[idx as usize];
        match user_data & 3 {
            OP_RECV | OP_OWN => {
                let own = user_data & 3 == OP_OWN;
                let more = !own && cqueue::more(flags);
                if !more {
                    slot.armed = false;
                    slot.canceling = false;
                    slot.ops -= 1;
                    if own {
                        slot.direct = false;
                    }
                }
                let mut pause = false;
                if res > 0 {
                    let bid = if own { OWN } else { cqueue::buffer_select(flags).expect("a receive from the ring names its buffer") };
                    if slot.dropped {
                        if bid != OWN {
                            self.recycle(bid);
                        }
                    } else {
                        slot.held.push_back((bid, res as u32));
                        pause = more && !slot.canceling && slot.held.len() >= HELD_MOST;
                    }
                } else if res == 0 {
                    slot.eof = true;
                } else if -res == libc::ENOBUFS {
                    slot.direct = true;
                } else if -res != libc::ECANCELED {
                    slot.rerr = Some(-res);
                }
                let slot = &mut self.slots[idx as usize];
                if let Some(reader) = slot.reader.take() {
                    self.wakes.push(reader);
                }
                if pause {
                    self.cancel(idx);
                }
            }
            OP_SEND => {
                slot.ops -= 1;
                slot.sending = false;
                if res < 0 {
                    slot.serr = Some(-res);
                    slot.out.clear();
                    slot.more.clear();
                    slot.sent = 0;
                } else {
                    slot.sent += res as usize;
                    if slot.sent < slot.out.len() && res > 0 && !slot.dropped {
                        self.send(idx);
                        return;
                    }
                    slot.out.clear();
                    slot.sent = 0;
                    if !slot.more.is_empty() {
                        std::mem::swap(&mut slot.out, &mut slot.more);
                        if slot.more.capacity() > SEND_KEPT {
                            slot.more = Vec::new();
                        }
                        self.send(idx);
                    } else if slot.out.capacity() > SEND_KEPT {
                        slot.out = Vec::new();
                    }
                }
                let slot = &mut self.slots[idx as usize];
                if let Some(writer) = slot.writer.take() {
                    self.wakes.push(writer);
                }
            }
            _ => unreachable!("an operation this module does not make"),
        }
        let slot = &self.slots[idx as usize];
        if slot.dropped && slot.ops == 0 {
            self.release(idx);
        }
    }

    /// One turn: an enter where anything is queued or has completed, and every completion
    /// taken. Whether it found anything to do.
    fn turn(&mut self) -> bool {
        let (queued, taskrun, overflow) = {
            let sq = self.uring.submission();
            (sq.len(), sq.taskrun(), sq.cq_overflow())
        };
        let force = std::mem::take(&mut self.force);
        if queued > 0 || taskrun || overflow || force {
            self.enter();
        }
        let mut done = std::mem::take(&mut self.done);
        done.extend(self.uring.completion().map(|cqe| (cqe.user_data(), cqe.result(), cqe.flags())));
        let reaped = done.len();
        for (user_data, res, flags) in done.drain(..) {
            self.complete(user_data, res, flags);
        }
        self.done = done;
        queued > 0 || taskrun || reaped > 0
    }

    /// Something for a turn to do, seen without a system call.
    fn has_work(&mut self) -> bool {
        let sq = self.uring.submission();
        if !sq.is_empty() || sq.taskrun() || sq.cq_overflow() {
            return true;
        }
        drop(sq);
        self.force || !self.uring.completion().is_empty()
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        let busy = self.slots.iter().any(|slot| slot.ops > 0);
        for slot in &self.slots {
            if slot.fd >= 0 {
                // SAFETY: the slot owns its descriptor; nothing else closes it.
                drop(unsafe { OwnedFd::from_raw_fd(slot.fd) });
            }
        }
        if busy {
            // The kernel may still write into these until it has canceled what is in flight,
            // which goes on after the ring's descriptor is closed: leaked, never freed.
            std::mem::forget(std::mem::take(&mut self.bufs));
            std::mem::forget(std::mem::take(&mut self.slots));
        } else {
            // SAFETY: allocated in `Ring::new` with this layout; no receive is in flight to read it.
            unsafe { std::alloc::dealloc(self.entries.as_ptr().cast(), entries_layout()) };
        }
    }
}

thread_local! {
    static RING: RefCell<Option<Ring>> = const { RefCell::new(None) };
    /// This thread could not make a ring; its connections stay on epoll.
    static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The address of this thread's ring cell, which names the ring a connection belongs to.
fn here() -> usize {
    RING.with(|cell| cell as *const _ as usize)
}

/// Whether this thread has a ring and a task driving it, making them where it has none.
fn ready() -> bool {
    if REFUSED.with(std::cell::Cell::get) {
        return false;
    }
    let current = matches!(
        tokio::runtime::Handle::try_current().map(|handle| handle.runtime_flavor()),
        Ok(tokio::runtime::RuntimeFlavor::CurrentThread)
    );
    let made = current
        && RING.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                match Ring::new() {
                    Ok(ring) => *slot = Some(ring),
                    Err(error) => {
                        static ONCE: std::sync::Once = std::sync::Once::new();
                        ONCE.call_once(|| tracing::warn!(%error, "corten::uring: no io_uring; connections use epoll"));
                        return false;
                    }
                }
            }
            let ring = slot.as_mut().expect("made above");
            if !ring.driving {
                // The ring's own descriptor, which epoll reports readable (edge-triggered) each time
                // a receive completes into deferred work, as an eventfd the ring signals is not:
                // that is signaled for the first only, until completions are posted.
                // SAFETY: a plain system call; the descriptor is owned below.
                let fd = unsafe { libc::fcntl(ring.uring.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
                if fd < 0 {
                    return false;
                }
                // SAFETY: a new descriptor no one else owns.
                let fd = unsafe { OwnedFd::from_raw_fd(fd) };
                let Ok(watched) = tokio::io::unix::AsyncFd::with_interest(fd, tokio::io::Interest::READABLE) else {
                    return false;
                };
                ring.driving = true;
                tokio::spawn(drive(watched));
            }
            true
        });
    if !made {
        REFUSED.with(|refused| refused.set(true));
    }
    made
}

/// Ends with its driver: the next connection on the thread starts another.
struct Driving;

impl Drop for Driving {
    fn drop(&mut self) {
        let _ = RING.try_with(|cell| {
            if let Ok(mut ring) = cell.try_borrow_mut() {
                if let Some(ring) = ring.as_mut() {
                    ring.driving = false;
                    ring.parked = false;
                    ring.driver = None;
                }
            }
        });
    }
}

async fn drive(watched: tokio::io::unix::AsyncFd<OwnedFd>) {
    let _driving = Driving;
    let mut wakes = Vec::new();
    loop {
        let busy = RING.with(|cell| {
            let mut ring = cell.borrow_mut();
            let ring = ring.as_mut().expect("the ring outlives its driver");
            let busy = ring.turn();
            std::mem::swap(&mut wakes, &mut ring.wakes);
            busy
        });
        for waker in wakes.drain(..) {
            waker.wake();
        }
        if busy {
            // Behind the tasks this turn woke, so what they write goes in the next turn's enter.
            let mut yielded = false;
            std::future::poll_fn(|cx| {
                if yielded {
                    return Poll::Ready(());
                }
                yielded = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            continue;
        }
        std::future::poll_fn(|cx| {
            // What epoll has reported is let go before the ring is looked at, so a receive that
            // completes after the look is reported again and wakes this task.
            loop {
                match watched.poll_read_ready(cx) {
                    Poll::Ready(Ok(mut guard)) => guard.clear_ready(),
                    Poll::Ready(Err(error)) => panic!("corten::uring: watching the ring failed: {error}"),
                    Poll::Pending => break,
                }
            }
            RING.with(|cell| {
                let mut ring = cell.borrow_mut();
                let ring = ring.as_mut().expect("the ring outlives its driver");
                if ring.has_work() {
                    trace!("has work");
                    ring.parked = false;
                    return Poll::Ready(());
                }
                match &ring.driver {
                    Some(driver) if driver.will_wake(cx.waker()) => {}
                    _ => ring.driver = Some(cx.waker().clone()),
                }
                trace!("park");
                ring.parked = true;
                Poll::Pending
            })
        })
        .await;
    }
}

/// A TCP connection read and written through its worker's ring, or through Tokio where there
/// is none (see the module).
pub enum Stream {
    Ring(Ringed),
    Plain(tokio::net::TcpStream),
}

/// A connection on its worker's ring.
pub struct Ringed {
    idx: u32,
    ring: usize,
}

impl Stream {
    /// Takes an accepted connection off Tokio's reactor and onto this worker's ring, or gives it
    /// back as it was where the worker has no ring.
    pub fn new(tcp: tokio::net::TcpStream) -> io::Result<Stream> {
        if !ready() {
            return Ok(Stream::Plain(tcp));
        }
        let fd = tcp.into_std()?.into_raw_fd();
        let idx = RING.with(|cell| {
            let mut ring = cell.borrow_mut();
            let ring = ring.as_mut().expect("made by ready");
            let idx = match ring.free.pop() {
                Some(idx) => {
                    ring.slots[idx as usize].fd = fd;
                    idx
                }
                None => {
                    ring.slots.push(Slot::new(fd));
                    (ring.slots.len() - 1) as u32
                }
            };
            ring.arm(idx);
            idx
        });
        Ok(Stream::Ring(Ringed { idx, ring: here() }))
    }
}

impl Ringed {
    fn with<T>(&self, f: impl FnOnce(&mut Ring, u32) -> T) -> io::Result<T> {
        RING.with(|cell| {
            if cell as *const _ as usize != self.ring {
                return Err(io::Error::other("corten::uring: a connection was used off its worker's thread"));
            }
            let mut ring = cell.borrow_mut();
            Ok(f(ring.as_mut().expect("a connection's ring outlives it"), self.idx))
        })
    }
}

fn set(slot: &mut Option<Waker>, cx: &Context<'_>) {
    match slot {
        Some(waker) if waker.will_wake(cx.waker()) => {}
        _ => *slot = Some(cx.waker().clone()),
    }
}

impl AsyncRead for Ringed {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let read = self.with(|ring, idx| {
            let mut took = false;
            let mut freed = false;
            while buf.remaining() > 0 {
                let slot = &mut ring.slots[idx as usize];
                let Some(&(bid, len)) = slot.held.front() else { break };
                let held = if bid == OWN { &slot.own[..len as usize] } else { &ring.bufs[usize::from(bid) * BUF_LEN..][..len as usize] };
                let n = buf.remaining().min(held.len() - slot.at);
                buf.put_slice(&held[slot.at..slot.at + n]);
                slot.at += n;
                took = true;
                if slot.at == len as usize {
                    slot.held.pop_front();
                    slot.at = 0;
                    if bid != OWN {
                        ring.offer(bid);
                        freed = true;
                    }
                }
            }
            if freed {
                ring.publish();
            }
            let slot = &mut ring.slots[idx as usize];
            trace!("read {idx} took={took} held={} armed={} eof={}", slot.held.len(), slot.armed, slot.eof);
            if took {
                // A receive paused for what it held goes on once that has been read.
                if slot.held.is_empty() && !slot.armed && !slot.eof && slot.rerr.is_none() {
                    ring.arm(idx);
                }
                return Poll::Ready(Ok(()));
            }
            if let Some(error) = slot.rerr.take() {
                return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
            }
            if slot.eof || buf.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
            set(&mut slot.reader, cx);
            if !slot.armed {
                ring.arm(idx);
            }
            Poll::Pending
        });
        read.unwrap_or_else(|error| Poll::Ready(Err(error)))
    }
}

impl Ringed {
    fn write(&self, cx: &Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let len: usize = parts.iter().map(|part| part.len()).sum();
        let wrote = self.with(|ring, idx| {
            trace!("write {idx} len={len}");
            let slot = &mut ring.slots[idx as usize];
            if let Some(error) = slot.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
            }
            if len == 0 {
                return Poll::Ready(Ok(0));
            }
            if slot.sending {
                if !slot.more.is_empty() && slot.more.len() + slot.out.len() - slot.sent + len > QUEUED_MOST {
                    set(&mut slot.writer, cx);
                    return Poll::Pending;
                }
                for part in parts {
                    slot.more.extend_from_slice(part);
                }
            } else {
                slot.out.clear();
                slot.sent = 0;
                for part in parts {
                    slot.out.extend_from_slice(part);
                }
                ring.send(idx);
            }
            Poll::Ready(Ok(len))
        });
        wrote.unwrap_or_else(|error| Poll::Ready(Err(error)))
    }
}

impl AsyncWrite for Ringed {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        self.write(cx, &[io::IoSlice::new(data)])
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.write(cx, parts)
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let flushed = self.with(|ring, idx| {
            let entered = ring.entered;
            let slot = &mut ring.slots[idx as usize];
            if let Some(error) = slot.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
            }
            trace!("flush {idx} sending={} turn={} entered={entered}", slot.sending, slot.turn);
            // Handed to the kernel in an enter and not done: it waits on the client.
            if slot.sending && slot.turn < entered {
                set(&mut slot.writer, cx);
                return Poll::Pending;
            }
            Poll::Ready(Ok(()))
        });
        flushed.unwrap_or_else(|error| Poll::Ready(Err(error)))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let shut = self.with(|ring, idx| {
            let slot = &mut ring.slots[idx as usize];
            if let Some(error) = slot.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
            }
            if slot.sending {
                set(&mut slot.writer, cx);
                return Poll::Pending;
            }
            // SAFETY: a plain system call on the slot's own descriptor.
            let shut = unsafe { libc::shutdown(slot.fd, libc::SHUT_WR) };
            Poll::Ready(if shut == 0 { Ok(()) } else { Err(io::Error::last_os_error()) })
        });
        shut.unwrap_or_else(|error| Poll::Ready(Err(error)))
    }
}

impl Drop for Ringed {
    fn drop(&mut self) {
        // Off its thread, or as the thread ends and its ring is gone, the slot is left: the ring
        // closes what it holds as it drops.
        let _ = RING.try_with(|cell| {
            if cell as *const _ as usize != self.ring {
                return;
            }
            let Ok(mut ring) = cell.try_borrow_mut() else { return };
            let Some(ring) = ring.as_mut() else { return };
            let idx = self.idx;
            let slot = &mut ring.slots[idx as usize];
            slot.dropped = true;
            slot.reader = None;
            slot.writer = None;
            let held: Vec<u16> = slot.held.drain(..).map(|(bid, _)| bid).filter(|&bid| bid != OWN).collect();
            let cancel = slot.armed && !slot.canceling;
            let idle = slot.ops == 0;
            for bid in held {
                ring.offer(bid);
            }
            ring.publish();
            if cancel {
                ring.cancel(idx);
            }
            if idle {
                ring.release(idx);
            }
        });
    }
}

impl AsyncRead for Stream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Ring(ringed) => Pin::new(ringed).poll_read(cx, buf),
            Stream::Plain(tcp) => Pin::new(tcp).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Ring(ringed) => Pin::new(ringed).poll_write(cx, data),
            Stream::Plain(tcp) => Pin::new(tcp).poll_write(cx, data),
        }
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Ring(ringed) => Pin::new(ringed).poll_write_vectored(cx, parts),
            Stream::Plain(tcp) => Pin::new(tcp).poll_write_vectored(cx, parts),
        }
    }

    fn is_write_vectored(&self) -> bool {
        match self {
            Stream::Ring(ringed) => ringed.is_write_vectored(),
            Stream::Plain(tcp) => tcp.is_write_vectored(),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Ring(ringed) => Pin::new(ringed).poll_flush(cx),
            Stream::Plain(tcp) => Pin::new(tcp).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Ring(ringed) => Pin::new(ringed).poll_shutdown(cx),
            Stream::Plain(tcp) => Pin::new(tcp).poll_shutdown(cx),
        }
    }
}

#[cfg(test)]
mod tests;
