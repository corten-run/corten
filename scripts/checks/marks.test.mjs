// The marks only the whole runtime acts on (crates/corten/js/marks.js), which the handlers runtime
// looks for as it starts and hands the page to the whole runtime when it finds one: every mark the
// runtime reads or Corten writes is listed there, as one only the whole runtime acts on or one only
// navigation reads, so a new one is not missed. And the list costs a page that loads the whole
// runtime nothing: only the handlers runtime has it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { NAVIGATION_ONLY, PLAIN_HTML, WHOLE_ONLY } from "../../crates/corten/js/marks.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");

/** Each file under `dir` (not `dist`) whose name ends in `ext`. @param {string} dir @param {string} ext @returns {string[]} */
const files = (dir, ext) =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "dist" ? [] : files(path, ext);
    return name.endsWith(ext) ? [path] : [];
  });

const sources = [
  ...files(join(root, "crates", "corten", "js"), ".js"),
  ...files(join(root, "crates", "corten", "src"), ".rs"),
  ...files(join(root, "crates", "corten-macros", "src"), ".rs"),
  ...files(join(root, "crates", "corten-ui", "src"), ".rs"),
];

test("every data-corten- mark in the runtime and the crates is one only the whole runtime acts on or one only navigation reads", () => {
  const listed = new Set([...WHOLE_ONLY.matchAll(/\[(data-corten-[a-z-]+)/g)].map((m) => m[1]));
  /** @type {Map<string, string>} */
  const found = new Map();
  for (const path of sources) {
    for (const [name] of readFileSync(path, "utf8").matchAll(/data-corten-[a-z]+(?:-[a-z]+)*/g)) found.set(name, path);
  }
  assert.ok(found.size >= 5, `found ${[...found.keys()]}`);
  const missed = [...found].filter(([name]) => !listed.has(name) && !NAVIGATION_ONLY.includes(name));
  assert.deepEqual(missed, [], "list each in crates/corten/js/marks.js");
  for (const name of NAVIGATION_ONLY) assert.ok(!listed.has(name), `${name} is in both lists`);
  assert.match(WHOLE_ONLY, /(^|,)corten-live(,|$)/, "a live fragment is the whole runtime's");
});

const dist = join(root, "crates", "corten", "js", "dist");

/**
 * What a build acts on, read from its text: each `data-` attribute name, each custom element it
 * defines, each `<meta>` name it reads and each `corten:` event it names in a string.
 * @param {string} text
 * @returns {Set<string>}
 */
const actsOn = (text) =>
  new Set([
    ...[...text.matchAll(/data-[a-z]+(?:-[a-z]+)*/g)].map((m) => m[0]),
    ...[...text.matchAll(/customElements\.define\(\s*["'`]([a-z]+(?:-[a-z]+)+)["'`]/g)].map((m) => m[1]),
    ...[...text.matchAll(/meta\[name=\\?["']([a-z]+(?:-[a-z]+)*)\\?["']\]/g)].map((m) => m[1]),
    ...[...text.matchAll(/["'`](corten:[a-z]+(?:-[a-z]+)*)["'`]/g)].map((m) => m[1]),
  ]);

/** What the whole build acts on and the handlers build does not, in none of the three lists. @param {string} whole @param {string} handlers */
const unlisted = (whole, handlers) => {
  const light = actsOn(handlers);
  const named = (/** @type {string} */ name) =>
    NAVIGATION_ONLY.includes(name) || PLAIN_HTML.includes(name) || WHOLE_ONLY.split(",").some((part) => part === name || part.includes(`[${name}]`));
  return [...actsOn(whole)].filter((name) => !light.has(name) && !named(name)).sort();
};

test("everything the whole runtime acts on and the handlers runtime does not is one it hands over for, one only navigation reads, or one that works as plain HTML", () => {
  const whole = readFileSync(join(dist, "corten.js"), "utf8");
  const handlers = readFileSync(join(dist, "handlers.js"), "utf8");
  assert.ok(actsOn(whole).size >= 30, `read ${[...actsOn(whole)]}`);
  assert.deepEqual(unlisted(whole, handlers), [], "list each in crates/corten/js/marks.js, or act on it in the handlers runtime");
  // A form's empty submit key, which the handlers runtime once left empty (its forms then posted
  // no key and were refused): the check finds a mark the handlers build drops.
  assert.deepEqual(unlisted(whole, handlers.replaceAll("data-submit", "data-x")), ["data-submit"]);
  const all = [...NAVIGATION_ONLY, ...PLAIN_HTML];
  assert.equal(new Set(all).size, all.length, "a name is in one list");
});
test("only the handlers runtime carries the list: a page that loads the whole runtime pays nothing for it", () => {
  assert.ok(readFileSync(join(dist, "handlers.js"), "utf8").includes(WHOLE_ONLY), "dist/handlers.js looks for the marks");
  assert.ok(!readFileSync(join(dist, "corten.js"), "utf8").includes(WHOLE_ONLY), "dist/corten.js does not");
});
