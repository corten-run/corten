# <a id="choice-html-parse-refusals"></a>**`html!` refuses markup a browser parses differently from how it is written (an element in an element whose content is text, a `<plaintext>`, and an element taken out of foreign content, and literal HTML nesting that closes or discards an open element), and the shapes of a patch's top level the runtime's parse of it loses wherever they are written, where the markup shows how a browser parses it. A code-generating build also refuses known top-level losses when it sees the view sent as the entire patch. Script and style literals that need a known context are refused when the markup cannot prove one.**

[Back to the design index](../design.md#choices)

An element written in a
`<textarea>`, an HTML `<title>`, a `<script>`, a `<style>`, an `<iframe>`, an `<xmp>`, a
`<noembed>` or a `<noframes>` was written by `html!` as markup and read by the browser as
text, a `<plaintext>` made the rest of the page text, its end tag included, and an element the
HTML standard's rules for foreign content take out of an `<svg>` or a `<math>` (`<b>`, `<div>`,
`<p>`, `<span>`, `<table>` and the others it lists, and a `<font>` with `color`, `face` or
`size`), written straight into one, closed the drawing or the formula before it. Each compiled, and the view's author
found the text or the moved content only on the page. Now each is a compile error that says
what to write instead: the element beside the holder, or text meant to show tags as a string;
behavior in a `#[component(js)]`, styles in the component's CSS, or a data block's content as
a string literal, which an HTML `<script>` or `<style>` writes as is; `<pre>` for preformatted
text; HTML in a drawing inside a `<foreignObject>`, and in a formula inside an `<mtext>`
(`compile_fail` examples of `html!`). Text
and expressions in the elements read as text compile as before, written escaped; an expression
in a `<script>` or a `<style>` was refused already.

A foreign `<script>` or `<style>` stays in the HTML tokenizer's data state. Where the markup
shows foreign content, `html!` escapes a literal's `<` and `&` at compile time so a browser
keeps the text instead of opening a tag or decoding a character reference. This uses the
standard's text encoding rather than rejecting valid source such as a spaced comparison or
`&&`. HTML (including HTML integration points) keeps the raw write. In an unknown context
a literal with either character is refused: encoding changes HTML raw text, while writing
raw text can change foreign content. An optional breakout attribute on a `<font>` can pop
the surrounding foreign elements, so its children and the markup after it are not known.
Each conditional arm starts in the same context; if an arm can change it, the markup after
the conditional is not known. A loop that may change context is checked for such literals
anywhere in its body, even before the change, since the next iteration starts where the
previous one left off. Ordinary comparisons and other harmless `<` in known HTML raw text
do not change that context. None of these checks add a render-time decision.

The runtime parses a patch as a `<template>`'s content, where the first top-level element
other than a head's (`<script>`, `<style>`, `<link>`, `<template>` ..) decides how the
rest is read, so a table row beside a status line was dropped with only a console error
([#1409 A patch that puts a table row beside other top-level elements loses the row: the runtime's template parse drops it, and only a console error says so](https://github.com/corten-run/corten/issues/1409)).
In a view that could be a patch (every top-level element has an `id={..}`), `html!` refuses
three shapes: a table part (`<tr>`, `<td>`, `<th>`, `<tbody>`, `<thead>`, `<tfoot>`,
`<caption>`, `<col>`, `<colgroup>`) after a first `<table>`; an element HTML's wherever it
lands (one the rules for foreign content take out of an `<svg>`: a `<p>`, a `<div>`, a
`<table>` ..) after a first `<col>`; and after a first other table part, a `<table>` at the
top level or in a later top-level element that is not a table part, and a `<form>` there that
holds an element, where an element HTML's wherever it lands is the form's, around it or in it (a
`<form>` holding a `<div>` or a `<p>`, or one in a `<div>`), neither read into a
`<template>`, an `<svg>` or a `<math>` (whose `<form>` is SVG's or MathML's, kept as written
even in a `<div>`), or an SVG or MathML integration point. Each is lost wherever the view is written,
under the rule below: in a patch the view begins, the parse drops the table part, or every
element after the `<col>` but a `<col>` or a `<template>`, or drops the `<table>` tag and
moves its parts out, or puts the `<form>` in empty and moves what it holds out of it; in a
patch that already began with a table part (one an element or a component before the view
wrote), it drops the `<table>` tag and reads the table's parts as the patch's, drops the `<col>`
or puts it in a `<colgroup>` it adds, or does to the third shape what it does where the view
begins; in a patch that began with another element, and in a page's body, the parse drops the
table part, the `<col>` or the first table part; in a page's table, the `<table>` closes it,
the element after a `<col>` is moved out of it, and the third shape's `<table>` closes it or
its `<form>` is put in empty; and in an `<svg>` or a `<math>`, the `<table>`, the element
after a `<col>` or the element HTML's wherever it lands in or around the `<form>` closes the
drawing or the formula. A test in `corten` (`a_shape_html_refuses_is_lost_after_each_table_part`)
holds each shape, and each kind of the third (a `<table>` at the top level, in a `<div>` and
in a `<label>`'s `<span>`; a `<form>` holding a `<div>`, a `<p>` or a `<label>`'s `<span>`,
and one in a `<div>`), written first and after each of the nine table parts, to
`crates/corten/src/patch-parsing.json`, whose parses `scripts/smoke.mjs` checks in Chromium,
Firefox and WebKit; the other places were probed once (Last checked). No other shape of the
kinds these come from is lost wherever it is written: after a first `<tr>`, `<td>`, `<tbody>`
or `<caption>`, a `<p>`, `<div>` or `<span>` is kept (moved before the table that is not
there) and a table part after it too, so a component that writes
`<p id={NoteId}>..</p><tr id={RowId(8)}>..</tr>` is correct where its parent writes a row
before it, and compiles; and a `<form>` of fields (`<input>`, `<select>`, `<textarea>`,
`<button>`, a `<label>` around them) after a first table part, which the patch's parse puts in
empty, is kept as written in an `<svg>` or a `<math>`, where none of them is taken out, so it
compiles, though few views will be written there: refusing it would refuse a component that is
correct where its parent writes it, which the rule below does not allow.

Where the whole patch is a concrete `html!` view, the first literal element can decide the
reading. The macro marks a loss at a later literal sibling: a table part dropped after a body
element, a table part dropped or wrapped after a different kind of table part, or anything but
a `<col>` or `<template>` dropped after a first `<col>`. It checks both readings of a leading
`<title>`, `<base>`, `<basefont>`, `<bgsound>` or `<noframes>`: the standard and Firefox read
it as a head's, and Chromium and WebKit let it choose body rules. A zero-sized return shape
carries the diagnostic as a lazy constant. `Action::patch_with_status` and `FormPatch::draw`
evaluate it when Rust generates code for a concrete view; `cargo check` does not. Even a
send inside a literal `if false` is checked, independent of which branch a request takes.
The doc-hidden `__private::PatchShape` lost dyn compatibility. No supported API changed:
the sealed method adds no bound to `Patch` callers and does not enter the `dyn Patch` vtable.
A component, reference, optional patch or collection can be part of a larger composition and
supplies no verdict. `corten::live` already takes rendered fragments. The debug check still reads every
patch sent, reports a loss with a 500 (or panics for a live fragment), and is where losses
involving unseen output or top-level blocks are found ([Limit 2](../design.md#limit-whole-element-patches)).

`html!` sees only its own markup, so it acts only where that markup shows how a browser
parses it, following the HTML standard's tree construction: HTML under an element that is
HTML's wherever it lands (one the rules for foreign content take out of an `<svg>`, a
document's `<head>`), in an `<svg>`'s `<foreignObject>`, `<desc>` and `<title>` (its HTML
integration points), and in a `<math>`'s `<mi>`, `<mo>`, `<mn>`, `<ms>` and `<mtext>` (its
text integration points, where a `<mglyph>` or a `<malignmark>` stays MathML's) and an
`<annotation-xml>` whose first `encoding` (the one a browser keeps of an attribute written
twice) is `text/html` or `application/xhtml+xml`, in any letter case; SVG in a
literal `<svg>` written where the markup shows HTML, where a `<textarea>`, `<title>` or
`<style>` is SVG's and holds elements;
MathML in such a literal `<math>`, outside those points, and in an `<annotation-xml>` whose first
`encoding` is another or that has none (where an `<svg>` is SVG's, as the standard's tree
construction dispatcher has it), where they are MathML's and hold elements, and an
element taken out of foreign content is refused. At the top of a component's markup, which its
parent may write into an `<svg>`, among a component's children, which go where the component
writes them, after an expression or a component (what it writes may open or close an `<svg>`
or an element read as text), and in an `<annotation-xml>` where an expression or a spread
comes before any written `encoding` (either may write the first one), it does not know, and
makes no context-dependent structural refusal; nor in what an element read as text there
holds, or a `<noscript>` anywhere,
which may be text (below). A literal `<svg>` or `<math>` written there is foreign wherever it lands, but
its namespace is not shown (a `<math>` in an `<svg>` is SVG's, an `<svg>` straight in a
`<math>` MathML's), so an element taken out of foreign content is refused straight in it,
literal text in a foreign `<script>` or `<style>` is escaped, and
what any element that is an integration point of either namespace holds is not known.
`html!` writes attributes in the order they are written, so the first `encoding` in the markup
is the one a browser keeps. The structural checks miss a mistake rather than refuse an
element whose context they do not know, so a component that draws an SVG fragment without
its `<svg>` (`<rect><title>"Sales "<b>"42"</b></title></rect>`) compiles. The separate
literal encoding check can refuse a script or style literal that worked at its one actual
placement. A static data block in a fixed HTML-only slot can pass the complete tag via
trusted `raw` without untrusted input ([Views](../guide/views.md)); otherwise put the literal
directly in markup that shows HTML. The proof is local to tag boundaries; it does not
emulate HTML tree construction or resolve arbitrary fragment insertion modes
([Limit 30](../design.md#limit-markup-context)). The accessible-name check and the named
link's `href` check keep their older rule, under which only an `<svg>`'s `<foreignObject>`
holds HTML, so an `<a>` in an `<svg>`'s `<title>` or `<desc>` is not held to them, as before:
moving them to the standard's integration points would refuse markup that compiled.

Literal ancestors also establish the start-tag rules for HTML nesting: a block in a `<p>`
closes a paragraph in button scope; an `<li>`, `<dd>` or `<dt>` closes an earlier item when
no special element but an `<address>`, `<div>` or `<p>` intervenes; an `<a>` acts on an
active anchor before the last formatting-list marker; a `<button>` or `<nobr>` closes an
earlier one in scope; and a heading directly in a heading closes it. A nested `<select>` or `<input>` closes a select in
scope; option, option-group and ruby starts generate implied end tags where their scope
establishes it, keeping the exceptions for an `<option>` in an `<optgroup>` and an `<rt>`
in an `<rtc>`. These now fail at compile time, with or without refs,
since moved content can leave the component's scope.

Every refusal rests only on facts the literal markup of the same `html!` proves, between
the two elements it relates. An unknown fact does not cause an element to be refused, but it
can make a script or style literal impossible to encode correctly for all contexts. Unseen
are the caller's context at the top of the markup, a
component's output (with or without children) and where it writes its children, an
expression's output, `raw` among them (trusted text with no promise to be balanced, so it may
open or close any element), and what an HTML `<script>` or `<style>` writes when its text
can end it early (a matching end tag) or keep a script open past its generated end tag
(`<!--<script>`). The macro checks those lexical transitions across adjacent literals; it
does not parse markup after an early close to recover the context. Also unseen is the
namespace of a literal `<svg>` or `<math>` written where the markup does not show HTML.
Every component is unseen, `<Corten />` included: the
macro knows a component only by the name it is written with, which an app's own component may
share, and proving the path names `corten::Corten` would refuse such a component, which is
valid markup. Unseen output may also leave a browser reading text rather than tags: a
`<script>` it opens (or one whose text holds `<!--<script>`) runs past any literal
`</script>` until a second one, a `<plaintext>` to the end of the page, a comment to its
`-->`, a `<textarea>` to its end tag. So the tokenizer's state is a fact apart from the
namespace and the open elements, and a later literal start tag proves none of them: once
the walk or the parser passes an unseen node, an element after it in the same `html!` is
not refused on that structural basis, in a `<template>`, an `<svg>` or a `<foreignObject>`
it opens too. Script and style literals that need a known context are still refused there.
One body of an `if` or `match` does not follow another, so a refusal in a body with nothing
unseen before it stands.
One context is taken as known rather than proven, and it is a precondition, not an
exception: `html!` output, a component's included, is drawn where a browser reads tags.
Writing a component into script or style text its caller left open is not supported, since a
script's text comes from a string, not markup: a component `TemplateMarkup` whose markup is
`<p><div>"Detail"</div></p>`, written after `<script type="text/x-template">"<!--<script>"</script>`
and before `{raw("</script>")}`, is refused for its `<div>`, though Chromium, Firefox and
WebKit keep the whole as the script's text (the sixth review's counterexample). The promise
that no context-dependent structural refusal stops markup a browser keeps as written holds
for output placed where the browser reads tags; this is the shape it does not cover. Inside a literal
element, where the markup does not show it is HTML's, what an element a browser parsing HTML
reads as text holds (`<iframe>`, `<textarea>`, `<title>`, `<style>`, `<script>`, `<xmp>`,
`<noembed>`, `<noframes>`, `<plaintext>`) is unseen, not tags: as HTML's it is text, as
SVG's or MathML's elements, so `<iframe><p><div>"Detail"</div></p></iframe>` at the top of a
component compiles (all three engines keep it as the iframe's text), and after a
`<plaintext>` there nothing is refused. What a `<noscript>` holds is unseen everywhere: text
with scripting on, markup without it. This is a structural rule: for literal encoding, a
direct `<style>` in a known HTML `<noscript>` can keep its bytes in either scripting mode
when preceding content preserves the context and the text cannot close either element early.
In an `<svg>` or `<math>` the markup places (a
literal `<svg>` under a `<div>`) they hold elements, which are read as before. Kind by kind:
an element read as text needs its holder to be parsed as HTML (an element that is HTML's
wherever it lands, or an integration point of an `<svg>` or `<math>` such an element holds,
with nothing unseen before the holder in the same `html!`) and the holder's content up to
the element to be literal; an expression there may write `</textarea>`. A `<plaintext>` needs the first of
those. An element taken out of foreign content needs to be written in a literal `<svg>` or
`<math>`, through elements that are an integration point in neither namespace, with nothing
unseen before it in the same `html!` (between them it may write a `<foreignObject>`, before
them leave a script open); it does not need the root's own
namespace, since a start tag of that list leaves SVG and MathML alike. A nesting rule needs
both elements to be HTML's, as above, every element open between them to be literal, and
nothing unseen before the inner one in the same `html!`: an expression between them may close the outer element
(`raw("</p>")`) or open a boundary that stops the browser's search (`<button>`, `<object>`,
`<ul>`, `<dl>`, a `<span>` under a heading or an option, a `<ruby>`, an `<svg>`, a
`<template>`), and browsers then keep the inner element where it is written. The search
starts at the inner element and stops at the first literal match or boundary within that
range, finding nothing past it; one before the outer element may leave a script open, which
makes both literal start tags text. A nested `<form>` is not refused: the form pointer is not
reset by scope and a template's content does not use it, so it needs the markup to show that
no `<template>` is open anywhere around the inner form. Only a document's markup shows that,
and a document's body follows its `<Corten />`, which is unseen, so no markup proves it, and
the rule is gone rather than kept for a document's `<head>`. A duplicate attribute and a hand-written `data-key` are refused by the one start tag
that writes them, which needs no context; after unseen output that start tag may be a
script's text, which a browser keeps, and it is refused still, since two values for one name,
or a key written two ways, is a mistake in the source wherever it lands. A patch's top-level shape needs its first element
and the later one to be literal top-level elements of a view that could be a patch, with
nothing unseen before the lost element's start tag: in the first element, between the two,
or in a later element that holds the lost one, before it. Unseen output there may leave an
element open (`raw("<table>")` keeps a later row in its table, `raw("<template>")` in the
first `<table>` keeps one in its content, as Chromium, Firefox and WebKit parse it), so after
an expression, a component, such a script or style, or a block or an element that holds one,
nothing is refused and the debug check finds the shape when it is sent. What a lost
top-level element holds does not save it, since the parse loses it at its start tag:
`<table id={..}>{text}</table>` after a first row is still refused, as is a row holding an
expression after a first `<table>`. That
gives up a `<form>` after a first table part with an expression in it, which the parse empties
at its start tag whatever the expression writes, as a miss. Where the patch lands is not
needed for the refusals made where `html!` is written; the send boundary adds that fact for
the literal whole-patch cases.

`html/nesting.rs` walks the parsed nodes once in document order with a stack of literal
ancestors and stops refusing at the first unseen node; each control-flow body starts from
where its block does (any body is written first some time, and a refusal in a loop's first
run holds whenever it runs), what follows the block following any of them. The parser does
the same for the text-holder and foreign-content refusals: after an unseen node a literal
`<svg>`, a breakout element or a `<textarea>` shows neither the namespace nor a text holder.
That gives up the shapes a browser would change anyway whose proof crosses an unseen node:
`<p>{text}<div>` compiles though no text can keep the `<div>` in the `<p>`, and so does
`<svg><foreignObject><textarea><b>` at the top of a component, which a browser changes in
either namespace, and so does anything in a document's body, which follows its
`<Corten />`, and a nested `<form>` anywhere, and `<iframe><p><div>` at the top of a
component, which a browser changes only where its parent writes it into an `<svg>`, and
`<noscript><p><div>`, which it changes only with scripting off; misses, rather than refusals
that would also stop the shapes browsers keep.
It adds no render code: `Gen` writes what it wrote before this change (the `<Corten />`
assertion an earlier round of it added is gone). Its compile-time
cost, measured at `960b2d5a0` by the ignored `nesting_check_cost` test in a release build
(one Linux container, 4 CPUs): a 3,001-element list four elements deep, walked 1,000 times
a sample, took 308.2, 304.1 and 280.5 µs a walk (median 304.1 µs, about 0.1 µs an element).
Not measured: the whole macro expansion, the duplicate-attribute check, how the walk
grows with ancestor depth, and the walk as this round leaves it (one flag in place of the
unseen count and the template state, and no form rule, so no more work a node; nor the
seventh round's test for an element that may read as text, a few name comparisons an
element; not run again).
Each rule keeps its own scope boundaries; a nested list in a `<ul>` and a form in a
`<template>` still compile. The content of a `<template>` and of a foreign element (an
`<svg>`, a `<math>`, their integration points, or an element whose namespace the markup does
not show) starts with nothing open rather than modelling the tree builder further: an `<a>`
reached through a `<foreignObject>`, `<title>`, `<desc>`, `<mi>` or `<mtext>` inside an
outer `<a>` is kept by browsers and compiles.
A duplicate emitted HTML attribute name is refused case-insensitively, with an expression
value too: `ref`, bare `page` and `key` are compared as `data-ref`, `data-corten-page` and
`data-key`, so their uppercase literal names are distinct, as is `page=".."` beside bare
`page`. Repeated pseudo-attributes are still duplicates. Spreads remain opaque, so the first
`encoding` rule still matters when a spread precedes or follows a written one. Handler calls
(`on:..`) still combine in one `data-on` attribute, including repeated events.

Not chosen: a complete HTML validator or table insertion-mode simulation. A `<div>` straight
in a `<table>` still compiles (foster parenting), as does a `<table>` in a `<p>`, whose
closure depends on quirks mode, not just literal
ancestors. The key check's table limit is in [Choice 46](046-ref-values.md).
A separate `WholePatch` bound would make `cargo check` report the loss but would require apps
generic over `Patch` to change their bounds. An associated constant directly on the sealed
supertrait would make existing `dyn Patch` uses stop compiling.
Refusing where the markup does not show the context, which would refuse a
component's SVG fragment, valid wherever its parent writes it in an `<svg>`. Following the
context across components, which the macro does not see: each component's render would
report its namespace to the next, at a cost to every render for markup few apps write. A
check in the browser (`dev.js`): it would find the mistake only on a page someone loads, and
a compile error finds it in every build ([Rule 8](../design.md#rule-compile-errors)). Taking an
expression or a component to leave the open elements and the parsing context as they were,
which would keep the refusals across them: `raw` makes no such promise, and browsers keep the
shapes it can make (a `<button>` written in a `<p>` before a literal `<div>`), so that would
refuse kept markup. Leaving it: the
markup is what a reader of the view sees, and it is not what the user gets.

Stands on: platform (the HTML standard's tree construction: the elements whose content a
browser parsing HTML reads as text, RCDATA `<textarea>` and `<title>`, RAWTEXT `<style>`,
`<xmp>`, `<iframe>`, `<noembed>` and `<noframes>`, and script data, `<script>`; `<plaintext>`;
the HTML integration points in SVG, the MathML text integration points, the two start tags
(`<mglyph>`, `<malignmark>`) they keep MathML's, and `<annotation-xml>`'s two HTML encodings;
the tokenizer's rule that of an attribute written twice on one tag the first is kept and the
rest are dropped;
and the start tags its rules for parsing tokens in foreign content take out
of an `<svg>` or a `<math>`, which `TEXT_ONLY`, `RAW_TEXT`, `SVG_HTML_POINTS`,
`MATH_HTML_POINTS` and `BREAKOUT` in `crates/corten-macros/src/html.rs` copy; the "in
template" insertion mode's head tags and table start tags, and what the table insertion
modes do with the tags after them, which `TEMPLATE_HEAD` and `TABLE_PARTS` copy, held equal to
the debug check's `HEAD_TAGS` and `TABLE_PARTS` in `crates/corten/src/html.rs` by a test there,
which also holds both copies of `DECIDING_HEAD` equal; the macro and browser-vector tests
use the same literal whole-patch cases and compare the macro's actual verdict with the
recorded parses of its output;
the tokenizer's script data, RAWTEXT and data states, in which an appropriate end tag ends a
`<script>` or `<style>` whatever the markup around it says, `<!--` and `<script` carry a
script past one, and in foreign content `<` may start a tag and `&` a character reference;
the parser escapes both where the context is known to be foreign, and `writes_tags` treats
a remaining raw `<` in their text as unseen output;
the tree construction dispatcher, which reads an `<svg>`'s or a `<math>`'s `<form>` as foreign
content's whatever HTML element is around the drawing, so the third shape is not read into one;
the browsers
Playwright runs, which read an element in those holders as text and keep one in an `<svg>`'s
own `<title>`, and keep the first of a duplicated `encoding`, and keep each kind's inner
element in its outer one across a boundary written where `html!` does not see it, and the
anchors of a `<math>` in an `<svg>` and of an `<svg>` in a `<math>`); reasoned (an `html!`
sees its own markup and nothing around it, so what its top and a component's children land
in is not known, nor what a component or an expression writes, since `raw` prints trusted
text as is with no promise that it is balanced, nor what a `<script>` or `<style>` with a
raw `<` writes, nor which component a path names (`<Corten />` may be an
app's); what any of those writes may leave the tokenizer in a script's, a comment's or a
`<plaintext>`'s text, which no later literal start tag leaves; an element HTML reads as text
holds text as HTML's and elements as SVG's or MathML's, so where the namespace is not shown
neither is what it holds, and a `<noscript>`'s depends on scripting; a component is drawn
where a browser reads tags, since script text is a string's, not markup's; `html!` writes an element's attributes in the order they are written, spreads in their
place (`open_tag` in `crates/corten-macros/src/html.rs`), so the first `encoding` in the
markup is the first the browser reads; the refusals add no code to what `html!`
writes, apart from encoding literal bytes in the proven foreign context); value (correct
output above the rest, the README's conflict order 1: refuse literals whose encoding cannot
be chosen correctly across their possible contexts, not an element merely because its
context is unknown; a mistake the compiler can see is a compile error, its 3 and Values 4).

Revisit when: the HTML standard changes the elements it reads as text, its integration points
or the start tags it takes out of foreign content, when the lists in `html.rs` follow it; or the
runtime parses a patch some other way than as a `<template>`'s content, when the patch
refusals go or change with it; or a browser keeps one of the refused patch shapes as written
after some first element or in some place a view is written, when `patch-parsing.json`'s cases
fail in the smoke (or the probe in Last checked, run again, finds it kept) and that refusal
goes (a whole-patch refusal goes only when every supported engine keeps the shape, since it
exists for the engines that lose it: Firefox keeps a row after a leading `<base>`, Chromium and
WebKit drop it); or an app is found to write one of the refused shapes across a component's edge or an
expression (a component whose top-level element lands in an `<svg>` and writes an element
there a browser moves out, children a component writes into a `<textarea>`, a block in a `<p>`
after a text expression, a row after a `<table>` whose rows an expression writes), when
following the context across components ([Limit 30](../design.md#limit-markup-context)) would have to be
weighed against its cost to every render; or `raw` is made to promise balanced markup, when an
expression could be taken to leave the open elements as they were and the tokenizer reading
tags; or `html!` stops writing HTML script or style text that can end its holder early or
keep it open, when that text would stop being unseen output too; or an app needs components drawn inside
script text (a client-side template filled from a component's markup), when the precondition
that output is drawn where a browser reads tags goes too, and with it every refusal outside a
patch's top level but the two of a single start tag; or Rust can check the marked shape before
code generation without new public bounds, when `cargo check` should report it too.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), the 825 top-level cases in `patch-parsing.json` parsed in a template as expected for each
engine, and all 87 `scripts/lib/markup-scan.mjs` cases passed;
2026-11-19, for the whole-patch send boundary: on Rust 1.89.0 and stable 1.99.1,
a cross-crate probe with a lazy constant passed `cargo check` and reported the lost `<tr>`
at its macro invocation under `cargo build`. A generic `Patch` caller and reference, optional,
vector and `dyn Patch` inputs still built. `patch-parsing.json` records loss for a paragraph
before a table part and no loss for a paragraph between two rows. 2026-11-18, the HTML
tokenizer's data state and foreign-content rules.
Chromium 159.0.8154.6, Firefox 159.0 and WebKit 27.2 all decoded the reference and opened
a child element in unescaped `<script>` and `<style>` literals in SVG and MathML, and
kept the escaped versions as literal text without a child element (`parsesAsHtmlMeans`).
On the same engines, this smoke also verified that a foreign `<font>` with no `color`
leaves two styles in SVG but with `color` moves both to HTML, and that closing SVG between
iterations changes a following style to HTML. The same smoke verifies that an ordinary
comparison stays text, does not affect a following stylesheet, and does not make a nested
tag into an element;
2026-11-17, after a sixth review found refusals of kept markup in an element
HTML reads as text whose namespace the markup does not show, and a duplicate check that took
`key` (written `data-key`) and `KEY` for one attribute, the outputs of the new passing cases
(`<p><div>"Detail"</div></p>` in a top-level `<iframe>`, `<noscript>`, `<xmp>`, `<noembed>`,
`<noframes>`, `<style>` and `<script>`, and in a `<noscript>` in a `<div>`) serialized back
unchanged, and the same in a top-level `<textarea>` and `<title>` and in a `<textarea>` in an
`<svg>`'s `<foreignObject>` read back as text, in Chromium 156.0.8078.4, Firefox 157.0 and
WebKit 27.2, which also kept `data-key` and `KEY` as two attributes and the review's
counterexample (`<p><div>` in script text a caller left open) as the script's text, the shape
the precondition above leaves unsupported, and each new passing case was added to
`parsesAsHtmlMeans`;
2026-11-17, after a fifth review found refusals of kept markup after a script
left open (a later literal `<svg>`, `<p>` or `<textarea>` regained certainty) and asked that
every component, `<Corten />` included, be unseen, the outputs of the new passing cases (a
`<div>` in an `<svg>`, a `<div>` in a `<p>`, and a `<g>` in a `<textarea>`, each after a
script whose text holds `<!--<script>` and before `raw("</script>")`; the same after a script
`raw` opens, in a `<template>` too; and after one a component writes, in a `<foreignObject>`
too and as its children, and what a component named `Corten` writing `</span><button><span>`
makes of a `<div>` in a `<p>`) serialized back unchanged in Chromium 156.0.8078.4, Firefox
157.0 and WebKit 27.2, which still drop a nested form in a document's `<main>` (the miss),
and were added to `parsesAsHtmlMeans`; 2026-11-17, after a fourth review found refusals of kept markup across a
`<script>` whose text `html!` writes as is and across an app component named `Corten`, the
outputs of the new passing cases (a `<div>` in a `<p>` after `</script><button><script>` in a
script and after the same in a style, a nested form in a template a script's text opens in a
document's `<main>`, a `<g>` in a `<textarea>` in an `<svg>` a script's text opens, and what
a same-named `Corten` writing `raw("<button>")` makes of a `<div>` in a `<p>`) serialized
back unchanged in Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2, and the first four
added to `parsesAsHtmlMeans`; 2026-11-17, the patch shapes read again against the same rule when
[#1538 Refuse the patch shapes a browser loses wherever they are written, and check the rest in debug builds](https://github.com/corten-run/corten/pull/1538)
and this change met, and the shapes
with `raw` between their two elements (a row after `raw("<table>")`, a row in a `<table>`
holding `raw("<template>")`, a `<p>` after a `<col>` and `raw("<template>")`, a `<table>` after
a first row and `raw("<template>")`, at the top level and in a `<div>`) parsed as a
`<template>`'s content in Chromium 156, Firefox 157 and WebKit 27.2, each of which kept every
one; 2026-11-17, each refusal's facts read again against `html/nesting.rs` and
the parser after a third review found refusals of kept markup across a component, an
expression and a foreign root's unseen namespace, and the kept shapes
(`parsesAsHtmlMeans` in `scripts/smoke/patch-parsing.mjs`: one per nesting kind across a boundary written
by `raw`, a form pair in a template written by `raw` in a document's `<main>`, anchors across
a `<foreignObject>` and a `<template>` written by `raw`, and the anchors of a `<math>` in an
`<svg>` and of an `<svg>` in a `<math>`) parsed in Chromium 156, Firefox 157 and WebKit 27.2,
each of which kept every one as written; 2026-11-16, the HTML standard's "in body" start-tag rules, scope boundaries,
special elements and active-formatting markers, read against `html/nesting.rs` in this
change based on `f5f2132aa`, and each of its refusal rules, for every tag the rule names
(`refusedNesting` in `scripts/smoke/patch-parsing.mjs`), parsed in Chromium 156, Firefox 157 and
WebKit 27.2, each of which moved or dropped the inner element, while keeping the template
and foreign-content cases, and again after review that the form pointer is the only rule that
depends on ancestors outside the markup (template contents do not use it); 2026-11-15, the
HTML standard's tree construction (its tokenization states for
RCDATA, RAWTEXT, script data and PLAINTEXT, its HTML and MathML text integration points, its
tree construction dispatcher, which keeps `<mglyph>` and `<malignmark>` MathML's at a text
integration point and reads an `<svg>` in a MathML `<annotation-xml>` as SVG's, and its rules for parsing tokens in foreign content, which take the same
start tags out of a `<math>` as out of an `<svg>`), read that day, against the lists in
`crates/corten-macros/src/html.rs` on `6575d4d8c` and again on this round's change, as its
tests and the examples of `html!` hold the parse and the refusals to. The MathML and
SVG-breakout claims rest on that dated read of the standard, and on what the engines below do
with it: `scripts/smoke/patch-parsing.mjs` (`parsesAsHtmlMeans`, in every engine the watchlist smoke runs)
loads, written by hand as `html!` writes them (it is not rendered by `html!`), the shapes
`html!`'s examples hold: a `<title>` in an `<mi>`'s `<mglyph>` and `<malignmark>`, a `<div>`
in an `<mtext>`, an `<svg>` straight in a `<math>` (MathML's), an `<annotation-xml>` with an
HTML `encoding`, with `TEXT/HTML` first and another after it, with a MathML one (a MathML
`<title>` and an `<svg>` whose `<foreignObject>` holds HTML) and with none (an `<svg>` in it
SVG's), and an `<svg>`'s `<title>`, `<style>` and `<textarea>`, and the refused shapes beside
them (an element in a `<title>` in an `<mi>` and in an HTML `<annotation-xml>`, a `<div>` in
an `<mrow>` and in an `<annotation-xml>` with no `encoding`, with a MathML one and with a
non-HTML one before `text/html`, a `<p>` in an `<svg>`), and checks the parsed elements, and
passed in Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1). Its two
duplicated-`encoding` shapes (`TEXT/HTML` then `x`, which holds HTML, and `x` then
`text/html`, whose `<div>` lands outside the `<math>`) are the evidence for the tokenizer's
first-kept rule, and `open_tag`'s written order was read on `a10334375`; 2026-11-14, a one-off probe, not a repository check: a
page written by hand (not by `html!`, which refuses most of it) loaded in Chromium
156.0.8078.4, Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1), reading
`querySelectorAll` for an element written in a `<textarea>`, an HTML `<title>` (in `<head>`,
in the body and in an `<svg>`'s `<desc>`), an `<iframe>`, an `<xmp>`, a `<noembed>` and a
`<noframes>`, which found none, and in an `<svg>`'s own `<title>`, which found it. To repeat
it, load such a page in the three engines and count the matches; 2026-11-16, for a patch's top
level, the "in template", "in table", "in table body", "in row" and "in column group"
insertion modes read again that day against `TEMPLATE_HEAD`, `TABLE_PARTS` and `patch_top`
in `crates/corten-macros/src/html.rs`, and `scripts/smoke.mjs` loading the 740 shapes in
`crates/corten/src/patch-parsing.json` (among them every refused shape and each kind of the
third, written first and after each of the nine table parts, and a row holding an `<svg>`
with a `<title>`) as a `<template>`'s content on `b89eead89`, which passed
in Chromium 156.0.8078.80, Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1), with Chromium
and WebKit letting a leading `<title>`, `<base>`, `<basefont>`, `<bgsound>` or
`<noframes>` decide; 2026-11-16, the same check of the 767 shapes there on `8b124f980`, among
them an `<svg>`'s and a `<math>`'s `<form>` in a `<div>` after four first table parts, kept
as written in all three; 2026-11-16, the same check of the 782 shapes there on `72ea009ac`,
among them an `<xmp>`'s, `<iframe>`'s, `<noembed>`'s and `<noframes>`'s markup kept as text
after a `<tr>`, and the shapes the debug check stops at (a `</p>` or `</br>` in an `<svg>` or
`<math>`, Firefox taking one in a `<foreignObject>` or `<mi>` out of it, and a script whose
text carries it past its first `</script>` over a `<p>`); 2026-11-16, the same check of the 790
shapes there on `b02b1c706`, among them an end tag written `</div ignored>` and a `<tr/>`, which
the browsers read otherwise than as written and the debug check stops at, and a `<form>` whose
`</input>` before its control the browsers ignore; 2026-11-16, the same check of the 795 shapes
there on `2ae79c0a5`, among them a `<col>` the patch ends in before its `>`, an `<image>` read
as an `<img>` and a `<div>` in a `<p>`, and of the 3,000 patches of
`scripts/lib/patch-generated.json` (seed 1409), where the debug check reported a loss only in an
engine that loses something and, where one did, reported it or stopped; 2026-11-16, the same
check of the 802 shapes there on `81d83650e`, among them a doctype a quoted `>` ends early, a
`<form>` holding only `&#32;` after a `<tr>`, kept, names past ASCII, and a `<template>`'s
`<form>` holding a `<label>` after a `<td>`, moved out of it in every engine, and of the 3,000
patches of `scripts/lib/patch-generated.json` (seed 1409, now with characters past ASCII, character
references, NUL and doctypes, compared with their text and the id check's verdict), with the
same result and the id check reporting only what an engine's parse shows at its top level;
2026-11-16, the same check of the 819 shapes there on `80e9fa8f8`, among them a `<form>`
holding a start tag the patch ends in after a `<tr>`, kept empty, an `<annotation-xml>` whose
`encoding` is `text&#x2F;html`, an HTML integration point, an `<a>` in an `<a>` across a
`<foreignObject>`, which closes the outer one, and a `<template>` in an `<mi>` after a
`<tbody>`, past which Firefox alone reads the rest as a body's, and of the 3,000 patches of
`scripts/lib/patch-generated.json` (now with forms holding a tag the patch ends in), with the same
result; 2026-11-17, the same check of the 824 shapes there on `7f9cb8ad8`, among them a loss
found before a start tag the patch ends in, kept, and a `<select>` in a `<foreignObject>` or
`<mi>` after a `<tr>`, past which every engine, Firefox 157 included, keeps a later row, and of
the 3,000 generated patches, with the same result; 2026-11-16, a one-off probe, not a repository check, in Chromium
156.0.8078.80, Firefox 157.0 and WebKit 27.2 (Playwright 1.64.1): each kind of the third shape (a `<table>` at the top level, in a `<div>` and in a
`<label>`'s `<span>`; a `<form>` holding a `<div>` or a `<p>`, one in a `<div>`, and one
holding a `<label>`'s `<span>`), after each of the eight first table parts but `<col>`, parsed
as a `<template>`'s content after a `<p>` and after a leading `<title>`, and in a page's
body, `<table>`, `<tbody>`, `<tr>`, `<td>`, `<caption>`, `<colgroup>`, `<svg>`, `<math>` and
`<select>` (`DOMParser`), was kept as written in none of them, while a `<form>` of fields
alone, or in a `<label>`, was kept in an `<svg>` and a `<math>`, and a `<table>` in a
`<label>`'s `<foreignObject>` in an `<svg>`. To repeat it, parse those shapes there and
compare the elements with the markup.
