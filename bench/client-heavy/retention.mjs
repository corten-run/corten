import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { clientSnapshot } from "../workloads/client.mjs";
import { selectedApps } from "../workloads/registry.mjs";
import { sha256 } from "./evidence.mjs";
import { dispatchOperation } from "./run.mjs";
import { buildRetention, workload } from "./retention-build.mjs";
import { installRetention } from "./retention-observer.mjs";

const cleanupMs = 5000, quietMs = 100, cycleLimit = 40;
const operations = workload.operations.slice(0, -1); // Dispose the populated view, rather than clearing the rows first.
const expected = Array.from({ length: operations.length + 1 }, (_, index) => clientSnapshot(workload, index));

async function bounded(ms, label, work) {
  assert.ok(ms > 0, `${label}: deadline exceeded`);
  let timer;
  try {
    return await Promise.race([Promise.resolve().then(work), new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(`${label}: deadline exceeded`)), Math.ceil(ms));
    })]);
  } finally { clearTimeout(timer); }
}

const diagnostic = (error) => String(error?.message ?? error).slice(0, 360);
const noLiveResources = (r) => r.subscriptions === 0 && !r.listeners.length && !r.timers && !r.refused && Object.values(r.pending).every((n) => n === 0);
function verifyState(dom, index, previous) {
  const { rows, cards, filter, ...state } = dom;
  const strip = (values, prior = []) => {
    const identities = new Map(prior.map(({ id, node }) => [id, node]));
    return values.map(({ node, ...value }) => {
      assert.ok(!identities.has(value.id) || identities.get(value.id) === node, `surviving ${value.id} replaced its DOM node`);
      return value;
    });
  };
  assert.ok(isDeepStrictEqual({ ...state, rows: strip(rows, previous?.rows), cards: strip(cards, previous?.cards) }, expected[index]), "visible DOM differs from the workload oracle");
  const input = operations.slice(0, index).findLast((op) => ["filter", "clear", "create-small", "replace-small", "create-large"].includes(op.kind));
  assert.equal(filter, input?.text ?? "", "wrong controlled filter value");
}

async function heap(cdp) {
  const { usedSize, totalSize } = await cdp.send("Runtime.getHeapUsage");
  assert.ok(Number.isFinite(usedSize) && usedSize > 0 && Number.isFinite(totalSize) && totalSize >= usedSize, "page JavaScript heap sample unavailable");
  return { usedBytes: usedSize, capacityBytes: totalSize };
}

export async function sampleRetention(browser, app, assets, { cycles = 12, timeoutMs = 45000, testHook } = {}) {
  assert.ok(Number.isSafeInteger(cycles) && cycles >= 2 && cycles <= cycleLimit, `expected 2-${cycleLimit} cycles`);
  assert.ok(Number.isSafeInteger(timeoutMs) && timeoutMs > 0 && timeoutMs <= 45000, "invalid diagnostic deadline");
  const result = { app, outcome: "failed", assets: Object.fromEntries(Object.entries(assets).map(([name, text]) => [name, sha256(text)])),
    baseline: null, cycles: [], failure: null, contextClosed: false };
  const deadline = performance.now() + timeoutMs;
  let context, closed = false, phase, cycle = 0, contextAttempted = false;
  const step = (name, fn) => { phase = name; return bounded(deadline - performance.now(), name, fn); };
  try {
    context = await step("open context", () => {
      contextAttempted = true;
      return browser.newContext({ viewport: { width: 1100, height: 800 }, serviceWorkers: "block" });
    });
    context.on("close", () => { closed = true; });
    const page = await step("open page", () => context.newPage());
    const cdp = await step("attach Chromium memory probe", () => context.newCDPSession(page));
    const base = `http://127.0.0.1/${app}/`;
    const files = new Map(Object.entries(assets).map(([name, body]) => [name === "index.html" ? base : base + name, body]));
    let boot = true, unexpectedRequests = 0, errors = 0, navigations = 0, extraPages = 0;
    await step("install network boundary", () => context.route("**/*", (route) => {
      const request = route.request(), url = request.url();
      if (boot && request.method() === "GET" && files.has(url)) {
        const body = files.get(url); files.delete(url);
        return route.fulfill({ contentType: url === base ? "text/html; charset=utf-8" : "text/javascript", body });
      }
      unexpectedRequests++;
      return route.abort();
    }));
    await step("install WebSocket boundary", () => context.routeWebSocket("**/*", (socket) => { unexpectedRequests++; return socket.close(); }));
    page.on("framenavigated", () => { navigations++; });
    context.on("page", () => { extraPages++; });
    page.on("pageerror", () => { errors++; });
    page.on("console", (message) => { if (message.type() === "error") errors++; });
    await step("install observer", () => page.addInitScript(installRetention, app));
    await step("load app once", () => page.goto(base, { waitUntil: "load" }));
    boot = false;
    assert.equal(files.size, 0, "not all expected initial assets were used");
    const checkBoundary = () => {
      assert.equal(unexpectedRequests, 0, "unexpected HTTP or WebSocket request");
      assert.equal(navigations, 1, "app navigated or opened another document");
      assert.ok(extraPages === 0 && context.pages().length === 1, "unexpected browser page");
      assert.equal(errors, 0, "browser error (including failed requests)");
    };
    const identity = await step("verify initial document", () => page.evaluate(() => {
      const empty = document.getElementById("mount");
      if (empty.childNodes.length) throw new Error("app mounted during bootstrap");
      if (!window.retentionMount && !(window.clientMount && window.clientDetach)) throw new Error("missing app lifecycle");
      empty.remove();
      retention.bindSource();
      return window.retention.identity;
    }));
    const checkDocument = (token) => { assert.equal(token, identity, "the document was replaced"); checkBoundary(); };
    const collect = async () => {
      const beforeGc = await page.evaluate(() => retention.pruneAborted());
      await cdp.send("HeapProfiler.collectGarbage"); await cdp.send("HeapProfiler.collectGarbage");
      return { beforeGc, pageHeap: await heap(cdp) };
    };
    const initial = await step("sample bootstrap resources", () => page.evaluate(() => ({ token: retention.identity, resources: retention.resourceCounts() })));
    checkDocument(initial.token);
    result.baseline = { resources: initial.resources, pageHeap: (await step("sample initial heap", collect)).pageHeap };
    phase = "verify bootstrap quiescence";
    assert.ok(noLiveResources(initial.resources), "bootstrap left active resources; see baseline.resources");
    let preceding = initial.resources;
    for (cycle = 1; cycle <= cycles; cycle++) {
      const sample = { cycle, operations: 0, mountedSubscriptions: null, resources: null, pageHeap: null, dom: null };
      result.cycles.push(sample);
      await step("mount native view", () => page.evaluate((cycle) => retention.mount(cycle), cycle));
      const mounted = await step("check fresh mounted state", () => page.evaluate(() => ({
        state: clientObserver.dom(), subscriptions: retention.resourceCounts().subscriptions, token: retention.identity,
      })));
      checkDocument(mounted.token);
      sample.mountedSubscriptions = mounted.subscriptions;
      assert.equal(mounted.subscriptions, preceding.subscriptions + 1, "mount did not add exactly one live dashboard subscription");
      verifyState(mounted.state, 0);
      if (testHook) await step("install test control", () => testHook(page, cycle));
      let previous = mounted.state;
      for (const [index, op] of operations.entries()) {
        const observation = await step(op.id + " " + op.kind, () => page.evaluate(dispatchOperation, { op, measure: false }));
        checkBoundary(); verifyState(observation.dom, index + 1, previous);
        previous = observation.dom;
        sample.operations++;
      }
      await step("dispose native view", () => page.evaluate(() => retention.unmount()));
      await step("drive independent post-disposal tick and settle", () => page.evaluate(({ count, ms }) => retention.quiet(count, ms), { count: workload.cleanupProbe.count, ms: quietMs }));
      const { beforeGc, pageHeap } = await step("collect garbage and sample page heap", collect);
      const after = await step("check detached DOM reachability and resource counts", () => page.evaluate((beforeGc) => ({
        token: retention.identity, resources: retention.resourceCounts(beforeGc), dom: retention.sample(),
      }), beforeGc));
      checkDocument(after.token);
      sample.pageHeap = pageHeap;
      sample.resources = preceding = after.resources;
      sample.dom = after.dom;
    }
    const signals = result.cycles.flatMap(({ cycle, resources, dom }) => [
      ...(!noLiveResources(resources) ? [{ cycle, kind: "active-resources" }] : []),
      ...(Object.keys(dom.retained).length ? [{ cycle, kind: "reachable-detached-dom" }] : []),
    ]);
    result.signals = signals;
    result.outcome = signals.length ? "retention-observed" : "passed";
  } catch (error) { result.failure = { cycle: cycle || null, phase, reason: diagnostic(error) }; }
  finally {
    try {
      if (context) {
        await bounded(cleanupMs, "close context", () => context.close());
        assert.ok(closed, "context close event not observed");
      } else assert.ok(!contextAttempted, "context creation did not settle before deadline");
      result.contextClosed = true;
    } catch (error) { result.cleanupFailure = diagnostic(error); result.outcome = "failed"; }
  }
  return result;
}

export async function runRetention({ cycles, cortenGenerated }) {
  const { chromium } = await import("playwright");
  const apps = selectedApps("client-heavy");
  const result = { scope: "untimed-local-lifecycle-only", requestedCycles: cycles, workloadSha256: workload.sha256,
    operationsPerCycle: operations.length, quietMs, chromium: null, apps: [] };
  let server, browser;
  try {
    server = await chromium.launchServer({ headless: true, timeout: 15000 });
    browser = await chromium.connect(server.wsEndpoint(), { timeout: 5000 });
    result.chromium = browser.version();
    for (const app of apps) {
      if (app === "corten" && !cortenGenerated) {
        result.apps.push({ app, outcome: "not-run", reason: "provide --corten-generated from this checkout's client generator" });
        continue;
      }
      let assets;
      try { assets = await buildRetention(app, cortenGenerated); }
      catch (error) { result.apps.push({ app, outcome: "build-failed", reason: diagnostic(error) }); continue; }
      const row = await sampleRetention(browser, app, assets, { cycles });
      result.apps.push(row);
      if (!row.contextClosed || !browser.isConnected()) break;
    }
  } catch (error) { result.apparatusFailure = diagnostic(error); }
  finally {
    if (server) {
      const child = server.process();
      const exited = () => child.exitCode !== null || child.signalCode !== null;
      try {
        await bounded(cleanupMs, "close Chromium", () => server.close());
        assert.ok(exited() && !browser?.isConnected(), "Chromium shutdown not observed");
      } catch (error) {
        result.cleanupFailure = diagnostic(error);
        if (!exited()) try { await bounded(cleanupMs, "kill owned Chromium", () => server.kill()); }
        catch (error) { result.killFailure = diagnostic(error); }
      }
      result.browserExited = exited();
    }
  }
  for (const app of apps.slice(result.apps.length)) result.apps.push({ app, outcome: "not-run", reason: "browser or context did not settle" });
  result.passed = result.browserExited === true && !result.cleanupFailure && !result.apparatusFailure && result.apps.every((row) => row.outcome === "passed");
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const { values } = parseArgs({ options: { cycles: { type: "string", default: "12" }, "print-workload": { type: "boolean" }, "corten-generated": { type: "string" } } });
    if (values["print-workload"]) process.stdout.write(JSON.stringify(workload) + "\n");
    else {
      const cycles = Number(values.cycles);
      assert.ok(/^\d+$/.test(values.cycles) && cycles >= 2 && cycles <= cycleLimit, `expected --cycles 2-${cycleLimit}`);
      const result = await runRetention({ cycles, cortenGenerated: values["corten-generated"] });
      process.stdout.write(JSON.stringify(result, null, 2) + "\n");
      process.exitCode = result.passed ? 0 : 1;
      // A Playwright transport that outlives both cleanup bounds must not keep the
      // CLI running indefinitely. Its lack of observed closure remains a failure.
      if (result.cleanupFailure) process.stdout.write("", () => process.exit(1));
    }
  } catch (error) { console.error(diagnostic(error)); process.exitCode = 1; }
}
