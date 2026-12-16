import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync, statSync } from "node:fs";
import { aggregate, appStop, phases, stageAggregate } from "./run-contract.mjs";
import { report, validateSummary } from "./report.mjs";
import { summaryFixture } from "./saved-fixture.mjs";

test("bounded qualification reports what is unmeasured and cannot mix with another profile", () => {
  const active = summaryFixture();
  const text = report(active);
  assert.match(text, /Feature contract: marketplace-production\/v2\./);
  assert.match(text, /^Connection-flood resistance: not measured\.$/m);

  assert.match(text, /^\| django \| excluded, not timed \| fixture: .+; api: .+ \|$/m);
  assert.doesNotMatch(text, /^\| django \| \d/m);
  const wrongSettings = structuredClone(active);
  wrongSettings.measurement.qualificationSettings = {};
  assert.throws(() => validateSummary(wrongSettings), /qualification settings/);
  const tampered = structuredClone(active);
  tampered.apps.corten.qualification.api.unmeasured = [];
  assert.throws(() => validateSummary(tampered), /bounded qualification differs/);
  const wrongSource = structuredClone(active);
  wrongSource.apps.corten.qualification.api = wrongSource.apps.corten.qualification.fixture;
  assert.throws(() => validateSummary(wrongSource));
});
test("read-only reporter requires every app, locale, source and three complete passes", () => {
  const s = summaryFixture(); validateSummary(s);
  const text = report(s); assert.match(text, /^## Rotating pages \(en-US\/fr-FR\/de-DE\)$/m);
  for (const change of [(v) => { v.dirty = true; }, (v) => { delete v.apps.drogon; }, (v) => { v.options.checkOnly = true; }, (v) => { v.apps.corten.runs["fixture-rotating-page"].pop(); },
    (v) => { v.apps.corten.checks.api.profiles[1] = v.apps.corten.checks.api.profiles[0]; }, (v) => { v.apps.corten.phases["fixture-rotating-page"].sat64.rps.median++; }, (v) => { v.failures.push("broken"); },
    (v) => { v.apps.corten.builtDirty = true; }, (v) => { delete v.apps.corten.builtDirty; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].failed = "broken"; }, (v) => { delete v.finishedAt; }, (v) => { delete v.measurement.cpus; }, (v) => { delete v.apps.corten.runs["api-rotating-page"][0].phases.sat64.upstream; }, (v) => { delete v.apps.corten.runs["fixture-rotating-page"][0].phases.fixed.p95; }]) {
    const bad = structuredClone(s); change(bad); assert.throws(() => validateSummary(bad));
  }
});

test("strict report rejects missing or duplicate JSON runs, profiles, phases and parity evidence", () => {
  const s = summaryFixture();
  for (const change of [
    (v) => { delete v.evidenceVersion; },
    (v) => { v.evidenceVersion = "marketplace-raw/v99"; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].warmup.rps = 1001; },
    (v) => { v.host.cpu = "fixture\n| Framework | req/s |"; },
    (v) => { v.measurement.cpuWindow = "fixture\n| Framework | req/s |"; },
    (v) => { v.measurement.upstream = "| Framework | req/s |"; v.measurement.cpuWindow = "| corten | 999999 |"; },
    (v) => { v.schema = "marketplace-results/v5"; },
    (v) => { v.schema = "marketplace-results/v7"; },
    (v) => { v.options.part = { index: 1, of: 2 }; },
    (v) => { v.options.browserRows = true; },
    (v) => { v.options.apps.reverse(); },
    (v) => { v.options.duration = 301; },
    (v) => { v.runId = "marketplace-w2-0123456789"; },
    (v) => { v.measurement.browserAcceptEncoding = "gzip"; },
    (v) => { v.measurement.encoding = "identity"; },
    (v) => { v.apps.corten.encodingSamples = {}; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].encoding = "browser"; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].phases.fixed.codingCounts = {}; },
    (v) => { v.apps.corten.checks.api.profiles[0].passed = false; },
    (v) => { v.apps.corten.checks.api.source = "fixture"; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].startedAt = v.startedAt; v.apps.nextjs.runs["fixture-rotating-page"][0].startedAt = v.startedAt; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.samples = 1001; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.upstream.samples = 0; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.failedRate = 0.0001; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.requests++; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.cpuUsec++; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.memAvgMiB = 20; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].cold.bytes = 0; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed = null; },
    (v) => { v.measurement.appUpstreamSysctls = {}; },
    (v) => { v.apps.drogon.runs = v.apps.corten.runs; },
    (v) => { v.apps.nextjs.qualification = v.apps.drogon.qualification; },
    (v) => { delete v.schema; },
    (v) => { v.schema = "marketplace-results/v1"; },
    (v) => { v.round = "r16"; },
    (v) => { v.round = "r017"; },
    (v) => { v.measurement.profiles.pop(); },
    (v) => { v.measurement.profiles.push({ key: "fixture-en-US-json", source: "fixture", locale: "en-US", target: "json" }); },
    (v) => { v.measurement.profiles[3] = v.measurement.profiles[0]; },
    (v) => { delete v.apps.corten.runs["fixture-neutral-json"]; },
    (v) => { delete v.apps.corten.phases["api-neutral-json"]; },
    (v) => { v.apps.corten.runs["api-neutral-json"].pop(); },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].locale = "en-US"; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].locale = "en-US"; },
    (v) => { v.apps.corten.runs["api-rotating-page"][0].cold.path = "/marketplace/rotating/item_1"; },
    (v) => { v.apps.corten.runs["api-en-US-json"] = v.apps.corten.runs["api-neutral-json"]; },
    (v) => { v.apps.corten.phases["api-fr-FR-json"] = v.apps.corten.phases["api-neutral-json"]; },
    (v) => { v.apps.corten.runs["api-neutral-json"][2].pass = 2; },
    (v) => { delete v.apps.corten.runs["api-neutral-json"][0].phases.sat256; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.extra = {}; },
    (v) => { delete v.apps.corten.checks.fixture; },
    (v) => { v.apps.corten.checks.fixture.pages--; },
    (v) => { v.apps.corten.checks.api.jsonRecords--; },
    (v) => { v.apps.corten.checks.api.upstream.jsonReserialized = false; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.dropped = 1; },
    (v) => { v.apps.corten.runs["api-neutral-json"][0].phases.fixed.failed = 0.01; },
    (v) => { v.apps.corten.phases["api-neutral-json"].fixed.cpuAvgPct.median++; },
    (v) => { v.apps.corten.phases["api-neutral-json"].fixed.cpuPerRequestUsec.median++; },
  ]) {
    const bad = structuredClone(s); change(bad); assert.throws(() => validateSummary(bad));
  }
});

test("report shows all phases and cost/latency ranges without locale-duplicated JSON tables", () => {
  const s = summaryFixture();
  const text = report(s);
  assert.equal(text.match(/^## Locale-neutral JSON$/gm).length, 1);
  assert.equal(text.match(/^### (Memory|HTTP) source · Browser offer$/gm).length, 4);
  assert.equal(text.match(/^### (Memory|HTTP) source · Identity offer$/gm).length, 4);
  assert.equal(text.match(/^#### Cold start$/gm).length, 4);
  // Each cold start sits under the identity heading, each load phase under the browser one.
  for (const section of text.split(/^### /m).slice(1)) {
    const heading = section.slice(0, section.indexOf("\n"));
    if (/ · Identity offer$/.test(heading)) {
      assert.match(section, /^#### Cold start$/m);
      assert.doesNotMatch(section, /^#### (Fixed|\d+-user)/m);
    }
    if (/ · Browser offer$/.test(heading)) {
      assert.doesNotMatch(section, /^#### Cold start$/m);
      assert.match(section, /^#### Fixed 150 req\/s$/m);
    }
  }
  assert.ok(text.includes("First 200 from container start ms"));
  assert.ok(text.includes("1000.00 [1000.00-1000.00]"));
  assert.equal(text.match(/^#### Fixed 150 req\/s$/gm).length, 4);
  for (const users of [64, 256]) assert.equal(text.match(new RegExp(`^#### ${users}-user closed loop$`, "gm")).length, 4);
  for (const heading of ["p50 ms", "p95 ms", "p99 ms", "CPU %", "CPU us/request", "Steady MiB", "Peak MiB", "Requests/CPU-second"]) assert.ok(text.includes(heading));
  assert.ok(text.includes("66.80 [66.73-66.87]"));
  assert.ok(text.includes("1002.00 [1001.00-1003.00]"));
  assert.ok(text.includes("busy single-process upstream"));
  assert.ok(text.includes("not proven maximum capacity"));
  assert.ok(text.includes("do not measure browser interactivity"));
  assert.doesNotMatch(text, /^## (en-US|fr-FR|de-DE)$/m);
  assert.match(text, /not per-locale throughput/);
  assert.match(text, /^# Marketplace v2 w1/);
});

test("the historical README links resolve without interpreting a historical run", () => {
  const guide = readFileSync(new URL("./README.md", import.meta.url), "utf8");
  for (const name of ["summary.json", "report.md", "commit.txt", "archive-sha256.txt"]) {
    const path = `results/r20/${name}`;
    assert.ok(guide.includes(`](${path})`));
    assert.ok(statSync(new URL(path, import.meta.url)).isFile());
  }
});

test("counted CPU cost is aggregated per pass, not derived by dividing medians", () => {
  const runs = [{ requests: 2, cpuUsec: 10 }, { requests: 10, cpuUsec: 20 }, { requests: 20, cpuUsec: 100 }];
  assert.deepEqual(aggregate(runs).cpuPerRequestUsec, { median: 5, min: 2, max: 5 });
});

test("an app that cannot serve a phase is recorded and marked, and the round still validates (#1128)", () => {
  const s = summaryFixture();
  const runs = s.apps.nextjs.runs["fixture-rotating-page"];
  for (const [i, phase] of [[0, "fixed"], [1, "sat256"]]) Object.assign(runs[i].phases[phase], { failed: 50, failedRate: 50 / runs[i].phases[phase].requests, dropped: phase === "fixed" ? 300 : 0, checksFailed: 50, appOutcome: true });
  for (const phase of ["fixed", "sat256"]) s.apps.nextjs.phases["fixture-rotating-page"][phase] = stageAggregate(runs, phase, 3);
  validateSummary(s);
  const text = report(s);
  assert.ok(text.includes("| nextjs * (1 of 3 passes) |"), "the stage is marked in its table");
  assert.ok(text.includes("App outcome: nextjs fixture-rotating-page fixed pass 1: 50 of 1001 requests failed (5.00%), 300 fixed-rate iterations dropped, 50 checks failed."));
  assert.equal(s.apps.nextjs.phases["fixture-rotating-page"].fixed.appOutcomes, 1);
  Object.assign(s.apps.nextjs.runs["fixture-rotating-page"][2].warmup, { failed: 5, failedRate: 0.005, checksFailed: 5, appOutcome: true });
  assert.ok(report(s).includes("App outcome in warmup (not measured): nextjs fixture-rotating-page pass 3: 5 of 1000 requests failed (0.50%)"));
  for (const change of [
    (v) => { v.apps.nextjs.runs["fixture-rotating-page"][0].phases.fixed.appOutcome = false; },
    (v) => { v.apps.corten.runs["fixture-rotating-page"][0].phases.fixed.appOutcome = true; },
    (v) => { v.apps.nextjs.runs["fixture-rotating-page"][0].phases.fixed.failedRate = 0.5; },
    (v) => { Object.assign(v.apps.nextjs.runs["fixture-rotating-page"][0].phases.fixed, { failed: 1001, failedRate: 1 }); },
    (v) => { v.apps.nextjs.phases["fixture-rotating-page"].fixed.appOutcomes = 0; },
    (v) => { v.apps.nextjs.runs["fixture-rotating-page"][0].phases.fixed.checksFailed = 100; },
  ]) { const bad = structuredClone(s); change(bad); assert.throws(() => validateSummary(bad)); }
});

function stopProfile(s, app, key, pass, phase, state) {
  const runs = s.apps[app].runs[key];
  runs.length = pass;
  const run = runs[pass - 1];
  run.complete = false;
  if (phase === "warmup") delete run.warmup;
  run.phases = Object.fromEntries(phases.slice(0, Math.max(0, phases.indexOf(phase))).map((p) => [p, run.phases[p]]));
  run.stopped = appStop(state, pass, phase);
  for (const p of phases) s.apps[app].phases[key][p] = stageAggregate(runs, p, 3);
}
const oom = { Running: false, OOMKilled: true, ExitCode: 137 };

test("an app whose container stops under load is that app's recorded outcome, and the round still validates (#1128)", () => {
  const s = summaryFixture();
  stopProfile(s, "nextjs", "fixture-rotating-page", 2, "sat64", oom);
  stopProfile(s, "aspnet", "api-neutral-json", 1, "warmup", { Running: false, OOMKilled: false, ExitCode: 1 });
  validateSummary(s);
  assert.equal(s.complete, true);
  const p = s.apps.nextjs.phases["fixture-rotating-page"];
  assert.deepEqual([p.fixed.passes, p.sat64.passes, p.sat256.passes], [2, 1, 1]);
  assert.deepEqual(p.sat64.stopped, { pass: 2, phase: "sat64", exitCode: 137, oomKilled: true });
  const text = report(s);
  const pages = text.split("## Rotating pages (en-US/fr-FR/de-DE)\n")[1].split("\n## ")[0];
  // fewer than three passes say what the number is: of two the lower value in each column on its
  // own (spread), so not one pass's numbers; of one, that pass
  assert.ok(pages.includes("| nextjs (stopped: 2 of 3 passes) | 1000.00 [1000.00-1000.00] |"), "the cold starts keep the passes before the stop, marked");
  assert.ok(pages.includes("| nextjs (stopped: 2 of 3 passes) | 66.73 [66.73-66.80] |"), "so does the fixed stage");
  assert.doesNotMatch(text, /lower pass/, "the mark does not say the numbers come from one pass");
  assert.ok(text.includes("of two passes each number is the lower of the two values in its column"));
  assert.ok(pages.includes("| nextjs (stopped: 1 of 3 passes) | 66.73 [66.73-66.73] |"));
  assert.ok(text.includes("except in a row marked stopped, which has fewer"), "the header does not call every number a three-pass median");
  assert.ok(pages.includes("App stopped: nextjs fixture-rotating-page sat64: its container was OOM-killed (exit code 137) during sat64 in pass 2."));
  assert.doesNotMatch(text, /GiB limit/, "OOMKilled does not say whose limit was hit");
  assert.equal(pages.match(/^App stopped: nextjs /gm).length, 3, "every stage that lost a pass names the stop");
  assert.doesNotMatch(pages, /\| (corten|aspnet)[^|]*stopped/, "other apps keep their results unmarked");
  assert.doesNotMatch(pages.split("### HTTP source · Browser offer\n")[1], /stopped:/, "the app's other profiles still ran");
  assert.ok(text.includes("| aspnet (stopped: 0 of 3 passes) | - | - | - | - | - | - | - | - | - | - |"), "a stage with no pass shows no number");
  assert.ok(text.includes("App stopped: aspnet api-neutral-json fixed: its container exited with code 1 during warmup in pass 1."));
  const runs = (v) => v.apps.nextjs.runs["fixture-rotating-page"];
  for (const change of [
    (v) => { v.apps.nextjs.phases["fixture-rotating-page"].sat64.stopped = null; },
    (v) => { v.apps.corten.phases["fixture-rotating-page"].fixed.stopped = structuredClone(p.sat64.stopped); },
    (v) => { runs(v)[1].stopped.pass = 1; },
    (v) => { runs(v)[1].stopped.phase = "sat256"; },
    (v) => { runs(v)[1].stopped.reason = "killed"; },
    (v) => { Object.assign(runs(v)[1].stopped, { exitCode: null, oomKilled: false }); },
    (v) => { delete runs(v)[1].stopped; },
    (v) => { runs(v)[1].complete = true; },
    (v) => { runs(v)[1].failed = "broken"; },
    (v) => { runs(v)[1].phases.sat64 = runs(v)[1].phases.fixed; },
    (v) => { runs(v).push({ ...structuredClone(v.apps.corten.runs["fixture-rotating-page"][2]) }); },
    (v) => { v.apps.aspnet.runs["api-neutral-json"][0].warmup = structuredClone(v.apps.corten.runs["api-neutral-json"][0].warmup); },
    (v) => { v.apps.nextjs.failures = [{ stage: "load page pass 2" }]; },
  ]) { const bad = structuredClone(s); change(bad); assert.throws(() => validateSummary(bad)); }
});
