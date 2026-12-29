//! [`Body`]: the bytes of a request or a response, as they arrive or are sent.

use std::{
    borrow::Cow,
    fmt,
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use futures_util::{Stream, TryStream};
use http_body::{Frame, SizeHint};

use crate::assets::PendingMatch;
use crate::security::PolicyIndex;
use crate::upgrade::TunnelCommit;

/// Why a body could not be read or sent: the connection broke, or the stream it came from failed.
pub(crate) type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A body as it is sent or read: a request's, which a handler that takes the whole request reads
/// ([`crate::extract::bytes_up_to`]), a response's, which a middleware's
/// [`crate::http::Response`] holds, and what a [`crate::Relay`] passes on from another
/// server (`Body::from_stream(..)`). An empty body holds nothing; any other is boxed once.
///
/// It is two words, as a `Response<Body>` is moved through every stage: a wider body takes the
/// response past the size a move is copied inline at, and each move becomes a call.
pub struct Body(Option<Pin<Box<dyn Piece>>>);

/// A boxed body, which can hand over the bytes it holds whole without reading them.
pub(crate) trait Piece: http_body::Body<Data = Bytes, Error = BoxError> + Send + 'static {
    fn for_head(self: Pin<Box<Self>>) -> Body {
        if self.size_hint().exact().is_some() {
            Body::piece(Head::<true, false>)
        } else {
            Body::piece(Head::<false, false>)
        }
    }

    fn stream_state(&self) -> StreamState {
        if self.size_hint().exact().is_some() {
            StreamState::Sized
        } else {
            StreamState::Open
        }
    }

    #[cfg(test)]
    fn read_fields(&self) -> Option<&crate::app::ReadFields> {
        None
    }

    /// The rest of the body in its box. Only request reads include complete incoming frames.
    fn whole_mut(self: Pin<&mut Self>, _include_received: bool) -> Option<&mut Bytes> {
        None
    }

    /// The remaining bytes, if they are held whole.
    fn held(&self) -> Option<&Bytes> {
        None
    }

    /// Whether these are the bytes Corten's JSON writer wrote, whole, for a type that promises one
    /// well-formed value ([`Body::json`]). A body a middleware made or wrapped says no, so a route
    /// tool's call parses it.
    #[cfg(feature = "agent")]
    fn json_well_formed(&self) -> bool {
        false
    }

    fn take_asset_match(self: Pin<&mut Self>) -> Option<Box<PendingMatch>> {
        None
    }

    /// Only a plain outgoing whole body has room for its head's policy, and only once. Any other is
    /// put beside one ([`Body::keep_policy`]).
    fn defer_policy(self: Pin<&mut Self>, _policy: PolicyIndex) -> bool {
        false
    }

    /// Whether this body has its head's policy: the one it took, or else `policy`, if it has room.
    fn keep_policy(self: Pin<&mut Self>, _policy: PolicyIndex) -> bool {
        false
    }

    /// Only a body that took its head's settled policy has one to vary.
    #[cfg(feature = "compress-rust")]
    fn vary_policy(self: Pin<&mut Self>) -> Option<PolicyIndex> {
        None
    }

    fn tunnel_commit(&self) -> Option<&TunnelCommit> {
        None
    }

    fn is_ends_with_client(&self) -> bool {
        false
    }

    fn framing(&self) -> Framing<'_> {
        ordinary(self, None)
    }
}

/// The framing of a body by what it says of itself, with the policy its head is owed.
#[inline]
fn ordinary(body: &(impl http_body::Body + ?Sized), policy: Option<PolicyIndex>) -> Framing<'static> {
    use crate::h1::head::Known;
    let known =
        if body.is_end_stream() { Known::Nothing } else { body.size_hint().exact().map_or(Known::Unknown, Known::Exactly) };
    Framing::Ordinary(known, policy)
}

/// The body supplies its framing and any deferred response fields in one virtual call.
pub(crate) enum Framing<'a> {
    Ordinary(crate::h1::head::Known, Option<PolicyIndex>),
    Planned(&'a Planned),
    RelayedHead,
}

/// The content was discarded, not handed over as held bytes. The first router already put
/// an exact length in the headers if allowed. Neither kind of empty marker needs an allocation.
struct Head<const EXACT: bool, const RELAYED: bool>;

#[derive(PartialEq, Eq)]
pub(crate) enum StreamState {
    Sized,
    Open,
    /// No stated representation size, but there are no frames left to watch or encode.
    Discarded,
}

impl<const EXACT: bool, const RELAYED: bool> http_body::Body for Head<EXACT, RELAYED> {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        Poll::Ready(None)
    }

    fn is_end_stream(&self) -> bool {
        true
    }

    fn size_hint(&self) -> SizeHint {
        if EXACT {
            SizeHint::with_exact(0)
        } else {
            SizeHint::default()
        }
    }
}

impl<const EXACT: bool, const RELAYED: bool> Piece for Head<EXACT, RELAYED> {
    fn stream_state(&self) -> StreamState {
        if EXACT {
            StreamState::Sized
        } else {
            StreamState::Discarded
        }
    }

    fn for_head(self: Pin<Box<Self>>) -> Body {
        Body::piece(Head::<EXACT, true>)
    }

    fn framing(&self) -> Framing<'_> {
        if RELAYED {
            Framing::RelayedHead
        } else {
            Framing::Ordinary(crate::h1::head::Known::Nothing, None)
        }
    }
}

/// The whole body, sent as one piece.
pub(crate) struct Whole<const RECEIVED: bool, M = ()>(Bytes, M);

impl<const RECEIVED: bool, M: Unpin> http_body::Body for Whole<RECEIVED, M> {
    type Data = Bytes;
    type Error = BoxError;

    #[inline]
    fn poll_frame(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let bytes = &mut self.get_mut().0;
        Poll::Ready((!bytes.is_empty()).then(|| Ok(Frame::data(std::mem::take(bytes)))))
    }

    #[inline]
    fn is_end_stream(&self) -> bool {
        self.0.is_empty()
    }

    #[inline]
    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.0.len() as u64)
    }
}

impl Piece for Whole<true> {
    fn for_head(self: Pin<Box<Self>>) -> Body {
        Body::piece(Head::<true, false>)
    }

    fn whole_mut(self: Pin<&mut Self>, include_received: bool) -> Option<&mut Bytes> {
        include_received.then_some(&mut self.get_mut().0)
    }
}

/// What a whole outgoing body says of its bytes: nothing, or that they are JSON Corten wrote for a
/// tool's call ([`Body::json`]).
trait Says: Send + Unpin + 'static {
    /// The bytes may be anyone's from here on.
    #[inline]
    fn unsay(&mut self) {}

    #[cfg(feature = "agent")]
    fn json_well_formed(&self) -> bool {
        false
    }
}

impl Says for () {}

/// One well-formed JSON value, until its bytes are handed out to change.
#[cfg(feature = "agent")]
struct WellFormed(bool);

#[cfg(feature = "agent")]
impl Says for WellFormed {
    #[inline]
    fn unsay(&mut self) {
        self.0 = false;
    }

    fn json_well_formed(&self) -> bool {
        self.0
    }
}

/// What a whole outgoing body holds beside its bytes.
struct Beside<S> {
    /// The policy its head is owed, if it took one.
    policy: Option<PolicyIndex>,
    says: S,
}

impl<S: Says> Piece for Whole<false, Beside<S>> {
    fn defer_policy(self: Pin<&mut Self>, policy: PolicyIndex) -> bool {
        let slot = &mut self.get_mut().1.policy;
        if slot.is_some() {
            return false;
        }
        *slot = Some(policy);
        true
    }

    fn keep_policy(self: Pin<&mut Self>, policy: PolicyIndex) -> bool {
        self.get_mut().1.policy.get_or_insert(policy);
        true
    }

    #[cfg(feature = "compress-rust")]
    fn vary_policy(self: Pin<&mut Self>) -> Option<PolicyIndex> {
        let slot = &mut self.get_mut().1.policy;
        *slot = slot.map(PolicyIndex::varied);
        *slot
    }

    fn for_head(self: Pin<Box<Self>>) -> Body {
        Body::empty()
    }

    fn whole_mut(self: Pin<&mut Self>, _include_received: bool) -> Option<&mut Bytes> {
        let this = self.get_mut();
        this.1.says.unsay();
        Some(&mut this.0)
    }

    fn held(&self) -> Option<&Bytes> {
        Some(&self.0)
    }

    fn framing(&self) -> Framing<'_> {
        use crate::h1::head::Known;
        let known = if self.0.is_empty() { Known::Nothing } else { Known::Exactly(self.0.len() as u64) };
        Framing::Ordinary(known, self.1.policy)
    }

    /// Not once its bytes were read from it: what is left is no value.
    #[cfg(feature = "agent")]
    fn json_well_formed(&self) -> bool {
        !self.0.is_empty() && self.1.says.json_well_formed()
    }
}

/// A body in place of the one that took its head's policy, with that policy: one with no room of
/// its own for it, such as a coded event stream ([`Body::keep_policy`]). Only its framing differs
/// from the body's: it is an ordinary one's, whatever the body is.
struct Carried {
    body: Body,
    policy: PolicyIndex,
}

impl http_body::Body for Carried {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        Pin::new(&mut self.get_mut().body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

impl Piece for Carried {
    fn keep_policy(self: Pin<&mut Self>, _policy: PolicyIndex) -> bool {
        true
    }

    fn stream_state(&self) -> StreamState {
        self.body.stream_state()
    }

    fn whole_mut(self: Pin<&mut Self>, include_received: bool) -> Option<&mut Bytes> {
        self.get_mut().body.0.as_mut()?.as_mut().whole_mut(include_received)
    }

    fn held(&self) -> Option<&Bytes> {
        self.body.held()
    }

    fn is_ends_with_client(&self) -> bool {
        self.body.is_ends_with_client()
    }

    fn framing(&self) -> Framing<'_> {
        ordinary(self, Some(self.policy))
    }
}

impl Piece for Whole<false, Option<Box<PendingMatch>>> {
    fn for_head(self: Pin<Box<Self>>) -> Body {
        Body::empty()
    }

    fn whole_mut(self: Pin<&mut Self>, _include_received: bool) -> Option<&mut Bytes> {
        Some(&mut self.get_mut().0)
    }

    fn held(&self) -> Option<&Bytes> {
        Some(&self.0)
    }

    fn take_asset_match(self: Pin<&mut Self>) -> Option<Box<PendingMatch>> {
        self.get_mut().1.take()
    }
}

impl Piece for Whole<false, TunnelCommit> {
    fn held(&self) -> Option<&Bytes> {
        Some(&self.0)
    }

    fn tunnel_commit(&self) -> Option<&TunnelCommit> {
        Some(&self.1)
    }
}

/// A planned answer's body ([`crate::app::ReadOutput::finish`]): its bytes, with the fixed fields
/// its head is written from.
pub(crate) struct Planned {
    content: Content,
    fields: crate::app::ReadFields,
}

/// A planned answer's bytes as its handler made them. A `String` or a `Vec<u8>` with room to
/// spare is kept as it is, not made `Bytes`, which for such a vector allocates a count of its
/// own: Corten's connection copies an answer that fits its buffer behind its head from here
/// (`h1::Conn::planned_content`) and never needs one. A frame or compression makes it `Bytes`.
pub(crate) enum Content {
    Shared(Bytes),
    Owned(Vec<u8>),
}

impl Content {
    #[inline]
    fn as_slice(&self) -> &[u8] {
        match self {
            Content::Shared(bytes) => bytes,
            Content::Owned(vec) => vec,
        }
    }

    /// The bytes as `Bytes`, the content left empty: for a frame, or for a stage that replaces
    /// them (compression).
    #[inline]
    fn shared(&mut self) -> &mut Bytes {
        if let Content::Owned(vec) = self {
            *self = Content::Shared(Bytes::from(std::mem::take(vec)));
        }
        match self {
            Content::Shared(bytes) => bytes,
            Content::Owned(_) => unreachable!("made shared above"),
        }
    }
}

impl From<&'static str> for Content {
    #[inline]
    fn from(text: &'static str) -> Self {
        Content::Shared(Bytes::from_static(text.as_bytes()))
    }
}

impl From<Vec<u8>> for Content {
    #[inline]
    fn from(vec: Vec<u8>) -> Self {
        Content::Owned(vec)
    }
}

impl From<String> for Content {
    #[inline]
    fn from(text: String) -> Self {
        Content::Owned(text.into_bytes())
    }
}

impl Planned {
    pub(crate) fn write(&self, out: crate::h1::head::Output<'_>) -> crate::h1::head::Written {
        out.planned(&self.fields, self.content.as_slice().len() as u64)
    }

    /// The bytes, which Corten's connection copies behind the head where they are short.
    #[inline]
    pub(crate) fn content(&self) -> &[u8] {
        self.content.as_slice()
    }

    /// Whether the handler's vector is still held as it was made, not made `Bytes`.
    #[cfg(all(test, feature = "json", feature = "compress-rust"))]
    pub(crate) fn kept_vector(&self) -> bool {
        matches!(self.content, Content::Owned(_))
    }
}

impl http_body::Body for Planned {
    type Data = Bytes;
    type Error = BoxError;

    #[inline]
    fn poll_frame(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let content = &mut self.get_mut().content;
        Poll::Ready((!content.as_slice().is_empty()).then(|| Ok(Frame::data(std::mem::take(content.shared())))))
    }

    #[inline]
    fn is_end_stream(&self) -> bool {
        self.content.as_slice().is_empty()
    }

    #[inline]
    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.content.as_slice().len() as u64)
    }
}

impl Piece for Planned {
    fn whole_mut(self: Pin<&mut Self>, _include_received: bool) -> Option<&mut Bytes> {
        Some(self.get_mut().content.shared())
    }

    fn framing(&self) -> Framing<'_> {
        Framing::Planned(self)
    }

    fn for_head(mut self: Pin<Box<Self>>) -> Body {
        self.content = Content::Shared(Bytes::new());
        Body(Some(self))
    }

    #[cfg(test)]
    fn read_fields(&self) -> Option<&crate::app::ReadFields> {
        Some(&self.fields)
    }
}

impl Body {
    #[inline]
    pub(crate) fn framing(&self) -> Framing<'_> {
        self.0.as_ref().map_or(Framing::Ordinary(crate::h1::head::Known::Nothing, None), |piece| piece.framing())
    }

    pub(crate) fn planned_read(content: Content, fields: crate::app::ReadFields) -> Self {
        Body(Some(Box::pin(Planned { content, fields })))
    }

    #[inline(never)]
    pub(crate) fn empty_for_head(&mut self) {
        if let Some(piece) = self.0.take() {
            *self = piece.for_head();
        }
    }

    pub(crate) fn stream_state(&self) -> StreamState {
        self.0.as_ref().map_or(StreamState::Sized, |piece| piece.stream_state())
    }

    #[cfg(test)]
    pub(crate) fn read_fields(&self) -> Option<&crate::app::ReadFields> {
        self.0.as_ref()?.read_fields()
    }

    /// A body read from `body`, as it comes.
    pub fn new<B>(body: B) -> Self
    where
        B: http_body::Body<Data = Bytes> + Send + 'static,
        B::Error: Into<BoxError>,
    {
        // A body already a `Body` is not boxed again.
        let mut body = Some(body);
        if let Some(own) = (&mut body as &mut dyn std::any::Any).downcast_mut::<Option<Body>>() {
            return own.take().expect("taken once");
        }
        Body(Some(Box::pin(Boxing { body: body.expect("taken once"), _kind: () })))
    }

    /// Mark this body as ending when its client closes its side of the connection.
    ///
    /// It is for a stream that ends only when someone leaves, such as an upstream's event stream
    /// passed through a [`crate::Relay`]. A client that closes looks the same as one that only
    /// finished sending and still reads, so Corten keeps an unmarked body for the second. It drops
    /// a marked one, and with it the upstream request, once the client's FIN is known, everything
    /// produced has been written and the stream has nothing more ready. Request bytes the server
    /// has not read hide a FIN and delay that.
    ///
    /// Do not mark a body that ends by itself: a client still reading it would get a cut answer,
    /// which over HTTP/1.1 breaks off without its last chunk and over HTTP/1.0 looks whole. A body
    /// whose length is known keeps the ordinary rule, marked or not. Mark the body last: one wrapped in another
    /// type afterwards (a middleware's, or an `http_body::Body` given to [`Body::new`]) has no mark.
    ///
    /// ```
    /// use corten::http::Body;
    /// use futures_util::stream;
    ///
    /// let body = Body::from_stream(stream::pending::<Result<Vec<u8>, std::io::Error>>())
    ///     .ends_with_client();
    /// # let _ = body;
    /// ```
    pub fn ends_with_client(self) -> Self {
        if self
            .0
            .as_ref()
            .is_none_or(|body| body.is_end_stream() || body.size_hint().exact().is_some() || body.is_ends_with_client())
        {
            return self;
        }
        Body::piece(Boxing { body: self, _kind: EndsWithClient })
    }

    /// Wrap a feed body for observation or cleanup without losing idle disconnect handling.
    ///
    /// The wrapper must poll the supplied body for events and drop it when the wrapper is dropped.
    /// On Corten's HTTP/1 connection, an open subscription without a declared length ends on
    /// a client FIN once the response has started, the wrapper is pending, and its output has flushed.
    /// Snapshots and finite resync replies keep ordinary HTTP/1 behavior.
    ///
    /// An open subscription made in a request also ends at the stop of the server that accepted
    /// the request's connection, as it ends when the process drains: the stream ends there
    /// without a last event, so its client connects again elsewhere, and what `wrap` made is
    /// dropped there without seeing the feed end, so a last frame it would add is not sent.
    ///
    /// Only use this to wrap the feed, not to substitute an unrelated producer. To replace
    /// the feed, use [`Body::new`] or [`Body::from_stream`] instead.
    #[cfg(feature = "feed")]
    pub fn wrap_feed<B>(feed: corten_feed::FeedBody, wrap: impl FnOnce(corten_feed::FeedBody) -> B) -> Self
    where
        B: http_body::Body<Data = Bytes> + Send + 'static,
        B::Error: Into<BoxError>,
    {
        let live = feed.is_subscription();
        let body = wrap(feed);
        if !live {
            return Self::new(body);
        }
        // Its server's stop is asked for here, once, where the handler makes the stream, as a
        // live stream's is (`crate::live`).
        match crate::task::Finishing::stop_here() {
            Some(stop) => {
                let told = told(stop.clone());
                Body::piece(Boxing { body: AtStop { body, stop, told, waker: None }, _kind: EndsWithClient })
            }
            None => Body::piece(Boxing { body, _kind: EndsWithClient }),
        }
    }

    pub(crate) fn is_ends_with_client(&self) -> bool {
        self.0.as_ref().is_some_and(|body| body.is_ends_with_client())
    }

    pub(crate) fn piece(piece: impl Piece) -> Self {
        Body(Some(Box::pin(piece)))
    }

    /// JSON Corten's writer wrote whole for a `T`. In the answer of a route a tool's call reaches,
    /// the body of a type whose `ToJson` promises a well-formed value (`__well_formed`) says so, and
    /// the call splices it in without a parse; one made any other way, or whose bytes were handed
    /// out to change, is parsed. Every other answer is the body its bytes alone make: the promise
    /// can take a walk of the type's fields, and only a tool's call reads it.
    #[cfg(feature = "json")]
    #[inline]
    pub(crate) fn json<T: crate::json::ToJson>(bytes: impl Into<Bytes>) -> Self {
        #[cfg(feature = "agent")]
        if crate::client::for_tool() && T::__well_formed() {
            return Body::whole(bytes.into(), WellFormed(true));
        }
        Body::whole(bytes.into(), ())
    }

    #[inline]
    fn whole(bytes: Bytes, says: impl Says) -> Self {
        if bytes.is_empty() {
            Body::empty()
        } else {
            Body::piece(Whole::<false, _>(bytes, Beside { policy: None, says }))
        }
    }

    #[cfg(feature = "agent")]
    pub(crate) fn json_well_formed(&self) -> bool {
        self.0.as_ref().is_some_and(|piece| piece.json_well_formed())
    }

    /// A complete incoming frame. If the app returns it as its answer, it is still a received
    /// stream, not an app-created whole answer for `held` or `held_mut`. The tag stage sends the
    /// bytes it read from a body it did not hold in one too ([`crate::cache::tag`]).
    pub(crate) fn received(bytes: Bytes) -> Self {
        Body(Some(Box::pin(Whole::<true>(bytes, ()))))
    }

    /// Take bytes already in memory, including a complete incoming frame. A streamed body is left untouched.
    pub(crate) fn take_request_bytes(&mut self) -> Option<Bytes> {
        match &mut self.0 {
            None => Some(Bytes::new()),
            Some(body) => body.as_mut().whole_mut(true).map(std::mem::take),
        }
    }

    /// An asset still awaiting its conditional check. The route wrapper takes the check
    /// before returning the original bytes to middleware.
    pub(crate) fn conditional_asset(bytes: Bytes, pending: Box<PendingMatch>) -> Self {
        Body(Some(Box::pin(Whole::<false, _>(bytes, Some(pending)))))
    }

    pub(crate) fn take_asset_match(&mut self) -> Option<Box<PendingMatch>> {
        self.0.as_mut()?.as_mut().take_asset_match()
    }

    /// No change to a stream, incoming frame, asset or unboxed empty body.
    pub(crate) fn defer_policy(&mut self, policy: PolicyIndex) -> bool {
        self.0.as_mut().is_some_and(|body| body.as_mut().defer_policy(policy))
    }

    /// Turns the settled policy this body took into the same one with compression's `Vary`
    /// ([`PolicyIndex::varied`]), and returns it. `None` for a body that took none.
    #[cfg(feature = "compress-rust")]
    pub(crate) fn vary_policy(&mut self) -> Option<PolicyIndex> {
        self.0.as_mut()?.as_mut().vary_policy()
    }

    #[cfg(test)]
    pub(crate) fn policy(&self) -> Option<PolicyIndex> {
        match self.framing() {
            Framing::Ordinary(_, policy) => policy,
            Framing::Planned(_) | Framing::RelayedHead => None,
        }
    }

    /// Whatever body this is, its head's policy is with it: the one it took, or `policy`, which a
    /// body it was put in place of took.
    #[inline]
    pub(crate) fn keep_policy(&mut self, policy: PolicyIndex) {
        if !self.0.as_mut().is_some_and(|body| body.as_mut().keep_policy(policy)) {
            self.carry(policy);
        }
    }

    #[cold]
    #[inline(never)]
    fn carry(&mut self, policy: PolicyIndex) {
        *self = Body::piece(Carried { body: std::mem::take(self), policy });
    }

    /// A CONNECT acceptance carries no HTTP content, only the proof for its connection.
    pub(crate) fn tunnel(commit: TunnelCommit) -> Self {
        Body(Some(Box::pin(Whole::<false, _>(Bytes::new(), commit))))
    }

    pub(crate) fn tunnel_commit(&self) -> Option<&TunnelCommit> {
        self.0.as_ref()?.tunnel_commit()
    }

    /// A body with nothing in it.
    pub const fn empty() -> Self {
        Body(None)
    }

    /// No data or pending trailers. A zero byte count alone does not exclude trailers.
    pub(crate) fn is_known_empty(&self) -> bool {
        use http_body::Body as _;
        self.size_hint().exact() == Some(0) && self.is_end_stream()
    }

    /// Borrow the remaining bytes of a whole or empty body without polling it.
    pub(crate) fn held(&self) -> Option<&Bytes> {
        static EMPTY: Bytes = Bytes::new();
        match &self.0 {
            None => Some(&EMPTY),
            Some(body) => body.held(),
        }
    }

    /// The bytes in an existing whole-body box, without polling.
    pub(crate) fn held_mut(&mut self) -> Option<&mut Bytes> {
        self.0.as_mut()?.as_mut().whole_mut(false)
    }

    /// The size in bytes of what its box holds, none for an empty body. A box of a value with no
    /// size is not allocated, so a body whose size here is zero cost no allocation.
    #[cfg(test)]
    pub(crate) fn boxed_size(&self) -> usize {
        self.0.as_ref().map_or(0, |body| std::mem::size_of_val(&**body))
    }

    /// Count frame polls on a nonempty fixture without changing which bytes it holds whole.
    #[cfg(test)]
    pub(crate) fn count_frame_polls(self) -> (Self, impl Fn() -> usize) {
        use std::sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            Arc,
        };

        struct Counted(Pin<Box<dyn Piece>>, Arc<AtomicUsize>);

        impl http_body::Body for Counted {
            type Data = Bytes;
            type Error = BoxError;

            fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
                let this = self.get_mut();
                this.1.fetch_add(1, Relaxed);
                this.0.as_mut().poll_frame(cx)
            }

            fn is_end_stream(&self) -> bool {
                self.0.is_end_stream()
            }

            fn size_hint(&self) -> SizeHint {
                self.0.size_hint()
            }
        }

        impl Piece for Counted {
            fn for_head(self: Pin<Box<Self>>) -> Body {
                let Counted(body, _) = *Pin::into_inner(self);
                body.for_head()
            }

            fn whole_mut(self: Pin<&mut Self>, include_received: bool) -> Option<&mut Bytes> {
                self.get_mut().0.as_mut().whole_mut(include_received)
            }

            fn held(&self) -> Option<&Bytes> {
                self.0.held()
            }
        }

        let polls = Arc::new(AtomicUsize::new(0));
        let body = Self(Some(Box::pin(Counted(self.0.expect("a boxed body fixture"), Arc::clone(&polls)))));
        (body, move || polls.load(Relaxed))
    }

    /// A body sent as `stream` gives each piece; an error ends it, and the connection with it.
    pub fn from_stream<S>(stream: S) -> Self
    where
        S: TryStream + Send + 'static,
        S::Ok: Into<Bytes>,
        S::Error: Into<BoxError>,
    {
        Self::piece(Streamed { stream, _kind: () })
    }

    #[cfg(feature = "compress-rust")]
    pub(crate) fn encoded_head<S: TryStream<Ok = Bytes, Error = BoxError> + Send + 'static>(stream: S) -> Self {
        Self::piece(Streamed { stream, _kind: Head::<false, true> })
    }

    #[cfg(feature = "compress-rust")]
    pub(crate) fn from_encoded_stream<S>(stream: S, ends_with_client: bool) -> Self
    where
        S: TryStream<Ok = Bytes, Error = BoxError> + Send + 'static,
    {
        if ends_with_client {
            Self::piece(Streamed { stream, _kind: EndsWithClient })
        } else {
            Self::from_stream(stream)
        }
    }

    /// The body's pieces as a stream (its trailers, if any, are skipped).
    pub fn into_data_stream(self) -> BodyDataStream {
        BodyDataStream(self)
    }
}

impl Default for Body {
    fn default() -> Self {
        Body::empty()
    }
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => f.write_str("Body(empty)"),
            Some(_) => f.write_str("Body(..)"),
        }
    }
}

impl From<()> for Body {
    fn from(_: ()) -> Self {
        Body::empty()
    }
}

macro_rules! whole {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Body {
            fn from(bytes: $ty) -> Self {
                Body::whole(Bytes::from(bytes), ())
            }
        }
    )*};
}
whole!(Bytes, Vec<u8>, &'static [u8], String, &'static str, Box<[u8]>);

impl From<Box<str>> for Body {
    fn from(text: Box<str>) -> Self {
        Body::from(String::from(text))
    }
}

impl From<Cow<'static, str>> for Body {
    fn from(text: Cow<'static, str>) -> Self {
        match text {
            Cow::Borrowed(text) => Body::from(text),
            Cow::Owned(text) => Body::from(text),
        }
    }
}

impl From<Cow<'static, [u8]>> for Body {
    fn from(bytes: Cow<'static, [u8]>) -> Self {
        match bytes {
            Cow::Borrowed(bytes) => Body::from(bytes),
            Cow::Owned(bytes) => Body::from(bytes),
        }
    }
}

#[cfg(test)]
std::thread_local! {
    // An empty Body has no inner fixture to wrap. The cost probe only polls boxed bodies.
    pub(crate) static EMPTY_FRAME_POLLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = BoxError;

    #[inline]
    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        match &mut self.get_mut().0 {
            None => {
                #[cfg(test)]
                EMPTY_FRAME_POLLS.set(EMPTY_FRAME_POLLS.get() + 1);
                Poll::Ready(None)
            }
            Some(body) => body.as_mut().poll_frame(cx),
        }
    }

    #[inline]
    fn is_end_stream(&self) -> bool {
        self.0.as_ref().is_none_or(|body| body.is_end_stream())
    }

    #[inline]
    fn size_hint(&self) -> SizeHint {
        self.0.as_ref().map_or_else(|| SizeHint::with_exact(0), |body| body.size_hint())
    }
}

pin_project_lite::pin_project! {
    /// A body of another type, its error boxed.
    struct Boxing<B, Kind> {
        #[pin]
        body: B,
        _kind: Kind,
    }
}

impl<B, Kind> http_body::Body for Boxing<B, Kind>
where
    B: http_body::Body<Data = Bytes>,
    B::Error: Into<BoxError>,
{
    type Data = Bytes;
    type Error = BoxError;

    #[inline]
    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        self.project().body.poll_frame(cx).map(|frame| frame.map(|frame| frame.map_err(Into::into)))
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

impl<B> Piece for Boxing<B, ()>
where
    B: http_body::Body<Data = Bytes> + Send + 'static,
    B::Error: Into<BoxError>,
{
}

#[cfg(feature = "feed")]
pin_project_lite::pin_project! {
    /// A feed's open stream, which ends at `stop` as well: the stop of the server that accepted
    /// its connection. The feed itself ends when the process drains, which a stop of a server's
    /// own never is.
    ///
    /// Each poll reads the stop's state (one load, of what is written once, at the stop). The
    /// wait for it is held in place (`told`, the future [`told`] gives, so no allocation is
    /// its own), polled first at the first poll and again only for a different task, as the
    /// feed does with the drain's: polling it takes a lock, shared by the server's streams made
    /// on one thread ([`crate::task::Finishing::stop_here`]), and no patch should pay for
    /// that. The wait is needed where a task other than
    /// the connection's polls the stream; the stream cannot tell which task polls it, as a
    /// body is polled without its request's peer, so it is registered for each.
    struct AtStop<B, W> {
        #[pin]
        body: B,
        stop: crate::Signal,
        #[pin]
        told: W,
        waker: Option<std::task::Waker>,
    }
}

/// The wait of a stream for its server's stop ([`AtStop`]).
#[cfg(feature = "feed")]
async fn told(stop: crate::Signal) -> crate::Abort {
    stop.aborted().await
}

#[cfg(feature = "feed")]
impl<B: http_body::Body<Data = Bytes>, W: std::future::Future> http_body::Body for AtStop<B, W> {
    type Data = Bytes;
    type Error = B::Error;

    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, B::Error>>> {
        let this = self.project();
        if this.stop.is_aborted() {
            return Poll::Ready(None);
        }
        if !this.waker.as_ref().is_some_and(|waker| waker.will_wake(cx.waker())) {
            // A stop between the look above and here is heard by the wait, which looks again.
            if std::future::Future::poll(this.told, cx).is_ready() {
                return Poll::Ready(None);
            }
            *this.waker = Some(cx.waker().clone());
        }
        this.body.poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

struct EndsWithClient;

impl<B> Piece for Boxing<B, EndsWithClient>
where
    B: http_body::Body<Data = Bytes> + Send + 'static,
    B::Error: Into<BoxError>,
{
    fn is_ends_with_client(&self) -> bool {
        true
    }
}

pin_project_lite::pin_project! {
    /// A body made of a stream's pieces.
    struct Streamed<S, Kind> {
        #[pin]
        stream: S,
        _kind: Kind,
    }
}

impl<S, Kind> http_body::Body for Streamed<S, Kind>
where
    S: TryStream,
    S::Ok: Into<Bytes>,
    S::Error: Into<BoxError>,
{
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        self.project()
            .stream
            .try_poll_next(cx)
            .map(|piece| piece.map(|piece| piece.map(|piece| Frame::data(piece.into())).map_err(Into::into)))
    }
}

impl<S> Piece for Streamed<S, ()>
where
    S: TryStream + Send + 'static,
    S::Ok: Into<Bytes>,
    S::Error: Into<BoxError>,
{
}

#[cfg(feature = "compress-rust")]
impl<S> Piece for Streamed<S, EndsWithClient>
where
    S: TryStream<Ok = Bytes, Error = BoxError> + Send + 'static,
{
    fn is_ends_with_client(&self) -> bool {
        true
    }
}

#[cfg(feature = "compress-rust")]
impl<S: TryStream<Ok = Bytes, Error = BoxError> + Send + 'static> Piece for Streamed<S, Head<false, true>> {
    fn for_head(self: Pin<Box<Self>>) -> Body {
        Body::piece(Head::<false, true>)
    }
}

/// A [`Body`]'s pieces as a stream: [`Body::into_data_stream`].
pub struct BodyDataStream(Body);

impl fmt::Debug for BodyDataStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BodyDataStream").field(&self.0).finish()
    }
}

impl Stream for BodyDataStream {
    type Item = Result<Bytes, BoxError>;

    #[inline]
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            match std::task::ready!(http_body::Body::poll_frame(Pin::new(&mut self.0), cx)) {
                Some(Ok(frame)) => match frame.into_data() {
                    Ok(data) => return Poll::Ready(Some(Ok(data))),
                    // A trailer: not part of the data.
                    Err(_) => continue,
                },
                Some(Err(error)) => return Poll::Ready(Some(Err(error))),
                None => return Poll::Ready(None),
            }
        }
    }
}

/// The whole of `body`, for Corten's own reads of a body it made or holds to a limit it chose:
/// `Err` when it is over `max` bytes or could not be read.
pub(crate) async fn to_bytes(body: Body, max: usize) -> Result<Bytes, BoxError> {
    use futures_util::StreamExt;
    let Some(mut inner) = body.0 else { return Ok(Bytes::new()) };
    if let Some(bytes) = inner.as_mut().whole_mut(false) {
        let bytes = std::mem::take(bytes);
        return if bytes.len() > max { Err("length limit exceeded".into()) } else { Ok(bytes) };
    }
    let mut pieces = Body(Some(inner)).into_data_stream();
    let mut out: Vec<u8> = Vec::new();
    let mut only: Option<Bytes> = None;
    while let Some(piece) = pieces.next().await {
        let piece = piece?;
        let len = out.len() + only.as_ref().map_or(0, Bytes::len) + piece.len();
        if len > max {
            return Err("length limit exceeded".into());
        }
        match only.take() {
            None if out.is_empty() => only = Some(piece),
            None => out.extend_from_slice(&piece),
            Some(first) => {
                out.reserve(first.len() + piece.len());
                out.extend_from_slice(&first);
                out.extend_from_slice(&piece);
            }
        }
    }
    Ok(only.unwrap_or_else(|| Bytes::from(out)))
}
