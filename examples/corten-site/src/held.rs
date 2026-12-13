//! What the page says in prose that no constant draws, each held to the sentence of the
//! repository it comes from. A document that changes fails the test here, and so does prose that
//! stops saying it; the tables and the figures drawn from them are held in `cert.rs`.

const PERFORMANCE: &str = include_str!("../../../docs/performance.md");
const README: &str = include_str!("../../../README.md");
const DESIGN: &str = include_str!("../../../docs/design.md");
const MANIFEST: &str = include_str!("../../../Cargo.toml");
const GETTING_STARTED: &str = include_str!("../../../docs/guide/getting-started.md");
const RESULTS: &str = include_str!("../../../bench/results/README.md");

const CERT: &str = include_str!("cert.rs");
const AFTER: &str = include_str!("after.rs");
const SURFACE: &str = include_str!("surface.rs");
const STEEL: &str = include_str!("steel.rs");
const CORTEN: &str = include_str!("../../../crates/corten/Cargo.toml");

/// The file that says it, what it says, the document, and what the document says.
const HELD: [(&str, &str, &str, &str); 31] = [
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
    (AFTER, "and Node.js and TypeScript 6.0 or later for ", README, "**Node.js and TypeScript 6.0 or later** for `corten check`"),
    (
        CERT,
        " did not verify its HTTP-upstream timing (the single-process upstream lacked CPU headroom for the fastest adapters), so these figures stay at the earlier commit (",
        README,
        "The 2026-12-13 run at `12de6b2574ff` did not verify its HTTP-upstream timing (the single-process upstream lacked CPU headroom for the fastest adapters), so these figures stay at the earlier commit ([#3253",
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
    (AFTER, "Corten is 0.3: usable and tested", README, "Corten is 0.3: usable and tested, on Rust 1.89 or later"),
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
