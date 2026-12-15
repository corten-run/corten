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
import { NAVIGATION_ONLY, WHOLE_ONLY } from "../crates/corten/js/marks.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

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

test("only the handlers runtime carries the list: a page that loads the whole runtime pays nothing for it", () => {
  const dist = join(root, "crates", "corten", "js", "dist");
  assert.ok(readFileSync(join(dist, "handlers.js"), "utf8").includes(WHOLE_ONLY), "dist/handlers.js looks for the marks");
  assert.ok(!readFileSync(join(dist, "corten.js"), "utf8").includes(WHOLE_ONLY), "dist/corten.js does not");
});
