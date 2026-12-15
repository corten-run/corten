//! Which build of the runtime a page loads: the whole runtime, or the handlers runtime for a page
//! that says `<Corten handlers />` (docs/design.md#choice-runtime-per-page).
//!
//! The page says it; nothing is looked for as it is served. A link or a form there works as plain
//! HTML. `html!` refuses such a document whose own markup has a `<corten-live>`, a `data-corten-`
//! attribute or a spread; and a page that draws what has no plain HTML to fall back to, or loads a
//! script module importing more from `corten` than the handlers runtime exports (read when the
//! crate compiles: [`super::Script::from_corten`], [`beyond_handlers`]), gets the whole runtime as
//! it renders.

/// The names the handlers runtime (`crates/corten/js/handlers.js`) exports. A page that says
/// `<Corten handlers />` and loads a script that imports another name from `corten` gets the whole
/// runtime. A test checks the built file exports exactly these.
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

#[cfg(test)]
mod tests {
    use super::*;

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
