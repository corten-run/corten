// Synthetic test evidence only. Never imported by the runner or report.
import { cpuSettings, descriptor, identity, imageLabels, k6Image, nodeImage, parseArgs, participantReceipt, payloads, phases, route, runtimeContext, runtimeReceipt, timedSchema, sha256, timingPlan, timedLoadCommand, workerSnapshot } from "./contract.mjs";
import { jsonCheckSchema } from "../workloads/json-check.mjs";
import { k6Provenance } from "../load-tool.mjs";
import { recordAttemptSchema } from "../catalog/record-attempt.mjs";

export const fixtureWorkerIds = Object.freeze(["coordinator", "worker-1", "worker-2"].map((role, i) => Object.freeze({ role, pid: i + 1, native: true,
  start: "123", boot: "a".repeat(36), cgroup: "0::/" })));

// The fixed workers' control answer: worker-1 serves every read, as Node's cluster may.
export function workerControl({ epoch, status = 200, configuration = sha256(JSON.stringify({ status, override: null })), requests = {}, completed = {}, aborted = 0 }) {
  const common = { epoch, status, configuration }, [coordinator, first, second] = fixtureWorkerIds.map(id => ({ ...id }));
  return { requests, ...common, workers: [{ ...common, identity: first, requests, completed, aborted },
    { ...common, identity: second, requests: {}, completed: {}, aborted: 0 }], coordinator };
}

export function observations(profile, records) {
  const p = payloads[profile.payload], ids = Object.keys(records), first = ids[0], events = [];
  let epoch = 0, status = 200, configuration, finished = {};
  const app = (id, record, code = 200) => {
    events.push({ kind: "application", method: "GET", path: route(profile, id), status: code, type: "application/json", body: JSON.stringify(record) });
    if (profile.source === "api") finished[id] = code === 404 ? 404 : status;
  };
  const control = (value) => {
    status = value.status ?? 200; finished = {}; epoch++;
    const override = value.record ? { id: value.record.id, body: JSON.stringify(value.record, null, value.pretty ? 2 : undefined) } : null;
    configuration = sha256(JSON.stringify({ status, override }));
    events.push({ kind: "control", method: "POST", path: `/__${p.path}/control`, value, status: 200, body: JSON.stringify(workerControl({ epoch, status, configuration })) });
  };
  const counters = (requests) => {
    const completed = {};
    for (const code of Object.values(finished)) completed[code] = (completed[code] ?? 0) + 1;
    events.push({ kind: "control", method: "GET", path: `/__${p.path}/control`, status: 200, type: "application/json",
      body: JSON.stringify(workerControl({ epoch, status, configuration, requests, completed })) });
  };
  control({});
  for (const id of ids) app(id, records[id]);
  if (profile.source === "api") { counters(Object.fromEntries(ids.map((id) => [id, 1]))); control({}); }
  const absent = `${first.split("_")[0]}_${ids.length + 1}`; app(absent, {}, 404);
  if (profile.source === "api") {
    counters({ [absent]: 1 });
    for (const version of [1, 2]) {
      const record = { ...records[first], title: `${records[first].title} JSON upstream ${version}` };
      control({ record, pretty: true }); app(first, record); counters({ [first]: 1 });
    }
    for (const status of p.errors) { control({ status }); app(first, {}, 502); counters({ [first]: 1 }); }
    control({});
  } else counters({});
  return events;
}
export function functional(profile, records) {
  const p = payloads[profile.payload];
  return { schema: jsonCheckSchema, payload: profile.payload, source: profile.source, recordsSha256: sha256(JSON.stringify(records)),
    jsonRecords: Object.keys(records).length, missing: true, nativeSerializationVerified: false, readyForLoad: false,
    upstream: profile.source === "api" ? { readsPerRequest: 1, completeRecordSweep: true, uncachedJson: true, errorStatuses: p.errors, redirectsTested: p.errors.includes(302) } : null };
}
export function runtimeInfo(expected, context, role = "app") {
  const p = payloads[expected.payload], budget = role === "probe" && context.coldProbe ? context.coldProbe
    : expected.cpus[role === "app" ? "app" : role === "upstream" ? "api" : "load"];
  const execution = role === "app" ? context.appExecutions[expected.app] : context.toolExecutions[role === "load" ? "k6" : "node"];
  const command = role === "upstream" ? ["node", "--max-old-space-size=64", "/bench/json-api/upstream.mjs", p.path]
    : role === "load" ? timedLoadCommand(context.load)
    : role === "probe" ? ["node", "/bench/json-api/cold.mjs", `http://${context.runId}-app:8080`, route(expected), String(context.startupTimeout)] : execution.Cmd;
  const argv = [...(execution.Entrypoint ?? []), ...(command ?? [])];
  const mount = (Source, Destination) => ({ Type: "bind", Source, Destination, RW: false });
  const names = { app: "app", upstream: `${p.path}-api`, load: "k6", probe: "app-probe" };
  return { Id: ({ app: "e", upstream: "f", load: "1", probe: "2" })[role].repeat(64), Name: `/${context.runId}-${names[role]}`,
    Image: role === "app" ? expected.imageId : role === "load" ? context.k6ImageId : context.nodeImageId,
    Config: { Labels: { "run.corten.json-api": context.runId }, Env: role === "app" ? [`${p.path.toUpperCase()}_SOURCE=${expected.source}`,
      `${p.path.toUpperCase()}_FIXTURE_PATH=/fixtures/${p.path}.json`, `API_BASE=${context.apiBase}`, "PROFILE="]
      : role === "load" ? [`BASE=http://${context.runId}-app:8080`, `PAYLOAD=${expected.payload}`, `DURATION=${context.load.seconds}s`,
        `MODE=${context.load.mode}`, `RATE=${context.load.rate}`, `VUS=${context.load.vus}`,
        ...(context.load.minIterationDuration === undefined ? [] : [`K6_MIN_ITERATION_DURATION=${context.load.minIterationDuration}`]),
        ...(context.load.mode === "fixed" ? ["JSON_PROTOTYPE_OUTPUT=/tmp"] : [])]
      : [],
      Entrypoint: execution.Entrypoint, Cmd: command }, Path: argv[0], Args: argv.slice(1),
    NetworkSettings: { Networks: { [context.network]: {} } },
    HostConfig: { Sysctls: role === "app" && expected.source === "api" ? { "net.ipv4.ip_local_port_range": "1024 65535", "net.ipv4.tcp_tw_reuse": "1" } : {}, Memory: role === "app" ? 2 ** 30 : role === "upstream" ? 512 * 2 ** 20 : role === "probe" ? 256 * 2 ** 20 : 2 ** 31,
      NanoCpus: budget.quota * 1e9, CpusetCpus: budget.cpuset ?? "" },
    Mounts: [...(["app", "upstream"].includes(role) ? [mount(context.fixtureSource, "/fixtures")] : []), ...(role !== "app" ? [mount(`${context.checkout}/bench`, "/bench")] : [])] };
}
export const runtime = (expected, context) => runtimeReceipt(runtimeInfo(expected, context), expected, context);
const participants = (expected, context, roles) => Object.fromEntries(roles.map((role) => [role, participantReceipt(runtimeInfo(expected, context, role), expected, context, role)]));
// `placement` is a placement.mjs runnerPlacement() result, saved the way run.mjs saves it.
export function result(args = [], { artifacts = new Map(), commit = "a".repeat(40), placement = { cpus: cpuSettings({}) } } = {}) {
  const group = descriptor(), options = parseArgs(["j1", "--group", "json-api", "--passes", "1", ...args]);
  let serial = 0;
  const put = (value) => { const path = `test-${serial++}.json`, bytes = JSON.stringify(value); artifacts.set(path, bytes); return { path, sha256: sha256(bytes) }; };
  const load = (ref) => { if (!ref || !artifacts.has(ref.path)) throw new Error("raw artifact missing"); const bytes = artifacts.get(ref.path); if (sha256(bytes) !== ref.sha256) throw new Error("raw digest differs"); return JSON.parse(bytes); };
  const s = { schema: timedSchema, group, options, timingPlan: timingPlan(options), round: "j1", commit, commitAfter: commit, dirty: false, dirtyAfter: false,
    complete: true, checksPassed: true, failures: [], cleanupFailures: [], startedAt: "2026-11-12T10:00:00Z", finishedAt: "2026-11-12T11:00:00Z",
    measurement: { cpus: placement.cpus, ...(placement.loadLayout === undefined ? {} : { loadLayout: placement.loadLayout, generatorPlacement: placement.generatorPlacement }), encoding: "identity", fixedRate: options.rate, appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20,
      loadMemoryBytes: 2 ** 31, nativeProfile: group.nativeProfile, phases: ["warmup", ...phases] },
    runId: "json-api-j1-0123456789", host: { checkout: "/synthetic/checkout" },
    toolExecutions: { node: { Entrypoint: ["docker-entrypoint.sh"], Cmd: ["node"] }, k6: { Entrypoint: ["k6"], Cmd: null } },
    tools: { node: { image: nodeImage, imageId: `sha256:${"c".repeat(64)}` },
      k6: k6Provenance({ Id: `sha256:${"d".repeat(64)}`, RepoDigests: [k6Image], Os: "linux", Architecture: "amd64" },
        "k6 v2.4.0 (synthetic test executable, not a native measurement)") }, fixtures: {}, apps: {} };
  const records = Object.fromEntries(Object.entries(payloads).map(([key, p]) => [key, p.records()]));
  const raw = Object.fromEntries(group.cases.map((p) => [p.key, observations(p, records[p.payload])]));
  for (const payload of group.payloads) s.fixtures[payload] = sha256(JSON.stringify(records[payload]));
  for (const app of group.apps) {
    const entry = s.apps[app] = { images: {}, checks: {}, runs: {}, aggregates: {} };
    for (const payload of group.payloads) entry.images[payload] = { imageId: `sha256:${sha256(app + payload)}`,
      execution: { Entrypoint: null, Cmd: ["/synthetic/app", app, payload] }, labels: imageLabels(s.commit, false, app, payload) };
    for (const profile of group.cases) {
      const prefix = app === "corten" ? `bench/${payloads[profile.payload].path}/corten` : `bench/fullstack/apps/${app}`;
      const expected = identity(s, app, profile), context = runtimeContext(s, profile);
      entry.checks[profile.key] = { identity: expected, functional: functional(profile, records[profile.payload]),
        raw: put({ identity: expected, runtime: runtime(expected, context), participants: participants(expected, context, ["upstream"]), events: raw[profile.key] }) };
      const runExpected = { ...expected, pass: 1 }, cold = { path: route(profile), first200At: "2026-11-12T10:00:00.200Z", containerStartedAt: "2026-11-12T10:00:00.000Z",
        first200MsFromContainerStart: 200, attempts: 2, bytes: 1000, successfulRequestMs: 2, type: "application/json", status: 200, measuredBeforeReadinessOrWarmup: true };
      const run = { pass: 1, identity: runExpected, complete: true, cold: { result: cold, raw: put({ identity: runExpected, runtime: runtime(runExpected, context),
        upstreamReads: { before: {}, after: profile.source === "api" ? { [payloads[profile.payload].first]: 1 } : {} },
        participants: participants(expected, context, ["upstream", "probe"]), result: cold }) }, phases: {} };
      entry.runs[profile.key] = [run];
    }
  }
  return { summary: s, artifacts, load, put };
}

// Deliberately synthetic negative raw capture for verifier mutation tests.
// It is not a native measurement.
export function failedResult(app = descriptor().apps[0], profile = descriptor().cases[0], { artifacts } = {}) {
  return gateFunctional(result([], { artifacts }), app, profile);
}
export function gateFunctional(f, app, profile) {
  const s = f.summary, checked = s.apps[app].checks[profile.key];
  const records = payloads[profile.payload].records(), ids = Object.keys(records).slice(0, 8), start = Date.parse(s.startedAt);
  const requests = ids.map((id, index) => ({ id, index, path: route(profile, id), startedOrder: index, finishedOrder: index + ids.length,
    startedAt: start + 1, finishedAt: start + 2, response: { status: 500, type: "application/json", body: "{}" } }));
  const attempt = { schema: recordAttemptSchema, recordsSha256: checked.functional.recordsSha256, requests };
  const raw = f.load(checked.raw), path = `/__${payloads[profile.payload].path}/control`;
  raw.liveness = Object.fromEntries(["app", "upstream"].map((role) => [role, { containerId: role === "app" ? raw.runtime.containerId : raw.participants.upstream.containerId,
    startedAt: s.startedAt, status: "running", running: true, oomKilled: false, dead: false, paused: false,
    restarting: false, restartCount: 0, exitCode: 0, error: "" }]));
  // The runner's upstream answers every control with both workers' receipts; worker-1 serves the sweep.
  const reset = (epoch) => ({ kind: "control", method: "POST", path, value: {}, status: 200, body: JSON.stringify(workerControl({ epoch })) });
  const reads = profile.source === "api" ? Object.fromEntries(ids.map((id) => [id, 1])) : {};
  const counter = workerControl({ epoch: 1, requests: reads, completed: profile.source === "api" ? { 200: ids.length } : {} });
  raw.events = [reset(1), ...requests.map((r) => ({ kind: "application", method: "GET", path: r.path, ...r.response })),
    { kind: "control", method: "GET", path, status: 200, body: JSON.stringify(counter),
      ...(profile.source === "api" ? { sweepEnd: workerSnapshot(counter) } : {}) },
    ...(profile.source === "api" ? [reset(2)] : [])];
  checked.raw = f.put(raw);
  f.failure = f.put({ identity: checked.identity, attempt, clock: { startedAt: start, finishedAt: start + 3 }, exit: { code: 1, signal: null, expired: false, interrupted: false } });
  checked.failure = true;
  delete checked.functional;
  for (const entry of Object.values(s.apps)) for (const p of s.group.cases) { entry.runs[p.key] = []; entry.aggregates[p.key] = {}; }
  s.complete = false; s.checksPassed = false; s.timingDisposition = "gated-functional";
  s.cleanup = { runId: s.runId, containers: [], networks: [] };
  return f;
}
