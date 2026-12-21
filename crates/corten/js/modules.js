// @ts-check
// The script modules the runtime has, by name. A module of its own so the build for a document
// that holds its scripts inline (embed.js) can put that document's modules in it: the runtime
// exports nothing that does.
/** Script modules by name, once imported. @type {Map<string, Record<string, unknown>>} */
export const modules = new Map();
