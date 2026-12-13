use corten::prelude::*;

use crate::*;

#[derive(Route)]
#[route("/items/{id}")]
struct Item<'a> {
    id: &'a str,
    tab: Option<&'a str>,
}

// The tests' ids, each written with the crate's prefix (`PickId` is `ui-pick`).
#[derive(Id)]
struct PickId;
#[derive(Id)]
struct LineId;
#[derive(Id)]
struct NId;
#[derive(Id)]
struct TId;
#[derive(Id)]
struct RowMenuId<'a>(&'a str);

/// The fields the tests' controls post.
#[derive(Fields)]
#[allow(dead_code)]
struct Form {
    pick: String,
    n: Entry<f64>,
    line: i32,
}

#[test]
fn every_component_has_its_script_and_no_css() {
    let names: Vec<_> = COMPONENTS.iter().map(|c| c.script.expect("a script").name).collect();
    assert_eq!(
        names,
        [
            "ui.number_field",
            "ui.combo_box",
            "ui.tab_group",
            "ui.menu_button",
            "ui.toaster",
            "ui.copy_button",
            "ui.print_button",
            "ui.tooltip",
            "ui.relative_time",
            "ui.local_time",
            "ui.checkbox_group",
            "ui.required_when",
            "ui.choice",
            "ui.dialog",
            "ui.rows",
            "ui.ordered"
        ]
    );
    for c in COMPONENTS {
        let script = c.script.unwrap();
        assert!(c.style.is_none(), "{} ships no CSS", c.name);
        // The dialog, rows and ordered modules are handlers markup calls, not components that set
        // themselves up.
        let first = match script.name {
            "ui.dialog" => "modal",
            "ui.rows" => "sort",
            "ui.ordered" => "send",
            _ => "connect",
        };
        assert!(script.handlers.contains(&first), "{} has {first}", script.file);
    }
}

#[test]
fn a_choice_posts_its_value_as_written_in_a_url_and_carries_its_terms() {
    // A row picked by its numeric id: the field reads an i32 back.
    let lines = [Choice::new(3, "Pokemon"), Choice::new(42, "Magic").terms(&["4", "004/102", "\"<&>"])];
    let field = Picker { value: Some(42), ..Picker::new(LineId, Form::FIELDS.line, "Choose", "None", &lines) };
    let html = ComboBox { field: &field }.to_html();
    assert!(html.contains(r#"<option value="3">Pokemon</option>"#), "no terms, no attribute: {html}");
    assert!(
        html.contains(r#"<option data-ref="terms" data-ref-value='"4\u000a004/102\u000a\"&lt;&amp;&gt;"' value="42" selected>Magic</option>"#),
        "a line per term, escaped: {html}"
    );
    assert!(html.contains(r#"value="Magic""#), "the input shows the selected label: {html}");
}

#[test]
fn terms_computed_per_row_are_borrowed_where_they_are() {
    struct Card {
        id: i32,
        label: String,
        terms: Vec<String>,
    }
    let cards = [Card { id: 4, label: "Charizard".into(), terms: vec!["4/102".into(), "004/102".into()] }];
    let options: Vec<_> = cards.iter().map(|c| Choice::new(c.id, &c.label).terms(&c.terms)).collect();
    let field = Picker::new(LineId, Form::FIELDS.line, "Choose", "None", &options);
    let html = ComboBox { field: &field }.to_html();
    assert!(
        html.contains(r#"<option data-ref="terms" data-ref-value='"4/102\u000a004/102"' value="4">Charizard</option>"#),
        "{html}"
    );
}

#[test]
fn the_combo_box_value_is_a_native_select_and_the_input_waits_for_the_script() {
    let options = [Choice::new("a", "Alpha"), Choice::new("b", "Beta <b>")];
    let field = Picker { required: true, ..Picker::new(PickId, Form::FIELDS.pick, "Choose", "None", &options) };
    let html = ComboBox { field: &field }.to_html();
    assert!(
        html.starts_with(
            r#"<div data-scope="ui-combo-box" data-on='connect:ui.combo_box.connect($c,@select,@input,@popup,@list,@empty,=terms,$s)'>"#
        ),
        "{html}"
    );
    assert!(
        html.contains(r#"<select data-ref="select" id="ui-pick" name="pick" required data-on='invalid:ui.combo_box.invalid($e,$c)'><option value="">Choose</option>"#),
        "{html}"
    );
    assert!(html.contains(r#"<option value="b">Beta &lt;b&gt;</option>"#), "labels are escaped: {html}");
    // The runtime's parser is checked against this string (a module name with a dot).
    let vectors = include_str!("../../corten/src/script/wire.json");
    assert!(vectors.contains(r#""attr": "invalid:ui.combo_box.invalid($e,$c)""#), "wire.json lists the library case");
    assert!(
        html.contains(r#" hidden data-on='input:ui.combo_box.filter($c) keydown:ui.combo_box.key($e,$c)"#),
        "the text input shows only with the script: {html}"
    );
    assert!(!html.contains(r#"value="Alpha""#), "no value, no text");
}

#[test]
fn an_inline_panel_keeps_the_building_components_scope_across_the_tab_group() {
    corten::script::script!(mod shared = "combo_box.js");
    #[component]
    fn Dashboard() -> impl Render {
        html! {
            <article>
                <TabGroup
                    id={TId}
                    label="Parts"
                    selected={0}
                    tabs={&[Tab {
                        label: &"One" as &dyn Render,
                        panel: &html! { <button on:click={shared::toggle(scope)}></button> },
                        link: None,
                    }]}
                />
            </article>
        }
    }
    let html = Dashboard {}.to_html();
    assert!(html.starts_with(r#"<article data-scope="ui-dashboard"><div data-scope="ui-tab-group""#), "{html}");
    assert!(html.contains("shared.toggle($c/ui-dashboard)"), "{html}");
}

#[test]
fn tabs_without_links_are_buttons_and_hide_the_other_panels() {
    let tabs = [
        Tab { label: "One", panel: &"first", link: None },
        Tab { label: "Two", panel: &"second", link: Some(&Item { id: "x", tab: Some("two") }) },
    ];
    let html = TabGroup { id: TId, label: "Parts", tabs: &tabs, selected: 0 }.to_html();
    assert!(
        html.contains(
            r#"<button data-ref="tab" type="button" role="tab" id="ui-t-tab-0" aria-controls="ui-t-panel-0" aria-selected="true""#
        ),
        "{html}"
    );
    assert!(html.contains(r#"<a data-ref="tab" role="tab" id="ui-t-tab-1" href="/items/x?tab=two""#), "{html}");
    assert!(
        html.contains(r#"data-on='click:ui.tab_group.choose($e,$t,*tab,*panel) keydown:ui.tab_group.step($e,$t,*tab,*panel)'"#),
        "{html}"
    );
    assert!(
        html.contains(
            r#"<div data-ref="panel" role="tabpanel" id="ui-t-panel-0" aria-labelledby="ui-t-tab-0" tabindex="0">first</div>"#
        ),
        "{html}"
    );
    assert!(html.contains(r#"aria-labelledby="ui-t-tab-1" tabindex="0" hidden>second</div>"#), "{html}");
    assert!(!html.contains("tabindex=\"-1\""), "every tab is reachable before the script runs");
}

#[test]
fn a_number_field_disables_the_button_at_each_bound() {
    let at_max = Number { value: 5.0.into(), ..Number::new(NId, Form::FIELDS.n, Bounds::new(0.0, 5.0), "Less", "More") };
    let html = NumberField { field: &at_max }.to_html();
    assert!(html.contains(r#"aria-label="Less" tabindex="-1" data-on='pointerdown:ui.number_field.press($e,$t,=input,-1) click:ui.number_field.click($e,$t,=input,-1)'>"#), "{html}");
    assert!(
        html.contains(r#"aria-label="More" tabindex="-1" disabled data-on='pointerdown:ui.number_field.press($e,$t,=input,1)"#),
        "{html}"
    );
    let off = Number { disabled: true, ..Number::new(NId, Form::FIELDS.n, Bounds::new(0.0, 5.0), "Less", "More") };
    assert_eq!(NumberField { field: &off }.to_html().matches(" disabled").count(), 3, "both buttons and the input");
}

#[test]
fn a_menu_button_holds_the_apps_items() {
    #[derive(Route)]
    #[route("/out")]
    struct Out;
    let html = html! {
        <MenuButton id={RowMenuId("7\"&8")} label="Menu">
            <form method="post" action={Out}><button role="menuitem">"Out"</button></form>
        </MenuButton>
    }
    .to_html();
    assert!(
        html.starts_with(r#"<div data-scope="ui-menu-button" data-on='connect:ui.menu_button.connect(@trigger,@menu)'>"#),
        "{html}"
    );
    // A keyed id, escaped once, on the menu, its trigger and the name between them.
    assert!(
        html.contains(r#"id="ui-row-menu-7&quot;&amp;8-button" popovertarget="ui-row-menu-7&quot;&amp;8" aria-haspopup="menu""#),
        "{html}"
    );
    assert!(
        html.contains(r#"id="ui-row-menu-7&quot;&amp;8" role="menu" aria-labelledby="ui-row-menu-7&quot;&amp;8-button""#),
        "{html}"
    );
    assert!(
        html.contains(r#"data-on='keydown:ui.menu_button.step($e,@menu) click:ui.menu_button.used($e,@trigger,@menu)"#),
        "{html}"
    );
    assert!(
        html.contains(r#"<form method="post" action="/out"><button role="menuitem">Out</button></form></div></div>"#),
        "{html}"
    );
}
