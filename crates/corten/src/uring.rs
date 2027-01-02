//! PROTOTYPE: a per-core worker's TCP connections received through the io_uring its own loop waits
//! in (`host.rs`, `CORTEN_EXP_LOOP=ring`).
//!
//! The ring receives and waits; it does not send. A write goes to the socket in the call that
//! makes it, through `std`, so a write, a flush and a close mean what they mean on a `TcpStream`,
//! and no entry handed to the kernel points at memory of a connection's. What the kernel writes to
//! is one set of buffers a worker ([`Bufs`]), mapped for the ring and unmapped only once the
//! kernel has let go of them. An entry names a socket by its descriptor, which stays open until
//! every entry that names it has completed ([`Slot::busy`]).
//!
//! What cannot happen by the kernel's interface (a completion lost, or for a slot or a buffer the
//! ring does not know of) ends the process: going on could hand one client another's bytes.
#![allow(unsafe_code)]
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::mem::ManuallyDrop;
use std::net::{Shutdown, TcpStream};
use std::os::fd::{AsRawFd, RawFd};
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use io_uring::register::Restriction;
use io_uring::types::{BufRingEntry, CancelBuilder, Fd, SubmitArgs, Timespec};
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
/// How long a worker that stops waits for the kernel to let go of its ring.
const LET_GO: Duration = Duration::from_secs(1);

/// `IORING_UNREGISTER_PBUF_RING` and `IORING_REGISTER_SYNC_CANCEL`, which the crate keeps to itself.
const UNREGISTER_PBUF_RING: u8 = 23;
const REGISTER_SYNC_CANCEL: u8 = 24;

/// The connection's multishot receive into the provided buffers.
const OP_RECV: u64 = 0;
/// A poll for something to read, where the ring had no buffer.
const OP_READABLE: u64 = 1;
/// A poll for room to write.
const OP_ROOM: u64 = 2;
/// The poll of Tokio's own epoll descriptor.
const OP_WATCH: u64 = 3;
/// A cancel that found nothing to cancel.
const OP_CANCEL: u64 = 4;
const OP_BITS: u32 = 3;
const IDX_BITS: u32 = 32;
/// A slot used this often is not used again, so a completion names one connection for ever.
const GENS: u32 = 1 << (64 - OP_BITS - IDX_BITS);

/// Something the kernel's interface rules out: no connection can be trusted after it.
#[cold]
fn fatal(what: std::fmt::Arguments<'_>) -> ! {
    eprintln!("corten::uring: {what}");
    std::process::abort()
}

/// What the experiment varies (`CORTEN_EXP_TUNE=round,gather=50,from=4`).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Tune {
    /// Tokio's next wait is rounded up to a millisecond, as its own loop rounds it.
    pub(crate) round: bool,
    gather: u32,
    gather_from: usize,
    /// Buffers offered to the kernel, fewer than there are to test what happens without one.
    bufs: u16,
}

impl Tune {
    pub(crate) fn read() -> Tune {
        let mut tune = Tune { gather_from: 4, bufs: BUFS, ..Tune::default() };
        for part in std::env::var("CORTEN_EXP_TUNE").unwrap_or_default().split(',').filter(|part| !part.is_empty()) {
            let (name, value) = part.split_once('=').unwrap_or((part, "0"));
            let value: u32 = value.parse().expect("CORTEN_EXP_TUNE: a number");
            match name {
                "round" => tune.round = true,
                // `later.rs`.
                "later" => {}
                "gather" => tune.gather = value,
                "from" => tune.gather_from = value as usize,
                "bufs" => tune.bufs = (value as u16).clamp(1, BUFS),
                _ => panic!("CORTEN_EXP_TUNE: {name}"),
            }
        }
        tune
    }
}

/// Zeroed pages of this process alone: a child made by `fork` does not get them, which also keeps
/// a page the kernel has pinned from being copied away from it.
struct Pages {
    at: NonNull<u8>,
    len: usize,
}

impl Pages {
    fn new(len: usize) -> io::Result<Pages> {
        assert!(len > 0);
        // SAFETY: a new private mapping, at an address the kernel chooses.
        let at = unsafe {
            libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0)
        };
        if at == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let pages = Pages { at: NonNull::new(at.cast()).ok_or(io::ErrorKind::OutOfMemory)?, len };
        // SAFETY: the mapping made above, and only it: `mmap` maps whole pages.
        if unsafe { libc::madvise(at, len, libc::MADV_DONTFORK) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pages)
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `new`, which nothing refers to any more: `Ring` does not
        // drop its pages where the kernel might.
        unsafe { libc::munmap(self.at.as_ptr().cast(), self.len) };
    }
}

/// The buffers the kernel receives into, and the ring of entries that offers them to it. Each is
/// either the kernel's (offered) or ours (named by a completion and not offered again since), and
/// only one of ours is read.
struct Bufs {
    bytes: Pages,
    entries: Pages,
    tail: u16,
    ours: Box<[bool]>,
}

impl Bufs {
    /// Every buffer starts as ours.
    fn new() -> io::Result<Bufs> {
        Ok(Bufs {
            bytes: Pages::new(usize::from(BUFS) * BUF_LEN)?,
            entries: Pages::new(usize::from(BUFS) * std::mem::size_of::<BufRingEntry>())?,
            tail: 0,
            ours: vec![true; usize::from(BUFS)].into(),
        })
    }

    fn entries(&self) -> NonNull<BufRingEntry> {
        self.entries.at.cast()
    }

    fn at(&self, bid: u16) -> NonNull<u8> {
        assert!(bid < BUFS);
        // SAFETY: inside the mapping, as `bid` is one of its `BUFS` buffers.
        unsafe { self.bytes.at.add(usize::from(bid) * BUF_LEN) }
    }

    /// Makes buffer `bid` the kernel's, which sees it once the tail is published.
    fn offer(&mut self, bid: u16) {
        assert!(std::mem::take(&mut self.ours[usize::from(bid)]), "a buffer is offered once");
        let addr = self.at(bid).as_ptr() as u64;
        // SAFETY: the index is masked to the ring's size, and the kernel does not read an entry
        // past the published tail. The setters leave the tail, which overlays the first entry's
        // last field, alone.
        let entry = unsafe { &mut *self.entries().as_ptr().add(usize::from(self.tail & (BUFS - 1))) };
        entry.set_addr(addr);
        entry.set_len(BUF_LEN as u32);
        entry.set_bid(bid);
        self.tail = self.tail.wrapping_add(1);
    }

    fn publish(&self) {
        // SAFETY: the first entry of the ring, and every entry before `tail` has been written.
        unsafe { BufRingEntry::publish_tail(self.entries().as_ptr(), self.tail) };
    }

    /// A completion named buffer `bid`: it is ours.
    fn took(&mut self, bid: u16) {
        match self.ours.get_mut(usize::from(bid)) {
            Some(ours) if !*ours => *ours = true,
            _ => fatal(format_args!("a completion names buffer {bid}, which the kernel does not have")),
        }
    }

    /// The first `len` bytes of buffer `bid`, which must be ours.
    fn bytes(&self, bid: u16, len: u32) -> &[u8] {
        assert!(self.ours[usize::from(bid)] && len as usize <= BUF_LEN);
        // SAFETY: inside the mapping, initialized (it started as zeroes), and written by nobody
        // while it is ours: offering it again takes `&mut self`.
        unsafe { std::slice::from_raw_parts(self.at(bid).as_ptr(), len as usize) }
    }
}

fn data(idx: u32, generation: u32, op: u64) -> u64 {
    (u64::from(generation) << (IDX_BITS + OP_BITS)) | (u64::from(idx) << OP_BITS) | op
}

/// One connection's place on its worker's ring.
#[derive(Default)]
struct Slot {
    generation: u32,
    /// Open while anything in flight names it.
    tcp: Option<TcpStream>,
    dropped: bool,
    /// In flight: the receive, the poll for something to read and the poll for room, which once
    /// made goes on reporting for as long as the connection lives.
    receiving: bool,
    readable: bool,
    room: bool,
    /// The socket took no more: nothing is written until the poll for room says it does.
    full: bool,
    /// The receive in flight has been told to end.
    canceling: bool,
    /// The ring had no buffer: the next read is the socket's own.
    direct: bool,
    /// What was received and not read yet, in order: buffer and length.
    held: VecDeque<(u16, u32)>,
    /// How much of the first has been read.
    at: usize,
    eof: bool,
    failed: Option<i32>,
    reader: Option<Waker>,
    writer: Option<Waker>,
}

impl Slot {
    /// The kernel holds an entry that names this slot's socket.
    fn busy(&self) -> bool {
        self.reading() || self.room
    }

    /// Something in flight will wake the reader.
    fn reading(&self) -> bool {
        self.receiving || self.readable
    }

    fn tcp(&self) -> &TcpStream {
        self.tcp.as_ref().expect("open while its connection lives")
    }
}

struct Ring {
    uring: IoUring,
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// Left mapped for good unless the kernel is known to have let go of them (`Drop`), however
    /// the ring comes to an end.
    bufs: ManuallyDrop<Bufs>,
    registered: bool,
    /// What did not fit the submission queue, in order.
    backlog: VecDeque<squeue::Entry>,
    /// Tokio's epoll descriptor, polled so its readiness ends the wait.
    watched: RawFd,
    watching: bool,
    closing: bool,
    remote: Arc<Remote>,
    tune: Tune,
    /// Receives taken at the last look.
    received: usize,
    /// The kernel waits for several completions for a while (Linux 6.12).
    gathers: bool,
    wakes: Vec<Waker>,
    done: Vec<(u64, i32, u32)>,
}

impl Ring {
    fn new(watched: RawFd, unpark: Unparker, tune: Tune) -> io::Result<Ring> {
        let uring = IoUring::builder()
            .dontfork()
            .setup_r_disabled()
            .setup_single_issuer()
            .setup_defer_taskrun()
            .setup_submit_all()
            .setup_cqsize(CQ_ENTRIES)
            .build(ENTRIES)?;
        if !uring.params().is_feature_nodrop() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "this kernel's io_uring can lose a completion"));
        }
        let gathers = uring.params().is_feature_min_timeout();
        let mut ring = Ring {
            uring,
            slots: Vec::new(),
            free: Vec::new(),
            bufs: ManuallyDrop::new(Bufs::new()?),
            registered: false,
            backlog: VecDeque::new(),
            watched,
            watching: false,
            closing: false,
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
        let entries = ring.bufs.entries().as_ptr() as u64;
        // SAFETY: page-aligned pages of `BUFS` entries, unmapped only once they have been
        // unregistered (`Drop`), and left mapped for good where that fails.
        unsafe { ring.uring.submitter().register_buf_ring_with_flags(entries, BUFS, BGID, 0)? };
        ring.registered = true;
        for bid in 0..tune.bufs {
            ring.bufs.offer(bid);
        }
        ring.bufs.publish();
        // From here the ring does these things and no others, whatever is written to its queue.
        ring.uring.submitter().register_restrictions(&mut [
            Restriction::sqe_op(opcode::RecvMulti::CODE),
            Restriction::sqe_op(opcode::PollAdd::CODE),
            Restriction::sqe_op(opcode::AsyncCancel::CODE),
            Restriction::sqe_flags_allowed((squeue::Flags::BUFFER_SELECT | squeue::Flags::SKIP_SUCCESS).bits()),
            Restriction::register_op(UNREGISTER_PBUF_RING),
            Restriction::register_op(REGISTER_SYNC_CANCEL),
        ])?;
        ring.uring.submitter().register_enable_rings()?;
        ring.watch();
        Ok(ring)
    }

    fn watch(&mut self) {
        self.watching = true;
        let entry = opcode::PollAdd::new(Fd(self.watched), libc::POLLIN as u32).multi(true).build();
        self.push(entry.user_data(data(0, 0, OP_WATCH)));
    }

    /// Queues `entry`, behind what did not fit before it.
    fn push(&mut self, entry: squeue::Entry) {
        self.backlog.push_back(entry);
        self.pump();
    }

    fn pump(&mut self) {
        let mut queue = self.uring.submission();
        while let Some(entry) = self.backlog.front() {
            // SAFETY: no entry of this ring's holds a pointer. The descriptor it names is Tokio's,
            // open until the ring has ended, or a slot's, open until the entry has completed.
            if unsafe { queue.push(entry) }.is_err() {
                return;
            }
            self.backlog.pop_front();
        }
    }

    /// Hands the kernel what is queued and waits for `want` completions as `args` says.
    fn enter(&mut self, want: usize, args: &SubmitArgs<'_, '_>) {
        let result = if want == 0 {
            let queued = self.uring.submission().len() as u32;
            // SAFETY: no argument.
            unsafe { self.uring.submitter().enter::<libc::sigset_t>(queued, 0, EnterFlags::GETEVENTS.bits(), None) }
        } else {
            self.uring.submitter().submit_with_args(want, args)
        };
        match result.map_err(|error| error.raw_os_error()) {
            Ok(_) | Err(Some(libc::ETIME | libc::EINTR)) => {}
            // The kernel is short of something: what is done makes room, or else time does.
            Err(Some(libc::EAGAIN | libc::EBUSY | libc::ENOMEM)) => {
                if self.uring.completion().is_empty() {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            Err(error) => fatal(format_args!("io_uring_enter failed: {error:?}")),
        }
    }

    /// Hands the kernel what is queued and waits for a completion, for `timeout` at most.
    fn wait(&mut self, timeout: Option<Duration>) {
        if !self.backlog.is_empty() {
            self.enter(0, &SubmitArgs::new());
            self.pump();
            if !self.backlog.is_empty() {
                // The next turn takes the completions and comes back with the rest.
                return;
            }
        }
        if timeout == Some(Duration::ZERO) {
            return self.enter(0, &SubmitArgs::new());
        }
        let spec = timeout.map(Timespec::from);
        let mut args = match &spec {
            Some(spec) => SubmitArgs::new().timespec(spec),
            None => SubmitArgs::new(),
        };
        let mut want = 1;
        // A turn that received `gather_from` times or more is followed by more of the same: wait
        // for half as many, for `gather` microseconds at most, and then for one.
        if self.gathers && self.tune.gather > 0 && self.received >= self.tune.gather_from.max(1) {
            let most = timeout.map_or(u128::MAX, |timeout| timeout.as_micros()).min(self.tune.gather.into());
            if most > 0 {
                want = (self.received / 2).max(1);
                args = args.min_wait_usec(most as u32);
            }
        }
        self.enter(want, &args);
    }

    fn receive(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        assert!(!slot.reading());
        slot.receiving = true;
        slot.canceling = false;
        let entry = opcode::RecvMulti::new(Fd(slot.tcp().as_raw_fd()), BGID).build();
        let entry = entry.user_data(data(idx, slot.generation, OP_RECV));
        self.push(entry);
    }

    fn poll(&mut self, idx: u32, op: u64) {
        let slot = &mut self.slots[idx as usize];
        // The kernel adds `POLLRDHUP` to what any poll asks for, so a poll for room made anew at each
        // full socket would end at once, every time, for a client that has closed its side. One
        // that stays (`multi`) reports only what changes.
        let (flying, events, multi) = match op {
            OP_ROOM => (&mut slot.room, libc::POLLOUT, true),
            _ => (&mut slot.readable, libc::POLLIN, false),
        };
        assert!(!std::mem::replace(flying, true));
        let entry = opcode::PollAdd::new(Fd(slot.tcp().as_raw_fd()), events as u32).multi(multi).build();
        let entry = entry.user_data(data(idx, slot.generation, op));
        self.push(entry);
    }

    fn cancel(&mut self, idx: u32, op: u64) {
        let entry = opcode::AsyncCancel::new(data(idx, self.slots[idx as usize].generation, op)).build();
        self.push(entry.user_data(data(0, 0, OP_CANCEL)).flags(squeue::Flags::SKIP_SUCCESS));
    }

    /// Closes the slot's socket, which nothing in flight names, and lets the slot be used again.
    fn release(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        assert!(slot.dropped && !slot.busy() && slot.held.is_empty());
        let generation = slot.generation + 1;
        let held = std::mem::take(&mut slot.held);
        *slot = Slot { generation, held, ..Slot::default() };
        if generation < GENS {
            self.free.push(idx);
        }
    }

    fn complete(&mut self, user_data: u64, res: i32, flags: u32) {
        let op = user_data & ((1 << OP_BITS) - 1);
        let idx = (user_data >> OP_BITS) as u32;
        let more = cqueue::more(flags);
        // Whatever else it says, a buffer it names is no longer the kernel's.
        let bid = cqueue::buffer_select(flags);
        if let Some(bid) = bid {
            self.bufs.took(bid);
        }
        match op {
            OP_CANCEL => return,
            OP_WATCH => {
                // The tick this is taken in looks at Tokio's epoll itself.
                if res < 0 && !self.closing {
                    fatal(format_args!("the poll of Tokio's epoll descriptor failed: {res}"));
                }
                self.watching = more;
                if !more && !self.closing {
                    self.watch();
                }
                return;
            }
            _ => {}
        }
        let generation = (user_data >> (OP_BITS + IDX_BITS)) as u32;
        let Some(slot) = self.slots.get_mut(idx as usize).filter(|slot| slot.generation == generation) else {
            fatal(format_args!("a completion for connection {idx}, use {generation}, which is gone"));
        };
        let flying = match op {
            OP_RECV => &mut slot.receiving,
            OP_READABLE => &mut slot.readable,
            OP_ROOM => &mut slot.room,
            _ => fatal(format_args!("a completion of operation {op}")),
        };
        if !std::mem::replace(flying, more) {
            fatal(format_args!("operation {op} of connection {idx} completed twice"));
        }
        // A receive ended for no news of the client's goes on by itself where a read waits for it:
        // waking the task for nothing would count as progress for a write that waits.
        let ended = op == OP_RECV && (-res == libc::ECANCELED || -res == libc::EINTR);
        if op == OP_ROOM {
            // Room, or an error the next write finds: a client that closes its side is neither.
            if res < 0 || res & i32::from(libc::POLLOUT | libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                slot.full = false;
                self.wakes.extend(slot.writer.take());
            } else if !more && !slot.dropped {
                self.poll(idx, OP_ROOM);
                return;
            }
        } else if !ended {
            self.wakes.extend(slot.reader.take());
        }
        let again = ended && !more && !slot.dropped && slot.reader.is_some();
        if op == OP_RECV {
            let keep = res > 0 && !slot.dropped;
            match (res, bid) {
                (1.., Some(bid)) if res as usize <= BUF_LEN => {
                    self.received += 1;
                    if keep {
                        slot.held.push_back((bid, res as u32));
                    }
                }
                (1.., _) => fatal(format_args!("a receive of {res} bytes into buffer {bid:?}")),
                (0, _) => slot.eof = true,
                _ if -res == libc::ENOBUFS => slot.direct = true,
                _ if ended => {}
                _ => slot.failed = Some(-res),
            }
            let pause = more && !slot.canceling && slot.held.len() >= HELD_MOST;
            slot.canceling |= pause;
            if let (false, Some(bid)) = (keep, bid) {
                self.bufs.offer(bid);
                self.bufs.publish();
            }
            if pause {
                self.cancel(idx, OP_RECV);
            }
        }
        if again {
            return self.receive(idx);
        }
        let slot = &self.slots[idx as usize];
        if slot.dropped && !slot.busy() {
            self.release(idx);
        }
    }

    /// The connection was dropped: its socket closes once nothing in flight names it.
    fn abandon(&mut self, idx: u32) {
        let slot = &mut self.slots[idx as usize];
        if std::mem::replace(&mut slot.dropped, true) {
            return;
        }
        let wakers = (slot.reader.take(), slot.writer.take());
        let held: Vec<(u16, u32)> = slot.held.drain(..).collect();
        let receiving = slot.receiving && !std::mem::replace(&mut slot.canceling, true);
        let (readable, room) = (slot.readable, slot.room);
        if !held.is_empty() {
            held.iter().for_each(|&(bid, _)| self.bufs.offer(bid));
            self.bufs.publish();
        }
        for (flying, op) in [(receiving, OP_RECV), (readable, OP_READABLE), (room, OP_ROOM)] {
            if flying {
                self.cancel(idx, op);
            }
        }
        if !self.slots[idx as usize].busy() {
            self.release(idx);
        }
        // Last: a task this was the last to know of is dropped with them.
        drop(wakers);
    }

    /// Takes every completion, leaving the wakers of the tasks they are for in `wakes`.
    fn reap(&mut self) {
        self.received = 0;
        if self.remote.any.swap(false, Ordering::Acquire) {
            let remote = self.remote.clone();
            let dropped = std::mem::take(&mut *remote.dropped.lock().unwrap_or_else(PoisonError::into_inner));
            dropped.into_iter().for_each(|idx| self.abandon(idx));
        }
        let mut done = std::mem::take(&mut self.done);
        let mut queue = self.uring.completion();
        done.extend(queue.by_ref().map(|cqe| (cqe.user_data(), cqe.result(), cqe.flags())));
        let lost = queue.overflow();
        drop(queue);
        if lost != 0 {
            fatal(format_args!("the kernel lost {lost} completions"));
        }
        for (user_data, res, flags) in done.drain(..) {
            self.complete(user_data, res, flags);
        }
        self.done = done;
    }

    fn take(&mut self, tcp: TcpStream) -> u32 {
        let idx = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot::default());
            (self.slots.len() - 1).try_into().expect("fewer connections than descriptors")
        });
        self.slots[idx as usize].tcp = Some(tcp);
        self.receive(idx);
        idx
    }

    fn read(&mut self, idx: u32, cx: &Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let bufs = &mut self.bufs;
        let slot = &mut self.slots[idx as usize];
        let (mut took, mut offered) = (false, false);
        while let (1.., Some(&(bid, len))) = (buf.remaining(), slot.held.front()) {
            let rest = &bufs.bytes(bid, len)[slot.at..];
            let n = buf.remaining().min(rest.len());
            buf.put_slice(&rest[..n]);
            slot.at += n;
            took = true;
            if slot.at == len as usize {
                slot.held.pop_front();
                slot.at = 0;
                bufs.offer(bid);
                offered = true;
            }
        }
        if offered {
            bufs.publish();
        }
        if took {
            // A receive paused for what was held goes on once that has been read.
            let ended = slot.eof || slot.failed.is_some();
            if slot.held.is_empty() && !slot.reading() && !slot.direct && !ended {
                self.receive(idx);
            }
            return Poll::Ready(Ok(()));
        }
        if let Some(error) = slot.failed {
            return Poll::Ready(Err(io::Error::from_raw_os_error(error)));
        }
        if slot.eof || buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if slot.direct && !slot.reading() {
            match slot.tcp().read(buf.initialize_unfilled()) {
                Ok(n) => {
                    buf.advance(n);
                    slot.eof = n == 0;
                    slot.direct = false;
                    return Poll::Ready(Ok(()));
                }
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {
                    set(&mut slot.reader, cx);
                    self.poll(idx, OP_READABLE);
                    return Poll::Pending;
                }
                Err(error) => {
                    slot.failed = error.raw_os_error();
                    return Poll::Ready(Err(error));
                }
            }
        }
        set(&mut slot.reader, cx);
        if !slot.reading() {
            self.receive(idx);
        }
        Poll::Pending
    }

    fn write(&mut self, idx: u32, cx: &Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let slot = &mut self.slots[idx as usize];
        while !slot.full {
            let wrote = match parts {
                [part] => slot.tcp().write(part),
                _ => slot.tcp().write_vectored(parts),
            };
            match wrote {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    set(&mut slot.writer, cx);
                    slot.full = true;
                    if !slot.room {
                        self.poll(idx, OP_ROOM);
                    }
                    return Poll::Pending;
                }
                wrote => return Poll::Ready(wrote),
            }
        }
        set(&mut slot.writer, cx);
        Poll::Pending
    }

    /// Ends everything in flight: `true` once the kernel holds no entry of this ring's.
    fn let_go(&mut self) -> bool {
        self.closing = true;
        for idx in 0..self.slots.len() {
            if self.slots[idx].tcp.is_some() {
                self.abandon(idx as u32);
            }
        }
        let end = Instant::now() + LET_GO;
        let mut canceled = false;
        loop {
            self.reap();
            self.wakes.clear();
            let handed = self.backlog.is_empty() && self.uring.submission().is_empty();
            if handed && !self.watching && self.slots.iter().all(|slot| slot.tcp.is_none()) {
                return true;
            }
            if Instant::now() >= end {
                return false;
            }
            if !handed {
                self.pump();
                self.enter(0, &SubmitArgs::new());
            } else if !canceled {
                // The poll of Tokio's descriptor, and whatever the cancels above did not find.
                canceled = true;
                let _ = self.uring.submitter().register_sync_cancel(Some(Timespec::from(LET_GO)), CancelBuilder::any());
                self.enter(0, &SubmitArgs::new());
            } else {
                let step = Timespec::from(Duration::from_millis(10));
                self.enter(1, &SubmitArgs::new().timespec(&step));
            }
        }
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        if !self.registered || (self.let_go() && self.uring.submitter().unregister_buf_ring(BGID).is_ok()) {
            // SAFETY: dropped once, here, and not used after. The kernel never had the buffers, or
            // holds no entry that could use them and has taken the ring of them off its books.
            unsafe { ManuallyDrop::drop(&mut self.bufs) };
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

/// Ends the thread's ring when dropped, which must be before Tokio's epoll descriptor closes:
/// every connection still open on it is closed.
pub(crate) struct Ending;

impl Drop for Ending {
    fn drop(&mut self) {
        let ring = RING.with(|cell| cell.borrow_mut().take());
        drop(ring);
    }
}

/// Makes this thread's ring, for the loop about to run on it, watching Tokio's epoll descriptor.
pub(crate) fn start(watched: RawFd, unpark: Unparker, tune: Tune) -> io::Result<Ending> {
    let ring = Ring::new(watched, unpark, tune)?;
    RING.with(|cell| *cell.borrow_mut() = Some(ring));
    Ok(Ending)
}

/// Wakes the tasks whose reads and writes can go on. Called inside a tick.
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

/// A TCP connection received through its worker's ring, or through Tokio where there is none
/// (see the module).
pub enum Stream {
    Ring(Ringed),
    Plain(tokio::net::TcpStream),
}

/// A connection on its worker's ring. Used on another thread, a read or a write is an error;
/// dropped on another, it closes at its worker's next turn.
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
        // Still non-blocking, which its reads and writes count on.
        let tcp = tcp.into_std()?;
        Ok(Stream::Ring(RING.with(|cell| {
            let mut ring = cell.borrow_mut();
            let ring = ring.as_mut().expect("looked for above");
            Ringed { idx: ring.take(tcp), remote: ring.remote.clone() }
        })))
    }
}

impl Ringed {
    fn with<T>(&self, f: impl FnOnce(&mut Ring, u32) -> T) -> io::Result<T> {
        RING.with(|cell| match cell.borrow_mut().as_mut() {
            Some(ring) if ring.remote.id == self.remote.id => Ok(f(ring, self.idx)),
            _ => Err(io::Error::other("corten::uring: a connection was used off its worker's thread")),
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
        self.with(|ring, idx| ring.read(idx, cx, buf)).unwrap_or_else(|error| Poll::Ready(Err(error)))
    }
}

impl AsyncWrite for Ringed {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        self.poll_write_vectored(cx, &[io::IoSlice::new(data)])
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.with(|ring, idx| ring.write(idx, cx, parts)).unwrap_or_else(|error| Poll::Ready(Err(error)))
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    /// Nothing is held back: what a write took is the socket's.
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(self.with(|ring, idx| ring.slots[idx as usize].tcp().shutdown(Shutdown::Write)).flatten())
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
            self.remote.dropped.lock().unwrap_or_else(PoisonError::into_inner).push(self.idx);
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
