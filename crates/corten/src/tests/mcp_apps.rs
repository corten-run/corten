//! A view's document as an MCP Apps host gets it (`agent::Ui::view`, `agent/view.rs`): what it
//! holds, what it is refused for as the app starts, and the endpoint serving it.

use super::*;
use crate::agent::view::{css_loads, document, ends_early, inline, inline_text, script};
use crate::agent::{Tools, Ui};
use crate::script::ViewDef;
use crate::{Component, Document, Script};
use serde_json::{json, Value};

/// The app's origin in these tests.
const ORIGIN: &str = "https://cards.example";

/// A view's component: a card whose script follows the host's context and opens a link.
#[crate::component(css, js)]
fn AppCard<'a>(title: &'a str) -> impl Render {
    let (heading, note) = refs();
    html! {
        <section class={Card} on:connect={js::show(heading, note, signal)}>
            <h1 ref={heading}>{title}</h1>
            <p class={Note} role="status" ref={note}></p>
            <button type="button" on:click={js::open(note)}>"Open"</button>
            <a href={ItemNine}>"The item"</a>
        </section>
    }
}

/// The item the card links to, on the app's origin.
#[derive(crate::Route)]
#[route("/items/item_9")]
struct ItemNine;

/// A component whose stylesheet reads a custom property no listed stylesheet declares.
#[crate::component(css)]
fn AppGapped() -> impl Render {
    html! { <p class={Gapped}>"Gapped"</p> }
}

/// A component whose stylesheet loads an image from a URL.
#[crate::component(css)]
fn AppRemote() -> impl Render {
    html! { <p class={Remote}>"Remote"</p> }
}

/// A component whose stylesheet holds its font and images as data: URLs.
#[crate::component(css)]
fn AppGlyph() -> impl Render {
    html! { <p class={Glyph}>"Glyph"</p> }
}

/// `body` in a document with `<Corten />`, as a view's is written.
fn page(body: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Item"</title>
                <Corten />
            </head>
            <body><main>{body}</main></body>
        </html>
    }
}

/// The view `item`'s document, or why it is refused.
fn written(components: &[Component], body: impl Render) -> Result<crate::agent::view::Written, String> {
    document("item", ORIGIN, components, &page(body))
}

/// The text of the one element `<{name}>` in `html`.
fn element<'a>(html: &'a str, name: &str) -> &'a str {
    let open = html.find(&format!("<{name}")).unwrap_or_else(|| panic!("no <{name}> in {html}"));
    let start = open + html[open..].find('>').unwrap() + 1;
    &html[start..start + html[start..].find(&format!("</{name}>")).unwrap()]
}

#[test]
fn a_view_is_one_document_that_holds_its_styles_and_scripts_and_loads_nothing() {
    let markup = html! {
        <AppCard title="Bolt" />
        <TestMeter used={42.5} />
    };
    let built = written(&[AppCard, TestMeter], markup).unwrap();
    let html = &built.html;
    assert_eq!(built.modules, ["app_card"]);
    assert_eq!(html.matches("<style>").count(), 1, "{html}");
    assert_eq!(html.matches("<script").count(), 1, "{html}");
    let (css, js) = (element(html, "style"), element(html, "script"));
    assert_eq!((css.len(), js.len()), (built.css, built.script));
    assert_eq!(built.views, 0, "no script imports corten/views");
    assert!(js.starts_with("// Corten runtime for an MCP App view") && built.runtime < built.script, "{js}");
    // The policy allows the two inline elements by their hashes, and nothing else.
    let csp = format!(
        "default-src 'none'; script-src {}; style-src {}; img-src data:; font-src data:; base-uri 'none'; form-action 'none'; require-trusted-types-for 'script'; trusted-types corten",
        crate::security::hash_source(js),
        crate::security::hash_source(css)
    );
    assert_eq!(built.csp, csp);
    let head = format!(
        "<title>Item</title><meta http-equiv=\"Content-Security-Policy\" content=\"{}\"><meta name=\"corten-app\" content=\"item\"><meta name=\"corten-origin\" content=\"{ORIGIN}\"><style>",
        csp.replace('\'', "&#39;")
    );
    assert!(html.contains(&format!("<html lang=\"en\"><head>{head}")), "{html}");
    // Each listed stylesheet, the hidden rule first, and the values the render wrote.
    assert!(css.starts_with(crate::assets::HIDDEN_RULE), "{css}");
    assert!(css.contains(".app-card__card"), "{css}");
    assert!(css.contains("[data-vars=\"--"), "the meter's value: {css}");
    // The runtime, then the module, its import a read of what the script holds, its exports
    // handed over by name.
    assert!(js.contains("const __corten=(()=>{"), "{js}");
    assert!(js.contains("__corten.register(\"app_card\",(()=>{"), "{js}");
    assert!(js.contains("const { keep } = __corten;"), "{js}");
    assert!(js.contains("const { context, openLink } = __corten;"), "{js}");
    assert!(js.ends_with("return{show,open}})());\n"), "{js}");
    let module = &js[js.find("__corten.register(").unwrap()..];
    assert!(!module.contains("import ") && !module.contains("export "), "{module}");
    assert!(!js.contains("__corten_views"), "no script imports corten/views: {js}");
    // Its markup is the render's, with nothing that loads.
    assert!(html.contains("<a href=\"/items/item_9\">The item</a>"), "{html}");
}

#[test]
fn a_view_without_corten_or_with_another_origin_is_refused() {
    // `html!` refuses a document without one; another `Document` is held to it as it starts.
    struct Bare;
    impl Render for Bare {
        fn render(&self, out: &mut String) {
            out.push_str("<!DOCTYPE html><html><head><title>Item</title></head><body><main></main></body></html>");
        }
    }
    impl Document for Bare {
        fn render_part(&self, out: &mut String, _: crate::view::Part) {
            self.render(out);
        }
    }
    let error = document("item", ORIGIN, &[AppCard], &Bare).err().unwrap();
    assert!(error.contains("has no <Corten />"), "{error}");
    // Without the doctype the browser draws the view in quirks mode, so it is refused; the doctype
    // is read in any letter case, after whitespace.
    let quirks = html! {
        <html lang="en">
            <head>
                <title>"Item"</title>
                <Corten />
            </head>
            <body><main></main></body>
        </html>
    };
    let error = document("item", ORIGIN, &[AppCard], &quirks).err().unwrap();
    assert!(error.contains("does not start with <!DOCTYPE html>") && error.contains("quirks mode"), "{error}");
    struct Lower;
    impl Render for Lower {
        fn render(&self, out: &mut String) {
            out.push_str("\n <!doctype HTML><html><head><title>Item</title></head><body><main></main></body></html>");
        }
    }
    impl Document for Lower {
        fn render_part(&self, out: &mut String, _: crate::view::Part) {
            self.render(out);
        }
    }
    let error = document("item", ORIGIN, &[AppCard], &Lower).err().unwrap();
    assert!(error.contains("has no <Corten />"), "past the doctype: {error}");
    // The origin is read as every other origin of the agent surface is: https and a host with a
    // non-zero port, http only on localhost or a loopback address.
    for origin in [
        "cards.example",
        "https://cards.example/",
        "https://cards.example/app",
        "ftp://cards.example",
        "https://",
        "http://cards.example",
        "https://cards.example:0",
        "https://cards.example:99999",
        "https://cards.example:",
        "https://.",
        "https://-x",
        "https://a..b",
        "https://[zz]",
        "http://127.attacker.example",
        // A last label that is a number makes an IPv4 address, which these are not.
        "https://999.0.0.1",
        "https://1.2.3.4.5",
        "https://cards.123",
        "https://cards.0x1",
    ] {
        let error = document("item", origin, &[AppCard], &page(html! { <p>"x"</p> })).err().unwrap();
        assert!(error.contains("the app's origin"), "{origin}: {error}");
    }
    assert!(document("item", "http://127.0.0.1:8080", &[AppCard], &page(html! { <p>"x"</p> })).is_ok());
    // It is written as that reading writes it: lowercase, without its default port.
    let html = document("item", "https://CARDS.example:443", &[AppCard], &page(html! { <p>"x"</p> })).unwrap().html;
    assert!(html.contains("<meta name=\"corten-origin\" content=\"https://cards.example\">"), "{html}");
}

#[test]
fn what_needs_the_server_or_the_whole_runtime_is_refused() {
    let error = written(&[], demo("live")).err().unwrap();
    assert!(error.contains("<corten-live>"), "{error}");
    let error = written(&[], ReadAgain { after: Duration::from_secs(2) }).err().unwrap();
    assert!(error.contains("a page to read again (ReadAgain)"), "{error}");
    let error = written(&[], html! { <form method="post" data-patch><button>"Save"</button></form> }).err().unwrap();
    assert!(error.contains("data-patch form"), "{error}");
    // The whole runtime's marks (js/marks.js, WHOLE_ONLY), however they were written.
    for (markup, says) in [
        (r#"<div data-corten-part="/x"></div>"#, "a <div> with data-corten-part"),
        (r#"<p data-corten-read-again="2">x</p>"#, "a <p> with data-corten-read-again"),
        (r#"<template data-corten-read-now></template>"#, "a <template> with data-corten-read-now"),
        (r#"<section data-corten-read-failed></section>"#, "with data-corten-read-failed"),
    ] {
        let error = written(&[], crate::raw(markup)).err().unwrap_or_else(|| panic!("{markup} was not refused"));
        assert!(error.contains(says) && error.contains("only the whole runtime reads"), "{markup}: {error}");
    }
    // Only a template is read now.
    assert!(written(&[], crate::raw("<div data-corten-read-now></div>")).is_ok());
}

#[test]
fn a_stylesheet_that_loads_from_a_url_is_refused() {
    let error = written(&[AppRemote], html! { <AppRemote /> }).err().unwrap();
    assert!(error.contains("the stylesheet of AppRemote") && error.contains("url(\"/bg.png\")"), "{error}");
    // A font and images as data: URLs are held; the policy allows data: fonts and images.
    let built = written(&[AppGlyph], html! { <AppGlyph /> }).unwrap();
    assert!(built.csp.contains("img-src data:; font-src data:;"), "{}", built.csp);
    for (css, says) in [
        ("a{background:URL( 'https://x.example/a.png' )}", Some("url('https://x.example/a.png')")),
        ("a{background:image-set(\"data:image/png;base64,AA\" 2x, '/a.png' 1x)}", Some("image-set('/a.png')")),
        ("@import \"theme.css\";", Some("an @import")),
        ("a{background:url(data:image/png;base64,AA)}/* url(/b.png) */", None),
        // A reference to the document's own element, an entry's type, and quotes in a data: URL.
        ("a{clip-path:url(#clip);mask:url( \"#mask\" )}", None),
        ("a{background:image-set(\"data:image/png;base64,AA\" type(\"image/png\") 1x, url(data:image/png;base64,AA) 2x)}", None),
        ("a{background:image-set(\"data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'/>\" 1x)}", None),
        // What a string says is not read, and a string does not start a comment.
        ("a::before{content:\"url(/x.png) @import /*\"}", None),
        ("a::before{content:'/*'} b{background:url(/x.png)}", Some("url(/x.png)")),
        // An escape in a name is its character, as CSS Syntax reads it.
        (r"a{background:\75 rl(https://x.example/a.png)}", Some("url(https://x.example/a.png)")),
        (r"a{background:u\72 l(https://x.example/a.png)}", Some("url(https://x.example/a.png)")),
        (r#"a{background:\55 RL("https://x.example/a.png")}"#, Some("url(\"https://x.example/a.png\")")),
        (r"a{background:image-s\65 t('/a.png' 1x)}", Some("image-set('/a.png')")),
        (r#"@\69mport "theme.css";"#, Some("an @import")),
        (r"a{background:\75 rl(data:image/png;base64,AA);mask:u\72 l(#mask)}", None),
    ] {
        assert_eq!(css_loads(css).as_deref(), says, "{css}");
    }
}

#[test]
fn line_ends_are_the_parsers_and_a_nul_is_refused() {
    // The HTML parser reads \r\n and \r as \n before it hashes an inline element: the hash is of
    // the text as written into the document, which has none.
    const CRLF: Component = note("export function f() {\r\n  return 1;\r}\r\n", &[]);
    let (js, ..) = script(&[CRLF], &["note"]).unwrap();
    assert!(js.contains('\r'));
    let text = inline_text("script", js.clone()).unwrap();
    assert!(!text.contains('\r'));
    assert_eq!(crate::security::hash_source(&text), crate::security::hash_source(&js.replace("\r\n", "\n").replace('\r', "\n")));
    assert!(text.contains("function f() {\n  return 1;\n}\n"), "{text}");
    let error = inline_text("style", "a{}\0".into()).err().unwrap();
    assert!(error.contains("its stylesheet holds a NUL"), "{error}");
}

#[test]
#[should_panic(
    expected = "corten: the view item: Ui::connects names an origin, and Ui::view writes a document that loads nothing"
)]
fn a_written_view_declares_no_origin() {
    let _ = Ui::view("item", ORIGIN, &[], page(html! { <p>"x"</p> })).connects("https://api.cards.example");
}

#[test]
fn markup_that_loads_or_styles_inline_is_refused() {
    for (markup, says) in [
        (r#"<img src="https://cdn.example/a.png" alt="">"#, "loads \"https://cdn.example/a.png\" (src)"),
        (r#"<video poster="/a.jpg"></video>"#, "(poster)"),
        (r#"<img srcset="/a.png 2x" alt="">"#, "(srcset)"),
        (r#"<p style="color: red">Red</p>"#, "style attribute"),
        (r#"<link rel="icon" href="/favicon.ico">"#, "a <link>"),
        (r#"<IFRAME title="x"></IFRAME>"#, "a <iframe>"),
        (r#"<script>alert(1)</script>"#, "a <script>"),
        (r#"<style>p{}</style>"#, "a <style>"),
        (r#"<template><img src='/a.png' alt=""></template>"#, "(src)"),
        // In SVG an image, a filter's image and a use load their href, and a presentation
        // attribute its url(..), as a stylesheet does.
        (r#"<svg><image href="https://cdn.example/a.png"></image></svg>"#, "loads \"https://cdn.example/a.png\" (href)"),
        (
            r#"<svg><filter id="f"><feImage href="https://cdn.example/a.png"></feImage></filter></svg>"#,
            "loads \"https://cdn.example/a.png\" (href)",
        ),
        (r#"<svg><use href="https://cdn.example/s.svg#i"></use></svg>"#, "loads \"https://cdn.example/s.svg#i\" (href)"),
        (r#"<svg><image xlink:href="/a.png"></image></svg>"#, "loads \"/a.png\" (xlink:href)"),
        (r#"<svg><rect fill="url(https://cdn.example/p.svg#g)"></rect></svg>"#, "loads url(https://cdn.example/p.svg#g) (fill)"),
        (r#"<svg><rect stroke="&#117;rl(/p.svg#g)"></rect></svg>"#, "loads url(/p.svg#g) (stroke)"),
        // A followed link's pings and an attribution source are requests, whatever they name.
        (r#"<a href="https://cards.example/x" ping="https://x.example/p">x</a>"#, "loads \"https://x.example/p\" (ping)"),
        (r#"<a href="https://cards.example/x" PING="">x</a>"#, "loads \"\" (ping)"),
        (
            r#"<img src="data:image/png;base64,AA" attributionsrc="https://x.example/a" alt="">"#,
            "loads \"https://x.example/a\" (attributionsrc)",
        ),
        (r#"<a href="https://cards.example/x" attributionsrc>x</a>"#, "(attributionsrc)"),
        // A refresh navigates the host's frame, where the policy does not reach.
        (r#"<meta http-equiv="refresh" content="0;url=https://x.example/">"#, "<meta http-equiv=\"refresh\">"),
        (r#"<meta HTTP-EQUIV=" Refresh " content="5">"#, "<meta http-equiv=\"refresh\">"),
        (r#"<meta http-equiv="&#82;efresh" content="5">"#, "<meta http-equiv=\"refresh\">"),
        (r#"<svg><title><meta http-equiv=refresh content=0></title></svg>"#, "<meta http-equiv=\"refresh\">"),
    ] {
        let error = written(&[], crate::raw(markup)).err().unwrap_or_else(|| panic!("{markup} was not refused"));
        assert!(error.contains(says), "{markup}: {error}");
    }
    // A data: URL is not fetched, and what a comment or a value says is not markup.
    let fine =
        r#"<img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=" alt=""><!-- <img src="/x"> --><p title="<img src='/x'>">x</p>"#;
    assert!(written(&[], crate::raw(fine)).is_ok());
    // Nor is SVG's data: image, a reference to the document's own element, or a link's address.
    let svg = r##"<svg><image href="data:image/png;base64,AA"></image><filter id="f"><feImage href="data:image/png;base64,AA"></feImage></filter><use href="#i"></use><rect fill="url(#g)" stroke="url(&#39;#g&#39;)"></rect><a href="https://cards.example/x"><text title="url(/x)">x</text></a></svg>"##;
    assert!(written(&[], crate::raw(svg)).is_ok(), "{:?}", written(&[], crate::raw(svg)).err());
    // A form's address is the one request the check lets stand: the policy refuses its post.
    let form = r#"<form action="https://x.example/f"><button formaction="https://x.example/g">Go</button></form>"#;
    assert!(written(&[], crate::raw(form)).is_ok(), "{:?}", written(&[], crate::raw(form)).err());
    // Another <meta> is not a refresh.
    let meta = r#"<meta name="description" content="refresh"><meta http-equiv="content-language" content="en">"#;
    assert!(written(&[], crate::raw(meta)).is_ok(), "{:?}", written(&[], crate::raw(meta)).err());
}

/// The markups of \`cases\` that a view's document is not refused for with an error that says its
/// text, all of them, so a failure names each.
fn not_refused<'a>(cases: &[(&'a str, &str)]) -> Vec<&'a str> {
    cases
        .iter()
        .filter(|(markup, says)| !written(&[], crate::raw(*markup)).err().is_some_and(|error| error.contains(says)))
        .map(|(markup, _)| *markup)
        .collect()
}

/// The markups of \`fine\` a view's document is refused for, with the error.
fn refused(fine: &[&str]) -> Vec<String> {
    fine.iter().filter_map(|markup| written(&[], crate::raw(*markup)).err().map(|error| format!("{markup}: {error}"))).collect()
}

#[test]
fn markup_read_as_text_in_html_and_as_elements_in_svg_is_read_both_ways() {
    let missed = not_refused(&[
        // In an <svg> a <textarea> or a <title> holds elements, which load.
        (r#"<svg><textarea><image href="https://x.example/a.png"></image></textarea></svg>"#, "(href)"),
        (r#"<svg><title><img src="https://x.example/a.png" alt=""></title></svg>"#, "(src)"),
        (r#"<math><xmp><img src="https://x.example/a.png" alt=""></xmp></math>"#, "(src)"),
        // In HTML they hold text to their end tag, which no comment or quote hides, and a
        // <noscript> does too, since a view runs scripts.
        (r#"<noscript><!--</noscript><img src="https://x.example/a.png" alt="">--></noscript>"#, "(src)"),
        (r#"<textarea><a title="</textarea><img src='https://x.example/a.png' alt=''>"></textarea>"#, "(src)"),
        // Read one way in HTML and the other in SVG, in one document.
        (r#"<title><!--</title><svg><title><img src="https://x.example/a.png" alt=""></title></svg>--></title>"#, "(src)"),
        // Only "</title" and a space, "/" or ">" ends one.
        (r#"<title></titles a="</title><img src='https://x.example/a.png' alt=''>"></title>"#, "(src)"),
        // In SVG a CDATA section is text to "]]>"; in HTML a comment to ">".
        (r#"<svg><![CDATA[<a title="]]><img src="https://x.example/a.png" alt="">">]]></svg>"#, "(src)"),
        (r#"<![CDATA[ x ]]><img src="https://x.example/a.png" alt="">"#, "(src)"),
        // "<?" and "<!" start a comment to ">", and an end tag's quoted values are read.
        (r#"<?<a title='><img src="https://x.example/a.png" alt="">'>"#, "(src)"),
        (r#"<!x <a title='><img src="https://x.example/a.png" alt="">'>"#, "(src)"),
        (r#"</x a="<b title='">'<img src="https://x.example/a.png" alt="">'>"#, "(src)"),
        // An attribute's name may start with "=".
        (r#"<p =' ><img src="https://x.example/a.png" alt="">'>x</p>"#, "(src)"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let fine = [
        // An end tag's attributes are read and dropped, and what a comment or a value says is not markup.
        r#"<p>x</p title='<img src="https://x.example/a.png" alt="">'><!-- <img src="/x"> -->"#,
        r#"<svg><title>A chart</title><text>x</text></svg><textarea>&lt;img src="/x"&gt;</textarea>"#,
    ];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn every_candidate_of_a_srcset_and_an_old_background_are_read() {
    let missed = not_refused(&[
        (
            r#"<img srcset="data:image/png;base64,AA 1x, https://x.example/a.png 2x" alt="">"#,
            "loads \"https://x.example/a.png\" (srcset)",
        ),
        (r#"<img srcset="data:image/png;base64,AA,, /a.png 2x" alt="">"#, "loads \"/a.png\" (srcset)"),
        (r#"<img srcset="data:image/png;base64,AA (x, y), /a.png" alt="">"#, "loads \"/a.png\" (srcset)"),
        (r#"<picture><source srcset="data:image/png;base64,AA 1x,/a.png 2x"><img alt=""></picture>"#, "(srcset)"),
        (
            r#"<table background="https://x.example/a.png"><tr><td>x</td></tr></table>"#,
            "loads \"https://x.example/a.png\" (background)",
        ),
        (r#"<table><tr><td background="/a.png">x</td></tr></table>"#, "(background)"),
        // An href loads on any element but a link.
        (r#"<svg><linearGradient id="g" href="https://x.example/g.svg#g"></linearGradient></svg>"#, "(href)"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let fine = [
        // A comma inside a URL is the URL's; only a space ends it.
        r#"<img srcset="data:image/png;base64,AA 1x, data:image/png;base64,AB 2x" alt="">"#,
        r#"<img srcset="data:image/svg+xml,a,b,https://x.example/a.png 2x" alt="">"#,
        r#"<img srcset="" src="data:image/png;base64,AA" alt="">"#,
        r#"<table background="data:image/png;base64,AA"><tr><td>x</td></tr></table>"#,
        r##"<svg><linearGradient id="h" href="#g"></linearGradient><a href="https://cards.example/x"><text>x</text></a></svg>"##,
    ];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn a_character_reference_the_scan_does_not_read_is_refused() {
    let missed = not_refused(&[
        (r#"<svg><rect fill="url&lpar;https://x.example/a.png)"></rect></svg>"#, "the character reference &lpar; in fill"),
        (r#"<svg><rect mask="&bsol;75 rl(https://x.example/a.png)"></rect></svg>"#, "&bsol; in mask"),
        // A reference without its ";" is read too, and none hides a candidate's end.
        (r#"<svg><rect fill="&amp\75 rl(https://x.example/a.png)"></rect></svg>"#, "&amp in fill"),
        (r#"<img srcset="data:image/png;base64,AA&NewLine;https://x.example/a.png 2x" alt="">"#, "&NewLine; in srcset"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let error = written(&[], crate::raw(r#"<svg><rect fill="url&lpar;#g)"></rect></svg>"#)).err().unwrap();
    assert!(error.contains("write the character itself or a numeric reference"), "{error}");
    // The references Corten writes, and numeric ones, are read; a link's address is not checked.
    let fine = [
        r#"<svg><rect fill="url(&quot;#g&quot;)" stroke="&#117;rl(#g)"></rect><a href="https://cards.example/?a=1&b=2"><text>x</text></a></svg>"#,
    ];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn a_comment_ends_where_the_tokenizer_ends_it() {
    let missed = not_refused(&[
        (r#"<!--><img src="https://x.example/a.png" alt=""><!-- -->"#, "(src)"),
        (r#"<!---><img src="https://x.example/a.png" alt=""><!-- -->"#, "(src)"),
        (r#"<!-- x --!><img src="https://x.example/a.png" alt=""><!-- -->"#, "(src)"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let fine = [r#"<!-- <img src="/x"> --><!----><!-- --- <img src="/x"> -- ---><!-- <!-- <img src="/x"> -->"#];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn a_data_url_loads_only_where_the_policy_allows_an_image() {
    // The policy allows data: only as an image or a font: not a video, an audio or a text track,
    // an object's data, or a document an href or a paint server names.
    let missed = not_refused(&[
        (r#"<video src="data:video/mp4;base64,AA"></video>"#, "loads \"data:video/mp4;base64,AA\" (src)"),
        (r#"<audio src="data:audio/wav;base64,AA"></audio>"#, "(src)"),
        (r#"<video><source src="data:video/mp4;base64,AA"></video>"#, "(src)"),
        (r#"<video><track src="data:text/vtt,WEBVTT"></video>"#, "(src)"),
        // A <source> in a <picture> loads its srcset, never its src.
        (r#"<picture><source src="data:image/png;base64,AA"><img alt=""></picture>"#, "(src)"),
        (r#"<div data="data:image/png;base64,AA"></div>"#, "(data)"),
        (r#"<svg><use href="data:image/svg+xml,x#i"></use></svg>"#, "(href)"),
        (r#"<svg><linearGradient id="g" xlink:href="data:image/svg+xml,x#g"></linearGradient></svg>"#, "(xlink:href)"),
        // An image's href is fetched as an image, so a reference is not one.
        (r##"<svg><image href="#x"></image></svg>"##, "loads \"#x\" (href)"),
        (r##"<svg><filter id="f"><feImage href="#x"></feImage></filter></svg>"##, "(href)"),
        // A paint server, a filter, a clip path or a marker names an element, not an image.
        (r#"<svg><rect fill="url(data:image/svg+xml,x#g)"></rect></svg>"#, "loads url(data:image/svg+xml,x#g) (fill)"),
        (r#"<svg><rect stroke="url(&#39;data:image/svg+xml,x&#39;)"></rect></svg>"#, "(stroke)"),
        (r#"<svg><rect filter="url(data:image/svg+xml,x#f)"></rect></svg>"#, "(filter)"),
        (r#"<svg><rect clip-path="url(data:image/svg+xml,x#c)"></rect></svg>"#, "(clip-path)"),
        (r#"<svg><path marker-start="url(data:image/svg+xml,x#m)"></path></svg>"#, "(marker-start)"),
        // A mask with a fragment names a <mask> in another document; a cursor is an image.
        (r#"<svg><rect mask="url(data:image/svg+xml,x#m)"></rect></svg>"#, "(mask)"),
        (r#"<svg><rect cursor="url(#c)"></rect></svg>"#, "(cursor)"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let fine = [
        r#"<img src="data:image/png;base64,AA" alt=""><input type="image" src="data:image/png;base64,AA" alt="Go">"#,
        r#"<math><mglyph src="data:image/png;base64,AA"></mglyph></math><video poster="data:image/png;base64,AA"></video>"#,
        r#"<picture><source srcset="data:image/png;base64,AA 2x"><img alt=""></picture><div background="data:image/png;base64,AA"></div>"#,
        r##"<svg><image href="data:image/png;base64,AA"></image><filter id="f"><feImage xlink:href="data:image/png;base64,AA"></feImage></filter><use href="#i"></use><linearGradient id="h" href="#g"></linearGradient><rect fill="url(#g)" stroke="url(#g)" filter="url(#f)" clip-path="url(#c)" marker-start="url(#m)" mask="url(data:image/png;base64,AA)" cursor="url(data:image/png;base64,AA)"></rect></svg>"##,
    ];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn what_an_svg_animation_sets_is_read_as_the_attribute_it_sets() {
    let missed = not_refused(&[
        // What an href may name depends on its element, which the check does not follow.
        (
            r#"<svg><image href="data:image/png;base64,AA"><set attributeName="href" to="https://x.example/a.png"></set></image></svg>"#,
            "sets href",
        ),
        (
            r##"<svg><use href="#a"><animate attributeName="xlink:href" values="#a;https://x.example/s.svg#b"></animate></use></svg>"##,
            "sets xlink:href",
        ),
        (
            r#"<svg><rect><animate attributeName="fill" from="url(#a)" to="url(https://x.example/p.svg#g)"></animate></rect></svg>"#,
            "sets fill to url(https://x.example/p.svg#g) (to)",
        ),
        (r#"<svg><rect><animate attributeName="fill" by="url(data:image/svg+xml,x#g)"></animate></rect></svg>"#, "(by)"),
        (
            r#"<svg><rect><animate attributeName="stroke" values="red;url(/p.svg#g);blue"></animate></rect></svg>"#,
            "sets stroke to url(/p.svg#g) (values)",
        ),
        (r#"<svg><rect><set attributeName="filter" from="url(&#47;f.svg#f)"></set></rect></svg>"#, "(from)"),
        (r#"<svg><rect><animateColor attributeName="fill" to="url(/p.svg#g)"></animateColor></rect></svg>"#, "(to)"),
        (r#"<svg><rect><animateTransform attributeName="mask" to="url(/m.svg#m)"></animateTransform></rect></svg>"#, "(to)"),
        (r#"<svg><rect><set attributeName="fill" to="url&lpar;/p.svg#g)"></set></rect></svg>"#, "&lpar; in to"),
    ]);
    assert!(missed.is_empty(), "not refused: {missed:#?}");
    let fine = [
        r##"<svg><rect><animate attributeName="fill" values="red;url(#g);blue"></animate><set attributeName="x" to="10"></set><animateTransform attributeName="transform" type="rotate" from="0" to="360"></animateTransform><animateMotion path="M0 0 L10 10"></animateMotion><animate attributeName="cursor" to="url(data:image/png;base64,AA)"></animate><set href="#r" attributeName="width" to="5"></set></rect></svg>"##,
    ];
    assert_eq!(refused(&fine), Vec::<String>::new());
}

#[test]
fn a_stylesheet_url_is_read_by_the_property_it_is_in() {
    for (css, says) in [
        // A paint server, a filter, a clip path or a marker names an element, not an image.
        ("a{fill:url(data:image/svg+xml,x#g)}", Some("url(data:image/svg+xml,x#g)")),
        ("a{stroke:url(\"data:image/svg+xml,x#g\")}", Some("url(\"data:image/svg+xml,x#g\")")),
        ("a{filter:url(data:image/svg+xml,x#f)}", Some("url(data:image/svg+xml,x#f)")),
        ("a{-webkit-clip-path:url(data:image/svg+xml,x#c)}", Some("url(data:image/svg+xml,x#c)")),
        ("a{marker-end:url(data:image/svg+xml,x#m)}", Some("url(data:image/svg+xml,x#m)")),
        (r"a{fill:u\72 l(data:image/svg+xml,x#g)}", Some("url(data:image/svg+xml,x#g)")),
        ("a{mask:url(data:image/svg+xml,x#m)}", Some("url(data:image/svg+xml,x#m)")),
        // An image is fetched as one, so a reference is not one.
        ("a{background-image:url(#x)}", Some("url(#x)")),
        ("@font-face{font-family:F;src:url(#f)}", Some("url(#f)")),
        // A custom property's value goes wherever a var() puts it.
        ("a{--icon:url(data:image/png;base64,AA)}", Some("url(data:image/png;base64,AA)")),
        // src() and image() name a URL as url() does, and one a var() gives is not read.
        ("a{background:src(\"https://x.example/a.png\")}", Some("src(\"https://x.example/a.png\")")),
        ("a{background:src(var(--u))}", Some("src(var(..)")),
        ("a{background:image(\"https://x.example/a.png\")}", Some("image(\"https://x.example/a.png\")")),
        ("a{background:image(ltr \"/a.png\", red)}", Some("image(\"/a.png\")")),
        ("a{background:image-set(var(--u) 1x)}", Some("image-set(var(..)")),
        // Nor what a function of the stylesheet's own gives.
        ("a{background:image-set(--pick(1) 1x)}", Some("image-set(--pick(..)")),
    ] {
        assert_eq!(css_loads(css).as_deref(), says, "{css}");
    }
    for css in [
        "@font-face{font-family:F;src:url(data:font/woff2;base64,AA) format(\"woff2\")}",
        "a{background-image:url(data:image/png;base64,AA);list-style:url(data:image/png;base64,AA);cursor:url(data:image/png;base64,AA),auto}",
        "a{content:url(data:image/png;base64,AA);border-image-source:url(data:image/png;base64,AA)}",
        "a{fill:url(#g);stroke:url(\"#g\");filter:url(#f);clip-path:url(#c);marker:url(#m);mask:url(#m);mask-image:url(data:image/png;base64,AA)}",
        "a:hover{background:image(\"data:image/png;base64,AA\", red);background:src(\"data:image/png;base64,AA\")}",
        "@media (min-width:1px){a{background:url(data:image/png;base64,AA)}}a{color:red;&:hover{fill:url(#g)}}",
    ] {
        assert_eq!(css_loads(css), None, "{css}");
    }
}

#[test]
fn a_document_of_many_unclosed_elements_is_read_in_time_in_proportion_to_its_length() {
    // Each of these read on to the document's end from every element, in the square of its length.
    let started = std::time::Instant::now();
    for markup in [
        "<textarea>".repeat(20_000),
        "<![CDATA[>".repeat(20_000),
        "<svg><title>".repeat(10_000),
        "<!-- -->".repeat(20_000),
        format!("{}{}", "<textarea><p>".repeat(10_000), "</textarea>".repeat(10_000)),
    ] {
        assert!(written(&[], crate::raw(&markup)).is_ok(), "{}", &markup[..40]);
    }
    let took = started.elapsed();
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn markup_whose_readings_read_the_same_tags_again_is_refused_in_time() {
    // Each reading starts after a "]]>" or at a "</textarea" and reads a tag whose quoted values
    // hide every later one, on to the document's end: in the square of its length, read whole.
    let started = std::time::Instant::now();
    for markup in
        [format!("<![CDATA[><a' z='{}", "]]><![CDATA[><a' z='".repeat(20_000)), "<textarea><a' z='</textarea>".repeat(20_000)]
    {
        let error = written(&[], crate::raw(&markup)).err().unwrap_or_else(|| panic!("{} was not refused", &markup[..40]));
        assert!(error.contains("reads of its length to check"), "{error}");
    }
    let took = started.elapsed();
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn nested_images_are_read_in_time_in_proportion_to_their_length() {
    // Each image(..) or image-set(..) read on to its close, past every one nested in it.
    let started = std::time::Instant::now();
    let css = format!("a{{background:{}}}", "image(".repeat(50_000));
    assert_eq!(css_loads(&css), None);
    let markup = format!("<svg><rect fill=\"{}\"></rect></svg>", "image-set(".repeat(50_000));
    assert!(written(&[], crate::raw(&markup)).is_ok(), "{:?}", written(&[], crate::raw(&markup)).err());
    let took = started.elapsed();
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn an_animation_is_read_in_time_in_proportion_to_its_length() {
    // Its target, read once for each part of its values or each value it sets, would take time in
    // the target's length times theirs.
    let started = std::time::Instant::now();
    let target = "x".repeat(100_000);
    for markup in [
        format!("<svg><set attributeName=\"{target}\" values=\"{}\"></set></svg>", ";".repeat(100_000)),
        format!("<svg><set attributeName=\"{target}\"{}></set></svg>", " to=\"1\"".repeat(30_000)),
    ] {
        let error = written(&[], crate::raw(&markup)).err();
        assert!(error.is_none(), "{:?}", error.map(|e| e.chars().take(200).collect::<String>()));
    }
    let took = started.elapsed();
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn a_script_module_none_of_the_components_has_is_refused() {
    let error = written(&[], html! { <AppCard title="Bolt" /> }).err().unwrap();
    assert!(error.contains("the script module app_card, which none of its components has"), "{error}");
    // A stylesheet that reads a custom property no listed one declares, as for components.css.
    let error = written(&[AppGapped], html! { <AppGapped /> }).err().unwrap();
    assert!(error.contains("var(--app-missing)"), "{error}");
}

#[test]
fn a_handler_that_needs_a_module_the_document_lacks_is_refused() {
    for (module, says) in [
        (crate::script::FORMAT_MODULE, "a format"),
        (crate::script::FIELD_MODULE, "a form's field"),
        (crate::script::UPLOAD_MODULE, "an upload's progress"),
        (crate::script::PART_MODULE, "a part to read now"),
    ] {
        let error = script(&[], &[module]).err().unwrap();
        assert!(error.contains(says), "{module}: {error}");
    }
}

/// A script named `note` with `text`, importing `uses`.
const fn note(text: &'static str, uses: &'static [&'static str]) -> Component {
    Component {
        name: "Note",
        script: Some(
            crate::__script_literal!({ name: "note", file: "note.js", source: text, handlers: &[], events: &[], imports: uses, }, &[]),
        ),
        style: None,
        event: None,
        view: None,
        anchor: &0,
    }
}

/// A view with one class, `Row`.
const ROW: Component = Component {
    name: "Row",
    script: None,
    style: None,
    event: None,
    view: Some(ViewDef { class: "Row", js: "export class Row{constructor(el){this.el=el}}\n", ts: "" }),
    anchor: &0,
};

fn its_script(component: &Component) -> &Script {
    component.script.as_ref().unwrap()
}

#[test]
fn a_module_becomes_a_function_body() {
    const SOURCE: &str = "import { keep, ready as r } from \"corten\";\nimport { call } from 'corten/host'\nimport { Row, rows } from \"corten/views\";\nconst note = 'export function no() {} import { x } from \"corten\"';\nexport function save(a) { return keep(() => a); }\nexport async function load() { await r; }\nfunction own() {}\n";
    let (body, exports) = inline(its_script(&note(SOURCE, &[])), &[ROW.view.unwrap()]).unwrap();
    // `export` as a key or a member is not an export.
    const KEYS: Component = note("export function f(a) { return { export: a.export, b: a?.export }; }\n", &[]);
    assert_eq!(inline(its_script(&KEYS), &[]).unwrap().1, ["f"]);
    // A kept comment that ends in a `.` (a licence) does not hide the statement after it.
    const LICENSED: Component = note("//! Copyright Acme Inc.\nexport function f() {}\n", &[]);
    let (licensed, named) = inline(its_script(&LICENSED), &[]).unwrap();
    assert_eq!((licensed.as_str(), named), ("//! Copyright Acme Inc.\nfunction f() {}\n", vec!["f".to_string()]));
    const LICENSED_IMPORT: Component =
        note("//! Copyright Acme Inc.\nimport { keep } from \"corten\";\nexport function f() {}\n", &[]);
    let (licensed, _) = inline(its_script(&LICENSED_IMPORT), &[]).unwrap();
    assert!(licensed.starts_with("//! Copyright Acme Inc.\nconst { keep } = __corten;\n"), "{licensed}");
    // Nor does a number's decimal point.
    const DECIMAL: Component = note("const n = 1.\nexport function f() {}\n", &[]);
    let (decimal, named) = inline(its_script(&DECIMAL), &[]).unwrap();
    assert_eq!((decimal.as_str(), named), ("const n = 1.\nfunction f() {}\n", vec!["f".to_string()]));
    // A name of underscores is no number, so `_.export` is a member.
    const UNDERSCORE: Component = note("const v = _.export\nfunction g() {}\nexport function f() {}\n", &[]);
    let (underscore, named) = inline(its_script(&UNDERSCORE), &[]).unwrap();
    assert_eq!((underscore.as_str(), named), ("const v = _.export\nfunction g() {}\nfunction f() {}\n", vec!["f".to_string()]));
    assert_eq!(
        body,
        "const { keep, ready: r } = __corten;\nconst { call } = __corten;\nconst { Row, rows } = __corten_views;\nconst note = 'export function no() {} import { x } from \"corten\"';\nfunction save(a) { return keep(() => a); }\nasync function load() { await r; }\nfunction own() {}\n"
    );
    assert_eq!(exports, ["save", "load"]);
    // The views module, before the module, when a script imports it.
    const VIEWING: Component =
        note("import { Row, rows } from \"corten/views\";\nexport function f(el) { return rows(el, Row); }\n", &[]);
    let (js, modules, views) = script(&[VIEWING, ROW], &["note"]).unwrap();
    assert_eq!(modules, ["note"]);
    let at = js.find("const __corten_views=(()=>{").expect("the views module");
    assert!(js[at..].contains("class Row{constructor(el){this.el=el}}\nreturn{rows,view,Row}})();\n"), "{js}");
    assert!(js[at..].find("__corten.register(\"note\"").unwrap() == views, "{js}");
}

#[test]
fn forms_a_function_cannot_hold_and_modules_the_document_lacks_are_refused() {
    for (source, says) in [
        ("export default function f() {}", "an export that is not a function"),
        ("const a = 1;\nexport { a };", "an export that is not a function"),
        ("export const LIMIT = 3;", "an export that is not a function"),
        ("export class Box {}", "an export that is not a function"),
        ("export { keep } from \"corten\";", "a re-export from \"corten\""),
        ("export * as c from \"corten\";", "a re-export from \"corten\""),
        ("import keep from \"corten\";", "not by name"),
        ("import * as c from \"corten\";", "not by name"),
        ("import \"corten\";", "not by name"),
        ("import { keep } from \"./other.js\";", "an import from \"./other.js\""),
        ("import { shortcut } from \"corten/keys\";", "an import from \"corten/keys\""),
        ("import { RowToggled } from \"corten/events\";", "an import from \"corten/events\""),
        ("import { navigate } from \"corten\";", "an import of navigate from \"corten\""),
        ("import { register } from \"corten\";", "an import of register from \"corten\""),
        ("import { Gone } from \"corten/views\";", "an import of Gone from \"corten/views\""),
        ("export function f() { return import(\"./x.js\"); }", "a dynamic import of \"./x.js\""),
        ("export function f(n) { return import(n); }", "a dynamic import (import(..))"),
        ("export function f() { return import.meta.url; }", "import.meta"),
    ] {
        let script = Box::leak(Box::new(note(Box::leak(source.to_string().into_boxed_str()), &[])));
        let error = inline(its_script(script), &[]).err().unwrap_or_else(|| panic!("{source} was not refused"));
        assert!(error.starts_with("note.js has ") && error.contains(says), "{source}: {error}");
    }
    // A module the macros noted it imports (corten/keys is `corten-keys`), named by what it imports.
    const KEYED: Component = note("export function f() {}", &["corten-keys"]);
    let error = script(&[KEYED], &["note"]).err().unwrap();
    assert!(error.contains("note.js imports \"corten/keys\""), "{error}");
    const SIBLING: Component = note("export function f() {}", &["other"]);
    let error = script(&[SIBLING], &["note"]).err().unwrap();
    assert!(error.contains("note.js imports the script ./other.js"), "{error}");
    // corten/host is in the document.
    const HOSTED: Component = note("import { shown } from \"corten/host\";\nexport function f() { shown; }", &["corten-host"]);
    assert!(script(&[HOSTED], &["note"]).is_ok());
}

#[test]
fn text_that_would_end_an_inline_element_early_is_refused() {
    for end in ["</script>", "</SCRIPT", "</style", "</Style>", "<!--"] {
        for element in ["script", "style"] {
            let error = ends_early(element, &format!("a {end} b")).err().unwrap_or_else(|| panic!("{element}: {end}"));
            assert!(error.contains(&format!("inline <{element}> early")), "{error}");
        }
    }
    assert!(ends_early("script", "if (a < b && c </ d) {}").is_ok());
    // The view runtime itself holds none of them.
    assert!(script(&[], &[]).is_ok());
}

#[derive(crate::json::FromJson)]
struct ItemId {
    #[allow(dead_code)]
    id: String,
}

#[derive(crate::json::ToJson)]
struct Item {
    id: String,
    title: String,
}

#[derive(crate::Route)]
#[route("/mcp")]
struct Mcp;

/// The endpoint serves a view's document as written, with no `_meta.ui.csp`: it loads nothing.
#[tokio::test]
async fn the_endpoint_serves_the_document_as_written() {
    let card = || page(html! { <AppCard title="Bolt" /> });
    let expected = document("item", ORIGIN, &[AppCard], &card()).unwrap().html;
    let tools = Tools::new("cards", "1.0")
        .read_tool("items.get", "An item", |(), input: ItemId| async move { Ok(Item { id: input.id, title: "Bolt".into() }) })
        .ui(Ui::view("item", ORIGIN, &[AppCard], card()).shows("items.get"));
    let app = crate::App::new(crate::Routes::new()).api::<Mcp>(|api| api.route::<Mcp>(tools.route())).router();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/read", "params": { "uri": "ui://cards/item" } });
    let req = Request::post("/mcp").header("content-type", "application/json").body(Body::from(body.to_string())).unwrap();
    let res = app.oneshot(req).await.unwrap();
    let read: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let content = &read["result"]["contents"][0];
    assert_eq!(content["text"], expected);
    assert_eq!(content["mimeType"], "text/html;profile=mcp-app");
    assert!(content.get("_meta").is_none(), "{content}");
}

#[test]
#[should_panic(expected = "corten: the view item: it has a data-patch form")]
fn ui_view_panics_naming_the_view() {
    let _ = Ui::view("item", ORIGIN, &[], page(html! { <form method="post" data-patch></form> }));
}

/// `Types::tools` declares each tool's input and output in `corten/tools`, by name.
#[test]
fn the_tools_types_are_declared_by_name() {
    let tools = Tools::new("cards", "1.0")
        .read_tool("items.get", "An item", |(), input: ItemId| async move { Ok(Item { id: input.id, title: "Bolt".into() }) });
    let ts = crate::types::Types::new().tools(&tools).typescript();
    assert!(ts.contains("export interface ItemId {\n  id: string;\n}"), "{ts}");
    assert!(ts.contains("export interface Item {\n  id: string;\n  title: string;\n}"), "{ts}");
    assert!(
        ts.contains("declare module \"corten/tools\" {\n  interface Tools {\n    \"items.get\": { input: ItemId; output: Item };\n  }\n}\n"),
        "{ts}"
    );
    assert!(ts.ends_with("\nexport {};\n"), "{ts}");
}

/// On a page, `corten/host` is served as the others Corten's modules a script imports are, and
/// preloaded with the script that imports it.
#[test]
fn a_page_serves_corten_host_to_the_scripts_that_import_it() {
    let assets = crate::assets::Assets::build(None, &[AppCard], "/assets").unwrap();
    let (tag, ..) = assets.module("app_card").unwrap();
    assert!(tag.contains("corten-host.js"), "{tag}");
}
