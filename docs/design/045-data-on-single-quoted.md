# <a id="choice-data-on-single-quoted"></a>**`data-on` is a single-quoted attribute, so the JSON of a handler's arguments keeps its quotes.**

[Back to the design index](../design.md#choices)

A script gets what it works on through its handler's
arguments ([Rule 3](../design.md#rule-handler-arguments)), so a set of a few hundred records it searches or
sorts in the browser is a `ToJson` argument, typed by its generated declaration and checked at
the call. `data_on` writes the attribute between `'`, and a JSON argument has only `&`, `'`, `<`
and `>` written as entities (`json_attr`; a string argument, `json_str`, the same). `<` and `>`
need none in an attribute, but the server's own readers of its markup (a page's parts, a
patch's checks) find tags by them, and those that read attributes (`html::start_tag`, for a
patch's ids, and `html::start_tags`, which walks a page with it for `corten dev`'s checks of
`data-vars` and hints) read a quoted value to its own quote, so text in a handler's JSON is
never taken for an attribute. The `data-on` format, the runtime's parser and the typing are
unchanged: the browser gives the parser the same string from either attribute, and only the
server's text of it changed. The single quote is HTML's own attribute syntax, and `data-on` is
a format only Corten's server and runtime read, so it needs no standard
([Rule 10](../design.md#rule-standard-formats)).

Double-quoted, each quote of the JSON was `&quot;`, five bytes more, so a value grew by five
times its share of quotes: 300 products, 51,073 bytes of JSON of which 9,000 (17.6%) are
quotes, made an attribute of 96,130 bytes, 88% over the JSON, and records with longer values
have fewer quotes for their size and grew less (about 55% in
[#1253 A script's data can only reach it as a handler argument in an attribute, so a large ToJson list grows about 55% from escaped quotes](https://github.com/corten-run/corten/issues/1253)).
Single-quoted, the same products are 51,130 bytes, 0.1% over the JSON, and 5,302 bytes with
zstd against 6,265, 6,170 with brotli against 7,378. The server writes the attribute in about
half the time (141 µs against 274), and a component with two small handler calls costs 2,445
instructions to draw against 2,696, since a quote is no longer six bytes to write. Card-market's
item page stays 8,818 bytes, and 3 bytes more with zstd (2,181) and 4 more with brotli (2,364);
the seller desk at 100 rows is 610 bytes smaller (78,704). Neither page's render time moved by
more than runs of one build differ by. In the browser, parsing a page with the 300 products and
getting the value back (the runtime's parse of the argument, which ends in `JSON.parse`) took
Chromium 0.80 to 0.92 ms, Firefox 0.76 to 0.94 and WebKit 1.08 to 1.34, against 2.01 to 2.28,
1.97 to 2.18 and 3.34 to 4.35 double-quoted. The parse alone took Chromium 235 to 323 µs
against 1,401 to 1,616, Firefox 120 to 130 against 1,240 to 1,390 and WebKit 390 to 480 against
2,620 to 3,500, measured. Pairing the ends of each engine's two ranges (its fastest
single-quoted run with its slowest double-quoted one, and the reverse), that is 8.6% (Firefox,
120 against 1,390) to 23% (Chromium, 323 against 1,401) of the time, about four to twelve
times faster (4.3 to 11.6). The value back took about the same either way.

Not chosen here, and left open: the issue's `<script type="application/json">` block with an
id that a handler argument would name. On Value 1 it wins for the pages it serves. End to end
it took Chromium 0.56 to 0.69 ms, Firefox 0.70 to 0.73 and WebKit 0.84 to 1.00, 0.06 to 0.34 ms
less than the single-quoted attribute: its page parses a little slower (Chromium 374 to 415 µs
against 235 to 323), but `JSON.parse` reads its text with no walk of an attribute first (182 to
276 µs against 564 to 598), and that part grows with the data. The server writes it in 55 µs
against 141, since only `<` is escaped (as `\u003c`). Its page is 63 bytes larger (51,193), 56
with zstd and 64 with brotli, which a 1.6 Mbit/s link takes about 0.3 ms to carry. What it
costs every page is a reader in the runtime: 128 bytes, 41 with gzip and 45 with brotli for the
least one (an argument kind for a block's id in `on.js`, and `getElementById` and `JSON.parse`
where an argument is resolved), downloaded once a release, since the runtime's URL is
versioned and `immutable`, and nothing on a load. A patch that redraws an element whose
handler names a block carries the block too, as a top-level element with its id, the bytes the
attribute would have had, or the handler reads the old data. So the few pages that hand a
script tens of kilobytes would be a fraction of a millisecond faster, and every user would pay
41 bytes a release. Value 1 weighs that itself: "We say no to features that cost every user to
help a few." Both the cost and the help are small, but the help goes only to the pages that hand
a script large data and the cost to everyone who loads the runtime, so on Value 1 the block is
not earned until an app's pages carry data large enough that its gain outweighs what every user
downloads. The single-quoted attribute adds nothing to the runtime and gives those pages most of
their gain (the parse four to twelve times faster), so it is taken now. The block is also a
second way for data to reach a script beside its arguments (Values 5 and 6), which ranks below
performance at the user's end, so that would not decide against it once Value 1 is met. The two
changes do not exclude each other: a block would carry the large values and `data-on`
everything else a page has (formats, messages, a component's small arguments), single-quoted
either way, so this Choice is taken on its own and the issue stays open for the block. Data a script
needs after the page loads, which a choice picks, is not the block's: a script reads it from
its route ([Choice 55](055-screen-read.md)). Also not
chosen: a block the app writes itself (a way around the typed call, and markup a view would
have to keep in step with the script); leaving the attribute double-quoted (88% more bytes for a
large argument, and a parse four to twelve times slower).

Stands on: measured (`json_argument_cost` in `crates/corten/src/script/tests.rs`, five runs of
2,000 renders of each form, once; `bench/browser/data-on-cost.mjs` on the pages that test
writes, eight runs of 100 `DOMParser` parses and 100 value reads of each form in Chromium,
Firefox and WebKit, the forms alternated, twice; the block's reader,
`node block-reader-size.mjs` after `npm ci` on `e8a3a6bd` (tag `evidence/e8a3a6bd`), which
builds the runtime with the reader and without it, once; callgrind on
`what_a_handler_call_costs` at 200 and 1,200 renders,
two runs of each build alternated; `render_cost` in `examples/card-market` and
`examples/seller-desk`, three runs of each build alternated, and card-market's again, eight of
each); platform (an HTML attribute value between `'` holds `"` as it is, and the browser gives
a script the decoded value either way; a `type="application/json"` script is a data block,
which a CSP's `script-src` does not block, checked in the three engines under the watchlist's
policy); reasoned (the parser reads the attribute's decoded value, the same string in either
form, so nothing on the client changes; a block a handler names by id is on the page only if
the patch that redraws the handler brings it); value (a page costs the user about what its data
does, Values 1, with no new concept, Values 6; Value 1 says no to a reader every user downloads
for a gain only pages with large data see, until such pages show the gain outweighs it, and a
block's speed for those pages would outrank its second way, Values 5, so this Choice does not
decide the issue).

Revisit when: an app or example hands a script a JSON argument over 170 KB on a page most of
its users load at least once a release. The reader's 41 bytes with gzip are 328 bits, about
0.2 ms at 1.6 Mbit/s, paid once a release; the block's least measured gain, 0.06 ms a load
for 51 KB of JSON, reaches 0.2 ms at 51 KB times 0.2 / 0.06, about 170 KB, taking the gain to
grow in proportion to the data (reasoned; measured only at 300 products). That opens a new
Choice for the block, not this one, since `data-on` stays single-quoted for every other
argument either way. This Choice reopens when something outside Corten has to read `data-on`,
which [Rule 10](../design.md#rule-standard-formats) keeps internal.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), an attribute's literal double quote and `&quot;` decoded alike. A JSON data block stayed
readable under `script-src 'self'`;
2026-11-12, `json_argument_cost` and the three engines' parse and value back on
`7564cdc4` (Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2, Playwright 1.64.1), and the
block's reader on `e8a3a6bd` (tag `evidence/e8a3a6bd`), which adds it to `ab020512`;
2026-11-12, callgrind (valgrind 3.19.0) and `render_cost` on
`194f5179` against the change, `fb22d82d`; 2026-11-12, card-market's `render_cost` again on
`80dbd7db` against its merge into the change, `7f34dea8` (eight runs of each build alternated,
five with main first and three with the change first); 2026-11-11, the CSP in Chromium
156.0.8078.4, Firefox 157.0 and WebKit 27.2.
