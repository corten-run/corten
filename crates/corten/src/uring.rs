//! PROTOTYPE, not for merging as it is: a TCP connection whose reads and writes go through an
//! io_uring of its worker thread instead of a `recv` and a `send` system call each. Built only with
//! the `io-uring` feature, on Linux. A step for [`crate::serve_wrapped`] on an app with
//! [`crate::App::per_core`]:
//!
//! ```ignore
//! corten::serve_wrapped(listeners, |tcp| std::future::ready(corten::uring::Stream::new(tcp)), app)
//! ```
//!
//! Each per-core worker thread has one ring and one task that drives it. A connection's task puts
//! its `recv` or `send` on the ring and wakes the driver once; the driver runs after the tasks
//! already woken on that thread, so it hands the kernel every operation they queued in one
//! `io_uring_enter`, then takes the completions and wakes their tasks. Completions that come later
//! wake the driver through the ring's descriptor, which the worker's epoll watches.
//!
//! What it does not do yet (so it is a prototype): a write is taken as soon as it is queued and a
//! flush does not wait for the kernel to take it (an error shows at the next write or flush), so
//! the header timeout and the send timeout count from the queueing; a connection keeps a 4 KiB
//! receive buffer while it waits for a request; the closing reset check and half-close read find
//! no TCP stream and are skipped; a stream must be polled and dropped on the thread that made it.
use std::cell::RefCell;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::thread::ThreadId;

use io_uring::{IoUring, opcode, squeue, types};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// How much one receive asks for.
const RECV: usize = 4096;
/// How much a connection queues to send before a write waits.
const QUEUED_MOST: usize = 256 * 1024;
/// Linux's `MSG_NOSIGNAL`: a send to a closed peer fails with `EPIPE` instead of raising SIGPIPE.
const MSG_NOSIGNAL: i32 = 0x4000;
const ECANCELED: i32 = 125;
const EAGAIN: i32 = 11;
const EINTR: i32 = 4;

const OP_RECV: u64 = 0;
const OP_SEND: u64 = 1;
const OP_CANCEL: u64 = 2;

#[derive(Default)]
struct Conn {
    fd: Option<OwnedFd>,
    /// What the last receive brought, `rbuf[rpos..rlen]` not yet read.
    rbuf: Box<[u8]>,
    rpos: usize,
    rlen: usize,
    recv_flight: bool,
    eof: bool,
    rerr: Option<i32>,
    reader: Option<Waker>,
    /// What the kernel has been given to send, `sbuf[soff..]` still to go.
    sbuf: Vec<u8>,
    soff: usize,
    send_flight: bool,
    /// What was written while a send was in flight.
    squeue: Vec<u8>,
    serr: Option<i32>,
    writer: Option<Waker>,
    /// Operations the kernel holds that name this slot; it is reused only once they are done.
    inflight: u32,
    dropped: bool,
}

struct Ring {
    uring: IoUring,
    conns: Vec<Conn>,
    free: Vec<u32>,
    unsubmitted: bool,
    driver: Option<Waker>,
    done: Vec<(u64, i32)>,
}

thread_local! {
    static RING: RefCell<Option<Ring>> = const { RefCell::new(None) };
}

fn set(slot: &mut Option<Waker>, cx: &Context<'_>) {
    match slot {
        Some(w) if w.will_wake(cx.waker()) => {}
        _ => *slot = Some(cx.waker().clone()),
    }
}

impl Ring {
    fn new() -> io::Result<Ring> {
        let uring = IoUring::builder().setup_cqsize(65536).build(4096)?;
        Ok(Ring { uring, conns: Vec::new(), free: Vec::new(), unsubmitted: false, driver: None, done: Vec::new() })
    }

    fn push(&mut self, sqe: squeue::Entry) {
        // SAFETY: every buffer an entry names belongs to a slot that is not reused or freed
        // until the kernel has completed the entry (`inflight`).
        while unsafe { self.uring.submission().push(&sqe) }.is_err() {
            if let Err(e) = self.uring.submit() {
                if e.raw_os_error() != Some(EAGAIN) && e.raw_os_error() != Some(EINTR) {
                    panic!("corten::uring: io_uring_enter failed: {e}");
                }
            }
        }
        if !self.unsubmitted {
            self.unsubmitted = true;
            if let Some(driver) = &self.driver {
                driver.wake_by_ref();
            }
        }
    }

    fn recv(&mut self, idx: usize) {
        let c = &mut self.conns[idx];
        if c.rbuf.is_empty() {
            c.rbuf = vec![0; RECV].into_boxed_slice();
        }
        c.rpos = 0;
        c.rlen = 0;
        c.recv_flight = true;
        c.inflight += 1;
        let fd = c.fd.as_ref().expect("open while in use").as_raw_fd();
        let sqe = opcode::Recv::new(types::Fd(fd), c.rbuf.as_mut_ptr(), RECV as u32)
            .build()
            .user_data((idx as u64) << 2 | OP_RECV);
        self.push(sqe);
    }

    fn send(&mut self, idx: usize) {
        let c = &mut self.conns[idx];
        c.send_flight = true;
        c.inflight += 1;
        let fd = c.fd.as_ref().expect("open while in use").as_raw_fd();
        let rest = &c.sbuf[c.soff..];
        let sqe = opcode::Send::new(types::Fd(fd), rest.as_ptr(), rest.len() as u32)
            .flags(MSG_NOSIGNAL)
            .build()
            .user_data((idx as u64) << 2 | OP_SEND);
        self.push(sqe);
    }

    fn release(&mut self, idx: usize) {
        let c = &mut self.conns[idx];
        c.fd = None;
        c.rbuf = Box::default();
        c.sbuf = Vec::new();
        c.squeue = Vec::new();
        *c = Conn::default();
        self.free.push(idx as u32);
    }

    fn complete(&mut self, ud: u64, res: i32) {
        let idx = (ud >> 2) as usize;
        let c = &mut self.conns[idx];
        c.inflight -= 1;
        match ud & 3 {
            OP_RECV => {
                c.recv_flight = false;
                if res > 0 {
                    c.rpos = 0;
                    c.rlen = res as usize;
                } else if res == 0 {
                    c.eof = true;
                } else if -res != ECANCELED && -res != EAGAIN && -res != EINTR {
                    c.rerr = Some(-res);
                }
                if let Some(w) = c.reader.take() {
                    w.wake();
                }
            }
            OP_SEND => {
                c.send_flight = false;
                if res < 0 {
                    if -res == EAGAIN || -res == EINTR {
                        if !c.dropped || c.serr.is_none() {
                            self.send(idx);
                            return;
                        }
                    } else {
                        c.serr = Some(-res);
                        c.sbuf.clear();
                        c.squeue.clear();
                    }
                } else {
                    c.soff += res as usize;
                    if c.soff < c.sbuf.len() {
                        self.send(idx);
                        return;
                    }
                    c.sbuf.clear();
                    c.soff = 0;
                    if !c.squeue.is_empty() && c.serr.is_none() {
                        std::mem::swap(&mut c.sbuf, &mut c.squeue);
                        self.send(idx);
                        let c = &mut self.conns[idx];
                        if let Some(w) = c.writer.take() {
                            w.wake();
                        }
                        return;
                    }
                }
                if let Some(w) = c.writer.take() {
                    w.wake();
                }
            }
            _ => {}
        }
        let c = &self.conns[idx];
        if c.dropped && c.inflight == 0 {
            self.release(idx);
        }
    }

    /// Hands the kernel what is queued and takes what it has completed.
    fn turn(&mut self) {
        if self.unsubmitted {
            self.unsubmitted = false;
            if let Err(e) = self.uring.submit() {
                if e.raw_os_error() == Some(EAGAIN) || e.raw_os_error() == Some(EINTR) || e.raw_os_error() == Some(16) {
                    self.unsubmitted = true;
                } else {
                    panic!("corten::uring: io_uring_enter failed: {e}");
                }
            }
        }
        let mut done = std::mem::take(&mut self.done);
        done.extend(self.uring.completion().map(|cqe| (cqe.user_data(), cqe.result())));
        for (ud, res) in done.drain(..) {
            self.complete(ud, res);
        }
        self.done = done;
    }

    fn busy(&mut self) -> bool {
        self.unsubmitted || !self.uring.completion().is_empty()
    }
}

/// This thread's ring, made (with its driver task) on first use.
fn with_ring<T>(f: impl FnOnce(&mut Ring) -> T) -> T {
    RING.with(|cell| {
        let mut ring = cell.borrow_mut();
        if ring.is_none() {
            let made = Ring::new().expect("corten::uring: the kernel refused an io_uring");
            let fd = made.uring.as_raw_fd();
            *ring = Some(made);
            tokio::spawn(drive(fd, std::thread::current().id()));
        }
        f(ring.as_mut().expect("made above"))
    })
}

struct RingFd(RawFd);

impl AsRawFd for RingFd {
    fn as_raw_fd(&self) -> RawFd {
        self.0
    }
}

async fn drive(fd: RawFd, thread: ThreadId) {
    assert_eq!(std::thread::current().id(), thread, "corten::uring needs a per-core worker");
    let ready = tokio::io::unix::AsyncFd::with_interest(RingFd(fd), tokio::io::Interest::READABLE)
        .expect("corten::uring: the ring's descriptor cannot be watched");
    loop {
        RING.with(|cell| cell.borrow_mut().as_mut().expect("the ring outlives its driver").turn());
        std::future::poll_fn(|cx| {
            let busy = RING.with(|cell| {
                let mut ring = cell.borrow_mut();
                let ring = ring.as_mut().expect("the ring outlives its driver");
                set(&mut ring.driver, cx);
                ring.busy()
            });
            if busy {
                // More to do: after the tasks already woken on this thread, so their operations
                // go with it.
                cx.waker().wake_by_ref();
                return Poll::Ready(());
            }
            match ready.poll_read_ready(cx) {
                Poll::Ready(Ok(mut guard)) => {
                    guard.clear_ready();
                    Poll::Ready(())
                }
                Poll::Ready(Err(e)) => panic!("corten::uring: watching the ring failed: {e}"),
                Poll::Pending => Poll::Pending,
            }
        })
        .await;
        // Run behind the tasks the last turn woke.
        tokio::task::yield_now().await;
    }
}

/// A TCP connection read and written through its worker's ring, or through Tokio where the
/// kernel refuses a ring (a container whose seccomp profile blocks io_uring). See the module.
pub enum Stream {
    Ring(Ringed),
    Plain(tokio::net::TcpStream),
}

/// A connection on this thread's ring.
pub struct Ringed {
    idx: u32,
    thread: ThreadId,
}

thread_local! {
    static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this thread has a ring, making it (with its driver task) the first time.
fn ring_ready() -> bool {
    if REFUSED.with(|refused| refused.get()) {
        return false;
    }
    RING.with(|cell| {
        let mut ring = cell.borrow_mut();
        if ring.is_some() {
            return true;
        }
        match Ring::new() {
            Ok(made) => {
                let fd = made.uring.as_raw_fd();
                *ring = Some(made);
                tokio::spawn(drive(fd, std::thread::current().id()));
                true
            }
            Err(_) => {
                REFUSED.with(|refused| refused.set(true));
                false
            }
        }
    })
}

impl Stream {
    /// Takes an accepted connection off Tokio's reactor and onto this thread's ring.
    pub fn new(tcp: tokio::net::TcpStream) -> io::Result<Stream> {
        if !ring_ready() {
            return Ok(Stream::Plain(tcp));
        }
        let std = tcp.into_std()?;
        // A nonblocking socket would have io_uring answer EAGAIN instead of waiting.
        std.set_nonblocking(false)?;
        let fd = OwnedFd::from(std);
        let idx = with_ring(|ring| {
            let idx = match ring.free.pop() {
                Some(idx) => idx as usize,
                None => {
                    ring.conns.push(Conn::default());
                    ring.conns.len() - 1
                }
            };
            ring.conns[idx].fd = Some(fd);
            idx
        });
        Ok(Stream::Ring(Ringed { idx: idx as u32, thread: std::thread::current().id() }))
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

impl Ringed {
    fn on_thread(&self) {
        assert_eq!(std::thread::current().id(), self.thread, "corten::uring: a stream moved off its worker");
    }
}

impl AsyncRead for Ringed {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        self.on_thread();
        let idx = self.idx as usize;
        with_ring(|ring| {
            let c = &mut ring.conns[idx];
            if c.rpos < c.rlen {
                let n = buf.remaining().min(c.rlen - c.rpos);
                buf.put_slice(&c.rbuf[c.rpos..c.rpos + n]);
                c.rpos += n;
                return Poll::Ready(Ok(()));
            }
            if let Some(e) = c.rerr.take() {
                return Poll::Ready(Err(io::Error::from_raw_os_error(e)));
            }
            if c.eof || buf.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
            set(&mut c.reader, cx);
            if !c.recv_flight {
                ring.recv(idx);
            }
            Poll::Pending
        })
    }
}

impl AsyncWrite for Ringed {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        self.on_thread();
        let idx = self.idx as usize;
        with_ring(|ring| {
            let c = &mut ring.conns[idx];
            if let Some(e) = c.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(e)));
            }
            if c.squeue.len() + c.sbuf.len() - c.soff >= QUEUED_MOST {
                set(&mut c.writer, cx);
                return Poll::Pending;
            }
            if c.send_flight {
                c.squeue.extend_from_slice(data);
            } else {
                c.sbuf.clear();
                c.sbuf.extend_from_slice(data);
                c.soff = 0;
                ring.send(idx);
            }
            Poll::Ready(Ok(data.len()))
        })
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.on_thread();
        let idx = self.idx as usize;
        with_ring(|ring| match ring.conns[idx].serr {
            Some(e) => Poll::Ready(Err(io::Error::from_raw_os_error(e))),
            None => Poll::Ready(Ok(())),
        })
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.on_thread();
        let idx = self.idx as usize;
        with_ring(|ring| {
            let c = &mut ring.conns[idx];
            if let Some(e) = c.serr {
                return Poll::Ready(Err(io::Error::from_raw_os_error(e)));
            }
            if c.send_flight || !c.squeue.is_empty() {
                set(&mut c.writer, cx);
                return Poll::Pending;
            }
            let fd = c.fd.as_ref().expect("open while in use");
            Poll::Ready(socket2::SockRef::from(fd).shutdown(std::net::Shutdown::Write))
        })
    }
}

impl Drop for Ringed {
    fn drop(&mut self) {
        let idx = self.idx as usize;
        // Not where the thread is ending and its ring is gone: the kernel drops what it holds
        // with the ring.
        let _ = RING.try_with(|cell| {
            let Ok(mut ring) = cell.try_borrow_mut() else { return };
            let Some(ring) = ring.as_mut() else { return };
            let c = &mut ring.conns[idx];
            c.dropped = true;
            c.reader = None;
            c.writer = None;
            if c.inflight == 0 {
                ring.release(idx);
            } else if c.recv_flight {
                c.inflight += 1;
                let sqe = opcode::AsyncCancel::new((idx as u64) << 2 | OP_RECV).build().user_data((idx as u64) << 2 | OP_CANCEL);
                ring.push(sqe);
            }
        });
    }
}
