import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { chromium } from "playwright";
import { buildOptions, localRoot } from "./contract.mjs";
import { buildRetention, repeatableEntry } from "./retention-build.mjs";
import { sampleRetention } from "./retention.mjs";
import { installRetention } from "./retention-observer.mjs";
import { selectedApps } from "../workloads/registry.mjs";

const cortenGenerated = process.env.CLIENT_RETENTION_CORTEN_GENERATED;
let browser, react;
test.before(async () => {
  react = await buildRetention("react");
  browser = await chromium.launch({ headless: true, timeout: 15000 });
});
test.after(async () => { await browser?.close(); });

async function observeInChromium(t, run, instrument = true) {
  const page = await browser.newPage();
  t.after(() => page.close());
  if (instrument) await page.addInitScript(installRetention, "fixture");
  await page.route("**/*", (route) => route.fulfill({ contentType: "text/html", body: "<!doctype html>" }));
  await page.goto("http://127.0.0.1/");
  return page.evaluate(run);
}

test("listener accounting uses the options at registration, not at delivery or removal", { timeout: 10000 }, async (t) => {
  const observed = await observeInChromium(t, () => {
    const listeners = () => retention.resourceCounts().listeners;
    let onceCalls = 0, repeatCalls = 0, onceReads = 0;
    let once = true;
    const onceOptions = { capture: true, get once() { onceReads++; return once; } };
    const repeatOptions = { capture: true, once: false };
    function repeat() { repeatCalls++; }
    const controller = new AbortController();
    window.addEventListener("single", () => { onceCalls++; }, onceOptions);
    window.addEventListener("repeat", repeat, repeatOptions);
    window.addEventListener("repeat", repeat, { capture: true, once: true }); // Duplicate cannot change `once`.
    window.addEventListener("aborted", () => {}, { signal: controller.signal, passive: true });
    once = false;
    repeatOptions.once = true;
    repeatOptions.capture = false;
    controller.abort();
    window.dispatchEvent(new Event("single"));
    window.dispatchEvent(new Event("single"));
    window.dispatchEvent(new Event("repeat"));
    const afterDispatch = listeners();
    window.removeEventListener("repeat", repeat, repeatOptions); // Wrong capture leaves the original.
    const afterWrongRemove = listeners();
    window.dispatchEvent(new Event("repeat"));
    window.removeEventListener("repeat", repeat, true);
    window.dispatchEvent(new Event("repeat"));
    return { afterDispatch, afterWrongRemove, remaining: listeners(), onceCalls, repeatCalls, onceReads };
  });
  assert.deepEqual(observed, { afterDispatch: ["window:repeat:capture"], afterWrongRemove: ["window:repeat:capture"],
    remaining: [], onceCalls: 1, repeatCalls: 2, onceReads: 1 });
});

test("listener re-registration after a blocked abort hook matches native Chromium", { timeout: 10000 }, async (t) => {
  const run = () => [false, true].map((withSignal) => {
    const original = new AbortController(), replacement = new AbortController(), duplicate = new AbortController();
    const type = `reregister-${withSignal}`;
    const dispatch = () => window.dispatchEvent(new Event(type));
    const count = () => window.retention?.resourceCounts().listeners.filter((entry) => entry === `window:${type}:bubble`).length;
    let calls = 0, abortEvents = 0;
    const listener = () => { calls++; };
    original.signal.addEventListener("abort", (event) => { abortEvents++; event.stopImmediatePropagation(); }, { once: true });
    window.addEventListener(type, listener, { signal: original.signal });
    dispatch();
    original.abort();
    dispatch();
    const afterOriginalAbort = calls;
    // Neither the re-registration nor the duplicate may depend on a prior sample.
    window.addEventListener(type, listener, withSignal ? { signal: replacement.signal } : undefined);
    window.addEventListener(type, listener, { once: true, signal: duplicate.signal });
    duplicate.abort();
    const active = count();
    dispatch();
    dispatch();
    const afterReplacement = calls;
    window.removeEventListener(type, listener);
    dispatch();
    return { withSignal, abortEvents, afterOriginalAbort, afterReplacement, afterRemoval: calls, active, remaining: count() };
  });
  const native = await observeInChromium(t, run, false);
  assert.deepEqual(native, [false, true].map((withSignal) => ({ withSignal, abortEvents: 1,
    afterOriginalAbort: 1, afterReplacement: 3, afterRemoval: 3, active: undefined, remaining: undefined })));
  const observed = await observeInChromium(t, run);
  assert.deepEqual(observed, native.map((row) => ({ ...row, active: 1, remaining: 0 })));
});

test("a synthetic abort leaves the listener counted and removable until a real abort", { timeout: 10000 }, async (t) => {
  const run = () => [false, true].map((realAbort) => {
    const controller = new AbortController(), type = "after-synthetic-abort";
    const count = () => window.retention?.resourceCounts().listeners.filter((entry) => entry === `window:${type}:bubble`).length;
    let calls = 0;
    const listener = () => { calls++; };
    window.addEventListener(type, listener, { signal: controller.signal });
    controller.signal.dispatchEvent(new Event("abort"));
    window.dispatchEvent(new Event(type));
    const afterSynthetic = { aborted: controller.signal.aborted, calls, count: count() };
    if (realAbort) controller.abort();
    else window.removeEventListener(type, listener);
    window.dispatchEvent(new Event(type));
    return { afterSynthetic, afterCleanup: { aborted: controller.signal.aborted, calls, count: count() } };
  });
  const native = await observeInChromium(t, run, false);
  assert.deepEqual(native, [false, true].map((aborted) => ({
    afterSynthetic: { aborted: false, calls: 1, count: undefined }, afterCleanup: { aborted, calls: 1, count: undefined },
  })));
  assert.deepEqual(await observeInChromium(t, run), native.map(({ afterSynthetic, afterCleanup }) => ({
    afterSynthetic: { ...afterSynthetic, count: 1 }, afterCleanup: { ...afterCleanup, count: 0 },
  })));
});

test("MessageChannel counts queued and delivered work but not posts to a closed peer", { timeout: 10000 }, async (t) => {
  const observed = await observeInChromium(t, async () => {
    const pending = () => retention.resourceCounts().pending.message;
    const open = new MessageChannel(), closed = new MessageChannel();
    closed.port1.postMessage("discard queued");
    const queuedBeforeClose = pending();
    closed.port2.close();
    closed.port1.postMessage("discard later");
    const afterPeerClose = pending();
    closed.port1.close();
    const delivered = new Promise((resolve) => open.port2.addEventListener("message", (event) => {
      resolve({ data: event.data, pending: pending() });
    }, { once: true }));
    open.port1.postMessage("deliver");
    open.port1.close(); // Closing the sender must not discard work already sent to an open peer.
    const queuedForDelivery = pending();
    open.port2.start();
    const delivery = await delivered;
    open.port2.close();
    return { queuedBeforeClose, afterPeerClose, queuedForDelivery, delivery, afterDelivery: pending() };
  });
  assert.deepEqual(observed, { queuedBeforeClose: 1, afterPeerClose: 0, queuedForDelivery: 1,
    delivery: { data: "deliver", pending: 0 }, afterDelivery: 0 });
});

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

test("forced GC releases a view captured by an aborted listener but still finds a live leak", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, testHook: (page, cycle) => page.evaluate((cycle) => {
    const screen = document.getElementById("screen"), controller = new AbortController();
    const type = "retain-view", touched = "data-retention-fired";
    if (cycle === 1) controller.signal.addEventListener("abort", (event) => event.stopImmediatePropagation(), { once: true });
    window.addEventListener(type, () => screen.setAttribute(touched, ""), { signal: controller.signal });
    if (cycle === 2) return; // The un-aborted listener is the only intentional strong root.
    window.clientSource.addEventListener("tick", function afterDisposal() {
      if (screen.isConnected) return;
      window.clientSource.removeEventListener("tick", afterDisposal);
      controller.abort();
      window.dispatchEvent(new Event(type));
      if (screen.hasAttribute(touched)) throw new Error("Chromium kept the aborted listener");
    });
  }, cycle) });
  assert.equal(result.failure, null, JSON.stringify(result.failure));
  assert.ok(result.contextClosed);
  const [aborted, live] = result.cycles;
  assert.deepEqual(aborted.resources.listeners, []);
  assert.deepEqual(aborted.dom.retained, {});
  assert.deepEqual(live.resources.listeners, ["window:retain-view:bubble"]);
  assert.equal(live.dom.retained[2]?.screen, 1);
  assert.deepEqual(result.signals, [{ cycle: 2, kind: "active-resources" }, { cycle: 2, kind: "reachable-detached-dom" }]);
});

test("an abort observed after GC makes that sample inconclusive", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, testHook: (page) => page.evaluate(() => {
    const controller = new AbortController();
    window.addEventListener("late-abort", () => {}, { signal: controller.signal });
    const count = retention.resourceCounts;
    retention.resourceCounts = (...args) => {
      controller.abort();
      return count(...args);
    };
  }) });
  assert.ok(result.contextClosed);
  assert.equal(result.outcome, "failed");
  assert.equal(result.failure.cycle, 1);
  assert.equal(result.failure.phase, "check detached DOM reachability and resource counts");
  assert.match(result.failure.reason, /listener abort changed during heap collection/);
  const { pageHeap, resources, dom } = result.cycles[0];
  assert.deepEqual({ pageHeap, resources, dom }, { pageHeap: null, resources: null, dom: null });
});

test("a sampled row moved outside the mount stays connected and fails disposal", { timeout: 20000 }, async () => {
  const asset = react["app.js"] + `
    const mountNative = window.retentionMount;
    window.retentionMount = (host) => {
      const unmount = mountNative(host);
      return () => {
        const row = host.querySelector("tr[data-row]");
        unmount();
        document.body.append(row);
      };
    };
  `;
  const result = await sampleRetention(browser, "react", { ...react, "app.js": asset }, { cycles: 2 });
  assert.equal(result.outcome, "failed");
  assert.equal(result.failure.cycle, 1);
  assert.equal(result.failure.phase, "dispose native view");
  assert.match(result.failure.reason, /sampled row from cycle 1 remains connected outside the mount host/);
  assert.equal(result.cycles[0].operations, 18);
  assert.ok(result.contextClosed);
});

test("a detached sampled screen reattached by the quiet tick fails the post-disposal check", { timeout: 20000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, testHook: (page) => page.evaluate(() => {
    const screen = document.getElementById("screen");
    window.clientSource.addEventListener("tick", function reattach() {
      if (screen.isConnected) return;
      document.body.append(screen);
      window.clientSource.removeEventListener("tick", reattach);
    });
  }) });
  assert.equal(result.outcome, "failed");
  assert.equal(result.failure.cycle, 1);
  assert.equal(result.failure.phase, "check detached DOM reachability and resource counts");
  assert.match(result.failure.reason, /sampled screen from cycle 1 remains connected outside the mount host/);
  assert.equal(result.cycles[0].operations, 18);
  assert.ok(result.contextClosed);
});

test("a stalled browser evaluation has a phase deadline and closes the actual context", { timeout: 10000 }, async () => {
  const result = await sampleRetention(browser, "react", react, { cycles: 2, timeoutMs: 3000,
    testHook: (page) => page.evaluate(() => new Promise(() => {})) });
  assert.deepEqual(result.failure, { cycle: 1, phase: "install test control", reason: "install test control: deadline exceeded" });
  assert.ok(result.contextClosed);
  assert.deepEqual(browser.contexts(), []);
});
