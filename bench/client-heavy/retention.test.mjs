import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { chromium } from "playwright";
import { buildOptions, localRoot } from "./contract.mjs";
import { buildRetention, repeatableEntry } from "./retention-build.mjs";
import { sampleRetention } from "./retention.mjs";
import { selectedApps } from "../workloads/registry.mjs";

const cortenGenerated = process.env.CLIENT_RETENTION_CORTEN_GENERATED;
let browser, react;
test.before(async () => {
  react = await buildRetention("react");
  browser = await chromium.launch({ headless: true, timeout: 15000 });
});
test.after(async () => { await browser?.close(); });

test("alternate entries refuse drift in the ordinary bootstrap", async () => {
  for (const app of ["react", "remix", "vue", "solid", "svelte"]) {
    const source = await readFile(buildOptions(app, localRoot).entryPoints[0], "utf8");
    assert.match(repeatableEntry(app, source), /window\.retentionMount = \(host\)/);
    assert.throws(() => repeatableEntry(app, source + "\nwindow.extra = 1;"), /bootstrap changed/);
  }
});

for (const app of selectedApps("client-heavy")) {
  test(`${app} mounts, mutates and disposes in one loaded document`, {
    skip: app === "corten" && !cortenGenerated && "Set CLIENT_RETENTION_CORTEN_GENERATED to the current Rust generator output", timeout: 30000,
  }, async (t) => {
    const result = await sampleRetention(browser, app, app === "react" ? react : await buildRetention(app, cortenGenerated), { cycles: 3, timeoutMs: 20000 });
    assert.equal(result.failure, null, JSON.stringify(result.failure));
    if (app === "corten") {
      // A real retention signal is a diagnostic result, not a failed lifecycle
      // implementation or an expected leak that a later runtime must preserve.
      assert.ok(result.signals.every(({ kind }) => kind === "reachable-detached-dom"), JSON.stringify(result.signals));
      t.diagnostic(JSON.stringify(result.cycles.map(({ cycle, dom }) => ({ cycle, retained: dom.retained }))));
    } else assert.equal(result.outcome, "passed", JSON.stringify(result.signals));
    assert.ok(result.contextClosed);
    assert.equal(result.baseline.resources.subscriptions, 0);
    assert.deepEqual(result.cycles.map((row) => row.operations), [18, 18, 18]);
    assert.deepEqual(result.cycles.map((row) => row.mountedSubscriptions), [1, 1, 1]);
    assert.ok(result.cycles.every((row) => row.pageHeap.usedBytes > 0 && row.dom.probes > 0));
    assert.ok(result.cycles[2].dom.probes > result.cycles[1].dom.probes);
  });
}

test("native disposal cannot be replaced by harness removal of the host", { timeout: 20000 }, async () => {
  const asset = react["app.js"] + "\nconst mountNative = window.retentionMount; window.retentionMount = (host) => { mountNative(host); return () => {}; };";
  const result = await sampleRetention(browser, "react", { ...react, "app.js": asset }, { cycles: 2 });
  assert.ok(result.contextClosed);
  assert.equal(result.failure.phase, "dispose native view");
  assert.match(result.failure.reason, /did not remove/);
});

test("real controls must mutate state and must not make new requests", { timeout: 20000 }, async () => {
  const ignored = await sampleRetention(browser, "react", react, { cycles: 2, testHook: (page) => page.evaluate(() => {
    document.getElementById("screen").addEventListener("click", (e) => e.stopPropagation(), { capture: true });
  }) });
  assert.equal(ignored.failure.phase, "operation-0 update-tenth");
  assert.match(ignored.failure.reason, /differs from the workload oracle/);
  const network = await sampleRetention(browser, "react", react, { cycles: 2, testHook: (page) => page.evaluate(() => {
    document.getElementById("update-tenth").addEventListener("click", () => void fetch("/unexpected").catch(() => {}));
  }) });
  assert.equal(network.failure.phase, "operation-0 update-tenth");
  assert.match(network.failure.reason, /unexpected HTTP/);
  assert.ok(ignored.contextClosed && network.contextClosed);
});

test("reloading cannot begin a fresh cycle", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, testHook: async (page, cycle) => {
    if (cycle === 2) await page.reload({ waitUntil: "load", timeout: 5000 });
  } });
  assert.equal(result.outcome, "failed");
  assert.equal(result.failure.cycle, 2);
  assert.equal(result.cycles[0].operations, 18);
  assert.equal(result.cycles[1].operations, 0);
  assert.ok(result.contextClosed);
});

test("retained timers and subscriptions accumulate without any prior-cycle reset", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 3, testHook: (page, cycle) => page.evaluate((cycle) => {
    if (cycle === 1) window.controlTicks = 0;
    if (cycle === 2 && window.controlTicks !== 3) throw new Error("missing independent cleanup tick");
    setInterval(() => {}, 60000);
    window.clientSource.addEventListener("tick", () => { window.controlTicks++; });
  }, cycle) });
  assert.equal(result.outcome, "retention-observed", JSON.stringify(result.failure));
  assert.deepEqual(result.cycles.map((row) => row.resources.timers), [1, 2, 3]);
  assert.deepEqual(result.cycles.map((row) => row.resources.subscriptions), [1, 2, 3]);
  assert.deepEqual(result.signals.map((s) => s.kind), Array(3).fill("active-resources"));
  assert.ok(result.contextClosed);
});

test("detached app DOM is reported across cycles even with zero active resources", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 3, testHook: (page) => page.evaluate(() => {
    (window.controlScreens ??= []).push(document.getElementById("screen"));
  }) });
  assert.equal(result.outcome, "retention-observed", JSON.stringify(result.failure));
  for (const sample of result.cycles) {
    assert.equal(sample.resources.timers + sample.resources.subscriptions, 0);
    assert.deepEqual(Object.keys(sample.dom.retained).map(Number), Array.from({ length: sample.cycle }, (_, n) => n + 1));
    assert.ok(Object.values(sample.dom.retained).every(({ screen }) => screen === 1));
  }
  assert.deepEqual(result.signals.map((s) => s.kind), Array(3).fill("reachable-detached-dom"));
  assert.ok(result.contextClosed);
});

test("a stalled browser evaluation has a phase deadline and closes the actual context", { timeout: 10000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, timeoutMs: 3000,
    testHook: (page) => page.evaluate(() => new Promise(() => {})) });
  assert.deepEqual(result.failure, { cycle: 1, phase: "install test control", reason: "install test control: deadline exceeded" });
  assert.ok(result.contextClosed);
  assert.deepEqual(browser.contexts(), []);
});
