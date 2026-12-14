import assert from "node:assert/strict";
import test from "node:test";
import { workerRound } from "./workers-fixture.mjs";
import { inspectCatalog, renderCatalog } from "./report.mjs";

const sample = workerRound().summary;
const result = () => structuredClone(sample);

test("unfinished, failed, dirty, check-only, missing checks and subset runs are never baselines", () => {
  for (const change of [
    (s) => { delete s.finishedAt; s.complete = false; },
    (s) => { s.finishedAt = "not a timestamp"; },
    (s) => { s.failures.push({ app: "gin", stage: "load", error: "timeout" }); },
    (s) => { s.cleanupFailures.push({ resource: "owned container", error: "busy" }); },
    (s) => { s.dirty = true; }, (s) => { delete s.dirty; },
    (s) => { s.checksPassed = false; }, (s) => { s.options.checkOnly = true; },
    (s) => { delete s.tools; },
    (s) => { s.tools.k6.version = "wrong"; },
    (s) => { s.tools.checker.imageId = "missing"; },
    (s) => { s.options.build = false; },
    (s) => { s.timingDisposition = "gated-functional"; },
    (s) => { s.apps.corten.checks.api.failure = {}; },
    (s) => { delete s.apps.drogon; },
  ]) {
    const s = result(); change(s);
    assert.equal(inspectCatalog(s).baseline, false);
  }
});
test("partial medians show collected passes without turning missing values into zeros", () => {
  const s = result();
  s.options.passes = 3;
  const runs = s.apps.corten.runs["fixture-page"];
  runs.push({ ...structuredClone(runs[0]), pass: 2 });
  runs[0].phases.sat64.successfulRps = 100;
  runs[1].phases.sat64.successfulRps = 200;
  delete s.apps.corten.runs["api-page"];
  const report = inspectCatalog(s);
  assert.equal(report.baseline, false);
  assert.equal(report.apps.corten["fixture-page"].rps.median, 150);
  assert.equal(report.apps.corten["api-page"].rps, null);
  assert.match(renderCatalog(report), /150 \[100, 200\] \(2\/3\)/);
  assert.match(renderCatalog(report), /pending/);
});
test("available sat64 from a failed later phase is explicitly partial", () => {
  const s = result();
  s.apps.corten.runs["fixture-page"][0].complete = false;
  s.apps.corten.runs["fixture-page"][0].failed = "sat256 timeout";
  const report = inspectCatalog(s);
  assert.equal(report.baseline, false);
  assert.equal(report.apps.corten["fixture-page"].passes, 1);
  assert.ok(report.warnings.some((s) => /whole run did not complete/.test(s)));
});
test("low application CPU and a busy two-worker upstream are limits, not diagnosed causes", () => {
  const s = result();
  s.apps.corten.runs["fixture-page"][0].phases.sat64.cpuAvgPct = 72;
  s.apps.corten.runs["api-page"][0].phases.sat64.upstream.highCpu = true;
  const report = inspectCatalog(s);
  assert.ok(report.warnings.some((s) => /72.0%.*not proven capacity/.test(s)));
  assert.ok(report.warnings.some((s) => /busy fixed two-worker upstream/.test(s)));
});
test("missing or invalid CPU/memory metrics cannot certify a baseline", () => {
  for (const [key, value] of [["rps", 0], ["perCpuSecond", null], ["memMaxMiB", NaN], ["p95", -1], ["failed", 1], ["dropped", 1]]) {
    const s = result();
    s.apps.corten.runs["fixture-page"][0].phases.sat64[key] = value;
    assert.equal(inspectCatalog(s).baseline, false, key);
  }
});
test("wrong identity or duplicate pass numbers are rejected", () => {
  assert.throws(() => inspectCatalog(result(), "b".repeat(40)), /commit differs/);
  for (const change of [(s) => { s.workload = "marketplace-v2"; }, (s) => { s.round = "r17"; },
    (s) => { s.apps.corten.runs["fixture-page"].push(s.apps.corten.runs["fixture-page"][0]); }]) {
    const s = result(); change(s);
    assert.throws(() => inspectCatalog(s));
  }
});
test("aggregate correctness flags cannot override missing or contradictory evidence", () => {
  for (const change of [(s) => { delete s.fixtureSha256; }, (s) => { s.fixtureSha256 = "b".repeat(64); },
    (s) => { delete s.apps.corten.checks.api; }, (s) => { s.apps.gin.checks.fixture.jsonRecords = 0; },
    (s) => { s.apps.express.checks.api.profiles.pop(); }, (s) => { s.apps.aspnet.checks.fixture.profiles[0].forms = false; },
    (s) => { s.apps.gin.checks.api.upstream.uncachedJson = false; }, (s) => { s.apps.drogon.checks.fixture.pages = 0; },
    (s) => { s.apps.fastapi.checks.fixture.profiles[0] = s.apps.fastapi.checks.fixture.profiles[1]; },
    (s) => { s.apps.fastapi.checks.fixture.profiles[0].javaScriptEnabled = "false"; },
    (s) => { s.apps.corten.checks.fixture.pages = 96; },
    (s) => { s.apps.corten.checks.api.pages = 119; },
    (s) => { s.apps.corten.failures = [{ stage: "load", error: "timeout" }]; }]) {
    const s = result(); change(s); assert.equal(inspectCatalog(s).baseline, false);
  }
});
test("configuration and every competitor's variability remain visible", () => {
  const a = result();
  const before = renderCatalog(inspectCatalog(a));
  assert.match(before, /duration 3 s; warmup 2 s; fixed rate 150 req\/s/);
  assert.match(before, /load \| 4.0 \| unpinned/);
  a.options.duration = 1; a.options.warmup = 1; a.options.rate = 1; a.measurement.fixedRate = 1;
  const after = renderCatalog(inspectCatalog(a));
  assert.notEqual(before, after);
  assert.match(after, /duration 1 s; warmup 1 s; fixed rate 1 req\/s/);
  a.options.passes = 3;
  const [run] = a.apps.gin.runs["fixture-page"];
  a.apps.gin.runs["fixture-page"] = [1, 200, 10000].map((rate, i) => {
    const pass = structuredClone(run);
    pass.pass = i + 1;
    pass.phases.sat64.successfulRps = rate;
    return pass;
  });
  assert.match(renderCatalog(inspectCatalog(a)), /gin.*200 \[1, 10,000\]/);
  for (const change of [(s) => { delete s.options.duration; }, (s) => { delete s.measurement.cpus.load; },
    (s) => { s.measurement.fixedRate = 42; }, (s) => { s.startedAt = s.finishedAt; s.finishedAt = "2026-11-07T15:00:00Z"; }]) {
    const s = result(); change(s); assert.equal(inspectCatalog(s).baseline, false);
  }
});
test("CPU placement must satisfy the same range, disjointness and quota rules as the runner", () => {
  for (const change of [(s) => { s.measurement.cpus.app.cpuset = s.measurement.cpus.load.cpuset = "0"; },
    (s) => { s.measurement.cpus.load.cpuset = "7-4"; },
    (s) => { s.measurement.cpus.load.cpuset = "4,4"; },
    (s) => { s.measurement.cpus.load.cpuset = "4096"; },
    (s) => { s.measurement.cpus.load.cpuset = ""; },
    (s) => { s.measurement.cpus.app.quota = 2; }]) {
    const s = result(); change(s); assert.equal(inspectCatalog(s).baseline, false);
  }
  const s = result();
  for (const role of ["app", "load", "api"]) s.measurement.cpus[role].cpuset = null;
  assert.equal(inspectCatalog(s).baseline, true, "unpinned quota-only mode is an explicit supported configuration");
});
