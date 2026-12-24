//! Markup in Rust: [`html!`], [`component`] and the [`Render`] trait.
//!
//! `html!` reads like JSX and compiles to string pushes: static markup is merged into one
//! `push_str` per run at compile time, expressions are escaped as they are written, and nothing
//! is rendered until the response is built. A view is a value that implements [`Render`]; a
//! component is a function that returns one, or a struct from [`component`].
//!
//! ```ignore
//! use corten::prelude::*;
//!
//! #[component]
//! fn PriceRow<'a>(card: &'a Card, highlight: bool) -> impl Render {
//!     html! {
//!         <tr class={highlight.then_some("hot")}>
//!             <td>{card.name}</td>
//!             <td class="price" data-id={card.id}>{card.price}</td>
//!         </tr>
//!     }
//! }
//!
//! fn price_table(cards: &[Card]) -> impl Render + '_ {
//!     html! {
//!         <table>
//!             for card in cards { <PriceRow card={card} highlight={card.price_cents > 50_000} /> }
//!             if cards.is_empty() { <tr><td colspan="2">"Nothing to watch yet."</td></tr> }
//!         </table>
//!     }
//! }
//! ```
//!
//! Syntax:
//!
//! - Text is a string literal: `"Price"`. Source whitespace between tags is never output.
//! - `{expr}` prints an expression, escaped: anything that implements [`Render`] (strings,
//!   numbers, `Option`, other views) or else `Display`. [`raw`] prints trusted HTML as is.
//! - Attributes: `class="x"`, `required`, `href={url::Item { id: &item.id }}` (a link is a route,
//!   [`crate::route`]), `aria-label={("Remove ", &item.name)}` (a tuple prints its parts in order,
//!   without building a string). A `bool` value prints the bare name when true and nothing when
//!   false, but in `value`, which is text in HTML, the word `true` or `false`; `None` leaves the attribute out. `{..attrs}` spreads an [`Attrs`] value
//!   (`<input {..e.aria(field)}>`, [`crate::Errors::within`]). A path in the app written as text in
//!   a URL attribute (`href="/items"`) does not compile: see [`html!`].
//! - `for`, `if`/`else`, `match` and `let` are written as in Rust, with markup in their braces.
//! - `class={..}` takes a list: a class constant of the component's stylesheet (`class={Title}`,
//!   see [`crate::style`]), utility classes, text, an `Option` of one, or a tuple of them, joined
//!   with spaces; an empty list leaves the attribute out.
//! - In a component with a script ([`crate::script`]), `ref={save}` names an element for its
//!   handlers and `on:click={js::confirm(event, dialog)}` calls one of them.
//! - A view owns what it uses and renders once, so it can be returned from a function and markup
//!   can move or match the values it captured. A view lent to a prop inside another view
//!   (`action={&html! { .. }}`) or to a call in its markup (`{f(&html! { .. })}`) renders inside it, so it borrows what it uses and the rest of the
//!   markup can read the same locals.
//! - `<Card title="x" compact>children</Card>` builds the struct `Card` (from [`component`] or
//!   written by hand) with those fields, `compact` meaning `compact: true`, and the children in
//!   its `children` field. A missing or misspelled prop is a compile error.
//! - Void elements (`<input>`, `<br>`, `<img>`, ...) need no closing tag; other elements close
//!   with `</name>` or `/>`. `<>...</>` groups nodes. `<!DOCTYPE html>` is allowed.
//! - Literal text inside `<script>` and `<style>` is raw in HTML, escaped in foreign content,
//!   and must not contain `<` or `&` when the context is unknown.
//! - An element written inside one whose content a browser parsing HTML reads as text
//!   (`<textarea>`, an HTML `<title>`, `<script>`, `<style>`), or one a browser takes out of an
//!   `<svg>` (`<div>`, `<p>`) written straight into it, does not compile: see [`html!`].

use std::{
    borrow::Cow,
    cell::Cell,
    fmt,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

/// Something that writes HTML. Strings and numbers escape themselves; views from `html!` write
/// their markup.
#[diagnostic::on_unimplemented(
    note = "if `{Self}` is a look (it returns `impl ClassList`), write it as the classes of the element it styles: `class={{{Self} {{ .. }}}}`"
)]
pub trait Render {
    fn render(&self, out: &mut String);

    /// Renders into a new string.
    fn to_html(&self) -> String {
        let mut out = String::new();
        self.render(&mut out);
        out
    }
}

/// An element id as a type, from `#[derive(Id)]`: the markup that renders an element and the
/// patch that replaces or removes it name it the same way, so they cannot drift.
///
/// A unit struct is one element; a struct holding a key is one per key. The id is the type's
/// name without a trailing `Id`, in kebab case, then the key (a library's ids start with its
/// prefix, `ui-`). Ids print with `id={..}`, and anywhere an attribute names an element:
/// `for`, `popovertarget`, `commandfor`, `aria-controls`.
///
/// ```
/// use corten::{prelude::*, view::{Id, Remove}};
///
/// #[derive(Id)]
/// struct RowId<'a>(&'a str);
///
/// #[derive(Id)]
/// struct DeskStatusId;
///
/// let row = html! { <tr id={RowId("i7")}><td>"Lamp"</td></tr> };
/// assert_eq!(row.to_html(), r#"<tr id="row-i7"><td>Lamp</td></tr>"#);
/// let status = html! { <div role="status"><p id={DeskStatusId}>"Saved"</p></div> };
/// assert_eq!(status.to_html(), r#"<div role="status"><p id="desk-status">Saved</p></div>"#);
/// assert_eq!(html! { {Remove(RowId("i7"))} }.to_html(), r#"<template id="row-i7" data-remove></template>"#);
/// ```
///
/// Two ids with the same name in one program fail to build (each name is a linker symbol,
/// `corten__two_ids_are__row`, which the error names), in two crates too once a debug build
/// writes both. A
/// library's ids (a crate with `[package.metadata.corten] scripts = "prefix"`) are told apart by
/// version too, so two incompatible versions of one library still build together. Their ids are
/// the same in the page, so render only one of them on a page. In one crate `cargo check` reports
/// the pair too, at both (E0428, the name `corten__two_ids_are__row` defined twice):
///
/// ```compile_fail,E0428
/// mod grid {
///     #[derive(corten::view::Id)]
///     pub struct RowId<'a>(pub &'a str);
/// }
/// mod list {
///     #[derive(corten::view::Id)]
///     pub struct RowId<'a>(pub &'a str);
/// }
/// fn main() {}
/// ```
///
/// An id holds one key, or none:
///
/// ```compile_fail
/// #[derive(corten::view::Id)]
/// struct CellId<'a> { row: &'a str, column: u8 }
/// ```
///
/// A component that renders an element for its parent takes the id as a prop of any id type,
/// so the parent names it once and points a button at it (`commandfor`, `for`):
///
/// ```
/// use corten::{prelude::*, view::Id};
///
/// #[component]
/// fn Confirm<I: Id>(id: I, title: &'static str) -> impl Render {
///     html! { <dialog id={id}><h2>{title}</h2></dialog> }
/// }
///
/// #[derive(Id)]
/// struct ArchiveDialogId;
///
/// let page = html! {
///     <button type="button" command="show-modal" commandfor={ArchiveDialogId}>"Archive"</button>
///     <Confirm id={ArchiveDialogId} title="Archive?" />
/// };
/// assert_eq!(
///     page.to_html(),
///     r#"<button type="button" command="show-modal" commandfor="archive-dialog">Archive</button><dialog id="archive-dialog"><h2>Archive?</h2></dialog>"#
/// );
/// // A keyed id, borrowed, works the same.
/// #[derive(Id)]
/// struct RowDialogId<'a>(&'a str);
/// let row = RowDialogId("i7");
/// assert_eq!(html! { <Confirm id={&row} title="Edit?" /> }.to_html(), r#"<dialog id="row-dialog-i7"><h2>Edit?</h2></dialog>"#);
/// ```
///
/// Such a prop does not take text:
///
/// ```compile_fail
/// use corten::{prelude::*, view::Id};
///
/// #[component]
/// fn Confirm<I: Id>(id: I) -> impl Render {
///     html! { <dialog id={id}></dialog> }
/// }
///
/// let page = html! { <Confirm id="archive-dialog" /> };
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an element id",
    label = "an element id is a `#[derive(Id)]` type, like `RowId(&item.id)`"
)]
pub trait Id: AttrValue + Render {
    /// The id without its key: `"row"`.
    const NAME: &'static str;
    /// Writes the id (escaped for an attribute).
    fn write_id(&self, out: &mut String);
}

pub use corten_macros::Id;

impl<T: Id + ?Sized> Id for &T {
    const NAME: &'static str = T::NAME;
    fn write_id(&self, out: &mut String) {
        (**self).write_id(out)
    }
}

/// For each byte, 0 when it is written as is, else the index of its entity in `ENTITIES` plus one.
static ESCAPES: [u8; 256] = {
    let mut table = [0u8; 256];
    table[b'&' as usize] = 1;
    table[b'<' as usize] = 2;
    table[b'>' as usize] = 3;
    table[b'"' as usize] = 4;
    table[b'\'' as usize] = 5;
    table
};
const ENTITIES: [&str; 5] = ["&amp;", "&lt;", "&gt;", "&quot;", "&#39;"];

/// Appends `text` to `out`, escaped for HTML text and double-quoted attribute values.
#[inline]
pub fn escape_into(text: &str, out: &mut String) {
    // Most text has nothing to escape; a short string is one test (`next_escaped` would check
    // anything under eight bytes one byte at a time). The loop is a function of its own, so text
    // with nothing to escape does not save and restore the registers the loop needs.
    if crate::ascii::any(text.as_bytes(), crate::ascii::html) {
        escape_each(text, out)
    } else {
        out.push_str(text)
    }
}

/// [`escape_into`] for text that may have a byte to escape.
#[inline(never)]
fn escape_each(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let mut start = 0;
    while let Some(i) = next_escaped(bytes, start) {
        out.push_str(&text[start..i]);
        out.push_str(ENTITIES[ESCAPES[bytes[i] as usize] as usize - 1]);
        start = i + 1;
    }
    out.push_str(&text[start..]);
}

/// Appends `out[range]` to `out`, escaped as [`escape_into`] writes it, copying from within
/// `out` rather than through a string of its own.
pub(crate) fn escape_from_within(out: &mut String, range: std::ops::Range<usize>) {
    let mut start = range.start;
    while let Some(i) = next_escaped(&out.as_bytes()[..range.end], start) {
        let entity = ENTITIES[ESCAPES[out.as_bytes()[i] as usize] as usize - 1];
        out.extend_from_within(start..i);
        out.push_str(entity);
        start = i + 1;
    }
    out.extend_from_within(start..range.end);
}

/// The index of the first byte from `from` on that `escape_into` replaces. Most text has none, so
/// it skips eight bytes at a time while none of them is one, and finds it in those eight with the
/// table.
#[inline]
fn next_escaped(bytes: &[u8], from: usize) -> Option<usize> {
    let escaped = |chunk: &[u8]| chunk.iter().position(|&byte| ESCAPES[byte as usize] != 0);
    let mut i = from;
    while let Some(chunk) = bytes.get(i..i + 8) {
        // The word test can also stop at a `#`; the table then finds nothing and the skip goes on.
        if crate::ascii::html(u64::from_le_bytes(chunk.try_into().expect("eight bytes"))) {
            if let Some(at) = escaped(chunk) {
                return Some(i + at);
            }
        }
        i += 8;
    }
    escaped(&bytes[i..]).map(|at| i + at)
}

/// `value`'s `Display` output, escaped, without an intermediate string.
pub fn escape_display(value: &(impl fmt::Display + ?Sized), out: &mut String) {
    struct Escaping<'a>(&'a mut String);
    impl fmt::Write for Escaping<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            escape_into(s, self.0);
            Ok(())
        }
    }
    let _ = fmt::write(&mut Escaping(out), format_args!("{value}"));
}

impl Render for str {
    #[inline]
    fn render(&self, out: &mut String) {
        escape_into(self, out)
    }
}

impl Render for String {
    #[inline]
    fn render(&self, out: &mut String) {
        escape_into(self, out)
    }
}

impl Render for Cow<'_, str> {
    fn render(&self, out: &mut String) {
        escape_into(self, out)
    }
}

impl Render for char {
    fn render(&self, out: &mut String) {
        escape_into(self.encode_utf8(&mut [0; 4]), out)
    }
}

impl<T: Render + ?Sized> Render for &T {
    #[inline]
    fn render(&self, out: &mut String) {
        (**self).render(out)
    }

    /// The view's own, so a view passed by reference keeps its size.
    fn to_html(&self) -> String {
        (**self).to_html()
    }
}

impl<T: Render + ?Sized> Render for Box<T> {
    fn render(&self, out: &mut String) {
        (**self).render(out)
    }

    fn to_html(&self) -> String {
        (**self).to_html()
    }
}

impl<T: Render + ?Sized> Render for Rc<T> {
    fn render(&self, out: &mut String) {
        (**self).render(out)
    }
}

impl<T: Render + ?Sized> Render for Arc<T> {
    fn render(&self, out: &mut String) {
        (**self).render(out)
    }
}

/// Nothing for `None`.
impl<T: Render> Render for Option<T> {
    fn render(&self, out: &mut String) {
        if let Some(value) = self {
            value.render(out)
        }
    }

    /// The view's own, so an optional view keeps its size.
    fn to_html(&self) -> String {
        self.as_ref().map_or_else(String::new, Render::to_html)
    }
}

/// Each item in order.
impl<T: Render> Render for [T] {
    fn render(&self, out: &mut String) {
        for item in self {
            item.render(out)
        }
    }
}

impl<T: Render> Render for Vec<T> {
    fn render(&self, out: &mut String) {
        self.as_slice().render(out)
    }
}

impl Render for () {
    fn render(&self, _: &mut String) {}
}

/// Each part in order, without building a string: `aria-label={("Remove ", &item.name)}`.
macro_rules! tuples {
    ($(($($name:ident),+)),*) => {$(
        impl<$($name: Render),+> Render for ($($name,)+) {
            #[allow(non_snake_case)]
            fn render(&self, out: &mut String) {
                let ($($name,)+) = self;
                $($name.render(out);)+
            }
        }

        impl<$($name: Render),+> AttrValue for ($($name,)+) {
            fn write_attr(&self, name: &str, out: &mut String) {
                quoted(name, self, out)
            }
        }
    )*};
}
tuples!((A, B), (A, B, C), (A, B, C, D));

/// The decimal digits of `n`, for the `Render` of each integer type of up to 64 bits and for such
/// an integer as a message's argument (`u128` and `i128` are written through `Display`).
///
/// Always inlined: as a call, at the two `u32` render sites of the page `bench/request-cost`
/// counts, each integer cost six registers saved and restored, and loads after it of the string's
/// length and capacity and of the markup written next. Other callers' cost was not counted.
#[inline(always)]
pub(crate) fn push_u64(mut n: u64, out: &mut String) {
    // Up to three digits, most of a page's counts and quantities: written with no buffer, a digit
    // and a pair at most.
    if n < 1_000 {
        let n = n as u16;
        if n >= 100 {
            out.push(char::from(b'0' + (n / 100) as u8));
            out.push_str(crate::ascii::pair((n % 100) as u8));
        } else if n >= 10 {
            out.push_str(crate::ascii::pair(n as u8));
        } else {
            out.push(char::from(b'0' + n as u8));
        }
        return;
    }
    // Two digits per division, lowest first, then written highest first as two-digit text: one
    // `push_str` a pair, whose text was checked once when the table was made, in place of a `push`
    // a digit. Rust 1.98's `NumBuffer` is faster for long numbers but measured no faster on a page
    // (#1089).
    let mut pairs = [0u8; 10];
    let mut len = 0;
    while n >= 100 {
        pairs[len] = (n % 100) as u8;
        n /= 100;
        len += 1;
    }
    out.reserve(2 * len + 2);
    if n >= 10 {
        out.push_str(crate::ascii::pair(n as u8));
    } else {
        out.push(char::from(b'0' + n as u8));
    }
    for &pair in pairs[..len].iter().rev() {
        out.push_str(crate::ascii::pair(pair));
    }
}

macro_rules! unsigned {
    ($($t:ty),*) => {$(
        impl Render for $t {
            #[inline]
            fn render(&self, out: &mut String) {
                push_u64(*self as u64, out)
            }
        }
    )*};
}
unsigned!(u8, u16, u32, u64, usize);

macro_rules! signed {
    ($($t:ty),*) => {$(
        impl Render for $t {
            #[inline]
            fn render(&self, out: &mut String) {
                if *self < 0 {
                    out.push('-');
                }
                push_u64(self.unsigned_abs() as u64, out)
            }
        }
    )*};
}
signed!(i8, i16, i32, i64, isize);

// Digits and `-`: nothing to escape, so written as they are.
macro_rules! display {
    ($($t:ty),*) => {$(
        impl Render for $t {
            fn render(&self, out: &mut String) {
                let _ = fmt::Write::write_fmt(out, format_args!("{self}"));
            }
        }
    )*};
}
display!(u128, i128);

impl Render for f32 {
    fn render(&self, out: &mut String) {
        let _ = fmt::Write::write_fmt(out, format_args!("{self}"));
    }
}

/// A stepped bound checks the digits of this exact Display spelling. Below 2^24,
/// integers are exact and any tie between shortest decimals must be fractional.
/// Widen only for the tie check: format the original binary32, not its f64 value.
pub(crate) fn push_f32_hint(value: f32, out: &mut String) {
    // A nonzero binary fraction below 2^-14 needs at least 5^15 in its exact
    // decimal coefficient, more than the ten digits a shortest midpoint can have.
    if value.abs() < 1.0 / 16_384.0 {
        return push_float(value, out);
    }
    if value.abs() < 16_777_216.0 {
        let whole = value as i32;
        if (whole as f32).to_bits() == value.to_bits() {
            return whole.render(out);
        }
        // Binary32 needs at most nine shortest digits; their exact midpoint has at most ten.
        if !may_tie(f64::from(value), 10u128.pow(10)) {
            return push_float(value, out);
        }
    }
    value.render(out);
}

impl Render for f64 {
    #[inline]
    fn render(&self, out: &mut String) {
        if may_tie(*self, 10u128.pow(19)) {
            let _ = fmt::Write::write_fmt(out, format_args!("{self}"));
        } else {
            push_float(*self, out)
        }
    }
}

/// True when `value` might lie exactly halfway between its two nearest shortest forms, where
/// zmij keeps the even digit and `Display` rounds up (`312985.125f32` is `312985.12` to one and
/// `312985.13` to the other), or be too large to check. A tie needs an exact decimal of at most
/// 18 significant digits ending in 5 at least two places after the point: a short binary
/// fraction (`x.25`, `n / 2048`). The binary32 caller supplies its smaller coefficient limit.
/// Prices and other decimals are never exact in binary, so they
/// stay on the fast path.
fn may_tie(value: f64, coefficient_limit: u128) -> bool {
    if !value.is_finite() || value == 0.0 {
        return false;
    }
    if value.abs() >= 9_007_199_254_740_992.0 {
        return true;
    }
    let bits = value.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let (mantissa, exponent) = if biased == 0 { (fraction, -1074) } else { (fraction | (1 << 52), biased - 1075) };
    let zeros = mantissa.trailing_zeros();
    // `value` is `odd * 2^exponent` exactly, so its decimal is `odd * 5^-exponent` digits long.
    let (odd, exponent) = (mantissa >> zeros, exponent + zeros as i32);
    if exponent > -2 {
        return false;
    }
    exponent >= -27 && u128::from(odd) * 5u128.pow(exponent.unsigned_abs()) < coefficient_limit
}

/// Writes `value` as its `Display` does (unless `may_tie`): the shortest digits that read back
/// as the same value, never an exponent, no `.0` on a whole number, `NaN`, `inf` and `-inf`.
/// The digits come from zmij (a dependency with none of its own), several times faster
/// than `core::fmt`'s float path; zmij writes `1e+21` and `3.0` where `Display` writes
/// `1000000000000000000000` and `3`, so the digits are laid out again here.
fn push_float(value: impl zmij::Float, out: &mut String) {
    let mut buffer = zmij::Buffer::new();
    let text = buffer.format(value);
    let Some((mantissa, exponent)) = text.split_once('e') else {
        out.push_str(text.strip_suffix(".0").unwrap_or(text));
        return;
    };
    let exponent: i32 = exponent.parse().expect("zmij writes a decimal exponent");
    let (sign, mantissa) = mantissa.strip_prefix('-').map_or(("", mantissa), |rest| ("-", rest));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    // At most 17 significant digits, the first before the point.
    let mut digits = [0u8; 24];
    let count = whole.len() + fraction.len();
    digits[..whole.len()].copy_from_slice(whole.as_bytes());
    digits[whole.len()..count].copy_from_slice(fraction.as_bytes());
    let digits = std::str::from_utf8(&digits[..count]).expect("ASCII digits");
    // How many digits come before the decimal point.
    let point = whole.len() as i32 + exponent;
    out.push_str(sign);
    if point <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', point.unsigned_abs() as usize));
        out.push_str(digits);
    } else if point as usize >= count {
        out.push_str(digits);
        out.extend(std::iter::repeat_n('0', point as usize - count));
    } else {
        out.push_str(&digits[..point as usize]);
        out.push('.');
        out.push_str(&digits[point as usize..]);
    }
}

/// An attribute value. `true` prints the bare name and `false` nothing, but in `value`, which HTML
/// reads as text, they are the words `true` and `false`, as a form's `bool` field reads them, on a
/// custom element too (`value={on.then_some("")}` is there or not); `None` leaves the attribute out;
/// text, numbers and `#[derive(UrlValue)]` enums print ` name="value"`, escaped.
/// Types that implement only `Display` work in an `html!` attribute too, but not inside an
/// `Option` (`Option<T>` needs `T: AttrValue`): write `.map(|v| v.to_string())` for one.
pub trait AttrValue {
    /// Writes ` name="value"` (`name` already has its leading space), or nothing.
    fn write_attr(&self, name: &str, out: &mut String);
}

pub(crate) fn quoted(name: &str, value: &(impl Render + ?Sized), out: &mut String) {
    out.push_str(name);
    out.push_str("=\"");
    value.render(out);
    out.push('"');
}

impl AttrValue for bool {
    #[inline]
    fn write_attr(&self, name: &str, out: &mut String) {
        if name.eq_ignore_ascii_case(" value") {
            out.push_str(name);
            out.push_str(if *self { "=\"true\"" } else { "=\"false\"" });
        } else if *self {
            out.push_str(name)
        }
    }
}

impl<T: AttrValue> AttrValue for Option<T> {
    fn write_attr(&self, name: &str, out: &mut String) {
        if let Some(value) = self {
            value.write_attr(name, out)
        }
    }
}

impl<T: AttrValue + ?Sized> AttrValue for &T {
    fn write_attr(&self, name: &str, out: &mut String) {
        (**self).write_attr(name, out)
    }
}

macro_rules! attr_text {
    ($($t:ty),*) => {$(
        impl AttrValue for $t {
            #[inline]
            fn write_attr(&self, name: &str, out: &mut String) {
                quoted(name, self, out)
            }
        }
    )*};
}
attr_text!(str, String, Cow<'_, str>, char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64);

/// Attributes spread into a start tag with `{..value}`.
///
/// A start tag that writes an attribute the spread's type writes as well (as [`aria`] writes
/// `aria-describedby`) does not compile, since a browser keeps an attribute's first value and
/// drops the rest:
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
///
/// #[derive(Id)]
/// struct SignUpId;
/// #[derive(Id)]
/// struct EmailHintId;
/// #[derive(Fields)]
/// struct SignUp { email: String }
///
/// let errors = Errors::new();
/// let e = errors.within(SignUpId);
/// let f = SignUp::FIELDS;
/// // The hint goes to `aria` instead: `{..e.aria(f.email).hint(&EmailHintId)}`.
/// let view = html! { <input name={f.email} aria-describedby={EmailHintId} {..e.aria(f.email)}> };
/// # let _ = view.to_html();
/// ```
///
/// [`aria`]: crate::form::Within::aria
pub trait Attrs {
    fn render_attrs(&self, out: &mut String);
}

impl<T: Attrs + ?Sized> Attrs for &T {
    fn render_attrs(&self, out: &mut String) {
        (**self).render_attrs(out)
    }
}

impl<T: Attrs> Attrs for Option<T> {
    fn render_attrs(&self, out: &mut String) {
        if let Some(attrs) = self {
            attrs.render_attrs(out)
        }
    }
}

#[doc(hidden)]
pub mod __private {
    #[doc(hidden)]
    pub trait Writes {
        type Static;
        const WRITES: &'static [&'static str];
    }
}
