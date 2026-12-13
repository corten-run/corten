// Production evidence joins. Load classification alone never attributes an app failure.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { appUpstreamSocketPolicy, delayedUpstreamAtBound, loadConfig, scheduledProducerSchema, sha256, summarizeResourceWindow,
  upstreamCpuBoundPct, upstreamReadDelta, upstreamTickMaxMs, verifyParticipants, verifyRuntime, workerSnapshot } from "./contract.mjs";
import { deriveTimedObservation } from "./timed-outcomes.mjs";
import { streamLimits, timestampNs } from "./fixed-stream.mjs";
import { replayScheduledLoadResources } from "./load-resource-proof.mjs";

const same = (a, b, message) => assert.ok(isDeepStrictEqual(a, b), message);
const count = (n) => Number.isSafeInteger(n) && n >= 0;
const unsetDockerClock = (value) => typeof value === "string" && /^0001-01-01T00:00:00(?:\.0{1,9})?Z$/.test(value);
export const captureLimits = Object.freeze({ ...streamLimits, stderrBytes: 4 * 2 ** 20, auxiliaryBytes: 2 * 2 ** 20 });
export const producerSources = Object.freeze(["load.js", "load-outcome.js", "timed-load.js", "fixed-prototype-load.js", "upstream-observer.mjs"]);
export const legacyProducerSchema = "json-api-producer/v2";
const scheduledSources = Object.freeze([...producerSources, "run.mjs", "phase.mjs", "process.mjs", "load-resource-capture.mjs", "load-resource-proof.mjs"]);
const markedSources = ["contract.mjs", "upstream.mjs", "check.mjs", "../catalog/upstream-workers.mjs"];
// Exact previously readable scheduled source hashes (including r164). The old
// receipt did not carry contract.mjs, so strict replay checks its pinned blob
// directly rather than requiring a new field in historical evidence.
const beforeAppSocketPolicy = {
  "run.mjs": "51666369108b3e4db5c1d8e155ed0444334c25b9ecc297ffbfea194e6de7aca8",
  "phase.mjs": "3cb7f04e8aede863040db6940c5f94df98149aaa673d2a1b113fc0644cd9ef78",
  "contract.mjs": "76027a3624cb3db7ea9fcac1537b0338686ac293b87b8e4248dc37f1dc9b2ab4",
  "load-resource-capture.mjs": "fd8a50fc8665b0d234c43d86607d0c403cd0fe156c007aaeb05c90c4f7dd0f30",
  "load-resource-proof.mjs": "3f82c686d5343d8dab64148eed57155dd4388489d8cc4ce10625f5600db1fa70",
};
function producerSourceNames(schema, marked) {
  if (schema === scheduledProducerSchema) return marked ? [...scheduledSources, ...markedSources] : scheduledSources;
  assert.ok(schema === legacyProducerSchema, "unknown timed producer schema");
  return producerSources;
}
export function producerProvenance(schema = legacyProducerSchema) {
  const marked = schema === scheduledProducerSchema, names = producerSourceNames(schema, marked);
  return { schema, fixedOutput: "full-stock-json-stdout", changedGeneratorIO: true, gzip: false,
    ...(marked ? { appUpstreamSockets: appUpstreamSocketPolicy } : {}),
    limits: captureLimits, sources: Object.fromEntries(names.map((name) => [name, sha256(readFileSync(new URL(name, import.meta.url)))])) };
}
export function verifyProducer(value) {
  const expected = producerProvenance(value?.schema ?? null);
  if (expected.schema === scheduledProducerSchema && !Object.hasOwn(value, "appUpstreamSockets")
      && value.sources?.["run.mjs"] === beforeAppSocketPolicy["run.mjs"]) {
    delete expected.appUpstreamSockets;
    for (const name of markedSources) delete expected.sources[name];
    for (const name of ["run.mjs", "phase.mjs", "load-resource-capture.mjs", "load-resource-proof.mjs"])
      expected.sources[name] = beforeAppSocketPolicy[name];
  }
  same(value, expected, "timed producer source/I/O/caps differ from verifier");
}

export function verifyProducerSources(producer, measuredDigest, source) {
  const scheduled = producer?.schema === scheduledProducerSchema;
  const marked = producer != null && Object.hasOwn(producer, "appUpstreamSockets");
  assert.ok(!marked || scheduled && producer.appUpstreamSockets === appUpstreamSocketPolicy, "JSON app socket policy differs");
  const names = producerSourceNames(producer?.schema, marked);
  same(Object.keys(producer.sources ?? {}).sort(), [...names].sort(), "JSON producer inventory differs");
  const check = (name, digest) => {
    assert.ok(typeof digest === "string" && /^[a-f0-9]{64}$/.test(digest), `invalid JSON producer digest: ${name}`);
    assert.ok(digest === measuredDigest(name), `JSON producer differs from ${source} commit: ${name}`);
  };
  for (const name of names) check(name, producer.sources[name]);
  if (scheduled && !marked) {
    assert.ok(producer.sources["run.mjs"] === beforeAppSocketPolicy["run.mjs"], "JSON unmarked scheduled runner differs from predecessor");
    check("contract.mjs", beforeAppSocketPolicy["contract.mjs"]);
  }
}

export function verifyLife(state, receipt, { before, load, code, at }) {
  assert.ok(typeof state?.startedAt === "string" && Number.isFinite(Date.parse(state.startedAt)), "participant start clock missing");
  const created = load && before;
  same(state, { containerId: receipt.containerId, startedAt: state.startedAt,
    finishedAt: state.finishedAt, status: created ? "created" : load ? "exited" : "running", running: !load,
    oomKilled: false, dead: false, paused: false, restarting: false, restartCount: 0, exitCode: load && !before ? code : 0, error: "" },
  "timed participant exited/restarted/OOM/error state");
  if (created) assert.ok(unsetDockerClock(state.startedAt), "created load start clock must be unset");
  else assert.ok(Date.parse(state.startedAt) <= at, "participant starts after observation");
  if (load && !before) assert.ok(typeof state.finishedAt === "string" && Number.isFinite(Date.parse(state.finishedAt)) && Date.parse(state.finishedAt) >= Date.parse(state.startedAt)
    && Date.parse(state.finishedAt) <= at, "load finish clock invalid");
  else assert.ok(unsetDockerClock(state.finishedAt), "created or running participant finish clock must be unset");
}

export function life(info) {
  return { containerId: info.Id, startedAt: info.State.StartedAt, finishedAt: info.State.FinishedAt,
    status: info.State.Status, running: info.State.Running, oomKilled: info.State.OOMKilled, dead: info.State.Dead,
    paused: info.State.Paused, restarting: info.State.Restarting, restartCount: info.RestartCount, exitCode: info.State.ExitCode, error: info.State.Error };
}

export function successfulUpstream(snapshot, requests) {
  // No pending read may lend its completion to an unfinished read in the window.
  const started = upstreamReadDelta({ before: {}, after: requests });
  return snapshot?.status === 200 && snapshot.aborted === 0 && isDeepStrictEqual(snapshot.completed, started ? { 200: started } : {});
}

export function verifyWorkerReset(first) {
  const identities = workerIdentities(first);
  assert.ok(count(first.epoch) && first.configuration === sha256(JSON.stringify({ status: 200, override: null })), "upstream not reset");
  return identities;
}

// The three native processes a control snapshot names, with their sums checked against
// each worker's own receipt.
export function workerIdentities(control) {
  workerSnapshot(control);
  const identities = [control.coordinator, ...control.workers.map(w => w.identity)];
  assert.equal(new Set(identities.map(id => id.pid)).size, 3, "duplicate upstream process");
  for (const id of identities) {
    assert.ok(id.native === true && count(id.pid) && id.pid > 0 && /^[1-9]\d*$/.test(id.start)
      && /^[a-f0-9-]{36}$/.test(id.boot) && id.boot === control.coordinator.boot
      && /^0::\//.test(id.cgroup) && id.cgroup === control.coordinator.cgroup, "invalid upstream process identity");
  }
  assert.ok(count(control.epoch), "invalid upstream epoch");
  return identities;
}

// Replay the frozen control snapshots, not just the coordinator's totals. No resets
// between phase bookends, and a completion on one worker cannot cover another.
function verifyWorkerControls(raw) {
  const first = raw.before.upstreamControl, identities = verifyWorkerReset(first);
  let complete = true;
  for (const [control, reads, responses] of [[first, raw.upstreamReads.before, raw.before.upstreamResponses],
    [raw.after.upstreamControl, raw.upstreamReads.after, raw.after.upstreamResponses],
    [raw.settledControl, raw.upstreamReads.settled, raw.settledResponses]]) {
    const snapshot = workerSnapshot(control);
    same(snapshot.upstreamReads, reads, "upstream worker reads differ");
    same(snapshot.upstreamResponses, responses, "upstream worker finishes differ");
    same([control.coordinator, ...control.workers.map(w => w.identity)], identities, "upstream worker changed");
    assert.ok(control.epoch === first.epoch && control.configuration === first.configuration, "upstream reset during phase");
    for (const [i, w] of control.workers.entries()) {
      upstreamReadDelta({ before: first.workers[i].requests, after: w.requests });
      if (!successfulUpstream(w, w.requests)) complete = false;
    }
  }
  same(raw.after.upstreamControl.workers.map(w => w.requests), raw.settledControl.workers.map(w => w.requests), "worker reads continued");
  return { identities, complete };
}

function processPeaks(raw, identities, start, end) {
  const { processes, clock: { k6DurationMs: duration } } = raw;
  assert.equal(processes?.length, 3, "missing upstream CPU observations");
  return processes.map(({ identity, samples }, i) => {
    same(identity, identities[i], "upstream CPU identity differs");
    // Only the last interval can include a merged short tail. It must start
    // after load, so no completed in-load sample can disappear into idle time.
    assert.ok(Array.isArray(samples) && samples.length >= 3 && samples.length <= 700
      && samples[0].wallMs >= raw.before.at && samples[0].wallMs <= start
      && samples.at(-3).wallMs > end && samples.at(-1).wallMs >= end + 1300 && samples.at(-1).wallMs <= raw.after.at,
      "upstream CPU window incomplete");
    const load = raw.after.liveness.load;
    const born = Date.parse(load.startedAt), exited = Date.parse(load.finishedAt);
    let peak = 0, prior, opening, closing;
    for (const row of samples) {
      assert.ok(count(row.cpuUsec) && count(row.wallMs) && typeof row.beginNs === "string" && typeof row.endNs === "string"
        && /^\d{1,20}$/.test(row.beginNs) && /^\d{1,20}$/.test(row.endNs), "invalid upstream process sample");
      const begin = BigInt(row.beginNs), elapsed = BigInt(row.endNs) - begin;
      assert.ok(elapsed >= 0n && elapsed <= 100000000n, "invalid upstream sample duration");
      // wallMs follows the CPU read. The previous tick must already be inside
      // the lifetime; exclude both boundary milliseconds of Docker's finer clock.
      if (prior?.wallMs > born && row.wallMs < exited) {
        opening ??= row;
        closing = row;
      }
      if (prior) {
        const ms = Number(begin - BigInt(prior.beginNs)) / 1e6, wall = row.wallMs - prior.wallMs;
        // A missing 500 ms tick must not average a busy interval with its neighbour.
        // Only the post-load terminal interval may include a merged short tail.
        const terminal = row === samples.at(-1);
        assert.ok(ms >= (terminal ? 200 : 450) && ms <= upstreamTickMaxMs + (terminal ? 250 : 0) && wall >= 0 && Math.abs(ms - wall) < 100
          && begin >= BigInt(prior.endNs) && row.cpuUsec >= prior.cpuUsec, "upstream CPU counter reversed or gap");
        // Shortest possible interval between the two bracketed CPU reads.
        const shortestMs = Number(begin - BigInt(prior.endNs)) / 1e6;
        peak = Math.max(peak, (row.cpuUsec - prior.cpuUsec) / (shortestMs * 10));
      }
      prior = row;
    }
    assert.ok(opening && closing.cpuUsec > opening.cpuUsec, "upstream process CPU counter did not advance during load");
    return { role: identity.role, peak, counted: (prior.cpuUsec - samples[0].cpuUsec) / (duration * 10) };
  });
}

export function deriveProductionPhase(raw, expected, phase, options, tools, context, { stream, priorTailUnobserved = false } = {}) {
  same(raw.captureErrors, [], "timed capture recorded apparatus errors");
  assert.equal(raw.priorTailUnobserved, priorTailUnobserved, "prior server-tail observation differs");
  const observed = deriveTimedObservation(raw, phase, options, { stream, source: expected.source });
  if (phase !== "fixed") assert.equal(raw.command.stdoutBytes, 0, "unexpected closed native stdout");
  same(raw.identity, expected, "wrong timed phase identity");
  same(raw.tools, { nodeImageId: tools.node.imageId, k6ImageId: tools.k6.imageId }, "timed tool identity differs");
  context = { ...context, timed: true, load: loadConfig(options, phase, expected.source) };
  const start = raw.command.clock.startedAt, end = raw.command.clock.finishedAt;
  assert.ok(start >= Date.parse(context.runStartedAt), "timed phase precedes run");
  if (context.runFinishedAt !== undefined) assert.ok(end <= Date.parse(context.runFinishedAt), "timed phase outside terminal run clock");
  for (const key of ["before", "after"]) {
    const snapshot = raw[key];
    assert.ok(count(snapshot?.at) && (key === "before" ? snapshot.at <= start : snapshot.at >= end), "timed resource bracket missing");
    verifyRuntime(snapshot.runtime, expected, context);
    verifyParticipants(snapshot, expected, context, ["upstream", "load"]);
    same(Object.keys(snapshot.liveness ?? {}).sort(), ["app", "load", "upstream"], "missing participant lifetime");
    for (const role of ["app", "upstream", "load"]) verifyLife(snapshot.liveness[role], role === "app" ? snapshot.runtime : snapshot.participants[role],
      { before: key === "before", load: role === "load", code: raw.command.exit.code, at: snapshot.at });
  }
  same(raw.before.runtime, raw.after.runtime, "app runtime changed during phase");
  same(raw.before.participants, raw.after.participants, "apparatus changed during phase");
  for (const role of ["app", "upstream"]) same(raw.before.liveness[role], raw.after.liveness[role], "participant lifetime changed during phase");
  const loadLife = raw.after.liveness.load;
  assert.ok(Date.parse(loadLife.startedAt) >= start && Date.parse(loadLife.finishedAt) <= end, "native load outside command clock");
  const born = timestampNs(loadLife.startedAt), exited = timestampNs(loadLife.finishedAt);
  assert.ok(exited - born >= BigInt(Math.round(raw.clock.k6DurationMs * 1e6)), "native load lifetime shorter than measured k6 duration");
  if (stream) assert.ok(born <= BigInt(stream.receipt.firstNs) && BigInt(stream.receipt.lastNs) <= exited,
    "fixed event outside native load lifetime");
  same(raw.upstreamReads?.before, raw.before.upstreamReads, "before read boundary differs");
  same(raw.upstreamReads?.after, raw.after.upstreamReads, "after read boundary differs");
  same(raw.upstreamReads?.settled, raw.upstreamReads?.after, "upstream reads continued after phase boundary");
  assert.ok(count(raw.settledAt) && raw.settledAt >= raw.after.at, "settled read observation clock missing");
  const roles = expected.source === "api" ? ["app", "upstream"] : ["app"];
  same(Object.keys(raw.counters ?? {}).sort(), [...roles].sort(), "counted CPU roles differ");
  for (const role of roles) {
    const c = raw.counters[role];
    assert.ok(count(c.before) && count(c.after) && c.after > c.before, "counted CPU window incomplete");
  }
  const scheduled = context.producerSchema === scheduledProducerSchema;
  same(Object.keys(raw.samples ?? {}).sort(), scheduled ? ["app", "upstream"] : ["app", "load", "upstream"], "all apparatus resource samples required");
  assert.ok(scheduled === Object.hasOwn(raw, "loadResources"), "load resource evidence differs from producer schema");
  // Do not let idle rows from Docker's attach/exit overhead count as evidence
  // of utilization during k6. Receipt timestamps have millisecond precision.
  const begin = Number((born + 999_999n) / 1_000_000n), finish = Number(exited / 1_000_000n);
  const stats = Object.fromEntries(Object.entries(raw.samples).map(([role, rows]) => [role, summarizeResourceWindow(rows, begin, finish)]));
  if (scheduled) stats.load = replayScheduledLoadResources(raw.loadResources, loadLife, {
    memoryBytes: raw.before.participants.load.memoryBytes, quota: expected.cpus.load.quota,
  });
  else assert.ok(stats.load.memMaxMiB * 2 ** 20 < raw.before.participants.load.memoryBytes, "load memory at budget");
  const reasons = [...observed.incompleteReasons];
  if (priorTailUnobserved) reasons.push("prior-phase-application-tail-unobserved");
  if (scheduled ? !stats.load.loadHasHeadroom : stats.load.cpuMaxPct >= expected.cpus.load.quota * 80)
    reasons.push("load-generator-with-added-stock-output-lacks-observed-headroom");
  const workers = context.workers && verifyWorkerControls(raw);
  if (expected.source === "api") {
    const cores = workers ? 2 : 1, kind = workers ? "two-worker" : "single-process";
    if (workers) {
      stats.upstream.processes = processPeaks(raw, workers.identities, start, end);
      if (stats.upstream.processes.some(p => p.peak >= upstreamCpuBoundPct || p.counted >= upstreamCpuBoundPct))
        reasons.push("upstream-process-lacks-observed-headroom");
    }
    if (stats.upstream.cpuMaxPct >= upstreamCpuBoundPct * cores
      || delayedUpstreamAtBound(raw.samples.upstream, finish, raw.after.at, upstreamCpuBoundPct * cores))
      reasons.push(`${kind}-upstream-lacks-observed-headroom`);
    if ((raw.counters.upstream.after - raw.counters.upstream.before) / (raw.clock.k6DurationMs * 10) >= upstreamCpuBoundPct * cores)
      reasons.push(`counted-${kind}-upstream-lacks-observed-headroom`);
  }
  const reads = upstreamReadDelta(raw.upstreamReads);
  if ((workers && !workers.complete) || !successfulUpstream(raw.before.upstreamResponses, raw.upstreamReads.before)
    || !successfulUpstream(raw.after.upstreamResponses, raw.upstreamReads.after)
    || !successfulUpstream(raw.settledResponses, raw.upstreamReads.settled))
    reasons.push("upstream-not-observed-completing-every-read-with-200");
  if (expected.source === "fixture") assert.equal(reads, 0, "fixture timing upstream reads must be zero");
  else if (!observed.failed) assert.equal(reads, observed.requests, "successful API requests require exactly one upstream read");
  else {
    // Count observed upstream reads without claiming a per-request retry proof.
    assert.ok(reads >= observed.counts.ok && reads <= observed.requests, "failed API reads outside observed request bounds");
    if (reads !== observed.requests) reasons.push("failed-API-request-without-observed-upstream-completion");
  }
  // A client timeout does not observe server handler completion. Subsequent phases
  // cannot borrow a silent interval as proof that server work has drained.
  if (observed.counts.timeout) reasons.push("client-timeout-lacks-application-request-completion-tail-observation");
  if (phase === "warmup") assert.equal(reasons.length, 0, "warmup apparatus/source observation incomplete");
  const cpuUsec = raw.counters.app.after - raw.counters.app.before;
  return { ...observed, ...stats.app, cpuUsec, perCpuSecond: observed.requests / (cpuUsec / 1e6),
    upstream: expected.source === "api" ? { ...stats.upstream, cpuUsec: raw.counters.upstream.after - raw.counters.upstream.before } : null,
    apparatus: { load: stats.load, upstream: stats.upstream }, upstreamReads: reads,
    observationComplete: reasons.length === 0, incompleteReasons: reasons,
    targetOutcome: reasons.length ? null : observed.loadOutcome, comparisonEligible: reasons.length || observed.failed ? null : true };
}
