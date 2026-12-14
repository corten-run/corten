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

    /// The widget also needs the last step, which need not be the native maximum.
    ///
    /// ```compile_fail,E0080
    /// use corten::prelude::*;
    /// const B: Bounds<f64> = Bounds::new(0.0, 1.0);
    /// let _ = html! { <input {..B.number_field_attrs()} data-grid-last="1"> }.to_html();
    /// ```
    #[doc(hidden)]
    pub fn number_field_attrs(&self) -> impl Attrs + crate::view::__private::Writes + use<T, S> {
        NumberFieldHints(*self)
    }

    /// The `value` of an `<input type="number">` using these bounds. Text sent back by a form
    /// stays as typed. A programmatic float can use a finer minimum's decimals or a different
    /// `f32` spelling to put the same value on the grid within native decimal precision.
    /// A spelling that already submits the stored value on that grid is kept.
    /// With any step, it uses exponent notation if writing it out would take more
    /// than 18 digits. This avoids native validation problems with long fixed spellings.
    /// Like [`super::Entry`], this leaves out an unset value.
    #[inline]
    pub fn input_value<'a>(&self, entry: &'a super::Entry<T>) -> impl AttrValue + use<'a, T, S> {
        InputValue { entry, bounds: *self }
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
            S::write_value_attr(&self.bounds, name, value, out);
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

struct NumberFieldHints<T, S>(Bounds<T, S>);

impl<T: Numeric, S: Spacing<T>> Attrs for NumberFieldHints<T, S> {
    fn render_attrs(&self, out: &mut String) {
        S::render_widget_attrs(&self.0, out);
    }
}

impl<T: Numeric, S: Spacing<T>> crate::view::__private::Writes for NumberFieldHints<T, S> {
    type Static = Self;
    const WRITES: &'static [&'static str] = &["min", "max", "step", "data-grid-last", "data-grid-f32"];
}

/// The spacing of a [`Bounds`]' values: a step, a `T` ([`Bounds::new`]), or [`AnyStep`]. Sealed.
pub trait Spacing<T: Numeric>: Copy + sealed::Sealed + 'static {
    #[doc(hidden)]
    fn render_widget_attrs(bounds: &Bounds<T, Self>, out: &mut String) {
        Self::render_attrs(bounds, out);
    }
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
    fn write_value_attr(bounds: &Bounds<T, Self>, name: &str, value: T, out: &mut String);
}

impl<T: Numeric> Spacing<T> for T {
    const ANY_STEP: bool = false;

    #[inline]
    fn render_widget_attrs(bounds: &Bounds<T>, out: &mut String) {
        bounds.max.write_bounds::<true>(bounds.min, bounds.step, out);
    }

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
        bounds.max.write_bounds::<false>(bounds.min, bounds.step, out);
    }

    fn write_value_attr(bounds: &Bounds<T>, name: &str, value: T, out: &mut String) {
        out.push_str(name);
        out.push_str("=\"");
        value.write_stepped_value(bounds, out);
        out.push('"');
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

    fn write_value_attr(_bounds: &Bounds<T, Self>, name: &str, value: T, out: &mut String) {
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

trait Float: Numeric + std::fmt::LowerExp {
    const DIGITS: u32;
    fn from_integer(digits: i128) -> Self;
    fn subnormal(self) -> bool;
    fn previous(self) -> Self;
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
    /// The last native input hint expressible as this type. A float's drawn spelling can
    /// differ while still reading as the same value.
    #[doc(hidden)]
    fn native_max(self, _from: Self, _step: Self) -> Self {
        self
    }
    /// Whether this integer is outside JavaScript Number's safe integer range.
    #[doc(hidden)]
    fn wide_integer(self) -> bool {
        false
    }
    /// `self` as an input's value, with the decimals of `step`: `12.5` in steps of `0.01` is
    /// `12.50`. A whole number as it is.
    #[doc(hidden)]
    fn write_stepped_value(self, bounds: &Bounds<Self>, out: &mut String);
}

mod sealed {
    pub trait Sealed {
        fn write_bounds<const WIDGET: bool>(self, min: Self, step: Self, out: &mut String)
        where
            Self: super::Numeric,
        {
            super::quoted(" min", &min, out);
            super::quoted(" max", &self.native_max(min, step), out);
            super::quoted(" step", &step, out);
        }
    }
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
            fn write_stepped_value(self, _: &Bounds<Self>, out: &mut String) {
                self.render(out);
            }
        }
    )*};
}
whole!(u8 => u8, u16 => u16, u32 => u32, u64 => u64, u128 => u128, usize => usize,
    i8 => u8, i16 => u16, i32 => u32, i64 => u64, i128 => u128, isize => usize);

// Reuse the exact fixed Display digits sent to the browser. Only the
// widget needs the endpoint; a plain Bounds spread pays nothing for it.
fn float_bounds<T: Float, const WIDGET: bool>(
    min: T,
    max: T,
    step: T,
    out: &mut String,
    write: impl Fn(T, &mut String),
) -> [std::ops::Range<usize>; 3] {
    let mut hint = |prefix: &str, value| {
        out.push_str(prefix);
        let start = out.len();
        write(value, out);
        start..out.len()
    };
    let lo = hint(" min=\"", min);
    let hi = hint("\" max=\"", max);
    // A positive step equal to an endpoint has exactly its spelling.
    let spacing = if WIDGET && step > T::ZERO && (step == min || step == max) {
        out.push_str("\" step=\"");
        let start = out.len();
        out.extend_from_within(if step == min { lo.clone() } else { hi.clone() });
        start..out.len()
    } else {
        hint("\" step=\"", step)
    };
    out.push('"');
    if WIDGET {
        let grid = [&lo, &hi, &spacing].map(|range| Decimal::hint(&out[range.clone()]));
        out.push_str(" data-grid-last=\"");
        if let [Some(from), Some(cap), Some(gap)] = grid {
            write_last(from, cap, gap, Bounds::new(min, max).step(step), out);
        }
        out.push('"');
    }
    [lo, hi, spacing]
}

fn push_f64_hint<const WHOLE: bool>(value: f64, out: &mut String) {
    let whole = value as i64;
    if WHOLE && value.abs() < 9_007_199_254_740_992.0 && (whole as f64).to_bits() == value.to_bits() {
        whole.render(out);
    } else {
        value.render(out);
    }
}

impl sealed::Sealed for f64 {
    fn write_bounds<const WIDGET: bool>(self, min: Self, step: Self, out: &mut String) {
        float_bounds::<_, WIDGET>(min, self, step, out, push_f64_hint::<WIDGET>);
    }
}

impl sealed::Sealed for f32 {
    fn write_bounds<const WIDGET: bool>(self, min: Self, step: Self, out: &mut String) {
        let [lo, hi, spacing] = float_bounds::<_, WIDGET>(min, self, step, out, crate::view::push_f32_hint);
        if WIDGET {
            out.push_str(" data-grid-f32");
        }
        let (from, gap) = (&out[lo], &out[spacing]);
        let (min_places, step_places) = (fraction_places(from), fraction_places(gap));
        let places = min_places.max(step_places);
        if !(min < self && step > 0.0 && places <= NATIVE_DECIMAL_PLACES && f32_cap_needs_check(min, self, step, places)) {
            return;
        }
        let adjusted = || {
            let cap = &out[hi.clone()];
            let cap = Decimal::from_f32_hint(self, cap, fraction_places(cap))?;
            if places > 12 && drawn_cap_covers_step(self, step, cap) {
                return None;
            }
            let e = -(places as i32);
            let from = Decimal::from_f32_hint(min, from, min_places)?;
            let gap = Decimal::from_f32_hint(step, gap, step_places)?;
            let limit = 10u128.pow(f32::DIGITS - 1);
            f32_native_max(
                Bounds::new(min, self).step(step),
                e,
                from.native_floor_at(e)?,
                gap.native_floor_at(e)?,
                cap,
                short_grid_coefficients(from, gap, limit),
            )
        };
        if let Some(text) = adjusted() {
            out.replace_range(hi, text.text());
        }
    }
}

macro_rules! float {
    ($($t:ty => $hint:path),*) => {$(
        impl Float for $t {
            const DIGITS: u32 = <$t>::DIGITS;
            fn from_integer(digits: i128) -> Self {
                digits as Self
            }
            fn subnormal(self) -> bool {
                self.is_subnormal()
            }
            fn previous(self) -> Self {
                self.next_down()
            }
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
                // The steps nearest the value, each written in decimal as a browser would have
                // it typed and read back as this type: the value is on a step when one reads as it.
                let (Some(value), Some(from_at), Some(step_at)) = (Decimal::of(self), Decimal::of(from), Decimal::of(step)) else {
                    return false;
                };
                // The nearest step exactly, in decimal, where the digits line up in an `i128`;
                // else estimated in f64, whose error grows with the number of steps, so this path
                // mostly refuses: no step near the estimate reads as the value.
                let near = match value.steps_from(from_at, step_at) {
                    Some(near) => near,
                    None => {
                        let near = ((self as f64 - from as f64) / step as f64).round();
                        if near.is_nan() || near.abs() >= 1e30 {
                            return false;
                        }
                        near as i128
                    }
                };
                let (from, step) = (from_at, step_at);
                [near - 1, near, near + 1].into_iter().any(|k| {
                    let mut text = Buf { bytes: [0; 64], len: 0 };
                    k >= 0
                        && from.plus_steps(step, k).is_some_and(|(digits, exponent)| {
                            use std::fmt::Write;
                            write!(text, "{digits}e{exponent}").is_ok()
                                && std::str::from_utf8(&text.bytes[..text.len]).ok().and_then(|t| t.parse::<$t>().ok()) == Some(self)
                        })
                })
            }
            fn write_stepped_value(self, bounds: &Bounds<Self>, out: &mut String) {
                use std::fmt::Write;
                let Bounds { min, max, step } = *bounds;
                let start = out.len();
                // Use the same fixed Display spellings as the drawn grid.
                $hint(step, out);
                let step_end = out.len();
                let places = fraction_places(&out[start..step_end]);
                let min_uses_step_places = || {
                    if !(1..=6).contains(&places) {
                        return false;
                    }
                    let scale = 10_u32.pow(places as u32);
                    let digits = ((min as f64) * f64::from(scale)).round();
                    // Within six digits, both integer operands are exact, and
                    // no shorter decimal spelling can use more places at
                    // this magnitude. A miss still checks the drawn minimum.
                    digits.abs() < 1e6 && (digits as Self / scale as Self).to_bits() == min.to_bits()
                };
                // Below this magnitude the binary32 spacing is smaller than the drawn decimal
                // unit, so rounding an on-grid value to that unit recovers its grid point.
                let scaled = if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS && places <= NATIVE_DECIMAL_PLACES {
                    (self as f64) * NATIVE_SCALES[places] as f64
                } else {
                    0.0
                };
                let may_lose_digit = scaled.abs() >= 8_388_608.0;
                if may_lose_digit && min == 0.0 && self < max
                    && places <= 12 && (0.0..NATIVE_DECIMAL_LIMIT as f64).contains(&scaled)
                {
                    if let Some(digits) = Decimal::from_f32_hint(step as f32, &out[start..step_end], places)
                        .and_then(|gap| zero_grid_coefficient(self as f32, scaled, places, gap.digits))
                    {
                        out.truncate(start);
                        Decimal { digits: i128::from(digits), exponent: -(places as i32) }.write_fixed(out).unwrap();
                        return;
                    }
                }
                if (may_lose_digit || min.abs() != step && min.fract() != 0.0 && !min_uses_step_places())
                    && min <= self && self <= max && step > 0.0
                {
                    let zero_origin = min == 0.0;
                    let min_places = if zero_origin { 0 } else {
                        $hint(min, out);
                        fraction_places(&out[step_end..])
                    };
                    let min_end = out.len();
                    let grid_places = places.max(min_places);
                    // Native decimal validators can truncate long fixed spellings and
                    // disagree on the equivalent exponent spelling. Do not synthesize
                    // a point if the drawn minimum cannot be used at full precision.
                    if (places < min_places || may_lose_digit) && grid_places <= NATIVE_DECIMAL_PLACES {
                        if self == max { max.render(out); }
                        let point = (|| {
                            let from = if zero_origin { Decimal { digits: 0, exponent: 0 } }
                            else { Decimal::from_fixed_hint(&out[step_end..min_end], min_places)? };
                            let gap = Decimal::from_fixed_hint(&out[start..step_end], places)?;
                            let exponent = -(grid_places as i32);
                            let from_digits = from.at(exponent)?;
                            let step_digits = gap.at(exponent)?;
                            if from_digits.unsigned_abs() >= NATIVE_DECIMAL_LIMIT as u128 || step_digits >= NATIVE_DECIMAL_LIMIT {
                                return None;
                            }
                            let cap = if self == max { Some(Decimal::from_display(&out[min_end..])?) } else { None };
                            let limit = 10u128.pow(<$t>::DIGITS - 1);
                            let short = short_grid_coefficients(from, gap, limit);
                            if <$t>::MANTISSA_DIGITS == f32::MANTISSA_DIGITS && min < max {
                                let bounds = Bounds::new(min as f32, max as f32).step(step as f32);
                                if let Some(text) = cap.and_then(|cap| f32_native_max(bounds, exponent, from_digits as i64, step_digits as i64, cap, short)) {
                                    return Some(text);
                                }
                            }
                            let check_handler = !(short.0 && short.1);
                            let round_trips = |shown: &str| shown.parse::<Self>().is_ok_and(|v| v.to_bits() == self.to_bits());
                            let native_point = |digits: i128, distance: i128| {
                                // The browser subtracts min before checking the step. Both
                                // the point and this distance must fit its decimal arithmetic.
                                if !(0..NATIVE_DECIMAL_LIMIT).contains(&distance) || digits.unsigned_abs() >= NATIVE_DECIMAL_LIMIT as u128 {
                                    return None;
                                }
                                let point = Decimal { digits, exponent };
                                cap.is_none_or(|cap| point.at_most(cap)).then_some(point)
                            };
                            let witness = |k| {
                                let distance = step_digits.checked_mul(k)?;
                                let digits = from_digits.checked_add(distance)?;
                                let point = native_point(digits, distance)?;
                                let mut text = Buf { bytes: [0; 64], len: 0 };
                                point.write_fixed(&mut text).ok()?;
                                let shown = std::str::from_utf8(&text.bytes[..text.len]).ok()?;
                                round_trips(shown).then_some(text)
                            };
                            // Keep valid ordinary ties-to-even spellings. When scaling was
                            // exact and the operands fit, a nonzero remainder proves the
                            // formatted coefficient could not be on the grid.
                            if may_lose_digit && places == grid_places
                                && !(places <= 12 && scaled.abs() < NATIVE_DECIMAL_LIMIT as f64
                                    && (scaled.round_ties_even() as i64 - from_digits as i64) % step_digits as i64 != 0)
                            {
                                let ordinary = (|| {
                                    let mut text = Buf { bytes: [0; 64], len: 0 };
                                    write!(text, "{self:.places$}").ok()?;
                                    let shown = std::str::from_utf8(&text.bytes[..text.len]).ok()?;
                                    let digits = Decimal::from_display(shown)?.at(exponent)?;
                                    let distance = digits.checked_sub(from_digits)?;
                                    native_point(digits, distance)?;
                                    (distance % step_digits == 0 && round_trips(shown)).then_some(text)
                                })();
                                if let Some(text) = ordinary {
                                    return (!check_handler || self.on_step(min, step)).then_some(text);
                                }
                            }
                            if !check_handler {
                                if let Some(text) = estimate_step_index(self as f64, grid_places, from_digits as i64, step_digits as i64).and_then(witness) {
                                    return Some(text);
                                }
                            }
                            let near = Decimal::of(self)?.steps_from(from, gap)?;
                            let text = [near, near.checked_sub(1)?, near.checked_add(1)?].into_iter().find_map(witness).or_else(|| {
                                if !may_lose_digit { return None; }
                                // Several native grid steps can read as this f32. When the
                                // nearest step is too wide, try the closest admissible one.
                                let last = NATIVE_DECIMAL_LIMIT - 1;
                                let last_point = if let Some(cap) = cap { last.min(cap.floor_at(exponent)?) } else { last };
                                let room = last.min(last_point.checked_sub(from_digits)?);
                                if room < 0 { return None; }
                                witness(near.clamp(0, room / step_digits))
                            })?;
                            (!check_handler || self.on_step(min, step)).then_some(text)
                        })();
                        if let Some(point) = point {
                            out.truncate(start);
                            out.push_str(std::str::from_utf8(&point.bytes[..point.len]).unwrap());
                            return;
                        }
                    }
                }
                out.truncate(start);
                if !write_short_prefill(self as f64, places, out) {
                    write!(out, "{self:.places$}").unwrap();
                }
            }
        }
    )*};
}
float!(f32 => crate::view::push_f32_hint, f64 => push_f64_hint::<true>);

// Only the ordinary fixed-precision spelling, after any grid repair above.
fn write_short_prefill(value: f64, places: usize, out: &mut String) -> bool {
    let magnitude = value.abs();
    if magnitude < 9_007_199_254_740_992.0 && magnitude as u64 as f64 == magnitude {
        if value.is_sign_negative() {
            out.push('-');
        }
        (magnitude as u64).render(out);
        if places != 0 {
            out.push('.');
            out.push_str(&ZEROES[..places]);
        }
        return true;
    }
    // Scale the binary fraction by 10^places exactly, not in floating
    // point: even the rounded product 2.675 * 100 loses the side of a tie.
    // A 53-bit significand times a u64 fits u128 with room for rounding.
    let Some(fives) = 5_u64.checked_pow(places as u32) else { return false };
    let bits = magnitude.to_bits();
    let shift = 1075 - (bits >> 52) as i32 - places as i32;
    if shift <= 0 {
        return false;
    }
    let digits = if shift >= 128 {
        // Includes all subnormals, which have no implicit leading one.
        0
    } else {
        let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
        let product = u128::from(significand) * u128::from(fives);
        let floor = product >> shift;
        let remainder = product - (floor << shift);
        let half = 1 << (shift - 1);
        floor + u128::from(remainder > half || remainder == half && !floor.is_multiple_of(2))
    };
    let Ok(digits) = u64::try_from(digits) else { return false };
    if value.is_sign_negative() {
        out.push('-');
    }
    Decimal { digits: i128::from(digits), exponent: -(places as i32) }.write_fixed(out).unwrap();
    true
}

// The shortest spelling of the least positive f64 has 324 fractional places.
const ZEROES: &str = match std::str::from_utf8(&[b'0'; 324]) {
    Ok(text) => text,
    Err(_) => unreachable!(),
};

/// A float as the shortest decimal that reads back as it (what `Display` writes): `digits` times
/// ten to `exponent`. `None` for an infinity or NaN.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Decimal {
    digits: i128,
    exponent: i32,
}

// The number of decimal digits Blink keeps in fixed fractional input and arithmetic.
const NATIVE_DECIMAL_PLACES: usize = 18;
const NATIVE_DECIMAL_LIMIT: i128 = 1_000_000_000_000_000_000;
const NATIVE_SCALES: [i64; NATIVE_DECIMAL_PLACES + 1] = {
    let mut scales = [1; NATIVE_DECIMAL_PLACES + 1];
    let mut i = 1;
    while i < scales.len() {
        scales[i] = 10 * scales[i - 1];
        i += 1;
    }
    scales
};

// Below 2^23 grid units the binary32 rounding interval is narrower than one unit.
// If a grid point reads as max, its shortest spelling can use no more places than
// that point, so it is the only such point: the cap already spells it. At a decade
// boundary the power of ten itself has the shortest spelling. The prefill uses the
// same spacing test, taking a finer minimum into account before excluding a repair.
fn f32_cap_needs_check(min: f32, max: f32, step: f32, places: usize) -> bool {
    let scale = NATIVE_SCALES[places];
    if f64::from(max.abs()) * (scale as f64) < 8_388_608.0 {
        return false;
    }
    // Below 2^24 every whole cap is drawn exactly.
    let whole = max as i32;
    if max.abs() < 16_777_216.0 && whole as f32 == max {
        if places > 9 {
            // The preceding grid point is less than one drawn step below the
            // cap. The lower half-spacing is an exact f32 power of two: if
            // step is strictly smaller, its round-tripping decimal is too.
            // Keep the cap in that case; at equality still check the grid.
            return step >= (max - max.next_down()) * 0.5;
        }
        // At up to nine places the scaled cap fits i64, and scaling either
        // f32 grid operand is exact in f64.
        let from = f64::from(min) * scale as f64;
        let gap = f64::from(step) * scale as f64;
        // The printed operands have at most 'places' decimals, hence integral
        // coefficients at this scale. Below 2^23 their rounding error is less
        // than half a unit: rounding recovers those exact drawn coefficients.
        if from.abs() < 8_388_608.0 && gap < 8_388_608.0 {
            let gap = gap.round_ties_even() as i64;
            let remainder = (i64::from(whole) * scale - from.round_ties_even() as i64) % gap;
            let half = (f64::from(max.next_up()) - f64::from(max)) * 0.5 * scale as f64;
            // On grid the cap is usable; past the upper midpoint the next step
            // cannot read as max. Leave equality to the ordinary even-bit check.
            return remainder != 0 && (gap - remainder) as f64 <= half;
        }
    }
    true
}

// Called with the cap's Display spelling and a positive step. The grid point
// at or below the drawn cap is less than one drawn step away, for any origin.
fn drawn_cap_covers_step(max: f32, step: f32, cap: Decimal) -> bool {
    if !max.is_normal() || max.fract() == 0.0 || cap.exponent < -(NATIVE_DECIMAL_PLACES as i32) {
        return false;
    }
    let lower = (f64::from(max.next_down()) + f64::from(max)) * 0.5;
    // The lower midpoint is exact in f64. The drawn step rounds to step, so it
    // is below its successor. Round the sum outward before scaling by the
    // exact power of ten. A strict comparison after both coefficients round
    // to f64 proves the same ordering before rounding; equality defers.
    let threshold = (lower + f64::from(step.next_up())).next_up();
    i64::try_from(cap.digits)
        .is_ok_and(|digits| digits as f64 > threshold * NATIVE_SCALES[cap.exponent.unsigned_abs() as usize] as f64)
}

// With a spare decimal digit there is no shortest-spelling tie with the
// handler's LowerExp operands. Check before padding to the common scale.
fn short_grid_coefficients(from: Decimal, gap: Decimal, limit: u128) -> (bool, bool) {
    (from.digits.unsigned_abs() < limit, gap.digits.unsigned_abs() < limit)
}

// Use the decimals already drawn for these hints (or already read to check a prefill).
fn f32_native_max(bounds: Bounds<f32>, exponent: i32, from: i64, gap: i64, cap: Decimal, short: (bool, bool)) -> Option<Buf<64>> {
    let Bounds { min, max, step } = bounds;
    let places = exponent.unsigned_abs() as usize;
    let exact = |value: f32, digits: i64| {
        // An exact spelling is already the nearest to the binary value.
        exponent >= -12 && digits.unsigned_abs() <= 1 << 53 && f64::from(value) * NATIVE_SCALES[places] as f64 == digits as f64
    };
    let same_grid = || (short.0 || exact(min, from)) && (short.1 || exact(step, gap));
    let limit = NATIVE_DECIMAL_LIMIT as i64;
    if from.unsigned_abs() >= limit as u64 || !(1..limit).contains(&gap) {
        return None;
    }
    let distance = u64::try_from(cap.native_floor_at(exponent)?.checked_sub(from)?).ok()?;
    if distance >= limit as u64 {
        return None;
    }
    let next = distance - distance % gap as u64 + gap as u64;
    // The origin, distance and gap each have at most 18 digits, so their sum fits i64.
    let upper = from + next as i64;
    // Both neighbors are at least from; the upper must also fit the two upper limits.
    if next >= limit as u64 || upper >= limit {
        return None;
    }
    let spelling = |digits: i64| {
        let mut text = Buf { bytes: [0; 64], len: 0 };
        Decimal { digits: i128::from(digits), exponent }.write_fixed(&mut text).unwrap();
        text
    };
    let rounds_to_max = scaled_interval(max, places);
    let reads_as_max = |digits| {
        rounds_to_max(digits)
            .unwrap_or_else(|| spelling(digits).text().parse::<f32>().is_ok_and(|v| v.to_bits() == max.to_bits()))
    };
    (!reads_as_max(upper - gap) && reads_as_max(upper) && (same_grid() || max.on_step(min, step))).then(|| spelling(upper))
}

fn fraction_places(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, fraction)| fraction.len())
}

// A positive f32 below the maximum, scaled by at most 10^12 on a zero-based grid.
fn zero_grid_coefficient(value: f32, scaled: f64, places: usize, step: i128) -> Option<i64> {
    // With a spare digit, the drawn step is also the handler's step.
    if !(1..100_000).contains(&step) {
        return None;
    }
    let step = step as i64;
    // Scaling a 24-bit significand by 5^12 is exact in f64. Prefer the ordinary
    // fixed spelling when on grid; otherwise use the same index as estimate_step_index.
    let ordinary = scaled.round_ties_even() as i64;
    let digits = if ordinary % step == 0 {
        if ordinary as f64 == scaled {
            return Some(ordinary);
        }
        ordinary
    } else {
        (scaled / step as f64).round() as i64 * step
    };
    // The caller bounds scaled below 10^18 and step below 10^5, so the
    // estimated product fits i64. Compare only exactly representable coefficients.
    if digits > 1 << 53 {
        return None;
    }
    scaled_interval(value, places)(digits)?.then_some(digits)
}

fn scaled_interval(value: f32, places: usize) -> impl Fn(i64) -> Option<bool> {
    let half_scale = 0.5 * NATIVE_SCALES[places] as f64;
    let midpoint = |neighbor| (f64::from(value) + f64::from(neighbor)) * half_scale;
    let (lo, hi) = (midpoint(value.next_down()), midpoint(value.next_up()));
    // The adjacent f32 sum and 10^places / 2 are exact in f64. Their product
    // and the integer coefficient each round once. Rounding is monotone: distinct
    // rounded values order the exact values, but equality can hide either
    // side of a midpoint or a tie. Leave those cases to the fixed-decimal parser.
    move |digits: i64| {
        if !(value != 0.0 && value.abs() < f32::MAX) {
            return None;
        }
        let point = digits as f64;
        if point != lo && point != hi {
            Some(lo < point && point < hi)
        } else {
            // A 25-bit midpoint times 5^12 still fits f64; exact ties belong to the even f32.
            (places <= 12 && digits.unsigned_abs() <= 1 << 53).then_some(value.to_bits() & 1 == 0)
        }
    }
}

/// Only proposes an index; the caller checks the exact point, range and float bits.
/// A nonzero witness is at least one grid unit away from zero. A shortest float spelling of
/// those bits can need at most 17 more places than the grid, so the 18-digit operands still
/// align in i128. A zero witness is already exact.
/// With matching drawn and handler operands, a step nearest that spelling must
/// read to the same bits if a checked witness does.
fn estimate_step_index(value: f64, places: usize, from: i64, step: i64) -> Option<i128> {
    let scale = NATIVE_SCALES[places] as f64;
    let near = ((value * scale - from as f64) / step as f64).round();
    (0.0..NATIVE_DECIMAL_LIMIT as f64).contains(&near).then(|| i128::from(near as i64))
}

// Bound the step distance and the result by the very same i128 arithmetic
// as plus_steps. A distant cap need not fit: it must not disable earlier steps.
fn write_last<T: Float>(lo: Decimal, cap: Decimal, gap: Decimal, bounds: Bounds<T>, out: &mut String) {
    fn read<T: Float>(digits: i128, exponent: i32) -> Option<T> {
        use std::fmt::Write;
        // Every i128 is in range for both floats. At scale one the direct
        // cast rounds the same integer once, just like parsing its digits.
        if exponent == 0 {
            return Some(T::from_integer(digits));
        }
        let mut text = Buf::<64> { bytes: [0; 64], len: 0 };
        write!(text, "{digits}e{exponent}").ok()?;
        T::read(text.text())
    }

    let exponent = lo.exponent.min(gap.exponent);
    let (Some(from), Some(stride)) = (lo.at(exponent), gap.at(exponent)) else { return };
    if stride <= 0 {
        return;
    }
    let limit = i128::MAX.saturating_add(from.min(0));
    let high = cap.floor_at(exponent).unwrap_or(if cap.digits < 0 { i128::MIN } else { i128::MAX }).min(limit);
    if high < from {
        return;
    }
    let remainder = (high - from) % stride;
    let mut last = high - remainder;
    // The next point above a cap can read as that very float. Only test it
    // when the shortest cap is no finer than the grid and a grid unit
    // could fit in its rounding interval. Subnormal spacing is absolute,
    // not relative to the cap: let the typed read decide there.
    let may_round = remainder != 0
        && cap.exponent >= exponent
        && (bounds.max.subnormal() || (stride - remainder) as u128 <= high.unsigned_abs() / 10_u128.pow(T::DIGITS));
    if let Some(next) = last.checked_add(stride).filter(|&n| may_round && n <= limit) {
        if read(next, exponent) == Some(bounds.max) {
            last = next;
        }
    }
    // At the i128 limit even a point that fits can round to a float
    // whose shortest decimal overflows the handler's distance. Go directly
    // to the preceding reading, not back one step among many aliases.
    if high == limit && last > from {
        let Some(edge) = read::<T>(last, exponent) else { return };
        let rounded = Decimal::of(edge).and_then(|d| d.floor_at(exponent));
        // Only overflow can send the handler through its approximate-index path.
        if rounded.is_none_or(|n| n > limit) && !bounds.holds(edge) {
            let Some(lower) = Decimal::of(edge.previous()).and_then(|d| d.floor_at(exponent)) else { return };
            let high = lower.clamp(from, last - 1);
            last = high - (high - from) % stride;
        }
    }
    if let Ok(short) = i64::try_from(last) {
        short.render(out);
    } else {
        last.render(out);
    }
    if exponent != 0 {
        out.push('e');
        exponent.render(out);
    }
}

impl Decimal {
    // Fixed ASCII Display of a float, at most 17 significant digits.
    fn hint(text: &str) -> Option<Self> {
        if !text.as_bytes().last()?.is_ascii_digit() {
            return None;
        }
        let bytes = text.as_bytes();
        let magnitude = bytes.strip_prefix(b"-").unwrap_or(bytes);
        let (significant, mut exponent) = if let Some(mut fraction) = magnitude.strip_prefix(b"0.") {
            // Display has no trailing fractional zeroes. Count all the
            // places, but don't multiply through hundreds of leading zeroes.
            let exponent = -(fraction.len() as i32);
            while let Some(rest) = fraction.strip_prefix(b"00000000") {
                fraction = rest;
            }
            (fraction, exponent)
        } else {
            let mut significant = magnitude;
            while let Some(rest) = significant.strip_suffix(b"0") {
                significant = rest;
            }
            (significant, (magnitude.len() - significant.len()) as i32)
        };
        let mut digits = 0_i64;
        for (i, &b) in significant.iter().enumerate() {
            if b == b'.' {
                exponent = i as i32 + 1 - significant.len() as i32;
            } else {
                digits = digits * 10 + i64::from(b - b'0');
            }
        }
        Some(Self {
            digits: i128::from(if magnitude.len() == text.len() { digits } else { -digits }),
            exponent: if digits == 0 { 0 } else { exponent },
        })
    }

    // Only called on f32 Display output, with its already counted fractional places.
    fn from_f32_hint(value: f32, text: &str, places: usize) -> Option<Self> {
        if let Some(&scale) = NATIVE_SCALES.get(places) {
            let scaled = f64::from(value) * scale as f64;
            // The spelling has an integral coefficient at its own scale. Below
            // 2^22 the f32 half-spacing is at most 1/4 scaled unit (and the
            // f64 multiply errs by less than one more quarter). Rounding thus
            // recovers that *drawn* integer without reading the digits again.
            if scaled.abs() < 4_194_304.0 {
                return Some(Self { digits: i128::from(scaled.round_ties_even() as i64), exponent: -(places as i32) });
            }
        }
        Self::from_fixed_hint(text, places)
    }

    // Only for our fixed Display output, never submitted text. Finite hints
    // are ASCII decimals; the rest end in a letter. Keep all places, including
    // integer trailing zeroes: the short-grid check uses the unscaled digits.
    fn from_fixed_hint(text: &str, places: usize) -> Option<Self> {
        let magnitude = text.strip_prefix('-').unwrap_or(text);
        if magnitude.len() > i64::MAX.ilog10() as usize + usize::from(places != 0) {
            return Self::from_display(text);
        }
        let bytes = magnitude.as_bytes();
        if !bytes.last()?.is_ascii_digit() {
            return None;
        }
        let (before, fraction) = bytes.split_at(bytes.len() - places);
        let whole = &before[..before.len() - usize::from(places != 0)];
        let digits = whole.iter().chain(fraction).fold(0_i64, |n, &b| n * 10 + i64::from(b - b'0'));
        let digits = if magnitude.len() == text.len() { digits } else { -digits };
        Some(Self { digits: i128::from(digits), exponent: -(places as i32) })
    }

    fn from_display(text: &str) -> Option<Self> {
        let written = super::number::written(text)?;
        if written.exponent != 0 {
            return None;
        }
        let digits = written
            .whole
            .iter()
            .chain(written.fraction)
            .skip_while(|&&b| b == b'0')
            .try_fold(0_i128, |n, b| n.checked_mul(10)?.checked_add(i128::from(b - b'0')))?;
        Some(Self { digits: if written.negative { -digits } else { digits }, exponent: -(written.fraction.len() as i32) })
    }

    fn at_most(self, cap: Self) -> bool {
        let scale = self.exponent.min(cap.exponent);
        self.at(scale).zip(cap.at(scale)).is_some_and(|(value, max)| value <= max)
    }

    fn floor_at(self, exponent: i32) -> Option<i128> {
        if exponent <= self.exponent {
            return self.at(exponent);
        }
        Some(Self::scale(exponent - self.exponent).map_or(-i128::from(self.digits < 0), |scale| self.digits.div_euclid(scale)))
    }

    // Native origins and steps scale up exactly. A cap can have finer places;
    // keep Euclidean floor (also for negatives) in that uncommon direction.
    fn native_floor_at(self, exponent: i32) -> Option<i64> {
        if self.exponent < exponent {
            return self.floor_at(exponent)?.try_into().ok();
        }
        i64::try_from(self.digits).ok()?.checked_mul(*NATIVE_SCALES.get((self.exponent - exponent) as usize)?)
    }

    /// Write a fixed decimal whose magnitude fits u64.
    fn write_fixed(self, out: &mut impl std::fmt::Write) -> std::fmt::Result {
        let magnitude = self.digits.unsigned_abs();
        if self.digits < 0 {
            out.write_char('-')?;
        }
        let mut buffer = [0; 20];
        let digits = std::str::from_utf8(crate::ascii::digits(magnitude as u64, &mut buffer)).unwrap();
        let places = (-self.exponent) as usize;
        if places < digits.len() {
            let (whole, fraction) = digits.split_at(digits.len() - places);
            out.write_str(whole)?;
            if places != 0 {
                out.write_char('.')?;
                out.write_str(fraction)?;
            }
        } else {
            out.write_str("0.")?;
            out.write_str(&ZEROES[..places - digits.len()])?;
            out.write_str(digits)?;
        }
        Ok(())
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

    /// The whole number of `step`s nearest `self` from `from`: `None` when their digits do not
    /// line up in an `i128`.
    fn steps_from(self, from: Decimal, step: Decimal) -> Option<i128> {
        let exponent = self.exponent.min(from.exponent).min(step.exponent);
        let (apart, step) = (self.at(exponent)?.checked_sub(from.at(exponent)?)?, step.at(exponent)?);
        let (whole, left) = (apart.div_euclid(step), apart.rem_euclid(step));
        Some(if left >= step - left { whole + 1 } else { whole })
    }

    /// `self` plus `k` times `step`, exactly: digits and an exponent, `None` past an `i128`.
    fn plus_steps(self, step: Decimal, k: i128) -> Option<(i128, i32)> {
        let exponent = self.exponent.min(step.exponent);
        Some((self.at(exponent)?.checked_add(step.at(exponent)?.checked_mul(k)?)?, exponent))
    }

    /// The digits at a smaller `exponent`: `None` past an `i128`.
    fn at(self, exponent: i32) -> Option<i128> {
        if self.digits == 0 {
            return Some(0);
        }
        self.digits.checked_mul(Self::scale(self.exponent - exponent)?)
    }

    // The same power is needed for each operand at the common scale.
    fn scale(shift: i32) -> Option<i128> {
        const SCALES: [i128; i128::MAX.ilog10() as usize + 1] = {
            let mut scales = [1; i128::MAX.ilog10() as usize + 1];
            let mut i = 1;
            while i < scales.len() {
                scales[i] = 10 * scales[i - 1];
                i += 1;
            }
            scales
        };
        SCALES.get(shift as usize).copied()
    }
}

/// A stack buffer a check writes its decimals into, so it allocates nothing.
struct Buf<const N: usize = 32> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Buf<N> {
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap()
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
    fn fixed_prefills_match_precision_formatting_at_and_around_half_units() {
        for places in 0..=28 {
            let scale = 10_u128.pow(places as u32) as f64;
            for n in [0.0, 1.0, 2.0, 100.0, 267.0, 4_503_599_627_370_495.0] {
                let half = (n + 0.5) / scale;
                for value in [half.next_down(), half, half.next_up(), n, n / scale] {
                    for v in [value, -value, f64::from(value as f32), f64::from(-(value as f32))] {
                        let mut out = String::new();
                        if write_short_prefill(v, places, &mut out) {
                            assert_eq!(out, format!("{v:.places$}"), "{v} at {places} places");
                        } else {
                            assert!(out.is_empty());
                        }
                    }
                }
            }
        }
        for v in [2.675, 2.685, 0.125, 0.375, -0.001, 1.0000000000000002] {
            for places in [2, 17] {
                let mut out = String::new();
                assert!(write_short_prefill(v, places, &mut out));
                assert_eq!(out, format!("{v:.places$}"));
            }
        }
        let mut out = String::new();
        assert!(write_short_prefill(-0.0, 324, &mut out));
        assert_eq!(out, format!("{:.324}", -0.0));
    }

    #[test]
    fn grid_operands_and_integer_readback_match_the_decimal_reader() {
        for shift in -1..=40 {
            assert_eq!(Decimal::scale(shift), 10_i128.checked_pow(shift as u32));
        }
        for biased in 0..=2047 {
            for fraction in [0, 1, 0x3456789abcdef, (1 << 52) - 1] {
                let value = f64::from_bits((biased << 52) | fraction);
                for v in [value, -value] {
                    assert_eq!(Decimal::hint(&v.to_string()), Decimal::of(v), "{v}");
                }
            }
        }
        for n in [i128::MIN, i128::MAX, 0, (1 << 24) + 1, (1 << 53) + 3, (1 << 126) + (1 << 102) + 1] {
            let text = n.to_string();
            assert_eq!(Some(f64::from_integer(n)), f64::read(&text));
            assert_eq!(Some(f32::from_integer(n)), f32::read(&text));
        }
    }

    #[test]
    fn the_widget_only_adds_a_decimal_endpoint_to_the_native_float_attributes() {
        for (min, max, step, last) in [
            (0.25, 0.9, 0.5, "75e-2"),
            (0.0, 4.4e-323, 5e-324, "45e-324"),
            (0.0, 1e-9, 2.9e-18, "9999999994e-19"),
            (0.0, 2.0000000000000005e-18, 1.0000000000000003e-18, "20000000000000006e-34"),
            (0.0, 2e-18, 1.0000000000000003e-18, "10000000000000003e-34"),
            (-0.01, -0.0010000000000000002, 0.001, "-2e-3"),
            (1.0000000000000002, 1.15, 0.09999999999999995, "110000000000000015e-17"),
            (1000.0, 1006.45, 0.10000000000000002, "100640000000000000128e-17"),
            (1.0, 1e39, 1e21, "170141183460469231000000000000000000001"),
        ] {
            let bounds = Bounds::<f64>::new(min, max).step(step);
            let mut plain = String::new();
            bounds.render_attrs(&mut plain);
            let mut widget = String::new();
            bounds.number_field_attrs().render_attrs(&mut widget);
            assert_eq!(widget, format!(r#"{plain} data-grid-last="{last}""#));
            assert!(bounds.read(&Entry::typed(last)).is_some(), "{widget}");
        }
    }

    #[test]
    fn a_point_at_the_arithmetic_limit_must_still_read_back() {
        for exponent in -100..=-36 {
            let step = format!("1e{exponent}").parse::<f64>().unwrap();
            for min in [0.0, -step] {
                let bounds = Bounds::new(min, 1.0).step(step);
                let mut attrs = String::new();
                bounds.number_field_attrs().render_attrs(&mut attrs);
                let last = attrs.split_once("data-grid-last=\"").unwrap().1.trim_end_matches('"');
                let value = bounds.read(&Entry::typed(last)).unwrap_or_else(|| panic!("{attrs}"));
                assert!(!bounds.holds(value.next_up()), "{attrs}");
            }
        }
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
    fn a_native_prefill_uses_the_bounds_spacing() {
        let mut out = String::new();
        Bounds::<f64>::any_step(0.0, 100.0).input_value(&Entry::from(1e-20)).write_attr(" value", &mut out);
        Bounds::<f32>::any_step(0.0, 100.0).input_value(&Entry::from(0.5)).write_attr(" value", &mut out);
        Bounds::new(0.0, 100.0).step(0.01).input_value(&Entry::from(12.5)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1e-20" value="0.5" value="12.50""#);
    }

    #[test]
    fn a_finer_minimum_prefills_a_submittable_step() {
        for (bounds, value, expected) in [
            (Bounds::new(0.5f64, 10.0).step(1.0), 1.5, "1.5"),
            (Bounds::new(0.35, 10.0).step(1.0), 0.35, "0.35"),
            (Bounds::new(0.25, 10.0).step(0.5), 0.75, "0.75"),
            (Bounds::new(-0.25, 10.0).step(0.5), -0.25, "-0.25"),
            (Bounds::new(0.05, 10.0).step(0.2), 0.65, "0.65"),
        ] {
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            assert_eq!(out, format!(r#" value="{expected}""#));
            assert_eq!(bounds.read(&Entry::typed(expected)), Some(value));
        }
    }

    #[test]
    fn a_finer_minimum_can_prefill_another_spelling_of_the_same_f32() {
        let bounds = Bounds::new(0.025f32, 2e6).step(0.12);
        let value = 1_000_000.0_f32 + 0.125;
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1000000.105""#);
        assert_eq!(bounds.read(&Entry::typed("1000000.105")).unwrap().to_bits(), value.to_bits());
    }

    #[test]
    fn a_zero_minimum_prefills_an_f32_at_the_step_decimal() {
        let bounds = Bounds::new(0.0f32, 1_000_000.0).step(0.05);
        let value = "335545.10".parse::<f32>().unwrap();
        assert!(bounds.holds(value));
        assert_eq!(bounds.read(&Entry::typed("335545.10")).unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="335545.10""#);
        out.clear();
        bounds.input_value(&Entry::typed("335545.1000")).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="335545.1000""#);
        out.clear();
        let off_grid = 335_545.0f32.next_up();
        assert!(!bounds.holds(off_grid));
        bounds.input_value(&Entry::from(off_grid)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="335545.03""#);
    }

    #[test]
    fn a_large_exact_f32_spelling_stays_only_if_it_is_on_grid() {
        for (step, value, expected) in
            [(0.05, 335_545.0_f32, "335545.00"), (0.05, 335_545.0_f32 + 0.25, "335545.25"), (0.03, 335_545.0_f32, "335544.99")]
        {
            let bounds = Bounds::new(0.0f32, 1_000_000.0).step(step);
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            assert_eq!(out, format!(r#" value="{expected}""#));
            assert_eq!(bounds.read(&Entry::typed(expected)).unwrap().to_bits(), value.to_bits());
        }
    }

    #[test]
    fn exact_scaled_f32_grid_coefficients_match_fixed_precision_formatting() {
        for (step, places, value) in [
            (1.0, 0, 8_388_608.0_f32),
            (0.05, 2, 335_545.25),
            (1e-12, 12, 1.0 / 4096.0),
            (1.0, 0, 1e18_f32.next_down()),
            (0.05, 2, -0.0),
        ] {
            for min in [0.0, -0.0] {
                let bounds = Bounds::new(min, f32::MAX).step(step);
                let mut out = String::new();
                value.write_stepped_value(&bounds, &mut out);
                assert_eq!(out, format!("{value:.places$}"));
                assert_eq!(bounds.read(&Entry::typed(&out)).unwrap().to_bits(), value.to_bits());
            }
        }
    }

    #[test]
    fn a_zero_grid_witness_takes_both_midpoints_only_for_the_even_float() {
        let even = 33_554_432.0_f32; // The spacing below this power of two is half that above it.
        let odd = even.next_up();
        for (value, step, midpoint, accepted) in [
            (even, 31, 33_554_431, true),
            (even, 97, 33_554_434, true),
            (odd, 97, 33_554_434, false),
            (odd, 1549, 33_554_438, false),
        ] {
            assert_eq!(midpoint.to_string().parse::<f32>().unwrap().to_bits() == value.to_bits(), accepted);
            assert_eq!(zero_grid_coefficient(value, f64::from(value), 0, step), accepted.then_some(midpoint));
        }
    }

    #[test]
    fn a_large_f32_prefill_checks_the_other_grid_neighbor() {
        let bounds = Bounds::new(0.0f32, 10_000_000.0).step(0.67);
        let value = 8_388_608.0_f32;
        assert_eq!(bounds.read(&Entry::typed("8388607.70")), Some(value.next_down()));
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="8388608.37""#);
        assert_eq!(bounds.read(&Entry::typed("8388608.37")), Some(value));
    }

    #[test]
    fn zero_grid_witnesses_match_fixed_spelling_and_decimal_parse() {
        for places in 0..=12 {
            let scale = 10_u64.pow(places as u32) as f64;
            for power in -20..=54 {
                let center = 2.0_f32.powi(power);
                for value in [center.next_down(), center, center.next_up()] {
                    let scaled = f64::from(value) * scale;
                    if !(8_388_608.0..(1_u64 << 52) as f64).contains(&scaled) {
                        continue;
                    }
                    let ordinary = Decimal::from_display(&format!("{value:.places$}")).unwrap().digits;
                    for step in [1, 3, 5, 97, 99_999] {
                        let digits = if ordinary % step == 0 {
                            ordinary
                        } else {
                            estimate_step_index(f64::from(value), places, 0, step as i64).unwrap() * step
                        };
                        let mut text = String::new();
                        Decimal { digits, exponent: -(places as i32) }.write_fixed(&mut text).unwrap();
                        let expected = (text.parse::<f32>().unwrap().to_bits() == value.to_bits()).then_some(digits as i64);
                        assert_eq!(zero_grid_coefficient(value, scaled, places, step), expected, "{value} {places} {step}");
                    }
                }
            }
        }
        let wide = 2.0_f32.powi(54);
        assert_eq!(zero_grid_coefficient(wide, f64::from(wide), 0, 3), None);
        assert_eq!(zero_grid_coefficient(wide, f64::from(wide), 0, 100_000), None);
    }

    #[test]
    fn a_large_exact_f32_prefill_respects_the_drawn_maximum() {
        let max = 1_000_000.0_f32 + 0.0625;
        for min in [0.0, -0.0] {
            let bounds = Bounds::new(min, max).step(0.0001);
            let mut out = String::new();
            bounds.input_value(&Entry::from(max)).write_attr(" value", &mut out);
            assert_eq!(out, r#" value="1000000.0600""#);
            assert_eq!(bounds.read(&Entry::typed("1000000.0600")).unwrap().to_bits(), max.to_bits());
        }
    }

    #[test]
    fn negative_zero_origin_keeps_the_same_f32_prefills() {
        let bounds = Bounds::new(-0.0f32, 1_000_000.0).step(0.05);
        for (value, expected) in
            [("335545.10".parse().unwrap(), r#" value="335545.10""#), (335_545.0f32.next_up(), r#" value="335545.03""#)]
        {
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn a_finer_minimum_prefills_an_f32_on_a_sparse_step_grid() {
        let bounds = Bounds::new(0.35f32, 2_000_000.0).step(1.0);
        let value = "1234567.35".parse::<f32>().unwrap();
        assert!(bounds.holds(value));
        assert_eq!(bounds.read(&Entry::typed("1234567.35")).unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1234567.35""#);
    }

    #[test]
    fn the_native_precision_limit_still_prefills_an_f32_on_grid() {
        let bounds = Bounds::new(-0.100001f32, 2_000.0).step(7e-15);
        let value = 999.9f32;
        assert!(bounds.holds(value));
        assert_eq!(bounds.read(&Entry::typed("999.899998999999999")).unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="999.899998999999999""#);
    }

    #[test]
    fn a_valid_ties_to_even_f32_prefill_keeps_its_spelling() {
        for (step, value, expected) in [(0.1, 1_234_567.0_f32 + 0.25, "1234567.2"), (0.01, 335_545.0_f32 + 0.125, "335545.12")] {
            let bounds = Bounds::new(0.0f32, 2_000_000.0).step(step);
            assert_eq!(bounds.read(&Entry::typed(expected)).unwrap().to_bits(), value.to_bits());
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            assert_eq!(out, format!(r#" value="{expected}""#));
        }
    }

    #[test]
    fn a_negative_halfway_f32_prefill_keeps_its_non_unit_grid_point() {
        let bounds = Bounds::new(-17_000.0f32, 0.0).step(0.000100003);
        let value = -8_686_085.0f32 / 1024.0;
        let expected = "-8482.504882812";
        assert_eq!(bounds.read(&Entry::typed(expected)).unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, format!(r#" value="{expected}""#));
    }

    #[test]
    fn an_estimate_can_choose_a_point_on_a_dense_grid() {
        let bounds = Bounds::new(0.005f32, 2e6).step(0.01);
        let value = 1_000_000.0_f32 + 0.125;
        assert_eq!("1000000.105".parse(), Ok(value));
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1000000.125""#);
        assert_eq!(bounds.read(&Entry::typed("1000000.125")).unwrap().to_bits(), value.to_bits());
    }

    #[test]
    fn a_prefill_does_not_choose_a_grid_point_with_different_bits() {
        let bounds = Bounds::new(0.025f32, 2e6).step(0.12);
        let value = 1_000_000.0_f32 + 0.0625;
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        // The two nearest grid points are 999999.985 and 1000000.105. Neither rounds to value.
        assert_eq!(out, r#" value="1000000.06""#);
    }

    #[test]
    fn a_nearby_minimum_with_more_places_is_not_the_ordinary_minimum() {
        for min in [0.3f32, 0.3f32.next_up(), 0.3f32.next_down(), -0.3, -0.3f32.next_up(), -0.3f32.next_down()] {
            let bounds = Bounds::new(min, 10.0).step(0.1);
            let mut out = String::new();
            bounds.input_value(&Entry::from(min)).write_attr(" value", &mut out);
            let written = min.to_string();
            assert_eq!(out, format!(r#" value="{written}""#));
            assert_eq!(bounds.read(&Entry::typed(&written)).unwrap().to_bits(), min.to_bits());
        }
        for min in [0.3f64, 0.3f64.next_up(), 0.3f64.next_down()] {
            let bounds = Bounds::new(min, 10.0).step(0.1);
            let mut out = String::new();
            bounds.input_value(&Entry::from(min)).write_attr(" value", &mut out);
            let written = min.to_string();
            assert_eq!(out, format!(r#" value="{written}""#));
            assert_eq!(bounds.read(&Entry::typed(&written)).unwrap().to_bits(), min.to_bits());
        }
    }

    #[test]
    fn a_prefill_uses_the_adjusted_cap_and_preserves_typed_text() {
        let cap = 1_000_000.0_f32;
        assert_eq!("1000000.03125".parse(), Ok(cap));
        let bounds = Bounds::new(0.03125f32, cap).step(1.0);
        assert_eq!(bounds.read(&Entry::typed("1000000.03125")), Some(cap));
        let mut out = String::new();
        bounds.input_value(&Entry::from(cap)).write_attr(" value", &mut out);
        bounds.input_value(&Entry::typed("001.2500")).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1000000.03125" value="001.2500""#);
    }

    #[test]
    fn a_native_cap_keeps_a_usable_lower_point_and_does_not_admit_the_next_float() {
        let cap = 1_000_000.44_f32;
        let bounds = Bounds::new(0.015_f32, cap).step(0.05);
        assert_eq!(bounds.read(&Entry::typed("1000000.415")), Some(cap));
        assert_eq!(bounds.read(&Entry::typed("1000000.465")), Some(cap));
        let mut out = String::new();
        bounds.render_attrs(&mut out);
        assert!(out.contains(r#" max="1000000.44""#), "{out}");

        let bounds = Bounds::new(0.21875_f32, cap).step(0.25);
        assert_eq!("1000000.46875".parse::<f32>(), Ok(cap.next_up()));
        assert_eq!(bounds.read(&Entry::typed("1000000.46875")), None);
        out.clear();
        bounds.render_attrs(&mut out);
        assert!(out.contains(r#" max="1000000.44""#), "{out}");
    }

    #[test]
    fn a_whole_cap_skips_only_an_on_grid_or_outside_step_on_a_small_grid() {
        let cap = 2_000_000.0;
        assert!(!f32_cap_needs_check(-0.5, cap, 0.25, 2)); // on grid
        assert!(!f32_cap_needs_check(0.025, cap, 0.12, 3)); // next is 0.065 above
        assert!(!f32_cap_needs_check(0.0626, cap, 0.5, 4));
        assert!(f32_cap_needs_check(0.0625, cap, 0.5, 4)); // exact upper midpoint
        assert!(f32_cap_needs_check(0.0624, cap, 0.5, 4));
    }

    #[test]
    fn a_fine_grid_keeps_the_exact_whole_cap_without_testing_both_neighbors() {
        let bounds = Bounds::new(1e-13_f32, 1000.0).step(1e-6);
        for point in ["999.9999990000001", "1000.0000000000001"] {
            assert_eq!(point.parse::<f32>(), Ok(bounds.max()));
        }
        assert!(!f32_cap_needs_check(bounds.min(), bounds.max(), bounds.step_size(), 13));
        let mut out = String::new();
        bounds.input_value(&Entry::from(5.0)).write_attr(" value", &mut out);
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" value="5.0000000000001" min="0.0000000000001" max="1000" step="0.000001""#);
    }

    #[test]
    fn prefill_grid_hints_keep_the_display_digits_and_scale() {
        let boundary = 9_007_199_254_740_992.0_f64;
        for value in [
            0.0,
            0.35,
            1.0,
            100_000.0,
            312_985.125,
            boundary.next_down(),
            boundary,
            boundary.next_up(),
            1e17,
            1e18,
            1e-18,
            f64::from_bits(1),
            f64::MAX,
            f64::INFINITY,
            f64::NAN,
        ] {
            for v in [value, -value] {
                let mut text = String::new();
                push_f64_hint::<true>(v, &mut text);
                assert_eq!(text, v.to_string());
                assert_eq!(Decimal::from_fixed_hint(&text, fraction_places(&text)), Decimal::from_display(&text), "{text}");
            }
        }
    }

    #[test]
    fn the_counted_f32_hints_match_the_full_decimal_reader() {
        let check = |v: f32| {
            for v in [v, -v] {
                let mut hint = String::new();
                crate::view::push_f32_hint(v, &mut hint);
                assert_eq!(hint, v.to_string());
                assert_eq!(Decimal::from_fixed_hint(&hint, fraction_places(&hint)), Decimal::from_display(&hint), "{hint}");
                assert_eq!(Decimal::from_f32_hint(v, &hint, fraction_places(&hint)), Decimal::from_display(&hint), "{hint}");
            }
        };
        check(312_985.0 + 0.125);
        for boundary in [1.0_f32 / 16_384.0, 16_777_216.0] {
            for v in [boundary.next_down(), boundary, boundary.next_up()] {
                check(v);
            }
        }
        // Short binary fractions are the possible ties between two shortest decimal spellings.
        for shift in 1..=16 {
            for odd in (1..256).step_by(2) {
                check((odd * 65_537) as f32 / (1 << shift) as f32);
            }
        }
        for biased in 0..=255 {
            for fraction in [0, 1, 0x345678, 0x7fffff] {
                check(f32::from_bits((biased << 23) | fraction));
            }
        }
        for scale in NATIVE_SCALES {
            let boundary = (4_194_304.0 / scale as f64) as f32;
            for v in [boundary.next_down(), boundary, boundary.next_up()] {
                check(v);
            }
        }
    }

    #[test]
    fn native_grid_scaling_matches_wide_floor_or_refuses_overflow() {
        let max = i128::from(i64::MAX);
        for digits in [1, -11, max / 10, max / 10 + 1, max, max + 1, -max - 1, -max - 2, i128::MAX] {
            for exponent in [-20, -18, -1, 0] {
                let decimal = Decimal { digits, exponent };
                for native in -18..=0 {
                    assert_eq!(decimal.native_floor_at(native), decimal.floor_at(native).and_then(|d| d.try_into().ok()));
                }
            }
        }
    }

    fn cap_covers_step(cap: f32, step: f32) -> bool {
        let hint = cap.to_string();
        Decimal::from_f32_hint(cap, &hint, fraction_places(&hint)).is_some_and(|drawn| drawn_cap_covers_step(cap, step, drawn))
    }

    #[test]
    fn a_fine_grid_keeps_the_nonwhole_cap_without_parsing_either_neighbor() {
        let bounds = Bounds::new(1e-13_f32, 1000.00006).step(1e-6);
        let mut out = String::new();
        bounds.input_value(&Entry::from(5.0)).write_attr(" value", &mut out);
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" value="5.0000000000001" min="0.0000000000001" max="1000.00006" step="0.000001""#);
        assert!(f32_cap_needs_check(bounds.min(), bounds.max(), bounds.step_size(), 13));
        assert!(cap_covers_step(bounds.max(), bounds.step_size()));
        for text in ["1000.0000600000001", "1000.0000590000001"] {
            assert_eq!(text.parse::<f32>().unwrap().to_bits(), bounds.max().to_bits());
            let digits = Decimal::from_display(text).unwrap().at(-13).unwrap();
            assert_eq!(scaled_interval(bounds.max(), 13)(digits as i64), Some(true));
        }
    }

    #[test]
    fn a_tight_grid_proof_uses_the_drawn_cap_and_defers_at_the_midpoint() {
        // A step down from the stored cap stays in its rounding interval.
        // A step down from its drawn spelling does not.
        let cap = 1000.00006_f32;
        let bounds = Bounds::new(1e-13_f32, cap).step(0.0000298);
        assert!(f32_cap_needs_check(bounds.min(), cap, bounds.step_size(), 13));
        assert!(!cap_covers_step(cap, bounds.step_size()));
        assert_eq!("1000.0000304000001".parse::<f32>(), Ok(cap.next_down()));
        assert_eq!("1000.0000602000001".parse::<f32>(), Ok(cap));
        let min = Decimal::from_display(&bounds.min().to_string()).unwrap();
        let step = Decimal::from_display(&bounds.step_size().to_string()).unwrap();
        let limit = 10u128.pow(f32::DIGITS - 1);
        assert!(step.at(-13).unwrap().unsigned_abs() >= limit);
        assert_eq!(short_grid_coefficients(min, step, limit), (true, true));
        assert_eq!(step.at(-13), Decimal::of(bounds.step_size()).unwrap().at(-13));
        assert!(cap.on_step(bounds.min(), bounds.step_size()));
        let mut out = String::new();
        bounds.render_attrs(&mut out);
        assert_eq!(out, r#" min="0.0000000000001" max="1000.0000602000001" step="0.0000298""#);

        // The width proof also defers here, but the actual lower neighbor fits.
        let step = 0.00003;
        assert!(!cap_covers_step(cap, step));
        assert_eq!("1000.0000500000001".parse::<f32>(), Ok(cap));
        out.clear();
        Bounds::new(bounds.min(), cap).step(step).render_attrs(&mut out);
        assert_eq!(out, r#" min="0.0000000000001" max="1000.00006" step="0.00003""#);

        for cap in [-2048.25_f32, 2048.25] {
            let half = (cap - cap.next_down()) * 0.5;
            // With step.next_up() == half, the exact sum equals the drawn cap.
            assert!(!cap_covers_step(cap, half.next_down()));
            assert!(cap_covers_step(cap, half.next_down().next_down()));
        }
        for cap in [0.0_f32, -0.0, f32::from_bits(1), f32::MIN, f32::MAX] {
            assert!(!cap_covers_step(cap, 1e-18));
        }
    }

    #[test]
    fn rounded_cap_midpoints_defer_ties_and_indistinguishable_coefficients() {
        // The midpoint between 1024 and its successor, at 14 decimal places.
        let midpoint = 102_400_006_103_515_625_i64;
        for sign in [-1, 1] {
            for (cap, even) in [(1024.0_f32, true), (1024.0_f32.next_up(), false)] {
                let cap = sign as f32 * cap;
                for offset in [-64_i64, 0, 1, 64] {
                    let digits = sign * (midpoint + offset);
                    let mut text = String::new();
                    Decimal { digits: i128::from(digits), exponent: -14 }.write_fixed(&mut text).unwrap();
                    let expected = text.parse::<f32>().unwrap().to_bits() == cap.to_bits();
                    assert_eq!(expected, if even { offset <= 0 } else { offset > 0 });
                    let decision = scaled_interval(cap, 14)(digits);
                    // Adding one grid unit rounds to the same f64 as the midpoint.
                    assert_eq!(decision, (offset.abs() == 64).then_some(expected), "{cap} {text}");
                }
            }
        }
        // A zero coefficient spells positive zero; an interval alone cannot
        // distinguish its bits from the negative cap's.
        for cap in [-0.0_f32, 0.0] {
            assert_eq!(scaled_interval(cap, 18)(0), None);
            assert_eq!("0.000000000000000000".parse::<f32>().unwrap().to_bits() == cap.to_bits(), cap.is_sign_positive());
        }
    }

    #[test]
    fn a_fine_origin_still_repairs_a_cap_up_to_its_even_upper_midpoint() {
        let cap = 2048.0_f32;
        for (min, step, upper, repairs) in [
            // Between the lower and upper half-spacings: the lower point misses.
            (1e-13_f32, 0.0001_f32, "2048.0000000000001", true),
            // 7,474,453 steps give 2048.000122 before adding the origin.
            (7.03125e-8, 0.000274, "2048.0001220703125", true),
            (7.03126e-8, 0.000274, "2048.0001220703126", false),
        ] {
            assert_eq!(upper.parse::<f32>(), Ok(if repairs { cap } else { cap.next_up() }));
            let mut out = String::new();
            Bounds::new(min, cap).step(step).render_attrs(&mut out);
            let expected = if repairs { upper } else { "2048" };
            assert_eq!(out, format!(r#" min="{min}" max="{expected}" step="{step}""#));
        }
    }

    #[test]
    fn native_cap_and_prefill_match_decimal_neighbors_across_f32_spacings() {
        // Reference the two adjacent drawn points with decimal arithmetic and the
        // actual parser and handler, without the spacing or binary midpoint shortcuts.
        fn reference(bounds: Bounds<f32>) -> Option<String> {
            let Bounds { min, max, step } = bounds;
            if !(min < max && step > 0.0) {
                return None;
            }
            let drawn = |v: f32| Decimal::from_display(&v.to_string());
            let (from, gap, cap) = (drawn(min)?, drawn(step)?, drawn(max)?);
            let e = from.exponent.min(gap.exponent);
            if e < -18 {
                return None;
            }
            let (from, gap) = (from.at(e)?, gap.at(e)?);
            if from.abs() >= NATIVE_DECIMAL_LIMIT || !(1..NATIVE_DECIMAL_LIMIT).contains(&gap) {
                return None;
            }
            let k = cap.floor_at(e)?.checked_sub(from)?.div_euclid(gap);
            if k < 0 {
                return None;
            }
            let read = |k: i128| {
                let distance = k.checked_mul(gap)?;
                let digits = from.checked_add(distance)?;
                if distance >= NATIVE_DECIMAL_LIMIT || digits.unsigned_abs() >= NATIVE_DECIMAL_LIMIT as u128 {
                    return None;
                }
                let mut text = String::new();
                Decimal { digits, exponent: e }.write_fixed(&mut text).unwrap();
                (text.parse::<f32>().unwrap().to_bits() == max.to_bits()).then_some(text)
            };
            if read(k).is_some() {
                return None;
            }
            read(k.checked_add(1)?).filter(|_| bounds.holds(max))
        }
        let mut adjusted = [0; 2];
        for (min, step) in [
            (0.0, 0.05),
            (0.25, 0.1),
            (0.025, 0.12),
            (0.0624, 0.5),
            (0.0625, 0.5),
            (0.0626, 0.5),
            (0.5, 1.0),
            (-1_010_000.25, 0.1),
            (-2e7, 3.0),
            (-0.015, 0.05),
            (0.03125, 1.0),
            (0.35, 1.0),
            (-0.031250004, 0.25),
            (-1e17, 0.01),
            (-1e-19, 1e-18),
            (1e-18, 0.125),
            (-1e-15, 7e-15),
            (-1e30, 1e-9),
        ] {
            for center in [0.0_f32, 0.125, 10.0, 999.999, 83886.08, 524288.0, 1e6, 2e6, 8388608.0, 16777216.0, 1e18] {
                for sign in [-1.0, 1.0] {
                    let mut max = center * sign;
                    for _ in 0..10 {
                        max = max.next_down();
                    }
                    for _ in 0..21 {
                        let bounds = Bounds::new(min, max).step(step);
                        let expected = reference(bounds);
                        let mut out = String::new();
                        bounds.render_attrs(&mut out);
                        assert_eq!(
                            out,
                            format!(" min=\"{min}\" max=\"{}\" step=\"{step}\"", expected.as_deref().unwrap_or(&max.to_string()))
                        );
                        if let Some(text) = expected {
                            adjusted[usize::from(max < 0.0)] += 1;
                            out.clear();
                            max.write_stepped_value(&bounds, &mut out);
                            assert_eq!(out, text, "{bounds:?}");
                        }
                        max = max.next_up();
                    }
                }
            }
        }
        assert!(adjusted.into_iter().all(|n| n > 0));
    }

    #[test]
    fn a_prefill_keeps_the_ordinary_spelling_when_grid_digits_exceed_browser_precision() {
        let bounds = Bounds::new(-5e-19f64, 2.0).step(1e-11);
        let value = 1.0f64;
        assert_eq!("9999999999999999995e-19".parse::<f64>().unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="1.00000000000""#);
        assert_eq!(bounds.read(&Entry::typed("1.00000000000")).unwrap().to_bits(), value.to_bits());
    }

    #[test]
    fn a_prefill_does_not_replace_a_fixed_spelling_with_an_exponent() {
        let bounds = Bounds::new(1e-19f64, 2.0).step(1e-18);
        let value = 0.009007199254740991f64;
        assert_eq!("90071992547409911e-19".parse::<f64>().unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="0.009007199254740991""#);
        assert_eq!(bounds.read(&Entry::typed("0.009007199254740991")).unwrap().to_bits(), value.to_bits());
    }

    #[test]
    fn a_prefill_at_a_tiny_minimum_outside_fixed_precision_keeps_step_formatting() {
        let bounds = Bounds::new(1e-20f64, 2.0).step(1e-19);
        let mut out = String::new();
        bounds.input_value(&Entry::from(1e-20)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="0.0000000000000000000""#);
        assert_eq!(bounds.read(&Entry::typed("1e-20")), Some(1e-20));
    }

    #[test]
    fn a_prefill_can_reach_the_fixed_precision_boundary_or_cross_zero() {
        for (bounds, value, expected) in [
            (Bounds::new(1e-18f64, 2.0).step(1e-17), 11e-18f64, "0.000000000000000011"),
            (Bounds::new(-0.5, 2.0).step(1.0), 0.5, "0.5"),
            (Bounds::new(-1.5, 2.0).step(1.0), -0.5, "-0.5"),
        ] {
            let mut out = String::new();
            bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
            assert_eq!(out, format!(r#" value="{expected}""#));
            assert_eq!(bounds.read(&Entry::typed(expected)).unwrap().to_bits(), value.to_bits());
        }
    }

    #[test]
    fn a_prefill_checks_native_precision_of_the_distance_as_well_as_the_point() {
        let bounds = Bounds::new(-500.00000000000006f64, 10_000.0).step(1e-13);
        let value = 9_501.0f64;
        assert_eq!("9500.99999999999994".parse::<f64>().unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="9501.0000000000000""#);
    }

    #[test]
    fn a_prefill_does_not_search_a_grid_outside_fixed_precision() {
        let value = "17.014118346046924".parse::<f64>().unwrap();
        let bounds = Bounds::new(1e-37, 20.0).step(1e-15);
        let from = Decimal::of(1e-37f64).unwrap();
        let gap = Decimal::of(1e-15f64).unwrap();
        assert!(Decimal::of(value).unwrap().steps_from(from, gap).is_none());
        let shown = "170141183460469230000000000000000000001e-37";
        assert_eq!(shown.parse::<f64>().unwrap().to_bits(), value.to_bits());
        let mut out = String::new();
        bounds.input_value(&Entry::from(value)).write_attr(" value", &mut out);
        assert_eq!(out, r#" value="17.014118346046924""#);
        assert_eq!(bounds.read(&Entry::typed("17.014118346046924")).unwrap().to_bits(), value.to_bits());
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
        let shown = |value: f64, step| {
            let mut out = String::new();
            value.write_stepped_value(&Bounds::new(0.0, 100.0).step(step), &mut out);
            out
        };
        assert_eq!(shown(12.5, 0.01), "12.50");
        assert_eq!(shown(0.5, 0.1), "0.5");
        assert_eq!(shown(3.0, 1.0), "3");
        let mut integer = String::new();
        7u32.write_stepped_value(&Bounds::new(0, 10), &mut integer);
        assert_eq!(integer, "7");
    }
}
