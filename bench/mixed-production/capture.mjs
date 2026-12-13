import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { createHash } from "node:crypto";
import { bindNativeForm, outcomes, prepareResultsValidator, resultSchema, validateResults, workload } from "../workloads/mixed.mjs";
import { parsePublicRecord, replayResponseEvidence } from "./response-evidence.mjs";

export const sha256 = (value) => createHash("sha256").update(value).digest("hex");
export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
export const expectedOutcome = (request) => request.category === "rejected-write" ? "rejected"
  : request.category === "slow" ? { complete: "completed", deadline: "deadline", cancel: "cancelled" }[request.variant] : "completed";
export function unsent(request, outcome = "not-run") {
  return { request, outcome, status: 0, contentType: null, contentEncoding: null, error: null, upstream: null, page: null, record: null, form: null, state: null };
}
export const emptyCapture = (plan, app) => ({ schema: resultSchema, workload, app, effectivePlan: plan, results: plan.requests.map((r) => unsent(r)) });

// Never serialize arbitrary exception text: native URLs, bodies and tokens can be in it.
const oracleFor = (validate) => (plan, capture, records) => {
  try { return { valid: true, result: validate(plan, capture, records), error: null }; }
  catch (e) { return { valid: false, result: null, error: e.message.startsWith("mixed contract:") ? e.message : "mixed contract: invalid evidence" }; }
};
export const oracle = oracleFor(validateResults);
export const prepareOracle = (plan, records) => oracleFor(prepareResultsValidator(plan, records));

const gaps = new Set(["native-form-unavailable", "independent-alert-readback-unavailable", "native-body-extraction-failed",
  "capture-failed-after-primary-start", "preparation-or-injector-failed", "native-preparation-failed"]);
const equal = (a, b) => assert.ok(isDeepStrictEqual(a, b), "native observation differs");

export function nativeObservation(value, request, folder, cell) {
  assert.ok(outcomes.includes(value.row.outcome));
  equal(value.row.request, request); equal([value.evidence.requestId, value.evidence.source], [request.id, request.source]);
  assert.ok(Array.isArray(value.evidence.gaps) && value.evidence.gaps.every((v) => gaps.has(v)));
  const stages = value.evidence.stages; assert.ok(Array.isArray(stages));
  for (const stage of stages) {
    assert.ok(["form-discovery", "primary", "native-redirect", "state-before", "state-after", "state-readback"].includes(stage.stage)
      && Number.isFinite(stage.elapsedMs) && stage.elapsedMs >= 0);
    assert.ok(Number.isInteger(stage.status) && stage.status >= 0 && stage.status <= 599);
    assert.ok(Number.isSafeInteger(stage.decodedBodyBytes) && stage.decodedBodyBytes >= 0);
    assert.match(stage.decodedBodySha256, /^(?!0{64}$)[a-f0-9]{64}$/);
    assert.equal(stage.decodedBodyBytes === 0, stage.decodedBodySha256 === sha256(Buffer.alloc(0)));
  }
  const primaries = stages.filter((s) => s.stage === "primary");
  assert.ok(primaries.length <= 1);
  if (value.check?.error === "native primary capture incomplete") {
    equal(value.check.passed, false);
    equal(value.row, { ...unsent(request), outcome: "network-error", error: "network-error" });
    assert.ok(!primaries.length && Number.isFinite(Date.parse(value.evidence.primaryStartedAt)));
    return { ...value, incomplete: true };
  }
  const notSent = ["dropped", "not-run", "unsupported"].includes(value.row.outcome);
  if (!notSent) {
    assert.equal(primaries.length, 1, "actual primary receipt required");
    const p = primaries[0];
    // Redirect validation may refuse after a real POST response, but before
    // the driver can normalize a row or read back the injector.
    const refusedRedirect = request.method === "POST" && [302, 303].includes(p.status) && p.error === null
      && value.evidence.gaps.includes("capture-failed-after-primary-start") && value.evidence.upstream === undefined
      && value.row.outcome === "network-error" && value.row.status === 0;
    if (refusedRedirect) {
      equal(value.row, { ...unsent(request), outcome: "network-error", error: "network-error" });
      assert.ok(stages.slice(stages.indexOf(p) + 1).every((s) => s.stage === "native-redirect" && [302, 303].includes(s.status)));
    } else {
      equal([p.status, p.contentType, p.contentEncoding, p.error], [value.row.status, value.row.contentType, value.row.contentEncoding, value.row.error]);
      // A rejected body is still an observed HTTP attempt, never a pass.
      if (cell) {
        assert.ok(p.status === 0 ? ["network-error", "timeout", "cancelled"].includes(p.error) : p.error === null);
        equal(responseOutcome(request, p), value.row.outcome);
        Object.assign(cell, { status: p.status, outcome: value.row.outcome, passed: false });
      }
      equal(upstreamEvidence(value.evidence.upstream, request), value.row.upstream);
    }
  } else {
    assert.equal(primaries.length, 0, "attempted operation relabeled unsent");
    equal(value.row.status, 0);
    for (const key of ["error", "contentType", "contentEncoding", "upstream", "page", "record", "form", "state"]) equal(value.row[key], null);
  }
  if (value.row.state) for (const stage of ["state-before", "state-after", "state-readback"]) {
    const observed = stages.filter((s) => s.stage === stage);
    assert.equal(observed.length, 1); equal([observed[0].status, observed[0].contentType], [200, "application/json"]);
    assert.ok(observed[0].decodedBodyBytes > 0, "state from empty response");
  }
  if (value.row.page) {
    const dom = value.evidence.redactedNativeDOM;
    assert.ok(typeof dom === "string" && dom.startsWith("<!DOCTYPE html>") && /<html(?:\s|>)/i.test(dom)
      && /<body(?:\s|>)/i.test(dom), "invalid native DOM receipt");
    const visible = stages.filter((s) => ["primary", "native-redirect"].includes(s.stage)).at(-1);
    assert.ok(visible && visible.contentType === "text/html");
    assert.ok(visible.decodedBodyBytes > 0, "page from empty response");
  }
  if (value.row.record) assert.ok(primaries[0].decodedBodyBytes > 0, "record from empty response");
  if (value.row.page || value.row.record || value.row.state || value.evidence.responseSchema)
    equal(value.evidence.responseSchema, "mixed-native-response-source/v1");
  assert.ok(replayResponseEvidence(value, request, (ref, path) => {
    assert.match(ref.sha256, /^[a-f0-9]{64}$/);
    assert.equal(ref.path, path);
    const bytes = readFileSync(join(folder, path));
    assert.equal(sha256(bytes), ref.sha256);
    return JSON.parse(bytes);
  }), "native response source missing or blocked");
  if (value.operation !== undefined) {
    const op = value.operation;
    equal([op.requestId, op.category, op.locale, op.variant, op.client, op.outcome, op.status],
      [request.id, request.category, request.locale, request.variant, request.client, value.row.outcome, value.row.status]);
    assert.ok([op.startedMs, op.finishedMs, op.journeyMs].every((n) => Number.isFinite(n) && n >= 0));
    assert.ok(op.finishedMs >= op.startedMs && Math.abs(op.finishedMs - op.startedMs - op.journeyMs) < 0.01);
    if (notSent) equal([op.primaryStartedMs, op.primaryMs], [null, null]);
    else {
      assert.ok(Number.isFinite(op.primaryStartedMs) && Number.isFinite(op.primaryMs) && op.primaryMs >= 0
        && op.primaryStartedMs >= op.startedMs && op.primaryStartedMs <= op.finishedMs);
      // All three clocks come from the same monotonic worker clock. Allow only
      // floating-point subtraction roundoff, not elapsed work in a zero span.
      const span = op.finishedMs - op.primaryStartedMs;
      const roundoff = Number.EPSILON * Math.max(1, op.finishedMs, op.primaryStartedMs) * 4;
      assert.ok((op.primaryMs === 0 || span > 0) && op.primaryMs <= span + roundoff, "primary latency exceeds its clock span");
      equal(op.primaryMs, primaries[0].elapsedMs);
    }
    // The native transport awaits every HTTP step serially within an operation.
    // Retained durations must fit real clock spans; do not invent step timestamps.
    const fits = (steps, start, end) => {
      const elapsed = steps.reduce((total, step) => total + step.elapsedMs, 0), span = end - start;
      const roundoff = Number.EPSILON * Math.max(1, start, end) * (steps.length + 4);
      assert.ok((elapsed === 0 || span > 0) && elapsed <= span + roundoff, "HTTP work exceeds its monotonic lifetime");
    };
    fits(stages, op.startedMs, op.finishedMs);
    if (!notSent) {
      const primary = stages.indexOf(primaries[0]), before = stages.slice(0, primary), after = stages.slice(primary);
      assert.ok(before.every((s) => ["form-discovery", "state-before"].includes(s.stage))
        && after.slice(1).every((s) => ["native-redirect", "state-after", "state-readback"].includes(s.stage)), "HTTP step crosses primary boundary");
      fits(before, op.startedMs, op.primaryStartedMs); fits(after, op.primaryStartedMs, op.finishedMs);
    }
    equal(op.nativeHttpResponses, stages.filter((s) => s.status > 0).length);
  }
  return value;
}

export function checkCell(plan, capture, records, request, reportOutcomeMismatch = true) {
  // Validate this cell with its real preceding state transitions, not fabricated success rows.
  const isolated = { ...capture, results: capture.results.map((row) => row.request.id === request.id || row.request.index < request.index
    && row.request.source === request.source && row.request.client === request.client && row.state !== null ? row : unsent(row.request, "unsupported")) };
  const checked = oracle(plan, isolated, records);
  const actual = capture.results[request.index].outcome, expected = expectedOutcome(request);
  const mismatch = reportOutcomeMismatch && actual !== expected ? `expected ${expected}, got ${actual}` : null;
  return { passed: checked.valid && actual === expected, error: [checked.error, mismatch].filter(Boolean).join("; ") || null };
}

export function upstreamEvidence(observation, request) {
  const paths = [...new Set(observation.events.map((event) => event.path))];
  return { requests: observation.requests, completed: observation.completed, cancelled: observation.cancelled, pending: observation.pending,
    path: paths.length === 1 ? paths[0] : paths.length ? "multiple-paths" : null, mode: observation.mode };
}

export async function control(base, token, id, value) {
  const response = await fetch(`${base}/__mixed/control${value ? "" : `?id=${encodeURIComponent(id)}`}`, {
    method: value ? "POST" : "GET", headers: { authorization: `Bearer ${token}` },
    ...(value ? { body: JSON.stringify({ id, ...value }) } : {}), signal: AbortSignal.timeout(5000), redirect: "error",
  });
  if (response.status !== 200) throw new Error("injector unavailable");
  return response.json();
}

export function responseOutcome(request, response) {
  if (response.error) return response.error;
  if (response.status === 429) return "limited";
  if ([401, 403, 419].includes(response.status)) return "refused";
  if (request.category === "slow" && request.variant === "deadline" && [408, 503, 504].includes(response.status)) return "deadline";
  if (request.category === "rejected-write" && [200, 302, 303, 400, 422].includes(response.status)) return "rejected";
  return [200, 201, 202, 204, 302, 303].includes(response.status) ? "completed" : "failed";
}

/** Execute in plan order. This is stricter than per-source/client ordering and makes injector
 * attribution unambiguous. Transport owns cookies/CSRF, never this module or the oracle. */
export async function captureSource({ plan, records, app, source, transport, injector, settings, save, reportOutcomeMismatch = true }) {
  const capture = emptyCapture(plan, app), cells = [];
  for (const request of plan.requests.filter((r) => r.source === source)) {
    const evidence = { requestId: request.id, source, stages: [], gaps: [], clock: "driver monotonic wall time, not CPU or load latency" };
    let row = unsent(request), started = false;
    try {
      await injector.begin(`prep_${request.id}`, "normal", 0);
      let binding, before = null;
      if (request.method === "POST") {
        const form = await transport.discover(request, evidence);
        if (!form) {
          row = unsent(request, "unsupported"); evidence.gaps.push("native-form-unavailable");
        } else {
          binding = bindNativeForm(request, form);
          before = await transport.readState(request, evidence, "before");
          if (before === null) evidence.gaps.push("independent-alert-readback-unavailable");
        }
      }
      if (request.method !== "POST" || binding) {
        const mode = request.category === "slow" ? request.variant : "normal";
        const delayMs = request.category !== "slow" ? 0 : request.variant === "complete" ? settings.completeDelayMs : settings.slowDelayMs;
        await injector.begin(request.id, mode, delayMs); started = true;
        evidence.primaryStartedAt = new Date().toISOString();
        await save(request, { row: { ...unsent(request), outcome: "network-error", error: "network-error" }, evidence,
          check: { passed: false, error: "native primary capture incomplete" } }, "started");
        const response = await transport.send(request, binding, evidence, injector);
        const outcome = responseOutcome(request, response);
        row = { request, outcome, status: response.status, error: response.error, contentType: response.contentType, contentEncoding: response.contentEncoding,
          upstream: null, page: null, record: null, form: binding?.evidence ?? null, state: null };
        if (["completed", "rejected"].includes(outcome)) {
          try {
            if (request.category === "json") row.record = parsePublicRecord(response.body);
            else row.page = await transport.snapshot(response, request, evidence);
          } catch { evidence.gaps.push("native-body-extraction-failed"); }
        }
        // Take the primary counters before any readback so setup/state HTTP cannot inflate them.
        const settleUntil = Date.now() + settings.cleanupMs;
        let observation;
        do {
          observation = await injector.read(request.id);
          if (!observation.pending || Date.now() >= settleUntil) break;
          await sleep(20);
        } while (true);
        row.upstream = upstreamEvidence(observation, request); evidence.upstream = observation;
        if (request.method === "POST") {
          await injector.begin(`state_${request.id}`, "normal", 0);
          const after = await transport.readState(request, evidence, "after");
          const readback = await transport.readState(request, evidence, "readback");
          if (before !== null && after !== null && readback !== null) row.state = { before, after, readback: { via: "independent-read", alerts: readback } };
        }
      }
    } catch {
      evidence.gaps.push(started ? "capture-failed-after-primary-start" : "preparation-or-injector-failed");
      // An attempted request is never relabeled unsupported/not-run. Incomplete evidence fails.
      if (started && row.outcome === "not-run") row = { ...row, outcome: "network-error", error: "network-error" };
    }
    capture.results[request.index] = row;
    const check = checkCell(plan, capture, records, request, reportOutcomeMismatch);
    cells.push({ requestId: request.id, category: request.category, locale: request.locale, variant: request.variant,
      outcome: row.outcome, status: row.status, passed: check.passed, error: check.error, gaps: evidence.gaps });
    await save(request, { row, evidence, check }, "finished");
  }
  return { capture, cells };
}

export function combine(plan, app, sources) {
  const capture = emptyCapture(plan, app);
  for (const source of sources) for (const row of source.capture.results) if (row.request.source === source.source) capture.results[row.request.index] = row;
  return capture;
}

export function functionalFindings(plan, cells) {
  const byId = new Map(cells.map((cell) => [cell.requestId, cell]));
  return plan.requests.flatMap(({ id, index, variant }) => {
    const cell = byId.get(id);
    if (!cell || cell.passed) return [];
    const reasons = [...new Set([cell.error, ...(cell.gaps ?? cell.reasons ?? [])].filter(Boolean))];
    return [{ index, requestId: id, variant, reason: reasons.join("; ") || `native request ${cell.outcome}` }];
  });
}

export function answeredFunctionalRequest(saved, request) {
  if (saved?.row?.request?.id !== request.id || saved.evidence?.requestId !== request.id || saved.evidence.source !== request.source
    || !Array.isArray(saved.evidence.stages)) return false;
  return saved.evidence.stages.some(({ stage, status, elapsedMs }) =>
    ["form-discovery", "primary", "native-redirect", "state-before", "state-after", "state-readback"].includes(stage)
    && Number.isInteger(status) && status >= 100 && status <= 599 && Number.isFinite(elapsedMs) && elapsedMs >= 0);
}

export function timingExclusion(entry, answered) {
  if (!entry.image) return "native image unavailable";
  if (answered) return null;
  return Object.values(entry.sources).some((source) => source.container)
    ? "no functional requests answered" : "native app did not start";
}
