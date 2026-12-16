import assert from "node:assert/strict";
import test from "node:test";
import { records as fixture } from "../marketplace/fixtures.mjs";
import { expectedPage, labels } from "../marketplace/records.mjs";
import { createPlan } from "../workloads/mixed.mjs";
import { selectedApps } from "../workloads/registry.mjs";
import { answeredFunctionalRequest, captureSource, nativeObservation, sha256, checkCell, combine, emptyCapture, expectedOutcome, functionalFindings, oracle, responseOutcome, timingExclusion, unsent, upstreamEvidence } from "./capture.mjs";
import { formatResult, parseArgs, runExitCode } from "./run.mjs";

const record = fixture().item_1; record.contents = []; record.included_in = [];
const records = { item_1: record }, plan = createPlan({ seed: 7, clients: 2, repetitions: 1, records });
const settings = { completeDelayMs: 1, slowDelayMs: 50, cleanupMs: 1 };

// Test vectors ONLY. No adapter imports these or saves them as native verification.
async function testVector(source, mutate = () => {}) {
  const states = new Map(), saved = [], modes = new Map();
  let current;
  const transport = {
    async discover(request) {
      return { client: request.client, source, locale: request.locale, itemId: request.itemId, method: "POST", action: request.formPage,
        contentType: "application/x-www-form-urlencoded", fields: ["email", "target_price"], transport: { secret: "DO-NOT-PERSIST" } };
    },
    async readState(request) { return structuredClone(states.get(request.client) ?? []); },
    async send(request, binding) {
      assert.equal(binding?.transport.secret ?? "DO-NOT-PERSIST", "DO-NOT-PERSIST");
      if (request.category === "accepted-write") states.set(request.client, [...(states.get(request.client) ?? []), { item_id: request.itemId, email: request.input.email, target_minor: request.targetMinor }]);
      const outcome = expectedOutcome(request);
      return { status: outcome === "deadline" ? 503 : outcome === "cancelled" ? 0 : 200,
        error: outcome === "cancelled" ? "cancelled" : null, contentType: outcome === "cancelled" ? null : request.accept,
        contentEncoding: outcome === "cancelled" ? null : "identity", body: Buffer.from(JSON.stringify(record)) };
    },
    async snapshot(response, request) {
      const message = request.category === "rejected-write" ? labels[request.locale][request.variant] : request.category !== "accepted-write" ? ""
        : labels[request.locale].alert_set.replace("{email}", request.input.email).replace("{title}", record.title)
          .replace("{price}", new Intl.NumberFormat(request.locale, { style: "currency", currency: "USD" }).format(request.targetMinor / 100));
      return expectedPage(record, request.locale, { ...request.query, message });
    },
  };
  const injector = {
    async begin(id, mode, delayMs) { current = id; modes.set(id, { mode, delayMs }); },
    async read(id) {
      assert.equal(current, id);
      const mode = modes.get(id).mode, cancelled = source === "api" && ["cancel", "deadline"].includes(mode);
      return { requests: source === "api" ? 1 : 0, completed: source === "api" && !cancelled ? 1 : 0, cancelled: cancelled ? 1 : 0,
        pending: 0, mode, events: source === "api" ? [{ path: "/marketplace/records/item_1" }] : [] };
    },
  };
  mutate({ transport, injector });
  const result = await captureSource({ plan, records, app: "corten", source, transport, injector, settings, save: async (request, value, phase) => { if (phase === "finished") saved.push({ request, ...value }); } });
  return { ...result, source, saved };
}

let baseline;
async function goodCapture() {
  baseline ??= Promise.all([testVector("fixture"), testVector("api")]).then((parts) => ({ parts, capture: combine(plan, "corten", parts) }));
  return structuredClone(await baseline);
}

test("executes all scheduled categories and isolates native state by source/client", async () => {
  const { parts, capture } = await goodCapture();
  assert.equal(capture.results.length, 53);
  assert.equal(oracle(plan, capture, records).result.functionalPassed, true);
  assert.ok(parts.every((part) => part.cells.every((cell) => cell.passed)));
  for (const part of parts) {
    assert.equal(part.saved.length, plan.requests.filter((r) => r.source === part.source).length);
    assert.ok(!JSON.stringify(part).includes("DO-NOT-PERSIST"));
  }
});

test("actual POST with missing independent readback is attempted, invalid, and never synthesized", async () => {
  const part = await testVector("api", ({ transport }) => { transport.readState = async () => null; });
  const writes = part.capture.results.filter((r) => r.request.source === "api" && r.request.method === "POST");
  assert.ok(writes.every((r) => r.status === 200 && ["completed", "rejected"].includes(r.outcome) && r.state === null));
  assert.ok(part.cells.filter((c) => c.category.endsWith("-write")).every((c) => !c.passed && c.gaps.includes("independent-alert-readback-unavailable")));
  assert.ok(part.cells.filter((c) => !c.category.endsWith("-write")).every((c) => c.passed), "one app gap must not hide independent read evidence");
});

test("missing form remains an unsupported unsent cell; no page substitution", async () => {
  let posts = 0;
  const part = await testVector("fixture", ({ transport }) => {
    transport.discover = async () => null;
    const send = transport.send; transport.send = async (...args) => { if (args[0].method === "POST") posts++; return send(...args); };
  });
  assert.equal(posts, 0);
  assert.ok(part.cells.filter((c) => c.category.endsWith("-write")).every((c) => c.outcome === "unsupported" && !c.passed));
});

test("an interrupted primary remains an attempted failure, never an answer", () => {
  const request = plan.requests[0];
  const marker = { row: { ...unsent(request), outcome: "network-error", error: "network-error" },
    evidence: { source: request.source, requestId: request.id, primaryStartedAt: new Date().toISOString(), gaps: [], stages: [] },
    check: { passed: false, error: "native primary capture incomplete" } };
  const observed = nativeObservation(marker, request);
  assert.equal(observed.incomplete, true);
  assert.equal(observed.row.outcome, "network-error");
  assert.equal(answeredFunctionalRequest(observed, request), false);
  marker.check.passed = true;
  assert.throws(() => nativeObservation(marker, request));
});

test("a transport exception after the primary starts cannot be relabeled unsent", async () => {
  const part = await testVector("api", ({ transport }) => { transport.send = async () => { throw new Error("token=DO-NOT-PERSIST"); }; });
  assert.ok(part.cells.every((c) => c.outcome === "network-error" && !c.passed));
  assert.ok(!JSON.stringify(part).includes("DO-NOT-PERSIST"));
});

const attacks = {
  "wrong localized page": (row) => { row.page.locale = "en-US"; },
  "missing listing work": (row) => { row.page.listings.pop(); },
  "unlocalized labels": (row) => { row.page.headings[0] = "Listings"; },
  "missing numeric schema": (row) => { delete row.record.summary; },
  "localized JSON strings": (row) => { row.record.summary.count = "1,000"; },
  "wrong upstream path": (row) => { row.upstream.path = "/marketplace/records/item_2"; },
  "cached upstream response": (row) => { row.upstream.requests = 0; row.upstream.completed = 0; },
  "leaked upstream work": (row) => { row.upstream.pending = 1; row.upstream.cancelled = 0; },
  "client abort with upstream completion": (row) => { row.upstream.completed = 1; row.upstream.cancelled = 0; },
  "fake deadline from network timeout": (row) => { row.status = 0; row.error = "timeout"; row.outcome = "timeout"; row.contentType = null; row.contentEncoding = null; },
  "unconfirmed slow injection": (row) => { row.upstream.mode = "normal"; },
  "success message without committed state": (row) => { row.state.after = row.state.before; row.state.readback.alerts = row.state.before; },
  "echo readback": (row) => { row.state.readback.via = "post-response"; },
  "invalid write changed state": (row) => { row.state.after.push({ item_id: "item_1", email: "bad", target_minor: 1 }); },
  "stale session state": (row) => { row.state.before.push({ item_id: "item_1", email: "stale", target_minor: 1 }); },
  "wrong native form input": (row) => { row.form.input.target_price = "1.00"; },
};
for (const [name, attack] of Object.entries(attacks)) test(`oracle gate rejects ${name}`, async () => {
  const { capture } = await goodCapture();
  const row = capture.results.find((r) => name.includes("JSON") || name.includes("schema") ? r.request.category === "json"
    : name.includes("deadline") ? r.request.variant === "deadline" : name.includes("abort") || name.includes("leaked") || name.includes("slow") ? r.request.variant === "cancel"
      : name.includes("invalid write") ? r.request.category === "rejected-write"
        : /state|readback|form|message/.test(name) ? r.request.category === "accepted-write"
          : r.request.category === "listings" && r.request.source === "api" && r.request.locale === "fr-FR" && r.request.variant === "asc");
  attack(row);
  const result = oracle(plan, capture, records);
  assert.ok(!result.valid || !result.result.functionalPassed, name);
});

test("records why a successful HTTP response failed the planned deadline", async () => {
  const part = await testVector("api", ({ transport, injector }) => {
    const send = transport.send, read = injector.read;
    transport.send = async (request, ...args) => request.variant === "deadline"
      ? { status: 200, error: null, contentType: request.accept, contentEncoding: "identity" }
      : send(request, ...args);
    injector.read = async (id) => {
      const observed = await read(id);
      return observed.mode === "deadline" ? { ...observed, cancelled: 0, completed: 1 } : observed;
    };
  });
  const { parts } = await goodCapture(), capture = combine(plan, "topcoat", [parts[0], part]);
  assert.equal(oracle(plan, capture, records).valid, true);
  assert.equal(oracle(plan, capture, records).result.functionalPassed, false);
  const cells = part.cells.map((c) => ({ ...c, source: "api" })), failures = cells.filter((c) => c.variant === "deadline");
  assert.ok(failures.length > 0);
  for (const c of failures) assert.deepEqual([c.passed, c.status, c.error], [false, 200, "expected deadline, got completed"]);
  const request = plan.requests.find((r) => r.id === failures[0].requestId);
  const wrongPage = structuredClone(capture);
  wrongPage.results[request.index].page = null;
  assert.deepEqual(checkCell(plan, wrongPage, records, request), {
    passed: false, error: "mixed contract: localized page/listings/message differs; expected deadline, got completed",
  });
  assert.deepEqual(checkCell(plan, capture, records, request, false), { passed: false, error: null });
  const findings = functionalFindings(plan, cells);
  assert.deepEqual(findings.map((c) => c.requestId), failures.map((c) => c.requestId));
  const status = { options: { measure: true, apps: ["corten", "topcoat"] }, functionalPassed: false, timingBlocked: false,
    functionalFindings: { topcoat: findings }, timingExcluded: {}, timing: { timedApps: ["corten", "topcoat"] }, failures: [], cleanupFailures: [] };
  assert.equal(runExitCode(status), 0);
  assert.match(formatResult(status), /corten: timed \| topcoat: timed, .*expected deadline, got completed/);
  for (const timedApps of [["corten"], ["topcoat"], []]) assert.equal(runExitCode({ ...status, timing: { timedApps } }), 1);
  assert.equal(runExitCode({ ...status, timingBlocked: true }), 1);
  for (const stage of ["execution-evidence-seal", "timing-evidence-pack", "timing-evidence-budget"])
    assert.equal(runExitCode({ ...status, cleanupFailures: [{ stage }] }), 1);
});

test("timing admission requires an image and an answered native request, not an oracle pass", () => {
  assert.deepEqual(selectedApps("mixed-production"), ["corten", "aspnet", "spring", "django", "express", "fastapi", "topcoat", "gin", "drogon"]);
  const entry = { cells: [{ status: 0 }], sources: {} };
  assert.equal(timingExclusion(entry), "native image unavailable");
  entry.image = {};
  assert.equal(timingExclusion(entry), "native app did not start");
  entry.sources.fixture = { container: {} };
  assert.equal(timingExclusion(entry), "no functional requests answered");
  const request = plan.requests[0];
  const saved = { row: { ...unsent(request), outcome: "network-error" }, evidence: {requestId: request.id, source: request.source,
    gaps: ["capture-failed-after-primary-start"], stages: [{ stage: "primary", status: 303, elapsedMs: 1 }] } };
  assert.equal(timingExclusion(entry, answeredFunctionalRequest(saved, request)), null);
  for (const stage of [{ stage: "primary", status: 0, elapsedMs: 1 }, { stage: "readiness", status: 200, elapsedMs: 1 }]) {
    saved.evidence.stages = [stage];
    assert.equal(timingExclusion(entry, answeredFunctionalRequest(saved, request)), "no functional requests answered");
  }
});

test("real native success evidence is required even for rejected writes and failure statuses", () => {
  const request = plan.requests.find((r) => r.category === "rejected-write");
  assert.equal(responseOutcome(request, { status: 403, error: null }), "refused");
  assert.equal(responseOutcome(request, { status: 429, error: null }), "limited");
  assert.equal(responseOutcome(request, { status: 500, error: null }), "failed");
  assert.equal(responseOutcome(request, { status: 200, error: null }), "rejected");
});

test("upstream facts are not rewritten to the requested path or mode", () => {
  const result = upstreamEvidence({ requests: 2, completed: 1, cancelled: 0, pending: 1, mode: "normal", events: [{ path: "/wrong" }, { path: "/also-wrong" }] }, plan.requests[0]);
  assert.equal(result.path, "multiple-paths"); assert.equal(result.pending, 1);
});

test("CLI accepts explicit bounded native windows but no cloud/nightly or qualification override", () => {
  assert.equal(parseArgs(["w1"]).round, "w1");
  assert.equal(parseArgs(["w1"]).slowDelayMs, 40000);
  assert.ok(parseArgs(["w1"]).requestTimeoutMs > parseArgs(["w1"]).slowDelayMs);
  assert.equal(parseArgs(["w1", "--build", "--apps", "corten,express"]).build, true);
  assert.throws(() => parseArgs(["w1", "--build", "--build-ref", "e8c23cf"]));
  assert.equal(parseArgs(["w1", "--build", "--measure", "--profile", "matched", "--duration", "60"]).duration, 60);
  for (const args of [["r17"], ["w01"], ["w1", "--cloud", "yes"], ["w1", "--duration", "0"], ["w1", "--clients", "0"],
    ["w1", "--request-timeout-ms", "NaN"], ["w1", "--apps", "corten,corten"], ["w1", "--seed", "1", "--seed", "2"],
    ["w1", "--build", "--images", "images.json"], ["w1", "--build", "--build"], ["w1", "--build-ref", "e8c23cf"],
    ["w1", "--build", "--build-ref", "main"], ["w1", "--build", "--build-ref", "--upload"], ["w1", "--measure"],
    ["w1", "--build", "--measure", "--clients", "1"], ["w1", "--profile", "qualified"], ["w1", "--max-cycles", "129"],
    ["w1", "--qualified", "true"], ["w1", "--passes", "6"]]) assert.throws(() => parseArgs(args));
});

test("the default measured window leaves cycle headroom for the r128 fixture pace", () => {
  const official = ["w1", "--build", "--measure", "--profile", "matched"];
  const { duration, maxCycles } = parseArgs(official);
  const fixtureCycleMs = 2500; // r128's fastest sustained 16-cycle window took more than 40 seconds.
  const cyclesToFillWindow = Math.ceil(duration * 1000 / fixtureCycleMs);
  assert.equal(duration, 120);
  // The exact arguments bench/remote.mjs gives Mixed Production.
  assert.equal(parseArgs(["w1", "--build", "--measure"]).warmup, 30, "the same 30 s warmup as the other timed groups");
  assert.ok(maxCycles > cyclesToFillWindow, `fixture needs ${cyclesToFillWindow} cycles; cap is ${maxCycles}`);
  assert.ok(maxCycles <= 128);
  assert.equal(parseArgs([...official, "--max-cycles", "16"]).maxCycles, 16);
});

test("live capture binds the correct JSON answer to its bytes and upstream observation", async () => {
  const { saved } = await testVector("api");
  const { request, row, evidence } = saved.find((v) => v.request.category === "json");
  const body = Buffer.from(JSON.stringify(row.record));
  const { status, error, contentType, contentEncoding } = row;
  evidence.responseSchema = "mixed-native-response-source/v1";
  evidence.stages = [{ stage: "primary", status, error, contentType, contentEncoding, elapsedMs: 1,
    decodedBodyBytes: body.length, decodedBodySha256: sha256(body), sourceBody: { kind: "record", base64: body.toString("base64") } }];
  nativeObservation({ row, evidence }, request);
  const malformed = structuredClone({ row, evidence });
  malformed.row.record = null;
  malformed.evidence.gaps = ["native-body-extraction-failed"];
  delete malformed.evidence.stages[0].sourceBody;
  const cell = { outcome: "not-run", status: 0, passed: false };
  assert.throws(() => nativeObservation(malformed, request, undefined, cell));
  assert.deepEqual(cell, { outcome: "completed", status: 200, passed: false });
  for (const [error, outcome] of [["unexpected transport text", "completed"], [null, "failed"], ["timeout", "timeout"]]) {
    malformed.evidence.stages[0].error = malformed.row.error = error;
    malformed.row.outcome = outcome;
    const refused = { outcome: "not-run", status: 0, passed: false };
    assert.throws(() => nativeObservation(malformed, request, undefined, refused));
    assert.deepEqual(refused, { outcome: "not-run", status: 0, passed: false });
  }
  for (const change of [
    (v) => { v.row.record.title = "wrong"; }, (v) => { delete v.evidence.stages[0].sourceBody; },
    (v) => { v.evidence.upstream.pending++; }, (v) => { v.evidence.source = "fixture"; },
    (v) => { v.evidence.stages = []; },
  ]) {
    const value = structuredClone({ row, evidence });
    change(value);
    assert.throws(() => nativeObservation(value, request));
  }
});

test("native redirect refusal retains the real HTTP clock only as diagnostic evidence", () => {
  const request = plan.requests.find((r) => r.method === "POST"), { id, source, category, locale, variant, client } = request;
  const value = { row: { ...unsent(request), outcome: "network-error", error: "network-error" }, evidence: { requestId: id, source,
    gaps: ["capture-failed-after-primary-start"], stages: [{ stage: "primary", status: 303, error: null, elapsedMs: 2,
      decodedBodyBytes: 0, decodedBodySha256: sha256(Buffer.alloc(0)) }] },
    operation: { requestId: id, category, locale, variant, client, startedMs: 0, primaryStartedMs: 1, finishedMs: 4,
      journeyMs: 4, primaryMs: 2, outcome: "network-error", status: 0, nativeHttpResponses: 1 }, incomplete: false };
  const observe = (v) => nativeObservation(v, request);
  assert.equal(observe(value).operation.primaryMs, 2);
  for (const mutate of [
    (v) => { v.evidence.gaps = []; }, (v) => { v.evidence.stages[0].status = 200; },
    (v) => { v.operation.nativeHttpResponses = 0; }, (v) => { v.operation.primaryStartedMs = 3; },
    (v) => { v.evidence.stages[0].decodedBodyBytes = 1; }, (v) => { v.row.page = {}; }, (v) => { v.operation.primaryMs = 1; },
  ]) {
    const changed = structuredClone(value); mutate(changed); assert.throws(() => observe(changed));
  }
});
