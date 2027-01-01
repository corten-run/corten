# <a id="choice-json-derives"></a>**A type's JSON role is the derive that names its direction, `ToJson` to write and `FromJson` to read, not a data-role attribute.**

[Back to the design index](../design.md#choices)

Each derive is already
the one thing a type declares for its direction: `ToJson` lays out the JSON a response, a
screen's data, a typed script argument or an agent tool's output writes, and its schema (feature
`types`); `FromJson` reads it, with its `Deserialize`
([Choice 26](026-derived-deserialize.md)). An attribute such as `#[corten::data(write)]` would
spell the same derive another way: it takes no line off a type and adds no check the derive does
not already make, and two spellings of one thing is what Values 5 and 6 rule out. The direction
stays in the type's own declaration, so nothing is written because it appears in a handler's
signature, and no type of another module or crate is exposed by it. An agent tool's output was
the one place a response type still needed serde's `Serialize` beside `ToJson`: its
`outputSchema` came from `ToJson`'s schema while its bytes came from `Serialize`, so a
hand-written `Serialize` could drift from the schema with nothing failing to compile (Value 4).
Tool outputs are now bounded on `ToJson`, so a derived `ToJson` writes both the schema and the
bytes (a field of another crate's type inside it is still written by serde under a schema
written for it, as in any `ToJson` answer), and a tool's output is written by the code every
other response is. The std types Corten gives a schema for are `ToJson` too, and `FromJson` in
their owned forms (`str`, `[T]`, `Path` and `RawValue` boxed or shared), written and read as
serde does (but for a map whose key is not a `JsonKey`, which is not written, or not `String`,
which is not read, an array of more than 32 items, which is not read, and an `Arc` or `Rc` read
without serde's `rc`), and another crate's type that has a schema goes in a
`#[serde(transparent)]` newtype that derives `ToJson`, one impl. A `ToJson` written by hand, for
a type whose schema is written by hand (one the derive refuses, or another crate's type with
none, in a newtype of the app's), comes with that `ToJsonSchema` beside it, two impls its author
keeps in step, as before. Tool inputs are bounded on `FromJson` the same way, so an input that
derives serde's `Deserialize` beside a schema written by hand does not compile, short of the
deliberate `impl FromJson for T {}` a type whose `Deserialize` `FromJson` cannot write takes
(written by hand, or serde's for an attribute it refuses), which again leaves two impls in its
author's hands. A hand-written `ToJson` can write what serde could not, broken JSON, which would
break the JSON-RPC answer around a tool's output, so whether an output is parsed before it is
sent follows from its type: `ToJson::__well_formed` (hidden) is true for Corten's own impls, for
`Raw` (parsed when it is made) and for what serde writes, the AND of its fields' for the derive
(each type expanded once in a question, so a tree, a cycle or a type many others hold answers at
once), and false for an impl written by hand (`JsonKey` likewise, for a map's keys, and
for a `#[serde(flatten)]` field whose `ToJsonMembers` the derive did not write, of which its
type's own `ToJson` or `Serialize` says nothing). serde_json writes well-formed JSON for a `Serialize` that follows serde's
protocol, as every derived one does; it does not check a hand-written one that calls a map's `serialize_key` twice, which a
debug build's parse catches and a release build sends as written, as before this Choice. An
output derived over well-formed types, the common case, goes out unparsed; one that is or holds
a hand-written `ToJson`, `ToJsonMembers` or `JsonKey`, or a flattened field whose type is a type
parameter or a `dyn ToJsonMembers` (neither says who wrote its members), is parsed in every
build, and one that is not one JSON object is the tool's internal error, logged with the tool's
name, the output's size and the fault, not its data. A debug build parses every output and answers a bad one with a 500, so a test stops at it.
Not chosen: parsing every output in a release build, about 92,700 more instructions a call
(303,500 against 210,762, 44% of `tool_cost`, and 14% over the serde path this replaced) for
outputs Corten's and the derives' impls cannot break; and checking only an output's ends, which
sent a broken object as written. `Json` answers are unchanged: they send a hand-written `ToJson`
as written. A tool output whose `ToJson` falls back to a field's own `Serialize` and fails
(another crate's map with a key JSON cannot hold, or a std type serde refuses: a path that is
not UTF-8, a `SystemTime` before the epoch) panics where it is written, as in every other
`ToJson` answer; the call catches that panic and answers the tool's internal error (`isError`,
"internal error"), as it did when serde wrote outputs, so `ToJson` stays the one writer (an app
built with `panic = "abort"` ends instead):

```rust,ignore
// Before: the tool's output derived serde's Serialize as well, for the agent endpoint.
#[derive(serde::Serialize, corten::ToJson)]
struct Adjusted { id: String, quantity: i64 }

// After: ToJson alone.
#[derive(corten::ToJson)]
struct Adjusted { id: String, quantity: i64 }

// Not chosen: a data-role attribute spelling the same derive.
#[corten::data(write)]
struct Adjusted { id: String, quantity: i64 }
```

Feed rows are the known exception: the feed sends a row with serde (`Row: Serialize`) and its
script type comes from `ToJson`, so a row still derives both; their declaration is
[#1044 Generate feed-row requirements and the Row implementation from one declaration](https://github.com/corten-run/corten/issues/1044).

Schema definitions are cached by Rust type identity and direction, not by the printed path.
A [static in a generic impl](https://doc.rust-lang.org/reference/items/static-items.html#statics--generics)
belongs to the declaration, not the instance: `Wrapper` over two versions of a dependency's
type would share both the static and the printed name. A [function address](https://doc.rust-lang.org/std/ptr/fn.fn_addr_eq.html)
can be shared by distinct functions or differ for the same function across codegen units.
Only `types` enables [`typeid`](https://github.com/dtolnay/typeid/tree/1.0.3), a dependency-free
crate maintained by David Tolnay, with about 220 lines in its library source. Its `of` obtains
the compiler's `TypeId` with free lifetimes erased via an unsafe trait-object lifetime cast
on zero-sized `PhantomData`, without touching borrowed data. Corten uses the result only as a
schema cache key, never for downcasting or as proof of type equality. Owning the same unsafe
implementation here would leave Corten maintaining its compiler assumptions and compatibility
without a stronger guarantee. Definition names still come from the Rust name and the existing
numeric suffix rule. A handler importing the wrong declaration fails when declarations are
generated, not on a request.

**What a field costs to write.** For an integer through 64 bits, after any minus sign,
one digit costs a comparison and a push at the field. Longer numbers take one call:
two digits come from a table of pairs, more from `ascii::digits`, two per division
([#1976 Push a JSON number's one digit where its field is written](https://github.com/corten-run/corten/pull/1976)).
For a string the derive inlines `str_body` through its wrapper: test up to eight bytes at
a time and append the bytes unchanged if none needs escaping. From 128 bytes the test
calls the shared sixteen-byte loop
([#3380 Test long text for a byte to escape sixteen bytes at a time](https://github.com/corten-run/corten/pull/3380)).
Only a quote, backslash or control byte takes the cold `escaped` path.

With `#[inline]` alone the compiler still made 164.5 calls to `str_body` per Marketplace
JSON request, about 67.8 instructions in the function itself per call. We trade code
size for fewer instructions here, not a measured saving in cycles. Inlining only the
append saved 97 instructions for 2,672 more bytes of `.text`; inlining the test up to
sixteen bytes saved 1,939 for 10,800 bytes, less saving and more code than inlining
the whole short-string path.

Not chosen: the attribute, a synonym; an attribute that derives both directions, which would
save a type that is read and written one name in its `#[derive(..)]` list
([#1043 Evaluate whether a data-role attribute improves on the existing ToJson derive](https://github.com/corten-run/corten/issues/1043)).

Stands on: measured (Marketplace fixture JSON, release, callgrind, separate baselines:
the integer change took 54,378 instructions a request to 53,244 for 118 integers, 48 of
one digit, one count of 1,000 after 300; the string change took 45,602 to 43,501
(-4.61%), median of three 1,000-request windows after 300, same bytes and 9.008
allocations a request. Release `.text` grew by 10,144 bytes in Marketplace (0.25%),
14,480 in card-market (0.30%) and 464 in the Request Cost probe; the effect on
instruction-cache misses was not measured);
platform (the std types' `ToJson` and `FromJson` write and read what serde and
serde_json do for them, some by Corten's own code: serde 1.0.230 and serde_json 1.0.157);
measured (an agent's `items.get` call in card-market's `tool_cost`, a closure tool then, runs about 21% fewer
instructions, a median of 266,844 before (265,376 to 267,830) and 211,152 after (211,123 to
211,865): callgrind, release, 1,200 calls less 200 over 1,000, three alternating runs each,
14,464 bytes an answer on average over the calls counted; parsing each output in a release build
would add about 92,700 a call, a median of 303,500 (302,705 to 303,650) against 210,762 (210,433
to 211,420), three runs each, on `19fd761c` with its debug parse made unconditional
(`debug_assert!` to `assert!`); after card-market's `items.get` became a route tool at
`a2898ad280`, its three alternating callgrind pairs on `smoke.json` measured 405,875
instructions and 108 allocations per call, against 271,694 and 90 before, an increase of
134,180 instructions (49.39%) and 18 allocations (20.00%), with jemalloc preloaded; the
route tool then parsed the JSON answer before writing it again, while the closure wrote the
cached item directly ([Choice 95](095-route-tools.md) has what it costs since); tests compare a
tool answer's bytes with serde's for the item, and each std type's with serde's, and check
which outputs are parsed); reasoned (serde_json writes well-formed JSON for a `Serialize`
that follows serde's protocol, not checked for one that does not, where a debug build's parse is
the net; the separate `ToJson::__well_formed` check recognizes a type asked again in one
question by its derive's static and its `type_name`, which can coincide for one generic type
over two arguments of the same printed name, with the same net; a derived `ToJson` writes a
tool output's schema and its bytes, and a derived `FromJson` a tool input's schema and what it
reads); platform (Rust 1.89's `TypeId::of` requires `'static`; `typeid` 1.0.3 returns the
compiler identity without that bound); value (fewer instructions and one declaration per
direction, Values 1, 4, 5 and 6).

Revisit when: an example app needs, because the derives refuse its type, a hand-written `ToJson`
with a `ToJsonSchema` beside it or a `Deserialize` with the opt-in `impl FromJson for T {}`
(none in `examples/` at the last check), or a JSON seam other than the feed is bounded on
serde's `Serialize` or `Deserialize` again, or serde or serde_json changes how it writes or
reads one of the std types Corten writes or reads itself (the `json` tests that compare them
fail). Drop `typeid` when the standard library can identify types with non-static lifetimes at
the supported Rust floor. Recheck the string trade when a compiler inlines the same path
without `always`, or a measured workload shows more instruction-cache misses or a larger
share of `.text` growth from inlining it.

Last checked: 2026-11-09, the derives and the agent endpoint's bounds, inputs and outputs, at
`7965aeab`, the bounds' last change; 2026-11-10, no such impl in `examples/`, at `7197604f`;
2026-11-10, the std types' and pointers' `ToJson` and `FromJson` against serde's bytes and
values (`json` tests, and `corten-run` built with `json` alone and with `agent,feed`, serde
1.0.229 and serde_json 1.0.154), at `479f3f0e`; 2026-11-10, the `tool_cost` count, on `217bce2c`
with `tool_cost` added and on `6d04bbe6`, which parses only an output that is or holds a
hand-written `ToJson`, and the release parse's cost on `19fd761c`; 2026-11-10, which outputs are
parsed, trees, cycles and twelve types that all hold each other included (the agent test of that
name), at `d4aca597`; 2026-11-18, Rust's static and function address rules, Rust 1.89's
[`TypeId::of`](https://doc.rust-lang.org/1.89.0/std/any/struct.TypeId.html#method.of), and the
[`typeid` 1.0.3 source](https://github.com/dtolnay/typeid/blob/1.0.3/src/lib.rs), with the
`same_printed_types_and_generic_instances_get_separate_definitions` regression at `6d7d2cd92`;
2026-12-12, the std types' `ToJson` and `FromJson` against serde 1.0.230's and serde_json
1.0.157's bytes and values (the `json` tests), at `9de3c70c`, and again on 2026-12-16 at
`6d8947857a`; 2026-11-22, integer counts on `52b25c556` and `6b1442504`; 2026-12-16, string
counts and code sizes, three 1,000-request windows after 300 for each build, on `6dc87822cd`
(base), `8ce345c3d0` (the whole short-string path inline, as chosen), `40b7d39607` (the
append alone) and `34c2e5aab7` (the test up to sixteen bytes) (Rust 1.100.1, Valgrind 3.26.0);
2026-12-21, the `tool_cost` count of `items.get` as a route tool, at `a2898ad280`; 2026-12-22,
which outputs are parsed, with the flattened fields that are (written by hand, a type parameter,
a `dyn ToJsonMembers`) and are not, at `446be34a89`.
