// @ts-check
// The runtime of a page that can reach only handlers and views: no form, link, `<corten-live>` or
// part to read in its markup, and no script of it that imports more from "corten" than these
// names or can make what only the whole runtime acts on. Corten serves it in place of the whole
// runtime to such a page alone, decided as the page renders (`corten::script::Runtime`), and maps
// "corten" to it there, so the page never loads the rest: nothing is loaded on first use. Built by
// scripts/build-js.mjs into dist/handlers.js with `FULL` false (full.js), which drops the rest of
// corten.js. Its exports are `corten::script::HANDLERS_EXPORTS`, which a test holds to the build.
export { keep, ready } from "./corten.js";
