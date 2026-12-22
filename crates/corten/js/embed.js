// @ts-check
// The runtime of a document that holds its styles and scripts inline: a view an agent tool serves
// to an MCP Apps host (`agent::Ui::view`), which frames it on another origin where nothing of the
// app's can be fetched. It is the handlers runtime (handlers.js: handlers, refs, `keep()`), with
// `corten/host` in it, since the host shows nothing until the view's handshake.
// scripts/build-js.mjs builds it with `EMBED` true (full.js) into dist/embed.js as an expression,
// not a module: the document's one script starts with it, then puts in each of the view's script
// modules, in a function of its own, by `register`. That function is in the script's scope alone,
// so nothing else in the document can put a module in.
import { modules } from "./modules.js";
export { keep, ready } from "./corten.js";
export { call, context, openLink, shown } from "./host.js";

/**
 * Puts in a script module of the document's, by the name its markup calls it (`data-on`).
 * @param {string} name @param {Record<string, unknown>} exports
 */
export const register = (name, exports) => void modules.set(name, exports);
