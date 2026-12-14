import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { steadySampleWindow, summarizeSamples } from "../catalog/stats.mjs";
import { apps as inventoryApps, locales, workload } from "./contract.mjs";
import { records } from "./fixtures.mjs";
import { admitted, boundedFeatureProfile, boundedQualificationSettings, validateActiveQualification } from "./feature-contract.mjs";
import { acceptEncoding, aggregateCold, appUpstreamSysctls, cpuSettings, inventory, loadPhases, parseArgs, passPlan, phases, resultSchema, sources, stageAggregate, timedProfiles } from "./run-contract.mjs";
import { evidenceVersion, maxStatsSamples } from "./raw-contract.mjs";
const finite = (n, min = 0) => assert.ok(Number.isFinite(n) && n >= min, "missing/invalid measurement");
const time = (s) => { const n = Date.parse(s); assert.ok(Number.isFinite(n), "missing/invalid timestamp"); return n; };
/**
 * A cold start as a timed round saves it (bench/catalog/cold.mjs's result, timed from the app
 * container's StartedAt): its first 200 at or after that start and within the startup timeout, the
 * path the probe polled, at least one attempt, a request time and a body of at least one byte.
 */
export function validateColdStart(cold, path, startupTimeout) {
  const coldStart = time(cold.containerStartedAt), first = time(cold.first200At);
  assert.ok(first >= coldStart);
  assert.equal(cold.first200MsFromContainerStart, first - coldStart);
  assert.ok(cold.first200MsFromContainerStart <= startupTimeout * 1000);
  assert.equal(cold.path, path);
  assert.ok(Number.isSafeInteger(cold.attempts) && cold.attempts > 0);
  finite(cold.successfulRequestMs); assert.ok(Number.isSafeInteger(cold.bytes) && cold.bytes > 0);
}
function loadEvidence(p, seconds) {
  assert.ok(!Object.hasOwn(p, "codingCounts") && !Object.hasOwn(p, "unobserved200s"), "unexpected encoding counts");
  assert.ok(Number.isSafeInteger(p.requests) && p.requests > 0);
  finite(p.rps, Number.MIN_VALUE);
  assert.ok(p.requests / p.rps >= seconds - 1e-9, "throughput exceeds the configured window");
  for (const key of ["p50", "p95", "p99"]) finite(p[key]);
  assert.ok(p.p50 <= p.p95 && p.p95 <= p.p99);
  // What the app could not serve is a result (#1128), but it must agree with itself.
  assert.ok(Number.isSafeInteger(p.failed) && p.failed >= 0 && p.failed < p.requests, "failed requests must be counted and leave one served");
  assert.ok(Number.isFinite(p.failedRate) && Math.abs(p.failedRate - p.failed / p.requests) <= 1e-12, "failure rate contradicts failed count");
  assert.ok(Number.isSafeInteger(p.dropped) && p.dropped >= 0); assert.ok(Number.isSafeInteger(p.checksFailed) && p.checksFailed >= 0);
  assert.ok(p.checksFailed <= p.failed && p.failed - p.checksFailed <= Math.max(1, p.requests / 100), "failed status checks contradict failed requests");
  assert.equal(p.appOutcome, p.failed > 0 || p.dropped > 0 || p.checksFailed > 0, "appOutcome must mark exactly the phases the app did not fully serve");
}
const outcomeText = (p) => `${p.failed} of ${p.requests} requests failed (${(p.failedRate * 100).toFixed(2)}%), ${p.dropped} fixed-rate iterations dropped, ${p.checksFailed} checks failed`;
// An app container that stopped during a load phase is its outcome (#1128), recorded on the
// profile's last run, which ran only the phases before it. It must agree with itself and the run.
function stopEvidence(run) {
  const stop = run.stopped;
  assert.deepEqual(Object.keys(stop ?? {}).sort(), ["exitCode", "oomKilled", "pass", "phase"], "a stop records its pass, phase, exit code and OOM kill");
  assert.equal(stop.pass, run.pass, "a stop names the pass it ended");
  assert.ok(loadPhases.includes(stop.phase), "a stop names the load phase it ended");
  assert.equal(typeof stop.oomKilled, "boolean");
  assert.ok(stop.exitCode === null ? stop.oomKilled : Number.isSafeInteger(stop.exitCode), "a stop is an exit with its code, or an OOM kill");
  assert.equal(run.complete, false, "a stopped run is not complete");
  assert.equal(run.warmup !== undefined, stop.phase !== "warmup", "a stopped run has warmup evidence only when it stopped after warmup");
  assert.deepEqual(Object.keys(run.phases).sort(), loadPhases.slice(1, loadPhases.indexOf(stop.phase)).sort(), "a stopped run has only the phases before its stop");
}
// Docker's OOMKilled does not say whose limit was hit (the container's 1 GiB, or the host's), so the
// text does not either.
const stopText = (s) => `its container ${s.oomKilled ? `was OOM-killed (${s.exitCode === null ? "a process in it; the container kept running" : `exit code ${s.exitCode}`})` : `exited with code ${s.exitCode}`} during ${s.phase} in pass ${s.pass}`;
// A stage the app's stop left with fewer than three passes says what its number is: of two passes
// spread takes the lower value in each column on its own (req/s and p95 may come from different
// passes), and one pass has no range.
const stoppedMark = (n, asked) => n >= asked ? "" : ` (stopped: ${n} of ${asked} passes)`;
function roundedQuotient(mean, count) {
  const product = mean * count, quotient = product / count;
  if (quotient === mean) return true;
  // If the nearest binary64 product rounds back past the mean, only the
  // adjacent positive float on the other side can still divide to the mean.
  const float = new Float64Array([product]), bits = new BigUint64Array(float.buffer);
  bits[0] += quotient > mean ? -1n : 1n;
  return float[0] / count === mean;
}
function statsEvidence(p) {
  finite(p.cpuAvgPct); finite(p.cpuMaxPct); assert.ok(p.cpuMaxPct >= p.cpuAvgPct);
  finite(p.memAvgMiB, Number.MIN_VALUE); finite(p.memMaxMiB, Number.MIN_VALUE);
  assert.ok(Number.isSafeInteger(p.samples) && p.samples > 0 && p.samples <= maxStatsSamples);
  if (p.memAvgMiB > p.memMaxMiB) {
    // Floating-point addition and division are monotone here. No sequence with
    // this sample count and peak can yield a larger mean than an all-peak history.
    const upper = summarizeSamples(Array(p.samples).fill({ cpu: 0, mem: p.memMaxMiB })).memAvgMiB;
    assert.ok(Number.isFinite(upper) && p.memAvgMiB <= upper, "missing/invalid measurement");
    const [start, end] = steadySampleWindow(p.samples);
    assert.ok(roundedQuotient(p.memAvgMiB, end - start), "missing/invalid measurement");
  }
  assert.ok(Number.isSafeInteger(p.cpuUsec) && p.cpuUsec > 0);
}
function hostEvidence(host, tools) {
  assert.ok(typeof host.cpu === "string" && host.cpu.length > 0 && !/[\r\n]/.test(host.cpu));
  assert.match(host.onlineCpus, /^\d+(?:-\d+)?(?:,\d+(?:-\d+)?)*$/);
  for (const tool of ["upstream", "checker", "k6"]) assert.match(tools[tool].imageId, /^sha256:[a-f0-9]{64}$/);
}

function validateApp(s, a, start, end) {
  assert.ok(!Object.hasOwn(a, "encodingSamples"), "unexpected encoding samples");
  assert.match(a.imageId, /^sha256:[a-f0-9]{64}$/);
  assert.equal(a.builtCommit, s.commit);
  assert.equal(a.builtDirty, false);
  assert.ok(!a.failures?.length, "per-app failures contradict complete status");
  assert.deepEqual(Object.keys(a.qualification).sort(), [...sources].sort());
  for (const source of sources) {
    const q = validateActiveQualification(a.qualification[source]);
    assert.equal(q.source, source);
  }
  const eligible = sources.filter((source) => a.qualification[source].eligible);
  assert.deepEqual(Object.keys(a.checks).sort(), eligible.sort());
  for (const source of eligible) {
    const c = a.checks[source]; assert.equal(c.workload, workload); assert.equal(c.source, source);
    assert.equal(c.jsonRecords, 500); assert.equal(c.pages, 264); assert.equal(c.profiles.length, 12);
    assert.deepEqual(c.profiles.map((p) => [p.locale, p.javaScriptEnabled, p.mobile, p.passed]), locales.flatMap((l) => [false, true].flatMap((j) => [false, true].map((m) => [l, j, m, true]))));
    if (source === "api") assert.deepEqual(c.upstream, { readsPerRequest: 1, uncachedPage: true, uncachedJson: true, jsonReserialized: true, errors: true });
  }
  if (!admitted(a)) {
    assert.deepEqual(a.runs, {}, "an excluded candidate cannot have load runs");
    assert.deepEqual(a.phases, {}, "an excluded candidate cannot have aggregates");
    return;
  }
  for (const field of ["runs", "phases"]) assert.deepEqual(Object.keys(a[field]).sort(), timedProfiles.map((p) => p.key).sort(), `unexpected/missing ${field} profiles`);
  for (const { key, source, locale, target } of timedProfiles) {
    const runs = a.runs[key];
    // Three passes, or fewer when the app stopped: the stop ends the profile (#1128).
    assert.ok(Array.isArray(runs) && runs.length >= 1 && runs.length <= 3); assert.deepEqual(runs.map((r) => r.pass), [1, 2, 3].slice(0, runs.length));
    assert.ok(runs.length === 3 || runs.at(-1).stopped, "a profile has fewer than three passes only when the app stopped");
    for (const run of runs) {
      assert.ok(!Object.hasOwn(run, "encoding"), "unexpected run encoding");
      assert.ok(!run.failed, "failed run contradicts complete status"); assert.equal(run.locale, locale);
      if (run.stopped !== undefined) { assert.equal(run, runs.at(-1), "no pass runs after the app stopped"); stopEvidence(run); }
      else assert.equal(run.complete, true);
      const runStart = time(run.startedAt), runEnd = time(run.finishedAt);
      assert.ok(runStart >= start && runEnd > runStart && runEnd <= end);
      const cold = run.cold, coldStart = time(cold.containerStartedAt), first = time(cold.first200At);
      assert.ok(coldStart >= runStart && first >= coldStart && first <= runEnd);
      assert.equal(cold.measuredBeforeReadinessOrWarmup, true);
      validateColdStart(cold, target === "json" ? "/api/marketplace/item_1" : `/marketplace/${locales[0]}/item_1`, s.options.startupTimeout);
      if (run.stopped?.phase !== "warmup") loadEvidence(run.warmup, s.options.warmup);
      if (!run.stopped) assert.deepEqual(Object.keys(run.phases).sort(), [...phases].sort(), "unexpected/missing run phases");
      for (const phase of Object.keys(run.phases)) {
        const p = run.phases[phase];
        loadEvidence(p, s.options.duration); statsEvidence(p); finite(p.perCpuSecond, Number.MIN_VALUE);
        assert.ok(Math.abs(p.perCpuSecond - p.requests / (p.cpuUsec / 1e6)) < 1e-6, "CPU efficiency contradicts raw counter");
        if (source === "api") { statsEvidence(p.upstream); assert.equal(p.upstream.highCpu, p.upstream.cpuAvgPct >= 80); }
        else assert.equal(p.upstream, null);
      }
    }
    assert.deepEqual(Object.keys(a.phases[key]).sort(), [...phases].sort(), "unexpected/missing aggregate phases");
    // The aggregate's stop mark, like its outcome count, must match the saved passes.
    for (const phase of phases) {
      const expected = stageAggregate(runs, phase, 3);
      assert.deepEqual(a.phases[key][phase], expected, "aggregate must match saved passes");
    }
  }
}

export const checkoutLimits = Object.freeze({
  upstream: "single Node process, even with a two-CPU quota; high upstream CPU can limit API-mode throughput; closed-loop VUs alone do not prove app saturation",
  cpuWindow: "cgroup v2 usage_usec before/after docker start -a of k6; includes small Docker command/idle windows, not only HTTP handler CPU",
});

export function validateSummary(s) {
  assert.equal(s.schema, resultSchema);
  assert.equal(s.evidenceVersion, evidenceVersion);
  assert.equal(s.workload, workload);
  assert.ok(!Object.hasOwn(s, "split"), "expected one Marketplace host");
  const args = [s.round, "--group", "localized-marketplace", ...(s.options.build ? ["--build"] : [])];
  for (const key of ["passes", "duration", "warmup", "rate", "startupTimeout"]) {
    args.push(key === "startupTimeout" ? "--startup-timeout" : `--${key}`, String(s.options[key]));
  }
  assert.deepEqual(s.options, parseArgs(args, inventory), "settings differ from the native runner's allowed options");
  assert.match(s.runId, new RegExp(`^marketplace-${s.round}-[a-f0-9]{10}$`));
  assert.deepEqual(s.measurement.profiles, timedProfiles, "timed profile matrix differs from the result schema");
  assert.match(s.commit, /^[a-f0-9]{40}$/); assert.equal(s.dirty, false);
  assert.equal(s.finishedCommit, s.commit); assert.equal(s.finishedDirty, false);
  assert.equal(s.complete, true); assert.equal(s.checksPassed, true);
  assert.deepEqual(s.failures, []); assert.deepEqual(s.cleanupFailures, []);
  const start = time(s.startedAt), end = time(s.finishedAt); assert.ok(end > start);
  assert.equal(s.measurement.encoding, acceptEncoding);
  assert.ok(!Object.hasOwn(s.measurement, "browserAcceptEncoding"), "unexpected encoding offer");
  assert.equal(s.measurement.fixedRate, s.options.rate);
  assert.deepEqual(s.measurement.appUpstreamSysctls, appUpstreamSysctls);
  assert.equal(s.measurement.appMemoryBytes, 2 ** 30); assert.equal(s.measurement.upstreamMemoryBytes, 512 * 2 ** 20);
  const cpus = cpuSettings(Object.fromEntries(["APP", "LOAD", "API"].map((role) => [`MARKETPLACE_${role}_CPUS`, s.measurement.cpus[role.toLowerCase()].cpuset])));
  assert.deepEqual(s.measurement.cpus, cpus);
  for (const [key, value] of Object.entries(checkoutLimits)) assert.ok(s.measurement[key] === value, "unexpected measurement description");
  assert.ok(typeof s.measurement.coldClock === "string" && s.measurement.coldClock.length > 0);
  hostEvidence(s.host, s.tools);
  const selected = s.options.apps;
  assert.deepEqual(Object.keys(s.apps).sort(), [...selected].sort());
  assert.equal(s.fixtureSha256, createHash("sha256").update(JSON.stringify(records())).digest("hex"));
  assert.equal(s.measurement.featureProfile, boundedFeatureProfile);
  assert.deepEqual(s.measurement.qualificationSettings, boundedQualificationSettings, "wrong bounded qualification settings");
  for (const app of selected) validateApp(s, s.apps[app], start, end);
  const measured = selected.filter((app) => admitted(s.apps[app]));
  assert.ok(measured.includes("corten") && measured.length > 1, "a group needs a feature-qualified Corten and peer");
  let last = start;
  for (const { pass, profile, app } of passPlan(s.options.passes, measured, timedProfiles, () => [])) {
    const run = s.apps[app].runs[profile.key][pass - 1];
    if (!run) continue; // validateApp permits a missing pass only after a stop.
    assert.ok(time(run.startedAt) >= last, "run windows overlap or differ from native serial pass plan");
    last = time(run.finishedAt);
  }
  return s;
}

export function report(s) {
  validateSummary(s);
  const candidates = s.options.apps;
  const apps = candidates.filter((a) => admitted(s.apps[a]));
  const lines = [`# Marketplace v2 ${s.round}`, "",
    `Commit: \`${s.commit}\`. Schema: \`${s.schema}\`. CPU: ${s.host.cpu} (online CPUs ${s.host.onlineCpus}).`,
    `Group: ${s.options.group}. Measured adapters: ${apps.join(", ")}. Omitted adapters were not tested; this is not a ranking of the full inventory.`,
    `Omitted adapters: ${inventoryApps.filter((a) => !candidates.includes(a)).join(", ") || "none"}.`, "",
    "Every number is the median [min-max] of three measured passes, not a confidence interval, except in a row marked stopped, which has fewer: of two passes each number is the lower of the two values in its column, of one pass that pass, with no range. Overlapping ranges do not establish a speed difference.",
    `Timed page requests rotate through ${locales.join("/")}; each source reports one combined result, not per-locale throughput. The cold page probe uses ${locales[0]}. JSON is locale-neutral and timed once per source/pass. Every measured adapter passes both sources and twelve browser profiles before any load.`,
    `Fixed load asks for ${s.options.rate} requests/second. Closed-loop 64/256-user results are observed throughput and latency, not proven maximum capacity. Warmup ${s.options.warmup}s; each phase ${s.options.duration}s. Every timed load request offers \`Accept-Encoding: ${acceptEncoding}\`, as current browsers do, without validators, and each app answers with the coding it chooses; the load does not record which. Feature qualification requires each measured adapter to compress pages and JSON when asked for \`br, gzip\`. The cold probe asks for identity encoding.`,
    "CPU % is sampled app-container usage (100% = one core). CPU us/request and requests/CPU-second use counted whole-container cgroup CPU, not instructions or handler-only time. CPU % and steady memory average the central 15%-95% of samples; peak memory is the sampled maximum, not an unsampled high-water mark.",
    "These load results do not measure browser interactivity, bytes, build cost or instructions.",
    "A stage marked * is the app's measured outcome under this profile: some requests got an answer other than 200 or timed out (10 s), or the fixed rate could not be started. It is recorded, not retried, and the later phases still ran. Its req/s, latency percentiles and requests/CPU-second count every request sent, failed ones included.",
    "A stage marked (stopped: n of 3 passes) is also the app's outcome: its container exited or was OOM-killed during a load phase (warmup included), and the line below the table says when. That profile's later phases and passes were not run, so the stage's numbers come from the n passes before the stop, or none. A 200 of the wrong content type, an app that stopped during its cold start or before a phase began, or an upstream error fails the run instead."];
  const cell = (r, digits = 2) => `${r.median.toFixed(digits)} [${r.min.toFixed(digits)}-${r.max.toFixed(digits)}]`;
  const label = (v) => v.replace(/\|/g, "\\|").replace(/[\r\n]+/g, " ");
  lines.push("", `Feature contract: ${s.measurement.featureProfile}. Candidates are not a current speed ranking. ETag/conditional GET and downstream readiness are not required by this workload, and are not claimed equivalent. Logging remains native, not normalized.`,
    "", "Connection-flood resistance: not measured.",
    "The bounded gate also does not assess incomplete request headers, oversized requests or downstream deadlines.",
    "", "## Feature Qualification", "", "| Candidate | Result | Missing required work |", "|---|---|---|");
  for (const app of candidates) {
    const a = s.apps[app];
    const missing = sources.flatMap((source) => a.qualification[source].missing.map((k) => `${source}: ${k}`));
    lines.push(`| ${app} | ${admitted(a) ? "admitted" : "excluded, not timed"} | ${missing.join("; ") || "none"} |`);
  }
  lines.push("", "HTTP-source app containers: outbound ports 1024–65535 and TCP TIME_WAIT reuse enabled in their private network namespaces; fixture-source app settings unchanged.");
  const warnings = [];
  if (s.options.duration < 60) warnings.push(`Short ${s.options.duration}s phase windows (${s.options.warmup}s warmup): variability and sampling limits matter; not comparable to manual 60s phases with 30s warmup.`);
  if (Object.values(s.measurement.cpus).some((c) => !c.cpuset)) warnings.push("CPU quotas without disjoint pinning do not prove CPU isolation.");
  for (const warning of warnings) lines.push("", `Warning: ${warning}`);
  const rows = apps.map((app) => ({ app, a: s.apps[app] }));
  for (const locale of new Set(timedProfiles.map((p) => p.locale))) {
    lines.push("", `## ${locale === "rotating" ? `Rotating pages (${locales.join("/")})` : locale ?? "Locale-neutral JSON"}`);
    for (const { key, source } of timedProfiles.filter((p) => p.locale === locale)) {
      const sourceName = source === "fixture" ? "Memory source" : "HTTP source";
      // The cold probe asks for identity encoding and the load offers a browser's codings; the
      // headings carry that into published tables, which keep no prose.
      lines.push("", `### ${sourceName} · Identity offer`);
      lines.push("", "#### Cold start", "", `Docker-host container StartedAt to first complete HTTP 200, before readiness/warmup; not process-exec or browser-interactive time.`, "",
        `| Framework | First 200 from container start ms | Successful request ms |`, `|---|---:|---:|`);
      for (const { a } of rows) {
        const runs = a.runs[key], cold = aggregateCold(runs);
        const mark = stoppedMark(runs.length, 3);
        lines.push(`| ${label(a.label)}${mark} | ${cell(cold.first200MsFromContainerStart)} | ${cell(cold.successfulRequestMs)} |`);
      }
      for (const { app, a } of rows) for (const r of a.runs[key]) if (r.warmup?.appOutcome) lines.push("", `App outcome in warmup (not measured): ${app} ${key} pass ${r.pass}: ${outcomeText(r.warmup)}.`);
      lines.push("", `### ${sourceName} · Browser offer`);
      for (const phase of phases) {
        lines.push("", `#### ${phase === "fixed" ? `Fixed ${s.options.rate} req/s` : `${phase === "sat64" ? 64 : 256}-user closed loop`}`, "",
          `| Framework | req/s | p50 ms | p95 ms | p99 ms | CPU % | CPU us/request | Steady MiB | Peak MiB | Requests/CPU-second | Failed % |`,
          `|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|`);
        for (const { a } of rows) {
          const p = a.phases[key][phase];
          const mark = (p.appOutcomes ? ` * (${p.appOutcomes} of ${p.passes} passes)` : "") + (p.stopped ? stoppedMark(p.passes, p.asked) : "");
          const metrics = ["rps", "p50", "p95", "p99", "cpuAvgPct", "cpuPerRequestUsec", "memAvgMiB", "memMaxMiB", "perCpuSecond"];
          const failed = p.passes ? { median: p.failedRate.median * 100, min: p.failedRate.min * 100, max: p.failedRate.max * 100 } : null;
          lines.push(`| ${label(a.label)}${mark} | ${p.passes ? `${metrics.map((metric) => cell(p[metric])).join(" | ")} | ${cell(failed)}` : Array(metrics.length + 1).fill("-").join(" | ")} |`);
        }
        for (const { app, a } of rows) {
          const p = a.phases[key][phase];
          if (p.stopped) lines.push("", `App stopped: ${app} ${key} ${phase}: ${stopText(p.stopped)}. The profile's later phases and passes were not run; this stage has ${p.passes} of ${p.asked} passes.`);
        }
        for (const { app, a } of rows) for (const r of a.runs[key]) {
          const p = r.phases[phase];
          if (!p) continue;
          if (p.appOutcome) lines.push("", `App outcome: ${app} ${key} ${phase} pass ${r.pass}: ${outcomeText(p)}.`);
          if (p.upstream?.highCpu) lines.push("", `Warning: ${app} ${key} ${phase} pass ${r.pass}: busy single-process upstream (${p.upstream.cpuAvgPct.toFixed(1)}% of one core); upstream may limit throughput.`);
          if (phase !== "fixed" && p.cpuAvgPct < 95) lines.push("", `Warning: ${app} ${key} ${phase} pass ${r.pass}: app CPU ${p.cpuAvgPct.toFixed(1)}%; saturation not demonstrated.`);
        }
      }
    }
  }
  lines.push("", "## Limits", "", s.measurement.upstream, s.measurement.cpuWindow);
  return lines.join("\n") + "\n";
}
