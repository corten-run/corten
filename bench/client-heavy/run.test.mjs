import assert from "node:assert/strict";
import test, { mock } from "node:test";
import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { join, resolve, relative, isAbsolute } from "node:path";
import { options, captureComparison, exitCode, finishRun, serve, run } from "./run.mjs";
import { here, root } from "./build.mjs";
import { Evidence } from "./evidence.mjs";
import { selectedApps } from "../workloads/registry.mjs";

const argv = ["remote", "--profile", "client-heavy-comparison-v1", "--out", "work"];
const workload = options(argv).workload;
const artifacts = { "index.html": "html", "app.js": "js" };
const sample = {
  oracle: { functionalPassed: true }, readyMs: 1,
  lifecycle: { contextCreatedAt: 1, close: { endedAt: 2, returned: true, observed: true }, deadline: { firedAt: null } },
  timing: { timeOrigin: performance.timeOrigin }, capture: { records: [{ at: 1 }] },
  requests: Object.entries(artifacts).map(([name, sha256]) => ({ path: `/react/${name}`, method: "GET", status: 200, startedAt: 0, body: { sha256 } })),
  actions: workload.operations.map(({ id, kind }) => ({ operation: id, kind, elapsedMs: 1 })),
};

test("the runner exits 0 for a pass and 1 for anything else", () => {
  assert.equal(exitCode({ passed: true }), 0);
  assert.equal(exitCode({ passed: false }), 1);
});

for (const kind of ["invalid-lock", "missing-lock", "missing-manifest"]) test(`a version file that cannot be read retains every candidate before any build (${kind})`, { timeout: 15000 }, async () => {
  const work = resolve(here, "work");
  await mkdir(work, { recursive: true });
  const scratch = await mkdtemp(join(work, "version-accounting-")), out = join(scratch, "attempt");
  const input = resolve(root, "bench/browser", kind === "missing-manifest" ? "package.json" : "package-lock.json");
  const read = fs.readFileSync;
  let reads = 0;
  mock.method(fs, "readFileSync", (path, ...args) => {
    if (resolve(String(path)) !== input) return read(path, ...args);
    reads++;
    if (kind === "invalid-lock") return "{";
    throw Object.assign(new Error("private version file diagnostic"), { code: "ENOENT" });
  });
  syncBuiltinESMExports();
  mock.method(Evidence.prototype, "source", () => "a".repeat(40));
  try {
    const output = await run([...argv.slice(0, -1), out]);
    assert.equal(reads, 1);
    assert.equal(output.failure.reason, "runner-failed");
    assert.equal(output.passed, false);
    assert.deepEqual(output.selectedApps, selectedApps("client-heavy"));
    for (const app of output.selectedApps) {
      assert.equal(output.builds[app].outcome, "not-run");
      assert.equal(output.cells[app].outcome, "not-run");
      assert.equal(output.cells[app].qualification, null);
      assert.deepEqual(output.cells[app].measurements, []);
      assert.equal(output.cells[app].readyForMeasurement, false);
      assert.deepEqual(JSON.parse(await readFile(join(out, `${app}.json`), "utf8")), output.cells[app]);
    }
    const saved = JSON.parse(await readFile(join(out, "result.json"), "utf8"));
    assert.deepEqual(saved, output);
    assert.ok(!JSON.stringify(saved).includes("private version file diagnostic"));
    assert.ok(output.terminal.resources.every((row) => row.state === "not-created"));
    await assert.rejects(run([...argv.slice(0, -1), out]), { code: "EEXIST" });
  } finally {
    mock.restoreAll(); syncBuiltinESMExports();
    const rel = relative(work, scratch);
    assert.ok(rel && !rel.startsWith("..") && !isAbsolute(rel), "remove only the owned scratch directory");
    await rm(scratch, { recursive: true });
  }
});

test("only the fixed remote comparison, complete roster and workload are accepted", () => {
  const comparison = options(argv);
  assert.deepEqual(selectedApps("client-heavy"), ["corten", "react", "vue", "solid", "svelte", "remix"]);
  for (const args of [[], ["remote"], ["../x", ...argv.slice(1)], argv.slice(0, -1), [...argv, "--apps", "corten"],
    ["remote", "--profile", "unknown", "--out", "work"]]) assert.throws(() => options(args));
  assert.equal(comparison.workload.rowCount, 100);
  assert.equal(comparison.workload.largeRowCount, 1000);
  assert.equal(comparison.workload.appendCount, 100);
  assert.equal(comparison.workload.dashboardCount, 200);
  for (const override of [["--rows", "14"], ["--seed", "99"], ["--timeout-ms", "60000"], ["--cargo", "other"]])
    assert.throws(() => options([...argv, ...override]));
});

test("comparison completes qualification first, rotates the full roster and never retries a failed sample", async () => {
  const apps = selectedApps("client-heavy"), { measurementOrder } = options(argv);
  assert.deepEqual(measurementOrder, [apps, [...apps.slice(2), ...apps.slice(0, 2)], [...apps.slice(4), ...apps.slice(0, 4)]]);
  const output = { selectedApps: apps, effectiveWorkload: workload, builds: Object.fromEntries(apps.map((app) => [app, { artifacts, outcome: app === "solid" ? "not-run" : "built" }])),
    cells: { solid: { outcome: "unsupported", measurements: [] } } }, calls = [];
  await captureComparison(output, measurementOrder, async (app, phase) => {
    calls.push({ app, phase });
    const pass = structuredClone(sample);
    pass.lifecycle.contextCreatedAt = calls.length;
    pass.lifecycle.close.endedAt = calls.length + 1;
    pass.requests[0].path = `/${app}/`;
    pass.requests[1].path = `/${app}/app.js`;
    if (app === "vue" && phase === "qualification") pass.oracle.functionalPassed = false;
    if (app === "react" && calls.length === 7) pass.lifecycle.deadline.firedAt = 1;
    return pass;
  }, () => {});
  assert.deepEqual(calls, [
    ...apps.filter((app) => app !== "solid").map((app) => ({ app, phase: "qualification" })),
    ...measurementOrder.flat().filter((app) => app !== "solid" && app !== "vue").map((app) => ({ app, phase: "measurement" })),
  ]);
  assert.equal(output.cells.vue.measurements.length, 0);
  assert.equal(output.cells.react.measurements.length, 3); assert.equal(output.cells.react.outcome, "failed");
  assert.equal(output.cells.corten.measurements.length, 3); assert.equal(output.cells.corten.outcome, "passed");
  assert.equal(output.cells.solid.outcome, "unsupported");
});

test("comparison retains an unclosed sample and does not start another context", async () => {
  const apps = selectedApps("client-heavy"), { measurementOrder } = options(argv);
  const output = { selectedApps: apps, effectiveWorkload: workload, builds: Object.fromEntries(apps.map((app) => [app, { artifacts, outcome: "built" }])), cells: {} };
  let measured = 0, at = 0;
  await assert.rejects(captureComparison(output, measurementOrder, async (app, phase) => {
    const pass = structuredClone(sample);
    pass.lifecycle.contextCreatedAt = ++at;
    pass.lifecycle.close.endedAt = at + 1;
    pass.requests[0].path = `/${app}/`;
    pass.requests[1].path = `/${app}/app.js`;
    if (phase === "measurement") { measured++; pass.lifecycle.close.observed = false; }
    return pass;
  }, () => {}), /native-context-not-closed/);
  assert.equal(measured, 1);
  assert.equal(output.cells[apps[0]].measurements.length, 1);
  assert.equal(output.cells[apps[0]].readyForMeasurement, false);
});

for (const [name, damage] of [
  ["wrong distribution", (p) => { p.requests[1].body.sha256 = "other"; }],
  ["missing bundle", (p) => { p.requests.pop(); }],
  ["missing action", (p) => { p.actions.pop(); }],
  ["wrong action", (p) => { p.actions[0].kind = "clear"; }],
  ["negative time", (p) => { p.actions[0].elapsedMs = -1; }],
  ["missing mount", (p) => { p.readyMs = null; }],
  ["failed oracle", (p) => { p.oracle.functionalPassed = false; }],
]) test(`a single bad sample fails the comparison: ${name}`, async () => {
  const output = { selectedApps: ["react"], effectiveWorkload: workload, builds: { react: { outcome: "built", artifacts } }, cells: {} };
  let calls = 0;
  await captureComparison(output, Array(3).fill(output.selectedApps), async () => {
    const pass = structuredClone(sample);
    pass.lifecycle.contextCreatedAt = ++calls;
    pass.lifecycle.close.endedAt = calls + 1;
    if (calls === 3) damage(pass);
    return pass;
  }, () => {});
  assert.equal(calls, 4);
  assert.equal(output.cells.react.outcome, "failed");
  assert.equal(output.cells.react.measurements[1].oracle.functionalPassed, false);
});

test("a later context failure preserves an app's completed third measurement", async () => {
  const apps = ["react", "vue"], builds = Object.fromEntries(apps.map((app) => [app, { artifacts, outcome: "built" }]));
  const output = { selectedApps: apps, effectiveWorkload: workload, builds, cells: {} };
  let at = 0;
  await assert.rejects(captureComparison(output, Array(3).fill(apps), async (app) => {
    const pass = structuredClone(sample);
    pass.lifecycle.contextCreatedAt = ++at;
    pass.lifecycle.close.endedAt = at + 1;
    for (const r of pass.requests) r.path = r.path.replace("/react/", "/" + app + "/");
    if (at === 8) pass.lifecycle.close.observed = false;
    return pass;
  }, () => {}), /native-context-not-closed/);
  assert.equal(output.cells.react.outcome, "passed");
  assert.equal(output.cells.vue.outcome, "failed");
});

test("a missing block, a missing app or a reused sample cannot pass", async () => {
  const output = { selectedApps: ["react"], effectiveWorkload: workload, builds: { react: { outcome: "built", artifacts } }, cells: {} };
  for (const order of [[["react"]], [["react"], [], ["react"]], Array(3).fill(["react"])]) {
    await assert.rejects(captureComparison(output, order, async () => structuredClone(sample), () => {}),
      /missing comparison block|incomplete block|overlapping browser contexts/);
    assert.notEqual(output.cells.react?.outcome, "passed");
  }
});

test("external build receipts and source-unbound generator binaries cannot qualify apps", () => {
  for (const flag of ["--built", "--generator"]) assert.throws(() => options([...argv, flag, "forged.json"]), /unknown/);
});

for (const interrupted of [false, true]) test(`failed browser cleanup still closes the server and saves evidence (${interrupted ? "interrupted" : "normal"})`, async () => {
  const work = resolve(here, "work");
  await mkdir(work, { recursive: true });
  const out = await mkdtemp(join(work, "cleanup-test-")), server = await serve(out);
  const failure = new Error("private browser cleanup diagnostic"), cells = { corten: { outcome: "passed" } };
  const output = { selectedApps: ["corten", "react"], cells, passed: true };
  let serverClosed = false, browserCloses = 0;
  const interruptCleanup = interrupted ? Promise.reject(failure) : undefined; interruptCleanup?.catch(() => {});
  try {
    await finishRun(output, out, { browser: { async close() { browserCloses++; throw failure; } },
      server: { async close() { await server.close(); serverClosed = true; } }, interruptCleanup, isInterrupted: () => interrupted });
    assert.equal(serverClosed, true);
    assert.equal(browserCloses, 1);
    await assert.rejects(fetch(server.url));
    const saved = JSON.parse(await readFile(join(out, "result.json"), "utf8"));
    assert.equal(saved.passed, false);
    assert.equal(saved.cells.corten.outcome, "passed");
    assert.equal(saved.cells.react.reason, interrupted ? "native-runner-interrupted" : "runner-failed-before-adapter");
    assert.deepEqual(saved.cleanupFailures.map((f) => f.resource), interrupted ? ["browser-interrupt", "browser"] : ["browser"]);
    assert.ok(saved.cleanupFailures.every((f) => f.name === "Error" && /^[a-f0-9]{64}$/.test(f.diagnosticSha256)));
    assert.ok(!JSON.stringify(saved).includes(failure.message));
  } finally {
    if (!serverClosed) await server.close();
    const rel = relative(work, out);
    assert.ok(rel && !rel.startsWith("..") && !isAbsolute(rel), "remove only the owned scratch directory");
    await rm(out, { recursive: true });
  }
});

for (const file of ["react.json", "result.json.tmp"]) test(`an interrupt during ${file} output prevents diagnostic success`, async (t) => {
  const work = resolve(here, "work");
  await mkdir(work, { recursive: true });
  const out = await mkdtemp(join(work, "interrupt-test-"));
  t.after(async () => {
    const path = relative(work, out);
    assert.ok(path && !isAbsolute(path) && !path.startsWith(".."));
    await rm(out, { recursive: true });
  });
  const output = { selectedApps: ["react"], cells: { react: { outcome: "passed" } }, passed: true };
  await finishRun(output, out, { browser: { close() {}, isConnected: () => false }, server: { close() {}, isClosed: () => true },
    isInterrupted: () => fs.existsSync(join(out, file)) });
  const saved = JSON.parse(await readFile(join(out, "result.json")));
  assert.equal(saved.passed, false);
  assert.equal(saved.failure.reason, "native-runner-interrupted");
});

test("server cleanup failure is saved and makes an otherwise passing run fail", async () => {
  const work = resolve(here, "work");
  await mkdir(work, { recursive: true });
  const out = await mkdtemp(join(work, "cleanup-test-"));
  const output = { selectedApps: [], cells: {}, passed: true };
  let browserClosed = false;
  try {
    await finishRun(output, out, { browser: { async close() { browserClosed = true; } },
      server: { async close() { throw new Error("server cleanup failed"); } }, isInterrupted: () => false });
    assert.equal(browserClosed, true);
    const saved = JSON.parse(await readFile(join(out, "result.json"), "utf8"));
    assert.equal(saved.passed, false);
    assert.deepEqual(saved.cleanupFailures.map((f) => f.resource), ["server"]);
  } finally {
    const rel = relative(work, out);
    assert.ok(rel && !rel.startsWith("..") && !isAbsolute(rel));
    await rm(out, { recursive: true });
  }
});
