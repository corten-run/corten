use std::fmt;

use crate::view::{component, html, raw, Attrs, Document, Part, Render};
use crate::Corten;

struct Price(u32);

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}

/// Integers are written as `Display` writes them, at every width and both ends of each type.
#[test]
fn integers_render_as_display_writes_them() {
    let mut cases: Vec<i128> = (-1_000..=1_000).collect();
    cases.extend([123_456_789, u32::MAX as i128, i64::MIN as i128, i64::MAX as i128, u64::MAX as i128]);
    // Each width's first and last numbers and the ones beside them, negative while an i64 holds them.
    for width in 1..=19 {
        let ten = 10i128.pow(width);
        cases.extend([ten - 1, ten, ten + 1]);
        if width <= 18 {
            cases.extend([1 - ten, -ten, -ten - 1]);
        }
    }
    for n in cases {
        let mut out = String::from("x");
        if let Ok(n) = u64::try_from(n) {
            n.render(&mut out);
        } else {
            (n as i64).render(&mut out);
        }
        assert_eq!(out, format!("x{n}"));
    }
    assert_eq!(
        html! { <i>{0u8}{255u8}{u16::MAX}{usize::MAX}{i8::MIN}{i32::MIN}</i> }.to_html(),
        format!("<i>0255{}{}{}{}</i>", u16::MAX, usize::MAX, i8::MIN, i32::MIN)
    );
}

#[test]
fn text_and_expressions_are_escaped_and_static_markup_is_kept() {
    let name = "Pika <Promo> & \"Friends\"";
    let view = html! {
        <h1 class="title">"Tom & Jerry's"</h1>
        <p>{name}" · "{42}{-7i64}{'<'}</p>
    };
    assert_eq!(
        view.to_html(),
        "<h1 class=\"title\">Tom &amp; Jerry&#39;s</h1><p>Pika &lt;Promo&gt; &amp; &quot;Friends&quot; · 42-7&lt;</p>"
    );
}

#[test]
fn display_is_the_fallback_and_raw_is_not_escaped() {
    let view = html! { <span>{Price(3)}</span>{raw("<b>ok</b>")} };
    assert_eq!(view.to_html(), "<span>&lt;3&gt;</span><b>ok</b>");
}

/// HTML reads `value` as text, so a `bool` there is the word a form's `bool` field reads; in any
/// other attribute it is the attribute or nothing.
#[test]
fn a_bool_in_value_is_written_as_the_word_a_form_reads() {
    let (on, off) = (true, false);
    let html = html! {
        <input name="on" value={on} checked={on}>
        <input name="on" value={&off} checked={off}>
        <button value={Some(off)}>"Off"</button>
        <button value={None::<bool>}>"None"</button>
    };
    assert_eq!(
        html.to_html(),
        r#"<input name="on" value="true" checked><input name="on" value="false"><button value="false">Off</button><button>None</button>"#
    );
    assert_eq!(html! { <option value={true}>"Yes"</option> }.to_html(), r#"<option value="true">Yes</option>"#);
    // Spread as a pair, and in another case, it is the same attribute.
    assert_eq!(html! { <input {..[("value", off), ("hidden", on)]}> }.to_html(), r#"<input value="false" hidden>"#);
    assert_eq!(html! { <input {..[("VALUE", on)]}> }.to_html(), r#"<input VALUE="true">"#);
    #[derive(crate::Fields)]
    struct Switch {
        #[serde(default)]
        on: bool,
    }
    for sent in [on, off] {
        let drawn = html! { <input value={sent}> }.to_html();
        let value = drawn.split('"').nth(1).unwrap();
        let read: Switch = crate::form::de::from_bytes(format!("on={value}").as_bytes()).expect("the word reads");
        assert_eq!(read.on, sent);
    }
}

#[test]
fn attributes_take_text_numbers_bools_options_and_display() {
    let id = "a\"b";
    let none: Option<&str> = None;
    let view = html! {
        <input
            type="text"
            name={id}
            value={12}
            required
            disabled={false}
            checked={true}
            title={none}
            placeholder={Some("x")}
            data-p={Price(1)}
        >
    };
    assert_eq!(
        view.to_html(),
        r#"<input type="text" name="a&quot;b" value="12" required checked placeholder="x" data-p="&lt;1&gt;">"#
    );
}

#[test]
fn control_flow_is_rust() {
    let items = ["a", "b", "c"];
    let selected = Some(1);
    let view = html! {
        <ul>
            for (i, item) in items.iter().enumerate() {
                let current = selected == Some(i);
                <li aria-current={current.then_some("true")}>{item}</li>
            }
        </ul>
        if items.is_empty() { <p>"none"</p> } else if items.len() > 5 { <p>"many"</p> } else { <p>"some"</p> }
        match selected {
            Some(0) => "first",
            Some(n) if n > 0 => { <b>{n}</b> }
            _ => {}
        }
    };
    assert_eq!(view.to_html(), r#"<ul><li>a</li><li aria-current="true">b</li><li>c</li></ul><p>some</p><b>1</b>"#);
}

/// A pattern's braces are the pattern's, as in Rust: an `if let` up to its `=`, a `for` up to
/// `in`. A range pattern's `..=` and a comparison's `==` are not the end of one.
#[test]
fn patterns_with_braces_are_patterns() {
    enum Shape {
        Circle { r: u32 },
        Square { side: u32 },
        Dot,
    }
    struct Point {
        x: i32,
        y: i32,
    }
    let shapes = [Shape::Circle { r: 2 }, Shape::Square { side: 3 }, Shape::Dot];
    let points = [Point { x: 1, y: 2 }];
    let view = html! {
        for shape in &shapes {
            if let Shape::Circle { r } = shape {
                <i>{r}</i>
            } else if let Shape::Square { side: 1..=5 } = shape {
                <b>"small"</b>
            } else if points.len() == usize::from(matches!(shape, Shape::Dot)) {
                <u>"dot"</u>
            }
        }
        for Point { x, y } in &points { <p>{x}","{y}</p> }
    };
    assert_eq!(view.to_html(), "<i>2</i><b>small</b><u>dot</u><p>1,2</p>");
}

#[test]
fn void_elements_doctype_fragments_and_raw_text() {
    let view = html! {
        <!DOCTYPE html>
        <>
            <br>
            <img src="https://cdn.example/a.png" alt="" />
            <div />
            <style>"a > b { color: red }"</style>
        </>
    };
    assert_eq!(
        view.to_html(),
        r#"<!DOCTYPE html><br><img src="https://cdn.example/a.png" alt=""><div></div><style>a > b { color: red }</style>"#
    );
}

#[component]
fn Badge(label: &str, count: usize, hot: bool) -> impl Render {
    let class = if hot { "badge hot" } else { "badge" };
    html! { <span class={class}>{label}" "{count}</span> }
}

#[component]
fn Panel<'a, C: Render>(title: &'a str, owned: String, children: C) -> impl Render {
    html! {
        <section data-owned={owned}>
            <h2>{title}</h2>
            {children}
        </section>
    }
}

mod ui {
    use super::*;

    #[component]
    pub fn Pill(r#type: &'static str) -> impl Render {
        html! { <i>{r#type}</i> }
    }
}

#[test]
fn one_component_borrows_props_where_it_is_built() {
    #[component]
    fn Label<'a>(text: &'a str) -> impl Render {
        html! { <i>{text}</i> }
    }

    let view = html! { <Label text={&String::from("New")} /> };
    let props: &Label<'_> = &view.props;
    assert_eq!(props.text, "New");
    assert_eq!(view.to_html(), Label { text: "New" }.to_html());
}

#[test]
fn components_take_props_children_and_paths() {
    let label = String::from("New");
    let view = html! {
        <Panel title="Deals" owned={label.clone()}>
            <Badge label={&label} count={3} hot />
            <ui::Pill type="x" />
        </Panel>
    };
    assert_eq!(
        view.to_html(),
        r#"<section data-owned="New"><h2>Deals</h2><span class="badge hot">New 3</span><i>x</i></section>"#
    );
}

#[component]
fn Bar<'a>(action: &'a dyn Render) -> impl Render {
    html! { <div>{action}</div> }
}

#[component]
fn Slot<C: Render>(view: C) -> impl Render {
    html! { <b>{view}</b> }
}

/// A view lent to a prop borrows what it uses, so the rest of the page reads the same local
/// (#414), as a view lent inside it does.
#[test]
fn a_view_lent_to_a_prop_borrows_what_it_uses() {
    let name = Some(String::from("Ship"));
    let view = html! {
        <Panel title="Steps" owned={String::new()}>
            <Bar action={&html! { if let Some(n) = &name { <span>{n}</span> } }} />
            <Bar
                action={&corten::html! { <Bar action={&html! { {name.as_deref().unwrap_or("")} }} /> {name.as_deref().unwrap_or("")} }}
            />
            if let Some(n) = &name { <p>{n}</p> }
        </Panel>
    };
    assert_eq!(
        view.to_html(),
        r#"<section data-owned=""><h2>Steps</h2><div><span>Ship</span></div><div><div>Ship</div>Ship</div><p>Ship</p></section>"#
    );
    // Within an element too, at the top of a view that is not one component.
    let name = String::from("Ship");
    let view = html! {
        <main>
            <Bar action={&html! { {&name} }} />
            {&name}
        </main>
    };
    assert_eq!(view.to_html(), "<main><div>Ship</div>Ship</main>");
}

/// Frames a view it is given, keeping it: a call like `form::keep_query`.
fn framed<V: Render>(view: V) -> impl Render {
    html! { <i>{view}</i> }
}

/// A view lent to a call in markup (`&html! { .. }` as a whole argument) borrows what it uses, as
/// one lent to a prop does, so the rest of the page reads the same local (#485). One given by value
/// or in a closure of its own owns what it uses.
#[test]
fn a_view_lent_to_a_call_borrows_what_it_uses() {
    let owned = String::from("PSA 9");
    let grades = [String::from("9"), String::from("10")];
    let view = html! {
        <div>
            {framed(&html! { <b>{&owned}</b> })}
            {framed(&corten::html! { {&owned} }).to_html().len()}
            {grades.iter().map(|g| framed(html! { {g} })).collect::<Vec<_>>()}
            {&html! { <u>{&owned}</u> }}
            <p>{&owned}</p>
        </div>
    };
    assert_eq!(view.to_html(), "<div><i><b>PSA 9</b></i>12<i>9</i><i>10</i><u>PSA 9</u><p>PSA 9</p></div>");
    // A macro's arguments are left as written.
    let view = html! { <p>{stringify!(&html! { <b></b> })}</p> };
    assert!(!view.to_html().contains("__in"), "{}", html! { <p>{stringify!(&html! { <b></b> })}</p> }.to_html());
}

/// A view returned from a function holds a lent call: it borrows from the view's own captures.
fn graded(owned: String) -> impl Render {
    html! { <p>{framed(&html! { {&owned} })}{&owned}</p> }
}

#[test]
fn a_returned_view_lends_to_its_calls() {
    assert_eq!(graded(String::from("PSA 9")).to_html(), "<p><i>PSA 9</i>PSA 9</p>");
}

/// A view returned from a function still owns what it uses, and so does a view given to a prop by
/// value, which the component may keep.
fn shipped(name: String) -> impl Render {
    html! { <Slot view={html! { <i>{&name}</i> }} /> }
}

#[test]
fn a_returned_view_owns_its_props_views() {
    assert_eq!(shipped(String::from("Ship")).to_html(), "<b><i>Ship</i></b>");
}

/// A view that is one component whose props borrow what it makes: the `let`s inside the markup
/// belong to the view, so it can be returned (#77).
fn counted(n: usize) -> impl Render {
    html! {
        let title = format!("{n} items");
        let label = String::from("New");
        <Panel title={&title} owned={label.clone()}>
            <Badge label={&label} count={n} hot={false} />
            {&title}
        </Panel>
    }
}

#[test]
fn a_view_that_is_one_component_owns_what_its_props_borrow() {
    assert_eq!(
        counted(3).to_html(),
        r#"<section data-owned="New"><h2>3 items</h2><span class="badge">New 3</span>3 items</section>"#
    );
}

#[component]
fn Doc<'a, C: Render>(title: &'a str, children: C) -> impl Document + 'a {
    html! {
        <html>
            <head>
                <title>{title}</title>
                <Corten />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

/// The same for a layout: `let`s and a component that is a document make a document.
fn page(n: usize) -> impl Document {
    html! {
        let title = format!("{n} items");
        <Doc title={&title}><p>{&title}</p></Doc>
    }
}

#[test]
fn a_document_that_is_one_component_owns_what_its_props_borrow() {
    let mut title = String::new();
    page(2).render_part(&mut title, Part::Title);
    assert_eq!(title, "2 items");
    assert!(page(2).to_html().starts_with("<html><head><title>2 items</title>"));
}

/// Each borrowed parameter has a lifetime of its own, as a function's have: arguments that live
/// for different times go to one component, a returned view included.
#[test]
fn a_components_borrowed_parameters_have_a_lifetime_each() {
    #[component]
    fn Pair(name: &str, note: &str) -> impl Render {
        html! { {name}{note} }
    }
    // Neither outlives the other, and the result says so.
    fn pair<'a, 'b>(name: &'a str, note: &'b str) -> Pair<'a, 'b> {
        Pair { name, note }
    }
    fn longer(name: &str) -> &str {
        let note = String::from("!");
        let pair = pair(name, &note);
        pair.name
    }
    assert_eq!(longer("Pika"), "Pika");

    trait Shout {
        fn shout(&self) -> String;
    }
    impl Shout for u32 {
        fn shout(&self) -> String {
            format!("{self}!")
        }
    }
    struct Line<'a>(&'a str);
    // Named lifetimes beside elided ones, `'_`, a trait object, a type with a lifetime of its own,
    // `impl Trait` and a `where` clause.
    #[component]
    fn Mixed<'a, T: Render>(
        name: &'a str,
        line: &Line<'_>,
        shout: &dyn Shout,
        boxed: Box<dyn Shout + '_>,
        pairs: Option<&[(&str, &str)]>,
        words: impl IntoIterator<Item = &'a str> + Clone,
        extra: T,
    ) -> impl Render
    where
        T: Clone,
    {
        let words: Vec<&'a str> = words.clone().into_iter().chain([name]).collect();
        html! { {words.join(" ")}{line.0}{shout.shout()}{boxed.shout()}{pairs.map_or(0, <[_]>::len)}{extra} }
    }
    let line = String::from("-");
    let view = html! {
        <Mixed
            name="a"
            line={&Line(&line)}
            shout={&1}
            boxed={Box::new(2)}
            pairs={Some(&[("x", "y")])}
            words={["b", "c"]}
            extra={3}
        />
    };
    assert_eq!(view.to_html(), "b c a-1!2!13");
}

/// A lifetime left out in an `impl` type is the first other borrowed parameter's, wherever that one
/// stands: the struct has no field that would use one of its own.
#[test]
fn a_lifetime_left_out_in_an_impl_type_is_another_parameters() {
    use std::borrow::Cow;
    #[component]
    fn Titled(title: &str, children: impl Render + '_) -> impl Render {
        html! { {title}{children} }
    }
    #[component]
    fn Kept(rows: &[u32], keep: impl Fn(&u32) -> bool + '_) -> impl Render {
        let kept = rows.iter().filter(|row| keep(row)).count();
        html! { {kept} }
    }
    #[component]
    fn Tagged(tags: impl Iterator<Item = u32> + Clone + '_, title: &str) -> impl Render {
        let sum: u32 = tags.clone().sum();
        html! { {title}{sum} }
    }
    #[component]
    fn Named(title: &str, name: impl Into<Cow<'_, str>> + Clone) -> impl Render {
        let name: Cow<'_, str> = name.clone().into();
        let name = name.into_owned();
        html! { {title}{name} }
    }
    // The body may join the two, and with no other borrowed parameter the `impl` types share one.
    #[component]
    fn Joined(name: &str, words: impl IntoIterator<Item = &str> + Clone) -> impl Render {
        let all: Vec<&str> = words.clone().into_iter().chain([name]).collect();
        html! { {all.join(" ")} }
    }
    #[component]
    fn Listed(words: impl IntoIterator<Item = &str> + Clone, children: impl Render + '_) -> impl Render {
        let count = words.clone().into_iter().count();
        html! { {count}{children} }
    }
    // One lifetime, `title`'s.
    fn title<'a>(titled: &Titled<'a, u32>) -> &'a str {
        titled.title
    }
    assert_eq!(title(&Titled { title: "a", children: 1 }), "a");

    let (word, least) = (String::from("b"), 2);
    let view = html! {
        <Titled title="a">{&word}</Titled>
        <Kept rows={&[1, 2, 3]} keep={|row: &u32| *row >= least} />
        <Tagged tags={[1, 2].into_iter()} title="c" />
        <Named title="d" name={word.as_str()} />
        <Joined name="e" words={["f", "g"]} />
        <Listed words={["h"]}>{&word}</Listed>
    };
    assert_eq!(view.to_html().split_whitespace().collect::<String>(), "ab2c3dbfge1b");
}

/// A component a `macro_rules!` writes binds its parameters by the names it was given.
#[test]
fn a_component_from_a_macro_binds_the_names_it_was_given() {
    macro_rules! part {
        ($name:ident, $field:ident, $body:expr) => {
            #[component]
            fn $name($field: &str, note: &str) -> impl Render {
                let note = note.len();
                html! { {$body}{note} }
            }
        };
    }
    part!(Loud, text, text.to_uppercase());
    assert_eq!(html! { <Loud text="a" note="bc" /> }.to_html(), "A2");
}

/// A `fn(..)` parameter keeps the lifetimes Rust gives it: it takes a row of any of the others.
#[test]
fn a_function_pointer_parameter_keeps_its_own_lifetimes() {
    struct Row(String);
    #[component]
    fn Columns(
        rows: &[Row],
        name: fn(&Row) -> &str,
        size: fn(&Row) -> usize,
        shown: Option<fn(&Row, &str) -> String>,
        none: fn() -> &str,
    ) -> impl Render {
        let mark = String::from("*");
        html! {
            for row in rows { {name(row)}{size(row)}{shown.map(|f| f(row, &mark))} }
            {none()}
        }
    }
    let rows = [Row("Pika".into())];
    let view = html! {
        <Columns
            rows={&rows}
            name={|row| &row.0}
            size={|row| row.0.len()}
            shown={Some(|row, mark| format!("{}{mark}", row.0))}
            none={|| "none"}
        />
    };
    assert_eq!(view.to_html(), "Pika4Pika*none");
}
/// A plain function is a component too, and views compose without intermediate strings.
fn rows<'a>(names: &'a [&'a str]) -> impl Render + 'a {
    html! { for name in names { <tr><td>{name}</td></tr> } }
}

#[test]
fn views_nest_and_render_lazily() {
    let names = ["x", "y"];
    let table = html! { <table>{rows(&names)}</table> };
    let page = html! { <main>{table}{Some(html! { <hr> })}{None::<&str>}</main> };
    assert_eq!(page.to_html(), "<main><table><tr><td>x</td></tr><tr><td>y</td></tr></table><hr></main>");
}

struct Aria(bool);

impl Attrs for Aria {
    fn render_attrs(&self, out: &mut String) {
        if self.0 {
            out.push_str(r#" aria-invalid="true""#);
        }
    }
}

#[test]
fn views_own_and_move_what_they_capture() {
    let viewer: Option<String> = Some("Ada".into());
    let names = vec![String::from("a"), String::from("b")];
    let view = html! {
        match viewer {
            Some(name) => <b>{name}</b>,
            None => "guest"
        }
        for name in names { <i>{name}</i> }
    };
    assert_eq!(view.to_html(), "<b>Ada</b><i>a</i><i>b</i>");
}

#[test]
#[should_panic(expected = "renders once")]
fn a_view_renders_once() {
    let view = html! { <p>"x"</p> };
    let _ = view.to_html();
    let _ = view.to_html();
}

#[test]
fn tuples_print_their_parts() {
    let id = "a&b";
    let view = html! { <a title={("Item ", id, " of ", 1)}>{("#", 2)}</a> };
    assert_eq!(view.to_html(), r#"<a title="Item a&amp;b of 1">#2</a>"#);
}

#[test]
fn attributes_spread() {
    let pairs = [("data-id", "7"), ("bad name", "x")];
    let view = html! { <input name="a" {..Aria(true)} {..pairs}> };
    assert_eq!(view.to_html(), r#"<input name="a" aria-invalid="true" data-id="7">"#);
}

#[test]
fn escaping_matches_the_one_byte_at_a_time_rule() {
    fn reference(text: &str) -> String {
        let mut out = String::new();
        for c in text.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&#39;"),
                c => out.push(c),
            }
        }
        out
    }
    // Each escaped character, and its neighbours in ASCII (which the eight-byte test must not
    // mistake for it), at every offset of strings longer than one chunk, among multibyte text.
    let pieces = ["a", "&", "<", ">", "\"", "'", "%", "=", "?", ";", ":", "!", "#", "é", "★", "\u{7f}", "\u{80}", "\0"];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..4000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let len = (seed % 40) as usize;
        let text: String = (0..len).map(|i| pieces[((seed >> (i % 60)) as usize + i * 7) % pieces.len()]).collect();
        let mut out = String::new();
        crate::view::escape_into(&text, &mut out);
        assert_eq!(out, reference(&text), "{text:?}");
    }
    for at in 0..24 {
        for special in ["&", "<", ">", "\"", "'"] {
            let text = format!("{}{special}{}", "x".repeat(at), "y".repeat(24 - at));
            let mut out = String::new();
            crate::view::escape_into(&text, &mut out);
            assert_eq!(out, reference(&text));
        }
    }
}

#[test]
fn floats_render_as_display_writes_them() {
    for value in [0.5, -1.25, 3.0, 1e21, 1.5e-7, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0] {
        assert_eq!(value.to_html(), value.to_string());
        assert_eq!(html! { <i data-v={value}></i> }.to_html(), format!("<i data-v=\"{value}\"></i>"));
    }
    assert_eq!(2.5f32.to_html(), "2.5");
    assert_eq!(u128::MAX.to_html(), u128::MAX.to_string());
}

#[test]
fn floats_match_display_across_their_range() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let special = [
        0.0,
        -0.0,
        1.0,
        0.1,
        0.3,
        1e15,
        1e16,
        1e17,
        1e21,
        1e22,
        123456789012345680.0,
        1e-5,
        1e-7,
        5e-324,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::MIN,
        f64::EPSILON,
        9007199254740993.0,
    ];
    for value in special {
        assert_eq!(value.to_html(), value.to_string(), "{value:e}");
    }
    // Ties: halfway between two shortest forms (zmij keeps the even digit, Display rounds up).
    assert_eq!(f32::from_bits(0x4898_d324).to_html(), "312985.13");
    for value in [312_985.125, 312_985.0 + 1.0 / 2048.0, 2f64.powi(50) + 0.25, 0.25, 7.375] {
        assert_eq!(value.to_html(), value.to_string(), "{value:e}");
    }
    // Short binary fractions in every binade, where ties live.
    for shift in 0..60 {
        for odd in (1..4000u64).step_by(2) {
            let value = odd as f64 * 2f64.powi(-shift) * (1 + (odd % 7) * 1000) as f64;
            assert_eq!(value.to_html(), value.to_string(), "{value:e}");
            assert_eq!((-value).to_html(), (-value).to_string(), "{value:e}");
        }
    }
    for _ in 0..200_000 {
        // Every bit pattern (subnormals, huge, tiny), and prices and other short decimals.
        let bits = f64::from_bits(next());
        let price = (next() % 10_000_000) as f64 / [1.0, 10.0, 100.0, 1000.0][(next() % 4) as usize];
        let float = f32::from_bits(next() as u32);
        assert_eq!(bits.to_html(), bits.to_string(), "{:#x}", bits.to_bits());
        assert_eq!(price.to_html(), price.to_string(), "{price:e}");
        assert_eq!(float.to_html(), float.to_string(), "{:#x}", float.to_bits());
    }
}

#[test]
fn a_page_s_head_tags_are_marked_at_the_top_level_and_raw_text_is_left_alone() {
    let cases = [
        (
            r#"<meta name="description" content="a &lt;b&gt;">"#,
            r#"<meta name="description" content="a &lt;b&gt;" data-corten-head>"#,
        ),
        (
            "<link rel=canonical href=/a><meta charset=utf-8>",
            "<link rel=canonical href=/a data-corten-head><meta charset=utf-8 data-corten-head>",
        ),
        ("<noscript><style>p{}</style></noscript>", "<noscript data-corten-head><style>p{}</style></noscript>"),
        (
            r#"<script type="application/ld+json">{"a":"<b>"}</script><meta x>"#,
            r#"<script type="application/ld+json" data-corten-head>{"a":"<b>"}</script><meta x data-corten-head>"#,
        ),
        ("<style>a>b{}</style>", "<style data-corten-head>a>b{}</style>"),
        ("<!-- a --><meta x/>", "<!-- a --><meta x data-corten-head/>"),
        ("", ""),
    ];
    for (page, marked) in cases {
        let mut out = String::new();
        crate::view::__private::head_slot(|out| out.push_str(page), &mut out);
        assert_eq!(out, marked, "{page}");
    }
}

/// Text that counts how often it renders.
struct Count<'a>(&'a std::cell::Cell<u32>);

impl Render for Count<'_> {
    fn render(&self, out: &mut String) {
        self.0.set(self.0.get() + 1);
        out.push_str("Shop");
    }
}

/// A layout whose header counts its renders: a navigation must not run it.
#[component]
fn Counted<'a, C: Render>(title: &'a str, renders: &'a std::cell::Cell<u32>, children: C) -> impl crate::Document + 'a {
    html! {
        <html>
            <head>
                <title>{title}" | Shop"</title>
                <crate::Corten />
            </head>
            <body>
                <header>{Count(renders)}</header>
                <main>{children}</main>
                <footer>"(c)"</footer>
            </body>
        </html>
    }
}

#[test]
fn a_document_renders_each_part_and_a_swap_skips_the_layout() {
    use crate::view::{Document, Part};
    let renders = std::cell::Cell::new(0);
    let doc = || Counted { title: "Lamp", renders: &renders, children: html! { <h1>"Lamp"</h1> } };
    let part = |part| {
        let mut out = String::new();
        doc().render_part(&mut out, part);
        out
    };
    assert_eq!(
        part(Part::Full),
        "<html><head><title>Lamp | Shop</title></head><body><header>Shop</header><main><h1>Lamp</h1></main><footer>(c)</footer></body></html>"
    );
    assert_eq!(renders.get(), 1);
    assert_eq!(part(Part::Swap), "<title>Lamp | Shop</title><h1>Lamp</h1>");
    assert_eq!(part(Part::Title), "Lamp | Shop");
    assert_eq!(renders.get(), 1, "only the full document runs the layout");
    assert_eq!(doc().to_html(), part(Part::Full), "Render is the full document");
}

/// A section's nav in the layout, which is the page's: each page names its section's links.
#[derive(crate::view::Id)]
struct SectionNavId;

#[component]
fn Sectioned<'a, C: Render>(section: &'a str, renders: &'a std::cell::Cell<u32>, children: C) -> impl crate::Document + 'a {
    html! {
        <html>
            <head>
                <title>{section}</title>
                <crate::Corten />
            </head>
            <body>
                <header>{Count(renders)}</header>
                <div>
                    <nav page id={SectionNavId} aria-label="Section">{section}" pages"</nav>
                    <main>{children}</main>
                </div>
            </body>
        </html>
    }
}

#[test]
fn a_layout_element_marked_page_is_sent_with_a_navigation() {
    let renders = std::cell::Cell::new(0);
    let doc = || Sectioned { section: "Commerce", renders: &renders, children: html! { <h1>"Returns"</h1> } };
    let part = |part| {
        let mut out = String::new();
        doc().render_part(&mut out, part);
        out
    };
    assert_eq!(
        part(Part::Full),
        "<html><head><title>Commerce</title></head><body><header>Shop</header><div><nav data-corten-page id=\"section-nav\" aria-label=\"Section\">Commerce pages</nav><main><h1>Returns</h1></main></div></body></html>"
    );
    assert_eq!(
        part(Part::Swap),
        "<title>Commerce</title><nav data-corten-page id=\"section-nav\" aria-label=\"Section\">Commerce pages</nav><h1>Returns</h1>"
    );
    assert_eq!(part(Part::Title), "Commerce");
    assert_eq!(renders.get(), 1, "the rest of the layout still runs only for the full document");
}

/// A spread of pairs cannot write `data-vars`, in any case: only `style={..}` does, so a full
/// page's style block has a rule for every value the runtime would set.
#[test]
fn a_spread_of_pairs_skips_data_vars() {
    let attrs = [("data-id", "7"), ("data-vars", "--x:1px"), ("DATA-VARS", "--x:1px")];
    assert_eq!(html! { <p {..attrs}></p> }.to_html(), r#"<p data-id="7"></p>"#);
}

/// Nor the script wiring, in any case: a ref's name, value and key, a handler call and a
/// component's root are only what `ref=`, `key=`, `on:` and the component write, so a spread
/// cannot hand a script a value or a key its ref's type does not hold. Names are compared whole,
/// so a longer name that starts with one of them is kept.
#[test]
fn a_spread_of_pairs_skips_the_wiring_corten_prints() {
    let attrs = [
        ("data-id", "7"),
        ("data-ref-value", "\"text\""),
        ("Data-Ref-Value", "1"),
        ("data-key", "a"),
        ("DATA-KEY", "b"),
        ("data-keys", "kept"),
        ("data-ref", "row"),
        ("data-on", "click:m.f()"),
        ("data-scope", "m"),
        ("Data-On", "click:m.g()"),
        ("DATA-SCOPE", "n"),
        ("data-reference", "kept"),
        ("data-on-x", "kept"),
        ("data-ref-value-x", "kept"),
    ];
    assert_eq!(
        html! { <p {..attrs}></p> }.to_html(),
        r#"<p data-id="7" data-keys="kept" data-reference="kept" data-on-x="kept" data-ref-value-x="kept"></p>"#
    );
}
