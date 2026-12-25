//! Static files with one content version in the URL: `/assets/{version}/style.css`.
//!
//! The app's static directory is compiled into the program by [`embed!`], which gives each file
//! a constant, so a page names one by it and a missing file does not compile:
//!
//! ```
//! corten::assets::embed!(pub struct Static = "src/assets/fixture");
//!
//! # use corten::prelude::*;
//! fn head(req: &Req) -> impl Render + '_ {
//!     html! { <link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}> }
//! }
//! let _ = App::new(Routes::new()).assets(Static);
//! ```
//!
//! ```compile_fail,E0599
//! corten::assets::embed!(pub struct Static = "src/assets/fixture");
//!
//! # use corten::prelude::*;
//! fn head(req: &Req) -> impl Render + '_ {
//!     html! { <link rel="stylesheet" href={req.asset(Static::STYLES_CSS)}> }
//! }
//! ```
//!
//! A directory that is not there, or two files with one constant (`item-1.svg` and
//! `item_1.svg`), do not compile, nor does a file name a URL cannot carry as it is (a space,
//! `#`, `?`, `%`; the fixture has `50%.css`):
//!
//! ```compile_fail
//! corten::assets::embed!(pub struct Static = "src/assets/missing");
//! ```
//!
//! ```compile_fail
//! corten::assets::embed!(pub struct Static = "src/assets/clash");
//! ```
//!
//! ```compile_fail
//! corten::assets::embed!(pub struct Static = "src/assets/unsafe");
//! ```
//!
//! Nor does a path outside the directory it names (the crate's root, `..`, an absolute path):
//!
//! ```compile_fail
//! corten::assets::embed!(pub struct Static = "src/..");
//! ```
//!
//! The program is the whole deploy: nothing is read from disk, except under `corten dev`, which
//! reads the directory the macro read, so a file added to it is served without a rebuild. The
//! files are hashed at startup. Every URL carries the
//! hash, so browsers, CDNs and the service worker may cache the files forever, and a deploy
//! that changes any file changes every URL. The version is a directory prefix, not a per-file
//! name, so scripts keep importing each other with relative paths. Handler scripts
//! (`#[component(js)]` and `script!`, compiled into the binary) are served from
//! `scripts/{name}.js` in the same version, the app's typed events from `events.js` (imported as
//! `corten/events`), and the components' stylesheets, joined in the order the app lists them,
//! from `components.css`, except an area's (`Area::components`), which are joined into
//! `sections/{prefix}.css`, and those several areas list, joined into a file the areas share
//! (`sections/search+categories.css`).
//!
//! During a rolling deploy a page from the old version can ask a new server for an old URL. It
//! gets the current file with `Cache-Control: no-cache`, so nothing caches the mismatch, under
//! the current file's strong tag, and a range of it is answered as this version's is. A server
//! cannot tell an older version from a newer one, so an old server answers a new URL the same way
//! (`docs/design.md#choice-asset-ranges` has what that costs a player).
//!
//! A script names the runtime by the runtime's own URL ([`crate::script::link`]), a hash of the
//! runtime's content, not through the page, so this matters only for a deploy that changes the
//! runtime. A page that imports a script late (an upload field's module, a component a live
//! fragment or a patch brings) from a server of the other version, during a rolling deploy or, for
//! a page the old version drew, any time after it, gets a script that names the other runtime. The
//! browser loads that runtime beside the page's own, or asks a server of the page's version, which
//! serves only its own runtime, and the import fails with a 404. A second runtime adds no listener,
//! policy or element, so events are handled once: the first puts its exports under
//! `Symbol.for("corten.runtime")` on `globalThis`, and the second's hand each call to them. A
//! runtime from before that slot (found by its `<corten-live>` definition) has none, so beside it a
//! call throws an error that asks for a reload. A navigation meets the new shell key
//! (`corten-shell`) and loads the whole page, which ends it.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::response::IntoResponse;
use crate::response::Response;
use bytes::Bytes;
use http::header;
use http::HeaderMap;
use http::HeaderValue;
use http::Method;
use http::StatusCode;

use crate::router::{get, MatchedPath, Table};

use crate::{fnv, Component};

pub use corten_macros::embed;

/// A static directory compiled into the program: the struct [`embed!`] declares. Give it to
/// `App::assets`.
pub trait Embed {
    /// Where the macro read the directory, for `corten dev` to read again: its full path in a
    /// debug build, empty in a release build (which never reads the disk).
    const DIR: &'static str;
    /// The struct's path (`shop::views::Static`), which each of its files carries, so a file of
    /// another app's directory is found in debug builds.
    const OWNER: &'static str;
    /// Each file: its path in the directory (`icons/192.png`) and its bytes.
    const FILES: &'static [(&'static str, &'static [u8])];
}

/// A file of the app's static directory, a constant [`embed!`] makes (`Static::STYLE_CSS`).
/// `req.asset(file)` is its versioned URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asset {
    /// The `embed!` struct's path ([`Embed::OWNER`]), by a thin reference to it, so the constant
    /// is four words with the flag below. A release build reads it too: a PWA's file of another
    /// directory is a startup panic in every build.
    owner: &'static &'static str,
    path: &'static str,
    /// Whether it is a script module, by its extension ([`is_module`]): fixed as the constant is
    /// made, so writing the URL of any other file (a stylesheet, an image) notes nothing.
    module: bool,
}

impl Asset {
    #[doc(hidden)]
    pub const fn __embedded(owner: &'static &'static str, path: &'static str) -> Self {
        Asset { owner, path, module: is_module(path) }
    }

    /// Its path in the directory, `icons/192.png`.
    pub const fn path(self) -> &'static str {
        self.path
    }

    /// The `embed!` struct it is a file of (`shop::Static`).
    pub(crate) const fn owner(self) -> &'static str {
        self.owner
    }
}

/// A static file's versioned URL, written where it is used: `/assets/{version}/style.css`: the
/// prefix and the path, whose variant is what the page learns. The prefix is a slice: a thin
/// reference to the `String` made the URL a word smaller and each URL a page's markup writes
/// about 4 instructions dearer (docs/design.md#choice-runtime-per-page).
#[derive(Clone, Copy)]
pub struct AssetUrl<'a> {
    prefix: &'a str,
    path: UrlPath<'a>,
}

/// An [`AssetUrl`]'s path, and what a page that writes it learns of whether it is a script module
/// that needs the whole runtime ([`beyond_handlers`]). Each variant holds the path alone, so the
/// variant is a byte beside it: `req.asset` copies a file's [`Asset::module`] into it, with no
/// branch.
#[derive(Clone, Copy)]
enum UrlPath<'a> {
    /// A file that notes nothing: one named in code that is no script module ([`Asset`] says so),
    /// one found by a name from data (`find`) that is not a module needing the whole runtime, and
    /// one no directory serves.
    Plain(&'a str),
    /// A script module named in code (`req.asset(Static::APP_JS)`), not looked up: its path is
    /// noted as the page writes it, and looked up as the page ends only when it says
    /// `<Corten handlers />` ([`crate::page::wrote_module`]).
    Named(&'static str),
    /// A file found by a name from data (`find`) whose lookup already said it is a module that
    /// needs the whole runtime.
    Whole(&'a str),
}

impl std::fmt::Debug for AssetUrl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssetUrl").field("prefix", &self.prefix).field("path", &self.path()).finish()
    }
}

impl<'a> AssetUrl<'a> {
    /// `/{path}`, for a file no directory serves.
    pub(crate) const fn unserved(path: &'a str) -> Self {
        AssetUrl { prefix: "/", path: UrlPath::Plain(path) }
    }

    #[inline]
    fn path(&self) -> &'a str {
        match self.path {
            UrlPath::Plain(path) | UrlPath::Named(path) | UrlPath::Whole(path) => path,
        }
    }

    #[inline]
    fn write(&self, out: &mut String) {
        self.note_module();
        out.push_str(self.prefix);
        crate::view::Render::render(self.path(), out);
    }

    /// A page's own module is linked to the whole runtime at this URL, so a page that writes the
    /// URL of one that needs it, drawn or formatted, as it renders (in a component's body or its
    /// props too) gets it. One that takes only what the handlers runtime has works beside it,
    /// whichever loads first (docs/design.md#choice-runtime-per-page). A named file is not looked
    /// up here: a module's path is noted, and a page that says `<Corten />` pays that note and no
    /// lookup. A URL formatted before the page renders (in the handler) is a string by then, which
    /// says nothing; `corten dev` warns of the module it loads beside the handlers runtime.
    #[inline]
    fn note_module(&self) {
        match self.path {
            UrlPath::Plain(_) => {}
            UrlPath::Named(path) => crate::page::wrote_module(path),
            UrlPath::Whole(_) => crate::page::drew_whole(crate::page::Drew::Module),
        }
    }
}

/// Whether `path` names a script module, by its extension alone: compared byte by byte, and asked
/// as an [`Asset`] constant is made, so a page that writes its URL does not ask it.
#[inline]
pub(crate) const fn is_module(path: &str) -> bool {
    matches!(path.as_bytes(), [.., b'.', b'j', b's'] | [.., b'.', b'm', b'j', b's'])
}
impl std::fmt::Display for AssetUrl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.note_module();
        f.write_str(self.prefix)?;
        f.write_str(self.path())
    }
}

impl crate::view::Render for AssetUrl<'_> {
    #[inline]
    fn render(&self, out: &mut String) {
        self.write(out)
    }
}

impl crate::view::AttrValue for AssetUrl<'_> {
    #[inline]
    fn write_attr(&self, name: &str, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        self.write(out);
        out.push('"');
    }
}

/// The file the components' stylesheets are joined into.
pub const STYLESHEET: &str = "components.css";

/// The rules `components.css` starts with: an element with `hidden`, a closed popover and a
/// closed `<dialog>` are not drawn, whatever `display` a component's rule gives them (a class's
/// `display: grid` otherwise wins over the browser's own rule for each, so a card look on a
/// popover drew it open on every load). `hidden="until-found"` keeps the browser's behavior, so
/// find-in-page still reveals it. A `<dialog popover>` is shown open either way (`showModal()`
/// sets `open`, `showPopover()` makes it `:popover-open`). The popover's test is inside `:where`,
/// a forgiving list, so an engine that cannot read `:popover-open` drops only that rule; each
/// rule starts at an attribute or a tag, so the engine tries it only on those elements. A closing
/// transition of `display` (`allow-discrete`) runs as it would without the rule, as a transition
/// outranks `!important`; a `@keyframes` that animates `display` is held at `none`, and a closed
/// dialog kept drawn to fade out needs the app's own `!important` rule with more weight.
pub(crate) const HIDDEN_RULE: &str = "[hidden]:where(:not([hidden=until-found i])){display:none!important}\n\
    [popover]:where(:not(:popover-open,dialog[open])){display:none!important}\n\
    dialog:where(:not([open],[popover])){display:none!important}\n";

/// The module of the app's typed events, `corten/events`.
pub const EVENTS: &str = "events.js";

/// The module of the app's view classes, `corten/views`.
pub const VIEWS: &str = "views.js";

/// The directory of every script module again, linked to the handlers runtime
/// ([`crate::handlers_path`]) in place of the whole one, for a page that says `<Corten handlers />`
/// (docs/design.md#choice-runtime-per-page). A module's URL names the runtime it imports, so a page
/// that loads that runtime loads its scripts from here, and each import between them stays here.
pub const HANDLERS_DIR: &str = "corten-handlers/";

/// The start of `events.js`: one class per `#[event]`, which bubbles and carries its fields.
const EVENT_CLASS: &str = "// The app's typed events (#[event]), generated by Corten.
const event = (type) =>
  class extends Event {
    constructor(init = {}) {
      super(type, { bubbles: true, composed: true });
      Object.assign(this, init);
    }
  };
";

/// Cache header for a URL that can never change.
pub(crate) const IMMUTABLE: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");

/// The path browsers ask for an icon on their own, for a document that names none (a PDF, an
/// image or JSON opened in a tab), and feed readers and crawlers too.
pub(crate) const FAVICON_PATH: &str = "/favicon.ico";

/// How long a cache keeps the icon at [`FAVICON_PATH`]: a day, since the path never changes as
/// a versioned URL does; with its ETag, a cache then asks again for a 304.
const FAVICON_CACHE: HeaderValue = HeaderValue::from_static("public, max-age=86400");

/// How long a cache keeps the 404 at [`FAVICON_PATH`] when the app has no icon: an hour, so a
/// deploy that adds one is seen soon, by a CDN too.
const NO_FAVICON_CACHE: HeaderValue = HeaderValue::from_static("public, max-age=3600");

/// The route Corten adds at [`FAVICON_PATH`] when no route of the app's is there: the static
/// directory's `favicon.ico` (`image/x-icon`), else its `favicon.svg` (`image/svg+xml`), each
/// with its ETag and a day's cache; with neither, a 404 with no body and an hour's cache. Chosen
/// once, at startup, and no layout read or page runs for it (#1056).
pub(crate) fn favicon(assets: Option<&Arc<Assets>>, staged: bool) -> Table {
    let delivery = if staged { Delivery::App } else { Delivery::Direct };
    let icon = assets.and_then(|assets| {
        let path = ["favicon.ico", "favicon.svg"].into_iter().find(|path| assets.files.contains_key(*path))?;
        Some((assets.clone(), path))
    });
    Table::new().route(
        FAVICON_PATH,
        get(move |method: Method, headers: HeaderMap| {
            let icon = icon.clone();
            async move {
                match icon {
                    Some((assets, path)) => assets.serve(path, (&method, &headers, None), FAVICON_CACHE, Url::Fixed, delivery),
                    None => {
                        let mut res = (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, NO_FAVICON_CACHE)]).into_response();
                        res.extensions_mut().insert(crate::page::AsIs);
                        res
                    }
                }
            }
        }),
    )
}

struct File {
    #[cfg(not(feature = "compress-rust"))]
    body: Bytes,
    #[cfg(feature = "compress-rust")]
    body: crate::compress::Precompressed,
    content_type: &'static str,
    hash: u64,
    identity_tag: HeaderValue,
    #[cfg(feature = "compress-rust")]
    weak_identity_tag: Option<HeaderValue>,
    #[cfg(feature = "compress-rust")]
    stored_tags: [std::sync::OnceLock<HeaderValue>; 2],
    /// It is a script module that needs the whole runtime ([`beyond_handlers`]), so a page that
    /// writes its URL gets it ([`AssetUrl`]).
    whole: bool,
}

#[cfg(feature = "compress-rust")]
impl File {
    fn stored_tag(&self, body: &Bytes, coding: crate::compress::Coding) -> HeaderValue {
        use crate::compress::Coding;

        let slot = match coding {
            Coding::Brotli => &self.stored_tags[0],
            Coding::Gzip => &self.stored_tags[1],
            #[cfg(feature = "compress")]
            Coding::Zstd => unreachable!("static files store only Brotli and gzip"),
        };
        // The encoder can change without changing the identity bytes or the URL.
        slot.get_or_init(|| etag(fnv::hash(body), Some(coding.tag()))).clone()
    }
}

/// A script module's tag in a page's head.
struct ModuleTag {
    name: Box<str>,
    tag: Box<str>,
    /// The same tags for a page that loads the handlers runtime: its modules from [`HANDLERS_DIR`].
    handlers_tag: Box<str>,
    /// The preload tag of each module it imports, and theirs, without its own: what a page the
    /// runtime swaps in carries, since the runtime imports the module itself.
    imports: Box<[Box<str>]>,
    /// It imports the typed events, so a page that loads it preloads them.
    imports_events: bool,
    /// It, or a module it imports, imports the views (`corten/views`).
    imports_views: bool,
    /// Why it needs the whole runtime, said for a warning: it, or a module it reaches by a static
    /// or a literal dynamic import, takes from `corten` more than the handlers runtime exports
    /// ([`crate::script::HANDLERS_EXPORTS`]), computes a module's name, or names one Corten does
    /// not serve beside it ([`beyond_handlers`]). A page that loads it gets the whole runtime.
    beyond_handlers: Option<Box<str>>,
}

/// A directory of static files served under a versioned prefix. Load it once, at startup.
pub struct Assets {
    mount: String,
    version: String,
    prefix: String,
    scripts_dir: String,
    /// `{prefix}corten-handlers/scripts/` ([`HANDLERS_DIR`]).
    handlers_scripts_dir: String,
    files: HashMap<String, File>,
    /// Names with a module at `scripts/{name}.js`.
    scripts: std::collections::HashSet<String>,
    /// The components' and `script!` modules: they hand their exports to the runtime as they run, so a
    /// page loads them with a module script of its own.
    registered: std::collections::HashSet<String>,
    /// Each script module's tag in a page's head, sorted by name: a `<script type="module">` for a
    /// registered module, else a `<link rel="modulepreload">`. Made here so a page only looks it up.
    module_tags: Box<[ModuleTag]>,
    /// The views' module preload tag, when the app lists any `#[component(view)]`, and the one in
    /// [`HANDLERS_DIR`].
    views_tag: Option<[Box<str>; 2]>,
    /// The typed events' module preload tag, when a listed script imports any `#[event]`, and the
    /// one in [`HANDLERS_DIR`].
    events_tag: Option<[Box<str>; 2]>,
    /// The joined component stylesheets' URL, when any component has one.
    stylesheet: Option<String>,
    /// Each section stylesheet: the prefixes whose pages link it, its URL and the components in it.
    sections: Vec<Section>,
    /// The `embed!` struct the files came from (`Embed::OWNER`), when the app gave one.
    pub(crate) owner: Option<&'static str>,
}

impl Assets {
    /// Reads every file under `dir` and serves them at `{mount}/{version}/...` (`mount` is
    /// usually `/assets`).
    #[cfg(test)]
    pub(crate) fn load(dir: impl AsRef<Path>, mount: &str) -> io::Result<Self> {
        Self::build(Some(dir.as_ref()), &[], mount)
    }

    /// The files under `dir` (when given), each script at `scripts/{name}.js`, the typed events in
    /// `events.js` and the components' stylesheets joined into `components.css`, served at
    /// `{mount}/{version}/...`. A component listed twice counts once; two different scripts with one
    /// name or two components with one class prefix (`ui::Card` and `admin::Card`) are an error.
    #[cfg(test)]
    pub(crate) fn build(dir: Option<&Path>, components: &[Component], mount: &str) -> io::Result<Self> {
        let files = match dir {
            Some(dir) => read_dir(dir)?,
            None => Vec::new(),
        };
        Self::build_with(files, components, &[], mount)
    }

    /// The files, components and sections, with sections: each section's components are served the same way, but
    /// their stylesheets are joined into `sections/{prefix}.css` instead of `components.css`. A
    /// component several sections list is in one file those sections share,
    /// `sections/{a}+{b}.css`, with the others the same sections share. A component with a
    /// stylesheet is in `components` or in sections, not both, and a token file's (global)
    /// stylesheet only in `components`.
    pub(crate) fn build_with(
        files: Vec<(String, Bytes)>,
        components: &[Component],
        sections: &[(&str, &[Component])],
        mount: &str,
    ) -> io::Result<Self> {
        let mount = mount.trim_end_matches('/');
        assert!(mount.starts_with('/'), "the assets mount is an absolute path, like /assets");
        let mut sources = files;
        sources.reserve(components.len() + 1);
        let clash = |message: String| io::Error::new(io::ErrorKind::AlreadyExists, message);
        // Where each component is listed: 0 is `components`, i + 1 the section i.
        // Each script's typed events follow it, where it is listed.
        let listed = components
            .iter()
            .map(|c| (0, c))
            .chain(sections.iter().enumerate().flat_map(|(i, (_, list))| list.iter().map(move |c| (i + 1, c))))
            .flat_map(|(at, c)| {
                let events = c.script.as_ref().map_or(&[][..], |s| s.events);
                std::iter::once((at, c)).chain(events.iter().map(move |e| (at, e)))
            });
        let place = |at: usize| if at == 0 { "App::components".to_string() } else { format!("the area {}", sections[at - 1].0) };
        // The sections that list each styled component: one that several list is in their shared file.
        let mut listed_in: Vec<(&str, Vec<usize>)> = Vec::new();
        for (i, (_, list)) in sections.iter().enumerate() {
            for c in list.iter().filter(|c| c.style.is_some()) {
                match listed_in.iter_mut().find(|(name, _)| *name == c.name) {
                    Some((_, at)) if !at.contains(&(i + 1)) => at.push(i + 1),
                    Some(_) => {}
                    None => listed_in.push((c.name, vec![i + 1])),
                }
            }
        }
        let mut seen: Vec<(&Component, usize)> = Vec::new();
        // The token files' breakpoints, which an `@media` rule of a component's names (`(--md)`):
        // each name, width and file. Two files may give one name different widths (the kit's
        // theme beside an app's); that stops the app only when a component names it.
        let mut breakpoints: Vec<Breakpoint> = Vec::new();
        for style in components.iter().filter_map(|c| c.style) {
            for &(name, width) in style.breakpoints {
                if !breakpoints.iter().any(|b| b.0 == name && same_width(b.1, width)) {
                    breakpoints.push((name, width, style.file));
                }
            }
        }
        // Each stylesheet: the sections that link it (none: `components.css`), its CSS and the
        // components in it.
        let mut sheets: Vec<(Vec<usize>, String, Vec<&'static str>)> = Vec::new();
        let mut events = String::new();
        let mut registered = std::collections::HashSet::new();
        // The scripts that import `corten/events`, so a page that loads one preloads it too.
        let mut imports_events = std::collections::HashSet::new();
        // The scripts that import `corten/views`, so a page the runtime swaps in preloads it with them.
        let mut imports_views = std::collections::HashSet::new();
        // The script modules each listed script imports from its directory, preloaded with it.
        let mut module_imports: HashMap<String, &'static [&'static str]> = HashMap::new();
        for (at, component) in listed {
            if let Some((same, first)) = seen.iter().find(|(c, _)| c.name == component.name) {
                let script = |c: &Component| c.script.map(|s| s.source);
                let style = |c: &Component| c.style.map(|s| s.css);
                let event = |c: &Component| c.event.map(|e| e.name);
                let view = |c: &Component| c.view.map(|v| v.js);
                if script(same) == script(component)
                    && style(same) == style(component)
                    && event(same) == event(component)
                    && view(same) == view(component)
                {
                    if *first != at && (*first == 0 || at == 0) && component.style.is_some() {
                        return Err(clash(format!(
                            "{} is listed in {} and in {}: App::components links its stylesheet from every page, so list it there only",
                            component.name,
                            place(*first),
                            place(at)
                        )));
                    }
                    continue;
                }
            }
            if let Some(script) = component.script {
                let url = format!("scripts/{}.js", script.name);
                if sources.iter().any(|(u, _)| *u == url) {
                    return Err(clash(format!(
                        "two scripts named {}: {url} is already there when adding {}'s {}",
                        script.name, component.name, script.file
                    )));
                }
                sources.push((url, crate::script::served(script.name, script.source).into_bytes().into()));
                registered.insert(script.name.to_string());
                if !script.events.is_empty() {
                    imports_events.insert(script.name.to_string());
                }
                if names(script.source.as_bytes(), "corten/views") {
                    imports_views.insert(script.name.to_string());
                }
                if !script.imports.is_empty() {
                    module_imports.insert(script.name.to_string(), script.imports);
                }
            }
            if let Some(event) = component.event {
                if let Some(other) =
                    seen.iter().filter_map(|(c, _)| c.event).find(|e| e.class == event.class || e.name == event.name)
                {
                    return Err(clash(format!(
                        "two events are {} ({:?}): `corten/events` has one class and the page one event of a name, so rename one",
                        if other.class == event.class { event.class } else { event.name },
                        [other.class, event.class]
                    )));
                }
                if events.is_empty() {
                    events.push_str(EVENT_CLASS);
                }
                events.push_str(&format!("export const {} = event({:?});\n", event.class, event.name));
            }
            if let Some(style) = component.style {
                if at > 0 && style.global() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "{} styles every page (custom properties, themes, utilities): list it in App::components, not in {}",
                            component.name,
                            place(at)
                        ),
                    ));
                }
                if let Some((other, _)) = seen.iter().find(|(c, _)| c.style.is_some_and(|s| s.name == style.name)) {
                    return Err(clash(format!(
                        "{} and {} both style .{}__*: two components named {} in different modules need different names",
                        other.name, component.name, style.name, component.name
                    )));
                }
                let linked = match listed_in.iter().find(|(name, _)| *name == component.name) {
                    Some((_, at)) if !at.is_empty() => {
                        let mut at = at.clone();
                        at.sort_unstable();
                        at
                    }
                    _ => Vec::new(),
                };
                let sheet = match sheets.iter().position(|(s, _, _)| *s == linked) {
                    Some(i) => &mut sheets[i],
                    None => {
                        sheets.push((linked, String::new(), Vec::new()));
                        sheets.last_mut().expect("just pushed")
                    }
                };
                if !sheet.1.is_empty() {
                    sheet.1.push('\n');
                }
                with_breakpoints(&mut sheet.1, component.name, &style, &breakpoints)?;
                sheet.2.push(component.name);
            }
            seen.push((component, at));
        }
        // The formatter a handler's format argument needs, for the pages whose handlers take one.
        if !registered.is_empty() {
            let name = crate::script::FORMAT_MODULE;
            let url = format!("scripts/{name}.js");
            if sources.iter().any(|(u, _)| *u == url) {
                return Err(clash(format!("the static directory has a {url}, the name of Corten's script formats")));
            }
            sources.push((url, crate::script::served(name, crate::script::FORMAT_JS).into_bytes().into()));
            registered.insert(name.to_string());
            // The field module, for the pages whose handlers take a form's field.
            let name = crate::script::FIELD_MODULE;
            let url = format!("scripts/{name}.js");
            if sources.iter().any(|(u, _)| *u == url) {
                return Err(clash(format!("the static directory has a {url}, the name of Corten's field module")));
            }
            sources.push((url, crate::script::served(name, crate::script::FIELD_JS).into_bytes().into()));
            registered.insert(name.to_string());
            // The upload module, for the pages with a form whose handlers hear its progress.
            let name = crate::script::UPLOAD_MODULE;
            let url = format!("scripts/{name}.js");
            if sources.iter().any(|(u, _)| *u == url) {
                return Err(clash(format!("the static directory has a {url}, the name of Corten's upload module")));
            }
            sources.push((url, crate::script::served(name, crate::script::UPLOAD_JS).into_bytes().into()));
            registered.insert(name.to_string());
        }
        // `corten/keys` and `corten/read`, each for the apps with a script that imports it:
        // preloaded with that script (it is one of its imports), so no page without one fetches
        // it. Only a listed script brings it, since only those are read when the crate compiles: a
        // static script that imports it alone would fail in the browser, so it is an error now.
        for (specifier, module, source, what) in crate::script::IMPORTED {
            let own_url = format!("scripts/{module}.js");
            if sources.iter().any(|(u, _)| *u == own_url) {
                return Err(clash(format!("the static directory has a {own_url}, the name of Corten's {what} module")));
            }
            if module_imports.values().any(|imports| imports.contains(module)) {
                sources.push((own_url, Bytes::from_static(source.as_bytes())));
            } else if let Some((url, _)) = sources.iter().find(|(u, body)| {
                // The rule corten-macros applies to a listed script: any quoted or backticked name
                // outside a comment, so a JSDoc `@import`, which only types the script, is none.
                u.ends_with(".js") && names(&without_comments(body), specifier)
            }) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{url} imports {specifier}, which Corten serves only when a listed component or script! module imports it: move the code that imports it into one"),
                ));
            }
        }
        // A static script a listed one imports (`scripts/helper.js`) is not read when the crate
        // compiles, so whether it imports the views is found here. It is read as written,
        // comments included: in an app with views, a commented-out import costs one needless
        // preload; in one without, it is refused below, as an import of `corten/keys` is.
        for (url, body) in &sources {
            let Some(name) = url.strip_prefix("scripts/").and_then(|n| n.strip_suffix(".js")) else { continue };
            if !registered.contains(name) && names(body, "corten/views") {
                imports_views.insert(name.to_string());
            }
        }
        if !events.is_empty() {
            if sources.iter().any(|(u, _)| u == EVENTS) {
                return Err(clash(format!("the static directory has an {EVENTS}, the name of the typed events' module")));
            }
            sources.push((EVENTS.to_string(), events.into_bytes().into()));
        }
        let all: Vec<Component> = seen.iter().map(|(c, _)| **c).collect();
        if let Some(views) = crate::script::views_module(&all).map_err(clash)? {
            if sources.iter().any(|(u, _)| u == VIEWS) {
                return Err(clash(format!("the static directory has a {VIEWS}, the name of the views' module")));
            }
            sources.push((VIEWS.to_string(), views.into_bytes().into()));
        } else if let Some(name) = imports_views.iter().min() {
            // `tsc` sees `rows()` and `view()` declared for every app (they ship with the crate),
            // but only an app with a view serves `corten/views` and links its scripts to it, so
            // the import would fail in the browser.
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("scripts/{name}.js imports corten/views, which Corten serves only to an app that lists a #[component(view)]: list the view's component, or import nothing from corten/views"),
            ));
        }
        let styles: Vec<(&str, crate::Style)> = seen.iter().filter_map(|(c, _)| Some((c.name, c.style?))).collect();
        undeclared_properties(&sheets, &sources, &styles, sections)?;
        let css = sheets.iter().position(|(s, _, _)| s.is_empty()).map(|i| sheets.remove(i).1).unwrap_or_default();
        // Every page that draws a component's rule has the hidden rule: in `components.css`, or,
        // when only areas have stylesheets, in each of theirs.
        let hidden_in_sections = if css.is_empty() { HIDDEN_RULE } else { "" };
        if !css.is_empty() {
            if sources.iter().any(|(u, _)| u == STYLESHEET) {
                return Err(clash(format!("the static directory has a {STYLESHEET}, the name of the components' stylesheet")));
            }
            sources.push((STYLESHEET.to_string(), format!("{HIDDEN_RULE}{css}").into_bytes().into()));
        }
        // In the order the sections are listed, each section's own file before the files it shares.
        sheets.sort_by_key(|(at, _, _)| (at[0], at.len()));
        let mut section_files = Vec::new();
        for (at, css, components) in sheets {
            let prefixes: Vec<String> = at.iter().map(|i| sections[i - 1].0.to_string()).collect();
            let file = section_file(&prefixes);
            if sources.iter().any(|(u, _)| *u == file) {
                return Err(clash(format!("the static directory has a {file}, the name of a section's stylesheet")));
            }
            sources.push((file.clone(), format!("{hidden_in_sections}{css}").into_bytes().into()));
            section_files.push(Section { prefixes, href: file, components });
        }
        // Every script imports Corten's modules by URL, so a page needs no import map, an inline
        // script a strict `script-src 'self'` refuses: the runtime at its own versioned URL, the
        // others relative to the script, as their URLs carry the version these files make. That is
        // every module served, the static directory's own (`app.js`) as well as `scripts/`.
        // Each module that imports `corten` is served again under HANDLERS_DIR, linked to the
        // handlers runtime. Its other links are relative, so they stay in that directory, where
        // every other file is the same file (`serve`).
        if let Some((url, _)) = sources.iter().find(|(url, _)| url.starts_with(HANDLERS_DIR)) {
            return Err(clash(format!(
                "the static directory has {url}, under {HANDLERS_DIR}, where Corten serves the scripts linked to the handlers runtime"
            )));
        }
        let beyond = beyond_handlers(&sources);
        let mut handlers = Vec::new();
        for (url, body) in sources.iter_mut() {
            if !is_module(url) {
                continue;
            }
            let depth = url.matches('/').count();
            let Ok(text) = std::str::from_utf8(body) else { continue };
            // A module at the top (`app.js`) names its neighbours `./`: a bare `events.js` is a
            // specifier the browser refuses with no import map.
            let up = if depth == 0 { "./".to_string() } else { "../".repeat(depth) };
            let link = |runtime: &str| {
                crate::script::link(text, |name| match name {
                    "corten" => Some(runtime.to_string()),
                    "corten/views" => Some(format!("{up}{VIEWS}")),
                    "corten/events" => Some(format!("{up}{EVENTS}")),
                    _ => crate::script::IMPORTED
                        .iter()
                        .find(|(specifier, ..)| *specifier == name)
                        .map(|(_, module, ..)| format!("{up}scripts/{module}.js")),
                })
            };
            let linked = link(crate::runtime_url());
            // A name still in a string after linking is one the scanner did not take for an import:
            // a computed specifier, or an import it misread. The browser would refuse it, so say
            // so now; a string that only happens to read `corten` can be ignored.
            let left = without_comments(linked.as_bytes());
            let specifiers = ["corten", "corten/views", "corten/events"].into_iter();
            if let Some(name) = specifiers.chain(crate::script::IMPORTED.iter().map(|(s, ..)| *s)).find(|s| names(&left, s)) {
                tracing::warn!(
                    "corten: {url} still names {name:?} in a string after its imports were linked; an import that is not a string after from, import or import( is not linked and fails in the browser"
                );
            }
            let for_handlers = link(crate::handlers_path());
            if for_handlers != linked {
                handlers.push((format!("{HANDLERS_DIR}{url}"), Bytes::from(for_handlers.into_bytes())));
            }
            if linked != text {
                *body = linked.into_bytes().into();
            }
        }
        sources.extend(handlers);
        sources.sort_by(|a, b| a.0.cmp(&b.0));
        let mut files = HashMap::new();
        let mut digest = fnv::OFFSET;
        let scripts: std::collections::HashSet<String> = sources
            .iter()
            .filter_map(|(url, _)| url.strip_prefix("scripts/")?.strip_suffix(".js"))
            .filter(|name| !name.contains('/'))
            .map(str::to_string)
            .collect();
        // An import of a script the app does not serve would 404 in the browser: an error now.
        let mut importers: Vec<_> = module_imports.iter().collect();
        importers.sort_unstable_by_key(|(name, _)| name.as_str());
        for (name, imports) in importers {
            if let Some(missing) = imports.iter().find(|i| !scripts.contains(**i)) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "scripts/{name}.js imports ./{missing}.js, and no listed component or script! module is {missing}: list it where {name} is listed (App::components or the area's)"
                    ),
                ));
            }
        }
        for (url, body) in sources {
            let hash = fnv::hash(&body);
            digest = fnv::extend(digest, url.as_bytes());
            digest = fnv::extend(digest, &hash.to_le_bytes());
            let content_type = content_type(&url);
            #[cfg(feature = "compress-rust")]
            let body = crate::compress::Precompressed::new(body, content_type);
            #[cfg(feature = "compress-rust")]
            let (identity_tag, weak_identity_tag) = file_identity_tags(hash, body.worth_coding());
            #[cfg(not(feature = "compress-rust"))]
            let identity_tag = etag(hash, None);
            files.insert(
                url.clone(),
                File {
                    body,
                    content_type,
                    hash,
                    identity_tag,
                    #[cfg(feature = "compress-rust")]
                    weak_identity_tag,
                    #[cfg(feature = "compress-rust")]
                    stored_tags: Default::default(),
                    whole: beyond.contains_key(&url),
                },
            );
        }
        let version = format!("{:012x}", digest >> 16);
        let prefix = format!("{mount}/{version}/");
        let stylesheet = files.contains_key(STYLESHEET).then(|| format!("{prefix}{STYLESHEET}"));
        let sections = section_files.into_iter().map(|s| Section { href: format!("{prefix}{}", s.href), ..s }).collect();
        let scripts_dir = format!("{prefix}scripts/");
        let handlers_scripts_dir = format!("{prefix}{HANDLERS_DIR}scripts/");
        let mut module_tags: Vec<ModuleTag> = scripts
            .iter()
            .map(|name: &String| {
                let mut tag = if registered.contains(name) {
                    format!(r#"<script type="module" src="{scripts_dir}{name}.js"></script>"#)
                } else {
                    format!(r#"<link rel="modulepreload" href="{scripts_dir}{name}.js">"#)
                };
                let mut handlers_tag = tag.replacen(&scripts_dir, &handlers_scripts_dir, 1);
                // The modules it imports, and theirs, fetched with it rather than once it arrives.
                let mut imports: Vec<Box<str>> = Vec::new();
                let mut events = imports_events.contains(name);
                let mut views = imports_views.contains(name);
                let mut found: Vec<&str> = vec![name];
                let mut at = 0;
                while at < found.len() {
                    for &next in module_imports.get(found[at]).copied().unwrap_or_default() {
                        if !found.contains(&next) {
                            found.push(next);
                            let link = format!(r#"<link rel="modulepreload" href="{scripts_dir}{next}.js">"#);
                            tag.push_str(&link);
                            handlers_tag
                                .push_str(&format!(r#"<link rel="modulepreload" href="{handlers_scripts_dir}{next}.js">"#));
                            imports.push(link.into());
                            events |= imports_events.contains(next);
                            views |= imports_views.contains(next);
                        }
                    }
                    at += 1;
                }
                ModuleTag {
                    name: name.as_str().into(),
                    tag: tag.into(),
                    handlers_tag: handlers_tag.into(),
                    imports: imports.into(),
                    imports_events: events,
                    imports_views: views,
                    beyond_handlers: beyond.get(&format!("scripts/{name}.js")).cloned(),
                }
            })
            .collect();
        module_tags.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        // Each with the same tag for a page that loads the handlers runtime.
        let preload = |file: &str| -> Option<[Box<str>; 2]> {
            files.contains_key(file).then(|| {
                [
                    format!(r#"<link rel="modulepreload" href="{prefix}{file}">"#).into(),
                    format!(r#"<link rel="modulepreload" href="{prefix}{HANDLERS_DIR}{file}">"#).into(),
                ]
            })
        };
        let views_tag = preload(VIEWS);
        let events_tag = preload(EVENTS);
        Ok(Assets {
            module_tags: module_tags.into(),
            views_tag,
            events_tag,
            scripts_dir,
            handlers_scripts_dir,
            mount: mount.into(),
            version,
            prefix,
            files,
            scripts,
            registered,
            stylesheet,
            sections,
            owner: None,
        })
    }

    /// Each section stylesheet, in the order the sections are listed.
    pub(crate) fn section_stylesheets(&self) -> &[Section] {
        &self.sections
    }

    /// Whether the app has a stylesheet of any kind: its components', an area's, or a `.css` file
    /// among its static files.
    #[cfg(debug_assertions)]
    pub(crate) fn styled(&self) -> bool {
        self.stylesheet.is_some() || !self.sections.is_empty() || self.files.keys().any(|path| path.ends_with(".css"))
    }

    /// The URL of the components' joined stylesheet, when a listed component has one.
    pub fn stylesheet(&self) -> Option<&str> {
        self.stylesheet.as_deref()
    }

    /// The URL of `file`. One of another app's directory is a bug, found in debug builds.
    pub fn asset(&self, file: Asset) -> AssetUrl<'_> {
        debug_assert!(
            self.owner == Some(file.owner()),
            "corten: {} is a file of {}, and this app's static directory is {} (App::assets)",
            file.path,
            file.owner(),
            self.owner.unwrap_or("none")
        );
        let path = if file.module { UrlPath::Named(file.path) } else { UrlPath::Plain(file.path) };
        AssetUrl { prefix: &self.prefix, path }
    }

    /// Whether the file at `path` is a script module that needs the whole runtime: looked up only
    /// for a module's path, as a page that says `<Corten handlers />` ends ([`AssetUrl`]), and only
    /// a module is marked so ([`File::whole`]).
    pub(crate) fn needs_whole(&self, path: &str) -> bool {
        self.files.get(path).is_some_and(|file| file.whole)
    }

    /// The URL of the file at `path` (`cards/item_1.svg`), a name from data, when there is one.
    pub fn find<'a>(&'a self, path: &'a str) -> Option<AssetUrl<'a>> {
        let file = self.files.get(path)?;
        Some(AssetUrl { prefix: &self.prefix, path: if file.whole { UrlPath::Whole(path) } else { UrlPath::Plain(path) } })
    }

    /// The URL for `path` (relative to the directory, like `style.css`), which must be there.
    #[cfg(test)]
    pub(crate) fn url(&self, path: &str) -> String {
        assert!(self.files.contains_key(path), "no static file {path:?}");
        format!("{}{path}", self.prefix)
    }

    /// True when the directory has `path` (relative, like `style.css`).
    pub fn contains(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    /// `{mount}/{version}/`.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// `{mount}/`, the prefix every version shares.
    pub fn mount_prefix(&self) -> String {
        format!("{}/", self.mount)
    }

    /// True when there is a script module `name` (a component's or a `script!` module, or a
    /// file in `scripts/`).
    pub fn has_script(&self, name: &str) -> bool {
        self.scripts.contains(name)
    }

    /// True when the script module `name` hands its exports to the runtime as it runs (a component's or
    /// a `script!` module): a page loads it with `<script type="module">`, not an `import()`.
    pub fn registers(&self, name: &str) -> bool {
        self.registered.contains(name)
    }

    /// The tag that loads the script module `name` with a page, when there is one. Debug builds
    /// only: the check that a page's handlers call a module the app serves.
    #[cfg(debug_assertions)]
    pub(crate) fn module_tag(&self, name: &str) -> Option<&str> {
        self.module(name).map(|(tag, ..)| tag)
    }

    /// The tag that loads the script module `name`, and whether it (or a module it imports)
    /// imports the typed events and the views.
    #[cfg(any(debug_assertions, test))]
    pub(crate) fn module(&self, name: &str) -> Option<(&str, bool, bool)> {
        self.module_for(name, crate::script::Runtime::Whole)
    }

    /// [`Assets::module`] for a page that loads `runtime`: the handlers runtime's page loads the
    /// module linked to it, from [`HANDLERS_DIR`].
    pub(crate) fn module_for(&self, name: &str, runtime: crate::script::Runtime) -> Option<(&str, bool, bool)> {
        let at = self.module_tags.binary_search_by(|m| (*m.name).cmp(name)).ok()?;
        let module = &self.module_tags[at];
        let tag = match runtime {
            crate::script::Runtime::Whole => &module.tag,
            crate::script::Runtime::Handlers => &module.handlers_tag,
        };
        Some((tag, module.imports_events, module.imports_views))
    }

    /// Why the script module `name` needs the whole runtime (`ModuleTag::beyond_handlers`): a page
    /// that says `<Corten handlers />` and loads it gets the whole runtime.
    pub(crate) fn beyond_handlers(&self, name: &str) -> Option<&str> {
        let at = self.module_tags.binary_search_by(|m| (*m.name).cmp(name)).ok()?;
        self.module_tags[at].beyond_handlers.as_deref()
    }

    /// What a page the runtime swaps in carries for the script module `name`: the preload tag of
    /// each module it imports, and whether it imports the typed events and the views.
    pub(crate) fn swap_imports(&self, name: &str) -> Option<(&[Box<str>], bool, bool)> {
        let at = self.module_tags.binary_search_by(|m| (*m.name).cmp(name)).ok()?;
        let module = &self.module_tags[at];
        Some((&module.imports, module.imports_events, module.imports_views))
    }

    /// The typed events' module preload tag for a page that loads `runtime`, when a listed script
    /// imports any `#[event]`.
    pub(crate) fn events_tag(&self, runtime: crate::script::Runtime) -> Option<&str> {
        self.events_tag.as_ref().map(|tags| &*tags[usize::from(runtime == crate::script::Runtime::Handlers)])
    }

    /// The views' module preload tag for a page that loads `runtime`, when the app lists any
    /// `#[component(view)]`.
    pub(crate) fn views_tag(&self, runtime: crate::script::Runtime) -> Option<&str> {
        self.views_tag.as_ref().map(|tags| &*tags[usize::from(runtime == crate::script::Runtime::Handlers)])
    }

    /// Where script modules are served from: `{prefix}scripts/`.
    pub fn scripts_dir(&self) -> &str {
        &self.scripts_dir
    }

    /// Where the script modules linked to the handlers runtime are served from:
    /// `{prefix}corten-handlers/scripts/` ([`HANDLERS_DIR`]).
    pub fn handlers_scripts_dir(&self) -> &str {
        &self.handlers_scripts_dir
    }

    /// The URL of the typed events' module, when a listed script imports any `#[event]`.
    pub fn events(&self) -> Option<String> {
        self.files.contains_key(EVENTS).then(|| format!("{}{EVENTS}", self.prefix))
    }

    /// The URL of `corten/keys`, when a script of the app imports it.
    pub fn keys(&self) -> Option<String> {
        self.own(crate::script::KEYS_MODULE)
    }

    /// The URL Corten's module `module` (`corten-keys`) is served at, when a script of the app
    /// imports it.
    fn own(&self, module: &str) -> Option<String> {
        let file = format!("scripts/{module}.js");
        self.files.contains_key(&file).then(|| format!("{}{file}", self.prefix))
    }

    /// The URL of the views' module, when the app lists any `#[component(view)]`.
    pub fn views(&self) -> Option<String> {
        self.files.contains_key(VIEWS).then(|| format!("{}{VIEWS}", self.prefix))
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Every file's URL, for a service worker precache list, but the scripts linked to the handlers
    /// runtime ([`HANDLERS_DIR`]): the same scripts again, which only a page that says
    /// `<Corten handlers />` loads, so an app without one would fetch them all at install for nothing.
    pub fn urls(&self) -> impl Iterator<Item = String> + '_ {
        self.files.keys().filter(|path| !path.starts_with(HANDLERS_DIR)).map(|path| format!("{}{path}", self.prefix))
    }

    /// The route serving files without App's final compression pass.
    #[cfg(test)]
    pub(crate) fn routes(self: &Arc<Self>) -> Table {
        self.file_routes(Delivery::Direct)
    }

    /// The route App serves with its own, before its final compression pass.
    pub(crate) fn app_routes(self: &Arc<Self>, middleware: bool) -> Table {
        self.file_routes(if middleware { Delivery::App } else { Delivery::AppUnchanged })
    }

    fn file_routes(self: &Arc<Self>, delivery: Delivery) -> Table {
        let assets = self.clone();
        Table::new().route(
            &format!("{}/{{version}}/{{*path}}", self.mount),
            get(move |req: crate::http::Request| {
                let assets = assets.clone();
                async move {
                    let (parts, _) = req.into_parts();
                    // A path that is not one is no file's answer, as a missing file's is not:
                    // the error page in its place may be about who is asking.
                    let decoded;
                    let pair = parts.extensions.get::<MatchedPath>().and_then(MatchedPath::unescaped_pair);
                    let (version, path) = if let Some(pair) = pair {
                        pair
                    } else {
                        decoded = match crate::route::read_path::<(String, String)>(&parts) {
                            Ok(read) => read,
                            Err(rejection) => return crate::cache::unshared(rejection.into_response()),
                        };
                        (decoded.0.as_str(), decoded.1.as_str())
                    };
                    let (cache, url) = if version == assets.version {
                        (IMMUTABLE, Url::Current)
                    } else {
                        (HeaderValue::from_static("no-cache"), Url::Old)
                    };
                    assets.serve(path, (&parts.method, &parts.headers, Some(&parts.extensions)), cache, url, delivery)
                }
            }),
        )
    }

    /// The file at `path`, asked for at a URL of the kind `url`. None there: a `404` no file
    /// answered, marked as the router's own is (`crate::cache::Unshared`), since the app's error
    /// page drawn in its place may be about who is asking.
    fn serve(
        &self,
        path: &str,
        (method, headers, _extensions): (&Method, &HeaderMap, Option<&http::Extensions>),
        cache: HeaderValue,
        url: Url,
        delivery: Delivery,
    ) -> Response {
        // Under HANDLERS_DIR, a file with no copy of its own (a module that imports nothing from
        // `corten`, or any other file) is the same file, so a copy's relative URLs work from there:
        // `new URL("./x.wasm", import.meta.url)`, a JSON or CSS import, a relative fetch.
        let Some(file) = self.files.get(path).or_else(|| self.files.get(path.strip_prefix(HANDLERS_DIR)?)) else {
            return crate::cache::unshared(StatusCode::NOT_FOUND.into_response());
        };
        #[cfg(feature = "compress-rust")]
        let (body, coding) = file.body.pick(headers);
        #[cfg(not(feature = "compress-rust"))]
        let body = file.body.clone();
        let etag = if url == Url::Fixed {
            // Its URL is revalidated: keep the same weak content tag while background
            // compression changes the encoded bytes. Versioned files keep per-coding tags.
            weak_etag(file.hash)
        } else {
            #[cfg(feature = "compress-rust")]
            {
                match coding {
                    Some(coding) => file.stored_tag(&body, coding),
                    None => file.identity_tag.clone(),
                }
            }
            #[cfg(not(feature = "compress-rust"))]
            {
                file.identity_tag.clone()
            }
        };
        #[cfg(feature = "compress-rust")]
        let ranged = url != Url::Fixed && coding.is_none() && method == Method::GET;
        #[cfg(not(feature = "compress-rust"))]
        let ranged = url != Url::Fixed && method == Method::GET;
        let strong = match_file(headers, &etag);
        // Compared weakly, as RFC 9110 has `If-None-Match` compared: a proxy that marks the tag
        // weak (`W/`), a list of tags or `*` still gets the 304.
        let opaque = etag.as_bytes().strip_prefix(b"W/").unwrap_or(etag.as_bytes());
        let named = headers.get_all(header::IF_NONE_MATCH).iter().find(|line| crate::cache::names(line.as_bytes(), opaque));
        // A whole identity file can still be encoded after middleware returns. Neither the
        // request headers here nor the response headers here decide that last encoding.
        #[cfg(feature = "compress-rust")]
        let may_encode = url != Url::Fixed
            && coding.is_none()
            && (body.len() as u64) >= crate::compress::MIN_SIZE
            && (strong == Some(FileMatch::Strong)
                || (named.is_some()
                    && match strong {
                        Some(FileMatch::Any) => true,
                        None => {
                            matches!(delivery, Delivery::App)
                                && _extensions.is_none_or(|ext| ext.get::<IdentityOffer>().is_none())
                        }
                        _ => false,
                    }));
        #[cfg(not(feature = "compress-rust"))]
        let may_encode = false;
        // An App refusal is sent after error rendering, even if middleware discarded extensions.
        let late = !matches!(delivery, Delivery::Direct) && (strong == Some(FileMatch::Miss) || may_encode);
        if !late && strong == Some(FileMatch::Miss) {
            return precondition_failed(etag);
        }
        if !late && named.is_some() {
            // With no App or scoped middleware the offer and whole file would reach compression
            // unchanged. This version's cache line never says `no-transform`.
            #[cfg(feature = "compress-rust")]
            let etag = if matches!(delivery, Delivery::AppUnchanged)
                && strong.is_none()
                && url != Url::Fixed
                && coding.is_none()
                && headers.contains_key(header::ACCEPT_ENCODING)
            {
                file.weak_identity_tag.as_ref().filter(|_| crate::compress::negotiate(headers).any()).cloned().unwrap_or(etag)
            } else {
                etag
            };
            let mut res = StatusCode::NOT_MODIFIED.into_response();
            let headers = res.headers_mut();
            crate::response::room_for_app_headers(headers);
            headers.insert(header::ETAG, etag);
            headers.insert(header::CACHE_CONTROL, cache);
            #[cfg(feature = "compress-rust")]
            crate::compress::encoded_headers(headers, file.content_type, None);
            return res;
        }
        // A range of the file as it is stored, to a GET sent it unencoded (a video seeking): an
        // encoded body's offsets are not the file's, so it is sent whole, and RFC 9110 has every
        // other method ignore `Range`. A versioned URL, this version's or an old one's, is
        // answered in part under the strong tag of the bytes it sends: Safari plays a video only
        // from ranges, and every deploy renames every file, so refusing an old URL would stop a
        // cached page's clip for every Safari visitor until it reloads. The trade: while a fleet
        // runs two versions, or across a deploy between two ranges, a file whose bytes changed can
        // be answered from either version at either URL, so a client with the old tag gets the
        // whole file with `If-Range` and a `412` with `If-Match`; without a strong validator it
        // may join ranges (sending other versions' URLs whole prevented that, and Safari would not
        // play them). A file whose bytes did not change has the same tag and bytes in both.
        // The favicon's URL outlives every deploy under a weak tag, so it is sent whole.
        // `If-Range` holds for the strong tag
        // compared byte for byte, so a weak tag or a date never matches (RFC 9110's strong
        // comparison; the files have no date). No `Accept-Ranges`: a browser asks for a range
        // unprompted (#1133).
        if late {
            let (answer, validator) = match named {
                Some(line) if line.as_bytes().trim_ascii() == b"*" && matches!(strong, None | Some(FileMatch::Any)) => {
                    (ConditionalAnswer::Existing(body.clone()), &etag)
                }
                Some(_) => {
                    #[cfg(feature = "compress-rust")]
                    let cached = may_encode && strong.is_none();
                    #[cfg(feature = "compress-rust")]
                    if let Some(tag) = file.weak_identity_tag.as_ref().filter(|_| cached) {
                        (ConditionalAnswer::RevalidateWithWeakTag, tag)
                    } else {
                        (ConditionalAnswer::Revalidate, &etag)
                    }
                    #[cfg(not(feature = "compress-rust"))]
                    (ConditionalAnswer::Revalidate, &etag)
                }
                None => match may_encode.then(|| range_header(headers, &etag, ranged)).flatten() {
                    Some(value) => (ConditionalAnswer::Range(value.clone()), &etag),
                    None => (ConditionalAnswer::Whole, &etag),
                },
            };
            let condition = PendingMatch { strong, answer, etag: validator.clone() };
            let body = crate::http::Body::conditional_asset(body, Box::new(condition));
            let mut res = crate::response::typed(body, file.content_type);
            let headers = res.headers_mut();
            headers.insert(header::CACHE_CONTROL, cache);
            headers.insert(header::ETAG, etag);
            #[cfg(feature = "compress-rust")]
            crate::compress::encoded_headers(headers, file.content_type, coding);
            return res;
        }
        let range = range_header(headers, &etag, ranged).and_then(|value| byte_range(value.as_bytes(), body.len()));
        let head = [
            (header::CONTENT_TYPE, HeaderValue::from_static(file.content_type)),
            (header::CACHE_CONTROL, cache),
            (header::ETAG, etag),
        ];
        #[allow(unused_mut)]
        let mut res = match range {
            None => (head, body).into_response(),
            Some(Ok(range)) => {
                let at = content_range(&range, body.len());
                let mut res = (StatusCode::PARTIAL_CONTENT, head, body.slice(range)).into_response();
                res.headers_mut().insert(header::CONTENT_RANGE, at);
                res
            }
            Some(Err(())) => return unsatisfiable(body.len()),
        };
        #[cfg(feature = "compress-rust")]
        crate::compress::encoded_headers(res.headers_mut(), file.content_type, coding);
        res
    }
}

#[cold]
fn precondition_failed(etag: HeaderValue) -> Response {
    let mut res = crate::cache::unshared((StatusCode::PRECONDITION_FAILED, [(header::ETAG, etag)]).into_response());
    crate::cache::Cache::no_store().apply(&mut res);
    res.extensions_mut().insert(crate::page::AsIs);
    res
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileMatch {
    Any,
    Strong,
    Miss,
}

fn match_file(headers: &HeaderMap, etag: &HeaderValue) -> Option<FileMatch> {
    let lines = headers.get_all(header::IF_MATCH);
    let mut rest = lines.iter().map(HeaderValue::as_bytes);
    let first = rest.next()?;
    let second = rest.next();
    let etag = etag.as_bytes();
    if second.is_none() && first == etag && !etag.starts_with(b"W/") {
        return Some(FileMatch::Strong);
    }
    Some(match_list(first, second.into_iter().chain(rest), etag))
}

#[cold]
fn match_list<'a>(first: &'a [u8], mut rest: impl Iterator<Item = &'a [u8]>, etag: &[u8]) -> FileMatch {
    if first.trim_ascii() == b"*" {
        // The wildcard names any existing file, but is not a member of a tag list.
        return if rest.next().is_none() { FileMatch::Any } else { FileMatch::Miss };
    }
    let matched = std::iter::once(first)
        .chain(rest)
        .try_fold(false, |found, line| crate::cache::names_strong(line, etag).map(|matched| found || matched))
        .unwrap_or(false);
    if matched {
        FileMatch::Strong
    } else {
        FileMatch::Miss
    }
}

#[cfg(feature = "compress-rust")]
#[derive(Clone, Copy)]
struct IdentityOffer;

/// Remember the App's original identity offer for an asset conditional. If middleware adds
/// a condition later or rebuilds the request without its extensions, resolve it at the end.
#[cfg(feature = "compress-rust")]
pub(crate) fn mark_identity_offer(req: &mut crate::http::Request) {
    if req.headers().contains_key(header::IF_NONE_MATCH) {
        req.extensions_mut().insert(IdentityOffer);
    }
}

/// An App asset still awaiting its final representation. Its tag also identifies the same file
/// when middleware wraps the body without changing the representation.
pub(crate) struct PendingMatch {
    strong: Option<FileMatch>,
    answer: ConditionalAnswer,
    etag: HeaderValue,
}

enum ConditionalAnswer {
    Whole,
    Range(HeaderValue),
    Revalidate,
    #[cfg(feature = "compress-rust")]
    // PendingMatch holds the file-owned weak identity tag, not its strong suffix.
    RevalidateWithWeakTag,
    // The wildcard asks about existence, not a validator. Retain the exact file bytes so
    // middleware can strip its tag without breaking the check or lending it to a new body.
    Existing(Bytes),
}

/// Resolve the conditions on the whole response first (RFC 9110 §14.2), then apply a range
/// only to a whole, unencoded response that would be sent. Middleware that supplies another
/// representation must change or remove the file's tag, just as it must on an ordinary GET.
pub(crate) fn finish_match(condition: &PendingMatch, res: &mut Response, encoded: bool) -> bool {
    if res.status() != StatusCode::OK {
        return false;
    }
    let strong = condition.strong == Some(FileMatch::Strong);
    #[cfg(feature = "compress-rust")]
    let cached_weak = matches!(condition.answer, ConditionalAnswer::RevalidateWithWeakTag);
    #[cfg(not(feature = "compress-rust"))]
    let cached_weak = false;
    #[cfg(feature = "compress-rust")]
    if encoded && cached_weak && condition.strong.is_none() && res.headers().len() <= crate::response::APP_HEADERS {
        if let Some(settled) = finish_cached_match(res, &condition.etag) {
            return settled;
        }
    }
    let tag = res.headers().get(header::ETAG);
    let file_tag = condition.etag.as_bytes();
    let file_tag = if cached_weak { &file_tag[2..] } else { file_tag };
    let unchanged = tag.is_some_and(|tag| tag.as_bytes() == file_tag);
    if !unchanged {
        // A weak copy of the same tag identifies the selected file. It satisfies
        // If-None-Match, but must fail an exact If-Match.
        let same_weak =
            file_tag.starts_with(b"\"") && tag.is_some_and(|tag| tag.as_bytes().strip_prefix(b"W/") == Some(file_tag));
        if !same_weak
            && !matches!(&condition.answer, ConditionalAnswer::Existing(file) if res.body().held().is_some_and(|held| {
                (held.len() == file.len() && held.as_ptr() == file.as_ptr()) || held == file
            }))
        {
            return false;
        }
    }
    let refused = condition.strong == Some(FileMatch::Miss) || (strong && (encoded || !unchanged));
    if !refused {
        match &condition.answer {
            ConditionalAnswer::Whole => return false,
            ConditionalAnswer::Range(value) => return unchanged && !encoded && finish_range(res, value.as_bytes()),
            _ => {}
        }
    }
    #[cfg(feature = "compress-rust")]
    if encoded {
        // Only our strong identity tag is a quoted 16-digit hash without a coding suffix.
        if unchanged && file_tag.len() == IDENTITY_TAG_LEN {
            let tag = if cached_weak {
                condition.etag.clone()
            } else {
                // Middleware can make a file compressible by changing its response type.
                weak_identity_etag(&condition.etag)
            };
            res.headers_mut().insert(header::ETAG, tag);
        } else {
            crate::compress::weaken_etag(res.headers_mut());
        }
    }
    *res.status_mut() = if refused { StatusCode::PRECONDITION_FAILED } else { StatusCode::NOT_MODIFIED };
    *res.body_mut() = crate::http::Body::empty();
    let headers = res.headers_mut();
    headers.remove(header::CONTENT_TYPE);
    // Ordinary files have none of these. Check a small map once before doing up to
    // five separate lookups. Keep the removal order for fields added by middleware.
    if headers.keys_len() > crate::response::APP_HEADERS
        || headers.keys().any(|name| {
            matches!(
                *name,
                header::CONTENT_LENGTH
                    | header::CONTENT_ENCODING
                    | header::CONTENT_RANGE
                    | header::ACCEPT_RANGES
                    | header::TRANSFER_ENCODING
            )
        })
    {
        headers.remove(header::CONTENT_LENGTH);
        if !encoded {
            headers.remove(header::CONTENT_ENCODING);
            headers.remove(header::CONTENT_RANGE);
        }
        headers.remove(header::ACCEPT_RANGES);
        if refused {
            headers.remove(header::TRANSFER_ENCODING);
        }
    }
    if refused {
        crate::cache::settle_precondition_failed(res);
        res.extensions_mut().insert(crate::page::AsIs);
    }
    true
}

/// For the small map of an ordinary encoded 304, find the ETag and the fields to discard in
/// one pass. Leave multiple values to the usual first-value lookup and replacement.
#[cfg(feature = "compress-rust")]
fn finish_cached_match(res: &mut Response, weak: &HeaderValue) -> Option<bool> {
    let headers = res.headers_mut();
    let mut tag = None;
    let mut length = false;
    let mut ranges = false;
    for (name, value) in headers.iter_mut() {
        if name == header::ETAG {
            if tag.replace(value).is_some() {
                return None;
            }
        } else if name == header::CONTENT_LENGTH {
            length = true;
        } else if name == header::ACCEPT_RANGES {
            ranges = true;
        }
    }
    let Some(tag) = tag else { return Some(false) };
    if tag.as_bytes() == &weak.as_bytes()[2..] {
        *tag = weak.clone();
    } else if tag.as_bytes() != weak.as_bytes() {
        return Some(false);
    }
    headers.remove(header::CONTENT_TYPE);
    if length {
        headers.remove(header::CONTENT_LENGTH);
    }
    if ranges {
        headers.remove(header::ACCEPT_RANGES);
    }
    *res.status_mut() = StatusCode::NOT_MODIFIED;
    *res.body_mut() = crate::http::Body::empty();
    Some(true)
}

fn finish_range(res: &mut Response, value: &[u8]) -> bool {
    // Range describes representation bytes, not bytes already transfer-coded by middleware.
    // Leave a transformed or wrapped body whole rather than unpacking it to cut bytes.
    let headers = res.headers();
    // Look for all four names together on an ordinary response. Middleware can
    // supply a length or a bare chunked coding; remove those only on the paths below.
    let mut length = false;
    let mut transfer = false;
    if headers.keys_len() <= crate::response::APP_HEADERS {
        for name in headers.keys() {
            match *name {
                header::CONTENT_ENCODING | header::CONTENT_RANGE => return false,
                header::CONTENT_LENGTH => length = true,
                header::TRANSFER_ENCODING => transfer = true,
                _ => {}
            }
        }
    } else {
        if headers.contains_key(header::CONTENT_ENCODING) || headers.contains_key(header::CONTENT_RANGE) {
            return false;
        }
        length = true;
        transfer = true;
    }
    if transfer && crate::http::transfer_coded(headers) {
        return false;
    }
    let Some(bytes) = res.body().held() else { return false };
    let len = bytes.len();
    let Some(range) = byte_range(value, len) else { return false };
    match range {
        Ok(range) => {
            let at = content_range(&range, len);
            let bytes = bytes.slice(range);
            *res.status_mut() = StatusCode::PARTIAL_CONTENT;
            let body = res.body_mut();
            if let Some(held) = body.held_mut() {
                *held = bytes;
            } else {
                *body = crate::http::Body::from(bytes);
            }
            let headers = res.headers_mut();
            if length {
                headers.remove(header::CONTENT_LENGTH);
            }
            headers.insert(header::CONTENT_RANGE, at);
        }
        Err(()) => {
            *res.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            *res.body_mut() = crate::http::Body::empty();
            let headers = res.headers_mut();
            headers.remove(header::CONTENT_TYPE);
            if length {
                headers.remove(header::CONTENT_LENGTH);
            }
            headers.remove(header::ETAG);
            if transfer {
                headers.remove(header::TRANSFER_ENCODING);
            }
            headers.insert(header::CONTENT_RANGE, unsatisfied_range(len));
            crate::cache::settle_refused(res);
            res.extensions_mut().insert(crate::page::AsIs);
        }
    }
    true
}

fn weak_etag(hash: u64) -> HeaderValue {
    HeaderValue::try_from(format!("W/\"{hash:016x}\"")).expect("hex tag")
}

#[cfg(feature = "compress-rust")]
const IDENTITY_TAG_LEN: usize = b"\"0000000000000000\"".len();

#[cfg(feature = "compress-rust")]
fn file_identity_tags(hash: u64, worth_coding: bool) -> (HeaderValue, Option<HeaderValue>) {
    if !worth_coding {
        return (etag(hash, None), None);
    }
    // Both validators reference one compact file-owned buffer. The common strong tag
    // is still prepared once, so ordinary responses just clone a HeaderValue.
    let mut tag = String::with_capacity(24);
    tag.push_str("W/\"");
    tag.push_str(crate::ascii::hex(hash, &mut [0; 16]));
    tag.push('"');
    let tag = Bytes::from(tag);
    let strong = HeaderValue::from_maybe_shared(tag.slice(2..)).expect("hex tag");
    let weak = HeaderValue::from_maybe_shared(tag).expect("hex tag");
    (strong, Some(weak))
}

#[cfg(feature = "compress-rust")]
fn weak_identity_etag(etag: &HeaderValue) -> HeaderValue {
    let mut weak = *b"W/\"0000000000000000\"";
    weak[2..].copy_from_slice(etag.as_bytes());
    HeaderValue::from_bytes(&weak).expect("weak identity tag")
}

fn range_header<'a>(headers: &'a HeaderMap, etag: &HeaderValue, ranged: bool) -> Option<&'a HeaderValue> {
    if !ranged {
        return None;
    }
    // Read both names together on short requests. Keep first-line semantics for repeats.
    if headers.keys_len() <= crate::response::COMPACT_HEADERS && headers.len() == headers.keys_len() {
        let mut range = None;
        for (name, value) in headers {
            match *name {
                header::RANGE => range = Some(value),
                header::IF_RANGE if value != etag => return None,
                _ => {}
            }
        }
        return range;
    }
    let value = headers.get(header::RANGE)?;
    headers.get(header::IF_RANGE).is_none_or(|tag| tag == etag).then_some(value)
}

fn content_range(range: &std::ops::Range<usize>, len: usize) -> HeaderValue {
    let mut text = [0; b"bytes -/".len() + 3 * 20];
    let mut at = 0;
    for (prefix, n) in [("bytes ", range.start), ("-", range.end - 1), ("/", len)] {
        for part in [prefix.as_bytes(), crate::ascii::digits(n as u64, &mut [0; 20])] {
            text[at..at + part.len()].copy_from_slice(part);
            at += part.len();
        }
    }
    HeaderValue::from_bytes(&text[..at]).expect("digits are a valid header")
}

#[derive(Clone, Copy)]
enum Delivery {
    Direct,
    App,
    AppUnchanged,
}

/// What a URL a file is asked for at names, which decides its tag and whether it is sent in part.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Url {
    /// This version's URL: these exact bytes, under a strong tag, sent in ranges.
    Current,
    /// An older version's URL: this version's bytes, never cached, under their strong tag, sent in
    /// ranges.
    Old,
    /// A URL that outlives a deploy (the favicon's): revalidated under a weak tag, sent whole.
    Fixed,
}

/// The one byte range a `Range` header asks of a body `len` bytes long (RFC 9110 14.1.2):
/// `Some(Ok(range))` to send, `Some(Err(()))` when it starts past the end (a 416), and `None` to
/// send the whole body, as a server may for a header it does not parse, another unit or several
/// ranges.
fn byte_range(value: &[u8], len: usize) -> Option<Result<std::ops::Range<usize>, ()>> {
    let mut field = value.splitn(2, |&b| b == b'=');
    if !field.next()?.trim_ascii().eq_ignore_ascii_case(b"bytes") {
        return None;
    }
    let mut bounds = field.next()?.trim_ascii().splitn(2, |&b| b == b'-');
    let (first, last) = (bounds.next()?, bounds.next()?);
    // Each bound is decimal digits only; a comma (another range) fails here too.
    fn number(digits: &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for &b in digits {
            if !b.is_ascii_digit() {
                return None;
            }
            n = n.checked_mul(10)?.checked_add(u64::from(b - b'0'))?;
        }
        (!digits.is_empty()).then_some(n)
    }
    let len64 = len as u64;
    let (start, end) = if first.is_empty() {
        // The last `n` bytes; none at all cannot be sent, and of an empty body they are the whole
        // (empty) body (RFC 9110 14.1.1).
        let n = number(last)?;
        if n == 0 {
            return Some(Err(()));
        }
        if len == 0 {
            return None;
        }
        (len64.saturating_sub(n), len64)
    } else {
        let start = number(first)?;
        let end = match last {
            [] => len64,
            last => number(last).filter(|&last| last >= start)?.saturating_add(1).min(len64),
        };
        if start >= len64 {
            return Some(Err(()));
        }
        (start, end)
    };
    Some(Ok(start as usize..end as usize))
}

/// The 416 for a range past the end of a body `len` bytes long, naming its length: sent as it is,
/// not as the app's error page, which would drop `Content-Range`, and never shared, as no file's
/// answer ([`crate::cache::Unshared`]).
fn unsatisfiable(len: usize) -> Response {
    let mut res = crate::cache::unshared(
        (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, unsatisfied_range(len))]).into_response(),
    );
    res.extensions_mut().insert(crate::page::AsIs);
    res
}

fn unsatisfied_range(len: usize) -> HeaderValue {
    const PREFIX: &[u8] = b"bytes */";
    let mut text = [0; PREFIX.len() + 20];
    text[..PREFIX.len()].copy_from_slice(PREFIX);
    let mut digits = [0; 20];
    let digits = crate::ascii::digits(len as u64, &mut digits);
    let end = PREFIX.len() + digits.len();
    text[PREFIX.len()..end].copy_from_slice(digits);
    HeaderValue::from_bytes(&text[..end]).expect("digits are a valid header")
}

/// A file's ETag: the selected bytes' hash in hex, quoted, and a suffix for a stored coding.
fn etag(hash: u64, coding: Option<&str>) -> HeaderValue {
    let mut tag = String::with_capacity(24);
    tag.push('"');
    tag.push_str(crate::ascii::hex(hash, &mut [0; 16]));
    if let Some(coding) = coding {
        tag.push('-');
        tag.push_str(coding);
    }
    tag.push('"');
    HeaderValue::try_from(tag).expect("hex is a valid header")
}

/// A stylesheet of components only some sections list (`Area::components`).
#[derive(Clone, Debug)]
pub(crate) struct Section {
    /// The prefixes of the sections that list them: pages at or under one link it.
    pub prefixes: Vec<String>,
    /// Its URL.
    pub href: String,
    /// The components whose rules it has.
    pub components: Vec<&'static str>,
}

/// A token file's breakpoint: its name, its width (`48rem`) and the file that makes it.
type Breakpoint = (&'static str, &'static str, &'static str);

/// Whether two widths a token file writes are one width to a browser: the same unit (the trailing
/// letters) and the same number, so `40rem`, `40.0rem` and `4e1rem` agree, as `corten ui add`
/// reads them.
fn same_width(a: &str, b: &str) -> bool {
    fn split(w: &str) -> (Option<f64>, &str) {
        let at = w.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').len();
        (w[..at].parse::<f64>().ok(), &w[at..])
    }
    match (split(a), split(b)) {
        ((Some(x), unit), (Some(y), other)) => x == y && unit == other,
        _ => a == b,
    }
}

/// Appends a component's CSS with each breakpoint its `@media` rules name (`(--md)`, a custom media
/// query, which browsers do not read) written as the width the token file gives it,
/// `(min-width:48rem)`, as its utilities' `md:` classes use. The component is compiled without the
/// app's token file (a kit's in a crate several apps share), so this is where the two meet; an
/// unknown name stops the app, as an unknown `var()` does.
fn with_breakpoints(out: &mut String, component: &str, style: &crate::Style, breakpoints: &[Breakpoint]) -> io::Result<()> {
    let mut copied = 0;
    for &(at, name) in style.media {
        debug_assert!(style.css[at..].starts_with(&format!("(--{name})")), "{}: (--{name}) at {at}", style.file);
        let widths: Vec<&Breakpoint> = breakpoints.iter().filter(|b| b.0 == name).collect();
        let [(_, width, _)] = widths[..] else {
            if widths.len() > 1 {
                let each: Vec<String> = widths.iter().map(|(_, width, file)| format!("{file} {width}")).collect();
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                    "{} ({component}) names the breakpoint --{name} in an @media rule, and the token files in App::components give it different widths ({}): make it one width, or remove it from all but one",
                    style.file,
                    each.join(", ")
                    ),
                ));
            }
            // Each with its width, so the line that adds it can name the one it should be. One that
            // names another (`"phone": "{sm}"`) has that one's width, after it in its file: it is
            // left out, since naming it would make a chain.
            let mut made: Vec<(&str, &str, &str)> = Vec::new();
            for (n, width, file) in breakpoints {
                if !made.iter().any(|(m, w, f)| m == n || (w == width && f == file)) {
                    made.push((n, width, file));
                }
            }
            let message = match made.first() {
                None => format!(
                    "{} ({component}) names the breakpoint --{name} in an @media rule, and no token file in App::components makes one: add a token file that makes {name} ($extensions.\"run.corten\".breakpoints)",
                    style.file
                ),
                Some((first, _, _)) => format!(
                    "{} ({component}) names the breakpoint --{name} in an @media rule, and the token files in App::components make {}: add {name} to $extensions.\"run.corten\".breakpoints in one of them, as a width none of them has (smallest first), or as the name of one it makes in braces (\"{name}\": \"{{{first}}}\"), which one at a width it already has must be; or name one they make",
                    style.file,
                    made.iter().map(|(n, width, _)| format!("{n} ({width})")).collect::<Vec<_>>().join(", "),
                ),
            };
            return Err(io::Error::new(io::ErrorKind::NotFound, message));
        };
        out.push_str(&style.css[copied..at]);
        out.push_str("(min-width:");
        out.push_str(width);
        out.push(')');
        copied = at + name.len() + 4;
    }
    out.push_str(&style.css[copied..]);
    Ok(())
}

/// The stylesheet of a document that holds its styles inline (an MCP App view, `agent::Ui::view`):
/// the hidden rule, then the stylesheet of each of `components` that has one, in order and each
/// once, joined as `components.css` joins them, with the breakpoints of the token files among them.
/// Each `var(--x)` without a fallback must name a custom property one of them declares, as for
/// `components.css`, since the document has no other stylesheet.
#[cfg(feature = "agent")]
pub(crate) fn inline_stylesheet(components: &[Component]) -> io::Result<String> {
    let mut breakpoints: Vec<Breakpoint> = Vec::new();
    for style in components.iter().filter_map(|c| c.style) {
        for &(name, width) in style.breakpoints {
            if !breakpoints.iter().any(|b| b.0 == name && same_width(b.1, width)) {
                breakpoints.push((name, width, style.file));
            }
        }
    }
    let mut css = String::from(HIDDEN_RULE);
    let mut styles: Vec<(&str, crate::Style)> = Vec::new();
    for component in components {
        let Some(style) = component.style else { continue };
        if styles.iter().any(|(_, s)| s.name == style.name) {
            continue;
        }
        let from = css.len();
        with_breakpoints(&mut css, component.name, &style, &breakpoints)?;
        if let Some(what) = crate::agent::view::css_loads(&css[from..]) {
            return Err(io::Error::other(format!(
                "the stylesheet of {} ({}) has {what}, which its policy refuses: {}",
                component.name,
                style.file,
                crate::agent::view::CSS_RULE
            )));
        }
        css.push('\n');
        styles.push((component.name, style));
    }
    let names = styles.iter().map(|(name, _)| *name).collect();
    undeclared_properties(&[(Vec::new(), String::new(), names)], &[], &styles, &[])?;
    Ok(css)
}

/// Each `var(--x)` with no fallback in a component's stylesheet (or the token file's) must name
/// a custom property a stylesheet on the same pages declares: the token file's, a component's in
/// `components.css`, a `.css` file in the static directory, or, for an area's component, one in
/// a stylesheet linked from every one of its areas. Otherwise the value is invalid and the
/// property inherits, which shows only as a wrong color in a browser. Checked here because a
/// component's stylesheet is compiled without the theme; this runs once, at startup.
fn undeclared_properties(
    sheets: &[(Vec<usize>, String, Vec<&'static str>)],
    sources: &[(String, Bytes)],
    styles: &[(&str, crate::Style)],
    sections: &[(&str, &[Component])],
) -> io::Result<()> {
    use std::collections::HashSet;
    let mut scanner = crate::style::Scanner::default();
    let mut everywhere = HashSet::new();
    for (_, body) in sources.iter().filter(|(url, _)| url.ends_with(".css")) {
        // A file that is not text declares nothing.
        if let Some(css) = crate::style::stylesheet_text(body) {
            everywhere.extend(scanner.scan(css, false).0);
        }
    }
    // What each area's pages add: the section stylesheets linked from them, its own and those of
    // the areas it is under (`/admin`'s on `/admin/reports`'s pages).
    let mut in_area = vec![HashSet::new(); sections.len()];
    let mut reads = Vec::new();
    for (at, _, names) in sheets {
        let linked: Vec<_> = sections
            .iter()
            .enumerate()
            .filter(|(_, (prefix, _))| at.iter().any(|&j| crate::api::under(sections[j - 1].0, prefix)))
            .map(|(i, _)| i)
            .collect();
        for (name, style) in names.iter().filter_map(|n| styles.iter().find(|(s, _)| s == n)) {
            // The sheets join complete stylesheets and only substitute media widths.
            // Neither operation can change these declarations or reads.
            let (declared, needed) = scanner.scan(style.css, true);
            if at.is_empty() {
                everywhere.extend(declared);
            } else if let Some((&last, rest)) = linked.split_last() {
                for &i in rest {
                    in_area[i].extend(declared.iter().cloned());
                }
                in_area[last].extend(declared);
            }
            if !needed.is_empty() {
                reads.push((at, name, style.file, needed));
            }
        }
    }
    let mut missing = Vec::new();
    for (at, name, file, needed) in reads {
        for property in needed {
            if everywhere.contains(property.as_ref()) {
                continue;
            }
            let lacking: Vec<&str> =
                at.iter().filter(|i| !in_area[**i - 1].contains(property.as_ref())).map(|i| sections[i - 1].0).collect();
            let line = if at.is_empty() {
                format!("{file} ({name}) reads var({property}), which no stylesheet declares")
            } else if !lacking.is_empty() {
                format!(
                    "{file} ({name}) reads var({property}), which no stylesheet on the pages of {} declares",
                    lacking.join(", ")
                )
            } else {
                continue;
            };
            if !missing.contains(&line) {
                missing.push(line);
            }
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "{}. A custom property comes from tokens!, a component's stylesheet or a .css file in the static directory: fix the name, declare it, or give the var() a fallback (var(--x, ..)) when a script sets it",
            missing.join("; ")
        ),
    ))
}

/// Whether a script's source names `module` quoted or backticked (`"corten/views"`): the rule
/// corten-macros applies to a listed script's imports, so a dynamic `import()` counts too.
/// Corten-macros strips a listed script's comments first; a static file is read as written, or
/// without its comments ([`without_comments`]) where a name in one would refuse the app.
pub(crate) fn names(body: &[u8], module: &str) -> bool {
    let len = module.len() + 2;
    body.windows(len).any(|w| {
        matches!((w[0], w[len - 1]), (b'"', b'"') | (b'\'', b'\'') | (b'`', b'`')) && &w[1..len - 1] == module.as_bytes()
    })
}

/// A static script's source without its comments, for [`names`]: a module named in a comment (a
/// JSDoc `@import`, which only types the script) is not imported. Strings and template literals
/// are kept as written. A regular expression is read as code, so a quote, `//` or `/*` inside
/// one (`/"/`, `/a\/*/`) is misread: a comment after it may stay, or code after it be taken
/// for a comment. Corten-macros reads a listed script's regular expressions; a static helper is
/// only scanned here for the names of Corten's own modules.
fn without_comments(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut at = 0;
    while at < body.len() {
        match body[at] {
            quote @ (b'"' | b'\'' | b'`') => {
                let start = at;
                at += 1;
                while at < body.len() && body[at] != quote {
                    match body[at] {
                        b'\\' => at += 1,
                        // A quoted string ends at its line; a template literal does not.
                        b'\n' if quote != b'`' => break,
                        _ => {}
                    }
                    at += 1;
                }
                at = (at + 1).min(body.len());
                out.extend_from_slice(&body[start..at]);
            }
            b'/' if body.get(at + 1) == Some(&b'/') => {
                at = body[at..].iter().position(|&b| b == b'\n').map_or(body.len(), |n| at + n);
            }
            b'/' if body.get(at + 1) == Some(&b'*') => {
                at = body[at + 2..].windows(2).position(|w| w == b"*/").map_or(body.len(), |n| at + 2 + n + 2);
                out.push(b' ');
            }
            b => {
                out.push(b);
                at += 1;
            }
        }
    }
    out
}

/// Where a section's stylesheet is served: `sections/admin.css` for `/admin`, and
/// `sections/search+categories.css` for the components `/search` and `/categories` share.
fn section_file(prefixes: &[String]) -> String {
    let names: Vec<&str> = prefixes.iter().map(|p| p.trim_start_matches('/')).collect();
    format!("sections/{}.css", names.join("+"))
}

/// Every file under `dir`, by its path there (`icons/192.png`): for `corten dev`, which reads the
/// directory an [`embed!`] read, so a file added since the build is served.
pub(crate) fn read_dir(dir: &Path) -> io::Result<Vec<(String, Bytes)>> {
    let mut paths = Vec::new();
    collect(dir, dir, &mut paths)?;
    let mut files = Vec::with_capacity(paths.len());
    for (url, path) in paths {
        files.push((url, Bytes::from(std::fs::read(&path)?)));
    }
    Ok(files)
}

/// The files [`embed!`] compiled in, with no copy.
pub(crate) fn embedded<E: Embed>() -> Vec<(String, Bytes)> {
    E::FILES.iter().map(|(path, body)| ((*path).to_string(), Bytes::from_static(body))).collect()
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        // Dotfiles (.env, .DS_Store, editor swap files) are never public.
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(root, &path, out)?;
        } else if kind.is_symlink() && path.is_dir() {
            // `embed!` refuses a linked directory, so one added under `corten dev` is not served.
            continue;
        } else {
            let relative = path.strip_prefix(root).expect("walked from root");
            let url = relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            out.push((url, path));
        }
    }
    Ok(())
}

pub(crate) fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).as_deref() {
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("webmanifest") => "application/manifest+json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("wasm") => "application/wasm",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("vtt") => "text/vtt; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml",
        _ => "application/octet-stream",
    }
}

/// For each module served (`.js` or `.mjs`), why it needs the whole runtime, if it does: it, or a
/// module it reaches by a static import or a literal `import(..)`, takes from `corten` a name the
/// handlers runtime does not export (or all of it: a namespace, a default or a dynamic import),
/// has an `import(..)` whose name it computes, or names a module Corten does not serve beside it
/// (another site, an absolute path, a bare name, a query). What cannot be followed counts as
/// needing it, so a page never loads a script its runtime lacks names for.
///
/// Every module served is one a page may load (a `scripts/{name}.js` its handlers call, or one of
/// the directory's own it links with `req.asset`), so each is read once, and the answer is carried
/// back along the imports in one pass from the modules with a reason of their own: linear in the
/// modules and their imports.
fn beyond_handlers(sources: &[(String, Bytes)]) -> HashMap<String, Box<str>> {
    let served: std::collections::HashSet<&str> = sources.iter().map(|(url, _)| url.as_str()).collect();
    // Each module with a reason of its own, and the modules that import each module.
    let mut own: Vec<(&str, String)> = Vec::new();
    let mut importers: HashMap<&str, Vec<&str>> = HashMap::new();
    for (url, body) in sources.iter().filter(|(url, _)| is_module(url)) {
        let Ok(text) = std::str::from_utf8(body) else {
            own.push((url, "is not UTF-8, so Corten cannot read its imports".into()));
            continue;
        };
        let imports = crate::script::imports_of(text);
        let mut reason =
            imports.from_corten.iter().find(|name| !crate::script::HANDLERS_EXPORTS.contains(name)).map(|name| match *name {
                "*" => "imports all of corten (a namespace, a default or a dynamic import)".to_string(),
                name => format!("imports {name} from corten"),
            });
        if imports.computed && reason.is_none() {
            reason = Some("imports a module by a name it computes".into());
        }
        for spec in imports.modules {
            match resolve(url, spec).as_deref().and_then(|to| served.get(to).copied()) {
                Some(to) => importers.entry(to).or_default().push(url),
                // One of Corten's modules the app does not serve is a startup error of its own.
                None if spec.starts_with("corten/") => {}
                None if reason.is_none() => reason = Some(format!("imports {spec}, which Corten does not serve beside it")),
                None => {}
            }
        }
        if let Some(reason) = reason {
            own.push((url, reason));
        }
    }
    // Back along the imports: a module that imports one that needs the whole runtime needs it too,
    // for the reason of the nearest one with a reason of its own. Each module is reached once.
    let mut beyond: HashMap<String, Box<str>> = HashMap::new();
    let mut queue: std::collections::VecDeque<(&str, usize)> = std::collections::VecDeque::new();
    for (at, (url, reason)) in own.iter().enumerate() {
        if beyond.insert(url.to_string(), reason.as_str().into()).is_none() {
            queue.push_back((url, at));
        }
    }
    while let Some((url, at)) = queue.pop_front() {
        for &from in importers.get(url).map(Vec::as_slice).unwrap_or_default() {
            if !beyond.contains_key(from) {
                let (origin, reason) = &own[at];
                beyond.insert(from.to_string(), format!("reaches {origin}, which {reason}").into());
                queue.push_back((from, at));
            }
        }
    }
    beyond
}

/// The file a module at `from` names as `spec`, as the browser resolves it against the module's
/// URL: one of Corten's modules by its name, or a relative path within the assets. None for any
/// other name (another site, an absolute path, a bare name, one with a query or a fragment), or a
/// path above the assets.
fn resolve(from: &str, spec: &str) -> Option<String> {
    match spec {
        "corten/views" => return Some(VIEWS.to_string()),
        "corten/events" => return Some(EVENTS.to_string()),
        _ => {}
    }
    if let Some((_, module, ..)) = crate::script::IMPORTED.iter().find(|(name, ..)| *name == spec) {
        return Some(format!("scripts/{module}.js"));
    }
    if !(spec.starts_with("./") || spec.starts_with("../")) || spec.contains(['?', '#']) {
        return None;
    }
    let mut path: Vec<&str> = from.split('/').collect();
    path.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                path.pop()?;
            }
            part => path.push(part),
        }
    }
    Some(path.join("/"))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Body;
    use crate::tests::Scratch;
    use http::Request;
    use tower::ServiceExt;

    async fn body(res: Response) -> Bytes {
        http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes()
    }

    /// A comment is read as a space, and a string or a template literal, whatever it holds, as written.
    #[test]
    fn a_script_without_its_comments_keeps_its_strings() {
        for (script, left) in
            [(r#"a("x\"// y"); // z"#, r#"a("x\"// y"); "#), ("`a\n// b`; // c", "`a\n// b`; "), ("import/* a */x", "import x")]
        {
            assert_eq!(String::from_utf8(without_comments(script.as_bytes())).unwrap(), left, "{script}");
        }
    }

    /// A range is of the file's own bytes, so an answer already coded, or one that is a part
    /// itself, is left whole, however many headers it has.
    #[test]
    fn a_range_is_not_cut_from_a_coded_or_partial_answer() {
        for extra in [0, crate::response::APP_HEADERS + 1] {
            let answer = |given: Option<(header::HeaderName, &'static str)>| {
                let mut res = Response::new(Body::from("abcdef"));
                for n in 0..extra {
                    let name = header::HeaderName::from_bytes(format!("x-app-{n}").as_bytes()).unwrap();
                    res.headers_mut().insert(name, HeaderValue::from_static("1"));
                }
                if let Some((name, value)) = given {
                    res.headers_mut().insert(name, HeaderValue::from_static(value));
                }
                (finish_range(&mut res, b"bytes=0-1"), res.status())
            };
            assert_eq!(answer(None), (true, StatusCode::PARTIAL_CONTENT), "{extra}");
            for given in [(header::CONTENT_ENCODING, "gzip"), (header::CONTENT_RANGE, "bytes 0-5/9")] {
                assert_eq!(answer(Some(given.clone())), (false, StatusCode::OK), "{extra}: {given:?}");
            }
        }
    }

    /// `corten dev` serves the files `embed!` would compile in: not those of a linked directory.
    #[cfg(unix)]
    #[test]
    fn a_linked_directory_is_not_read() {
        let dir = Scratch::new("assets-linked");
        std::fs::create_dir_all(dir.join("public")).unwrap();
        std::fs::create_dir_all(dir.join("elsewhere")).unwrap();
        std::fs::write(dir.join("public/a.txt"), "a").unwrap();
        std::fs::write(dir.join("elsewhere/b.txt"), "b").unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("public/linked")).unwrap();
        assert_eq!(read_dir(&dir.join("public")).unwrap(), [("a.txt".to_owned(), Bytes::from("a"))]);
    }

    /// A file's tag is its hash in 16 hex digits, quoted, with each coding's tag after a `-`.
    #[test]
    fn an_etag_is_the_hash_in_hex_and_the_coding() {
        for hash in [0, 0xab, 0x0123_4567_89ab_cdef, u64::MAX] {
            assert_eq!(etag(hash, None), format!("\"{hash:016x}\"").as_str());
            for coding in ["zst", "br", "gz"] {
                assert_eq!(etag(hash, Some(coding)), format!("\"{hash:016x}-{coding}\"").as_str());
            }
        }
    }

    #[cfg(feature = "compress-rust")]
    #[test]
    fn the_files_identity_tags_share_one_buffer_and_replace_duplicate_etags() {
        let (strong, weak) = file_identity_tags(42, true);
        let weak = weak.unwrap();
        assert_eq!(strong, etag(42, None));
        assert_eq!(weak, weak_identity_etag(&strong));
        assert_eq!(strong.as_bytes().as_ptr(), weak.as_bytes()[2..].as_ptr());
        assert_eq!(file_identity_tags(42, false), (strong.clone(), None));

        let mut res = StatusCode::OK.into_response();
        res.headers_mut().insert(header::ETAG, strong.clone());
        res.headers_mut().append(header::ETAG, HeaderValue::from_static("\"another-value\""));
        let backing = weak.as_bytes().as_ptr();
        let condition = PendingMatch { strong: None, answer: ConditionalAnswer::RevalidateWithWeakTag, etag: weak };
        let mut identity = StatusCode::OK.into_response();
        identity.headers_mut().insert(header::ETAG, strong.clone());
        assert!(finish_match(&condition, &mut identity, false));
        assert_eq!(identity.headers()[header::ETAG], strong);

        let mut replaced = StatusCode::OK.into_response();
        replaced.headers_mut().insert(header::ETAG, etag(43, None));
        assert!(!finish_match(&condition, &mut replaced, true));
        assert_eq!(replaced.status(), StatusCode::OK);
        assert_eq!(replaced.headers()[header::ETAG], etag(43, None));

        assert!(finish_match(&condition, &mut res, true));
        assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
        drop(condition);
        let mut tags = res.headers().get_all(header::ETAG).iter();
        let tag = tags.next().expect("the weak validator");
        assert_eq!(tag, "W/\"000000000000002a\"");
        assert_eq!(tag.as_bytes().as_ptr(), backing);
        assert!(tags.next().is_none());
    }

    #[cfg(feature = "compress-rust")]
    #[test]
    fn cached_asset_match_keeps_the_same_header_rules_in_small_and_large_maps() {
        use http_body::Body as _;

        let (strong, weak) = file_identity_tags(42, true);
        let weak = weak.unwrap();
        let other = etag(43, None);
        let condition = PendingMatch { strong: None, answer: ConditionalAnswer::RevalidateWithWeakTag, etag: weak.clone() };
        for extra in [0, crate::response::APP_HEADERS] {
            for (first, plural) in [
                (None, false),
                (Some(&other), true),
                (Some(&strong), false),
                (Some(&strong), true),
                (Some(&weak), false),
                (Some(&weak), true),
            ] {
                let mut res = crate::response::typed(Body::from("asset"), "image/svg+xml");
                let headers = res.headers_mut();
                headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("5"));
                headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                for n in 0..extra {
                    headers.insert(
                        header::HeaderName::from_bytes(format!("x-test-asset-{n}").as_bytes()).unwrap(),
                        HeaderValue::from_static("preserved"),
                    );
                }
                if let Some(first) = first {
                    headers.append(header::ETAG, first.clone());
                    if plural {
                        // A matching second value does not make an unrelated first one match.
                        headers.append(header::ETAG, strong.clone());
                    }
                }
                let before = res.headers().clone();
                let matches = first.is_some_and(|tag| tag == strong || tag == weak);
                assert_eq!(finish_match(&condition, &mut res, true), matches);
                if matches {
                    let mut expected = before;
                    if first == Some(&strong) {
                        expected.insert(header::ETAG, weak.clone());
                    }
                    for field in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::ACCEPT_RANGES] {
                        expected.remove(field);
                    }
                    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
                    assert_eq!(res.headers(), &expected);
                    assert_eq!(res.body().size_hint().exact(), Some(0));
                } else {
                    assert_eq!(res.status(), StatusCode::OK);
                    assert_eq!(res.headers(), &before);
                    assert_eq!(res.body().size_hint().exact(), Some(5));
                }
            }
        }
    }

    #[cfg(feature = "compress-rust")]
    #[test]
    fn encoded_conditional_assets_weaken_the_original_tag() {
        use crate::compress::Coding;
        let hash = u64::MAX;
        for (tag, expected, already_weak) in [
            (etag(hash, None), "W/\"ffffffffffffffff\"", false),
            (etag(hash, Some(Coding::Brotli.tag())), "W/\"ffffffffffffffff-br\"", false),
            (etag(hash, Some(Coding::Gzip.tag())), "W/\"ffffffffffffffff-gz\"", false),
            (weak_etag(hash), "W/\"ffffffffffffffff\"", true),
        ] {
            let mut res = StatusCode::OK.into_response();
            res.headers_mut().insert(header::ETAG, tag.clone());
            res.headers_mut().get_mut(header::ETAG).unwrap().set_sensitive(already_weak);
            let pending = PendingMatch { strong: None, answer: ConditionalAnswer::Revalidate, etag: tag };
            assert!(finish_match(&pending, &mut res, true));
            assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(res.headers()[header::ETAG], expected);
            assert_eq!(res.headers()[header::ETAG].is_sensitive(), already_weak);
        }
    }

    #[test]
    fn late_ranges_keep_the_same_middleware_headers_in_small_and_large_maps() {
        for extra in [0, crate::response::APP_HEADERS] {
            for (range, coding, status) in [
                ("bytes=1-2", "chunked", StatusCode::PARTIAL_CONTENT),
                ("bytes=4-", "chunked", StatusCode::RANGE_NOT_SATISFIABLE),
                ("bytes=1-2", "chunked", StatusCode::PRECONDITION_FAILED),
                ("bytes=1-2", "gzip, chunked", StatusCode::OK),
            ] {
                let mut res = "body".into_response();
                let headers = res.headers_mut();
                let tag = etag(42, None);
                headers.insert(header::ETAG, tag.clone());
                headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("4"));
                headers.insert(header::TRANSFER_ENCODING, HeaderValue::from_static(coding));
                headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
                headers.insert("cdn-cache-control", HeaderValue::from_static("public"));
                for n in 0..extra {
                    let name = header::HeaderName::from_bytes(format!("x-field-{n}").as_bytes()).unwrap();
                    headers.insert(name, HeaderValue::from_static("kept"));
                }
                let refused = status == StatusCode::PRECONDITION_FAILED;
                let answer = if refused {
                    headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
                    headers.insert(header::CONTENT_RANGE, HeaderValue::from_static("bytes 0-3/8"));
                    ConditionalAnswer::Whole
                } else {
                    ConditionalAnswer::Range(HeaderValue::from_static(range))
                };
                assert_eq!(headers.keys_len() > crate::response::APP_HEADERS, extra != 0);
                let mut expected = headers.clone();
                let condition = PendingMatch { strong: refused.then_some(FileMatch::Miss), answer, etag: tag };
                assert_eq!(finish_match(&condition, &mut res, false), status != StatusCode::OK);
                assert_eq!(res.status(), status);
                if status != StatusCode::OK {
                    expected.remove(header::CONTENT_LENGTH);
                }
                if status == StatusCode::PARTIAL_CONTENT {
                    expected.insert(header::CONTENT_RANGE, HeaderValue::from_static("bytes 1-2/4"));
                } else if refused || status == StatusCode::RANGE_NOT_SATISFIABLE {
                    expected.remove(header::CONTENT_TYPE);
                    expected.remove(header::TRANSFER_ENCODING);
                    expected.remove("cdn-cache-control");
                    if refused {
                        expected.remove(header::CONTENT_ENCODING);
                        expected.remove(header::CONTENT_RANGE);
                        expected.remove(header::ACCEPT_RANGES);
                        expected.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
                    } else {
                        expected.remove(header::ETAG);
                        expected.insert(header::CONTENT_RANGE, HeaderValue::from_static("bytes */4"));
                        expected.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
                    }
                }
                assert_eq!(res.headers(), &expected, "{status}, {extra} extra fields");
            }
        }
    }

    #[test]
    fn a_late_412_keeps_the_same_fields_and_cache_restrictions() {
        for extra in [0, 1, 20] {
            let tag = etag(42, None);
            let make = || {
                let mut res = "body".into_response();
                let headers = res.headers_mut();
                headers.insert(header::ETAG, tag.clone());
                headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
                headers.insert("cdn-cache-control", HeaderValue::from_static("public"));
                if extra > 0 {
                    headers.append(header::CACHE_CONTROL, HeaderValue::from_static("public, no-transform"));
                    headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("4"));
                    headers.insert(header::TRANSFER_ENCODING, HeaderValue::from_static("chunked"));
                    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                }
                for n in 0..extra {
                    let name = header::HeaderName::from_bytes(format!("x-field-{n}").as_bytes()).unwrap();
                    headers.insert(name, HeaderValue::from_static("kept"));
                }
                res
            };
            let mut before = make();
            for name in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::ACCEPT_RANGES, header::TRANSFER_ENCODING] {
                before.headers_mut().remove(name);
            }
            crate::cache::Cache::no_store().apply(&mut before);
            crate::cache::settle_refused(&mut before);
            let mut res = make();
            let condition = PendingMatch { strong: Some(FileMatch::Miss), answer: ConditionalAnswer::Whole, etag: tag };
            assert!(finish_match(&condition, &mut res, false));
            assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED);
            assert_eq!(res.headers().iter().collect::<Vec<_>>(), before.headers().iter().collect::<Vec<_>>());
            assert!(crate::cache::Typed::is_no_store(&res));
            assert!(res.extensions().get::<crate::cache::Unshared>().is_some());
        }
    }

    #[test]
    fn a_late_asset_304_strips_existing_encoding_and_range_fields() {
        let tag = etag(42, None);
        let mut res = StatusCode::OK.into_response();
        let fields = res.headers_mut();
        fields.insert(header::ETAG, tag.clone());
        fields.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        fields.insert(header::CONTENT_RANGE, HeaderValue::from_static("bytes 0-9/20"));
        let pending = PendingMatch { strong: None, answer: ConditionalAnswer::Revalidate, etag: tag.clone() };
        assert!(finish_match(&pending, &mut res, false));
        assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(res.headers()[header::ETAG], tag);
        assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
        assert!(!res.headers().contains_key(header::CONTENT_RANGE));
    }

    fn dir(name: &str, files: &[(&str, &str)]) -> Scratch {
        let root = Scratch::new(&format!("assets-{name}"));
        for (path, body) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        root
    }

    /// What serving a file costs: `ASSET_REQUESTS` (200) requests of a 4 KiB stylesheet in process,
    /// one at a time, unencoded (the answer a range is read for). Counted under callgrind at two
    /// numbers of requests (200 and 1,200), the difference over the 1,000 requests between them is
    /// the instructions a request:
    /// `ASSET_REQUESTS=200 cargo test --release -p corten-run --all-features --lib -- --ignored what_serving_a_file_costs`,
    /// then the same with `ASSET_REQUESTS=1200`.
    #[test]
    #[ignore]
    fn what_serving_a_file_costs() {
        let requests: usize = std::env::var("ASSET_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
        let root = dir("cost", &[("style.css", &"a{color:red}\n".repeat(320))]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(assets.routes());
        let url = assets.url("style.css");
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            for _ in 0..requests {
                let res = app.clone().oneshot(Request::get(&url).body(Body::empty()).unwrap()).await.unwrap();
                assert_eq!(res.status(), StatusCode::OK);
            }
        });
    }

    /// Under `corten-handlers/`, a module that imports `corten` is its copy linked to the handlers
    /// runtime, and every other file is the same file, so a copy's relative URLs work from there
    /// (`new URL("./x.wasm", import.meta.url)`, a JSON or CSS import). Nothing else is there.
    #[tokio::test]
    async fn the_handlers_directory_serves_each_copy_and_the_same_files_beside_it() {
        let root = dir(
            "handlers-dir",
            &[
                ("scripts/lib/uses.js", "import { keep } from \"corten\";\nexport const k = keep;\n"),
                ("scripts/lib/plain.js", "export const x = 1;\n"),
                ("scripts/lib/x.wasm", "\0asm"),
                ("data.json", "{\"a\":1}"),
            ],
        );
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        assert!(assets.files.contains_key(&format!("{HANDLERS_DIR}scripts/lib/uses.js")));
        assert!(!assets.files.keys().any(|path| path.starts_with(HANDLERS_DIR) && !path.ends_with("uses.js")), "one copy");
        let app = crate::Router::from(assets.routes());
        let get = |path: String| {
            let app = app.clone();
            async move {
                let res = app.oneshot(Request::get(&path).body(Body::empty()).unwrap()).await.unwrap();
                let status = res.status();
                (status, http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes())
            }
        };
        let at = |path: &str| format!("{}{path}", assets.prefix);
        let (status, body) = get(at(&format!("{HANDLERS_DIR}scripts/lib/uses.js"))).await;
        assert_eq!(status, StatusCode::OK);
        assert!(String::from_utf8_lossy(&body).contains(crate::handlers_path()), "linked to the handlers runtime");
        for path in ["scripts/lib/plain.js", "scripts/lib/x.wasm", "data.json"] {
            let (status, body) = get(at(&format!("{HANDLERS_DIR}{path}"))).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(body, get(at(path)).await.1, "{path}: the same file");
        }
        assert_eq!(get(at(&format!("{HANDLERS_DIR}missing.js"))).await.0, StatusCode::NOT_FOUND);
    }

    /// A module needs the whole runtime when it, or any module it reaches by a static import or a
    /// literal `import(..)`, nested paths and `../` included, takes more from `corten` than the
    /// handlers runtime exports. A module whose imports cannot be followed (a computed name,
    /// another site, a file that is not served) counts as needing it.
    #[test]
    fn a_module_needs_the_whole_runtime_by_everything_it_reaches() {
        let root = dir(
            "beyond-handlers",
            &[
                ("scripts/fits.js", "import { keep } from \"corten\";\nimport \"./plain.js\";\nexport const k = keep;\n"),
                ("scripts/plain.js", "export const x = 1;\n"),
                ("scripts/nested.js", "import { helper } from \"./lib/helper.js\";\nexport const h = helper;\n"),
                ("scripts/lib/helper.js", "import { more } from \"../../shared/deep.js\";\nexport const helper = more;\n"),
                ("shared/deep.js", "import { subscribe } from \"corten\";\nexport const more = subscribe;\n"),
                ("scripts/lazy.js", "export async function go() { await import(\"./lazy_part.js\"); }\n"),
                ("scripts/lazy_part.js", "import { patch } from 'corten';\nexport const p = patch;\n"),
                ("scripts/computed.js", "export async function go(name) { await import(`./${name}.js`); }\n"),
                ("scripts/elsewhere.js", "import \"https://example.com/x.js\";\n"),
                ("scripts/missing.js", "import \"./not_here.js\";\n"),
                ("scripts/whole.js", "import * as corten from \"corten\";\nexport const c = corten;\n"),
                ("scripts/cycle_a.js", "import \"./cycle_b.js\";\nimport { ready } from \"corten\";\nexport const r = ready;\n"),
                ("scripts/cycle_b.js", "import \"./cycle_a.js\";\n"),
                ("scripts/again.js", "export * from \"corten\";\n"),
                ("shared/plain.js", "export const y = 2;\n"),
            ],
        );
        let assets = Assets::load(&root, "/assets").unwrap();
        for fits in ["fits", "plain", "cycle_a", "cycle_b"] {
            assert_eq!(assets.beyond_handlers(fits), None, "{fits}");
        }
        let why = |name: &str| assets.beyond_handlers(name).unwrap_or_else(|| panic!("{name} needs the whole runtime"));
        assert_eq!(why("nested"), "reaches shared/deep.js, which imports subscribe from corten");
        assert_eq!(why("lazy"), "reaches scripts/lazy_part.js, which imports patch from corten");
        assert_eq!(why("lazy_part"), "imports patch from corten");
        assert_eq!(why("computed"), "imports a module by a name it computes");
        assert_eq!(why("elsewhere"), "imports https://example.com/x.js, which Corten does not serve beside it");
        assert_eq!(why("missing"), "imports ./not_here.js, which Corten does not serve beside it");
        assert_eq!(why("whole"), "imports all of corten (a namespace, a default or a dynamic import)");
        assert_eq!(why("again"), "imports all of corten (a namespace, a default or a dynamic import)");
        // A module of the directory's own: a page that writes its URL gets the whole runtime only
        // when the module needs it.
        let whole = |path: &str| matches!(assets.find(path).map(|url| url.path), Some(UrlPath::Whole(_)));
        assert!(whole("shared/deep.js") && assets.needs_whole("shared/deep.js"));
        assert!(!whole("shared/plain.js") && !assets.needs_whole("shared/plain.js"));
        assert!(!whole("scripts/fits.js") && !assets.needs_whole("scripts/fits.js"));
        assert!(whole("scripts/nested.js") && assets.needs_whole("scripts/nested.js"));
        assert_eq!(resolve("scripts/lib/a.js", "../../b.js").as_deref(), Some("b.js"));
        assert_eq!(resolve("scripts/a.js", "../../b.js"), None, "above the assets");
        assert_eq!(resolve("a.js", "/b.js"), None);
        assert_eq!(resolve("a.js", "./b.js?v=1"), None);
    }

    /// A file's constant says whether it is a script module as it is made, so a page that writes
    /// the URL of any other file (a stylesheet, an image) notes nothing.
    #[test]
    fn a_file_constant_knows_whether_it_is_a_script_module() {
        const SCRIPT: Asset = Asset::__embedded(&"shop::Static", "app.js");
        const MODULE: Asset = Asset::__embedded(&"shop::Static", "lib/x.mjs");
        const STYLE: Asset = Asset::__embedded(&"shop::Static", "style.css");
        const JSON: Asset = Asset::__embedded(&"shop::Static", "data.json");
        const BARE: Asset = Asset::__embedded(&"shop::Static", "js");
        const { assert!(SCRIPT.module && MODULE.module) };
        const { assert!(!STYLE.module && !JSON.module && !BARE.module) };
        let files = vec![("app.js".to_string(), Bytes::from_static(b"")), ("style.css".to_string(), Bytes::from_static(b"a{}"))];
        let mut assets = Assets::build_with(files, &[], &[], "/assets").unwrap();
        assets.owner = Some("shop::Static");
        assert!(matches!(assets.asset(SCRIPT).path, UrlPath::Named("app.js")));
        assert!(matches!(assets.asset(STYLE).path, UrlPath::Plain("style.css")));
        // The constant is four words: a thin reference to its owner, its path and its flag. The
        // URL is five: its prefix, its path and the variant that carries the flag.
        assert_eq!(std::mem::size_of::<Asset>(), 4 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<AssetUrl<'_>>(), 5 * std::mem::size_of::<usize>());
        assert_eq!(assets.asset(STYLE).to_string(), format!("{}style.css", assets.prefix()));
    }

    /// On a generated graph of 2,000 modules, each importing up to three others (cycles included),
    /// one pass back along the imports gives every module the answer a walk from it finds, and
    /// takes a few milliseconds of startup.
    #[test]
    fn the_whole_runtime_s_modules_are_found_in_one_pass_over_a_large_graph() {
        const N: usize = 2_000;
        // A fixed linear congruential sequence, so the graph is the same on every run.
        let mut seed: u64 = 2026121501;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        let mut edges: Vec<Vec<usize>> = Vec::with_capacity(N);
        let mut needs: Vec<bool> = Vec::with_capacity(N);
        let mut sources = Vec::with_capacity(N);
        for i in 0..N {
            let to: Vec<usize> = (0..next(4)).map(|_| next(N)).collect();
            let own = next(100) == 0;
            let mut text = String::new();
            for t in &to {
                // Half nested a directory down, so `../` paths are followed too.
                if t % 2 == 0 {
                    text.push_str(&format!("import \"./m{t}.js\";\n"));
                } else {
                    text.push_str(&format!("import \"./lib/m{t}.js\";\n"));
                }
            }
            text.push_str(if own { "import { subscribe } from \"corten\";\n" } else { "import { keep } from \"corten\";\n" });
            let url = if i % 2 == 0 { format!("scripts/m{i}.js") } else { format!("scripts/lib/m{i}.js") };
            // A module in lib/ names its neighbours from one directory down.
            if i % 2 == 1 {
                text = text.replace("\"./m", "\"../m").replace("\"./lib/m", "\"./m");
            }
            sources.push((url, Bytes::from(text)));
            edges.push(to);
            needs.push(own);
        }
        let started = std::time::Instant::now();
        let beyond = beyond_handlers(&sources);
        let took = started.elapsed();
        // A walk from each module, as the earlier version did, for the answer.
        for (i, (url, _)) in sources.iter().enumerate() {
            let mut seen = vec![false; N];
            let mut stack = vec![i];
            let mut found = false;
            while let Some(at) = stack.pop() {
                if std::mem::replace(&mut seen[at], true) {
                    continue;
                }
                if needs[at] {
                    found = true;
                    break;
                }
                stack.extend(&edges[at]);
            }
            assert_eq!(beyond.contains_key(url), found, "{url}");
        }
        assert!(!beyond.is_empty() && beyond.len() < N, "{} of {N} need the whole runtime", beyond.len());
        eprintln!("beyond_handlers over {N} modules: {} need the whole runtime, in {took:?}", beyond.len());
    }
    #[tokio::test]
    async fn versioned_urls_are_immutable_and_old_versions_are_not_cached() {
        let root = dir("serve", &[("style.css", "a{}"), ("scripts/x_y.js", "export function f() {}"), (".env", "SECRET=1")]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        assert_eq!(assets.scripts_dir(), format!("/assets/{}/scripts/", assets.version()));
        let app = crate::Router::from(assets.routes());
        let get = |uri: String| app.clone().oneshot(Request::get(uri).body(Body::empty()).unwrap());
        let res = get(assets.url("style.css")).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()["cache-control"], "public, max-age=31536000, immutable");
        assert_eq!(res.headers()["content-type"], "text/css; charset=utf-8");
        let res = get(format!("/assets/{}/scripts/x_y.js", assets.version())).await.unwrap();
        assert_eq!(res.headers()["content-type"], "text/javascript; charset=utf-8");
        let res = get("/assets/000000000000/style.css".into()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()["cache-control"], "no-cache");
        assert_eq!(get(assets.url("style.css").replace("style", "nope")).await.unwrap().status(), StatusCode::NOT_FOUND);
        let traversal = format!("/assets/{}/../Cargo.toml", assets.version());
        assert_eq!(get(traversal).await.unwrap().status(), StatusCode::NOT_FOUND, "only loaded files are served");
        let dotfile = format!("/assets/{}/.env", assets.version());
        assert_eq!(get(dotfile).await.unwrap().status(), StatusCode::NOT_FOUND, "dotfiles are skipped");
    }

    /// Video and captions are named by their standard types (#1133).
    #[test]
    fn video_and_captions_have_their_types() {
        assert_eq!(content_type("intro.mp4"), "video/mp4");
        assert_eq!(content_type("intro.WEBM"), "video/webm");
        assert_eq!(content_type("captions/en.vtt"), "text/vtt; charset=utf-8");
    }

    /// Every other file an app serves is named by its type too: with `nosniff` on each answer, a
    /// browser does not run or draw one named wrongly.
    #[test]
    fn a_file_has_the_type_its_extension_names() {
        for (path, kind) in [
            ("scripts/cart.js", "text/javascript; charset=utf-8"),
            ("scripts/cart.mjs", "text/javascript; charset=utf-8"),
            ("app.css", "text/css; charset=utf-8"),
            ("offline.html", "text/html; charset=utf-8"),
            ("data.json", "application/json"),
            ("app.js.map", "application/json"),
            ("app.webmanifest", "application/manifest+json"),
            ("logo.svg", "image/svg+xml"),
            ("card.png", "image/png"),
            ("card.jpg", "image/jpeg"),
            ("card.JPEG", "image/jpeg"),
            ("card.webp", "image/webp"),
            ("card.avif", "image/avif"),
            ("card.gif", "image/gif"),
            ("favicon.ico", "image/x-icon"),
            ("inter.woff2", "font/woff2"),
            ("inter.woff", "font/woff"),
            ("search.wasm", "application/wasm"),
            ("intro.mp4", "video/mp4"),
            ("intro.webm", "video/webm"),
            ("intro.vtt", "text/vtt; charset=utf-8"),
            ("robots.txt", "text/plain; charset=utf-8"),
            ("feed.xml", "application/xml"),
            ("archive.zip", "application/octet-stream"),
            ("LICENSE", "application/octet-stream"),
        ] {
            assert_eq!(content_type(path), kind, "{path}");
        }
    }

    #[test]
    fn range_selection_uses_the_first_line_of_each_name_in_either_order() {
        let tag = HeaderValue::from_static("\"current\"");
        let stale = HeaderValue::from_static("\"stale\"");
        let span = HeaderValue::from_static("bytes=2-5");
        for extra in [0, crate::response::COMPACT_HEADERS] {
            for first in [&tag, &stale] {
                for reversed in [false, true] {
                    let mut headers = HeaderMap::new();
                    for n in 0..extra {
                        headers.insert(header::HeaderName::try_from(format!("x-test-{n}")).unwrap(), tag.clone());
                    }
                    let mut fields = [(header::RANGE, span.clone()), (header::IF_RANGE, first.clone())];
                    if reversed {
                        fields.reverse();
                    }
                    headers.extend(fields);
                    let expected = (first == tag).then_some(&span);
                    assert_eq!(range_header(&headers, &tag, true), expected);
                    assert_eq!(range_header(&headers, &tag, false), None);
                    headers.append(header::IF_RANGE, if first == tag { stale.clone() } else { tag.clone() });
                    headers.append(header::RANGE, HeaderValue::from_static("bytes=0-1"));
                    assert_eq!(range_header(&headers, &tag, true), expected);
                }
            }
        }
    }

    /// One range of bytes, as RFC 9110 writes it; a range past the end is unsatisfiable, and what
    /// is not one range of bytes is ignored, so the whole body is sent.
    #[test]
    fn a_range_is_one_span_of_bytes() {
        let at = |value: &str| byte_range(value.as_bytes(), 100);
        assert_eq!(at("bytes=0-9"), Some(Ok(0..10)));
        assert_eq!(at("bytes=10-"), Some(Ok(10..100)));
        assert_eq!(at("bytes=90-500"), Some(Ok(90..100)), "a last byte past the end is the end");
        assert_eq!(at("bytes=-5"), Some(Ok(95..100)));
        assert_eq!(at("bytes=-500"), Some(Ok(0..100)));
        assert_eq!(at("Bytes = 0-0"), Some(Ok(0..1)), "the unit is compared without case");
        assert_eq!(at("bytes=100-"), Some(Err(())));
        assert_eq!(at("bytes=-0"), Some(Err(())));
        assert_eq!(byte_range(b"bytes=-1", 0), None, "of an empty body, the last bytes are all of it");
        assert_eq!(at("bytes=00090-18446744073709551615"), Some(Ok(90..100)));
        assert_eq!(at("bytes=100-18446744073709551616"), None, "invalid end before unsatisfiable start");
        assert_eq!(byte_range(b"bytes=100-\xff", 100), None);
        assert_eq!(at("bytes=18446744073709551620-"), None, "overflows in the multiplication");
        for ignored in ["bytes=9-0", "bytes=0-1,5-6", "items=0-1", "bytes=+1-2", "bytes=a-", "bytes", "bytes=-"] {
            assert_eq!(at(ignored), None, "{ignored}");
        }
    }

    #[test]
    fn content_range_prints_the_inclusive_last_byte() {
        assert_eq!(content_range(&(0..1), 1), "bytes 0-0/1");
        assert_eq!(content_range(&(3..1024), 3520), "bytes 3-1023/3520");
        let len = usize::MAX;
        assert_eq!(content_range(&(len - 2..len), len), format!("bytes {}-{}/{len}", len - 2, len - 1));
    }

    #[test]
    fn unsatisfied_range_prints_the_complete_body_length() {
        assert_eq!(unsatisfied_range(0), "bytes */0");
        assert_eq!(unsatisfied_range(3520), "bytes */3520");
        assert_eq!(unsatisfied_range(usize::MAX), format!("bytes */{}", usize::MAX));
    }

    /// A video seeks: a range of a file is sent as a 206 of those bytes, named by `Content-Range`,
    /// a range past its end as a 416 naming its length, a range under another version's tag
    /// (`If-Range`) as the whole file, a file the client already has as a 304, and a `HEAD` whole
    /// (#1133).
    #[tokio::test]
    async fn a_file_is_sent_in_the_ranges_asked_for() {
        let video: String = (0..100u8).map(|i| char::from(b'a' + i % 26)).collect();
        let root = dir("ranges", &[("intro.mp4", &video)]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(assets.routes());
        let url = assets.url("intro.mp4");
        let get = |headers: &[(header::HeaderName, &str)]| {
            let mut req = Request::get(&url);
            for (name, value) in headers {
                req = req.header(name, *value);
            }
            app.clone().oneshot(req.body(Body::empty()).unwrap())
        };
        let whole = get(&[]).await.unwrap();
        assert_eq!(whole.status(), StatusCode::OK);
        assert!(!whole.headers().contains_key(header::ACCEPT_RANGES), "a range is answered, not advertised");
        assert_eq!(whole.headers()[header::CONTENT_TYPE], "video/mp4");
        let tag = whole.headers()[header::ETAG].clone();
        let part = get(&[(header::RANGE, "bytes=10-19")]).await.unwrap();
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 10-19/100");
        assert_eq!(
            (&part.headers()[header::ETAG], &part.headers()[header::CONTENT_TYPE]),
            (&tag, &HeaderValue::from_static("video/mp4"))
        );
        assert_eq!(body(part).await, video.as_bytes()[10..20]);
        let tail = get(&[(header::RANGE, "bytes=-5"), (header::IF_RANGE, tag.to_str().unwrap())]).await.unwrap();
        assert_eq!(
            (tail.status(), &tail.headers()[header::CONTENT_RANGE]),
            (StatusCode::PARTIAL_CONTENT, &HeaderValue::from_static("bytes 95-99/100"))
        );
        assert_eq!(body(tail).await, video.as_bytes()[95..]);
        let past = get(&[(header::RANGE, "bytes=100-")]).await.unwrap();
        assert_eq!(
            (past.status(), &past.headers()[header::CONTENT_RANGE]),
            (StatusCode::RANGE_NOT_SATISFIABLE, &HeaderValue::from_static("bytes */100"))
        );
        let stale = get(&[(header::RANGE, "bytes=10-19"), (header::IF_RANGE, "\"0000000000000000\"")]).await.unwrap();
        assert_eq!(stale.status(), StatusCode::OK, "another version's range is sent whole");
        assert_eq!(body(stale).await.len(), 100);
        let weak = format!("W/{}", tag.to_str().unwrap());
        let weak = get(&[(header::RANGE, "bytes=10-19"), (header::IF_RANGE, &weak)]).await.unwrap();
        assert_eq!(weak.status(), StatusCode::OK, "If-Range compares strongly: a weak tag never names these exact bytes");
        let dated = get(&[(header::RANGE, "bytes=10-19"), (header::IF_RANGE, "Sun, 08 Nov 2026 00:00:00 GMT")]).await.unwrap();
        assert_eq!(dated.status(), StatusCode::OK, "the files have no date to compare");
        let huge = get(&[(header::RANGE, "bytes=99999999999999999999-")]).await.unwrap();
        assert_eq!(huge.status(), StatusCode::OK, "a number past u64 is not parsed, so the whole file is sent");
        let old = url.replacen(assets.version(), "000000000000", 1);
        let old = app
            .clone()
            .oneshot(Request::get(&old).header(header::RANGE, "bytes=10-19").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            (old.status(), &old.headers()[header::CONTENT_RANGE], &old.headers()[header::CACHE_CONTROL]),
            (StatusCode::PARTIAL_CONTENT, &HeaderValue::from_static("bytes 10-19/100"), &HeaderValue::from_static("no-cache")),
            "an old version's URL is answered in part from these bytes, never cached (Safari plays a video only from ranges)"
        );
        assert_eq!(body(old).await, video.as_bytes()[10..20]);
        let moved = url.replacen(assets.version(), "000000000000", 1);
        let moved = app
            .clone()
            .oneshot(
                Request::get(&moved)
                    .header(header::RANGE, "bytes=10-19")
                    .header(header::IF_RANGE, "\"0000000000000000\"")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(moved.status(), StatusCode::OK, "bytes that changed under an old URL are sent whole to If-Range");
        assert_eq!(body(moved).await.len(), 100);
        let same = url.replacen(assets.version(), "000000000000", 1);
        let same = app
            .clone()
            .oneshot(
                Request::get(&same)
                    .header(header::RANGE, "bytes=10-19")
                    .header(header::IF_RANGE, tag.to_str().unwrap())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(same.status(), StatusCode::PARTIAL_CONTENT, "bytes unchanged under an old URL keep the range to If-Range");
        let kept = get(&[(header::RANGE, "bytes=10-19"), (header::IF_NONE_MATCH, tag.to_str().unwrap())]).await.unwrap();
        assert_eq!(kept.status(), StatusCode::NOT_MODIFIED);
        let head = app
            .clone()
            .oneshot(Request::head(&url).header(header::RANGE, "bytes=0-9").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(head.status(), StatusCode::OK, "only a GET is answered in part (RFC 9110 14.2)");
        assert!(!head.headers().contains_key(header::CONTENT_RANGE));
        assert_eq!(head.headers()[header::CONTENT_TYPE], "video/mp4", "a HEAD names the file's type");
        let root = dir("ranges-empty", &[("empty.vtt", "")]);
        let empty = Arc::new(Assets::load(&root, "/assets").unwrap());
        let res = crate::Router::from(empty.routes())
            .oneshot(Request::get(empty.url("empty.vtt")).header(header::RANGE, "bytes=0-").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            (res.status(), &res.headers()[header::CONTENT_RANGE]),
            (StatusCode::RANGE_NOT_SATISFIABLE, &HeaderValue::from_static("bytes */0")),
            "no byte of an empty file can be sent"
        );
    }

    /// Captions compressed for the client are sent whole: an encoded body's offsets are not the
    /// file's. A client that takes them unencoded gets its range.
    #[cfg(feature = "compress-rust")]
    #[tokio::test]
    async fn an_encoded_file_is_sent_whole() {
        let captions = format!("WEBVTT\n\n{}", "00:00.000 --> 00:01.000\nA line of captions.\n\n".repeat(60));
        let root = dir("ranges-encoded", &[("en.vtt", &captions)]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(assets.routes());
        let url = assets.url("en.vtt");
        let get = |encodings: &str, tag: Option<&HeaderValue>| {
            let mut req = Request::get(&url).header(header::RANGE, "bytes=0-9").header(header::ACCEPT_ENCODING, encodings);
            if let Some(tag) = tag {
                req = req.header(header::IF_MATCH, tag);
            }
            app.clone().oneshot(req.body(Body::empty()).unwrap())
        };
        let cold = get("br", None).await.unwrap();
        assert_eq!(cold.status(), StatusCode::PARTIAL_CONTENT, "before its compressed forms exist, the file is sent as stored");
        assert!(!cold.headers().contains_key(header::CONTENT_ENCODING));
        assets.files["en.vtt"].body.wait();
        let encoded = get("br", None).await.unwrap();
        assert_eq!(
            (encoded.status(), &encoded.headers()[header::CONTENT_ENCODING]),
            (StatusCode::OK, &HeaderValue::from_static("br"))
        );
        assert!(!encoded.headers().contains_key(header::ACCEPT_RANGES) && !encoded.headers().contains_key(header::CONTENT_RANGE));
        let plain = get("identity", None).await.unwrap();
        assert_eq!(
            (plain.status(), &plain.headers()[header::CONTENT_TYPE]),
            (StatusCode::PARTIAL_CONTENT, &HeaderValue::from_static("text/vtt; charset=utf-8"))
        );
        assert_eq!(
            plain.headers()[header::VARY],
            "accept-encoding",
            "a shared cache keeps the 206 from a client that takes brotli"
        );
        let wrong = get("br", Some(&plain.headers()[header::ETAG])).await.unwrap();
        assert_eq!(wrong.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(wrong.headers()[header::ETAG], encoded.headers()[header::ETAG]);
        assert!(!wrong.headers().contains_key(header::CONTENT_RANGE));
        assert!(body(wrong).await.is_empty());
        let matched = get("br", Some(&encoded.headers()[header::ETAG])).await.unwrap();
        assert_eq!(matched.status(), StatusCode::OK);
        assert_eq!(matched.headers()[header::CONTENT_ENCODING], "br");
        for (offer, suffix) in [("br", "br"), ("gzip", "gz")] {
            let res = get(offer, None).await.unwrap();
            assert_eq!(res.headers()[header::CONTENT_ENCODING], offer);
            let actual = res.headers()[header::ETAG].clone();
            let payload = body(res).await;
            assert_eq!(actual, etag(fnv::hash(&payload), Some(suffix)));
            let old = etag(fnv::hash(captions.as_bytes()), Some(suffix));
            assert_ne!(actual, old);
            assert_eq!(get(offer, Some(&old)).await.unwrap().status(), StatusCode::PRECONDITION_FAILED);
            assert_eq!(get(offer, Some(&actual)).await.unwrap().status(), StatusCode::OK);
            let req = Request::get(&url)
                .header(header::ACCEPT_ENCODING, offer)
                .header(header::IF_NONE_MATCH, &actual)
                .body(Body::empty())
                .unwrap();
            let not_modified = app.clone().oneshot(req).await.unwrap();
            assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(not_modified.headers()[header::ETAG], actual);
            assert!(body(not_modified).await.is_empty());
        }
    }

    /// Through compression as `App` applies it, a range of a compressible file sent as it is stored
    /// (before its compressed forms exist, or to a client that takes only zstd) stays the exact
    /// bytes asked for: compression never encodes an answer that has a `Content-Range`.
    #[cfg(feature = "compress-rust")]
    #[tokio::test]
    async fn compression_leaves_a_range_as_it_is() {
        let captions = format!("WEBVTT\n\n{}", "00:00.000 --> 00:01.000\nA line of captions.\n\n".repeat(60));
        let root = dir("ranges-compressed", &[("en.vtt", &captions)]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(assets.routes());
        let url = assets.url("en.vtt");
        for encodings in ["gzip", "zstd"] {
            let req = Request::get(&url).header(header::RANGE, "bytes=100-1299").header(header::ACCEPT_ENCODING, encodings);
            let req = req.body(Body::empty()).unwrap();
            let coding = crate::compress::negotiate(req.headers());
            let res = crate::compress::finish(app.clone().oneshot(req).await.unwrap(), coding, None, None);
            assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT, "{encodings}");
            assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{encodings}: a range is never encoded");
            let body = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
            assert_eq!(body, captions.as_bytes()[100..1300], "{encodings}: a slice large enough to compress");
        }
    }

    #[tokio::test]
    async fn a_file_checks_if_match_before_if_none_match_and_range() {
        let video = "0123456789".repeat(10);
        let root = dir("if-match", &[("clip.mp4", &video)]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let current = assets.url("clip.mp4");
        let old = current.replacen(assets.version(), "000000000000", 1);
        let app = crate::Router::from(assets.routes());
        let ask = |method, path: &str, lines: &[(http::HeaderName, &str)]| {
            let mut request = Request::builder().method(method).uri(path);
            for (name, value) in lines {
                request = request.header(name, *value);
            }
            app.clone().oneshot(request.body(Body::empty()).unwrap())
        };
        let tag = ask(Method::GET, &current, &[]).await.unwrap().headers()[header::ETAG].clone();
        let strong = tag.to_str().unwrap();
        let weak = format!("W/{strong}");
        let list = format!("\"other,tag\", {weak}, {strong}");
        let malformed = format!("{strong}, not-a-tag");

        for path in [&current, &old] {
            for lines in [
                &[(header::IF_MATCH, "\"old\""), (header::RANGE, "bytes=0-3")][..],
                &[(header::IF_MATCH, &weak), (header::IF_NONE_MATCH, strong)],
                &[(header::IF_MATCH, "\"old\""), (header::RANGE, "bytes=100-199")],
                &[(header::IF_MATCH, &malformed)],
                &[(header::IF_MATCH, "*"), (header::IF_MATCH, "\"old\"")],
            ] {
                let res = ask(Method::GET, path, lines).await.unwrap();
                assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED, "{path}: {lines:?}");
                assert_eq!(res.headers()[header::ETAG], tag);
                assert!(!res.headers().contains_key(header::CONTENT_RANGE));
                assert!(res.extensions().get::<crate::page::AsIs>().is_some());
                assert!(res.extensions().get::<crate::cache::Unshared>().is_some());
                assert!(body(res).await.is_empty());
            }
            for matching in [strong, "*", &list] {
                let res = ask(Method::GET, path, &[(header::IF_MATCH, matching), (header::RANGE, "bytes=0-3")]).await.unwrap();
                assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT, "{path}: {matching}");
                assert_eq!(res.headers()[header::CONTENT_RANGE], "bytes 0-3/100");
                assert_eq!(body(res).await, "0123");
            }
        }
        let multiple =
            ask(Method::GET, &old, &[(header::IF_MATCH, "\"old\""), (header::IF_MATCH, strong), (header::RANGE, "bytes=0-3")]);
        assert_eq!(multiple.await.unwrap().status(), StatusCode::PARTIAL_CONTENT);
        let matched = ask(Method::GET, &old, &[(header::IF_MATCH, strong), (header::IF_NONE_MATCH, strong)]).await.unwrap();
        assert_eq!(matched.status(), StatusCode::NOT_MODIFIED);
        let head = ask(Method::HEAD, &old, &[(header::IF_MATCH, "\"old\"")]).await.unwrap();
        assert_eq!(head.status(), StatusCode::PRECONDITION_FAILED);
        assert!(body(head).await.is_empty());
        let missing = current.replace("clip.mp4", "missing.mp4");
        assert_eq!(ask(Method::GET, &missing, &[(header::IF_MATCH, "*")]).await.unwrap().status(), StatusCode::NOT_FOUND);
    }

    /// A directory with both icons serves the `.ico`, the type every browser that asks for the path reads.
    #[tokio::test]
    async fn the_ico_is_the_favicon_before_the_svg() {
        let root = dir("favicon-both", &[("favicon.ico", "ico"), ("favicon.svg", "<svg/>")]);
        let app = crate::Router::from(favicon(Some(&Arc::new(Assets::load(&root, "/assets").unwrap())), false));
        let res = app.oneshot(Request::get(FAVICON_PATH).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.headers()[header::CONTENT_TYPE], "image/x-icon");
        assert_eq!(body(res).await, "ico");
    }

    #[tokio::test]
    async fn only_if_match_star_accepts_the_fixed_favicons_weak_tag() {
        let root = dir("favicon-if-match", &[("favicon.svg", "<svg/>")]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(favicon(Some(&assets), false));
        let ask = |tag: Option<&str>| {
            let mut req = Request::get(FAVICON_PATH);
            if let Some(tag) = tag {
                req = req.header(header::IF_MATCH, tag);
            }
            app.clone().oneshot(req.body(Body::empty()).unwrap())
        };
        let served = ask(None).await.unwrap();
        let tag = served.headers()[header::ETAG].clone();
        let weak = tag.to_str().unwrap();
        for request_tag in [weak, weak.strip_prefix("W/").unwrap()] {
            let res = ask(Some(request_tag)).await.unwrap();
            assert_eq!(res.status(), StatusCode::PRECONDITION_FAILED);
            assert_eq!(res.headers()[header::ETAG], tag);
            assert!(body(res).await.is_empty());
        }
        assert_eq!(ask(Some("*")).await.unwrap().status(), StatusCode::OK);
    }

    /// The fixed icon's content is unchanged when its background-compressed form becomes ready.
    #[cfg(feature = "compress-rust")]
    #[tokio::test]
    async fn the_favicon_tag_survives_background_compression() {
        let svg = format!("<svg>{}</svg>", "<path d=\"M0 0h1v1\"/>".repeat(200));
        let root = dir("favicon-compression", &[("favicon.svg", &svg)]);
        let assets = Arc::new(Assets::load(&root, "/assets").unwrap());
        let app = crate::Router::from(favicon(Some(&assets), false));
        let request = |tag: Option<HeaderValue>| {
            let mut req = Request::get(FAVICON_PATH).header(header::ACCEPT_ENCODING, "gzip, deflate");
            if let Some(tag) = tag {
                req = req.header(header::IF_NONE_MATCH, tag);
            }
            let (app, req) = (app.clone(), req.body(Body::empty()).unwrap());
            async move {
                let coding = crate::compress::negotiate(req.headers());
                let res = app.oneshot(req).await?;
                Ok::<_, std::convert::Infallible>(crate::compress::finish(res, coding, None, None))
            }
        };
        let cold = request(None).await.unwrap();
        assert_eq!(cold.status(), StatusCode::OK);
        assert_eq!(cold.headers()[header::CONTENT_ENCODING], "gzip");
        let tag = cold.headers()[header::ETAG].clone();
        assert!(tag.to_str().unwrap().starts_with("W/\""));
        assets.files["favicon.svg"].body.wait();
        let again = request(Some(tag.clone())).await.unwrap();
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(again.headers()[header::ETAG], tag);
        assert_eq!(again.headers()[header::VARY], "accept-encoding");
        assert!(crate::body::to_bytes(again.into_body(), usize::MAX).await.unwrap().is_empty());
        let warm = request(None).await.unwrap();
        assert_eq!(warm.status(), StatusCode::OK);
        assert_eq!(warm.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(warm.headers()[header::ETAG], tag);
        let changed = request(Some(HeaderValue::from_static("W/\"another-icon\""))).await.unwrap();
        assert_eq!(changed.status(), StatusCode::OK);
    }

    const SCRIPT: Component = Component {
        name: "XY",
        script: Some(crate::Script {
            name: "x_y",
            file: "x_y.js",
            source: "export function f() {}",
            handlers: &["f"],
            events: &[],
            imports: &[],
            #[cfg(feature = "types")]
            types: &[],
        }),
        style: None,
        event: None,
        view: None,
        anchor: &0,
    };

    const fn styled(name: &'static str, prefix: &'static str, css: &'static str) -> Component {
        Component {
            name,
            script: None,
            style: Some(crate::Style { name: prefix, file: "x.css", css, classes: &[], media: &[], breakpoints: &[] }),
            event: None,
            view: None,
            anchor: &0,
        }
    }

    #[test]
    fn a_name_from_data_is_found_only_when_the_directory_has_it() {
        let files = vec![("cards/item-1.svg".to_string(), Bytes::from_static(b"<svg/>"))];
        let mut assets = Assets::build_with(files, &[], &[], "/assets").unwrap();
        let url = assets.find("cards/item-1.svg").expect("there").to_string();
        assert_eq!(url, format!("{}cards/item-1.svg", assets.prefix()));
        assert!(assets.find("cards/item-2.svg").is_none());
        assets.owner = Some("shop::Static");
        let file = Asset::__embedded(&"shop::Static", "cards/item-1.svg");
        assert_eq!(assets.asset(file).to_string(), url);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "is a file of admin::Static")]
    fn another_apps_file_is_found_in_debug_builds() {
        let files = vec![("style.css".to_string(), Bytes::from_static(b"a{}"))];
        let mut assets = Assets::build_with(files, &[], &[], "/assets").unwrap();
        assets.owner = Some("shop::Static");
        let _ = assets.asset(Asset::__embedded(&"admin::Static", "style.css"));
    }

    #[test]
    fn scripts_are_files_of_the_same_version() {
        let root = dir("scripts", &[("style.css", "a{}")]);
        let plain = Assets::load(&root, "/assets").unwrap();
        let with = Assets::build(Some(&root), &[SCRIPT], "/assets").unwrap();
        assert!(with.has_script("x_y") && with.contains("scripts/x_y.js") && !plain.has_script("x_y"));
        assert_ne!(plain.version(), with.version(), "a script change is a new version");
        let only = Assets::build(None, &[SCRIPT], "/assets").unwrap();
        assert!(only.has_script("x_y"), "an app needs no static directory for its scripts");
        assert!(
            only.stylesheet().is_none() && only.events().is_none(),
            "no stylesheet or events without components that have them"
        );
        let clash = dir("clash", &[("scripts/x_y.js", "export default 1")]);
        let error = Assets::build(Some(&clash), &[SCRIPT], "/assets").err().expect("one name, two scripts");
        assert!(error.to_string().contains("two scripts named x_y"), "{error}");
    }

    /// `corten/keys` is served when a listed script imports it, mapped and preloaded with that
    /// script; nothing else brings it, so a static script that imports it alone, or a static file
    /// of its name, is an error when the app starts.
    #[test]
    fn corten_keys_is_served_only_for_a_listed_script_that_imports_it() {
        const fn script(name: &'static str, imports: &'static [&'static str]) -> Component {
            Component {
                name,
                script: Some(crate::Script {
                    name,
                    file: name,
                    source: name,
                    handlers: &[],
                    events: &[],
                    imports,
                    #[cfg(feature = "types")]
                    types: &[],
                }),
                style: None,
                event: None,
                view: None,
                anchor: &0,
            }
        }
        const KEYED: Component = script("keyed", &[crate::script::KEYS_MODULE]);
        const PLAIN: Component = script("plain", &[]);
        let assets = Assets::build(None, &[KEYED, PLAIN], "/assets").unwrap();
        let dir = &assets.scripts_dir;
        assert_eq!(assets.keys(), Some(format!("{dir}corten-keys.js")));
        assert!(assets
            .module("keyed")
            .unwrap()
            .0
            .ends_with(&format!(r#"<link rel="modulepreload" href="{dir}corten-keys.js">"#)));
        assert!(!assets.module("plain").unwrap().0.contains("corten-keys"));
        assert_eq!(Assets::build(None, &[PLAIN], "/assets").unwrap().keys(), None);
        let importer = vec![("scripts/app.js".to_string(), Bytes::from_static(b"import { shortcut } from \"corten/keys\";"))];
        let error = Assets::build_with(importer, &[PLAIN], &[], "/assets").err().expect("nothing serves corten/keys");
        assert!(error.to_string().contains("scripts/app.js imports corten/keys"), "{error}");
        let taken = vec![("scripts/corten-keys.js".to_string(), Bytes::from_static(b"export const shortcut = 1;"))];
        let error = Assets::build_with(taken, &[PLAIN], &[], "/assets").err().expect("the name is Corten's");
        assert!(error.to_string().contains("Corten's keys module"), "{error}");
    }

    /// `corten/read` is served the same way.
    #[test]
    fn corten_read_is_served_only_for_a_listed_script_that_imports_it() {
        const fn script(name: &'static str, imports: &'static [&'static str]) -> Component {
            Component {
                name,
                script: Some(crate::Script {
                    name,
                    file: name,
                    source: name,
                    handlers: &[],
                    events: &[],
                    imports,
                    #[cfg(feature = "types")]
                    types: &[],
                }),
                style: None,
                event: None,
                view: None,
                anchor: &0,
            }
        }
        const READER: Component = script("reader", &[crate::script::READ_MODULE]);
        const PLAIN: Component = script("plain", &[]);
        let assets = Assets::build(None, &[READER, PLAIN], "/assets").unwrap();
        let dir = &assets.scripts_dir;
        assert!(assets.files.contains_key("scripts/corten-read.js"));
        assert_eq!(assets.keys(), None, "keys only when imported");
        assert!(assets
            .module("reader")
            .unwrap()
            .0
            .ends_with(&format!(r#"<link rel="modulepreload" href="{dir}corten-read.js">"#)));
        assert!(!assets.module("plain").unwrap().0.contains("corten-read"));
        assert!(!Assets::build(None, &[PLAIN], "/assets").unwrap().files.contains_key("scripts/corten-read.js"));
        let importer = vec![("scripts/app.js".to_string(), Bytes::from_static(b"import { read } from 'corten/read';"))];
        let error = Assets::build_with(importer, &[PLAIN], &[], "/assets").err().expect("nothing serves corten/read");
        assert!(error.to_string().contains("scripts/app.js imports corten/read"), "{error}");
        // A static helper that names it only in a comment (a JSDoc `@import` of its types) imports
        // nothing, and the app starts; one that imports it after a comment, or after a string with
        // `//` or `/*` in it, does not.
        let typed = vec![(
            "scripts/helper.js".to_string(),
            Bytes::from_static(b"/** @import { ScreenUrl } from \"corten/read\" */\n// import(\"corten/read\")\n/* 'corten/read' */ export const x = 1;\n"),
        )];
        assert!(Assets::build_with(typed, &[PLAIN], &[], "/assets").is_ok(), "a JSDoc import types the helper only");
        for source in [
            &b"/** @import { ScreenUrl } from \"corten/read\" */\nimport { read } from \"corten/read\";"[..],
            b"const u = \"https://a/*b\"; const r = import(`corten/read`); // c",
            b"const g = 'src/**/*.js'; import('corten/read');",
        ] {
            let helper = vec![("scripts/helper.js".to_string(), Bytes::copy_from_slice(source))];
            let error = Assets::build_with(helper, &[PLAIN], &[], "/assets").err().expect("an import in code is one");
            assert!(error.to_string().contains("scripts/helper.js imports corten/read"), "{error}");
        }
        let taken = vec![("scripts/corten-read.js".to_string(), Bytes::from_static(b"export const read = 1;"))];
        let error = Assets::build_with(taken, &[PLAIN], &[], "/assets").err().expect("the name is Corten's");
        assert!(error.to_string().contains("Corten's read module"), "{error}");
    }

    /// Every script Corten serves imports its modules by URL, so a page needs no import map: the
    /// runtime at its versioned URL, the rest relative to the script (their URLs carry the version
    /// these files make). Names in comments, other strings and regular expressions stay as written.
    #[test]
    fn served_scripts_import_corten_s_modules_by_url() {
        const READER: Component = Component {
            name: "reader",
            script: Some(crate::Script {
                name: "reader",
                file: "reader",
                source: "import { keep } from \"corten\";\nimport { read } from 'corten/read';\n\
                          // import \"corten\"\nconst a = \"corten\", r = /from \"corten\"/;\nexport function go() { return import(`corten/read`); }\n",
                handlers: &[],
                events: &[],
                imports: &[crate::script::READ_MODULE],
                #[cfg(feature = "types")]
                types: &[],
            }),
            style: None,
            event: None,
            view: None,
            anchor: &0,
        };
        let helper =
            ("scripts/lib/helper.js".to_string(), Bytes::from_static(b"import{keep as k}from\"corten\";export const x=k;"));
        // A module of the static directory's own, outside scripts/ (card-market's app.js).
        let app = (
            "app.js".to_string(),
            Bytes::from_static(
                b"import { ready } from \"corten\";\nimport \"corten/events\";\nimport { read } from \"corten/read\";\n",
            ),
        );
        let module = ("lib/x.mjs".to_string(), Bytes::from_static(b"export { patch } from 'corten';"));
        let text = ("notes.txt".to_string(), Bytes::from_static(b"import \"corten\";"));
        // Two levels down, the views are two up (an app with a view serves them).
        const ROW: Component = Component {
            name: "Row",
            script: None,
            style: None,
            event: None,
            view: Some(crate::script::ViewDef { class: "Row", js: "export class Row {}\n", ts: "" }),
            anchor: &0,
        };
        let rows = ("scripts/lib/rows.js".to_string(), Bytes::from_static(b"import { Row } from \"corten/views\";\n"));
        let assets = Assets::build_with(vec![helper, app, module, text, rows], &[READER, ROW], &[], "/assets").unwrap();
        let body = |path: &str| {
            #[cfg(feature = "compress-rust")]
            let body = assets.files[path].body.identity();
            #[cfg(not(feature = "compress-rust"))]
            let body = &assets.files[path].body;
            String::from_utf8(body.to_vec()).unwrap()
        };
        let runtime = crate::runtime_path();
        let footer = crate::script::served("reader", "").replacen('\n', "", 1);
        assert_eq!(
            body("scripts/reader.js"),
            format!(
                "import {{ keep }} from \"{runtime}\";\nimport {{ read }} from '../scripts/corten-read.js';\n\
                 // import \"corten\"\nconst a = \"corten\", r = /from \"corten\"/;\nexport function go() {{ return import(`../scripts/corten-read.js`); }}\n{}",
                footer.replace("import \"corten\";", &format!("import \"{runtime}\";"))
            )
        );
        assert_eq!(body("scripts/lib/helper.js"), format!("import{{keep as k}}from\"{runtime}\";export const x=k;"));
        assert_eq!(body("scripts/lib/rows.js"), format!("import {{ Row }} from \"../../{VIEWS}\";\n"));
        // At the top of the directory, `./`: a bare `events.js` is no URL to the browser.
        assert_eq!(
            body("app.js"),
            format!("import {{ ready }} from \"{runtime}\";\nimport \"./{EVENTS}\";\nimport {{ read }} from \"./scripts/corten-read.js\";\n")
        );
        assert_eq!(body("lib/x.mjs"), format!("export {{ patch }} from '{runtime}';"));
        // Only modules are linked.
        assert_eq!(body("notes.txt"), "import \"corten\";");
        // Each module again under corten-handlers/, linked to the handlers runtime; its relative
        // links resolve there too. A page that loads that runtime takes its tags from there, and
        // a service worker does not precache them.
        let handlers = crate::handlers_path();
        assert_eq!(
            body(&format!("{HANDLERS_DIR}scripts/lib/helper.js")),
            format!("import{{keep as k}}from\"{handlers}\";export const x=k;")
        );
        assert_eq!(
            body(&format!("{HANDLERS_DIR}app.js")),
            format!("import {{ ready }} from \"{handlers}\";\nimport \"./{EVENTS}\";\nimport {{ read }} from \"./scripts/corten-read.js\";\n")
        );
        assert!(body(&format!("{HANDLERS_DIR}scripts/reader.js")).contains("from '../scripts/corten-read.js'"));
        assert!(!assets.files.contains_key(&format!("{HANDLERS_DIR}notes.txt")));
        let dir = assets.handlers_scripts_dir();
        assert_eq!(dir, format!("{}{HANDLERS_DIR}scripts/", assets.prefix));
        let (tag, ..) = assets.module_for("reader", crate::script::Runtime::Handlers).unwrap();
        assert!(tag.starts_with(&format!(r#"<script type="module" src="{dir}reader.js">"#)), "{tag}");
        assert!(tag.ends_with(&format!(r#"<link rel="modulepreload" href="{dir}corten-read.js">"#)), "{tag}");
        assert!(assets.urls().all(|url| !url.contains(HANDLERS_DIR)));
        let clash = Assets::build_with(vec![(format!("{HANDLERS_DIR}x.js"), Bytes::from_static(b""))], &[], &[], "/assets");
        assert!(clash.err().expect("the directory is Corten's").to_string().contains(HANDLERS_DIR));
    }

    /// `corten/views` is mapped only for an app with a view, though `tsc` sees `rows()` and
    /// `view()` declared for every app: a script of an app without one that imports it is an
    /// error when the app starts, not in the browser.
    #[test]
    fn corten_views_imported_by_an_app_without_a_view_is_refused() {
        const PLAIN: Component = Component {
            name: "plain",
            script: Some(crate::Script {
                name: "plain",
                file: "plain",
                source: "",
                handlers: &[],
                events: &[],
                imports: &[],
                #[cfg(feature = "types")]
                types: &[],
            }),
            style: None,
            event: None,
            view: None,
            anchor: &0,
        };
        const VIEWING: Component = Component {
            name: "viewing",
            script: Some(crate::Script {
                name: "viewing",
                file: "viewing",
                source: "import { view } from \"corten/views\";",
                handlers: &[],
                events: &[],
                imports: &[],
                #[cfg(feature = "types")]
                types: &[],
            }),
            style: None,
            event: None,
            view: None,
            anchor: &0,
        };
        let error = Assets::build(None, &[VIEWING], "/assets").err().expect("nothing serves corten/views");
        assert!(error.to_string().contains("scripts/viewing.js imports corten/views"), "{error}");
        let importer = vec![("scripts/helper.js".to_string(), Bytes::from_static(b"import { rows } from \"corten/views\";"))];
        let error = Assets::build_with(importer, &[PLAIN], &[], "/assets").err().expect("nothing serves corten/views");
        assert!(error.to_string().contains("scripts/helper.js imports corten/views"), "{error}");
        assert!(Assets::build(None, &[PLAIN], "/assets").is_ok());
    }
    /// A script that imports another of its directory has it preloaded with it, and its imports
    /// in turn; a page that loads the importer fetches them at once, not once it has arrived.
    #[test]
    fn a_scripts_imports_are_preloaded_with_it() {
        const fn script(name: &'static str, imports: &'static [&'static str]) -> Component {
            Component {
                name,
                script: Some(crate::Script {
                    name,
                    file: name,
                    source: name,
                    handlers: &[],
                    events: &[],
                    imports,
                    #[cfg(feature = "types")]
                    types: &[],
                }),
                style: None,
                event: None,
                view: None,
                anchor: &0,
            }
        }
        const ENTRY: Component = script("entry", &["stripe"]);
        const STRIPE: Component = script("stripe", &["theme", "entry"]);
        const THEME: Component = script("theme", &[]);
        let assets = Assets::build(None, &[ENTRY, STRIPE, THEME], "/assets").unwrap();
        let (tag, ..) = assets.module("entry").unwrap();
        let dir = &assets.scripts_dir;
        assert_eq!(
            tag,
            format!(
                r#"<script type="module" src="{dir}entry.js"></script><link rel="modulepreload" href="{dir}stripe.js"><link rel="modulepreload" href="{dir}theme.js">"#
            )
        );
        assert_eq!(assets.module("theme").unwrap().0, format!(r#"<script type="module" src="{dir}theme.js"></script>"#));
        let error = Assets::build(None, &[ENTRY], "/assets").err().expect("stripe is not listed");
        assert!(error.to_string().contains("scripts/entry.js imports ./stripe.js"), "{error}");
        // A plain script of the static directory is served too, so it may be imported.
        let files = vec![("scripts/stripe.js".to_string(), Bytes::from_static(b"export const a = 1;"))];
        let assets = Assets::build_with(files, &[ENTRY], &[], "/assets").unwrap();
        assert!(assets.module("entry").unwrap().0.ends_with("stripe.js\">"));
        assert!(!assets.module("entry").unwrap().2, "nothing imports the views");
        // One that imports the views (of an app with one) makes the listed module's pages preload
        // them, though the crate never read it.
        const ROW: Component = Component {
            name: "Row",
            script: None,
            style: None,
            event: None,
            view: Some(crate::script::ViewDef { class: "Row", js: "export class Row {}\n", ts: "" }),
            anchor: &0,
        };
        let files = vec![("scripts/stripe.js".to_string(), Bytes::from_static(b"import { list } from 'corten/views';"))];
        let assets = Assets::build_with(files, &[ENTRY, ROW], &[], "/assets").unwrap();
        assert!(assets.module("entry").unwrap().2 && assets.swap_imports("entry").unwrap().2);
        // A module that imports one that uses the typed events has them preloaded too.
        const SAVED: Component = Component {
            name: "Saved",
            script: None,
            style: None,
            event: Some(crate::script::EventDef { class: "Saved", name: "saved", fields: &[] }),
            view: None,
            anchor: &0,
        };
        const EMITS: Component = Component {
            name: "emits",
            script: Some(crate::Script {
                name: "emits",
                file: "emits.js",
                source: "",
                handlers: &[],
                events: &[SAVED],
                imports: &[],
                #[cfg(feature = "types")]
                types: &[],
            }),
            style: None,
            event: None,
            view: None,
            anchor: &0,
        };
        const USES: Component = script("uses", &["emits"]);
        let assets = Assets::build(None, &[USES, EMITS], "/assets").unwrap();
        assert!(assets.module("uses").unwrap().1, "the events come with the import");
    }

    #[test]
    fn typed_events_are_one_module_of_classes() {
        const TOGGLED: Component = Component {
            name: "RowToggled",
            script: None,
            style: None,
            event: Some(crate::script::EventDef { class: "RowToggled", name: "row-toggled", fields: &[] }),
            view: None,
            anchor: &0,
        };
        let assets = Assets::build(None, &[TOGGLED], "/assets").unwrap();
        assert_eq!(assets.events(), Some(assets.url(EVENTS)));
        let File { hash, .. } = &assets.files[EVENTS];
        assert_ne!(*hash, 0);
        // A script that imports the event brings it: the app lists only the script's component,
        // and listing the event as well changes nothing.
        const GRID: Component = Component {
            name: "Grid",
            script: Some(crate::Script {
                name: "grid",
                file: "grid.js",
                source: "import { RowToggled } from \"corten/events\";\nexport function f() {}",
                handlers: &["f"],
                events: &[TOGGLED],
                imports: &[],
                #[cfg(feature = "types")]
                types: &[],
            }),
            style: None,
            event: None,
            view: None,
            anchor: &0,
        };
        let carried = Assets::build(None, &[GRID], "/assets").unwrap();
        assert_eq!(carried.events(), Some(carried.url(EVENTS)));
        let module = |a: &Assets| {
            #[cfg(feature = "compress-rust")]
            let body = a.files[EVENTS].body.identity();
            #[cfg(not(feature = "compress-rust"))]
            let body = &a.files[EVENTS].body;
            String::from_utf8(body.to_vec()).unwrap()
        };
        assert!(module(&carried).contains("export const RowToggled = event(\"row-toggled\");"), "{}", module(&carried));
        let both = Assets::build(None, &[GRID, TOGGLED], "/assets").unwrap();
        assert_eq!(module(&both), module(&carried));
        // Another event of the same class (an app's own, beside a library's) is an error, not merged.
        const OTHER: Component = Component {
            event: Some(crate::script::EventDef { class: "RowToggled", name: "ui-row-toggled", fields: &[] }),
            ..TOGGLED
        };
        let error = Assets::build(None, &[GRID, OTHER], "/assets").err().expect("two RowToggled");
        assert!(error.to_string().contains("two events are RowToggled"), "{error}");
    }

    #[test]
    fn views_are_one_module_and_one_name_is_one_view() {
        const fn view(js: &'static str) -> Component {
            Component {
                name: "Row",
                script: None,
                style: None,
                event: None,
                view: Some(crate::script::ViewDef { class: "Row", js, ts: "" }),
                anchor: &0,
            }
        }
        const ROW: Component = view("export class Row {}\n");
        let assets = Assets::build(None, &[ROW, ROW], "/assets").unwrap();
        assert_eq!(assets.views(), Some(assets.url(VIEWS)));
        let module = crate::script::views_module(&[ROW, ROW]).unwrap().unwrap();
        assert_eq!(module.matches("export class Row").count(), 1, "listed twice, served once");
        assert!(module.starts_with("// The app's views"), "with the helpers the classes use");
        assert!(
            module.contains("const{checked,rows,text,value,view}=") && module.contains("export { rows, view };"),
            "and rows() and view()"
        );
        let error = Assets::build(None, &[ROW, view("export class Row { other() {} }\n")], "/assets").err().expect("two Rows");
        assert!(error.to_string().contains("two views named Row"), "{error}");
        assert!(Assets::build(None, &[SCRIPT], "/assets").unwrap().views().is_none());
    }

    #[tokio::test]
    async fn component_stylesheets_are_one_file_in_the_order_listed() {
        // (Below: a component's @media rule names a breakpoint of the token file.)
        const CSS: &str = "@media not (--sm){.card__a{gap:0}}@media (--md) and (hover){.card__a{gap:1px}}";
        let media: &'static [(usize, &'static str)] =
            Box::leak(Box::new([(CSS.find("(--sm)").unwrap(), "sm"), (CSS.find("(--md)").unwrap(), "md")]));
        let theme = |breakpoints: &'static [(&'static str, &'static str)]| Component {
            style: Some(crate::Style { breakpoints, ..styled("tokens.json", "tokens.json", ":root{--x:1}").style.unwrap() }),
            ..styled("tokens.json", "tokens.json", "")
        };
        let wide = Component {
            style: Some(crate::Style { media, ..styled("Card", "card", CSS).style.unwrap() }),
            ..styled("Card", "card", CSS)
        };
        let assets = Arc::new(Assets::build(None, &[theme(&[("sm", "40rem"), ("md", "48rem")]), wide], "/assets").unwrap());
        let url = assets.stylesheet().expect("a stylesheet").to_string();
        let res =
            crate::Router::from(assets.routes()).oneshot(http::Request::get(url).body(Body::empty()).unwrap()).await.unwrap();
        let body = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            format!("{HIDDEN_RULE}:root{{--x:1}}\n@media not (min-width:40rem){{.card__a{{gap:0}}}}@media (min-width:48rem) and (hover){{.card__a{{gap:1px}}}}").as_bytes(),
            "each breakpoint is the width its md: utilities use"
        );
        let error = |components: &[Component]| Assets::build(None, components, "/assets").err().expect("an error").to_string();
        let missing = error(&[theme(&[("md", "48rem")]), wide]);
        assert!(
            missing.contains(
                "x.css (Card) names the breakpoint --sm in an @media rule, and the token files in App::components make md (48rem): add sm to $extensions.\"run.corten\".breakpoints in one of them, as a width none of them has (smallest first), or as the name of one it makes in braces (\"sm\": \"{md}\"), which one at a width it already has must be; or name one they make"
            ),
            "{missing}"
        );
        assert!(error(&[wide]).ends_with(
            "no token file in App::components makes one: add a token file that makes sm ($extensions.\"run.corten\".breakpoints)"
        ));
        // One that names another is not offered: naming it would make a chain.
        let aliased = error(&[theme(&[("md", "48rem"), ("phone", "48rem")]), wide]);
        assert!(aliased.contains("make md (48rem): add sm"), "{aliased}");
        let narrow = |breakpoints| Component {
            style: Some(crate::Style { file: "app.tokens.json", ..theme(breakpoints).style.unwrap() }),
            ..theme(breakpoints)
        };
        let plain = styled("Plain", "plain", ".plain__a{}");
        assert!(
            Assets::build(None, &[theme(&[("sm", "40rem")]), narrow(&[("sm", "36rem")]), plain], "/assets").is_ok(),
            "two widths for a name no component names start"
        );
        let two = error(&[theme(&[("sm", "40rem"), ("md", "48rem")]), narrow(&[("sm", "36rem")]), wide]);
        assert!(
            Assets::build(None, &[theme(&[("sm", "40rem"), ("md", "48rem")]), narrow(&[("sm", "40.0rem")]), wide], "/assets")
                .is_ok(),
            "40rem and 40.0rem are one width"
        );
        assert!(
            super::same_width("2.5em", "2.50em") && !super::same_width("40em", "40rem") && !super::same_width("640px", "40rem")
        );
        assert!(super::same_width("4e1rem", "40rem") && super::same_width("4e1em", "40em"), "an exponent is part of the number");
        assert!(
            two.contains("x.css (Card) names the breakpoint --sm in an @media rule, and the token files in App::components give it different widths (x.css 40rem, app.tokens.json 36rem)"),
            "{two}"
        );
        let area =
            Assets::build_with(Vec::new(), &[theme(&[("sm", "40rem"), ("md", "48rem")])], &[("/admin", &[wide])], "/assets")
                .unwrap();
        let admin = area.url("sections/admin.css");
        let res = crate::Router::from(Arc::new(area).routes())
            .oneshot(http::Request::get(admin).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let body = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            b"@media not (min-width:40rem){.card__a{gap:0}}@media (min-width:48rem) and (hover){.card__a{gap:1px}}",
            "an area's stylesheet has the widths too"
        );

        let tokens = styled("tokens.json", "tokens.json", ":root{--x:1}");
        let card = styled("Card", "card", ".card__a{color:red}");
        let assets = Arc::new(Assets::build(None, &[tokens, card, SCRIPT, card], "/assets").unwrap());
        let url = assets.stylesheet().expect("a stylesheet").to_string();
        assert_eq!(url, assets.url(STYLESHEET));
        let app = crate::Router::from(assets.routes());
        let res = app.oneshot(http::Request::get(url).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.headers()["content-type"], "text/css; charset=utf-8");
        let body = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            format!("{HIDDEN_RULE}:root{{--x:1}}\n.card__a{{color:red}}").as_bytes(),
            "listed twice, joined once"
        );
        let other = Assets::build(None, &[tokens, styled("Card", "card", ".card__a{color:blue}")], "/assets").unwrap();
        assert_ne!(
            other.version(),
            Assets::build(None, &[tokens, card], "/assets").unwrap().version(),
            "a style change is a new version"
        );
        let error = Assets::build(None, &[card, styled("admin::Card", "card", ".card__b{}")], "/assets")
            .err()
            .expect("one prefix, two components");
        assert!(error.to_string().contains("both style .card__*"), "{error}");
    }

    #[crate::component(css)]
    fn BreakpointRewrite() -> impl crate::style::ClassList {
        A
    }

    #[tokio::test]
    async fn asset_emission_resolves_breakpoints_before_and_after_a_length_changing_rewrite() {
        use crate::style::ClassList;
        let mut classes = String::new();
        BreakpointRewrite {}.write_classes(&mut classes);
        assert_eq!(classes, "breakpoint-rewrite__a ");
        let tokens = styled("tokens.json", "tokens.json", ":root{--x:1}");
        let tokens = Component {
            style: Some(crate::Style { breakpoints: &[("sm", "40rem"), ("md", "48rem")], ..tokens.style.unwrap() }),
            ..tokens
        };
        let assets = Arc::new(Assets::build(None, &[tokens, BreakpointRewrite], "/assets").unwrap());
        let request = Request::get(assets.stylesheet().unwrap()).body(Body::empty()).unwrap();
        let response = crate::Router::from(assets.routes()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = http_body_util::BodyExt::collect(response.into_body()).await.unwrap().to_bytes();
        let expected = concat!(
            "@media (min-width:40rem){.breakpoint-rewrite__a{color:red}}",
            "@position-try --breakpoint-rewrite__above{top:0}",
            ".breakpoint-rewrite__a{position-try:--breakpoint-rewrite__above}",
            "@media not (min-width:48rem){.breakpoint-rewrite__a{color:blue}}",
        );
        assert_eq!(&body[..], format!("{HIDDEN_RULE}:root{{--x:1}}\n{expected}").as_bytes());
    }

    #[test]
    fn a_stylesheet_reads_only_the_custom_properties_its_pages_declare() {
        let tokens = styled("tokens.json", "tokens.json", ":root{--ink:#111;--space-1:4px}");
        let card = styled("Card", "card", ".card__a{color:var(--ink);padding:var(--space-1)}");
        assert!(Assets::build(None, &[tokens, card], "/assets").is_ok());
        let typo = styled("Card", "card", ".card__a{color:var(--color-primary-contrast);margin:var(--gap, 0)}");
        let error = Assets::build(None, &[tokens, typo], "/assets").err().expect("an undeclared property").to_string();
        assert!(error.contains("x.css (Card) reads var(--color-primary-contrast), which no stylesheet declares"), "{error}");
        assert!(!error.contains("--gap"), "a fallback is enough: {error}");
        let root = dir("declared", &[("style.css", ":root {\n  --color-primary-contrast: white;\n}")]);
        assert!(Assets::build(Some(&root), &[tokens, typo], "/assets").is_ok(), "a static .css file declares them too");

        // An area's component reads what its pages declare, the areas around it included.
        let admin = styled("Admin", "admin", ".admin__a{--admin-ink:red}");
        let report = styled("Report", "report", ".report__a{color:var(--admin-ink)}");
        let nested: &[(&str, &[Component])] = &[("/admin", &[admin]), ("/admin/reports", &[report])];
        assert!(Assets::build_with(Vec::new(), &[tokens], nested, "/assets").is_ok());
        let apart: &[(&str, &[Component])] = &[("/admin", &[admin]), ("/reports", &[report])];
        let error =
            Assets::build_with(Vec::new(), &[tokens], apart, "/assets").err().expect("declared on other pages").to_string();
        assert!(
            error.contains("x.css (Report) reads var(--admin-ink), which no stylesheet on the pages of /reports declares"),
            "{error}"
        );
        let shared: &[(&str, &[Component])] =
            &[("/admin", &[admin]), ("/admin/reports", &[report]), ("/reports", &[admin, report])];
        Assets::build_with(Vec::new(), &[tokens], shared, "/assets").unwrap();
        let error = Assets::build_with(Vec::new(), &[tokens, report], &[("/admin", &[admin])], "/assets")
            .err()
            .expect("an area's")
            .to_string();
        assert!(error.contains("x.css (Report) reads var(--admin-ink), which no stylesheet declares"), "{error}");
    }

    #[test]
    fn a_static_stylesheet_decodes_one_leading_utf8_bom() {
        let card = styled("Card", "card", ".card__a{color:var(--bom)}");
        let rule = "@property --bom { syntax: '<color>'; inherits: false; initial-value: red }";
        let root = dir("css-bom", &[("style.css", &format!("\u{feff}{rule}"))]);
        Assets::build(Some(&root), &[card], "/assets").unwrap();
        let root = dir("css-two-boms", &[("style.css", &format!("\u{feff}\u{feff}{rule}"))]);
        let error = Assets::build(Some(&root), &[card], "/assets").err().expect("only one BOM is stripped");
        assert!(error.to_string().contains("reads var(--bom), which no stylesheet declares"), "{error}");
    }

    #[tokio::test]
    async fn a_section_has_a_stylesheet_of_its_own() {
        let tokens = styled("tokens.json", "tokens.json", ":root{--x:1}");
        let card = styled("Card", "card", ".card__a{color:red}");
        let chart = styled("Chart", "chart", ".chart__a{}");
        let table = styled("Table", "table", ".table__a{}");
        let sections: &[(&str, &[Component])] =
            &[("/admin", &[chart, SCRIPT, chart]), ("/admin/reports", &[table]), ("/scripts-only", &[SCRIPT])];
        let assets = Arc::new(Assets::build_with(Vec::new(), &[tokens, card], sections, "/assets").unwrap());
        assert!(assets.has_script("x_y"), "a section's scripts are served like the rest");
        let urls: Vec<_> = assets.section_stylesheets().iter().map(|s| (s.prefixes.join(" "), s.href.clone())).collect();
        assert_eq!(
            urls,
            [
                ("/admin".to_string(), assets.url("sections/admin.css")),
                ("/admin/reports".to_string(), assets.url("sections/admin/reports.css"))
            ],
            "a section without stylesheets has no file"
        );
        let app = crate::Router::from(assets.routes());
        let body = |url: String| {
            let app = app.clone();
            async move {
                let res = app.oneshot(Request::get(url).body(Body::empty()).unwrap()).await.unwrap();
                http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes()
            }
        };
        assert_eq!(
            &body(assets.url(STYLESHEET)).await[..],
            format!("{HIDDEN_RULE}:root{{--x:1}}\n.card__a{{color:red}}").as_bytes(),
            "not the sections' rules"
        );
        assert_eq!(&body(assets.url("sections/admin.css")).await[..], b".chart__a{}", "listed twice, joined once");
        let only_areas = Arc::new(Assets::build_with(Vec::new(), &[SCRIPT], &[("/admin", &[chart])], "/assets").unwrap());
        assert!(only_areas.stylesheet().is_none(), "no components.css without a stylesheet in it");
        let res = crate::Router::from(only_areas.routes())
            .oneshot(Request::get(only_areas.url("sections/admin.css")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let only = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
        assert_eq!(&only[..], format!("{HIDDEN_RULE}.chart__a{{}}").as_bytes(), "an area's file has the hidden rule then");
        assert_ne!(
            assets.version(),
            Assets::build_with(Vec::new(), &[tokens, card], &[("/admin", &[table])], "/assets").unwrap().version(),
            "a section's stylesheet is part of the version"
        );

        let error = |components: &[Component], sections: &[(&str, &[Component])]| {
            Assets::build_with(Vec::new(), components, sections, "/assets").err().expect("an error").to_string()
        };
        let twice = error(&[card], &[("/admin", &[card])]);
        assert!(twice.contains("Card is listed in App::components and in the area /admin"), "{twice}");
        let in_app_and_area = error(&[chart], &[("/admin", &[]), ("/shop", &[chart])]);
        assert!(in_app_and_area.contains("Chart is listed in App::components and in the area /shop"), "{in_app_and_area}");
        // tokens! names its stylesheet by the token file's path, as both name and file.
        let tokens = Component { style: Some(crate::Style { file: "tokens.json", ..tokens.style.unwrap() }), ..tokens };
        let global = error(&[], &[("/admin", &[tokens])]);
        assert!(global.contains("tokens.json styles every page"), "{global}");
        let prefix = error(&[card], &[("/admin", &[styled("admin::Card", "card", ".card__b{}")])]);
        assert!(prefix.contains("both style .card__*"), "{prefix}");
        let root = dir("section-clash", &[("sections/admin.css", "a{}")]);
        let file = Assets::build_with(read_dir(&root).unwrap(), &[], &[("/admin", &[chart])], "/assets")
            .err()
            .expect("taken")
            .to_string();
        assert!(file.contains("has a sections/admin.css"), "{file}");
    }

    #[tokio::test]
    async fn a_component_several_sections_list_is_in_a_file_they_share() {
        let page = styled("SearchPage", "search_page", ".search_page__a{}");
        let facet = styled("Facet", "facet", ".facet__a{}");
        let saved = styled("Saved", "saved", ".saved__a{}");
        let sections: &[(&str, &[Component])] =
            &[("/search", &[page, saved, facet]), ("/categories", &[facet, page]), ("/cart", &[])];
        let assets = Arc::new(Assets::build_with(Vec::new(), &[], sections, "/assets").unwrap());
        let files: Vec<_> =
            assets.section_stylesheets().iter().map(|s| (s.prefixes.join(" "), s.href.clone(), s.components.join(" "))).collect();
        assert_eq!(
            files,
            [
                ("/search".to_string(), assets.url("sections/search.css"), "Saved".to_string()),
                ("/search /categories".to_string(), assets.url("sections/search+categories.css"), "SearchPage Facet".to_string()),
            ]
        );
        let res = crate::Router::from(assets.routes())
            .oneshot(Request::get(assets.url("sections/search+categories.css")).body(Body::empty()).unwrap());
        let body = http_body_util::BodyExt::collect(res.await.unwrap().into_body()).await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            format!("{HIDDEN_RULE}.search_page__a{{}}\n.facet__a{{}}").as_bytes(),
            "each once, in the order listed, after the hidden rule (no components.css has it)"
        );
    }

    #[test]
    fn any_change_changes_the_version() {
        let a = Assets::load(dir("v1", &[("a.css", "x")]), "/assets").unwrap();
        let b = Assets::load(dir("v2", &[("a.css", "y")]), "/assets").unwrap();
        let c = Assets::load(dir("v3", &[("b.css", "x")]), "/assets").unwrap();
        assert_ne!(a.version(), b.version());
        assert_ne!(a.version(), c.version());
        assert_eq!(
            a.version(),
            Assets::load(dir("v1-again", &[("a.css", "x")]), "/assets").unwrap().version(),
            "same files, same version"
        );
    }
}
