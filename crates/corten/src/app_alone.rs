//! [`Alone`]: an API's routes served with no [`App`] ([`Router::of`]).
//!
//! It is an [`App`] with nothing in it but its APIs, marked `alone` while its router is built, so a
//! route in it meets the stages, in the order and with the code, it meets in an app, and there is
//! one path to keep safe. What it leaves out is what an app adds beside its routes: Corten's own
//! paths, pages and what they need, and what it reads from the environment.

use super::{serving, warn_seen, Api, App, ConnectionData, Duration, Future, Infallible, Listener, Prefix, Request, Router};
use crate::security::Policy;

/// A router that serves only APIs, with no [`App`]: what [`Router::of`] makes. Give it to a
/// [`Server`](crate::Server) as an app is given, or take its [`Router`].
///
/// ```no_run
/// use corten::{prelude::*, security::Policy, Router, Server};
///
/// #[corten::routes(api = Prices, standalone)]
/// mod prices {
///     #[route("/prices")]
///     pub struct Prices;
///
///     #[route("/prices/{id}", get = price)]
///     pub struct Price { pub id: u32 }
/// }
///
/// async fn price(price: Params<prices::Price>) -> String {
///     format!("{} costs $0.50", price.id)
/// }
///
/// #[tokio::main]
/// async fn main() -> std::io::Result<()> {
///     let router = Router::of(Policy::new().host("prices.example")).api(prices::api);
///     Server::default().serve_on(corten::listeners(3000).await?, router, corten::shutdown_signal()).await
/// }
/// ```
///
/// Each request meets what it meets under [`App::api`]: the host check (`421`, and `400` for what
/// HTTP does not allow, both plain text), the same-origin check on writes, a deadline, a body limit,
/// the API's JSON for every other failure, a panic's included, and the caching and security headers.
/// The same module in an app with the same [`Policy`] answers the same bytes.
///
/// It keeps [`crate::Public`] answers to give them again, in 32 MiB, as an app does
/// ([`App::kept_answers`] says which and for how long). A write to an answer's path drops it, and so
/// does a program that names the path ([`Alone::with_kept_invalidation`]). [`Alone::kept_answers`]
/// sets how much is kept, and `0` keeps none.
///
/// What it has not:
///
/// 1. None of an app's own paths: no `/health/live`, `/health/ready` or `/corten/`. A path no route
///    has is a JSON `404`, whatever the prefixes of its APIs. A health check is a route of the API's.
/// 2. Nothing read from `HOSTS`, `PROXIES` or `CORTEN_DEV`: the [`Policy`] says which names it
///    answers to and which proxies it trusts, and one that names none answers to `localhost` and IP
///    addresses alone. [`Policy::from_env`] reads the first two. Where `PROXIES` is set and the
///    policy names no proxy, it says so once, as its router is built.
/// 3. No page, error page, live stream, feed, relay or `CONNECT` tunnel, no access log and no tasks. A
///    module it takes says `standalone`, which holds its handlers to [`crate::stage::Standalone`]
///    when the crate compiles. An API's middleware ([`Api::middleware`]) is not held to it. A program
///    that needs one of these has an [`App`], and mounts the same module in it.
///
/// A route of it may switch protocols, to a WebSocket say, as one in an app does
/// ([`Upgrade`](crate::upgrade::Upgrade)): another site's page is refused unless the policy or the API
/// allows its origin, and the switched work's [`Signal`](crate::Signal) aborts at the stop of the
/// server that accepted its connection.
///
/// Its failures are logged as an app's are: with the feature `log`, a server given it prints them
/// where the program has set no `tracing` subscriber.
#[must_use = "it serves nothing until it is given to a `Server`, or its `router` is"]
pub struct Alone(App);

impl Router {
    /// A router with no [`App`] around it, for the APIs [`Alone::api`] adds, under `policy`: which
    /// hosts it answers to and which proxies it trusts. There is none without a policy.
    pub fn of(policy: Policy) -> Alone {
        Alone(App::new(crate::Routes::new()).policy(policy))
    }
}

impl Alone {
    /// An API's routes, under `P::PREFIX`, as [`App::api`] takes them, with [`Api`]'s settings in
    /// the same chain: `.api(prices::api)`, or
    /// `.api(|api| prices::api(api).allow_origin("https://partner.example"))`. The module says
    /// `standalone`: `#[corten::routes(api = Prices, standalone)]`. Call it once for each API.
    pub fn api<P: Prefix>(self, build: impl FnOnce(Api<P, Alone>) -> Api<P, Alone>) -> Self {
        Alone(self.0.mounting(build))
    }

    /// How long a request may take to start its answer, for every API that sets none of its own
    /// ([`Api::deadline`]): 30 seconds unless set, as an app's ([`App::deadline`]). Past it the answer
    /// is the JSON `503`. `None` removes it.
    pub fn deadline(self, deadline: impl Into<Option<Duration>>) -> Self {
        Alone(self.0.deadline(deadline))
    }

    /// The most of a request body, in bytes, that a handler reads, for every API that sets none of
    /// its own ([`Api::body_limit`]): 2 MiB unless set, as an app's ([`App::body_limit`]). Over it
    /// the answer is the JSON `413`.
    pub fn body_limit(self, bytes: usize) -> Self {
        Alone(self.0.body_limit(bytes))
    }

    /// How many bytes of [`crate::Public`] answers it keeps to give again: 32 MiB unless set, and `0`
    /// keeps none, as an app's ([`App::kept_answers`]). It keeps them under `corten dev` too, where an
    /// app keeps none, since it reads nothing from the environment.
    pub fn kept_answers(self, bytes: usize) -> Self {
        Alone(self.0.kept_answers(bytes))
    }

    /// Builds the router with a handle that drops the answers kept at a path the program names, for
    /// data that changed anywhere but in a write to that path: a write elsewhere, a task beside the
    /// server, a queue. The handle goes into the state of the routes that write, or into the task, as
    /// [`App::with_kept_invalidation`] says of an app's.
    ///
    /// ```
    /// use corten::{http::StatusCode, prelude::*, security::Policy, Alone, KeptAnswers, Router};
    /// use std::{sync::{Arc, Mutex}, time::Duration};
    ///
    /// type List = Arc<Mutex<Vec<String>>>;
    ///
    /// #[derive(Clone, FromRef)]
    /// struct Editing { list: List, kept: KeptAnswers }
    ///
    /// #[corten::routes(api = Prices, standalone, state = List)]
    /// mod prices {
    ///     #[route("/prices")]
    ///     pub struct Prices;
    ///
    ///     #[route("/prices/all", get = all)]
    ///     pub struct All;
    /// }
    ///
    /// #[corten::routes(api = Edits, standalone, state = Editing)]
    /// mod edits {
    ///     #[route("/edits")]
    ///     pub struct Edits;
    ///
    ///     #[route("/edits/price", post = add)]
    ///     pub struct Add;
    /// }
    ///
    /// async fn all(State(list): State<List>) -> Public<String> {
    ///     // Long enough to be kept: 1,024 bytes or more.
    ///     let list = list.lock().unwrap().join("\n");
    ///     Public::new(Duration::from_secs(60), format!("{list}\n{}", "price\n".repeat(256)))
    /// }
    ///
    /// async fn add(State(list): State<List>, State(kept): State<KeptAnswers>, line: String) -> StatusCode {
    ///     list.lock().unwrap().push(line);
    ///     // Once the change is visible to readers:
    ///     kept.changed(&prices::All);
    ///     StatusCode::NO_CONTENT
    /// }
    ///
    /// # fn main() {
    /// let list = List::default();
    /// let router = Alone::with_kept_invalidation(|kept| {
    ///     Router::of(Policy::new().host("prices.example"))
    ///         .api(|api| prices::api(api, list.clone()))
    ///         .api(|api| edits::api(api, Editing { list, kept }))
    /// });
    /// # let _ = router.router();
    /// # }
    /// ```
    pub fn with_kept_invalidation(make: impl FnOnce(crate::KeptAnswers) -> Self) -> Self {
        Alone(App::with_kept_invalidation(|kept| make(kept).0))
    }

    /// How many bytes the coders of compressed streams (a streamed [`crate::Media`]) may hold at
    /// once: 256 MiB unless set, and `0` compresses none. The bound is the process's, shared with
    /// any app or router beside this one, as [`App::compressed_streams`] says.
    #[cfg(feature = "compress-rust")]
    pub fn compressed_streams(self, bytes: usize) -> Self {
        Alone(self.0.compressed_streams(bytes))
    }

    /// A tower layer around the whole router, outside its checks and every stage, as [`App::layer`]
    /// says of an app's, a request the layer holds at the drain included. A layer put around
    /// [`Alone::router`] instead loses the router's drain.
    pub fn layer<L>(self, layer: L) -> Self
    where
        L: tower_layer::Layer<Router> + Send + 'static,
        L::Service: tower_service::Service<Request> + Clone + Send + Sync + 'static,
        <L::Service as tower_service::Service<Request>>::Response: crate::response::IntoResponse + 'static,
        <L::Service as tower_service::Service<Request>>::Error: Into<Infallible> + 'static,
        <L::Service as tower_service::Service<Request>>::Future: Send + 'static,
    {
        Alone(self.0.layer(layer))
    }

    /// The finished router, for a test that sends it requests in process, or for a connection loop
    /// of the program's own, which gives each request what [`App::router`] says. A
    /// [`Server`](crate::Server) takes the [`Alone`] itself.
    pub fn router(self) -> Router {
        self.0.build::<Alone>(false)
    }
}

impl From<Alone> for Router {
    fn from(alone: Alone) -> Router {
        alone.router()
    }
}

/// Served as the app it is.
impl serving::Sealed for Alone {
    async fn serve<L, W, F, Io, E, D>(self, on: serving::On<L, W>, stop: impl Future<Output = ()>) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
    {
        self.0.serve_as::<Alone, _, _, _, _, _, _>(on, stop).await
    }
}

/// What a router alone says once as it is built, where a deploy names proxies it does not follow.
const PROXIES_UNREAD: &str = "corten: PROXIES is set, and a router without an App reads nothing from the environment. Its Policy names no proxy, so ClientIp is the address of whatever connects, and X-Forwarded-For is not read. Give Router::of the policy Policy::from_env(), or name the proxies with Policy::proxy";

/// Says [`PROXIES_UNREAD`] where it is so. It looks at whether the variable names something, and
/// takes nothing from it.
pub(super) fn proxies_unread(policy: &Policy) {
    let set = std::env::var("PROXIES").is_ok_and(|proxies| proxies.split(',').any(|network| !network.trim().is_empty()));
    if set && policy.proxies().is_empty() {
        warn_seen(PROXIES_UNREAD, |line| {
            // Advice, so a standard error that cannot be written stops nothing.
            let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("{line}\n"));
        });
    }
}
