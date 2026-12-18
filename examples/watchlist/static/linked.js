// A module at the top of the static directory, which no page loads: the smoke imports it to see
// that Corten serves it with `corten/views` and `corten` named by URLs the browser resolves, the
// same modules the page's own scripts get (scripts/smoke/modules.mjs). The watchlist has no typed
// events, so it serves no `corten/events` to import.
export * as views from "corten/views";
export * as runtime from "corten";
