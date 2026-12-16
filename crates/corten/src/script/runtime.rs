//! Which build of the runtime a page loads: the whole runtime, or the handlers runtime for a page
//! that says `<Corten handlers />` (docs/design.md#choice-runtime-per-page).
//!
//! The page says it; nothing is looked for as it is served. A link or a form there works as plain
//! HTML. `html!` refuses such a document whose own markup has a `<corten-live>` or a
//! `data-corten-` attribute; and a page that draws what has no plain HTML to fall back to, or loads
//! a script module that reaches more of `corten` than the handlers runtime exports (read from
//! every module's imports at startup: `Assets::beyond_handlers`), gets the whole runtime as it
//! renders.

/// The names the handlers runtime (`crates/corten/js/handlers.js`) exports. A page that says
/// `<Corten handlers />` and loads a script that imports another name from `corten` gets the whole
/// runtime. A test checks the built file exports exactly these.
pub const HANDLERS_EXPORTS: &[&str] = &["keep", "ready"];

/// The build of the runtime a page loads: [`Runtime::Whole`] under `<Corten />`,
/// [`Runtime::Handlers`] under `<Corten handlers />`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    /// [`crate::HANDLERS_JS`]: handlers, refs, `keep()` and views, the page's notice, dev checks,
    /// the client zone, the service worker and an empty submit key's fill. No navigation, patch
    /// submits, patches, live fragments, feeds or part reads.
    Handlers,
    /// [`crate::RUNTIME_JS`]: everything.
    Whole,
}

impl Runtime {
    /// Every build, each at its own index (checked at compile time below), so a table made from it
    /// is indexed by `runtime as usize`. The app's table of runtime URLs and scripts' directories
    /// (`Shared::runtimes`, made in `page.rs`) makes each entry with a match that names every build,
    /// so a build added to the enum fails to compile there until it has an entry, and is then added
    /// here.
    pub(crate) const ALL: [Runtime; 2] = [Runtime::Handlers, Runtime::Whole];

    /// The build's source, as Corten serves it.
    pub fn js(self) -> &'static str {
        match self {
            Runtime::Handlers => crate::HANDLERS_JS,
            Runtime::Whole => crate::RUNTIME_JS,
        }
    }
}

const _: () = {
    let mut at = 0;
    while at < Runtime::ALL.len() {
        assert!(Runtime::ALL[at] as usize == at, "each build is in Runtime::ALL at its own index");
        at += 1;
    }
};

#[cfg(test)]
mod tests {
    use super::*;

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
