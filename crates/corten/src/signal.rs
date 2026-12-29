//! [`Signal`]: when the work for a request should stop, like the browser's `AbortSignal`.
//!
//! Work a handler awaits needs none of this to stop: when the request ends early (the client went
//! away, or the deadline in [`crate::App::deadline`] passed) Rust drops the handler's future and
//! everything it was awaiting. The signal is for work that drop cannot reach: tasks the handler
//! spawned, a blocking thread, a query running on another server, a loop over a long stream. A drop
//! also cannot run async cleanup, so work that must end a certain way (release a lease it claimed)
//! goes in [`Signal::finish`].
//!
//! ```
//! use corten::Signal;
//!
//! async fn search(signal: Signal) -> String {
//!     // A blocking thread is not dropped with the handler, so it checks the signal.
//!     let scan = tokio::task::spawn_blocking(move || {
//!         for _shard in 0..64 {
//!             if signal.is_aborted() {
//!                 return None;
//!             }
//!             // ... scan one shard
//!         }
//!         Some("found".to_string())
//!     });
//!     scan.await.ok().flatten().unwrap_or_default()
//! }
//! ```

use std::{
    pin::{pin, Pin},
    sync::{
        atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, AtomicUsize, Ordering},
        Arc,
    },
    task::{Context, Poll},
};

use crate::body::Body;
use crate::extract::FromRequestParts;
use crate::response::Response;
use bytes::Bytes;
use http::request::Parts;
use http_body::Body as HttpBody;
use http_body::{Frame, SizeHint};
use tokio::sync::Notify;

/// Begins the shutdown of the task whose signal [`Signal::task`] made with it: what `serve` does
/// to a task's signal on Ctrl-C or `SIGTERM`, for a test. It aborts that one signal; the app's
/// own shutdown is [`crate::shutdown`].
///
/// Only a signal made with it can be aborted: a request's signal, or one a test has, cannot.
///
/// ```compile_fail,E0423
/// fn stop(signal: corten::Signal) {
///     corten::Shutdown(signal).begin();
/// }
/// ```
///
/// ```compile_fail,E0624
/// fn stop(signal: corten::Signal) {
///     signal.abort(corten::Abort::Shutdown);
/// }
/// ```
pub struct Shutdown(Signal);

impl Shutdown {
    /// Aborts the task's signal with [`Abort::Shutdown`].
    pub fn begin(self) {
        self.0.abort(Abort::Shutdown);
    }
}

/// Why a request's [`Signal`] aborted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abort {
    /// The whole response was sent (for a stream, its last event). Work started for the request
    /// ends with it, so a spawned task cannot outlive the request by accident; work meant to
    /// outlive it is a task of the app's ([`crate::App::task`]), which has a signal of its own.
    /// Work the handler must finish ([`Signal::finish`]) has a signal of its own, which this reason
    /// reaches only if the handler stops awaiting the work (a timeout around it) and answers first.
    Responded,
    /// The client went away before the response was sent: it closed the connection, cancelled the
    /// fetch, or left a stream. A read or write error ends the
    /// connection. A clean read-side EOF may be a half-close and does not itself cancel the
    /// answer, except a live feed's, a [`crate::live_watch`] stream's or that of a stream marked
    /// with [`crate::http::Body::ends_with_client`]. On plain TCP on Linux, an HTTP/1.1 handler
    /// still waiting behind it with nothing written has an interim `100 Continue` sent ahead of
    /// its answer, and a client that closed its socket answers that with a reset, which ends with
    /// this reason about a round trip later. Otherwise a quiet wait after the EOF, or after an
    /// abandoned upload's discard limit, ends with this reason after
    /// [`crate::App::send_timeout`], or 60 seconds when that is `None`, and a client whose
    /// answer had not started is sent a 503.
    Disconnected,
    /// The handler ran past the app's deadline ([`crate::App::deadline`]) and the client got 503,
    /// or 408 when the handler was waiting for the client to send the body (413 while a body over
    /// its limit was read past).
    Deadline,
    /// The app is shutting down: the reason a task's signal aborts ([`crate::App::task`]), the
    /// signal of work a handler finishes ([`Signal::finish`]) and the signal a protocol switch's or
    /// a CONNECT tunnel's callback gets; a request's never does. The callback's signal aborts
    /// with it at the first of three: the process's shutdown ([`crate::shutdown_signal`]); the
    /// stop of the server that accepted its connection, where that is another (the `stop` a
    /// [`crate::Server`] was given with the app or its router); or the end of that server's
    /// serving future, dropped while the process goes on (a `tokio::select!` or a timeout
    /// around [`crate::serve`]).
    Shutdown,
}

/// Aborts once, when the request's work should stop, and says why ([`Abort`]). Cloning is cheap
/// (one shared allocation per request). Take it as an extractor, `signal: Signal`, or from
/// [`crate::Req::signal`]. The extractor rejects with a 500 without a request signal carrying
/// the deadline stage's context; a task signal or `Signal::default()` is not a substitute.
#[derive(Clone)]
pub struct Signal(Arc<Inner>);

impl Default for Signal {
    /// A signal of its own, which never aborts. Made where a staged route's extractors and handler
    /// run, it is tied to the request's signal: a request or parts the handler gives it
    /// and moves to a task still mark the answer through a caller read made there (#3106).
    #[inline]
    fn default() -> Self {
        let signal = Signal::untied();
        taken(&signal);
        signal
    }
}

/// Carries privacy marks from a rebuilt request with no `Signal` back to the middleware chain.
/// It is not stage context and cannot satisfy an extractor that needs the request's signal.
#[derive(Clone)]
pub(crate) struct Detached(pub(crate) Signal);

/// A value of the app's own provided for the request ([`Signal::provide`]), kept among the
/// request's lookups ([`Inner::found`]) as itself, not in a lookup's cell, and under a type of
/// Corten's own, so it is never taken for one of them.
struct Provided<T>(std::sync::Mutex<Option<T>>);

type ErasedCell = Arc<dyn std::any::Any + Send + Sync>;

/// Values kept by a request: the first stays in the mutex inline, and the second moves both to a
/// list. The enum is niche-packed to the size of its `Many` vector on 64-bit targets.
///
/// A handed-off connection's signal keeps its server's stop here in place ([`Kept::Stop`]), so
/// a handoff allocates nothing for it. It is no cell: a lookup sees none, and the first value
/// the callback's own code keeps moves the stop into the list, as a [`ServerStop`].
#[derive(Default)]
enum Kept {
    #[default]
    Empty,
    One(ErasedCell),
    Many(Vec<ErasedCell>),
    Stop(StopKept),
}

/// A server's stop kept in place. Its receiver is let go out of line, so that the code that
/// drops a request's values, which never hold one, gains a test and no more. That code is one
/// every request runs: with this variant it is a call where it was laid out in its caller,
/// 8 to 10 instructions a request (counted: `get` 11,950 to 11,959).
struct StopKept(Option<StopWatch>);

impl Drop for StopKept {
    #[inline]
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            let_go(stop);
        }
    }
}

#[cold]
#[inline(never)]
fn let_go(stop: StopWatch) {
    drop(stop);
}

impl Kept {
    fn cells(&self) -> &[ErasedCell] {
        match self {
            Self::Empty | Self::Stop(_) => &[],
            Self::One(cell) => std::slice::from_ref(cell),
            Self::Many(cells) => cells,
        }
    }

    fn cells_mut(&mut self) -> &mut [ErasedCell] {
        match self {
            Self::Empty | Self::Stop(_) => &mut [],
            Self::One(cell) => std::slice::from_mut(cell),
            Self::Many(cells) => cells,
        }
    }

    fn find<T: Send + Sync + 'static>(&self) -> Option<Arc<tokio::sync::OnceCell<T>>> {
        if let Some(cell) = self.cells().iter().find(|cell| cell.is::<tokio::sync::OnceCell<T>>()) {
            return Some(cell.clone().downcast().expect("checked above"));
        }
        None
    }

    fn remove(&mut self, at: usize) -> ErasedCell {
        match std::mem::take(self) {
            Self::Empty => panic!("cannot remove from empty kept values"),
            Self::Stop(_) => panic!("a server's stop is not a kept value"),
            Self::One(cell) => {
                assert_eq!(at, 0);
                cell
            }
            Self::Many(mut cells) => {
                let removed = cells.swap_remove(at);
                *self = match cells.len() {
                    0 => Self::Empty,
                    1 => Self::One(cells.pop().expect("length checked")),
                    _ => Self::Many(cells),
                };
                removed
            }
        }
    }

    fn push(&mut self, cell: ErasedCell) {
        let kept = std::mem::take(self);
        *self = match kept {
            Self::Empty => Self::One(cell),
            Self::One(first) => Self::Many(vec![first, cell]),
            Self::Stop(mut stop) => match stop.0.take() {
                Some(stop) => Self::Many(vec![Arc::new(ServerStop::Watched(stop)), cell]),
                None => Self::One(cell),
            },
            Self::Many(mut cells) => {
                cells.push(cell);
                Self::Many(cells)
            }
        };
    }
}

/// [`Inner::locale`]: the handler chose it.
const CHOSEN: u16 = 0x8000;
/// [`Inner::locale`]: the index plus one.
const LOCALE_INDEX: u16 = 0x7fff;

/// A handed-off connection has private signal state, and nothing aborts it but the two stops it
/// reads where they are kept: the process's drain ([`DRAIN_REASON`]) and its own server's stop
/// ([`Kept::Stop`], where the signal keeps its values).
const HANDED_OFF: u8 = 5;

type StopWatch = crate::app::ClosingWatch;

/// The stop of the server that accepted a handed-off connection, as the connection's task hears
/// of it: a closing sent when the server's `stop` future resolves, or the channel closed when
/// its serving future is dropped without one. Kept by the handed-off [`Signal`] where it keeps
/// its values ([`Inner::found`]): in place ([`Kept::Stop`]), or among them under this type of
/// Corten's own once the callback keeps one, so a request's signal is no larger for it and a
/// lookup of the callback's is never taken for it.
pub(crate) enum ServerStop {
    /// The server was stopping when it took the connection (`crate::app::OwnHttp1::closes`):
    /// such a connection is told of the stop only at the grace, and its work at once.
    Begun,
    /// A receiver that has not seen the stop: the connection that hands it over says so, and
    /// hands over [`ServerStop::Begun`] where its task had heard the stop (`Offered::stopping`),
    /// so the signal reads whether the receiver's value changed and never the value.
    Watched(StopWatch),
}

/// Whether the stop a receiver hears has begun: the channel's value changed since the receiver
/// was made (a closing is the one value a server sends), or the server is gone. One load of the
/// channel's version, and no write: reading the value took the channel's lock, and cloning the
/// receiver to read it wrote the channel's counters, both shared by every socket its server
/// handed off. Measured in the library, an optimized build, tunnels one `App` handed off with
/// a thread checking each: 10.3 to 10.5 ns a check with one thread and 10.1 to 11.6 ns with
/// eight, where the form that cloned was 26.7 to 26.8 ns and 398 to 422 ns.
fn begun(stop: &StopWatch) -> bool {
    stop.has_changed().unwrap_or(true)
}

static DRAIN_REASON: AtomicU8 = AtomicU8::new(0);
static DRAIN_WAKE: Notify = Notify::const_new();

pub(crate) fn drain() {
    DRAIN_REASON.store(Abort::Shutdown as u8 + 1, Ordering::Release);
    DRAIN_WAKE.notify_waiters();
}

pub(crate) fn draining() -> impl std::future::Future<Output = Abort> {
    Signal::wait(&DRAIN_REASON, &DRAIN_WAKE)
}

#[derive(Default)]
struct Inner {
    /// 0 while running, else an [`Abort`] + 1; [`HANDED_OFF`] for a handed-off connection's.
    reason: AtomicU8,
    notify: Notify,
    /// Something read who is asking ([`crate::Caller`]), so the answer is theirs alone.
    personal: AtomicBool,
    /// The hashes of the callers it read, mixed: part of the page's key, so a page for someone
    /// else (after signing in or out) is loaded in full.
    callers: AtomicU64,
    /// The app's error page is answering it.
    error_page: AtomicBool,
    /// Something negotiated the request's locale from its `Accept-Language` (`req.t()`,
    /// `req.lang()`), so the answer's `Vary` names the header (`crate::page::vary_on_language`).
    asked_language: AtomicBool,
    /// For a request that may change what its path shows, in an app that keeps pages: which of
    /// the store's counts of writes is its path's, plus one, or [`WROTE_EARLY`] for one that
    /// found no counts (`crate::kept`).
    write: AtomicUsize,
    /// Its answer is `Public`, the same for everyone: written as for a visitor whose zone is not
    /// known, its live part's fragments too. A debug build keeps it without `zones` as well, to
    /// say so when such an answer reads a value provided for the request ([`Signal::provide`]).
    #[cfg(any(feature = "zones", debug_assertions))]
    for_everyone: AtomicBool,
    /// With [`crate::App::client_zone`]: the zone the browser reported, read from its cookie once
    /// for the request, for its page and its live part's fragments alike.
    #[cfg(feature = "zones")]
    zone: Option<crate::client::ZoneName>,
    /// What the request's answer drew ([`NOTICE_DRAWN`], [`KEY_DRAWN`]): one byte for both, so
    /// the signal stays the size it was. Without `zones` its one- and two-byte fields fill one
    /// word exactly (eight bytes beside fields of eight), so a byte of the key's own would make
    /// every request's signal eight bytes larger. Each is set with an `or`, as nothing orders
    /// the two: a render sets either on whatever task renders with a clone of the request, and
    /// the route's answer sets the key on whatever thread a middleware polled it
    /// (`middleware::Keyed`), so a plain store of one bit could clear the other.
    drawn: AtomicU8,
    /// The request's locale: its index in the app's locales plus one (0 until it is known), with
    /// `CHOSEN` set when the handler chose it from the URL ([`crate::Req::set_locale`]) rather
    /// than `Accept-Language`, which is then negotiated once per request.
    locale: AtomicU16,
    /// The locales something read (`req.t()`, `req.lang()`), by their tags: `set_locale` to
    /// another is too late.
    #[cfg(debug_assertions)]
    locale_read: std::sync::Mutex<Vec<&'static str>>,
    /// The first callers marked, so one marked again (a rule that holds only the caller it is
    /// over, the error page's [`crate::ClientIp`] looked up again) is not mixed in twice.
    marked: [AtomicU64; 4],
    /// Values kept for the request: a caller type's lookup ([`crate::Caller`]), its handler, its
    /// middleware, a caller type that is a rule over another and its error page share one, as do
    /// Corten's other per-request values. The first stays inline; a second moves both into a list.
    found: std::sync::Mutex<Kept>,
    /// The app's, for a request it serves: carried here rather than as a request extension of
    /// its own, so the request's extensions stay within their first allocation.
    shared: Option<Arc<crate::page::Shared>>,
    /// The body limit of the request's app, area or API ([`crate::App::body_limit`]), here for
    /// the same reason: the limit XOR the default, so a signal made without one (`Default`, 0)
    /// has the default and every limit, 0 too, is kept.
    body_limit: usize,
    /// A write's whole-page decision ([`WHOLE`]), or a request to recheck after middleware
    /// ([`RECHECK_WHOLE`]). When the app has layout reads, it is filled after it answers (#1370):
    /// [`LATE`] marks eligibility and [`EARLY_CLOSED`] stops new head captures at cleanup. A byte, in the
    /// padding beside the others; its deadline is not kept here (`crate::layout::LateWrite`), as
    /// any more would make every request's signal a larger allocation.
    late: AtomicU8,
}

/// In [`Signal`]'s `write`: a write that began before the app counted writes by path. No path
/// has this count, of which there are far fewer.
const WROTE_EARLY: usize = usize::MAX;

/// [`Inner::drawn`]: the page rendered the request's notice ([`crate::Req::notice`]), so a
/// navigation's answer does not send it to the runtime as well.
const NOTICE_DRAWN: u8 = 1;
/// [`Inner::drawn`]: the answer holds a form's new submit key, drawn for this request: no cache
/// may give it to another visitor ([`Signal::mark_key_drawn`]).
const KEY_DRAWN: u8 = 2;
/// [`Inner::drawn`]: the stages' signal has signals of `Req`s tied to it ([`Tied`]), read before
/// the answer is settled ([`Signal::gather`]).
const TIED: u8 = 4;
/// [`Inner::drawn`]: the PWA's offline page answers the request ([`Signal::draw_for_no_one`]).
const FOR_NO_ONE: u8 = 8;

/// The signals of `Req`s a route made with another signal than the stages' ([`taken`]), kept on
/// the stages' signal (in [`Inner::found`], so it is no larger) for as long as that signal lives:
/// until the response body ends, or longer while the app holds a clone. They are read when the
/// answer is settled; the list is bounded by the request's own `Req`s.
#[derive(Default)]
struct Tied(std::sync::Mutex<Vec<Signal>>);

/// [`SEEN`]: a form's new submit key was drawn (`form::SubmitField`), whatever request's signal
/// the render had, or none.
const SAW_KEY: u8 = 1;
/// [`SEEN`]: something read who is asking ([`Signal::mark_personal`], [`Signal::mark_caller`]).
const SAW_PERSONAL: u8 = 2;
/// [`SEEN`]: a locale was negotiated from `Accept-Language` ([`Signal::ask_language`]).
const SAW_LANGUAGE: u8 = 4;
/// [`SEEN`]: a `Req` was made of a request whose signal is not the stages' ([`taken`]), and waits
/// in [`TAKEN`] to be tied to theirs.
const SAW_TAKEN: u8 = 8;

std::thread_local! {
    /// The marks that decide how an answer is cached ([`SAW_KEY`], [`SAW_PERSONAL`],
    /// [`SAW_LANGUAGE`]) made on this thread, of whatever signal. A signal travels in the
    /// request's extensions, which an extractor of the app's own, or a handler that takes the
    /// whole request and makes a `Req` of it, can replace (#2205); which thread a mark was made
    /// on it cannot change. Read only by [`Custody`] (for a route's poll, or the error page's,
    /// [`InCustody`]), which clears it first, so a mark left by anything else (an app's
    /// middleware, another request) is never counted for a route.
    static SEEN: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// The address of the stages' signal while [`Custody`] holds a poll of their route on this
    /// thread, else 0: what a `Req` made in the poll compares its signal with ([`taken`]). An
    /// address, never read through, so nothing outlives the poll.
    static STAGES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The signals of `Req`s made in a poll in custody that are not the stages', each with the
    /// stages' address, until the poll ends and ties them to that signal ([`Signal::tie`]). Empty
    /// for the usual request, and not touched by it.
    static TAKEN: std::cell::RefCell<Vec<(usize, Signal)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes `mark` on this thread ([`SEEN`]).
#[inline]
fn saw(mark: u8) {
    SEEN.with(|seen| seen.set(seen.get() | mark));
}

/// A form's new submit key was drawn on this thread ([`SEEN`]), for whichever request.
#[inline]
pub(crate) fn saw_key() {
    saw(SAW_KEY);
}

/// A [`crate::Caller`] or [`crate::ConnectionInfo`] read with no signal to mark: noted on this
/// thread ([`SEEN`]), so the answer is still private. If middleware rebuilt the request without
/// a signal, mark its separate carrier ([`Detached`]) instead, so the read reaches the answer
/// even from a task the handler moved the request to (#3106).
#[cold]
#[inline(never)]
pub(crate) fn saw_personal(extensions: &http::Extensions) {
    match extensions.get::<Detached>() {
        Some(Detached(signal)) => signal.mark_personal(),
        None => saw(SAW_PERSONAL),
    }
}

/// A `Req` was made of a request whose signal is `signal`. In a poll in custody ([`Custody`]), one
/// carrying the scope's context but not the stages' own (an extractor of the app's own replaced
/// it, or the handler made the `Req` from the whole request with another) is tied to theirs as the poll ends, so what
/// marks it later, where the handler moved the `Req` (a task it spawned and awaited, a blocking
/// task), reaches them before they settle the answer ([`Signal::gather`]).
#[inline]
pub(crate) fn taken(signal: &Signal) {
    let stages = STAGES.get();
    if stages != 0 && stages != Arc::as_ptr(&signal.0).addr() {
        take(stages, signal);
    }
}

#[cold]
#[inline(never)]
fn take(stages: usize, signal: &Signal) {
    TAKEN.with_borrow_mut(|taken| {
        // A signal made in the poll ([`Signal::default`]) is taken again by each `Req` made of it.
        if !taken.iter().any(|(at, kept)| *at == stages && kept.is(signal)) {
            taken.push((stages, signal.clone()));
        }
    });
    saw(SAW_TAKEN);
}

/// One poll of a staged route's work, at the end of the stages' chain (`middleware::Keyed`): what
/// that poll marked on its thread ([`SEEN`]), of any signal, is marked on the signal the stages
/// hold, by reference, whatever thread the poll ran on, as this is dropped. So a key drawn, a
/// caller read or a locale negotiated through a `Req` whose signal an extractor or the handler
/// replaced still reaches the stages, and the answer goes out as if it had been marked on theirs.
/// A route's extractors and handler run inside these polls, and the app's error page inside
/// polls of its own ([`InCustody`]). A `Req` made in one with another signal, and a signal made
/// in one ([`Signal::default`]), is tied to the stages' ([`taken`]), so a mark made on it outside
/// the polls (by a task the handler moved it to) reaches them too; any other mark made outside
/// them (with no `Req`, or through a signal made outside the polls) is not seen, as the handler's watch does not see a key
/// drawn there (`form::KeyWatch`). Before the poll the thread's marks are cleared, and after it
/// (also when it unwinds) they are left set where they were before or the poll made them, so a
/// route polled inside another's (a handler that answers a request of another app in process)
/// marks the outer one too: an answer made private that could have been shared, never the other
/// way round.
#[must_use = "the thread's marks are put back where this is dropped"]
pub(crate) struct Custody<'a> {
    stages: &'a Signal,
    before: u8,
    /// [`STAGES`] before this poll: an outer route's, or 0.
    outer: usize,
    /// The marks are the thread's, so this is not `Send`.
    thread: std::marker::PhantomData<*const ()>,
}

impl<'a> Custody<'a> {
    #[inline(always)]
    pub(crate) fn start(stages: &'a Signal) -> Self {
        Custody {
            stages,
            before: SEEN.replace(0),
            outer: STAGES.replace(Arc::as_ptr(&stages.0).addr()),
            thread: std::marker::PhantomData,
        }
    }
}

impl Drop for Custody<'_> {
    /// Marks the stages' signal with what the poll noted: nothing, for the usual poll.
    #[inline(always)]
    fn drop(&mut self) {
        let seen = SEEN.get();
        if seen != 0 {
            self.stages.in_custody(seen);
        }
        STAGES.set(self.outer);
        if self.before != 0 {
            saw(self.before);
        }
    }
}

pin_project_lite::pin_project! {
    /// Work polled in custody of a request's signal ([`Custody`]) after its route has answered: the
    /// app's error page (`page::error_page_fn`), whose extractors and handler see the request
    /// again. What it marks on any signal, or with none (an extractor of the app's own that
    /// replaced or took the request's, #3106), reaches the request's signal, which the stages read
    /// as they settle the answer, and a `Req` or signal it made with another is tied to the
    /// request's and gathered as it ends. Without a signal (a bare router's error page in a test)
    /// it polls the work alone.
    pub(crate) struct InCustody<F> {
        #[pin]
        work: F,
        stages: Option<Signal>,
    }
}

impl<F> InCustody<F> {
    pub(crate) fn new(work: F, stages: Option<Signal>) -> Self {
        InCustody { work, stages }
    }
}

impl<F: std::future::Future> std::future::Future for InCustody<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.project();
        let Some(stages) = this.stages.as_ref() else {
            return this.work.poll(cx);
        };
        let custody = Custody::start(stages);
        let polled = this.work.poll(cx);
        drop(custody);
        if polled.is_ready() {
            stages.gather();
        }
        polled
    }
}

/// [`Inner::late`]: a write eligible for late fill, so a whole page the app's or an area's
/// middleware makes with `Req` carries the head it was made with.
const LATE: u8 = 1;
/// [`Inner::late`]: the slot cannot accept more heads, even from a detached extractor.
const EARLY_CLOSED: u8 = 2;
/// [`Inner::late`], beside the others: a `Req` kept a head on the signal
/// ([`EarlyHeads`]), to be let go when the write is answered.
const EARLY_KEPT: u8 = 4;
/// [`Inner::late`]: the runtime draws its own page whole, with or without layout reads.
const WHOLE: u8 = 8;
/// [`Inner::late`]: middleware can change the preference, so use the current request's headers.
const RECHECK_WHOLE: u8 = 16;

type EarlyHeads = Vec<Arc<http::request::Parts>>;

impl Signal {
    /// A request's signal in an app.
    pub(crate) fn for_app(shared: Arc<crate::page::Shared>, body_limit: usize) -> Signal {
        let body_limit = body_limit ^ crate::extract::BODY_LIMIT;
        Signal(Arc::new(Inner { shared: Some(shared), body_limit, ..Inner::default() }))
    }

    /// The most of the request's body the readers take ([`crate::App::body_limit`]).
    #[inline]
    pub(crate) fn body_limit(&self) -> usize {
        self.0.body_limit ^ crate::extract::BODY_LIMIT
    }

    /// A signal of Corten's own (a write's, an upgraded connection's, one made for a rebuilt
    /// request), tied to no route's: [`Signal::default`] ties one made in a route's poll.
    pub(crate) fn untied() -> Signal {
        Signal(Arc::default())
    }

    /// A staged context with the given limit for a reader tested outside `App`.
    #[cfg(test)]
    pub(crate) fn with_body_limit(limit: usize) -> Signal {
        use crate::page::{default_error_page, error_page_fn, Shared};
        static SHARED: std::sync::LazyLock<Arc<Shared>> =
            std::sync::LazyLock::new(|| Arc::new(Shared::new(error_page_fn(default_error_page, ()), None, String::new())));
        Signal::for_app(SHARED.clone(), limit)
    }

    /// A request's signal in an app that learns its visitors' zones, with the one the browser
    /// reported.
    #[cfg(feature = "zones")]
    pub(crate) fn for_app_in(
        shared: Arc<crate::page::Shared>,
        zone: Option<crate::client::ZoneName>,
        body_limit: usize,
    ) -> Signal {
        let body_limit = body_limit ^ crate::extract::BODY_LIMIT;
        Signal(Arc::new(Inner { shared: Some(shared), zone, body_limit, ..Inner::default() }))
    }

    /// A task's signal and the handle that begins its shutdown, for a test of an app's task: the
    /// signal [`crate::App::task`] gives aborts with [`Abort::Shutdown`] when `serve` begins to stop,
    /// and this does the same when the test calls [`Shutdown::begin`], so the task's shutdown path
    /// (a job released, a loop that returns at once) is tested as it runs. `app.router()` starts no
    /// tasks, so a test runs the task's function itself. Only a signal made here can be aborted: a
    /// request's is the app's alone.
    ///
    /// ```
    /// use corten::{Abort, Signal};
    /// use std::time::Duration;
    ///
    /// /// Polls every 10 s; a poll is a step that takes 6 s and stops at the signal.
    /// async fn poll(signal: Signal) -> &'static str {
    ///     loop {
    ///         tokio::select! {
    ///             biased;
    ///             _ = signal.aborted() => return "stopped while idle",
    ///             _ = corten::time::sleep(Duration::from_secs(10)) => {}
    ///         }
    ///         tokio::select! {
    ///             biased;
    ///             _ = signal.aborted() => return "stopped mid-step",
    ///             _ = corten::time::sleep(Duration::from_secs(6)) => {}
    ///         }
    ///     }
    /// }
    ///
    /// # tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap().block_on(async {
    /// let (signal, shutdown) = Signal::task();
    /// let task = tokio::spawn(poll(signal.clone()));
    /// corten::time::sleep(Duration::from_secs(12)).await; // 2 s into the first step
    /// let at = corten::time::Instant::now();
    /// shutdown.begin();
    /// assert_eq!(task.await.unwrap(), "stopped mid-step");
    /// assert_eq!((at.elapsed(), signal.reason()), (Duration::ZERO, Some(Abort::Shutdown)));
    /// # });
    /// ```
    pub fn task() -> (Signal, Shutdown) {
        let signal = Signal::untied();
        (signal.clone(), Shutdown(signal))
    }

    /// The signal of work a connection is handed off to, which aborts at the process's drain or
    /// at `stop`, its server's, and reads as aborted from the start where either has begun. The
    /// server's stop costs the handoff a move: no allocation, lock or shared counter, and no
    /// task or subscription. The handoff does not ask whether the stop has begun; the signal
    /// reads it when the work asks and waits on it only while code waits
    /// ([`Signal::aborted`]), with one allocation for each such wait.
    #[inline]
    pub(crate) fn handoff(stop: ServerStop) -> Self {
        let stop = match stop {
            ServerStop::Begun => {
                return Self(Arc::new(Inner { reason: AtomicU8::new(Abort::Shutdown as u8 + 1), ..Inner::default() }))
            }
            ServerStop::Watched(stop) => stop,
        };
        let mut inner = Inner { reason: AtomicU8::new(HANDED_OFF), ..Inner::default() };
        let found = inner.found.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
        // What it replaces keeps nothing, so there is nothing to drop, and dropping it is a call.
        std::mem::forget(std::mem::replace(found, Kept::Stop(StopKept(Some(stop)))));
        Self(Arc::new(inner))
    }

    /// A handed-off signal's server's stop: whether it has begun, and a receiver to wait on.
    #[cold]
    fn server_stop(&self) -> (bool, Option<StopWatch>) {
        let found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let stop = match &*found {
            Kept::Stop(stop) => stop.0.as_ref(),
            kept => kept.cells().iter().find_map(|kept| match kept.downcast_ref::<ServerStop>() {
                Some(ServerStop::Watched(stop)) => Some(stop),
                _ => None,
            }),
        };
        match stop {
            Some(stop) if begun(stop) => (true, None),
            Some(stop) => (false, Some(stop.clone())),
            None => (false, None),
        }
    }

    /// The deadline stage's signal, not a task's or a caller-supplied default.
    #[inline]
    pub(crate) fn staged(extensions: &http::Extensions) -> Option<&Self> {
        extensions.get::<Self>().filter(|signal| signal.shared().is_some())
    }

    /// The app's shared state, for a request an app serves.
    pub(crate) fn shared(&self) -> Option<&Arc<crate::page::Shared>> {
        self.0.shared.as_ref()
    }

    /// The runtime draws the write's own page whole (`page::render_errors`). A late-filled page
    /// made with `Req` also writes its places for layout reads.
    pub(crate) fn mark_whole(&self, late: bool) {
        self.0.late.store(if late { WHOLE | LATE } else { WHOLE }, Ordering::Relaxed);
    }

    pub(crate) fn recheck_whole(&self, late: bool) {
        self.0.late.store(if late { RECHECK_WHOLE | LATE } else { RECHECK_WHOLE }, Ordering::Relaxed);
    }

    /// For an action write: use the staged decision unless middleware could change it.
    pub(crate) fn draws_whole(&self, headers: &http::HeaderMap) -> bool {
        let flags = self.0.late.load(Ordering::Relaxed);
        if flags & RECHECK_WHOLE != 0 {
            crate::page::prefers_whole(headers)
        } else {
            flags & WHOLE != 0
        }
    }

    /// Late fill is available. The handler can choose to render a
    /// whole page regardless of the mode and preference it receives.
    pub(crate) fn fills_late(&self) -> bool {
        self.0.late.load(Ordering::Relaxed) & LATE != 0
    }

    /// A late write whose cleanup has not yet closed the slot.
    pub(crate) fn accepts_early_heads(&self) -> bool {
        self.0.late.load(Ordering::Relaxed) & (LATE | EARLY_CLOSED) == LATE
    }

    /// Keeps a head copied by `Req`, returning its number (from 1). Cloning
    /// extensions can run app code, so the copy is made before the lock and the mark is checked
    /// again here. If release follows this mark, it has to take the lock to remove the slot.
    pub(crate) fn keep_early_head(&self, head: http::request::Parts) -> u8 {
        let mut found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.0.late.fetch_or(EARLY_KEPT, Ordering::Relaxed) & EARLY_CLOSED != 0 {
            return 0;
        }
        let slot = match found.cells().iter().position(|kept| kept.is::<EarlyHeads>()) {
            Some(at) => &mut found.cells_mut()[at],
            None => {
                found.push(Arc::new(EarlyHeads::new()));
                found.cells_mut().last_mut().expect("just added")
            }
        };
        let heads = Arc::get_mut(slot).and_then(|slot| slot.downcast_mut::<EarlyHeads>()).expect("owned by the signal");
        // A request takes `Req` a few times at most; past 255 the last number is reused.
        if heads.len() < usize::from(u8::MAX) {
            heads.push(Arc::new(head));
        }
        heads.len() as u8
    }

    /// The early head numbered `at`, none for 0 or after release.
    pub(crate) fn early_head(&self, at: u8) -> Option<Arc<http::request::Parts>> {
        let at = usize::from(at).checked_sub(1)?;
        let found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        found.cells().iter().find_map(|kept| kept.downcast_ref::<EarlyHeads>())?.get(at).cloned()
    }

    /// Closes the slot before releasing the heads (which hold this signal in turn).
    pub(crate) fn release_early_heads(&self) {
        if self.0.late.fetch_or(EARLY_CLOSED, Ordering::Relaxed) & EARLY_KEPT != 0 {
            let mut found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            self.0.late.fetch_and(!EARLY_KEPT, Ordering::Relaxed);
            if let Some(at) = found.cells().iter().position(|kept| kept.is::<EarlyHeads>()) {
                let heads = found.remove(at);
                drop(found);
                drop(heads);
            }
        }
    }

    /// Whether the signal has aborted: a cheap check for a loop on a blocking thread. One load
    /// for a request's, a task's or finished work's signal. The signal a protocol switch's or a
    /// CONNECT tunnel's callback gets also takes a lock of its own, which no other socket
    /// shares, and loads its server's stop: about 10 ns (measured, an optimized build, with
    /// one thread and with eight on a signal each) where the one load is 1.2 to 1.6 ns. Threads
    /// that ask clones of one such signal at once take turns at its lock: 480 to 525 ns a check
    /// with eight threads in a tight loop, which is an upper bound.
    pub fn is_aborted(&self) -> bool {
        self.abort_code() != 0
    }

    /// Why it aborted, or `None` while the request is running.
    pub fn reason(&self) -> Option<Abort> {
        Self::decode_abort(self.abort_code())
    }

    fn abort_code(&self) -> u8 {
        let code = self.0.reason.load(Ordering::Acquire);
        if code == HANDED_OFF {
            self.handed_off_code()
        } else {
            code
        }
    }

    /// A handed-off signal's code: the process's drain, or its own server's stop.
    #[cold]
    fn handed_off_code(&self) -> u8 {
        match DRAIN_REASON.load(Ordering::Acquire) {
            0 if self.stop_begun() => Abort::Shutdown as u8 + 1,
            code => code,
        }
    }

    /// Whether a handed-off signal's server's stop has begun, for a check: read where the
    /// receiver is kept and never cloned, since a clone and its drop write counters every socket
    /// its server handed off shares ([`Signal::server_stop`], which a wait needs).
    fn stop_begun(&self) -> bool {
        let found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*found {
            Kept::Stop(stop) => stop.0.as_ref().is_some_and(begun),
            kept => kept
                .cells()
                .iter()
                .any(|kept| matches!(kept.downcast_ref::<ServerStop>(), Some(ServerStop::Watched(stop)) if begun(stop))),
        }
    }

    fn decode_abort(code: u8) -> Option<Abort> {
        match code {
            1 => Some(Abort::Responded),
            2 => Some(Abort::Disconnected),
            3 => Some(Abort::Deadline),
            4 => Some(Abort::Shutdown),
            _ => None,
        }
    }

    /// Resolves when the signal aborts (at once if it has), with the reason.
    ///
    /// The signal a protocol switch's or a CONNECT tunnel's callback gets waits on two things,
    /// the process's shutdown and its own server's stop, and each call here allocates once for
    /// them (a few hundred bytes). Work that waits in a loop makes the wait once and keeps it
    /// across the loop, as the example at [`crate::upgrade::Upgrade`] does; a new wait in every
    /// pass is an allocation for every message. Other signals' waits allocate nothing.
    ///
    /// The future is `Send` and `Sync` for every signal.
    pub async fn aborted(&self) -> Abort {
        if self.0.reason.load(Ordering::Relaxed) == HANDED_OFF {
            return match self.handed_off() {
                Some(wait) => wait.await,
                None => Abort::Shutdown,
            };
        }
        Self::wait(&self.0.reason, &self.0.notify).await
    }

    /// A handed-off signal's wait, or `None` where its server's stop has begun: for the
    /// process's drain or its own server's stop, whichever is first. A server gone without a
    /// stop closes the channel, which ends the wait as a closing does. In a box, an allocation
    /// for each wait of handed-off work: held in place, the two waits made the future of every
    /// wait on a signal, a handler's and a task's too, 344 bytes where it was 128 (a debug
    /// build, Linux on x86-64). The box is `Sync` as well as `Send`, as the wait in place was:
    /// the future of [`Signal::aborted`] holds it across its await.
    #[cold]
    fn handed_off(&self) -> Option<Pin<Box<dyn std::future::Future<Output = Abort> + Send + Sync>>> {
        let stop = match self.server_stop() {
            (true, _) => return None,
            (false, stop) => stop,
        };
        Some(Box::pin(async move {
            let drained = Self::wait(&DRAIN_REASON, &DRAIN_WAKE);
            match stop {
                None => drained.await,
                Some(mut stop) => tokio::select! {
                    biased;
                    abort = drained => abort,
                    _ = stop.wait_for(crate::app::Stop::is_begun) => Abort::Shutdown,
                },
            }
        }))
    }

    async fn wait(reason: &AtomicU8, wake: &Notify) -> Abort {
        let mut notified = pin!(wake.notified());
        // Registered before the check, so an abort between the two still wakes this future.
        notified.as_mut().enable();
        if let Some(abort) = Self::decode_abort(reason.load(Ordering::Acquire)) {
            return abort;
        }
        notified.await;
        Self::decode_abort(reason.load(Ordering::Acquire)).unwrap_or(Abort::Responded)
    }

    /// Runs `work` to its end even if the handler is dropped, and waits for it: what a handler
    /// claimed (a lease, a lock in another service, a reservation) is released when the client
    /// leaves or the deadline passes, which a drop cannot do. `work` gets a signal of its own that
    /// aborts when this one does (the client left, the deadline passed) or shutdown begins, so it
    /// can stop a slow step early and still run what follows it; [`crate::serve`] waits for it at
    /// shutdown (below).
    ///
    /// ```
    /// use corten::{prelude::*, Signal};
    ///
    /// # struct Gate;
    /// # impl Gate {
    /// #     async fn claim(&self) -> u32 { 7 }
    /// #     async fn release(&self, _lease: u32, _outcome: &str) {}
    /// # }
    /// # async fn call_provider(_lease: u32) -> &'static str { "connected" }
    /// # static GATE: Gate = Gate;
    /// async fn check(signal: Signal) -> String {
    ///     signal
    ///         .finish(|signal| async move {
    ///             let lease = GATE.claim().await;
    ///             // The slow call stops when the client leaves; the release after it still runs.
    ///             let outcome = tokio::select! {
    ///                 outcome = call_provider(lease) => outcome,
    ///                 _ = signal.aborted() => "cancelled",
    ///             };
    ///             GATE.release(lease, outcome).await;
    ///             outcome.to_string()
    ///         })
    ///         .await
    /// }
    /// # let _: Methods = get(check);
    /// ```
    ///
    /// The work runs on a task of its own, so it is `Send + 'static`: it takes what it uses by
    /// value. A panic in it is the handler's while the handler awaits it, and is logged once the
    /// handler is gone. Keep it to the claim, the work and the release, and let each slow step end
    /// on the signal: while its client is still there, the handler awaits the work, and shutdown
    /// waits for the handler up to the longer of the grace and its
    /// [deadline](crate::App::deadline) (with `deadline(None)`, the longest the app sets
    /// anywhere); once the handler is gone, shutdown waits for the work up to
    /// [`crate::App::shutdown_grace`] and then leaves it to end with the process. A
    /// [`crate::Server`] given the app does the same at its stop, and one given the app's router
    /// ([`crate::App::router`]) does it for the work of the requests it accepted itself, within
    /// its own grace: another server of the same router is not told of its stop. Served another
    /// way (an app's own hyper loop around the router, the router as a tower service), or from
    /// another task than the connection's under a router's server (a layer of the app's that
    /// spawns the call, the handler's own `tokio::spawn`), the work
    /// still runs to its end and sees the client leave and the deadline, but is not told of
    /// shutdown or waited for. Under a router's server that also holds for work begun from the
    /// stream of a response's body, which is polled after the handler has returned, and for
    /// work begun inside other finish work or an [`crate::Ahead`] read. Work begun while a
    /// kept page is made again apart from its request is told of that server's stop, but a
    /// router's server does not wait for it.
    ///
    /// A step that stopping midway would lose (a paid call whose answer is not recorded yet) is the
    /// exception: the work checks the signal before it starts one and bounds it with a timeout, so
    /// that one step, its record and the commit end within a grace set above them; a step cut off
    /// by that timeout is the provider's idempotency key's to answer (the requests and forms guide,
    /// Work that must not run twice at once).
    pub async fn finish<F, Fut, T>(&self, work: F) -> T
    where
        F: FnOnce(Signal) -> Fut,
        Fut: std::future::Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let finishing = self.shared().map(|shared| crate::task::Finishing::of(&shared.finishing));
        let counted = finishing.as_ref().map(|finishing| finishing.enter());
        let own = Signal::untied();
        let run = work(own.clone());
        let (request, shutdown) = (self.clone(), finishing.map(|f| f.signal().clone()));
        // Held while the handler awaits the work: a panic after it is gone is logged here.
        let awaiting = std::sync::Arc::new(());
        let handler = std::sync::Arc::downgrade(&awaiting);
        let task = tokio::spawn(async move {
            let _counted = counted;
            // However the work ends, what it wrote is written by then.
            let _wrote = Wrote(request.clone());
            // Passes on the request's abort, or shutdown's, then waits for `run` to end.
            let forward = async {
                let reason = match &shutdown {
                    Some(shutdown) => tokio::select! {
                        reason = request.aborted() => reason,
                        reason = shutdown.aborted() => reason,
                    },
                    None => request.aborted().await,
                };
                own.abort(reason);
                std::future::pending::<std::convert::Infallible>().await
            };
            let mut done = std::pin::pin!(async {
                tokio::select! {
                    biased;
                    out = run => out,
                    never = forward => match never {},
                }
            });
            std::future::poll_fn(|cx| {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| std::future::Future::poll(done.as_mut(), cx))) {
                    Ok(polled) => polled,
                    Err(panic) => {
                        if handler.upgrade().is_none() {
                            let message = crate::task::panic_message(&*panic);
                            tracing::error!("corten: Signal::finish work whose handler is gone panicked: {message}");
                        }
                        std::panic::resume_unwind(panic)
                    }
                }
            })
            .await
        });
        let out = task.await;
        drop(awaiting);
        match out {
            Ok(out) => out,
            Err(error) => match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                Err(_) => panic!("corten: Signal::finish's work was cancelled: the runtime is shutting down"),
            },
        }
    }

    /// Marks the request as read by who is asking, whose hash is `hash`: mixed into the page's
    /// key once, however many caller types hash the same. Past the first four distinct hashes a
    /// repeat is mixed in again, which changes the key (a full load), never takes a caller out.
    pub(crate) fn mark_caller(&self, hash: u64) {
        saw(SAW_PERSONAL);
        for slot in &self.0.marked {
            match slot.compare_exchange(0, hash, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(kept) if kept == hash => return,
                Err(_) => {}
            }
        }
        self.0.personal.store(true, Ordering::Relaxed);
        self.0.callers.fetch_add(hash, Ordering::Relaxed);
    }

    /// The request's one cell for a lookup of its type, made the first time it is asked for.
    pub(crate) fn found<T: Send + Sync + 'static>(&self) -> Arc<tokio::sync::OnceCell<T>> {
        let mut found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(cell) = found.find::<T>() {
            return cell;
        }
        let cell = Arc::new(tokio::sync::OnceCell::new());
        let erased: ErasedCell = cell.clone();
        found.push(erased);
        cell
    }

    /// Gives the request a value of the app's own that its pages draw: a color mode a middleware
    /// read from a cookie, for the layout's `<html data-theme>`. Every [`crate::Req`] made for the
    /// request reads it with [`crate::Req::provided`]: the handler's, a page or layout drawn with
    /// it, and the app's error page for the request ([`crate::App::error_page`]), which renders
    /// after the middleware. One value of each type: providing it again replaces it. It is held by
    /// the request, not by its extensions, so a middleware that set it before `next` does not
    /// have to set it again for the error page. Reading it makes the answer private, as reading a
    /// [`crate::Caller`] does; see [`crate::Req::provided`].
    ///
    /// A middleware takes the request's signal from its extensions, where Corten puts it before
    /// the app's middleware runs (an extractor takes `Signal` as an argument, or reads it there
    /// too):
    ///
    /// ```
    /// use corten::{http::{Request, Response}, prelude::*, security::cookie, Signal};
    ///
    /// /// The color mode the visitor chose, from the `mode` cookie.
    /// #[derive(Clone, Copy, Default)]
    /// enum ColorMode { #[default] Light, Dark }
    ///
    /// impl ColorMode {
    ///     fn name(self) -> &'static str {
    ///         match self { ColorMode::Light => "light", ColorMode::Dark => "dark" }
    ///     }
    /// }
    ///
    /// struct Appearance;
    ///
    /// impl Middleware for Appearance {
    ///     async fn call(&self, req: Request, next: impl Next) -> Response {
    ///         let mode = match cookie::get(req.headers(), "mode") {
    ///             Some("dark") => ColorMode::Dark,
    ///             _ => ColorMode::Light,
    ///         };
    ///         if let Some(signal) = req.extensions().get::<Signal>() {
    ///             signal.provide(mode);
    ///         }
    ///         next.run(req).await
    ///     }
    /// }
    ///
    /// #[component]
    /// fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
    ///     // The request's mode, or the app's own default where no middleware provided one.
    ///     let mode = req.provided::<ColorMode>().unwrap_or_default();
    ///     html! {
    ///         <!DOCTYPE html>
    ///         <html lang={req.lang()} data-theme={mode.name()}>
    ///             <head><title>{title}</title><Corten /></head>
    ///             <body><main>{children}</main></body>
    ///         </html>
    ///     }
    /// }
    ///
    /// // The error page draws the same layout, so a 404 is in the visitor's mode too.
    /// async fn error_page(failure: Failure, req: Req) -> HtmlResult {
    ///     req.page(html! { <Layout req={&req} title="Error">{failure.status().as_str()}</Layout> })
    /// }
    ///
    /// let app = App::new(Routes::new()).middleware(Appearance).error_page(error_page, ());
    /// # let _ = app.router();
    /// ```
    pub fn provide<T: Clone + Send + Sync + 'static>(&self, value: T) {
        // The value's place is found or added under the list's lock, so two threads providing at
        // once share one place; the value itself is written under the place's own lock, after.
        let provided = {
            let mut found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match found.cells().iter().find(|kept| kept.is::<Provided<T>>()) {
                Some(kept) => kept.clone(),
                None => {
                    let place: Arc<dyn std::any::Any + Send + Sync> = Arc::new(Provided::<T>(std::sync::Mutex::new(None)));
                    found.push(place.clone());
                    place
                }
            }
        };
        let provided = provided.downcast::<Provided<T>>().expect("checked above");
        // The value it replaces is dropped after the lock is let go.
        let replaced = provided.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).replace(value);
        drop(replaced);
    }

    /// The value of type `T` provided for the request ([`Signal::provide`]), if any. Looked up
    /// without adding its place, so a request whose middleware provided nothing allocates nothing.
    pub(crate) fn provided<T: Clone + Send + Sync + 'static>(&self) -> Option<T> {
        let provided = {
            let found = self.0.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            found.cells().iter().find(|kept| kept.is::<Provided<T>>())?.clone()
        };
        let provided = provided.downcast::<Provided<T>>().expect("checked above");
        let value = provided.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        value
    }

    /// Marks the answer as differing by something of the visitor's that does not change the page
    /// around `<main>` (their time zone): private, but not part of the page's key.
    pub(crate) fn mark_personal(&self) {
        saw(SAW_PERSONAL);
        self.0.personal.store(true, Ordering::Relaxed);
    }

    /// The request's answer is `Public` (its route says so when the crate compiles).
    #[cfg(any(feature = "zones", debug_assertions))]
    pub(crate) fn mark_for_everyone(&self) {
        self.0.for_everyone.store(true, Ordering::Relaxed);
    }

    /// True when the request's answer is `Public`.
    #[cfg(any(feature = "zones", debug_assertions))]
    pub(crate) fn is_for_everyone(&self) -> bool {
        self.0.for_everyone.load(Ordering::Relaxed)
    }

    /// The zone the request's answer is written in: the browser's, but none for a `Public`
    /// answer, the same for everyone (its error page, which is not, has it).
    #[cfg(feature = "zones")]
    pub(crate) fn zone(&self) -> Option<crate::client::ZoneName> {
        self.0.zone.filter(|_| !self.is_for_everyone() || self.is_error_page())
    }

    /// The page drew the request's notice.
    pub(crate) fn mark_notice_drawn(&self) {
        self.0.drawn.fetch_or(NOTICE_DRAWN, Ordering::Relaxed);
    }

    pub(crate) fn notice_drawn(&self) -> bool {
        self.0.drawn.load(Ordering::Relaxed) & NOTICE_DRAWN != 0
    }

    /// The request's answer holds a form's new submit key ([`crate::cache::Unrepeatable`]): a
    /// page's render that drew one, or the route's answer with that mark (a render's or the watch
    /// around a handler's, `answer::Made`) as it comes back to the stages' own signal, from
    /// whatever thread polled it (`middleware::Keyed`). Held by the request, not the response, so
    /// the stages still see it after a middleware made a new response of the one it was given, to
    /// a request it may have rebuilt, and send it to no shared cache.
    pub(crate) fn mark_key_drawn(&self) {
        saw(SAW_KEY);
        self.0.drawn.fetch_or(KEY_DRAWN, Ordering::Relaxed);
    }

    /// What a poll of the route's work marked on its thread, whichever signal it marked
    /// ([`Custody`]), marked on this one, the stages'; the signals of `Req`s it made with another
    /// signal are tied to this one ([`Signal::tie`]).
    #[cold]
    #[inline(never)]
    fn in_custody(&self, seen: u8) {
        if seen & SAW_KEY != 0 {
            self.0.drawn.fetch_or(KEY_DRAWN, Ordering::Relaxed);
        }
        if seen & SAW_PERSONAL != 0 {
            self.0.personal.store(true, Ordering::Relaxed);
        }
        if seen & SAW_LANGUAGE != 0 {
            self.0.asked_language.store(true, Ordering::Relaxed);
        }
        if seen & SAW_TAKEN != 0 {
            self.tie();
        }
    }

    /// Ties to this signal, the stages', the signals of `Req`s made in a poll of their route with
    /// another ([`taken`]), and leaves those of another route's (an outer one's) for it.
    fn tie(&self) {
        let me = Arc::as_ptr(&self.0).addr();
        let mine: Vec<Signal> =
            TAKEN.with_borrow_mut(|taken| taken.extract_if(.., |(stages, _)| *stages == me).map(|(_, signal)| signal).collect());
        if mine.is_empty() {
            return;
        }
        let cell = self.found::<Tied>();
        if cell.get().is_none() {
            // A route's polls run one at a time, so none sets it in between.
            let _ = cell.set(Tied::default());
        }
        let Some(Tied(tied)) = cell.get() else { return };
        let mut tied = tied.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for signal in mine {
            if !tied.iter().any(|other| other.is(&signal)) {
                tied.push(signal);
            }
        }
        self.0.drawn.fetch_or(TIED, Ordering::Relaxed);
    }

    /// Marks this signal, the stages', with what the signals tied to it ([`Signal::tie`]) were
    /// marked with since: read as the route has answered, so work its handler moved a `Req` to and
    /// awaited (a spawned task, a blocking task) has marked them. Nothing, for the usual request.
    #[inline]
    pub(crate) fn gather(&self) {
        if self.0.drawn.load(Ordering::Relaxed) & TIED != 0 {
            self.gather_tied();
        }
    }

    #[cold]
    #[inline(never)]
    fn gather_tied(&self) {
        let cell = self.found::<Tied>();
        let Some(Tied(tied)) = cell.get() else { return };
        let tied = tied.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for signal in tied.iter() {
            let seen = signal.marks();
            if seen != 0 {
                self.in_custody(seen);
            }
        }
    }

    /// The marks that decide how an answer is cached ([`SAW_KEY`], [`SAW_PERSONAL`],
    /// [`SAW_LANGUAGE`]) this signal holds.
    fn marks(&self) -> u8 {
        (if self.key_drawn() { SAW_KEY } else { 0 })
            | if self.is_personal() { SAW_PERSONAL } else { 0 }
            | if self.asked_language() { SAW_LANGUAGE } else { 0 }
    }

    /// Notes this signal's marks on the thread ([`SEEN`]): for a request a middleware rebuilt,
    /// whose signal (its own, or the one made for it) the route's work marked wherever it ran, read
    /// in a poll in custody (`middleware::handle`), which gives them to the stages' signal (#3106).
    pub(crate) fn carry(&self) {
        let seen = self.marks();
        if seen != 0 {
            saw(seen);
        }
    }

    /// Whether the request's answer drew a form's new submit key ([`Signal::mark_key_drawn`]).
    pub(crate) fn key_drawn(&self) -> bool {
        self.0.drawn.load(Ordering::Relaxed) & KEY_DRAWN != 0
    }

    /// Whether this is `other`: the same request's, not one a middleware made.
    pub(crate) fn is(&self, other: &Signal) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The handler chose the locale at `index` in the app's locales from the URL.
    pub(crate) fn set_locale(&self, index: usize) {
        // `messages!` lists at most 255 locales, so every index fits.
        let known = u16::try_from(index + 1).ok().filter(|known| *known <= LOCALE_INDEX).unwrap_or(1);
        self.0.locale.store(known | CHOSEN, Ordering::Relaxed);
    }

    /// Something read the request's locale, `tag`. The first read is kept: a page drawn in it
    /// is drawn in it from then on.
    #[cfg(debug_assertions)]
    pub(crate) fn read_locale(&self, tag: &'static str) {
        let mut read = self.0.locale_read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !read.contains(&tag) {
            read.push(tag);
        }
    }

    /// The locales something read, by their tags (two when two messages types read different
    /// ones).
    #[cfg(debug_assertions)]
    pub(crate) fn locales_read(&self) -> Vec<&'static str> {
        self.0.locale_read.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// The locale `Accept-Language` gave, by its index, kept so the request negotiates it once.
    /// One the handler chose stays.
    pub(crate) fn negotiated_locale(&self, index: usize) {
        if index < usize::from(LOCALE_INDEX) {
            let _ = self.0.locale.compare_exchange(0, index as u16 + 1, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    /// The request's locale by its index in the app's locales, once known.
    pub(crate) fn known_locale(&self) -> Option<usize> {
        (usize::from(self.0.locale.load(Ordering::Relaxed) & LOCALE_INDEX)).checked_sub(1)
    }

    /// The locale the handler chose from the URL, by its index in the app's locales.
    pub(crate) fn locale(&self) -> Option<usize> {
        let known = self.0.locale.load(Ordering::Relaxed);
        if known & CHOSEN == 0 {
            return None;
        }
        (usize::from(known & LOCALE_INDEX)).checked_sub(1)
    }

    /// [`Signal::locale`] as a kept answer's key holds it, in two bytes: its index plus one.
    pub(crate) fn chosen_locale(&self) -> Option<std::num::NonZeroU16> {
        let known = self.0.locale.load(Ordering::Relaxed);
        std::num::NonZeroU16::new(if known & CHOSEN == 0 { 0 } else { known & LOCALE_INDEX })
    }

    /// The app's error page is answering the request.
    pub(crate) fn mark_error_page(&self) {
        self.0.error_page.store(true, Ordering::Relaxed);
    }

    /// True while the app's error page answers the request: an optional caller that cannot be
    /// looked up is none there.
    pub(crate) fn is_error_page(&self) -> bool {
        self.0.error_page.load(Ordering::Relaxed)
    }

    /// The PWA's offline page answers the request, one copy for whoever uses the browser: from here
    /// on a [`crate::Caller`] lookup finds no one, and the page's key holds no caller found before.
    pub(crate) fn draw_for_no_one(&self) {
        self.0.drawn.fetch_or(FOR_NO_ONE, Ordering::Relaxed);
        self.0.marked.iter().for_each(|slot| slot.store(0, Ordering::Relaxed));
        self.0.callers.store(0, Ordering::Relaxed);
    }

    pub(crate) fn draws_for_no_one(&self) -> bool {
        self.0.drawn.load(Ordering::Relaxed) & FOR_NO_ONE != 0
    }

    /// The request's locale was negotiated from its `Accept-Language`: the answer's `Vary` names
    /// the header, however late it was read (`crate::page::vary_on_language`).
    pub(crate) fn ask_language(&self) {
        saw(SAW_LANGUAGE);
        self.0.asked_language.store(true, Ordering::Relaxed);
    }

    pub(crate) fn asked_language(&self) -> bool {
        self.0.asked_language.load(Ordering::Relaxed)
    }

    /// The request may change what its path shows: `count` is where the pages the app keeps
    /// count its path's writes.
    pub(crate) fn writes(&self, count: usize) {
        self.0.write.store(count + 1, Ordering::Relaxed);
    }

    /// The request may change what its path shows, and the app had no counts by path when it
    /// began: it is counted with the other writes like it ([`crate::kept`]).
    pub(crate) fn writes_early(&self) {
        self.0.write.store(WROTE_EARLY, Ordering::Relaxed);
    }

    /// Whether the request is counted as a write ([`Signal::writes`], [`Signal::writes_early`]).
    #[cfg(test)]
    pub(crate) fn counts_a_write(&self) -> bool {
        self.0.write.load(Ordering::Relaxed) != 0
    }

    /// How the request is counted as a write: by its path, with the writes that found no
    /// counts, or not at all.
    #[cfg(test)]
    pub(crate) fn counted_as(&self) -> &'static str {
        match self.0.write.load(Ordering::Relaxed) {
            0 => "none",
            WROTE_EARLY => "early",
            _ => "path",
        }
    }

    /// Work that outlived the request's handler has ended ([`Signal::finish`]): what it wrote
    /// after the request was answered or dropped counts as a write to the request's path too,
    /// in the way the request itself was counted.
    fn wrote(&self) {
        let write = self.0.write.load(Ordering::Relaxed);
        let Some(count) = write.checked_sub(1) else { return };
        if let Some(kept) = self.shared().and_then(|shared| shared.kept.as_ref()) {
            if write == WROTE_EARLY {
                kept.early();
            } else {
                kept.count(count);
            }
        }
    }

    /// True when something read who is asking.
    pub(crate) fn is_personal(&self) -> bool {
        self.0.personal.load(Ordering::Relaxed)
    }

    /// The callers read so far, as one hash (0 for none).
    pub(crate) fn callers(&self) -> u64 {
        self.0.callers.load(Ordering::Relaxed)
    }

    /// Aborts with `reason` unless it already aborted; the first reason stays.
    pub(crate) fn abort(&self, reason: Abort) {
        let code = reason as u8 + 1;
        if self.0.reason.compare_exchange(0, code, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            self.0.notify.notify_waiters();
        }
    }

    pub(crate) fn downgrade(&self) -> WeakSignal {
        WeakSignal(Arc::downgrade(&self.0))
    }
}

/// A signal that lasts only while something else holds it.
pub(crate) struct WeakSignal(std::sync::Weak<Inner>);

impl WeakSignal {
    pub(crate) fn upgrade(&self) -> Option<Signal> {
        self.0.upgrade().map(Signal)
    }

    pub(crate) fn is_held(&self) -> bool {
        self.0.strong_count() > 0
    }
}

impl std::fmt::Debug for Signal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signal").field("reason", &self.reason()).finish()
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Signal {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Signal::staged(&parts.extensions).cloned().ok_or_else(|| {
            crate::response::IntoResponse::into_response(crate::Error::corten(
                "corten::Signal: missing the deadline stage's signal",
            ))
        })
    }
}

/// Held while the request runs, first by the middleware's future and then by the response body.
/// Dropped before the body ended (the handler's future or the body was dropped: the client went
/// away), it aborts with [`Abort::Disconnected`].
pub(crate) struct Watch(pub(crate) Signal);

/// Held by a request's [`Signal::finish`] work until it ends, however it ends.
struct Wrote(Signal);

impl Drop for Wrote {
    fn drop(&mut self) {
        self.0.wrote();
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.abort(Abort::Disconnected);
    }
}

/// Ends `watch` with the response. A body of known length (every page, fragment and JSON answer,
/// which are in memory) counts as sent, so the signal aborts with [`Abort::Responded`] now, without a
/// wrapper. A stream takes `watch` along: [`Abort::Responded`] after its last frame, or
/// [`Abort::Disconnected`] if it is dropped before (the client left).
///
/// `zoned`: the app writes dates in its visitors' zones (`App::zoned_dates`, `zones` feature), so
/// a stream's fragments (a live part, rendered as the stream is read) are written in the
/// request's, as the page was.
pub(crate) fn follow(res: Response, watch: Watch, #[cfg_attr(not(feature = "zones"), allow(unused))] zoned: bool) -> Response {
    if res.body().stream_state() != crate::body::StreamState::Open {
        watch.0.abort(Abort::Responded);
        return res;
    }
    #[cfg(feature = "zones")]
    let zone = zoned.then(|| crate::i18n::Scope::of(watch.0.zone(), &watch.0));
    #[cfg(not(feature = "zones"))]
    let zone = None;
    let (parts, body) = res.into_parts();
    Response::from_parts(parts, Body::piece(Followed { body, watch, zone }))
}

struct Followed {
    body: Body,
    watch: Watch,
    /// With `App::zoned_dates`: the zone the stream's fragments are written in, kept
    /// between polls once it has been looked up.
    #[cfg_attr(not(feature = "zones"), allow(dead_code))]
    zone: Option<crate::i18n::Scope>,
}

impl crate::body::Piece for Followed {
    fn is_ends_with_client(&self) -> bool {
        self.body.is_ends_with_client()
    }
}

impl HttpBody for Followed {
    type Data = Bytes;
    type Error = crate::body::BoxError;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, crate::body::BoxError>>> {
        // Inside this poll only: the fragments the stream renders as it is read.
        #[cfg(feature = "zones")]
        let entered = self.zone.take().map(crate::i18n::ZoneScope::enter);
        let polled = Pin::new(&mut self.body).poll_frame(cx);
        #[cfg(feature = "zones")]
        if let Some(entered) = entered {
            self.zone = Some(entered.leave());
        }
        if let Poll::Ready(None) = polled {
            self.watch.0.abort(Abort::Responded);
        }
        polled
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A poll in custody gives the stages' signal what it marked on any signal, and only that: a
    /// mark made before it (an app's middleware's) is left on the thread for a watch around it,
    /// not counted for the route. A route polled inside it that unwinds leaves it its marks.
    #[test]
    fn custody_gives_the_stages_what_a_poll_marked_on_any_signal() {
        SEEN.set(0);
        let (stages, other) = (Signal::default(), Signal::default());
        other.mark_personal();
        let custody = Custody::start(&stages);
        other.ask_language();
        saw_key();
        drop(custody);
        assert!(stages.asked_language() && stages.key_drawn(), "the poll's marks");
        assert!(!stages.is_personal(), "a mark made before the poll");
        assert_eq!(SEEN.get(), SAW_PERSONAL | SAW_LANGUAGE | SAW_KEY, "left for a watch around it");

        SEEN.set(0);
        let outer = Signal::default();
        let custody = Custody::start(&outer);
        other.mark_caller(7);
        let unwound = std::panic::catch_unwind(|| {
            let inner = Signal::untied();
            let _inner = Custody::start(&inner);
            saw_key();
            panic!("the inner route");
        });
        assert!(unwound.is_err());
        drop(custody);
        assert!(outer.is_personal() && outer.key_drawn() && !outer.asked_language());
        assert_eq!(outer.callers(), 0, "a caller's hash stays with the signal that read it");
        assert_eq!(STAGES.get(), 0, "no stages outside a poll");
        SEEN.set(0);
    }

    #[test]
    fn caller_cells_share_by_type_and_keep_one_cell_per_type_concurrently() {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
        runtime.block_on(async {
            let signal = Signal::default();
            let barrier = Arc::new(std::sync::Barrier::new(4));
            let tasks = [
                {
                    let signal = signal.clone();
                    let barrier = barrier.clone();
                    tokio::spawn(async move {
                        barrier.wait();
                        let cell = signal.found::<u8>();
                        let cell: Arc<dyn std::any::Any + Send + Sync> = cell;
                        cell
                    })
                },
                {
                    let signal = signal.clone();
                    let barrier = barrier.clone();
                    tokio::spawn(async move {
                        barrier.wait();
                        let cell = signal.found::<u8>();
                        let cell: Arc<dyn std::any::Any + Send + Sync> = cell;
                        cell
                    })
                },
                {
                    let signal = signal.clone();
                    let barrier = barrier.clone();
                    tokio::spawn(async move {
                        barrier.wait();
                        let cell = signal.found::<u16>();
                        let cell: Arc<dyn std::any::Any + Send + Sync> = cell;
                        cell
                    })
                },
                {
                    let signal = signal.clone();
                    let barrier = barrier.clone();
                    tokio::spawn(async move {
                        barrier.wait();
                        let cell = signal.found::<u16>();
                        let cell: Arc<dyn std::any::Any + Send + Sync> = cell;
                        cell
                    })
                },
            ];
            let [a, b, c, d] = tasks;
            let (a, b, c, d) = tokio::join!(a, b, c, d);
            let (a, b, c, d) = (a.unwrap(), b.unwrap(), c.unwrap(), d.unwrap());
            assert!(Arc::ptr_eq(&a, &b), "same caller type has one cell");
            assert!(Arc::ptr_eq(&c, &d), "same caller type has one cell");
            assert!(!Arc::ptr_eq(&a, &c), "different caller types have distinct cells");

            let found = signal.0.found.lock().unwrap();
            assert_eq!(found.cells().len(), 2, "exactly one cell per caller type");
            assert!(found.cells().iter().any(|cell| cell.is::<tokio::sync::OnceCell<u8>>()));
            assert!(found.cells().iter().any(|cell| cell.is::<tokio::sync::OnceCell<u16>>()));
        });
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn inner_stays_in_the_arc_allocation_size_class() {
        // Keeping Inner at 240 bytes keeps Signal's Arc allocation in jemalloc's 256-byte class.
        assert!(std::mem::size_of::<Inner>() <= 240);
        assert_eq!(std::mem::size_of::<Kept>(), 24);
    }

    /// The state every request's signal allocates, to the byte where it has been read (Linux on
    /// x86-64; a debug build keeps more): a field added to it for one kind of signal is paid by
    /// every request, and shows here. A handed-off connection's server's stop is kept where the
    /// signal keeps its values instead (`Kept::Stop`), which is no larger for it.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn the_state_a_signal_allocates_has_not_grown() {
        let state = match (cfg!(feature = "zones"), cfg!(debug_assertions)) {
            (false, false) => 136,
            (true, false) => 208,
            (false, true) => 176,
            (true, true) => 240,
        };
        assert_eq!(std::mem::size_of::<Inner>(), state);
        assert_eq!((std::mem::size_of::<Kept>(), std::mem::size_of::<StopKept>()), (24, 16));
        // A signal is a pointer to it, with or without a server's stop.
        assert_eq!(std::mem::size_of::<Signal>(), std::mem::size_of::<usize>());
    }

    /// Longer than a wait a stop ends takes; a wait that is not ended fails its test by it.
    const WAIT: std::time::Duration = std::time::Duration::from_secs(5);

    fn closing() -> crate::app::Closing {
        let none = std::time::Duration::ZERO;
        let drain = crate::app::Drain { grace: none, most: none, each: false };
        crate::app::Closing { began: tokio::time::Instant::now(), drain }
    }

    /// What a server tells its connections of its stop on, for one with no number.
    fn stop_channel() -> (tokio::sync::watch::Sender<crate::app::Stop>, StopWatch) {
        crate::app::Stop::channel(crate::task::Serves::NONE)
    }

    /// A wait on `signal` that has not ended after the runtime has run what was ready.
    async fn still_waits(signal: &Signal) -> bool {
        use std::future::Future as _;
        let mut waiting = pin!(signal.aborted());
        for _ in 0..8 {
            if std::future::poll_fn(|cx| Poll::Ready(waiting.as_mut().poll(cx).is_ready())).await {
                return false;
            }
            tokio::task::yield_now().await;
        }
        true
    }

    /// A handed-off signal aborts with `Shutdown` when its own server's stop is sent, for code
    /// that waits and for a clone asked afterwards, and a signal handed off by a server that has
    /// not stopped is left as it was.
    #[tokio::test]
    async fn a_handed_off_signal_aborts_at_its_own_servers_stop() {
        let (stopped, stop) = stop_channel();
        let (_other_stopped, other_stop) = stop_channel();
        let signal = Signal::handoff(ServerStop::Watched(stop));
        let other = Signal::handoff(ServerStop::Watched(other_stop));
        let kept = signal.clone();
        assert_eq!((signal.reason(), signal.is_aborted(), other.reason()), (None, false, None));
        assert!(still_waits(&signal).await && still_waits(&other).await);
        let waiter = tokio::spawn(async move { signal.aborted().await });
        tokio::task::yield_now().await;
        crate::app::Stop::begin(&stopped, closing());
        assert_eq!(tokio::time::timeout(WAIT, waiter).await.expect("the wait ends").unwrap(), Abort::Shutdown);
        assert_eq!((kept.reason(), kept.is_aborted()), (Some(Abort::Shutdown), true));
        assert_eq!(tokio::time::timeout(WAIT, kept.aborted()).await.ok(), Some(Abort::Shutdown));
        assert_eq!((other.reason(), other.is_aborted()), (None, false), "the server that has not stopped");
        assert!(still_waits(&other).await);
    }

    /// A server gone without a stop (its serving future dropped) drops the channel's sender,
    /// which tells its handed-off work as a stop does.
    #[tokio::test]
    async fn a_handed_off_signal_aborts_when_its_server_is_gone() {
        let (stopped, stop) = stop_channel();
        let signal = Signal::handoff(ServerStop::Watched(stop));
        let kept = signal.clone();
        let waiter = tokio::spawn(async move { signal.aborted().await });
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished() && !kept.is_aborted());
        drop(stopped);
        assert_eq!(tokio::time::timeout(WAIT, waiter).await.expect("the wait ends").unwrap(), Abort::Shutdown);
        assert_eq!(
            (kept.reason(), tokio::time::timeout(WAIT, kept.aborted()).await.ok()),
            (Some(Abort::Shutdown), Some(Abort::Shutdown))
        );
    }

    /// Work handed off once its server's stop has begun starts with a signal that has aborted:
    /// where the closing was sent and the connection's task has not heard it yet, where the
    /// server is gone, and where the connection says the stop has begun (its task had heard the
    /// closing, as a draining connection's has, or was given the connection at shutdown). A
    /// receiver that has seen the closing is never handed over as watched: read by whether its
    /// value changed, it would say nothing, which is why the connection says
    /// (`work_handed_off_while_its_server_drains_starts_aborted` holds that order on a server).
    #[tokio::test]
    async fn a_signal_handed_off_during_the_stop_starts_aborted() {
        let (stopped, stop) = stop_channel();
        crate::app::Stop::begin(&stopped, closing());
        let (gone, left) = stop_channel();
        drop(gone);
        let stops = [ServerStop::Watched(stop), ServerStop::Watched(left), ServerStop::Begun];
        for stop in stops {
            let signal = Signal::handoff(stop);
            assert_eq!((signal.reason(), signal.is_aborted()), (Some(Abort::Shutdown), true));
            assert_eq!(tokio::time::timeout(WAIT, signal.aborted()).await.ok(), Some(Abort::Shutdown));
        }
    }

    /// The server's stop is kept where a signal keeps its values, in place until the callback's
    /// own code keeps one and among them after: a lookup neither finds it nor loses it.
    #[tokio::test]
    async fn a_handed_off_signals_lookups_leave_its_servers_stop() {
        let (stopped, stop) = stop_channel();
        let signal = Signal::handoff(ServerStop::Watched(stop));
        assert!(signal.provided::<u8>().is_none() && !signal.is_aborted());
        assert!(matches!(*signal.0.found.lock().unwrap(), Kept::Stop(_)));
        assert_eq!(*signal.found::<u32>().get_or_init(|| async { 7 }).await, 7);
        assert!(matches!(&*signal.0.found.lock().unwrap(), Kept::Many(kept) if kept.len() == 2));
        assert_eq!(*signal.found::<u64>().get_or_init(|| async { 9 }).await, 9);
        assert_eq!(signal.found::<u32>().get(), Some(&7));
        assert!(!signal.is_aborted() && still_waits(&signal).await);
        crate::app::Stop::begin(&stopped, closing());
        assert_eq!(
            (signal.reason(), tokio::time::timeout(WAIT, signal.aborted()).await.ok()),
            (Some(Abort::Shutdown), Some(Abort::Shutdown))
        );
    }

    /// The wait on a signal is `Send` and `Sync`, a handed-off signal's too, whose two waits are
    /// in a box: an app keeps the wait in a `Pin<Box<dyn Future + Send + Sync>>` or in a value
    /// that must be `Sync`, and did before handed-off signals had a second wait.
    #[tokio::test]
    async fn the_wait_on_a_signal_is_send_and_sync() {
        fn send_and_sync<T: Send + Sync>(_: &T) {}
        let (_stopped, stop) = stop_channel();
        let (request, handed_off) = (Signal::untied(), Signal::handoff(ServerStop::Watched(stop)));
        send_and_sync(&request.aborted());
        send_and_sync(&handed_off.aborted());
        let (task, _shutdown) = Signal::task();
        let kept: Pin<Box<dyn std::future::Future<Output = Abort> + Send + Sync>> = Box::pin(async move { task.aborted().await });
        drop(kept);
    }

    /// What a wait on a signal holds: a handler or a task that selects on `Signal::aborted`
    /// keeps it in its own future, so a handed-off signal's second wait is kept in a box
    /// (`Signal::handed_off`) and not here.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[tokio::test]
    async fn the_wait_on_a_signal_is_no_larger_for_a_handed_off_one() {
        let signal = Signal::untied();
        let wait = std::mem::size_of_val(&signal.aborted());
        eprintln!("Signal::aborted future: {wait} bytes");
        assert!(wait <= 128, "{wait}");
    }

    /// A signal a `Req` was made with in a poll, other than the stages', is tied to theirs as the
    /// poll ends, so what marks it after the poll reaches them when they gather; the stages' own
    /// signal and one taken outside a poll are not tied. A route polled inside another ties its
    /// signals to its own stages, and leaves the outer route's for it.
    #[test]
    fn a_signal_taken_in_a_poll_is_tied_to_the_stages() {
        SEEN.set(0);
        let (stages, theirs, outside) = (Signal::untied(), Signal::untied(), Signal::untied());
        // The nested route's own, made by its app, not in the outer route's poll.
        let (inner, nested) = (Signal::untied(), Signal::untied());
        taken(&outside);
        let custody = Custody::start(&stages);
        taken(&stages);
        taken(&theirs);
        let held = Custody::start(&inner);
        taken(&nested);
        drop(held);
        drop(custody);
        assert!(TAKEN.with_borrow(Vec::is_empty), "every taken signal was tied");
        // After the polls: a task the handler moved the `Req` to.
        theirs.mark_key_drawn();
        theirs.mark_personal();
        outside.ask_language();
        nested.ask_language();
        stages.gather();
        assert!(stages.key_drawn() && stages.is_personal(), "marks made after the poll");
        assert!(!stages.asked_language(), "neither the signal taken outside a poll nor the nested route's");
        inner.gather();
        assert!(inner.asked_language() && !inner.key_drawn(), "the nested route's own");
        SEEN.set(0);
    }

    /// A signal made in a poll (`Signal::default`, an extractor of the app's own that puts it in
    /// the request, a handler that gives it to the whole request) is tied to the stages' as the
    /// poll ends, once however many `Req`s are made of it, so what marks it after the poll (a
    /// caller read of a request given it, in a task the handler moved that to) reaches them when
    /// they gather. One made outside a poll, and Corten's own (`Signal::untied`), are not tied.
    #[test]
    fn a_signal_made_in_a_poll_is_tied_to_the_stages() {
        SEEN.set(0);
        let stages = Signal::untied();
        let outside = Signal::default();
        let custody = Custody::start(&stages);
        let made = Signal::default();
        let own = Signal::untied();
        taken(&made);
        taken(&made);
        assert_eq!(TAKEN.with_borrow(Vec::len), 1, "taken once however many `Req`s are made of it");
        drop(custody);
        assert!(TAKEN.with_borrow(Vec::is_empty), "every signal made in the poll was tied");
        let cell = stages.found::<Tied>();
        let tied = cell.get().map(|Tied(tied)| tied.lock().unwrap().len());
        assert_eq!(tied, Some(1), "tied once");
        made.mark_personal();
        own.mark_key_drawn();
        outside.ask_language();
        stages.gather();
        assert!(stages.is_personal(), "the signal made in the poll");
        assert!(!stages.key_drawn() && !stages.asked_language(), "neither Corten's own nor one made outside a poll");
        SEEN.set(0);
    }

    #[tokio::test]
    async fn the_first_reason_wins_and_wakes_every_waiter() {
        let signal = Signal::default();
        assert_eq!(signal.reason(), None);
        let (a, b) = (signal.clone(), signal.clone());
        let waiters = tokio::spawn(async move { (a.aborted().await, b.aborted().await) });
        tokio::task::yield_now().await;
        signal.abort(Abort::Deadline);
        signal.abort(Abort::Responded);
        assert_eq!(waiters.await.unwrap(), (Abort::Deadline, Abort::Deadline));
        assert!(signal.is_aborted());
        assert_eq!(signal.aborted().await, Abort::Deadline);
    }

    #[tokio::test]
    async fn dropping_the_watch_means_the_client_left() {
        let signal = Signal::default();
        drop(Watch(signal.clone()));
        assert_eq!(signal.reason(), Some(Abort::Disconnected));
    }

    /// A caller marked again is mixed in once among the first four; past them a repeat changes
    /// the key (a full load) and never takes a caller out of it.
    #[test]
    fn a_caller_marked_again_is_mixed_in_once() {
        let signal = Signal::default();
        signal.mark_caller(1);
        signal.mark_caller(1);
        assert_eq!(signal.callers(), 1);
        for hash in [2, 4, 8, 16] {
            signal.mark_caller(hash);
        }
        assert_eq!(signal.callers(), 31);
        signal.mark_caller(8);
        assert_eq!(signal.callers(), 31, "among the first four");
        signal.mark_caller(16);
        assert_eq!(signal.callers(), 47, "the fifth is mixed in again, not taken out");
    }

    #[tokio::test]
    async fn a_body_read_to_its_end_was_sent_and_one_dropped_early_was_not() {
        use http_body_util::BodyExt;
        let page = Signal::default();
        drop(follow(Response::new(Body::from("hello")), Watch(page.clone()), false));
        assert_eq!(page.reason(), Some(Abort::Responded), "a body in memory is the whole response");

        let sent = Signal::default();
        let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("a")), Ok(Bytes::from("b"))]);
        let res = follow(Response::new(Body::from_stream(stream)), Watch(sent.clone()), false);
        assert_eq!(sent.reason(), None, "a stream is running until its last frame");
        assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "ab");
        assert_eq!(sent.reason(), Some(Abort::Responded));

        let left = Signal::default();
        let stream = futures_util::stream::pending::<Result<Bytes, std::io::Error>>();
        drop(follow(Response::new(Body::from_stream(stream)), Watch(left.clone()), false));
        assert_eq!(left.reason(), Some(Abort::Disconnected));
    }
}
