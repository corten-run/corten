# <a id="choice-patch-address"></a>**A patch never changes the address; the app does, from the part the patch draws.**

[Back to the design index](../design.md#choices)

A GET `data-patch` filter whose part is the page at another address puts that address in the
bar with `history.replaceState` in the part's own `on:connect`, given only when it answers a
patch ([the guide](../guide/requests-and-forms.md#a-filter-that-redraws-one-part)). The handler
runs once the part is on screen, so an answer that fails, or that comes after the user left
for another page, leaves the address alone. It is the call corten-ui's sorted rows, tabs and
choices already make. It replaces the entry rather than pushing one. An app has asked for Back
to undo a patched filter without the page's read
([#2104 A GET data-patch form marked data-address cannot add a history entry that Back answers from the patch it holds](https://github.com/corten-run/corten/issues/2104)):
a pushed entry lost an unsent draft, could erase the Forward entry and still read the whole
page on Back. A plain GET form gives an entry for each filter, at the cost of that read.

Not chosen: a mark on the form that has the runtime change the address once it has drawn the
answer ([#1525 A GET data-patch form marked data-address puts the address it asked for in history](https://github.com/corten-run/corten/pull/1525),
[#2110 Put a data-address form's GET address in place of the history entry's once its patch is drawn](https://github.com/corten-run/corten/pull/2110)).
The runtime cannot carry the state an app keeps on the entry with the Navigation API across
a replace without a race with the app's own listeners, and trying cost every app about a
tenth more compressed runtime. The app knows whether it keeps such state, and can set it
again. Nor a real navigation answered with the part alone: a navigation commits its address
before its answer is read unless `precommitHandler` holds it, which loses the same state.

A limit follows: a write sent before the filter's answer that is answered after it draws its
own, older part, as any two patches of one part do.

Stands on: platform (`replaceState` drops the entry's Navigation API state, and copying it
across a replace races app listeners, in Chromium, Firefox and WebKit); measured (the runtime
of [#2110](https://github.com/corten-run/corten/pull/2110), its size recorded there); reasoned
(`on:connect` runs after the patch is in the page); bet (few apps keep Navigation API state on
a page with such a filter); value (one pattern for behavior, Values 6).

Revisit when: a browser API replaces an entry's URL and keeps its state; or a design for a
pushed entry settles the problems above without adding to the runtime every page loads.

Last checked: 2026-12-23, at `c301b6a4fc`, with `patchAddress` in `scripts/smoke/patches.mjs`
in Chromium 161.0.8219.4, Firefox 162.0.1 and WebKit 27.2 (Playwright 1.66.1); 2026-12-17, the
state races in Chromium 160.0.8195.19, Firefox 162.0 and WebKit 27.2, as recorded on
[#1406 A GET data-patch form redraws the page's part for a new address but leaves the old address, so a filter is lost on reload and the page's other links keep the old one](https://github.com/corten-run/corten/issues/1406).
