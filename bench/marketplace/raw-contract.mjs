// Retained Docker/k6 observations. This is evidence replay, not image attestation.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { runtimeImageId, validRuntimeObservation } from "../catalog/apparatus.mjs";
import { locales } from "./contract.mjs";
import { boundedDeadlineMs, boundedResponseBytes } from "./feature-contract.mjs";
import { appUpstreamSysctls, readLoadSummary } from "./run-contract.mjs";

export const evidenceVersion = "marketplace-raw/v3";
export const maxStatsSamples = 1000;
export const ownerLabel = "run.corten.marketplace";
export const runtimeObservationsFile = "runtime-observations.json";
export const runtimeObservationsSchema = "marketplace-runtime-observations/v1";
export const nodeImage = "node:26.14.0-trixie-slim@sha256:0266f6c9d930c7e62881a56f737231ea23fc02b0e96703da0784a09032f71389";
export { k6Image } from "../load-tool.mjs";
export const upstreamInterpretation = "single-process upstream; a busy API may be the throughput limit, not the app";
export const browserAcceptEncoding = "gzip, deflate, br, zstd";
export const codingCategories = ["identity", ...browserAcceptEncoding.split(", "), "unsupported"];
const codingPrefix = "marketplace_coding_";

function fields(value, keys) {
  return value !== null && typeof value === "object" && !Array.isArray(value)
    && Object.keys(value).length === keys.length && keys.every((key) => Object.hasOwn(value, key));
}

// Versions in the timed summary are normalized observations, not build or host versions.
export function verifyAppRuntimeObservation(app, image, observation) {
  assert.ok(runtimeImageId(image) && validRuntimeObservation(observation, app, image),
    "Marketplace runtime observation fields or image binding differ");
}
function runtimeTime(value) {
  if (typeof value !== "string") return NaN;
  const ms = Date.parse(value);
  return Number.isFinite(ms) && new Date(ms).toISOString() === value ? ms : NaN;
}
export function verifyRuntimeObservations(receipt, summary, { lastRunEnd, cleanupStart }) {
  assert.ok(fields(receipt, ["schema", "commit", "runId", "startedAt", "finishedAt", "apps"])
    && receipt.schema === runtimeObservationsSchema && receipt.commit === summary.commit
    && receipt.runId === summary.runId, "Marketplace runtime observation envelope differs");
  const started = runtimeTime(receipt.startedAt), finished = runtimeTime(receipt.finishedAt);
  assert.ok(started >= runtimeTime(lastRunEnd) && started <= finished && finished <= runtimeTime(cleanupStart),
    "Marketplace runtime observations must follow load and precede final cleanup");
  const apps = summary.options.apps;
  assert.ok(apps.length > 0 && new Set(apps).size === apps.length && fields(receipt.apps, apps),
    "Marketplace runtime observation inventory differs");
  for (const app of apps) {
    const row = receipt.apps[app], image = summary.apps[app].imageId;
    assert.ok(fields(row, ["imageId", "observation"]) && row.imageId === image, "Marketplace runtime observation image binding differs");
    verifyAppRuntimeObservation(app, image, row.observation);
  }
  return receipt.apps;
}
function observedCodings(counts) {
  assert.ok(fields(counts, codingCategories), "missing or unexpected response coding categories");
  assert.ok(codingCategories.every((key) => Number.isSafeInteger(counts[key]) && counts[key] >= 0), "invalid response coding count");
  const sum = codingCategories.reduce((n, key) => n + counts[key], 0);
  assert.ok(Number.isSafeInteger(sum), "invalid response coding total");
  return sum;
}
export function validateCodingCoverage({ codingCounts, unobserved200s }, served) {
  const observed = observedCodings(codingCounts);
  assert.ok(Number.isSafeInteger(unobserved200s) && unobserved200s >= 0 && unobserved200s === served - observed,
    "declared coding counts and unobserved successes must partition HTTP 200s");
}
export function readLoadWithCoding(summary, browser) {
  const traffic = readLoadSummary(summary);
  const metricNames = Object.keys(summary.metrics).filter((key) => key.startsWith(codingPrefix));
  assert.ok(metricNames.every((key) => browser && codingCategories.includes(key.slice(codingPrefix.length))), "unexpected response coding metric");
  if (!browser) return { traffic };
  const codingCounts = Object.fromEntries(codingCategories.map((key) => {
    const name = codingPrefix + key;
    // k6 omits unsampled counters. Do not assign any unobserved success to a category.
    if (!Object.hasOwn(summary.metrics, name)) return [key, 0];
    const metric = summary.metrics[name];
    assert.ok(metric && typeof metric === "object" && !Array.isArray(metric) &&
      (!Object.hasOwn(metric, "type") || metric.type === "counter"), "wrong response coding metric type");
    const values = Object.hasOwn(metric, "values") ? metric.values : metric;
    assert.ok(values && typeof values === "object" && !Array.isArray(values) && Number.isFinite(values.rate) && values.rate >= 0,
      "invalid response coding counter");
    return [key, values.count];
  }));
  const served = traffic.requests - traffic.failed;
  const observed = observedCodings(codingCounts);
  assert.ok(observed <= served, "coding counts exceed HTTP 200s");
  // The producer adds its sole coding counter before the status check. All
  // completed iterations have both checks; a checked 200 cannot lack a
  // coding sample. The ordinary reader already bounds unfinished work by VUs.
  const checked200s = summary.root_group.checks["marketplace status 200"].passes;
  const iterations = summary.metrics.iterations;
  const unfinished = traffic.requests - (iterations.values ?? iterations).count;
  const unobserved200s = served - observed;
  assert.ok(unobserved200s <= Math.min(served - checked200s, unfinished), "coding counts do not cover checked HTTP 200s");
  return { traffic, coding: { codingCounts, unobserved200s } };
}

// A bounded pair per route: declared coding and entity length, not a decode or timed total.
export function validateEncodingSamples(value) {
  assert.ok(fields(value, ["schema", "item", "browserAcceptEncoding", "samples"]) &&
    value.schema === "marketplace-encoding-samples/v1" && value.item === "item_1" && value.browserAcceptEncoding === browserAcceptEncoding,
  "invalid encoding sample envelope");
  assert.ok(Array.isArray(value.samples) && value.samples.length === locales.length + 1, "missing or extra encoding samples");
  for (const [i, locale] of [...locales, null].entries()) {
    const row = value.samples[i];
    assert.ok(fields(row, ["target", "locale", "identity", "browser"]) && row.locale === locale && row.target === (locale === null ? "json" : "page"),
      "wrong encoding sample case");
    for (const variant of ["identity", "browser"]) {
      const reading = row[variant];
      assert.ok(fields(reading, ["coding", "codedBodyBytes"]) &&
        (variant === "identity" ? reading.coding === "identity" : codingCategories.includes(reading.coding) && reading.coding !== "unsupported"),
      "unsupported sampled content coding");
      assert.ok(Number.isSafeInteger(reading.codedBodyBytes) && reading.codedBodyBytes > 0 && reading.codedBodyBytes <= boundedResponseBytes,
        "invalid sampled coded entity size");
    }
  }
}
export const encodingSampleWindowMs = 8 * boundedDeadlineMs + 1000;
const environment = ["MARKETPLACE_SOURCE", "MARKETPLACE_FIXTURE_PATH", "API_BASE", "PORT", "HOSTS", "PROFILE", "MAX_CONNECTIONS", "LOCALE", "BASE", "TARGET", "DURATION", "MODE", "RATE", "VUS"];

// Keep only the benchmark's explicit controls, never arbitrary image environment values.
export function containerReceipt(i) {
  const env = Object.fromEntries(i.Config.Env.map((s) => [s.slice(0, s.indexOf("=")), s.slice(s.indexOf("=") + 1)]).filter(([k]) => environment.includes(k)));
  const configured = i.HostConfig.Sysctls ?? {};
  const socketKeys = Object.keys(appUpstreamSysctls).filter((key) => Object.hasOwn(configured, key));
  const recordSockets = env.MARKETPLACE_SOURCE === "api" || (env.MARKETPLACE_SOURCE === "fixture" && socketKeys.length > 0);
  return { id: i.Id, name: i.Name.replace(/^\//, ""), imageId: i.Image, image: i.Config.Image,
    env, ...(recordSockets ? { appUpstreamSysctls: Object.fromEntries(socketKeys.map((key) => [key, configured[key]])) } : {}),
    cmd: i.Config.Cmd ?? null, entrypoint: i.Config.Entrypoint ?? null, owner: i.Config.Labels?.[ownerLabel], state: i.State,
    memoryBytes: i.HostConfig.Memory, nanoCpus: i.HostConfig.NanoCpus, cpuPeriod: i.HostConfig.CpuPeriod, cpuQuota: i.HostConfig.CpuQuota,
    cpuset: i.HostConfig.CpusetCpus, network: i.HostConfig.NetworkMode, ulimits: i.HostConfig.Ulimits,
    mounts: i.Mounts.map((m) => ({ type: m.Type, name: m.Name, source: m.Source, destination: m.Destination, readOnly: !m.RW })) };
}
export function imageReceipt(i) {
  assert.ok(i?.Config && typeof i.Config === "object" && !Array.isArray(i.Config), "image configuration missing");
  return { id: i.Id, bytes: i.Size, labels: Object.fromEntries(Object.entries(i.Config.Labels ?? {}).filter(([k]) => k.startsWith("run.corten.marketplace."))),
    cmd: i.Config.Cmd ?? null, entrypoint: i.Config.Entrypoint ?? null, repoDigests: i.RepoDigests ?? [] };
}
// An absent local object is a failure, never an invitation to fetch. Ignore inherited Git
// redirection/replacement/configuration variables, and bound both output and elapsed time.
function gitObject(args, maxBuffer) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^GIT_/i.test(k)));
  Object.assign(env, { GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1", GIT_OPTIONAL_LOCKS: "0", GIT_TERMINAL_PROMPT: "0",
    GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: process.platform === "win32" ? "NUL" : "/dev/null" });
  return execFileSync("git", ["-c", "protocol.allow=never", ...args],
    { cwd: fileURLToPath(new URL("../../", import.meta.url)), env, encoding: "utf8", timeout: 10000, maxBuffer, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
}
export function sourceTree(commit) {
  assert.match(commit, /^[a-f0-9]{40}$/);
  const text = gitObject(["cat-file", "commit", commit], 4 * 2 ** 20);
  const tree = /^tree ([a-f0-9]{40})\n/.exec(text)?.[1];
  assert.ok(tree, "local source commit has no tree");
  return tree;
}

// run.mjs takes its schema from this export. Read the measured tree's literal,
// not a saved copy or the working tree; never execute the committed module.
export function producerSchema(tree, options) { return producerEvidence(tree, options).schema; }
export function producerEvidence(tree, { browserRows = false } = {}) {
  assert.match(tree, /^[a-f0-9]{40}$/);
  const limit = 64 * 1024;
  const entry = gitObject(["ls-tree", "-lz", tree, "--", "bench/marketplace/run-contract.mjs"], 1024);
  const blob = /^100(?:644|755) blob ([a-f0-9]{40}) +([0-9]+)\tbench\/marketplace\/run-contract\.mjs\0$/.exec(entry);
  assert.ok(blob && Number(blob[2]) > 0 && Number(blob[2]) <= limit, "measured producer schema source absent, nonregular or oversized");
  const source = gitObject(["cat-file", "blob", blob[1]], limit);
  assert.equal(Buffer.byteLength(source), Number(blob[2]), "measured producer schema source size differs");
  const declarations = source.split(/^[ \t]*export\s+const\s+resultSchema\b/m);
  const literal = declarations.length === 2 && /^\s*=\s*(["'])(marketplace-results\/v[56])\1\s*;/.exec(declarations[1]);
  assert.ok(literal, "unrecognized or ambiguous measured producer schema");
  const marker = source.split(/^[ \t]*export\s+const\s+recordRuntimeObservations\b/m);
  assert.ok(marker.length === 1 || (marker.length === 2 && /^\s*=\s*true\s*;/.test(marker[1])),
    "unrecognized or ambiguous measured runtime observation requirement");
  const runtimeObservations = marker.length === 2;
  const socketMarker = source.split(/^[ \t]*export\s+const\s+recordAppUpstreamSysctls\b/m);
  assert.ok(socketMarker.length === 1 || (socketMarker.length === 2 && /^\s*=\s*true\s*;/.test(socketMarker[1])),
    "unrecognized or ambiguous measured app upstream socket requirement");
  const upstreamSysctls = socketMarker.length === 2;
  if (browserRows) {
    const browserDeclarations = source.split(/^[ \t]*export\s+const\s+browserRowsSchema\b/m);
    assert.ok(literal[2] === "marketplace-results/v6" && browserDeclarations.length === 2 &&
      /^\s*=\s*(["'])marketplace-results\/v7\1\s*;/.test(browserDeclarations[1]), "measured producer does not declare v7");
    assert.match(gitObject(["ls-tree", "-lz", tree, "--", "bench/marketplace/load-browser.js"], 1024),
      /^100(?:644|755) blob [a-f0-9]{40} +[1-9][0-9]*\tbench\/marketplace\/load-browser\.js\0$/, "measured browser load script absent or nonregular");
    return { schema: "marketplace-results/v7", runtimeObservations, upstreamSysctls };
  }
  return { schema: literal[2], runtimeObservations, upstreamSysctls };
}
export function loadCommand(profile) {
  return ["run", "--quiet", "--summary-export", "/tmp/marketplace-summary.json",
    profile.encoding === "browser" ? "/bench/marketplace/load-browser.js" : "/bench/marketplace/load.js"];
}
export function loadEnvironment(s, profile, phase, name) {
  return { ...(profile.target === "page" ? { LOCALE: profile.locale } : {}), BASE: `http://${name}:8080`, TARGET: profile.target,
    DURATION: `${phase === "warmup" ? s.options.warmup : s.options.duration}s`, MODE: phase === "fixed" ? "fixed" : "closed",
    RATE: String(s.options.rate), VUS: String(phase === "sat256" ? 256 : phase === "warmup" ? 32 : 64) };
}

// Called after the engine clock, native counter rates, request/check coverage
// and schema-specific profile have been checked. These counters mark selections
// before the GET, not successes: a 503, timeout or app stop is not a missing locale.
export function validateLocaleCounters(profile, metrics, elapsedMs, seconds, env) {
  const names = locales.map((locale) => `marketplace_locale_${locale.replace("-", "_")}`);
  const rotating = profile.target === "page" && profile.locale === "rotating";
  for (const name of Object.keys(metrics).filter((n) => n.startsWith("marketplace_locale_"))) {
    assert.ok(rotating && names.includes(name), `unexpected locale counter ${name}`);
  }
  if (!rotating) return;
  const metric = (name) => metrics[name]?.values ?? metrics[name];
  const counts = names.map((name) => {
    if (!Object.hasOwn(metrics, name)) return 0; // k6 may omit an unsampled Counter
    const count = metric(name)?.count;
    assert.ok(Number.isSafeInteger(count) && count >= 0 && (!Object.hasOwn(metrics[name], "type") || metrics[name].type === "counter"), `invalid locale counter ${name}`);
    return count;
  });
  const selected = counts.reduce((a, b) => a + b, 0);
  const requests = metric("http_reqs").count, completed = metric("iterations").count;
  assert.ok(Number.isSafeInteger(selected) && selected >= requests, "locale selections do not cover HTTP requests");
  // Single local scenario, sequential iterationInTest starting at zero. Each
  // observed occurrence requires at least this many starts in the round robin.
  const starts = Math.max(...counts.map((n, i) => n ? (n - 1) * names.length + i + 1 : 0));
  // A normal graceful drain finishes every selection. At the actual 10s
  // gracefulStop cutoff, a VU can be interrupted before adding its Counter or
  // before HTTP emits its sample. Dropped arrival slots never start an iteration.
  const atCutoff = elapsedMs >= (seconds + 10) * 1000 - 1e-6;
  if (!atCutoff) {
    assert.equal(selected, requests, "locale selections differ from HTTP requests");
    assert.equal(starts, selected, "locale selections differ from the native rotation");
  } else {
    assert.ok(Number.isSafeInteger(starts) && starts - completed <= metric("vus_max").max, "interrupted locale rotation exceeds active VUs");
    if (env.MODE === "fixed") {
      const slots = Math.floor(Math.ceil(elapsedMs * 1e6 + 1) / Math.floor(1e9 / Number(env.RATE))) + 1;
      assert.ok(starts + (metric("dropped_iterations")?.count ?? 0) <= slots, "locale selections exceed arrival slots");
    }
  }
}
