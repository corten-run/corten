// Small synthetic round for portable producer tests. Never native qualification.
import { createHash } from "node:crypto";
import { allApps, catalogPeers } from "../fullstack/inventory.mjs";
import { cpuSettings, expectedPageChecks, expectedDocumentHeaderPaths, parseArgs, phases } from "./contract.mjs";
import { groupDescriptor, groupResultSchema, qualificationIdentity, timingPlan } from "./group.mjs";
import { records } from "./fixtures.mjs";
import { timedFixture } from "./timed-fixture.mjs";
import { checkerImage, upstreamImage } from "./raw.mjs";
import { stdoutReceipt } from "./check.mjs";
import { k6Image, k6Provenance } from "../load-tool.mjs";
import { apparatus, digest } from "./apparatus.mjs";

export function syntheticDocumentHeaders(catalog, source) {
  return expectedDocumentHeaderPaths(catalog, source).map((path) => ({ path, status: 200,
    headers: Object.entries({ "content-type": "text/html; charset=utf-8",
      "content-security-policy": "default-src 'self'; frame-ancestors 'none'",
      "x-content-type-options": "nosniff", "referrer-policy": "origin, no-referrer",
      "cross-origin-opener-policy": "same-origin", "permissions-policy": "geolocation=()", "cache-control": "no-store" })
      .map(([name, value]) => ({ name, value })) }));
}
export function workerRound(failure = null, { wideGenerator = false } = {}) {
  const files = new Map(), put = (key, value) => files.set(key, typeof value === "string" ? value : JSON.stringify(value));
  const reader = { readText(key) { if (!files.has(key)) throw Object.assign(new Error(`missing ${key}`), { missing: true }); return files.get(key); },
    readJson: (key) => JSON.parse(reader.readText(key)) };
  const group = groupDescriptor("catalog-page"), commit = "a".repeat(40), imageId = `sha256:${"b".repeat(64)}`;
  const options = parseArgs(["c1", "--group", "catalog-page", "--passes", "1", "--duration", "3", "--warmup", "2", "--build"], { ...allApps, ...catalogPeers });
  options.apps = group.apps;
  const catalog = records(), fixture = JSON.stringify(catalog) + "\n", fixtureSha256 = digest(fixture);
  const summary = { schema: groupResultSchema, group, options, workload: "catalog-v1", round: "c1", runId: "catalog-c1-test", commit,
    commitAfter: commit, dirty: false, dirtyAfter: false, complete: true, checksPassed: true, failures: [], cleanupFailures: [],
    startedAt: "2026-11-07T16:00:00Z", finishedAt: "2026-11-07T22:00:00Z", fixtureSha256,
    apparatusPreflight: "passed", measurement: { encoding: "identity", fixedRate: options.rate, cpus: cpuSettings({}),
      leanProfile: { name: "catalog-lean", apps: group.apps }, apparatus, upstreamMemoryBytes: 512 * 2 ** 20, appMemoryBytes: 2 ** 30 }, apps: {},
    tools: { upstream: { image: upstreamImage, imageId }, checker: { image: checkerImage, imageId },
      k6: k6Provenance({ Id: imageId, RepoDigests: [k6Image], Os: "linux", Architecture: "amd64" }, "k6 v2.4.0 (synthetic)") } };
  if (wideGenerator) {
    summary.measurement.loadLayout = "c16-generator-v1";
    summary.measurement.cpus = cpuSettings({ CATALOG_APP_CPUS: "1", CATALOG_API_CPUS: "2-3", CATALOG_LOAD_CPUS: "4-15" }, summary.measurement.loadLayout);
  }
  const check = { jsonRecords: 500, pages: expectedPageChecks(catalog), profiles: [false, true].flatMap((javaScriptEnabled) =>
    ["desktop-light", "desktop-dark", "phone-light", "phone-dark"].map((profile) => ({ profile, javaScriptEnabled, forms: true, related: true, styles: true }))),
    upstream: { readsPerRequest: 1, uncachedPage: true, uncachedJson: true, jsonReserialized: true, errors: true } };
  for (const app of group.apps) {
    const entry = summary.apps[app] = { imageId, imageBytes: 1234, checks: {}, runs: {}, phases: {} };
    for (const source of group.sources) {
      const native = { ...structuredClone(check), documentHeaders: syntheticDocumentHeaders(catalog, source) };
      entry.checks[source] = { ...native, qualification: qualificationIdentity(group, app, source, imageId) };
      put(`${source}/${app}/checks.json`, native);
      put(`${source}/${app}/checks.log`, stdoutReceipt(native));
    }
  }
  for (const { app, pass, ...profile } of timingPlan(options)) {
    const raw = `${profile.source}/${app}/p${pass}-page`;
    const cold = { path: "/catalog/record_1", first200At: "2026-11-07T16:00:00.200Z", successfulRequestMs: 2, bytes: 1000, attempts: 2,
      containerStartedAt: "2026-11-07T16:00:00Z", first200MsFromContainerStart: 200, measuredBeforeReadinessOrWarmup: true,
      clock: "Docker host wall clock; container start, not process exec; polling interval 10ms" };
    summary.apps[app].runs[`${profile.source}-page`] = [{ pass, evidence: { app, ...profile, imageId }, cold, complete: true, phases: {} }];
    put(`${raw}/container.json`, { id: createHash("sha256").update(raw).digest("hex"), imageId, source: profile.source, runId: summary.runId,
      quotaNanoCpus: 1e9, cpuset: summary.measurement.cpus.app.cpuset ?? "", memoryBytes: 2 ** 30 }); put(`${raw}/app.log`, "");
  }
  return timedFixture({ files, put, reader, summary, commit }, failure);
}
