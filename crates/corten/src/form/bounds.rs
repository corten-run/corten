//! A number field's allowed values, written once for the input and the handler.

use crate::view::{quoted, AttrValue, Attrs, Render};

/// The values a number field allows: from `min` to `max`, in steps of `step` counted from
/// `min` (1 unless set, as in HTML). One constant gives the input its `min`, `max` and `step`
/// (`{..COPIES}`) and the handler its check ([`Bounds::holds`]), so the rules are declared once:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Fields)]
/// struct Line { copies: u32 }
///
/// const COPIES: Bounds<u32> = Bounds::new(0, 3);
///
/// let f = Line::FIELDS;
/// let view = html! { <input type="number" name={f.copies} {..COPIES}> };
/// assert_eq!(view.to_html(), r#"<input type="number" name="copies" min="0" max="3" step="1">"#);
///
/// let line = Line { copies: 4 };
/// let mut errors = Errors::new();
/// if !COPIES.holds(line.copies) {
///     errors.add(f.copies, format!("A deck holds at most {} copies.", COPIES.max()));
/// }
/// assert_eq!(errors.get(f.copies), Some("A deck holds at most 3 copies."));
/// ```
///
/// The field's own type reads the number (a blank field is `None` for an `Option`, checked as
/// `input.weight.is_none_or(|w| WEIGHT.holds(w))`), and the message is the app's, as every
/// rule's is. A decimal field sets its step (`Bounds::new(0.0, 10_000.0).step(0.01)`); `holds`
/// asks whether a value a browser accepts, `min` plus a whole number of steps typed in decimal,
/// reads as the same float, so `0.3` is on a step of `0.01` and `4915.205` is not. That is exact
/// while the float tells a step apart, to 6 significant digits for an `f32` (most of 7) and 15 for
/// an `f64`; past that, entries a step apart read as one float, which holds if one of them is on
/// the step. A value is refused when it, `min` and `step` need more than 38 digits side by side
/// (`1e30` in steps of `1e-9`), unless an estimate in floating point finds the step.
/// A field has both ends: the server checks a value it was sent against both, so the input says
/// them too.
///
/// A decimal with no step, a ratio or a percentile that takes whatever precision is typed, is
/// `Bounds::<f64>::any_step` or `Bounds::<f32>::any_step`, HTML's `step="any"`: a
/// `Bounds<T, AnyStep>`, which holds every finite number from `min` to `max`. Its ends, and
/// only its, can be refused ("above 0", "below 1"): `exclusive_min` and `exclusive_max`. HTML
/// has no exclusive `min` or `max`, so the input gets the same endpoint as an inclusive bound.
/// Shifting the hint inward can block a value the server would accept. Native validation is
/// advisory; the handler's check is authoritative and refuses the endpoint itself:
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Fields)]
/// struct Listing { discount: Entry<f64> }
///
/// /// A percentage off, as precise as the seller likes: above 0 and below 100.
/// const DISCOUNT: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.0, 100.0).exclusive_min().exclusive_max();
///
/// let f = Listing::FIELDS;
/// let discount = Entry::from(1e-20);
/// let view = html! { <input type="number" name={f.discount} value={DISCOUNT.input_value(&discount)} {..DISCOUNT}> };
/// assert_eq!(
///     view.to_html(),
///     r#"<input type="number" name="discount" value="1e-20" min="0" max="100" step="any">"#
/// );
///
/// assert!(DISCOUNT.holds(37.5) && DISCOUNT.holds(5e-324));
/// assert!(!DISCOUNT.holds(0.0) && !DISCOUNT.holds(100.0));
/// assert_eq!((DISCOUNT.min(), DISCOUNT.max()), (0.0, 100.0));
/// ```
///
/// Bounds with a step stay off an end by starting a step inside it, as a count does:
/// `Bounds::new(1, 9)` is above 0, and `Bounds::new(0.1, 16.0).step(0.1)` above 0 in tenths. So
/// an exclusive end on them does not compile, nor a step on any-step bounds:
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// const WEIGHT: Bounds<f64> = Bounds::new(0.0, 16.0).step(0.1).exclusive_min();
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// const RATIO: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.0, 1.0).step(0.1);
/// ```
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// const COPIES: Bounds<i64> = Bounds::new(-3, 3).exclusive_max();
/// ```
///
/// Any step is a float's alone: a number input with `step="any"` would send `2.5`, which no
/// integer reads:
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// const COPIES: Bounds<u32, AnyStep> = Bounds::<u32>::any_step(0, 3);
/// ```
///
/// And `any_step` starts the bounds, so a step cannot be set and then dropped:
///
/// ```compile_fail,E0599
/// use corten::prelude::*;
///
/// const RATIO: Bounds<f64, AnyStep> = Bounds::new(0.0, 1.0).step(0.1).any_step();
/// ```
///
/// A step not above zero holds nothing, so every value is refused: a browser ignores such a step
/// and steps by 1, and the handler must not agree to values the input never offered.
///
/// Any-step bounds require finite, ordered ends and at least one representable value. The
/// notation used for native hints does not limit the logical range:
///
/// ```
/// use corten::prelude::*;
/// const LESS: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.0, 0.01).exclusive_max();
/// const MORE: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.01, 1.0).exclusive_min();
/// assert!(LESS.holds(0.01_f64.next_down()) && !LESS.holds(0.01));
/// assert!(MORE.holds(0.01_f64.next_up()) && !MORE.holds(0.01));
/// assert_eq!(html! { <input type="number" {..LESS}> }.to_html(),
///     r#"<input type="number" min="0" max="0.01" step="any">"#);
/// assert_eq!(html! { <input type="number" {..MORE}> }.to_html(),
///     r#"<input type="number" min="0.01" max="1" step="any">"#);
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const REVERSED: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(1.0, 0.0);
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const NAN: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(f64::NAN, 1.0);
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const INFINITY: Bounds<f32, AnyStep> = Bounds::<f32>::any_step(0.0, f32::INFINITY);
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const NEG_INFINITY: Bounds<f32, AnyStep> = Bounds::<f32>::any_step(f32::NEG_INFINITY, 0.0);
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const EMPTY: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(1.0, 1.0).exclusive_min();
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const ADJACENT: Bounds<f32, AnyStep> = Bounds::<f32>::any_step(1.0, 1.0_f32.next_up())
///     .exclusive_min().exclusive_max();
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const ABOVE_MAX: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(f64::MAX, f64::MAX).exclusive_min();
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// const BELOW_MIN: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(f64::MIN, f64::MIN).exclusive_max();
/// ```
///
/// The spread owns `min`, `max` and `step`, so a tag that writes one of them as well does
/// not compile:
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// const COPIES: Bounds<u32> = Bounds::new(0, 3);
/// let view = html! { <input type="number" max="4" {..COPIES}> };
/// # let _ = view.to_html();
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds<T, S = T> {
    min: T,
    max: T,
    /// The step, a `T`, or [`AnyStep`].
    step: S,
}

impl<T: Numeric> Bounds<T> {
    /// Whole steps of 1 from `min` to `max`, both included. A `min` above `max` holds nothing.
    pub const fn new(min: T, max: T) -> Self {
        Bounds { min, max, step: T::ONE }
    }

    pub const fn step_size(&self) -> T {
        self.step
    }
}

macro_rules! any_step {
    ($t:ty) => {
        impl Bounds<$t> {
            /// Every finite number from `min` to `max`, both included: HTML's `step="any"`.
            /// Panics if an end is not finite or `min > max`; a constant fails to compile.
            pub const fn any_step(min: $t, max: $t) -> Bounds<$t, AnyStep> {
                assert!(min.is_finite() && max.is_finite(), "any-step bounds require finite ends");
                assert!(min <= max, "any-step bounds must hold at least one number");
                Bounds { min, max, step: AnyStep { above: false, below: false } }
            }
        }

        impl Bounds<$t, AnyStep> {
            /// Refuses `min` itself on the server. The input's `min` hint is unchanged.
            /// Panics if this leaves no value; a constant fails to compile.
            pub const fn exclusive_min(mut self) -> Self {
                self.step.above = true;
                self.check_nonempty()
            }

            /// Refuses `max` itself on the server. The input's `max` hint is unchanged.
            /// Panics if this leaves no value; a constant fails to compile.
            pub const fn exclusive_max(mut self) -> Self {
                self.step.below = true;
                self.check_nonempty()
            }

            const fn check_nonempty(self) -> Self {
                let min = if self.step.above { self.min.next_up() } else { self.min };
                let max = if self.step.below { self.max.next_down() } else { self.max };
                assert!(min <= max, "any-step bounds must hold at least one number");
                self
            }
        }
    };
}
any_step!(f64);
any_step!(f32);

impl<T: Numeric, S: Spacing<T>> Bounds<T, S> {
    /// Steps of `step` from `min`: `0.01` for cents, `5` for a count in fives.
    pub const fn step(self, step: T) -> Bounds<T>
    where
        S: Stepped,
    {
        Bounds { min: self.min, max: self.max, step }
    }

    pub const fn min(&self) -> T {
        self.min
    }

    pub const fn max(&self) -> T {
        self.max
    }

    /// Whether corten-ui's `NumberField` has no step for its buttons.
    #[doc(hidden)]
    pub const fn is_any_step(&self) -> bool {
        S::ANY_STEP
    }

    /// The `value` of an `<input type="number">` using these bounds. Text sent back by a form
    /// stays as typed. A programmatic value uses the step's decimals, including a finer minimum
    /// when the resulting ordinary decimal is on the grid and still reads as the stored value.
    /// With any step it uses exponent notation if writing it out would take more than 18 digits. This avoids
    /// native validation problems with long fixed spellings. Like [`super::Entry`], this leaves
    /// out an unset value.
    #[inline]
    pub fn input_value<'a>(&self, entry: &'a super::Entry<T>) -> impl AttrValue + use<'a, T, S> {
        InputValue { entry, bounds: *self }
    }

    #[doc(hidden)]
    pub fn number_field_attrs<'a>(
        &self,
        entry: &'a super::Entry<T>,
    ) -> impl Attrs + AttrValue + crate::view::__private::Writes + use<'a, T, S> {
        NumberFieldAttrs(*self, entry, S::widget_max(*self))
    }

    /// What a typed field reads as when it is a number these bounds hold: `None` when it is blank,
    /// does not read, or is out of bounds, each of which the handler answers with the field's
    /// message.
    pub fn read(&self, entry: &super::Entry<T>) -> Option<T> {
        entry.value().filter(|&v| self.holds(v))
    }

    /// Whether `value` is from `min` to `max` (off a refused end) and a whole number of steps
    /// from `min`, or with any step a finite number. This is the handler's check regardless of
    /// what native validation admitted.
    pub fn holds(&self, value: T) -> bool {
        S::holds(self, value)
    }
}

struct InputValue<'a, T, S> {
    entry: &'a super::Entry<T>,
    bounds: Bounds<T, S>,
}

impl<T: Numeric, S: Spacing<T>> AttrValue for InputValue<'_, T, S> {
    #[inline]
    fn write_attr(&self, name: &str, out: &mut String) {
        if let Some(text) = self.entry.text() {
            text.write_attr(name, out);
        } else if let Some(value) = self.entry.value() {
            self.bounds.step.write_value_attr_from(&self.bounds, name, value, out);
        }
    }
}

impl<T: Numeric, S: Spacing<T>> Attrs for Bounds<T, S> {
    fn render_attrs(&self, out: &mut String) {
        <S as Spacing<T>>::render_attrs(self, out)
    }
}

impl<T: Numeric, S: Spacing<T>> crate::view::__private::Writes for Bounds<T, S> {
    type Static = Self;
    const WRITES: &'static [&'static str] = &["min", "max", "step"];
}

struct NumberFieldAttrs<'a, T, S, A>(Bounds<T, S>, &'a super::Entry<T>, Option<A>);

impl<T: Numeric, S: Spacing<T>, A: AsRef<str>> Attrs for NumberFieldAttrs<'_, T, S, A> {
    fn render_attrs(&self, out: &mut String) {
        S::render_number_field_attrs(&self.0, self.1, self.2.as_ref().map(AsRef::as_ref), out);
    }
}

// Only the widget's increase button consumes this value. App-owned attributes on the input
// can neither override a checked endpoint nor supply one on an unhinted grid.
impl<T: Numeric, S: Spacing<T>, A: AsRef<str>> AttrValue for NumberFieldAttrs<'_, T, S, A> {
    fn write_attr(&self, name: &str, out: &mut String) {
        S::write_number_field_end(&self.0, self.2.as_ref().map(AsRef::as_ref), name, out);
    }
}

impl<T: Numeric, S: Spacing<T>, A> crate::view::__private::Writes for NumberFieldAttrs<'_, T, S, A> {
    type Static = NumberFieldAttrs<'static, T, S, ()>;
    const WRITES: &'static [&'static str] = &["value", "min", "max", "step"];
}

/// The spacing of a [`Bounds`]' values: a step, a `T` ([`Bounds::new`]), or [`AnyStep`]. Sealed.
pub trait Spacing<T: Numeric>: Copy + sealed::Sealed + 'static {
    #[doc(hidden)]
    fn wide_integer_grid(_bounds: &Bounds<T, Self>, _input_max: T) -> bool {
        false
    }
    #[doc(hidden)]
    fn input_max(bounds: &Bounds<T, Self>) -> T {
        bounds.max
    }
    #[doc(hidden)]
    const ANY_STEP: bool;
    #[doc(hidden)]
    fn holds(bounds: &Bounds<T, Self>, value: T) -> bool;
    #[doc(hidden)]
    fn render_attrs(bounds: &Bounds<T, Self>, out: &mut String);
    #[doc(hidden)]
    fn widget_max(_bounds: Bounds<T, Self>) -> Option<impl AsRef<str> + Send + Sync> {
        None::<&'static str>
    }
    #[doc(hidden)]
    fn write_number_field_end(_bounds: &Bounds<T, Self>, _adjusted: Option<&str>, _name: &str, _out: &mut String) {}
    #[doc(hidden)]
    fn render_number_field_attrs(bounds: &Bounds<T, Self>, entry: &super::Entry<T>, _adjusted: Option<&str>, out: &mut String) {
        bounds.input_value(entry).write_attr(" value", out);
        Self::render_attrs(bounds, out);
    }
    #[doc(hidden)]
    fn write_value_attr(self, name: &str, value: T, out: &mut String);
    #[doc(hidden)]
    fn write_value_attr_from(self, _bounds: &Bounds<T, Self>, name: &str, value: T, out: &mut String) {
        self.write_value_attr(name, value, out);
    }
}

impl<T: Numeric> Spacing<T> for T {
    const ANY_STEP: bool = false;

    #[inline]
    fn wide_integer_grid(bounds: &Bounds<T>, input_max: T) -> bool {
        bounds.min.wide_integer() || input_max.wide_integer() || bounds.step.wide_integer()
    }

    #[inline]
    fn input_max(bounds: &Bounds<T>) -> T {
        bounds.max.native_max(bounds.min, bounds.step)
    }

    #[inline]
    fn holds(bounds: &Bounds<T>, value: T) -> bool {
        let Bounds { min, max, step, .. } = *bounds;
        min <= value && value <= max && T::ZERO < step && value.on_step(min, step)
    }

    fn render_attrs(bounds: &Bounds<T>, out: &mut String) {
        quoted(" min", &bounds.min, out);
        if let Some(text) = bounds.max.adjusted_max(bounds.min, bounds.step) {
            quoted(" max", &text.as_ref(), out);
        } else {
            quoted(" max", &Self::input_max(bounds), out);
        }
        quoted(" step", &bounds.step, out);
    }

    fn widget_max(bounds: Bounds<T>) -> Option<impl AsRef<str> + Send + Sync> {
        bounds.max.adjusted_max(bounds.min, bounds.step)
    }

    fn write_number_field_end(bounds: &Bounds<T>, adjusted: Option<&str>, name: &str, out: &mut String) {
        if let Some(cap) = adjusted {
            // One checked spelling for the input, the stale-hint check and the End destination.
            out.push_str(name);
            out.push_str("=\"");
            bounds.min.write_widget_bound(out);
            out.push(',');
            out.push_str(cap);
            out.push(',');
            bounds.step.write_widget_bound(out);
            out.push(',');
            out.push_str(cap);
            out.push('"');
        } else {
            bounds.max.write_number_field_end(bounds.min, bounds.step, name, out);
        }
    }

    fn render_number_field_attrs(bounds: &Bounds<T>, entry: &super::Entry<T>, adjusted: Option<&str>, out: &mut String) {
        // Use the decimal hints we just wrote; do not format ordinary bounds twice.
        fn hint(name: &str, value: impl Numeric, out: &mut String) -> std::ops::Range<usize> {
            out.push_str(name);
            out.push_str("=\"");
            let start = out.len();
            value.write_widget_bound(out);
            out.push('"');
            start..out.len() - 1
        }
        let prefill = if let Some(text) = entry.text() {
            text.write_attr(" value", out);
            None
        } else {
            entry.value().map(|value| {
                out.push_str(" value=\"\"");
                (out.len() - 1, value)
            })
        };
        let min = hint(" min", bounds.min, out);
        if let Some(text) = adjusted {
            quoted(" max", &text, out);
        } else {
            hint(" max", Self::input_max(bounds), out);
        }
        let step = hint(" step", bounds.step, out);
        if let (Some(text), Some((slot, v))) = (adjusted, prefill) {
            if v == bounds.max {
                out.insert_str(slot, text);
                return;
            }
        }
        let prefill =
            prefill.map(|(slot, v)| (slot, v.shown_from(bounds.min, bounds.max, bounds.step, Some([&out[min], &out[step]]))));
        if let Some((slot, text)) = prefill {
            // A typed number consists only of numeric text. Submitted text was escaped above.
            out.insert_str(slot, &text);
        }
    }

    fn write_value_attr(self, name: &str, value: T, out: &mut String) {
        quoted(name, &value.shown(self), out);
    }

    fn write_value_attr_from(self, bounds: &Bounds<T>, name: &str, value: T, out: &mut String) {
        if value == bounds.max {
            if let Some(text) = bounds.max.adjusted_max(bounds.min, bounds.step) {
                quoted(name, &text.as_ref(), out);
                return;
            }
        }
        quoted(name, &value.shown_from(bounds.min, bounds.max, self, None), out);
    }
}

/// HTML's `step="any"`: any float from `min` to `max`, off an exclusive end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnyStep {
    above: bool,
    below: bool,
}

impl sealed::Sealed for AnyStep {}

impl<T: Float> Spacing<T> for AnyStep {
    const ANY_STEP: bool = true;

    fn holds(bounds: &Bounds<T, AnyStep>, value: T) -> bool {
        let above = if bounds.step.above { bounds.min < value } else { bounds.min <= value };
        let below = if bounds.step.below { value < bounds.max } else { value <= bounds.max };
        above && below
    }

    fn render_attrs(bounds: &Bounds<T, AnyStep>, out: &mut String) {
        number_attr(" min", bounds.min, out);
        number_attr(" max", bounds.max, out);
        out.push_str(r#" step="any""#);
    }

    fn write_value_attr(self, name: &str, value: T, out: &mut String) {
        number_attr(name, value, out);
    }
}

/// Bounds with a step, which [`step`](Bounds::step) sets. Sealed.
#[diagnostic::on_unimplemented(
    message = "bounds with any step have no step to set",
    label = "these bounds take every number in range",
    note = "a field with a step is `Bounds::new(min, max).step(..)`, and one with none `Bounds::<f64>::any_step(min, max)`"
)]
pub trait Stepped: sealed::Sealed {}

impl<T: Numeric> Stepped for T {}

trait Float: Numeric {
    fn write_value(self, out: &mut String);
}

fn number_attr<T: Float>(name: &str, value: T, out: &mut String) {
    out.push_str(name);
    out.push_str("=\"");
    value.write_value(out);
    out.push('"');
}

/// A number a [`Bounds`] holds: an integer or a float. Sealed.
#[diagnostic::on_unimplemented(message = "a number field reads an integer or a float, not `{Self}`")]
pub trait Numeric: Copy + PartialOrd + Render + std::fmt::Debug + sealed::Sealed + 'static {
    #[doc(hidden)]
    const ZERO: Self;
    #[doc(hidden)]
    const ONE: Self;
    /// `text` read in HTML's syntax for a number, ASCII spaces around it allowed: see
    /// [`read_number`](crate::form::read_number).
    #[doc(hidden)]
    fn read(text: &str) -> Option<Self>;
    /// Whether `self`, at least `from`, is a whole number of `step`s (above zero) from it.
    #[doc(hidden)]
    fn on_step(self, from: Self, step: Self) -> bool;
    /// The last native input hint. Floats retain their bound: a rounded grid point can
    /// read as the maximum even when the printed decimals have a remainder.
    #[doc(hidden)]
    fn native_max(self, _from: Self, _step: Self) -> Self {
        self
    }
    #[doc(hidden)]
    fn adjusted_max(self, _min: Self, _step: Self) -> Option<impl AsRef<str> + Send + Sync> {
        None::<&'static str>
    }
    /// Whether this integer is outside JavaScript Number's safe integer range.
    #[doc(hidden)]
    fn wide_integer(self) -> bool {
        false
    }
    /// `self` as an input's value, with the decimals of `step`: `12.5` in steps of `0.01` is
    /// `12.50`. A whole number as it is.
    #[doc(hidden)]
    fn shown(self, step: Self) -> String;
    #[doc(hidden)]
    fn shown_from(self, _min: Self, _max: Self, step: Self, _hints: Option<[&str; 2]>) -> String {
        self.shown(step)
    }
    #[doc(hidden)]
    fn write_number_field_end(self, _min: Self, _step: Self, _name: &str, _out: &mut String) {}
    #[doc(hidden)]
    fn write_widget_bound(self, out: &mut String) {
        self.render(out);
    }
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! whole {
    ($($t:ty => $u:ty),*) => {$(
        impl sealed::Sealed for $t {}
        impl Numeric for $t {
            const ZERO: Self = 0;
            const ONE: Self = 1;
            fn read(text: &str) -> Option<Self> {
                // Digits alone, as a page's own links and most inputs write them, before anything
                // else is looked at.
                // `str::parse` takes digits after a leading `+` (which HTML does not) or `-`,
                // and nothing else, so a text it reads that starts with a digit is digits alone.
                if text.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                    if let Ok(value) = text.parse() {
                        return Some(value);
                    }
                }
                let written = super::number::written(text.trim_ascii())?;
                let size = super::number::whole_magnitude(&written)?;
                if written.negative && size != 0 {
                    // `i128::MIN`'s size is one past `i128::MAX`.
                    let value = if size == i128::MAX as u128 + 1 { i128::MIN } else { -i128::try_from(size).ok()? };
                    Self::try_from(value).ok()
                } else {
                    Self::try_from(size).ok()
                }
            }
            #[inline]
            fn on_step(self, from: Self, step: Self) -> bool {
                // `self >= from`, so the difference fits the unsigned type even when the signed
                // one would overflow.
                (self as $u).wrapping_sub(from as $u) % (step as $u) == 0
            }
            #[inline]
            fn native_max(self, from: Self, step: Self) -> Self {
                if step <= 1 || self <= from {
                    return self;
                }
                let remainder = (self as $u).wrapping_sub(from as $u) % (step as $u);
                self - remainder as Self
            }
            #[inline]
            fn wide_integer(self) -> bool {
                size_of::<Self>() > 4 && (self as f64).abs() >= 9_007_199_254_740_992.0
            }
            fn shown(self, _: Self) -> String {
                self.to_string()
            }
        }
    )*};
}
whole!(u8 => u8, u16 => u16, u32 => u32, u64 => u64, u128 => u128, usize => usize,
    i8 => u8, i16 => u16, i32 => u32, i64 => u64, i128 => u128, isize => usize);

macro_rules! float {
    ($($t:ty),*) => {$(
        impl sealed::Sealed for $t {}
        impl Float for $t {
            fn write_value(self, out: &mut String) {
                // Written out unless that would take more than 18 digits. Measured on 6,222 numbers,
                // each between the doubles next to it: Chromium and WebKit took every one written
                // out in up to 19 digits and refused about half of those in 20 or more; in exponent
                // form, none. Firefox took them all. From 0.1 to below 1e18 (the shortest decimal
                // has at most 17 significant digits) a number is at most 18 digits written out, so
                // most are written at once; past that range the exponent form is written first, as
                // it is short (`5e-324`, where written out is 326 characters), and the length
                // written out follows from its digits and exponent.
                let size = self.abs();
                if size == 0.0 || (0.1..1e18).contains(&size) || !<$t>::is_finite(self) {
                    self.render(out);
                    return;
                }
                use std::fmt::Write;
                let start = out.len();
                // Digits, a point, `e` and `-`: nothing to escape.
                let _ = write!(out, "{self:e}");
                let text = &out[start..];
                let Some((mantissa, exponent)) = text.split_once('e') else { return };
                let Ok(exponent) = exponent.parse::<i32>() else { return };
                let digits = mantissa.bytes().filter(u8::is_ascii_digit).count() as i32;
                // `d.ddd` times ten to `exponent`, written out: the digits and the zeros a whole
                // number ends with, or `0.` and the zeros before the first digit.
                let written_out = if exponent >= 0 { digits.max(exponent + 1) } else { digits - exponent };
                if written_out <= 18 {
                    out.truncate(start);
                    self.render(out);
                }
            }
        }
        impl Numeric for $t {
            const ZERO: Self = 0.0;
            const ONE: Self = 1.0;
            fn read(text: &str) -> Option<Self> {
                // Rust's grammar is HTML's plus a leading `+`, a point with no digit after it
                // (`5.`, `5.e3`), and `inf` and `NaN`, which no finite value is.
                let text = text.trim_ascii();
                let value = text.parse::<$t>().ok().filter(|v| v.is_finite())?;
                let point = text.bytes().position(|b| b == b'.');
                let digit_after = point.is_none_or(|at| text.as_bytes().get(at + 1).is_some_and(u8::is_ascii_digit));
                (!text.starts_with('+') && digit_after).then_some(value)
            }
            fn on_step(self, from: Self, step: Self) -> bool {
                FloatSteps::new(from, step).is_some_and(|grid| {
                    grid.holds(self, || (self as f64 - from as f64) / step as f64)
                })
            }
            fn shown(self, step: Self) -> String {
                let text = step.to_string();
                let decimals = text.split_once('.').map_or(0, |(_, fraction)| fraction.len());
                format!("{self:.decimals$}")
            }

            fn shown_from(self, min: Self, max: Self, step: Self, hints: Option<[&str; 2]>) -> String {
                use std::fmt::Write;
                let mut text = if hints.is_none() { step.to_string() } else { String::new() };
                let places = fraction_places(hints.map_or(text.as_str(), |[_, spacing]| spacing));
                let mut finer_minimum = false;
                let mut drawn_grid = None;
                let mut defer_fallback = false;
                if min != step && min.fract() != 0.0 && min <= self && self <= max && places < 14 {
                    let [lo, spacing] = match hints {
                        Some(hints) => hints,
                        None => {
                            let split = text.len();
                            write!(text, "{min}").unwrap();
                            [&text[split..], &text[..split]]
                        }
                    };
                    let finer = fraction_places(lo);
                    if places < finer && finer < 15 {
                        finer_minimum = true;
                        // Adding a step cannot change the minimum's last nonzero digit
                        // beyond the step's precision. No spelling at `places` is on
                        // that grid, so only format the fallback if repair fails.
                        defer_fallback = <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS
                            && matches!(lo.as_bytes().last(), Some(b'1'..=b'9'));
                        // Short decimals well inside the float's precision have a unique
                        // shortest value. Reuse the Display spellings already in hand; keep
                        // the canonical conversion for precision-heavy and exceptional inputs.
                        let (base, gap) = (Decimal::fixed_hint(lo, 15), Decimal::fixed_hint(spacing, 15));
                        drawn_grid = base.zip(gap);
                        let simple = |d: &Decimal| d.digits.unsigned_abs() < 10u128.pow(<$t>::DIGITS - 1);
                        // Keep the ordinary fixed spelling when it is already on the grid.
                        let exact = if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS {
                            exact_f32_point(self as f32, finer)
                        } else {
                            None
                        };
                        text.clear();
                        let point = exact.or_else(|| {
                            write!(text, "{self:.finer$}").unwrap();
                            Decimal::fixed_hint(&text, usize::MAX)
                        });
                        if let Some(point) = point {
                            if (exact.is_some() || text.parse::<Self>().is_ok_and(|read| read.to_bits() == self.to_bits()))
                                && base.filter(simple).or_else(|| Decimal::of(min))
                                    .zip(gap.filter(simple).or_else(|| Decimal::of(step)))
                                    .is_some_and(|(min, step)| point.on_fixed_grid(min, step))
                                && (self < max || Decimal::of(max).is_some_and(|max| point.at_most(max)))
                            {
                                if exact.is_some() {
                                    write!(text, "{self:.finer$}").unwrap();
                                }
                                return text;
                            }
                        }
                    }
                }
                let fallback = |text: &mut String| {
                    text.clear();
                    write!(text, "{self:.places$}").unwrap();
                };
                if !defer_fallback { fallback(&mut text); }
                if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS
                    && (finer_minimum || f32_may_lose_fixed_digits(self as f32, places))
                    && min <= self && self <= max && step > 0.0
                {
                    let legacy = (!defer_fallback).then_some(text.as_str());
                    let operand = |v: Self, i: usize| match hints {
                        Some(pair) => Decimal::fixed_hint(pair[i], 15),
                        None => Decimal::fixed_hint(&v.to_html(), 15),
                    };
                    // On a finer-minimum grid we already read both spellings above,
                    // including a pair outside the fixed-decimal limits.
                    let grid = if finer_minimum {
                        drawn_grid
                    } else {
                        operand(min, 0).and_then(|base| Some((base, operand(step, 1)?)))
                    };
                    if let Some(point) = grid.and_then(|grid| stored_f32_step(
                        self as f32, min as f32, max as f32, step as f32, grid, legacy
                    )) {
                        text.clear();
                        text.push_str(point.as_ref());
                        return text;
                    }
                }
                if defer_fallback { fallback(&mut text); }
                text
            }

            fn write_widget_bound(self, out: &mut String) {
                if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS {
                    render_f32_bound(self as f32, out);
                } else {
                    self.render(out);
                }
            }

            fn adjusted_max(self, min: Self, step: Self) -> Option<impl AsRef<str> + Send + Sync> {
                if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS {
                    adjusted_f32_max(self as f32, min as f32, step as f32)
                } else {
                    None
                }
            }

            fn write_number_field_end(self, min: Self, step: Self, name: &str, data: &mut String) {
                if self.fract() == 0.0 && (min.fract() == 0.0 || min == step) { return; }
                let start = data.len();
                data.push_str(name);
                data.push_str("=\"");
                let lo_start = data.len();
                min.write_widget_bound(data);
                let a = data.len();
                data.push(',');
                self.write_widget_bound(data);
                let b = data.len();
                data.push(',');
                step.write_widget_bound(data);
                let (lo, hi, spacing) = (&data[lo_start..a], &data[a + 1..b], &data[b + 1..]);
                let endpoint = (|| {
                    let places = fraction_places(spacing);
                    let finer_min = fraction_places(lo) > places;
                    if places >= 15 || (!finer_min && fraction_places(hi) <= places) || !(min <= self && step > 0.0) {
                        return None;
                    }
                    let minimum = Decimal::fixed_hint(lo, 15)?;
                    let spacing_decimal = Decimal::fixed_hint(spacing, 15)?;
                    let cap = Decimal::fixed_hint(hi, 18)?;
                    let scale = minimum.exponent.min(spacing_decimal.exponent);
                    let (base, gap) = (minimum.at(scale)?, spacing_decimal.at(scale)?);
                    // Count whole grid units toward -infinity, retaining any smaller cap units.
                    let (cap_units, subdivisions) = if cap.exponent < scale {
                        let subdivisions = 10_i128.checked_pow((scale - cap.exponent) as u32)?;
                        (cap.digits.div_euclid(subdivisions), subdivisions)
                    } else {
                        (cap.at(scale)?, 1)
                    };
                    if gap <= 0
                        || cap_units < base
                        || [base, gap, cap_units].iter().any(|v| v.unsigned_abs() >= 1_000_000_000_000_000)
                    {
                        return None;
                    }
                    let last = cap_units - (cap_units - base) % gap;
                    let end = Decimal { digits: last, exponent: scale }.fixed()?;
                    // At the finest scale, keep a spare digit of round-trip precision even for
                    // the neighboring step. Distinct integer units then read as distinct floats:
                    // the last step holds, and the cap holds only if it is exactly that step.
                    let limit = 10u128.pow(<$t>::DIGITS - 1) / subdivisions as u128;
                    let alias = if [base, gap, cap_units].iter().all(|v| v.unsigned_abs() < limit) {
                        cap_units == last && cap.digits % subdivisions == 0
                    } else {
                        let value = <Self as Numeric>::read(end.as_ref())?;
                        if !(min <= value && value <= self) {
                            return None;
                        }
                        if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS {
                            // f32 Display and the handler's LowerExp name the same decimal
                            // grid. Its last point already reads as value. Decimal-to-float
                            // rounding is monotone: a grid point can read as the cap iff one
                            // of the two points bracketing its shortest decimal does.
                            let next = Decimal { digits: last + gap, exponent: scale };
                            value == self || next.fixed()?.as_ref().parse::<Self>().ok()? == self
                        } else {
                            let grid = FloatSteps::new(min, step)?;
                            let holds = |v: Self| grid.holds(v, || (v as f64 - min as f64) / step as f64);
                            if !holds(value) { return None; }
                            value == self || holds(self)
                        }
                    };
                    Some((end, alias))
                })();
                if let Some((end, alias)) = endpoint {
                    data.push(',');
                    data.push_str(end.as_ref());
                    if alias { data.push_str(",max"); }
                    data.push('"');
                } else {
                    data.truncate(start);
                }
            }
        }
    )*};
}
float!(f32, f64);

// A grid operand of at most six decimal digits. Scaling a binary32 by 1000
// is exact in binary64. Pick the nearest integer, then prove it reads back as v.
fn grid_thousandths(v: f32) -> Option<i32> {
    if v.abs() >= 1000.0 {
        return None;
    }
    let n = (f64::from(v) * 1000.0 + 0.5_f64.copysign(f64::from(v))) as i32;
    (n.unsigned_abs() < 1_000_000 && (n as f32) / 1000.0 == v).then_some(n)
}

fn adjusted_f32_max(max: f32, min: f32, step: f32) -> Option<Buf> {
    if !(min < max && step > 0.0) || (step == 1.0 && min.fract() == 0.0 && max.fract() == 0.0) {
        return None;
    }
    // On an ordinary grid, prove the existing maximum usable before formatting
    // any decimals. Restrict the scaled operands to at most six decimal digits:
    // the integer and the divisor are exact f32s and the division must round back.
    if max.abs() < 16_777_216.0 {
        if let (Some(lo), Some(gap)) = (grid_thousandths(min), grid_thousandths(step)) {
            // Every such grid point below 1000 in magnitude is itself a shortest decimal.
            if max.abs() < 1000.0 {
                return None;
            }
            let integer = max as i32;
            if integer as f32 == max {
                // The shortest cap is the exact integer. If the lower point is
                // inside its rounding interval, it is already admissible. Strict
                // comparison leaves exact midpoint ties to the decimal reader.
                let distance = (i64::from(integer) * 1000 - i64::from(lo)) % i64::from(gap);
                let half = (f64::from(max) - f64::from(max.next_down())) * 500.0;
                if (distance as f64) < half {
                    return None;
                }
            }
        }
    }
    adjacent_f32_max(max, min, step)
}

fn adjacent_f32_max(max: f32, min: f32, step: f32) -> Option<Buf> {
    let grid = FloatSteps::new(min, step)?;
    let cap = Decimal::shortest_f32(max)?;
    let scale = grid.exponent.min(cap.exponent);
    let unit = 10_i128.checked_pow((grid.exponent - scale) as u32)?;
    let distance = cap.at(scale)?.checked_sub(grid.base.checked_mul(unit)?)?;
    let spacing = grid.step.checked_mul(unit)?;
    if distance < 0 || distance % spacing == 0 {
        return None;
    }
    let below = distance / spacing;
    let spell = |p: Decimal| {
        let exponent = p.exponent.min(0);
        let digits = p.at(exponent)?;
        if digits.unsigned_abs() >= 1_000_000_000_000_000_000 {
            return None;
        }
        let text = Decimal { digits, exponent }.fixed()?;
        (text.as_ref().bytes().filter(u8::is_ascii_digit).count() <= 18).then_some(text)
    };
    let lower = grid.point(below)?;
    let upper = spell(grid.point(below.checked_add(1)?)?)?;
    if upper.as_ref().parse::<f32>().ok()? != max {
        return None;
    }
    // The digit limit applies to the emitted hint, not to its unprinted neighbor.
    let lower = if let Some(text) = spell(lower) {
        text.as_ref().parse::<f32>().ok()?
    } else {
        use std::fmt::Write;
        let mut text = Buf { bytes: [0; 64], len: 0 };
        write!(text, "{}e{}", lower.digits, lower.exponent).ok()?;
        text.as_ref().parse::<f32>().ok()?
    };
    (lower != max).then_some(upper)
}

// Match the input's Display spelling. Integers below 2^24 are exact. Two
// shortest binary32 spellings (at most nine significant digits) can differ
// on a tie. Their midpoint has at most ten significant digits. A reduced
// denominator above 2^15 instead gives at least 5^16 in the exact decimal
// coefficient, without a trailing zero. Such a value cannot be a tie.
fn render_f32_bound(value: f32, out: &mut String) {
    // Limit the shortcut to ordinary fixed forms. Display handles the rest,
    // including signed zero, large integral aliases and scientific notation.
    if (0.001..16_777_216.0).contains(&value.abs()) {
        if value.fract() == 0.0 {
            (value as i32).render(out);
            return;
        }
        if (f64::from(value) * 32768.0).fract() != 0.0 {
            let mut buffer = zmij::Buffer::new();
            let text = buffer.format(value);
            if !text.contains('e') {
                out.push_str(text);
                return;
            }
        }
    }
    value.render(out);
}

fn fraction_places(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, fraction)| fraction.len())
}

fn f32_may_lose_fixed_digits(value: f32, places: usize) -> bool {
    const QUANTUM: [f64; 15] = [1.0, 1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 1e-10, 1e-11, 1e-12, 1e-13, 1e-14];
    // Below one decimal unit of float spacing, rounding to these places already recovers
    // any point at this scale that reads as the stored float.
    QUANTUM.get(places).is_some_and(|&unit| f64::from(value.abs()) * f64::from(f32::EPSILON) >= unit)
}

fn stored_f32_step(
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    (base, gap): (Decimal, Decimal),
    legacy: Option<&str>,
) -> Option<Buf> {
    if gap.digits <= 0 {
        return None;
    }
    // A point reading strictly below max cannot exceed the hint. At max itself
    // an upper grid neighbor can read as the same float, so compare the decimals.
    let cap = if value == max { Some(Decimal::fixed_hint(&max.to_html(), 18)?) } else { None };
    let within_cap = |point: Decimal| cap.is_none_or(|cap| point.at_most(cap));
    let reads_as_stored = |text: &str| text.parse::<f32>().is_ok_and(|v| v.to_bits() == value.to_bits());
    if legacy.is_some_and(|text| {
        Decimal::fixed_hint(text, 18)
            .is_some_and(|point| point.on_fixed_grid(base, gap) && within_cap(point) && reads_as_stored(text))
    }) {
        return None;
    }

    let grid = FloatSteps::from_decimals(base, gap)?;
    let decimal = Decimal::shortest_f32(value)?;
    let near = grid.nearest(decimal)?;
    let point = [Some(near), near.checked_sub(1), near.checked_add(1)].into_iter().flatten().find_map(|k| {
        let point = grid.point(k)?;
        if point.digits.unsigned_abs() >= 1_000_000_000_000_000_000 || !within_cap(point) {
            return None;
        }
        let shown = point.fixed()?;
        reads_as_stored(shown.as_ref()).then_some(shown)
    })?;
    // On the same grid the candidate just passed the handler's nearest-or-neighbor
    // check (even its bits match). A different origin, step or scale needs its own check.
    let canonical = FloatSteps::from_decimals(base.canonical_f32(min)?, gap.canonical_f32(step)?)?;
    (canonical == grid || canonical.holds_decimal(value, decimal, || (f64::from(value) - f64::from(min)) / f64::from(step)))
        .then_some(point)
}

/// A float as the shortest decimal that reads back as it (what `Display` writes): `digits` times
/// ten to `exponent`. `None` for an infinity or NaN.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Decimal {
    digits: i128,
    exponent: i32,
}

const FIXED_UNITS: [f64; 13] = [1., 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12];

// A binary32 significand times 5^12 still fits exactly in binary64; the rest of 10^n
// is a power of two. Only accept an exact integer, so no rounding decision is made here.
fn exact_f32_point(value: f32, places: usize) -> Option<Decimal> {
    let scaled = f64::from(value) * FIXED_UNITS.get(places)?;
    let n = scaled as i32;
    (f64::from(n) == scaled).then_some(Decimal { digits: i128::from(n), exponent: -(places as i32) })
}

impl Decimal {
    fn shortest_f32(value: f32) -> Option<Self> {
        // The fixed shortcut below takes no digit past the twelfth decimal place.
        if value.abs() < 1e-12 {
            return Self::of(value);
        }
        let mut buf = zmij::Buffer::new();
        if let Some(d) = Self::fixed_hint(buf.format(value), 15) {
            // The two shortest-decimal writers break exact ties differently. At
            // these scales multiplication is exact, so a half unit is detectable.
            if (-12..0).contains(&d.exponent)
                && d.digits % 10 != 0
                && (f64::from(value) * FIXED_UNITS[(-d.exponent) as usize]).fract().abs() != 0.5
            {
                return Some(d);
            }
        }
        Self::of(value)
    }

    fn canonical_f32(self, value: f32) -> Option<Self> {
        // Adjacent decimals of at most six significant digits are at least one
        // part per million apart, even across a power of ten. A normal binary32
        // rounding interval is under 0.12 parts per million wide. With no
        // trailing zeroes, a candidate that rounds to value is its shortest decimal.
        // Both operands of the division are exact integers in binary32.
        const UNITS: [f32; 7] = [1.0, 10.0, 100.0, 1000.0, 10_000.0, 100_000.0, 1_000_000.0];
        if (-6..=0).contains(&self.exponent)
            && self.digits.unsigned_abs() < 1_000_000
            && self.digits % 10 != 0
            && self.digits as f32 / UNITS[(-self.exponent) as usize] == value
        {
            Some(self)
        } else {
            Self::of(value)
        }
    }

    fn fixed_hint(text: &str, limit: usize) -> Option<Self> {
        let w = super::number::written(text)?;
        let width = w.whole.len() + w.fraction.len();
        if w.exponent != 0 || width > limit {
            return None;
        }
        let mut bytes = w.whole.iter().chain(w.fraction);
        let digits = if width <= 18 {
            let n = bytes.fold(0i64, |n, &b| n * 10 + i64::from(b - b'0'));
            i128::from(if w.negative { -n } else { n })
        } else {
            // A formatted prefill can have more digits than its bounds. Accumulate negatively
            // so that i128::MIN itself fits, and refuse a coefficient outside the representation.
            let n = bytes.try_fold(0i128, |n, &b| n.checked_mul(10)?.checked_sub(i128::from(b - b'0')))?;
            if w.negative {
                n
            } else {
                n.checked_neg()?
            }
        };
        Some(Self { digits, exponent: -(w.fraction.len() as i32) })
    }

    fn fixed(self) -> Option<Buf> {
        // Callers bound the coefficient to 18 digits. Write it once and place the
        // decimal point, keeping the scale's zeroes even when the whole part is zero.
        let mut buf = [0; 20];
        let digits = crate::ascii::digits(u64::try_from(self.digits.unsigned_abs()).ok()?, &mut buf);
        let places = usize::try_from(self.exponent.checked_neg()?).ok()?;
        let whole = digits.len().saturating_sub(places);
        let sign = usize::from(self.digits < 0);
        let dot = sign + whole.max(1);
        let len = dot + usize::from(places != 0) + places;
        let mut out = Buf { bytes: [b'0'; 32], len };
        let text = out.bytes.get_mut(..len)?;
        if sign != 0 {
            text[0] = b'-';
        }
        text[sign..sign + whole].copy_from_slice(&digits[..whole]);
        if places != 0 {
            text[dot] = b'.';
            text[len - (digits.len() - whole)..].copy_from_slice(&digits[whole..]);
        }
        Some(out)
    }

    fn on_fixed_grid(self, min: Self, step: Self) -> bool {
        min.at(self.exponent).zip(step.at(self.exponent)).is_some_and(|(base, step)| {
            step > 0
                && base.unsigned_abs() < 1_000_000_000_000_000
                && step < 1_000_000_000_000_000
                && self.digits.checked_sub(base).is_some_and(|apart| apart >= 0 && apart % step == 0)
        })
    }

    fn at_most(self, other: Self) -> bool {
        let exp = self.exponent.min(other.exponent);
        self.at(exp).zip(other.at(exp)).is_some_and(|(left, right)| left <= right)
    }

    fn of(value: impl std::fmt::LowerExp) -> Option<Self> {
        use std::fmt::Write;
        // `{:e}` is the shortest decimal in one form, `-4.915205e3`, which fits 32 bytes for an f64.
        let mut text = Buf { bytes: [0; 32], len: 0 };
        write!(text, "{value:e}").ok()?;
        let text = std::str::from_utf8(&text.bytes[..text.len]).ok()?;
        let (mantissa, exponent) = text.split_once('e')?;
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let negative = whole.starts_with('-');
        let whole = whole.trim_start_matches('-');
        let mut digits: i128 = 0;
        for b in whole.bytes().chain(fraction.bytes()) {
            if !b.is_ascii_digit() {
                return None; // `inf`, `NaN`
            }
            digits = digits.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
        }
        let exponent = exponent.parse::<i32>().ok()?.checked_sub(i32::try_from(fraction.len()).ok()?)?;
        Some(Decimal { digits: if negative { -digits } else { digits }, exponent })
    }

    /// The digits at a smaller `exponent`: `None` past an `i128`.
    fn at(self, exponent: i32) -> Option<i128> {
        if self.digits == 0 {
            return Some(0);
        }
        let shift = u32::try_from(self.exponent - exponent).ok()?;
        self.digits.checked_mul(10i128.checked_pow(shift)?)
    }
}

/// The canonical origin and spacing lined up once, in units of `10^exponent`.
#[derive(PartialEq)]
struct FloatSteps {
    base: i128,
    step: i128,
    exponent: i32,
}

impl FloatSteps {
    fn new(from: impl std::fmt::LowerExp, step: impl std::fmt::LowerExp) -> Option<Self> {
        Self::from_decimals(Decimal::of(from)?, Decimal::of(step)?)
    }

    fn from_decimals(from: Decimal, step: Decimal) -> Option<Self> {
        let exponent = from.exponent.min(step.exponent);
        Some(Self { base: from.at(exponent)?, step: step.at(exponent)?, exponent })
    }

    fn point(&self, steps: i128) -> Option<Decimal> {
        if steps < 0 {
            return None;
        }
        Some(Decimal { digits: self.base.checked_add(self.step.checked_mul(steps)?)?, exponent: self.exponent })
    }

    fn nearest(&self, value: Decimal) -> Option<i128> {
        let exponent = self.exponent.min(value.exponent);
        let scale = 10_i128.checked_pow((self.exponent - exponent) as u32)?;
        let apart = value.at(exponent)?.checked_sub(self.base.checked_mul(scale)?)?;
        let step = self.step.checked_mul(scale)?;
        let (whole, left) = (apart.div_euclid(step), apart.rem_euclid(step));
        Some(if left >= step - left { whole + 1 } else { whole })
    }

    fn holds<T: std::fmt::LowerExp + std::str::FromStr + PartialEq + Copy>(
        &self,
        value: T,
        estimate: impl FnOnce() -> f64,
    ) -> bool {
        Decimal::of(value).is_some_and(|decimal| self.holds_decimal(value, decimal, estimate))
    }

    fn holds_decimal<T: std::str::FromStr + PartialEq + Copy>(
        &self,
        value: T,
        decimal: Decimal,
        estimate: impl FnOnce() -> f64,
    ) -> bool {
        let near = match self.nearest(decimal) {
            Some(near) => near,
            None => {
                let near = estimate().round();
                if near.is_nan() || near.abs() >= 1e30 {
                    return false;
                }
                near as i128
            }
        };
        // The same three steps, each written as a decimal and read back as the declared type.
        // Try the nearest first: when it already reads as the value, the neighbors are irrelevant.
        [near, near - 1, near + 1].into_iter().any(|k| {
            use std::fmt::Write;
            let mut text = Buf { bytes: [0; 64], len: 0 };
            let digits = (k >= 0).then(|| self.step.checked_mul(k).and_then(|delta| self.base.checked_add(delta))).flatten();
            digits.is_some_and(|digits| {
                write!(text, "{digits}e{}", self.exponent).is_ok()
                    && std::str::from_utf8(&text.bytes[..text.len]).ok().and_then(|t| t.parse::<T>().ok()) == Some(value)
            })
        })
    }
}

/// A stack buffer a check writes its decimals into, so it allocates nothing.
struct Buf<const N: usize = 32> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> AsRef<str> for Buf<N> {
    fn as_ref(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("fmt::Write appends complete strings")
    }
}

impl<const N: usize> std::fmt::Write for Buf<N> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        self.bytes.get_mut(self.len..end).ok_or(std::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::Entry;

    #[test]
    fn a_grid_point_at_the_inclusive_f32_max_submits_in_raw_and_widget_inputs() {
        use crate::prelude::*;
        for (min, cap, step, point, next) in [
            (0.25_f32, 1_000_000.44_f32, 0.1, "1000000.45", "1000000.55"),
            (-1_010_000.25, -1_000_000.56, 0.1, "-1000000.55", "-1000000.45"),
        ] {
            let bounds = Bounds::new(min, cap).step(step);
            assert_eq!(bounds.read(&Entry::typed(point)), Some(cap));
            assert_eq!(bounds.read(&Entry::typed(next)), None);
            let entry = Entry::from(cap);
            let entry = &entry;
            let raw = html! { <input type="number" value={bounds.input_value(entry)} {..bounds}> }.to_html();
            let widget = html! { <input type="number" {..bounds.number_field_attrs(entry)}> }.to_html();
            for view in [raw, widget] {
                assert!(view.contains(&format!(r#" max="{point}""#)), "{view}");
                assert!(view.contains(&format!(r#" value="{point}""#)), "{view}");
            }
        }
    }

    #[test]
    fn an_existing_lower_grid_point_wins_and_a_halfway_point_for_the_next_float_is_refused() {
        let cap = 1_000_000.44_f32;
        let original = Bounds::new(0.015_f32, cap).step(0.05);
        for point in ["1000000.415", "1000000.465"] {
            assert_eq!(original.read(&Entry::typed(point)), Some(cap));
        }
        assert!(adjusted_f32_max(cap, original.min, original.step).is_none());
        let tie = Bounds::new(0.21875_f32, cap).step(0.25);
        assert_eq!(Entry::<f32>::typed("1000000.46875").value(), Some(cap.next_up()));
        assert_eq!(tie.read(&Entry::typed("1000000.46875")), None);
        assert!(adjusted_f32_max(cap, tie.min, tie.step).is_none());
        let even = cap.next_up();
        let legal_tie = Bounds::new(0.03125_f32, even).step(0.25);
        assert_eq!(legal_tie.read(&Entry::typed("1000000.53125")), Some(even));
        assert_eq!(adjusted_f32_max(even, legal_tie.min, legal_tie.step).unwrap().as_ref(), "1000000.53125");
    }

    #[test]
    fn grid_thousandths_recovers_every_short_operand_and_refuses_adjacent_floats() {
        for n in -999_999..=999_999 {
            let v = (n as f32) / 1000.0;
            assert_eq!(grid_thousandths(v), Some(n));
            assert_eq!(grid_thousandths(v.next_down()), None);
            assert_eq!(grid_thousandths(v.next_up()), None);
        }
        for v in [-1000.0, 1000.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
            assert_eq!(grid_thousandths(v), None);
        }
    }

    #[test]
    fn a_lower_midpoint_that_rounds_away_cannot_hide_the_usable_upper_step() {
        let max = 8_388_609.0_f32;
        assert_eq!("8388608.5".parse::<f32>().unwrap(), max.next_down());
        assert_eq!("8388609.25".parse::<f32>().unwrap(), max);
        assert_eq!(adjusted_f32_max(max, 0.25, 0.75).unwrap().as_ref(), "8388609.25");
    }

    #[test]
    fn the_thousandth_shortcut_agrees_with_the_decimal_grid() {
        for cap in [-16_777_216.0_f32, -1024.0, -999.999, -0.001, 0.0, 0.3, 99.999, 999.0, 1000.0, 1024.0, 2e6, 16_777_216.0] {
            for max in [cap.next_down(), cap, cap.next_up()] {
                for min in [-1024.0_f32, -998.001, -0.025, 0.0, 0.025, 1e-12] {
                    for step in [0.001_f32, 0.05, 0.12, 0.125, 0.25, 1.0, 2.5, 1000.0] {
                        if min < max {
                            let fast = adjusted_f32_max(max, min, step);
                            let decimal = adjacent_f32_max(max, min, step);
                            assert_eq!(
                                fast.as_ref().map(AsRef::as_ref),
                                decimal.as_ref().map(AsRef::as_ref),
                                "{max}, {min}, {step}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn shortest_fixed_f32_matches_lowerexp_including_ties_and_exponent_boundaries() {
        let check = |v| assert_eq!(Decimal::shortest_f32(v), Decimal::of(v), "{v:?}");
        let tie = 312_985.0_f32 + 0.125;
        for v in [0.0_f32, -0.0, tie, -tie, 1_000_000.0 + 0.125, f32::MIN_POSITIVE, f32::MAX, f32::INFINITY, f32::NAN] {
            check(v);
            check(v.next_up());
            check(v.next_down());
        }
        let mut bits = 1_u32;
        for _ in 0..100_000 {
            bits = bits.wrapping_mul(1664525).wrapping_add(1013904223);
            check(f32::from_bits(bits));
        }
    }

    #[test]
    fn a_fixed_point_shortcut_only_accepts_the_exact_formatted_coefficient() {
        let eighth = 1_000_000.0_f32 + 0.125;
        for value in [eighth, -0.25, -0.0, 2_147_483_520.0, -2_147_483_648.0] {
            for places in 0..=12 {
                if let Some(point) = exact_f32_point(value, places) {
                    assert_eq!(Some(point), Decimal::fixed_hint(&format!("{value:.places$}"), 18));
                }
            }
        }
        assert_eq!(exact_f32_point(eighth, 3), Some(Decimal { digits: 1_000_000_125, exponent: -3 }));
        assert_eq!(exact_f32_point(0.1, 1), None);
        assert_eq!(exact_f32_point(2_147_483_648.0, 0), None);
        assert_eq!(exact_f32_point(-0.125, 13), None);
    }

    #[test]
    fn integer_input_hints_end_on_the_typed_grid_without_clipping_a_float() {
        let integer = Bounds::new(0_i32, 33_554_432).step(3);
        let float = Bounds::new(0_f32, 33_554_432.0).step(3.0);
        let mut a = String::new();
        let mut b = String::new();
        integer.render_attrs(&mut a);
        float.render_attrs(&mut b);
        assert_eq!(a, r#" min="0" max="33554430" step="3""#);
        assert_eq!(b, r#" min="0" max="33554433" step="3""#);
        let mut widget = String::new();
        integer.number_field_attrs(&Entry::default()).render_attrs(&mut widget);
        assert_eq!(widget, a);
        widget.clear();
        float.number_field_attrs(&Entry::default()).render_attrs(&mut widget);
        assert_eq!(widget, b);
        assert_eq!(integer.max(), 33_554_432);
        assert_eq!(integer.read(&Entry::typed("33554432")), None);
        assert_eq!(integer.read(&Entry::typed("33554430")), Some(33_554_430));
        assert_eq!(float.read(&Entry::typed("33554432")), Some(33_554_432.0));
        assert_eq!(float.read(&Entry::typed("33554433")), Some(33_554_432.0));
        assert_eq!(float.read(&Entry::typed("33554436")), None);
        assert_eq!(i128::MAX.native_max(i128::MIN, 2), i128::MAX - 1);
        assert_eq!(u128::MAX.native_max(0, u128::MAX), u128::MAX);
        assert_eq!((-1_i32).native_max(-10, 4), -2);
        assert_eq!(5_i32.native_max(3, 9), 3);
        assert_eq!(5_i32.native_max(3, 0), 5);
        assert_eq!(5_i32.native_max(3, -1), 5);
        assert_eq!(3_i32.native_max(4, 3), 3);
    }

    #[test]
    fn whole_numbers_hold_from_min_to_max_on_a_step() {
        let copies = Bounds::new(0u32, 3);
        assert!((0..=3).all(|n| copies.holds(n)));
        assert!(!copies.holds(4));
        let fives = Bounds::new(10u32, 50).step(5);
        assert!(fives.holds(10) && fives.holds(45) && fives.holds(50));
        assert!(!fives.holds(12) && !fives.holds(5) && !fives.holds(55));
    }

    #[test]
    fn signed_bounds_across_the_whole_type_do_not_overflow() {
        let all = Bounds::new(i64::MIN, i64::MAX);
        assert!(all.holds(i64::MIN) && all.holds(0) && all.holds(i64::MAX));
        assert!(Bounds::new(i8::MIN, i8::MAX).step(2).holds(126) && !Bounds::new(i8::MIN, i8::MAX).step(2).holds(127));
        assert!(Bounds::new(-10i32, 10).step(5).holds(-5) && !Bounds::new(-10i32, 10).step(5).holds(-4));
    }

    #[test]
    fn a_min_above_max_holds_nothing() {
        assert!(!Bounds::new(5u32, 1).holds(3));
        assert!(!Bounds::new(1.0, 0.0).holds(0.5));
    }

    #[test]
    fn a_step_not_above_zero_holds_nothing() {
        assert!(!Bounds::new(0u32, 10).step(0).holds(5));
        assert!(!Bounds::new(-10i32, 10).step(-1).holds(5));
        assert!(!Bounds::new(0.0, 10.0).step(-1.0).holds(5.0));
        assert!(!Bounds::new(0.0, 10.0).step(0.0).holds(5.0));
        assert!(!Bounds::new(0.0, 10.0).step(f64::NAN).holds(5.0));
    }

    #[test]
    fn decimals_hold_on_their_step_despite_binary_rounding() {
        let cents = Bounds::new(0.0, 10_000.0).step(0.01);
        assert!(cents.holds(0.3) && cents.holds(19.99) && cents.holds(10_000.0));
        assert!(!cents.holds(0.005) && !cents.holds(10_000.01) && !cents.holds(-0.01));
        assert!(!cents.holds(f64::NAN) && !cents.holds(f64::INFINITY));
        let big = Bounds::new(0.0, 1e15).step(0.01);
        assert!(big.holds(9_999_999.99) && !big.holds(9_999_999.995));
        assert!(big.holds(3_000_000_000_000.01) && !big.holds(3_000_000_000_000.005));
        let tenths = Bounds::new(0.1f32, 5.0).step(0.1);
        assert!(tenths.holds(0.3) && tenths.holds(5.0) && !tenths.holds(0.25));
        let offset = Bounds::new(-1000.5, 1000.0).step(0.25);
        assert!(offset.holds(-1000.25) && offset.holds(999.5) && !offset.holds(999.6));
    }

    #[test]
    fn half_a_step_is_refused_at_any_size() {
        // An f32's half cents and half units, which a tolerance in binary let through.
        let cents = Bounds::new(0.0f32, 10_000.0).step(0.01);
        assert!(!cents.holds(4915.205) && !cents.holds(6000.005) && !cents.holds(7777.777));
        assert!(cents.holds(4915.2) && cents.holds(9999.99));
        let units = Bounds::new(0.0f32, 1e7).step(1.0);
        assert!(!units.holds(524_288.5) && units.holds(524_288.0));
        let wide = Bounds::new(0.0f64, 1e300).step(1.0);
        assert!(!wide.holds(283_000_000_000_000.5) && wide.holds(283_000_000_000_000.0));
    }

    #[test]
    fn every_cent_reads_as_on_its_step() {
        let cents = Bounds::new(0.0, 100_000.0).step(0.01);
        assert!((0..=10_000_000u32).step_by(7).all(|n| cents.holds(f64::from(n) / 100.0)));
        let from = Bounds::new(12.34, 1e6).step(0.05);
        assert!((0..200_000u32).all(|n| from.holds(format!("{:.2}", 12.34 + f64::from(n) * 0.05).parse().unwrap())));
    }

    #[test]
    fn a_step_the_float_holds_only_rounded_is_on_its_step() {
        // On-step entries whose float has more digits than its shortest decimal shows, read from
        // text as a form sends them.
        let typed32 = |t: &str| t.parse::<f32>().unwrap();
        let typed64 = |t: &str| t.parse::<f64>().unwrap();
        let quarters = Bounds::new(0.0f32, 2e7).step(0.25);
        assert!(["1234567.25", "1234567.75", "2000000.25", "1048589.25"].into_iter().all(|t| quarters.holds(typed32(t))));
        assert!(!quarters.holds(typed32("1048589.125")));
        assert!((4_194_000..4_195_000u32).all(|n| quarters.holds(typed32(&format!("{n}.25")))));
        assert!(Bounds::new(0.0, 1e16).step(0.25).holds(typed64("600000000000000.25")));
        assert!(Bounds::new(0.0, 1e16).step(0.125).holds(typed64("300000000000000.125")));
        // Past the digits a float keeps, where the nearest step must be found exactly.
        assert!(Bounds::new(0.0f32, 1e7).step(0.01).holds(typed32("335545.10")));
        assert!(Bounds::new(0.0f32, 1e8).step(0.1).holds(typed32("3355538.3")));
        assert!(Bounds::new(0.0, 1e18).step(0.01).holds(typed64("360429999991940.11")));
        assert!(Bounds::new(0.0, 1e18).step(0.1).holds(typed64("1801999999999489.4")));
    }

    #[test]
    fn digits_too_many_to_line_up_are_refused() {
        // Exact while the digits fit 38 side by side, so 1e31 in steps of 1 is on a step.
        assert!(Bounds::new(0.0, f64::MAX).holds(1e31));
        assert!(!Bounds::new(0.0, f64::MAX).step(1e-9).holds(1e30));
        assert!(!Bounds::new(0.0, f64::MAX).holds(1e300));
        assert!(!Bounds::new(f64::MIN, f64::MAX).holds(f64::INFINITY));
        assert!(!Bounds::new(0.0, 1.0).step(0.1).holds(f64::NAN));
        assert!(Bounds::new(0.0, 1.0).step(5e-324).holds(5e-324));
    }

    #[test]
    fn any_step_holds_every_finite_number_in_range() {
        let ratio = Bounds::<f64>::any_step(0.0, 1.0);
        assert!(ratio.holds(0.0) && ratio.holds(0.375) && ratio.holds(1.0 / 3.0) && ratio.holds(1.0));
        assert!(!ratio.holds(-0.000_001) && !ratio.holds(1.000_000_1));
        assert!(!ratio.holds(f64::NAN) && !ratio.holds(f64::INFINITY) && !ratio.holds(f64::NEG_INFINITY));
        let open = Bounds::<f64>::any_step(f64::MIN, f64::MAX);
        assert!(open.holds(f64::MAX) && open.holds(f64::MIN) && !open.holds(f64::INFINITY) && !open.holds(f64::NEG_INFINITY));
        assert!(ratio.is_any_step());
        assert!(!Bounds::new(0.0, 1.0).step(0.25).is_any_step());
    }

    #[test]
    fn an_exclusive_end_refuses_the_end_and_holds_the_next_number() {
        let above = Bounds::<f64>::any_step(0.0, 10.0).exclusive_min();
        assert!(!above.holds(0.0) && !above.holds(-0.0));
        // The smallest f64 above zero reads from a form and holds.
        let least = super::super::Entry::<f64>::typed("5e-324");
        assert_eq!(least.value(), Some(5e-324));
        assert_eq!(above.read(&least), Some(5e-324));
        assert!(above.holds(10.0));
        let one = Bounds::<f64>::any_step(1.0, 2.0).exclusive_min().exclusive_max();
        assert!(!one.holds(1.0) && one.holds(1.0f64.next_up()) && one.holds(2.0f64.next_down()) && !one.holds(2.0));
        assert!(!one.holds(f64::NAN) && !one.holds(f64::INFINITY));
        let below = Bounds::<f32>::any_step(0.0, 1.0).exclusive_max();
        assert!(below.holds(0.0) && below.holds(1.0f32.next_down()) && !below.holds(1.0));
        // One remaining representable number is a valid range, including either signed zero.
        const ZERO: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(-5e-324, 0.0);
        assert!(ZERO.holds(-0.0) && ZERO.holds(0.0));
        const ONLY: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.0, 5e-324).exclusive_min();
        assert!(!ONLY.holds(0.0) && ONLY.holds(5e-324));
    }

    #[test]
    fn a_number_that_reads_as_the_excluded_end_is_refused() {
        // 1e-50 is above 0, and the browser's double says so, but it reads as 0 in an f32.
        let above = Bounds::<f32>::any_step(0.0, 1.0).exclusive_min();
        let tiny = super::super::Entry::<f32>::typed("1e-50");
        assert_eq!(tiny.value(), Some(0.0));
        assert_eq!(above.read(&tiny), None);
        assert_eq!(above.read(&super::super::Entry::typed("1e-45")), Some(1e-45));
        // A value that is no number, or not finite, does not read.
        assert_eq!(above.read(&super::super::Entry::typed("NaN")), None);
        assert_eq!(above.read(&super::super::Entry::typed("inf")), None);
        assert_eq!(above.read(&super::super::Entry::typed("1e39")), None);
    }

    #[test]
    fn the_spread_writes_min_max_and_step() {
        let mut out = String::new();
        Bounds::new(0.0, 10_000.0).step(0.01).render_attrs(&mut out);
        assert_eq!(out, r#" min="0" max="10000" step="0.01""#);
        out.clear();
        Bounds::new(-5i32, 5).render_attrs(&mut out);
        assert_eq!(out, r#" min="-5" max="5" step="1""#);
        out.clear();
        Bounds::<f64>::any_step(0.0, 1.0).render_attrs(&mut out);
        assert_eq!(out, r#" min="0" max="1" step="any""#);
    }

    #[test]
    fn exclusive_f64_ends_keep_the_inclusive_hints() {
        use super::super::Entry;

        let bounds = Bounds::<f64>::any_step(-0.001, 0.001).exclusive_min().exclusive_max();
        let mut out = String::new();
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" min="-0.001" max="0.001" step="any""#);
        assert_eq!(bounds.read(&Entry::typed("-0.001")), None);
        assert_eq!(bounds.read(&Entry::typed("0.001")), None);
        assert_eq!(bounds.read(&Entry::typed("-0.0009999999999999998")), Some((-0.001f64).next_up()));
        assert_eq!(bounds.read(&Entry::typed("0.0009999999999999998")), Some(0.001f64.next_down()));
    }

    #[test]
    fn a_precise_exclusive_end_keeps_its_exact_hint() {
        // docs/design.md#choice-exclusive-ends: Chromium and WebKit can block
        // the fixed spelling of the next float, but we keep the unshifted native hint.
        let min = 0.0010000000000000002_f64;
        let bounds = Bounds::<f64>::any_step(min, 1.0).exclusive_min();
        let mut out = String::new();
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" min="1.0000000000000002e-3" max="1" step="any""#);
        assert_eq!(bounds.read(&Entry::typed("0.0010000000000000005")), Some(min.next_up()));
    }

    #[test]
    fn exclusive_f32_ends_keep_the_inclusive_hints() {
        use super::super::Entry;

        let bounds = Bounds::<f32>::any_step(-1.0, 1.0).exclusive_min().exclusive_max();
        let mut out = String::new();
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" min="-1" max="1" step="any""#);
        assert_eq!(bounds.read(&Entry::typed("-1")), None);
        assert_eq!(bounds.read(&Entry::typed("1")), None);
        assert_eq!(bounds.read(&Entry::typed("-0.9999999701976776123046874")), Some((-1.0f32).next_up()));
        assert_eq!(bounds.read(&Entry::typed("0.9999999701976776123046874")), Some(1.0f32.next_down()));
    }

    #[test]
    fn inclusive_any_step_ends_can_span_the_whole_finite_type() {
        const ALL: Bounds<f32, AnyStep> = Bounds::<f32>::any_step(f32::MIN, f32::MAX);
        let mut out = String::new();
        ALL.render_attrs(&mut out);
        assert_eq!(out, r#" min="-3.4028235e38" max="3.4028235e38" step="any""#);
        assert!(ALL.holds(f32::MIN) && ALL.holds(f32::MAX));
    }

    #[test]
    fn tiny_and_extreme_exclusive_ends_render_in_exponent_form() {
        const TINY: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(-1e-20, 1e-20).exclusive_min().exclusive_max();
        const WIDE: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(f64::MIN, f64::MAX).exclusive_min().exclusive_max();
        let mut out = String::new();
        TINY.render_attrs(&mut out);
        assert_eq!(out, r#" min="-1e-20" max="1e-20" step="any""#);
        out.clear();
        WIDE.render_attrs(&mut out);
        assert_eq!(out, r#" min="-1.7976931348623157e308" max="1.7976931348623157e308" step="any""#);
    }

    #[test]
    fn a_native_value_escapes_typed_text_and_omits_unset_values() {
        let bounds = Bounds::<f64>::any_step(0.0, 100.0).exclusive_min();
        let mut out = String::new();
        bounds.input_value(&Entry::default()).write_attr(" value", &mut out);
        assert!(out.is_empty());
        bounds.input_value(&Entry::typed("0.00000000000000000001")).write_attr(" value", &mut out);
        bounds.input_value(&Entry::typed("\"<&")).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="0.00000000000000000001" value="&quot;&lt;&amp;""#);
    }

    #[test]
    fn widget_value_matches_the_standalone_value_before_the_bound_attributes() {
        let bounds = Bounds::new(0.25f64, 10.0).step(0.5);
        let mut hints = String::new();
        bounds.number_field_attrs(&Entry::default()).render_attrs(&mut hints);
        assert!(hints.starts_with(" min=") && !hints.contains(" data-step-end="));
        for entry in [Entry::default(), Entry::typed(""), Entry::typed("\"<&"), Entry::from(0.75)] {
            let mut expected = String::from("<input");
            bounds.input_value(&entry).write_attr(" value", &mut expected);
            expected.push_str(&hints);
            let mut widget = String::from("<input");
            bounds.number_field_attrs(&entry).render_attrs(&mut widget);
            assert_eq!(widget, expected);
        }
    }

    #[test]
    fn a_finer_minimum_prefills_ordinary_values_that_the_handler_accepts() {
        let draw = |bounds: Bounds<f64>, value| {
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            out
        };
        for (min, step, value, expected) in [(0.5, 1.0, 1.5, "1.5"), (0.25, 0.5, 0.75, "0.75"), (-0.75, 1.0, -0.75, "-0.75")] {
            let bounds = Bounds::new(min, 10.0).step(step);
            assert_eq!(draw(bounds, value), format!(r#" value="{expected}""#));
            assert_eq!(bounds.read(&Entry::typed(expected)), Some(value));
        }

        let bounds = Bounds::new(1.0000000000000004, 1.0000000000000009).step(3e-18);
        assert_eq!(draw(bounds, bounds.max()), r#" value="1.000000000000000888""#);
        assert_eq!(bounds.read(&Entry::typed("1.000000000000000888")), Some(bounds.max()));
        assert_eq!(draw(Bounds::new(1e-16, 10.0).step(0.1), 1.0), r#" value="1.0""#);
        assert_eq!(draw(Bounds::new(-1.0, 1.0).step(0.5), -0.0), r#" value="-0.0""#);
        // Native tolerance can admit the literal cap, but the old End spelling
        // is the one the handler reads as an actual step.
        let bounds = Bounds::new(0.0, 0.30000000000000004).step(0.1);
        assert_eq!(bounds.read(&Entry::typed("0.30000000000000004")), None);
        assert_eq!(bounds.read(&Entry::typed("0.3")), Some(0.3));
    }

    #[test]
    fn large_exact_fractional_steps_render_as_the_value_the_handler_accepts() {
        for (minimum, value, expected) in [
            (0.25_f64, 9_999_999_999_999.25, "9999999999999.25"),
            (0.25, 10_000_000_000_000.25, "10000000000000.25"),
            (0.0625, 100_000_000_000_000.0 + 0.0625, "100000000000000.0625"),
        ] {
            let bounds = Bounds::new(minimum, 200_000_000_000_000.0);
            let entry = Entry::from(value);
            assert_eq!(bounds.read(&Entry::typed(expected)), Some(value));
            let mut widget = String::new();
            bounds.number_field_attrs(&entry).render_attrs(&mut widget);
            assert!(widget.starts_with(&format!(" value=\"{expected}\" ")), "{widget}");
            let mut attr = String::new();
            bounds.input_value(&entry).write_attr(" value", &mut attr);
            assert_eq!(attr, format!(" value=\"{expected}\""));
            assert_eq!(bounds.read(&Entry::typed(expected.split_once('.').unwrap().0)), None);
        }
    }

    fn assert_f32_prefill(bounds: Bounds<f32>, value: f32, expected: &str) {
        assert_f32_prefill_and_max(bounds, value, expected, &bounds.max().to_string());
    }

    fn assert_f32_prefill_and_max(bounds: Bounds<f32>, value: f32, expected: &str, max: &str) {
        let entry = Entry::from(value);
        let attr = bounds.input_value(&entry);
        let html = crate::html! { <input type="number" value={attr} {..bounds}> }.to_html();
        let drawn = html.strip_prefix(r#"<input type="number" value=""#).unwrap().split_once('"').unwrap().0;
        assert_eq!(drawn, expected);
        assert!(bounds.holds(value));
        assert_eq!(bounds.read(&Entry::typed(drawn)).map(f32::to_bits), Some(value.to_bits()));

        let mut widget = String::new();
        bounds.number_field_attrs(&entry).render_attrs(&mut widget);
        assert!(widget.starts_with(&format!(
            r#" value="{drawn}" min="{}" max="{}" step="{}""#,
            bounds.min(),
            max,
            bounds.step_size()
        )));
    }

    #[test]
    fn f32_prefills_use_the_drawn_decimal_grid_even_when_fixed_rounding_misses() {
        assert_f32_prefill(Bounds::new(2e-14, 20.0).step(1e-13), 10.0_f32.next_up(), "10.00000095367432");
        assert_f32_prefill(Bounds::new(0.25, 2e6), 1_234_567.0 + 0.25, "1234567.25");
        assert_f32_prefill(Bounds::new(0.025, 2e6).step(0.12), 1_000_000.0 + 0.125, "1000000.105");
    }

    #[test]
    fn f32_prefills_recover_unrepresentable_steps_at_zero_and_fractional_minima() {
        assert_f32_prefill(Bounds::new(0.0, 1e6).step(0.05), 335_545.1, "335545.10");
        assert_f32_prefill(Bounds::new(0.35, 2e6), 1_234_567.0 + 0.375, "1234567.35");
    }

    #[test]
    fn f32_prefills_recover_a_grid_point_with_a_finer_minimum() {
        assert_f32_prefill_and_max(Bounds::new(1e-12, 20.0).step(0.01), 0.3, "0.300000000001", "20.000000000001");
        // Outside the bounded fixed-decimal repair, retain the original spelling.
        assert_f32_prefill_and_max(Bounds::new(1e-16, 10.0).step(0.1), 1.0, "1.0", "10.0000000000000001");
    }

    #[test]
    fn f32_prefills_use_only_grid_points_inside_the_drawn_bounds() {
        let bounds = Bounds::new(0.5, 10_000_000.0);
        for (value, expected) in [(bounds.min(), "0.5"), (bounds.max() - 2.0, "9999998.5"), (bounds.max(), "9999999.5")] {
            assert_f32_prefill(bounds, value, expected);
        }
        // The sole grid point that reads as this cap serves as both value and native maximum.
        assert_f32_prefill_and_max(Bounds::new(1e-12, 0.3).step(0.01), 0.3, "0.300000000001", "0.300000000001");
    }

    #[test]
    fn f32_prefills_choose_from_the_shortest_decimal_then_check_the_native_cap() {
        let value = 312_985.0_f32 + 0.125;
        assert_f32_prefill(Bounds::new(0.017, 1e6).step(0.02), value, "312985.137");
        assert_f32_prefill(Bounds::new(0.017, value).step(0.02), value, "312985.117");
        // Aligning a subnormal's decimal with the native step would overflow i128.
        let bounds = Bounds::new(-0.25, 1.0).step(0.5);
        let entry = Entry::from(f32::from_bits(1));
        let mut out = String::new();
        bounds.input_value(&entry).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="0.0""#);
    }

    #[test]
    fn a_native_prefill_witness_alone_cannot_admit_a_value_on_a_different_handler_grid() {
        let value = 1_000_000.0_f32 + 0.125;
        let shown = |min, step| value.shown_from(min, 2e6, step, Some(["0.025", "0.12"]));
        assert_eq!(shown(0.025, 0.12), "1000000.105");
        assert_eq!(shown(0.025, 1.0), "1000000.12");
        assert_eq!(shown(0.1, 0.12), "1000000.12");
        assert_eq!(shown(0.5, 0.12), "1000000.105");
    }

    #[test]
    fn deferring_a_coarse_prefill_preserves_the_unrepairable_and_padded_cases() {
        let no_point = Bounds::new(0.001_f32, 10.0).step(1.0);
        let mut attr = String::new();
        no_point.input_value(&Entry::from(2.5)).write_attr(" value", &mut attr);
        assert_eq!(attr, r#" value="2""#);
        assert!(!no_point.holds(2.5));

        let value = 1_000_000.0_f32 + 0.125;
        let padded = value.shown_from(0.5, 2e6, 0.01, Some(["0.5000", "0.01"]));
        assert_eq!(padded, "1000000.1000");
        assert_eq!(padded.parse::<f32>().unwrap().to_bits(), value.to_bits());
    }

    #[test]
    fn endpoint_bounds_match_the_input_even_at_shortest_decimal_ties() {
        let mut actual = String::new();
        let mut check = |v: f32| {
            actual.clear();
            render_f32_bound(v, &mut actual);
            assert_eq!(actual, v.to_string(), "{:08x}", v.to_bits());
            let bounds = Bounds::new(-v, v).step(v);
            actual.clear();
            bounds.number_field_attrs(&Entry::default()).render_attrs(&mut actual);
            let mut native = String::new();
            bounds.render_attrs(&mut native);
            assert_eq!(actual, native, "{:08x}", v.to_bits());
        };
        for v in [0.0, 0.025, 0.12, 312_985.0 + 0.125, 1_000_000.0, 16_777_215.0, 16_777_216.0, f32::INFINITY, f32::NAN] {
            check(v);
            check(-v);
        }
        for power in 0..=254 {
            for fraction in [0, 1, 0x12_3456, 0x40_0000, 0x7f_ffff] {
                let v = f32::from_bits(power << 23 | fraction);
                check(v);
                check(-v);
            }
        }
    }

    #[test]
    fn a_fixed_hint_keeps_all_eighteen_digits_and_respects_a_smaller_limit() {
        for (text, sign) in [("99999999999999999.9", 1), ("-99999999999999999.9", -1)] {
            assert_eq!(Decimal::fixed_hint(text, 18), Some(Decimal { digits: sign * 999_999_999_999_999_999, exponent: -1 }));
            assert_eq!(Decimal::fixed_hint(text, 15), None);
        }
        assert_eq!(Decimal::fixed_hint("9999999999999999999", 18), None);
        for n in [i128::MIN, i128::MAX] {
            assert_eq!(Decimal::fixed_hint(&n.to_string(), usize::MAX), Some(Decimal { digits: n, exponent: 0 }));
        }
        assert_eq!(Decimal::fixed_hint("170141183460469231731687303715884105728", usize::MAX), None);
        assert_eq!(Decimal::fixed_hint("-170141183460469231731687303715884105729", usize::MAX), None);
    }

    #[test]
    fn a_fixed_grid_point_keeps_its_sign_digits_and_scale() {
        for power in 0..18 {
            let ten = 10_i128.pow(power);
            for digits in [ten - 1, ten, ten + 1, 999_999_999_999_999_999] {
                for digits in [digits, -digits] {
                    for places in 0..=18usize {
                        let point = Decimal { digits, exponent: -(places as i32) };
                        let unit = 10_u128.pow(places as u32);
                        let n = digits.unsigned_abs();
                        let sign = if digits < 0 { "-" } else { "" };
                        let expected =
                            if places == 0 { digits.to_string() } else { format!("{sign}{}.{:0places$}", n / unit, n % unit) };
                        assert_eq!(point.fixed().unwrap().as_ref(), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn a_short_grid_operand_is_reused_only_as_the_typed_floats_canonical_decimal() {
        for exponent in -8..=1 {
            for d in [0_i128, 1, 9, 10, 11, 25, 99_999, 100_000, 999_999, 1_000_000, 1_000_001, 16_777_217] {
                for digits in [d, -d] {
                    let candidate = Decimal { digits, exponent };
                    let read: f32 = format!("{digits}e{exponent}").parse().unwrap();
                    for typed in [read, read.next_up(), read.next_down(), -read] {
                        assert_eq!(candidate.canonical_f32(typed), Decimal::of(typed), "{candidate:?}, {typed:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn fixed_f32_render_hints_name_the_same_decimal_as_the_handler() {
        let check = |v: f32| {
            let hint = Decimal::fixed_hint(&v.to_html(), 18)?;
            let canonical = Decimal::of(v).unwrap();
            let unit = hint.exponent.min(canonical.exponent);
            assert_eq!(hint.at(unit).unwrap(), canonical.at(unit).unwrap(), "{v:?}");
            Some(())
        };
        for v in [-0.0, 0.0, 0.025, 0.12, -120.0, 2e6, 1_000_000.0 + 0.125, 16_777_216.0] {
            assert!(check(v).is_some());
        }
        for exp in 0..=254 {
            for significand in [0, 1, 0x13_579a, 0x40_0000, 0x7f_fffe, 0x7f_ffff] {
                let v = f32::from_bits(exp << 23 | significand);
                let _ = (check(v), check(-v));
            }
        }
    }

    #[test]
    fn the_last_or_next_decimal_point_witnesses_whether_an_f32_cap_holds() {
        for (min, cap, step, last, next, lower, upper) in [
            (0.001_f32, 2_000_000_f32, 0.01, "1999999.991", "2000000.001", true, true),
            (0.001, 2_000_000.0, 0.08, "1999999.921", "2000000.001", false, true),
            (0.001, 2_000_000.0, 0.15, "1999999.951", "2000000.101", true, false),
            (0.001, 2_000_000.0, 0.75, "1999999.501", "2000000.251", false, false),
            // At this power of two the closer point (0.071 below) rounds away,
            // while the farther point (0.109 above) reads as the cap.
            (0.009, 2_097_152.0, 0.18, "2097151.929", "2097152.109", false, true),
        ] {
            let bounds = Bounds::new(min, cap).step(step);
            assert_eq!(last.parse::<f32>().unwrap() == cap, lower);
            assert_eq!(next.parse::<f32>().unwrap() == cap, upper);
            assert!(bounds.read(&Entry::typed(last)).is_some());
            assert_eq!(bounds.holds(cap), lower || upper);
            let mut root = String::new();
            bounds.number_field_attrs(&Entry::default()).write_attr(" data-step-end", &mut root);
            if upper && !lower {
                assert_eq!(root, format!(" data-step-end=\"{min},{next},{step},{next}\""));
            } else {
                let suffix = if lower { ",max" } else { "" };
                assert_eq!(root, format!(" data-step-end=\"{min},{cap},{step},{last}{suffix}\""));
            }
        }
    }

    #[test]
    fn the_unprinted_lower_neighbor_may_have_more_than_eighteen_digits() {
        let bounds = Bounds::new(-1.417531e18_f32, -5.9863976e17).step(8.1889125e17);
        let upper = "-598639750000000000";
        assert_ne!(bounds.min, bounds.max);
        assert_eq!(bounds.read(&Entry::typed(upper)), Some(bounds.max));
        assert_eq!(adjusted_f32_max(bounds.max, bounds.min, bounds.step).unwrap().as_ref(), upper);
    }

    #[test]
    fn f32_prefills_keep_signed_zero_and_redisplay_submitted_text_literally() {
        assert_f32_prefill(Bounds::new(-1.0, 1.0).step(0.5), -0.0, "-0.0");
        let bounds = Bounds::new(0.025f32, 2e6).step(0.12);
        let entry = Entry::typed("1000000.1800");
        assert_eq!(bounds.read(&entry), None);
        let attr = bounds.input_value(&entry);
        let html = crate::html! { <input type="number" value={attr} {..bounds}> }.to_html();
        assert!(html.starts_with(r#"<input type="number" value="1000000.1800""#));
        let mut widget = String::new();
        bounds.number_field_attrs(&entry).render_attrs(&mut widget);
        assert!(widget.starts_with(r#" value="1000000.1800" min=""#));
    }

    #[test]
    fn a_native_prefill_uses_the_bounds_spacing() {
        let mut out = String::new();
        Bounds::<f64>::any_step(0.0, 100.0).input_value(&Entry::from(1e-20)).write_attr(" value", &mut out);
        Bounds::<f32>::any_step(0.0, 100.0).input_value(&Entry::from(0.5)).write_attr(" value", &mut out);
        Bounds::new(0.0, 100.0).step(0.01).input_value(&Entry::from(12.5)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1e-20" value="0.5" value="12.50""#);
    }

    #[test]
    fn a_number_past_18_digits_written_out_is_written_with_an_exponent() {
        let written = |v: &dyn Fn(&mut String)| {
            let mut out = String::new();
            v(&mut out);
            out
        };
        assert_eq!(written(&|o| 37.5f64.write_value(o)), "37.5");
        assert_eq!(written(&|o| 0.1f64.write_value(o)), "0.1");
        assert_eq!(written(&|o| 1e-17f64.write_value(o)), "0.00000000000000001");
        assert_eq!(written(&|o| 1e-18f64.write_value(o)), "1e-18");
        assert_eq!(written(&|o| 1e-20f64.write_value(o)), "1e-20");
        assert_eq!(written(&|o| (-1e-20f64).write_value(o)), "-1e-20");
        assert_eq!(written(&|o| 1e-20f32.write_value(o)), "1e-20");
        assert_eq!(written(&|o| 0.30000000000000004f64.write_value(o)), "0.30000000000000004");
        assert_eq!(written(&|o| 0.12345678901234568f64.write_value(o)), "0.12345678901234568");
        assert_eq!(written(&|o| 1.2345678901234568e-5f64.write_value(o)), "1.2345678901234568e-5");
        assert_eq!(written(&|o| 1e17f64.write_value(o)), "100000000000000000");
        assert_eq!(written(&|o| 1e18f64.write_value(o)), "1e18");
        // Each reads back as the same number.
        for v in [1e-20, 1.2345678901234568e-5, 5e-324, f64::MAX, -1e-300, 1.5e25] {
            assert_eq!(written(&|o| v.write_value(o)).parse::<f64>(), Ok(v));
        }
        // Entries on their own keep their existing output, with or without original text.
        let mut out = String::new();
        super::super::Entry::from(1e-20).write_attr(" value", &mut out);
        super::super::Entry::<f64>::typed("0.00000000000000000001").write_attr(" value", &mut out);
        assert_eq!(out, r#" value="0.00000000000000000001" value="0.00000000000000000001""#);
    }

    #[test]
    fn a_value_is_shown_with_its_steps_decimals() {
        assert_eq!(12.5f64.shown(0.01), "12.50");
        assert_eq!(0.5f64.shown(0.1), "0.5");
        assert_eq!(3.0f64.shown(1.0), "3");
        assert_eq!(7u32.shown(1), "7");
    }
}
