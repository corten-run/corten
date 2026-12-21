// Whether this build is the whole runtime. For type checks and tools that read the source alone:
// scripts/build-js.mjs removes this import and defines `FULL` itself, true for dist/corten.js and
// false for dist/handlers.js, so the minifier drops what only the whole runtime runs (navigation,
// form submits, patches, live fragments, feeds and part reads) from the handlers runtime.
export const FULL = true;
// Whether this build is for a document that holds its scripts inline (an MCP App's, embed.js): the
// same removal, with `EMBED` true for dist/embed.js alone. Such a document's modules are put in by
// its one script, never imported by URL, and it hands the page to no other runtime.
export const EMBED = false;
