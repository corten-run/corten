//! serde_json reading a type through a deserializer that counts what the value being read is
//! inside: how many types (each `Option` holding a value and each newtype is one, [`MAX_TYPES`]),
//! and how many arrays, objects and enums, whose reads past [`stack::FREE_LEVELS`] are refused by
//! the stack they have used ([`stack`]). serde_json bounds how deep arrays and objects nest (127
//! levels), but not the types a value is read through, which take no byte of their own, nor what a
//! level takes. Corten's reader never counts fewer types: it takes each array or object for one,
//! in place of an `Option` or newtype directly around it, and hands its count on where it leaves a
//! value to serde_json ([`Inside`]). Where that count is too high it gives up, and serde_json reads
//! the whole text again with the exact one.
//!
//! It counts what the readers hand to a type. A `Deserialize` that reads through a deserializer
//! it makes itself is outside the readers, and so outside the bound: serde's derive for an
//! `untagged`, internally tagged (`tag`) or adjacently tagged enum, or for a struct with a
//! `flatten` field, which keeps a copy of the value and reads it again (an adjacently tagged one
//! when its content comes before its tag), and one that reads a `Value` and then
//! `serde_json::from_value`, a string and then `serde_json::from_str`, or through
//! `IntoDeserializer`. `#[derive(FromJson)]` refuses `tag` and `flatten`, so a type that uses
//! them is read by serde, with `impl FromJson for T {}`; an app that uses any of these on a type
//! it reads from a request bounds that type's depth itself. (The struct with the `flatten` field
//! is itself read by the readers, so it is counted, and so are its fields that are not flattened.)

use serde::de::{self, DeserializeSeed, Deserializer, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};

use crate::stack;

/// How many types one JSON value may be read through inside one another (an `Option` holding a
/// value, a newtype), counted across the whole value: serde_json's own nesting limit, so a
/// tree of newtypes or optional fields that reads one level per array or object reads as deep
/// as serde_json reads it. Corten's reader stops at the same number, of types and levels together
/// (a transparent type is one to it too).
pub(crate) const MAX_TYPES: u8 = 128;

/// The refusal past [`MAX_TYPES`], which serde_json follows with the line and column.
const TOO_DEEP: &str = "a value nests at most 128 types deep";

/// The refusal past the bound on the stack a read uses ([`stack`]).
const TOO_LARGE: &str = "a value nested more than 8 levels deep is read with at most 1 MiB of stack";

/// What the value being read is inside, handed down by value: nothing is put back when a value ends.
/// One number, since it is handed on with every key and value: where the stack was in use to when the
/// read began ([`stack::At`]) in its high 32 bits, the types ([`MAX_TYPES`]) in the 16 under them, and
/// in the lowest 16 the arrays, objects and enums being read ([`stack::FREE_LEVELS`]), counted from
/// [`NONE`], of which serde_json's own bound on nesting allows 127, after at most 100 of Corten's
/// reader.
#[derive(Clone, Copy)]
pub(crate) struct Inside(u64);

const ONE_LEVEL: u64 = 1;
const ONE_TYPE: u64 = 1 << 16;
const START: u64 = 1 << 32;

/// The levels begin where the first one past [`stack::FREE_LEVELS`] passes 127, as the last of
/// [`MAX_TYPES`] does: one test of the bits from there up, in both counts, tells whether to look closer.
const NONE: u64 = 127 - stack::FREE_LEVELS as u64;
const PAST: u64 = 0xff80;

impl Inside {
    /// Inside nothing yet: a read begins here.
    pub(crate) fn begin() -> Self {
        Inside::of(stack::here(), 0, 0)
    }

    /// In `types` types and `levels` levels of a read that began at `start`.
    #[inline(always)]
    pub(crate) fn of(start: stack::At, types: u32, levels: u32) -> Self {
        Inside(start.0 as u64 * START + NONE + types as u64 * ONE_TYPE + levels as u64)
    }

    /// Where the read began.
    #[inline(always)]
    fn start(self) -> stack::At {
        stack::At((self.0 / START) as u32)
    }

    /// Inside what holds the value too, when that is an `Option` or a newtype (`HELD`), or `None`
    /// past [`MAX_TYPES`].
    #[inline(always)]
    fn one_type<const HELD: bool>(self) -> Option<Self> {
        if !HELD {
            return Some(self);
        }
        let inside = Inside(self.0 + ONE_TYPE);
        (inside.types() <= MAX_TYPES as u32).then_some(inside)
    }

    #[inline(always)]
    fn types(self) -> u32 {
        self.0 as u32 >> 16
    }

    /// The same, and one array, object or enum further in, or `None` past a bound.
    #[inline(always)]
    fn one_level<const HELD: bool>(self) -> Option<Self> {
        let inside = Inside(self.0 + ONE_LEVEL + if HELD { ONE_TYPE } else { 0 });
        // Of the types, the bit of 128 is set by the last one that may be: `further` tells.
        (inside.0 & ((PAST * ONE_LEVEL) | (PAST * ONE_TYPE)) == 0 || inside.further()).then_some(inside)
    }

    /// Whether a value past a free count may be read: within [`MAX_TYPES`] and, past
    /// [`stack::FREE_LEVELS`], the bound on the stack. Never inlined, so that the look is from below
    /// the whole frame of the level that asks.
    #[cold]
    #[inline(never)]
    fn further(self) -> bool {
        self.types() <= MAX_TYPES as u32 && (self.0 & PAST == 0 || stack::looks(self.start()))
    }

    /// The refusal of a value [`Inside::one_level`] refused.
    #[cold]
    fn refusal<E: de::Error, const HELD: bool>(self) -> E {
        refuse(if self.one_type::<HELD>().is_none() { TOO_DEEP } else { TOO_LARGE })
    }

    /// The same value, or `None` past the bound on the stack.
    #[inline(always)]
    fn checked(self) -> Option<Self> {
        (self.0 & PAST == 0 || self.further()).then_some(self)
    }
}

#[cold]
fn refuse<E: de::Error>(refusal: &'static str) -> E {
    E::custom(refusal)
}

/// Whether `error` is the refusal past [`MAX_TYPES`] or past the bound on the stack (not one a type
/// made and then let go of, followed by an error of its own), which a body answers as JSON nested
/// too deep.
#[cold]
pub(crate) fn refused(error: &serde_json::Error) -> bool {
    let text = error.to_string();
    error.classify() == serde_json::error::Category::Data && (text.starts_with(TOO_DEEP) || text.starts_with(TOO_LARGE))
}

/// `s` read by serde_json as a `T`, `inside` what Corten's reader read the text inside.
pub(crate) fn from_str<T: de::DeserializeOwned>(s: &str, inside: Inside) -> serde_json::Result<T> {
    let mut json = serde_json::Deserializer::from_str(s);
    let value = T::deserialize(Bounded::new(&mut json, inside))?;
    json.end()?;
    Ok(value)
}

/// `bytes` read by serde_json as a `T`.
pub(crate) fn from_slice<T: de::DeserializeOwned>(bytes: &[u8]) -> serde_json::Result<T> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(Bounded::new(&mut json, Inside::begin()))?;
    json.end()?;
    Ok(value)
}

/// `value` read as a `T`, as `serde_json::from_value` reads it: an agent tool's input.
#[cfg(any(feature = "agent", test))]
pub(crate) fn from_value<T: de::DeserializeOwned>(value: serde_json::Value) -> serde_json::Result<T> {
    T::deserialize(Bounded::new(value, Inside::begin()))
}

/// A deserializer whose `Option`s and newtypes are counted against [`MAX_TYPES`] and whose
/// arrays, objects and enums against the bound on the stack, and every value inside it (an element,
/// a key, a member, a variant's content) the same way. `HELD` is whether an `Option` or a newtype
/// holds the value: that one is counted where the value is an `Option`, a newtype, an array, an object
/// or an enum itself; one that holds a number or text, which ends there, needs only the look at
/// whether it may be read.
pub(crate) struct Bounded<D, const HELD: bool = false> {
    inner: D,
    inside: Inside,
}

impl<D> Bounded<D> {
    pub(crate) fn new(inner: D, inside: Inside) -> Self {
        Bounded { inner, inside }
    }
}

/// A visitor that reads what a value holds inside it.
struct Counted<V> {
    visitor: V,
    inside: Inside,
}

/// Each of `names`, a value that holds no other, handed to the inner deserializer as it is, or the
/// refusal when the `Option` or newtype that holds it is one more than [`MAX_TYPES`].
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline(always)]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            if HELD && self.inside.types() >= MAX_TYPES as u32 {
                return Err(refuse(TOO_DEEP));
            }
            self.inner.$name($($arg,)* visitor)
        }
    )*};
}

/// Each of `names`, an `Option` or a newtype, with its visitor counted.
macro_rules! forward_type {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline(always)]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            let inside = self.inside.one_type::<HELD>().ok_or_else(|| refuse(TOO_DEEP))?;
            self.inner.$name($($arg,)* Counted { visitor, inside })
        }
    )*};
}

/// Each of `names`, which may read an array, an object or an enum, likewise, inside the value it
/// makes, or the refusal past the bound on the stack. Counted here and not where the visitor is
/// called: that is in the middle of serde_json's own code, which then moves a large value once more
/// (measured).
macro_rules! forward_value {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline(always)]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            let inside = self.inside.one_level::<HELD>().ok_or_else(|| self.inside.refusal::<D::Error, HELD>())?;
            self.inner.$name($($arg,)* Counted { visitor, inside })
        }
    )*};
}

impl<'de, D: Deserializer<'de>, const HELD: bool> Deserializer<'de> for Bounded<D, HELD> {
    type Error = D::Error;

    forward! {
        deserialize_bool();
        deserialize_i8();
        deserialize_i16();
        deserialize_i32();
        deserialize_i64();
        deserialize_i128();
        deserialize_u8();
        deserialize_u16();
        deserialize_u32();
        deserialize_u64();
        deserialize_u128();
        deserialize_f32();
        deserialize_f64();
        deserialize_char();
        deserialize_str();
        deserialize_string();
        deserialize_unit();
        deserialize_unit_struct(name: &'static str);
        deserialize_identifier();
        deserialize_ignored_any();
    }

    forward_type! {
        deserialize_option();
        deserialize_newtype_struct(name: &'static str);
    }

    forward_value! {
        deserialize_any();
        deserialize_bytes();
        deserialize_byte_buf();
        deserialize_seq();
        deserialize_tuple(len: usize);
        deserialize_tuple_struct(name: &'static str, len: usize);
        deserialize_map();
        deserialize_struct(name: &'static str, fields: &'static [&'static str]);
        deserialize_enum(name: &'static str, variants: &'static [&'static str]);
    }

    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }
}

/// Each of `names` handed to the inner visitor as it is.
macro_rules! visit {
    ($($name:ident($ty:ty);)*) => {$(
        #[inline(always)]
        fn $name<E: de::Error>(self, v: $ty) -> Result<V::Value, E> {
            self.visitor.$name(v)
        }
    )*};
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Counted<V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.visitor.expecting(f)
    }

    visit! {
        visit_bool(bool);
        visit_i8(i8);
        visit_i16(i16);
        visit_i32(i32);
        visit_i64(i64);
        visit_i128(i128);
        visit_u8(u8);
        visit_u16(u16);
        visit_u32(u32);
        visit_u64(u64);
        visit_u128(u128);
        visit_f32(f32);
        visit_f64(f64);
        visit_char(char);
        visit_str(&str);
        visit_borrowed_str(&'de str);
        visit_string(String);
        visit_bytes(&[u8]);
        visit_borrowed_bytes(&'de [u8]);
        visit_byte_buf(Vec<u8>);
    }

    #[inline(always)]
    fn visit_none<E: de::Error>(self) -> Result<V::Value, E> {
        self.visitor.visit_none()
    }

    #[inline(always)]
    fn visit_unit<E: de::Error>(self) -> Result<V::Value, E> {
        self.visitor.visit_unit()
    }

    #[inline(always)]
    fn visit_some<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        self.visitor.visit_some(Bounded::<_, true> { inner: de, inside: self.inside })
    }

    #[inline(always)]
    fn visit_newtype_struct<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        self.visitor.visit_newtype_struct(Bounded::<_, true> { inner: de, inside: self.inside })
    }

    #[inline(always)]
    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_seq(Bounded::new(seq, self.inside))
    }

    #[inline(always)]
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_map(Bounded::new(map, self.inside))
    }

    #[inline(always)]
    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_enum(Bounded::new(data, self.inside))
    }
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Bounded<S> {
    type Value = S::Value;

    #[inline(always)]
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Bounded::new(de, self.inside))
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Bounded<A> {
    type Error = A::Error;

    #[inline(always)]
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, A::Error> {
        self.inner.next_element_seed(Bounded::new(seed, self.inside))
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Bounded<A> {
    type Error = A::Error;

    #[inline(always)]
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        self.inner.next_key_seed(Bounded::new(seed, self.inside))
    }

    #[inline(always)]
    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.next_value_seed(Bounded::new(seed, self.inside))
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: EnumAccess<'de>> EnumAccess<'de> for Bounded<A> {
    type Error = A::Error;
    type Variant = Bounded<A::Variant>;

    #[inline(always)]
    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self::Variant), A::Error> {
        let inside = self.inside;
        let (value, variant) = self.inner.variant_seed(Bounded::new(seed, inside))?;
        Ok((value, Bounded::new(variant, inside)))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Bounded<A> {
    type Error = A::Error;

    #[inline(always)]
    fn unit_variant(self) -> Result<(), A::Error> {
        self.inner.unit_variant()
    }

    #[inline(always)]
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.newtype_variant_seed(Bounded::new(seed, self.inside))
    }

    #[inline(always)]
    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        let inside = self.inside.checked().ok_or_else(|| refuse(TOO_LARGE))?;
        self.inner.tuple_variant(len, Counted { visitor, inside })
    }

    #[inline(always)]
    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, A::Error> {
        let inside = self.inside.checked().ok_or_else(|| refuse(TOO_LARGE))?;
        self.inner.struct_variant(fields, Counted { visitor, inside })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use serde::Deserialize;

    use super::*;

    /// Inside nothing yet.
    fn start() -> Inside {
        Inside::begin()
    }

    /// Inside `types` types.
    fn in_types(types: u8) -> Inside {
        Inside::of(stack::here(), types as u32, 0)
    }

    #[derive(Deserialize, Debug)]
    struct Linked(#[allow(dead_code)] Option<Box<Linked>>);

    #[derive(Deserialize, Debug)]
    struct Boxed(#[allow(dead_code)] Box<Boxed>);

    /// Two types to an array, and it ends where the text does: without the bound a deep one reads.
    #[derive(Deserialize, Debug)]
    struct Tree(#[allow(dead_code)] Option<Vec<Tree>>);

    /// One array past the bound for a [`Tree`]: 130 types.
    fn past() -> String {
        "[".repeat(65) + &"]".repeat(65)
    }

    /// Values side by side are each counted from where they start.
    #[test]
    fn types_read_side_by_side_are_counted_from_where_they_start() {
        let many = format!("[{}]", vec!["1"; 1000].join(","));
        let read: Vec<Option<Option<u32>>> = from_str(&many, start()).expect("reads");
        assert_eq!(read.len(), 1000);
        let nested: Option<Option<Option<u32>>> = from_str("1", in_types(MAX_TYPES - 3)).expect("reads");
        assert_eq!(nested, Some(Some(Some(1))));
        let past = from_str::<Option<Option<Option<u32>>>>("1", in_types(MAX_TYPES - 2)).unwrap_err();
        assert!(past.to_string().contains("types deep"), "{past}");
    }

    /// A value read through itself is refused, from text and from a `Value`.
    #[test]
    fn a_value_read_through_itself_is_refused() {
        assert!(from_str::<Tree>(&past(), start()).unwrap_err().to_string().contains("types deep"));
        assert!(from_slice::<Tree>(past().as_bytes()).unwrap_err().to_string().contains("types deep"));
        let value = serde_json::from_str(&past()).expect("a value");
        assert!(from_value::<Tree>(value).unwrap_err().to_string().contains("types deep"));
        for text in ["1", "null", "[1]", "{}", "\"x\""] {
            assert!(from_str::<Boxed>(text, start()).unwrap_err().to_string().contains("types deep"), "{text}");
        }
        assert!(from_str::<Linked>("1", start()).unwrap_err().to_string().contains("types deep"));
        assert!(from_slice::<Linked>(b"1").unwrap_err().to_string().contains("types deep"));
        assert!(from_value::<Linked>(serde_json::json!(1)).unwrap_err().to_string().contains("types deep"));
        assert!(from_value::<Boxed>(serde_json::json!({"a": 1})).unwrap_err().to_string().contains("types deep"));
        let none: Linked = from_str("null", start()).expect("an Option holding nothing ends it");
        assert!(none.0.is_none());
    }

    /// The refusal names the bound, and only it is the refusal.
    #[test]
    fn the_refusal_is_told_from_other_errors() {
        assert!(TOO_DEEP.contains(&MAX_TYPES.to_string()));
        assert!(refused(&from_str::<Tree>(&past(), start()).unwrap_err()));
        assert!(refused(&from_str::<Linked>("1", start()).unwrap_err()));
        assert!(!refused(&from_str::<u32>("\"x\"", start()).unwrap_err()));
        assert!(!refused(&from_str::<u32>("[", start()).unwrap_err()));
        let theirs: serde_json::Error = de::Error::custom("data did not match any variant");
        assert!(!refused(&theirs));
    }

    /// The stack one level of [`By`] takes, at least.
    const FRAME: usize = 32 * 1024;

    /// The [`By`] whose levels take eight times that, so that eight of them are past the bound.
    const HEAVY: u8 = 11;

    std::thread_local! {
        /// How much stack the reads of [`By`] have used where they were deepest, in KiB.
        static USED: Cell<u32> = const { Cell::new(0) };
        /// Where the test began.
        static BEGAN: Cell<stack::At> = const { Cell::new(stack::At(0)) };
    }

    /// What the stack is in use to, noted. Never inlined, so that it is below its caller's whole frame.
    #[inline(never)]
    fn note() {
        USED.set(USED.get().max(BEGAN.get().0.abs_diff(stack::here().0)));
    }

    /// `read` with `N` bytes of the stack in use around it, and what is used there noted.
    #[inline(never)]
    fn framed<const N: usize, T>(read: impl FnOnce() -> T) -> T {
        let mut frame = [0u8; N];
        std::hint::black_box(&mut frame);
        note();
        let value = read();
        std::hint::black_box(&frame);
        value
    }

    /// A pointer to the next one, read as the `HOW`th of the calls an array, an object or an enum
    /// is read through, with a frame no size of it tells.
    #[derive(Debug)]
    #[allow(dead_code)]
    struct By<const HOW: u8>(Option<Box<By<HOW>>>);

    impl<'de, const HOW: u8> Deserialize<'de> for By<HOW> {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            struct Read<const HOW: u8>;
            impl<'de, const HOW: u8> Visitor<'de> for Read<HOW> {
                type Value = By<HOW>;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("the next one, in an array, an object or a variant")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<By<HOW>, A::Error> {
                    let read = move || Ok(By(seq.next_element()?.flatten()));
                    if HOW == HEAVY {
                        framed::<{ 8 * FRAME }, _>(read)
                    } else {
                        framed::<FRAME, _>(read)
                    }
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<By<HOW>, A::Error> {
                    framed::<FRAME, _>(|| Ok(By(map.next_entry::<String, _>()?.and_then(|(_, next)| next))))
                }
                fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<By<HOW>, A::Error> {
                    framed::<FRAME, _>(|| {
                        let (_, variant) = data.variant::<String>()?;
                        match HOW {
                            8 => variant.newtype_variant().map(By),
                            9 => variant.tuple_variant(1, Read),
                            _ => variant.struct_variant(&["next"], Read),
                        }
                    })
                }
            }
            match HOW {
                0 => de.deserialize_any(Read),
                1 | HEAVY => de.deserialize_seq(Read),
                2 => de.deserialize_tuple(1, Read),
                3 => de.deserialize_tuple_struct("By", 1, Read),
                4 => de.deserialize_map(Read),
                5 => de.deserialize_struct("By", &["next"], Read),
                6 => de.deserialize_bytes(Read),
                7 => de.deserialize_byte_buf(Read),
                _ => de.deserialize_enum("By", &["next"], Read),
            }
        }
    }

    /// `n` of a type inside one another, each written as `open`, the next one and `close`.
    fn chain(n: usize, open: &str, close: &str) -> String {
        open.repeat(n) + "null" + &close.repeat(n)
    }

    /// `test` with more stack than the bound lets a read use, in a debug build too.
    fn with_stack(test: fn()) {
        std::thread::Builder::new().stack_size(16 << 20).spawn(test).unwrap().join().unwrap();
    }

    /// A `T` reads [`stack::FREE_LEVELS`] deep and is refused 60 deep, from text, from bytes, from a
    /// `Value` and as a body (a 400), before its read has used much more than the bound.
    fn is_bounded<T: de::DeserializeOwned + std::fmt::Debug>(open: &str, close: &str) {
        let name = std::any::type_name::<T>();
        let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        let text = chain(stack::FREE_LEVELS as usize, open, close);
        assert!(from_str::<T>(&text, start()).is_ok(), "{name}");
        assert!(from_slice::<T>(text.as_bytes()).is_ok(), "{name}");
        assert!(from_value::<T>(value(&text)).is_ok(), "{name}");
        assert!(super::super::from_bytes::<T>(text.as_bytes()).is_ok(), "{name}");
        let text = chain(60, open, close);
        BEGAN.set(stack::here());
        USED.set(0);
        for error in [
            from_str::<T>(&text, start()).map(|_| ()),
            from_slice::<T>(text.as_bytes()).map(|_| ()),
            from_value::<T>(value(&text)).map(|_| ()),
        ] {
            let error = error.expect_err(name);
            assert!(error.to_string().starts_with(TOO_LARGE), "{name}: {error}");
            assert!(refused(&error), "{name}: {error}");
        }
        let rejection = super::super::from_bytes::<T>(text.as_bytes()).map(|_| ()).expect_err(name);
        assert_eq!(rejection.status().as_u16(), 400, "{name}: {}", rejection.body_text());
        assert!(rejection.body_text().contains(TOO_LARGE), "{name}: {}", rejection.body_text());
        // The bound, and at most a level and the frames under the read.
        assert!((900..1_250).contains(&USED.get()), "{name}: {} KiB", USED.get());
    }

    /// Whatever call a type reads an array, an object or an enum through, its levels are held by
    /// the stack they use: here one of 8 bytes, whose every level takes 32 KiB.
    #[test]
    fn a_level_is_held_by_the_stack_it_uses_however_it_is_read() {
        with_stack(|| {
            assert!(TOO_LARGE.contains(&format!("{} levels", stack::FREE_LEVELS)) && TOO_LARGE.contains("1 MiB"));
            assert_eq!(size_of::<By<0>>(), 8);
            is_bounded::<By<0>>("{\"next\":", "}");
            is_bounded::<By<0>>("[", "]");
            is_bounded::<By<1>>("[", "]");
            is_bounded::<By<2>>("[", "]");
            is_bounded::<By<3>>("[", "]");
            is_bounded::<By<4>>("{\"next\":", "}");
            is_bounded::<By<5>>("{\"next\":", "}");
            is_bounded::<By<6>>("[", "]");
            is_bounded::<By<7>>("[", "]");
            is_bounded::<By<8>>("{\"next\":", "}");
            is_bounded::<By<9>>("{\"next\":[", "]}");
            is_bounded::<By<10>>("{\"next\":{\"next\":", "}}");
        });
    }

    /// Eight levels are read whatever stack they take, on a thread that has it, and a ninth is not.
    #[test]
    fn eight_levels_are_never_refused_for_the_stack() {
        with_stack(|| {
            BEGAN.set(stack::here());
            USED.set(0);
            let levels = stack::FREE_LEVELS as usize;
            assert!(from_str::<By<HEAVY>>(&chain(levels, "[", "]"), start()).is_ok());
            assert!(USED.get() > 2 * 900, "{} KiB, twice the bound", USED.get());
            let error = from_str::<By<HEAVY>>(&chain(levels + 1, "[", "]"), start()).unwrap_err();
            assert!(refused(&error) && error.to_string().starts_with(TOO_LARGE), "{error}");
        });
    }

    /// An enum that takes more stack than the bound before it reads a variant's fields, a tuple's
    /// or, as `FIELDS`, a struct's.
    #[derive(Debug)]
    struct Late<const FIELDS: bool>;

    impl<'de, const FIELDS: bool> Deserialize<'de> for Late<FIELDS> {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            struct Read<const FIELDS: bool>;
            impl<'de, const FIELDS: bool> Visitor<'de> for Read<FIELDS> {
                type Value = Late<FIELDS>;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("a variant that holds a number")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                    seq.next_element::<u8>().map(|_| Late)
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                    map.next_entry::<String, u8>().map(|_| Late)
                }
                fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
                    framed::<{ 35 * FRAME }, _>(|| {
                        let (_, variant) = data.variant::<String>()?;
                        if FIELDS {
                            variant.struct_variant(&["n"], Read)
                        } else {
                            variant.tuple_variant(1, Read)
                        }
                    })
                }
            }
            de.deserialize_enum("Late", &["late"], Read)
        }
    }

    /// A variant's fields are looked at too, not only the enum: they are read with what the enum's
    /// own visitor has used since.
    #[test]
    fn a_variants_fields_are_held_by_the_stack_the_enum_used() {
        fn held<const FIELDS: bool>(text: &str) {
            let free = stack::FREE_LEVELS as u32;
            assert!(from_str::<Late<FIELDS>>(text, Inside::of(stack::here(), 0, free - 1)).is_ok(), "{text} at a free level");
            let error = from_str::<Late<FIELDS>>(text, Inside::of(stack::here(), 0, free)).expect_err(text);
            assert!(error.to_string().starts_with(TOO_LARGE), "{text}: {error}");
        }
        with_stack(|| {
            held::<false>(r#"{"late":[1]}"#);
            held::<true>(r#"{"late":{"n":1}}"#);
        });
    }

    /// Levels side by side are not added up.
    #[test]
    fn values_side_by_side_do_not_add_up() {
        with_stack(|| {
            let beside = format!("[{}]", vec![chain(7, "[", "]"); 100].join(","));
            assert_eq!(from_str::<Vec<By<1>>>(&beside, start()).expect("reads").len(), 100);
        });
    }

    /// Reads a [`Tree`] and, where that fails, drops the error and says the value does not fit.
    #[derive(Debug)]
    struct Dropped;

    impl<'de> Deserialize<'de> for Dropped {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            Tree::deserialize(de).map(|_| Dropped).map_err(|_| de::Error::custom("not a tree"))
        }
    }

    /// A type that drops the refusal and returns an error of its own is answered by that error:
    /// a value that does not fit, a 422 for a body.
    #[test]
    fn a_refusal_a_type_drops_is_answered_by_its_own_error() {
        let error = from_str::<Dropped>(&past(), start()).unwrap_err();
        assert_eq!(error.classify(), serde_json::error::Category::Data, "{error}");
        assert!(!refused(&error), "{error}");
        let rejection = super::super::from_bytes::<Dropped>(past().as_bytes()).unwrap_err();
        assert_eq!(rejection.status().as_u16(), 422, "{}", rejection.body_text());
        assert!(rejection.body_text().contains("not a tree"), "{}", rejection.body_text());
    }

    std::thread_local! {
        /// How many reads of [`Again`] or [`Copied`] are under way, and the most there were.
        static AT: Cell<u32> = const { Cell::new(0) };
        static DEEPEST: Cell<u32> = const { Cell::new(0) };
    }

    /// Where [`Again`] and [`Copied`] stop themselves: past the readers' bound.
    const STOP: u32 = 300;

    /// One more read of the type under way, stopped past [`STOP`].
    fn deeper<T, E: de::Error>(read: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let at = AT.get() + 1;
        DEEPEST.set(DEEPEST.get().max(at));
        if at > STOP {
            return Err(E::custom("stopped"));
        }
        AT.set(at);
        let read = read();
        AT.set(at - 1);
        read
    }

    /// An `untagged` enum keeps a copy of the value and reads each variant from it.
    #[derive(Deserialize, Debug)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum Shapes {
        Number(u32),
        Again(Box<Again>),
    }

    #[derive(Debug)]
    struct Again(#[allow(dead_code)] Shapes);

    impl<'de> Deserialize<'de> for Again {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            deeper(|| Shapes::deserialize(de).map(Again))
        }
    }

    impl crate::json::FromJson for Again {}

    /// Reads a `Value`, then itself from it.
    #[derive(Debug)]
    struct Copied;

    impl<'de> Deserialize<'de> for Copied {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            let value = serde_json::Value::deserialize(de)?;
            deeper(|| serde_json::from_value::<Copied>(value).map_err(de::Error::custom))
        }
    }

    impl crate::json::FromJson for Copied {}

    /// A type that keeps a copy of a value and reads itself from it again is outside the bound:
    /// each reader hands it the value once, and the reads from the copy go through a deserializer
    /// the type makes (serde's for [`Again`], a `Value` for [`Copied`]). Shown with types that
    /// stop themselves at [`STOP`], past [`MAX_TYPES`], so every one of their reads ran however
    /// each reader was used.
    #[test]
    fn a_type_reading_itself_from_its_own_copy_is_outside_the_bound() {
        fn reached(read: impl FnOnce()) -> u32 {
            AT.set(0);
            DEEPEST.set(0);
            read();
            DEEPEST.get()
        }
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(|| {
                let past = STOP + 1;
                assert_eq!(reached(|| assert!(crate::json::from_str::<Again>("\"x\"").is_err())), past, "from_str");
                assert_eq!(reached(|| assert!(crate::json::from_slice::<Again>(b"\"x\"").is_err())), past, "from_slice");
                assert_eq!(reached(|| assert!(from_value::<Again>(serde_json::json!("x")).is_err())), past, "a value");
                assert_eq!(reached(|| assert!(super::super::from_bytes::<Again>(b"\"x\"").is_err())), past, "a body");
                assert_eq!(reached(|| assert!(crate::json::from_str::<Copied>("1").is_err())), past, "from_str");
                assert_eq!(reached(|| assert!(from_value::<Copied>(serde_json::json!(1)).is_err())), past, "a value");
                assert_eq!(reached(|| assert!(super::super::from_bytes::<Copied>(b"1").is_err())), past, "a body");
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
