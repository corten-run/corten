//! Corten's HTTP/1.1 server connection ([`crate::serve`]).
//! Why Corten uses it:
//! `docs/design/078-own-http1.md`.
//!
//! [`serve_with_readiness`] is one connection: a loop that reads a request's head ([`head`]), calls the
//! connection's service with it, reads the request's body as the app asks for it ([`body`]),
//! writes the answer, and goes on to the next request, including on a kept HTTP/1.0 connection.
//! A committed 101 or successful CONNECT takes the watched IO and unread bytes instead,
//! once the request has ended and the answer is flushed. The test-only hyper reference
//! uses the same router, connection cap, HTTP timeouts and shutdown policy but reads
//! and writes its own wire bytes.
//!
//! **A request's body.** Where it ends is said by its head, read as hyper's server reads one
//! ([`head::Framing`]), and found in the bytes by [`body::Decoder`]. The app is given what
//! hyper gives it: a body that answers `size_hint` and `is_end_stream` as hyper's does, gives
//! the same pieces, trailers and errors, and marks a read that waits for the client for the
//! request's deadline ([`crate::extract::Arriving`]). The connection reads the socket for a body
//! only when the app has asked for a piece and has none ([`Conn::poll_feed`]): from the handler,
//! from the answer's body (an echo), or from a task that outlived both, in which case the next
//! request is read only when that body has ended. A client that waits to be told to send
//! (`Expect: 100-continue`) is told when the app first asks, and never once any of the answer
//! is written. Without waiting, [`Conn::pass`] checks whether a body the app dropped ends
//! within [`PASSED`] bytes and two pieces (fewer by each chunk the app was given gathered behind
//! another, which hyper would have given it as a piece of its own), so it can keep the
//! connection. The last read
//! or decoder step can go past the reuse threshold. If the check does not find an end within the
//! limits, the connection ends with that request's answer, and nothing more is parsed: while
//! that answer waits, at most [`PASSED`] bytes more are read and dropped, to learn of the client's end or a
//! reset ([`Conn::poll_left`]): 55,808 bytes read in all, head included, for a short head and a
//! large body sent at once. A body that is not framed as its head said, or whose client
//! closed its side before its end, fails the app's read, and the connection ends with that
//! answer, since where the next request would begin is not known.
//!
//! **When bytes go to the client.** Every answer is written to one buffer (`out`), and the buffer
//! is written to the IO, and the IO flushed,
//! 1. before the connection's task waits for anything: the rest of a head, the handler, the next
//!    piece of an answer's body, or another task's turn ([`TURN`]); and
//! 2. when it holds [`FLUSH_AT`] bytes, before any more is written into it; and
//! 3. when it has finished [`AHEAD`] answers (one in strict mode) since the last successful drain and flush, before
//!    it parses the next head or asks the service for another answer.
//!
//! So a byte is never held while the server is idle, whatever the client sent behind the request
//! (the rest of a pipeline, a stray CRLF, half a head), and the answers to requests that arrived
//! together can leave together. Nothing here looks at the bytes the client has sent to decide;
//! hyper's `pipeline_flush` does, which is what makes it unsafe.
//!
//! A partial or pending send does not reset the answer count, and neither does a handler's
//! wait or the fairness yield ([`TURN`]). A handler starts only when there is room for its
//! answer in the count. A successful flush says the IO took the bytes, not that the peer read
//! them. hyper ordinarily flushes each answer before it parses the next head.
//!
//! **What is held in memory.** Of what has not gone to the client, `out` holds less than
//! [`FLUSH_AT`] bytes when more is written into it, and so at most that, one answer's head and
//! one body piece small enough to copy with its chunk framing ([`COPIED`] bytes, or [`FLUSH_AT`]
//! where the IO takes one buffer a write). In front of that it holds less than [`FLUSH_AT`]
//! bytes that have gone already: they are dropped from it when all of it has gone, and when that
//! many have, so a client that always leaves a little unsent does not make it hold what it was
//! sent before. A larger piece is not copied: it is written from where it is, after `out`,
//! before anything is written behind it. The body is asked for the piece after it first, once,
//! and that piece is held (not copied) until the one before has gone, so a stream is read one
//! piece ahead of what its client has taken, and a body that fails before any of its answer had
//! to go leaves no part of it with the client. What the client sent is read only when the
//! connection needs it (a head, or a piece of a body the app has asked for) and never while
//! bytes it has read wait to be taken, so a client
//! that sends without reading is held back by the socket; the read buffer holds one read
//! ([`Inbox`]): [`READ`] bytes or fewer, a head of the app's limit, or, while the app takes a body
//! in pieces that large, up to [`READ_MOST`] (or the room an earlier read made, [`Inbox`]). A
//! head's bytes are its request's while it is answered (its header values share them), and a look
//! for the client's end behind a head that filled the buffer is given another, of [`READ`] bytes at
//! the most: so while a request without a body is answered a connection holds no more of what its
//! client sent than the app's limit and a read (whose room can be what an earlier read made,
//! [`Inbox`]).
//!
//! Of a request's body the connection holds one read and nothing more of its own: a piece is the
//! read's own bytes, shared and not copied, and is the app's from when it is given, one piece at
//! the most given and not taken. So a body its handler does not read costs the server what came
//! with the head, a part of one read, however much the client sends; and a body the handler reads
//! costs one read at a time, of a size that follows the reads before it and is never more than
//! 256 KiB, or the head limit where that is larger ([`Inbox`]). A chunk's size line and
//! extensions are counted and dropped as they are read ([`body::EXTENSIONS`] bytes of extensions in
//! a body, then it fails), so a body of one-byte chunks, or of extensions alone, holds a read as
//! any other does. Trailers are kept until the body's end, in a buffer of their own that holds no
//! more than the app's limit on a head and 100 lines; what the app is given of them is a header map
//! made from that.
//!
//! **When an answer cannot be finished.** A body that fails, or panics, before any byte of its
//! answer has gone ends the connection without that answer: the answers before it are sent, and
//! the connection is closed. That is every body that fails before the connection had to wait
//! for it or for its client: one that fails at once, or behind pieces that fit the buffer, or
//! behind one piece too large to copy. A body that fails later has an answer that is cut short:
//! the client has its head and some of its body, no end of it, and a closed connection. hyper
//! draws the line further on (it holds up to 16 pieces, or about 400 KB, before it must write),
//! so an answer hyper would not have begun can be cut short here when its body gives more than
//! this connection holds and then fails without ever having waited.
//!
//! A body's panic is caught where the body is asked for a piece (`poll_frame`), which is where a
//! stream, or a body of the app's own, runs its code. One that panics where it is asked how long
//! it is or whether it has ended (`size_hint`, `is_end_stream`), or as it is dropped, ends the
//! connection's task, as it ends hyper's, and the answers before it that had not been sent go
//! with it here. Those two questions are answered by code of the app's only for a body type of
//! its own (an `http_body::Body` given to `Body::new`).
//!
//! **A client that closes its sending side** can still read its answers. A clean EOF is
//! remembered, complete requests are answered in order under the usual connection-ending
//! rules, and a quiet wait after EOF or the abandoned-upload discard limit is bounded by the
//! send timeout, or by [`QUIET`] where it is `None`. A handler the bound ends is answered 503;
//! an answer already begun is cut. A started live feed subscription, a [`crate::live_watch`]
//! stream, or a body the app marked with [`Body::ends_with_client`], is cut on EOF when its
//! producer waits and its output has flushed. A client that closed the whole connection sends
//! the same FIN, so on plain TCP on Linux a handler that waits behind a known EOF on an HTTP/1.1
//! request, before any of its answer is written, has a `100 Continue` written ahead of it
//! ([`Conn::probe`]): a client that has gone resets the connection when that arrives, and the
//! reset ends the handler. A read error ends the connection:
//! any active body read is failed first, and the app's reader polled once to see it, and nothing
//! it answers then is written; the answers already made go out where the transport takes them
//! without waiting.
//! The look for an error comes before the handler or a resumed body is polled, while app work
//! waits, and while delivery is blocked, where unread input does not prevent it.
//! On orderly close, shut the write side and drain briefly only with evidence of unread input.
//!
//! When a read or write fails, how much went out before the failure still depends on when the
//! task yields or waits, which differs from hyper. Otherwise clean EOF alone does not cut the answer.
//!
//! **What a connection that waits for a request holds.** Its two buffers, each as large as its
//! client made it and no larger than a bound: the read buffer begins at [`FIRST`] bytes and
//! grows when a read fills it, and one whose allocation may be more than [`KEPT_READ`] is given
//! up when the connection waits with nothing unread; the buffer of answers begins at [`OUT_FIRST`]
//! and one of more than [`OUT_KEPT`] is freed when the connection waits with nothing unsent.
//! Beside them, the places of the last head's lines (32 bytes a line, and room for more than
//! [`LINES_KEPT`] lines is freed there too) and the header map of the last answer, emptied, with
//! the room that answer's headers made it take. Once it has waited past
//! [`FREE_AFTER`](crate::watch::FREE_AFTER) by the connection's clock, it holds neither buffer where they hold
//! nothing ([`Conn::give_back`]): both are freed, and the next read and answer make them again as
//! a new connection's first do. (A request that still holds a part of the read buffer, a handler that
//! kept a header value past its answer, keeps that part as it was.) Requests that come one after
//! another keep their buffers as they did: the connection only looks at its clock's mark when a
//! read waits. Without a clock (no header timeout and no send timeout), it keeps them.
//!
//! **What it does not do**: send an answer's trailers (they are dropped, and `Trailer` with
//! them), or send a custom reason phrase (`hyper::ext::ReasonPhrase`).

pub(crate) mod body;
pub(crate) mod head;

use std::{
    convert::Infallible,
    future::{poll_fn, Future},
    io,
    pin::{pin, Pin},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    task::{ready, Context, Poll},
    time::Duration,
};

use bytes::{Buf, Bytes, BytesMut};
use http::{header, HeaderMap, HeaderValue, Method, StatusCode, Version};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use body::{Asks, Broken, Feed, Step};
use head::{Asked, Coding, Head, Refusal};

use crate::{body::Body, upgrade::Offered, watch::Answered};

/// The room a connection's first read is offered, and the read buffer it begins with: the head
/// of most requests a browser sends fits, and so do forty short requests in a pipeline. A read
/// that fills what it was offered doubles the next.
///
/// Not 2 KB, which was the size the allocator gave a connection's task when this was chosen: a
/// buffer is made before the connection's first byte has come, and one of the task's size shares
/// a page with a task, so it counts as memory in use while it is still empty. The task of a
/// connection with no step is now boxed in a block of 1,024 bytes
/// (`docs/design/060-connection-info.md`).
pub(crate) const FIRST: usize = 2560;
/// The room a read is offered once reads have filled less (a pipeline, a long head), as hyper's at
/// first (`INIT_BUFFER_SIZE`): from here up, how much is offered follows the pieces the connection
/// takes what it read in, and comes back down to this (a read can still be offered the room an
/// allocation already has, [`Inbox`]).
const READ: usize = 8192;
/// The most a read's room grows to, once reads have filled what they were offered and were taken
/// in pieces that large (heads, under a limit the app raised). Under a limit raised past this, a
/// head being read can be offered more, up to that limit, and a buffer grown for one can keep
/// that room for the reads after it ([`Inbox::poll_fill`]).
const READ_MOST: usize = 256 * 1024;
/// How many bytes of empty lines may come before a request line ([`Conn::drop_empty_lines`]):
/// sixteen CRLFs.
const EMPTY_LINES: usize = 32;
/// The largest allocation a read buffer has while its connection waits for a request with
/// nothing unread: one that may be larger (it grew for a long head, or for a body taken in large
/// pieces) is given up there.
pub(crate) const KEPT_READ: usize = READ;
/// How many bytes of answers are held before they are written, whatever else is ready.
pub(crate) const FLUSH_AT: usize = 16 * 1024;
/// The room the buffer of answers begins with.
pub(crate) const OUT_FIRST: usize = 1024;
/// The most room the buffer of answers has while its connection waits for a request with
/// nothing unsent: a larger one (an answer's head was that long, or the answers to a pipeline
/// were written behind one that filled it) is freed there. A write's worth.
pub(crate) const OUT_KEPT: usize = FLUSH_AT;
/// How many header lines a connection that waits for a request keeps room to note the places of
/// (32 bytes a line): more room, which a request with more lines made it take, is freed there.
pub(crate) const LINES_KEPT: usize = 64;
/// The largest body piece copied into the buffer of answers; a larger one is written from where
/// it is, with the buffer in one vectored write where the IO has one.
pub(crate) const COPIED: usize = 8 * 1024;
/// How many answers can be finished without a complete send. A batch of sixteen small answers
/// still fits in one write when the IO is ready.
pub(crate) const AHEAD: u8 = 16;
/// How many requests in a row a connection answers without waiting before it lets other tasks
/// run, as hyper's loop (16 turns). Independent of the send bound.
const TURN: u32 = 16;
/// How many pieces of a request's body a connection gives the app in one poll of its task
/// before it lets other tasks run ([`Conn::feed`], `given`). One count for the request: the
/// piece handed over with it ([`Conn::request`]), what its handler takes
/// ([`Conn::poll_answer`]) and what an answer that streams from the body takes
/// ([`Conn::poll_waiting`], and the look at the top of [`Conn::poll_body`]). Nothing past the
/// count is given in that poll. Where a handler, or an answer that waits, is given the piece
/// that fills the count, the poll ends with it and the app takes it at the start of the next
/// ([`Fed::Filled`]); where the look at the top of [`Conn::poll_body`] gives it, the answer
/// takes it in that poll and its next ask ends the poll ([`Fed::Spent`]). The body's end, with
/// its trailers, is not a piece: where it is all that can come next it is given past the count
/// ([`body::Decoder::ends_next`]) and the poll goes on,
/// so a body does not cost a poll for its end. Each request answered in one poll (as many as
/// [`TURN`]) begins its own count, as the piece handed over with it stands for the one hyper
/// reads ahead of its app, which a dropped body's rule counts on ([`Conn::pass`]). A piece the
/// app asks for takes in the small chunks behind its own that have arrived whole, up to
/// [`body::GATHER`] bytes with their framing ([`body::Decoder::gather`]), and such a piece
/// fills the count by itself: the work it costs is bounded by those bytes, and a poll gives the
/// app no more than one of them behind the piece it takes first. So a body of small chunks that
/// has arrived costs a poll for each [`body::GATHER`] bytes of it, not for each two chunks. A
/// piece can still be one byte (a chunk that arrived alone, or one that is not gathered), and
/// each is a turn of the app's code: so this counts pieces. hyper gives its app one piece a poll,
/// of one chunk at the most. `docs/design/078-own-http1.md`.
const PIECES: u8 = 2;

#[cfg(test)]
std::thread_local! {
    /// How many heads this thread's connections have written with compiled policy lines.
    pub(crate) static DEFERRED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many nonempty heads this thread's connections have tried to parse.
    pub(crate) static PARSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many heads of this thread's connections were refused for more empty lines before
    /// them than [`EMPTY_LINES`], which hyper takes: the gate lists a stream that has one.
    pub(crate) static EMPTIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The most room an [`Inbox`] of this thread's connections has held, for a test of the bound.
    pub(crate) static HELD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The most room a read buffer of this thread had that was made for a look, which had none.
    pub(crate) static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The largest future [`serve_with_readiness`] has made on this thread, in bytes.
    pub(crate) static SERVE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The largest connection task (`OwnConnection::spawn`) spawned on this thread, in bytes.
    pub(crate) static TASK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The largest value `spawn_task` handed the runtime on this thread, in bytes: the pointer
    /// to a connection's task where the task was boxed, and the task where it was not.
    pub(crate) static SPAWNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times a connection of this thread began to wait for a request with nothing unread
    /// and nothing unsent, the most room its two buffers had as it did, and the most header lines
    /// it had room to note the places of.
    pub(crate) static IDLE: std::cell::Cell<(usize, usize, usize)> = const { std::cell::Cell::new((0, 0, 0)) };
    /// How many times a read buffer of this thread was moved to a new allocation with bytes in
    /// it, and how many bytes were copied in all, for a test of the bound.
    pub(crate) static MOVED: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// How many read buffers and buffers of answers connections of this thread freed once they had
    /// waited past [`FREE_AFTER`](crate::watch::FREE_AFTER) ([`Conn::give_back`]), for the tests of that.
    pub(crate) static FREED: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// The most bytes the buffer of answers of a connection of this thread has held as a send
    /// began, and the most room it had, for a test of the bound.
    pub(crate) static OUT: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// How many requests with a body the connections of this thread have read the body of.
    pub(crate) static BODIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many of those bodies were given to the app through a feed, not as one frame that had
    /// already arrived with the head ([`Conn::request`]).
    pub(crate) static FEEDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many planned answers the connections of this thread have copied behind their heads
    /// ([`Conn::planned_content`]).
    pub(crate) static PLANNED_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many bodies their app dropped unfinished the connections of this thread have read
    /// past or given up ([`Conn::pass`]), and how many times a piece that a read of the
    /// connection's had cut was taken for one with what followed.
    pub(crate) static PASSES: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// How many times a connection of this thread found its client's end by a look
    /// ([`Conn::poll_left`]), for a test that waits for the server to have read it.
    pub(crate) static ENDS_SEEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many looks before a handler a connection of this thread made on a plain TCP socket
    /// without leaving its waker ([`Conn::look_left`]).
    pub(crate) static TRIED_LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many looks a connection of this thread made that leave the waker with the socket
    /// ([`Conn::poll_look_left`]), for the test of the look before the yield.
    pub(crate) static WAKER_LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times this thread found the runtime it was on to have no clock.
    pub(crate) static CLOCKLESS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(debug_assertions)]
std::thread_local! {
    /// Set while a connection of this thread makes its look before the yield after [`TURN`]
    /// answers, which follows a flush, so its watch may be idle ([`Conn::poll_look_left`]).
    static AFTER_FLUSH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What the client has sent and the connection has not read yet. A read appends to it
/// (`AsyncReadExt::read_buf`, which writes into the buffer's spare room and needs no `unsafe`
/// here), so no byte of it is written twice.
///
/// **What it holds.** One read's worth, and a read is made only when what it holds has no more of
/// what the connection is reading (a head, or a body its app has asked for a piece of). The room a
/// read is made for is a target that follows the reads before it ([`Inbox::poll_fill`] has the
/// rule): [`FIRST`] bytes at first, growing while reads fill what they were offered (as they can
/// while a long head is still coming) and coming back toward [`READ`] when the pieces taken of them
/// are small, never past [`READ_MOST`]. A read is offered all the room the buffer has, though, and
/// room made for earlier reads, or for a head under a raised limit, can be kept; so one read can
/// bring up to 256 KiB, or the head limit where that is larger. An allocation stays whole for as
/// long as anything the app holds shares it: a body piece, or a request's URL or header value.
/// [`Inbox::settle`] gives up a grown one when the connection waits for a request with nothing
/// unread. So a client that sends a pipeline of small requests, on a connection whose buffer has
/// not grown, is read at most [`READ`] bytes at a time however fast it sends, and what it has sent
/// beyond that waits unread (in the socket, or in a transport such as TLS that reads ahead).
///
/// **What it keeps.** A connection that sends short requests one at a time keeps [`FIRST`] bytes,
/// and none once it has waited past [`FREE_AFTER`](crate::watch::FREE_AFTER) with nothing unread: it frees
/// them ([`Inbox::give_back`]), and its next read makes a buffer as a new connection's first
/// does (a request that still holds its head keeps that part).
/// When it waits with nothing unread, [`Inbox::settle`] gives up an allocation larger than
/// [`KEPT_READ`] or one started larger than [`FIRST`] after a long head. On that reset the next
/// read starts at the power of two that holds the last head, from [`READ`] to [`READ_MOST`], if
/// that head exceeded [`FIRST`], otherwise at [`FIRST`], subject to the head limit. A head as long
/// as the last that arrives together can then be read and parsed once. Without a reset the next
/// head can start in the room left by the last, even if the last exceeded [`FIRST`].
///
/// With part of a head unread the connection keeps the buffer: even one byte after a reset can
/// hold that room (8,192 bytes after a 6,500-byte head, 16,384 after a 12,000-byte one, and at
/// most the smaller of the head limit and [`READ_MOST`]) instead of 2,560 until more input or
/// close.
pub(crate) struct Inbox {
    buf: BytesMut,
    /// How much room the next read is offered.
    room: usize,
    /// How many reads in a row filled little of what they were offered.
    small: u8,
    /// The largest piece taken since the last read of [`Inbox::poll_fill`].
    most: usize,
    /// The allocation [`Inbox::poll_fill`] last gave the buffer is larger than a waiting connection
    /// keeps ([`KEPT_READ`]): it was made for a long head, or for a body taken in large pieces.
    /// (What the buffer says of its room is not enough to tell: it counts from what has been taken.
    /// Every allocation is made here, of a size that is known, and none is made larger afterwards;
    /// the one a look is given is no larger than the bound, and leaves this as it was, so the
    /// connection begins again from its first size, or the room the last long head needs
    /// ([`Inbox::take_head`]), when it next waits.)
    grown: bool,
    /// The room a read is offered after [`Inbox::settle`] gives the allocation up: 0 where the last
    /// head taken fit a first read ([`FIRST`]), and otherwise the power of two that holds it, from
    /// [`READ`] to [`READ_MOST`] (which a `u32` holds, so the buffer stays the size it was).
    head_room: u32,
    /// The reads since the connection last waited were offered `head_room` at first, after a long
    /// head ([`Inbox::settle`]): the allocation is given up when it next waits, as a grown one is.
    raised: bool,
    /// The last read filled what it was offered: more of what the client sent with those bytes
    /// may wait unread (in the socket, or in a transport that reads ahead).
    filled: bool,
}

impl Inbox {
    pub(crate) fn new() -> Inbox {
        Inbox { buf: BytesMut::new(), room: FIRST, small: 0, most: 0, grown: false, head_room: 0, raised: false, filled: false }
    }

    /// With nothing unread, give up an allocation larger than [`KEPT_READ`] or one started larger
    /// than [`FIRST`] after a long head. Only when giving it up do we reset the next read's size.
    pub(crate) fn settle(&mut self) {
        if self.buf.is_empty() && (self.grown || self.raised) {
            let head_room = self.head_room;
            let raised = head_room != 0;
            *self = Inbox { room: if raised { head_room as usize } else { FIRST }, head_room, raised, ..Inbox::new() };
        }
    }

    /// The connection has waited past [`FREE_AFTER`](crate::watch::FREE_AFTER): with nothing unread, the
    /// buffer is freed (what a request still holds of it stays the request's), and the next read
    /// makes one of the room it would have been offered.
    fn give_back(&mut self) {
        if !self.buf.is_empty() {
            return;
        }
        #[cfg(test)]
        if self.buf.capacity() != 0 {
            FREED.set((FREED.get().0 + 1, FREED.get().1));
        }
        self.buf = BytesMut::new();
        self.grown = false;
    }

    /// How much room the buffer has, counted from what has been taken of it.
    #[cfg(test)]
    pub(crate) fn room(&self) -> usize {
        self.buf.capacity()
    }

    /// Whether the buffer's allocation is larger than `bound`, where nothing else holds a part
    /// of it (the room is then counted from the allocation's start).
    #[cfg(test)]
    pub(crate) fn larger_than(&mut self, bound: usize) -> bool {
        self.buf.try_reclaim(bound + 1) || self.buf.capacity() > bound
    }

    fn data(&self) -> &[u8] {
        &self.buf
    }

    /// What is unread, to change in place: the chunks a piece gathers are moved down over their
    /// framing here ([`body::Decoder::gather`]). The buffer holds these bytes alone, as what the
    /// app holds of it was split off.
    pub(crate) fn data_mut(&mut self) -> &mut [u8] {
        &mut self.buf
    }

    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    /// One that has read `bytes`, for a test of what reads from it.
    #[cfg(test)]
    pub(crate) fn holding(bytes: &[u8]) -> Inbox {
        let mut inbox = Inbox::new();
        inbox.buf.extend_from_slice(bytes);
        inbox
    }

    /// Drops the first `count` bytes: a body's framing, which no one is given. For how much the
    /// next read is offered it is a piece of the smallest size, so a body that is all framing
    /// (extensions, trailers) is read [`READ`] bytes at a time.
    pub(crate) fn skip(&mut self, count: usize) {
        self.most = self.most.max(count.min(1));
        self.buf.advance(count);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// The first `count` bytes, which share the buffer: nothing is copied.
    pub(crate) fn take(&mut self, count: usize) -> Bytes {
        self.most = self.most.max(count);
        self.buf.split_to(count).freeze()
    }

    /// A head of `count` bytes, as [`Inbox::take`], noting the room a read that begins again would
    /// need for one as long ([`Inbox::settle`]): hyper's read buffer, which grows while reads fill
    /// it and shrinks only after two reads that fill less than half, reads a head as long as the
    /// last in one read too.
    pub(crate) fn take_head(&mut self, count: usize) -> Bytes {
        self.head_room = if count > FIRST { count.min(READ_MOST).next_power_of_two().max(READ) as u32 } else { 0 };
        self.take(count)
    }

    /// Everything not read, for the committed switch's stream.
    fn rest(self) -> Bytes {
        self.buf.freeze()
    }

    /// Reads from `io` once. Room is made when little is left: in the same allocation when
    /// nothing else holds its bytes (a request's headers share them until they are dropped), in
    /// a new one otherwise. `limit`: how long what is unread may be with what is read behind it
    /// (a head, up to the app's limit); no room is made for more.
    ///
    /// Inlined always: into the read for a head, as it was when that was its one caller, and
    /// into the read for a body ([`Conn::fill`]), which is a function apart.
    #[inline(always)]
    pub(crate) fn poll_fill<I: AsyncRead + Unpin>(
        &mut self,
        io: &mut I,
        cx: &mut Context<'_>,
        limit: usize,
    ) -> Poll<io::Result<usize>> {
        // The pieces taken since the last of these reads set the room this one is made for.
        // Nothing taken (a head that has not ended) leaves the room as it is.
        if self.most > 0 {
            self.room = self.room.min(self.most.saturating_mul(2).clamp(READ, READ_MOST));
        }
        // Room from when the pieces were larger is given back.
        let roomy = self.buf.capacity() > 4 * self.room.max(self.buf.len());
        if roomy || self.buf.capacity() - self.buf.len() < self.room / 2 {
            // Room for what a read is offered in all, with what is unread at its front (part of
            // a head), and behind that half a read's worth at least and half as much again as is
            // unread: taken back in the allocation where it has that much and nothing else holds
            // a part of it, and otherwise in a new one of just that size. So the room made
            // grows with what is held, and a head that comes in small reads is moved to a new
            // allocation only when it has grown by half since the last: about three times its
            // length is copied in all, however many reads bring it (its first bytes at every
            // move, its last at none). (`BytesMut::reserve`
            // would make the allocation larger: twice what it was, or the room asked for behind
            // everything taken of it so far.) And for no more than the limit leaves: a head
            // that does not end is read in a buffer that grows to the app's limit for a head
            // and not past it.
            let most = limit.saturating_sub(self.buf.len()).max(1);
            let more = self.room.saturating_sub(self.buf.len()).max(self.room / 2 + self.buf.len() / 2).min(most);
            // (A buffer freed at the mark holds no allocation, which takes back nothing.)
            if roomy || !self.buf.try_reclaim(more) {
                let mut fresh = BytesMut::with_capacity(self.buf.len() + more);
                fresh.extend_from_slice(&self.buf);
                #[cfg(test)]
                if !self.buf.is_empty() {
                    MOVED.set((MOVED.get().0 + 1, MOVED.get().1 + self.buf.len()));
                }
                self.grown = fresh.capacity() > KEPT_READ;
                self.buf = fresh;
            }
        }
        #[cfg(test)]
        HELD.set(HELD.get().max(self.buf.capacity()));
        let offered = self.buf.capacity() - self.buf.len();
        let count = {
            let mut read = pin!(tokio::io::AsyncReadExt::read_buf(io, &mut self.buf));
            ready!(read.as_mut().poll(cx))?
        };
        self.most = 0;
        self.filled = count == offered;
        if count == offered {
            // Twice as much, in whole powers of two: 4 KB after the first size, then 8 KB.
            let twice = self.room * 2;
            let twice = if twice.is_power_of_two() { twice } else { twice.next_power_of_two() / 2 };
            self.room = twice.min(READ_MOST);
            self.small = 0;
        } else if count < self.room / 4 && self.room > READ {
            self.small += 1;
            if self.small == 2 {
                self.room = (self.room / 2).max(READ);
                self.small = 0;
            }
        } else {
            self.small = 0;
        }
        Poll::Ready(Ok(count))
    }

    /// Reads from `io` once into the room the buffer has, to learn whether the client has closed
    /// its side ([`Conn::poll_left`]): `Ok(0)` when it has. No room is made where there is any (a
    /// byte tells), so a look, which each request has, moves nothing and allocates nothing: the
    /// request it is made for still holds the bytes of its head, and room could only be made
    /// beside them. What a look does read (a request sent behind this one) is read again from,
    /// with room made, when the connection comes to it.
    ///
    /// Where there is none (what was read filled the buffer, and all of it has been taken: a
    /// head exactly as long as the app's limit, or a pipeline that ended where a read did) the
    /// look is given a new buffer of what a read is offered, and a read's worth at the most
    /// ([`READ`]), whatever the reads before it were offered: it is made beside the last
    /// request's bytes, which that request holds while it is answered, so it is not sized by
    /// them. Nothing is unread when a look is made, so nothing is copied.
    pub(crate) fn poll_look<I: AsyncRead + Unpin>(&mut self, io: &mut I, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        if self.buf.capacity() == self.buf.len() {
            self.room_for_a_look();
        }
        let offered = self.buf.capacity() - self.buf.len();
        let count = {
            let mut read = pin!(tokio::io::AsyncReadExt::read_buf(io, &mut self.buf));
            ready!(read.as_mut().poll(cx))?
        };
        self.filled = count == offered;
        Poll::Ready(Ok(count))
    }

    /// [`Inbox::poll_look`] on a plain TCP socket, with no waker ([`Conn::look_left`]):
    /// `WouldBlock` where tokio holds no read readiness for the socket, and then the kernel is
    /// not asked, as a poll would not ask it, or where the kernel has nothing; in neither case is
    /// the task's waker left with the socket. Readiness is cleared where a poll's read clears it:
    /// where the kernel had nothing, and where it gave less than the room offered, which on
    /// Linux's edge-triggered epoll shows the socket drained (tokio's `PollEvented::poll_read`),
    /// so the read for the next head asks the kernel no sooner than it would have.
    #[cfg(target_os = "linux")]
    fn try_look(&mut self, tcp: &tokio::net::TcpStream) -> io::Result<usize> {
        if self.buf.capacity() == self.buf.len() {
            self.room_for_a_look();
        }
        let offered = self.buf.capacity() - self.buf.len();
        let mut count = None;
        let looked = tcp.try_io(tokio::io::Interest::READABLE, || {
            let read = tcp.try_read_buf(&mut self.buf)?;
            count = Some(read);
            // `try_io` clears the readiness it read for a `WouldBlock`, and only for that.
            if 0 < read && read < offered {
                Err(io::ErrorKind::WouldBlock.into())
            } else {
                Ok(())
            }
        });
        let Some(count) = count else {
            looked?;
            unreachable!("a look that read nothing failed or would block")
        };
        self.filled = count == offered;
        Ok(count)
    }

    /// A new buffer for a look that has no room ([`Inbox::poll_look`]). Out of line, and never
    /// inlined: a look that has room, which is nearly every one, pays a comparison for it and
    /// nothing of what making room takes.
    #[cold]
    #[inline(never)]
    fn room_for_a_look(&mut self) {
        let mut fresh = BytesMut::with_capacity(self.buf.len() + self.room.min(READ));
        fresh.extend_from_slice(&self.buf);
        self.buf = fresh;
        #[cfg(test)]
        {
            HELD.set(HELD.get().max(self.buf.capacity()));
            LOOKED.set(LOOKED.get().max(self.buf.capacity()));
        }
    }
}

std::thread_local! {
    /// While its connection calls its service with a request: what the planned read and write
    /// make of the request's field names, whether an `Accept-Encoding` line offers a coding and
    /// whether an `Origin` or `Sec-Fetch-Site` line is there for the same-origin check ([`names`]).
    /// Only [`Forget::note`] sets it.
    static NAMES: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// What the planned read and write make of the field names of the request this thread's
/// connection is calling its service with, as [`head::build`] classed them while it read the head
/// (`crate::app::PlannedRead::names`, with `PlannedRead::READ` set, the write's own
/// `PlannedRead::WRITE_DECLINES` beside the read's classes, `PlannedRead::CODED` for an
/// `Accept-Encoding` line other than `identity` and `PlannedRead::SITED` for an `Origin` or
/// `Sec-Fetch-Site` line), so neither plan reads them again: 0 for a
/// request this connection did not read, or once the call has ended.
#[inline(always)]
pub(crate) fn names() -> u8 {
    NAMES.get()
}

/// The note of a head's names ([`NAMES`]) for its service's call with the request: made only
/// from the names [`head::build`] gives with the request it made (`Head::names`), so a refused
/// head notes nothing, and cleared when it is dropped, once the call has returned or unwound. A
/// note left behind would admit another request's names. With `true`, the head's field lines are
/// the thread's ([`FIELDS`], [`OUTSIDE`]) for the call, made so only for a head [`head::build`]
/// left them outside its map for (`Head::held`), and go with the note, with the head's bytes,
/// where they have not gone in the map.
struct Forget {
    held: bool,
    /// The call has returned ([`Forget::returned`]): unset where it unwinds.
    returned: bool,
}

impl Forget {
    #[inline(always)]
    fn note(names: u8, held: bool) -> Forget {
        NAMES.set(names);
        if held {
            OUTSIDE.set(true);
        }
        Forget { held, returned: false }
    }

    /// The service's call with the request has returned, so a fill of its held lines is the
    /// connection's to note ([`release`]).
    #[inline(always)]
    fn returned(&mut self) {
        self.returned = true;
    }
}

impl Drop for Forget {
    #[inline(always)]
    fn drop(&mut self) {
        NAMES.set(0);
        if self.held {
            release(self.returned);
        }
    }
}

/// Lets the lines of a head [`FIELDS`] holds go, where they have not gone in its map ([`fill`]).
/// Where they have and the call `returned`, notes it for the connection ([`FILLED`]), which then
/// holds no head again. Runs behind every head the connection held. Not noted where the call
/// unwinds: the connection does not read [`PLANNED`] after it, and the next connection on this
/// thread would hold no head.
#[inline(never)]
fn release(returned: bool) {
    if OUTSIDE.replace(false) {
        FIELDS.with_borrow_mut(head::Fields::clear);
    } else if returned {
        PLANNED.set(FILLED);
    }
}

std::thread_local! {
    /// While its connection calls its service with a request a plan may answer: the field lines
    /// of its head, which are not in its header map yet ([`head::Fields`]). Filled by
    /// [`head::build`], and emptied as the call ends ([`Forget`]) or as the lines go in the map
    /// ([`fill`]). The room for the lines is the thread's, kept from one request to the next.
    static FIELDS: std::cell::RefCell<head::Fields> = const { std::cell::RefCell::new(head::Fields::new()) };
    /// [`FIELDS`] holds the lines of the request its connection is calling its service with: a
    /// flag of its own, which every request reads where it may be read, so that a request with
    /// its lines in its map reads one byte.
    static OUTSIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// [`ANSWERED`] where a plan answered the request this thread's connection called its service
    /// with last ([`planned`]), set by the router, and [`FILLED`] where that request's head had its
    /// lines held and they went in its map, set as the call ends ([`release`]); read and cleared
    /// by the connection after its call, where its service plans (`Conn::defers`), so both are
    /// the connection's own. A plan binds only on a router built for Corten's own connection
    /// (`direct`), and both plans require HTTP/1.1, so no other connection is answered by one.
    /// In production only a planned call that unwinds after [`planned`] leaves [`ANSWERED`] set,
    /// as its connection does not read it after an unwind. The next connection here that reads
    /// it then holds its next head's lines outside its map where it need not. Where no plan
    /// answers that head, it costs the fill ([`fill`]), and that connection, having filled a head
    /// it held, holds no head for the rest of its life ([`MIXES`]), so a connection whose
    /// requests a plan answers loses the saving on each head after it. Where a plan answers it,
    /// it saves the map. Whatever reads the request reads the same map either way. Not cleared
    /// before each call, which would cost every planned connection a store for what is a
    /// cost-only miss.
    static PLANNED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// [`PLANNED`]: a plan answered the request.
const ANSWERED: u8 = 1;
/// [`PLANNED`]: the request's head had its lines held outside its map, and they went in it.
const FILLED: u8 = 2;

/// `Conn::defers` of a connection that filled a head it held ([`FILLED`]): it mixes planned
/// requests with others, and holds no head again, as this plans no method
/// ([`head::declines`]). Not 0, so the connection still reads and clears [`PLANNED`] after each
/// call and a planned answer never leaves it set for another. A client that alternates a planned
/// read with a page pays one fill, not one on every other request, and then has each head put in
/// its map as it is read. Set only behind a held head, so a request behind an unplanned one does
/// the work it did before.
const MIXES: u8 = 0x80;

/// Notes that a plan answers the request this thread's connection is calling its service with
/// ([`PLANNED`]), so the connection holds the lines of its next head outside its map.
#[inline(always)]
pub(crate) fn planned() {
    PLANNED.set(ANSWERED);
}

/// Whether the request this thread's connection is calling its service with has field lines
/// that are not in its header map ([`FIELDS`]).
#[inline(always)]
pub(crate) fn deferred() -> bool {
    OUTSIDE.get()
}

/// `read` of the field lines the request has outside its header map ([`FIELDS`]), or `None`
/// where it has none there: every line is in its map.
#[inline]
pub(crate) fn fields<R>(read: impl FnOnce(&head::Fields) -> R) -> Option<R> {
    if deferred() {
        Some(FIELDS.with_borrow(read))
    } else {
        None
    }
}

/// Puts the field lines the request has outside `headers`, its header map, in it, in the head's
/// order, as the connection would have put them as it read the head: what the router does before
/// anything but a plan's own checks reads the request.
#[inline(always)]
pub(crate) fn fill(headers: &mut HeaderMap) {
    if deferred() {
        fill_held(headers);
    }
}

#[inline(never)]
fn fill_held(headers: &mut HeaderMap) {
    #[cfg(test)]
    FILLED_HEADS.set(FILLED_HEADS.get() + 1);
    OUTSIDE.set(false);
    FIELDS.with_borrow_mut(|fields| fields.filled(headers));
}

#[cfg(test)]
std::thread_local! {
    /// Heads this thread's connections gave their service with their lines outside the map.
    pub(crate) static DEFERRED_HEADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Of those, the heads whose lines went in the map.
    pub(crate) static FILLED_HEADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Puts the request's `Content-Type` lines alone in `headers`, its empty header map, where its
/// field lines are outside it: the one field a planned write's reader reads (`Json<T>`), handed
/// the map with nothing else in it, which goes to the answer emptied
/// (`crate::app::ReadOutput::prepare`) once the body is read.
#[inline]
pub(crate) fn fill_type(headers: &mut HeaderMap) {
    if deferred() {
        FIELDS.with_borrow(|fields| fields.fill_type(headers));
    }
}

/// `read` of the request's field lines in a header map: its own, or one made of the lines it has
/// outside it. For the plans' debug checks, which compare the note with the lines.
pub(crate) fn whole<R>(headers: &HeaderMap, read: impl FnOnce(&HeaderMap) -> R) -> R {
    match fields(|fields| {
        let mut whole = HeaderMap::new();
        for name in fields.names() {
            if !whole.contains_key(name) {
                for value in fields.values(name) {
                    whole.append(name.clone(), HeaderValue::from_bytes(value).expect("the parser let it through"));
                }
            }
        }
        whole
    }) {
        Some(whole) => read(&whole),
        None => read(headers),
    }
}

std::thread_local! {
    pub(crate) static SPARE_OUT: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) };
}

/// A connection borrows the thread's spare only when it first needs room for an answer.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    #[inline(always)]
    fn copy_piece(&mut self, piece: &[u8], after: &[u8]) {
        let len = self.len();
        let added = piece.len();
        if added > self.capacity() - len {
            // Don't grow a batch that fits past what rest keeps. A partial write can
            // leave a sent prefix in front of another flush's worth of small pieces.
            let growth = if len < OUT_KEPT { (2 * len).min(OUT_KEPT) } else { 2 * OUT_KEPT };
            let room = (len + added + after.len()).max(growth).next_multiple_of(256);
            self.reserve_exact(room - len);
        }
        self.extend_from_slice(piece);
        self.extend_from_slice(after);
    }
}

impl std::ops::Deref for Out {
    type Target = Vec<u8>;

    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl std::ops::DerefMut for Out {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        if self.capacity() == OUT_FIRST {
            self.clear();
            let _ = SPARE_OUT.try_with(|spare| spare.set(std::mem::take(&mut self.0)));
        }
    }
}

std::thread_local! {
    /// The emptied list of where a closed connection's last head's lines were, with room for no
    /// more than [`LINES_KEPT`], for the next connection on this thread with no list of its own: a
    /// new one, or one that freed a larger list while it waited ([`Conn::rest`]).
    static SPARE_LINES: std::cell::Cell<Vec<head::Indices>> = const { std::cell::Cell::new(Vec::new()) };
}

/// Where the lines of the head being read are ([`head::scan`]). A connection with no list when
/// [`head::scan`] notes a head's first line takes the thread's spare one, where one is kept
/// ([`borrow_lines`]), and gives its own back when it closes, so a connection that closes after
/// one request does not allocate one of its own (a list is made by the first line pushed into
/// it). A connection whose head has no lines to note, or is refused before they are noted, does
/// not touch the spare. Only one that has room for no more than [`LINES_KEPT`] lines is kept, as a
/// waiting connection frees a larger one ([`Conn::rest`]), and a list given back over a spare
/// already kept takes its place.
struct LinePlaces(Vec<head::Indices>);

/// Makes `lines`, a list with no room, the thread's spare one ([`LinePlaces`]), where one is kept.
#[inline(never)]
pub(crate) fn borrow_lines(lines: &mut Vec<head::Indices>) {
    if let Ok(spare) = SPARE_LINES.try_with(std::cell::Cell::take) {
        *lines = spare;
    }
}

impl std::ops::Deref for LinePlaces {
    type Target = Vec<head::Indices>;

    fn deref(&self) -> &Vec<head::Indices> {
        &self.0
    }
}

impl std::ops::DerefMut for LinePlaces {
    fn deref_mut(&mut self) -> &mut Vec<head::Indices> {
        &mut self.0
    }
}

impl Drop for LinePlaces {
    fn drop(&mut self) {
        if self.capacity() != 0 && self.capacity() <= LINES_KEPT {
            self.clear();
            let _ = SPARE_LINES.try_with(|spare| spare.set(std::mem::take(&mut self.0)));
        }
    }
}

/// One connection's buffers and IO.
struct Conn<I> {
    io: I,
    inbox: Inbox,
    /// How many bytes of an unfinished head have been scanned, the empty lines dropped before it
    /// included as hyper holds them, or zero for a new head.
    partial: usize,
    /// The read that brought the last of those bytes filled what it was offered and no read has
    /// waited since, so the bytes the next read brings came with them ([`Conn::parse`]).
    together: bool,
    /// The last successfully parsed request's version, or HTTP/1.1 before any request.
    http11: bool,
    tunnels: bool,
    /// The methods its service answers some requests of with a plan, filling a request's header
    /// map where anything else reads it: a head a plan may answer is given with its lines outside
    /// its map ([`FIELDS`], `Readiness::defers`), or [`MIXES`] once the connection holds none.
    defers: u8,
    /// What became of the last request ([`PLANNED`]): a connection holds a head's lines outside
    /// its map only behind one a plan answered ([`ANSWERED`]), and only until it mixes
    /// ([`MIXES`]), so a client whose requests no plan answers, or whose heads a plan declines,
    /// has its lines put in the map as they are read.
    planned: u8,
    indices: LinePlaces,
    /// The header map of the last answer, emptied, for the next request.
    cached: Option<HeaderMap>,
    /// [`crate::App::max_request_head`], less the empty lines dropped before the head being read
    /// while they are held ([`Conn::drop_empty_lines`]).
    limit: usize,
    /// Answers written and not yet sent; the first `sent` bytes have gone to the IO. Kept from
    /// one answer to the next with the room they made it take, up to [`OUT_KEPT`] (`Conn::rest`).
    out: Out,
    sent: usize,
    /// A body piece too large to copy, sent after `out` and followed by `after` (a chunk's end).
    large: Option<Bytes>,
    after: &'static [u8],
    /// How many bytes have gone to the IO in all, to tell whether any of an answer has.
    gone: u64,
    /// Where the last answer written begins in all that goes to the IO ([`Conn::mark`]).
    begun: u64,
    /// Complete answers since the last successful drain and flush. A partially sent batch
    /// still counts in full; no need to track where each answer ends.
    ahead: u8,
    /// How many bytes of empty lines before the head being read were dropped
    /// ([`Conn::drop_empty_lines`]), up to [`EMPTY_LINES`].
    dropped: u8,
    /// The last three of those bytes, for hyper's look through them ([`head::lines_end`]).
    tail: [u8; 3],
    /// Bytes have gone to the IO, or an answer has ended, since its last flush completed.
    unflushed: bool,
    /// The last send waited for the IO to take more ([`Conn::poll_send`]).
    stalled: bool,
    /// A read found a clean end. Bytes already read remain available to the parser.
    eof: bool,
    /// A `100 Continue` went out behind that end, so a client that closed altogether resets
    /// ([`Conn::probe`]). Once a connection.
    probed: bool,
    /// A read failed: the connection's end ([`Conn::fail_read`]). An active body reader is given
    /// the error first, and every later look reports it ([`Conn::poll_left`]).
    read_failed: bool,
    /// Bytes still allowed after an upload was given up; never reset, as `ends` is terminal. At
    /// most [`PASSED`], so it is held in 32 bits, which keeps the connection the size it was
    /// before `probed`.
    discard_left: u32,
    /// The bound on a quiet wait after EOF or the discard cap, and whether the runtime has a
    /// clock for the closing drain ([`Conn::start_drain`]). One field, as every connection holds
    /// it from when it is accepted.
    quiet: Quiet,
    /// The task has waited since the last answer's head was written: the date is brought up to
    /// date before the next is, and a body asked for more is asked after a look for its
    /// client's end ([`Conn::poll_body`]).
    waited: bool,
    vectored: bool,
    /// The pieces of the request's body given to the app since the task last waited, or since
    /// the request began ([`PIECES`]).
    given: u8,
    /// The connection's end of the body of the request being answered, until the body has been
    /// read to its end, has failed, or has been dropped by the app and read past or given up
    /// ([`Conn::poll_feed`]). While it is here, what is unread is the body's, and no head is read.
    feed: Option<Feed>,
    /// The request being answered is the connection's last: its body could not be read to its
    /// end, or was left unread with more of it to come than is read past ([`Conn::pass`]).
    ends: bool,
    /// And its answer says so (`connection: close`), if its head is not written yet: the body was
    /// left unread. (One that failed as the app read it closes the connection without a word, as
    /// with hyper, which stops reading there and does not note that it will close.)
    unkept: bool,
    switch: Option<SwitchRequest>,
}

/// State for checking the handler's final response. Only a committed upgrade
/// survives that check; an ordinary request leaves this absent.
pub(crate) enum SwitchRequest {
    Connect,
    Offered(Offered),
}

impl SwitchRequest {
    fn connect(&self) -> bool {
        match self {
            Self::Connect => true,
            Self::Offered(offer) => offer.tunnel,
        }
    }
}

/// What a client that waits to be told to send its body is told (`Expect: 100-continue`), as
/// hyper writes it.
const GO_ON: &[u8] = b"HTTP/1.1 100 Continue\r\n\r\n";
/// How many bytes of a dropped body [`Conn::pass`] can parse and still keep the connection.
/// The last read can bring more bytes than this. The threshold equals hyper's first two
/// reads (8 KiB, then 16 KiB).
const PASSED: usize = 8_192 + 16_384;
const _: () = assert!(PASSED <= u32::MAX as usize);
/// How long an answer may wait with nothing written once its client's end is known, or an
/// abandoned upload has been read past as far as it is ([`Conn::poll_quiet`]), where
/// [`crate::App::send_timeout`] is `None`: its default. Behind a proxy, the proxy's clean close of
/// its connection is how its client's abort arrives, and a half-close looks the same.
const QUIET: Duration = Duration::from_secs(60);
/// How long after the quiet wait begins, once a known EOF's `100 Continue` probe has flushed, the
/// connection first asks the kernel whether its client reset it, doubling after each look that
/// finds no reset, up to the quiet bound ([`Conn::probe`]). A client that closed altogether
/// answers the probe with a reset a round trip after it goes; one that only closed its sending
/// side reads it.
const RESET_CHECK: Duration = Duration::from_millis(1);
/// The longest a closing connection waits for more of what its client sent behind the last answer.
/// Bytes already there when the wait ends may still be read and discarded ([`Drain`]).
const DRAIN: Duration = Duration::from_millis(50);

/// A connection's bound on a quiet wait ([`Conn::poll_quiet`]). Its boxed timer is made only
/// while a quiet wait runs. The tests pin the enum's 16-byte layout on x86-64 Linux to guard
/// the size of the connection state. The closing drain makes its own timer, in [`Drain`].
enum Quiet {
    /// The runtime the server runs on has no clock, as it found once when it started
    /// ([`has_clock`]): no timer is made, no quiet wait is bounded, and the connection closes
    /// without the closing drain.
    Clockless,
    /// No timer runs; a quiet wait is bounded by this: the send timeout, or [`QUIET`].
    Idle(Duration),
    /// A timer runs.
    Timed(Pin<Box<Timed>>),
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
const _: () = assert!(std::mem::size_of::<Quiet>() == 16);

impl Quiet {
    /// The quiet bound, where the runtime has a clock.
    fn bound(&self) -> Option<Duration> {
        match self {
            Quiet::Clockless => None,
            Quiet::Idle(bound) => Some(*bound),
            Quiet::Timed(timed) => Some(timed.bound),
        }
    }
}

pin_project_lite::pin_project! {
    struct Timed {
        // What `Quiet::Idle` held.
        bound: Duration,
        // Bytes written when the quiet wait last started.
        written: u64,
        #[pin]
        timer: tokio::time::Sleep,
        // After a probe ([`Conn::probe`]): when to ask next whether the client reset the
        // connection, and the wait before that look. Boxed, made only once a probe has flushed.
        check: Option<(Pin<Box<tokio::time::Sleep>>, Duration)>,
    }
}

/// Why an answer cannot go on, for [`Conn::end_with`].
enum End {
    /// Its handler or the body behind it failed: only a failed read leaves anything to send.
    Failed,
    /// It was taken back unwritten, cut short, or replaced by the quiet bound's 503.
    Cut,
}

/// The closing drain's remaining byte allowance, if a drain is needed.
#[must_use = "use the returned allowance to finish closing the connection"]
struct DrainLeft(Option<usize>);

impl DrainLeft {
    const NONE: Self = Self(None);
}

/// What [`Conn::poll_feed`] did for the request's body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fed {
    /// Nothing this task has to act on.
    Nothing,
    /// The app's end, in this task, was given what it waited for, and is to be polled again.
    Again,
    /// The app had dropped the body, and the body ended in the piece hyper reads ahead of the
    /// app. hyper has known the body's end since it read that piece, and has looked for the
    /// client's end from then on; this connection, which read nothing ahead, learns of both
    /// only now, and the caller that is about to write looks first ([`Conn::poll_body`]).
    EndedAhead,
    /// The feed ended or was given up while no app reader was waiting to be polled here.
    Released,
    /// As [`Fed::Again`], with the piece that fills the request's count for this poll
    /// ([`PIECES`]; a piece of gathered chunks fills it by itself): the caller wakes the task. A
    /// handler, or an answer that waits, is polled again only after other tasks have run, and
    /// then takes the piece first; after the look at the top of [`Conn::poll_body`] the answer
    /// is polled on and takes it in this poll.
    Filled,
    /// The app asked for a piece past the request's count for this poll: nothing was read, and
    /// the caller wakes the task and lets other tasks run. This is for a count filled where the
    /// poll went on: by the look at the top of [`Conn::poll_body`] ([`Fed::Filled`]), or by a
    /// piece given to a reader on another task.
    Spent,
    /// Reading the transport failed. The HTTP loop drops the connection without reporting
    /// the OS error, so an ordinary body piece does not need to carry an `io::Error` slot.
    Disconnected,
}

impl<I: AsyncRead + AsyncWrite + Unpin + 'static> Conn<I> {
    fn new(io: I, limit: usize, send_timeout: Option<Duration>, clock: bool) -> Conn<I> {
        let vectored = io.is_write_vectored();
        Conn {
            feed: None,
            ends: false,
            unkept: false,
            switch: None,
            io,
            inbox: Inbox::new(),
            partial: 0,
            together: false,
            http11: true,
            tunnels: false,
            defers: 0,
            planned: 0,
            indices: LinePlaces(Vec::new()),
            cached: None,
            limit,
            out: Out::default(),
            sent: 0,
            large: None,
            after: b"",
            gone: 0,
            begun: 0,
            ahead: 0,
            dropped: 0,
            tail: [0; 3],
            unflushed: false,
            stalled: false,
            eof: false,
            probed: false,
            read_failed: false,
            discard_left: PASSED as u32,
            quiet: match clock {
                true => Quiet::Idle(send_timeout.unwrap_or(QUIET)),
                false => Quiet::Clockless,
            },
            waited: true,
            vectored,
            given: 0,
        }
    }

    /// Standalone admission holds one complete request, without asking the service for a permit yet.
    /// Returns true if a transport refusal has already been written and the connection must close.
    #[inline(never)]
    fn receive(&mut self, held: &mut impl PendingHead) -> Result<bool, Refusal> {
        if let Some((asked, received)) = self.parse(&mut ReceiveHead)? {
            let Ok(req) = received.into_inner();
            if let Some(status) = crate::security::transport_refusal(&req) {
                let mut headers = HeaderMap::new();
                headers.insert(header::CACHE_CONTROL, crate::cache::PRIVATE_NO_STORE);
                self.write_last(status, asked.http11, &mut headers);
                return Ok(true);
            }
            held.put(asked, req);
        }
        Ok(false)
    }

    /// Dispatches a complete head in place. Only the handler's future and the facts needed to
    /// write its answer leave here, not another copy of the request's parts.
    #[inline(never)]
    fn parse<S: tower_service::Service<http::Request<Body>>>(
        &mut self,
        service: &mut S,
    ) -> Result<Option<(Asked, S::Future)>, Refusal> {
        let mut bytes = self.inbox.data();
        if bytes.is_empty() {
            return Ok(None);
        }
        let mut ended = false;
        // One comparison for a head with no empty lines before it: the bytes below a CR are
        // looked at again out of line ([`Conn::drop_empty_lines`]).
        if bytes[0] <= b'\r' {
            ended = self.drop_empty_lines()?;
            bytes = self.inbox.data();
            if bytes.is_empty() {
                // hyper has parsed them and looks again from here, as for any unfinished head.
                self.partial = usize::from(self.dropped);
                self.together = self.inbox.filled;
                return Ok(None);
            }
        }
        #[cfg(test)]
        PARSED.set(PARSED.get() + 1);
        // The dropped lines count against the limit as they do in hyper, which parses them with
        // the head they are before: `limit` is without them while they are held, and `dropped`,
        // read only where a head was unfinished, counts them.
        let found = match self.partial {
            // A head found unfinished is looked through again when its end may have come, as
            // hyper looks (`is_complete_fast`), so one sent a few bytes at a time is not parsed
            // for each piece. hyper's look takes in the empty lines it holds before the head,
            // where a pair of them is an end ([`head::lines_end`]).
            0 => head::scan(bytes, self.limit, &mut self.indices),
            had if bytes.len() >= self.limit
                || ended
                || (self.dropped != 0 && head::lines_end(self.tail, usize::from(self.dropped), &[], had))
                || head::may_be_whole(bytes, had.saturating_sub(usize::from(self.dropped))) =>
            {
                head::scan(bytes, self.limit, &mut self.indices)
            }
            // And once more without its end where hyper would have had these bytes in the read
            // that brought the ones before them: its first read is of `READ` bytes and this
            // connection's of `FIRST`, and what is wrong in a head is refused when a parse sees
            // it, whether the head ends or not. So as far as hyper's first read reaches, bytes
            // that came together (the read before these filled what it was offered, and these
            // were there without a wait) are parsed together: a wrong line in the first `READ`
            // bytes of a head that came at once is refused here as there. A head of that length
            // that is right is parsed once more than its end alone would have it parsed only if
            // it is longer than two reads.
            had if self.together && had < READ => {
                head::scan(&bytes[..bytes.len().min(READ - usize::from(self.dropped))], self.limit, &mut self.indices)
            }
            _ => Ok(None),
        };
        let found = match found {
            Ok(found) => found,
            Err(Refusal::Bad) if self.limit >= head::H2_PREFACE.len() && bytes.starts_with(head::H2_PREFACE) => {
                return Err(Refusal::Http2);
            }
            Err(Refusal::Bad) if self.limit >= head::H2_PREFACE.len() && head::H2_PREFACE.starts_with(bytes) => {
                // httparse already refused the version. Check the very next byte, even if
                // it is not a line ending; only the complete preface gets a silent close.
                self.partial = 0;
                return Ok(None);
            }
            Err(why) => return Err(head::refused(bytes, self.limit, why)),
        };
        let Some(scanned) = found else {
            // A head that reaches the limit unfinished is refused without waiting for the rest.
            if bytes.len() >= self.limit {
                return Err(head::too_large(bytes, self.limit));
            }
            self.partial = usize::from(self.dropped) + bytes.len();
            self.together = self.inbox.filled;
            return Ok(None);
        };
        self.partial = 0;
        // The next head has the whole limit again.
        self.limit += usize::from(std::mem::take(&mut self.dropped));
        let length = scanned.len;
        let bytes = self.inbox.take_head(length);
        let http11 = scanned.http11;
        let mut body = None;
        // A service that answers some requests with a plan is given a head a plan may answer
        // with its field lines outside its map, which it fills where anything else reads it
        // ([`FIELDS`]).
        let declines = match self.planned {
            0 => 0,
            // None once the connection mixes: [`MIXES`] plans no method.
            ANSWERED => head::declines(&scanned, self.indices.len(), self.defers),
            // The last head's lines were held and went in its map ([`FILLED`]).
            _ => {
                self.defers = MIXES;
                0
            }
        };
        let mut built = if declines != 0 {
            FIELDS.with_borrow_mut(|fields| {
                head::build_held(bytes, scanned, &self.indices, &mut self.cached, &mut body, fields, declines)
            })
        } else {
            head::build_mapped(bytes, scanned, &self.indices, &mut self.cached, &mut body)
        };
        // The head is read where it was built, and only its parts are moved from there, into the
        // request.
        let head = match &mut built {
            Ok(head) => head,
            Err(refusal) => return Err((*refusal).after_taken_head(self.inbox.data())),
        };
        #[cfg(test)]
        DEFERRED_HEADS.set(DEFERRED_HEADS.get() + usize::from(head.held));
        // The thread's spare map, which a request before this one gave back. The head has put
        // nothing in the map it was made with.
        debug_assert!(head.parts.extensions.is_empty());
        head.parts.extensions = head::spare_extensions();
        // Noted for the service's call with the request alone, until it returns or unwinds, and
        // the field lines with it.
        let mut forget = Forget::note(head.names, head.held);
        head.offer(&mut self.switch, self.tunnels);
        // A refused head returned above; the arm for one is that answer again, not a panic.
        let (parts, keep_alive) = match built {
            Ok(Head { parts, keep_alive, .. }) => (parts, keep_alive),
            Err(refusal) => return Err(refusal.after_taken_head(self.inbox.data())),
        };
        self.http11 = http11;
        let asked = Asked { head: parts.method == Method::HEAD, http11, keep_alive };
        let answering = if let Some(said) = body {
            service.call(self.request(parts, said, length))
        } else {
            service.call(http::Request::from_parts(parts, Body::empty()))
        };
        forget.returned();
        Ok(Some((asked, answering)))
    }

    /// Drops the empty lines (CRLF, or a bare LF) before a request line, which RFC 9112 2.2 lets
    /// a server ignore, so a client that sends them a byte at a time does not have them parsed
    /// again with each byte; a CR that is the last byte read waits for what follows it. More
    /// than [`EMPTY_LINES`] bytes of them before one head are refused (400) and end the
    /// connection, where hyper takes them up to the limit on a head; as many as the limit is a
    /// head too large (431), and comes first. Both are answered
    /// whatever follows the lines (`Conn::refuse`). Neither is read past: the walk stops at
    /// the first line beyond either. They are still hyper's
    /// unread bytes, and its unfinished head's ([`Conn::nothing_unread`], `partial`). `true` where
    /// hyper, looking again for the end of a head it found unfinished, finds one among them.
    /// While they are held, `limit` is without them, as they count against it in hyper, and a
    /// method behind them is measured against what they leave of it ([`head::too_large`]); a
    /// head found behind them gives them back ([`Conn::parse`]). Nothing is done where the first
    /// byte unread, below a CR, is neither a CR nor an LF.
    #[cold]
    #[inline(never)]
    fn drop_empty_lines(&mut self) -> Result<bool, Refusal> {
        let bytes = self.inbox.data();
        if !matches!(bytes[0], b'\r' | b'\n') {
            return Ok(false);
        }
        let before = usize::from(self.dropped);
        // Read no further than the first line past the cap, or than what is left of the limit.
        let most = (EMPTY_LINES + 1 - before).min(self.limit);
        let mut at = 0;
        while at < most {
            match bytes[at..] {
                [b'\n', ..] => at += 1,
                [b'\r', b'\n', ..] => at += 2,
                _ => break,
            }
        }
        // Lines that fill the limit are what hyper holds of a head too large, which it refuses
        // when what it holds reaches the limit, whether more of them follow or not.
        if at >= self.limit {
            return Err(Refusal::TooLarge);
        }
        let dropped = before + at;
        if dropped > EMPTY_LINES {
            #[cfg(test)]
            EMPTIED.set(EMPTIED.get() + 1);
            return Err(Refusal::Bad);
        }
        let ended = self.partial != 0 && head::lines_end(self.tail, before, &bytes[..at], self.partial);
        self.tail = std::array::from_fn(|byte| match (dropped + byte).checked_sub(3) {
            Some(place) if place >= before => bytes[place - before],
            Some(place) => self.tail[place + 3 - before],
            None => 0,
        });
        self.dropped = dropped as u8;
        // Less than the limit (above): some of it is left for the head behind them.
        self.limit -= at;
        self.inbox.skip(at);
        Ok(ended)
    }

    /// Nothing the client has sent waits to be read: the empty lines dropped before a head are
    /// as unread as they are in hyper's buffer, where they wait for the head behind them.
    #[inline]
    fn nothing_unread(&self) -> bool {
        self.inbox.is_empty() && self.dropped == 0
    }

    /// Writes everything written so far to the IO and flushes it. Pending: the IO has no room,
    /// and wakes the task when it has; `stalled` says so until a send has not had to wait.
    #[inline]
    fn poll_send(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let sent = self.poll_out(cx);
        self.stalled = sent.is_pending();
        sent
    }

    /// [`Conn::poll_send`], but for `stalled`.
    fn poll_out(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        #[cfg(test)]
        OUT.set((OUT.get().0.max(self.out.len()), OUT.get().1.max(self.out.capacity())));
        loop {
            let rest = &self.out[self.sent..];
            let wrote = match &self.large {
                None if rest.is_empty() => break,
                None => ready!(Pin::new(&mut self.io).poll_write(cx, rest))?,
                Some(large) if self.vectored => {
                    let parts = [io::IoSlice::new(rest), io::IoSlice::new(large), io::IoSlice::new(self.after)];
                    ready!(Pin::new(&mut self.io).poll_write_vectored(cx, &parts))?
                }
                Some(large) if rest.is_empty() => ready!(Pin::new(&mut self.io).poll_write(cx, large))?,
                Some(_) => ready!(Pin::new(&mut self.io).poll_write(cx, rest))?,
            };
            if wrote == 0 {
                return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
            }
            self.unflushed = true;
            self.gone += wrote as u64;
            let of_out = wrote.min(rest.len());
            self.sent += of_out;
            if self.sent == self.out.len() {
                self.out.clear();
                self.sent = 0;
            } else if self.sent >= FLUSH_AT {
                // What has gone is not kept in front of what has not: a client that takes its
                // answers slowly enough that some are always unsent would otherwise have the
                // buffer hold every byte sent since it was last empty. Once a write's worth has
                // gone, so each byte is moved at most once for a write's worth sent. (`mark` and
                // `unwrite` count from `sent`, and stay as they are.)
                self.out.drain(..self.sent);
                self.sent = 0;
            }
            let mut wrote = wrote - of_out;
            if let Some(large) = &mut self.large {
                let of_large = wrote.min(large.len());
                large.advance(of_large);
                wrote -= of_large;
                if large.is_empty() {
                    // What follows the piece and was not written with it.
                    self.large = None;
                    self.out.extend_from_slice(&self.after[wrote..]);
                    self.after = b"";
                }
            }
        }
        if self.unflushed {
            ready!(Pin::new(&mut self.io).poll_flush(cx))?;
            self.unflushed = false;
            self.ahead = 0;
        }
        Poll::Ready(Ok(()))
    }

    async fn send(&mut self) -> io::Result<()> {
        poll_fn(|cx| self.poll_send(cx)).await
    }

    /// Waits for more of a head: what has been written goes out first. `Ok(0)` when the client
    /// has closed its side, or the server is shutting down and the connection is between requests
    /// (`first`: no request has been read yet, so the one arriving is read and answered). A send
    /// that failed ends it as these do (`Ok(0)`), as it did before a read error had a way of its
    /// own: the delivery behind it ([`Conn::deliver`]) finds the failure again. `Err` is the read's
    /// alone, a failed read's or the header timeout's ([`serve_with_readiness`] tells them apart).
    ///
    /// Where the send before this one waited, the read comes first. A clean end leaves every
    /// complete answer in the queue; unlike a reset, it does not end a pending delivery. A read
    /// that fails there is not followed by a send: the answers are offered once, by what ends the
    /// connection ([`Conn::offer`]).
    // Always inlined: a second service type on one stream type (an `App` and a service on
    // `Server`, or two on wrapped streams) gives this a second caller, and left to itself it
    // becomes a shared call on every request's path.
    #[inline(always)]
    fn poll_head(&mut self, cx: &mut Context<'_>, closing: &AtomicBool, first: bool) -> Poll<io::Result<usize>> {
        let waited = self.stalled;
        if !waited {
            if let Poll::Ready(Err(_)) = self.poll_send(cx) {
                return Poll::Ready(Ok(0));
            }
        }
        if closing.load(Relaxed) && (!first || self.nothing_unread()) {
            return Poll::Ready(Ok(0));
        }
        // What is unread is part of a head, shorter than the limit (`parse`).
        let read = if self.eof { Poll::Ready(Ok(0)) } else { self.inbox.poll_fill(&mut self.io, cx, self.limit) };
        if matches!(read, Poll::Ready(Ok(0))) {
            self.eof = true;
        }
        if waited {
            if let Poll::Ready(Err(_)) = read {
                return read;
            }
            if let Poll::Ready(Err(_)) = self.poll_send(cx) {
                return Poll::Ready(Ok(0));
            }
        }
        if read.is_pending() {
            // What comes after a wait did not come with what was read before it (`parse`).
            self.together = false;
            self.rest();
        }
        read
    }

    /// The connection waits for a request: what holds nothing and has more room than a waiting
    /// connection keeps is given up ([`KEPT_READ`], [`OUT_KEPT`], [`LINES_KEPT`]). (While part of a
    /// head waits for the rest, or an answer for its client to take it, that buffer stays.)
    fn rest(&mut self) {
        self.inbox.settle();
        if self.indices.capacity() > LINES_KEPT {
            self.indices.0 = Vec::new();
        }
        let sent = self.out.is_empty() && self.large.is_none();
        if sent && self.out.capacity() > OUT_KEPT {
            self.out.0 = Vec::new();
        }
        #[cfg(test)]
        if self.inbox.is_empty() && sent {
            let (waits, most, lines) = IDLE.get();
            IDLE.set((waits + 1, most.max(self.inbox.room() + self.out.capacity()), lines.max(self.indices.capacity())));
        }
    }

    /// The connection has waited for a request past [`FREE_AFTER`](crate::watch::FREE_AFTER), and its clock
    /// has woken it ([`crate::watch::Watch::to_free`]): its read buffer, where nothing is unread
    /// ([`Inbox::give_back`]), and its buffer of answers, where nothing is unsent, are freed to the
    /// allocator. Its next read and its next answer make them again as a new connection's first
    /// do ([`Conn::lend`]). Never while requests come one after another: the mark it looks at is
    /// cleared as each head arrives.
    #[cold]
    fn give_back(&mut self) {
        self.inbox.give_back();
        if self.out.is_empty() && self.large.is_none() && self.out.capacity() != 0 {
            // Freed, not given to the thread's spare as a closing connection's is (`Out`'s drop).
            drop(std::mem::take(&mut self.out.0));
            #[cfg(test)]
            FREED.set((FREED.get().0, FREED.get().1 + 1));
        }
    }

    /// Room for an answer's head, where the connection has none yet or has freed what it had.
    #[inline]
    fn lend(&mut self) {
        if self.out.capacity() == 0 {
            let spare = SPARE_OUT.take();
            self.out.0 = if spare.capacity() == 0 { Vec::with_capacity(OUT_FIRST) } else { spare };
        }
    }

    /// Look for a read failure before more app work or output. A clean end is latched, not
    /// reported as an error; a failure is latched too ([`Conn::fail_read`]), and reported by
    /// every look after it. Take at most one read ahead, and only when nothing waits to be
    /// parsed. An active body owns the reader; once it is given up, no bytes are parsed again.
    fn poll_left(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if !self.eof && self.feed.is_none() {
            if self.ends {
                return self.look_past_upload(cx);
            }
            if self.nothing_unread() {
                return self.poll_look_left(cx);
            }
        }
        Ok(())
    }

    /// The read of [`Conn::poll_left`] where it reads: one that leaves the waker with the socket.
    #[inline]
    fn poll_look_left(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if let Poll::Ready(read) = self.inbox.poll_look(&mut self.io, cx) {
            match read {
                Ok(count) => {
                    self.eof = count == 0;
                    #[cfg(test)]
                    ENDS_SEEN.set(ENDS_SEEN.get() + usize::from(self.eof));
                }
                // The idle watch runs from acceptance or the last reply's flush through
                // standalone admission. This look runs while answering or before a flush starts
                // that clock, except the look before the yield after [`TURN`] answers, which
                // follows a flush: there the watch is idle, and a header timeout shorter than
                // the time since that flush could have expired it; that error is latched as any
                // other and ends the connection. A final admission 503 stops the clock too.
                // A release check here raised the `close-own` count (`docs/design/078-own-http1.md#own-http1-half-close`).
                Err(error) => {
                    #[cfg(debug_assertions)]
                    debug_assert!(AFTER_FLUSH.get() || !crate::watch::header_timed_out(&error));
                    return Err(self.fail_read(error));
                }
            }
        }
        #[cfg(test)]
        WAKER_LOOKS.set(WAKER_LOOKS.get() + 1);
        Ok(())
    }

    /// The look before a handler is polled ([`Conn::poll_left`]), which on a plain TCP socket
    /// leaves no waker with it; `true` where the connection owes no look that leaves one before
    /// it waits: where none is made (its client's end seen, a body owning the reader, or bytes
    /// unread already, behind which no read is made, before this or after), and where the look
    /// made did leave one (an abandoned upload's, another transport's, a TLS stream's among
    /// them). The plain look finds what a poll of the socket would: tokio polls a socket only
    /// where it holds read readiness for it, and it clears that readiness once a read came short
    /// or found nothing (each request's head is such a read, unless more came behind it), and
    /// sets it again only when the kernel reports the socket readable, by an edge, since the
    /// socket's registration is edge-triggered: so with no readiness both find nothing and ask
    /// the kernel nothing, and with it both read once, into the same room, and take what came
    /// (a request behind this one, the client's end, or its reset) in the same way. What the
    /// plain look does not do is leave the waker, and the handler is polled next: where it
    /// answers in that poll, as most do, nothing more is needed, since the connection's next
    /// read, for the next head, leaves it; where it waits, [`Conn::poll_answer`] makes the look
    /// that leaves it before it waits, so a client that closes or resets while the handler waits
    /// wakes the connection as before, and the connection makes it too before it yields after
    /// [`TURN`] answers in a row. The conditions are [`Conn::poll_left`]'s, read once.
    #[inline]
    fn look_left(&mut self, cx: &mut Context<'_>) -> io::Result<bool> {
        if self.eof || self.feed.is_some() {
            return Ok(true);
        }
        if self.ends {
            self.look_past_upload(cx)?;
            return Ok(true);
        }
        if !self.nothing_unread() {
            return Ok(true);
        }
        self.try_left(cx)
    }

    /// Elsewhere than Linux, the look is the one that leaves a waker. That limit is this
    /// connection's choice, not tokio's: tokio clears a socket's readiness after a short read on
    /// kqueue as on epoll (not with `mio_unsupported_force_poll_poll`, nor on Windows), but only
    /// Linux was read and measured for the plain look (`docs/design/078-own-http1.md`).
    #[cfg(not(target_os = "linux"))]
    fn try_left(&mut self, cx: &mut Context<'_>) -> io::Result<bool> {
        self.poll_look_left(cx)?;
        Ok(true)
    }

    /// [`Conn::look_left`] where only a read is needed: on a plain TCP socket, the look without
    /// a waker, and on any other, the look that leaves one. A plain socket's watch has not
    /// expired here: the connection is answering, its watch is busy from its head's arrival, and
    /// the clock expires no busy watch (the look that polls assumes the same).
    #[cfg(target_os = "linux")]
    fn try_left(&mut self, cx: &mut Context<'_>) -> io::Result<bool> {
        let tcp = (&self.io as &dyn std::any::Any).downcast_ref::<crate::watch::Watched<tokio::net::TcpStream>>();
        let Some(tcp) = tcp else {
            self.poll_look_left(cx)?;
            return Ok(true);
        };
        debug_assert!(!tcp.watch.as_ref().is_some_and(|watch| watch.expired()));
        #[cfg(test)]
        TRIED_LOOKS.set(TRIED_LOOKS.get() + 1);
        match self.inbox.try_look(&tcp.io) {
            Ok(count) => {
                self.eof = count == 0;
                #[cfg(test)]
                ENDS_SEEN.set(ENDS_SEEN.get() + usize::from(self.eof));
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(self.fail_read(error)),
        }
        Ok(false)
    }

    /// A read failed: nothing more is read or parsed (`ends`), and every later look reports it.
    #[cold]
    fn fail_read(&mut self, error: io::Error) -> io::Error {
        self.read_failed = true;
        self.ends = true;
        error
    }

    /// A look past an abandoned upload failed. As a defense, treat a header timeout
    /// ([`crate::watch::header_timed_out`]) as a clean end, though this look does not run while
    /// idle. Any other error is a failed read ([`Conn::fail_read`]).
    #[cold]
    #[inline(never)]
    fn end_read(&mut self, error: io::Error) -> io::Result<()> {
        if crate::watch::header_timed_out(&error) {
            self.eof = true;
            return Ok(());
        }
        Err(self.fail_read(error))
    }

    #[cold]
    fn look_past_upload(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if self.read_failed {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        for _ in 0..TURN {
            if self.discard_left == 0 {
                return Ok(());
            }
            match self.poll_discard_up_to(cx, self.discard_left as usize) {
                Poll::Ready(Ok(0)) => {
                    self.eof = true;
                    return Ok(());
                }
                // At most what was asked for, so it fits.
                Poll::Ready(Ok(count)) => self.discard_left -= count as u32,
                Poll::Ready(Err(error)) => return self.end_read(error),
                Poll::Pending => return Ok(()),
            }
        }
        // A successful read need not register another wake, even when more input is ready.
        if self.discard_left != 0 {
            cx.waker().wake_by_ref();
        }
        Ok(())
    }

    fn poll_discard_up_to(&mut self, cx: &mut Context<'_>, limit: usize) -> Poll<io::Result<usize>> {
        discard_up_to(&mut self.io, cx, limit)
    }

    /// Pending app work, after output has flushed and either the input ended or an abandoned
    /// upload exhausted the discard allowance: the send timeout, or [`QUIET`] where there is
    /// none. Ordinary transport stalls have their own timeout. Where the runtime has no clock
    /// there is no bound ([`has_clock`]): the wait lasts as long as the app's work does.
    #[inline(never)]
    fn poll_quiet(&mut self, cx: &mut Context<'_>, flushed: bool) -> io::Result<()> {
        let Some(bound) = self.quiet.bound() else { return Ok(()) };
        if !flushed {
            self.quiet = Quiet::Idle(bound);
            return Ok(());
        }
        if let Quiet::Idle(_) = self.quiet {
            self.quiet = Quiet::Timed(timer(bound, self.gone));
        }
        let Quiet::Timed(timed) = &mut self.quiet else { return Ok(()) };
        let mut timed = timed.as_mut().project();
        if *timed.written != self.gone {
            *timed.written = self.gone;
            if let Some(until) = tokio::time::Instant::now().checked_add(*timed.bound) {
                timed.timer.as_mut().reset(until);
            }
        }
        if timed.timer.poll(cx).is_ready() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "corten: no answer progress past the send timeout"));
        }
        if self.probed {
            if let Some(reset) = poll_reset(timed.check, bound, &self.io, cx) {
                return Err(self.fail_read(reset));
            }
        }
        Ok(())
    }

    /// The quiet bound has fired ([`Conn::poll_quiet`]).
    fn quiet_ran_out(&self) -> bool {
        matches!(&self.quiet, Quiet::Timed(timed) if timed.timer.is_elapsed())
    }

    /// How [`serve_with_readiness`] ends a connection whose answer cannot go on ([`End`]). After a failed read
    /// the answers already made are offered once ([`Conn::offer`]), and nothing waits. Out of
    /// line and boxed, so these rare endings add no states or code of their own to the serving
    /// future's ordinary path. What the close leaves to drain, as [`Conn::close`].
    #[must_use = "await this to close the connection"]
    #[cold]
    #[inline(never)]
    fn end_with(&mut self, how: End) -> Pin<Box<dyn Future<Output = DrainLeft> + Send + '_>>
    where
        I: Send,
    {
        Box::pin(async move {
            if matches!(how, End::Failed) && !self.read_failed {
                return DrainLeft::NONE;
            }
            self.close().await
        })
    }

    /// After a failed read: what is written goes to the transport as far as it takes it without
    /// waiting, whatever an earlier send found (one that waited may find the writer ready now),
    /// and if all of it went, the write side is shut, once and without waiting (over TLS, its
    /// `close_notify`). The socket is then dropped: a writer that takes neither does not hold the
    /// connection, and no closing drain follows. Every way a read error ends the connection comes
    /// here: the read for a head, a delivery's look that finds it ([`Conn::poll_deliver`]), or
    /// a close after a failed read ([`Conn::close`]). It hands back `error` to its caller.
    #[cold]
    #[inline(never)]
    fn offer(&mut self, cx: &mut Context<'_>, error: io::Error) -> io::Error {
        if let Poll::Ready(Ok(())) = self.poll_send(cx) {
            let _ = Pin::new(&mut self.io).poll_shutdown(cx);
        }
        error
    }

    /// The 503 for a quiet-bound handler or a standalone head abandoned before dispatch. It
    /// goes behind the answers before it, then the connection closes. There is no app error
    /// page or body, and no cache may store it ([`crate::cache::PRIVATE_NO_STORE`]).
    #[cold]
    fn unavailable(&mut self, asked: Asked) {
        let mut headers = HeaderMap::new();
        headers.insert(header::CACHE_CONTROL, crate::cache::PRIVATE_NO_STORE);
        self.write_last(StatusCode::SERVICE_UNAVAILABLE, asked.http11, &mut headers);
    }

    /// Writes the connection's last answer, which has no body, behind the answers before it: a
    /// refusal of a head ([`Conn::refuse`]) or the quiet bound's 503 ([`Conn::unavailable`]). One
    /// call out of line for both, so neither adds a place where the `Date` is brought up to date
    /// or a head is written to those every other answer goes through.
    #[cold]
    #[inline(never)]
    fn write_last(&mut self, status: StatusCode, http11: bool, headers: &mut HeaderMap) {
        head::tick();
        self.lend();
        head::refuse(&mut self.out, status, http11, headers);
    }

    /// Gives the app what came with the head at once. A complete fixed-length body needs no feed;
    /// a switch or a client that expects to be told to send stays on the normal reader. A read
    /// that waits for the client is marked for the deadline ([`crate::extract::Arriving`]).
    ///
    /// Apart from the path of a request that has no body, which is made where it was before
    /// bodies were read ([`serve_with_readiness`]).
    #[cold]
    #[inline(never)]
    fn request(&mut self, parts: http::request::Parts, said: head::Said, head: usize) -> http::Request<Body> {
        #[cfg(test)]
        BODIES.set(BODIES.get() + 1);
        let (decoder, within) = match said.framing {
            head::Framing::Length(length) => {
                if !said.expects && !said.switches && length <= self.inbox.len() as u64 {
                    return http::Request::from_parts(parts, Body::received(self.inbox.take(length as usize)));
                }
                (body::Decoder::length(length), (head as u64).saturating_add(length) <= READ as u64)
            }
            head::Framing::Chunked => (body::Decoder::chunked(self.limit), false),
            head::Framing::None => unreachable!("head frames a body"),
        };
        #[cfg(test)]
        FEEDS.set(FEEDS.get() + 1);
        let feed = Feed::new(decoder, said.expects && parts.version == Version::HTTP_11, within);
        let (coming, expects) = feed.coming();
        self.feed = Some(feed);
        self.given = 0;
        if !expects {
            self.feed(None); // No IO when reading only buffered bytes.
        }
        http::Request::from_parts(parts, Body::new(crate::extract::Arriving(coming)))
    }

    /// One read for a body. Apart from the read for a head, and never inlined: a head's read is
    /// then [`Inbox::poll_fill`]'s one other caller, compiled into it as it was when it was the
    /// only one, so a request without a body does not pay a call for it.
    #[inline(never)]
    fn fill(inbox: &mut Inbox, io: &mut I, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        inbox.poll_fill(io, cx, usize::MAX)
    }

    /// Gives the app the next piece of its request's body, or the body's end: from what has been
    /// read, and where that holds no more of the body, from the IO, a read at a time (`cx`;
    /// without one nothing is read). A body that is not framed as its head said, and one whose
    /// client closed its side before its end, fails there: the app's read of it does, and the
    /// connection ends with this request's answer, since where the next request begins is not
    /// known. A transport error also fails the read before this connection ends. [`Fed::Again`]
    /// when the one that waited is this task, [`Fed::Filled`] when that piece is the
    /// [`PIECES`]th of this poll, or gathered chunks, and more than the body's end may follow.
    /// Past that, nothing is read or given ([`Fed::Spent`]) unless all that can come next is the
    /// body's end.
    fn feed(&mut self, mut cx: Option<&mut Context<'_>>) -> Fed {
        loop {
            let Some(feed) = &self.feed else { return Fed::Nothing };
            let (again, over, filled) = {
                let mut reading = feed.reading();
                if self.given >= PIECES && !reading.decoder.ends_next(self.inbox.data()) {
                    return Fed::Spent;
                }
                // The piece handed over with the request (no `cx`) is of one chunk, as the one
                // hyper reads ahead that it stands for; a piece the app asks for gathers.
                let mut gathered = 0;
                let step = if cx.is_some() {
                    reading.decoder.gather(&mut self.inbox, &mut gathered)
                } else {
                    reading.decoder.step(&mut self.inbox)
                };
                match step {
                    Step::Piece(piece) => {
                        // A piece of gathered chunks is a poll's worth of them: it fills the count.
                        if gathered == 0 {
                            self.given += 1;
                        } else {
                            self.given += PIECES;
                            reading.gathered = reading.gathered.saturating_add(gathered);
                        }
                        let whole = reading.decoder.given();
                        reading.cut = reading.decoder.partway() && self.inbox.filled;
                        let filled = self.given >= PIECES && !reading.decoder.ends_next(self.inbox.data());
                        (feed.give(piece, whole, cx.as_deref_mut()), whole, filled)
                    }
                    Step::End(trailers) => (feed.end(trailers, cx.as_deref_mut()), true, false),
                    Step::Wrong => {
                        self.ends = true;
                        (feed.fail(Broken::Reading, cx.as_deref_mut()), true, false)
                    }
                    Step::More => {
                        let Some(cx) = cx.as_deref_mut() else { return Fed::Nothing };
                        // Nothing is unread here: all that was read was the body's, and is taken.
                        match Self::fill(&mut self.inbox, &mut self.io, cx) {
                            Poll::Pending => return Fed::Nothing,
                            Poll::Ready(Ok(count)) if count > 0 => continue,
                            Poll::Ready(Ok(_)) => {
                                self.eof = true;
                                self.ends = true;
                                (feed.fail(Broken::Reading, Some(cx)), true, false)
                            }
                            Poll::Ready(Err(error)) => {
                                // As `end_read`, field by field while the feed is held. A header
                                // timeout is not a hard read error. Admission has already stopped
                                // the head clock before this body is given to the service.
                                if crate::watch::header_timed_out(&error) {
                                    self.eof = true;
                                } else {
                                    self.read_failed = true;
                                }
                                self.ends = true;
                                (feed.fail(Broken::Reading, Some(cx)), true, false)
                            }
                        }
                    }
                }
            };
            if over {
                self.feed = None;
            }
            return if again && filled && !over {
                Fed::Filled
            } else if again {
                Fed::Again
            } else if over {
                Fed::Released
            } else {
                Fed::Nothing
            };
        }
    }

    /// Does for the request's body what the app has asked of it since this was last called, and
    /// has the task woken when it asks again from another ([`Fed`]).
    ///
    /// **The app asked for a piece and has none**: one is read ([`Conn::feed`]). A client that
    /// waits to be told to send the body is told first, once, and only if no byte of the answer
    /// has been written (`tells`), as hyper tells it.
    ///
    /// **The app dropped the body unfinished**: hyper's rule ([`Conn::pass`]).
    ///
    /// Anything else (the app has a piece it has not taken, or has not asked) reads nothing.
    fn poll_feed(&mut self, cx: &mut Context<'_>, tells: bool) -> Fed {
        let Some(feed) = &self.feed else { return Fed::Nothing };
        match feed.looks(cx) {
            Asks::Ready | Asks::Empty { wanted: false } => Fed::Nothing,
            Asks::Empty { wanted: true } => {
                if std::mem::take(&mut feed.reading().expects) && tells {
                    self.lend();
                    self.out.extend_from_slice(GO_ON);
                    if let Some(SwitchRequest::Offered(offer)) = &mut self.switch {
                        offer.expects = false;
                    }
                }
                self.feed(Some(cx))
            }
            Asks::Dropped { ready, took } => {
                // What hyper has taken of the body by now that this connection has not: it reads
                // a piece ahead of the app when it runs, unless the client waits to be told, and
                // one more when it finds the body dropped. Here nothing was read ahead, so both
                // are read now, but for a piece the app was given and did not take (which was
                // read ahead) and one it took since this task last ran (behind which hyper has
                // not run, and so has read nothing).
                match self.pass(cx, ready, took) {
                    Ok(true) => Fed::EndedAhead,
                    Ok(false) => Fed::Released,
                    Err(_) => Fed::Disconnected,
                }
            }
        }
    }

    /// Check for the end of a dropped body without waiting. Keep the connection only if the
    /// body ends within the piece budget and [`PASSED`] bytes. A read or decoder step can
    /// go past that threshold. A transport read error is returned as it comes. Where the body
    /// does not end within those bounds, it marks the connection to end with this request's
    /// answer (`ends`), and that answer, if its head is not written yet, to give up keep-alive
    /// (`unkept`) except as the paragraphs below say. The remaining bytes are no longer parsed.
    /// Any later reads on Corten's connection go through a separate discard path.
    ///
    /// A piece is what had arrived of the body, to the body's end or its chunk's; the line that
    /// ends a chunked body, with its trailers, is a piece of its own. Where a read of this
    /// connection's filled what it was offered and ended inside a chunk, or inside a body of a
    /// known length, so that more of it may wait unread (`cut`), what the next read brings of the
    /// chunk (or the body) is the same piece, as hyper's longer reads could have had it in one;
    /// the piece goes on while reads are cut, and one that is not ends it. hyper's pieces end
    /// where its own reads do too, which this does not follow: the bound in bytes is in their
    /// place. Each chunk the app was given behind the first of a piece that gathered
    /// ([`body::Reading::gathered`]) is one hyper would have given it as a piece of its own: an
    /// app that takes a set number of pieces has been given that many fewer on hyper's, which
    /// has read that many fewer past them. So they are taken from the pieces read here, and
    /// where none is left the connection ends with the answer; nor is any piece read here then
    /// the one hyper read ahead, so a body found wrong in it is answered, as hyper answers it.
    /// For an app that reads to a set number of pieces or of bytes, this never keeps a
    /// connection hyper's closes. An app that reads
    /// to a set number of bytes, given the same bytes in fewer pieces, can have its connection
    /// closed where hyper's keeps it: counting a gathered piece once instead keeps connections
    /// hyper's closes, and reads and answers requests behind them that hyper's never does.
    ///
    /// A body found wrong, or cut short by its client's end, in the piece hyper would have read
    /// ahead of the app (the first of two) ends the connection without a word in the answer:
    /// hyper stops reading there and notes nothing.
    ///
    /// `true` when the body ended in that piece: hyper knew the body's end before the app
    /// dropped the body ([`Fed::EndedAhead`]). That piece is the one the app was given and did
    /// not take, or took since this task last ran, or, where nothing was read ahead, the first
    /// read here; and where a read of this connection's cut it, what followed too, read here,
    /// if the request, head and body, is no longer than hyper's first read
    /// ([`body::Reading::within`]). So a request that came whole in one write with what was
    /// sent before it, within hyper's first read, has its body end ahead wherever this
    /// connection's shorter reads (its first, or one held to the app's limit for a head) ended.
    #[cold]
    #[inline(never)]
    fn pass(&mut self, cx: &mut Context<'_>, ready: bool, took: bool) -> io::Result<bool> {
        let Some(feed) = self.feed.take() else { return Ok(false) };
        let mut reading = feed.reading();
        // Each chunk the app was given behind the first of a piece is one hyper would have given
        // it as a piece of its own and read past by now (the doc above).
        let mut pieces = (if ready || took || reading.expects { 1_u32 } else { 2 }).saturating_sub(reading.gathered);
        let (ahead, within) = (pieces == 2, reading.within);
        let (mut rest, mut passed, mut quiet) = (reading.cut, 0, false);
        #[cfg(test)]
        PASSES.set((PASSES.get().0 + 1, PASSES.get().1 + usize::from(rest)));
        if pieces == 0 {
            drop(reading);
            self.ends = true;
            self.unkept = true;
            return Ok(false);
        }
        let ended = loop {
            let had = self.inbox.len();
            let step = reading.decoder.step(&mut self.inbox);
            passed += had - self.inbox.len();
            match step {
                Step::Piece(_) if reading.decoder.given() => break true,
                Step::Piece(_) => {
                    if !rest {
                        pieces -= 1;
                    }
                    rest = reading.decoder.partway() && self.inbox.filled;
                    #[cfg(test)]
                    PASSES.set((PASSES.get().0, PASSES.get().1 + usize::from(rest)));
                    if (pieces == 0 && !rest) || passed > PASSED {
                        break false;
                    }
                }
                Step::End(_) => break true,
                Step::Wrong => {
                    quiet = ahead && pieces == 2;
                    break false;
                }
                Step::More if passed >= PASSED => break false,
                Step::More => match Self::fill(&mut self.inbox, &mut self.io, cx) {
                    Poll::Ready(Ok(count)) if count > 0 => {}
                    Poll::Ready(Err(error)) if !crate::watch::header_timed_out(&error) => return Err(self.fail_read(error)),
                    // A clean end, or the header timeout's, which ends the read as one does.
                    Poll::Ready(_) => {
                        self.eof = true;
                        quiet = ahead && pieces == 2;
                        break false;
                    }
                    Poll::Pending => break false,
                },
            }
        };
        drop(reading);
        if !ended || passed > PASSED {
            self.ends = true;
            self.unkept = !quiet;
            return Ok(false);
        }
        // Nothing was taken past the piece hyper read ahead: none of it was given (two pieces
        // to read), or the end is in what followed a piece this connection's read cut, the
        // given one's or the first read here (`rest`), of a request hyper's first read holds.
        Ok(pieces == 2 || (pieces == 1 && rest && within))
    }

    /// For an answer with nothing behind its head, keep the same look after a dropped request
    /// body as for a streaming answer. A reset ends it; a clean end leaves it queued.
    async fn finish_empty(&mut self) -> io::Result<()> {
        poll_fn(|cx| {
            let fed = self.poll_feed(cx, false);
            match fed {
                Fed::Disconnected => return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into())),
                // The receiver is polled by itself; one that has had its pieces, after other tasks.
                Fed::Again | Fed::Filled | Fed::Spent => cx.waker().wake_by_ref(),
                _ => {}
            }
            Poll::Ready(if fed == Fed::EndedAhead || self.ends { self.poll_left(cx) } else { Ok(()) })
        })
        .await
    }

    /// Behind an answer whose request's body is unfinished: the answer goes out, and the body is
    /// read for whoever holds it (a task that outlived the handler), as it asks, to the body's
    /// end. Only then is the next request read: until then what the client sends is this
    /// request's. `Err` when the answer cannot be sent, and when a read of the body failed: its
    /// reader is given the error, and the connection ends.
    fn poll_behind(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.poll_feed(cx, false) {
            Fed::Disconnected => return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into())),
            // The receiver is polled by itself; one that has had its pieces, after other tasks.
            Fed::Again | Fed::Filled | Fed::Spent => cx.waker().wake_by_ref(),
            _ => {}
        }
        if self.feed.is_none() {
            return Poll::Ready(if self.read_failed { Err(io::ErrorKind::ConnectionAborted.into()) } else { Ok(()) });
        }
        if let Poll::Ready(Err(error)) = self.poll_send(cx) {
            return Poll::Ready(Err(error));
        }
        Poll::Pending
    }

    /// The task returns to its runtime where `pending` (or has, behind `yield_now`): it waited,
    /// and the request's next pieces count for the next poll ([`PIECES`]). A request begins its
    /// count when it is made ([`Conn::request`]), so the wait for a head is not noted here.
    #[inline(always)]
    fn waits(&mut self, pending: bool) {
        if pending {
            self.waited = true;
            self.given = 0;
        }
    }

    /// While an answer's body waits, check for a read error before writing more, as hyper
    /// reads before it writes. If [`Conn::poll_body`] already looked on this poll (`waited`),
    /// do not look twice. Flush the answer so far and bound any quiet wait.
    fn poll_meanwhile(&mut self, cx: &mut Context<'_>, body: &Body, coding: &Coding) -> io::Result<bool> {
        if !self.waited {
            self.poll_left(cx)?;
        }
        // Everything written so far goes out: the answers before this one, the pieces of a
        // stream.
        let flushed = self.flush_while_waiting(cx)?;
        self.bound_body_wait(cx, flushed, body, coding)?;
        Ok(flushed)
    }

    fn bound_body_wait(&mut self, cx: &mut Context<'_>, flushed: bool, body: &Body, coding: &Coding) -> io::Result<()> {
        // A marked producer is pending here, not just its writer. Keep it alive until all
        // produced bytes have flushed, and do not arm a quiet timer just to cut it now.
        if flushed && self.eof && self.gone > self.begun && !matches!(coding, Coding::Length(_)) && body.is_ends_with_client() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        self.bound_wait(cx, flushed)
    }

    fn send_while_waiting(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        let flushed = self.flush_while_waiting(cx)?;
        self.bound_wait(cx, flushed)
    }

    fn flush_while_waiting(&mut self, cx: &mut Context<'_>) -> io::Result<bool> {
        match self.poll_send(cx) {
            Poll::Ready(result) => result.map(|()| true),
            Poll::Pending => Ok(false),
        }
    }

    fn bound_wait(&mut self, cx: &mut Context<'_>, flushed: bool) -> io::Result<()> {
        if self.read_failed {
            // Do not park after a failed read.
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        if self.eof || self.discard_left == 0 {
            self.poll_quiet(cx, flushed)?;
        }
        Ok(())
    }

    /// A read of the request's body failed in this poll. The answer's body may be its reader, on
    /// this task under a waker of its own (a `FuturesUnordered` it reads through) as well as under
    /// the task's, so which waker waited does not tell: unless the body has ended (`ended`: its
    /// end is held to be written), it is asked once more, and so sees the error, and nothing it
    /// gives is written. A body that is not the reader is asked once for nothing.
    #[cold]
    fn read_failed_under(cx: &mut Context<'_>, body: &mut Answered, ended: bool) -> io::Error {
        if !ended {
            let _ = Self::poll_piece(cx, body);
        }
        io::ErrorKind::ConnectionAborted.into()
    }

    /// Sends everything written so far, looking for a read failure while delivery waits.
    /// Once it has waited, look before trying again, as hyper reads before it writes when
    /// the task wakes. `looked`: the caller has already looked in this poll. A look that finds a
    /// read error ends the delivery; where what is written is `whole` answers, they are offered
    /// once ([`Conn::offer`]). An answer still being written is taken back by its caller first.
    fn poll_deliver(&mut self, cx: &mut Context<'_>, looked: bool, whole: bool) -> Poll<io::Result<()>> {
        let waited = self.stalled;
        if waited && !looked {
            if let Err(error) = self.poll_left(cx) {
                return Poll::Ready(Err(if whole { self.offer(cx, error) } else { error }));
            }
        }
        let sent = self.poll_send(cx);
        if sent.is_pending() && !waited && !looked {
            if let Err(error) = self.poll_left(cx) {
                return Poll::Ready(Err(if whole { self.offer(cx, error) } else { error }));
            }
        }
        sent
    }

    /// [`Conn::poll_deliver`] to its end: `false` on a transport failure.
    async fn deliver(&mut self) -> bool {
        poll_fn(|cx| {
            let sent = self.poll_deliver(cx, false, true);
            self.waits(sent.is_pending());
            sent
        })
        .await
        .is_ok()
    }

    /// Look for a read failure each time before polling the handler. A clean end keeps the
    /// handler and the answers before it. A handler still waiting after EOF or the discard cap
    /// is held to the quiet bound once those earlier answers are flushed. A failure ends the
    /// handler before it is polled; the answers before it go out if they can without waiting
    /// ([`serve_with_readiness`]).
    ///
    /// A handler that waits for its request's body is given the next piece of it and polled
    /// again ([`Conn::poll_feed`]), until it has been given [`PIECES`] in this poll (the one handed
    /// over with the request among them); other tasks run before it is polled with the last. Where
    /// that read fails, the handler is polled once more to see the error, and whatever it
    /// answers is dropped unwritten.
    fn poll_answer<'p, F>(
        &mut self,
        cx: &mut Context<'_>,
        mut answering: Pin<&mut Option<F>>,
        mut asked: Asked,
        closing: &AtomicBool,
        turn: &mut u32,
        policy: impl FnOnce(crate::security::PolicyIndex) -> &'p crate::security::DeferredPolicy,
    ) -> Poll<io::Result<Written>>
    where
        F: Future<Output = Result<http::Response<Answered>, Infallible>>,
    {
        // Whether the connection owes no look that leaves the task's waker with the socket before it
        // waits ([`Conn::look_left`]).
        let mut settled = self.look_left(cx)?;
        let mut running = answering.as_mut().as_pin_mut().expect("the handler is still running");
        // Its body's read failed in this poll, and it is polled once more to see the error. That
        // read ended the body, so the loop ends at the next look at the body, and only then is
        // this looked at, not on each turn.
        let mut failed = false;
        loop {
            // One place polls the handler, so its future's poll is inlined here, and its answer is
            // taken where it was made.
            if let Poll::Ready(Ok(mut answer)) = running.as_mut().poll(cx) {
                if failed {
                    // It has been given its body's failed read: what it answers is not written.
                    return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into()));
                }
                if self.switch.is_some() || answer.status() == StatusCode::SWITCHING_PROTOCOLS && asked.http11 {
                    self.final_switch(cx, &mut answer, &mut asked)?;
                    if matches!(&self.switch, Some(SwitchRequest::Offered(offer)) if offer.tunnel) {
                        answering.set(None);
                        return Poll::Ready(Ok(self.write_head::<true>(answer, asked, closing, turn, policy)));
                    }
                } else if answer.status() == StatusCode::SWITCHING_PROTOCOLS {
                    // HTTP/1.0 has no switch: the encoder replaces this `101` with an empty `500`
                    // that ends the connection. As a refused switch does on HTTP/1.1, the request's
                    // body is given up with it, so closing does not wait for the rest of an upload
                    // a task still holds, and that task's read fails.
                    self.feed = None;
                    self.ends = true;
                    if let Some(access) = answer.extensions_mut().remove::<crate::access::Deferred>() {
                        access.write(head::final_status(answer.status(), asked.http11));
                    }
                }
                answering.set(None);
                return Poll::Ready(Ok(self.write_head::<false>(answer, asked, closing, turn, policy)));
            }
            match self.poll_feed(cx, true) {
                Fed::Again => {
                    // At the body's end look before polling the handler again; where a failed
                    // read ended it, the handler is polled once more to see the error, whatever
                    // the turn.
                    if self.feed.is_none() {
                        if self.read_failed {
                            failed = true;
                            continue;
                        }
                        self.poll_left(cx)?;
                        settled = true;
                    }
                }
                Fed::Released | Fed::EndedAhead => {
                    // A failed read woke a reader under another waker, which may be the
                    // handler's own (it reads through a `FuturesUnordered`): it is polled once
                    // more, as above.
                    if self.read_failed {
                        failed = true;
                        continue;
                    }
                    // A dropped body no longer owns the reader, even if its framing ended
                    // normally and there is no app reader to wake.
                    self.poll_left(cx)?;
                    settled = true;
                    break;
                }
                Fed::Filled | Fed::Spent => {
                    cx.waker().wake_by_ref();
                    break;
                }
                Fed::Nothing => break,
                Fed::Disconnected => return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into())),
            }
        }
        if failed {
            return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into()));
        }
        // The handler waits: a look that leaves the waker, where one is owed, so that the client's
        // end or reset while it waits wakes the connection ([`Conn::look_left`]).
        if !settled {
            self.poll_left(cx)?;
        }
        // While the handler waits, everything written so far goes out: the answers before this
        // one.
        if self.eof && !self.probed {
            self.probe(asked.http11);
        }
        if let Err(error) = self.send_while_waiting(cx) {
            return Poll::Ready(Err(self.gave_up(error, asked)));
        }
        Poll::Pending
    }

    /// A handler waits behind a known EOF, and none of its answer has been written. A client that
    /// closed only its sending side may still read the answer (RFC 9112, section 9.6); one that
    /// closed the connection, as a browser does when it aborts a fetch and a proxy does when its
    /// own client leaves, is gone, and the same FIN is all either sends. On a plain TCP socket
    /// on Linux, write one `100 Continue` ahead of the answer, an interim answer every HTTP/1.1
    /// client must accept (RFC 9110, section 15.2). A peer that has closed its socket answers
    /// that byte with a reset (RFC 1122, section 4.2.2.13), which ends the connection as any
    /// reset does and drops the handler ([`Conn::poll_quiet`] looks); a client still reading
    /// gets the answer behind it. Not for an HTTP/1.0 request, which may not be sent a `1xx`,
    /// nor while the connection still holds the request's body for the app (`feed`: a body that
    /// did not come whole with its head and has not been read to its end or given up), a switch
    /// or tunnel, other transports (TLS takes a TCP FIN without `close_notify` for a read error
    /// already), or a runtime with no clock to time the looks. Every answer before this one is
    /// whole by now, and [`serve`] sends a piece too large to copy before it reads the next head,
    /// so none is still going out here (asserted in debug builds). Were one still going out, the
    /// probe written to `out` would be sent ahead of it, inside an earlier answer; the look at
    /// `large` prevents that. Called while not yet probed: written once a connection.
    #[cold]
    #[inline(never)]
    fn probe(&mut self, http11: bool) {
        debug_assert!(self.large.is_none(), "a large piece goes out before the next head is read");
        if !cfg!(target_os = "linux")
            || !http11
            || self.feed.is_some()
            || self.switch.is_some()
            || self.large.is_some()
            || self.quiet.bound().is_none()
        {
            return;
        }
        if !(&self.io as &dyn std::any::Any).is::<crate::watch::Watched<tokio::net::TcpStream>>() {
            return;
        }
        self.probed = true;
        self.lend();
        self.out.extend_from_slice(GO_ON);
    }

    /// The handler is given up while it waits. Where the quiet bound did it, the 503 goes in the
    /// place of its answer, behind the answers before it ([`Conn::unavailable`]).
    #[cold]
    fn gave_up(&mut self, error: io::Error, asked: Asked) -> io::Error {
        if self.quiet_ran_out() {
            self.unavailable(asked);
        }
        error
    }

    /// Write the completed answer where it was polled. Only its body and framing travel back
    /// to the loop; no whole response moves through the switch check's return path.
    fn write_head<'p, const TUNNEL: bool>(
        &mut self,
        answer: http::Response<Answered>,
        mut asked: Asked,
        closing: &AtomicBool,
        turn: &mut u32,
        resolve: impl FnOnce(crate::security::PolicyIndex) -> &'p crate::security::DeferredPolicy,
    ) -> Written {
        // A latched EOF ends HTTP/1.0 persistence only after the last buffered request.
        if (closing.load(Relaxed) || self.unkept || !asked.http11 && self.eof && self.nothing_unread()) && self.switch.is_none() {
            asked.keep_alive = false;
        }
        let (mut parts, body) = answer.into_parts();
        let shape = if TUNNEL { crate::body::Framing::Ordinary(head::Known::Nothing, None) } else { body.body.framing() };
        if self.waited {
            head::tick();
            self.waited = false;
            *turn = 0;
        }
        self.lend();
        self.begun = self.mark();
        // final_switch removed both framing fields from a tunnel. Use the same head-only
        // encoding as HEAD so the encoder does not synthesize Content-Length: 0; unlike
        // HEAD this is the last HTTP answer. Keep one copy of the ordinary header writer.
        let framing = Asked { head: TUNNEL || asked.head, ..asked };
        #[cfg(any(debug_assertions, test))]
        let deferred = match shape {
            crate::body::Framing::Ordinary(_, index) => index,
            _ => None,
        };
        #[cfg(any(debug_assertions, test))]
        assert_eq!(
            deferred,
            parts.extensions.get::<crate::security::PolicyOwed>().map(|owed| owed.0),
            "the answer lost its deferred security policy"
        );
        let written = match shape {
            crate::body::Framing::Ordinary(known, index) => {
                let policy = index.map(resolve);
                head::write(&mut self.out, parts.status, parts.version, &mut parts.headers, known, framing, policy)
            }
            crate::body::Framing::Planned(read) => {
                let written = read.write(head::Output { out: &mut self.out, parts: &mut parts, asked: framing });
                self.planned_content(read.content(), written)
            }
            crate::body::Framing::RelayedHead => {
                head::Output { out: &mut self.out, parts: &mut parts, asked: framing }.relayed_head()
            }
        }
        .map(|(coding, last)| (coding, TUNNEL || last));
        if written.is_ok() {
            #[cfg(test)]
            if deferred.is_some() {
                DEFERRED.set(DEFERRED.get() + 1);
            }
            // The next request's headers are built in this map: none of this answer's may remain.
            debug_assert!(parts.headers.is_empty());
            self.cached = Some(parts.headers);
        }
        (body, written.ok())
    }

    /// At the final response, after middleware. A transition is possible only at a proved
    /// request boundary; the end of a dropped body that is not yet known can be proved only by
    /// the reuse check ([`Conn::pass`]).
    #[cold]
    fn final_switch(&mut self, cx: &mut Context<'_>, answer: &mut http::Response<Answered>, asked: &mut Asked) -> io::Result<()> {
        let status = answer.status();
        let switching = status == StatusCode::SWITCHING_PROTOCOLS;
        let connect = self.switch.as_ref().is_some_and(SwitchRequest::connect);
        if !(switching || connect && status.is_success()) {
            self.switch = None;
            if connect {
                // RFC 9931 section 8: optimistic tunnel bytes after a refusal are not HTTP.
                // The encoder signals close for HTTP/1.1. Never advertise the app's keep-alive.
                answer.headers_mut().remove(header::CONNECTION);
                self.feed = None;
                self.ends = true;
                self.unkept = true;
            }
            return Ok(());
        }
        let access = answer.extensions_mut().remove::<crate::access::Deferred>();
        let refuse = |answer: &mut _, status, warning| {
            crate::upgrade::refuse_switch(answer, status);
            warning
        };
        // Only the admitted authority-form endpoint can open a tunnel, and only with 2xx.
        let tunnel = status.is_success()
            && matches!(&self.switch, Some(SwitchRequest::Offered(offer))
                if offer.tunnel && offer.selects_tunnel(answer.body().tunnel_commit()));
        answer.body_mut().discard();
        let warning = if connect && !tunnel {
            refuse(answer, StatusCode::NOT_IMPLEMENTED, Some("CONNECT has no admitted tunnel on this connection"))
        } else {
            let headers = answer.headers_mut();
            headers.remove(header::CONTENT_LENGTH);
            headers.remove(header::TRANSFER_ENCODING);
            const INVALID: Option<&str> = Some("a 101 did not carry a valid switch for its current request");
            match &self.switch {
                Some(SwitchRequest::Offered(offer)) if !offer.tunnel && !offer.selects(answer) => {
                    refuse(answer, StatusCode::INTERNAL_SERVER_ERROR, INVALID)
                }
                Some(SwitchRequest::Offered(offer)) if offer.expects => refuse(answer, StatusCode::BAD_REQUEST, None),
                Some(SwitchRequest::Offered(_)) => {
                    if let Some(feed) = &self.feed {
                        if let Asks::Dropped { ready, took } = feed.looks(cx) {
                            self.pass(cx, ready, took)?;
                        }
                    }
                    if self.feed.is_none() && !self.ends {
                        // Only a committed switch keeps its offer past the final response. It ends
                        // HTTP without closing the transport, so do not add a `close` option.
                        asked.keep_alive = true;
                        if let Some(access) = access {
                            access.write(answer.status());
                        }
                        return Ok(());
                    }
                    refuse(answer, StatusCode::BAD_REQUEST, None)
                }
                // The request offered no switch, so no 101 answers it: neither one that carries
                // another request's switch nor one written without Corten's helper.
                _ => refuse(answer, StatusCode::INTERNAL_SERVER_ERROR, INVALID),
            }
        };
        self.switch = None;
        self.feed = None;
        self.ends = true;
        self.unkept = true;
        if let Some(access) = access {
            access.write(answer.status());
        } else if let Some(warning) = warning {
            tracing::warn!(target: "corten::h1", app_status = status.as_u16(), wire_status = answer.status().as_u16(), "{warning}");
        }
        Ok(())
    }

    /// A planned answer's bytes behind its head, where [`Conn::poll_body`] would copy them as its
    /// one piece without a wait or a write before them: the head says their length, nothing is
    /// left of the request's body to read, and the buffer has room for them as [`Conn::put`]
    /// copies. The answer is then written whole (`Coding::Length(0)`), and its body is not asked
    /// for a frame: its bytes are read where they are, not made `Bytes` (`body::Content`). Any
    /// other is written by [`Conn::poll_body`] as before.
    #[inline(always)]
    fn planned_content(&mut self, content: &[u8], written: head::Written) -> head::Written {
        match written {
            Ok((Coding::Length(length), last))
                if length != 0
                    && length == content.len() as u64
                    && self.feed.is_none()
                    && self.large.is_none()
                    && self.out.len() - self.sent < FLUSH_AT
                    && content.len() <= self.copied() =>
            {
                #[cfg(test)]
                PLANNED_COPIES.set(PLANNED_COPIES.get() + 1);
                self.out.copy_piece(content, b"");
                Ok((Coding::Length(0), last))
            }
            written => written,
        }
    }

    /// The largest piece [`Conn::put`] copies into the buffer of answers.
    #[inline(always)]
    fn copied(&self) -> usize {
        if self.vectored {
            COPIED
        } else {
            FLUSH_AT
        }
    }

    /// A piece of an answer's body, with what follows it on the wire.
    fn put(&mut self, piece: Bytes, after: &'static [u8]) {
        let copied = self.copied();
        if piece.len() <= copied {
            self.out.copy_piece(&piece, after);
        } else {
            debug_assert!(self.large.is_none(), "a large piece goes out before the next is written");
            self.large = Some(piece);
            self.after = after;
        }
    }

    /// The end of an answer's body: whether the connection can go on to another request.
    fn end(&mut self, coding: Coding) -> io::Result<bool> {
        match coding {
            Coding::Length(0) => Ok(true),
            Coding::Length(_) => Err(io::Error::other("an answer's body ended before its Content-Length")),
            Coding::Chunked => {
                self.out.extend_from_slice(b"0\r\n\r\n");
                Ok(true)
            }
            Coding::Close => Ok(false),
        }
    }

    /// What an answer's body gives next: a piece, or `None` at its end (and at its trailers, which
    /// are not sent: the body ends there). `Err` when the body fails, and when it panics: the
    /// panic has been reported where it happened, and it ends this answer as a failure does, not
    /// the task, which has the answers before this one to send ([`serve_with_readiness`]).
    fn poll_piece(cx: &mut Context<'_>, body: &mut Answered) -> Poll<io::Result<Option<Bytes>>> {
        use http_body::Body;
        let polled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Pin::new(&mut *body).poll_frame(cx)));
        Poll::Ready(match polled {
            Ok(Poll::Pending) => return Poll::Pending,
            Ok(Poll::Ready(None)) => Ok(None),
            Ok(Poll::Ready(Some(Ok(frame)))) => Ok(frame.into_data().ok()),
            Ok(Poll::Ready(Some(Err(_)))) => Err(io::Error::other("an answer's body failed")),
            Err(_) => Err(io::Error::other("an answer's body panicked")),
        })
    }

    /// What the connection does where an answer's body waits ([`Conn::poll_meanwhile`]), and for
    /// one that waits for its request's body (an echo, a stream made from what the client
    /// sends): it is given the next piece of that and asked again ([`Conn::poll_feed`]), until
    /// the request has been given [`PIECES`] in this poll of the task, counted with what its
    /// handler took and the piece handed over with it; other tasks run before it is asked with
    /// the last. What is written of the answer goes out first, each time, as with hyper, which
    /// flushes before it reads on. So an answer whose body fails with its request's has begun
    /// by then, and is cut short.
    ///
    /// At the request body's end, look for a read error before polling the response body again.
    /// This is where hyper looks after reading the last piece; for Corten only a read error
    /// cancels the rest of the response. An awaited upload read sees its error first. A clean
    /// end or the discard cap can arm a quiet timeout if the body still has nothing to send.
    ///
    /// `late`: the request's body was found to have ended in this poll of the task, as its
    /// handler dropped it with its answer. hyper reads that end only once it has written and
    /// flushed what the answer gave in the turn it was made, and looks for the client's end
    /// then; keep that ordering even though a clean EOF no longer cuts off the answer here.
    /// A transport error still ends it.
    ///
    /// Apart from [`Conn::poll_body`], which a body that does not wait never leaves.
    #[inline(never)]
    fn poll_waiting(
        &mut self,
        cx: &mut Context<'_>,
        body: &mut Answered,
        late: bool,
        coding: &Coding,
    ) -> Poll<io::Result<Option<Bytes>>> {
        if late {
            if let Poll::Ready(Err(error)) = self.poll_send(cx) {
                return Poll::Ready(Err(error));
            }
        }
        loop {
            let flushed = self.poll_meanwhile(cx, &body.body, coding)?;
            if self.feed.is_none() {
                return Poll::Pending;
            }
            let fed = self.poll_feed(cx, false);
            if fed == Fed::Disconnected {
                return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into()));
            }
            if self.read_failed {
                return Poll::Ready(Err(Self::read_failed_under(cx, body, false)));
            }
            if self.feed.is_none() {
                self.poll_left(cx)?;
                if fed != Fed::Again {
                    self.bound_body_wait(cx, flushed, &body.body, coding)?;
                }
            }
            if fed != Fed::Again {
                if matches!(fed, Fed::Filled | Fed::Spent) {
                    cx.waker().wake_by_ref();
                }
                return Poll::Pending;
            }
            if let Poll::Ready(next) = Self::poll_piece(cx, body)? {
                return Poll::Ready(Ok(next));
            }
        }
    }

    /// Writes an answer's body as it comes: whether the connection can go on to another request.
    /// `ahead`: what the body gave while the piece before it waited to go, kept by the caller
    /// from one poll to the next.
    ///
    /// Once the task has waited since writing the answer's head (`waited`), the read comes first
    /// on each poll, before asking the body for more or writing it. Keep hyper's order so that
    /// a reset wins over a piece that is already ready. A clean end keeps the answer going.
    /// A body polled in the turn its handler answered does not take another look here: its
    /// handler already looked in [`Conn::poll_answer`]. The ordinary path pays for the flag
    /// check (historically counted at 3 instructions a request, 10 for a 12 KB page) rather than
    /// polling the read side twice.
    // Always inlined, as `poll_head` is and for the same reason.
    #[inline(always)]
    fn poll_body(
        &mut self,
        cx: &mut Context<'_>,
        body: &mut Answered,
        coding: &mut Coding,
        ahead: &mut Option<Option<Bytes>>,
    ) -> Poll<io::Result<bool>> {
        use http_body::Body;
        // If the handler dropped the request body with its answer, read past it or give it up
        // before looking for a read failure. Where this finds the body's end in the piece
        // hyper reads ahead, look at once, as hyper has looked since it read that piece. Look
        // also if the upload was given up: its remaining bytes are no longer HTTP input and
        // cannot require withholding an end-of-input check.
        let unfinished = self.feed.is_some();
        let ended_ahead = if unfinished {
            match self.poll_feed(cx, false) {
                Fed::Disconnected => return Poll::Ready(Err(io::ErrorKind::ConnectionAborted.into())),
                // A body whose end is held to be written (`ahead`) is not asked past it.
                _ if self.read_failed => {
                    return Poll::Ready(Err(Self::read_failed_under(cx, body, matches!(ahead, Some(None)))));
                }
                // The request's count for this poll filled, or asked past.
                Fed::Filled | Fed::Spent => {
                    cx.waker().wake_by_ref();
                    false
                }
                fed => fed == Fed::EndedAhead,
            }
        } else {
            false
        };
        if self.waited || ended_ahead || unfinished && self.ends {
            self.poll_left(cx)?;
        }
        // The body ended here and not ahead: hyper reads that end behind what this turn writes
        // of the answer (`poll_waiting`).
        let late = unfinished && !ended_ahead && self.feed.is_none();
        loop {
            // A piece too large to copy, or enough to fill a write, goes out before anything is
            // written behind it: a client that reads slowly holds the stream back. The body is
            // asked first for what follows, once, and that is kept until what is written has
            // gone. So a body that fails there has failed before any of its answer had to go,
            // and the answer is not begun ([`serve_with_readiness`]), as with hyper, which asks a body for
            // more before it flushes; and one that waits there is sent as far as it has come.
            if self.large.is_some() || self.out.len() - self.sent >= FLUSH_AT {
                if ahead.is_none() {
                    match Self::poll_piece(cx, body)? {
                        Poll::Ready(next) => *ahead = Some(next),
                        Poll::Pending => match self.poll_waiting(cx, body, late, coding)? {
                            Poll::Ready(next) => *ahead = Some(next),
                            Poll::Pending => return Poll::Pending,
                        },
                    }
                }
                ready!(self.poll_deliver(cx, self.waited, false))?;
            }
            let next = match ahead.take() {
                Some(next) => next,
                None => match Self::poll_piece(cx, body)? {
                    Poll::Ready(next) => next,
                    Poll::Pending => match self.poll_waiting(cx, body, late, coding)? {
                        Poll::Ready(next) => next,
                        Poll::Pending => return Poll::Pending,
                    },
                },
            };
            let Some(piece) = next else { return Poll::Ready(self.end(*coding)) };
            let ends = body.is_end_stream();
            if piece.is_empty() {
                if ends {
                    return Poll::Ready(self.end(*coding));
                }
                continue;
            }
            if let Some(goes_on) = self.piece(piece, ends, coding) {
                return Poll::Ready(Ok(goes_on));
            }
        }
    }

    /// Writes a piece of an answer's body, which is not empty, as the answer's coding frames it;
    /// `ends`: it is the body's last. `Some` when the body is written to its end: whether the
    /// connection can go on to another request.
    #[inline(always)]
    fn piece(&mut self, mut piece: Bytes, ends: bool, coding: &mut Coding) -> Option<bool> {
        match coding {
            Coding::Length(left) => {
                let length = piece.len() as u64;
                if length >= *left {
                    // All that the head promised; a body that goes on is cut there.
                    piece.truncate(*left as usize);
                    *left = 0;
                    self.put(piece, b"");
                    return Some(true);
                }
                *left -= length;
                self.put(piece, b"");
                // Shorter than its head said: sent, and the connection closes.
                ends.then_some(false)
            }
            Coding::Chunked => {
                head::chunk_size(&mut self.out, piece.len());
                self.put(piece, if ends { b"\r\n0\r\n\r\n" } else { b"\r\n" });
                ends.then_some(true)
            }
            Coding::Close => {
                self.put(piece, b"");
                ends.then_some(false)
            }
        }
    }

    /// Where the next byte written to `out` will be in all that goes to the IO.
    fn mark(&self) -> u64 {
        self.gone + (self.out.len() - self.sent) as u64
    }

    /// Forgets the last answer written (from `begun` on), if none of it has gone to the IO:
    /// `false` if some has.
    fn unwrite(&mut self) -> bool {
        if self.gone > self.begun {
            return false;
        }
        self.out.truncate(self.sent + (self.begun - self.gone) as usize);
        self.large = None;
        self.after = b"";
        true
    }

    /// Flushes and shuts the write side (over TLS, sending its last record), each subject to
    /// the send timeout. Then try one read: wait to drain only where there is already evidence
    /// of unread input. Dropping a socket with unread bytes can reset even a complete answer
    /// (RFC 9112 section 9.6). After a failed read nothing waits ([`Conn::offer`]), and where
    /// the runtime has no clock there is no drain: nothing would bound it.
    ///
    /// The drain itself is the connection future's last wait ([`Drain`]); this returns its
    /// remaining byte allowance, if a drain is needed.
    async fn close(&mut self) -> DrainLeft {
        // After a failed read the send is the offer, in its first poll, and the close ends there.
        let sent = poll_fn(|cx| match self.read_failed {
            true => Poll::Ready(Err(self.offer(cx, io::ErrorKind::ConnectionAborted.into()))),
            false => self.poll_send(cx),
        });
        if sent.await.is_err()
            || poll_fn(|cx| Pin::new(&mut self.io).poll_shutdown(cx)).await.is_err()
            || self.eof
            || self.discard_left == 0
        {
            return DrainLeft::NONE;
        }
        let read = poll_fn(|cx| Poll::Ready(self.try_close_read(cx))).await;
        let initial = match read {
            Poll::Ready(Ok(count)) if count > 0 => count,
            Poll::Pending if !self.inbox.is_empty() => 0,
            _ => return DrainLeft::NONE,
        };
        self.start_drain(initial)
    }

    /// Prepares the final [`Drain`] and returns its remaining byte allowance, less the probe read.
    /// It does not start a timer. Where the runtime has no clock ([`has_clock`]), there is no
    /// drain, and the socket closes with unread input, which can reset the answer before it.
    /// Otherwise the connection releases its HTTP buffers, request-body feed and any quiet timer
    /// before the drain begins. An answer buffer with its original capacity goes back to the
    /// thread's spare, so another connection can borrow it while this one drains.
    #[cold]
    #[inline(never)]
    fn start_drain(&mut self, initial: usize) -> DrainLeft {
        let Some(bound) = self.quiet.bound() else { return DrainLeft::NONE };
        self.inbox = Inbox::new();
        // The list of lines goes back to the thread's spare, as the buffer of answers does below.
        self.indices = LinePlaces(Vec::new());
        self.cached = None;
        self.out = Out::default();
        self.large = None;
        self.feed = None;
        self.switch = None;
        self.quiet = Quiet::Idle(bound);
        DrainLeft(Some(self.discard_left as usize - initial))
    }

    /// A plain TCP socket is asked directly, with one non-blocking `recv` that registers no
    /// waker this path may never use: Tokio's `try_read` answers `WouldBlock` from its cached
    /// readiness without asking the kernel, which can hold bytes Tokio has not been told of yet
    /// (a request pipelined behind one that asked to close). Wrapped IO, including TLS, must look
    /// through its own reader, whose first `Pending` can come from the same cached readiness.
    /// A socket with nothing queued is `Pending` only where something is unread already: with
    /// nothing unread its error is returned as it is, as the close goes no further either way.
    fn try_close_read(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        let io = &mut self.io as &mut dyn std::any::Any;
        if let Some(tcp) = io.downcast_mut::<crate::watch::Watched<tokio::net::TcpStream>>() {
            return match socket2::SockRef::from(&tcp.io).recv(&mut [std::mem::MaybeUninit::uninit()]) {
                Err(error) if !self.inbox.is_empty() && error.kind() == io::ErrorKind::WouldBlock => Poll::Pending,
                read => Poll::Ready(read),
            };
        }
        self.poll_discard_up_to(cx, 1)
    }

    /// Answers the refusal after any earlier answers, then closes. A recognized HTTP/2
    /// preface omits the status, whether it was the head or was buffered behind a taken head.
    async fn refuse(&mut self, refusal: Refusal) -> DrainLeft {
        if let Some(status) = refusal.status() {
            self.write_last(status, self.http11, &mut HeaderMap::new());
        }
        self.close().await
    }
}

/// Reads at most `limit` bytes from `io` and drops them, the count read.
#[inline(never)]
fn discard_up_to<I: AsyncRead + Unpin>(io: &mut I, cx: &mut Context<'_>, limit: usize) -> Poll<io::Result<usize>> {
    let mut scratch = [std::mem::MaybeUninit::uninit(); 4096];
    let len = limit.min(scratch.len());
    let mut buf = ReadBuf::uninit(&mut scratch[..len]);
    ready!(Pin::new(io).poll_read(cx, &mut buf))?;
    Poll::Ready(Ok(buf.filled().len()))
}

/// A timer that fires `bound` from now, for the quiet bound, on a runtime that has a clock
/// ([`has_clock`]): `written` is the bytes written as it starts.
#[cold]
#[inline(never)]
fn timer(bound: Duration, written: u64) -> Pin<Box<Timed>> {
    Box::pin(Timed { bound, written, timer: tokio::time::sleep(bound), check: None })
}

/// After a probe ([`Conn::probe`]): whether the client has reset the connection, asked of the
/// kernel [`RESET_CHECK`] after the quiet wait began (which it does only once everything written,
/// the probe included, has flushed) and then at waits that double, up to `bound`, the quiet
/// bound. The reset, where one came.
#[cold]
#[inline(never)]
fn poll_reset<I: 'static>(
    check: &mut Option<(Pin<Box<tokio::time::Sleep>>, Duration)>,
    bound: Duration,
    io: &I,
    cx: &mut Context<'_>,
) -> Option<io::Error> {
    let (sleep, wait) = check.get_or_insert_with(|| (Box::pin(tokio::time::sleep(RESET_CHECK)), RESET_CHECK));
    while sleep.as_mut().poll(cx).is_ready() {
        if let Some(reset) = reset_of(io) {
            return Some(reset);
        }
        *wait = wait.saturating_mul(2).min(bound).max(RESET_CHECK);
        sleep.as_mut().reset(tokio::time::Instant::now().checked_add(*wait)?);
    }
    None
}

/// The error a reset left on a plain TCP socket (`SO_ERROR`). Linux keeps it there for a socket
/// that has read its peer's FIN, whose reads go on returning EOF, as it does for any other.
fn reset_of<I: 'static>(io: &I) -> Option<io::Error> {
    let tcp = (io as &dyn std::any::Any).downcast_ref::<crate::watch::Watched<tokio::net::TcpStream>>()?;
    tcp.io.take_error().unwrap_or_else(Some)
}

/// Whether the runtime this is called on has a clock (a time driver). On one built without it
/// (`enable_io()` alone), making a timer panics, and that would end a connection's task with its
/// answers; so a server of Corten's own connection asks once, as it starts, inside a catch
/// ([`crate::app`]), and gives each connection the answer. No client can make it ask again, and
/// its panic's report is written once a server. Where panics abort (`panic = "abort"`) the catch
/// cannot hold it: such a server ends as it starts, before any request.
#[cold]
#[inline(never)]
pub(crate) fn has_clock() -> bool {
    let clock = std::panic::catch_unwind(|| drop(tokio::time::sleep(Duration::ZERO))).is_ok();
    #[cfg(test)]
    CLOCKLESS.set(CLOCKLESS.get() + usize::from(!clock));
    clock
}

type Written = (Answered, Option<(Coding, bool)>);

/// A service's readiness policy, chosen by type so App does not need the standby path.
pub(crate) trait Readiness<S> {
    const MAY_WAIT: bool;
    type Held: PendingHead;
    fn watch(service: &S) -> Option<&crate::watch::Watch>;
    /// Only the dispatch that issued an index can resolve it, while writing this answer.
    fn policy(service: &S, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy;
    /// Ends a held request's wait before its refusal is written and drained.
    fn abandon(service: &mut S);
    /// The methods for which the service is given a head a plan may answer with its field lines
    /// outside its header map ([`FIELDS`], [`head::READS_PLANNED`], [`head::WRITES_PLANNED`]):
    /// those it answers some requests of with a plan, putting the lines in the map ([`fill`])
    /// before anything but a plan's own checks reads the request.
    fn defers(_: &S) -> u8 {
        0
    }
    /// Whether the service may have an MCP endpoint with a route tool, whose calls forward the
    /// value of the connection their message came on (`crate::client::ForwardInfo`).
    #[cfg(feature = "agent")]
    fn route_tools(_: &S) -> bool {
        true
    }
}

/// Reuse the App's parser unchanged. This service only returns the parsed request; the actual
/// standalone service is asked to take it after transport validation.
struct ReceiveHead;

impl tower_service::Service<http::Request<Body>> for ReceiveHead {
    type Response = http::Request<Body>;
    type Error = Infallible;
    type Future = std::future::Ready<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: http::Request<Body>) -> Self::Future {
        std::future::ready(Ok(req))
    }
}

/// Only a standalone connection has room for a request held across a wait.
pub(crate) trait PendingHead: Default + Send {
    fn put(&mut self, asked: Asked, req: http::Request<Body>);
    fn occupied(&mut self) -> bool;
    fn take(&mut self) -> Option<(Asked, http::Request<Body>)>;
}

impl PendingHead for () {
    fn put(&mut self, _: Asked, _: http::Request<Body>) {
        unreachable!("an always-ready service never holds a head");
    }

    fn occupied(&mut self) -> bool {
        false
    }

    fn take(&mut self) -> Option<(Asked, http::Request<Body>)> {
        None
    }
}

pub(crate) type HeldHead = Option<(Asked, http::Request<Body>)>;

impl PendingHead for HeldHead {
    fn put(&mut self, asked: Asked, req: http::Request<Body>) {
        *self = Some((asked, req));
    }

    fn occupied(&mut self) -> bool {
        self.is_some()
    }

    fn take(&mut self) -> Self {
        Option::take(self)
    }
}

/// A validated standalone head is waiting for admission. `Some(true)` starts the call;
/// `Some(false)` answers 503; `None` is a transport failure. A clean half-close ends only the
/// input. Keep the held request under the header clock, without reading past buffered bytes.
fn poll_admission<I, S, R>(conn: &mut Conn<I>, service: &mut S, closing: &AtomicBool, cx: &mut Context<'_>) -> Poll<Option<bool>>
where
    I: AsyncRead + AsyncWrite + Unpin + 'static,
    S: tower_service::Service<http::Request<Body>, Error = Infallible>,
    R: Readiness<S>,
{
    // The head is already read. Like App, answer it if it can start now; stop and the
    // idle clock bound only a readiness wait.
    if let Poll::Ready(Ok(())) = service.poll_ready(cx) {
        return Poll::Ready(Some(true));
    }
    if closing.load(Relaxed) || R::watch(service).is_some_and(crate::watch::Watch::expired) {
        return Poll::Ready(Some(false));
    }
    conn.waited = true;
    if conn.inbox.is_empty() && !conn.eof {
        match conn.inbox.poll_fill(&mut conn.io, cx, conn.limit) {
            Poll::Ready(Ok(0)) => conn.eof = true,
            Poll::Ready(Ok(_)) => {}
            Poll::Ready(Err(error)) if crate::watch::header_timed_out(&error) => return Poll::Ready(Some(false)),
            Poll::Ready(Err(error)) => {
                drop(conn.fail_read(error));
                conn.offer(cx, io::ErrorKind::ConnectionAborted.into());
                return Poll::Ready(None);
            }
            Poll::Pending => {
                conn.together = false;
                conn.rest();
            }
        }
    }
    if let Poll::Ready(Err(_)) = conn.poll_send(cx) {
        return Poll::Ready(None);
    }
    // The send above can start the next header clock. Register even with input buffered or at EOF.
    if R::watch(service).is_some_and(|watch| watch.expired_or_register(cx)) {
        return Poll::Ready(Some(false));
    }
    Poll::Pending
}

// The direct connection fixtures use unwrapped IO, without a listener's header watch.
#[cfg(test)]
pub(crate) fn serve<'a, I, S>(
    io: I,
    service: S,
    http: crate::app::OwnHttp1,
    send_timeout: Option<Duration>,
    tunnels: bool,
    closing: &'a AtomicBool,
) -> impl Future<Output = Option<(I, Bytes, Offered)>> + 'a
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    S: tower_service::Service<http::Request<Body>, Response = http::Response<Answered>, Error = Infallible> + 'a,
{
    struct Immediate;
    impl<S> Readiness<S> for Immediate {
        const MAY_WAIT: bool = false;
        type Held = ();

        fn watch(_: &S) -> Option<&crate::watch::Watch> {
            None
        }

        fn policy(_: &S, _: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
            unreachable!("the test service never defers policy")
        }

        fn abandon(_: &mut S) {
            unreachable!("an always-ready service never holds a head");
        }
    }

    serve_with_readiness::<_, _, Immediate>(io, service, http, send_timeout, tunnels, closing)
}

pin_project_lite::pin_project! {
    /// The closing drain, prepared by [`Conn::start_drain`]. It discards input behind the last
    /// answer until EOF, a read error or the remaining byte allowance, and waits for more no longer
    /// than [`DRAIN`]: a poll reads what is ready before it checks the timer, so the poll that sees
    /// the deadline may still discard what had arrived. Its timer is made only when the drain
    /// begins, inline in the connection future's final wait.
    /// No other wait holds the timer, and nothing of the drain outlives the connection.
    struct Drain<'a, I> {
        io: &'a mut I,
        left: usize,
        #[pin]
        timer: tokio::time::Sleep,
    }
}

impl<'a, I> Drain<'a, I> {
    #[cold]
    #[inline(never)]
    fn new(io: &'a mut I, left: usize) -> Self {
        Drain { io, left, timer: tokio::time::sleep(DRAIN) }
    }
}

impl<I: AsyncRead + Unpin> Future for Drain<'_, I> {
    type Output = ();

    #[inline(never)]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let drain = self.project();
        if drain_turn(drain.io, cx, drain.left).is_pending() && drain.timer.poll(cx).is_pending() {
            return Poll::Pending;
        }
        Poll::Ready(())
    }
}

/// A turn of the closing drain's reads ([`TURN`]): ready once what it may read has ended or run
/// out, or a read fails.
fn drain_turn<I: AsyncRead + Unpin>(io: &mut I, cx: &mut Context<'_>, left: &mut usize) -> Poll<()> {
    for _ in 0..TURN {
        if *left == 0 {
            return Poll::Ready(());
        }
        match ready!(discard_up_to(io, cx, *left)) {
            Ok(count) if count > 0 => *left -= count,
            Ok(_) | Err(_) => return Poll::Ready(()),
        }
    }
    cx.waker().wake_by_ref();
    Poll::Pending
}

/// Serves one connection until the client closes it, a request or its answer ends it, an error
/// does, or `closing` is set and the request in progress, if any, has been answered. Setting
/// `closing` wakes nothing: the caller polls again after setting it. `http.clock`: the runtime that
/// polls it has a clock, as its server found when it started ([`has_clock`]).
///
/// A committed switch returns the IO, bytes after the request, and registered work only after
/// the switch head and all preceding answers have been flushed.
///
/// **What the future holds** is held by every connection from when it is accepted, so it is kept
/// small: the connection is made before the future and moved into it once (an `async fn` has
/// room for each argument twice, as it was passed and as it is used), and what a request needs
/// only until its handler is called, or an answer only until its head is written, is in a block
/// that ends before the next wait. The closing drain is the future's last wait, at its top level,
/// so its timer has room no other wait uses ([`Drain`]).
pub(crate) fn serve_with_readiness<'a, I, S, R>(
    io: I,
    mut service: S,
    http: crate::app::OwnHttp1,
    send_timeout: Option<Duration>,
    tunnels: bool,
    closing: &'a AtomicBool,
) -> impl Future<Output = Option<(I, Bytes, Offered)>> + 'a
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    S: tower_service::Service<http::Request<Body>, Response = http::Response<Answered>, Error = Infallible> + 'a,
    R: Readiness<S>,
{
    let mut conn = Conn::new(io, http.head, send_timeout, http.clock);
    conn.tunnels = tunnels;
    conn.defers = R::defers(&service);
    // Each answer says it is the last, and the connection closes after it ([OwnHttp1::closes]).
    conn.unkept = http.closes;
    let serve = async move {
        // Where the connection closes with input unread behind its last answer, what the closing
        // drain may read ([`Conn::start_drain`]).
        let drain = 'closed: {
            let mut first = true;
            // How many requests have been answered since the task last waited.
            let mut turn = 0;
            let offer = loop {
                // The always-ready connection keeps the original path, with no request held
                // across a readiness wait. A standalone socket cannot reserve a service permit here.
                if !R::MAY_WAIT && poll_fn(|cx| service.poll_ready(cx)).await.is_err() {
                    return None;
                }
                let mut held = R::Held::default();
                let (asked, answering) = loop {
                    if R::MAY_WAIT {
                        match conn.receive(&mut held) {
                            Ok(true) => break 'closed conn.close().await,
                            Ok(false) => {}
                            Err(refusal) => break 'closed conn.refuse(refusal).await,
                        }
                    } else {
                        // What `parse` gave ends with this statement, before the refusal's wait:
                        // matched there, it was kept across that wait, with room of its own for a
                        // request and its handler's future in every connection's future.
                        let refusal = match conn.parse(&mut service) {
                            Ok(Some(started)) => {
                                // Whether a plan answered the request just called for, or its held
                                // lines went in its map: read here, not in `parse`, whose answer
                                // the read would have it copy.
                                if conn.defers != 0 {
                                    conn.planned = PLANNED.replace(0);
                                }
                                break started;
                            }
                            Ok(None) => None,
                            Err(refusal) => Some(refusal),
                        };
                        if let Some(refusal) = refusal {
                            break 'closed conn.refuse(refusal).await;
                        }
                    }
                    let ended = poll_fn(|cx| {
                        if R::MAY_WAIT && held.occupied() {
                            return poll_admission::<_, _, R>(&mut conn, &mut service, closing, cx)
                                .map(|admitted| admitted.map(|admitted| !admitted));
                        }
                        let read = conn.poll_head(cx, closing, first);
                        if read.is_pending() {
                            conn.waited = true;
                            // Waited past the clock's mark: the buffers are freed.
                            if R::watch(&service).is_some_and(crate::watch::Watch::to_free) {
                                conn.give_back();
                            }
                        }
                        read.map(|read| match read {
                            Ok(count) => Some(count == 0),
                            Err(error) if crate::watch::header_timed_out(&error) => Some(true),
                            // Even behind part of a head, offer the answers once. Nothing may wait
                            // after this read failed, so the offer needs no separate closing future.
                            Err(error) => {
                                drop(conn.fail_read(error));
                                conn.offer(cx, io::ErrorKind::ConnectionAborted.into());
                                None
                            }
                        })
                    })
                    .await?;
                    // The client is done, the header timeout has passed, a send failed, or the server
                    // is shutting down. The complete answers still go out, and the close waits for
                    // them and for its shutdown under the send timeout. If delivery waits, keep
                    // looking for a read error as for any other blocked delivery.
                    if ended {
                        if R::MAY_WAIT {
                            if let Some((asked, _)) = held.take() {
                                R::abandon(&mut service);
                                conn.unavailable(asked);
                            }
                        }
                        drop(held);
                        break 'closed if conn.deliver().await { conn.close().await } else { DrainLeft::NONE };
                    }
                    if R::MAY_WAIT {
                        if let Some((asked, req)) = held.take() {
                            break (asked, service.call(req));
                        }
                    }
                };
                first = false;
                // The handler's future ends with this block, before any wait behind it: held across two
                // waits, it would have room of its own in every connection's future.
                let answered = {
                    let mut answering = pin!(Some(answering));
                    // The closure takes what it uses, so the wait keeps the pointer to the pinned
                    // future and what the request asked once, in the closure, not also beside it.
                    let (service, conn, turn) = (&mut service, &mut conn, &mut turn);
                    let answer = poll_fn(move |cx| {
                        let answer =
                            conn.poll_answer(cx, answering.as_mut(), asked, closing, turn, |index| R::policy(service, index));
                        conn.waits(answer.is_pending());
                        answer
                    });
                    answer.await
                };
                // The error is dropped before the wait that follows it: one left in `answered` would be
                // held across that wait, with room of its own in every connection's future.
                let (mut body, written) = match answered {
                    Ok(answer) => answer,
                    Err(error) => {
                        drop(error);
                        // The handler did not answer before the quiet bound, and the 503 goes in its
                        // place; or a read failed (a reset, or a TLS stream's end without
                        // `close_notify`), and the answers already made go out if the transport takes
                        // them without waiting.
                        break 'closed conn.end_with(if conn.quiet_ran_out() { End::Cut } else { End::Failed }).await;
                    }
                };
                let Some((mut coding, mut last)) = written else {
                    break 'closed conn.close().await;
                };
                if last && conn.switch.is_some() {
                    drop(body);
                    // Never poll the HTTP reader again after writing this head. Release the work only
                    // after the same watched IO has finished flushing it (and all earlier answers).
                    // It is not counted in `ahead`: no head is parsed behind it, and the wait at the
                    // count came before its own head was parsed.
                    conn.send().await.ok()?;
                    let Some(SwitchRequest::Offered(mut offer)) = conn.switch.take() else { return None };
                    // Whether the connection has heard its server's stop, which only it can say
                    // without a lock: its task set `closing` when it heard, or was given the
                    // connection once the stop had begun (`OwnHttp1::closes`). The second is
                    // `unkept` here: whatever else sets that flag ends the connection with it
                    // (`ends`), and a switch is committed only on one that has not ended
                    // (`Conn::final_switch`), so at a committed switch it is as the connection
                    // began (`a_switch_with_an_unread_body_starts_unaborted_or_is_refused`).
                    offer.stopping = conn.unkept || closing.load(Relaxed);
                    break offer;
                }
                if coding != Coding::Length(0) {
                    // `ahead` ends with this block, before the wait in the arm below: alive at two
                    // waits, it would have room of its own in every connection's future.
                    let wrote = {
                        let mut ahead = None;
                        let wrote = poll_fn(|cx| {
                            let wrote = conn.poll_body(cx, &mut body, &mut coding, &mut ahead);
                            conn.waits(wrote.is_pending());
                            wrote
                        });
                        wrote.await
                    };
                    match wrote {
                        Ok(goes_on) => last |= !goes_on,
                        // The answer cannot be finished: its body failed, or its client left while it
                        // waited for the body or for the client to read. If none of it has gone, the
                        // client gets the answers before it and no part of this one, as with hyper;
                        // otherwise what it has is cut short. After a failed read those answers go
                        // only as far as the transport takes them without waiting.
                        Err(error) => {
                            // Dropped before the wait below, so it takes no room in the future.
                            drop(error);
                            break 'closed if conn.unwrite() { conn.end_with(End::Cut).await } else { DrainLeft::NONE };
                        }
                    }
                } else if conn.feed.is_some() && conn.finish_empty().await.is_err() {
                    // As for a response with a body, a reset can cancel an empty answer while the
                    // connection finishes a request whose reader the app dropped.
                    break 'closed if conn.unwrite() { conn.end_with(End::Cut).await } else { DrainLeft::NONE };
                }
                // The answer is whole: for the header timeout, the connection is idle from the flush
                // that follows (`Answered`'s drop, then `Watched`'s flush), so one is owed even if the
                // answer's last bytes have gone already.
                drop(body);
                conn.unflushed = true;
                // Count the whole answer before `poll_behind`, which can flush it while the body waits.
                conn.ahead += 1;
                // The request's body, where it is unfinished: read past or given up if the app dropped
                // it, and read to its end for a task that holds it still, before anything behind it is
                // taken for a request.
                if conn.feed.is_some() {
                    let read = poll_fn(|cx| {
                        let read = conn.poll_behind(cx);
                        conn.waits(read.is_pending());
                        read
                    });
                    if read.await.is_err() {
                        // The answer is whole; after a failed read of the body it and those before it
                        // go out only as far as the transport takes them without waiting.
                        break 'closed conn.end_with(End::Failed).await;
                    }
                }
                last |= conn.ends;
                turn += 1;
                let yielding = turn == TURN && !last;
                // A large piece or a full buffer goes out before anything is written behind it. At the
                // count limit, wait here as well, before reading another head. `deliver` still looks for
                // the client's end while it waits, and uses the same send timeout.
                if (conn.ahead >= http.ahead || conn.large.is_some() || conn.out.len() - conn.sent >= FLUSH_AT || yielding)
                    && !conn.deliver().await
                {
                    return None;
                }
                if yielding {
                    // Give way with the read side's waker left with the socket. The look before the
                    // last handler may have been the plain one, which leaves none
                    // ([`Conn::look_left`]); a task that yielded without it here made its runtime
                    // poll the I/O driver more often (counted: about half again as many
                    // `epoll_wait` calls, 64 connections writing 16 requests at a time). A failed
                    // read is latched here as at every look, and ends the connection below. The
                    // look runs on every transport and platform; where the look before the last
                    // handler already left the waker (TLS, other transports, other platforms), it
                    // is one more poll each [`TURN`] answers, not measured. It follows the flush
                    // above, so the watch is idle, and `Watched::poll_read`, where the read is
                    // pending, registers the task's waker with the watch as well.
                    let _ = poll_fn(|cx| {
                        #[cfg(debug_assertions)]
                        AFTER_FLUSH.set(true);
                        let looked = conn.poll_left(cx);
                        #[cfg(debug_assertions)]
                        AFTER_FLUSH.set(false);
                        Poll::Ready(looked)
                    })
                    .await;
                    last |= conn.ends;
                    tokio::task::yield_now().await;
                    conn.waits(true);
                }
                // Shutdown that began while this answer was made or sent ends the connection here, as
                // one that began before its head was written does (above): no request behind it is
                // begun, whether it has been read or not, as hyper begins none once it is told.
                if last || closing.load(Relaxed) {
                    break 'closed if conn.deliver().await { conn.close().await } else { DrainLeft::NONE };
                }
            };
            return Some((conn.io, conn.inbox.rest(), offer));
        };
        // The connection's last wait, after releasing the HTTP buffers and feed ([`Drain`]).
        if let DrainLeft(Some(left)) = drain {
            Drain::new(&mut conn.io, left).await;
        }
        None
    };
    #[cfg(test)]
    SERVE.set(SERVE.get().max(std::mem::size_of_val(&serve)));
    serve
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_closing_tcp_probe_sees_queued_bytes_before_tokio_is_notified() {
        use std::mem::MaybeUninit;
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let (client, (server, _)) =
            tokio::try_join!(tokio::net::TcpStream::connect(listener.local_addr().unwrap()), listener.accept()).unwrap();
        // Clear the read readiness without awaiting more IO, then queue input on this task's turn.
        let mut byte = [0];
        assert_eq!(server.try_read(&mut byte).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert_eq!(client.try_write(b"next").unwrap(), 4);
        let mut peek = [MaybeUninit::uninit(); 1];
        assert_eq!(socket2::SockRef::from(&server).peek(&mut peek).unwrap(), 1, "the byte is queued in the kernel");
        let io = crate::watch::Watched { io: server, watch: None, _open: None };
        let mut conn = Conn::new(io, 32 * 1024, None, true);
        let result = poll_fn(|cx| Poll::Ready(conn.try_close_read(cx))).await;
        assert!(matches!(result, Poll::Ready(Ok(1))), "{result:?}");
    }

    #[tokio::test]
    async fn public_server_admits_a_complete_ready_head_when_the_idle_watch_has_just_expired() {
        use std::sync::Arc;
        use tokio::io::AsyncWriteExt;

        struct ReadyAtTick(Arc<crate::watch::Watch>);
        impl tower_service::Service<http::Request<Body>> for ReadyAtTick {
            type Response = ();
            type Error = Infallible;
            type Future = std::future::Ready<Result<(), Infallible>>;

            fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
                Poll::Ready(Ok(()))
            }

            fn call(&mut self, _: http::Request<Body>) -> Self::Future {
                std::future::ready(Ok(()))
            }
        }
        impl Readiness<Self> for ReadyAtTick {
            const MAY_WAIT: bool = true;
            type Held = HeldHead;

            fn watch(service: &Self) -> Option<&crate::watch::Watch> {
                Some(&service.0)
            }

            fn policy(_: &Self, _: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
                unreachable!("the readiness test never answers")
            }

            fn abandon(service: &mut Self) {
                service.0.busy();
            }
        }

        let (mut client, io) = tokio::io::duplex(128);
        client.write_all(b"GET /held HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let clock = crate::watch::Clock::start(Some(Duration::from_millis(150)), None).unwrap();
        let mut service = ReadyAtTick(clock.watch());
        let mut conn = Conn::new(io, 32 * 1024, None, true);
        assert!(poll_fn(|cx| conn.inbox.poll_fill(&mut conn.io, cx, conn.limit)).await.unwrap() > 0);
        let mut held = HeldHead::default();
        assert!(!conn.receive(&mut held).unwrap() && held.occupied());
        // A tick may land after the transport saw the complete head but before dispatch.
        tokio::time::timeout(
            Duration::from_secs(5),
            poll_fn(|cx| if service.0.expired_or_register(cx) { Poll::Ready(()) } else { Poll::Pending }),
        )
        .await
        .unwrap();
        let stopping = AtomicBool::new(false);
        let admitted = poll_fn(|cx| poll_admission::<_, _, ReadyAtTick>(&mut conn, &mut service, &stopping, cx)).await;
        assert_eq!(admitted, Some(true));
    }

    #[tokio::test]
    async fn public_server_a_transport_refusal_drains_after_the_idle_watch_expires() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let clock = crate::watch::Clock::start(Some(Duration::from_millis(20)), None).unwrap();
        for (head, status) in [
            ("GET / HTTP/1.1\r\nHost: bad/host\r\n\r\n", StatusCode::BAD_REQUEST),
            (
                "CONNECT localhost:80 HTTP/1.1\r\nHost: localhost:80\r\nExpect: 100-continue\r\n\r\n",
                StatusCode::EXPECTATION_FAILED,
            ),
            ("CONNECT localhost:80 HTTP/1.1\r\nHost: localhost:80\r\n\r\n", StatusCode::NOT_IMPLEMENTED),
        ] {
            let (mut client, io) = tokio::io::duplex(512);
            client.write_all(head.as_bytes()).await.unwrap();
            let watch = clock.watch();
            let io = crate::watch::Watched { io, watch: Some(watch.clone()), _open: None };
            let mut conn = Conn::new(io, 32 * 1024, None, true);
            assert_eq!(poll_fn(|cx| conn.inbox.poll_fill(&mut conn.io, cx, conn.limit)).await.unwrap(), head.len());
            // The complete head was read in time, but its validation and its close run after expiry.
            tokio::time::timeout(
                Duration::from_secs(5),
                poll_fn(|cx| if watch.expired_or_register(cx) { Poll::Ready(()) } else { Poll::Pending }),
            )
            .await
            .unwrap();
            let tail = b"GET /unread HTTP/1.1\r\nHost: localhost\r\n\r\n";
            client.write_all(tail).await.unwrap();
            client.shutdown().await.unwrap();
            let mut held = HeldHead::default();
            assert!(conn.receive(&mut held).unwrap() && !held.occupied());
            let DrainLeft(Some(left)) = conn.close().await else { panic!("{status} left the idle watch on") };
            Drain::new(&mut conn.io, left).await;
            assert_eq!(conn.io.io.read(&mut [0]).await.unwrap(), 0, "the refusal left unread bytes");
            let mut reply = String::new();
            client.read_to_string(&mut reply).await.unwrap();
            assert!(reply.starts_with(&format!("HTTP/1.1 {} ", status.as_u16())), "{reply}");
            assert!(reply.ends_with("\r\n\r\n"), "{reply}");
        }
    }

    /// A look past an upload given up (`ends`) that meets the header timeout ends the reading as
    /// a clean end does: the timeout is the server's own limit, not a read the transport failed,
    /// and is not latched as one. (The look before a request, which never meets it, is left as it
    /// was: see [`Conn::poll_left`].)
    #[tokio::test]
    async fn a_look_past_an_upload_that_meets_the_header_timeout_ends_the_reading_as_a_clean_end_does() {
        let clock = crate::watch::Clock::start(Some(Duration::from_millis(20)), None).unwrap();
        let watch = clock.watch();
        let started = std::time::Instant::now();
        while !watch.expired() {
            assert!(started.elapsed() < Duration::from_secs(5), "the idle connection expires");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let (_client, pipe) = tokio::io::duplex(64);
        let io = crate::watch::Watched { io: pipe, watch: Some(watch), _open: None };
        let mut conn = Conn::new(io, 32 * 1024, None, true);
        conn.ends = true;
        let looked = poll_fn(|cx| Poll::Ready(conn.poll_left(cx))).await;
        assert!(looked.is_ok(), "{looked:?}");
        assert!(!conn.read_failed && conn.eof);
    }

    /// A connection of Corten's own on a plain TCP socket, its client's end, and a waker that
    /// counts its wakes, for the tests of the look before a handler ([`Conn::look_left`]).
    #[cfg(target_os = "linux")]
    async fn plain() -> (tokio::net::TcpStream, Conn<crate::watch::Watched<tokio::net::TcpStream>>, Wakes) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        let (io, _) = listener.accept().await.unwrap();
        let io = crate::watch::Watched { io, watch: None, _open: None };
        (client, Conn::new(io, 32 * 1024, None, true), Wakes::default())
    }

    /// A waker that counts its wakes.
    #[derive(Default)]
    struct Wakes(std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl std::task::Wake for Wakes {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl Wakes {
        fn waker(&self) -> std::task::Waker {
            std::task::Waker::from(std::sync::Arc::new(Wakes(self.0.clone())))
        }

        fn count(&self) -> usize {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    /// Long enough for the runtime's driver to take what the kernel reports of a socket: the
    /// test's task waits on the clock, and the driver turns as it does.
    #[cfg(target_os = "linux")]
    async fn settle() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    /// The client's end of a plain socket closes: its sending side alone (`reset` false), kept
    /// open to read, or altogether with a reset.
    #[cfg(target_os = "linux")]
    async fn end(mut client: tokio::net::TcpStream, reset: bool) -> Option<tokio::net::TcpStream> {
        if reset {
            client.set_zero_linger().unwrap();
            return None;
        }
        tokio::io::AsyncWriteExt::shutdown(&mut client).await.unwrap();
        Some(client)
    }

    /// The look before a handler on a plain TCP socket ([`Conn::look_left`]) under tokio's
    /// readiness, on Linux's edge-triggered epoll. The head's read came short, so tokio cleared
    /// the socket's readiness, and the look asks the kernel nothing and leaves no waker. A request
    /// sent behind it then is an edge with no waker to wake, and is not lost: tokio holds the
    /// readiness the edge set, and the next look reads it; that read came short as well, so it
    /// clears the readiness as a poll's read does (`poll_read_ready` waits again), and the read
    /// for the next head asks the kernel no sooner than it did. The look that waits for the
    /// handler leaves the waker, and the next edge wakes it.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_look_before_a_handler_on_a_plain_socket_leaves_no_waker_and_loses_no_edge() {
        use tokio::io::AsyncWriteExt;
        const HEAD: &[u8] = b"GET / HTTP/1.1\r\nhost: a\r\n\r\n";
        const NEXT: &[u8] = b"GET /next HTTP/1.1\r\nhost: a\r\n\r\n";
        let (mut client, mut conn, wakes) = plain().await;
        let waker = wakes.waker();
        let mut cx = Context::from_waker(&waker);
        let closing = AtomicBool::new(false);
        client.write_all(HEAD).await.unwrap();
        settle().await;
        assert!(matches!(conn.poll_head(&mut cx, &closing, true), Poll::Ready(Ok(read)) if read == HEAD.len()));
        let _request = conn.inbox.take_head(HEAD.len());
        TRIED_LOOKS.set(0);
        assert!(!conn.look_left(&mut cx).unwrap(), "the plain look leaves no waker");
        assert_eq!((TRIED_LOOKS.get(), conn.inbox.data()), (1, &b""[..]));
        client.write_all(NEXT).await.unwrap();
        settle().await;
        assert_eq!(wakes.count(), 0, "no waker was left to wake");
        assert!(!conn.look_left(&mut cx).unwrap());
        assert_eq!(conn.inbox.data(), NEXT, "the edge is not lost");
        let mut noop = Context::from_waker(std::task::Waker::noop());
        assert!(conn.io.io.poll_read_ready(&mut noop).is_pending(), "a short look clears the readiness as a poll's read does");
        let _next = conn.inbox.take_head(NEXT.len());
        conn.poll_left(&mut cx).unwrap();
        client.write_all(HEAD).await.unwrap();
        settle().await;
        assert_eq!(wakes.count(), 1, "the look that waits leaves the waker");
        assert!(!conn.eof && !conn.read_failed);
    }

    /// A client's end and its reset reach the look before a handler on a plain TCP socket as they
    /// reach the look that polls: whether they came before the look, or come after it, while the
    /// handler waits behind the look that leaves the waker.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_plain_look_finds_a_half_close_and_a_reset() {
        for (reset, before) in [(false, true), (false, false), (true, true), (true, false)] {
            let (client, mut conn, wakes) = plain().await;
            let waker = wakes.waker();
            let mut cx = Context::from_waker(&waker);
            let kept = if before {
                end(client, reset).await
            } else {
                assert!(!conn.look_left(&mut cx).unwrap(), "reset: {reset}: nothing yet, and no waker left");
                // The handler waits: the look that leaves the waker.
                conn.poll_left(&mut cx).unwrap();
                end(client, reset).await
            };
            settle().await;
            assert_eq!(
                wakes.count(),
                usize::from(!before),
                "reset: {reset}, before: {before}: the end wakes a waiting connection"
            );
            let looked = conn.look_left(&mut cx);
            assert_eq!(looked.is_err(), reset, "reset: {reset}, before: {before}: {looked:?}");
            assert_eq!((conn.eof, conn.read_failed), (!reset, reset), "reset: {reset}, before: {before}");
            drop(kept);
        }
    }

    /// On a plain TCP socket, the look before a handler reads only where the look that polls would
    /// ([`Conn::poll_left`]), each time with bytes the client sent behind the head: not ahead of a
    /// pipeline not yet parsed, not into a body the reader belongs to, not again once the client's
    /// end is seen, and, for an upload abandoned past the discard cap, not at all.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_plain_look_reads_only_where_the_look_that_polls_would() {
        use tokio::io::AsyncWriteExt;
        const HEAD: &[u8] = b"GET / HTTP/1.1\r\nhost: a\r\n\r\n";
        const NEXT: &[u8] = b"GET /next";
        // A connection that has read `sent` in one read, with the head taken from it.
        async fn read(sent: &[u8]) -> (tokio::net::TcpStream, Conn<crate::watch::Watched<tokio::net::TcpStream>>, Wakes) {
            let (mut client, mut conn, wakes) = plain().await;
            client.write_all(sent).await.unwrap();
            settle().await;
            let waker = wakes.waker();
            let closing = AtomicBool::new(false);
            let polled = conn.poll_head(&mut Context::from_waker(&waker), &closing, true);
            assert!(matches!(polled, Poll::Ready(Ok(read)) if read == sent.len()), "{polled:?}");
            let _head = conn.inbox.take_head(HEAD.len());
            (client, conn, wakes)
        }
        let more = |mut client: tokio::net::TcpStream| async move {
            client.write_all(b"more").await.unwrap();
            settle().await;
            client
        };

        // A pipeline: the next request is unread, and no read is made behind it.
        let (client, mut conn, wakes) = read(&[HEAD, NEXT].concat()).await;
        let _client = more(client).await;
        TRIED_LOOKS.set(0);
        assert!(conn.look_left(&mut Context::from_waker(&wakes.waker())).unwrap());
        assert_eq!((conn.inbox.data(), TRIED_LOOKS.get()), (NEXT, 0), "no read ahead of the pipeline");

        // A body being read: its feed owns the reader.
        let (client, mut conn, wakes) = read(HEAD).await;
        conn.feed = Some(Feed::new(body::Decoder::length(4), false, false));
        let _client = more(client).await;
        TRIED_LOOKS.set(0);
        assert!(conn.look_left(&mut Context::from_waker(&wakes.waker())).unwrap());
        assert_eq!((conn.inbox.data(), TRIED_LOOKS.get()), (&b""[..], 0), "the body's bytes are its feed's");
        conn.feed = None;

        // An upload abandoned past the discard cap: nothing more is read or parsed.
        let (client, mut conn, wakes) = read(HEAD).await;
        (conn.ends, conn.discard_left) = (true, 0);
        let _client = more(client).await;
        TRIED_LOOKS.set(0);
        assert!(conn.look_left(&mut Context::from_waker(&wakes.waker())).unwrap());
        assert_eq!((conn.inbox.data(), TRIED_LOOKS.get()), (&b""[..], 0), "nothing is read past the cap");
        assert!(!conn.eof && !conn.read_failed);

        // The client's end, seen once: no read is made after it.
        let (client, mut conn, wakes) = read(HEAD).await;
        let _client = end(client, false).await;
        settle().await;
        let waker = wakes.waker();
        let mut cx = Context::from_waker(&waker);
        TRIED_LOOKS.set(0);
        ENDS_SEEN.set(0);
        assert!(!conn.look_left(&mut cx).unwrap());
        assert!(conn.eof);
        assert!(conn.look_left(&mut cx).unwrap());
        assert_eq!((TRIED_LOOKS.get(), ENDS_SEEN.get()), (1, 1), "the end is read once");
    }

    /// The look before a handler is the look that leaves a waker where the plain one cannot
    /// stand for it, on any transport other than a plain TCP socket (a TLS stream, an app's own
    /// step's); behind bytes unread already (a pipeline) no look is made and no waker is left,
    /// as before.
    #[tokio::test]
    async fn the_look_before_a_handler_leaves_a_waker_on_other_transports_and_none_behind_unread_bytes() {
        use tokio::io::AsyncWriteExt;
        const HEAD: &[u8] = b"GET / HTTP/1.1\r\nhost: a\r\n\r\n";
        let (io, mut client) = tokio::io::duplex(1024);
        let mut conn = Conn::new(io, 32 * 1024, None, true);
        let wakes = Wakes::default();
        let waker = wakes.waker();
        let mut cx = Context::from_waker(&waker);
        TRIED_LOOKS.set(0);
        assert!(conn.look_left(&mut cx).unwrap(), "another transport's look leaves the waker");
        client.write_all(HEAD).await.unwrap();
        client.write_all(b"GET /next").await.unwrap();
        assert_eq!(wakes.count(), 1, "the waker was left with the transport");
        assert!(conn.look_left(&mut cx).unwrap());
        // The pipeline: the head is taken, and what follows it is unread.
        let _head = conn.inbox.take_head(HEAD.len());
        assert!(conn.look_left(&mut cx).unwrap());
        assert_eq!((conn.inbox.data(), TRIED_LOOKS.get()), (&b"GET /next"[..], 0));
    }
    #[tokio::test(start_paused = true)]
    async fn an_abandoned_upload_reschedules_after_a_turn_of_short_reads() {
        struct ShortReads(u32);
        impl AsyncRead for ShortReads {
            fn poll_read(
                mut self: Pin<&mut Self>,
                _: &mut Context<'_>,
                buf: &mut tokio::io::ReadBuf<'_>,
            ) -> Poll<io::Result<()>> {
                if self.0 > 0 {
                    buf.put_slice(b"x");
                    self.0 -= 1;
                }
                Poll::Ready(Ok(()))
            }
        }
        let mut conn = Conn::new(tokio::io::join(ShortReads(TURN * 2 + 1), tokio::io::sink()), 32 * 1024, None, true);
        conn.ends = true;
        let task = tokio::spawn(poll_fn(move |cx| {
            let before = conn.discard_left;
            conn.poll_left(cx).unwrap();
            assert!(before - conn.discard_left <= TURN, "only a batch may be read on one poll");
            if conn.eof {
                Poll::Ready(conn.discard_left as usize)
            } else {
                Poll::Pending
            }
        }));
        let left = tokio::time::timeout(Duration::from_secs(1), task).await.unwrap().unwrap();
        assert_eq!(left, PASSED - (TURN as usize * 2 + 1));
    }

    #[tokio::test(start_paused = true)]
    async fn the_reader_bounds_a_wait_after_discarding_an_abandoned_upload() {
        use tokio::io::AsyncWriteExt;
        let timeout = Duration::from_secs(1);
        for (bytes, fin) in [(1, true), (5, true), (200_000, true), (200_000, false)] {
            let (io, mut client) = tokio::io::duplex(bytes);
            let mut conn = Conn::new(io, 32 * 1024, Some(timeout), true);
            conn.ends = true; // The upload was given up; its bytes are no longer parsed.
            client.write_all(&vec![b'x'; bytes]).await.unwrap();
            if fin {
                client.shutdown().await.unwrap();
            }
            let mut cx = Context::from_waker(std::task::Waker::noop());
            conn.poll_left(&mut cx).unwrap();
            assert_eq!(conn.discard_left as usize, PASSED.saturating_sub(bytes));
            assert_eq!(conn.eof, fin && bytes < PASSED, "an available EOF is not hidden by a positive read");
            conn.bound_wait(&mut cx, true).unwrap();
            assert!(matches!(conn.quiet, Quiet::Timed(_)));
            tokio::time::advance(timeout + Duration::from_millis(1)).await;
            assert_eq!(conn.bound_wait(&mut cx, true).unwrap_err().kind(), io::ErrorKind::TimedOut);
        }
    }

    /// [`Conn::piece`] and [`Conn::end`] say of an answer's body whether the connection can go on:
    /// not where it is shorter than its `Content-Length`, whether its last piece says it is the last
    /// or the body ends behind it, and so where it is as long.
    #[tokio::test]
    async fn a_body_shorter_than_its_length_is_told_from_a_whole_one() {
        let mut conn = Conn::new(tokio::io::duplex(64).0, 32 * 1024, None, true);
        let piece = || Bytes::from_static(b"hi");
        assert_eq!(conn.piece(piece(), true, &mut Coding::Length(5)), Some(false));
        let mut coding = Coding::Length(5);
        assert_eq!(conn.piece(piece(), false, &mut coding), None);
        assert!(conn.end(coding).is_err());
        assert_eq!(conn.piece(piece(), true, &mut Coding::Length(2)), Some(true));
        assert!(conn.end(Coding::Length(0)).unwrap());
    }

    /// The note of a head's names lasts while the service is called with its request, and goes
    /// when that call unwinds, as when it returns: a panicking service leaves no note behind to
    /// admit the names of a request the thread serves next, nor the field lines of a held head
    /// ([`FIELDS`]) for that request to be given. The head here is held, as one behind a request
    /// a plan answered is.
    #[tokio::test]
    async fn a_service_that_panics_leaves_no_note_of_the_names() {
        struct Panics;
        impl tower_service::Service<http::Request<Body>> for Panics {
            type Response = ();
            type Error = Infallible;
            type Future = std::future::Ready<Result<(), Infallible>>;

            fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
                Poll::Ready(Ok(()))
            }

            fn call(&mut self, req: http::Request<Body>) -> Self::Future {
                // These assertions' panics unwind as the service's does; their payloads tell them
                // apart.
                assert_eq!(NAMES.get(), crate::app::PlannedRead::READ, "noted for the call");
                assert!(req.headers().is_empty() && deferred(), "the head's lines are held outside its map");
                assert_eq!(FIELDS.with_borrow(head::Fields::len), 2, "the head's lines are held outside its map");
                panic!("the service panics");
            }
        }
        let (io, _client) = tokio::io::duplex(64);
        let mut conn = Conn::new(io, 64 * 1024, None, true);
        // Behind a request a plan answered, on a connection whose service plans reads: the head's
        // lines are held in `FIELDS` for the call.
        conn.defers = head::READS_PLANNED;
        conn.planned = ANSWERED;
        conn.inbox = Inbox::holding(b"GET / HTTP/1.1\r\nHost: localhost\r\nUser-Agent: probe\r\n\r\n");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| conn.parse(&mut Panics).map(drop)));
        let unwound = unwound.expect_err("the service's call unwound through the parse");
        assert_eq!(unwound.downcast_ref::<&str>(), Some(&"the service panics"), "noted and held for the call");
        assert_eq!(NAMES.get(), 0);
        assert!(!deferred(), "no lines are left for the next request to be given");
        assert_eq!(FIELDS.with_borrow(head::Fields::len), 0, "the held lines went with the call");

        // A call that puts the held lines in the map and then unwinds leaves no note that they
        // went there ([`FILLED`]): the connection does not read it, and the next connection on
        // this thread would hold no head for it.
        struct FillsThenPanics;
        impl tower_service::Service<http::Request<Body>> for FillsThenPanics {
            type Response = ();
            type Error = Infallible;
            type Future = std::future::Ready<Result<(), Infallible>>;

            fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
                Poll::Ready(Ok(()))
            }

            fn call(&mut self, mut req: http::Request<Body>) -> Self::Future {
                fill(req.headers_mut());
                assert_eq!(req.headers().len(), 2, "the held lines went in the map");
                panic!("the service panics after the fill");
            }
        }
        PLANNED.set(0);
        conn.planned = ANSWERED;
        conn.inbox = Inbox::holding(b"GET / HTTP/1.1\r\nHost: localhost\r\nUser-Agent: probe\r\n\r\n");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| conn.parse(&mut FillsThenPanics).map(drop)));
        let unwound = unwound.expect_err("the service's call unwound through the parse");
        assert_eq!(unwound.downcast_ref::<&str>(), Some(&"the service panics after the fill"));
        assert_eq!(PLANNED.get(), 0, "no fill is noted for another connection");
        assert!(!deferred());
    }

    #[test]
    fn slightly_larger_answers_reuse_the_grown_buffer() {
        for planned in [false, true] {
            let mut conn = Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
            conn.lend();
            let mut first = None;
            for size in [5880, 5984] {
                conn.out.resize(310, b'h');
                let body = Bytes::from(vec![b'x'; size]);
                if planned {
                    let written = conn.planned_content(&body, Ok((Coding::Length(size as u64), false)));
                    assert!(matches!(written, Ok((Coding::Length(0), false))));
                } else {
                    conn.put(body, b"");
                }
                assert_eq!(&conn.out[..310], &[b'h'; 310]);
                assert_eq!(&conn.out[310..], vec![b'x'; size]);
                assert_eq!(conn.out.capacity(), *first.get_or_insert(conn.out.capacity()));
                assert!(conn.out.capacity() <= 7 * 1024);
                conn.out.clear();
                conn.rest();
            }
        }
    }

    #[test]
    fn a_batch_or_a_stream_grows_the_answer_buffer_only_a_few_times() {
        for chunked in [false, true] {
            let mut conn = Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
            conn.lend();
            let mut growths = 0;
            let mut capacity = conn.out.capacity();
            let mut count = |out: &Out| {
                if out.capacity() != capacity {
                    growths += 1;
                    capacity = out.capacity();
                }
            };
            if chunked {
                let mut coding = Coding::Chunked;
                while conn.out.len() < FLUSH_AT {
                    assert_eq!(conn.piece(Bytes::from_static(b"x"), false, &mut coding), None);
                    count(&conn.out);
                }
                assert_eq!(*conn.out, b"1\r\nx\r\n".repeat(FLUSH_AT.div_ceil(6)));
            } else {
                for _ in 0..AHEAD {
                    conn.out.extend_from_slice(&[b'h'; 64]);
                    count(&conn.out);
                    conn.put(Bytes::from_static(&[b'x'; 896]), b"");
                    count(&conn.out);
                }
                assert_eq!(conn.out.len(), usize::from(AHEAD) * 960);
            }
            assert!(growths <= 5, "{growths} growths for chunked={chunked}");
        }
    }

    #[test]
    fn a_kept_batch_does_not_grow_and_free_its_buffer_on_every_turn() {
        for (chunked, size) in [(false, 900), (false, 1100), (false, 1400), (true, 1016), (true, 1400)] {
            let mut conn = Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
            let body = Bytes::from(vec![b'x'; size]);
            let mut kept = None;
            for _ in 0..20 {
                conn.lend();
                for i in 0..10 {
                    if !chunked || i == 0 {
                        conn.out.extend_from_slice(&[b'h'; 200]);
                    }
                    if chunked {
                        let last = i == 9;
                        assert_eq!(conn.piece(body.clone(), last, &mut Coding::Chunked), last.then_some(true));
                    } else {
                        conn.put(body.clone(), b"");
                    }
                }
                assert!(conn.out.len() <= OUT_KEPT);
                let capacity = conn.out.capacity();
                assert_ne!(capacity, 0);
                conn.out.clear();
                conn.rest();
                assert_eq!(conn.out.capacity(), capacity, "chunked={chunked}, size={size}");
                assert_eq!(capacity, *kept.get_or_insert(capacity));
            }
        }
    }

    #[test]
    fn small_unframed_pieces_grow_geometrically_even_behind_a_partial_write() {
        for sent in [0, FLUSH_AT - 1] {
            let mut conn = Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
            conn.lend();
            if sent != 0 {
                conn.out.resize(FLUSH_AT, b'h');
                conn.sent = sent;
            }
            let mut growths = 0;
            while conn.out.len() - conn.sent < FLUSH_AT {
                let capacity = conn.out.capacity();
                assert_eq!(conn.piece(Bytes::from_static(b"x"), false, &mut Coding::Close), None);
                growths += usize::from(conn.out.capacity() != capacity);
            }
            assert!(growths <= 5, "{growths} growths with {sent} bytes sent");
        }
    }

    #[test]
    fn the_chunk_suffix_fits_in_the_reservation_for_the_piece() {
        for last in [false, true] {
            let mut conn = Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
            conn.lend();
            conn.out.resize(200, b'h');
            // The five-byte size line and body end exactly at the 1,280-byte boundary.
            let body = Bytes::from_static(&[b'x'; 1075]);
            assert_eq!(conn.piece(body, last, &mut Coding::Chunked), last.then_some(true));
            assert_eq!(conn.out.len(), 1280 + if last { 7 } else { 2 });
            assert_eq!(conn.out.capacity(), 1536);
        }
    }

    #[test]
    fn connections_reuse_only_the_starting_answer_buffer() {
        let connection = || Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
        let mut first = connection();
        first.lend();
        first.out.extend_from_slice(b"unsent");
        let allocation = first.out.as_ptr();
        drop(first);
        let spare = SPARE_OUT.take();
        assert_eq!(spare.as_ptr(), allocation);
        assert!(spare.is_empty());
        SPARE_OUT.set(spare);

        let mut next = connection();
        assert_eq!(next.out.capacity(), 0, "no answer yet");
        next.lend();
        assert_eq!(next.out.as_ptr(), allocation);
        assert_eq!(SPARE_OUT.take().capacity(), 0);
        next.out.resize(OUT_FIRST + 1, 0);
        drop(next);
        assert_eq!(SPARE_OUT.take().capacity(), 0, "a grown buffer is freed");
    }

    /// A closed connection's list of lines, emptied, is the next connection's on its thread once
    /// a head's first line is noted, so a connection that closes after one request does not allocate
    /// one; a list with room for more than [`LINES_KEPT`] lines is freed, and so is the spare a
    /// list is given back over. A connection that noted no lines leaves the spare, and one that
    /// drains before it closes gives its list back as the drain begins.
    #[test]
    fn connections_reuse_the_list_of_lines() {
        drop(SPARE_LINES.take());
        let connection = || Conn::new(tokio::io::duplex(64).0, 64 * 1024, None, true);
        let head = b"GET / HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\n\r\n";
        let mut first = connection();
        head::scan(head, first.limit, &mut first.indices).unwrap().expect("a whole head");
        assert_eq!(first.indices.len(), 2);
        let allocation = first.indices.as_ptr();
        drop(first);
        let spare = SPARE_LINES.take();
        assert_eq!(spare.as_ptr(), allocation);
        assert!(spare.is_empty());
        SPARE_LINES.set(spare);

        // Where the thread's spare is, without taking it.
        let kept = || {
            SPARE_LINES.with(|spare| {
                let kept = spare.take();
                let at = (kept.capacity(), kept.as_ptr());
                spare.set(kept);
                at
            })
        };
        // A connection that noted no lines leaves the spare when it closes.
        drop(connection());
        assert_eq!(kept().1, allocation);
        // A head refused before its lines are noted, and one with no lines, leave the spare.
        let mut next = connection();
        assert!(matches!(
            head::scan(b"GET / HTTP/1.1\r\nHost localhost\r\n\r\n", next.limit, &mut next.indices),
            Err(Refusal::Bad)
        ));
        head::scan(b"GET / HTTP/1.1\r\n\r\n", next.limit, &mut next.indices).unwrap().expect("a whole head");
        assert_eq!(next.indices.capacity(), 0);
        assert_eq!(kept().1, allocation);
        head::scan(head, next.limit, &mut next.indices).unwrap().expect("a whole head");
        assert_eq!(next.indices.as_ptr(), allocation, "the spare is lent");
        assert_eq!(kept().0, 0);
        // One made while the spare is lent is kept when its connection closes, and the lent one
        // then takes its place.
        let mut other = connection();
        head::scan(head, other.limit, &mut other.indices).unwrap().expect("a whole head");
        let made = other.indices.as_ptr();
        drop(other);
        assert_eq!(kept().1, made);
        drop(std::mem::replace(&mut next.indices, LinePlaces(Vec::with_capacity(LINES_KEPT + 1))));
        assert_eq!(kept().1, allocation);
        drop(next);
        assert_eq!(kept().1, allocation, "a list with more room is freed");
        drop(SPARE_LINES.take());

        // A connection that drains before it closes gives its list back as the drain begins.
        let mut draining = connection();
        head::scan(head, draining.limit, &mut draining.indices).unwrap().expect("a whole head");
        let list = draining.indices.as_ptr();
        let _ = draining.start_drain(0);
        assert_eq!(kept().1, list, "the drain gives the list back");
        drop(draining);
        assert_eq!(kept().1, list);
        drop(SPARE_LINES.take());
    }

    /// A connection that waits keeps its buffers; once it has waited past the clock's mark
    /// ([`Conn::give_back`]) with nothing unread and nothing unsent, it frees its read buffer and
    /// its buffer of answers, and makes them again for its next request. A request that still holds
    /// a part of the read buffer keeps that part as it came, and a buffer with part of a head in it
    /// stays.
    #[tokio::test]
    async fn a_connection_idle_past_the_mark_frees_its_buffers() {
        FREED.set((0, 0));
        drop(SPARE_OUT.take());
        let (io, mut client) = tokio::io::duplex(64 * 1024);
        let mut conn = Conn::new(io, 64 * 1024, None, true);
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let closing = AtomicBool::new(false);
        // A wait for a head, and with `marked`, the clock's mark found as it waits (as
        // `serve_with_readiness` finds it).
        let mut wait = |conn: &mut Conn<tokio::io::DuplexStream>, marked: bool| {
            let read = conn.poll_head(&mut cx, &closing, false);
            if read.is_pending() && marked {
                conn.give_back();
            }
            read
        };
        // Nothing has come: a wait keeps the buffer made for the first read, and past the mark it
        // is freed.
        assert!(wait(&mut conn, false).is_pending());
        assert_eq!(conn.inbox.room(), FIRST);
        assert_eq!(FREED.get(), (0, 0));
        assert!(wait(&mut conn, true).is_pending());
        assert_eq!(conn.inbox.room(), 0);
        assert_eq!(FREED.get(), (1, 0));
        // A head comes: it is read into a buffer made for it, and its request holds it while it is
        // answered.
        let head = b"GET / HTTP/1.1\r\nhost: a\r\n\r\n";
        tokio::io::AsyncWriteExt::write_all(&mut client, head).await.unwrap();
        assert!(matches!(wait(&mut conn, true), Poll::Ready(Ok(read)) if read == head.len()));
        assert_eq!(conn.inbox.data(), head);
        let request = conn.inbox.take_head(head.len());
        conn.lend();
        conn.out.extend_from_slice(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
        // The answer goes out and the connection waits: both buffers stay.
        assert!(wait(&mut conn, false).is_pending());
        assert_eq!((conn.inbox.room(), conn.out.capacity()), (FIRST - head.len(), OUT_FIRST));
        // Past the mark, while the request still holds its head, both are freed, and what the
        // request holds is as it came. The buffer of answers is not kept as the thread's spare.
        assert!(wait(&mut conn, true).is_pending());
        assert_eq!((conn.inbox.room(), conn.out.capacity()), (0, 0));
        assert_eq!(FREED.get(), (2, 1));
        assert_eq!(&request[..], head);
        assert_eq!(SPARE_OUT.take().capacity(), 0);
        // The next head and answer make them again.
        tokio::io::AsyncWriteExt::write_all(&mut client, head).await.unwrap();
        assert!(matches!(wait(&mut conn, false), Poll::Ready(Ok(read)) if read == head.len()));
        let next = conn.inbox.take_head(head.len());
        assert_eq!((&request[..], &next[..]), (&head[..], &head[..]));
        drop((request, next));
        conn.lend();
        assert_eq!(conn.out.capacity(), OUT_FIRST);
        conn.out.clear();
        // Part of a head stays where it is while the connection waits for the rest, past the mark
        // too; the empty buffer of answers is freed.
        tokio::io::AsyncWriteExt::write_all(&mut client, b"GET / HT").await.unwrap();
        assert!(matches!(wait(&mut conn, false), Poll::Ready(Ok(8))));
        assert!(wait(&mut conn, true).is_pending());
        assert_eq!(conn.inbox.data(), b"GET / HT");
        assert_eq!(FREED.get(), (2, 2));
    }

    /// Whether [`Conn::request`] gave the body of `sent`, a whole head and what came with it,
    /// through a feed, and the first frame the app is given of it.
    async fn fed(sent: &str) -> (bool, Bytes) {
        let (io, _client) = tokio::io::duplex(64);
        let mut conn = Conn::new(io, 64 * 1024, None, true);
        conn.inbox = Inbox::holding(sent.as_bytes());
        let scanned = head::scan(conn.inbox.data(), conn.limit, &mut conn.indices).unwrap().expect("a whole head");
        let bytes = conn.inbox.take(scanned.len);
        let mut said = None;
        let mut made = head::build_mapped(bytes.clone(), scanned, &conn.indices, &mut None, &mut said).unwrap();
        made.offer(&mut conn.switch, false);
        let before = FEEDS.get();
        let request = conn.request(made.parts, said.expect("a body"), bytes.len());
        let fed = FEEDS.get() > before;
        let first = if said.is_some_and(|said| said.expects) {
            Bytes::new()
        } else {
            let frame = http_body_util::BodyExt::frame(&mut request.into_body()).await;
            frame.expect("a frame").unwrap().into_data().unwrap()
        };
        (fed, first)
    }

    /// A fixed-length body that came whole with its head is given as one frame without a feed;
    /// one a byte short, one whose client waits to be told to send it, and one of a request that
    /// may switch protocols (`Upgrade`, `CONNECT`) are given through the feed.
    #[tokio::test]
    async fn a_body_that_came_whole_with_its_head_needs_no_feed() {
        const HOST: &str = "host: localhost\r\n";
        let whole = format!("POST / HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello");
        assert_eq!(fed(&whole).await, (false, Bytes::from_static(b"hello")), "a whole body");
        let short = format!("POST / HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhell");
        assert_eq!(fed(&short).await, (true, Bytes::from_static(b"hell")), "a byte short");
        let cases = [
            ("expects", format!("POST / HTTP/1.1\r\n{HOST}content-length: 5\r\nexpect: 100-continue\r\n\r\nhello")),
            (
                "upgrade",
                format!("POST / HTTP/1.1\r\n{HOST}upgrade: echo\r\nconnection: upgrade\r\ncontent-length: 5\r\n\r\nhello"),
            ),
            ("connect", format!("CONNECT localhost:443 HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello")),
        ];
        for (name, sent) in cases {
            assert!(fed(&sent).await.0, "{name}: a whole body stays on the feed");
        }
    }
}
