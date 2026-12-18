//! What the page says in prose that no constant draws, each held to the sentence of the
//! repository it comes from. A document that changes fails the test here, and so does prose that
//! stops saying it; the tables and the figures drawn from them are held in `cert.rs`.
use crate::cert;

const PERFORMANCE: &str = include_str!("../../../docs/performance.md");
const README: &str = include_str!("../../../README.md");
const DESIGN: &str = include_str!("../../../docs/design.md");
const MANIFEST: &str = include_str!("../../../Cargo.toml");
const GETTING_STARTED: &str = include_str!("../../../docs/guide/getting-started.md");
const RESULTS: &str = include_str!("../../../bench/results/README.md");
const APP_GUIDE: &str = include_str!("../../../docs/guide/app.md");
const RELEASE_0_1_0: &str = include_str!("../../../CHANGELOG.0.1.0.md");
const RELEASE_0_2_0: &str = include_str!("../../../CHANGELOG.0.2.0.md");

const CERT: &str = include_str!("cert.rs");
const AFTER: &str = include_str!("after.rs");
const SURFACE: &str = include_str!("surface.rs");
const STEEL: &str = include_str!("steel.rs");
const CORTEN: &str = include_str!("../../../crates/corten/Cargo.toml");
const SEAM: &str = include_str!("seam.rs");

const PAGE_SOURCES: [(&str, &str); 10] = [
    ("after.rs", AFTER),
    ("surface.rs", SURFACE),
    ("steel.rs", STEEL),
    ("seam.rs", SEAM),
    ("layout.rs", include_str!("layout.rs")),
    ("ledger.rs", include_str!("ledger.rs")),
    ("world.rs", include_str!("world.rs")),
    ("cert.rs", CERT),
    ("apart.rs", include_str!("apart.rs")),
    ("cuts.rs", include_str!("cuts.rs")),
];

/// The file that says it, what it says, the document, and what the document says.
const HELD: [(&str, &str, &str, &str); 55] = [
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
        AFTER,
        "needs Node.js; corten check needs TypeScript 6.0 or later",
        README,
        "**Node.js and TypeScript 6.0 or later** for `corten check`",
    ),
    (
        AFTER,
        "serves http://localhost:3000 and reloads on save",
        GETTING_STARTED,
        "corten dev        # http://localhost:3000, rebuilds on save, open pages reload",
    ),
    (AFTER, "HTTP/2 or HTTP/3", README, "serves browsers HTTP/2 or HTTP/3"),
    (AFTER, "The API will change before 1.0.", README, "the API will change before 1.0"),
    (
        AFTER,
        "64 users, from memory and over HTTP",
        README,
        "At 64 users, 43,994 successful requests/s from memory and 12,925 over HTTP",
    ),
    (AFTER, "27,327 against Corten's 20,705", README, "second than Corten (27,327 against 20,705)"),
    (AFTER, "in the earlier round r16", README, "round r16 (2026-11-06 to 2026-11-07"),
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
    (CERT, "Two rounds from November 2026", README, "round r16 (2026-11-06 to 2026-11-07"),
    (CERT, "On a throttled phone, round r16's item page was interactive in ", DESIGN, "round r16's Chromium browser pass"),
    (
        CERT,
        "frameworks: Remix 3 was behind",
        PERFORMANCE,
        "| | **Corten (views)** | Solid 1.9 | Svelte 5 | Vue 3.5 | React 19 | Remix 3 | Plain JS (floor) |",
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
    (SURFACE, "runtime, 18.1 KB gzipped", README, "An 18.1 KB (gzip) runtime"),
    (SEAM, "303 See Other", APP_GUIDE, "303 to the route"),
    (STEEL, "A reload of a page that has not changed is answered 304, with no body.", APP_GUIDE, "a `304` with no body"),
    (CERT, "updating every 10th row", PERFORMANCE, "Update every 10th of 1,000"),
    (CERT, "Both trees predate the 0.2.0 release", RELEASE_0_2_0, "## 0.2.0 (2026-11-11)"),
    (CERT, "Conditions. Round r16 (", PERFORMANCE, "(round r16, the tree at `eea6adb`)"),
    (CERT, "serve 300 of them a second", PERFORMANCE, "CPU for 300 pages a second is the fixed-rate phase"),
    (CERT, "Conditions. Round browser-4 (", PERFORMANCE, "Measured in round browser-4 (2026-11-11, at `3fb4b1ac`"),
    (CERT, "eea6adb", PERFORMANCE, "(round r16, the tree at `eea6adb`)"),
    (CERT, "3fb4b1ac", PERFORMANCE, "Measured in round browser-4 (2026-11-11, at `3fb4b1ac`"),
    (CERT, "round r16", PERFORMANCE, "(round r16, the tree at `eea6adb`)"),
    (CERT, "round browser-4", PERFORMANCE, "Measured in round browser-4 (2026-11-11, at `3fb4b1ac`"),
    (CERT, "0.1.0", RELEASE_0_1_0, "## 0.1.0 (not tagged; `main` as of 2026-10-21)"),
    (CERT, "Taking over 1,000 server-rendered rows", PERFORMANCE, "| Take over 1,000 server-rendered rows |"),
    (CERT, "A dashboard where 200 prices tick", PERFORMANCE, "| Dashboard: 200 prices tick |"),
];

/// Numbers in markup or formatting that are not page claims: each entry names the exact string
/// and why its number is structural, generated, or an example rather than a factual sentence.
/// An entry excuses only the numbers it contains, and an entry that is a bare number excuses only
/// a string that is exactly that number.
const ALLOWED: [(&str, &str, &str); 30] = [
    ("surface.rs", "1,000 samples, each colored by its reading", "the wall's label, held to SAMPLES by surface.rs's test"),
    ("steel.rs", "{hours}:{minutes:02}:{seconds:02}", "the clock is formatted from live elapsed seconds"),
    ("steel.rs", "{minutes}:{seconds:02}", "the clock under an hour is formatted from live elapsed seconds"),
    ("steel.rs", "{}.{:02}", "the memory value is formatted from live bytes"),
    ("steel.rs", "{count} {}", "the CPU value is formatted from live limits"),
    ("steel.rs", "{in_use} of {}{} MiB", "the gauge value is formatted from live memory"),
    ("layout.rs", "utf-8", "HTML charset metadata"),
    ("layout.rs", "width=device-width, initial-scale=1", "viewport metadata"),
    ("layout.rs", "#1c2020", "theme-color CSS value"),
    ("layout.rs", "1280", "Open Graph image width metadata"),
    ("layout.rs", "640", "Open Graph image height metadata"),
    ("layout.rs", "149", "lockup image width metadata"),
    ("layout.rs", "35", "lockup image height metadata"),
    ("world.rs", "274", "mark image width metadata"),
    ("world.rs", "169", "mark image height metadata"),
    ("ledger.rs", "0 requests", "empty live-readout placeholder before the first reading"),
    ("seam.rs", "Layer 2 of 3", "the page's structural layer label"),
    ("surface.rs", "Layer 1 of 3", "the page's structural layer label"),
    ("steel.rs", "Layer 3 of 3", "the page's structural layer label"),
    ("seam.rs", "32", "the input's HTML maximum length"),
    ("steel.rs", "0", "the meter's HTML lower bound"),
    ("steel.rs", "100", "the meter's HTML upper bound"),
    ("steel.rs", "80", "the meter's high-water presentation bound"),
    ("cert.rs", "{},{:03}", "the certificate groups a computed integer for display"),
    ("cert.rs", "170", "certificate image metadata"),
    ("cert.rs", "40", "certificate image metadata"),
    ("cert.rs", "0", "certificate table tabindex metadata"),
    ("apart.rs", "0", "source pane tabindex metadata"),
    ("cert.rs", "On the server, round r16", "certificate table heading, not a claim about a measured value"),
    ("cert.rs", "CPU for 300 a second", "certificate report column heading"),
];

fn flat_contains(text: &str, fragment: &str) -> bool {
    flat(text).contains(&flat(fragment))
}

fn page_source(file: &str) -> Option<&'static str> {
    PAGE_SOURCES.iter().find(|(name, _)| *name == file).map(|(_, source)| *source)
}

/// A file up to its test module: the line `#[cfg(test)]` followed by a line starting
/// `mod tests`, so the same text inside a string does not end the scan early.
fn production(source: &str) -> &str {
    let mut at = 0;
    let mut lines = source.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim_end() == "#[cfg(test)]" && lines.peek().is_some_and(|next| next.starts_with("mod tests")) {
            return &source[..at];
        }
        at += line.len();
    }
    source
}

/// Rust string literals in production source, without comments. The site displays some source
/// files verbatim; those files are handled separately so this check remains about page prose.
fn string_literals(source: &str) -> Vec<&str> {
    let source = production(source);
    let bytes = source.as_bytes();
    let mut literals = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if source[at..].starts_with("//") {
            at += source[at..].find('\n').unwrap_or(bytes.len() - at);
            continue;
        }
        if source[at..].starts_with("/*") {
            at += source[at + 2..].find("*/").map_or(bytes.len() - at, |end| end + 4);
            continue;
        }
        if bytes[at] == b'r' {
            let hashes = bytes[at + 1..].iter().take_while(|&&byte| byte == b'#').count();
            let quote = at + 1 + hashes;
            if quote < bytes.len() && bytes[quote] == b'"' {
                let end =
                    quote + 1 + source[quote + 1..].find(&format!("\"{}", "#".repeat(hashes))).unwrap_or(bytes.len() - quote - 1);
                literals.push(&source[quote + 1..end.min(bytes.len())]);
                at = (end + hashes + 1).min(bytes.len());
                continue;
            }
        }
        if bytes[at] == b'"' {
            let start = at + 1;
            let mut end = start;
            while end < bytes.len() {
                if bytes[end] == b'\\' {
                    end += 2;
                } else if bytes[end] == b'"' {
                    literals.push(&source[start..end]);
                    at = end + 1;
                    break;
                } else {
                    end += 1;
                }
            }
            if end >= bytes.len() {
                break;
            }
            continue;
        }
        at += 1;
    }
    literals
}

fn numbers(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        // A sign written before a number is part of it, unless it joins two values (`2026-11`, `c-8`).
        let before = &text[..at];
        let sign = ["-", "+", "\u{2212}"].into_iter().find(|sign| {
            before.strip_suffix(sign).is_some_and(|rest| !rest.chars().next_back().is_some_and(char::is_alphanumeric))
        });
        let start = at - sign.map_or(0, str::len);
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        while at + 1 < bytes.len() && (bytes[at] == b',' || bytes[at] == b'.') && bytes[at + 1].is_ascii_digit() {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
        }
        found.push(&text[start..at]);
    }
    found
}

/// Each number in `text` with the byte it starts at.
fn placed(text: &str) -> Vec<(usize, &str)> {
    numbers(text).into_iter().map(|number| (number.as_ptr() as usize - text.as_ptr() as usize, number)).collect()
}

/// The spans of `literal` that a held sentence or an exception writes, each with the numbers it
/// may excuse there: a held sentence only those its document also states.
fn spans(file: &str, literal: &str) -> Vec<(usize, usize, Vec<&'static str>)> {
    let mut spans = Vec::new();
    if let Some(source) = page_source(file) {
        for (held_file, said, document, anchor) in HELD {
            if held_file == source && literal.contains(said) && flat_contains(document, anchor) {
                spans.extend(literal.match_indices(said).map(|(at, _)| (at, at + said.len(), numbers(anchor))));
            }
        }
    }
    for (allowed_file, allowed, _) in ALLOWED {
        if allowed_file != file {
            continue;
        }
        // A bare number excuses only a literal that is exactly that number.
        if allowed.bytes().all(|byte| byte.is_ascii_digit()) {
            if literal == allowed {
                spans.push((0, literal.len(), numbers(allowed)));
            }
        } else {
            spans.extend(literal.match_indices(allowed).map(|(at, _)| (at, at + allowed.len(), numbers(allowed))));
        }
    }
    spans
}

/// The numbers in what `cargo build` printed that are not where rustc puts them: an error code, a
/// `-->` location, a line number in the margin, or a count of errors or warnings.
fn cargo_unheld(output: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for line in output.lines().filter(|line| !line.trim_start().starts_with("--> ")) {
        for (at, number) in placed(line) {
            let (before, after) = (&line[..at], &line[at + number.len()..]);
            let code = before.ends_with('E');
            let margin = before.trim().is_empty() && [" |", " -", " +"].iter().any(|mark| after.starts_with(mark));
            let tally = after.starts_with(" previous error") || after.starts_with(" warning");
            if !(code || margin || tally) {
                found.push(number);
            }
        }
    }
    found
}

/// The numbers in `literal` with no source: each occurrence must lie inside a held sentence whose
/// document states it, or inside an exception that writes it. Certificate data is held to the
/// results and rounds by `cert.rs`'s tests, and `cuts.rs`'s verdicts are what `cargo build`
/// printed (its module doc), read by where rustc puts numbers.
fn unheld<'a>(file: &str, literal: &'a str) -> Vec<&'a str> {
    if file == "cuts.rs" && literal.starts_with("error") {
        return cargo_unheld(literal);
    }
    if file == "cert.rs" && cert::number_data().contains(&literal) {
        return Vec::new();
    }
    let spans = spans(file, literal);
    placed(literal)
        .into_iter()
        .filter(|(at, number)| {
            !spans.iter().any(|(start, end, may)| start <= at && at + number.len() <= *end && may.contains(number))
        })
        .map(|(_, number)| number)
        .collect()
}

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
fn every_page_number_has_a_source_or_an_honest_exception() {
    let mut missing = Vec::new();
    for (file, source) in PAGE_SOURCES {
        for literal in string_literals(source) {
            for number in unheld(file, literal) {
                missing.push(format!("{file}: {literal:?} contains {number}"));
            }
        }
    }
    assert!(missing.is_empty(), "unheld page numbers:\n{}", missing.join("\n"));
}

#[test]
fn a_new_number_is_not_held_by_an_unrelated_sentence() {
    assert_eq!(unheld("after.rs", "A new 123 claim."), ["123"]);
    assert!(unheld("after.rs", "The API will change before 1.0.").is_empty());
}

#[test]
fn a_sign_and_the_test_marker_are_read_as_written() {
    assert_eq!(numbers("-64 users, 2026-11-06, c-8, \u{2212}0.2%"), ["-64", "2026", "11", "06", "8", "\u{2212}0.2"]);
    assert_eq!(unheld("after.rs", "-64 users, from memory and over HTTP"), ["-64"]);
    let source = "const A: &str = \"#[cfg(test)]\";\nconst B: &str = \"7 days\";\n#[cfg(test)]\nmod tests {\n    const C: &str = \"9\";\n}\n";
    assert_eq!(string_literals(source), ["#[cfg(test)]", "7 days"]);
}

#[test]
fn each_occurrence_needs_its_own_source() {
    assert!(unheld("seam.rs", "Layer 2 of 3").is_empty());
    assert_eq!(unheld("seam.rs", "Layer 2 of 3, 3 times"), ["3"]);
    // Two held sentences that overlap hold the year once, not twice.
    let conditions = "Conditions. Round browser-4 (2026-11-11, at 3fb4b1ac, Chromium 156 on Linux, Xeon Platinum 8358).";
    assert!(unheld("cert.rs", conditions).is_empty());
    assert_eq!(unheld("cert.rs", &format!("{conditions} Since 2026.")), ["2026"]);
}

#[test]
fn an_exception_excuses_only_its_own_number() {
    assert!(unheld("steel.rs", "0").is_empty());
    assert_eq!(unheld("steel.rs", "Served 10,000 pages."), ["10,000"]);
    assert_eq!(unheld("seam.rs", "Layer 2 of 3, 400 ms"), ["400"]);
}

#[test]
fn cargo_output_holds_only_where_rustc_puts_numbers() {
    let printed = "error[E0425]: cannot find value\n  --> src/lib.rs:67:35\n   |\n67 |     #[route]\n191 -  name\nerror: could not compile (lib) due to 4 previous errors; 1 warning emitted\n";
    assert!(unheld("cuts.rs", printed).is_empty());
    assert_eq!(unheld("cuts.rs", &format!("{printed}It took 12 seconds.")), ["12"]);
}

#[test]
fn what_the_page_says_is_what_the_documents_say() {
    assert!(runtime_size_agrees(README, SURFACE), "site runtime size differs from README");
    for (file, said, document, source) in HELD {
        assert!(flat(file).contains(said), "the page no longer says: {said}");
        assert!(flat_contains(document, source), "no document says: {source}");
        // A held sentence writes a number no more often than its document's sentence does.
        for number in numbers(said) {
            let times = |text: &str| numbers(text).into_iter().filter(|found| *found == number).count();
            assert!(times(source) == 0 || times(said) <= times(source), "{said} writes {number} more often than: {source}");
        }
    }
}
