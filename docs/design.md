# Design decisions and limits

[Back to the README](../README.md)

The [values](../README.md#values) decide what goes in. Each Choice records how they turned into
part of the framework's shape, in a file of its own that this page lists. The Rules, and the Limits
(what it does not do), are here.

Each Choice, Rule and Limit has an anchor after its number. Cite a Choice in Markdown as
`[design Choice 20](design/020-layout-reads.md)`, in code with the path alone,
`docs/design/020-layout-reads.md`. A new item goes at the end of its list with an
anchor of its own, so no citation moves. Link directly to a Choice's file, without its
`#choice-` fragment. Keep a fragment only for a section inside it. Rules and Limits stay here.
`npm run check` checks the index, the links and the numbers they name.

## Choices

For a new Choice, add `design/NNN-short-name.md` beside this index. Use the next number with
three digits and the part of the anchor after `choice-`. Never reuse a number: a retired Choice
keeps its file and its line here, and says that it is retired and why. If two pull
requests take the same number, the one that lands second takes the next number and updates
its filename, index entry and citations. Start with the anchor and bold
statement in a level-one heading, then link back to this section. Append one line here with
the number, the same anchor and statement, any sub-anchors and a link to the file. Keep old
anchors here so earlier links still work.

Each Choice ends with what it stands on, what would reopen it and when its evidence was last
checked. It holds the latest evidence for each premise: new evidence REPLACES the entry it
supersedes. A run's counts and history belong in the pull request that made them, so a reader can
tell a choice the repository measured from one it argued or assumed, and fresh evidence from old.

Stands on names each premise the choice depends on with its kind, the one most likely to move
first and a value last:

1. measured: a number taken in this repository, with where it was taken and how often, or a
   word that says what is missing ("runs not recorded", "of whole frameworks only").
2. platform: what a standard, a browser or a library does today. Browsers are the engines the
   repository's Playwright runs.
3. reasoned: an argument anyone can check by reading the code or the standard, with no number
   behind it.
4. bet: an assumption about apps, their users, hosts or deploys that nothing here has measured.
5. value: what the README's [values](../README.md#values) ask for; it moves only if a value or
   their order does.

Revisit when names a condition someone can check: a browser shipping a feature, a number
crossing a line, an app needing what the choice rules out. Where nothing in sight would reopen a
choice, it says so and why. A change that makes a condition true, or takes away a premise, reopens
the Choice in the same pull request, which rewrites it or gives it the reason it now stands on
([Review](../CONTRIBUTING.md#review)). A pull request that moves the repository to newer browsers
(Playwright's version in `package.json`) reads the Choices that stand on the platform again
against them.

Last checked dates the evidence, an entry for each measured or platform premise (two that were
checked together share one): the date it was taken, or recorded where the run was not dated, and the
commit it ran on or was recorded in; or the date a platform was probed or read and the versions (the
engines Playwright runs, a crate's version in `Cargo.lock`, rustc's), or, for a source with no
version (a vendor's guide, a registry, an open proposal), the commit it was read at or the one that
wrote it. A Choice with neither kind dates the evidence its reasoning was last checked against, or
the commit that wrote it. An entry moves only when its evidence is taken, probed or read again, and
the pull request that moves it says how, so the next check can repeat it; an old date is the premise
to check next. `npm run check` refuses a Choice without all three, a premise of a kind not listed
here or a value before another kind, a Last checked entry without a date no later than today and a
commit or versions, and Choices out of order (`scripts/checks/choices.mjs`). A commit is cited in
backticks, another repository's as GitHub writes it (`owner/repo@sha`), and one of Corten's alone,
on GitHub: on `main`'s history, or, when no branch keeps it, under `refs/tags/evidence/<name>`
(usually its short name); `npm run check` fails on one that is on neither
(`scripts/checks/design-refs.mjs`).

The Rules and Limits below have none of the three: a Rule applies the values to code and changes
with them, and a Limit is what Corten does not do, saying, where it is known, what would lift it
or why it is so by design. A decision about the framework's shape is a Choice, even where it
rules something out.

1. <a id="choice-markup-macro"></a>**Markup is a Rust macro, not TSX.** [Choice 1](design/001-markup-macro.md)
2. <a id="choice-no-wasm"></a>**No WASM.** [Choice 2](design/002-no-wasm.md)
3. <a id="choice-no-server-vdom"></a>**No virtual DOM on the server.** [Choice 3](design/003-no-server-vdom.md)
4. <a id="choice-plain-functions"></a>**Plain functions, not a client framework, by default.** [Choice 4](design/004-plain-functions.md)
5. <a id="choice-handlers-checked-where-called"></a>**Handlers are checked where they are called.** [Choice 5](design/005-handlers-checked-where-called.md)
6. <a id="choice-plain-css"></a>**Plain CSS files, scoped by the compiler, not utility classes or CSS-in-Rust.** [Choice 6](design/006-plain-css.md)
7. <a id="choice-whole-pages"></a>**A page is sent whole, not streamed in parts.** [Choice 7](design/007-whole-pages.md)
8. <a id="choice-compiled-static-files"></a>**Static files are compiled into the program, a constant per file.** [Choice 8](design/008-compiled-static-files.md)
9. <a id="choice-work-where-fastest"></a>**Work happens where it is fastest for the user.** [Choice 9](design/009-work-where-fastest.md)
10. <a id="choice-app-owns-document"></a>**The document is a component the app owns, not a shell Corten configures.** [Choice 10](design/010-app-owns-document.md)
11. <a id="choice-corten-request-header"></a>**A request says what it is with a `corten` header, not `Accept` or `Sec-Fetch-*`.** [Choice 11](design/011-corten-request-header.md)
12. <a id="choice-own-prefetch"></a>**The runtime prefetches links itself, not with Speculation Rules or `rel="prefetch"`.** [Choice 12](design/012-own-prefetch.md)
13. <a id="choice-prefixed-classes"></a>**Component CSS is scoped by prefixing its classes, not with `@scope`.** [Choice 13](design/013-prefixed-classes.md)
14. <a id="choice-feed-patch-rows"></a>**A feed patch is keyed `upsert` and `remove` of whole rows, not JSON Patch or Merge Patch.** [Choice 14](design/014-feed-patch-rows.md)
15. <a id="choice-corten-answer-headers"></a>**An answer to the runtime says what it is with `corten-*` headers, not `Location`, a media type or `ETag`.** [Choice 15](design/015-corten-answer-headers.md)
16. <a id="choice-looks-are-classes"></a>**A look is classes on the app's element, not an element around it.** [Choice 16](design/016-looks-are-classes.md)
17. <a id="choice-handler-on-any-element"></a>**Behavior is a handler on any element, not a custom element per component; styles are prefixed classes, not shadow DOM.** [Choice 17](design/017-handler-on-any-element.md)
18. <a id="choice-custom-media-breakpoints"></a>**A component names a breakpoint as Media Queries 5's custom media does, and the app writes its width when it starts.** [Choice 18](design/018-custom-media-breakpoints.md)
19. <a id="choice-head-size"></a>**A request's head may be 32 KiB unless the app raises it, and connections stay unbounded.** [Choice 19](design/019-head-size.md)
20. <a id="choice-layout-reads"></a>**A value only the layout shows is read beside the handler and drawn into the finished page, not passed through handlers.** [Choice 20](design/020-layout-reads.md)
21. <a id="choice-own-extractors"></a>**An app's own extractor implements Corten's `FromRequestParts`, which keeps axum's name, `Rejection` and signature.** [Choice 21](design/021-own-extractors.md)
22. <a id="choice-locale-in-url"></a>**A page's locale is negotiated from `Accept-Language` unless its URL names one, and a shared page names one.** [Choice 22](design/022-locale-in-url.md)
23. <a id="choice-jemalloc-image"></a>**The image `corten new` writes preloads jemalloc, an image package, not a crate, with its background thread and a 512 KiB thread cache.** [Choice 23](design/023-jemalloc-image.md)
24. <a id="choice-openapi"></a>**An API's routes are described as an OpenAPI 3.1 document, with one extension for what it cannot say.** [Choice 24](design/024-openapi.md)
25. <a id="choice-axum-router"></a>**Corten's request path is built from parts of its own using `http`, tokio and matchit: a connection loop, stages, a router, handlers and the readers they take. axum left it in four steps, each measured, and tower's traits stay only at its edges: `App::layer` takes a tower layer, and the whole router is a tower `Service` for a server of the app's own.** [Choice 25](design/025-axum-router.md)
26. <a id="choice-derived-deserialize"></a>**`#[derive(Fields)]`, `#[derive(UrlValue)]` and `#[derive(FromJson)]` write serde's `Deserialize` themselves, as serde's derive writes it.** [Choice 26](design/026-derived-deserialize.md)
27. <a id="choice-caller-types"></a>**Who may use a route is in its handler's type, and every route reaches the app through the checks that read it.** [Choice 27](design/027-caller-types.md)
28. <a id="choice-fixed-stages"></a>**A request uses one fixed stage order. An app's own steps are one `Middleware` tuple in that order. A route may keep every stage, name which of four it goes without, or use `unstaged`; one `post` outside an API may also go without the same-origin check, and a relay may leave that check to the server behind it.** [Choice 28](design/028-fixed-stages.md)
29. <a id="choice-upload-xhr"></a>**A write whose form hears its progress (`on:corten:progress`) is sent by `XMLHttpRequest`, in a module of its own; every other submit is a `fetch`.** [Choice 29](design/029-upload-xhr.md)
30. <a id="choice-deadline-body"></a>**A deadline that passes while the handler waits for more of the request body is the client's 408; the idle time stays a minute and the deadline 30 seconds.** [Choice 30](design/030-deadline-body.md)
31. <a id="choice-favicon-path"></a>**`/favicon.ico` is the static directory's icon itself, the SVG when there is no `.ico`, not a redirect to its versioned URL.** [Choice 31](design/031-favicon-path.md)
32. <a id="choice-stream-coding"></a>**A compressed stream is zstd, else gzip, never brotli.** [Choice 32](design/032-stream-coding.md)
33. <a id="choice-state-derives"></a>**An app's shared state derives `Clone` and `FromRef`, two derives that each say one thing, not a state attribute that writes both.** [Choice 33](design/033-state-derives.md)
34. <a id="choice-listen-backlog"></a>**A listener asks the system to queue 1,024 completed TCP connections for each worker that takes from it.** [Choice 34](design/034-listen-backlog.md)
35. <a id="choice-runtime-terser"></a>**The runtime and its modules are minified by esbuild and then by terser.** [Choice 35](design/035-runtime-terser.md)
36. <a id="choice-derived-row"></a>**A feed row's key is the field marked `#[row(id)]`, which `#[derive(Row)]` reads; the row's `Clone` and `Serialize` stay in its derive list.** [Choice 36](design/036-derived-row.md)
37. <a id="choice-asset-ranges"></a>**A static file answers one range of its bytes at any version's URL, only as it is stored, and never sends `Accept-Ranges`.** [Choice 37](design/037-asset-ranges.md)
38. <a id="choice-json-derives"></a>**A type's JSON role is the derive that names its direction, `ToJson` to write and `FromJson` to read, not a data-role attribute.** [Choice 38](design/038-json-derives.md)
39. <a id="choice-script-checks"></a>**Scripts are type-checked with `strict`, `noUncheckedIndexedAccess`, `noFallthroughCasesInSwitch`, `allowUnreachableCode: false` and `noUncheckedSideEffectImports`, not `exactOptionalPropertyTypes`.** [Choice 39](design/039-script-checks.md)
40. <a id="choice-script-boundaries"></a>**What a script reads from outside the checker is `unknown` and checked where it enters, as much as the reader needs; a feed's rows are trusted as the server's.** [Choice 40](design/040-script-boundaries.md)
41. <a id="choice-tcp-nodelay"></a>**Each TCP connection Corten accepts has Nagle's algorithm off.** [Choice 41](design/041-tcp-nodelay.md)
42. <a id="choice-locale-same-language"></a>**A negotiated locale is RFC 4647 Lookup, then a step of Corten's own: a range Lookup matches to nothing takes the first listed locale of its language.** [Choice 42](design/042-locale-same-language.md)
43. <a id="choice-no-npm-launcher"></a>**No npm initializer: an app starts from the `corten` command, installed with Cargo, and `create-corten` only says so.** [Choice 43](design/043-no-npm-launcher.md)
44. <a id="choice-slow-part-link"></a>**A slow part is read by the page's own handler once the page is on the screen (`ReadAgain::now`, `req.patch_or_with`), by a script module only such a page loads; where no read brings it, it is a link the app writes to its own page with a query field that reads the part in, not a marker Corten reads.** [Choice 44](design/044-slow-part-link.md)
45. <a id="choice-data-on-single-quoted"></a>**`data-on` is a single-quoted attribute, so the JSON of a handler's arguments keeps its quotes.** [Choice 45](design/045-data-on-single-quoted.md)
46. <a id="choice-ref-values"></a>**A value an element gives its script is its ref's, `ref={row.with(cents)}`, written as JSON in `data-ref-value` and read as a `Map` from each element to its value.** [Choice 46](design/046-ref-values.md)
47. <a id="choice-patch-brings-area-styles"></a>**A patch ends with the section stylesheet links of its handler's path, and the runtime loads the ones the page lacks before it puts the patch in place; the server is not told the page the patch lands on.** [Choice 47](design/047-patch-brings-area-styles.md)
48. <a id="choice-matchit"></a>**Every app uses the exact matchit version Corten tests, 0.9.2.** [Choice 48](design/048-matchit.md)
49. <a id="choice-release-verification"></a>**Release archives are verified with GitHub artifact attestations and `SHA256SUMS`; Corten keeps no minisign signing key.** [Choice 49](design/049-release-verification.md)
50. <a id="choice-patch-routes"></a>**A route a part is read again from says `patches`, and its `get` handler's type says it answers a patch: `HtmlResult<Patches>`.** [Choice 50](design/050-patch-routes.md)
51. <a id="choice-msrv"></a>**The Rust floor moves for a needed dependency fix, not for freshness alone.** [Choice 51](design/051-msrv.md)
52. <a id="choice-asked-open-state"></a>**A patch keeps what the user opened or closed, except that the element a `data-patch` answer replaces opens again when the user closed it and asked for it from outside it.** [Choice 52](design/052-asked-open-state.md)
53. <a id="choice-page-actions"></a>**A page's several writes are named posts of its own route, chosen by a `do` parameter in the address each form posts to, not by the pressed button's name in the body or a route per write.** [Choice 53](design/053-page-actions.md)
54. <a id="choice-html-parse-refusals"></a>**`html!` refuses markup a browser parses differently from how it is written (an element in an element whose content is text, a `<plaintext>`, and an element taken out of foreign content, and literal HTML nesting that closes or discards an open element), and the shapes of a patch's top level the runtime's parse of it loses wherever they are written, where the markup shows how a browser parses it. A code-generating build also refuses known top-level losses when it sees the view sent as the entire patch. Script and style literals that need a known context are refused when the markup cannot prove one.** [Choice 54](design/054-html-parse-refusals.md)
55. <a id="choice-screen-read"></a>**A script reads a screen's data with `read()`, from a module of its own, typed by its route; not from a data block in the page.** [Choice 55](design/055-screen-read.md)
56. <a id="choice-network-only-preload"></a>**The generated service worker answers a navigation under a `network_only` prefix with the request navigation preload already sent, rather than declining it.** [Choice 56](design/056-network-only-preload.md)
57. <a id="choice-field-arguments"></a>**A handler is given a form's control by its `#[derive(Fields)]` field, which the runtime finds by name in the handler's form when the handler runs.** [Choice 57](design/057-field-arguments.md)
58. <a id="choice-plain-request-patch"></a>**Building a patch directly requires a checked Action; a debug check still catches overrides and raw responses to a browser's plain request.** [Choice 58](design/058-plain-request-patch.md)
59. <a id="choice-local-date-time"></a>**A date and time a visitor enters is a time on their clock, `LocalDateTime`, read in the zone its form was drawn in, which the form carries back (`DrawZone` draws it, `FormZone` is what the post reads); a time the clocks skip or repeat is read as Temporal's default (`compatible`) reads it.** [Choice 59](design/059-local-date-time.md)
60. <a id="choice-connection-info"></a>**A connection's handshake value reaches requests through an opt-in typed extension.** [Choice 60](design/060-connection-info.md)
61. <a id="choice-access-logs"></a>**Access logging is an opt-in `App` switch, off in every app the template's included, and an event through the existing tracing subscriber after the response is finished.** [Choice 61](design/061-access-logs.md)
62. <a id="choice-changelog-fragments"></a>**Unreleased changelog entries are per-change Markdown bullets.** [Choice 62](design/062-changelog-fragments.md)
63. <a id="choice-cluster-feed-subjects"></a>**Cluster feed keys use literal NATS subjects, not encoded names; the relay drops invalid legacy keys and publishes reload markers for size refusals.** [Choice 63](design/063-cluster-feed-subjects.md)
64. <a id="choice-exclusive-ends"></a>**Any-step bounds use native hints and check exclusive ends on the server.** [Choice 64](design/064-exclusive-ends.md)
65. <a id="choice-locked-check"></a>**Checking and shipping use the lock; local builds update it.** [Choice 65](design/065-locked-check.md)
66. <a id="choice-write-own-page-whole"></a>**A write's own page is whole in document mode or an action that prefers it; a patch does not fill a layout read.** [Choice 66](design/066-write-own-page-whole.md)
67. <a id="choice-exhaustive-failure"></a>**Failure stays exhaustive.** [Choice 67](design/067-exhaustive-failure.md)
68. <a id="choice-profile-build"></a>**A profile-guided release is an option of `corten build`, which runs the app while a command the app names sends it requests.** [Choice 68](design/068-profile-build.md)
69. <a id="choice-profile-image"></a>**The starter's image is built with a profile when its build is given the app's script, by the same command.** [Choice 69](design/069-profile-image.md)
70. <a id="choice-kept-pages"></a>**The app keeps its own `Public` pages, where the handler stands.** [Choice 70](design/070-kept-pages.md)
71. <a id="choice-layout-floor"></a>**The legacy single-build cycle gate allows a measured layout floor on a negative control named before the run whose instructions are flat.** [Choice 71](design/071-layout-floor.md)
72. <a id="choice-placement-runs"></a>**New measured pull requests read affected workloads across a fixed number of placements, with their own A/A.** [Choice 72](design/072-placement-runs.md)
73. <a id="choice-no-native-components"></a>**An `html!` component is drawn by a browser engine, not compiled to a native toolkit.** [Choice 73](design/073-no-native-components.md)
74. <a id="choice-failure-in-place"></a>**A write's failure is said once no navigation is on its way: on the form that sent it, the form a read drew in its place on the same page, or the document.** [Choice 74](design/074-failure-in-place.md)
75. <a id="choice-allowed-origin-schemes"></a>**An allowed origin is an `http` or `https` origin as RFC 6454 writes it, or another scheme's `scheme://host[:port]` as its webview or extension sends it.** [Choice 75](design/075-allowed-origin-schemes.md)
76. <a id="choice-counted-or-measured"></a>**Counted decides by default, measured decides what a count cannot, and the standing trend checks what adds up on `main`.** [Choice 76](design/076-counted-or-measured.md)
77. <a id="choice-deadline-timer"></a>**A connection keeps one timer for its requests' deadlines.** [Choice 77](design/077-deadline-timer.md)
78. <a id="choice-own-http1"></a>**Corten's own HTTP/1.1 connection serves `App` and standalone `Server` by default. It reads requests and bodies, keeps the documented HTTP/1.0 behavior, and commits only explicitly enabled protocol switches and `CONNECT` tunnels. There is no runtime fallback to hyper.** <a id="own-http1-half-close"></a> [Choice 78](design/078-own-http1.md)
79. <a id="choice-per-core"></a>**An app may serve connections on single-threaded event loops; the caller's runtime stays the default.** [Choice 79](design/079-per-core.md)
80. <a id="choice-feed-reconnect"></a>**A live feed gets one immediate retry; spread the retries that follow.** [Choice 80](design/080-feed-reconnect.md)
81. <a id="choice-api-security-headers"></a>**An API answer omits framing and referrer headers that need not repeat the browser's policy.** [Choice 81](design/081-api-security-headers.md)
82. <a id="choice-request-gzip-first"></a>**A body compressed as it is sent is zstd, then gzip, then Brotli where the client's weights tie, up to 16 KiB, and zstd, then Brotli, then gzip past it; its gzip is Corten's own level 1, in safe Rust, with one coder a thread; stored forms stay Brotli first.** [Choice 82](design/082-request-gzip-first.md)
83. <a id="choice-compress-rust"></a>**libzstd stays the zstd coder; `compress-rust` builds without C.** [Choice 83](design/083-compress-rust.md)
84. <a id="choice-declared-roots"></a>**Declare component roots instead of inferring them from handlers.** [Choice 84](design/084-declared-roots.md)
85. <a id="choice-header-opt-outs"></a>**An app can turn off the security headers and the default `Cache-Control`, app-wide and by name.** [Choice 85](design/085-header-opt-outs.md)
86. <a id="choice-modules-by-url"></a>**Scripts import Corten's modules by URL; a page has no import map.** [Choice 86](design/086-modules-by-url.md)
87. <a id="choice-runtime-per-page"></a>**A page says it loads a smaller build of the runtime, with handlers and views alone: `<Corten handlers />`. Its links and forms work as plain HTML, and what has no such fallback gives the page the whole runtime as it renders, with nothing scanned.** [Choice 87](design/087-runtime-per-page.md)
88. <a id="choice-worker-timer"></a>**On a per-core worker, an app's waits are the worker's: `corten::time` ends them in the worker's park hooks; Corten's connection timers stay Tokio's.** [Choice 88](design/088-worker-timer.md)
89. <a id="choice-background-work-app"></a>**Background work and other app integrations are the app's, not companion crates of Corten's.** [Choice 89](design/089-background-work-app.md)
90. <a id="choice-request-values"></a>**A middleware provides a typed value for the request on its `Signal`, any `Req` for it reads it, and reading it makes the answer that visitor's.** [Choice 90](design/090-request-values.md)
91. <a id="choice-no-page-snapshot"></a>**The runtime keeps no copy of the pages it drew: Back, forward and a return to a `Public` page are the browser's HTTP cache, which the runtime asks to check with the server after a write.** [Choice 91](design/091-no-page-snapshot.md)
92. <a id="choice-handshake-turns"></a>**Connections take turns at a listener's step before HTTP, so a burst of TLS handshakes does not hold up the requests of connections already established.** [Choice 92](design/092-handshake-turns.md)
93. <a id="choice-tool-caller"></a>**An MCP tool finds who is calling as a route's handler does: it takes a `Caller<T>`, found by the app's `Identify` once for every request to the endpoint, and the refusal is that `Refused`.** [Choice 93](design/093-tool-caller.md)
94. <a id="choice-mcp-apps"></a>**An MCP tool's view is an MCP Apps UI resource: the endpoint serves `ui://` documents with `resources/list` and `resources/read` and names a tool's in `_meta.ui`, as the extension's 2026-01-26 revision specifies.** [Choice 94](design/094-mcp-apps.md)
95. <a id="choice-route-tools"></a>**A route can be an MCP tool, and a call to it is a request to the route through the app's own routes and stages.** [Choice 95](design/095-route-tools.md)
96. <a id="choice-patch-address"></a>**A patch never changes the address; the app does, from the part the patch draws.** [Choice 96](design/096-patch-address.md)
97. <a id="choice-command-fallback"></a>**Where a browser has no Invoker Commands, a module does a button's dialog and popover commands, and only that browser loads it.** [Choice 97](design/097-command-fallback.md)
98. <a id="choice-tag-says-who-holds-it"></a>**An answer's tag says whether a shared cache may hold it.** [Choice 98](design/098-tag-says-who-holds-it.md)
99. <a id="choice-cluster-relay-terms"></a>**A cluster follower applies a patch only when its own database shows that its relay sent it.** [Choice 99](design/099-cluster-relay-terms.md)
100. <a id="choice-open-files"></a>**On Linux, serving raises the process's soft limit on open files to its hard one.** [Choice 100](design/100-open-files.md)
101. <a id="choice-page-tag"></a>**A long page is folded under a secret key before its tag's hash reads it.** [Choice 101](design/101-page-tag.md)
102. <a id="choice-repeated-answers"></a>**An answer that comes out the same again is sent with the bytes it was compressed to before.** [Choice 102](design/102-repeated-answers.md)

## Rules

1. <a id="rule-html-macro"></a>Markup is written in `html!`, never built from strings in a script. A script makes new
   elements by cloning markup the server rendered (a `<template ref={rest}>`, or a view's rows,
   `rows(..).push(items)`, filled through typed holes), and moves, shows, hides or writes the
   ones on the page. (One exception: `ComboBox` mirrors the server's `<option>`s into its
   listbox, so each option is sent once.) The browser holds scripts to it: pages require Trusted
   Types, and only the runtime's policy, which takes the server's answers to its own requests, may
   turn a string into markup ([app guide](guide/app.md#a-policy-for-part-of-the-app)).
2. <a id="rule-patchable-components"></a>A fragment that can be patched is a component, rendered by the page and by the patch, so the
   two cannot drift. It is declared `-> impl Patch`, and its markup's top-level elements each have
   a `#[derive(Id)]` id, which the compiler checks (`view::Patch`), so no patch loses an element in
   the browser for want of an id; what the browser's parse of a patch's top level loses is
   [Limit 2](#limit-whole-element-patches).
3. <a id="rule-handler-arguments"></a>A handler reaches the page only through its arguments: refs, form fields (a form's
   control by its `#[derive(Fields)]` name, found in the handler's form,
   [Choice 57](design/057-field-arguments.md)), `event`, `target`, `signal`, `scope` and values. State that outlives an event is the DOM itself or `keep(init)`, the
   running handler's component's own. (Three exceptions: `CopyButton` copies an element outside
   its component, which it is given as a typed `Id` value and finds by that id, since refs do
   not reach outside a component; `RelativeTime` keeps the page's relative times in its
   module, so one timer serves them all, with a `visibilitychange` and a `pageshow` listener for
   the life of the page that read the clock again when it comes back; and `rows::sort` writes the
   order it drew into the address and into the part the runtime reads again around its table,
   found as the runtime finds a part: its `ReadAgain::from` tag, which no ref can name, and where
   its forms that post send (a `GET` form's fields are its query, so it is not rewritten). That
   search is closed: any other form or link whose route reads the order, inside the part or not,
   except a form that posts without an `action` or `formaction` (it sends to the address, which
   has the order), names the tables in its markup or in a kit pager's `on:link` (`ordered::send`,
   `ordered::link`, with `sorted(&Id)` of each table's `#[derive(Id)]`, or of an element around
   them, as `CopyButton` is given the element it copies) and reads the order from the address, so a
   new kind of reader is one of those calls, not a wider search ([Limit 24](#limit-sort-readers)).
   Which tables sort in place, also when other routes read their order, is decided in the [UI
   guide](guide/ui.md) from the measurements there.)
4. <a id="rule-user-facing-text"></a>User-facing text lives in views, the view model or the catalog, never in scripts. Which of
   the first and the last is one rule per app (`docs/guide/views.md`, Text): an app with one
   locale writes fixed text as literals in its views, and the catalog holds only what needs it (a
   count, text with arguments, text a script fills); an app with more than one locale writes all of it through the
   catalog. Text that
   depends on what a script computed ("3 selected") is a catalog message the markup passes
   unfilled (`t.js().rows_selected()`) and the script fills in (`label({ count })`): the
   browser formats it with no round trip, and the compiler checks its arguments against the
   handler's `Message<"count">` (`docs/guide/scripts.md`, Text a script computes).
5. <a id="rule-works-without-js"></a>Pages and actions work without JavaScript: links are links and forms post. A feature only a
   browser can provide (drag and drop, a canvas) needs JavaScript; one that makes a server action
   instant (filtering the rows on the page as you type) keeps the form that does it without. A
   form that belongs to one page posts to that page's route, a page's several writes are named
   posts of it ([Choice 53](design/053-page-actions.md)), and a write with a path of its own redirects
   once done and draws a page only to refuse, so the page a browser is left at answers a `GET`
   ([Where a form posts](guide/requests-and-forms.md#where-a-form-posts)).
6. <a id="rule-page-view-model"></a>A page another surface reads derives `ToJson`, and its fields are its whole view model
   (formatted text included). Then `req.screen` gives every surface the same data.
7. <a id="rule-app-and-areas"></a>`App` configures the whole app; a part of it under a URL prefix is an `Area` (or an `Api`
   for routes that answer only JSON), which owns its routes. Its prefix and its routes are route
   types (`#[corten::routes(area = Admin)]` or `(api = ApiRoot)` on the module of its routes,
   `.area(admin::area)`), so a route outside the prefix does not compile. A new setting that applies to a prefix goes on `Area` or `Api`, never on
   `App` as a method taking a prefix string. Who is asking is not a setting: a handler takes
   `Caller<T>`, and an area's routes module says `caller = T`, so a handler there that does not
   take it does not compile. Before adding to `App`, check whether the
   setting belongs on one of those, and whether the builder still reads as one list of settings
   with one way to give each; reorganize it when it does not, rather than add a second way.
8. <a id="rule-compile-errors"></a>A mistake the compiler can see is a compile error, with a `compile_fail` doctest: a type, a
   trait bound, or a `const` assertion over a route's `PATH`. One it cannot see (two settings
   that clash, a `var(--x)` no stylesheet on its pages declares, a PWA that names a static file in
   an app given no static directory)
   fails at startup, and only what depends on the
   request is checked per request. A check that moves earlier also leaves the request path.
9. <a id="rule-layout-props"></a>A layout's props are what most pages set: the title and the page's own head tags. A page that
   needs a different document (a print view, an embed) uses another layout component; a layout
   does not grow a flag per page.
10. <a id="rule-standard-formats"></a>A header, wire format or file format that leaves Corten (read by another client, another
    tool, or a person writing the file) follows the standard for it where one exists: Problem
    Details for JSON failures, CLDR for number and date formats, the W3C Design Tokens format
    (2025.10) for token files, with Corten's own settings under its `$extensions` key,
    `run.corten`. `tokens!` reads that format with these limits, each a compile error that says
    so (and the guide lists the bounds on nesting, work, chains and combinations of contexts, which
    keep a hostile file from stalling or overflowing the compiler): a resolver modifier needs a `default` (the stylesheet has no input to ask for, and a page
    that chooses no context needs values), a `$root` token at the top of a file has no name to be
    a custom property, a file is a path relative to the one naming it (no URL, scheme, drive or absolute path; a
    workspace's shared tokens in `../` are allowed, as `include_str!` allows them), a
    gradient or typography token has no one CSS value, and a group does not go over a token, nor a
    token over a group with tokens in it, when sources merge or a group `$extends` another (the
    resolver's rule, the later wins, would drop one side's tokens without a word; the token goes
    in the group as its `$root`). Where Corten defines its own instead, a Choice above names the standard it considered, why it does not fit, and what
    would let Corten move to it ([Choice 11](design/011-corten-request-header.md), [Choice 12](design/012-own-prefetch.md),
    [Choice 14](design/014-feed-patch-rows.md), [Choice 15](design/015-corten-answer-headers.md), [Choice 18](design/018-custom-media-breakpoints.md), [Choice 53](design/053-page-actions.md); [Choice 24](design/024-openapi.md)
    extends one where it cannot say something). A format only Corten's own
    server and runtime read (the `data-on` wire format) needs no standard, but stays internal:
    nothing outside the framework may depend on it.
11. <a id="rule-no-unsafe"></a>Corten's own code has no `unsafe`. Every library, proc-macro, binary
    and build-script root of a member under `crates/` has `#![forbid(unsafe_code)]`, which no
    `allow` in the crate or its manifest and no `-A unsafe_code` (in `RUSTFLAGS` or
    `.cargo/config.toml`) can override; `npm run check` enforces it (`scripts/checks/no-unsafe.mjs`, which
    needs cargo). The check takes the members and each target's kind and root file from
    `cargo metadata --no-deps`, and fails when such a root lacks the `forbid` on a line of its own,
    when a member under `crates/` has no such root, when no member is under `crates/`, when a
    workspace member has no package, or when a target is of a kind it does not know. Its tests read
    recorded metadata and fail when it no longer matches the workspace, saying to write it again
    with `node scripts/checks/no-unsafe.mjs --record`. Its limits: it does not parse Rust, so a `forbid`
    line inside a comment or string literal passes it; and a build flag or configuration that caps
    lints (`--cap-lints allow` or `warn`, `--force-warn unsafe_code`) gets past any source
    attribute, the `forbid` included. Tests, examples and the other targets are covered only by
    convention: the workspace sets `unsafe_code = "deny"` in its lints and every member's manifest
    takes them with `[lints] workspace = true`, which the check does not read. An integration test
    may allow it only on a counting `GlobalAlloc` impl, which has no safe form, with a comment
    saying so. A dependency may use `unsafe` behind its API. The lint does not see `unsafe` that
    another crate's macro expands into the code using it, so it checks neither a dependency's macros
    in Corten nor Corten's in an app. Several of Corten's do write it: `#[derive(Id)]`, `#[event]`,
    `script!` and a `#[component]` with its own stylesheet, script or view call
    [`guards`](../crates/corten-macros/src/id.rs), a link-time check that two items with one name in
    a program fail to build. It writes a never-read `#[unsafe(export_name = ..)]` static and, only
    on the architectures `guards` lists, a global symbol in `global_asm!`, each named after what it
    guards (see `guards`). They carry a `corten__` prefix, but nothing rules out a clash with a
    symbol of that name from outside Corten. A `cdylib` that uses these macros exports the static in
    its dynamic symbol table. An app that forbids `unsafe_code` builds with them, as `corten-ui` and
    `corten`'s own tests do.

## Limits

What Corten does not do. Some wait on the platform or on an app that needs them, others are so
by design; where it is known, a limit says what would lift it or why it is so.

1. <a id="limit-navigation-api"></a>Client navigation uses the Navigation API (Chrome, Edge, Firefox 147+, Safari 26.2+); older
   browsers do full page loads, and forms, patches and handlers still work.
2. <a id="limit-whole-element-patches"></a>Patches replace whole elements: the server's markup wins, except for what the user is doing.
   A field they edited keeps its value (for the form that was sent, edited after it was sent),
   and focus and the caret move to the matching element (same id; else, inside the nearest
   element with an id, the same name; focus also follows an element without either to the same
   place). A field without an id or a unique name takes the server's value. A `<dialog>` or
   popover the user opened or closed stays so when it has an id, and a `<details>` when it has
   one or by its place among its parent's children, unless the server changed it or the user
   asked again from outside for one they closed ([Choice 52](design/052-asked-open-state.md)). One
   without an id is matched by place only for a `<details>`, so an anonymous dialog or popover in
   a redrawn element takes the new markup's state (a dialog the user closed opens again when the
   new markup draws it open, and one they opened closes when it draws it closed), and a
   `<details>` that moved takes another's state. A dialog the server drew open, which the user
   closed and opened again, looks unchanged, so an answer that draws it closed closes it, without
   a native `close` event. A modal the [optional dialog widget](guide/ui.md) opened and the user
   left open gets a `close` on a same-id replacement. Other
   browser state inside a replaced element (scroll position) resets, so keep targets small. The
   runtime parses a patch as a `<template>`'s content, where the first top-level element (other
   than a head's, such as a `<script>` or `<template>`; Chromium and WebKit let a leading
   `<title>`, `<base>`, `<basefont>`, `<bgsound>` or `<noframes>` decide) decides how the
   rest is read, so a table part beside other elements is dropped or moved there unless the table
   parts come first. `html!` refuses the shapes lost wherever they are written: a table part
   after a first `<table>`; an element HTML's wherever it lands (a `<p>`, a `<div>`, a `<table>`
   ..) after a first `<col>`; and after a first other table part, a `<table>` at the top level or
   in a later element, and a `<form>` there that holds an element, with an element HTML's
   wherever it lands in or around it ([Choice 54](design/054-html-parse-refusals.md)). When a concrete
   `html!` is sent whole, a code-generating build also refuses literal losses that depend on
   what came first (a `<tr>` after a first `<p>`). Where the compiler does not see the loss, for
   example when a component or an expression writes an element or when one leaves an element open
   between two literals, a debug build refuses the patch as drawn when it sends it, naming the
   element. A release build sends those unchecked shapes, so a mix that only some data draws is
   found only by a debug render that draws it
   ([#1409 A patch that puts a table row beside other top-level elements loses the row: the runtime's template parse drops it, and only a console error says so](https://github.com/corten-run/corten/issues/1409)).
   That check refuses a patch from an area's handler that begins with a `<col>` even where the page
   already has the area's stylesheet, whose link Corten writes after the patch's elements and the
   parse drops: the server does not know what the page linked, and on a page without it the patch
   would land unstyled, so it is refused on both, and a `<colgroup>` with an id keeps the link.
   The check reads markup as `html!` writes it (a script's text as the browser's tokenizer does,
   a `<textarea>`'s, `<title>`'s, `<style>`'s, `<xmp>`'s, `<iframe>`'s, `<noembed>`'s and
   `<noframes>`'s as text, a void element's end tag ignored, and text where it decides with its
   numeric character references, `&Tab;`, `&NewLine;`, `html!`'s escapes and `&nbsp;` decoded and a
   NUL ignored), and reports a loss only from the tokens it reads as the browser does. It stops at
   any other, whether `html!` writes it (a `<div>` in a `<p>`, a `<form>` in a `<form>`, a
   `<noscript>`) or markup placed with `raw` does: an end tag left out, one written otherwise than `</name>` (`</div ignored>`) or one
   that closes no element open (a `</p>` or `</br>`, which adds an element or, in an `<svg>` or
   `<math>`, closes it); an HTML element's start tag ending `/>`, which the browser opens; a
   comment a browser ends elsewhere than at its `-->` (`<!-->`, `<!--->`, one with `--!>` in it);
   a CDATA section outside an `<svg>` or `<math>`, or one not ended by `]]>`; a doctype other
   than `<!DOCTYPE html>`, which a quoted `>` in it ends early; where text decides (in such a form,
   in a table holder, after a first `<col>`, at the top level), a named character reference it does
   not decode, and any text that shows in a table, row group, row or column group or after a first
   `<col>`, a `<` that starts no tag among it too; an element HTML's
   wherever it lands written straight in an `<svg>` or `<math>`, which `html!` refuses; a `<!--`
   and a `<script` in a script's text that carry it past its first `</script>` and over an
   element, which the markup does not say was written as its text; in a `<form>` a table's
   reading would put in empty, any token before what it holds but a comment, a bogus comment, a
   `<!DOCTYPE html>` and a void element's end tag; a start tag the patch ends in before its `>` (`<col data-note='`
   at the end, which the browser drops with what follows its `<`, an end tag in its value too); an HTML `<image>`, which the browser reads as an `<img>`;
   a `<plaintext>`, and a `<noscript>`, whose content Firefox reads as text and Chromium and
   WebKit as elements; and an element the browser does not put where it is written: a table part
   outside a table, anything in a `<table>`, row group or row but its own parts, a `<script>`,
   `<style>` or `<template>`, anything in a column group but a `<col>` or `<template>` (a `<script>`
   or `<style>` there closes it), and text in any of them, an element that closes one open around it
   (a `<div>` in a `<p>`, an `<li>` in an `<li>`, a heading in a heading, an `<a>` in an `<a>`, an
   `<svg>` or `<math>` between them too, since only a cell, caption, `<object>`, `<applet>`,
   `<marquee>` or `<template>` keeps the outer one open),
   a `<form>` in a `<form>`, what a `<select>` holds but its options, an `<html>`, `<body>`,
   `<head>`, `<frame>` or `<frameset>`, and, after a first table part, a `<form>`, `<table>` or
   table part in an SVG or MathML integration point, and a `<template>` in one, past whose end tag
   Firefox, unlike the standard and the other engines, reads the rest of the patch as a body's. There it
   reports a loss found before and otherwise logs a warning naming where it stopped, so markup
   written through `raw` is checked only as far as these rules reach, and what a patch loses after
   one of them is found by neither the check nor `html!`. `scripts/lib/patch-generated.json` holds
   the check to these rules in 3,000 patches generated from a fixed seed (with characters past
   ASCII in names, values and text, character references, doctypes and text at the top level),
   which the smoke parses in all three engines, text included: it reports a loss only where an
   engine loses something, and where one does, reports it or says where it stopped; and the id
   check reports an element without an id or text outside one only where the engine's parse has
   one at its top level or loses something. Neither reads how deep markup nests: Chromium attaches
   an element nested deeper than 512 elements at depth 512 (measured in Chromium 156; Firefox and
   WebKit not checked), in a page as in a patch, which a recursive component (a comment thread)
   can reach.
3. <a id="limit-swapped-scripts"></a>`<script>` tags inside swapped pages do not run. Put behavior in a component's script.
4. <a id="limit-document-listeners"></a>Handlers run from one listener per event type on the document, so a third-party listener that
   stops an event before it reaches the document stops its handlers too, as in any delegating
   framework. Markup the runtime inserts (a navigation, a patch) waits for the modules its
   handlers name, so those handlers always run while their event is dispatched. On the first
   page, an event that arrives before its module (a click while the page still loads) gets the
   browser's default and no handler, as it would without JavaScript; the page loads its
   modules as module scripts that hand their exports to the runtime as they run, so their handlers are
   in before `DOMContentLoaded`, and this needs a person faster than the network.
5. <a id="limit-offline-fallback"></a>Offline is a fallback page plus cached versioned files, not offline data.
   A video does not play offline: the worker leaves a range, and the video or audio a player
   loads, to the network ([Choice 37](design/037-asset-ranges.md)).
6. <a id="limit-prefetch-reuse"></a>Hover and touch prefetch reuses a fetched page for up to 10 seconds (cleared after any form
   post). It keeps the 8 newest and aborts the rest (the request, or the body once it answered),
   so hovering does not hold pages for the whole session; with the browser's data saver on it
   fetches nothing. A route that is costly to draw says `prefetch = false`, or names a function
   of the route for the URLs that are (`prefetch = cheap`), and links to those carry
   `data-no-prefetch`.
7. <a id="limit-feed-write-rate"></a>A feed's write rate is bounded by Postgres commit latency on its feed row. Split hot data into
   several feeds.
8. <a id="limit-views-render-once"></a>`html!` views render once and own what they capture; read from `req` before building the view.
   A value borrowed from one the view owns is computed inside the markup:
   `html! { let shown = saved.as_deref().unwrap_or(typed); <input value={shown}> }`.
9. <a id="limit-stylesheet-support"></a>Component stylesheets support plain CSS with nesting.
   At-rule names match ASCII case-insensitively in both blocks and statements.
   The supported block at-rules are listed below:

| At-rules | Processing |
|---|---|
| `@media`, `@supports`, `@container`, `@layer`, `@starting-style` | Rules checked and classes prefixed as at the surrounding level; declarations in a nested rule stay declarations. Token breakpoints in `@media` are resolved at app startup. |
| `@scope` | Root and limit selectors checked and prefixed; rules checked as described below. |
| `@property` | Body copied raw, then required descriptors and supported syntax checked; registered names and references prefixed to the component. Not allowed inside a style rule. |
| `@position-try` | Declaration body copied raw; its dashed-ident name and matching references in `position-try-fallbacks` and `position-try` declarations in this file prefixed to the component, even before the definition. Not allowed inside a style rule. |
| `@keyframes`, `@font-face`, `@counter-style`, `@font-palette-values`, `@font-feature-values` | Bodies copied raw, without selector checks or class prefixes. Their names (animation, font family, counter style, palette and feature-value names) remain global: use component-qualified names when private. |
| `@page` | Name must start with the component's name and `-` (written by the author); body copied raw, including margin at-rules. The name remains global. An unnamed page or a name without that prefix is refused. |

   Raw bodies still compact trivia, and references to registered custom
   properties are renamed there too. Their nested block at-rules are copied raw (for example
   `@styleset` and `@top-left`), not independently checked against this list. The statement parser
   copies `@layer` without changing the name's case, and discards `@charset` in any case
   (the generated stylesheet is UTF-8).
   `@import` is refused because it loads a stylesheet the component does not own;
   `@custom-media` is refused because tokens define breakpoints. Unrecognized rules such as
   `@namespace` and `@document` are refused outside raw bodies; put them in the app's global
    stylesheet. At-rule names must match whole names, not prefixes: `@supports_other` and
    `@layer_other` are not supported. Unknown statements are refused even inside raw bodies.
    Escaped or non-ASCII at-rule and class names are not supported.

   The macro, the startup custom-property check and a view's check of what its stylesheet loads
   share [CSS Syntax Level 3 tokenization](https://www.w3.org/TR/css-syntax-3/#tokenization).
   URL payloads are opaque, even with escaped names, and comments between tokens are not spaces.
   Source spans keep the original UTF-8 bytes: for a quoted `url()`, the function span ends at
   `(` and all following whitespace is trivia (including both bytes of CRLF), rather than
   absorbing all but the last whitespace code point as the spec algorithm does. A comment before
   the quote takes the unquoted URL path, not the quoted function path. The macro refuses
   mismatched block delimiters, bad strings and bad URLs instead of letting browser recovery
   consume later components. Static CSS is checked as UTF-8, with one leading BOM removed
   at decoding, not treated as whitespace elsewhere. Startup checks literal `var()` reads
   in declaration values (including declarations directly in `@scope` and in recognized
   page-margin at-rules with no prelude) and operands in recognized `@container` size features.
   Bare declarations inside a grouping rule directly under `@scope` are not checked:
   Chromium drops them, though Firefox and WebKit keep them. Chromium also drops `.b` in
   `@media all { --ink: red; .b { color: var(--ink) } }` directly under `@scope`. The scanner does
   not reproduce that selector error recovery.
   Put those declarations inside a style rule within the group for all three browsers.
   The scanner checks operands only when a size feature occupies the name slot of a colon
   or range comparison, not when it merely appears in an opaque condition. The scanner does
   not parse the operand's value grammar: it checks the read in `(width > flag var(--x))`,
   for example, even though browsers retain that condition without matching it. It does not
   check style or scroll-state query preludes or arbitrary at-rule conditions. It skips the
   whole lookup if it has a fallback, including `var({--x}, var(--fallback))`.
   Blocks in a custom-property value and the invalid `ident: { ... }` form do not declare
   properties. The check does not validate descriptor
   values in a global stylesheet or infer whether a selector matches; for example, a global
   `@property --x { syntax: "<length>"; inherits: false; initial-value: red }` is counted
   structurally even though a browser drops that registration.

   A registered custom property's name is prefixed only where it names that property: in its
   registration, declaration names, `var()` and `inherit()` lookups (also inside container
   size queries and `if()` conditions), style queries,
   `@supports` declaration tests, and property lists in `transition`, `transition-property` and
   `will-change`. An `attr()` name or a bare dashed identifier in another namespace is not a
   custom-property reference. This leaves anchor, container, timeline, view-transition and
   font-palette names unchanged, even if they share a spelling with a registered property.
   A name computed at runtime, for example one built by a script or supplied by `attr()`, is not scoped.
   This includes CSS-only lookups such as `var(var(--missing, --t), 1px)` and
   `var(if(else: --t), 1px)`, where a fallback or branch supplies the name. A literal
   `style()` test is scoped when it supplies an `if()` condition through a result slot of a
   [CSS arbitrary substitution function](https://drafts.csswg.org/css-values-5/#arbitrary-substitution-function):
   a `var()`, `inherit()`, `attr()` or `env()` fallback, a nested `if()` branch value, or a
   `random-item()` choice. This does not infer conditions assembled at runtime, follow
   argument boundaries built by CSS spread syntax, or treat ordinary values as tests.

   A `@position-try` name, like an `@property` name, starts with `--` and uses ASCII letters,
   digits, `-` and `_`, without `__` (reserved for the component prefix). References can use
   CSS escapes. The scoping pass prefixes only names defined in this file. The values of
   `position-try` and `position-try-fallbacks` are read as
   [CSS Syntax](https://www.w3.org/TR/css-syntax-3/#tokenization) tokens, and only an ident
   token equal to a local name is renamed, where the value takes an option: at its top level,
   in a `var()`, `env()`, `attr()` or `inherit()` fallback, and in an `if()` branch's value. A
   lookup's name and an `if()` condition (`style(--x: 1)`) are not option names, a dashed
   function token (`--x()`) calls a custom function, and strings, URLs, anchor names, other
   functions' arguments and unrelated declarations are not position references. The macro
    matches whole names from the source before normalizing whitespace and comments as in
    other declarations. In an unprefixed option such as `--externa\6c  flip-block`, the first
    space terminates the hex escape and the second remains a separator.
   A registered custom property with the same name does not rename an option, but its `var()`
   lookup still gets the property prefix. A name carried in a custom property's value is not
   rewritten as a position option.
   [CSS Anchor Positioning](https://www.w3.org/TR/css-anchor-position-1/#at-ruledef-position-try)
   gives position options a tree-scoped namespace, not a selector-scoped one: all Corten
   components share the document tree, so prefixing prevents collisions. This does not make
   anchors component-local. The older raw global namespaces stay global rather than silently
   renaming names that apps can already share through global CSS or font files; revisit that
   policy when an app needs checked private names for them.

   An `@scope` with no root is refused because its implicit root is outside the component.
    Each selector must match only elements that have one of the file's classes or are inside
    one (by a descendant or child combinator; `+`, `~` and `||` from the class's element lead
    outside it), directly or through every selector of an `:is()` or `:where()` the browser
    keeps. A class inside another function only filters, though it is still prefixed. A nested
    selector is relative when it starts with a combinator or contains no `&` delimiter, even
    in an invalid arm; only a matchable `&` supplies an anchor at its own position. The same
    check decides whether an `@scope` root is owned; if it is not, each selector in its body
    must pass on its own. An inner root under an unowned scope supplies proof for its body only
    if it requires a class on its element or an ancestor: neither explicit `&` nor implicit
    nesting can borrow proof from a style rule there. An owned scope bounds its nested scopes.
    The check does not implement the full selector grammar, so a selector it cannot show
    is owned does not compile. For instance, it does not infer that the `:not(::before)`
    arm of `@scope (:is(.list, :not(::before)))` cannot match; remove that arm. It recognizes
    direct pseudo-element arms, including `:/**/:before`.
   The `to (...)` limit is prefixed as any selector is, so a class in it is one of this
   component's: a limit can stop at this component's own classes, never at a nested component's
    root by naming that component's class. A limit does not supply proof of ownership.
   Every component listed in `App::components` is in one file, whether or not a page uses it: the
   item page's `components.css` (the hidden rules, tokens, two themes, two densities, utilities
   and six components) is 6,955 bytes, 1,573 brotli (measured). `Area::components` moves the components only some pages render into a file
   linked from those pages, and from the patches their handlers answer
   ([Choice 47](design/047-patch-brings-area-styles.md)); the split is by URL prefix, chosen by the app,
   not detected from what a page renders, which would cost every render.
   The lists are written by hand. `corten check` reads the source for a component with a
   stylesheet, script or view that no array names (a `COMPONENTS` list, `.components(&[..])`),
   and a debug build refuses a page, or a patch, that draws one its handler's area does not get. The scan sees names,
   not whether a list reaches `App::components`. A build-time check could do more for a child
   whose type `html!` knows (an inherent constant on each component, `None` for a hand-written
   `Render`, walked at startup), but not for a generic child, whose type is known only where it is
   drawn. It is not built, and the scan answers the reported case, a styled component no list
   names
   ([#980 Check at startup that a listed component's styled children are served with it, so the list check runs in every build and covers areas](https://github.com/corten-run/corten/issues/980)).
10. <a id="limit-tested-browsers"></a>`corten-ui` is tested in Playwright's builds: Chromium
    161.0.8219.4 (revision 1260), Firefox 162.0.1 (revision 1589) and WebKit 27.2
    (revision 2413) in Playwright 1.66.1.
    Its popups are placed by the design system's CSS with anchor positioning (Baseline since
    January 2026); a browser without it shows them where `popover` puts them by default, centered.
    Tabs are horizontal.
    Its names in the page are prefixed (`ui.combo_box.js`, `data-scope="ui-combo-box"`) through
    `[package.metadata.corten] scripts = "ui"`, so an app's own components never collide with
    them. Two of an app's own scripts with one file name are a startup error that names both.
11. <a id="limit-caller-types"></a>A route's type says who may use it ([Choice 27](design/027-caller-types.md)), not which record:
    a check that depends on the record (the author) stays in its handler, a check the compiler does
    not see. A caller may depend on a record the address names for every route of a module (a team,
    an organization), read with `Params::of`; that the routes it is used on have that address is
    checked when a request reads it, a 500, and not by the compiler. That an area's or an API's
    routes are under its prefix is checked when a routes module that holds the prefix's struct expands, `cargo check` included;
    a route given to `Area::route` or `Api::route` by hand, or by a routes module whose prefix's
    struct is in another module, is checked by a `const` assertion in a generic method, which
    the compiler evaluates only when it generates the code that calls that method. So is a route
    that says `patches`, mounted by hand or by its routes module, against the kind of the `get`
    handler it is given ([Choice 50](design/050-patch-routes.md)), and so is the shape of a hand-written
    `Route`'s path. Those assertions fail any build that generates the code that mounts the route:
    `cargo build`, and `cargo test` when something it builds reaches the mount, a test, a
    doctest, an example or a library's own public non-generic code, which it builds for the
    doctests and the binaries, as the template's `app()` in its library is. `cargo test --lib`
    builds only the library's test binary, which generates what its unit tests reach, so it fails
    when a unit test reaches the mount and not otherwise. They do not fail `cargo check`, clippy
    or rust-analyzer, which generate no code, nor `cargo test` in a crate whose only mount is in a
    binary's `main`, since a binary's test build never generates `main`'s callees. `corten check`
    builds every target (`cargo build --all-targets`) after clippy and before the tests, so it
    fails such a crate as `cargo build` does, and one whose mount only a bench's own `main`
    reaches
    ([#1429 corten check misses a mount's const assertion when only a binary's main mounts the route](https://github.com/corten-run/corten/issues/1429));
    a mount only a feature the check does not turn on reaches is evaluated only by a build with
    that feature. `Refused::sign_in`'s 401 to a
    data client carries no `WWW-Authenticate`, short of RFC 9110 (15.5.2), since a session cookie
    has no HTTP authentication scheme to name; a lookup that also takes a token should answer a
    wrong one with `unauthorized`, which carries one.
12. <a id="limit-fixed-stages"></a>The app's own steps run at one place in Corten's fixed order of stages
    ([Choice 28](design/028-fixed-stages.md)), not as hooks at several: a step that must see the raw
    request before every stage is a tower layer around the whole app (`.layer(l)`), and there is
    no step for one route, whose needs are its handler's arguments and return type. A route
    takes every stage; with `unstaged`, none; or, with `without(..)`, on a read or a write, every
    stage but the ones it names of `deadline`, `error_pages` (outside an API), `compression` and
    `allowed_origins` (in an API) ([Choice 28](design/028-fixed-stages.md)). The middleware, the security
    headers and the cache rule have no word: a route that needs a stage but not the app's
    middleware says `unstaged` and gives itself the rest, and a route without `deadline` is
    refused at startup where a middleware runs for it. Planning a buffered JSON or fixed text read
    changes where the fixed work runs, not what a route may omit. Missing context now fails
    ([Choice 28](design/028-fixed-stages.md)), but it does not change which stages a route takes. A
    route that names words is held to an unstaged route's limits on where it is declared and
    what its path can reach ([Choice 28](design/028-fixed-stages.md)). Its handlers may read a body only
    while it keeps `deadline`. The same-origin check on a write goes only from a route outside an API
    whose one handler is a `post` that cannot learn who is asking (`without(same_origin)`), so no
    route of the app's own takes a post from any site and knows its visitor in the same request; and
    from a relay whose handler passes the request on to a server that makes the check
    (`unchecked_origin`), which Corten cannot see it do. Such a relay answers no path that another
    area's or API's prefix or another route of the app's holds in any spelling Corten reads, and is
    a 404 for one that servers read differently, a literal `%25` before two hex digits among them
    ([Choice 28](design/028-fixed-stages.md) has the list).
    An unstaged route has
    no same-origin check, deadline, middleware,
    error page, security headers but `nosniff`, `sandbox` and, under `Policy::hsts`,
    `Strict-Transport-Security`, cache rule but `private` on a
    cookie, or allowed origins, which its handler gives itself if it needs them; the host check
    and, under an API's prefix, the API's JSON for a failure stay; it answers reads only; a wrong
    method or a missing suffix at its path is a plain 405 (501 for a method no route in the app
    has) or 404 (the API's JSON under an
    API's prefix), a failure elsewhere is sent as its handler made it (plain text, not Problem
    Details), and a panic is logged and answered 500 (plain, or the API's JSON under its prefix).
    A router served with no `App` (`Router::of`) has the same stages in the same order, and its routes
    the same words. A tower layer goes around it as around an app (`Alone::layer`).
13. <a id="limit-protocol-switch"></a>Corten's `Upgrade` extractor switches WebSockets or
    relays only over HTTP/1.1 on a connection of Corten's: that of an app `serve` serves, or of a
    `Server` given the app, the router taken out of it (`corten::Serve`), an API with no app
    (`Router::of`) or a tower service that holds such a router. An API served with no app holds a
    switch to its `Policy`'s origins, and its own, by the check one in an app meets. A router
    alone is offered no tunnel: the connection refuses its `CONNECT`, as a tower service's,
    before the router or a layer around it has the request, since `App::connect`'s handler may
    open its connection to the target before it asks for the tunnel. A tower service with no
    Corten router switches nothing: the extractor it may call answers `500` for want of the
    stages that hold a switch to the app's origins. That guards against a mistake, not against a
    service that puts an `App`'s `Signal` in the request on purpose, which is then held to that
    app's origins. Not chosen: a public call that takes the socket from any request. A browser's
    switch is held to what a write is, and a service with no `Policy` has no origins to hold it to.
    An app that needs the socket from such a service reopens this, for an admission that carries its
    own origin rule. HTTP/2's extended `CONNECT` is not supported. On Corten's connection a helper's
    work starts only for the final 101 the connection sends after middleware. It must carry this
    request's `Switch` and the helper's selection; a `Switch` dropped, replaced or lost to an error
    or a panic starts nothing. An invalid helper 101 gives an empty 500 and closes. The connection
    proves where the request ends and flushes the 101 without content or framing headers before
    handing over the socket ([Choice 78](design/078-own-http1.md)).
    Frames, message limits, buffering, per-message checks and how long
    the connection may sit idle are the WebSocket library's and the route's, though
    `App::send_timeout` still ends a write the client makes no room for. `App::header_timeout`
    no longer applies and the deadline covered only the handler, so a switched connection on which
    neither side sends stays open until the route ends it. It still counts against
    `App::max_connections` until then: the cap's permit is held by the watched socket, not by
    the HTTP connection, which ends at the switch (hyper's permit was fixed by
    [#1249 max_connections does not count a switched connection: a WebSocket or CONNECT tunnel releases its permit when hyper hands off the socket](https://github.com/corten-run/corten/issues/1249)).
    So a route that accepts switched connections must end idle ones (a deadline from the last
    frame the client sent, with pings so one that only listens answers) and should bound how
    many it keeps: otherwise sockets no one uses take the cap from every other request. The work
    on a switched connection is told when shutdown begins. It is not waited for, and its socket is
    not cut at the grace: a server cannot know when such a socket is done, and only the app's code
    can end its protocol cleanly. An app that needs its server to do either reopens this.

    Each protocol switch or CONNECT callback has its own `Signal` state, which aborts with
    `Abort::Shutdown` at the first of two: the process's drain, which it observes directly,
    or the stop of the server that accepted its connection, which is that server's `stop`
    future resolving or its serving future being dropped. Another server in the process that
    has not stopped leaves it as it was. The signal keeps its server's stop in the place it
    keeps its values, so a handoff moves it there and allocates nothing for it (it joins the
    list, with an allocation, only once the callback's own code keeps a value on the
    signal), and a request's `Signal` is no larger. The handoff takes no lock: the
    connection says whether it had heard the stop, and work it had not reached is given a
    receiver whose change the signal reads when the work asks (`Signal::is_aborted` takes
    the signal's own lock and loads the server's channel once, writing nothing sockets
    share: about 10 ns measured in the library, with one thread and with eight, where a
    request's check is one load). It subscribes only while code waits for shutdown, not
    simply because a connection switches, and no task is spawned to tell it. Each such wait
    of handed-off work allocates once, for the two waits it holds, so the future of a wait
    on any other signal stays the size it was; work that waits in a loop keeps one wait
    across it (`std::pin::pin!`). A retained copy still sees either after the callback
    returns; receiving it late does not hide one that has already begun, and work handed off
    while its server drains starts with a signal that has aborted. The server's future
    returns inside its grace without the callback: the socket closes, and gives back its
    place under `App::max_connections`, when the callback drops the `Stream`. Work meant to
    outlive the server that accepted its socket waits on a stop of the app's own (a
    `tokio::sync::watch` set after `corten::shutdown_signal()`, say), not on the callback's
    `Signal`; the callback is a task of its own already, so it spawns nothing for that.

    Only an admitted authority-form HTTP/1.1 `App::connect` request can
    open a tunnel, and only with its final `2xx`, sent without content or framing fields
    ([Choice 78](design/078-own-http1.md)). The app authorizes the destination and port. An app's
    final `101` to `CONNECT`, an unadmitted `2xx`, or a `2xx` without this request's
    acceptance becomes a closing, empty, non-cacheable `501 Not Implemented`. Other refused CONNECTs keep their status and close, as RFC 9931
    section 8 requires. Corten flushes the refusal before closing. For a replaced `CONNECT` or invalid `101`, the access event records
    the wire status if access logging is enabled; otherwise a `corten::h1` warning gives both
    statuses. A registered CONNECT callback starts only when the final success still carries the
    acceptance for that exact request. The app bounds idle tunnel work and uses the callback's
    shutdown `Signal`, as on a protocol switch.

    There is no tunnel without an `App` (above), and `Router::of` has no `.connect` (2026-12-31): no
    app needs one, and an `App` given to a `Server` already offers it. An app that needs one lifts
    this limit
    ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
    What is built then keeps three rules:

    1. One admission rule. The router's one authority-form endpoint admits the tunnel, after the
       host check, the same-origin check and the app's middleware, and the request's framing is
       checked there and in no second place. Every connection offers its socket for a well-formed
       HTTP/1.1 `CONNECT`, with no setting to turn that on: a `Server` cannot see inside its
       service, so a setting could only disagree with what is there. The setting is weighed again if a
       service with no router mishandles a `CONNECT`, or if the offer costs an `App` with no
       endpoint more than the setting is worth. A target that is not `host:port`, or a bad `Host`,
       stays the connection's `400`.
    2. An explicit claim. Only `Connect::tunnel` takes the socket, and only the endpoint makes a
       `Connect`. A service with no Corten router is then asked about a `CONNECT` and can claim
       nothing: its `2xx` or `101` is sent as the closing `501`, any other status as it is, and
       the connection closes.
    3. The stop is the owning server's. The callback's `Signal` aborts as it does under an `App`
       (above), with no second hook and no other `Abort`.

    [The design as last written](https://github.com/corten-run/corten/blob/952c2f9b4496f10f5d1352e9b49d139511fd07e3/docs/router-layers.md#handoff-steps)
    lists the tests and what the change breaks.
14. <a id="limit-http1"></a>Connections are HTTP/1.1. An app with live streams needs an HTTP/2
    proxy or CDN even when it ends TLS itself. The connection bounds, measured tradeoff and
    reopening criteria are in [Choice 25](design/025-axum-router.md), protocol step 2; configuration
    is in [Deploying](guide/deploy.md).
15. <a id="limit-script-comments"></a>A component script's comments are removed by a scan that knows strings, template literals
    and regular expressions but is not a JavaScript parser. Where only a parser could tell a
    division from a regular expression (a `/` after a statement-level `}`, after `++` or `--`, or
    starting a line after a value, as after `continue` or `let t`), the script is served as
    written, comments included: correct, only larger. None of the repo's scripts is; of 1,230
    third-party files with comments, 161 (mostly minified bundles) were.
16. <a id="limit-json-numbers"></a>JSON numbers have one form, serde_json's, in responses, feeds and agent output: a whole float
    keeps its fraction (`2.0`), where JavaScript's `JSON.stringify` writes `2`. There is no switch
    to JavaScript's form: a second form would split the surfaces and still not give canonical bytes.
    Text that must match another service's is the app's own (`Raw`, or serde_json's `RawValue`
    where `Serialize` writes it), and a shared checksum is over RFC 8785 (the app guide, Numbers in
    JSON).
17. <a id="limit-empty-file-input"></a>A file input left empty is no file to `Upload`: the browser sends a part with an empty file
    name and no bytes, which `FormData` keeps as an empty `File` and `next_file` passes over. A
    route cannot tell that input from one the form lacks. Handing out empty files would make every
    handler that loops over files skip them to get the same answer, and a file the user did choose
    is never both nameless and empty, so the distinction is left out. A part with bytes is a file
    whatever its name.
18. <a id="limit-handler-props"></a>A handler passed to a component as a prop (`on:sort={..}` on the kit's `SortHeader`) is typed
    by the prop, not by the element the component puts it on: its `event` is an `Event` and its
    `target` an `HTMLElement`, so its script narrows (`event instanceof MouseEvent`) where an
    `on:click` written on an `<a>` declares `MouseEvent` and `HTMLAnchorElement`. Typing a prop by
    the event and element it lands on would make each prop name its element's type, and the
    arguments the call passes (a column, as a Rust type) are checked either way. A handler meant
    for such a prop takes the wide type too (corten-ui's `rows::sort` and `ordered::link`, which
    the kit's pagers take as `on:link`), so written on an element of its own it accepts any
    element: `ordered::link` on a `<button>` compiles, is reported in the console, and does nothing.
19. <a id="limit-permissions-policy"></a>The `Permissions-Policy` a document is sent (`Feature`) is enforced by Chromium-based browsers
    (measured in Chromium 160: with the location granted, `geolocation=()` refuses it). Firefox 162
    and WebKit 27.2 gave the location under the same header (probed), so in them the features it
    denies are the browser's to grant, as before. Chromium on Linux, without Web Bluetooth, logs one
    warning a page load for the `bluetooth` name.
20. <a id="limit-shared-caches"></a>A shared cache in front of the app must key on `Vary` (RFC 9111). One URL answers a page's
    document, a client navigation, a form and a data client's JSON, so a native app or an agent
    reads the screen the browser shows at the address the browser shows, and only the document is
    ever sent public. A cache that keys on the URL alone hands that document to the other three: the
    runtime sees no `corten-page` and loads the URL as a whole page, and a data client gets HTML for
    JSON (measured with nginx `proxy_ignore_headers Vary`); nothing private is stored either way. A
    data URL of its own per page would double every route and link to spare a cache setting: nginx
    keys on `Vary` by default, Cloudflare's Cache Rules can since July 2026, and CloudFront keys on
    the headers its cache policy lists, so the deploy guide names the setting for each instead.
    Corten cannot see which cache is in front, so this is not checked; an app behind one that cannot
    key on `Vary` serves its data clients from `App::api` routes, whose URLs are their own.
21. <a id="limit-etag"></a>The `ETag` of a page route's answer is a 64-bit hash of its body, its `Content-Type`, its
    `corten-*` headers and whether a shared cache may hold it
    ([Choice 98](design/098-tag-says-who-holds-it.md)), made with the standard library's `RandomState`, keyed randomly when the
    process starts (SipHash 1-3 today; the standard library promises a keyed hash that resists
    chosen collisions, not the algorithm). Two pages chosen independently of the key and of any tag
    share one, so that a client keeps the one that changed, with a probability of about 2^-64 if
    SipHash 1-3 behaves as a random function. Among many such pages of one process the chance that
    some two do grows with the square of their number: about 3 in 10^8 for a million, and 2 in 5 for
    2^32. A body of 1,024 bytes or more is folded under a second secret key before the hash reads
    it, which adds at most 2^-128 to the chance for each such pair. For pages chosen after seeing
    tags, what the folds add grows with the square of the tags seen, and what a client could gain
    by it has not been analyzed ([Choice 101](design/101-page-tag.md)). A tag from another process does not
    match: after
    a restart, or behind a load balancer that sends a client to another instance, the page is sent
    whole, as it was before pages had tags. WebKit 27.2 sends no `If-None-Match` on a reload or a
    `fetch` (probed), so the runtime's navigations there always get the whole page. A `GET` that
    does not explicitly accept a non-identity coding and sends no `If-None-Match` gets no tag:
    for a client like `curl` or a benchmark, the hash would be work for nothing. A CDN that fetches
    pages without asking for a coding gets no tag to revalidate them.
    What counts is the header as it reaches the app: behind a proxy that takes `Accept-Encoding`
    off, a browser that holds no tag is never sent one (one that still holds a tag names it, and
    is answered when the proxy passes `If-None-Match` on too;
    [deploying](guide/deploy.md#response-compression)).
    With `compress`, only explicitly named codings Corten can send count.
    Without it, any named non-identity coding with a positive weight counts, as does a positive
    `*` (it allows unlisted codings, RFC 9110 section 12.5.3). An absent or empty
    `Accept-Encoding` does not count in either build. A body of exact size the app did not hand
    over whole (its own `Body::new`, a request body sent back) is read for a tag only for a
    request whose `If-None-Match` names one (or is `*`), and only when its exact size is at most
    2 MiB, the default of `App::body_limit` (a fixed bound: it does not follow the app's setting,
    which is raised for uploads, not answers). So a conditional request makes Corten read at most
    2 MiB of such an answer, and the frame that crosses it if the body goes on past the size it
    gave. A body read in several frames is gathered in a buffer that grows as it is read, so the
    allocation can be about twice what it holds (more for a moment as it grows), and it is kept at
    that size until the answer has been sent. A larger body is not read: it goes out as it does without the condition,
    untagged and uncompressed, its head before its last byte and its trailer frames kept, so a
    request for it is never answered `304`. An app that knows such a body's version can send its
    own `ETag` and answer the condition itself
    ([#3120 Bound the memory a conditional request makes Corten read from an exact-size body it does not hold](https://github.com/corten-run/corten/issues/3120)).
    `*` names any current answer (RFC 9110 section 13.1.2), yet such a body is still read to tag
    its `304`: a `304` without a validator has a cache that holds one untagged copy freshen it
    (RFC 9111 section 4.3.4), and an untagged copy is what an unconditional request for such a
    body leaves in a cache. Over 2 MiB, `*` gets the untagged `200`, as it does for a stream or
    any other answer Corten does not tag, though RFC 9110 section 13.1.2 asks an origin for a
    `304` there: Corten answers `If-None-Match` only with a tag it made.
    On a successful read, the answer waits until the body ends (its trailers too), loses its
    trailer frames and `Trailer` header, and is sent uncompressed as read, as it is without the
    condition. The read has no deadline of its own (a body that never ends holds its head back
    until the client leaves). A body that fails while read, or goes on past 2 MiB after giving a
    smaller size, gives an empty `private, no-store` answer instead. An accepted coding, an
    unconditional `HEAD`, or an `If-None-Match` that names
    no tag (empty, commas alone, a list that does not parse) leaves it untagged and unread, so its
    head is not held back and the body keeps its trailer frames for whatever relays it (Corten's
    HTTP/1 connection does not send an answer's trailers). An event stream of that kind is not
    compressed either
    ([#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560)).
    Why not infer a coding or a validator from the length? Two different representations can have
    the same length. A custom body may have bytes ready, wait indefinitely, or still have trailers;
    its size hint distinguishes none of these. App-supplied whole bytes already take the buffered
    path. A received request sometimes fits in one socket read: making that case a whole response
    would make the coding of an echo depend on how its request arrived. Bytes buffered by the
    conditional tag read are not proof either: coding just those would make a tag miss select a
    different representation from an unconditional request.

    In `an_unheld_exact_body_is_read_for_a_tag_only_when_the_request_names_one` at `7205a01c34`,
    the 4,096-byte cacheable custom-body control's unconditional gzip-accepting GET and
    HEAD returned without a generated tag, even with the producer pending (500 ms virtual
    deadline). A nonmatching tag on the ready GET returned all 4,096 bytes, a generated tag and
    no trailers; asking again with that tag returned a bodyless 304. Keep the unconditional
    answer untagged rather than pay that read before headers. An app that already knows the
    representation version can send its own `ETag` and handle the condition itself; Corten's
    generated-tag stage leaves that validator alone.

    An app declaration cannot insert a content coding inside an already-applied transfer coding.
    The client removes the transfer coding first. Decoding and reapplying a known transfer coding
    would require a decoder and another encoder for an app-owned transform, and still could not
    handle unknown transfer codings. Nor can a saved coded copy prove which
    representation a middleware used to produce the current wire body: slicing either the wire
    bytes or the original asset would guess at range offsets and the validator
    ([Choice 37](design/037-asset-ranges.md)). Keep the whole response; bare chunked framing alone is
    not a transformation. In the two 4 KiB wire fixtures from
    [#2562 Compress only bytes Corten can safely transform](https://github.com/corten-run/corten/pull/2562),
    rerun at `7205a01c34`, the custom and gzip-transfer-coded replies measured 4,765 and 4,831 bytes respectively
    (one complete HTTP/1 answer each, Date and ETag masked, both decoded payloads checked).
    The earlier smaller replies withheld the head or put the codings in the wrong order.

    `Content-Digest` and `Repr-Digest` cover the content and selected representation data,
    respectively ([RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html)). Adding a content
    coding changes those bytes. Keep an answer with either digest field, in its headers or
    named in `Trailer`, unrecoded rather than
    pass a digest for the old bytes, discard the app's integrity information, or guess which
    digests to recompute. The paired gzip tests use a held 2 KiB success and a passed-through
    failure: without a digest they decode to the original bytes; with either digest they keep
    the original bytes and header. Compression checks the final response fields, including on
    kept hits: middleware can add a digest without replacing the stored body. For a small
    response head (16 distinct names or fewer, a conservative cap rather than a measured
    crossover) it compares the distinct field names once; for larger heads it looks up the
    three names instead. In either case it reads every `Trailer` line until it finds a digest.

    An otherwise taggable `HEAD` whose body Corten holds gets a weak
    `ETag` in both builds even without an accepted coding or `If-None-Match`. The tag cannot match
    a stored untagged `GET`, so the cache should consider that copy stale even if the new answer
    has the same `Content-Length` ([RFC 9111 section 4.3.5](https://www.rfc-editor.org/rfc/rfc9111.html#section-4.3.5)).
    A generated tag distinguishes a compression opt-out from the same body without one. When
    middleware adds `no-transform`, a cache must replace its old coded body, not keep it after a
    `304` drops `Accept-Encoding` from its `Vary`.
    A file of a type compression does not vary on (a PNG, a PDF, `no-transform`) is tagged for
    every other client, since its `304` saves the whole body. Its `Vary` does not name `Accept-Encoding`, though
    whether it carries a tag depends on it, so a shared cache whose fetch of a public file accepted
    no compression and named no tag keeps a copy it cannot revalidate: a whole fetch, never a wrong
    answer. A `Public` file of 1,024 bytes or more from a route of files is kept by the app, and its tag
    is made once for as long as it is kept, for the requests the kept copy is given to
    ([Choice 70](design/070-kept-pages.md)): a `GET` with no cookie but the time zone's and no
    `Authorization`. Any other is hashed on each such request (a private file, one over an
    eighth of what the app keeps, one from an unstaged route, a kept one asked for with a
    cookie or by `HEAD`, one whose route left the store out or whose URL is new to a full
    store), about 1.3 instructions a byte of a long one ([Choice 101](design/101-page-tag.md); 2.5 before it,
    when a 1 MiB PNG `Media` took 2,645,906 instructions a request on `f56bef59` where it took 20,824
    on `cdce43c7`, callgrind, release build, five runs, ranges under 0.01%), so a large file whose URL can name its
    content is better sent `Public::immutable`, which is never tagged. Other headers of the app's
    are not in the tag, so one that only some answers at a URL carry (`Content-Disposition`) stays
    on a cache's copy after a `304`. An app value drawn at random for each render (a token in the
    markup) makes a tag that never matches and still costs its hash; Corten skips the hash for its
    own (the nonce, a submit key), which saves time only. For a key placed as `raw(..)` markup,
    it skips the hash in any answer of a staged route, text and a bare `Json<T>` included, when the
    key was made with `req.rendered`, which marks the request; a key rendered bare with
    `to_html()` is seen only in an answer that may be `Public`, whose handler is watched for one:
    `Public`, a page or JSON answer (`HtmlResponse`, `JsonResponse`) or an answer type of the app's
    own, which the handler may replace with a `Public` one it converted, and `NoStore` or a tuple of
    headers around any of them, as the [forms guide](guide/requests-and-forms.md) lists them.
22. <a id="limit-multipart-overread"></a>A multipart body is read up to 64 MiB past its limit, what a file the handler passes over
    included, so the browser is answered with the form's message rather than a reset connection.
    Each such request holds its connection and searches what it reads for the next boundary, which
    the client chose along with the bytes. The search is `memchr`'s substring search (no crates
    under it): linear, as a byte-by-byte search is, but 4.5 times as fast on plain bytes, 35 times
    on `\r`, 23 times on `\r\n` and 2.3 times on the delimiter less its last byte, repeated (the
    search alone over 60 MiB, release, medians of 7, in 16 KiB pieces). The client picks the pieces
    too, and a piece has a cost of its own, kept small: what is held of a piece is joined to the
    next, a piece under 1 KiB in room that is reused, and a part's headers are searched once, so
    1 MiB of `\r` sent a byte at a time takes 846.6M instructions and 250 heads of 8,000 bytes
    1,972.7M, where the reader this one replaced took 1,221.6M and 42,531M (callgrind, release, the
    counts taking in the benchmark's making of each body). So a request that keeps sending is
    bounded by its size (its limit plus 64 MiB), not by a time, unless it falls its idle time behind
    240 bytes a second ([Limit 14](#limit-http1)); one that stops for `Upload::idle` (a minute
    unless set) is let go, and `App::max_connections`, when set, bounds how many are read
    at once. A file read with `bytes_up_to` keeps its pieces of 1 KiB or more as they came (slices
    of buffers already held) and copies runs of smaller ones into one buffer, so a file sent a few
    bytes at a time holds about its size: 8 MiB kept in 1-byte pieces peaked at 21.7 MiB,
    against 277.7 MiB in the reader it replaced. A file under 64 KiB that came in one piece is
    copied out of it, since the piece can be a slice of a read buffer of hundreds of KiB that
    keeping it would hold. The end-to-end times, the other counts and peak memory are in
    [#897 Upload: a file passed over does not count toward the limit; the reader's cost no longer depends on how the body is cut](https://github.com/corten-run/corten/pull/897).
23. <a id="limit-csp-reports"></a>CSP reports (`Policy::report_to`) reach the app from Firefox and WebKit, in two shapes:
    Firefox 162 posts a batch in the Reporting API's format (`application/reports+json`, a list)
    with `Origin` set, and WebKit 27.2 posts each report alone as `application/csp-report` with
    `Origin: null` (probed; both say `Sec-Fetch-Site: same-origin`, so the write check lets them
    through). `security::Violations` reads both, since an app reading the Reporting API's shape
    alone would refuse every WebKit report. Chromium 156 (Playwright's build) queued its reports
    for a local endpoint and sent none, so its delivery is not tested. The old `report-uri`
    directive is not written: a browser that reads `report-to` ignores it, and the current
    release of each engine reads `report-to`, so the cost is older releases still in use (an
    older Safari or Firefox), which send nothing. `Violations` still reads the older shape, which
    a collector may forward. The route is checked at compile time: `report_to` takes a route only
    if it has a `post` handler in a module without `caller =`, since a browser posts without the
    visitor's session and a refused report is dropped without a word (a handler that takes a
    `Caller` itself is not seen). `Permissions-Policy` violations are not reported to the
    endpoint, and a trial of one directive beside the enforced policy is not built in: the
    enforced policy's reports show what a change must allow, and `report_only` tries the whole
    policy.
24. <a id="limit-sort-readers"></a>A form or link whose route reads a table's order that
    `rows::sort` drew takes that order only by naming the table (`ordered::send`, `ordered::link`,
    [Rule 3](#rule-handler-arguments)). Two kinds need no call: a form in the part read again around
    the table that posts, which `rows::sort` rewrites, and a form that posts without an `action` or
    `formaction`, which sends to the address it keeps. Any other that does not name the table sends
    the order the page was drawn with, and nothing notices (a kit pager must write `on:link`, but
    `on:link={None::<Handler>}` builds): the compiler cannot see which routes read the order, and
    the runtime cannot tell a form that should carry it from one that should not. A navigating sort
    header would close this at the cost of a round trip on every sort ([UI guide](guide/ui.md)). It
    lifts when a route's type says it reads a table's order, so markup that sends to it on a page
    that draws that table without the call does not build.

25. <a id="limit-wire-diagnostics"></a>A page cannot see what the runtime sent or received: no
    hook hands a script a submit's answer or a live stream's fragments as they came, so an in-page
    inspector of the payload a page received has no supported way in (a script that wraps `fetch`
    or `EventSource` before the runtime calls them is outside its contract). The browser's network panel shows
    each navigation and submit and its answer, after content decoding and only while it is open,
    and Chromium's shows an event stream's messages, the other engines' not checked
    ([Requests and forms](guide/requests-and-forms.md#seeing-what-went-over-the-wire)). An app
    learns its own outcomes from typed events its markup dispatches, from a submit's patch or a
    live fragment. So by design: a hook would cost every page a check on each patch and runtime
    bytes for an inspector few apps would show (Value 1), would have to define its own order,
    cancellation and redaction of the private HTML and form data it carries, and would be a second
    way to hear an outcome (Value 5), where the network panel already shows the wire (Value 2;
    [#1130 Expose opt-in browser diagnostics for action responses and live HTML patches](https://github.com/corten-run/corten/issues/1130)).
    It lifts when apps need the received payload in the page for their users, not their
    developers, or when Chromium's panel stops showing an event stream's messages.
26. <a id="limit-origin-scheme"></a>Without `Policy::hsts`, a write or a WebSocket handshake that carries no `Sec-Fetch-Site`
    (a handshake from Chromium, and any write from a plain-http page, to which browsers send
    none; on loopback HTTP Chromium 160 sent none on a handshake and Firefox 162 and WebKit 27.2
    sent `same-origin`, where this limit had said Firefox sent none; HTTPS handshakes were not
    probed) is
    checked against the request-target's authority, or `Host` when the
    target names none. Only the `Origin`'s name and port are compared, not its scheme: a
    plain-http page on the app's host passes against the app served over HTTPS
    ([#1212 A write or WebSocket handshake without Sec-Fetch-Site is checked against Host without the scheme, so a plain-HTTP page on the app's host passes against the HTTPS app](https://github.com/corten-run/corten/issues/1212)).
    The app cannot tell which scheme it is served over: a proxy or CDN in front usually ends TLS
    and sends plain HTTP on, and the app reads no `X-Forwarded-Proto`, which anyone can send to an
    app that does not list its proxies. With `hsts` the app says it is HTTPS only, and the
    `Origin` must then be `https` or loopback. It lifts when the app knows its scheme for itself:
    a forwarded scheme read only from the proxies `Policy::proxy` lists (as `ClientIp` reads
    `X-Forwarded-For`), or the connection's own TLS state when `serve_wrapped` ends TLS in the
    app.
27. <a id="limit-path-values"></a>A path parameter cannot carry a value its link would not read
    back as. A browser resolves a `.` or `..` segment away before it asks (the URL Standard, which
    reads `%2e` as a dot there too), so `/items/..` opens `/` and the `{*rest}` key
    `public/../private/x` opens `/files/private/x`; and the router has no segment for an empty
    parameter anywhere (`//posts` is another host to a browser, `/items/` matches no `{id}`,
    and `/notes//edit` matches no `/notes/{title}/edit`). So `.`,
    `..`, a `{*rest}` value with such a segment, and an empty path parameter are not
    written as they are by a `#[derive(Route)]` link: a debug build panics when the link is
    written, naming the route by its module path (`shop::url::Item`) and the field, and a release
    build writes `%FF` after the value (`/items/..%FF`, `/files/public/..%FF/private/x`,
    `/%FF/posts`), which no browser resolves and the route answers with a 400, since no parameter
    reads a value that is not UTF-8, and logs that as an error the first time for each route and
    field in the process, so a list that links a stored value on every row is one line, not one
    per link and render. A route is known by its name and module path, which leaves out function
    bodies, so two routes of one name declared in two functions of one module share their line. A
    refusal counts as that time only when the subscriber takes an error event of Corten's
    (`tracing::event_enabled!`), as Corten's default subscriber and one that filters by level and
    target do, so one written before the app installs its subscriber does not use it up. The check
    asks before the event exists, so a subscriber that filters on an event's message text or its
    line can disagree with it either way: a refusal it drops still uses up the one line, and one
    it would log may never be logged. Later refusals of a route and field read the list of those
    logged and do not wait on each other. The link opens no
    other page or file either way. A route that starts with a `{*rest}` refuses a dot segment after
    the value's leading `/` too (`/..`), though it writes that `/` as `%2F` (`/%2F..`), which no
    browser resolves: the refusal is kept, since it costs nothing where no value has such a
    segment and the value means a path above the route's. A value that only contains dots
    (`a.b`, `...`, `.hidden`) is written as it is. Empty segments inside a nonempty catch-all
    still read back (`/files/a//b`). A route's own path
    cannot have a `.` or `..` segment, or that text after a parameter: with `#[derive(Route)]`
    neither compiles, and a `Route` written by hand does not build with that text after a
    parameter in its `WRITTEN` path, or with a dot segment in its `PATH` where an area or an API
    adds it. A hand-written `Route` the app adds at its top level is not checked for a dot segment
    in its `PATH`, and the values a hand-written `write_href` writes are its own, which nothing
    checks. The check is where a
    link is written, not where a request is read: no browser sends such a segment, so a check on
    every request with parameters would cost them all to stop what no link sends, and a value
    decoded from a segment can hold `../` anyway (`..%2F`), so it would not make a parameter safe
    to use as a file path; an app that does that checks the value itself. Writing a link pays
    inside the pass that already encodes each value, which also says whether the value has a dot,
    so a whole-segment value pays a comparison of its length, and one of two bytes or fewer a look
    at its first byte. Counted with callgrind in a release build (1,000 and 11,000 links of one
    route, the difference over 10,000), at `076abde0` against `80dbd7db`, a link costs:
    `/items/{id}` 120 instructions against 117, `/{user}/posts` 128 against 131, `/{lang}/news`
    with `en` 114 against 113, `/feeds/{name}.xml` 125 against 121, three parameters (one a
    `u32`, checked on what its `Display` wrote) 525 against 506, and `/files/{*path}` with a
    29-byte value 178 against 170 without a dot and 270 against 170 with one (`sum.md`): whether a
    dot starts a segment depends on the bytes beside it, which that pass does not keep, so a
    `{*rest}` value with a dot is read again, eight bytes at a time. Where a page writes a link
    into an attribute, the check made the link too large to be inlined there at `9aee73ad`, which
    cost the item page's `render_cost` run about 27M instructions of 28,365M; checking a value of
    two bytes or fewer out of line (`ce50dab8`) inlines it again, and at `076abde0` the run counts
    28,366.4M, 28,359.7M and 28,368.4M against 28,346.8M, 28,362.2M and 28,356.3M at `80dbd7db`:
    the ranges overlap, and the medians are 10.1M apart, less than the 15.4M between
    `80dbd7db`'s own runs.
    An app whose slugs, names or file keys come from people refuses these values where it stores
    them, so its links never reach the check.
28. <a id="limit-keep-place-identity"></a>A navigation that keeps the user's place (a
    `data-keep-place` form or link, or a page reading itself again for `ReadAgain`) restores
    focus by the control's own id, else by its name (and value for a checkbox or radio) and its
    index among the matching controls inside the nearest ancestor with an id, else `<main>`.
    Inputs of `type="hidden"` are left out of that index. Disabled controls, ones with the
    `hidden` attribute and ones inside an `inert` element are counted, so a preceding control
    entering or leaving those states does not change the index. The control at that index is
    focused if it can take focus; if it cannot, or the ancestor still holds matches but no match
    at that index, focus is not restored. Only when nothing under the ancestor matches (the
    ancestor is gone, or every match in it) is the control looked for in `<main>`, at the index it
    had there before the swap. Without the control's own stable id, inserting, removing or
    reordering matching controls ahead of it can leave focus unrestored or move it to another
    control, and a matching field that switches to or from `type="hidden"` across the swap counts
    as inserted or removed. Because the ancestor is tried first and `<main>` only when nothing
    under it matches, two more shapes move focus: a control that leaves its ancestor while
    another match enters it gives focus to that match (where the runtime once looked in `<main>`
    and found the original), and a control that itself turns `type="hidden"`, leaving no match
    under its ancestor, is looked for in `<main>` and may give focus to another form's copy. An
    index does not identify an item through an order change. Give such a control its own stable
    `#[derive(Id)]` id, which avoids all of these; an id on its form keeps other forms' copies out
    of the count.
    This limit is deliberate: inferring an identity from changing markup would
    still guess where the app's id can state it.
29. <a id="limit-page-action-address"></a>A page drawn at one of its posts' addresses
    (`/inventory?page=3&do=price`: a write it refused, drawn without JavaScript, or the address
    opened by hand) stays at that address, so a post form in it with no `action` sends to that
    post again, whatever the form is for: a browser resolves a missing `action` to the document's
    address, query included (HTML's form submission), and nothing Corten sends can change where a
    browser without JavaScript posts. A page with named posts writes every post form's `action`,
    `action={at}` for its plain `post` ([Choice 53](design/053-page-actions.md)). A debug build answers
    a page of a route with named posts, drawn at an address whose query has a `do` key, whose
    markup has a `<form method="post">` with no `action`, or an empty one, with a 500 that names
    the form; the router marks such a route's requests, so a route without named posts may use a
    `do` of its own unread, and it reads only those pages, after they are written. A release build
    compiles none of it, so it costs nothing in production and never runs in a smoke test against a
    production image. It reads
    the form's own attributes: a form whose every button carries a `formaction` is flagged though
    it posts nowhere wrong (give it an `action` too), and a `formmethod="post"` button in a `GET`
    form and a form a script adds are not seen. A patch is not read: the runtime applies it at the
    address the browser was already at.
30. <a id="limit-markup-context"></a>An `html!` sees one component's markup, not what it lands in
    or where a component writes its children, so `html!`'s refusals of markup a
    browser parses differently from how it is written (an element in an element whose content is
    text, a `<plaintext>`, an element taken out of foreign content, or literal HTML nesting
    whose start tag closes or discards an open element;
    [Choice 54](design/054-html-parse-refusals.md)) and the debug check of a keyed ref's
    keys ([Choice 46](design/046-ref-values.md)) act only where that markup shows how a browser parses
    it (and the refusal of a patch's top level, only where the first element is written in it,
    and only for the shapes lost whatever the patch began with and wherever the view lands, since a
    component's markup does not show which table part, if any, an element before it wrote, or
    whether its parent writes it in an `<svg>`), and where it does not they let
    a mistake pass rather than stop correct structure. At the top
    of a component's markup, which its parent may write into an `<svg>` or a `<math>`, those
    structural refusals do not act: an element a browser moves out of foreign content (`<b>`, `<div>`, `<p>`,
    `<span>`, `<table>` and the rest of the standard's list, a `<font>` with `color`, `face` or
    `size`), an element in a `<title>`, `<textarea>`, `<script>`, `<style>`, `<iframe>`,
    `<xmp>`, `<noembed>` or `<noframes>`, and a `<plaintext>` are not refused there, nor among a
    component's children, nor in an `<annotation-xml>` where an expression or a spread comes
    before any written `encoding`, until an element of the markup shows the context. Keys in a
    `<template>`, `<noscript>`, `<textarea>`, `<title>`, `<iframe>`, `<xmp>`, `<noembed>` or
    `<noframes>` there are not checked, though in an `<svg>` the runtime finds them. Among a
    component's children, which it may write into an `<svg>`'s `<desc>`, the same holds, unless
    they are in an `<svg>` the children write themselves under an element that shows HTML. A
    literal `<svg>` or `<math>` at the top of the markup or among a component's children does not
    show its namespace either (a `<math>` an `<svg>` holds is SVG's), so an element taken out
    of foreign content is refused straight in it, and nothing in its integration points. A
    `<script>` or `<style>` literal is escaped only when its context is known to be foreign,
    even when the exact foreign namespace is not known. A literal with `<` or `&` is refused
    when the markup cannot distinguish HTML from foreign content on every expansion, even if
    it would work in its one actual placement. This is a local check at tag boundaries, not
    full HTML tree construction or a model of every fragment insertion mode. What an
    element HTML reads as text holds is not read there either (as HTML's it is text, as SVG's
    elements), so `<iframe><p><div>"Detail"</div></p></iframe>` at the top of a component compiles
    and nothing after such a `<plaintext>` is refused, nor is what a `<noscript>` holds, anywhere
    (text with scripting on). Nor does
    the markup show what an expression or any component writes, `<Corten />` included (`raw`
    may open or close any element), nor what a `<script>` or `<style>` whose literal text can
    end it early or keep it open writes: `</script>` in it ends the element and what follows is
    markup, and `<!--<script>` keeps it open past its end tag. What one writes may
    leave a browser reading a script's text, a comment or a `<plaintext>`, which a later
    literal start tag does not end, so after one no structural refusal that needs a known context
    acts in the same `html!` (a duplicate attribute and a hand-written `data-key` still do), in a
    `<template>` or an `<svg>` written after it too; `<p>{text}<div>` compiles, though a browser
    closes the paragraph, as do nested tags in a document's body, which follows `<Corten />`.
    An ordinary `<` in known HTML raw text does not stop structural checks. A nested `<form>` is refused
    nowhere: only a document's markup could show that no `<template>` holds it, and its body
    follows `<Corten />`. Every refusal assumes `html!` output, a component's included, is drawn
    where a browser reads tags; writing a component into script or style text a caller left open
    is not supported, since a script's text comes from a string, not markup, and a refused shape
    there (the sixth review's `TemplateMarkup` with `<p><div>`, after
    `<script type="text/x-template">"<!--<script>"</script>` and before `raw("</script>")`) is
    kept by browsers as the script's text and refused still. Following the parsing context across components would lift the first of these: each
    component's render would tell the next what it is written into, at a cost to every render,
    for markup few apps write. What an expression writes is the app's: `raw` is trusted text.

31. <a id="limit-read-redirect"></a>A script's `read()` follows no redirect and cannot see where one
    goes. It asks with `redirect: "manual"`, since the target is another route's answer and not
    the route's data, and the browser hands it an opaque answer with no `Location`, so it rejects
    with a `ReadError` 0 whose `redirected` is true: a redirect, told apart from no answer, but
    not where to. Corten's own sign-in refusal (a signed-out `Caller`, `Refused::sign_in`)
    answers a data client 401, not a redirect, so this is only a redirect the app writes itself
    (its own middleware, or an answer replaced through `DerefMut`); an app that sends a visitor
    to sign in does it with `Refused::sign_in`, and a script reads that as a 401. A script that
    meets either navigates to the URL, and the browser follows the redirect or the sign-in
    ([Choice 55](design/055-screen-read.md)).

32. <a id="limit-field-kind"></a>A form field given to a handler (`js::fill(f.weight)`) is checked
    against the handler's parameter when the crate compiles, but whether its form draws that
    control is checked only when the handler runs ([Choice 57](design/057-field-arguments.md)). A
    field's name carries what it reads (`FieldName<Condition>`), not whether a form draws it as a
    select or as radios, a call may name a field no control on the page has, and the markup that
    draws the control may be another component's, often in another crate, so no one expansion of
    `html!` sees both the call and the control. A call that takes a single control (`i`, `s`,
    `t`) whose form has no control of the name, more than one, or one of another kind, or that
    takes a group (`*`) whose form has a control of the name that is not an input, runs nothing
    and throws what it takes and what the form has instead
    (`corten: shipping.fill takes field weight as one <input>, and its form has select`), and
    `corten dev` reports the same when the page or a later draw puts the call on the page, so the
    mistake shows on load rather than on the first event that calls it. A group with
    no control of the name is `[]` and is neither an error nor reported, since a form may leave
    out a group of radios. It checks again for markup added to the page and a control that joins a
    form, not when a `name`, `form` or `data-on` attribute changes or a control is removed, so a
    mistake those make shows only as the runtime's error when the handler runs. It reports a call
    once, when it is drawn: a call drawn before a later patch or script adds its control keeps that
    report in the console though the handler then finds the control, so a report on a page that
    draws its controls after its calls is checked against the page as it is. A call and its control
    drawn in one `html!` expansion are not checked when the crate compiles either, though the macro
    sees both. Matching the two by their tokens refuses valid markup, where a helper forwards the
    name or a macro's own binding shadows it, and a type that carries the kind refuses a plain
    reassignment and the documented `FieldName<String>` annotation
    ([#1688 Check form field control kinds where markup draws them](https://github.com/corten-run/corten/pull/1688)
    was built and closed for this). It would not reach the case the Choice is for either, fields
    another component draws. It lifts when stable proc macros can compare where two names were
    bound, or when the kind a form draws for a field is known where the call is checked.

33. <a id="limit-developer-markup-scan"></a>The developer checks for patch ids, form hints,
    empty submit keys and `data-vars` share the
    [HTML tokenizer's](https://html.spec.whatwg.org/multipage/parsing.html#tokenization)
    tag, comment and text boundaries. They do not build the browser's tree. The patch id
    check still stops at the shapes in [Limit 2](#limit-whole-element-patches). The hint
    check recognizes SVG and MathML text (including CDATA), decodes numeric whitespace
    references and `&Tab;` and `&NewLine;` in HTML text and textarea values, and leaves
    script and stylesheet source, iframe fallback and inert template contents out of
    hint text. The open-element stack follows SVG and MathML exits and the in-body
    start tags that close list items, definition items and paragraphs. An `<input>`
    start pops an in-scope `<select>` and its open descendants before inserting the
    input. It ignores a nested form start outside template contents while the form
    pointer is set, before considering a paragraph close. For explicit ends it checks
    list-item scope for `</li>`, button scope for `</p>`, and ordinary scope for `</dd>`
    and `</dt>`.
    It does not insert the empty paragraph that a stray `</p>` creates or model the
    special stack removal for a misnested `</form>`. It does not follow other insertion
    modes or reparenting (for example, moving text out of a table), or the paragraph
    close that depends on whether a table is parsed in quirks mode.
    Hints and submit keys distinguish an ordinary template from a declarative shadow root
    on an eligible document host without a root already. This is a scan of written markup:
    it does not decode attribute values, model the accessibility tree or follow slotting,
    script changes or custom-element registration. A patch uses a template fragment and
    does not attach declarative shadow roots. The server scanner runs only with debug
    assertions. The `data-vars` check also requires development mode and a full document.
    A normal release build still serves browser diagnostics in development mode but
    does not return the server error for a missing `data-vars` rule.
    It checks the scripting-on parse, including templates whose contents can be copied,
    and, when it finds an HTML `<noscript>`, the scripting-off parse, where it checks
    fallback markup only outside inert template contents.
    The browser's development check for a row added twice reads the id of each element added to
    the page, not one inside it, since an icon drawn in each row may repeat a definition's.

34. <a id="limit-relay-stream-order"></a>JetStream stream order is not always Corten feed
    order. Postgres commits each feed's sequence under its row lock. The relay submits
    ordinary patches in outbox-ID order, which is feed-sequence order within a generation.
    The relay drains acknowledgements while sending and correlates them to one batch attempt;
    a late reply cannot retire rows in a retry even when the retried message IDs are the same.
    A tiny client queue can drop replies on a pipelined attempt. Retrying the selection adds
    broker work even when JetStream deduplicates it by message ID. After a partial patch reply
    timeout the relay waits for each patch's reply before sending the next, rather than
    repeatedly overflowing the queue or opening more subscriptions.

    - **Connection failure.** A pipelined patch send or acknowledgement failure retires none of
      the selected outbox IDs in that attempt, including rows already acknowledged. After
      a mid-batch disconnect the NATS client may send queued publishes on the replacement
      socket; JetStream can store later patches of a feed before it accepts the missing
      patch on retry, or before the retry stores its reload marker.
    - **Per-row size refusal.** Even without a disconnect, the relay sends reload markers
      after attempting ordinary patches, so JetStream can store later patches of a feed
      before the refused row's marker. If the marker cannot be sent or acknowledged, that
      row stays pending while other acknowledged rows can retire. If only the ack is lost,
      the marker may already be stored.

    In either case the configured deduplication window starts at JetStream's first
    acceptance of the message ID. A retry after that window can store another patch or
    marker for the same row. In both failure cases a Corten follower may stay at its last
    applied sequence until an update arrives. It reloads committed state from Postgres on
    a feed-sequence gap or a marker ahead of it. This restores state, not every missed
    delta. Followers ignore same-generation patches and markers at or behind their current
    sequence. Revisit when deployments need raw stream ordering
    ([#1657 Measure JetStream atomic batch publish for the cluster relay, so a disconnect cannot store a feed's later patches without the earlier ones](https://github.com/corten-run/corten/issues/1657));
    see [Choice 63](design/063-cluster-feed-subjects.md) for other criteria.

35. <a id="limit-form-nesting"></a>A form's or query string's names nest at most 32 deep: each `.`
    or `[` a name is read through is one level (`domains[seller-portal].contact.zip` is three), in a
    urlencoded body, a `GET`'s query string read by `Form` and an `Upload`'s text fields alike; a
    level is counted where the type reads a group or rows, so a key under a field that is neither
    (an `Option`'s `x.y`) is not one. One value is likewise read through at most 32 types inside one
    another (an `Option`, a newtype, a list's element) at each level of its name, the count starting
    again at a group or a row, in a form and in a route's own parameters (`Params`: its query
    parameters, prefixed entries and path parameters), whose names do not nest. A deeper name or
    value refuses the request as a value that does not fit its type does (a 422 for a body, a 400
    for a query string or a path), naming the key in a body or a query string; a path parameter's
    refusal names it only in an API, in `fields`. A type that holds itself (rows, a `Box`, a list or
    an `Option` of itself) is read a level at a time, so the bound keeps a request's cost and depth
    proportional to its length. A derived form's groups and rows nest at most a handful of levels,
    and 32 leaves room for more; a field of one can still have a type of the app's own that holds
    itself, which these bounds hold. A JSON value is likewise read through at most 128 types inside
    one another (an `Option` holding a value, a newtype), as Corten's reader and serde_json hand it
    to a type, in a `Json` body, `corten::json::from_str` and `from_slice`, and an agent tool's
    input; a deeper one is refused as JSON nested too deep is (a 400 for a body). A JSON value's
    arrays and objects nest at most 100 levels in Corten's reader and 127 in serde_json, so that
    bound is serde_json's own: a tree that reads one type per array or object reads as deep as
    serde_json reads it, and one that reads two a level (a newtype of an `Option`) half as deep.

    Those counts do not bound the stack, since a level is frames the compiler makes, whose size
    follows neither from the type's size nor from its number of fields and changes with the build.
    So every one of these readers also looks at the stack itself: a read that goes more than 8
    levels deep is refused in the same way once it has used more than 1 MiB of stack since it began.
    A level is an array, an object or an enum in JSON (a struct in a list is two), a group or rows
    in a form's names, and in one form or query value a type it is read through. Eight levels are
    never refused for it, so that a type of fixed depth reads as it did on a thread with room for
    it. How deep a type reads past them is the build's, not a number to rely on: a type of 120
    `Option<String>` fields with a `BTreeSet` of itself reads 50 levels of itself in this
    repository's release profile, 30 in the one `corten new` writes and in Cargo's default one, and
    11 in a debug build; an enum of 16 bytes with such a struct in a `Box` reads 71 in the first and
    as deep as serde_json reads in the others; and a comment of six fields with a list of itself
    reads 40 levels and more in a debug build too. An app's test of a deep value of a wide type may
    so get a 400 in a debug build where a release reads it.

    The number is what 2 MiB, a Tokio worker's stack, leaves: 1,024 KiB for the read, up to about
    330 KiB for the level it goes into after the last look, with the innermost value (the most
    measured in a release build, for an innermost value up to 32 KB; about 600 in a debug build),
    and 17 KiB above the read in a server of the default stages over HTTP/1.1 (74 in a debug build),
    so a release build leaves about 670 KiB to the app's own frames there, its middleware and what
    its handler calls. Measured on 155 types that hold themselves in a release build, 85 of them in
    all three profiles and in a debug build, and on 41 others in all four, read and refused as
    `Json` bodies, forms, parameters and tool inputs: past the 8 levels the most a release build of
    the three profiles takes, with all that is above the read, but for serde's own copies (below)
    and the types whose eight levels alone pass the bound, is 1,246 KiB, for a tree of 60 fields
    that ends in a boxed value of 32 KB.

    Three things are left to the app. One is a type so large that eight levels alone are too much:
    in a release build of this repository's profile between 24 and 28 KB a level, or 15 KB inside a
    chain of 15 newtypes, and in a debug build between 300 and 400 `Option<String>` fields (7 and 10
    KB), or 5 KB inside five newtypes; and a JSON type that holds itself through `Option` and
    newtypes alone, with no array, object or enum between, is held by the 128 types and by no look
    at the stack (one of 14 KB took 1,934 KiB; it can read nothing but `null`, so an ordinary app
    has none). Give the threads that read such a type a larger stack (`thread_stack_size` on the
    runtime's builder), or the type fewer levels or narrower ones. One is a type read from a copy of
    the value, by a deserializer that is not the readers': serde's derive for an `untagged`,
    internally tagged (`tag`) or adjacently tagged enum, or for a struct with a `flatten` field,
    which keeps a copy of the value and reads it again (an adjacently tagged one when its content
    comes before its tag), and a `Deserialize` that reads a `Value` and then
    `serde_json::from_value`, a string and then `serde_json::from_str`, or through
    `IntoDeserializer`; one that calls `corten::json::from_str` begins a new read, with bounds of
    its own. Such a type that holds itself can end the process, in every release profile. Held
    inline, about 120 `Option<String>` fields are enough where the enum is flattened, in the profile
    `corten new` writes and in Cargo's default one, and 200 are in all three release profiles, in
    each of the forms measured. At the 126 levels serde_json reads, an `id` beside a flattened `tag`
    enum takes 2,269 KiB with 120 fields in the first two profiles (1,534 in this repository's) and
    2,493 to 3,692 with 200; a `tag` enum alone takes 1,486 to 1,534 with 120 and 2,445 to 2,493
    with 200; and an `untagged` enum of one or many of a struct 1,518 to 1,630 and 2,477 to 2,669. A
    `Box` around the wide type does not settle it: a `tag` enum beside a boxed struct of 400 fields
    takes 2,461 in the profile `corten new` writes. In a debug build a JSON Schema type of about 45
    fields, with an `untagged` boolean or schema, took 2,030. Leave such an enum to serde's default
    form (`{"hero": {..}}`), which the readers see, or bound its depth, or give the threads a larger
    stack. An `untagged` enum's cost needs a bound of the app's too: one with two variants that each
    hold the enum tries both at every level, so a value that fits neither costs about twice as much
    for each level (from reading serde's derive, not measured). `#[derive(FromJson)]` refuses `tag`
    and `flatten`, so a type that uses them is read by serde, with `impl FromJson for T {}`. One is
    a thread with less than 2 MiB: a smaller `thread_stack_size`, or a current-thread runtime on
    Windows, whose main thread has 1 MiB; run the app on threads of 2 MiB or more.

    Under AddressSanitizer the bound on the stack holds with `detect_stack_use_after_return=0` only:
    with it on, a local's address is not on the stack (measured). The bounds are constants
    (`MAX_NESTING`, `form/de.rs`; `MAX_TYPES`, `json/nest.rs`; `MAX_STACK` and `FREE_LEVELS`,
    `stack.rs`), not settings: an app whose forms or JSON nest deeper is one that would raise them.
