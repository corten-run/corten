import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { chromium } from "@playwright/test";
import { observeSave, probeHeadings, replaceProbeSource, watchDevStream, withProbeLock, withProbePage } from "./reload-probe.mjs";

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

test("staging preserves the live file on a partial write and does not replace an outside edit", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "corten-save-probe-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "source.txt");
  const stage = join(dir, ".stage");
  mkdirSync(stage);
  const original = Buffer.from("Original"), edited = Buffer.from("Edited"), outside = Buffer.from("Outside");
  writeFileSync(file, original);
  const error = new Error("stage write failed");
  assert.throws(() => replaceProbeSource(stage, file, original, edited, (fd) => {
    writeFileSync(fd, "partial");
    assert.equal(statSync(join(stage, "next")).size, 7, "the write is in a hidden subdirectory");
    throw error;
  }), (err) => err === error);
  assert.deepEqual(readFileSync(file), original);
  assert.deepEqual(readdirSync(stage), []);
  assert.throws(() => replaceProbeSource(stage, file, original, edited, (fd, bytes) => {
    writeFileSync(fd, bytes);
    writeFileSync(file, outside);
  }), /changed outside this probe/);
  assert.deepEqual(readFileSync(file), outside);
  assert.deepEqual(readdirSync(stage), []);
  replaceProbeSource(stage, file, outside, edited);
  assert.deepEqual(readFileSync(file), edited);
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

const fakePage = (waitFor) => ({
  getByRole: () => ({ and: () => ({}) }),
  locator: () => ({ filter: () => ({ waitFor }) }),
  url: () => "http://127.0.0.1",
});

test("a stalled browser preflight cannot hold source cleanup open", { timeout: 1000 }, async () => {
  const page = fakePage(() => new Promise(() => {}));
  await assert.rejects(observeSave(page, {
    before: "Old", after: "New", timeoutMs: 20, save: () => assert.fail("a stalled preflight must not save"),
  }), /original visible heading/);
});

function fakeDevPage() {
  const url = "http://127.0.0.1/corten/dev";
  const frame = {};
  const events = new EventEmitter();
  const wait = (event, matches) => new Promise((resolve) => {
    const accept = (value) => {
      if (matches(value)) { events.off(event, accept); resolve(value); }
    };
    events.on(event, accept);
  });
  const page = Object.assign(events, fakePage(async () => {}), {
    mainFrame: () => frame,
    waitForEvent: (event, { predicate }) => wait(event, predicate),
    waitForResponse: (matches) => wait("response", matches),
  });
  const navigate = () => events.emit("framenavigated", frame);
  const requestStream = (type = "eventsource") => {
    const request = { url: () => url, frame: () => frame, resourceType: () => type };
    events.emit("request", request);
    return {
      open: () => events.emit("response", {
        request: () => request, status: () => 200, headers: () => ({ "content-type": "text/event-stream" }),
      }),
      end: (event) => events.emit(event, request),
    };
  };
  return { page, navigate, requestStream, stream: watchDevStream(page, url, 40) };
}

test("only the document with the edited heading can prove post-save readiness", { timeout: 1000 }, async () => {
  const { page, navigate, requestStream, stream } = fakeDevPage();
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
  assert.equal(savedAt, 3);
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
  const { navigate, requestStream, stream } = fakeDevPage();
  navigate();
  requestStream("fetch").open();
  assert.throws(() => stream.beforeSave(), /no open dev event stream/);
  for (const end of ["requestfinished", "requestfailed"]) {
    const source = requestStream();
    source.open();
    assert.equal(stream.beforeSave(), 1);
    source.end(end);
    assert.throws(() => stream.beforeSave(), /no open dev event stream/);
  }
});

test("a same-document heading update cannot start the clock result before a reload", { timeout: 1000 }, async () => {
  const { page, navigate, requestStream, stream } = fakeDevPage();
  navigate();
  requestStream().open();
  await assert.rejects(observeSave(page, { before: "Old", after: "New", timeoutMs: 20, stream, save() {} }),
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
