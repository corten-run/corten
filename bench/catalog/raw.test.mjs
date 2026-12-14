import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import childProcess from "node:child_process";
import { EventEmitter } from "node:events";
import { PassThrough } from "node:stream";
import { syncBuiltinESMExports } from "node:module";
import { records } from "./fixtures.mjs";
import { inspectCatalog, renderCatalog } from "./report.mjs";
import { recordAttemptSchema, verifyAttemptWindow } from "./record-attempt.mjs";
import { sampleStats, summarizeSamples } from "./stats.mjs";
import { inspect } from "node:util";
import { readFailureClasses, readTimedLoad, verifyTimedPhase, verifyTimedContinuity } from "./timed.mjs";
import { loadSummary } from "./timed-fixture.mjs";
import { failureClass, requestOutcome } from "./load-outcome.js";
import { phaseEnd, statsPhaseErrors } from "../marketplace/run-contract.mjs";

import { containerEvidence, imageCommandEvidence, checkBoundaryEvidence, verifyCheckBoundary, verifyFailedCheck } from "./raw.mjs";
import { workerRound } from "./workers-fixture.mjs";

const timeout = { app: "fastapi", source: "api", pass: 1, phase: "sat256", timeouts: 6 };
test("timed summary reports require an exact retained-phase failure disposition", async (t) => {
  const invented = { app: "fastapi", source: "api", target: "page", pass: 1, phase: "sat256", failed: 1, timeouts: 1, httpErrors: 0, dropped: 0 };
  const cases = [
    ["missing ledger", (s) => { delete s.targetFailures; }],
    ["null ledger", (s) => { s.targetFailures = null; }],
    ["invented ledger", (s) => { s.targetFailures = [invented]; }],
    ["invented completion failure", (s) => { s.complete = false; }],
    ["missing completion", (s) => { delete s.complete; }],
  ];
  for (const failure of [null, { app: "fastapi", source: "api", pass: 1, phase: "sat256", timeouts: 6 }]) {
    const f = workerRound(failure), original = structuredClone(f.summary);
    const changes = failure ? [...cases,
      ["omitted failure", (s) => { s.targetFailures = []; }],
      ["duplicate failure", (s) => { s.targetFailures.push({ ...s.targetFailures[0] }); }],
      ["wrong failed phase", (s) => { s.targetFailures[0].phase = "sat64"; }],
      ["wrong failed app", (s) => { s.targetFailures[0].app = "corten"; }],
      ["wrong failure count", (s) => { s.targetFailures[0].failed++; }],
      ["extra failure field", (s) => { s.targetFailures[0].invented = true; }],
      ["contradictory baseline", (s) => { s.complete = true; }],
    ].filter(([name]) => name !== "invented completion failure") : cases;
    for (const [name, mutate] of changes) await t.test(`${failure ? "failed" : "successful"} attempt ${name}`, () => {
      const summary = structuredClone(original); mutate(summary);
      const before = structuredClone(summary), report = inspectCatalog(summary, f.commit);
      assert.equal(report.attemptComplete, false); assert.equal(report.baseline, false);
      assert.equal(report.status, "FAILED OR INCOMPLETE: not a baseline");
      assert.doesNotMatch(renderCatalog(report), /COMPLETE ATTEMPT: observed load\/request failure/);
      assert.deepEqual(summary, before, "reporting must not repair or rewrite the summary");
    });
  }
});

test("timed parser rejects unclassified/content failures and contradictory counts or thresholds", () => {
  assert.equal(readTimedLoad(loadSummary({ timeouts: 6 })).failed, 6);
  assert.equal(readTimedLoad(loadSummary({ httpErrors: 2 })).httpErrors, 2);
  assert.equal(readTimedLoad(loadSummary({ dropped: 3 })).dropped, 3);
  for (const mutate of [
    (s) => { s.metrics.catalog_invalid_responses.count = 1; },
    (s) => { delete s.metrics.catalog_timeouts; },
    (s) => { s.metrics.http_req_failed.passes++; },
    (s) => { s.metrics.http_req_failed.value = 0; },
    (s) => { s.metrics.checks.fails++; },
    (s) => { s.metrics.checks.value = 1; },
    (s) => { s.root_group.checks["catalog content type"].fails++; },
    (s) => { s.metrics.iterations.count--; },
    (s) => { s.metrics.http_req_failed.thresholds["rate==0"] = false; },
    (s) => { delete s.metrics.dropped_iterations; },
    (s) => { s.metrics.dropped_iterations.count = -1; },
    (s) => { s.metrics.http_req_duration["p(95)"] = null; },
    (s) => { s.metrics.http_req_duration["p(95)"] = 10001; },
  ]) { const summary = loadSummary({ timeouts: 6 }); mutate(summary); assert.throws(() => readTimedLoad(summary)); }
  assert.throws(() => readTimedLoad(loadSummary({ invalid: 1 })), /corrupt response/);
});

test("timed parser checks failure classes when a producer wrote them and reads the same metrics either way", () => {
  const classes = { http_429: 1, http_502: 2, http_503: 3, http_5xx: 4 };
  const split = readTimedLoad(loadSummary({ httpErrors: 10, classes }));
  assert.deepEqual(split, readTimedLoad(loadSummary({ httpErrors: 10 })));
  assert.equal(split.httpErrors, 10); assert.equal(split.failed, 10); assert.equal(split.outcome, "failed");
  assert.deepEqual(readFailureClasses(loadSummary({ httpErrors: 10, classes }), { http_errors: 10, invalid_responses: 0 }),
    { ...classes, transport: 0, other: 0 });
  // No class series: a run without failures, or a producer from before the split. Unknown, not zero.
  assert.equal(readFailureClasses(loadSummary({ httpErrors: 10 }), { http_errors: 10, invalid_responses: 0 }), null);
  assert.deepEqual(readTimedLoad(loadSummary()), readTimedLoad(loadSummary({ classes: {} })));
  for (const bad of [{ ...classes, http_502: 1 }, { ...classes, http_5xx: 5 }, { ...classes, http_429: 0 }, { ...classes, http_503: -1 },
    { ...classes, other: 1 }, { http_502: 10, transport: 0 }])
    assert.throws(() => readTimedLoad(loadSummary({ httpErrors: 10, classes: bad })), /failure class/);
  assert.throws(() => readTimedLoad(loadSummary({ invalid: 1, classes: { transport: 1 } })), /k6 transport error without an app response/);
  assert.throws(() => readTimedLoad(loadSummary({ invalid: 1, classes: { other: 1 } })), /corrupt response/);
  assert.throws(() => readTimedLoad(loadSummary({ invalid: 1 })), /corrupt response/);
});

test("timed parser refuses an unknown series under the failure-class prefix, alone or beside a counted class", () => {
  const counts = { http_errors: 10, invalid_responses: 0 };
  // Alone: a misspelled class must not read as a summary from before the split.
  const unknown = (error) => error.message === "unknown timed failure class series" && !inspect(error).includes("catalog_failed_http_50x");
  assert.throws(() => readFailureClasses(loadSummary({ httpErrors: 10, classes: { http_50x: 10 } }), counts), unknown);
  assert.throws(() => readTimedLoad(loadSummary({ httpErrors: 10, classes: { http_50x: 10 } })), /unknown timed failure class/);
  // Beside a valid class that already accounts for every HTTP error.
  assert.throws(() => readFailureClasses(loadSummary({ httpErrors: 10, classes: { http_5xx: 10, http_50x: 1 } }), counts), unknown);
  assert.throws(() => readTimedLoad(loadSummary({ httpErrors: 10, classes: { http_5xx: 10, http_50x: 1 } })), /unknown timed failure class/);
  // An empty suffix is not a class either.
  assert.throws(() => readFailureClasses(loadSummary({ classes: { "": 1 } }), { http_errors: 0, invalid_responses: 0 }), /unknown timed failure class/);
  // A legacy summary with no class series stays valid and its split stays unknown.
  assert.equal(readFailureClasses(loadSummary({ httpErrors: 10 }), counts), null);
  assert.equal(readTimedLoad(loadSummary({ httpErrors: 10 })).httpErrors, 10);
  assert.deepEqual(readFailureClasses(loadSummary({ httpErrors: 10, classes: { http_5xx: 10 } }), counts),
    { http_429: 0, http_502: 0, http_503: 0, http_5xx: 10, transport: 0, other: 0 });
});

test("timed request classification does not turn bad content types or arbitrary transport errors into target outcomes", () => {
  const response = (status, type = "text/html", error_code = 0) => ({ status, headers: { "Content-Type": type }, error_code });
  assert.equal(requestOutcome(response(200), "page"), "successes");
  assert.equal(requestOutcome(response(0, "", 1050), "page"), "timeouts");
  for (const status of [429, 500, 502, 503, 504]) for (const type of ["text/html", "application/json", "application/problem+json", "text/plain", ""])
    for (const target of ["page", "json"]) assert.equal(requestOutcome(response(status, type), target), "http_errors");
  for (const r of [response(200, "application/json"), response(404), response(302), response(0, "", 1000), response(0, "", 1210)])
    assert.equal(requestOutcome(r, "page"), "invalid_responses");
  // A k6 transport error is told apart from another invalid response, and a replay still refuses both.
  assert.equal(failureClass(response(0, "", 1210)), "transport");
  assert.equal(failureClass(response(0, "", 1020)), "other");
});

test("timed HTTP error accounting retains errors whose media type differs from a successful page", () => {
  const native = loadSummary({ httpErrors: 2 });
  native.root_group.checks["catalog content type"].passes -= 2;
  native.root_group.checks["catalog content type"].fails += 2;
  native.metrics.checks.passes -= 2;
  native.metrics.checks.fails += 2;
  native.metrics.checks.value = native.metrics.checks.passes / 200;
  assert.equal(readTimedLoad(native).httpErrors, 2);
  assert.equal(readTimedLoad(native).outcome, "failed");
  for (const passes of [97, 101]) {
    const changed = structuredClone(native);
    changed.root_group.checks["catalog content type"].passes = passes;
    assert.throws(() => readTimedLoad(changed), /content checks/);
  }
  const f = workerRound({ app: "drogon", source: "api", pass: 1, phase: "sat64", httpErrors: 1, httpErrorType: false });
  const report = inspectCatalog(f.summary, f.commit);
  assert.equal(report.baseline, false); assert.equal(report.attemptComplete, true);
});

test("timed HTTP errors and pressure-bound fixed drops are failed observed outcomes, not successful throughput", () => {
  for (const failure of [{ phase: "sat64", httpErrors: 2 }, { phase: "fixed", dropped: 3 }, { phase: "sat256", timeouts: 100 }]) {
    const f = workerRound({ app: "fastapi", source: "api", pass: 1, ...failure });
    const report = inspectCatalog(f.summary, f.commit);
    assert.equal(report.baseline, false); assert.equal(report.attemptComplete, true);
    if (failure.timeouts === 100) assert.equal(report.timedCells.find((c) => c.app === "fastapi" && c.profile === "api-page" && c.phase === "sat256").successfulRps.max, 0);
  }
});

test("timed resource proof rejects internally consistent busy, exhausted or incomplete participant observations", () => {
  const f = workerRound(timeout), root = "api/fastapi/p1-page", file = `${root}/sat256-stats.log.json`;
  const original = f.files.get(file), app = `${f.summary.runId}-fastapi`, load = `${f.summary.runId}-k6`, upstream = `${f.summary.runId}-upstream`;
  const subject = { app: "fastapi", source: "api", target: "page", phase: "sat256", seconds: f.summary.options.duration, instance: f.reader.readJson(`${root}/container.json`) };
  const reader = { readJson: (key) => f.reader.readJson(`${root}/${key}`), readText: (key) => f.reader.readText(`${root}/${key}`) };
  const statsLog = `${root}/sat256-stats.log`;
  const completeLog = f.reader.readText(statsLog);
  assert.doesNotThrow(() => verifyTimedPhase(f.summary, subject, reader));
  f.put(statsLog, "\u00a0" + completeLog);
  assert.doesNotThrow(() => verifyTimedPhase(f.summary, subject, reader), "surrounding raw row whitespace matches capture");
  f.put(statsLog, completeLog.replace(/ \/ [^"\n]+/g, ""));
  assert.throws(() => verifyTimedPhase(f.summary, subject, reader), /memory display missing its limit/);
  f.put(statsLog, completeLog);
  for (const [mutate, message] of [
    [(s) => { for (const v of s[load]) v.cpu = 320; }, /generator.*headroom/],
    [(s) => { for (const v of s[upstream]) v.cpu = 160; }, /busy upstream/],
    [(s) => { for (const v of s[app]) v.mem = 1024; }, /invalid timed sample/],
    [(s) => { s[load].splice(1, 2); }, /invalid timed sample/],
    [(s) => { s[load].splice(0, 2); s[load][0].t++; }, /window incomplete/],
    [(s) => { s[load].splice(-2); }, /window incomplete/],
    [(s) => { for (const v of s[load]) v.cpu = 0; }, /observations incomplete/],
  ]) {
    const stats = JSON.parse(original); mutate(stats.samples);
    stats.summary = Object.fromEntries(Object.entries(stats.samples).map(([name, rows]) => [name, summarizeSamples(rows)]));
    f.put(file, stats);
    f.put(`${root}/sat256-stats.log`, Object.entries(stats.samples).flatMap(([Name, rows]) => rows.map((v) => JSON.stringify({ Name, CPUPerc: `${v.cpu}%`, MemUsage: `${v.mem}MiB / 2GiB` }))).join("\n") + "\n");
    assert.throws(() => verifyTimedPhase(f.summary, subject, reader), message);
  }
  const dropped = workerRound({ app: "fastapi", source: "api", pass: 1, phase: "fixed", dropped: 3 });
  const stats = dropped.reader.readJson(`${root}/fixed-stats.log.json`);
  for (const v of stats.samples[app]) v.cpu = 94;
  stats.summary[app] = summarizeSamples(stats.samples[app]); dropped.put(`${root}/fixed-stats.log.json`, stats);
  dropped.put(`${root}/fixed-stats.log`, Object.entries(stats.samples).flatMap(([Name, rows]) => rows.map((v) => JSON.stringify({ Name, CPUPerc: `${v.cpu}%`, MemUsage: `${v.mem}MiB / 2GiB` }))).join("\n") + "\n");
  assert.throws(() => verifyTimedPhase(dropped.summary, { ...subject, phase: "fixed" }, {
    readJson: (key) => dropped.reader.readJson(`${root}/${key}`), readText: (key) => dropped.reader.readText(`${root}/${key}`),
  }), /lacks observed target pressure/);
  assert.throws(() => workerRound({ app: "fastapi", source: "api", pass: 1, phase: "warmup", timeouts: 1 }), /failed warmup/);
});

test("timed capture refuses exit99 without attributable complete native evidence", () => {
  const root = "api/fastapi/p1-page", boundary = `${root}/sat256-boundary.json`;
  const changes = [
    (f) => { const r = f.reader.readJson(boundary); r.exit.code = 1; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.exit.expired = true; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.exit.interrupted = true; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.exit.signal = "SIGTERM"; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.errors.push({ stage: "sampler stop", message: "incomplete" }); f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.errors.push({ stage: "summary copy", message: "failed" }); f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.after.load.state.OOMKilled = true; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.after.runtime.restarts = 1; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); delete r.after.runtime.state.Paused; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.after.upstream.state.Running = false; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.after.load.state.FinishedAt = r.after.load.state.StartedAt; f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(boundary); r.after.load.command.push("--no-thresholds"); f.put(boundary, r); },
    (f) => { const r = f.reader.readJson(`${root}/sat256-cpu-counters.json`); r.after[`${f.summary.runId}-fastapi`] = 0; f.put(`${root}/sat256-cpu-counters.json`, r); },
    (f) => { const r = f.reader.readJson(`${root}/sat256-stats.log.json`); r.samples[`${f.summary.runId}-k6`][0].cpu = 400; f.put(`${root}/sat256-stats.log.json`, r); },
    (f) => { f.put(`${root}/sat256-stats.log`, '{"Name":'); },
    (f) => { f.put(`${root}/sat256-stats.log`, f.reader.readText(`${root}/sat256-stats.log`).replace('"50%"', '"50garbage%"')); },
    (f) => { f.files.delete(boundary); },
    (f) => { f.files.delete(`${root}/sat256.json`); },
  ];
  const f = workerRound(timeout), original = new Map(f.files);
  for (const [index, mutate] of changes.entries()) {
    for (const [key, value] of original) f.put(key, value);
    mutate(f);
    assert.throws(() => verifyTimedPhase(f.summary, { app: "fastapi", source: "api", target: "page", phase: "sat256",
      seconds: f.summary.options.duration, instance: f.reader.readJson(`${root}/container.json`) }, {
      readJson: key => f.reader.readJson(`${root}/${key}`), readText: key => f.reader.readText(`${root}/${key}`),
    }), undefined, `negative ${index}`);
  }
});

test("missing phases and contradictory failures cannot be complete attempts", () => {
  for (const mutate of [
    (f) => { f.summary.apps.fastapi.phases["api-page"].sat256.failed.max++; },
    (f) => { f.summary.apps.fastapi.runs["api-page"].pop(); },
    (f) => { f.summary.targetFailures = []; },
    (f) => { f.summary.complete = true; },
    (f) => { f.summary.apps.fastapi.checks.api.jsonRecords = 499; },
    (f) => { f.summary.cleanupFailures.push({ resource: "app", error: "retained" }); },
    (f) => { f.summary.apps.fastapi.failures = [{ stage: "app logs", error: "incomplete" }]; },
  ]) {
    const f = workerRound(timeout);
    mutate(f);
    assert.equal(inspectCatalog(f.summary).attemptComplete, false);
  }
});

test("participant lifetime, load windows and CPU counters must remain continuous", () => {
  const first = { id: "app", lifetime: { restarts: 0 }, cpu: { startedAt: 10, finishedAt: 20, before: 1, after: 2 } };
  const second = { ...first, cpu: { startedAt: 21, finishedAt: 30, before: 2, after: 3 } };
  verifyTimedContinuity([second, first]);
  assert.throws(() => verifyTimedContinuity([first, { ...second, lifetime: { restarts: 1 } }]), /lifetime/);
  assert.throws(() => verifyTimedContinuity([first, first]), /overlap/);
  assert.throws(() => verifyTimedContinuity([first, { ...second, cpu: { ...second.cpu, before: 0 } }]), /backwards/);
  assert.throws(() => verifyTimedContinuity([{ id: "a", load: first.cpu }, { id: "b", load: first.cpu }]), /overlap/);
});

const boundaryFile = "fixture/corten/checker.json";
test("catalog command refusals name the Docker field but keep both saved values private", () => {
  const f = workerRound(), original = f.reader.readJson(boundaryFile);
  const argv = ["/usr/local/bin/receipt-canary", "--mode=fixture", "first line\nRECEIPTCANARYSECOND"];
  const check = (proof) => verifyCheckBoundary(proof, f.summary, "corten", "fixture", false);
  check(original);
  for (const [field, change, message] of [
    ["Config.Entrypoint", (p) => { p.upstream.Config.Entrypoint = argv; }, "container entrypoint differs from inspected image"],
    ["Config.Cmd", (p) => { p.upstream.Config.Cmd = argv; }, "native command differs"],
    ["Path", (p) => { p.upstream.Path = argv[0]; }, "container executable differs"],
    ["Args", (p) => { p.upstream.Args = argv; }, "container executable arguments differ"],
  ]) {
    const proof = structuredClone(original);
    change(proof);
    assert.throws(() => check(proof), (e) => e.message === message
      && !inspect(e).includes("receipt-canary") && !inspect(e).includes("RECEIPTCANARYSECOND"), field);
  }
  check(original);
  // On this check even the expected entrypoint comes from a saved image observation.
  const image = f.summary.tools.upstream.execution;
  image.Entrypoint = argv;
  assert.throws(() => check(original), (e) => e.message === "container entrypoint differs from inspected image"
    && !inspect(e).includes("receipt-canary") && !inspect(e).includes("RECEIPTCANARYSECOND"));
  image.Entrypoint = original.upstream.Config.Entrypoint;
  image.RECEIPTCANARYSECOND = argv;
  assert.throws(() => check(original), (e) => e.message === "image execution observation has a missing or unexpected field"
    && !inspect(e).includes("RECEIPTCANARYSECOND"));
  delete image.RECEIPTCANARYSECOND;
  check(original);
});

const overlays = [
  ["checker", "/repo/bench/catalog/check.mjs"], ["runtime", "/app"], ["upstream", "/bench/catalog/upstream.mjs"],
].map(([role, Destination]) => ({ name: `${role} source overlay`, mutate: (p) => {
  p[role].mounts.push({ Type: "bind", Source: "/unreviewed/source", Destination, RW: false });
} }));
const executionOverrides = [
  ...["checker", "runtime", "upstream"].flatMap((role) => [
    { name: `${role} missing required command`, mutate: (p) => { delete p[role].Config.Cmd; } },
    { name: `${role} null required command`, mutate: (p) => { p[role].Config.Cmd = null; } },
    { name: `${role} malformed command`, mutate: (p) => { p[role].Config.Cmd = "node"; } },
    { name: `${role} null-byte command`, mutate: (p) => { p[role].Config.Cmd = ["node\0evil"]; } },
  ]),
  { name: "upstream command prefix", mutate: (p) => { p.upstream.Config.Cmd = ["node", "--eval", "process.exit(1)", "/bench/catalog/upstream.mjs"]; } },
  { name: "upstream matching substituted command and argv", mutate: (p) => {
    p.upstream.Config.Cmd = ["node", "--eval", "process.exit(1)", "/bench/catalog/upstream.mjs"];
    p.upstream.Args = [...p.upstream.Config.Cmd];
  } },
  { name: "runtime substituted image command", mutate: (p) => { p.runtime.Config.Cmd = ["/unreviewed/app"]; p.runtime.Args = ["/unreviewed/app"]; } },
  ...["checker", "runtime", "upstream"].flatMap((role) => [
    { name: `${role} entrypoint override`, mutate: (p) => { p[role].Config.Entrypoint = ["/unreviewed/entrypoint"]; } },
    { name: `${role} executable path`, mutate: (p) => { p[role].Path = "/unreviewed/executable"; } },
    { name: `${role} executable arguments`, mutate: (p) => { p[role].Args = ["--eval", "process.exit(1)"]; } },
  ]),
];

test("catalog boundary projection retains actual image and container execution without unrelated configuration", () => {
  const proof = workerRound().reader.readJson(boundaryFile);
  const info = proof.upstream;
  const projected = checkBoundaryEvidence({ ...info, Mounts: info.mounts, NetworkSettings: { Networks: { native: {} } },
    Config: { ...info.Config, Env: [...info.Config.Env, "UNRELATED=SYNTHETIC_PRIVATE_SENTINEL"],
      Labels: { ...info.Config.Labels, unrelated: "SYNTHETIC_PRIVATE_SENTINEL" } } });
  assert.equal(projected.Path, info.Path); assert.deepEqual(projected.Args, info.Args);
  assert.deepEqual(projected.Config.Entrypoint, info.Config.Entrypoint); assert.deepEqual(projected.Config.Cmd, info.Config.Cmd);
  assert.deepEqual(imageCommandEvidence({ Config: { ...info.Config, Env: ["SYNTHETIC_PRIVATE_SENTINEL"] } }),
    { Entrypoint: info.Config.Entrypoint, Cmd: info.Config.Cmd });
  assert.ok(!JSON.stringify(projected).includes("SYNTHETIC_PRIVATE_SENTINEL"));
});

test("catalog checker image Config must be an object before optional defaults reach replay", async (t) => {
  const f = workerRound(), proof = f.reader.readJson(boundaryFile);
  const projectAndReplay = (Config) => {
    f.summary.tools.checker.execution = JSON.parse(JSON.stringify(imageCommandEvidence({ Config })));
    verifyCheckBoundary(proof, f.summary, "corten", "fixture", false);
  };
  for (const Config of [{}, { Entrypoint: null, Cmd: null }]) projectAndReplay(Config);
  for (const Config of [undefined, null, [], "malformed", false, true, 0, 42]) {
    await t.test(`reject ${JSON.stringify(Config) ?? "missing"}`, () => {
      assert.throws(() => projectAndReplay(Config), /image configuration missing/);
    });
  }
});

test("catalog optional Docker defaults are retained as null through projection and replay", () => {
  for (const Config of [{ Entrypoint: ["k6"] }, { Entrypoint: ["k6"], Cmd: null }, { Cmd: ["node"] }, { Entrypoint: null, Cmd: ["node"] }]) {
    assert.deepEqual(JSON.parse(JSON.stringify(imageCommandEvidence({ Config }))),
      { Entrypoint: Config.Entrypoint ?? null, Cmd: Config.Cmd ?? null });
  }
  assert.throws(() => imageCommandEvidence({}));
  const f = workerRound();
  for (const [path, bytes] of f.files) if (path.endsWith("/checker.json")) {
    const proof = JSON.parse(bytes), info = proof.checker;
    delete info.Config.Entrypoint;
    proof.checker = checkBoundaryEvidence({ ...info, Mounts: info.mounts,
      NetworkSettings: { Networks: Object.fromEntries((info.networks ?? []).map((name) => [name, {}])) } });
    assert.equal(proof.checker.Config.Entrypoint, null);
    f.put(path, proof);
  }
  const proof = f.reader.readJson(boundaryFile);
  delete proof.upstream.Config.Cmd;
  proof.upstream = checkBoundaryEvidence({ ...proof.upstream, Mounts: proof.upstream.mounts,
    NetworkSettings: { Networks: Object.fromEntries(proof.upstream.networks.map((name) => [name, {}])) } });
  assert.equal(proof.upstream.Config.Cmd, null);
  assert.throws(() => verifyCheckBoundary(proof, f.summary, "corten", "fixture", false));
});
const participantStates = ["runtime", "upstream"].flatMap((role) => [
  ["restart count", (info) => { info.RestartCount = 1; }],
  ["restarting", (info) => { info.State.Restarting = true; info.State.Status = "restarting"; }],
  ["paused", (info) => { info.State.Paused = true; info.State.Status = "paused"; }],
  ["restarting flag alone", (info) => { info.State.Restarting = true; }],
  ["paused flag alone", (info) => { info.State.Paused = true; }],
  ["status", (info) => { info.State.Status = "created"; }],
  ["exit code", (info) => { info.State.ExitCode = 137; }],
  ["error", (info) => { info.State.Error = "runtime failure"; }],
  ["missing restart count", (info) => { delete info.RestartCount; }],
  ["previous exit", (info) => { info.State.FinishedAt = info.State.StartedAt; }],
  ["missing paused state", (info) => { delete info.State.Paused; }],
].map(([name, mutate]) => ({ name: `${role} ${name}`, mutate: (p) => mutate(p[role]) })));

test("catalog replay rejects every extra mount and unhealthy participant boundary", async (t) => {
  const mounts = ["checker", "runtime", "upstream"].flatMap((role) => [
    { name: `${role} image volume`, mutate: (p) => p[role].mounts.push({ Type: "volume", Source: "/docker/volume", Destination: "/unexpected", RW: true }) },
    { name: `${role} duplicate mount`, mutate: (p) => p[role].mounts.push({ ...p[role].mounts[0] }) },
    { name: `${role} missing mount`, mutate: (p) => p[role].mounts.pop() },
  ]);
  const f = workerRound();
  for (const { name, mutate } of [...overlays, ...mounts, ...participantStates, ...executionOverrides]) await t.test(name, () => {
    const proof = f.reader.readJson(boundaryFile);
    mutate(proof);
    assert.throws(() => verifyCheckBoundary(proof, f.summary, "corten", "fixture", false));
  });
});

test("a functional failure must have a complete observed negative response prefix", () => {
  const source = "fixture", start = Date.parse("2026-11-07T16:00:00Z");
  const requests = Object.keys(records()).slice(0, 8).map((id, index) => ({ id, index, path: `/api/catalog/${id}`, startedOrder: index,
    finishedOrder: index + 8, startedAt: start, finishedAt: start + 1, response: { status: 500, type: "application/json", body: "{}" } }));
  const failure = { schema: recordAttemptSchema, recordsSha256: createHash("sha256").update(JSON.stringify(records())).digest("hex"), requests, source,
    control: { reset: { method: "POST", path: "/__catalog/control", value: {}, status: 200, body: "{}" }, observed: { status: 200, body: '{"requests":{}}' } } };
  verifyFailedCheck(failure, source);
  const { summary } = workerRound();
  Object.assign(summary, { checksPassed: false, complete: false, timingDisposition: "gated-functional" });
  delete summary.apparatusPreflight;
  for (const entry of Object.values(summary.apps)) { entry.runs = {}; entry.phases = {}; }
  const entry = summary.apps.corten;
  assert.equal(inspectCatalog(summary).attemptComplete, false, "gate without a failed check");
  entry.checks.fixture = { qualification: entry.checks.fixture.qualification, failure };
  const report = inspectCatalog(summary);
  assert.equal(report.attemptComplete, true, report.warnings.join("\n"));
  assert.equal(report.status, "COMPLETE ATTEMPT: functional failure; not a baseline");
  entry.runs["fixture-page"] = [{ pass: 1 }];
  assert.equal(inspectCatalog(summary).attemptComplete, false);
  for (const mutate of [
    (p) => { delete p.requests[0].response; },
    (p) => { p.requests[0].id = "record_499"; },
    (p) => { p.requests[0].startedAt = 1; },
    (p) => { p.requests[0].finishedOrder = p.requests[0].startedOrder; },
    (p) => { p.requests[0].path = "/wrong"; },
    (p) => { p.control.reset.value = { status: 503 }; },
    (p) => { p.control.observed.body = '{"requests":{"unexpected":1}}'; },
    (p) => { for (const r of p.requests) r.response = { status: 200, type: "application/json", body: JSON.stringify(records()[r.id]) }; },
  ]) {
    const changed = structuredClone(failure);
    mutate(changed);
    assert.throws(() => {
      verifyFailedCheck(changed, source);
      verifyAttemptWindow(changed, { startedAt: start, finishedAt: start + 2 });
    });
  }
});

test("native container receipt retains measured identity/configuration but no unrelated environment", () => {
  assert.deepEqual(containerEvidence({ Id: "id", Image: "image", State: { StartedAt: "start" }, HostConfig: { NanoCpus: 1e9, CpusetCpus: "0", Memory: 1024 },
    Config: { Env: ["CATALOG_SOURCE=fixture", "UNRELATED=private"], Labels: { "run.corten.catalog": "run" } } }),
  { id: "id", imageId: "image", startedAt: "start", quotaNanoCpus: 1e9, cpuset: "0", memoryBytes: 1024, source: "fixture", runId: "run" });
});

test("native sampler rejects a trailing incomplete record and retains its bytes", async () => {
  const folder = mkdtempSync(join(tmpdir(), "catalog-stats-framing-"));
  const old = childProcess.spawn;
  const fake = new EventEmitter(); fake.stdout = new PassThrough(); fake.stderr = new PassThrough();
  fake.kill = (signal) => { setImmediate(() => fake.emit("close", null, signal)); return true; };
  childProcess.spawn = () => fake; syncBuiltinESMExports();
  try {
    const path = join(folder, "stats.log");
    const sampler = sampleStats(["app"], path, 10);
    fake.stdout.write('{"Name":"app","CPUPerc":"50%","MemUsage":"8MiB / 1GiB"}\n{"Name":');
    await assert.rejects(sampler.stop(), /incomplete.*record/);
    assert.ok(readFileSync(path, "utf8").endsWith('{"Name":'), "failed evidence is retained");
  } finally {
    childProcess.spawn = old; syncBuiltinESMExports();
    assert.equal(dirname(folder), tmpdir()); rmSync(folder, { recursive: true, force: true });
  }
});

test("stats retains its raw prefix and fails when an exited client's pipes never close", async () => {
  const folder = mkdtempSync(join(tmpdir(), "catalog-stats-held-pipe-")), path = join(folder, "stats.log");
  const old = childProcess.spawn;
  const fake = Object.assign(new EventEmitter(), { exitCode: null, signalCode: null,
    stdout: new PassThrough(), stderr: new PassThrough(), unref() { this.unreferenced = true; } });
  const signals = [];
  fake.kill = (signal) => { signals.push(signal); return true; };
  childProcess.spawn = () => fake; syncBuiltinESMExports();
  let deadline, stopping;
  try {
    const sampler = sampleStats(["app"], path, 10, { termGraceMs: 5, pipeGraceMs: 15 });
    const prefix = '{"Name":"app","CPUPerc":"50%","MemUsage":"8MiB / 1GiB"}\n';
    fake.stdout.write(prefix);
    fake.exitCode = 0;
    fake.emit("exit", 0, null);
    stopping = sampler.stop();
    await assert.rejects(Promise.race([stopping, new Promise((_, reject) => {
      deadline = setTimeout(() => reject(new Error("test stop observation expired")), 400);
    })]), (error) => {
      assert.match(error.message, /stats client pipes did not close/);
      assert.equal(error.errors[0].kind, "pipe-release-timeout");
      const errors = statsPhaseErrors(error);
      assert.deepEqual(errors.map(({ step, kind }) => [step, kind]), [["sampler", "pipe-release-timeout"]]);
      const at = Date.parse(errors[0].at);
      const seen = { pass: 1, phase: "fixed", phaseStart: new Date(at - 5000).toISOString(),
        app: { Running: false, OOMKilled: false, ExitCode: 1, FinishedAt: new Date(at - 1000).toISOString() } };
      assert.throws(() => phaseEnd({ ...seen, errors }), /pipes did not close/);
      return true;
    });
    assert.deepEqual(signals, [], "do not signal an already exited child");
    assert.ok(fake.stdout.destroyed && fake.stderr.destroyed && fake.unreferenced);
    assert.equal(readFileSync(path, "utf8"), prefix);
    assert.equal(existsSync(`${path}.json`), false, "do not summarize a prefix even if it ends in a valid row");
  } finally {
    clearTimeout(deadline); fake.emit("close", 0); await stopping?.catch(() => {});
    fake.stdout.destroy(); fake.stderr.destroy();
    childProcess.spawn = old; syncBuiltinESMExports();
    assert.equal(dirname(folder), tmpdir()); rmSync(folder, { recursive: true, force: true });
  }
});

const samplerStopSignal = process.platform === "win32" ? "SIGTERM" : "SIGHUP";
for (const scenario of ["EOF before stop", "connect during stop", "nonzero during stop", "unsolicited zero exit",
  "same signal observed before stop", "zero exit racing requested signal", "expected shutdown signature", "numeric signal status", "wrong signal"]) {
  test(`stats transport and shutdown: ${scenario}`, async (t) => {
    const folder = mkdtempSync(join(tmpdir(), "catalog-stats-transport-")), path = join(folder, "stats.log");
    const fake = Object.assign(new EventEmitter(), { stdout: new PassThrough(), stderr: new PassThrough(), unref() {} });
    const close = (code, signal = null) => { fake.emit("exit", code, signal); fake.emit("close", code, signal); };
    const spawned = t.mock.method(childProcess, "spawn", () => fake);
    syncBuiltinESMExports();
    t.after(() => {
      spawned.mock.restore(); syncBuiltinESMExports();
      fake.stdout.destroy(); fake.stderr.destroy();
      assert.equal(dirname(folder), tmpdir()); rmSync(folder, { recursive: true, force: true });
    });
    const app = { Running: false, OOMKilled: false, ExitCode: 1, FinishedAt: new Date(Date.now() - 1000).toISOString() };
    const seen = { pass: 1, phase: "fixed", phaseStart: new Date(Date.now() - 5000).toISOString(), app };
    fake.kill = (signal) => {
      assert.equal(signal, samplerStopSignal);
      // The kernel can accept the signal after exit but before Node reports it.
      if (scenario === "zero exit racing requested signal") return true;
      setImmediate(() => {
        if (scenario === "connect during stop") fake.stderr.write("error during connect: synthetic-private-detail\n");
        if (scenario === "nonzero during stop") close(1);
        else if (scenario === "numeric signal status") close(process.platform === "win32" ? 143 : 129);
        else if (scenario === "wrong signal") close(null, "SIGINT");
        else close(null, signal);
      });
      return true;
    };
    const sampler = sampleStats(["app"], path, 10);
    fake.stdout.write('{"Name":"app","CPUPerc":"50%","MemUsage":"8MiB / 1GiB"}\n');
    if (scenario === "EOF before stop") fake.stderr.write("unexpected EOF\n");
    if (scenario === "unsolicited zero exit") close(0);
    if (scenario === "same signal observed before stop") close(null, samplerStopSignal);
    if (scenario === "zero exit racing requested signal") setImmediate(() => close(0));
    const stopping = sampler.stop();
    if (scenario === "expected shutdown signature") {
      assert.equal((await stopping).app.samples, 1);
      assert.deepEqual(phaseEnd(seen), { pass: 1, phase: "fixed", exitCode: 1, oomKilled: false });
    } else {
      await assert.rejects(stopping, (error) => {
        const stderr = scenario === "EOF before stop" || scenario === "connect during stop";
        const errors = statsPhaseErrors(error);
        assert.deepEqual(errors.map(({ step, kind }) => [step, kind]), [["sampler", stderr ? "client-stderr" : "client-process"]]);
        assert.throws(() => phaseEnd({ ...seen, errors }), stderr ? /wrote to stderr/ : /client process failed/);
        assert.doesNotMatch(error.message, /synthetic-private-detail/);
        return true;
      });
      assert.equal(existsSync(`${path}.json`), false);
    }
  });
}

for (const failure of ["stop signal throw", "KILL throw", "emitted signal error", "emitted spawn error", "deadline", "exit race", "forced kill"]) {
  test(`stats sampler refuses ${failure} despite app exit`, async (t) => {
    const folder = mkdtempSync(join(tmpdir(), "catalog-stats-shutdown-")), path = join(folder, "stats.log");
    const fake = Object.assign(new EventEmitter(), { stdout: new PassThrough(), stderr: new PassThrough(), unref() {} });
    const prefix = '{"Name":"app","CPUPerc":"50%","MemUsage":"8MiB / 1GiB"}\n';
    const privateDetail = "synthetic-private-process-detail";
    const close = () => setImmediate(() => { fake.emit("exit", 0); fake.emit("close", 0); });
    const spawned = t.mock.method(childProcess, "spawn", () => fake);
    syncBuiltinESMExports();
    t.after(() => {
      spawned.mock.restore(); syncBuiltinESMExports();
      fake.stdout.destroy(); fake.stderr.destroy();
      assert.equal(dirname(folder), tmpdir()); rmSync(folder, { recursive: true, force: true });
    });
    let allowDeadline;
    const startStop = new Promise((resolve) => { allowDeadline = resolve; });
    fake.kill = (signal) => {
      if ((failure === "KILL throw" || failure === "forced kill") && signal === samplerStopSignal) return true;
      close();
      allowDeadline();
      if (failure === "stop signal throw" || failure === "KILL throw") throw new Error(privateDetail);
      if (failure === "emitted signal error") {
        fake.emit("error", Object.assign(new Error(privateDetail), { syscall: "kill", code: "EPERM" }));
        return false;
      }
      return failure !== "exit race";
    };
    const sampler = sampleStats(["app"], path, failure === "deadline" ? 0 : 10, { termGraceMs: 5, pipeGraceMs: 100 });
    fake.stdout.write(prefix);
    if (failure === "emitted spawn error") fake.emit("error", Object.assign(new Error(privateDetail), { syscall: "spawn docker", code: "ENOENT" }));
    if (failure === "deadline") await startStop;
    await assert.rejects(sampler.stop(), (error) => {
      const errors = statsPhaseErrors(error);
      const at = Date.parse(errors[0].at);
      const seen = { pass: 1, phase: "fixed", phaseStart: new Date(at - 5000).toISOString(),
        app: { Running: false, OOMKilled: false, ExitCode: 1, FinishedAt: new Date(at - 1000).toISOString() }, errors };
      assert.throws(() => phaseEnd(seen), /docker stats client signal failed|docker stats client process failed|stats sampler exceeded its deadline/);
      assert.deepEqual([errors[0].step, errors[0].kind], ["sampler", failure === "deadline" ? "deadline"
        : ["emitted spawn error", "exit race", "forced kill"].includes(failure) ? "client-process" : "shutdown-signal"]);
      assert.doesNotMatch(error.message, /synthetic-private-process-detail/);
      return true;
    });
    assert.equal(existsSync(`${path}.json`), false);
    assert.equal(readFileSync(path, "utf8"), prefix);
  });
}
