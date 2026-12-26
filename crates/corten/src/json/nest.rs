//! serde_json reading a type through a deserializer that counts how many types the value being
//! read is inside: each `Option` holding a value and each newtype is one, and past
//! [`MAX_TYPES`] the value is refused. serde_json bounds how deep arrays and objects nest (127 levels);
//! this bounds the types a value is read through, which take no byte of their own, so a body's
//! cost and depth stay proportional to its length.
//!
//! It counts what the readers hand to a type. A `Deserialize` that reads through a deserializer
//! it makes itself is outside the readers, and so outside the bound: serde's derive for an
//! `untagged`, internally tagged (`tag`) or adjacently tagged enum, or for a struct with a
//! `flatten` field, which keeps a copy of the value and reads it again (an adjacently tagged one
//! when its content comes before its tag), and one that reads a `Value` and then
//! `serde_json::from_value`, a string and then `serde_json::from_str`, or through
//! `IntoDeserializer`. `#[derive(FromJson)]` refuses `tag` and `flatten`, so a type that uses
//! them is read by serde, with `impl FromJson for T {}`; an app that uses any of these on a type
//! it reads from a request bounds that type's depth itself.

use std::cell::Cell;

use serde::de::{self, DeserializeSeed, Deserializer, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};

/// How many types one JSON value may be read through inside one another (an `Option` holding a
/// value, a newtype), counted across the whole value: serde_json's own nesting limit, so a
/// tree of newtypes or optional fields that reads one level per array or object reads as deep
/// as serde_json reads it. Corten's reader counts the same types (and a transparent one).
pub(crate) const MAX_TYPES: u8 = 128;

/// The refusal past [`MAX_TYPES`], which serde_json follows with the line and column.
const TOO_DEEP: &str = "a value nests at most 128 types deep";

/// The types the value being read is inside.
pub(crate) struct Count {
    inside: Cell<u8>,
}

impl Count {
    /// Starting `inside` types (the ones Corten's reader read the text inside).
    pub(crate) fn new(inside: u8) -> Self {
        Count { inside: Cell::new(inside) }
    }

    /// `read` one type further in, or the refusal past [`MAX_TYPES`].
    #[inline]
    fn inside<T, E: de::Error>(&self, read: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let at = self.inside.get();
        if at >= MAX_TYPES {
            return Err(too_deep());
        }
        self.inside.set(at + 1);
        let read = read();
        self.inside.set(at);
        read
    }
}

#[cold]
fn too_deep<E: de::Error>() -> E {
    E::custom(TOO_DEEP)
}

/// Whether `error` is the refusal past [`MAX_TYPES`] (not one a type made and then let go of,
/// followed by an error of its own), which a body answers as JSON nested too deep.
#[cold]
pub(crate) fn refused(error: &serde_json::Error) -> bool {
    error.classify() == serde_json::error::Category::Data && error.to_string().starts_with(TOO_DEEP)
}

/// `s` read by serde_json as a `T`, inside `count`'s types.
pub(crate) fn from_str<T: de::DeserializeOwned>(s: &str, count: &Count) -> serde_json::Result<T> {
    let mut json = serde_json::Deserializer::from_str(s);
    let value = T::deserialize(Bounded::new(&mut json, count))?;
    json.end()?;
    Ok(value)
}

/// `bytes` read by serde_json as a `T`.
pub(crate) fn from_slice<T: de::DeserializeOwned>(bytes: &[u8]) -> serde_json::Result<T> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(Bounded::new(&mut json, &Count::new(0)))?;
    json.end()?;
    Ok(value)
}

/// `value` read as a `T`, as `serde_json::from_value` reads it: an agent tool's input.
#[cfg(any(feature = "agent", test))]
pub(crate) fn from_value<T: de::DeserializeOwned>(value: serde_json::Value) -> serde_json::Result<T> {
    T::deserialize(Bounded::new(value, &Count::new(0)))
}

/// A deserializer whose `Option`s and newtypes are counted against [`MAX_TYPES`], and every
/// value inside it (an element, a key, a member, a variant's content) the same way.
pub(crate) struct Bounded<'c, D> {
    inner: D,
    count: &'c Count,
}

impl<'c, D> Bounded<'c, D> {
    pub(crate) fn new(inner: D, count: &'c Count) -> Self {
        Bounded { inner, count }
    }
}

/// A visitor whose `visit_some` and `visit_newtype_struct` read one type further in.
struct Counted<'c, V> {
    visitor: V,
    count: &'c Count,
}

/// Each of `names` handed to the inner deserializer with its visitor counted.
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        #[inline]
        fn $name<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            self.inner.$name($($arg,)* Counted { visitor, count: self.count })
        }
    )*};
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Bounded<'_, D> {
    type Error = D::Error;

    forward! {
        deserialize_any();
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
        deserialize_bytes();
        deserialize_byte_buf();
        deserialize_option();
        deserialize_unit();
        deserialize_unit_struct(name: &'static str);
        deserialize_newtype_struct(name: &'static str);
        deserialize_seq();
        deserialize_tuple(len: usize);
        deserialize_tuple_struct(name: &'static str, len: usize);
        deserialize_map();
        deserialize_struct(name: &'static str, fields: &'static [&'static str]);
        deserialize_enum(name: &'static str, variants: &'static [&'static str]);
        deserialize_identifier();
        deserialize_ignored_any();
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

impl<'de, V: Visitor<'de>> Visitor<'de> for Counted<'_, V> {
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
        let count = self.count;
        count.inside(|| self.visitor.visit_some(Bounded { inner: de, count }))
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        let count = self.count;
        count.inside(|| self.visitor.visit_newtype_struct(Bounded { inner: de, count }))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_seq(Bounded { inner: seq, count: self.count })
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_map(Bounded { inner: map, count: self.count })
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        self.visitor.visit_enum(Bounded { inner: data, count: self.count })
    }
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Bounded<'_, S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Bounded { inner: de, count: self.count })
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Bounded<'_, A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, A::Error> {
        self.inner.next_element_seed(Bounded { inner: seed, count: self.count })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Bounded<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        self.inner.next_key_seed(Bounded { inner: seed, count: self.count })
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.next_value_seed(Bounded { inner: seed, count: self.count })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

impl<'de, 'c, A: EnumAccess<'de>> EnumAccess<'de> for Bounded<'c, A> {
    type Error = A::Error;
    type Variant = Bounded<'c, A::Variant>;

    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self::Variant), A::Error> {
        let count = self.count;
        let (value, variant) = self.inner.variant_seed(Bounded { inner: seed, count })?;
        Ok((value, Bounded { inner: variant, count }))
    }
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Bounded<'_, A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.inner.unit_variant()
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, A::Error> {
        self.inner.newtype_variant_seed(Bounded { inner: seed, count: self.count })
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        self.inner.tuple_variant(len, Counted { visitor, count: self.count })
    }

    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, A::Error> {
        self.inner.struct_variant(fields, Counted { visitor, count: self.count })
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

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

    /// The count is kept across a read and given back as each type ends, so values side by side
    /// are each counted from where they start.
    #[test]
    fn types_read_side_by_side_are_counted_from_where_they_start() {
        let many = format!("[{}]", vec!["1"; 1000].join(","));
        let read: Vec<Option<Option<u32>>> = from_str(&many, &Count::new(0)).expect("reads");
        assert_eq!(read.len(), 1000);
        let nested: Option<Option<Option<u32>>> = from_str("1", &Count::new(MAX_TYPES - 3)).expect("reads");
        assert_eq!(nested, Some(Some(Some(1))));
        let past = from_str::<Option<Option<Option<u32>>>>("1", &Count::new(MAX_TYPES - 2)).unwrap_err();
        assert!(past.to_string().contains("types deep"), "{past}");
    }

    /// A value read through itself is refused, from text and from a `Value`.
    #[test]
    fn a_value_read_through_itself_is_refused() {
        assert!(from_str::<Tree>(&past(), &Count::new(0)).unwrap_err().to_string().contains("types deep"));
        assert!(from_slice::<Tree>(past().as_bytes()).unwrap_err().to_string().contains("types deep"));
        let value = serde_json::from_str(&past()).expect("a value");
        assert!(from_value::<Tree>(value).unwrap_err().to_string().contains("types deep"));
        for text in ["1", "null", "[1]", "{}", "\"x\""] {
            assert!(from_str::<Boxed>(text, &Count::new(0)).unwrap_err().to_string().contains("types deep"), "{text}");
        }
        assert!(from_str::<Linked>("1", &Count::new(0)).unwrap_err().to_string().contains("types deep"));
        assert!(from_slice::<Linked>(b"1").unwrap_err().to_string().contains("types deep"));
        assert!(from_value::<Linked>(serde_json::json!(1)).unwrap_err().to_string().contains("types deep"));
        assert!(from_value::<Boxed>(serde_json::json!({"a": 1})).unwrap_err().to_string().contains("types deep"));
        let none: Linked = from_str("null", &Count::new(0)).expect("an Option holding nothing ends it");
        assert!(none.0.is_none());
    }

    /// The refusal names the bound, and only it is the refusal.
    #[test]
    fn the_refusal_is_told_from_other_errors() {
        assert!(TOO_DEEP.contains(&MAX_TYPES.to_string()));
        assert!(refused(&from_str::<Tree>(&past(), &Count::new(0)).unwrap_err()));
        assert!(refused(&from_str::<Linked>("1", &Count::new(0)).unwrap_err()));
        assert!(!refused(&from_str::<u32>("\"x\"", &Count::new(0)).unwrap_err()));
        assert!(!refused(&from_str::<u32>("[", &Count::new(0)).unwrap_err()));
        let theirs: serde_json::Error = de::Error::custom("data did not match any variant");
        assert!(!refused(&theirs));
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
        let error = from_str::<Dropped>(&past(), &Count::new(0)).unwrap_err();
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
