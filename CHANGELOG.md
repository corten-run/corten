# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.5.0 (2026-12-15)

- **Breaking:** Handlers no longer add roots. Add `root` to the script owner's existing attribute, for example `#[component(js, root)]`. Give it one HTML element. For a shared script, the caller supplying `scope` owns the root. Top-level `refs()` or importing `keep` still works.
  In component bodies, rename imports that bind `corten` and local types or modules named `corten`. For custom scope-free element or `unknown` arguments, [implement NonScope](https://github.com/corten-run/corten/blob/main/docs/guide/scripts.md#components-and-their-roots).
  [#3300 Declare component roots and check scope at the handler call](https://github.com/corten-run/corten/pull/3300).

- Navigating to a new build reloads the whole page even if only Rust markup changed. Make the executable readable when the first `App` starts. Otherwise Corten warns once and leaves the build out of the layout key.
  [#3304 Key the retained layout on the application build](https://github.com/corten-run/corten/pull/3304).

- New Gin benchmark builds use x/net 0.65.0. The standalone Catalog, Marketplace and Live Corten apps now lock socket2 0.6.7. Earlier results keep their original inputs.
  [#3351 Move Gin to x/net 0.65.0 and the standalone Corten benchmark locks to socket2 0.6.7](https://github.com/corten-run/corten/pull/3351).

- To tell whether a page shows a write, read `Feed::seq()` **before** `Feed::read()`. A write can land between the two reads. Compare sequences only within one feed generation.
  [#3302 Read a feed's sequence before its rows when a page decides it shows a write](https://github.com/corten-run/corten/pull/3302).

- A write to one URL can now invalidate a kept page at another. Use `App::with_kept_invalidation` and call `kept.changed(&items::List)` once readers can see the change. This clears all queries for that path in this process, not in other processes, browsers or CDNs.
  [#2713 Let route state and app tasks invalidate kept answers](https://github.com/corten-run/corten/pull/2713).

- Mixed Production now warms each app for 30 seconds by default, up from 15. This matches Catalog, Marketplace and JSON API.
  [#3353 Warm Mixed Production apps for 30 s like the other timed groups](https://github.com/corten-run/corten/pull/3353).

- Localized Marketplace now offers `Accept-Encoding: gzip, deflate, br, zstd` during load. Do not compare these rates with earlier runs that requested uncompressed responses.
  [#3341 Offer a browser's Accept-Encoding in Localized Marketplace load](https://github.com/corten-run/corten/pull/3341).

- Corten does less work to set `Cache-Control` on personal responses and partial page navigations. The cache policies are unchanged.
  [#3342 Settle personal and partial answers with one policy lookup and one allocation](https://github.com/corten-run/corten/pull/3342).

- The workspace locks the `zstd` crate at 0.14.5 (`zstd-sys` 2.2.0 bundles libzstd 1.6.0), Brotli 9.1.5, crc32fast 1.5.6, getrandom 0.4.4, tracing-core 0.1.37, tracing-attributes 0.1.32, socket2 0.6.7 and Mio 1.2.6. Apps keep their own lockfiles. System libzstd is unchanged.
  [#3345 Refresh the compression crates in the workspace and Fullstack locks](https://github.com/corten-run/corten/pull/3345) and [#3344 Refresh Mio for Unix listener accepts in the workspace and nodelay locks](https://github.com/corten-run/corten/pull/3344).

- On HTTP/1.1, use one decimal `Content-Length` on `HEAD` replies and `304`s with a body if you set it. Equal lengths are sent once; invalid or conflicting lengths close the connection without a reply.
  A final 1xx other than `101` becomes an empty `500` that now says `connection: close`. [#3315 Refuse a non-numeric length where no content follows, send equal lengths once, and say close on the replaced 500](https://github.com/corten-run/corten/pull/3315).

- Stepped floating-point `NumberField` prefills take fewer instructions to render, with the same values and native validation.
  [#2642 Recover the request instructions added by exact-grid NumberField prefills](https://github.com/corten-run/corten/issues/2642)

- The JSON API benchmark now counts client timeouts, HTTP 429s and 5xx responses during timed runs as failures, not missing measurements. The 64-user rate includes failed requests; the failure count beside it covers all loads.
  [#3325 Keep timed request failures in the JSON API comparison](https://github.com/corten-run/corten/pull/3325).

- Recoverable Live reports pass/fail within 10 seconds instead of comparing recovery times. The `Disconnect recovery ms` column and `disconnectMs` summary field are gone. [#3322 Publish Recoverable Live recovery as pass/fail, not a time comparison](https://github.com/corten-run/corten/pull/3322).

- After a request head over 8 KiB, Corten can read the next one in one go if it arrives together and fits. After a buffer reset, a partial head can hold up to the smaller of the configured head limit and 256 KiB until more data arrives or the connection closes.
  [#3308 Read a head longer than 8 KiB in one read after the first on Corten's own connection](https://github.com/corten-run/corten/pull/3308).

- A link between layouts generated by one `macro_rules!` invocation now loads the new header instead of keeping the old one.
  [#3306 Two layouts generated by one macro_rules share a shell key, so navigating between them keeps the first layout](https://github.com/corten-run/corten/issues/3306)

- Benchmark reports now show the host's CPU model and architecture, or `unknown` when unavailable. Check both before comparing runs.
  [#3326 Show the benchmark host’s CPU model and architecture in published results](https://github.com/corten-run/corten/pull/3326).

- Corten parses HTTP/1 requests with fewer reference-count updates and less work building the header map. The wire format is unchanged.
  [#3334 Cut per-request header and buffer churn on the HTTP/1 request path](https://github.com/corten-run/corten/pull/3334).

- The weekly placement trend now records response differences against the previous head as well as the release. After accounting for build-specific shell keys, a response that departs from the recorded comparison still leaves the workload unread.
  [#3350 Record answer differences against the previous head in the placement trend](https://github.com/corten-run/corten/pull/3350).

- In a `#[component(view)]`, mark a property such as `#[local] selected: bool` to keep it on the row's element. Omit it from row data. You can still set `row.selected`, and `fill` leaves it alone. Retained rows keep their selection; new rows start with the template's value.
  [#3340 Keep a view's local parameters off the row's data](https://github.com/corten-run/corten/pull/3340).

## Release archive

- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
