import assert from "node:assert/strict";
import { expectedOutcome, oracle } from "./capture.mjs";
import { loadPaths } from "./load-capture.mjs";
import { summarizeSamples } from "../catalog/stats.mjs";
import { coveredSamples } from "./resources.mjs";
import { reconcileLedger, upstreamManifest, upstreamPhase } from "./upstream-ledger.mjs";

export const calibrationPolicy = Object.freeze({ minimumSteadyCycles: 3, maximumDrainFraction: 0.25,
  maximumGeneratorCpuFraction: 0.7, maximumUpstreamCpuFraction: 0.7, maximumEventLoopLagP99Ms: 20 });

// cpuSettings has already validated disjoint ranges. A narrower cpuset is also a
// real CPU ceiling; the nominal quota alone must not manufacture spare headroom.
export function observedCpuCeiling({ quota, cpuset }) {
  assert.ok(Number.isFinite(quota) && quota > 0);
  if (cpuset === null) return quota;
  const count = cpuset.split(",").reduce((total, range) => {
    const [first, last = first] = range.split("-").map(Number);
    assert.ok(Number.isSafeInteger(first) && Number.isSafeInteger(last) && first >= 0 && last >= first);
    return total + last - first + 1;
  }, 0);
  return Math.min(quota, count);
}
const percentile = (values, p) => {
  const sorted = values.toSorted((a, b) => a - b);
  return sorted.length ? sorted[Math.max(0, Math.ceil(sorted.length * p) - 1)] : null;
};
const latency = (rows, key) => ({ samples: rows.length, p50Ms: percentile(rows.map((r) => r[key]), 0.5),
  p95Ms: percentile(rows.map((r) => r[key]), 0.95), p99Ms: percentile(rows.map((r) => r[key]), 0.99) });

export function deriveWindow({ window, captures, warmups, plan, records, source, counters, samples, quotas, stage, finalUpstreamLedger, startupObservation, admission, observeFindings = false }) {
  assert.equal(window.schema, "mixed-native-window/v1"); assert.equal(window.source, source);
  assert.equal(window.complete, true, "native window incomplete"); assert.equal(window.failure, null);
  assert.ok((observeFindings || window.warmup?.passed) && window.warmup?.cycles > 0, "native warmup missing/failed");
  assert.ok(Array.isArray(window.orphans) && (observeFindings || window.orphans.length === 0), "unattributed native upstream work");
  const selected = loadPaths(plan, source), cycles = window.cycles;
  assert.equal(warmups?.length, window.warmup.cycles, "actual warmup captures missing");
  let functionalPassed = warmups.every(({ capture }) => oracle(plan, capture, records).valid
    && selected.every((r) => capture.results[r.index].outcome === expectedOutcome(r)));
  if (observeFindings) assert.equal(window.warmup.passed, functionalPassed);
  else assert.ok(functionalPassed, "native warmup oracle failed");
  assert.ok(cycles.length > 0 && cycles.length === captures.length);
  assert.ok(Number.isFinite(window.elapsedMs) && window.elapsedMs >= window.seconds * 1000);
  // Each phase has one monotonic epoch. The native worker awaits every complete
  // cycle, and loadCycle awaits each client's preceding request within a cycle.
  for (const [list, elapsed] of [[warmups, window.warmup.elapsedMs], [captures, window.elapsedMs]]) {
    assert.ok(Number.isFinite(elapsed) && elapsed >= 0, "invalid phase lifetime");
    let previousCycleEnd = 0;
    for (const capture of list) {
      const ops = new Map(capture.observations.map((o) => [o.row.request.id, o.operation]));
      const clients = new Map(); let cycleEnd = previousCycleEnd;
      for (const request of selected) {
        const op = ops.get(request.id); assert.ok(op, "operation clock receipt missing");
        assert.ok(op.startedMs >= previousCycleEnd && op.finishedMs <= elapsed, "serial cycle clocks overlap or escape their phase");
        assert.ok(op.startedMs >= (clients.get(request.client) ?? 0), "client requests overlap or reverse native order");
        clients.set(request.client, op.finishedMs); cycleEnd = Math.max(cycleEnd, op.finishedMs);
      }
      previousCycleEnd = cycleEnd;
    }
  }
  const phases = [...warmups.map((c, i) => upstreamPhase("warmup", i, c.capture, source)),
    ...captures.map((c, i) => upstreamPhase("cycle", i, c.capture, source))];
  const reconciled = reconcileLedger(finalUpstreamLedger, upstreamManifest(plan, source, startupObservation, phases));
  assert.ok((observeFindings || reconciled.valid) && finalUpstreamLedger.sealed === true && finalUpstreamLedger.sealedUnixMs >= window.finishedUnixMs,
    "final upstream ledger differs from saved operations or contains late work");
  assert.ok(Number.isSafeInteger(admission?.baselineUnixMs) && admission.baselineUnixMs <= window.startedUnixMs,
    "CPU baseline must precede the measured window");
  assert.ok(Number.isSafeInteger(admission.nativePausedUnixMs) && Number.isSafeInteger(admission.settleMs) && admission.settleMs > 0
    && admission.nativePausedUnixMs >= finalUpstreamLedger.sealedUnixMs
    && finalUpstreamLedger.snapshotUnixMs >= admission.nativePausedUnixMs + admission.settleMs,
  "final upstream ledger must follow native producer cutoff and settlement");
  const operations = [];
  let usefulCompletions = 0;
  for (const [index, cycle] of cycles.entries()) {
    assert.equal(cycle.cycle, index);
    if (!observeFindings) assert.equal(cycle.passed, true);
    const checked = oracle(plan, captures[index].capture, records);
    usefulCompletions = checked.valid && usefulCompletions !== null
      ? usefulCompletions + Object.values(checked.result.categories).reduce((n, category) => n + category.usefulCompletions, 0) : null;
    if (observeFindings) {
      assert.deepEqual(cycle.oracle, checked);
      const passed = checked.valid && selected.every((r) => captures[index].capture.results[r.index].outcome === expectedOutcome(r));
      assert.equal(cycle.passed, passed);
      functionalPassed &&= passed;
    } else assert.equal(checked.valid, true, "loaded native evidence must pass the unchanged oracle");
    assert.equal(cycle.operations.length, selected.length);
    assert.deepEqual(new Set(cycle.operations.map((r) => r.requestId)), new Set(selected.map((r) => r.id)), "loaded request mix changed");
    for (const row of cycle.operations) {
      const request = selected.find((r) => r.id === row.requestId), actual = captures[index].capture.results[request.index];
      assert.equal(row.passed, checked.valid && actual.outcome === expectedOutcome(request));
      assert.ok(row.outcome === actual.outcome && row.status === actual.status);
      const observed = captures[index].observations?.find((r) => r.row.request.id === row.requestId);
      assert.ok(observed && !observed.incomplete, "raw native operation observation missing");
      assert.deepEqual(observed.row, actual, "normalized capture differs from actual native observation");
      assert.deepEqual({ ...observed.operation, passed: row.passed }, row, "window timing differs from the actual operation receipt");
      const primary = observed.evidence.stages.find((s) => s.stage === "primary");
      assert.equal(primary?.elapsedMs ?? null, row.primaryMs, "latency differs from actual native receipt");
      assert.deepEqual([row.category, row.locale, row.variant, row.client], [request.category, request.locale, request.variant, request.client]);
      assert.ok([row.startedMs, row.finishedMs, row.journeyMs].every((v) => Number.isFinite(v) && v >= 0));
      assert.ok(row.finishedMs <= window.elapsedMs && Math.abs(row.finishedMs - row.startedMs - row.journeyMs) < 0.01);
      if (observeFindings && !primary && ["not-run", "dropped", "unsupported"].includes(actual.outcome)) {
        assert.equal(row.primaryStartedMs, null);
      } else {
        assert.ok([row.primaryStartedMs, row.primaryMs].every((v) => Number.isFinite(v) && v >= 0));
        assert.ok(row.primaryStartedMs >= row.startedMs && row.finishedMs >= row.primaryStartedMs && row.primaryMs <= row.journeyMs);
      }
      assert.ok(Number.isSafeInteger(row.nativeHttpResponses) && row.nativeHttpResponses >= (row.status > 0 ? 1 : 0));
      operations.push(row);
    }
  }
  const attempts = operations.filter((row) => row.primaryMs !== null);
  assert.ok(attempts.length > 0, "no native primary timing");
  const resources = {};
  for (const role of ["app", "upstream", "load"]) {
    const c = counters[role];
    assert.ok(c && [c.before, c.after].every(Number.isSafeInteger) && c.before >= 0 && c.after >= c.before, "missing/backwards cgroup CPU counter");
    const coverage = coveredSamples(samples[role], window), observed = coverage.selected;
    // The shared sampler timestamps receipt, so a buffered chunk can contain several
    // real Docker samples at one clock tick. Keep them, but never invent spacing.
    assert.ok(observed?.length >= 2 && observed.at(-1).t > observed[0].t
      && observed.every((s, i) => Number.isFinite(s.t) && (!i || s.t >= observed[i - 1].t)), "missing/unordered resource samples");
    const summary = summarizeSamples(observed), cpuUsec = c.after - c.before;
    assert.ok(Number.isFinite(quotas[role]) && quotas[role] > 0);
    resources[role] = { ...summary, cpuUsec, cpuCeilingCores: quotas[role], sampleReceiptSpanMs: observed.at(-1).t - observed[0].t,
      sampleReceiptCollisions: observed.filter((s, i) => i && s.t === observed[i - 1].t).length,
      sampleLeadingGapMs: coverage.leadingMs, sampleTrailingGapMs: coverage.trailingMs, maximumSampleGapMs: coverage.maximumGapMs,
      cpuPctOfQuota: 100 * cpuUsec / (window.elapsedMs * 1000 * quotas[role]),
      cpuUsecPerPrimaryOperation: cpuUsec / attempts.length };
  }
  assert.ok(resources.app.cpuUsec > 0, "native app CPU was not observed");
  assert.ok(Number.isFinite(window.eventLoopLagP99Ms) && window.eventLoopLagP99Ms >= 0);
  const headroom = resources.load.cpuPctOfQuota < 100 * calibrationPolicy.maximumGeneratorCpuFraction
    && resources.upstream.cpuPctOfQuota < 100 * calibrationPolicy.maximumUpstreamCpuFraction
    && window.eventLoopLagP99Ms <= calibrationPolicy.maximumEventLoopLagP99Ms;
  const drainFraction = (window.elapsedMs - window.seconds * 1000) / (window.seconds * 1000);
  const upstreamReconciled = reconciled.valid && window.orphans.length === 0 && (!observeFindings || window.upstreamReconciliation?.valid === true);
  const evidenceComplete = !observeFindings || [...warmups, ...captures].every(({ observations }) => observations?.length === selected.length
    && observations.every((o) => !o.incomplete && o.evidence.gaps?.length === 0));
  const eligible = evidenceComplete && functionalPassed && upstreamReconciled && headroom
    && (stage !== "steady" || cycles.length >= calibrationPolicy.minimumSteadyCycles && drainFraction <= calibrationPolicy.maximumDrainFraction);
  const byKind = {};
  for (const row of operations) (byKind[`${row.category}/${row.locale ?? "neutral"}/${row.variant ?? "default"}`] ??= []).push(row);
  return { schema: "mixed-native-metrics/v1", stage, eligible, headroom, cycles: cycles.length,
    plannedWindowSeconds: window.seconds, actualObservationSeconds: window.elapsedMs / 1000, drainFraction,
    ...(observeFindings ? { functionalPassed, upstreamReconciled, evidenceComplete, plannedOperations: operations.length } : {}),
    primaryAttempts: attempts.length, nativeHttpResponses: operations.reduce((n, r) => n + r.nativeHttpResponses, 0),
    achievedPrimaryOperationsPerSecond: attempts.length / (window.elapsedMs / 1000),
    usefulCompletionsPerSecond: observeFindings ? (usefulCompletions === null ? null : usefulCompletions / (window.elapsedMs / 1000))
      : operations.filter((r) => ["completed", "rejected"].includes(r.outcome)).length / (window.elapsedMs / 1000),
    primaryHttpLatency: latency(attempts, "primaryMs"), journeyLatency: latency(operations, "journeyMs"), resources,
    eventLoopLagP99Ms: window.eventLoopLagP99Ms,
    byKind: Object.fromEntries(Object.entries(byKind).map(([kind, rows]) => [kind, { attempts: rows.filter((r) => r.primaryMs !== null).length,
      primaryHttpLatency: latency(rows.filter((r) => r.primaryMs !== null), "primaryMs"), journeyLatency: latency(rows, "journeyMs") }])),
    interpretation: "Observed closed-loop native operations, including preparation/readback and exact complete-cycle mix; not saturation or capacity. CPU counters include small host orchestration/idle boundaries." };
}
