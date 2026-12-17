//! What the page says in prose that no constant draws, each held to the sentence of the
//! repository it comes from. A document that changes fails the test here, and so does prose that
//! stops saying it; the tables and the figures drawn from them are held in `cert.rs`.

const PERFORMANCE: &str = include_str!("../../../docs/performance.md");
const README: &str = include_str!("../../../README.md");
const DESIGN: &str = include_str!("../../../docs/design.md");
const MANIFEST: &str = include_str!("../../../Cargo.toml");
const GETTING_STARTED: &str = include_str!("../../../docs/guide/getting-started.md");
const RESULTS: &str = include_str!("../../../bench/results/README.md");
const LIVE_RESULTS: &str = include_str!("../../../bench/results/live-delivery/report.md");
const APP_GUIDE: &str = include_str!("../../../docs/guide/app.md");
const DEPLOY_GUIDE: &str = include_str!("../../../docs/guide/deploy.md");
const LIVE_GUIDE: &str = include_str!("../../../docs/guide/live-data.md");
const REQUESTS_GUIDE: &str = include_str!("../../../docs/guide/requests-and-forms.md");
const SCRIPTS_GUIDE: &str = include_str!("../../../docs/guide/scripts.md");
const VIEWS_GUIDE: &str = include_str!("../../../docs/guide/views.md");
const ARCHITECTURE: &str = include_str!("../../../docs/architecture.md");
const LIB: &str = include_str!("lib.rs");
const WORLD: &str = include_str!("world.rs");
const LAYOUT: &str = include_str!("layout.rs");

const CERT: &str = include_str!("cert.rs");
const AFTER: &str = include_str!("after.rs");
const APART: &str = include_str!("apart.rs");
const SEAM: &str = include_str!("seam.rs");
const SURFACE: &str = include_str!("surface.rs");
const STEEL: &str = include_str!("steel.rs");
const CORTEN: &str = include_str!("../../../crates/corten/Cargo.toml");
const BRAND: &str = include_str!("../../../docs/brand/corten-weathering-pack.md");

/// These are the prose-bearing view sources. A claim marker is intentionally conservative:
/// digits, versions, browser or framework names, HTTP/header names, or a named Corten feature.
/// A complete literal containing one of those markers must occur in `HELD`; a literal in one of
/// the certificate's data tables is checked by `cert.rs` against its report instead. This keeps
/// a new sentence from becoming an unheld fact merely because it was added beside another one.
const PROSE_SOURCES: [(&str, &str); 7] = [
    ("after.rs", AFTER),
    ("layout.rs", LAYOUT),
    ("lib.rs", LIB),
    ("seam.rs", include_str!("seam.rs")),
    ("steel.rs", STEEL),
    ("surface.rs", SURFACE),
    ("world.rs", WORLD),
];

const BUILT_ON_SOURCES: [(&str, &str); 3] = [("apart.rs", APART), ("seam.rs", SEAM), ("steel.rs", STEEL)];

/// There are no factual exceptions today. Keep this explicit so a non-factual sentence added
/// later has to name its reason instead of silently widening the marker rule.
const ALLOWED: [(&str, &str); 0] = [];

/// The file that says it, what it says, the document, and what the document says.
const HELD: &[(&str, &str, &str, &str)] = &[
    (STEEL, r#"With the Cargo feature " <code>"agent"</code>"#, CORTEN, "agent = ["),
    (
        CERT,
        "2026-11-06 to 2026-11-07, at eea6adb, one DigitalOcean c-8 droplet, Xeon Platinum 8168",
        PERFORMANCE,
        "Measured on one DigitalOcean c-8 droplet (Xeon Platinum 8168) on 2026-11-06 to 2026-11-07 (UTC), three load-test passes (round r16, the tree at `eea6adb`)",
    ),
    (CERT, "On one CPU and 1 GiB", PERFORMANCE, "each with its usual production settings on one CPU and 1 GiB"),
    (CERT, "64 users", PERFORMANCE, "Requests a second are at 64 users"),
    (CERT, "to serve 300 a second", PERFORMANCE, "CPU for 300 pages a second is the fixed-rate phase"),
    (CERT, "requests sent uncompressed", PERFORMANCE, "the load sends uncompressed, untagged requests"),
    (
        CERT,
        "2026-11-11, at 3fb4b1ac, Chromium 156 on Linux, Xeon Platinum 8358",
        PERFORMANCE,
        "Measured in round browser-4 (2026-11-11, at `3fb4b1ac`, on a DigitalOcean c-8 droplet with a Xeon Platinum 8358;",
    ),
    (CERT, "Chromium 156 on Linux", PERFORMANCE, "A table of rows a script changes, in Chromium 156 on Linux."),
    (CERT, "Times run from the click to the DOM being updated", PERFORMANCE, "Times run from the click to the DOM being updated"),
    (
        CERT,
        "takeover from the HTML being parsed to the app marking itself ready",
        PERFORMANCE,
        "Takeover runs from the HTML being parsed to the app marking itself ready",
    ),
    (
        CERT,
        "each app written as its js-framework-benchmark entry is",
        PERFORMANCE,
        "Each framework's app is written the way its keyed [js-framework-benchmark]",
    ),
    (
        CERT,
        "Chromium 148 under the Lighthouse phone profile (4x CPU slowdown, 150 ms round trip, 1.6 Mbps down), median of 10 cold loads",
        PERFORMANCE,
        "loaded cold in Chromium 148 from another site, median of 10 loads each. The phone is the Lighthouse profile: 4x CPU slowdown, 150 ms round trip, 1.6 Mbps down.",
    ),
    (
        CERT,
        "round browser-2 measured 29.5 ms, and reruns of that step 4.9, 20.7 and 6.3 ms",
        PERFORMANCE,
        "round browser-2 measured 29.5 ms for Corten, and three reruns of that step on one CPU model gave 4.9, 20.7 and 6.3 ms",
    ),
    (
        AFTER,
        "a C compiler for the starter's response compression (",
        GETTING_STARTED,
        "The starter enables Corten's `compress` feature. A local build normally needs a C compiler for `zstd-sys`",
    ),
    (
        AFTER,
        "needs Node.js; corten check needs TypeScript 6.0 or later",
        README,
        "**Node.js and TypeScript 6.0 or later** for `corten check`",
    ),
    (
        AFTER,
        "or cargo binstall corten-cli, for the prebuilt binary",
        GETTING_STARTED,
        "or cargo binstall corten-cli, for the prebuilt binary",
    ),
    (
        AFTER,
        "serves http://localhost:3000 and reloads on save",
        GETTING_STARTED,
        "http://localhost:3000, rebuilds on save, open pages reload",
    ),
    (
        AFTER,
        "You need Rust 1.89 or later, a C compiler for the starter's response compression (",
        GETTING_STARTED,
        "Use Rust 1.89 or later",
    ),
    (
        AFTER,
        "Corten is 0.5: usable and tested, and built for ",
        README,
        "Corten is 0.5: usable and tested, on Rust 1.89 or later",
    ),
    (
        AFTER,
        "Measured before and after, with the number that can see the change.",
        README,
        "measured before and after with the number that can see it",
    ),
    (
        AFTER,
        "AI coding agents can help maintain specialized code. Where both versions are correct and reliable, we ask what harder-to-read code saves in latency, CPU time or memory. When the measurements show no meaningful difference, keep the compile-time guarantees and the same way to do each thing. Between implementations that preserve both, prefer the clearer code.",
        README,
        "AI coding agents make specialized code easier to write and maintain",
    ),
    (AFTER, "and Node.js and TypeScript 6.0 or later for", README, "**Node.js and TypeScript 6.0 or later** for `corten check`"),
    (
        AFTER,
        "), and Node.js and TypeScript 6.0 or later for",
        README,
        "**Node.js and TypeScript 6.0 or later** for `corten check`",
    ),
    (
        AFTER,
        "\"axum or another Rust server with a template engine\", \"A Rust server either way. Corten adds typed routes and links, form patches, script handlers checked against the markup, live streams and",
        README,
        "| axum or another Rust server with a template engine | A Rust server either way. Corten adds typed routes and links, form patches, script handlers checked against the markup, live streams and",
    ),
    (
        AFTER,
        "\"htmx\", \"HTML first either way. Corten's behavior is JavaScript functions beside their component, checked against the markup when the crate compiles.\"",
        README,
        "| htmx | HTML first either way. Corten's behavior is JavaScript functions beside their component, checked against the markup when the crate compiles. |",
    ),
    (
        AFTER,
        "\"Leptos or another WASM framework\", \"Nothing is compiled to WASM and nothing hydrates. The server renders, and a script acts on the page that arrived.\"",
        README,
        "| Leptos or another WASM framework | Nothing is compiled to WASM and nothing hydrates. The server renders, and a script acts on the page that arrived. |",
    ),
    (
        AFTER,
        "\"Next.js, SvelteKit or Nuxt\", \"No hydration, no bundler, and the server is Rust. You give up rendering React, Svelte or Vue components on the server and the component libraries built for them.\"",
        README,
        "| Next.js, SvelteKit or Nuxt | No hydration, no bundler, and the server is Rust. You give up rendering React, Svelte or Vue components on the server and the component libraries built for them. |",
    ),
    (
        AFTER,
        "\"Rails, Phoenix or Laravel\", \"Corten is the web layer only: it brings no ORM, job queue or mailer, so the app chooses its own.\"",
        README,
        "| Rails, Phoenix or Laravel | Corten is the web layer only: it brings no ORM, job queue or mailer, so the app chooses its own. |",
    ),
    (AFTER, "Correctness, security, privacy and reliability", README, "1. Correctness, security, privacy and reliability."),
    (
        AFTER,
        "Incorrect or unsafe behavior is not kept to meet a performance target: what the fix costs is measured, and any regression left is tracked.",
        README,
        "We don't keep incorrect or unsafe behavior to meet a performance target. We measure what the fix costs and track any remaining regression",
    ),
    (
        CERT,
        "A report compares the apps of its own run: it is an observation at that commit and host size, not a ranking of frameworks or a comparison between runs, and a failed or incomplete result is not a zero.",
        RESULTS,
        "They are observations at the listed commits and host sizes, not a framework-wide ranking or a comparison between runs. A failed, incomplete, or unsupported cell is not a zero.",
    ),
    (
        CERT,
        "neither round is compared with the groups above",
        PERFORMANCE,
        "Compare adapters within a run, not against the historical tables below.",
    ),
    (
        AFTER,
        "Firefox 147 and later, Safari 26.2 and later",
        DESIGN,
        "Client navigation uses the Navigation API (Chrome, Edge, Firefox 147+, Safari 26.2+)",
    ),
    (
        AFTER,
        "Corten speaks HTTP/1.1",
        README,
        "`corten::serve` speaks HTTP/1.1, so an app with live streams goes behind a proxy or CDN",
    ),
    (AFTER, "You need Rust 1.89 or later", MANIFEST, "rust-version = \"1.89\""),
    (AFTER, "Corten is 0.5: usable and tested", README, "Corten is 0.5: usable and tested, on Rust 1.89 or later"),
    (
        AFTER,
        "When the measurements show no meaningful difference, keep the compile-time guarantees and the same way to do each thing. Between implementations that preserve both, prefer the clearer code.",
        README,
        "When the measurements show no meaningful difference, keep the compile-time guarantees and the same way to do each thing. Between implementations that preserve both, prefer the clearer code.",
    ),
    (
        AFTER,
        "the deadline timer that cost 640 ns per request was reworked rather than kept for convenience, and a nicer API that slows every page loses",
        README,
        "the deadline timer that cost 640 ns per request was reworked rather than kept for convenience, and a nicer API that slows every page loses",
    ),
    // The choice lists in `after.rs` are prose data, not unreviewed labels.
    (AFTER, "Stores and marketplaces", README, "stores, marketplaces"),
    (AFTER, "Dashboards and admin tools", README, "dashboards, admin tools"),
    (AFTER, "Rich editing screens", README, "rich editing screens"),
    (AFTER, "Content with live parts", README, "content with live parts"),
    (
        AFTER,
        "Teams that want Rust on the server and the platform's own JavaScript in the browser, with types across the seam",
        README,
        "Rust on the server and the platform's own HTML and JavaScript in the browser, with the seams between them checked by the compiler",
    ),
    (
        AFTER,
        "An offline-first app whose data lives on the device. Corten's offline support is a fallback page and cached files.",
        README,
        "an offline-first app whose data lives on the device (Corten's offline support is a fallback page and cached files)",
    ),
    (AFTER, "Server-side TSX or React components.", README, "server-side TSX or React components"),
    (
        AFTER,
        "A pure static site. A static site generator is simpler.",
        README,
        "a pure static site (a static site generator is simpler)",
    ),
    (
        AFTER,
        "A framework that brings the database, the job queue and the mailer. Corten is the web layer: sessions, sign-in and the data layer are the app's.",
        README,
        "a framework that brings the database, job queue and mailer: Corten is the web layer, and those are the app's to choose",
    ),
    (
        AFTER,
        "Corten speaks HTTP/1.1. A proxy or CDN in front serves browsers HTTP/2 or HTTP/3, which an app with live streams needs.",
        README,
        "`corten::serve` speaks HTTP/1.1, so an app with live streams goes behind a proxy or CDN that serves browsers HTTP/2 or HTTP/3",
    ),
    (
        AFTER,
        "Pages swap without a full load where the browser has the Navigation API (Chrome, Edge, Firefox 147 and later, Safari 26.2 and later). Older browsers load each page in full; forms, patches and handlers still work.",
        README,
        "Pages swap without a full load where the browser has the Navigation API (Chrome, Edge, Firefox 147+, Safari 26.2+); elsewhere each link is a full page load, and forms, patches and handlers still work",
    ),
    (AFTER, "A native app shell is planned, not built.", ARCHITECTURE, "A desktop shell (not built)"),
    (AFTER, "The API will change before 1.0.", README, "the API will change before 1.0"),
    (
        AFTER,
        "A Rust server either way. Corten adds typed routes and links, form patches, script handlers checked against the markup, live streams and production defaults. In the Catalog Page group's latest run, Corten served more pages a second than axum with Maud at 64 users, from memory and over HTTP; in the earlier round r16, axum with Maud rendered more item pages a second: 27,327 against Corten's 20,705.",
        README,
        "A Rust server either way. Corten adds typed routes and links, form patches, script handlers checked against the markup, live streams and the production defaults above.",
    ),
    (
        AFTER,
        "HTML first either way. Corten's behavior is JavaScript functions beside their component, checked against the markup when the crate compiles.",
        README,
        "HTML first either way. Corten's behavior is JavaScript functions beside their component, checked against the markup when the crate compiles.",
    ),
    (
        AFTER,
        "Nothing is compiled to WASM and nothing hydrates. The server renders, and a script acts on the page that arrived.",
        README,
        "Nothing is compiled to WASM and nothing hydrates. The server renders, and a script acts on the page that arrived.",
    ),
    (
        AFTER,
        "No hydration, no bundler, and the server is Rust. You give up rendering React, Svelte or Vue components on the server and the component libraries built for them.",
        README,
        "No hydration, no bundler, and the server is Rust. You give up rendering React, Svelte or Vue components on the server and the component libraries built for them.",
    ),
    (
        AFTER,
        "Incorrect or unsafe behavior is not kept to meet a performance target: what the fix costs is measured, and any regression left is tracked. Following a standard where one fits is part of being correct. A header or format of Corten's own in its place needs a recorded reason.",
        README,
        "We don't keep incorrect or unsafe behavior to meet a performance target. We measure what the fix costs and track any remaining regression",
    ),
    (AFTER, "Performance at the user's end", README, "Performance at the user's end"),
    (
        AFTER,
        "A mistake the compiler can catch is a compile error, not a startup panic or a check on every request.",
        README,
        "error, not a startup panic or a per-request check",
    ),
    (
        AFTER,
        "So the deadline timer that cost 640 ns per request was reworked rather than kept for convenience, and a nicer API that slows every page loses. Every pull request is reviewed against the values, in this order, before it merges.",
        README,
        "the deadline timer that cost 640 ns per request was reworked rather than kept for convenience, and a nicer API that slows every page loses",
    ),
    // The response descriptions are held to the guide's defaults; Server-Timing is this site's
    // own middleware and is held to the implementation that writes it.
    (
        STEEL,
        "No inline script or style runs, and scripts load from this origin alone. Trusted Types guard what a script may write into the page.",
        APP_GUIDE,
        "a CSP that allows no inline script of Corten's",
    ),
    (
        STEEL,
        "One reader's page is never handed to another. A handler says so when an answer is for everyone.",
        APP_GUIDE,
        "everything rendered `private, no-cache`",
    ),
    (
        STEEL,
        "A reload of a page that has not changed is answered 304, with no body.",
        DEPLOY_GUIDE,
        "a `304` for a page the proxy did not store comes only from the app",
    ),
    (
        STEEL,
        "zstd, Brotli or gzip, whichever your browser asked for. One feature turns it on.",
        APP_GUIDE,
        "Compression is negotiated (`Accept-Encoding`)",
    ),
    (
        STEEL,
        "The page, a patch of it and its JSON share this address, and a cache keeps them apart.",
        ARCHITECTURE,
        "Responses carry `Vary: corten, accept`, so caches keep the two apart",
    ),
    (STEEL, "A file is what the server says it is, never what it looks like.", APP_GUIDE, "`X-Content-Type-Options: nosniff`"),
    (STEEL, "A window another site opens gets no handle on this one.", APP_GUIDE, "frame and opener headers"),
    (
        STEEL,
        "Camera, microphone, location and the rest stay off until the app asks for one.",
        APP_GUIDE,
        "a `Permissions-Policy` on each full document that denies 16 powerful features",
    ),
    (
        STEEL,
        "This site's own: a short middleware times each request, and the strip at the bottom reads it back.",
        LIB,
        "Times each request and says so in `Server-Timing`",
    ),
    (STEEL, "Server-sent events", LIVE_GUIDE, "server-sent events"),
    (STEEL, "Last-Event-ID", LIVE_GUIDE, "Last-Event-ID"),
    (STEEL, "AbortSignal", README, "`AbortSignal` stops work in the browser and on the server alike"),
    (STEEL, "HTTP caching", APP_GUIDE, "Caching"),
    (STEEL, "Content negotiation", DESIGN, "content negotiation"),
    (STEEL, "CSP and Trusted Types", APP_GUIDE, "Trusted Types"),
    (STEEL, "Fetch Metadata", DESIGN, "Fetch Metadata"),
    (APART, "Rust's type system", README, "compile-time guarantees"),
    (APART, "JSDoc types, checked by TypeScript", SCRIPTS_GUIDE, "JSDoc"),
    (
        SURFACE,
        "HTML links and forms",
        README,
        "Every page's first render comes from the server, and links and forms work without JavaScript",
    ),
    (SURFACE, "Content-Security-Policy", APP_GUIDE, "Content-Security-Policy"),
    (SURFACE, "ES modules", SCRIPTS_GUIDE, "modules are compiled into the binary"),
    (SURFACE, "Content Security Policy", APP_GUIDE, "Content-Security-Policy"),
    (SURFACE, "JSDoc types, checked by TypeScript", SCRIPTS_GUIDE, "JSDoc"),
    // Other page prose and the standards it names.
    (
        SURFACE,
        "Every page arrives rendered. Links are links and forms post, so a page works before its scripts load, and without them.",
        README,
        "Every page's first render comes from the server, and links and forms work without JavaScript",
    ),
    (
        SURFACE,
        "This page came with a policy that forbids every script, and your browser is enforcing it. The plate behind the page is flat and the live numbers do not move. The links and forms still work.",
        APP_GUIDE,
        "a CSP that allows no inline script of Corten's",
    ),
    (
        SURFACE,
        "The link below reloads this page under a policy that forbids every script, enforced by your browser.",
        APP_GUIDE,
        "a CSP that allows no inline script of Corten's",
    ),
    (
        SURFACE,
        "A component is a Rust function, and one with no script sends no JavaScript. Behavior is a function in a file beside its component, called from the markup by name and served as written, less its comments.",
        SCRIPTS_GUIDE,
        "A component with behavior has a script next to it.",
    ),
    (
        SURFACE,
        "Under those functions is Corten's runtime, 18.1 KB gzipped, which swaps pages, patches forms and holds live streams. It keeps no virtual DOM, and nothing runs for an element until an event reaches it.",
        README,
        "18.1 KB (gzip) runtime",
    ),
    (
        SURFACE,
        "These 1,000 samples arrived as HTML, each with a reading. The browser has all it needs to put them in order, so no request is sent: the count at the bottom of the window stays where it is.",
        README,
        "the browser does everything it can with the data it already has",
    ),
    (SURFACE, "The DOM", SCRIPTS_GUIDE, "the DOM's option objects"),
    (SURFACE, "Performance timing", APP_GUIDE, "Server-Timing"),
    (SEAM, "A form marked", REQUESTS_GUIDE, "data-patch` form"),
    (
        SEAM,
        "gets back only the elements that changed. Without JavaScript it posts, and the same handler answers for the whole page.",
        REQUESTS_GUIDE,
        "data-patch` form",
    ),
    (SEAM, "HTML forms", README, "forms work without JavaScript"),
    (SEAM, "fetch", REQUESTS_GUIDE, "fetch"),
    (SEAM, "303 See Other", APP_GUIDE, "A test that runs the request in process sees the"),
    (SEAM, "DOM events", ARCHITECTURE, "Typed events"),
    (
        SEAM,
        "gets back only the elements that changed. Without JavaScript it posts, and the same handler answers for the whole page.",
        REQUESTS_GUIDE,
        "data-patch` form",
    ),
    (
        SEAM,
        "Name an app and strike its plate. With scripts running, the strip at the bottom of the window counts the patch: one request carrying only the nameplate's HTML. The first strike also loads two small files: the nameplate's script, and the class of the DOM event it fires, generated from a Rust struct.",
        REQUESTS_GUIDE,
        "data-patch` form",
    ),
    (
        SEAM,
        "Sent as a patch: this plate's HTML alone, swapped in by its id. Nothing else on the page was drawn again.",
        REQUESTS_GUIDE,
        "replaces each element by `id`",
    ),
    (
        SEAM,
        "Drawn with the page. With JavaScript on, the same handler sends this plate alone, as a patch.",
        REQUESTS_GUIDE,
        "replaces each element by `id`",
    ),
    (STEEL, "Rust underneath, and one server for every surface.", ARCHITECTURE, "one server for web, native and agents"),
    (
        STEEL,
        "These are this server's readings, streamed as HTML. The runtime swaps each in by its id, with no script of this page's own.",
        LIVE_GUIDE,
        "server-sent events",
    ),
    (
        STEEL,
        "That is the whole site: server, runtime, scripts, styles and images, compiled into one program. A Corten app has no JavaScript build step, and",
        README,
        "No JavaScript build step or bundler in the app",
    ),
    (
        WORLD,
        "This page is a Corten app. The strip along the bottom of the window is your browser's count of what it has cost.",
        README,
        "The same handler and data serve the browser",
    ),
    (
        WORLD,
        "Cor-ten is weathering steel: it is meant to rust, and the rust protects it. Rust underneath, a thin surface on top.",
        README,
        "Cor-ten is weathering steel: it is meant to rust, and the rust layer is what protects it.",
    ),
    (
        AFTER,
        "needs Node.js; corten check needs TypeScript 6.0 or later",
        README,
        "**Node.js and TypeScript 6.0 or later** for `corten check`",
    ),
    (
        AFTER,
        "You need Rust 1.89 or later, a C compiler for the starter's response compression (",
        GETTING_STARTED,
        "Use Rust 1.89 or later",
    ),
    (
        AFTER,
        "Corten is 0.5: usable and tested, and built for ",
        README,
        "Corten is 0.5: usable and tested, on Rust 1.89 or later",
    ),
    (
        LAYOUT,
        "Corten is a Rust web framework for apps where speed at the user's end matters: finished HTML from the server, plain JavaScript in the browser, typed across the seam between them.",
        README,
        "Corten is a Rust web framework for apps where speed at the user's end matters",
    ),
    (LAYOUT, "The Corten mark: three stacked plates, rust over charcoal.", BRAND, "The mark is three stacked layers"),
    (
        WORLD,
        "Corten is a Rust web framework for apps where speed at the user's end matters. The server renders finished HTML, plain JavaScript does what the browser can do alone, and the names the two share are checked when the crate compiles. No WASM, no hydration, no bundler.",
        README,
        "Corten is a Rust web framework for apps where speed at the user's end matters",
    ),
    // The certificate's static prose is held here; its rows and figures are data held by cert.rs.
    (
        CERT,
        "Each group runs Corten's app and other frameworks' apps for the same workload on one host. A report compares the apps of its own run: it is an observation at that commit and host size, not a ranking of frameworks or a comparison between runs, and a failed or incomplete result is not a zero.",
        RESULTS,
        "They are observations at the listed commits and host sizes, not a framework-wide ranking or a comparison between runs",
    ),
    (
        CERT,
        "The live groups ran once at each fan-out level, so their small gaps are not conclusive. Every column of every report is one link away, the ones where Corten trails included.",
        LIVE_RESULTS,
        "One repeat per fan-out level",
    ),
    (
        CERT,
        "Two rounds from November 2026, kept as they were measured: an older marketplace workload on the server, and a client-heavy round in the browser. Both trees predate the 0.2.0 release, and neither round is compared with the groups above.",
        PERFORMANCE,
        "Historical measurements",
    ),
    (
        CERT,
        "A historical round, not a ranking of frameworks: Corten's maintainers wrote all eighteen apps, none has yet been reviewed in full by its framework's maintainers, and their localization work was not equal. Corten's own row is the claim. On one CPU and 1 GiB, Corten served ",
        PERFORMANCE,
        "Corten's maintainers wrote every app; none has yet been reviewed in full by its framework's maintainers",
    ),
    (
        CERT,
        "Corten sends no framework to the browser, and a screen a script changes tests that: a table of rows, each app written as its js-framework-benchmark entry is. Shorter is better.",
        PERFORMANCE,
        "Each framework's app is written the way its keyed [js-framework-benchmark]",
    ),
    (
        CERT,
        "Conditions. Round r16 (2026-11-06 to 2026-11-07, at eea6adb, one DigitalOcean c-8 droplet, Xeon Platinum 8168): an item page with a listings table, offers and a form that patches, items in memory, 64 users, requests sent uncompressed as curl sends them; a browser's request costs Corten more. Each app was set up the way its framework is run in production. ",
        PERFORMANCE,
        "Measured on one DigitalOcean c-8 droplet (Xeon Platinum 8168) on 2026-11-06 to 2026-11-07",
    ),
    (
        CERT,
        "Conditions. Round browser-4 (2026-11-11, at 3fb4b1ac, Chromium 156 on Linux, Xeon Platinum 8358). Times run from the click to the DOM being updated, and takeover from the HTML being parsed to the app marking itself ready; memory is what JavaScript holds for each row. The page draws ",
        PERFORMANCE,
        "Measured in round browser-4 (2026-11-11, at `3fb4b1ac`, on a DigitalOcean c-8 droplet with a Xeon Platinum 8358",
    ),
];

/// A text with each run of white space made one space, so a sentence a document wraps is found.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn runtime_size_agrees(readme: &str, site: &str) -> bool {
    readme.match_indices(" KB (gzip) runtime").any(|(i, _)| {
        let Some((lead, kb)) = readme[..i].rsplit_once(' ') else { return false };
        let Some((whole, tenth)) = kb.split_once('.') else { return false };
        let Some(before) = lead.strip_suffix("An").or_else(|| lead.strip_suffix('A')) else { return false };
        !before.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && !whole.is_empty()
            && whole.bytes().all(|b| b.is_ascii_digit())
            && tenth.len() == 1
            && tenth.as_bytes()[0].is_ascii_digit()
            && site.contains(&format!("Corten's runtime, {kb} KB gzipped"))
    })
}

fn held(file: &str, said: &str) -> bool {
    HELD.iter().any(|(source, text, _, _)| *source == file && flat(text).contains(said))
}

fn factual(text: &str) -> bool {
    if text.contains('{') {
        return false;
    }
    text.chars().any(|character| character.is_ascii_digit())
        || [
            "Corten",
            "Rust",
            "JavaScript",
            "WASM",
            "HTML",
            "DOM",
            "HTTP",
            "API",
            "browser",
            "Chrome",
            "Edge",
            "Firefox",
            "Safari",
            "Chromium",
            "axum",
            "htmx",
            "Leptos",
            "Next.js",
            "SvelteKit",
            "Nuxt",
            "Rails",
            "Phoenix",
            "Laravel",
            "AbortSignal",
            "Trusted Types",
            "Content-",
            "cache-control",
            "etag",
            "vary",
            "server-timing",
            "Fetch Metadata",
            "hydration",
            "bundler",
            "live streams",
        ]
        .iter()
        .any(|marker| text.contains(marker))
}

fn literals(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (line_number, line) in source.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let bytes = line.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'/' && at + 1 < bytes.len() && bytes[at + 1] == b'/' {
                break;
            }
            if bytes[at] != b'"' || (at > 0 && bytes[at - 1] == b'\'') || (at > 0 && bytes[at - 1] == b'r') {
                at += 1;
                continue;
            }
            let start = at + 1;
            at = start;
            let mut value = String::new();
            while at < bytes.len() {
                match bytes[at] {
                    b'\\' if at + 1 < bytes.len() => {
                        value.push(bytes[at + 1] as char);
                        at += 2;
                    }
                    b'"' => {
                        found.push((line_number + 1, value));
                        at += 1;
                        break;
                    }
                    byte => {
                        value.push(byte as char);
                        at += 1;
                    }
                }
            }
        }
    }
    found
}

fn claim_data_is_held(file: &str, data: &[&str]) {
    for claim in data {
        assert!(held(file, claim), "unheld data claim: {claim}");
    }
}

fn quoted_literals(line: &str) -> impl Iterator<Item = String> + '_ {
    literals(line).into_iter().map(|(_, text)| text)
}

#[test]
fn the_runtime_claim_is_not_a_historical_size_or_part_of_another_word() {
    let readme = "An old build had a 9.9 KB (gzip) runtime. DATA 9.9 KB (gzip) runtime. An 11.0 KB (gzip) runtime;";
    assert!(runtime_size_agrees(readme, "Corten's runtime, described below. Corten's runtime, 11.0 KB gzipped"));
    assert!(!runtime_size_agrees(readme, "Corten's runtime, 9.9 KB gzipped"));
}

#[test]
fn what_the_page_says_is_what_the_documents_say() {
    assert!(runtime_size_agrees(README, SURFACE), "site runtime size differs from README");
    for (file, said, document, source) in HELD {
        assert!(flat(file).contains(said), "the page no longer says: {said}");
        assert!(flat(document).contains(source), "no document says: {source}");
    }
}

#[test]
fn every_named_claim_data_value_is_held() {
    for (_, note) in crate::after::START {
        if !note.is_empty() {
            claim_data_is_held(AFTER, &[note]);
        }
    }
    claim_data_is_held(AFTER, &crate::after::FITS);
    claim_data_is_held(AFTER, &crate::after::ELSEWHERE);
    claim_data_is_held(AFTER, &crate::after::LIMITS);
    for (_, difference) in crate::after::AGAINST {
        claim_data_is_held(AFTER, &[difference]);
    }
    for (_, note) in crate::after::ORDER {
        claim_data_is_held(AFTER, &[note]);
    }
    for (_, note) in crate::steel::HEADERS {
        claim_data_is_held(STEEL, &[note]);
    }
}

#[test]
fn every_built_on_label_is_held() {
    for (name, source) in BUILT_ON_SOURCES {
        for line in source.lines().filter(|line| line.contains("<Built on")) {
            for label in quoted_literals(line) {
                assert!(held(source, &label), "unheld Built on label in {name}: {label}");
            }
        }
    }
}

#[test]
fn new_factual_prose_cannot_arrive_unheld() {
    let mut unheld = Vec::new();
    for (name, source) in PROSE_SOURCES {
        for (line, text) in literals(source) {
            if !text.chars().any(|character| matches!(character, '.' | '!' | '?')) || !factual(&text) {
                continue;
            }
            let claim = text.trim_matches(|character: char| character.is_whitespace() || matches!(character, '(' | ')' | ','));
            if !held(source, claim) && !ALLOWED.iter().any(|(allowed, _)| *allowed == text) {
                unheld.push(format!("{name}:{line}: {text}"));
            }
        }
    }
    assert!(unheld.is_empty(), "new factual page prose must be held or allowed:\n{}", unheld.join("\n"));
}
