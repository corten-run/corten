# <a id="choice-ref-values"></a>**A value an element gives its script is its ref's, `ref={row.with(cents)}`, written as JSON in `data-ref-value` and read as a `Map` from each element to its value.**

[Back to the design index](../design.md#choices)

A script that reorders or filters rows the server drew compares
something each row carries (a price in cents, a count in stock). A `data-` attribute read
through `dataset` named it as text twice, in the markup and in the script, so a misspelled or
renamed name compiled, passed `tsc` and read `undefined`, and the value reached the script as a
string to convert. A ref already ties a handler's parameter to the elements it names, checked
when the crate compiles ([Choice 5](005-handlers-checked-where-called.md)), so the value goes
on the ref: `row.with(x)` fixes the ref's third type parameter from `x`'s Rust type (a number,
text or a `bool`: `ts::Number`, `ts::String`, `ts::Boolean`), every element given the ref gives
a value of that one type, and a parameter typed `Map<El, number>` (or `string`, `boolean`) takes
only such a ref, as `El` takes only a ref on that tag. A ref given a value on some elements and
none on others, or text where the handler takes `number`, does not compile (`compile_fail`
doctests on `Ref::with`). The call names it `=row`, and the runtime gives the handler every
element with the ref, in the page's order, with `JSON.parse` of its `data-ref-value`. The server
writes the value with the writers a handler's arguments use, single-quoted
([Choice 45](045-data-on-single-quoted.md)), so a number is a number in the script, and an
integer past 2^53 stops debug builds as an argument's does. The one name the markup and the
script share is the ref's, which the compiler already holds them to; `data-ref-value` is the
runtime's own, written only by `ref=`.

A key is carried the same way: the ref's fourth type parameter says whether its elements have
one (`Keyed` when the markup puts `key={..}` beside it, `NoKey` when not), fixed by each
element it is on, so a parameter typed `Map<string, El>` takes only a ref whose every element
has a key, and the error says to add `key={..}`. Without it a forgotten key compiled and the
handler got a one-entry `Map`, every element filed under the absent key
([#1329 A `Map<string, ..>` handler parameter accepts a ref whose elements have no `key=`, so a forgotten key compiles and the handler gets a one-entry `Map`](https://github.com/corten-run/corten/issues/1329)).
Equal keys cannot be seen when the
crate compiles, so debug builds stop a render in which two elements of a ref in one render of
its component have keys the browser reads as equal (as `getAttribute` returns them, so
`key={true}` and `key=""` are one, and so are a carriage return and a line feed), or a
`key={..}` writes none (`None`), as they stop on an integer past 2^53; release builds keep no
record. It never stops a correct render: where it cannot know what a browser makes of the
markup, it lets a duplicate pass. The check counts the elements the runtime's query finds, so
one in a `<template>`'s or a `<noscript>`'s content is not counted, nor one an expression or a
component writes into an element whose content a browser reads as text (`<textarea>`, an HTML
`<title>`, `<iframe>`, `<xmp>`, `<noembed>`, `<noframes>`); one written in those in the markup
itself does not compile where `html!` can see it is parsed as HTML
([Choice 54](054-html-parse-refusals.md)). In an `<svg>` they are elements like any other, and
what they hold is counted, except in its `<foreignObject>`, `<desc>` and `<title>`, the HTML
standard's integration points, whose children are HTML's. It counts an
element against its component's render only when the element is written into the string that
render writes, so a view written into a string of its own (`html! { .. }.to_html()` or a
component's `children.to_html()` as an attribute's value, which the browser reads as text) is
not counted there, though a component rendered so has a record of its own; and an element's
ref and key are noted on it until its tag is written, so a view an attribute's expression
renders meanwhile notes its own. Markup a view writes into its own string and an app then
places in the page (`raw`) is not checked against the page's, and Corten does the same with a
document's head tags: it renders each expression or component in its `<head>` into scratch
storage and copies it into the page (`head_slot` in `crates/corten/src/view.rs`), so equal keys
in two of them, or in one and the body, are not checked. Its limit is at a component's edge
([Limit 30](../design.md#limit-markup-context)), where the markup on either side cannot know the other's
context: a component's markup does not see an `<svg>` its
parent writes it into, so it takes a `<template>`, `<noscript>`, `<textarea>`, `<title>`,
`<iframe>`, `<xmp>`, `<noembed>` or `<noframes>` at its top there for HTML's, and the keys in
it, which the runtime finds, are not checked; and a component's children do not see where the
component writes them (in an `<svg>`'s `<desc>`, say, where a `<template>` is HTML's), so the
content of one of those among them is not checked either, unless it is in an `<svg>` the
children write themselves, which is SVG's wherever it lands. Following the namespace across
components would have every element's markup report it to the check, for a duplicate few apps
can write. Nor does it follow MathML: one of those in a `<math>`, outside its text integration
points (`<mi>`, `<mo>`, `<mn>`, `<ms>`, `<mtext>`, where a `<mglyph>` or a `<malignmark>`
stays MathML's) and an `<annotation-xml>` whose first `encoding` is `text/html` or
`application/xhtml+xml` (with another or none, an `<annotation-xml>`'s content is MathML's),
is MathML's and the runtime finds what it holds, which the check does not
count. An element a browser moves out of an `<svg>` (`<div>`, `<p>`) does not compile written
straight into one ([Choice 54](054-html-parse-refusals.md)), so the check
follows the markup there as the browser does, except where `html!` cannot see it: a component
that writes such an element at the top of its markup into a parent's `<svg>`, or an expression
that writes one there, closes the drawing, and the parent's check still takes what follows for
SVG's. Nor does it follow an element a browser moves out of a table (a
`<span>` written straight into a `<tr>`, put before the `<table>`): when the table is a
component's root, the moved element falls outside it, so the runtime does not find it there
while the check counts it, and may stop on a duplicate the runtime does not see. Both are
markup a browser does not keep as written, not a correct render. Literal HTML nesting whose
start tags close or discard an open element is now refused where the markup between the two
shows it ([Choice 54](054-html-parse-refusals.md)); nesting across a component or an
expression is not, and has the same edge.
A `data-key` written by hand is refused like `data-ref` and `data-ref-value`: `key={..}`
is the one way to key an element. The check decodes the five references
Corten's escapers write and no others, and leaves
out a key written with any other `&` (only an app's own `AttrValue` writes one), since guessing
at what a browser reads there would repeat HTML's character reference rules or stop correct
markup. Whether it runs is `corten-run`'s own debug-assertions setting: the code `html!` writes
calls it in every build, and a release build of Corten makes those calls empty, so a
per-package setting cannot leave half of it on. The runtime is unchanged:
a check of the live page's keys there would cost every user bytes to report a mistake the debug check finds
in the render that makes it, and rows a patch or a script adds later carry the keys the server
or the script gives them.

Not chosen: the row's key (`ref={rows} key={..}` and a `Map<string, El>`). A key is a row's
identity, which two rows with the same price cannot share, and it is text, so taking it for the
value would change what a keyed ref means and still convert in the script. A typed `dataset`
(a declaration generated from the component): the attribute's name stays text in the markup,
and it is a second way to hand a script data beside its arguments and refs (Value 5). A
`#[component(view)]`'s holes: they type rows a script makes, and would bring the views module
to a page that only reorders. A handler argument with the values in the rows' order: the list
and the rows are tied only by position, which a reorder or a patch to one row breaks. A value is
one number, text or `bool` an element gives, not a record: a script that needs more about a row
reads the row it has, or takes the records as a `ToJson` argument. `data-` is HTML's place
for a page's private data and `data-ref-value` is read only by Corten's runtime, so it needs no
standard ([Rule 10](../design.md#rule-standard-formats)); a `data-` attribute written for CSS or for the
runtime (`data-selected`, `data-reload`) is unchanged.

Reopened for [#1387 corten-ui's sort and combo box read data-* attributes by name instead of ref values](https://github.com/corten-run/corten/issues/1387):
a sort header appeared to need a record of two addresses and its first direction. It already
has one address in the native `href` and its active direction in `aria-sort`. One text ref
gives the other address; the ref it belongs to gives the first direction. The head's typed
event reads the current values only when a sort or ordered control asks, and takes `aria-sort`
from the live header even if both URLs stayed the same. The alternate route writes directly to
its ref value's output unless the URL needs JSON or HTML escaping. A draft that split
the record over the anchor, cell and arrow repeated the native route and resolved the table's
maps once per header on connect. The single value needs neither a record type nor any runtime
reader change, and still leaves the link useful without JavaScript.

What it costs every user is the runtime's reader, the `=` kind in `on.js` and its case in
`resolve`: 107 bytes raw (42,427 to 42,534), 21 with gzip (14,995 to 15,016) and 24 with brotli
(13,528 to 13,552), downloaded once a release, since the runtime's URL is versioned and
`immutable`. There is no up-front scan for values: the runtime reads them only when a handler
takes them, including a connect handler on page load.
What it costs a page that uses it is the value written on each element: card-market's item page,
whose listings each give their ref their cents (22 rows a page on average), is 418 bytes larger
(8,818 to 9,236), since each row now carries its ref's name beside its value (`data-ref="row"
data-ref-value='1250'` where it had `data-cents="1250"`), and 21 bytes larger with zstd (2,181
to 2,202), 11 with brotli (2,364 to 2,375) and 1 smaller with gzip (2,512 to 2,511), the bytes a
user receives. Rendering its main part costs about 930 instructions more a page, about 42 a row,
2.4% (callgrind: `ItemDetail`'s render took 2,363.8 and 2,368.9 million instructions over the
test's 60,000 renders before, 2,424.5 and 2,419.7 million after); the whole test, compression of
the larger pages included, is 0.8% more (28,332.8 and 28,354.7 million to 28,576.2 and 28,575.3
million). An integer value is written as markup writes a number (`Render`), not through
`Display`'s formatter, which had made the same render 13.5% more. A page whose elements give no
value costs nothing: seller-desk's desk took 2,080,520,197 instructions to render in every run
of both builds.

Value 1 comes first. It says no to features that cost every user to help a few, and on it
[Choice 45](045-data-on-single-quoted.md) refused a 41-byte reader whose help went only to the
few pages that hand a script tens of kilobytes. This reader's help does not go to a few: under
the bet in Stands on, it goes to every app whose script reads back a value its markup wrote,
which a script that reorders, filters or follows rows the server drew does. Its cost, in
[Choice 45](045-data-on-single-quoted.md)'s terms, is 21 bytes with gzip, 168 bits, about 0.1
ms at 1.6 Mbit/s, downloaded once a release and cached after, since the runtime's URL is
versioned and `immutable`; the render cost falls only on a page whose elements give values, and
a page that gives none is unchanged to the instruction. So Value 1 does not refuse it, and Value
4, mistakes failing at compile time, decides: a value a script reads back is checked when the
crate compiles, where with a `data-` attribute a misspelled or renamed name compiled, passed
`tsc` and gave the script `undefined` with no error anywhere (a sort that subtracts gets NaN,
which `sort` takes as equal, and leaves the rows as they were), and a number came as text the
script had to convert (one compared with `<` orders `"999"` after `"1250"`). No change without a
reader in the runtime does that: a value read through `dataset` is text the compiler cannot see,
and the ways not chosen above each give up a row's identity or its order. One way for a script
to get what an element carries, its ref, is Value 5's. If the bet fails, the help goes to a few
after all, and the Revisit-when reopens the 21 bytes on Value 1.

Stands on: measured (the runtime's size by Node's `zlib`, raw, gzip at its default level and
brotli at quality 11, once each build; the item page's bytes from `render_cost` in
`examples/card-market`; instructions by callgrind on the release `render_cost` tests of
card-market and seller-desk, two runs of each build alternated, the base first, and, for the
key check and what it adds to the code `html!` and `#[component]` write, on watchlist's
`key_check_cost`, three runs of each build alternated); platform (a
`data-` attribute is HTML's place for data private to the page, and `getAttribute` gives a
script its decoded value, so `key={true}` and `key=""` are one key of the handler's `Map`, and
so are a carriage return and a line feed; the query that finds a ref's elements does not reach a
`<template>`'s content or, with scripting on, a `<noscript>`'s; the HTML standard's tree
construction, which the key check follows for what that query finds: the elements whose content
a browser reads as text and the integration points in SVG and MathML, as
[Choice 54](054-html-parse-refusals.md) records); reasoned (the runtime already finds a ref's
elements in the page's order for `*` and `#`, so a value is one attribute read per element
when the handler runs, not a separate scan on load; the ref's third type parameter is one type wherever
the component uses the ref, so a ref given text on one element and a number on another, or a
value on one and none on another, is a type error, and its fourth, whether its elements have
keys, is fixed the same way by each element, so a ref with a key on one element and none on
another does not compile whatever its handlers take, and a `Map<string, El>` parameter's bound
takes only a ref whose every element has one; a debug
build's record of keys is per render of a component and the string it writes, as the runtime
finds a ref's elements under the component's root nearest them, and leaves out a `<template>`'s or a `<noscript>`'s content,
which its query does not reach, but not an `<svg>`'s outside its `<foreignObject>`, `<desc>` and
`<title>`, which it does); bet (values are given today in five places: card-market's listing
sort, `listing_sort.rs`, read by `listing_sort.js`; corten-site's wall, `surface.rs`, read by
`wall.js`; its seam's marked names, `apart.rs`, read by `apart.js`; its header table,
`steel.rs`, read by `answer.js`; and the watchlist's smoke page, `smoke.rs`, read by
`quoted.js`. The corten-ui table's explicit cell values, its kit's alternate sort link and
ComboBox search terms are additional uses. Apps that hand their scripts values on elements
the scripts reorder, filter or follow get the same check without another reader); value (that help, at
a cost every user pays of 21 bytes with gzip once a release, which Value 1 does not refuse; a
mistake in a value a script reads fails when the crate compiles, and no name is text at a seam,
Values 4; one way for a script to get what an element carries, its ref, Values 5; a value on a
ref, not a new concept, Values 6).

Revisit when: an app's script needs a record per element rather than one number, text or `bool`
(then the value might be any `ToJson` with its generated declaration), or the platform gives
elements typed custom data a script can read without a name as text, or something outside Corten
has to read `data-ref-value`, which [Rule 10](../design.md#rule-standard-formats) keeps internal, or an app
is found to give equal keys where the debug check cannot see them across a component's edge (in
a `<template>` a component writes into a parent's `<svg>`, or among children it writes into an
`<svg>`'s `<desc>`, [Limit 30](../design.md#limit-markup-context)), when following the context across
components would be weighed against its cost to every render, or a browser reads a key other
than `getAttribute` gives it, when the check would compare what the runtime reads. The bet
fails, and the 21 bytes reopen against checking `dataset` names some other way (a declaration of
each component's `data-` names generated as `corten::types` is), when on 2027-05-13 or later
a read in `crates/`, `examples/` and `skills/` finds no markup giving a ref a value
(`ref={name.with(..)}`, on one line or split over several) beyond the original five places
named in Stands on and their tests and docs. A search for `.with(` lists the candidates, and
each is read, since a search alone misses markup split over lines. The earlier check for the
sort and ComboBox migration is satisfied: they are now uses beyond those five.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), `getAttribute` decoded `&amp;` and normalized CRLF to LF. A document query missed refs
inside a template and a scripted page's `noscript`;
2026-11-18 for the sort-header encoding (one URL per anchor suffices, with no
value reader change; [#1665 Use typed refs for sort header routes](https://github.com/corten-run/corten/pull/1665)
gives the gallery measurements). On 2026-11-15, the release cost of the key check and of all it adds to the code
`html!` and `#[component]` write (`scoped_into` around a scoped component's and a scoped
document's render, the locals `html!` opens around a `<template>`'s, a `<noscript>`'s and a
text holder's content, a document head's `<title>` among them, the key's calls beside a keyed
ref's element, and the blocks a document's parts are gated by), on `c84e5fb5a` with the
harness of the commit after it against `731a4bbff`, the `main` it merged then, by callgrind
(valgrind 3.19.0), three alternated runs of each build, the base first: watchlist's
`key_check_cost` (`LivePrices`, a scoped component with 50 rows and two keyed cells each;
`KeyedMarkup`, with cells keyed by `key={..}` and by a static `key=".."`, a `<template>`, a
`<noscript>`, a `<textarea>` and a `<template>` among a component's children in an `<svg>`'s
`<desc>`; and `KeyedDocument` around it, a scoped document whose head has a `<title>` and
whose `<main>` holds a keyed ref's element and a `<template>` of its own, rendered whole and as
the `Swap` and `Title` parts; 1,000 renders each), with the test copied into the base,
counted 131,623,718, 13,703,103 and 27,893,110 instructions for the three in every run of both
builds, wrote the same bytes (23,408, 2,976 and 6,370 a render) and compiled to the same
instructions to the line (2,416 lines each, addresses aside). That harness omitted the
doctype because the macro then counted it as a second root. A scoped document now accepts
one leading `<!DOCTYPE html>` before its `<html>` root. The declaration is not an element,
and without it the browser uses quirks mode. The historical counts above predate that fix.
Card-market's `render_cost`,
on `6575d4d8c` against `72a37a87e` (no generated code has changed since), counted
`ItemDetail`'s render at 2,372,754,748 instructions (median; 2,372,507,167 to 2,372,779,152)
on the base and 2,372,745,747 (2,369,854,428 to 2,372,790,283) on the branch, each difference
inside one build's own range, and its `Layout`, `SiteHeader` and `ItemDetail` compile to the
same instructions (12,414 lines each) but for one constant's generated name;
2026-11-14, one-off probes, not checks the repository repeats: pages written by hand (not by
`html!`) loaded in Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1),
counting what `querySelectorAll` finds and the keys of the handler's `Map`. An element in a
`<template>`'s or a `<noscript>`'s content, or written in a `<textarea>`, an HTML `<title>` (in
`<head>`, in the body, in an `<svg>`'s `<desc>`), an `<iframe>`, an `<xmp>`, a `<noembed>` or
a `<noframes>`, is not found, nor what a `<template>` in an `<svg>`'s `<desc>` or `<title>`
holds, and one in an `<svg>`'s own `<title>` or in an `<svg>`'s `<template>` is. `key={true}`
and `key=""`, and a carriage return and a line feed, are one key. `&#128;`, `&#+97;`, `&#97`,
`&nbsp;`, `&#0;`, `&#xD800;` and `&#x110000;` read as U+20AC, the text itself, `a`, U+00A0 and
U+FFFD, which the check leaves out rather than decode. To repeat them, load such pages in the
three engines and count. The tests beside `TemplateKeys`, `NoscriptKeys`, `SvgTemplateKeys`,
`TextOnlyKeys`, `NoteKeys`, `SvgTitleKeys`, `DescTemplateKeys`, `OuterSvgKeys`, `RawKeys`,
`NestedKeys`, `BlankKeys` and `NewlineKeys` hold the check to what they found;
2026-11-15, a ref with a key on some elements and none on another refused beside a handler
that takes one element and with no handler, by the ref attribute's bound, not the `Map`'s, on
`6575d4d8c` (`compile_fail` doctests on `ts::Map`);
2026-11-14, a key a view writes into a string of its own (`html! { .. }.to_html()` and a
`render` into a string of the app's as an attribute's value, and a component's
`children.to_html()`) not counted against its component's render, and two equal keys in that
render beside one still counted, on `1960d19f3`, as the tests beside `TitledKeys`,
`ChildTitledKeys` and `TitledTwiceKeys` hold the check to;
2026-11-14, a `<template>` among a component's children, which the component writes into an
`<svg>`'s `<desc>`, not counted, and one in an `<svg>` the children write themselves counted,
on `7c2fba42a`, as the tests beside `DescribedKeys` and `BoxedSvgKeys` hold the check to;
2026-11-13, a ref without keys refused by a `Map<string, El>` parameter and a
render with two equal keys stopped in a debug build, on the change for
[#1329 A `Map<string, ..>` handler parameter accepts a ref whose elements have no `key=`, so a forgotten key compiles and the handler gets a one-entry `Map`](https://github.com/corten-run/corten/issues/1329)
against `0ff569c69`, where the first compiled (`compile_fail` doctests on `ts::Map` and
`Keyed`, and the tests beside `KeyedCells`); 2026-11-13, the runtime's size on `f12d3daa3`
against the change, `09a61616c`;
2026-11-13, callgrind (valgrind 3.19.0) on card-market's and seller-desk's `render_cost` on
`f12d3daa3` against `09a61616c` and against `bf3ce25bb`, which writes an integer as markup does,
and the item page's bytes on `c3d455a1` against `3ae633f34`; 2026-11-13, the value read back by
card-market's smoke on `bf3ce25bb`, sorted by the script in Chromium and read with
`getAttribute` without scripts in Chromium, Firefox and WebKit (Playwright 1.64.1).
