//! What the page says in prose that no constant draws, each held to the sentence of the
//! repository it comes from. A document that changes fails the test here, and so does prose that
//! stops saying it; the tables and the figures drawn from them are held in `cert.rs`.
use crate::cert;

const README: &str = include_str!("../../../README.md");
const SELLER_DESK: &str = include_str!("../../seller-desk/README.md");
const DECK_BUILDER: &str = include_str!("../../deck-builder/README.md");
const EXAMPLES: &str = include_str!("examples.rs");
const APP_GUIDE: &str = include_str!("../../../docs/guide/app.md");
const GETTING_STARTED: &str = include_str!("../../../docs/guide/getting-started.md");
const CATALOG_REPORT: &str = include_str!("../../../bench/results/catalog-page/report.md");

const CERT: &str = include_str!("cert.rs");
const AFTER: &str = include_str!("after.rs");
const SURFACE: &str = include_str!("surface.rs");
const STEEL: &str = include_str!("steel.rs");
const SEAM: &str = include_str!("seam.rs");

const PAGE_SOURCES: [(&str, &str); 11] = [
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
    ("examples.rs", EXAMPLES),
];

/// The file that says it, what it says, the document, and what the document says.
const HELD: [(&str, &str, &str, &str); 14] = [
    (EXAMPLES, "a grid of 500 cards", SELLER_DESK, "a grid of 500 cards"),
    (EXAMPLES, "collection of 240 cards", DECK_BUILDER, "collection of 240 cards"),
    (AFTER, "Correctness, security, privacy and reliability", README, "1. Correctness, security, privacy and reliability."),
    (AFTER, "Performance at the user's end", README, "2. Performance at the user's end."),
    (AFTER, "Compile-time safety and one way to do things", README, "3. Compile-time safety and one way to do things:"),
    (AFTER, "Developer convenience", README, "4. Developer convenience."),
    (AFTER, "The API will change before 1.0.", README, "the API will change before 1.0"),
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
    (
        AFTER,
        "Corten speaks HTTP/1.1",
        README,
        "`corten::serve` speaks HTTP/1.1, so an app with live streams goes behind a proxy or CDN",
    ),
    (SURFACE, "runtime, 18.1 KB gzipped", README, "An 18.1 KB (gzip) runtime"),
    (SEAM, "303 See Other", APP_GUIDE, "303 to the route"),
    (STEEL, "A reload of a page that has not changed is answered 304, with no body.", APP_GUIDE, "a `304` with no body"),
    (
        AFTER,
        "In the latest Catalog Page run, Corten served more pages a second than axum with Maud at 64 users, from memory and over HTTP.",
        CATALOG_REPORT,
        "64 users",
    ),
];

/// Numbers in markup or formatting that are not page claims: each entry names the exact string
/// and why its number is structural, generated, or an example rather than a factual sentence.
/// An entry excuses only the numbers it contains, and an entry that is a bare number excuses only
/// a string that is exactly that number.
const ALLOWED: [(&str, &str, &str); 27] = [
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
    ("cert.rs", "170", "certificate image metadata"),
    ("cert.rs", "40", "certificate image metadata"),
    ("cert.rs", "0", "certificate table tabindex metadata"),
    ("apart.rs", "0", "source pane tabindex metadata"),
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
