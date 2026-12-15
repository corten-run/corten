// @ts-check
// The marks in a page that only the whole runtime acts on (dist/corten.js): a live fragment, a page
// or a part to read again, a part waiting to be read, and the preload of the module that reads it.
// The server gives a page whose render draws one the whole runtime. One that it did not see (raw
// HTML, an app's own `Attrs`, a component's own attribute) is found by the handlers runtime as it
// starts, which then loads the whole runtime and hands the page to it (corten.js, `HANDOVER`), and
// by the checks `corten dev` serves (dev.js) when a script draws one later.
// scripts/marks.test.mjs holds every `data-corten-` name in the runtime's sources and the crate's to
// one of these two lists, so a mark the whole runtime acts on is not missed here.
export const WHOLE_ONLY = "corten-live,[data-corten-read-again],template[data-corten-read-now],[data-corten-part],[data-corten-read-failed]";

// The marks only navigation reads (the parts of a page a swap puts in place). A page with the
// handlers runtime loads each page whole, as without JavaScript, which needs none of them.
export const NAVIGATION_ONLY = ["data-corten-page", "data-corten-head", "data-corten-style"];
