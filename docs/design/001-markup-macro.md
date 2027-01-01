# <a id="choice-markup-macro"></a>**Markup is a Rust macro, not TSX.**

[Back to the design index](../design.md#choices)

Rendering TSX needs a JavaScript runtime on the server
or a second toolchain in the app; `html!` keeps one language and compiles to the same string
writes a hand-written renderer would do. On the benchmark's item page it writes the document in
fewer instructions than Maud, a Rust macro of the same kind, takes for the same visible page.

Stands on: measured (callgrind, three rounds of each at `a596445fc1`, each function with what it
calls: card-market's `Req::render_into`, the whole document, took 41,007 to 41,010 instructions a
request, with its own extra work in it, the head's tags, a data attribute a listing row and
prices, ratings and counts in the visitor's locale, for 9,283 bytes; the axum + Maud app's
`pages::item` took 54,790 for 7,483 bytes, and 53,722 to 53,723 on Maud 0.27.0; Maud 0.28.0's
escaping, which still pushes each byte on its own, is 38,083 of it against `html!`'s
`escape_into` at 12,008 to 12,009: that gap, at least 26,074, is larger than the whole
difference, at most 13,783, and outside escaping `html!` does more than Maud, 28,999 to 29,001
against 16,707, so a Maud release that escaped as cheaply would reverse it); value (one language
and one toolchain in an app, Values 6).

Revisit when: `Req::render_into` on card-market's item page counts more instructions than
`pages::item` in the axum + Maud app, or than another compiled template engine writing the
same page, by more than the runs' range (the
[archived benchmark README](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/README.md#writing-the-item-page-html-against-maud-callgrind-2026-11-06)
has the command and its scripts); the axum + Maud app moves past maud 0.28.0; or TSX compiles for
the server with no JavaScript runtime and no second toolchain in the app.

Last checked: 2026-12-28, the callgrind rounds of card-market and axum + Maud (maud 0.28.0 and
0.27.0) at `a596445fc1`, with that README's scripts.
