use corten::{
    form::{Numeric, Spacing},
    prelude::*,
    view::{Attrs, Id},
};

/// A number field's input and buttons, for a field the user types (`qty: Entry<u32>`). Start from
/// [`Number::new`] with the field's [`Bounds`], the constant its handler checks
/// (`QTY.read(&input.qty)`), and set what differs: a new form's number (`1.into()`), or, drawn
/// again after a refusal, what was sent (`input.qty.clone()`): a number as it was typed (`11`
/// past `max`), and text that is no number as empty, which is all a number input holds.
///
/// ```ignore
/// const QTY: Bounds<u32> = Bounds::new(1, 99);
/// let qty = Number { value: 1.into(), ..Number::new(QtyId, f.qty, QTY, t.fewer(), t.more()) };
/// html! { <NumberField field={&qty} /> }
/// ```
pub struct Number<'a, I, T, S = T> {
    /// The input's `#[derive(Id)]` id, for the app's `<label for>` (or a form's `e.id(f.qty)`).
    pub id: I,
    /// The form field's name: `Input::FIELDS.qty`.
    pub name: FieldName,
    /// The input's value: a number, the text a refused form sent, or nothing (`Entry::default()`).
    pub value: Entry<T>,
    /// Its `min`, `max` and `step`: a native step starts at the minimum, so a finer minimum
    /// can also set the decimals shown (`min=0.25`, `step=0.5` gives `0.75`). Page Up and Page
    /// Down add ten steps. `Bounds::<f64>::any_step` has no step for a button to add: a number is shown
    /// as it is, both buttons are drawn disabled, so the field keeps its layout, and the arrow
    /// keys are the browser's, which add 1 and never step past the ends the input says.
    pub bounds: Bounds<T, S>,
    pub required: bool,
    pub disabled: bool,
    pub decrease: Step<'a>,
    pub increase: Step<'a>,
    /// More attributes for the input, such as `errors.within(form).aria(field)` or a placeholder.
    pub attrs: &'a dyn Attrs,
}

/// One of the two buttons.
pub struct Step<'a> {
    /// The button's accessible name, in the page's language: "Fewer".
    pub label: &'a str,
    /// What it shows: text or an icon.
    pub content: &'a dyn Render,
}

const MINUS: &str = "\u{2212}";
const PLUS: &str = "+";
static NO_ATTRS: [(&str, bool); 0] = [];

impl<'a, I: Id, T: Numeric, S: Spacing<T>> Number<'a, I, T, S> {
    /// A field with no value and buttons showing − and +, for a number the user types
    /// (`qty: Entry<u32>`) within `bounds` of its type. Another field's name does not compile, a
    /// typed one (`qty: u32`) included, since a number that does not read would be the error page
    /// rather than the form with its message:
    ///
    /// ```compile_fail,E0308
    /// use corten::prelude::*;
    /// use corten_ui::Number;
    ///
    /// #[derive(Fields)]
    /// struct Order { qty: u32 }
    /// #[derive(Id)]
    /// struct QtyId;
    ///
    /// let _ = Number::new(QtyId, Order::FIELDS.qty, Bounds::new(1, 9), "Fewer", "More");
    /// ```
    ///
    /// ```compile_fail,E0308
    /// use corten::prelude::*;
    /// use corten_ui::Number;
    ///
    /// #[derive(Fields)]
    /// struct Order { qty: Entry<u32>, note: String }
    /// #[derive(Id)]
    /// struct NoteId;
    ///
    /// let _ = Number::new(NoteId, Order::FIELDS.note, Bounds::new(1, 9), "Fewer", "More");
    /// ```
    ///
    /// and nor do bounds of another type than the field's, which the handler could not check
    /// it with:
    ///
    /// ```compile_fail,E0308
    /// use corten::prelude::*;
    /// use corten_ui::Number;
    ///
    /// #[derive(Fields)]
    /// struct Order { qty: Entry<u32> }
    /// #[derive(Id)]
    /// struct QtyId;
    ///
    /// const WEIGHT: Bounds<f64> = Bounds::new(0.1, 16.0);
    /// let _ = Number::new(QtyId, Order::FIELDS.qty, WEIGHT, "Fewer", "More");
    /// ```
    ///
    /// Its id is a `#[derive(Id)]` type, so the label's `for` and the input cannot drift; text
    /// does not compile:
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    /// use corten_ui::Number;
    ///
    /// #[derive(Fields)]
    /// struct Order { qty: Entry<u32> }
    ///
    /// let _ = Number::new("qty", Order::FIELDS.qty, Bounds::new(1, 9), "Fewer", "More");
    /// ```
    pub fn new(id: I, name: FieldName<Entry<T>>, bounds: Bounds<T, S>, decrease: &'a str, increase: &'a str) -> Self {
        Number {
            id,
            name: name.untyped(),
            value: Entry::default(),
            bounds,
            required: false,
            disabled: false,
            decrease: Step { label: decrease, content: &MINUS },
            increase: Step { label: increase, content: &PLUS },
            attrs: &NO_ATTRS,
        }
    }
}

/// A number input between a decrease and an increase button, for a count or a measure: a
/// quantity, seats, nights, a weight.
///
/// Not for money. A `type="number"` input takes only the browser's own decimal syntax, so
/// `$1,299.99` or a French `1 299,99` never reaches the server, and the field reads a binary
/// number. A price is a text input with `inputmode="decimal"`, which shows a refused
/// entry back as typed, read by `t.parse_money(&input.price, USD)` into `Minor` units in the
/// page's locale.
///
/// The input is a native `<input type="number">`, so without the script it still steps with the
/// arrow keys, and the browser checks `min`, `max`, `step` and `required` when the form is
/// sent. The script (`number_field.js`) adds the buttons (press and hold repeats), Page Up and
/// Page Down, keeps the step's decimals, disables a button at its bound, and sends `input` and
/// `change` events like typing does.
///
/// Parts: a `div` around `input` and `button[aria-controls]` twice, the first decreasing;
/// `button:disabled` at a bound. Hide the input's own spin buttons in the design system's CSS
/// (`appearance: textfield` and `::-webkit-inner-spin-button`), and under `@media (scripting:
/// none)` hide the two buttons, which do nothing there, and give the input its spin buttons back
/// (the kit's `Stepper` does all three). The two buttons are drawn rather than shown by the
/// script, so the field does not move as the page loads.
///
/// ```
/// use corten::prelude::*;
/// use corten_ui::{Number, NumberField};
///
/// #[derive(Fields)]
/// struct Order { qty: Entry<u32> }
///
/// #[derive(Id)]
/// struct QtyId; // ui-qty: ids in this crate's examples start with its prefix
///
/// let qty = Number { value: 1.into(), ..Number::new(QtyId, Order::FIELDS.qty, Bounds::new(1, 99), "Fewer", "More") };
/// let html = NumberField { field: &qty }.to_html();
/// assert!(html.starts_with(r#"<div data-scope="ui-number-field" data-on='connect:ui.number_field.connect(@decrease,=input,@increase,$s)'><button data-ref="decrease" type="button" aria-controls="ui-qty" aria-label="Fewer" tabindex="-1" disabled"#));
/// assert!(html.contains(r#"<input data-ref="input" data-ref-value='false' type="number" inputmode="decimal" id="ui-qty" name="qty" value="1" min="1" max="99" step="1""#));
/// ```
#[component(js)]
pub fn NumberField<'a, I: Id, T: Numeric, S: Spacing<T>>(field: &'a Number<'a, I, T, S>) -> impl Render {
    let f = field;
    let (input, decrease, increase) = refs();
    let number = f.value.value();
    // `step="any"` has no step for a button to add (`stepUp` throws).
    let stepless = f.bounds.is_any_step();
    let at_min = stepless || number.is_some_and(|v| v <= f.bounds.min());
    let max = S::input_max(&f.bounds);
    let at_max = stepless || number.is_some_and(|v| v >= max);
    let wide = S::wide_integer_grid(&f.bounds, max);
    let attrs = f.bounds.number_field_attrs(&f.value);
    html! {
        <div on:connect={js::connect(decrease, input, increase, signal)}>
            <button
                ref={decrease}
                type="button"
                aria-controls={&f.id}
                aria-label={f.decrease.label}
                tabindex="-1"
                disabled={f.disabled || at_min}
                on:pointerdown={js::press(event, target, input, -1)}
                on:click={js::click(event, target, input, -1)}
            >
                {f.decrease.content}
            </button>
            <input
                ref={input.with(wide)}
                type="number"
                inputmode="decimal"
                id={&f.id}
                name={f.name}
                {..attrs}
                required={f.required}
                disabled={f.disabled}
                on:keydown={js::key(event, input, increase)}
                on:input={js::sync(decrease, input, increase)}
                on:change={js::sync(decrease, input, increase)}
                {..f.attrs}
            >
            <button
                ref={increase}
                data-step-end={&attrs}
                type="button"
                aria-controls={&f.id}
                aria-label={f.increase.label}
                tabindex="-1"
                disabled={f.disabled || at_max}
                on:pointerdown={js::press(event, target, input, 1)}
                on:click={js::click(event, target, input, 1)}
            >
                {f.increase.content}
            </button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_end_uses_the_handlers_type_without_changing_native_hints() {
        fn increase_tag(html: &str) -> &str {
            html.split_once(r#"data-ref="increase""#).unwrap().1.split_once('>').unwrap().0
        }
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            single: Entry<f32>,
            double: Entry<f64>,
        }
        #[derive(Id)]
        struct EndId;
        let f = Form::FIELDS;
        let single = Bounds::new(0.01_f32, 2_000_000.0).step(1_000_000.0);
        let double = Bounds::new(0.01_f64, 2_000_000.0).step(1_000_000.0);
        let cap = "2000000.00";
        assert!(single.read(&Entry::typed(cap)).is_some());
        assert!(double.read(&Entry::typed(cap)).is_none());
        let field = Number::new(EndId, f.single, single, "Less", "More");
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#"min="0.01" max="2000000" step="1000000""#));
        assert!(increase_tag(&html).contains(r#" data-step-end="0.01,2000000,1000000,1000000.01,max""#));
        let field = Number::new(EndId, f.double, double, "Less", "More");
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#"min="0.01" max="2000000" step="1000000""#));
        assert!(increase_tag(&html).contains(r#" data-step-end="0.01,2000000,1000000,1000000.01""#));
        // Two shortest decimals read as this cap. Use the native input's
        // spelling on the increase button too: 312985.12 would select a different last step.
        let tied = Bounds::new(0.025_f32, 312_985.0 + 0.125).step(0.02);
        let field = Number::new(EndId, f.single, tied, "Less", "More");
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#"min="0.025" max="312985.13" step="0.02""#));
        assert!(increase_tag(&html).contains(r#" data-step-end="0.025,312985.13,0.02,312985.125,max""#));
    }

    #[test]
    fn only_the_targeted_decimal_grids_draw_endpoint_metadata() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            p: Entry<f64>,
        }
        #[derive(Id)]
        struct EndGridId;
        for (min, max, step, hint) in [
            (0.51, 1_000_000.52, 1_000_000.0, Some("0.51,1000000.52,1000000,1000000.51")),
            (0.0, 0.29999999999999993, 0.1, Some("0,0.29999999999999993,0.1,0.2")),
            (0.0, 0.30000000000000004, 0.1, Some("0,0.30000000000000004,0.1,0.3")),
            (0.0, 999_999.99, 1_000_000.0, Some("0,999999.99,1000000,0")),
            (0.01, 1_000_000.01, 1_000_000.0, Some("0.01,1000000.01,1000000,1000000.01,max")),
            (0.0, 1.23, 0.5, Some("0,1.23,0.5,1.0")),
            (-1.0, -0.01, 0.5, Some("-1,-0.01,0.5,-0.5")),
            (-1.0, -0.99, 0.5, Some("-1,-0.99,0.5,-1.0")),
            (0.1, 16.0, 0.1, None),
            (0.0, 1.5, 0.5, None),
            (1.0000000000000004, 1.0000000000000009, 3e-18, None),
        ] {
            let field = Number::new(EndGridId, Form::FIELDS.p, Bounds::new(min, max).step(step), "Less", "More");
            let html = NumberField { field: &field }.to_html();
            let shown = html.split_once(" data-step-end=\"").and_then(|(_, tail)| tail.split_once('"').map(|(v, _)| v));
            assert_eq!(shown, hint, "{html}");
        }
    }

    #[test]
    fn increase_is_disabled_at_the_last_integer_step_before_script_loads() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            qty: Entry<i32>,
        }
        #[derive(Id)]
        struct QtyId;
        for (limit, value, last, disabled) in [(-1, -6, -2, false), (-1, -2, -2, true), (2, -2, 2, false), (2, 2, 2, true)] {
            let bounds = Bounds::new(-10, limit).step(4);
            let field = Number { value: value.into(), ..Number::new(QtyId, Form::FIELDS.qty, bounds, "Less", "More") };
            let html = NumberField { field: &field }.to_html();
            assert!(html.contains(&format!(r#"min="-10" max="{last}" step="4""#)), "{html}");
            let (_, button) = html.split_once(r#"data-ref="increase""#).unwrap();
            assert_eq!(button.contains(" disabled"), disabled, "{html}");
        }
    }

    #[test]
    fn only_wide_integer_ranges_ask_the_widget_for_exact_steps() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            whole: Entry<u128>,
            signed: Entry<i64>,
            measure: Entry<f64>,
        }
        #[derive(Id)]
        struct GridId;
        for (max, wide) in [(9_007_199_254_740_991_u128, false), (9_007_199_254_740_992, true), (u128::MAX, true)] {
            let f = Number::new(GridId, Form::FIELDS.whole, Bounds::new(0, max), "Less", "More");
            assert_eq!(NumberField { field: &f }.to_html().contains("data-ref-value='true'"), wide);
        }
        let bounds = Bounds::new(-9_007_199_254_740_991, 2).step(9_007_199_254_740_993);
        let signed = Number::new(GridId, Form::FIELDS.signed, bounds, "Less", "More");
        assert!(NumberField { field: &signed }.to_html().contains("data-ref-value='true'"));
        let measure = Number::new(GridId, Form::FIELDS.measure, Bounds::new(0.0, 1e30).step(3.0), "Less", "More");
        assert!(!NumberField { field: &measure }.to_html().contains("data-ref-value='true'"));
    }

    #[test]
    fn values_keep_the_decimals_of_the_step() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            p: Entry<f64>,
        }
        #[derive(Id)]
        struct PriceId;
        let cents = Bounds::new(0.0, 100.0).step(0.01);
        let price = Number { value: 12.5.into(), ..Number::new(PriceId, Form::FIELDS.p, cents, "Less", "More") };
        assert!(NumberField { field: &price }.to_html().contains(r#"value="12.50""#));
        // Drawn again after a refusal: as typed, and no bound reached.
        let sent = Number { value: Entry::typed("12.5x"), ..Number::new(PriceId, Form::FIELDS.p, cents, "Less", "More") };
        let html = NumberField { field: &sent }.to_html();
        assert!(html.contains(r#"value="12.5x""#) && !html.contains(" disabled"), "{html}");
    }

    #[test]
    fn a_tiny_stepped_value_and_its_bounds_keep_the_same_notation() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            weight: Entry<f64>,
        }
        #[derive(Id)]
        struct TinySteppedId;
        const WEIGHT: Bounds<f64> = Bounds::new(1e-20, 1.0).step(1e-20);
        let weight = Number { value: 1e-20.into(), ..Number::new(TinySteppedId, Form::FIELDS.weight, WEIGHT, "Less", "More") };
        assert!(WEIGHT.holds(1e-20));
        assert!(NumberField { field: &weight }
            .to_html()
            .contains(r#"value="0.00000000000000000001" min="0.00000000000000000001" max="1" step="0.00000000000000000001""#));
    }

    #[test]
    fn a_field_with_any_step_shows_its_number_as_it_is_with_both_buttons_disabled() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            p: Entry<f64>,
        }
        #[derive(Id)]
        struct ShareId;
        let share = Bounds::<f64>::any_step(0.0, 100.0).exclusive_min().exclusive_max();
        let field = Number { value: 37.5.into(), ..Number::new(ShareId, Form::FIELDS.p, share, "Less", "More") };
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#"value="37.5" min="0" max="100" step="any""#), "{html}");
        assert_eq!(html.matches(r#"tabindex="-1" disabled"#).count(), 2, "{html}");
        // A tiny number made in code is still drawn in exponent form.
        let tiny = Number { value: 1e-20.into(), ..Number::new(ShareId, Form::FIELDS.p, share, "Less", "More") };
        assert!(NumberField { field: &tiny }.to_html().contains(r#"value="1e-20" min="0""#));
        let below = Bounds::<f64>::any_step(-1.0, 0.0).exclusive_max();
        let tiny = Number { value: (-1e-20).into(), ..Number::new(ShareId, Form::FIELDS.p, below, "Less", "More") };
        assert!(NumberField { field: &tiny }.to_html().contains(r#"value="-1e-20" min="-1" max="0""#));
    }
}
