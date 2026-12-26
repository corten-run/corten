# A JSON API with tokens, OpenAPI and MCP tools

[Back to the start pages](README.md)

Routes that answer JSON to a client with a token, a document that describes them, and the same
routes as tools an AI assistant can call. There are no pages here; an app can have both.

In `Cargo.toml`, add `"agent"` to the features of `corten`; it turns on `json` and `types` too. The
test needs `serde_json = "1"` as a dev-dependency.

```rust,test_harness,edition2024
use std::sync::{Arc, Mutex};

use corten::{
    Error,
    agent::Tools,
    caller::{Challenge, bearer},
    http::request::Parts,
    openapi::{Argument, Operation},
    prelude::*,
};

/// What the handlers share. The items are in memory to keep the page short.
#[derive(Clone)]
pub struct Stock {
    token: Arc<str>,
    items: Arc<Mutex<Vec<Item>>>,
}

#[derive(Clone, ToJson)]
pub struct Item {
    /// The item's number, for `/api/v1/items/{id}`.
    id: usize,
    name: String,
    left: u32,
}

/// The body of a new item. `Fields` gives its errors their names.
#[derive(Fields)]
struct NewItem {
    /// What the item is called.
    name: String,
    /// How many there are.
    left: u32,
}

/// The routes. The comment on each describes it in the document and to an assistant.
#[corten::routes(state = Stock, api = V1, openapi = Description, caller = Client)]
pub mod v1 {
    /// Everything under it answers JSON, an unknown address too.
    #[route("/api/v1")]
    pub struct V1;

    /// The OpenAPI document of these routes.
    #[route("/api/v1/openapi.json")]
    pub struct Description;

    /// List the items (GET) or add one (POST).
    #[route("/api/v1/items", get = list, post = add,
        tool = "items.add", tool_description = "Add an item.", tool_output = Item)]
    pub struct Items;

    /// Read one item.
    #[route("/api/v1/items/{id}", get = read, tool = "items.read", tool_output = Item)]
    pub struct OneItem {
        /// The item's number.
        pub id: usize,
    }
}

/// The address an assistant connects to.
#[corten::routes(api = Mcp)]
pub mod assistant {
    #[route("/mcp")]
    pub struct Mcp;
}

pub fn app(token: &str) -> App {
    let stock = Stock { token: token.into(), items: Default::default() };
    let tools: Tools<Caller<Client>> = Tools::new("stock", "1.0.0")
        .from_route::<v1::Items>()
        .from_route::<v1::OneItem>();
    App::new(Routes::new()).api(|routes| v1::api(routes, stock.clone())).api(|routes| {
        let tools = tools.route::<Stock>().with_state(stock.clone());
        assistant::api(routes).route::<assistant::Mcp>(tools)
    })
}

/// A client with the token, sent as `Authorization: Bearer <token>`.
#[derive(Clone, Hash)]
pub struct Client;

impl Identify<Stock> for Client {
    async fn identify(parts: &Parts, stock: &Stock) -> Result<Self, Refused> {
        let challenge = Challenge::bearer("stock");
        match bearer(&parts.headers) {
            Some(token) if same(token, &stock.token) => Ok(Client),
            Some(_) => Err(Refused::unauthorized(challenge.param("error", "invalid_token"))),
            None => Err(Refused::unauthorized(challenge)),
        }
    }
}

/// Compares every byte. `==` stops at the first that differs, so the time it takes would tell someone
/// guessing how much of the token is right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// How the document says it.
impl Argument for Client {
    fn describe(operation: &mut Operation<'_>) {
        operation.bearer("The token you were given.");
    }
}

async fn list(State(stock): State<Stock>, _: Caller<Client>) -> JsonResult<Vec<Item>> {
    Ok(Json(stock.items.lock().unwrap().clone()))
}

async fn read(State(stock): State<Stock>, _: Caller<Client>, Params(at): Params<v1::OneItem>) -> JsonResult<Item> {
    let item = stock.items.lock().unwrap().get(at.id).cloned();
    Ok(Json(item.ok_or_else(Error::not_found)?))
}

async fn add(State(stock): State<Stock>, _: Caller<Client>, Json(new): Json<NewItem>) -> JsonResult<Item> {
    let mut errors = Errors::new();
    if new.name.trim().is_empty() {
        errors.add(NewItem::FIELDS.name, "Give the item a name.");
        return Err(errors.into()); // a 422 with `"fields": {"name": ".."}`
    }
    let mut items = stock.items.lock().unwrap();
    let item = Item { id: items.len(), name: new.name, left: new.left };
    items.push(item.clone());
    Ok(Json(item))
}

#[tokio::test]
async fn a_client_and_an_assistant_use_the_same_routes() {
    use corten::http::{Method, header::AUTHORIZATION};
    use serde_json::json;

    let app = app("secret").test();
    assert_eq!(app.get(&v1::Items).await.status(), 401);
    let add = |name| {
        let body = json!({ "name": name, "left": 3 });
        app.call(Method::POST, &v1::Items).header(AUTHORIZATION, "Bearer secret").json(&body)
    };
    assert_eq!(add(" ").await.status(), 422);
    assert_eq!(add("Moss bowl").await.text(), r#"{"id":0,"name":"Moss bowl","left":3}"#);

    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "items.read", "arguments": { "id": 0 } } });
    assert_eq!(app.call(Method::POST, &assistant::Mcp).json(&call).await.status(), 401);
    let told = app.call(Method::POST, &assistant::Mcp).header(AUTHORIZATION, "Bearer secret").json(&call).await;
    assert!(told.text().contains("Moss bowl"), "{}", told.text());
    assert!(app.get(&v1::Description).await.text().contains("/api/v1/items/{id}"));
}
```

This is all of `src/lib.rs`; the `src/views.rs` that `corten new` wrote is not needed. `main` serves
`app(&token)`, with the token from the environment. With more than one client, keep a
hash of each client's token in a table and look up the hash of the one that was sent. A route has
one tool, so `items.add` is the tool of `Items`; for the list as well, add a
[`Tools::read_tool`](../guide/requests-and-forms.md#route-derived-mcp-tools).

What a token may do is a field of `Client`, and a limit for each token goes in `identify`:

```rust,ignore
// In `identify`, when the token is known. `count` is the app's own:
if let Some(wait) = stock.limit.count(client.id, Instant::now()) {
    return Err(Refused::too_many(wait)); // a 429 with `Retry-After`
}

// In `add`, which takes `Caller(client): Caller<Client>`:
if !client.can_add {
    Err(Refused::forbidden().message("This token cannot add items."))?; // a 403
}
```

[examples/auction-room](../../examples/auction-room/src/app.rs) has such a count (`Limit`). A tool
call counts twice: the endpoint asks who is calling, and so does the tool's route. Listing the tools
counts once.

More about each part:

- [JSON-only routes](../guide/app.md#json-only-routes): other sites' browsers (`allow_origin`,
  `allow_any_origin`), a 201 with `Location`, limits, and naming each wrong field of a body (a 422
  names the first).
- [An OpenAPI document](../guide/app.md#an-openapi-document): a copy in the repository that a test
  keeps up to date.
- [Route-derived MCP tools](../guide/requests-and-forms.md#route-derived-mcp-tools).
