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
    /// Its `min`, `max` and `step`: a button adds one step; Page Up and Page Down add ten.
    /// A stored float can use a finer minimum's decimals or a different `f32` spelling to stay
    /// on the native grid without changing its value. On ordinary grids the arrow keys use
    /// the input's own hints.
    /// `Bounds::<f64>::any_step` has no step for a button to add: a number is shown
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
/// sent. On finely spaced zero-based `f64` grids that the widget can step exactly, the browser
/// checks the range and the handler checks the step. The script (`number_field.js`) adds the
/// buttons (press and hold repeats), Page Up and Page Down, keeps the step's decimals, disables
/// a button at its bound, and sends `input` and `change` events like typing does.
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
    let hints = f.bounds.number_field_hints();
    let shown = f.bounds.input_value(&f.value);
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
                value={shown}
                {..hints}
                required={f.required}
                disabled={f.disabled}
                on:keydown={js::key(event, input)}
                on:input={js::sync(decrease, input, increase)}
                on:change={js::sync(decrease, input, increase)}
                {..f.attrs}
            >
            <button
                ref={increase}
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
        assert!(NumberField { field: &measure }.to_html().contains("data-ref-value='false'"));
    }

    #[test]
    fn a_fine_grid_sends_the_exact_step_to_the_widget_not_to_native_validation() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            measure: Entry<f64>,
        }
        #[derive(Id)]
        struct FineId;
        let bounds = Bounds::new(0.0, 1e-9).step(2.9e-18);
        let field = Number::new(FineId, Form::FIELDS.measure, bounds, "Less", "More");
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#" step="any" data-grid-step="2.9e-18" data-grid-min="0e0" data-grid-max="1e-9""#), "{html}");
        assert_eq!(bounds.read(&Entry::typed("9.999999994e-10")), Some(9.999999994e-10));
        assert_eq!(bounds.read(&Entry::typed("9.999999995e-10")), None);
        for (max, step, expected) in [
            (2.0000000000000005e-18, 1.0000000000000003e-18, "2.0000000000000006e-18"),
            (2e-18, 1.0000000000000003e-18, "1.00000000000000031e-18"),
            (1e-8, 2.91e-17, "9.9999999801e-9"),
            (0.01, 2.9e-17, "0.009999999999999984"),
        ] {
            let bounds = Bounds::new(0.0, max).step(step);
            let field = Number::new(FineId, Form::FIELDS.measure, bounds, "Less", "More");
            let html = NumberField { field: &field }.to_html();
            assert!(
                html.contains(&format!(r#" step="any" data-grid-step="{step:e}" data-grid-min="0e0" data-grid-max="{max:e}""#)),
                "{html}"
            );
            assert!(bounds.read(&Entry::typed(expected)).is_some());
        }
        let native = Number::new(FineId, Form::FIELDS.measure, Bounds::new(0.0, 9e-17).step(1e-18), "Less", "More");
        let html = NumberField { field: &native }.to_html();
        assert!(html.contains(r#" step="0.000000000000000001""#) && !html.contains("data-grid-step"), "{html}");
        let field = Number { bounds: Bounds::new(0.0, 1.0).step(2.9e-18), ..field };
        assert!(NumberField { field: &field }.to_html().contains(r#" step="any" data-grid-step="2.9e-18""#));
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
    fn the_first_draw_keeps_a_value_on_the_finer_minimums_grid() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            weight: Entry<f64>,
        }
        #[derive(Id)]
        struct WeightId;
        let bounds = Bounds::new(0.5, 10.0).step(1.0);
        let field = Number { value: 1.5.into(), ..Number::new(WeightId, Form::FIELDS.weight, bounds, "Less", "More") };
        let html = NumberField { field: &field }.to_html();
        assert!(html.contains(r#"value="1.5" min="0.5" max="10" step="1""#), "{html}");
    }

    #[test]
    fn a_tiny_stepped_prefill_keeps_its_value_when_native_grid_validation_is_disabled() {
        #[derive(Fields)]
        #[allow(dead_code)]
        struct Form {
            weight: Entry<f64>,
        }
        #[derive(Id)]
        struct TinySteppedId;
        const WEIGHT: Bounds<f64> = Bounds::new(1e-20, 1.0).step(1e-20);
        let weight = Number { value: 1e-20.into(), ..Number::new(TinySteppedId, Form::FIELDS.weight, WEIGHT, "Less", "More") };
        let html = NumberField { field: &weight }.to_html();
        let prefill = html.split_once("value=\"").unwrap().1.split_once('"').unwrap().0;
        assert_eq!(WEIGHT.read(&Entry::typed(prefill)), Some(1e-20));
        assert!(html.contains(r#" step="any" data-grid-step="1e-20" data-grid-min="1e-20" data-grid-max="1e0""#), "{html}");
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
