use crate::{
    html,
    prelude::*,
    script::{self, __private::scoped},
};

script::script!(mod shared = "shared.js");

const X: script::__private::Owner = &Some("x");

#[test]
fn a_href_ref_value_uses_the_same_wire_as_text() {
    for url in ["/?order=up", "/?order=up&page=2"] {
        let route = crate::Local::parse(url).unwrap();
        let route: &dyn crate::Href = &route;
        let mut written = " data-ref-value='".to_owned();
        let mut expected = written.clone();
        script::RefValue::write_value(&route, &mut written);
        script::RefValue::write_value(url, &mut expected);
        assert_eq!(written, expected);
    }
}

/// A handler's `string` takes what `href={..}` takes: a link a component was given as a
/// `&dyn Href` or a box, an enum of links and a place on a page, each written as its route is.
#[test]
fn a_string_parameter_takes_any_link() {
    #[derive(Route)]
    #[route("/items/{id}")]
    struct Item<'a> {
        id: &'a str,
        q: Option<&'a str>,
    }
    #[derive(Id)]
    struct LinkedPlaceId;
    #[derive(Href)]
    enum Screen<'a> {
        Item(Item<'a>),
    }
    fn written(link: impl script::Arg<script::ts::String>) -> String {
        let mut out = String::new();
        link.write_arg(&script::__private::Ctx::UNSCOPED, &mut out);
        out
    }
    let item = || Item { id: "a b", q: Some("'x'&<") };
    let url = r#""/items/a%20b?q=%27x%27%26%3C""#;
    assert_eq!(written(item()), url);
    assert_eq!(written(&item() as &dyn Href), url);
    assert_eq!(written(&item() as &(dyn Href + Send + Sync)), url);
    assert_eq!(written(Box::new(item()) as Box<dyn Href>), url);
    assert_eq!(written(Screen::Item(item())), url);
    assert_eq!(written(Item { id: "7", q: None }.at(LinkedPlaceId)), r##""/items/7#linked-place""##);
    assert_eq!(written(crate::Local::parse("/a?b=1&c='").unwrap()), r#""/a?b=1&amp;c=&#39;""#);
}

#[derive(Route)]
#[route("/kits/{id}", prefetch = false)]
struct Kit<'a> {
    id: &'a str,
    q: Option<&'a str>,
}

#[derive(Id)]
struct KitPartsId;

#[derive(Href)]
enum KitScreen<'a> {
    Kit(Kit<'a>),
}

/// Hands each link it is given to its script: a prop that is not `Copy` arrives as a reference.
#[component(js)]
fn LinkOpener<'a, R: Route, L: Href, C: Href + Copy>(
    kit: Kit<'a>,
    route: R,
    held: &'a dyn Href,
    boxed: Box<dyn Href + 'a>,
    screen: KitScreen<'a>,
    place: crate::route::At<'a, Kit<'a>, KitPartsId>,
    local: crate::Local,
    uri: http::Uri,
    elsewhere: crate::route::Elsewhere<'a>,
    link: L,
    copied: C,
) -> impl Render {
    html! {
        <div>
            <i on:click={js::open(kit)}></i>
            <i on:click={js::open(route)}></i>
            <i on:click={js::open(held)}></i>
            <i on:click={js::open(boxed)}></i>
            <i on:click={js::open(screen as &dyn Href)}></i>
            <i on:click={js::open(place)}></i>
            <i on:click={js::open(local)}></i>
            <i on:click={js::open(uri)}></i>
            <i on:click={js::open(elsewhere)}></i>
            <i on:click={js::open(link as &dyn Href)}></i>
            <i on:click={js::open(copied)}></i>
        </div>
    }
}

#[test]
fn a_component_hands_each_link_it_is_given_to_its_script() {
    let kit = || Kit { id: "a b", q: Some("'&<") };
    let uri = http::Uri::from_static("https://example.com/p?a=1&b='2");
    let (held, page) = (kit(), kit());
    let html = LinkOpener {
        kit: kit(),
        route: kit(),
        held: &held,
        boxed: Box::new(kit()),
        screen: KitScreen::Kit(kit()),
        place: page.at(KitPartsId),
        local: crate::Local::parse("/a?b=1&c='").unwrap(),
        uri: uri.clone(),
        elsewhere: crate::route::Elsewhere::at(&uri, "fees"),
        link: KitScreen::Kit(kit()),
        copied: &held as &dyn Href,
    }
    .to_html();
    let url = "/kits/a%20b?q=%27%26%3C";
    let place = format!("{url}#kit-parts");
    let expected: String = [
        url,
        url,
        url,
        url,
        url,
        &place,
        "/a?b=1&amp;c=&#39;",
        "https://example.com/p?a=1&amp;b=&#39;2",
        "https://example.com/p?a=1&amp;b=&#39;2#fees",
        url,
        url,
    ]
    .iter()
    .map(|url| format!(r#"<i data-on='click:link_opener.open("{url}")'></i>"#))
    .collect();
    assert_eq!(html, format!("<div>{expected}</div>"));
}

crate::i18n::messages! { struct Msg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
use crate::i18n::Messages as _;

#[script::event]
#[allow(dead_code)]
struct RowToggled {
    id: String,
    selected: bool,
}

#[component(js)]
fn LineItem<'a>(name: &'a str, quantity: u32) -> impl Render {
    let (save, dialog) = refs();
    html! {
        <li>
            <input value={quantity} on:input={js::enable(save)}>
            <button ref={save} disabled>"Save"</button>
            <button on:click={js::confirm(event, dialog, name)}>"Remove"</button>
            <dialog ref={dialog}>"Sure?"</dialog>
        </li>
    }
}

/// A count a script computes, shown with a message of the page's locale: a plural one alone, and
/// a plain one in a group with a plain value.
#[component]
fn Count(t: Msg) -> impl Render {
    let out = refs();
    let counted = shared::Counted { entity: "Levels: all", label: t.js().selected() };
    html! {
        <p>
            <output ref={out} on:connect={shared::say(out, t.js().item_listing_count())}></output>
            <output ref={out} on:connect={shared::tally(out, counted)}></output>
        </p>
    }
}

const USD: crate::i18n::Currency = crate::i18n::Currency::new("USD");

/// A count, an amount and a date a script computes, in the page's locale.
#[component]
fn Priced(t: Msg) -> impl Render {
    use crate::i18n::{DateStyle, Offset};
    let out = refs();
    let when = t.js().date(DateStyle::Short).zone(Offset::hours(-5));
    html! { <output ref={out} on:connect={shared::priced(out, t.js().number(), t.js().money(USD), when)}></output> }
}

/// A form's fields, which handlers are given as their controls: each kind, a row's field, and a
/// name `#[serde(rename)]` gave a character `data-on` escapes.
#[derive(Fields)]
#[allow(dead_code)]
struct Shipment {
    weight: String,
    format: String,
    note: String,
    size: String,
    #[serde(rename = "it's")]
    odd: String,
    #[fields(rows)]
    #[serde(default)]
    parcels: std::collections::BTreeMap<String, Parcel>,
}

#[derive(Fields)]
#[allow(dead_code)]
struct Parcel {
    weight: String,
}

/// Handlers given a form's fields, alone and in a group.
#[component]
fn Shipping<'a>(key: &'a String) -> impl Render {
    let f = Shipment::FIELDS;
    let parcel = shared::Parcel { weight: f.parcels.at(key).weight, sizes: f.odd };
    html! {
        <form>
            <button type="button" on:click={shared::fill(f.weight, f.format, f.note, f.size)}>"Fill"</button>
            <button type="button" on:click={shared::pack(parcel)}>"Pack"</button>
        </form>
    }
}

/// A `string[]` parameter takes a slice, an array or a `Vec` of strings, with no feature.
#[component]
fn Named<'a>(list: &'a [&'a str]) -> impl Render {
    let out = refs();
    let owned = vec![String::from("a\"b<")];
    html! {
        <p
            ref={out}
            on:connect={shared::named(out, list)}
            on:click={shared::named(out, &owned)}
            on:input={shared::named(out, ["x", "y"])}
        ></p>
    }
}

script::script!(mod instrument = "instrument.js");

/// A call with more arguments than a tuple's impls would reach: refs, text and the signal, each
/// still checked against its parameter.
#[component]
fn Instrument() -> impl Render {
    let (spectrum, fallback, controls, play, tempo, pattern, status, pause) = refs();
    html! {
        <div
            on:connect={instrument::instrument(
                spectrum, fallback, controls, play, tempo, pattern, status, pause,
                "Play", "Stop", "Off", "On", "Unavailable", "Pause", "Resume", signal
            )}
        >
            <canvas ref={spectrum}></canvas>
            <p ref={fallback}></p>
            <div ref={controls}>
                <button ref={play}>"Play"</button>
                <input ref={tempo} type="range">
                <select ref={pattern}></select>
                <output ref={status}></output>
                <button ref={pause}>"Pause"</button>
            </div>
        </div>
    }
}

#[test]
fn a_call_takes_any_number_of_arguments() {
    let html = Instrument {}.to_html();
    assert!(
        html.starts_with(concat!(
            r#"<div data-scope="instrument" data-on='connect:instrument.instrument("#,
            r#"@spectrum,@fallback,@controls,@play,@tempo,@pattern,@status,@pause,"#,
            r#""Play","Stop","Off","On","Unavailable","Pause","Resume",$s)'>"#
        )),
        "{html}"
    );
}

/// What drawing a component with two handler calls, of one and three arguments, costs: callgrind
/// counts it at `CALL_RENDERS` renders, and two counts' difference is the cost of that many.
/// Build the lib's test binary with `cargo test --release -p corten-run --all-features --lib
/// --no-run`, then run `CALL_RENDERS=1200 valgrind --tool=callgrind <that binary> --ignored --exact
/// script::tests::what_a_handler_call_costs --test-threads=1`, and again at 200.
#[test]
#[ignore]
fn what_a_handler_call_costs() {
    let renders: usize = std::env::var("CALL_RENDERS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let mut bytes = 0;
    for _ in 0..renders {
        bytes += std::hint::black_box(LineItem { name: std::hint::black_box("a\"b"), quantity: 2 }).to_html().len();
    }
    assert!(bytes > 0);
}

script::script!(mod wide = "wide.js");

/// A twelve-argument call, the longest a tuple's impls reached, which both ways of holding the
/// arguments compile.
#[component]
fn Wide(label: &'static str) -> impl Render {
    let (a, b, c, d, e, f) = refs();
    html! {
        <div on:connect={wide::wide(a, b, c, d, e, f, label, "h", "i", "j", "k", signal)}>
            <p ref={a}></p>
            <p ref={b}></p>
            <p ref={c}></p>
            <button ref={d}>"Go"</button>
            <input ref={e}>
            <output ref={f}></output>
        </div>
    }
}

/// What drawing a component with one twelve-argument handler call costs, as
/// what_a_handler_call_costs measures its component, with `WIDE_RENDERS` renders. With
/// `Instrument` (the sixteen-argument call above) in this test binary, the same twelve-argument
/// code measured 41 instructions a render more than without it; the cause was not isolated (the
/// CHANGELOG entry for <https://github.com/corten-run/corten/issues/1100>).
#[test]
#[ignore]
fn what_a_long_handler_call_costs() {
    let renders: usize = std::env::var("WIDE_RENDERS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let mut bytes = 0;
    for _ in 0..renders {
        bytes += std::hint::black_box(Wide { label: std::hint::black_box("a\"b") }).to_html().len();
    }
    assert!(bytes > 0);
}

#[test]
fn a_list_of_strings_is_a_json_array() {
    let html = Named { list: &["above", "below"] }.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<p data-scope="named" data-ref="out" data-on='connect:shared.named(@out,["above","below"]) "#,
            r#"click:shared.named(@out,["a\"b&lt;"]) input:shared.named(@out,["x","y"])'></p>"#
        )
    );
}

#[test]
fn a_script_gets_the_pages_formats() {
    let en = Priced { t: Msg::for_locale("en") }.to_html();
    assert_eq!(
        en,
        concat!(
            r#"<output data-scope="priced" data-ref="out" data-on='connect:shared.priced(@out,"#,
            r#"%{"z":"0","s":[".",",",3,3,1],"t":["\u0001","-\u0001"]},"#,
            r#"%{"z":"0","s":[".",",",3,3,1],"t":["$\u0001","-$\u0001"],"d":2},"#,
            r#"%{"z":"0","f":[["M"],["","/"],["d"],["","/"],["y"]],"o":-18000})'></output>"#
        )
    );
}

/// Where the `<corten-live>` elements below stream from.
#[derive(Route)]
#[route("/live")]
struct Live;

/// A float argument is written as `Display` writes it: no fraction on a whole number, never an
/// exponent, and `null` for NaN (the app guide, Numbers in JSON, says so).
#[test]
fn a_float_argument_is_written_as_display_writes_it() {
    for (n, text) in [(2.0f64, "2"), (1e21, "1000000000000000000000"), (-0.0, "-0"), (f64::NAN, "null"), (f64::INFINITY, "null")]
    {
        let html =
            scoped(X, || html! { <corten-live src={Live} on:corten-status={shared::log("x", n, true)}></corten-live> }.to_html());
        assert!(html.contains(&format!("shared.log(\"x\",{text},true)")), "{html}");
    }
}

/// An integer argument, and a ref's integer value, are the digits `Display` writes for the types,
/// signs and values here, though they are written as markup writes a number, without the
/// formatter. That writer is `Render`'s, and `integers_render_as_display_writes_them` in
/// `view/tests.rs` holds it to `Display` at every width and both ends of each type.
#[test]
fn an_integer_argument_is_written_as_display_writes_it() {
    let ints: [i64; 10] = [0, 7, 10, 99, 100, 1250, -1, -100, 9_007_199_254_740_991, -9_007_199_254_740_991];
    for n in ints {
        let html = scoped(X, || html! { <p on:click={shared::log("x", n, true)}></p> }.to_html());
        assert!(html.contains(&format!("shared.log(\"x\",{n},true)")), "{html}");
    }
    for n in [0u8, 9, 255] {
        let html = scoped(X, || html! { <p on:click={shared::log("x", n, true)}></p> }.to_html());
        assert!(html.contains(&format!("shared.log(\"x\",{n},true)")), "{html}");
    }
    for n in [i32::MIN, i32::MAX] {
        let html = scoped(X, || html! { <p on:click={shared::log("x", n, true)}></p> }.to_html());
        assert!(html.contains(&format!("shared.log(\"x\",{n},true)")), "{html}");
    }
}

/// `data-on` is single-quoted, so a JSON argument keeps its quotes; an apostrophe, `&`, `<` and
/// `>` in it are entities, and the browser reads the same JSON back.
#[cfg(feature = "json")]
#[test]
fn a_json_argument_keeps_its_quotes_in_a_single_quoted_attribute() {
    let value = ["It's \"<b>\" & more"];
    let html = scoped(X, || html! { <p on:connect={shared::listed(target, value)}></p> }.to_html());
    assert_eq!(html, r#"<p data-on='connect:shared.listed($t,["It&#39;s \"&lt;b&gt;\" &amp; more"])'></p>"#);
    let attr = &html["<p data-on='connect:shared.listed($t,".len()..html.len() - ")'></p>".len()];
    let json = attr.replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    assert_eq!(serde_json::from_str::<Vec<String>>(&json).unwrap(), value);
}

#[test]
fn a_live_elements_status_event_takes_a_handler() {
    let html =
        scoped(X, || html! { <corten-live src={Live} on:corten-status={shared::log("x", 1, true)}></corten-live> }.to_html());
    assert_eq!(html, r#"<corten-live src="/live" data-on='corten-status:shared.log("x",1,true)'></corten-live>"#);
}

#[test]
fn handlers_are_calls_with_refs_keywords_and_values() {
    let html = LineItem { name: "a\"b", quantity: 2 }.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<li data-scope="line-item"><input value="2" data-on='input:line_item.enable(@save)'>"#,
            r#"<button data-ref="save" disabled>Save</button>"#,
            r#"<button data-on='click:line_item.confirm($e,@dialog,"a\"b")'>Remove</button>"#,
            r#"<dialog data-ref="dialog">Sure?</dialog></li>"#,
        )
    );
    let script = LineItem.script.expect("a script");
    assert_eq!((script.name, script.file), ("line_item", "line_item.js"));
    assert_eq!(script.handlers, &["enable", "confirm"]);
}

#[component(js)]
fn RowList<'a>(rows: &'a [&'a str]) -> impl Render {
    let row = refs();
    html! {
        <table>
            <tbody on:RowToggled={js::count(event, row)}>
                for r in rows.iter() {
                    <tr ref={row} on:click={js::toggle(target, r)}><td>{r}</td></tr>
                }
            </tbody>
        </table>
    }
}

#[test]
fn a_ref_in_a_loop_is_an_array_and_typed_events_are_kebab_case() {
    let html = RowList { rows: &["x", "y"] }.to_html();
    assert!(html.starts_with(r#"<table data-scope="row-list"><tbody data-on='row-toggled:row_list.count($e,*row)'>"#), "{html}");
    assert!(html.contains(r#"<tr data-ref="row" data-on='click:row_list.toggle($t,"x")'>"#), "{html}");
}

/// A child that takes a handler and a ref from its parent.
#[component]
fn Confirm<'a>(label: &'a str, on_confirm: Handler<'a>) -> impl Render {
    html! { <button type="button" on:click={on_confirm}>{label}</button> }
}

#[component(js)]
fn Dialog() -> impl Render {
    let (form, body) = refs();
    html! {
        <form ref={form}>
            <div ref={body}></div>
            <Confirm label="OK" on:confirm={js::submit(form, scope)} />
            <Confirm label="No" on:confirm={None::<Handler>} />
        </form>
    }
}

#[test]
fn a_parent_passes_a_handler_and_its_refs_resolve_in_its_scope() {
    let html = Dialog {}.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<form data-scope="dialog" data-ref="form"><div data-ref="body"></div>"#,
            r#"<button type="button" data-on='click:dialog.submit(@form,$c)'>OK</button>"#,
            r#"<button type="button">No</button></form>"#,
        )
    );
}

/// A child with refs of its own, inside a parent with refs: the parent's handler names its
/// refs with the parent's scope.
#[component(js)]
fn Field<'a>(on_change: Handler<'a>) -> impl Render {
    let input = refs();
    html! { <label><input ref={input} on:input={js::trim(target)} on:change={on_change}></label> }
}

#[component(js)]
fn Form() -> impl Render {
    let save = refs();
    html! {
        <div>
            <Field on:change={js::enable(save, scope)} />
            <button ref={save}>"Save"</button>
        </div>
    }
}

#[test]
fn a_handler_made_by_a_parent_keeps_the_parents_scope_inside_a_child() {
    let html = Form {}.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<div data-scope="form"><label data-scope="field"><input data-ref="input" "#,
            r#"data-on='input:field.trim($t) change:form.enable(@form/save,$c/form)'></label>"#,
            r#"<button data-ref="save">Save</button></div>"#,
        )
    );
}

type ParentOutput = Ref<el::HTMLOutputElement, script::NoRows, script::ts::Number, script::Keyed>;

#[component(js)]
fn ExportingParent() -> impl Render {
    let out: ParentOutput = refs();
    let button = refs();
    html! {
        <div>
            <Field on:change={shared::run(scope)} />
            <output ref={out.with(1)} key="result"></output>
            <button ref={button} on:click={js::show(out, scope)}></button>
        </div>
    }
}

#[test]
fn a_shared_handler_made_by_an_exporting_parent_keeps_the_parents_scope_inside_a_child() {
    assert_eq!(
        ExportingParent {}.to_html(),
        concat!(
            r#"<div data-scope="exporting-parent"><label data-scope="field"><input data-ref="input" "#,
            r#"data-on='input:field.trim($t) change:shared.run($c/exporting-parent)'></label>"#,
            r#"<output data-ref="out" data-ref-value='1' data-key="result"></output>"#,
            r#"<button data-ref="button" data-on='click:exporting_parent.show(@out,$c)'></button></div>"#,
        )
    );
}

/// A child with a root and a ref of its own, named as the one its parent gives it.
#[component(js)]
fn OutChild(total: Ref<el::HTMLOutputElement>) -> impl Render {
    let out = refs();
    html! { <p><output ref={total}></output><output ref={out} on:click={js::clear(out)}></output></p> }
}

#[component(js)]
fn OutOwner() -> impl Render {
    let out: Ref<el::HTMLOutputElement> = refs();
    html! { <div on:click={js::fill(out)}><OutChild total={out} /></div> }
}

#[test]
fn a_typed_ref_given_to_a_child_keeps_its_owner_beside_the_childs_own() {
    assert_eq!(
        OutOwner {}.to_html(),
        concat!(
            r#"<div data-scope="out-owner" data-on='click:out_owner.fill(@out)'><p data-scope="out-child">"#,
            r#"<output data-ref="out-owner/out"></output>"#,
            r#"<output data-ref="out" data-on='click:out_child.clear(@out)'></output></p></div>"#,
        )
    );
}

fn opaque_markup(view: impl Render) -> impl Render {
    view
}

#[component]
fn OpaqueScopeChild(children: impl Render) -> impl Render {
    let child = refs();
    html! { <section ref={child}>{children}</section> }
}

#[component]
fn OpaqueScopeParent() -> impl Render {
    let parent = refs();
    let button = opaque_markup(html! { <button on:click={shared::run(scope)}>"Parent"</button> });
    html! { <div ref={parent}><OpaqueScopeChild>{button}</OpaqueScopeChild></div> }
}

#[test]
fn a_scoped_handler_keeps_its_owner_through_opaque_markup() {
    assert_eq!(
        OpaqueScopeParent {}.to_html(),
        concat!(
            r#"<div data-scope="opaque-scope-parent" data-ref="parent"><section data-scope="opaque-scope-child" data-ref="child">"#,
            r#"<button data-on='click:shared.run($c/opaque-scope-parent)'>Parent</button></section></div>"#,
        ),
    );
}

#[test]
fn opaque_markup_built_outside_a_scope_uses_its_rendering_scope() {
    let button = opaque_markup(html! { <button on:click={shared::run(scope)}>"Child"</button> });
    assert_eq!(
        OpaqueScopeChild { children: button }.to_html(),
        concat!(
            r#"<section data-scope="opaque-scope-child" data-ref="child">"#,
            r#"<button data-on='click:shared.run($c)'>Child</button></section>"#,
        ),
    );
}

#[test]
fn children_build_markup_in_the_callers_scope() {
    macro_rules! btn {
        () => {
            html! { <button on:click={shared::run(scope)}></button> }
        };
    }
    fn button() -> impl Render {
        btn!()
    }

    #[component]
    fn Pane(children: impl Render) -> impl Render {
        let pane = refs();
        html! { <section ref={pane}>{children} {button()}</section> }
    }

    #[component(root)]
    fn Inside() -> impl Render {
        html! { <button on:click={shared::run(scope)}></button> }
    }

    #[component]
    fn Outside(unscoped: impl Render) -> impl Render {
        let outer = refs();
        let prebuilt = button();
        let factory = || btn!();
        html! {
            <article ref={outer}>
                <Pane>
                    <Inside />
                    <button on:click={shared::run(scope)}></button>
                    {btn!()} {button()} {factory()} {prebuilt} {unscoped}
                </Pane>
            </article>
        }
    }

    let page = Outside { unscoped: button() }.to_html();
    let caller = r#"<button data-on='click:shared.run($c/outside)'></button>"#;
    let receiver = r#"<button data-on='click:shared.run($c)'></button>"#;
    assert_eq!(
        page,
        format!(
            concat!(
                r#"<article data-scope="outside" data-ref="outer"><section data-scope="pane" data-ref="pane">"#,
                r#"<button data-scope="inside" data-on='click:shared.run($c)'></button>{}{}</section></article>"#,
            ),
            caller.repeat(5),
            receiver.repeat(2),
        )
    );
}

mod deferred_scope {
    use super::*;

    #[test]
    fn nested_renders_restore_the_building_owner_on_unwind() {
        use script::__private::{current_scope, markup_scope};

        fn fail() -> String {
            assert_eq!(current_scope(), Some("x"));
            assert_eq!(*markup_scope(), None);
            panic!("unowned child");
        }

        let child = html! { {fail()} };
        scoped(X, || {
            let parent = html! { {child} };
            let error = std::panic::catch_unwind(move || parent.to_html()).unwrap_err();
            assert_eq!(error.downcast_ref::<&str>(), Some(&"unowned child"));
            assert_eq!(*markup_scope(), Some("x"));
            assert_eq!(current_scope(), Some("x"));
        });
        assert_eq!(*markup_scope(), None);
    }

    fn button() -> impl Render {
        html! { <button on:click={shared::run(scope)}></button> }
    }

    #[test]
    fn ref_qualification_compares_names_not_just_addresses() {
        use script::__private::{new_ref, ref_attr, scoped_into};

        const BOTH: &str = "xx";
        const FIRST: &str = BOTH.split_at(1).0;
        let second: script::Ref = new_ref(BOTH.split_at(1).1, "same");
        let longer: script::Ref = new_ref(BOTH, "other");
        scoped_into(&Some(FIRST), &mut String::new(), |out| {
            ref_attr::<script::el::HTMLElement, script::NoRows, script::NoKey>(&second, out);
            ref_attr::<script::el::HTMLElement, script::NoRows, script::NoKey>(&longer, out);
            assert_eq!(out, r#" data-ref="same" data-ref="xx/other""#);
        });
    }

    #[test]
    fn unwinding_a_nested_root_restores_the_output_as_well_as_the_owner() {
        use script::__private::{markup_scope, scoped_into};

        scoped_into(X, &mut String::new(), |outer| {
            let error = std::panic::catch_unwind(|| {
                scoped_into(&Some("inner"), &mut String::new(), |_| panic!("inner render"));
            });
            assert_eq!(error.unwrap_err().downcast_ref::<&str>(), Some(&"inner render"));
            assert_eq!(*markup_scope(), Some("x"));
            button().render(outer);
            assert!(outer.contains("shared.run($c)"), "{outer}");
            let detached = button().to_html();
            assert!(detached.contains("shared.run($c/x)"), "{detached}");
        });
    }

    fn pair() -> impl Render {
        html! {
            <aside>
                <button on:click={shared::run(scope)}></button>
                {button()}
            </aside>
        }
    }

    #[component]
    fn Pane(children: impl Render) -> impl Render {
        let p = refs();
        html! { <section ref={p}>{children}</section> }
    }

    #[component]
    fn Outside(prebuilt: impl Render) -> impl Render {
        let a = refs();
        let get = move || prebuilt;
        html! { <article ref={a}><Pane>{get()}</Pane></article> }
    }

    async fn request(render: fn(&Req) -> String) -> String {
        use crate::router::{get, Table};
        let routes = Table::new().route("/", get(move |req: Req| async move { render(&req) }));
        let answer = App::new(Routes::from(routes)).test().get(&crate::Local::parse("/").unwrap()).await;
        assert_eq!(answer.status(), 200);
        answer.text().to_owned()
    }

    #[tokio::test]
    async fn detached_ref_closest_and_scope_name_the_same_owner() {
        #[component]
        fn Child(children: impl Render) -> impl Render {
            let save = refs();
            html! { <section><button ref={save}></button>{children}</section> }
        }

        #[component]
        fn Panel<'a>(req: &'a Req, inside: bool) -> impl Render {
            let save = refs();
            let detached = req.rendered(html! {
                if inside { <button ref={save}></button> }
                <button on:click={shared::enable(save, scope)} on:focus={shared::enable(save.closest(), scope)}></button>
            });
            html! {
                <article>
                    if !inside { <button ref={save}></button> }
                    <Child>{detached}</Child>
                </article>
            }
        }

        for (inside, page) in [
            (false, request(|req| Panel { req, inside: false }.to_html()).await),
            (true, request(|req| Panel { req, inside: true }.to_html()).await),
        ] {
            assert_eq!(page.matches(r#"data-ref="save""#).count(), if inside { 1 } else { 2 }, "{page}");
            assert_eq!(page.contains(r#"data-ref="panel/save""#), inside, "{page}");
            assert!(page.contains("shared.enable(@panel/save,$c/panel)"), "{page}");
            assert!(page.contains("shared.enable(^panel/save,$c/panel)"), "{page}");
        }
    }

    #[test]
    fn a_single_component_keeps_its_construction_scope_with_or_without_a_binding() {
        #[component]
        fn Plain<T: Render>(f: fn() -> T) -> impl Render {
            html! { <div>{f()}</div> }
        }

        fn passes() -> impl Render {
            let plain = html! { <Plain f={button} /> };
            let bound = html! {
                let _n = 1;
                <Plain f={button} />
            };
            html! {
                <Outside prebuilt={plain} />
                <Outside prebuilt={bound} />
            }
        }

        #[component]
        fn First() -> impl Render {
            let f = refs();
            let views = passes();
            html! { <main ref={f}>{views}</main> }
        }

        let unowned = passes().to_html();
        let owned = First {}.to_html();
        assert_eq!(unowned.matches("shared.run($c)").count(), 2, "{unowned}");
        assert_eq!(owned.matches("shared.run($c/first)").count(), 2, "{owned}");
    }

    #[test]
    fn borrowing_a_single_tag_as_a_view_keeps_its_owner() {
        #[component]
        fn Plain() -> impl Render {
            html! { <div>{button()}</div> }
        }

        fn passes() -> impl Render {
            let plain = html! { <Plain /> };
            let erased = html! { <Plain /> };
            html! {
                <Outside prebuilt={&plain} />
                <Outside prebuilt={&erased as &dyn Render} />
            }
        }

        #[component]
        fn First() -> impl Render {
            let f = refs();
            let views = passes();
            html! { <main ref={f}>{views}</main> }
        }

        let unowned = passes().to_html();
        let owned = First {}.to_html();
        assert_eq!(unowned.matches("shared.run($c)").count(), 2, "{unowned}");
        assert_eq!(owned.matches("shared.run($c/first)").count(), 2, "{owned}");
    }

    #[test]
    fn a_deferred_handler_prop_takes_scope_where_the_caller_supplies_it() {
        use crate::script::Bind;

        struct Later<F>(F);
        impl<F: Fn() -> T, T: Bind> Bind for Later<F> {
            fn write_bind(&self, out: &mut String) {
                (self.0)().write_bind(out);
            }
        }

        #[component]
        fn Pane<'a, T: Bind>(on_go: &'a dyn Fn() -> T, on_other: Handler<'a>) -> impl Render {
            let p = refs();
            html! {
                <section ref={p}>
                    <button on:click={on_go()}></button>
                    <button on:click={on_other}></button>
                </section>
            }
        }

        #[component]
        fn Outside() -> impl Render {
            let a = refs();
            html! {
                <article ref={a}>
                    <Pane on:go={|| shared::run(scope)} on:other={Later(|| shared::run(scope))} />
                </article>
            }
        }

        let page = Outside {}.to_html();
        assert!(page.contains(r#"<section data-scope="pane""#), "{page}");
        assert_eq!(page.matches("shared.run($c/outside)").count(), 2, "{page}");
    }

    #[tokio::test]
    async fn serializing_before_placement_names_the_owner_in_the_new_buffer() {
        #[component]
        fn First<'a>(req: &'a Req) -> impl Render {
            let f = refs();
            let done = req.rendered(pair());
            html! { <main ref={f}><Pane>{done}</Pane></main> }
        }

        let page = request(|req| First { req }.to_html()).await;
        assert!(page.contains(r#"<section data-scope="pane" data-ref="p"><aside>"#), "{page}");
        assert_eq!(page.matches("shared.run($c/first)").count(), 2, "{page}");
    }

    #[tokio::test]
    async fn returning_or_rendering_a_prebuilt_view_keeps_its_owner_including_no_owner() {
        #[component]
        fn Through<'a>(req: &'a Req, prebuilt: impl Render) -> impl Render {
            let a = refs();
            html! { <article ref={a}><Pane>{req.rendered(prebuilt)}</Pane></article> }
        }

        #[component]
        fn First<'a>(req: &'a Req) -> impl Render {
            let f = refs();
            let direct = pair();
            let rendered = pair();
            html! {
                <main ref={f}>
                    <Outside prebuilt={direct} />
                    <Through req={req} prebuilt={rendered} />
                </main>
            }
        }

        let page = request(|req| {
            let direct = Outside { prebuilt: pair() };
            let rendered = Through { req, prebuilt: pair() };
            html! {
                {direct} {rendered}
                <First req={req} />
            }
            .to_html()
        })
        .await;
        let receiver = r#"<button data-on='click:shared.run($c)'></button>"#;
        let first = r#"<button data-on='click:shared.run($c/first)'></button>"#;
        let pairs: Vec<_> = page.split("<aside>").skip(1).map(|s| s.split_once("</aside>").unwrap().0).collect();
        // The unowned view bound its handler at Pane. In the second case the
        // button was written into a separate string, so that address must be named.
        let pane = r#"<button data-on='click:shared.run($c/pane)'></button>"#;
        assert_eq!(pairs, [receiver.repeat(2), pane.repeat(2), first.repeat(2), first.repeat(2)], "{page}");
    }

    #[test]
    fn laziness_and_control_flow_do_not_change_the_childrens_owner() {
        fn lazy() -> impl Render {
            html! { <div>{button()}</div> }
        }

        #[component]
        fn Port(value: impl Render) -> impl Render {
            html! { <div>{value}</div> }
        }

        #[component]
        fn Outside() -> impl Render {
            let a = refs();
            let factory = || html! { <div>{button()}</div> };
            html! {
                <article ref={a}>
                    <Pane>
                        {lazy()} {factory()} {pair()}
                        let b = button();
                        {b}
                        if let Some(b) = Some(button()) { {b} }
                        match Some(button()) {
                            Some(b) => { {b} }
                            None => {}
                        }
                        for b in (0..2).map(|_| button()) { {b} }
                        <Port value={button()} />
                    </Pane>
                </article>
            }
        }

        let page = Outside {}.to_html();
        assert_eq!(page.matches("<button").count(), 10, "{page}");
        assert_eq!(page.matches("shared.run($c/outside)").count(), 10, "{page}");
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[tokio::test]
    async fn request_cost_items_layout_and_children_sizes() {
        // Match Layout and items in bench/request-cost/probe. Compare with the measured
        // sizes, not another view that can grow by the same amount.
        #[component]
        fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
            html! {
                <!DOCTYPE html>
                <html lang={req.lang()}>
                    <head>
                        <meta charset="utf-8">
                        <title>{title}</title>
                        <Corten />
                    </head>
                    <body><main>{children}</main></body>
                </html>
            }
        }

        let sizes = request(|req| {
            let page = html! {
                <Layout req={req} title="Items">
                    <h1>"Items"</h1>
                    <table>
                        for n in 0..120u32 {
                            <tr>
                                <td>{n}</td>
                                <td>"A row of the page, about as long as a row of a listing is"</td>
                                <td>{n * 7}</td>
                            </tr>
                        }
                    </table>
                </Layout>
            };
            format!("{} {}", std::mem::size_of_val(&page), std::mem::size_of_val(&page.props.children))
        })
        .await;
        // The single-tag view adds one owner pointer to the 40-byte props struct.
        assert_eq!(sizes, "48 16");
    }
}

#[test]
fn an_erased_choice_changes_the_button_not_either_boundary() {
    fn select<'a>(show: bool, first: &'a dyn Render, second: &'a dyn Render) -> &'a dyn Render {
        if show {
            first
        } else {
            second
        }
    }

    #[component(root)]
    fn Port<'a>(content: &'a dyn Render) -> impl Render {
        html! { <section>{content}<button on:click={shared::run(scope)}></button></section> }
    }

    #[component(root)]
    fn Parent(show: bool) -> impl Render {
        let button = html! { <button on:click={shared::run(scope)}></button> };
        let plain = html! { <button></button> };
        html! { <article><Port content={select(show, &button, &plain)} /></article> }
    }

    for show in [false, true] {
        let binding = if show { " data-on='click:shared.run($c/parent)'" } else { "" };
        assert_eq!(
            Parent { show }.to_html(),
            format!(
                concat!(
                    r#"<article data-scope="parent"><section data-scope="port"><button{}></button>"#,
                    r#"<button data-on='click:shared.run($c)'></button></section></article>"#
                ),
                binding
            )
        );
    }
}

#[test]
fn a_document_root_keys_the_shell_without_drawing_the_header() {
    use crate::view::{Part, SHELL};
    use std::cell::Cell;

    // These documents share a source location, but each expansion has its own identity.
    macro_rules! layouts {
        () => {
            #[component]
            fn Plain() -> impl Document {
                html! {
                    <html>
                        <head>
                            <title>"Cart"</title>
                            <Corten />
                        </head>
                        <body><main></main></body>
                    </html>
                }
            }
            #[component(root)]
            fn Layout() -> impl Document {
                html! {
                    <html>
                        <head>
                            <title>"Cart"</title>
                            <Corten />
                        </head>
                        <body><main></main></body>
                    </html>
                }
            }
            #[component(root)]
            fn WithHeader<'a>(calls: &'a Cell<u32>) -> impl Document {
                html! {
                    <html>
                        <head>
                            <title>"Cart"</title>
                            <Corten />
                        </head>
                        <body>
                            <Banner calls={calls} />
                            <main><button on:click={shared::run(scope)}></button></main>
                        </body>
                    </html>
                }
            }
        };
    }
    struct Banner<'a> {
        calls: &'a Cell<u32>,
    }

    impl Render for Banner<'_> {
        fn render(&self, out: &mut String) {
            self.calls.set(self.calls.get() + 1);
            html!(<header><Toolbar /></header>).render(out);
        }
    }

    #[component(root)]
    fn Toolbar() -> impl Render {
        html! { <nav>"Cart"</nav> }
    }

    layouts!();
    let calls = Cell::new(0);
    let mut swap = String::new();
    WithHeader { calls: &calls }.render_part(&mut swap, Part::Swap);
    let shell = SHELL.get();
    assert_eq!(calls.get(), 0);
    assert!(!swap.contains("data-scope"));
    assert!(swap.contains("shared.run($c)"));
    let full = WithHeader { calls: &calls }.to_html();
    assert_eq!(calls.get(), 1);
    assert!(full.contains(r#"<html data-scope="with-header">"#), "{full}");
    assert!(full.contains(r#"<header><nav data-scope="toolbar">"#), "{full}");
    assert_eq!(SHELL.get(), shell);
    Plain {}.to_html();
    let plain = SHELL.get();
    Layout {}.to_html();
    assert_ne!(SHELL.get(), plain);

    // Hold the expansion and location fixed to isolate the root's contribution.
    use crate::view::__private::{shell_id, with_expansion, with_root};
    struct Site;
    let location = shell_id(file!(), line!(), column!());
    assert_ne!(with_expansion::<Site>(location), with_expansion::<Site>(with_root(location, "layout")));
}

#[test]
fn component_tags_need_no_metadata_and_quoted_tags_do_not_resolve() {
    #[component]
    fn Quote() -> impl Render {
        stringify! { <Missing /> }
    }
    #[component]
    fn Branch(depth: usize) -> impl Render {
        html! {
            if depth > 0 { <Branch depth={depth - 1} /> } else { <Quote /> }
        }
    }
    assert!(Branch { depth: 2 }.to_html().contains("Missing"));
}

mod explicit_imports {
    use super::shared;
    use corten::{html, Render};

    fn pass<A: corten::script::Arg<corten::script::el::HTMLElement>>(a: A) -> A {
        a
    }

    fn button() -> impl Render {
        html! { <button on:click={shared::run(pass(scope))}></button> }
    }

    #[corten::component(root)]
    fn Panel() -> impl Render {
        html! { <section>{button()}<button on:click={shared::run(pass(scope))}></button></section> }
    }

    #[test]
    fn shared_scope_needs_no_prelude_and_survives_a_typed_helper() {
        assert_eq!(Panel {}.to_html().matches("shared.run($c)").count(), 2);
    }
}

#[test]
fn mixed_handlers_use_the_declared_script_or_the_local_boundary() {
    use corten::html as markup;

    #[component(js = Tally, root)]
    fn Choice(borrow: bool) -> impl Render {
        let run: fn(_) -> _ = if borrow { js::bump } else { shared::run };
        markup! { <div><button on:sl-change={run(scope)}></button><span></span></div> }
    }
    let owned = Choice { borrow: true }.to_html();
    let local = Choice { borrow: false }.to_html();
    assert!(owned.contains("tally.bump($c/tally)/tally"), "{owned}");
    assert!(local.contains("shared.run($c)"), "{local}");
}

mod handler_roots {
    use super::{shared as js, Live};
    use crate::prelude::*;

    #[test]
    fn a_nested_root_applies_to_separate_markup_too() {
        #[component]
        fn Parent() -> impl Render {
            #[component(root)]
            fn Child() -> impl Render {
                let button = html! { <button on:click={js::run(scope)}></button> };
                html! { <section>{button}</section> }
            }
            html! { <Child /> }
        }
        assert_eq!(
            Parent {}.to_html(),
            r#"<section data-scope="child"><button data-on='click:shared.run($c)'></button></section>"#
        );
    }

    #[test]
    fn a_lent_tag_copies_scope_but_borrows_the_other_child_inputs() {
        #[component(root)]
        fn Pane(children: impl Render) -> impl Render {
            html! { <section>{children}</section> }
        }
        #[component]
        fn Holder<'a>(action: &'a dyn Render) -> impl Render {
            html! { <div>{action}</div> }
        }
        #[component(root)]
        fn Panel() -> impl Render {
            let label = String::from("Save");
            html! {
                <article>
                    <Holder action={&html! { <Pane><button on:click={js::run(scope)}>{label}</button></Pane> }} />
                    {label}
                </article>
            }
        }
        assert_eq!(
            Panel {}.to_html(),
            concat!(
                r#"<article data-scope="panel"><div><section data-scope="pane">"#,
                r#"<button data-on='click:shared.run($c/panel)'>Save</button></section></div>Save</article>"#
            )
        );
    }

    #[test]
    fn nested_components_see_their_sibling_items() {
        fn label() -> &'static str {
            "outside"
        }

        #[component]
        fn Parent() -> impl Render {
            fn label() -> &'static str {
                "inside"
            }

            #[component(root)]
            fn Child() -> impl Render {
                html! { <button on:click={js::run(scope)}>{label()}</button> }
            }
            html! {
                <div>
                    {label()}
                    <Child />
                </div>
            }
        }

        assert_eq!(label(), "outside");
        assert_eq!(
            Parent {}.to_html(),
            r#"<div>inside<button data-scope="child" data-on='click:shared.run($c)'>inside</button></div>"#
        );
    }

    #[test]
    fn compound_names_use_the_same_declarations_as_click() {
        // Use the same component names in every expansion so only the event bytes can differ.
        macro_rules! render {
            ($($on:tt)+) => {{
                #[component]
                fn Outer() -> impl Render {
                    #[component(root)]
                    fn Child() -> impl Render {
                        html! { <form method="post" action={Live} data-patch enctype="multipart/form-data" $($on)+ = {js::run(scope)}></form> }
                    }
                    html! { <section><Child /></section> }
                }
                #[component(js = super::Tally)]
                fn Direct() -> impl Render {
                    html! { <form method="post" action={Live} data-patch enctype="multipart/form-data" $($on)+ = {js::bump(scope)}></form> }
                }
                #[component(js = super::Tally)]
                fn Wrapped() -> impl Render {
                    html! { <form method="post" action={Live} data-patch enctype="multipart/form-data" $($on)+ = {(js::bump(scope))}></form> }
                }
                #[component(js = super::Tally)]
                fn Callee() -> impl Render {
                    html! { <form method="post" action={Live} data-patch enctype="multipart/form-data" $($on)+ = {(js::bump)(scope)}></form> }
                }
                #[component(js = super::Tally)]
                fn Block() -> impl Render {
                    html! { <form method="post" action={Live} data-patch enctype="multipart/form-data" $($on)+ = {{ js::bump(scope) }}></form> }
                }
                #[component]
                fn Quoted() -> impl Render {
                    let _ = stringify!($($on)+ = {js::run(scope)});
                    html! { <div></div> }
                }
                [
                    Outer {}.to_html(),
                    Direct {}.to_html(),
                    Wrapped {}.to_html(),
                    Callee {}.to_html(),
                    Block {}.to_html(),
                    Quoted {}.to_html(),
                ]
            }};
        }

        let click = render!(on:click);
        assert!(click[0].starts_with(r#"<section><form data-scope="child""#));
        for part in &click[1..5] {
            assert_eq!(part, &click[1]);
            assert!(!part.contains("data-scope"));
            assert!(part.contains("tally.bump($c/tally)"));
        }
        assert_eq!(click[5], "<div></div>");
        for (event, actual) in [
            ("document.keydown", render!(on:document:keydown)),
            ("corten:error", render!(on:corten:error)),
            ("corten:progress", render!(on:corten:progress)),
            ("document.corten:notice", render!(on:document:corten:notice)),
            ("x-y", render!(on:x-y)),
        ] {
            assert_eq!(actual, click.each_ref().map(|html| html.replace("click:", &format!("{event}:"))));
        }
    }

    #[component(root)]
    fn DocumentKey() -> impl Render {
        html! { <div on:document:keydown={js::run(scope)}></div> }
    }

    #[test]
    fn document_key() {
        assert_eq!(
            DocumentKey {}.to_html(),
            r#"<div data-scope="document-key" data-on='document.keydown:shared.run($c)'></div>"#
        );
    }

    #[component(root)]
    fn FormError() -> impl Render {
        html! { <form method="post" action={Live} data-patch on:corten:error={js::run(scope)}></form> }
    }

    #[test]
    fn form_error() {
        assert_eq!(
            FormError {}.to_html(),
            r#"<form data-scope="form-error" method="post" action="/live" data-patch data-on='corten:error:shared.run($c)'></form>"#
        );
    }

    #[component(root)]
    fn Upload() -> impl Render {
        html! {
            <form method="post" action={Live} data-patch enctype="multipart/form-data" on:corten:progress={js::run(scope)}></form>
        }
    }

    #[test]
    fn upload_progress() {
        assert_eq!(
            Upload {}.to_html(),
            concat!(
                r#"<form data-scope="upload" method="post" action="/live" data-patch enctype="multipart/form-data" "#,
                r#"data-on='corten:progress:shared.run($c)'></form>"#,
            )
        );
    }

    #[component(root)]
    fn Notice() -> impl Render {
        html! { <div on:document:corten:notice={js::run(scope)}></div> }
    }

    #[test]
    fn document_notice() {
        assert_eq!(Notice {}.to_html(), r#"<div data-scope="notice" data-on='document.corten:notice:shared.run($c)'></div>"#);
    }

    #[component(root)]
    fn Dashed() -> impl Render {
        html! { <div on:x-y={js::run(scope)}></div> }
    }

    #[test]
    fn dashed_event() {
        assert_eq!(Dashed {}.to_html(), r#"<div data-scope="dashed" data-on='x-y:shared.run($c)'></div>"#);
    }

    #[component(root)]
    fn Outer() -> impl Render {
        html! { <section on:click={js::run(scope)}><DocumentKey /></section> }
    }

    #[test]
    fn nested_document_handler_has_its_own_root() {
        assert_eq!(
            Outer {}.to_html(),
            concat!(
                r#"<section data-scope="outer" data-on='click:shared.run($c)'>"#,
                r#"<div data-scope="document-key" data-on='document.keydown:shared.run($c)'></div></section>"#,
            )
        );
    }

    #[component]
    fn Plain() -> impl Render {
        html! { <div on:click={js::run(target)}></div> }
    }

    #[test]
    fn a_target_alone_needs_no_root() {
        assert_eq!(Plain {}.to_html(), r#"<div data-on='click:shared.run($t)'></div>"#);
    }

    #[test]
    fn attribute_suffixes_count_like_click() {
        macro_rules! render {
            ($($name:tt)+) => {{
                #[component]
                fn Attribute() -> impl Render {
                    let scope = "value";
                    html! { <div $($name)+ = {scope}></div> }
                }
                Attribute {}.to_html()
            }};
        }

        let click = render!(data-on:click);
        assert_eq!(click, r#"<div data-on:click="value"></div>"#);
        assert_eq!(render!(data-on:x-y), click.replace("click", "x-y"));
        assert_eq!(render!(data-on:1), r#"<div data-on:1="value"></div>"#);
    }

    #[test]
    fn a_macro_separator_before_a_handler_does_not_hide_its_scope() {
        use super::shared;

        macro_rules! control {
            (($label:literal): $($attr:tt)+) => {
                html! { <button type="button" $($attr)+>{$label}</button> }
            };
        }
        macro_rules! render {
            ($($on:tt)+) => {{
                #[component(root)]
                fn Panel() -> impl Render {
                    html! { <section>{control!(("Save"): $($on)+ = {shared::run(scope)})}</section> }
                }
                Panel {}.to_html()
            }};
        }

        let click = render!(on:click);
        assert_eq!(
            click,
            r#"<section data-scope="panel"><button type="button" data-on='click:shared.run($c)'>Save</button></section>"#
        );
        assert_eq!(render!(on:document:keydown), click.replace("click:", "document.keydown:"));
        assert_eq!(render!(on:corten-x), click.replace("click:", "corten-x:"));
        assert_eq!(render!(on:my-event), click.replace("click:", "my-event:"));
    }
}

/// A component whose script keeps state, with no refs and no `scope`: still scoped, so each
/// instance keeps its own.
#[component(js)]
fn Tally() -> impl Render {
    html! { <button type="button" on:click={js::bump(target)}>"0"</button> }
}

/// A scoped child that renders a parent's handler, with one of its own after it, and the markup it
/// is given.
#[component]
fn Labeled<'a>(on_change: Handler<'a>, children: impl Render) -> impl Render {
    let input = refs();
    html! {
        <label>
            <input ref={input} on:change={on_change} on:input={shared::log("typed", 1, false)}>
            {children}
        </label>
    }
}

/// A parent whose state-keeping handler a scoped child renders, as a prop and in its children.
#[component(js)]
fn Tallies() -> impl Render {
    html! {
        <div>
            <Labeled on:change={js::bump(target)}>
                <button type="button" on:click={js::bump(target)}>"0"</button>
            </Labeled>
        </div>
    }
}

/// A layout with a script of its own: its handlers are in scope in each part a page draws of it,
/// not only in the whole document (#906).
#[component(js)]
fn Framed(children: impl Render) -> impl Document {
    html! {
        <html>
            <head>
                <title>"Framed"</title>
                <Corten />
            </head>
            <body>
                <main>{children}</main>
                <div on:connect={js::ready(signal)}></div>
            </body>
        </html>
    }
}

/// The same with a ref, so its markup has a root (`data-scope`) in every part too.
#[component(js = Framed)]
fn FramedRoot(children: impl Render) -> impl Document {
    let toasts = refs();
    html! {
        <html>
            <head>
                <title>"Framed"</title>
                <Corten />
            </head>
            <body>
                <main>{children}</main>
                <div ref={toasts} on:connect={js::hold(toasts)}></div>
            </body>
        </html>
    }
}

/// A layout with a stylesheet of its own, whose class is an expression: its names are in scope in
/// each part too.
#[component(css)]
fn FramedStyle(hot: bool, children: impl Render) -> impl Document {
    html! {
        <html>
            <head>
                <title>"Framed"</title>
                <Corten />
            </head>
            <body class={if hot { Hot } else { Cold }}>
                <main>{children}</main>
            </body>
        </html>
    }
}

#[test]
fn a_layouts_own_stylesheet_is_named_and_noted_in_each_part_of_it() {
    let whole = FramedStyle { hot: true, children: "x" }.to_html();
    let (full, used) = crate::style::collect(|| {
        let mut full = String::new();
        FramedStyle { hot: true, children: "x" }.render_part(&mut full, crate::view::Part::Full);
        full
    });
    assert_eq!(full, whole);
    assert!(whole.contains(r#"<body class="framed-style__hot">"#), "{whole}");
    if cfg!(debug_assertions) {
        // A page draws its layout through `render_part`: the layout is noted there, so a debug
        // build checks that its area lists it.
        assert!(used.iter().any(|c| c.name == "FramedStyle"), "{:?}", used.iter().map(|c| c.name).collect::<Vec<_>>());
    }
}

#[test]
fn a_layouts_own_handlers_are_drawn_in_each_part_of_it() {
    let whole = Framed { children: "x" }.to_html();
    let mut full = String::new();
    Framed { children: "x" }.render_part(&mut full, crate::view::Part::Full);
    assert_eq!(full, whole);
    assert!(whole.contains(r#"<div data-on='connect:framed.ready($s)'></div>"#), "{whole}");
    let rooted = FramedRoot { children: "x" }.to_html();
    let mut rooted_full = String::new();
    FramedRoot { children: "x" }.render_part(&mut rooted_full, crate::view::Part::Full);
    assert_eq!(rooted_full, rooted);
    // Inside the root's scope, so its ref and handler argument are written unqualified.
    assert!(rooted.starts_with(r#"<html data-scope="framed-root">"#), "{rooted}");
    assert!(rooted.contains(r#"<div data-ref="toasts" data-on='connect:framed.hold(@toasts)'></div>"#), "{rooted}");
}

#[test]
fn a_script_that_keeps_state_scopes_its_component_and_a_childs_element_names_its_home() {
    assert_eq!(Tally {}.to_html(), r#"<button data-scope="tally" type="button" data-on='click:tally.bump($t)'>0</button>"#);
    assert_eq!(
        Tallies {}.to_html(),
        concat!(
            r#"<div data-scope="tallies"><label data-scope="labeled"><input data-ref="input" "#,
            r#"data-on='change:tallies.bump($t)/tallies input:shared.log("typed",1,false)'><button type="button" "#,
            r#"data-on='click:tallies.bump($t)/tallies'>0</button></label></div>"#,
        )
    );
}

#[test]
fn shared_modules_and_events_are_components() {
    assert_eq!(shared::COMPONENT.script.map(|s| s.name), Some("shared"));
    let event = RowToggled.event.expect("an event");
    assert_eq!((event.class, event.name, event.fields.len()), ("RowToggled", "row-toggled", 2));
    let html = scoped(X, || html! { <p on:click={shared::log("hi", 2, true)}>"x"</p> }.to_html());
    assert_eq!(html, r#"<p data-on='click:shared.log("hi",2,true)'>x</p>"#);
}

#[test]
fn repeated_handler_calls_share_one_attribute() {
    let html = scoped(X, || {
        html! {
            <p on:click={shared::log("first", 1, true)} on:click={shared::log("second", 2, false)}>"x"</p>
        }
        .to_html()
    });
    assert_eq!(html, r#"<p data-on='click:shared.log("first",1,true) click:shared.log("second",2,false)'>x</p>"#);
}

// The module docs' script, shared here.
script::script!(mod js = "../stock_grid.js");

/// A list with one handler on its container (`closest`), a group of refs, keyed cells and a
/// typed event's handler.
#[component]
fn StockGrid<'a>(rows: &'a [(&'a str, u32)]) -> impl Render {
    let (row, count, qty) = refs();
    let sel = js::Selection { rows: row, count };
    html! {
        <table>
            <tbody on:click={js::toggle(row.closest(), sel)} on:RowToggled={js::toggled(event, sel)}>
                for (id, n) in rows.iter() {
                    <tr ref={row} id={*id}><td ref={qty} key={*id}>{*n}</td></tr>
                }
            </tbody>
            <caption><output ref={count}>"0"</output></caption>
            <tfoot on:connect={js::show(qty, "a")}></tfoot>
        </table>
    }
}

#[test]
fn closest_groups_keyed_refs_and_typed_event_handlers_are_written_compactly() {
    let html = StockGrid { rows: &[("a", 1), ("b", 2)] }.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<table data-scope="stock-grid"><tbody data-on='click:stock_grid.toggle(^row,{rows:*row,count:@count}) "#,
            r#"row-toggled:stock_grid.toggled($e,{rows:*row,count:@count})'>"#,
            r#"<tr data-ref="row" id="a"><td data-ref="qty" data-key="a">1</td></tr>"#,
            r#"<tr data-ref="row" id="b"><td data-ref="qty" data-key="b">2</td></tr></tbody>"#,
            r#"<caption><output data-ref="count">0</output></caption>"#,
            r#"<tfoot data-on='connect:stock_grid.show(#qty,"a")'></tfoot></table>"#,
        )
    );
}

/// Cells keyed by id, with the key before the ref, and a cell of another ref keyed as text.
#[component]
fn KeyedCells<'a>(ids: &'a [Option<&'a str>]) -> impl Render {
    let (qty, total) = refs();
    html! {
        <table>
            <tbody on:click={js::show(qty, "a")}>
                for id in ids.iter() { <tr><td key={*id} ref={qty}>"1"</td></tr> }
            </tbody>
            <tfoot on:click={js::show(total, "a")}><tr><td ref={total} key="a">"2"</td></tr></tfoot>
        </table>
    }
}

#[component]
fn TwoKeyedGrids() -> impl Render {
    html! {
        <div>
            <KeyedCells ids={&[Some("a"), Some("b")]} />
            <KeyedCells ids={&[Some("a")]} />
        </div>
    }
}

#[test]
fn a_keyed_ref_writes_each_key_where_its_markup_puts_it() {
    let html = KeyedCells { ids: &[Some("a"), Some("b")] }.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<table data-scope="keyed-cells"><tbody data-on='click:stock_grid.show(#qty,"a")'>"#,
            r#"<tr><td data-key="a" data-ref="qty">1</td></tr><tr><td data-key="b" data-ref="qty">1</td></tr></tbody>"#,
            r#"<tfoot data-on='click:stock_grid.show(#total,"a")'><tr><td data-ref="total" data-key="a">2</td></tr></tfoot></table>"#,
        )
    );
    // Each component's elements are its own: two grids may hold the same keys, as two refs may.
    let both = TwoKeyedGrids {}.to_html();
    assert_eq!(both.matches(r#"<td data-key="a" data-ref="qty">"#).count(), 2, "{both}");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref qty in one keyed-cells have the key \"a\"")]
fn debug_builds_stop_on_two_elements_of_a_keyed_ref_with_one_key() {
    KeyedCells { ids: &[Some("a"), Some("b"), Some("a")] }.to_html();
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "an element of ref qty in keyed-cells has a key={..} that wrote no key")]
fn debug_builds_stop_on_an_element_of_a_keyed_ref_without_a_key() {
    KeyedCells { ids: &[Some("a"), None] }.to_html();
}

/// A keyed cell in the page and one with the same key in a `<template>`'s content, which the
/// runtime's query for the ref's elements does not reach.
#[component]
fn TemplateKeys() -> impl Render {
    let cell = refs();
    html! {
        <div>
            <table>
                <tbody on:click={js::show(cell, "a")}><tr><td ref={cell} key="a">"1"</td></tr></tbody>
            </table>
            <template>
                <table><tbody><tr><td ref={cell} key="a">"2"</td></tr></tbody></table>
            </template>
        </div>
    }
}

#[test]
fn a_key_in_a_template_s_content_is_not_one_of_the_page_s() {
    let html = TemplateKeys {}.to_html();
    assert_eq!(html.matches(r#"<td data-ref="cell" data-key="a">"#).count(), 2, "{html}");
}

/// A keyed cell in the page and one with the same key in a `<noscript>`, whose content a browser
/// running the script reads as text.
#[component]
fn NoscriptKeys() -> impl Render {
    let cell = refs();
    html! {
        <div>
            <table>
                <tbody on:click={js::show(cell, "a")}><tr><td ref={cell} key="a">"1"</td></tr></tbody>
            </table>
            <noscript>
                <table><tbody><tr><td ref={cell} key="a">"2"</td></tr></tbody></table>
            </noscript>
        </div>
    }
}

#[test]
fn a_key_in_a_noscript_s_content_is_not_one_of_the_page_s() {
    let html = NoscriptKeys {}.to_html();
    assert_eq!(html.matches(r#"<td data-ref="cell" data-key="a">"#).count(), 2, "{html}");
}

/// Marks of an `<svg>`, one in its `<template>`, which in SVG is an element like any other: the
/// runtime's query finds what it holds.
#[component]
fn SvgTemplateKeys() -> impl Render {
    let mark = refs();
    html! {
        <svg>
            <g ref={mark} key="a"></g>
            <template><g ref={mark} key="a"></g></template>
        </svg>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref mark in one svg-template-keys have the key \"a\"")]
fn debug_builds_stop_on_equal_keys_in_an_svg_s_template() {
    SvgTemplateKeys {}.to_html();
}
/// A keyed label in the page and one with the same key in a `<template>` in an `<svg>`'s `<desc>`
/// and one in its `<title>`. Their children are HTML's (the HTML standard's integration points),
/// so each `<template>` is HTML's, and the runtime's query does not reach its content.
#[component]
fn DescTemplateKeys() -> impl Render {
    let label = refs();
    html! {
        <div>
            <span ref={label} key="a">"1"</span>
            <svg>
                <desc><template><span ref={label} key="a">"2"</span></template></desc>
                <title><template><span ref={label} key="a">"3"</span></template></title>
            </svg>
        </div>
    }
}

#[test]
fn a_key_in_a_template_in_an_svg_s_desc_or_title_is_not_one_of_the_page_s() {
    let html = DescTemplateKeys {}.to_html();
    assert_eq!(html.matches(r#"<span data-ref="label" data-key="a">"#).count(), 3, "{html}");
}

/// A mark keyed as its parent's is, in a `<template>` of a component's own markup.
#[component]
fn MarkTemplate(mark: Ref<el::SVGElement, script::NoRows, script::NoValue, script::Keyed>) -> impl Render {
    html! { <template><g ref={mark} key="a"></g></template> }
}

/// A mark and `MarkTemplate`'s copy of it, written into this `<svg>`: there the template is SVG's
/// and the runtime finds the copy, so the ref has two marks keyed `a`.
#[component]
fn OuterSvgKeys() -> impl Render {
    let mark = refs();
    html! {
        <svg>
            <g ref={mark} key="a"></g>
            <MarkTemplate mark={mark} />
        </svg>
    }
}

/// A limit `docs/design.md#choice-ref-values` states: a component's markup does not see the
/// `<svg>` its parent writes it into, so it takes its `<template>` for HTML's and its keys are not
/// checked. The check misses the duplicate rather than stop a render it cannot be sure of.
#[test]
fn a_key_in_a_template_a_component_writes_into_an_outer_svg_is_not_checked() {
    let html = OuterSvgKeys {}.to_html();
    assert_eq!(html.matches(r#"<g data-ref="mark" data-key="a">"#).count(), 2, "{html}");
}
/// Writes its children in an `<svg>`'s `<desc>`, whose children are HTML's.
#[component]
fn Description(children: impl Render) -> impl Render {
    html! { <desc>{children}</desc> }
}

/// A keyed label in the page, and its copy in a `<template>` among `Description`'s children in an
/// `<svg>`: the children are written in `<desc>`, so the template is HTML's and the runtime's
/// query does not reach the copy.
#[component]
fn DescribedKeys() -> impl Render {
    let label = refs();
    html! {
        <div>
            <span ref={label} key="a">"visible"</span>
            <svg>
                <Description>
                    <template><span ref={label} key="a">"hidden"</span></template>
                </Description>
            </svg>
        </div>
    }
}

/// The other side of the limit `docs/design.md#choice-ref-values` states: a component's children
/// do not see where it writes them, so a `<template>` among them is not taken for an `<svg>`'s,
/// and the check lets its keys pass rather than stop a correct render.
#[test]
fn a_key_in_a_template_among_a_component_s_children_is_not_checked() {
    let html = DescribedKeys {}.to_html();
    assert_eq!(html.matches(r#"<span data-ref="label" data-key="a">"#).count(), 2, "{html}");
}

/// Writes its children in a `<div>`.
#[component]
fn Boxed(children: impl Render) -> impl Render {
    html! { <div>{children}</div> }
}

/// Marks in an `<svg>` written among `Boxed`'s children, one in its `<template>`: a literal
/// `<svg>` is SVG's wherever the children land, so the runtime finds both.
#[component]
fn BoxedSvgKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <Boxed>
                <svg>
                    <g ref={mark} key="a"></g>
                    <template><g ref={mark} key="a"></g></template>
                </svg>
            </Boxed>
        </div>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref mark in one boxed-svg-keys have the key \"a\"")]
fn debug_builds_stop_on_equal_keys_in_an_svg_s_template_among_a_component_s_children() {
    BoxedSvgKeys {}.to_html();
}

/// A key written as it is by an `AttrValue` of the app's, which Corten's escapers would not write.
struct RawKey(&'static str);

impl crate::view::AttrValue for RawKey {
    fn write_attr(&self, name: &str, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        out.push_str(self.0);
        out.push('"');
    }
}

/// Two cells a browser reads as keyed `€` and U+0080: `&#128;` is the Windows-1252 euro to a
/// browser, which decoding it as a code point would take for the other cell's key.
#[component]
fn RawKeys() -> impl Render {
    let cell = refs();
    html! {
        <table>
            <tbody on:click={js::show(cell, "a")}>
                <tr>
                    <td ref={cell} key={RawKey("&#128;")}>"1"</td>
                    <td ref={cell} key={"\u{80}"}>"2"</td>
                </tr>
            </tbody>
        </table>
    }
}

#[test]
fn a_key_written_with_a_reference_corten_does_not_write_is_not_checked() {
    let html = RawKeys {}.to_html();
    assert!(html.contains(r#"<td data-ref="cell" data-key="&#128;">1</td>"#), "{html}");
}

/// The check reads a key as `getAttribute` does for the five references Corten's escapers write,
/// and leaves out a key with any other `&`, which only an app's own `AttrValue` writes.
#[test]
#[cfg(debug_assertions)]
fn a_key_is_read_with_corten_s_five_references_decoded_and_no_others() {
    use super::keys::{read, Read};
    let key = |value: &str| read(&format!(" data-key=\"{value}\""));
    for (written, reads) in
        [("a&amp;b", "a&b"), ("a&lt;b", "a<b"), ("a&gt;b", "a>b"), ("a&quot;b", "a\"b"), ("a&#39;b", "a'b"), ("&amp;lt;", "&lt;")]
    {
        assert_eq!(key(written), Read::Key(reads.into()), "{written}");
    }
    let text = "& < > \" ' &amp; &#97;";
    assert_eq!(key(&crate::html::escape(text)), Read::Key(text.into()), "what Corten writes reads back");
    assert_eq!(key("a\r\nb\rc\0"), Read::Key("a\nb\nc\u{FFFD}".into()));
    assert_eq!(read(" data-key"), Read::Key(String::new()));
    assert_eq!(read(""), Read::Absent);
    for raw in ["&#128;", "&#+97;", "&#97", "&#97;", "&nbsp;", "&#0;", "&#xD800;", "&#x110000;", "&apos;", "a&b"] {
        assert_eq!(key(raw), Read::Unknown, "{raw}");
    }
    assert_eq!(read(" data-key='a'"), Read::Unknown);
    assert_eq!(read(" data-key=\"a\"b\""), Read::Unknown);
}

/// A component with a keyed ref, the key written before the ref, rendered while another's
/// element is half written.
#[component]
fn InnerKeys() -> impl Render {
    let inner = refs();
    html! {
        <table>
            <tbody on:click={js::show(inner, "inner")}><tr><td key="inner" ref={inner}>"i"</td></tr></tbody>
        </table>
    }
}

/// The key, after rendering [`InnerKeys`] when `inner` is set.
fn rendering_inner_keys(key: &str, inner: bool) -> &str {
    if inner {
        InnerKeys {}.to_html();
    }
    key
}

/// Cells keyed by `keys`, each one's key written after its ref, rendering [`InnerKeys`] in its
/// `key={..}` when told to.
#[component]
fn NestedKeys<'a>(keys: &'a [(&'a str, bool)]) -> impl Render {
    let cell = refs();
    html! {
        <table>
            <tbody on:click={js::show(cell, "a")}>
                for (key, inner) in keys.iter() {
                    <tr><td ref={cell} key={rendering_inner_keys(key, *inner)}>"1"</td></tr>
                }
            </tbody>
        </table>
    }
}

#[test]
fn a_render_inside_a_key_leaves_the_element_s_ref_and_key_together() {
    let html = NestedKeys { keys: &[("a", true), ("inner", false)] }.to_html();
    assert_eq!(html.matches(r#"data-ref="cell""#).count(), 2, "{html}");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref cell in one nested-keys have the key \"a\"")]
fn debug_builds_stop_on_equal_keys_whatever_renders_inside_a_key() {
    NestedKeys { keys: &[("a", true), ("a", false)] }.to_html();
}

/// `view` written into a string of its own with `render`, not `to_html`.
fn rendered_alone(view: impl Render) -> String {
    let mut own = String::new();
    view.render(&mut own);
    own
}

/// A keyed mark in the page, and copies a view writes into strings of its own, which become
/// attributes' text: the browser finds one element of the ref.
#[component]
fn TitledKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <p title={html! { <span ref={mark} key="a"></span> }.to_html()}>"to_html"</p>
            <p title={rendered_alone(html! { <span ref={mark} key="a"></span> })}>"render"</p>
        </div>
    }
}

#[test]
fn a_key_a_view_writes_into_a_string_of_its_own_is_not_the_page_s() {
    let html = TitledKeys {}.to_html();
    assert_eq!(html.matches(r#"<span data-ref="mark" data-key="a"></span>"#).count(), 1, "{html}");
    assert_eq!(html.matches("&lt;span data-ref=&quot;titled-keys/mark&quot; data-key=&quot;a&quot;&gt;").count(), 2, "{html}");
}

/// Writes its children as its paragraph's title.
#[component]
fn Titled(children: impl Render) -> impl Render {
    html! { <p title={children.to_html()}>"Example"</p> }
}

/// A keyed mark in the page, and a copy among `Titled`'s children, which it writes as text.
#[component]
fn ChildTitledKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <Titled><span ref={mark} key="a"></span></Titled>
        </div>
    }
}

#[test]
fn a_key_among_children_a_component_writes_into_a_string_of_its_own_is_not_the_page_s() {
    let html = ChildTitledKeys {}.to_html();
    assert_eq!(html.matches(r#"<span data-ref="mark" data-key="a"></span>"#).count(), 1, "{html}");
    assert!(html.contains("&lt;span data-ref=&quot;child-titled-keys/mark&quot; data-key=&quot;a&quot;&gt;"), "{html}");
}

/// Two keyed marks in the page beside a view written into a string of its own: the page's are
/// still checked.
#[component]
fn TitledTwiceKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <p title={html! { <span ref={mark} key="b"></span> }.to_html()}>"Example"</p>
            <span ref={mark} key="a"></span>
        </div>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref mark in one titled-twice-keys have the key \"a\"")]
fn debug_builds_stop_on_equal_keys_in_the_page_beside_a_view_written_alone() {
    TitledTwiceKeys {}.to_html();
}

/// A keyed mark in the page, and copies an expression writes as markup into a `<textarea>` and an
/// HTML `<title>`, whose content a browser reads as text: the ref has one element.
#[component]
fn TextOnlyKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <textarea name="note">{html! { <span ref={mark} key="a"></span> }}</textarea>
            <title>{html! { <span ref={mark} key="a"></span> }}</title>
        </div>
    }
}

#[test]
fn a_key_in_a_textarea_or_title_is_not_one_of_the_page_s() {
    let html = TextOnlyKeys {}.to_html();
    assert_eq!(html.matches(r#"<span data-ref="mark" data-key="a"></span>"#).count(), 3, "{html}");
}

/// Writes its children as its `<textarea>`'s text.
#[component]
fn Note(children: impl Render) -> impl Render {
    html! { <textarea name="note">{children}</textarea> }
}

/// A keyed mark in the page, and a copy among `Note`'s children, which it writes into a
/// `<textarea>`.
#[component]
fn NoteKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <Note><span ref={mark} key="a"></span></Note>
        </div>
    }
}

#[test]
fn a_key_among_children_a_component_writes_into_a_textarea_is_not_the_page_s() {
    let html = NoteKeys {}.to_html();
    assert!(html.contains(r#"<textarea name="note"><span data-ref="mark" data-key="a"></span></textarea>"#), "{html}");
}

/// A keyed mark in the page, and copies an expression writes as markup into an `<iframe>` and an
/// `<xmp>`, whose content a browser reads as text: the ref has one element.
#[component]
fn FramedKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <iframe title="Preview">{html! { <span ref={mark} key="a"></span> }}</iframe>
            <xmp>{html! { <span ref={mark} key="a"></span> }}</xmp>
        </div>
    }
}

#[test]
fn a_key_an_expression_writes_into_an_iframe_or_xmp_is_not_one_of_the_page_s() {
    let html = FramedKeys {}.to_html();
    assert!(html.contains(r#"<iframe title="Preview"><span data-ref="mark" data-key="a"></span></iframe>"#), "{html}");
    assert!(html.contains(r#"<xmp><span data-ref="mark" data-key="a"></span></xmp>"#), "{html}");
}

/// Two keyed marks, one in an `<svg>`'s `<title>`, which is SVG's: what it holds is HTML's
/// elements, which the query finds.
#[component]
fn SvgTitleKeys() -> impl Render {
    let mark = refs();
    html! {
        <div>
            <span ref={mark} key="a"></span>
            <svg><title><span ref={mark} key="a">"Chart"</span></title></svg>
        </div>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref mark in one svg-title-keys have the key \"a\"")]
fn debug_builds_stop_on_equal_keys_in_an_svg_s_title() {
    SvgTitleKeys {}.to_html();
}

/// Two cells whose keys are written differently and read the same: `true` and `""` both read as
/// the empty string.
#[component]
fn BlankKeys() -> impl Render {
    let cell = refs();
    html! {
        <table>
            <tbody on:click={js::show(cell, "")}>
                <tr>
                    <td ref={cell} key={true}>"1"</td>
                    <td ref={cell} key="">"2"</td>
                </tr>
            </tbody>
        </table>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref cell in one blank-keys have the key \"\"")]
fn debug_builds_stop_on_keys_a_browser_reads_as_the_same_empty_one() {
    BlankKeys {}.to_html();
}

/// Two cells whose keys differ in a carriage return, which the browser reads as a line feed.
#[component]
fn NewlineKeys() -> impl Render {
    let cell = refs();
    html! {
        <table>
            <tbody on:click={js::show(cell, "a")}>
                <tr>
                    <td ref={cell} key={"a\rb"}>"1"</td>
                    <td ref={cell} key={"a\nb"}>"2"</td>
                </tr>
            </tbody>
        </table>
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "two elements of ref cell in one newline-keys have the key \"a\\nb\"")]
fn debug_builds_stop_on_keys_a_browser_reads_as_one_after_its_line_breaks() {
    NewlineKeys {}.to_html();
}

/// The key, or a panic when `fails` is set.
#[cfg(debug_assertions)]
fn failing_key(key: &str, fails: bool) -> &str {
    assert!(!fails, "a key that fails");
    key
}

/// A keyed cell in a `<template>`'s content whose key's expression may panic.
#[cfg(debug_assertions)]
#[component]
fn FailingKeys(fails: bool) -> impl Render {
    let cell = refs();
    html! {
        <div>
            <table><tbody on:click={js::show(cell, "a")}><tr><td ref={cell} key="b">"1"</td></tr></tbody></table>
            <template>
                <table><tbody><tr><td ref={cell} key={failing_key("a", fails)}>"2"</td></tr></tbody></table>
            </template>
        </div>
    }
}

#[test]
#[cfg(debug_assertions)]
fn a_render_that_unwinds_inside_a_template_and_a_tag_leaves_the_next_render_checked() {
    let failed = std::panic::catch_unwind(|| FailingKeys { fails: true }.to_html());
    assert!(failed.is_err());
    // Neither the template's content nor the half-written tag is still open: equal keys stop the
    // next render, and distinct ones do not.
    FailingKeys { fails: false }.to_html();
    let repeated = std::panic::catch_unwind(|| KeyedCells { ids: &[Some("a"), Some("a")] }.to_html());
    let message = repeated.expect_err("equal keys stop the render");
    let message = message.downcast_ref::<String>().map_or("", String::as_str);
    assert!(message.contains("two elements of ref qty in one keyed-cells have the key \"a\""), "{message}");
}

/// Release builds keep no record of keys: equal keys and a missing one render as written.
#[test]
#[cfg(not(debug_assertions))]
fn release_builds_do_not_check_keys() {
    let html = KeyedCells { ids: &[Some("a"), Some("a"), None] }.to_html();
    assert_eq!(html.matches(r#"<td data-key="a" data-ref="qty">"#).count(), 2, "{html}");
    assert_eq!(html.matches(r#"<td data-ref="qty">"#).count(), 1, "{html}");
    let html = NestedKeys { keys: &[("a", true), ("a", false)] }.to_html();
    assert_eq!(html.matches(r#"data-key="a""#).count(), 2, "{html}");
    BlankKeys {}.to_html();
    NewlineKeys {}.to_html();
    SvgTemplateKeys {}.to_html();
}
// The doctests' script for rows that give their script a value (`Ref::with`), shared here.
script::script!(mod priced = "../price_list.js");

/// Rows that each give their ref a value, a number for one handler and text for the other.
#[component]
fn PriceList<'a>(prices: &'a [(&'a str, f64)]) -> impl Render {
    let (body, row, named) = refs();
    html! {
        <table>
            <tbody ref={body} on:dblclick={priced::sort(body, row)}>
                for (name, cents) in prices.iter() {
                    <tr ref={row.with(*cents)}><td>{*name}</td></tr>
                }
            </tbody>
            <tfoot on:click={priced::sortByName(body, named)}>
                for (name, _) in prices.iter() {
                    <tr ref={named.with(*name)}><td>{*name}</td></tr>
                }
            </tfoot>
        </table>
    }
}

#[test]
fn a_ref_with_values_writes_each_as_json_beside_the_ref() {
    let html = PriceList { prices: &[("Lamp", 1250.0), ("It's \"<b>\" & more", f64::NAN)] }.to_html();
    assert_eq!(
        html,
        concat!(
            r#"<table data-scope="price-list"><tbody data-ref="body" data-on='dblclick:price_list.sort(@body,=row)'>"#,
            r#"<tr data-ref="row" data-ref-value='1250'><td>Lamp</td></tr>"#,
            r#"<tr data-ref="row" data-ref-value='null'><td>It&#39;s &quot;&lt;b&gt;&quot; &amp; more</td></tr></tbody>"#,
            r#"<tfoot data-on='click:price_list.sortByName(@body,=named)'>"#,
            r#"<tr data-ref="named" data-ref-value='"Lamp"'><td>Lamp</td></tr>"#,
            r#"<tr data-ref="named" data-ref-value='"It&#39;s \"&lt;b&gt;\" &amp; more"'><td>It&#39;s &quot;&lt;b&gt;&quot; &amp; more</td></tr>"#,
            r#"</tfoot></table>"#,
        )
    );
}

/// A ref's value a JavaScript number cannot hold exactly stops debug builds, as a handler's
/// number argument does.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "beyond what a JavaScript number holds exactly")]
fn a_ref_value_javascript_cannot_hold_exactly_stops_debug_builds() {
    #[component]
    fn Ids<'a>(ids: &'a [u64]) -> impl Render {
        let (body, row) = refs();
        html! {
            <table>
                <tbody ref={body} on:dblclick={priced::sort(body, row)}>
                    for id in ids.iter() { <tr ref={row.with(id)}></tr> }
                </tbody>
            </table>
        }
    }
    assert!(Ids { ids: &[(1 << 53) - 1] }.to_html().contains("data-ref-value='9007199254740991'"));
    Ids { ids: &[u64::MAX] }.to_html();
}

/// A view, for the page test below.
#[component(view)]
fn Badge(n: u32) -> impl Render {
    html! { <b>{n}</b> }
}

/// A view with a 64-bit number property.
#[component(view)]
fn Order(id: u64) -> impl Render {
    html! { <b>{id}</b> }
}

#[test]
fn a_view_binds_one_class_to_a_boolean_not_a_writable_class_name() {
    #[component(view)]
    fn Choice<'a>(id: u32, selected: bool, other: &'a str, warm: bool) -> impl Render {
        html! {
            <tr key={id} class={selected.then_some("danger")}>
                <td class={other}>{id}</td>
                // A class read at run time is not a property: a script could not tell which
                // name it switches.
                <td class={warm.then_some(other)}></td>
            </tr>
        }
    }
    let view = Choice.view.unwrap();
    assert!(view.ts.contains("selected: boolean;"), "{}", view.ts);
    assert!(!view.ts.contains("other:"), "{}", view.ts);
    assert!(!view.ts.contains("warm:"), "{}", view.ts);
    assert!(view.js.contains(r#"this.el.classList.contains("danger")"#), "{}", view.js);
    // Clearing the last class removes the attribute, as the server leaves it out.
    let set =
        r#"{ const e = this.el; const c = e.classList; if (!c.toggle("danger", v) && !c.length) e.removeAttribute("class"); }"#;
    assert!(view.js.contains(set), "{}", view.js);
    assert!(view.js.contains(r#"if (!c.toggle("danger", data.selected) && !c.length)"#), "{}", view.js);
    assert_eq!(
        Choice { id: 1, selected: true, other: "cell", warm: true }.to_html(),
        r#"<tr data-key="1" class="danger"><td class="cell">1</td><td class="cell"></td></tr>"#
    );
    assert_eq!(
        Choice { id: 1, selected: false, other: "cell", warm: false }.to_html(),
        r#"<tr data-key="1"><td class="cell">1</td><td></td></tr>"#
    );
}

/// The server writes a `bool` in `value` as a word, so the view reads and writes that word: on an
/// `<input>` through what it shows, elsewhere through the attribute. Any other attribute is there or not.
#[test]
fn a_views_bool_in_value_is_the_word_the_server_writes() {
    #[component(view)]
    fn Task(id: u32, done: bool, late: bool, open: bool) -> impl Render {
        html! {
            <li key={id} data-open={open}>
                <input type="hidden" name="done" value={done}>
                <button name="late" value={late} class={late.then_some("late")}>{id}</button>
            </li>
        }
    }
    let view = Task.view.unwrap();
    for part in [
        r#"get done() { return this.el.firstElementChild.value === "true"; }"#,
        "set done(v) { value(this.el.firstElementChild, String(v)); }",
        r#"get late() { return this.el.firstElementChild.nextElementSibling.getAttribute("value") === "true"; }"#,
        r#"set late(v) { this.el.firstElementChild.nextElementSibling.setAttribute("value", String(v)); "#,
        r#"c.toggle("late", v)"#,
        r#"get open() { return this.el.hasAttribute("data-open"); }"#,
        // `fill` writes the same.
        "value(el.firstElementChild, String(data.done));",
        r#"el.firstElementChild.nextElementSibling.setAttribute("value", String(data.late));"#,
        r#"c.toggle("late", data.late)"#,
    ] {
        assert!(view.js.contains(part), "{part}: {}", view.js);
    }
    for part in ["done: boolean;", "late: boolean;", "open: boolean;"] {
        assert!(view.ts.contains(part), "{part}: {}", view.ts);
    }
    assert_eq!(
        Task { id: 1, done: false, late: true, open: false }.to_html(),
        r#"<li data-key="1"><input type="hidden" name="done" value="false"><button name="late" value="true" class="late">1</button></li>"#
    );
}

#[test]
fn a_views_class_switch_is_the_sheets_class_on_the_server_and_in_the_page() {
    #[component(view, css)]
    fn ShadowedChoice(id: u32, hot: bool) -> impl Render {
        // An item named like the sheet's class, where the markup is: the switch is still `.hot`,
        // the class the view's script reads and switches.
        #[allow(dead_code, non_upper_case_globals)]
        const Hot: crate::style::Class = crate::style::Class::__new("elsewhere");
        html! { <li key={id} class={hot.then_some(Hot)}>{id}</li> }
    }
    let view = ShadowedChoice.view.unwrap();
    assert!(view.js.contains(r#"this.el.classList.contains("shadowed-choice__hot")"#), "{}", view.js);
    assert!(view.js.contains(r#"c.toggle("shadowed-choice__hot", data.hot)"#), "{}", view.js);
    assert_eq!(ShadowedChoice { id: 1, hot: true }.to_html(), r#"<li data-key="1" class="shadowed-choice__hot">1</li>"#);
    assert_eq!(ShadowedChoice { id: 1, hot: false }.to_html(), r#"<li data-key="1">1</li>"#);
}

#[test]
fn only_the_class_attribute_switches_a_sheets_class_not_one_ending_in_class() {
    #[component(css)]
    fn DataClassBeside(hot: bool) -> impl Render {
        // `data-class` keeps whatever `Hot` names where the markup is.
        #[allow(non_upper_case_globals)]
        const Hot: &str = "priority";
        html! { <p class={hot.then_some(Hot)} data-class={hot.then_some(Hot)}>"x"</p> }
    }
    assert_eq!(DataClassBeside { hot: true }.to_html(), r#"<p class="data-class-beside__hot" data-class="priority">x</p>"#);
    assert_eq!(DataClassBeside { hot: false }.to_html(), "<p>x</p>");
}

#[test]
fn a_view_property_named_by_a_raw_identifier_is_its_plain_name_in_the_page() {
    #[component(view)]
    fn Keyword<'a>(r#type: &'a str, r#loop: u32, r#async: bool) -> impl Render {
        html! {
            <p key={r#loop} data-type={r#type} class={r#async.then_some("busy")}>
                <b>{r#loop}</b>
            </p>
        }
    }
    let view = Keyword.view.unwrap();
    assert!(!view.js.contains("r#") && !view.ts.contains("r#"), "{}\n{}", view.js, view.ts);
    for part in ["get type() {", "set loop(v) {", "get async() {", "String(data.loop)", "data.type", "data.async"] {
        assert!(view.js.contains(part), "{part}: {}", view.js);
    }
    for part in ["type: string;", "loop: number;", "async: boolean;"] {
        assert!(view.ts.contains(part), "{part}: {}", view.ts);
    }
    assert_eq!(
        Keyword { r#type: "t", r#loop: 7, r#async: true }.to_html(),
        r#"<p data-key="7" data-type="t" class="busy"><b>7</b></p>"#
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "view property id = 18446744073709551615 is beyond what a JavaScript number holds exactly")]
fn a_view_number_javascript_cannot_hold_exactly_stops_debug_builds() {
    assert_eq!(Order { id: (1 << 53) - 1 }.to_html(), "<b>9007199254740991</b>");
    Order { id: u64::MAX }.to_html();
}

/// The whole URL in `body` that ends with `end`, from the quote before it.
fn url_in<'a>(body: &'a str, end: &str) -> &'a str {
    let at = body.find(&format!("{end}\"")).unwrap_or_else(|| panic!("no URL ending {end} in {body}")) + end.len();
    let start = body[..at].rfind('"').expect("a quoted URL") + 1;
    &body[start..at]
}

#[tokio::test]
async fn a_page_loads_its_handler_modules_as_module_scripts_and_the_views_only_for_one_that_imports_them() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let get_page = |app: crate::Router| async move {
        let res = app.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let handlers =
        Table::new().route(
            "/",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
            }),
        );
    let body = get_page(crate::App::new(Routes::from(handlers)).components(&[LineItem, Badge]).router()).await;
    // No import map names the views: their URL is beside the scripts', which carry the assets' version.
    assert!(!body.contains("importmap"), "{body}");
    let views = format!("{}views.js", url_in(&body, "scripts/line_item.js").trim_end_matches("scripts/line_item.js"));
    // Its module does not import the views, so the page does not fetch them.
    assert!(!body.contains(&format!(r#"<link rel="modulepreload" href="{views}">"#)), "{body}");
    // The handler module is a module script of the page, and hands its exports to the runtime as it runs.
    let module = views.replace("/views.js", "/scripts/line_item.js");
    assert!(body.contains(&format!(r#"<script type="module" src="{module}"></script>"#)), "{body}");
    let app = crate::App::new(Routes::new()).components(&[LineItem, Badge]).router();
    let res = app.oneshot(Request::get(&module).body(Body::empty()).unwrap()).await.unwrap();
    let source = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    // Served without its comments, each line where it was, then the three lines that hand it over.
    let file = include_str!("line_item.js");
    assert!(file.contains("/** @param {HTMLButtonElement} save */") && file.starts_with("// @ts-check"));
    assert!(!source.contains("@param") && !source.contains("@ts-check"), "{source}");
    assert_eq!(source.lines().count(), file.lines().count() + 3, "{source}");
    assert_eq!(
        source.lines().position(|l| l.starts_with("export function confirm")),
        file.lines().position(|l| l.starts_with("export function confirm"))
    );
    // The lines import the runtime by its URL.
    assert!(
        source.ends_with(&format!(
            concat!(
                "import \"{}\";\n",
                "import * as __corten_self from \"./line_item.js\";\n",
                "document.dispatchEvent(new CustomEvent(\"corten:module\", {{ detail: {{ name: \"line_item\", url: import.meta.url, exports: __corten_self }} }}));\n"
            ),
            crate::runtime_path()
        )),
        "{source}"
    );
    // A page whose handlers need no module has nothing to import the views.
    let plain = Table::new()
        .route("/", get(|req: crate::Req| async move { crate::tests::TestPage::test_page(&req, "Badge", Badge { n: 1 }) }));
    let body = get_page(crate::App::new(Routes::from(plain)).components(&[LineItem, Badge]).router()).await;
    assert!(!body.contains("modulepreload") && !body.contains(r#"src="/assets/"#), "{body}");
}

/// A script that imports a typed event brings it: the app lists the script alone, and a page
/// whose handlers are in it fetches `corten/events` with the script, not after it.
#[tokio::test]
async fn a_script_brings_the_events_it_imports_and_its_page_fetches_them_with_it() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let get_page = |app: crate::Router| async move {
        let res = app.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let grid = Table::new().route(
        "/",
        get(|req: crate::Req| async move { crate::tests::TestPage::test_page(&req, "Stock", StockGrid { rows: &[("a", 1)] }) }),
    );
    let body = get_page(crate::App::new(Routes::from(grid)).components(&[js::COMPONENT]).router()).await;
    let events = url_in(&body, "/events.js");
    assert!(events.ends_with("/events.js"), "{body}");
    assert!(body.contains(&format!(r#"<link rel="modulepreload" href="{events}">"#)), "{body}");
    let app = crate::App::new(Routes::new()).components(&[js::COMPONENT]).router();
    let res = app.oneshot(Request::get(events).body(Body::empty()).unwrap()).await.unwrap();
    let source = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(source.contains("export const RowToggled = event(\"row-toggled\");"), "{source}");
    // A page whose handlers are in a script that imports no event does not fetch them.
    let lines =
        Table::new().route(
            "/",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
            }),
        );
    let body = get_page(crate::App::new(Routes::from(lines)).components(&[LineItem, js::COMPONENT]).router()).await;
    assert!(body.contains("/scripts/line_item.js") && !body.contains("events.js\">"), "{body}");
}

#[component(js)]
fn KeyPause() -> impl Render {
    html! { <button on:document:keydown={js::press(event, target)}>"Pause"</button> }
}

/// `corten/keys` is served only to an app with a script that imports it, which imports it by URL,
/// and a page whose handlers are in that script fetches it with the script, not after it.
#[tokio::test]
async fn a_script_that_imports_corten_keys_brings_it_and_its_page_fetches_it_with_it() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let fetch = |app: crate::Router, uri: String| async move {
        let res = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let routes = || {
        Table::new()
            .route("/", get(|req: crate::Req| async move { crate::tests::TestPage::test_page(&req, "Prices", KeyPause {}) }))
            .route(
                "/cart",
                get(|req: crate::Req| async move {
                    crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
                }),
            )
    };
    let app = || crate::App::new(Routes::from(routes())).components(&[KeyPause, LineItem]).router();
    let body = fetch(app(), "/".into()).await;
    let keys = url_in(&body, "/scripts/corten-keys.js");
    assert!(keys.ends_with("/scripts/corten-keys.js"), "{body}");
    let pause = keys.replace("/corten-keys.js", "/key_pause.js");
    assert!(
        body.contains(&format!(r#"<script type="module" src="{pause}"></script><link rel="modulepreload" href="{keys}">"#)),
        "{body}"
    );
    let source = fetch(app(), keys.to_string()).await;
    assert!(source.contains("export{") && source.contains(" as shortcut}"), "{source}");
    // A page the runtime swaps in carries it too, so it is fetched with the script there as well.
    let res = app().oneshot(Request::get("/").header("corten", "nav").body(Body::empty()).unwrap()).await.unwrap();
    let swap = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(swap.contains(&format!(r#"<link rel="modulepreload" href="{keys}">"#)) && !swap.contains("<script"), "{swap}");
    // Its own page's handlers import nothing from it, so it does not fetch it.
    let cart = fetch(app(), "/cart".into()).await;
    assert!(cart.contains("/scripts/line_item.js") && !cart.contains(r#"corten-keys.js">"#), "{cart}");
    // An app with no script that imports it does not serve it or name it.
    let lines = crate::App::new(Routes::from(routes())).components(&[LineItem]).router();
    let cart = fetch(lines, "/cart".into()).await;
    assert!(!cart.contains("corten/keys"), "{cart}");
}
/// The formatter a format argument needs is a module of its own: a page whose handlers take a
/// format loads it with theirs, and a page whose handlers take none does not.
#[tokio::test]
async fn a_page_loads_the_format_module_only_when_its_handlers_take_a_format() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let fetch = |app: crate::Router, uri: String| async move {
        let res = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let routes = Table::new()
        .route(
            "/priced",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Priced", Priced { t: Msg::for_locale("en") })
            }),
        )
        .route(
            "/cart",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
            }),
        );
    let app = || crate::App::new(Routes::from(routes.clone())).components(&[shared::COMPONENT, LineItem, Badge]).router();
    let priced = fetch(app(), "/priced".into()).await;
    let src = |name: &str| {
        priced
            .split(r#"<script type="module" src=""#)
            .skip(1)
            .map(|s| s.split('"').next().unwrap())
            .find(|s| s.ends_with(name))
            .map(str::to_string)
    };
    assert!(src("/scripts/shared.js").is_some(), "{priced}");
    let format = src("/scripts/corten-format.js").expect("the format module is a module script of the page");
    let cart = fetch(app(), "/cart".into()).await;
    assert!(cart.contains("/scripts/line_item.js") && !cart.contains("corten-format"), "{cart}");
    let source = fetch(app(), format).await;
    assert!(source.contains("formatter") && source.contains(r#"name: "corten-format""#), "{source}");
}

/// What finds a field's control is a module of its own, as the formatter is: a page whose handlers
/// take a field loads it with theirs, and a page whose handlers take none does not.
#[tokio::test]
async fn a_page_loads_the_field_module_only_when_its_handlers_take_a_field() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let fetch = |app: crate::Router, uri: String| async move {
        let res = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let routes = Table::new()
        .route(
            "/shipping",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Shipping", Shipping { key: &String::from("a") })
            }),
        )
        .route(
            "/priced",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Priced", Priced { t: Msg::for_locale("en") })
            }),
        );
    let app = || crate::App::new(Routes::from(routes.clone())).components(&[shared::COMPONENT]).router();
    let shipping = fetch(app(), "/shipping".into()).await;
    let field = shipping
        .split(r#"<script type="module" src=""#)
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .find(|s| s.ends_with("/scripts/corten-field.js"))
        .map(str::to_string)
        .expect("the field module is a module script of the page");
    assert!(shipping.contains("/scripts/shared.js") && !shipping.contains("corten-format"), "{shipping}");
    let priced = fetch(app(), "/priced".into()).await;
    assert!(priced.contains("/scripts/shared.js") && !priced.contains("corten-field"), "{priced}");
    let source = fetch(app(), field).await;
    assert!(source.contains("given") && source.contains(r#"name: "corten-field""#), "{source}");
}

script::script!(mod relayed = "relay.js");
script::script!(mod chained = "chain.js");

/// A page the runtime swaps in carries what its handler modules import, as a full load's head
/// does, so the runtime fetches it with them rather than once each arrives: a module of the
/// script's directory, the views and the typed events. Not the modules themselves, which the
/// runtime imports, and nothing for a page whose modules import nothing.
#[tokio::test]
async fn a_swapped_in_page_preloads_what_its_handler_modules_import() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let routes =
        Table::new()
            .route(
                "/relay",
                get(|req: crate::Req| async move {
                    crate::tests::TestPage::test_page(&req, "Relay", html! { <p on:click={relayed::relay()}>"x"</p> })
                }),
            )
            .route(
                "/stock",
                get(|req: crate::Req| async move {
                    crate::tests::TestPage::test_page(&req, "Stock", StockGrid { rows: &[("a", 1)] })
                }),
            )
            .route(
                "/cart",
                get(|req: crate::Req| async move {
                    crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
                }),
            )
            .route(
                "/both",
                get(|req: crate::Req| async move {
                    let view = html! {
                        <p on:click={relayed::relay()}>"x"</p>
                        <p on:click={chained::chain()}>"y"</p>
                    };
                    crate::tests::TestPage::test_page(&req, "Both", view)
                }),
            );
    let components = [shared::COMPONENT, relayed::COMPONENT, chained::COMPONENT, js::COMPONENT, LineItem, Badge];
    let fetch = |uri: &'static str, nav: bool| {
        let app = crate::App::new(Routes::from(routes.clone())).components(&components).router();
        async move {
            let mut req = Request::get(uri);
            if nav {
                req = req.header("corten", "nav");
            }
            let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
        }
    };
    let preloads = |body: &str| -> Vec<String> {
        body.split(r#"<link rel="modulepreload" href=""#).skip(1).map(|s| s.split('"').next().unwrap().to_string()).collect()
    };
    let full = fetch("/relay", false).await;
    let swap = fetch("/relay", true).await;
    let ends = |list: &[String]| list.iter().map(|s| s.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ends(&preloads(&full)), ["shared.js", "views.js"], "{full}");
    assert_eq!(preloads(&swap), preloads(&full), "the same URLs as the full load's head: {swap}");
    assert!(!swap.contains("<script") && !swap.contains("relay.js"), "the runtime imports the module itself: {swap}");
    // The typed events, for a module that imports them.
    let stock = fetch("/stock", true).await;
    assert_eq!(ends(&preloads(&stock)), ["events.js"], "{stock}");
    // A module that imports nothing: nothing more in the swap.
    let cart = fetch("/cart", true).await;
    assert!(!cart.contains("modulepreload"), "{cart}");
    // Two modules: one imports the other, which imports a module both name. Each import is carried
    // once, the second level included; relay.js is one of chain.js's imports, so it comes too.
    let both = fetch("/both", true).await;
    assert_eq!(ends(&preloads(&both)), ["shared.js", "relay.js", "views.js"], "{both}");
}

/// A page whose handlers call a module the app does not serve fails in a debug build (a router
/// test finds it), instead of rendering a page whose handlers would do nothing.
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_page_whose_handlers_call_an_unserved_module_fails_in_debug_builds() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let page = || {
        Table::new().route(
            "/",
            get(|req: crate::Req| async move {
                crate::tests::TestPage::test_page(&req, "Cart", LineItem { name: "Lamp", quantity: 2 })
            }),
        )
    };
    let res = crate::App::new(Routes::from(page())).components(&[Badge]).router();
    let res = res.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), http::StatusCode::INTERNAL_SERVER_ERROR);
    let res = crate::App::new(Routes::from(page())).components(&[LineItem, Badge]).router();
    let res = res.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), http::StatusCode::OK, "listed, it is served");
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&body).contains("line_item.js"));
}

script::script!(mod feed = "feed.js");

/// A page loads the handlers runtime when its document says `<Corten handlers />`, and the whole
/// runtime when it says `<Corten />`. The handlers page loads its scripts from the copies linked
/// to that runtime, with the CSP every page has; the whole page is as every page was. A swap
/// names no runtime.
#[tokio::test]
async fn a_page_loads_the_runtime_its_document_says() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use crate::script::Runtime;
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn single(req: crate::Req) -> crate::HtmlResult {
        req.page(Single { req: &req, children: html! { <Tally /> } })
    }
    async fn whole(req: crate::Req) -> crate::HtmlResult {
        req.page(Bare { req: &req, children: html! { <Tally /> } })
    }
    let routes = Table::new().route("/tally", get(single)).route("/whole", get(whole));
    let components = [Tally];
    let fetch = |uri: &'static str, nav: bool| {
        let app = crate::App::new(Routes::from(routes.clone())).components(&components).router();
        async move {
            let mut req = Request::get(uri);
            if nav {
                req = req.header("corten", "nav");
            }
            let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), http::StatusCode::OK, "{uri}");
            let csp = res.headers()[http::header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string();
            (csp, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
        }
    };
    let mut policies = Vec::new();
    for (uri, runtime) in [("/tally", Runtime::Handlers), ("/whole", Runtime::Whole)] {
        let (csp, body) = fetch(uri, false).await;
        let (loads, other) = match runtime {
            Runtime::Handlers => (crate::handlers_path(), crate::runtime_path()),
            Runtime::Whole => (crate::runtime_path(), crate::handlers_path()),
        };
        assert!(body.contains(&format!(r#"<script type="module" src="{loads}"></script>"#)), "{uri}: {body}");
        assert!(!body.contains(other), "{uri} never names the other build: {body}");
        // Its scripts are the ones linked to the runtime it loads.
        let handlers_dir = format!("/{}scripts/", crate::assets::HANDLERS_DIR);
        assert_eq!(body.contains(&format!("{handlers_dir}tally.js")), runtime == Runtime::Handlers, "{uri}: {body}");
        policies.push(csp.split("'nonce-").next().unwrap().to_string());
    }
    // Neither has an inline script, so both have the same policy.
    assert_eq!(policies[0], policies[1]);
    // A swap names no runtime: the document it is drawn into keeps the one it loaded.
    let (_, swap) = fetch("/tally", true).await;
    assert!(!swap.contains("/corten/"), "{swap}");
    // Both builds are served, versioned and cached for good.
    for path in [crate::runtime_path(), crate::handlers_path()] {
        let app = crate::App::new(Routes::from(routes.clone())).components(&components).router();
        let res = app.oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), http::StatusCode::OK, "{path}");
        assert_eq!(res.headers()[http::header::CACHE_CONTROL], "public, max-age=31536000, immutable", "{path}");
    }
}

/// A layout that says `<Corten handlers />`, with no link of its own, as a single-screen app's.
#[component]
fn Single<'a>(req: &'a crate::Req, children: impl Render) -> impl crate::Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Page"</title>
                <Corten handlers />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

/// A document that says `<Corten handlers />` after it writes the URL of a module that needs the
/// whole runtime: the URL is looked up as the page ends, so it counts all the same.
#[component]
fn Early<'a>(req: &'a crate::Req) -> impl crate::Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Page"</title>
                <link rel="modulepreload" href={req.asset(APP_JS)}>
                <Corten handlers />
            </head>
            <body><main><Tally /></main></body>
        </html>
    }
}

/// A document whose body formats the URL of a module that needs the whole runtime before its
/// markup, which says `<Corten handlers />`, starts.
#[component]
fn Formatted<'a>(req: &'a crate::Req, file: crate::assets::Asset) -> impl crate::Document {
    let src = req.asset(file).to_string();
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Page"</title>
                <Corten handlers />
            </head>
            <body>
                <main>
                    <Tally />
                    <p>{src}</p>
                </main>
            </body>
        </html>
    }
}

/// A layout that says `<Corten handlers />` and writes a note it is given.
#[component]
fn Noted<'a>(req: &'a crate::Req, note: String, children: impl Render) -> impl crate::Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Page"</title>
                <Corten handlers />
            </head>
            <body>
                <main>
                    {children}
                    <p>{note}</p>
                </main>
            </body>
        </html>
    }
}

/// A page component that wraps that layout and gives it a module's URL, formatted, as a prop.
#[component]
fn Wrapped<'a>(req: &'a crate::Req, file: crate::assets::Asset) -> impl crate::Document {
    html! {
        <Noted req={req} note={req.asset(file).to_string()}>
            <Tally />
        </Noted>
    }
}

/// The same layout, loading the whole runtime.
#[component]
fn Bare<'a>(req: &'a crate::Req, children: impl Render) -> impl crate::Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Page"</title>
                <Corten />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

fn linked() -> impl Render {
    html! {
        <Tally />
        <a href="https://example.com/">"Elsewhere"</a>
    }
}

fn with_form() -> impl Render {
    html! {
        <Tally />
        <form method="post"><button>"Go"</button></form>
    }
}

/// A part read later, as `ReadAgain::now` writes one: its route needs a patch handler, which this
/// test has no use for.
struct Waiting;

impl Render for Waiting {
    fn render(&self, out: &mut String) {
        crate::script::uses(crate::script::PART_MODULE);
        out.push_str(r#"<template data-corten-read-now data-from="/"></template>"#);
    }
}

/// A page that says `<Corten handlers />` keeps that runtime with a link, a typed spread or a form,
/// which work as plain HTML, and gets the whole runtime when it draws what has none to fall back
/// to: a `<corten-live>`, a part read later, a page to read again, a `data-corten-` attribute from
/// a spread of pairs, the URL of a script module of its own that needs it (`req.asset`, written or
/// formatted, before `<Corten handlers />`, in a document's body before its markup or in a prop a
/// page gives its layout; one that takes only `keep` and `ready` keeps the handlers runtime), an
/// inline module script importing the runtime (`corten::runtime_path()`), or a module its handlers
/// call that imports more from `corten` (`subscribe`). So does a release build: nothing is looked
/// for but what the render already holds.
#[tokio::test]
async fn a_handlers_page_gets_the_whole_runtime_when_it_draws_what_only_that_acts_on() {
    use crate::body::Body;
    use crate::router::{get, Table};
    use http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    macro_rules! single {
        ($view:expr) => {
            get(|req: crate::Req| async move {
                let page: crate::HtmlResult = req.page(Single { req: &req, children: $view });
                page
            })
        };
    }
    async fn nav(req: crate::Req) -> crate::HtmlResult {
        req.page(Single { req: &req, children: nav_link(&req) })
    }
    async fn asset(req: crate::Req) -> crate::HtmlResult {
        req.page(Single { req: &req, children: own_module(&req, APP_JS) })
    }
    async fn light(req: crate::Req) -> crate::HtmlResult {
        req.page(Single { req: &req, children: own_module(&req, LIGHT_JS) })
    }
    async fn formatted(req: crate::Req) -> crate::HtmlResult {
        req.page(Single { req: &req, children: formatted_module(&req) })
    }
    async fn early(req: crate::Req) -> crate::HtmlResult {
        req.page(Early { req: &req })
    }
    async fn body(req: crate::Req) -> crate::HtmlResult {
        req.page(Formatted { req: &req, file: APP_JS })
    }
    async fn body_light(req: crate::Req) -> crate::HtmlResult {
        req.page(Formatted { req: &req, file: LIGHT_JS })
    }
    async fn prop(req: crate::Req) -> crate::HtmlResult {
        req.page(Wrapped { req: &req, file: APP_JS })
    }
    async fn prop_light(req: crate::Req) -> crate::HtmlResult {
        req.page(Wrapped { req: &req, file: LIGHT_JS })
    }
    let routes = Table::new()
        .route("/tally", single!(html! { <Tally /> }))
        .route("/link", single!(linked()))
        .route("/nav", get(nav))
        .route("/form", single!(with_form()))
        .route("/feed", single!(html! { <p on:click={feed::follow()}>"x"</p> }))
        .route("/live", single!(live()))
        .route("/part", single!(waiting()))
        .route("/again", single!(again()))
        .route("/pairs", single!(pairs()))
        .route("/asset", get(asset))
        .route("/light", get(light))
        .route("/formatted", get(formatted))
        .route("/early", get(early))
        .route("/body", get(body))
        .route("/body-light", get(body_light))
        .route("/prop", get(prop))
        .route("/prop-light", get(prop_light))
        .route("/inline", single!(inline()));
    let components = [Tally, feed::COMPONENT];
    let fetch = |uri: &'static str, dev: bool| {
        let app = crate::App::new(Routes::from(routes.clone())).components(&components).assets(Modules).dev(dev).router();
        async move {
            let res = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), http::StatusCode::OK, "{uri}");
            String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
        }
    };
    let loads = |body: &str, runtime: crate::script::Runtime| {
        body.contains(&format!(r#"<script type="module" src="{}">"#, runtime.path()))
    };
    for dev in [false, true] {
        for uri in ["/tally", "/link", "/nav", "/form", "/light", "/body-light", "/prop-light"] {
            let body = fetch(uri, dev).await;
            assert!(loads(&body, crate::script::Runtime::Handlers), "{uri}: {body}");
        }
        let whole =
            ["/feed", "/live", "/part", "/again", "/pairs", "/asset", "/formatted", "/early", "/body", "/prop", "/inline"];
        for uri in whole {
            let body = fetch(uri, dev).await;
            assert!(loads(&body, crate::script::Runtime::Whole) && !body.contains(crate::handlers_path()), "{uri}: {body}");
            assert!(!body.contains(crate::assets::HANDLERS_DIR), "{uri}: its scripts are the whole runtime's: {body}");
        }
    }
}

/// The documents `Corten`'s `compile_fail` doctests refuse under `<Corten handlers />` compile
/// under `<Corten />` and `handlers={false}`, so each is refused for what that runtime lacks alone;
/// and `handlers={true}` is `handlers`.
#[test]
fn the_documents_refused_under_handlers_compile_under_the_whole_runtime() {
    #[component]
    fn Board() -> impl crate::Document {
        html! {
            <html lang="en">
                <head>
                    <title>"Prices"</title>
                    <Corten />
                </head>
                <body><main><corten-live src={Live}></corten-live></main></body>
            </html>
        }
    }
    #[component]
    fn Waiting() -> impl crate::Document {
        html! {
            <html lang="en">
                <head>
                    <title>"Waiting"</title>
                    <Corten />
                </head>
                <body><main><template data-corten-read-now data-from="/"></template></main></body>
            </html>
        }
    }
    #[component]
    fn Either(light: bool) -> impl crate::Document {
        let _ = light;
        html! {
            <html lang="en">
                <head>
                    <title>"Either"</title>
                    <Corten handlers={false} />
                </head>
                <body><main></main></body>
            </html>
        }
    }
    #[component]
    fn Light() -> impl crate::Document {
        html! {
            <html lang="en">
                <head>
                    <title>"Light"</title>
                    <Corten handlers={true} />
                </head>
                <body><main></main></body>
            </html>
        }
    }
    let _ = Light {}.to_html();
    assert!(Board {}.to_html().contains("<corten-live"));
    assert!(Waiting {}.to_html().contains("data-corten-read-now"));
    assert!(Either { light: true }.to_html().contains("<main></main>"));
}

fn live() -> impl Render {
    html! {
        <Tally />
        <corten-live src={Live}></corten-live>
    }
}

fn waiting() -> impl Render {
    html! {
        <Tally />
        <p>{Waiting}</p>
    }
}

fn again() -> impl Render {
    html! {
        <Tally />
        {crate::page::ReadAgain { after: std::time::Duration::from_secs(2) }}
    }
}

fn pairs() -> impl Render {
    html! {
        <Tally />
        <p {..[("data-corten-read-again", "2")]}>"Later"</p>
    }
}

/// A static directory with a module that needs the whole runtime (`subscribe`) and one that takes
/// only what the handlers runtime has.
struct Modules;

impl crate::assets::Embed for Modules {
    const DIR: &'static str = "";
    const OWNER: &'static str = "script::tests::Modules";
    const FILES: &'static [(&'static str, &'static [u8])] = &[
        ("app.js", b"import { subscribe } from \"corten\";\nexport const s = subscribe;\n"),
        ("light.js", b"import { keep } from \"corten\";\nexport const k = keep;\n"),
    ];
}

const APP_JS: crate::assets::Asset = crate::assets::Asset::__embedded(&<Modules as crate::assets::Embed>::OWNER, "app.js");
const LIGHT_JS: crate::assets::Asset = crate::assets::Asset::__embedded(&<Modules as crate::assets::Embed>::OWNER, "light.js");

fn own_module(req: &crate::Req, file: crate::assets::Asset) -> impl Render + '_ {
    html! {
        <Tally />
        <script type="module" src={req.asset(file)}></script>
    }
}

fn formatted_module(req: &crate::Req) -> impl Render + '_ {
    html! {
        <Tally />
        <p>{req.asset(APP_JS).to_string()}</p>
    }
}

fn nav_link(req: &crate::Req) -> impl Render + '_ {
    html! {
        <Tally />
        <a {..req.nav(&Live)}>"Live"</a>
    }
}

fn inline() -> impl Render {
    html! {
        <Tally />
        {InlineModule}
    }
}

/// A layout's own inline module script, which imports the runtime by its URL (`html!` keeps a
/// `<script>` to literal text, so it is written as the layout's own `Render`).
struct InlineModule;

impl Render for InlineModule {
    fn render(&self, out: &mut String) {
        out.push_str("<script type=\"module\">import { ready } from \"");
        out.push_str(crate::runtime_path());
        out.push_str("\";</script>");
    }
}

/// What each script imports, read at startup as the browser reads it: the names it takes from
/// `corten`, the modules it names, and whether it computes one.
#[test]
fn a_script_says_what_it_imports() {
    let of = |source: &'static str| crate::script::imports_of(source);
    assert_eq!(of(Tally.script.unwrap().source).from_corten, ["keep"]);
    assert_eq!(of(feed::COMPONENT.script.unwrap().source).from_corten, ["subscribe"]);
    assert_eq!(of(shared::COMPONENT.script.unwrap().source).from_corten, [] as [&str; 0]);
    let mixed = of(concat!(
        "import { keep, ready as r } from \"corten\";\n",
        "export { patch } from 'corten';\n",
        "import Default, { a } from \"corten\";\n",
        "import * as all from \"corten\";\n",
        "import \"./side.js\";\n",
        "import { x } from \"./lib/x.js\";\n",
        "const y = await import(\"../y.js\");\n",
        "const z = import(`./z.js`);\n",
        "// import { subscribe } from \"corten\";\n",
        "const s = \"import { navigate } from 'corten'\";\n",
    ));
    assert_eq!(mixed.from_corten, ["keep", "ready", "patch", "default", "a", "*"]);
    assert_eq!(mixed.modules, ["./side.js", "./lib/x.js", "../y.js", "./z.js"]);
    assert!(!mixed.computed);
    assert_eq!(of("const c = await import(\"corten\");").from_corten, ["*"]);
    assert!(of("const m = await import(name);").computed);
    assert!(of("const m = await import(`./${name}.js`);").computed);
    // The literal names the module only when it is the whole first argument.
    let joined = of("const m = await import(\"./x.js\" + suffix);");
    assert!(joined.computed && joined.modules.is_empty());
    assert!(of("const c = await import(\"corten\" + v);").from_corten.is_empty());
    let with_options = of("const j = await import(\"./x.json\", { with: { type: \"json\" } });\nawait import( './y.js' );");
    assert_eq!((with_options.modules, with_options.computed), (vec!["./x.json", "./y.js"], false));
    assert_eq!(of("export * from \"corten\";").from_corten, ["*"]);
    assert!(!of("/** @type {import(\"corten\").Message} */ let m;").computed);
}

#[test]
fn view_ids_are_fnv1a_as_the_macros_compute_them() {
    assert_eq!((script::view_id(""), script::view_id("a")), (0xcbf2_9ce4_8422_2325, 0xaf63_dc4c_8601_ec8c));
}

#[test]
fn rendering_collects_the_modules_a_page_uses() {
    let (_, modules) = script::collect(|| (Form {}.to_html(), LineItem { name: "x", quantity: 1 }.to_html()));
    assert_eq!(modules, vec!["field", "form", "line_item"]);
}

/// `shared.watch`'s argument: the Rust type of its generated declaration (`types/app.d.ts`).
#[cfg_attr(feature = "json", derive(crate::json::ToJson))]
#[allow(dead_code)]
struct Options {
    id: &'static str,
    tags: [&'static str; 2],
}

/// `set_reader.show`'s screen data, as the doctests' `SetListing` is.
#[cfg_attr(feature = "json", derive(crate::json::ToJson))]
#[allow(dead_code)]
struct SetListing {
    name: String,
    products: Vec<String>,
}

/// `level_feed.follow`'s rows, as the doctests' `Level` is.
#[cfg_attr(feature = "json", derive(crate::json::ToJson))]
#[allow(dead_code)]
struct Level {
    id: String,
    qty: u32,
}

/// The doctests' `types/app.d.ts` writes these interfaces by hand: they are what
/// `corten::types` generates.
#[cfg(feature = "types")]
#[test]
fn the_hand_written_declarations_are_the_generated_ones() {
    let generated = crate::types::Types::new().add::<Options>().add::<SetListing>().add::<Level>().typescript();
    for name in ["Options", "SetListing", "Level"] {
        let block = |ts: &str| {
            let start = ts.find(&format!("export interface {name} {{")).expect("the interface");
            let end = start + ts[start..].find("\n}").expect("its end") + 2;
            ts[start..end].to_string()
        };
        assert_eq!(block(include_str!("../types/app.d.ts")), block(&generated), "{generated}");
    }
}

/// The strings handlers write, as the runtime's parser expects them (`wire.json`, which
/// `scripts/checks/wire.mjs` parses with the runtime's own parser).
#[cfg(feature = "json")]
#[test]
fn handlers_write_the_shared_wire_vectors() {
    let nasty = "),{\"x\":1}\\ \u{2028} <&'> é 🦀 ,a:b";
    let pages = [
        LineItem { name: "a\"b", quantity: 2 }.to_html(),
        RowList { rows: &["x"] }.to_html(),
        Form {}.to_html(),
        Tallies {}.to_html(),
        StockGrid { rows: &[("a", 1)] }.to_html(),
        PriceList { prices: &[("a", 1.0)] }.to_html(),
        scoped(X, || {
            html! {
                <p on:click={shared::log("hi", 2, true)}></p>
                <p on:click={shared::log(nasty, -1.5, false)}></p>
                <p on:click={shared::log("", f64::NAN, true)}></p>
                <p on:connect={shared::watch(signal, Options { id: "a}", tags: ["x,y", "]"] })}></p>
                <p on:connect={shared::listed(target, ["It's \"<b>\" & more"])}></p>
                <p on:connect={shared::listed(target, serde_json::json!({}))}></p>
                <p on:click={feed::follow()}></p>
                <p on:document:keydown={shared::key(event, target)}></p>
                <form on:corten:error={shared::failed(event, target)} on:document:corten:notice={shared::said(event)}></form>
            }
            .to_html()
        }),
        Count { t: Msg::for_locale("en") }.to_html(),
        Count { t: Msg::for_locale("fr") }.to_html(),
        Priced { t: Msg::for_locale("en") }.to_html(),
        Priced { t: Msg::for_locale("fr") }.to_html(),
        Shipping { key: &String::from("a b") }.to_html(),
    ];
    let mut written = Vec::new();
    for page in &pages {
        for part in page.split(" data-on='").skip(1) {
            let value = &part[..part.find('\'').expect("a closing quote")];
            let text = value.replace("&lt;", "<").replace("&gt;", ">").replace("&#39;", "'").replace("&amp;", "&");
            written.push(text);
        }
    }
    let vectors: serde_json::Value = serde_json::from_str(include_str!("wire.json")).expect("wire.json is JSON");
    let mut expected: Vec<String> = vectors["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|case| case.get("from").is_none())
        .map(|case| case["attr"].as_str().expect("attr").to_string())
        .collect();
    written.sort();
    expected.sort();
    assert_eq!(written, expected, "what handlers write and wire.json differ; update both sides together");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "beyond what a JavaScript number holds exactly")]
fn an_integer_javascript_cannot_hold_exactly_stops_debug_builds() {
    let at_limit = scoped(X, || html! { <p on:click={shared::log("id", 9_007_199_254_740_991u64, true)}></p> }.to_html());
    assert!(at_limit.contains("9007199254740991"), "{at_limit}");
    scoped(X, || html! { <p on:click={shared::log("id", 9_007_199_254_740_993u64, true)}></p> }.to_html());
}

/// What a large `ToJson` argument costs: 300 products of a set, as an inventory screen hands them
/// to a script, in `data-on` as it is written, in the double-quoted attribute it replaced, and in a
/// `<script type="application/json">` data block a handler would name by id
/// (`docs/design.md#choice-data-on-single-quoted`). Bytes raw and compressed, the share of the
/// JSON's bytes that are quotes (each one was six bytes double-quoted), and render times:
/// `cargo test --release -p corten-run --all-features --lib -- --ignored json_argument_cost --nocapture`
/// It writes the three forms to `target/data-on-cost/`, which `bench/browser/data-on-cost.mjs`
/// parses in the three browsers.
#[cfg(all(feature = "json", feature = "compress"))] // prints zstd's size too
#[test]
#[ignore]
fn json_argument_cost() {
    use crate::compress::{encode, Coding, Level};
    #[derive(crate::json::ToJson)]
    struct Product {
        id: String,
        name: String,
        set: &'static str,
        number: String,
        rarity: &'static str,
        condition: &'static str,
        price_cents: u32,
        market_cents: u32,
        qty: u32,
    }
    const PLACES: [&str; 12] =
        ["Ashen", "Lantern", "Salt", "Gravel", "Undertow", "Cinder", "Pearl", "Kiln", "Fallow", "Rime", "Sable", "Iron"];
    const BEINGS: [&str; 12] = [
        "Drake",
        "Warden",
        "Oracle",
        "Sprite",
        "Serpent",
        "Cartographer",
        "Diver",
        "Colossus",
        "Smith",
        "Hound",
        "Witch",
        "Pilgrim",
    ];
    const RARITIES: [&str; 4] = ["Common", "Uncommon", "Rare", "Mythic"];
    const CONDITIONS: [&str; 4] = ["Near Mint", "Lightly Played", "Moderately Played", "Damaged"];
    let products: Vec<Product> = (0..300u32)
        .map(|k| Product {
            id: format!("p_{}", 40_000 + k * 7),
            name: format!("{} {}", PLACES[k as usize % 12], BEINGS[(k as usize / 12 + k as usize) % 12]),
            set: "Ember Reach",
            number: format!("{:03}/300", k + 1),
            rarity: RARITIES[(k.wrapping_mul(2_654_435_761) % 4) as usize],
            condition: CONDITIONS[(k % 4) as usize],
            price_cents: 10 + k.wrapping_mul(7919) % 9000,
            market_cents: 12 + k.wrapping_mul(104_729) % 9000,
            qty: k % 5,
        })
        .collect();
    let products = &products;
    let json = crate::json::ToJson::to_json(products);
    let render = || scoped(X, || html! { <span hidden on:connect={shared::listed(target, products)}></span> }.to_html());
    // The attribute as it was: double-quoted, every quote of the JSON `&quot;`.
    let double = || {
        let mut out = String::from("<span hidden data-on=\"connect:shared.listed($t,");
        crate::view::escape_into(&crate::json::ToJson::to_json(std::hint::black_box(products)), &mut out);
        out.push_str(")\"></span>");
        out
    };
    // A data block, as #1253 proposed: the JSON as it is but for `<` (`\u003c`, which reads the same
    // inside a JSON string and keeps `</script` out), and a handler argument that names it.
    let block = || {
        let json = crate::json::ToJson::to_json(std::hint::black_box(products));
        let mut out = String::from(r#"<script type="application/json" id="listing">"#);
        out.push_str(&json.replace('<', "\\u003c"));
        out.push_str(r#"</script><span hidden data-on='connect:shared.listed($t,"listing")'></span>"#);
        out
    };
    let rounds = 2000;
    let time = |f: &dyn Fn() -> String| {
        let mut runs: Vec<f64> = (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                for _ in 0..rounds {
                    std::hint::black_box(f());
                }
                start.elapsed().as_secs_f64() * 1e6 / rounds as f64
            })
            .collect();
        runs.sort_by(f64::total_cmp);
        (runs[2], runs[0], runs[4])
    };
    let quotes = json.bytes().filter(|&b| b == b'"').count();
    println!(
        "{} products, JSON {} bytes, {quotes} of them quotes ({:.1}%: double-quoted, each was 6 bytes, {:+.1}%)",
        products.len(),
        json.len(),
        quotes as f64 * 100.0 / json.len() as f64,
        quotes as f64 * 500.0 / json.len() as f64
    );
    let to_json = time(&|| crate::json::ToJson::to_json(std::hint::black_box(products)));
    println!("to_json alone: {:.1} us (median of 5 runs of {rounds}, {:.1} to {:.1})", to_json.0, to_json.1, to_json.2);
    let pages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/data-on-cost");
    std::fs::create_dir_all(&pages).expect("target/data-on-cost");
    for (label, file, html, cost) in [
        ("data-on, single-quoted", "single.html", render(), time(&render)),
        ("double-quoted, as before", "double.html", double(), time(&double)),
        ("data block", "block.html", block(), time(&block)),
    ] {
        std::fs::write(pages.join(file), &html).expect("a page");
        let sizes: Vec<usize> =
            [Coding::Zstd, Coding::Brotli, Coding::Gzip].iter().map(|&c| encode(c, html.as_bytes(), Level::Fast).len()).collect();
        println!(
            "{label}: {} bytes ({:+.1}% over the JSON), zstd {} / br {} / gzip {}; {:.1} us ({:.1} to {:.1})",
            html.len(),
            (html.len() as f64 / json.len() as f64 - 1.0) * 100.0,
            sizes[0],
            sizes[1],
            sizes[2],
            cost.0,
            cost.1,
            cost.2
        );
    }
}

/// What `script::link` takes for an import of one of Corten's modules, and what it leaves: each
/// case's source, then what it links to.
#[test]
fn link_replaces_only_a_string_that_names_a_module() {
    let url = |name: &str| match name {
        "corten" => Some("/rt.js".to_string()),
        "corten/views" => Some("./views.js".to_string()),
        _ => None,
    };
    let cases = [
        // `export .. from`, on one line and across lines.
        ("export { a } from \"corten\";", "export { a } from \"/rt.js\";"),
        ("export * from 'corten/views';", "export * from './views.js';"),
        ("export {\n  a,\n} from \"corten\";", "export {\n  a,\n} from \"/rt.js\";"),
        // A default and named imports together.
        ("import x, { y as z } from \"corten\";", "import x, { y as z } from \"/rt.js\";"),
        // A dynamic import in double or single quotes, or a template with no `${..}`.
        ("const m = await import(\"corten\");", "const m = await import(\"/rt.js\");"),
        ("import('corten/views').then(f);", "import('./views.js').then(f);"),
        ("import(`corten`);", "import(`/rt.js`);"),
        // A property named `import` or `from` is no keyword.
        (
            "a.import(\"corten\"); b.from(\"corten\"); c.from = \"corten\";",
            "a.import(\"corten\"); b.from(\"corten\"); c.from = \"corten\";",
        ),
        ("a\n  .import(\"corten\");", "a\n  .import(\"corten\");"),
        ("a?.import(\"corten\"); [...from];\nimport \"corten\";", "a?.import(\"corten\"); [...from];\nimport \"/rt.js\";"),
        // A comment that ends in a `.` (a kept licence) is no property access: the import after it is read.
        ("//! Copyright Acme Inc.\nimport { x } from \"corten\";", "//! Copyright Acme Inc.\nimport { x } from \"/rt.js\";"),
        ("/* v1. */ import \"corten\";", "/* v1. */ import \"/rt.js\";"),
        // Nor is a number's decimal point; after a fraction, an exponent or a hex number, or a
        // second `.`, the `.` is a member's.
        ("const n = 1.\nimport \"corten\";", "const n = 1.\nimport \"/rt.js\";"),
        ("const n = 1_000.\nimport \"corten\";", "const n = 1_000.\nimport \"/rt.js\";"),
        // A name of underscores (`_`, `_1`) is no number: the `.` after it is a member's.
        (
            "_.import(\"corten\"); __.import(\"corten\"); _1.import(\"corten\");",
            "_.import(\"corten\"); __.import(\"corten\"); _1.import(\"corten\");",
        ),
        // So `_.export` and `_.in` are values, and a `/` after them divides.
        ("const q = _.export / 2, s = \"/\"; import \"corten\";", "const q = _.export / 2, s = \"/\"; import \"/rt.js\";"),
        ("const q = _.in / 2, s = \"/\"; import \"corten\";", "const q = _.in / 2, s = \"/\"; import \"/rt.js\";"),
        (
            "1..import(\"corten\"); 1.5.import(\"corten\"); 0x1F.import(\"corten\"); 1e5.import(\"corten\");",
            "1..import(\"corten\"); 1.5.import(\"corten\"); 0x1F.import(\"corten\"); 1e5.import(\"corten\");",
        ),
        // A template with `${..}` is computed and stays as written; an import inside a template's
        // `${..}` is skipped with the template, and the startup warning names its string.
        ("import(`corten/${name}`);", "import(`corten/${name}`);"),
        ("const t = `${import(\"corten\")}`;", "const t = `${import(\"corten\")}`;"),
        // After `)` a `/` divides; after `}` it starts a regular expression.
        ("const q = (a) / 2, s = \"/\";\nimport \"corten\";", "const q = (a) / 2, s = \"/\";\nimport \"/rt.js\";"),
        (
            "function f() {}\n/from \"corten\"/.test(s);\nimport \"corten\";",
            "function f() {}\n/from \"corten\"/.test(s);\nimport \"/rt.js\";",
        ),
        ("if (ok) /\"corten\"/.test(s);\nimport \"corten\";", "if (ok) /\"corten\"/.test(s);\nimport \"/rt.js\";"),
        // A string left open ends at its line, so the next line's import is still read.
        ("const s = \"open\nimport \"corten\";", "const s = \"open\nimport \"/rt.js\";"),
        ("const s = 'open\nexport * from 'corten';", "const s = 'open\nexport * from '/rt.js';"),
        ("import \"corten", "import \"corten"),
        // Text that is not ASCII, in strings, comments and names.
        ("const é = \"ü\"; // ö\nimport { a } from \"corten\";", "const é = \"ü\"; // ö\nimport { a } from \"/rt.js\";"),
        ("importé \"corten\"; ñfrom \"corten\";", "importé \"corten\"; ñfrom \"corten\";"),
        // A name in a comment is none, and the import after it is read.
        (
            "// import \"corten\"\n/* from \"corten\" */ import \"corten\";",
            "// import \"corten\"\n/* from \"corten\" */ import \"/rt.js\";",
        ),
        // An escaped quote does not end a string.
        (
            "const s = \"a\\\" import \\\"corten\";\nimport \"corten\";",
            "const s = \"a\\\" import \\\"corten\";\nimport \"/rt.js\";",
        ),
        // A `/` in a regular expression's class does not end it.
        ("const r = /[/]\"corten\"/;\nimport \"corten\";", "const r = /[/]\"corten\"/;\nimport \"/rt.js\";"),
        // No space around the keyword.
        ("import{a}from\"corten\";export*from'corten/views'", "import{a}from\"/rt.js\";export*from'./views.js'"),
        // A template inside a template's `${..}`.
        ("const t = `a${`b${c}` + \"`\"}d`;\nimport \"corten\";", "const t = `a${`b${c}` + \"`\"}d`;\nimport \"/rt.js\";"),
        // A name `url` gives no URL for stays as written.
        ("import \"corten/keys\";", "import \"corten/keys\";"),
    ];
    for (source, linked) in cases {
        assert_eq!(script::link(source, url), linked, "{source:?}");
    }
}
