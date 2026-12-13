import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { jsonCheckSchema } from "../workloads/json-check.mjs";
import { verifyRecordAttempt, verifyCheckerExit, verifyAttemptWindow } from "../catalog/record-attempt.mjs";
import { aggregate, deriveLoad, loadConfig, payloads, phases, route, sha256, upstreamReadDelta, verifyParticipants, verifyRuntime, workerSnapshot } from "./contract.mjs";
import { captureLimits, deriveProductionPhase, successfulUpstream, verifyLife, verifyWorkerReset, workerIdentities } from "./production.mjs";

// Replay retained functional observations, not application code. In particular,
// byte forwarding can pass this gate; the observed checks do not prove how JSON was produced.
export function verifyFunctional(functional, events, profile, records, options) {
  return functionalVerifier(profile, records, options)(functional, events);
}

// A reset answers at the default configuration with no reads, finishes or aborts on any worker.
function verifyEmptyReset(body) {
  const ids = verifyWorkerReset(body), snapshot = workerSnapshot(body);
  assert.ok(isDeepStrictEqual(snapshot.upstreamReads, {}) && successfulUpstream(snapshot.upstreamResponses, {}), "upstream reset not empty");
  return ids;
}

// The configuration digest the upstream answers for a control body (bench/json-api/upstream.mjs).
function controlConfiguration({ record, pretty, status = 200 }) {
  const override = record ? { id: record.id, body: JSON.stringify(record, null, pretty ? 2 : undefined) } : null;
  return { status, configuration: sha256(JSON.stringify({ status, override })) };
}

export function verifyFunctionalFailure(failure, events, expected, records, { historical = false, workers = false } = {}) {
  assert.deepEqual(failure.identity, expected, "wrong failed checker identity");
  verifyCheckerExit(failure.exit);
  const p = payloads[expected.payload], attempt = failure.attempt;
  verifyRecordAttempt(attempt, records, `/api/${p.path}`);
  verifyAttemptWindow(attempt, failure.clock);
  const controls = events.filter((e) => e.kind === "control"), responses = events.filter((e) => e.kind === "application");
  assert.equal(events.length, controls.length + responses.length, "unknown raw checker event");
  assert.equal(responses.length, attempt.requests.length, "missing raw checker responses");
  const byPath = new Map(attempt.requests.map((r) => [r.path, r.response]));
  const seen = new Set();
  for (const e of responses) {
    assert.equal(e.method, "GET"); assert.ok(!seen.has(e.path) && byPath.has(e.path), "duplicate/foreign raw response"); seen.add(e.path);
    assert.deepEqual({ status: e.status, type: e.type, body: e.body }, byPath.get(e.path), "attempt differs from raw response");
  }
  const path = `/__${p.path}/control`;
  const reset = (e) => { assert.equal(e?.kind, "control"); assert.equal(e.method, "POST"); assert.equal(e.path, path);
    assert.equal(e.status, 200); assert.deepEqual(e.value, {}); JSON.parse(e.body); };
  assert.equal(controls.length, expected.source === "api" ? 3 : 2);
  reset(events[0]);
  const counter = events.at(expected.source === "api" ? -2 : -1);
  assert.equal(counter?.kind, "control"); assert.equal(counter.method, "GET"); assert.equal(counter.path, path); assert.equal(counter.status, 200);
  const control = JSON.parse(counter.body);
  assert.deepEqual(control.requests, expected.source === "api" ? Object.fromEntries(attempt.requests.map((r) => [r.id, 1])) : {});
  if (workers) {
    // Either source: the opening reset is empty on every worker, and the sweep's counter comes
    // from the same processes in the same epoch, each worker finishing every read it started.
    const initial = JSON.parse(events[0].body), ids = verifyEmptyReset(initial);
    assert.ok(isDeepStrictEqual(verifyWorkerReset(control), ids), "failed sweep: upstream workers changed");
    joinWorkers({ control: initial }, { control });
    assert.ok(control.workers.every(w => successfulUpstream(w, w.requests)), "failed sweep: upstream worker finishes differ");
    if (expected.source === "api") {
      const closing = JSON.parse(events.at(-1).body);
      assert.ok(isDeepStrictEqual(verifyEmptyReset(closing), ids) && closing.epoch === control.epoch + 1,
        "failed API sweep: closing reset skipped an epoch or changed workers");
    }
  }
  if (expected.source === "api") {
    if (!historical || control.status !== undefined) assert.equal(control.status, 200, "failed API sweep: unhealthy configured upstream status");
    if (control.answers !== undefined) assert.deepEqual(control.answers, { 200: attempt.requests.length }, "failed API sweep: non-200 upstream answers");
    if (!historical || counter.sweepEnd !== undefined) {
      assert.deepEqual(counter.sweepEnd?.upstreamReads, control.requests, "failed API sweep: upstream read boundary differs or is missing");
      assert.ok(successfulUpstream(counter.sweepEnd.upstreamResponses, control.requests), "failed API sweep: not every upstream read finished with 200");
      if (workers) {
        const end = counter.sweepEnd.upstreamControl;
        assert.ok(end && isDeepStrictEqual(control, end) && isDeepStrictEqual(workerSnapshot(end), counter.sweepEnd),
          "failed API sweep: upstream worker finishes differ");
      }
    }
  }
  if (expected.source === "api") reset(events.at(-1));
  assert.ok(events.slice(1, expected.source === "api" ? -2 : -1).every((e) => e.kind === "application"), "unexpected sweep control");
  return true;
}

export function functionalLiveness(infos) {
  return Object.fromEntries(Object.entries(infos).map(([role, info]) => [role, { containerId: info.Id, startedAt: info.State.StartedAt,
    status: info.State.Status, running: info.State.Running, oomKilled: info.State.OOMKilled, dead: info.State.Dead,
    paused: info.State.Paused, restarting: info.State.Restarting, restartCount: info.RestartCount, exitCode: info.State.ExitCode, error: info.State.Error }]));
}
export function verifyFunctionalLiveness(raw, failure) {
  assert.deepEqual(Object.keys(raw.liveness ?? {}).sort(), ["app", "upstream"], "functional participant state missing");
  for (const role of ["app", "upstream"]) {
    const state = raw.liveness[role];
    assert.ok(Number.isFinite(Date.parse(state.startedAt)) && Date.parse(state.startedAt) <= failure.clock.startedAt, "participant started after checker");
    assert.deepEqual(state, { containerId: role === "app" ? raw.runtime.containerId : raw.participants.upstream.containerId,
      startedAt: state.startedAt, status: "running", running: true, oomKilled: false, dead: false, paused: false,
      restarting: false, restartCount: 0, exitCode: 0, error: "" }, "functional participant exited, restarted or OOM-killed");
  }
}

// Prepare immutable expected bytes once; each application's observations are
// still checked independently. Alternate JSON formatting uses structural replay.
export function functionalVerifier(profile, records, { workers = false } = {}) {
  const p = payloads[profile.payload], ids = Object.keys(records), first = ids[0], selected = new Set(ids);
  const recordsSha256 = sha256(JSON.stringify(records));
  const bodies = new Map(ids.map((id) => [id, JSON.stringify(records[id])])), firstRecord = JSON.parse(bodies.get(first));
  return (functional, events) => {
    assert.equal(functional.schema, jsonCheckSchema);
    assert.equal(functional.payload, profile.payload); assert.equal(functional.source, profile.source);
    assert.equal(functional.recordsSha256, recordsSha256);
    assert.equal(functional.jsonRecords, ids.length); assert.equal(functional.missing, true);
    assert.equal(functional.nativeSerializationVerified, false, "functional gate cannot assert native serialization");
    assert.equal(functional.readyForLoad, false, "functional gate cannot assert load readiness");
    assert.ok(Array.isArray(events), "raw JSON observations required");
    let next = 0;
    const take = (kind, method, path) => {
      const event = events[next++];
      assert.ok(event, "missing raw response");
      assert.equal(event.kind, kind); assert.equal(event.method, method); assert.equal(event.path, path);
      return event;
    };
    const jsonType = (e, error = false) => {
      assert.ok((error ? ["application/json", "application/problem+json"] : ["application/json"]).includes(e.type?.split(";")[0].trim().toLowerCase()), "raw response is not JSON");
    };
    const json = (e, error = false) => { jsonType(e, error); return JSON.parse(e.body); };
    // Fixed workers: every control answer is checked against each worker's receipt, from the
    // same processes throughout. Each control POST moves every worker exactly one epoch and
    // answers empty, with the status and configuration it posted. Each counter read stays in
    // that epoch, and every worker finished each read it started with the expected code.
    let pool;
    const receipt = (body, posted, code) => {
      if (!workers) return;
      const ids = workerIdentities(body), reset = posted !== undefined;
      if (pool) {
        assert.ok(isDeepStrictEqual(ids, pool.ids), "functional upstream workers changed");
        assert.equal(body.epoch, pool.epoch + (reset ? 1 : 0), "functional upstream epoch skipped or repeated");
      } else assert.ok(reset, "functional upstream read before its reset");
      const expected = reset ? controlConfiguration(posted) : pool;
      assert.ok(body.status === expected.status && body.configuration === expected.configuration,
        "functional upstream status or configuration differs from its control");
      for (const w of body.workers) {
        const n = Object.values(w.requests).reduce((a, b) => a + b, 0);
        assert.ok(w.aborted === 0 && isDeepStrictEqual(w.completed, n ? { [code]: n } : {}) && (!reset || n === 0),
          "functional upstream worker did not finish its reads as expected");
      }
      pool = { ids, epoch: body.epoch, status: expected.status, configuration: expected.configuration };
    };
    const control = (value) => {
      const e = take("control", "POST", `/__${p.path}/control`);
      assert.deepEqual(e.value, value); assert.equal(e.status, 200); receipt(JSON.parse(e.body), value);
    };
    const counters = (requests, code = 200) => {
      const e = take("control", "GET", `/__${p.path}/control`), body = JSON.parse(e.body);
      assert.equal(e.status, 200); assert.deepEqual(body.requests, requests, "raw upstream read counts differ");
      receipt(body, undefined, code);
    };
    const record = (id, expected = bodies.get(id)) => {
      const e = take("application", "GET", route(profile, id));
      assert.equal(e.status, 200); jsonType(e);
      if (e.body !== expected) assert.deepEqual(JSON.parse(e.body), JSON.parse(expected));
    };
    control({});
    const sweep = new Set();
    for (let i = 0; i < ids.length; i++) {
      const e = events[next], id = e?.path?.slice(`/api/${p.path}/`.length);
      assert.ok(selected.has(id) && !sweep.has(id), "missing, duplicate or wrong sweep record"); sweep.add(id);
      record(id);
    }
    if (profile.source === "api") { counters(Object.fromEntries(ids.map((id) => [id, 1]))); control({}); }
    let absent = `${first.split("_")[0]}_${ids.length + 1}`;
    while (selected.has(absent)) absent += "0";
    const missing = take("application", "GET", route(profile, absent));
    assert.equal(missing.status, 404); json(missing, true);
    if (profile.source === "api") {
      counters({ [absent]: 1 }, 404);
      for (const version of [1, 2]) {
        const changed = { ...firstRecord, title: `${firstRecord.title} JSON upstream ${version}` };
        control({ record: changed, pretty: true }); record(first, JSON.stringify(changed)); counters({ [first]: 1 });
      }
      for (const status of p.errors) {
        control({ status });
        const e = take("application", "GET", route(profile, first));
        assert.ok(e.status >= 500 && e.status < 600, "upstream error became JSON success/redirect"); json(e, true); counters({ [first]: 1 }, status);
      }
      control({});
      assert.deepEqual(functional.upstream, { readsPerRequest: 1, completeRecordSweep: true, uncachedJson: true,
        errorStatuses: p.errors, redirectsTested: p.errors.includes(302) });
    } else { counters({}); assert.equal(functional.upstream, null); }
    assert.equal(next, events.length, "extra raw JSON observations");
    return true;
  };
}

export function verifyCold(raw, expected, options, context) {
  assert.deepEqual(raw.identity, expected, "wrong cold identity");
  verifyRuntime(raw.runtime, expected, context);
  verifyParticipants(raw, expected, { ...context, cold: true }, ["upstream", "probe"]);
  const c = raw.result;
  if (context.timed) {
    verifyLife(raw.upstreamLife, raw.participants.upstream, { at: Date.parse(c.containerStartedAt) });
    assert.ok(Date.parse(raw.upstreamLife.startedAt) >= Date.parse(context.runStartedAt), "cold upstream predates suite");
  }
  assert.equal(c.status, 200); assert.equal(c.type, "application/json", "cold response must be JSON");
  assert.equal(c.path, route(expected), "cold probe must target the native JSON payload");
  const elapsed = Date.parse(c.first200At) - Date.parse(c.containerStartedAt);
  assert.ok(Number.isFinite(elapsed) && elapsed >= 0 && elapsed <= options.startupTimeout * 1000);
  assert.equal(c.first200MsFromContainerStart, elapsed);
  assert.equal(c.measuredBeforeReadinessOrWarmup, true);
  for (const key of ["attempts", "bytes"]) assert.ok(Number.isSafeInteger(c[key]) && c[key] > 0, `invalid cold ${key}`);
  if (context.workers) {
    // Each worker's receipt at both boundaries: the same processes and epoch, no reset between.
    const { before, after } = raw.upstreamControl ?? {};
    assert.ok(before && after, "cold upstream worker receipts missing");
    for (const [control, reads] of [[before, raw.upstreamReads?.before], [after, raw.upstreamReads?.after]]) {
      verifyWorkerReset(control);
      assert.ok(control.status === 200 && isDeepStrictEqual(control.requests, reads), "cold upstream worker reads or status differ");
    }
    joinWorkers({ control: before }, { control: after });
    // Every read the probe started finished with 200 on its worker. A read still pending at the
    // first boundary, from an earlier phase in the same epoch, may finish (with 200, the epoch's
    // status) or abort meanwhile; nothing else may finish.
    const total = (counts) => Object.values(counts).reduce((a, b) => a + b, 0);
    for (const [i, w] of after.workers.entries()) {
      const b = before.workers[i], pending = total(b.requests) - total(b.completed) - b.aborted;
      const started = total(w.requests) - total(b.requests), ended = total(w.completed) + w.aborted - total(b.completed) - b.aborted;
      const codes = new Set([...Object.keys(b.completed), ...Object.keys(w.completed)].filter((code) => code !== "200"));
      const other = [...codes].every((code) => w.completed[code] === b.completed[code]);
      const ok = (w.completed[200] ?? 0) - (b.completed[200] ?? 0);
      assert.ok(w.status === 200 && pending >= 0 && other && w.aborted >= b.aborted && ok >= started
        && ended <= started + pending, "cold upstream worker did not finish its reads with 200");
    }
  }
  const reads = upstreamReadDelta(raw.upstreamReads);
  if (expected.source === "fixture") assert.equal(reads, 0, "fixture cold probe must perform zero upstream reads");
  else assert.ok(reads >= 1 && reads <= c.attempts, "cold API reads must correspond to probe attempts");
  assert.ok(Number.isFinite(c.successfulRequestMs) && c.successfulRequestMs >= 0);
  return c;
}

export function verifyRun(run, expected, options, load, tools, context) {
  assert.deepEqual(run.identity, expected, "wrong timing identity");
  assert.equal(run.complete, true, "timing run incomplete"); assert.equal(run.failed, undefined, "timing run failed");
  assert.deepEqual(Object.keys(run.phases ?? {}).sort(), [...phases].sort(), "missing/extra timing phases");
  assert.deepEqual(verifyCold(load(run.cold.raw), expected, options, context), run.cold.result, "cold summary differs from raw evidence");
  for (const phase of ["warmup", ...phases]) {
    const saved = phase === "warmup" ? run.warmup : run.phases[phase];
    assert.ok(saved, "missing timing phase");
    const raw = load(saved.raw);
    assert.deepEqual(raw.config, loadConfig(options, phase));
    assert.deepEqual(deriveLoad(raw, expected, phase, options, tools, context), saved.metrics, `${phase} metrics differ from raw evidence`);
  }
  return true;
}
export function verifyAggregates(saved, runs, asked) {
  assert.deepEqual(Object.keys(saved ?? {}).sort(), [...phases].sort(), "missing/extra aggregates");
  for (const phase of phases) {
    const derived = { ...aggregate(runs.filter((r) => r.phases?.[phase]?.metrics).map((r) => r.phases[phase].metrics)), asked };
    assert.ok(isDeepStrictEqual(saved[phase], derived), `${phase} aggregate differs from individual runs/requested passes`);
  }
}

export function readTimedPhase(saved, phase, load) {
  const same = (a, b, message) => assert.ok(isDeepStrictEqual(a, b), message);
  const raw = load(saved.raw);
  same(Object.keys(raw.files ?? {}).sort(), ["clock", "stderr", ...(phase === "fixed" ? [] : ["stdout"]), "summary"], "raw auxiliary byte references missing");
  for (const [name, field] of [["stderr", "logs"], ["summary", "k6"], ["clock", "clock"]]) {
    assert.equal(typeof load.bytes, "function", "bounded native byte replay required");
    const bytes = load.bytes(raw.files[name], name === "stderr" ? captureLimits.stderrBytes : captureLimits.auxiliaryBytes);
    let value;
    try {
      const text = new TextDecoder("utf8", { fatal: true, ignoreBOM: true }).decode(bytes);
      value = name === "stderr" ? text : JSON.parse(text);
    } catch { throw new Error("invalid retained native auxiliary artifact"); }
    same(raw[field], value, "embedded native artifact differs from retained raw bytes");
  }
  if (phase !== "fixed") assert.equal(load.bytes(raw.files.stdout, captureLimits.auxiliaryBytes).length, 0, "closed native stdout not empty");
  return { raw, stream: phase === "fixed" ? load.stream?.(raw.eventStream) : undefined };
}

// The same pair serves every case of a payload. Cold reads can advance counts
// between cases; fixture cases do not start a new CPU observation.
export function joinWorkers(previous, next) {
  if (!previous) return;
  const a = previous.control, b = next.control;
  assert.ok(a.epoch === b.epoch && isDeepStrictEqual(a.coordinator, b.coordinator), "upstream coordinator changed");
  for (const [i, worker] of b.workers.entries()) {
    assert.ok(isDeepStrictEqual(worker.identity, a.workers[i].identity), "upstream worker changed between cases");
    upstreamReadDelta({ before: a.workers[i].requests, after: worker.requests });
  }
  if (previous.samples && next.samples) for (const [i, row] of next.samples.entries()) {
    const last = previous.samples[i];
    assert.ok(row.cpuUsec >= last.cpuUsec && BigInt(row.beginNs) >= BigInt(last.endNs),
      "upstream process counters reset or windows overlap");
  }
}

export function replayTimedRun(run, expected, options, load, tools, context, { prefix = false, collectMetricMismatch = false } = {}) {
  const same = (a, b, message) => assert.ok(isDeepStrictEqual(a, b), message);
  same(run.identity, expected, "wrong v2 timing identity");
  if (!prefix) {
    assert.equal(run.complete, true, "v2 timing run incomplete"); assert.equal(run.failed, undefined, "v2 runner failure");
    same(Object.keys(run.phases ?? {}).sort(), [...phases].sort(), "missing/extra v2 timing phases");
  }
  const cold = load(run.cold.raw);
  same(verifyCold(cold, expected, options, context), run.cold.result, "v2 cold differs from raw");
  const observations = {}, loadIds = new Set(), previousCounters = {}; let priorTailUnobserved = false;
  let timedUpstreamLife, metricMismatch, firstWorkers, lastWorkers;
  const coldWorkers = context.workers ? { control: cold.upstreamControl.after } : undefined;
  let previousReads = cold.upstreamReads.after, previousEnd = Date.parse(cold.result.first200At), appId = cold.runtime.containerId;
  for (const phase of ["warmup", ...phases]) {
    const saved = phase === "warmup" ? run.warmup : run.phases?.[phase];
    // A prefix replay keeps the joined phases before the first one the runner did not
    // finish (no metrics) or that fails replay. It never stands in for the full run's
    // teardown/window joins, so its run stays incomplete.
    if (prefix && !saved?.metrics) break;
    try {
      assert.ok(saved, "missing v2 phase"); const { raw, stream } = readTimedPhase(saved, phase, load);
      assert.equal(raw.before?.runtime?.containerId, appId, "app replaced between cold/load phases");
      assert.equal(raw.before?.liveness?.app?.startedAt, cold.result.containerStartedAt, "app restarted after cold probe");
      same(raw.before?.liveness?.upstream, cold.upstreamLife, "upstream replaced/restarted between cold/load phases");
      assert.ok(!loadIds.has(raw.before?.participants?.load?.containerId), "load container reused across phases");
      loadIds.add(raw.before?.participants?.load?.containerId);
      same(raw.upstreamReads?.before, previousReads, "cross-phase upstream reads/contamination");
      if (lastWorkers) same(raw.before.upstreamControl, lastWorkers.control, "upstream workers changed between phases");
      assert.ok(raw.before.at >= previousEnd, "overlapping/out-of-order phases");
      const derived = deriveProductionPhase(raw, expected, phase, options, tools, context, { stream, priorTailUnobserved });
      if (context.workers) {
        const boundary = (control, index) => ({ control,
          samples: expected.source === "api" ? raw.processes.map(p => p.samples.at(index)) : undefined });
        const before = boundary(raw.before.upstreamControl, 0);
        firstWorkers ??= before;
        joinWorkers(lastWorkers ?? coldWorkers, before);
        lastWorkers = boundary(raw.settledControl, -1);
      }
      timedUpstreamLife = raw.after.liveness.upstream;
      if (!isDeepStrictEqual(saved.metrics, derived)) {
        const message = `${phase} saved metrics differ from independent raw replay`;
        if (!collectMetricMismatch) assert.fail(message);
        metricMismatch ??= message;
      }
      for (const [role, counter] of Object.entries(raw.counters)) {
        if (previousCounters[role] !== undefined) assert.ok(counter.before >= previousCounters[role], "CPU counters reset between phases");
        previousCounters[role] = counter.after;
      }
      if (phase !== "warmup") observations[phase] = derived;
      previousReads = raw.upstreamReads.after; previousEnd = raw.settledAt;
      priorTailUnobserved ||= derived.counts.timeout > 0;
    } catch (error) { if (prefix) break; throw error; }
  }
  if (prefix) return { pass: run.pass, phases: observations, window: null };
  const tail = load(run.tail);
  same(tail.before, previousReads, "post-phase upstream tail reads"); same(tail.after, tail.before, "upstream reads during app teardown");
  assert.ok(Number.isSafeInteger(tail.beforeStopAt) && tail.beforeStopAt >= previousEnd
    && Number.isSafeInteger(tail.afterStopAt) && tail.afterStopAt >= tail.beforeStopAt, "missing/invalid app cleanup read window");
  assert.ok(tail.afterStopAt <= Date.parse(context.runFinishedAt), "teardown outside terminal run clock");
  return { pass: run.pass, phases: observations, metricMismatch, window: { appId, startedAt: Date.parse(cold.result.containerStartedAt), finishedAt: tail.afterStopAt,
    firstWorkers, lastWorkers, upstreamLife: timedUpstreamLife, readsBefore: cold.upstreamReads.before, readsAfter: tail.after } };
}
