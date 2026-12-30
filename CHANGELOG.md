# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.8.0 (2026-12-30)

0.8.0 lets more of an app be written with Corten's own types. A `Server` takes an `App` or its router and
serves it as `serve` does, WebSockets and tunnels included. A relay gets the request to pass on ready made.
One route can take a sign-in provider's form post from another site, and an API can answer every site. A
caller's lookup can read its route's address, and a handler can take its own route. A JSON API's refusal
names the field that is wrong, and a route's read and write can both be agent tools. In the browser, Back
works before a page has finished loading, and the kit fits phones better.

The breaking notes come first under All changes. The compiler points at most of them, but not
all: read Upgrading from 0.7 before you deploy.

### Upgrading from 0.7

On a release before 0.7, first read
[Upgrading from 0.6](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.0.md#upgrading-from-06).
On 0.7.0 or 0.7.1, also read the notes of
[0.7.1](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.1.md) and
[0.7.2](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.2.md): both are security releases, and
0.7.2 limits how deep a request's value may nest.

Set `version = "0.8"` for `corten-run` and every other Corten crate in `Cargo.toml`, and run
`cargo update -p corten-run`, naming the others in the same command (`-p corten-ui`). Install the
matching command with `cargo install corten-cli --version 0.8.0 --locked`, also where a Dockerfile
or CI job pins it, then run `corten check`.

The repository's own example apps, as they were in 0.7.2, build on 0.8.0 with one line changed, in a test
that asks a router for `Error = Infallible` (below). An app that 0.7.2's `corten new` made, with every kit
component, builds unchanged. These can stop yours from compiling, and the error names the place:

- **A `Router` used as a tower service** has the error `corten::RouterError`, not `Infallible`. Where
  `Infallible` is asked, write `app.router().map_err(std::convert::Infallible::from)`, with
  `tower::ServiceExt` in scope. A tower layer of your own that asks the same of the service inside it goes into `App::layer` as
  `tower::ServiceBuilder::new().layer(Own).map_err(std::convert::Infallible::from)`. A service around a
  router needs the first form before a `Server` takes it.
- **`CONNECT` tunnels.** `corten::upgrade::tunnel` is gone. The handler is `Clone` and takes an
  `upgrade::Connect`, then readers of the request, and `App::connect` takes their state. `connect(|mut req| async move { tunnel(&mut req, run) })` is
  `connect(|connect: Connect| async move { connect.tunnel(run) }, ())`, and a named handler returns
  `corten::Result<Switch>`.
- **Component lifetimes.** `Label<'a>` for a component with two borrowed parameters is `Label<'a, 'a>`. A body
  that joins two borrowed parameters needs a named lifetime.
- **`Params` of a route that owns its fields** is the route: remove an `impl From` between the two, and
  clone a field of a route that implements `Drop`.
- **Links as handler arguments:** delete a hand-written `Arg<ts::String>` for a type that is an `Href`.
- **Typed refs:** where a component's prop has the type of another component's exported ref
  (`Ref<.., true>`), pass that component's typed ref, `OwnerRefs.row()`.
- **Route handlers named through `Self`:** name the type, `get = Shop::show`.
- **Message keys** named after a method of the type (`default`, `clone`, `for_locale`): rename the key, or
  put it in a group.
- **Names of a form's group or row:** `AddressGroupFields` is `corten::form::Names<Address, Group>`, and
  `RuleRowFields<'a>` is `Names<Rule, Row<'a>>`. The form's own `OrderFields` is `Names<Order>`, a group in a
  row `AddressRowGroupFields<'k>` is `Names<Address, RowGroup<'k>>`, and a row of a row
  `ConditionRowFields<'a, Row<'a>>` is `Names<Condition, Row<'a, Row<'a>>>`.
- **A stylesheet class named `.none`, `.some`, `.ok` or `.err`** no longer compiles, since its constant
  hid Rust's own name in the component. Rename the class.

The compiler does not point at these:

- **Doc comments become public.** The comments on a route's path and query fields go into the API's
  OpenAPI document, and those of a `#[route(query)]` set into its MCP tool and its TypeScript too. Read
  yours before you deploy; write one that is not for clients with `//`. A kept `openapi.json` or `app.d.ts`
  that gains a comment is rewritten once.
- **`value={flag}`** writes `true` or `false`. A custom element that treats `value` as present or absent
  always gets it.
- **A `Server` given `app.router()`** serves it as `serve` serves an app: a request at the stop has its
  route's deadline, not the server's grace, finishing work is waited for, its live streams end at the
  stop, and a request with a bad `Host` reaches your `App::layer`. The `map_err` form above keeps the old way.
- **Upgrades on a `Server`.** A Corten router there, alone or inside a tower service, switches protocols
  where it answered `400`, and the socket counts against `Server::max_connections`. To keep refusing,
  remove `Upgrade` from the request.
- **A `101` your handler writes itself** is an empty `500` that closes. Answer through `Upgrade` to switch.
- **A `CONNECT` target that middleware removed** is a `400`.
- **Work after a switch or a `CONNECT` tunnel.** The callback's `Signal` also aborts when the future that
  serves its connection is dropped while the process goes on. Work meant to outlive that waits on a stop
  of your own.
- **Native feed clients.** Update them with the server: a row with a `Box<RawValue>`, a map with number or
  boolean keys, or a `u128` now reaches them, and a clustered feed reloads on a patch it cannot read.
- **Error pages and `ClientIp`.** Behind a trusted proxy an error page gets the visitor's address, where it
  got the proxy's. A middleware's correction of `X-Forwarded-For` does not reach it, so do not
  limit, block or log by the address there: correct the header in the proxy or in an `App::layer`.
- **A layout that draws from `ClientIp`.** The address is no longer in the page's key, so a link can leave the
  layout, and what it drew from the address, on screen. Mark such an element `page`.
- **Open files.** On Linux, serving raises the process's soft limit on open files to its hard limit. If
  you relied on the lower one to bound connections, set `max_connections` on the `App` or the `Server`. Programs
  the app starts inherit the raised limit, and one that calls `select` needs the low one back
  ([Deploy](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md)).
- **Refused API input.** A JSON body with a value of the wrong type (422), and a path or query value that
  does not parse (400), now name the field and what was expected in `fields`. Update tests that compare
  the whole body.
- **Offline.** In an app with a `Pwa`, a link to a `Public` page can show the browser's copy, not the
  offline page.
- **An app inside another app.** Its middleware and error page no longer see the outer route's
  `MatchedPath` for a URL the inner app has no route for.
- **`live_watch` streams** end when the client closes its side, not about 30 seconds later.
- **Scripts on an `Api::allow_origin` site** can read four more response headers, among them `Location` and
  `Retry-After`.
- **The kit.** Copies in your app do not change by themselves. `corten ui diff` shows what changed, and
  `corten ui add --merge <name>` takes it and keeps your edits. The new outline controls have no fill: over
  a picture, give one a background.

Worth checking on any version, since the guides said otherwise before:

- **`Identify` that counts requests.** If yours skips a request marked `ToolCall`, stop skipping it, or
  calls to a route's MCP tool go uncounted.
- **nginx in front of several names.** Use `$scheme://$http_host$request_uri` as the cache key, not `$host`,
  if you copied the deploy guide's.

### All changes

- **Breaking:** a `Router`'s error as a tower service is `corten::RouterError`, which has no value, where it was `Infallible`. Before: `other_server(app.router())` where `Error = Infallible` is asked. After: `other_server(app.router().map_err(std::convert::Infallible::from))` ([An app or its router on a Server](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#an-app-or-its-router-on-a-server), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a tower layer of your own that asks the service inside it for `Error = Infallible` no longer fits `App::layer`, since the router's error is `corten::RouterError`. Before: `app.layer(Own)`. After: `app.layer(tower::ServiceBuilder::new().layer(Own).map_err(std::convert::Infallible::from))` ([An app or its router on a Server](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#an-app-or-its-router-on-a-server), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a `Server` no longer takes a service around a router, whose error is now the router's. Before: `server.serve_on(listeners, around(app.router()), stop)`. After: `around(app.router().map_err(std::convert::Infallible::from))`, as before, or the layer on the app (`app.layer(x)`) and the app given to the server ([Both ways](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#an-app-or-its-router-on-a-server), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a `Server` given `app.router()` serves it as `serve` serves an app. Before: a request at the stop had the server's grace, and finishing work was not waited for. After: the request has its deadline, and the work is. The old way: `app.router().map_err(std::convert::Infallible::from)` ([Every difference](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#an-app-or-its-router-on-a-server), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a Corten router on a `Server`, given as it is or inside a tower service, switches protocols. Before: a route that takes `Upgrade` answered `400`. After: it switches as under `serve`, and its socket counts against `Server::max_connections`. The old way: remove `Upgrade` from the request ([Serve without an app](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#serve-without-an-app), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** the only `101` an app sends is a committed switch. Before: a handler's own `101` to a request that asked for no switch was sent as written. After: it is an empty `500` that closes, as it was where the request asked. To switch, answer through `Upgrade` ([WebSockets and relays](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#websockets-and-relays), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a tunnel's handler, now `Clone`, takes an `upgrade::Connect`, then readers of the request; `App::connect` takes their state. Before: `connect(|mut req| async move { tunnel(&mut req, run) })`. After: `connect(|connect: Connect| async move { connect.tunnel(run) }, ())`. A target middleware removed is now a `400` ([CONNECT tunnels](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connect-tunnels), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a switch's or `CONNECT` tunnel's callback `Signal` now aborts (`Abort::Shutdown`)
  when the serving future that accepted its connection is dropped while the process goes on,
  not only at process shutdown. Work meant to go on waits on a stop of the app's own, such as
  a `watch` set after `corten::shutdown_signal()` ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- **Breaking:** a `#[component]` has a lifetime for each parameter that borrows without naming one, so a function can give it two borrowed arguments. `Label<'a>` for `fn Label(text: &str, title: &str)` is now `Label<'a, 'a>`. A body that joins two parameters (`&RefCell<Vec<&str>>` and `&Row`) and some `fn(..)` pointers need a named lifetime too ([#3662 Give each borrowed component parameter its own lifetime](https://github.com/corten-run/corten/pull/3662)).
- **Breaking:** `Params` of a route that owns its fields is the route itself, so a handler can clone it, link to it
  and redirect to it with one field changed. Remove an `impl From` between the two and a trait implemented for
  both, and clone a field of a route that implements `Drop` instead of moving it out
  ([#3661 Hand a handler its own route struct through Params](https://github.com/corten-run/corten/pull/3661)).
- **Breaking:** A component can write a link of its own type parameter (`to: impl Href`) in `href={..}`, and a handler's
  `string` takes any `Href`, not only a typed route. Delete a hand-written `Arg<ts::String>` for a type that is an
  `Href`: Corten has it now
  ([#3658 Take a generic link in an attribute and a link as a handler argument](https://github.com/corten-run/corten/pull/3658)).
- **Breaking:** A ref declared with its type, `let row: Ref<el::HTMLLIElement> = refs();`, fits a child's `Ref<..>` prop of that type.
  A prop typed as the exported ref (`Ref<.., true>`) takes it from the bundle, `OwnerRefs.row()`, not by the owner's own name
  ([#3660 Let a component pass its typed ref to a child's prop](https://github.com/corten-run/corten/pull/3660)).
- **Breaking:** `value={flag}` writes `true` or `false`, the word a form's `bool` field reads, and a view reads
  and writes that word. A custom element that treats `value` as present or absent now always gets it
  ([#3630 Write a bool in value as the word a form reads](https://github.com/corten-run/corten/pull/3630)).
- **Breaking:** A route's handler named through `Self` (`get = Self::show`) is refused: name its type (`get = Shop::show`).
  Where a trait gave every type a handler of that name, such a route compiled and served another type's handler, so an app
  that has one stops compiling ([#3756 Refuse Self as a route's handler, and test four rules no test failed without](https://github.com/corten-run/corten/pull/3756)).
- **Breaking:** `messages!` refuses a key named after a method its type already has, such as `default`, `clone` or `for_locale`, which broke that method where it was called. Rename the key, or put it in a group ([#3719 messages! lets a catalog key named signed_money, for_locale, default or clone through its reserved-name check: the first fails on a duplicate method, the others compile and break Msg::for_locale(..), Msg::default() and t.clone() where they are called](https://github.com/corten-run/corten/issues/3719)).
- **Breaking:** `#[derive(Fields)]` no longer writes types such as `AddressGroupFields` beside the form, so `Order` and `OrderRow` can be forms in one module. Write `corten::form::Names<Address, Group>`, and `Names<Rule, Row<'a>>` for `RuleRowFields<'a>` ([#3781 Two forms named Order and OrderRow in one module do not compile: Fields gives both a struct OrderRowFields](https://github.com/corten-run/corten/issues/3781)).
- **Breaking:** a component's stylesheet with a class named `.none`, `.some`, `.ok` or `.err` does not compile, and the error names it. The class hid Rust's own `None` there, so a `match` failed without saying why. Rename it, to `.is-none` for one ([#3783 A stylesheet rule named `.none` hides the `None` of Rust in its component, and the error does not name the stylesheet](https://github.com/corten-run/corten/issues/3783)).
- A `Server` takes an `App` (`corten::Serve`): `app.server().serve_on(listeners, app, stop)` is `serve_on` with a stop of your own, with the app's tasks, switches and tunnels; live and feed streams end at that stop. A setting the app names and the server has otherwise stops it at startup ([An app or its router on a Server](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#an-app-or-its-router-on-a-server), [#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- On Linux, serving an `App` or a `Server` raises the process's soft limit on open files to its hard limit, so an
  app in a default container no longer stops at about 1,000 connections. Set `App::max_connections` if you relied on that
  ([#3743 serve keeps the soft open-file limit it was started with, so an app in a default container stops accepting at about 1,000 connections](https://github.com/corten-run/corten/issues/3743)).
- With `App::per_core()`, connections waiting in a listener you supplied stay there at shutdown for the next process. A stopping server could still take some and close them unanswered ([#3768 A connection queued at shutdown is now and then gone from a per-core listener](https://github.com/corten-run/corten/issues/3768)).
- A sign-in provider's form post (OAuth `form_post`, SAML) from any site can now reach one route, `post = returned, without(same_origin)`. Its handler cannot read who is asking, and the app must make the three checks the guide shows ([#3673 A route cannot take a form post from another site whose origin is not known in advance (sign-in form_post, SAML), nor can an API allow every origin](https://github.com/corten-run/corten/issues/3673)).
- `Api::allow_any_origin()` lets every site's pages call an API's routes. A write with cookies from another site is still refused, no answer allows credentials, and a route that says `without(allowed_origins)` refuses every other site's writes ([#3673 A route cannot take a form post from another site whose origin is not known in advance (sign-in form_post, SAML), nor can an API allow every origin](https://github.com/corten-run/corten/issues/3673)).
- A route that writes or reads a body can now name the stages it goes without, as in `post = save, without(compression)`; one that reads a body must keep `deadline` ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- A route's handler may be called `state` or `routes`: `#[corten::routes]` took those names for its own, so such a handler did not compile, or the module's state served in its place ([#3685 Let a write or a body reader name the stages its route goes without](https://github.com/corten-run/corten/pull/3685)).
- In an app with no middleware of its own, the first area's or API's middleware a request meets takes no box: one allocation fewer, except with `without(same_origin)` or an area looked up by path (an unknown URL) ([Your own middleware](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#your-own-middleware), [#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- `RelayRequest` is the request a relay passes on: headers without the connection's own and the `X-Forwarded-*`
  lines a visitor can write, the host, the visitor's address (the answer is not made private) and the body, held to
  the route's limit. It always has `Origin` and the `Sec-Fetch-*` headers, so the server behind the relay can tell
  where a write came from ([Relays](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#relays),
  [#3763 Give a relay the request to pass on, without the lines that must not go on](https://github.com/corten-run/corten/pull/3763)).
- A relay can pass on writes from other sites to a server that checks them itself:
  `any = relay, unchecked_origin`. Without that server's own check any site can write to it as the
  visitor: read the guide first. With the word, an app does not start where two of its routes
  have paths in common once case is ignored
  ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it),
  [#3797 Let a relay leave the cross-site write check to the server behind it](https://github.com/corten-run/corten/pull/3797)).
- A caller can depend on its route's address: `Params::<url::Team>::of(parts)` in
  `Identify` reads `{team}` on `/t/{team}` and every route under it. `Refused::not_found()` answers a
  private team as a missing one, a 404
  ([#3633 A caller cannot read its route's address through a type, and a refusal cannot say "not found"](https://github.com/corten-run/corten/issues/3633)).
- A write that takes `ClientIp` and answers with its own page is drawn, not replaced by a reload: the address is out of the page's key, and the answer is still private. Mark a layout element that draws from the address `page` ([#3810 A write that reads ClientIp and answers with its own page is reloaded instead of drawn, because the address keys the layout and the page it came from never read it](https://github.com/corten-run/corten/issues/3810)).
- An error page that takes `ClientIp` gets the visitor's address behind a trusted proxy, where it got the proxy's, and the address a test's `peer` or the app's own connection loop gave, where it got none ([#3813 An error page that reads ClientIp behind a trusted proxy gets the proxy's address, because its request keeps neither X-Forwarded-For nor the address already found](https://github.com/corten-run/corten/issues/3813)).
- An app that another app's handler passes a request to answers a URL it has no route for as it does when asked itself: its middleware and error page no longer see the outer route's `MatchedPath` ([#3644 An inner app's unknown URL keeps the outer route's MatchedPath, so its 404 page is drawn for the outer address](https://github.com/corten-run/corten/issues/3644)).
- Upgrading publishes the doc comments of a route's path and query fields: in its API's OpenAPI document, and a
  `#[route(query)]` set's in the route's MCP tool and its TypeScript. Write a comment that is not for clients with `//`. A kept
  `openapi.json` or `app.d.ts` that gains a comment is rewritten once ([#3654 Describe path and query parameters in OpenAPI documents and route tools](https://github.com/corten-run/corten/pull/3654)).
- A JSON body that does not fit its type names the field's path (`lines[7].qty`) in the 422's Problem Details `fields` ([#3635 JSON that does not fit its type does not name its field in "fields"](https://github.com/corten-run/corten/issues/3635)).
- The JSON 400 for a path or query parameter that does not fit names it in `fields`, with what was expected. An
  answer a middleware writes over a refusal, by its text or status, has none of the refusal's `fields`, a JSON
  body's included
  ([#3663 Name the path or query parameter a JSON 400 refuses in its fields](https://github.com/corten-run/corten/pull/3663)).
- An API's other routes modules add to its OpenAPI document by naming its route's path,
  `openapi = crate::api::ApiDoc`, and a schema given to `Operation::response_body` can use `#/$defs`
  ([#3628 Remove traps app builders met in APIs, tools and error messages](https://github.com/corten-run/corten/pull/3628)).
- A script on a site `Api::allow_origin` names can read an answer's `Location`, `Retry-After`,
  `WWW-Authenticate` and `Content-Disposition`
  ([#3628 Remove traps app builders met in APIs, tools and error messages](https://github.com/corten-run/corten/pull/3628)).
- A route with a `get` and a write can expose both as MCP tools with `tool(get)` and `tool`; `Tools::from_route` adds both ([#3632 A route with a read and a write cannot offer its read as an MCP tool](https://github.com/corten-run/corten/issues/3632)).
- An MCP tool made from a route's write no longer refuses to compile because an optional query field, such as a list's `name` filter, has the name of a body field ([#3643 A write's MCP tool refuses an optional query field with a body field's name, though the tool leaves that field out](https://github.com/corten-run/corten/issues/3643)).
- `?` turns a `corten::Error` into a `ToolError` in an agent tool, by its status (a 401 is `Forbidden`,
  with no challenge, which a route's own tool can answer), and `Href` is in the prelude
  ([#3628 Remove traps app builders met in APIs, tools and error messages](https://github.com/corten-run/corten/pull/3628)).
- An MCP endpoint answers `tools/list` with less work: the list is written once, when the endpoint is made, and the answer is the same ([#3692 Write tools/list once, when the MCP endpoint is made](https://github.com/corten-run/corten/pull/3692)).
- A count of each client's requests kept in a caller's lookup (`Identify`) must count a route tool's call, never skip it by its `ToolCall` mark; the guide and `ToolCall`'s documentation now say so ([#3693 Say how a count kept in a caller's lookup meets a route tool's call](https://github.com/corten-run/corten/pull/3693)).
- A `corten::live_watch` stream ends as soon as its client closes its side, not about 30 seconds later. `LiveResponse::ends_with_client()` asks the same for a `corten::live` stream that never ends by itself ([#3739 A live_watch stream stays open about 30 seconds after its client closes, and LiveResponse has no way to mark it as ending with its client](https://github.com/corten-run/corten/issues/3739)).
- `Body::ends_with_client()` marks an open stream, such as a relayed event stream, that Corten drops as soon as its client closes, and with it the upstream request ([#3699 A relayed event stream keeps its upstream request open for up to a minute after the client closes, and an app cannot say that the stream ends with its client](https://github.com/corten-run/corten/issues/3699)).
- Sending an update on a live feed takes the server less processor time, most of all with many
  cores, because open streams no longer wait on each other to set a timer for each update. What
  clients receive is the same
  ([#3605 Drogon delivers live updates about 1 ms sooner and with 8% less CPU than Corten at 1,000 clients](https://github.com/corten-run/corten/issues/3605)).
- A feed row with a `Box<RawValue>`, a map with number or boolean keys, or a `u128` now reaches followers and `Replica`, not browsers alone. A clustered feed reloads on a patch it cannot read, where it skipped it. Update native clients too ([#3771 corten-protocol cannot read back a feed patch whose row holds a RawValue, so Replica clients and every follower refuse a feed the server writes and streams](https://github.com/corten-run/corten/issues/3771)).
- `corten::feed::Limiter::new(0)`, which refuses every stream, no longer keeps an entry for each key it refused,
  so refusals no longer grow its memory
  ([#3791 Keep no entry for a key that a limiter of 0 refused](https://github.com/corten-run/corten/pull/3791)).
- A test can read a live stream an event at a time with the app's own test client, `app.get(&route).stream()`, in place of a hand-written reader and a second app ([#3631 The test client cannot read a live stream](https://github.com/corten-run/corten/issues/3631)).
- **Fix Back and forward pressed before a page has finished loading:** the address changed but the page on screen stayed. Back to a page of another layout, and from a page without the runtime, is fixed too ([#3711 Back pressed before a page's load event changes the address but leaves the old page on screen, because the runtime skips a same-document traversal until load](https://github.com/corten-run/corten/issues/3711)).
- Back to a page holding an answer nothing may keep (`NoStore`) opens it where it was left, with the
  link followed in view. It opened at the top, with the focus far below
  ([app guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md),
  [#3794 Open the page Back asked for, and where it was left, when the browser had kept the document](https://github.com/corten-run/corten/pull/3794)).
- In Firefox, going back two pages at once (the Back button's list, `history.go(-2)`) to pages the
  runtime drew shows the page asked for, loaded again. It could show the one after it
  ([requests and forms](https://github.com/corten-run/corten/blob/main/docs/guide/requests-and-forms.md),
  [#3794 Open the page Back asked for, and where it was left, when the browser had kept the document](https://github.com/corten-run/corten/pull/3794)).
- In an app with a `Pwa`, a link followed offline to a `Public` page shows the copy the browser's cache may still use, where
  it showed the offline page before. After a write the runtime sent in that tab it still shows the offline page
  ([#3717 Load the page Back goes to when the page on screen cannot draw it](https://github.com/corten-run/corten/pull/3717)).
- Buttons that open or close a dialog or popover with `command` and `commandfor` now also work in browsers without Invoker Commands (before Chrome and Edge 135, Firefox 144 and Safari 26.2). [#3677 A dialog button with command="show-modal" does nothing in a browser without Invoker Commands, and the runtime has no fallback](https://github.com/corten-run/corten/issues/3677)
- `corten dev` warns in the browser console when an element is added to the page with an id another one has, such as a row `view::Append` adds to a list that shows it already ([#3636 view::Append adds a row the page already shows, with no warning under corten dev](https://github.com/corten-run/corten/issues/3636)).
- `i18n::TimeOfDay` is a time with no date or zone, such as opening hours: `t.time` writes it in the reader's locale and `Entry<TimeOfDay>` reads `<input type="time">`. `Day::weekday()` gives a day's weekday and `WeekdayStyle` writes it ([#3634 A time of day cannot be written without its zone, and Day has no weekday](https://github.com/corten-run/corten/issues/3634)).
- `Errors::add`, `add_form` and `refuse` take a catalog message with arguments as it is,
  `errors.add(f.copies, t.copies_from_to(1, 3))`, as the forms guide always wrote it: it no longer
  needs `.to_string()`
  ([#3706 Take a catalog message as a form's message](https://github.com/corten-run/corten/pull/3706)).
- `#[derive(Fields)]`, `#[derive(UrlValue)]`, `#[derive(FromJson)]` and `#[derive(ToJson)]` compile where a type, module, constant
  or lifetime of the app's has a name the generated code used, such as `const FIELDS` in a field's `[u8; FIELDS]` or the
  lifetime of `struct Search<'k>`, and so does a script's `@typedef` named `A0`
  ([#3780 Let a derived item use a type, constant or lifetime the macros had names for](https://github.com/corten-run/corten/pull/3780)).
- A component's build reports every class that is not in its stylesheet, each at its own place, and checks the rest of its
  `html!` in the same build. Before, it stopped at the first one
  ([#3702 Report every wrong class in one build, and point at the ref of a list drawn empty](https://github.com/corten-run/corten/pull/3702)).
- A list the server draws empty, for a handler that takes `Holds<Row, El>`, is told to keep its loop of `<Row .. />`, at
  its `ref={..}` or at the handler call. Before, the error covered the whole `html!`
  ([#3702 Report every wrong class in one build, and point at the ref of a list drawn empty](https://github.com/corten-run/corten/pull/3702)).
- A `#[corten::routes]` module with an error no longer has every link to its routes reported too; a post
  named with a Rust keyword and an expression in a `match` arm's braces are told what is wrong
  ([#3628 Remove traps app builders met in APIs, tools and error messages](https://github.com/corten-run/corten/pull/3628)).
- **Kit `Tabs` and `Segmented` wrap onto another line** when their choices do not fit on one, so a phone's page no longer scrolls sideways; run `corten ui add --merge tabs segmented` to get the update ([#3716 Kit Tabs neither wrap nor scroll on a phone, so the last tabs stand past the screen's edge and the whole page scrolls sideways](https://github.com/corten-run/corten/issues/3716)).
- `StepsLayout::Row` now keeps phone-sized workflow steps in equal columns with aligned marks and connectors and a space between names; run `corten ui add --merge steps` to get the update ([#3696 Kit Steps in a row wraps by name length on a phone, so marks do not line up and each line ends in a loose connector](https://github.com/corten-run/corten/issues/3696)).
- **A stacked kit `Table` draws a "select all" checkbox in its head on a phone**, where keyboard focus landed on a clipped one; of the headers, only those with something to use are drawn. Run `corten ui add --merge table` to get the update ([#3730 A stacked kit Table hides a select-all checkbox in its head on a phone, but keyboard focus still lands on it](https://github.com/corten-run/corten/issues/3730)).
- The kit's outline button, select, combobox, menu button, stepper buttons, unchecked checkbox and radio, current page
  and step number have no fill, so on a card they show the card's color, not the page's. `corten ui diff` shows the
  change to a copy; over a picture, give a control a background
  ([#3688 An outline Button paints the page background, so on a Card with its own color it looks like a hole](https://github.com/corten-run/corten/issues/3688)).
- Kit hover looks now apply only on devices that can hover, so touch taps do not leave buttons and
  choices looking pressed ([#3670 Kit hover styles stay on after a tap on a touch screen, because no kit stylesheet asks for (hover: hover)](https://github.com/corten-run/corten/issues/3670)).
- The kit's `Select` draws the kit's chevron in place of the browser's solid arrow, and a choice wider
  than the control stays inside it ([#3733 Kit Select leaves ::picker-icon at the browser's default, so its arrow is a solid ▼ glyph beside native selects' chevrons](https://github.com/corten-run/corten/issues/3733)).
- If you copied the example Site's deployment, take OpenTofu 1.13.13 or newer, a security release, and lock the
  DigitalOcean provider at 2.115.0 or newer, which masks secret fields in its debug logs
  ([#3615 The Site machine workflow installs OpenTofu 1.13.12 while 1.13.13 fixes GHSA-3mc8-9hxh-qf8w, a symlink bypass of the module-installation advisory 1.13.12 fixed](https://github.com/corten-run/corten/issues/3615),
  [#3724 The Site machine's DigitalOcean provider lock is 2.113.0 while 2.114.0 is past the wait and 2.115.0, which redacts secrets from debug logs, clears it on 2026-12-26](https://github.com/corten-run/corten/issues/3724)).
- The deploy guide's nginx cache key has the name the app is sent, `$scheme://$http_host$request_uri`. With
  the former `$host`, a cache of pages under several names could give one name's page to another's
  ([#3705 Show a site for each customer's domain, and five more things app builders could not find in the guides](https://github.com/corten-run/corten/pull/3705)).
- The guide says to turn off SQLx 0.8's idle and lifetime limits on a pool, also one given to
  `corten-cluster`: the pool's sweep for them can spin a server thread until a restart
  ([#1673 SQLx 0.8.6 can spin a listings-feed worker in pool maintenance](https://github.com/corten-run/corten/issues/1673)).
- The guides show how to choose rustls's cryptography where an app builds both `ring` and
  `aws_lc_rs`: without it, `corten-cluster` over TLS, or the old client certificate sample,
  panics at start. That sample no longer makes calls rustls deprecates
  ([#3682 Name rustls's crypto provider in the TLS guides, so an app that builds two does not panic](https://github.com/corten-run/corten/pull/3682)).
- The guide says when to choose `App::per_core()`: with one CPU, or with 16 or more, where no handler blocks a
  thread. It gives what the setting gains on each size of server, and what to do on 24 or more CPUs without it
  ([one event loop per core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core),
  [#3690 Say when to choose per_core(), and what the default runtime loses to it](https://github.com/corten-run/corten/pull/3690),
  [#3689 On 24 CPUs Corten's default runtime leaves more CPUs idle than a hyper server on the same shared runtime, and serves 22% less at 512 connections](https://github.com/corten-run/corten/issues/3689),
  [#1447 Benchmark: measure and report application scaling at 1, 2, 4 and 8 vCPUs](https://github.com/corten-run/corten/issues/1447)).
- New short start pages, each one small app with its test: a list and a form, sign-in, pages for
  members, a JSON API with MCP tools, and a live page
  ([#3625 Add short start pages, each one small app with a test](https://github.com/corten-run/corten/pull/3625)).
- The forms guide has a search as you type, a button that adds a row without emptying the files already
  chosen, and how to match a row's file to its row. Its `address` handler, for a filter that redraws one
  part, no longer cancels a link the visitor followed meanwhile: copy the new one, and its `signal`, if you use it
  ([#3656 Add the form recipes app authors worked out for themselves](https://github.com/corten-run/corten/pull/3656)).
- The guides show a site for each customer's own domain, a filter that redraws one part and keeps the address with
  it, a deadline of its own for an upload under a locale, a refusal for a token that lacks a scope, a page in a
  right-to-left language, and which request headers an error page can read
  ([#3705 Show a site for each customer's domain, and five more things app builders could not find in the guides](https://github.com/corten-run/corten/pull/3705),
  [#1406 A GET data-patch form redraws the page's part for a new address but leaves the old address, so a filter is lost on reload and the page's other links keep the old one](https://github.com/corten-run/corten/issues/1406)).
- The guides say how to link a page to its other languages, limit a token and give it a scope, name each
  wrong field of a JSON body, keep a cookie from making public pages private, check readiness and send
  lists and maps in a test
  ([#3655 Say in the guides what app authors had to find out](https://github.com/corten-run/corten/pull/3655)).
- The guides explain the compiler's "moved" and "borrowed" errors about `html!`, show a request id on the error page
  and a chat that sends only new messages, and are corrected where they were wrong or left something out. The detail
  of how their figures were measured is now in `docs/performance.md`
  ([#3624 Correct the guides where app builders guessed wrong](https://github.com/corten-run/corten/pull/3624),
  [#3653 Correct three things the guides said wrong](https://github.com/corten-run/corten/pull/3653),
  [#3775 Correct small errors and gaps in the guides and the watchlist example](https://github.com/corten-run/corten/pull/3775),
  [#3782 Move the guides' measurement detail to the performance page](https://github.com/corten-run/corten/pull/3782)).
- The ui-gallery example has a list people put in order, by dragging or with buttons: quick moves are all kept,
  and an order someone else saved is not overwritten
  ([#3659 Show a list people put in order in the ui-gallery](https://github.com/corten-run/corten/pull/3659)).

## Release archive

- [0.7.2](CHANGELOG.0.7.2.md)
- [0.7.1](CHANGELOG.0.7.1.md)
- [0.7.0](CHANGELOG.0.7.0.md)
- [0.6.1](CHANGELOG.0.6.1.md)
- [0.6.0](CHANGELOG.0.6.0.md)
- [0.5.0](CHANGELOG.0.5.0.md)
- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
