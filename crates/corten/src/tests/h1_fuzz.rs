//! The differential gate for Corten's own HTTP/1.1 connection ([`crate::serve`]): the same
//! bytes are sent to one app served by hyper's connection and by Corten's own, and what each
//! sends back is compared (`docs/design.md#choice-own-http1`).
//!
//! A stream is one to four requests made from a grammar of what clients and attackers send
//! (methods, targets, versions, `Host` lines, every way to frame a body and to get one wrong,
//! header lines the grammar does not have, line ends). In half the streams every request is one
//! a client that follows HTTP sends, so the answers of the two are compared and not only their
//! refusals; in the other half each request is as likely to be made from the whole grammar. A
//! stream is then changed at random three times in
//! ten (a byte flipped, dropped or added, a line doubled, dropped or moved, the stream cut), cut
//! into several writes one time in three, and its client's side closed behind it one time in
//! twelve. Three streams in ten go over a pipe that holds little (64 bytes to 20 KB each way), so
//! the server's writes are taken in parts and wait for the client, one route's handler waits
//! before it answers, so requests arrive while one is being answered, and one route's body waits
//! between its pieces, so a piece can be ready as more of the stream, or its end, arrives. A
//! stream sent over such a pipe has a body only in requests whose handler reads all of it, and is
//! not changed at random if it has one ([`stream`] says why: with a body left unread there,
//! hyper 1.12.0 itself goes wrong). The streams before those
//! are fixed: each of a few requests cut in two writes at every byte, and ended at every byte.
//! The same number makes the same stream on every run.
//!
//! A request's body is read by the connection that read its head, so the two are compared in how
//! they read one: bodies of a known length and chunked ones, with extensions and trailers, of a
//! few bytes and of a few thousand, framed as the grammar has them and in every way the list of
//! wrong ones has ([`CHUNKED`], [`framing`]), to a handler that reads all of the body, one that
//! reads none, one that takes its first piece, one that gives it back as its answer and the
//! router's own answers, which read none.
//!
//! After a stream, if the server has not closed, one more request is sent that every server
//! answers: where a server took the stream's last message to end shows in whether, and how, that
//! request is answered. What a server sends behind it, and its close, are compared even where the
//! server closed before that request had gone out whole ([`exchange_capturing`]). A stricter
//! refusal, a refused `CONNECT` and requests answered behind hyper's close are judged by each
//! connection's own bytes: what its pipe accepted of the stream, and of that request only where
//! the connection sent something behind it ([`Exchange::answered_input`]; a stricter refusal of
//! a body whose refused line that request finished is read from Corten's whole capture,
//! [`refused_behind_the_last_request`]), never the part only the other's pipe took. Those are the
//! bytes the pipe took, not the ones the connection had parsed when it answered: a closing drain
//! can take the rest of that request behind an answer. Two other checks still take evidence from
//! the planned stream, not from either pipe's bytes: the delayed 400 ([`refused_late`]) finds
//! malformed syntax there, and the replay behind an unfinished body
//! ([`half_close_held_behind_an_unfinished_body`]) walks it.
//!
//! **What fails the gate**, for any stream:
//! 1. Corten's own connection is laxer than hyper's: it answers more requests than hyper does
//!    (but for the third difference below, and the one answer more of the app's that the second
//!    takes, with the size line of `docs/design.md`), or the app answers a request there that
//!    hyper refuses or does not answer, other than as the sixth and seventh differences below
//!    allow.
//! 2. The two differ in any other way that is not on the list below: a byte of what they send
//!    other than the value of an answer's `Date` (the bytes are compared as they were sent, and
//!    nothing else in them is passed over), an answer more or fewer, a connection closed by one
//!    and kept by the other.
//! 3. A connection's task panics.
//! 4. A server hangs: no stream of the run finishes in two minutes of real time ([`STALLED`]).
//!    Time on a run's thread is tokio's own, which passes only when every task waits, so a server
//!    that never stops working on a stream is not seen from that thread: the test's thread
//!    watches, by the clock.
//!
//! **The differences on the list**, which is the whole of it ([`Verdict::Listed`]):
//! 1. A head that reaches the app's limit unfinished and is malformed further on is refused by
//!    both, with a complete 400 by one and 431 by the other, and nothing else differs. Which one
//!    hyper answers depends on where its reads ended: 400 if the malformed bytes had arrived with the
//!    ones before the limit, 431 if they had not. Corten's own connection accepts a head no longer
//!    than the limit, even if a body read buffered more bytes of it. Its reads are of other sizes,
//!    so the same stream can be cut differently for it. The class is of that head, not the stream:
//!    the bytes from where the first request neither server answered begins are as many as the limit
//!    ([`unanswered_from`]), whatever was sent and answered before them, and no head ends in
//!    the first that many of them ([`head_ends`]), whatever was sent behind it. The 400 gives
//!    evidence of bad grammar only from its own accepted input; on the 431 side the accepted
//!    bytes must reach the limit in the write that begins the refusal. Each connection closed
//!    in the snapshot that holds its refusal's end ([`refusal_with_code`]). Where hyper's
//!    refusal is cut short by the fourth difference below, and so is not complete, the complete
//!    one is hyper's replay over a wide pipe: the class holds only if that replay sent whole
//!    what the cut began and differs from own's outcome by this class alone. If the cut began
//!    a 431, its own first write must have reached the limit too. The class also holds a
//!    malformed head both refuse with the same bytes, hyper's sent only once the last request
//!    woke its connection ([`refused_late`]).
//! 2. A chunked body with an LF that has no CR before it among its trailers is refused by
//!    Corten's connection, which fails the body there and closes behind that request's answer,
//!    and taken by hyper's, which reads the LF for a byte of a trailer and goes on reading
//!    trailers through whatever the client sends next, to the next empty line (`crate::h1::body`
//!    says why Corten's does not follow it). The class is of a stream in which Corten's
//!    connection refused a body for that, by its own count of them, closed the connection, and
//!    sent the same bytes as hyper before the response to the refused request, whether or not
//!    it answered that request; if a final answer began, its head must be complete and framed as
//!    a server frames one (one length of digits, or chunks alone, or neither; no chunks on HTTP/1.0
//!    or to an HTTP/1.0 request; nothing behind its end; no 2xx to a `CONNECT`). Its head and
//!    any body bytes must match the fixture given that request and a failing body. It is never one
//!    in which Corten's connection is the laxer but
//!    for one answer more of the app's, to that very request, whose failed body hyper's, open in
//!    both snapshots, is still reading; a laxer stream not so held stays laxer. Where the gate's
//!    last request finished the refused line, so that Corten's closed only then, behind what it
//!    had written before and nothing after, the close is taken there; the stream's own bytes must
//!    not show the class. The same holds for a size line outside the grammar (`docs/design.md`).
//! 3. A head with both a `Content-Length` and a `Transfer-Encoding` line is refused by Corten's
//!    connection with 400, and read by hyper's, which takes the body by its chunks and closes
//!    behind the answer (`crate::h1::head` says why Corten's does not follow it). The class is of
//!    a stream in which Corten's connection refused a head for that, by its own count of them,
//!    with the same conditions as the second, but only with a complete server 400 framed with
//!    a length of zero, whether hyper's answered that request or closed before it did.
//! 4. Behind an unused `Upgrade` or a refused `CONNECT`, either of which leaves hyper an upgrade
//!    ready, hyper can close with only a prefix of a parser refusal, before the last request or
//!    in the answer to it. Own sends the whole refusal, with the same bytes before it. A cut is
//!    listed where it reaches the status code and the head behind the answered requests, in the
//!    bytes hyper's connection accepted, can reach no app (the common parser refuses it, or it
//!    does not end within the limit), or where replaying the same writes to hyper over a wide
//!    pipe reproduces own's complete outcome. Own's refusal is judged on the whole capture, and
//!    both connections must close in the snapshot in which its end arrived.
//! 5. Own replaces a successful `CONNECT`, whose head frames no body or frames the bytes behind
//!    it as the request parser takes framing (a check of how both read those bytes: RFC 9110
//!    section 9.3.6 gives a `CONNECT` no content), with an empty, unshared 501 and closes. Each
//!    answering connection, a replay that tunnels among them, must have accepted that head whole.
//!    Hyper sends its successful tunnel head, complete and with CRLF line ends; the earlier
//!    answers are unchanged, as is one `100 Continue`, unframed, both sent a `CONNECT` that asked
//!    for it with content and `Expect: 100-continue` when the app asked for its body, and the
//!    close is taken as in the fourth. Where the client closed its side behind the `CONNECT` and
//!    hyper sent nothing for it, hyper's replay of the same writes from a client that stays must
//!    send that tunnel head.
//! 6. Behind a client's half-close, Corten's connection answers every request that client sent
//!    whole and then closes; hyper answers nothing more once it finds the client's end (its
//!    `half_close` setting is off), so it is silent where own answers, or stops partway through
//!    an answer own finishes. The class is of a stream whose client closed its side, in which
//!    hyper's bytes are the start of own's, both closed, and own's bytes are exactly hyper's for
//!    the same writes over the same pipe with the client's side left open, up to the request
//!    sent behind the stream ([`half_close_held`]): what own answers more is what hyper answers a
//!    client that stays. Where the last request own answers is a `CONNECT` it refuses and hyper,
//!    without the half-close, tunnels, the replay is held to own by the fifth class's exact rule
//!    instead ([`half_close_held_behind_a_refused_connect`]), the two classes together and
//!    nothing else; where it is a request own refuses by a stricter class's rule (the second and
//!    third above, and the size line, empty lines and long method of `docs/design.md`) and
//!    hyper, without the half-close, reads, the replay is held to own as that class holds hyper,
//!    with a long method's 400 only for a head shown malformed in the bytes the replay was sent,
//!    behind answers walked by their framing ([`half_close_held_behind_a_stricter_refusal`]);
//!    where it is one whose body the client's end cut, shown cut short and not malformed where it
//!    stops, own's final answer to it, which that body's failure leaves unfinished, must be
//!    hyper's to that request sent alone with the same end behind it (with the `100 Continue`
//!    before it only where the request asked for one), and the replay, still open, must send
//!    own's bytes and nothing more ([`half_close_held_behind_an_unfinished_body`]). It
//!    holds only while hyper is compared; once it is not, fixed tests hold the rule (`tests::h1`, `a_client_that_closes_its_side_behind_whole_requests_is_answered_each`).
//! 7. Own answers requests behind the point where hyper's connection closed, each read whole
//!    and hyper's gives the same requests sent alone the same answers ([`answered_on`]); where own
//!    answered the last before its body had all come and closed behind, hyper's is given them,
//!    and closes behind them too: in the stream's own writes over its pipe, or in one write over a
//!    wide pipe where that last request itself asked to close (the rest of that body, where own's
//!    pipe did not take it, is walked from those writes; its head must be in own's bytes). The walk
//!    holds the limits on a body for the last request own answered too, so a last body past one
//!    that own refused and closed behind is not listed: a known way the class fails closed
//!    (`docs/design.md`). hyper's answers walk by their framing
//!    to where it closed, and its last is the app's, never a refusal of its connection's own; a
//!    `connection: close` on it is passed over only where hyper added it behind a body the app
//!    left unread, never one the app's answer asks for; each request walked is framed as the
//!    request parser takes framing, and each chunked body among them is whole in the grammar of
//!    RFC 9112 section 7.1 to where the walk ends, not only as hyper's more lenient reader takes
//!    it; and behind a client's half-close, own leaves no whole request of the stream unanswered,
//!    and no bytes the request parser refuses as a head unrefused: any the common parser refuses,
//!    whole or not, a whole head longer than the limit, with a target that is no URI, or with
//!    framing that parser refuses, and bytes not yet a whole head that reach the limit, the empty
//!    lines before them counted. The walk holds each chunked body to the connection's limits on
//!    its extensions and trailers too; the class does not hold its 400 to more than 32 bytes of
//!    empty lines before a head short of the limit ([`bodies_in_the_grammar`],
//!    [`refused_as_a_head`]).
//! 8. A final HTTP/1.0 answer that must close omits a misleading `keep-alive` token where
//!    hyper leaves it in. Both sides must have accepted every answered request, until the
//!    client's recorded FIN if its final fixed-length upload was cut. They must have sent the
//!    same bytes apart from that token (and its separator or otherwise empty field) and closed
//!    before the probe. If the FIN explains the difference, replaying without it must keep the
//!    connection open and retain the token or wait for the rest of the cut upload.
//! 9. hyper removes the final chunking even with another transfer coding before it. Own
//!    refuses the head. As for the third difference, require both the bytes and the refusal
//!    count, identical prior answers, a complete empty server 501 and a close.
//!
//! The servers of a run are on one thread, the run's own, over pipes in memory, with tokio's time
//! paused: a client that waits for the server to go quiet waits until every task is idle, not for
//! a guess at how long a loaded machine needs, so the same stream has the same outcome on every
//! run.
//!
//! **What the gate does not send** is in `docs/design.md#choice-own-http1`, under what would make
//! the connection the default.

use super::h1::{find, undated, undated_at, Dice};
use super::*;
use bytes::Bytes;
use std::borrow::Cow;
use std::future::poll_fn;
use std::io::{self, IoSlice};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};

/// The seed of the run the pull request reports, and of the smaller one in the suite.
const SEED: u64 = 20_261_124;

/// How many streams made at random the suite's run sends, after the fixed ones.
const IN_SUITE: usize = 3_000;

/// How long a client waits before it takes the server to be waiting, in tokio's paused time,
/// which passes only when every task waits: well under the header timeout, which would close the
/// connection.
pub(super) const QUIET: Duration = Duration::from_secs(2);

/// How long a run may go without finishing a stream, in real time, before it is taken to hang.
/// A stream takes milliseconds.
const STALLED: Duration = Duration::from_secs(120);

/// Listens on a channel: a connection is one end of a pipe the test made.
pub(super) struct Piped<I = DuplexStream>(pub(super) tokio::sync::mpsc::UnboundedReceiver<I>);

type PipeSender<I = DuplexStream> = tokio::sync::mpsc::UnboundedSender<I>;

impl<I: AsyncRead + AsyncWrite + Unpin + Send + 'static> crate::Listener for Piped<I> {
    type Io = I;
    type Addr = ();

    async fn accept(&mut self) -> (I, ()) {
        match self.0.recv().await {
            Some(io) => (io, ()),
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A hash of `bytes` in `state`, for an answer that says what its handler was given without
/// repeating it (FNV-1a).
pub(super) fn mix(state: &mut u64, bytes: &[u8]) {
    for byte in bytes.iter().chain(&[0xff]) {
        *state = (*state ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// Everything a handler is given of a request, as a number: its method, target, version, each
/// header's name and value in their order, and its body.
async fn seen(req: Request<Body>) -> String {
    let (parts, body) = req.into_parts();
    let mut state = 0xcbf2_9ce4_8422_2325;
    mix(&mut state, parts.method.as_str().as_bytes());
    mix(&mut state, parts.uri.to_string().as_bytes());
    mix(&mut state, format!("{:?}", parts.version).as_bytes());
    for (name, value) in &parts.headers {
        mix(&mut state, name.as_str().as_bytes());
        mix(&mut state, value.as_bytes());
    }
    let body = match crate::body::to_bytes(body, 1 << 20).await {
        Ok(body) => {
            mix(&mut state, &body);
            body.len().to_string()
        }
        Err(_) => "failed".to_owned(),
    };
    format!("seen {state:016x} body {body}")
}

/// An app with an answer of each kind a connection writes differently, and a route that says what
/// it was given.
pub(super) fn app() -> App {
    static X: [u8; 20 * 1024] = [b'x'; 20 * 1024];
    let stream = || async {
        let pieces: [&'static [u8]; 4] = [b"first", b"second", &X, b"last"];
        Body::from_stream(futures_util::stream::iter(pieces.map(|piece| Ok::<_, std::io::Error>(Bytes::from_static(piece)))))
    };
    // Longer than a client leaves between two writes, so what it sends next arrives while this
    // request is being answered.
    let wait = || async {
        tokio::time::sleep(Duration::from_millis(3)).await;
        "waited"
    };
    // A body whose last piece comes a millisecond after its first, which is how long a client
    // leaves between two writes and before it closes its side: so the piece is ready in the
    // turn that brings more of what the client sent, or its end, and the connection's task is
    // woken for both at once.
    let drip = || async {
        let pieces: [(u64, &'static [u8]); 2] = [(0, b"first"), (1, &X)];
        let pieces = futures_util::StreamExt::then(futures_util::stream::iter(pieces), |(wait, piece)| async move {
            if wait > 0 {
                tokio::time::sleep(Duration::from_millis(wait)).await;
            }
            Ok::<_, std::io::Error>(Bytes::from_static(piece))
        });
        Body::from_stream(pieces)
    };
    let table = Table::new()
        .route("/", get(|| async { "hi" }))
        .route("/json", get(|| async { ([(header::CONTENT_TYPE, "application/json")], r#"{"ok":true}"#) }))
        .route("/empty", get(|| async {}))
        .route("/stream", get(stream))
        .route("/drip", get(drip))
        .route("/none", get(|| async { StatusCode::NO_CONTENT }))
        .route("/unchanged", get(|| async { StatusCode::NOT_MODIFIED }))
        .route("/close", get(|| async { ([(header::CONNECTION, "close")], "bye") }))
        .route("/wait", get(wait))
        .route("/unread", crate::router::any(|| async { "unread" }))
        .route("/read", crate::router::any(|body: Bytes| async move { format!("read {}", body.len()) }))
        .route("/first", crate::router::any(first))
        .route("/held", crate::router::any(held))
        .route("/echo", crate::router::any(echo))
        .route("/seen", crate::router::any(seen))
        .route("/switch", get(switch));
    let app = App::new(Routes::from(table));
    #[cfg(feature = "json")]
    let app = app.dev(false).api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })));
    app
}

const SWITCH_BYTES: usize = 16;

async fn switch(upgrade: crate::upgrade::Upgrade) -> crate::Result<crate::upgrade::Switch> {
    async fn exchange(mut stream: crate::upgrade::Stream, _: crate::Signal) {
        let mut opaque = [0; SWITCH_BYTES];
        stream.read_exact(&mut opaque).await.unwrap();
        stream.write_all(&opaque).await.unwrap();
        stream.shutdown().await.unwrap();
    }
    if upgrade.protocol() == "websocket" {
        upgrade.websocket(exchange)
    } else {
        Ok(upgrade.switch(::http::HeaderMap::new(), exchange))
    }
}

/// Whether the body's first frame came, and nothing of its length (the two connections cut a
/// body into pieces where their own reads end): the rest of the body is left unread.
async fn first(req: Request<Body>) -> &'static str {
    match req.into_body().frame().await {
        Some(Ok(_)) => "first",
        Some(Err(_)) => "first failed",
        None => "first none",
    }
}

/// [`first`], with the body held for longer than a client leaves between two writes before it is
/// dropped with the answer: hyper's connection, which reads a piece ahead of the app, has by
/// then read what the client sent meanwhile, and Corten's own has read none of it.
async fn held(req: Request<Body>) -> &'static str {
    let mut body = req.into_body();
    let read = match body.frame().await {
        Some(Ok(_)) => "held",
        Some(Err(_)) => "held failed",
        None => "held none",
    };
    tokio::time::sleep(Duration::from_millis(3)).await;
    drop(body);
    read
}

/// The request's body for the answer's, read as the answer is written and given whole at its
/// end, so the answer is the same however the body was cut into pieces; one that fails ends the
/// answer there.
async fn echo(req: Request<Body>) -> Body {
    let mut body = req.into_body();
    let whole = async move {
        let mut all = Vec::new();
        while let Some(frame) = body.frame().await {
            match frame {
                Ok(frame) => all.extend_from_slice(frame.data_ref().map_or(&[][..], |data| &data[..])),
                Err(_) => return Err(std::io::Error::other("the request's body failed")),
            }
        }
        Ok(Bytes::from(all))
    };
    Body::from_stream(futures_util::stream::once(whole))
}

/// A server for [`app`] with the connection `own` says and this limit on a head, and where to
/// send it a connection.
fn serve(own: bool, head: usize) -> tokio::sync::mpsc::UnboundedSender<DuplexStream> {
    serve_app(app(), own, head)
}

/// [`serve`], for an app of a test's own.
pub(super) fn serve_app(app: App, own: bool, head: usize) -> PipeSender {
    serve_io(app, own, head)
}

fn serve_io<I: AsyncRead + AsyncWrite + Unpin + Send + 'static>(app: App, own: bool, head: usize) -> PipeSender<I> {
    let (connect, accepted) = tokio::sync::mpsc::unbounded_channel();
    let app = app.test_connection(own).max_request_head(head);
    tokio::spawn(crate::app::run(vec![Piped(accepted)], crate::app::plain, app, std::future::pending()));
    connect
}

/// Bytes a server sent, as it sent them but for the value of each answer's `Date` ([`undated`]).
/// Shown as text; compared as bytes.
#[derive(PartialEq, Eq, Clone, Default)]
pub(super) struct Sent(pub(super) Vec<u8>);

impl std::fmt::Debug for Sent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", String::from_utf8_lossy(&self.0))
    }
}

impl From<&str> for Sent {
    fn from(text: &str) -> Sent {
        Sent(text.as_bytes().to_vec())
    }
}

/// What a server did with a stream.
#[derive(Debug, PartialEq, Eq, Clone)]
pub(super) struct Outcome {
    /// What it sent before the last request.
    pub(super) before: Sent,
    /// It closed the connection before the last request was sent.
    pub(super) closed: bool,
    /// What it sent after the last request.
    pub(super) after: Sent,
    pub(super) closed_after: bool,
}

impl Outcome {
    fn wire(&self) -> Cow<'_, [u8]> {
        if self.after.0.is_empty() {
            Cow::Borrowed(&self.before.0)
        } else {
            Cow::Owned([self.before.0.as_slice(), &self.after.0].concat())
        }
    }
}

/// What a client has received, and whether the server has closed the connection: filled by a
/// task that reads all the time, so a server is never kept waiting for its client to read.
#[derive(Default)]
struct Received {
    bytes: Vec<u8>,
    closed: bool,
}

impl Received {
    /// What the server has sent once it has gone quiet, as it sent it, and whether it has closed.
    async fn quiet(received: &Mutex<Received>) -> (Vec<u8>, bool) {
        tokio::time::sleep(QUIET).await;
        let received = received.lock().unwrap();
        (received.bytes.clone(), received.closed)
    }
}

/// The request sent behind a stream. When read as a request of its own, it closes the pipe;
/// the fixed comparisons also use that close to delimit the answer.
pub(super) fn last_request(index: usize) -> String {
    format!("GET /seen?last={index} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
}

pub(super) async fn exchange<I: CaptureIo>(connect: &PipeSender<I>, stream: &Stream) -> Outcome {
    observed_exchange(connect, stream).await.outcome
}

struct Exchange<T = Outcome> {
    outcome: T,
    submitted: Vec<u8>,
    wire: Wire,
    /// The client shut its sending side after the pipe took all the planned writes.
    sent_fin: bool,
    /// How many bytes of the last request the pipe accepted: none where it was not sent, fewer
    /// than all where the server closed while it was being sent.
    probe: usize,
}

#[derive(Default)]
pub(super) struct PipeTrace {
    accepted: usize,
    emitted: usize,
    // (Exclusive raw response offset, input accepted before the write.)
    writes: Vec<(usize, usize)>,
}

struct ObservedIo(DuplexStream, Arc<Mutex<PipeTrace>>);

pub(super) trait CaptureIo {
    fn wrap(io: DuplexStream, trace: Arc<Mutex<PipeTrace>>) -> Self;
}

impl CaptureIo for DuplexStream {
    fn wrap(io: DuplexStream, _: Arc<Mutex<PipeTrace>>) -> Self {
        io
    }
}

impl CaptureIo for ObservedIo {
    fn wrap(io: DuplexStream, trace: Arc<Mutex<PipeTrace>>) -> Self {
        Self(io, trace)
    }
}

impl ObservedIo {
    fn record_write(&mut self, poll: impl FnOnce(Pin<&mut DuplexStream>) -> Poll<io::Result<usize>>) -> Poll<io::Result<usize>> {
        // Use the same lock as the client write, around the actual pipe operations. The task
        // reading replies may see a write after the client has already submitted more input.
        let mut trace = self.1.lock().unwrap();
        let result = poll(Pin::new(&mut self.0));
        if let Poll::Ready(Ok(n @ 1..)) = result {
            trace.emitted += n;
            let mark = (trace.emitted, trace.accepted);
            match trace.writes.last_mut() {
                Some(last) if last.1 == mark.1 => *last = mark,
                _ => trace.writes.push(mark),
            }
        }
        result
    }
}

impl AsyncRead for ObservedIo {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl AsyncWrite for ObservedIo {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        self.record_write(|pipe| pipe.poll_write(cx, buf))
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.record_write(|pipe| pipe.poll_write_vectored(cx, buf))
    }

    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

#[derive(Default)]
struct Wire {
    raw: Vec<u8>,
    writes: Vec<(usize, usize)>,
}

impl Wire {
    fn accepted_at(&self, raw: usize) -> Option<usize> {
        if raw >= self.raw.len() {
            return None;
        }
        let i = self.writes.partition_point(|&(end, _)| end <= raw);
        self.writes.get(i).map(|&(_, accepted)| accepted)
    }

    fn accepted_at_final_head(&self) -> Option<usize> {
        self.accepted_at(final_head(&self.raw)?.0.len())
    }

    fn accepted_at_normalized_offset(&self, offset: usize) -> Option<usize> {
        // Only for a cut refusal: the earlier replies match after Date masking, and the
        // cut may leave too little of the last line for final_head to find it on the raw wire.
        let (mut lo, mut hi) = (offset, self.raw.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if undated_at(&self.raw, mid).1 < offset {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        self.accepted_at(lo)
    }
}

impl Exchange {
    fn evidence(&self) -> (&Outcome, &[u8], impl FnOnce() -> Option<usize> + '_) {
        (&self.outcome, &self.submitted, || self.wire.accepted_at_final_head())
    }
}

async fn observed_exchange<I: CaptureIo>(connect: &PipeSender<I>, stream: &Stream) -> Exchange {
    exchange_capturing(connect, stream, capture).await
}

/// Sends a stream to a server, each write once the server has done all it will with the one
/// before, then the last request if the connection is still open and the client's side of it is.
/// Keep the input the pipe accepted, not the planned writes after an error. What the server sent
/// once the last request began, and whether it closed, are kept even where that request did not
/// go out whole: a server that answers the part it read and closes is seen doing so, whether or
/// not it reads the rest before it closes. How much of the request went out is `probe`.
async fn exchange_capturing<T, I: CaptureIo>(
    connect: &PipeSender<I>,
    stream: &Stream,
    capture: impl FnOnce(usize, &[u8], bool, bool) -> T,
) -> Exchange<T> {
    async fn submit(
        client: &mut (impl AsyncWrite + Unpin),
        mut rest: &[u8],
        sent: &mut Vec<u8>,
        trace: &Mutex<PipeTrace>,
    ) -> bool {
        while !rest.is_empty() {
            let Ok(n @ 1..) = poll_fn(|cx| {
                let mut trace = trace.lock().unwrap();
                let result = Pin::new(&mut *client).poll_write(cx, rest);
                if let Poll::Ready(Ok(n)) = result {
                    trace.accepted += n;
                }
                result
            })
            .await
            else {
                return false;
            };
            sent.extend_from_slice(&rest[..n]);
            rest = &rest[n..];
        }
        true
    }

    let (client, server) = tokio::io::duplex(stream.pipe);
    let trace = Arc::new(Mutex::new(PipeTrace::default()));
    assert!(connect.send(I::wrap(server, trace.clone())).is_ok(), "the server is listening");
    let (mut reading, mut client) = tokio::io::split(client);
    let received = Arc::new(Mutex::new(Received::default()));
    let reader = {
        let received = received.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let read = reading.read(&mut buf).await;
                let mut received = received.lock().unwrap();
                match read {
                    Ok(0) | Err(_) => break received.closed = true,
                    Ok(read) => received.bytes.extend_from_slice(&buf[..read]),
                }
            }
        })
    };
    let mut submitted = Vec::new();
    for write in &stream.writes {
        if !submit(&mut client, write, &mut submitted, &trace).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let sent_fin =
        stream.closes && client.shutdown().await.is_ok() && submitted.len() == stream.writes.iter().map(Vec::len).sum::<usize>();
    let (first, closed) = Received::quiet(&received).await;
    let cut = first.len();
    let mut probe = 0;
    let (all, closed_after) = if !closed && !stream.closes {
        let before = submitted.len();
        submit(&mut client, last_request(stream.index).as_bytes(), &mut submitted, &trace).await;
        probe = submitted.len() - before;
        Received::quiet(&received).await
    } else {
        (first, closed)
    };
    reader.abort();
    let writes = std::mem::take(&mut trace.lock().unwrap().writes);
    Exchange { outcome: capture(cut, &all, closed, closed_after), submitted, sent_fin, probe, wire: Wire { raw: all, writes } }
}

/// Mask `Date` on the whole wire once, then split it at the mapped snapshot offset so that
/// unmasked bytes and close events are still compared in the phase in which they arrived.
fn capture(cut: usize, all: &[u8], closed: bool, closed_after: bool) -> Outcome {
    let (mut before, cut) = undated_at(all, cut);
    let after = before.split_off(cut);
    Outcome { before: Sent(before), closed, after: Sent(after), closed_after }
}

impl Exchange {
    /// Walk this connection's accepted bytes, including its probe prefix only if it sent
    /// anything behind the probe. A pipe can accept bytes the server never parses, including
    /// during a closing drain: the capture records writes, not when the server parsed input.
    fn answered_input(&self) -> &[u8] {
        let end = if self.outcome.after.0.is_empty() { self.submitted.len() - self.probe } else { self.submitted.len() };
        &self.submitted[..end]
    }
}

/// One answer in what a server sent: its status, and whether the app made it (the server's own
/// refusals have none of the app's headers).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct Answer {
    pub(super) status: u16,
    pub(super) apps: bool,
}

/// The answers in `sent`. No body of [`app`]'s has a status line in it.
pub(super) fn answers(sent: &[u8]) -> Vec<Answer> {
    let sent = &*String::from_utf8_lossy(sent);
    let starts: Vec<usize> = sent.match_indices("HTTP/1.").map(|(at, _)| at).collect();
    let mut found = Vec::new();
    for (which, start) in starts.iter().enumerate() {
        let answer = &sent[*start..starts.get(which + 1).copied().unwrap_or(sent.len())];
        let Some(status) = answer.get(9..12).and_then(|status| status.parse().ok()) else { continue };
        let head = answer.split_once("\r\n\r\n").map_or(answer, |(head, _)| head);
        // An interim answer is not the answer to a request.
        if status != 100 {
            found.push(Answer { status, apps: head.contains("\r\nx-content-type-options: nosniff") });
        }
    }
    found
}

/// How the two connections' outcomes for one stream compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Same,
    /// Corten's own connection is laxer than hyper's.
    Laxer(&'static str),
    /// A difference on the list the gate keeps (this file's comment, and
    /// `docs/design.md#choice-own-http1`).
    Listed(&'static str),
    /// Any other difference.
    Unlisted(&'static str),
}

/// The first class of difference on the list, and a malformed head both refuse with the same
/// bytes, hyper's sent only once the gate's last request woke its connection ([`refused_late`]).
const LIMIT_OR_GRAMMAR: &str = "a head that reaches the limit and is malformed further on: 400 from one, 431 from the other";

/// Whether `own` and `hyper` sent the same bytes for the stream `stream`, ending in the same
/// refusal (400, no body, of the connection's own) of a head behind the answered requests that
/// the common parser refuses for its grammar, as RFC 9112 section 2.2 says a server should, and
/// differ only in when: Corten's sent it and closed before the gate's last request, and hyper's
/// sent nothing more until that request came, and then the refusal alone, and closed.
fn refused_late(stream: &Stream, hyper: &Outcome, own: &Outcome) -> bool {
    if hyper.closed || !hyper.closed_after || !own.closed || !own.after.0.is_empty() || hyper.wire() != own.wire() {
        return false;
    }
    let Some((prior, last)) = final_head(&own.before.0) else { return false };
    if hyper.before.0 != prior || hyper.after.0 != last || !empty_refusal(last, 400) {
        return false;
    }
    let body = stream.bytes();
    let Some(from) = unanswered_from(&body, answers(prior).len()) else { return false };
    let mut fields = [httparse::EMPTY_HEADER; 100];
    matches!(httparse::Request::new(&mut fields).parse(&body[from..]), Err(error) if error != httparse::Error::TooManyHeaders)
}

/// The end of a complete response head. The parser also accepts bare LF, which is not
/// a difference any listed class permits in what the server sends.
fn response_head<'wire>(wire: &'wire [u8], response: &mut httparse::Response<'_, 'wire>) -> Option<usize> {
    let httparse::Status::Complete(end) = response.parse(wire).ok()? else { return None };
    wire[..end].split_inclusive(|byte| *byte == b'\n').all(|line| line.ends_with(b"\r\n")).then_some(end)
}

/// A server refusal in this gate has a complete head and a single length of zero, no transfer
/// coding, no app headers and nothing behind it. A status line on its own does not refuse a head.
fn empty_refusal(wire: &[u8], status: u16) -> bool {
    let mut headers = [httparse::EMPTY_HEADER; 100];
    let mut response = httparse::Response::new(&mut headers);
    if !wire.ends_with(b"\r\n\r\n") || response_head(wire, &mut response) != Some(wire.len()) || response.code != Some(status) {
        return false;
    }
    let mut lengths = response.headers.iter().filter(|field| field.name.eq_ignore_ascii_case("content-length"));
    lengths.next().is_some_and(|field| field.value == b"0")
        && lengths.next().is_none()
        && !response.headers.iter().any(|field| {
            field.name.eq_ignore_ascii_case("transfer-encoding") || field.name.eq_ignore_ascii_case("x-content-type-options")
        })
}

/// `outcome` with the status line of its last answer made the same whichever of the two it is,
/// where that answer is the server's own refusal of a head as malformed (400) or as too long
/// (431), and the connection closed in the snapshot that holds that answer's end. `None` where
/// its last answer is not one of those, or the connection stayed open behind it.
fn refusal_alike(outcome: &Outcome) -> Option<Outcome> {
    refusal_with_code(outcome).map(|(outcome, _)| outcome)
}

fn refusal_with_code(outcome: &Outcome) -> Option<(Outcome, u16)> {
    const MASK: &[u8] = b" 4xx";
    // The refusal is the last of what was sent (`empty_refusal`, below): its end is in `before`
    // when nothing came after the last request, and it closes as a refusal of a head does.
    let closed = if outcome.after.0.is_empty() { outcome.closed } else { outcome.closed_after };
    if !closed {
        return None;
    }
    let sent = outcome.wire();
    let at = sent.windows(7).rposition(|window| window == b"HTTP/1.")?;
    let status = at + 8;
    let end = at + find(&sent[at..], b"\r\n")?;
    let code = match sent.get(status..end)? {
        b" 400 Bad Request" => 400,
        b" 431 Request Header Fields Too Large" => 431,
        _ => return None,
    };
    if !empty_refusal(&sent[at..], code) {
        return None;
    }
    // Keep every other byte in its phase. Both statuses begin " 4", as the mask does, so a cut
    // there stays where it is. Do not equate cuts within the text that differs behind it.
    let cut = outcome.before.0.len();
    let cut = if cut <= status + 2 {
        cut
    } else if cut >= end {
        status + MASK.len() + (cut - end)
    } else {
        return None;
    };
    let mut before = [&sent[..status], MASK, &sent[end..]].concat();
    let after = before.split_off(cut);
    Some((Outcome { before: Sent(before), closed: outcome.closed, after: Sent(after), closed_after: outcome.closed_after }, code))
}

/// How long a chunked body at the start of `body` is, with its last chunk and its trailers:
/// `None` if it is not all there, or is not one.
fn chunked(body: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        let line = at + find(&body[at..], b"\n")? + 1;
        let digits = body[at..line].iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
        let size = usize::from_str_radix(std::str::from_utf8(&body[at..at + digits]).ok()?, 16).ok()?;
        at = line;
        if size == 0 {
            // Its trailers, to the empty line.
            loop {
                let end = at + find(&body[at..], b"\n")? + 1;
                let empty = matches!(&body[at..end], b"\r\n" | b"\n");
                at = end;
                if empty {
                    return Some(at);
                }
            }
        }
        at = at.checked_add(size)?;
        at += body.get(at..)?.starts_with(b"\r\n").then_some(2)?;
    }
}

/// Where the first request the servers did not answer begins in `sent`, when they answered
/// `answered` requests before it: behind that many requests, each a head as the parser both
/// servers use reads it and the body its head frames (chunks, else a length, else none). `None`
/// when `sent` does not hold that many whole requests so read, and then no difference is taken
/// for a listed one.
fn unanswered_from(sent: &[u8], answered: usize) -> Option<usize> {
    after_requests(sent, answered, |_| {})
}

fn after_requests(sent: &[u8], answered: usize, mut see: impl FnMut(&httparse::Request<'_, '_>)) -> Option<usize> {
    let mut at = 0;
    for _ in 0..answered {
        let mut headers = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut headers);
        let httparse::Status::Complete(head) = request.parse(sent.get(at..)?).ok()? else { return None };
        see(&request);
        let named = |name: &str| request.headers.iter().find(|header| header.name.eq_ignore_ascii_case(name));
        let body = &sent[at + head..];
        let body = if named("transfer-encoding").is_some() {
            chunked(body)?
        } else if let Some(length) = named("content-length") {
            let first = length.value.split(|byte| *byte == b',').next()?.trim_ascii();
            let length: usize = std::str::from_utf8(first).ok()?.parse().ok()?;
            (length <= body.len()).then_some(length)?
        } else {
            0
        };
        at += head + body;
    }
    Some(at)
}

/// Whether a head ends in `bytes`: an empty line behind its first line, with a CRLF or a bare LF
/// for a line end, as the parser both servers use takes one. The empty lines before a request
/// line end no head.
fn head_ends(mut bytes: &[u8]) -> bool {
    while let Some(rest) = bytes.strip_prefix(b"\r\n").or_else(|| bytes.strip_prefix(b"\n")) {
        bytes = rest;
    }
    bytes.windows(2).any(|pair| pair == b"\n\n") || bytes.windows(3).any(|three| three == b"\n\r\n")
}

/// The bytes from the start of the refused head if it reaches `limit` unfinished. A head that
/// ends within the limit is not too long, whatever was sent behind it. `sent` includes the last
/// request if it was sent.
fn refused_head_reaches<'a>(sent: &'a [u8], hyper: &Outcome, limit: usize) -> Option<&'a [u8]> {
    // The refusal is the last of the answers, and the ones before it are of whole requests.
    let answered = all(hyper).len().saturating_sub(1);
    let head = &sent[unanswered_from(sent, answered)?..];
    (!head_ends(head.get(..limit)?)).then_some(head)
}

/// Independent evidence for the first class. A head that is merely long must not justify
/// a 400. For syntax the common parser is enough; for a syntactically complete head let hyper
/// check the target and framing under a larger limit, with no body or later request to refuse.
async fn limit_and_grammar(
    (hyper, hyper_sent, hyper_at_head): (&Outcome, &[u8], impl FnOnce() -> Option<usize>),
    (own, own_sent, own_at_head): (&Outcome, &[u8], impl FnOnce() -> Option<usize>),
    limit: usize,
    wide_hyper: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
) -> bool {
    if hyper == own {
        return false;
    }
    let (Some((masked_hyper, hyper_status)), Some((masked_own, own_status))) = (refusal_with_code(hyper), refusal_with_code(own))
    else {
        return false;
    };
    if masked_hyper != masked_own {
        return false;
    }
    // Only the connection that answered 400 can supply evidence that the refused head it
    // received was malformed. A planned write or bytes accepted only on replay cannot.
    let ((refusal, submitted), (long, long_sent, at_head)) = match (hyper_status, own_status) {
        (400, 431) => ((hyper, hyper_sent), (own, own_sent, own_at_head())),
        (431, 400) => ((own, own_sent), (hyper, hyper_sent, hyper_at_head())),
        _ => return false,
    };
    // And a 431 is the class's only where the head it refused had reached the limit in what
    // that connection itself had accepted when it answered.
    if at_head.and_then(|n| long_sent.get(..n)).and_then(|sent| refused_head_reaches(sent, long, limit)).is_none() {
        return false;
    }
    let Some(head) = refused_head_reaches(submitted, refusal, limit) else { return false };
    malformed(head, wide_hyper).await
}

/// Whether `head`, the bytes from the start of a refused head, breaks the grammar: the common
/// parser finds an error in it other than too many header fields, or it is a whole head that
/// hyper with a larger limit, sent it alone, refuses with its own 400. An unfinished head shows
/// nothing, and neither do too many header fields, which are a head too large.
async fn malformed(head: &[u8], wide_hyper: &tokio::sync::mpsc::UnboundedSender<DuplexStream>) -> bool {
    let mut fields = [httparse::EMPTY_HEADER; 100];
    match httparse::Request::new(&mut fields).parse(head) {
        Ok(httparse::Status::Complete(end)) => {
            let stream = Stream { index: 0, writes: vec![head[..end].to_vec()], closes: false, pipe: WIDE };
            let replay = exchange(wide_hyper, &stream).await;
            replay.closed && empty_refusal(&replay.before.0, 400)
        }
        Ok(httparse::Status::Partial) | Err(httparse::Error::TooManyHeaders) => false,
        Err(_) => true,
    }
}

/// A wide replay can identify what a cut began, but cannot supply input that the original
/// connection had not yet accepted when it began a 431. With zero refusal bytes only the
/// replay's 431 supplies a first write to check.
fn cut_limit_witness(original: &Exchange, replay: &Exchange, limit: usize) -> bool {
    if refusal_with_code(&replay.outcome).is_none_or(|(_, status)| status != 431) {
        return true;
    }
    let replay_wire = replay.outcome.wire();
    let Some((prior, _)) = final_head(&replay_wire) else { return false };
    let original_wire = original.outcome.wire();
    let Some(cut) = original_wire.strip_prefix(prior) else { return false };
    if cut.is_empty() {
        return true;
    }
    original
        .wire
        .accepted_at_normalized_offset(prior.len())
        .and_then(|n| original.submitted.get(..n))
        .and_then(|sent| refused_head_reaches(sent, &replay.outcome, limit))
        .is_some()
}

/// The second: Corten's connection refused a body for an LF with no CR before it among its
/// trailers, which hyper's takes for a byte of a trailer and reads on behind.
pub(super) const BARE_LF: &str = "a body with a bare LF among its trailers: refused by own, read on by hyper";

/// The third: Corten's connection refused a head for a `Content-Length` and a
/// `Transfer-Encoding` together, whose body hyper's reads by its chunks.
pub(super) const BOTH_FRAMINGS: &str = "a head with a length and chunks: refused by own, read by its chunks by hyper";

/// Why the first list item is not the sole chunked coding. The
/// production counter observes the refusal, not which item the independent reader found.
pub(super) const EXTRA_CODING: &str = "more than a single chunked: 501 from own, only dechunked by hyper";
const REPEATED_CHUNKED: &str = "chunked followed by a comma and another coding";
const REPEATED_FIELD: &str = "another transfer-encoding line after a bare chunked";
const EMPTY_CODING: &str = "empty item before the final chunked";

/// The sixth class in the trace and the pins: Corten's connection refused a body for a size line
/// RFC 9112 7.1.1 does not have (spaces before its end, a `;` with no name, a byte no token
/// holds), which hyper's takes.
pub(super) const CHUNK_LINE: &str = "a body with a size line the grammar does not have: refused by own, read by hyper";

/// The seventh class in the trace and the pins: Corten's connection refused a head behind more than
/// 32 bytes of empty lines, which hyper's takes up to its limit on a head.
const EMPTY_LINES: &str = "a head behind more than 32 bytes of empty lines: refused by own, read by hyper";

/// The eighth class in the trace and the pins: Corten's connection refused a head whose method
/// reached the limit on a head, less the empty lines before it, with a 501, which hyper's refuses
/// with a 431 as any head that reaches it, or with a 400 where the bytes it read with the method
/// break the grammar ([`long_method_grammar`]).
const LONG_METHOD: &str = "a head whose method reaches the limit: 501 from own, 431 or a malformed head's 400 from hyper";

/// Independent evidence for hyper's 400 to a head of the eighth class: hyper's last answer is a
/// complete 400 of its own, closed behind it, and the head it refused, in the bytes its own
/// connection had accepted, is malformed ([`malformed`]). Hyper parses what one read brought
/// with the method, so a byte no request line has behind it is its 400 where the read brought it
/// and its 431 where it did not; a method alone, unfinished, shows nothing.
async fn long_method_grammar(
    hyper: &Outcome,
    hyper_sent: &[u8],
    wide_hyper: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
) -> bool {
    if !refusal_with_code(hyper).is_some_and(|(_, code)| code == 400) {
        return false;
    }
    let answered = all(hyper).len().saturating_sub(1);
    let Some(from) = unanswered_from(hyper_sent, answered) else { return false };
    malformed(&hyper_sent[from..], wide_hyper).await
}

/// How many bytes of a method begin `bytes`: the bytes a token holds (RFC 9110 5.6.2).
fn method_length(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte)).count()
}

/// Which stricter class, [`BARE_LF`] or [`CHUNK_LINE`], a chunked body at the start of `body`
/// falls in, read as [`chunked`] reads it: the first size line that hyper takes and RFC 9112
/// 7.1.1 does not have, or an LF with no CR before it among its trailers.
fn refused_body(body: &[u8], mut data: impl FnMut(&[u8])) -> Option<&'static str> {
    let mut at = 0;
    loop {
        let line = find(&body[at..], b"\n").map(|end| at + end + 1)?;
        let digits = body[at..line].iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
        let size = std::str::from_utf8(&body[at..at + digits]).ok().and_then(|hex| usize::from_str_radix(hex, 16).ok())?;
        if outside_the_grammar(&body[at + digits..line]) {
            return Some(CHUNK_LINE);
        }
        at = line;
        if size == 0 {
            loop {
                let end = find(&body[at..], b"\n").map(|end| at + end)?;
                if end == at || body[end - 1] != b'\r' {
                    return Some(BARE_LF);
                }
                if end == at + 1 {
                    return None;
                }
                at = end + 1;
            }
        }
        let next = at.checked_add(size).filter(|next| body.get(*next..).is_some_and(|rest| rest.starts_with(b"\r\n")))?;
        data(&body[at..next]);
        at = next + 2;
    }
}

/// Whether what follows a chunk's size to its line's LF is what hyper takes (spaces and tabs,
/// then the line's end or a `;` and any bytes but CR and LF, then CRLF) and RFC 9112 7.1.1's
/// `*( BWS ";" BWS chunk-ext-name [ BWS "=" BWS chunk-ext-val ] )` is not. Written here from the
/// grammar, apart from the connection's reader.
fn outside_the_grammar(line: &[u8]) -> bool {
    let Some(rest) = line.strip_suffix(b"\r\n") else { return false };
    let blank = |mut at: usize| {
        while matches!(rest.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        at
    };
    let lead = blank(0);
    let hyper = !rest.contains(&b'\r') && (lead == rest.len() || rest[lead] == b';');
    hyper && !in_the_grammar(rest, blank)
}

fn in_the_grammar(rest: &[u8], blank: impl Fn(usize) -> usize) -> bool {
    let tchar = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
    let token = |from: usize| {
        let end = from + rest[from.min(rest.len())..].iter().take_while(|&&byte| tchar(byte)).count();
        (end > from).then_some(end)
    };
    let quoted = |mut at: usize| loop {
        match *rest.get(at)? {
            b'"' => return Some(at + 1),
            b'\\' => {
                let escaped = *rest.get(at + 1)?;
                (matches!(escaped, b'\t' | b' ') || (escaped >= 0x21 && escaped != 0x7f)).then_some(())?;
                at += 2;
            }
            b'\t' | b' ' | 0x21 | 0x23..=0x5b | 0x5d..=0x7e | 0x80..=0xff => at += 1,
            _ => return None,
        }
    };
    let mut at = 0;
    while at < rest.len() {
        let semicolon = blank(at);
        if rest.get(semicolon) != Some(&b';') {
            return false;
        }
        let Some(name) = token(blank(semicolon + 1)) else { return false };
        at = name;
        let equals = blank(at);
        if rest.get(equals) == Some(&b'=') {
            let value = blank(equals + 1);
            let end = if rest.get(value) == Some(&b'"') { quoted(value + 1) } else { token(value) };
            let Some(end) = end else { return false };
            at = end;
        }
    }
    true
}

/// How many bytes of empty lines (CRLF, or a bare LF) begin `bytes`.
fn empty_lines(bytes: &[u8]) -> usize {
    let mut at = 0;
    loop {
        match bytes[at..] {
            [b'\n', ..] => at += 1,
            [b'\r', b'\n', ..] => at += 2,
            _ => return at,
        }
    }
}

/// The stricter framing class of the request behind the first `answered` of `sent`.
/// Read the final coding independently as hyper does, even where own refuses the list.
fn framings_of(sent: &[u8], answered: usize) -> Option<Refused> {
    let from = unanswered_from(sent, answered)?;
    let mut headers = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(head) = request.parse(&sent[from..]).ok()? else { return None };
    let mut codings = request.headers.iter().filter(|field| field.name.eq_ignore_ascii_case("transfer-encoding"));
    let first = codings.next()?.value;
    let later = codings.next_back();
    let class = if request.headers.iter().any(|field| field.name.eq_ignore_ascii_case("content-length")) {
        BOTH_FRAMINGS
    } else if later.is_some() || first.contains(&b',') {
        let last = later.map_or(first, |field| field.value);
        let visible = last.iter().all(|byte| *byte == b'\t' || (b' '..0x7f).contains(byte));
        let coding = last.rsplit(|byte| *byte == b',').next()?.trim_ascii();
        if request.version != Some(1) || !visible || !coding.eq_ignore_ascii_case(b"chunked") {
            return None;
        }
        match first.split(|byte| *byte == b',').next()?.trim_ascii() {
            b"" => EMPTY_CODING,
            _ if first.eq_ignore_ascii_case(b"chunked") => REPEATED_FIELD,
            item if item.eq_ignore_ascii_case(b"chunked") => REPEATED_CHUNKED,
            _ => EXTRA_CODING,
        }
    } else {
        refused_body(&sent[from + head..], |_| {})?
    };
    let asked = match request.method {
        Some("HEAD") => Asked::Head,
        Some("CONNECT") => Asked::Connect,
        _ => Asked::Other,
    };
    Some((class, answered, asked, request.version))
}

/// What a request's method says of the answer to it: an answer to a `HEAD` has no body whatever
/// its head says (RFC 9110 section 9.3.2), and a 2xx to a `CONNECT` opens a tunnel, which no
/// listed class takes (9.3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    Other,
    Head,
    Connect,
}

/// A stricter class, the index of the request refused by it, what that request's method says of
/// the answer to it, and that request's version where its head was read (`Some(0)` for HTTP/1.0).
pub(super) type Refused = (&'static str, usize, Asked, Option<u8>);

/// The stricter class, [`BARE_LF`], [`BOTH_FRAMINGS`], [`EXTRA_CODING`], [`CHUNK_LINE`], [`EMPTY_LINES`] or
/// [`LONG_METHOD`], that the bytes of the request Corten's connection refused describe, where they
/// describe one: that request is found behind the ones before it as both servers frame them
/// ([`unanswered_from`]), and its own head and body are read for what the class says, not for what
/// the connection under test counted. Both framings: it is the request answered last, with a 400
/// of the connection's own, and its head has a line of each name. Empty lines: the same, and more
/// than 32 bytes of them are before its request line. A long method: it is the request answered
/// last, with a 501 of the connection's own, and a method as long as what the empty lines before
/// it (32 bytes at the most) leave of the `limit` on a head begins it, where that is longer than
/// any method in IANA's registry (`UPDATEREDIRECTREF`). A bare LF or a size line: it is the request
/// answered last, or the one behind it where the connection sent no answer to it, and its head is
/// chunked, with no length, and its body has one ([`refused_body`]).
/// The result includes the refused request's index, which is the number of answers before it,
/// what its method says of the answer to it ([`Asked`]), and its version where its head was read.
pub(super) fn class_by_bytes(sent: &[u8], own: &Outcome, limit: usize) -> Option<Refused> {
    let ours = all(own);
    if let Some(last) = ours.len().checked_sub(1) {
        let refused = ours[last] == (Answer { status: 400, apps: false });
        if refused && unanswered_from(sent, last).is_some_and(|from| empty_lines(&sent[from..]) > 32) {
            return Some((EMPTY_LINES, last, Asked::Other, None));
        }
        let not_implemented = ours[last] == (Answer { status: 501, apps: false });
        if not_implemented
            && unanswered_from(sent, last).is_some_and(|from| {
                let lines = empty_lines(&sent[from..]);
                let left = limit.saturating_sub(lines);
                lines <= 32 && left > "UPDATEREDIRECTREF".len() && method_length(&sent[from + lines..]) >= left
            })
        {
            return Some((LONG_METHOD, last, Asked::Other, None));
        }
        match framings_of(sent, last) {
            Some((BOTH_FRAMINGS, ..)) if !refused => {}
            Some((EXTRA_CODING | REPEATED_CHUNKED | REPEATED_FIELD | EMPTY_CODING, ..)) if !not_implemented => {}
            Some(class) => return Some(class),
            None => {}
        }
    }
    framings_of(sent, ours.len()).filter(|(class, ..)| matches!(*class, BARE_LF | CHUNK_LINE))
}

/// Every answer a server sent, to the stream and to the last request.
fn all(outcome: &Outcome) -> Vec<Answer> {
    answers(&outcome.wire())
}

/// The bytes before the answer (including any interim response) to request `index`. Like
/// [`answers`], this uses the status lines of the gate app's output to locate answers. If the
/// connection never answered that request, all its bytes are earlier; if it did not answer
/// enough earlier requests, there is no prefix to compare.
fn before_answer(sent: &[u8], index: usize) -> Option<&[u8]> {
    let mut answered = 0;
    for (at, line) in sent.windows(13).enumerate() {
        if let [b'H', b'T', b'T', b'P', b'/', b'1', b'.', b'0' | b'1', b' ', a, b, c, b' '] = line {
            if ![a, b, c].into_iter().all(u8::is_ascii_digit) {
                continue;
            }
            if answered == index {
                return Some(&sent[..at]);
            }
            answered += usize::from([*a, *b, *c] != *b"100");
        }
    }
    (answered == index).then_some(sent)
}

const CONTINUE: &[u8] = b"HTTP/1.1 100 Continue\r\n\r\n";

/// Whether `body` is a chunked body as a server writes one (sizes in hex, no extensions, no
/// trailers), whole or cut short anywhere, with nothing behind its end.
fn chunked_or_cut(body: &[u8]) -> bool {
    let line_end = |rest: &[u8]| b"\r\n".starts_with(&rest[..rest.len().min(2)]);
    let mut at = 0;
    loop {
        let rest = &body[at..];
        if rest.is_empty() {
            return true;
        }
        let digits = rest.iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
        let Some(size) = std::str::from_utf8(&rest[..digits]).ok().and_then(|size| usize::from_str_radix(size, 16).ok()) else {
            return false;
        };
        if !line_end(&rest[digits..]) {
            return false;
        }
        let Some(data) = rest.get(digits + 2..) else { return true };
        if size == 0 {
            return data.len() <= 2 && line_end(data);
        }
        let Some(behind) = data.get(size..) else { return true };
        if !line_end(behind) {
            return false;
        }
        if behind.len() < 2 {
            return true;
        }
        at += digits + 2 + size + 2;
    }
}

/// The end of the captured final response, or zero when none began. A streaming body can be
/// cut short when the app was already writing, but the head must be complete and use CRLF, its
/// framing one a server may send (one `Content-Length` of digits, or a `Transfer-Encoding` of
/// chunks alone, or neither: RFC 9110 section 8.6, RFC 9112 section 6.1; neither on a 204, and no
/// chunks on an HTTP/1.0 answer nor to a request that is not HTTP/1.1, `version` being the
/// request's), and nothing may be
/// behind the body the head frames: any byte behind the answer to a `HEAD` or a status that has
/// no body, whatever lengths its head gives; more than its length (fewer is a cut); anything
/// behind the last chunk. A body with neither framing runs to the close. A 2xx to a `CONNECT`
/// opens a tunnel and is never taken (`asked`, [`Asked`]).
fn bare_lf_reply(wire: &[u8], asked: Asked, version: Option<u8>) -> Option<usize> {
    enum Framing {
        Close,
        Length(usize),
        Chunks,
    }
    let final_reply = wire.strip_prefix(CONTINUE).unwrap_or(wire);
    if final_reply.is_empty() {
        return Some(0);
    }
    let mut headers = [httparse::EMPTY_HEADER; 100];
    let mut response = httparse::Response::new(&mut headers);
    let body = &final_reply[response_head(final_reply, &mut response)?..];
    let code = response.code.filter(|code| *code >= 200)?;
    if asked == Asked::Connect && (200..300).contains(&code) {
        return None;
    }
    let named = |name: &'static str| response.headers.iter().filter(move |field| field.name.eq_ignore_ascii_case(name));
    let (lengths, codings): (Vec<_>, Vec<_>) = (named("content-length").collect(), named("transfer-encoding").collect());
    let framing = match (&lengths[..], &codings[..]) {
        ([], []) => Framing::Close,
        ([length], []) if !length.value.is_empty() && length.value.iter().all(u8::is_ascii_digit) => {
            Framing::Length(std::str::from_utf8(length.value).ok()?.parse().ok()?)
        }
        ([], [coding]) if coding.value.eq_ignore_ascii_case(b"chunked") => Framing::Chunks,
        _ => return None,
    };
    // No framing at all on a 204 (RFC 9110 section 8.6, RFC 9112 section 6.1), and no chunks on
    // an HTTP/1.0 answer, nor on any answer to an HTTP/1.0 request, whose client cannot read them
    // (RFC 9112 section 6.1): the request's version where the answer's is HTTP/1.1.
    let http10 = response.version == Some(0) || version != Some(1);
    if (code == 204 && !matches!(framing, Framing::Close)) || (http10 && matches!(framing, Framing::Chunks)) {
        return None;
    }
    let framed = if asked == Asked::Head || matches!(code, 204 | 304) {
        body.is_empty()
    } else {
        match framing {
            Framing::Close => true,
            Framing::Length(length) => body.len() <= length,
            Framing::Chunks => chunked_or_cut(body),
        }
    };
    framed.then_some(wire.len())
}

/// Check the response to the failed body independently of either connection. Give the fixture
/// the parsed request and the data before the bad line, then an error rather than a successful
/// end of body. In particular `/seen` must report that failure with the request's fingerprint,
/// and `/echo` never yields any data from a failed body.
async fn fixture_body_reply(sent: &[u8], reply: &[u8], (class, index, asked, version): Refused) -> Option<()> {
    use ::http::{HeaderName, HeaderValue, Version};
    use http_body::Body as _;
    use std::io::Write as _;

    let sent = &sent[unanswered_from(sent, index)?..];
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut fields);
    let httparse::Status::Complete(head) = request.parse(sent).ok()? else { return None };
    if version != Some(1) || !matches!(framed(&request), Some(Some(Framed::Chunks))) {
        return None;
    }
    let mut chunks = Vec::new();
    if refused_body(&sent[head..], |data| chunks.push(Ok(Bytes::copy_from_slice(data))))? != class {
        return None;
    }
    let wire = if let Some(final_reply) = reply.strip_prefix(CONTINUE) {
        if !asks_to_continue(&request) {
            return None;
        }
        final_reply
    } else {
        reply
    };
    if wire.is_empty() {
        return Some(());
    }
    // The error both connections give the app for a body that breaks its framing, so a route
    // that says why its body failed says it in the same words.
    chunks.push(Err(crate::h1::body::Broken::Reading));
    let mut replay = ::http::Request::builder().method(request.method?).uri(request.path?).version(Version::HTTP_11);
    let headers = replay.headers_mut()?;
    let mut closes = false;
    for field in request.headers {
        let name = HeaderName::from_bytes(field.name.as_bytes()).ok()?;
        let value = HeaderValue::from_bytes(field.value).ok()?;
        closes |= name == header::CONNECTION
            && field.value.split(|&byte| byte == b',').any(|token| token.trim_ascii().eq_ignore_ascii_case(b"close"));
        headers.append(name, value);
    }
    let mut request = replay.body(Body::from_stream(futures_util::stream::iter(chunks))).ok()?;
    // Both connections' services mark an HTTP/1.1 request read with no `Host` line before the
    // router, whose host check refuses it by that mark.
    crate::security::mark_unnamed(&mut request);
    let (mut expected, mut body) = app().router().oneshot(request).await.unwrap().into_parts();
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut actual = httparse::Response::new(&mut fields);
    let content = &wire[response_head(wire, &mut actual)?..];
    if actual.version != version
        || actual.code != Some(expected.status.as_u16())
        || actual.reason != expected.status.canonical_reason()
    {
        return None;
    }
    let mut actual_headers = ::http::HeaderMap::new();
    for field in actual.headers {
        actual_headers.append(HeaderName::from_bytes(field.name.as_bytes()).ok()?, HeaderValue::from_bytes(field.value).ok()?);
    }
    // The connection can learn that it will close before it sends the head, or while it
    // drains the body after starting the answer. An app or client that asked to close is
    // different: the answer must say so.
    if !expected.headers.contains_key(header::CONNECTION) {
        if closes {
            expected.headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
        } else if actual_headers.get_all(header::CONNECTION).iter().map(HeaderValue::as_bytes).eq([b"close".as_slice()]) {
            actual_headers.remove(header::CONNECTION);
        }
    }
    // The router's head for a `HEAD` is the one sent: it says the length its `GET` would where
    // that is known and none where it is not, and the connection adds none behind it, nor any
    // framing to a 204 or 304. Any other answer the connection frames by its body's size where
    // the app did not: a length where the size is known, chunks where it is not.
    let sends_body = asked != Asked::Head && !matches!(expected.status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED);
    let mut chunked = false;
    if sends_body && !expected.headers.contains_key(header::CONTENT_LENGTH) {
        if let Some(size) = body.size_hint().exact() {
            expected.headers.insert(header::CONTENT_LENGTH, HeaderValue::from(size));
        } else {
            expected.headers.insert(header::TRANSFER_ENCODING, HeaderValue::from_static("chunked"));
            chunked = true;
        }
    }
    expected.headers.insert(header::DATE, HeaderValue::from_static("-"));
    if actual_headers != expected.headers {
        return None;
    }
    let mut wanted = Vec::new();
    if sends_body {
        while let Some(frame) = body.frame().await {
            let Ok(frame) = frame else { return wanted.starts_with(content).then_some(()) };
            let data = frame.into_data().ok()?;
            if chunked && !data.is_empty() {
                write!(&mut wanted, "{:X}\r\n", data.len()).unwrap();
                wanted.extend_from_slice(&data);
                wanted.extend_from_slice(b"\r\n");
            } else {
                wanted.extend_from_slice(&data);
            }
        }
        if chunked {
            wanted.extend_from_slice(b"0\r\n\r\n");
        }
    }
    wanted.starts_with(content).then_some(())
}

/// The stricter rule may explain changed framing or a cut, not a different answer by the app.
/// Check it before giving a body class to the wire and close comparison.
async fn checked_refusal(sent: &[u8], own: &Outcome, refused: Refused) -> Result<Refused, &'static str> {
    let (class, index, ..) = refused;
    if matches!(class, BARE_LF | CHUNK_LINE) {
        let wire = own.wire();
        let mismatch = "the reply to the refused body differs from the fixture's";
        let earlier = before_answer(&wire, index).ok_or(mismatch)?;
        fixture_body_reply(sent, &wire[earlier.len()..], refused).await.ok_or(mismatch)?;
    }
    Ok(refused)
}

/// `long_and_malformed`: the independent evidence for the first class ([`limit_and_grammar`]),
/// or, where `stricter` is the eighth, for hyper's 400 to its head ([`long_method_grammar`]).
/// `stricter`: the class and index of the refused request, where the stream's bytes describe
/// it ([`class_by_bytes`]) and Corten's own count of the rule's refusals says it refused by it:
/// either alone lists nothing. An answer more of the app's is laxer, but for one answer more, to
/// the very request whose body Corten's refused by the second class's rule or the sixth's, which
/// hyper's is still reading, its connection open in both snapshots: the app's answer to a body
/// that failed, judged as the refusal is. A laxer stream this judgment does not list stays laxer.
pub(super) fn judge(hyper: &Outcome, own: &Outcome, long_and_malformed: bool, stricter: Option<Refused>) -> Verdict {
    let to_the_refused_body = |class: &str, index: usize| {
        matches!(class, BARE_LF | CHUNK_LINE)
            && !hyper.closed
            && !hyper.closed_after
            && all(hyper).len() == index
            && all(own).len() == index + 1
    };
    match (differs(hyper, own, long_and_malformed), stricter) {
        (verdict @ (Verdict::Unlisted(_) | Verdict::Laxer(_)), Some(refused @ (class, index, ..)))
            if matches!(verdict, Verdict::Unlisted(_)) || to_the_refused_body(class, index) =>
        {
            refused_as(hyper, own, long_and_malformed, refused, verdict)
        }
        (verdict, _) => verdict,
    }
}

/// [`judge`]'s rule for a stream the stricter class `refused` describes: the bytes before the
/// refused answer the same on both, Corten's answer to it complete and framed as that class takes
/// it, and Corten's connection closed in the snapshot that holds its end, listed; else `verdict`,
/// where it is laxer or where only the close is missing, and unlisted otherwise.
fn refused_as(
    hyper: &Outcome,
    own: &Outcome,
    long_and_malformed: bool,
    (class, index, asked, version): Refused,
    verdict: Verdict,
) -> Verdict {
    let fails = |why| if let Verdict::Laxer(_) = verdict { verdict } else { Verdict::Unlisted(why) };
    let (hypers, ours) = (hyper.wire(), own.wire());
    let (Some(theirs), Some(earlier)) = (before_answer(&hypers, index), before_answer(&ours, index)) else {
        return fails("the bytes before the refused answer differ");
    };
    if theirs != earlier {
        return fails("the bytes before the refused answer differ");
    }
    let reply = &ours[earlier.len()..];
    let end = match class {
        BOTH_FRAMINGS | EMPTY_LINES => empty_refusal(reply, 400).then_some(reply.len()),
        // hyper refuses the same head as too large, or as malformed where that is shown apart
        // from its answer.
        LONG_METHOD
            if !(empty_refusal(&hypers[earlier.len()..], 431)
                || long_and_malformed && empty_refusal(&hypers[earlier.len()..], 400)) =>
        {
            return fails("hyper's answer to the long method is no 431, or 400 of a malformed head, of its own");
        }
        LONG_METHOD | EXTRA_CODING | REPEATED_CHUNKED | REPEATED_FIELD | EMPTY_CODING => {
            empty_refusal(reply, 501).then_some(reply.len())
        }
        BARE_LF | CHUNK_LINE => bare_lf_reply(reply, asked, version),
        _ => unreachable!("not a stricter class: {class}"),
    };
    let Some(end) = end else { return fails("the refused answer is incomplete or misframed") };
    // Use the phase containing the end of the captured final answer, not its status line.
    // Without a final answer, the original stream must have closed on its own.
    let closed = if end == 0 || earlier.len() + end <= own.before.0.len() { own.closed } else { own.closed_after };
    if closed {
        Verdict::Listed(class)
    } else {
        verdict
    }
}

const UNUSED_UPGRADE: &str = "after an unused Upgrade or a refused CONNECT, hyper cuts a parser refusal that own flushes";
const CONNECT_REFUSED: &str = "own refuses a CONNECT tunnel that hyper opens";
const HALF_CLOSE: &str = "behind its client's half-close, own answers what hyper answers only without the half-close";

/// The half-close class (the module's sixth difference; the ninth class in the trace and the
/// pins), for a stream whose client closes its side behind it
/// (`Stream::closes`). `replay`: hyper's outcome for the same writes over the same pipe, with
/// the client's side left open. hyper is silent, or stops, after the half-close where Corten's
/// connection answers: hyper sent a part of what own sent, from its first byte, and both closed
/// before anything was sent behind the stream. The replay must match own before the snapshot,
/// and what it sent there must end with a whole answer, framed by its head (by the replay's
/// close only where it closed there). If it closed, nothing follows; otherwise the later bytes
/// must be only the probe's framed reply. The refused-CONNECT composition is held separately
/// below.
fn half_close_held(sent: &[u8], hyper: &Outcome, replay: &Outcome, own: &Outcome, index: usize) -> bool {
    stops_behind_a_half_close(hyper, own)
        && own.before == replay.before
        && complete_final_reply(sent, &replay.before.0, replay.closed)
        && if replay.closed { replay.after.0.is_empty() } else { replay.closed_after && probe_reply(&replay.after.0, index) }
}

/// Walk response frames and the requests they answer from the beginning, to a response boundary
/// at the end of `wire`. A status-line spelling in an echoed body is just data and cannot start
/// a new response. An interim answer has no framing of its own (RFC 9110 8.6, RFC 9112 6.1).
/// `closed`: the connection closed behind `wire`, which then frames a body without a length.
fn complete_final_reply(sent: &[u8], wire: &[u8], closed: bool) -> bool {
    framed_replies(sent, wire, closed).is_some_and(|answered| answered > 0)
}

/// [`complete_final_reply`]'s walk: how many of the requests in `sent` the answers in `wire`
/// answer, each found where its framing ends the one before it, so a status line inside a body
/// is that body's; `None` where `wire` does not end where an answer does. No answers answer none.
fn framed_replies(mut sent: &[u8], mut wire: &[u8], closed: bool) -> Option<usize> {
    let mut answered = 0;
    loop {
        if wire.is_empty() {
            return Some(answered);
        }
        let mut headers = [httparse::EMPTY_HEADER; 100];
        let mut response = httparse::Response::new(&mut headers);
        let head = response_head(wire, &mut response)?;
        let code = response.code?;
        let body = &wire[head..];
        if code < 200 {
            let framed = response.headers.iter().any(|field| {
                field.name.eq_ignore_ascii_case("content-length") || field.name.eq_ignore_ascii_case("transfer-encoding")
            });
            if code == 101 || framed || body.is_empty() {
                return None;
            }
            wire = body;
            continue; // An interim answer does not consume a request.
        }
        let mut fields = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut fields);
        let parsed = matches!(request.parse(sent), Ok(httparse::Status::Complete(_)));
        if !parsed {
            // A parser refusal can answer bytes that never formed a request. It must be the
            // last response, framed the same way as the other refusal classes.
            return (!sent.is_empty() && code >= 400 && empty_refusal(wire, code)).then_some(answered + 1);
        }
        if request.method == Some("CONNECT") && (200..300).contains(&code) {
            // A tunnel begins behind the head (RFC 9112 6.3): what follows is no body, as
            // behind a 101.
            return None;
        }
        let size = if request.method == Some("HEAD") || matches!(code, 204 | 304) {
            Some(0)
        } else {
            response_body_size(&response, body, closed)
        };
        let rest = size.and_then(|size| body.get(size..))?;
        answered += 1;
        if rest.is_empty() {
            return Some(answered);
        }
        sent = &sent[unanswered_from(sent, 1)?..];
        wire = rest;
    }
}

fn response_body_size(response: &httparse::Response<'_, '_>, body: &[u8], closed: bool) -> Option<usize> {
    let named = |name: &'static str| response.headers.iter().filter(move |field| field.name.eq_ignore_ascii_case(name));
    let mut lengths = named("content-length");
    let mut codings = named("transfer-encoding");
    match (lengths.next(), codings.next()) {
        (Some(length), None) if lengths.next().is_none() && length.value.iter().all(u8::is_ascii_digit) => {
            std::str::from_utf8(length.value).ok()?.parse().ok()
        }
        (None, Some(coding)) if codings.next().is_none() && coding.value.eq_ignore_ascii_case(b"chunked") => {
            let end = chunked(body)?;
            chunked_or_cut(&body[..end]).then_some(end)
        }
        // For a close-delimited body, the replay's close frames its end.
        (None, None) => closed.then_some(body.len()),
        _ => None,
    }
}

const CLOSING_HTTP10: &str = "a closing HTTP/1.0 answer omits a misleading keep-alive token";

/// Find the final answer by framing, not by searching for status lines in a body.
/// Both clients saw EOF before the probe. The common accepted prefix must contain every
/// answered request in full unless both clients sent FIN after the final request head and
/// before the end of its fixed-length upload. Require complete response framing and grounds
/// for the close independent of the token being removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClosingHttp10 {
    Independent,
    /// The open replay must keep the token, or for a cut upload wait at this response boundary.
    Fin {
        cut_reply_at: Option<usize>,
    },
}

fn closing_http10_difference(
    sent: &[u8],
    own_sent: &[u8],
    hyper: &Outcome,
    own: &Outcome,
    both_sent_fin: bool,
) -> Option<ClosingHttp10> {
    if ![hyper, own].iter().all(|side| side.closed && side.closed_after && side.after.0.is_empty()) {
        return None;
    }
    let common = if sent.starts_with(own_sent) {
        own_sent
    } else if own_sent.starts_with(sent) {
        sent
    } else {
        return None;
    };
    let wire = hyper.before.0.as_slice();
    let (from, line, value, why) = closing_http10_line(common, wire, both_sent_fin && sent == own_sent)?;
    let tokens: Vec<_> = value.split(|byte| *byte == b',').map(<[u8]>::trim_ascii).collect();
    // The joined wire field does not identify the app's original field boundaries. Only
    // normalize a list whose spacing is already canonical; the encoder can preserve the
    // original spacing of an untouched field inside a joined line.
    if tokens.iter().any(|token| token.is_empty())
        || tokens.join(&b", "[..]) != value
        || !tokens.iter().any(|token| token.eq_ignore_ascii_case(b"keep-alive"))
    {
        return None;
    }
    let tokens: Vec<_> = tokens.into_iter().filter(|token| !token.eq_ignore_ascii_case(b"keep-alive")).collect();
    let mut expected = wire[..from].to_vec();
    if !tokens.is_empty() {
        expected.extend_from_slice(b"connection: ");
        expected.extend_from_slice(&tokens.join(&b", "[..]));
        expected.extend_from_slice(b"\r\n");
    }
    expected.extend_from_slice(&wire[from + line..]);
    (expected == own.before.0).then_some(why)
}

fn closing_http10_line<'a>(mut sent: &[u8], wire: &'a [u8], sent_fin: bool) -> Option<(usize, usize, &'a [u8], ClosingHttp10)> {
    let mut pos = 0;
    loop {
        let reply = wire.get(pos..)?;
        let mut fields = [httparse::EMPTY_HEADER; 100];
        let mut response = httparse::Response::new(&mut fields);
        let head = response_head(reply, &mut response)?;
        let code = response.code?;
        let body = &reply[head..];
        let named = |name: &str| response.headers.iter().any(|field| field.name.eq_ignore_ascii_case(name));
        if code == 100 && !named("content-length") && !named("transfer-encoding") {
            pos += head;
            continue;
        }
        let mut fields = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut fields);
        let httparse::Status::Complete(request_head) = request.parse(sent).ok()? else { return None };
        if code < 200 || request.method == Some("CONNECT") && code < 300 {
            return None;
        }
        let has_body = request.method != Some("HEAD") && !matches!(code, 204 | 304);
        let end = if has_body { response_body_size(&response, body, true)? } else { 0 };
        let rest = body.get(end..)?;
        // This exception needs its own proof of the request boundary, not the first
        // length picked by the general request walker.
        let size = exact_fixed_request_body(request.headers)?;
        let received = sent.len() - request_head;
        let next = (size <= received).then(|| request_head + size);
        if !rest.is_empty() {
            pos += head + end;
            sent = &sent[next?..];
            continue;
        }
        if response.version != Some(0) || request.version != Some(0) || named("transfer-encoding") {
            return None;
        }
        if response.headers.iter().filter(|field| field.name.eq_ignore_ascii_case("connection")).count() != 1 {
            return None;
        }
        // The raw response may veto reuse, but the request parser ignores opaque fields.
        // The exception does not try to reconcile differing parsers for such requests.
        if request.headers.iter().any(|field| {
            field.name.eq_ignore_ascii_case("connection")
                && !http::HeaderValue::from_bytes(field.value).is_ok_and(|value| value.to_str().is_ok())
        }) {
            return None;
        }
        let says = |fields: &[httparse::Header<'_>], token: &[u8]| {
            fields
                .iter()
                .filter(|field| field.name.eq_ignore_ascii_case("connection"))
                .any(|field| field.value.split(|byte| *byte == b',').any(|value| value.trim_ascii().eq_ignore_ascii_case(token)))
        };
        // A cut upload or a reply whose framing would otherwise permit reuse needs the FIN.
        // The FIN cannot stand in for another request that remains unanswered.
        let can_reuse = !says(request.headers, b"close")
            && says(request.headers, b"keep-alive")
            && !says(response.headers, b"close")
            && (!has_body || named("content-length"));
        let why = if next.is_none() || can_reuse {
            if !sent_fin || size < received {
                return None;
            }
            ClosingHttp10::Fin { cut_reply_at: next.is_none().then_some(pos) }
        } else {
            ClosingHttp10::Independent
        };
        let mut offset = pos;
        let mut found = None;
        for line in reply[..head].split_inclusive(|byte| *byte == b'\n') {
            if let Some(value) = line.strip_prefix(b"connection: ").and_then(|line| line.strip_suffix(b"\r\n")) {
                if found.is_some() {
                    return None;
                }
                found = Some((offset, line.len(), value, why));
            }
            offset += line.len();
        }
        return found;
    }
}

fn exact_fixed_request_body(fields: &[httparse::Header<'_>]) -> Option<usize> {
    if fields.iter().any(|field| field.name.eq_ignore_ascii_case("transfer-encoding")) {
        return None;
    }
    let mut lengths = fields.iter().filter(|field| field.name.eq_ignore_ascii_case("content-length"));
    let Some(length) = lengths.next() else { return Some(0) };
    if lengths.next().is_some() || length.value.is_empty() || !length.value.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(length.value).ok()?.parse().ok()
}

#[test]
fn closing_http10_lists_only_the_final_keep_alive_token_difference() {
    let keep = b"GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\n";
    let close = b"GET / HTTP/1.0\r\n\r\n";
    let outcome = |wire: &str| Outcome { before: wire.into(), closed: true, after: Sent::default(), closed_after: true };
    let difference = |sent: &[u8], other: &[u8], hyper: &Outcome, own: &Outcome| {
        closing_http10_difference(sent, other, hyper, own, false).is_some()
    };
    let hyper = outcome("HTTP/1.0 200 OK\r\nconnection: keep-alive\r\n\r\ndata");
    let own = outcome("HTTP/1.0 200 OK\r\n\r\ndata");
    assert!(difference(keep, keep, &hyper, &own));
    assert!(!difference(keep, close, &hyper, &own));
    let ahead = [keep.as_slice(), b"GET / HTTP/1.1\r\nhost: local\r\n\r\n"].concat();
    assert!(difference(keep, &ahead, &hyper, &own));
    assert!(!difference(&keep[..keep.len() - 1], &ahead, &hyper, &own));
    assert!(!difference(keep, keep, &hyper, &Outcome { closed: false, ..own }));
    for different in ["HTTP/1.0 200 OK\r\nx-extra: yes\r\n\r\ndata", "HTTP/1.0 200 OK\r\n\r\nchanged"] {
        assert!(!difference(keep, keep, &hyper, &outcome(different)));
    }
    for (value, result, listed) in
        [("keep-alive, X, Y", "X, Y", true), ("keep-alive, X  , Y", "X  , Y", false), ("keep-alive, X  , Y", "X, Y", false)]
    {
        let hyper = outcome(&format!("HTTP/1.0 200 OK\r\nconnection: {value}\r\n\r\ndata"));
        let own = outcome(&format!("HTTP/1.0 200 OK\r\nconnection: {result}\r\n\r\ndata"));
        assert_eq!(difference(keep, keep, &hyper, &own), listed, "{value:?} to {result:?}");
    }
    for length in [4, 5] {
        let hyper =
            outcome(&format!("HTTP/1.0 200 OK\r\nconnection: Keep-Alive, x-test\r\ncontent-length: {length}\r\n\r\ndata"));
        let own = outcome(&format!("HTTP/1.0 200 OK\r\nconnection: x-test\r\ncontent-length: {length}\r\n\r\ndata"));
        assert!(!difference(keep, keep, &hyper, &own));
        assert_eq!(difference(close, close, &hyper, &own), length == 4);
    }
    let hyper = outcome("HTTP/1.1 200 OK\r\nconnection: keep-alive\r\n\r\ndata");
    let own = outcome("HTTP/1.1 200 OK\r\n\r\ndata");
    assert!(!difference(close, close, &hyper, &own));
    let hyper = outcome("HTTP/1.0 200 OK\r\n\r\nHTTP/1.0 200 OK\r\nconnection: keep-alive\r\n\r\n");
    let own = outcome("HTTP/1.0 200 OK\r\n\r\nHTTP/1.0 200 OK\r\n\r\n");
    assert!(!difference(keep, keep, &hyper, &own));
}

#[test]
fn closing_http10_refuses_unproved_framing_even_without_fin() {
    let hyper = closed_with(b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\nconnection: keep-alive\r\n\r\ndata");
    let own = closed_with(b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\n\r\ndata");
    let base = b"POST / HTTP/1.0\r\ncontent-length: 4\r\n\r\ndata";
    assert_eq!(closing_http10_difference(base, base, &hyper, &own, false), Some(ClosingHttp10::Independent));
    // These are in-memory judge inputs, not requests sent to either server.
    for sent in [
        &b"POST / HTTP/1.0\r\ncontent-length: 4\r\ncontent-length: 5\r\n\r\ndata"[..],
        &b"POST / HTTP/1.0\r\ncontent-length: 4, 5\r\n\r\ndata"[..],
        &b"POST / HTTP/1.0\r\ntransfer-encoding: chunked\r\n\r\n0\r\n\r\n"[..],
        &b"POST / HTTP/1.0\r\nconnection: close, \xff\r\nconnection: keep-alive\r\ncontent-length: 4\r\n\r\ndata"[..],
    ] {
        assert_eq!(closing_http10_difference(sent, sent, &hyper, &own, false), None, "{sent:?}");
    }
}

#[test]
fn closing_http10_requires_both_fins_when_the_request_would_otherwise_keep_its_connection() {
    let hyper = closed_with(b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\nconnection: keep-alive\r\n\r\ndata");
    let own = closed_with(b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\n\r\ndata");
    let get = b"GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\n";
    let post = b"POST / HTTP/1.0\r\nconnection: keep-alive\r\ncontent-length: 5\r\n\r\npart";
    for (sent, cut_reply_at) in [(&get[..], None), (&post[..], Some(0))] {
        assert_eq!(closing_http10_difference(sent, sent, &hyper, &own, true), Some(ClosingHttp10::Fin { cut_reply_at }));
        assert_eq!(closing_http10_difference(sent, sent, &hyper, &own, false), None);
    }
    let pipelined = [get.as_slice(), get.as_slice()].concat();
    assert_eq!(closing_http10_difference(&pipelined, &pipelined, &hyper, &own, true), None);
    assert_eq!(closing_http10_difference(get, &pipelined, &hyper, &own, true), None);
    let ambiguous = b"POST / HTTP/1.0\r\nconnection: keep-alive\r\ncontent-length: 5\r\ncontent-length: 6\r\n\r\npart";
    assert_eq!(closing_http10_difference(ambiguous, ambiguous, &hyper, &own, true), None);
    let cut = closed_with(b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\n\r\ndat");
    assert_eq!(closing_http10_difference(post, post, &hyper, &cut, true), None);
}

fn holds_http10_fin(replay: &Exchange, sent: &[u8], expected_before_probe: &[u8]) -> bool {
    !replay.outcome.closed
        && !replay.sent_fin
        && replay.submitted[..replay.submitted.len() - replay.probe] == *sent
        && replay.outcome.before.0 == expected_before_probe
}

#[tokio::test(start_paused = true)]
async fn closing_http10_replay_must_stay_open_before_the_probe() {
    let sent = b"GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\n";
    let wire = b"HTTP/1.0 200 OK\r\ncontent-length: 4\r\nconnection: keep-alive\r\n\r\ndata";
    let stream = Stream { index: 0, writes: vec![sent.to_vec()], closes: false, pipe: WIDE };
    for closes_early in [false, true] {
        let (connect, mut accept) = tokio::sync::mpsc::unbounded_channel::<DuplexStream>();
        let peer = tokio::spawn(async move {
            let mut peer = accept.recv().await.unwrap();
            let mut request = vec![0; sent.len()];
            peer.read_exact(&mut request).await.unwrap();
            assert_eq!(request, sent);
            peer.write_all(wire).await.unwrap();
            if !closes_early {
                let probe = last_request(0);
                let mut request = vec![0; probe.len()];
                peer.read_exact(&mut request).await.unwrap();
                assert_eq!(request, probe.as_bytes());
            }
        });
        let replay = observed_exchange(&connect, &stream).await;
        peer.await.unwrap();
        assert_eq!(holds_http10_fin(&replay, sent, wire), !closes_early);
        assert!(!holds_http10_fin(&replay, sent, b""));
        assert!(!holds_http10_fin(&replay, b"", wire));
    }
}

/// The probe uses a query that no generated request carries. `seen` includes that query, the
/// exact request head and the empty body in its hash. Require its one complete length-framed
/// response: a snapshot in the middle of an original head or body is not a message boundary.
fn probe_reply(wire: &[u8], index: usize) -> bool {
    let mut headers = [httparse::EMPTY_HEADER; 100];
    let mut response = httparse::Response::new(&mut headers);
    let Some(head) = response_head(wire, &mut response) else { return false };
    let body = &wire[head..];
    let named = |name: &'static str| response.headers.iter().filter(move |header| header.name.eq_ignore_ascii_case(name));
    let mut lengths = named("content-length");
    response.code == Some(200)
        && named("transfer-encoding").next().is_none()
        && lengths.next().is_some_and(|length| length.value == body.len().to_string().as_bytes())
        && lengths.next().is_none()
        && body == probe_body(index).as_bytes()
}

fn probe_body(index: usize) -> String {
    let mut state = 0xcbf2_9ce4_8422_2325;
    let target = format!("/seen?last={index}");
    for field in [b"GET".as_slice(), target.as_bytes(), b"HTTP/1.1", b"host", b"localhost", b"connection", b"close", b""] {
        mix(&mut state, field);
    }
    format!("seen {state:016x} body 0")
}

/// hyper sent a part of what own sent, from its first byte, and both closed before anything
/// was sent behind the stream.
pub(super) fn stops_behind_a_half_close(hyper: &Outcome, own: &Outcome) -> bool {
    hyper.closed
        && own.closed
        && hyper.after.0.is_empty()
        && own.after.0.is_empty()
        && refusal_prefix(&hyper.before.0)
            .is_some_and(|prefix| prefix.len() < own.before.0.len() && own.before.0.starts_with(&prefix))
}

/// The half-close class where the replay differs from own by a refused tunnel alone (the
/// module's fifth difference, [`CONNECT_REFUSED`]): the last request own
/// answers behind the half-close is a `CONNECT` it refuses and hyper, without the half-close,
/// tunnels. Each answering connection must have accepted the whole head. Everything before
/// the refusal is held exact, as [`switch_difference_observed`] requires of the fifth class.
fn half_close_held_behind_a_refused_connect(
    (own_sent, replay_sent): (&[u8], &[u8]),
    hyper: &Outcome,
    replay: &Outcome,
    own: &Outcome,
) -> bool {
    stops_behind_a_half_close(hyper, own)
        && matches!(
            switch_difference_observed(own_sent, (replay_sent, usize::MAX), replay, own),
            Some(SwitchDifference::ConnectRefused)
        )
}

/// The half-close class where the replay differs from own by a stricter class alone ([`BARE_LF`],
/// [`BOTH_FRAMINGS`], [`EXTRA_CODING`], [`CHUNK_LINE`], [`EMPTY_LINES`] or [`LONG_METHOD`]): the last request own
/// answers behind the half-close is one it refuses by that class's rule and hyper, without the
/// half-close, reads. `stricter` is that class as [`judged`] finds it, by the refused request's
/// bytes and Corten's own count of the rule's refusals, and the replay is held to own as [`judge`]
/// holds hyper to own for a stream of that class: the bytes before the refused answer exact, the
/// answer complete and the close behind it, and for the eighth class the replay's 400 only where
/// the head it refused is shown malformed in `sent` ([`long_method_grammar`]). The two classes
/// together and nothing else. As for the other half-close compositions, the answers before the
/// refused one are walked by their framing over `sent`, the bytes the replay accepted
/// ([`framed_replies`]), and must answer exactly the requests before the refused one: not an
/// answer cut short of its length, nor a successful `CONNECT`.
async fn half_close_held_behind_a_stricter_refusal(
    sent: &[u8],
    (hyper, replay, own): (&Outcome, &Outcome, &Outcome),
    stricter: Option<Refused>,
    wide_hyper: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
) -> bool {
    let Some((class, index, ..)) = stricter else { return false };
    if !stops_behind_a_half_close(hyper, own)
        || !before_answer(&replay.wire(), index).is_some_and(|prior| framed_replies(sent, prior, false) == Some(index))
    {
        return false;
    }
    let long_and_malformed = class == LONG_METHOD && long_method_grammar(replay, sent, wide_hyper).await;
    judge(replay, own, long_and_malformed, stricter) == Verdict::Listed(class)
}

/// The half-close class where the last request own answers is one whose body the client's end
/// cut: its head is whole in the stream and what follows is the start of the body that head
/// frames, cut short and not malformed where it stops ([`cut_short`]), so it fails the app's read
/// and own closes behind what the app had answered (`docs/design.md#own-http1-half-close`). That
/// answer is not whole, so the replay without the half-close cannot end with one as
/// [`half_close_held`] requires, and the request sent behind the stream goes into the body the
/// replay still reads, unanswered. So: hyper stops where own goes on, the replay sent exactly
/// own's bytes before the snapshot, nothing after, and had not closed by then, still waiting for
/// the body; the answers before the last one walk by their framing to exactly the requests before
/// the cut one, but for a `100 Continue` behind them that the cut request asked for
/// ([`asks_to_continue`]); own's last answer is a final one; and own's bytes from the start of
/// that request's answer (its `100 Continue` with them) are, byte for byte but `Date`, what
/// hyper's connection sends that request sent alone (from its first byte to the stream's end)
/// with its client's end behind it, closing behind.
async fn half_close_held_behind_an_unfinished_body<I: CaptureIo>(
    stream: &Stream,
    hyper: &Outcome,
    replay: &Outcome,
    own: &Outcome,
    hyper_server: &PipeSender<I>,
) -> bool {
    if !stream.closes
        || !stops_behind_a_half_close(hyper, own)
        || own.before != replay.before
        || replay.closed
        || !replay.after.0.is_empty()
    {
        return false;
    }
    let Some((prior, last)) = final_head(&own.before.0) else { return false };
    let status = last.get(9..12).and_then(|code| std::str::from_utf8(code).ok()?.parse::<u16>().ok());
    if !status.is_some_and(|code| code >= 200) {
        return false;
    }
    let body = stream.bytes();
    let (before, interim) = match framed_replies(&body, prior, false) {
        Some(_) => (prior, false),
        None => match prior.strip_suffix(CONTINUE) {
            Some(before) => (before, true),
            None => return false,
        },
    };
    let Some(answered) = framed_replies(&body, before, false) else { return false };
    let Some(from) = unanswered_from(&body, answered) else { return false };
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut fields);
    let Ok(httparse::Status::Complete(head)) = request.parse(&body[from..]) else { return false };
    if (interim && !asks_to_continue(&request)) || !cut_short(&request, &body[from + head..]) {
        return false;
    }
    let alone = Stream { index: stream.index, writes: vec![body[from..].to_vec()], closes: true, pipe: WIDE };
    let theirs = exchange(hyper_server, &alone).await;
    theirs.closed && theirs.after.0.is_empty() && theirs.before.0 == own.before.0[before.len()..]
}

/// The body a request's head frames, as the request parser reads its framing (RFC 9112 section
/// 6.3, `crate::h1::head`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framed {
    Length(u64),
    Chunks,
}

/// [`Framed`] for `request`: chunks for a single bare `chunked` on HTTP/1.1,
/// with no `Content-Length`; a length where every `Content-Length` line is the same number in
/// digits alone, no more than `u64::MAX - 2`, and there is no `Transfer-Encoding`; `Some(None)` for
/// neither line; `None` for framing that parser refuses (a coding other than chunked last, chunks
/// on HTTP/1.0, a length of anything but digits or past that bound, two lengths that differ, or
/// both lines).
fn framed(request: &httparse::Request<'_, '_>) -> Option<Option<Framed>> {
    let named = |name: &'static str| request.headers.iter().filter(move |field| field.name.eq_ignore_ascii_case(name));
    let digits = |value: &[u8]| {
        (!value.is_empty() && value.iter().all(u8::is_ascii_digit))
            .then(|| std::str::from_utf8(value).ok()?.parse::<u64>().ok())
            .flatten()
    };
    let mut lengths = named("content-length").map(|field| digits(field.value));
    let mut codings = named("transfer-encoding");
    match (lengths.next(), codings.next()) {
        (None, None) => Some(None),
        (Some(first), None) => {
            // Above this the parser refuses the head as too large, before any line behind.
            let first = first.filter(|length| *length <= u64::MAX - 2)?;
            lengths.all(|other| other == Some(first)).then_some(Some(Framed::Length(first)))
        }
        (None, Some(coding)) => {
            (request.version == Some(1) && codings.next().is_none() && coding.value.eq_ignore_ascii_case(b"chunked"))
                .then_some(Some(Framed::Chunks))
        }
        (Some(_), Some(_)) => None,
    }
}

/// Whether `request` asked for a `100 Continue` (RFC 9110 section 10.1.1): HTTP/1.1, with content
/// its head frames as the request parser takes framing ([`framed`]: chunks, or a length above zero),
/// and `100-continue` on the last `Expect` line, as both connections read it.
fn asks_to_continue(request: &httparse::Request<'_, '_>) -> bool {
    request.version == Some(1)
        && matches!(framed(request), Some(Some(Framed::Chunks | Framed::Length(1..))))
        && request
            .headers
            .iter()
            .rfind(|field| field.name.eq_ignore_ascii_case("expect"))
            .is_some_and(|expect| expect.value.eq_ignore_ascii_case(b"100-continue"))
}

/// Whether `body`, the bytes behind `request`'s head, is the start of the body that head frames as
/// the request parser takes framing ([`framed`]) and not all of it: a length more than `body` holds,
/// or chunks as RFC 9112 section 7.1 has them, cut anywhere before the empty line that ends their
/// trailers. A body that breaks its framing where it stops, framing that parser refuses, or a head
/// framed neither way, is not cut short.
fn cut_short(request: &httparse::Request<'_, '_>, body: &[u8]) -> bool {
    match framed(request) {
        Some(Some(Framed::Length(length))) => u64::try_from(body.len()).is_ok_and(|came| came < length),
        Some(Some(Framed::Chunks)) => chunks_cut_short(body),
        _ => false,
    }
}

/// [`cut_short`] for a chunked body. A whole size line has its extensions as the grammar has them,
/// a whole trailer line is a field line, and the sizes add up without wrapping; a size the end cut
/// still fits in a size, a size line the end cut, finished in as few bytes as it can be (an
/// extension the end cut made whole as shortly as it can be, then the CRLF), ends with its chunk
/// data behind it at an offset this walk holds (a `usize`, a bound of this walker's and not of the
/// connection's reader or of RFC 9112 section 7.1), and any other line the end cut is the start
/// of one some bytes behind could finish: extensions as the grammar has them
/// ([`extensions_begun`]), or a field line ([`field_line_begun`]), or, cut at its CR, which only
/// its LF can follow, that line whole. Neither grammar has a CR anywhere else in the line.
fn chunks_cut_short(body: &[u8]) -> bool {
    let mut at = 0;
    loop {
        let rest = &body[at..];
        let digits = rest.iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
        let size = (digits > 0).then(|| usize::from_str_radix(std::str::from_utf8(&rest[..digits]).ok()?, 16).ok()).flatten();
        // Whether the size line the end cut, finished in `line` bytes, the fewest it can take, and
        // its chunk data behind it still end at an offset this walk holds (a `usize`): a bound of
        // this walker's offsets on the end of the chunk data, not of the chunk with its CRLF, nor
        // of the connection's reader nor of RFC 9112 section 7.1.
        let fits = |line: usize, size: usize| at.checked_add(line).and_then(|data| data.checked_add(size)).is_some();
        if digits == rest.len() {
            // A size line cut in its size: more digits can finish it while it is still a size, and
            // its CRLF and chunk data behind it fit.
            return digits == 0 || size.is_some_and(|size| fits(digits + 2, size));
        }
        let Some(size) = size else { return false };
        let Some(end) = find(rest, b"\n") else {
            let cut = &rest[digits..];
            // Cut at its CR, the line is whole but for its LF; else the fewest bytes that make its
            // extensions whole, and its CRLF.
            let line = match cut.strip_suffix(b"\r") {
                Some(whole) => extensions(whole).then_some(rest.len() + 1),
                None => extensions_begun(cut).map(|ending| rest.len() + ending + 2),
            };
            return line.is_some_and(|line| fits(line, size));
        };
        if rest[end - 1] != b'\r' || !extensions(&rest[digits..end - 1]) {
            return false;
        }
        at += end + 1;
        if size == 0 {
            // The trailers, each a field line ending in CRLF, to the empty line that ends the body.
            loop {
                let rest = &body[at..];
                let Some(end) = find(rest, b"\n") else {
                    return rest
                        .strip_suffix(b"\r")
                        .map_or_else(|| field_line_begun(rest), |line| line.is_empty() || field_line(line));
                };
                if end == 0 || rest[end - 1] != b'\r' || end == 1 || !field_line(&rest[..end - 1]) {
                    return false;
                }
                at += end + 1;
            }
        }
        let Some(next) = at.checked_add(size) else { return false };
        match body.get(next..) {
            None | Some([] | [b'\r']) => return true,
            Some([b'\r', b'\n', ..]) => at = next + 2,
            Some(_) => return false,
        }
    }
}

/// The fewest bytes behind `begun`, what a size line holds behind its size where the end cut it
/// before its CR, that make it extensions as RFC 9112 section 7.1.1 has them ([`extensions`]);
/// `None` where no bytes can. Wherever the grammar can be cut, the shortest of these endings
/// finishes it, and they are tried shortest first: none (behind a name or a value), a byte of a
/// name or a value (behind a `;` or an `=`), a quote (in a quoted value), an escaped byte and a
/// quote (behind a backslash in one), or another extension (behind blanks).
fn extensions_begun(begun: &[u8]) -> Option<usize> {
    ["", "x", "\"", "x\"", ";x"].into_iter().find(|ending| extensions(&[begun, ending.as_bytes()].concat())).map(str::len)
}

/// Whether `line`, what a whole size line holds behind its size without its CRLF, is extensions as
/// RFC 9112 section 7.1.1 has them.
fn extensions(line: &[u8]) -> bool {
    let blank = |mut at: usize| {
        while matches!(line.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        at
    };
    in_the_grammar(line, blank)
}

/// Whether `line`, without its CRLF, is a field line (RFC 9112 section 5, RFC 9110 section 5.5): a
/// token for its name, a colon, and bytes a field's value holds (visible ones, obs-text, spaces and
/// tabs).
fn field_line(line: &[u8]) -> bool {
    let name = method_length(line);
    name > 0 && line.get(name) == Some(&b':') && line[name + 1..].iter().all(|byte| field_byte(*byte))
}

/// Whether `begun`, where the end cut a trailer line before its CR, is the start of a field line
/// ([`field_line`]), or of the empty line that ends the body.
fn field_line_begun(begun: &[u8]) -> bool {
    let name = method_length(begun);
    name == begun.len() || (name > 0 && begun[name] == b':' && begun[name + 1..].iter().all(|byte| field_byte(*byte)))
}

fn field_byte(byte: u8) -> bool {
    matches!(byte, b'\t' | b' ' | 0x21..=0x7e | 0x80..=0xff)
}

/// The tenth class in the trace and the pins (the module's seventh difference): behind the point
/// where hyper's connection closed, Corten's answers more requests,
/// each read whole, as hyper's answers the same requests on a connection of their own. hyper's
/// closes after a client's write half-close with a complete request still unanswered (RFC 9112
/// section 9.6), or behind an answer to a request whose body the app left unread and hyper had
/// not read to its end, which Corten's reads to its end by its framing and reads on (RFC 9110
/// section 10.1.1, RFC 9112 section 6.3). The last of those may be a head Corten's refuses with
/// its own 400 and closes behind, as RFC 9112 section 2.2 says a server should.
pub(super) const ANSWERED_ON: &str = "own answers requests it read whole behind which hyper closes, as hyper answers them alone";

/// [`answered_on_observed`] for controls with one shared set of request bytes.
async fn answered_on(
    sent: &[u8],
    stream: &Stream,
    hyper: &Outcome,
    own: &Outcome,
    hyper_server: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
) -> bool {
    answered_on_observed((sent, sent), stream, hyper, own, hyper_server).await
}

/// Whether `own` differs from `hyper` by [`ANSWERED_ON`] alone, walking each side's captured
/// input separately. `hyper_server` serves hyper's connection under the stream's limit on a head.
/// hyper's connection closed before the last
/// request with nothing after, and what it sent is all Corten's sent before that request, or all
/// of it up to a status line, ending with a whole answer where its answers' framing ends; hyper's
/// last answer is the app's, never a refusal of its connection's own; where that answer says it
/// closes, it is to a request with content its head frames ([`left_a_body`]) not answered by the
/// app's `/close`, so the close is hyper's own behind a body the app left unread, and Corten's is
/// the same answer without that line; hyper's last answer saying it closes for any other request
/// is not listed. No request it answered asks to close.
/// Corten's answers more requests. Their heads must be in its captured bytes; only the rest of
/// the final body may come from the planned writes when it closes early, as described below.
/// None but the last asks to close, each request is framed as the request parser takes framing and
/// each chunked body among them whole in the grammar of RFC 9112 section 7.1, inside the
/// connection's limits on a body, to where the walk ends ([`bodies_in_the_grammar`]), and those
/// answers are the bytes hyper's connection sends for the same requests sent alone, in one write
/// over a wide pipe: the answers before the gate's last
/// request, and, where Corten's answered that one too, its answer and close. Where Corten's did
/// not, the client closed its side behind the stream, with no whole request and no bytes the
/// request parser refuses as a head ([`refused_as_a_head`]) left in the stream behind those
/// Corten's answered, or the last request Corten's answered asked to close and
/// hyper's closes behind it alone too, and Corten's closed behind its answers;
/// or Corten's closed behind them for none of those, where hyper's, given the same requests in
/// the stream's own writes over its pipe, sends the same answers and closes behind them too (an
/// answer to a body that had not all come); or
/// Corten's last answer is its own 400 to bytes behind them that the common parser refuses as a
/// head for a reason other than too many lines (which are a head too large), which hyper's refuses
/// alone with the same bytes and closes behind.
async fn answered_on_observed<I: CaptureIo>(
    (hyper_sent, sent): (&[u8], &[u8]),
    stream: &Stream,
    hyper: &Outcome,
    own: &Outcome,
    hyper_server: &PipeSender<I>,
) -> bool {
    if !hyper.closed || !hyper.after.0.is_empty() {
        return false;
    }
    let Some((earlier, last)) = final_head(&hyper.before.0) else { return false };
    // hyper's last answer is the app's: behind a refusal of hyper's connection's own, of a head or
    // of its framing, nothing is answered on (RFC 9112 sections 2.2 and 6.3), whatever line that
    // refusal carries.
    if !answers(last).first().is_some_and(|answer| answer.apps) {
        return false;
    }
    let Some(head_end) = find(last, b"\r\n\r\n") else { return false };
    const CLOSES: &[u8] = b"\r\nconnection: close";
    let theirs: Cow<'_, [u8]> = match find(&last[..head_end + 2], b"\r\nconnection: close\r\n") {
        // The close hyper adds behind an answer to a request with a body the app left unread
        // (RFC 9112 section 9.3), never one the app's answer asks for itself.
        Some(at) if left_a_body(hyper_sent, answers(&hyper.before.0).len()) => {
            Cow::Owned([earlier, &last[..at], &last[at + CLOSES.len()..]].concat())
        }
        Some(_) => return false,
        None => Cow::Borrowed(&hyper.before.0),
    };
    let Some(more) = own.before.0.strip_prefix(&theirs[..]) else { return false };
    // What hyper's sent ends where an answer does, each found by its framing.
    if framed_replies(hyper_sent, &theirs, false) != Some(answers(&theirs).len()) {
        return false;
    }
    // Where Corten's sent nothing more before the gate's last request, its one answer more is to
    // that request alone.
    if if more.is_empty() { own.after.0.is_empty() } else { !more.starts_with(b"HTTP/1.") } {
        return false;
    }
    let answered = answers(&theirs).len();
    let mine = all(own);
    let ours = mine.len();
    if ours <= answered {
        return false;
    }
    // The answers on both carry the requests' own wish to close: none before the extra ones.
    let asks_close = |request: &httparse::Request<'_, '_>| {
        let close = request.headers.iter().any(|field| {
            field.name.eq_ignore_ascii_case("connection")
                && field.value.split(|byte| *byte == b',').any(|token| token.trim_ascii().eq_ignore_ascii_case(b"close"))
        });
        let keep_alive = request.headers.iter().any(|field| {
            field.name.eq_ignore_ascii_case("connection")
                && field.value.split(|byte| *byte == b',').any(|token| token.trim_ascii().eq_ignore_ascii_case(b"keep-alive"))
        });
        close || (request.version == Some(0) && !keep_alive)
    };
    let body = stream.bytes();
    // A close after an app answer can stop the planned writes inside the final body. Only
    // complete that body from the plan, never a head, an earlier body or the probe. The full
    // body still must pass the strict walk, and the replay must reproduce the answer and close.
    let cut_in_body = sent.len() < body.len()
        && own.closed
        && own.after.0.is_empty()
        && !stream.closes
        && mine[ours - 1].apps
        && request_with_body(sent, ours).is_some()
        && unanswered_from(sent, ours).is_none();
    let walk = if cut_in_body { &body } else { sent };
    let mut closing = Vec::new();
    let read = after_requests(walk, ours, |request| closing.push(asks_close(request)));
    // A head the common parser refuses, for a reason other than its count of lines.
    let malformed = |head: &[u8]| {
        let mut fields = [httparse::EMPTY_HEADER; 100];
        matches!(httparse::Request::new(&mut fields).parse(head), Err(error) if error != httparse::Error::TooManyHeaders)
    };
    let refused = read.is_none() && own.after.0.is_empty() && mine[ours - 1] == (Answer { status: 400, apps: false }) && {
        closing.clear();
        after_requests(sent, ours - 1, |request| closing.push(asks_close(request))).is_some_and(|at| malformed(&sent[at..]))
    };
    if (read.is_none() && !refused) || closing[..ours - 1].contains(&true) {
        return false;
    }
    // Behind framing the request parser refuses, or a chunked body that hyper's more lenient
    // reader takes or walked past unread and that breaks the grammar or passes the connection's
    // limits on a body, Corten's closes and answers nothing on: each request walked is framed as
    // that parser takes it, each chunked body in the grammar and those limits to where the walk
    // ends.
    if !bodies_in_the_grammar(walk, if refused { ours - 1 } else { ours }, limit(stream.index)) {
        return false;
    }
    // Where Corten's answered no more than the stream, the last request it answered may ask to
    // close; hyper's then closes behind it alone too.
    let last_closes = read.is_some() && own.after.0.is_empty() && closing[ours - 1];
    // Or Corten's closed behind the requests of the stream it answered for none of those reasons:
    // it answered the last of them before that one's body had all come, and closed behind the
    // answer, as hyper's does behind an answer to a body not read to its end. hyper's is given the
    // same requests in the stream's own writes, over its pipe.
    let unfinished = read.is_some() && own.after.0.is_empty() && own.closed && !stream.closes && !last_closes;
    let original = &walk[..walk.len().min(body.len())];
    let Some(from) = unanswered_from(original, answered) else { return false };
    let to = if refused {
        // Corten's refused the head behind the requests it answered and closed behind that
        // refusal: hyper's is given all of the stream from there.
        if !own.closed {
            return false;
        }
        body.len()
    } else if own.after.0.is_empty() {
        // Corten's connection closed behind its answers, before the last request: the client's
        // close behind the stream, the last request's own wish to close, or its body not all
        // come when it was answered, is why, and the requests it answered are in the stream.
        if !(own.closed && (stream.closes || last_closes || unfinished)) {
            return false;
        }
        let Some(to) = after_requests(original, ours, |_| {}) else { return false };
        // Behind the client's close of its side, every whole request is answered before an
        // ordinary close (RFC 9112 section 9.6), and bytes the request parser refuses as a head
        // are refused (sections 2.2 and 6.3). Keep checking all planned bytes for this exclusion:
        // a server cannot justify an early close by leaving later writes unsent.
        let left = &body[to..];
        if stream.closes && !last_closes && (unanswered_from(left, 1).is_some() || refused_as_a_head(left, limit(stream.index))) {
            return false;
        }
        to
    } else {
        // Corten's answered every request of the stream, and the last one too, which it read with
        // any bytes of the stream left behind the others (a byte the stream's edits added to a
        // body before it, read as the start of its method).
        if answers(&own.before.0).len() != ours - 1 || read != Some(sent.len()) {
            return false;
        }
        body.len()
    };
    let alone = if unfinished {
        let mut at = 0;
        let writes = stream.writes.iter().filter_map(|write| {
            let (start, end) = (at.max(from), (at + write.len()).min(to));
            at += write.len();
            (start < end).then(|| body[start..end].to_vec())
        });
        Stream { index: stream.index, writes: writes.collect(), closes: false, pipe: stream.pipe }
    } else {
        Stream { index: stream.index, writes: vec![body[from..to].to_vec()], closes: false, pipe: WIDE }
    };
    let replay = exchange(hyper_server, &alone).await;
    if replay.before.0 != more {
        return false;
    }
    if refused || unfinished || last_closes {
        return replay.closed;
    }
    own.after.0.is_empty() || (replay.after == own.after && replay.closed_after == own.closed_after && !replay.closed)
}

/// Whether Corten's connection refuses `head`, the bytes from where a request begins, as a head
/// under `limit`, the stream's limit on one, as its request parser (`crate::h1::head`, `scan` and
/// `build`) reads them: bytes the common parser refuses, whole or not (more than 100 lines among
/// them, which it refuses before the head is whole), or a whole head longer than the limit, with
/// a target that is no URI ([`::http::Uri`], which holds no target longer than that parser takes;
/// at both of the gate's limits a longer one is a head too large, the 431), or with framing that
/// parser refuses ([`framed`]); or bytes not yet a whole head that reach the limit, the empty
/// lines before them counted, which the connection refuses without waiting for the rest
/// (`crate::h1`, `Conn::parse` and `Conn::drop_empty_lines`): its 431, or its 501 where a method
/// fills the limit. Empty lines alone fill no limit the gate sends under: they are its 431 only
/// under a limit of 34 bytes or fewer, and more than 32 bytes of them are its 400 first. Its checks
/// of the method, the names and the values refuse no byte the common parser takes
/// (`a_head_the_request_parser_refuses_is_read_as_it_reads_one`). Not held: more than 32 bytes of
/// empty lines before a head short of the limit, which the connection refuses with its 400 and
/// hyper's takes as RFC 9112 section 2.2 lets it, so a regression there would answer as hyper's
/// does, which no class can see. Stricter than the connection, which can only leave a stream
/// unlisted: bytes the common parser refuses that no parse of the connection's sees before the
/// client's end (it parses a head not yet whole again only where its end may have come,
/// `Conn::parse`), behind which it closes unanswered, are read here as refused.
fn refused_as_a_head(head: &[u8], limit: usize) -> bool {
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut fields);
    match request.parse(head) {
        Ok(httparse::Status::Complete(end)) => {
            end > limit || request.path.is_none_or(|target| target.parse::<::http::Uri>().is_err()) || framed(&request).is_none()
        }
        // The common parser passes over the empty lines before a request line, so `head` holds
        // them: they count against the limit as the connection counts them.
        Ok(httparse::Status::Partial) => head.len() >= limit,
        Err(_) => true,
    }
}

/// Method and URI of request `answered` (counting from one), only if its head is complete in
/// `sent` and frames content as the request parser takes it: chunks, or a positive length.
fn request_with_body(sent: &[u8], answered: usize) -> Option<(&str, ::http::Uri)> {
    let at = unanswered_from(sent, answered.checked_sub(1)?)?;
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut fields);
    if request.parse(&sent[at..]).ok()?.is_partial() || !matches!(framed(&request)?, Some(Framed::Chunks | Framed::Length(1..))) {
        return None;
    }
    Some((request.method?, request.path?.parse().ok()?))
}

/// Only hyper's own close behind an unread body may be removed for the reply comparison,
/// never the close the app's `/close` route puts in its answer.
fn left_a_body(sent: &[u8], answered: usize) -> bool {
    request_with_body(sent, answered)
        .is_some_and(|(method, target)| !(matches!(method, "GET" | "HEAD") && target.path() == "/close"))
}

/// Whether each of the first `requests` requests in `sent`, walked as [`after_requests`] walks
/// them (by the presence of a `Transfer-Encoding` line and hyper's more lenient reading of chunks,
/// [`chunked`]), is framed as the request parser takes framing ([`framed`]) and ends where that
/// walk ends it: no body, or the length its head says, or chunks whole in the grammar of RFC 9112
/// section 7.1 and inside the connection's limits on a body under `limit`, the stream's limit on a
/// head ([`chunked_in_the_grammar`]). Framing that parser refuses, and a chunked body hyper's
/// reader takes or walks past unread that breaks that grammar or passes one of those limits, are
/// refused by Corten's connection, which closes behind them and answers nothing on. The gate's
/// generator reaches two of the limits, each through the one edit a stream may have ([`mutate`])
/// moving lines in among a body's trailers: more than 100 trailers where a body that stops before
/// its empty line ([`CHUNKED`]) takes the lines of a request with more than a head may have
/// ([`request`]) for trailers, its request line removed or moved. Those fields can exceed the
/// lower byte limit even without exceeding the line count. A long field or joined lines can
/// also exceed the byte limit. No route comes near 16 KiB of extensions in a body.
fn bodies_in_the_grammar(sent: &[u8], requests: usize, limit: usize) -> bool {
    (0..requests).all(|before| {
        let (Some(at), Some(next)) = (unanswered_from(sent, before), unanswered_from(sent, before + 1)) else { return false };
        let mut fields = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut fields);
        let Ok(httparse::Status::Complete(head)) = request.parse(&sent[at..]) else { return false };
        let end = match framed(&request) {
            None => None,
            Some(None) => Some(head),
            Some(Some(Framed::Length(length))) => usize::try_from(length).ok().and_then(|length| head.checked_add(length)),
            Some(Some(Framed::Chunks)) => chunked_in_the_grammar(&sent[at + head..], limit).map(|body| head + body),
        };
        end == Some(next - at)
    })
}

/// How many trailers Corten's connection takes in a chunked body, as hyper's (`crate::h1::body`):
/// it refuses one more.
const TRAILER_LINES: usize = 100;

/// How long a chunked body at the start of `body` is, read in the grammar of RFC 9112 section 7.1
/// and nothing more lenient: each size line a size in hexadecimal digits that fits a `usize`, the
/// extensions the grammar has ([`extensions`]) and a CRLF; each chunk its bytes and a CRLF; behind
/// the last, each trailer a field line ([`field_line`]) and a CRLF, to an empty line, a CRLF alone.
/// Held to the limits Corten's connection holds a body to, where its reader (`crate::h1::body`)
/// refuses it: less than 16 KiB of extensions in the body ([`crate::h1::body::EXTENSIONS`]),
/// counted with the zeros before a size's first other digit (a size of zeros keeps one as its own)
/// and the spaces and tabs before a `;`, which is every byte of a size line behind its size but the
/// first `;`; no more than [`TRAILER_LINES`] trailers; and trailers shorter than `limit`, the
/// stream's limit on a head, which the connection gives a body whole, counted with the empty line
/// behind them (an empty line alone is not counted). `None` where it is not all there, breaks that
/// grammar or passes one of those limits
/// (`the_strict_walk_holds_a_body_to_the_connections_limits_as_its_reader_does`).
fn chunked_in_the_grammar(body: &[u8], limit: usize) -> Option<usize> {
    // The line from `at`, without its CRLF, and where the next begins; `None` for an LF with no CR
    // before it.
    let line = |at: usize| {
        let end = at + find(&body[at..], b"\n")?;
        Some((body[at..end].strip_suffix(b"\r")?, end + 1))
    };
    let (mut at, mut extended) = (0, 0);
    loop {
        let (size_line, next) = line(at)?;
        let digits = size_line.iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
        let size = usize::from_str_radix(std::str::from_utf8(&size_line[..digits]).ok()?, 16).ok()?;
        let behind = &size_line[digits..];
        if !extensions(behind) {
            return None;
        }
        // In the grammar, a line with bytes behind its size has spaces or tabs and then a `;`.
        let zeros = size_line[..digits].iter().take_while(|digit| **digit == b'0').count();
        extended += zeros.min(digits - 1) + behind.len().saturating_sub(1);
        if extended >= crate::h1::body::EXTENSIONS as usize {
            return None;
        }
        at = next;
        if size == 0 {
            let (from, mut lines) = (at, 0);
            loop {
                let (trailer, next) = line(at)?;
                at = next;
                if trailer.is_empty() {
                    return (lines == 0 || at - from < limit).then_some(at);
                }
                lines += 1;
                if lines > TRAILER_LINES || !field_line(trailer) {
                    return None;
                }
            }
        }
        at = at.checked_add(size)?;
        at += body.get(at..)?.starts_with(b"\r\n").then_some(2)?;
    }
}

/// The final response to a generated stream. No generated app body contains a status line.
fn final_head(sent: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = sent.windows(7).rposition(|part| part == b"HTTP/1.")?;
    Some(sent.split_at(at))
}

/// Mask the part of a cut Date that could be its value, just as capture masks a whole Date.
/// Keep its CR and every byte behind it. An ill-shaped value cannot match a server's Date.
fn refusal_prefix(sent: &[u8]) -> Option<Cow<'_, [u8]>> {
    let Some(at) = sent.windows(8).rposition(|part| part == b"\r\ndate: ").map(|at| at + 8) else {
        return Some(Cow::Borrowed(sent));
    };
    let date = &sent[at..];
    if date.is_empty() || find(date, b"\r\n").is_some() {
        return Some(Cow::Borrowed(sent));
    }
    let end = date.iter().position(|&byte| byte == b'\r').unwrap_or(date.len());
    super::h1::date_value_matches(&date[..end], end != date.len()).then(|| Cow::Owned([&sent[..at], b"-", &date[end..]].concat()))
}

enum SwitchDifference {
    RefusalCut {
        parser_confirmed: bool,
    },
    /// Hyper's cut begins the other of the first class's two statuses than own's refusal has.
    LimitRefusalCut,
    ConnectRefused,
    /// Own refused a whole `CONNECT` behind which the client closed its side, and hyper, which
    /// gives up a request with its client's end behind it, sent nothing for it after the `prior`
    /// bytes of the answers before: of the fifth class only where hyper's connection opens the
    /// tunnel for a client that stays (RFC 9112 section 9.6: the client's close of its side does
    /// not say it wants no answer).
    ConnectRefusedUnanswered {
        prior: usize,
        version: u8,
    },
}

impl SwitchDifference {
    /// `replay`: hyper's outcome over a wide pipe, where one was taken. For a cut of
    /// the other status the input may be sent in pieces no larger than the original pipe.
    /// `long_and_malformed`: independent evidence about the head refused in the replay.
    /// A cut is of the first class where the replay holds it exact: the replay sent whole what
    /// the cut began (a cut before the status code can begin either status), and differs from
    /// own's outcome by the first class alone.
    fn listed(self, hyper: &Outcome, replay: Option<&Outcome>, own: &Outcome, long_and_malformed: bool) -> Option<&'static str> {
        let held = || {
            let hyper_sent = hyper.wire();
            let prefix = refusal_prefix(&hyper_sent)?;
            let replay = replay.filter(|replay| replay.wire().starts_with(&prefix))?;
            (differs(replay, own, long_and_malformed) == Verdict::Listed(LIMIT_OR_GRAMMAR)).then_some(LIMIT_OR_GRAMMAR)
        };
        match self {
            Self::RefusalCut { parser_confirmed } if parser_confirmed || replay == Some(own) => Some(UNUSED_UPGRADE),
            Self::RefusalCut { .. } | Self::LimitRefusalCut => held(),
            Self::ConnectRefused => Some(CONNECT_REFUSED),
            Self::ConnectRefusedUnanswered { prior, version } => {
                let replay = replay?;
                let opened = replay.before.0.get(..prior) == own.wire().get(..prior)
                    && replay.before.0.get(prior..).is_some_and(|theirs| tunnel(theirs, version));
                opened.then_some(CONNECT_REFUSED)
            }
        }
    }
}

/// Whether `theirs` is hyper's head for an opened tunnel: complete, with CRLF line ends, as every
/// listed final head is, of the request's `version`, a 2xx, and with no framing.
fn tunnel(theirs: &[u8], version: u8) -> bool {
    let mut response_fields = [httparse::EMPTY_HEADER; 100];
    let mut response = httparse::Response::new(&mut response_fields);
    response_head(theirs, &mut response) == Some(theirs.len())
        && response.version == Some(version)
        && matches!(response.code, Some(200..=299))
        && !response
            .headers
            .iter()
            .any(|line| line.name.eq_ignore_ascii_case("content-length") || line.name.eq_ignore_ascii_case("transfer-encoding"))
}

/// Candidates for the fourth and fifth classes. Both must close in the phase in which Corten
/// sent its refusal, even if hyper's refusal was cut before its first byte. A close caused by
/// the probe alone cannot account for a refusal already sent before it.
fn switch_difference(sent: &[u8], hyper: &Outcome, own: &Outcome) -> Option<SwitchDifference> {
    switch_difference_observed(sent, (sent, usize::MAX), hyper, own)
}

/// [`switch_difference`], with `sent` from Corten and `submitted` from hyper. A cut that reaches
/// the status code is taken without a replay only where the head behind the answered requests
/// in hyper's capture can reach no app, refused by the parser both use or not ending within
/// `limit`. Any other cut is held by a replay, or not listed.
fn switch_difference_observed(
    sent: &[u8],
    (submitted, limit): (&[u8], usize),
    hyper: &Outcome,
    own: &Outcome,
) -> Option<SwitchDifference> {
    if hyper.closed != own.closed || !hyper.closed_after || !own.closed_after || (own.after.0.is_empty() && !own.closed) {
        return None;
    }
    if hyper.before != own.before && !(hyper.after.0.is_empty() && own.after.0.is_empty()) {
        return None;
    }
    let (hyper_sent, own_sent) = (hyper.wire(), own.wire());
    let (prior, last) = final_head(&own_sent)?;
    // The answers before the last are walked by their framing, which says how many requests
    // they answer: a body cut short of its length, or a status line inside a body, is not
    // taken for answers that end where the last begins. Every count below is this one. One
    // `100 Continue` at the end of `prior` may be to the request the last answers: a `CONNECT`
    // that asked for it with content and `Expect: 100-continue`, which both send when the app
    // asks for its body (RFC 9110 10.1.1), before the app's 2xx that own replaces. Both sent it,
    // as `prior` is the start of hyper's bytes too. Only the replaced `CONNECT` below is taken
    // behind one, never a parser refusal's cut, and no other interim answer.
    let (answered, interim) = match framed_replies(sent, prior, false) {
        Some(answered) => (answered, false),
        None => (framed_replies(sent, prior.strip_suffix(CONTINUE)?, false)?, true),
    };
    // hyper keeps an upgrade ready from a `CONNECT` of any version, or an HTTP/1.1 request with
    // an `Upgrade` line whatever it says (`role.rs`, `Server::parse`), until one is taken.
    let mut offered = false;
    let mut previous_http10 = false;
    after_requests(sent, answered, |req| {
        previous_http10 = req.version == Some(0);
        offered |= req.method == Some("CONNECT")
            || (req.version == Some(1) && req.headers.iter().any(|line| line.name.eq_ignore_ascii_case("upgrade")));
    })?;
    let theirs = hyper_sent.strip_prefix(prior)?;
    // Read the exact refusal shape from the last parsed request, not either server's output
    // or the version on the head rejected by the parser.
    let (version, end): (&[u8], &[u8]) = if previous_http10 {
        (b"HTTP/1.0 ", b"\r\ncontent-length: 0\r\ndate: -\r\n\r\n")
    } else {
        (b"HTTP/1.1 ", b"\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n")
    };
    const BAD: &[u8] = b"400 Bad Request";
    const LONG: &[u8] = b"431 Request Header Fields Too Large";
    let parser_refusal = |status: &[u8]| last.strip_prefix(version).and_then(|line| line.strip_prefix(status)) == Some(end);
    if !interim && offered && [BAD, b"414 URI Too Long", LONG].into_iter().any(parser_refusal) {
        let prefix = refusal_prefix(theirs)?;
        if prefix.len() < last.len() && last.starts_with(&prefix) {
            // A status code alone could begin an answer of the app's. It is hyper's own refusal
            // where the head behind the answered requests, in the bytes hyper's connection
            // accepted, can reach no app: the parser both use refuses it (with 431 for more
            // fields than it holds, 400 for the rest), or it does not end within the limit.
            // Without such bytes, a replay must hold the cut.
            let mut fields = [httparse::EMPTY_HEADER; 100];
            let parser_confirmed = prefix.len() >= version.len() + 3
                && unanswered_from(submitted, answered).and_then(|from| submitted.get(from..)).is_some_and(|head| {
                    httparse::Request::new(&mut fields).parse(head).is_err()
                        || head.get(..limit).is_some_and(|head| !head_ends(head))
                });
            return Some(SwitchDifference::RefusalCut { parser_confirmed });
        }
        // A cut of the first class's other refusal: hyper's 400 where own's is 431, or 431 where
        // 400. Only a replay can list it ([`SwitchDifference::listed`]).
        let other = [[version, BAD, end].concat(), [version, LONG, end].concat()].into_iter().find(|other| other != last);
        if (parser_refusal(BAD) || parser_refusal(LONG))
            && other.is_some_and(|other| prefix.len() < other.len() && other.starts_with(&prefix))
        {
            return Some(SwitchDifference::LimitRefusalCut);
        }
    }

    let connect = unanswered_from(sent, answered)?;
    let mut request_fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut request_fields);
    let httparse::Status::Complete(end) = request.parse(&sent[connect..]).ok()? else { return None };
    if request.method != Some("CONNECT") || (!theirs.is_empty() && !submitted.starts_with(&sent[..connect + end])) {
        return None;
    }
    // Framing the request parser refuses is refused before a route sees the request, with its 400,
    // or its 431 where the first `Content-Length` line says `u64::MAX - 1` or `u64::MAX` (a length
    // that does not fit 64 bits is a 400), so no tunnel is replaced, with or without an
    // interim answer (RFC 9112 section 6.3). A `CONNECT` has no content (RFC 9110 section 9.3.6);
    // this checks only that both connections frame the bytes behind its head as they would any
    // request's.
    if framed(&request).is_none() || (interim && !asks_to_continue(&request)) {
        return None;
    }
    let our_head = match request.version? {
        0 => b"HTTP/1.0 501 Not Implemented\r\ncache-control: private, no-store\r\ncontent-length: 0\r\ndate: -\r\n\r\n".as_slice(),
        1 => b"HTTP/1.1 501 Not Implemented\r\ncache-control: private, no-store\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n",
        _ => return None,
    };
    if last != our_head {
        return None;
    }
    let version = request.version?;
    if theirs.is_empty() {
        return Some(SwitchDifference::ConnectRefusedUnanswered { prior: prior.len(), version });
    }
    tunnel(theirs, version).then_some(SwitchDifference::ConnectRefused)
}

/// [`judge`], but for the second and third listed classes.
fn differs(hyper: &Outcome, own: &Outcome, long_and_malformed: bool) -> Verdict {
    if hyper == own {
        return Verdict::Same;
    }
    if long_and_malformed && refusal_alike(hyper).is_some_and(|hyper| Some(hyper) == refusal_alike(own)) {
        return Verdict::Listed(LIMIT_OR_GRAMMAR);
    }
    let (theirs, ours) = (all(hyper), all(own));
    if ours.len() > theirs.len() {
        // One answer more that is the connection's own refusal and not the app's, behind the
        // same answers: a refusal where hyper's connection answered nothing (it gave the request
        // to the app, which had not answered when it closed). Not laxer: [`judge`] lists it by
        // the refused request's bytes as a stricter class, or it fails. Any answer more of the
        // app's is laxer here.
        if ours.len() == theirs.len() + 1 && ours[..theirs.len()] == theirs[..] && !ours[theirs.len()].apps {
            return Verdict::Unlisted("own refuses a request hyper answers nothing to");
        }
        return Verdict::Laxer("own answers more requests than hyper");
    }
    for (at, ours) in ours.iter().enumerate() {
        if *ours != theirs[at] {
            return match (ours.apps, theirs[at].apps) {
                (true, false) => Verdict::Laxer("the app answers on own a request hyper refuses"),
                (false, true) => Verdict::Unlisted("own refuses a request the app answers on hyper"),
                _ => Verdict::Unlisted("an answer's status differs"),
            };
        }
    }
    if ours.len() < theirs.len() {
        return Verdict::Unlisted("own answers fewer requests than hyper");
    }
    if (hyper.closed, hyper.closed_after) != (own.closed, own.closed_after) {
        return Verdict::Unlisted("one closes the connection where the other keeps it");
    }
    Verdict::Unlisted("the same answers, with different bytes")
}

/// One stream of the run.
#[derive(Clone)]
pub(super) struct Stream {
    pub(super) index: usize,
    /// What the client sends, in the writes it sends it in.
    pub(super) writes: Vec<Vec<u8>>,
    /// The client closes its side behind the last write.
    pub(super) closes: bool,
    /// How many bytes the pipe holds each way: what the server writes beyond that waits for the
    /// client to read, and is taken in parts.
    pub(super) pipe: usize,
}

/// A pipe that holds everything a stream sends and everything it is answered.
pub(super) const WIDE: usize = 1 << 20;

impl Stream {
    fn bytes(&self) -> Vec<u8> {
        self.writes.concat()
    }
}

/// The requests each cut in two writes at every byte, and ended at every byte: a whole request of
/// each kind the two connections treat differently, alone and behind another.
fn bases() -> Vec<Vec<u8>> {
    const CODED: &str = "transfer-encoding: chunked\r\n";
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let post = |path: &str, lines: &str| format!("POST {path} HTTP/1.1\r\nhost: localhost\r\n{lines}\r\n");
    let texts = [
        get.to_owned(),
        format!("{get}GET /json HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n"),
        "HEAD /stream HTTP/1.1\r\nhost: localhost\r\n\r\n".to_owned(),
        "GET /seen?a=1 HTTP/1.0\r\nconnection: keep-alive\r\n\r\n".to_owned(),
        format!("GET /seen HTTP/1.0\r\nConnection: anything\r\nconnection: KeEp-AlIvE, keep-alive\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: x-keep-alive-y\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: close, KEEP-ALIVE\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: KEEP-ALIVE, close\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: close\r\nconnection: keep-alive\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: keep-alive\r\nconnection: close\r\n\r\n{get}"),
        format!("{get}GET /empty HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET /none HTTP/1.0\r\n\r\n"),
        format!("HEAD /stream HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{get}"),
        format!("GET /stream HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{get}"),
        format!("GET /close HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: keep-alive\r\nhost: other.example\r\n\r\n{get}"),
        format!("POST /seen HTTP/1.0\r\nconnection: keep-alive\r\ncontent-length: 5\r\nExpect: 100-Continue\r\n\r\nhello{get}"),
        format!("POST /read HTTP/1.0\r\ntransfer-encoding: chunked\r\n\r\n{get}"),
        format!("GET / HTTP/1.0\r\nconnection: keep-alive, upgrade\r\nUpgrade: echo\r\n\r\n{get}"),
        format!("{get}POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nhello{get}"),
        format!("{get}POST /seen HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n{get}"),
        format!("{get}POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\nexpect: 100-continue\r\n\r\nhello"),
        format!("{get}GET / HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: websocket\r\n\r\n{get}"),
        format!("{get}CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n{get}"),
        "GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\nPOST /read HTTP/1.1\r\ncontent-length: x\r\n\r\n".to_owned(),
        "GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET / HTTP/1.1\r\nhost : a\r\n\r\n".to_owned(),
        "\r\n\r\nGET /none HTTP/1.1\nhost: localhost\n\nGET /close HTTP/1.1\r\nhost: localhost\r\n\r\n".to_owned(),
        format!("GET /unread HTTP/1.1\r\nhost: localhost\r\ncontent-length: 3\r\n\r\nabc{get}"),
        // Bodies of both framings, read by Corten's connection: with extensions and trailers,
        // one behind another, expected, left unread, half read, framed wrong, on HTTP/1.0, and
        // given back. (Framed twice: [`both_bases`].)
        format!("{}5;x=1\r\nhello\r\n6\r\n world\r\n0;last\r\nx-t: 1\r\n\r\n{get}", post("/seen", CODED)),
        format!("{}hello{}3\r\nabc\r\n0\r\n\r\n{get}", post("/read", "content-length: 5\r\n"), post("/seen", CODED)),
        format!("{}5\r\nhello\r\n0\r\n\r\n{get}", post("/seen", "transfer-encoding: chunked\r\nexpect: 100-continue\r\n")),
        format!("{}5\r\nhello\r\n0\r\n\r\n{get}", post("/unread", CODED)),
        format!("{}5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n{get}", post("/first", CODED)),
        format!("{}5\r\nhello\r\nz\r\n{get}", post("/seen", CODED)),
        "POST /seen HTTP/1.0\r\ncontent-length: 5\r\n\r\nhello".to_owned(),
        format!("{}hello world{get}", post("/echo", "content-length: 11\r\n")),
        // An answer that waits for its request's body, and a body held past its end: a client
        // gone by the body's end is written no more by either.
        format!(
            "{}5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n{get}",
            post("/echo", "transfer-encoding: chunked\r\nexpect: 100-continue\r\n")
        ),
        format!("{}5\r\nhello\r\n0\r\n\r\n{get}", post("/held", CODED)),
        format!("{}hello world{get}", post("/held", "content-length: 11\r\n")),
    ];
    texts.into_iter().map(String::into_bytes).collect()
}

/// A body framed twice, by a length and by chunks, cut and ended at every byte as [`bases`] are,
/// in a test of its own: every one of its streams whose head is whole differs by the third listed
/// class, which [`own_and_hyper_answer_every_stream_alike`] would count against the few the list
/// may let through.
fn both_bases() -> Vec<Vec<u8>> {
    let post = "POST /seen HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\ntransfer-encoding: chunked\r\n\r\n";
    vec![format!("{post}5\r\nhello\r\n0\r\n\r\nGET / HTTP/1.1\r\nhost: localhost\r\n\r\n").into_bytes()]
}

fn pick<'a, T: ?Sized>(dice: &mut Dice, of: &[&'a T]) -> &'a T {
    of[dice.below(of.len())]
}

// Each list begins with what a client that follows HTTP sends: [`request`] says how many of its
// entries those are.

/// True `in_hundred` times in a hundred.
fn chance(dice: &mut Dice, in_hundred: usize) -> bool {
    dice.below(100) < in_hundred
}

const METHODS: &[&str] = &[
    "GET", "GET", "GET", "GET", "GET", "HEAD", "POST", "POST", "PUT", "DELETE", "OPTIONS", "CONNECT", "PURGE", "get", "G(ET", "",
];
const TARGETS: &[&str] = &[
    "/",
    "/wait",
    "/drip",
    "/json",
    "/empty",
    "/stream",
    "/none",
    "/close",
    "/read",
    "/unread",
    "/first",
    "/held",
    "/echo",
    "/seen",
    "/seen?a=1&b=2",
    "/nowhere",
    "*",
    "http://localhost/json",
    "http://other.example/",
    "localhost:443",
    "/a b",
    "/caf\u{e9}",
    "/%00",
    "//",
    "",
];
const VERSIONS: &[&str] = &[
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.1",
    "HTTP/1.0",
    "HTTP/1.0",
    "HTTP/2.0",
    "HTTP/1.2",
    "HTTP/0.9",
    "http/1.1",
    "HTTP/1.10",
    "",
];
const HOSTS: &[&str] = &[
    "host: localhost",
    "host: localhost",
    "host: localhost",
    "host: localhost",
    "Host: localhost",
    "HOST: LOCALHOST:80",
    "host:localhost",
    "host: other.example",
    "host : localhost",
    "host: localhost\r\nhost: localhost",
    "host: localhost\r\nhost: other.example",
    "host:",
    "",
];
const CONNECTIONS: &[&str] = &[
    "",
    "",
    "",
    "",
    "",
    "connection: close",
    "Connection: Close",
    "connection: keep-alive",
    "connection: Keep-Alive, close",
    "connection: close\r\nconnection: keep-alive",
    "connection: upgrade",
    "connection: close, upgrade",
    "connection: te",
    "connection:",
    "connection: x-a",
];
/// Lines that ask for more than an answer.
const ASKS: &[&str] = &[
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "expect: 100-continue",
    "Expect: 100-Continue",
    "expect: nonsense",
    "expect:",
    "upgrade: websocket",
    "Upgrade: echo",
    "upgrade:",
    "upgrade: h2c\r\nhttp2-settings: AAMAAABkAAQAoAAAAAIAAAAA",
    "te: trailers",
    "trailer: x-t",
];
/// Header lines of no meaning to a server, those the grammar has and those it does not.
const LINES: &[&str] = &[
    "x-a: 1",
    "x-a: 1",
    "accept: */*",
    "user-agent: fuzz/1",
    "cookie: a=b; c=d",
    "X-UPPER: Y",
    "x-a:1",
    "x-a:",
    "x-a:    1   ",
    "x-a: a\tb",
    "x-a: caf\u{e9}",
    "x-a : 1",
    "x-a\t: 1",
    "x-a",
    ": 1",
    " x-folded: 1",
    "\tx-folded: 1",
    "x-a: a\rb",
    "x-a: a\0b",
    "x-a: a\x01b",
    "x-a: a\x7fb",
    "x a: 1",
    "x(a): 1",
    "x-a: 1\r",
    "content-type: text/plain",
    "accept-encoding: gzip",
    "if-none-match: \"v1\"",
    "origin: http://other.example",
    "sec-fetch-site: cross-site",
];
/// Lines a browser sends, each name in the two spellings Corten's connection takes it in by its
/// bytes (all lower case, and each word's first letter a capital), and some in spellings it
/// leaves to `http`. (`host` and `connection` are in both in their own lists.)
const BROWSER_LINES: &[&str] = &[
    "user-agent: Mozilla/5.0",
    "User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0",
    "accept: text/html",
    "Accept: */*",
    "accept-language: en",
    "Accept-Language: en-US,en;q=0.5",
    "accept-encoding: gzip",
    "Accept-Encoding: gzip, deflate, br, zstd",
    "cookie: a=b",
    "Cookie: a=b; c=d",
    "referer: http://localhost/",
    "Referer: http://other.example/",
    "upgrade-insecure-requests: 1",
    "Upgrade-Insecure-Requests: 1",
    "if-none-match: \"v1\"",
    "If-None-Match: *",
    "sec-fetch-site: same-origin",
    "Sec-Fetch-Site: cross-site",
    "sec-fetch-mode: navigate",
    "Sec-Fetch-Mode: cors",
    "sec-fetch-dest: document",
    "Sec-Fetch-Dest: empty",
    "sec-fetch-user: ?1",
    "Sec-Fetch-User: ?1",
    "sec-ch-ua: \"Chromium\";v=\"142\"",
    "Sec-Ch-Ua: \"Chromium\";v=\"142\"",
    "sec-ch-ua-mobile: ?0",
    "Sec-Ch-Ua-Mobile: ?0",
    "sec-ch-ua-platform: \"Linux\"",
    "Sec-Ch-Ua-Platform: \"Linux\"",
    "priority: u=0, i",
    "Priority: u=0, i",
    "purpose: prefetch",
    "Purpose: prefetch",
    "corten: nav",
    "Corten: nav",
    "ACCEPT: */*",
    "Sec-fetch-site: none",
    "SEC-CH-UA-MOBILE: ?1",
    "Sec-CH-UA: \"Chromium\";v=\"142\"",
    "cOrTeN: nav",
];
/// A chunked body, as the grammar has it (the first [`CHUNKED_PLAIN`]) and as it does not.
const CHUNKED: &[&str] = &[
    "5\r\nhello\r\n0\r\n\r\n",
    "5\r\nhello\r\n0\r\n\r\n",
    "5\r\nhello\r\n0\r\n\r\n",
    "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n",
    "0\r\n\r\n",
    "A\r\n0123456789\r\n0\r\n\r\n",
    "a\r\n0123456789\r\n0\r\n\r\n",
    "5;ext=1\r\nhello\r\n0\r\n\r\n",
    "5;ext=\"a b\"\r\nhello\r\n0;last\r\n\r\n",
    "5\r\nhello\r\n0\r\nx-t: 1\r\n\r\n",
    "1\r\na\r\n1\r\nb\r\n1\r\nc\r\n0\r\nx-t: 1\r\nx-u: 2\r\n\r\n",
    // Trailers named as the lines that frame a request: they frame nothing.
    "5\r\nhello\r\n0\r\ncontent-length: 9\r\ntransfer-encoding: gzip\r\nhost: other.example\r\n\r\n",
    "5\r\nhello\r\n0\r\nx-t : 1\r\n\r\n",
    "5\r\nhello\r\n0\r\nx-t: 1\r\n more\r\n\r\n",
    "5\r\nhello\r\n0\r\nx-t\r\n\r\n",
    "5\r\nhello\r\n0\r\nx-t: 1\rx-u: 2\r\n\r\n",
    // An LF with no CR before it among the trailers: the one thing in a body that Corten's
    // connection refuses and hyper's takes.
    "5\r\nhello\r\n0\r\nx-t: 1\n\r\n",
    "5\r\nhello\r\n0\r\n\n",
    "5;a\nhello\r\n0\r\n\r\n",
    "5;a\rb\r\nhello\r\n0\r\n\r\n",
    "5\t;x\r\nhello\r\n0\r\n\r\n",
    "5 5\r\nhello\r\n0\r\n\r\n",
    "5\rhello\r\n0\r\n\r\n",
    "5\r\nhello\n0\r\n\r\n",
    "5\r\nhello\r\n0\n\r\n",
    "5\r\nhello\r\n0\r\n\rX",
    "5\nhello\n0\n\n",
    "5\r\nhello\r\n0\r\n",
    "5\r\nhello\r\n",
    "5\r\nhel",
    "z\r\nhello\r\n0\r\n\r\n",
    "5 \r\nhello\r\n0\r\n\r\n",
    " 5\r\nhello\r\n0\r\n\r\n",
    "+5\r\nhello\r\n0\r\n\r\n",
    "0x5\r\nhello\r\n0\r\n\r\n",
    "-5\r\nhello\r\n0\r\n\r\n",
    "5\r\nhelloXX0\r\n\r\n",
    "5\r\nhello\r0\r\n\r\n",
    "FFFFFFFFFFFFFFFFF\r\nhello\r\n0\r\n\r\n",
    "00000000000000005\r\nhello\r\n0\r\n\r\n",
    "5\r\nhello\r\n00\r\n\r\n",
    "",
];
/// Values of `Transfer-Encoding`.
const CODINGS: &[&str] = &[
    "chunked",
    "chunked",
    "chunked",
    "Chunked",
    "CHUNKED",
    "chunked ",
    " chunked",
    "\tchunked",
    "chunked, chunked",
    "gzip, chunked",
    "chunked, gzip",
    "identity",
    "gzip",
    "",
    "chunked;q=1",
    "x-chunked",
    "chunke",
    "chunked\x0b",
    "chunked,",
    ",chunked",
];
/// Values of `Content-Length`, for a body of five bytes.
const LENGTHS: &[&str] = &[
    "5",
    "5",
    "5",
    "0",
    "3",
    "10",
    "+5",
    "-5",
    "5, 5",
    "5,5",
    "5, 6",
    " 5",
    "5 ",
    "5\t",
    "05",
    "0x5",
    "5.0",
    "abc",
    "",
    "18446744073709551616",
    "9999999999999999999",
    "5;q=1",
    "\u{665}",
    "5 5",
];
/// Names a server may or may not take for `Content-Length` and `Transfer-Encoding`.
const LENGTH_NAMES: &[&str] = &[
    "content-length",
    "content-length",
    "content-length",
    "Content-Length",
    "CONTENT-LENGTH",
    "content-length ",
    "content-length\t",
    "content_length",
    "x-content-length",
    " content-length",
    "content-lengt",
    "content-length\0",
];
const CODING_NAMES: &[&str] = &[
    "transfer-encoding",
    "transfer-encoding",
    "transfer-encoding",
    "Transfer-Encoding",
    "TRANSFER-ENCODING",
    "transfer-encoding ",
    "transfer-encoding\t",
    "transfer_encoding",
    "x-transfer-encoding",
    " transfer-encoding",
    "transfer-encodin",
    "transfer-encoding\0",
];

/// How many of [`CHUNKED`]'s bodies the grammar has.
const CHUNKED_PLAIN: usize = 12;

/// A body of `length` bytes that says where each of them is, so one read short, or twice, is not
/// the same to a handler.
fn payload(length: usize) -> String {
    (0..length).map(|at| char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(at / 7 + at) % 36])).collect()
}

/// A chunked body the grammar has, made at random: up to six chunks of up to `most` bytes, some
/// with an extension, the last line with one sometimes, and up to three trailers.
fn chunks(dice: &mut Dice, most: usize) -> String {
    use std::fmt::Write;
    let mut body = String::new();
    for _ in 0..dice.below(7) {
        let data = payload(1 + dice.below(most));
        let size = if chance(dice, 50) { format!("{:x}", data.len()) } else { format!("{:X}", data.len()) };
        let extension = pick(dice, &["", "", "", ";e", ";e=1", ";e=\"a;b\"", " ;e", ";a;b=c"]);
        let _ = write!(body, "{size}{extension}\r\n{data}\r\n");
    }
    body.push_str(pick(dice, &["0", "0", "0", "00", "0;last"]));
    body.push_str("\r\n");
    for at in 0..dice.below(10).saturating_sub(6) {
        let _ = write!(body, "x-t{at}: {}\r\n", payload(dice.below(12)));
    }
    body + "\r\n"
}

/// A request's framing lines and its body. `wild`: from the whole grammar, and otherwise as a
/// client that follows HTTP frames a body. `bodied`: it may have one.
fn framing(dice: &mut Dice, wild: bool, bodied: bool) -> (Vec<String>, String) {
    if !bodied {
        return (Vec::new(), String::new());
    }
    if !wild {
        // One body in ten is longer than a read of Corten's connection, or than several.
        let most = if chance(dice, 10) { [700, 3_000, 6_000][dice.below(3)] } else { 12 };
        return match dice.below(12) {
            0..=5 => (Vec::new(), String::new()),
            6 | 7 => {
                let body = payload(dice.below(most));
                (vec![format!("content-length: {}", body.len())], body)
            }
            8 => (vec!["content-length: 5".to_owned()], "hello".to_owned()),
            9 => (vec!["transfer-encoding: chunked".to_owned()], pick(dice, &CHUNKED[..CHUNKED_PLAIN]).to_owned()),
            _ => (vec!["transfer-encoding: chunked".to_owned()], chunks(dice, most)),
        };
    }
    let length = |dice: &mut Dice| format!("{}: {}", pick(dice, LENGTH_NAMES), pick(dice, LENGTHS));
    let coding = |dice: &mut Dice| format!("{}: {}", pick(dice, CODING_NAMES), pick(dice, CODINGS));
    match dice.below(20) {
        // Most requests have no body.
        0..=9 => (Vec::new(), String::new()),
        10..=12 => (vec![length(dice)], "hello".to_owned()),
        13..=15 => (vec![coding(dice)], pick(dice, CHUNKED).to_owned()),
        // Both, in each order, with the body of either.
        16 => (vec![length(dice), coding(dice)], pick(dice, &["hello", CHUNKED[0], CHUNKED[4]]).to_owned()),
        17 => (vec![coding(dice), length(dice)], pick(dice, &["hello", CHUNKED[0], CHUNKED[4]]).to_owned()),
        // One of them twice.
        18 => (vec![length(dice), length(dice)], "hello".to_owned()),
        _ => (vec![coding(dice), coding(dice)], pick(dice, CHUNKED).to_owned()),
    }
}

/// One request from the grammar. `wild`: from the whole of it, and otherwise one a client that
/// follows HTTP sends, made of the first entries of each list. `bodied`: it may have a body.
fn request(dice: &mut Dice, wild: bool, bodied: bool) -> Vec<u8> {
    let of = |dice: &mut Dice, all: &[&'static str], plain: usize| pick(dice, if wild { all } else { &all[..plain] });
    let mut lines = vec![format!("{} {} {}", of(dice, METHODS, 11), of(dice, TARGETS, 15), of(dice, VERSIONS, 8))];
    let (frames, body) = framing(dice, wild, bodied);
    let mut headers: Vec<String> = Vec::new();
    let asks = [of(dice, HOSTS, 8), of(dice, CONNECTIONS, 6), of(dice, ASKS, ASKS.len())];
    headers.extend(asks.into_iter().filter(|line| !line.is_empty()).map(str::to_owned));
    for _ in 0..dice.below(4) {
        headers.push(of(dice, LINES, 11).to_owned());
    }
    for _ in 0..dice.below(3) {
        headers.push(pick(dice, BROWSER_LINES).to_owned());
    }
    // A long line, of a length around the lower of the two limits on a head.
    if chance(dice, 6) {
        headers.push(format!("x-long: {}", "v".repeat(dice.below(1_500))));
    }
    // More headers than a head may have, once in a while.
    if wild && chance(dice, 3) {
        headers.extend((0..90 + dice.below(20)).map(|at| format!("x-{at}: 1")));
    }
    headers.extend(frames);
    // In any order: a server reads a head whatever the order of its lines.
    for at in (1..headers.len()).rev() {
        headers.swap(at, dice.below(at + 1));
    }
    lines.extend(headers);
    let end = match dice.below(40) {
        _ if !wild => "\r\n",
        0..=35 => "\r\n",
        36 | 37 => "\n",
        38 => "\r",
        _ => "\n\r",
    };
    let mut bytes = Vec::new();
    if wild && chance(dice, 8) {
        bytes.extend_from_slice(pick(dice, &["\r\n", "\r\n\r\n", "\n", " ", "\r"]).as_bytes());
    }
    for line in lines {
        // Latin-1, as a client that sends a byte over 127 sends it.
        bytes.extend(line.chars().map(|byte| if (byte as u32) < 256 { byte as u8 } else { b'?' }));
        bytes.extend_from_slice(end.as_bytes());
    }
    bytes.extend_from_slice(end.as_bytes());
    bytes.extend_from_slice(body.as_bytes());
    bytes
}

/// A request with a body, framed as the grammar has it, to a route that reads all of it.
fn read_request(dice: &mut Dice) -> Vec<u8> {
    let framed = loop {
        let (lines, body) = framing(dice, false, true);
        if let Some(line) = lines.into_iter().next() {
            break format!("{line}\r\n\r\n{body}");
        }
    };
    // Not `/echo`, which answers before it has read: over a pipe that holds little, the head of
    // such an answer waits behind the answers before it on Corten's connection and has gone, in
    // part, on hyper's, when a client that has left is found at the body's end
    // (`h1_body::a_body_held_or_given_back_is_cut_where_each_connection_has_read`).
    let (method, target) = (pick(dice, &["POST", "PUT"]), pick(dice, &["/read", "/seen"]));
    format!("{method} {target} HTTP/1.1\r\nhost: localhost\r\n{framed}").into_bytes()
}

/// `bytes` changed in one way a broken or hostile client changes a stream.
pub(super) fn mutate(dice: &mut Dice, mut bytes: Vec<u8>) -> Vec<u8> {
    const ODD: &[u8] = b"\r\n \t:\0\x80,;=/";
    if bytes.is_empty() {
        return bytes;
    }
    let at = dice.below(bytes.len());
    match dice.below(7) {
        0 => bytes[at] = dice.below(256) as u8,
        1 => drop(bytes.remove(at)),
        2 => bytes.insert(at, ODD[dice.below(ODD.len())]),
        3 => bytes.truncate(at),
        how => {
            let mut lines: Vec<&[u8]> = bytes.split_inclusive(|byte| *byte == b'\n').collect();
            let (one, other) = (dice.below(lines.len()), dice.below(lines.len()));
            match how {
                4 => lines.insert(one, lines[one]),
                5 => lines.swap(one, other),
                _ => drop(lines.remove(one)),
            }
            bytes = lines.concat();
        }
    }
    bytes
}

/// The two limits on a head a run has: a stream is sent under one of them, by its number
/// ([`limit`]). The app's own unless set, and one a long line of the grammar passes.
const LIMITS: [usize; 2] = [32 * 1024, 700];

/// The limit on a head stream `index` is sent under: the first of [`LIMITS`] for an even number,
/// the second for an odd one.
fn limit(index: usize) -> usize {
    LIMITS[index % 2]
}

/// How much hyper's connection reads at first (`INIT_BUFFER_SIZE`).
const HYPER_READ: usize = 8192;

/// How much Corten's connection reads at first under the limit stream `index` is sent under:
/// [`crate::h1::FIRST`] bytes, or the limit where that is lower.
fn own_first_read(index: usize) -> usize {
    crate::h1::FIRST.min(limit(index))
}

/// The stream numbered `index` of the run with this seed: the fixed ones first.
///
/// A stream that goes over a pipe that holds little has a body only in requests whose handler
/// reads all of it ([`read_request`]), and is not changed at random if it has one. With a body
/// left unread there, hyper 1.12.0 goes wrong by itself, so the gate would hold Corten's
/// connection to a fault. Where a handler leaves a chunked body unread and its answer waits for
/// the client in hyper's queue of buffers (it writes with `writev`), hyper finishes reading the
/// body after the answer is whole and before it is sent, and takes the connection for idle then.
/// It reads the next request with the answer before still queued, and from there: it does not
/// write that request's answer until something else wakes the connection (it waits on nothing of
/// its own), and a next request it refuses has its `400` written ahead of the queued rest of the
/// answer before (a debug build stops at hyper's own assertion there instead).
/// `docs/design.md#choice-own-http1` has it.
fn stream(seed: u64, index: usize, bases: &[Vec<u8>]) -> Stream {
    let mut fixed = index;
    for base in bases {
        // Cut in two writes at each byte, then ended at each byte with the client's side closed.
        if fixed < 2 * base.len() {
            let (at, closes) = (fixed % base.len(), fixed >= base.len());
            let writes = if closes { vec![base[..at].to_vec()] } else { vec![base[..at].to_vec(), base[at..].to_vec()] };
            return Stream { index, writes, closes, pipe: WIDE };
        }
        fixed -= 2 * base.len();
    }
    let mut dice = Dice(seed.wrapping_mul(1_000_003).wrapping_add(index as u64));
    let mut bytes = Vec::new();
    // Half the streams are of requests a client that follows HTTP sends, so both connections
    // answer them; in the others each request is as likely to be made from the whole grammar.
    let plain = chance(&mut dice, 50);
    let pipe = if chance(&mut dice, 30) { [64, 512, 4096, 20_000][dice.below(4)] } else { WIDE };
    let mut read = false;
    for _ in 0..1 + dice.below(4) {
        let wild = !plain && chance(&mut dice, 50);
        if pipe != WIDE && !wild && chance(&mut dice, 30) {
            bytes.extend(read_request(&mut dice));
            read = true;
        } else {
            bytes.extend(request(&mut dice, wild, pipe == WIDE));
        }
    }
    if chance(&mut dice, 30) && !read {
        bytes = mutate(&mut dice, bytes);
    }
    // And no request of such a stream asks to switch: behind one, hyper drops what it has
    // written and not flushed when the connection ends, and how much that is differs once
    // Corten's connection has answered a request with a body before it
    // (`a_refusal_after_an_unused_upgrade_is_whole_on_the_own_connection`). The line's name
    // and the method are made ones that ask for nothing.
    if read {
        for at in 0..bytes.len() {
            let line = at == 0 || bytes[at - 1] == b'\n';
            if line && bytes[at..].len() >= 8 && bytes[at..at + 8].eq_ignore_ascii_case(b"upgrade:") {
                bytes[at] = b'x';
            }
            if line && bytes[at..].starts_with(b"CONNECT ") {
                bytes[at..at + 7].copy_from_slice(b"OPTIONS");
            }
        }
    }
    // A handler that holds its body is sent its request whole, in one write that each
    // connection's first read takes all of: no longer than hyper's ([`HYPER_READ`]), Corten's
    // ([`own_first_read`]) or what the pipe holds, which is all the first read of either finds.
    // hyper reads a piece ahead of the app, so while a body is held it has read what came
    // meanwhile, in pieces that end where its reads did, and Corten's connection has read none
    // of it: where the rest comes in several writes, or is longer than a read, the two cut the
    // body in different places and learn of its end, and of the client's behind it, at
    // different times. Those are differences `docs/design.md#choice-own-http1` lists, each held
    // by a fixed test, and not ones a stream made at random can be judged by; such a stream goes
    // to a route the app does not have, which reads no body either.
    //
    // A handler that reads its body while its answer is written ([`echo`]) is held to the same
    // length, in any number of writes: where hyper's first read took the whole stream and
    // Corten's did not, hyper knows how the body ends before it writes the answer's head and
    // Corten's connection, which writes what the answer has given before it reads on, does not;
    // so the one begins an answer the other never does (a head, or one more answer before the
    // client's end). Within one read of each, both have the same bytes when they write.
    let one_read = bytes.len() <= HYPER_READ.min(pipe).min(own_first_read(index));
    const HELD: &[u8] = b" /held ";
    let held = find(&bytes, HELD).is_some();
    let whole = held && one_read;
    if held && !whole {
        while let Some(at) = find(&bytes, HELD) {
            bytes[at..at + HELD.len()].copy_from_slice(b" /hold ");
        }
    }
    const ECHO: &[u8] = b" /echo ";
    if !one_read {
        while let Some(at) = find(&bytes, ECHO) {
            bytes[at..at + ECHO.len()].copy_from_slice(b" /ekho ");
        }
    }
    let mut writes = Vec::new();
    if chance(&mut dice, 35) && bytes.len() > 1 && !whole {
        let mut cuts: Vec<usize> = (0..1 + dice.below(4)).map(|_| dice.below(bytes.len())).collect();
        cuts.sort_unstable();
        let mut from = 0;
        for cut in cuts {
            writes.push(bytes[from..cut].to_vec());
            from = cut;
        }
        writes.push(bytes[from..].to_vec());
        writes.retain(|write| !write.is_empty());
    } else {
        writes.push(bytes);
    }
    let closes = chance(&mut dice, 8);
    Stream { index, writes, closes, pipe }
}

/// A separate family of committed switches, so existing grammar streams keep their indices.
/// The opaque payload cannot look like a Date field, the only bytes `exchange` normalizes.
fn committed_stream(seed: u64, index: usize) -> (Stream, String) {
    let mut dice = Dice(seed ^ index as u64);
    let prior = if chance(&mut dice, 50) { "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n" } else { "" };
    let (protocol, fields) = if chance(&mut dice, 50) {
        ("websocket", "sec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\nsec-websocket-version: 13\r\n")
    } else {
        ("echo", "")
    };
    let opaque = format!("{:016x}", dice.next());
    let sent = format!(
        "{prior}GET /switch HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: {protocol}\r\n{fields}\r\n{opaque}"
    );
    let cut = dice.below(sent.len());
    let pipe = [64, 512, 4096, WIDE][dice.below(4)];
    let (first, rest) = sent.as_bytes().split_at(cut);
    (Stream { index, writes: vec![first.to_vec(), rest.to_vec()], closes: false, pipe }, opaque)
}

/// How many streams of a run are fixed.
fn fixed(bases: &[Vec<u8>]) -> usize {
    bases.iter().map(|base| 2 * base.len()).sum()
}

std::thread_local! {
    /// How many panics this thread has seen: a connection's task runs on the test's thread.
    pub(super) static PANICS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts panics by thread, and leaves them reported as they were.
pub(super) fn count_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let reported = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            PANICS.set(PANICS.get() + 1);
            reported(panic);
        }));
    });
}

/// What a run found.
#[derive(Default)]
struct Found {
    streams: usize,
    generated: usize,
    /// Streams both connections answered the same, of which those with an answer of the app's.
    same: usize,
    answered: usize,
    /// Streams with a nonempty reply after the last request on Corten's connection.
    last_replied: usize,
    /// Additional streams that both connections switched with identical 101s and opaque bytes.
    switched: usize,
    /// Streams whose outcomes differ by a class on the list, with counts for each class but the
    /// first and the first example of each class.
    listed: usize,
    bare_lfs: usize,
    both_framings: usize,
    chunk_lines: usize,
    empty_lines: usize,
    long_methods: usize,
    extra_codings: usize,
    repeated_chunked: usize,
    repeated_field: usize,
    empty_codings: usize,
    unused_upgrades: usize,
    /// Cut refusals that needed a replay to prove a parser refusal.
    replayed_refusals: usize,
    /// Of the first class, the streams in which hyper cut its refusal and a replay over a wide
    /// pipe held the cut exact.
    replayed_limits: usize,
    connects: usize,
    /// Of the half-close class: each held exact by a replay without the half-close.
    half_closes: usize,
    /// Of those, the ones whose replay differs from own by a refused `CONNECT` alone.
    half_close_connects: usize,
    answered_on: usize,
    closing_http10: usize,
    generated_closing_http10: usize,
    first_listed: Option<String>,
    first_bare_lf: Option<String>,
    first_both: Option<String>,
    first_chunk_line: Option<String>,
    first_empty_lines: Option<String>,
    first_long_method: Option<String>,
    first_extra_coding: Option<String>,
    first_repeated_chunked: Option<String>,
    first_repeated_field: Option<String>,
    first_empty_coding: Option<String>,
    first_unused_upgrade: Option<String>,
    first_connect: Option<String>,
    first_half_close: Option<String>,
    first_answered_on: Option<String>,
    failures: Vec<String>,
    trace: Vec<String>,
}

/// How [`judged`] found a stream, and what the run counts of it.
struct Judged {
    verdict: Verdict,
    /// A replay held the stream's class.
    replayed: bool,
    replayed_refusals: usize,
    replayed_limits: usize,
    half_close_connects: usize,
}

/// Judges one stream from what each connection sent and accepted, `theirs` on hyper's and `ours`
/// on Corten's, with Corten's own count of a stricter rule's refusals, `counted`: the judge, then
/// each class a replay holds, in their order. `servers`: hyper's connection under the stream's
/// limit on a head, hyper's under one no head reaches, and optionally the own connection for
/// a replay that proves whether a client FIN accounts for the last HTTP/1.0 reply.
async fn judged<I: CaptureIo>(
    stream: &Stream,
    servers: (&PipeSender<I>, &PipeSender, Option<&PipeSender<I>>),
    theirs: &Exchange,
    ours: &Exchange,
    counted: Option<&'static str>,
) -> Judged {
    let (hyper, wide_hyper, replay_own) = servers;
    let (hyper_capture, own_capture) = (theirs, ours);
    let index = stream.index;
    let (hyper_input, own_input) = (theirs.answered_input(), ours.answered_input());
    let (hyper_sent, own_sent) = (&theirs.submitted[..], &ours.submitted[..]);
    let both_sent_fin = theirs.sent_fin && ours.sent_fin;
    let (theirs, ours) = (&theirs.outcome, &ours.outcome);
    let mut judged =
        Judged { verdict: Verdict::Same, replayed: false, replayed_refusals: 0, replayed_limits: 0, half_close_connects: 0 };
    let limit = limit(index);
    // A refused answer that is not the fixture's leaves the stream without its stricter class,
    // and a stream no other class lists fails for that reason, not for what the judge then finds.
    let mut not_the_fixtures = None;
    let stricter = match counted.and_then(|counted| {
        class_by_bytes(own_input, ours, limit).filter(|(class, ..)| match *class {
            REPEATED_CHUNKED | REPEATED_FIELD | EMPTY_CODING => counted == EXTRA_CODING,
            _ => *class == counted,
        })
    }) {
        Some(refused) => match checked_refusal(own_input, ours, refused).await {
            Ok(refused) => Some(refused),
            Err(reason) => {
                not_the_fixtures = Some(reason);
                None
            }
        },
        None => None,
    };
    let long_and_malformed = match stricter {
        Some((LONG_METHOD, ..)) => long_method_grammar(theirs, hyper_sent, wide_hyper).await,
        _ => limit_and_grammar(hyper_capture.evidence(), own_capture.evidence(), limit, wide_hyper).await,
    };
    let verdict = match judge(theirs, ours, long_and_malformed, stricter) {
        verdict @ Verdict::Unlisted(_) => {
            refused_behind_the_last_request((&stream.bytes(), own_sent), theirs, ours, long_and_malformed, counted, limit)
                .await
                .unwrap_or(verdict)
        }
        verdict => verdict,
    };
    let closing_http10 = if matches!(verdict, Verdict::Unlisted(_)) && not_the_fixtures.is_none() {
        match closing_http10_difference(hyper_sent, own_sent, theirs, ours, both_sent_fin) {
            Some(ClosingHttp10::Independent) => true,
            Some(ClosingHttp10::Fin { cut_reply_at }) => {
                if let Some(own) = replay_own {
                    let open = observed_exchange(own, &Stream { closes: false, ..stream.clone() }).await;
                    let wire = &theirs.before.0;
                    judged.replayed = holds_http10_fin(&open, own_sent, &wire[..cut_reply_at.unwrap_or(wire.len())]);
                    judged.replayed
                } else {
                    false
                }
            }
            _ => false,
        }
    } else {
        false
    };
    let verdict = match verdict {
        Verdict::Unlisted(_) if closing_http10 => Verdict::Listed(CLOSING_HTTP10),
        Verdict::Unlisted(_) | Verdict::Laxer(_) => {
            if let Some(candidate) = switch_difference_observed(own_input, (hyper_sent, limit), theirs, ours) {
                let replays = matches!(
                    candidate,
                    SwitchDifference::RefusalCut { parser_confirmed: false } | SwitchDifference::LimitRefusalCut
                );
                let unanswered = matches!(candidate, SwitchDifference::ConnectRefusedUnanswered { .. });
                let mut replay = if replays && stream.pipe != WIDE {
                    let wide = Stream { pipe: WIDE, ..stream.clone() };
                    Some(observed_exchange(hyper, &wide).await)
                } else if unanswered && stream.closes {
                    // The same writes from a client that stays.
                    let stays = Stream { pipe: WIDE, closes: false, ..stream.clone() };
                    Some(observed_exchange(hyper, &stays).await)
                } else {
                    None
                };
                if matches!(candidate, SwitchDifference::LimitRefusalCut)
                    && replay.as_ref().is_some_and(|wide| wide.outcome == *ours)
                {
                    // Widening the pipe can also bring hyper the malformed header in its
                    // first read. Give it room for its whole answer, but send no more input
                    // at once than the original pipe held. The original cut must still match
                    // the replay byte for byte, and both 431 first writes must have evidence.
                    let writes = stream.writes.iter().flat_map(|w| w.chunks(stream.pipe).map(<[u8]>::to_vec)).collect();
                    replay = Some(observed_exchange(hyper, &Stream { writes, pipe: WIDE, ..stream.clone() }).await);
                }
                // The replay of a `CONNECT` behind which the client closed its side stands for
                // hyper's answer to it: it is held to own by the fifth class's whole rule, with
                // the bytes its own pipe took, so it too must have taken the head whole.
                let replay_outcome = replay
                    .as_ref()
                    .filter(|replay| {
                        !unanswered
                            || matches!(
                                switch_difference_observed(own_input, (&replay.submitted, limit), &replay.outcome, ours),
                                Some(SwitchDifference::ConnectRefused)
                            )
                    })
                    .map(|replay| &replay.outcome);
                let held_whole = replay_outcome == Some(ours);
                judged.replayed_refusals += usize::from(held_whole);
                let long_and_malformed = match &replay {
                    Some(replay) if !unanswered => {
                        limit_and_grammar(replay.evidence(), own_capture.evidence(), limit, wide_hyper).await
                            && cut_limit_witness(hyper_capture, replay, limit)
                    }
                    _ => false,
                };
                let listed = candidate.listed(theirs, replay_outcome, ours, long_and_malformed);
                let held_limit = listed == Some(LIMIT_OR_GRAMMAR);
                judged.replayed_limits += usize::from(held_limit);
                judged.replayed = held_whole || held_limit;
                listed.map_or(verdict, Verdict::Listed)
            } else if refused_late(stream, theirs, ours) {
                Verdict::Listed(LIMIT_OR_GRAMMAR)
            } else {
                verdict
            }
        }
        _ => verdict,
    };
    // A stream whose client closed its side behind it, still unlisted: the half-close class, held
    // exact by hyper's bytes for the same writes without the half-close, or the verdict as it
    // was.
    let verdict = match verdict {
        Verdict::Unlisted(_) | Verdict::Laxer(_) if stream.closes => {
            let stays = Stream { closes: false, ..stream.clone() };
            let replayed_exchange = observed_exchange(hyper, &stays).await;
            let replay = replayed_exchange.outcome;
            let sent = replayed_exchange.submitted;
            if half_close_held(&sent, theirs, &replay, ours, index) {
                judged.replayed = true;
                Verdict::Listed(HALF_CLOSE)
            } else if half_close_held_behind_a_refused_connect((own_input, &sent), theirs, &replay, ours) {
                judged.replayed = true;
                judged.half_close_connects += 1;
                Verdict::Listed(HALF_CLOSE)
            } else if half_close_held_behind_a_stricter_refusal(&sent, (theirs, &replay, ours), stricter, wide_hyper).await
                || half_close_held_behind_an_unfinished_body(stream, theirs, &replay, ours, hyper).await
            {
                judged.replayed = true;
                Verdict::Listed(HALF_CLOSE)
            } else {
                verdict
            }
        }
        _ => verdict,
    };
    // Still unlisted: requests answered on behind hyper's close, held by hyper's answers to
    // them sent alone. After the half-close class, which holds a stream whose client closed
    // its side to hyper's own bytes for the same writes and so is the stricter of the two.
    let verdict = match verdict {
        Verdict::Unlisted(_) | Verdict::Laxer(_) => {
            if answered_on_observed((hyper_input, own_input), stream, theirs, ours, hyper).await {
                Verdict::Listed(ANSWERED_ON)
            } else {
                verdict
            }
        }
        _ => verdict,
    };
    judged.verdict = match (verdict, not_the_fixtures) {
        (Verdict::Unlisted(_), Some(reason)) => Verdict::Unlisted(reason),
        (Verdict::Laxer(_), Some(reason)) => Verdict::Laxer(reason),
        (verdict, _) => verdict,
    };
    judged
}

/// A body refused at a line the gate's last request finished: Corten's connection read that
/// request's bytes into the refused line and closed then, behind what it had written of its
/// answer before, and sent nothing behind the request. The class is read from the bytes Corten's
/// connection accepted, that request with them, whether or not either connection answered it
/// (`own_sent`), with Corten's own count of the rule's refusals (`counted`), and the stream's own
/// bytes must not show it; then the close is taken where the answer ended. Where hyper's closed
/// before that request with the same bytes, so that the two are then the same, the stream is still
/// held to the class's rule for the refused answer ([`refused_as`]): listed, or failing, never
/// counted alike. `None` where that is not the stream's case.
async fn refused_behind_the_last_request(
    (stream, own_sent): (&[u8], &[u8]),
    hyper: &Outcome,
    own: &Outcome,
    long_and_malformed: bool,
    counted: Option<&'static str>,
    limit: usize,
) -> Option<Verdict> {
    if own.closed || !own.after.0.is_empty() || !own.closed_after {
        return None;
    }
    let stricter = counted.and_then(|counted| class_by_bytes(own_sent, own, limit).filter(|(class, ..)| *class == counted));
    let Some(refused @ (class @ (BARE_LF | CHUNK_LINE), ..)) = stricter else { return None };
    if class_by_bytes(stream, own, limit).map(|(class, ..)| class) == Some(class) {
        return None;
    }
    if let Err(reason) = checked_refusal(own_sent, own, refused).await {
        return Some(Verdict::Unlisted(reason));
    }
    let closed = Outcome { closed: true, ..own.clone() };
    Some(match judge(hyper, &closed, long_and_malformed, stricter) {
        // The refused answer is not held to say it closes: it is all in what Corten's sent before
        // the gate's last request finished the refused line, so before it knew it would close
        // (RFC 9112 section 9.6 asks the close option of a server that knows).
        Verdict::Same => {
            let fails = Verdict::Unlisted("the same bytes once the close is taken, but a refused answer the class does not take");
            refused_as(hyper, &closed, long_and_malformed, refused, fails)
        }
        verdict => verdict,
    })
}

/// Sends the streams `which` gives to both connections and judges each. A stream is sent under
/// one limit on a head, by its number ([`limit`]): an even one under the app's own and an odd
/// one under one a long line of the grammar passes, so no stream is sent under both. The first
/// streams are cut from `bases` ([`stream`]).
async fn run(
    seed: u64,
    bases: fn() -> Vec<Vec<u8>>,
    which: impl Iterator<Item = usize>,
    done: &AtomicUsize,
    strict: bool,
) -> Found {
    count_panics();
    let bases = bases();
    // Hyper's connection and Corten's own, for each limit.
    let servers = LIMITS.map(|limit| {
        (serve_io::<ObservedIo>(app(), false, limit), serve_io::<ObservedIo>(app().strict_pipelining(strict), true, limit))
    });
    let wide_hyper = serve(false, 1 << 20);
    let mut found = Found::default();
    let trace = std::env::var_os("H1_FUZZ_TRACE").is_some();
    let panics = PANICS.get();
    let fixed = fixed(&bases);
    for index in which {
        let stream = stream(seed, index, &bases);
        let (hyper, own) = &servers[index % 2];
        // Exercise both eligible methods without changing the canonical corpus or its seeds.
        #[cfg(feature = "json")]
        if index == 0 {
            use crate::h1::head::PLANNED_WRITES;
            let read = Stream {
                index,
                writes: vec![
                    b"GET /api/slow HTTP/1.1\r\nhost: localhost\r\n\r\nHEAD /api/slow HTTP/1.1\r\nhost: localhost\r\n\r\n"
                        .to_vec(),
                ],
                closes: false,
                pipe: WIDE,
            };
            let before = PLANNED_WRITES.get();
            let expected = exchange(hyper, &read).await;
            assert_eq!(PLANNED_WRITES.get(), before, "hyper uses the ordinary service");
            let actual = exchange(own, &read).await;
            assert_eq!(PLANNED_WRITES.get() - before, 2, "native GET and HEAD used the planned writer");
            assert_eq!(actual, expected, "planned GET and HEAD must match hyper's ordinary replies");
        }
        if index >= fixed && (index - fixed).is_multiple_of(257) {
            let (committed, opaque) = committed_stream(seed, index);
            let (theirs, ours) = (exchange(hyper, &committed).await, exchange(own, &committed).await);
            if theirs == ours
                && ours.closed
                && ours.after.0.is_empty()
                && final_head(&ours.before.0).is_some_and(|(_, last)| {
                    last.starts_with(b"HTTP/1.1 101 ")
                        && find(last, b"\r\n\r\n").is_some_and(|end| last[end + 4..] == *opaque.as_bytes())
                })
            {
                found.switched += 1;
            } else {
                found.failures.push(format!(
                    "committed switch {index} (seed {seed}): hyper {theirs:?}, own {ours:?}, expected 101 and {opaque:?}"
                ));
            }
        }
        // Both servers are on this thread, and only Corten's connection counts here.
        let counts = || {
            [
                crate::h1::body::BARE_LFS.get(),
                crate::h1::head::BOTH_FRAMINGS.get(),
                crate::h1::body::SIZE_LINES.get(),
                crate::h1::EMPTIED.get(),
                crate::h1::head::LONG_METHODS.get(),
                crate::h1::head::UNSUPPORTED_CODINGS.get(),
            ]
        };
        let before = counts();
        let theirs = observed_exchange(hyper, &stream).await;
        let ours = observed_exchange(own, &stream).await;
        let probes = (theirs.probe, ours.probe);
        let counted = counts()
            .into_iter()
            .zip(before)
            .zip([BARE_LF, BOTH_FRAMINGS, CHUNK_LINE, EMPTY_LINES, LONG_METHOD, EXTRA_CODING])
            .find_map(|((now, then), class)| (now != then).then_some(class));
        found.streams += 1;
        found.generated += usize::from(index >= fixed);
        found.last_replied += usize::from(!ours.outcome.after.0.is_empty());
        let judged = judged(&stream, (hyper, &wide_hyper, Some(own)), &theirs, &ours, counted).await;
        found.replayed_refusals += judged.replayed_refusals;
        found.replayed_limits += judged.replayed_limits;
        found.half_close_connects += judged.half_close_connects;
        let (verdict, replayed) = (judged.verdict, judged.replayed);
        let (theirs, ours) = (theirs.outcome, ours.outcome);
        let limit = limit(index);
        // Each listed stream, to compare two runs stream by stream: its class by its number on
        // the list, whether a replay held it, and for a refusal behind an unused Upgrade how much
        // of own's refusal hyper's cut matches, both with their Date masked as the judge reads them.
        if let (true, Verdict::Listed(class)) = (trace, &verdict) {
            let cut = (*class == UNUSED_UPGRADE)
                .then(|| {
                    let (own_wire, hyper_wire) = (ours.wire(), theirs.wire());
                    let (prior, last) = final_head(&own_wire)?;
                    let cut = refusal_prefix(hyper_wire.strip_prefix(prior)?)?;
                    Some(format!(" cut={} of={}", cut.len(), last.len()))
                })
                .flatten()
                .unwrap_or_default();
            let classes = [
                LIMIT_OR_GRAMMAR,
                BARE_LF,
                BOTH_FRAMINGS,
                UNUSED_UPGRADE,
                CONNECT_REFUSED,
                CHUNK_LINE,
                EMPTY_LINES,
                LONG_METHOD,
                HALF_CLOSE,
                ANSWERED_ON,
                CLOSING_HTTP10,
                EXTRA_CODING,
                REPEATED_CHUNKED,
                REPEATED_FIELD,
                EMPTY_CODING,
            ];
            let class = classes.iter().position(|listed| listed == class).map_or(0, |at| at + 1);
            found.trace.push(format!("H1 TRACE stream={index} class={class} replayed={replayed}{cut}"));
        }
        let describe = |what: &str| {
            let sent = String::from_utf8_lossy(&stream.bytes()).into_owned();
            let writes: Vec<usize> = stream.writes.iter().map(Vec::len).collect();
            format!(
                "stream {index} (seed {seed}, head limit {limit}): {what}\n  sent {sent:?}\n  in writes of {writes:?}, closed behind: {}, over a pipe of {} bytes; of the last request's {} bytes, hyper's pipe took {} and own's {}\n  hyper: {theirs:?}\n  own:   {ours:?}",
                stream.closes,
                stream.pipe,
                last_request(index).len(),
                probes.0,
                probes.1
            )
        };
        match verdict {
            Verdict::Same => {
                found.same += 1;
                found.answered += usize::from(answers(&ours.before.0).iter().any(|answer| answer.apps));
            }
            Verdict::Listed(class) if class == BARE_LF => {
                found.listed += 1;
                found.bare_lfs += 1;
                found.first_bare_lf.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == BOTH_FRAMINGS => {
                found.listed += 1;
                found.both_framings += 1;
                found.first_both.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == CHUNK_LINE => {
                found.listed += 1;
                found.chunk_lines += 1;
                found.first_chunk_line.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == EMPTY_LINES => {
                found.listed += 1;
                found.empty_lines += 1;
                found.first_empty_lines.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == LONG_METHOD => {
                found.listed += 1;
                found.long_methods += 1;
                found.first_long_method.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(EXTRA_CODING) => {
                found.listed += 1;
                found.extra_codings += 1;
                found.first_extra_coding.get_or_insert_with(|| describe(EXTRA_CODING));
            }
            Verdict::Listed(REPEATED_CHUNKED) => {
                found.listed += 1;
                found.repeated_chunked += 1;
                found.first_repeated_chunked.get_or_insert_with(|| describe(REPEATED_CHUNKED));
            }
            Verdict::Listed(REPEATED_FIELD) => {
                found.listed += 1;
                found.repeated_field += 1;
                found.first_repeated_field.get_or_insert_with(|| describe(REPEATED_FIELD));
            }
            Verdict::Listed(EMPTY_CODING) => {
                found.listed += 1;
                found.empty_codings += 1;
                found.first_empty_coding.get_or_insert_with(|| describe(EMPTY_CODING));
            }
            Verdict::Listed(class) if class == UNUSED_UPGRADE => {
                found.listed += 1;
                found.unused_upgrades += 1;
                found.first_unused_upgrade.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == CONNECT_REFUSED => {
                found.listed += 1;
                found.connects += 1;
                found.first_connect.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == HALF_CLOSE => {
                found.listed += 1;
                found.half_closes += 1;
                found.first_half_close.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(class) if class == ANSWERED_ON => {
                found.listed += 1;
                found.answered_on += 1;
                found.first_answered_on.get_or_insert_with(|| describe(class));
            }
            Verdict::Listed(CLOSING_HTTP10) => {
                found.listed += 1;
                found.closing_http10 += 1;
                found.generated_closing_http10 += usize::from(index >= fixed);
            }
            Verdict::Listed(class) => {
                found.listed += 1;
                found.first_listed.get_or_insert_with(|| describe(class));
            }
            Verdict::Unlisted(class) => found.failures.push(describe(class)),
            Verdict::Laxer(class) => found.failures.push(describe(&format!("OWN IS LAXER: {class}"))),
        }
        if PANICS.get() != panics && found.failures.len() < 20 {
            found.failures.push(describe("a task panicked"));
            break;
        }
        done.fetch_add(1, SeqCst);
    }
    found
}

/// [`run`] for each of `parts`, each on a thread of its own with a runtime whose time is paused,
/// and what they found together. The caller's thread watches them by the clock: a run that
/// finishes no stream for `stalled` fails here, since a server that never stops working on a
/// stream keeps its own thread from ever seeing time pass.
fn watched<W>(seed: u64, bases: fn() -> Vec<Vec<u8>>, parts: Vec<W>, stalled: Duration) -> Found
where
    W: Iterator<Item = usize> + Send + 'static,
{
    watched_with_order(seed, bases, parts, stalled, false)
}

fn watched_with_order<W>(seed: u64, bases: fn() -> Vec<Vec<u8>>, parts: Vec<W>, stalled: Duration, strict: bool) -> Found
where
    W: Iterator<Item = usize> + Send + 'static,
{
    let done = Arc::new(AtomicUsize::new(0));
    let (finding, finds) = std::sync::mpsc::channel();
    let threads = parts.len();
    for part in parts {
        let (done, finding) = (done.clone(), finding.clone());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
            let _ = finding.send(runtime.block_on(run(seed, bases, part, &done, strict)));
        });
    }
    drop(finding);
    let (mut all, mut seen) = (Found::default(), 0);
    for _ in 0..threads {
        let found = loop {
            match finds.recv_timeout(stalled) {
                Ok(found) => break found,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let now = done.load(SeqCst);
                    assert!(now != seen, "no stream of the run finished in {stalled:?}, after {now} had: a server hangs");
                    seen = now;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => panic!("a thread of the run panicked"),
            }
        };
        all.streams += found.streams;
        all.generated += found.generated;
        all.same += found.same;
        all.answered += found.answered;
        all.last_replied += found.last_replied;
        all.switched += found.switched;
        all.listed += found.listed;
        all.bare_lfs += found.bare_lfs;
        all.both_framings += found.both_framings;
        all.chunk_lines += found.chunk_lines;
        all.empty_lines += found.empty_lines;
        all.long_methods += found.long_methods;
        all.extra_codings += found.extra_codings;
        all.repeated_chunked += found.repeated_chunked;
        all.repeated_field += found.repeated_field;
        all.empty_codings += found.empty_codings;
        all.unused_upgrades += found.unused_upgrades;
        all.replayed_refusals += found.replayed_refusals;
        all.replayed_limits += found.replayed_limits;
        all.connects += found.connects;
        all.half_closes += found.half_closes;
        all.half_close_connects += found.half_close_connects;
        all.answered_on += found.answered_on;
        all.closing_http10 += found.closing_http10;
        all.generated_closing_http10 += found.generated_closing_http10;
        all.first_listed = all.first_listed.or(found.first_listed);
        all.first_bare_lf = all.first_bare_lf.or(found.first_bare_lf);
        all.first_both = all.first_both.or(found.first_both);
        all.first_chunk_line = all.first_chunk_line.or(found.first_chunk_line);
        all.first_empty_lines = all.first_empty_lines.or(found.first_empty_lines);
        all.first_long_method = all.first_long_method.or(found.first_long_method);
        all.first_extra_coding = all.first_extra_coding.or(found.first_extra_coding);
        all.first_repeated_chunked = all.first_repeated_chunked.or(found.first_repeated_chunked);
        all.first_repeated_field = all.first_repeated_field.or(found.first_repeated_field);
        all.first_empty_coding = all.first_empty_coding.or(found.first_empty_coding);
        all.first_unused_upgrade = all.first_unused_upgrade.or(found.first_unused_upgrade);
        all.first_connect = all.first_connect.or(found.first_connect);
        all.first_half_close = all.first_half_close.or(found.first_half_close);
        all.first_answered_on = all.first_answered_on.or(found.first_answered_on);
        all.failures.extend(found.failures);
        all.trace.extend(found.trace);
    }
    all
}

fn report(seed: u64, found: &Found) {
    let Found {
        streams,
        same,
        answered,
        last_replied,
        switched,
        listed,
        bare_lfs,
        both_framings,
        chunk_lines,
        empty_lines,
        long_methods,
        extra_codings,
        repeated_chunked,
        repeated_field,
        empty_codings,
        unused_upgrades,
        replayed_refusals,
        replayed_limits,
        connects,
        half_closes,
        half_close_connects,
        answered_on,
        closing_http10,
        generated,
        generated_closing_http10,
        first_listed,
        first_bare_lf,
        first_both,
        first_chunk_line,
        first_empty_lines,
        first_long_method,
        first_extra_coding,
        first_repeated_chunked,
        first_repeated_field,
        first_empty_coding,
        first_unused_upgrade,
        first_connect,
        first_half_close,
        first_answered_on,
        failures,
        trace,
    } = found;
    for line in trace {
        eprintln!("{line}");
    }
    let limit_or_grammar = listed
        - bare_lfs
        - both_framings
        - chunk_lines
        - empty_lines
        - long_methods
        - extra_codings
        - repeated_chunked
        - repeated_field
        - empty_codings
        - unused_upgrades
        - connects
        - half_closes
        - answered_on
        - closing_http10;
    eprintln!(
        "H1 FUZZ seed={seed} streams={streams} same={same} (the app answered in {answered}) listed={listed} (head at the limit in {limit_or_grammar}, of which held by a replay in {replayed_limits}, a bare LF among trailers in {bare_lfs}, a length and chunks in {both_framings}, a size line outside the grammar in {chunk_lines}, empty lines past the cap in {empty_lines}, a method at the limit in {long_methods}, a refusal behind an unused Upgrade in {unused_upgrades}, a CONNECT refused in {connects}, answered behind a half-close in {half_closes}, of which a CONNECT refused in the replay in {half_close_connects}, answered on behind hyper's close in {answered_on}, closing HTTP/1.0 in {closing_http10}, extra coding in {extra_codings}, repeated chunked in {repeated_chunked}, repeated field in {repeated_field}, empty coding in {empty_codings}) failed={} last_request_replied={last_replied} committed_switches_alike={switched} replayed_refusals={replayed_refusals}",
        failures.len()
    );
    eprintln!("H1 HTTP/1.0 token differences in generated streams: {generated_closing_http10} of {generated}");
    let firsts = [
        first_listed,
        first_bare_lf,
        first_both,
        first_chunk_line,
        first_empty_lines,
        first_long_method,
        first_extra_coding,
        first_repeated_chunked,
        first_repeated_field,
        first_empty_coding,
        first_unused_upgrade,
        first_connect,
        first_half_close,
        first_answered_on,
    ];
    for first in firsts.into_iter().flatten() {
        eprintln!("the first listed difference of its class: {first}");
    }
    for failure in failures.iter().take(20) {
        eprintln!("{failure}");
    }
}

/// The gate, at the size the suite runs every time: the fixed streams and [`IN_SUITE`] made at
/// random.
#[test]
fn own_and_hyper_answer_every_stream_alike() {
    for strict in [false, true] {
        let streams = std::iter::once(0..fixed(&bases()) + IN_SUITE).collect();
        let found = watched_with_order(SEED, bases, streams, STALLED, strict);
        eprintln!("Corten strict pipelining: {strict}");
        report(SEED, &found);
        assert!(
            found.failures.is_empty(),
            "{} of {} streams fail the gate; the first:\n{}",
            found.failures.len(),
            found.streams,
            found.failures[0]
        );
        bounded(&found);
        assert_eq!(found.switched, IN_SUITE.div_ceil(257), "every additional switch committed");
        // The run is of streams that reach the app, and that reach the end of what was sent.
        assert!(found.answered * 2 > found.streams, "the app answered in {} of {} streams", found.answered, found.streams);
        assert!(
            found.last_replied * 4 > found.streams,
            "the last request got a reply on {} of {} streams",
            found.last_replied,
            found.streams
        );
    }
}

/// The gate over [`both_bases`]: a head with a length and chunks, cut in two writes and ended at
/// every byte. Each stream is answered alike while the head is not whole, and differs by the
/// third listed class, and by nothing else, from the byte that ends it: Corten's connection
/// refuses it there and closes, with the same answers before it, where hyper's reads the chunks.
#[test]
fn a_head_with_a_length_and_chunks_differs_by_its_class_alone_wherever_it_is_cut() {
    let base = both_bases().concat();
    let head = find(&base, b"\r\n\r\n").unwrap() + 4;
    let found = watched(SEED, both_bases, std::iter::once(0..fixed(&both_bases())).collect(), STALLED);
    report(SEED, &found);
    assert!(found.failures.is_empty(), "{} streams fail the gate; the first:\n{}", found.failures.len(), found.failures[0]);
    // Cut in two, the whole stream is sent; ended, its head is whole from `head` bytes on.
    let whole = base.len() + (base.len() - head);
    assert_eq!((found.both_framings, found.listed, found.same), (whole, whole, head), "of {} streams", found.streams);
}

/// The long gate run by `rust-release`. Locally, `cargo test --release -p corten-run --all-features
/// --lib -- tests::h1_fuzz::own_and_hyper_answer_every_stream_of_a_long_run_alike --exact --ignored
/// --nocapture`. `H1_FUZZ_SEED` and `H1_FUZZ_STREAMS` override the seed and number of generated
/// streams; `H1_FUZZ_ONLY` (comma-separated stream numbers) replays just those streams. The exact
/// canonical totals are checked only without overrides, and are pinned for a build with
/// `compress` and for one without it. `H1_FUZZ_TRACE` prints a line for each listed stream (its
/// number, its class by its number on the list, whether a replay held it, and for a refusal
/// behind an unused Upgrade the length of hyper's cut and of own's refusal, each with its Date
/// masked), to compare two runs stream by stream, and changes nothing else. The lines come in the
/// order the workers finish, which differs between runs: sort them by `stream=` to compare.
#[test]
#[ignore]
fn own_and_hyper_answer_every_stream_of_a_long_run_alike() {
    let number = |name: &str| std::env::var(name).ok().and_then(|number| number.parse::<u64>().ok());
    let seed = number("H1_FUZZ_SEED").unwrap_or(SEED);
    if let Ok(only) = std::env::var("H1_FUZZ_ONLY") {
        let only: Vec<usize> =
            only.split(',').map(|index| index.trim().parse().expect("H1_FUZZ_ONLY is stream numbers")).collect();
        let found = watched(seed, bases, vec![only.into_iter()], STALLED);
        report(seed, &found);
        assert!(found.failures.is_empty(), "{} of {} streams fail the gate", found.failures.len(), found.streams);
        return;
    }
    let fixed_streams = fixed(&bases());
    let random = number("H1_FUZZ_STREAMS").unwrap_or(250_000) as usize;
    let streams = fixed_streams + random;
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let all = watched(seed, bases, (0..threads).map(|thread| (thread..streams).step_by(threads)).collect(), STALLED);
    report(seed, &all);
    assert_eq!(all.streams, streams, "every stream was sent");
    assert!(all.failures.is_empty(), "{} of {} streams fail the gate", all.failures.len(), all.streams);
    assert_eq!(all.switched, random.div_ceil(257), "every additional switch committed");
    bounded(&all);
    assert!(all.listed * 100 < all.streams, "{} of {} streams differ by a listed class", all.listed, all.streams);

    if ["H1_FUZZ_SEED", "H1_FUZZ_STREAMS", "H1_FUZZ_ONLY"].iter().all(|name| std::env::var_os(name).is_none()) {
        const EXPECTED_SEED: u64 = 20_261_124;
        const EXPECTED_GENERATED: usize = 250_000;
        assert_eq!(seed, EXPECTED_SEED, "the canonical long run's seed");
        assert_eq!(all.streams - fixed_streams, EXPECTED_GENERATED, "the canonical long run's generated stream count");
        // Exact for each feature set. CI's `rust-release` job rechecks the measured class counts.
        // Behind an unused Upgrade, hyper drops the part of a parser refusal it has not flushed
        // when its connection ends, and how much that is depends on the bytes of the answers before it, which
        // `compress` or `compress-rust` changes (`vary: accept-encoding`): so the fourth class's cuts, and the
        // replays that hold some of them, differ with that feature and with the bytes written before a refusal.
        // Keeping Allow on the router's own 405, trimming default headers on staged host refusals and
        // taking the import map's hash out of the pages' policy each change where the refusal is cut. Alike, then
        // listed: head at the limit, bare LF among trailers, length with chunks, a refusal behind
        // an unused Upgrade, a refused CONNECT, a size line outside the grammar, empty lines past
        // the cap, a method at the limit, an answer behind a half-close and requests answered on
        // behind hyper's close, a closing HTTP/1.0 answer without keep-alive, and the four
        // transfer-coding refusals (other, repeated in a list, repeated field, empty); then the
        // refusals and limit refusals held by a replay, and the half-closes whose replay differs
        // by a refused CONNECT. Stream 120458 is alike in both builds: both connections refuse
        // a path-form CONNECT before dispatch.
        // See docs/design.md#choice-own-http1 for the accounting.
        // `compress-rust` alone (no zstd) writes the same `vary` line, and its run gives the same
        // totals: counted with `-p corten-run --features compress-rust`.
        let (features, expected) = if cfg!(feature = "compress-rust") {
            (
                "with `compress` or `compress-rust` (as `--all-features` builds it, and CI)",
                (255_707, 2_111, [268, 5, 59, 301, 0, 26, 0, 3, 959, 0, 253, 50, 41, 106, 40], 16, 3, 0),
            )
        } else {
            (
                "without `compress` (as the default features build it)",
                (255_739, 2_079, [268, 5, 59, 269, 0, 26, 0, 3, 959, 0, 253, 50, 41, 106, 40], 34, 3, 0),
            )
        };
        let limit_or_grammar = all.listed
            - all.bare_lfs
            - all.both_framings
            - all.unused_upgrades
            - all.connects
            - all.chunk_lines
            - all.empty_lines
            - all.long_methods
            - all.extra_codings
            - all.repeated_chunked
            - all.repeated_field
            - all.empty_codings
            - all.half_closes
            - all.answered_on
            - all.closing_http10;
        let classes = [
            limit_or_grammar,
            all.bare_lfs,
            all.both_framings,
            all.unused_upgrades,
            all.connects,
            all.chunk_lines,
            all.empty_lines,
            all.long_methods,
            all.half_closes,
            all.answered_on,
            all.closing_http10,
            all.extra_codings,
            all.repeated_chunked,
            all.repeated_field,
            all.empty_codings,
        ];
        assert_eq!(
            (all.same, all.listed, classes, all.replayed_refusals, all.replayed_limits, all.half_close_connects),
            expected,
            "the canonical long run's totals for a build {features}: (alike, listed, each listed class, replayed refusals, replayed limit refusals, half-closes behind a refused CONNECT)"
        );
    }
}

/// The seeds the gate is run at besides [`SEED`], by [`own_and_hyper_answer_every_stream_alike_at_more_seeds`]:
/// the nine a review ran the long run at, three of which it failed on before the generator
/// counted the pipe and Corten's first read ([`stream`]).
const MORE_SEEDS: [u64; 9] = [1, 2, 3, 424_242, 77_777_777, 918_273_645, 555_000_111, 1_234_567_890_123, 20_261_202];

/// How many streams made at random are sent at each of [`MORE_SEEDS`]: enough to reach the three streams a review failed on at three of them (16,429, 23,274 and
/// 24,317), which 7,000 did not.
const AT_MORE_SEEDS: usize = 30_000;

/// The gate at each of [`MORE_SEEDS`], so that its result is not one seed's: the streams made at
/// random alone (the fixed ones are the same at every seed, and the long run sends them), with no
/// failure and every additional switch committed at each, the head-limit and switch classes
/// within their bound at each and the stricter ones over the seeds together. Pin the transfer
/// refusals per seed too. Run by `rust-release` after the long run. `H1_FUZZ_STREAMS` overrides how many streams
/// each seed sends.
#[test]
#[ignore]
fn own_and_hyper_answer_every_stream_alike_at_more_seeds() {
    let random = std::env::var("H1_FUZZ_STREAMS").ok().and_then(|number| number.parse().ok()).unwrap_or(AT_MORE_SEEDS);
    let fixed_streams = fixed(&bases());
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let runs: Vec<(u64, Found)> = MORE_SEEDS
        .into_iter()
        .map(|seed| {
            let parts = (0..threads).map(|thread| (fixed_streams + thread..fixed_streams + random).step_by(threads)).collect();
            let found = watched(seed, bases, parts, STALLED);
            report(seed, &found);
            (seed, found)
        })
        .collect();
    let mut all = Found::default();
    const CODING_COUNTS: [[usize; 4]; MORE_SEEDS.len()] = [
        [8, 4, 13, 2],
        [3, 6, 8, 4],
        [5, 5, 18, 4],
        [5, 5, 7, 2],
        [4, 2, 10, 6],
        [7, 3, 13, 4],
        [2, 6, 16, 6],
        [7, 7, 21, 3],
        [7, 6, 18, 3],
    ];
    for (at, (seed, found)) in runs.iter().enumerate() {
        if random == AT_MORE_SEEDS {
            let refused = [found.extra_codings, found.repeated_chunked, found.repeated_field, found.empty_codings];
            assert_eq!(refused, CODING_COUNTS[at], "seed {seed}: transfer coding refusals");
        }
        assert_eq!(found.streams, random, "seed {seed}: every stream was sent");
        assert!(found.failures.is_empty(), "seed {seed}: {} of {} streams fail the gate", found.failures.len(), found.streams);
        assert_eq!(found.switched, random.div_ceil(257), "seed {seed}: every additional switch committed");
        let limits_and_switches = found.listed
            - found.bare_lfs
            - found.both_framings
            - found.chunk_lines
            - found.empty_lines
            - found.long_methods
            - found.extra_codings
            - found.repeated_chunked
            - found.repeated_field
            - found.empty_codings
            - found.half_closes
            - found.answered_on
            - found.closing_http10;
        assert!(
            limits_and_switches * 200 < found.streams,
            "seed {seed}: {limits_and_switches} of {} streams differ by a head at the limit, a cut refusal or a CONNECT refusal",
            found.streams
        );
        all.streams += found.streams;
        all.generated += found.generated;
        all.listed += found.listed;
        all.bare_lfs += found.bare_lfs;
        all.both_framings += found.both_framings;
        all.chunk_lines += found.chunk_lines;
        all.empty_lines += found.empty_lines;
        all.long_methods += found.long_methods;
        all.extra_codings += found.extra_codings;
        all.repeated_chunked += found.repeated_chunked;
        all.repeated_field += found.repeated_field;
        all.empty_codings += found.empty_codings;
        all.half_closes += found.half_closes;
        all.answered_on += found.answered_on;
        all.closing_http10 += found.closing_http10;
        all.generated_closing_http10 += found.generated_closing_http10;
        all.connects += found.connects;
        all.half_close_connects += found.half_close_connects;
    }
    // The stricter classes and the tenth, each held to fewer than one stream in 2,000, are a few
    // streams at a seed of this size, as many as the bound allows give or take a few: their bound
    // is held over the seeds together, as it is over the long run's 250,000.
    bounded(&all);
}

/// The streams the long run failed on at three of [`MORE_SEEDS`] before the generator counted the
/// pipe and Corten's first read: a held body over a pipe that holds less than the stream, and two
/// bodies given back that are longer than Corten's first read under the lower limit. Each is
/// now sent to a route the app does not have. The first two are answered alike. The third's
/// client closes its side behind a request whose body came whole, which Corten's connection
/// answers and hyper's does not, as it answers the same writes from a client that stays: the
/// half-close class.
#[test]
fn the_streams_three_seeds_failed_on_are_answered_alike() {
    for (seed, index, half_closes) in [(918_273_645, 23_274, 0), (1_234_567_890_123, 24_317, 0), (555_000_111, 16_429, 1)] {
        let sent = stream(seed, index, &bases()).bytes();
        assert!(find(&sent, b" /hold ").or_else(|| find(&sent, b" /ekho ")).is_some(), "seed {seed}, stream {index}");
        let found = watched(seed, bases, vec![std::iter::once(index)], STALLED);
        report(seed, &found);
        assert!(found.failures.is_empty(), "seed {seed}, stream {index}: {}", found.failures[0]);
        assert_eq!(
            (found.same, found.listed, found.half_closes),
            (1 - half_closes, half_closes, half_closes),
            "seed {seed}, stream {index} is answered alike, or listed by the half-close class"
        );
    }
}

/// The same three streams as they were made before ([`the_streams_three_seeds_failed_on_are_answered_alike`]),
/// to the routes that hold a body and give one back, in one write: the difference the generator
/// keeps from the gate, held from both sides (`docs/design.md#choice-own-http1`, what the gate
/// does not send). Corten's connection sends one answer of the app's, or its head, behind
/// everything hyper's sent, which hyper's never does; both close, and nothing else differs.
///
/// The held body's stream, 8,045 bytes over a pipe of 4,096, comes whole in no first read: it
/// differs by the pipe and by how far each connection reads ahead, and Corten's answers the
/// request behind it, `POST /read`, whole. The two bodies given back come whole in hyper's first
/// read and not in Corten's, 700 bytes under the lower limit. The first fails (a request line
/// read as a trailer), and Corten's connection sends the answer's head the app gave before it
/// reads on, and nothing of its body. The second, 2,588 bytes behind a `GET /wait`, comes whole
/// before its client closes its side: hyper's connection, finding that end, answers it nothing,
/// and Corten's answers it whole, the body given back, as it answers any request that came whole
/// behind a half-close (the half-close class, which the gate lists for such a stream).
#[tokio::test(start_paused = true)]
async fn a_stream_longer_than_cortens_first_read_begins_one_answer_more_there() {
    // The seed and stream, then what Corten's connection sends more: its status line, how its
    // body is framed (a length, chunks, or the close of an HTTP/1.0 answer), and what of its body
    // comes before the close, or `None` for the whole body the request sent, given back.
    type Case = (u64, usize, &'static str, Option<(&'static str, &'static [u8])>, Option<&'static [u8]>);
    let cases: [Case; 3] = [
        (918_273_645, 23_274, "HTTP/1.1 200 OK\r\n", Some(("content-length", b"9")), Some(b"read 7635")),
        (1_234_567_890_123, 24_317, "HTTP/1.1 200 OK\r\n", Some(("transfer-encoding", b"chunked")), Some(b"")),
        (555_000_111, 16_429, "HTTP/1.0 200 OK\r\n", None, None),
    ];
    for (seed, index, status_line, framing, body) in cases {
        let made = stream(seed, index, &bases());
        let mut bytes = made.bytes();
        for (now, was) in [(b" /hold ", b" /held "), (b" /ekho ", b" /echo ")] {
            while let Some(at) = find(&bytes, now) {
                bytes[at..at + was.len()].copy_from_slice(was);
            }
        }
        assert!(bytes.len() > own_first_read(index).min(made.pipe), "seed {seed}, stream {index}");
        // The body of the request given back, everything behind its head.
        let given = find(&bytes, b"PUT /echo ")
            .and_then(|at| find(&bytes[at..], b"\r\n\r\n").map(|end| bytes[at + end + 4..].to_vec()))
            .unwrap_or_default();
        let sent = Stream { writes: vec![bytes], ..made };
        let hyper = exchange(&serve(false, limit(index)), &sent).await;
        let own = exchange(&serve(true, limit(index)), &sent).await;
        let label = format!("seed {seed}, stream {index}:\n  hyper {hyper:?}\n  own   {own:?}");
        assert!(hyper.closed && own.closed && hyper.after.0.is_empty() && own.after.0.is_empty(), "{label}");
        let (theirs, ours) = (&hyper.before.0, &own.before.0);
        let more = ours.strip_prefix(theirs.as_slice()).unwrap_or_else(|| panic!("{label}"));
        // The app's answer and not the connection's refusal, with one complete head with CRLF line
        // ends, framed as the app's answer is, and what of its body came before the close.
        assert!(more.starts_with(status_line.as_bytes()), "{label}");
        assert_eq!(answers(more), [Answer { status: 200, apps: true }], "{label}");
        let mut fields = [httparse::EMPTY_HEADER; 32];
        let mut answer = httparse::Response::new(&mut fields);
        let end = response_head(more, &mut answer).unwrap_or_else(|| panic!("{label}"));
        let framed: Vec<(&str, &[u8])> = answer
            .headers
            .iter()
            .filter(|field| ["content-length", "transfer-encoding"].contains(&field.name))
            .map(|field| (field.name, field.value))
            .collect();
        assert_eq!(framed, framing.into_iter().collect::<Vec<_>>(), "{label}");
        if body.is_none() {
            assert_eq!(given.len(), 2_588, "{label}");
        }
        assert_eq!(&more[end..], body.unwrap_or(&given), "{label}");
        assert_eq!(answers(ours).len(), answers(theirs).len() + 1, "{label}");
    }
}

/// Streams a review's long runs at other seeds failed on, each listed by the class its bytes
/// describe: a request with a length and chunks that Corten's connection refuses where hyper's
/// gave it to the app and answered nothing before it closed (the third class), a complete
/// chunked request behind which the client closed its side, which Corten's answers as hyper's
/// answers it only without the half-close (the ninth), and requests Corten's answers behind hyper's
/// close (the tenth): requests behind a body left unread that hyper's did not read to its end,
/// among them the gate's last request alone, one behind an answer hyper's said it closes
/// behind, a malformed head Corten's refuses, and a request of the stream that asks to close;
/// and a whole `CONNECT` behind which the client closed its side, which Corten's refuses and
/// hyper's answers nothing to, and opens a tunnel for a client that stays (the fifth); and a
/// malformed head both refuse alike, hyper's only once the gate's last request came (the first).
/// Then, from the runs at fresh seeds with the half-close change merged: chunked bodies with a
/// size line outside the grammar behind which the client closed its side, which Corten's refuses
/// and hyper's, without the half-close, reads (the ninth with the sixth). And from the second
/// batch: chunked bodies whose size line the gate's last request finished, outside the grammar,
/// which Corten's refuses where hyper's reads on, one where the app answers the failed body and
/// one where Corten's cuts the answer it had begun (the sixth); and a request whose body had not
/// all come, answered behind a body left unread and closed behind, as hyper's answers it alone
/// (the tenth). And from the third batch: the gate's last request, read behind a body left unread
/// with a byte of that body the edits pushed past its length, answered as hyper's answers the
/// same bytes alone (the tenth). And from the batch on the flip merged again: a `CONNECT` with a
/// body and `Expect: 100-continue`, to which both send `100 Continue` when the app asks for the
/// body, and then Corten's its 501 where hyper's opens the tunnel (the fifth, behind that interim
/// answer), and a chunked body the client's end cut behind two answers hyper's gave before it
/// found that end, where Corten's sends what hyper's sends a client that stays and what it sends
/// that request alone with the same end behind it (the ninth). And from the runs of the half-close
/// change at nine seeds: a chunked body whose last size line the gate's last request finished
/// (the sixth), and a body of 2,436 bytes its handler does not read, which hyper's stops reading
/// part way and closes behind, where Corten's reads it whole and answers the requests behind it
/// as hyper's answers them alone (the tenth).
///
/// Well-formed head prefixes the gate's last request carries past the limit over a 64-byte pipe are answered alike:
/// both connections send the same 431 and close while that request is still going out, which the
/// gate's capture now keeps ([`exchange_capturing`]). Before it did, hyper's was read as silent
/// and open, and the first class held these streams by a replay over a wide pipe; one of them
/// (seed 4402042081, stream 7833), behind an unused `Upgrade`, is of the fourth class, hyper's
/// 431 cut at the 64 bytes its pipe held.
#[test]
fn the_streams_other_seeds_failed_on_are_listed_by_their_class() {
    let alike = [
        (5_300_000_011, 20_625),
        (7_706_029_295, 32_549),
        (424_242, 28_941),
        (4_400_556_945, 23_891),
        (4_402_042_081, 26_829),
        (4_404_084_143, 20_637),
        (4_404_362_606, 8_423),
        // Both connections now refuse a CONNECT outside the registered endpoint.
        (8_800_333_435, 7_918),
        (8_803_000_859, 19_185),
        (8_803_000_859, 35_353),
        (8_803_167_573, 17_284),
        (8_804_667_999, 37_678),
        // Both refuse the non-authority CONNECT before dispatch, including on a half-close.
        (7_701_572_881, 24_419),
    ];
    for (seed, index) in alike {
        let found = watched(seed, bases, vec![std::iter::once(index)], STALLED);
        report(seed, &found);
        assert!(found.failures.is_empty(), "seed {seed}, stream {index}: {}", found.failures[0]);
        assert_eq!((found.same, found.listed), (1, 0), "seed {seed}, stream {index} is answered alike");
    }
    let streams = [
        // The final parse detects bad syntax inside the budget even on an unfinished head.
        (77_777_777, 33_789, LIMIT_OR_GRAMMAR),
        (6_101_454_330, 16_977, LIMIT_OR_GRAMMAR),
        (6_101_607_416, 13_891, LIMIT_OR_GRAMMAR),
        (600_613, 12_353, BOTH_FRAMINGS),
        (23, 32_636, BOTH_FRAMINGS),
        (20_261_203, 8_379, BOTH_FRAMINGS),
        (42, 27_547, BOTH_FRAMINGS),
        (1_099_511_628_211, 36_380, HALF_CLOSE),
        (4_242, 24_673, ANSWERED_ON),
        (9_100_174_235, 15_113, ANSWERED_ON),
        (9_100_269_263, 27_995, ANSWERED_ON),
        (9_100_490_995, 32_945, ANSWERED_ON),
        (6_705_550_640, 12_832, ANSWERED_ON),
        (6_706_493_201, 12_721, ANSWERED_ON),
        (5_303_407_935, 34_870, ANSWERED_ON),
        (7_705_505_011, 14_264, LIMIT_OR_GRAMMAR),
        (4_402_042_081, 7_833, UNUSED_UPGRADE),
        (4_401_299_513, 31_435, HALF_CLOSE),
        (3_115_466_710, 29_626, HALF_CLOSE),
        (6_101_301_244, 11_684, CHUNK_LINE),
        (6_103_827_163, 21_402, CHUNK_LINE),
        (6_100_000_013, 33_002, ANSWERED_ON),
        (7_300_865_401, 18_093, ANSWERED_ON),
        (8_802_584_074, 8_929, HALF_CLOSE),
        (20_261_202, 28_468, CHUNK_LINE),
        (6_101_454_330, 34_295, ANSWERED_ON),
    ];
    for (seed, index, class) in streams {
        let found = watched(seed, bases, vec![std::iter::once(index)], STALLED);
        report(seed, &found);
        assert!(found.failures.is_empty(), "seed {seed}, stream {index}: {}", found.failures[0]);
        let counted = match class {
            BOTH_FRAMINGS => found.both_framings,
            CHUNK_LINE => found.chunk_lines,
            CONNECT_REFUSED => found.connects,
            UNUSED_UPGRADE => found.unused_upgrades,
            HALF_CLOSE => found.half_closes,
            ANSWERED_ON => found.answered_on,
            _ => {
                found.listed
                    - found.bare_lfs
                    - found.both_framings
                    - found.chunk_lines
                    - found.empty_lines
                    - found.long_methods
                    - found.extra_codings
                    - found.repeated_chunked
                    - found.repeated_field
                    - found.empty_codings
                    - found.unused_upgrades
                    - found.connects
                    - found.half_closes
                    - found.answered_on
                    - found.closing_http10
            }
        };
        assert_eq!((found.listed, counted), (1, 1), "seed {seed}, stream {index} is listed as {class:?}");
    }
}

/// The tenth class holds only where hyper's connection gives the same requests, sent alone, the
/// answers Corten's gave behind hyper's close: an answer of another body, a connection kept
/// where hyper's closes behind the gate's last request, or a refusal Corten's did not close
/// behind, is not listed.
#[tokio::test(start_paused = true)]
async fn requests_answered_on_behind_hyper_close_are_listed_only_as_hyper_answers_them_alone() {
    let copy = |own: &Outcome| Outcome {
        before: own.before.clone(),
        closed: own.closed,
        after: own.after.clone(),
        closed_after: own.closed_after,
    };
    let (stream, sent, hyper_server, hyper, own) = exchanged(4_242, 24_673).await;
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await, "hyper {hyper:?}\nown {own:?}");
    let at = find(&own.before.0, b"\r\n\r\nhi").expect("the answer to `GET /`") + 4;
    let mut other = copy(&own);
    other.before.0[at + 1] = b'o';
    assert!(!answered_on(&sent, &stream, &hyper, &other, &hyper_server).await);
    let kept = Outcome { closed_after: false, ..copy(&own) };
    assert!(!answered_on(&sent, &stream, &hyper, &kept, &hyper_server).await);
    // hyper's answer that says it closes, read on by Corten's (seed 6705550640): listed only where
    // Corten's answer is the same without that line.
    let (stream, sent, hyper_server, hyper, own) = exchanged(6_705_550_640, 12_832).await;
    assert!(find(&hyper.before.0, b"\r\nconnection: close\r\n").is_some(), "hyper {hyper:?}");
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await, "hyper {hyper:?}\nown {own:?}");
    let mut other = copy(&own);
    let at = find(&other.before.0, b"\r\n\r\nwaited").expect("the answer to `GET /wait`") + 4;
    other.before.0[at + 5] = b'e';
    assert!(!answered_on(&sent, &stream, &hyper, &other, &hyper_server).await);
    // Corten's own 400 to a malformed head behind a body hyper did not read on (seed 6706493201):
    // listed only where Corten's closed behind it.
    let (stream, sent, hyper_server, hyper, own) = exchanged(6_706_493_201, 12_721).await;
    assert!(own.before.0.ends_with(b"\r\n\r\n") && find(&own.before.0, b"HTTP/1.1 400 Bad Request\r\n").is_some(), "own {own:?}");
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await, "hyper {hyper:?}\nown {own:?}");
    let open = Outcome { closed: false, ..copy(&own) };
    assert!(!answered_on(&sent, &stream, &hyper, &open, &hyper_server).await);
    // A request of the stream that asks to close, answered by Corten's behind hyper's close (seed
    // 5303407935): listed only where Corten's closed behind it, as hyper's does behind it alone.
    let (stream, sent, hyper_server, hyper, own) = exchanged(5_303_407_935, 34_870).await;
    assert!(!stream.closes && own.after.0.is_empty(), "own {own:?}");
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await, "hyper {hyper:?}\nown {own:?}");
    let open = Outcome { closed: false, ..copy(&own) };
    assert!(!answered_on(&sent, &stream, &hyper, &open, &hyper_server).await);
}

/// An app can answer its last request before the body arrives whole. The gate needs the head
/// in Corten's capture, even though it checks the rest of the body and replays the original writes.
#[tokio::test(start_paused = true)]
async fn an_early_close_after_an_app_answer_still_needs_the_request_head() {
    let stream = stream(6_100_000_013, 33_002, &bases());
    let (hyper, own, wide) = (serve(false, limit(stream.index)), serve(true, limit(stream.index)), serve(false, WIDE));
    let theirs = observed_exchange(&hyper, &stream).await;
    let mut ours = observed_exchange(&own, &stream).await;
    let answers = all(&ours.outcome);
    assert_eq!(answers.last(), Some(&Answer { status: 405, apps: true }));
    assert!(ours.outcome.closed && ours.submitted.len() < stream.bytes().len() && ours.probe == 0);
    assert_eq!(judged(&stream, (&hyper, &wide, None), &theirs, &ours, None).await.verdict, Verdict::Listed(ANSWERED_ON));

    ours.submitted.truncate(unanswered_from(&ours.submitted, answers.len() - 1).unwrap());
    assert_eq!(
        judged(&stream, (&hyper, &wide, None), &theirs, &ours, None).await.verdict,
        Verdict::Laxer("own answers more requests than hyper")
    );
}

/// The last request or the app can ask to close before the body has all come. The tenth
/// class still needs the replay's exact reply and close (RFC 9112 sections 9.3 and 9.6).
#[tokio::test(start_paused = true)]
async fn an_early_close_requested_by_the_last_head_needs_an_exact_replay() {
    let body = "x".repeat(64 * 1024);
    for (request, ending) in [("POST /unread HTTP/1.1\r\nconnection: close", "unread"), ("GET /close HTTP/1.1", "bye")] {
        let first = b"POST /unread HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n";
        let head = format!("{request}\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n", body.len());
        let last = [head.as_bytes(), body.as_bytes()].concat();
        let stream = Stream { index: 1, writes: vec![first.to_vec(), last.clone()], closes: false, pipe: 1024 };
        let (hyper, own, wide) = (serve(false, limit(stream.index)), serve(true, limit(stream.index)), serve(false, WIDE));
        // Model a peer that took only the first request and closed. Use its real reply rather
        // than relying on the two servers to stop at different writes on this pipe.
        let theirs = observed_exchange(&hyper, &Stream { writes: vec![first.to_vec()], closes: true, ..stream.clone() }).await;
        assert!(theirs.outcome.closed && answers(&theirs.outcome.before.0).len() == 1);
        let ours = observed_exchange(&own, &stream).await;
        assert!(ours.outcome.closed && ours.probe == 0);
        assert!(ours.submitted.starts_with(&[first.as_slice(), head.as_bytes()].concat()));
        assert!(ours.submitted.len() < first.len() + last.len());

        let replay = exchange(&hyper, &Stream { writes: vec![last.clone()], pipe: WIDE, ..stream.clone() }).await;
        let reply = replay.before.0;
        assert!(replay.closed && reply.ends_with(format!("\r\n\r\n{ending}").as_bytes()));
        assert_eq!(answers(&reply), [Answer { status: 200, apps: true }]);
        assert_eq!(final_head(&ours.outcome.before.0).unwrap().1, reply);
        assert_eq!(judged(&stream, (&hyper, &wide, None), &theirs, &ours, None).await.verdict, Verdict::Listed(ANSWERED_ON));

        // The same reply is not enough if the replay keeps its side open.
        let (open, mut accept) = tokio::sync::mpsc::unbounded_channel::<DuplexStream>();
        let replay = tokio::spawn(async move {
            let mut conn = accept.recv().await.unwrap();
            let mut input = vec![0; last.len()];
            conn.read_exact(&mut input).await.unwrap();
            assert_eq!(input, last);
            conn.write_all(&reply).await.unwrap();
            conn.read_to_end(&mut Vec::new()).await.unwrap();
        });
        let verdict = judged(&stream, (&open, &wide, None), &theirs, &ours, None).await.verdict;
        drop(open);
        replay.await.unwrap();
        assert_eq!(verdict, Verdict::Laxer("own answers more requests than hyper"));
    }
}

/// A chunked body the client's end cut behind two answers (seed 8802584074): hyper's finds that
/// end while it sends the first, long answer and stops behind the second, where Corten's answers
/// the third request too, with the head of the answer the app began from its body, and closes
/// when the body fails. That is of the ninth class only where hyper's sends the same bytes to a
/// client that stays, and the same last answer to that request sent alone with the same end
/// behind it, and the request's body is in fact unfinished.
#[tokio::test(start_paused = true)]
async fn a_half_close_inside_the_last_body_is_listed_only_as_hyper_answers_that_request_alone() {
    let (stream, _, hyper_server, hyper, own) = exchanged(8_802_584_074, 8_929).await;
    assert!(stream.closes && matches!(judge(&hyper, &own, false, None), Verdict::Laxer(_)), "hyper {hyper:?}\nown {own:?}");
    let replay = exchange(&hyper_server, &Stream { closes: false, ..stream.clone() }).await;
    assert_eq!(replay.before, own.before, "the replay sends own's bytes");
    assert!(half_close_held_behind_an_unfinished_body(&stream, &hyper, &replay, &own, &hyper_server).await);
    // Not where the last answer is other than hyper's to that request alone, even where the
    // replay has it too.
    let last = own.before.0.windows(7).rposition(|part| part == b"HTTP/1.").unwrap();
    let mut other = own.clone();
    other.before.0[last + 9] = b'4';
    let other_replay = Outcome { before: other.before.clone(), ..replay.clone() };
    assert!(!half_close_held_behind_an_unfinished_body(&stream, &hyper, &other_replay, &other, &hyper_server).await);
    // Nor where the replay differs, answers the request behind the stream, or the client stays.
    let short_replay = Outcome { before: Sent(own.before.0[..last].to_vec()), ..replay.clone() };
    assert!(!half_close_held_behind_an_unfinished_body(&stream, &hyper, &short_replay, &own, &hyper_server).await);
    let answered = Outcome { after: "HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n".into(), ..replay.clone() };
    assert!(!half_close_held_behind_an_unfinished_body(&stream, &hyper, &answered, &own, &hyper_server).await);
    let stays = Stream { closes: false, ..stream.clone() };
    assert!(!half_close_held_behind_an_unfinished_body(&stays, &hyper, &replay, &own, &hyper_server).await);
    // Nor where the body came whole: then the request is one the other compositions judge.
    let whole = Stream { writes: vec![[stream.bytes(), b"\nx\r\n0\r\n\r\n".to_vec()].concat()], ..stream.clone() };
    assert!(!half_close_held_behind_an_unfinished_body(&whole, &hyper, &replay, &own, &hyper_server).await);
}

/// The verdict [`judged`] gives `own` against `hyper` for `stream`, each connection having
/// accepted the stream's bytes and, where it had not closed and the client had not closed its
/// side, the gate's last request; `counted`: Corten's own count of a stricter rule's refusals.
async fn verdict_of(stream: &Stream, hyper: &Outcome, own: &Outcome, counted: Option<&'static str>) -> Verdict {
    let accepted = |outcome: &Outcome| {
        let probe = if outcome.closed || stream.closes { 0 } else { last_request(stream.index).len() };
        Exchange {
            outcome: outcome.clone(),
            submitted: [stream.bytes(), last_request(stream.index).as_bytes()[..probe].to_vec()].concat(),
            wire: Wire::default(),
            sent_fin: false,
            probe,
        }
    };
    let (hyper_server, wide_hyper) = (serve(false, limit(stream.index)), serve(false, 1 << 20));
    judged(stream, (&hyper_server, &wide_hyper, None), &accepted(hyper), &accepted(own), counted).await.verdict
}

fn closed_with(before: &[u8]) -> Outcome {
    Outcome { before: Sent(before.to_vec()), closed: true, after: Sent::default(), closed_after: true }
}

/// Behind a client's half-close, Corten's connection answers every request that came whole (RFC
/// 9112 section 9.6). Where it answers one more than hyper's and leaves a third whole request
/// unanswered, the half-close class, whose replay answers all three, does not hold it, and the
/// tenth class's replay of the one request more must not list it either (code review 1). Corten's
/// answering all three is the control.
#[tokio::test(start_paused = true)]
async fn a_whole_request_left_unanswered_behind_a_half_close_is_listed_by_neither_class() {
    let requests = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET /json HTTP/1.1\r\nhost: localhost\r\n\r\nGET /empty HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let stream = Stream { index: 1, writes: vec![requests.as_bytes().to_vec()], closes: true, pipe: WIDE };
    let stays = exchange(&serve(false, limit(1)), &Stream { closes: false, ..stream.clone() }).await;
    let (one, two) = (before_answer(&stays.before.0, 1).unwrap(), before_answer(&stays.before.0, 2).unwrap());
    assert_eq!(answers(two).len(), 2, "{stays:?}");
    let verdict = verdict_of(&stream, &closed_with(one), &closed_with(two), None).await;
    assert!(matches!(verdict, Verdict::Laxer(_)), "{verdict:?}");
    let verdict = verdict_of(&stream, &closed_with(one), &closed_with(&stays.before.0), None).await;
    assert_eq!(verdict, Verdict::Listed(HALF_CLOSE));
}

/// The same for a head that came whole and is malformed, which Corten's connection refuses with its
/// 400 behind a client's half-close as anywhere (RFC 9112 section 2.2): behind hyper's close after
/// the first answer, an outcome that answers the second request and closes without that refusal
/// is not of the tenth class (security re-review note 7). Corten's own outcome, with the refusal,
/// is the control.
#[tokio::test(start_paused = true)]
async fn a_malformed_head_left_unrefused_behind_a_half_close_is_not_answered_on() {
    let requests = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET /json HTTP/1.1\r\nhost: localhost\r\n\r\nGET / HTTP/1.1\r\nbad line\r\n\r\n";
    let stream = Stream { index: 1, writes: vec![requests.as_bytes().to_vec()], closes: true, pipe: WIDE };
    let hyper_server = serve(false, limit(1));
    let own = exchange(&serve(true, limit(1)), &stream).await;
    let refused = answers(&own.before.0).last() == Some(&Answer { status: 400, apps: false });
    assert!(own.closed && refused && answers(&own.before.0).len() == 3, "{own:?}");
    let hyper = closed_with(before_answer(&own.before.0, 1).unwrap());
    let unrefused = closed_with(before_answer(&own.before.0, 2).unwrap());
    let sent = stream.bytes();
    let found = [
        answered_on(&sent, &stream, &hyper, &own, &hyper_server).await,
        answered_on(&sent, &stream, &hyper, &unrefused, &hyper_server).await,
    ];
    assert_eq!(found, [true, false], "with the refusal, and without it: own {own:?}");
}

/// Over a pipe that holds little, a head the gate's last request carried past the limit (seed
/// 4400556945): hyper's 431, sent and closed behind while that request was still going out, is
/// captured ([`exchange_capturing`]), so the two connections are compared by what each sent and
/// are alike, with no replay over a wide pipe. Before the capture kept it, hyper's was read as
/// silent and open, and the first class held the stream by such a replay.
#[tokio::test(start_paused = true)]
async fn a_narrow_pipe_refusal_at_the_limit_is_compared_by_both_431s() {
    let (seed, index) = (4_400_556_945, 23_891);
    let stream = stream(seed, index, &bases());
    let limit = limit(index);
    let (hyper, own, wide_hyper) = (serve(false, limit), serve(true, limit), serve(false, 1 << 20));
    let (theirs, ours) = (observed_exchange(&hyper, &stream).await, observed_exchange(&own, &stream).await);
    assert!(stream.pipe != WIDE && theirs.probe < last_request(index).len(), "hyper took {} bytes", theirs.probe);
    for outcome in [&theirs.outcome, &ours.outcome] {
        assert!(
            !outcome.closed && outcome.closed_after && refusal_with_code(outcome).map(|(_, code)| code) == Some(431),
            "{outcome:?}"
        );
    }
    assert_eq!(judged(&stream, (&hyper, &wide_hyper, None), &theirs, &ours, None).await.verdict, Verdict::Same);
}

/// If the peer really stays open and sends nothing behind the preceding answers, the whole
/// 431 and close on Corten's side fail the gate rather than count as a listed difference.
#[tokio::test(start_paused = true)]
async fn an_open_silent_peer_is_not_listed_as_a_narrow_pipe_refusal_at_the_limit() {
    let (seed, index) = (4_400_556_945, 23_891);
    let stream = stream(seed, index, &bases());
    let limit = limit(index);
    assert!(stream.pipe != WIDE && !stream.closes);
    let ours = observed_exchange(&serve(true, limit), &stream).await;
    let outcome = &ours.outcome;
    assert!(!outcome.closed && outcome.closed_after && empty_refusal(&outcome.after.0, 431), "{outcome:?}");
    assert!(refused_head_reaches(&ours.submitted, outcome, limit).is_some());

    let (silent, mut accepted) = tokio::sync::mpsc::unbounded_channel::<DuplexStream>();
    let (theirs, ()) = tokio::join!(observed_exchange(&silent, &stream), async {
        let mut peer = accepted.recv().await.unwrap();
        peer.write_all(&ours.outcome.before.0).await.unwrap();
        tokio::io::copy(&mut peer, &mut tokio::io::sink()).await.unwrap();
    });
    assert_eq!(theirs.outcome.before, ours.outcome.before);
    assert!(!theirs.outcome.closed && !theirs.outcome.closed_after && theirs.outcome.after.0.is_empty());
    assert_eq!(theirs.probe, last_request(index).len());

    let (hyper, wide_hyper) = (serve(false, limit), serve(false, 1 << 20));
    let verdict = judged(&stream, (&hyper, &wide_hyper, None), &theirs, &ours, None).await.verdict;
    assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
}

/// The judge takes one answer more of the app's, to the body Corten's refused by the second
/// class's rule or the sixth's, only framed as a server may frame it: one length of digits, or
/// chunks alone, or neither, and never a 2xx to a `CONNECT`, which opens a tunnel (code review 3);
/// no framing on a 204, and no chunks on an HTTP/1.0 answer (RFC 9110 section 8.6, RFC 9112
/// section 6.1; code re-review 5). Each wrong framing is behind a body its right one would frame,
/// so that framing alone keeps it out (security re-review 5). The framing is the judge's part
/// alone: before the judge is given the class, the answer must be the fixture's
/// ([`checked_refusal`]), so none of these answers made up for `/seen`, framed well or not, is
/// listed in a run ([`one_answer_more_to_the_refused_body_must_match_the_fixture`]).
#[tokio::test(start_paused = true)]
async fn one_answer_more_to_the_refused_body_is_listed_only_framed_as_a_server_frames_one() {
    let reply = |line: &str, fields: &str, body: &str| {
        format!("{line}\r\nx-content-type-options: nosniff\r\n{fields}date: -\r\n\r\n{body}")
    };
    let app = |fields: &str, body: &str| reply("HTTP/1.1 200 OK", fields, body);
    let one = app("content-length: 2\r\n", "hi");
    let reading = Outcome { before: one.as_str().into(), closed: false, after: Sent::default(), closed_after: false };
    let closed =
        |before: String| Outcome { before: before.as_str().into(), closed: true, after: Sent::default(), closed_after: true };
    for class in [BARE_LF, CHUNK_LINE] {
        let sent = format!(
            "GET / HTTP/1.1\r\nhost: a\r\n\r\nPOST /seen HTTP/1.1\r\nhost: a\r\ntransfer-encoding: chunked\r\n\r\n{}",
            if class == BARE_LF { "0\r\nx: 1\n\r\n" } else { "5 \r\nhello\r\n0\r\n\r\n" }
        );
        let refused = class_by_bytes(sent.as_bytes(), &closed(one.clone() + &app("", "")), 700);
        assert_eq!(refused.map(|(found, index, ..)| (found, index)), Some((class, 1)));
        let mut framed_well = Vec::new();
        let mut answered = |line: &str, fields: &str, body: &str| {
            let own = closed(one.clone() + &reply(line, fields, body));
            let verdict = judge(&reading, &own, false, refused);
            if verdict == Verdict::Listed(class) {
                framed_well.push(own);
            }
            verdict
        };
        let mut more = |fields: &str, body: &str| answered("HTTP/1.1 200 OK", fields, body);
        assert_eq!(more("content-length: 6\r\n", "failed"), Verdict::Listed(class));
        assert_eq!(more("transfer-encoding: chunked\r\n", "2\r\nhi\r\n0\r\n\r\n"), Verdict::Listed(class));
        assert_eq!(more("", "failed"), Verdict::Listed(class));
        assert_eq!(answered("HTTP/1.1 204 No Content", "", ""), Verdict::Listed(class), "an empty 204");
        assert_eq!(answered("HTTP/1.0 200 OK", "content-length: 6\r\n", "failed"), Verdict::Listed(class), "HTTP/1.0");
        let cases = [
            ("two lengths", "HTTP/1.1 200 OK", "content-length: 2\r\ncontent-length: 5\r\n", "hi"),
            (
                "a length and chunks",
                "HTTP/1.1 200 OK",
                "transfer-encoding: chunked\r\ncontent-length: 2\r\n",
                "2\r\nhi\r\n0\r\n\r\n",
            ),
            ("a signed length", "HTTP/1.1 200 OK", "content-length: +2\r\n", "hi"),
            ("a coding other than chunked", "HTTP/1.1 200 OK", "transfer-encoding: gzip\r\n", "2\r\nhi\r\n0\r\n\r\n"),
            ("an empty 204 with a length", "HTTP/1.1 204 No Content", "content-length: 0\r\n", ""),
            ("an empty 204 with chunks", "HTTP/1.1 204 No Content", "transfer-encoding: chunked\r\n", ""),
            ("chunks on an HTTP/1.0 answer", "HTTP/1.0 200 OK", "transfer-encoding: chunked\r\n", "2\r\nhi\r\n0\r\n\r\n"),
        ];
        let wrong: Vec<_> = cases
            .iter()
            .map(|(name, line, fields, body)| (name, answered(line, fields, body)))
            .filter(|(_, verdict)| matches!(verdict, Verdict::Listed(_)))
            .collect();
        assert!(wrong.is_empty(), "{class}: {wrong:?}");
        assert_eq!(framed_well.len(), 5, "{class}");
        for own in &framed_well {
            assert!(checked_refusal(sent.as_bytes(), own, refused.unwrap()).await.is_err(), "{class}: {own:?}");
        }
    }
    let silent = Outcome { before: Sent::default(), closed: false, after: Sent::default(), closed_after: false };
    let tunnel = closed(app("", ""));
    let body = "transfer-encoding: chunked\r\n\r\n5 \r\nhello\r\n0\r\n\r\n";
    let connect = format!("CONNECT localhost:443 HTTP/1.1\r\nhost: localhost:443\r\n{body}");
    let refused = class_by_bytes(connect.as_bytes(), &tunnel, 700);
    assert_eq!(refused.map(|(class, index, ..)| (class, index)), Some((CHUNK_LINE, 0)));
    let verdict = judge(&silent, &tunnel, false, refused);
    assert!(!matches!(verdict, Verdict::Listed(_)), "a 2xx to a CONNECT: {verdict:?}");
    let post = format!("POST /echo HTTP/1.1\r\nhost: localhost\r\n{body}");
    assert_eq!(judge(&silent, &tunnel, false, class_by_bytes(post.as_bytes(), &tunnel, 700)), Verdict::Listed(CHUNK_LINE));
}

/// A framed answer to the bad body is not enough: `/seen` must send its diagnostic for that
/// request. A properly framed 204, a different header, and a different payload all fail the gate.
#[tokio::test(start_paused = true)]
async fn one_answer_more_to_the_refused_body_must_match_the_fixture() {
    let server = serve(true, 700);
    for (class, body) in [(BARE_LF, "0\r\nx: 1\n\r\n"), (CHUNK_LINE, "5 \r\nhello\r\n0\r\n\r\n")] {
        let text = format!("GET / HTTP/1.1\r\nhost: localhost\r\n\r\nPOST /seen HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n{body}");
        let stream = Stream { index: 1, writes: vec![text.into_bytes()], closes: false, pipe: WIDE };
        let own = exchange(&server, &stream).await;
        let wire = own.wire();
        let prior = before_answer(&wire, 1).unwrap();
        let reply = std::str::from_utf8(&wire[prior.len()..]).unwrap();
        assert!(own.closed && reply.ends_with(" body failed"), "{own:?}");
        let hyper = Outcome { before: Sent(prior.to_vec()), closed: false, after: Sent::default(), closed_after: false };
        let (head, diagnostic) = reply.split_once("\r\n\r\n").unwrap();
        let offset = prior.len();
        let last = |reply: &str| closed_with(&[&wire[..offset], reply.as_bytes()].concat());
        for (label, candidate, listed) in [
            ("the fixture reply", own.clone(), true),
            ("a cut in the diagnostic", last(&format!("{head}\r\n\r\n{}", &diagnostic[..10])), true),
            ("a well-framed 204", last("HTTP/1.1 204 No Content\r\nx-content-type-options: nosniff\r\ndate: -\r\n\r\n"), false),
            ("another status with the same body", last(&reply.replacen("200 OK", "201 Created", 1)), false),
            ("an extra header", last(&format!("{head}\r\nx-extra: value\r\n\r\n{diagnostic}")), false),
            ("a different payload", last(&reply.replace(" body failed", " body passed")), false),
            ("a different fingerprint", last(&format!("{head}\r\n\r\nseen 0000000000000000 body failed")), false),
            ("an unrelated byte behind the reply", last(&format!("{reply}x")), false),
        ] {
            let sent = &stream.writes[0];
            assert_eq!(class_by_bytes(sent, &candidate, 700).map(|(c, at, ..)| (c, at)), Some((class, 1)), "{label}");
            let result = verdict_of(&stream, &hyper, &candidate, Some(class)).await;
            assert_eq!(result == Verdict::Listed(class), listed, "{class}: {label}: {result:?}");
            if !listed {
                assert_eq!(result, Verdict::Laxer("the reply to the refused body differs from the fixture's"), "{label}");
            }
        }
    }
}

/// What Corten's connection sends for one request, `line` and `fields` with a chunked body whose
/// last size line is refused (the sixth class), from the start of that answer.
async fn fixture_refused_reply(
    server: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
    line: &str,
    fields: &str,
) -> (Vec<u8>, String, Refused) {
    let text = format!("{line} HTTP/1.1\r\n{fields}transfer-encoding: chunked\r\n\r\n2\r\nhi\r\n0 \r\n\r\n");
    let stream = Stream { index: 1, writes: vec![text.into_bytes()], closes: false, pipe: WIDE };
    let own = exchange(server, &stream).await;
    let sent = stream.bytes();
    let refused = class_by_bytes(&sent, &own, 700).unwrap();
    assert_eq!((refused.0, refused.1), (CHUNK_LINE, 0), "{line}: {own:?}");
    (sent, String::from_utf8(own.wire().into_owned()).unwrap(), refused)
}

/// An answer with no content is held to the head the router gives it: a `HEAD` says its `GET`'s
/// length where that is known (`/`) and none where it is not (`/stream`), and a 204 or 304 has no
/// framing. A length of zero, chunks or a byte of content added to any of them fails.
#[tokio::test(start_paused = true)]
async fn fixture_reply_to_a_refused_body_preserves_framing_without_content() {
    let server = serve(true, 700);
    for (line, status, length) in [
        ("HEAD /", "200 OK", Some("content-length: 2\r\n")),
        ("HEAD /stream", "200 OK", None),
        ("GET /none", "204 No Content", None),
        ("GET /unchanged", "304 Not Modified", None),
    ] {
        let (sent, reply, refused) = fixture_refused_reply(&server, line, "host: localhost\r\n").await;
        let (head, content) = reply.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with(&format!("HTTP/1.1 {status}\r\n")), "{line}: {reply:?}");
        assert!(content.is_empty() && !head.contains("transfer-encoding:"), "{line}: {reply:?}");
        assert_eq!(head.contains("content-length:"), length.is_some(), "{line}: {reply:?}");
        assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()), "{line}: {reply:?}");

        let wrong_length = match length {
            Some(length) => reply.replacen(length, "content-length: 0\r\n", 1),
            None => format!("{head}\r\ncontent-length: 0\r\n\r\n"),
        };
        for wrong in [wrong_length, format!("{head}\r\ntransfer-encoding: chunked\r\n\r\n"), format!("{reply}x")] {
            assert_eq!(fixture_body_reply(&sent, wrong.as_bytes(), refused).await, None, "{line}: {wrong:?}");
        }
    }
}

/// A body of unknown size is held chunk by chunk, and one that fails (`/echo`, given the body's
/// error) ends where the fixture's does, with no last chunk and none of the data read before.
#[tokio::test(start_paused = true)]
async fn fixture_reply_to_a_refused_body_checks_chunks_and_the_body_error() {
    let server = serve(true, 700);
    let (sent, reply, refused) = fixture_refused_reply(&server, "GET /stream", "host: localhost\r\n").await;
    let (head, content) = reply.split_once("\r\n\r\n").unwrap();
    assert!(head.contains("transfer-encoding: chunked"), "{head:?}");
    assert!(content.starts_with("5\r\nfirst\r\n") && content.ends_with("4\r\nlast\r\n0\r\n\r\n"));
    assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()));
    let wrong = reply.replacen("first", "other", 1);
    assert_eq!(fixture_body_reply(&sent, wrong.as_bytes(), refused).await, None);

    let (sent, reply, refused) = fixture_refused_reply(&server, "POST /echo", "host: localhost\r\n").await;
    let (head, content) = reply.split_once("\r\n\r\n").unwrap();
    assert!(head.contains("transfer-encoding: chunked") && content.is_empty(), "{reply:?}");
    assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()));
    for body in ["0\r\n\r\n", "2\r\nhi\r\n"] {
        let wrong = format!("{reply}{body}");
        assert_eq!(fixture_body_reply(&sent, wrong.as_bytes(), refused).await, None, "{wrong:?}");
    }
}

/// The fixture's answer to a client that asked to close says so, and an HTTP/1.1 request with no
/// `Host` line is the router's 400 by the mark both connections give it, not the app's answer.
#[tokio::test(start_paused = true)]
async fn fixture_reply_to_a_refused_body_checks_the_clients_close_and_host_mark() {
    let server = serve(true, 700);
    let fields = "host: localhost\r\nconnection: close\r\n";
    let (sent, reply, refused) = fixture_refused_reply(&server, "POST /seen", fields).await;
    assert!(reply.contains("connection: close\r\n") && reply.ends_with(" body failed"), "{reply:?}");
    assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()));
    let without_close = reply.replace("connection: close\r\n", "");
    assert_eq!(fixture_body_reply(&sent, without_close.as_bytes(), refused).await, None, "{without_close:?}");

    let (_, answered, _) = fixture_refused_reply(&server, "GET /", "host: localhost\r\n").await;
    let (sent, reply, refused) = fixture_refused_reply(&server, "GET /", "").await;
    assert!(reply.starts_with("HTTP/1.1 400 Bad Request\r\n"), "{reply:?}");
    assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()));
    assert_eq!(fixture_body_reply(&sent, answered.as_bytes(), refused).await, None, "{answered:?}");
}

/// A `100 Continue` before the answer is taken where the last `Expect` line asks for it, as both
/// connections read it, whatever an earlier one says; and refused where it does not.
#[tokio::test(start_paused = true)]
async fn fixture_reply_to_a_refused_body_checks_the_last_expect_field() {
    let server = serve(true, 700);
    for (expect, interim) in [
        ("expect: 100-continue\r\n", true),
        ("expect: nonsense\r\nExpect: 100-Continue\r\n", true),
        ("expect: 100-continue\r\nExpect: nonsense\r\n", false),
        ("", false),
    ] {
        let fields = format!("host: localhost\r\n{expect}");
        let (sent, reply, refused) = fixture_refused_reply(&server, "POST /seen", &fields).await;
        assert_eq!(reply.as_bytes().starts_with(CONTINUE), interim, "{expect:?}: {reply:?}");
        assert!(reply.ends_with(" body failed"), "{reply:?}");
        assert_eq!(fixture_body_reply(&sent, reply.as_bytes(), refused).await, Some(()), "{expect:?}");
        let wrong = [CONTINUE, reply.as_bytes()].concat();
        assert_eq!(fixture_body_reply(&sent, &wrong, refused).await, None, "{expect:?}");
    }
}

/// The tenth class takes hyper's answer that says it closes, where Corten's is the same answer
/// without that line, only as the line hyper's connection adds behind a body it will not read to
/// its end (seed 6705550640, the control). The app's own `connection: close` (the `/close` route)
/// is not passed over: Corten's answer without it, and an answer more behind it, is not listed,
/// whether that request had a body or not, and whether its target is the path or the absolute
/// form the router takes the same path from (RFC 9112 sections 3.2.2 and 9.6; code review 4, and
/// the code re-review's 1).
#[tokio::test(start_paused = true)]
async fn an_answer_more_behind_the_apps_own_close_is_not_listed() {
    let hyper_server = serve(false, limit(1));
    let last = "GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    let alone = Stream { index: 1, writes: vec![last.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let alone = exchange(&hyper_server, &alone).await;
    for first in [
        "GET /close HTTP/1.1\r\nhost: localhost\r\n\r\n",
        "GET /close HTTP/1.1\r\nhost: localhost\r\ncontent-length: 3\r\n\r\nabc",
        "GET http://localhost/close HTTP/1.1\r\nhost: localhost\r\ncontent-length: 3\r\n\r\nabc",
    ] {
        let stream = Stream { index: 1, writes: vec![format!("{first}{last}").into_bytes()], closes: false, pipe: WIDE };
        let hyper = exchange(&hyper_server, &stream).await;
        const CLOSES: &[u8] = b"\r\nconnection: close";
        let said = find(&hyper.before.0, b"\r\nconnection: close\r\n").expect("the app's close");
        assert!(hyper.closed && hyper.after.0.is_empty(), "{hyper:?}");
        let without = [&hyper.before.0[..said], &hyper.before.0[said + CLOSES.len()..]].concat();
        let own = closed_with(&[without, alone.before.0.clone()].concat());
        assert!(!answered_on(&stream.bytes(), &stream, &hyper, &own, &hyper_server).await, "{first:?}");
    }
    // hyper's answers must end where their framing does before Corten's answer more can begin
    // there: not behind an answer cut short of its length. The same answer whole is the control.
    let (first, second) = ("GET /json HTTP/1.1\r\nhost: localhost\r\n\r\n", "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n");
    let alone = |text: &str| Stream { index: 1, writes: vec![text.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let (one, two) =
        (exchange(&hyper_server, &alone(first)).await.before.0, exchange(&hyper_server, &alone(second)).await.before.0);
    let stream = Stream { index: 1, writes: vec![format!("{first}{second}").into_bytes()], closes: true, pipe: WIDE };
    for (answer, listed) in [(&one[..], true), (&one[..one.len() - 1], false)] {
        let (hyper, own) = (closed_with(answer), closed_with(&[answer, &two].concat()));
        assert_eq!(answered_on(&stream.bytes(), &stream, &hyper, &own, &hyper_server).await, listed, "{hyper:?}");
    }
    let (stream, sent, hyper_server, hyper, own) = exchanged(6_705_550_640, 12_832).await;
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await);
}

/// The tenth class takes nothing behind a refusal of hyper's connection's own: answering on behind
/// a request whose framing was refused is what RFC 9112 section 6.3 closes against (security
/// re-review 1). A `POST /read` with a signed length, which hyper's refuses with its 400 and closes
/// behind, over a wide pipe: an own outcome with the same refusal without its `connection: close`,
/// kept open and answering the gate's last request as hyper's answers it, is not listed; nor,
/// behind an HTTP/1.0 keep-alive request, the same refusal with no `Connection` line at all. The
/// nine streams the class lists are its control
/// (`the_streams_other_seeds_failed_on_are_listed_by_their_class`).
#[tokio::test(start_paused = true)]
async fn an_answer_more_behind_hypers_own_refusal_is_not_listed() {
    let hyper_server = serve(false, limit(1));
    let probe = exchange(&hyper_server, &Stream { index: 1, writes: Vec::new(), closes: false, pipe: WIDE }).await;
    assert!(!probe.after.0.is_empty(), "{probe:?}");
    let post = "POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: +5\r\n\r\nhello";
    let mut listed = Vec::new();
    for (name, text) in [
        ("a signed length", post.to_owned()),
        ("behind an HTTP/1.0 keep-alive request", format!("GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{post}")),
    ] {
        let stream = Stream { index: 1, writes: vec![text.into_bytes()], closes: false, pipe: WIDE };
        let hyper = exchange(&hyper_server, &stream).await;
        let refused = answers(&hyper.before.0).last() == Some(&Answer { status: 400, apps: false });
        assert!(hyper.closed && hyper.after.0.is_empty() && refused, "{name}: {hyper:?}");
        const CLOSES: &[u8] = b"\r\nconnection: close";
        let without = match find(&hyper.before.0, b"\r\nconnection: close\r\n") {
            Some(at) => [&hyper.before.0[..at], &hyper.before.0[at + CLOSES.len()..]].concat(),
            None => hyper.before.0.clone(),
        };
        let own = Outcome { before: Sent(without), closed: false, after: probe.after.clone(), closed_after: true };
        let sent = [stream.bytes(), last_request(1).into_bytes()].concat();
        if answered_on(&sent, &stream, &hyper, &own, &hyper_server).await {
            listed.push(format!("{name}: hyper {hyper:?}\nown {own:?}"));
        }
    }
    assert!(listed.is_empty(), "{listed:#?}");
}

/// The tenth class takes requests Corten's answered before their body had all come and closed
/// behind only where hyper's, given them in the stream's own writes, closes behind them too
/// (seed 6100000013, the control): not where hyper's answers them alike and stays open
/// (security review 2).
#[tokio::test(start_paused = true)]
async fn requests_answered_before_their_body_came_are_listed_only_where_hyper_closes_behind_them_too() {
    let hyper_server = serve(false, limit(1));
    let (first, second) = ("GET /json HTTP/1.1\r\nhost: localhost\r\n\r\n", "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n");
    let alone = |text: &str| Stream { index: 1, writes: vec![text.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let (one, two) =
        (exchange(&hyper_server, &alone(first)).await.before.0, exchange(&hyper_server, &alone(second)).await.before.0);
    let stream =
        Stream { index: 1, writes: vec![first.as_bytes().to_vec(), second.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let own = closed_with(&[one.clone(), two].concat());
    assert!(!answered_on(&stream.bytes(), &stream, &closed_with(&one), &own, &hyper_server).await);
    let (stream, sent, hyper_server, hyper, own) = exchanged(6_100_000_013, 33_002).await;
    assert!(answered_on(&sent, &stream, &hyper, &own, &hyper_server).await);
}

/// The fifth class takes a `100 Continue` both connections sent before the refused tunnel only
/// where the `CONNECT` asked for it, an HTTP/1.1 head whose framing the request parser takes
/// (chunks as the last coding, or one length of digits, not both) for content, with
/// `Expect: 100-continue`, and only that one interim answer, unframed (RFC 9110 sections 10.1.1
/// and 15.2, RFC 9112 section 6.3; code review 5, code re-review 4, security re-review 5). An
/// HTTP/1.0 `CONNECT` asks for none: a server ignores that expectation there.
#[test]
fn a_continue_before_a_refused_connect_is_listed_only_where_the_connect_asked_for_it() {
    let continued = "HTTP/1.1 100 Continue\r\n\r\n";
    let listed = refused_connect_listed;
    let head = "CONNECT localhost:443 HTTP/1.1\r\nhost: localhost:443\r\n";
    let asks = format!("{head}content-length: 5\r\nexpect: 100-continue\r\n\r\nhello");
    let chunked = format!("{head}transfer-encoding: chunked\r\nExpect: 100-Continue\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
    let http10 =
        "CONNECT localhost:443 HTTP/1.0\r\nhost: localhost:443\r\ncontent-length: 5\r\nexpect: 100-continue\r\n\r\nhello";
    assert_eq!(listed(&asks, continued), Some(CONNECT_REFUSED));
    assert_eq!(listed(&chunked, continued), Some(CONNECT_REFUSED));
    assert_eq!(listed(&asks, ""), Some(CONNECT_REFUSED), "and without one");
    assert_eq!(listed(http10, ""), Some(CONNECT_REFUSED), "an HTTP/1.0 CONNECT without one");
    let cases = [
        ("a CONNECT that asked for none", format!("{head}\r\n"), continued),
        ("content without the expectation", format!("{head}content-length: 5\r\n\r\nhello"), continued),
        ("the expectation without content", format!("{head}expect: 100-continue\r\n\r\n"), continued),
        ("an empty length", format!("{head}content-length: 0\r\nexpect: 100-continue\r\n\r\n"), continued),
        ("two interim answers", asks.clone(), "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 100 Continue\r\n\r\n"),
        ("another interim answer", asks.clone(), "HTTP/1.1 103 Early Hints\r\n\r\n"),
        ("a 102", asks.clone(), "HTTP/1.1 102 Processing\r\n\r\n"),
        (
            "a coding other than chunked alone",
            format!("{head}transfer-encoding: gzip\r\nexpect: 100-continue\r\n\r\nhello"),
            continued,
        ),
        ("a signed length", format!("{head}content-length: +5\r\nexpect: 100-continue\r\n\r\nhello"), continued),
        (
            "a length and chunks",
            format!(
                "{head}content-length: 5\r\ntransfer-encoding: chunked\r\nexpect: 100-continue\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
            ),
            continued,
        ),
        ("another expectation", format!("{head}content-length: 5\r\nexpect: nonsense\r\n\r\nhello"), continued),
        (
            "another expectation on a second line",
            format!("{head}content-length: 5\r\nexpect: 100-continue\r\nexpect: nonsense\r\n\r\nhello"),
            continued,
        ),
        ("an HTTP/1.0 CONNECT", http10.to_owned(), continued),
    ];
    let wrong: Vec<_> =
        cases.iter().filter(|(_, connect, interim)| listed(connect, interim).is_some()).map(|(name, ..)| name).collect();
    assert!(wrong.is_empty(), "listed: {wrong:?}");
}

/// The fifth class for a `CONNECT` after a `GET /`, answered by hyper with its tunnel and by
/// Corten's connection with its 501, each behind `interim` (nothing, or the interim answers both
/// sent): the class it is listed in, if any.
fn refused_connect_listed(connect: &str, interim: &str) -> Option<&'static str> {
    let outcome = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let prior = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    let sent = format!("GET / HTTP/1.1\r\nhost: localhost\r\n\r\n{connect}");
    // The tunnel and the refusal of the `CONNECT`'s own version, as each server writes them.
    let (tunnel, refusal) = if connect.contains(" HTTP/1.0\r\n") {
        (
            "HTTP/1.0 200 OK\r\ndate: -\r\n\r\n",
            "HTTP/1.0 501 Not Implemented\r\ncache-control: private, no-store\r\ncontent-length: 0\r\ndate: -\r\n\r\n",
        )
    } else {
        ("HTTP/1.1 200 OK\r\ndate: -\r\n\r\n", "HTTP/1.1 501 Not Implemented\r\ncache-control: private, no-store\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n")
    };
    let (hyper, own) = (outcome(&format!("{prior}{interim}{tunnel}")), outcome(&format!("{prior}{interim}{refusal}")));
    switch_difference(sent.as_bytes(), &hyper, &own).and_then(|candidate| candidate.listed(&hyper, None, &own, false))
}

/// A refused `CONNECT` is of the fifth class only where the request parser takes the framing of
/// its head, with a `100 Continue` before the refusal or without one: framing that parser refuses
/// is refused before any route sees the request, with its 400, or its 431 where the first
/// `Content-Length` line says `u64::MAX - 1` or `u64::MAX` (a length that does not fit 64 bits is a
/// 400), and no tunnel is replaced (RFC 9112 section 6.3; code review 4, third round).
/// The same `CONNECT`s framed as that parser takes them, and one framing no body, are the control:
/// a check of how both connections frame the bytes behind a `CONNECT`'s head, which RFC 9110
/// section 9.3.6 gives no content.
#[test]
fn a_refused_connect_is_listed_only_with_framing_the_request_parser_takes() {
    let head = "CONNECT localhost:443 HTTP/1.1\r\nhost: localhost:443\r\n";
    assert_eq!(refused_connect_listed(&format!("{head}\r\n"), ""), Some(CONNECT_REFUSED));
    assert_eq!(refused_connect_listed(&format!("{head}content-length: 5\r\n\r\nhello"), ""), Some(CONNECT_REFUSED));
    let chunked = format!("{head}transfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
    assert_eq!(refused_connect_listed(&chunked, ""), Some(CONNECT_REFUSED));
    let cases = [
        ("a signed length", format!("{head}content-length: +5\r\n\r\nhello")),
        ("a coding other than chunked alone", format!("{head}transfer-encoding: gzip\r\n\r\nhello")),
        ("a length and chunks", format!("{head}content-length: 5\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n")),
        ("two lengths that differ", format!("{head}content-length: 5\r\ncontent-length: 6\r\n\r\nhello")),
        ("a length past what the parser takes", format!("{head}content-length: 18446744073709551614\r\n\r\nhello")),
        (
            "chunks on an HTTP/1.0 CONNECT",
            "CONNECT localhost:443 HTTP/1.0\r\nhost: localhost:443\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
                .to_owned(),
        ),
    ];
    let wrong: Vec<_> =
        cases.iter().filter(|(_, connect)| refused_connect_listed(connect, "").is_some()).map(|(name, _)| name).collect();
    assert!(wrong.is_empty(), "listed: {wrong:?}");
}

/// The half-close class for a request whose body the client's end cut (seed 8802584074) holds only
/// a body cut short, the start of one its head frames, while hyper's replay without the half-close
/// still waits for it: not a replay already closed, not a body malformed where it stops, not a body
/// that came whole, not behind an answer cut short of its length (code review 6, security review 2
/// and 6). A body cut behind the `100 Continue` both sent the request, which asked for it, is held
/// as one without.
#[tokio::test(start_paused = true)]
async fn a_half_close_inside_the_last_body_is_listed_only_for_a_body_cut_short_while_the_replay_waits() {
    let hyper_server = serve(false, limit(1));
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let ending = |text: &str| Stream { index: 1, writes: vec![text.as_bytes().to_vec()], closes: true, pipe: WIDE };
    let first = exchange(&hyper_server, &ending(get)).await.before.0;
    assert_eq!(answers(&first).len(), 1);
    let short_first =
        String::from_utf8(first.clone()).unwrap().replacen("content-length: 2", "content-length: 5", 1).into_bytes();
    let chunked = "POST /seen HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n";
    let cases = [
        ("a chunked body cut short", format!("{chunked}\r\n5\r\nhel"), &first, false, true),
        ("a replay already closed", format!("{chunked}\r\n5\r\nhel"), &first, true, false),
        ("a body malformed where it stops", format!("{chunked}\r\nzz\r\nhello\r\n0\r\n\r\n"), &first, false, false),
        (
            "a body that came whole",
            "POST /seen HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nhello".to_owned(),
            &first,
            false,
            false,
        ),
        ("behind an answer cut short", format!("{chunked}\r\n5\r\nhel"), &short_first, false, false),
        ("a body cut behind the 100 it asked for", format!("{chunked}expect: 100-continue\r\n\r\n5\r\nhel"), &first, false, true),
    ];
    for (name, second, before, replay_closed, held) in cases {
        let stream = ending(&format!("{get}{second}"));
        let last = exchange(&hyper_server, &ending(&second)).await.before.0;
        assert!(!last.is_empty(), "{name}");
        let own = closed_with(&[before.clone(), last].concat());
        let replay = Outcome { closed: replay_closed, ..own.clone() };
        let found = half_close_held_behind_an_unfinished_body(&stream, &closed_with(before), &replay, &own, &hyper_server).await;
        assert_eq!(found, held, "{name}: {own:?}");
    }
}

/// The close hyper adds behind a body the app left unread is passed over only behind a request
/// whose head frames content as the request parser takes framing: a length above zero in digits,
/// or chunks alone, never a length of zero however written, a signed length, another coding or
/// both lines (RFC 9112 section 6.3; code re-review 3).
#[test]
fn the_close_behind_an_unread_body_is_taken_only_behind_content_the_parser_frames() {
    let request = "POST /read HTTP/1.1\r\nhost: localhost\r\n";
    let content = |head: &str| left_a_body(format!("{request}{head}\r\n").as_bytes(), 1);
    let cases = [
        ("a length", "content-length: 5\r\n", true),
        ("chunks", "transfer-encoding: chunked\r\n", true),
        ("a length of zero in two digits", "content-length: 00\r\n", false),
        ("a signed length", "content-length: +5\r\n", false),
        ("a coding other than chunked", "transfer-encoding: gzip\r\n", false),
        ("a length and chunks", "content-length: 5\r\ntransfer-encoding: chunked\r\n", false),
    ];
    let wrong: Vec<_> = cases.iter().filter(|(_, head, framed)| content(head) != *framed).map(|(name, ..)| name).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    // A target the common parser takes and no URI is (`<`), which the request parser refuses with
    // its 400 before the app sees the request: not taken (security review 3, third round).
    let unparsed = b"POST /a<b HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\n";
    let mut fields = [httparse::EMPTY_HEADER; 100];
    assert!(matches!(httparse::Request::new(&mut fields).parse(unparsed), Ok(httparse::Status::Complete(_))));
    assert!("/a<b".parse::<::http::Uri>().is_err());
    assert!(!left_a_body(unparsed, 1), "a target that is no URI");
}

/// Whether the bytes behind `head` (the lines after a request line, each ending in CRLF) are cut
/// short of the body the head frames ([`cut_short`]).
fn cut_short_behind(head: &str, body: &str) -> bool {
    let head = format!("POST /seen HTTP/1.1\r\nhost: localhost\r\n{head}\r\n");
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut request = httparse::Request::new(&mut fields);
    assert!(matches!(request.parse(head.as_bytes()), Ok(httparse::Status::Complete(_))), "{head:?}");
    cut_short(&request, body.as_bytes())
}

/// A body is cut short only where some bytes behind it could still finish it as its head frames it
/// (RFC 9112 sections 6.3 and 7.1): not a size line whose extension no bytes behind can make one
/// the grammar has, nor an unfinished line no size or trailer line begins, nor a line cut at its CR
/// that is not whole, nor a size past what a size holds, nor a whole trailer line that is no field
/// line, nor framing the request parser refuses; two lines of the same length are one length, as
/// that parser reads them (code re-review 3, security re-review note 7).
#[test]
fn a_body_is_cut_short_only_where_bytes_behind_could_finish_it() {
    let chunked = "transfer-encoding: chunked\r\n";
    let cases = [
        ("a chunk cut short", chunked, "5\r\nhel", true),
        ("a size line cut", chunked, "5", true),
        ("an extension cut in its name", chunked, "5;ex", true),
        ("an extension cut behind its equals sign", chunked, "5;ext= ", true),
        ("an extension cut in a quoted value", chunked, "5;ext=\"a b\\", true),
        ("a size line cut at its CR", chunked, "5;ext=a\r", true),
        ("a trailer line whole, the body not ended", chunked, "5\r\nhello\r\n0\r\nx-t: 1\r\n", true),
        ("a trailer line cut", chunked, "5\r\nhello\r\n0\r\nx-t: 1", true),
        ("the last line cut at its CR", chunked, "5\r\nhello\r\n0\r\n\r", true),
        ("a length cut short", "content-length: 5\r\n", "hel", true),
        ("two lines of the same length", "content-length: 5\r\ncontent-length: 5\r\n", "hel", true),
        ("an extension no bytes behind make valid", chunked, "5;ext=@", false),
        ("a byte no size line has behind its size", chunked, "5 zz", false),
        ("a size cut past what a size can hold", chunked, "11111111111111111", false),
        ("a CR inside a cut size line", chunked, "5;a\rb", false),
        ("a CR inside a cut trailer line", chunked, "5\r\nhello\r\n0\r\nx-t: a\rb", false),
        ("a size line cut at its CR with an extension unfinished", chunked, "5;ext=\r", false),
        ("a trailer line cut at its CR with no colon", chunked, "5\r\nhello\r\n0\r\nx-t\r", false),
        ("a trailer line with no colon", chunked, "5\r\nhello\r\n0\r\nbad line\r\n", false),
        ("a trailer line with no name", chunked, "5\r\nhello\r\n0\r\n: x\r\n", false),
        ("a trailer line with a control byte", chunked, "5\r\nhello\r\n0\r\nx-t: a\x01\r\n", false),
        ("a cut trailer line no field line begins", chunked, "5\r\nhello\r\n0\r\nbad line", false),
        ("two lengths that differ", "content-length: 5\r\ncontent-length: 6\r\n", "hel", false),
        ("a signed length", "content-length: +5\r\n", "hel", false),
        ("a coding other than chunked", "transfer-encoding: gzip\r\n", "5\r\nhel", false),
        ("a length and chunks", "content-length: 9\r\ntransfer-encoding: chunked\r\n", "5\r\nhel", false),
    ];
    let wrong: Vec<_> = cases.iter().filter(|(_, head, body, cut)| cut_short_behind(head, body) != *cut).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A size that runs past the offsets the gate's walk of a chunked body holds (a `usize`) is no cut
/// that walk takes for one a body can finish: it adds its sizes without wrapping (code re-review 3,
/// security re-review 3). The bound is the walker's, not the connection's reader's nor RFC 9112
/// section 7.1's.
#[test]
fn a_chunk_size_past_the_end_of_memory_is_not_cut_short() {
    assert!(!cut_short_behind("transfer-encoding: chunked\r\n", "1\r\na\r\nFFFFFFFFFFFFFFEC\r\n"));
    // Nor where the end cut that size's line: the shortest line that finishes it still runs past
    // those offsets with the chunk data behind it (code review 5, third round), counting the bytes
    // an extension the end cut needs to be whole, a value behind its `=` or an escaped byte and a
    // quote behind a backslash (code low 3, fourth round). A size that fits with its line and chunk
    // data is the control, and so is each extension's one size less.
    let most = format!("{:X}", usize::MAX);
    let fits = format!("{:X}", usize::MAX >> 1);
    // A size whose line, behind `extension`, finished in `ending` bytes and a CRLF, ends with its
    // chunk at the last offset a `usize` holds, or one past it (`past`).
    let edge = |extension: &str, ending: usize, past: bool| {
        let size = usize::MAX - (most.len() + extension.len() + ending + 2) + usize::from(past);
        format!("{size:X}{extension}")
    };
    let cases = [
        ("the largest size, cut in its size", most.clone(), false),
        ("the largest size, cut at its CR", format!("{most}\r"), false),
        ("the largest size, cut in an extension", format!("{most};a"), false),
        ("a size past the end behind a chunk, cut in its size", "1\r\na\r\nFFFFFFFFFFFFFFEC".to_owned(), false),
        ("an extension cut behind its `=`, its value past the end", edge(";a=", 1, true), false),
        ("an extension cut behind a backslash, its byte and quote past the end", edge(";a=\"b\\", 2, true), false),
        ("a size that fits, cut in its size", fits.clone(), true),
        ("a size that fits, cut at its CR", format!("{fits}\r"), true),
        ("a size that fits, cut in an extension", format!("{fits};a"), true),
        ("an extension cut behind its `=`, its value at the end", edge(";a=", 1, false), true),
        ("an extension cut behind a backslash, its byte and quote at the end", edge(";a=\"b\\", 2, false), true),
    ];
    let chunked = "transfer-encoding: chunked\r\n";
    let wrong: Vec<_> =
        cases.iter().filter(|(_, body, cut)| cut_short_behind(chunked, body) != *cut).map(|(name, ..)| name).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Framing the request parser refuses frames no body (`crate::h1::head`), and the gate reads it as
/// that parser does at both of its edges (code review 2 and security review 2, third round): a
/// length of `u64::MAX - 1` or `u64::MAX`, which it refuses as too large, frames nothing, and a
/// last coding is `chunked` only in visible ASCII with spaces and tabs trimmed from it, not once
/// Unicode white space is. It also refuses chunks on HTTP/1.0, and the last `Transfer-Encoding`
/// line decides (security review 3, third round).
#[test]
fn framing_the_request_parser_refuses_frames_no_body() {
    let cut = |line: &str, head: &str, body: &str| {
        let head = format!("{line}\r\nhost: localhost\r\n{head}\r\n");
        let mut fields = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut fields);
        assert!(matches!(request.parse(head.as_bytes()), Ok(httparse::Status::Complete(_))), "{head:?}");
        cut_short(&request, body.as_bytes())
    };
    let post = "POST /seen HTTP/1.1";
    let cases = [
        ("the largest length the parser takes", post, "content-length: 18446744073709551613\r\n", "hel", true),
        ("a length one past it", post, "content-length: 18446744073709551614\r\n", "hel", false),
        ("the largest length", post, "content-length: 18446744073709551615\r\n", "hel", false),
        ("chunked with spaces and tabs around it", post, "transfer-encoding: \t chunked\t \r\n", "5\r\nhel", true),
        ("another coding before chunked", post, "transfer-encoding: gzip, \t chunked\r\n", "5\r\nhel", false),
        ("chunked behind a no-break space", post, "transfer-encoding: gzip,\u{a0}chunked\r\n", "5\r\nhel", false),
        ("chunked before a no-break space", post, "transfer-encoding: chunked\u{a0}\r\n", "5\r\nhel", false),
        ("chunked behind a coding with a no-break space", post, "transfer-encoding: gzip\u{a0}, chunked\r\n", "5\r\nhel", false),
        ("chunks on HTTP/1.0", "POST /seen HTTP/1.0", "transfer-encoding: chunked\r\n", "5\r\nhel", false),
        (
            "chunked on the last of two lines",
            post,
            "transfer-encoding: gzip\r\ntransfer-encoding: chunked\r\n",
            "5\r\nhel",
            false,
        ),
        (
            "chunked on the first of two lines",
            post,
            "transfer-encoding: chunked\r\ntransfer-encoding: gzip\r\n",
            "5\r\nhel",
            false,
        ),
    ];
    let wrong: Vec<_> = cases.iter().filter(|(_, line, head, body, cut_short)| cut(line, head, body) != *cut_short).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// One answer more to a body refused by the second class's rule or the sixth's is never in chunks
/// where the refused request is HTTP/1.0, whatever the answer's own version: its client cannot read
/// them (RFC 9112 section 6.1; code review 1, third round). The request's version is read with the
/// class from the refused request's bytes. The same answer to the same request on HTTP/1.1 is the
/// control.
#[test]
fn a_chunked_answer_more_to_a_refused_http_1_0_request_is_not_listed() {
    let reply = |line: &str, fields: &str, body: &str| {
        format!("{line}\r\nx-content-type-options: nosniff\r\n{fields}date: -\r\n\r\n{body}")
    };
    let one = reply("HTTP/1.1 200 X", "content-length: 2\r\n", "hi");
    let reading = Outcome { before: one.as_str().into(), closed: false, after: Sent::default(), closed_after: false };
    let own = Outcome {
        before: (one.clone() + &reply("HTTP/1.1 200 X", "transfer-encoding: chunked\r\n", "2\r\nhi\r\n0\r\n\r\n"))
            .as_str()
            .into(),
        closed: true,
        after: Sent::default(),
        closed_after: true,
    };
    for (class, body) in [(CHUNK_LINE, "5 \r\nhello\r\n0\r\n\r\n"), (BARE_LF, "0\r\nx: 1\n\r\n")] {
        let verdict = |version: &str| {
            let sent = format!(
                "GET / HTTP/1.1\r\nhost: a\r\n\r\nPOST /seen {version}\r\nhost: a\r\ntransfer-encoding: chunked\r\n\r\n{body}"
            );
            let refused = class_by_bytes(sent.as_bytes(), &own, 700);
            assert_eq!(refused.map(|(class, index, ..)| (class, index)), Some((class, 1)), "{version}");
            judge(&reading, &own, false, refused)
        };
        assert_eq!(verdict("HTTP/1.1"), Verdict::Listed(class));
        let verdict = verdict("HTTP/1.0");
        assert!(!matches!(verdict, Verdict::Listed(_)), "{class}: {verdict:?}");
    }
}

/// Behind a client's half-close, a head the request parser refuses (`crate::h1::head`) is refused
/// by Corten's connection with its own answer (RFC 9112 sections 2.2 and 6.3), so an outcome that
/// answers the requests before it and closes without that refusal is not of the tenth class: a
/// whole head whose framing that parser refuses (a signed length, nothing behind it; code review 3,
/// third round), and, with a cut body behind it, a whole head whose target is no URI, one whose
/// target is longer than a URI holds, one longer than the limit on a head, and one of more than 100
/// lines (code should-fix 2 and security low 2, fourth round). Each is checked and named on its
/// own, and Corten's connection is shown to refuse each. A head the parser takes whose body the
/// client's end cut short is no such head, and stays listed: the control.
#[tokio::test(start_paused = true)]
async fn a_head_the_request_parser_refuses_left_unrefused_behind_a_half_close_is_not_answered_on() {
    let first = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET /json HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let hyper_server = serve(false, limit(1));
    let post =
        |target: &str, fields: &str| format!("POST {target} HTTP/1.1\r\nhost: localhost\r\n{fields}content-length: 5\r\n\r\nhe");
    // Answered on behind the first answer, and the refusal Corten's own connection sends.
    let unrefused = async |last: &str| {
        let stream = Stream { index: 1, writes: vec![format!("{first}{last}").into_bytes()], closes: true, pipe: WIDE };
        let own = exchange(&serve(true, limit(1)), &stream).await;
        let hyper = closed_with(before_answer(&own.before.0, 1).unwrap());
        let unrefused = closed_with(before_answer(&own.before.0, 2).unwrap());
        assert_eq!(answers(&unrefused.before.0).len(), 2, "{own:?}");
        let refusal = answers(&own.before.0).get(2).copied().filter(|answer| own.closed && !answer.apps);
        (answered_on(&stream.bytes(), &stream, &hyper, &unrefused, &hyper_server).await, refusal.map(|answer| answer.status))
    };
    assert_eq!(unrefused(&post("/seen", "")).await, (true, None), "a body cut short");
    let cases = [
        ("framing the parser refuses", "POST /seen HTTP/1.1\r\nhost: localhost\r\ncontent-length: +5\r\n\r\n".to_owned(), 400),
        ("a target that is no URI", post("/a<b", ""), 400),
        ("a target longer than a URI holds", post(&format!("/{}", "a".repeat(u16::MAX.into())), ""), 431),
        ("a head longer than the limit", post("/seen", &format!("x-long: {}\r\n", "a".repeat(limit(1)))), 431),
        ("more than 100 lines", post("/seen", &"x: 1\r\n".repeat(100)), 431),
    ];
    let mut wrong = Vec::new();
    for (name, last, status) in cases {
        let found = unrefused(&last).await;
        if found != (false, Some(status)) {
            wrong.push((name, found));
        }
    }
    assert!(wrong.is_empty(), "(answered on, Corten's refusal): {wrong:?}");
}

/// Behind a client's half-close, a head not yet whole that reaches the limit on a head is refused
/// by Corten's connection without waiting for the rest (its 431, or its 501 where the method fills
/// the limit; RFC 9112 section 3), so an outcome that answers the requests before it and closes
/// without that refusal is not listed by [`judged`] (code should-fix 1 and security low 1, fifth
/// round): the security review's stream, a value of 700 bytes with no line end behind two answered
/// requests; a head as long as the limit; and a method that fills it. Each is checked and named on
/// its own, and Corten's connection is shown to refuse each. A head a byte short of the limit,
/// which Corten's connection, finding the client's end, closes behind unanswered as hyper's does,
/// stays listed: the control. Empty lines alone fill no limit the gate sends under (more than 32
/// bytes of them are refused first), so they, and the rest, are shown against Corten's connection
/// at limits small enough: [`refused_as_a_head`] reads each head not yet whole as that connection
/// does, a byte past what each needs and a byte short of it.
#[tokio::test(start_paused = true)]
async fn an_unfinished_head_at_the_limit_left_unrefused_behind_a_half_close_is_not_listed() {
    let first = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\nGET /json HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let begun = "GET /seen HTTP/1.1\r\nhost: localhost\r\nx-long: ";
    let long = |length: usize| format!("{begun}{}", "a".repeat(length - begun.len()));
    // The verdict on an outcome that answers the two requests before `last` and closes, behind
    // hyper's close after the first answer, and the refusal Corten's own connection sends.
    let unrefused = async |last: &str| {
        let stream = Stream { index: 1, writes: vec![format!("{first}{last}").into_bytes()], closes: true, pipe: WIDE };
        let own = exchange(&serve(true, limit(1)), &stream).await;
        let hyper = closed_with(before_answer(&own.before.0, 1).unwrap());
        let unrefused = closed_with(before_answer(&own.before.0, 2).unwrap_or(&own.before.0));
        assert_eq!(answers(&unrefused.before.0).len(), 2, "{own:?}");
        let refusal = answers(&own.before.0).get(2).copied().filter(|answer| own.closed && !answer.apps);
        (verdict_of(&stream, &hyper, &unrefused, None).await, refusal.map(|answer| answer.status))
    };
    let short = unrefused(&long(limit(1) - 1)).await;
    assert_eq!(short, (Verdict::Listed(ANSWERED_ON), None), "a head a byte short of the limit");
    let cases = [
        ("the security review's head", format!("{begun}{}", "a".repeat(700)), 431),
        ("a head as long as the limit", long(limit(1)), 431),
        ("a method that fills the limit", "A".repeat(limit(1)), 501),
    ];
    let mut wrong = Vec::new();
    for (name, last, status) in cases {
        let (verdict, refusal) = unrefused(&last).await;
        if matches!(verdict, Verdict::Listed(_)) || refusal != Some(status) {
            wrong.push((name, verdict, refusal));
        }
    }
    assert!(wrong.is_empty(), "(verdict, Corten's refusal): {wrong:?}");
    // Each head not yet whole, at a limit it reaches and one a byte longer.
    let unfinished = [
        ("a head", "POST /a<b HTTP/1.1\r\nhost: loc".to_owned()),
        ("a method", "A".repeat(32)),
        ("empty lines", "\r\n".repeat(4)),
        ("empty lines and a head", "\r\n\r\nGET / HT".to_owned()),
    ];
    let mut unlike = Vec::new();
    for (name, head) in unfinished {
        for limit in [head.len(), head.len() + 1] {
            let stream = Stream { index: 1, writes: vec![head.clone().into_bytes()], closes: true, pipe: WIDE };
            let own = exchange(&serve(true, limit), &stream).await;
            let refused = own.closed && answers(&own.before.0).iter().any(|answer| !answer.apps);
            if refused != refused_as_a_head(head.as_bytes(), limit) || refused != (limit == head.len()) {
                unlike.push((name, limit, own));
            }
        }
    }
    assert!(unlike.is_empty(), "read otherwise than Corten's connection reads it: {unlike:?}");
}

/// [`refused_as_a_head`] reads a head as the request parser does at each of its edges (code
/// should-fix 2 and security low 2, fourth round): a target no longer than a URI holds and one
/// byte longer, which the gate's limits on a head also refuse and a wide limit does not; a head as
/// long as the limit and one byte longer; 100 lines and 101, whole or not; a target that is no URI;
/// framing that parser refuses. A head not yet whole is refused once it reaches the limit, and a
/// byte short of it is not (code should-fix 1 and security low 1, fifth round): a head, a method
/// that fills the limit, empty lines that fill it, and empty lines with a head behind them, each
/// named on its own. The wide-limit cases show the URI's own refusal of a long target; at the
/// gate's limits on a head such a target is a head too large first. And the parser's checks of a
/// method, a name and a value, with the `http` types, refuse no byte the common parser takes, so
/// they add no refusal of their own.
#[test]
fn a_head_the_request_parser_refuses_is_read_as_it_reads_one() {
    const WIDE_LIMIT: usize = 1 << 20;
    let head =
        |target: &str, fields: &str| format!("POST {target} HTTP/1.1\r\nhost: localhost\r\n{fields}content-length: 5\r\n\r\n");
    let ordinary = head("/seen", "");
    let longest = format!("/{}", "a".repeat(usize::from(u16::MAX) - 2));
    assert_eq!(longest.len(), usize::from(u16::MAX - 1), "the parser's longest target");
    let unfinished = "POST /a<b HTTP/1.1\r\nhost: loc".to_owned();
    let cases = [
        ("a head the parser takes", ordinary.clone(), WIDE_LIMIT, false),
        ("the longest target a URI holds", head(&longest, ""), WIDE_LIMIT, false),
        ("a target a byte longer", head(&format!("{longest}a"), ""), WIDE_LIMIT, true),
        ("a target that is no URI", head("/a<b", ""), WIDE_LIMIT, true),
        ("a head as long as the limit", ordinary.clone(), ordinary.len(), false),
        ("a head a byte longer than the limit", ordinary.clone(), ordinary.len() - 1, true),
        ("100 lines", head("/seen", &"x: 1\r\n".repeat(98)), WIDE_LIMIT, false),
        ("101 lines", head("/seen", &"x: 1\r\n".repeat(99)), WIDE_LIMIT, true),
        ("101 lines, the head not yet whole", format!("POST /seen HTTP/1.1\r\n{}", "x: 1\r\n".repeat(101)), WIDE_LIMIT, true),
        ("a head not yet whole, a byte short of the limit", unfinished.clone(), unfinished.len() + 1, false),
        ("a head not yet whole, as long as the limit", unfinished.clone(), unfinished.len(), true),
        ("a head not yet whole, past the limit", unfinished.clone(), unfinished.len() - 1, true),
        ("a method that fills the limit", "A".repeat(32), 32, true),
        ("empty lines that fill the limit", "\r\n".repeat(4), 8, true),
        ("empty lines and a head not yet whole that reach the limit", "\r\n\r\nGET / HT".to_owned(), 12, true),
        ("framing the parser refuses", head("/seen", "transfer-encoding: gzip\r\n"), WIDE_LIMIT, true),
        ("a malformed line", head("/seen", "bad line\r\n"), WIDE_LIMIT, true),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(_, head, limit, refused)| refused_as_a_head(head.as_bytes(), *limit) != *refused)
        .map(|(name, ..)| name)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    // Each byte in a method, a name and a value of a whole head the common parser takes, the
    // `http` types the request parser builds of what it found take too.
    let mut refused = Vec::new();
    let heads = |byte: u8| {
        [
            [b"P".as_slice(), &[byte], b"ST / HTTP/1.1\r\nx: 1\r\n\r\n"].concat(),
            [b"POST / HTTP/1.1\r\nx".as_slice(), &[byte], b"y: 1\r\n\r\n"].concat(),
            [b"POST / HTTP/1.1\r\nx: a".as_slice(), &[byte], b"b\r\n\r\n"].concat(),
        ]
    };
    for byte in 0..=u8::MAX {
        for head in heads(byte) {
            let mut fields = [httparse::EMPTY_HEADER; 100];
            let mut request = httparse::Request::new(&mut fields);
            if !matches!(request.parse(&head), Ok(httparse::Status::Complete(_))) {
                continue;
            }
            if request.method.is_some_and(|method| ::http::Method::from_bytes(method.as_bytes()).is_err()) {
                refused.push(("method", byte));
            }
            for field in request.headers.iter() {
                if ::http::HeaderName::from_bytes(field.name.as_bytes()).is_err() {
                    refused.push(("name", byte));
                }
                if ::http::HeaderValue::from_bytes(field.value).is_err() {
                    refused.push(("value", byte));
                }
            }
        }
    }
    assert!(refused.is_empty(), "taken by the common parser, refused by the request parser: {refused:?}");
}

/// The tenth class walks the requests Corten's answered by their framing as the request parser
/// takes it ([`framed`]), and a chunked body among them must be whole in the grammar of RFC 9112
/// section 7.1 and end where the walk ends: one Corten's connection reads too, not only one
/// hyper's lenient reader takes, which hyper's walked past unread behind its close (security
/// review 5, third round; both reviews' should-fix 1, fourth round). `POST /unread` with such a
/// body, or with framing that parser refuses, and a `GET /` behind it, hyper's closing behind the
/// first answer and an outcome answering on behind it as hyper's answers the `GET /` alone, is not
/// listed by [`judged`], each shape checked and named on its own; behind the same body in the
/// grammar it is: the control.
#[tokio::test(start_paused = true)]
async fn an_answer_more_behind_a_body_outside_the_grammar_is_not_listed() {
    let hyper_server = serve(false, limit(1));
    let chunked = "transfer-encoding: chunked\r\n";
    assert_eq!(answered_on_behind(&hyper_server, 1, chunked, "3\r\nabc\r\n0\r\n\r\n").await, Verdict::Listed(ANSWERED_ON));
    let cases = [
        ("a space before the size line's end", chunked, "3 \r\nabc\r\n0\r\n\r\n"),
        ("a bare LF among the trailers", chunked, "3\r\nabc\r\n0\r\nx: 1\n\r\n"),
        ("a bare LF ending a size line", chunked, "3\nabc\r\n0\r\n\r\n"),
        ("a byte no extension has behind the size", chunked, "3 x\r\nabc\r\n0\r\n\r\n"),
        ("a trailer that is no field line, no colon", chunked, "0\r\nab\r\n\r\n"),
        ("a bare LF ending the last size line", chunked, "5\r\nhello\r\n0\n\r\n"),
        ("a second number behind the size", chunked, "5 5\r\nhello\r\n0\r\n\r\n"),
        ("a size written 0x", chunked, "0x5\r\nhello\r\n0\r\n\r\n"),
        ("a CR inside an extension", chunked, "5;a\rb\r\nhello\r\n0\r\n\r\n"),
        ("a trailer name with no colon", chunked, "5\r\nhello\r\n0\r\nx-t\r\n\r\n"),
        ("a length and chunks", "content-length: 3\r\ntransfer-encoding: chunked\r\n", "3\r\nabc\r\n0\r\n\r\n"),
    ];
    let mut listed = Vec::new();
    for (name, fields, body) in cases {
        if matches!(answered_on_behind(&hyper_server, 1, fields, body).await, Verdict::Listed(_)) {
            listed.push(name);
        }
    }
    assert!(listed.is_empty(), "listed: {listed:?}");
    // The close hyper's adds behind its answer to a length and chunks already keeps that request
    // from being the one it closed behind, so framing is shown held by the walk on a request behind
    // hyper's close: `POST /read` asking to close, with a length and chunks, which hyper's reads by
    // its chunks, answered on as hyper's answers it alone, is not listed; framed by its chunks alone
    // it is: the control.
    let alone = |text: &str| Stream { index: 1, writes: vec![text.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let unread = "POST /unread HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n";
    let first = exchange(&hyper_server, &alone(unread)).await.before.0;
    let behind = async |fields: &str| {
        let read = format!(
            "POST /read HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n{fields}transfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n"
        );
        let second = exchange(&hyper_server, &alone(&read)).await;
        assert!(second.closed && answers(&second.before.0).len() == 1, "{fields:?}: {second:?}");
        let own = Outcome { before: Sent([without_its_close(&first), second.before.0].concat()), ..second };
        verdict_of(&alone(&format!("{unread}{read}")), &closed_with(&first), &own, None).await
    };
    assert_eq!(behind("").await, Verdict::Listed(ANSWERED_ON), "chunks alone");
    let verdict = behind("content-length: 3\r\n").await;
    assert!(!matches!(verdict, Verdict::Listed(_)), "a length and chunks behind hyper's close: {verdict:?}");
}

/// The tenth class's walk holds a chunked body to the limits Corten's connection holds one to
/// (`crate::h1::body`), and so ends one it refuses as not in the grammar (code should-fix 1 and
/// security low 1, sixth round): more than 100 trailers; trailers as long as the stream's limit on
/// a head, with the empty line behind them; 16 KiB of extensions in a body, the zeros before a
/// size's first other digit and the spaces and tabs before a `;` counted with them. `POST /unread`
/// with such a body and a `GET /` behind it, hyper's closing behind the first answer and an outcome
/// answering on behind it as hyper's answers the `GET /` alone, is not listed by [`judged`]: the
/// code review's stream, a long line moved from the next request in among the trailers under the
/// lower limit; a body that stops before its empty line taking the next request's headers as
/// trailers, passing the line count under either limit or only the byte limit at 700; a body's
/// bytes with no line end joining the next trailer into one line past the lower limit; and a body
/// that reaches each limit. A body immediately below each limit is listed in the tenth class.
/// Corten's connection, given the body to read and the `GET /` behind it, sends the exact answer
/// to `GET /` behind each control and sends no second answer in the other cases.
#[tokio::test(start_paused = true)]
async fn an_answer_more_behind_a_body_past_the_connections_limits_is_not_listed() {
    assert_eq!(CHUNKED[27], "5\r\nhello\r\n0\r\n", "a body that stops before its empty line");
    let chunked = "transfer-encoding: chunked\r\n";
    let most = crate::h1::body::EXTENSIONS as usize;
    let trailed = |lines: &str| format!("{}{lines}\r\n", CHUNKED[27]);
    // Trailers `bytes` long with the empty line: `x-t: `, a value, and two CRLFs.
    let long = |bytes: usize| trailed(&format!("x-t: {}\r\n", "v".repeat(bytes - 9)));
    let lined = |lines: usize| trailed(&"x-t: 1\r\n".repeat(lines));
    let numbered =
        |count| trailed(&format!("host: localhost\r\n{}", (0..count).map(|at| format!("x-{at}: 1\r\n")).collect::<String>()));
    let joined = trailed(&format!("x-t0: 1\r\n{}x-t1: 2\r\n", payload(900)));
    let moved = trailed(&format!("x-long: {}\r\n", "v".repeat(1_000)));
    // Extensions of `bytes` bytes as the connection counts them: behind a `;`, the first `;` not
    // counted; spaces before the `;`; zeros before a size; zeros of the last size but its own;
    // and over two lines.
    let extended = |bytes: usize| format!("1;{}\r\na\r\n0\r\n\r\n", "e".repeat(bytes));
    let blanks = |bytes: usize| format!("1{};e\r\na\r\n0\r\n\r\n", " ".repeat(bytes - 1));
    let zeros = |bytes: usize| format!("{}1\r\na\r\n0\r\n\r\n", "0".repeat(bytes));
    let last = |bytes: usize| format!("1\r\na\r\n{}\r\n\r\n", "0".repeat(bytes + 1));
    let spread = |bytes: usize| format!("1;{}\r\na\r\n0;{}\r\n\r\n", "e".repeat(8_000), "e".repeat(bytes - 8_000));
    let cases = [
        ("the code review's long line moved among the trailers", 1, moved, false),
        ("110 lines read as trailers under the higher limit", 0, numbered(109), false),
        ("110 lines read as trailers under the lower limit", 1, numbered(109), false),
        ("91 lines read as trailers under the higher limit", 0, numbered(90), true),
        ("91 lines read as trailers pass only the lower byte limit", 1, numbered(90), false),
        ("the security review's bytes with no line end joining a trailer", 1, joined, false),
        ("101 trailers", 0, lined(101), false),
        ("100 trailers", 0, lined(100), true),
        ("trailers as long as the lower limit", 1, long(limit(1)), false),
        ("trailers a byte short of the lower limit", 1, long(limit(1) - 1), true),
        ("trailers as long as the higher limit", 0, long(limit(0)), false),
        ("trailers a byte short of the higher limit", 0, long(limit(0) - 1), true),
        ("16 KiB of extensions", 1, extended(most), false),
        ("a byte less of extensions", 1, extended(most - 1), true),
        ("16 KiB of spaces and an extension", 1, blanks(most), false),
        ("a byte less of spaces", 1, blanks(most - 1), true),
        ("16 KiB of zeros before a size", 1, zeros(most), false),
        ("a zero less before a size", 1, zeros(most - 1), true),
        ("16 KiB of zeros before the last size", 1, last(most), false),
        ("a zero less before the last size", 1, last(most - 1), true),
        ("16 KiB of extensions over two lines", 1, spread(most), false),
        ("a byte less over two lines", 1, spread(most - 1), true),
    ];
    let hyper_servers = [serve(false, limit(0)), serve(false, limit(1))];
    let own_servers = [serve(true, limit(0)), serve(true, limit(1))];
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let alone = Stream { index: 0, writes: vec![get.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let reply = exchange(&hyper_servers[0], &alone).await.before.0;
    assert_eq!(answers(&reply), [Answer { status: 200, apps: true }]);
    assert!(reply.ends_with(b"\r\n\r\nhi"));
    for (name, index, body, listed) in cases {
        let verdict = answered_on_behind(&hyper_servers[index], index, chunked, &body).await;
        let read = format!("POST /read HTTP/1.1\r\nhost: localhost\r\n{chunked}\r\n{body}{get}");
        let stream = Stream { index, writes: vec![read.into_bytes()], closes: false, pipe: WIDE };
        let own = exchange(&own_servers[index], &stream).await;
        let first = before_answer(&own.before.0, 1).unwrap();
        let second = &own.before.0[first.len()..];
        if listed {
            assert_eq!(verdict, Verdict::Listed(ANSWERED_ON), "{name}");
            assert_eq!(second, reply, "{name}: the complete GET / reply");
        } else {
            assert!(matches!(verdict, Verdict::Unlisted(_) | Verdict::Laxer(_)), "{name}: {verdict:?}");
            assert!(second.is_empty() && own.closed, "{name}: {own:?}");
        }
    }
}

/// The tenth class checks the last body's limits even when the app did not read it. The
/// connection gave the same app answer as hyper in isolation and then closed, but the gate
/// still fails closed when it cannot walk the body. See `docs/design.md#choice-own-http1`.
#[tokio::test(start_paused = true)]
async fn a_last_unread_body_past_a_limit_fails_the_tenth_class_closed() {
    let base = stream(4_242, 24_673, &bases());
    const TRAILER: &str = "x-t: 1\r\n";
    // Count the terminating empty line too. The positive stays strictly below the byte
    // limit; 100 of these fields pass the line-count check but exceed the byte limit.
    let within = (limit(base.index) - 1 - 2) / TRAILER.len();
    assert!(within < 100);
    let unread = |trailers: usize| {
        let lines = TRAILER.repeat(trailers);
        format!("POST /unread HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n{lines}\r\n")
    };
    let (hyper, own, wide) = (serve(false, limit(base.index)), serve(true, limit(base.index)), serve(false, WIDE));
    let alone = Stream { index: base.index, writes: vec![unread(101).into_bytes()], closes: false, pipe: WIDE };
    let theirs_alone = exchange(&hyper, &alone).await;
    assert!(theirs_alone.closed && answers(&theirs_alone.before.0) == [Answer { status: 200, apps: true }], "{theirs_alone:?}");
    let mut verdicts = Vec::new();
    for trailers in [within, 100, 101] {
        let mut stream = base.clone();
        stream.writes.last_mut().unwrap().extend_from_slice(unread(trailers).as_bytes());
        let (theirs, ours) = (observed_exchange(&hyper, &stream).await, observed_exchange(&own, &stream).await);
        if trailers == 101 {
            let (_, last) = final_head(&ours.outcome.before.0).unwrap();
            assert!(ours.outcome.closed && ours.outcome.after.0.is_empty(), "{:?}", ours.outcome);
            assert_eq!(last, without_its_close(&theirs_alone.before.0), "Corten's answer is hyper's to the request alone");
        }
        verdicts.push(judged(&stream, (&hyper, &wide, None), &theirs, &ours, None).await.verdict);
    }
    let refused = Verdict::Laxer("own answers more requests than hyper");
    assert_eq!(verdicts, [Verdict::Listed(ANSWERED_ON), refused, refused]);
}

/// The strict walk ([`chunked_in_the_grammar`]) ends a chunked body where Corten's connection's
/// reader (`crate::h1::body`) ends it, and refuses one where it refuses it, at and immediately
/// below each limit (code should-fix 1, sixth round): the trailers'
/// bytes with the empty line behind them against the limit it is given, an empty line alone not
/// counted; 100 trailers and 101; 16 KiB of extensions in a body and a byte less, behind a `;`,
/// spaces before one, zeros before a size, zeros of the last size and over two lines.
#[test]
fn the_strict_walk_holds_a_body_to_the_connections_limits_as_its_reader_does() {
    use crate::h1::body::{Decoder, Step, EXTENSIONS};
    let most = EXTENSIONS as usize;
    // Where the reader ends `body`, given all of it: `None` where it refuses it.
    let read = |body: &[u8], limit: usize| {
        let (mut decoder, mut inbox) = (Decoder::chunked(limit), crate::h1::Inbox::holding(body));
        loop {
            match decoder.step(&mut inbox) {
                Step::Piece(_) => {}
                Step::End(_) => return Some(body.len() - inbox.len()),
                Step::More | Step::Wrong => return None,
            }
        }
    };
    // Each body, how long its trailers are with the empty line behind them, and whether it is
    // whole under a limit that its trailers do not reach.
    let lined = |lines: usize| (format!("0\r\n{}\r\n", "x-t: 1\r\n".repeat(lines)), 8 * lines + 2, lines <= 100);
    let spread = |bytes: usize| format!("1;{}\r\na\r\n0;{}\r\nx-t: 1\r\n\r\n", "e".repeat(8_000), "e".repeat(bytes - 8_000));
    let bodies = [
        ("0\r\n\r\n".to_owned(), 2, true),
        ("5\r\nhello\r\n0\r\nx-t: 1\r\n\r\n".to_owned(), 10, true),
        lined(100),
        lined(101),
        (format!("1;{}\r\na\r\n0\r\n\r\n", "e".repeat(most - 1)), 2, true),
        (format!("1;{}\r\na\r\n0\r\n\r\n", "e".repeat(most)), 2, false),
        (format!("1{};e\r\na\r\n0\r\n\r\n", " ".repeat(most - 2)), 2, true),
        (format!("1{};e\r\na\r\n0\r\n\r\n", " ".repeat(most - 1)), 2, false),
        (format!("{}1\r\na\r\n0\r\n\r\n", "0".repeat(most - 1)), 2, true),
        (format!("{}1\r\na\r\n0\r\n\r\n", "0".repeat(most)), 2, false),
        (format!("1\r\na\r\n{}\r\n\r\n", "0".repeat(most)), 2, true),
        (format!("1\r\na\r\n{}\r\n\r\n", "0".repeat(most + 1)), 2, false),
        (spread(most - 1), 10, true),
        (spread(most), 10, false),
    ];
    let mut unlike = Vec::new();
    for (body, trailers, whole) in &bodies {
        let sent = format!("{body}GET / HTTP/1.1\r\n\r\n");
        let wide = read(sent.as_bytes(), 1 << 20);
        assert_eq!(wide.is_some(), *whole, "{:?}", &body[..body.len().min(40)]);
        if *trailers > 2 && *whole {
            assert!(read(sent.as_bytes(), *trailers).is_none() && read(sent.as_bytes(), trailers + 1).is_some());
        }
        for limit in [1, 2, 3, trailers - 1, *trailers, trailers + 1, 1 << 20] {
            let walked = chunked_in_the_grammar(sent.as_bytes(), limit);
            if walked != read(sent.as_bytes(), limit) {
                unlike.push((&body[..body.len().min(40)], limit, walked));
            }
        }
    }
    assert!(unlike.is_empty(), "walked otherwise than the connection's reader reads it: {unlike:?}");
}

/// The verdict [`judged`] gives stream `index` of `POST /unread` with `fields` and `body` and a
/// `GET /` behind it, where hyper's connection (`hyper_server`, under that stream's limit on a
/// head) answered the first and closed, and an outcome answers the `GET /` behind it as hyper's
/// answers it alone: the first answer without the close hyper's adds behind a body the app left
/// unread.
async fn answered_on_behind(
    hyper_server: &tokio::sync::mpsc::UnboundedSender<DuplexStream>,
    index: usize,
    fields: &str,
    body: &str,
) -> Verdict {
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let alone = |text: String| Stream { index, writes: vec![text.into_bytes()], closes: false, pipe: WIDE };
    let replay = exchange(hyper_server, &alone(get.to_owned())).await;
    let first = format!("POST /unread HTTP/1.1\r\nhost: localhost\r\n{fields}\r\n{body}");
    let answer = exchange(hyper_server, &alone(first.clone())).await.before.0;
    assert_eq!(answers(&answer).len(), 1, "{fields:?} {body:?}");
    let own = Outcome {
        before: Sent([without_its_close(&answer), replay.before.0.clone()].concat()),
        closed: false,
        after: replay.after.clone(),
        closed_after: replay.closed_after,
    };
    verdict_of(&alone(format!("{first}{get}")), &closed_with(&answer), &own, None).await
}

/// `answer` without the `connection: close` line hyper's adds behind a body the app left unread.
fn without_its_close(answer: &[u8]) -> Vec<u8> {
    const CLOSES: &[u8] = b"\r\nconnection: close";
    match find(answer, b"\r\nconnection: close\r\n") {
        Some(at) => [&answer[..at], &answer[at + CLOSES.len()..]].concat(),
        None => answer.to_vec(),
    }
}

/// The half-close class behind a stricter refusal holds the replay to Corten's outcome as the
/// stricter class holds hyper's, with that class's own evidence: for the eighth, the replay's 400
/// to a head shown malformed in the bytes the replay accepted (code review 7).
#[tokio::test(start_paused = true)]
async fn a_long_method_behind_a_half_close_takes_the_replays_400_to_a_malformed_head() {
    let index = 1;
    let head = format!("{}\x01 / HTTP/1.1\r\nhost: localhost\r\n\r\n", "A".repeat(limit(index)));
    let stream = Stream { index, writes: vec![head.into_bytes()], closes: true, pipe: WIDE };
    let (hyper, own, wide_hyper) = (serve(false, limit(index)), serve(true, limit(index)), serve(false, 1 << 20));
    let ours = observed_exchange(&own, &stream).await;
    let refused = class_by_bytes(&stream.bytes(), &ours.outcome, limit(index));
    assert_eq!(refused.map(|(class, ..)| class), Some(LONG_METHOD), "{:?}", ours.outcome);
    let silent =
        Exchange { outcome: closed_with(b""), submitted: stream.bytes(), sent_fin: false, probe: 0, wire: Wire::default() };
    let verdict = judged(&stream, (&hyper, &wide_hyper, None), &silent, &ours, Some(LONG_METHOD)).await.verdict;
    assert_eq!(verdict, Verdict::Listed(HALF_CLOSE));
}

/// A chunked body refused at a size line the gate's last request finished: Corten's connection
/// closes behind the head it had sent, hyper's reads on, and neither writes a byte behind that
/// request. Of the sixth class, its close taken where the answer ended, whether or not either
/// connection answered the last request. Not where the stream's own bytes finished the line, nor
/// where Corten's wrote more behind the last request, nor where it kept the connection (code
/// review 7, security review 2).
#[tokio::test(start_paused = true)]
async fn a_size_line_the_last_request_finished_is_listed_only_closed_behind_what_own_had_sent() {
    let post = |line: &str| Stream {
        index: 1,
        writes: vec![format!("POST /echo HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n{line}").into_bytes()],
        closes: false,
        pipe: WIDE,
    };
    let outcome = |before: &str, after: &str, closed_after: bool| Outcome {
        before: before.into(),
        closed: false,
        after: after.into(),
        closed_after,
    };
    let sent = post("5;");
    let own = exchange(&serve(true, limit(sent.index)), &sent).await;
    let begun = std::str::from_utf8(&own.before.0).unwrap();
    assert!(begun.ends_with("\r\n\r\n") && own.closed_after, "{own:?}");
    let reading = outcome(begun, "", false);
    let closes = outcome(begun, "", true);
    assert_eq!(verdict_of(&post("5;"), &reading, &closes, Some(CHUNK_LINE)).await, Verdict::Listed(CHUNK_LINE));
    let cases = [
        ("the stream's own bytes finish the line", post("5;a b\r\n"), reading.clone(), closes.clone()),
        (
            "own wrote more behind the last request",
            post("5;"),
            outcome("", "", false),
            outcome("", "HTTP/1.1 100 Continue\r\n\r\n", true),
        ),
        ("own kept the connection", post("5;"), closes.clone(), reading.clone()),
    ];
    for (name, stream, hyper, own) in cases {
        let verdict = verdict_of(&stream, &hyper, &own, Some(CHUNK_LINE)).await;
        assert!(!matches!(verdict, Verdict::Listed(_)), "{name}: {verdict:?}");
    }
}

/// A body refused at a size line the gate's last request finished, where hyper's closed before
/// that request with the same bytes (`/first`, which leaves the body unread; Corten's is given to
/// close only behind the line that request finished): with Corten's close taken where its answer
/// ended the two are the same, and the stream is of the sixth class, listed (and so traced), not
/// counted alike; where the refused answer is one the class does not take, it fails (security
/// re-review 6).
#[tokio::test(start_paused = true)]
async fn a_size_line_the_last_request_finished_behind_hypers_close_is_listed_or_fails() {
    let post = "POST /first HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n5;";
    let stream = Stream { index: 1, writes: vec![post.as_bytes().to_vec()], closes: false, pipe: WIDE };
    let hyper = exchange(&serve(false, limit(1)), &stream).await;
    assert!(hyper.closed && hyper.after.0.is_empty() && answers(&hyper.before.0).len() == 1, "{hyper:?}");
    let open =
        |before: &[u8]| Outcome { before: Sent(before.to_vec()), closed: false, after: Sent::default(), closed_after: true };
    let misframed = b"HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\ncontent-length: 2\r\ndate: -\r\n\r\nhello";
    // An answer whole before the refused line came, which says nothing of a close: Corten's
    // connection wrote it before the gate's last request finished that line, and so before it
    // knew it would close (RFC 9112 section 9.6 asks for the close option of a server that knows),
    // so its answer is not held to carry one (security review 6, third round).
    let actual = std::str::from_utf8(&hyper.before.0).unwrap();
    let unsaid = actual.replace("\r\nconnection: close\r\n", "\r\n");
    assert!(unsaid.ends_with("\r\n\r\nfirst"), "{unsaid:?}");
    let unsaid = unsaid.as_bytes();
    let verdicts = [
        verdict_of(&stream, &hyper, &open(&hyper.before.0), Some(CHUNK_LINE)).await,
        verdict_of(&stream, &closed_with(misframed), &open(misframed), Some(CHUNK_LINE)).await,
        verdict_of(&stream, &closed_with(unsaid), &open(unsaid), Some(CHUNK_LINE)).await,
    ];
    assert!(
        matches!(verdicts, [Verdict::Listed(CHUNK_LINE), Verdict::Unlisted(_), Verdict::Listed(CHUNK_LINE)]),
        "the same bytes, a misframed answer, and an answer with no close option: {verdicts:?}"
    );
}

/// One answer more of the app's, to the body Corten's refused by the second class's rule or the
/// sixth's, is judged as the refusal only while hyper's connection is open and reading that body,
/// in both snapshots, and Corten's closed behind it: not two answers more, not an answer more to
/// another request, not where hyper's refused that request with its own answer and stays open
/// (security re-review 4), and a laxer stream that is not of the class stays laxer (security
/// review 2 and 5).
#[test]
fn one_answer_more_to_the_refused_body_is_listed_only_while_hyper_reads_it() {
    let app =
        |status: u16, body: &str| format!("HTTP/1.1 {status} X\r\nx-content-type-options: nosniff\r\ndate: -\r\n\r\n{body}");
    let (one, failed) = (app(200, "hi"), app(200, "failed"));
    let more = one.clone() + &failed;
    let outcome = |before: &str, closed: bool, closed_after: bool| Outcome {
        before: before.into(),
        closed,
        after: Sent::default(),
        closed_after,
    };
    let reading = outcome(&one, false, false);
    // hyper's connection refused that request itself and stays open: it is not reading the body.
    let refusing = outcome(
        &(one.clone() + "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n"),
        false,
        false,
    );
    for class in [BARE_LF, CHUNK_LINE] {
        let refused = Some((class, 1, Asked::Other, Some(1)));
        assert_eq!(judge(&reading, &outcome(&more, true, true), false, refused), Verdict::Listed(class));
        for (name, hyper, own, refused) in [
            ("hyper's own refusal of that request", refusing.clone(), outcome(&more, true, true), refused),
            ("hyper's closed before the last request", outcome(&one, true, true), outcome(&more, true, true), refused),
            ("hyper's closed, in the first snapshot alone", outcome(&one, true, false), outcome(&more, true, true), refused),
            ("hyper's closed behind the last request", outcome(&one, false, true), outcome(&more, true, true), refused),
            ("two answers more", reading.clone(), outcome(&(more.clone() + &failed), true, true), refused),
            ("own kept the connection", reading.clone(), outcome(&more, false, false), refused),
            (
                "an answer more to another request",
                reading.clone(),
                outcome(&more, true, true),
                Some((class, 0, Asked::Other, Some(1))),
            ),
        ] {
            let verdict = judge(&hyper, &own, false, refused);
            assert!(matches!(verdict, Verdict::Laxer(_)), "{name}: {verdict:?}");
        }
        let other = outcome(&(app(200, "ho") + &failed), true, true);
        let verdict = judge(&reading, &other, false, refused);
        assert!(matches!(verdict, Verdict::Laxer(_)), "another answer before the refused one: {verdict:?}");
    }
    for class in [BOTH_FRAMINGS, EMPTY_LINES, LONG_METHOD, EXTRA_CODING] {
        let verdict = judge(&reading, &outcome(&more, true, true), false, Some((class, 1, Asked::Other, Some(1))));
        assert!(matches!(verdict, Verdict::Laxer(_)), "{class}: {verdict:?}");
    }
}

/// A malformed head both refuse alike, hyper's only once the gate's last request came (seed
/// 7705505011): listed only where Corten's closed behind it and it is the connection's own empty
/// 400.
#[tokio::test(start_paused = true)]
async fn a_refusal_hyper_sends_behind_the_last_request_is_listed_only_where_both_are_alike() {
    let (stream, _, _, hyper, own) = exchanged(7_705_505_011, 14_264).await;
    assert!(!hyper.closed && own.closed && hyper.wire() == own.wire(), "hyper {hyper:?}\nown {own:?}");
    assert!(refused_late(&stream, &hyper, &own));
    let open = Outcome { before: own.before.clone(), closed: false, after: own.after.clone(), closed_after: true };
    assert!(!refused_late(&stream, &hyper, &open));
    let long = |outcome: &Outcome| {
        let wire = String::from_utf8_lossy(&outcome.wire()).replace("400 Bad Request", "431 Request Header Fields Too Large");
        wire.into_bytes()
    };
    let at = hyper.before.0.len();
    let other_hyper =
        Outcome { before: hyper.before.clone(), closed: false, after: Sent(long(&hyper)[at..].to_vec()), closed_after: true };
    let other_own = Outcome { before: Sent(long(&own)), closed: true, after: Sent::default(), closed_after: true };
    assert!(!refused_late(&stream, &other_hyper, &other_own), "a 431 is not of the grammar");
}

/// The stream `index` of `seed`, the bytes sent with the gate's last request, hyper's connection
/// under its limit, and the outcome on each connection.
async fn exchanged(
    seed: u64,
    index: usize,
) -> (Stream, Vec<u8>, tokio::sync::mpsc::UnboundedSender<DuplexStream>, Outcome, Outcome) {
    let stream = stream(seed, index, &bases());
    let hyper_server = serve(false, limit(index));
    let hyper = exchange(&hyper_server, &stream).await;
    let own = exchange(&serve(true, limit(index)), &stream).await;
    let mut sent = stream.bytes();
    sent.extend_from_slice(last_request(index).as_bytes());
    (stream, sent, hyper_server, hyper, own)
}

/// As on the switches branch before the merge, the head-limit and switch classes together
/// occur in fewer than one stream in 200, and each stricter class in fewer than one in 2,000, as
/// do the requests answered on behind hyper's close. Bound closing HTTP/1.0 token differences
/// across the generated population: the fixed corpus exhaustively cuts some such requests.
fn bounded(found: &Found) {
    assert_eq!((found.connects, found.half_close_connects), (0, 0), "neither connection opens unadmitted CONNECTs");
    let limits_and_switches = found.listed
        - found.bare_lfs
        - found.both_framings
        - found.chunk_lines
        - found.empty_lines
        - found.long_methods
        - found.extra_codings
        - found.repeated_chunked
        - found.repeated_field
        - found.empty_codings
        - found.half_closes
        - found.answered_on
        - found.closing_http10;
    let classes = [
        ("head at the limit, cut refusal or CONNECT refusal", limits_and_switches, 200),
        (BARE_LF, found.bare_lfs, 2_000),
        (BOTH_FRAMINGS, found.both_framings, 2_000),
        (CHUNK_LINE, found.chunk_lines, 2_000),
        (EMPTY_LINES, found.empty_lines, 2_000),
        (LONG_METHOD, found.long_methods, 2_000),
        (EXTRA_CODING, found.extra_codings, 2_000),
        (REPEATED_CHUNKED, found.repeated_chunked, 2_000),
        (REPEATED_FIELD, found.repeated_field, 2_000),
        (EMPTY_CODING, found.empty_codings, 2_000),
        (HALF_CLOSE, found.half_closes, 200),
        (ANSWERED_ON, found.answered_on, 2_000),
    ];
    for (class, listed, one_in) in classes {
        assert!(listed * one_in < found.streams, "{listed} of {} streams differ by {class:?}", found.streams);
    }
    if found.generated != 0 {
        assert!(
            found.generated_closing_http10 * 200 < found.generated,
            "{} of {} generated streams differ by {CLOSING_HTTP10:?}",
            found.generated_closing_http10,
            found.generated
        );
    }
}

#[test]
fn a_cut_date_keeps_its_terminator_in_the_refusal_comparison() {
    let offer = b"GET / HTTP/1.1\r\nhost: localhost\r\nupgrade: echo\r\n\r\n";
    let prior = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    let refusal = |status| format!("HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: 0\r\ndate: ");
    let bad = refusal("400 Bad Request");
    let long = refusal("431 Request Header Fields Too Large");
    let outcome = |head: &str, date: &str| Outcome {
        before: format!("{prior}{head}{date}").as_str().into(),
        closed: true,
        after: Sent::default(),
        closed_after: true,
    };
    let replay = outcome(&bad, "-\r\n\r\n");
    for (own, class) in [(&replay, UNUSED_UPGRADE), (&outcome(&long, "-\r\n\r\n"), LIMIT_OR_GRAMMAR)] {
        let listed = |date| {
            let cut = outcome(&bad, date);
            switch_difference(offer, &cut, own).and_then(|candidate| candidate.listed(&cut, Some(&replay), own, true))
        };
        assert_eq!(listed("Sun, 06 Nov 1994 08:"), Some(class));
        assert_eq!(listed("Sun, 06 Nov 1994 08:49:37 GMT\r"), Some(class));
        assert_eq!(listed("Sun, 06 Nov 1994 08:49:37 GMT\rX"), None, "{class}");
        assert_eq!(listed("Sun, 06 Nov 1994 08:49:37 GMX"), None, "{class}");
    }
    // The replay check also keeps the CR and the bytes behind it, independently of candidacy.
    let cut = outcome(&bad, "Sun, 06 Nov 1994 08:49:37 GMT\rX");
    let own = outcome(&long, "-\r\n\r\n");
    assert_eq!(SwitchDifference::LimitRefusalCut.listed(&cut, Some(&replay), &own, true), None);
}

fn fully_submitted<'a>(outcome: &'a Outcome, sent: &'a [u8]) -> (&'a Outcome, &'a [u8], impl FnOnce() -> Option<usize> + 'a) {
    (outcome, sent, || Some(sent.len()))
}

async fn long_refusals(replayed: bool) {
    let offer = b"GET / HTTP/1.1\r\nhost: localhost\r\nupgrade: echo\r\n\r\n";
    let prior = if replayed { "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi" } else { "" };
    let limit = 700;
    let tail = "\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let outcome = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let hyper = outcome(&format!("{prior}HTTP/1.1 431 Request Header Fields Too Large{tail}"));
    let own = outcome(&format!("{prior}HTTP/1.1 400 Bad Request{tail}"));
    let wide_hyper = serve(false, 32 * 1024);
    for (field, malformed) in [("x-ok: yes", false), ("bad name: no", true), ("content-length: nope", true)] {
        let long_head = format!("GET / HTTP/1.1\r\nhost: localhost\r\nx-long: {}\r\n{field}\r\n\r\n", "a".repeat(limit));
        let sent = [if replayed { offer.as_slice() } else { b"" }, long_head.as_bytes()].concat();
        assert!(refused_head_reaches(&sent, &hyper, limit).is_some());
        let evidence = limit_and_grammar(fully_submitted(&hyper, &sent), fully_submitted(&own, &sent), limit, &wide_hyper).await;
        assert_eq!(evidence, malformed, "{field}");
        if replayed {
            let cut = outcome(&format!("{prior}HTTP/1.1 431 Request Header"));
            let candidate = switch_difference(&sent, &cut, &own).expect("the cut would need a replay");
            assert_eq!(candidate.listed(&cut, Some(&hyper), &own, evidence), malformed.then_some(LIMIT_OR_GRAMMAR));
        } else {
            let verdict = judge(&hyper, &own, evidence, None);
            if malformed {
                assert_eq!(verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
            } else {
                assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_unsent_header_cannot_justify_a_400() {
    const LIMIT: usize = 700;
    const START: &str = "GET / HTTP/1.1\r\nhost: localhost\r\nx-long: ";
    let first = format!("{START}{}\r\n", "a".repeat(LIMIT - START.len() - 2)).into_bytes();
    let stream = Stream { index: 0, writes: vec![first.clone(), b"bad name: no\r\n\r\n".to_vec()], closes: false, pipe: WIDE };
    let planned = stream.bytes();
    let refuse = |read, status| {
        let (send, mut accept) = tokio::sync::mpsc::unbounded_channel::<ObservedIo>();
        tokio::spawn(async move {
            let mut conn = accept.recv().await.unwrap();
            conn.read_exact(&mut vec![0; read]).await.unwrap();
            conn.write_all(format!("HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: 0\r\n\r\n").as_bytes())
                .await
                .unwrap();
        });
        send
    };
    let hyper = observed_exchange(&refuse(LIMIT, "431 Request Header Fields Too Large"), &stream).await;
    let own = observed_exchange(&refuse(LIMIT, "400 Bad Request"), &stream).await;
    assert_eq!(hyper.submitted, first);
    assert_eq!(own.submitted, first);
    let wide_hyper = serve(false, 32 * 1024);
    // The old evidence path used all planned writes, even though both connections were closed.
    assert!(
        limit_and_grammar(fully_submitted(&hyper.outcome, &planned), fully_submitted(&own.outcome, &planned), LIMIT, &wide_hyper)
            .await
    );
    let evidence = limit_and_grammar(hyper.evidence(), own.evidence(), LIMIT, &wide_hyper).await;
    assert!(matches!(judge(&hyper.outcome, &own.outcome, evidence, None), Verdict::Unlisted(_)));

    let replay = observed_exchange(&refuse(planned.len(), "431 Request Header Fields Too Large"), &stream).await;
    assert_eq!(replay.submitted, planned);
    let evidence = limit_and_grammar(replay.evidence(), own.evidence(), LIMIT, &wide_hyper).await;
    assert!(!evidence, "the 431 replay cannot supply the 400's grammar evidence");
}

/// A server that refuses the head the last request takes past the limit, and closes before the
/// rest of that request has gone, is compared by what it sent and by its close, not by the
/// snapshot taken before the request: hyper sends 431 and closes with the request part unsent
/// over a pipe that holds 64 bytes, and Corten's connection sends the same. Each connection's
/// bytes are read with the part of that request its own pipe took, and only where it answered
/// behind it ([`Exchange::answered_input`]).
#[tokio::test(start_paused = true)]
async fn an_answer_to_a_last_request_cut_short_by_its_close_is_compared() {
    const LIMIT: usize = 700;
    const START: &str = "GET / HTTP/1.1\r\nhost: localhost\r\nx-long: ";
    let head = format!("{START}{}", "a".repeat(LIMIT - START.len() - 10)).into_bytes();
    let stream = Stream { index: 20_625, writes: vec![head.clone()], closes: false, pipe: 64 };
    let theirs = observed_exchange(&serve(false, LIMIT), &stream).await;
    let ours = observed_exchange(&serve(true, LIMIT), &stream).await;
    let last = last_request(stream.index);
    assert!(theirs.probe < last.len(), "hyper took {} of the last request's {} bytes", theirs.probe, last.len());
    for outcome in [&theirs.outcome, &ours.outcome] {
        assert!(outcome.before.0.is_empty() && !outcome.closed, "{outcome:?}");
        assert!(empty_refusal(&outcome.after.0, 431) && outcome.closed_after, "{outcome:?}");
    }
    assert_eq!(judge(&theirs.outcome, &ours.outcome, false, None), Verdict::Same);

    assert_eq!((theirs.probe, ours.probe), (64, last.len()));
    assert_eq!(theirs.answered_input(), [head.as_slice(), &last.as_bytes()[..64]].concat());
    assert_eq!(ours.answered_input(), [head.as_slice(), last.as_bytes()].concat());
    let silent = Exchange { outcome: Outcome { after: Sent::default(), ..ours.outcome }, ..ours };
    assert_eq!(silent.answered_input(), head, "a probe without a reply is left out of the request walk");
}

/// An exact tunnel and 501 are not enough if only one pipe accepted the end of the CONNECT
/// head. The probe finishes the pending header value and head in this synthetic capture.
#[tokio::test(start_paused = true)]
async fn a_tunnel_refusal_needs_the_whole_connect_on_each_connection() {
    let stream = Stream {
        index: 20_625,
        writes: vec![b"CONNECT / HTTP/1.1\r\nhost: localhost\r\nx-tail: ".to_vec()],
        closes: false,
        pipe: 64,
    };
    let probe = last_request(stream.index);
    let observed = |answer: &str, n| Exchange {
        outcome: Outcome { before: Sent::default(), closed: false, after: answer.into(), closed_after: true },
        submitted: [&stream.writes[0][..], &probe.as_bytes()[..n]].concat(),
        wire: Wire::default(),
        sent_fin: false,
        probe: n,
    };
    let tunnel = "HTTP/1.1 200 OK\r\ndate: -\r\n\r\n";
    let refusal = "HTTP/1.1 501 Not Implemented\r\ncache-control: private, no-store\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let (hyper, wide) = (serve(false, limit(stream.index)), serve(false, WIDE));
    let verdict = async |theirs, ours| {
        judged(&stream, (&hyper, &wide, None), &observed(tunnel, theirs), &observed(refusal, ours), None).await.verdict
    };
    let full = probe.len();
    assert_eq!(verdict(full, full).await, Verdict::Listed(CONNECT_REFUSED));
    for (theirs, ours) in [(64, full), (full, 64)] {
        assert_eq!(verdict(theirs, ours).await, Verdict::Unlisted("an answer's status differs"), "probes {theirs}, {ours}");
    }
}

/// Synthetic captures with identical answers but different accepted prefixes. Only Corten's
/// capture can establish whether the stricter class applies to its refusal.
#[tokio::test(start_paused = true)]
async fn a_stricter_refusal_is_read_from_the_bytes_its_own_pipe_took() {
    let stream = Stream {
        index: 20_625,
        writes: vec![
            b"POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 3\r\ntransfer-encoding: chunked\r\nx-tail: ".to_vec()
        ],
        closes: false,
        pipe: 64,
    };
    let probe = last_request(stream.index);
    let (full, part) = (probe.len(), 64);
    assert_eq!(full, 69);
    let observed = |answer: &str, n| Exchange {
        outcome: Outcome { before: Sent::default(), closed: false, after: answer.into(), closed_after: true },
        submitted: [&stream.writes[0][..], &probe.as_bytes()[..n]].concat(),
        wire: Wire::default(),
        sent_fin: false,
        probe: n,
    };
    let app = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\ncontent-length: 6\r\ndate: -\r\n\r\nread 3";
    let refusal = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let (hyper, wide) = (serve(false, limit(stream.index)), serve(false, WIDE));
    let verdict = async |theirs, ours| {
        let (theirs, ours) = (observed(app, theirs), observed(refusal, ours));
        judged(&stream, (&hyper, &wide, None), &theirs, &ours, Some(BOTH_FRAMINGS)).await.verdict
    };
    for (theirs, ours) in [(full, full), (part, full)] {
        assert_eq!(verdict(theirs, ours).await, Verdict::Listed(BOTH_FRAMINGS), "probes {theirs}, {ours}");
    }
    assert_eq!(verdict(full, part).await, Verdict::Unlisted("own refuses a request the app answers on hyper"));
}

#[tokio::test(start_paused = true)]
async fn a_merely_long_head_does_not_justify_a_400() {
    long_refusals(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_replayed_refusal_of_a_merely_long_head_does_not_justify_a_400() {
    long_refusals(true).await;
}

/// The first class needs each side's own capture to show the head reached the limit: a 431 sent
/// when its connection had accepted only the first 20 bytes of the head (the second write never
/// went) is not listed beside a 400 whose connection took the whole malformed head, whichever
/// connection sent which. With both captures at the limit, the same answers are listed.
#[tokio::test(start_paused = true)]
async fn a_431_sent_before_its_head_reached_the_limit_is_not_listed() {
    const LIMIT: usize = 700;
    let first = "GET / HTTP/1.1\r\nx: a";
    let whole = format!("{first}{}\x01\r\n\r\n", "a".repeat(800));
    let refused = |status: &str| Outcome {
        before: format!("{status}{EMPTY_REFUSAL_HEAD}").as_str().into(),
        closed: true,
        after: Sent::default(),
        closed_after: true,
    };
    let (bad, long) = (refused(BAD_REQUEST), refused(LONG_HEAD));
    let wide_hyper = serve(false, 32 * 1024);
    for hyper_is_long in [false, true] {
        let (hyper, own) = if hyper_is_long { (&long, &bad) } else { (&bad, &long) };
        let early = |outcome: &Outcome| if std::ptr::eq(outcome, &long) { first.as_bytes() } else { whole.as_bytes() };
        let evidence =
            limit_and_grammar(fully_submitted(hyper, early(hyper)), fully_submitted(own, early(own)), LIMIT, &wide_hyper).await;
        assert!(!evidence, "hyper_is_long={hyper_is_long}");
        let verdict = judge(hyper, own, evidence, None);
        assert!(matches!(verdict, Verdict::Unlisted(_)), "hyper_is_long={hyper_is_long}: {verdict:?}");
        let evidence = limit_and_grammar(
            fully_submitted(hyper, whole.as_bytes()),
            fully_submitted(own, whole.as_bytes()),
            LIMIT,
            &wide_hyper,
        )
        .await;
        assert!(evidence, "hyper_is_long={hyper_is_long}");
        assert_eq!(judge(hyper, own, evidence, None), Verdict::Listed(LIMIT_OR_GRAMMAR));
    }
}

#[tokio::test(start_paused = true)]
async fn a_split_input_replay_cannot_supply_a_cut_431s_original_first_write() {
    let index = 15_791;
    let stream = stream(SEED, index, &bases());
    let hyper = serve_io::<ObservedIo>(app(), false, limit(index));
    let own = serve_io::<ObservedIo>(app(), true, limit(index));
    let wide_hyper = serve(false, 1 << 20);
    let mut cut = observed_exchange(&hyper, &stream).await;
    let whole = observed_exchange(&own, &stream).await;
    for witnessed in [true, false] {
        if !witnessed {
            // Keep the original submitted bytes, the cut, and both independent replays.
            for (_, accepted) in &mut cut.wire.writes {
                *accepted = 0;
            }
        }
        let got = judged(&stream, (&hyper, &wide_hyper, Some(&own)), &cut, &whole, None).await;
        if witnessed {
            assert_eq!(got.verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
            assert_eq!(got.replayed_limits, 1);
        } else {
            assert!(matches!(got.verdict, Verdict::Unlisted(_)), "{:?}", got.verdict);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn later_input_cannot_justify_the_start_of_a_431() {
    const INDEX: usize = 1;
    let head_limit = limit(INDEX);
    const PRIOR: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\ndate: Sun, 06 Nov 1994 08:49:37 GMT\r\n\r\n";
    const END: &str = "connection: close\r\ncontent-length: 0\r\ndate: Sun, 06 Nov 1994 08:49:37 GMT\r\n\r\n";
    let prior = b"GET / HTTP/1.1\r\nhost: localhost\r\nupgrade: echo\r\n\r\n";
    let head = format!("GET / HTTP/1.1\r\nx-long: {}\x01\r\n\r\n", "a".repeat(800));
    let sent = [prior.as_slice(), head.as_bytes()].concat();
    let wide_hyper = serve(false, 32 * 1024);
    for at_limit in [true, false] {
        let split = prior.len() + if at_limit { head_limit } else { 40 };
        let rest = sent.len() - split;
        let stream =
            Stream { index: INDEX, writes: vec![sent[..split].to_vec(), sent[split..].to_vec()], closes: false, pipe: WIDE - 1 };
        let refuse = |long, finish, prefix: &'static [u8], separate| {
            let (send, mut accept) = tokio::sync::mpsc::unbounded_channel::<ObservedIo>();
            tokio::spawn(async move {
                let mut conn = accept.recv().await.unwrap();
                conn.read_exact(&mut vec![0; split]).await.unwrap();
                if separate {
                    conn.write_all(PRIOR).await.unwrap();
                    conn.read_exact(&mut vec![0; rest]).await.unwrap();
                    conn.write_all(prefix).await.unwrap();
                } else {
                    // One write ends the earlier answer and starts the refusal. The status
                    // code cannot be recognized until after the remaining input.
                    let parts = [IoSlice::new(PRIOR), IoSlice::new(prefix)];
                    assert_eq!(conn.write_vectored(&parts).await.unwrap(), PRIOR.len() + prefix.len());
                    conn.read_exact(&mut vec![0; rest]).await.unwrap();
                }
                if finish {
                    let status = if long { &LONG_HEAD[prefix.len()..] } else { &BAD_REQUEST[prefix.len()..] };
                    conn.write_all(format!("{status}{END}").as_bytes()).await.unwrap();
                }
            });
            send
        };
        let hyper = observed_exchange(&refuse(true, true, b"HTTP/", false), &stream).await;
        let own = observed_exchange(&refuse(false, true, b"HTTP/", false), &stream).await;
        assert_eq!(hyper.submitted, sent);
        assert_eq!(own.submitted, sent);
        assert!(hyper.outcome.closed && own.outcome.closed);
        assert_eq!(hyper.wire.accepted_at_final_head(), Some(split));
        let evidence = limit_and_grammar(hyper.evidence(), own.evidence(), head_limit, &wide_hyper).await;
        assert_eq!(evidence, at_limit);
        let verdict = judge(&hyper.outcome, &own.outcome, evidence, None);
        if at_limit {
            assert_eq!(verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
        } else {
            assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
        }
        // The end-of-exchange count alone still agrees in both cases.
        assert!(limit_and_grammar(fully_submitted(&hyper.outcome, &sent), own.evidence(), head_limit, &wide_hyper).await);
        // Replay through the real classifier. A late replay cannot excuse any refusal
        // bytes sent too early originally, and an early replay cannot excuse a silent cut.
        for prefix in [b"H".as_slice(), b""] {
            let cut = observed_exchange(&refuse(true, false, prefix, false), &stream).await;
            assert_eq!(cut.submitted, sent);
            let replay = refuse(true, true, b"HTTP/", true);
            let verdict = judged(&stream, (&replay, &wide_hyper, None), &cut, &own, None).await.verdict;
            if at_limit || prefix.is_empty() {
                assert_eq!(verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
            } else {
                assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
            }
            if !at_limit && prefix.is_empty() {
                let early_replay = refuse(true, true, b"HTTP/", false);
                let verdict = judged(&stream, (&early_replay, &wide_hyper, None), &cut, &own, None).await.verdict;
                assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
            }
        }
        if !at_limit {
            // Removing the Date value shortens the prior reply. Using that shorter offset
            // on the raw wire would incorrectly attribute the cut to the earlier write.
            let cut = observed_exchange(&refuse(true, false, b"HTTP/", true), &stream).await;
            let offset = undated(PRIOR).len();
            assert_eq!(cut.wire.accepted_at(offset), Some(split));
            assert_eq!(cut.wire.accepted_at_normalized_offset(offset), Some(sent.len()));
            let replay = refuse(true, true, b"HTTP/", true);
            let verdict = judged(&stream, (&replay, &wide_hyper, None), &cut, &own, None).await.verdict;
            assert_eq!(verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
        }
    }
}

/// Hyper's 400 to a method that fills the rest of the limit is of the eighth class only where the
/// bytes its connection accepted with the method break the grammar: a byte no request line has,
/// or a whole head the wide hyper refuses; not a method alone, unfinished, too many header fields
/// behind it, or a whole head hyper takes; and not hyper's 431, which needs no evidence, nor a 400
/// its connection kept open behind. Behind an answered request, the refused one is the request
/// read.
#[tokio::test(start_paused = true)]
async fn hyper_s_400_to_a_long_method_needs_a_malformed_head() {
    const LIMIT: usize = 300;
    let wide_hyper = serve(false, 32 * 1024);
    let kept = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let answered = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    let method = format!("\r\n{}", "A".repeat(LIMIT - 2));
    let headers: String = (0..101).map(|at| format!("x-{at}: 1\r\n")).collect();
    let refused = |prior: &str, status: &str, closed: bool| Outcome {
        before: format!("{prior}{status}{EMPTY_REFUSAL_HEAD}").as_str().into(),
        closed,
        after: Sent::default(),
        closed_after: closed,
    };
    let cases = [
        (format!("{method}\x01 / HTTP/1.1\r\n\r\n"), true),
        (format!("{method} / HTTP/1.1\r\nhost: localhost\r\ncontent-length: nope\r\n\r\n"), true),
        (method.clone(), false),
        (format!("{method} / HTTP/1.1\r\nhost: localhost\r\n{headers}\r\n"), false),
        (format!("{method} / HTTP/1.1\r\nhost: localhost\r\n\r\n"), false),
    ];
    for (prior, request) in [("", ""), (answered, kept)] {
        for (tail, malformed) in &cases {
            let sent = format!("{request}{tail}");
            let bad = refused(prior, BAD_REQUEST, true);
            assert_eq!(long_method_grammar(&bad, sent.as_bytes(), &wide_hyper).await, *malformed, "{prior:?} {tail:?}");
            for other in [refused(prior, LONG_HEAD, true), refused(prior, BAD_REQUEST, false)] {
                assert!(!long_method_grammar(&other, sent.as_bytes(), &wide_hyper).await, "{prior:?} {tail:?}");
            }
        }
    }
}

/// A refusal of the first class closes the connection in the snapshot that holds its end: two
/// refusals that leave it open (the last request then sent and answered by neither), or that
/// close only once the last request came, are not listed, even beside evidence that the head
/// was malformed.
#[tokio::test(start_paused = true)]
async fn a_head_limit_refusal_that_does_not_close_behind_it_is_not_listed() {
    const LIMIT: usize = 700;
    let whole = format!("GET / HTTP/1.1\r\nx: {}\x01\r\n\r\n", "a".repeat(800));
    let wide_hyper = serve(false, 32 * 1024);
    for (closed, closed_after, listed) in [(false, false, false), (false, true, false), (true, true, true)] {
        let refused = |status: &str| Outcome {
            before: format!("{status}{EMPTY_REFUSAL_HEAD}").as_str().into(),
            closed,
            after: Sent::default(),
            closed_after,
        };
        let (hyper, own) = (refused(BAD_REQUEST), refused(LONG_HEAD));
        let evidence = limit_and_grammar(
            fully_submitted(&hyper, whole.as_bytes()),
            fully_submitted(&own, whole.as_bytes()),
            LIMIT,
            &wide_hyper,
        )
        .await;
        assert_eq!(evidence, listed, "closed={closed}, closed_after={closed_after}");
        for evidence in [evidence, true] {
            let verdict = judge(&hyper, &own, evidence, None);
            if listed {
                assert_eq!(verdict, Verdict::Listed(LIMIT_OR_GRAMMAR));
            } else {
                assert!(matches!(verdict, Verdict::Unlisted(_)), "closed={closed}, closed_after={closed_after}: {verdict:?}");
            }
        }
    }
}

#[test]
fn the_gate_lists_only_the_exact_switch_differences() {
    let outcome = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let offer_only = "GET / HTTP/1.1\r\nhost: localhost\r\nupgrade: echo\r\n\r\n";
    let bad = "GET / HTTP/1.2\r\n\r\n";
    let offer = format!("{offer_only}{bad}");
    let connect = "CONNECT /unread HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let prior = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    let refused = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let short = outcome(&format!("{prior}HTTP/1.1 400 Bad Request\r\nconnection: clo"));
    let whole = outcome(&format!("{prior}{refused}"));
    let switch_difference = |sent: &[u8], hyper: &Outcome, own: &Outcome| {
        self::switch_difference(sent, hyper, own).and_then(|candidate| candidate.listed(hyper, None, own, true))
    };
    assert_eq!(switch_difference(offer.as_bytes(), &short, &whole), Some(UNUSED_UPGRADE));
    // A captured status code could begin the app's answer. No head behind the offer, a valid
    // one, or malformed bytes hyper's connection never accepted show no refusal of hyper's own:
    // only a replay that sends own's outcome holds the cut (code review, finding 2).
    assert_eq!(switch_difference(offer_only.as_bytes(), &short, &whole), None);
    let digits = outcome(&format!("{prior}HTTP/1.1 400"));
    let valid = format!("{offer_only}{get}");
    let app_replay = outcome(&format!("{prior}HTTP/1.1 400 Bad Request\r\nx-content-type-options: nosniff\r\n\r\n"));
    for (planned, submitted) in [(offer_only, offer_only), (valid.as_str(), valid.as_str()), (offer.as_str(), offer_only)] {
        let candidate = || switch_difference_observed(planned.as_bytes(), (submitted.as_bytes(), 700), &digits, &whole).unwrap();
        assert_eq!(candidate().listed(&digits, None, &whole, false), None, "{planned:?}");
        assert_eq!(candidate().listed(&digits, Some(&app_replay), &whole, false), None, "{planned:?}");
        assert_eq!(candidate().listed(&digits, Some(&whole), &whole, false), Some(UNUSED_UPGRADE), "{planned:?}");
    }
    // A 431 cut is hyper's own where the head behind the offer has more fields than the parser
    // holds, or does not end within the limit, in what hyper's connection accepted; not where a
    // short head with a hundred fields at most could reach the app.
    let too_large = "HTTP/1.1 431 Request Header Fields Too Large\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let (whole_431, cut_431) = (outcome(&format!("{prior}{too_large}")), outcome(&format!("{prior}HTTP/1.1 431 Request")));
    let fields = |count: usize| (0..count).map(|at| format!("x-{at}: 1\r\n")).collect::<String>();
    let many = format!("{offer_only}GET / HTTP/1.1\r\nhost: localhost\r\n{}\r\n", fields(101));
    let hundred = format!("{offer_only}GET / HTTP/1.1\r\nhost: localhost\r\n{}\r\n", fields(99));
    let unfinished = format!("{offer_only}GET / HTTP/1.1\r\nhost: localhost\r\nx-long: {}", "v".repeat(800));
    for (sent, limit, listed) in
        [(&many, 1 << 20, true), (&unfinished, 700, true), (&unfinished, 1 << 20, false), (&hundred, 1 << 20, false)]
    {
        let candidate = switch_difference_observed(sent.as_bytes(), (sent.as_bytes(), limit), &cut_431, &whole_431).unwrap();
        let found = candidate.listed(&cut_431, None, &whole_431, false);
        assert_eq!(found, listed.then_some(UNUSED_UPGRADE), "{limit}: {}", &sent[..sent.len().min(90)]);
    }
    for cut in ["", "HTTP/1.1 ", "HTTP/1.1 40"] {
        let cut = outcome(&format!("{prior}{cut}"));
        assert_eq!(switch_difference(offer.as_bytes(), &cut, &whole), None);
        let candidate = || self::switch_difference(offer.as_bytes(), &cut, &whole).unwrap();
        let success = outcome(&format!("{prior}{prior}"));
        assert_eq!(candidate().listed(&cut, Some(&success), &whole, true), None, "a dropped success is not a refusal");
        assert_eq!(candidate().listed(&cut, Some(&whole), &whole, true), Some(UNUSED_UPGRADE));
    }
    // A refusal split across the two snapshots is judged on the whole capture, and its close in
    // the snapshot its end arrived in.
    let split = |before: &str, after: &str, closed_after: bool| Outcome {
        before: format!("{prior}{before}").as_str().into(),
        closed: false,
        after: after.into(),
        closed_after,
    };
    let (status, rest) = refused.split_at("HTTP/1.1 400 Bad Request\r\n".len());
    let whole_split = split(status, rest, true);
    assert_eq!(switch_difference(offer.as_bytes(), &split(status, "connection: clo", true), &whole_split), Some(UNUSED_UPGRADE));
    assert_eq!(switch_difference(offer.as_bytes(), &split(status, "connection: clo", true), &split(status, rest, false)), None);

    // Stream 28203 of the seed: behind an unused `Upgrade`, a head that reaches the limit is
    // refused with 431 by own and with 400 by hyper, which cut its refusal over a narrow pipe.
    // That is of the first class only where hyper's replay over a wide pipe sent whole what the
    // cut began, and differs from own's outcome by the first class alone.
    let long = refused.replace("400 Bad Request", "431 Request Header Fields Too Large");
    let cut_bad = || outcome(&format!("{prior}HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\n"));
    let (cut_bad, whole_long) = (cut_bad(), outcome(&format!("{prior}{long}")));
    let limit_cut = |hyper: &Outcome, replay: &Outcome, reaches: bool| {
        self::switch_difference(offer.as_bytes(), hyper, &whole_long)
            .and_then(|candidate| candidate.listed(hyper, Some(replay), &whole_long, reaches))
    };
    assert_eq!(limit_cut(&cut_bad, &whole, true), Some(LIMIT_OR_GRAMMAR));
    // A cut before the status code is held by its replay the same way, but only where the
    // replay begins with it.
    for cut in ["HTTP/1.1 4", "HTTP/1.1 40"] {
        assert_eq!(limit_cut(&outcome(&format!("{prior}{cut}")), &whole, true), Some(LIMIT_OR_GRAMMAR), "{cut}");
    }
    assert_eq!(limit_cut(&outcome(&format!("{prior}HTTP/1.1 43")), &whole, true), None, "431 begun, 400 replayed");
    // Not without a replay, nor of a head short of the limit.
    assert_eq!(switch_difference(offer.as_bytes(), &cut_bad, &whole_long), None);
    assert_eq!(limit_cut(&cut_bad, &whole, false), None, "a head short of the limit");
    // Not where the replay does not hold the cut exact: it answered with the other status, cut
    // its refusal too, or differs from own's outcome in anything else.
    let not_held = [
        ("a replay with the other status", outcome(&format!("{prior}{long}"))),
        (
            "a replay that is cut too",
            outcome(&format!("{prior}HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\n")),
        ),
        ("a replay with another answer before", outcome(&format!("{}{refused}", prior.replace("hi", "no")))),
        ("a replay left open", Outcome { closed: false, ..outcome(&format!("{prior}{refused}")) }),
    ];
    for (name, replay) in not_held {
        assert_eq!(limit_cut(&cut_bad, &replay, true), None, "{name}");
    }
    // Not behind no unused `Upgrade`, nor where hyper's cut is of no head-limit refusal.
    assert!(self::switch_difference(get.as_bytes(), &cut_bad, &whole_long).is_none());
    let cut_other = outcome(&format!("{prior}HTTP/1.1 414 URI Too Long\r\nconnection: clo"));
    assert!(self::switch_difference(offer.as_bytes(), &cut_other, &whole_long).is_none());
    assert_eq!(switch_difference(get.as_bytes(), &short, &whole), None);
    assert_eq!(switch_difference(offer.as_bytes(), &whole, &short), None);
    // A refused `CONNECT` leaves hyper an upgrade ready as well. Refused: a `2xx` would open a
    // tunnel, behind which the answers' framing ends.
    let not_found = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n";
    let behind_refused = |last: &str| outcome(&format!("{not_found}{last}"));
    let (short_refused, whole_refused) = (behind_refused("HTTP/1.1 400 Bad Request\r\nconnection: clo"), behind_refused(refused));
    assert_eq!(switch_difference(format!("{connect}{bad}").as_bytes(), &short_refused, &whole_refused), Some(UNUSED_UPGRADE));
    let connect10 = "CONNECT localhost:443 HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n";
    let sent = format!("{connect10}{bad}");
    let prior10 = "HTTP/1.0 404 Not Found\r\nconnection: keep-alive\r\ncontent-length: 0\r\n\r\n";
    let refused10 = "HTTP/1.0 400 Bad Request\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let whole10 = outcome(&format!("{prior10}{refused10}"));
    let cut10 = outcome(&format!("{prior10}HTTP/1.0 400 Bad Request\r\nconten"));
    assert_eq!(switch_difference(sent.as_bytes(), &cut10, &whole10), Some(UNUSED_UPGRADE));
    let short10 = outcome(&format!("{prior10}HTTP/1.0 40"));
    assert_eq!(switch_difference(sent.as_bytes(), &short10, &whole10), None);
    let replay = self::switch_difference(sent.as_bytes(), &short10, &whole10).unwrap();
    assert_eq!(replay.listed(&short10, Some(&whole10), &whole10, false), Some(UNUSED_UPGRADE));
    let wrong_version = outcome(&format!("{prior10}{refused}"));
    let cut11 = outcome(&format!("{prior10}HTTP/1.1 400 Bad Request\r\nconnection:"));
    assert_eq!(switch_difference(sent.as_bytes(), &cut11, &wrong_version), None);
    let get10 = "GET / HTTP/1.0\r\nconnection: keep-alive, upgrade\r\nupgrade: echo\r\n\r\n";
    assert_eq!(switch_difference(format!("{get10}{bad}").as_bytes(), &cut10, &whole10), None);
    let extra =
        outcome(&format!("{prior10}{}", refused10.replace("\r\ncontent-length:", "\r\nconnection: close\r\ncontent-length:")));
    assert_eq!(switch_difference(sent.as_bytes(), &cut10, &extra), None);
    // The cut can come in the answer to the last request, behind the same answers.
    let to_last =
        |after: &str, closed: bool| Outcome { before: prior.into(), closed: false, after: after.into(), closed_after: closed };
    let (cut_last, whole_last) = (to_last("HTTP/1.1 400 Bad Request\r\nconnection: clo", true), to_last(refused, true));
    assert_eq!(switch_difference(offer.as_bytes(), &cut_last, &whole_last), Some(UNUSED_UPGRADE));
    assert_eq!(switch_difference(get.as_bytes(), &cut_last, &whole_last), None);
    assert_eq!(switch_difference(offer.as_bytes(), &cut_last, &to_last(refused, false)), None);
    assert_eq!(switch_difference(offer.as_bytes(), &short, &whole_last), None);
    let probe_closed = |before: &str| Outcome { closed: false, ..outcome(before) };
    assert_eq!(
        switch_difference(
            offer.as_bytes(),
            &probe_closed(&format!("{prior}HTTP/1.1 400 Bad Request\r\nconnection: clo")),
            &probe_closed(&format!("{prior}{refused}")),
        ),
        None,
        "a probe-only close cannot validate a cut refusal already sent before it"
    );
    let tunnel = "HTTP/1.1 200 OK\r\ndate: -\r\n\r\n";
    let refusal = "HTTP/1.1 501 Not Implemented\r\ncache-control: private, no-store\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let stream = format!("{get}{connect}");
    let (tunnel_sent, refused) = (outcome(&format!("{prior}{tunnel}")), outcome(&format!("{prior}{refusal}")));
    assert_eq!(switch_difference(stream.as_bytes(), &tunnel_sent, &refused), Some(CONNECT_REFUSED));
    assert_eq!(switch_difference(format!("{get}{get}").as_bytes(), &tunnel_sent, &refused), None);
    let body = outcome(&format!("{prior}{refusal}unexpected"));
    assert_eq!(switch_difference(stream.as_bytes(), &tunnel_sent, &body), None);
    let changed = outcome(&format!("{}{tunnel}", prior.replace("hi", "no")));
    assert_eq!(switch_difference(stream.as_bytes(), &changed, &refused), None);
    // Behind a half-close: hyper silent past the answers before the `CONNECT`, its replay without
    // the half-close tunnelling it, own refusing it. Not where the replay differs otherwise, or
    // where hyper sent as much as own.
    let silent = outcome(prior);
    assert!(half_close_held_behind_a_refused_connect((stream.as_bytes(), stream.as_bytes()), &silent, &tunnel_sent, &refused));
    assert!(!half_close_held_behind_a_refused_connect((stream.as_bytes(), stream.as_bytes()), &silent, &changed, &refused));
    assert!(!half_close_held_behind_a_refused_connect((stream.as_bytes(), stream.as_bytes()), &refused, &tunnel_sent, &refused));
    // Neither capture can supply the other connection's missing bytes.
    let cut_connect = &stream.as_bytes()[..stream.len() - 1];
    assert!(!half_close_held_behind_a_refused_connect((cut_connect, stream.as_bytes()), &silent, &tunnel_sent, &refused));
    assert!(!half_close_held_behind_a_refused_connect((stream.as_bytes(), cut_connect), &silent, &tunnel_sent, &refused));
    // The answers before the `CONNECT`'s are walked by their framing first, the same three ways:
    // not one whose length promises five bytes and carries two, nor a status line inside a body
    // taken for the answer to the request behind it.
    let short_prior = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhi";
    let at = |prior: &str, last: &str| outcome(&format!("{prior}{last}"));
    let (silent_short, tunnel_short, refused_short) = (outcome(short_prior), at(short_prior, tunnel), at(short_prior, refusal));
    assert_eq!(switch_difference(stream.as_bytes(), &tunnel_short, &refused_short), None, "an answer shorter than its length");
    assert!(!half_close_held_behind_a_refused_connect(
        (stream.as_bytes(), stream.as_bytes()),
        &silent_short,
        &tunnel_short,
        &refused_short
    ));
    let echoed = "HTTP/1.1 200 OK\r\ncontent-length: 19\r\n\r\nHTTP/1.1 200 OK\r\n\r\n";
    let behind_two = format!("{get}{get}{connect}");
    let (silent_echo, tunnel_echo, refused_echo) = (outcome(echoed), at(echoed, tunnel), at(echoed, refusal));
    assert_eq!(switch_difference(behind_two.as_bytes(), &tunnel_echo, &refused_echo), None, "a status line in a body");
    assert!(!half_close_held_behind_a_refused_connect(
        (behind_two.as_bytes(), behind_two.as_bytes()),
        &silent_echo,
        &tunnel_echo,
        &refused_echo
    ));
    // The same body is one answer, to the request it is framed for.
    let behind_one = format!("{get}{connect}");
    assert_eq!(switch_difference(behind_one.as_bytes(), &tunnel_echo, &refused_echo), Some(CONNECT_REFUSED));
    assert!(half_close_held_behind_a_refused_connect(
        (behind_one.as_bytes(), behind_one.as_bytes()),
        &silent_echo,
        &tunnel_echo,
        &refused_echo
    ));
    // And a body that holds two: every count the composition makes is by framing, so an exact
    // replay behind it is held. Before, the requests were first counted by status lines, three
    // here for two requests, and the composition gave up.
    let echoed_twice = "HTTP/1.1 200 OK\r\ncontent-length: 34\r\n\r\nHTTP/1.1 200 OK\r\nHTTP/1.1 200 OK\r\n";
    let (silent_twice, tunnel_twice, refused_twice) =
        (outcome(echoed_twice), at(echoed_twice, tunnel), at(echoed_twice, refusal));
    assert_eq!(
        switch_difference(behind_one.as_bytes(), &tunnel_twice, &refused_twice),
        Some(CONNECT_REFUSED),
        "two status lines in a body"
    );
    assert!(half_close_held_behind_a_refused_connect(
        (behind_one.as_bytes(), behind_one.as_bytes()),
        &silent_twice,
        &tunnel_twice,
        &refused_twice
    ));
    // Nor is a successful CONNECT held as an answer the half-close class compares: what follows
    // its head is the tunnel's, not a body its close ends (RFC 9112 6.3), even where own and the
    // replay sent the same. The same bytes behind a GET are a body the close ends.
    let opened = outcome(&format!("{prior}HTTP/1.1 200 OK\r\n\r\nopaque"));
    assert!(!half_close_held(stream.as_bytes(), &outcome(""), &opened, &opened, 8));
    assert!(half_close_held(format!("{get}{get}").as_bytes(), &outcome(""), &opened, &opened, 8));
    // Hyper's tunnel head must be a complete head with CRLF line ends.
    let bare = outcome(&format!("{prior}{}", tunnel.replace("\r\n", "\n")));
    assert_eq!(switch_difference(stream.as_bytes(), &bare, &refused), None, "a tunnel head with bare LF line ends");
    // Nothing may be behind either final answer: a tunnel head frames no body, and own's
    // refusal frames an empty one.
    let tunnel_behind = outcome(&format!("{prior}{tunnel}x"));
    assert_eq!(switch_difference(stream.as_bytes(), &tunnel_behind, &refused), None, "a byte behind the tunnel head");
    let refused_behind =
        outcome(&format!("{prior}HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\nx"));
    assert_eq!(switch_difference(offer.as_bytes(), &short, &refused_behind), None, "a byte behind own's refusal");
    assert_eq!(
        switch_difference(
            stream.as_bytes(),
            &probe_closed(&format!("{prior}{tunnel}")),
            &probe_closed(&format!("{prior}{refusal}")),
        ),
        None,
        "a probe-only close cannot validate a tunnel refusal already sent before it"
    );
    // A `CONNECT` the last request completes is answered behind nothing.
    let last = |after: &str| Outcome { before: Sent::default(), closed: false, after: after.into(), closed_after: true };
    assert_eq!(switch_difference(connect.as_bytes(), &last(tunnel), &last(refusal)), Some(CONNECT_REFUSED));
    assert_eq!(switch_difference(get.as_bytes(), &last(tunnel), &last(refusal)), None);
    // A `CONNECT` hyper sent nothing for (its client closed its side behind it) is of the class
    // only where hyper's opens the tunnel, behind the same answers, for a client that stays.
    let silent = outcome(prior);
    let stays = |replay: &Outcome| {
        self::switch_difference(stream.as_bytes(), &silent, &refused)?.listed(&silent, Some(replay), &refused, false)
    };
    assert_eq!(switch_difference(stream.as_bytes(), &silent, &refused), None, "without a replay");
    assert_eq!(stays(&tunnel_sent), Some(CONNECT_REFUSED));
    let not_found = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    assert_eq!(stays(&outcome(&format!("{prior}{not_found}"))), None, "a replay that opens no tunnel");
    assert_eq!(stays(&changed), None, "a replay with other answers before");
    assert_eq!(stays(&tunnel_behind), None, "a replay with a byte behind the tunnel head");
    // A `CONNECT` whose body the app asked for: both send `100 Continue` before the final answer,
    // and the interim answer is to the `CONNECT`, behind the same answers before it. Only one that
    // asked for it, with content and `Expect: 100-continue`; a bodyless one did not.
    let continued = "HTTP/1.1 100 Continue\r\n\r\n";
    let (tunnel_continued, refused_continued) =
        (outcome(&format!("{prior}{continued}{tunnel}")), outcome(&format!("{prior}{continued}{refusal}")));
    let asks = "CONNECT /unread HTTP/1.1\r\nhost: localhost\r\ncontent-length: 2\r\nexpect: 100-continue\r\n\r\nhi";
    let asking = format!("{get}{asks}");
    assert_eq!(switch_difference(asking.as_bytes(), &tunnel_continued, &refused_continued), Some(CONNECT_REFUSED));
    assert_eq!(switch_difference(asks.as_bytes(), &at(continued, tunnel), &at(continued, refusal)), Some(CONNECT_REFUSED));
    assert_eq!(
        switch_difference(stream.as_bytes(), &tunnel_continued, &refused_continued),
        None,
        "a CONNECT that asked for none"
    );
    assert_eq!(switch_difference(connect.as_bytes(), &at(continued, tunnel), &at(continued, refusal)), None);
    // Not where only own sent it, or it is framed, or a 101; nor before a parser refusal's cut.
    assert_eq!(switch_difference(asking.as_bytes(), &tunnel_sent, &refused_continued), None, "an interim answer own alone sent");
    let framed = "HTTP/1.1 100 Continue\r\ncontent-length: 0\r\n\r\n";
    let framed_pair = (outcome(&format!("{prior}{framed}{tunnel}")), outcome(&format!("{prior}{framed}{refusal}")));
    assert_eq!(switch_difference(asking.as_bytes(), &framed_pair.0, &framed_pair.1), None, "a framed interim answer");
    let switching = "HTTP/1.1 101 Switching Protocols\r\n\r\n";
    let switching_pair = (outcome(&format!("{prior}{switching}{tunnel}")), outcome(&format!("{prior}{switching}{refusal}")));
    assert_eq!(switch_difference(asking.as_bytes(), &switching_pair.0, &switching_pair.1), None, "a 101 before the final answer");
    let bad_request = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let cut_continued = outcome(&format!("{prior}{continued}HTTP/1.1 400 Bad Request\r\nconnection: clo"));
    let whole_continued = outcome(&format!("{prior}{continued}{bad_request}"));
    assert_eq!(
        switch_difference(offer.as_bytes(), &cut_continued, &whole_continued),
        None,
        "a cut refusal behind an interim answer"
    );
    assert_eq!(switch_difference(offer.as_bytes(), &short, &whole), Some(UNUSED_UPGRADE), "and without one");
}

/// Stream 54149 reduced to a refused CONNECT and bytes behind it. A CONNECT refusal
/// ends the connection even if the request asked for HTTP/1.0 keep-alive.
#[tokio::test(start_paused = true)]
async fn an_http_1_0_connect_refusal_ignores_keep_alive() {
    let sent = b"CONNECT localhost:443 HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\nGET / HTTP/1.2\r\n\r\n";
    let stream = Stream { index: 0, writes: vec![sent.to_vec()], closes: false, pipe: WIDE };
    for own in [false, true] {
        let result = exchange(&serve(own, 700), &stream).await;
        let wire = result.wire();
        assert!(wire.starts_with(b"HTTP/1.0 501 ") && wire.ends_with(b"\r\n\r\nNot implemented."), "{result:?}");
        assert!(!wire.windows(b"connection:".len()).any(|field| field.eq_ignore_ascii_case(b"connection:")), "{result:?}");
        assert!(result.closed && all(&result).len() == 1, "{result:?}");
    }
}

/// The judge fails what the gate says it fails: a difference is never taken for none, and a
/// laxer connection is named as one.
#[test]
fn the_judge_names_each_kind_of_difference() {
    let app =
        |status: u16, body: &str| format!("HTTP/1.1 {status} X\r\nx-content-type-options: nosniff\r\ndate: -\r\n\r\n{body}");
    let refusal = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n".to_owned();
    let outcome = |before: &str, closed: bool, after: &str| Outcome {
        before: before.into(),
        closed,
        after: after.into(),
        closed_after: true,
    };
    let (one, two) = (app(200, "hi"), app(200, "hi") + &app(200, "hi"));
    let short = |hyper: &Outcome, own: &Outcome, reaches: bool| judge(hyper, own, reaches, None);
    let stricter = |hyper: &Outcome, own: &Outcome, class| judge(hyper, own, false, class);
    let judge = |hyper: &Outcome, own: &Outcome| short(hyper, own, true);
    assert_eq!(judge(&outcome(&one, false, &one), &outcome(&one, false, &one)), Verdict::Same);
    let laxer = [
        (outcome(&one, true, ""), outcome(&two, true, "")),
        (outcome(&one, true, ""), outcome(&one, false, &one)),
        (outcome(&refusal, true, ""), outcome(&one, true, "")),
        (outcome("", true, ""), outcome(&one, true, "")),
        (outcome(&(one.clone() + &refusal), true, ""), outcome(&two, true, "")),
    ];
    for (hyper, own) in laxer {
        assert!(matches!(judge(&hyper, &own), Verdict::Laxer(_)), "{hyper:?} against {own:?}");
    }
    let unlisted = [
        (outcome(&two, true, ""), outcome(&one, true, "")),
        (outcome(&one, true, ""), outcome(&refusal, true, "")),
        (outcome(&one, true, ""), outcome(&app(200, "ho"), true, "")),
        (outcome(&one, true, ""), outcome(&app(404, "hi"), true, "")),
        (outcome(&one, false, ""), outcome(&one, true, "")),
        (outcome(&refusal, true, ""), outcome(&refusal.replace("HTTP/1.1", "HTTP/1.0"), true, "")),
    ];
    for (hyper, own) in unlisted {
        assert!(matches!(judge(&hyper, &own), Verdict::Unlisted(_)), "{hyper:?} against {own:?}");
    }
    // The one class on the list: the server's own refusal, as malformed by one and as too long by
    // the other, of a stream as long as the limit, and nothing else different.
    let long = refusal.replace("400 Bad Request", "431 Request Header Fields Too Large");
    let behind = |refusal: &str| outcome(&(one.clone() + refusal), true, "");
    for (hyper, own) in [(&refusal, &long), (&long, &refusal)] {
        assert_eq!(judge(&outcome(hyper, true, ""), &outcome(own, true, "")), Verdict::Listed(LIMIT_OR_GRAMMAR));
        assert_eq!(judge(&behind(hyper), &behind(own)), Verdict::Listed(LIMIT_OR_GRAMMAR));
        assert_eq!(judge(&outcome(&one, false, hyper), &outcome(&one, false, own)), Verdict::Listed(LIMIT_OR_GRAMMAR));
        // Not of a stream shorter than the limit.
        assert!(matches!(short(&outcome(hyper, true, ""), &outcome(own, true, ""), false), Verdict::Unlisted(_)));
        // Not with anything else different: an answer before it, or what closes.
        assert!(matches!(judge(&behind(hyper), &outcome(own, true, "")), Verdict::Unlisted(_)));
        assert!(matches!(judge(&outcome(hyper, true, ""), &behind(own)), Verdict::Laxer(_)));
        assert!(matches!(judge(&outcome(&one, false, hyper), &outcome(&one, true, own)), Verdict::Unlisted(_)));
    }
    // Not an answer of the app's with either status.
    let (bad, large) = (app(400, ""), app(431, ""));
    assert!(matches!(judge(&outcome(&bad, true, ""), &outcome(&large, true, "")), Verdict::Unlisted(_)));
    // The other class: Corten's connection refused a body for a bare LF among its trailers, said
    // so in that request's answer or sent none, and closed, where hyper's read on behind the
    // body and answered the request when the last one had come, or the one behind it too.
    let failed = app(200, "failed");
    let listed = [
        (outcome("", false, &one), outcome(&failed, true, ""), 0),
        (outcome(&one, false, &two), outcome(&(one.clone() + &failed), true, ""), 1),
        (outcome(&one, false, &one), outcome(&one, true, ""), 1),
        (outcome(&one, false, &one), outcome(&(one.clone() + &app(400, "")), true, ""), 1),
    ];
    // The third: Corten's connection refused a head with a length and chunks, and closed, where
    // hyper's answered it (and closed, as it does behind such a request).
    // The sixth is judged as the second, and the seventh as the third.
    let listed = listed.clone().into_iter().map(|(hyper, own, index)| (hyper, own, BARE_LF, index)).chain(
        listed.into_iter().map(|(hyper, own, index)| (hyper, own, CHUNK_LINE, index)).chain([
            (outcome(&one, true, ""), outcome(&refusal, true, ""), BOTH_FRAMINGS, 0),
            (outcome(&two, true, ""), outcome(&(one.clone() + &refusal), true, ""), BOTH_FRAMINGS, 1),
            (outcome(&one, true, ""), outcome(&refusal, true, ""), EMPTY_LINES, 0),
            (outcome(&two, true, ""), outcome(&(one.clone() + &refusal), true, ""), EMPTY_LINES, 1),
        ]),
    );
    for (hyper, own, class, index) in listed {
        assert_eq!(
            stricter(&hyper, &own, Some((class, index, Asked::Other, Some(1)))),
            Verdict::Listed(class),
            "{hyper:?} against {own:?}"
        );
        // Not of a stream in which no request was refused for one.
        assert!(matches!(stricter(&hyper, &own, None), Verdict::Unlisted(_)), "{hyper:?} against {own:?}");
    }
    // The eighth: Corten's connection refused a head with its own 501 where hyper's refused it with
    // its own 431, alone or behind an answered one; not where hyper's answer is anything else.
    let method = refusal.replace("400 Bad Request", "501 Not Implemented");
    let long_method = |index| Some((LONG_METHOD, index, Asked::Other, None));
    assert_eq!(stricter(&outcome(&long, true, ""), &outcome(&method, true, ""), long_method(0)), Verdict::Listed(LONG_METHOD));
    assert_eq!(stricter(&behind(&long), &behind(&method), long_method(1)), Verdict::Listed(LONG_METHOD));
    for theirs in
        [refusal.clone(), one.clone(), long.replace("content-length: 0", "content-length: 0\r\nx-content-type-options: nosniff")]
    {
        let verdict = stricter(&outcome(&theirs, true, ""), &outcome(&method, true, ""), long_method(0));
        assert!(matches!(verdict, Verdict::Unlisted(_)), "{theirs:?}: {verdict:?}");
    }
    assert!(matches!(stricter(&outcome(&long, true, ""), &outcome(&method, true, ""), None), Verdict::Unlisted(_)));
    // Or with its own 400 where the head it refused is shown malformed apart from that answer
    // (`long_method_grammar`), and not without it; the evidence lists no other answer of hyper's.
    let shown = |hyper: &Outcome, own: &Outcome, class| self::judge(hyper, own, true, class);
    assert_eq!(shown(&outcome(&refusal, true, ""), &outcome(&method, true, ""), long_method(0)), Verdict::Listed(LONG_METHOD));
    assert_eq!(shown(&behind(&refusal), &behind(&method), long_method(1)), Verdict::Listed(LONG_METHOD));
    assert!(matches!(stricter(&outcome(&refusal, true, ""), &outcome(&method, true, ""), long_method(0)), Verdict::Unlisted(_)));
    assert!(matches!(stricter(&behind(&refusal), &behind(&method), long_method(1)), Verdict::Unlisted(_)));
    let sniffed = |head: &str| head.replace("content-length: 0", "content-length: 0\r\nx-content-type-options: nosniff");
    for theirs in [one.clone(), sniffed(&refusal), sniffed(&long), refusal.replace("400 Bad Request", "404 Not Found")] {
        let verdict = shown(&outcome(&theirs, true, ""), &outcome(&method, true, ""), long_method(0));
        assert!(matches!(verdict, Verdict::Unlisted(_)), "{theirs:?}: {verdict:?}");
    }
    assert!(matches!(shown(&outcome(&refusal, true, ""), &outcome(&method, true, ""), None), Verdict::Unlisted(_)));
    assert!(matches!(shown(&outcome(&refusal, false, ""), &outcome(&method, false, ""), long_method(0)), Verdict::Unlisted(_)));
    // Not where Corten's connection is the laxer, kept its connection, or answered a request
    // before that one otherwise than hyper's; and the same is the same.
    for name in [BARE_LF, BOTH_FRAMINGS, CHUNK_LINE, EMPTY_LINES, LONG_METHOD, EXTRA_CODING] {
        let class = Some((name, 0, Asked::Other, Some(1)));
        assert!(matches!(stricter(&outcome(&one, true, ""), &outcome(&two, true, ""), class), Verdict::Laxer(_)));
        assert!(matches!(stricter(&outcome(&refusal, true, ""), &outcome(&one, true, ""), class), Verdict::Laxer(_)));
        assert!(matches!(stricter(&outcome(&one, false, &one), &outcome(&failed, false, ""), class), Verdict::Unlisted(_)));
        assert_eq!(stricter(&outcome(&one, true, ""), &outcome(&one, true, ""), class), Verdict::Same);
        let class = Some((name, 1, Asked::Other, Some(1)));
        let hyper = outcome(&one, false, &two);
        for earlier in [app(404, ""), app(200, "ho"), one.replace("date: -", "x-other: yes\r\ndate: -")] {
            let own = outcome(&(earlier + &failed), true, "");
            assert!(matches!(stricter(&hyper, &own, class), Verdict::Unlisted(_)), "{hyper:?} against {own:?}");
        }
    }
    // The third, where the head Corten's connection refused was ended by the request sent behind
    // the stream (stream 251628 of the seed, at `c39d881dd`): the refusal and the close are behind
    // it, and are judged there. Not where the connection stayed open behind its refusal there, nor
    // where hyper's answer before it differs.
    let theirs = outcome(&one, false, &app(400, "Bad request."));
    let refused = outcome(&one, false, &refusal);
    let both = Some((BOTH_FRAMINGS, 1, Asked::Other, Some(1)));
    assert_eq!(stricter(&theirs, &refused, both), Verdict::Listed(BOTH_FRAMINGS));
    let kept = Outcome { before: one.as_str().into(), closed: false, after: refusal.as_str().into(), closed_after: false };
    assert!(matches!(stricter(&theirs, &kept, both), Verdict::Unlisted(_)), "{kept:?}");
    let other = outcome(&app(200, "ho"), false, &app(400, "Bad request."));
    assert!(matches!(stricter(&other, &refused, both), Verdict::Unlisted(_)));
    // A refusal is not just a status line, and an empty refusal cannot promise a body.
    let truncated = [
        stricter(&theirs, &outcome(&one, false, "HTTP/1.1 400 Bad Request\r\n"), both),
        stricter(&theirs, &outcome(&one, false, &refusal.replace("length: 0", "length: 1")), both),
        judge(
            &outcome("HTTP/1.1 400 Bad Request\r\n", true, ""),
            &outcome("HTTP/1.1 431 Request Header Fields Too Large\r\n", true, ""),
        ),
        stricter(&theirs, &outcome(&one, false, "HTTP/1.1 200 X\r\n"), Some((BARE_LF, 1, Asked::Other, Some(1)))),
    ];
    assert!(truncated.iter().all(|verdict| matches!(verdict, Verdict::Unlisted(_))), "incomplete responses: {truncated:?}");
    // A bare-LF refusal without a final answer must still match every answer before it. An
    // interim response belongs to the request being answered, not the preceding one.
    let go_on = "HTTP/1.1 100 Continue\r\n\r\n";
    let hyper = outcome(&one, false, &format!("{go_on}{one}"));
    let class = Some((BARE_LF, 1, Asked::Other, Some(1)));
    assert_eq!(stricter(&hyper, &outcome(&one, true, ""), class), Verdict::Listed(BARE_LF));
    assert!(matches!(stricter(&hyper, &outcome(&app(200, "ho"), true, ""), class), Verdict::Unlisted(_)));
    assert!(matches!(stricter(&hyper, &outcome(&format!("{go_on}{one}"), true, ""), class), Verdict::Unlisted(_)));
    // Not bytes that only read alike as text: what was sent is compared as it was sent.
    let odd = |byte: &[u8]| Outcome {
        before: Sent([one.as_bytes(), byte].concat()),
        closed: true,
        after: Sent::default(),
        closed_after: true,
    };
    assert_eq!(format!("{:?}", odd(b"\xff")), format!("{:?}", odd(b"\xfe")));
    assert!(matches!(judge(&odd(b"\xff"), &odd(b"\xfe")), Verdict::Unlisted(_)));
}

/// A complete probe answer cannot corroborate an earlier reply cut short of its length, nor a
/// close-delimited one the replay's open connection never framed; and a 100 Continue that
/// carries framing (RFC 9110 8.6, RFC 9112 6.1) is not an interim answer the walk passes. The
/// interim answer without framing, and the whole earlier reply, are the controls.
#[test]
fn half_close_replay_rejects_an_incomplete_prefix_or_a_framed_interim_reply() {
    let sent = b"GET /seen HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let closed = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let index = 8;
    let body = probe_body(index);
    let probe = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len());
    let whole = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello";
    assert!(half_close_held(sent, &closed(""), &split_reply(whole, &probe), &closed(whole), index));
    let cut = &whole[..whole.len() - 3];
    assert!(!half_close_held(sent, &closed(""), &split_reply(cut, &probe), &closed(cut), index));
    let unframed = "HTTP/1.1 200 OK\r\n\r\nhello";
    assert!(!half_close_held(sent, &closed(""), &split_reply(unframed, &probe), &closed(unframed), index));
    let final_reply = "HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n";
    let interim = closed(&format!("HTTP/1.1 100 Continue\r\n\r\n{final_reply}"));
    assert!(half_close_held(sent, &closed(""), &interim, &interim, index));
    for field in ["content-length: 1", "content-length: 0", "transfer-encoding: chunked"] {
        let replay = closed(&format!("HTTP/1.1 100 Continue\r\n{field}\r\n\r\n{final_reply}"));
        assert!(!half_close_held(sent, &closed(""), &replay, &replay, index), "{field}");
    }
}

/// Behind a stricter refusal, the half-close class walks the answers before the refused one by
/// their framing, as it walks them behind a refused `CONNECT`: the same bytes in the replay and
/// own's outcome do not hold a stream where the answer before the refusal is cut short of its
/// length, or opened a tunnel. A whole answer there is the control.
#[tokio::test(start_paused = true)]
async fn half_close_behind_a_stricter_refusal_walks_the_answers_before_it_by_their_framing() {
    let wide_hyper = serve(false, 32 * 1024);
    let closed = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let refused = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\n\r\n";
    let read = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
    let chunked = "POST /read HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n5 \r\nhello\r\n0\r\n\r\n";
    let get = "GET /a HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let connect = "CONNECT localhost:443 HTTP/1.1\r\nhost: localhost:443\r\n\r\n";
    let stricter = Some((CHUNK_LINE, 1, Asked::Other, Some(1)));
    for (first, prior, listed, what) in [
        (get, "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi", true, "a whole answer before the refusal"),
        (get, "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhi", false, "an answer shorter than its length"),
        (connect, "HTTP/1.1 200 OK\r\n\r\n", false, "a tunnel opened before the refusal"),
    ] {
        let sent = format!("{first}{chunked}");
        let own = closed(&format!("{prior}{refused}"));
        let replay = split_reply(&format!("{prior}{read}"), "");
        let held =
            half_close_held_behind_a_stricter_refusal(sent.as_bytes(), (&closed(""), &replay, &own), stricter, &wide_hyper).await;
        assert_eq!(held, listed, "{what}");
    }
}

/// Code review 7 (the first half): behind a half-close, a long method is held by the replay that
/// refuses it with a 400 only where the head is one the common parser refuses for its grammar,
/// so the class's `400` is right for it ([`long_method_grammar`]); a replay's 400 to a long method
/// in a head the grammar takes is not listed, nor a 431 where own's 501 is not the class's.
#[tokio::test(start_paused = true)]
async fn a_long_method_behind_a_half_close_is_held_by_a_replays_400_only_for_a_malformed_head() {
    let wide_hyper = serve(false, 1 << 20);
    let closed = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let bad = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let long = "HTTP/1.1 501 Not Implemented\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let malformed = format!("{}\x01 / HTTP/1.1\r\nhost: localhost\r\n\r\n", "A".repeat(700));
    let grammatical = format!("{} / HTTP/1.1\r\nhost: localhost\r\n\r\n", "A".repeat(700));
    let stricter = Some((LONG_METHOD, 0, Asked::Other, None));
    for (sent, replay, listed, what) in [
        (&malformed, bad, true, "a malformed head the replay refuses with a 400"),
        (&grammatical, bad, false, "a head the grammar takes, refused with a 400"),
        (&malformed, "", false, "a replay that sent nothing"),
    ] {
        let replay = closed(replay);
        let held = half_close_held_behind_a_stricter_refusal(
            sent.as_bytes(),
            (&closed(""), &replay, &closed(long)),
            stricter,
            &wide_hyper,
        )
        .await;
        assert_eq!(held, listed, "{what}");
    }
}

/// The half-close class holds a stream only where hyper's bytes behind a half-close are the start of
/// own's, both closed, and own's are exactly hyper's for the same writes without the half-close.
#[test]
fn a_half_close_is_listed_only_where_a_replay_without_it_holds_owns_bytes_exact() {
    let one = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";
    let two = format!("{one}{one}");
    let closed = |before: &str| Outcome { before: before.into(), closed: true, after: Sent::default(), closed_after: true };
    let index = 8;
    let body = probe_body(index);
    let probe = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len());
    let stays = |before: &str| split_reply(before, &probe);
    let sent = b"GET /seen HTTP/1.1\r\nhost: localhost\r\n\r\nGET /echo HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let held = |hyper: &Outcome, replay: &Outcome, own: &Outcome| half_close_held(sent, hyper, replay, own, index);
    // hyper is silent behind the half-close, or stops partway through the second answer.
    for hyper in [closed(""), closed(one), closed(&two[..one.len() + 9])] {
        assert!(held(&hyper, &stays(&two), &closed(&two)), "{hyper:?}");
        assert!(held(&hyper, &closed(&two), &closed(&two)), "{hyper:?}");
    }
    // A late original reply (whole or cut at the snapshot) does not belong to the probe.
    assert!(!held(&closed(""), &split_reply(one, &format!("{one}{probe}")), &closed(one)));
    let cut = &two[..two.len() - 1];
    assert!(!held(&closed(""), &split_reply(cut, &format!("i{probe}")), &closed(cut)));
    assert!(!held(&closed(""), &split_reply(one, &probe[..probe.len() - 1]), &closed(one)));
    // A replay that closed on its own cannot corroborate a cut through a length-framed answer.
    assert!(!held(&closed(one), &closed(cut), &closed(cut)));
    // A valid-looking final status line cannot hide an earlier truncated frame.
    let short_first = format!("HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhi{one}");
    let both = closed(&short_first);
    assert!(!half_close_held(sent, &closed(""), &both, &both, index));
    // The echo body can contain bytes that look like the start of a response head.
    let contains_status = closed("HTTP/1.1 200 OK\r\ncontent-length: 7\r\n\r\nHTTP/1.");
    assert!(half_close_held(sent, &closed(""), &contains_status, &contains_status, index));
    // A clean earlier cut can land in a Date that capture could not mask as a whole line.
    let partial_date = closed("HTTP/1.1 200 OK\r\ncontent-length: 0\r\ndate: Thu, 03 Dec 20");
    let dated = closed("HTTP/1.1 200 OK\r\ncontent-length: 0\r\ndate: -\r\n\r\n");
    assert!(held(&partial_date, &dated, &dated));
    // Not where own sent what the replay did not, or less, or kept its connection, or where
    // hyper sent bytes own did not, or as much as own.
    assert!(!held(&closed(one), &stays(&two), &closed(&format!("{two}{one}"))));
    assert!(!held(&closed(""), &stays(&two), &closed(one)));
    assert!(!held(&closed(""), &stays(&two), &stays(&two)));
    assert!(!held(&closed(&one.replace("hi", "ho")), &stays(&two), &closed(&two)));
    assert!(!held(&closed(&two), &stays(&two), &closed(&two)));
}

const BAD_REQUEST: &str = "HTTP/1.1 400 Bad Request\r\n";
const LONG_HEAD: &str = "HTTP/1.1 431 Request Header Fields Too Large\r\n";
const EMPTY_REFUSAL_HEAD: &str = "connection: close\r\ncontent-length: 0\r\n\r\n";
const OK_REPLY: &str = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\n\r\n";

fn split_reply(before: &str, after: &str) -> Outcome {
    Outcome { before: before.into(), closed: false, after: after.into(), closed_after: true }
}

#[test]
fn judge_lists_a_head_limit_refusal_split_across_snapshots() {
    let bad = split_reply(BAD_REQUEST, EMPTY_REFUSAL_HEAD);
    let long = split_reply(LONG_HEAD, EMPTY_REFUSAL_HEAD);
    assert_eq!(judge(&bad, &long, true, None), Verdict::Listed(LIMIT_OR_GRAMMAR));
    assert_eq!(judge(&long, &bad, true, None), Verdict::Listed(LIMIT_OR_GRAMMAR));
}

#[test]
fn judge_does_not_list_trailing_bytes_or_moved_headers_on_a_split_head_limit_refusal() {
    let tail = format!("{EMPTY_REFUSAL_HEAD}extra");
    let bad = split_reply(BAD_REQUEST, &tail);
    let long = split_reply(LONG_HEAD, &tail);
    assert!(matches!(judge(&bad, &long, true, None), Verdict::Unlisted(_)));
    assert!(matches!(judge(&long, &bad, true, None), Verdict::Unlisted(_)));

    let bad = split_reply(BAD_REQUEST, EMPTY_REFUSAL_HEAD);
    let (line, rest) = EMPTY_REFUSAL_HEAD.split_once("\r\n").unwrap();
    let moved = split_reply(&format!("{LONG_HEAD}{line}\r\n"), rest);
    assert!(matches!(judge(&bad, &moved, true, None), Verdict::Unlisted(_)));
}

#[test]
fn judge_uses_the_close_behind_a_split_final_reply() {
    let hyper = split_reply("", OK_REPLY);
    let mut own = split_reply(BAD_REQUEST, EMPTY_REFUSAL_HEAD);
    let class = Some((BOTH_FRAMINGS, 0, Asked::Other, Some(1)));
    assert_eq!(judge(&hyper, &own, false, class), Verdict::Listed(BOTH_FRAMINGS));
    own.closed_after = false;
    assert!(matches!(judge(&hyper, &own, false, class), Verdict::Unlisted(_)));
}

#[test]
fn judge_does_not_list_bare_line_ends_in_a_final_reply_head() {
    let hyper = split_reply("", OK_REPLY);
    let malformed = |status: &str| {
        [
            format!("{status}{EMPTY_REFUSAL_HEAD}").replace("\r\n", "\n"),
            format!("{status}{}", EMPTY_REFUSAL_HEAD.replacen("\r\n", "\n", 1)),
        ]
    };
    for (bad, long) in malformed(BAD_REQUEST).into_iter().zip(malformed(LONG_HEAD)) {
        let own = split_reply("", &bad);
        for class in [BARE_LF, BOTH_FRAMINGS] {
            let verdict = judge(&hyper, &own, false, Some((class, 0, Asked::Other, Some(1))));
            assert!(matches!(verdict, Verdict::Unlisted(_)), "{class}: {verdict:?}");
        }
        let verdict = judge(&split_reply("", &long), &own, true, None);
        assert!(matches!(verdict, Verdict::Unlisted(_)), "{verdict:?}");
    }
}

#[test]
fn judge_lists_a_bare_lf_refusal_with_an_interrupted_streaming_reply() {
    let head = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\ntransfer-encoding: chunked\r\n\r\n";
    let hyper = split_reply("", &format!("{head}4\r\na\nbc\r\n0\r\n\r\n"));
    let own = split_reply(head, "4\r\na\n");
    assert_eq!(judge(&hyper, &own, false, Some((BARE_LF, 0, Asked::Other, Some(1)))), Verdict::Listed(BARE_LF));
    // Cut anywhere.
    for cut in ["4", "4\r", "4\r\na\nbc", "4\r\na\nbc\r", "4\r\na\nbc\r\n0\r\n", "4\r\na\nbc\r\n0\r\n\r"] {
        let own = split_reply(head, cut);
        assert_eq!(judge(&hyper, &own, false, Some((BARE_LF, 0, Asked::Other, Some(1)))), Verdict::Listed(BARE_LF), "{cut:?}");
    }
    // At every byte of a body whose size has two digits, in capitals.
    let body = format!("1A\r\n{}\r\n0\r\n\r\n", "a".repeat(0x1a));
    let hyper = split_reply("", &format!("{head}{body}"));
    for cut in 1..body.len() {
        let own = split_reply(head, &body[..cut]);
        assert_eq!(judge(&hyper, &own, false, Some((BARE_LF, 0, Asked::Other, Some(1)))), Verdict::Listed(BARE_LF), "{cut}");
    }
}

/// The close behind the answer is the one that counts, so a byte that is no part of the answer
/// must not move the answer's end into the later snapshot and borrow its close.
#[test]
fn judge_does_not_list_bytes_behind_a_framed_bare_lf_reply() {
    let hyper = split_reply("", OK_REPLY);
    let class = Some((BARE_LF, 0, Asked::Other, Some(1)));
    let chunked = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\ntransfer-encoding: chunked\r\n\r\n";
    let replies = [
        format!("{BAD_REQUEST}{EMPTY_REFUSAL_HEAD}"),
        "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi".to_owned(),
        format!("{chunked}2\r\nhi\r\n0\r\n\r\n"),
        "HTTP/1.1 204 No Content\r\n\r\n".to_owned(),
    ];
    for reply in replies {
        // Whole in the first snapshot with its close behind it: listed.
        let mut own = split_reply(&reply, "");
        own.closed = true;
        assert_eq!(judge(&hyper, &own, false, class), Verdict::Listed(BARE_LF), "{reply:?}");
        // Open behind the answer, then a stray byte and a close: not listed.
        let verdict = judge(&hyper, &split_reply(&reply, "x"), false, class);
        assert!(matches!(verdict, Verdict::Unlisted(_)), "{reply:?}: {verdict:?}");
    }
    // A size no server writes is not a body cut short in its size line.
    for misframed in ["x\r\n", "\r\n", "2\r\nhix", "2;a\r\nhi\r\n", "0\r\nx", "FFFFFFFFFFFFFFFFF"] {
        let verdict = judge(&hyper, &split_reply(chunked, misframed), false, class);
        assert!(matches!(verdict, Verdict::Unlisted(_)), "{misframed:?}: {verdict:?}");
    }
    // An answer without a body has none whatever lengths its head gives: the answer to a `HEAD`,
    // and a 304.
    let length = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n";
    let unchanged = "HTTP/1.1 304 Not Modified\r\ncontent-length: 2\r\n\r\n";
    for (reply, class) in [
        (length, Some((BARE_LF, 0, Asked::Head, Some(1)))),
        (chunked, Some((BARE_LF, 0, Asked::Head, Some(1)))),
        (unchanged, class),
    ] {
        let mut own = split_reply(reply, "");
        own.closed = true;
        assert_eq!(judge(&hyper, &own, false, class), Verdict::Listed(BARE_LF), "{reply:?}");
        for stray in ["x", "hi", "0\r\n\r\n"] {
            let verdict = judge(&hyper, &split_reply(reply, stray), false, class);
            assert!(matches!(verdict, Verdict::Unlisted(_)), "{reply:?} then {stray:?}: {verdict:?}");
        }
    }
}

/// Both refusals' status lines are the same up to ` 4`, so a snapshot taken there keeps its place;
/// one taken inside the text that differs is not equated with anything.
#[test]
fn judge_lists_a_head_limit_refusal_split_in_the_shared_start_of_its_status() {
    let (bad, long) = (format!("{BAD_REQUEST}{EMPTY_REFUSAL_HEAD}"), format!("{LONG_HEAD}{EMPTY_REFUSAL_HEAD}"));
    let split = |reply: &str, at: usize| split_reply(&reply[..at], &reply[at..]);
    for at in 0..="HTTP/1.1 4".len() {
        assert_eq!(judge(&split(&bad, at), &split(&long, at), true, None), Verdict::Listed(LIMIT_OR_GRAMMAR), "{at}");
        assert_eq!(judge(&split(&long, at), &split(&bad, at), true, None), Verdict::Listed(LIMIT_OR_GRAMMAR), "{at}");
    }
    let at = "HTTP/1.1 40".len();
    assert!(matches!(judge(&split(&bad, at), &split(&long, at), true, None), Verdict::Unlisted(_)));
    assert!(matches!(judge(&split(&bad, at), &split(&long, at - 1), true, None), Verdict::Unlisted(_)));
}

/// A stricter class is the class of the bytes of the request Corten's connection refused, not
/// of what it counted: a stream whose refused request has no length and chunks, or no bare LF
/// among its trailers, is of neither class, so a count that grew for some other reason lists
/// nothing.
#[test]
fn a_stricter_class_is_read_from_the_bytes_of_the_refused_request() {
    let app = "HTTP/1.1 200 X\r\nx-content-type-options: nosniff\r\ndate: -\r\n\r\nhi";
    let refusal = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let long = &refusal.replace("400 Bad Request", "501 Not Implemented");
    let own = |answers: &str| Outcome { before: answers.into(), closed: true, after: Sent::default(), closed_after: true };
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let both = "POST / HTTP/1.1\r\ncontent-length: 5\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
    let lf = "POST / HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\na: b\n\r\n";
    let crlf = lf.replace("b\n", "b\r\n");
    let after = |first: &str, second: &str| format!("{first}{second}");
    let cases = [
        // A head with both, refused by the connection itself, alone or behind an answered one.
        (both.to_owned(), own(refusal), Some((BOTH_FRAMINGS, 0, Asked::Other, Some(1)))),
        (after(get, both), own(&after(app, refusal)), Some((BOTH_FRAMINGS, 1, Asked::Other, Some(1)))),
        // Not answered by the connection's own 400, or not the request it refused.
        (both.to_owned(), own(app), None),
        (after(both, get), own(&after(app, refusal)), None),
        (after(get, &both.replace("content-length", "x-content-length")), own(&after(app, refusal)), None),
        // The extra coding must be in the refused HTTP/1.1 head, with no length and a final chunked.
        (crlf.replace("chunked", "gzip, chunked"), own(long), Some((EXTRA_CODING, 0, Asked::Other, Some(1)))),
        (crlf.replace("chunked", "chunked, chunked"), own(long), Some((REPEATED_CHUNKED, 0, Asked::Other, Some(1)))),
        (
            crlf.replace("chunked", "chunked\r\nTransfer-Encoding: chunked"),
            own(long),
            Some((REPEATED_FIELD, 0, Asked::Other, Some(1))),
        ),
        (crlf.replace("chunked", ", chunked"), own(long), Some((EMPTY_CODING, 0, Asked::Other, Some(1)))),
        (
            crlf.replace("chunked", "gzip\r\nTransfer-Encoding: Chunked"),
            own(long),
            Some((EXTRA_CODING, 0, Asked::Other, Some(1))),
        ),
        (crlf.clone(), own(long), None),
        (crlf.replace("chunked", "chunked, gzip"), own(long), None),
        (crlf.replace("chunked", "gzip, chunked"), own(refusal), None),
        (crlf.replace("chunked", "gzip, chunked").replace("1.1", "1.0"), own(long), None),
        (both.replace("chunked", "gzip, chunked"), own(long), None),
        // A bare LF among the trailers of the request answered last, or of the one behind it
        // where it was not answered.
        (lf.to_owned(), own(app), Some((BARE_LF, 0, Asked::Other, Some(1)))),
        (after(get, lf), own(app), Some((BARE_LF, 1, Asked::Other, Some(1)))),
        (after(get, lf), own(&after(app, app)), Some((BARE_LF, 1, Asked::Other, Some(1)))),
        // Its method is read with it: the answer to a `HEAD` has no body.
        (lf.replace("POST", "HEAD"), own(app), Some((BARE_LF, 0, Asked::Head, Some(1)))),
        (after(get, &lf.replace("POST", "HEAD")), own(app), Some((BARE_LF, 1, Asked::Head, Some(1)))),
        (after(get, &both.replace("POST", "HEAD")), own(&after(app, refusal)), Some((BOTH_FRAMINGS, 1, Asked::Head, Some(1)))),
        // Not with each trailer ended by a CRLF, or a bare LF in a chunk's data.
        (crlf.clone(), own(app), None),
        (crlf.replace("hello", "he\nlo"), own(app), None),
        (after(get, &crlf), own(app), None),
        // A size line hyper takes and the grammar does not, read as a bare LF is; not one both
        // take, nor one both refuse.
        (crlf.replace("5\r\n", "5 \r\n"), own(app), Some((CHUNK_LINE, 0, Asked::Other, Some(1)))),
        (after(get, &crlf.replace("5\r\n", "5;\r\n")), own(app), Some((CHUNK_LINE, 1, Asked::Other, Some(1)))),
        (after(get, &crlf.replace("0\r\n", "0;e;\r\n")), own(&after(app, app)), Some((CHUNK_LINE, 1, Asked::Other, Some(1)))),
        (crlf.replace("5\r\n", "5 ;e = \"f\"\r\n"), own(app), None),
        (crlf.replace("5\r\n", "5 x\r\n"), own(app), None),
        // Empty lines past the cap before a head the connection refused itself.
        (after(&"\r\n".repeat(17), get), own(refusal), Some((EMPTY_LINES, 0, Asked::Other, None))),
        (after(get, &after(&"\n".repeat(33), get)), own(&after(app, refusal)), Some((EMPTY_LINES, 1, Asked::Other, None))),
        (after(&"\r\n".repeat(16), get), own(refusal), None),
        (after(&"\r\n".repeat(17), get), own(app), None),
        // A method as long as the limit (700 here), or as what the empty lines before it leave of
        // it, refused by the connection's own 501; not one that ends before that, nor another
        // answer.
        (format!("{}{get}", "A".repeat(700)), own(long), Some((LONG_METHOD, 0, Asked::Other, None))),
        (after(get, &"-".repeat(700)), own(&after(app, long)), Some((LONG_METHOD, 1, Asked::Other, None))),
        (after(get, &format!("\r\n{}", "-".repeat(698))), own(&after(app, long)), Some((LONG_METHOD, 1, Asked::Other, None))),
        (after(get, &format!("\r\n{} ", "-".repeat(697))), own(&after(app, long)), None),
        (format!("{} {get}", "A".repeat(699)), own(long), None),
        (format!("{}{get}", "A".repeat(700)), own(refusal), None),
        (
            format!("{}{get}", "A".repeat(700)),
            own(&long.replace("connection", "x-content-type-options: nosniff\r\nconnection")),
            None,
        ),
    ];
    for (sent, own, class) in cases {
        assert_eq!(class_by_bytes(sent.as_bytes(), &own, 700), class, "{sent:?} answered {own:?}");
    }
}

/// The sixth class's line, read from RFC 9112 7.1.1's grammar: what hyper takes behind a size
/// and the grammar does not have, and not what both take or both refuse.
#[test]
fn a_size_line_outside_the_grammar_is_found_by_its_bytes() {
    for line in ["\r\n", " ;e\r\n", ";e\r\n", "\t;a = b ; c=\"d\\\"\u{e9}\"\r\n", ";a;b=c\r\n", ";!#$%&'*+-.^_`|~=x\r\n"] {
        assert!(!outside_the_grammar(line.as_bytes()), "{line:?}");
    }
    for line in [" \r\n", ";\r\n", ";bad[=x\r\n", ";\0ext\r\n", ";a \r\n", ";a=\r\n", ";a=\"b\r\n", ";;a\r\n", ";a=b;\r\n"] {
        assert!(outside_the_grammar(line.as_bytes()), "{line:?}");
    }
    // Hyper refuses these too.
    for line in [" x\r\n", "\n", ";a\rb\r\n", "x\r\n"] {
        assert!(!outside_the_grammar(line.as_bytes()), "{line:?}");
    }
    assert_eq!(refused_body(b"5 \r\nhello\r\n0\r\n\r\n", |_| {}), Some(CHUNK_LINE));
    assert_eq!(refused_body(b"5\r\nhello\r\n0\r\na: b\n\r\n", |_| {}), Some(BARE_LF));
    assert_eq!(refused_body(b"5;a=\"b c\"\r\nhello\r\n0\r\n\r\n", |_| {}), None);
}

/// The listed class is of the head that was refused, not of the stream: a refusal counts as one
/// of a head that reaches the limit only when the bytes from where the first unanswered request
/// begins are as many as the limit, however long the requests answered before it were.
#[test]
fn the_listed_class_is_of_the_head_that_was_refused() {
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let post = "POST /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nhello";
    let chunks =
        "POST /read HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5;ext=1\r\nhello\r\nA\r\n0123456789\r\n0\r\nx-t: 1\r\n\r\n";
    let long = format!("GET / HTTP/1.1\r\nhost: localhost\r\nx-long: {}\r\n", "v".repeat(700));
    let before = [get, post, chunks, "\r\n\r\nGET /none HTTP/1.1\nhost: localhost\n\n"].concat();
    // Where each request begins, by what is before it.
    for (answered, from) in [(0, 0), (1, get.len()), (2, get.len() + post.len()), (3, get.len() + post.len() + chunks.len())] {
        assert_eq!(unanswered_from(before.as_bytes(), answered), Some(from), "behind {answered} requests");
    }
    assert_eq!(unanswered_from(before.as_bytes(), 4), Some(before.len()));
    // Not behind more requests than were sent whole, and not past a body that is not all there.
    assert_eq!(unanswered_from(before.as_bytes(), 5), None);
    assert_eq!(unanswered_from(&post.as_bytes()[..post.len() - 1], 1), None);
    assert_eq!(unanswered_from(&chunks.as_bytes()[..chunks.len() - 2], 1), None);
    assert_eq!(unanswered_from(b"GET / HTTP/1.1\r\ncontent-length: five\r\n\r\n", 1), None);

    let app = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\ndate: -\r\n\r\nhi";
    let refusal = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let outcome = |answered: usize| Outcome {
        before: Sent::from(&*(app.repeat(answered) + refusal)),
        closed: true,
        after: Sent::default(),
        closed_after: true,
    };
    // A head of the limit's length, alone and behind answered requests: reaches the limit.
    assert_eq!(refused_head_reaches(long.as_bytes(), &outcome(0), 700), Some(long.as_bytes()));
    assert_eq!(refused_head_reaches(format!("{}{long}", get.repeat(3)).as_bytes(), &outcome(3), 700), Some(long.as_bytes()));
    // A short head refused behind requests that are long together: not of it, though the stream
    // is longer than the limit. (The gate took this for a head that reaches the limit, before.)
    let short = format!("{}GET / HTTP/1.1\r\nhost : localhost\r\n\r\n", get.repeat(30));
    assert!(short.len() > 700);
    assert!(refused_head_reaches(short.as_bytes(), &outcome(30), 700).is_none());
    // Nor a head a byte short of the limit, nor one where the requests before it cannot be told.
    assert!(refused_head_reaches(&long.as_bytes()[..699], &outcome(0), 700).is_none());
    assert!(refused_head_reaches(long.as_bytes(), &outcome(1), 700).is_none());
    // Nor a short head that is whole, refused with requests behind it that are long together:
    // the bytes from where it begins are as many as the limit, and it ends among the first of
    // them. (The gate took this too for a head that reaches the limit, by counting to the end of
    // everything sent.) So with a bare LF for a line end, and behind answered requests.
    let whole = format!("GET / HTTP/1.1\r\nhost : x\r\n\r\n{}", get.repeat(30));
    assert!(whole.len() > 700 + 28);
    assert!(refused_head_reaches(whole.as_bytes(), &outcome(0), 700).is_none());
    assert!(refused_head_reaches(whole.replace("\r\n", "\n").as_bytes(), &outcome(0), 700).is_none());
    assert!(refused_head_reaches(format!("{get}{post}{whole}").as_bytes(), &outcome(2), 700).is_none());
    // A head that ends just past the limit reaches it, and so does one behind empty lines, which
    // end no head.
    let ends_past = format!("GET / HTTP/1.1\r\nhost: localhost\r\nx-long: {}\r\n\r\n{get}", "v".repeat(656));
    assert_eq!(find(ends_past.as_bytes(), b"\r\n\r\n"), Some(697));
    assert!(refused_head_reaches(ends_past.as_bytes(), &outcome(0), 700).is_some());
    assert!(refused_head_reaches(ends_past.replacen('v', "", 1).as_bytes(), &outcome(0), 700).is_none());
    assert!(refused_head_reaches(format!("\r\n\r\n\n{long}").as_bytes(), &outcome(0), 700).is_some());
}

/// A run that stops finishing streams fails by the clock, though its own thread never sees time
/// pass: here a run whose next stream never comes.
#[test]
fn a_run_that_hangs_fails_by_the_clock() {
    let hangs = std::iter::repeat_with(|| -> usize {
        loop {
            std::thread::park();
        }
    });
    let watching = std::panic::catch_unwind(|| watched(SEED, bases, vec![hangs], Duration::from_millis(300)));
    let message = watching.err().and_then(|panic| panic.downcast::<String>().ok()).expect("the run fails");
    assert!(message.contains("a server hangs"), "{message}");
}

#[test]
fn a_snapshot_inside_a_date_does_not_change_the_bytes_before_a_refusal() {
    let answer = |date: &str| {
        format!(
            "HTTP/1.1 200 OK\r\ncontent-length: 2\r\ndate: {date}\r\n\r\nhi\
                 HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\n\r\n"
        )
    };
    let hyper = answer("Thu, 26 Nov 2026 08:02:43 GMT");
    let own = answer("Thu, 26 Nov 2026 08:02:44 GMT");
    let cut = find(own.as_bytes(), b" GMT").unwrap();
    let theirs = capture(cut, hyper.as_bytes(), false, true);
    let ours = capture(cut, own.as_bytes(), false, true);
    assert_eq!(judge(&theirs, &ours, false, None), Verdict::Same, "{theirs:?} against {ours:?}");
    assert!(ours.before.0.ends_with(b"date: -"));
    assert!(ours.after.0.starts_with(b"\r\n\r\nhiHTTP/1.1 400 "));
    let later = capture(cut + b" GMT\r\n".len(), own.as_bytes(), false, true);
    assert!(matches!(judge(&ours, &later, false, None), Verdict::Unlisted(_)), "the line ending arrived in another phase");
    // Without the rest of a Date line it is not known to be a Date value; keep it byte for byte.
    let stopped = capture(cut, &own.as_bytes()[..cut], true, true);
    assert_eq!(stopped.before.0, own.as_bytes()[..cut]);
    assert!(stopped.after.0.is_empty());
}

/// Both snapshots are dateless at every byte, and keep the first byte of each replacement
/// and every unmasked byte in its own phase.
#[test]
fn what_is_sent_behind_loses_its_dates_wherever_it_begins() {
    let answer = |date: &str| format!("HTTP/1.1 200 OK\r\ncontent-length: 2\r\ndate: {date}\r\n\r\nhi");
    let (one, other) = (answer("Thu, 26 Nov 2026 08:02:43 GMT"), answer("Thu, 26 Nov 2026 08:02:44 GMT"));
    let (all, others) = (one.repeat(3), other.repeat(3));
    let want = answer("-").repeat(3);
    let start = find(all.as_bytes(), b"Thu, ").unwrap();
    let removed = one.len() - answer("-").len();
    for cut in 0..=all.len() {
        let (ours, theirs) = (capture(cut, all.as_bytes(), false, true), capture(cut, others.as_bytes(), false, true));
        assert_eq!(ours, theirs, "cut at {cut}");
        let dropped = (0..3).map(|i| cut.saturating_sub(i * one.len() + start + 1).min(removed)).sum::<usize>();
        let (before, after) = want.as_bytes().split_at(cut - dropped);
        assert_eq!((ours.before.0.as_slice(), ours.after.0.as_slice()), (before, after), "cut at {cut}");
    }
}

/// A connection whose handler left a body unread is kept by hyper only if one more read finishes
/// the body, so in a stream longer than hyper's reads, where the body ends decides whether the
/// request behind it is answered or the connection closed. hyper reads 8,192 bytes, then 16,384,
/// counted from the stream's start. Corten's connection reads a body its handler dropped as far
/// as 24,576 bytes (as many as those two reads) past what it had read when the body was dropped:
/// here the read that brought the request's head, its first, of 2,560 bytes. So where the body
/// ends past hyper's second read, by no more than Corten's first read is long, the request
/// behind it is answered by Corten and not by the reference; and where the requests before
/// it are longer than hyper's first read, hyper's connection has read further by the time it
/// meets the body (each read that fills doubles the next), and keeps a connection Corten's
/// closes. That is the one difference in what a connection with an unread body of one piece does
/// next, fixed here at its edges for the first and well inside it for the second: nothing is
/// answered twice or out of order, and the bytes before the cut are the same.
#[tokio::test(start_paused = true)]
async fn a_long_unread_body_is_cut_where_hypers_reads_end() {
    const READS: usize = 8_192 + 16_384;
    // Where Corten's connection gives up: as far past its first read.
    const PASSED: usize = crate::h1::FIRST + READS;
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let behind = "GET /json HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    // A stream of `gets` requests, then one whose body ends `ends` bytes from where it begins,
    // then one more.
    let stream = |gets: usize, ends: usize| {
        let head = |length: usize| format!("POST /unread HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}\r\n\r\n");
        let length = ends - head(10_000).len();
        assert_eq!(head(length).len() + length, ends, "a length of five digits");
        let bytes = [get.repeat(gets).as_bytes(), head(length).as_bytes(), &vec![b'x'; length], behind.as_bytes()].concat();
        Stream { index: 0, writes: vec![bytes], closes: false, pipe: WIDE }
    };
    let (hyper, own) = (serve(false, 32 * 1024), serve(true, 32 * 1024));
    // How many requests come before the one with the body, where its body ends, and whether each
    // answers the request behind it (it kept the connection).
    let before = 10 * get.len();
    let cases = [
        (10, READS - before, true, true),
        (10, READS - before + 1, false, true),
        (10, PASSED - before, false, true),
        (10, PASSED - before + 1, false, false),
        // The head of the request with the body is cut by hyper's first read, so its own
        // connection has made a second by then and its third is of 32 KiB.
        (8_192 / get.len(), 30_000, true, true),
        (8_192 / get.len(), 40_000, true, false),
    ];
    for (gets, ends, hypers, owns) in cases {
        let stream = stream(gets, ends);
        let (theirs, ours) = (exchange(&hyper, &stream).await, exchange(&own, &stream).await);
        let statuses = |outcome: &Outcome| answers(&outcome.before.0).iter().map(|answer| answer.status).collect::<Vec<_>>();
        let what = format!("behind {gets} requests, a body that ends at {ends}");
        assert_eq!(statuses(&theirs), vec![200; gets + 1 + usize::from(hypers)], "hyper's, {what}");
        assert_eq!(statuses(&ours), vec![200; gets + 1 + usize::from(owns)], "own, {what}");
        assert!(theirs.closed && ours.closed, "{what}: {} and {}", theirs.closed, ours.closed);
        let (short, long) = if hypers { (&ours, &theirs) } else { (&theirs, &ours) };
        assert!(long.before.0.starts_with(&short.before.0), "{what}: the bytes before the cut differ");
        assert_eq!(hypers == owns, theirs == ours, "{what}");
    }
}

/// hyper's outcome for a stream with its client's side left open: what the half-close class holds
/// Corten's connection to behind the client's half-close.
async fn open_replay(connect: &tokio::sync::mpsc::UnboundedSender<DuplexStream>, stream: &Stream) -> Outcome {
    exchange(connect, &Stream { closes: false, ..stream.clone() }).await
}

/// A request whose handler answers without reading its body (a `POST` to `/wait`, 405), sent
/// whole in one write behind three others, by a client that closes its side behind it: the
/// gate's stream 40809 of seed 20261124, with its `Upgrade` lines renamed. hyper had all of it
/// in its first read, of 8,192 bytes, read the body ahead of the handler to its end, found the
/// client's end behind it and answers the request nothing. Where the request is longer than
/// hyper's first read, hyper had read part of the body ahead and answers. Corten's connection
/// answers it wherever its reads ended: the request is whole, and a half-close does not say
/// the client wants no answer (RFC 9112, section 9.6). What it sends is what hyper sends a client
/// that stays, byte for byte.
#[tokio::test(start_paused = true)]
async fn a_body_dropped_whole_behind_its_clients_half_close_is_answered_wherever_hyper_read_it() {
    let stream = |pad: usize, length: usize| {
        let sent = format!(
            "POST /json HTTP/1.1\r\nx-a: {}\r\nHost: localhost\r\n\r\n\
             DELETE /echo HTTP/1.1\r\nx-up: websocket\r\nhost: localhost\r\nuser-agent: fuzz/1\r\n\r\n\
             GET /held HTTP/1.1\r\nx-up: echo\r\nhost: localhost\r\n\r\n\
             POST /wait HTTP/1.1\r\nhost: localhost\r\nX-UPPER: Y\r\ncontent-length: {length}\r\n\r\n{}",
            "p".repeat(pad),
            payload(length)
        );
        Stream { index: 0, writes: vec![sent.into_bytes()], closes: true, pipe: WIDE }
    };
    // The app's limit for a head, how long the first request's line is and the body, and whether
    // hyper answers the request with the body.
    let cases = [
        (700, 1, 559, false),
        (32 * 1024, 1, 559, false),
        // The body across Corten's first read, and across its reads held to the limit.
        (32 * 1024, 2_000, 559, false),
        (700, 1, 5_000, false),
        (32 * 1024, 1, 7_800, false),
        // Longer than hyper's first read.
        (32 * 1024, 1, 9_000, true),
        (32 * 1024, 1, 20_000, true),
        // Pushed past it by the first request.
        (32 * 1024, 5_000, 4_000, true),
        (32 * 1024, 7_700, 559, true),
    ];
    for (limit, pad, length, hypers) in cases {
        let stream = stream(pad, length);
        let (hyper, own) = (serve(false, limit), serve(true, limit));
        let (theirs, ours) = (exchange(&hyper, &stream).await, exchange(&own, &stream).await);
        let statuses = |outcome: &Outcome| all(outcome).iter().map(|answer| answer.status).collect::<Vec<_>>();
        let answered = |answers: bool| [405, 200, 200].into_iter().chain(answers.then_some(405)).collect::<Vec<_>>();
        let what = format!("a limit of {limit}, a line of {pad} bytes before, a body of {length}");
        assert_eq!(statuses(&theirs), answered(hypers), "hyper's, {what}");
        assert_eq!(statuses(&ours), answered(true), "own, {what}");
        assert!(theirs.closed && ours.closed, "{what}");
        if hypers {
            assert_eq!(theirs, ours, "{what}");
        } else {
            let replay = open_replay(&hyper, &stream).await;
            assert!(
                half_close_held(&stream.bytes(), &theirs, &replay, &ours, stream.index),
                "{what}: {ours:?} and hyper's without the half-close {replay:?}"
            );
        }
    }
}

/// An answer with nothing to write behind its head (to a `HEAD`, a 304, an empty body), to a
/// request whose handler dropped a body that ended in the piece hyper read ahead of it, from a
/// client that closed its side behind the body: the gate's streams 59355, 180563 and 230152 of
/// seed 20261124 at `c39d881dd`, each reduced to the request that differed and what it needs
/// before it. hyper had read the body to its end, found the client's end behind it and answers
/// the request nothing. Corten's connection answers each request that came whole, and sends
/// what hyper sends a client that stays, byte for byte, up to the request that client sends
/// behind; a client that stays is answered alike by both.
#[tokio::test(start_paused = true)]
async fn an_answer_without_a_body_is_sent_to_a_client_that_closed_its_side_behind_a_body_hyper_read_to_its_end() {
    let held = "host: localhost\r\ntransfer-encoding: chunked\r\n";
    let wait = "GET /wait HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let empty = format!("GET /empty HTTP/1.1\r\nhost: localhost\r\ncontent-length: 888\r\n\r\n{}", payload(888));
    // The stream, head limit, interim answer, and final statuses for a half-closed client and
    // for one that stays to send the follow-up request.
    let cases = [
        // 230152: the handler takes the body's one chunk and holds the rest, and hyper reads its
        // last chunk ahead meanwhile.
        (format!("HEAD /held HTTP/1.1\r\n{held}\r\n5\r\nhello\r\n0\r\n\r\n"), 32 * 1024, false, &[][..], &[200, 200][..]),
        (
            format!("GET /held HTTP/1.1\r\n{held}if-none-match: *\r\n\r\n5\r\nhello\r\n0\r\n\r\n"),
            32 * 1024,
            false,
            &[],
            &[304, 200],
        ),
        // 180563: the same behind a `100 Continue`, which both send.
        (
            format!("HEAD /held HTTP/1.1\r\n{held}expect: 100-continue\r\n\r\n5\r\nhello\r\n0\r\n\r\n"),
            700,
            true,
            &[],
            &[200, 200],
        ),
        // 59355: a handler that reads none of a body that came whole with what was sent before
        // it, its first piece cut by a read held to the limit; behind a request that waits, so
        // the client's end is known by then.
        (format!("{wait}{empty}"), 700, false, &[200], &[200, 200, 200]),
    ];
    for (sent, limit, expects, closed, open) in cases {
        let (hyper, own) = (serve(false, limit), serve(true, limit));
        let stream = |closes: bool| Stream { index: 0, writes: vec![sent.clone().into_bytes()], closes, pipe: WIDE };
        let statuses = |outcome: &Outcome| all(outcome).iter().map(|answer| answer.status).collect::<Vec<_>>();
        let what = format!("{sent:?} at a limit of {limit}");
        // A client that stays: alike, the last answer to the request it sent behind.
        let (stays, ours) = (exchange(&hyper, &stream(false)).await, exchange(&own, &stream(false)).await);
        assert_eq!(statuses(&stays), open, "hyper's, {what}");
        assert_eq!(stays, ours, "{what}");
        // One that closes its side: hyper answers less, own each request that came whole.
        let (theirs, ours) = (exchange(&hyper, &stream(true)).await, exchange(&own, &stream(true)).await);
        assert_eq!(statuses(&theirs), closed, "hyper's, {what}, closed behind");
        assert_eq!(statuses(&ours), &open[..open.len() - 1], "own, {what}, closed behind");
        assert!(
            half_close_held(sent.as_bytes(), &theirs, &stays, &ours, 0),
            "{what}: {ours:?} and hyper's to a client that stays {stays:?}"
        );
        if expects {
            assert_eq!(theirs.before.0, CONTINUE, "hyper did not send 100 Continue as expected, {what}: {theirs:?}");
        }
    }
}

/// Empty lines before a head, dropped by Corten's connection as they come, are still as hyper
/// holds them. hyper looks for the end of a head it found unfinished from three bytes before
/// where it stopped, the empty lines it holds included, and parses only when it finds one: so
/// a wrong line behind empty lines that came in a read of their own (or behind a CR that ended
/// one) is refused by both when an end comes, and at once where two of the lines make one.
/// And they are bytes unread: a client that closes its side behind them while an answer waits
/// for it to read is answered by both. The first five are cut from streams 50751, 134674, 52464,
/// 118363 (its lone CR between two reads) and 179831 of the gate's seed, which differed so.
#[tokio::test(start_paused = true)]
async fn empty_lines_dropped_before_a_head_are_looked_through_as_hyper_holds_them() {
    let get = "GET /empty HTTP/1.1\r\nexpect:\r\nx-a: a\tb\r\nhost: localhost\r\ncookie: a=b; c=d\r\n\r\n";
    let held = format!("{get}GET /held HTTP/1.1\r\nhost: localhost\r\n\r\n\r\n");
    // The writes, the pipe, whether the client closes its side behind them, and the last status.
    let cases: [(&[&str], usize, bool, u16); 10] = [
        (&["\r", "\ncontent-length: 5\r\nhost:localhost\r\nx-a: a\tb\r\nDELETE /json HTTP/1.1\r\nhello"], WIDE, false, 400),
        (&["\r\n", "cookie: a=b; ", "c=d\r\nX-UPPER: Y\r\nHOST: LOCALHOST:80\r\nGET /seen HTTP/1.0\r\n"], WIDE, false, 400),
        (&["\r\n", "connection: x-a\r\nExpect: 100-Continue\r\n", " // H", "TTP/1.1\r\n"], WIDE, false, 400),
        (
            &[
                "PUT /read HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nhello\r",
                "\nPURGE /unread HTTP/1.10\r\nx-a: 1\r\n",
            ],
            WIDE,
            false,
            400,
        ),
        (&[&held], 512, true, 200),
        // Lines in reads of their own that make an end in hyper's look (an LF and another line
        // behind it) before a wrong line, one across a CR that waited for its LF.
        (&["\r\n\r", "\nGET /a b HTTP/1.1\r\n"], WIDE, false, 400),
        (&["\n", "\n", "GET /a b HTTP/1.1\r\n"], WIDE, false, 400),
        (&["\r\n", "\r\n", "GET /a b HTTP/1.1\r\n"], WIDE, false, 400),
        (&["\r\n\r\n", "\r", "\nGET /a b HTTP/1.1\r\n"], WIDE, false, 400),
        // And ones it has looked past.
        (&["\r\n\r\n\r\nG", "ET /a b HTTP/1.1\r\n"], WIDE, false, 400),
    ];
    let (hyper, own) = (serve(false, 32 * 1024), serve(true, 32 * 1024));
    for (writes, pipe, closes, last) in cases {
        let stream = Stream { index: 0, writes: writes.iter().map(|write| write.as_bytes().to_vec()).collect(), closes, pipe };
        let (theirs, ours) = (exchange(&hyper, &stream).await, exchange(&own, &stream).await);
        assert_eq!(theirs, ours, "{writes:?} over a pipe of {pipe}, closed behind: {closes}");
        assert_eq!(all(&ours).last().map(|answer| answer.status), Some(last), "{writes:?}: {ours:?}");
    }
}

/// An answer that waits for its client to read it is sent whole by Corten's connection to a
/// client that closes its side and goes on reading, and cut by hyper's: hyper looks for the
/// client's end each time its task is woken while a request is being answered and nothing the
/// client sent is unread, before it writes any more, and gives up the request when it finds it.
/// Corten's connection does not look while it answers (RFC 9112, section 9.6: the client may still
/// read), so the client has what a client that stays has: an answer of a known length, a
/// stream, a stream that waits for its next piece, and an answer short enough that its
/// connection has gone on to wait for the next request. hyper's client gets what the pipe held
/// by then and no more, whether its end comes with the room it made by reading or a moment later.
/// The gate's own clients read all the time, so no stream of it has this.
#[tokio::test(start_paused = true)]
async fn an_answer_that_waits_for_its_client_is_sent_whole_after_its_half_close_where_hyper_cuts_it() {
    const PIPE: usize = 4_096;
    const READ: usize = 2_000;
    static PIECE: [u8; 20 * 1024] = [b'p'; 20 * 1024];
    let app = || {
        let pieces =
            |count: usize| futures_util::stream::iter((0..count).map(|_| Ok::<_, std::io::Error>(Bytes::from_static(&PIECE))));
        // Its second piece comes long after a client of this test has closed its side.
        let drip = move || async move {
            let later = async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                Ok::<_, std::io::Error>(Bytes::from_static(&PIECE))
            };
            Body::from_stream(futures_util::StreamExt::chain(pieces(1), futures_util::stream::once(later)))
        };
        let table = Table::new()
            .route("/whole", get(|| async { vec![b'w'; 1 << 20] }))
            .route("/stream", get(move || async move { Body::from_stream(pieces(52)) }))
            .route("/drip", get(drip))
            .route("/short", get(|| async { vec![b's'; 10 * 1024] }));
        App::new(Routes::from(table))
    };
    let (hyper, own) = (serve_app(app(), false, 32 * 1024), serve_app(app(), true, 32 * 1024));
    // What a client receives that reads `READ` bytes and then, if it does not stay, closes its
    // side, at once or a moment later, and reads to the end. `asks`: its request asks for the
    // connection to be closed behind the answer, which a client that stays always does.
    type Connect = tokio::sync::mpsc::UnboundedSender<DuplexStream>;
    let receive = |connect: &Connect, path: &str, stays: bool, asks: bool, later: bool| {
        let (mut client, server) = tokio::io::duplex(PIPE);
        connect.send(server).expect("the server is listening");
        let close = if stays || asks { "connection: close\r\n" } else { "" };
        let request = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n{close}\r\n");
        async move {
            client.write_all(request.as_bytes()).await.unwrap();
            let mut first = vec![0u8; READ];
            client.read_exact(&mut first).await.unwrap();
            if later {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            if !stays {
                client.shutdown().await.unwrap();
            }
            let mut rest = Vec::new();
            client.read_to_end(&mut rest).await.unwrap();
            READ + rest.len()
        }
    };
    let paths = [("/whole", 1 << 20), ("/stream", 52 * PIECE.len()), ("/drip", 2 * PIECE.len()), ("/short", 10 * 1024)];
    for (path, least) in paths {
        let (theirs, whole) = (receive(&hyper, path, true, true, false).await, receive(&own, path, true, true, false).await);
        assert!(theirs > least && whole == theirs, "{path}, a client that stays: {whole} bytes and hyper's {theirs}");
        for (asks, later) in [(false, false), (false, true), (true, false), (true, true)] {
            let theirs = receive(&hyper, path, false, asks, later).await;
            let ours = receive(&own, path, false, asks, later).await;
            let when = if later { "a moment later" } else { "at once" };
            let name = format!("{path}, the client's end {when}, asks to close: {asks}");
            assert!((PIPE..=PIPE + READ).contains(&theirs), "{name}: {theirs} bytes from hyper");
            // Without `connection: close` its answer does not say it closes.
            let said = if asks { 0 } else { "connection: close\r\n".len() };
            assert_eq!(ours + said, whole, "{name}: bytes sent by own, and to a client that stays");
        }
    }
}

/// A request that comes with its client's end behind it (the client sent it and closed its side
/// before the server read either) is answered by Corten's connection and not by hyper's: hyper
/// looks at the socket each time it has read a head with nothing behind it, and answers nothing
/// more to a client that has closed its side by then. Corten's connection answers every request
/// that came whole, as a client that stays is answered, byte for byte, and closes behind the
/// last. The gate's own clients close a moment after they send, so it meets this where a
/// handler's wait ends as its client closes; here the client's end is in the pipe with the
/// request before the server is given the connection.
#[tokio::test(start_paused = true)]
async fn a_request_that_comes_with_its_clients_end_is_answered_by_corten_and_not_by_hyper() {
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n");
    let (hyper, own) = (serve(false, 32 * 1024), serve(true, 32 * 1024));
    // What a client sends before it closes its side, and how many of its requests hyper answers.
    let cases = [
        ("one request", get("/"), 1, 0),
        ("three requests", get("/").repeat(3), 3, 2),
        ("one whose handler waits", get("/wait"), 1, 0),
        ("one behind one whose handler waits", format!("{}{}", get("/wait"), get("/")), 2, 1),
    ];
    let receive = |connect: &tokio::sync::mpsc::UnboundedSender<DuplexStream>, sent: String, closes: bool| {
        let (mut client, server) = tokio::io::duplex(WIDE);
        connect.send(server).expect("the server is listening");
        async move {
            client.write_all(sent.as_bytes()).await.unwrap();
            if closes {
                client.shutdown().await.unwrap();
            }
            let mut all = Vec::new();
            client.read_to_end(&mut all).await.unwrap();
            all
        }
    };
    for (name, sent, requests, hypers) in cases {
        let statuses = |all: &[u8]| answers(all).iter().map(|answer| answer.status).collect::<Vec<_>>();
        let theirs = receive(&hyper, sent.clone(), true).await;
        assert_eq!(statuses(&theirs), vec![200; hypers], "hyper's, {name}: {:?}", String::from_utf8_lossy(&theirs));
        let ours = receive(&own, sent.clone(), true).await;
        assert_eq!(statuses(&ours), vec![200; requests], "own, {name}: {:?}", String::from_utf8_lossy(&ours));
        // hyper's to a client that stays and asks it to close behind one more request.
        let stays = receive(&hyper, format!("{sent}GET / HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n"), false).await;
        assert_eq!(statuses(&stays), vec![200; requests + 1], "hyper's to a client that stays, {name}");
        let (ours, stays) = (undated(&ours), undated(&stays));
        assert!(stays.starts_with(&ours) && undated(&theirs).len() < ours.len(), "{name}");
    }
}

/// A piece of an answer's body that is ready when its connection's task is next polled is
/// written by Corten's connection to a client that has closed its side by then, and the rest of
/// the answer behind it, where hyper's writes none of it: hyper reads before it writes each time
/// its task is woken with an answer unfinished. Corten's connection does not look while it
/// answers, so a client whose end comes as the answer streams has all of it, as one whose end
/// comes behind the answer has from hyper. The pieces come 50 ms apart, over a pipe wide enough
/// that no write waits.
#[tokio::test(start_paused = true)]
async fn a_bodys_piece_that_is_ready_with_its_clients_end_is_sent_by_corten_and_not_by_hyper() {
    static PIECE: [u8; 20 * 1024] = [b'p'; 20 * 1024];
    let app = || {
        let later = || async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            Ok::<_, std::io::Error>(Bytes::from_static(&PIECE))
        };
        let first = || futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"first"))]);
        // `first`, and a piece 50 ms later.
        let two = move || async move {
            Body::from_stream(futures_util::StreamExt::chain(first(), futures_util::stream::once(later())))
        };
        // And one more, 50 ms after that.
        let three = move || async move {
            let second = futures_util::StreamExt::chain(first(), futures_util::stream::once(later()));
            Body::from_stream(futures_util::StreamExt::chain(second, futures_util::stream::once(later())))
        };
        App::new(Routes::from(Table::new().route("/two", get(two)).route("/three", get(three))))
    };
    let (hyper, own) = (serve_app(app(), false, 32 * 1024), serve_app(app(), true, 32 * 1024));
    // How many bytes a client receives that closes its side `wait` ms after it sent its request
    // and reads to the end.
    type Connect = tokio::sync::mpsc::UnboundedSender<DuplexStream>;
    let receive = |connect: &Connect, path: &str, wait: u64| {
        let (mut client, server) = tokio::io::duplex(WIDE);
        connect.send(server).expect("the server is listening");
        let request = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n");
        async move {
            client.write_all(request.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(wait)).await;
            client.shutdown().await.unwrap();
            let mut all = Vec::new();
            client.read_to_end(&mut all).await.unwrap();
            all.len()
        }
    };
    // When the client closes its side, and how many of the body's 20 KiB pieces hyper sends it.
    let cases = [
        ("/two", 49, 0),
        ("/two", 50, 0),
        ("/two", 51, 1),
        ("/three", 50, 0),
        ("/three", 51, 1),
        ("/three", 99, 1),
        ("/three", 100, 1),
        ("/three", 101, 2),
    ];
    for (path, wait, pieces) in cases {
        let (theirs, ours) = (receive(&hyper, path, wait).await, receive(&own, path, wait).await);
        assert_eq!(theirs / PIECE.len(), pieces, "{path}, the client's end at {wait} ms: {theirs} bytes from hyper");
        // hyper's, to a client whose end comes once the answer is whole.
        let whole = receive(&hyper, path, 500).await;
        assert_eq!(ours, whole, "{path}, the client's end at {wait} ms: bytes sent by own, and the whole answer");
    }
}

/// An answer that waits for its client to read it when shutdown begins is finished by Corten's
/// connection for a client that closes its side and reads, and cut by hyper's: hyper goes on
/// looking for the client's end while it drains, and Corten's connection sends what is unsent
/// before it closes, without a look. An answer short enough that its connection has gone on to
/// wait for the next request, and one that has not. A client that stays and reads has all of it
/// from both; one that closes its side, after shutdown began, before, or in the same turn of the
/// server (in either order), has what the pipe held from hyper and all of it from Corten.
#[tokio::test(start_paused = true)]
async fn an_answer_that_waits_when_shutdown_begins_is_finished_by_corten_for_a_client_that_closes_its_side() {
    let app = || {
        let table = Table::new()
            .route("/short", get(|| async { vec![b's'; 3_000] }))
            .route("/long", get(|| async { vec![b'l'; 10 * 1024] }));
        App::new(Routes::from(table))
    };
    let moment = || tokio::time::sleep(Duration::from_millis(5));
    // Whether the client closes its side, whether it does before shutdown begins, and whether
    // the server's tasks run between the two.
    let sequences = [
        ("the client stays", false, false, true),
        ("shutdown, then the client's end", true, false, true),
        ("the client's end, then shutdown", true, true, true),
        ("shutdown and the client's end at once", true, false, false),
        ("the client's end and shutdown at once", true, true, false),
    ];
    for (path, pipe, whole) in [("/short", 1_024, 3_000), ("/long", 4_096, 10 * 1024)] {
        let mut stays = None;
        for (name, leaves, first, apart) in sequences {
            let mut got = Vec::new();
            for own in [false, true] {
                let (connect, accepted) = tokio::sync::mpsc::unbounded_channel();
                let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
                let served = app().test_connection(own).max_request_head(32 * 1024);
                let server = tokio::spawn(crate::app::run(vec![Piped(accepted)], crate::app::plain, served, async {
                    let _ = stopped.await;
                }));
                let (mut client, io) = tokio::io::duplex(pipe);
                connect.send(io).expect("the server is listening");
                client.write_all(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes()).await.unwrap();
                moment().await;
                if leaves && first {
                    client.shutdown().await.unwrap();
                    if apart {
                        moment().await;
                    }
                }
                stop.send(()).unwrap();
                if apart {
                    moment().await;
                }
                if leaves && !first {
                    client.shutdown().await.unwrap();
                }
                moment().await;
                let mut all = Vec::new();
                client.read_to_end(&mut all).await.unwrap();
                tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
                got.push(all.len());
            }
            if leaves {
                assert_eq!(got[0], pipe, "{path}, {name}: hyper's connection sent what the pipe held");
                assert_eq!(Some(got[1]), stays, "{path}, {name}: bytes sent by own, and to a client that stays");
            } else {
                assert_eq!(got[1], got[0], "{path}, {name}: bytes sent, and hyper's");
                assert!(got[0] > whole, "{path}, {name}: {} bytes from hyper's connection", got[0]);
                stays = Some(got[1]);
            }
        }
    }
}

/// The answers to a client that pipelines, closes its side and reads late wait for it to read
/// them, on both connections. A client pipelines requests whose first answer is longer than the
/// pipe holds, closes its side and reads nothing for a second. hyper's connection has begun none
/// but the first, whose flush waits with the requests behind it unread, and it answers every one
/// but the last, whose head it reads with the client's end behind it. Corten's connection answers
/// every request, since each came whole, and closes behind the last. Neither drops the
/// connection when the client's end comes: when the client reads at last it has hyper's answers
/// whole, from both, and the last from Corten's. (How long either waits is the send timeout's
/// to say, as for any write that waits:
/// `tests::h1::a_client_that_pipelines_and_reads_nothing_is_closed_at_the_send_timeout`.)
#[tokio::test(start_paused = true)]
async fn the_answers_to_a_client_that_closes_its_side_and_reads_late_wait_for_it_on_both_connections() {
    const PIPE: usize = 1_024;
    const SHORT: usize = 3_000;
    let app = || {
        let table = Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/short", get(|| async { vec![b's'; SHORT] }))
            .route("/mid", get(|| async { vec![b'm'; 30 * 1024] }));
        App::new(Routes::from(table))
    };
    let (hyper, own) = (serve_app(app(), false, 32 * 1024), serve_app(app(), true, 32 * 1024));
    for paths in [vec!["/short", "/"], vec!["/short", "/short", "/"], vec!["/short", "/mid"], vec!["/mid", "/short", "/"]] {
        let sent: String = paths.iter().map(|path| format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n")).collect();
        let mut got = Vec::new();
        for (which, connect, answered) in [("hyper's", &hyper, paths.len() - 1), ("own", &own, paths.len())] {
            let (mut client, server) = tokio::io::duplex(PIPE);
            connect.send(server).expect("the server is listening");
            client.write_all(sent.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(5)).await;
            client.shutdown().await.unwrap();
            tokio::time::sleep(Duration::from_secs(1)).await;
            let mut all = Vec::new();
            client.read_to_end(&mut all).await.unwrap();
            let statuses = answers(&all).iter().map(|answer| answer.status).collect::<Vec<_>>();
            assert_eq!(statuses, vec![200; answered], "{which}, {paths:?}: {} bytes", all.len());
            assert!(all.len() > SHORT, "{which}, {paths:?}: {} bytes, where the pipe holds {PIPE}", all.len());
            got.push(undated(&all));
        }
        assert!(got[1].starts_with(&got[0]) && got[1].len() > got[0].len(), "{paths:?}");
    }
}

/// How many handlers each connection runs for a client that sends requests and reads nothing,
/// which is where the two differ most in what an app is asked to do: hyper's flushes each
/// answer before it reads the next request, so it runs one handler beyond what the socket
/// takes. Over a pipe that holds 64 bytes, not enough for a single answer, Corten's stops
/// after 16 handlers whether the handler waits or not and whether the requests come together
/// or one every 10 ms. The app's answer is small enough for the count to bind before the
/// buffer's byte limit. Requests with bodies count too, including in a mixed pipeline, which
/// resumes when the client reads.
#[tokio::test(start_paused = true)]
async fn handlers_run_ahead_of_a_client_that_reads_nothing_on_cortens_connection_and_not_on_hypers() {
    const PIPE: usize = 64;
    const GET: &[u8] = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    const POST: &[u8] = b"POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: 5\r\n\r\nhello";
    for (first, second) in [(GET, GET), (POST, POST), (POST, GET)] {
        for waits in [false, true] {
            for together in [true, false] {
                let name = format!(
                    "bodies on first: {}, second: {}, the handler waits: {waits}, requests together: {together}",
                    first == POST,
                    second == POST
                );
                let mut ahead = Vec::new();
                let mut single_answers = Vec::new();
                for own in [false, true] {
                    let ran = Arc::new(AtomicUsize::new(0));
                    let handler = {
                        let ran = ran.clone();
                        move |body: Bytes| {
                            let ran = ran.clone();
                            async move {
                                let index = ran.fetch_add(1, SeqCst);
                                let request = [first, second][index % 2];
                                let expected: &[u8] = if request == POST { b"hello" } else { b"" };
                                assert_eq!(body.as_ref(), expected, "the handler has its request's body");
                                if waits {
                                    tokio::time::sleep(Duration::from_millis(1)).await;
                                }
                                "hi"
                            }
                        }
                    };
                    let table = Table::new().route("/", crate::router::any(handler));
                    let connect = serve_app(App::new(Routes::from(table)), own, 32 * 1024);
                    // The complete answer to one request, before the pipeline fills the pipe.
                    let (mut alone, server) = tokio::io::duplex(1 << 20);
                    connect.send(server).expect("the server is listening");
                    alone.write_all(first).await.unwrap();
                    tokio::time::sleep(QUIET).await;
                    let mut answer = [0; 8 * 1024];
                    let each = tokio::time::timeout(QUIET, alone.read(&mut answer)).await.unwrap().unwrap();
                    let answer = &answer[..each];
                    let mut headers = [httparse::EMPTY_HEADER; 100];
                    let mut response = httparse::Response::new(&mut headers);
                    let end = response_head(answer, &mut response).expect("a complete answer head");
                    assert_eq!(response.code, Some(200), "{name}");
                    assert_eq!(&answer[end..], b"hi", "{name}");
                    let mut lengths = response.headers.iter().filter(|field| field.name.eq_ignore_ascii_case("content-length"));
                    assert_eq!(lengths.next().map(|field| field.value), Some(&b"2"[..]), "{name}");
                    assert!(lengths.next().is_none(), "{name}: one content length");
                    assert!(!response.headers.iter().any(|field| field.name.eq_ignore_ascii_case("transfer-encoding")), "{name}");
                    let answer = Sent(undated(answer));
                    drop(alone);
                    ran.store(0, SeqCst);
                    let (client, server) = tokio::io::duplex(PIPE);
                    connect.send(server).expect("the server is listening");
                    let (mut reads, mut writes) = tokio::io::split(client);
                    let writer = tokio::spawn(async move {
                        for request in [first, second].into_iter().cycle().take(400) {
                            if writes.write_all(request).await.is_err() {
                                break;
                            }
                            if !together {
                                tokio::time::sleep(Duration::from_millis(10)).await;
                            }
                        }
                        // The client stays: it has not closed its side.
                        std::future::pending::<()>().await;
                    });
                    tokio::time::sleep(Duration::from_secs(8)).await;
                    ahead.push((each, ran.load(SeqCst)));
                    if own && first != second {
                        let mut replies = vec![0; 17 * each];
                        tokio::time::timeout(Duration::from_secs(2), reads.read_exact(&mut replies))
                            .await
                            .expect("the mixed pipeline resumes when the client reads")
                            .unwrap();
                        for (index, reply) in replies.chunks_exact(each).enumerate() {
                            assert_eq!(Sent(undated(reply)), answer, "{name}: mixed pipeline reply {}", index + 1);
                        }
                        assert!(ran.load(SeqCst) > 16, "{name}");
                    }
                    single_answers.push(answer);
                    writer.abort();
                    assert!(writer.await.unwrap_err().is_cancelled());
                    drop(reads);
                }
                assert_eq!(single_answers[0], single_answers[1], "{name}: one answer from each connection");
                // The build's features say which headers the app sends, so the length can vary.
                assert!(ahead[0].0 == ahead[1].0 && (600..=800).contains(&ahead[0].0), "{name}: {ahead:?}");
                assert!(ahead[0].0 > PIPE && ahead[0].0 * 16 < crate::h1::FLUSH_AT, "{name}: {ahead:?}");
                println!(
                    "{name}: an answer of {} bytes, {} handler on hyper's connection, {} on Corten's",
                    ahead[0].0, ahead[0].1, ahead[1].1
                );
                assert_eq!((ahead[0].1, ahead[1].1), (1, 16), "{name}");
            }
        }
    }
}

/// A CONNECT success changes the meaning of the very next byte. A refusal closes instead.
#[tokio::test(start_paused = true)]
async fn both_connections_tunnel_at_the_same_byte_and_close_a_refusal() {
    use crate::http::IntoResponse;
    const EARLY: &[u8] = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n\0";
    let mut runs = Vec::new();
    for (own, strict) in [(false, false), (true, false), (true, true)] {
        let app = app().strict_pipelining(strict).connect(|mut req| async move {
            if !req.headers().contains_key("proxy-authorization") {
                return (StatusCode::PROXY_AUTHENTICATION_REQUIRED, "credentials needed").into_response();
            }
            let mut res = crate::upgrade::tunnel(&mut req, |mut io, _| async move {
                let mut buf = vec![0; EARLY.len() + 1];
                io.read_exact(&mut buf).await.unwrap();
                io.write_all(&buf).await.unwrap();
            })
            .unwrap();
            res.headers_mut().insert(header::CONTENT_LENGTH, http::HeaderValue::from_static("7"));
            res.headers_mut().insert(header::TRANSFER_ENCODING, http::HeaderValue::from_static("chunked"));
            res
        });
        let server = serve_app(app, own, 32768);
        let (mut io, peer) = tokio::io::duplex(16384);
        server.send(peer).unwrap();
        let wire = tokio::time::timeout(Duration::from_secs(5), async {
            io.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n").await.unwrap();
            let mut refused = Vec::new();
            io.read_to_end(&mut refused).await.unwrap();
            assert!(refused.starts_with(b"HTTP/1.1 407 ") && refused.ends_with(b"credentials needed"));
            let (mut io, peer) = tokio::io::duplex(16384);
            server.send(peer).unwrap();
            io.write_all(&[
                b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n".as_slice(),
                b"CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\nproxy-authorization: fixture\r\ncontent-length: 0\r\nconnection: upgrade\r\nupgrade: echo\r\n\r\n",
                EARLY,
            ].concat()).await.unwrap();
            let mut earlier = Vec::new();
            while !earlier.ends_with(b"\r\n\r\nhi") {
                earlier.push(io.read_u8().await.unwrap());
            }
            assert!(earlier.starts_with(b"HTTP/1.1 200 "));
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(io.read_u8().await.unwrap());
            }
            let text = String::from_utf8_lossy(&head).to_ascii_lowercase();
            assert!(
                text.starts_with("http/1.1 200 ") && !text.contains("content-length:") && !text.contains("transfer-encoding:"),
                "{text}"
            );
            io.write_all(b"!").await.unwrap();
            let mut echo = Vec::new();
            io.read_to_end(&mut echo).await.unwrap();
            assert_eq!(echo, [EARLY, b"!"].concat());
            (undated(&refused), undated(&head), echo)
        })
        .await
        .expect("both handshakes and the echo complete");
        runs.push(wire);
    }
    assert_eq!(runs[0], runs[1]);
    assert_eq!(runs[0], runs[2]);
}

/// Compare a real upgrade in both modes, including an interactive continue and every split
/// around the request's ending. Only filter Date in the two HTTP heads. The bytes that follow
/// deliberately include a look-alike head and date; they and the callback's observations are
/// compared without normalization, and this exchange sends no subsequent HTTP sentinel.
#[tokio::test(start_paused = true)]
async fn both_connections_switch_at_the_same_byte_after_a_read_body() {
    const REQUEST: &[u8] = b"GET /switch HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: echo\r\ncontent-length: 4\r\nexpect: 100-continue\r\n\r\n";
    const OPAQUE: &[u8] = b"\0HTTP/1.1 200 OK\r\ndate: not a date\r\n\r\nopaque";
    const LATE: &[u8] = b"more bytes";
    async fn read_head(client: &mut DuplexStream) -> Vec<u8> {
        let mut out = Vec::new();
        while !out.ends_with(b"\r\n\r\n") {
            out.push(client.read_u8().await.unwrap());
        }
        out
    }
    let mut modes = Vec::new();
    for own in [false, true] {
        let (seen, mut saw) = tokio::sync::mpsc::unbounded_channel();
        let route = get(move |upgrade: crate::upgrade::Upgrade, body: Bytes| {
            let seen = seen.clone();
            async move {
                upgrade.switch(::http::HeaderMap::new(), move |mut stream, _| async move {
                    let mut opaque = Vec::new();
                    stream.read_to_end(&mut opaque).await.unwrap();
                    seen.send((body, opaque.clone())).unwrap();
                    stream.write_all(&opaque).await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }
        });
        let app = App::new(Routes::from(Table::new().route("/switch", route)));
        let connect = serve_app(app, own, 32 * 1024);
        let send = [b"body".as_slice(), OPAQUE].concat();
        let mut actual = Vec::new();
        for cut in 0..=REQUEST.len() + send.len() {
            let (mut client, server) = tokio::io::duplex(64);
            connect.send(server).unwrap();
            let dialogue = async {
                let first = cut.min(REQUEST.len());
                client.write_all(&REQUEST[..first]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(1)).await;
                client.write_all(&REQUEST[first..]).await.unwrap();
                let interim = read_head(&mut client).await;
                assert_eq!(interim, b"HTTP/1.1 100 Continue\r\n\r\n");
                let second = cut.saturating_sub(REQUEST.len());
                client.write_all(&send[..second]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(1)).await;
                client.write_all(&send[second..]).await.unwrap();
                let switching = read_head(&mut client).await;
                assert!(switching.starts_with(b"HTTP/1.1 101 "));
                client.write_all(LATE).await.unwrap();
                client.shutdown().await.unwrap();
                let mut output = Vec::new();
                client.read_to_end(&mut output).await.unwrap();
                let expected = [OPAQUE, LATE].concat();
                assert_eq!(output, expected);
                let seen = saw.recv().await.unwrap();
                assert_eq!((&seen.0[..], &seen.1[..]), (b"body".as_slice(), expected.as_slice()));
                assert!(saw.try_recv().is_err());
                (undated(&switching), output, seen)
            };
            actual.push(
                tokio::time::timeout(Duration::from_secs(10), dialogue).await.unwrap_or_else(|_| panic!("own={own}, cut={cut}")),
            );
        }
        modes.push(actual);
    }
    assert_eq!(modes[0], modes[1]);
}

/// An `Upgrade` line on an ordinary request leaves hyper with an uncommitted upgrade. It can
/// then drop the unsent part of a later parser refusal when it hands the socket off instead of
/// flushing it. Corten keeps speaking HTTP and flushes that refusal in full.
#[tokio::test(start_paused = true)]
async fn a_refusal_after_an_unused_upgrade_is_whole_on_the_own_connection() {
    let get = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";
    let switch = "HEAD /drip HTTP/1.1\r\nupgrade: websocket\r\nhost: localhost\r\n\r\n";
    let wrong = "PUT http://other.example/ \r\nhost: localhost\r\nx-a: 1\r\r\n\r\n";
    let bodies = "PUT /read HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n0\r\nx-t: 1\r\n\r\n\
                  POST /read HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n\
                  b;a\r\n012345689ab\r\n4\r\n0123\r\n2\r\n01\r\n6\r\n012345\r\nC\r\n012345689abc\r\nC\r\n012345689abc\r\n0\r\n\r\n";
    let (hyper, own) = (serve(false, 700), serve(true, 700));
    let whole = |outcome: &Outcome| outcome.before.0.ends_with(b"content-length: 0\r\ndate: -\r\n\r\n");
    for (name, before, has_bodies) in [
        ("no request before", "", false),
        ("two without bodies", &*format!("{get}{get}"), false),
        ("two with bodies", bodies, true),
    ] {
        let mut cut = 0;
        let mut saw_dated_cut = false;
        for pipe in (64..1200).step_by(3) {
            let bytes = format!("{before}{switch}{wrong}").into_bytes();
            let stream = Stream { index: 0, writes: vec![bytes], closes: false, pipe };
            let (theirs, date) = exchange_capturing(&hyper, &stream, capture_refusal).await.outcome;
            let ours = exchange(&own, &stream).await;
            assert!(theirs.closed && ours.closed, "{name}, a pipe of {pipe}: hyper's {theirs:?}\nown: {ours:?}");
            assert!(whole(&ours), "{name}, a pipe of {pipe}: {ours:?}");
            if has_bodies {
                assert!(find(&ours.before.0, b"read 47").is_some(), "a pipe of {pipe}: {ours:?}");
            }
            if whole(&theirs) {
                assert_eq!(theirs, ours, "{name}, a pipe of {pipe}");
            } else {
                cut += 1;
                saw_dated_cut |= date.is_some();
                assert!(
                    fixed_refusal_starts_with(&ours.before.0, &theirs.before.0, date),
                    "{name}, a pipe of {pipe}: hyper's {theirs:?}\nown: {ours:?}"
                );
            }
        }
        println!("{name}: hyper's refusal cut short at {cut} of 379 sizes of pipe; the own connection sent it whole");
        assert!(cut > 0, "{name}: hyper's connection sent its refusal whole at every size");
        assert!(has_bodies || saw_dated_cut, "{name}: hyper never cut a refusal inside a corroborated Date");
    }
}

fn canonical_refusal_date(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|date| httpdate::parse_http_date(date).ok())
        .is_some_and(|date| httpdate::fmt_http_date(date).as_bytes() == bytes)
}

/// Only the Date at the end of this exact refusal can differ with the clock. A complete
/// canonical value is sufficient even when the writer ticked since its previous response.
/// For an incomplete value require that writer's preceding complete Date. Keep the cut
/// length: stopping one byte later is a real difference.
fn cut_refusal_date(wire: &[u8]) -> Option<usize> {
    let last = wire.windows(9).rposition(|s| s == b"HTTP/1.1 ")?;
    let (earlier, refusal) = wire.split_at(last);
    let tail = refusal.strip_prefix(b"HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: ")?;
    if let Some((value, end)) = tail.split_at_checked(29) {
        return (matches!(end, b"" | b"\r") && canonical_refusal_date(value)).then_some(tail.len());
    }
    if tail.is_empty() {
        return None;
    }
    // Only a field of the preceding complete head can witness the date; never its body.
    let prev = &earlier[earlier.windows(9).rposition(|s| s == b"HTTP/1.1 ")?..];
    let head = &prev[..find(prev, b"\r\n\r\n")? + 2];
    let at = find(head, b"\r\ndate: ")? + 8;
    let date = head.get(at..at + 31)?;
    (date.ends_with(b"\r\n") && canonical_refusal_date(&date[..29]) && date.starts_with(tail)).then_some(tail.len())
}

fn capture_refusal(cut: usize, wire: &[u8], closed: bool, closed_after: bool) -> (Outcome, Option<usize>) {
    let date = if closed && closed_after && cut == wire.len() { cut_refusal_date(wire) } else { None };
    (capture(cut, wire, closed, closed_after), date)
}

/// Only mask a cut through the refusal's Date if `capture_refusal` corroborated it.
fn fixed_refusal_starts_with(whole: &[u8], cut: &[u8], date: Option<usize>) -> bool {
    match refusal_prefix(cut) {
        Some(Cow::Borrowed(prefix)) => whole.starts_with(prefix),
        Some(Cow::Owned(prefix)) => date.is_some() && whole.starts_with(&prefix),
        None => false,
    }
}

#[test]
fn a_fixed_refusal_prefix_only_masks_a_corroborated_date_cut() {
    let first = "Mon, 30 Nov 2026 18:52:52 GMT";
    let wire = |tail: &str| {
        format!("HTTP/1.1 200 OK\r\ndate: {first}\r\n\r\nHTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: {tail}")
    };
    let whole = undated(wire("Mon, 30 Nov 2026 18:52:53 GMT\r\n\r\n").as_bytes());
    let compares = |tail| {
        let cut = wire(tail);
        let (cut, date) = capture_refusal(cut.len(), cut.as_bytes(), true, true);
        fixed_refusal_starts_with(&whole, &cut.before.0, date)
    };
    assert!(compares(""), "a cut before the value needs no masking");
    assert!(compares("Mon, 30"), "the same writer's preceding Date corroborates the cut");
    assert!(compares("Mon, 30 Nov 2026 18:52:53 GMT\r"), "a canonical complete value needs no preceding witness");
    assert!(!compares("Mon, 99"), "the right shape is not a witness");
    assert!(!compares("Mon, 29"), "the cut must match the writer's preceding Date");
    assert!(!compares("-"), "a raw dash is not a normalized Date");
}

fn same_dated_cut(a: &Outcome, a_date: Option<usize>, b: &Outcome, b_date: Option<usize>) -> bool {
    a_date.zip(b_date).is_some_and(|(n, m)| n == m && a.before.0[..a.before.0.len() - n] == b.before.0[..b.before.0.len() - m])
}

#[test]
fn only_equal_cuts_inside_each_writers_own_date_compare_alike() {
    let wire = |witness, cut: &str| {
        format!("HTTP/1.1 200 OK\r\ndate: {witness}\r\n\r\nHTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: {cut}")
    };
    let first = "Mon, 30 Nov 2026 18:52:52 GMT";
    let next = "Mon, 30 Nov 2026 18:52:53 GMT";
    let a = wire(first, &first[..27]);
    let b = wire(next, &next[..27]);
    let (original, x) = capture_refusal(a.len(), a.as_bytes(), true, true);
    let compare = |s: &str, cut, closed, after| {
        let (candidate, y) = capture_refusal(cut, s.as_bytes(), closed, after);
        same_dated_cut(&original, x, &candidate, y)
    };
    assert_ne!(original, capture(b.len(), b.as_bytes(), true, true));
    assert!(compare(&b, b.len(), true, true));
    for different in [
        wire(next, &next[..26]),
        wire(first, &next[..27]),
        b.replace("0\r\ndate:", "1\r\ndate:"),
        b.replace("400 Bad Request", "404 Not Found"),
        b.replace("connection: close", "connection: keep-alive"),
        b.replacen("OK\r\ndate:", "OK\r\n\r\ndate:", 1),
    ] {
        assert!(!compare(&different, different.len(), true, true));
    }
    assert!(!compare(&b, b.len() - 1, true, true));
    assert!(!compare(&b, b.len(), false, true));
    assert!(!compare(&b, b.len(), true, false));
}

#[test]
fn equal_cuts_after_a_complete_refusal_date_survive_a_clock_tick() {
    let first = "Mon, 30 Nov 2026 18:52:52 GMT";
    let next = "Mon, 30 Nov 2026 18:52:53 GMT";
    let wire = |tail: &str| {
        format!("HTTP/1.1 200 OK\r\ndate: {first}\r\n\r\nHTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: {tail}")
    };
    for end in ["", "\r"] {
        let left = wire(&format!("{first}{end}"));
        let right = wire(&format!("{next}{end}"));
        let (original, x) = capture_refusal(left.len(), left.as_bytes(), true, true);
        let compare = |candidate: &str, closed| {
            let (reply, y) = capture_refusal(candidate.len(), candidate.as_bytes(), closed, true);
            same_dated_cut(&original, x, &reply, y)
        };
        assert!(compare(&right, true), "the complete date is its own witness");
        assert!(!compare(&right, false));
        assert!(!compare(&wire(&next[..28]), true));
        assert!(!compare(&wire(&next.replace("Mon", "Sun")), true));
        assert!(!compare(&wire(&format!("{next}!")), true));
        assert!(!compare(&right.replace("content-length: 0", "content-length: 1"), true));
    }
    let capture = |wire: &str| capture_refusal(wire.len(), wire.as_bytes(), true, true);
    let (original, x) = capture(&wire(first));
    let (longer, y) = capture(&wire(&format!("{next}\r")));
    assert_eq!((x, y), (Some(29), Some(30)));
    assert!(!same_dated_cut(&original, x, &longer, y));
    let (changed, y) = capture(&wire(next).replacen("200 OK", "202 OK", 1));
    assert_eq!(y, x);
    assert!(!same_dated_cut(&original, x, &changed, y));
    let partial = wire(&next[..28]);
    assert_eq!(cut_refusal_date(partial.as_bytes()), None, "a partial value still needs an earlier witness");
}
