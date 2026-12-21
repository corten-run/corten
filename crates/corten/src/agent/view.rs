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

/// What in a component's stylesheet (as written into the document) its policy would refuse: a
/// `url(..)`, or the image of an `image-set(..)` entry, that is not a `data:` URL or a reference
/// to the document's own element (`url(#clip)`), or an `@import`. What a comment or a string
/// (`content: "url("`) says is not read, and an escape is its character (`\75 rl(` is `url(`):
/// the stylesheet is read as CSS Syntax tokens, with the tokenizer `#[component(css)]` uses. A
/// view loads nothing, so an image or a font in its stylesheet is a `data:` URL.
pub(crate) fn css_loads(css: &str) -> Option<String> {
    let tokens: Vec<(Kind, usize, usize)> = lexer(css).filter(|token| !token.0.trivia()).collect();
    // A string token's value, its escapes read.
    let string = |kind: Kind, spelling: &str| {
        let end = spelling.len() - usize::from(kind == Kind::String { closed: true });
        decode(&spelling[1..end], true)
    };
    for (i, &(kind, start, end)) in tokens.iter().enumerate() {
        let spelling = &css[start..end];
        match kind {
            Kind::AtKeyword if name_is(&spelling[1..], "import") => return Some("an @import".into()),
            // An unquoted `url(..)`: one token, its name (which decodes to `url`, so it holds no
            // `(`), then the URL and perhaps its `)`.
            Kind::Url { closed } => {
                let open = spelling.find('(').map_or(spelling.len(), |open| open + 1);
                let url = spelling[open..spelling.len() - usize::from(closed)].trim_matches(css_space);
                if !fine_url(&decode(url, false)) {
                    return Some(format!("url({url})"));
                }
            }
            // A quoted one: its name, then a string.
            Kind::Function if name_is(&spelling[..spelling.len() - 1], "url") => {
                if let Some(&(kind @ Kind::String { .. }, start, end)) = tokens.get(i + 1) {
                    if !fine_url(&string(kind, &css[start..end])) {
                        return Some(format!("url({})", &css[start..end]));
                    }
                }
            }
            // Each entry, split at its top-level commas: its image is its first token, a string or
            // a `url(..)` (read above); what follows (`1x`, `type("image/png")`) is not loaded.
            Kind::Function if image_set(&spelling[..spelling.len() - 1]) => {
                let (mut depth, mut first) = (0usize, true);
                for &(kind, start, end) in &tokens[i + 1..] {
                    match kind {
                        Kind::String { .. } if first && !fine_url(&string(kind, &css[start..end])) => {
                            return Some(format!("image-set({})", &css[start..end]));
                        }
                        Kind::Function | Kind::Open => depth += 1,
                        Kind::Close if depth == 0 => break,
                        Kind::Close => depth -= 1,
                        Kind::Comma if depth == 0 => {
                            first = true;
                            continue;
                        }
                        _ => {}
                    }
                    first = false;
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether a function's name (escapes and all) is `image-set` or its `-webkit-` alias.
fn image_set(name: &str) -> bool {
    let name = decoded_name(name);
    name.eq_ignore_ascii_case("image-set") || name.eq_ignore_ascii_case("-webkit-image-set")
}

/// CSS whitespace, which a URL token may start and end with.
fn css_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

/// Whether `url` (its escapes or references read) loads nothing: a `data:` URL, or a reference
/// to an element of the document itself (`#clip`), after the spaces and control characters the
/// URL parser drops from its start.
fn fine_url(url: &str) -> bool {
    let url = url.trim_start_matches(|c: char| c <= ' ');
    url.starts_with('#') || data_url(url)
}

/// Whether `url` is a `data:` URL, after the spaces and control characters the URL parser drops.
fn data_url(url: &str) -> bool {
    url.trim_start_matches(|c: char| c <= ' ').get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"))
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

/// SVG's presentation attributes whose value may hold a `url(..)`, read as a stylesheet's.
const URL_PRESENTATION: &[&str] =
    &["clip-path", "cursor", "fill", "filter", "marker-end", "marker-mid", "marker-start", "mask", "stroke"];

/// Whether `attr` (lowercase) on a `<tag>` (lowercase) loads what it names: one of
/// [`URL_ATTRS`], but a link's or a form's address and the pings a followed link sends, which are
/// where the user goes and the host opens (a form's post the policy refuses as it is sent), and
/// the obsolete `background` of `<body>`, `<table>` and its rows and cells, which `html!` does not
/// read as a URL and the scan reads on any element. An `href` loads on any element but a link
/// (`<a>`, `<area>`): SVG's `image`, `feImage` and `use`, and the gradients, patterns and paths
/// that name another document's.
fn loads(tag: &str, attr: &str) -> bool {
    match attr {
        "href" | "xlink:href" => !matches!(tag, "a" | "area"),
        "action" | "formaction" | "ping" => false,
        "background" => true,
        _ => URL_ATTRS.contains(&attr),
    }
}

/// The URL in `read`, the value of `attr` (lowercase, one that [`loads`]), that the policy
/// refuses: one that is not a `data:` URL, but for an `href` a `#` reference to an element of the
/// document. Each candidate of a `srcset` is read.
fn refused_url<'a>(attr: &str, read: &'a str) -> Option<&'a str> {
    match attr {
        "srcset" | "imagesrcset" => srcset_urls(read).into_iter().find(|url| !data_url(url)),
        "href" | "xlink:href" => (!fine_url(read)).then_some(read),
        _ => (!data_url(read)).then_some(read),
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
/// attribute that loads ([`loads`]: `src`, each candidate of a `srcset`, `poster`, `background`,
/// an `href` but a link's) a URL that is not a `data:` URL (or for an `href`, a `#` reference to
/// an element of the document), a presentation attribute whose `url(..)` [`css_loads`] refuses,
/// and in those a named character reference the scan does not read. The policy would refuse each
/// in the host; here the app does not start.
///
/// What the tokenizer reads as text in an HTML document and as markup in an `<svg>` or a `<math>`
/// ([`TEXT_IN_HTML`]'s content, a `<![CDATA[`) is read both ways, each reading on to the end:
/// the scan does not follow which of the two the browser is in, so it refuses what either finds.
fn refuse_markup(html: &str) -> Result<(), String> {
    let bytes = html.as_bytes();
    // The `<`s a reading has gone from: a reading reads on from one the same way any other does.
    let mut gone = vec![false; html.len()];
    let mut readings = vec![0];
    while let Some(mut i) = readings.pop() {
        while let Some(n) = html.get(i..).and_then(|rest| rest.find('<')) {
            i += n;
            if std::mem::replace(&mut gone[i], true) {
                break;
            }
            let rest = &html[i..];
            let letter = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_alphabetic);
            if let Some(comment) = rest.strip_prefix("<!--") {
                i += 4 + comment_end(comment);
            } else if rest.starts_with("<![CDATA[") {
                // Text to `]]>` in an `<svg>` or a `<math>`; in HTML a comment to `>`.
                readings.push(past(html, i + 9, "]]>"));
                i = past(html, i + 9, ">");
            } else if rest.starts_with("</") && letter(i + 2) {
                i = tag(html, i + 2).2;
            } else if rest.starts_with("<!") || rest.starts_with("<?") || rest.starts_with("</") {
                // A comment to `>` (`</>` is nothing).
                i = past(html, i + 2, ">");
            } else if letter(i + 1) {
                let (name, attrs, end) = tag(html, i + 1);
                refuse_tag(&name, &attrs)?;
                if TEXT_IN_HTML.contains(&name.as_str()) {
                    readings.push(end_tag(html, end, &name));
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }
    Ok(())
}

/// Where what follows a comment's `<!--` ends as the HTML tokenizer reads it, past its end: at a
/// `>` or `->` right after it, else at the first `-->` or `--!>`.
fn comment_end(text: &str) -> usize {
    if text.starts_with('>') {
        return 1;
    }
    if text.starts_with("->") {
        return 2;
    }
    let close = text.find("-->").map(|at| at + 3);
    let bang = text.find("--!>").map(|at| at + 4);
    close.into_iter().chain(bang).min().unwrap_or(text.len())
}

/// Where in `html` the first `end` at or after `from` ends, or its end.
fn past(html: &str, from: usize, end: &str) -> usize {
    html.get(from..).and_then(|rest| rest.find(end)).map_or(html.len(), |at| from + at + end.len())
}

/// Where the end tag of a `<{name}>` whose content is text starts, at or after `from`: `</` and
/// its name in any case, then a space, `/` or `>`; another `</` is text.
fn end_tag(html: &str, from: usize, name: &str) -> usize {
    let bytes = html.as_bytes();
    (from..html.len())
        .find(|&j| {
            bytes[j..].starts_with(b"</")
                && bytes.get(j + 2..j + 2 + name.len()).is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()))
                && matches!(bytes.get(j + 2 + name.len()), Some(b'\t' | b'\n' | b'\x0c' | b'\r' | b' ' | b'/' | b'>'))
        })
        .unwrap_or(html.len())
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
fn refuse_tag(tag: &str, attrs: &[(&str, &str)]) -> Result<(), String> {
    let has = |name: &str| attrs.iter().any(|(a, _)| a.eq_ignore_ascii_case(name));
    if let Some(mark) = whole_only().find(|(t, a)| t.is_none_or(|t| t == tag) && a.is_none_or(&has)) {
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
    for (attr, value) in attrs {
        let attr = attr.to_ascii_lowercase();
        let (loads, presentation) = (loads(tag, &attr), URL_PRESENTATION.contains(&attr.as_str()));
        if !loads && !presentation {
            continue;
        }
        if let Some(name) = unread_reference(value) {
            return Err(format!(
                "its <{tag}> has the character reference {name} in {attr}, which Corten does not read in what a view loads: write the character itself or a numeric reference (&#40; for \"(\")"
            ));
        }
        let read = attribute_value(value);
        if let Some(url) = loads.then(|| refused_url(&attr, &read)).flatten() {
            let href = attr == "href" || attr == "xlink:href";
            return Err(format!(
                "its <{tag}> loads {url:?} ({attr}), which its policy refuses: a view's document loads nothing from a URL, so an image is a data: URL{}",
                if href { " and a reference is to an element of the document (href=\"#id\")" } else { "" }
            ));
        }
        if let Some(what) = presentation.then(|| css_loads(&read)).flatten() {
            return Err(format!(
                "its <{tag}> loads {what} ({attr}), which its policy refuses: a view's document loads nothing from a URL, so an image is a data: URL and a reference is to an element of the document (url(#id))"
            ));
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
