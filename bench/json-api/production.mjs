// Production evidence joins. Load classification alone never attributes an app failure.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { appUpstreamSocketPolicy, delayedUpstreamAtBound, loadConfig, requireUpstreamWorkerCpus, scheduledProducer, scheduledProducerSchema, sha256, summarizeResourceWindow,
  upstreamCpuBoundPct, upstreamReadDelta, upstreamWorkerApparatus, upstreamWorkerProducerSchema, verifyParticipants, verifyRuntime } from "./contract.mjs";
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
// The v2 and v3 sources that json-api-producer/v4 changed, exactly as they were before it
// (50a0d96e37), so this checkout still verifies those producers' receipts.
const beforeUpstreamWorkers = {
  "upstream-observer.mjs": "422c9643858e4be202d2a355f680b9f531929e1e80efe462761cb23cba76bb37",
  "run.mjs": "c112b9df5ac00d1a618ebaea54ab15e835d90d8dccff9f6919e74df89e3a1725",
  "phase.mjs": "b402c70d7442b5cc46f6e876ea45ce37306c8078071d402b971bebd8b5ab7dbd",
  "contract.mjs": "5e09069b05b6de1ad21d17bd66d1b4a7852908867f1ac32107f3d87438fb57b4",
};
// v4 also names the pool's servers, which count, barrier and sample, by their repository paths.
const upstreamWorkerSources = Object.freeze(["upstream-workers.mjs", "bench/catalog/upstream-workers.mjs", "bench/catalog/upstream.mjs",
  "bench/marketplace/upstream.mjs"]);
// A bare name is a file in bench/json-api; a name with a slash is repository-relative.
export const producerSourcePath = (name) => name.includes("/") ? name : `bench/json-api/${name}`;
function producerSourceNames(schema, marked) {
  if (schema === upstreamWorkerProducerSchema) return [...scheduledSources, "contract.mjs", ...upstreamWorkerSources];
  if (schema === scheduledProducerSchema) return marked ? [...scheduledSources, "contract.mjs"] : scheduledSources;
  assert.ok(schema === legacyProducerSchema, "unknown timed producer schema");
  return producerSources;
}
export function producerProvenance(schema = legacyProducerSchema) {
  const marked = scheduledProducer(schema), names = producerSourceNames(schema, marked);
  return { schema, fixedOutput: "full-stock-json-stdout", changedGeneratorIO: true, gzip: false,
    ...(marked ? { appUpstreamSockets: appUpstreamSocketPolicy } : {}),
    ...(schema === upstreamWorkerProducerSchema ? { upstream: upstreamWorkerApparatus } : {}),
    limits: captureLimits, sources: Object.fromEntries(names.map((name) => [name,
      (schema !== upstreamWorkerProducerSchema && beforeUpstreamWorkers[name]) || sha256(readFileSync(new URL(`../../${producerSourcePath(name)}`, import.meta.url)))])) };
}
export function verifyProducer(value) {
  const expected = producerProvenance(value?.schema ?? null);
  if (expected.schema === scheduledProducerSchema && !Object.hasOwn(value, "appUpstreamSockets")
      && value.sources?.["run.mjs"] === beforeAppSocketPolicy["run.mjs"]) {
    delete expected.appUpstreamSockets;
    delete expected.sources["contract.mjs"];
    for (const name of ["run.mjs", "phase.mjs", "load-resource-capture.mjs", "load-resource-proof.mjs"])
      expected.sources[name] = beforeAppSocketPolicy[name];
  }
  same(value, expected, "timed producer source/I/O/caps differ from verifier");
}

export function verifyProducerSources(producer, measuredDigest, source) {
  const scheduled = producer?.schema === scheduledProducerSchema, workers = producer?.schema === upstreamWorkerProducerSchema;
  const marked = producer != null && Object.hasOwn(producer, "appUpstreamSockets");
  assert.ok(!marked || (scheduled || workers) && producer.appUpstreamSockets === appUpstreamSocketPolicy, "JSON app socket policy differs");
  assert.ok(!workers || marked, "JSON app socket policy missing");
  assert.ok(workers ? isDeepStrictEqual(producer.upstream, upstreamWorkerApparatus) : !Object.hasOwn(producer ?? {}, "upstream"),
    "JSON upstream worker apparatus differs");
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

const object = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
function addCounts(total, map) {
  assert.ok(object(map), "upstream worker counter missing");
  for (const [key, value] of Object.entries(map)) {
    assert.ok(count(value), "invalid upstream worker counter");
    total[key] = (total[key] ?? 0) + value; assert.ok(count(total[key]), "upstream worker counter overflow");
  }
  return total;
}
// A v4 control observation: the coordinator's frozen receipt from each fixed worker. The
// reads and finished responses the runner joins must be exactly the workers' sums.
export function verifyUpstreamWorkers(pool, reads, responses) {
  const a = upstreamWorkerApparatus;
  assert.ok(object(pool) && count(pool.epoch) && Array.isArray(pool.workers) && pool.workers.length === a.workers,
    "upstream worker receipts missing");
  const ids = [pool.coordinator, ...pool.workers.map((w) => w?.identity)];
  for (const [i, id] of ids.entries()) {
    assert.ok(object(id) && id.role === (i ? `worker-${i}` : "coordinator"), "upstream worker roles differ");
    assert.ok(Number.isSafeInteger(id.pid) && id.pid > 0 && id.native === true, "portable upstream worker identity is not native evidence");
    assert.ok(/^[1-9]\d*$/.test(id.start ?? "") && /^[a-f0-9-]{36}$/.test(id.boot ?? "") && /^0::\//.test(id.cgroup ?? ""),
      "upstream worker process identity incomplete");
    // Inside the container's namespaces this is "0::/" and small pids; it shows one boot and
    // one cgroup view, not which container. That binding is Docker's inspect of the upstream
    // participant and its unbroken lifetime, as for every participant.
    assert.ok(id.boot === ids[0].boot && id.cgroup === ids[0].cgroup, "upstream worker processes report different boots or cgroup views");
  }
  assert.equal(new Set(ids.map((id) => id.pid)).size, ids.length, "upstream worker identities overlap");
  const requests = {}, completed = {}, aborted = {};
  for (const w of pool.workers) {
    assert.ok(w.epoch === pool.epoch && w.status === responses?.status && /^[a-f0-9]{64}$/.test(w.configuration ?? "")
      && w.configuration === pool.workers[0].configuration, "upstream worker epoch/status/configuration acknowledgement differs");
    addCounts(requests, w.requests); addCounts(completed, w.responses?.completed); addCounts(aborted, { aborted: w.responses?.aborted });
  }
  same(requests, reads, "upstream reads differ from the sum of worker counters");
  same({ completed, aborted: aborted.aborted ?? 0 }, { completed: responses.completed, aborted: responses.aborted },
    "upstream finished responses differ from the sum of worker observers");
  return ids;
}
// Each process samples its own cumulative CPU; the peak is the busiest interval of
// the whole observation, which must cover the native load's lifetime.
export function upstreamProcessPeaks(observation, ids, start, end) {
  const a = upstreamWorkerApparatus, gap = BigInt(a.maxGapMs) * 1000000n;
  assert.ok(object(observation) && Array.isArray(observation.processes) && observation.processes.length === ids.length,
    "upstream process observations missing");
  const peaks = {};
  for (const [i, process] of observation.processes.entries()) {
    same(process?.identity, ids[i], "observed upstream process identity differs");
    const rows = process.samples;
    assert.ok(Array.isArray(rows) && rows.length >= 2 && rows.length <= 700, "upstream process samples incomplete");
    let peak = 0;
    for (const [n, row] of rows.entries()) {
      assert.ok(/^\d+$/.test(row?.beginNs ?? "") && /^\d+$/.test(row.endNs ?? "") && count(row.cpuUsec) && count(row.wallMs),
        "upstream process sample invalid");
      const begin = BigInt(row.beginNs);
      assert.ok(BigInt(row.endNs) >= begin && BigInt(row.endNs) - begin <= 100000000n, "upstream process sample read window invalid");
      if (!n) continue;
      const prior = rows[n - 1], delta = begin - BigInt(prior.beginNs);
      assert.ok(delta > 0n && delta <= gap && begin >= BigInt(prior.endNs), "upstream process monotonic sample gap");
      assert.ok(row.cpuUsec >= prior.cpuUsec && row.wallMs >= prior.wallMs && row.wallMs - prior.wallMs <= a.maxGapMs,
        "upstream process counter reversed or wall gap");
      assert.ok(Math.abs(row.wallMs - prior.wallMs - Number(delta) / 1e6) < 100, "upstream process clocks contradict");
      peak = Math.max(peak, (row.cpuUsec - prior.cpuUsec) / (Number(delta) / 1e9) / 10000);
    }
    assert.ok(rows[0].wallMs <= start && rows.at(-1).wallMs >= end
      && rows.some((r) => r.wallMs <= start && start - r.wallMs <= a.maxGapMs)
      && rows.some((r) => r.wallMs >= end && r.wallMs - end <= a.maxGapMs), "upstream process observation does not cover the load");
    peaks[ids[i].role] = peak;
  }
  return peaks;
}

export function deriveProductionPhase(raw, expected, phase, options, tools, context, { stream, priorTailUnobserved = false } = {}) {
  same(raw.captureErrors, [], "timed capture recorded apparatus errors");
  assert.equal(raw.priorTailUnobserved, priorTailUnobserved, "prior server-tail observation differs");
  const observed = deriveTimedObservation(raw, phase, options, { stream, source: expected.source });
  if (phase !== "fixed") assert.equal(raw.command.stdoutBytes, 0, "unexpected closed native stdout");
  same(raw.identity, expected, "wrong timed phase identity");
  // Two workers on fewer than two CPUs would stay below every bound while sharing one core.
  if (context.producerSchema === upstreamWorkerProducerSchema) requireUpstreamWorkerCpus(expected.cpus.api);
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
  const scheduled = scheduledProducer(context.producerSchema), pooled = context.producerSchema === upstreamWorkerProducerSchema;
  const api = expected.source === "api";
  let workerIds;
  if (pooled) {
    // One frozen receipt per worker at every boundary, the same processes throughout and no reset.
    workerIds = verifyUpstreamWorkers(raw.before.upstreamWorkers, raw.before.upstreamReads, raw.before.upstreamResponses);
    same(verifyUpstreamWorkers(raw.after.upstreamWorkers, raw.after.upstreamReads, raw.after.upstreamResponses), workerIds, "upstream workers changed during phase");
    same(verifyUpstreamWorkers(raw.settledWorkers, raw.upstreamReads.settled, raw.settledResponses), workerIds, "upstream workers changed after phase");
    assert.ok(raw.after.upstreamWorkers.epoch === raw.before.upstreamWorkers.epoch && raw.settledWorkers.epoch === raw.before.upstreamWorkers.epoch,
      "upstream control epoch changed during phase");
  } else assert.ok(![raw.before, raw.after].some((s) => Object.hasOwn(s, "upstreamWorkers")) && !Object.hasOwn(raw, "settledWorkers"),
    "upstream worker receipts differ from producer schema");
  assert.ok(Object.hasOwn(raw, "upstreamProcesses") === (pooled && api), "upstream process observation differs from producer schema");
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
  // The single-threaded upstream must have headroom below one core, not its two-core quota.
  if (scheduled ? !stats.load.loadHasHeadroom : stats.load.cpuMaxPct >= expected.cpus.load.quota * 80)
    reasons.push("load-generator-with-added-stock-output-lacks-observed-headroom");
  const processPeaks = pooled && api ? upstreamProcessPeaks(raw.upstreamProcesses, workerIds, begin, finish) : undefined;
  if (pooled) {
    // Each process below 80% of the one core its JavaScript can use, and the
    // container below 80% of its quota, sampled and counted. A busy worker is not
    // excused by an idle sibling.
    const bound = upstreamWorkerApparatus.containerPeakLimitPct;
    if (api && Object.values(processPeaks).some((peak) => peak >= upstreamWorkerApparatus.processPeakLimitPct))
      reasons.push("upstream-worker-lacks-observed-headroom");
    if (api && (stats.upstream.cpuMaxPct >= bound || delayedUpstreamAtBound(raw.samples.upstream, finish, raw.after.at, bound)))
      reasons.push("upstream-container-lacks-observed-headroom");
    if (api && (raw.counters.upstream.after - raw.counters.upstream.before) / (raw.clock.k6DurationMs * 10) >= bound)
      reasons.push("counted-upstream-container-lacks-observed-headroom");
  } else {
    if (expected.source === "api" && (stats.upstream.cpuMaxPct >= upstreamCpuBoundPct
      || delayedUpstreamAtBound(raw.samples.upstream, finish, raw.after.at)))
      reasons.push("single-process-upstream-lacks-observed-headroom");
    if (expected.source === "api" && (raw.counters.upstream.after - raw.counters.upstream.before) / (raw.clock.k6DurationMs * 10) >= upstreamCpuBoundPct)
      reasons.push("counted-single-process-upstream-lacks-observed-headroom");
  }
  const reads = upstreamReadDelta(raw.upstreamReads);
  if (!successfulUpstream(raw.before.upstreamResponses, raw.upstreamReads.before)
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
    upstream: expected.source === "api" ? { ...stats.upstream, cpuUsec: raw.counters.upstream.after - raw.counters.upstream.before,
      ...(processPeaks ? { processPeakPct: processPeaks } : {}) } : null,
    apparatus: { load: stats.load, upstream: stats.upstream }, upstreamReads: reads,
    observationComplete: reasons.length === 0, incompleteReasons: reasons,
    targetOutcome: reasons.length ? null : observed.loadOutcome, comparisonEligible: reasons.length || observed.failed ? null : true };
}
