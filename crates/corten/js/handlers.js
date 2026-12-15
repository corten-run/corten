// @ts-check
// The runtime of a page that says `<Corten handlers />` (`corten::script::Runtime`): handlers,
// refs, `keep()` and views, with no navigation, form submits, patches, live fragments, feeds or
// part reads, so its links and forms work as plain HTML. The page's scripts are served linked to
// it (corten-handlers/), so the page never loads the rest. Built by scripts/build-js.mjs into
// dist/handlers.js with `FULL` false (full.js), which drops the rest of corten.js. Its exports are
// `corten::script::HANDLERS_EXPORTS`, which a test holds to the build. On a page with a mark only the
// whole runtime acts on (marks.js), it loads the whole runtime and hands the page to it.
export { keep, ready } from "./corten.js";
