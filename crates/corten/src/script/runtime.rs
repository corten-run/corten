//! Which build of the runtime a page loads: the whole runtime, or the handlers runtime for a page
//! that says `<Corten handlers />` (docs/design.md#choice-runtime-per-page).
//!
//! The page says it; nothing is looked for as it is served. `html!` refuses such a document whose
//! own markup has what only the whole runtime acts on, and `corten dev` checks what the compiler
//! cannot see: what its components and expressions draw ([`needs_whole`]), and the names its
//! script modules import from `corten`, read when the crate compiles
//! ([`super::Script::from_corten`], [`beyond_handlers`]).

/// The names the handlers runtime (`crates/corten/js/handlers.js`) exports. A page that says
/// `<Corten handlers />` and loads a script that imports another name from `corten` is refused
/// under `corten dev`. A test checks the built file exports exactly these.
pub const HANDLERS_EXPORTS: &[&str] = &["keep", "ready"];

/// The build of the runtime a page loads: [`Runtime::Whole`] under `<Corten />`,
/// [`Runtime::Handlers`] under `<Corten handlers />`.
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
    /// The build's source, as Corten serves it.
    pub fn js(self) -> &'static str {
        match self {
            Runtime::Handlers => crate::HANDLERS_JS,
            Runtime::Whole => crate::RUNTIME_JS,
        }
    }
}

/// The first of `from_corten` (the names a script imports from `corten`) that the handlers runtime
/// does not export ([`HANDLERS_EXPORTS`]).
pub(crate) fn beyond_handlers(from_corten: &[&'static str]) -> Option<&'static str> {
    from_corten.iter().copied().find(|name| !HANDLERS_EXPORTS.contains(name))
}

/// What in `html` only the whole runtime acts on, said for an error: a form, a link (`<a>` or
/// `<area>` with an `href`), a `<corten-live>`, or a part to read again (a `data-corten-`
/// attribute other than the ones only a swap reads). Every start tag is read, in templates,
/// comments and raw text too, as the HTML tokenizer reads a tag ([`crate::html::tag::read_tag`]),
/// so markup a script copies into the page from a template counts. Run under `corten dev` only,
/// on a page that says `<Corten handlers />`.
#[cfg(debug_assertions)]
pub(crate) fn needs_whole(html: &str) -> Option<&'static str> {
    let bytes = html.as_bytes();
    let mut at = 0;
    while let Some(n) = html[at..].find('<') {
        let start = at + n;
        at = start + 1;
        if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let (mut href, mut read) = (false, false);
        let (name, end, _) = crate::html::tag::read_tag(html, at, |attr, _| {
            let attr = attr.as_bytes();
            href |= attr.eq_ignore_ascii_case(b"href") || ends_with_ignore_case(attr, b":href");
            read |= starts_with_ignore_case(attr, b"data-corten-")
                && !["data-corten-head", "data-corten-page", "data-corten-style"]
                    .iter()
                    .any(|own| attr.eq_ignore_ascii_case(own.as_bytes()));
        });
        let is = |own: &str| name.eq_ignore_ascii_case(own);
        if is("form") {
            return Some("a <form>");
        }
        if (is("a") || is("area")) && href {
            return Some("a link (an <a> or <area> with an href)");
        }
        if is("corten-live") {
            return Some("a <corten-live>");
        }
        if read {
            return Some("a part to read again (ReadAgain)");
        }
        at = end.min(html.len());
    }
    None
}

#[cfg(debug_assertions)]
fn starts_with_ignore_case(text: &[u8], start: &[u8]) -> bool {
    text.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start))
}

#[cfg(debug_assertions)]
fn ends_with_ignore_case(text: &[u8], end: &[u8]) -> bool {
    text.len() >= end.len() && text[text.len() - end.len()..].eq_ignore_ascii_case(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the whole runtime acts on is found wherever the tokenizer would take it for a tag, in
    /// any case; anything else is left to the handlers runtime.
    #[cfg(debug_assertions)]
    #[test]
    fn markup_that_only_the_whole_runtime_acts_on() {
        for (html, what) in [
            (r#"<form method="post"></form>"#, "form"),
            ("<FORM>", "form"),
            (r#"<a href="/next">Next</a>"#, "link"),
            (r#"<A HREF=/next>"#, "link"),
            (r#"<map><area href="/x" alt="x"></map>"#, "link"),
            (r#"<svg><a xlink:href="/x"><text>x</text></a></svg>"#, "link"),
            (r#"<template><form></form></template>"#, "form"),
            ("<!-- <form> -->", "form"),
            (r#"<corten-live src="/price"></corten-live>"#, "corten-live"),
            (r#"<noscript data-corten-read-again="2"></noscript>"#, "read again"),
            (r#"<div data-corten-read-now></div>"#, "read again"),
            (r#"<input form=x><a href=x"#, "link"),
        ] {
            assert!(needs_whole(html).is_some_and(|said| said.contains(what)), "{html}: {:?}", needs_whole(html));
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
            "<script>alert(1)</script>",
        ] {
            assert_eq!(needs_whole(html), None, "{html}");
        }
    }

    /// A script that imports only what the handlers runtime exports runs on it.
    #[test]
    fn a_script_fits_the_handlers_runtime_by_what_it_imports_from_corten() {
        assert_eq!(beyond_handlers(&[]), None);
        assert_eq!(beyond_handlers(&["keep", "ready"]), None);
        assert_eq!(beyond_handlers(&["subscribe"]), Some("subscribe"));
        assert_eq!(beyond_handlers(&["keep", "patch"]), Some("patch"));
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
