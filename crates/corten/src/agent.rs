//! Agent tools over the Model Context Protocol (feature `agent`): one `POST` route that speaks
//! JSON-RPC 2.0 as MCP's streamable HTTP transport defines it, answering with `application/json`.
//!
//! A tool is one of the app's actions with a name, a description, a typed input and a typed
//! output. The input derives `FromJson` and the output `ToJson`, which describe the JSON from the
//! same reading of `#[serde(..)]` they read and write it by, so the `inputSchema` and
//! `outputSchema` agents see are generated from the same structs the handler receives and
//! returns, and cannot drift from them. An input with no schema for agents does not compile as
//! one, even one that is read (here a `Deserialize` with the opt-in `FromJson` impl, below):
//!
//! ```compile_fail,E0277
//! use corten::agent::Tools;
//! #[derive(serde::Deserialize)]
//! struct Adjust { id: String }
//! impl corten::FromJson for Adjust {}
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done { ok: true }) });
//! ```
//!
//! Nor does one that derives serde's `Deserialize` beside a schema written by hand, since its
//! schema and what it reads could drift apart (the opt-in `impl corten::FromJson for Adjust {}`
//! would compile it, for a type whose `Deserialize` `FromJson` cannot write: written by hand, or
//! serde's for an attribute it refuses):
//!
//! ```compile_fail,E0277
//! use corten::{agent::Tools, json::schema::{FromJsonSchema, Generator}};
//! #[derive(serde::Deserialize)]
//! struct Adjust { id: String }
//! impl FromJsonSchema for Adjust {
//!     fn json_schema(_: &mut Generator) -> serde_json::Value { serde_json::json!({ "type": "object" }) }
//! }
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done { ok: true }) });
//! ```
//!
//! With the opt-in impl it does. Here the input trims its id with serde's `deserialize_with`,
//! which `FromJson` does not follow, and the schema written beside it describes what that reads:
//!
//! ```
//! use corten::{agent::Tools, json::schema::{FromJsonSchema, Generator}};
//! use serde::Deserialize;
//! #[derive(Deserialize)]
//! struct Adjust {
//!     #[serde(deserialize_with = "trimmed")]
//!     id: String,
//! }
//! fn trimmed<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
//!     String::deserialize(d).map(|id| id.trim().to_owned())
//! }
//! impl FromJsonSchema for Adjust {
//!     fn json_schema(_: &mut Generator) -> serde_json::Value {
//!         serde_json::json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] })
//!     }
//! }
//! impl corten::FromJson for Adjust {}
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done { ok: true }) });
//! ```
//!
//! The same input deriving `FromJson` instead does too, with nothing written by hand:
//!
//! ```
//! use corten::agent::Tools;
//! #[derive(corten::FromJson)]
//! struct Adjust { id: String }
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done { ok: true }) });
//! ```
//!
//! A form's input struct (`#[derive(Fields)]`, which is a `FromJson` too) can be the tool's input
//! as is, so the browser and the agent share one definition and one set of rules.
//!
//! Agents authenticate with credentials they send themselves, a bearer token, and never with a
//! browser's cookies. A tool finds who is calling the way a route's handler does: it takes a
//! [`Caller<T>`](crate::Caller), found by `T`'s [`Identify`](crate::Identify) with the routes'
//! state (a key looked up in a store, a token checked against its issuer), once per request and
//! before the body is read. So `T` reads the request's own credentials
//! ([`caller::bearer`](crate::caller::bearer)), not a session cookie: tools found by a page's
//! session would let a page on an origin the app allows call them with its visitor's cookies, and
//! a cookie-only `Identify` that answers [`Refused::sign_in`](crate::Refused::sign_in) gives an
//! agent a `Bearer` challenge it cannot meet, since that `Identify` never reads a token. A rule
//! the tools share with routes is a caller type over the token-reading one (below). A refusal is
//! answered from that one [`Refused`](crate::Refused): its status (401, 403, 404, 429, or 503 when who
//! is asking cannot be known now), its message, and its `WWW-Authenticate` or `Retry-After`, in
//! JSON-RPC's envelope. Every tool of an endpoint takes the same first argument, `()` for anyone or
//! a `Caller<T>`, and an endpoint whose tools take one identifies every request to it
//! (`initialize` and `tools/list` too), as a routes module with `caller = T` does for its routes:
//!
//! ```
//! use corten::{agent::Tools, caller, http::request::Parts, prelude::*};
//!
//! /// Who the token says is calling.
//! #[derive(Clone, Hash)]
//! struct User { name: String }
//!
//! /// What the tools' routes share: here the tokens agents are given.
//! #[derive(Clone)]
//! struct Tokens;
//!
//! impl Identify<Tokens> for User {
//!     async fn identify(parts: &Parts, _tokens: &Tokens) -> Result<Self, Refused> {
//!         // A real app looks the token up in its store here.
//!         match caller::bearer(&parts.headers) {
//!             Some("dev-token") => Ok(User { name: "dev".into() }),
//!             // No token: say how to send one. A wrong one: say it is wrong (RFC 6750 3.1).
//!             None => Err(Refused::unauthorized(Challenge::bearer("inventory"))),
//!             Some(_) => Err(Refused::unauthorized(Challenge::bearer("inventory").param("error", "invalid_token"))),
//!         }
//!     }
//! }
//!
//! #[derive(corten::FromJson)]
//! struct Adjust { id: String, delta: i64 }
//!
//! #[derive(corten::ToJson)]
//! struct Adjusted { id: String, quantity: i64, by: String }
//!
//! #[corten::routes(api = Mcp)]
//! mod mcp {
//!     #[route("/mcp")]
//!     pub struct Mcp;
//! }
//!
//! let tools = Tools::new("card-market", "1.0").tool(
//!     "inventory.adjust",
//!     "Change the quantity of an inventory item",
//!     |Caller(user): Caller<User>, input: Adjust| async move {
//!         Ok(Adjusted { id: input.id, quantity: input.delta, by: user.name })
//!     },
//! );
//! // The routes' state the caller is found with: `route::<Tokens>()`, given its value.
//! let methods = tools.route::<Tokens>().with_state(Tokens);
//! let app = App::new(Routes::new()).api(|routes| mcp::api(routes).route::<mcp::Mcp>(methods));
//! # let _ = app.router();
//! ```
//!
//! A rule the tools share with routes (who may change stock) is written once, as a caller type
//! over the token-reading one that reads it with [`Caller::find`](crate::Caller::find), so the
//! request's one lookup serves both; an API route that reads the same token takes it too:
//!
//! ```
//! use corten::{agent::Tools, caller, http::request::Parts, prelude::*};
//!
//! /// Who the token says is calling.
//! #[derive(Clone, Hash)]
//! struct User { name: String, clerk: bool }
//!
//! impl<S: Sync> Identify<S> for User {
//!     async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
//!         // A real app looks the token up in its store here.
//!         match caller::bearer(&parts.headers) {
//!             Some("dev-token") => Ok(User { name: "dev".into(), clerk: true }),
//!             None => Err(Refused::unauthorized(Challenge::bearer("inventory"))),
//!             Some(_) => Err(Refused::unauthorized(Challenge::bearer("inventory").param("error", "invalid_token"))),
//!         }
//!     }
//! }
//!
//! /// A user who may change stock.
//! #[derive(Clone, Hash)]
//! struct Clerk(User);
//!
//! impl<S: Sync> Identify<S> for Clerk {
//!     async fn identify(parts: &Parts, state: &S) -> Result<Self, Refused> {
//!         let Caller(user) = Caller::<User>::find(parts, state).await?;
//!         if user.clerk { Ok(Clerk(user)) } else { Err(Refused::forbidden()) }
//!     }
//! }
//!
//! #[derive(corten::FromJson)]
//! struct Adjust { id: String, delta: i64 }
//!
//! #[derive(corten::ToJson)]
//! struct Adjusted { id: String, quantity: i64, by: String }
//!
//! let tools = Tools::new("card-market", "1.0").tool(
//!     "inventory.adjust",
//!     "Change the quantity of an inventory item",
//!     |Caller(Clerk(user)): Caller<Clerk>, input: Adjust| async move {
//!         Ok(Adjusted { id: input.id, quantity: input.delta, by: user.name })
//!     },
//! );
//! # #[corten::routes(api = Mcp)]
//! # mod mcp {
//! #     #[route("/mcp")]
//! #     pub struct Mcp;
//! # }
//! # let _ = App::new(Routes::new()).api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route())).router();
//! ```
//!
//! The caller type's `Identify` is for the state the endpoint's route is made for, so one for
//! another state does not mount:
//!
//! ```compile_fail,E0277
//! use corten::{agent::Tools, http::request::Parts, prelude::*};
//!
//! #[derive(Clone, Hash)]
//! struct User;
//!
//! #[derive(Clone)]
//! struct Agents;
//!
//! impl Identify<Agents> for User {
//!     async fn identify(_parts: &Parts, _agents: &Agents) -> Result<Self, Refused> {
//!         Ok(User)
//!     }
//! }
//!
//! #[derive(corten::FromJson)]
//! struct Nothing {}
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//!
//! #[corten::routes(api = Mcp)]
//! mod mcp {
//!     #[route("/mcp")]
//!     pub struct Mcp;
//! }
//!
//! let tools = Tools::new("t", "1").tool("adjust", "Adjust", |_: Caller<User>, _: Nothing| async { Ok(Done { ok: true }) });
//! let _ = App::new(Routes::new()).api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route()));
//! ```
//!
//! Nor does an endpoint whose tools take different callers, since one lookup serves the request:
//!
//! ```compile_fail,E0631
//! use corten::{agent::Tools, prelude::*};
//!
//! #[derive(Clone, Hash)]
//! struct User;
//!
//! #[derive(corten::FromJson)]
//! struct Nothing {}
//! #[derive(corten::ToJson)]
//! struct Done { ok: bool }
//!
//! let _ = Tools::new("t", "1")
//!     .read_tool("list", "List", |(), _: Nothing| async { Ok(Done { ok: true }) })
//!     .tool("adjust", "Adjust", |_: Caller<User>, _: Nothing| async { Ok(Done { ok: true }) });
//! ```
//!
//! An endpoint whose tokens come from an OAuth authorization server says which one with
//! [`Tools::authorization`], as the MCP authorization spec asks: Corten serves the endpoint's
//! protected-resource metadata (RFC 9728) and names it in every 401, so a client that is refused
//! finds where to get a token from the refusal.
//!
//! A tool can have a view, which a host that renders [MCP Apps] shows for its result: a [`Ui`], an
//! HTML document the endpoint serves as a `ui://` resource and names in the tool's
//! `_meta.ui.resourceUri`. A host that does not render them reads the same result, as text and
//! `structuredContent`. Several tools may show one view, and a tool only the view calls is
//! [`Ui::owns`]'s, which hosts keep out of the agent's list:
//!
//! ```
//! use corten::agent::{Tools, Ui};
//!
//! #[derive(corten::FromJson)]
//! struct ItemId { id: String }
//!
//! #[derive(corten::ToJson)]
//! struct Item { id: String, price: String }
//!
//! let card = Ui::new("item", "<!doctype html><title>Item</title><main id=item></main>")
//!     .title("Item card")
//!     .description("An item and its price, as a card")
//!     .shows("items.get")
//!     .owns("items.refresh")
//!     .border(true)
//!     // An origin it loads scripts, stylesheets, images and fonts from: one list for all of them.
//!     .loads("https://cdn.cards.example");
//! let tools = Tools::new("card-market", "1.0")
//!     .read_tool("items.get", "An item and its price", |(), input: ItemId| async move {
//!         Ok(Item { id: input.id, price: "2.50".into() })
//!     })
//!     .read_tool("items.refresh", "The item's price now", |(), input: ItemId| async move {
//!         Ok(Item { id: input.id, price: "2.75".into() })
//!     })
//!     // Served at ui://card-market/item.
//!     .ui(card);
//! # let _ = tools.route::<()>();
//! ```
//!
//! [MCP Apps]: https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx
//!
//! A screen's data is already available to agents through [`crate::Req::screen`]; tools cover
//! the writes. Results go back as `structuredContent` and as the same JSON in a text block, for
//! clients that only read text. The output is written once, by its `ToJson` (a derived one
//! writes the JSON serde's `Serialize` would, laid out when the crate compiles), into the response
//! as is, so a tool returning a large shared value (`Arc<T>`) costs one write and no copy. As in
//! any `ToJson` answer, a field whose own `Serialize` fails (another crate's map with a key JSON
//! cannot hold, a path that is not UTF-8, a `SystemTime` before the epoch) panics where it is
//! written; for a tool's output the call catches that panic and answers it as the tool's internal
//! error (`isError`, "internal error"), logged with the tool's name and the panic's message. An
//! app built with `panic = "abort"` ends instead.
//!
//! An output needs `ToJson` and no `Serialize`. One written by serde, with a schema written by
//! hand, does not compile as one: derive `ToJson`, which writes the schema and the bytes from one
//! reading of the type. A `Serialize` type that has a schema but is not a `ToJson` (another
//! crate's, or a map of one) goes in a `#[serde(transparent)]` newtype that derives `ToJson`, one
//! impl that writes it by serde; serde's bytes then go out under the inner type's schema, whichever
//! crate it is from, so that schema is the one to keep in step. A type whose schema is written by
//! hand (one the derive refuses, or another crate's type, in a newtype of the app's) writes its
//! `ToJson` by hand too, beside its `ToJsonSchema`, two impls you keep in step (deriving `ToJson`
//! beside a hand-written schema is E0119). A hand-written one writes exactly one JSON object. An
//! output derived over types whose `ToJson` Corten or serde writes (every field, at any depth) goes
//! into the response as written, unparsed; one that is, or holds, a `ToJson`, a `ToJsonMembers` or
//! a map key written by hand, or a flattened field whose type is a type parameter or a
//! `dyn ToJsonMembers`, is parsed first, in every build, and one that is not one JSON object is the
//! tool's internal error, logged with the tool's name, the output's size and the fault, not its
//! data. A debug build (`corten dev`, tests without `--release`) parses every output and answers one
//! that is not one object with the app's 500 and a log line naming the tool, so a test stops at it.
//!
//! An output that derives only serde's `Serialize`, beside a schema written by hand, does not
//! compile:
//!
//! ```compile_fail,E0277
//! use corten::{agent::Tools, json::schema::{Generator, ToJsonSchema}};
//! #[derive(corten::FromJson)]
//! struct Adjust { id: String }
//! #[derive(serde::Serialize)]
//! struct Done { ok: bool }
//! impl ToJsonSchema for Done {
//!     fn json_schema(_: &mut Generator) -> serde_json::Value { serde_json::json!({ "type": "object" }) }
//! }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done { ok: true }) });
//! ```
//!
//! Written by hand, it does, and its output is parsed before it is sent. Here the output is another
//! crate's type, which serde writes, in a newtype of the app's:
//!
//! ```
//! use corten::{agent::Tools, json::schema::{Generator, ToJsonSchema}, ToJson};
//! mod other_crate {
//!     #[derive(serde::Serialize)]
//!     pub struct Done { pub ok: bool }
//! }
//! #[derive(corten::FromJson)]
//! struct Adjust { id: String }
//! struct Done(other_crate::Done);
//! impl ToJson for Done {
//!     fn write_json(&self, out: &mut Vec<u8>) {
//!         serde_json::to_writer(&mut *out, &self.0).expect("Done is written as JSON");
//!     }
//! }
//! impl ToJsonSchema for Done {
//!     fn json_schema(_: &mut Generator) -> serde_json::Value {
//!         serde_json::json!({ "type": "object", "properties": { "ok": { "type": "boolean" } } })
//!     }
//! }
//! let _ = Tools::new("t", "1").tool("adjust", "Adjust", |(), _: Adjust| async { Ok(Done(other_crate::Done { ok: true })) });
//! ```

use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    sync::{Arc, OnceLock},
};

use crate::response::IntoResponse;
use crate::response::Response;
use bytes::Bytes;
use http::header;
use http::HeaderMap;
use http::HeaderName;
use http::HeaderValue;
use http::StatusCode;
use serde_json::{json, Value};

use crate::json::{
    schema::{FromJsonSchema, Generator, ToJsonSchema},
    FromJson, ToJson,
};

pub(crate) mod view;

/// What writes a type's schema for `corten::types` (`Types::tools`).
type Declare = fn(&mut Generator) -> Value;

/// Protocol revisions this server speaks, newest first. A request other than `initialize` whose
/// `MCP-Protocol-Version` names another is answered 400, once its caller is found (an endpoint
/// whose tools take one finds it before the body is read, as a route does).
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

/// The header in which a client names the agreed revision on every request after `initialize`
/// (MCP 2025-06-18 and 2025-11-25, Transports, "Protocol Version Header").
const PROTOCOL_VERSION_HEADER: HeaderName = HeaderName::from_static("mcp-protocol-version");

/// Why a tool call failed.
#[derive(Debug)]
pub enum ToolError {
    /// The arguments are wrong; the message goes back to the agent so it can correct them.
    Invalid(String),
    /// The arguments are fine, but what they act on has moved on (a stale revision, a record
    /// deleted meanwhile) or other work on it is under way
    /// ([`Errors::refuse`](crate::Errors::refuse)); the message goes back to the agent so it
    /// reads the current state (or, as the message says, waits for that work) before trying
    /// again.
    Refused(String),
    /// A service the tool calls failed ([`Refusal::Upstream`](crate::Refusal::Upstream)); the
    /// message goes back to the agent, which may try again later.
    Upstream(String),
    /// The token is valid but lacks a scope this call needs. The text is the scopes to ask the
    /// authorization server for, space separated (`"inventory:read inventory:write"`; include
    /// those the client already holds that the call still needs, so it does not lose them). The
    /// response is HTTP 403 with `WWW-Authenticate: Bearer error="insufficient_scope"` and the
    /// scopes, so the client asks for them and tries again.
    InsufficientScope(String),
    /// Authenticated but not allowed; the message goes back to the agent.
    Forbidden(String),
    /// Anything else. Logged; the agent only sees "internal error".
    Internal(Box<dyn std::error::Error + Send + Sync>),
}

impl ToolError {
    /// An unexpected failure (a database error, say): logged, and the agent sees "internal error".
    pub fn internal(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        ToolError::Internal(error.into())
    }
}

/// Validation errors go back to the agent as one message per field, so it can correct them; a
/// refusal for a state that moved on or work under way ([`Errors::refuse`](crate::Errors::refuse))
/// as that.
impl From<crate::Errors> for ToolError {
    fn from(errors: crate::Errors) -> Self {
        match errors.refusal() {
            crate::Refusal::Invalid => ToolError::Invalid(errors.to_string()),
            crate::Refusal::Conflict | crate::Refusal::Gone => ToolError::Refused(errors.to_string()),
            crate::Refusal::Upstream => ToolError::Upstream(errors.to_string()),
        }
    }
}

impl From<serde_json::Error> for ToolError {
    fn from(error: serde_json::Error) -> Self {
        ToolError::Invalid(error.to_string())
    }
}

/// What a function shared with the app's handlers failed with (`load(&db, id).await?` in a tool, where
/// `load` answers a [`corten::Result`](crate::Result)), by its status: a 409, 410, 412 or 429 is
/// `Refused`, a 401 or 403 `Forbidden`, a 502, 503 or 504 `Upstream` and another 4xx `Invalid`, with
/// the message a JSON client of a route would get: the error's own for a 4xx, which is written for
/// the client, and the status's reason for the rest. Any other status is `Internal`: logged, and the
/// agent only sees "internal error".
///
/// A route's own tool ([`Tools::from_route`]) fails by the same statuses, except that a redirect it
/// answers is `Invalid`, where a 3xx given to an error here is `Internal`; that its 403 with a
/// `Bearer` challenge that says `error="insufficient_scope"` is the endpoint's own 403 for that
/// scope; and that its 401 can be the endpoint's own 401, with the challenge that tells a client
/// where to get a token. Here a 401 or a 403 is always `Forbidden`, a result of the tool like any
/// other ([`ToolError::InsufficientScope`] is the failure that names a scope). A tool that needs a
/// caller takes a [`crate::Caller`], and the endpoint then answers the 401 before the tool runs.
///
/// ```
/// use corten::{agent::{ToolError, Tools}, http::StatusCode, prelude::*, Error};
///
/// #[derive(FromJson)]
/// struct Find { id: u32 }
/// #[derive(ToJson)]
/// struct Item { name: String }
///
/// /// What the item's page and its tool both read.
/// async fn load(id: u32) -> corten::Result<Item> {
///     Err(Error::new(format!("no item {id}")).with_status(StatusCode::NOT_FOUND))
/// }
///
/// let _ = Tools::new("shop", "1.0").read_tool("item", "An item", |(), find: Find| async move { Ok(load(find.id).await?) });
/// # let error = tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(load(7)).err().unwrap();
/// # assert!(matches!(ToolError::from(error), ToolError::Invalid(message) if message == "no item 7"));
/// ```
impl From<crate::Error> for ToolError {
    fn from(error: crate::Error) -> Self {
        let status = error.status_code();
        if !status.is_client_error() && !upstream(status) {
            // Whole, so its log line names each cause under it.
            return ToolError::Internal(error.into());
        }
        // The answer a handler would make of it: logged, with only what a client may be told.
        let res = error.into_response();
        let message = res.extensions().get::<crate::Failed>().map(|failed| &*failed.0);
        let message = crate::api::shown(res.status(), message, false).to_owned();
        if res.status() == StatusCode::UNAUTHORIZED {
            return ToolError::Forbidden(message);
        }
        route_failure(res.status(), res.headers().get(header::RETRY_AFTER), Some(message))
    }
}

type BoxFuture<T> = Pin<Box<dyn Future<Output = Result<T, Ran>> + Send>>;
/// A tool, given who is calling (`()` or a [`crate::Caller`]): its output as JSON text.
type Handler<A> = Arc<dyn Fn(A, Value) -> BoxFuture<String> + Send + Sync>;
/// A route-derived tool, given its arguments, what the MCP request forwards and the app's routes,
/// lent to send its request: its output as JSON text. It takes no caller: its route finds its own,
/// from the request it is sent.
type RouteHandler = Arc<dyn Fn(Value, Forward, &crate::router::Reentry) -> BoxFuture<String> + Send + Sync>;

/// Marks the request a route-derived tool's call ([`Tools::from_route`]) sends its route, in that
/// request's extensions, so a middleware can tell the call from a client's own request:
/// `req.extensions().get::<ToolCall>().is_some()`. Only Corten constructs one: its field is
/// private, no header sets it, and a client's request never has one.
///
/// The call goes through every middleware its route's request would, the app's and the route's
/// area's or API's, each seeing the route's method, URL, body and
/// [`MatchedPath`](crate::middleware::MatchedPath), so a middleware that decides by route or
/// method decides for the call too. The MCP request that asked for it went through the app's
/// middleware, and its endpoint's area's or API's, before, so a middleware around both meets the
/// client's one request twice. A limit may pass a marked request only for a count that MCP
/// request itself went through:
///
/// - A rate limit of each client's requests, whatever their route (the app's, or an area's around
///   both the endpoint and the route), may skip counting a marked request only where it counted
///   that MCP request against the same client (a limit by caller may find another there, or none),
///   so a tool call spends what its MCP request spent and no more. A limit of a route's or a
///   method's requests never counted the MCP request, which went to the endpoint's path as a
///   `POST`: it must count and limit the call, or an agent gets past it without end.
/// - A concurrency limit should not take a second place for a marked request where the MCP
///   request holds one of the same places until it is answered, as in the sample below (a permit
///   kept in the request's extensions is released before the call): with no place left the call
///   would wait for one until the request's deadline ends it. A limit of one route's places, which
///   the MCP request holds none of, takes one for the call.
/// - An authorization check must not take the mark as authorization. It says what the request
///   is, not who sent it: the route's [`Identify`](crate::Identify) finds the caller from the
///   credentials the client sent with the MCP request, which the call carries, as for any request.
/// - A count of each client's requests kept in a caller's lookup ([`Identify`](crate::Identify))
///   must count the call. Often nothing else looks that caller up for the MCP request (an endpoint
///   whose tools take no caller, or a caller found another way), so a lookup that skipped a marked
///   request would let an agent past the limit without end. Where the endpoint or a middleware does
///   look it up, one client request counts twice: allow for it in the limit.
///
/// A middleware that only adds headers to its answer (caching headers, a request id) may pass a
/// marked request on at once: a tool's result takes nothing of them. Of its route's answer a call
/// uses at most the status, the body, `Content-Type`, a refusal's `WWW-Authenticate` and a 429's or
/// 503's `Retry-After`, so a middleware that writes one of these must still run, as must one that
/// does anything else (a log, a count, a value the handler reads).
///
/// An [`App::layer`](crate::App::layer) runs around the app's routes, not inside them: it saw the
/// MCP request, `POST` to the endpoint's path, and does not see the call, so a check by path or
/// method belongs in middleware, which does.
///
/// ```
/// use std::sync::{atomic::{AtomicU64, Ordering}, Arc};
/// use corten::{agent::ToolCall, http::{Request, Response}, prelude::*};
///
/// /// Counts each client request once, whatever its route, and lets ten through at a time.
/// struct Limits {
///     counted: Arc<AtomicU64>,
///     places: Arc<tokio::sync::Semaphore>,
/// }
///
/// impl Middleware for Limits {
///     async fn call(&self, req: Request, next: impl Next) -> Response {
///         if req.extensions().get::<ToolCall>().is_some() {
///             // Given to the app, so the MCP request was counted here and holds its place.
///             return next.run(req).await;
///         }
///         self.counted.fetch_add(1, Ordering::Relaxed);
///         let _place = self.places.acquire().await.expect("never closed");
///         next.run(req).await
///     }
/// }
///
/// let limits = Limits { counted: Arc::default(), places: Arc::new(tokio::sync::Semaphore::new(10)) };
/// let app = App::new(Routes::new()).middleware(limits);
/// # let _ = app.router();
/// ```
///
/// App code cannot construct one, so a middleware or a layer cannot mark a client's request a
/// tool's call, though one can copy the mark from a request Corten marked:
///
/// ```compile_fail,E0423
/// let mark = corten::agent::ToolCall(());
/// ```
#[derive(Clone, Debug)]
pub struct ToolCall(());

/// What a client sent an MCP endpoint with a route-derived tool, as a call forwards it: the
/// headers ([`forwarded`]), the client's address ([`crate::PeerAddr`]) and the connection's value
/// ([`crate::ConnectionInfo`], as Corten's [`crate::serve_wrapped_with`] gives it,
/// `crate::client::forwarded_info`). Kept by the router before the stages and any middleware run
/// ([`sent`]), so what a middleware of the app's, or of the endpoint's area or API, adds or
/// changes on the MCP request (a trusted identity header, an `Authorization` it rewrites, a
/// `PeerAddr` or `ConnectionInfo` of its own) does not reach a route in another scope, which a
/// client's own request to that route would not carry either. Only Corten makes one; the endpoint
/// takes it out of its request ([`Head::of`]).
#[derive(Clone)]
pub(crate) struct Sent {
    headers: HeaderMap,
    peer: Option<crate::PeerAddr>,
    info: Option<http::Extensions>,
}

/// Keeps what the client sent of `req`'s head ([`Sent`]): called by the router for a `POST` to an
/// MCP endpoint with a route-derived tool, after the connection's lines are in the map and before
/// the stages.
pub(crate) fn sent(req: &mut crate::http::Request) {
    let mut headers = HeaderMap::new();
    for (name, value) in req.headers() {
        if forwarded(name) {
            if headers.is_empty() {
                // Room for the three the route's request then says of itself (`Accept`, and its
                // body's type and length), so it does not grow for them.
                headers.reserve(req.headers().len() + 3);
            }
            headers.append(name.clone(), value.clone());
        }
    }
    // As the connection gave them, before a middleware can set its own.
    let peer = req.extensions().get::<crate::PeerAddr>().copied();
    let info = crate::client::forwarded_info(req.extensions());
    // A request with no header to forward keeps an empty map, which allocates nothing.
    req.extensions_mut().insert(Sent { headers, peer, info });
}

/// What an endpoint with a route-derived tool keeps of the MCP request's head when it drops the
/// rest before reading the body, for a call that reaches a route tool to forward ([`Forward`]):
/// the HTTP version, the target (its scheme and authority when it had them), and what the router
/// kept of what the client sent ([`Sent`], moved here): its headers, its address and the
/// connection's value. Made for every message such an endpoint is sent, since the head is dropped
/// before the body says whether the message calls a route tool.
pub(crate) struct Head {
    version: http::Version,
    uri: http::Uri,
    sent: Option<Sent>,
}

impl Head {
    /// What `parts`, about to be dropped but for their headers, keep for a route tool's call; their
    /// target and what the router kept are taken. A request the router kept nothing of (one a
    /// middleware replaced with a request of its own, or one sent the endpoint outside Corten's
    /// router) has nothing to forward, and its call is not sent ([`Forward::of`]).
    fn of(parts: &mut http::request::Parts) -> Head {
        Head { version: parts.version, uri: std::mem::take(&mut parts.uri), sent: parts.extensions.remove::<Sent>() }
    }
}

/// What a route-derived tool's call ([`Tools::from_route`]) sends its route of the MCP request
/// that asked for it, so the route's [`Identify`](crate::Identify), policy and middleware read
/// the request as they would read one a client sent the route itself: what [`Head`] kept, every
/// header the client sent (before the app's middleware and the endpoint's area's or API's, which
/// may have added to them, [`Sent`]) but those that frame, describe or negotiate the MCP
/// request's own body and answer ([`forwarded`]), and the client's address and the connection's
/// value as the router found them. Nothing else of the MCP request's extensions: what Corten's stages or a middleware put there
/// (its caller, once found, its signal, its matched path, a limit's permit) is that request's, and
/// the route's request gets its own, and a [`ToolCall`]. Made only for a call that reaches a
/// route tool.
pub(crate) struct Forward {
    version: http::Version,
    origin: Option<(http::uri::Scheme, http::uri::Authority)>,
    headers: HeaderMap,
    extensions: http::Extensions,
}

impl Forward {
    /// Takes what `head` kept for the call, lent rather than moved so the futures that carry it to
    /// the call hold a reference, not the head; `None` where the router kept nothing of the MCP
    /// request, whose call would reach its route as no client sent it.
    fn of(head: &mut Head) -> Option<Forward> {
        let Sent { mut headers, peer, info } = head.sent.take()?;
        let mut extensions = info.unwrap_or_default();
        if let Some(peer) = peer {
            extensions.insert(peer);
        }
        let origin = head.uri.scheme().cloned().zip(head.uri.authority().cloned());
        // The three the route's request says of itself, where the client sent nothing to forward.
        headers.reserve(3);
        Some(Forward { version: head.version, origin, headers, extensions })
    }
}

/// Whether a header of the MCP request goes to a route-derived tool's route: not one that frames,
/// codes or describes its body (its digest, language or range: the route's body is another),
/// negotiates or makes its answer conditional, manages its connection, or is MCP's or Corten's
/// runtime's own. The route's request says `Accept: application/json` and its own body's type and
/// length instead.
fn forwarded(name: &HeaderName) -> bool {
    !matches!(
        name.as_str(),
        "accept"
            | "accept-encoding"
            | "connection"
            | "content-digest"
            | "content-encoding"
            | "content-language"
            | "content-length"
            | "content-md5"
            | "content-range"
            | "content-type"
            | "digest"
            | "expect"
            | "if-match"
            | "if-modified-since"
            | "if-none-match"
            | "if-range"
            | "if-unmodified-since"
            | "keep-alive"
            | "last-event-id"
            | "mcp-protocol-version"
            | "mcp-session-id"
            | "prefer"
            | "proxy-connection"
            | "range"
            | "repr-digest"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
    ) && !name.as_str().starts_with("corten")
}

/// A route that is an MCP tool: written by `#[corten::routes]` for a route that says
/// `tool = "name"` (its `GET`, read-only, or its one other method), `tool(idempotent) = "name"`
/// (a write that a retried call repeats safely) or `tool(get) = "name"` (its `GET`, beside its
/// writes). Not a public API: add it with [`Tools::from_route`].
///
/// A route's handler for another method reads the tool's input with its last argument, a
/// `Json<T>` or a `Form<T>`, or reads no body (its arguments read only the head, the URL or the
/// caller); one that reads the body another way is no tool:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// async fn save(_body: String) -> JsonResult<Saved> {
///     Ok(Json(Saved { ok: true }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/save", post = save, tool = "save", tool_output = Saved)]
///     pub struct Save;
/// }
/// # fn main() {}
/// ```
///
/// (with `Json(input): Json<Input>` it is one:)
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(FromJson)]
/// struct Input { note: String }
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// async fn save(Json(input): Json<Input>) -> JsonResult<Saved> {
///     Ok(Json(Saved { ok: !input.note.is_empty() }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/save", post = save, tool(idempotent) = "save", tool_output = Saved)]
///     pub struct Save;
/// }
/// # fn main() {}
/// ```
///
/// A path or query parameter of the tool's input and a body field of one name would be one argument
/// with two meanings, so they do not compile, by the names the URL and the body read (a body field's
/// serde rename):
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(FromJson)]
/// struct Body {
///     #[serde(rename = "id")]
///     item: String,
/// }
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// async fn save(Params(at): Params<routes::Item>, Json(body): Json<Body>) -> JsonResult<Saved> {
///     Ok(Json(Saved { ok: at.id != body.item }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/items/{id}", post = save, tool(idempotent) = "items.save", tool_output = Saved)]
///     pub struct Item { pub id: String }
/// }
/// # fn main() {}
/// ```
///
/// (with the body's field read as `item` it compiles:)
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(FromJson)]
/// struct Body {
///     item: String,
/// }
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// async fn save(Params(at): Params<routes::Item>, Json(body): Json<Body>) -> JsonResult<Saved> {
///     Ok(Json(Saved { ok: at.id != body.item }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/items/{id}", post = save, tool(idempotent) = "items.save", tool_output = Saved)]
///     pub struct Item { pub id: String }
/// }
/// # fn main() {}
/// ```
///
/// A write beside a `get` takes no query parameter a request may leave out, since those are the
/// page's or the read's, so one may have a body field's name:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(FromJson)]
/// struct New { name: String }
/// #[derive(ToJson)]
/// struct Customer { name: String }
///
/// async fn search(Params(at): Params<routes::Customers>) -> JsonResult<Customer> {
///     Ok(Json(Customer { name: at.name.unwrap_or_default() }))
/// }
/// async fn create(Json(new): Json<New>) -> JsonResult<Customer> {
///     Ok(Json(Customer { name: new.name }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/customers", get = search, post = create, tool = "customers.create", tool_output = Customer)]
///     pub struct Customers { pub name: Option<String> } // GET /customers?name=ada
/// }
/// # fn main() {}
/// ```
///
/// One the route requires is the write's too, so it may not:
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(FromJson)]
/// struct New { name: String }
/// #[derive(ToJson)]
/// struct Customer { name: String }
///
/// async fn search(Params(at): Params<routes::Customers>) -> JsonResult<Customer> {
///     Ok(Json(Customer { name: at.name }))
/// }
/// async fn create(Json(new): Json<New>) -> JsonResult<Customer> {
///     Ok(Json(Customer { name: new.name }))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/customers", get = search, post = create, tool = "customers.create", tool_output = Customer)]
///     pub struct Customers { pub name: String }
/// }
/// # fn main() {}
/// ```
///
/// The tool's output is what its handler answers a data client: its `Json<T>`, or a screen's data
/// (`data = T`, or [`crate::Mixed`] from [`crate::Req::patch_or_with_data`]). A handler whose
/// data is another type than the output the route names does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct Answer { ok: bool }
/// #[derive(ToJson)]
/// pub struct Other { no: bool }
///
/// async fn page(req: Req) -> HtmlResult<corten::Screen<Answer>> {
///     req.screen(&Answer { ok: true }, html! { <html><head><title>"Page"</title><Corten /></head><body><main>"Page"</main></body></html> })
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/page", get = page, data = Answer, tool = "page", tool_output = Other)]
///     pub struct Page;
/// }
/// # fn main() {}
/// ```
///
/// (with `tool_output = Answer`, or none, so the route's `data` is the output, it compiles; the
/// tool's description is its route's doc comment, or its own `tool_description`:)
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct Answer { ok: bool }
///
/// async fn page(req: Req) -> HtmlResult<corten::Screen<Answer>> {
///     req.screen(&Answer { ok: true }, html! { <html><head><title>"Page"</title><Corten /></head><body><main>"Page"</main></body></html> })
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/page", get = page, data = Answer, tool = "page", tool_description = "Reads the page.")]
///     pub struct Page;
/// }
/// # fn main() {}
/// ```
///
/// A description on a route that names no tool describes nothing, so it does not compile:
///
/// ```compile_fail
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct Answer { ok: bool }
///
/// async fn page(req: Req) -> HtmlResult<corten::Screen<Answer>> {
///     req.screen(&Answer { ok: true }, html! { <html><head><title>"Page"</title><Corten /></head><body><main>"Page"</main></body></html> })
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/page", get = page, data = Answer, tool_description = "Reads the page.")]
///     pub struct Page;
/// }
/// # fn main() {}
/// ```
///
/// A route with a `get` and a write names a tool of each, and `tool_output(get)` and
/// `tool_description(get)` say of the read's what the plain words say of the write's:
///
/// ```
/// use corten::{agent::Tools, prelude::*};
///
/// #[derive(FromJson, ToJson)]
/// struct Customer { name: String }
/// #[derive(ToJson)]
/// struct Found { customers: Vec<Customer> }
///
/// async fn search(Params(at): Params<routes::Customers>) -> JsonResult<Found> {
///     let _tag = at.tag;
///     Ok(Json(Found { customers: Vec::new() }))
/// }
/// async fn create(Json(customer): Json<Customer>) -> JsonResult<Customer> {
///     Ok(Json(customer))
/// }
///
/// #[corten::routes]
/// mod routes {
///     /// Creates a customer.
///     #[route("/customers", get = search, post = create,
///         tool(get) = "customers.search", tool_output(get) = Found, tool_description(get) = "Finds customers.",
///         tool = "customers.create", tool_output = Customer)]
///     pub struct Customers { pub tag: Option<String> }
/// }
///
/// let tools = Tools::<()>::new("shop", "1.0").from_route::<routes::Customers>();
/// ```
///
/// The read's output is held to its `get` handler's answer, as the write's is to its own:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(FromJson, ToJson)]
/// struct Customer { name: String }
/// #[derive(ToJson)]
/// struct Found { customers: Vec<Customer> }
///
/// async fn search() -> JsonResult<Found> {
///     Ok(Json(Found { customers: Vec::new() }))
/// }
/// async fn create(Json(customer): Json<Customer>) -> JsonResult<Customer> {
///     Ok(Json(customer))
/// }
///
/// #[corten::routes]
/// mod routes {
///     #[route("/customers", get = search, post = create, tool(get) = "customers.search", tool_output(get) = Customer)]
///     pub struct Customers;
/// }
/// # fn main() {}
/// ```
#[doc(hidden)]
pub trait RouteTool: crate::Route {
    /// Adds each tool the route names, its read's (`tool(get)`) before its own.
    fn __add<A: Send + 'static>(tools: Tools<A>) -> Tools<A>;
}

/// The tool a route names with `tool = ".."`, for [`RouteToolOf`].
#[doc(hidden)]
pub struct __OwnTool;

/// The tool a route names with `tool(get) = ".."`, for [`RouteToolOf`].
#[doc(hidden)]
pub struct __ReadTool;

/// One tool of a route: `D` is [`__OwnTool`] or [`__ReadTool`]. Not a public API.
#[doc(hidden)]
pub trait RouteToolOf<D>: crate::Route {
    /// The tool's name.
    const __NAME: &'static str;
    /// `tool_description = ".."`, or the route's doc comment.
    const __DESCRIPTION: &'static str;
    /// The name its input's type is declared by (`ItemInput` for `Item`).
    const __INPUT_NAME: &'static str;
    /// A `GET`'s, or one marked `tool(idempotent)`; another is idempotent when its input requires
    /// a [`crate::SubmitKey`], as a closure tool's is.
    const __IDEMPOTENT: bool;
    /// It is the write of a route that also has a `get`, whose page the route's optional query
    /// parameters are for, so the tool's input leaves them out.
    const __BESIDE_GET: bool;
    /// Its handler answers a screen, whose `data` member is the output.
    const __SCREEN: bool;
    /// The method the tool's call sends.
    fn __method() -> http::Method;
    /// Its path and query parameters (`FromUrl`'s).
    fn __describe(parameters: &mut crate::route::__private::Parameters);
    /// Its body's schema, inline, and whether it is a form's; `None` for a `GET`.
    fn __body(generator: &mut Generator) -> Option<(bool, Value)>;
    /// Its output's schema as a document's root.
    fn __output_schema() -> Value;
    /// Its output's schema for `corten::types`.
    fn __output_type(generator: &mut Generator) -> Value;
}

/// A route tool's handler for a method other than `GET`, by its [`crate::answer::Signature`]'s
/// shape (how its last argument is read, then its arguments): the last reads the tool's input from
/// the body, a `Json<T>` or a `Form<T>`, or it reads no body (every argument is read from the
/// head: `Params`, a `Caller`, `State`, `Req`, ..). Not a public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a route tool's handler reads its body in a way its tool cannot send: `{Self}`",
    label = "not the arguments of a tool's handler",
    note = "a route that is an MCP tool reads its input from the body with its handler's last argument, `Json<T>` or `Form<T>`, or reads no body (arguments read from the request's head alone: Params, Caller, State, Req)"
)]
pub trait RouteToolBodyArgs {
    /// The names the body reads, as it reads them (a serde rename's), for the check that no path
    /// or query parameter has one of them.
    const __FIELD_NAMES: &'static [&'static str];
    /// The body's schema, inline, and whether it is a form's.
    fn __body(generator: &mut Generator) -> Option<(bool, Value)>;
}

macro_rules! route_body_args {
    ([$($A:ident),*]) => {
        impl<$($A,)* T: FromJsonSchema> RouteToolBodyArgs for (crate::handler::private::ViaRequest, $($A,)* crate::Json<T>,) {
            const __FIELD_NAMES: &'static [&'static str] = T::__FIELD_NAMES;
            fn __body(generator: &mut Generator) -> Option<(bool, Value)> {
                Some((false, T::__inline(generator)))
            }
        }

        impl<$($A,)* T: FromJsonSchema> RouteToolBodyArgs for (crate::handler::private::ViaRequest, $($A,)* crate::Form<T>,) {
            const __FIELD_NAMES: &'static [&'static str] = T::__FIELD_NAMES;
            fn __body(generator: &mut Generator) -> Option<(bool, Value)> {
                Some((true, T::__inline(generator)))
            }
        }

        // Its last argument, as every other, is read from the head: no body, no input of its own.
        impl<$($A,)* L> RouteToolBodyArgs for (crate::handler::private::ViaParts, $($A,)* L,) {
            const __FIELD_NAMES: &'static [&'static str] = &[];
            fn __body(_: &mut Generator) -> Option<(bool, Value)> {
                None
            }
        }
    };
}

route_body_args!([]);
route_body_args!([A1]);
route_body_args!([A1, A2]);
route_body_args!([A1, A2, A3]);
route_body_args!([A1, A2, A3, A4]);
route_body_args!([A1, A2, A3, A4, A5]);
route_body_args!([A1, A2, A3, A4, A5, A6]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13, A14]);
route_body_args!([A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13, A14, A15]);

/// A handler with no arguments.
impl RouteToolBodyArgs for ((),) {
    const __FIELD_NAMES: &'static [&'static str] = &[];
    fn __body(_: &mut Generator) -> Option<(bool, Value)> {
        None
    }
}

/// The body a route tool's handler for a method other than `GET` reads ([`RouteToolBodyArgs`]).
#[doc(hidden)]
pub fn __route_body<H, T, S>(_: &H, generator: &mut Generator) -> Option<(bool, Value)>
where
    H: crate::route::__private::RouteHandler<T, S>,
    T: RouteToolBodyArgs,
{
    T::__body(generator)
}

/// Fails the build, as a `const _` the routes module writes, when a path or query name of a route
/// tool's input (`keys`, a `#[route(query)]` set's included) is a name its handler's body reads:
/// the names [`route_input`] takes, so not a `#[route(prefix)]` family's, nor, for a write beside
/// a `get`, one a request may leave out.
#[doc(hidden)]
pub const fn __route_input_check<H, T, S>(keys: &[crate::route::__private::Key], beside_get: bool, _: &H)
where
    H: crate::route::__private::RouteHandler<T, S>,
    T: RouteToolBodyArgs,
{
    no_body_name(keys, beside_get, T::__FIELD_NAMES);
}

const fn no_body_name(keys: &[crate::route::__private::Key], beside_get: bool, body: &[&str]) {
    use crate::route::__private::Key;
    let mut at = 0;
    while at < keys.len() {
        match &keys[at] {
            Key::Name(name) | Key::ReadOnly(name) => {
                let mut field = 0;
                while field < body.len() {
                    if same_text(name.as_bytes(), body[field].as_bytes()) {
                        panic!("a route tool's path or query parameter and its body read one name, one argument with two meanings: rename one");
                    }
                    field += 1;
                }
            }
            Key::Optional(_) if beside_get => {}
            Key::Set(set) | Key::Optional(set) => no_body_name(set, beside_get, body),
            Key::Prefix(_) => {}
        }
        at += 1;
    }
}

/// `a` is `b`.
const fn same_text(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// A route tool's output type `T`, as the answer of its handler gives it to a data client: a
/// `Json<T>`, or a screen's data. Not a public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a route tool whose output is `{T}` cannot answer `{Self}`",
    note = "a route tool's output is its handler's answer to a data client: `JsonResult<T>`, `HtmlResult<Screen<T>>` (`data = T`) or `HtmlResult<Mixed<T>>` (`Req::patch_or_with_data`), or `Public` or `NoStore` of one, with `tool_output = T` naming that `T`"
)]
pub trait RouteToolOutput<T: ?Sized> {
    const __SCREEN: bool;
}

impl<T: ToJson> RouteToolOutput<T> for crate::Json<T> {
    const __SCREEN: bool = false;
}

impl<T: ?Sized, A: RouteToolOutput<T>> RouteToolOutput<T> for Result<A, crate::JsonError> {
    const __SCREEN: bool = A::__SCREEN;
}

impl<T: ?Sized> RouteToolOutput<T> for crate::HtmlResponse<crate::ForOne, crate::Screen<T>> {
    const __SCREEN: bool = true;
}

impl<T: ?Sized> RouteToolOutput<T> for crate::HtmlResponse<crate::ForOne, crate::Mixed<T>> {
    const __SCREEN: bool = true;
}

impl<T: ?Sized, A: RouteToolOutput<T>> RouteToolOutput<T> for Result<A, crate::Error> {
    const __SCREEN: bool = A::__SCREEN;
}

impl<T: ?Sized, A: RouteToolOutput<T> + crate::answer::Shareable> RouteToolOutput<T> for crate::Public<A> {
    const __SCREEN: bool = A::__SCREEN;
}

impl<T: ?Sized, A: RouteToolOutput<T>> RouteToolOutput<T> for crate::NoStore<A> {
    const __SCREEN: bool = A::__SCREEN;
}

/// Whether a route tool's handler answers a screen of `D`, whose `data` is the output, rather than
/// a `Json<D>`; an answer that is neither does not compile.
#[doc(hidden)]
pub const fn __route_output_screen<H, T, S, D: ?Sized>(_: &H) -> bool
where
    H: crate::route::__private::RouteHandler<T, S>,
    <H as crate::answer::Signature<T>>::Out: RouteToolOutput<D>,
{
    <<H as crate::answer::Signature<T>>::Out as RouteToolOutput<D>>::__SCREEN
}

/// A route tool's output's schema as a document's root: an object, as MCP's structured content is.
#[doc(hidden)]
pub fn __route_output_schema<T: ToJsonSchema>() -> Value {
    let schema = Generator::root_for_write::<T>();
    assert!(
        schema.get("type") == Some(&json!("object")),
        "a route tool's output must be a struct (MCP structured content is an object)"
    );
    schema
}

/// Where a route tool's argument goes in the request its call sends.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Path,
    Query,
    Body,
}

/// A piece of a route's written path: its text, or a parameter (`rest` for `{*name}`, `text`
/// where text follows it in its segment, `{page}.xml`).
enum Piece {
    Text(&'static str),
    Param { name: &'static str, rest: bool, text: bool },
}

/// The media type of a route tool's form body.
const FORM: &str = "application/x-www-form-urlencoded";

/// A route tool's input, read from its route once ([`Tools::from_route`]): where its call writes
/// each argument, and how it reads the answer.
struct RouteInput {
    /// The tool's name and its route's path as written, which the call's event under the access
    /// log names.
    tool: &'static str,
    written: &'static str,
    method: http::Method,
    /// The route's path as the router matches it, which the call's path must reach.
    pattern: &'static str,
    path: Vec<Piece>,
    places: BTreeMap<String, Place>,
    /// The body's media type, for a method that sends one.
    body: Option<&'static str>,
    /// The handler answers a screen, whose `data` is the output.
    screen: bool,
}

/// A route's written path in pieces.
fn pieces(written: &'static str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = written;
    while let Some(open) = rest.find('{') {
        if open > 0 {
            out.push(Piece::Text(&rest[..open]));
        }
        let close = open + rest[open..].find('}').expect("a route's path closes each parameter");
        let name = &rest[open + 1..close];
        rest = &rest[close + 1..];
        let (name, star) = match name.strip_prefix('*') {
            Some(name) => (name, true),
            None => (name, false),
        };
        out.push(Piece::Param { name, rest: star, text: !rest.is_empty() && !rest.starts_with('/') });
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// `R`'s input to its tool `D` as one object, its definitions in `generator`, where each property goes,
/// and whether its body is a form: its path's and query's parameters as `FromUrl` describes them
/// (a `#[route(query)]` set's each, by its own name), each with its field's doc comment, then its
/// body's fields. A `#[route(prefix)]` family, whose names are data, is not in it, nor, for a write
/// beside a `get`, is a query parameter a request may leave out, which the page reads: the call
/// sends neither. Panics where two have one name (a flattened body field's, which the build's check does not
/// see).
fn route_input<R: RouteToolOf<D>, D>(generator: &mut Generator) -> (Value, BTreeMap<String, Place>, Option<bool>) {
    let mut parameters = crate::route::__private::Parameters {
        generator: std::mem::take(generator),
        required_only: R::__BESIDE_GET,
        ..Default::default()
    };
    R::__describe(&mut parameters);
    *generator = std::mem::take(&mut parameters.generator);
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    let mut places = BTreeMap::new();
    for parameter in parameters.list {
        let name = parameter["name"].as_str().expect("a parameter has a name").to_owned();
        let place = if parameter["in"] == "path" { Place::Path } else { Place::Query };
        let mut schema = parameter["schema"].clone();
        if let Some(doc) = parameter.get("description").and_then(Value::as_str) {
            schema = crate::json::schema::__private::described(schema, doc);
        }
        if parameter.get("required") == Some(&Value::Bool(true)) {
            required.push(Value::String(name.clone()));
        }
        assert!(properties.insert(name.clone(), schema).is_none(), "tool {}: its route reads {name} twice", R::__NAME);
        places.insert(name, place);
    }
    let body = R::__body(generator);
    let form = body.as_ref().map(|(form, _)| *form);
    if let Some((_, schema)) = body {
        let Some(fields) = schema.get("properties").and_then(Value::as_object) else {
            panic!("tool {}: its route's body must be a struct (MCP input schemas are objects)", R::__NAME);
        };
        for (name, field) in fields {
            assert!(
                properties.insert(name.clone(), field.clone()).is_none(),
                "tool {}: {name} is both a path or query parameter of its route and a field of its body",
                R::__NAME
            );
            places.insert(name.clone(), Place::Body);
        }
        if let Some(names) = schema.get("required").and_then(Value::as_array) {
            required.extend(names.iter().cloned());
        }
    }
    let mut input = json!({ "type": "object", "properties": properties, "additionalProperties": false });
    if !required.is_empty() {
        input["required"] = Value::Array(required);
    }
    (input, places, form)
}

/// `R`'s input to its tool `D` as `corten::types` declares it (`Types::tools`): a type for each tool,
/// since a route's two take different ones.
fn route_input_type<R: RouteToolOf<D>, D>(generator: &mut Generator) -> Value {
    generator.define::<(R, D)>(true, R::__INPUT_NAME, |generator| route_input::<R, D>(generator).0)
}

/// The text a scalar argument is written as in a path or a query: a string's own, a number's or a
/// boolean's JSON (`true`, which a form's `bool` reads too); `None` for null, an array or an
/// object.
fn scalar(value: &Value) -> Option<std::borrow::Cow<'_, str>> {
    match value {
        Value::String(text) => Some(std::borrow::Cow::Borrowed(text)),
        Value::Number(number) => Some(std::borrow::Cow::Owned(number.to_string())),
        Value::Bool(flag) => Some(std::borrow::Cow::Borrowed(if *flag { "true" } else { "false" })),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// `value` as a query or a form writes `name`: a scalar once, each of a list's once, null not at
/// all, as a field left out.
fn pairs(serializer: &mut form_urlencoded::Serializer<'_, String>, name: &str, value: &Value) -> Result<(), ToolError> {
    let values = match value {
        Value::Array(values) => values.as_slice(),
        value => std::slice::from_ref(value),
    };
    for value in values {
        match scalar(value) {
            Some(text) => {
                serializer.append_pair(name, &text);
            }
            None if value.is_null() => {}
            None => return Err(ToolError::Invalid(format!("{name}: text, a number, a boolean or a list of them"))),
        }
    }
    Ok(())
}

/// The request a route tool's call sends, made of its arguments: its path's parameters written in
/// as a link writes them, its query's as a link's query, its body's as its handler reads them
/// (JSON, or a form's fields), with what the MCP request forwards. An argument the input does not
/// have is refused, as its schema says (`additionalProperties: false`), as is a value its place
/// cannot carry.
fn route_request(input: &RouteInput, args: Value, forward: Forward) -> Result<crate::http::Request, ToolError> {
    let Value::Object(args) = args else { return Err(ToolError::Invalid("arguments must be an object".into())) };
    let mut query = form_urlencoded::Serializer::new(String::new());
    let mut form = form_urlencoded::Serializer::new(String::new());
    let mut json = serde_json::Map::new();
    let mut in_path = BTreeMap::new();
    for (name, value) in args {
        match input.places.get(&name) {
            None => return Err(ToolError::Invalid(format!("unknown argument `{name}`"))),
            Some(Place::Path) => {
                in_path.insert(name, value);
            }
            Some(Place::Query) => pairs(&mut query, &name, &value)?,
            Some(Place::Body) if input.body == Some(FORM) => pairs(&mut form, &name, &value)?,
            Some(Place::Body) => {
                json.insert(name, value);
            }
        }
    }
    let mut target = String::new();
    for piece in &input.path {
        match piece {
            Piece::Text(text) => target.push_str(text),
            Piece::Param { name, rest, text } => {
                let Some(value) = in_path.get(*name) else {
                    return Err(ToolError::Invalid(format!("missing argument `{name}`")));
                };
                let Some(value) = scalar(value) else {
                    return Err(ToolError::Invalid(format!("{name}: text, a number or a boolean")));
                };
                if !crate::route::write_tool_segment(&value, *rest, *text, &mut target) {
                    return Err(ToolError::Invalid(format!("{name}: {value:?} is no value its route's path can hold")));
                }
            }
        }
    }
    let query = query.finish();
    if !query.is_empty() {
        target.push('?');
        target.push_str(&query);
    }
    let Forward { version, origin, mut headers, mut extensions } = forward;
    // Set by Corten alone: what a middleware reads to tell the call from a client's own request.
    extensions.insert(ToolCall(()));
    let uri = match origin {
        Some((scheme, authority)) => http::Uri::builder().scheme(scheme).authority(authority).path_and_query(target).build(),
        None => http::Uri::try_from(target).map_err(http::Error::from),
    }
    .map_err(ToolError::internal)?;
    let content = match input.body {
        None => Vec::new(),
        Some(FORM) => form.finish().into_bytes(),
        Some(_) => serde_json::to_vec(&json).map_err(ToolError::internal)?,
    };
    headers.insert(header::ACCEPT, HeaderValue::from_static(crate::api::JSON));
    if let Some(media) = input.body {
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(media));
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(content.len()));
    }
    let mut request = crate::http::Request::new(crate::http::Body::from(content));
    *request.method_mut() = input.method.clone();
    *request.uri_mut() = uri;
    *request.version_mut() = version;
    *request.headers_mut() = headers;
    *request.extensions_mut() = extensions;
    Ok(request)
}

/// The most of a route's failure the endpoint reads for its Problem Details `detail`: a document
/// Corten writes is far smaller; past it, the status's reason is the message.
const PROBLEM_LIMIT: usize = 64 * 1024;

/// Whether a response's `Content-Type` is the media type `media` (its parameters aside, in any case).
/// Read as bytes: a media type is ASCII, and the whitespace around one is a space or a tab.
fn is_media(headers: &HeaderMap, media: &str) -> bool {
    headers.get(header::CONTENT_TYPE).is_some_and(|value| {
        let value = value.as_bytes();
        let end = value.iter().position(|&byte| byte == b';').unwrap_or(value.len());
        value[..end].trim_ascii().eq_ignore_ascii_case(media.as_bytes())
    })
}

/// A route tool's call: its request sent through the app's routes to its route, through the
/// stages a client's request to that URL goes through, and the answer read as the tool's output
/// (a screen's `data`) or, for a failure, as the tool's failure ([`route_refusal`]). The status and
/// the media type are read before the body: a success that is not JSON is the tool's internal
/// error, its body not read. Its output is read whole, as a tool's written by a closure is, and
/// parsed, so what goes into the JSON-RPC envelope is one JSON value, whatever a middleware did to
/// the route's bytes; a release build does not parse again what Corten's own writer wrote and
/// nothing took since ([`crate::body::Body::json`]). Arguments that give a path another of the app's routes answers (`new`
/// beside `{id}`) are the caller's to correct, `Invalid`; a route the app does not serve is the
/// app's fault, `Internal`, whatever the arguments. The request is sent as this is called, not
/// when its future is first polled, so a call borrows the routes and the tool's input for that
/// long and takes no count on either, which every worker's calls would write.
fn route_call(
    input: &RouteInput,
    args: Value,
    forward: Forward,
    routes: &crate::router::Reentry,
) -> impl Future<Output = Result<String, Ran>> + Send + use<> {
    let answering = route_send(input, args, forward, routes);
    let screen = input.screen;
    async move { route_output(answering.map_err(Ran::Corten)?, screen).await }
}

/// Sends a route tool's request to its route ([`route_call`]): the route's answer on its way. The
/// app's access log saw the MCP request alone, so with it on this request writes an event of its
/// own ([`crate::access::ToolLine`]); one that reaches no route writes none.
fn route_send(
    input: &RouteInput,
    args: Value,
    forward: Forward,
    routes: &crate::router::Reentry,
) -> Result<crate::router::Answering, ToolError> {
    let request = route_request(input, args, forward)?;
    // An API whose prefix holds the path may answer it in the route's place, as an unknown URL.
    let line = routes.logs_calls().and_then(|scopes| {
        let route = (!scopes.foreign(input.pattern, request.uri().path())).then_some(input.written);
        crate::access::ToolLine::start(&request, input.tool, route)
    });
    let answering = routes.answer(request, input.pattern).map_err(|unreached| {
        match unreached {
            crate::router::Unreached::NotServed => ToolError::internal("the app serves no route at the tool's path"),
            crate::router::Unreached::Elsewhere { path, other: true } => ToolError::Invalid(format!(
                "they give the path {path}, which another of the app's routes answers, not this tool's: give a path argument another value"
            )),
            crate::router::Unreached::Elsewhere { path, other: false } => {
                ToolError::Invalid(format!("they give the path {path}, which no route of the app's answers"))
            }
        }
    })?;
    Ok(match line {
        Some(line) => line.around(answering),
        None => answering,
    })
}

/// A route tool's output, read from its route's answer ([`route_call`]), a screen's when `screen`.
async fn route_output(answering: crate::router::Answering, screen: bool) -> Result<String, Ran> {
    // The MCP request's connection keeps that request's deadline for its shutdown; the route's
    // deadline stage, which tells a connection its route's, does not reach it.
    let (parts, body) = crate::client::Unbound(answering).await.into_parts();
    if !parts.status.is_success() {
        return Err(route_refusal(parts, body).await);
    }
    if !is_media(&parts.headers, crate::api::JSON) {
        let media = parts.headers.get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or("");
        return Err(Ran::Corten(ToolError::internal(format!("its route answered {media:?}, not JSON"))));
    }
    let json_well_formed = body.json_well_formed();
    let body = crate::body::to_bytes(body, usize::MAX).await.map_err(|error| Ran::Corten(ToolError::internal(error)))?;
    if screen {
        #[derive(serde::Deserialize)]
        struct Screen<'a> {
            #[serde(borrow)]
            data: &'a serde_json::value::RawValue,
        }
        // The whole screen is parsed, its data as one value.
        let screen: Screen<'_> = serde_json::from_slice(&body)
            .map_err(|error| Ran::Corten(ToolError::internal(format!("its route's screen has no data: {error}"))))?;
        Ok(screen.data.get().to_owned())
    } else {
        if cfg!(debug_assertions) || !json_well_formed {
            serde_json::from_slice::<serde::de::IgnoredAny>(&body).map_err(|error| {
                Ran::Corten(ToolError::internal(format!("its route answered JSON that does not parse: {error}")))
            })?;
        }
        String::from_utf8(body.into()).map_err(|error| Ran::Corten(ToolError::internal(error)))
    }
}

/// A route's failure, read from its head and, for its Problem Details `detail` (at most
/// [`PROBLEM_LIMIT`]), its body. A 401 is the endpoint's own 401 ([`Ran::Unauthorized`], where the
/// MCP request sent no bearer token the endpoint took; the tool's failure where it did) with the
/// challenge the route sent when Corten can read it (one [`crate::Refused::unauthorized`] wrote),
/// its `Bearer` one when it sent several, since an MCP client gets a bearer token, so
/// a client without a token learns where to get one, and a 403 whose `Bearer` challenge says
/// `error="insufficient_scope"` is the endpoint's 403 for that scope, as a closure tool's
/// [`ToolError::InsufficientScope`] is (both HTTP statuses, as `docs/design.md#choice-tool-caller`
/// makes a refusal of a caller). Another status is the tool's failure ([`route_failure`]).
async fn route_refusal(parts: http::response::Parts, body: crate::http::Body) -> Ran {
    let problem = is_media(&parts.headers, crate::api::JSON) || is_media(&parts.headers, "application/problem+json");
    let detail = if problem {
        crate::body::to_bytes(body, PROBLEM_LIMIT)
            .await
            .ok()
            .and_then(|body| serde_json::from_slice::<Value>(&body).ok())
            .and_then(|problem| problem.get("detail").and_then(Value::as_str).map(str::to_owned))
    } else {
        None
    };
    let mut challenges = parts.headers.get_all(header::WWW_AUTHENTICATE).iter().filter_map(crate::Challenge::read);
    match parts.status {
        StatusCode::UNAUTHORIZED => {
            // The first `Bearer` challenge, or else the first readable one.
            let mut first = None;
            let challenge = loop {
                match challenges.next() {
                    Some(challenge) if challenge.is_bearer() => break Some(challenge),
                    Some(challenge) => {
                        first.get_or_insert(challenge);
                    }
                    None => break first,
                }
            };
            Ran::Unauthorized(Box::new(Unauthorized { challenge, message: detail }))
        }
        StatusCode::FORBIDDEN => {
            match challenges
                .find(|challenge| challenge.is_bearer() && challenge.get("error").as_deref() == Some("insufficient_scope"))
            {
                Some(challenge) => Ran::Scope(challenge.get("scope").filter(|scope| scope.split(' ').all(scope_token))),
                None => Ran::Tool(route_failure(parts.status, None, detail)),
            }
        }
        status => Ran::Tool(route_failure(status, parts.headers.get(header::RETRY_AFTER), detail)),
    }
}

/// A status that says a service the server calls failed.
fn upstream(status: StatusCode) -> bool {
    matches!(status, StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT)
}

/// A route's failure as its tool's, by its status (but a 401, and a 403 for a scope,
/// [`route_refusal`]), with the Problem Details `detail` the route answered a data client with as the
/// message, or the status's reason: 409, 410, 412 and 429 a state that moved on; 403 a caller the
/// route refused, as it found it from the forwarded request; 502, 503 and 504 a service it calls;
/// a redirect no result; another 4xx an argument the agent corrects; anything else the route's
/// internal error, logged, not sent. A 429's or a 503's `Retry-After`, which says when to try
/// again for both (RFC 9110, 10.2.3), is kept in the message, the one place a tool's failure
/// can say it.
fn route_failure(status: StatusCode, retry_after: Option<&HeaderValue>, detail: Option<String>) -> ToolError {
    let mut message = detail.unwrap_or_else(|| status.canonical_reason().unwrap_or("request failed").to_owned());
    if matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE) {
        if let Some(retry_after) = retry_after.and_then(|value| value.to_str().ok()) {
            message.push_str("; Retry-After: ");
            message.push_str(retry_after);
        }
    }
    match status {
        StatusCode::CONFLICT | StatusCode::GONE | StatusCode::PRECONDITION_FAILED | StatusCode::TOO_MANY_REQUESTS => {
            ToolError::Refused(message)
        }
        StatusCode::FORBIDDEN => ToolError::Forbidden(message),
        status if upstream(status) => ToolError::Upstream(message),
        status if status.is_redirection() => ToolError::Invalid("its route answered a redirect, which is no tool result".into()),
        status if status.is_client_error() => ToolError::Invalid(message),
        status => ToolError::internal(format!("its route answered {status}: {message}")),
    }
}

/// A route's 401, which the endpoint answers as its own ([`route_refusal`]): the challenge it sent,
/// when Corten can read it, and its message.
struct Unauthorized {
    challenge: Option<crate::Challenge>,
    message: Option<String>,
}

/// Why a tool's call ended without its output: what the tool answered, or Corten's reading of its
/// input or writing of its output, which is no tool's own answer.
enum Ran {
    Tool(ToolError),
    Corten(ToolError),
    /// A route tool's route answered 401: the endpoint's 401, or the tool's failure on an endpoint
    /// that found a caller for a request that sent a bearer token. Boxed, so the result every tool's
    /// call carries stays as small as it was without it.
    Unauthorized(Box<Unauthorized>),
    /// A route tool's route answered 403 for a scope, which it names when it can be sent: the
    /// endpoint's 403 for it.
    Scope(Option<String>),
}

/// Where an MCP client gets a token for the endpoint: its OAuth 2.0 protected-resource metadata
/// (RFC 9728), given to [`Tools::authorization`]. Corten serves it as JSON at the endpoint's
/// well-known path (`/.well-known/oauth-protected-resource/mcp` for `/mcp`), and every 401 the
/// endpoint answers names it: the challenge the caller's [`Identify`](crate::Identify) refused with
/// gets `resource_metadata="https://cards.example/.well-known/oauth-protected-resource/mcp"`, and
/// to a `Bearer` challenge `scope` when [`Authorization::scopes`] lists some (RFC 6750 3), unless it
/// names them itself.
///
/// The document's `resource` is the endpoint's URL, the origin and the path of the route it is
/// for (`https://cards.example/mcp`), which the caller's `Identify` takes from
/// [`Authorization::resource`], kept in the routes' state, to refuse a token issued for another
/// server, as the spec requires:
///
/// ```
/// use corten::{agent::{Authorization, Tools}, caller, http::request::Parts, prelude::*};
///
/// #[derive(Route)]
/// #[route("/mcp")]
/// struct Mcp;
///
/// /// The tools' routes' state: the audience a token must be issued for.
/// #[derive(Clone)]
/// struct Audience(String);
///
/// #[derive(Clone, Hash)]
/// struct Agent(String);
///
/// # fn subject(_: &str, _: &str) -> Option<String> { Some("ann".into()) }
/// impl Identify<Audience> for Agent {
///     async fn identify(parts: &Parts, audience: &Audience) -> Result<Self, Refused> {
///         // A real app checks the token's signature, expiry and audience here.
///         let subject = caller::bearer(&parts.headers).and_then(|token| subject(token, &audience.0));
///         subject.map(Agent).ok_or_else(|| Refused::unauthorized(Challenge::bearer("cards")))
///     }
/// }
///
/// #[derive(corten::FromJson)]
/// struct Nothing {}
/// #[derive(corten::ToJson)]
/// struct Who { name: String }
///
/// let authorization = Authorization::new::<Mcp>("https://cards.example", "https://auth.example").scopes(&["inventory:read"]);
/// let audience = Audience(authorization.resource().to_string());
/// assert_eq!(audience.0, "https://cards.example/mcp");
/// let tools = Tools::new("card-market", "1.0")
///     .authorization(authorization)
///     .read_tool("whoami", "Who the token names", |Caller(agent): Caller<Agent>, _: Nothing| async move {
///         Ok(Who { name: agent.0 })
///     });
/// let methods: corten::Methods<Audience, corten::agent::Endpoint> = tools.route();
/// # let _ = (methods, audience);
/// ```
///
/// The endpoint's path is the route's, a fixed path without a trailing slash, or the app does not
/// build:
///
/// ```compile_fail,E0080
/// use corten::{agent::Authorization, prelude::*};
///
/// #[derive(Route)]
/// #[route("/mcp/{tenant}")]
/// struct Mcp;
///
/// let _ = Authorization::new::<Mcp>("https://cards.example", "https://auth.example");
/// ```
///
/// The origin and the issuers are checked when they are given (an `https` URL, or `http` on
/// `localhost` or a loopback address for development; no path on the origin), so a typo is a
/// startup panic, not a document a client cannot use:
///
/// ```should_panic
/// # use corten::prelude::*;
/// # #[derive(Route)]
/// # #[route("/mcp")]
/// # struct Mcp;
/// corten::agent::Authorization::new::<Mcp>("https://cards.example/mcp", "https://auth.example");
/// ```
#[derive(Clone, Debug)]
pub struct Authorization {
    /// The endpoint's route path, which the route it is mounted at must have.
    path: &'static str,
    origin: String,
    resource: String,
    servers: Vec<String>,
    scopes: Vec<String>,
}

impl Authorization {
    /// The endpoint at route `R`, served on the app's origin as clients reach it
    /// (`https://cards.example`, from the deployment's settings), and the issuer of an
    /// authorization server that issues its tokens (`https://auth.example`). Mounted at another
    /// route, the app panics at startup.
    pub fn new<R: crate::Route>(origin: &str, server: &str) -> Self {
        const {
            assert!(
                resource_path(R::PATH),
                "corten: an MCP endpoint with an Authorization has a fixed path without a trailing slash (the note below names the route)"
            )
        };
        let origin = origin.strip_suffix('/').unwrap_or(origin);
        let origin = web_origin(origin)
            .unwrap_or_else(|| panic!("corten: Authorization::new takes the app's origin, a scheme and a host like https://cards.example, not {origin:?}"));
        let resource = if R::PATH == "/" { format!("{origin}/") } else { format!("{origin}{}", R::PATH) };
        Authorization { path: R::PATH, origin, resource, servers: Vec::new(), scopes: Vec::new() }.server(server)
    }

    /// The endpoint's URL, the `resource` its tokens are issued for (RFC 8707): what the token
    /// check compares a token's audience with.
    pub fn resource(&self) -> &str {
        &self.resource
    }

    /// Another authorization server whose tokens the endpoint takes; the client picks one.
    pub fn server(mut self, server: &str) -> Self {
        let (at, path) = server.find("://").map_or((server, ""), |scheme| match server[scheme + 3..].find('/') {
            Some(slash) => server.split_at(scheme + 3 + slash),
            None => (server, ""),
        });
        let issuer = web_origin(at).filter(|_| path.bytes().all(|b| b.is_ascii_graphic() && !b"\"\\?#".contains(&b)));
        let issuer = issuer.unwrap_or_else(|| {
            panic!("corten: an authorization server is its issuer URL, like https://auth.example, not {server:?}")
        });
        self.servers.push(format!("{issuer}{path}"));
        self
    }

    /// The scopes a client asks for to use the endpoint (`scopes_supported`), sent with every
    /// 401 as `scope` too; a call that needs more answers [`ToolError::InsufficientScope`].
    pub fn scopes(mut self, scopes: &[&str]) -> Self {
        for scope in scopes {
            assert!(scope_token(scope), "corten: a scope is printable ASCII with no space, quote or backslash, not {scope:?}");
            self.scopes.push(scope.to_string());
        }
        self
    }

    /// The metadata's route for an endpoint at `path`, and the 401's challenge into `challenge`.
    fn serve(&self, path: &'static str, challenge: &OnceLock<Protected>) -> (String, crate::router::MethodSet) {
        assert!(
            path == self.path,
            "corten: the MCP endpoint is mounted at {path:?}, but its Authorization was made for the route at {:?}, the resource its tokens name",
            self.path
        );
        // RFC 9728 3.1: the well-known path goes between the host and the resource's path.
        let well_known = format!("/.well-known/oauth-protected-resource{}", path.trim_end_matches('/'));
        let metadata = format!("{}{well_known}", self.origin);
        let scope = (!self.scopes.is_empty()).then(|| self.scopes.join(" "));
        let mut unauthorized = crate::Challenge::scheme("Bearer").param("resource_metadata", &metadata);
        if let Some(scope) = &scope {
            unauthorized = unauthorized.param("scope", scope);
        }
        assert!(challenge.set(Protected { metadata, scope, unauthorized }).is_ok(), "corten: an MCP endpoint is mounted once");
        let mut document = json!({
            "resource": self.resource,
            "authorization_servers": self.servers,
            "bearer_methods_supported": ["header"],
        });
        if !self.scopes.is_empty() {
            document["scopes_supported"] = json!(self.scopes);
        }
        let document = Bytes::from(document.to_string());
        // Public and read without credentials, so a client in a browser on any site may read it,
        // with the headers it sends (its preflight answered).
        let route = crate::router::get(move || {
            let document = document.clone();
            async move {
                let headers = [
                    (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
                    (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600")),
                    (header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*")),
                ];
                (headers, document).into_response()
            }
        })
        .options(|request: crate::http::Request| async move {
            let mut res = StatusCode::NO_CONTENT.into_response();
            let out = res.headers_mut();
            out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
            out.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET"));
            if let Some(asked) = request.headers().get(header::ACCESS_CONTROL_REQUEST_HEADERS) {
                out.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, asked.clone());
            }
            res
        });
        (well_known, route)
    }
}

/// A route path an endpoint's resource can be made from: fixed, with no trailing slash but `/`.
const fn resource_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.is_empty() || bytes[0] != b'/' || (bytes.len() > 1 && bytes[bytes.len() - 1] == b'/') {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' || bytes[i] == b'?' || bytes[i] == b'#' {
            return false;
        }
        i += 1;
    }
    true
}

/// `https://host[:port]`, lowercase and without its default port, or `http://` on `localhost`
/// or a loopback address; `None` for anything else (a path, a bad port, another scheme).
fn web_origin(origin: &str) -> Option<String> {
    parse_origin(origin, false)
}

/// [`web_origin`], and with `sockets` `wss://` too, and `ws://` on `localhost` or a loopback
/// address. A host is a name (no `*`), an IPv4 or a bracketed IPv6 address, a port a non-zero
/// `u16`. A host whose last label is a number is an IPv4 address, read and written as the URL
/// parser reads and writes one (`127.1` is `127.0.0.1`), or refused (`999.0.0.1`, `cards.123`),
/// as the browser's `new URL` refuses it.
fn parse_origin(origin: &str, sockets: bool) -> Option<String> {
    let origin = origin.to_ascii_lowercase();
    let (scheme, at) = origin.split_once("://")?;
    let (host, port) = match at.rsplit_once(':') {
        Some((host, _)) if !host.ends_with(']') && host.contains(':') => (at, None),
        Some((host, port)) => (host, Some(port)),
        None => (at, None),
    };
    let named = !host.is_empty()
        && !host.starts_with(['.', '-'])
        && !host.contains("..")
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    let v6 = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).and_then(|h| h.parse::<std::net::Ipv6Addr>().ok());
    if !named && v6.is_none() {
        return None;
    }
    let v4 = match named.then(|| ipv4_host(host)).flatten() {
        Some(Some(ip)) => Some(ip),
        Some(None) => return None,
        None => None,
    };
    let host = v4.map_or_else(|| host.to_string(), |ip| ip.to_string());
    // Parsed, so `:0443` is the default port and `:08443` is written `:8443`.
    let port = match port {
        None => None,
        Some(port) if port.bytes().all(|b| b.is_ascii_digit()) => Some(port.parse::<u16>().ok().filter(|port| *port != 0)?),
        Some(_) => return None,
    };
    // A name that only starts like an address (`127.attacker.example`) is a name.
    let loopback = host == "localhost"
        || host.ends_with(".localhost")
        || v6.is_some_and(|ip| ip.is_loopback())
        || v4.is_some_and(|ip| ip.is_loopback());
    let default = match scheme {
        "https" => 443,
        "wss" if sockets => 443,
        "http" if loopback => 80,
        "ws" if sockets && loopback => 80,
        _ => return None,
    };
    Some(match port.filter(|port| *port != default) {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// The IPv4 address the WHATWG URL parser reads `host` (a lowercase name) as when its last label,
/// before a trailing `.`, is a number (digits, or `0x` and hex digits): `Some(None)` when the
/// parser refuses it (`999.0.0.1`, `1.2.3.4.5`, `cards.123`), `None` for a name. Each label is
/// a decimal, octal (`0` first) or hex (`0x` first) number, and the last fills what the others
/// leave (`127.1` is `127.0.0.1`).
fn ipv4_host(host: &str) -> Option<Option<std::net::Ipv4Addr>> {
    let host = host.strip_suffix('.').unwrap_or(host);
    // A label's value, `u64::MAX` for one past every bound; `None` for a label that is no number.
    let number = |label: &str| -> Option<u64> {
        let (digits, radix) = match label.strip_prefix("0x") {
            Some(hex) => (hex, 16),
            None if label.len() > 1 && label.starts_with('0') => (&label[1..], 8),
            None => (label, 10),
        };
        if label.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
            return None;
        }
        Some(if digits.is_empty() { 0 } else { u64::from_str_radix(digits, radix).unwrap_or(u64::MAX) })
    };
    let last = host.rsplit('.').next().unwrap_or(host);
    let ends_in_number = (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit())) || number(last).is_some();
    if !ends_in_number {
        return None;
    }
    let Some(numbers) = host.split('.').map(number).collect::<Option<Vec<u64>>>().filter(|n| n.len() <= 4) else {
        return Some(None);
    };
    let (last, rest) = numbers.split_last()?;
    if rest.iter().any(|n| *n > 255) || *last >= 1 << (8 * (5 - numbers.len())) {
        return Some(None);
    }
    let address = rest.iter().enumerate().fold(*last, |address, (i, n)| address + (n << (8 * (3 - i))));
    Some(u32::try_from(address).ok().map(std::net::Ipv4Addr::from))
}

/// RFC 6749's `scope-token`: printable ASCII but space, `"` and `\`.
fn scope_token(scope: &str) -> bool {
    !scope.is_empty() && scope.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')
}

/// What a refusal names, once the endpoint is mounted with an [`Authorization`]: the protected
/// resource's metadata (RFC 9728).
struct Protected {
    /// The metadata document's URL.
    metadata: String,
    /// The scopes a client asks for, space separated, when [`Authorization::scopes`] lists some.
    scope: Option<String>,
    /// The 401's `WWW-Authenticate` for a caller sent to sign in, which names no challenge.
    unauthorized: crate::Challenge,
}

/// The MIME type of an MCP App's document (MCP Apps 2026-01-26, "UI Resource Format").
const APP_MIME_TYPE: &str = "text/html;profile=mcp-app";

/// The MCP Apps extension's identifier, under `extensions` in `initialize`'s capabilities.
const APP_EXTENSION: &str = "io.modelcontextprotocol/ui";

/// A tool's view: an [MCP Apps] `ui://` resource, the HTML document at `ui://{endpoint}/{name}`
/// that an agent host reads with `resources/read` and renders in a sandboxed frame for the result
/// of each tool that names it ([`Ui::shows`], [`Ui::owns`]). Given to [`Tools::ui`]; the type is
/// named for the spec's `_meta.ui`.
///
/// A host that renders MCP Apps reads the tool's `_meta.ui.resourceUri` in `tools/list`; one that
/// does not still gets the call's text and `structuredContent`, as from any tool, so a view adds
/// to a tool and never replaces its result. The host's frame loads nothing from another origin
/// unless the view names it, in the spec's own lists ([`Ui::loads`], [`Ui::connects`],
/// [`Ui::frames`], [`Ui::base`]).
///
/// The name is one segment of the URI's path, in lowercase, checked when it is given:
///
/// ```should_panic
/// corten::agent::Ui::new("items/card", "<!doctype html><title>Item</title>");
/// ```
///
/// An origin is `https://` and a host, with perhaps a port (`http://` only on `localhost` or a
/// loopback address; a name or an IPv4 address, since a policy's source cannot hold an IPv6
/// one), checked when it is given, so a source a page's policy takes but the spec's
/// lists do not panics:
///
/// ```should_panic
/// corten::agent::Ui::new("item", "<!doctype html><title>Item</title>").loads("'self'");
/// ```
///
/// A permission is one the spec names, by its type, so a page's [`Feature`] does not build:
///
/// ```compile_fail,E0308
/// use corten::agent::Ui;
/// let _ = Ui::new("map", "<!doctype html><title>Map</title>").allow(corten::security::Feature::Camera);
/// ```
///
/// [MCP Apps]: https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx
/// [`Feature`]: crate::security::Feature
#[derive(Clone, Debug)]
pub struct Ui {
    name: String,
    title: Option<String>,
    description: Option<String>,
    html: String,
    /// The tools it shows, each with whether only the view may call it (`visibility: ["app"]`).
    shows: Vec<(String, bool)>,
    border: Option<bool>,
    /// `resourceDomains`, `connectDomains`, `frameDomains` and `baseUriDomains`, each origin once,
    /// as [`parse_origin`] writes it.
    loads: Vec<String>,
    connects: Vec<String>,
    frames: Vec<String>,
    bases: Vec<String>,
    /// The `permissions` it asks for, each once.
    permissions: Vec<Permission>,
    /// Written by [`Ui::view`], whose document's own policy loads nothing, so it declares no origin.
    written: bool,
}

/// A permission a view asks the host for (MCP Apps' `permissions`); a host may refuse it, so the
/// view checks for it before it uses the feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Permission {
    /// `camera`: `getUserMedia` video.
    Camera,
    /// `microphone`: `getUserMedia` audio.
    Microphone,
    /// `geolocation`: the user's location.
    Geolocation,
    /// `clipboardWrite`: writing to the clipboard (`navigator.clipboard.writeText`).
    ClipboardWrite,
}

impl Permission {
    /// Its key in `permissions`.
    const fn key(self) -> &'static str {
        match self {
            Permission::Camera => "camera",
            Permission::Microphone => "microphone",
            Permission::Geolocation => "geolocation",
            Permission::ClipboardWrite => "clipboardWrite",
        }
    }
}

impl Ui {
    /// A view named `name`, one segment of a URI's path in lowercase (`item`, `price-chart`), whose
    /// document is `html`, a whole HTML document the host renders as it is. The name is the
    /// resource's `name` in `resources/list`, the identifier MCP gives programs; [`Ui::title`] is
    /// the one for people.
    pub fn new(name: &str, html: impl Into<String>) -> Self {
        assert!(
            path_segment(name),
            "corten: a view's name is one segment of its ui:// URI's path (lowercase letters, digits and \
             -._~!$&'()*+,;=:@, and not . or ..), not {name:?}"
        );
        Ui {
            name: name.into(),
            title: None,
            description: None,
            html: html.into(),
            shows: Vec::new(),
            border: None,
            loads: Vec::new(),
            connects: Vec::new(),
            frames: Vec::new(),
            bases: Vec::new(),
            permissions: Vec::new(),
            written: false,
        }
    }

    /// A view named `name` whose document Corten writes from `document`, an `html!` document with
    /// `<Corten />` after its `<title>`, as a page's: Corten puts the stylesheets of `components`
    /// (the view's own and its token files, as `App::components` takes them) and the scripts its
    /// render used into it, inline, with the view runtime and `corten/host`, and a policy that
    /// allows those two elements and nothing else, so the document loads nothing in the host's
    /// frame. Its links open in the user's browser through the host, from `origin`, the app's
    /// own (`https://cards.example`), read as [`Ui::loads`] reads one (`https` and a host with
    /// perhaps a non-zero port, `http` only on `localhost` or a loopback address, a host whose last
    /// label is a number an IPv4 address the URL parser reads) and written lowercase without its
    /// default port. Written once, as the app starts.
    ///
    /// The host reads the document before any call and without its arguments, so the view is a
    /// shell its script fills from the tool's result (`shown` in `corten/host`). What the document
    /// cannot hold panics here, naming it: another `origin`, a document that does not start with
    /// `<!DOCTYPE html>` (a browser would draw it in quirks mode) or has no `<Corten />`, a live part
    /// (`<corten-live>`), a part to read again (`ReadAgain`), a `data-patch` form, a script module
    /// the render used that none of `components` has, a handler that takes a format, a field or an
    /// upload's progress, a script that imports another module than `corten`, `corten/host` and
    /// `corten/views` (or imports from them other than by name), or exports other than
    /// `export function` and `export async function`, a `style` attribute, a
    /// `<meta http-equiv="refresh">` (navigation, which the policy does not govern), a stylesheet's
    /// `@import`, a stylesheet or script with `</script`, `</style`, `<!--` or a NUL in it, and
    /// anything in the markup or a stylesheet that would make a request the document's policy
    /// blocks, but for one exception: a form's address (`action`, `formaction`), whose post the
    /// policy refuses as it is sent. A link's `ping` and an `attributionsrc` are refused whatever
    /// they hold. The policy allows `data:` only for images and fonts, so a `data:` URL is held
    /// only as one: an `<img>`'s, an `<input>`'s or a `<mglyph>`'s `src`, a `poster`, each
    /// candidate of a `srcset`, a `background` (on any element), the `href` of SVG's `image` and
    /// `feImage`, a CSS image (`background-image`, `content`, `cursor`, `list-style-image`,
    /// `border-image`, a mask without a `#`) and an `@font-face` rule's `src`. A reference to the
    /// document's own element (`#id`) is held only where it names one: an `href` on any element but
    /// `<a>` and `<area>` (not checked: they are where the user goes) and SVG's `image` and
    /// `feImage` (which fetch it as an image), as on `<use>` or a gradient, and the `url(..)` of a
    /// paint server, filter, clip path, marker or mask (`fill`, `stroke`, `clip-path`) in a
    /// stylesheet or an SVG presentation attribute. Anything else is refused: a `<video>`'s, an
    /// `<audio>`'s, a `<source>`'s or a `<track>`'s `src`, a `data:` URL as a paint server or in a
    /// `<use>`, a `url(..)` in a custom property, an image a `var()` gives, and an SVG animation
    /// (`set`, `animate` and the rest) that sets an attribute that loads, or sets a presentation
    /// attribute to a URL its property refuses. A stylesheet's `url(..)`, `src(..)`, `image(..)`
    /// and `image-set(..)` are read as CSS Syntax reads them (`\75 rl(` is a `url(`), each by the
    /// declaration it is in. A named character reference other than `&amp;`, `&lt;`, `&gt;`,
    /// `&quot;` and `&apos;` in what is checked is refused (write the character or a numeric
    /// reference). Markup is read as the HTML tokenizer reads it, and what it reads as text in HTML
    /// and as elements in an `<svg>` or a `<math>` (the content of a `<title>`, a `<textarea>` or a
    /// `<noscript>`, a `<![CDATA[`) is read both ways. Markup that would take more than 16 reads of
    /// its length to check (a quoted value in such text that holds `<` or `>`, which each reading
    /// reads again) is refused.
    /// Since the document loads nothing, [`Ui::loads`], [`Ui::connects`], [`Ui::frames`] and
    /// [`Ui::base`] panic on such a view. A top-level `await` in a script is not refused, but stops
    /// every script of the document: keep `await` inside functions.
    ///
    /// ```should_panic
    /// use corten::prelude::*;
    ///
    /// let patch = html! {
    ///     <!DOCTYPE html>
    ///     <html lang="en"><head><title>"Item"</title><Corten /></head>
    ///     <body><main><form method="post" data-patch><button>"Save"</button></form></main></body></html>
    /// };
    /// corten::agent::Ui::view("item", "https://cards.example", &[], patch);
    /// ```
    pub fn view(name: &str, origin: &str, components: &[crate::Component], document: impl crate::Document) -> Self {
        let mut ui = Ui::new(name, String::new());
        let written =
            view::document(name, origin, components, &document).unwrap_or_else(|why| panic!("corten: the view {name}: {why}"));
        ui.html = written.html;
        ui.written = true;
        ui
    }

    /// Panics for `method` on a view [`Ui::view`] wrote: its document's own policy
    /// (`default-src 'none'`) would refuse whatever an origin the host allows serves.
    fn declares(&self, method: &str) {
        assert!(
            !self.written,
            "corten: the view {}: Ui::{method} names an origin, and Ui::view writes a document that loads nothing \
             (its policy is default-src 'none'): put what it needs in the document, or write the document with Ui::new",
            self.name
        );
    }

    /// The view's name for people (`title` in `resources/list`), which a host may show.
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.into());
        self
    }

    /// What the view is for, which `resources/list` gives hosts beside its name.
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows the result of the endpoint's tool `tool`, which the agent and the view may both
    /// call. Several tools may show one view; a tool shows one, and a view shows one at least.
    pub fn shows(mut self, tool: &str) -> Self {
        self.shows.push((tool.into(), false));
        self
    }

    /// Shows `tool`, which only the view calls (a refresh, a page of results): hosts keep it out
    /// of the agent's list of tools (`visibility: ["app"]`). It is listed to every client, and a
    /// caller that sends `tools/call` for it is answered as for any tool, so it is no more private
    /// than the others.
    pub fn owns(mut self, tool: &str) -> Self {
        self.shows.push((tool.into(), true));
        self
    }

    /// Whether the host draws a border and background around the view (`prefersBorder`);
    /// unset, the host decides.
    pub fn border(mut self, border: bool) -> Self {
        self.border = Some(border);
        self
    }

    /// An origin the view loads static resources from (`resourceDomains`), like
    /// `https://cdn.example`. Hosts allow it for scripts, stylesheets, images, fonts and media
    /// alike (the spec has one list for all of them), so an origin named here for its images may
    /// also run scripts in the view: name only one the app trusts with its scripts.
    pub fn loads(mut self, origin: &str) -> Self {
        self.declares("loads");
        add_origin(&mut self.loads, "loads", origin, false);
        self
    }

    /// An origin the view's `fetch`, `XMLHttpRequest`, `EventSource` and `WebSocket` may reach
    /// (`connectDomains`): `https://` or `wss://`, or `http://` or `ws://` on `localhost` or a
    /// loopback address. The view runs on the host's sandbox origin, which each host chooses, so
    /// an API it calls with `fetch` allows that origin by CORS.
    pub fn connects(mut self, origin: &str) -> Self {
        self.declares("connects");
        add_origin(&mut self.connects, "connects", origin, true);
        self
    }

    /// An origin the view may show in an `<iframe>` (`frameDomains`).
    pub fn frames(mut self, origin: &str) -> Self {
        self.declares("frames");
        add_origin(&mut self.frames, "frames", origin, false);
        self
    }

    /// An origin the view's `<base href>` may name (`baseUriDomains`); with none named, the host
    /// allows only the view's own origin (`base-uri 'self'`).
    pub fn base(mut self, origin: &str) -> Self {
        self.declares("base");
        add_origin(&mut self.bases, "base", origin, false);
        self
    }

    /// A permission the view asks the host for (`permissions`), which a host may refuse.
    pub fn allow(mut self, permission: Permission) -> Self {
        if !self.permissions.contains(&permission) {
            self.permissions.push(permission);
        }
        self
    }
}

/// Adds `origin` to `list` once, as [`parse_origin`] writes it, given to `Ui::{method}`, which
/// takes `ws://` and `wss://` when `sockets`: panics, naming both, for anything else.
fn add_origin(list: &mut Vec<String>, method: &str, origin: &str, sockets: bool) {
    let Some(parsed) = parse_origin(origin, sockets) else {
        let schemes = if sockets {
            "https:// or wss://, or http:// or ws:// on localhost or a loopback address"
        } else {
            "https://, or http:// on localhost or a loopback address"
        };
        panic!(
            "corten: a view's Ui::{method} takes an origin, {schemes}, a host and perhaps a port, with no \
             path or wildcard, not {origin:?}"
        );
    };
    // CSP's `host-source` has no IP literal, so a host would drop the source and the view would
    // load nothing from it.
    assert!(
        !parsed.contains('['),
        "corten: a view's Ui::{method} cannot name an IPv6 address, which a Content-Security-Policy source \
         cannot hold; use localhost or 127.0.0.1, not {origin:?}"
    );
    if !list.contains(&parsed) {
        list.push(parsed);
    }
}

/// Whether `name` is one segment of a URI's path in lowercase (RFC 3986 `segment-nz` without
/// percent-encoding or capitals, so the URI a host reads is the one written, and not a dot
/// segment).
fn path_segment(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-._~!$&'()*+,;=:@".contains(&b))
}

/// Whether the endpoint's name can be its views' `ui://` authority (RFC 3986 `reg-name` in
/// lowercase, which a host may make it, without percent-encoding).
fn authority(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-._~!$&'()*+,;=".contains(&b))
}

/// An endpoint's views, checked and written when its route is made.
struct Served {
    /// `resources/list`'s result.
    list: String,
    /// Each view's `resources/read` result, by its URI.
    read: BTreeMap<String, String>,
    /// The `_meta` of each tool a view shows, by the tool's name.
    meta: BTreeMap<String, Value>,
}

impl Served {
    /// `views` of the endpoint `name`, whose tools are `tools`: panics, naming them, for an
    /// endpoint name that cannot be the views' authority, two views at one URI, a view that shows
    /// no tool or one the endpoint lacks, a tool one view names twice, or a tool two views show.
    fn new<A>(name: &str, views: &[Ui], tools: &BTreeMap<String, Tool<A>>) -> Self {
        assert!(
            authority(name),
            "corten: an MCP endpoint with a view is named for its ui:// URIs' authority (lowercase letters, \
             digits and -._~!$&'()*+,;=), not {name:?}"
        );
        let mut listed = Vec::new();
        let mut read = BTreeMap::new();
        let mut meta: BTreeMap<String, Value> = BTreeMap::new();
        for ui in views {
            let uri = format!("ui://{name}/{}", ui.name);
            assert!(!read.contains_key(&uri), "corten: two views of the MCP endpoint {name:?} are both {uri}");
            assert!(
                !ui.shows.is_empty(),
                "corten: the view {uri} shows no tool, so no host would find it; name one with Ui::shows or Ui::owns"
            );
            for (at, (tool, app_only)) in ui.shows.iter().enumerate() {
                assert!(
                    tools.contains_key(tool),
                    "corten: the view {uri} shows the tool {tool:?}, which the MCP endpoint {name:?} does not have"
                );
                assert!(
                    !ui.shows[..at].iter().any(|(named, _)| named == tool),
                    "corten: the view {uri} names the tool {tool:?} twice; a tool is shown (Ui::shows) or owned \
                     (Ui::owns) once"
                );
                let mut shown = json!({ "resourceUri": uri });
                if *app_only {
                    shown["visibility"] = json!(["app"]);
                }
                if let Some(first) = meta.insert(tool.clone(), json!({ "ui": shown })) {
                    let first = first["ui"]["resourceUri"].as_str().unwrap_or_default();
                    panic!("corten: the tool {tool:?} is shown by the views {first} and {uri}; a tool has one view");
                }
            }
            // `name` is the identifier MCP gives programs, `title` the one for people (MCP
            // 2025-11-25, Resources).
            let mut entry = json!({ "uri": uri, "name": ui.name, "mimeType": APP_MIME_TYPE });
            if let Some(title) = &ui.title {
                entry["title"] = json!(title);
            }
            if let Some(description) = &ui.description {
                entry["description"] = json!(description);
            }
            listed.push(entry);
            // Only what is declared: an empty list says nothing a missing one does not.
            let mut csp = serde_json::Map::new();
            for (key, list) in [
                ("connectDomains", &ui.connects),
                ("resourceDomains", &ui.loads),
                ("frameDomains", &ui.frames),
                ("baseUriDomains", &ui.bases),
            ] {
                if !list.is_empty() {
                    csp.insert(key.into(), json!(list));
                }
            }
            let mut declared = serde_json::Map::new();
            if !csp.is_empty() {
                declared.insert("csp".into(), Value::Object(csp));
            }
            if !ui.permissions.is_empty() {
                let permissions = ui.permissions.iter().map(|permission| (permission.key().to_string(), json!({}))).collect();
                declared.insert("permissions".into(), Value::Object(permissions));
            }
            if let Some(border) = ui.border {
                declared.insert("prefersBorder".into(), json!(border));
            }
            let mut content = json!({ "uri": uri, "mimeType": APP_MIME_TYPE, "text": ui.html });
            if !declared.is_empty() {
                content["_meta"] = json!({ "ui": declared });
            }
            read.insert(uri, json!({ "contents": [content] }).to_string());
        }
        Served { list: json!({ "resources": listed }).to_string(), read, meta }
    }
}

/// How a tool runs: a closure given its caller ([`Tools::tool`]), or a route the call is sent to
/// ([`Tools::from_route`]), which finds its own.
enum ToolHandler<A> {
    Closure(Handler<A>),
    Route(RouteHandler),
}

struct Tool<A> {
    description: String,
    input_schema: Value,
    output_schema: Value,
    /// Its input's and output's schemas as `corten::types` declares them (`Types::tools`).
    input_type: Declare,
    output_type: Declare,
    read_only: bool,
    /// Calling it again with the same arguments does nothing more (`idempotentHint`): its input
    /// requires a `SubmitKey`, or it was added with [`Tools::idempotent_tool`].
    idempotent: bool,
    /// Its output's `ToJson` writes well-formed JSON by construction (derived over types that do),
    /// so a release build need not parse what it writes.
    well_formed: bool,
    handler: ToolHandler<A>,
}

/// The `POST` of an MCP endpoint with a route tool, with its state: an endpoint of its own so the
/// router can give it the routes its tools' calls go through ([`Tools::routes`]). It answers as an
/// endpoint without one does ([`Tools::route`]).
struct RouteEndpoint<A, S> {
    tools: Arc<Tools<A>>,
    state: S,
}

impl<A, S> crate::router::Endpoint for RouteEndpoint<A, S>
where
    A: ToolCaller<S> + Send + 'static,
    S: Clone + Send + Sync + 'static,
{
    fn call(&self, request: crate::http::Request) -> crate::router::Answering {
        let tools = self.tools.clone();
        let state = self.state.clone();
        Box::pin(async move {
            let (parts, body) = request.into_parts();
            match A::__find(&parts, &state).await {
                Ok(caller) => tools.answer(parts, body, caller).await,
                Err(refused) => tools.turned_away(&refused, &parts.headers),
            }
        })
    }

    fn bind_route_tools(&self, routes: Arc<crate::router::Reentry>) -> Option<crate::router::Route> {
        let mut tools = (*self.tools).clone();
        tools.routes = Some(routes);
        Some(Arc::new(Self { tools: Arc::new(tools), state: self.state.clone() }))
    }
}

/// The tools one MCP endpoint offers. `A` is who calls them, the first argument every tool takes:
/// `()` for anyone, or a [`crate::Caller`], which the endpoint finds for every request
/// ([`ToolCaller`]).
pub struct Tools<A = ()> {
    name: String,
    version: String,
    /// The tools take a caller, found for every request: every answer is that caller's, never
    /// shared. Set when the route is made.
    checked: bool,
    tools: Arc<BTreeMap<String, Tool<A>>>,
    authorization: Option<Arc<Authorization>>,
    challenge: Arc<OnceLock<Protected>>,
    /// The 401's challenge for a caller sent to sign in without an [`Authorization`], built once
    /// from the name.
    named: crate::Challenge,
    /// The views its tools show ([`Tools::ui`]), in the order given.
    uis: Vec<Ui>,
    /// The views as the endpoint serves them, written once when the route is made; `None` for an
    /// endpoint without one, which answers as if MCP Apps did not exist.
    served: Option<Arc<Served>>,
    /// `tools/list`'s result, written once when the route is made, after which no tool is added
    /// (the tools are shared by then); empty until then.
    listed: Arc<str>,
    /// The app's routes, for an endpoint with a route tool ([`Tools::from_route`]), whose call takes
    /// what the request forwards ([`Forward`]) through them and answers for the request's sender
    /// alone. Given once the routes are made, each per-core worker's to its own copy of the
    /// endpoint ([`RouteEndpoint`]); `None` until then, and for an endpoint with no route tool.
    routes: Option<Arc<crate::router::Reentry>>,
}

impl<A> Clone for Tools<A> {
    fn clone(&self) -> Self {
        Tools {
            name: self.name.clone(),
            version: self.version.clone(),
            checked: self.checked,
            tools: self.tools.clone(),
            authorization: self.authorization.clone(),
            challenge: self.challenge.clone(),
            named: self.named.clone(),
            uis: self.uis.clone(),
            served: self.served.clone(),
            listed: self.listed.clone(),
            routes: self.routes.clone(),
        }
    }
}

impl<A> Tools<A> {
    /// An endpoint with no tools yet. Who may call them is the first argument the tools take: `()`
    /// for anyone, or a [`crate::Caller`], so `A` is known from the first tool added (an endpoint
    /// with none names it, `Tools::<()>::new`).
    pub fn new(name: &str, version: &str) -> Self {
        let printable = !name.is_empty() && name.bytes().all(|b| b == b' ' || b.is_ascii_graphic());
        Tools {
            named: crate::Challenge::bearer(if printable { name } else { "mcp" }),
            name: name.into(),
            version: version.into(),
            checked: false,
            tools: Arc::default(),
            authorization: None,
            challenge: Arc::default(),
            uis: Vec::new(),
            served: None,
            listed: Arc::from(""),
            routes: None,
        }
    }
}

/// Who calls an endpoint's tools, as each tool takes it: `()`, anyone, or [`crate::Caller<T>`],
/// found by `T`'s [`Identify`](crate::Identify) for the routes' state `S`, the impl a route's
/// handler reads. Corten implements it for those two alone.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not who may call these tools with the route's state `{S}`",
    label = "the first argument the tools take",
    note = "a tool's first argument is `()` for anyone, or `Caller<T>` where `T: Identify<{S}>`, the state the endpoint's route is made for (`tools.route::<{S}>().with_state(state)`)"
)]
pub trait ToolCaller<S>: Sized + Send + 'static + sealed::Sealed {
    /// Whether the endpoint finds a caller for every request.
    #[doc(hidden)]
    const ASKS: bool;

    /// The caller of a request, or why there is none.
    #[doc(hidden)]
    fn __find(parts: &http::request::Parts, state: &S) -> impl Future<Output = Result<Self, crate::Refused>> + Send;

    /// The caller of an endpoint that finds none: `()`.
    #[doc(hidden)]
    fn __anyone() -> Option<Self>;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for () {}
    impl<T> Sealed for crate::Caller<T> {}
}

/// The kind of an MCP endpoint's handler ([`Tools::route`]) among a route's
/// [`Methods`](crate::Methods): Corten's own, so an API served with no app takes it without a module's
/// word for it ([`crate::Api::route`]).
pub enum Endpoint {}

impl<S: Sync> ToolCaller<S> for () {
    const ASKS: bool = false;

    fn __find(_: &http::request::Parts, _: &S) -> impl Future<Output = Result<Self, crate::Refused>> + Send {
        std::future::ready(Ok(()))
    }

    fn __anyone() -> Option<Self> {
        Some(())
    }
}

impl<S: Sync, T: crate::Identify<S>> ToolCaller<S> for crate::Caller<T> {
    const ASKS: bool = true;

    fn __find(parts: &http::request::Parts, state: &S) -> impl Future<Output = Result<Self, crate::Refused>> + Send {
        crate::Caller::<T>::find(parts, state)
    }

    fn __anyone() -> Option<Self> {
        None
    }
}

/// Whether an input's schema requires a [`crate::SubmitKey`] at its top level: known by the
/// key's pattern, which a field's doc comment does not replace.
fn keyed(input: &Value) -> bool {
    let required = input.get("required").and_then(Value::as_array);
    let properties = input.get("properties").and_then(Value::as_object);
    let (Some(required), Some(properties)) = (required, properties) else { return false };
    required
        .iter()
        .filter_map(Value::as_str)
        .any(|name| properties.get(name).and_then(|field| field.get("pattern")) == Some(&json!(crate::form::SUBMIT_KEY_PATTERN)))
}

impl<A: Send + 'static> Tools<A> {
    /// Where clients get a token for the endpoint ([`Authorization`]): Corten serves its
    /// protected-resource metadata next to the endpoint and names it in every 401. Without it a
    /// 401 names what the caller's `Identify` refused with, and a caller sent to sign in is told
    /// `Bearer` and a realm (the endpoint's name, or `mcp` when the name is empty or not printable
    /// ASCII), for tokens handed out by hand.
    pub fn authorization(mut self, authorization: Authorization) -> Self {
        self.authorization = Some(Arc::new(authorization));
        self
    }

    /// A view the endpoint serves for the tools it shows ([`Ui`]), at `ui://{name}/{ui's name}`,
    /// where `name` is the endpoint's, from [`Tools::new`]. With one, `initialize` names the
    /// `resources` capability and the MCP Apps extension, and the endpoint answers
    /// `resources/list` and `resources/read` as it answers `tools/list`: for the caller its tools
    /// take, found first. The route panics when it is made, naming them, for a view that shows no
    /// tool, a tool the endpoint lacks or one tool twice, two views at one URI, a tool two views
    /// show, or an endpoint name that cannot be a URI's authority (lowercase letters, digits and
    /// `-._~!$&'()*+,;=`).
    pub fn ui(mut self, ui: Ui) -> Self {
        self.uis.push(ui);
        self
    }

    /// Adds a tool that changes data. A write only the call identifies (placing an order) takes
    /// a `submit: SubmitKey` field in its input, which the agent sends again on a retry. Such a
    /// tool is marked `idempotentHint`, which tells clients they may retry it on their own: that
    /// holds because the tool stores the key with the write and answers a repeat from it, so a
    /// tool never takes a key it does not store.
    pub fn tool<I, O, F, Fut>(self, name: &str, description: &str, handler: F) -> Self
    where
        I: FromJson + FromJsonSchema + Send + 'static,
        O: ToJson + ToJsonSchema + 'static,
        F: Fn(A, I) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<O, ToolError>> + Send + 'static,
    {
        self.add(name, description, false, false, handler)
    }

    /// Adds a tool that changes data and is idempotent without a key, since what it does is
    /// named by its arguments ("set the quantity to 5"): marked `idempotentHint`, so a client
    /// may call it again after a lost reply.
    pub fn idempotent_tool<I, O, F, Fut>(self, name: &str, description: &str, handler: F) -> Self
    where
        I: FromJson + FromJsonSchema + Send + 'static,
        O: ToJson + ToJsonSchema + 'static,
        F: Fn(A, I) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<O, ToolError>> + Send + 'static,
    {
        self.add(name, description, false, true, handler)
    }

    /// Adds a tool that only reads (marked `readOnlyHint`, so clients may call it without asking).
    pub fn read_tool<I, O, F, Fut>(self, name: &str, description: &str, handler: F) -> Self
    where
        I: FromJson + FromJsonSchema + Send + 'static,
        O: ToJson + ToJsonSchema + 'static,
        F: Fn(A, I) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<O, ToolError>> + Send + 'static,
    {
        self.add(name, description, true, true, handler)
    }

    fn add<I, O, F, Fut>(mut self, name: &str, description: &str, read_only: bool, idempotent: bool, handler: F) -> Self
    where
        I: FromJson + FromJsonSchema + Send + 'static,
        O: ToJson + ToJsonSchema + 'static,
        F: Fn(A, I) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<O, ToolError>> + Send + 'static,
    {
        // JSON Schema for the input as the server reads it and the output as it writes it. MCP
        // requires an object at the top.
        let input_schema = Generator::root_for_read::<I>();
        assert!(
            input_schema.get("type") == Some(&json!("object")),
            "tool {name}: the input must be a struct (MCP input schemas are objects)"
        );
        let idempotent = idempotent || keyed(&input_schema);
        let output_schema = Generator::root_for_write::<O>();
        assert!(
            output_schema.get("type") == Some(&json!("object")),
            "tool {name}: the output must be a struct (MCP structured content is an object)"
        );
        let handler = Arc::new(handler);
        let handler: Handler<A> = Arc::new(move |caller, args| {
            let handler = handler.clone();
            Box::pin(async move {
                // As a JSON body is read, with its bound on how many types a value is read through.
                let input: I = crate::json::nest::from_value(args).map_err(|error| Ran::Corten(error.into()))?;
                let output = handler(caller, input).await.map_err(Ran::Tool)?;
                // A value in the output that its `ToJson` cannot write (a field whose own
                // `Serialize` fails) panics there; the call answers it as the tool's internal
                // error, a JSON-RPC result the agent reads, as it did when serde wrote outputs.
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| output.to_json()))
                    .map_err(|panic| Ran::Corten(ToolError::internal(crate::task::panic_message(&*panic).to_owned())))
            })
        });
        let tools = Arc::get_mut(&mut self.tools).expect("add tools before serving");
        let well_formed = O::__well_formed();
        let tool = Tool {
            description: description.into(),
            input_schema,
            output_schema,
            input_type: <I as FromJsonSchema>::json_schema,
            output_type: <O as ToJsonSchema>::json_schema,
            read_only,
            idempotent,
            well_formed,
            handler: ToolHandler::Closure(handler),
        };
        assert!(tools.insert(name.into(), tool).is_none(), "tool {name} is defined twice");
        self
    }

    /// Adds the route `R` as a tool, which its routes module names one (`#[route("/items/{id}",
    /// post = save, tool = "alerts.create", tool_output = AlertSet)]`); a route that says
    /// `tool(get) = ".."` beside `tool = ".."` adds both. The tool's input is the
    /// route's path and query parameters and its handler's body, its output what the handler
    /// answers a data client, and a call is a request to the route, sent through the app's routes
    /// and the route's stages (its deadline and policy, and the app's and its area's or API's
    /// middleware) as a client's request to it would be, with the headers the client sent the
    /// endpoint (not one a middleware added), the client's address and the value
    /// [`crate::serve_wrapped_with`] gave its connection, so the route's own
    /// [`Identify`](crate::Identify) finds its caller. A [`crate::ConnectionInfo`] an app's own
    /// connection loop inserted does not go with the call: its route finds none. Every middleware sees the call as its route's request, marked [`ToolCall`], by
    /// which a limit the MCP request that asked for it went through too (a rate limit of each
    /// client's requests) can tell the two apart; a limit of the route's or the method's requests,
    /// which the MCP request never met, counts and limits the call. An
    /// [`App::layer`](crate::App::layer) saw only the MCP request, so a check by path or method
    /// belongs in middleware. The route reads its own state; the
    /// endpoint's `A` only says who may call the endpoint at all. A call's result is private to its
    /// sender, never shared by a cache. The endpoint must be served by the same
    /// [`crate::App`] or [`crate::Alone`] as the route: a call that cannot reach the route is the
    /// tool's internal error.
    ///
    /// The tool is marked `idempotentHint` as a closure tool is: a `GET`, a write the route marks
    /// `tool(idempotent)`, or one whose input requires a [`crate::SubmitKey`] it stores.
    ///
    /// # Panics
    ///
    /// When a tool of its name is added already, when its route's body is not a struct, or when a
    /// path or query parameter and a body field have one name (a flattened field, which the build
    /// cannot see).
    pub fn from_route<R: RouteTool>(self) -> Self {
        R::__add(self)
    }

    /// Adds `R`'s tool `D`, for [`RouteTool::__add`]. Not a public API.
    #[doc(hidden)]
    pub fn __add_route_tool<R: RouteToolOf<D>, D>(mut self) -> Self {
        let name = R::__NAME;
        let mut generator = Generator::new();
        let (input, places, form) = route_input::<R, D>(&mut generator);
        generator.missing(&format!("tool {name}'s input"));
        let definitions = generator.definitions();
        let mut input_schema = input;
        if !definitions.is_empty() {
            input_schema["$defs"] = Value::Object(definitions.into_iter().collect());
        }
        let route = RouteInput {
            tool: name,
            written: R::WRITTEN,
            method: R::__method(),
            pattern: R::PATH,
            path: pieces(R::WRITTEN),
            places,
            body: form.map(|form| if form { FORM } else { crate::api::JSON }),
            screen: R::__SCREEN,
        };
        let handler: RouteHandler = Arc::new(move |args, forward, routes| Box::pin(route_call(&route, args, forward, routes)));
        let idempotent = R::__IDEMPOTENT || keyed(&input_schema);
        let tools = Arc::get_mut(&mut self.tools).expect("add tools before serving");
        let tool = Tool {
            description: R::__DESCRIPTION.into(),
            input_schema,
            output_schema: R::__output_schema(),
            input_type: route_input_type::<R, D>,
            output_type: R::__output_type,
            read_only: R::__method() == http::Method::GET,
            idempotent,
            // The call parsed it where it had to ([`route_call`]), so not again.
            well_formed: true,
            handler: ToolHandler::Route(handler),
        };
        assert!(tools.insert(name.into(), tool).is_none(), "tool {name} is defined twice");
        self
    }

    /// Each tool's name, with what declares its input's type and its output's (`Types::tools`).
    pub(crate) fn types(&self) -> impl Iterator<Item = (&str, Declare, Declare)> {
        self.tools.iter().map(|(name, tool)| (name.as_str(), tool.input_type, tool.output_type))
    }

    /// The `POST` route for the endpoint, usually mounted at `/mcp` under [`crate::App::api`]:
    /// `.api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route()))`. Its tools' caller is
    /// found with the route's state `S`, given as a route's is
    /// (`tools.route::<Agents>().with_state(agents)`). With an [`Authorization`], its
    /// metadata's route comes with it, so it goes under an API, where Corten learns the endpoint's
    /// path. An API served with no app ([`crate::Router::of`]) takes it the same way.
    pub fn route<S: Clone + Send + Sync + 'static>(self) -> crate::Methods<S, Endpoint>
    where
        A: ToolCaller<S>,
    {
        let mut tools = self;
        // Each route has its own challenge, set when the metadata's route is placed.
        tools.challenge = Arc::default();
        tools.checked = A::ASKS;
        // The views, checked and written once: a link that dangles is a panic here, not a host's
        // failed read.
        if !tools.uis.is_empty() {
            tools.served = Some(Arc::new(Served::new(&tools.name, &std::mem::take(&mut tools.uis), &tools.tools)));
        }
        // The list of tools too, which no request changes: each answer copies the text.
        tools.listed = json!({ "tools": tools.list() }).to_string().into();
        let companion = tools.authorization.clone().map(|authorization| {
            let challenge = tools.challenge.clone();
            crate::route::Companion(Arc::new(move |path| authorization.serve(path, &challenge)))
        });
        let routed = tools.tools.values().any(|tool| matches!(tool.handler, ToolHandler::Route(_)));
        let tools = Arc::new(tools);
        // Corten's own handler: it answers JSON-RPC errors in the protocol's shape itself. The
        // caller is found from the head before the body is read, as a route's is, and its refusal
        // is answered in JSON-RPC's envelope; an endpoint for anyone reads no caller, and its route
        // takes the request alone.
        let methods = if routed {
            // The router keeps what the client sent of each request's head before any middleware
            // runs, for a call to forward ([`Sent`]), and gives the endpoint the app's routes.
            let make = move |state: S| Arc::new(RouteEndpoint { tools: tools.clone(), state }) as crate::router::Route;
            crate::Methods::writes(crate::router::route_tools(Arc::new(make)))
        } else if A::ASKS {
            crate::Methods::writes(crate::router::post(
                move |crate::extract::State(state): crate::extract::State<S>, request: crate::http::Request| {
                    let tools = tools.clone();
                    async move {
                        let (parts, body) = request.into_parts();
                        match A::__find(&parts, &state).await {
                            Ok(caller) => tools.answer(parts, body, caller).await,
                            Err(refused) => tools.turned_away(&refused, &parts.headers),
                        }
                    }
                },
            ))
        } else {
            crate::Methods::writes(crate::router::post(move |request: crate::http::Request| {
                let tools = tools.clone();
                async move {
                    let anyone = A::__anyone().expect("an endpoint for anyone has a caller");
                    let (parts, body) = request.into_parts();
                    tools.answer(parts, body, anyone).await
                }
            }))
        };
        crate::Methods(methods.0, methods.1, companion, std::marker::PhantomData)
    }

    /// The answer to a request whose caller is known: its body read, then its message.
    async fn answer(&self, parts: http::request::Parts, body: crate::http::Body, caller: A) -> Response {
        // What a route tool's call forwards, read before the head is dropped; nothing for an
        // endpoint without one. A message that is no call to a route tool drops it.
        let mut parts = parts;
        let mut head = self.routes.is_some().then(|| Head::of(&mut parts));
        // Only the headers go on: the rest of the head is dropped before the body is read,
        // as the `Bytes` extractor did, so a guard in its extensions is not held meanwhile.
        let (limit, headers) = (crate::extract::body_limit(&parts.extensions), std::mem::take(&mut parts.headers));
        drop(parts);
        let limit = match limit {
            Ok(limit) => limit,
            Err(error) => return error.into_response(),
        };
        match crate::extract::whole(body, limit).await {
            Ok(body) => self.handle(headers, &body, caller, head.as_mut()).await,
            Err(error) => error.into_response(),
        }
    }

    async fn handle(&self, headers: HeaderMap, body: &[u8], caller: A, head: Option<&mut Head>) -> Response {
        // A request whose `MCP-Protocol-Version` names a revision the endpoint does not speak is a
        // 400 (MCP 2025-06-18 and 2025-11-25, Transports, "Protocol Version Header"), so a message
        // that cannot be read is one too, with the same JSON-RPC error as without the header.
        let speaks = speaks(&headers);
        // The protocol's `200` with a JSON-RPC error, or that `400`.
        let malformed = |code, message: &str| {
            let status = if speaks { StatusCode::OK } else { StatusCode::BAD_REQUEST };
            rpc_error(Value::Null, status, code, message.into())
        };
        let message: Value = match serde_json::from_slice(body) {
            Ok(value) => value,
            Err(_) => return malformed(-32700, "parse error"),
        };
        if !message.is_object() {
            // JSON-RPC batches were removed from MCP in 2025-06-18.
            return malformed(-32600, "invalid request: send one JSON-RPC message per request");
        }
        // A revision the endpoint does not speak cannot be served whoever sends it. An
        // `initialize` request is sent before a revision is agreed, so a header on it names none to
        // check (MCP 2025-11-25, Lifecycle, "Version Negotiation"); one without an `id` is a
        // notification, not that request, and is checked. Without the header a request is
        // 2025-03-26's, which it speaks.
        if !speaks && !(message.get("id").is_some() && message.get("method").and_then(Value::as_str) == Some("initialize")) {
            return unsupported_version(&headers);
        }
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        // An endpoint whose tools take a caller found one for this request: every answer is that
        // caller's, the list of tools and `initialize` included, though it goes out untyped and the
        // request's `Authorization` alone does not make it private. A shared copy would answer a
        // request its `Identify` would have turned away.
        let answer = |res: Response| if self.checked { crate::cache::personal(res) } else { res };
        let Some(id) = id else {
            // A notification (`notifications/initialized`) or a response: nothing to answer.
            return answer(StatusCode::ACCEPTED.into_response());
        };
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || method.is_empty() {
            return rpc_error(id, StatusCode::OK, -32600, "invalid request".into());
        }
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "tools/call" => match self.call(caller, params, &headers, head).await {
                Err(CallError::InsufficientScope(scope)) => return self.forbidden(id, scope.as_deref()),
                // A route tool's route refused its caller as unknown: the endpoint's 401, so the
                // client learns where to get credentials.
                Err(CallError::Unauthorized(unauthorized)) => return self.unauthorized(id, *unauthorized, &headers),
                Err(CallError::Rpc(code, message)) => return rpc_error(id, StatusCode::OK, code, message),
                // A result the endpoint made in the tool's place: Corten's, as its errors are.
                Err(CallError::Failed(result)) => return crate::cache::unshared(reply_raw(&id, &result)),
                // A route's result is its caller's, found from what this request forwarded.
                Ok((result, true)) => return crate::cache::personal(reply_raw(&id, &result)),
                Ok((result, false)) => return answer(reply_raw(&id, &result)),
            },
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = PROTOCOL_VERSIONS.iter().find(|v| **v == asked).unwrap_or(&PROTOCOL_VERSIONS[0]);
                let mut capabilities = json!({ "tools": { "listChanged": false } });
                if self.served.is_some() {
                    // The `resources` capability (MCP 2025-11-25, Resources), and the extension
                    // as SEP-1724 lists a server's, a field MCP 2026-07-28 defines; MCP Apps
                    // 2026-01-26 names only the client's entry.
                    capabilities["resources"] = json!({});
                    capabilities["extensions"][APP_EXTENSION] = json!({});
                }
                json!({
                    "protocolVersion": version,
                    "capabilities": capabilities,
                    "serverInfo": { "name": self.name, "version": self.version },
                })
            }
            "ping" => json!({}),
            "tools/list" => return answer(reply_raw(&id, &self.listed)),
            "resources/list" | "resources/read" | "resources/templates/list" if self.served.is_some() => {
                let served = self.served.as_deref().expect("an endpoint with views");
                let result = match method {
                    "resources/list" => served.list.as_str(),
                    // The views are resources of fixed URIs; none is a template.
                    "resources/templates/list" => r#"{"resourceTemplates":[]}"#,
                    _ => {
                        let Some(uri) = params.get("uri").and_then(Value::as_str) else {
                            return rpc_error(id, StatusCode::OK, -32602, "missing resource uri".into());
                        };
                        match served.read.get(uri) {
                            Some(read) => read.as_str(),
                            // MCP 2025-11-25, Resources, "Error Handling".
                            None => return not_found(id, uri),
                        }
                    }
                };
                return answer(reply_raw(&id, result));
            }
            _ => return rpc_error(id, StatusCode::OK, -32601, format!("method not found: {method}")),
        };
        answer(reply(id, Ok(result)))
    }

    /// A request the caller's [`Identify`](crate::Identify) turned away, before its body was
    /// read, so with no `id` (JSON-RPC's `null`): the refusal's status, its message or the
    /// status's, and its header, as a route's [`crate::Caller`] answers it. A 401's challenge is
    /// the app's, with RFC 9728's `resource_metadata` added when the endpoint has an
    /// [`Authorization`], its scopes too when the challenge is `Bearer`, and RFC 6750's
    /// `error="invalid_token"` when the request sent a bearer token and the challenge names no
    /// error; a caller sent to sign in is given the endpoint's own challenge, since an agent has no
    /// page to sign in on. A lookup that cannot run now is a 503, its error logged and not sent.
    /// Never the answer, and never shared ([`crate::cache::Unshared`]): each is about who is asking.
    fn turned_away(&self, refused: &crate::Refused, headers: &HeaderMap) -> Response {
        use crate::caller::Told;
        let (status, message, challenge, retry_after) = match refused.told() {
            Told::SignIn(message) => (refused.status(), message, Some(self.own_challenge()), None),
            Told::Refusal { status, message, challenge, retry_after } => {
                (status, message, challenge.map(|challenge| self.completed(challenge)), retry_after)
            }
            Told::Unavailable(error) => {
                tracing::error!(error, "corten: who is asking the MCP endpoint cannot be known");
                let message = "who is asking cannot be known now".to_string();
                return rpc_error(Value::Null, StatusCode::SERVICE_UNAVAILABLE, -32603, message);
            }
            Told::Misplaced => {
                return rpc_error(Value::Null, StatusCode::INTERNAL_SERVER_ERROR, -32603, "internal error".into());
            }
        };
        let invalid = status == StatusCode::UNAUTHORIZED && sent_bearer(headers);
        self.refused_caller(Value::Null, status, message, challenge, retry_after, invalid)
    }

    /// The endpoint's 401 for a route tool's route that refused its caller as unknown, on an
    /// endpoint that found no caller of its own, or found one for a request with no bearer token
    /// (an `Identify` that takes anonymous callers; a request that sent one there is answered as
    /// the tool's failure, `Tools::call`): with the challenge the route sent, completed as the endpoint's
    /// are, or the endpoint's own. The challenge names the endpoint's `resource_metadata` or none,
    /// never the route's: a client checks that the metadata a 401 names is for the URL it asked
    /// (RFC 9728 3.3), the endpoint's, and refuses one for another. A `scope` the route named is
    /// kept over the endpoint's: it is what this call needs (RFC 6750 3), where the endpoint's are
    /// what it asks in general. A bearer token the request sent is named invalid ([`sent_bearer`]).
    fn unauthorized(&self, id: Value, unauthorized: Unauthorized, headers: &HeaderMap) -> Response {
        let Unauthorized { challenge, message } = unauthorized;
        let challenge = challenge
            .and_then(|challenge| challenge.without("resource_metadata"))
            .map_or_else(|| self.own_challenge(), |challenge| self.completed(challenge));
        self.refused_caller(id, StatusCode::UNAUTHORIZED, message.as_deref(), Some(challenge), None, sent_bearer(headers))
    }

    /// The endpoint's own challenge, for a caller with no scheme to name (one sent to sign in): its
    /// [`Authorization`]'s, or `Bearer` and its realm.
    fn own_challenge(&self) -> crate::Challenge {
        match self.challenge.get() {
            Some(protected) => protected.unauthorized.clone(),
            None => self.named.clone(),
        }
    }

    /// An app's challenge as the endpoint sends it: with RFC 9728's `resource_metadata` when it has
    /// an [`Authorization`], and its scopes when the challenge is `Bearer`.
    fn completed(&self, challenge: crate::Challenge) -> crate::Challenge {
        match self.challenge.get() {
            Some(protected) => {
                let challenge = challenge.or_param("resource_metadata", &protected.metadata);
                // `scope` is a `Bearer` parameter (RFC 6750 3); another scheme's is the app's.
                match &protected.scope {
                    Some(scope) if challenge.is_bearer() => challenge.or_param("scope", scope),
                    _ => challenge,
                }
            }
            None => challenge,
        }
    }

    /// A refusal of who is asking, at its status, with its message or the status's, its challenge
    /// and its wait: for the message `id`, `null` when its body was not read. A 401's `Bearer`
    /// challenge that names no error says `error="invalid_token"` when `invalid`: the request sent
    /// a bearer token ([`sent_bearer`]) that was refused.
    fn refused_caller(
        &self,
        id: Value,
        status: StatusCode,
        message: Option<&str>,
        challenge: Option<crate::Challenge>,
        retry_after: Option<&HeaderValue>,
        invalid: bool,
    ) -> Response {
        let message = message.unwrap_or(match status {
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::FORBIDDEN => "not allowed",
            StatusCode::NOT_FOUND => "not found",
            StatusCode::TOO_MANY_REQUESTS => "too many requests",
            _ => "refused",
        });
        let mut res = rpc_error(id, status, -32001, message.into());
        if let Some(mut challenge) = challenge {
            if status == StatusCode::UNAUTHORIZED && challenge.is_bearer() && invalid {
                challenge = challenge.or_param("error", "invalid_token");
            }
            res.headers_mut().insert(header::WWW_AUTHENTICATE, challenge.value().clone());
        }
        if let Some(retry_after) = retry_after {
            res.headers_mut().insert(header::RETRY_AFTER, retry_after.clone());
        }
        res
    }

    /// The 403 for a token without a scope the request needs, which it names when it knows it (a
    /// route tool's route may not).
    fn forbidden(&self, id: Value, scope: Option<&str>) -> Response {
        let mut res = rpc_error(id, StatusCode::FORBIDDEN, -32001, "insufficient scope".into());
        res.headers_mut().insert(header::WWW_AUTHENTICATE, self.insufficient_scope(scope));
        res
    }

    /// The 403's `WWW-Authenticate` for a call that needs `scope`.
    fn insufficient_scope(&self, scope: Option<&str>) -> HeaderValue {
        let mut value = crate::Challenge::scheme("Bearer").param("error", "insufficient_scope");
        let Some(scope) = scope else {
            if let Some(challenge) = self.challenge.get() {
                value = value.param("resource_metadata", &challenge.metadata);
            }
            return value.value().clone();
        };
        if scope.split(' ').all(scope_token) {
            value = value.param("scope", scope);
        } else {
            // A test or `corten dev` stops at it; a release build sends the 403 without it.
            debug_assert!(false, "corten: ToolError::InsufficientScope names scopes separated by single spaces, not {scope:?}");
            tracing::error!(scope, "corten: ToolError::InsufficientScope names scopes separated by single spaces");
        }
        if let Some(challenge) = self.challenge.get() {
            value = value.param("resource_metadata", &challenge.metadata);
        }
        value.value().clone()
    }

    /// Each tool as `tools/list` names it, in the order of their names, for [`Tools::route`].
    fn list(&self) -> Vec<Value> {
        self.tools
            .iter()
            .map(|(name, tool)| {
                let mut listed = json!({
                    "name": name,
                    "description": tool.description,
                    "inputSchema": tool.input_schema,
                    "outputSchema": tool.output_schema,
                    "annotations": { "readOnlyHint": tool.read_only, "idempotentHint": tool.idempotent },
                });
                // The view a host shows its result in (MCP Apps 2026-01-26, "Resource Discovery").
                if let Some(meta) = self.served.as_ref().and_then(|served| served.meta.get(name)) {
                    listed["_meta"] = meta.clone();
                }
                listed
            })
            .collect()
    }

    /// The call's `result`, as JSON text, for `caller`, and whether a route tool's route answered it
    /// (for the caller its `Identify` found from what the request forwarded).
    async fn call(
        &self,
        caller: A,
        params: Value,
        headers: &HeaderMap,
        head: Option<&mut Head>,
    ) -> Result<(String, bool), CallError> {
        let name = params.get("name").and_then(Value::as_str).ok_or(CallError::Rpc(-32602, "missing tool name".into()))?;
        let tool = self.tools.get(name).ok_or_else(|| CallError::Rpc(-32602, format!("unknown tool: {name}")))?;
        let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err(CallError::Rpc(-32602, "arguments must be an object".into()));
        }
        // Tool failures are results with isError, so the agent can read them and retry.
        let (result, routed) = match &tool.handler {
            ToolHandler::Closure(handler) => (handler(caller, args).await, false),
            // An endpoint with a route tool keeps the head, what the client sent in it, for every
            // request; a call that reaches a route tool forwards it, through the app's routes.
            ToolHandler::Route(handler) => {
                let head = head.expect("an endpoint with a route tool keeps the head");
                let routes = self.routes.as_deref().expect("an endpoint with a route tool has the app's routes");
                let result = match Forward::of(head) {
                    Some(forward) => handler(args, forward, routes).await,
                    None => {
                        Err(Ran::Corten(ToolError::internal("a route tool's endpoint was not reached through an app's routes")))
                    }
                };
                (result, true)
            }
        };
        match result {
            Ok(output) => {
                // A derived output over types that write well-formed JSON goes into the envelope as
                // written. One that holds a `ToJson` written by hand (or is one) is parsed first,
                // in every build; a debug build parses every output. One that is not one JSON object
                // is the tool's internal error, logged with the output's size and the fault, not its
                // data; a debug build panics instead (the app's 500), so a test stops at it.
                if let Some(fault) = not_one_object(&output, cfg!(debug_assertions) || !tool.well_formed) {
                    let rule = format!("ToJson must write one JSON object; {fault}");
                    if cfg!(debug_assertions) {
                        panic!("corten: tool {name}'s output {rule}");
                    }
                    return Err(CallError::Failed(self.failed(name, ToolError::internal(format!("its output {rule}")))));
                }
                // The output as written, and once more as a JSON string for the text block, into
                // one string sized for both: a large result is not copied as it grows.
                let text = serde_json::to_string(&output).map_err(|e| CallError::Rpc(-32603, e.to_string()))?;
                let result = [
                    r#"{"content":[{"type":"text","text":"#,
                    &text,
                    r#"}],"structuredContent":"#,
                    &output,
                    r#","isError":false}"#,
                ]
                .concat();
                Ok((result, routed))
            }
            Err(Ran::Tool(ToolError::InsufficientScope(scope))) => Err(CallError::InsufficientScope(Some(scope))),
            Err(Ran::Scope(scope)) => Err(CallError::InsufficientScope(scope)),
            // The endpoint found a caller for a request that sent a bearer token: the endpoint took
            // the request, and a 401 would send a client to authorize again, then to the same
            // refusal. The route does not take the caller, which is the tool's failure. The rule
            // reads that a token was sent, not that the `Identify` read it, so an `Identify` that
            // admits a request whose token it cannot validate turns an expired token into this
            // failure, with no sign to get a new one: one an endpoint with route tools uses must
            // refuse such a token itself. An endpoint that found a caller without a token (one its
            // `Identify` takes as anonymous) answers the endpoint's 401, so a client with no token
            // learns where to get one.
            Err(Ran::Unauthorized(unauthorized)) if self.checked && sent_bearer(headers) => {
                let message = unauthorized.message.unwrap_or_else(|| "its route does not take this caller".into());
                Ok((self.failed(name, ToolError::Forbidden(message)), routed))
            }
            Err(Ran::Unauthorized(unauthorized)) => Err(CallError::Unauthorized(unauthorized)),
            // A route's failure is about its caller, as its result is.
            Err(Ran::Tool(error)) => Ok((self.failed(name, error), routed)),
            // Arguments that do not fit the input, or an output that could not be written.
            Err(Ran::Corten(error)) => Err(CallError::Failed(self.failed(name, error))),
        }
    }

    /// A tool's failure as its result, with `isError`, so the agent can read it and retry.
    fn failed(&self, name: &str, error: ToolError) -> String {
        let text = match error {
            ToolError::Invalid(message) => format!("invalid arguments: {message}"),
            ToolError::Refused(message) => format!("refused, read the current state first: {message}"),
            ToolError::Upstream(message) => format!("a service it calls failed, try again later: {message}"),
            ToolError::Forbidden(message) => format!("not allowed: {message}"),
            ToolError::InsufficientScope(_) => unreachable!("answered with a 403"),
            ToolError::Internal(error) => {
                let error: &(dyn std::error::Error + 'static) = &*error;
                tracing::error!(tool = name, error, "corten: agent tool failed");
                "internal error".into()
            }
        };
        json!({ "content": [{ "type": "text", "text": text }], "isError": true }).to_string()
    }
}

/// What is wrong with a tool's output as one JSON object, or `None`: its ends always, and with
/// `parse` the whole text. It names the size and the first character or parser's message, which
/// hold none of the output's data.
fn not_one_object(output: &str, parse: bool) -> Option<String> {
    // JSON's whitespace, not Rust's (`trim_ascii` also takes a form feed).
    let ends = output.trim_matches([' ', '\t', '\n', '\r']);
    let Some(first) = ends.chars().next() else {
        return Some(format!("it wrote {} bytes and no value", output.len()));
    };
    if !(first == '{' && ends.ends_with('}')) {
        return Some(format!("it wrote {} bytes starting {first:?}", output.len()));
    }
    if parse {
        if let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(output) {
            return Some(format!("it wrote {} bytes that are not one JSON value: {error}", output.len()));
        }
    }
    None
}

/// Whether the request's `MCP-Protocol-Version`, when it sent one, names a revision this server
/// speaks. The header holds one revision, not a list, so a sender must not send it on two lines
/// (RFC 9110, 5.3); a request that does, even with the same value on both, names none, as their
/// combined value (`2025-11-25, 2025-11-25`, 5.2) is no revision.
fn speaks(headers: &HeaderMap) -> bool {
    let mut sent = headers.get_all(PROTOCOL_VERSION_HEADER).iter();
    match (sent.next(), sent.next()) {
        (None, _) => true,
        (Some(version), None) => PROTOCOL_VERSIONS.iter().any(|v| v.as_bytes() == version.as_bytes()),
        (Some(_), Some(_)) => false,
    }
}

/// The 400 for a revision this server does not speak: a JSON-RPC error with no `id`, as the
/// transport allows for an HTTP request it does not accept, whose `data` has the revisions it
/// speaks and the header's combined value (RFC 9110, 5.2), as MCP's own version errors do (MCP
/// 2025-11-25, Lifecycle, "Error Handling"). The code is JSON-RPC's own, not one a later
/// revision defines, so a client that tried a later revision first takes this for an earlier
/// server and falls back to `initialize` (MCP 2026-07-28, Streamable HTTP, "Backward
/// Compatibility").
fn unsupported_version(headers: &HeaderMap) -> Response {
    let sent = headers.get_all(PROTOCOL_VERSION_HEADER).iter();
    let requested = sent.map(|value| String::from_utf8_lossy(value.as_bytes())).collect::<Vec<_>>().join(", ");
    let message = format!("unsupported MCP-Protocol-Version; this server speaks {}", PROTOCOL_VERSIONS.join(", "));
    let data = json!({ "supported": PROTOCOL_VERSIONS, "requested": requested });
    let error = json!({ "code": -32600, "message": message, "data": data });
    let mut res = crate::cache::unshared(json_response(json!({ "jsonrpc": "2.0", "error": error }).to_string()));
    *res.status_mut() = StatusCode::BAD_REQUEST;
    res
}

/// Whether the request used the bearer method, for RFC 6750 3.1's choice of error: an
/// `Authorization` line that is `Bearer` and a space in any case, then something other than
/// whitespace. A token that is malformed, not ASCII included (which [`crate::caller::bearer`]
/// cannot hand an app as text), was still sent, as was one on either of two `Authorization` lines
/// (which the reader refuses), so its 401 says `error="invalid_token"`; `Bearer` with nothing
/// after it, which RFC 6750 (2.1) does not allow, is taken as no token, so the client is told
/// where to get one. It runs only on a 401, so reading every line costs an accepted call nothing.
fn sent_bearer(headers: &HeaderMap) -> bool {
    headers.get_all(header::AUTHORIZATION).iter().any(|value| {
        let value = value.as_bytes();
        value.len() > 7 && value[..7].eq_ignore_ascii_case(b"bearer ") && !value[7..].trim_ascii().is_empty()
    })
}

enum CallError {
    /// The tool needs a scope its caller's token lacks: a 403 naming the scopes, when they are
    /// known.
    InsufficientScope(Option<String>),
    /// A route tool's route answered 401: the endpoint's 401, with the route's challenge or its own.
    Unauthorized(Box<Unauthorized>),
    /// A call the endpoint cannot make (no tool, an unknown one, arguments that are not an
    /// object) or whose output it cannot write: a JSON-RPC error, answered by [`rpc_error`] alone.
    Rpc(i64, String),
    /// A result with `isError` that the endpoint made, not the tool: the arguments did not fit the
    /// tool's input, or its output was not one JSON object.
    Failed(String),
}

/// A JSON-RPC error the endpoint makes itself, at `status` (the protocol's `200` for an error in a
/// message it read): Corten's, not a tool's answer, so never shared ([`crate::cache::Unshared`]).
fn rpc_error(id: Value, status: StatusCode, code: i64, message: String) -> Response {
    let mut res = crate::cache::unshared(reply(id, Err((code, message))));
    *res.status_mut() = status;
    res
}

/// The error for a `resources/read` of a URI the endpoint does not serve: `-32002` with the URI
/// in `data` (MCP 2025-11-25, Resources, "Error Handling"). Corten's, as [`rpc_error`]'s are.
fn not_found(id: Value, uri: &str) -> Response {
    let error = json!({ "code": -32002, "message": "resource not found", "data": { "uri": uri } });
    crate::cache::unshared(json_response(json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string()))
}

fn reply(id: Value, result: Result<Value, (i64, String)>) -> Response {
    let body = match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    };
    json_response(body.to_string())
}

/// A successful reply whose `result` is JSON text already, written into the body as is.
fn reply_raw(id: &Value, result: &str) -> Response {
    json_response([r#"{"id":"#, &id.to_string(), r#","jsonrpc":"2.0","result":"#, result, "}"].concat())
}

fn json_response(body: String) -> Response {
    ([(header::CONTENT_TYPE, HeaderValue::from_static("application/json"))], body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Body;
    use crate::tests::{log_to, Lines};
    use crate::{router::Table, Router};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    /// Change an item's quantity.
    #[derive(crate::json::FromJson)]
    struct Adjust {
        id: String,
        /// Added to the quantity; negative to remove.
        delta: i64,
        #[serde(default)]
        note: Option<String>,
    }

    #[derive(crate::json::ToJson)]
    struct Adjusted {
        id: String,
        quantity: i64,
    }

    #[derive(crate::json::FromJson)]
    struct Nothing {}

    #[test]
    fn a_refusal_reaches_an_agent_as_what_it_can_do_about_it() {
        let refused = |why, text: &str| {
            let mut errors = crate::Errors::new();
            errors.refuse(why, text);
            ToolError::from(errors)
        };
        assert!(matches!(refused(crate::Refusal::Conflict, "moved"), ToolError::Refused(m) if m == "moved"));
        assert!(matches!(refused(crate::Refusal::Gone, "gone"), ToolError::Refused(m) if m == "gone"));
        assert!(matches!(refused(crate::Refusal::Upstream, "no answer"), ToolError::Upstream(m) if m == "no answer"));
    }

    /// A function's `corten::Error` in a tool is a failure of the tool by its status, a 401 too, and
    /// tells the agent what a JSON client of a route is told: never a 5xx's message.
    #[test]
    fn an_error_shared_with_a_handler_is_its_tool_s_failure_by_status() {
        use crate::{Error, Refused};
        let of = |status, message: &'static str| ToolError::from(Error::new(message).with_status(status));
        assert!(matches!(of(StatusCode::NOT_FOUND, "no item 7"), ToolError::Invalid(m) if m == "no item 7"));
        assert!(matches!(of(StatusCode::CONFLICT, "moved on"), ToolError::Refused(m) if m == "moved on"));
        assert!(matches!(of(StatusCode::BAD_GATEWAY, "db7 refused"), ToolError::Upstream(m) if m == "Bad Gateway"));
        assert!(matches!(ToolError::from(Error::not_found()), ToolError::Invalid(m) if m == "Not Found"));
        assert!(matches!(ToolError::from(Error::new("db7 is down")), ToolError::Internal(e) if e.to_string() == "db7 is down"));
        // A refusal keeps its message and its wait; hidden behind another status, only that status.
        let refused = |refused: Refused| ToolError::from(Error::from(refused));
        assert!(
            matches!(refused(Refused::forbidden().message("not your order")), ToolError::Forbidden(m) if m == "not your order")
        );
        assert!(matches!(
            refused(Refused::too_many(std::time::Duration::from_secs(9))),
            ToolError::Refused(m) if m == "Too Many Requests; Retry-After: 9"
        ));
        assert!(matches!(
            refused(Refused::unauthorized(crate::Challenge::bearer("items"))),
            ToolError::Forbidden(m) if m == "Unauthorized"
        ));
        assert!(matches!(refused(Refused::unavailable("db7 is down")), ToolError::Upstream(m) if m == "Service Unavailable"));
        let hidden = Error::from(Refused::forbidden()).with_status(StatusCode::NOT_FOUND);
        assert!(matches!(ToolError::from(hidden), ToolError::Invalid(m) if m == "Not Found"));
    }

    #[derive(crate::json::ToJson)]
    struct Pong {
        pong: bool,
    }

    /// The caller, as its bearer token names it, found for any routes' state. No token is a 401
    /// that says how to send one; `expired` is a 401 that says the one sent is wrong (RFC 6750
    /// 3.1); `banned` is a 403 with a message, `hurried` a 429 and `idp-down` a lookup that
    /// cannot run now. Any other token is a caller of that name.
    #[derive(Clone, Hash)]
    struct Agent(String);

    impl<S: Sync> crate::Identify<S> for Agent {
        async fn identify(parts: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
            let challenge = || crate::Challenge::bearer("test");
            match crate::caller::bearer(&parts.headers) {
                None => Err(crate::Refused::unauthorized(challenge())),
                Some("expired") => Err(crate::Refused::unauthorized(challenge().param("error", "invalid_token"))),
                Some("banned") => Err(crate::Refused::forbidden().message("suspended")),
                Some("hurried") => Err(crate::Refused::too_many(std::time::Duration::from_millis(29_500))),
                Some("idp-down") => Err(crate::Refused::unavailable("the identity provider timed out")),
                Some(token) => Ok(Agent(token.to_string())),
            }
        }
    }

    fn app() -> Router {
        let tools = Tools::new("test", "1.0")
            .tool("inventory.adjust", "Adjust quantity", |crate::Caller(agent): crate::Caller<Agent>, input: Adjust| async move {
                if input.id == "locked" {
                    return Err(ToolError::Forbidden(format!("{} may not change a locked item", agent.0)));
                }
                let _ = input.note;
                Ok(Adjusted { id: input.id, quantity: 10 + input.delta })
            })
            .read_tool("ping", "Answers pong", |_: crate::Caller<Agent>, _: Nothing| async { Ok(Pong { pong: true }) });
        crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route().0))).router()
    }

    async fn rpc(body: Value, auth: bool) -> (StatusCode, Value) {
        let mut req = Request::post("/mcp").header("content-type", "application/json");
        if auth {
            req = req.header("authorization", "Bearer ada");
        }
        let res = app().oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() })
    }

    /// A route-derived tool's routes' state.
    #[derive(Clone)]
    pub struct DerivedState(&'static str);

    #[derive(crate::json::ToJson)]
    pub struct DerivedValue {
        value: String,
    }

    /// What `derived.save` reads.
    #[derive(crate::json::FromJson)]
    pub struct DerivedBody {
        /// Written into the answer.
        note: String,
        #[serde(default)]
        count: Option<i64>,
    }

    /// What `derived.form` reads, as a form's fields.
    #[derive(crate::json::FromJson)]
    pub struct DerivedFields {
        flag: bool,
        count: u32,
    }

    /// A caller derived from another, found by `Caller::find`.
    #[derive(Clone, Hash)]
    struct Owner(String);

    impl<S: Sync> crate::Identify<S> for Owner {
        async fn identify(parts: &http::request::Parts, state: &S) -> Result<Self, crate::Refused> {
            let crate::Caller(Agent(name)) = crate::Caller::<Agent>::find(parts, state).await?;
            Ok(Owner(name))
        }
    }

    async fn derived_get(
        crate::Caller(agent): crate::Caller<Agent>,
        crate::extract::State(state): crate::extract::State<DerivedState>,
        crate::Params(item): crate::Params<derived_routes::DerivedItem>,
    ) -> crate::JsonResult<DerivedValue> {
        if item.id == "missing" {
            return Err(crate::Error::new(format!("no item {}", item.id)).with_status(StatusCode::NOT_FOUND).into());
        }
        Ok(crate::Json(DerivedValue { value: format!("{} {} {} {}", agent.0, state.0, item.id, item.tag.join("+")) }))
    }

    async fn derived_save(
        agent: Option<crate::Caller<Agent>>,
        crate::Params(item): crate::Params<derived_routes::DerivedSave>,
        crate::Json(body): crate::Json<DerivedBody>,
    ) -> crate::JsonResult<DerivedValue> {
        let agent = agent.map_or("nobody".to_owned(), |crate::Caller(agent)| agent.0);
        Ok(crate::Json(DerivedValue { value: format!("{agent} {} {} {:?}", item.id, body.note, body.count) }))
    }

    async fn derived_form(
        crate::Caller(owner): crate::Caller<Owner>,
        crate::Form(fields): crate::Form<DerivedFields>,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {} {}", owner.0, fields.flag, fields.count) }))
    }

    async fn derived_feed(
        crate::Params(feed): crate::Params<derived_routes::DerivedFeed>,
    ) -> crate::Public<crate::JsonResult<DerivedValue>> {
        crate::Public::new(
            std::time::Duration::from_secs(60),
            crate::JsonResult::Ok(crate::Json(DerivedValue { value: feed.name })),
        )
    }

    /// A write that reads no body: its URL and its caller.
    async fn derived_remove(
        crate::Caller(agent): crate::Caller<Agent>,
        crate::Params(item): crate::Params<derived_routes::DerivedRemove>,
    ) -> crate::NoStore<crate::JsonResult<DerivedValue>> {
        crate::NoStore(Ok(crate::Json(DerivedValue { value: format!("{} removed {}", agent.0, item.id) })))
    }

    /// What `derived.order` reads: a write an agent may retry with its key.
    #[derive(crate::json::FromJson)]
    pub struct DerivedOrderBody {
        sku: String,
        submit: crate::SubmitKey,
    }

    async fn derived_order(crate::Json(order): crate::Json<DerivedOrderBody>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {}", order.sku, order.submit.as_str()) }))
    }

    /// A caller its route sends to sign in.
    async fn derived_visit(_: crate::Caller<Visitor>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: String::new() }))
    }

    /// A lot, by its number.
    #[derive(crate::json::FromJson)]
    #[serde(transparent)]
    pub struct DerivedLot(u32);

    impl std::fmt::Display for DerivedLot {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    /// Where an item is, a set within [`DerivedPart`].
    #[derive(serde::Deserialize, crate::Route)]
    #[route(query)]
    pub struct DerivedPlace {
        /// The shelf it is on.
        pub shelf: Option<u32>,
    }

    /// The part of an item to read, shared by routes as a set.
    #[derive(serde::Deserialize, crate::Route)]
    #[route(query)]
    pub struct DerivedPart {
        /// The section to read.
        pub section: Option<String>,
        /// The revision to read,
        /// or the newest.
        #[serde(rename = "rev")]
        pub revision: Option<u32>,
        pub plain: Option<String>,
        /// The lot it came in.
        pub lot: Option<DerivedLot>,
        #[route(query)]
        pub place: DerivedPlace,
    }

    #[crate::routes(area = DerivedArea, state = DerivedState)]
    mod derived_routes {
        #[route("/derived")]
        pub struct DerivedArea;

        /// Reads an item.
        #[route("/derived/items/{id}", get = derived_get, tool = "derived.get", tool_output = DerivedValue)]
        pub struct DerivedItem {
            /// The item's id.
            pub id: String,
            /// Tags to echo.
            pub tag: Vec<String>,
            /// Not the set's fields' description.
            #[route(query)]
            pub part: super::DerivedPart,
        }

        /// Saves a note on an item.
        #[route("/derived/items/{id}/notes", post = derived_save, tool(idempotent) = "derived.save", tool_output = DerivedValue)]
        pub struct DerivedSave {
            pub id: String,
        }

        #[route("/derived/form", post = derived_form, tool = "derived.form", tool_output = DerivedValue)]
        pub struct DerivedForm;

        /// Removes an item.
        #[route("/derived/items/{id}/removal", delete = derived_remove, tool = "derived.remove", tool_output = DerivedValue)]
        pub struct DerivedRemove {
            pub id: String,
        }

        /// Places an order.
        #[route("/derived/orders", post = derived_order, tool = "derived.order", tool_output = DerivedValue)]
        pub struct DerivedOrder;

        #[route("/derived/visit", get = derived_visit, tool = "derived.visit", tool_output = DerivedValue)]
        pub struct DerivedVisit;

        #[route("/derived/feeds/{name}.xml", get = derived_feed, tool = "derived.feed", tool_output = DerivedValue)]
        pub struct DerivedFeed {
            pub name: String,
        }
    }

    /// Writes each path it sees into the list; with `deny` (the area's), refuses one that says
    /// `x-deny`, refuses one that says `x-scope` for a scope its token lacks, refuses one that
    /// says `x-unknown` as unknown with a `Basic` challenge and then a `Bearer` one, refuses one
    /// that says `x-elsewhere` as unknown with a `Bearer` challenge that names another resource's
    /// metadata (`x-elsewhere: only`, that alone), refuses one that says `x-scoped` as unknown with
    /// a `Bearer` challenge that names the scope it needs, and spoils the answer to one that says
    /// `x-garble` (JSON that does not parse), `x-array` (a non-object JSON value), `x-wrap` (the
    /// same body through a stream wrapper) or `x-text` (not JSON). The 403 for a scope, and each
    /// challenge for another resource, names that resource's metadata.
    struct Seen(SeenPaths, bool);

    impl crate::Middleware for Seen {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            use crate::response::IntoResponse;
            self.0.lock().unwrap().push(req.uri().path().to_owned());
            if !self.1 {
                return next.run(req).await;
            }
            let [deny, scope, unknown, garble, array, wrap, text] =
                ["x-deny", "x-scope", "x-unknown", "x-garble", "x-array", "x-wrap", "x-text"]
                    .map(|name| req.headers().contains_key(name));
            if deny {
                return crate::Refused::forbidden().message("denied by the area").into_response();
            }
            if let Some(elsewhere) = req.headers().get("x-elsewhere") {
                let metadata = r#"resource_metadata="https://elsewhere.example/.well-known/oauth-protected-resource""#;
                let challenge = match elsewhere.as_bytes() {
                    b"only" => format!("Bearer {metadata}"),
                    _ => format!(r#"Bearer realm="area", {metadata}"#),
                };
                let mut res = StatusCode::UNAUTHORIZED.into_response();
                res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_str(&challenge).unwrap());
                return res;
            }
            if req.headers().contains_key("x-scoped") {
                let mut res = StatusCode::UNAUTHORIZED.into_response();
                let challenge = HeaderValue::from_static(r#"Bearer realm="area", scope="items:delete""#);
                res.headers_mut().insert(header::WWW_AUTHENTICATE, challenge);
                return res;
            }
            if unknown {
                let mut res = StatusCode::UNAUTHORIZED.into_response();
                for challenge in [r#"Basic realm="area""#, r#"Bearer realm="area""#] {
                    res.headers_mut().append(header::WWW_AUTHENTICATE, HeaderValue::from_static(challenge));
                }
                return res;
            }
            if scope {
                let mut res = StatusCode::FORBIDDEN.into_response();
                res.headers_mut().insert(
                    header::WWW_AUTHENTICATE,
                    HeaderValue::from_static(
                        r#"Bearer error="insufficient_scope", scope="items:write", resource_metadata="https://elsewhere.example/.well-known/oauth-protected-resource""#,
                    ),
                );
                return res;
            }
            let mut res = next.run(req).await;
            if garble {
                res.headers_mut().remove(header::CONTENT_LENGTH);
                *res.body_mut() = Body::from(r#"{"value":"#);
            }
            if array {
                res.headers_mut().remove(header::CONTENT_LENGTH);
                *res.body_mut() = Body::from("[]");
            }
            if wrap {
                res.headers_mut().remove(header::CONTENT_LENGTH);
                let body = std::mem::take(res.body_mut());
                *res.body_mut() = Body::from_stream(body.into_data_stream());
            }
            if text {
                res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
            }
            res
        }
    }

    /// The paths a middleware saw.
    type SeenPaths = Arc<std::sync::Mutex<Vec<String>>>;

    /// The endpoint's tools, every route above, and what the app's and the area's middleware saw.
    fn derived_app(mounted: bool) -> (Router, SeenPaths, SeenPaths) {
        derived_app_with(mounted, None)
    }

    /// [`derived_app`], its endpoint with `authorization`.
    fn derived_app_with(mounted: bool, authorization: Option<Authorization>) -> (Router, SeenPaths, SeenPaths) {
        let protected = authorization.is_some();
        let tools = Tools::<()>::new("derived", "1.0");
        let tools = match authorization {
            Some(authorization) => tools.authorization(authorization),
            None => tools,
        };
        let tools = tools
            .from_route::<derived_routes::DerivedItem>()
            .from_route::<derived_routes::DerivedSave>()
            .from_route::<derived_routes::DerivedForm>()
            .from_route::<derived_routes::DerivedFeed>()
            .from_route::<derived_routes::DerivedRemove>()
            .from_route::<derived_routes::DerivedOrder>()
            .from_route::<derived_routes::DerivedVisit>();
        let (app_seen, area_seen) = (Arc::default(), Arc::default());
        // An Authorization names its endpoint's typed route.
        let app = match protected {
            true => crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())),
            false => crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0))),
        };
        let mut app = app.middleware(Seen(Arc::clone(&app_seen), false));
        if mounted {
            let area_seen = Arc::clone(&area_seen);
            app = app.area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Seen(area_seen, true)));
        }
        (app.router(), app_seen, area_seen)
    }

    async fn derived_rpc(router: &Router, body: Value, headers: &[(&str, &str)]) -> Value {
        let mut req = Request::post("/mcp").header("content-type", "application/json");
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let res = router.clone().oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn call(name: &str, arguments: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": name, "arguments": arguments } })
    }

    /// A route tool's input is its route's path and query parameters and its handler's body, each
    /// with its doc comment, and nothing else.
    #[tokio::test]
    async fn a_route_tool_s_input_is_its_url_and_its_body() {
        let (router, _, _) = derived_app(true);
        let listed = derived_rpc(&router, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &[]).await;
        let tools = listed["result"]["tools"].as_array().unwrap();
        let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap_or_else(|| panic!("{name}: {listed}"));
        let get = tool("derived.get");
        assert_eq!(get["description"], "Reads an item.");
        assert_eq!(get["annotations"]["readOnlyHint"], true);
        let input = &get["inputSchema"];
        assert_eq!(input["additionalProperties"], false, "{input}");
        assert_eq!(input["required"], json!(["id"]), "{input}");
        assert_eq!(input["properties"]["id"]["description"], "The item's id.", "{input}");
        assert_eq!(input["properties"]["tag"]["type"], "array", "{input}");
        assert_eq!(input["properties"]["tag"]["description"], "Tags to echo.", "{input}");
        // A set's fields have their own, by the names the query reads.
        assert_eq!(input["properties"]["section"]["description"], "The section to read.", "{input}");
        assert_eq!(input["properties"]["rev"]["description"], "The revision to read,\nor the newest.", "{input}");
        assert!(input["properties"]["plain"].get("description").is_none(), "{input}");
        assert_eq!(input["properties"]["shelf"]["description"], "The shelf it is on.", "a set within the set: {input}");
        // A field's comment stands beside its type's own, not in its place.
        assert_eq!(
            input["properties"]["lot"],
            json!({ "$ref": "#/$defs/DerivedLot", "description": "The lot it came in." }),
            "{input}"
        );
        assert_eq!(input["$defs"]["DerivedLot"]["description"], "A lot, by its number.", "{input}");
        // `corten::types` writes the same comments.
        let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>();
        let ts = crate::types::Types::new().tools(&tools).typescript();
        for declared in [
            "  /** The section to read. */\n  section?:",
            "  /**\n   * The revision to read,\n   * or the newest.\n   */\n  rev?:",
            "  /** The shelf it is on. */\n  shelf?:",
            "  /** The lot it came in. */\n  lot?: DerivedLot",
            "/** A lot, by its number. */\nexport type DerivedLot",
        ] {
            assert!(ts.contains(declared), "{declared}: {ts}");
        }
        let save = tool("derived.save");
        assert_eq!(save["annotations"]["readOnlyHint"], false);
        assert_eq!(save["annotations"]["idempotentHint"], true);
        let input = &save["inputSchema"];
        assert_eq!(input["required"], json!(["id", "note"]), "{input}");
        assert_eq!(input["properties"]["note"]["description"], "Written into the answer.", "{input}");
        let mut names: Vec<&String> = input["properties"].as_object().unwrap().keys().collect();
        names.sort();
        assert_eq!(names, ["count", "id", "note"], "{input}");
        let form = &tool("derived.form")["inputSchema"];
        assert_eq!(form["properties"]["flag"]["type"], "boolean", "{form}");
        assert_eq!(form["required"], json!(["flag", "count"]), "{form}");
        assert_eq!(tool("derived.feed")["inputSchema"]["required"], json!(["name"]));
        // A write is idempotent as a closure tool's is: said so, or keyed.
        let hints = |name: &str| tool(name)["annotations"].clone();
        assert_eq!(hints("derived.form"), json!({ "readOnlyHint": false, "idempotentHint": false }));
        assert_eq!(hints("derived.remove"), json!({ "readOnlyHint": false, "idempotentHint": false }));
        assert_eq!(hints("derived.order"), json!({ "readOnlyHint": false, "idempotentHint": true }), "keyed");
        // A write that reads no body takes its URL alone.
        let remove = &tool("derived.remove")["inputSchema"];
        assert_eq!((&remove["required"], remove["properties"].as_object().unwrap().len()), (&json!(["id"]), 1), "{remove}");
    }

    /// A call whose arguments fit the tool's own schema is a request to its route, through its
    /// area's middleware, with the MCP request's credentials, so each form of `Caller` finds the
    /// caller there as it would for a client's own request. The app's middleware sees the MCP
    /// request, then the call, as its route's request.
    #[tokio::test]
    async fn a_route_tool_s_call_reaches_its_route_through_the_app() {
        let (router, app_seen, area_seen) = derived_app(true);
        let ada = [("authorization", "Bearer ada")];
        let get = derived_rpc(&router, call("derived.get", json!({ "id": "a b/c", "tag": ["x", "y z"] })), &ada).await;
        assert_eq!(get["result"]["isError"], false, "{get}");
        assert_eq!(get["result"]["structuredContent"]["value"], "ada kept a b/c x+y z", "{get}");
        let save = derived_rpc(&router, call("derived.save", json!({ "id": "7", "note": "hi", "count": 2 })), &ada).await;
        assert_eq!(save["result"]["structuredContent"]["value"], "ada 7 hi Some(2)", "{save}");
        let anyone = derived_rpc(&router, call("derived.save", json!({ "id": "7", "note": "hi", "count": null })), &[]).await;
        assert_eq!(anyone["result"]["structuredContent"]["value"], "nobody 7 hi None", "{anyone}");
        let form = derived_rpc(&router, call("derived.form", json!({ "flag": true, "count": 3 })), &ada).await;
        assert_eq!(form["result"]["structuredContent"]["value"], "ada true 3", "{form}");
        let feed = derived_rpc(&router, call("derived.feed", json!({ "name": "news" })), &[]).await;
        assert_eq!(feed["result"]["structuredContent"]["value"], "news", "{feed}");
        let area_seen = area_seen.lock().unwrap().clone();
        let routes = [
            "/derived/items/a%20b%2Fc",
            "/derived/items/7/notes",
            "/derived/items/7/notes",
            "/derived/form",
            "/derived/feeds/news.xml",
        ];
        assert_eq!(area_seen, routes);
        let app_seen = app_seen.lock().unwrap().clone();
        assert_eq!(app_seen, routes.iter().flat_map(|route| ["/mcp", route]).collect::<Vec<_>>());
        // A write that reads no body, whose answer is `NoStore`; and one keyed.
        let removed = derived_rpc(&router, call("derived.remove", json!({ "id": "7" })), &ada).await;
        assert_eq!(removed["result"]["structuredContent"]["value"], "ada removed 7", "{removed}");
        let key = "6f1c1e1c-3c4f-4c51-9a3f-6f0b8f6e2a10";
        let order = derived_rpc(&router, call("derived.order", json!({ "sku": "a", "submit": key })), &ada).await;
        assert_eq!(order["result"]["structuredContent"]["value"], format!("a {key}"), "{order}");
    }

    async fn derived_page(crate::Params(at): crate::Params<numbered_api::Numbered>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {:?}", at.shelf, at.limit) }))
    }

    /// A route tool whose parameters are not text.
    #[crate::routes(api = NumberedApi)]
    mod numbered_api {
        #[route("/numbered")]
        pub struct NumberedApi;

        /// Reads a shelf.
        #[route("/numbered/{shelf}", get = derived_page, tool = "numbered.get", tool_output = DerivedValue)]
        pub struct Numbered {
            pub shelf: u32,
            pub limit: Option<u8>,
        }
    }

    /// A route tool's failure is one text, the `detail` of its route's 400: the `fields` a client of
    /// the route gets beside it say the same, and a tool's failure has no place for them.
    #[tokio::test]
    async fn a_route_tool_s_wrong_argument_is_the_detail_of_its_route_s_failure() {
        let tools = Tools::<()>::new("numbered", "1.0").from_route::<numbered_api::Numbered>();
        let app = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)));
        let router = app.api(numbered_api::api).router();
        let fits = derived_rpc(&router, call("numbered.get", json!({ "shelf": 7, "limit": 5 })), &[]).await;
        assert_eq!(fits["result"]["structuredContent"]["value"], "7 Some(5)", "{fits}");
        let wrong = derived_rpc(&router, call("numbered.get", json!({ "shelf": 7, "limit": 300 })), &[]).await;
        assert_eq!(wrong["result"]["isError"], true, "{wrong}");
        assert_eq!(
            wrong["result"]["content"][0]["text"],
            "invalid arguments: Failed to deserialize query string: limit: invalid value: string \"300\", expected u8",
            "{wrong}"
        );
        assert!(!wrong.to_string().contains("fields"), "{wrong}");
    }

    /// A tree two types to an array, which ends: without the bound a deep one reads.
    #[derive(crate::json::FromJson)]
    pub struct DeepTree(#[allow(dead_code)] Option<Vec<DeepTree>>);

    /// An `Option` of itself, which a value that is not `null` never ends.
    #[derive(crate::json::FromJson)]
    pub struct DeepLink(#[allow(dead_code)] Option<Box<DeepLink>>);

    #[derive(crate::json::FromJson)]
    #[allow(dead_code)]
    pub struct DeepInput {
        tree: Option<DeepTree>,
        link: Option<DeepLink>,
    }

    async fn deep_save(_: crate::Json<DeepInput>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: "read".to_owned() }))
    }

    /// A newtype with a schema, which a tool's parameter needs.
    #[derive(crate::json::FromJson)]
    pub struct Held<T>(#[allow(dead_code)] T);
    pub type Held4<T> = Held<Held<Held<Held<T>>>>;
    pub type Held16<T> = Held4<Held4<Held4<Held4<T>>>>;
    pub type Held31 = Held16<Held4<Held4<Held4<Held<Held<Held<u32>>>>>>>;
    pub type Held32 = Held16<Held16<u32>>;

    impl<T: std::fmt::Display> std::fmt::Display for Held<T> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fmt(f)
        }
    }

    async fn deep_read(_: crate::Params<deep_routes::DeepRead>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: "read".to_owned() }))
    }

    #[crate::routes]
    mod deep_routes {
        /// Saves a tree.
        #[route("/deep", post = deep_save, tool = "deep.route", tool_output = DerivedValue)]
        pub struct Deep;

        /// Saves a tree, beside a read that is a tool of its own.
        #[route("/deep-read", get = deep_read, post = deep_save,
            tool(get) = "deep.read", tool_output(get) = DerivedValue, tool = "deep.beside", tool_output = DerivedValue)]
        pub struct DeepRead {
            /// Through 32 types, the `Option` among them.
            pub at: Option<super::Held31>,
            pub past: Option<super::Held32>,
        }
    }

    /// A tool's input is read through at most 128 types inside one another, as a JSON body is: by a
    /// tool of its own, reading or writing, and by a route's, whose handler reads it as its body.
    /// The type that ends comes first, so a missing bound fails there. The arguments of a route's
    /// read are its parameters, read through at most 32.
    #[tokio::test]
    async fn a_tool_s_input_past_the_nesting_bound_is_refused() {
        let tools = Tools::<()>::new("deep", "1.0")
            .tool("deep.own", "Saves a tree.", |_, _: DeepInput| async {
                Ok::<_, ToolError>(DerivedValue { value: "read".to_owned() })
            })
            .read_tool("deep.look", "Reads a tree.", |_, _: DeepInput| async {
                Ok::<_, ToolError>(DerivedValue { value: "read".to_owned() })
            })
            .from_route::<deep_routes::Deep>()
            .from_route::<deep_routes::DeepRead>();
        let mut routes = deep_routes::router();
        routes.0 = routes.0.route("/mcp", tools.route::<()>().0);
        let router = crate::App::new(routes).router();
        let arrays = |n: usize| (0..n).fold(Value::Null, |inner, _| if inner.is_null() { json!([]) } else { json!([inner]) });
        for (input, reads) in [(json!({ "at": 1 }), true), (json!({ "past": 1 }), false)] {
            let answer = derived_rpc(&router, call("deep.read", input), &[]).await;
            assert_eq!(answer["result"]["structuredContent"]["value"] == "read", reads, "{answer}");
            assert_eq!(answer.to_string().contains("past: a value nests at most 32 types deep"), !reads, "{answer}");
        }
        for name in ["deep.own", "deep.look", "deep.route", "deep.beside"] {
            for (input, reads) in [
                // The field's `Option`, then two types to an array.
                (json!({ "tree": arrays(63) }), true),
                (json!({ "tree": arrays(64) }), false),
                (json!({ "link": null }), true),
                (json!({ "link": 1 }), false),
            ] {
                let said = format!("{name} {}", input.to_string().chars().take(12).collect::<String>());
                let answer = derived_rpc(&router, call(name, input), &[]).await;
                if reads {
                    assert_eq!(answer["result"]["structuredContent"]["value"], "read", "{said}: {answer}");
                } else {
                    assert!(answer.to_string().contains("a value nests at most 128 types deep"), "{said}: {answer}");
                }
            }
        }
    }

    /// The endpoint's route in an API inside the routes' area, for
    /// [`every_middleware_sees_a_route_tool_s_call_as_its_route_s_request`].
    #[derive(crate::Route)]
    #[route("/derived/mcp")]
    struct AreaMcp;

    async fn derived_api_remove(crate::Params(thing): crate::Params<derived_api::Thing>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("removed {}", thing.id) }))
    }

    /// A route tool in an API, for [`every_middleware_sees_a_route_tool_s_call_as_its_route_s_request`].
    #[crate::routes(api = DerivedApi)]
    mod derived_api {
        #[route("/derived-api")]
        pub struct DerivedApi;

        /// Removes a thing.
        #[route("/derived-api/things/{id}", delete = derived_api_remove, tool = "api.remove", tool_output = DerivedValue)]
        pub struct Thing {
            pub id: String,
        }
    }

    /// Writes each request it sees into the list as its method, its path, the route it matched
    /// and whether it is a route tool's call (`tool`, by its [`ToolCall`]) or a client's own
    /// (`client`).
    struct Saw(SeenPaths);

    impl crate::Middleware for Saw {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let matched = req.extensions().get::<crate::middleware::MatchedPath>().map_or("-", |matched| matched.as_str());
            let from = if req.extensions().get::<ToolCall>().is_some() { "tool" } else { "client" };
            self.0.lock().unwrap().push(format!("{} {} {matched} {from}", req.method(), req.uri().path()));
            next.run(req).await
        }
    }

    /// A route tool's call goes through every middleware its route's request would, each seeing
    /// the route's method, URL and matched route, so one that decides by route or method decides
    /// for the call: the app's, the route's area's or API's, and an area's around both the endpoint
    /// and the route. The MCP request that asked for it went through the app's and the endpoint's
    /// area's and API's before; only the call carries the [`ToolCall`] mark.
    #[tokio::test]
    async fn every_middleware_sees_a_route_tool_s_call_as_its_route_s_request() {
        let seen: [SeenPaths; 4] = Default::default();
        let [app_seen, area_seen, endpoint_seen, api_seen] = seen.clone();
        let tools =
            Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>().from_route::<derived_api::Thing>();
        let router = crate::App::new(crate::Routes::new())
            .middleware(Saw(app_seen))
            .area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Saw(area_seen)))
            .api::<AreaMcp>(move |api| api.route::<AreaMcp>(tools.route()).middleware(Saw(endpoint_seen)))
            .api(move |routes| derived_api::api(routes).middleware(Saw(api_seen)))
            .router();
        for (name, arguments, value) in
            [("derived.get", json!({ "id": "1" }), "ada kept 1 "), ("api.remove", json!({ "id": "2" }), "removed 2")]
        {
            let req = Request::post("/derived/mcp")
                .header("content-type", "application/json")
                .header("authorization", "Bearer ada")
                .body(Body::from(call(name, arguments).to_string()))
                .unwrap();
            let (status, _, body) = send(&router, req).await;
            let body: Value = serde_json::from_str(&body).unwrap();
            assert_eq!((status, &body["result"]["structuredContent"]["value"]), (StatusCode::OK, &json!(value)), "{body}");
        }
        let mcp = "POST /derived/mcp /derived/mcp client";
        let get = "GET /derived/items/1 /derived/items/{id} tool";
        let delete = "DELETE /derived-api/things/2 /derived-api/things/{id} tool";
        let [app, area, endpoint, api] = seen.map(|seen| seen.lock().unwrap().clone());
        assert_eq!(app, [mcp, get, mcp, delete], "the app's");
        assert_eq!(area, [mcp, get, mcp], "the area's, around the endpoint and the item");
        assert_eq!(endpoint, [mcp, mcp], "the endpoint's API's");
        assert_eq!(api, [delete], "the API's");
    }

    /// Writes where the route's path each request to the item matched is kept, and whether it is a
    /// route tool's call: the routes that matched it (a per-core worker's copy has its own paths).
    struct Matched(Arc<std::sync::Mutex<Vec<(usize, bool)>>>);

    impl crate::Middleware for Matched {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            if let Some(matched) = req.extensions().get::<crate::middleware::MatchedPath>() {
                if matched.as_str() == "/derived/items/{id}" {
                    let tool = req.extensions().get::<ToolCall>().is_some();
                    self.0.lock().unwrap().push((matched.as_str().as_ptr() as usize, tool));
                }
            }
            next.run(req).await
        }
    }

    /// Under `App::per_core`, a route tool's call goes through the routes of the worker that
    /// answered its MCP request, as that worker's own requests to the route do, not through routes
    /// every worker shares: the matched route's path is the worker's own.
    #[tokio::test]
    async fn a_route_tool_s_call_goes_through_its_worker_s_own_routes() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>();
        let router = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .middleware(Matched(Arc::clone(&seen)))
            .area(|area| derived_routes::area(area, DerivedState("kept")))
            .router();
        let bearer = [("authorization", "Bearer ada")];
        let mut places = Vec::new();
        for routes in [router.clone(), router.for_worker(), router.for_worker()] {
            let answer = derived_rpc(&routes, call("derived.get", json!({ "id": "1" })), &bearer).await;
            assert_eq!(answer["result"]["structuredContent"]["value"], "ada kept 1 ", "{answer}");
            let req = Request::get("/derived/items/1").header("authorization", "Bearer ada").body(Body::empty()).unwrap();
            assert_eq!(send(&routes, req).await.0, StatusCode::OK);
            let [(call, true), (own, false)] = seen.lock().unwrap().drain(..).collect::<Vec<_>>()[..] else {
                panic!("one call and one client request to the item");
            };
            assert_eq!(call, own, "the call matched on the routes that answered its MCP request");
            places.push(own);
        }
        assert!(places[0] != places[1] && places[1] != places[2] && places[0] != places[2], "each worker's own: {places:?}");
    }

    /// Counts the requests it sees that are no route tool's call, as a rate limit would.
    struct CountsClients(Arc<std::sync::atomic::AtomicUsize>);

    impl crate::Middleware for CountsClients {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            if req.extensions().get::<ToolCall>().is_none() {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            next.run(req).await
        }
    }

    /// A limit of the app's that skips a marked request counts each tool call once, as its MCP
    /// request, though the call goes through it too.
    #[tokio::test]
    async fn a_limit_that_skips_a_tool_call_counts_each_call_once() {
        let (counted, seen) = (Arc::new(std::sync::atomic::AtomicUsize::new(0)), SeenPaths::default());
        let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedFeed>();
        let router = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .middleware((CountsClients(Arc::clone(&counted)), Seen(Arc::clone(&seen), false)))
            .area(|area| derived_routes::area(area, DerivedState("kept")))
            .router();
        for name in ["news", "sports", "weather"] {
            let feed = derived_rpc(&router, call("derived.feed", json!({ "name": name })), &[]).await;
            assert_eq!(feed["result"]["structuredContent"]["value"], name, "{feed}");
        }
        assert_eq!(counted.load(std::sync::atomic::Ordering::SeqCst), 3, "one for each call");
        assert_eq!(seen.lock().unwrap().len(), 6, "each call went through the app's middleware twice");
    }

    /// Writes a caching header and a request id on every answer or, with `.0`, passes a route
    /// tool's call on without them, and counts the answers it wrote them on.
    struct AddsHeaders(bool, Arc<std::sync::atomic::AtomicUsize>);

    impl crate::Middleware for AddsHeaders {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            if self.0 && req.extensions().get::<ToolCall>().is_some() {
                return next.run(req).await;
            }
            let mut res = next.run(req).await;
            res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static("max-age=60"));
            res.headers_mut().insert("x-request-id", HeaderValue::from_static("r-1"));
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            res
        }
    }

    /// A tool's result takes nothing of the headers a middleware adds to its route's answer, so one
    /// that only adds them may pass the call on, as [`ToolCall`] says: a call that answers and one
    /// its route refuses give the same head and body either way, with the headers the middleware
    /// put on the MCP request's own answer. Passed on, a call runs it once, not twice.
    #[tokio::test]
    async fn a_middleware_that_only_adds_headers_may_pass_a_route_tool_s_call_on() {
        let mut answers = Vec::new();
        for (passes, runs) in [(false, 2), (true, 1)] {
            let wrote = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let tools = Tools::<()>::new("derived", "1.0")
                .from_route::<derived_routes::DerivedItem>()
                .from_route::<derived_routes::DerivedFeed>();
            let router = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
                .middleware(AddsHeaders(passes, wrote.clone()))
                .area(|area| derived_routes::area(area, DerivedState("kept")))
                .router();
            for (name, arguments) in [("derived.feed", json!({ "name": "news" })), ("derived.get", json!({ "id": "1" }))] {
                let req = Request::post("/mcp")
                    .header("content-type", "application/json")
                    .body(Body::from(call(name, arguments).to_string()))
                    .unwrap();
                let (status, headers, body) = send(&router, req).await;
                assert_eq!(headers["x-request-id"], "r-1", "{name}: {body}");
                assert_eq!(wrote.swap(0, std::sync::atomic::Ordering::Relaxed), runs, "{name}: passes {passes}");
                answers.push((name, status, headers, body));
            }
        }
        let (runs, passes) = answers.split_at(2);
        assert_eq!(runs, passes);
        assert_eq!((runs[0].1, runs[1].1), (StatusCode::OK, StatusCode::UNAUTHORIZED), "{runs:?}");
    }

    /// A middleware that lets one request through at a time, as a concurrency limit does, and,
    /// with `admits`, lets a route tool's call through without a place: its MCP request holds one.
    struct OneAtATime(Arc<tokio::sync::Semaphore>, bool);

    impl crate::Middleware for OneAtATime {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            if self.1 && req.extensions().get::<ToolCall>().is_some() {
                return next.run(req).await;
            }
            let _place = self.0.acquire().await.expect("the semaphore is never closed");
            next.run(req).await
        }
    }

    /// A concurrency limit of one place that admits a route tool's call answers the call: its MCP
    /// request holds the place while the call is answered. One that asks a place of the call too
    /// waits for it until a deadline ends the request, which is why [`ToolCall`] says to admit it.
    #[tokio::test]
    async fn a_limit_of_one_place_that_admits_a_tool_call_answers_it() {
        let router = |admits: bool| {
            let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedFeed>();
            crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
                .middleware(OneAtATime(Arc::new(tokio::sync::Semaphore::new(1)), admits))
                .area(|area| derived_routes::area(area, DerivedState("kept")))
                .router()
        };
        let admitting = router(true);
        let feed = derived_rpc(&admitting, call("derived.feed", json!({ "name": "news" })), &[]);
        let feed = tokio::time::timeout(std::time::Duration::from_secs(10), feed).await.expect("the call waits for no place");
        assert_eq!(feed["result"]["structuredContent"]["value"], "news", "{feed}");
        let asking = router(false);
        let feed = derived_rpc(&asking, call("derived.feed", json!({ "name": "news" })), &[]);
        let waited = tokio::time::timeout(std::time::Duration::from_millis(300), feed).await;
        assert!(waited.is_err(), "a call that asks for the place its MCP request holds waits for it");
    }

    /// A limit of one route's requests, by the route it matched: past `.1` of them it refuses
    /// each, as a per-route rate limit does, a route tool's call as a client's own.
    struct PerRoute(&'static str, usize, Arc<std::sync::atomic::AtomicUsize>);

    impl crate::Middleware for PerRoute {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            use crate::response::IntoResponse;
            let matched = req.extensions().get::<crate::middleware::MatchedPath>().map(|matched| matched.as_str());
            if matched == Some(self.0) && self.2.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= self.1 {
                return crate::Refused::too_many(std::time::Duration::from_secs(30)).into_response();
            }
            next.run(req).await
        }
    }

    /// A per-route limit counts a route tool's call and refuses one past the route's limit, the
    /// tool's `Refused` failure: the MCP request that asked for it went to the endpoint's path, so
    /// the limit never counted it, and a limit that skipped the call for its [`ToolCall`] would
    /// let an agent past it without end.
    #[tokio::test]
    async fn a_per_route_limit_counts_and_refuses_a_route_tool_s_call() {
        let counted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedFeed>();
        let router = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .middleware(PerRoute("/derived/feeds/{name}", 2, Arc::clone(&counted)))
            .area(|area| derived_routes::area(area, DerivedState("kept")))
            .router();
        for name in ["news", "sports"] {
            let feed = derived_rpc(&router, call("derived.feed", json!({ "name": name })), &[]).await;
            assert_eq!(feed["result"]["structuredContent"]["value"], name, "{feed}");
        }
        let refused = derived_rpc(&router, call("derived.feed", json!({ "name": "weather" })), &[]).await;
        assert_eq!(refused["result"]["isError"], true, "{refused}");
        let text = refused["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("refused, read the current state first:"), "{refused}");
        assert_eq!(counted.load(std::sync::atomic::Ordering::SeqCst), 3, "each call counted once, no MCP request");
    }

    /// What the route refuses is the tool's failure, by its status: the area's middleware, the
    /// caller its `Identify` does not find, a record that is not there with its message.
    /// Arguments the input does not have are refused before any request.
    #[tokio::test]
    async fn a_route_tool_s_failures_are_its_route_s() {
        let (router, _, area_seen) = derived_app(true);
        let text = |res: &Value| {
            assert_eq!(res["result"]["isError"], true, "{res}");
            res["result"]["content"][0]["text"].as_str().unwrap().to_owned()
        };
        let ada = [("authorization", "Bearer ada")];
        let denied =
            derived_rpc(&router, call("derived.get", json!({ "id": "1" })), &[("authorization", "Bearer ada"), ("x-deny", "1")])
                .await;
        assert_eq!(text(&denied), "not allowed: denied by the area");
        let unknown = derived_rpc(&router, call("derived.get", json!({ "id": "1", "title": "x" })), &ada).await;
        assert_eq!(text(&unknown), "invalid arguments: unknown argument `title`");
        let missing = derived_rpc(&router, call("derived.get", json!({ "tag": ["x"] })), &ada).await;
        assert_eq!(text(&missing), "invalid arguments: missing argument `id`");
        let object = derived_rpc(&router, call("derived.get", json!({ "id": "1", "tag": [{}] })), &ada).await;
        assert!(text(&object).starts_with("invalid arguments: tag:"), "{object}");
        let none = derived_rpc(&router, call("derived.get", json!({ "id": "missing" })), &ada).await;
        assert_eq!(text(&none), "invalid arguments: no item missing");
        let unreadable = derived_rpc(&router, call("derived.save", json!({ "id": "7", "note": 5 })), &ada).await;
        assert!(text(&unreadable).starts_with("invalid arguments:"), "{unreadable}");
        assert_eq!(area_seen.lock().unwrap().len(), 3, "the refused arguments sent no request");
        // An answer a middleware spoiled is not spliced into the call's: JSON that does not parse, or
        // a success that is not JSON, is the tool's internal error, logged, not sent.
        for spoiled in ["x-garble", "x-text"] {
            let (res, log) =
                logging(derived_rpc(&router, call("derived.get", json!({ "id": "1" })), &[ada[0], (spoiled, "1")])).await;
            assert_eq!(text(&res), "internal error", "{spoiled}: {res}");
            assert!(log.contains("its route answered"), "{spoiled}: {log}");
        }
        // The route's own bytes through a middleware's wrapper are parsed, then sent.
        let wrapped = derived_rpc(&router, call("derived.get", json!({ "id": "1" })), &[ada[0], ("x-wrap", "1")]).await;
        assert_eq!(wrapped["result"]["isError"], false, "x-wrap: {wrapped}");
        assert_eq!(wrapped["result"]["structuredContent"]["value"], "ada kept 1 ", "x-wrap: {wrapped}");
        // A value that is no object, refused as a closure tool's is. A debug build panics there.
        #[cfg(not(debug_assertions))]
        {
            let (res, log) =
                logging(derived_rpc(&router, call("derived.get", json!({ "id": "1" })), &[ada[0], ("x-array", "1")])).await;
            assert_eq!(text(&res), "internal error", "x-array: {res}");
            assert!(log.contains("must write one JSON object"), "x-array: {log}");
        }
    }

    /// A `ToJson` the app wrote by hand, and wrote wrong when it holds nothing.
    pub struct HandWritten(Option<u8>);

    impl ToJson for HandWritten {
        fn write_json(&self, out: &mut Vec<u8>) {
            out.extend_from_slice(b"{\"a\":");
            if let Some(n) = self.0 {
                n.write_json(out);
            }
            out.push(b'}');
        }
    }

    impl ToJsonSchema for HandWritten {
        fn json_schema(_: &mut Generator) -> Value {
            json!({ "type": "object" })
        }
    }

    /// Members the app writes by hand, wrong, for a type serde alone would write well.
    #[derive(serde::Serialize)]
    pub struct HandMembers;

    impl crate::json::ToJsonMembers for HandMembers {
        fn write_json_members(&self, out: &mut Vec<u8>, _: bool) -> bool {
            out.extend_from_slice(b",\"kind\":");
            false
        }
    }

    impl ToJsonSchema for HandMembers {
        fn json_schema(_: &mut Generator) -> Value {
            json!({ "type": "object" })
        }
    }

    #[derive(crate::json::ToJson)]
    pub struct Flattens {
        id: u8,
        #[serde(flatten)]
        kind: HandMembers,
    }

    async fn flattened() -> crate::JsonResult<Flattens> {
        Ok(crate::Json(Flattens { id: 1, kind: HandMembers }))
    }

    /// Says its JSON is well formed, and it is not: what shows whether a call parsed it. Holds how
    /// much white space it writes.
    pub struct Vouched(usize);

    impl ToJson for Vouched {
        fn write_json(&self, out: &mut Vec<u8>) {
            out.extend_from_slice(b"{\"a\":");
            out.resize(out.len() + self.0, b' ');
            out.push(b'}');
        }
        fn __well_formed() -> bool {
            true
        }
    }

    impl ToJsonSchema for Vouched {
        fn json_schema(_: &mut Generator) -> Value {
            json!({ "type": "object" })
        }
    }

    async fn vouched() -> crate::JsonResult<Vouched> {
        Ok(crate::Json(Vouched(0)))
    }

    async fn vouched_kept() -> crate::Public<crate::JsonResult<Vouched>> {
        crate::Public::new(std::time::Duration::from_secs(60), crate::JsonResult::Ok(crate::Json(Vouched(5000))))
    }

    async fn hand_written(crate::Params(at): crate::Params<hand_api::HandThing>) -> crate::JsonResult<HandWritten> {
        Ok(crate::Json(HandWritten(at.n)))
    }

    #[crate::routes(api = HandApi)]
    mod hand_api {
        #[route("/hand-api")]
        pub struct HandApi;

        /// Reads what the app writes itself.
        #[route("/hand-api/thing", get = hand_written, tool = "hand.get", tool_output = HandWritten)]
        pub struct HandThing {
            pub n: Option<u8>,
        }

        /// Reads what flattens members the app writes itself.
        #[route("/hand-api/flat", get = flattened, tool = "hand.flat", tool_output = Flattens)]
        pub struct HandFlat;

        /// Reads what says it is well formed.
        #[route("/hand-api/vouched", get = vouched, tool = "hand.vouched", tool_output = Vouched)]
        pub struct Vouches;

        /// Reads one the app may keep.
        #[route("/hand-api/kept", get = vouched_kept, tool = "hand.kept", tool_output = Vouched)]
        pub struct VouchesKept;
    }

    fn hand_app() -> Router {
        let tools = Tools::<()>::new("hand", "1.0")
            .from_route::<hand_api::HandThing>()
            .from_route::<hand_api::HandFlat>()
            .from_route::<hand_api::Vouches>()
            .from_route::<hand_api::VouchesKept>();
        crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0))).api(hand_api::api).router()
    }

    /// A release build does not parse again what a type that writes well-formed JSON wrote, once
    /// the answer has come through the app's own stages; a debug build does. (A type that is wrong
    /// about itself shows which.)
    #[tokio::test]
    async fn only_a_debug_build_parses_a_route_tool_s_well_formed_answer() {
        let call = call("hand.vouched", json!({})).to_string();
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(call)).unwrap();
        let (res, _) = logging(hand_app().oneshot(req)).await;
        let body = res.unwrap().into_body().collect().await.unwrap().to_bytes();
        let body = std::str::from_utf8(&body).unwrap();
        assert_eq!(body.contains(r#""structuredContent":{"a":}"#), !cfg!(debug_assertions), "{body}");
        assert_eq!(body.contains("internal error"), cfg!(debug_assertions), "{body}");
    }

    /// A release build too parses a route's answer whose `ToJson` or flattened members the app wrote
    /// by hand, and one the app keeps, whatever its type says, before it is spliced into the call's:
    /// what does not parse is the tool's internal error, not sent.
    #[tokio::test]
    async fn a_route_tool_s_answer_an_app_s_own_to_json_wrote_is_parsed() {
        let router = hand_app();
        let good = derived_rpc(&router, call("hand.get", json!({ "n": 7 })), &[]).await;
        assert_eq!(good["result"]["structuredContent"], json!({ "a": 7 }), "{good}");
        for tool in ["hand.get", "hand.flat", "hand.kept", "hand.kept"] {
            let (bad, log) = logging(derived_rpc(&router, call(tool, json!({})), &[])).await;
            assert_eq!(bad["result"]["content"][0]["text"], "internal error", "{tool}: {bad}");
            assert!(log.contains("its route answered JSON that does not parse"), "{tool}: {log}");
        }
    }

    /// Which events a test's subscriber takes.
    type Takes = fn(&tracing::Metadata<'_>) -> bool;

    /// The access events `requests` write that `takes` takes, without the time each took.
    fn access_lines(takes: Takes, requests: impl std::future::Future<Output = ()>) -> Vec<String> {
        use tracing_subscriber::layer::SubscriberExt;
        let lines = crate::tests::Lines(Arc::default());
        let writer = lines.clone();
        let format = tracing_subscriber::fmt::layer().with_ansi(false).without_time().with_writer(move || writer.clone());
        let guard = crate::tests::log_with(
            tracing_subscriber::registry().with(format).with(tracing_subscriber::filter::filter_fn(takes)),
        );
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(requests);
        drop(guard);
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert!(!text.contains("secret"), "{text}");
        text.lines()
            .filter(|line| line.contains("corten::access"))
            .map(|line| line.trim_start().split(" bytes=").next().unwrap().split(" duration=").next().unwrap().to_owned())
            .collect()
    }

    /// Under the access log, the request a route tool's call sends its route writes an event of its
    /// own before the MCP request's line, under a target no client request's line has: the tool, and
    /// the method, path (no query), route as written and status the call reached. A tool that sends
    /// no request, and a call that reaches no route, writes none, nor does any call with the log
    /// off, with a filter that leaves the target out, or a client's own request to the route. An
    /// app with a layer writes the same (per-core workers share one set of routes under the log).
    #[test]
    fn a_route_tool_s_call_writes_its_event_under_the_access_log() {
        let app = |log: bool, layered: bool| {
            let tools = Tools::<()>::new("derived", "1.0")
                .from_route::<derived_routes::DerivedItem>()
                .from_route::<derived_routes::DerivedRemove>()
                .from_route::<derived_routes::DerivedFeed>()
                .read_tool("closure", "Sends no request.", |(), _: DerivedBody| async {
                    Ok(DerivedValue { value: String::new() })
                });
            let app = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
                .access_log(log)
                .area(|area| derived_routes::area(area, DerivedState("kept")).middleware(Seen(Arc::default(), true)));
            match layered {
                true => app.layer(tower::layer::util::Identity::new()).router(),
                false => app.router(),
            }
        };
        let lines = |router: &Router, takes: Takes| {
            access_lines(takes, async {
                let ada = [("authorization", "Bearer ada")];
                let denied = [ada[0], ("x-deny", "1")];
                let get = json!({ "id": "a b", "tag": ["secret"] });
                derived_rpc(router, call("derived.get", get), &ada).await;
                derived_rpc(router, call("derived.remove", json!({ "id": "7" })), &denied).await;
                derived_rpc(router, call("derived.feed", json!({ "name": "news" })), &[]).await;
                // No request is made of any route.
                derived_rpc(router, call("derived.remove", json!({ "id": "7", "other": 1 })), &ada).await;
                derived_rpc(router, call("closure", json!({ "note": "" })), &ada).await;
                let own = Request::get("/derived/feeds/news.xml").body(Body::empty()).unwrap();
                assert_eq!(router.clone().oneshot(own).await.unwrap().status(), StatusCode::OK);
            })
        };
        let mcp = r#"INFO corten::access: corten: request method=POST path="/mcp" route="/mcp" status=200"#;
        let tool = |fields: &str| format!("INFO corten::access::tool: corten: tool call {fields}");
        let get = tool(r#"tool="derived.get" method=GET path="/derived/items/a%20b" route="/derived/items/{id}" status=200"#);
        let remove = tool(
            r#"tool="derived.remove" method=DELETE path="/derived/items/7/removal" route="/derived/items/{id}/removal" status=403"#,
        );
        let feed =
            tool(r#"tool="derived.feed" method=GET path="/derived/feeds/news.xml" route="/derived/feeds/{name}.xml" status=200"#);
        let own = r#"INFO corten::access: corten: request method=GET path="/derived/feeds/news.xml" route="/derived/feeds/{name}.xml" status=200"#;
        let access: Takes = |event| event.target().starts_with("corten::access");
        let clients: Takes = |event| event.target() == "corten::access";
        // A filter on one of the event's fields sees it.
        let tools: Takes = |event| event.fields().field("tool").is_some();
        let all = [&*get, mcp, &*remove, mcp, &*feed, mcp, mcp, mcp, own];
        for (name, router) in [("plain", app(true, false)), ("layered", app(true, true))] {
            assert_eq!(lines(&router, access), all, "{name}");
            assert_eq!(lines(&router, clients), [mcp, mcp, mcp, mcp, mcp, own], "{name}");
            assert_eq!(lines(&router, tools), [&*get, &*remove, &*feed], "{name}");
        }
        assert_eq!(lines(&app(false, false), access), Vec::<String>::new());
    }

    /// Starts work and never answers.
    async fn waits_start(_: crate::Params<unanswered_routes::Waits>) -> crate::JsonResult<DerivedValue> {
        std::future::pending().await
    }

    async fn section_item(crate::Params(at): crate::Params<unanswered_routes::SectionItem>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {}", at.section, at.id) }))
    }

    #[crate::routes]
    mod unanswered_routes {
        #[route("/waits/{id}", post = waits_start, tool = "waits.start", tool_output = DerivedValue)]
        pub struct Waits {
            pub id: String,
        }

        #[route("/{section}/{id}", get = section_item, tool = "section.get", tool_output = DerivedValue)]
        pub struct SectionItem {
            pub section: String,
            pub id: String,
        }
    }

    /// The event of a call its route did not answer: one the endpoint's own deadline ended names
    /// the route, which may have done its work, and no status; one whose path an API's prefix
    /// holds, which the API answers as an unknown URL of its own, names no route, as a client's
    /// line for that URL does.
    #[test]
    fn a_route_tool_s_call_its_route_did_not_answer_writes_what_is_known() {
        let tools = Tools::<()>::new("events", "1.0")
            .from_route::<unanswered_routes::Waits>()
            .from_route::<unanswered_routes::SectionItem>();
        let router = crate::App::new(unanswered_routes::router())
            .access_log(true)
            .api::<Mcp>(|api| api.route::<Mcp>(tools.route()).deadline(std::time::Duration::from_millis(50)))
            .router();
        let lines = access_lines(|event| event.target().starts_with("corten::access"), async {
            derived_rpc(&router, call("waits.start", json!({ "id": "7" })), &[]).await;
            derived_rpc(&router, call("section.get", json!({ "section": "mcp", "id": "7" })), &[]).await;
            let own = Request::get("/mcp/7").body(Body::empty()).unwrap();
            assert_eq!(router.clone().oneshot(own).await.unwrap().status(), StatusCode::NOT_FOUND);
        });
        assert_eq!(
            lines,
            [
                r#"INFO corten::access::tool: corten: tool call tool="waits.start" method=POST path="/waits/7" route="/waits/{id}""#,
                r#"INFO corten::access: corten: request method=POST path="/mcp" route="/mcp" status=503"#,
                r#"INFO corten::access::tool: corten: tool call tool="section.get" method=GET path="/mcp/7" status=404"#,
                r#"INFO corten::access: corten: request method=POST path="/mcp" route="/mcp" status=200"#,
                r#"INFO corten::access: corten: request method=GET path="/mcp/7" status=404"#,
            ]
        );
    }

    /// A route that refuses its caller as unknown (401) is the endpoint's 401, with the route's
    /// challenge, or the endpoint's own for a caller sent to sign in, and RFC 9728's
    /// `resource_metadata` and the endpoint's scopes with an [`Authorization`], so a client with no
    /// token learns where to get one; a token it sent is named invalid. The metadata is always the
    /// endpoint's, which a client checks is for the URL it asked (RFC 9728 3.3): the route's own is
    /// dropped, and a challenge left with nothing else is the endpoint's own. A route's 403 for a
    /// scope its token lacks is the endpoint's 403 for that scope, with the endpoint's metadata.
    /// A `scope` the route's challenge names is kept over the endpoint's: it is what this call
    /// needs. Each is an HTTP status, not a result.
    #[tokio::test]
    async fn a_route_tool_s_refusal_of_its_caller_is_the_endpoint_s() {
        let metadata = "https://cards.example/.well-known/oauth-protected-resource/mcp";
        let authorization = || Authorization::new::<Mcp>("https://cards.example", "https://auth.example").scopes(&["items:read"]);
        for protected in [false, true] {
            let (router, _, area_seen) = derived_app_with(true, protected.then(authorization));
            let refused = |name: &'static str, headers: Vec<(&'static str, &'static str)>| {
                let router = router.clone();
                async move {
                    let mut req = Request::post("/mcp").header("content-type", "application/json");
                    for (name, value) in headers {
                        req = req.header(name, value);
                    }
                    let body = call(name, if name == "derived.visit" { json!({}) } else { json!({ "id": "1" }) });
                    let (status, headers, body) = send(&router, req.body(Body::from(body.to_string())).unwrap()).await;
                    let body: Value = serde_json::from_str(&body).unwrap();
                    assert_eq!((&body["id"], &body["error"]["code"]), (&json!(2), &json!(-32001)), "{name}: {body}");
                    let challenge = headers.get("www-authenticate").map(|value| value.to_str().unwrap().to_owned());
                    (status, challenge, body["error"]["message"].as_str().unwrap().to_owned())
                }
            };
            let completed = |challenge: &str| match protected {
                true => format!(r#"{challenge}, resource_metadata="{metadata}", scope="items:read""#),
                false => challenge.to_owned(),
            };
            let (status, challenge, _) = refused("derived.get", vec![]).await;
            assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(completed(r#"Bearer realm="test""#))), "{protected}");
            let (status, challenge, _) = refused("derived.get", vec![("authorization", "Bearer expired")]).await;
            let expired = completed(r#"Bearer realm="test", error="invalid_token""#);
            assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(expired)), "{protected}");
            // Sent to sign in, which an agent cannot do: the endpoint's own challenge.
            let own = match protected {
                true => format!(r#"Bearer resource_metadata="{metadata}", scope="items:read""#),
                false => r#"Bearer realm="derived""#.to_owned(),
            };
            let (status, challenge, message) = refused("derived.visit", vec![]).await;
            assert_eq!(
                (status, challenge, &*message),
                (StatusCode::UNAUTHORIZED, Some(own.clone()), "unauthorized"),
                "{protected}"
            );
            // Another resource's metadata is dropped, and the endpoint's named in its place.
            let (status, challenge, _) = refused("derived.get", vec![("x-elsewhere", "1")]).await;
            assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(completed(r#"Bearer realm="area""#))), "{protected}");
            let (status, challenge, _) = refused("derived.get", vec![("x-elsewhere", "only")]).await;
            assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(own)), "{protected}");
            let (status, challenge, _) = refused("derived.get", vec![("x-scoped", "1")]).await;
            let scoped = match protected {
                true => format!(r#"Bearer realm="area", scope="items:delete", resource_metadata="{metadata}""#),
                false => r#"Bearer realm="area", scope="items:delete""#.to_owned(),
            };
            assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(scoped)), "{protected}");
            let (status, challenge, message) =
                refused("derived.get", vec![("authorization", "Bearer ada"), ("x-scope", "1")]).await;
            let scope = match protected {
                true => format!(r#"Bearer error="insufficient_scope", scope="items:write", resource_metadata="{metadata}""#),
                false => r#"Bearer error="insufficient_scope", scope="items:write""#.to_owned(),
            };
            assert_eq!((status, challenge, &*message), (StatusCode::FORBIDDEN, Some(scope), "insufficient scope"), "{protected}");
            assert_eq!(area_seen.lock().unwrap().len(), 7, "each reached its route");
        }
    }

    /// A route's 403 is the endpoint's where its `Bearer` challenge says a scope is missing: naming the
    /// endpoint's metadata, and the scope only when the route's can be sent. Another scheme's
    /// challenge that says so is the tool's failure.
    #[tokio::test]
    async fn a_route_s_403_is_the_endpoint_s_for_a_bearer_scope_alone() {
        /// Refuses each request of the area with the challenge its `x-challenge` says.
        struct Refuses;
        impl crate::Middleware for Refuses {
            async fn call(&self, req: Request<Body>, _: impl crate::Next) -> crate::response::Response {
                let mut res = crate::response::IntoResponse::into_response(StatusCode::FORBIDDEN);
                res.headers_mut().insert(header::WWW_AUTHENTICATE, req.headers()["x-challenge"].clone());
                res
            }
        }
        let tools = Tools::<()>::new("derived", "1.0")
            .authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"))
            .from_route::<derived_routes::DerivedItem>();
        let router = crate::App::new(crate::Routes::new())
            .api::<Mcp>(|api| api.route::<Mcp>(tools.route()))
            .area(|area| derived_routes::area(area, DerivedState("kept")).middleware(Refuses))
            .router();
        let unnamed = r#"Bearer error="insufficient_scope", resource_metadata="https://cards.example/.well-known/oauth-protected-resource/mcp""#;
        for (sent, answered) in [
            (r#"Bearer error="insufficient_scope""#, Some(unnamed)),
            (r#"Bearer error="insufficient_scope", scope="items:read  items:write""#, Some(unnamed)),
            (r#"Basic error="insufficient_scope", scope="items:write""#, None),
        ] {
            let req = Request::post("/mcp").header("content-type", "application/json").header("x-challenge", sent);
            let body = call("derived.get", json!({ "id": "1" })).to_string();
            let (status, headers, body) = send(&router, req.body(Body::from(body)).unwrap()).await;
            let challenge = headers.get("www-authenticate").map(|value| value.to_str().unwrap());
            let expected = if answered.is_some() { StatusCode::FORBIDDEN } else { StatusCode::OK };
            assert_eq!((status, challenge), (expected, answered), "{sent}: {body}");
        }
    }

    /// An argument sent as `null` is one left out, and a value the router reads only with the text
    /// after it in its segment (`{name}.xml`) may be a `.`, which alone a client resolves away.
    #[tokio::test]
    async fn a_null_argument_is_left_out_and_a_dot_before_text_is_a_value() {
        let (router, _, area_seen) = derived_app(true);
        for (name, arguments, value) in [
            ("derived.get", json!({ "id": "1", "rev": null, "section": null }), "ada kept 1 "),
            ("derived.feed", json!({ "name": "." }), "."),
        ] {
            let res = derived_rpc(&router, call(name, arguments), &[("authorization", "Bearer ada")]).await;
            assert_eq!(res["result"]["structuredContent"]["value"], value, "{name}: {res}");
        }
        assert_eq!(*area_seen.lock().unwrap(), ["/derived/items/1", "/derived/feeds/..xml"]);
    }

    /// Arguments that are there are an object: a list, a text or `null` is refused.
    #[tokio::test]
    async fn a_call_s_arguments_are_an_object() {
        for arguments in [json!([]), json!("x"), json!(null)] {
            let (status, res) = rpc(call("ping", arguments.clone()), true).await;
            let said = (status, &res["error"]["code"], &res["error"]["message"]);
            assert_eq!(said, (StatusCode::OK, &json!(-32602), &json!("arguments must be an object")), "{arguments}");
        }
    }

    /// An answer's type is JSON in any case and with any parameters, and only by its whole name.
    #[test]
    fn a_media_type_is_read_by_its_name_alone() {
        for (sent, json) in [
            ("application/json", true),
            ("Application/JSON ; charset=utf-8", true),
            ("application/json-seq", false),
            ("text/plain; a=application/json", false),
        ] {
            let headers = HeaderMap::from_iter([(header::CONTENT_TYPE, HeaderValue::from_static(sent))]);
            assert_eq!(is_media(&headers, crate::api::JSON), json, "{sent}");
        }
    }

    /// An output that says it is well formed, so is not parsed, is still looked at at both ends.
    #[test]
    fn an_output_that_is_not_parsed_starts_and_ends_as_an_object() {
        assert_eq!(not_one_object(" {\"a\":1}\n", false), None);
        assert!(not_one_object("{\"a\":1} x", false).is_some());
    }

    /// A route's 401 that sends several challenges is the endpoint's 401 with its `Bearer` one,
    /// the scheme an MCP client's token has, naming the bearer token sent invalid, on an endpoint
    /// that found no caller. On one whose own `Identify` found a caller for a request that sent a
    /// bearer token, the route's refusal is the tool's failure, a result with no challenge: the
    /// endpoint took the request, and a 401 would send a client to authorize again, then to the
    /// same refusal. On one whose `Identify` takes a caller with no token as anonymous, a request
    /// with no token is the endpoint's 401 still, so a client without one learns where to get it.
    /// The rule reads whether a bearer token was sent, not whether the `Identify` read it.
    #[tokio::test]
    async fn a_route_s_401_is_the_endpoint_s_unless_the_endpoint_took_the_request_s_token() {
        let unknown = |router: Router, token: bool| async move {
            let mut req = Request::post("/mcp").header("content-type", "application/json").header("x-unknown", "1");
            if token {
                req = req.header("authorization", "Bearer ada");
            }
            let body = call("derived.get", json!({ "id": "1" }));
            let (status, headers, body) = send(&router, req.body(Body::from(body.to_string())).unwrap()).await;
            let challenges: Vec<String> =
                headers.get_all("www-authenticate").iter().map(|value| value.to_str().unwrap().to_owned()).collect();
            (status, challenges, serde_json::from_str::<Value>(&body).unwrap())
        };
        // An endpoint for anyone found no caller: the token the route refused is named invalid.
        let (anyone, _, _) = derived_app(true);
        let (status, challenges, body) = unknown(anyone, true).await;
        assert_eq!(
            (status, &*challenges),
            (StatusCode::UNAUTHORIZED, &[r#"Bearer realm="area", error="invalid_token""#.to_owned()][..]),
            "{body}"
        );
        // An endpoint whose `Identify` found `ada` by the token.
        let tools = Tools::<crate::Caller<Agent>>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>();
        let area_seen = SeenPaths::default();
        let checked = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Seen(area_seen, true)))
            .router();
        let (status, challenges, body) = unknown(checked.clone(), true).await;
        assert_eq!((status, challenges.len()), (StatusCode::OK, 0), "{body}");
        assert_eq!(body["result"]["isError"], true, "{body}");
        assert_eq!(body["result"]["content"][0]["text"], "not allowed: its route does not take this caller", "{body}");
        // The control: without the area's refusal, the same call reaches the route as `ada`.
        let found = derived_rpc(&checked, call("derived.get", json!({ "id": "1" })), &[("authorization", "Bearer ada")]).await;
        assert_eq!(found["result"]["structuredContent"]["value"], "ada kept 1 ", "{found}");
        // An endpoint whose `Identify` takes a caller with no token as a guest: the request sent no
        // token, so the route's 401 is the endpoint's, with no token to name invalid.
        let tools = Tools::<crate::Caller<Guest>>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>();
        let area_seen = SeenPaths::default();
        let guests = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Seen(area_seen, true)))
            .router();
        let (status, challenges, body) = unknown(guests.clone(), false).await;
        assert_eq!((status, &*challenges), (StatusCode::UNAUTHORIZED, &[r#"Bearer realm="area""#.to_owned()][..]), "{body}");
        // The route's own refusal of a caller with no token, as the area lets the request through.
        let anonymous = derived_rpc(&guests, call("derived.get", json!({ "id": "1" })), &[]).await;
        assert_eq!(anonymous["error"]["code"], -32001, "{anonymous}");
        // A bearer token sent to an endpoint that found its caller: the route's 401 is the tool's
        // failure, though `Guest` never read the token. An expired token would be "not allowed"
        // with no sign to get a new one, which is why an `Identify` an endpoint with route tools
        // uses must refuse a token it cannot validate
        // ([`an_endpoint_that_refuses_a_bad_token_answers_it_with_its_own_401`]).
        let (status, challenges, body) = unknown(guests, true).await;
        assert_eq!((status, challenges.len(), &body["result"]["isError"]), (StatusCode::OK, 0, &json!(true)), "{body}");
        assert_eq!(body["result"]["content"][0]["text"], "not allowed: its route does not take this caller", "{body}");
    }

    /// A caller found for a request with no bearer token, as a guest, and for one whose token it
    /// validates (`ada`); any other token, an expired one among them, it refuses as invalid.
    #[derive(Clone, Hash)]
    struct CheckedGuest;

    impl<S: Sync> crate::Identify<S> for CheckedGuest {
        async fn identify(parts: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
            match crate::caller::bearer(&parts.headers) {
                None | Some("ada") => Ok(CheckedGuest),
                Some(_) => Err(crate::Refused::unauthorized(crate::Challenge::bearer("guest").param("error", "invalid_token"))),
            }
        }
    }

    /// An endpoint whose `Identify` takes anonymous callers and refuses a bearer token it cannot
    /// validate answers an expired token with its own 401, naming its metadata, before any call
    /// reaches a route, so the client gets a new token. The route's 401 to a token the endpoint
    /// validated is the tool's failure still.
    #[tokio::test]
    async fn an_endpoint_that_refuses_a_bad_token_answers_it_with_its_own_401() {
        let metadata = "https://cards.example/.well-known/oauth-protected-resource/mcp";
        let authorization = Authorization::new::<Mcp>("https://cards.example", "https://auth.example").scopes(&["items:read"]);
        let tools = Tools::<crate::Caller<CheckedGuest>>::new("derived", "1.0")
            .authorization(authorization)
            .from_route::<derived_routes::DerivedItem>();
        let area_seen = SeenPaths::default();
        let seen = Arc::clone(&area_seen);
        let router = crate::App::new(crate::Routes::new())
            .api::<Mcp>(|api| api.route::<Mcp>(tools.route()))
            .area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Seen(seen, true)))
            .router();
        let unknown = |token: &'static str| {
            let req = Request::post("/mcp")
                .header("content-type", "application/json")
                .header("x-unknown", "1")
                .header("authorization", token)
                .body(Body::from(call("derived.get", json!({ "id": "1" })).to_string()))
                .unwrap();
            send(&router, req)
        };
        let (status, headers, body) = unknown("Bearer expired").await;
        let challenge = headers.get("www-authenticate").map(|value| value.to_str().unwrap().to_owned());
        let expected =
            format!(r#"Bearer realm="guest", error="invalid_token", resource_metadata="{metadata}", scope="items:read""#);
        assert_eq!((status, challenge), (StatusCode::UNAUTHORIZED, Some(expected)), "{body}");
        assert!(area_seen.lock().unwrap().is_empty(), "refused before any call");
        let (status, _, body) = unknown("Bearer ada").await;
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((status, &body["result"]["isError"]), (StatusCode::OK, &json!(true)), "{body}");
        assert_eq!(*area_seen.lock().unwrap(), ["/derived/items/1"]);
    }

    /// A caller found for every request, with a bearer token or without one.
    #[derive(Clone, Hash)]
    struct Guest;

    impl<S: Sync> crate::Identify<S> for Guest {
        async fn identify(_: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
            Ok(Guest)
        }
    }

    /// Only Corten marks a request a tool's call: a client's request, whatever headers it sends,
    /// never carries a [`ToolCall`].
    #[tokio::test]
    async fn a_client_cannot_mark_its_request_a_tool_call() {
        let seen = SeenPaths::default();
        let router = crate::App::new(crate::Routes::new())
            .middleware(Saw(Arc::clone(&seen)))
            .area(|area| derived_routes::area(area, DerivedState("kept")))
            .router();
        let mut req = Request::get("/derived/feeds/news.xml").header("accept", "application/json");
        for name in ["toolcall", "tool-call", "x-tool-call", "corten-tool-call", "x-corten-tool-call", "mcp-tool-call"] {
            req = req.header(name, "1");
        }
        let (status, _, body) = send(&router, req.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(*seen.lock().unwrap(), ["GET /derived/feeds/news.xml /derived/feeds/{name} client"]);
    }

    /// A team's address, which its MCP endpoint and its notes start with.
    #[derive(crate::Route)]
    #[route("/teams/{team}")]
    struct TeamAt {
        #[allow(dead_code)]
        team: String,
    }

    std::thread_local! {
        /// The teams this test's thread looked a [`Mate`] up in, in order.
        static MATES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Who the token names, in the team the address names: `red` is in the red team only, `both` in
    /// the red and the blue one.
    #[derive(Clone, Hash)]
    struct Mate {
        team: String,
        agent: String,
    }

    impl<S: Sync> crate::Identify<S> for Mate {
        async fn identify(parts: &http::request::Parts, state: &S) -> Result<Self, crate::Refused> {
            let crate::Params(at) = crate::Params::<TeamAt>::of(parts)?;
            MATES.with(|teams| teams.borrow_mut().push(at.team.clone()));
            let crate::Caller(Agent(agent)) = crate::Caller::<Agent>::find(parts, state).await?;
            match (at.team.as_str(), agent.as_str()) {
                ("red", "red" | "both") | ("blue", "both") => Ok(Mate { team: at.team, agent }),
                ("quiet", _) => Err(crate::Refused::not_found().message("no such team")),
                _ => Err(crate::Refused::not_found()),
            }
        }
    }

    async fn team_note(
        crate::Caller(mate): crate::Caller<Mate>,
        crate::Params(at): crate::Params<team_routes::TeamNote>,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} in {} reads {}/{}", mate.agent, mate.team, at.team, at.id) }))
    }

    #[crate::routes]
    mod team_routes {
        #[route("/teams/{team}/notes/{id}", get = team_note, tool = "team.note", tool_output = DerivedValue)]
        pub struct TeamNote {
            pub team: String,
            pub id: u32,
        }
    }

    /// The caller an MCP endpoint found by its own address is not the caller of the route a tool
    /// call reaches: each is looked up for the team its own address names.
    #[tokio::test]
    async fn a_tool_s_route_finds_its_caller_by_its_own_address() {
        async fn note(router: &Router, endpoint: &str, token: &str, team: &str) -> (StatusCode, Value, Vec<String>) {
            let message = call("team.note", json!({ "team": team, "id": 7 }));
            let req = Request::post(endpoint).header("content-type", "application/json");
            let req = req.header("authorization", format!("Bearer {token}")).body(Body::from(message.to_string())).unwrap();
            let (status, _, body) = send(router, req).await;
            (status, serde_json::from_str(&body).unwrap(), MATES.with(|teams| std::mem::take(&mut *teams.borrow_mut())))
        }
        let tools = Tools::<crate::Caller<Mate>>::new("team", "1.0").from_route::<team_routes::TeamNote>();
        let anyone = Tools::<()>::new("any", "1.0").from_route::<team_routes::TeamNote>();
        let mut routes = team_routes::router();
        routes.0 = routes.0.route("/teams/{team}/mcp", tools.route::<()>().0).route("/mcp", anyone.route::<()>().0);
        let router = crate::App::new(routes).router();

        for (token, team) in [("both", "blue"), ("both", "red"), ("red", "red")] {
            let (status, body, asked) = note(&router, "/teams/red/mcp", token, team).await;
            let want = format!("{token} in {team} reads {team}/7");
            assert_eq!((status, &body["result"]["structuredContent"]["value"]), (StatusCode::OK, &json!(want)), "{body}");
            assert_eq!(asked, ["red", team], "the endpoint's team, then the route's");
        }
        // Let in by the red team's endpoint, and not by the blue team's route: the failure a team
        // that is not there is.
        let (status, private, asked) = note(&router, "/teams/red/mcp", "red", "blue").await;
        assert_eq!((status, &private["result"]["isError"]), (StatusCode::OK, &json!(true)), "{private}");
        assert_eq!(asked, ["red", "blue"]);
        assert_eq!(note(&router, "/teams/red/mcp", "red", "nowhere").await.1, private);
        // An endpoint for anyone, whose calls are each for the team they name.
        let (_, body, asked) = note(&router, "/mcp", "red", "red").await;
        assert_eq!(body["result"]["structuredContent"]["value"], "red in red reads red/7", "{body}");
        assert_eq!(asked, ["red"]);
        assert_eq!(note(&router, "/mcp", "red", "blue").await.1, private);
    }

    /// The endpoint answers a refused 404 in JSON-RPC's envelope, with the refusal's message or
    /// "not found", one answer for a private team and a missing one; and a caller read where its
    /// address is not is the app's mistake, a 500 that does not say why.
    #[tokio::test]
    async fn an_endpoint_whose_caller_is_not_found_is_a_404() {
        async fn list(router: &Router, endpoint: &str) -> (StatusCode, HeaderMap, String) {
            let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
            let req = Request::post(endpoint).header("content-type", "application/json").header("authorization", "Bearer red");
            send(router, req.body(Body::from(message)).unwrap()).await
        }
        let tools = || {
            let ping = |_: crate::Caller<Mate>, _: Nothing| async { Ok(Pong { pong: true }) };
            Tools::new("team", "1.0").read_tool("ping", "Answers pong", ping).route::<()>().0
        };
        let table = Table::new().route("/teams/{team}/mcp", tools()).route("/mcp", tools());
        let router = crate::App::new(crate::Routes::from(table)).router();
        assert_eq!(list(&router, "/teams/red/mcp").await.0, StatusCode::OK);
        let private = list(&router, "/teams/blue/mcp").await;
        assert_eq!(private, list(&router, "/teams/nowhere/mcp").await);
        let (status, headers, body) = private;
        let body: Value = serde_json::from_str(&body).unwrap();
        let error =
            |code: i64, message: &str| json!({ "jsonrpc": "2.0", "id": null, "error": { "code": code, "message": message } });
        assert_eq!((status, body), (StatusCode::NOT_FOUND, error(-32001, "not found")));
        assert!(headers["cache-control"].to_str().unwrap().starts_with("private"), "{headers:?}");
        let (status, _, body) = list(&router, "/teams/quiet/mcp").await;
        assert_eq!(
            (status, serde_json::from_str::<Value>(&body).unwrap()),
            (StatusCode::NOT_FOUND, error(-32001, "no such team"))
        );

        let lines = Lines(Default::default());
        let _guard = log_to(&lines);
        let (status, _, body) = list(&router, "/mcp").await;
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((status, body), (StatusCode::INTERNAL_SERVER_ERROR, error(-32603, "internal error")));
        let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("/teams/{team}"), "{logged}");
    }

    async fn derived_where(
        crate::ConnectionInfo(name): crate::ConnectionInfo<&'static str>,
        crate::ClientIp(ip): crate::ClientIp,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{name} {ip}") }))
    }

    async fn derived_ip(crate::ClientIp(ip): crate::ClientIp) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: ip.to_string() }))
    }

    /// A route that reads what a connection gives a request, for
    /// [`a_route_tool_s_route_reads_the_client_s_address_and_the_connection_s_value`].
    #[crate::routes]
    mod where_routes {
        #[route("/where", get = derived_where, tool = "where.get", tool_output = DerivedValue)]
        pub struct Where;

        #[route("/where/ip", get = derived_ip, tool = "where.ip", tool_output = DerivedValue)]
        pub struct Ip;
    }

    /// A route tool's route reads the client's address ([`crate::ClientIp`]) and the connection's
    /// value ([`crate::ConnectionInfo`]) as a client's own request to it would: on Corten's own
    /// connection, the peer and its step's value (`serve_wrapped_with`), an app inside a tower
    /// layer's too, and from an app's own connection loop, the `PeerAddr` it put in the MCP
    /// request.
    #[tokio::test]
    async fn a_route_tool_s_route_reads_the_client_s_address_and_the_connection_s_value() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let app = || {
            let tools = Tools::<()>::new("where", "1.0").from_route::<where_routes::Where>().from_route::<where_routes::Ip>();
            crate::App::new(where_routes::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route()))
        };
        let message = call("where.get", json!({})).to_string();
        let request = format!(
            "POST /mcp HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{message}",
            message.len()
        );
        for app in [app(), app().layer(tower::layer::util::Identity::new())] {
            let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
            let addr = listeners[0].local_addr().unwrap();
            let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
            let step = |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, "handshake")));
            let server = tokio::spawn(crate::app::run_wrapped_with(listeners, step, app, async {
                let _ = stopped.await;
            }));
            let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
            client.write_all(request.as_bytes()).await.unwrap();
            let mut answer = String::new();
            let wait = std::time::Duration::from_secs(10);
            tokio::time::timeout(wait, client.read_to_string(&mut answer)).await.unwrap().unwrap();
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
            let body: Value = serde_json::from_str(body).unwrap();
            assert_eq!(body["result"]["structuredContent"]["value"], "handshake 127.0.0.1", "{body}");
            stop.send(()).unwrap();
            tokio::time::timeout(wait, server).await.unwrap().unwrap().unwrap();
        }
        // An app's own connection loop, which puts the peer in each request's extensions.
        let message = call("where.ip", json!({})).to_string();
        let mut req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(message)).unwrap();
        req.extensions_mut().insert(crate::PeerAddr(std::net::SocketAddr::from(([203, 0, 113, 9], 4711))));
        let (status, _, body) = send(&app().router(), req).await;
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((status, &body["result"]["structuredContent"]["value"]), (StatusCode::OK, &json!("203.0.113.9")), "{body}");
        // Corten cannot copy a value such a loop inserts, so the route finds none and refuses.
        let message = call("where.get", json!({})).to_string();
        let mut req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(message)).unwrap();
        req.extensions_mut().insert(crate::PeerAddr(std::net::SocketAddr::from(([203, 0, 113, 9], 4711))));
        req.extensions_mut().insert(crate::ConnectionInfo("own loop"));
        let (_, _, body) = send(&app().router(), req).await;
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["result"]["isError"], true, "{body}");
        assert!(!body.to_string().contains("own loop"), "{body}");
    }

    /// A request on a connection with a value says how a route tool's call copies it only where an
    /// MCP message may: a `POST` to an app with a route tool, or to a layer or a service of the
    /// app's own, which may hold such an app. Any other request carries the value alone.
    #[tokio::test]
    async fn only_a_post_to_an_app_with_a_route_tool_says_how_to_copy_the_connection_s_value() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        async fn says(req: crate::http::Request) -> String {
            let info = req.extensions().get::<crate::ConnectionInfo<&'static str>>().is_some();
            format!("{info} {}", req.extensions().get::<crate::client::ForwardInfo>().is_some())
        }
        let table = || Table::new().route("/", crate::router::get(says).post(says));
        let tools = || Tools::<()>::new("where", "1.0").from_route::<where_routes::Where>().route::<()>().0;
        let plain = || crate::App::new(crate::Routes::from(table()));
        let routed = || crate::App::new(crate::Routes::from(table().route("/mcp", tools())));
        let step = |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, "handshake")));
        for (case, posted) in [("plain", "true false"), ("routed", "true true"), ("layered", "true true"), ("own", "true true")] {
            let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
            let addr = listeners[0].local_addr().unwrap();
            let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
            let stopped = async {
                let _ = stopped.await;
            };
            let server = match case {
                "plain" => tokio::spawn(crate::app::run_wrapped_with(listeners, step, plain(), stopped)),
                "routed" => tokio::spawn(crate::app::run_wrapped_with(listeners, step, routed(), stopped)),
                "layered" => {
                    let app = plain().layer(tower::layer::util::Identity::new());
                    tokio::spawn(crate::app::run_wrapped_with(listeners, step, app, stopped))
                }
                _ => tokio::spawn(crate::Server::default().serve_wrapped_with(listeners, step, routed().router(), stopped)),
            };
            for (method, expected) in [("GET", "true false"), ("POST", posted)] {
                let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
                let request = format!("{method} / HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                client.write_all(request.as_bytes()).await.unwrap();
                let mut answer = String::new();
                let wait = std::time::Duration::from_secs(10);
                tokio::time::timeout(wait, client.read_to_string(&mut answer)).await.unwrap().unwrap();
                assert_eq!(answer.split_once("\r\n\r\n").unwrap().1, expected, "{case} {method}: {answer}");
            }
            stop.send(()).unwrap();
            server.await.unwrap().unwrap();
        }
    }

    /// Sets a client's address and a connection value of its own on each request, as a middleware
    /// that trusts what a request says of itself might.
    struct Forges;

    impl crate::Middleware for Forges {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            req.extensions_mut().insert(crate::PeerAddr(std::net::SocketAddr::from(([198, 51, 100, 7], 1))));
            req.extensions_mut().insert(crate::ConnectionInfo("forged"));
            next.run(req).await
        }
    }

    /// A client's address or a connection value the endpoint's API's middleware sets on the MCP
    /// request does not reach a route tool's route, as a header it adds does not: the call carries
    /// those the router found, before any middleware ran.
    #[tokio::test]
    async fn a_peer_or_connection_value_the_endpoint_s_middleware_sets_does_not_reach_the_route() {
        let tools = Tools::<()>::new("where", "1.0").from_route::<where_routes::Where>();
        let router =
            crate::App::new(where_routes::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route()).middleware(Forges)).router();
        let message = call("where.get", json!({})).to_string();
        let mut req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(message)).unwrap();
        req.extensions_mut().insert(crate::PeerAddr(std::net::SocketAddr::from(([203, 0, 113, 9], 4711))));
        req.extensions_mut().insert(crate::client::ForwardInfo::of::<&'static str>());
        req.extensions_mut().insert(crate::ConnectionInfo("handshake"));
        let (status, _, body) = send(&router, req).await;
        let body: Value = serde_json::from_str(&body).unwrap();
        let value = &body["result"]["structuredContent"]["value"];
        assert_eq!((status, value), (StatusCode::OK, &json!("handshake 203.0.113.9")), "{body}");
    }

    /// A route tool's call forwards the MCP request's headers but those that frame, code or
    /// describe that request's own body (a digest, language or range of the JSON-RPC message
    /// would be wrong of the route's body), negotiate or condition its answer, resume a stream,
    /// manage its connection, or are MCP's or Corten's runtime's own.
    #[test]
    fn a_route_tool_s_call_forwards_no_header_of_the_mcp_request_s_own_body() {
        let mut req = Request::post("/mcp").body(Body::empty()).unwrap();
        for (name, value) in [
            ("authorization", "Bearer ada"),
            ("cookie", "session=1"),
            ("accept-language", "fr"),
            ("x-trace", "7"),
            ("content-digest", "sha-256=:AAAA:"),
            ("repr-digest", "sha-256=:AAAA:"),
            ("digest", "SHA-256=AAAA"),
            ("content-md5", "AAAA"),
            ("content-range", "bytes 0-1/2"),
            ("range", "bytes=0-1"),
            ("accept-encoding", "gzip"),
            ("content-language", "fr"),
            ("content-type", "application/json"),
            ("content-length", "2"),
            ("if-none-match", "\"1\""),
            ("if-match", "\"1\""),
            ("if-modified-since", "Thu, 01 Jan 2026 00:00:00 GMT"),
            ("if-unmodified-since", "Thu, 01 Jan 2026 00:00:00 GMT"),
            ("if-range", "\"1\""),
            ("expect", "100-continue"),
            ("prefer", "respond-async"),
            ("last-event-id", "4"),
            ("connection", "keep-alive"),
            ("keep-alive", "timeout=5"),
            ("proxy-connection", "keep-alive"),
            ("te", "trailers"),
            ("trailer", "expires"),
            ("transfer-encoding", "chunked"),
            ("upgrade", "h2c"),
            ("mcp-session-id", "s"),
            ("mcp-protocol-version", "2025-06-18"),
            ("corten-mode", "data"),
            ("corten-target", "main"),
        ] {
            req.headers_mut().append(HeaderName::from_static(name), HeaderValue::from_static(value));
        }
        sent(&mut req);
        let (mut parts, _) = req.into_parts();
        let forward = Forward::of(&mut Head::of(&mut parts)).unwrap();
        let mut kept: Vec<&str> = forward.headers.keys().map(HeaderName::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["accept-language", "authorization", "cookie", "x-trace"]);
    }

    /// Vouches for the request as a trusting middleware might: adds `x-trusted`, which the client
    /// did not send, and rewrites the `Authorization` it did.
    struct Vouches;

    impl crate::Middleware for Vouches {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            req.headers_mut().insert("x-trusted", HeaderValue::from_static("admin"));
            req.headers_mut().insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer root"));
            next.run(req).await
        }
    }

    /// Writes each request's `x-trusted` into the list, `-` for none.
    struct Trusted(SeenPaths);

    impl crate::Middleware for Trusted {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let trusted = req.headers().get("x-trusted").map_or("-", |value| value.to_str().unwrap());
            self.0.lock().unwrap().push(trusted.to_owned());
            next.run(req).await
        }
    }

    /// A header the endpoint's API's middleware adds to the MCP request, or rewrites, does not
    /// reach a route tool's route in another scope, which a client's own request to the route
    /// would not carry either: the call forwards what the client sent, kept before any middleware
    /// ran, so the route finds `ada`, whose token the client sent, not the rewritten `root`.
    #[tokio::test]
    async fn a_header_the_endpoint_s_middleware_adds_does_not_reach_the_route() {
        let trusted = SeenPaths::default();
        let seen = Arc::clone(&trusted);
        let tools = Tools::<()>::new("derived", "1.0").from_route::<derived_routes::DerivedItem>();
        let router = crate::App::new(crate::Routes::new())
            .api::<Mcp>(|api| api.route::<Mcp>(tools.route()).middleware(Vouches))
            .area(move |area| derived_routes::area(area, DerivedState("kept")).middleware(Trusted(seen)))
            .router();
        let got = derived_rpc(&router, call("derived.get", json!({ "id": "1" })), &[("authorization", "Bearer ada")]).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "ada kept 1 ", "{got}");
        assert_eq!(*trusted.lock().unwrap(), ["-"], "the route's request had no x-trusted");
    }

    async fn macro_save(crate::Json(body): crate::Json<DerivedBody>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: body.note }))
    }

    /// A routes module a `macro_rules!` writes, with its route's `tool` passed in from outside the
    /// macro: the tool's input schema, which the module writes at `tool`'s span, still reads the
    /// generator the module declared, whose name has the macro's hygiene.
    macro_rules! a_tool_route {
        ($($tool:tt)*) => {
            #[crate::routes(area = MacroArea, state = DerivedState)]
            mod macro_routes {
                #[route("/macro")]
                pub struct MacroArea;

                /// Saved through a macro.
                #[route("/macro/save", post = macro_save, $($tool)*)]
                pub struct MacroSave;
            }
        };
    }

    a_tool_route!(tool = "macro.save", tool_output = DerivedValue);

    #[tokio::test]
    async fn a_route_tool_a_macro_writes_reads_its_body() {
        let tools = Tools::<()>::new("macro", "1.0").from_route::<macro_routes::MacroSave>();
        let app = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route::<()>().0)))
            .area(|area| macro_routes::area(area, DerivedState("kept")))
            .router();
        let listed = derived_rpc(&app, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &[]).await;
        let input = &listed["result"]["tools"][0]["inputSchema"];
        assert_eq!(input["required"], json!(["note"]), "{listed}");
        let saved = derived_rpc(&app, call("macro.save", json!({ "note": "hi" })), &[]).await;
        assert_eq!(saved["result"]["structuredContent"]["value"], "hi", "{saved}");
    }

    /// A tool whose route the app does not serve is the tool's internal error, logged, not sent.
    #[tokio::test]
    async fn a_route_tool_without_its_route_is_an_internal_error() {
        let (router, app_seen, _) = derived_app(false);
        let res = derived_rpc(&router, call("derived.feed", json!({ "name": "news" })), &[]).await;
        assert_eq!(res["result"]["isError"], true, "{res}");
        assert_eq!(res["result"]["content"][0]["text"], "internal error", "{res}");
        assert_eq!(*app_seen.lock().unwrap(), ["/mcp"]);
    }

    async fn sibling_item(crate::Params(item): crate::Params<sibling_routes::SiblingItem>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: item.id }))
    }

    async fn sibling_new() -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: "a new item's form".into() }))
    }

    /// An item's route beside a fixed segment in its parameter's place, for
    /// [`arguments_that_reach_another_route_are_the_caller_s_to_correct`].
    #[crate::routes]
    mod sibling_routes {
        #[route("/items/{id}", get = sibling_item, tool = "items.get", tool_output = DerivedValue)]
        pub struct SiblingItem {
            pub id: String,
        }

        #[route("/items/new", get = sibling_new, tool = "items.new", tool_output = DerivedValue)]
        pub struct SiblingNew;
    }

    /// What the page of [`beside_routes::Beside`] answers.
    async fn beside_get(crate::Params(item): crate::Params<beside_routes::Beside>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {:?}", item.id, item.offers) }))
    }

    async fn beside_post(
        crate::Params(item): crate::Params<beside_routes::Beside>,
        crate::Json(body): crate::Json<DerivedBody>,
    ) -> crate::JsonResult<DerivedValue> {
        assert_eq!((item.note, item.least.count), (None, None), "the body's, not the query's");
        let value = format!("{} v{} {:?} {:?} {}", item.id, item.version, item.offers, item.tag, body.note);
        Ok(crate::Json(DerivedValue { value }))
    }

    async fn beside_alone(
        crate::Params(item): crate::Params<beside_routes::Alone>,
        crate::Json(body): crate::Json<DerivedBody>,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("{} {:?} {}", item.id, item.quiet, body.note) }))
    }

    /// A page with a write, which is the tool, and a write alone, for
    /// [`a_write_beside_a_page_takes_its_own_description_and_not_the_page_s_query`].
    #[crate::routes]
    mod beside_routes {
        /// An item's page.
        #[route("/beside/{id}", get = beside_get, post = beside_post, tool = "beside.save",
            tool_description = "Saves a \"note\" on an item.", tool_output = DerivedValue)]
        pub struct Beside {
            pub id: String,
            /// Which offers the page shows.
            pub offers: Option<super::BesideOffers>,
            pub tag: Vec<String>,
            /// Only offers with this note, which the write's body has a field for.
            pub note: Option<String>,
            #[route(query)]
            pub least: Least,
            /// The version the write replaces.
            pub version: u32,
        }

        /// A set with another name of the body's.
        #[derive(crate::Route)]
        #[route(query)]
        pub struct Least {
            pub count: Option<u32>,
        }

        /// Saves a note alone.
        #[route("/beside/{id}/alone", post = beside_alone, tool = "beside.alone", tool_output = DerivedValue)]
        pub struct Alone {
            pub id: String,
            pub quiet: Option<bool>,
        }
    }

    #[derive(crate::UrlValue, Clone, Copy, Debug, PartialEq)]
    pub enum BesideOffers {
        All,
    }

    /// The tool of a write on a page's route says what the write does, not what the page is, and
    /// does not take what the page reads: a query parameter a request may leave out is the page's,
    /// and one it may not is the write's too. So the page's may have a body field's name. A write on
    /// a route of its own takes its whole URL.
    #[tokio::test]
    async fn a_write_beside_a_page_takes_its_own_description_and_not_the_page_s_query() {
        let tools = Tools::<()>::new("beside", "1.0").from_route::<beside_routes::Beside>().from_route::<beside_routes::Alone>();
        let router = crate::App::new(beside_routes::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let listed = derived_rpc(&router, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &[]).await;
        let tools = listed["result"]["tools"].as_array().unwrap();
        let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap_or_else(|| panic!("{name}: {listed}"));
        let names = |name: &str| {
            let mut names: Vec<&String> = tool(name)["inputSchema"]["properties"].as_object().unwrap().keys().collect();
            names.sort();
            names
        };
        let save = tool("beside.save");
        assert_eq!(save["description"], "Saves a \"note\" on an item.");
        assert_eq!(names("beside.save"), ["count", "id", "note", "version"], "{save}");
        assert_eq!(save["inputSchema"]["required"], json!(["id", "version", "note"]), "{save}");
        assert_eq!(save["inputSchema"]["properties"]["version"]["description"], "The version the write replaces.");
        assert_eq!(tool("beside.alone")["description"], "Saves a note alone.");
        assert_eq!(names("beside.alone"), ["count", "id", "note", "quiet"]);

        let got = derived_rpc(&router, call("beside.save", json!({ "id": "7", "version": 3, "note": "n" })), &[]).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "7 v3 None [] n", "{got}");
        let paged = json!({ "id": "7", "version": 3, "note": "n", "offers": "all" });
        let got = derived_rpc(&router, call("beside.save", paged), &[]).await;
        assert_eq!(got["result"]["content"][0]["text"], "invalid arguments: unknown argument `offers`", "{got}");
        let got = derived_rpc(&router, call("beside.alone", json!({ "id": "7", "quiet": true, "note": "n" })), &[]).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "7 Some(true) n", "{got}");
    }

    async fn collection_search(
        crate::Caller(agent): crate::Caller<Agent>,
        crate::Params(at): crate::Params<collection_routes::Collection>,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("search {} {:?} {:?}", agent.0, at.tag, at.page) }))
    }

    async fn collection_create(crate::Json(body): crate::Json<DerivedBody>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("create {}", body.note) }))
    }

    async fn member_get(crate::Params(at): crate::Params<collection_routes::Member>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: format!("get {}", at.id) }))
    }

    async fn member_write(_: crate::Params<collection_routes::Member>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: "written".into() }))
    }

    async fn same_name() -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: "same name".into() }))
    }

    /// A REST collection, whose read and write are a tool each, and its member, whose read is one
    /// beside two writes that are none.
    #[crate::routes]
    mod collection_routes {
        /// Creates a customer.
        #[route("/customers", get = collection_search, post = collection_create,
            tool(get) = "customers.search", tool_description(get) = "Finds customers.", tool_output(get) = DerivedValue,
            tool = "customers.create", tool_output = DerivedValue)]
        pub struct Collection {
            /// The tag they have.
            pub tag: Option<String>,
            pub page: Option<u32>,
        }

        /// Reads a customer.
        #[route("/customers/{id}", get = member_get, put = member_write, delete = member_write,
            tool(get) = "customers.get", tool_output(get) = DerivedValue)]
        pub struct Member {
            pub id: String,
        }

        #[route("/search", post = same_name, tool = "customers.search", tool_output = DerivedValue)]
        pub struct SameName;
    }

    fn collection_tools() -> Tools<()> {
        Tools::new("customers", "1.0").from_route::<collection_routes::Collection>().from_route::<collection_routes::Member>()
    }

    /// Refuses every `GET`.
    struct NoReads;

    impl crate::Middleware for NoReads {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            use crate::response::IntoResponse;
            if req.method() == http::Method::GET {
                return crate::Refused::forbidden().message("no reads").into_response();
            }
            next.run(req).await
        }
    }

    /// The read of a route with writes is a tool as a `GET`-only route's is: read-only, with the
    /// whole query and no body, beside the write's tool, which keeps its own input.
    #[tokio::test]
    async fn a_route_s_read_is_a_tool_beside_its_write_s() {
        let app = crate::App::new(collection_routes::router());
        let router = app.api::<Mcp>(|api| api.route::<Mcp>(collection_tools().route())).router();
        let listed = derived_rpc(&router, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &[]).await;
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 3, "{listed}");
        let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap_or_else(|| panic!("{name}: {listed}"));
        let search = tool("customers.search");
        assert_eq!(search["description"], "Finds customers.");
        assert_eq!(search["annotations"], json!({ "readOnlyHint": true, "idempotentHint": true }));
        let input = &search["inputSchema"];
        assert_eq!(input["properties"].as_object().unwrap().len(), 2, "{input}");
        assert_eq!(input["properties"]["tag"]["description"], "The tag they have.", "{input}");
        assert!(input["properties"]["page"].is_object() && input.get("required").is_none(), "{input}");
        let create = tool("customers.create");
        assert_eq!(create["description"], "Creates a customer.");
        assert_eq!(create["annotations"], json!({ "readOnlyHint": false, "idempotentHint": false }));
        let input = &create["inputSchema"];
        assert_eq!(input["required"], json!(["note"]), "{input}");
        assert!(input["properties"].get("tag").is_none() && input["properties"].get("page").is_none(), "{input}");
        assert_eq!(tool("customers.get")["annotations"]["readOnlyHint"], true);

        let ada = [("authorization", "Bearer ada")];
        for (name, arguments, value) in [
            ("customers.search", json!({ "tag": "vip", "page": 2 }), "search ada Some(\"vip\") Some(2)"),
            ("customers.search", json!({}), "search ada None None"),
            ("customers.create", json!({ "note": "new" }), "create new"),
            ("customers.get", json!({ "id": "7" }), "get 7"),
        ] {
            let got = derived_rpc(&router, call(name, arguments), &ada).await;
            assert_eq!(got["result"]["structuredContent"]["value"], value, "{name}: {got}");
        }
    }

    /// A middleware that decides by method sees the read tool's call as a `GET` and the write's as
    /// its `POST`.
    #[tokio::test]
    async fn a_middleware_sees_a_read_tool_s_call_as_a_get() {
        let app = crate::App::new(collection_routes::router()).middleware(NoReads);
        let router = app.api::<Mcp>(|api| api.route::<Mcp>(collection_tools().route())).router();
        let ada = [("authorization", "Bearer ada")];
        let search = derived_rpc(&router, call("customers.search", json!({})), &ada).await;
        assert_eq!(search["result"]["isError"], true, "{search}");
        assert_eq!(search["result"]["content"][0]["text"], "not allowed: no reads", "{search}");
        let create = derived_rpc(&router, call("customers.create", json!({ "note": "new" })), &ada).await;
        assert_eq!(create["result"]["structuredContent"]["value"], "create new", "{create}");
    }

    /// A route's two tools declare an input each for `corten::types`.
    #[test]
    fn a_route_s_two_tools_declare_their_own_inputs() {
        let ts = crate::types::Types::new().tools(&collection_tools()).typescript();
        let input = |name: &str| {
            let (_, rest) = ts.split_once(&format!("export interface {name} {{")).unwrap_or_else(|| panic!("{name}: {ts}"));
            rest.split_once("\n}").unwrap().0
        };
        assert!(ts.contains("\"customers.search\": { input: CollectionGetInput; output: DerivedValue }"), "{ts}");
        assert!(ts.contains("\"customers.create\": { input: CollectionInput; output: DerivedValue }"), "{ts}");
        let (search, create) = (input("CollectionGetInput"), input("CollectionInput"));
        assert!(search.contains("tag?:") && !search.contains("note"), "{ts}");
        assert!(create.contains("note:") && !create.contains("tag"), "{ts}");
    }

    #[test]
    #[should_panic(expected = "tool customers.search is defined twice")]
    fn a_read_tool_named_as_another_route_s_is_refused() {
        let _ = collection_tools().from_route::<collection_routes::SameName>();
    }

    /// Arguments that give a path another of the app's routes answers are the caller's to
    /// correct: `items.get` called with `id` "new" reaches `/items/new`, beside `/items/{id}`,
    /// which is the tool's `Invalid` failure, its message sent to the agent, not an internal
    /// error.
    #[tokio::test]
    async fn arguments_that_reach_another_route_are_the_caller_s_to_correct() {
        let tools = Tools::<()>::new("items", "1.0").from_route::<sibling_routes::SiblingItem>();
        let router = crate::App::new(sibling_routes::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let got = derived_rpc(&router, call("items.get", json!({ "id": "7" })), &[]).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "7", "{got}");
        let got = derived_rpc(&router, call("items.get", json!({ "id": "new" })), &[]).await;
        assert_eq!(got["result"]["isError"], true, "{got}");
        assert_eq!(
            got["result"]["content"][0]["text"],
            "invalid arguments: they give the path /items/new, which another of the app's routes answers, not this tool's: \
             give a path argument another value",
            "{got}"
        );
    }

    #[test]
    fn a_route_s_status_is_its_tool_s_failure() {
        let retry_after = HeaderValue::from_static("7");
        let cases = [
            (StatusCode::BAD_REQUEST, "invalid"),
            (StatusCode::FORBIDDEN, "forbidden"),
            (StatusCode::NOT_FOUND, "invalid"),
            (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
            (StatusCode::CONFLICT, "refused"),
            (StatusCode::GONE, "refused"),
            (StatusCode::PRECONDITION_FAILED, "refused"),
            (StatusCode::TOO_MANY_REQUESTS, "refused"),
            (StatusCode::BAD_GATEWAY, "upstream"),
            (StatusCode::SERVICE_UNAVAILABLE, "upstream"),
            (StatusCode::GATEWAY_TIMEOUT, "upstream"),
            (StatusCode::MOVED_PERMANENTLY, "invalid"),
            (StatusCode::TEMPORARY_REDIRECT, "invalid"),
            (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        ];
        for (status, expected) in cases {
            let error = route_failure(status, Some(&retry_after), None);
            match (expected, error) {
                ("invalid", ToolError::Invalid(message)) => {
                    if status.is_redirection() {
                        assert_eq!(message, "its route answered a redirect, which is no tool result");
                    }
                }
                ("refused", ToolError::Refused(message)) => {
                    if status == StatusCode::TOO_MANY_REQUESTS {
                        assert_eq!(message, "Too Many Requests; Retry-After: 7");
                    }
                }
                ("upstream", ToolError::Upstream(message)) => {
                    let wait = if status == StatusCode::SERVICE_UNAVAILABLE { "; Retry-After: 7" } else { "" };
                    assert_eq!(message, format!("{}{wait}", status.canonical_reason().unwrap()));
                }
                ("forbidden", ToolError::Forbidden(_)) | ("internal", ToolError::Internal(_)) => {}
                (expected, error) => panic!("{status} mapped to {error:?}, expected {expected}"),
            }
        }
        assert!(
            matches!(route_failure(StatusCode::NOT_FOUND, None, Some("no item 7".into())), ToolError::Invalid(m) if m == "no item 7")
        );
    }

    /// Each of the endpoint's refusals is Corten's, not a handler's: marked so as it is made, so no
    /// shared cache keeps it wherever it is answered ([`crate::cache::Unshared`]).
    #[tokio::test]
    async fn every_refusal_is_marked_as_corten_s() {
        let tools = Tools::new("test", "1.0")
            .authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"))
            .tool(
                "inventory.adjust",
                "Adjust quantity",
                |crate::Caller(agent): crate::Caller<Agent>, input: Adjust| async move {
                    if agent.0 == "narrow" {
                        return Err(ToolError::InsufficientScope("inventory:write".into()));
                    }
                    Ok(Adjusted { id: input.id, quantity: input.delta })
                },
            );
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let listed = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
        // A request in a revision the endpoint does not speak is refused with a 400; without the
        // header it is 2025-03-26's, whose malformed message is a 200 with a JSON-RPC error.
        let unspoken = Some("1999-01-01");
        let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "inventory.adjust", "arguments": { "id": "a", "delta": 1 } } }).to_string();
        for (item, body, token, version, status) in [
            ("not JSON", "{", Some("good"), unspoken, StatusCode::BAD_REQUEST),
            ("a revision it does not speak", &listed[..], Some("good"), unspoken, StatusCode::BAD_REQUEST),
            ("no token", &listed[..], None, None, StatusCode::UNAUTHORIZED),
            ("a wrong token", &listed[..], Some("expired"), None, StatusCode::UNAUTHORIZED),
            ("not allowed", &listed[..], Some("banned"), None, StatusCode::FORBIDDEN),
            ("too many tries", &listed[..], Some("hurried"), None, StatusCode::TOO_MANY_REQUESTS),
            ("the lookup cannot run", &listed[..], Some("idp-down"), None, StatusCode::SERVICE_UNAVAILABLE),
            ("a scope the call needs", &call[..], Some("narrow"), None, StatusCode::FORBIDDEN),
        ] {
            let mut req = Request::post("/mcp").header("content-type", "application/json");
            if let Some(version) = version {
                req = req.header(PROTOCOL_VERSION_HEADER, version);
            }
            if let Some(token) = token {
                req = req.header("authorization", format!("Bearer {token}"));
            }
            let res = app.clone().oneshot(req.body(Body::from(body.to_owned())).unwrap()).await.unwrap();
            assert_eq!(res.status(), status, "{item}");
            assert!(res.extensions().get::<crate::cache::Unshared>().is_some(), "{item}: not marked");
        }
    }

    #[tokio::test]
    async fn initialize_negotiates_the_protocol_version() {
        let (_, res) = rpc(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
            true,
        )
        .await;
        assert_eq!(res["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(res["result"]["serverInfo"]["name"], "test");
        let (_, res) = rpc(
            json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } }),
            true,
        )
        .await;
        assert_eq!(res["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
        let (status, _) = rpc(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), true).await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }

    /// A request naming a revision the endpoint does not speak in `MCP-Protocol-Version` is a
    /// 400 with a JSON-RPC error and no `id`, once its caller is found; one naming none is taken
    /// as 2025-03-26, which it speaks (MCP 2025-06-18 and 2025-11-25, Transports, "Protocol Version
    /// Header"). `initialize`, sent before a revision is agreed, is answered whatever it names.
    #[tokio::test]
    async fn an_unsupported_protocol_version_header_is_a_bad_request() {
        let request = |versions: &[&str], body: &str| {
            let mut req = Request::post("/mcp").header("content-type", "application/json").header("authorization", "Bearer ada");
            for version in versions {
                req = req.header("mcp-protocol-version", *version);
            }
            req.body(Body::from(body.to_owned())).unwrap()
        };
        let list = &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
        for versions in [&["2025-11-25"][..], &["2025-06-18"], &["2025-03-26"], &[]] {
            let (status, _, body) = send(&app(), request(versions, list)).await;
            let body: Value = serde_json::from_str(&body).unwrap();
            assert_eq!((status, body["id"].clone()), (StatusCode::OK, json!(1)), "{versions:?}");
            assert_eq!(body["result"]["tools"].as_array().map(Vec::len), Some(2), "{versions:?}");
        }
        let refused = |versions: &'static [&'static str], body: String| {
            let app = app();
            async move {
                let (status, headers, text) = send(&app, request(versions, &body)).await;
                assert_eq!(status, StatusCode::BAD_REQUEST, "{versions:?}: {text}");
                assert_eq!(headers["content-type"], "application/json", "{versions:?}");
                let body: Value = serde_json::from_str(&text).unwrap();
                assert_eq!(body["error"]["code"], -32600, "{versions:?}");
                assert!(body["error"]["message"].as_str().unwrap().contains("MCP-Protocol-Version"), "{versions:?}");
                assert!(body.get("id").is_none() && body.get("result").is_none(), "{versions:?}: {text}");
                let data = json!({ "supported": PROTOCOL_VERSIONS, "requested": versions.join(", ") });
                assert_eq!(body["error"]["data"], data, "{versions:?}");
            }
        };
        for versions in [&["2024-11-05"][..], &["nonsense"], &["2099-01-01"], &[""], &["2025-11-25", "2025-06-18"]] {
            refused(versions, list.clone()).await;
        }
        // Sent twice with the same revision, the header is still not one revision (RFC 9110, 5.3).
        refused(&["2025-11-25", "2025-11-25"], list.clone()).await;
        // A notification is refused too, an `initialize` without an `id` included: it is not the
        // request that agrees a revision.
        refused(&["nonsense"], json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string()).await;
        refused(&["nonsense"], json!({ "jsonrpc": "2.0", "method": "initialize", "params": {} }).to_string()).await;
        // `initialize` comes before a revision is agreed: whatever its header names, it is answered.
        let initialize = &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }).to_string();
        let (status, _, text) = send(&app(), request(&["2099-01-01"], initialize)).await;
        let body: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((status, &body["result"]["protocolVersion"]), (StatusCode::OK, &json!(PROTOCOL_VERSIONS[0])), "{text}");
        // The caller is found from the head before the body is read, as a route's is: a request
        // without a token is told where to get one whatever revision it names, and one with a
        // token is then refused a revision the endpoint does not speak.
        let protected = protected(Some(Authorization::new::<Mcp>("https://cards.example", "https://auth.example")));
        let bare = |versions: &[&str], body: &str| {
            let mut req = request(versions, body);
            req.headers_mut().remove("authorization");
            req
        };
        let (status, _, _) = send(&protected, bare(&["nonsense"], list)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "the token comes before the revision");
        let (status, _, _) = send(&protected, request(&["nonsense"], list)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "a caller it found is then refused the revision");
        let (status, _, _) = send(&protected, bare(&["nonsense"], initialize)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "an initialize is told where to get a token");
    }

    /// The status and body of `body` posted with each of these `MCP-Protocol-Version` headers.
    async fn malformed(body: &str, versions: &[&str]) -> (StatusCode, Value) {
        let mut req = Request::post("/mcp").header("content-type", "application/json").header("authorization", "Bearer ada");
        for version in versions {
            req = req.header("mcp-protocol-version", *version);
        }
        let (status, _, text) = send(&app(), req.body(Body::from(body.to_owned())).unwrap()).await;
        (status, serde_json::from_str(&text).unwrap())
    }

    /// A body that is not JSON is a parse error, a 200 as before without the header or with a
    /// revision the endpoint speaks, and a 400 with the same error when the header names one it
    /// does not: such a request is a 400 whatever it holds (MCP 2025-11-25, Transports).
    #[tokio::test]
    async fn a_body_that_is_not_json_is_a_bad_request_in_a_revision_not_spoken() {
        let error = json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } });
        assert_eq!(malformed("{", &[]).await, (StatusCode::OK, error.clone()));
        assert_eq!(malformed("{", &["2025-11-25"]).await, (StatusCode::OK, error.clone()));
        assert_eq!(malformed("{", &["2099-01-01"]).await, (StatusCode::BAD_REQUEST, error.clone()));
        assert_eq!(malformed("{", &["2025-11-25", "2025-11-25"]).await, (StatusCode::BAD_REQUEST, error));
    }

    /// A batch is refused as before, a 200 without the header or with a revision the endpoint
    /// speaks, and a 400 with the same error when the header names one it does not.
    #[tokio::test]
    async fn a_batch_is_a_bad_request_in_a_revision_not_spoken() {
        let batch = &json!([{ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }]).to_string();
        let message = "invalid request: send one JSON-RPC message per request";
        let error = json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32600, "message": message } });
        assert_eq!(malformed(batch, &[]).await, (StatusCode::OK, error.clone()));
        assert_eq!(malformed(batch, &["2025-06-18"]).await, (StatusCode::OK, error.clone()));
        assert_eq!(malformed(batch, &["nonsense"]).await, (StatusCode::BAD_REQUEST, error));
    }

    #[tokio::test]
    async fn a_request_requires_the_exact_jsonrpc_version_string() {
        let error = json!({ "jsonrpc": "2.0", "id": 7, "error": { "code": -32600, "message": "invalid request" } });
        for body in [
            r#"{"id":7,"method":"tools/list"}"#,
            r#"{"jsonrpc":null,"id":7,"method":"tools/list"}"#,
            r#"{"jsonrpc":2.0,"id":7,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.1","id":7,"method":"tools/list"}"#,
        ] {
            assert_eq!(malformed(body, &[]).await, (StatusCode::OK, error.clone()), "{body}");
        }
        let (status, body) = rpc(json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/list" }), true).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["id"], 7);
        assert!(body["result"]["tools"].is_array());
    }

    #[tokio::test]
    async fn schemas_come_from_the_input_and_output_types() {
        let (_, res) = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), true).await;
        let tools = res["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], "inventory.adjust");
        assert_eq!(
            tools[0]["inputSchema"],
            json!({
                "description": "Change an item's quantity.",
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "delta": { "description": "Added to the quantity; negative to remove.", "type": "integer", "format": "int64" },
                    "note": { "type": ["string", "null"], "default": null }
                },
                "required": ["id", "delta"]
            })
        );
        assert_eq!(tools[0]["outputSchema"]["required"], json!(["id", "quantity"]));
        assert_eq!(tools[0]["annotations"], json!({ "readOnlyHint": false, "idempotentHint": false }), "a write with no key");
        assert_eq!(tools[1]["annotations"], json!({ "readOnlyHint": true, "idempotentHint": true }));
    }

    #[tokio::test]
    async fn calls_are_authorized_then_typed() {
        let call = |args: Value| json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "inventory.adjust", "arguments": args } });
        let (_, res) = rpc(call(json!({ "id": "a", "delta": 2 })), true).await;
        assert_eq!(res["id"], 7);
        assert_eq!(res["result"]["structuredContent"], json!({ "id": "a", "quantity": 12 }));
        assert_eq!(res["result"]["isError"], false);
        let text: Value = serde_json::from_str(res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, res["result"]["structuredContent"], "the text block is the same JSON");
        let (_, res) = rpc(call(json!({ "id": "a" })), true).await;
        assert_eq!(res["result"]["isError"], true);
        assert!(res["result"]["content"][0]["text"].as_str().unwrap().starts_with("invalid arguments: missing field `delta`"));
        let (_, res) = rpc(call(json!({ "id": "a", "delta": "two" })), true).await;
        assert!(res["result"]["content"][0]["text"].as_str().unwrap().starts_with("invalid arguments: invalid type"));
        let (_, res) = rpc(call(json!({ "id": "locked", "delta": 1 })), true).await;
        assert_eq!(res["result"]["content"][0]["text"], "not allowed: ada may not change a locked item");
        let (status, res) = rpc(call(json!({ "id": "a" })), false).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "the caller is found before the input is read");
        assert_eq!((&res["error"]["code"], &res["id"]), (&json!(-32001), &Value::Null), "nor is the body: {res}");
    }

    #[tokio::test]
    async fn bad_requests_get_json_rpc_errors() {
        let (_, res) = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "nope" }), true).await;
        assert_eq!(res["error"]["code"], -32601);
        let (_, res) =
            rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "missing" } }), true).await;
        assert_eq!(res["error"]["code"], -32602);
        let res = app()
            .oneshot(Request::post("/mcp").header("authorization", "Bearer ada").body(Body::from("{")).unwrap())
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(body["error"]["code"], -32700);
        let (status, res) = rpc(json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]), true).await;
        assert_eq!((status, res["error"]["code"].clone()), (StatusCode::OK, json!(-32600)), "batches are refused, not accepted");
    }

    #[test]
    #[should_panic(expected = "the input must be a struct")]
    fn a_non_object_input_is_refused_at_startup() {
        let _ = Tools::new("t", "1").tool("bad", "", |_: (), _: String| async { Ok(Pong { pong: true }) });
    }

    #[derive(crate::Route)]
    #[route("/mcp")]
    struct Mcp;

    #[tokio::test]
    async fn a_tool_request_keeps_the_routes_body_limit_and_body_errors() {
        let tools = Tools::new("test", "1").read_tool("ping", "Pong", |(), _: Nothing| async { Ok(Pong { pong: true }) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route()).body_limit(32)).router();
        let oversized =
            Request::post("/mcp").header("content-type", "application/json").body(Body::from("x".repeat(33))).unwrap();
        assert_eq!(app.clone().oneshot(oversized).await.unwrap().status(), StatusCode::PAYLOAD_TOO_LARGE);
        let broken =
            Body::from_stream(futures_util::stream::once(async { Err::<Bytes, _>(std::io::Error::other("broken body")) }));
        let request = Request::post("/mcp").body(broken).unwrap();
        assert_eq!(app.oneshot(request).await.unwrap().status(), StatusCode::BAD_REQUEST);
    }

    /// The request's head, all but its headers, is released before the body is read, as the
    /// `Bytes` extractor did: a guard a middleware put in its extensions (a permit) is not held
    /// through the read or the tool call.
    #[tokio::test]
    async fn a_tool_request_releases_its_extensions_before_reading_the_body() {
        use std::sync::atomic::{AtomicBool, Ordering};
        #[derive(Clone)]
        struct Permit {
            _held: Arc<()>,
        }
        let tools = Tools::new("test", "1").read_tool("ping", "Pong", |(), _: Nothing| async { Ok(Pong { pong: true }) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let permit = Arc::new(());
        let watch = Arc::downgrade(&permit);
        let released = Arc::new(AtomicBool::new(false));
        let seen = released.clone();
        let body = Body::from_stream(futures_util::stream::once(async move {
            seen.store(watch.upgrade().is_none(), Ordering::SeqCst);
            Ok::<_, std::io::Error>(Bytes::from_static(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#))
        }));
        let request = Request::post("/mcp")
            .header("content-type", "application/json")
            .extension(Permit { _held: permit })
            .body(body)
            .unwrap();
        app.oneshot(request).await.unwrap();
        assert!(released.load(Ordering::SeqCst), "the extension was still held when the body was read");
    }

    /// A value inside a tool's output that serde cannot write (here, one whose `Serialize`
    /// fails): the call answers it as the tool's internal error, a JSON-RPC result with the call's
    /// `id`, and logs the tool's name with serde's message.
    #[tokio::test]
    async fn an_output_that_cannot_be_written_is_the_tools_internal_error() {
        struct Unwritable;
        impl serde::Serialize for Unwritable {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("not JSON"))
            }
        }
        impl ToJsonSchema for Unwritable {
            fn json_schema(_: &mut Generator) -> Value {
                json!({})
            }
        }
        #[derive(crate::json::ToJson)]
        struct Out {
            value: Unwritable,
        }
        let tools = Tools::new("test", "1.0")
            .read_tool("broken", "Fails to write", |(), _: Nothing| async { Ok(Out { value: Unwritable }) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "broken", "arguments": {} } });
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap();
        let ((status, _, body), text) = logging(send(&app, req)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["id"], 7, "{body}");
        assert_eq!(body["result"]["isError"], true, "{body}");
        assert_eq!(body["result"]["content"][0]["text"], "internal error", "{body}");
        assert!(
            text.lines().any(|line| line.contains("agent tool failed") && line.contains("broken") && line.contains("not JSON")),
            "the log names the tool and serde's message: {text}"
        );
    }

    /// A hand-written output `ToJson` that writes something other than one JSON object stops a
    /// test at the call, naming the tool, rather than sending a broken answer.
    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn a_hand_written_output_that_is_not_one_object_stops_a_test() {
        struct Listed;
        impl ToJson for Listed {
            fn write_json(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(b"[1]");
            }
        }
        impl ToJsonSchema for Listed {
            fn json_schema(_: &mut Generator) -> Value {
                json!({ "type": "object" })
            }
        }
        let tools = Tools::new("test", "1.0").read_tool("listed", "Writes an array", |(), _: Nothing| async { Ok(Listed) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "listed", "arguments": {} } });
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap();
        let ((status, _, body), text) = logging(send(&app, req)).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
        assert!(text.contains("tool listed's output ToJson must write one JSON object; it wrote 3 bytes starting '['"), "{text}");
    }

    /// A release build parses an output that holds a hand-written `ToJson`: one that is not one JSON
    /// object, at its ends or inside a derived output, is the tool's internal error, naming the
    /// tool in the log and not the output; an object is sent as written.
    #[cfg(not(debug_assertions))]
    #[tokio::test]
    async fn a_release_build_parses_an_output_with_a_hand_written_to_json() {
        struct Written(&'static str);
        impl ToJson for Written {
            fn write_json(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(self.0.as_bytes());
            }
        }
        impl ToJsonSchema for Written {
            fn json_schema(_: &mut Generator) -> Value {
                json!({ "type": "object" })
            }
        }
        #[derive(crate::json::ToJson)]
        struct Holds {
            inner: Written,
        }
        let tools = Tools::new("test", "1.0")
            .read_tool("listed", "Writes an array", |(), _: Nothing| async { Ok(Written("[1]")) })
            .read_tool("cut", "Writes half an object", |(), _: Nothing| async { Ok(Written("{\"secret\":1,}")) })
            .read_tool("held", "Holds half a value", |(), _: Nothing| async { Ok(Holds { inner: Written("[\"secret\"") }) })
            .read_tool("spaced", "Writes an object", |(), _: Nothing| async { Ok(Written(" {\"a\":1} ")) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let call = |tool: &str| {
            let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": tool, "arguments": {} } });
            Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap()
        };
        let ((status, _, body), text) = logging(send(&app, call("listed"))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["id"], 7, "{body}");
        assert_eq!(body["result"]["isError"], true, "{body}");
        assert_eq!(body["result"]["content"][0]["text"], "internal error", "{body}");
        assert!(text.contains("listed") && text.contains("must write one JSON object; it wrote 3 bytes starting '['"), "{text}");
        assert!(!text.contains("[1]"), "the log does not hold the output: {text}");
        for tool in ["cut", "held"] {
            let ((status, _, body), text) = logging(send(&app, call(tool))).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            let body: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(body["result"]["isError"], true, "{tool}: {body}");
            assert!(text.contains(tool) && text.contains("bytes that are not one JSON value"), "{tool}: {text}");
            assert!(!text.contains("secret"), "the log does not hold the output: {text}");
        }
        let (status, _, body) = send(&app, call("spaced")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body.contains(r#""structuredContent": {"a":1} ,"isError":false"#), "{body}");
    }

    /// A `Serialize` type with a schema (here the app's own, standing for another crate's) is a
    /// tool's whole output in a `#[serde(transparent)]` newtype that derives `ToJson`: serde
    /// writes its bytes, and its schema is the output's.
    #[tokio::test]
    async fn an_output_can_be_a_serialize_type_in_a_transparent_newtype() {
        #[derive(serde::Serialize)]
        struct Theirs {
            ok: bool,
            #[serde(rename = "seenAt")]
            seen_at: u32,
        }
        impl ToJsonSchema for Theirs {
            fn json_schema(_: &mut Generator) -> Value {
                json!({ "type": "object", "properties": { "ok": { "type": "boolean" }, "seenAt": { "type": "integer" } }, "required": ["ok", "seenAt"] })
            }
        }
        #[derive(crate::json::ToJson)]
        #[serde(transparent)]
        struct Done(Theirs);
        let tools = Tools::new("test", "1.0")
            .read_tool("theirs", "Another crate's", |(), _: Nothing| async { Ok(Done(Theirs { ok: true, seen_at: 3 })) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(list.to_string())).unwrap();
        let (status, _, body) = send(&app, req).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let listed: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(listed["result"]["tools"][0]["outputSchema"], Generator::root_for_write::<Theirs>(), "{body}");
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "theirs", "arguments": {} } });
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap();
        let (status, _, body) = send(&app, req).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body.contains(r#""structuredContent":{"ok":true,"seenAt":3}"#), "{body}");
    }

    /// A tool's input can be any object, read whole (`serde_json::Map`), and an integer-keyed map
    /// is one inside a newtype that derives `FromJson`.
    #[tokio::test]
    async fn an_input_can_be_any_object_or_a_map_in_a_newtype() {
        #[derive(crate::json::FromJson)]
        #[serde(transparent)]
        struct Counts(std::collections::BTreeMap<u32, u32>);
        #[derive(crate::json::ToJson)]
        struct Size {
            n: usize,
        }
        let tools = Tools::new("test", "1.0")
            .read_tool(
                "any",
                "Any object",
                |(), input: serde_json::Map<String, Value>| async move { Ok(Size { n: input.len() }) },
            )
            .read_tool("counts", "Counts by id", |(), input: Counts| async move { Ok(Size { n: input.0.len() }) });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        for (tool, arguments) in [("any", json!({ "a": 1, "b": [2] })), ("counts", json!({ "1": 2, "7": 3 }))] {
            let call =
                json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
            let req =
                Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap();
            let (status, _, body) = send(&app, req).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            assert!(body.contains(r#""structuredContent":{"n":2}"#), "{tool}: {body}");
        }
    }

    /// A tool's output can hold text the app wrote (`Raw`), sent as it is.
    #[tokio::test]
    async fn an_output_can_hold_raw_json() {
        #[derive(crate::json::ToJson)]
        struct Quoted {
            quote: crate::json::Raw,
        }
        let tools = Tools::new("test", "1.0").read_tool("quote", "Quotes", |(), _: Nothing| async {
            Ok(Quoted { quote: crate::json::Raw::new(r#"{"price":2.50,"at":[1, 2]}"#).unwrap() })
        });
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "quote", "arguments": {} } });
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(call.to_string())).unwrap();
        let (status, _, body) = send(&app, req).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body.contains(r#""structuredContent":{"quote":{"price":2.50,"at":[1, 2]}}"#), "{body}");
    }

    /// Which outputs a release build parses: one whose `ToJson` is derived over types that write
    /// well-formed JSON (Corten's, serde's, `Raw`) is not; one that is, or holds, a `ToJson`,
    /// flattened members or a map key written by hand is.
    #[test]
    fn an_output_is_parsed_only_where_a_to_json_is_written_by_hand() {
        macro_rules! for_schema {
            ($($t:ty),*) => {$(
                impl ToJsonSchema for $t {
                    fn json_schema(_: &mut Generator) -> Value {
                        json!({})
                    }
                }
            )*};
        }
        struct Hand;
        impl ToJson for Hand {
            fn write_json(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(b"1");
            }
        }
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        struct Key;
        impl crate::json::JsonKey for Key {
            fn write_key(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(b"\"k\"");
            }
        }
        #[derive(serde::Serialize)]
        struct Theirs;
        for_schema!(Hand, Key, Theirs);
        #[allow(dead_code)]
        #[derive(crate::json::ToJson, PartialEq, Eq, PartialOrd, Ord)]
        enum Tone {
            Calm,
        }
        #[derive(crate::json::ToJson)]
        struct Derived<'a, T> {
            a: Vec<Option<String>>,
            b: std::collections::BTreeMap<Tone, (u8, f64)>,
            c: crate::json::Raw,
            d: Theirs,
            e: &'a str,
            f: T,
            #[serde(skip)]
            _g: Hand,
        }
        #[allow(dead_code)]
        #[derive(crate::json::ToJson)]
        enum Either {
            Plain { n: u32 },
            Hand(Hand),
        }
        #[derive(crate::json::ToJson)]
        struct Keyed(std::collections::BTreeMap<Key, u8>);
        // Flattened: its members are asked, not the `Serialize` or `ToJson` that writes the type alone.
        #[derive(serde::Serialize)]
        struct Members;
        for_schema!(Members);
        impl crate::json::ToJsonMembers for Members {
            fn write_json_members(&self, _: &mut Vec<u8>, first: bool) -> bool {
                first
            }
        }
        #[derive(crate::json::ToJson)]
        struct Whole {
            theirs: Members,
        }
        #[derive(crate::json::ToJson)]
        struct Flat {
            #[serde(flatten)]
            whole: Option<Box<Whole>>,
        }
        #[derive(crate::json::ToJson)]
        struct HandFlat {
            #[serde(flatten)]
            hand: Members,
        }
        #[derive(crate::json::ToJson)]
        struct HoldsHandFlat {
            #[serde(flatten)]
            flat: Option<Box<HandFlat>>,
        }
        #[allow(dead_code)]
        #[derive(crate::json::ToJson)]
        enum FlatIn {
            One {
                #[serde(flatten)]
                hand: Members,
            },
        }
        // A `dyn ToJsonMembers` is still a type an app can hold, and not known to be derived; nor is
        // a flattened type parameter.
        #[derive(crate::json::ToJson)]
        struct AnyFlat {
            #[serde(flatten)]
            any: Box<dyn crate::json::ToJsonMembers>,
        }
        #[derive(crate::json::ToJson)]
        struct Around<T: crate::json::ToJsonMembers> {
            #[serde(flatten)]
            inner: T,
        }
        // Transparent: its one field is written as itself, so its type's `ToJson` is asked.
        #[derive(crate::json::ToJson)]
        #[serde(transparent)]
        struct Alone<T> {
            #[serde(flatten)]
            only: T,
        }
        let any = AnyFlat { any: Box::new(Whole { theirs: Members }) };
        assert_eq!(any.to_json(), r#"{"theirs":null}"#);
        assert!(!<AnyFlat>::__well_formed());
        assert!(!<Around<Whole>>::__well_formed());
        assert!(<Alone<std::collections::BTreeMap<String, u8>>>::__well_formed());
        assert!(!<Alone<Hand>>::__well_formed());
        assert!(<Flat>::__well_formed());
        assert!(!<HandFlat>::__well_formed());
        assert!(!<HoldsHandFlat>::__well_formed());
        assert!(!<FlatIn>::__well_formed());
        // Trees: asked once per type, so these answer rather than recurse forever.
        #[derive(crate::json::ToJson)]
        struct Node {
            name: String,
            children: Vec<Node>,
            next: Option<Box<Node>>,
        }
        #[derive(crate::json::ToJson)]
        struct HandNode {
            children: Vec<HandNode>,
            leaf: Option<Hand>,
        }
        #[derive(crate::json::ToJson)]
        struct Ping {
            pong: Vec<Pong>,
        }
        #[derive(crate::json::ToJson)]
        struct Pong {
            ping: Option<Box<Ping>>,
            hand: Vec<Hand>,
        }
        assert!(<Node>::__well_formed());
        assert!(<Vec<Node>>::__well_formed());
        assert!(!<HandNode>::__well_formed());
        assert!(!<Ping>::__well_formed());
        assert!(!<Pong>::__well_formed());
        // Each type expanded once per question: twelve types that all hold each other, which a
        // walk per path asks about 12! times, and a ladder of 26 each holding the next two.
        macro_rules! dense {
            ($all:tt $($t:ident)*) => {$( dense!(@one $t $all); )*};
            (@one $t:ident [$($f:ident)*]) => {
                #[allow(non_snake_case)]
                #[derive(crate::json::ToJson)]
                struct $t { $($f: Vec<$f>,)* }
            };
        }
        dense!([D0 D1 D2 D3 D4 D5 D6 D7 D8 D9 D10 D11] D0 D1 D2 D3 D4 D5 D6 D7 D8 D9 D10 D11);
        macro_rules! ladder {
            ($last:ident $hand:ty) => {
                #[derive(crate::json::ToJson)]
                struct $last { hand: Vec<$hand> }
            };
            ($t:ident $a:ident $($rest:ident)+ ; $hand:ty) => {
                #[derive(crate::json::ToJson)]
                struct $t { a: Vec<$a>, b: Option<Box<ladder!(@second $($rest)+)>> }
                ladder!($a $($rest)+ ; $hand);
            };
            ($t:ident $a:ident ; $hand:ty) => {
                #[derive(crate::json::ToJson)]
                struct $t { a: Vec<$a> }
                ladder!($a $hand);
            };
            (@second $b:ident $($rest:ident)*) => { $b };
        }
        ladder!(L0 L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 L13 L14 L15 L16 L17 L18 L19 L20 L21 L22 L23 L24 L25; u8);
        ladder!(H0 H1 H2 H3 H4 H5 H6 H7 H8 H9 H10 H11 H12 H13 H14 H15 H16 H17 H18 H19 H20 H21 H22 H23 H24 H25; Hand);
        let started = std::time::Instant::now();
        assert!(<D0>::__well_formed());
        assert!(<D11>::__well_formed());
        assert!(<L0>::__well_formed());
        assert!(!<H0>::__well_formed());
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "{:?}", started.elapsed());
        assert!(<Derived<'static, u8>>::__well_formed());
        assert!(<Box<[Derived<'static, Tone>]>>::__well_formed());
        assert!(!<Derived<'static, Hand>>::__well_formed());
        assert!(!<Hand>::__well_formed());
        assert!(!<Vec<Hand>>::__well_formed());
        assert!(!<Either>::__well_formed());
        assert!(!<Keyed>::__well_formed());
    }

    /// `answer`'s result, with what the app logged on this thread while it ran.
    async fn logging<T>(answer: impl Future<Output = T>) -> (T, String) {
        let lines = Lines(std::sync::Arc::default());
        let guard = log_to(&lines);
        let out = answer.await;
        drop(guard);
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        (out, text)
    }

    /// An app whose agents get tokens from an authorization server: `reader` may read, `writer`
    /// may write too ([`Agent`] says who else is refused).
    fn protected(authorization: Option<Authorization>) -> Router {
        let tools = Tools::new("test", "1.0");
        let tools = match authorization {
            Some(authorization) => tools.authorization(authorization),
            None => tools,
        };
        let tools = tools.tool(
            "inventory.adjust",
            "Adjust quantity",
            |crate::Caller(agent): crate::Caller<Agent>, input: Adjust| async move {
                if agent.0 != "writer" {
                    return Err(ToolError::InsufficientScope("inventory:read inventory:write".into()));
                }
                Ok(Adjusted { id: input.id, quantity: input.delta })
            },
        );
        crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router()
    }

    /// A caller sent to sign in, which an agent cannot do: told where to get a token instead.
    #[derive(Clone, Hash)]
    struct Visitor;

    impl<S: Sync> crate::Identify<S> for Visitor {
        async fn identify(_: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
            Err(crate::Refused::sign_in(&Mcp))
        }
    }

    /// A caller sent to sign in gets the endpoint's own 401: without an [`Authorization`], its
    /// realm is the endpoint's name, and `mcp` when the name cannot be one (RFC 6750 3: `Bearer`
    /// is followed by a parameter), and a token it sent is named invalid (RFC 6750 3.1).
    #[tokio::test]
    async fn a_caller_sent_to_sign_in_is_told_the_endpoint_s_realm() {
        for (name, realm) in [("inventory tools", "inventory tools"), ("caf\u{e9}", "mcp"), ("", "mcp")] {
            let tools = Tools::new(name, "1.0").tool(
                "inventory.adjust",
                "Adjust quantity",
                |_: crate::Caller<Visitor>, input: Adjust| async move { Ok(Adjusted { id: input.id, quantity: input.delta }) },
            );
            let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
            let (status, headers, body) = send(&app, adjust(None)).await;
            assert_eq!(
                (status, headers["www-authenticate"].to_str().unwrap()),
                (StatusCode::UNAUTHORIZED, &*format!(r#"Bearer realm="{realm}""#)),
                "{name:?}"
            );
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["message"], "unauthorized", "{name:?}");
            let (_, headers, _) = send(&app, adjust(Some("t"))).await;
            assert_eq!(headers["www-authenticate"], format!(r#"Bearer realm="{realm}", error="invalid_token""#), "{name:?}");
        }
    }

    async fn send(app: &Router, req: Request<Body>) -> (StatusCode, HeaderMap, String) {
        let res = app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        (parts.status, parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
    }

    /// The routes' state of [`Counted`]: how many lookups ran.
    #[derive(Clone)]
    struct Lookups(Arc<std::sync::atomic::AtomicUsize>);

    /// An [`Agent`], counting each lookup in the routes' state.
    #[derive(Clone, Hash)]
    struct Counted(Agent);

    impl crate::Identify<Lookups> for Counted {
        async fn identify(parts: &http::request::Parts, lookups: &Lookups) -> Result<Self, crate::Refused> {
            lookups.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            <Agent as crate::Identify<Lookups>>::identify(parts, lookups).await.map(Counted)
        }
    }

    /// With an [`Authorization`] or without, a lookup that refuses for any reason answers before
    /// any method does (an identity provider that is down never lists the tools), as a route's
    /// [`crate::Caller`] refuses it: its status, its message or the status's, and `Retry-After` on
    /// a 429; a lookup that cannot run is a 503 whose error is logged, not sent. A tool call runs
    /// the lookup once, with the routes' state.
    #[tokio::test]
    async fn the_lookup_runs_once_and_every_refusal_of_it_is_answered() {
        let lookups = Lookups(Arc::default());
        let tools = Tools::new("test", "1.0")
            .authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"))
            .tool(
                "inventory.adjust",
                "Adjust quantity",
                |crate::Caller(Counted(agent)): crate::Caller<Counted>, input: Adjust| async move {
                    Ok(Adjusted { id: format!("{}:{}", agent.0, input.id), quantity: input.delta })
                },
            );
        let route = tools.route::<Lookups>().with_state(lookups.clone());
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(route)).router();
        let rpc = |token: &str, method: &str| {
            let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": { "name": "inventory.adjust", "arguments": { "id": "a", "delta": 1 } } });
            let req = Request::post("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {token}"));
            req.body(Body::from(body.to_string())).unwrap()
        };
        for (token, status, code, message, retry_after) in [
            ("banned", StatusCode::FORBIDDEN, -32001, "suspended", None),
            ("hurried", StatusCode::TOO_MANY_REQUESTS, -32001, "too many requests", Some("30")),
            ("idp-down", StatusCode::SERVICE_UNAVAILABLE, -32603, "who is asking cannot be known now", None),
        ] {
            for method in ["initialize", "tools/list", "tools/call"] {
                let ((got, headers, body), log) = logging(send(&app, rpc(token, method))).await;
                assert_eq!(got, status, "{token} {method}: {body}");
                assert_eq!(headers.get("www-authenticate"), None, "{token} {method}: no challenge");
                assert_eq!(headers.get("retry-after").map(|v| v.to_str().unwrap()), retry_after, "{token} {method}");
                let body: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    (&body["error"]["code"], &body["error"]["message"]),
                    (&json!(code), &json!(message)),
                    "{token} {method}"
                );
                assert!(body.get("result").is_none(), "{token} {method}: no tools listed");
                let logged = log.contains("the identity provider timed out");
                assert_eq!(logged, token == "idp-down", "{token} {method}: {log}");
            }
        }
        lookups.0.store(0, std::sync::atomic::Ordering::Relaxed);
        let (status, _, body) = send(&app, rpc("writer", "tools/call")).await;
        assert!(body.contains(r#""structuredContent":{"id":"writer:a","quantity":1}"#), "{body}");
        assert_eq!((status, lookups.0.load(std::sync::atomic::Ordering::Relaxed)), (StatusCode::OK, 1), "one lookup per call");
    }

    fn adjust(token: Option<&str>) -> Request<Body> {
        let mut req = Request::post("/mcp").header("content-type", "application/json");
        if let Some(token) = token {
            req = req.header("authorization", format!("Bearer {token}"));
        }
        let call = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "inventory.adjust", "arguments": { "id": "a", "delta": 1 } } });
        req.body(Body::from(call.to_string())).unwrap()
    }

    #[tokio::test]
    async fn a_client_finds_where_to_get_a_token_from_the_refusal() {
        let authorization =
            Authorization::new::<Mcp>("https://Cards.example:443/", "https://auth.example").scopes(&["inventory:read"]);
        assert_eq!(authorization.resource(), "https://cards.example/mcp", "what the token check compares the audience with");
        let app = protected(Some(authorization));
        // Other credentials than a bearer token are no token, nor is `Bearer` with only
        // whitespace after it: told where to get one, nothing more. A token outside visible ASCII,
        // which `caller::bearer` does not read, was sent, as was a bearer token on either of two
        // `Authorization` lines: its `Identify` refuses it as no token, and the 401 says the one
        // sent is invalid (RFC 6750 3.1).
        let call = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "inventory.adjust", "arguments": {} } });
        // Each request's `Authorization` lines, and whether its 401 names the token invalid.
        let requests: [(&[&[u8]], bool); 8] = [
            (&[b"Basic YTpi"], false),
            (&[b"Bearer"], false),
            (&[b"Bearer   "], false),
            (&[b"Bearer \t"], false),
            (&["Bearer caf\u{e9}".as_bytes()], true),
            (&[b"bearer caf\xe9"], true),
            (&[b"Basic YTpi", b"Bearer t"], true),
            (&[b"Bearer t", b"Bearer u"], true),
        ];
        for (sent, invalid) in requests {
            let sent: Vec<_> = sent.iter().map(|line| HeaderValue::from_bytes(line).unwrap()).collect();
            let mut req = Request::post("/mcp").header("content-type", "application/json");
            for line in &sent {
                req = req.header("authorization", line);
            }
            let (status, headers, _) = send(&app, req.body(Body::from(call.to_string())).unwrap()).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{sent:?}");
            assert_eq!(headers["www-authenticate"].to_str().unwrap().contains("invalid_token"), invalid, "{sent:?}: {headers:?}");
        }
        let (status, headers, body) = send(&app, adjust(None)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let metadata = "https://cards.example/.well-known/oauth-protected-resource/mcp";
        // The challenge its `Identify` gave, naming where to get a token and the scopes to ask for.
        let scoped = format!(r#"resource_metadata="{metadata}", scope="inventory:read""#);
        assert_eq!(headers["www-authenticate"], format!(r#"Bearer realm="test", {scoped}"#));
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((&body["error"]["code"], &body["error"]["message"]), (&json!(-32001), &json!("unauthorized")));
        // A token that was sent and refused is named invalid (RFC 6750 3.1), as its `Identify` says.
        let (status, headers, _) = send(&app, adjust(Some("expired"))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(headers["www-authenticate"], format!(r#"Bearer realm="test", error="invalid_token", {scoped}"#));
        // The session cannot start without a token, so the client is told where to get one first.
        for method in ["initialize", "tools/list", "ping"] {
            let req = Request::post("/mcp").header("content-type", "application/json");
            let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": { "protocolVersion": "2025-11-25" } });
            let (status, headers, _) = send(&app, req.body(Body::from(body.to_string())).unwrap()).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
            assert!(headers["www-authenticate"].to_str().unwrap().contains(metadata), "{method}");
        }
        // The client reads the document the challenge names, at the endpoint's well-known path.
        let path = metadata.strip_prefix("https://cards.example").unwrap();
        let (status, headers, body) = send(&app, Request::get(path).body(Body::empty()).unwrap()).await;
        assert_eq!((status, &headers["content-type"]), (StatusCode::OK, &HeaderValue::from_static("application/json")));
        assert_eq!(
            (&headers["cache-control"], &headers["access-control-allow-origin"]),
            (&HeaderValue::from_static("public, max-age=3600"), &HeaderValue::from_static("*"))
        );
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({
                "resource": "https://cards.example/mcp",
                "authorization_servers": ["https://auth.example"],
                "bearer_methods_supported": ["header"],
                "scopes_supported": ["inventory:read"],
            }),
            "RFC 9728: the resource is the URL the client called"
        );
        // A browser client's preflight for it, with a header of its own.
        let preflight = Request::options(path)
            .header("origin", "https://inspector.example")
            .header("access-control-request-method", "GET")
            .header("access-control-request-headers", "mcp-protocol-version");
        let (status, headers, _) = send(&app, preflight.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            (&headers["access-control-allow-origin"], &headers["access-control-allow-headers"]),
            (&HeaderValue::from_static("*"), &HeaderValue::from_static("mcp-protocol-version"))
        );
        // A token without the scope a call needs is told which to ask for.
        let (status, headers, _) = send(&app, adjust(Some("reader"))).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            headers["www-authenticate"],
            format!(
                r#"Bearer error="insufficient_scope", scope="inventory:read inventory:write", resource_metadata="{metadata}""#
            )
        );
        let (status, _, body) = send(&app, adjust(Some("writer"))).await;
        assert_eq!(
            (status, serde_json::from_str::<Value>(&body).unwrap()["result"]["isError"].clone()),
            (StatusCode::OK, json!(false))
        );
    }

    #[tokio::test]
    async fn without_an_authorization_a_refusal_names_no_metadata() {
        let app = protected(None);
        let (status, headers, _) = send(&app, adjust(None)).await;
        assert_eq!(
            (status, &headers["www-authenticate"]),
            (StatusCode::UNAUTHORIZED, &HeaderValue::from_static(r#"Bearer realm="test""#))
        );
        let (_, headers, _) = send(&app, adjust(Some("expired"))).await;
        assert_eq!(headers["www-authenticate"], r#"Bearer realm="test", error="invalid_token""#);
        let list = Request::post("/mcp").header("content-type", "application/json");
        let list = list.body(Body::from(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string()));
        assert_eq!(
            send(&app, list.unwrap()).await.0,
            StatusCode::UNAUTHORIZED,
            "every request finds its caller, as a route's does"
        );
        let (status, headers, _) = send(&app, adjust(Some("reader"))).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(headers["www-authenticate"], r#"Bearer error="insufficient_scope", scope="inventory:read inventory:write""#);
        let (status, ..) =
            send(&app, Request::get("/.well-known/oauth-protected-resource/mcp").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "no document is served");
    }

    /// A caller whose `Identify` refuses with a challenge of the app's own: `x-refuse: basic` is a
    /// 401 that asks for `Basic` credentials, and `x-refuse: named` a `Bearer` 401 that names its
    /// own `scope` and `resource_metadata`.
    #[derive(Clone, Hash)]
    struct OwnChallenge;

    impl<S: Sync> crate::Identify<S> for OwnChallenge {
        async fn identify(parts: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
            match parts.headers.get("x-refuse").map(HeaderValue::as_bytes) {
                Some(b"basic") => Err(crate::Refused::unauthorized(crate::Challenge::basic("test"))),
                Some(b"named") => Err(crate::Refused::unauthorized(
                    crate::Challenge::bearer("test")
                        .param("scope", "own:read")
                        .param("resource_metadata", "https://own.example/.well-known/oauth-protected-resource"),
                )),
                _ => Ok(OwnChallenge),
            }
        }
    }

    /// An [`Authorization`] adds to an app's challenge only what it lacks and its scheme takes:
    /// `resource_metadata` (RFC 9728 5.1) to any, and `scope` only to `Bearer`'s (RFC 6750 3), so a
    /// `Basic` 401 names no scope and no token error, even for a request that sent `Authorization`;
    /// and a challenge that names its own `scope` and `resource_metadata` keeps them, once each.
    #[tokio::test]
    async fn an_authorization_adds_to_an_app_s_challenge_only_what_it_lacks_and_takes() {
        let authorization =
            Authorization::new::<Mcp>("https://cards.example", "https://auth.example").scopes(&["inventory:read"]);
        let tools = Tools::new("test", "1.0").authorization(authorization).tool(
            "inventory.adjust",
            "Adjust quantity",
            |_: crate::Caller<OwnChallenge>, input: Adjust| async move { Ok(Adjusted { id: input.id, quantity: input.delta }) },
        );
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let metadata = "https://cards.example/.well-known/oauth-protected-resource/mcp";
        let refused = |refuse: &'static str, authorization: Option<&'static str>| {
            let mut req = adjust(None);
            req.headers_mut().insert("x-refuse", HeaderValue::from_static(refuse));
            if let Some(authorization) = authorization {
                req.headers_mut().insert("authorization", HeaderValue::from_static(authorization));
            }
            req
        };
        for sent in [None, Some("Basic YTpi"), Some("Bearer t")] {
            let (status, headers, _) = send(&app, refused("basic", sent)).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{sent:?}");
            assert_eq!(
                headers.get_all("www-authenticate").iter().collect::<Vec<_>>(),
                [&HeaderValue::from_str(&format!(r#"Basic realm="test", resource_metadata="{metadata}""#)).unwrap()],
                "{sent:?}"
            );
        }
        let own = r#"scope="own:read", resource_metadata="https://own.example/.well-known/oauth-protected-resource""#;
        for (sent, error) in [(None, ""), (Some("Bearer t"), r#", error="invalid_token""#)] {
            let (status, headers, _) = send(&app, refused("named", sent)).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{sent:?}");
            assert_eq!(
                headers.get_all("www-authenticate").iter().collect::<Vec<_>>(),
                [&HeaderValue::from_str(&format!(r#"Bearer realm="test", {own}{error}"#)).unwrap()],
                "{sent:?}"
            );
        }
        // The control: the same endpoint serves a caller its `Identify` found.
        let (status, _, body) = send(&app, adjust(None)).await;
        assert_eq!(
            (status, serde_json::from_str::<Value>(&body).unwrap()["result"]["isError"].clone()),
            (StatusCode::OK, json!(false))
        );
    }
    /// A route served outside every stage at the metadata's path, which Corten adds when the app
    /// starts, would join its route there: refused then.
    #[test]
    #[should_panic(expected = "says unstaged and can answer at \"/.well-known/oauth-protected-resource/mcp\"")]
    fn an_unstaged_route_at_the_metadata_s_path_is_refused_at_startup() {
        #[crate::routes]
        mod at_metadata {
            #[route("/.well-known/oauth-protected-resource/mcp", get = unstaged_metadata, unstaged)]
            pub struct Metadata;
        }
        let authorization = Authorization::new::<Mcp>("https://cards.example", "https://auth.example");
        let tools = Tools::<()>::new("test", "1.0").authorization(authorization);
        let _ = crate::App::new(at_metadata::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
    }

    async fn unstaged_metadata() -> &'static str {
        "mine"
    }

    /// One at a path beside it that cannot match it (`/.well-known/{file}`, one segment) starts.
    #[test]
    fn an_unstaged_route_beside_the_metadata_s_path_starts() {
        let authorization = Authorization::new::<Mcp>("https://cards.example", "https://auth.example");
        let tools = Tools::<()>::new("test", "1.0").authorization(authorization);
        let _ = crate::App::new(beside_metadata::router()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
    }

    #[crate::routes]
    mod beside_metadata {
        #[route("/.well-known/{file}", get = well_known, unstaged)]
        pub struct WellKnown<'a> {
            pub file: &'a str,
        }
    }

    async fn well_known(_: crate::Params<beside_metadata::WellKnown<'_>>) -> &'static str {
        "file"
    }

    #[derive(crate::Route)]
    #[route("/")]
    struct Root;

    /// Turns every request away.
    struct Deny;

    impl crate::Middleware for Deny {
        async fn call(&self, _: crate::http::Request, _: impl crate::middleware::Next) -> Response {
            crate::Refused::unauthorized(crate::Challenge::basic("tools")).into_response()
        }
    }

    /// The document is Corten's own, as the health checks are: an API whose prefix holds its path
    /// (the whole app, `/`) does not answer it, nor does its middleware run for it.
    #[tokio::test]
    async fn the_metadata_is_not_the_apis_around_it() {
        let tools =
            Tools::<()>::new("t", "1").authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"));
        let app =
            crate::App::new(crate::Routes::new()).api::<Root>(|api| api.route::<Mcp>(tools.route()).middleware(Deny)).router();
        let (status, _, body) =
            send(&app, Request::get("/.well-known/oauth-protected-resource/mcp").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, headers, _) = send(&app, adjust(None)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "the API's own route meets its middleware");
        assert_eq!(headers["www-authenticate"], r#"Basic realm="tools""#, "a middleware's refusal keeps its challenge");
    }

    #[derive(crate::Route)]
    #[route("/.well-known")]
    struct WellKnown;

    /// An endpoint in an area keeps its metadata out of an area around the well-known path, as
    /// one under an API does.
    #[tokio::test]
    async fn the_metadata_is_not_an_areas_around_it() {
        let tools =
            Tools::<()>::new("t", "1").authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"));
        let app = crate::App::new(crate::Routes::new())
            .area::<Mcp>(|area| area.route::<Mcp>(tools.route()))
            .area::<WellKnown>(|area| area.middleware(Deny))
            .router();
        let (status, _, body) =
            send(&app, Request::get("/.well-known/oauth-protected-resource/mcp").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    #[test]
    fn an_origin_is_https_or_loopback_and_written_one_way() {
        for (given, origin) in [
            ("https://Cards.Example", Some("https://cards.example")),
            ("https://cards.example:443", Some("https://cards.example")),
            ("https://cards.example:8443", Some("https://cards.example:8443")),
            ("http://localhost:3000", Some("http://localhost:3000")),
            ("http://127.0.0.1", Some("http://127.0.0.1")),
            ("https://[::1]:8443", Some("https://[::1]:8443")),
            ("http://cards.example", None),
            ("https://cards.example:abc", None),
            ("https://cards.example:", None),
            ("https://..", None),
            ("https://cards.example/mcp", None),
            ("cards.example", None),
            ("ftp://cards.example", None),
            // A name that starts like a loopback address is a name, on plain http refused.
            ("http://127.attacker.example", None),
            ("http://[::2]", None),
            ("https://[a\"b]", None),
            ("https://[::1", None),
            ("https://cards.example:0", None),
            ("https://cards.example:99999", None),
            ("https://cards.example:65535", Some("https://cards.example:65535")),
            ("https://cards.example:0443", Some("https://cards.example")),
            ("https://cards.example:08443", Some("https://cards.example:8443")),
            // A host whose last label is a number is an IPv4 address, as the URL parser reads one,
            // or refused, as `new URL` refuses it; a label that only starts like one is a name.
            ("https://1.2.3.4", Some("https://1.2.3.4")),
            ("https://1.2.3.4.", Some("https://1.2.3.4")),
            ("http://127.1:8080", Some("http://127.0.0.1:8080")),
            ("https://0x7F.0.0.010", Some("https://127.0.0.8")),
            ("https://16909060", Some("https://1.2.3.4")),
            ("https://999.0.0.1", None),
            ("https://1.2.3.4.5", None),
            ("https://1.2.3.256", None),
            ("https://1.2.65536", None),
            ("https://09.0.0.1", None),
            ("https://99999999999999999999999", None),
            ("https://cards.123", None),
            ("https://cards.0x1", None),
            ("https://cards.0x", None),
            ("https://cards.0xg", Some("https://cards.0xg")),
            ("https://cards.123a", Some("https://cards.123a")),
            ("https://123.cards", Some("https://123.cards")),
        ] {
            assert_eq!(web_origin(given).as_deref(), origin, "{given}");
        }
        assert!(resource_path("/mcp") && resource_path("/") && resource_path("/api/mcp"));
        assert!(!resource_path("/mcp/") && !resource_path("/mcp/{id}") && !resource_path("mcp"));
    }

    /// Every loopback host takes plain http, as a browser takes one for a secure context, and each
    /// number of an address before its last is one byte.
    #[test]
    fn every_loopback_host_takes_plain_http_and_an_address_s_numbers_are_bytes() {
        for (given, origin) in [
            ("http://[::1]:3000", Some("http://[::1]:3000")),
            ("http://localhost:80", Some("http://localhost")),
            ("http://shop.localhost:3000", Some("http://shop.localhost:3000")),
            ("http://notlocalhost", None),
            ("https://255.255.255.255", Some("https://255.255.255.255")),
            ("https://256.0.0.1", None),
            ("https://1.256.1", None),
        ] {
            assert_eq!(web_origin(given).as_deref(), origin, "{given}");
        }
    }

    #[test]
    fn a_scope_is_printable_ascii_without_a_space_a_quote_or_a_backslash() {
        for scope in ["read", "orders:write", "https://cards.example/scope", "!#[]~"] {
            assert!(scope_token(scope), "{scope}");
        }
        for scope in ["", "a b", "a\"b", "a\\b", "a\tb", "caf\u{e9}"] {
            assert!(!scope_token(scope), "{scope:?}");
        }
    }

    /// An issuer may have a path (RFC 8414 2), and no query or fragment.
    #[test]
    #[should_panic(expected = "an authorization server is its issuer URL")]
    fn an_issuer_with_a_query_is_refused_at_startup() {
        let _ = Authorization::new::<Mcp>("https://cards.example", "https://auth.example/tenant?x=1");
    }

    /// The metadata of an endpoint at `/` is at the well-known path alone (RFC 9728 3.1: the
    /// resource's lone `/` is left out).
    #[test]
    fn an_endpoint_at_the_root_has_its_metadata_at_the_bare_well_known_path() {
        let authorization = Authorization::new::<Root>("https://cards.example", "https://auth.example/tenant");
        assert_eq!(authorization.resource(), "https://cards.example/");
        assert_eq!(authorization.servers, ["https://auth.example/tenant"]);
        let challenge = OnceLock::new();
        assert_eq!(authorization.serve("/", &challenge).0, "/.well-known/oauth-protected-resource");
        assert_eq!(challenge.get().unwrap().metadata, "https://cards.example/.well-known/oauth-protected-resource");
    }

    #[test]
    #[should_panic(expected = "an authorization server is its issuer URL")]
    fn an_issuer_on_plain_http_is_refused_at_startup() {
        let _ = Authorization::new::<Mcp>("https://cards.example", "http://auth.example");
    }

    #[derive(crate::Route)]
    #[route("/agents")]
    struct Agents;

    #[test]
    #[should_panic(expected = "but its Authorization was made for the route at \"/agents\"")]
    fn an_endpoint_mounted_at_another_route_is_refused_at_startup() {
        let tools = Tools::<()>::new("t", "1")
            .authorization(Authorization::new::<Agents>("https://cards.example", "https://auth.example"));
        let _ = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route()));
    }

    /// An endpoint in an area (one its middleware guards) has its metadata served as under an
    /// API, outside the area, and named in its 401.
    #[tokio::test]
    async fn an_endpoint_in_an_area_serves_its_metadata_too() {
        let tools = Tools::<crate::Caller<Visitor>>::new("t", "1")
            .authorization(Authorization::new::<Mcp>("https://cards.example", "https://auth.example"));
        let app = crate::App::new(crate::Routes::new()).area::<Mcp>(|area| area.route::<Mcp>(tools.route())).router();
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
        let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(body)).unwrap();
        let (status, headers, _) = send(&app, req).await;
        let metadata = "https://cards.example/.well-known/oauth-protected-resource/mcp";
        assert_eq!(
            (status, &headers["www-authenticate"]),
            (StatusCode::UNAUTHORIZED, &HeaderValue::from_str(&format!(r#"Bearer resource_metadata="{metadata}""#)).unwrap())
        );
        let (status, _, body) =
            send(&app, Request::get("/.well-known/oauth-protected-resource/mcp").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["resource"], "https://cards.example/mcp");
    }

    #[test]
    #[should_panic(expected = "a scope is printable ASCII")]
    fn a_scope_with_a_quote_is_refused_at_startup() {
        let _ = Authorization::new::<Mcp>("https://cards.example", "https://auth.example").scopes(&["read\"write"]);
    }

    /// A write an agent may retry.
    #[derive(crate::json::FromJson)]
    struct Order {
        sku: String,
        submit: crate::SubmitKey,
    }

    /// A write whose key may be left out (a form that data clients post without one).
    #[derive(crate::json::FromJson)]
    struct MaybeKeyed {
        sku: String,
        submit: Option<crate::SubmitKey>,
    }

    #[derive(crate::json::ToJson)]
    struct Placed {
        key: String,
    }

    #[tokio::test]
    async fn a_write_tool_takes_an_idempotency_key_as_a_form_does() {
        let tools = Tools::new("t", "1")
            .tool("orders.place", "Place an order", |(), order: Order| async move {
                let _ = order.sku;
                Ok(Placed { key: order.submit.as_str().to_string() })
            })
            .tool("orders.maybe", "Place an order", |(), order: MaybeKeyed| async move {
                Ok(Placed { key: order.submit.map_or(order.sku, |key| key.as_str().to_string()) })
            })
            .idempotent_tool("stock.set", "Set the quantity", |(), _: Nothing| async { Ok(Pong { pong: true }) });
        let app = crate::App::new(crate::Routes::from(Table::new().route("/mcp", tools.route().0))).router();
        let rpc = |body: Value| {
            let app = app.clone();
            async move {
                let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(body.to_string()));
                let res = app.oneshot(req.unwrap()).await.unwrap();
                serde_json::from_slice::<Value>(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
            }
        };
        let list = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
        let listed =
            |name: &str| list["result"]["tools"].as_array().unwrap().iter().find(|tool| tool["name"] == name).unwrap().clone();
        let place = listed("orders.place");
        let key = &place["inputSchema"]["properties"]["submit"];
        assert_eq!((&key["type"], &key["format"]), (&json!("string"), &json!("uuid")));
        assert!(key["description"].as_str().unwrap().contains("Send the same key again when retrying"), "{key}");
        assert_eq!(place["inputSchema"]["required"], json!(["sku", "submit"]));
        // Repeating it with the same key does nothing more; with the key left out it might.
        assert_eq!(place["annotations"], json!({ "readOnlyHint": false, "idempotentHint": true }));
        assert_eq!(listed("orders.maybe")["annotations"]["idempotentHint"], false, "a key it may go without");
        assert_eq!(listed("stock.set")["annotations"], json!({ "readOnlyHint": false, "idempotentHint": true }));
        let call = |key: &str| json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "orders.place", "arguments": { "sku": "a", "submit": key } } });
        let res = rpc(call("3F2504E0-4F89-41D3-9A0C-0305E82C3301")).await;
        assert_eq!(
            res["result"]["structuredContent"]["key"], "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "the handler's SubmitKey, as a form gives it"
        );
        let res = rpc(call("3f2504e0-4f89-11d3-9a0c-0305e82c3301")).await;
        assert_eq!(res["result"]["isError"], true, "a UUID that is not v4 is refused before the tool runs");
        let refusal = res["result"]["content"][0]["text"].as_str().unwrap();
        assert!(refusal.contains("xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx"), "{res}");
        // An agent told "like <a key>" may send that key, so the refusal names none.
        let words = refusal.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'));
        assert!(
            words.filter(|word| !word.is_empty()).all(|word| serde_json::from_value::<crate::SubmitKey>(json!(word)).is_err()),
            "{refusal}"
        );
    }

    /// A tool's failure is logged as the error itself, so the log line names each error under the
    /// message (a reset connection under "error sending request"), while the agent is told
    /// "internal error" alone.
    #[tokio::test]
    async fn a_tool_failure_is_logged_with_each_cause_under_it() {
        #[derive(Debug)]
        struct Failed(&'static str, Option<Box<dyn std::error::Error + Send + Sync>>);
        impl std::fmt::Display for Failed {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.0)
            }
        }
        impl std::error::Error for Failed {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                self.1.as_deref().map(|source| source as _)
            }
        }
        let failure = || {
            let reset = Failed("client error (SendRequest)", Some(Box::new(Failed("connection reset", None))));
            ToolError::internal(Failed("error sending request", Some(Box::new(reset))))
        };
        let tools = Tools::<()>::new("test", "1.0");
        let lines = Lines(std::sync::Arc::default());
        let result = {
            let _logging = log_to(&lines);
            tools.failed("stock.set", failure())
        };
        assert!(result.contains(r#""text":"internal error""#), "{result}");
        assert!(!result.contains("connection reset"), "the agent is not told the cause: {result}");
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        let logged: Vec<&str> = text.lines().collect();
        assert_eq!(logged.len(), 1, "{text}");
        assert!(logged[0].contains("agent tool failed"), "{text}");
        assert!(logged[0].contains("error=error sending request"), "{text}");
        assert!(logged[0].contains("error.sources=[client error (SendRequest), connection reset]"), "{text}");
    }

    /// The document of the views in these tests.
    const CARD: &str = "<!doctype html><title>Item</title><main></main>";

    /// An endpoint for anyone with four tools: `item.get` and `item.refresh` share the view `item`,
    /// which owns `item.refresh`, `plain.get` shows the view `plain`, which declares nothing, and
    /// `ping` has none.
    fn with_views() -> Router {
        let card =
            Ui::new("item", CARD).title("Item card").description("An item, as a card").shows("item.get").owns("item.refresh");
        let tools = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .read_tool("item.refresh", "The item now", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .read_tool("plain.get", "Plain", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .read_tool("ping", "Answers pong", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(card)
            .ui(Ui::new("plain", "<!doctype html><title>Plain</title>").shows("plain.get"));
        crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router()
    }

    /// `method` with `params`, posted to `app` (with a bearer token when given): its status, the
    /// answer's JSON, and whether it is marked personal.
    async fn ask(app: &Router, method: &str, params: Value, token: Option<&str>) -> (StatusCode, Value, bool) {
        let mut req = Request::post("/mcp").header("content-type", "application/json");
        if let Some(token) = token {
            req = req.header("authorization", format!("Bearer {token}"));
        }
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
        let res = app.clone().oneshot(req.body(Body::from(body)).unwrap()).await.unwrap();
        let (status, personal) = (res.status(), res.extensions().get::<crate::cache::Personal>().is_some());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap(), personal)
    }

    /// One read tool, `item.get`, on the endpoint `cards`, with `ui`: the route made.
    fn route_with(ui: Ui) {
        let _ = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(ui)
            .route::<()>();
    }

    /// With a view, `initialize` names the `resources` capability and the MCP Apps extension, for
    /// every revision it agrees; without one, it says only what it said before, and `resources/*`
    /// are methods the endpoint does not have.
    #[tokio::test]
    async fn initialize_names_resources_and_the_ui_extension_only_for_an_endpoint_with_a_view() {
        for version in PROTOCOL_VERSIONS {
            let (_, res, _) = ask(&with_views(), "initialize", json!({ "protocolVersion": version }), None).await;
            assert_eq!(
                res["result"]["capabilities"],
                json!({ "tools": { "listChanged": false }, "resources": {}, "extensions": { "io.modelcontextprotocol/ui": {} } }),
                "{version}"
            );
        }
        let initialize = json!({ "protocolVersion": "2025-11-25" });
        let (_, res) = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": initialize }), true).await;
        assert_eq!(res["result"]["capabilities"], json!({ "tools": { "listChanged": false } }));
        for method in ["resources/list", "resources/read", "resources/templates/list"] {
            let (_, res) =
                rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": { "uri": "ui://test/item" } }), true).await;
            assert_eq!(res["error"]["code"], -32601, "{method}");
        }
    }

    /// A tool a view shows names it in `_meta.ui`: `resourceUri` alone for one the agent and the view
    /// both call (the spec's default visibility), with `visibility: ["app"]` for one the view owns;
    /// a tool without a view has no `_meta`, and nothing writes the deprecated flat key.
    #[tokio::test]
    async fn a_tool_names_its_view_in_its_meta() {
        let (_, res, _) = ask(&with_views(), "tools/list", json!({}), None).await;
        let tools = res["result"]["tools"].as_array().unwrap();
        let meta = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap().get("_meta").cloned();
        assert_eq!(meta("item.get"), Some(json!({ "ui": { "resourceUri": "ui://cards/item" } })));
        assert_eq!(meta("item.refresh"), Some(json!({ "ui": { "resourceUri": "ui://cards/item", "visibility": ["app"] } })));
        assert_eq!(meta("plain.get"), Some(json!({ "ui": { "resourceUri": "ui://cards/plain" } })));
        assert_eq!(meta("ping"), None);
    }

    /// `resources/list` names each view once, however many tools show it, with the MCP Apps MIME
    /// type, and the title and description where they were given; there are no templates.
    #[tokio::test]
    async fn resources_list_names_a_shared_view_once() {
        let (status, res, _) = ask(&with_views(), "resources/list", json!({}), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            res["result"],
            json!({ "resources": [
                {
                    "uri": "ui://cards/item",
                    "name": "item",
                    "title": "Item card",
                    "description": "An item, as a card",
                    "mimeType": "text/html;profile=mcp-app",
                },
                { "uri": "ui://cards/plain", "name": "plain", "mimeType": "text/html;profile=mcp-app" },
            ] })
        );
        let (_, res, _) = ask(&with_views(), "resources/templates/list", json!({}), None).await;
        assert_eq!(res["result"], json!({ "resourceTemplates": [] }));
    }

    /// `resources/read` answers one content item: the document, its MIME type and what it declares,
    /// each origin once as the endpoint writes it, with no empty field; a view that declares nothing
    /// has no `_meta`.
    #[tokio::test]
    async fn resources_read_answers_the_document_with_its_mime_type_and_what_it_declares() {
        let card = Ui::new("item", CARD)
            .shows("item.get")
            .border(false)
            .loads("https://cdn.example")
            .loads("https://images.example")
            .loads("https://CDN.example:443")
            .loads("https://fonts.example:8443")
            .allow(Permission::Camera)
            .allow(Permission::ClipboardWrite);
        let plain = Ui::new("plain", CARD)
            .shows("plain.get")
            .connects("wss://live.example")
            .connects("http://localhost:8080")
            .frames("https://player.example")
            .base("https://cards.example");
        let tools = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .read_tool("plain.get", "Plain", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(card)
            .ui(plain);
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let (status, res, _) = ask(&app, "resources/read", json!({ "uri": "ui://cards/item" }), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            res["result"],
            json!({ "contents": [{
                "uri": "ui://cards/item",
                "mimeType": "text/html;profile=mcp-app",
                "text": CARD,
                "_meta": { "ui": {
                    "csp": { "resourceDomains": ["https://cdn.example", "https://images.example", "https://fonts.example:8443"] },
                    "permissions": { "camera": {}, "clipboardWrite": {} },
                    "prefersBorder": false,
                } },
            }] }),
            "each origin once; connectDomains, frameDomains and baseUriDomains are left out, not empty"
        );
        let (_, res, _) = ask(&app, "resources/read", json!({ "uri": "ui://cards/plain" }), None).await;
        assert_eq!(
            res["result"]["contents"][0]["_meta"],
            json!({ "ui": { "csp": {
                "connectDomains": ["wss://live.example", "http://localhost:8080"],
                "frameDomains": ["https://player.example"],
                "baseUriDomains": ["https://cards.example"],
            } } })
        );
        let (_, res, _) = ask(&with_views(), "resources/read", json!({ "uri": "ui://cards/plain" }), None).await;
        let contents = res["result"]["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0].get("_meta"), None, "{res}");
    }

    /// A read of a URI the endpoint does not serve is `-32002` naming it (MCP 2025-11-25), the URI
    /// matched exactly; one without a URI is `-32602`.
    #[tokio::test]
    async fn a_read_of_an_unknown_or_missing_uri_is_a_json_rpc_error() {
        let (status, res, _) = ask(&with_views(), "resources/read", json!({ "uri": "ui://cards/lost" }), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            res,
            json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32002, "message": "resource not found", "data": { "uri": "ui://cards/lost" } } })
        );
        let (_, res, _) = ask(&with_views(), "resources/read", json!({ "uri": "ui://cards/Item" }), None).await;
        assert_eq!(res["error"]["code"], -32002, "{res}");
        for params in [json!({}), json!({ "uri": 7 }), Value::Null] {
            let (_, res, _) = ask(&with_views(), "resources/read", params.clone(), None).await;
            assert_eq!(res["error"]["code"], -32602, "{params}");
        }
    }

    /// An endpoint whose tools take a caller finds it before it lists or reads a view, as before
    /// it lists its tools, and answers that caller alone.
    #[tokio::test]
    async fn a_caller_s_endpoint_identifies_reads_of_its_views_and_answers_them_personal() {
        let tools = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |_: crate::Caller<Agent>, _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(Ui::new("item", CARD).shows("item.get"));
        let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
        let read = json!({ "uri": "ui://cards/item" });
        for (method, params) in [("resources/list", json!({})), ("resources/read", read)] {
            let (status, res, _) = ask(&app, method, params.clone(), None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
            assert!(res.get("result").is_none(), "{method}: {res}");
            let (status, res, personal) = ask(&app, method, params, Some("ada")).await;
            assert_eq!(status, StatusCode::OK, "{method}");
            assert!(res.get("result").is_some(), "{method}: {res}");
            assert!(personal, "{method}: the caller's answer");
        }
        let (_, _, personal) = ask(&with_views(), "resources/read", json!({ "uri": "ui://cards/item" }), None).await;
        assert!(!personal, "an endpoint for anyone answers anyone");
    }

    /// A client that never negotiates the extension calls a tool with a view as any other: its text
    /// and its `structuredContent`.
    #[tokio::test]
    async fn a_client_that_never_negotiates_the_extension_still_gets_text_and_structured_content() {
        let call = json!({ "name": "item.get", "arguments": {} });
        let (status, res, _) = ask(&with_views(), "tools/call", call, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(res["result"]["structuredContent"], json!({ "pong": true }));
        assert_eq!(res["result"]["content"], json!([{ "type": "text", "text": "{\"pong\":true}" }]));
        assert_eq!(res["result"]["isError"], false);
    }

    /// The permissions a view asks for are the spec's keys, each once.
    #[test]
    fn a_view_asks_for_the_spec_s_permissions() {
        let ui = Ui::new("map", CARD)
            .allow(Permission::Geolocation)
            .allow(Permission::Microphone)
            .allow(Permission::Geolocation)
            .allow(Permission::ClipboardWrite);
        let keys: Vec<&str> = ui.permissions.iter().map(|permission| permission.key()).collect();
        assert_eq!(keys, ["geolocation", "microphone", "clipboardWrite"]);
    }

    #[test]
    #[should_panic(
        expected = "the view ui://cards/item shows the tool \"item.gte\", which the MCP endpoint \"cards\" does not have"
    )]
    fn a_view_that_shows_a_tool_the_endpoint_lacks_is_refused_at_startup() {
        route_with(Ui::new("item", CARD).shows("item.gte"));
    }

    #[test]
    #[should_panic(expected = "the view ui://cards/item shows no tool, so no host would find it")]
    fn a_view_that_shows_no_tool_is_refused_at_startup() {
        route_with(Ui::new("item", CARD));
    }

    #[test]
    #[should_panic(expected = "two views of the MCP endpoint \"cards\" are both ui://cards/item")]
    fn two_views_at_one_uri_are_refused_at_startup() {
        let _ = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .read_tool("item.refresh", "The item now", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(Ui::new("item", CARD).shows("item.get"))
            .ui(Ui::new("item", "<!doctype html>").shows("item.refresh"))
            .route::<()>();
    }

    #[test]
    #[should_panic(
        expected = "the tool \"item.get\" is shown by the views ui://cards/item and ui://cards/chart; a tool has one view"
    )]
    fn a_tool_two_views_show_is_refused_at_startup() {
        let tools = Tools::new("cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(Ui::new("item", CARD).shows("item.get"))
            .ui(Ui::new("chart", CARD).owns("item.get"));
        let _ = tools.route::<()>();
    }

    #[test]
    #[should_panic(expected = "the view ui://cards/item names the tool \"item.get\" twice")]
    fn a_tool_one_view_shows_and_owns_is_refused_at_startup() {
        route_with(Ui::new("item", CARD).shows("item.get").owns("item.get"));
    }

    #[test]
    #[should_panic(expected = "the view ui://cards/item names the tool \"item.get\" twice")]
    fn a_tool_one_view_shows_twice_is_refused_at_startup() {
        route_with(Ui::new("item", CARD).shows("item.get").shows("item.get"));
    }

    #[test]
    #[should_panic(expected = "a view's name is one segment of its ui:// URI's path")]
    fn a_view_name_that_is_not_one_path_segment_is_refused_at_startup() {
        let _ = Ui::new("items/card", CARD);
    }

    #[test]
    #[should_panic(expected = "a view's name is one segment of its ui:// URI's path (lowercase letters")]
    fn a_view_name_with_capitals_is_refused_at_startup() {
        let _ = Ui::new("Item", CARD);
    }

    /// A view's name is one lowercase path segment, so the URI a host reads matches the one written.
    #[test]
    fn a_view_name_is_one_lowercase_path_segment_without_percent_encoding() {
        for name in ["item", "price-chart", "a.b_c~d", "v1:card@2"] {
            assert!(path_segment(name), "{name}");
        }
        for name in ["", ".", "..", "a/b", "a b", "a?b", "a#b", "caf\u{e9}", "caf%C3%A9", "%2F", "Item", "priceChart"] {
            assert!(!path_segment(name), "{name:?}");
        }
    }

    /// An endpoint's name is its views' authority in lowercase, which a host may make it.
    #[test]
    fn an_endpoint_name_is_a_lowercase_authority() {
        for name in ["cards", "card-market", "cards.example", "v1"] {
            assert!(authority(name), "{name}");
        }
        for name in ["", "Cards", "card market", "cards/x", "cards:1", "caf%C3%A9", "caf\u{e9}"] {
            assert!(!authority(name), "{name:?}");
        }
    }

    #[test]
    #[should_panic(expected = "an MCP endpoint with a view is named for its ui:// URIs' authority")]
    fn an_endpoint_name_that_cannot_be_a_uri_s_authority_is_refused_with_a_view() {
        let _ = Tools::new("card market", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(Ui::new("item", CARD).shows("item.get"))
            .route::<()>();
    }

    #[test]
    #[should_panic(expected = "an MCP endpoint with a view is named for its ui:// URIs' authority (lowercase letters")]
    fn an_endpoint_name_with_capitals_is_refused_with_a_view() {
        let _ = Tools::new("Cards", "1.0")
            .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
            .ui(Ui::new("item", CARD).shows("item.get"))
            .route::<()>();
    }

    /// A view's origin is parsed as the endpoint's own are ([`web_origin`]): `https` and a host
    /// with perhaps a non-zero port, `http` only on loopback, no wildcard, path or keyword, written
    /// one way; `wss`, and `ws` on loopback, only where sockets are allowed (`Ui::connects`).
    #[test]
    fn a_view_declares_origins_as_the_endpoint_parses_them() {
        for (given, sockets, origin) in [
            ("https://cdn.example", false, "https://cdn.example"),
            ("HTTPS://CDN.example:443", false, "https://cdn.example"),
            ("https://fonts.example:8443", false, "https://fonts.example:8443"),
            ("http://localhost:3000", false, "http://localhost:3000"),
            ("http://127.0.0.1", false, "http://127.0.0.1"),
            ("https://[::1]:8443", false, "https://[::1]:8443"),
            ("wss://live.example", true, "wss://live.example"),
            ("wss://live.example:443", true, "wss://live.example"),
            ("ws://localhost:8080", true, "ws://localhost:8080"),
            ("https://api.example", true, "https://api.example"),
        ] {
            assert_eq!(parse_origin(given, sockets).as_deref(), Some(origin), "{given}");
        }
        for (given, sockets) in [
            ("'self'", true),
            ("data:", true),
            ("https:", true),
            ("blob:https://cdn.example", true),
            ("ftp://cdn.example", true),
            ("https://cdn.example/", true),
            ("https://cdn.example/js", true),
            ("https://cdn.example?x", true),
            ("https://cdn.example:", true),
            ("https://cdn.example:80a", true),
            ("https://cdn.example:0", true),
            ("https://cdn.example:99999", true),
            ("https://user@cdn.example", true),
            ("https://", true),
            ("https://.example", true),
            ("https://cdn..example", true),
            ("https://cdn.123", true),
            ("https://999.0.0.1", true),
            ("https://-cdn.example", true),
            ("https://*.example.com", true),
            ("https://cdn.*.example", true),
            ("http://cdn.example", true),
            ("http://127.attacker.example", true),
            ("ws://live.example", true),
            ("wss://live.example", false),
            ("ws://localhost:8080", false),
            ("'nonce-abc'", true),
            ("'sha256-abc'", true),
        ] {
            assert_eq!(parse_origin(given, sockets), None, "{given}, sockets {sockets}");
        }
    }

    #[test]
    #[should_panic(expected = "a view's Ui::loads takes an origin")]
    fn a_keyword_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).loads("'self'");
    }

    #[test]
    #[should_panic(
        expected = "a view's Ui::connects takes an origin, https:// or wss://, or http:// or ws:// on localhost or a loopback address, a host and perhaps a port, with no path or wildcard, not \"https://api.example/v1\""
    )]
    fn a_path_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).connects("https://api.example/v1");
    }

    #[test]
    #[should_panic(expected = "a view's Ui::frames takes an origin")]
    fn a_scheme_alone_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).frames("data:");
    }

    #[test]
    #[should_panic(
        expected = "a view's Ui::loads takes an origin, https://, or http:// on localhost or a loopback address, a host and perhaps a port, with no path or wildcard, not \"https://*.example.com\""
    )]
    fn a_wildcard_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).loads("https://*.example.com");
    }

    #[test]
    #[should_panic(expected = "a view's Ui::connects cannot name an IPv6 address")]
    fn an_ipv6_address_is_refused_for_a_view() {
        let _ = Ui::new("item", CARD).connects("http://[::1]:3000");
    }

    #[test]
    #[should_panic(expected = "a view's Ui::loads takes an origin")]
    fn plain_http_off_loopback_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).loads("http://cdn.example");
    }

    #[test]
    #[should_panic(expected = "a view's Ui::loads takes an origin")]
    fn a_socket_is_refused_where_the_view_loads_from() {
        let _ = Ui::new("item", CARD).loads("wss://live.example");
    }

    #[test]
    #[should_panic(expected = "a view's Ui::base takes an origin")]
    fn a_base_off_https_is_refused_at_startup() {
        let _ = Ui::new("item", CARD).base("http://cards.example");
    }

    /// `tools/list`'s answer as it was made for each request before the list was written once: every
    /// tool's entry built from its schemas, then the whole message written.
    fn listed_for_each_request<A>(tools: &Tools<A>, id: &Value) -> String {
        let served = (!tools.uis.is_empty()).then(|| Served::new(&tools.name, &tools.uis, &tools.tools));
        let list: Vec<Value> = tools
            .tools
            .iter()
            .map(|(name, tool)| {
                let mut listed = json!({
                    "name": name,
                    "description": tool.description,
                    "inputSchema": tool.input_schema,
                    "outputSchema": tool.output_schema,
                    "annotations": { "readOnlyHint": tool.read_only, "idempotentHint": tool.idempotent },
                });
                if let Some(meta) = served.as_ref().and_then(|served| served.meta.get(name)) {
                    listed["_meta"] = meta.clone();
                }
                listed
            })
            .collect();
        json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": list } }).to_string()
    }

    /// Every answer to `tools/list` is the bytes of a list built for that request, as each was
    /// before the list was written when the route is made: for tools of every kind, an `id` of every
    /// kind, and an endpoint wherever it is served.
    #[tokio::test]
    async fn the_list_of_tools_is_the_bytes_of_one_built_for_the_request() {
        // What a request says that the answer repeats (its `id`, as JSON-RPC allows one and as it
        // does not) or that it ignores (`params`).
        const IDS: [&str; 13] = [
            "1",
            "0",
            "-7",
            "1.5",
            "1.0",
            "1e2",
            "18446744073709551615",
            r#""abc""#,
            r#""""#,
            r#""a\"b\u00e9 c""#,
            "null",
            "[1]",
            r#"{"b":1,"a":2}"#,
        ];
        async fn same<A>(what: &str, tools: &Tools<A>, router: &Router, path: &str, token: Option<&str>) -> usize {
            let mut size = 0;
            for id in IDS {
                let want = listed_for_each_request(tools, &serde_json::from_str(id).unwrap());
                for params in ["", r#","params":{}"#, r#","params":{"cursor":"next"}"#, r#","params":null"#] {
                    let message = format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/list"{params}}}"#);
                    // Twice: the second answer is the first's text.
                    for _ in 0..2 {
                        let mut req = Request::post(path).header("content-type", "application/json");
                        if let Some(token) = token {
                            req = req.header("authorization", format!("Bearer {token}"));
                        }
                        let res = router.clone().oneshot(req.body(Body::from(message.clone())).unwrap()).await.unwrap();
                        let personal = res.extensions().get::<crate::cache::Personal>().is_some();
                        let (parts, body) = res.into_parts();
                        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
                        assert_eq!(parts.status, StatusCode::OK, "{what}, id {id}: {body}");
                        assert_eq!(parts.headers[header::CONTENT_TYPE], "application/json", "{what}, id {id}");
                        assert_eq!(personal, token.is_some(), "{what}, id {id}: only a caller's list is personal");
                        assert_eq!(body, want, "{what}, id {id}, params {params:?}");
                        size = body.len();
                    }
                }
            }
            // A batch was never answered, and is not now.
            let req = Request::post(path).header("content-type", "application/json");
            let req = match token {
                Some(token) => req.header("authorization", format!("Bearer {token}")),
                None => req,
            };
            let batch = r#"[{"jsonrpc":"2.0","id":1,"method":"tools/list"}]"#;
            let (status, _, body) = send(router, req.body(Body::from(batch)).unwrap()).await;
            assert_eq!(status, StatusCode::OK, "{what}: {body}");
            assert!(body.contains("-32600") && !body.contains("result"), "{what}: {body}");
            size
        }
        let table = |route: crate::Methods<(), Endpoint>| {
            crate::App::new(crate::Routes::from(Table::new().route("/mcp", route.0))).router()
        };

        // No tool at all.
        let tools = Tools::<()>::new("empty", "1.0");
        let size = same("no tools", &tools, &table(tools.clone().route()), "/mcp", None).await;
        assert_eq!(size, r#"{"id":{"b":1,"a":2},"jsonrpc":"2.0","result":{"tools":[]}}"#.len());

        // Closure tools of each kind: a write, a keyed write, an idempotent write and a read, with
        // inputs and outputs of several shapes.
        let closures = || {
            Tools::new("closures", "1.0")
                .tool("inventory.adjust", "Adjust quantity", |(), input: Adjust| async move {
                    let _ = input.note;
                    Ok(Adjusted { id: input.id, quantity: input.delta })
                })
                .tool("orders.place", "Place an order", |(), order: Order| async move {
                    let _ = order.sku;
                    Ok(Placed { key: order.submit.as_str().to_string() })
                })
                .tool("orders.maybe", "Place an order \"now\"\n\u{e9}", |(), order: MaybeKeyed| async move {
                    Ok(Placed { key: order.submit.map_or(order.sku, |key| key.as_str().to_string()) })
                })
                .idempotent_tool("stock.set", "Set the quantity", |(), _: Nothing| async { Ok(Pong { pong: true }) })
                .read_tool("ping", "Answers pong", |(), _: Nothing| async { Ok(Pong { pong: true }) })
        };
        let tools = closures();
        same("closure tools", &tools, &table(tools.clone().route()), "/mcp", None).await;

        // Views: a tool a view shows, one it owns (app-only), one with a view that declares
        // nothing, and one with none.
        let viewed = || {
            closures()
                .read_tool("item.get", "An item", |(), _: Nothing| async { Ok(Pong { pong: true }) })
                .read_tool("item.refresh", "The item now", |(), _: Nothing| async { Ok(Pong { pong: true }) })
                .ui(Ui::new("item", CARD)
                    .title("Item card")
                    .description("An item, as a card")
                    .shows("item.get")
                    .owns("item.refresh"))
                .ui(Ui::new("plain", "<!doctype html><title>Plain</title>").shows("ping"))
        };
        let tools = viewed();
        let router = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.clone().route())).router();
        same("tools with views", &tools, &router, "/mcp", None).await;

        // Route tools (reads, writes, a form, a keyed write, a read beside a write) with closure
        // tools and a view of a route tool, on an endpoint in an API, in an API inside an area, and
        // in an app served under another's prefix.
        let routed = || {
            viewed()
                .from_route::<derived_routes::DerivedItem>()
                .from_route::<derived_routes::DerivedSave>()
                .from_route::<derived_routes::DerivedForm>()
                .from_route::<derived_routes::DerivedFeed>()
                .from_route::<derived_routes::DerivedRemove>()
                .from_route::<derived_routes::DerivedOrder>()
                .from_route::<derived_routes::DerivedVisit>()
                .from_route::<derived_api::Thing>()
                .from_route::<collection_routes::Collection>()
                .from_route::<collection_routes::Member>()
                .ui(Ui::new("customer", CARD).shows("customers.get").owns("customers.search"))
        };
        let app = || {
            crate::App::new(collection_routes::router())
                .area(|area| derived_routes::area(area, DerivedState("kept")))
                .api(derived_api::api)
        };
        let tools = routed();
        assert_eq!(tools.tools.len(), 18);
        let router = app().api::<Mcp>(|api| api.route::<Mcp>(tools.clone().route())).router();
        same("route tools", &tools, &router, "/mcp", None).await;
        let router = app().api::<AreaMcp>(|api| api.route::<AreaMcp>(tools.clone().route())).router();
        same("an endpoint in an area", &tools, &router, "/derived/mcp", None).await;
        let inner = app().api::<Mcp>(|api| api.route::<Mcp>(tools.clone().route())).router();
        let mounted = inner.layer(tower::util::MapRequestLayer::new(|mut req: crate::http::Request| {
            let inner = req.uri().path().strip_prefix("/outer").expect("under the prefix").to_string();
            *req.uri_mut() = inner.parse().unwrap();
            req
        }));
        same("an endpoint in a mounted app", &tools, &mounted, "/outer/mcp", None).await;
        // A call still reaches a route tool's route, and a closure tool, on that endpoint.
        let ada = [("authorization", "Bearer ada")];
        let got = derived_rpc(&router_for_calls(&tools), call("customers.get", json!({ "id": "7" })), &ada).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "get 7", "{got}");

        // An endpoint whose tools take a caller: the caller's list, and no list without one.
        let tools = Tools::new("checked", "1.0")
            .tool("inventory.adjust", "Adjust quantity", |_: crate::Caller<Agent>, input: Adjust| async move {
                let _ = input.note;
                Ok(Adjusted { id: input.id, quantity: input.delta })
            })
            .read_tool("ping", "Answers pong", |_: crate::Caller<Agent>, _: Nothing| async { Ok(Pong { pong: true }) });
        let router = table(tools.clone().route());
        same("a caller's tools", &tools, &router, "/mcp", Some("ada")).await;
        let list = Request::post("/mcp").header("content-type", "application/json");
        let list = list.body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)).unwrap();
        let (status, _, body) = send(&router, list).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
        assert!(!body.contains("inventory.adjust"), "{body}");
    }

    /// The app of [`the_list_of_tools_is_the_bytes_of_one_built_for_the_request`]'s
    /// route tools, its endpoint at `/mcp`.
    fn router_for_calls(tools: &Tools<()>) -> Router {
        crate::App::new(collection_routes::router())
            .area(|area| derived_routes::area(area, DerivedState("kept")))
            .api(derived_api::api)
            .api::<Mcp>(|api| api.route::<Mcp>(tools.clone().route()))
            .router()
    }

    std::thread_local! {
        /// On this test's thread: the lookups of a [`Metered`] or a [`MeteredMate`], and those of
        /// them for a request that is no route tool's call.
        static METERED: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
        /// What [`ReadsMate`] found for each request: whether it was a route tool's call, and
        /// whether the caller was found.
        static MATE_READS: std::cell::RefCell<Vec<(bool, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Notes a lookup, and whether a lookup that skipped a route tool's call would have counted it.
    fn metered(parts: &http::request::Parts) {
        let (all, unmarked) = METERED.get();
        let call = parts.extensions.get::<ToolCall>().is_some();
        METERED.set((all + 1, unmarked + usize::from(!call)));
    }

    /// An [`Agent`] whose lookup notes each time it runs.
    #[derive(Clone, Hash)]
    struct Metered(Agent);

    impl<S: Sync> crate::Identify<S> for Metered {
        async fn identify(parts: &http::request::Parts, state: &S) -> Result<Self, crate::Refused> {
            metered(parts);
            <Agent as crate::Identify<S>>::identify(parts, state).await.map(Metered)
        }
    }

    /// A caller whose lookup finds a [`Metered`].
    #[derive(Clone, Hash)]
    struct MeteredOwner(String);

    impl<S: Sync> crate::Identify<S> for MeteredOwner {
        async fn identify(parts: &http::request::Parts, state: &S) -> Result<Self, crate::Refused> {
            let crate::Caller(Metered(agent)) = crate::Caller::<Metered>::find(parts, state).await?;
            Ok(MeteredOwner(agent.0))
        }
    }

    /// A caller found by its route's address, whose lookup notes each time it finds the address.
    #[derive(Clone, Hash)]
    struct MeteredMate(String);

    impl<S: Sync> crate::Identify<S> for MeteredMate {
        async fn identify(parts: &http::request::Parts, state: &S) -> Result<Self, crate::Refused> {
            let crate::Params(at) = crate::Params::<metered_routes::MeteredTeam>::of(parts)?;
            metered(parts);
            let agent = <Agent as crate::Identify<S>>::identify(parts, state).await?;
            Ok(MeteredMate(format!("{} of {}", agent.0, at.team)))
        }
    }

    async fn metered_get(crate::Caller(Metered(agent)): crate::Caller<Metered>) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: agent.0 }))
    }

    async fn metered_team(
        crate::Caller(MeteredMate(mate)): crate::Caller<MeteredMate>,
        _: crate::Params<metered_routes::MeteredTeam>,
    ) -> crate::JsonResult<DerivedValue> {
        Ok(crate::Json(DerivedValue { value: mate }))
    }

    #[crate::routes]
    mod metered_routes {
        /// Says who asks.
        #[route("/metered", get = metered_get, tool = "metered.get", tool_output = DerivedValue)]
        pub struct MeteredGet;

        /// Says who asks, of which team.
        #[route("/metered/{team}", get = metered_team, tool = "metered.team", tool_output = DerivedValue)]
        pub struct MeteredTeam {
            pub team: String,
        }
    }

    /// Reads a [`Metered`] for every request, as a middleware that needs the caller does.
    struct ReadsMetered;

    impl crate::Middleware for ReadsMetered {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let (parts, body) = req.into_parts();
            let _ = crate::Caller::<Metered>::find(&parts, &()).await;
            next.run(Request::from_parts(parts, body)).await
        }
    }

    /// Reads a [`MeteredMate`] for every request, and notes what it found.
    struct ReadsMate;

    impl crate::Middleware for ReadsMate {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let (parts, body) = req.into_parts();
            let found = crate::Caller::<MeteredMate>::find(&parts, &()).await.is_ok();
            MATE_READS.with_borrow_mut(|mates| mates.push((parts.extensions.get::<ToolCall>().is_some(), found)));
            next.run(Request::from_parts(parts, body)).await
        }
    }

    /// A count of each client's requests kept in a caller's lookup must count a route tool's call.
    /// For an endpoint whose tools take no caller the call is the only time the lookup runs, and a
    /// caller found by its route's address is found for the call alone, whatever reads it around
    /// the endpoint: a lookup that skipped the marked request would count nothing. Where the
    /// endpoint's caller runs the lookup (the same caller, or one that finds it), or a middleware
    /// reads it, the call is its second run.
    #[tokio::test]
    async fn a_count_kept_in_a_lookup_must_count_a_route_tool_s_call() {
        fn endpoint(kind: usize) -> crate::Methods<(), Endpoint> {
            let tools = || {
                Tools::<()>::new("metered", "1.0")
                    .from_route::<metered_routes::MeteredGet>()
                    .from_route::<metered_routes::MeteredTeam>()
            };
            match kind {
                0 | 3 => tools().route(),
                1 => Tools::new("metered", "1.0")
                    .read_tool(
                        "who",
                        "Says who asks",
                        |crate::Caller(Metered(agent)): crate::Caller<Metered>, _: Nothing| async move {
                            Ok(DerivedValue { value: agent.0 })
                        },
                    )
                    .from_route::<metered_routes::MeteredGet>()
                    .route(),
                _ => Tools::new("metered", "1.0")
                    .read_tool(
                        "who",
                        "Says who asks",
                        |crate::Caller(owner): crate::Caller<MeteredOwner>, _: Nothing| async move {
                            Ok(DerivedValue { value: owner.0 })
                        },
                    )
                    .from_route::<metered_routes::MeteredGet>()
                    .route(),
            }
        }
        let app = |kind: usize| crate::App::new(metered_routes::router()).api::<Mcp>(|api| api.route::<Mcp>(endpoint(kind)));
        let ada = [("authorization", "Bearer ada")];
        let taken = || METERED.replace((0, 0));
        // Each endpoint, with how often the lookup runs for a route tool's call and how often of
        // those for a request that is no call.
        let endpoints = [
            ("tools for anyone", (1, 0)),
            ("tools for the route's caller", (2, 1)),
            ("tools for a caller that finds the route's", (2, 1)),
            ("tools for anyone, in a middleware that reads the route's caller", (2, 1)),
        ];
        for (kind, (what, call_lookups)) in endpoints.into_iter().enumerate() {
            let router = if kind == 3 { app(kind).middleware(ReadsMetered).router() } else { app(kind).router() };
            taken();
            let got = derived_rpc(&router, call("metered.get", json!({})), &ada).await;
            assert_eq!(got["result"]["structuredContent"]["value"], "ada", "{what}: {got}");
            assert_eq!(taken(), call_lookups, "{what}: a route tool's call");
            if kind == 1 || kind == 2 {
                let got = derived_rpc(&router, call("who", json!({})), &ada).await;
                assert_eq!(got["result"]["structuredContent"]["value"], "ada", "{what}: {got}");
                assert_eq!(taken(), (1, 1), "{what}: a closure tool's call");
            }
            let plain = Request::get("/metered").header("authorization", "Bearer ada").body(Body::empty()).unwrap();
            let (status, _, body) = send(&router, plain).await;
            assert_eq!((status, body.as_str()), (StatusCode::OK, r#"{"value":"ada"}"#), "{what}");
            assert_eq!(taken(), (1, 1), "{what}: the route's own request");
        }

        // A caller found by its route's address has no address at the endpoint's: a middleware
        // around both does not find it for the MCP request, and finds it for the call.
        let router = app(0).middleware(ReadsMate).router();
        taken();
        MATE_READS.take();
        let got = derived_rpc(&router, call("metered.team", json!({ "team": "red" })), &ada).await;
        assert_eq!(got["result"]["structuredContent"]["value"], "ada of red", "{got}");
        assert_eq!(MATE_READS.take(), [(false, false), (true, true)], "not found for the MCP request, found for the call");
        assert_eq!(taken(), (1, 0), "the lookup reaches its count for the call alone");
        let plain = Request::get("/metered/red").header("authorization", "Bearer ada").body(Body::empty()).unwrap();
        let (status, _, body) = send(&router, plain).await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, r#"{"value":"ada of red"}"#));
        assert_eq!((MATE_READS.take(), taken()), (vec![(false, true)], (1, 1)), "the route's own request");
    }
}
