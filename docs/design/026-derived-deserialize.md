# <a id="choice-derived-deserialize"></a>**`#[derive(Fields)]`, `#[derive(UrlValue)]` and `#[derive(FromJson)]` write serde's `Deserialize` themselves, as serde's derive writes it.**

[Back to the design index](../design.md#choices)

Each already reads a
type's `#[serde(..)]` attributes to name a form's keys, a URL's words or a JSON reply's fields,
so with serde's derive beside it the attributes had two readers and a type derived two things
for one meaning. The impl follows serde_derive's for the attributes these types use (names,
aliases, defaults, `skip`, `other`, `deny_unknown_fields`, `borrow`, `bound`, `expecting`,
`transparent`, and the bounds serde infers) and the shapes `FromJson` reads (named, tuple,
newtype and unit structs, enums of unit variants), and refuses at compile time one that reads
the type another way (`flatten`, `with`, `from`, `tag` and the like), whose field takes a type
of its own. For `FromJson` this also means its reader and the `Deserialize` it falls back to
come from one reading of the attributes. A type whose `Deserialize` is written by hand, or by
serde for an attribute `FromJson` refuses, is made a `FromJson` with an empty impl, which
serde_json reads through that `Deserialize`: the derive never guesses at another impl, and
serde's derive beside it is a second impl (E0119). Since `Fields` and `UrlValue` write the
`Deserialize` `FromJson` would, they write its `FromJson` and schema too (features `json` and
`types`), so a form's input is read from JSON and is an agent tool's input with no derive beside
theirs, and `FromJson` beside them is a second impl as well. A generic `Fields` or `UrlValue`
type's `FromJson` is the trait's own body, which hands the text to serde_json, under
`Self: DeserializeOwned` (a generic `#[derive(FromJson)]` keeps Corten's reader): the bounds
serde infers for its `Deserialize` (`T: Default` for a defaulted `T`, a bound on `T::Assoc`) are
not one per parameter, and a reader written against them would have to repeat each. So a generic
form or URL-value type is read by serde_json, a value nested in another twice (the reader finds
its text, serde_json reads it), with no way back to the reader: `FromJson` beside `Fields` and
an empty impl are both a second impl. An enum with `#[serde(other)]` is read by the reader up to
a word it does not know, where it gives up on the whole text and serde_json reads it again, and
is described as any string. One whose `Deserialize` borrows from its input cannot be a
`FromJson`, which reads owned values. Not chosen: depending on serde_derive from
`corten-macros`, which builds on `proc_macro` alone, or keeping the second derive, which a
derive cannot add to the item it reads
([#763 Corten's form, route and JSON readers still require serde's Deserialize beside their own derives, and FromJson allocates every string it reads from an upstream body](https://github.com/corten-run/corten/issues/763),
[#1042 Let FromJson generate its required Deserialize implementation](https://github.com/corten-run/corten/issues/1042)).

Stands on: platform (serde_derive 1.0.230's impl and bound inference, which
`crates/corten/tests/derived_deserialize.rs` holds this one to by reading each of its types
twice, with this derive and with serde's, and comparing values, errors and the names passed to
the deserializer; and rustc reporting a cycle error (E0391) naming `SHAPE` when a `Fields`
type's rows reach that type through a path or another type, which is all that refuses such rows at compile
time, so the reader never follows keys deeper than the types go; the `compile_fail,E0391`
doctests in `crates/corten/src/form.rs` hold it); measured (reading a seven-field form costs
9,241 instructions before, on `62eb57f7`, and after, on `8cd5934e`: callgrind, release build,
1,200 reads less 200 over 1,000, three runs each,
`form::de::tests::what_reading_a_form_costs`; reading the item benchmark's 500
API responses costs 265,550,044 instructions through `FromJson` and 438,766,522 through
serde_json alone, before, on `c65c10ec` with serde's derive, and after, on `a791d9ba` with this
one and again on `58b8c2f8`: callgrind, release build, `read_cost` in `examples/card-market`,
two runs each; a generic `Fields` or `UrlValue` type's read through serde_json, and an
`#[serde(other)]` enum's second read, are not measured); reasoned (`corten-macros` keeps no
dependencies); value (one way to do each thing and a small surface, Values 5 and 6).

Revisit when: a serde release changes what its derive writes for these attributes, which the
twin tests would show; or apps need an attribute this refuses often enough that a type of their
own is the second way; or generic `Fields` or `UrlValue` types, or `#[serde(other)]` enums, are
common enough that their serde_json read shows in a measured page or API, which would ask for a
reader that repeats serde's inferred bounds or reads past a word it does not know; or rustc stops
reporting that `SHAPE` cycle, or those doctests stop failing on a new toolchain, which would ask
for another refusal of rows that reach their own type (the reader's depth is bounded either
way, [Limit 35](../design.md#limit-form-nesting)).

Last checked: 2026-11-06, the form read at `8cd5934e`; 2026-11-08, the JSON read for `FromJson`
at `a791d9ba` and `58b8c2f8`; 2026-11-09, serde_derive 1.0.229 at `b44bd54b` (the twin tests, on
the branch merged onto the integration tip); 2026-11-12, one reading for `FromJson`'s reader and
`Deserialize`, with the `transparent` twins `Phantom` (beside a `PhantomData`) and `Named`
(beside a defaulted field), on the branch from `24062789`; 2026-11-13, serde_derive 1.0.229's
`allow_transparent` (a path type whose last segment is `PhantomData`), with the twins `Count`
(a tuple), `Scored` (a `default = "path"` field), `Wrapped<T>` and `Qualified`
(`<u8 as Marked>::PhantomData`), on the branch merged with `b7916d9e`; 2026-11-14, the form read
again at `4674d1d3` and with rows in rows at `16525bc5`: 9,222 instructions a read in both
(callgrind, release build, 1,200 reads less 200 over 1,000, three runs each, all six within 174
instructions of each other over the 1,000 reads); 2026-11-15, rustc's E0391 for rows that reach
their own type through another type and through `Rule<u8>`, the `compile_fail,E0391` doctests at
`1e0bcd58`; 2026-11-16, rustc's E0391 naming `SHAPE` for a row written as `self::Step`, after
preserving path punctuation, the `compile_fail,E0391` doctest at `4f83d633` (focused form
doctests with `--show-output`, 61 passed, one ignored); 2026-11-17, serde_derive 1.0.229's
`check_transparent` and `check_from_and_try_from` against the `FromJson` compile errors in
`crates/corten/src/json.rs`; 2026-11-18, serde_derive 1.0.229's conversion argument diagnostics
against the compile errors in `crates/corten/tests/handler_message.rs`; 2026-12-12, serde_derive
1.0.230 (1.0.229 was yanked), the twin tests in `crates/corten/tests/derived_deserialize.rs` and
the compile errors in `crates/corten/tests/handler_message.rs`, at `9de3c70c`; 2026-12-28, what
the bounds of [Limit 35](../design.md#limit-form-nesting) cost a read, before, on `5ea50a34`, and after, on
`edb7faf0` (callgrind, 1,200 reads less 200 over 1,000, one run each, in a release program that
calls the public readers on the values of the `what_reading_*_costs` tests, so its figures are
not comparable with those above): the seven-field form 8,637 and 8,713 instructions, an order
with a group and three rows 25,319 and 25,486, a route's own parameters 4,187 and 4,229, a JSON
listing 3,903 and 3,902 through Corten's reader and 5,434 and 5,509 through serde_json alone,
and a search filter that holds itself (143 bytes, five conditions) 20,529 and 20,573, and 31,692
and 34,404. The same day, whole `POST`s in copies of `bench/request-cost` whose `json-write`
reads the value, on `5ea50a34` and `74767a7b`, three runs each: that filter through serde_json
alone 52,763 and 52,029 (1.4% less, where the read alone costs more in the other program), and
37 bodies from 1 to 126 levels deep. One level deep costs at most 0.3% more, and the
instructions added grow with the depth: a comment of six fields 20 deep costs 1.0% more through
Corten's reader and 1.1% through serde_json alone, rows in rows 32 deep 2.3%, and the most, a
type of one field 60 deep, 5.9% (28,421 and 30,105) through Corten's reader.
