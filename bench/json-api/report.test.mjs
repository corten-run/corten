import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { descriptor, k6Image, nodeImage, payloads, runtimeContext, verifyRuntime } from "./contract.mjs";
import { verifyFunctionalFailure, verifyFunctionalLiveness, verifyFunctional } from "./evidence.mjs";
import { deriveProductionPhase } from "./production.mjs";
import { gateFunctionalFixture, productionFixture } from "./production-fixtures.mjs";
import { inspectJson, renderJson } from "./report.mjs";
import { timedCaseProjection } from "./timed-outcomes.mjs";

const folder = mkdtempSync(join(tmpdir(), "json-report-"));
test.after(() => { assert.equal(dirname(folder), join(tmpdir(), ".")); rmSync(folder, { recursive: true, force: true }); });
const base = await productionFixture(folder), key = descriptor().cases[0].key, api = descriptor().cases[1].key;
const copy = () => structuredClone(base.summary);
test("a different roster cannot be reported", () => {
  const summary = copy();
  summary.group.apps.pop();
  assert.throws(() => inspectJson(summary), /selection differs/);
});

test("a complete negative raw attempt retains all selected apps but no gated comparison", () => {
  for (const profile of descriptor().cases) {
    const f = gateFunctionalFixture({ ...base, summary: copy() }, "corten", profile), report = inspectJson(f.summary);
    assert.equal(report.baseline, false); assert.equal(report.attemptComplete, true, report.warnings.join("\n"));
    assert.equal(report.functionalAttemptComplete, true);
    assert.deepEqual(report.outcomes, descriptor().apps.map((app) => ({ app, outcome: app === "corten" ? "failed" : "passed" })));
    assert.deepEqual(report.comparisonEligibleApps, []);
    assert.equal(report.apps.corten[profile.key].functional, false);
    assert.ok(Object.values(report.apps).every((rows) => Object.values(rows).every((r) => !r.complete && r.attemptComplete)));
  }
});

test("a functional failure gates every timing", () => {
  const summary = copy(), checked = summary.apps.corten.checks[key];
  delete checked.functional;
  checked.failure = true;
  summary.timingDisposition = "gated-functional";
  assert.equal(inspectJson(summary).attemptComplete, false);
  assert.deepEqual(inspectJson(summary).comparisonEligibleApps, []);
});

test("a functional failure cannot qualify with saved timings but no group gate", () => {
  const summary = copy(), checked = summary.apps.fastapi.checks[api];
  delete checked.functional;
  checked.failure = true;
  // The runner would gate the whole group. Keep the positive timing and suite flags to test a contradictory summary.
  const report = inspectJson(summary);
  assert.ok(report.warnings.some(w => w.includes("global timing disposition differs")));
  assert.equal(report.baseline, false);
  assert.deepEqual(report.comparisonEligibleApps, []);
  const row = report.apps.fastapi[api];
  assert.equal(row.passes, summary.options.passes);
  assert.equal(row.complete, false);
  assert.equal(row.comparisonEligible, null);
});

test("a failed check still requires complete responses, healthy participants and the expected identity", () => {
  const profile = descriptor().cases[0], f = gateFunctionalFixture({ ...base, summary: copy() }, "corten", profile);
  const c = f.summary.apps.corten.checks[key];
  const verify = (failure, raw) => {
    verifyRuntime(raw.runtime, c.identity, runtimeContext(f.summary, profile));
    verifyFunctionalLiveness(raw, failure);
    verifyFunctionalFailure(failure, raw.events, c.identity, payloads[profile.payload].records());
  };
  verify(f.load(f.failure), f.load(c.raw));
  for (const change of [
    v => delete v.attempt.requests[0].response, v => v.exit.expired = true, v => v.exit.code = 137,
    v => v.identity.commit = "b".repeat(40), v => v.attempt.requests[0].path = "/wrong",
    (_, r) => r.events.pop(), (_, r) => r.runtime.quota++, (_, r) => delete r.liveness,
    (_, r) => r.liveness.app.oomKilled = true, (_, r) => r.liveness.upstream.running = false,
    (_, r) => r.liveness.app.restartCount = 1,
  ]) {
    const failure = f.load(f.failure), raw = f.load(c.raw);
    change(failure, raw);
    assert.throws(() => verify(failure, raw));
  }
});
const inspect = inspectJson;

test("complete JSON baseline requires all 40 functional and raw timing cells without an audit bundle", () => {
  const report = inspect(copy()); assert.equal(report.baseline, true, report.warnings.join("\n"));
  assert.equal(Object.keys(report.apps).length, 10);
  assert.ok(Object.values(report.apps).every((rows) => Object.keys(rows).length === 4 && Object.values(rows).every((r) => r.complete)));
  const markdown = renderJson(report); assert.match(markdown, /aspnet-aot/); assert.match(markdown, /catalog-v1/); assert.match(markdown, /marketplace-v2/);
  assert.match(markdown, /Functional checks do not prove native serialization/);
});

test("positive successful throughput with no successes is refused even when the projection agrees", () => {
  const summary = copy(), app = summary.apps.fastapi, run = app.runs[api][0];
  const m = run.phases.sat64.metrics;
  m.counts.ok = 0;
  m.counts.timeout = m.failed = m.requests;
  m.targetOutcome = m.loadOutcome = "failed";
  assert.ok(m.successfulRps > 0);
  app.projections[api] = timedCaseProjection([{ pass: run.pass,
    phases: Object.fromEntries(Object.entries(run.phases).map(([phase, saved]) => [phase, saved.metrics])) }], 1);
  const report = inspectJson(summary);
  assert.equal(report.baseline, false);
  assert.equal(report.apps.fastapi[api].comparisonEligible, null);
  assert.ok(report.warnings.some(w => w.includes("successful request rate")));
});

test("a claimed pass at the load CPU bound invalidates the entire comparison", () => {
  const s = copy();
  s.apps.corten.runs[key][0].phases.sat64.metrics.apparatus.load.cpuMaxPctUpper = s.measurement.cpus.load.quota * 80;
  const report = inspect(s);
  assert.equal(report.baseline, false);
  assert.deepEqual(report.comparisonEligibleApps, []);
  assert.equal(report.apps.corten[key].passes, 0);
});

test("an app fault cannot hide a shared load fault, and idle upstream workers cannot qualify", () => {
  for (const change of [
    m => { m.samples = 0; m.apparatus.load.memMaxBytes = 2 ** 31; },
    m => { for (const u of [m.upstream, m.apparatus.upstream]) u.processes[1].counted = 0; },
    m => { for (const u of [m.upstream, m.apparatus.upstream]) u.processes[1].peak = 0; },
  ]) {
    const s = copy(); change(s.apps.corten.runs[api][0].phases.sat64.metrics);
    const report = inspect(s);
    assert.deepEqual(report.comparisonEligibleApps, []);
    assert.equal(report.apps.corten[api].passes, 0);
  }
});

test("missing samples, at-limit generator memory and counted upstream saturation are not verified passes", () => {
  for (const change of [
    m => { m.samples = 0; }, m => { m.apparatus.load.samples = 0; },
    m => { m.apparatus.load.memMaxBytes = 2 ** 31; },
    m => { m.upstream.cpuUsec = Math.ceil(160 * 10000 * m.requests / m.rps); },
  ]) {
    const s = copy();
    change(s.apps.corten.runs[api][0].phases.sat64.metrics);
    const report = inspect(s);
    assert.equal(report.baseline, false);
    assert.equal(report.apps.corten[api].passes, 0);
  }
});
test("missing workers or contradictory upstream headroom invalidate all peers", () => {
  for (const change of [
    u => { u.processes[1].peak = 80; }, u => { u.processes.pop(); },
    u => { u.processes[2].role = "worker-1"; }, u => { u.cpuAvgPct = -1; },
  ]) {
    const s = copy();
    change(s.apps.corten.runs[api][0].phases.sat64.metrics.upstream);
    assert.deepEqual(inspect(s).comparisonEligibleApps, []);
  }
});

test("CPU averages must be nonnegative and no higher than their peaks", () => {
  for (const value of [-1, 5000]) {
    const s = copy();
    s.apps.corten.runs[key][0].phases.sat64.metrics.cpuAvgPct = value;
    assert.equal(inspect(s).baseline, false);
  }
});

test("JSON timing requires retained executable provenance, never today's identity for old data", () => {
  for (const field of ["version", "versionOutput", "repoDigests", "platform"]) {
    const summary = copy(); delete summary.tools.k6[field];
    const report = inspect(summary);
    assert.equal(report.baseline, false, field);
    assert.ok(report.warnings.some((warning) => warning.startsWith("configuration:")));
  }
  const summary = copy(); summary.tools.k6.versionOutput = "k6 v2.3.0";
  assert.equal(inspect(summary).baseline, false);
});

test("a missing, reordered, duplicate or wrong-profile effective schedule cannot certify a baseline", () => {
  for (const mutate of [
    (s) => { delete s.timingPlan; },
    (s) => { [s.timingPlan[0], s.timingPlan[1]] = [s.timingPlan[1], s.timingPlan[0]]; },
    (s) => { s.timingPlan[1] = structuredClone(s.timingPlan[0]); },
    (s) => { s.timingPlan[0].profile.target = "page"; },
  ]) {
    const s = copy(); mutate(s); const report = inspect(s);
    assert.equal(report.baseline, false);
    assert.ok(report.warnings.some((warning) => warning.includes("missing/wrong effective timing plan")));
  }
});

test("missing/extra app/source/payload/target evidence cannot form a baseline", () => {
  for (const change of [
    (s) => { delete s.apps["aspnet-aot"]; }, (s) => { s.apps.other = s.apps.corten; },
    (s) => { delete s.apps.gin.checks[api]; }, (s) => { delete s.apps.corten.images["marketplace-v2"]; },
    (s) => { s.apps.corten.checks["catalog-v1-fixture-neutral-page"] = s.apps.corten.checks[key]; },
    (s) => { s.apps.corten.checks[key].identity.source = "api"; },
    (s) => { s.apps.corten.checks[key].identity.payload = "marketplace-v2"; },
    (s) => { s.apps.corten.runs[key][0].identity.target = "page"; },
    (s) => { s.apps.corten.runs[key].push(structuredClone(s.apps.corten.runs[key][0])); },
  ]) { const s = copy(); change(s); assert.equal(inspect(s).baseline, false); }
  const s = copy(); s.options.apps.pop(); assert.throws(() => inspect(s), /selection/);
});

test("duplicate pass numbers are rejected even with the requested number of entries", () => {
  const s = copy(), run = s.apps.corten.runs[key][0]; s.options.passes = 3;
  s.apps.corten.runs[key] = [run, structuredClone(run), structuredClone(run)];
  const report = inspect(s); assert.equal(report.baseline, false);
  assert.ok(report.warnings.some((message) => message.includes(`corten ${key} timing`) && message.includes("duplicate/wrong pass")));
});

test("wrong/dirty/changed commit, image, tools or CPU configuration are never complete", () => {
  for (const change of [
    (s) => { s.commitAfter = "b".repeat(40); }, (s) => { delete s.commitAfter; }, (s) => { s.dirtyAfter = true; },
    (s) => { s.dirty = true; }, (s) => { s.commit = "b".repeat(40); },
    (s) => { s.apps.aspnet.images["catalog-v1"] = s.apps["aspnet-aot"].images["catalog-v1"]; },
    (s) => { s.apps.corten.images["catalog-v1"].labels["run.corten.json-api.dirty"] = "true"; },
    (s) => { delete s.tools.k6; }, (s) => { s.measurement.cpus.app.quota = 2; },
    (s) => { s.measurement.encoding = "gzip"; }, (s) => { s.finishedAt = "invalid"; },
  ]) { const s = copy(); change(s); assert.equal(inspect(s).baseline, false); }
});

test("a tool image that is not this checkout's pin names the pin and a valid measured commit, never the saved text", () => {
  const configuration = (s) => inspect(s).warnings.filter((w) => w.startsWith("configuration:"));
  const s = copy(); s.tools.node.image = "saved-image\nINJECTED";
  const named = configuration(s);
  assert.ok(named.some((w) => w.includes(`not this checkout's pin ${nodeImage}`) && w.includes(`the measured commit ${s.commit}`)), named.join("\n"));
  assert.ok(named.every((w) => !w.includes("INJECTED")));
  const bad = copy(); bad.tools.k6.image = "saved-image"; bad.commit = "not-a-commit\nINJECTED";
  const unnamed = configuration(bad);
  assert.ok(unnamed.some((w) => w.includes(`not this checkout's pin ${k6Image}`) && w.includes("its measured commit")), unnamed.join("\n"));
  assert.ok(unnamed.every((w) => !w.includes("INJECTED") && !w.includes("saved-image")));
  for (const commit of [["a".repeat(40)], { toString: null }]) {
    const odd = copy(); odd.tools.node.image = "saved-image"; odd.commit = commit;
    const warnings = configuration(odd);
    assert.ok(warnings.some((w) => w.includes(`not this checkout's pin ${nodeImage}`) && w.includes("its measured commit")), warnings.join("\n"));
  }
});

test("missing/corrupted/extra fixed and efficiency aggregates or individual runs cannot be trusted", () => {
  for (const change of [
    (s) => { delete s.apps.corten.aggregates[key]; }, (s) => { delete s.apps.corten.aggregates[key].fixed; },
    (s) => { s.apps.corten.aggregates[key].fixed.perCpuSecond.median = 99999; },
    (s) => { s.apps.corten.aggregates[key].sat256.asked = 3; }, (s) => { s.apps.corten.aggregates[key].fixed.passes = 3; },
    (s) => { s.apps.corten.aggregates[key].extra = {}; }, (s) => { s.apps.corten.aggregates[key].fixed.extra = 1; },
    (s) => { s.apps.corten.runs[key][0].phases.fixed.metrics.cpuUsec *= 2; },
    (s) => { delete s.apps.corten.runs[key][0].warmup; }, (s) => { s.apps.corten.runs[key][0].pass = 2; },
  ]) { const s = copy(); change(s); assert.equal(inspect(s).baseline, false); }
});

test("raw checker observations and load summaries are required and identity-bound", () => {
  for (const [kind, mutate] of [
    ["check", (raw) => { raw.events.pop(); }], ["check", (raw) => { raw.events[1] = raw.events[0]; }],
    ["load", (raw) => { raw.identity.source = "fixture"; }], ["load", (raw) => { raw.k6.root_group.checks["JSON status 200"].fails = 1; }],
    ["load", (raw) => { raw.upstreamReads.after = {}; }], ["load", (raw) => { raw.samples.app = []; }],
    ["load", (raw) => { raw.counters.app.after = raw.counters.app.before; }], ["load", (raw) => { raw.config.mode = "fixed"; }],
  ]) {
    const s = copy(), checked = s.apps.corten.checks[api], run = s.apps.corten.runs[api][0];
    const ref = kind === "check" ? checked.raw : run.phases.sat64.raw;
    const raw = base.load(ref); mutate(raw);
    const p = s.group.cases[1];
    assert.throws(() => kind === "check" ? verifyFunctional(checked.functional, raw.events, p, payloads[p.payload].records())
      : deriveProductionPhase(raw, run.identity, "sat64", s.options, s.tools, runtimeContext(s, p)));
  }
});

test("read-only incomplete report preserves every selected member and labels partial evidence", () => {
  const s = copy(); delete s.apps["aspnet-aot"]; s.apps.corten.runs[key][0].complete = false;
  const report = inspect(s), markdown = renderJson(report);
  assert.equal(report.baseline, false); assert.equal(report.attemptComplete, false);
  assert.deepEqual(report.comparisonEligibleApps, []);
  assert.equal(Object.keys(report.apps).length, 10);
  assert.match(markdown, /INCOMPLETE: not a baseline/); assert.match(markdown, /unverified partial/); assert.match(markdown, /pending/);
});

test("the reporter takes a summary and refuses incomplete or wrong-commit baselines", () => {
  const file = join(folder, "summary.json"), s = copy();
  const run = (...args) => spawnSync(process.execPath, [fileURLToPath(new URL("./report.mjs", import.meta.url)), file, "--require-complete", ...args], { encoding: "utf8" });
  writeFileSync(file, JSON.stringify(s));
  const positive = run("--commit", s.commit);
  assert.equal(positive.status, 0, positive.stderr || positive.stdout.slice(-500));
  assert.equal(run("--commit", "f".repeat(40)).status, 1);
  delete s.apps.corten.runs[key][0].phases.fixed;
  writeFileSync(file, JSON.stringify(s));
  const failed = run();
  assert.equal(failed.status, 1);
  assert.match(failed.stdout, /INCOMPLETE/);
});
