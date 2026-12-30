import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { allApps, jsonPeers } from "../fullstack/inventory.mjs";
import { contractSha256, definition, registrySchema, selectedApps } from "../workloads/registry.mjs";
import { aggregate, cpuSettings as catalogCpus, phases } from "../catalog/contract.mjs";
import { records as catalogRecords } from "../catalog/fixtures.mjs";
import { records as marketplaceRecords } from "../marketplace/fixtures.mjs";
import { summarizeSamples } from "../catalog/stats.mjs";

export { aggregate, phases };
export const timedSchema = "json-api-results/v2";
export const scheduledProducerSchema = "json-api-producer/v3";
export const upstreamCommand = path => ["node", "--max-old-space-size=64", "/bench/json-api/upstream.mjs", path];
export const appUpstreamSocketPolicy = "wide-ports-tcp-tw-reuse-v1";
const clientSocketSysctls = Object.freeze({
  "net.ipv4.ip_local_port_range": "1024 65535",
  "net.ipv4.tcp_tw_reuse": "1",
});
export const clientSocketArgs = Object.freeze(Object.entries(clientSocketSysctls).flatMap(([key, value]) => ["--sysctl", `${key}=${value}`]));
export const apiWarmupMinIterationMs = 214;
export const nodeImage = "node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e";
export { k6Image } from "../load-tool.mjs";
export const sha256 = (value) => createHash("sha256").update(value).digest("hex");
export const payloads = Object.freeze({
  "catalog-v1": { path: "catalog", first: "record_1", fixture: "bench/catalog/fixtures/catalog.json", records: catalogRecords, errors: [503] },
  "marketplace-v2": { path: "marketplace", first: "item_1", fixture: "bench/marketplace/fixtures/marketplace.json", records: marketplaceRecords, errors: [302, 503] },
});
export function descriptor() {
  const group = "json-api";
  return { schema: "json-api-group/v1", registrySchema, group, contractSha256: contractSha256(group),
    apps: selectedApps(group), cases: structuredClone(definition(group).cases), targets: ["json"],
    payloads: Object.keys(payloads), sources: ["fixture", "api"], nativeProfile: "framework-default", encoding: "identity" };
}
export function parseArgs(args) {
  const [round, ...rest] = args;
  assert.match(round ?? "", /^j[1-9]\d*$/, "JSON rounds must be jN, without padding");
  const options = { round, group: null, apps: descriptor().apps, build: false, checkOnly: false,
    passes: 3, duration: 60, warmup: 30, rate: 150, startupTimeout: 120 };
  const numeric = { "--passes": ["passes", 1, 5], "--duration": ["duration", 1, 300], "--warmup": ["warmup", 1, 120],
    "--rate": ["rate", 1, 10000], "--startup-timeout": ["startupTimeout", 1, 300] };
  const seen = new Set();
  for (let i = 0; i < rest.length; i++) {
    const flag = rest[i]; assert.ok(!seen.has(flag), `duplicate option ${flag}`); seen.add(flag);
    if (flag === "--build") options.build = true;
    else if (flag === "--check-only") options.checkOnly = true;
    else if (flag === "--pace-api-warmup") options.paceApiWarmup = true;
    else if (flag === "--group") { options.group = rest[++i]; assert.equal(options.group, "json-api", "only --group json-api is supported"); }
    else if (numeric[flag]) {
      const [key, min, max] = numeric[flag], value = rest[++i], n = Number(value);
      assert.ok(/^\d+$/.test(value ?? "") && Number.isSafeInteger(n) && n >= min && n <= max, `${flag} must be ${min}..${max}`);
      options[key] = n;
    } else throw new Error(`unknown option ${flag}; app subsets/substitutions are not supported`);
  }
  assert.equal(options.group, "json-api", "explicit --group json-api is required");
  assert.ok(options.passes % 2 === 1, "--passes must be 1, 3 or 5");
  assert.ok(options.apps.every((app) => Object.hasOwn(allApps, app) || Object.hasOwn(jsonPeers, app)), "every registry member needs its own native inventory entry");
  return options;
}
export function cpuSettings(env) {
  return catalogCpus(Object.fromEntries(["APP", "LOAD", "API"].map((role) => [`CATALOG_${role}_CPUS`, env[`JSON_API_${role}_CPUS`]])));
}
export const route = (profile, id = payloads[profile.payload].first) => `/api/${payloads[profile.payload].path}/${id}`;
export function timingPlan(options) {
  const group = descriptor();
  assert.deepEqual(options.apps, group.apps, "exact registry selection required");
  assert.ok([1, 3, 5].includes(options.passes), "invalid timing pass count");
  // Same across-pass rotation as the native marketplace pass plan. Profiles stay
  // explicit and in registry order; only the app order within each pass rotates.
  return Array.from({ length: options.passes }, (_, i) => i + 1).flatMap((pass) => {
    const offset = Math.floor((pass - 1) * options.apps.length / options.passes);
    const apps = options.apps.slice(offset).concat(options.apps.slice(0, offset));
    return group.cases.flatMap((profile) => apps.map((app) => ({ app, pass, profile, stages: ["cold", "warmup", ...phases] })));
  });
}
export function identity(summary, app, profile) {
  return { app, ...profile, commit: summary.commit, imageId: summary.apps[app].images[profile.payload]?.imageId ?? null,
    contractSha256: summary.group.contractSha256, cpus: summary.measurement.cpus, nativeProfile: summary.group.nativeProfile };
}
export function buildPlan(app, payload) {
  assert.ok(descriptor().apps.includes(app) && Object.hasOwn(payloads, payload), "unknown native build");
  const context = app === "corten" ? "." : `bench/fullstack/apps/${app}`;
  return { context, dockerfile: app === "corten" ? `bench/${payloads[payload].path}/corten/Dockerfile` : `${context}/Dockerfile`,
    image: `cb-json-api-${payload}-${app}`, app, payload };
}
export function imageLabels(commit, dirty, app, payload) {
  return { "run.corten.json-api.commit": commit, "run.corten.json-api.dirty": String(dirty),
    "run.corten.json-api.contract": descriptor().contractSha256, "run.corten.json-api.app": app,
    "run.corten.json-api.payload": payload, "run.corten.json-api.profile": descriptor().nativeProfile };
}
export function verifyImage(image, commit, app, payload) {
  assert.match(image?.imageId ?? "", /^sha256:[0-9a-f]{64}$/, "missing immutable native image identity");
  assert.deepEqual(image.labels, imageLabels(commit, false, app, payload), "native image build provenance differs or is dirty");
  verifyImageExecution(image.execution);
}
export function verifyImageExecution(execution) {
  assert.ok(execution && typeof execution === "object" && !Array.isArray(execution), "image execution observation missing");
  assert.deepEqual(Object.keys(execution).sort(), ["Cmd", "Entrypoint"]);
  for (const value of [execution.Entrypoint, execution.Cmd]) assert.ok(value === null
    || Array.isArray(value) && value.every((s) => typeof s === "string" && !s.includes("\0")), "invalid image execution observation");
  const argv = [...(execution.Entrypoint ?? []), ...(execution.Cmd ?? [])];
  assert.ok(argv.length && argv[0].length, "image executable missing");
}
export function imageCommandEvidence(image) {
  assert.ok(image?.Config && typeof image.Config === "object" && !Array.isArray(image.Config), "image configuration missing");
  const execution = { Entrypoint: image.Config.Entrypoint ?? null, Cmd: image.Config.Cmd ?? null };
  verifyImageExecution(execution); return execution;
}
export function appArgs({ name, profile, imageId, network, upstream, fixtures, cpus }) {
  const p = payloads[profile.payload], prefix = p.path.toUpperCase();
  return ["--network", network, ...cpus.app.args, "--memory", "1g", "-p", "127.0.0.1::8080",
    "-v", `${fixtures}:/fixtures:ro`, "-e", `${prefix}_SOURCE=${profile.source}`, "-e", `${prefix}_FIXTURE_PATH=/fixtures/${p.path}.json`,
    "-e", `API_BASE=${upstream}`, "-e", "PROFILE=", "-e", "PORT=8080", "-e", `HOSTS=${name},localhost,127.0.0.1`,
    ...(profile.source === "api" ? clientSocketArgs : []), imageId];
}
export function runtimeContext(summary, profile) {
  const checkout = summary.host?.checkout;
  assert.ok(typeof checkout === "string" && /^(?:\/|[A-Za-z]:\/)/.test(checkout) && !checkout.endsWith("/"), "missing absolute runtime checkout");
  assert.match(summary.runId ?? "", new RegExp(`^json-api-${summary.round}-[a-f0-9]{10}$`), "missing runtime run identity");
  const p = payloads[profile.payload];
  return { checkout, runId: summary.runId, network: `${summary.runId}-net`, fixtureSource: `${checkout}/${p.fixture.slice(0, p.fixture.lastIndexOf("/"))}`,
    apiBase: `http://${summary.runId}-${p.path}-api:8080`, startupTimeout: summary.options.startupTimeout,
    nodeImageId: summary.tools?.node?.imageId, k6ImageId: summary.tools?.k6?.imageId,
    toolExecutions: summary.toolExecutions,
    // The opt-in c-16 layout records the cold probe's own CPUs (report.mjs checks that record); the default has none.
    ...(summary.measurement?.generatorPlacement === undefined ? {} : { coldProbe: summary.measurement.generatorPlacement.coldProbe }),
    runStartedAt: summary.startedAt, runFinishedAt: summary.finishedAt,
    appExecutions: Object.fromEntries(Object.entries(summary.apps ?? {}).map(([app, entry]) => [app, entry.images?.[profile.payload]?.execution])) };
}
function observedConfiguration(info, expected, context, role) {
  assert.ok(context?.fixtureSource && context?.apiBase && context?.network, "owned runtime context required");
  const env = {};
  for (const item of info.Config?.Env ?? []) {
    const at = item.indexOf("="), key = item.slice(0, at);
    const keys = role === "load" ? ["BASE", "PAYLOAD", "DURATION", "MODE", "RATE", "VUS", "K6_MIN_ITERATION_DURATION", "JSON_PROTOTYPE_OUTPUT"]
      : role === "upstream" ? ["NODE_OPTIONS", "CATALOG_FIXTURE_PATH"]
      : [`${payloads[expected.payload].path.toUpperCase()}_SOURCE`, `${payloads[expected.payload].path.toUpperCase()}_FIXTURE_PATH`, "API_BASE", "PROFILE"];
    if (keys.includes(key)) {
      assert.ok(!Object.hasOwn(env, key), "duplicate runtime environment key"); env[key] = item.slice(at + 1);
    }
  }
  const mounts = (info.Mounts ?? []).map((m) => ({ type: m.Type, source: m.Source?.replaceAll("\\", "/"), destination: m.Destination, writable: m.RW }))
    .sort((a, b) => a.destination.localeCompare(b.destination));
  return { name: info.Name, network: Object.keys(info.NetworkSettings?.Networks ?? {}).sort(),
    owner: info.Config?.Labels?.["run.corten.json-api"], mounts, ...(["app", "load"].includes(role) || role === "upstream" ? { env } : {}),
    ...(role === "app" ? { sysctls: info.HostConfig?.Sysctls ?? {} } : {}),
    entrypoint: info.Config?.Entrypoint ?? null, command: info.Config?.Cmd ?? null, path: info.Path, args: info.Args };
}
function expectedConfiguration(expected, context, role) {
  assert.ok(context?.fixtureSource && context?.apiBase && context?.network, "owned runtime context required");
  const p = payloads[expected.payload], prefix = p.path.toUpperCase();
  const mount = (source, destination) => ({ type: "bind", source, destination, writable: false });
  const names = { app: `${context.runId}-app`, upstream: `${context.runId}-${p.path}-api`, load: `${context.runId}-k6`, probe: `${context.runId}-app-probe` };
  const image = role === "app" ? context.appExecutions?.[expected.app] : context.toolExecutions?.[role === "load" ? "k6" : "node"];
  verifyImageExecution(image);
  const command = role === "app" ? image.Cmd
    : role === "upstream" ? upstreamCommand(p.path)
    : role === "probe" ? ["node", "/bench/json-api/cold.mjs", `http://${context.runId}-app:8080`, route(expected), String(context.startupTimeout)]
    : timedLoadCommand(context.load);
  const argv = [...(image.Entrypoint ?? []), ...(command ?? [])];
  return { name: `/${names[role]}`, network: [context.network], owner: context.runId,
    mounts: role === "app" ? [mount(context.fixtureSource, "/fixtures")]
      : [...(role === "upstream" ? [mount(context.fixtureSource, "/fixtures")] : []), mount(`${context.checkout}/bench`, "/bench")].sort((a, b) => a.destination.localeCompare(b.destination)),
    ...(role === "app" ? { env: { [`${prefix}_SOURCE`]: expected.source, [`${prefix}_FIXTURE_PATH`]: `/fixtures/${p.path}.json`, API_BASE: context.apiBase, PROFILE: "" } }
      : role === "load" ? { env: { BASE: `http://${context.runId}-app:8080`, PAYLOAD: expected.payload, DURATION: `${context.load.seconds}s`,
        MODE: context.load.mode, RATE: String(context.load.rate), VUS: String(context.load.vus),
        ...(context.load.minIterationDuration === undefined ? {} : { K6_MIN_ITERATION_DURATION: context.load.minIterationDuration }),
        ...(context.load.mode === "fixed" ? { JSON_PROTOTYPE_OUTPUT: "/tmp" } : {}) } }
      : role === "upstream" ? { env: {} } : {}),
    ...(role === "app" ? { sysctls: expected.source === "api" ? clientSocketSysctls : {} } : {}),
    entrypoint: image.Entrypoint, command, path: argv[0], args: argv.slice(1) };
}
export function runtimeReceipt(info, expected, context) {
  const observed = { containerId: info.Id, imageId: info.Image, source: expected.source, payload: expected.payload,
    memoryBytes: info.HostConfig?.Memory, quota: info.HostConfig?.NanoCpus / 1e9, cpuset: info.HostConfig?.CpusetCpus || null,
    configuration: observedConfiguration(info, expected, context, "app") };
  verifyRuntime(observed, expected, context); return observed;
}
export function verifyRuntime(observed, expected, context) {
  assert.match(observed?.containerId ?? "", /^[0-9a-f]{64}$/, "missing runtime container identity");
  const configuration = expectedConfiguration(expected, context, "app");
  assert.ok(isDeepStrictEqual(observed.configuration?.sysctls, configuration.sysctls),
    "runtime app namespace sysctls differ");
  assert.deepEqual(observed, { containerId: observed.containerId, imageId: expected.imageId, source: expected.source, payload: expected.payload,
    memoryBytes: 2 ** 30, quota: expected.cpus.app.quota, cpuset: expected.cpus.app.cpuset,
    configuration }, "runtime source/image/CPU/memory/mount/profile/routing differs");
}
export function participantReceipt(info, expected, context, role) {
  const observed = { role, containerId: info.Id, imageId: info.Image, memoryBytes: info.HostConfig?.Memory,
    quota: info.HostConfig?.NanoCpus / 1e9, cpuset: info.HostConfig?.CpusetCpus || null, configuration: observedConfiguration(info, expected, context, role) };
  verifyParticipant(observed, expected, context, role); return observed;
}
function verifyParticipant(observed, expected, context, role) {
  assert.ok(["upstream", "load", "probe"].includes(role), "unknown participating runtime role");
  assert.match(observed?.containerId ?? "", /^[a-f0-9]{64}$/, "missing participating container identity");
  if (role === "load") assert.ok(observed.configuration?.env?.K6_MIN_ITERATION_DURATION === context.load.minIterationDuration,
    "load iteration pacing differs");
  const budget = role === "probe" && context.coldProbe !== undefined ? context.coldProbe : expected.cpus[role === "upstream" ? "api" : "load"];
  assert.deepEqual(observed, { role, containerId: observed.containerId, imageId: role === "load" ? context.k6ImageId : context.nodeImageId,
    memoryBytes: role === "upstream" ? 512 * 2 ** 20 : role === "probe" ? 256 * 2 ** 20 : 2 ** 31,
    quota: budget.quota, cpuset: budget.cpuset, configuration: expectedConfiguration(expected, context, role) }, "participating runtime image/CPU/memory/ownership differs");
}
export function verifyParticipants(raw, expected, context, roles) {
  assert.deepEqual(Object.keys(raw.participants ?? {}).sort(), [...roles].sort(), "missing/extra participating runtime receipts");
  for (const role of roles) verifyParticipant(raw.participants[role], expected, context, role);
  const ids = [raw.runtime.containerId, ...roles.map((role) => raw.participants[role].containerId)];
  assert.equal(new Set(ids).size, ids.length, "participating containers must be distinct");
}
export function loadConfig(options, phase, source) {
  assert.ok(["warmup", ...phases].includes(phase), "unknown load phase");
  if (options.paceApiWarmup && phase === "warmup")
    assert.ok(source === "api" || source === "fixture", "explicit warmup source required for pacing");
  return { seconds: phase === "warmup" ? options.warmup : options.duration, mode: phase === "fixed" ? "fixed" : "closed",
    rate: options.rate, vus: phase === "sat256" ? 256 : phase === "warmup" ? 32 : 64, encoding: "identity",
    // 32 users per 214 ms is about 150 iterations/s after the initial burst.
    ...(options.paceApiWarmup && phase === "warmup" && source === "api"
      ? { minIterationDuration: `${apiWarmupMinIterationMs}ms` } : {}) };
}
export function timedLoadCommand(config) {
  return ["run", "--quiet", "--log-format", "json", "--summary-export", "/tmp/json-summary.json",
    ...(config.mode === "fixed" ? ["--out", "json=-", "/bench/json-api/fixed-prototype-load.js"] : ["/bench/json-api/timed-load.js"])];
}
export function upstreamReadDelta(counts) {
  const object = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
  assert.ok(counts && object(counts.before) && object(counts.after), "missing upstream read counters");
  let delta = 0;
  for (const id of new Set([...Object.keys(counts.before), ...Object.keys(counts.after)])) {
    const a = counts.before[id] ?? 0, b = counts.after[id] ?? 0;
    assert.ok(Number.isSafeInteger(a) && a >= 0 && Number.isSafeInteger(b) && b >= a, "invalid upstream read counter"); delta += b - a;
  }
  assert.ok(Number.isSafeInteger(delta), "upstream read delta overflow"); return delta;
}
// Docker stats timestamps mark receipt by the Node reader, not collection by
// Docker. A pipe chunk can bring several rows at once, so cadence is not evidence.
export function summarizeResourceWindow(rows, start, end) {
  assert.ok(Array.isArray(rows), "missing resource samples");
  const samples = rows.filter((s) => {
    assert.ok(Number.isFinite(s?.t), "invalid resource sample timestamp");
    return s.t >= start && s.t <= end && (s.cpu !== 0 || s.mem !== 0);
  }).sort((a, b) => a.t - b.t);
  assert.ok(samples.length && samples[0].t - start <= 5000 && end - samples.at(-1).t <= 5000,
    "resource samples do not cover timed window");
  assert.ok(samples.every((s) => Number.isFinite(s.cpu) && s.cpu >= 0 && Number.isFinite(s.mem) && s.mem > 0),
    "invalid CPU/memory sample");
  return summarizeSamples(samples);
}

export const upstreamCpuBoundPct = 80;
export const upstreamTickMaxMs = 750;
// Two retained ticks even at the cadence limit, plus Catalog's merge threshold and margin.
export const upstreamObservationTailMs = 2 * upstreamTickMaxMs + 250 + 50;
// k6 is stopped this long after its configured duration. The request that ends the workers'
// observation is bounded too. Both, with the runner's stop grace, end before the workers'
// own observation deadline (upstream.test.mjs checks the order).
export const loadTimeoutSlackMs = 25000;
export const commandStopGraceMs = 5000;
export const upstreamObserveRequestMs = 5000;
// Node's cluster gives each worker whole connections, so one worker can serve most reads.
export const upstreamWorkerCount = 2;

export function workerSnapshot(control) {
  const { workers, coordinator, requests, status, epoch, configuration } = control;
  assert.ok(Array.isArray(workers) && workers.length === 2, "upstream worker pair missing");
  assert.deepEqual([coordinator, ...workers.map(w => w.identity)].map(id => id.role), ["coordinator", "worker-1", "worker-2"]);
  const reads = {}, completed = {};
  let aborted = 0;
  for (const w of workers) {
    assert.ok(w.epoch === epoch && w.status === status && w.configuration === configuration, "worker controls disagree");
    for (const [from, to] of [[w.requests, reads], [w.completed, completed]]) {
      upstreamReadDelta({ before: {}, after: from });
      for (const [key, count] of Object.entries(from)) to[key] = (to[key] ?? 0) + count;
    }
    assert.ok(Number.isSafeInteger(w.aborted) && w.aborted >= 0);
    aborted += w.aborted;
  }
  assert.deepEqual(reads, requests, "upstream worker counts disagree");
  return { upstreamControl: control, upstreamReads: reads, upstreamResponses: { status, completed, aborted } };
}

// The sampler can deliver a row after k6 exits that reflects CPU used during load.
// It can veto headroom through the terminal observation, but cannot supply coverage.
export function delayedUpstreamAtBound(rows, end, observedAt, bound = upstreamCpuBoundPct) {
  return Array.isArray(rows) && Number.isFinite(observedAt) && rows.some((s) =>
    s?.t > end && s.t <= observedAt && Number.isFinite(s.cpu) && s.cpu >= bound
    && Number.isFinite(s.mem) && s.mem > 0);
}
