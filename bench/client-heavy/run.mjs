import assert from "node:assert/strict";
import { createServer } from "node:http";
import { writeFileSync, renameSync } from "node:fs";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { join, resolve, relative, extname, isAbsolute, dirname } from "node:path";
import { pathToFileURL } from "node:url";
import { cpus, platform, release } from "node:os";
import { selectedApps, definition } from "../workloads/registry.mjs";
import { clientCaptureSchema, validateClientCapture } from "../workloads/client.mjs";
import { buildApps, readLatestStable, root, sha256 } from "./build.mjs";
import { installObserver } from "./observer.mjs";
import { Evidence, closeObserved, clock, json, failure } from "./evidence.mjs";
import { options, comparisonBlocks } from "./contract.mjs";
import { launchBrowser, browserIdentity, nodeIdentity } from "./launch.mjs";
export { options } from "./contract.mjs";

export const comparisonSchema = "client-heavy-native/v4";

export async function serve(directory) {
  const base = resolve(directory);
  const server = createServer(async (req, res) => {
    try {
      const path = decodeURIComponent(new URL(req.url, "http://local").pathname);
      const file = resolve(base, "." + (path.endsWith("/") ? `${path}index.html` : path));
      const rel = relative(base, file);
      if (rel.startsWith("..") || isAbsolute(rel)) return res.writeHead(403).end();
      const body = await readFile(file);
      res.writeHead(200, { "content-type": ({ ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json" })[extname(file)] ?? "application/octet-stream", "cache-control": "no-store" }).end(body);
    } catch { res.writeHead(404).end(); }
  });
  await new Promise((ok, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", ok); });
  let closed = false;
  server.once("close", () => { closed = true; });
  return { url: `http://127.0.0.1:${server.address().port}`, isClosed: () => closed && !server.listening,
    close: () => new Promise((ok, reject) => { server.close((error) => error ? reject(error) : ok()); server.closeAllConnections(); }) };
}

// This function is evaluated by Playwright. It drives the real DOM's controls, never a reducer.
export async function dispatchOperation({ op, measure }) {
  const o = window.clientObserver, startedAt = performance.now();
  if (op.kind === "filter") {
    const input = document.getElementById("filter");
    if (!input || input.disabled) throw new Error("native-control-missing");
    if (!o.visible(input)) throw new Error("native-control-not-visible");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, op.text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } else {
    const selector = op.kind === "select" ? `[data-select="${op.key}"]` : op.kind === "remove" ? `[data-remove="${op.key}"]`
      : op.kind === "sort" ? `#sort-${op.direction}` : op.kind === "tick" ? (op.count === o.loaded().cards.length ? "#tick-all" : "#tick-small") : `#${op.kind}`;
    const control = document.querySelector(selector);
    if (!control || control.disabled) throw new Error("native-control-missing");
    if (!o.visible(control)) throw new Error("native-control-not-visible");
    control.click();
  }
  await o.settle();
  const endedAt = performance.now();
  return { startedAt, endedAt, timeOrigin: performance.timeOrigin, elapsedMs: measure ? endedAt - startedAt : null, dom: o.dom(), at: o.now() };
}

export async function journey(browser, url, app, workload, settings, timeoutMs, testHook, measure = false) {
  let context, page, timer, pass, closing, contextClosed = false;
  const records = [], actions = [], requests = [], errors = [];
  const http = [], httpIndex = new Map(), responses = [];
  const abort = new AbortController();
  const lifecycle = { clock: "node-performance", timeOrigin: performance.timeOrigin, contextCreatedAt: null, close: null,
    deadline: { timeoutMs, scheduledAt: null, firedAt: null, aborted: false, cancelledAt: null } };
  const timing = { schema: "client-heavy-timing/v1", clock: "browser-performance", timeOrigin: null, mount: null, operations: [] };
  let observing = false, networkAt = 0, apiAt = 0, phase = "context", readyMs = null;
  const closeContext = () => closing ??= closeObserved("context", () => context.close(), () => contextClosed);
  const network = async () => {
    const api = await page.evaluate(() => window.clientObserver.network);
    const result = requests.slice(networkAt).concat(api.slice(apiAt)); networkAt = requests.length; apiAt = api.length;
    return result;
  };
  try {
    context = await browser.newContext({ viewport: { width: 1100, height: 800 }, serviceWorkers: "block" });
    lifecycle.contextCreatedAt = clock();
    context.on("close", () => { contextClosed = true; });
    lifecycle.deadline.scheduledAt = clock();
    timer = setTimeout(() => {
      lifecycle.deadline.firedAt = clock(); abort.abort("journey-timeout"); lifecycle.deadline.aborted = abort.signal.aborted;
      void closeContext();
    }, timeoutMs);
    phase = "load";
    page = await context.newPage();
    page.setDefaultTimeout(Math.min(timeoutMs, 10000));
    page.setDefaultNavigationTimeout(Math.min(timeoutMs, 10000));
    context.on("request", (request) => {
      if (observing) requests.push({ transport: "http", method: request.method(), resourceType: request.resourceType() });
      const receipt = { id: http.length, path: new URL(request.url()).pathname, method: request.method(), resourceType: request.resourceType(),
        startedAt: clock(), endedAt: null, status: null, body: null, failure: null };
      httpIndex.set(request, receipt); http.push(receipt);
    });
    context.on("response", (response) => {
      const receipt = httpIndex.get(response.request());
      if (receipt) responses.push((async () => {
        receipt.status = response.status();
        try { const bytes = await response.body(); receipt.body = { bytes: bytes.length, sha256: sha256(bytes) }; }
        catch (error) { receipt.failure = failure(error); }
        receipt.endedAt = clock();
      })());
    });
    context.on("requestfailed", (request) => {
      const receipt = httpIndex.get(request);
      if (receipt) { receipt.failure = { name: "RequestFailed", diagnosticSha256: sha256(request.failure()?.errorText ?? "unknown") }; receipt.endedAt = clock(); }
    });
    page.on("websocket", () => { if (observing) requests.push({ transport: "websocket" }); });
    page.on("pageerror", (error) => errors.push({ kind: "pageerror", name: error.name, sha256: sha256(error.message) }));
    page.on("console", (msg) => { if (msg.type() === "error") errors.push({ kind: "console-error", sha256: sha256(msg.text()) }); });
    await page.addInitScript(installObserver);
    await page.goto(`${url}/${app}/`, { waitUntil: "networkidle" });
    await page.waitForFunction(() => typeof window.clientMount === "function");
    timing.timeOrigin = await page.evaluate(() => performance.timeOrigin);
    records.push(await page.evaluate(() => window.clientObserver.begin()));
    const start = await page.evaluate(() => { const startedAt = performance.now(); window.clientMount(); return { startedAt, timeOrigin: performance.timeOrigin }; });
    assert.equal(start.timeOrigin, timing.timeOrigin, "mount clock changed");
    phase = "readiness";
    await page.waitForFunction(() => document.getElementById("screen") && window.clientObserver.owned().subscriptions > 0);
    const initial = await page.evaluate(async () => { const o = window.clientObserver; await o.settle(); return { kind: "initial", at: o.now(), data: o.loaded(), dom: o.dom(), readyAt: performance.now() }; });
    timing.mount = { startedAt: start.startedAt, endedAt: initial.readyAt, recordAt: initial.at, recordIndex: records.length };
    assert.ok(start.startedAt >= records[0].at - 0.01 && start.startedAt <= initial.at + 0.01
      && initial.readyAt >= initial.at - 0.01 && initial.readyAt >= start.startedAt, "invalid mount clock");
    readyMs = initial.readyAt - start.startedAt; delete initial.readyAt;
    records.push({ ...initial, errors: [...errors] });
    records.push(await page.evaluate(() => ({ kind: "resources", at: window.clientObserver.now(), owned: window.clientObserver.owned() })));
    assert.ok(initial.at <= records.at(-1).at && timing.mount.endedAt <= records.at(-1).at + 0.01, "mount outside observation");
    assert.equal(initial.dom.rows.length, workload.rowCount, "initial loaded row count");
    assert.equal(initial.dom.cards.length, workload.dashboardCount, "initial loaded card count");
    assert.ok(records.at(-1).owned.subscriptions > 0, "real active subscription required");
    observing = true;
    if (testHook) await testHook(page);
    for (const operation of workload.operations) {
      phase = operation.id;
      const result = await page.evaluate(dispatchOperation, { op: operation, measure });
      assert.ok(result.timeOrigin === timing.timeOrigin && result.startedAt >= records.at(-1).at - 0.01
        && result.endedAt >= result.startedAt && result.endedAt <= result.at + 0.01
        && result.elapsedMs === (measure ? result.endedAt - result.startedAt : null), "invalid action clock");
      timing.operations.push({ operation: operation.id, startedAt: result.startedAt, endedAt: result.endedAt,
        timeOrigin: result.timeOrigin, recordAt: result.at, recordIndex: records.length });
      if (measure) actions.push({ operation: operation.id, kind: operation.kind, elapsedMs: result.elapsedMs });
      records.push({ kind: "operation", at: result.at, operation, dom: result.dom, network: await network(), errors: [...errors] });
    }
    phase = "detach";
    records.push(await page.evaluate(() => ({ kind: "detach", at: window.clientObserver.now() })));
    await page.evaluate(async () => { await window.clientDetach(); await window.clientObserver.settle(); });
    assert.equal(await page.evaluate(() => window.clientObserver.detached()), true, "native unmount must detach screen");
    records.push(await page.evaluate(() => ({ kind: "resources", at: window.clientObserver.now(), owned: window.clientObserver.owned() })));
    phase = "cleanup-probe";
    const probeAt = await page.evaluate((input) => { window.clientProbe(input.count); return window.clientObserver.now(); }, workload.cleanupProbe);
    records.push({ kind: "cleanup-probe", at: probeAt, input: workload.cleanupProbe, network: await network() });
    await page.evaluate(async (ms) => { await window.clientObserver.wait(ms); await window.clientObserver.settle(); }, settings.cleanupObservationMs);
    records.push(await page.evaluate(() => ({ kind: "resources", at: window.clientObserver.now(), owned: window.clientObserver.owned() })));
    const final = await page.evaluate(() => ({ kind: "state", at: window.clientObserver.now(), dom: window.clientObserver.dom(), owned: window.clientObserver.owned() }));
    records.push({ ...final, network: await network(), errors: [...errors] });
    const capture = { schema: clientCaptureSchema, app, effectiveWorkload: workload, outcome: "captured", reason: null, records };
    phase = "oracle";
    assert.ok(records.every((r) => !r.owned || r.owned.subscriptions <= r.owned.listeners), "unaccounted subscription");
    const earliest = lifecycle.timeOrigin + lifecycle.contextCreatedAt - timing.timeOrigin - 1;
    const latest = lifecycle.timeOrigin + clock() - timing.timeOrigin + 1;
    assert.ok(records.every(({ at }) => at >= earliest && at <= latest)
      && [timing.mount, ...timing.operations].every(({ startedAt, endedAt }) => startedAt >= earliest && endedAt <= latest),
    "browser-clock-outside-context");
    const oracle = validateClientCapture(workload, capture, settings);
    pass = { capture, oracle, readyMs, actions: measure ? actions : null, resourceDetails: await page.evaluate(() => window.clientObserver.listenerDetails()), failure: null };
  } catch (error) {
    const capture = { schema: clientCaptureSchema, app, effectiveWorkload: workload, outcome: "failed", reason: `native-${phase}-failed`, records: null };
    pass = { capture, oracle: validateClientCapture(workload, capture, settings), readyMs: null, actions: null,
      failure: { phase, diagnostic: error.message.startsWith("client contract:") ? error.message : error.name, diagnosticSha256: sha256(String(error)), records, errors } };
  } finally {
    await Promise.all(responses);
    clearTimeout(timer); lifecycle.deadline.cancelledAt = clock();
    if (context) lifecycle.close = await closeContext();
  }
  for (const receipt of http) if (receipt.endedAt === null) {
    receipt.endedAt = clock(); receipt.failure = { name: "RequestIncomplete", diagnosticSha256: sha256("context-closed-before-response") };
  }
  if (!passReady({ oracle: pass.oracle, lifecycle }) || lifecycle.deadline.cancelledAt > lifecycle.deadline.scheduledAt + timeoutMs + 1
    || requests.length !== networkAt || errors.length) {
    pass.readyMs = null; pass.actions = null;
    pass.oracle.functionalPassed = false;
    pass.failure ??= { phase: "terminal", diagnostic: "deadline, closure, network or browser error" };
  }
  return { ...pass, timing, lifecycle, requests: http };
}

const contextCloseObserved = (life) => life?.close?.returned === true && life.close.observed === true && life.close.failure == null;
const passReady = ({ oracle, lifecycle }) => oracle.functionalPassed === true && contextCloseObserved(lifecycle) && lifecycle.deadline?.firedAt === null;

export async function captureComparison(output, order, capture, checkActive) {
  const { selectedApps, effectiveWorkload: workload } = output;
  assert.equal(order.length, comparisonBlocks, "missing comparison block");
  let lastClose = 0;
  for (const [index, block] of [selectedApps, ...order].entries()) {
    assert.deepEqual(new Set(block), new Set(selectedApps), "incomplete block");
    assert.equal(block.length, selectedApps.length, "duplicate app");
    const measure = index > 0;
    for (const app of block) {
      checkActive();
      const build = output.builds[app];
      if (build.outcome !== "built") continue;
      if (!measure) output.cells[app] = { outcome: "failed", qualification: null, measurements: [], readyForMeasurement: false };
      const cell = output.cells[app];
      if (measure && !passReady(cell.qualification)) continue;
      const pass = await capture(app, measure ? "measurement" : "qualification");
      if (measure) cell.measurements.push(pass);
      else cell.qualification = pass;
      const { lifecycle, requests, actions, readyMs } = pass;
      if (lifecycle.contextCreatedAt !== null) {
        assert.ok(contextCloseObserved(lifecycle), "native-context-not-closed");
        assert.ok(lifecycle.contextCreatedAt >= lastClose && lifecycle.close.endedAt >= lifecycle.contextCreatedAt,
          "overlapping browser contexts");
        lastClose = lifecycle.close.endedAt;
      }
      if (!passReady(pass)) continue;
      const paths = new Set();
      for (const request of requests) {
        const path = request.path === `/${app}/` ? "index.html" : request.path.slice(app.length + 2);
        if (!request.path.startsWith(`/${app}/`) || request.method !== "GET" || request.failure || request.status !== 200
          || !Object.hasOwn(build.artifacts, path) || request.body?.sha256 !== build.artifacts[path]
          || performance.timeOrigin + request.startedAt > pass.timing.timeOrigin + pass.capture.records[0].at + 1) break;
        paths.add(path);
      }
      if (paths.size !== Object.keys(build.artifacts).length || requests.length !== paths.size
        || !Number.isFinite(readyMs) || readyMs < 0 || (measure && (actions?.length !== workload.operations.length
          || !workload.operations.every(({ id, kind }, i) => actions[i]?.operation === id && actions[i].kind === kind
            && Number.isFinite(actions[i].elapsedMs) && actions[i].elapsedMs >= 0)))) {
        pass.failure = { phase: "sample", diagnostic: "invalid distribution or incomplete timings" };
        pass.oracle.functionalPassed = false;
        pass.readyMs = null; pass.actions = null;
      }
      if (cell.measurements.length === comparisonBlocks && cell.measurements.every(passReady)) {
        cell.outcome = "passed";
        cell.readyForMeasurement = true;
      }
    }
  }
}

export async function finishRun(output, out, { browser, server, closeBrowser = () => browser.close(), interruptCleanup, isInterrupted, signals = [] }) {
  output.cleanupFailures = [];
  output.terminal = { clock: "node-performance", timeOrigin: performance.timeOrigin, signals, resources: [] };
  if (interruptCleanup) {
    try { await interruptCleanup; }
    catch (error) { output.cleanupFailures.push({ resource: "browser-interrupt", ...failure(error) }); }
  }
  for (const [resource, instance, close, observed] of [["browser", browser, closeBrowser, () => typeof browser.isConnected === "function" ? browser.isConnected() === false : null],
    ["server", server, () => server.close(), () => server.isClosed?.() ?? null]]) {
    const receipt = instance ? await closeObserved(resource, close, observed) : { resource, state: "not-created" };
    output.terminal.resources.push(receipt);
    if (receipt.failure) output.cleanupFailures.push({ resource, ...receipt.failure });
    if (!instance || receipt.returned !== true || receipt.observed !== true) output.passed = false;
  }
  const interrupted = isInterrupted();
  if (output.cleanupFailures.length) output.passed = false;
  for (const app of output.selectedApps) {
    const buildFailed = output.builds?.[app]?.outcome === "failed";
    output.cells[app] ??= { outcome: buildFailed ? "failed" : "not-run", reason: buildFailed ? "native-build-failed"
      : interrupted ? "native-runner-interrupted" : "runner-failed-before-adapter", qualification: null, measurements: [], readyForMeasurement: false };
    await writeFile(join(out, `${app}.json`), json(output.cells[app]));
  }
  const staged = join(out, "result.json.tmp");
  await writeFile(staged, json(output), { flag: "wx" });
  // Include cancellation during the write before the atomic publication.
  if (interrupted || isInterrupted()) {
    output.failure = { reason: "native-runner-interrupted", name: "Interrupted", diagnosticSha256: sha256(json(signals)) };
    output.passed = false;
    writeFileSync(staged, json(output));
  }
  renameSync(staged, join(out, "result.json"));
}

export async function run(args) {
  const config = options(args);
  const order = config.measurementOrder;
  // Refuse reuse: stale artifacts must never become evidence for this invocation.
  await mkdir(dirname(config.out), { recursive: true });
  await mkdir(config.out, { recursive: false });
  const evidence = new Evidence(root, config.out);
  const provenance = { commit: null, node: process.version, platform: platform(), release: release(),
    cpu: cpus()[0]?.model ?? "unknown", logicalCpus: cpus().length, browser: null, passes: 1 + order.length };
  const apps = selectedApps("client-heavy");
  const output = { schema: comparisonSchema, group: "client-heavy", round: config.round, profile: config.invocation.effective.profile,
    effectiveWorkload: config.workload, settings: config.settings, timeoutMs: config.timeoutMs, provenance,
    measurementOrder: order, selectedApps: apps, definition: definition("client-heavy"),
    builds: Object.fromEntries(apps.map((app) => [app, { outcome: "not-run", reason: "runner-failed-before-build" }])),
    cells: {}, passed: false, readyForLoad: false, collection: { rankingEligible: false } };
  let server, browser, closeBrowser, interrupted = false, interruptCleanup;
  const signals = [], abort = new AbortController();
  const interrupt = (signal) => {
    interrupted = true;
    abort.abort(signal); signals.push({ signal, at: clock(), aborted: abort.signal.aborted });
    interruptCleanup ??= browser && Promise.resolve().then(() => closeBrowser());
    // Handle the rejection immediately, but retain it for final cleanup evidence.
    interruptCleanup?.catch(() => {});
  };
  const onInt = () => interrupt("SIGINT"), onTerm = () => interrupt("SIGTERM");
  process.on("SIGINT", onInt); process.on("SIGTERM", onTerm);
  try {
    provenance.commit = evidence.source();
    const policy = readLatestStable();
    output.latestStable = policy.candidates.map(({ app, status, latestStableEligible, blockers }) => ({ app, status, latestStableEligible, blockers }));
    for (const row of policy.candidates.filter((row) => row.status === "unsupported")) output.cells[row.app] = {
      outcome: "unsupported", reason: row.reason, qualification: null, measurements: [], readyForMeasurement: false };
    const cargo = await evidence.tool("cargo", ["--version", "--verbose"], "cargo-version");
    assert.equal(cargo.receipt.status, 0, "native-cargo-unavailable");
    provenance.cargo = cargo.stdout.toString().split(/\r?\n/)[0];
    const nativeDirectory = join(config.out, "native");
    await buildApps(config.workload, nativeDirectory, "cargo", evidence, output.builds, policy);
    assert.ok(!interrupted, "native-runner-interrupted");
    // Keep build failures even when no browser can be launched for the other apps.
    for (const app of output.selectedApps) if (output.builds[app].outcome === "failed") output.cells[app] = {
      outcome: "failed", reason: "native-build-failed", qualification: null, measurements: [], readyForMeasurement: false };
    const { chromium } = await import("playwright");
    server = await serve(nativeDirectory);
    const launched = await launchBrowser(chromium);
    browser = launched.browser; closeBrowser = launched.close;
    assert.ok(!interrupted, "native-runner-interrupted");
    provenance.browser = browser.version();
    provenance.nodeImage = (await nodeIdentity(evidence)).executable;
    provenance.browserImage = (await browserIdentity(evidence, launched)).executable;
    await captureComparison(output, order, (app, phase) =>
      journey(browser, server.url, app, config.workload, config.settings, config.timeoutMs, undefined, phase === "measurement"),
      () => assert.ok(!interrupted, "native-runner-interrupted"));
    assert.equal(evidence.source(), provenance.commit, "source changed during comparison");
    output.passed = apps.every((app) => output.cells[app].outcome === "passed");
  } catch (error) {
    output.failure = { reason: interrupted ? "native-runner-interrupted" : "runner-failed", ...failure(error) };
  } finally {
    try { await finishRun(output, config.out, { browser, server, closeBrowser, interruptCleanup, isInterrupted: () => interrupted, signals }); }
    finally { process.off("SIGINT", onInt); process.off("SIGTERM", onTerm); }
  }
  return output;
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try { const result = await run(process.argv.slice(2)); process.exitCode = result.passed ? 2 : 1; }
  catch (error) { console.error(error.message); process.exitCode = 1; }
}
