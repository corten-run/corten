# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.7.1 (2026-12-26)

0.7.1 is a security release: 0.7.0 with the fixes for
[GHSA-jw9f-f8c7-g9pv A live stream in the layout could stay connected as the previous visitor after a sign-out](https://github.com/corten-run/corten/security/advisories/GHSA-jw9f-f8c7-g9pv),
[GHSA-48pw-whx2-5f94 Back could show a no-store page again after a sign-out](https://github.com/corten-run/corten/security/advisories/GHSA-48pw-whx2-5f94),
[GHSA-vqmm-c335-43c4 A 304 answer could add one visitor's cookie to a shared cache's copy of a public page](https://github.com/corten-run/corten/security/advisories/GHSA-vqmm-c335-43c4),
[GHSA-5f47-8hpw-438m Deployments that share a NATS account could act on each other's live feeds](https://github.com/corten-run/corten/security/advisories/GHSA-5f47-8hpw-438m) and
[GHSA-273r-f7c6-pwrx The offline page a service worker keeps could name the visitor who was signed in](https://github.com/corten-run/corten/security/advisories/GHSA-273r-f7c6-pwrx),
plus other fixes and no API change. Versions 0.2.0 to 0.7.0 are affected. On a release before 0.7.0,
first set the version of every Corten crate in `Cargo.toml` to `0.7.1` and read
[Upgrading from 0.6](https://github.com/corten-run/corten/blob/main/CHANGELOG.0.7.0.md#upgrading-from-06):
`cargo update` alone does not leave your minor version. Then run `cargo update -p corten-run`, naming
every other Corten crate your app depends on in the same command (`-p corten-ui`), and rebuild and
redeploy every instance. Purge shared caches that hold your pages once after the update, since tags
change. The notes on signing in and out, the offline page, `corten-cluster`, a `304` of your own, a
WebSocket route that says `without(allowed_origins)`, and a `Route` or `Href` written by hand each say
what an app may have to change. A patch that sets a cookie, and a full page load whose layout reads data,
take more work than in 0.7.0. The runtime is 20.1 KB gzip, from 18.5 KB.

- Deployments of `corten-cluster` that share a NATS stream no longer apply each other's patches or drop
  each other's as duplicates once both run this release. An instance warns when another's patch is for a
  feed it serves; no warning does not prove the stream is yours alone. Give each deployment its own NATS
  account, or its own `stream` (a new name) and its own `subject_prefix`, both. All instances on one
  database must use the same two, so stop them all to change these. Allow 152 bytes, not 135, beside the
  feed key in `MaxMsgSize`
  ([Live data](https://github.com/corten-run/corten/blob/main/docs/guide/live-data.md#cluster-deployments)).

- `corten-cluster`'s relay now holds a lock in its Postgres session, and needs Postgres 13 or later. Give
  `Cluster::start` a pool that connects to Postgres directly or through a pooler in session mode, not
  transaction mode. After restoring the database in place, or a failover that lost commits, restart the
  instances.

- An error page keeps every `Set-Cookie` of the failure it replaces beside its own, so a middleware's
  cookie is no longer lost when the page also shows a redirect's notice.

- A line break inside a feed row's raw JSON (`Box<RawValue>`) no longer cuts the patch: it leaves out the
  line breaks between that JSON's tokens, so every browser on a feed of one process gets the row whole. A
  follower (`Feed::follow`, `corten-cluster`) still refuses such a row.

- Back now returns focus to the link you followed when the browser loads the page in full again, as it does for a link followed before the page finished loading. For this the runtime keeps the address of each link followed with the focus on it, in `<main>` or not, and its place among the links of `<main>`, in the tab's session storage, under `corten-followed` ([#3613 Back loses keyboard focus when the link was followed before the page finished loading](https://github.com/corten-run/corten/issues/3613)).

- A kept page has a copy for each locale a middleware chose with `Req::set_locale`, so a visitor gets it
  in the locale chosen for them, not the one chosen for whoever asked first.

- A kept page given because its handler panicked or passed its deadline goes out `private, no-store`,
  whatever caching headers a middleware writes on it.

- Where the layout has a `<corten-live>`, or any `on:connect` of the app's own, stream or not, the
  page after a form that changed a cookie (a sign-out, a theme) loads in full, for a new stream. So
  does one after a write whose layout reads find someone else. An app that gives the session a new value
  on every write gets a full load after each one
  ([Views: The document](https://github.com/corten-run/corten/blob/main/docs/guide/views.md#the-document)).

- Answer a sign-in or a sign-out with `req.redirect`: after a patch, the write's own page or a `204`, the
  last visitor's stream goes on until the next navigation. Have it change a cookie too. One that changes
  none, such as a session ended on the server, is found only by the page a write leads to, that one or a
  later one, and only if a layout read looks up the caller whose stream the layout holds. Sign out with a
  `data-patch` `POST` form: a link that signs out, or a script's own `fetch`, is not seen, and after a form
  the browser sends itself Back can still show pages as they were left.

- A `Route` or `Href` written by hand writes its URL plain and may leave `html` unread: Corten escapes it
  wherever a page holds it, so a `&` or a quote in it is written as `&amp;` or `&quot;`, as in any other
  attribute. A type that writes its URL escaped even with `html` false is now escaped again: write it plain.

- Back and forward now ask the server for a page that holds a `NoStore` answer the runtime drew (a followed link's page, a patch, a part), and for each page drawn before a `data-patch` form changed a cookie, or may have; before, the browser could show it as it was left. What was typed on such a page is gone, and so is its scroll place when the page loads in full. A `NoStore` page the browser loaded in full is not covered: Chromium may show it again until a cookie of the site changes, so have a sign-out change one ([App](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#caching), [Views](https://github.com/corten-run/corten/blob/main/docs/guide/views.md#the-document)).

- Once a `data-patch` form changed a cookie, or may have, or the page after a write names someone else, the runtime stores `corten-asker`: in local storage the write's time with a random part, and in the tab's session storage the same with the addresses of the pages drawn since. Before that it does not write this key ([Views](https://github.com/corten-run/corten/blob/main/docs/guide/views.md#the-document)).

- On the PWA's offline page (`Failure::Offline`) a `Caller` lookup finds no one, whoever a middleware found:
  `Identify::identify` gets a request without headers or extensions, the page's request has no `Cookie` or
  `Authorization`, and no layout read is drawn. A page that cannot be drawn there is no longer sent as a 200.

- Take `Option<Caller<..>>` in the offline page and its layout. With a `Caller` it must have, the app has no
  offline page, and a lookup that answers `429` or `503` keeps the new worker from installing. What a
  middleware provides and a `ClientIp` are still drawn, so show no visitor's name or address from them.

- The service worker asks for the offline page without cookies or HTTP credentials, and deletes the copy
  an earlier worker kept. Behind a login proxy that refuses such a request, it installs with no offline
  page. Do not draw on that page who holds a client certificate: Chromium offers one even here.

- The header timeout no longer cuts short a closing connection's brief wait for what its client is
  still sending. Before, a request refused just as the timeout ran out could end in a reset that lost
  answers its client had yet to read
  ([#3686 Keep the header timeout from cutting short a closing connection's last reads](https://github.com/corten-run/corten/pull/3686),
  after [#2681 Answer a client that has closed only its sending side](https://github.com/corten-run/corten/pull/2681)).

- A `Public` page's `ETag` now differs from the one it has as a signed-in visitor's answer, or as one that
  sets a cookie ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)).
  A visitor's browser still gets a `304` for its own copy; the first `Public` page after signing in or out
  is sent whole.

- A `304`, a `206` or the answer to a `HEAD` without a tag of Corten's (a static file, the app's own `ETag`, an
  `unstaged` or API answer) no longer sets a cookie when a shared cache may hold it. A `304` or a `200` then keeps
  everyone's `Cache-Control`, unless Corten keeps it private for another reason. An app's own `304` has to repeat the
  `Cache-Control` of its `200`
  ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)).

- A WebSocket route that says `without(allowed_origins)` no longer opens for a page of the sites its
  API's `allow_origin` names: such a page gets a `403`. To let it in, take the word off
  the route: its handshake must carry no cookies, as before. `Policy::allow_origin` lets it in too, but
  also lets that site send writes with your users' cookies to the whole app. The app's own pages, the
  sites `Policy::allow_origin` names and clients that are not browsers open it as before.

## Release archive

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
