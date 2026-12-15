// A module at the top of the static directory, which no page loads: the smoke imports it to see
// that Corten serves it with `corten/events` and `corten/views` named by URLs the browser
// resolves, the same modules the page's scripts get (scripts/smoke/modules.mjs).
export * as events from "corten/events";
export * as views from "corten/views";
