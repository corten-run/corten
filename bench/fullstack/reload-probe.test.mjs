import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { chromium } from "@playwright/test";
import { observeSave, replaceProbeSource, saveAndWaitForReady } from "./reload-probe.mjs";

test("an expired readiness wait fences a save still in browser preflight", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const original = Buffer.from("Original");
  writeFileSync(file, original);
  const preflight = Promise.withResolvers();
  const inPreflight = Promise.withResolvers();
  const readiness = Promise.withResolvers();
  const error = new Error("dev stream deadline");
  let settled = false;
  const done = saveAndWaitForReady(readiness.promise, async (save) => {
    inPreflight.resolve();
    await preflight.promise;
    save();
    return 10;
  }, () => replaceProbeSource(file, original, Buffer.from("Edited"))).finally(() => { settled = true; });
  const refusal = assert.rejects(done, (err) => err === error);
  await inPreflight.promise;
  readiness.reject(error);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(settled, false, "the driver must not start cleanup while the observer is pending");
  preflight.resolve();
  await refusal;
  assert.deepEqual(readFileSync(file), original, "the late browser check cannot write");
});

test("staging preserves the live file on a partial write and does not replace an outside edit", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const original = Buffer.from("Original"), edited = Buffer.from("Edited"), outside = Buffer.from("Outside");
  writeFileSync(file, original);
  const error = new Error("stage write failed");
  assert.throws(() => replaceProbeSource(file, original, edited, (fd) => {
    writeFileSync(fd, "partial");
    throw error;
  }), (err) => err === error);
  assert.deepEqual(readFileSync(file), original);
  assert.deepEqual(readdirSync(dir), ["source.txt"]);
  assert.throws(() => replaceProbeSource(file, original, edited, (fd, bytes) => {
    writeFileSync(fd, bytes);
    writeFileSync(file, outside);
  }), /changed outside this probe/);
  assert.deepEqual(readFileSync(file), outside);
  assert.deepEqual(readdirSync(dir), ["source.txt"]);
  replaceProbeSource(file, outside, edited);
  assert.deepEqual(readFileSync(file), edited);
});

test("the recorded visibility time does not waive the validation deadline", async () => {
  let ms = 0;
  const old = { async waitFor({ state, timeout }) {
    if (state === "hidden") {
      assert.equal(timeout, 99);
      ms = 101;
    }
  } };
  const next = { isVisible: async () => false, async waitFor() { ms = 1; } };
  const page = {
    getByRole: (_, { name }) => name === "Old" ? old : next,
    url: () => "http://127.0.0.1",
  };
  await assert.rejects(observeSave(page, { before: "Old", after: "New", save() {}, timeoutMs: 100 }, () => ms),
    /deadline expired before validation/);
});

test("a save must change the visible heading in the existing tab", { timeout: 30_000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const fixture = createServer((request, response) => {
    response.setHeader("cache-control", "no-store");
    if (request.url === "/source") {
      response.end(readFileSync(file));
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
          }
          setTimeout(check, 25);
        }
        check();
      `);
    } else {
      response.setHeader("content-security-policy", "default-src 'none'; script-src 'self'; connect-src 'self'");
      response.setHeader("content-type", "text/html; charset=utf-8");
      const stale = request.url === "/stale" ? "<h2>After save</h2>" : "<h2 hidden></h2>";
      response.end(`<!doctype html><h1>${readFileSync(file, "utf8")}</h1>${stale}<script src="/watch.js"></script>`);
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

  for (const mode of ["reload", "refresh", "hidden"]) {
    await t.test(mode, async (child) => {
      writeFileSync(file, "Before save");
      const page = await browser.newPage();
      child.after(() => page.close());
      await page.goto(`http://127.0.0.1:${address.port}/${mode}`);
      let navigations = 0;
      page.on("framenavigated", (frame) => { if (frame === page.mainFrame()) navigations += 1; });
      const result = observeSave(page, {
        before: "Before save",
        after: "After save",
        save: () => writeFileSync(file, "After save"),
        timeoutMs: mode === "hidden" ? 500 : 5000,
      });
      if (mode === "hidden") {
        await assert.rejects(result, { name: "TimeoutError" });
        assert.equal(await page.locator("h2").textContent(), "After save");
        assert.equal(navigations, 0);
      } else {
        const elapsed = await result;
        assert.ok(elapsed > 0 && elapsed < 5000);
        assert.equal(navigations, mode === "reload" ? 1 : 0);
      }
    });
  }

  await t.test("a stale marker refuses before writing", async (child) => {
    writeFileSync(file, "Before save");
    const page = await browser.newPage();
    child.after(() => page.close());
    await page.goto(`http://127.0.0.1:${address.port}/stale`);
    await assert.rejects(observeSave(page, {
      before: "Before save",
      after: "After save",
      save: () => writeFileSync(file, "After save"),
      timeoutMs: 5000,
    }), /already visible before the save/);
    assert.equal(readFileSync(file, "utf8"), "Before save");
  });
});
