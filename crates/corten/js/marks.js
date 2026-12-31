// @ts-check
// The marks in a page that only the whole runtime acts on (dist/corten.js): a live fragment, a page
// or a part to read again, a part waiting to be read, and the preload of the module that reads it.
// The server gives a page whose render draws one the whole runtime. One that it did not see (raw
// HTML, an app's own `Attrs`, a component's own attribute) is found by the handlers runtime as it
// starts, which then loads the whole runtime and hands the page to it (corten.js, `HANDOVER`), and
// by the checks `corten dev` serves (dev.js) when a script draws one later.
// scripts/checks/marks.test.mjs holds every `data-corten-` name in the runtime's sources and the crates to
// these lists, and every attribute, custom element, `<meta>` name and `corten:` event the whole
// build acts on and the handlers build does not to one of the three, so none is missed here.
export const WHOLE_ONLY = "corten-live,[data-corten-read-again],template[data-corten-read-now],[data-corten-part],[data-corten-read-failed]";

// The marks only navigation, prefetch and scroll keeping read: the parts of a page a swap puts in
// place, the shell's key and who its layout's reads found, the current link's ranking among others
// (the server marks the current link on a whole page), and a link's or form's way of being
// followed. A page with the handlers runtime loads each page whole, as without JavaScript, which
// needs none of them.
export const NAVIGATION_ONLY = [
  "data-corten-page", "data-corten-head", "data-corten-style", "corten-shell", "corten-callers",
  "data-nav", "data-nav-group", "data-nav-order", "data-nav-also", "data-no-prefetch", "data-reload", "data-keep-place",
];

// What works as plain HTML on a page that loads each page whole: a `data-patch` form submits as a
// document; a patch's own marks (`data-append`, `data-remove`) and the values a patch's markup
// brings (`data-vars`, which a whole page brings in its style block) come only in answers the
// handlers runtime never asks for; `data-from` is only on a part to read again, which WHOLE_ONLY
// finds by its `data-corten-read-again`; and `corten:error` and `corten:progress` are events of
// requests the handlers runtime does not make. Not read by any runtime; the test reads it.
export const PLAIN_HTML = ["data-patch", "data-append", "data-remove", "data-vars", "data-from", "corten:error", "corten:progress"];
