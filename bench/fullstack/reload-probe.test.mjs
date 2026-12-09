import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { EventEmitter } from "node:events";
import fs, { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmdirSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { expectedShelf, fixturePath, heading, headingEdit, nextConfig, observePairedSave, pair, pairedCheckout, pairedToolVersions, pairOrder, sourceEdit, verifyShelf, withPairedCheckout, withPairedReceipt, withPairedSaves } from "./paired-reload-input.mjs";
import { linkedProbeGit, observeSave, probeHeadings, probeSourcePath, replaceProbeSource, watchDevStream, watchlistSource, withProbeCleanup, withProbeLock, withProbePage } from "./reload-probe.mjs";

test("paired reload changes the same visible heading in each real home view and nothing else", () => {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url));
  const [corten, next] = pair;
  assert.equal(JSON.parse(read("examples/card-market/locales/en.json")).home.title, heading);
  assert.equal(JSON.parse(read(fixturePath)).item_5.title, "Card Name 5");
  for (const [input, literal] of [[corten, '"'], [next, ""]]) {
    const before = read(input.path);
    const sample = probeHeadings(heading)(0);
    const saved = headingEdit(input, before)(sample);
    const anchor = Buffer.from(input.anchor);
    const replacement = Buffer.from(`<h1>${literal}${sample}${literal}</h1>`);
    const at = before.indexOf(anchor);
    assert.ok(at >= 0);
    assert.deepEqual(saved, Buffer.concat([before.subarray(0, at), replacement, before.subarray(at + anchor.length)]));
    assert.throws(() => headingEdit(input, Buffer.alloc(0)), /exactly one/);
    assert.throws(() => headingEdit(input, Buffer.concat([before, anchor])), /exactly one/);
    assert.throws(() => headingEdit(input, before)('Not <text>'), /plain ASCII/);
  }
  assert.deepEqual([1, 2, 3, 4].map((run) => pairOrder(run).map(({ app }) => app)), [
    ["corten", "nextjs"], ["nextjs", "corten"], ["corten", "nextjs"], ["nextjs", "corten"],
  ]);
});

test("paired reload refuses shared or unequal measurement slots before accessing the checkout", () => {
  const script = new URL("./paired-reload.mjs", import.meta.url);
  for (const args of [["1234", "01234"], ["1234", "65536"], ["1234", "5678", "3"], ["1234", "5678", "2", "extra"]]) {
    assert.throws(() => execFileSync(process.execPath, [fileURLToPath(script), ...args], { timeout: 5000, stdio: "pipe" }),
      /Usage: node bench\/fullstack\/paired-reload\.mjs/);
  }
});

function pairedGitFixture(t, overrides = {}) {
  const dir = mkdtempSync(join(tmpdir(), "corten-paired-checkout-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const primary = join(dir, "primary"), linked = join(dir, "linked");
  const other = "next.config.ts";
  const files = {
    [nextConfig]: "{}\n", [other]: "export default {};\n", [fixturePath]: "{}\n", "Cargo.lock": "version = 4\n",
    ".node-version": "26.13.1\n",
    "bench/fullstack/apps/nextjs/package-lock.json": "{}\n",
    ...Object.fromEntries(pair.map((input) => [input.path, `${input.anchor}\n`])),
    ...overrides,
  };
  for (const [path, content] of Object.entries(files)) {
    const file = join(primary, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  const env = fixtureGitEnv();
  const git = (args) => execFileSync("git", args, { cwd: primary, env, encoding: "utf8", timeout: 5000 }).trim();
  git(["init", "--quiet"]);
  git(["config", "core.autocrlf", "false"]);
  git(["add", "--", ...Object.keys(files)]);
  git(["-c", "user.name=Probe test", "-c", "user.email=probe@example.invalid", "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "test"]);
  git(["worktree", "add", "--quiet", "--detach", linked]);
  return { primary, linked, checkout: linkedProbeGit(linked, env), commit: git(["rev-parse", "HEAD"]), files, other };
}

test("paired reload checks its version pin and installed tool manifests before reporting versions", (t) => {
  const root = mkdtempSync(join(tmpdir(), "corten-paired-tools-"));
  t.after(() => rmSync(root, { recursive: true }));
  const nextDir = "bench/fullstack/apps/nextjs";
  const manifest = join(root, nextDir, "node_modules/next/package.json");
  mkdirSync(dirname(manifest), { recursive: true });
  const source = (path) => readFileSync(new URL(`../../${path}`, import.meta.url));
  const harness = JSON.parse(source("package-lock.json"));
  const nextLock = JSON.parse(source(`${nextDir}/package-lock.json`));
  const node = `v${source(".node-version").toString().trim()}`;
  const next = nextLock.packages["node_modules/next"].version;
  const tracked = (path) => ({ bytes: path === "package-lock.json"
    ? Buffer.from(JSON.stringify(harness)) : source(path) });
  const capture = () => pairedToolVersions(root, tracked, node);
  assert.throws(() => pairedToolVersions(root, tracked, "v0.0.0"), /needs the Node version in .node-version/);
  assert.throws(capture, /installed next manifest does not match/);

  writeFileSync(manifest, JSON.stringify({ name: "next", version: next }));
  const observed = capture();
  assert.equal(observed.node, node);
  assert.equal(observed.next, next);
  assert.equal(observed.playwrightTest, harness.packages["node_modules/@playwright/test"].version);
  assert.equal(observed.playwright, harness.packages["node_modules/playwright"].version);
  assert.equal(observed.playwrightCore, harness.packages["node_modules/playwright-core"].version);
  assert.match(observed.harnessLockSha256, /^[0-9a-f]{64}$/);

  writeFileSync(manifest, JSON.stringify({ name: "next", version: "0.0.0" }));
  assert.throws(capture, /installed next manifest does not match/);
  writeFileSync(manifest, JSON.stringify({ name: "next", version: next }));
  delete harness.packages["node_modules/playwright-core"];
  assert.throws(capture, /installed playwright-core manifest does not match/);
});

test("paired reload reads the exact root Node pin through linked-checkout source checks", async (t) => {
  const { linked, checkout, files } = pairedGitFixture(t);
  await withPairedCheckout(linked, checkout, async ({ tracked }) => {
    assert.equal(tracked(".node-version").bytes.toString("utf8"), files[".node-version"]);
    assert.throws(() => tracked(".git/config"), /repository-relative probe input path/);
  });
});

test("paired reload withholds a receipt if the installed toolchain changes during sampling", async (t) => {
  const nextDir = "bench/fullstack/apps/nextjs";
  const appLock = `${nextDir}/package-lock.json`;
  const source = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const { linked, checkout, files } = pairedGitFixture(t, {
    ".node-version": source(".node-version"),
    "package-lock.json": source("package-lock.json"),
    [appLock]: source(appLock),
  });
  const node = `v${files[".node-version"].trim()}`;
  const next = JSON.parse(files[appLock]).packages["node_modules/next"].version;
  const manifest = join(linked, nextDir, "node_modules/next/package.json");
  const lock = join(linked, ".paired-reload");
  mkdirSync(dirname(manifest), { recursive: true });
  const install = (version) => writeFileSync(manifest, JSON.stringify({ name: "next", version }));
  let samples = 0;
  const run = (nextVersion) => withProbeLock(lock, (owned) =>
    withPairedReceipt(linked, checkout, node, async ({ tracked }, versions) => {
      assert.equal(versions.next, next);
      const [corten, nextSite] = pair.map((input) => {
        const { file, bytes } = tracked(input.path);
        return sourceEdit(input, bytes, () => file, owned);
      });
      return withPairedSaves(corten, nextSite, async () => {
        corten.save("Corten sample");
        nextSite.save("Next sample");
        samples++;
        if (nextVersion) install(nextVersion);
        return [12, 34];
      });
    }));
  await assert.rejects(run(), /installed next manifest does not match/);
  assert.equal(samples, 0, "a refused installation cannot start sampling");
  install(next);
  assert.deepEqual(await run(), [12, 34]);
  await assert.rejects(run("0.0.0"), /installed next manifest does not match/);
  assert.equal(samples, 2, "the changed installation should refuse only after sampling");
  for (const { path } of pair) assert.equal(readFileSync(join(linked, path), "utf8"), files[path]);
  assert.equal(existsSync(lock), false);
});

test("paired reload admits only an unstaged Next config rewrite in the linked checkout", (t) => {
  const { linked, checkout, commit, files, other } = pairedGitFixture(t);
  assert.equal(pairedCheckout(checkout), commit);
  writeFileSync(join(linked, nextConfig), '{"include": [".next/types/**/*.ts"]}\n');
  writeFileSync(join(linked, "untracked-build-output.txt"), "not part of tracked source");
  assert.equal(pairedCheckout(checkout), commit);

  const changed = /has tracked changes other than/;
  writeFileSync(join(linked, other), "export default { reactStrictMode: false };\n");
  assert.throws(() => pairedCheckout(checkout), changed);
  writeFileSync(join(linked, other), files[other]);
  checkout(["add", "--", nextConfig]);
  assert.throws(() => pairedCheckout(checkout), changed);
  // Even if the worktree would match HEAD, the staged update is still different.
  writeFileSync(join(linked, nextConfig), files[nextConfig]);
  assert.throws(() => pairedCheckout(checkout), changed);
  checkout(["add", "--", nextConfig]);
  assert.equal(pairedCheckout(checkout), commit);

  for (const flag of ["assume-unchanged", "skip-worktree"]) {
    checkout(["update-index", `--${flag}`, "--", other]);
    writeFileSync(join(linked, other), "export default { reactStrictMode: false };\n");
    assert.throws(() => pairedCheckout(checkout), /hidden or unmerged index paths/);
    checkout(["update-index", `--no-${flag}`, "--", other]);
    writeFileSync(join(linked, other), files[other]);
  }
  assert.equal(pairedCheckout(checkout), commit);
});

test("paired reload checks tracked source even if the Git filesystem monitor missed the edit", (t) => {
  const { linked, checkout, other } = pairedGitFixture(t);
  writeFileSync(join(linked, "fsmonitor.sh"), "#!/bin/sh\nprintf '%s\\0' token\n", { mode: 0o755 });
  checkout(["config", "core.fsmonitor", "./fsmonitor.sh"]);
  checkout(["config", "core.fsmonitorHookVersion", "2"]);
  const status = ["status", "--porcelain=v2", "--untracked-files=no"];
  checkout(status);
  checkout(["update-index", "--fsmonitor-valid", "--", other]);
  writeFileSync(join(linked, other), "export default { reactStrictMode: false };\n");
  assert.equal(checkout(status), "", "ordinary Git status should miss the fixture change");
  assert.throws(() => pairedCheckout(checkout), /has tracked changes other than/);
});

test("paired reload checks contents when the size and modification time did not change", (t) => {
  const { linked, checkout, other } = pairedGitFixture(t);
  const file = join(linked, other);
  const stamp = new Date("2020-01-01T00:00:00.000Z");
  utimesSync(file, stamp, stamp);
  checkout(["config", "core.trustctime", "false"]);
  checkout(["config", "core.checkStat", "minimal"]);
  checkout(["update-index", "--refresh"]);
  const clean = statSync(file);
  writeFileSync(file, "export default [];\n");
  utimesSync(file, stamp, stamp);
  const changed = statSync(file);
  assert.equal(changed.size, clean.size);
  assert.equal(changed.mtimeMs, clean.mtimeMs);
  assert.equal(checkout(["status", "--porcelain=v2"]), "", "ordinary Git status should miss the fixture change");
  assert.throws(() => pairedCheckout(checkout), /has tracked changes other than/);
});

for (const name of ["hide-change", "unset", "unspecified"]) {
  test(`paired reload refuses the Git clean filter ${name} that would hide a tracked source change`, (t) => {
    const { primary, linked, checkout, other } = pairedGitFixture(t);
    const content = Buffer.from("export default { reactStrictMode: false };\n");
    writeFileSync(join(linked, other), content);
    writeFileSync(join(primary, ".git", "info", "attributes"), `${other} filter=${name}\n`);
    checkout(["config", `filter.${name}.clean`, "printf 'export default {};\\n'"]);
    assert.equal(checkout(["hash-object", `--path=${other}`, "--stdin"], content), checkout(["rev-parse", `HEAD:${other}`]));
    assert.throws(() => pairedCheckout(checkout), /content-transforming Git attributes/);
  });
}

test("paired reload distinguishes untracked output from an intent-to-add index entry", (t) => {
  const { linked, checkout, commit } = pairedGitFixture(t);
  const newPath = "late-source.ts";
  writeFileSync(join(linked, newPath), "export default {};\n");
  assert.equal(pairedCheckout(checkout), commit);
  checkout(["add", "--intent-to-add", "--", newPath]);
  assert.throws(() => pairedCheckout(checkout), /has tracked changes other than/);
});

test("paired reload preserves its source refusal when temporary index cleanup fails", (t) => {
  const { linked, checkout, other } = pairedGitFixture(t);
  writeFileSync(join(linked, other), "export default { reactStrictMode: false };\n");
  const remove = rmSync;
  const failure = new Error("temporary index cleanup failed");
  const hook = t.mock.method(fs, "rmSync", (dir, options) => {
    remove(dir, options);
    if (String(dir).startsWith(join(tmpdir(), "corten-paired-index-"))) throw failure;
  });
  syncBuiltinESMExports();
  try {
    assert.throws(() => pairedCheckout(checkout), (error) => {
      assert.ok(error instanceof AggregateError);
      assert.equal(error.errors[1], failure);
      assert.equal(error.errors[0], error.cause);
      assert.match(error.errors[0].message, /has tracked changes other than/);
      return true;
    });
  } finally {
    hook.mock.restore();
    syncBuiltinESMExports();
  }
});

test("paired reload binds its fixture to the named commit instead of replacement refs", async (t) => {
  const { linked, checkout, commit, files } = pairedGitFixture(t);
  const file = join(linked, fixturePath);
  writeFileSync(file, '{"replacement": true}\n');
  checkout(["add", "--", fixturePath]);
  const tree = checkout(["write-tree"]);
  const replacement = checkout(["-c", "user.name=Probe test", "-c", "user.email=probe@example.invalid",
    "commit-tree", tree, "-m", "replacement"]);
  checkout(["replace", commit, replacement]);
  writeFileSync(file, files[fixturePath]);
  checkout(["add", "--", fixturePath]);
  const replacedFixture = execFileSync("git", ["show", `${commit}:${fixturePath}`],
    { cwd: linked, env: fixtureGitEnv(), encoding: "utf8", timeout: 5000 });
  assert.equal(replacedFixture.trim(), '{"replacement": true}');
  await withPairedCheckout(linked, checkout, async ({ commit: stated, fixture }) => {
    assert.equal(stated, commit);
    assert.equal(fixture.toString("utf8"), files[fixturePath]);
  });
});

test("paired reload restores both sources and withholds samples when checked inputs change during the run", async (t) => {
  const { linked, checkout, files, other } = pairedGitFixture(t);
  const lock = join(linked, ".paired-reload");
  const samples = [1, 2];
  const run = (changedPath) => withProbeLock(lock, (owned) =>
    withPairedCheckout(linked, checkout, async ({ tracked }) => {
      const [corten, next] = pair.map((input) => {
        const { file, bytes } = tracked(input.path);
        return sourceEdit(input, bytes, () => file, owned);
      });
      return withPairedSaves(corten, next, async () => {
        corten.save("Corten sample");
        next.save("Next sample");
        if (changedPath) writeFileSync(join(linked, changedPath), "changed after admission\n");
        return samples;
      });
    }));
  assert.deepEqual(await run(), samples);
  for (const [path, error] of [[nextConfig, /build inputs changed/], [other, /has tracked changes other than/]]) {
    await assert.rejects(run(path), error);
    for (const input of pair) assert.equal(readFileSync(join(linked, input.path), "utf8"), files[input.path]);
    assert.equal(existsSync(lock), false);
    assert.equal(readFileSync(join(linked, path), "utf8"), "changed after admission\n");
    writeFileSync(join(linked, path), files[path]);
  }
});

test("a stalled shelf read rejects the pair and restores both edited sources", { timeout: 2000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-paired-reload-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const lock = join(dir, ".stage");
  const originals = pair.map((input) => Buffer.from(input.anchor));
  const paths = pair.map((input) => join(dir, input.app));
  paths.forEach((path, i) => writeFileSync(path, originals[i]));
  let didRead = false;
  const stalled = { evaluate: () => {
    didRead = true;
    return new Promise(() => {});
  } };
  await assert.rejects(withProbeLock(lock, async (owned) => {
    const [corten, next] = pair.map((input, i) => sourceEdit(input, originals[i], () => paths[i], owned));
    return withPairedSaves(corten, next, async () => {
      corten.save("First app update");
      next.save("Second app update");
      paths.forEach((path, i) => assert.notDeepEqual(readFileSync(path), originals[i]));
      await verifyShelf(stalled, [], "Next.js", 25, "http://fixture.invalid/");
      return [1, 2];
    });
  }), { name: "TimeoutError", message: "Reading the Next.js fixture shelf timed out" });
  assert.equal(didRead, true);
  paths.forEach((path, i) => assert.deepEqual(readFileSync(path), originals[i]));
  assert.equal(existsSync(lock), false);
});

const fixtureHome = "http://reload-fixture.invalid/";

async function withShelfPage(run) {
  return withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    await page.route(fixtureHome, (route) => route.fulfill({ contentType: "text/html", body: "<main></main>" }));
    await page.goto(fixtureHome);
    return run(page);
  });
}

test("the matched shelf checks actual item destinations", { timeout: 15_000 }, async () => {
  const home = fixtureHome;
  const shelf = [{ href: "/items/item_5", title: "Card Name 5" }];
  const card = '<a href="/items/item_5"><strong>Card Name 5</strong></a>';
  await withShelfPage(async (page) => {
    const extra = new URL("/items/item_6", home);
    await page.setContent(`<main>${card}<a href="${extra}"><strong>Extra item</strong></a></main>`);
    await assert.rejects(verifyShelf(page, shelf, "control", 5000, home), /did not render the matched fixture shelf/);
    await page.setContent(`<base href="https://elsewhere.invalid/"><main>${card}</main>`);
    await assert.rejects(verifyShelf(page, shelf, "control", 5000, home), /did not render the matched fixture shelf/);
    await page.setContent(`<main><a href="${new URL(shelf[0].href, home)}"><strong>Card Name 5</strong></a></main>`);
    await verifyShelf(page, shelf, "control", 5000, home);
  });
});

test("the matched shelf rejects a different fixture that still has Card Name 5", { timeout: 15_000 }, async () => {
  const expected = expectedShelf(readFileSync(new URL(`../../${fixturePath}`, import.meta.url)));
  assert.deepEqual(expected, [{ href: "/items/item_5", title: "Card Name 5" }]);
  await withShelfPage(async (page) => {
    const expectedCard = '<a href="/items/item_5"><strong>Card Name 5</strong></a>';
    await page.setContent(`<main>${expectedCard}</main>`);
    await verifyShelf(page, expected, "control", 5000, fixtureHome);
    await page.setContent(`<main>${expectedCard}<a href="/items/item_6"><strong>Extra item</strong></a></main>`);
    await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome), /did not render the matched fixture shelf/);
    const edit = { before: "Old", after: "New" };
    await page.setContent(`<main><h1>Old</h1><h1 hidden>New</h1>${expectedCard}</main>`);
    await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome, edit), /did not retain the edited heading/);
    await page.setContent(`<main><h1>New</h1><section hidden>${expectedCard}</section></main>`);
    await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome, edit), /did not render the matched fixture shelf/);
    await page.setContent('<main><h1>New</h1><a href="/items/item_5">Other text<strong hidden>Card Name 5</strong></a></main>');
    await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome, edit), /did not render the matched fixture shelf/);
    await page.setContent(`<main><h1>New</h1>${expectedCard}</main>`);
    await verifyShelf(page, expected, "control", 5000, fixtureHome, edit);
  });
});

test("inherited Git selectors cannot present a primary checkout as a linked worktree", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-reload-git-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const primary = join(dir, "primary"), linked = join(dir, "linked");
  mkdirSync(primary);
  const env = fixtureGitEnv();
  const git = (args, options = {}) => execFileSync("git", args, { cwd: primary, env, encoding: "utf8", timeout: 5000, ...options }).trim();
  git(["init", "--quiet"]);
  git(["-c", "user.name=Probe test", "-c", "user.email=probe@example.invalid", "-c", "commit.gpgsign=false", "commit", "--quiet", "--allow-empty", "-m", "test"]);
  git(["worktree", "add", "--quiet", "--detach", linked]);
  const verified = linkedProbeGit(linked, env);
  const poison = { ...env, GIT_DIR: verified(["rev-parse", "--path-format=absolute", "--git-dir"]), GIT_WORK_TREE: primary };
  const opts = { env: poison };
  assert.equal(git(["rev-parse", "--show-toplevel"], opts), git(["rev-parse", "--show-toplevel"]));
  assert.notEqual(git(["rev-parse", "--path-format=absolute", "--git-dir"], opts),
    git(["rev-parse", "--path-format=absolute", "--git-common-dir"], opts));
  assert.throws(() => linkedProbeGit(primary, poison), /inherited Git repository selectors/);
  assert.throws(() => linkedProbeGit(primary, env), /dedicated linked worktree/);
  for (const path of ["../foreign.rs", "/etc/config", "C:/repo/source.rs", "inside\\source.rs"]) {
    assert.throws(() => probeSourcePath(linked, path), /repository-relative/);
  }
  assert.deepEqual(readdirSync(primary), [".git"], "verification must not create a source or lock");
});

test("a redirected source directory is refused before making a lock or edit", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-reload-source-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const primary = join(dir, "primary"), linked = join(dir, "linked");
  const original = Buffer.from("Watchlist");
  for (const root of [primary, linked]) {
    const file = join(root, watchlistSource);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, original);
  }
  const file = probeSourcePath(linked);
  const sourceDir = dirname(file), outsideDir = dirname(join(primary, watchlistSource));
  rmSync(file);
  rmdirSync(sourceDir);
  symlinkSync(outsideDir, sourceDir, process.platform === "win32" ? "junction" : "dir");
  assert.deepEqual(readFileSync(file), original, "the existing heading and captured-file checks alone would pass");
  await assert.rejects(async () => {
    const target = probeSourcePath(linked);
    const lock = join(dirname(target), ".watchlist-reload");
    await withProbeLock(lock, async (owned) => replaceProbeSource(owned, target, original, Buffer.from("Not disposable")));
  }, /without redirected directories/);
  assert.deepEqual(readdirSync(outsideDir), ["home.rs"]);
  assert.deepEqual(readFileSync(join(primary, watchlistSource)), original);
});

test("stalled page creation closes the browser and releases source custody", { timeout: 1000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const lock = join(dir, ".stage");
  const opened = Promise.withResolvers();
  let closed = 0;
  const browser = { newPage: () => opened.promise, close: async () => { closed += 1; } };
  await assert.rejects(withProbeLock(lock, () => withProbePage(browser, 20, () => assert.fail("late page edit"))),
    /Opening the probe page timed out/);
  assert.equal(closed, 1);
  assert.equal(existsSync(lock), false);
  opened.resolve({});
  await new Promise((resolve) => setImmediate(resolve));
});

test("a restoration error remains visible when closing the browser also fails", async () => {
  const restoration = new Error("Failed to restore source");
  const closure = new Error("Failed to close browser");
  const browser = { newPage: async () => ({}), close: async () => { throw closure; } };
  await assert.rejects(withProbePage(browser, 1000, async () => { throw restoration; }),
    (error) => error instanceof AggregateError && error.cause === restoration &&
      error.errors.length === 2 && error.errors[0] === restoration && error.errors[1] === closure);
});

function onStageClose(t, afterClose, run) {
  let stageFd;
  const close = fs.closeSync;
  // Windows may refuse moving the directory or staged file until the writer closes it.
  const hook = t.mock.method(fs, "closeSync", (fd) => {
    close(fd);
    if (fd === stageFd) {
      stageFd = undefined;
      afterClose();
    }
  });
  syncBuiltinESMExports();
  try {
    return run((fd) => { stageFd = fd; });
  } finally {
    hook.mock.restore();
    syncBuiltinESMExports();
  }
}

test("staging preserves the live file on a partial write and does not replace an outside edit", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const stage = join(dir, ".stage");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited"), outside = Buffer.from("Outside");
  writeFileSync(file, original);
  const error = new Error("stage write failed");
  await withProbeLock(stage, async (lock) => {
    assert.throws(() => replaceProbeSource(lock, file, original, edited, (fd) => {
      writeFileSync(fd, "partial");
      assert.equal(statSync(join(stage, "next")).size, 7, "the write is in a hidden subdirectory");
      throw error;
    }), (err) => err === error);
    assert.deepEqual(readFileSync(file), original);
    assert.deepEqual(readdirSync(stage), []);
    assert.throws(() => replaceProbeSource(lock, file, original, edited, (fd, bytes) => {
      writeFileSync(fd, bytes);
      writeFileSync(file, outside);
    }), /changed outside this probe/);
    assert.deepEqual(readFileSync(file), outside);
    assert.deepEqual(readdirSync(stage), []);
    replaceProbeSource(lock, file, outside, edited);
    assert.deepEqual(readFileSync(file), edited);
  });
});

test("a failed close does not hide the staged write failure", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt"), lock = join(dir, ".stage");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited");
  const writeFailure = new Error("write failed"), closeFailure = new Error("close failed");
  writeFileSync(file, original);
  await withProbeLock(lock, async (owned) => {
    onStageClose(t, () => { throw closeFailure; }, (track) => {
      assert.throws(() => replaceProbeSource(owned, file, original, edited, (fd) => {
        track(fd);
        writeFileSync(fd, "partial");
        throw writeFailure;
      }), (error) => error instanceof AggregateError && error.cause === writeFailure &&
        error.errors[0] === writeFailure && error.errors[1] === closeFailure);
    });
    assert.deepEqual(readdirSync(lock), []);
  });
  assert.deepEqual(readFileSync(file), original);
});

test("a failed reload and an outside edit during restoration are both reported", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt"), lock = join(dir, ".stage");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited"), outside = Buffer.from("Outside");
  const timeout = new Error("The reload timed out");
  writeFileSync(file, original);
  await assert.rejects(withProbeLock(lock, (owned) => withProbeCleanup(async () => {
    replaceProbeSource(owned, file, original, edited);
    writeFileSync(file, outside);
    throw timeout;
  }, () => replaceProbeSource(owned, file, edited, original), "restoring the original source")), (error) => {
    assert.ok(error instanceof AggregateError);
    assert.equal(error.cause, timeout);
    assert.match(error.errors[1].message, /changed outside this probe/);
    return true;
  });
  assert.deepEqual(readFileSync(file), outside);
  assert.equal(existsSync(lock), false);
});

test("a concurrent probe does not acquire the source until the first releases it", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, ".stage");
  const released = Promise.withResolvers();
  const first = withProbeLock(path, () => released.promise);
  try {
    await assert.rejects(withProbeLock(path, () => assert.fail("overlapping probe")), { code: "EEXIST" });
    assert.ok(existsSync(path));
  } finally {
    released.resolve();
    await first;
  }
  assert.equal(existsSync(path), false);
  assert.equal(await withProbeLock(path, async () => "done"), "done");
});

test("a stale holder cannot stage, publish or clean up through a replacement lock", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited");
  const replaced = { message: "The source lock was replaced; leaving it alone" };
  writeFileSync(file, original);
  for (const when of ["before staging", "during staging"]) {
    const lock = join(dir, when), staged = join(lock, "next"), foreign = Buffer.from("Replacement stage");
    const replaceLock = () => {
      renameSync(lock, `${lock}.moved`);
      mkdirSync(lock);
    };
    await assert.rejects(withProbeLock(lock, async (owned) => {
      if (when === "before staging") {
        replaceLock();
        assert.throws(() => replaceProbeSource(owned, file, original, edited), replaced);
        assert.deepEqual(readdirSync(lock), [], "the stale holder did not even stage a file");
        writeFileSync(staged, foreign);
      } else {
        onStageClose(t, () => {
          replaceLock();
          writeFileSync(staged, foreign);
        }, (track) => {
          assert.throws(() => replaceProbeSource(owned, file, original, edited, (fd, bytes) => {
            writeFileSync(fd, bytes);
            track(fd);
          }), replaced);
        });
      }
    }), replaced);
    assert.deepEqual(readFileSync(file), original);
    assert.deepEqual(readFileSync(staged), foreign);
    if (when === "during staging") assert.deepEqual(readFileSync(join(`${lock}.moved`, "next")), edited);
  }
});

test("a replaced staged file is left alone under the same lock", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt"), lock = join(dir, ".stage");
  const staged = join(lock, "next"), moved = join(lock, "moved");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited"), foreign = Buffer.from("Replacement stage");
  writeFileSync(file, original);
  await withProbeLock(lock, async (owned) => {
    onStageClose(t, () => {
      renameSync(staged, moved);
      writeFileSync(staged, foreign);
    }, (track) => {
      assert.throws(() => replaceProbeSource(owned, file, original, edited, (fd, bytes) => {
        writeFileSync(fd, bytes);
        track(fd);
      }), { message: "The staged source was replaced; leaving it alone" });
    });
    assert.deepEqual(readFileSync(file), original);
    assert.deepEqual(readFileSync(staged), foreign);
    assert.deepEqual(readFileSync(moved), edited);
    rmSync(staged);
    rmSync(moved);
  });
});

const fakePage = (waitFor) => ({
  getByRole: () => ({ and() { return this; } }),
  mainFrame() { return this; },
  on() {},
  off() {},
  locator: () => ({ filter: () => ({
    waitFor,
  }) }),
  async waitForFunction() {
    await waitFor();
    return { asElement() { return { async dispose() {} }; } };
  },
  url: () => "http://127.0.0.1",
});

const probePageApi = (page) => ({
  getByRole: page.getByRole.bind(page), locator: page.locator.bind(page), url: page.url.bind(page),
  mainFrame: page.mainFrame.bind(page), on: page.on.bind(page), off: page.off.bind(page),
  evaluate: page.evaluate.bind(page), waitForFunction: page.waitForFunction.bind(page),
});

test("a paired save only yields its visibility time if the observed shelf still matches", async () => {
  const shelf = [{ href: "/items/item_5", title: "Card Name 5" }];
  const attempt = (rendered, observedHeading = "New") => {
    let ms = 0;
    const page = fakePage(async () => { if (ms) ms = 7; });
    const waitForFunction = page.waitForFunction;
    page.waitForFunction = async () => {
      const original = ms === 0;
      const result = await waitForFunction();
      return original ? { asElement: () => ({
        async dispose() {
          assert.equal(ms, 25, "releasing the original handle must not add a browser await before the write");
        },
      }) } : result;
    };
    page.evaluate = async (_, { home, edit, observedRoot }) => {
      assert.equal(ms, 7, "the DOM is checked after heading visibility");
      assert.equal(home, "http://127.0.0.1/");
      assert.deepEqual(edit, { before: "Old", after: "New" });
      assert.ok(observedRoot);
      ms = 25;
      return { rendered, headingMatches: observedHeading === edit.after, homeMatches: true, sameDocument: true };
    };
    return observePairedSave(page, { app: "control", home: "http://127.0.0.1/", shelf, before: "Old", after: "New", timeoutMs: 100,
      save() { ms = 1; } }, () => ms);
  };
  await assert.rejects(attempt([...shelf, { href: "/items/item_6", title: "Extra item" }]), /did not render the matched fixture shelf/);
  await assert.rejects(attempt(shelf, "Old"), /did not retain the edited heading with the matched fixture shelf/);
  assert.equal(await attempt(shelf), 7, "the check does not extend the saved time");
});

test("a paired save does not stop its clock at an edited heading outside main", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    await page.setContent('<header><h1>Decoy</h1></header><main><h1>Old</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>');
    let saved;
    await assert.rejects(observePairedSave(page, {
      app: "control", home: "about:blank", shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before: "Old", after: "New", timeoutMs: 1000,
      save() {
        saved = page.evaluate(() => {
          document.querySelector("header h1").textContent = "New";
          document.querySelector("main h1").textContent = "Wrong";
        });
      },
    }), /heading before the deadline/);
    await saved;
    assert.equal(await page.locator("header h1").textContent(), "New");
    assert.equal(await page.locator("main h1").textContent(), "Wrong");
  });
});

test("the matched shelf does not confirm an edited heading outside main", { timeout: 15_000 }, async () => {
  await withShelfPage(async (page) => {
    await page.setContent('<header><h1>New</h1></header><main><h1>Wrong</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>');
    const shelf = [{ href: "/items/item_5", title: "Card Name 5" }];
    const edit = { before: "Old", after: "New" };
    await assert.rejects(verifyShelf(page, shelf, "control", 5000, fixtureHome, edit), /did not retain the edited heading/);
    await page.locator("main h1").evaluate((h) => { h.textContent = "New"; });
    await page.locator("header h1").evaluate((h) => { h.textContent = "Old"; });
    await verifyShelf(page, shelf, "control", 5000, fixtureHome, edit);
  });
});

test("a paired save refuses a same-URL main document replacement during preflight", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    let loads = 0;
    await page.route(fixtureHome, (route) => route.fulfill({
      contentType: "text/html", body: `<main><h1>${++loads === 1 ? "Old" : "Wrong"}</h1></main>
        <script>addEventListener("message", () => { document.querySelector("h1").textContent = "New"; });</script>`,
    }));
    await page.goto(fixtureHome);
    let first = true, posted;
    const input = {
      ...probePageApi(page),
      async waitForFunction(read, args, options) {
        const handle = await page.waitForFunction(read, args, options);
        if (first) {
          first = false;
          await page.reload();
          assert.equal(page.url(), fixtureHome);
          assert.equal(await page.locator("h1").textContent(), "Wrong");
        }
        return handle;
      },
    };
    await assert.rejects(observePairedSave(input, {
      app: "control", home: fixtureHome, shelf: [],
      before: "Old", after: "New", timeoutMs: 5000,
      save() { posted = page.evaluate(() => postMessage("save", location.origin)); },
    }), /document navigated before the save/);
    assert.equal(posted, undefined, "the observed original document must still be current before the write");
    assert.equal(loads, 2);
  });
});

test("a paired save does not write when the original heading is transparent", { timeout: 15_000 }, async () => {
  await withShelfPage(async (page) => {
    await page.setContent(`<main><h1 style="opacity:0">Old</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>
      <script>addEventListener("message", () => {
        const heading = document.querySelector("h1");
        heading.style.opacity = "1";
        heading.textContent = "New";
      });</script>`);
    assert.equal(await page.locator("h1").isVisible(), true);
    let posted;
    await assert.rejects(observePairedSave(page, {
      app: "control", home: fixtureHome, shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before: "Old", after: "New", timeoutMs: 750,
      save() { posted = page.evaluate(() => postMessage("save", location.origin)); },
    }), /original visible heading before the save/);
    assert.equal(posted, undefined, "the probe must not write");
    assert.equal(await page.locator("h1").textContent(), "Old");
  });
});

test("a paired save does not time a transparent heading that only appears at confirmation", { timeout: 15_000 }, async () => {
  await withShelfPage(async (page) => {
    await page.setContent(`<main><h1>Old</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>
      <script>addEventListener("message", () => {
        const heading = document.querySelector("h1");
        heading.style.opacity = "0";
        heading.textContent = "New";
      });</script>`);
    let confirmations = 0;
    const input = {
      ...probePageApi(page),
      async evaluate(read, args) {
        confirmations += 1;
        await page.locator("h1").evaluate((h) => { h.style.opacity = "1"; });
        return page.evaluate(read, args);
      },
    };
    let posted;
    await assert.rejects(observePairedSave(input, {
      app: "control", home: fixtureHome, shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before: "Old", after: "New", timeoutMs: 750,
      save() { posted = page.evaluate(() => postMessage("save", location.origin)); },
    }), /heading before the deadline/);
    await posted;
    assert.equal(confirmations, 0);
    assert.equal(await page.locator("h1").textContent(), "New");
    assert.equal(await page.locator("h1").isVisible(), true, "Playwright alone accepts the transparent box");
  });
});

test("a paired save refuses a heading hidden inside its visible box after timing", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    await page.setContent('<main><h1 style="min-height:2em">Old</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>');
    const input = {
      ...probePageApi(page),
      async evaluate(read, edit) {
        await page.getByRole("heading", { name: "New", exact: true }).waitFor({ state: "visible", timeout: 5000 });
        await page.locator("h1").evaluate((h) => {
          const hidden = document.createElement("span");
          hidden.hidden = true;
          hidden.textContent = h.textContent;
          h.replaceChildren(hidden);
        });
        assert.equal(await page.locator("h1").isVisible(), true);
        return page.evaluate(read, edit);
      },
    };
    const shelf = [{ href: "/items/item_5", title: "Card Name 5" }];
    await assert.rejects(observePairedSave(input, {
      app: "control", home: "about:blank", shelf, before: "Old", after: "New", timeoutMs: 5000,
      save: () => page.locator("h1").evaluate((h) => { h.textContent = "New"; }),
    }), /did not retain the edited heading/);
  });
});

test("a paired save refuses a matching shelf reached by navigation after timing", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    const home = "http://fixture.invalid/";
    const other = new URL("other", home).href;
    await page.route("http://fixture.invalid/**", (route) => route.fulfill({ contentType: "text/html", body:
      route.request().url() === home ? "<main><h1>Old</h1></main>" :
        '<main><h1>New</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>',
    }));
    await page.goto(home);
    const input = {
      ...probePageApi(page),
      async evaluate(read, edit) {
        assert.equal(page.url(), home);
        await page.goto(other);
        return page.evaluate(read, edit);
      },
    };
    await assert.rejects(observePairedSave(input, {
      app: "control", home, shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before: "Old", after: "New", timeoutMs: 5000,
      save: () => page.locator("h1").evaluate((h) => { h.textContent = "New"; }),
    }), /document/);
  });
});

test("a paired save refuses a matching shelf in a replacement at the same URL", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    const home = "http://fixture.invalid/";
    let loads = 0;
    await page.route(home, (route) => route.fulfill({
      contentType: "text/html",
      body: ++loads === 1 ? "<main><h1>Old</h1></main>" :
        '<main><h1>New</h1><a href="/items/item_5"><strong>Card Name 5</strong></a></main>',
    }));
    await page.goto(home);
    const input = {
      ...probePageApi(page),
      async evaluate(read, edit) {
        await page.reload();
        assert.equal(page.url(), home);
        return page.evaluate(read, edit);
      },
    };
    await assert.rejects(observePairedSave(input, {
      app: "control", home, shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before: "Old", after: "New", timeoutMs: 5000,
      save: () => page.locator("h1").evaluate((h) => { h.textContent = "New"; }),
    }), /document/);
    assert.equal(loads, 2);
  });
});

test("a paired save with a visible heading still needs a visible document root", { timeout: 15_000 }, async () => {
  await withProbePage(await chromium.launch({ timeout: 5000 }), 5000, async (page) => {
    const home = "http://fixture.invalid/";
    const shelf = [{ href: "/items/item_5", title: "Card Name 5" }];
    await page.route(home, (route) => route.fulfill({
      contentType: "text/html", body: `<main><h1>Old</h1>
        <a href="/items/item_5"><strong>Card Name 5</strong></a></main>
        <script>addEventListener("message", () => {
          document.documentElement.style.height = "0";
          document.querySelector("h1").textContent = "New";
        });</script>`,
    }));
    await page.goto(home);
    await assert.rejects(observePairedSave(page, {
      app: "control", home, shelf, before: "Old", after: "New", timeoutMs: 600,
      save: () => { void page.evaluate(() => postMessage("save", location.origin)); },
    }), /heading before the deadline/);
    assert.equal(await page.locator("h1").textContent(), "New");
    assert.equal(await page.locator("h1").isVisible(), true);
    assert.equal(await page.locator("html").isVisible(), false);
  });
});

for (const [hidden, style, reason] of [
  ["heading", "color:transparent", "fully transparent text paint"],
  ["title", "-webkit-text-fill-color:color(srgb 1 0 0 / 0)", "modern transparent text paint"],
  ["heading", "font-size:0;min-height:20px", "zero-size text in a nonzero box"],
  ["title", "font-size:0;display:inline-block;width:20px;height:20px", "zero-size text in a nonzero box"],
]) {
  test(`the matched shelf rejects ${hidden} with ${reason}`, { timeout: 15_000 }, async () => {
    await withShelfPage(async (page) => {
      const heading = hidden === "heading" ? style : "";
      const title = hidden === "title" ? style : "";
      await page.setContent(`<main><h1 style="${heading}">New</h1>
        <a href="/items/item_5"><strong style="${title}">Card Name 5</strong></a></main>`);
      const expected = [{ href: "/items/item_5", title: "Card Name 5" }];
      await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome, { before: "Old", after: "New" }),
        hidden === "heading" ? /did not retain the edited heading/ : /did not render the matched fixture shelf/);
    });
  });
}

for (const hidden of ["heading", "title"]) {
  test(`the matched shelf rejects a transparent ${hidden} descendant`, { timeout: 15_000 }, async () => {
    await withShelfPage(async (page) => {
      const heading = hidden === "heading" ? '<span style="opacity:0">New</span>' : "New";
      const title = hidden === "title" ? '<span style="opacity:0">Card Name 5</span>' : "Card Name 5";
      await page.setContent(`<main><h1>${heading}</h1><a href="/items/item_5"><strong>${title}</strong></a></main>`);
      const expected = [{ href: "/items/item_5", title: "Card Name 5" }];
      await assert.rejects(verifyShelf(page, expected, "control", 5000, fixtureHome, { before: "Old", after: "New" }),
        hidden === "heading" ? /did not retain the edited heading/ : /did not render the matched fixture shelf/);
    });
  });
}

test("a stalled browser preflight cannot hold source cleanup open", { timeout: 1000 }, async () => {
  const page = fakePage(() => new Promise(() => {}));
  await assert.rejects(observeSave(page, {
    before: "Old", after: "New", timeoutMs: 20, save: () => assert.fail("a stalled preflight must not save"),
  }), /original visible heading/);
});

async function fakeDevPage() {
  const url = "http://127.0.0.1/corten/dev";
  const session = Object.assign(new EventEmitter(), { send: async () => {} });
  const page = Object.assign(fakePage(async () => {}), { context: () => ({ newCDPSession: async () => session }) });
  let loader = 0, request = 0;
  const frameId = "main";
  const navigate = () => session.emit("Page.frameNavigated", { frame: { id: frameId, loaderId: String(++loader) } });
  const sameDocument = () => session.emit("Page.navigatedWithinDocument", { frameId, url: "http://127.0.0.1/" });
  const requestStream = (type = "EventSource") => {
    const requestId = String(++request), loaderId = String(loader);
    return {
      open: () => session.emit("Network.responseReceived", {
        requestId, frameId, loaderId, type, response: { url, status: 200, mimeType: "text/event-stream" },
      }),
      end: (event) => session.emit(event, { requestId }),
    };
  };
  return { page, navigate, sameDocument, requestStream, stream: await watchDevStream(page, url, 40) };
}

test("only the document with the edited heading can prove post-save readiness", { timeout: 1000 }, async () => {
  const { page, navigate, requestStream, stream } = await fakeDevPage();
  navigate();
  requestStream().open();
  // A stale heading can still be present at initial navigation while restoration builds.
  const restored = Promise.withResolvers();
  page.locator = () => ({ filter: () => ({ waitFor: () => restored.promise }) });
  const initial = stream.readyInitial("Old", "New");
  navigate();
  requestStream().open();
  restored.resolve();
  await initial;
  page.locator = fakePage(async () => {}).locator;
  // The source restore from a preceding run can reload and subscribe during preflight.
  navigate();
  requestStream().open();
  const reconnectFromOld = requestStream();
  const savedAt = stream.beforeSave();
  assert.equal(savedAt, "3");
  navigate();
  reconnectFromOld.open();
  const document = await stream.visibleAfter(savedAt, { waitFor: async () => {} }, 100);
  await assert.rejects(stream.ready(document), /replacement document did not subscribe/);
  requestStream().open();
  await stream.ready(document);
  navigate();
  requestStream().open();
  await assert.rejects(stream.ready(document), /document changed/);
});

test("readiness requires an open EventSource, not SSE headers on a fetch", { timeout: 1000 }, async () => {
  const { navigate, requestStream, stream } = await fakeDevPage();
  navigate();
  requestStream("Fetch").open();
  assert.throws(() => stream.beforeSave(), /no open dev event stream/);
  for (const end of ["Network.loadingFinished", "Network.loadingFailed"]) {
    const source = requestStream();
    source.open();
    assert.equal(stream.beforeSave(), "1");
    source.end(end);
    assert.throws(() => stream.beforeSave(), /no open dev event stream/);
  }
});

test("a same-document heading update cannot start the clock result before a reload", { timeout: 1000 }, async () => {
  const { page, navigate, sameDocument, requestStream, stream } = await fakeDevPage();
  navigate();
  requestStream().open();
  await assert.rejects(observeSave(page, { before: "Old", after: "New", timeoutMs: 20, stream, save() {
    sameDocument();
    requestStream().open();
  } }),
    /save did not replace the dev document/);
  let ms = 0;
  const result = await observeSave(page, { before: "Old", after: "New", timeoutMs: 2000, stream, save() {
    ms = 12; // The stand-in's locator accepts immediately, even before a navigation.
    queueMicrotask(() => { ms = 1000; navigate(); requestStream().open(); });
  } }, () => ms);
  assert.equal(result, 1000);
});

test("visibility after the observation deadline does not yield a sample", async () => {
  let ms = 0;
  const page = fakePage(async () => { if (ms) ms = 101; });
  await assert.rejects(observeSave(page, { before: "Old", after: "New", save() { ms = 1; }, timeoutMs: 100 }, () => ms),
    /deadline expired before visibility/);
});

test("a save must change the visible heading in the existing tab", { timeout: 30_000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const subscribers = new Set();
  const fixture = createServer((request, response) => {
    response.setHeader("cache-control", "no-store");
    if (request.url === "/source") {
      response.end(readFileSync(file));
    } else if (request.url === "/events") {
      response.setHeader("content-type", "text/event-stream");
      response.write("data: ready\n\n");
      subscribers.add(response);
      response.on("close", () => subscribers.delete(response));
    } else if (request.url === "/stream.js") {
      response.setHeader("content-type", "text/javascript");
      response.end(`
        const stream = new EventSource("/events");
        stream.addEventListener("save", ({ data }) => {
          if (location.pathname === "/with-stream") return location.reload();
          history.replaceState({ changed: true }, "", location.href);
          document.querySelector("h1").textContent = data;
        });
      `);
    } else if (request.url === "/watch.js") {
      response.setHeader("content-type", "text/javascript");
      response.end(`
        const heading = document.querySelector("h1");
        const mode = location.pathname;
        async function check() {
          const updated = await (await fetch("/source")).text();
          if (updated !== heading.textContent) {
            if (mode === "/reload") return location.reload();
            if (mode === "/refresh") heading.textContent = updated;
            if (mode === "/hidden") document.querySelector("h2").textContent = updated;
            if (mode === "/transient") {
              const next = document.querySelector("h2");
              next.textContent = updated;
              next.hidden = false;
              setTimeout(() => {
                document.body.dataset.transient = "removed";
                next.remove();
                heading.remove();
              }, 150);
              return;
            }
          }
          setTimeout(check, 25);
        }
        check();
      `);
    } else {
      response.setHeader("content-security-policy", "default-src 'none'; script-src 'self'; connect-src 'self'");
      response.setHeader("content-type", "text/html; charset=utf-8");
      const stale = request.url === "/stale" ? "<h2>After save</h2>" : "<h2 hidden></h2>";
      const script = ["/with-stream", "/same-document"].includes(request.url) ? "stream" : "watch";
      const title = readFileSync(file, "utf8");
      const shelf = request.url === "/with-stream" ?
        `<a href="/items/item_5"><strong>${title === "Pending shelf" ? "Wrong shelf" : "Card Name 5"}</strong></a>` : "";
      response.end(`<!doctype html><main><h1>${title}</h1>${stale}${shelf}</main><script src="/${script}.js"></script>`);
    }
  });
  await new Promise((resolve, reject) => {
    fixture.once("error", reject);
    fixture.listen(0, "127.0.0.1", resolve);
  });
  t.after(() => new Promise((resolve, reject) => {
    fixture.close((error) => error ? reject(error) : resolve());
    fixture.closeAllConnections();
  }));
  const address = fixture.address();
  assert.ok(address && typeof address !== "string");
  const browser = await chromium.launch();
  t.after(() => browser.close());

  for (const mode of ["reload", "refresh", "hidden", "transient"]) {
    await t.test(mode, async (child) => {
      writeFileSync(file, "Before save");
      const page = await browser.newPage();
      child.after(() => page.close());
      await page.goto(`http://127.0.0.1:${address.port}/${mode}`);
      let navigations = 0;
      page.on("framenavigated", (frame) => { if (frame === page.mainFrame()) navigations += 1; });
      const refusal = mode === "hidden" || mode === "transient";
      const result = observeSave(page, {
        before: "Before save",
        after: "After save",
        save: () => writeFileSync(file, "After save"),
        timeoutMs: refusal ? 750 : 5000,
      });
      if (refusal) {
        await assert.rejects(result, { name: "TimeoutError" });
        if (mode === "hidden") assert.equal(await page.locator("h2").textContent(), "After save");
        else assert.equal(await page.locator("body").getAttribute("data-transient"), "removed");
        assert.equal(navigations, 0);
      } else {
        const elapsed = await result;
        assert.ok(elapsed > 0 && elapsed < 5000);
        assert.equal(navigations, mode === "reload" ? 1 : 0);
      }
    });
  }

  for (const mode of ["with-stream", "same-document"]) {
    await t.test(mode, async (child) => {
      const page = await browser.newPage();
      child.after(() => page.close());
      const origin = `http://127.0.0.1:${address.port}`;
      const stream = await watchDevStream(page, `${origin}/events`, 5000);
      let before = "Before save";
      writeFileSync(file, before);
      await page.goto(`${origin}/${mode}`);
      await stream.readyInitial(before, "Stale marker");
      const sameDocument = mode === "same-document";
      for (const after of sameDocument ? ["After save"] : ["First save", "Second save"]) {
        const previous = stream.beforeSave();
        const sample = observeSave(page, {
          before, after, stream, timeoutMs: sameDocument ? 1500 : 5000,
          save() {
            writeFileSync(file, after);
            for (const response of subscribers) response.write(`event: save\ndata: ${after}\n\n`);
          },
        });
        if (sameDocument) {
          await assert.rejects(sample, /save did not replace the dev document/);
          assert.equal(stream.beforeSave(), previous);
          assert.equal(await page.getByRole("heading").textContent(), after);
          assert.equal(await page.evaluate(() => history.state.changed), true);
        } else {
          const elapsed = await sample;
          assert.ok(elapsed > 0 && elapsed < 5000);
          assert.notEqual(stream.beforeSave(), previous);
        }
        before = after;
      }
    });
  }

  await t.test("paired saves bind the ready dev document through the shelf check", async (child) => {
    const page = await browser.newPage();
    child.after(() => page.close());
    const origin = `http://127.0.0.1:${address.port}`;
    const home = `${origin}/with-stream`;
    const stream = await watchDevStream(page, `${origin}/events`, 5000);
    let before = "Before save";
    writeFileSync(file, before);
    await page.goto(home);
    await stream.readyInitial(before, "Stale marker");
    const original = await page.evaluate(() => performance.timeOrigin);
    const sample = (input, after, readiness = stream) => observePairedSave(input, {
      app: "control", home, shelf: [{ href: "/items/item_5", title: "Card Name 5" }],
      before, after, timeoutMs: 5000, stream: readiness,
      save() {
        writeFileSync(file, after);
        for (const response of subscribers) response.write(`event: save\ndata: ${after}\n\n`);
      },
    });
    assert.ok(await sample(page, "First save") > 0);
    assert.notEqual(await page.evaluate(() => performance.timeOrigin), original);
    before = "First save";
    const input = {
      ...probePageApi(page),
      async evaluate(read, args) {
        const first = stream.beforeSave();
        await page.reload();
        await stream.readyInitial("Second save", "First save");
        assert.notEqual(stream.beforeSave(), first);
        assert.equal(page.url(), home);
        return page.evaluate(read, args);
      },
    };
    await assert.rejects(sample(input, "Second save"), /document/);
    before = "Second save";
    let readyCalls = 0;
    const lateCorrection = {
      ...stream,
      async ready(...args) {
        readyCalls += 1;
        await page.locator("strong").evaluate((title) => { title.textContent = "Card Name 5"; });
        return stream.ready(...args);
      },
    };
    await assert.rejects(sample(page, "Pending shelf", lateCorrection), /did not render the matched fixture shelf/);
    assert.equal(readyCalls, 0, "dev readiness cannot repair the observation after the clock stops");
  });

  await t.test("a stale marker refuses before writing", async (child) => {
    writeFileSync(file, "Before save");
    const page = await browser.newPage();
    child.after(() => page.close());
    await page.goto(`http://127.0.0.1:${address.port}/stale`);
    await assert.rejects(observeSave(page, {
      before: "Before save",
      after: "After save",
      save: () => writeFileSync(file, "After save"),
      timeoutMs: 350,
    }), { name: "TimeoutError" });
    assert.equal(readFileSync(file, "utf8"), "Before save");
  });

  await t.test("another checkout's rebuild cannot satisfy this probe", async (child) => {
    const before = "Before save";
    const expected = probeHeadings(before)(1);
    const foreign = probeHeadings(before)(1);
    writeFileSync(file, before);
    const page = await browser.newPage();
    child.after(() => page.close());
    await page.goto(`http://127.0.0.1:${address.port}/reload`);
    await assert.rejects(observeSave(page, {
      before, after: expected, timeoutMs: 750, save: () => writeFileSync(file, foreign),
    }), { name: "TimeoutError" });
    assert.equal(await page.getByRole("heading").textContent(), foreign);
  });
});
