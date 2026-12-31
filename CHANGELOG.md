# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.9.0 (2026-12-31)

0.9.0 serves an API on Corten's own server without an `App`. `Router::of(policy)` keeps the host and
same-origin checks, the deadline, the body limit and the JSON failures an app has, and WebSockets and MCP
tools work there too. One handler can be served with nothing around it, or with the checks of
`corten::stage::Floor`. In an app, a page that comes out the same as last time is sent with the bytes it was
compressed to then.

### Upgrading from 0.8

On an earlier release, first read
[Upgrading from 0.7](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.8.0.md#upgrading-from-07).

Set `version = "0.9"` for `corten-run` and every other Corten crate in `Cargo.toml`, and run
`cargo update -p corten-run`, naming the others in the same command (`-p corten-ui`). Install the
matching command with `cargo install corten-cli --version 0.9.0 --locked`, also where a Dockerfile
or CI job pins it, then run `corten check`.

None of the notes below is breaking. One thing changes with no line of yours: in an app that compresses its
answers, each thread that answers holds up to 1 MiB of the pages it sent more than once, one visitor's pages
among them, to send the same bytes to a request that makes the same page. On a server with little memory or
many threads, set `App::repeated_answers(bytes)` lower. `0` holds none, and a `NoStore` page is never held.

### All changes

- `Router::of(policy).api(prices::api)` serves an API with no `App`, on a `Server`: the host and same-origin
  checks, a deadline, a body limit and JSON failures as in an app, and no pages, health paths or access
  log. Its module says `standalone`: `#[corten::routes(api = Prices, standalone)]`
  ([#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)).
- A `Router::of` reads no `HOSTS`, `PROXIES` or `CORTEN_DEV`. `Policy::from_env()` is the default policy
  with the hosts in `HOSTS` and the proxies in `PROXIES`; an `App` still adds them by itself
  ([#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)).
- An extractor of your own that needs nothing an `App` makes implements `corten::stage::Standalone`, so a
  handler of a `standalone` module can take it
  ([#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)).
- `corten::service(handler)` serves one handler on a `corten::Server` with no `App`, and
  `corten::stage::Floor` puts the host and same-origin checks, a panic's `500` and the floor's
  headers around it or any other tower service
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- A WebSocket needs no `App`: a handler of an API's module that says `standalone` may take `Upgrade` and
  answer a `Switch` or a `SwitchOr`, served by `Router::of(policy)` as in an app
  ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
- An API served with no `App` (`Router::of(policy)`) takes an MCP endpoint with `Api::tools`:
  `mcp::api(api).tools::<mcp::Mcp, _>(tools, state)`
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- The guide shows an accept loop of the program's own: a task that accepts and hands connections over a
  channel, whose receiver is the `corten::Listener` the server is given
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- A program that serves an API with `Router::of` and has no `App` no longer holds the code of pages, so its
  binary is smaller: 2.87 MB where it was 3.56 MB for one JSON API, stripped
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
- A page or other tagged answer that comes out the same as before is sent with the bytes it was compressed to last time. Each thread holds up to 1 MiB of them in memory; `App::repeated_answers(bytes)` sets that, and `0` holds none. A `NoStore` answer is never held
  ([#3836 Send a page that comes out the same again with the bytes it was compressed to](https://github.com/corten-run/corten/pull/3836)).
- A page or other body of 1 KiB or more takes less work to tag, so a browser's request for it and its `304` cost less. Tags are still 64 bits and new for each process ([#3587 Fold a long page before its tag's hash reads it](https://github.com/corten-run/corten/pull/3587)).
- Kit `Steps` breaks fewer one-word names in a phone row: a name has half the side padding it had, and neighbouring names keep a visible gap ([#3827 Kit Steps in a row breaks an eight-letter name in two at 320 px since names got inline padding](https://github.com/corten-run/corten/issues/3827)).

## Release archive

- [0.8.0](CHANGELOG.0.8.0.md)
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
