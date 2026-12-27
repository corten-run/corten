//! serde_json reading a type through a deserializer that counts what the value being read is
//! inside: how many types (each `Option` holding a value and each newtype is one, [`MAX_TYPES`]),
//! and how many bytes the structs, enums, tuples and arrays take in all ([`MAX_SIZE`]). Past either
//! the value is refused. serde_json bounds how deep arrays and objects nest (127 levels), but not
//! the types a value is read through, which take no byte of their own, nor what a level takes,
//! which is several times the size of the type it is read into. Corten's reader counts the same
//! ([`Inside`]), and hands its count on where it leaves a value to serde_json.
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

/// How many types one JSON value may be read through inside one another (an `Option` holding a
/// value, a newtype), counted across the whole value: serde_json's own nesting limit, so a
/// tree of newtypes or optional fields that reads one level per array or object reads as deep
/// as serde_json reads it. Corten's reader counts the same types (and a transparent one).
pub(crate) const MAX_TYPES: u8 = 128;

/// How many bytes the values being read inside one another may take in all, past [`FREE_LEVELS`]
/// of them. Reading a value takes several times its size of stack, so this bounds what a type
/// that holds itself takes, whatever it weighs. A value's size is known when the crate compiles,
/// so a debug build refuses what a release build does.
const MAX_SIZE: u32 = 96 * 1024;

/// The levels never refused for their size: a type that does not hold itself is read as it was.
const FREE_LEVELS: u8 = 8;

/// A value of this many bytes or fewer is not a level: a list or a map is a pointer and a length,
/// whatever it holds, and as many small values as JSON nests take a few KiB.
const SMALL: usize = 128;

/// The refusal past [`MAX_TYPES`], which serde_json follows with the line and column.
const TOO_DEEP: &str = "a value nests at most 128 types deep";

/// The refusal past [`MAX_SIZE`].
const TOO_LARGE: &str = "a value nested more than 8 levels deep is read into at most 96 KiB of types";

/// What the value being read is inside, counted the same way by Corten's reader and serde_json's.
/// Eight bytes handed down by value: nothing is put back when a value ends, which would hold each
/// level's value a second time.
#[derive(Clone, Copy, Default)]
pub(crate) struct Inside {
    /// An `Option` holding a value, a newtype ([`MAX_TYPES`]).
    types: u8,
    /// Each value being read of more than [`SMALL`] bytes, one level: a struct, an enum, a tuple
    /// or an array ([`FREE_LEVELS`]).
    levels: u8,
    /// Their sizes in all ([`MAX_SIZE`]).
    size: u32,
}

impl Inside {
    /// One type further in, or `None` past [`MAX_TYPES`].
    #[inline(always)]
    pub(crate) fn one_type(self) -> Option<Self> {
        (self.types < MAX_TYPES).then(|| Inside { types: self.types + 1, ..self })
    }

    /// Inside one value of type `T` more, or `None` past [`MAX_SIZE`]. `level` is false for what
    /// the same value is read through again: an enum's variant with fields.
    #[inline(always)]
    pub(crate) fn one_value<T>(self, level: bool) -> Option<Self> {
        if size_of::<T>() <= SMALL {
            return Some(self);
        }
        let levels = self.levels.saturating_add(level as u8);
        let size = self.size.saturating_add(u32::try_from(size_of::<T>()).unwrap_or(u32::MAX));
        (levels <= FREE_LEVELS || size <= MAX_SIZE).then_some(Inside { levels, size, ..self })
    }

    /// Out of the type [`Inside::one_type`] went into, for Corten's reader, which keeps one count.
    #[inline(always)]
    pub(crate) fn leave_type(&mut self) {
        self.types -= 1;
    }

    /// Out of the `T` [`Inside::one_value`] went into as a level, for Corten's reader.
    #[inline(always)]
    pub(crate) fn leave_value<T>(&mut self) {
        if size_of::<T>() > SMALL {
            self.levels -= 1;
            self.size -= size_of::<T>() as u32;
        }
    }
}

#[cold]
fn refuse<E: de::Error>(refusal: &'static str) -> E {
    E::custom(refusal)
}

/// Whether `error` is the refusal past [`MAX_TYPES`] or [`MAX_SIZE`] (not one a type made and then
/// let go of, followed by an error of its own), which a body answers as JSON nested too deep.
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
    let value = T::deserialize(Bounded::new(&mut json, Inside::default()))?;
    json.end()?;
    Ok(value)
}

/// `value` read as a `T`, as `serde_json::from_value` reads it: an agent tool's input.
#[cfg(any(feature = "agent", test))]
pub(crate) fn from_value<T: de::DeserializeOwned>(value: serde_json::Value) -> serde_json::Result<T> {
    T::deserialize(Bounded::new(value, Inside::default()))
}

/// A deserializer whose `Option`s and newtypes are counted against [`MAX_TYPES`] and whose
/// structs, enums, tuples and arrays against [`MAX_SIZE`], and every value inside it (an element,
/// a key, a member, a variant's content) the same way.
pub(crate) struct Bounded<D> {
    inner: D,
    inside: Inside,
}

impl<D> Bounded<D> {
    pub(crate) fn new(inner: D, inside: Inside) -> Self {
        Bounded { inner, inside }
    }
}

/// A visitor whose `visit_some` and `visit_newtype_struct` read one type further in.
struct Counted<V> {
    visitor: V,
    inside: Inside,
}

impl<V> Counted<V> {
    /// One type further in, or the refusal past [`MAX_TYPES`].
    #[inline(always)]
    fn one_type<E: de::Error>(&self) -> Result<Inside, E> {
        self.inside.one_type().ok_or_else(|| refuse(TOO_DEEP))
    }
}

/// Each of `names` handed to the inner deserializer with its visitor counted.
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            self.inner.$name($($arg,)* Counted { visitor, inside: self.inside })
        }
    )*};
}

/// Each of `names`, which may read an array, an object or an enum, likewise, inside the value it
/// makes, or the refusal past [`MAX_SIZE`]. Counted here and not where the visitor is called: that
/// is in the middle of serde_json's own code, which then moves a large value once more (measured).
macro_rules! forward_value {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            let inside = self.inside.one_value::<V::Value>(true).ok_or_else(|| refuse(TOO_LARGE))?;
            self.inner.$name($($arg,)* Counted { visitor, inside })
        }
    )*};
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Bounded<D> {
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
        deserialize_option();
        deserialize_unit();
        deserialize_unit_struct(name: &'static str);
        deserialize_newtype_struct(name: &'static str);
        deserialize_identifier();
        deserialize_ignored_any();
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
        #[inline]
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

    fn visit_none<E: de::Error>(self) -> Result<V::Value, E> {
        self.visitor.visit_none()
    }

    fn visit_unit<E: de::Error>(self) -> Result<V::Value, E> {
        self.visitor.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        let inside = self.one_type()?;
        self.visitor.visit_some(Bounded { inner: de, inside })
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        let inside = self.one_type()?;
        self.visitor.visit_newtype_struct(Bounded { inner: de, inside })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_seq(Bounded { inner: seq, inside: self.inside })
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_map(Bounded { inner: map, inside: self.inside })
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_enum(Bounded { inner: data, inside: self.inside })
    }
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Bounded<S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Bounded { inner: de, inside: self.inside })
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Bounded<A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, A::Error> {
        self.inner.next_element_seed(Bounded { inner: seed, inside: self.inside })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Bounded<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        self.inner.next_key_seed(Bounded { inner: seed, inside: self.inside })
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.next_value_seed(Bounded { inner: seed, inside: self.inside })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: EnumAccess<'de>> EnumAccess<'de> for Bounded<A> {
    type Error = A::Error;
    type Variant = Bounded<A::Variant>;

    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self::Variant), A::Error> {
        let inside = self.inside;
        let (value, variant) = self.inner.variant_seed(Bounded { inner: seed, inside })?;
        Ok((value, Bounded { inner: variant, inside }))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Bounded<A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.inner.unit_variant()
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.newtype_variant_seed(Bounded { inner: seed, inside: self.inside })
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        let inside = self.inside.one_value::<V::Value>(false).ok_or_else(|| refuse(TOO_LARGE))?;
        self.inner.tuple_variant(len, Counted { visitor, inside })
    }

    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, A::Error> {
        let inside = self.inside.one_value::<V::Value>(false).ok_or_else(|| refuse(TOO_LARGE))?;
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
        Inside::default()
    }

    /// Inside `types` types.
    fn in_types(types: u8) -> Inside {
        Inside { types, ..Inside::default() }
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

    /// How many levels of 4,096 bytes are read.
    const FITS: usize = MAX_SIZE as usize / 4096;

    /// `N` bytes a type carries and JSON does not name.
    #[derive(Debug)]
    struct Pad<const N: usize>(#[allow(dead_code)] [u8; N]);

    impl<const N: usize> Default for Pad<N> {
        fn default() -> Self {
            Pad([0; N])
        }
    }

    /// 4,096 bytes and a pointer to the next one.
    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Object {
        #[serde(skip)]
        pad: Pad<4088>,
        next: Option<Box<Object>>,
    }

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Flat {
        #[serde(skip)]
        pad: Pad<4064>,
        next: Option<Box<Flat>>,
        #[serde(flatten)]
        rest: std::collections::BTreeMap<String, u32>,
    }

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Row(#[serde(skip)] Pad<4080>, Option<Box<Row>>, u8);

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    enum Shape {
        Next(Option<Box<Shape>>),
        Fields {
            #[serde(skip)]
            pad: Pad<4072>,
            next: Option<Box<Shape>>,
        },
        Items(#[serde(skip)] Pad<4072>, Option<Box<Shape>>, u8),
    }

    /// 4,096 bytes, read as the `HOW`th of the calls a `Deserialize` of an app's own can read an
    /// array or an object through and serde's derive does not use for them.
    #[derive(Debug)]
    #[allow(dead_code)]
    struct By<const HOW: u8> {
        pad: Pad<4088>,
        next: Option<Box<By<HOW>>>,
    }

    impl<'de, const HOW: u8> Deserialize<'de> for By<HOW> {
        fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            struct Read<const HOW: u8>;
            impl<'de, const HOW: u8> Visitor<'de> for Read<HOW> {
                type Value = By<HOW>;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("the next one, in an array or an object")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<By<HOW>, A::Error> {
                    let next = seq.next_element()?.flatten();
                    Ok(By { pad: Pad::default(), next })
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<By<HOW>, A::Error> {
                    let next = map.next_entry::<String, _>()?.and_then(|(_, next)| next);
                    Ok(By { pad: Pad::default(), next })
                }
            }
            match HOW {
                0 => de.deserialize_any(Read),
                1 => de.deserialize_seq(Read),
                2 => de.deserialize_tuple(1, Read),
                3 => de.deserialize_map(Read),
                4 => de.deserialize_bytes(Read),
                _ => de.deserialize_byte_buf(Read),
            }
        }
    }

    /// 32 KiB, so more than four are past the bound on size.
    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Heavy {
        #[serde(skip)]
        pad: Pad<32760>,
        next: Option<Box<Heavy>>,
    }

    /// As small as a value that is not counted.
    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Small {
        #[serde(skip)]
        pad: Pad<120>,
        next: Option<Box<Small>>,
    }

    /// `n` of a type inside one another, each written as `open`, the next one and `close`.
    fn chain(n: usize, open: &str, close: &str) -> String {
        open.repeat(n) + "null" + &close.repeat(n)
    }

    /// `test` with the stack a debug build takes to read what the bound on size allows.
    fn with_stack(test: fn()) {
        std::thread::Builder::new().stack_size(16 << 20).spawn(test).unwrap().join().unwrap();
    }

    /// `text` reads as a `T` with `fits` of them inside one another and is refused with one more,
    /// from text, from bytes, from a `Value` and as a body (a 400).
    fn reads_at_most<T: de::DeserializeOwned + std::fmt::Debug>(fits: usize, open: &str, close: &str) {
        let name = std::any::type_name::<T>();
        let text = chain(fits, open, close);
        let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        assert!(from_str::<T>(&text, start()).is_ok(), "{name}: {fits} levels");
        assert!(from_slice::<T>(text.as_bytes()).is_ok(), "{name}: {fits} levels");
        assert!(from_value::<T>(value(&text)).is_ok(), "{name}: {fits} levels");
        assert!(super::super::from_bytes::<T>(text.as_bytes()).is_ok(), "{name}: {fits} levels");
        let text = chain(fits + 1, open, close);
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
    }

    /// The values inside one another take at most [`MAX_SIZE`] in all: a struct read from an object
    /// or an array, one with a `flatten` field, a tuple, and an enum, which its variant's fields
    /// are read through a second time.
    #[test]
    fn values_inside_one_another_take_at_most_max_size() {
        with_stack(|| {
            assert!(
                TOO_LARGE.contains(&format!("{} KiB", MAX_SIZE / 1024)) && TOO_LARGE.contains(&format!("{FREE_LEVELS} levels"))
            );
            assert_eq!([size_of::<Object>(), size_of::<Flat>(), size_of::<Row>()], [4096; 3]);
            assert!((3_935..=4_096).contains(&size_of::<Shape>()), "as many fit, or half of them read twice");
            reads_at_most::<Object>(FITS, "{\"next\":", "}");
            reads_at_most::<Object>(FITS, "[", "]");
            reads_at_most::<Flat>(FITS, "{\"next\":", "}");
            reads_at_most::<Row>(FITS, "[", ",1]");
            reads_at_most::<Shape>(FITS, "{\"Next\":", "}");
            reads_at_most::<Shape>(FITS / 2, "{\"Fields\":{\"next\":", "}}");
            reads_at_most::<Shape>(FITS / 2, "{\"Items\":[", ",1]}");
            assert_eq!(size_of::<By<0>>(), 4096);
            reads_at_most::<By<0>>(FITS, "{\"next\":", "}");
            reads_at_most::<By<0>>(FITS, "[", "]");
            reads_at_most::<By<1>>(FITS, "[", "]");
            reads_at_most::<By<2>>(FITS, "[", "]");
            reads_at_most::<By<3>>(FITS, "{\"next\":", "}");
            reads_at_most::<By<4>>(FITS, "[", "]");
            reads_at_most::<By<5>>(FITS, "[", "]");
        });
    }

    /// Eight levels are never refused for their size, whatever they take; values of 128 bytes
    /// or fewer are not counted, however many; and values side by side are each counted from where
    /// they start.
    #[test]
    fn eight_levels_and_small_values_are_not_refused_for_their_size() {
        with_stack(|| {
            assert_eq!([size_of::<Heavy>(), size_of::<Small>()], [32768, SMALL]);
            reads_at_most::<Heavy>(FREE_LEVELS as usize, "{\"next\":", "}");
            assert!(from_str::<Small>(&chain(127, "{\"next\":", "}"), start()).is_ok());
            let beside = format!("[{}]", vec![chain(8, "{\"next\":", "}"); 20].join(","));
            assert_eq!(from_str::<Vec<Heavy>>(&beside, start()).expect("reads").len(), 20);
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
