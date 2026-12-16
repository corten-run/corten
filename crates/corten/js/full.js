// Whether this build is the whole runtime. For type checks and tools that read the source alone:
// scripts/build-js.mjs removes this import and defines `FULL` itself, true for dist/corten.js and
// false for dist/handlers.js, so the minifier drops what only the whole runtime runs (navigation,
// form submits, patches, live fragments, feeds and part reads) from the handlers runtime.
export const FULL = true;
