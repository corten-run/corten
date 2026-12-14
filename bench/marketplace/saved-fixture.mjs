// Synthetic saved evidence for validator tests only, never benchmark results.
import { createHash } from "node:crypto";
import { locales, workload } from "./contract.mjs";
import { checkoutLimits } from "./report.mjs";
import { evidenceVersion } from "./raw-contract.mjs";
import { records } from "./fixtures.mjs";
import { selectedApps } from "../workloads/registry.mjs";
import { acceptEncoding, appUpstreamSysctls, cpuSettings, passPlan, resultSchema, sources, stageAggregate, timedProfiles } from "./run-contract.mjs";
import { admitted, boundedFeatureProfile, boundedQualificationSettings, produceBoundedQualification } from "./feature-contract.mjs";
import { boundedQualificationProbes } from "./qualification-fixture.mjs";

export function summaryFixture(commit = "a".repeat(40)) {
  const group = "localized-marketplace", apps = selectedApps(group);
  const measured = apps.slice(0, 3);
  const s = { schema: resultSchema, evidenceVersion, workload, round: "w1", runId: "marketplace-w1-0123456789", commit, dirty: false,
    finishedCommit: commit, finishedDirty: false, complete: true, checksPassed: true, failures: [], cleanupFailures: [],
    startedAt: "2026-01-01T00:00:00.000Z", finishedAt: "2026-01-01T02:00:00.000Z",
    options: { round: "w1", build: true, group,
      apps, checkOnly: false, passes: 3, duration: 15, warmup: 10, rate: 150, startupTimeout: 120 },
    apps: {}, host: { cpu: "Synthetic, not measured", onlineCpus: "0-7" },
    tools: Object.fromEntries(["upstream", "checker", "k6"].map((k) => [k, { imageId: `sha256:${"b".repeat(64)}` }])),
    fixtureSha256: createHash("sha256").update(JSON.stringify(records())).digest("hex"),
    measurement: { profiles: timedProfiles, cpus: cpuSettings({ MARKETPLACE_APP_CPUS: "1", MARKETPLACE_API_CPUS: "2-3", MARKETPLACE_LOAD_CPUS: "4-7" }),
      encoding: acceptEncoding, appUpstreamSysctls, fixedRate: 150, appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20,
      ...checkoutLimits, coldClock: "Synthetic", featureProfile: boundedFeatureProfile,
      qualificationSettings: boundedQualificationSettings } };
  for (const app of apps) {
    const a = s.apps[app] = { label: app, imageId: `sha256:${"b".repeat(64)}`, builtCommit: commit, builtDirty: false, checks: {}, runs: {}, phases: {},
      qualification: Object.fromEntries(sources.map((source) => {
        const probes = boundedQualificationProbes(source);
        if (!measured.includes(app)) delete probes.page.headers["content-security-policy"];
        return [source, produceBoundedQualification(probes, source)];
      })) };
    if (!admitted(a)) continue;
    for (const source of sources) a.checks[source] = { workload, source, jsonRecords: 500, pages: 264,
      profiles: locales.flatMap((locale) => [false, true].flatMap((javaScriptEnabled) => [false, true].map((mobile) => ({ locale, javaScriptEnabled, mobile, passed: true })))),
      upstream: source === "api" ? { readsPerRequest: 1, uncachedPage: true, uncachedJson: true, jsonReserialized: true, errors: true } : null };
    for (const row of timedProfiles) {
      const { key, source, locale, target } = row;
      const metric = { rps: 100, p50: 1, p95: 2, p99: 3, failed: 0, failedRate: 0, dropped: 0, checksFailed: 0, appOutcome: false };
      const stats = { cpuUsec: 1000000, samples: 3, cpuAvgPct: 100, cpuMaxPct: 110, memAvgMiB: 10, memMaxMiB: 11 };
      a.runs[key] = [1, 2, 3].map((pass) => ({ pass, locale, complete: true,
        cold: { containerStartedAt: "2026-01-01T00:02:00.000Z", first200At: "2026-01-01T00:02:01.000Z", first200MsFromContainerStart: 1000,
          measuredBeforeReadinessOrWarmup: true, path: target === "json" ? "/api/marketplace/item_1" : `/marketplace/${locales[0]}/item_1`, attempts: 1, bytes: 100, successfulRequestMs: 1 },
        warmup: { ...metric, requests: 1000 },
        phases: Object.fromEntries(["fixed", "sat64", "sat256"].map((p) => [p, { ...metric, ...stats, requests: 1000 + pass, rps: (1000 + pass) / s.options.duration, perCpuSecond: 1000 + pass,
          upstream: source === "api" ? { ...stats, highCpu: true, interpretation: "single-process upstream; a busy API may be the throughput limit, not the app" } : null }])) }));
      a.phases[key] = Object.fromEntries(["fixed", "sat64", "sat256"].map((p) => [p, stageAggregate(a.runs[key], p, 3)]));
    }
  }
  let clock = Date.parse("2026-01-01T00:05:00.000Z");
  for (const { pass, profile, app } of passPlan(s.options.passes, measured, timedProfiles, () => [])) {
    const run = s.apps[app].runs[profile.key].find((r) => r.pass === pass);
    run.startedAt = new Date(clock).toISOString(); run.finishedAt = new Date(clock + 70000).toISOString();
    run.cold.containerStartedAt = new Date(clock + 2000).toISOString(); run.cold.first200At = new Date(clock + 3000).toISOString();
    clock += 75000;
  }
  return s;
}
