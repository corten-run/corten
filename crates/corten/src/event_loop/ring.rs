//! A loop's io_uring (PROTOTYPE, `CORTEN_EXP_LOOP_URING=1`): its connections' reads and writes,
//! its listeners' readiness and its wake, handed to the kernel in one `io_uring_enter` a turn, which
//! is also the loop's wait (with the nearest wait's deadline as its timeout).
//!
//! **Receives.** One multishot receive a connection, armed when it is accepted, takes buffers from
//! a ring of provided buffers ([`BUFS`] of [`BUF_LEN`] bytes a loop) as data arrives, so a waiting
//! connection holds no read buffer and a request costs no receive of its own. A read copies what
//! the buffers hold into the connection's own buffer and gives them back. A connection that holds
//! [`HELD_MOST`] buffers unread has its receive canceled until it has read them; where the ring has
//! no buffer left (`ENOBUFS`) its next receive is a single one into a buffer of its own.
//!
//! **Sends.** A write copies into the connection's send buffer and queues a send; a write while
//! one is in flight is gathered behind it and goes in one send when it completes. A flush is done
//! once nothing the kernel has been handed waits on the socket: a send still queued for this
//! turn's enter counts as taken, so a send that has to wait for the client shows at the next flush.
//!
//! **Readiness.** A listening socket and the loop's eventfd are watched by multishot polls whose
//! completions set a [`Reg`]'s readiness as epoll's events do.
use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU16, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use io_uring::types::{BufRingEntry, Fd, SubmitArgs, Timespec};
use io_uring::{cqueue, opcode, squeue, EnterFlags, IoUring};

/// Submission queue entries; the completion queue has [`CQ_ENTRIES`].
const ENTRIES: u32 = 1024;
const CQ_ENTRIES: u32 = 8192;
/// Provided buffers a loop, each [`BUF_LEN`] bytes: 4 MiB.
const BUFS: u16 = 1024;
const BUF_LEN: usize = 4096;
const BGID: u16 = 0;
/// Buffers a connection holds unread before its receive is paused.
const HELD_MOST: usize = 4;
/// Bytes a connection may have queued to send before a write waits.
const QUEUED_MOST: usize = 256 * 1024;
/// A send buffer larger than this is given up once it has gone.
const SEND_KEPT: usize = 16 * 1024;
/// The held entry for a single receive into the connection's own buffer.
const OWN: u16 = u16::MAX;

const OP_RECV: u64 = 0;
const OP_SEND: u64 = 1;
const OP_OWN: u64 = 2;
/// A multishot poll for a registration (its key above the three bits).
const OP_POLL: u64 = 3;
/// The loop's eventfd.
const OP_WAKE: u64 = 4;
/// Completions nothing waits for: cancels and closes.
const IGNORED: u64 = u64::MAX;

fn data(idx: u64, op: u64) -> u64 {
    (idx << 3) | op
}

/// One connection's place on the ring.
struct Slot {
    fd: RawFd,
    /// Operations the kernel holds that name this slot: it is closed and reused only once they
    /// have completed.
    ops: u32,
    dropped: bool,
    armed: bool,
    canceling: bool,
    direct: bool,
    own: Vec<u8>,
    held: VecDeque<(u16, u32)>,
    at: usize,
    eof: bool,
    rerr: Option<i32>,
    reader: Option<Waker>,
    sending: bool,
    out: Vec<u8>,
    sent: usize,
    turn: u64,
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

pub(super) struct Ring {
    uring: IoUring,
    slots: Vec<Slot>,
    free: Vec<u32>,
    bufs: Box<[u8]>,
    entries: NonNull<BufRingEntry>,
    tail: u16,
    /// Enters made so far.
    entered: u64,
    /// The next turn enters even with nothing queued.
    force: bool,
    /// Wakers to wake once the ring is no longer borrowed.
    pub(super) wakes: Vec<Waker>,
    /// Poll completions for registrations: key and `poll` events.
    pub(super) polled: Vec<(u64, u32)>,
    done: Vec<(u64, i32, u32)>,
    wake_fd: RawFd,
}

fn entries_layout() -> std::alloc::Layout {
    std::alloc::Layout::from_size_align(usize::from(BUFS) * std::mem::size_of::<BufRingEntry>(), 4096).expect("a valid layout")
}

impl Ring {
    /// A ring that watches `wake` (the loop's eventfd).
    pub(super) fn new(wake: RawFd) -> io::Result<Ring> {
        let uring = IoUring::builder()
            .setup_single_issuer()
            .setup_defer_taskrun()
            .setup_taskrun_flag()
            .setup_cqsize(CQ_ENTRIES)
            .build(ENTRIES)?;
        if !uring.params().is_feature_ext_arg() {
            return Err(io::Error::other("io_uring without IORING_FEAT_EXT_ARG"));
        }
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
            wakes: Vec::new(),
            polled: Vec::new(),
            done: Vec::new(),
            wake_fd: wake,
        };
        // SAFETY: the entries stay allocated until the ring is gone (and are leaked rather than
        // freed while the kernel may still read them).
        unsafe { ring.uring.submitter().register_buf_ring_with_flags(entries.as_ptr() as u64, BUFS, BGID, 0)? };
        for bid in 0..BUFS {
            ring.offer(bid);
        }
        ring.publish();
        ring.watch_wake();
        Ok(ring)
    }

    fn watch_wake(&mut self) {
        let entry = opcode::PollAdd::new(Fd(self.wake_fd), libc::POLLIN as u32).multi(true).build().user_data(data(0, OP_WAKE));
        self.push(&entry);
    }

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
            self.enter(false, None);
        }
    }

    /// Hands the kernel what is queued and runs the completions it has deferred; with `wait`,
    /// waits for one completion or until `timeout` passes.
    fn enter(&mut self, wait: bool, timeout: Option<Duration>) {
        let result = if !wait {
            let queued = self.uring.submission().len() as u32;
            // SAFETY: no argument.
            unsafe { self.uring.submitter().enter::<libc::sigset_t>(queued, 0, EnterFlags::GETEVENTS.bits(), None) }
        } else if let Some(timeout) = timeout {
            let spec = Timespec::new().sec(timeout.as_secs()).nsec(timeout.subsec_nanos());
            let args = SubmitArgs::new().timespec(&spec);
            self.uring.submitter().submit_with_args(1, &args)
        } else {
            self.uring.submitter().submit_and_wait(1)
        };
        match result {
            Ok(_) => self.entered += 1,
            Err(error) if matches!(error.raw_os_error(), Some(libc::ETIME)) => self.entered += 1,
            Err(error) if matches!(error.raw_os_error(), Some(libc::EINTR | libc::EAGAIN | libc::EBUSY)) => self.force = true,
            Err(error) => panic!("corten: a loop's io_uring_enter failed: {error}"),
        }
    }

    /// One turn's enter (waiting, as the loop asks) and every completion taken.
    pub(super) fn turn(&mut self, wait: bool, timeout: Option<Duration>) {
        let (queued, taskrun, overflow) = {
            let sq = self.uring.submission();
            (sq.len(), sq.taskrun(), sq.cq_overflow())
        };
        let force = std::mem::take(&mut self.force);
        if wait && timeout != Some(Duration::ZERO) {
            if self.uring.completion().is_empty() {
                self.enter(true, timeout);
            }
        } else if queued > 0 || taskrun || overflow || force {
            self.enter(false, None);
        }
        let mut done = std::mem::take(&mut self.done);
        done.extend(self.uring.completion().map(|cqe| (cqe.user_data(), cqe.result(), cqe.flags())));
        for (user_data, res, flags) in done.drain(..) {
            self.complete(user_data, res, flags);
        }
        self.done = done;
    }

    /// Starts watching `fd` for `key`'s registration.
    pub(super) fn poll(&mut self, fd: RawFd, key: u64) {
        let events = (libc::POLLIN | libc::POLLOUT | libc::POLLRDHUP) as u32;
        let entry = opcode::PollAdd::new(Fd(fd), events).multi(true).build().user_data(data(key, OP_POLL));
        self.push(&entry);
    }

    pub(super) fn unpoll(&mut self, key: u64) {
        let entry = opcode::PollRemove::new(data(key, OP_POLL)).build().user_data(IGNORED).flags(squeue::Flags::SKIP_SUCCESS);
        self.push(&entry);
    }

    /// Re-arms a poll the kernel ended (its multishot stopped) for a registration still held.
    pub(super) fn repoll(&mut self, fd: RawFd, key: u64) {
        self.poll(fd, key);
    }

    /// Puts an accepted connection on the ring; its slot.
    pub(super) fn add(&mut self, fd: OwnedFd) -> u32 {
        use std::os::fd::IntoRawFd;
        let fd = fd.into_raw_fd();
        let idx = match self.free.pop() {
            Some(idx) => {
                self.slots[idx as usize].fd = fd;
                idx
            }
            None => {
                self.slots.push(Slot::new(fd));
                (self.slots.len() - 1) as u32
            }
        };
        self.arm(idx);
        idx
    }

    fn arm(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        slot.armed = true;
        slot.ops += 1;
        let fd = Fd(slot.fd);
        let entry = if slot.direct {
            slot.own.resize(BUF_LEN, 0);
            opcode::Recv::new(fd, slot.own.as_mut_ptr(), BUF_LEN as u32).build().user_data(data(u64::from(idx), OP_OWN))
        } else {
            opcode::RecvMulti::new(fd, BGID).build().user_data(data(u64::from(idx), OP_RECV))
        };
        self.push(&entry);
    }

    fn cancel(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        slot.canceling = true;
        let op = if slot.direct { OP_OWN } else { OP_RECV };
        let entry =
            opcode::AsyncCancel::new(data(u64::from(idx), op)).build().user_data(IGNORED).flags(squeue::Flags::SKIP_SUCCESS);
        self.push(&entry);
    }

    fn send(&mut self, idx: u32) {
        let entered = self.entered;
        let slot = &mut self.slots[idx as usize];
        slot.sending = true;
        slot.ops += 1;
        slot.turn = entered;
        let rest = &slot.out[slot.sent..];
        let entry = opcode::Send::new(Fd(slot.fd), rest.as_ptr(), rest.len() as u32)
            .flags(libc::MSG_NOSIGNAL | libc::MSG_WAITALL)
            .build()
            .user_data(data(u64::from(idx), OP_SEND));
        self.push(&entry);
    }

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
        let op = user_data & 7;
        if op == OP_WAKE {
            // A wake from another thread: the turn takes the remote queue. A poll the kernel ended
            // is set again.
            if !cqueue::more(flags) {
                self.watch_wake();
            }
            return;
        }
        if op == OP_POLL {
            // The loop sets the registration's readiness (and re-arms an ended poll if it is held).
            let events = if res < 0 { (libc::POLLERR | libc::POLLHUP) as u32 } else { res as u32 };
            let ended = !cqueue::more(flags);
            self.polled.push((user_data >> 3, if ended { events | ENDED } else { events }));
            return;
        }
        let idx = (user_data >> 3) as u32;
        let slot = &mut self.slots[idx as usize];
        match op {
            OP_RECV | OP_OWN => {
                let own = op == OP_OWN;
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
                    let bid =
                        if own { OWN } else { cqueue::buffer_select(flags).expect("a receive from the ring names its buffer") };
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
                    if !slot.more.is_empty() && !slot.dropped {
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
            _ => unreachable!("an operation the loop does not make"),
        }
        let slot = &self.slots[idx as usize];
        if slot.dropped && slot.ops == 0 {
            self.release(idx);
        }
    }

    pub(super) fn read(&mut self, idx: u32, cx: &mut Context<'_>, buf: &mut tokio::io::ReadBuf<'_>) -> Poll<io::Result<()>> {
        let mut took = false;
        let mut freed = false;
        while buf.remaining() > 0 {
            let slot = &mut self.slots[idx as usize];
            let Some(&(bid, len)) = slot.held.front() else { break };
            let held =
                if bid == OWN { &slot.own[..len as usize] } else { &self.bufs[usize::from(bid) * BUF_LEN..][..len as usize] };
            let n = buf.remaining().min(held.len() - slot.at);
            buf.put_slice(&held[slot.at..slot.at + n]);
            slot.at += n;
            took = true;
            if slot.at == len as usize {
                slot.held.pop_front();
                slot.at = 0;
                if bid != OWN {
                    self.offer(bid);
                    freed = true;
                }
            }
        }
        if freed {
            self.publish();
        }
        let slot = &mut self.slots[idx as usize];
        if took {
            if slot.held.is_empty() && !slot.armed && !slot.eof && slot.rerr.is_none() {
                self.arm(idx);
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
            self.arm(idx);
        }
        Poll::Pending
    }

    pub(super) fn write(&mut self, idx: u32, cx: &mut Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let len: usize = parts.iter().map(|part| part.len()).sum();
        let slot = &mut self.slots[idx as usize];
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
            self.send(idx);
        }
        Poll::Ready(Ok(len))
    }

    pub(super) fn flush(&mut self, idx: u32, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let entered = self.entered;
        let slot = &mut self.slots[idx as usize];
        if let Some(error) = slot.serr {
            return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
        }
        if slot.sending && slot.turn < entered {
            set(&mut slot.writer, cx);
            return Poll::Pending;
        }
        Poll::Ready(Ok(()))
    }

    pub(super) fn shutdown(&mut self, idx: u32, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let slot = &mut self.slots[idx as usize];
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
    }

    /// The connection's stream was dropped: its receive is canceled, and its socket is closed once
    /// nothing in flight names it.
    pub(super) fn drop_slot(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        slot.dropped = true;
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
        if idle {
            self.release(idx);
        }
    }
}

/// Set in a poll completion's events when the kernel ended the multishot poll.
pub(super) const ENDED: u32 = 1 << 31;

fn set(slot: &mut Option<Waker>, cx: &Context<'_>) {
    match slot {
        Some(waker) if waker.will_wake(cx.waker()) => {}
        _ => *slot = Some(cx.waker().clone()),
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

impl AsRawFd for Ring {
    fn as_raw_fd(&self) -> RawFd {
        self.uring.as_raw_fd()
    }
}
