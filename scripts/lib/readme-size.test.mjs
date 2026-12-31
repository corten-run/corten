import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { article, gzipped, keep, keepSiteSize, phrase } from "./readme-size.mjs";

test("the site follows the size the README kept, including its rounding tolerance", () => {
  const site = "Corten's runtime, 16.7 KB gzipped, which swaps pages";
  const readme = keep("A 16.7 KB (gzip) runtime", 17208, false).text;
  assert.equal(readme, "A 16.8 KB (gzip) runtime");
  assert.ok(keepSiteSize(site, readme, true).error);
  const updated = keepSiteSize(site, readme, false).text;
  assert.equal(updated, site.replace("16.7", "16.8"));
  assert.equal(keepSiteSize(updated, readme, true).text, updated);
  for (const bad of ["", site + site]) assert.ok(keepSiteSize(bad, readme, false).error);
  // A zlib difference within the tolerance must not put the displays on opposite sides of a step.
  const rounded = keep("An 11.1 KB (gzip) runtime", Math.round(11.05 * 1024) - 10, false).text;
  assert.equal(keepSiteSize(site, rounded, false).text, site.replace("16.7", "11.1"));
});

test("the article is the one the number is read with", () => {
  for (const [kb, want] of [["1.5", "A"], ["8.4", "An"], ["11.2", "An"], ["12.5", "A"], ["18.0", "An"], ["80.0", "An"], ["110.0", "A"], ["118.0", "A"]]) {
    assert.equal(article(kb), want, kb);
  }
});

test("a build writes the phrase and a check holds the README to it", () => {
  const readme = "- **Fast.** A 5.3 KB (gzip) runtime; more.\n";
  const bytes = 11 * 1024; // "An 11.0"
  assert.equal(keep(readme, bytes, false).text, "- **Fast.** An 11.0 KB (gzip) runtime; more.\n");
  assert.match(keep(readme, bytes, true).error ?? "", /says "A 5.3 KB \(gzip\) runtime"/);
  assert.equal(keep("An 11.0 KB (gzip) runtime", bytes, true).error, undefined);
  assert.ok(keep("An 11.1 KB (gzip) runtime", bytes, true).error, "0.1 KB above fails");
  assert.ok(keep("A 10.9 KB (gzip) runtime", bytes, true).error, "0.1 KB below fails");
  assert.ok(keep("A 11.0 KB (gzip) runtime", bytes, true).error, "the wrong article fails");
});

test("a number another zlib could round to passes, and is left as it is", () => {
  const bytes = Math.round(11.05 * 1024) - 10; // rounds to 11.0; 32 bytes more rounds to 11.1
  assert.equal(phrase(bytes), "An 11.0 KB (gzip) runtime");
  const readme = "An 11.1 KB (gzip) runtime";
  assert.equal(keep(readme, bytes, true).error, undefined);
  assert.equal(keep(readme, bytes, false).text, readme, "a build does not flip it back");
  // Two builds on either side of a step, each written after the other: the README stays.
  const [low, high] = [Math.round(11.05 * 1024) - 16, Math.round(11.05 * 1024) + 16];
  assert.notEqual(phrase(low), phrase(high));
  for (const [first, second] of [[low, high], [high, low]]) {
    const written = /** @type {string} */ (keep("A 1.0 KB (gzip) runtime", first, false).text);
    assert.equal(keep(written, second, false).text, written, `${first} then ${second}`);
  }
});

test("a README without the phrase, with two, or with a malformed number, is refused", () => {
  for (const readme of ["A 11..2 KB (gzip) runtime", "A . KB (gzip) runtime", "DATA 11.0 KB (gzip) runtime", "An 11.0 KB (gzip)\nruntime", "An 11.0 KB (brotli) runtime", "An 11.0 KB (gzip) runtime, An 11.0 KB (gzip) runtime"]) {
    assert.ok(keep(readme, 11 * 1024, true).error, readme);
    assert.ok(keep(readme, 11 * 1024, false).error, readme);
  }
});

test("the phrase is the runtime's gzip size in KB of 1,024 bytes", () => {
  assert.equal(phrase(gzipped(new Uint8Array(0))), "A 0.0 KB (gzip) runtime");
});

test("build-js writes the site size and checks it without writing", (t) => {
  const root = fileURLToPath(new URL("../../", import.meta.url));
  // Under target so the copied script resolves the checkout's pinned tools without a second install.
  const target = join(root, "target");
  mkdirSync(target, { recursive: true });
  const dir = mkdtempSync(join(target, "site-runtime-size-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const path of ["scripts/lib", "examples/corten-site/src", "docs/guide", "skills/corten/references"]) mkdirSync(join(dir, path), { recursive: true });
  for (const file of ["build-js.mjs", "lib/readme-size.mjs", "lib/module-sizes.mjs"]) cpSync(join(root, "scripts", file), join(dir, "scripts", file));
  // The command wiring is under test, not minifier performance. Build tiny modules once.
  const js = "crates/corten/js";
  mkdirSync(join(dir, js, "dist"), { recursive: true });
  for (const name of readdirSync(join(root, js, "dist")).filter((n) => n.endsWith(".js"))) {
    writeFileSync(join(dir, js, name), "export function example() { return 1; }");
  }
  const readme = join(dir, "README.md");
  writeFileSync(readme, "A 99.0 KB (gzip) runtime.");
  const site = join(dir, "examples/corten-site/src/surface.rs");
  const stale = "Corten's runtime, 99.0 KB gzipped";
  writeFileSync(site, stale);
  const build = (...args) => spawnSync(process.execPath, ["scripts/build-js.mjs", ...args], { cwd: dir, encoding: "utf8", timeout: 60000 });
  const repaired = build();
  assert.equal(repaired.status, 0, repaired.stderr);
  const [, kb] = /\bAn? (\d+\.\d) KB \(gzip\) runtime/.exec(readFileSync(readme, "utf8"));
  assert.notEqual(kb, "99.0");
  assert.equal(readFileSync(site, "utf8"), `Corten's runtime, ${kb} KB gzipped`);
  writeFileSync(site, stale);
  const checked = build("--check");
  assert.equal(checked.status, 1, checked.stderr);
  assert.match(checked.stderr, /surface\.rs: expected/);
  assert.equal(readFileSync(site, "utf8"), stale);
});
