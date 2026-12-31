import assert from "node:assert/strict";
import test from "node:test";
import { workerRound } from "./workers-fixture.mjs";
import { failedPhaseState, verifyTimedPhase } from "./timed.mjs";
import { loggedReceipt, verifyCheckBoundary } from "./raw.mjs";
import { stdoutReceipt } from "./check.mjs";
import { summarizeSamples } from "./stats.mjs";
import { verifyControl } from "./apparatus.mjs";
import { admission } from "./preflight.mjs";
import { inspectCatalog, renderCatalog } from "./report.mjs";

const failure = { app: "fastapi", source: "api", pass: 1, phase: "sat256", timeouts: 1 };
const prefix = "api/fastapi/p1-page";
function phase(f, name = "sat256", previous) {
  return verifyTimedPhase(f.summary, { app: "fastapi", source: "api", target: "page", phase: name,
    seconds: f.summary.options.duration, instance: f.reader.readJson(`${prefix}/container.json`) }, {
    readJson: (key) => f.reader.readJson(`${prefix}/${key}`), readText: (key) => f.reader.readText(`${prefix}/${key}`),
  }, previous);
}
function stats(f, key, cpu) {
  const file = `${prefix}/sat256-stats.log.json`, value = f.reader.readJson(file);
  for (const row of value.samples[`${f.summary.runId}-${key}`]) row.cpu = cpu;
  value.summary = Object.fromEntries(Object.entries(value.samples).map(([name, rows]) => [name, summarizeSamples(rows)]));
  f.put(file, value);
  f.put(`${prefix}/sat256-stats.log`, Object.entries(value.samples).flatMap(([Name, rows]) => rows.map((v) => JSON.stringify({ Name, CPUPerc: `${v.cpu}%`, MemUsage: "8MiB / 1GiB" }))).join("\n") + "\n");
}

test("current summary retains first-host admission and observed failures", () => {
  for (const negative of [null, failure]) {
    const f = workerRound(negative), report = inspectCatalog(f.summary, f.commit);
    assert.equal(report.apparatusPreflight, "passed");
    assert.equal(report.baseline, !negative); assert.equal(report.attemptComplete, true);
    assert.match(renderCatalog(report), negative ? /not a baseline/ : /COMPLETE/);
    assert.doesNotMatch(renderCatalog(report), /raw verified/i);
    delete f.summary.apparatusPreflight;
    assert.equal(inspectCatalog(f.summary).attemptComplete, false);
  }
});

test("warmup cannot start before the cold response", () => {
  const f = workerRound();
  const start = f.reader.readJson(`${prefix}/warmup-cpu-counters.json`).startedAt;
  assert.throws(() => phase(f, "warmup", { finishedAt: start + 1 }), /invalid timed clock/);
});

test("wide generator capture checks twelve CPUs for k6, four for checker, and headroom for successful targets", () => {
  const f = workerRound(null, { wideGenerator: true });
  const checkerKey = "fixture/corten/checker.json", checker = f.reader.readJson(checkerKey);
  assert.equal(checker.checker.HostConfig.NanoCpus, 4e9);
  assert.equal(checker.checker.HostConfig.CpusetCpus, "4-7");
  const load = f.reader.readJson(`${prefix}/sat256-boundary.json`).after.load;
  assert.equal(load.budget.NanoCpus, 12e9); assert.equal(load.budget.CpusetCpus, "4-15");
  assert.equal(phase(f).resources[`${f.summary.runId}-k6`].cpuMaxPct, 391.36);
  const limitsKey = `${prefix}/sat256-boundary.json`, originalLimits = f.reader.readText(limitsKey);
  const finishing = JSON.parse(originalLimits);
  finishing.loadLimits.observations.pop(); // Kernel dropped the PID before the last scheduled sample.
  f.put(limitsKey, finishing); phase(f); // Final Docker exit is still inside the measured window.
  for (const [mutate, message] of [
    [(r) => { r.observations[1].membershipBefore = "0::/other.scope\n"; }, /PID cgroup membership/],
    [(r) => { r.observations[1].pid++; }, /PID cgroup membership/],
    [(r) => { r.observations[1].quotas[1].cpuMax = "800000 100000\n"; }, /parent quota restricts/],
    [(r) => { r.observations = r.observations.slice(0, 1); }, /sample count/],
    [(r) => { r.observations = r.observations.slice(0, 2); }, /sampling stopped early/],
  ]) {
    const boundary = JSON.parse(originalLimits); mutate(boundary.loadLimits);
    f.put(limitsKey, boundary);
    assert.throws(() => phase(f), message);
  }
  f.put(limitsKey, originalLimits);
  const checkerText = f.reader.readText(checkerKey);
  checker.checker.HostConfig.NanoCpus = 12e9;
  assert.throws(() => verifyCheckBoundary(checker, f.summary, "corten", "fixture", false));
  stats(f, "k6", 960);
  assert.throws(() => phase(f), /generator.*headroom/);
});

test("native document header evidence cannot be relabeled, omitted, weakened or detached from checker execution", () => {
  const f = workerRound();
  const app = "express", source = "api", base = `${source}/${app}`;
  const original = structuredClone(f.summary.apps[app].checks[source]);
  for (const mutate of [
    (check) => { check.documentHeaders = true; },
    (check) => { check.documentHeaders.pop(); },
    (check) => { check.documentHeaders[0].path = "/api/catalog/record_1"; },
    (check) => { check.documentHeaders.at(-1).headers.find((h) => h.name === "referrer-policy").value = "no-referrer, unsafe-url"; },
  ]) {
    const check = structuredClone(original); mutate(check); f.summary.apps[app].checks[source] = check;
    assert.match(inspectCatalog(f.summary).warnings.join("\n"), /express api: missing or invalid document header observations/);
    assert.equal(inspectCatalog(f.summary).baseline, false);
  }
  const key = `${base}/checker.json`;
  const boundary = f.reader.readJson(key);
  boundary.checker.Config.Cmd.pop(); boundary.checker.Args.pop();
  assert.throws(() => verifyCheckBoundary(boundary, f.summary, app, source, false), /command differs/);
});

test("native stdout receipt is found among the checker's own log lines and is never guessed at", () => {
  const retry = "retry goto: net::ERR_NETWORK_CHANGED (#497)", skip = "skip console error: Failed to load resource: net::ERR_NETWORK_CHANGED (#904)";
  const base = "api/express", key = `${base}/checks.log`;
  const f = workerRound(), native = f.reader.readJson(`${base}/checks.json`), receipt = stdoutReceipt(native);
  const check = log => assert.deepEqual(loggedReceipt(log), native, "checker stdout receipt differs");
  for (const log of [`${retry}\n${receipt}\n`, `${receipt}\n${skip}\n`, `${retry}\n${skip}\r\n${receipt}\r\n${retry}\n`, receipt]) {
    check(log);
  }
  const changed = structuredClone(native); changed.documentHeaders[0].status = 500;
  const failed = { failure: { schema: "synthetic" } };
  for (const [log, error] of [
    ["", /receipt missing/],
    [`${retry}\n${skip}\n`, /receipt missing/],
    [`${JSON.stringify(native, null, 2)}\n`, /receipt missing/],
    [`${retry}\n${JSON.stringify(native)}\n`, /receipt missing/],
    [`${receipt}\n${retry}\n${receipt}\n`, /receipt repeated/],
    [`${receipt}\n${stdoutReceipt(changed)}\n`, /receipt repeated/],
    [`${retry} ${receipt}\n`, /not framed on its own line/],
    [`${receipt}${skip}\n`, /JSON/],
    [`${receipt.slice(0, -1)}\n`, /JSON/],
    [`${stdoutReceipt(changed)}\n`, /checker stdout receipt differs/],
    [`${stdoutReceipt(failed)}\n`, /checker stdout receipt differs/],
    [`${stdoutReceipt({ ...native, extra: true })}\n`, /checker stdout receipt differs/],
  ]) assert.throws(() => check(log), error, JSON.stringify(log.slice(0, 80)));
  assert.equal(loggedReceipt(`${retry}\n${receipt}\n${skip}\n`).documentHeaders.length, native.documentHeaders.length);
});

test("phase accepts proven aggregate under 160 but not a busy worker, coordinator or generator", () => {
  const f = workerRound(failure); stats(f, "upstream", 120);
  assert.equal(phase(f).metrics.outcome, "failed");
  const file = `${prefix}/sat256-workers.json`, original = f.reader.readText(file);
  for (const index of [0, 1, 2]) {
    const e = JSON.parse(original), rows = e.processes[index].samples, start = rows[0].wallMs, counter = rows[0].cpuUsec;
    for (const row of rows) row.cpuUsec = counter + (row.wallMs - start) * 800;
    f.put(file, e); assert.throws(() => phase(f), /busy upstream worker\/coordinator/);
  }
  f.put(file, original); stats(f, "upstream", 160); assert.throws(() => phase(f), /busy upstream container/);
  stats(f, "upstream", 120); stats(f, "k6", 320); assert.throws(() => phase(f), /generator.*headroom/);
});

test("phase fails closed on missing epochs, lost counts/workers, source, identity, counter and sample gaps", () => {
  const f = workerRound(failure), file = `${prefix}/sat256-workers.json`, original = f.reader.readText(file);
  const mutations = [
    [(e) => { delete e.before.epoch; }, /epoch missing/],
    [(e) => { e.before.workers[1].epoch++; }, /epoch acknowledgement/],
    [(e) => { e.before.workers[1].configuration = "f".repeat(64); }, /override\/status acknowledgement/],
    [(e) => { e.after.workers[0].requests.record_1 = 4; }, /aggregate counts/],
    [(e) => { e.after.workers.pop(); }, /acknowledgements missing/],
    [(e) => { e.processes.pop(); }, /inventory incomplete/],
    [(e) => { e.binding.container = "f".repeat(64); }, /binding differs/],
    [(e) => { e.binding.source = "fixture"; }, /binding differs/],
    [(e) => { e.processes[1].identity.start = "88"; }, /identity differs/],
    [(e) => { e.processes[1].samples[1].cpuUsec = 0; }, /counter reversed/],
    [(e) => { e.processes[2].samples.splice(1, 5); }, /sample gap/],
    [(e) => { e.processes[0].samples.pop(); }, /window incomplete/],
    [(e) => { e.processes[1].samples[1].endNs = "0"; }, /read window invalid/],
    [(e) => { e.processes[1].identity.native = false; }, /identity differs|not native/],
  ];
  for (const [mutate, expected] of mutations) { const evidence = JSON.parse(original); mutate(evidence); f.put(file, evidence); assert.throws(() => phase(f), expected); }
});

test("control receipt merge is exact, not a sum that loses one worker or double-counts another", () => {
  const f = workerRound(), control = f.reader.readJson(`${prefix}/sat256-workers.json`).after;
  control.workers[0].requests.record_1 = 7; control.workers[1].requests.record_1 = 9; control.requests.record_1 = 16;
  assert.equal(verifyControl(control).length, 3);
  control.requests.record_1 = 14; assert.throws(() => verifyControl(control), /aggregate counts/);
});

test("internally consistent per-phase worker replacements, counter resets and epoch rollbacks fail round continuity", () => {
  const f = workerRound(), file = `${prefix}/sat256-workers.json`, original = f.reader.readText(file);
  for (const [mutate, expected] of [
    [(e) => {
      for (const edge of ["before", "after"]) e[edge].workers[0].identity.start = "9000";
      e.processes[1].identity.start = "9000";
    }, /identity changed across round/],
    [(e) => { for (const p of e.processes) { const first = p.samples[0].cpuUsec; for (const r of p.samples) r.cpuUsec -= first; } }, /round counter\/window reversed/],
    [(e) => { for (const edge of ["before", "after"]) { e[edge].epoch = 1; for (const w of e[edge].workers) w.epoch = 1; } }, /epoch reset differs across round/],
  ]) {
    const e = JSON.parse(original); mutate(e); f.put(file, e);
    assert.equal(phase(f).metrics.outcome, "passed", "the negative is cross-phase, not malformed within one phase");
    assert.throws(() => phase(f, "sat256", phase(f, "sat64")), expected);
  }
});

test("a failed phase becomes the continuity baseline for the next phase", () => {
  const f = workerRound({ app: "fastapi", source: "api", pass: 1, phase: "fixed", timeouts: 1 });
  assert.equal(phase(f, "fixed").metrics.outcome, "failed");
  const previous = failedPhaseState((key) => f.reader.readJson(`${prefix}/${key}`), "fixed");
  assert.equal(previous.finishedAt, f.reader.readJson(`${prefix}/fixed-boundary.json`).observedAt);
  assert.equal(phase(f, "sat64", previous).metrics.outcome, "passed");
});

test("first-host admission checks healthy requests for worker and generator saturation", () => {
  const f = workerRound();
  admission(f.summary, phase(f));
  stats(f, "k6", 320);
  assert.throws(() => admission(f.summary, phase(f)), /generator has no headroom/);
  stats(f, "k6", 40);
  const file = `${prefix}/sat256-workers.json`, e = f.reader.readJson(file), p = e.processes[1];
  const start = p.samples[0].wallMs, counter = p.samples[0].cpuUsec;
  for (const r of p.samples) r.cpuUsec = counter + (r.wallMs - start) * 800;
  f.put(file, e);
  assert.throws(() => admission(f.summary, phase(f)), /busy upstream worker\/coordinator/);
});
