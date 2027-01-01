//! [`Json`]: a JSON response or request body, [`ToJson`]: a value that writes itself as JSON, and
//! [`FromJson`]: a value read from JSON by Corten's reader, with serde_json where it gives up.
//!
//! `#[derive(ToJson)]` writes a struct or an enum as `serde_json` would, with the layout decided when
//! the crate compiles: the keys, quotes, colons and commas between two values are one byte string,
//! copied into the response as it is, so only the values are written per request. A request for
//! the item page's view model as JSON costs half the instructions it did through serde_json
//! (see the changelog). The response is written into a `Vec` the body takes as it is, sized from
//! what the type wrote before on the same thread ([`to_vec`]).
//!
//! ```
//! use corten::prelude::*;
//!
//! #[derive(Route)]
//! #[route("/api/prices/{id}")]
//! struct PriceUrl<'a> { id: &'a str }
//!
//! #[derive(ToJson)]
//! struct Price { id: String, lowest: &'static str }
//!
//! async fn price(Params(url): Params<PriceUrl<'_>>) -> Json<Price> {
//!     Json(Price { id: url.id, lowest: "$0.50" })
//! }
//! ```
//!
//! The derive reads `#[serde(...)]`, so a type that also derives `Serialize` or `Deserialize` writes
//! what serde writes and reads back what it wrote: `rename`, `rename_all`, `skip`,
//! `skip_serializing`, `skip_serializing_if` and `transparent`, and on an enum `tag`, `content` and
//! `untagged` (serde's default, a variant's name as the key, otherwise), and `flatten` of a struct
//! that derives `ToJson` ([`ToJsonMembers`]). One that changes what serde writes and the derive
//! cannot follow (`flatten` of a map, `serialize_with`, `into` ...) is a compile error rather
//! than different JSON:
//!
//! ```compile_fail
//! #[derive(corten::ToJson)]
//! struct Page {
//!     #[serde(flatten)]
//!     extra: std::collections::HashMap<String, String>,
//! }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::ToJson)]
//! struct Named { id: u32 }
//! #[derive(corten::ToJson)]
//! struct Page {
//!     #[serde(flatten, rename = "named")]
//!     named: Named,
//! }
//! ```
//!
//! A field's type implements `ToJson` (strings, numbers, `bool`, `Option`, lists, maps with string
//! or integer keys, tuples, `Box`/`Rc`/`Arc`, `serde_json::Value` and derived types), or else
//! `serde::Serialize`: a type from another crate (an id, a date) is written by serde_json, with the
//! same output, at serde_json's cost. A `Serialize` impl that fails (a map with a non-string key
//! inside such a type) panics, since a value that cannot be JSON is a bug in the type.
//!
//! What a response writes must be `ToJson`, so a type that only derives `Serialize` does not
//! compile as one, and neither does a map whose keys JSON cannot hold:
//!
//! ```compile_fail
//! use corten::{http::IntoResponse, Json};
//! #[derive(serde::Serialize)]
//! struct Price { lowest: String }
//! let _ = Json(Price { lowest: "$1".into() }).into_response();
//! ```
//!
//! ```compile_fail
//! use corten::{http::IntoResponse, Json};
//! let mut grid = std::collections::BTreeMap::new();
//! grid.insert((1, 2), "a tuple is not a JSON key");
//! let _ = Json(grid).into_response();
//! ```
//!
//! As an extractor `Json` refuses as axum's did, recorded from axum 0.8.9 (a 415, 400, 422 or 413
//! [`crate::extract::BodyRejection`]; under [`crate::App::api`] they are answered as JSON errors).
//!
//! # Reading
//!
//! [`from_slice`] and [`from_str`] read a [`FromJson`] type: another service's response, read into
//! structs of only the fields a page uses. `#[derive(FromJson)]` writes Corten's reader for the
//! type and serde's `Deserialize` for it, both from the same `#[serde(..)]`, so the type needs no
//! second derive. The reader matches each key against the fields, makes each value straight from
//! the text and skips (validating) the rest; where it meets anything it does not follow (an escaped
//! key, a missing or duplicate field, a number it does not parse itself) serde_json reads the text
//! instead, through that `Deserialize`, so the value, and every error, is
//! `serde_json::from_slice`'s, but for a value read through more than 128 types inside one another
//! (an `Option` holding a value, a newtype), or past 8 levels with more than 1 MiB of stack, which
//! both refuse. The benchmark's 500 responses cost about three fifths of serde_json's instructions
//! (measured before those bounds, in `docs/design/026-derived-deserialize.md`, which also says
//! what they cost a read).
//!
//! ```
//! use corten::FromJson;
//!
//! #[derive(FromJson, Debug, PartialEq)]
//! #[serde(rename_all = "camelCase")]
//! struct Listing { listing_id: String, price: Option<f64> }
//!
//! let listing: Listing = corten::json::from_str(r#"{"listingId":"l1","seller":{"id":7},"price":2.5}"#).unwrap();
//! assert_eq!(listing, Listing { listing_id: "l1".into(), price: Some(2.5) });
//! ```
//!
//! It reads `rename`, `rename_all`, `alias`, `default`, `skip`, `skip_deserializing`,
//! `deny_unknown_fields` and `transparent`, on structs with named fields, tuple and unit structs, and
//! enums of unit variants. A field's type is a `FromJson` (strings, numbers, `bool`, `char`, `Option`,
//! `Vec`, `Box`, maps with `String` keys, `serde_json::Value` and derived types) or else any
//! `Deserialize` type, which serde_json reads from that field's text. An attribute that changes how
//! serde reads in a way the derive does not follow, or an enum with data, does not compile; derive
//! `Deserialize` alone for that type and it is still read, by serde_json, as a field (an empty
//! `impl FromJson` makes it one too, read by serde_json: see [`FromJson`]):
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! struct Page {
//!     #[serde(flatten)]
//!     extra: std::collections::HashMap<String, String>,
//! }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! enum Event { Sold { price: f64 } }
//! ```
//!
//! `borrow` is one, since a `FromJson` reads owned values, and so are `skip` and `default` on a
//! field of a tuple struct that is not `transparent`:
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! struct Note<'a> {
//!     #[serde(borrow)]
//!     text: std::borrow::Cow<'a, str>,
//! }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! struct Pair(u32, #[serde(skip)] String);
//! ```
//!
//! Neither do the attributes serde's derive refuses: a unit struct's `default` or `transparent`,
//! `transparent` on an enum or with a conversion attribute, `from` with `try_from`, and
//! `rename_all_fields` on a struct:
//!
//! ```compile_fail
//! #[derive(Default, corten::FromJson)]
//! #[serde(default)]
//! struct Marker;
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent)]
//! struct Marker;
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent)]
//! enum Marker { Present }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent, into = "u64")]
//! struct Cents(u64);
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(from = "u64")]
//! #[serde(transparent)]
//! struct Cents(u64);
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent, try_from = "u64")]
//! struct Cents(u64);
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(try_from = "u64", from = "u64")]
//! struct Cents(u64);
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(rename_all_fields = "camelCase")]
//! struct Price { amount: f64 }
//! ```
//!
//! On its own, `into` only affects serialization, so `FromJson` still reads the type normally:
//!
//! ```
//! #[derive(corten::FromJson)]
//! #[serde(into = "u64")]
//! struct Cents(u64);
//!
//! assert_eq!(corten::json::from_str::<Cents>("42").unwrap().0, 42);
//! ```
//!
//! A `transparent` struct is read as its one field that is neither skipped, defaulted nor a
//! `PhantomData`, as serde's derive picks it (by the type's path: `PhantomData<T>` by any path,
//! but not a `&PhantomData<T>` or another type holding one), and each other field is its
//! default. One with no such field, or more than one, does not compile:
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent)]
//! struct Cents { #[serde(default)] amount: u64 }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent)]
//! struct Pair { id: u64, kind: String }
//! ```
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(transparent)]
//! struct Tagged { id: u64, kind: &'static std::marker::PhantomData<String> }
//! ```
//!
//! Since the derive writes the type's `Deserialize`, serde's derive beside it is a second one and
//! does not compile (E0119); take it out of the list:
//!
//! ```compile_fail,E0119
//! #[derive(serde::Deserialize, corten::FromJson)]
//! struct Price { amount: f64 }
//! ```
//!
//! `#[derive(Fields)]` (a form's input) and `#[derive(UrlValue)]` (a word in a URL) write the
//! type's `Deserialize` too, and with it its `FromJson` and schema, so a form's input is read
//! from JSON (and is an agent tool's input) as it is, through Corten's reader:
//!
//! ```
//! #[derive(Debug, PartialEq, corten::UrlValue)]
//! #[serde(rename_all = "snake_case")]
//! enum Shipping { Standard, NextDay }
//!
//! #[derive(Debug, PartialEq, corten::Fields)]
//! struct Order { email: String, shipping: Shipping }
//!
//! let order: Order = corten::json::from_str(r#"{"email":"a@b.c","shipping":"next_day"}"#).unwrap();
//! assert_eq!(order, Order { email: "a@b.c".into(), shipping: Shipping::NextDay });
//! ```
//!
//! `FromJson` beside either is a second `Deserialize` as well; take it out of the list:
//!
//! ```compile_fail,E0119
//! #[derive(corten::Fields, corten::FromJson)]
//! struct Order { email: String }
//! ```
//!
//! ```compile_fail,E0119
//! #[derive(corten::UrlValue, corten::FromJson)]
//! enum Shipping { Standard, NextDay }
//! ```
//!
//! A generic one is a `FromJson` wherever the `Deserialize` they wrote applies (with the bounds
//! serde infers, such as `T: Default` for a defaulted `T`), read by serde_json rather than
//! Corten's reader (so inside another value it is read twice: the reader finds its text, then
//! serde_json reads that). A `UrlValue` enum with `#[serde(other)]` reads any other word as that
//! variant: Corten's reader gives up on the whole text at such a word and serde_json reads it all
//! again with the `Deserialize` they wrote. A form input whose fields borrow from the input gets
//! none and cannot take one, since a `FromJson` reads owned values. `#[derive(FromJson)]` itself
//! still refuses `#[serde(other)]`, which its reader does not follow; derive `UrlValue` for that:
//!
//! ```compile_fail
//! #[derive(corten::FromJson)]
//! #[serde(rename_all = "snake_case")]
//! enum Shown { All, Mine, #[serde(other)] Other }
//! ```
//!
//! ```
//! #[derive(Debug, PartialEq, corten::UrlValue)]
//! #[serde(rename_all = "snake_case")]
//! enum Shown { All, Mine, #[serde(other)] Other }
//!
//! #[derive(Debug, PartialEq, corten::Fields)]
//! struct Offer<T> { shown: Shown, amount: T }
//!
//! assert_eq!(corten::json::from_str::<Shown>(r#""lost""#).unwrap(), Shown::Other);
//! let offer: Offer<u32> = corten::json::from_str(r#"{"shown":"mine","amount":3}"#).unwrap();
//! assert_eq!(offer, Offer { shown: Shown::Mine, amount: 3 });
//! ```
//!
//! A form input that borrows cannot take one:
//!
//! ```compile_fail,E0277
//! #[derive(corten::Fields)]
//! struct Note<'a> { text: &'a str }
//! impl corten::FromJson for Note<'static> {}
//! ```
//!
//! A generic `#[derive(FromJson)]` type with a defaulted field of the bare parameter is refused
//! where it is defined, since its reader needs `T: Default` and asks each parameter only for
//! `FromJson`. A defaulted `Vec<T>` or `Option<T>` is read by its reader, where `T: Default` (as
//! serde's derive asks), and `Fields` takes the bare one, read by serde_json:
//!
//! ```compile_fail,E0277
//! #[derive(corten::FromJson)]
//! struct Pick<T> { #[serde(default)] value: T }
//! ```

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::Arc,
};

use crate::extract::{BodyRejection, FromRequest};
use crate::handler::Request;
use __private::SizeHint;
use bytes::Bytes;
use http::{header, HeaderValue, StatusCode};

use crate::{
    body::Body,
    response::{IntoResponse, Response},
};

pub use corten_macros::{FromJson, ToJson};

pub(crate) mod nest;
mod read;
pub use read::{from_slice, from_str, FromJson};

#[cfg(feature = "types")]
pub mod schema;

/// Used by the code `#[derive(FromJson)]` generates. Not a public API.
#[doc(hidden)]
pub use read::__private as __read;

/// JSON out (`application/json`) or in (a request body with a JSON content type).
#[derive(Clone, Copy, Debug, Default)]
#[must_use]
pub struct Json<T>(pub T);

impl<T: ToJson> IntoResponse for Json<T> {
    // A `ToJson` writes its value and no more (the response it is sent in is Corten's alone,
    // `ToJson::__into_response`), so a `Json<T>` is never a `Public` answer: not watched.
    #[inline]
    fn may_share() -> crate::answer::sealed::MayShare {
        crate::answer::sealed::MayShare::NO
    }

    fn __planned_read(self, fields: crate::app::ReadOutput) -> Response {
        debug_assert!(T::__KEPT.0);
        fields.finish(to_vec(&self.0))
    }

    fn into_response(self) -> Response {
        let mut res = self.0.__into_response().0;
        // Room for the headers `App` adds too, so the map is allocated once.
        crate::response::room_for_app_headers(res.headers_mut());
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(crate::api::JSON));
        res
    }
}

/// `value`'s JSON, in a vector sized from what its type wrote before on this thread.
pub fn to_vec<T: ToJson + ?Sized>(value: &T) -> Vec<u8> {
    let mut out = Vec::with_capacity(start_size::<T>());
    value.write_json(&mut out);
    wrote::<T>(out.len());
    out
}

/// The most a type's JSON starts at unless both of the last two answers needed more. The body
/// keeps the vector's capacity until the answer is sent, so this bounds what a small answer can
/// hold after one large one. The JSON answers the benchmarks read are under it with their eighth
/// to spare (HttpArena's `json` answers are 2 to 24 KiB, so the largest starts at 27 KiB), and it
/// is the output space the gzip coder keeps (`compress.rs`). A larger answer grows from it.
const MOST_START: usize = 64 << 10;

/// The capacity `T`'s JSON starts at on this thread: 128 bytes for a type without a size.
pub(crate) fn start_size<T: ToJson + ?Sized>() -> usize {
    T::__json_size().map_or(0, |s| s.get().start()).max(128)
}

/// Notes that `T` wrote `len` bytes of JSON on this thread, for [`start_size`].
pub(crate) fn wrote<T: ToJson + ?Sized>(len: usize) {
    if let Some(size) = T::__json_size() {
        size.set(size.get().after(len));
    }
}

/// A value that writes itself as JSON: what `#[derive(ToJson)]` implements, and what a [`Json`]
/// response holds. A hand-written impl appends exactly one JSON value to `out`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not write itself as JSON (ToJson)",
    note = "derive ToJson on it (it needs no Serialize); another crate's Serialize type, or a map of one, goes in a #[serde(transparent)] newtype that derives ToJson; where a schema is asked for (an agent tool's output, feature types) and the derive cannot give one, implement ToJson by hand on the newtype (serde_json::to_writer(&mut *out, &self.0).expect(..)) beside a hand-written ToJsonSchema"
)]
pub trait ToJson {
    /// Appends the value's JSON to `out`.
    fn write_json(&self, out: &mut Vec<u8>);

    /// The value's JSON.
    fn to_json(&self) -> String {
        String::from_utf8(to_vec(self)).expect("ToJson writes UTF-8")
    }

    /// The size this type's JSON is written at on this thread, for the derive: one per derived
    /// type definition and thread, with a generic definition's instantiations sharing one.
    /// Not a public API.
    #[doc(hidden)]
    fn __json_size() -> Option<&'static SizeHint> {
        None
    }

    /// Whether every value of the type writes one well-formed JSON value, so an agent tool's
    /// output need not be parsed to know it: true for the std types, `Raw` and what serde writes,
    /// the AND of the fields' for the derive (false for a flattened one whose [`ToJsonMembers`] is
    /// written by hand), and false for an impl written by hand, which an agent tool's output is
    /// parsed for in a release build. Not a public API.
    #[doc(hidden)]
    fn __well_formed() -> bool {
        false
    }

    /// Whether [`Json`] of the type is a whole body the app keeps for a `Public` route
    /// (`Answer::WHOLE`): every type's but [`Raw`]'s, which holds its compressed forms itself
    /// where the build compresses, so its route is its handler's for every request, in every
    /// build. Not a
    /// public API: its type is one an app cannot name, as [`crate::Answer`]'s is.
    ///
    /// ```compile_fail,E0326
    /// struct Mine;
    ///
    /// impl corten::ToJson for Mine {
    ///     const __KEPT: bool = false;
    ///
    ///     fn write_json(&self, out: &mut Vec<u8>) {
    ///         out.extend_from_slice(b"1");
    ///     }
    /// }
    /// ```
    #[doc(hidden)]
    const __KEPT: crate::answer::sealed::Whole = crate::answer::sealed::Whole(true);

    /// The response [`Json`] sends, before its headers: the value written into a new vector, or
    /// for [`Raw`] the bytes it holds. Not a public API: its type is one an app cannot name, as
    /// `__KEPT`'s is, so a `ToJson` of the app's own writes its value and no more. One that made
    /// the whole response could hand back a `Public` one it converted, with a form's new submit
    /// key in it, from a `Json<T>` route, whose handler is not watched for one
    /// (`IntoResponse::may_share`):
    ///
    /// ```compile_fail,E0053
    /// use corten::http::{IntoResponse, Response};
    ///
    /// struct Mine;
    ///
    /// impl corten::ToJson for Mine {
    ///     fn write_json(&self, out: &mut Vec<u8>) {
    ///         out.extend_from_slice(b"1");
    ///     }
    ///
    ///     fn __into_response(self) -> Response {
    ///         corten::Public::new(std::time::Duration::from_secs(60), "1".to_string()).into_response()
    ///     }
    /// }
    /// ```
    ///
    /// ```compile_fail,E0603
    /// struct Mine;
    ///
    /// impl corten::ToJson for Mine {
    ///     fn write_json(&self, out: &mut Vec<u8>) {
    ///         out.extend_from_slice(b"1");
    ///     }
    ///
    ///     fn __into_response(self) -> corten::answer::sealed::JsonBody {
    ///         unimplemented!()
    ///     }
    /// }
    /// ```
    #[doc(hidden)]
    fn __into_response(self) -> crate::answer::sealed::JsonBody
    where
        Self: Sized,
    {
        // The body keeps the vector's allocation: no copy.
        crate::answer::sealed::JsonBody(Response::new(Body::json::<Self>(to_vec(&self))))
    }
}

/// JSON the app already holds as bytes: a document built once when its data changes and read by
/// many requests, or a file sent as it was written. `Json(raw.clone())` sends the bytes as they
/// are (a clone shares them), with no parse and no copy; as a field of a value `Json` writes, they
/// are copied in as they are. `Raw::new` reads the bytes through once to check they are one JSON
/// value (a corrupt file is an error, not a broken answer), so make one per document, not per
/// request; and clone it, not an `Arc<Raw>`, which `Json` writes as any value.
///
/// With feature `compress`, a `Raw` sent a second time is compressed once with brotli and gzip
/// (levels for a value that changes while the app runs, made off the request), and later reads
/// send those forms, so a held document is not compressed again for every client. Keep the
/// `Raw` and clone it for each request; a `Raw` made for one request is compressed as any other
/// answer.
///
/// ```
/// use std::time::Duration;
/// use corten::{json::Raw, prelude::*};
///
/// #[derive(Clone)]
/// struct Ladders(Raw);
///
/// async fn ladders(State(Ladders(doc)): State<Ladders>) -> Public<JsonResult<Raw>> {
///     let answer: JsonResult<Raw> = Ok(Json(doc));
///     Public::new(Duration::from_secs(60), answer)
/// }
///
/// # fn main() -> Result<(), corten::json::InvalidJson> {
/// let doc = Ladders(Raw::new(r#"{"ladders":[]}"#)?);
/// assert_eq!(doc.0.as_bytes(), br#"{"ladders":[]}"#);
/// assert!(Raw::new(r#"{"ladders":["#).is_err());
/// # let _ = ladders;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Raw(
    #[cfg(feature = "compress-rust")] Arc<crate::compress::Precompressed>,
    #[cfg(not(feature = "compress-rust"))] Bytes,
);

/// Bytes [`Raw::new`] was given that are not one JSON value in UTF-8, and where they stop being
/// one.
#[derive(Debug)]
pub struct InvalidJson(InvalidJsonKind);

#[derive(Debug)]
enum InvalidJsonKind {
    Utf8(std::str::Utf8Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for InvalidJson {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            InvalidJsonKind::Utf8(error) => write!(f, "not one JSON value: not UTF-8, {error}"),
            InvalidJsonKind::Json(error) => write!(f, "not one JSON value: {error}"),
        }
    }
}

impl std::error::Error for InvalidJson {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            InvalidJsonKind::Utf8(error) => Some(error),
            InvalidJsonKind::Json(error) => Some(error),
        }
    }
}

impl Raw {
    /// The JSON in `bytes`, or an error when they are not one JSON value in UTF-8 (a byte order
    /// mark included: JSON sent over a network has none).
    pub fn new(bytes: impl Into<Bytes>) -> Result<Raw, InvalidJson> {
        let bytes = bytes.into();
        // UTF-8 first: the parser skips a string it ignores without checking its bytes.
        let text = std::str::from_utf8(&bytes).map_err(|e| InvalidJson(InvalidJsonKind::Utf8(e)))?;
        serde_json::from_str::<serde::de::IgnoredAny>(text).map_err(|e| InvalidJson(InvalidJsonKind::Json(e)))?;
        #[cfg(feature = "compress-rust")]
        return Ok(Raw(Arc::new(crate::compress::Precompressed::held(bytes))));
        #[cfg(not(feature = "compress-rust"))]
        Ok(Raw(bytes))
    }

    /// The JSON as it is held.
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes()
    }

    fn bytes(&self) -> &Bytes {
        #[cfg(feature = "compress-rust")]
        return self.0.identity();
        #[cfg(not(feature = "compress-rust"))]
        &self.0
    }
}

#[cfg(all(test, feature = "compress-rust"))]
impl Raw {
    /// For the test that reads a held value's zstd answer (`compress`).
    #[cfg(feature = "compress")]
    pub(crate) fn stored_started(&self) -> bool {
        self.0.started()
    }

    pub(crate) fn wait_stored(&self) {
        self.0.wait()
    }
}

impl std::fmt::Debug for Raw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The length and the start: a document can be large.
        let bytes = self.as_bytes();
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]);
        f.debug_struct("Raw").field("len", &bytes.len()).field("start", &start).finish()
    }
}

impl ToJson for Raw {
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self.as_bytes());
    }

    // Where the build compresses, this holds its compressed forms itself, a mark a kept answer
    // does not replay: its route is its handler's, in every build. Where the build does not, it
    // holds none and is left out all the same (docs/design/070-kept-pages.md).
    const __KEPT: crate::answer::sealed::Whole = crate::answer::sealed::Whole(false);

    /// `Raw::new` parsed it.
    fn __well_formed() -> bool {
        true
    }

    fn __into_response(self) -> crate::answer::sealed::JsonBody {
        #[cfg_attr(not(feature = "compress-rust"), allow(unused_mut))]
        let mut res = Response::new(Body::json::<Self>(self.bytes().clone()));
        #[cfg(feature = "compress-rust")]
        res.extensions_mut().insert(crate::compress::Stored(self.0));
        crate::answer::sealed::JsonBody(res)
    }
}

/// A struct whose members another object can hold: what a `#[serde(flatten)]` field writes.
/// `#[derive(ToJson)]` implements it for a struct with named fields, so
///
/// ```
/// #[derive(corten::ToJson)]
/// struct Dimension { id: u32, name: String }
///
/// #[derive(corten::ToJson)]
/// struct DimensionDetail {
///     #[serde(flatten)]
///     dimension: Dimension,
///     options: Vec<String>,
/// }
///
/// use corten::json::ToJson;
/// let detail = DimensionDetail { dimension: Dimension { id: 7, name: "Size".into() }, options: vec![] };
/// assert_eq!(detail.to_json(), r#"{"id":7,"name":"Size","options":[]}"#);
/// ```
///
/// writes the dimension's members in the detail's braces, as serde does, with the layout still
/// decided when the crate compiles. `Option` and `Box` of such a struct flatten too (`None`
/// writes nothing). Flattening anything else, a map or an enum, which serde lays out only when it
/// runs, does not compile:
///
/// ```compile_fail
/// #[derive(serde::Serialize, corten::ToJson)]
/// enum Kind { Size, Color }
///
/// #[derive(serde::Serialize, corten::ToJson)]
/// struct Detail {
///     #[serde(flatten)]
///     kind: Kind,
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`#[serde(flatten)]` needs a struct with named fields that derives ToJson; `{Self}` is not one",
    label = "flattened here",
    note = "a map or an enum is laid out only when serde runs; implement ToJson by hand for the outer type"
)]
pub trait ToJsonMembers {
    /// Appends the members, `"key":value` each, without braces: a comma before the first one
    /// unless `first` (nothing is in the object yet). Returns whether the object is still empty.
    fn write_json_members(&self, out: &mut Vec<u8>, first: bool) -> bool;
}

impl<T: ToJsonMembers> ToJsonMembers for Option<T> {
    #[inline]
    fn write_json_members(&self, out: &mut Vec<u8>, first: bool) -> bool {
        match self {
            Some(value) => value.write_json_members(out, first),
            None => first,
        }
    }
}

impl<T: ToJsonMembers + ?Sized> ToJsonMembers for Box<T> {
    #[inline]
    fn write_json_members(&self, out: &mut Vec<u8>, first: bool) -> bool {
        (**self).write_json_members(out, first)
    }
}

/// A map key: written as a JSON string (numbers, `bool` and `char` in quotes, as serde_json does).
///
/// An app's key type implements it by writing the text it stands for:
///
/// ```
/// use corten::json::{JsonKey, ToJson};
/// #[derive(PartialEq, Eq, PartialOrd, Ord)]
/// struct Sku(String);
/// impl JsonKey for Sku {
///     fn write_key(&self, out: &mut Vec<u8>) {
///         self.0.write_key(out)
///     }
/// }
/// let stock = std::collections::BTreeMap::from([(Sku("a\"1".into()), 3)]);
/// assert_eq!(stock.to_json(), r#"{"a\"1":3}"#);
/// ```
///
/// A key must be the text serde writes for it, or a derived type's map field changes when the key
/// gains this impl (that field is written by `ToJson` from then on, not by serde). An enum of unit
/// variants that derives `ToJson` and is externally tagged (serde's default) writes its name as a
/// JSON string, renames included, so the derive makes it a key too:
///
/// ```
/// use corten::json::ToJson;
/// #[derive(serde::Serialize, ToJson, PartialEq, Eq, PartialOrd, Ord)]
/// #[serde(rename_all = "snake_case")]
/// enum Stock { InStock, SoldOut }
/// let counts = std::collections::BTreeMap::from([(Stock::InStock, 1), (Stock::SoldOut, 2)]);
/// assert_eq!(counts.to_json(), serde_json::to_string(&counts).unwrap());
/// assert_eq!(counts.to_json(), r#"{"in_stock":1,"sold_out":2}"#);
/// ```
///
/// One that is internally or adjacently tagged or untagged writes an object or `null`, and one with a
/// variant that holds data writes an object for it, none of which is a key, so as a key it does not
/// compile:
///
/// ```compile_fail,E0277
/// #[derive(corten::ToJson, PartialEq, Eq, PartialOrd, Ord)]
/// #[serde(tag = "kind")]
/// enum Stock { InStock, SoldOut }
/// let _ = corten::json::to_vec(&std::collections::BTreeMap::from([(Stock::InStock, 1)]));
/// ```
///
/// ```compile_fail,E0277
/// #[derive(corten::ToJson, PartialEq, Eq, PartialOrd, Ord)]
/// #[serde(tag = "kind", content = "data")]
/// enum Stock { InStock, SoldOut }
/// let _ = corten::json::to_vec(&std::collections::BTreeMap::from([(Stock::InStock, 1)]));
/// ```
///
/// ```compile_fail,E0277
/// #[derive(corten::ToJson, PartialEq, Eq, PartialOrd, Ord)]
/// #[serde(untagged)]
/// enum Stock { InStock, SoldOut }
/// let _ = corten::json::to_vec(&std::collections::BTreeMap::from([(Stock::InStock, 1)]));
/// ```
///
/// ```compile_fail,E0277
/// #[derive(corten::ToJson, PartialEq, Eq, PartialOrd, Ord)]
/// enum Stock { InStock, Held(u32) }
/// let _ = corten::json::to_vec(&std::collections::BTreeMap::from([(Stock::InStock, 1)]));
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a map key ToJson can write (JsonKey)",
    note = "a key is text, a number, bool or char; for an app's own key type, implement corten::json::JsonKey for it, writing the text serde writes for it (an externally tagged enum of unit variants, serde's default, that derives ToJson is one already; a tagged or untagged one, or one with a variant that holds data, is not written as text)"
)]
pub trait JsonKey {
    /// Appends the key as one JSON string, quotes included.
    fn write_key(&self, out: &mut Vec<u8>);

    /// As `ToJson`'s: true for Corten's keys and the derive's, false for one written by hand. Not
    /// a public API.
    #[doc(hidden)]
    fn __well_formed() -> bool {
        false
    }
}

/// The escaped contents of a JSON string, without its quotes: what serde_json escapes (`"`, `\` and
/// control characters, `\n`-style where JSON has a short form), nothing else.
#[inline(always)]
fn str_body(out: &mut Vec<u8>, s: &str) {
    if crate::ascii::any(s.as_bytes(), crate::ascii::json) {
        escaped(out, s.as_bytes());
    } else {
        out.extend_from_slice(s.as_bytes());
    }
}

#[cold]
fn escaped(out: &mut Vec<u8>, bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let short: &[u8] = match b {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            b'\n' => b"\\n",
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            0x08 => b"\\b",
            0x0c => b"\\f",
            0..0x20 => b"",
            _ => continue,
        };
        out.extend_from_slice(&bytes[start..i]);
        if short.is_empty() {
            out.extend_from_slice(&[b'\\', b'u', b'0', b'0', HEX[(b >> 4) as usize], HEX[(b & 15) as usize]]);
        } else {
            out.extend_from_slice(short);
        }
        start = i + 1;
    }
    out.extend_from_slice(&bytes[start..]);
}

#[inline]
fn string(out: &mut Vec<u8>, s: &str) {
    out.push(b'"');
    str_body(out, s);
    out.push(b'"');
}

/// A number's digits. One digit, as many of a document's counts are, is pushed where the field is
/// written; a longer number is written by [`longer`].
#[inline(always)]
fn unsigned(out: &mut Vec<u8>, n: u64) {
    if n < 10 {
        out.push(b'0' + n as u8);
    } else {
        longer(out, n);
    }
}

/// The digits of any number: two from the table of pairs, and any other count two per division.
/// Out of line, so that [`unsigned`] is a compare and a push at each field.
#[inline(never)]
fn longer(out: &mut Vec<u8>, n: u64) {
    if (10..100).contains(&n) {
        let pair = n as usize * 2;
        out.extend_from_slice(&crate::ascii::PAIRS[pair..pair + 2]);
    } else {
        out.extend_from_slice(crate::ascii::digits(n, &mut [0; 20]));
    }
}

#[inline]
fn signed(out: &mut Vec<u8>, n: i64) {
    if n < 0 {
        out.push(b'-');
    }
    unsigned(out, n.unsigned_abs());
}

impl ToJson for str {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        string(out, self)
    }

    fn __well_formed() -> bool {
        true
    }
}

impl ToJson for String {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        string(out, self)
    }

    fn __well_formed() -> bool {
        true
    }
}

impl<T: ToJson + ToOwned + ?Sized> ToJson for Cow<'_, T> {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        (**self).write_json(out)
    }

    fn __json_size() -> Option<&'static SizeHint> {
        T::__json_size()
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl ToJson for char {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        string(out, self.encode_utf8(&mut [0; 4]))
    }

    fn __well_formed() -> bool {
        true
    }
}

impl ToJson for crate::i18n::Day {
    /// `"2026-09-02"`.
    fn write_json(&self, out: &mut Vec<u8>) {
        use std::io::Write as _;
        let _ = write!(out, "\"{self}\"");
    }

    fn __well_formed() -> bool {
        true
    }
}

impl ToJson for bool {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(if *self { b"true" } else { b"false" })
    }

    fn __well_formed() -> bool {
        true
    }
}

macro_rules! integers {
    ($write:ident as $wide:ty: $($t:ty),*) => {$(
        impl ToJson for $t {
            #[inline]
            fn write_json(&self, out: &mut Vec<u8>) {
                $write(out, *self as $wide)
            }

            fn __well_formed() -> bool {
                true
            }
        }

        impl JsonKey for $t {
            #[inline]
            fn write_key(&self, out: &mut Vec<u8>) {
                out.push(b'"');
                $write(out, *self as $wide);
                out.push(b'"');
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
integers!(unsigned as u64: u8, u16, u32, u64, usize);
integers!(signed as i64: i8, i16, i32, i64, isize);

macro_rules! wide_integers {
    ($($t:ty),*) => {$(
        impl ToJson for $t {
            fn write_json(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(self.to_string().as_bytes())
            }

            fn __well_formed() -> bool {
                true
            }
        }

        impl JsonKey for $t {
            fn write_key(&self, out: &mut Vec<u8>) {
                string(out, &self.to_string())
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
wide_integers!(u128, i128);

macro_rules! floats {
    ($($t:ty),*) => {$(
        /// The shortest digits that read back as the same number (an `f32`'s digits are the
        /// `f32`'s), a whole one with its fraction (`2.0`), an exponent when the magnitude is at
        /// least `1e16` or nonzero and below `1e-5` for an `f64` (`1e+16`, `5e-6`), at least `1e13` or
        /// nonzero and below `1e-6` for an `f32`, and `-0.0` as such; NaN and infinity, which JSON has no form for,
        /// are `null` (as serde_json writes them). A value a client should read as an integer is an
        /// integer type.
        impl ToJson for $t {
            #[inline]
            fn write_json(&self, out: &mut Vec<u8>) {
                if self.is_finite() {
                    out.extend_from_slice(zmij::Buffer::new().format_finite(*self).as_bytes())
                } else {
                    out.extend_from_slice(b"null")
                }
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
floats!(f32, f64);

impl ToJson for () {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"null")
    }

    fn __well_formed() -> bool {
        true
    }
}

impl<T: ToJson> ToJson for Option<T> {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        match self {
            Some(value) => value.write_json(out),
            None => out.extend_from_slice(b"null"),
        }
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

macro_rules! forward {
    ($($t:ty),*) => {$(
        impl<T: ToJson + ?Sized> ToJson for $t {
            #[inline]
            fn write_json(&self, out: &mut Vec<u8>) {
                (**self).write_json(out)
            }

            fn __json_size() -> Option<&'static SizeHint> {
                T::__json_size()
            }

            fn __well_formed() -> bool {
                T::__well_formed()
            }
        }
    )*};
}
forward!(&T, &mut T, Box<T>, Rc<T>, Arc<T>);

/// `[a,b,c]` from the items in order.
#[inline]
fn array<'a, T: ToJson + 'a>(out: &mut Vec<u8>, items: impl IntoIterator<Item = &'a T>) {
    out.push(b'[');
    let mut items = items.into_iter();
    if let Some(first) = items.next() {
        first.write_json(out);
        for item in items {
            out.push(b',');
            item.write_json(out);
        }
    }
    out.push(b']');
}

impl<T: ToJson> ToJson for [T] {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl<T: ToJson, const N: usize> ToJson for [T; N] {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl<T: ToJson> ToJson for VecDeque<T> {
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl<T: ToJson> ToJson for BTreeSet<T> {
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

impl<T: ToJson, S> ToJson for HashSet<T, S> {
    fn write_json(&self, out: &mut Vec<u8>) {
        array(out, self)
    }

    fn __well_formed() -> bool {
        T::__well_formed()
    }
}

macro_rules! tuples {
    ($(($first:ident $(, $rest:ident)*)),*) => {$(
        /// An array, as serde writes a tuple.
        impl<$first: ToJson $(, $rest: ToJson)*> ToJson for ($first, $($rest,)*) {
            #[allow(non_snake_case)]
            fn write_json(&self, out: &mut Vec<u8>) {
                let ($first, $($rest,)*) = self;
                out.push(b'[');
                $first.write_json(out);
                $(
                    out.push(b',');
                    $rest.write_json(out);
                )*
                out.push(b']');
            }

            fn __well_formed() -> bool {
                $first::__well_formed() $(&& $rest::__well_formed())*
            }
        }
    )*};
}
tuples!((A), (A, B), (A, B, C), (A, B, C, D), (A, B, C, D, E), (A, B, C, D, E, F));

impl JsonKey for str {
    #[inline]
    fn write_key(&self, out: &mut Vec<u8>) {
        string(out, self)
    }

    fn __well_formed() -> bool {
        true
    }
}

impl JsonKey for String {
    #[inline]
    fn write_key(&self, out: &mut Vec<u8>) {
        string(out, self)
    }

    fn __well_formed() -> bool {
        true
    }
}

impl JsonKey for Cow<'_, str> {
    #[inline]
    fn write_key(&self, out: &mut Vec<u8>) {
        string(out, self)
    }

    fn __well_formed() -> bool {
        true
    }
}

impl JsonKey for char {
    fn write_key(&self, out: &mut Vec<u8>) {
        string(out, self.encode_utf8(&mut [0; 4]))
    }

    fn __well_formed() -> bool {
        true
    }
}

impl JsonKey for bool {
    fn write_key(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(if *self { b"\"true\"" } else { b"\"false\"" })
    }

    fn __well_formed() -> bool {
        true
    }
}

macro_rules! forward_key {
    ($($t:ty),*) => {$(
        impl<K: JsonKey + ?Sized> JsonKey for $t {
            #[inline]
            fn write_key(&self, out: &mut Vec<u8>) {
                (**self).write_key(out)
            }

            fn __well_formed() -> bool {
                K::__well_formed()
            }
        }
    )*};
}
forward_key!(&K, Box<K>, Rc<K>, Arc<K>);

/// `{"k":v,...}` from the entries in order.
#[inline]
fn object<'a, K: JsonKey + ?Sized + 'a, V: ToJson + 'a>(out: &mut Vec<u8>, entries: impl IntoIterator<Item = (&'a K, &'a V)>) {
    out.push(b'{');
    let mut first = true;
    for (key, value) in entries {
        if !first {
            out.push(b',');
        }
        first = false;
        key.write_key(out);
        out.push(b':');
        value.write_json(out);
    }
    out.push(b'}');
}

impl<K: JsonKey, V: ToJson> ToJson for BTreeMap<K, V> {
    fn write_json(&self, out: &mut Vec<u8>) {
        object(out, self)
    }

    fn __well_formed() -> bool {
        K::__well_formed() && V::__well_formed()
    }
}

/// In the map's order, as serde_json writes it.
impl<K: JsonKey, V: ToJson, S> ToJson for HashMap<K, V, S> {
    fn write_json(&self, out: &mut Vec<u8>) {
        object(out, self)
    }

    fn __well_formed() -> bool {
        K::__well_formed() && V::__well_formed()
    }
}

fn any_value(value: &serde_json::Value, out: &mut Vec<u8>) {
    use serde_json::Value;
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(b) => b.write_json(out),
        Value::Number(n) => n.write_json(out),
        Value::String(s) => string(out, s),
        Value::Array(items) => array(out, items),
        Value::Object(members) => any_object(members, out),
    }
}

fn any_object(members: &serde_json::Map<String, serde_json::Value>, out: &mut Vec<u8>) {
    object(out, members)
}

/// An integer's digits; any other number is written by serde_json, which alone knows the text one has
/// under its feature `arbitrary_precision` (`-0` among them).
impl ToJson for serde_json::Number {
    fn write_json(&self, out: &mut Vec<u8>) {
        match (self.as_u64(), self.as_i64()) {
            (Some(n), _) => unsigned(out, n),
            (None, Some(n)) if n < 0 => signed(out, n),
            _ => __private::serde(self, out),
        }
    }

    fn __well_formed() -> bool {
        true
    }
}

macro_rules! serde_json_values {
    ($($t:ty: $write:path),*) => {$(
        /// Written as serde_json writes it, by the writers a derived type's fields use, into a vector
        /// sized as a derived type's is, but never starting past the 64 KiB ceiling: every route that
        /// answers a `Value` shares its size, so two large answers in a row say nothing about the next.
        impl ToJson for $t {
            fn write_json(&self, out: &mut Vec<u8>) {
                $write(self, out)
            }

            fn __json_size() -> Option<&'static SizeHint> {
                std::thread_local! {
                    static SIZE: std::cell::Cell<__private::Written> = const { std::cell::Cell::new(__private::Written::SHARED) };
                }
                Some(&SIZE)
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
serde_json_values!(serde_json::Value: any_value, serde_json::Map<String, serde_json::Value>: any_object);

macro_rules! by_serde {
    ($($t:ty),*) => {$(
        /// Written by serde_json, as its `Serialize` writes it.
        impl ToJson for $t {
            fn write_json(&self, out: &mut Vec<u8>) {
                __private::serde(self, out)
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
by_serde!(
    std::path::Path,
    std::path::PathBuf,
    std::net::IpAddr,
    std::net::Ipv4Addr,
    std::net::Ipv6Addr,
    std::net::SocketAddr,
    std::net::SocketAddrV4,
    std::net::SocketAddrV6,
    std::time::Duration,
    std::time::SystemTime
);

macro_rules! nonzero {
    ($($t:ty),*) => {$(
        /// The number, as serde writes it.
        impl ToJson for $t {
            #[inline]
            fn write_json(&self, out: &mut Vec<u8>) {
                self.get().write_json(out)
            }

            fn __well_formed() -> bool {
                true
            }
        }
    )*};
}
nonzero!(
    std::num::NonZeroU8,
    std::num::NonZeroU16,
    std::num::NonZeroU32,
    std::num::NonZeroU64,
    std::num::NonZeroU128,
    std::num::NonZeroUsize,
    std::num::NonZeroI8,
    std::num::NonZeroI16,
    std::num::NonZeroI32,
    std::num::NonZeroI64,
    std::num::NonZeroI128,
    std::num::NonZeroIsize
);

/// `null`, as serde writes it.
impl<T: ?Sized> ToJson for std::marker::PhantomData<T> {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"null")
    }

    fn __well_formed() -> bool {
        true
    }
}

/// The JSON text it holds, as it is.
#[cfg(feature = "types")]
impl ToJson for serde_json::value::RawValue {
    #[inline]
    fn write_json(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self.get().as_bytes())
    }

    fn __well_formed() -> bool {
        true
    }
}

/// Used by the code `#[derive(ToJson)]` generates. Not a public API.
#[doc(hidden)]
pub mod __private {
    use serde::Serialize;

    use super::ToJson;

    /// What a type's JSON wrote before on one thread, which [`to_vec`](super::to_vec) sizes the
    /// next vector from.
    #[doc(hidden)]
    #[derive(Clone, Copy, Debug)]
    pub struct Written {
        /// The size to start at, as far as [`MOST_START`](super::MOST_START) and `both` allow.
        pub(super) size: usize,
        /// What the last answer needed: its length and an eighth.
        pub(super) last: usize,
        /// The smaller of what the last two answers needed.
        pub(super) both: usize,
        /// Whether many routes write the type (a `serde_json::Value`), so two large answers in a
        /// row may come from routes other than the next one's, and nothing starts past
        /// [`MOST_START`](super::MOST_START).
        pub(super) shared: bool,
    }

    impl Written {
        /// Nothing written yet: the derive's start.
        pub const NEW: Written = Written { size: 0, last: 0, both: 0, shared: false };

        /// Nothing written yet, for a type many routes write.
        pub(super) const SHARED: Written = Written { shared: true, ..Written::NEW };

        /// The capacity the next answer starts at: the size, but past [`MOST_START`](super::MOST_START)
        /// only as far as both of the last two answers needed. One large answer leaves the next at no
        /// more than the ceiling or what the answer before it needed, whichever is more (112,500
        /// after a 100 KB answer then a 10 MB one), and steady large answers start at their own size.
        /// A shared type's answers never start past the ceiling.
        pub(super) fn start(self) -> usize {
            let most = if self.shared { super::MOST_START } else { self.both.max(super::MOST_START) };
            self.size.min(most)
        }

        /// After an answer of `len` bytes. The size goes up at once to what it needed and an eighth
        /// more, so a type whose values differ is sized for its larger ones. It comes down a
        /// thirty-second of the way while it is within four times what was written, so a mix within
        /// that does not shrink and grow again (HttpArena's `json-comp` answers, 4,190 to 8,397
        /// bytes, differ by twice; its `json` answers, 2 to 24 KiB, by up to twelve times, and those
        /// far apart are sized down at once), and at once past four times.
        pub(super) fn after(self, len: usize) -> Written {
            let want = len.saturating_add(len / 8);
            let size = if want >= self.size || self.size / 4 > len { want } else { self.size - (self.size - want) / 32 };
            Written { size, last: want, both: want.min(self.last), ..self }
        }
    }

    /// The size a type's JSON is written at on one thread, which [`to_vec`](super::to_vec) sizes
    /// the next vector from: one per derived type definition and thread, with instantiations of a
    /// generic definition sharing one; threads that answer at once do not all write one place for
    /// every answer.
    #[doc(hidden)]
    pub type SizeHint = std::thread::LocalKey<std::cell::Cell<Written>>;

    /// A string value whose quotes the derive wrote around it.
    #[inline(always)]
    pub fn str_body(out: &mut Vec<u8>, s: &str) {
        super::str_body(out, s)
    }

    /// A `Serialize` value, by serde_json.
    pub fn serde<T: Serialize + ?Sized>(value: &T, out: &mut Vec<u8>) {
        if let Err(error) = serde_json::to_writer(&mut *out, value) {
            panic!("a value in a ToJson type could not be written as JSON: {error}");
        }
    }

    // Method resolution picks `ViaToJson` when the field's type implements ToJson (it matches
    // without an extra reference) and falls back to `ViaSerialize`, as `html!` does for Render and
    // Display.
    pub struct Field<'a, T: ?Sized>(pub &'a T);

    pub trait ViaToJson {
        fn __write(&self, out: &mut Vec<u8>);
    }

    impl<T: ToJson + ?Sized> ViaToJson for Field<'_, T> {
        #[inline]
        fn __write(&self, out: &mut Vec<u8>) {
            self.0.write_json(out)
        }
    }

    pub trait ViaSerialize {
        fn __write(&self, out: &mut Vec<u8>);
    }

    impl<T: Serialize + ?Sized> ViaSerialize for &Field<'_, T> {
        fn __write(&self, out: &mut Vec<u8>) {
            serde(self.0, out)
        }
    }

    // A field's type, for `ToJson::__well_formed`, resolved as `Field` is: its `ToJson`'s answer,
    // or true for what serde_json writes. serde_json writes well-formed JSON for a `Serialize` that
    // follows serde's protocol (every derived one; a failure panics before anything is sent); one
    // written by hand that calls a map's `serialize_key` twice is not checked by serde_json, and
    // only a debug build's parse catches it.
    pub struct Type<T: ?Sized>(pub core::marker::PhantomData<T>);

    /// A derived type's `__well_formed`: its fields' answer, or true for a type already met in
    /// this question (the outermost call on this thread), so each type is expanded once however
    /// many fields reach it: a tree (`children: Vec<Node>`), a cycle, or a type many others hold.
    /// That is sound because every answer is an AND (fields, `Vec`, `Option`, maps, tuples): a
    /// `false` ends the whole question at once, so a type met again is either still being asked,
    /// and its own fields decide it there, or answered `true`.
    ///
    /// A type is keyed by its derive's own static (`mark`, one per definition, so two versions of
    /// a crate or two types of one name differ) and its `type_name` (one per generic instance,
    /// lifetimes left out, which do not change the answer). Two instances of one generic type
    /// share a key only if their type arguments print the same name, which `type_name` allows for
    /// types defined inside function bodies; a debug build parses every output, so a test still
    /// stops at a bad one there.
    pub fn well_formed(mark: &'static core::sync::atomic::AtomicU8, name: &'static str, fields: impl FnOnce() -> bool) -> bool {
        use std::cell::RefCell;
        thread_local! {
            // The types met in the current question, and how deep it is.
            static MET: RefCell<(Vec<(usize, &'static str)>, usize)> = const { RefCell::new((Vec::new(), 0)) };
        }
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                MET.with(|met| {
                    let mut met = met.borrow_mut();
                    met.1 -= 1;
                    if met.1 == 0 {
                        met.0.clear();
                    }
                });
            }
        }
        let key = (mark as *const _ as usize, name);
        let new = MET.with(|met| {
            let mut met = met.borrow_mut();
            if met.0.contains(&key) {
                return false;
            }
            met.0.push(key);
            met.1 += 1;
            true
        });
        if !new {
            return true;
        }
        let _done = Done;
        fields()
    }

    pub trait WellToJson {
        fn __well_formed(&self) -> bool;
    }

    impl<T: ToJson + ?Sized> WellToJson for Type<T> {
        #[inline]
        fn __well_formed(&self) -> bool {
            T::__well_formed()
        }
    }

    pub trait WellSerialize {
        fn __well_formed(&self) -> bool;
    }

    impl<T: Serialize + ?Sized> WellSerialize for &Type<T> {
        #[inline]
        fn __well_formed(&self) -> bool {
            true
        }
    }

    /// A type whose [`ToJsonMembers`](super::ToJsonMembers) the derive wrote, or an `Option` or
    /// `Box` of one, so its members are well formed where its `ToJson` is. Apart from that trait, so
    /// an app can still hold a `dyn ToJsonMembers`.
    pub trait DerivedMembers: ToJson {}

    impl<T: DerivedMembers> DerivedMembers for Option<T> {}

    impl<T: DerivedMembers + ?Sized> DerivedMembers for Box<T> {}

    // A flattened field's type, resolved the same way: the derive's members answer as their type's
    // `ToJson` does, and any others no, whatever that type's own `ToJson` or `Serialize` writes. A
    // flattened type parameter is not known to be derived, so its answer is no too.
    pub trait WellMembers {
        fn __members_well_formed(&self) -> bool;
    }

    impl<T: DerivedMembers + ?Sized> WellMembers for Type<T> {
        #[inline]
        fn __members_well_formed(&self) -> bool {
            T::__well_formed()
        }
    }

    pub trait HandMembers {
        fn __members_well_formed(&self) -> bool;
    }

    impl<T: ?Sized> HandMembers for &Type<T> {
        #[inline]
        fn __members_well_formed(&self) -> bool {
            false
        }
    }
}

/// A body with a JSON content type (`application/json`, or a `+json` one), up to the route's
/// limit ([`crate::App::body_limit`], 2 MiB unless set), read by
/// Corten's reader, or by serde_json where that reader gives up, which also says why one does not
/// read: a 415 for another content type, a 400 for JSON that does not parse or reads a value
/// through more than 128 types inside one another, or past 8 levels with more than 1 MiB of
/// stack, and a 422 naming the field for JSON that does not fit `T` ([`BodyRejection`]). Under
/// [`crate::App::api`], that 422 is a Problem Details document whose `fields` member names that
/// field's path (`lines[7].qty`).
impl<T: FromJson, S: Send + Sync> FromRequest<S> for Json<T> {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = BodyRejection;
    const PLANNED_BODY: crate::handler::PlannedBody = crate::handler::PlannedBody(true, true);

    async fn from_request(req: Request, _: &S) -> Result<Self, BodyRejection> {
        let limit = crate::extract::body_limit(req.extensions())?;
        json_body(req.headers().get(header::CONTENT_TYPE))?;
        let bytes = crate::extract::whole(crate::extract::into_body(req), limit).await?;
        parse_body(&bytes)
    }

    /// The same reader with the scope's limit given by the planned write: the type is checked
    /// before any of the body is read, and the body is read whole up to the limit as above.
    async fn __from_planned(
        headers: &http::HeaderMap,
        body: crate::body::Body,
        limit: usize,
        _: &S,
    ) -> Result<Self, BodyRejection> {
        json_body(headers.get(header::CONTENT_TYPE))?;
        let bytes = crate::extract::whole(body, limit).await?;
        parse_body(&bytes)
    }
}

/// `Json`'s 415 for a body that does not say it is JSON.
#[inline(always)]
fn json_body(kind: Option<&HeaderValue>) -> Result<(), BodyRejection> {
    // The content type every client sends compared whole first, so most bodies skip the parse.
    if !kind.is_some_and(|kind| kind.as_bytes() == crate::api::JSON.as_bytes() || kind.to_str().is_ok_and(is_json)) {
        return Err(BodyRejection::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Expected request with `Content-Type: application/json`",
        ));
    }
    Ok(())
}

/// A whole body read as `T`: Corten's reader, or serde_json where it gives up.
#[inline(always)]
fn parse_body<T: FromJson>(bytes: &[u8]) -> Result<Json<T>, BodyRejection> {
    if let Some(value) = std::str::from_utf8(bytes).ok().and_then(read::fast) {
        return Ok(Json(value));
    }
    from_bytes(bytes).map(Json)
}

/// Whether a `Content-Type` value is JSON, read as axum 0.8.9 read it with mime 0.3.17's grammar
/// (the tests below hold the cases): an `application/` type whose subtype, or whose last `+`
/// suffix, is `json`, in any case (`application/json`, `application/problem+json`, and, as
/// mime reads a subtype up to its `+`, `application/json+xml`), then parameters, each
/// `; name=value` with the value a token or quoted. A space may come before a parameter's name
/// and after a quoted value, nowhere else; a quoted value holds any visible character but `"`,
/// with no escapes. That is narrower than RFC 9110 (8.3.1), which allows a tab, a space before
/// `;` and escapes, and is kept so an app's clients are answered as before. A value that does not
/// parse is not JSON.
fn is_json(value: &str) -> bool {
    fn token(c: u8) -> bool {
        c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
    }
    /// The parameters after the first `;`, as mime reads them.
    fn parameters(b: &[u8]) -> bool {
        let mut at = 0;
        while at < b.len() {
            if b[at] == b' ' {
                at += 1;
                continue;
            }
            let name = at;
            while at < b.len() && token(b[at]) {
                at += 1;
            }
            if at == name || b.get(at) != Some(&b'=') {
                return false;
            }
            at += 1;
            if b.get(at) == Some(&b'"') {
                at += 1;
                let open = at;
                loop {
                    match b.get(at) {
                        Some(b'"') if at > open => break,
                        Some(&c) if c > 31 && c != 127 => at += 1,
                        _ => return false,
                    }
                }
                at += 1;
                while b.get(at) == Some(&b' ') {
                    at += 1;
                }
                match b.get(at) {
                    None => {}
                    Some(b';') => at += 1,
                    Some(_) => return false,
                }
            } else {
                let start = at;
                while at < b.len() && token(b[at]) {
                    at += 1;
                }
                match b.get(at) {
                    None => {}
                    Some(b';') if at > start => at += 1,
                    Some(_) => return false,
                }
            }
        }
        true
    }
    let b = value.as_bytes();
    let Some(slash) = b.iter().position(|&c| !token(c)) else { return false };
    if slash == 0 || b[slash] != b'/' {
        return false;
    }
    let sub = slash + 1;
    let (mut end, mut plus) = (sub, None);
    while end < b.len() && token(b[end]) {
        if b[end] == b'+' && end > sub {
            plus = Some(end);
        }
        end += 1;
    }
    if end < b.len() && !(b[end] == b';' && end > sub && parameters(&b[end + 1..])) {
        return false;
    }
    let (subtype, suffix) = match plus {
        Some(plus) => (&value[sub..plus], Some(&value[plus + 1..end])),
        None => (&value[sub..end], None),
    };
    value[..slash].eq_ignore_ascii_case("application")
        && (subtype.eq_ignore_ascii_case("json") || suffix.is_some_and(|suffix| suffix.eq_ignore_ascii_case("json")))
}

/// `bytes` read by serde_json, or why not: a 422 naming the field (`target: invalid value ..`)
/// for a value that does not fit `T`, a 400 for JSON that does not parse or a value past the bounds
/// on nesting ([`nest`]), refused as serde_json refuses arrays nested too deep.
fn from_bytes<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, BodyRejection> {
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let bounded = nest::Bounded::new(&mut json, nest::Inside::begin());
    let value = serde_path_to_error::deserialize(bounded).map_err(|error| match error.inner().classify() {
        serde_json::error::Category::Data if !nest::refused(error.inner()) => {
            let text = format!("Failed to deserialize the JSON body into the target type: {error}");
            let rejection = BodyRejection::new(StatusCode::UNPROCESSABLE_ENTITY, text);
            match field(error.path(), error.inner()) {
                Some((name, message)) => rejection.with_field(name, message),
                None => rejection,
            }
        }
        _ => syntax(error),
    })?;
    json.end().map_err(syntax)?;
    Ok(value)
}

/// The path of the field that does not fit and what is wrong with it, or `None` when serde's path
/// has a part it could not read. serde reports a field that is missing or given twice at the value
/// that holds it, with the field's name in the message alone, so that name is added to the path.
#[cfg(feature = "json")]
fn field(path: &serde_path_to_error::Path, error: &serde_json::Error) -> Option<(String, String)> {
    if path.iter().any(|segment| matches!(segment, serde_path_to_error::Segment::Unknown)) {
        return None;
    }
    let text = error.to_string();
    let position = format!(" at line {} column {}", error.line(), error.column());
    let message = text.strip_suffix(&position).unwrap_or(&text);
    let named = in_message(message);
    let name = match (path.iter().next(), named) {
        (Some(_), Some(named)) => format!("{path}.{named}"),
        (Some(_), None) => path.to_string(),
        (None, named) => named?.to_owned(),
    };
    Some((name, message.to_owned()))
}

/// The field a "missing field" or "duplicate field" message of serde's names.
#[cfg(feature = "json")]
fn in_message(message: &str) -> Option<&str> {
    let rest = message.strip_prefix("missing field `").or_else(|| message.strip_prefix("duplicate field `"))?;
    rest.strip_suffix('`').filter(|name| !name.is_empty() && !name.contains('`'))
}

#[cold]
fn syntax(error: impl std::fmt::Display) -> BodyRejection {
    BodyRejection::new(StatusCode::BAD_REQUEST, format!("Failed to parse the request body as JSON: {error}"))
}

impl<T> From<T> for Json<T> {
    fn from(value: T) -> Self {
        Json(value)
    }
}

impl<T> std::ops::Deref for Json<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> std::ops::DerefMut for Json<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;
    use crate::body::to_bytes;
    use serde::Serialize;

    /// serde_json's bytes for `value`, for comparing.
    fn serde<T: Serialize + ?Sized>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
    }

    #[track_caller]
    fn same<T: ToJson + Serialize + ?Sized>(value: &T) {
        assert_eq!(value.to_json(), serde(value));
    }

    #[derive(Serialize, ToJson)]
    struct Line<'a> {
        id: &'a str,
        title: String,
        quantity: i64,
        price: f64,
        rating: Option<String>,
        tags: Vec<String>,
        r#type: char,
        ok: bool,
    }

    #[derive(Serialize, ToJson)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Renamed {
        item_id: u32,
        #[serde(rename = "Weird \"key\"\n")]
        odd: (),
        #[serde(skip)]
        _hidden: u8,
        #[serde(skip_serializing, default)]
        _also_hidden: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<&'static str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        list: Vec<u8>,
        lines: Vec<Line<'static>>,
        shared: Box<str>,
        nested: Box<Option<Unit>>,
    }

    /// Every field can be left out, so the commas are decided as the fields are written.
    #[derive(Serialize, ToJson)]
    struct Sparse {
        #[serde(skip_serializing_if = "Option::is_none")]
        a: Option<u8>,
        #[serde(skip_serializing_if = "Option::is_none")]
        b: Option<u8>,
        c: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        d: Option<u8>,
    }

    #[derive(Serialize, ToJson)]
    struct Unit;

    #[derive(Serialize, ToJson)]
    struct Id(u64);

    #[derive(Serialize, ToJson)]
    struct Pair(&'static str, i8);

    #[derive(Serialize, ToJson)]
    #[serde(transparent)]
    struct Cents {
        value: i64,
    }

    #[derive(Serialize, ToJson)]
    struct Page<T, const N: usize> {
        rows: Vec<T>,
        size: [u8; 2],
        total: usize,
    }

    #[derive(Serialize, ToJson)]
    #[serde(rename_all = "snake_case")]
    enum Status {
        InStock,
        #[serde(rename = "gone")]
        SoldOut,
        Count(u32),
        Pair(u8, String),
        Moved {
            to: String,
            #[serde(rename = "When")]
            when: u64,
        },
    }

    #[derive(Serialize, ToJson)]
    #[serde(tag = "op", rename_all = "lowercase")]
    enum Change {
        Upsert { id: String, n: i32 },
        Delete { id: String },
        Reset,
    }

    #[derive(Serialize, ToJson)]
    #[serde(tag = "t", content = "c")]
    enum Adjacent {
        A,
        B(u8),
        C(u8, u8),
        D { x: i8 },
    }

    #[derive(Serialize, ToJson)]
    #[serde(untagged)]
    enum Either {
        Nothing,
        Number(f32),
        Two(u8, u8),
        Named { name: &'static str },
    }

    /// A type from "another crate": `Serialize` only, written by serde_json inside a derived type.
    #[derive(Serialize)]
    struct Foreign {
        at: &'static str,
    }

    #[derive(Serialize, ToJson)]
    struct WithForeign {
        when: Foreign,
        many: Vec<Foreign>,
    }

    /// A struct flattened into others: `Sparse`'s members may all be left out.
    #[derive(Serialize, ToJson)]
    #[serde(rename_all = "camelCase")]
    struct Flat {
        #[serde(flatten)]
        sparse: Sparse,
        item_id: u8,
        #[serde(flatten)]
        maybe: Option<Id2>,
        #[serde(flatten)]
        boxed: Box<Id2>,
    }

    #[derive(Serialize, ToJson)]
    struct Id2 {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<u8>,
        #[serde(rename = "Kind")]
        kind: &'static str,
    }

    /// Only flattened fields, the first of which may write nothing.
    #[derive(Serialize, ToJson)]
    struct OnlyFlat {
        #[serde(flatten)]
        empty: AllOptional,
        #[serde(flatten)]
        after: AllOptional,
    }

    #[derive(Serialize, ToJson)]
    struct AllOptional {
        #[serde(skip_serializing_if = "Option::is_none")]
        a: Option<u8>,
    }

    #[derive(Serialize, ToJson)]
    struct Empty {}

    #[derive(Serialize, ToJson)]
    struct AroundEmpty {
        #[serde(flatten)]
        empty: Empty,
        x: u8,
        #[serde(flatten)]
        again: Empty,
    }

    /// Transparent, so its one field is written as itself: a map, which no other struct flattens.
    #[derive(Serialize, ToJson)]
    #[serde(transparent)]
    struct FlatAlone {
        #[serde(flatten)]
        counts: BTreeMap<&'static str, u8>,
    }

    #[derive(Serialize, ToJson)]
    #[serde(tag = "op")]
    enum FlatChange {
        Set {
            #[serde(flatten)]
            id: Id2,
            n: i8,
        },
        Wrap {
            #[serde(flatten)]
            only: AllOptional,
        },
    }

    #[test]
    fn flattened_structs_write_what_serde_json_writes() {
        let id = |id| Id2 { id, kind: "k" };
        for (a, b, d) in [(None, None, None), (Some(1), None, Some(4)), (None, Some(2), None)] {
            for maybe in [None, Some(id(Some(9))), Some(id(None))] {
                same(&Flat { sparse: Sparse { a, b, c: 3, d }, item_id: 5, maybe, boxed: Box::new(id(None)) });
            }
        }
        for (a, b) in [(None, None), (Some(1), None), (None, Some(2)), (Some(1), Some(2))] {
            same(&OnlyFlat { empty: AllOptional { a }, after: AllOptional { a: b } });
        }
        same(&AroundEmpty { empty: Empty {}, x: 1, again: Empty {} });
        same(&FlatAlone { counts: [("a", 1), ("b", 2)].into() });
        same(&FlatChange::Set { id: id(Some(1)), n: -1 });
        same(&FlatChange::Set { id: id(None), n: 0 });
        same(&FlatChange::Wrap { only: AllOptional { a: None } });
        same(&FlatChange::Wrap { only: AllOptional { a: Some(3) } });
    }

    #[test]
    fn derived_types_write_what_serde_json_writes() {
        let line = |id, title: &str| Line {
            id,
            title: title.into(),
            quantity: -3,
            price: 0.1 + 0.2,
            rating: None,
            tags: vec!["a".into(), "<b>".into()],
            r#type: 'é',
            ok: true,
        };
        same(&line("l1", "Plain"));
        same(&Renamed {
            item_id: 7,
            odd: (),
            _hidden: 1,
            _also_hidden: 2,
            note: None,
            list: vec![],
            lines: vec![line("l1", "Q \"quoted\" \\ back\tslash \u{1} \u{1f} \u{7f} 日本 🎴"), line("", "")],
            shared: "x".into(),
            nested: Box::new(Some(Unit)),
        });
        same(&Renamed {
            item_id: 0,
            odd: (),
            _hidden: 0,
            _also_hidden: 0,
            note: Some("n"),
            list: vec![1, 2],
            lines: vec![],
            shared: "".into(),
            nested: Box::new(None),
        });
        for (a, b, d) in
            [(None, None, None), (Some(1), None, None), (None, Some(2), None), (None, None, Some(4)), (Some(1), Some(2), Some(4))]
        {
            same(&Sparse { a, b, c: 3, d });
        }
        same(&Unit);
        same(&Id(u64::MAX));
        same(&Pair("p", i8::MIN));
        same(&Cents { value: -150 });
        same(&Page::<_, 3> { rows: vec![Id(1), Id(2)], size: [1, 2], total: 2 });
        same(&Page::<u8, 0> { rows: vec![], size: [0, 0], total: 0 });
        for status in [
            Status::InStock,
            Status::SoldOut,
            Status::Count(3),
            Status::Pair(1, "x".into()),
            Status::Moved { to: "y".into(), when: 9 },
        ] {
            same(&status);
        }
        for change in [Change::Upsert { id: "a".into(), n: -1 }, Change::Delete { id: "b".into() }, Change::Reset] {
            same(&change);
        }
        for adjacent in [Adjacent::A, Adjacent::B(1), Adjacent::C(1, 2), Adjacent::D { x: -1 }] {
            same(&adjacent);
        }
        for either in [Either::Nothing, Either::Number(1.5), Either::Two(1, 2), Either::Named { name: "n" }] {
            same(&either);
        }
        same(&WithForeign { when: Foreign { at: "2026-10-24" }, many: vec![Foreign { at: "a" }, Foreign { at: "b" }] });
    }

    /// Each case the app guide (Numbers in JSON) describes, as text: the guide states it, so a change in serde_json
    /// or zmij shows here rather than leaving the guide wrong.
    #[test]
    fn floats_are_written_as_the_json_guide_says() {
        let f64s: &[(f64, &str)] = &[
            (2.0, "2.0"),
            (-0.0, "-0.0"),
            (9999999999999998.0, "9999999999999998.0"),
            (1e16, "1e+16"),
            (-1e16, "-1e+16"),
            (1e-5, "0.00001"),
            (9.999999999999999e-6, "9.999999999999999e-6"),
            (9e-6, "9e-6"),
            (5e-6, "5e-6"),
            (0.0, "0.0"),
            (f64::NAN, "null"),
            (f64::INFINITY, "null"),
            (f64::NEG_INFINITY, "null"),
        ];
        for (value, text) in f64s {
            assert_eq!(String::from_utf8(to_vec(value)).unwrap(), *text, "{value:e}");
            same(value);
        }
        let f32s: &[(f32, &str)] = &[
            (2.0, "2.0"),
            (-0.0, "-0.0"),
            (0.1, "0.1"),
            (9999999e6, "9999999000000.0"),
            (1e13, "1e+13"),
            (1e-6, "0.000001"),
            (9.999999e-7, "9.999999e-7"),
            (9e-7, "9e-7"),
        ];
        for (value, text) in f32s {
            assert_eq!(String::from_utf8(to_vec(value)).unwrap(), *text, "{value:e}");
            same(value);
        }
    }

    #[test]
    fn std_types_write_what_serde_json_writes() {
        let text: String = (0u8..0x80).map(char::from).chain("é日🎴\u{2028}".chars()).collect();
        for len in 0..text.len() {
            if text.is_char_boundary(len) {
                same(&text[..len]);
            }
        }
        for n in [0.0, -0.0, 1.0, 0.1, 1e21, 1e-7, 123456789.125, f64::MAX, f64::MIN_POSITIVE, 5e-324, f64::NAN, f64::INFINITY] {
            same(&n);
            same(&(n as f32));
        }
        for n in [0, 1, 9, 10, 99, 100, 12_345, -1, -9, -10, -99, -100, i64::MAX, i64::MIN] {
            same(&n);
            same(&(n as u64));
            same(&(n as i8));
            same(&(n as u16));
            same(&(n as i32));
            same(&(n as usize));
            same(&(n as isize));
            same(&(n as u128));
            same(&(n as i128 * 1_000_000_000_000));
        }
        same(&(1u8, "two", [3.5f64], ((),), vec![Some(true), None]));
        let mut by_id = HashMap::new();
        by_id.insert(7u32, "seven");
        by_id.insert(70, "seventy");
        by_id.insert(7_000, "seven thousand");
        same(&by_id);
        let mut by_change = BTreeMap::new();
        by_change.insert(-100i64, "down");
        by_change.insert(-7, "less");
        by_change.insert(100, "up");
        same(&by_change);
        let mut flags = BTreeMap::new();
        flags.insert(true, 'y');
        flags.insert(false, 'n');
        same(&flags);
        let mut names: BTreeMap<String, Vec<i16>> = BTreeMap::new();
        names.insert("a\"b".into(), vec![-1, 2]);
        same(&names);
        same(&serde_json::json!({ "id": "item_1", "price": 0.5, "tags": ["a", "<b>"], "none": null }));
    }

    /// `longer` writes any number, one digit too, though `unsigned` gives it none: every number to
    /// four digits, then the last number of each count of digits and the first of the next, to
    /// the longest.
    #[test]
    fn longer_writes_any_number() {
        let ends = (1..20).flat_map(|digits| [10u64.pow(digits) - 1, 10u64.pow(digits)]).chain([u64::MAX]);
        for n in (0..10_000).chain(ends) {
            let mut out = Vec::new();
            longer(&mut out, n);
            assert_eq!(out, n.to_string().into_bytes());
            same(&n);
        }
    }

    /// The std types a schema is given for are written as serde writes them, alone and in a map.
    #[test]
    fn std_types_with_a_schema_write_what_serde_json_writes() {
        use std::{
            borrow::Cow,
            marker::PhantomData,
            net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6},
            num::{NonZeroI8, NonZeroU128, NonZeroU32},
            path::{Path, PathBuf},
            time::{Duration, SystemTime},
        };
        let v4 = Ipv4Addr::new(10, 0, 0, 1);
        let v6 = Ipv6Addr::LOCALHOST;
        same(&v4);
        same(&v6);
        same(&IpAddr::V4(v4));
        same(&SocketAddr::new(IpAddr::V6(v6), 443));
        same(&SocketAddrV4::new(v4, 80));
        same(&SocketAddrV6::new(v6, 8080, 0, 0));
        same(Path::new("a/\"b\""));
        same(&PathBuf::from("c"));
        same(&Duration::new(1, 5));
        same(&(SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000, 7)));
        same(&NonZeroU32::new(7).unwrap());
        same(&NonZeroI8::new(-8).unwrap());
        same(&NonZeroU128::new(u128::MAX).unwrap());
        same(&PhantomData::<String>);
        same(&Cow::<Inner>::Owned(Inner { a: 1 }));
        same(&Cow::Borrowed(&[1u8, 2][..]));
        let mut waits: BTreeMap<String, Duration> = BTreeMap::new();
        waits.insert("a".into(), Duration::from_millis(1500));
        same(&waits);
        #[cfg(feature = "types")]
        {
            let raw = serde_json::value::RawValue::from_string(" {\"a\": [1, 2]} ".trim().into()).unwrap();
            same(&raw);
            let mut held: BTreeMap<String, Box<serde_json::value::RawValue>> = BTreeMap::new();
            held.insert("x".into(), raw);
            same(&held);
        }
    }

    /// A std type serde cannot always write panics as serde's error says, as any field whose own
    /// `Serialize` fails: a `SystemTime` before the epoch (a path that is not UTF-8 is the other).
    #[test]
    #[should_panic(expected = "SystemTime must be later than UNIX_EPOCH")]
    fn a_std_type_serde_refuses_panics() {
        let before = std::time::SystemTime::UNIX_EPOCH - std::time::Duration::from_secs(1);
        let _ = before.to_json();
    }

    #[derive(Clone, Serialize, ToJson)]
    struct Inner {
        a: u8,
    }

    #[tokio::test]
    async fn writes_what_serde_json_writes() {
        let value = serde_json::json!({ "id": "item_1", "price": 0.5, "tags": ["a", "<b>"], "none": null });
        let ours = Json(&value).into_response();
        assert_eq!(ours.status(), StatusCode::OK);
        assert_eq!(ours.headers()[header::CONTENT_TYPE], "application/json");
        let expected = serde_json::to_vec(&value).unwrap();
        assert_eq!(http_body::Body::size_hint(ours.body()).exact(), Some(expected.len() as u64));
        assert_eq!(to_bytes(ours.into_body(), usize::MAX).await.unwrap(), expected);
    }

    #[test]
    fn a_derived_type_sizes_its_next_vector_from_its_last() {
        let first = to_vec(&Id(12_345));
        assert_eq!(first, b"12345");
        assert_eq!(Id::__json_size().unwrap().get().size, 5);
        assert_eq!(<Arc<Id>>::__json_size().map(|s| s as *const _), Id::__json_size().map(|s| s as *const _));
    }

    #[derive(ToJson)]
    struct Note(String);

    #[derive(ToJson)]
    struct Wrapper<T>(T);

    /// A string `len` bytes long as JSON, quotes included.
    fn note(len: usize) -> Note {
        Note("x".repeat(len - 2))
    }

    /// The capacity the next Note starts at on this thread.
    fn note_size() -> usize {
        start_size::<Note>()
    }

    /// The next vector starts at the size the last answer left, and one huge answer leaves one
    /// small answer after it at the 64 KiB ceiling, not at its own size, and the next at its need.
    #[test]
    fn a_small_answer_after_a_huge_one_starts_at_most_at_the_ceiling_and_the_next_at_its_need() {
        assert_eq!(to_vec(&note(800)).len(), 800);
        assert_eq!(note_size(), 900);
        assert_eq!(to_vec(&note(800)).capacity(), 900);
        assert_eq!(to_vec(&note(1 << 20)).len(), 1 << 20);
        assert_eq!(note_size(), 65_536);
        let small = to_vec(&note(102));
        assert_eq!((small.len(), small.capacity()), (102, 65_536));
        assert_eq!(Note::__json_size().unwrap().get().size, 114);
        assert_eq!(to_vec(&note(102)).capacity(), 128);
    }

    /// Answers that take turns at 4,190 and 8,397 bytes (HttpArena's `json-comp` answers)
    /// all start where the larger fits, the size moving between 9,299 and 9,446 bytes: never
    /// shrunk below the larger nor grown again.
    #[test]
    fn a_steady_mix_of_sizes_stays_sized_for_the_larger() {
        to_vec(&note(8_397));
        let mut starts = Vec::new();
        for _ in 0..20 {
            starts.push(to_vec(&note(4_190)).capacity());
            starts.push(to_vec(&note(8_397)).capacity());
        }
        assert!(starts.chunks(2).all(|turn| turn == [9_446, 9_299]), "{starts:?}");
        assert_eq!(note_size(), 9_446);
    }

    /// Steady answers past 64 KiB start where they fit, as they did before the ceiling, from the
    /// third on: the first large answer after small ones starts at the small size and grows, the
    /// second at the ceiling, and the third at its own size.
    #[test]
    fn steady_answers_past_the_ceiling_start_at_their_own_size() {
        for (len, start) in [(300_000, 337_500), (1 << 20, 1_179_648)] {
            to_vec(&note(100));
            assert_eq!(to_vec(&note(len)).len(), len);
            assert_eq!(note_size(), 65_536);
            to_vec(&note(len));
            assert_eq!(note_size(), start);
            assert_eq!(to_vec(&note(len)).capacity(), start);
            assert_eq!(to_vec(&note(len)).capacity(), start);
        }
    }

    /// A size comes down at once only past four times what was written: after 20,000 bytes (a size
    /// of 22,500), 5,624 bytes starts the next at its own need and 5,625 only a thirty-second lower.
    #[test]
    fn a_size_comes_down_at_once_only_past_four_times_what_was_written() {
        to_vec(&note(20_000));
        to_vec(&note(5_624));
        assert_eq!(note_size(), 5_624 + 703);
        to_vec(&note(20_000));
        to_vec(&note(5_625));
        assert_eq!(note_size(), 22_500 - (22_500 - 6_328) / 32);
    }

    /// A non-divisible size uses integer division for the straight-down boundary: 101 / 4 is 25,
    /// so 24 bytes goes straight to its need while 25 bytes takes the thirty-second step.
    #[test]
    fn a_non_divisible_size_uses_the_integer_division_boundary() {
        let size = __private::Written { size: 101, last: 0, both: 0, shared: false };
        assert_eq!(size.after(24).size, 27);
        assert_eq!(size.after(25).size, 99);
    }

    /// Generic instantiations intentionally share the derive's one thread-local size cell.
    #[test]
    fn generic_instantiations_share_one_size_hint_on_a_thread() {
        let string = Wrapper::<String>::__json_size().unwrap() as *const _;
        let byte = Wrapper::<u8>::__json_size().unwrap() as *const _;
        assert_eq!(string, byte);

        let string_json = to_vec(&Wrapper::<String>("x".repeat(198)));
        assert_eq!(Wrapper::<u8>::__json_size().unwrap().get().size, string_json.len() + string_json.len() / 8);
        let byte_json = to_vec(&Wrapper::<u8>(7));
        assert_eq!(Wrapper::<String>::__json_size().unwrap().get().size, byte_json.len() + byte_json.len() / 8);
    }

    /// Two large answers in a row are trusted: the small answer after them starts at their size
    /// once, the cost of starting steady large answers where they fit, and the next at its own.
    #[test]
    fn a_small_answer_after_two_large_ones_starts_at_their_size_once() {
        to_vec(&note(10_000_000));
        to_vec(&note(10_000_000));
        let small = to_vec(&note(21));
        assert_eq!((small.len(), small.capacity()), (21, 11_250_000));
        assert_eq!(to_vec(&note(21)).capacity(), 128);
    }

    /// From a size above the ceiling, one huge answer leaves the next no more than what both of
    /// the last two answers needed: after steady 60,000-byte answers (a size of 67,500), a 10 MB
    /// answer leaves a small one at 67,500, and after a 300,000-byte run then 100,000-byte answers
    /// that the size is still coming down from, at 112,500.
    #[test]
    fn a_huge_answer_after_a_size_past_the_ceiling_leaves_at_most_what_the_last_two_needed() {
        for _ in 0..3 {
            to_vec(&note(60_000));
        }
        assert_eq!(note_size(), 67_500);
        to_vec(&note(10_000_000));
        assert_eq!(to_vec(&note(21)).capacity(), 67_500);
        assert_eq!(note_size(), 128);

        for len in [300_000, 300_000, 100_000, 100_000] {
            to_vec(&note(len));
        }
        assert!(Note::__json_size().unwrap().get().size > 300_000);
        assert_eq!(note_size(), 112_500);
        to_vec(&note(10_000_000));
        assert_eq!(to_vec(&note(21)).capacity(), 112_500);
    }

    /// One thread's answers do not size another's, either way.
    #[test]
    fn a_size_is_each_threads_own() {
        to_vec(&note(900));
        assert_eq!(note_size(), 1_012);
        std::thread::spawn(|| {
            assert_eq!(Note::__json_size().unwrap().get().size, 0);
            to_vec(&note(9_000));
            assert_eq!(note_size(), 10_125);
        })
        .join()
        .unwrap();
        assert_eq!(note_size(), 1_012);
    }

    /// A `serde_json` value or map starts its next vector at what its kind wrote before, each kind
    /// its own and held to the same ceiling as a derived type; a number has no size.
    #[test]
    fn a_serde_json_value_or_map_starts_its_next_vector_at_what_its_kind_wrote() {
        let value = serde_json::json!({ "name": "x".repeat(990) });
        assert_eq!(to_vec(&value).len(), 1_001);
        assert_eq!(to_vec(&value).capacity(), 1_126);
        let map = value.as_object().unwrap();
        assert_eq!(start_size::<serde_json::Map<String, serde_json::Value>>(), 128);
        to_vec(map);
        assert_eq!(to_vec(map).capacity(), 1_126);
        assert!(serde_json::Number::__json_size().is_none());

        to_vec(&serde_json::json!({ "name": "x".repeat(1 << 20) }));
        let small = serde_json::json!({ "name": "x" });
        assert_eq!(to_vec(&small).capacity(), 65_536);
        assert_eq!(to_vec(&small).capacity(), 128);
    }

    /// A `Value` is written as serde_json writes it: every kind, text with every byte JSON escapes at
    /// each place in a word, and numbers at the ends of their kinds.
    #[test]
    fn a_serde_json_value_writes_what_serde_json_writes() {
        use serde_json::{Map, Number, Value, json};
        let same = |value: &Value| {
            assert_eq!(value.to_json(), serde(value), "{value:?}");
            assert_eq!(json!([value, { "k": value }]).to_json(), serde(&json!([value, { "k": value }])), "{value:?}");
            if let Value::Object(members) = value {
                assert_eq!(members.to_json(), serde(members));
            }
        };
        for value in [json!(null), json!(true), json!(false), json!([]), json!({}), json!([[], {}, [{}]]), json!("")] {
            same(&value);
        }
        for n in [0, 9, 10, 99, 100, 12_345, i64::MAX as u64, u64::MAX] {
            same(&json!(n));
        }
        for n in [-1, -9, -10, -100, i64::MIN] {
            same(&json!(n));
        }
        for n in [0.0, -0.0, 1.5, -2.5e-7, 2.0, 1e16, 5e-324, f64::MAX, f64::NAN] {
            same(&json!(n));
        }
        for text in ["0", "-0", "-0.0", "1e5", "18446744073709551616", "-9223372036854775809", "0.1000"] {
            let number: Number = text.parse().unwrap();
            assert_eq!(number.to_json(), serde(&number), "{text}");
            same(&Value::Number(number));
        }
        for b in (0..0x80u8).chain([0xe9]) {
            for at in 0..18 {
                let mut text = "a".repeat(at);
                text.push(b as char);
                text.push_str("tail");
                same(&json!({ (text.as_str()): text }));
            }
        }
        let members: Map<String, Value> = [("z", json!(1)), ("a", json!([1, "é"])), ("", json!(null))].map(|(k, v)| (k.to_owned(), v)).into_iter().collect();
        same(&Value::Object(members));
    }

    /// Two 10 MB values in a row do not start the next value past the ceiling, as two of a derived
    /// type would: other routes write `Value` too. A steady large value grows from the ceiling.
    #[test]
    fn a_serde_json_value_never_starts_past_the_ceiling() {
        let huge = serde_json::Value::String("x".repeat(10_000_000));
        assert_eq!(to_vec(&huge).len(), 10_000_002);
        assert_eq!(to_vec(&huge).len(), 10_000_002);
        let small = to_vec(&serde_json::json!("x"));
        assert_eq!((small.len(), small.capacity()), (3, 65_536));
        assert_eq!(start_size::<serde_json::Value>(), 128);
    }

    /// A value's and a map's sizes are each thread's own, either way, as a derived type's are.
    #[test]
    fn a_serde_json_value_or_maps_size_is_each_threads_own() {
        type Map = serde_json::Map<String, serde_json::Value>;
        let value = serde_json::json!({ "name": "x".repeat(990) });
        let map = value.as_object().unwrap().clone();
        to_vec(&value);
        to_vec(&map);
        assert_eq!((start_size::<serde_json::Value>(), start_size::<Map>()), (1_126, 1_126));
        std::thread::spawn(|| {
            assert_eq!((start_size::<serde_json::Value>(), start_size::<Map>()), (128, 128));
            let value = serde_json::json!({ "name": "x".repeat(8_990) });
            to_vec(&value);
            to_vec(value.as_object().unwrap());
            assert_eq!((start_size::<serde_json::Value>(), start_size::<Map>()), (10_126, 10_126));
        })
        .join()
        .unwrap();
        assert_eq!((start_size::<serde_json::Value>(), start_size::<Map>()), (1_126, 1_126));
    }

    #[derive(Debug, PartialEq, FromJson)]
    struct Alert {
        email: String,
        target: Option<u32>,
    }

    /// The extractor's answer for one request: the value, or the rejection's status and text.
    async fn read<T: FromJson + std::fmt::Debug>(ct: Option<&str>, body: &'static [u8]) -> (String, String) {
        let mut req = Request::post("/").extension(crate::Signal::with_body_limit(crate::extract::BODY_LIMIT));
        if let Some(ct) = ct {
            req = req.header(header::CONTENT_TYPE, ct);
        }
        let ours = Json::<T>::from_request(req.body(Body::from(body)).unwrap(), &()).await;
        match ours {
            Ok(Json(v)) => ("ok".into(), format!("{v:?}")),
            Err(e) => (e.status().to_string(), e.body_text()),
        }
    }

    /// A `Value` field: read by the reader's nested path, beside the top-level `Value` that
    /// serde_json reads once.
    #[derive(Debug, PartialEq, FromJson)]
    struct HoldsValue {
        v: serde_json::Value,
    }

    /// The extractor's answer through the planned write's reader, with `limit` as the scope's.
    async fn read_planned<T: FromJson + std::fmt::Debug>(ct: &str, body: Vec<u8>, limit: usize) -> (String, String) {
        let mut headers = http::HeaderMap::new();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(ct).unwrap());
        match <Json<T> as FromRequest<()>>::__from_planned(&headers, Body::from(body), limit, &()).await {
            Ok(Json(v)) => ("ok".into(), format!("{v:?}")),
            Err(e) => (e.status().to_string(), e.body_text()),
        }
    }

    /// The same through the stages' reader, with `limit` on the request's signal.
    async fn read_staged<T: FromJson + std::fmt::Debug>(ct: &str, body: Vec<u8>, limit: usize) -> (String, String) {
        let req = Request::post("/")
            .extension(crate::Signal::with_body_limit(limit))
            .header(header::CONTENT_TYPE, ct)
            .body(Body::from(body))
            .unwrap();
        match Json::<T>::from_request(req, &()).await {
            Ok(Json(v)) => ("ok".into(), format!("{v:?}")),
            Err(e) => (e.status().to_string(), e.body_text()),
        }
    }

    async fn problem_body(rejection: BodyRejection) -> String {
        let response = crate::api::render_json_failure(crate::http::IntoResponse::into_response(rejection), false, None, false);
        String::from_utf8(to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
    }

    async fn read_problem<T: FromJson + std::fmt::Debug>(ct: &str, body: Vec<u8>, limit: usize, planned: bool) -> String {
        let rejection = if planned {
            let mut headers = http::HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(ct).unwrap());
            <Json<T> as FromRequest<()>>::__from_planned(&headers, Body::from(body), limit, &()).await.map(|_| ())
        } else {
            let req = Request::post("/")
                .extension(crate::Signal::with_body_limit(limit))
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .unwrap();
            Json::<T>::from_request(req, &()).await.map(|_| ())
        };
        problem_body(rejection.unwrap_err()).await
    }

    /// Every limit `Json<Value>` holds a body to, a whole `Value` and
    /// a `Value` field alike, through the stages'
    /// reader and the planned write's: nesting to 127 levels (serde_json's recursion limit), the
    /// body limit, the content type, trailing text, text that does not parse, and the 100 levels
    /// the reader follows before it gives the text to serde_json. Each answer, value or refusal, is
    /// the one serde_json's reader gives (`from_bytes`), so none depends on which reader took it.
    #[tokio::test]
    async fn a_value_body_keeps_every_limit_on_both_paths() {
        let nested = |open: &str, close: &str, levels: usize| format!("{}{}", open.repeat(levels), close.repeat(levels));
        let deep = |levels: usize| nested("[", "]", levels);
        let deep_object = |levels: usize| format!("{}1{}", r#"{"a":"#.repeat(levels), "}".repeat(levels));
        let recursion = "400 Bad Request";
        let limit = 64;
        // Each text's answer alone and as a field, one level deeper.
        let cases: Vec<(String, &str, &str)> = vec![
            (deep(99), "ok", "ok"),
            (deep(100), "ok", "ok"),
            (deep(101), "ok", "ok"),
            (deep(126), "ok", "ok"),
            (deep(127), "ok", recursion),
            (deep(128), recursion, recursion),
            (deep(1000), recursion, recursion),
            (deep_object(101), "ok", "ok"),
            (deep_object(127), "ok", recursion),
            (deep_object(128), recursion, recursion),
            (r#"{"a":[1,{"b":null}]}  "#.into(), "ok", "ok"),
            (" [1,2] \n".into(), "ok", "ok"),
            (r#"{"a":1} x"#.into(), "400 Bad Request", "400 Bad Request"),
            (r#"[1,2]]"#.into(), "400 Bad Request", "400 Bad Request"),
            (r#"{"a":[1,}"#.into(), "400 Bad Request", "400 Bad Request"),
            (r#"{"a":"\x"}"#.into(), "400 Bad Request", "400 Bad Request"),
            (format!(r#"{{"a":"{}"}}"#, "x".repeat(limit)), "413 Payload Too Large", "413 Payload Too Large"),
        ];
        for (text, alone, field) in &cases {
            for (shape, body, status) in [("alone", text.clone(), alone), ("as a field", format!(r#"{{"v":{text}}}"#), field)] {
                let body = body.into_bytes();
                // Over the limit only where the case says so: the field's wrapper adds 6 bytes.
                let limit = if *status == "413 Payload Too Large" { limit } else { 1 << 20 };
                let oracle = |answer: Result<String, BodyRejection>| match answer {
                    Ok(v) => ("ok".to_string(), v),
                    Err(e) => (e.status().to_string(), e.body_text()),
                };
                let expected = if shape == "alone" {
                    oracle(from_bytes::<serde_json::Value>(&body).map(|v| format!("{v:?}")))
                } else {
                    oracle(from_bytes::<HoldsValue>(&body).map(|v| format!("{v:?}")))
                };
                for ct in ["application/json", "text/plain"] {
                    let (staged, planned) = if shape == "alone" {
                        (
                            read_staged::<serde_json::Value>(ct, body.clone(), limit).await,
                            read_planned::<serde_json::Value>(ct, body.clone(), limit).await,
                        )
                    } else {
                        (
                            read_staged::<HoldsValue>(ct, body.clone(), limit).await,
                            read_planned::<HoldsValue>(ct, body.clone(), limit).await,
                        )
                    };
                    assert_eq!(staged, planned, "{shape} {ct}: {text:.40}");
                    if ct == "text/plain" {
                        assert_eq!(staged.0, "415 Unsupported Media Type", "{shape}: {text:.40}");
                        continue;
                    }
                    assert_eq!(staged.0, *status, "{shape}: {text:.40} {}", staged.1);
                    if *status == "413 Payload Too Large" {
                        assert_eq!(staged.1, "Failed to buffer the request body: length limit exceeded");
                        continue;
                    }
                    assert_eq!(staged, expected, "{shape}: {text:.40}");
                    if *status == recursion && (text.starts_with("[[") || text.starts_with(r#"{"a":{"#)) {
                        assert!(staged.1.contains("recursion limit exceeded"), "{shape}: {}", staged.1);
                    }
                }
            }
        }
        // The reader takes a whole `Value`, and leaves one too deep for it or with trailing text to
        // serde_json.
        let body = r#"{"a":[1,{"b":"c"}]}"#;
        assert!(super::read::fast::<serde_json::Value>(body).is_some());
        assert!(super::read::fast::<serde_json::Value>(&deep(100)).is_some());
        assert!(super::read::fast::<serde_json::Value>(&deep(101)).is_none());
        assert!(super::read::fast::<serde_json::Value>(r#"{"a":1} x"#).is_none());
    }

    #[tokio::test]
    async fn json_names_the_same_bad_field_with_both_readers() {
        #[derive(Debug)]
        struct SerdeAlerts;

        impl<'de> serde::Deserialize<'de> for SerdeAlerts {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
                <Vec<Alert> as serde::Deserialize>::deserialize(de).map(|_| Self)
            }
        }

        impl FromJson for SerdeAlerts {}

        let valid = r#"[{"email":"a@b.c","target":1}]"#;
        assert!(super::read::fast::<Vec<Alert>>(valid).is_some());
        assert!(super::read::fast::<SerdeAlerts>(valid).is_none());

        let invalid = br#"[{"email":"a@b.c","target":-1}]"#;
        let content_type = Some("application/json");
        let derived = read::<Vec<Alert>>(content_type, invalid).await;
        assert_eq!(derived, read::<SerdeAlerts>(content_type, invalid).await);
        assert_eq!(derived.0, StatusCode::UNPROCESSABLE_ENTITY.to_string());
        assert!(derived.1.contains("[0].target:"), "{}", derived.1);
    }

    #[test]
    #[allow(dead_code)]
    fn json_field_names_follow_serde_paths_and_own_field_messages() {
        #[derive(serde::Deserialize)]
        struct Address {
            street: String,
        }

        #[derive(serde::Deserialize)]
        struct Line {
            qty: u8,
        }

        #[derive(serde::Deserialize)]
        struct Order {
            ship_to: Address,
            lines: Vec<Line>,
        }

        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RenamedInput {
            item_id: String,
        }

        #[derive(serde::Deserialize)]
        struct QuotedValue {
            qty: u8,
        }

        #[derive(serde::Deserialize)]
        struct QuotedInput {
            values: HashMap<String, QuotedValue>,
        }

        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Known {
            value: u8,
        }

        #[derive(serde::Deserialize)]
        struct MapValue {
            qty: u8,
        }

        #[derive(serde::Deserialize)]
        struct MapInput {
            values: HashMap<String, MapValue>,
        }

        #[derive(serde::Deserialize)]
        enum Choice {
            Move { target: u8 },
        }

        fn named<T: serde::de::DeserializeOwned>(body: &str) -> Option<(String, String)> {
            let mut json = serde_json::Deserializer::from_str(body);
            let error = match serde_path_to_error::deserialize::<_, T>(&mut json) {
                Ok(_) => panic!("the test input should not fit its type"),
                Err(error) => error,
            };
            field(error.path(), error.inner())
        }

        assert_eq!(
            named::<Order>(r#"{"ship_to":{"street":"x"},"lines":[{"qty":"x"}]}"#),
            Some(("lines[0].qty".into(), "invalid type: string \"x\", expected u8".into()))
        );
        assert_eq!(
            named::<Order>(r#"{"ship_to":{"street":7},"lines":[]}"#),
            Some(("ship_to.street".into(), "invalid type: integer `7`, expected a string".into()))
        );
        assert_eq!(named::<Order>(r#"{"ship_to":{},"lines":[]}"#).map(|(name, _)| name), Some("ship_to.street".into()));
        assert_eq!(named::<Order>(r#"{"lines":[]}"#).map(|(name, _)| name), Some("ship_to".into()));
        assert_eq!(named::<RenamedInput>(r#"{"itemId":7}"#).map(|(name, _)| name), Some("itemId".into()));
        let quoted = named::<QuotedInput>(r#"{"values":{"odd\"key":{"qty":"x"}}}"#).map(|(name, _)| name);
        assert_eq!(quoted, Some("values.odd\"key.qty".into()));
        assert_eq!(crate::html::json_string(quoted.as_deref().unwrap()), r#""values.odd\"key.qty""#);
        assert_eq!(named::<Known>(r#"{"value":1,"extra":2}"#).map(|(name, _)| name), Some("extra".into()));
        assert_eq!(named::<Known>(r#"{"value":1,"value":2}"#).map(|(name, _)| name), Some("value".into()));
        assert_eq!(
            named::<MapInput>(r#"{"values":{"odd.key":{"qty":"x"}}}"#).map(|(name, _)| name),
            Some("values.odd.key.qty".into())
        );
        assert_eq!(named::<Choice>(r#"{"Move":{"target":"x"}}"#).map(|(name, _)| name), Some("Move.target".into()));
        assert_eq!(named::<Choice>(r#"{"Move":{}}"#).map(|(name, _)| name), Some("Move.target".into()));
    }

    /// A field with the name of the value that holds it is named in full.
    #[test]
    #[allow(dead_code)]
    fn a_json_field_named_like_its_parent_keeps_both_names() {
        #[derive(Debug, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Address {
            address: String,
        }

        #[derive(Debug, serde::Deserialize)]
        struct Input {
            address: Address,
        }

        let name = |body: &str| {
            let mut json = serde_json::Deserializer::from_str(body);
            let error = serde_path_to_error::deserialize::<_, Input>(&mut json).unwrap_err();
            field(error.path(), error.inner()).map(|(name, _)| name)
        };
        assert_eq!(name(r#"{"address":{}}"#).as_deref(), Some("address.address"));
        assert_eq!(name(r#"{"address":{"address":"a","address":"b"}}"#).as_deref(), Some("address.address"));
        assert_eq!(name(r#"{"address":{"address":"a","street":"b"}}"#).as_deref(), Some("address.street"));
        assert_eq!(name("{}").as_deref(), Some("address"));
    }

    #[test]
    #[allow(dead_code)]
    fn an_unknown_serde_path_does_not_name_a_field() {
        #[derive(Debug, serde::Deserialize)]
        struct Value {
            qty: u8,
        }

        #[derive(Debug, serde::Deserialize)]
        struct Input {
            values: HashMap<u8, Value>,
        }

        let mut json = serde_json::Deserializer::from_str(r#"{"values":{"not-a-number":{"qty":1}}}"#);
        let error = serde_path_to_error::deserialize::<_, Input>(&mut json).unwrap_err();
        assert!(error.path().iter().any(|segment| matches!(segment, serde_path_to_error::Segment::Unknown)));
        assert_eq!(field(error.path(), error.inner()), None);
    }

    #[test]
    fn only_serde_s_own_wording_supplies_a_field_name() {
        assert_eq!(in_message("missing field `email`"), Some("email"));
        assert_eq!(in_message("duplicate field `email`"), Some("email"));
        assert_eq!(in_message("unknown field `extra`, expected `value`"), None);
        assert_eq!(in_message("missing field ``"), None);
        assert_eq!(in_message("missing field `secret` from application validation"), None);
        assert_eq!(in_message("missing field `a` or `b`"), None);
    }

    #[test]
    fn a_custom_deserializer_message_is_not_treated_as_a_serde_field() {
        #[derive(Debug)]
        struct Custom;

        impl<'de> serde::Deserialize<'de> for Custom {
            fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
                use serde::de::Error as _;
                Err(D::Error::custom("missing field `secret` from application validation"))
            }
        }

        let mut json = serde_json::Deserializer::from_str("{}");
        let error = serde_path_to_error::deserialize::<_, Custom>(&mut json).unwrap_err();
        assert_eq!(field(error.path(), error.inner()), None);
    }

    #[tokio::test]
    #[allow(dead_code)]
    async fn json_body_problem_fields_are_identical_for_staged_and_planned_readers() {
        #[derive(Debug, FromJson)]
        struct Input {
            ship_to: Address,
        }

        #[derive(Debug, FromJson)]
        struct Address {
            street: String,
        }

        #[derive(Debug, serde::Deserialize)]
        struct SerdeOnlyInput {
            ship_to: SerdeOnlyAddress,
        }

        #[derive(Debug, serde::Deserialize)]
        struct SerdeOnlyAddress {
            street: String,
        }

        impl FromJson for SerdeOnlyInput {}

        let body = br#"{"ship_to":{"street":7}}"#.to_vec();
        let direct = problem_body(from_bytes::<Input>(&body).map(|_| ()).unwrap_err()).await;
        let staged = read_problem::<Input>("application/json", body.clone(), usize::MAX, false).await;
        let planned = read_problem::<Input>("application/json", body, usize::MAX, true).await;
        assert_eq!(staged, direct);
        assert_eq!(planned, direct);
        assert_eq!(
            staged,
            r#"{"title":"Unprocessable Entity","status":422,"detail":"Failed to deserialize the JSON body into the target type: ship_to.street: invalid type: integer `7`, expected a string at line 1 column 22","fields":{"ship_to.street":"invalid type: integer `7`, expected a string"}}"#
        );

        let body = br#"{"ship_to":{"street":7}}"#.to_vec();
        let direct = problem_body(from_bytes::<SerdeOnlyInput>(&body).map(|_| ()).unwrap_err()).await;
        let staged = read_problem::<SerdeOnlyInput>("application/json", body.clone(), usize::MAX, false).await;
        let planned = read_problem::<SerdeOnlyInput>("application/json", body, usize::MAX, true).await;
        assert_eq!(staged, direct);
        assert_eq!(planned, direct);
        assert_eq!(
            staged,
            r#"{"title":"Unprocessable Entity","status":422,"detail":"Failed to deserialize the JSON body into the target type: ship_to.street: invalid type: integer `7`, expected a string at line 1 column 22","fields":{"ship_to.street":"invalid type: integer `7`, expected a string"}}"#
        );
    }

    #[test]
    fn json_is_application_json_or_a_json_suffix_with_parameters_that_parse() {
        // As axum 0.8.9 (mime 0.3.17) read each.
        for (value, json) in [
            ("application/json", true),
            ("application/json; charset=utf-8", true),
            ("APPLICATION/JSON", true),
            ("application/problem+json", true),
            ("application/vnd.api+json;charset=\"utf-8\"", true),
            ("application/json;", true),
            ("application/json;x=1;", true),
            ("application/json;;", false),
            ("application/json; ;x=1", false),
            ("application/json;x", false),
            ("application/jsonx", false),
            ("application/+json", false),
            ("text/plain", false),
            ("text/json", false),
            (" application/json", false),
            ("application/json ", false),
            ("application", false),
            ("application/json; x=\"a;b\"", true),
            ("application/json; charset=\"utf-8\" ", true),
            ("application/json;  x=1", true),
            ("application/json; ", true),
            ("application/json;x=", true),
            ("application/json+xml", true),
            ("application/a+b+json", true),
            ("application/json;x=\"\"", false),
            ("application/json;x=;", false),
            ("application/json ;x=1", false),
            ("application/json;\tx=1", false),
            ("application/json;x=1 ", false),
            ("application/json;x=\"a\"b", false),
            ("application/;x=1", false),
            ("/json", false),
        ] {
            assert_eq!(is_json(value), json, "{value}");
        }
    }

    /// What axum 0.8.9's `Json` answered for each body below under a JSON content type, as an
    /// `Alert` and as a `serde_json::Value` (its status, or `ok`, and its text or the value): the
    /// reader answered the same while axum was Corten's, and still does.
    const AXUM_0_8_9: [(&str, &str, &str, &str); 12] = [
            ("ok", "Alert { email: \"a@b.c\", target: Some(5) }", "ok", "Object {\"email\": String(\"a@b.c\"), \"target\": Number(5)}"),
            ("ok", "Alert { email: \"a@b.c\", target: None }", "ok", "Object {\"email\": String(\"a@b.c\"), \"extra\": Array [Number(1), Object {\"x\": Number(2)}], \"target\": Null}"),
            ("ok", "Alert { email: \"a@b.c\", target: None }", "ok", "Object {\"email\": String(\"a@b.c\")}"),
            ("ok", "Alert { email: \"a@b.c\", target: Some(7) }", "ok", "Object {\"email\": String(\"a@b.c\"), \"target\": Number(7)}"),
            ("422 Unprocessable Entity", "Failed to deserialize the JSON body into the target type: missing field `email` at line 1 column 12", "ok", "Object {\"target\": Number(5)}"),
            ("422 Unprocessable Entity", "Failed to deserialize the JSON body into the target type: target: invalid value: integer `-1`, expected u32 at line 1 column 28", "ok", "Object {\"email\": String(\"a@b.c\"), \"target\": Number(-1)}"),
            ("422 Unprocessable Entity", "Failed to deserialize the JSON body into the target type: duplicate field `email` at line 1 column 35", "ok", "Object {\"email\": String(\"x\"), \"target\": Number(5)}"),
            ("400 Bad Request", "Failed to parse the request body as JSON: EOF while parsing an object at line 1 column 16", "400 Bad Request", "Failed to parse the request body as JSON: EOF while parsing an object at line 1 column 16"),
            ("400 Bad Request", "Failed to parse the request body as JSON: trailing characters at line 1 column 19", "400 Bad Request", "Failed to parse the request body as JSON: trailing characters at line 1 column 19"),
            ("ok", "Alert { email: \"a@b.c\", target: Some(5) }", "ok", "Array [String(\"a@b.c\"), Number(5)]"),
            ("400 Bad Request", "Failed to parse the request body as JSON: email: invalid unicode code point at line 1 column 11", "400 Bad Request", "Failed to parse the request body as JSON: email: invalid unicode code point at line 1 column 11"),
            ("400 Bad Request", "Failed to parse the request body as JSON: EOF while parsing a value at line 1 column 0", "400 Bad Request", "Failed to parse the request body as JSON: EOF while parsing a value at line 1 column 0"),
    ];

    #[tokio::test]
    async fn reads_a_body_as_axum_did() {
        let json = [
            Some("application/json"),
            Some("application/json; charset=utf-8"),
            Some("APPLICATION/JSON"),
            Some("application/problem+json"),
        ];
        let other = [None, Some("application/json;;"), Some("text/plain"), Some("application/jsonx")];
        let bodies: [&[u8]; 12] = [
            br#"{"email":"a@b.c","target":5}"#,
            br#"{"target":null,"email":"a@b.c","extra":[1,{"x":2}]}"#,
            br#"{"email":"a@b.c"}"#,
            br#" {"email" : "a\u0040b.c" , "target" : 7 } "#,
            br#"{"target":5}"#,
            br#"{"email":"a@b.c","target":-1}"#,
            br#"{"email":"a@b.c","target":5,"email":"x"}"#,
            br#"{"email":"a@b.c""#,
            br#"{"email":"a@b.c"} x"#,
            br#"["a@b.c",5]"#,
            b"{\"email\":\"\xff\"}",
            b"",
        ];
        let unsupported =
            ("415 Unsupported Media Type".to_string(), "Expected request with `Content-Type: application/json`".to_string());
        for (body, (alert, alert_text, value, value_text)) in bodies.iter().zip(AXUM_0_8_9) {
            let text = String::from_utf8_lossy(body);
            for ct in json {
                assert_eq!(read::<Alert>(ct, body).await, (alert.to_string(), alert_text.to_string()), "{ct:?} {text}");
                assert_eq!(
                    read::<serde_json::Value>(ct, body).await,
                    (value.to_string(), value_text.to_string()),
                    "{ct:?} {text}"
                );
            }
            for ct in other {
                assert_eq!(read::<Alert>(ct, body).await, unsupported, "{ct:?} {text}");
                assert_eq!(read::<serde_json::Value>(ct, body).await, unsupported, "{ct:?} {text}");
            }
        }
        assert_eq!(read::<Alert>(Some("application/json"), bodies[0]).await.0, "ok");
    }

    #[derive(Debug, serde::Deserialize)]
    struct SelfOption(#[allow(dead_code)] Option<Box<SelfOption>>);
    impl FromJson for SelfOption {}

    #[derive(Debug, serde::Deserialize)]
    struct SelfBox(#[allow(dead_code)] Box<SelfBox>);
    impl FromJson for SelfBox {}

    #[derive(Debug, FromJson)]
    struct SelfDerived(#[allow(dead_code)] Option<Box<SelfDerived>>);

    #[derive(Debug, FromJson)]
    struct Tree(#[allow(dead_code)] Option<Vec<Tree>>);

    #[derive(Debug, FromJson)]
    struct Chain {
        #[allow(dead_code)]
        next: Option<Box<Chain>>,
    }

    /// A body whose value is read through more than 128 types inside one another is a 400, as JSON
    /// nested too deep is, so a body's cost and depth stay proportional to its length; a
    /// body up to the bound reads, and a value that does not fit is still a 422.
    #[tokio::test]
    async fn a_value_read_through_too_many_types_is_a_400() {
        let ct = Some("application/json");
        let refused = |(status, text): (String, String)| {
            assert_eq!(status, "400 Bad Request", "{text}");
            assert!(text.starts_with("Failed to parse the request body as JSON: "), "{text}");
            assert!(text.contains("a value nests at most 128 types deep"), "{text}");
        };
        // The type that ends first: without the bound it reads, and the test fails there.
        let nested = |n: usize| -> &'static [u8] { ("[".repeat(n) + &"]".repeat(n)).leak().as_bytes() };
        assert_eq!(read::<Tree>(ct, nested(64)).await.0, "ok");
        refused(read::<Tree>(ct, nested(65)).await);
        for body in [&b"1"[..], b" 1", b"[1]", b"{\"a\":1}", b"\"\xff\""] {
            refused(read::<SelfOption>(ct, body).await);
            refused(read::<SelfBox>(ct, body).await);
            refused(read::<SelfDerived>(ct, body).await);
        }
        assert_eq!(read::<SelfOption>(ct, b"null").await, ("ok".into(), "SelfOption(None)".into()));
        assert_eq!(read::<SelfDerived>(ct, b"null").await, ("ok".into(), "SelfDerived(None)".into()));
        let chain = |n: usize| -> &'static [u8] { ("{\"next\":".repeat(n) + "null" + &"}".repeat(n)).leak().as_bytes() };
        assert_eq!(read::<Chain>(ct, chain(127)).await.0, "ok");
        let (status, text) = read::<Chain>(ct, chain(128)).await;
        assert_eq!(status, "400 Bad Request");
        assert!(text.contains("recursion limit exceeded"), "{text}");
        let (status, text) = read::<Alert>(ct, br#"{"email":"a@b.c","target":"x"}"#).await;
        assert_eq!(status, "422 Unprocessable Entity", "{text}");
    }

    /// A deep body reads in a debug build: 127 objects inside one another, with an `Option` and a
    /// `Box` at each level, read by serde_json through the bound on types and the path that names
    /// a field. `Level` has no reader of its own (its `FromJson` is empty), so serde_json reads
    /// it; `Chain`'s derived reader gives up past 100 levels, so serde_json reads it too.
    #[test]
    fn a_deep_body_reads_through_serde_json_and_the_bound() {
        #[derive(Debug, serde::Deserialize)]
        struct Level {
            #[allow(dead_code)]
            next: Option<Box<Level>>,
        }
        impl FromJson for Level {}
        let deepest = ("{\"next\":".repeat(127) + "null" + &"}".repeat(127)).leak().as_bytes();
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
                runtime.block_on(async {
                    let text = std::str::from_utf8(deepest).unwrap();
                    assert!(read::fast::<Level>(text).is_none(), "Level has no reader of its own");
                    assert!(read::fast::<Chain>(text).is_none(), "Chain's reader gives up");
                    assert_eq!(read::<Level>(Some("application/json"), deepest).await.0, "ok");
                    assert_eq!(read::<Chain>(Some("application/json"), deepest).await.0, "ok");
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
