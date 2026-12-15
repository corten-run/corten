//! Which build of the runtime a page loads: the whole runtime, or the handlers runtime for a page
//! that can reach only handlers and views (docs/design.md#choice-runtime-per-page).
//!
//! The choice is made as the page renders, from what can reach the rest of the runtime: the page's
//! markup, which Corten has whole before it writes the head, and each script it loads: the names it
//! imports from `corten`, read when the crate compiles ([`super::Script::from_corten`]), and
//! whether its code can make what the rest acts on ([`script_needs_whole`]). Nothing is loaded on
//! first use: a page gets everything it can reach when it loads.

use super::Script;

/// The names the handlers runtime (`crates/corten/js/handlers.js`) exports. A page whose script,
/// or a script it imports, imports any other name from `corten` loads the whole runtime. A test
/// checks the built file exports exactly these.
pub const HANDLERS_EXPORTS: &[&str] = &["keep", "ready"];

/// The build of the runtime a page loads.
///
/// ```
/// use corten::script::Runtime;
///
/// // Rows a script fills from a template: handlers and views only.
/// let rows = r#"<table><tbody data-ref="rows"></tbody></table><template><tr><td><a data-ref="pick">x</a></td></tr></template>"#;
/// assert_eq!(Runtime::of(rows, &[]), Runtime::Handlers);
/// // A link, a form, a live part: the whole runtime handles them.
/// assert_eq!(Runtime::of(r#"<a href="/next">Next</a>"#, &[]), Runtime::Whole);
/// assert_eq!(Runtime::of(r#"<form method="post"><button>Save</button></form>"#, &[]), Runtime::Whole);
/// assert_eq!(Runtime::of(r#"<corten-live src="/price"></corten-live>"#, &[]), Runtime::Whole);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    /// [`crate::HANDLERS_JS`]: handlers, refs, `keep()` and views, the page's notice, dev checks,
    /// the client zone and the service worker. No navigation, form submits, patches, live
    /// fragments, feeds or part reads.
    Handlers,
    /// [`crate::RUNTIME_JS`]: everything.
    Whole,
}

impl Runtime {
    /// The build a page needs: [`Runtime::Handlers`] when its markup has nothing only the whole
    /// runtime acts on and each of `scripts` (the scripts it loads, with those they import) runs
    /// on the handlers runtime ([`fits`]); else [`Runtime::Whole`].
    pub fn of(markup: &str, scripts: &[Script]) -> Runtime {
        if scripts.iter().all(fits) && !markup_needs_whole(markup) {
            Runtime::Handlers
        } else {
            Runtime::Whole
        }
    }

    /// The build's source, as Corten serves it.
    pub fn js(self) -> &'static str {
        match self {
            Runtime::Handlers => crate::HANDLERS_JS,
            Runtime::Whole => crate::RUNTIME_JS,
        }
    }
}

/// Whether `script` runs on the handlers runtime: it imports from `corten` only what that exports
/// ([`HANDLERS_EXPORTS`]), and its code makes nothing only the whole runtime acts on
/// ([`script_needs_whole`]).
pub fn fits(script: &Script) -> bool {
    imports_fit(script.from_corten) && !script_needs_whole(script.source)
}

/// Whether a script that imports `from_corten` from `corten` can run on the handlers runtime.
pub(crate) fn imports_fit(from_corten: &[&str]) -> bool {
    from_corten.iter().all(|name| HANDLERS_EXPORTS.contains(name))
}

/// Whether a script's code (`source`, without its comments) may make what only the whole runtime
/// acts on, read as words: a form (`form`, `submit`, `requestSubmit`, `data-patch`), a link or a
/// navigation (`href`, `location`, `navigation`, an `"a"` or `"area"` element, any `createElementNS`),
/// a live fragment or a part read (`corten-live`, `data-corten-`), or markup from a string
/// (`innerHTML`, `outerHTML`, `insertAdjacentHTML`, `setHTML`, `setHTMLUnsafe`,
/// `createContextualFragment`, `parseFromString`, `document.write`). A word in a string or a
/// name that only looks like one (`row.href` on data) costs the page the smaller runtime, never
/// a behavior.
pub fn script_needs_whole(source: &str) -> bool {
    const WORDS: &[&str] = &[
        "form",
        "forms",
        "submit",
        "requestSubmit",
        "href",
        "location",
        "navigation",
        "createElementNS",
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "setHTML",
        "setHTMLUnsafe",
        "createContextualFragment",
        "parseFromString",
    ];
    const TEXT: &[&str] = &["data-patch", "corten-live", "data-corten-", "document.write"];
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let mut words = source.split(|c: char| !ident(c)).filter(|w| !w.is_empty());
    if words.any(|word| WORDS.contains(&word)) || TEXT.iter().any(|text| source.contains(text)) {
        return true;
    }
    // `createElement("a")` or `( 'AREA' )`; any other argument than a quoted name could be either.
    source.match_indices("createElement").any(|(at, _)| {
        let rest = source[at + "createElement".len()..].trim_start();
        let Some(arg) = rest.strip_prefix('(').map(str::trim_start) else { return false };
        let Some(quote) = arg.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) else { return true };
        let name = arg[1..].split(quote).next().unwrap_or("");
        name.eq_ignore_ascii_case("a") || name.eq_ignore_ascii_case("area") || name.contains('$')
    })
}

/// Whether `html` has markup only the whole runtime acts on: a form, a link (`<a>` or `<area>`
/// with an `href`), a `<corten-live>`, a part to read again (a `data-corten-` attribute other than
/// the ones only a swap reads), a script of the page's own (any but JSON data), or a refresh.
/// Every start tag is read, in templates, comments and raw text too, as the HTML tokenizer reads
/// a tag ([`crate::html::tag::read_tag`]): what it takes for one of these is one, so a script that
/// copies a template's markup into the page, or a declarative shadow root, gets the whole runtime
/// too. It may take text for a tag (a `<form` in a comment), which only costs that page the
/// smaller runtime.
pub(crate) fn markup_needs_whole(html: &str) -> bool {
    let bytes = html.as_bytes();
    let mut at = 0;
    while let Some(n) = html[at..].find('<') {
        let start = at + n;
        at = start + 1;
        if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let (mut href, mut read, mut data, mut typed, mut refresh) = (false, false, false, false, false);
        let (name, end, _) = crate::html::tag::read_tag(html, at, |attr, value| {
            let attr = attr.as_bytes();
            href |= attr.eq_ignore_ascii_case(b"href") || ends_with_ignore_case(attr, b":href");
            read |= starts_with_ignore_case(attr, b"data-corten-")
                && !["data-corten-head", "data-corten-page", "data-corten-style"]
                    .iter()
                    .any(|own| attr.eq_ignore_ascii_case(own.as_bytes()));
            // A script of JSON data (`application/ld+json`, an import map, speculation rules) runs
            // nothing. The browser reads the first `type`; a later one only makes this read the
            // script as one that runs.
            if attr.eq_ignore_ascii_case(b"type") {
                let kind = value.trim().as_bytes();
                data = !typed
                    && (kind.windows(4).any(|w| w.eq_ignore_ascii_case(b"json"))
                        || kind.eq_ignore_ascii_case(b"importmap")
                        || kind.eq_ignore_ascii_case(b"speculationrules"));
                typed = true;
            }
            refresh |= attr.eq_ignore_ascii_case(b"http-equiv") && value.trim().eq_ignore_ascii_case("refresh");
        });
        let is = |own: &str| name.eq_ignore_ascii_case(own);
        if read || refresh || is("form") || is("corten-live") || ((is("a") || is("area")) && href) || (is("script") && !data) {
            return true;
        }
        at = end.min(html.len());
    }
    false
}

fn starts_with_ignore_case(text: &[u8], start: &[u8]) -> bool {
    text.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start))
}

fn ends_with_ignore_case(text: &[u8], end: &[u8]) -> bool {
    text.len() >= end.len() && text[text.len() - end.len()..].eq_ignore_ascii_case(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the whole runtime acts on is found wherever the tokenizer would take it for a tag, in
    /// any case; anything else leaves the page the handlers runtime.
    #[test]
    fn markup_that_only_the_whole_runtime_acts_on() {
        for html in [
            r#"<form method="post"></form>"#,
            "<FORM>",
            r#"<a href="/next">Next</a>"#,
            r#"<A HREF=/next>"#,
            r#"<map><area href="/x" alt="x"></map>"#,
            r#"<svg><a xlink:href="/x"><text>x</text></a></svg>"#,
            r#"<template><form></form></template>"#,
            "<!-- <form> -->",
            r#"<corten-live src="/price"></corten-live>"#,
            r#"<noscript data-corten-read-again="2"></noscript>"#,
            r#"<div data-corten-read-now></div>"#,
            r#"<meta http-equiv="Refresh" content="5">"#,
            "<script>alert(1)</script>",
            r#"<script type="module" src="/a.js"></script>"#,
            r#"<script type="text/javascript" type="application/json"></script>"#,
            r#"<input form=x><a href=x"#,
        ] {
            assert!(markup_needs_whole(html), "{html}");
        }
        for html in [
            "",
            "<p>plain text, a < b, 1<2</p>",
            r#"<table><tbody data-ref="rows"></tbody></table><button data-on="click:a.b">Add</button>"#,
            r#"<a data-ref="pick">x</a><a id="top"></a>"#,
            r#"<p data-href="/x">x</p>"#,
            r#"<nav data-corten-page id="nav"></nav><link rel="stylesheet" href="/s.css" data-corten-style>"#,
            r#"<meta name="description" content="a form" data-corten-head>"#,
            r#"<link rel="stylesheet" href="/s.css"><title>Forms</title>"#,
            r#"<script type="application/ld+json">{"@type":"Thing"}</script>"#,
            r#"<SCRIPT TYPE="importmap">{"imports":{}}</SCRIPT>"#,
        ] {
            assert!(!markup_needs_whole(html), "{html}");
        }
    }

    /// A script that imports only what the handlers runtime exports runs on it.
    #[test]
    fn a_script_fits_the_handlers_runtime_by_what_it_imports_from_corten() {
        assert!(imports_fit(&[]) && imports_fit(&["keep"]) && imports_fit(&["keep", "ready"]));
        assert!(!imports_fit(&["subscribe"]) && !imports_fit(&["keep", "patch"]) && !imports_fit(&["patchRoots"]));
    }

    /// Code that can make a form, a link, a live fragment or markup from a string needs the whole
    /// runtime; code that fills rows and keeps state does not.
    #[test]
    fn a_script_that_can_make_what_the_whole_runtime_acts_on_needs_it() {
        for source in [
            "const f = document.createElement('form');",
            "el.requestSubmit();",
            "button.form.submit();",
            "a.href = '/next';",
            "location.assign('/next');",
            "navigation.navigate('/next');",
            "const a = document.createElement(\"a\");",
            "const a = document.createElement( `AREA` );",
            "const a = document.createElement(tag);",
            "const a = document.createElement(`${tag}`);",
            "document.createElementNS(svg, 'a');",
            "host.innerHTML = html;",
            "host.insertAdjacentHTML('beforeend', html);",
            "el.setAttribute('data-patch', '');",
            "const live = document.createElement('corten-live');",
            "document.write('<p>');",
        ] {
            assert!(script_needs_whole(source), "{source}");
        }
        for source in [
            "",
            "rows(body, Row, template).replace(build(1000));",
            "const kept = keep(() => ({ n: 0 })); kept.n += 1; button.textContent = String(kept.n);",
            "const p = document.createElement('p'); p.append(template.content.cloneNode(true));",
            "const formatted = format(value); const transform = platform;",
            "export function select(link, body) {}",
        ] {
            assert!(!script_needs_whole(source), "{source}");
        }
    }

    /// The handlers runtime exports exactly [`HANDLERS_EXPORTS`], and the whole runtime each of them.
    #[test]
    fn the_handlers_runtime_exports_what_its_list_says() {
        let exports = |js: &str| -> Vec<String> {
            let list = js.trim_end().rsplit_once("export{").expect("one export list, last").1;
            let list = list.strip_suffix("};").expect("the list ends the file");
            let mut names: Vec<String> =
                list.split(',').map(|item| item.rsplit(" as ").next().unwrap().trim().to_string()).collect();
            names.sort();
            names
        };
        let mut listed: Vec<String> = HANDLERS_EXPORTS.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(exports(crate::HANDLERS_JS), listed);
        let whole = exports(crate::RUNTIME_JS);
        assert!(listed.iter().all(|name| whole.contains(name)), "{whole:?}");
        assert!(crate::RUNTIME_JS.len() > 4 * crate::HANDLERS_JS.len(), "the handlers runtime is the smaller build");
    }
}
