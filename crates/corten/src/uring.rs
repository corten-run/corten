//! PROTOTYPE: a per-core worker's TCP connections read and written through the io_uring its own
//! loop waits in (`host.rs`, `CORTEN_EXP_LOOP=ring`). From evidence/307c1de3e1, whose ring was
//! driven by a Tokio task and waited for through epoll; here the loop enters the ring itself, so
//! the ring defers its task work to that enter (`IORING_SETUP_DEFER_TASKRUN`), and the enter that
//! submits a turn's sends is the one that waits, with the next timer as its timeout.
#![allow(unsafe_code)]
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use io_uring::types::{BufRingEntry, Fd, SubmitArgs, Timespec};
use io_uring::{cqueue, opcode, squeue, EnterFlags, IoUring};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::runtime::event_loop::Unparker;

/// Submission queue entries; the completion queue has [`CQ_ENTRIES`].
const ENTRIES: u32 = 512;
const CQ_ENTRIES: u32 = 4096;
/// Provided buffers a worker, each [`BUF_LEN`] bytes: 8 MiB.
pub const BUFS: u16 = 2048;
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
/// The socket's buffer was full: waits for room, then sends the rest.
const OP_ROOM: u64 = 3;
/// Completions nothing waits for: cancels and closes.
const IGNORED: u64 = u64::MAX;
/// The poll of Tokio's own epoll descriptor.
const WATCH: u64 = u64::MAX - 1;

/// What the experiment varies (`CORTEN_EXP_TUNE=round,gather=50,from=4,eager=8`).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Tune {
    /// Tokio's next wait is rounded up to a millisecond, as its own loop rounds it.
    pub(crate) round: bool,
    gather: u32,
    gather_from: usize,
    /// Sends queued before they are handed over in the middle of a tick, zero for never.
    eager: usize,
}

impl Tune {
    pub(crate) fn read() -> Tune {
        let mut tune = Tune { gather_from: 4, ..Tune::default() };
        for part in std::env::var("CORTEN_EXP_TUNE").unwrap_or_default().split(',').filter(|part| !part.is_empty()) {
            let (name, value) = part.split_once('=').unwrap_or((part, "0"));
            let value: u32 = value.parse().expect("CORTEN_EXP_TUNE: a number");
            match name {
                "round" => tune.round = true,
                "gather" => tune.gather = value,
                "from" => tune.gather_from = value as usize,
                "eager" => tune.eager = value as usize,
                _ => panic!("CORTEN_EXP_TUNE: {name}"),
            }
        }
        tune
    }
}

const MSG_NOSIGNAL: i32 = libc::MSG_NOSIGNAL;
/// A send that finds no room fails at once, so every send has completed when the enter that
/// submits it returns, and the wait can ask for one completion more than those.
const MSG_DONTWAIT: i32 = libc::MSG_DONTWAIT;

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
    /// The send in flight found no room: it goes on once the client has read.
    blocked: bool,
    /// A send is in flight, of `out[sent..]`.
    sending: bool,
    out: Vec<u8>,
    sent: usize,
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
            blocked: false,
            sending: false,
            out: Vec::new(),
            sent: 0,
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
    /// Reached by pointer alone, never through a reference to it all: the kernel writes here.
    bufs: NonNull<u8>,
    entries: NonNull<BufRingEntry>,
    tail: u16,
    /// Sends queued since the completions were last taken whose completion nothing waits for: zero
    /// once a write or a close waits behind one of them, so that one ends the loop's wait.
    sends: usize,
    /// Tokio's epoll descriptor, polled so its readiness ends the wait.
    watched: RawFd,
    remote: Arc<Remote>,
    tune: Tune,
    /// Receives taken at the last look.
    received: usize,
    /// The kernel waits for several completions for a while (Linux 6.12).
    gathers: bool,
    wakes: Vec<Waker>,
    done: Vec<(u64, i32, u32)>,
}

fn bufs_layout() -> std::alloc::Layout {
    std::alloc::Layout::from_size_align(usize::from(BUFS) * BUF_LEN, 4096).expect("a valid layout")
}

/// `layout` of zeroes, never empty.
fn zeroed(layout: std::alloc::Layout) -> io::Result<NonNull<u8>> {
    assert!(layout.size() > 0);
    // SAFETY: the layout's size is not zero.
    NonNull::new(unsafe { std::alloc::alloc_zeroed(layout) }).ok_or_else(|| io::ErrorKind::OutOfMemory.into())
}

fn entries_layout() -> std::alloc::Layout {
    std::alloc::Layout::from_size_align(usize::from(BUFS) * std::mem::size_of::<BufRingEntry>(), 4096).expect("a valid layout")
}

impl Ring {
    fn new(watched: RawFd, unpark: Unparker, tune: Tune) -> io::Result<Ring> {
        let uring = IoUring::builder()
            .setup_single_issuer()
            .setup_defer_taskrun()
            .setup_cqsize(CQ_ENTRIES)
            .build(ENTRIES)?;
        let gathers = uring.params().is_feature_min_timeout();
        let bufs = zeroed(bufs_layout())?;
        let entries = zeroed(entries_layout())?.cast::<BufRingEntry>();
        let mut ring = Ring {
            uring,
            slots: Vec::new(),
            free: Vec::new(),
            bufs,
            entries,
            tail: 0,
            sends: 0,
            watched,
            remote: Arc::new(Remote {
                id: RINGS.fetch_add(1, Ordering::Relaxed),
                dropped: Mutex::new(Vec::new()),
                any: AtomicBool::new(false),
                unpark,
            }),
            tune,
            received: 0,
            gathers,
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
        ring.watch();
        Ok(ring)
    }

    fn watch(&mut self) {
        let entry = opcode::PollAdd::new(Fd(self.watched), libc::POLLIN as u32).multi(true).build().user_data(WATCH);
        self.push(&entry);
    }

    fn buf(&self, bid: u16) -> NonNull<u8> {
        assert!(bid < BUFS);
        // SAFETY: inside the allocation, as `bid` is one of its `BUFS` buffers.
        unsafe { self.bufs.add(usize::from(bid) * BUF_LEN) }
    }

    /// Puts buffer `bid` back in the ring; the kernel sees it once the tail is published.
    fn offer(&mut self, bid: u16) {
        let addr = self.buf(bid).as_ptr() as u64;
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
    }

    /// Hands the kernel what is queued.
    fn enter(&mut self) {
        let queued = self.uring.submission().len() as u32;
        // SAFETY: no argument.
        match unsafe { self.uring.submitter().enter::<libc::sigset_t>(queued, 0, EnterFlags::GETEVENTS.bits(), None) } {
            Ok(_) => {}
            Err(error) if matches!(error.raw_os_error(), Some(libc::EINTR | libc::EAGAIN | libc::EBUSY)) => {}
            Err(error) => panic!("corten::uring: io_uring_enter failed: {error}"),
        }
    }

    /// Hands the kernel what is queued and waits for a completion, for `timeout` at most.
    fn wait(&mut self, timeout: Option<Duration>) {
        if timeout == Some(Duration::ZERO) {
            return self.enter();
        }
        let spec = timeout.map(Timespec::from);
        let mut args = match &spec {
            Some(spec) => SubmitArgs::new().timespec(spec),
            None => SubmitArgs::new(),
        };
        let mut want = self.sends + 1;
        // A turn that did `gather_from` things or more is followed by more of the same: wait for
        // half as many, for `gather` microseconds at most, and then for one.
        let did = self.sends.max(self.received);
        if self.gathers && self.tune.gather > 0 && did >= self.tune.gather_from && (self.sends > 0 || self.received > 0) {
            let most = timeout.map_or(u128::MAX, |timeout| timeout.as_micros()).min(self.tune.gather.into());
            if most > 0 {
                want = self.sends + (did / 2).max(1);
                args = args.min_wait_usec(most as u32);
            }
        }
        match self.uring.submitter().submit_with_args(want, &args) {
            Ok(_) => {}
            Err(error) if matches!(error.raw_os_error(), Some(libc::ETIME | libc::EINTR | libc::EAGAIN | libc::EBUSY)) => {}
            Err(error) => panic!("corten::uring: io_uring_enter failed: {error}"),
        }
    }

    fn arm(&mut self, idx: u32) {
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
        let slot = &mut self.slots[idx as usize];
        slot.sending = true;
        slot.ops += 1;
        let waited = slot.writer.is_some() || !slot.more.is_empty() || slot.dropped;
        self.sends = if waited { 0 } else { self.sends + 1 };
        let rest = &slot.out[slot.sent..];
        let entry = opcode::Send::new(Fd(slot.fd), rest.as_ptr(), rest.len() as u32)
            .flags(MSG_NOSIGNAL | MSG_DONTWAIT)
            .build()
            .user_data(data(idx, OP_SEND));
        self.push(&entry);
        if self.tune.eager > 0 && self.uring.submission().len() >= self.tune.eager {
            self.enter();
        }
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
        if user_data == IGNORED {
            return;
        }
        if user_data == WATCH {
            // The tick this completion is delivered in looks at Tokio's epoll itself.
            if !cqueue::more(flags) {
                self.watch();
            }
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
                    self.received += 1;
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
                slot.blocked = false;
                if res == -libc::EAGAIN && !slot.dropped {
                    slot.sending = true;
                    slot.blocked = true;
                    slot.ops += 1;
                    let entry = opcode::PollAdd::new(Fd(slot.fd), libc::POLLOUT as u32).build().user_data(data(idx, OP_ROOM));
                    self.push(&entry);
                    return;
                }
                if res < 0 {
                    slot.serr = Some(-res);
                    slot.out.clear();
                    slot.more.clear();
                    slot.sent = 0;
                } else {
                    slot.sent += res as usize;
                    if slot.sent < slot.out.len() && !slot.dropped {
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
            _ => {
                slot.ops -= 1;
                slot.sending = false;
                if !slot.dropped {
                    self.send(idx);
                    return;
                }
            }
        }
        let slot = &self.slots[idx as usize];
        if slot.dropped && slot.ops == 0 {
            self.release(idx);
        }
    }

    /// The connection was dropped: its socket closes once nothing in flight names it.
    fn abandon(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        slot.dropped = true;
        if slot.sending {
            self.sends = 0;
        }
        // A client that does not read would keep the socket open for ever: what it has not made
        // room for by now is given up, as a closed `TcpStream` gives up what it did not accept.
        let blocked = slot.blocked;
        slot.reader = None;
        slot.writer = None;
        let held: Vec<u16> = slot.held.drain(..).map(|(bid, _)| bid).filter(|&bid| bid != OWN).collect();
        let cancel = slot.armed && !slot.canceling;
        let idle = slot.ops == 0;
        for bid in held {
            self.offer(bid);
        }
        self.publish();
        if cancel {
            self.cancel(idx);
        }
        if blocked {
            let entry = opcode::AsyncCancel::new(data(idx, OP_ROOM)).build().user_data(IGNORED).flags(squeue::Flags::SKIP_SUCCESS);
            self.push(&entry);
        }
        if idle {
            self.release(idx);
        }
    }

    /// Takes every completion, leaving the wakers of the tasks they are for in `wakes`.
    fn reap(&mut self) {
        self.sends = 0;
        self.received = 0;
        if self.remote.any.swap(false, Ordering::Acquire) {
            let remote = self.remote.clone();
            let dropped = std::mem::take(&mut *remote.dropped.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            dropped.into_iter().for_each(|idx| self.abandon(idx));
        }
        let mut done = std::mem::take(&mut self.done);
        done.extend(self.uring.completion().map(|cqe| (cqe.user_data(), cqe.result(), cqe.flags())));
        for (user_data, res, flags) in done.drain(..) {
            self.complete(user_data, res, flags);
        }
        self.done = done;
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
            std::mem::forget(std::mem::take(&mut self.slots));
        } else {
            // SAFETY: allocated in `Ring::new` with these layouts; no receive is in flight to use them.
            unsafe {
                std::alloc::dealloc(self.entries.as_ptr().cast(), entries_layout());
                std::alloc::dealloc(self.bufs.as_ptr(), bufs_layout());
            }
        }
    }
}

/// What a connection knows its ring by, and where it says it was dropped on another thread.
struct Remote {
    /// Never used twice, unlike a thread's or a ring's address.
    id: u64,
    dropped: Mutex<Vec<u32>>,
    any: AtomicBool,
    unpark: Unparker,
}

static RINGS: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static RING: RefCell<Option<Ring>> = const { RefCell::new(None) };
}

/// Makes this thread's ring, for the loop about to run on it, watching Tokio's epoll descriptor.
pub(crate) fn start(watched: RawFd, unpark: Unparker, tune: Tune) -> io::Result<()> {
    let ring = Ring::new(watched, unpark, tune)?;
    RING.with(|cell| *cell.borrow_mut() = Some(ring));
    Ok(())
}

/// Wakes the tasks whose reads and writes have completed. Called inside a tick.
pub(crate) fn deliver(wakes: &mut Vec<Waker>) {
    RING.with(|cell| {
        let mut ring = cell.borrow_mut();
        let ring = ring.as_mut().expect("started with the loop");
        ring.reap();
        std::mem::swap(wakes, &mut ring.wakes);
    });
    wakes.drain(..).for_each(Waker::wake);
}

/// Submits what the tick's tasks queued and waits for a completion, for `timeout` at most.
pub(crate) fn wait(timeout: Option<Duration>) {
    RING.with(|cell| cell.borrow_mut().as_mut().expect("started with the loop").wait(timeout));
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
    remote: Arc<Remote>,
}

impl Stream {
    /// Takes an accepted connection off Tokio's reactor and onto this worker's ring, or gives it
    /// back as it was where the worker has no ring.
    pub fn new(tcp: tokio::net::TcpStream) -> io::Result<Stream> {
        if !RING.with(|cell| cell.borrow().is_some()) {
            return Ok(Stream::Plain(tcp));
        }
        let fd = tcp.into_std()?.into_raw_fd();
        let ringed = RING.with(|cell| {
            let mut ring = cell.borrow_mut();
            let ring = ring.as_mut().expect("looked for above");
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
            Ringed { idx, remote: ring.remote.clone() }
        });
        Ok(Stream::Ring(ringed))
    }
}

impl Ringed {
    fn with<T>(&self, f: impl FnOnce(&mut Ring, u32) -> T) -> io::Result<T> {
        RING.with(|cell| {
            match cell.borrow_mut().as_mut() {
                Some(ring) if ring.remote.id == self.remote.id => Ok(f(ring, self.idx)),
                _ => Err(io::Error::other("corten::uring: a connection was used off its worker's thread")),
            }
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
                let held = if bid == OWN {
                    &slot.own[..len as usize]
                } else {
                    let (at, len) = (ring.bufs.as_ptr(), (len as usize).min(BUF_LEN));
                    assert!(bid < BUFS);
                    // SAFETY: inside the allocation; the kernel filled `len` bytes of it and writes
                    // here again only once the buffer is offered back, below.
                    unsafe { std::slice::from_raw_parts(at.add(usize::from(bid) * BUF_LEN), len) }
                };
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
                ring.sends = 0;
                    return Poll::Pending;
                }
                for part in parts {
                    slot.more.extend_from_slice(part);
                }
                ring.sends = 0;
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
            let slot = &mut ring.slots[idx as usize];
            if let Some(error) = slot.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
            }
            if slot.blocked {
                set(&mut slot.writer, cx);
                ring.sends = 0;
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
                ring.sends = 0;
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
        let here = RING.try_with(|cell| match cell.try_borrow_mut().as_deref_mut() {
            Ok(Some(ring)) if ring.remote.id == self.remote.id => {
                ring.abandon(self.idx);
                true
            }
            _ => false,
        });
        if here != Ok(true) {
            // Another thread (or the ring is in use up the stack, or gone, which closed it): its
            // worker closes it at its next turn.
            self.remote.dropped.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(self.idx);
            self.remote.any.store(true, Ordering::Release);
            self.remote.unpark.unpark();
        }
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
