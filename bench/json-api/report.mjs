// Read-only: strict reporting also checks the requested local Git object.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname } from "node:path";
import { pathToFileURL } from "node:url";
import { descriptor, identity, k6Image, nodeImage, payloads, phases, runtimeContext, scheduledProducerMarker, scheduledProducerSchema, schema, upstreamWorkerProducerMarker, upstreamWorkerProducerSchema, sha256, timingPlan, verifyImage, verifyImageExecution, verifyParticipants, verifyRuntime } from "./contract.mjs";
import { reader } from "./artifacts.mjs";
import { functionalVerifier, readTimedPhase, replayTimedRun, verifyFunctionalFailure, verifyFunctionalLiveness, verifyAggregates, verifyRun } from "./evidence.mjs";
import { spread } from "../fullstack/passes.mjs";
import { verifyK6Provenance } from "../load-tool.mjs";
import { isDeepStrictEqual } from "node:util";
import { timedSummarySchema, timedCaseProjection } from "./timed-outcomes.mjs";
import { deriveProductionPhase, legacyProducerSchema, producerSourcePath, verifyProducer, verifyProducerSources } from "./production.mjs";
import { describePlacement, recordedPlacement } from "./placement.mjs";

const appAttributionReasons = new Set([
  "failed-API-request-without-observed-upstream-completion",
  "client-timeout-lacks-application-request-completion-tail-observation",
  "prior-phase-application-tail-unobserved",
]);

function gitAtMeasuredCheckout(repo, args, options) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^GIT_/i.test(key)));
  return spawnSync("git", ["--no-replace-objects", "-C", repo, ...args], {
    env: { ...env, GIT_NO_LAZY_FETCH: "1", GIT_OPTIONAL_LOCKS: "0" }, windowsHide: true, timeout: 5000,
    stdio: ["ignore", "pipe", "ignore"], ...options,
  });
}
function requireMeasuredCommit(commit) {
  assert.ok(typeof commit === "string" && /^[a-f0-9]{40}$/.test(commit), "full measured commit required for strict reporting");
}
export function producerPolicyAtCommit(commit, repo = process.cwd()) {
  requireMeasuredCommit(commit);
  const committed = (marker, label) => {
    const result = gitAtMeasuredCheckout(repo, ["ls-tree", "--full-tree", "-z", `${commit}^{commit}`, "--", marker],
      { encoding: "utf8", maxBuffer: 16 * 1024 });
    assert.ok(result.status === 0 && !result.error, "cannot read strict JSON producer policy at measured commit");
    if (!result.stdout) return false;
    assert.ok(/^100(?:644|755) blob [a-f0-9]{40}\t/.test(result.stdout) && result.stdout.split("\t")[1] === marker + "\0",
      `invalid committed JSON ${label} marker`);
    return true;
  };
  if (committed(upstreamWorkerProducerMarker, "upstream worker")) return upstreamWorkerProducerSchema;
  return committed(scheduledProducerMarker, "load sampler") ? scheduledProducerSchema : legacyProducerSchema;
}

export function verifyProducerAtCommit(producer, commit, repo = process.cwd()) {
  requireMeasuredCommit(commit);
  verifyProducerSources(producer, (name) => {
    const result = gitAtMeasuredCheckout(repo, ["cat-file", "blob", `${commit}^{commit}:${producerSourcePath(name)}`], { maxBuffer: 1024 ** 2 });
    assert.ok(result.status === 0 && !result.error, `cannot read measured JSON producer file: ${name}`);
    return sha256(result.stdout);
  }, "measured");
}

export function inspectJson(summary, { load, commit } = {}) {
  if (commit !== undefined) assert.equal(summary.group?.contractSha256, descriptor().contractSha256,
    "strict comparison requires this checkout's roster; use the measured checkout to qualify a historical group");
  return inspectReport(summary, { load, commit, verifySource: commit === undefined ? undefined : () => {
    const required = producerPolicyAtCommit(commit);
    const timed = summary.schema === timedSummarySchema;
    if (required !== legacyProducerSchema || timed)
      assert.ok(timed && summary.producer?.schema === required, "JSON producer differs from the measured commit policy");
    if (timed) verifyProducerAtCommit(summary.producer, commit);
  } });
}

// Diagnose individual recorded phases, not whole-run parity, continuity, or qualification.
export function recheckSavedPhases(summary, load) {
  assert.equal(summary.schema, timedSummarySchema, "v2 timed summary required");
  assert.ok(isDeepStrictEqual(summary.group, descriptor(summary.group?.contractSha256)), "JSON group differs");
  assert.equal(summary.producer?.schema, producerPolicyAtCommit(summary.commit), "JSON producer differs from measured commit policy");
  verifyProducerAtCommit(summary.producer, summary.commit);
  const rows = [];
  for (const { app, profile, pass } of timingPlan(summary.options, summary.group.contractSha256)) {
    const run = summary.apps?.[app]?.runs?.[profile.key]?.find((r) => r.pass === pass);
    let priorTailUnobserved = false;
    for (const phase of ["warmup", ...phases]) {
      const saved = phase === "warmup" ? run?.warmup : run?.phases?.[phase];
      const row = { app, case: profile.key, pass, phase };
      if (!saved) { rows.push({ ...row, state: "missing" }); continue; }
      try {
        const expected = { ...identity(summary, app, profile), pass }, context = runtimeContext(summary, profile);
        const { raw, stream } = readTimedPhase(saved, phase, load);
        const oldRefusal = isDeepStrictEqual(raw.captureErrors, ["resource sample order/gap differs"]);
        const metrics = deriveProductionPhase(oldRefusal ? { ...raw, captureErrors: [] } : raw,
          expected, phase, summary.options, summary.tools, context, { stream, priorTailUnobserved });
        priorTailUnobserved ||= metrics.counts.timeout > 0;
        rows.push({ ...row, state: metrics.observationComplete ? metrics.loadOutcome : "incomplete",
          requests: metrics.requests, failed: metrics.failed, dropped: metrics.dropped, counts: metrics.counts,
          successfulRps: metrics.successfulRps, reasons: metrics.incompleteReasons });
      } catch (error) { rows.push({ ...row, state: "refused", reason: error.message }); }
    }
  }
  return { diagnosticOnly: true, commit: summary.commit, rows };
}

// Isolated callers supply their trusted source-binding gate instead of probing local Git.
export function inspectBoundJson(summary, { load, commit, verifyBoundProducer }) {
  requireMeasuredCommit(commit);
  verifyBoundProducer(summary);
  return inspectReport(summary, { load, commit });
}

function inspectReport(summary, { load, commit, verifySource }) {
  const timed = summary.schema === timedSummarySchema;
  const pooled = timed && summary.producer?.schema === upstreamWorkerProducerSchema;
  assert.ok(summary.schema === schema || timed, "not a json-api result schema");
  assert.deepEqual(summary.group, descriptor(summary.group?.contractSha256), "JSON group contract/selection differs");
  assert.deepEqual(summary.options?.apps, summary.group.apps, "exact JSON registry selection required");
  assert.equal(summary.options.group, "json-api");
  assert.match(summary.round ?? "", /^j[1-9]\d*$/); assert.equal(summary.options.round, summary.round);
  assert.ok([1, 3, 5].includes(summary.options.passes), "invalid pass count");
  assert.ok(typeof load === "function", "raw evidence reader required");
  const warnings = [], apps = {}, cases = summary.group.cases, preparationGates = [], execution = new Map();
  const appProblems = new Set();
  let sharedChecksPassed = true, replayedAttempt = true, replayedComplete = true;
  const gated = summary.timingDisposition === "gated-functional";
  const preparation = timed && summary.options.checkOnly === true;
  const replayTiming = timed && !gated && !preparation;
  const problem = (label, error, app) => {
    warnings.push(`${label}: ${error.message ?? error}`);
    if (app === undefined) sharedChecksPassed = false;
    else appProblems.add(app);
  };
  const check = (label, fn, { preparation = true, app } = {}) => {
    let valid = false;
    try { fn(); valid = true; } catch (error) { problem(label, error, app); }
    if (preparation) preparationGates.push(valid);
    return valid;
  };
  check("provenance", () => {
    assert.match(summary.commit ?? "", /^[a-f0-9]{40}$/, "full measured commit missing");
    if (commit !== undefined) assert.equal(summary.commit, commit, "measured commit differs");
    assert.equal(summary.commitAfter, summary.commit, "after-run HEAD missing/changed");
    assert.equal(summary.dirty, false, "tree dirty before run"); assert.equal(summary.dirtyAfter, false, "tree dirty after run");
    assert.ok(Number.isFinite(Date.parse(summary.startedAt)) && Number.isFinite(Date.parse(summary.finishedAt))
      && Date.parse(summary.finishedAt) >= Date.parse(summary.startedAt), "missing/invalid terminal clock");
  });
  if (verifySource) check("producer provenance", verifySource);
  check("configuration", () => {
    if (timed) verifyProducer(summary.producer);
    if (Object.hasOwn(summary.options, "paceApiWarmup"))
      assert.ok(timed && summary.options.paceApiWarmup === true, "invalid API warmup pacing");
    assert.deepEqual(summary.timingPlan, timingPlan(summary.options, summary.group.contractSha256), "missing/wrong effective timing plan");
    for (const [key, max] of [["duration", 300], ["warmup", 120], ["rate", 10000], ["startupTimeout", 300]]) {
      assert.ok(Number.isSafeInteger(summary.options[key]) && summary.options[key] >= 1 && summary.options[key] <= max, `invalid ${key}`);
    }
    // An unmarked summary is the default placement exactly as before; only an explicit
    // A named layout with its own recorded cold probe and sampler CPUs admits a wider generator.
    let placed;
    try { placed = recordedPlacement(summary.measurement); }
    catch { assert.fail("missing/wrong CPU quotas or placement"); }
    const { cpus: expected, generatorPlacement } = placed;
    assert.deepEqual(summary.measurement, { cpus: expected,
      ...(generatorPlacement === undefined ? {} : { loadLayout: placed.placement, generatorPlacement }), encoding: "identity", fixedRate: summary.options.rate,
      appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20, loadMemoryBytes: 2 ** 31,
      nativeProfile: "framework-default", phases: ["warmup", ...phases] }, "measurement settings differ");
    assert.ok(summary.timingDisposition === undefined || gated, "unknown timing disposition");
    for (const tool of ["node", "k6"]) {
      assert.match(summary.tools?.[tool]?.imageId ?? "", /^sha256:[0-9a-f]{64}$/, `missing ${tool} immutable tool image`);
      // Image pins are this checkout's, so saved evidence replays from a checkout of its measured commit.
      const pin = tool === "node" ? nodeImage : k6Image;
      const measured = typeof summary.commit === "string" && /^[a-f0-9]{40}$/.test(summary.commit) ? `the measured commit ${summary.commit}` : "its measured commit";
      assert.ok(summary.tools[tool].image === pin, `wrong ${tool} image reference: not this checkout's pin ${pin}; report from a checkout of ${measured}`);
      verifyImageExecution(summary.toolExecutions?.[tool]);
    }
    verifyK6Provenance(summary.tools.k6, { verb: "report", commit: summary.commit });
  });
  const fixtures = {}, functionalVerifiers = {};
  check("fixture set", () => assert.deepEqual(Object.keys(summary.fixtures ?? {}).sort(), Object.keys(payloads).sort()));
  for (const [payload, p] of Object.entries(payloads)) check(`${payload} fixture`, () => {
    const fixture = load(summary.fixtures[payload]);
    assert.deepEqual(fixture, p.records(), "fixture differs from canonical payload"); fixtures[payload] = fixture;
    for (const profile of cases.filter((p) => p.payload === payload)) functionalVerifiers[profile.key] = functionalVerifier(profile, fixture, { pooled });
  });
  check("selected apps", () => assert.deepEqual(Object.keys(summary.apps ?? {}).sort(), [...summary.group.apps].sort(), "missing/extra selected app rows"));
  for (const app of summary.group.apps) {
    const entry = summary.apps?.[app], rows = apps[app] = {};
    check(`${app} images`, () => {
      assert.deepEqual(Object.keys(entry?.images ?? {}).sort(), Object.keys(payloads).sort(), "missing/extra native image payload");
      for (const payload of Object.keys(payloads)) verifyImage(entry.images[payload], summary.commit, app, payload, summary.group.contractSha256);
    });
    for (const section of ["checks", "runs", "aggregates", ...(timed ? ["projections"] : [])]) check(`${app} ${section} matrix`, () => {
      assert.deepEqual(Object.keys(entry?.[section] ?? {}).sort(), cases.map((c) => c.key).sort(), "missing/extra payload/source/target evidence");
    });
    for (const profile of cases) {
      const key = profile.key, row = rows[key] = { functional: false, complete: false, passes: 0, rps: null };
      const expected = entry && summary.measurement ? identity(summary, app, profile) : null;
      if (timed) row.projection = timedCaseProjection([], summary.options.passes);
      const derivedRuns = [];
      const checked = entry?.checks?.[key];
      row.functionalComplete = check(`${app} ${key} functional`, () => {
        assert.deepEqual(checked?.identity, expected, "missing/wrong functional identity");
        const raw = load(checked.raw); assert.deepEqual(raw.identity, expected, "wrong raw functional identity");
        const context = runtimeContext(summary, profile);
        verifyRuntime(raw.runtime, expected, context); verifyParticipants(raw, expected, context, ["upstream"]);
        if (checked.failure !== undefined) {
          assert.equal(checked.functional, undefined, "contradictory positive/negative check");
          const failure = load(checked.failure);
          verifyFunctionalFailure(failure, raw.events, expected, fixtures[profile.payload], { historical: !timed, pooled });
          verifyFunctionalLiveness(raw, failure);
          assert.ok(failure.clock.startedAt >= Date.parse(summary.startedAt) && failure.clock.finishedAt <= Date.parse(summary.finishedAt), "checker outside native run");
          assert.ok(Object.values(raw.liveness).every((s) => Date.parse(s.startedAt) >= Date.parse(summary.startedAt)), "participant started before native run");
        } else { functionalVerifiers[key](checked.functional, raw.events); row.functional = true; }
      });
      const runs = entry?.runs?.[key] ?? [];
      const timingApp = replayTiming ? app : undefined;
      const timing = check(`${app} ${key} timing`, () => {
        if (gated || preparation) {
          assert.deepEqual(entry.runs[key], [], "timing started despite global parity gate or check-only mode");
          assert.deepEqual(entry.aggregates[key], {}, "aggregates present despite global parity gate");
          if (timed) assert.ok(isDeepStrictEqual(entry.projections?.[key], timedCaseProjection([], summary.options.passes)), "timing projection present despite global parity gate");
          return;
        }
        assert.ok(Array.isArray(runs), "timing passes must be an array");
        const used = new Set(); let replayed = true;
        // Each saved pass replays on its own, so an invalid or unfinished pass cannot
        // hide later valid passes; its own failure stays a warning and the row incomplete.
        for (const run of runs) {
          const label = `${app} ${key} timing pass ${run?.pass}`;
          if (!Number.isInteger(run?.pass) || run.pass < 1 || run.pass > summary.options.passes || used.has(run.pass)) {
            problem(label, "duplicate/wrong pass"); replayed = false; continue;
          }
          used.add(run.pass);
          replayed = check(label, () => {
            const passExpected = { ...expected, pass: run.pass }, context = runtimeContext(summary, profile);
            if (timed) {
              let replay;
              try { replay = replayTimedRun(run, passExpected, summary.options, load, summary.tools, context, { collectMetricMismatch: true }); }
              catch (error) {
                // Keep the independently joined phases before an apparatus fault, never as a complete pass.
                try { derivedRuns.push(replayTimedRun(run, passExpected, summary.options, load, summary.tools, context, { prefix: true })); } catch {}
                throw error;
              }
              derivedRuns.push(replay);
              // A saved metric mismatch invalidates the app, not the independently proved window.
              execution.set(`${app}/${key}/${run.pass}`, replay.window);
              assert.equal(replay.metricMismatch, undefined, replay.metricMismatch);
            } else verifyRun(run, passExpected, summary.options, load, summary.tools, context);
            row.passes++;
          }, { preparation: false, app: timingApp }) && replayed;
        }
        if (timed) {
          row.projection = timedCaseProjection(derivedRuns, summary.options.passes);
          assert.ok(isDeepStrictEqual(row.projection, entry.projections?.[key]), "saved timed pass projection differs from raw replay");
        }
        assert.ok(replayed, "one or more JSON timing passes failed replay");
        assert.equal(runs.length, summary.options.passes, "missing requested JSON passes");
        verifyAggregates(entry.aggregates[key], runs, summary.options.passes);
      }, { preparation, app: timingApp });
      let observationComplete = true, targetFailed = false;
      if (timed) {
        // Preserve only independently replayed cells when another pass is missing
        // or invalid. A saved projection never supplies trusted fallback numbers.
        row.projection = timedCaseProjection(derivedRuns, summary.options.passes);
        targetFailed = derivedRuns.some((r) => Object.values(r.phases).some((o) => o.targetOutcome === "failed"));
        const observed = derivedRuns.every((r) => r.window !== null) && row.projection.loadOutcome !== "incomplete";
        observationComplete = timing && observed;
        // Compare the producer's flags to raw gates, not to the report's saved-metric checks.
        const producerTiming = replayTiming ? observed : timing;
        replayedAttempt &&= row.functionalComplete && producerTiming;
        replayedComplete &&= row.functional && producerTiming && !targetFailed;
        row.timedOutcome = gated ? "not-run-functional-gate" : preparation ? "not-run-check-only" : !observationComplete ? "incomplete" : targetFailed ? "failed" : "passed";
        if (!observed && replayTiming) {
          const reasons = derivedRuns.flatMap((r) => Object.values(r.phases).flatMap((p) => p.incompleteReasons));
          // Shared or new reasons block every comparison, even alongside a saved timing mismatch.
          if (reasons.length) problem(`${app} ${key} attribution`, reasons.join("; "),
            reasons.every((reason) => appAttributionReasons.has(reason)) ? app : undefined);
        }
      }
      // Partial values are retained and labeled, never zero-filled or a complete comparison.
      const available = timed ? derivedRuns.filter((r) => r.phases.sat64).map((r) => ({ phases: Object.fromEntries(Object.entries(r.phases).map(([p, metrics]) => [p, { metrics }])) }))
        : Array.isArray(runs) ? runs.filter((r) => r.phases?.sat64?.metrics?.rps > 0) : [];
      if (available.length) {
        const values = available.map((r) => r.phases.sat64.metrics.rps).sort((a, b) => a - b);
        row.rps = { median: values[Math.floor((values.length - 1) / 2)], min: values[0], max: values.at(-1), unverifiedPartial: !timing };
        row.efficiency = Object.fromEntries(["perCpuSecond", "memMaxMiB", "p95", "cpuAvgPct"].map((metric) => [metric, spread(available.map((r) => r.phases.sat64.metrics[metric]))]));
        row.efficiency.upstreamCpuAvgPct = spread(available.map((r) => r.phases.sat64.metrics.upstream?.cpuAvgPct));
      }
      row.complete = row.functional && timing && !gated && (!timed || observationComplete && !targetFailed);
      row.attemptComplete = row.functionalComplete && timing && (!timed || gated || observationComplete);
      if (row.rps && !row.complete) row.rps.unverifiedPartial = true;
    }
  }
  const negative = Object.values(apps).some((rows) => Object.values(rows).some((r) => r.functionalComplete && !r.functional));
  if (replayTiming) check("executed matrix continuity", () => {
    const seen = new Set(), tails = {}, upstreamLives = {}; let previousEnd = Date.parse(summary.startedAt);
    for (const item of timingPlan(summary.options, summary.group.contractSha256)) {
      const window = execution.get(`${item.app}/${item.profile.key}/${item.pass}`), payload = item.profile.payload;
      assert.ok(window && window.startedAt >= previousEnd && window.finishedAt >= window.startedAt, "missing/overlapping/reordered native timing cell");
      assert.ok(!seen.has(window.appId), "native app reused across timing passes/cases"); seen.add(window.appId);
      assert.ok(isDeepStrictEqual(window.readsBefore, tails[payload] ?? {}), "cross-case upstream reads/contamination");
      if (upstreamLives[payload]) assert.ok(isDeepStrictEqual(window.upstreamLife, upstreamLives[payload]), "upstream replaced/restarted between timing cases");
      upstreamLives[payload] = window.upstreamLife; tails[payload] = window.readsAfter; previousEnd = window.finishedAt;
    }
    const terminal = load(summary.readTail);
    assert.ok(Number.isSafeInteger(terminal.at) && terminal.at >= previousEnd && terminal.at <= Date.parse(summary.finishedAt), "final upstream read observation clock missing");
    assert.ok(isDeepStrictEqual(terminal.reads, tails), "upstream reads after final app teardown");
  }, { preparation: false });
  if (negative || timed) check("owned cleanup", () => assert.deepEqual(load(summary.cleanup), { runId: summary.runId, containers: [], networks: [] }, "owned resource cleanup is not proven"));
  check("suite outcome", () => {
    assert.equal(gated, negative, "global timing disposition differs from replayed functional outcomes");
    assert.equal(summary.complete, timed ? replayTiming && replayedComplete : !gated, "runner outcome differs from replayed gates");
    assert.equal(summary.checksPassed, preparation ? Object.values(apps).every((rows) => Object.values(rows).every((r) => r.functional)) : !gated);
    if (timed) assert.equal(summary.attemptComplete, !preparation && replayedAttempt, "runner attempt outcome differs from replay");
    if (gated) {
      assert.ok(negative, "no replayed target violation for global gate");
    }
    assert.deepEqual(summary.failures, [], "recorded runner failures"); assert.deepEqual(summary.cleanupFailures, [], "recorded cleanup failures");
    assert.notEqual(summary.options.checkOnly, true, "check-only evidence is not a timed baseline");
  }, { preparation: false });
  const attemptComplete = sharedChecksPassed && Object.values(apps).every((rows) => Object.values(rows).every((r) => r.attemptComplete));
  const functionalAttemptComplete = preparationGates.every(Boolean);
  const outcomes = summary.group.apps.map((app) => ({ app, outcome: timed && (!sharedChecksPassed || appProblems.has(app)) ? "incomplete"
    : Object.values(apps[app]).some((r) => r.functionalComplete && !r.functional || r.timedOutcome === "failed") ? "failed"
    : Object.values(apps[app]).some((r) => !r.functionalComplete || timed && !r.attemptComplete) ? "incomplete" : "passed" }));
  const comparisonEligibleApps = sharedChecksPassed && !gated && !negative
    ? outcomes.filter(({ outcome }) => outcome === "passed").map(({ app }) => app) : [];
  const baseline = comparisonEligibleApps.length === summary.group.apps.length;
  for (const [app, rows] of Object.entries(apps)) for (const row of Object.values(rows)) {
    const eligible = comparisonEligibleApps.includes(app);
    if (row.rps) row.rps.unverifiedPartial = !eligible;
    if (timed) row.comparisonEligible = eligible ? true : null;
    if (timed && !sharedChecksPassed && ["passed", "failed"].includes(row.timedOutcome)) row.timedOutcome = "incomplete";
  }
  const excluded = outcomes.filter((o) => o.outcome !== "passed").map(({ app, outcome }) => `${app} excluded (${outcome})`).join(", ");
  return { group: summary.group, round: summary.round, commit: summary.commit, baseline, attemptComplete, functionalAttemptComplete,
    outcomes, comparisonEligibleApps, apps, warnings,
    config: { options: summary.options, measurement: summary.measurement, timingPlan: summary.timingPlan, commitAfter: summary.commitAfter, dirty: summary.dirty, dirtyAfter: summary.dirtyAfter },
    status: baseline ? "COMPLETE" : !sharedChecksPassed ? "INCOMPLETE: not a baseline"
      : gated ? "COMPLETE ATTEMPT: functional failure; not a baseline"
      : `NOT A BASELINE: ${excluded}; comparison eligible: ${comparisonEligibleApps.join(", ") || "none"}`,
    fixtureHashes: Object.fromEntries(Object.entries(fixtures).map(([p, f]) => [p, sha256(JSON.stringify(f))])) };
}

export function renderJson(report) {
  const config = report.config;
  const lines = [`# JSON API ${report.round}`, "", `**${report.status}**`, "", `Measured commit: \`${report.commit ?? "unknown"}\`.`,
    `Registry: \`${report.group.registrySchema}\`; contract SHA-256: \`${report.group.contractSha256}\`.`, "",
    `After-run commit: \`${config.commitAfter ?? "missing"}\`; dirty before/after: ${config.dirty ?? "missing"}/${config.dirtyAfter ?? "missing"}.`,
    `Requested passes: ${config.options.passes}; duration/warmup: ${config.options.duration}/${config.options.warmup} s; fixed rate: ${config.options.rate} req/s; encoding: ${config.measurement?.encoding ?? "missing"}.`,
    ...(config.options.paceApiWarmup === true ? ["Requested API warmup: paced (32 users, minimum 214 ms per iteration); fixture warmup and measured phases unchanged."] : []),
    "Timing order: pass, registry profile, then rotated app order; rotation offset is floor((pass - 1) * apps / passes). The exact effective schedule is retained in summary.timingPlan, not proof it executed.",
    "Native JSON only: catalog-v1 and marketplace-v2 stay distinct, with fixture/API sources. No HTML, forms or browser qualification.",
    "Functional checks do not prove native serialization.",
    "Throughput is the median [min, max] of sat64 passes, not a claim of CPU saturation. Unverified partial numbers are not comparisons.",
    `Outcomes: ${report.outcomes.map((o) => `${o.app} ${o.outcome}`).join(", ")}. Comparison-eligible apps: ${report.comparisonEligibleApps.join(", ") || "none"}.`, "",
    "| App | Payload / source | Functional | Verified passes | req/s | req/CPU-s | Peak MiB | p95 ms | App CPU % | Upstream CPU % |", "|---|---|---|---:|---:|---:|---:|---:|---:|---:|"];
  for (const [app, rows] of Object.entries(report.apps)) for (const profile of report.group.cases) {
    const r = rows[profile.key], rate = r.rps ? `${r.rps.median} [${r.rps.min}, ${r.rps.max}]${r.rps.unverifiedPartial ? " (unverified partial)" : ""}` : "pending";
    const metric = (key) => r.efficiency?.[key]?.median ?? "pending";
    lines.push(`| ${app} | ${profile.payload} / ${profile.source} | ${r.functional} | ${r.passes} | ${rate} | ${metric("perCpuSecond")} | ${metric("memMaxMiB")} | ${metric("p95")} | ${metric("cpuAvgPct")} | ${metric("upstreamCpuAvgPct")} |`);
  }
  if (Object.values(report.apps).some((rows) => Object.values(rows).some((r) => r.projection))) {
    lines.push("", "## Timed Outcomes", "", "Observed request/offer extent is separate from nominal configuration. Null comparisons are not zero baselines.",
      "", "| App | Case | Phase | Failed passes | Missing/incomplete passes | Requests min/median/max | Failed requests min/median/max | Successful req/s min/median/max |", "|---|---|---|---|---|---|---|---|");
    const range = (r) => r ? `${r.min}/${r.median}/${r.max}` : "missing";
    for (const [app, rows] of Object.entries(report.apps)) for (const [key, row] of Object.entries(rows)) for (const phase of phases) {
      const cell = row.projection.byPhase[phase];
      lines.push(`| ${app} | ${key} | ${phase} | ${cell.failedPasses.join(",") || "none"} | ${cell.incompletePasses.join(",") || "none"} | ${range(cell.ranges.requests)} | ${range(cell.ranges.failed)} | ${range(cell.ranges.successfulRps)} |`);
    }
  }
  lines.push("", "| CPU role | Quota, cores | Logical CPU pinning |", "|---|---:|---|");
  for (const role of ["app", "load", "api"]) {
    const budget = config.measurement?.cpus?.[role]; lines.push(`| ${role} | ${budget?.quota ?? "missing"} | ${budget?.cpuset === null ? "unpinned" : budget?.cpuset ?? "missing"} |`);
  }
  // Fixed text from this checkout's layout, never the saved values; the configuration check validates those.
  if (config.measurement?.loadLayout !== undefined) {
    const layout = config.measurement.loadLayout, setting = describePlacement(layout);
    lines.push("", setting
      ? `Load layout ${layout}: the untimed cold probe ran on CPUs ${setting.coldProbe.cpuset} at quota ${setting.coldProbe.quota}; load resource samples are bounded against k6's quota ${setting.loadSampler.quota} on CPUs ${setting.loadSampler.cpuset}. This is apparatus placement for a ${setting.logicalCpus}-CPU host, not a measured speedup.`
      : "Load layout: unknown (see the configuration check).");
  }
  lines.push("", "## Limits", "", "CPU is whole-container cgroup usage. The upstream is a single Node process and can limit throughput independently. Cold time is Docker container-start to first complete 200, not process exec. No build, browser, instruction-count or deployment parity claim is made.");
  for (const warning of report.warnings) lines.push(`- ${warning.replace(/[\r\n]+/g, " ")}`);
  return `${lines.join("\n")}\n`;
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const [file, ...args] = process.argv.slice(2); assert.ok(file, "summary.json required");
    let commit, strict = false, recheck = false;
    for (let i = 0; i < args.length; i++) {
      if (args[i] === "--require-complete" && !strict) strict = true;
      else if (args[i] === "--recheck-phases" && !recheck) recheck = true;
      else if (args[i] === "--commit" && commit === undefined && /^[0-9a-f]{40}$/.test(args[i + 1] ?? "")) commit = args[++i];
      else throw new Error(`unknown/duplicate report argument ${args[i]}`);
    }
    const summary = JSON.parse(readFileSync(file, "utf8"));
    const load = reader(dirname(file));
    if (recheck) {
      assert.ok(!strict && commit === undefined, "--recheck-phases uses the saved commit and does not qualify a run");
      console.log(JSON.stringify(recheckSavedPhases(summary, load), null, 2));
    } else {
      const measured = commit ?? summary.commit;
      if (strict) requireMeasuredCommit(measured);
      const report = strict ? inspectJson(summary, { load, commit: measured }) : inspectReport(summary, { load, commit });
      console.log(renderJson(report));
      if (strict && !report.baseline) process.exitCode = 1;
    }
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
