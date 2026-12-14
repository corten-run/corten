// Project the current producer's summary. The runner checks raw responses and load observations.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { descriptor, identity, k6Image, nodeImage, payloads, phases, route, sha256, timingPlan, verifyImage, verifyImageExecution } from "./contract.mjs";
import { spread } from "../fullstack/passes.mjs";
import { verifyK6Provenance } from "../load-tool.mjs";
import { isDeepStrictEqual } from "node:util";
import { timedSummarySchema, timedCaseProjection } from "./timed-outcomes.mjs";
import { verifyAggregates } from "./evidence.mjs";
import { verifyProducer } from "./production.mjs";
import { describePlacement, recordedPlacement } from "./placement.mjs";

export function inspectJson(summary, { commit } = {}) {
  assert.equal(summary.schema, timedSummarySchema, "not a json-api result schema");
  assert.deepEqual(summary.group, descriptor(), "JSON group contract/selection differs");
  assert.deepEqual(summary.options?.apps, summary.group.apps, "exact JSON registry selection required");
  assert.equal(summary.options.group, "json-api");
  assert.match(summary.round ?? "", /^j[1-9]\d*$/); assert.equal(summary.options.round, summary.round);
  assert.ok([1, 3, 5].includes(summary.options.passes), "invalid pass count");
  const warnings = [], apps = {}, cases = summary.group.cases, preparationGates = [];
  const appProblems = new Set();
  let sharedChecksPassed = true, observedAttempt = true, observedComplete = true;
  const gated = summary.timingDisposition === "gated-functional";
  const preparation = summary.options.checkOnly === true;
  const timingExpected = !gated && !preparation;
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
  check("configuration", () => {
    verifyProducer(summary.producer);
    if (Object.hasOwn(summary.options, "paceApiWarmup"))
      assert.ok(summary.options.paceApiWarmup === true, "invalid API warmup pacing");
    assert.deepEqual(summary.timingPlan, timingPlan(summary.options), "missing/wrong effective timing plan");
    for (const [key, max] of [["duration", 300], ["warmup", 120], ["rate", 10000], ["startupTimeout", 300]]) {
      assert.ok(Number.isSafeInteger(summary.options[key]) && summary.options[key] >= 1 && summary.options[key] <= max, `invalid ${key}`);
    }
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
  const fixtures = Object.fromEntries(Object.entries(payloads).map(([key, p]) => [key, p.records()]));
  for (const [key, records] of Object.entries(fixtures)) check(`${key} fixture`, () => {
    assert.equal(summary.fixtures?.[key], sha256(JSON.stringify(records)), "fixture differs from canonical payload");
  });
  check("selected apps", () => assert.deepEqual(Object.keys(summary.apps ?? {}).sort(), [...summary.group.apps].sort(), "missing/extra selected app rows"));
  for (const app of summary.group.apps) {
    const entry = summary.apps?.[app], rows = apps[app] = {};
    check(`${app} images`, () => {
      assert.deepEqual(Object.keys(entry?.images ?? {}).sort(), Object.keys(payloads).sort(), "missing/extra native image payload");
      for (const payload of Object.keys(payloads)) verifyImage(entry.images[payload], summary.commit, app, payload);
    });
    for (const section of ["checks", "runs", "aggregates", "projections"]) check(`${app} ${section} matrix`, () => {
      assert.deepEqual(Object.keys(entry?.[section] ?? {}).sort(), cases.map((c) => c.key).sort(), "missing/extra payload/source/target evidence");
    });
    for (const profile of cases) {
      const key = profile.key, row = rows[key] = { functional: false, complete: false, passes: 0, rps: null };
      const expected = entry && summary.measurement ? identity(summary, app, profile) : null;
      const derivedRuns = [], verified = new Set();
      const checked = entry?.checks?.[key];
      row.functionalComplete = check(`${app} ${key} functional`, () => {
        assert.deepEqual(checked?.identity, expected, "missing/wrong functional identity");
        if (checked.failure !== undefined) {
          assert.equal(checked.functional, undefined, "contradictory positive/negative check");
          assert.equal(checked.failure, true, "invalid functional failure");
        } else {
          assert.ok(checked.raw, "missing functional receipt");
          const f = checked.functional, records = fixtures[profile.payload];
          assert.equal(f.recordsSha256, sha256(JSON.stringify(records)));
          assert.equal(f.jsonRecords, Object.keys(records).length);
          assert.equal(f.payload, profile.payload); assert.equal(f.source, profile.source);
          assert.equal(f.missing, true);
          row.functional = true;
        }
      });
      const runs = entry?.runs?.[key] ?? [];
      const timingApp = timingExpected ? app : undefined;
      const timing = check(`${app} ${key} timing`, () => {
        if (gated || preparation) {
          assert.deepEqual(entry.runs[key], [], "timing started despite global parity gate or check-only mode");
          assert.deepEqual(entry.aggregates[key], {}, "aggregates present despite global parity gate");
          assert.ok(isDeepStrictEqual(entry.projections?.[key], timedCaseProjection([], summary.options.passes)), "timing projection present despite global parity gate");
          return;
        }
        assert.ok(Array.isArray(runs), "timing passes must be an array");
        const used = new Set(); let observed = true;
        for (const run of runs) {
          const label = `${app} ${key} timing pass ${run?.pass}`;
          if (!Number.isInteger(run?.pass) || run.pass < 1 || run.pass > summary.options.passes || used.has(run.pass)) {
            problem(label, "duplicate/wrong pass"); observed = false; continue;
          }
          used.add(run.pass);
          const metrics = Object.fromEntries(Object.entries(run.phases ?? {}).filter(([, p]) => p?.metrics).map(([p, v]) => [p, v.metrics]));
          derivedRuns.push({ pass: run.pass, phases: metrics });
          // Check shared capacity even if this app also has a bad or incomplete observation.
          const resourcesValid = check(label, () => {
            for (const m of [run.warmup?.metrics, ...Object.values(metrics)]) {
              if (!m) continue;
              const load = m.apparatus.load;
              assert.ok(Number.isSafeInteger(load.samples) && load.samples >= 2 && load.samples <= 360 && load.cpuIntervals === load.samples - 1
                && Number.isSafeInteger(load.memMaxBytes) && load.memMaxBytes > 0 && load.memMaxBytes < summary.measurement.loadMemoryBytes
                && Number.isFinite(load.cpuMaxPctUpper) && load.cpuMaxPctUpper >= 0
                && load.loadHasHeadroom === (load.cpuMaxPctUpper < summary.measurement.cpus.load.quota * 80)
                && load.loadHasHeadroom === !m.incompleteReasons.includes("load-generator-with-added-stock-output-lacks-observed-headroom"),
                "load generator headroom contradicts measurement");
              if (profile.source !== "api") continue;
              const u = m.upstream;
              assert.deepEqual(u.processes.map(p => p.role), ["coordinator", "worker-1", "worker-2"], "missing upstream participant");
              assert.ok(Number.isSafeInteger(u.samples) && u.samples > 0 && Number.isFinite(u.memMaxMiB) && u.memMaxMiB > 0
                && isDeepStrictEqual(u, { ...m.apparatus.upstream, cpuUsec: u.cpuUsec })
                && Number.isSafeInteger(u.cpuUsec) && u.cpuUsec > 0 && u.cpuUsec / (m.requests * 10000 / m.rps) < 160
                && Number.isFinite(u.cpuAvgPct) && u.cpuAvgPct >= 0 && Number.isFinite(u.cpuMaxPct)
                && u.cpuAvgPct <= u.cpuMaxPct + 1e-9 && u.cpuMaxPct < 160
                && u.processes.every(p => [p.peak, p.counted].every(n => Number.isFinite(n) && n > 0 && n < 80)),
                "invalid upstream CPU or insufficient headroom");
            }
          }, { preparation: false });
          const passValid = check(label, () => {
            assert.deepEqual(run.identity, { ...expected, pass: run.pass }, "wrong timing identity");
            assert.ok(run.complete === true && run.failed === undefined, "v2 timing run incomplete");
            assert.deepEqual(Object.keys(run.phases).sort(), [...phases].sort(), "missing/extra timing phase");
            const cold = run.cold;
            assert.ok(cold?.status === 200 && cold.type === "application/json" && cold.bytes > 0 && cold.path === route(profile)
              && cold.measuredBeforeReadinessOrWarmup === true && cold.first200MsFromContainerStart >= 0
              && cold.first200MsFromContainerStart === Date.parse(cold.first200At) - Date.parse(cold.containerStartedAt)
              && cold.first200MsFromContainerStart <= summary.options.startupTimeout * 1000, "missing cold probe");
            for (const phase of ["warmup", ...phases]) {
              const m = phase === "warmup" ? run.warmup?.metrics : metrics[phase], counts = m?.counts;
              assert.ok(Number.isSafeInteger(m?.samples) && m.samples > 0 && Number.isFinite(m.cpuAvgPct) && m.cpuAvgPct >= 0 && Number.isFinite(m.cpuMaxPct)
                && m.cpuAvgPct <= m.cpuMaxPct + 1e-9 && Number.isFinite(m.memMaxMiB) && m.memMaxMiB > 0, "invalid app resource metrics");
              assert.ok(Number.isSafeInteger(m.requests) && m.requests > 0 && Number.isSafeInteger(m.cpuUsec) && m.cpuUsec > 0 && m.perCpuSecond === m.requests / (m.cpuUsec / 1e6) && Number.isFinite(m.rps) && m.rps > 0 && Number.isFinite(m.p95) && m.p95 >= 0 && m.started === m.requests && m.iterations === m.requests
                && [counts.ok, counts.http_error, counts.timeout, counts.rateLimited, counts.serverErrors].every(n => Number.isSafeInteger(n) && n >= 0)
                && counts.invalid === 0 && counts.ok + m.failed === m.requests && counts.http_error + counts.timeout === m.failed
                && counts.rateLimited + counts.serverErrors === counts.http_error && Number.isSafeInteger(m.dropped) && m.dropped >= 0
                && m.loadOutcome === (m.failed || m.dropped ? "failed" : "passed")
                && m.observationComplete === (m.incompleteReasons.length === 0)
                && m.targetOutcome === (m.observationComplete ? m.loadOutcome : null)
                && (phase !== "warmup" || m.targetOutcome === "passed"), "inconsistent timing outcome");
              const successfulRps = m.rps * (counts.ok / m.requests);
              assert.ok(Number.isFinite(m.successfulRps) && Math.abs(m.successfulRps - successfulRps) <= 4 * Number.EPSILON * successfulRps,
                "successful request rate differs from response counts");
              if (m.observationComplete) assert.ok(!m.dropped && Number.isSafeInteger(m.upstreamReads)
                && (profile.source === "api" ? m.upstreamReads >= counts.ok && m.upstreamReads <= m.requests
                  : m.upstreamReads === 0), "incomplete responses");
            }
          }, { preparation: false, app: timingApp });
          if (resourcesValid && passValid) verified.add(run.pass);
          else observed = false;
        }
        assert.ok(observed, "one or more JSON timing passes incomplete");
        assert.equal(runs.length, summary.options.passes, "missing requested JSON passes");
        verifyAggregates(entry.aggregates[key], runs, summary.options.passes);
        row.projection = timedCaseProjection(derivedRuns, summary.options.passes);
        assert.ok(isDeepStrictEqual(row.projection, entry.projections[key]), "timing projection differs");
      }, { preparation, app: timingApp });
      row.projection ??= timedCaseProjection(derivedRuns, summary.options.passes);
      row.passes = row.projection.cells.filter(cell => verified.has(cell.pass)
        && isDeepStrictEqual(cell, entry?.projections?.[key]?.cells?.[cell.pass - 1])).length;
      const observed = row.projection.loadOutcome !== "incomplete";
      const observationComplete = timing && observed;
      const producerTiming = timingExpected ? observed : timing;
      observedAttempt &&= row.functionalComplete && producerTiming;
      observedComplete &&= row.functional && producerTiming;
      row.timedOutcome = gated ? "not-run-functional-gate" : preparation ? "not-run-check-only" : !timing ? "incomplete" : row.projection.loadOutcome;
      if (observationComplete) row.failed = row.projection.cells.flatMap(cell => Object.values(cell.phases))
        .reduce((sum, phase) => sum + phase.failed, 0);
      if (!observed && timingExpected) {
        const reasons = derivedRuns.flatMap((r) => Object.values(r.phases).flatMap((p) => p.incompleteReasons));
        if (reasons.length) problem(`${app} ${key} attribution`, reasons.join("; "));
      }
      // Partial values are retained and labeled, never zero-filled or a complete comparison.
      const available = derivedRuns.map(r => r.phases.sat64).filter(Boolean);
      if (available.length) {
        const values = available.map((r) => r.rps).sort((a, b) => a - b);
        row.rps = { median: values[Math.floor((values.length - 1) / 2)], min: values[0], max: values.at(-1), unverifiedPartial: !timing };
        row.efficiency = Object.fromEntries(["perCpuSecond", "memMaxMiB", "p95", "cpuAvgPct"].map((metric) => [metric, spread(available.map((r) => r[metric]))]));
        row.efficiency.upstreamCpuAvgPct = spread(available.map((r) => r.upstream?.cpuAvgPct));
      }
      row.complete = row.functional && observationComplete;
      row.attemptComplete = row.functionalComplete && timing && (gated || observationComplete);
      if (row.rps && !row.complete) row.rps.unverifiedPartial = true;
    }
  }
  const negative = Object.values(apps).some((rows) => Object.values(rows).some((r) => r.functionalComplete && !r.functional));
  check("owned cleanup", () => assert.deepEqual(summary.cleanup, { runId: summary.runId, containers: [], networks: [] }, "owned resource cleanup is not proven"));
  check("suite outcome", () => {
    assert.equal(gated, negative, "global timing disposition differs from observed functional outcomes");
    assert.equal(summary.complete, timingExpected && observedComplete, "runner outcome differs from observed gates");
    assert.equal(summary.checksPassed, preparation ? Object.values(apps).every((rows) => Object.values(rows).every((r) => r.functional)) : !gated);
    assert.equal(summary.attemptComplete, !preparation && observedAttempt, "runner attempt outcome differs from timing");
    assert.deepEqual(summary.failures, [], "recorded runner failures"); assert.deepEqual(summary.cleanupFailures, [], "recorded cleanup failures");
    assert.notEqual(summary.options.checkOnly, true, "check-only evidence is not a timed baseline");
  }, { preparation: false });
  const attemptComplete = sharedChecksPassed && Object.values(apps).every((rows) => Object.values(rows).every((r) => r.attemptComplete));
  const functionalAttemptComplete = preparationGates.every(Boolean);
  const outcomes = summary.group.apps.map((app) => ({ app, outcome: (!sharedChecksPassed || appProblems.has(app)) ? "incomplete"
    : Object.values(apps[app]).some((r) => r.functionalComplete && !r.functional || r.timedOutcome === "failed") ? "failed"
    : Object.values(apps[app]).some((r) => !r.functionalComplete || !r.attemptComplete) ? "incomplete" : "passed" }));
  // "failed" can mean either a failed functional check or measured request failures.
  // Only the latter leave every row functional and fully observed.
  const comparisonEligibleApps = sharedChecksPassed && !gated && !negative
    ? summary.group.apps.filter(app => !appProblems.has(app) && Object.values(apps[app]).every(row => row.complete)) : [];
  const baseline = comparisonEligibleApps.length === summary.group.apps.length;
  for (const [app, rows] of Object.entries(apps)) for (const row of Object.values(rows)) {
    const eligible = comparisonEligibleApps.includes(app);
    if (row.rps) row.rps.unverifiedPartial = !eligible;
    row.comparisonEligible = eligible ? true : null;
    if (!sharedChecksPassed && ["passed", "failed"].includes(row.timedOutcome)) row.timedOutcome = "incomplete";
  }
  const excluded = outcomes.filter(({ app }) => !comparisonEligibleApps.includes(app))
    .map(({ app, outcome }) => `${app} excluded (${outcome})`).join(", ");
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
    "| App | Payload / source | Functional | Verified passes | req/s | req/CPU-s | Peak MiB | p95 ms | App CPU % | Upstream CPU % | Failed requests (all loads) |", "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"];
  for (const [app, rows] of Object.entries(report.apps)) for (const profile of report.group.cases) {
    const r = rows[profile.key], rate = r.rps ? `${r.rps.median} [${r.rps.min}, ${r.rps.max}]${r.rps.unverifiedPartial ? " (unverified partial)" : ""}` : "pending";
    const metric = (key) => r.efficiency?.[key]?.median ?? "pending";
    lines.push(`| ${app} | ${profile.payload} / ${profile.source} | ${r.functional} | ${r.passes} | ${rate} | ${metric("perCpuSecond")} | ${metric("memMaxMiB")} | ${metric("p95")} | ${metric("cpuAvgPct")} | ${metric("upstreamCpuAvgPct")} | ${r.failed ?? "pending"} |`);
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
  lines.push("", "## Limits", "", "CPU is whole-container cgroup usage. The upstream can limit throughput independently. Cold time is Docker container-start to first complete 200, not process exec. No build, browser, instruction-count or deployment parity claim is made.");
  for (const warning of report.warnings) lines.push(`- ${warning.replace(/[\r\n]+/g, " ")}`);
  return `${lines.join("\n")}\n`;
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const [file, ...args] = process.argv.slice(2); assert.ok(file, "summary.json required");
  let commit, strict = false;
    for (let i = 0; i < args.length; i++) {
      if (args[i] === "--require-complete" && !strict) strict = true;
      else if (args[i] === "--commit" && commit === undefined && /^[0-9a-f]{40}$/.test(args[i + 1] ?? "")) commit = args[++i];
      else throw new Error(`unknown/duplicate report argument ${args[i]}`);
    }
    const summary = JSON.parse(readFileSync(file, "utf8"));
    const report = inspectJson(summary, { commit });
    console.log(renderJson(report));
    if (strict && !report.baseline) process.exitCode = 1;
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
