//! A view's document as an MCP Apps host gets it ([`super::Ui::view`]): one HTML document that
//! holds everything it loads, since the host frames it on an origin of its own (a sandbox) where
//! nothing of the app's can be fetched and relative URLs are the sandbox's.
//!
//! The document is the app's `html!` document with, at its `<Corten />`, a
//! `<meta http-equiv="Content-Security-Policy">`, two `<meta>`s the bridge reads (the view's name
//! and the app's origin), one `<style>` (the listed components' stylesheets, joined as
//! `components.css` joins them, and the values the render wrote in `data-vars`) and one
//! `<script type="module">`: the view runtime (`js/embed.js`, the handlers runtime with
//! `corten/host`), the app's view classes when a script of the view imports `corten/views`, then
//! each script module the render used, in a function of its own. A module's imports of Corten's
//! modules become reads of what the script already holds and its exports go to the runtime by
//! name (`register`), so nothing is imported by URL. The policy allows those two elements by
//! their hashes and nothing else, whatever the host's own allows (the spec's default allows any
//! inline script).
//!
//! Whatever the document cannot hold is refused here, as the app starts, naming it: an origin
//! the agent surface would not take, what needs the app's server or the whole runtime, a module
//! it does not hold, a script form a function cannot hold, an element or attribute that loads
//! from a URL or styles inline, and text that would end an inline element early.

use std::borrow::Cow;

use crate::style::css_syntax::{decode, decoded_name, lexer, name_is, Kind};
use crate::{script::Found, Component, Script};

/// The view runtime, `js/embed.js` built by `scripts/build-js.mjs` as an expression, `__corten`.
const EMBED_JS: &str = include_str!("../../js/dist/embed.js");

/// `rows()` and the helpers the generated view classes call, as `corten/views` starts with them
/// (`js/view.js`, built as an expression whose names are its exports).
const VIEW_JS: &str = include_str!("../../js/dist/view.js");

/// What a script of the view may take from each of Corten's modules the document holds: the
/// handlers runtime's exports, and the bridge's. `corten/views` holds `rows`, `view` and the
/// listed views' classes.
const FROM_CORTEN: &[&str] = &["keep", "ready"];
const FROM_HOST: &[&str] = &["call", "context", "openLink", "shown"];

/// A view's document, with the parts it was made of, for tests and measurements.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Written {
    pub html: String,
    /// The document's own policy, as its `<meta>` has it.
    pub csp: String,
    /// The script modules it holds, in the order they run.
    pub modules: Vec<&'static str>,
    /// The stylesheet's length and the script's, and the runtime's and the views module's in it.
    pub css: usize,
    pub script: usize,
    pub runtime: usize,
    pub views: usize,
}

/// `document`, the view `name`'s, written whole: see the module's documentation. `components`
/// are the view's own, its token files among them: every stylesheet among them goes in, and every
/// script the render used must be one of theirs. `origin` is the app's own, which the view's
/// links are opened from (`ui/open-link`), read as every origin of the agent surface is
/// (`web_origin`) and written as that reading writes it.
pub(crate) fn document(
    name: &str,
    origin: &str,
    components: &[Component],
    document: &impl crate::Document,
) -> Result<Written, String> {
    let Some(origin) = super::web_origin(origin) else {
        return Err(format!(
            "the app's origin is https, a host and perhaps a non-zero port (http only on localhost or a loopback address), like https://cards.example, not {origin:?}"
        ));
    };
    let (((mut html, used), vars), at, drew) = crate::page::render_alone(|| {
        crate::style::collect_vars(|| crate::script::collect(|| crate::view::Render::to_html(document)))
    });
    // Without the doctype the browser draws the view in quirks mode, where the root is as tall as
    // the frame: the height the host sizes the frame from could grow but never shrink.
    if !html.trim_start().get(.."<!doctype html>".len()).is_some_and(|start| start.eq_ignore_ascii_case("<!doctype html>")) {
        return Err(
            "its document does not start with <!DOCTYPE html>, so a browser would draw it in quirks mode: start its html! with <!DOCTYPE html>"
                .into(),
        );
    }
    let Some(at) = at else {
        return Err(
            "its document has no <Corten />, where Corten writes the view's stylesheet and script: put one after its <title>"
                .into(),
        );
    };
    if let Some(what) = drew {
        return Err(format!(
            "it draws {what}, which only the whole runtime reads, from the app's server: a view's document holds the handlers runtime and reaches no server"
        ));
    }
    refuse_markup(&html)?;
    let mut css = crate::assets::inline_stylesheet(components).map_err(|e| e.to_string())?;
    css.push_str(&vars);
    let (script, modules, views) = script(components, &used)?;
    let css = inline_text("style", css)?;
    let script = inline_text("script", script)?;
    let csp = format!(
        "default-src 'none'; script-src {}; style-src {}; img-src data:; font-src data:; base-uri 'none'; \
         form-action 'none'; require-trusted-types-for 'script'; trusted-types corten",
        crate::security::hash_source(&script),
        crate::security::hash_source(&css)
    );
    let mut tags = String::with_capacity(css.len() + script.len() + csp.len() + 256);
    tags.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"");
    crate::view::escape_into(&csp, &mut tags);
    tags.push_str("\"><meta name=\"corten-app\" content=\"");
    crate::view::escape_into(name, &mut tags);
    tags.push_str("\"><meta name=\"corten-origin\" content=\"");
    crate::view::escape_into(&origin, &mut tags);
    tags.push_str("\"><style>");
    tags.push_str(&css);
    tags.push_str("</style><script type=\"module\">");
    tags.push_str(&script);
    tags.push_str("</script>");
    html.insert_str(at, &tags);
    Ok(Written { html, csp, modules, css: css.len(), script: script.len(), runtime: EMBED_JS.len(), views })
}

/// The text of the inline element `<{element}>` as the browser hashes it: the HTML parser reads
/// each `\r\n` and `\r` as `\n` before the policy's hash is checked (a component written with
/// Windows line ends would otherwise not run), and turns a NUL into U+FFFD, so one is refused.
/// Refused too when it would end early ([`ends_early`]).
pub(crate) fn inline_text(element: &str, text: String) -> Result<String, String> {
    if text.contains('\0') {
        return Err(format!("its {} holds a NUL character, which the HTML parser does not keep", what(element)));
    }
    let text = if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text };
    ends_early(element, &text)?;
    Ok(text)
}

fn what(element: &str) -> &'static str {
    if element == "style" {
        "stylesheet"
    } else {
        "script"
    }
}

/// Where a URL stands in CSS, which decides what it may be: the document's policy allows a
/// `data:` URL only as an image (`img-src`) or a font (`font-src`), and nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// An image a property draws: a `data:` URL.
    Image,
    /// A mask, an image or the document's own `<mask>`: a `data:` URL without a `#` (with one,
    /// it names an element of another document, which is not an image), or `#id`.
    Mask,
    /// A paint server, a filter, a clip path, a marker or a path, which names an element: the
    /// document's own (`#id`), since a `data:` URL there is a document, not an image.
    Reference,
    /// A font, in an `@font-face` rule's `src`: a `data:` URL.
    Font,
    /// Anywhere else (a custom property, whose value goes wherever a `var()` puts it, another
    /// property, an at-rule's prelude): nothing, since what it would load there is not known.
    Elsewhere,
}

/// The properties whose `url(..)` is an image.
const IMAGE_PROPERTIES: &[&str] = &[
    "background",
    "background-image",
    "border-image",
    "border-image-source",
    "content",
    "cursor",
    "list-style",
    "list-style-image",
    "mask-border",
    "mask-border-source",
    "shape-outside",
    "-webkit-border-image",
    "-webkit-mask-box-image",
    "-webkit-mask-box-image-source",
];

/// The properties whose `url(..)` is an image or the document's own `<mask>`.
const MASK_PROPERTIES: &[&str] = &["mask", "mask-image", "-webkit-mask", "-webkit-mask-image"];

/// The properties whose `url(..)` names an element: a paint server, a filter, a clip path, a
/// marker or a path.
const REFERENCE_PROPERTIES: &[&str] = &[
    "backdrop-filter",
    "clip-path",
    "fill",
    "filter",
    "marker",
    "marker-end",
    "marker-mid",
    "marker-start",
    "offset-path",
    "stroke",
    "-webkit-backdrop-filter",
    "-webkit-clip-path",
    "-webkit-filter",
];

impl Place {
    /// Where a URL in a declaration of `property`, or in the presentation attribute of that name,
    /// stands, in an `@font-face` rule or not.
    fn of(property: &str, font_face: bool) -> Self {
        let property = property.to_ascii_lowercase();
        let property = property.as_str();
        if font_face && property == "src" {
            Self::Font
        } else if IMAGE_PROPERTIES.contains(&property) {
            Self::Image
        } else if MASK_PROPERTIES.contains(&property) {
            Self::Mask
        } else if REFERENCE_PROPERTIES.contains(&property) {
            Self::Reference
        } else {
            Self::Elsewhere
        }
    }

    /// Whether `url` (its escapes read) may stand here.
    fn allows(self, url: &str) -> bool {
        match self {
            Self::Image | Self::Font => data_url(url),
            Self::Mask => fragment(url) || (data_url(url) && !url.contains('#')),
            Self::Reference => fragment(url),
            Self::Elsewhere => false,
        }
    }
}

/// What a view's CSS may load where, for the errors that refuse it.
pub(crate) const CSS_RULE: &str = "a view's document loads nothing from a URL, so in CSS an image (background, content, \
     cursor, list-style, border-image) or a font (@font-face src) is a data: URL, a paint server, filter, clip-path or \
     marker (fill, stroke) is a reference to the document's own element (url(#id)), a mask either (a data: URL \
     without a #), and anywhere else, as in a custom property, there is no url(..)";

/// What in a component's stylesheet (as written into the document) its policy would refuse: an
/// `@import`, or a URL in a `url(..)` or a `src(..)`, a string in an `image(..)` or the image of an
/// `image-set(..)` entry, that does not stand where it may ([`Place`]), by the declaration it is
/// in; a `src(..)` that does not hold a string, and an `image(..)` or `image-set(..)` image taken
/// from a `var()` or an `attr()`, are refused. What a comment or a string (`content: "url("`) says
/// is not read, and an escape is its character (`\75 rl(` is `url(`): the stylesheet is read as CSS
/// Syntax tokens, with the tokenizer `#[component(css)]` uses.
pub(crate) fn css_loads(css: &str) -> Option<String> {
    css_refused(css, None)
}

/// What in `value`, the value of a presentation attribute or a property whose URLs stand at
/// `place`, its policy would refuse, as [`css_loads`] reads it.
fn css_value_loads(place: Place, value: &str) -> Option<String> {
    css_refused(value, Some(place))
}

/// [`css_loads`] for a stylesheet (`fixed` is `None`: each URL stands where its declaration puts
/// it) or a value whose URLs all stand at `fixed`.
fn css_refused(css: &str, fixed: Option<Place>) -> Option<String> {
    let tokens: Vec<(Kind, usize, usize)> = lexer(css).filter(|token| !token.0.trivia()).collect();
    let text = |i: usize| tokens.get(i).map_or("", |&(_, start, end)| &css[start..end]);
    // A string token's value, its escapes read.
    let string = |kind: Kind, spelling: &str| {
        let end = spelling.len() - usize::from(kind == Kind::String { closed: true });
        decode(&spelling[1..end], true)
    };
    // Where the block each function or open bracket starts ends: at the close that brings the depth
    // back, whatever bracket it is, or past the last token. Found in one pass, so an `image(..)`'s
    // entries are read without rereading what it holds (from each of many nested ones, which
    // would take time in the square of the stylesheet's length).
    let mut ends = vec![tokens.len(); tokens.len()];
    let mut open = Vec::new();
    for (i, &(kind, ..)) in tokens.iter().enumerate() {
        match kind {
            Kind::Function | Kind::Open => open.push(i),
            Kind::Close => {
                if let Some(at) = open.pop() {
                    ends[at] = i;
                }
            }
            _ => {}
        }
    }
    // For each block the token is in, whether it is an `@font-face` rule's; whether the next one is.
    let (mut font_face, mut font_face_next) = (Vec::new(), false);
    let mut here = fixed.unwrap_or(Place::Elsewhere);
    for (i, &(kind, start, end)) in tokens.iter().enumerate() {
        let spelling = &css[start..end];
        if fixed.is_none() {
            match kind {
                Kind::AtKeyword => {
                    font_face_next = name_is(&spelling[1..], "font-face");
                    here = Place::Elsewhere;
                }
                Kind::Open if spelling == "{" => {
                    font_face.push(std::mem::take(&mut font_face_next));
                    here = Place::Elsewhere;
                }
                Kind::Close if spelling == "}" => {
                    font_face.pop();
                    here = Place::Elsewhere;
                }
                Kind::Semicolon => {
                    font_face_next = false;
                    here = Place::Elsewhere;
                }
                // A declaration's name, where one starts, then its `:`. A selector such as
                // `a:hover` reads as one until its `{`, and holds no URL.
                Kind::Ident if (i == 0 || matches!(text(i - 1), "{" | "}" | ";")) && text(i + 1) == ":" => {
                    here = Place::of(&decoded_name(spelling), font_face.last() == Some(&true));
                }
                _ => {}
            }
        }
        let function = || decoded_name(&spelling[..spelling.len() - 1]).to_ascii_lowercase();
        match kind {
            Kind::AtKeyword if name_is(&spelling[1..], "import") => return Some("an @import".into()),
            // An unquoted `url(..)`: one token, its name (which decodes to `url`, so it holds no
            // `(`), then the URL and perhaps its `)`.
            Kind::Url { closed } => {
                let open = spelling.find('(').map_or(spelling.len(), |open| open + 1);
                let url = spelling[open..spelling.len() - usize::from(closed)].trim_matches(css_space);
                if !here.allows(&decode(url, false)) {
                    return Some(format!("url({url})"));
                }
            }
            // A quoted `url(..)` or a `src(..)`: its name, then a string (or for a `src(..)`, a
            // `var()` the check does not read).
            Kind::Function if matches!(function().as_str(), "url" | "src") => match tokens.get(i + 1) {
                Some(&(kind @ Kind::String { .. }, start, end)) => {
                    if !here.allows(&string(kind, &css[start..end])) {
                        return Some(format!("{}({})", function(), &css[start..end]));
                    }
                }
                _ => return Some(format!("{}({}..)", function(), text(i + 1))),
            },
            // An `image-set(..)`'s entries, split at its top-level commas: each entry's image is
            // its first token, a string, a `url(..)` (read above) or a gradient; what follows (`1x`,
            // `type("image/png")`) is not loaded. An `image(..)`'s strings at its top level are its
            // images. An image taken from a `var()` or an `attr()` is not read, so it is refused.
            // Its top level is read alone: a block in it is passed to its end.
            Kind::Function if matches!(function().as_str(), "image-set" | "-webkit-image-set" | "image") => {
                let (name, mut first, mut at) = (function(), true, i + 1);
                let every = name == "image";
                while let Some(&(kind, start, end)) = tokens.get(at) {
                    let inner = &css[start..end];
                    let image = first || every;
                    match kind {
                        Kind::String { .. } if image && !here.allows(&string(kind, inner)) => {
                            return Some(format!("{name}({inner})"));
                        }
                        Kind::Function if image && substitutes(&inner[..inner.len() - 1]) => {
                            return Some(format!("{name}({inner}..)"));
                        }
                        Kind::Function | Kind::Open => at = ends[at],
                        Kind::Close => break,
                        _ => {}
                    }
                    first = kind == Kind::Comma;
                    at += 1;
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether a function (its name, escapes and all) puts another value in its place: `var()`,
/// `attr()`, `env()`, `if()`, `inherit()` or a custom function (`--f()`), which the check does
/// not follow.
fn substitutes(name: &str) -> bool {
    let name = decoded_name(name).to_ascii_lowercase();
    matches!(name.as_str(), "var" | "attr" | "env" | "if" | "inherit") || name.starts_with("--")
}

/// CSS whitespace, which a URL token may start and end with.
fn css_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

/// Whether `url` is a `data:` URL, after the spaces and control characters the URL parser drops.
fn data_url(url: &str) -> bool {
    url.trim_start_matches(|c: char| c <= ' ').get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"))
}

/// Whether `url` is a reference to an element of the document itself (`#clip`), after the spaces
/// and control characters the URL parser drops.
fn fragment(url: &str) -> bool {
    url.trim_start_matches(|c: char| c <= ' ').starts_with('#')
}
/// Refuses the text of the inline element `<{element}>` when it holds `</script`, `</style` or
/// `<!--` in any case: the parser ends a `<style>` or `<script>` at its end tag wherever it
/// stands, and a script that has `<!--` (then `<script`) reads on past its own.
pub(crate) fn ends_early(element: &str, text: &str) -> Result<(), String> {
    match ["</script", "</style", "<!--"].into_iter().find(|end| contains_ignore_case(text, end)) {
        Some(end) => Err(format!(
            "its {} holds {end}, which would end the inline <{element}> early: write it another way (\"<\\/\" in a string, a CSS escape)",
            what(element)
        )),
        None => Ok(()),
    }
}

fn contains_ignore_case(text: &str, what: &str) -> bool {
    text.as_bytes().windows(what.len()).any(|w| w.eq_ignore_ascii_case(what.as_bytes()))
}

/// The marks only the whole runtime acts on (`js/marks.js`'s `WHOLE_ONLY`, a selector list of
/// `tag`, `[attribute]` and `tag[attribute]`), each as its tag and its attribute.
fn whole_only() -> impl Iterator<Item = (Option<&'static str>, Option<&'static str>)> {
    let marks = crate::DEV_MARKS_JS;
    let list = marks.split_once("WHOLE_ONLY = \"").and_then(|(_, rest)| rest.split_once('"')).map_or("", |(list, _)| list);
    list.split(',').map(|selector| match selector.split_once('[') {
        Some((tag, attr)) => ((!tag.is_empty()).then_some(tag), Some(attr.trim_end_matches(']'))),
        None => (Some(selector), None),
    })
}

/// Elements whose content the HTML parser reads as text to their end tag in an HTML document,
/// and as markup inside an `<svg>` or a `<math>` (where `<title>` is SVG's, which holds HTML).
/// A `<noscript>` is text since a view runs scripts. The scan reads their content both ways.
const TEXT_IN_HTML: &[&str] = &["textarea", "title", "xmp", "noembed", "noframes", "noscript"];

/// The attributes whose value is a URL, as `html!` reads them.
const URL_ATTRS: &[&str] = corten_macros::__url_attrs!();

/// SVG's presentation attributes whose value may hold a `url(..)`, read as a stylesheet's
/// declaration of the property of that name.
const URL_PRESENTATION: &[&str] =
    &["clip-path", "cursor", "fill", "filter", "marker-end", "marker-mid", "marker-start", "mask", "stroke"];

/// SVG's animation elements, whose `to`, `from`, `by` and `values` set the attribute their
/// `attributeName` names.
const ANIMATIONS: &[&str] = &["animate", "animatecolor", "animatemotion", "animatetransform", "set"];

/// What an attribute that loads may name, by what it fetches: the document's policy allows a
/// `data:` URL only as an image (`img-src`) or a font (`font-src`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Takes {
    /// An image: a `data:` URL.
    Image,
    /// A `srcset`'s candidates, each an image.
    Images,
    /// A reference to an element of the document (`#id`), which fetches nothing.
    Fragment,
    /// Nothing: what it fetches (a video, an audio track, a text track, an object's data, a
    /// followed link's pings, an attribution source) is not an image or a font, so even a `data:`
    /// URL is refused, and a `ping` or an `attributionsrc` is refused whatever it holds.
    Nothing,
}

/// What `attr` (lowercase) on a `<tag>` (lowercase) may name, or `None` when it loads nothing the
/// policy governs or is the one exception: a link's address, which is where the user goes and the
/// host opens, and a form's (`action`, `formaction`), the one request the check lets stand,
/// since the policy refuses a form's post as it is sent (`form-action 'none'`).
///
/// An image: the `src` of an `<img>` (and `<image>`, which the HTML parser reads as one), an
/// `<input>` (of type `image`) and MathML's `<mglyph>`, a `poster`, the obsolete `background`
/// (which `html!` does not read as a URL, read here on any element) and the `href` of SVG's
/// `<image>` and `<feImage>`; images, each candidate of a `srcset` or an `imagesrcset`. An `href`
/// on any element but a link (`<a>`, `<area>`) and those two is a reference to an element of the
/// document (`<use>`, a gradient, a pattern, a text path). Any other `src` (a `<video>`'s, an
/// `<audio>`'s, a `<source>`'s, a `<track>`'s) and the other attributes `html!` reads as URLs load
/// what the policy allows no URL for, as do a `ping` (the requests a followed link sends) and an
/// `attributionsrc` (on any element, whose request the browser sends beside the element's own).
fn takes(tag: &str, attr: &str) -> Option<Takes> {
    match attr {
        "href" | "xlink:href" => match tag {
            "a" | "area" => None,
            "image" | "feimage" => Some(Takes::Image),
            _ => Some(Takes::Fragment),
        },
        "action" | "formaction" => None,
        "attributionsrc" => Some(Takes::Nothing),
        "srcset" | "imagesrcset" => Some(Takes::Images),
        "poster" | "background" => Some(Takes::Image),
        "src" if matches!(tag, "img" | "image" | "input" | "mglyph") => Some(Takes::Image),
        _ => URL_ATTRS.contains(&attr).then_some(Takes::Nothing),
    }
}

/// The URL in `read`, the value of an attribute that [`takes`] what `takes` says, that the policy
/// refuses. Each candidate of a `srcset` is read.
fn refused_url(takes: Takes, read: &str) -> Option<&str> {
    match takes {
        Takes::Images => srcset_urls(read).into_iter().find(|url| !data_url(url)),
        Takes::Image => (!data_url(read)).then_some(read),
        Takes::Fragment => (!fragment(read)).then_some(read),
        Takes::Nothing => Some(read),
    }
}

/// Why the policy refuses what an attribute that [`takes`] what `takes` says names.
fn takes_rule(takes: Takes) -> &'static str {
    match takes {
        Takes::Image | Takes::Images => "a view's document loads nothing from a URL, so an image is a data: URL",
        Takes::Fragment => {
            "a view's document loads nothing from a URL, so this href is a reference to an element of the document (href=\"#id\")"
        }
        Takes::Nothing => {
            "a view's document loads nothing from a URL, and its policy allows a data: URL only for an image or a font"
        }
    }
}
/// The URLs of a `srcset`'s candidates, as the HTML parser splits them: past spaces and commas a
/// URL runs to the next space, and commas at its end end the candidate; otherwise its descriptors
/// run to a comma outside parentheses.
fn srcset_urls(value: &str) -> Vec<&str> {
    let mut urls = Vec::new();
    let mut rest = value;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if rest.is_empty() {
            return urls;
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace()).unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(',');
        urls.push(url);
        let ended = url.len() < end;
        rest = &rest[end..];
        if ended {
            continue;
        }
        let mut in_parens = false;
        let cut = rest
            .char_indices()
            .find(|&(_, c)| {
                match c {
                    '(' => in_parens = true,
                    ')' => in_parens = false,
                    ',' if !in_parens => return true,
                    _ => {}
                }
                false
            })
            .map_or(rest.len(), |(at, _)| at);
        rest = &rest[cut..];
    }
}

/// An attribute's value as the HTML parser reads its character references, for what the scan
/// checks: the five [`crate::view::escape_into`] writes, `&apos;` and the numeric ones (`&#117;`,
/// `&#x75;`). A value with another named reference is refused first ([`unread_reference`]).
fn attribute_value(value: &str) -> Cow<'_, str> {
    if !value.contains('&') {
        return Cow::Borrowed(value);
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (c, len) = reference(rest).unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[len..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// The character the reference `text` starts with stands for, and its length.
fn reference(text: &str) -> Option<(char, usize)> {
    let named = [("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"'), ("&apos;", '\'')];
    if let Some((name, c)) = named.into_iter().find(|(name, _)| text.starts_with(name)) {
        return Some((c, name.len()));
    }
    let rest = text.strip_prefix("&#")?;
    let (radix, digits) = rest.strip_prefix(['x', 'X']).map_or((10, rest), |digits| (16, digits));
    let n = digits.bytes().take_while(|b| (*b as char).is_digit(radix)).count();
    if n == 0 {
        return None;
    }
    // A code point past Unicode's, a surrogate or NUL is U+FFFD.
    let c = u32::from_str_radix(&digits[..n], radix).ok().and_then(char::from_u32).filter(|&c| c != '\0');
    let len = text.len() - digits.len() + n + usize::from(digits[n..].starts_with(';'));
    Some((c.unwrap_or('\u{fffd}'), len))
}

/// The first named character reference in `value` that [`attribute_value`] does not read, as
/// written: the HTML parser reads some two thousand names (`&lpar;` is `(`), some without their
/// `;`, which the scan does not hold, so it refuses a value with one rather than misread it.
fn unread_reference(value: &str) -> Option<&str> {
    value.match_indices('&').map(|(at, _)| &value[at..]).find_map(|rest| {
        if !rest.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) || reference(rest).is_some() {
            return None;
        }
        let name = 1 + rest[1..].bytes().take_while(u8::is_ascii_alphanumeric).count();
        Some(&rest[..name + usize::from(rest[name..].starts_with(';'))])
    })
}

/// Refuses markup the document cannot hold, read as the HTML tokenizer reads it (a quoted value
/// is read to its own quote, a comment to its end, an end tag's attributes are read and dropped):
/// a mark only the whole runtime reads (a `<corten-live>`, a part to read again or now,
/// `js/marks.js`'s `WHOLE_ONLY`), a `data-patch` form, an element that loads or styles
/// (`<script>`, `<style>`, `<link>`, frames and embeds, `<base>`), a `style` attribute, an
/// attribute that loads ([`takes`]) what its policy refuses, a presentation attribute, or a value
/// an SVG animation sets one to, whose URL [`css_loads`] refuses for its property, an animation
/// that sets an attribute that loads, and in those a named character reference the scan does not
/// read. The policy would refuse each in the host; here the app does not start.
///
/// What the tokenizer reads as text in an HTML document and as markup in an `<svg>` or a `<math>`
/// ([`TEXT_IN_HTML`]'s content, a `<![CDATA[`) is read both ways, each reading on to the end:
/// the scan does not follow which of the two the browser is in, so it refuses what either finds.
/// Each `<` is read once, by the first reading to reach it, and each reading starts once; where
/// a comment, a CDATA section or an element's text ends is looked up ([`Ahead`]). A tag one
/// reading reads can still hold, in its quoted values, the tags another reads (in
/// `<textarea><a title='</textarea>..'>`), and each reading reads those bytes again, so the scan
/// reads at most [`READS`] times the document's length, its way to each `<` and each tag counted,
/// and refuses a document that would take more: it takes time in proportion to the length.
fn refuse_markup(html: &str) -> Result<(), String> {
    let bytes = html.as_bytes();
    let ahead = Ahead::new(html);
    let marks: Vec<_> = whole_only().collect();
    // The `<`s a reading has gone from, and where a reading has started: a reading reads on from
    // either the same way any other does.
    let mut gone = vec![false; html.len()];
    let mut started = vec![false; html.len() + 1];
    let mut readings = vec![0];
    // The bytes read, and how many may be.
    let (mut read, budget) = (0, READS * html.len() + 1024);
    let mut spend = |bytes: usize| {
        read += bytes;
        if read > budget {
            return Err(format!(
                "its markup takes more than {READS} reads of its length to check: what is text in HTML but markup in an <svg> or a <math> (a <textarea>'s, a <title>'s, a <![CDATA[) holds tags whose quoted values run past where that text ends, so each reading reads them again. Write < and > in its attribute values as &lt; and &gt;"
            ));
        }
        Ok(())
    };
    while let Some(mut i) = readings.pop() {
        if std::mem::replace(&mut started[i], true) {
            continue;
        }
        loop {
            let rest = html.get(i..).unwrap_or_default();
            let next = rest.find('<');
            spend(next.unwrap_or(rest.len()))?;
            let Some(n) = next else { break };
            i += n;
            if std::mem::replace(&mut gone[i], true) {
                break;
            }
            let rest = &html[i..];
            let letter = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_alphabetic);
            if rest.starts_with("<!--") {
                i = ahead.comment_end(html, i + 4);
            } else if rest.starts_with("<![CDATA[") {
                // Text to `]]>` in an `<svg>` or a `<math>`; in HTML a comment to `>`.
                readings.push(ahead.past(&ahead.cdata_ends, i + 9, 3));
                i = ahead.past(&ahead.closes, i + 9, 1);
            } else if rest.starts_with("</") && letter(i + 2) {
                let end = tag(html, i + 2).2;
                spend(end - i)?;
                i = end;
            } else if rest.starts_with("<!") || rest.starts_with("<?") || rest.starts_with("</") {
                // A comment to `>` (`</>` is nothing).
                i = ahead.past(&ahead.closes, i + 2, 1);
            } else if letter(i + 1) {
                let (name, attrs, end) = tag(html, i + 1);
                spend(end - i)?;
                refuse_tag(&name, &attrs, &marks)?;
                if let Some(text) = TEXT_IN_HTML.iter().position(|t| *t == name) {
                    readings.push(ahead.past(&ahead.end_tags[text], end, 0));
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }
    Ok(())
}

/// How many times its length [`refuse_markup`] reads a document at most: a document whose
/// readings read none of it twice reads it once or twice, each `<` once and each tag once.
const READS: usize = 16;

/// Where in a document each thing the scan looks ahead for starts, found in one pass and in
/// order, so a look-ahead is a search rather than a read on to the document's end (which, from
/// each of many unclosed `<textarea>`s, would take time in the square of the document's length).
struct Ahead {
    /// The document's length, where a look-ahead that finds nothing ends.
    end: usize,
    /// Each `>`.
    closes: Vec<usize>,
    /// Each `]]>`.
    cdata_ends: Vec<usize>,
    /// Each `-->` and `--!>`, and where it ends.
    comment_ends: Vec<(usize, usize)>,
    /// For each of [`TEXT_IN_HTML`], each of its end tags: `</` and its name in any case, then a
    /// space, `/` or `>`.
    end_tags: Vec<Vec<usize>>,
}

impl Ahead {
    fn new(html: &str) -> Self {
        let bytes = html.as_bytes();
        let mut ahead = Ahead {
            end: html.len(),
            closes: Vec::new(),
            cdata_ends: Vec::new(),
            comment_ends: Vec::new(),
            end_tags: vec![Vec::new(); TEXT_IN_HTML.len()],
        };
        for (i, &byte) in bytes.iter().enumerate() {
            let at = &bytes[i..];
            match byte {
                b'>' => ahead.closes.push(i),
                b']' if at.starts_with(b"]]>") => ahead.cdata_ends.push(i),
                b'-' if at.starts_with(b"-->") => ahead.comment_ends.push((i, i + 3)),
                b'-' if at.starts_with(b"--!>") => ahead.comment_ends.push((i, i + 4)),
                b'<' if at.starts_with(b"</") => {
                    for (name, ends) in TEXT_IN_HTML.iter().zip(&mut ahead.end_tags) {
                        let name = name.as_bytes();
                        if at.get(2..2 + name.len()).is_some_and(|n| n.eq_ignore_ascii_case(name))
                            && matches!(at.get(2 + name.len()), Some(b'\t' | b'\n' | b'\x0c' | b'\r' | b' ' | b'/' | b'>'))
                        {
                            ends.push(i);
                        }
                    }
                }
                _ => {}
            }
        }
        ahead
    }

    /// Where the first of `starts` at or after `from` starts, plus `width`, or the document's end.
    fn past(&self, starts: &[usize], from: usize, width: usize) -> usize {
        starts.get(starts.partition_point(|&at| at < from)).map_or(self.end, |at| at + width)
    }

    /// Where a comment whose `<!--` ends at `from` ends, past its end, as the HTML tokenizer reads
    /// it: at a `>` or `->` right after its `<!--`, else at the first `-->` or `--!>`.
    fn comment_end(&self, html: &str, from: usize) -> usize {
        let rest = &html[from..];
        if rest.starts_with('>') {
            from + 1
        } else if rest.starts_with("->") {
            from + 2
        } else {
            let ends = &self.comment_ends;
            ends.get(ends.partition_point(|&(at, _)| at < from)).map_or(self.end, |&(_, end)| end)
        }
    }
}
/// The tag whose name starts at `at`, as the HTML tokenizer reads it: its name (lowercase), its
/// attributes (a quoted value read to its own quote, a name that may start with `=`) and where it
/// ends, past its `>`.
fn tag(html: &str, mut at: usize) -> (String, Vec<(&str, &str)>, usize) {
    let bytes = html.as_bytes();
    let start = at;
    while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'/' | b'>') {
        at += 1;
    }
    let name = html[start..at].to_ascii_lowercase();
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    loop {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b'/') {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] == b'>' {
            return (name, attrs, (at + 1).min(html.len()));
        }
        let name_at = at;
        if bytes[at] == b'=' {
            at += 1;
        }
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'=' | b'>' | b'/') {
            at += 1;
        }
        let attr = &html[name_at..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = "";
        if bytes.get(at) == Some(&b'=') {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            match bytes.get(at) {
                Some(&q @ (b'"' | b'\'')) => {
                    let end = html[at + 1..].find(q as char).map_or(html.len(), |e| at + 1 + e);
                    value = &html[at + 1..end];
                    at = end + 1;
                }
                _ => {
                    let v = at;
                    while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'>' {
                        at += 1;
                    }
                    value = &html[v..at];
                }
            }
        }
        attrs.push((attr, value));
    }
}

/// Refuses the start tag `<{tag}>` with `attrs` when the document cannot hold it ([`refuse_markup`]).
/// `marks` are [`whole_only`]'s.
fn refuse_tag(tag: &str, attrs: &[(&str, &str)], marks: &[(Option<&str>, Option<&str>)]) -> Result<(), String> {
    let has = |name: &str| attrs.iter().any(|(a, _)| a.eq_ignore_ascii_case(name));
    if let Some(mark) = marks.iter().find(|(t, a)| t.is_none_or(|t| t == tag) && a.is_none_or(&has)) {
        return Err(format!(
            "it has a <{tag}>{}, which only the whole runtime reads, from the app's server: a view's document holds the handlers runtime and reaches no server",
            mark.1.map(|a| format!(" with {a}")).unwrap_or_default()
        ));
    }
    match tag {
        "form" if has("data-patch") => {
            return Err(
                "it has a data-patch form, which posts to the app's server: in a view a write is a tool, called with call() from corten/host"
                    .into(),
            )
        }
        "script" | "style" | "link" | "iframe" | "frame" | "object" | "embed" | "base" | "portal" => {
            return Err(format!(
                "it has a <{tag}>, which its policy refuses: a view's document holds its one stylesheet and one script, from its components, and loads nothing"
            ))
        }
        _ => {}
    }
    if has("style") {
        return Err(format!(
            "its <{tag}> has a style attribute, which its policy refuses: style it with its component's stylesheet (class={{..}}), or a custom property (style={{TOKEN.px(..)}})"
        ));
    }
    if tag == "meta" {
        // Navigation, which the policy does not govern, and which would send the host's frame
        // anywhere: refused as a <base> is, since a view never needs it.
        let refresh =
            |value: &str| unread_reference(value).is_some() || attribute_value(value).trim().eq_ignore_ascii_case("refresh");
        if attrs.iter().any(|(a, v)| a.eq_ignore_ascii_case("http-equiv") && refresh(v)) {
            return Err(
                "it has a <meta http-equiv=\"refresh\">, which navigates the host's frame, where its policy does not reach: a view's document stays where the host put it, and opens a link with openLink from corten/host"
                    .into(),
            );
        }
    }
    // What an animation sets, by the attribute's name, which the parser keeps the first of, read
    // once for the tag, and where a URL it sets a presentation attribute to stands.
    let animated = ANIMATIONS
        .contains(&tag)
        .then(|| attrs.iter().find(|(a, _)| a.eq_ignore_ascii_case("attributename")).map(|(_, v)| *v))
        .flatten()
        .map(|name| {
            let target = attribute_value(name).trim().to_ascii_lowercase();
            let place = Place::of(&target, false);
            (target, place)
        });
    for (attr, value) in attrs {
        let attr = attr.to_ascii_lowercase();
        let takes = takes(tag, &attr);
        let presentation = URL_PRESENTATION.contains(&attr.as_str());
        let sets = animated.is_some() && matches!(attr.as_str(), "attributename" | "to" | "from" | "by" | "values");
        if takes.is_none() && !presentation && !sets {
            continue;
        }
        if let Some(name) = unread_reference(value) {
            return Err(format!(
                "its <{tag}> has the character reference {name} in {attr}, which Corten does not read in what a view loads: write the character itself or a numeric reference (&#40; for \"(\")"
            ));
        }
        let read = attribute_value(value);
        if let Some(takes) = takes {
            if let Some(url) = refused_url(takes, &read) {
                return Err(format!("its <{tag}> loads {url:?} ({attr}), which its policy refuses: {}", takes_rule(takes)));
            }
        }
        if let Some(what) = presentation.then(|| css_value_loads(Place::of(&attr, false), &read)).flatten() {
            return Err(format!("its <{tag}> loads {what} ({attr}), which its policy refuses: {CSS_RULE}"));
        }
        if let Some((target, place)) = animated.as_ref().filter(|_| sets && attr != "attributename") {
            // An attribute that loads: what it may name depends on the element the animation
            // sets it on, which the scan does not follow, so no value is held.
            if URL_ATTRS.contains(&target.as_str()) || target == "background" {
                return Err(format!(
                    "its <{tag}> sets {target} to {:?} ({attr}), which the check cannot hold: what an attribute that loads may name depends on its element, so a view's document does not animate one",
                    read.trim()
                ));
            }
            let parts: Vec<&str> = if attr == "values" { read.split(';').collect() } else { vec![&*read] };
            if let Some(what) = parts.iter().find_map(|part| css_value_loads(*place, part)) {
                return Err(format!("its <{tag}> sets {target} to {what} ({attr}), which its policy refuses: {CSS_RULE}"));
            }
        }
    }
    Ok(())
}
/// The document's one script: the view runtime, the views module when a script imports
/// `corten/views`, then each script module `used` names, each in a function of its own; the
/// modules in it, and the views module's length.
pub(crate) fn script(components: &[Component], used: &[&'static str]) -> Result<(String, Vec<&'static str>, usize), String> {
    let listed: Vec<Script> = components.iter().filter_map(|c| c.script).collect();
    let mut order: Vec<Script> = Vec::new();
    for &name in used {
        let what = match name {
            crate::script::FORMAT_MODULE => Some("a format (t.js().money(..)), which corten-format writes"),
            crate::script::FIELD_MODULE => Some("a form's field, which corten-field finds"),
            crate::script::UPLOAD_MODULE => Some("an upload's progress (on:corten:progress), which corten-upload reports"),
            crate::script::PART_MODULE => Some("a part to read now (ReadAgain::now), which corten-part reads"),
            _ => None,
        };
        if let Some(what) = what {
            return Err(format!("a handler of it takes {what}, a module a view's document does not hold"));
        }
        let Some(script) = listed.iter().find(|s| s.name == name) else {
            return Err(format!(
                "it calls the script module {name}, which none of its components has: list the component whose script it is"
            ));
        };
        if !order.iter().any(|s| s.name == name) {
            order.push(*script);
        }
    }
    for script in &order {
        for import in script.imports {
            if *import != crate::script::HOST_MODULE {
                let what = crate::script::IMPORTED
                    .iter()
                    .find(|(_, module, ..)| module == import)
                    .map_or_else(|| format!("the script ./{import}.js"), |(specifier, ..)| format!("\"{specifier}\""));
                return Err(format!(
                    "{} imports {what}, which a view's document does not hold: it holds \"corten\", \"corten/host\" and \"corten/views\"",
                    script.file
                ));
            }
        }
    }
    let views: Vec<crate::script::ViewDef> = {
        crate::script::views_module(components)?;
        let mut seen: Vec<crate::script::ViewDef> = Vec::new();
        for view in components.iter().filter_map(|c| c.view) {
            if !seen.iter().any(|v| v.class == view.class) {
                seen.push(view);
            }
        }
        seen
    };
    let mut out = String::from(EMBED_JS);
    let wants_views = order.iter().any(|s| crate::assets::names(s.source.as_bytes(), "corten/views"));
    if wants_views {
        if views.is_empty() {
            return Err(
                "a script of it imports corten/views, and none of its components is a #[component(view)]: list the view's component".into(),
            );
        }
        // `view.js` declares the helpers' names (`const{rows,..}=(()=>{..})();`); each class
        // follows, as `corten/views` has them, and the block hands back the names a script takes.
        out.push_str("const __corten_views=(()=>{");
        out.push_str(VIEW_JS);
        for view in &views {
            let class =
                view.js.trim_start().strip_prefix("export ").ok_or_else(|| format!("view {}: not an export", view.class))?;
            out.push_str(class.trim_end());
            out.push('\n');
        }
        out.push_str("return{rows,view");
        for view in &views {
            out.push(',');
            out.push_str(view.class);
        }
        out.push_str("}})();\n");
    }
    let views_len = out.len() - EMBED_JS.len();
    for script in &order {
        let (body, exports) = inline(script, &views)?;
        out.push_str("__corten.register(\"");
        out.push_str(script.name);
        out.push_str("\",(()=>{");
        out.push_str(&body);
        out.push_str("\nreturn{");
        out.push_str(&exports.join(","));
        out.push_str("}})());\n");
    }
    Ok((out, order.iter().map(|s| s.name).collect(), views_len))
}

/// A script module as a function's body: each `import { .. } from "corten.."` a `const` read
/// from what the document's script already holds, `export` gone from each `export function` and
/// `export async function`, and the names it exported. Any other form is refused, naming the
/// file: a function cannot hold a module's other forms, and the document holds no other module.
pub(crate) fn inline(script: &Script, views: &[crate::script::ViewDef]) -> Result<(String, Vec<String>), String> {
    let source = script.source;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut exports: Vec<String> = Vec::new();
    let mut problem: Option<String> = None;
    crate::script::scan_imports(source, |found| {
        if problem.is_some() {
            return;
        }
        problem = match found {
            Found::Computed => Some("a dynamic import (import(..))".into()),
            Found::Meta => Some("import.meta, a module's own URL, which an inline script has not".into()),
            Found::Named { name, clause: None, .. } => Some(format!("a dynamic import of \"{name}\"")),
            Found::Named { name, keyword, .. } if source[keyword..].starts_with("export") => {
                Some(format!("a re-export from \"{name}\""))
            }
            Found::Named { name, clause: Some(clause), at, keyword } => {
                let (from, allowed): (&str, Vec<&str>) = match name {
                    "corten" => ("__corten", FROM_CORTEN.to_vec()),
                    "corten/host" => ("__corten", FROM_HOST.to_vec()),
                    "corten/views" => {
                        ("__corten_views", ["rows", "view"].into_iter().chain(views.iter().map(|v| v.class)).collect())
                    }
                    _ => {
                        return problem = Some(format!(
                            "an import from \"{name}\" (a view's document holds \"corten\", \"corten/host\" and \"corten/views\")"
                        ))
                    }
                };
                let names = clause.trim().strip_prefix('{').and_then(|c| c.strip_suffix('}'));
                let Some(names) = names else {
                    return problem =
                        Some(format!("an import from \"{name}\" that is not by name (import {{ a, b }} from \"{name}\")"));
                };
                let mut read = Vec::new();
                for part in names.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    let (taken, local) = part.split_once(" as ").map_or((part, part), |(t, l)| (t.trim(), l.trim()));
                    if !allowed.contains(&taken) {
                        return problem = Some(format!("an import of {taken} from \"{name}\", which a view's document has not"));
                    }
                    read.push(if taken == local { taken.to_string() } else { format!("{taken}: {local}") });
                }
                // Past the closing quote and a `;` right after it.
                let mut end = at + name.len() + 1;
                if source.as_bytes().get(end) == Some(&b';') {
                    end += 1;
                }
                edits.push((keyword, end, format!("const {{ {} }} = {from};", read.join(", "))));
                None
            }
            Found::Export { at } => {
                let rest = source[at + "export".len()..].trim_start();
                // `export` as a key (`{ export: 1 }`) is not a statement; as a member (`a.export`)
                // the scan finds none.
                if rest.starts_with([':', ',', '}', ')', '(', '=', '.', ';', ']']) {
                    return;
                }
                // `export * ..` and `export { .. } from` are re-exports, which the import that
                // follows names; `export { .. };` alone is a list of names, not a function.
                let list_end = rest.strip_prefix('{').and_then(|r| r.find('}')).map(|end| rest[end + 2..].trim_start());
                if rest.starts_with('*') || list_end.is_some_and(|after| after.starts_with("from")) {
                    return;
                }
                let after = rest.strip_prefix("async").map(str::trim_start).unwrap_or(rest);
                match after.strip_prefix("function").filter(|r| r.starts_with([' ', '\t', '\n', '*'])) {
                    Some(after) => {
                        let name: String = after
                            .trim_start_matches(['*', ' ', '\t', '\n'])
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                            .collect();
                        exports.push(name);
                        edits.push((at, source.len() - rest.len(), String::new()));
                        None
                    }
                    None => Some("an export that is not a function (export function or export async function)".into()),
                }
            }
        };
    });
    if let Some(what) = problem {
        return Err(format!("{} has {what}, which a view's document cannot hold", script.file));
    }
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    edits.sort_by_key(|e| e.0);
    for (start, end, with) in edits {
        out.push_str(&source[copied..start]);
        out.push_str(&with);
        copied = end;
    }
    out.push_str(&source[copied..]);
    Ok((out, exports))
}
