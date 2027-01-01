# <a id="choice-app-owns-document"></a>**The document is a component the app owns, not a shell Corten configures.**

[Back to the design index](../design.md#choices)

A page hands
`req.page` its whole document, the app's layout with the page in it, and the head is markup
like the rest (`<title>`, the page's tags, `<Corten />` where Corten adds its own), so there is
no metadata builder, no shell hook and no second way to change the document. The default
layout and error page live in the `corten new` template, where the app can read and change
them, not in the crate. `html!` splits a document into the parts each request needs (the
title for a data client; the title, head tags and `<main>` for a navigation), so a layout
costs a navigation nothing: on the item page a full document got about 7% faster than with
the shell and a navigation stayed within noise (`render_cost` medians of alternating runs,
same bytes). The answers the runtime reads whole are the two pages that follow a `data-patch`
write, the page it redirects to and its own ([Choice 66](066-write-own-page-whole.md)), so what
the write changed in the layout is drawn as a full load draws it.
An element of the layout that depends on the page (a section's nav) is marked `page` and sent
with `<main>`'s children, in place of the one on screen by its id, rather than adding a value
to the shell key: a key would turn every link across sections into a full load, and a layout
per section would repeat one document for each.

Give each document expansion a local Rust type. Mix its `TypeId` into the hash of
the source location and declared root. A single `macro_rules!` repetition can give
several documents the same location, but each still declares a different type.
The type is local, not the render closure's: changing the type of the page passed
as children must not change the layout key. All instantiations of one generic
document share that key. If a type parameter changes a retained header, use
separate document expansions or mark the changing element `page`.
The hash need only agree across copies of one binary, not Rust releases.
A document component draws its whole page through `render_part(Part::Full)` so
the whole page and a swap use one expansion. Publish the key after drawing:
a header can render another document's title without giving the page that
document's key. A navigation still skips the retained markup.

Identify the build once at the first `App` and mix it into the existing key base.
On Linux, read the running image through `/proc/self/exe`. Look for the GNU build
ID in the program headers' note segments of a little-endian ELF32 or ELF64 image.
Hash the ID bytes and tag the result so even the same digest of a whole file is a
different input. This trusts the linker to give different builds different IDs:
a fixed ID or a change to the executable after linking can hide a layout change.
Without a usable note, rewind and hash the whole image. Other platforms still hash
the whole file; replacing it at `current_exe()` before then can make the old process
hash the new file.

Both paths use XXH64, written out in `page.rs` rather than taken as a dependency:
the key must tell builds apart and agree across replicas, not resist a chosen collision.
SipHash over the whole image cost over a millisecond of every start
([#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370)).
If reading fails, warn once and keep the original key. Rust-only releases then cannot invalidate
open pages until the executable is readable at startup. Do not substitute randomness:
replicas with the same fallback must agree or a refused form can lose its input
([Choice 66](066-write-own-page-whole.md)). Keep executable access consistent across
replicas. The hash cannot see configuration-only layout changes. Mark changing
content `page` and use layout reads for dynamic data on whole pages.

Stands on: bet (deploys that carry a GNU build ID keep it distinct across builds
and identical across replicas); measured (Localized Marketplace release on Linux,
warm files, fresh processes on one pinned CPU on a shared host: over 60 alternating
starts each, the median time from executable open through close fell from 0.564 ms
for XXH64 over the 7.6 MB image to 0.017 ms for the build ID, reading 852 bytes.
Without instrumentation, exec to the first complete 200 with the in-memory fixture
fell from 7.0898 to 6.5955 ms median over 160 alternating pairs. The difference of
medians was 0.494 ms, 95% paired bootstrap interval 0.449 to 0.526 ms, resampling
pairs within each order); platform (a local item does not inherit its enclosing
function's generic parameters, and distinct types have distinct `TypeId`s);
measured (`render_cost` on
the item page, eight alternating runs on Windows: a full
document about 7% faster than with the shell, median 57.5 to 53.8 µs, and a navigation within
noise, the same bytes); reasoned (a shell key per section would turn every link across sections
into a full load; neither asset versions nor a document location identifies Rust markup
in a called component); measured (reading and hashing the 8.2 MB Localized Marketplace
release binary at startup on Linux, 60 alternating starts each: 1.385 ms median with
SipHash in 16 KiB reads, 0.577 ms with XXH64 in 64 KiB reads; first 200 after exec 0.795 ms
sooner over 160 alternating pairs, 95% interval 0.733 to 0.843 ms, on a shared host);
value (one way to change the document, Values 5).

Revisit when: `render_cost` shows a navigation paying for layout it does not send, or apps keep
adding a flag per page to their layout ([Rule 9](../design.md#rule-layout-props)) where elements marked `page` were meant to
cover it, or a deploy reuses a build ID across layout changes or finds executable
reads at startup a bottleneck.

Last checked: 2026-12-16, GNU build ID against whole-image XXH64 and Marketplace's
cold start, `93c3736d8e` against `0d44ea9afb`;
2026-12-16, the executable read and hash and Marketplace's cold start,
`5a474df879` against `5d34fe2454`;
2026-12-14, repeated document expansions and different child types on
Rust 1.89.0 and 1.100.1;
2026-12-14, build identity, short reads and the unreadable fallback at `a908ea5136`;
2026-10-25, the eight rendering runs recorded at `80c4493b`.
