import assert from "node:assert/strict";
import { aggregate as catalogAggregate, cpuSettings as catalogCpuSettings, parseArgs as catalogArgs, phases, sources } from "../catalog/contract.mjs";
import { allApps } from "../fullstack/inventory.mjs";
import { spread } from "../fullstack/passes.mjs";
import { statsInfrastructure } from "../catalog/stats.mjs";
import { selectedApps } from "../workloads/registry.mjs";
import { boundedQualificationSettings } from "./feature-contract.mjs";
const labels = {
  nextjs: "Next.js (Pages Router, React SSR)",
  phoenix: "Phoenix (Elixir, controller + HEEx)",
  laravel: "Laravel (PHP, Octane on FrankenPHP, Blade)",
};
// The longest run.mjs gives one app's image build.
export const imageBuildTimeoutMs = 60 * 60 * 1000;

// The same private-namespace socket policy as JSON API uses on its upstream clients.
export const appUpstreamSysctls = Object.freeze({
  "net.ipv4.ip_local_port_range": "1024 65535",
  "net.ipv4.tcp_tw_reuse": "1",
});
export const clientSocketArgs = Object.freeze(Object.entries(appUpstreamSysctls).flatMap(([key, value]) => ["--sysctl", `${key}=${value}`]));

export function appArgs({ name, source, image, network, cpus, fixtureDir, apiBase, group }) {
  return ["--network", network, ...cpus.app.args, "--memory", "1g", "-p", "127.0.0.1::8080",
    "-v", `${fixtureDir}:/fixtures:ro`, "-e", `MARKETPLACE_SOURCE=${source}`, "-e", "MARKETPLACE_FIXTURE_PATH=/fixtures/marketplace.json",
    "-e", `API_BASE=${apiBase}`, "-e", "PORT=8080", "-e", `HOSTS=${name},localhost,127.0.0.1`,
    ...(group ? ["--ulimit", "nofile=65536:65536", "-e", `PROFILE=${boundedQualificationSettings.nativeProfile}`, "-e", `MAX_CONNECTIONS=${boundedQualificationSettings.maxConnections}`] : []),
    ...(source === "api" ? clientSocketArgs : []), image];
}
export const inventory = Object.fromEntries(Object.entries(allApps).filter(([, app]) => app.pages !== false)
  .map(([name, app]) => [name, { ...app, label: labels[name] ?? app.label }]));
export { phases, sources, targets } from "../catalog/contract.mjs";
export const resultSchema = "marketplace-results/v6";
// What current browsers send. Every admitted app compresses when asked (feature qualification),
// so each timed row includes the coding work a visitor's request costs.
export const acceptEncoding = "gzip, deflate, br, zstd";
export const timedProfiles = sources.flatMap((source) => [
  { key: `${source}-rotating-page`, source, locale: "rotating", target: "page" },
  { key: `${source}-neutral-json`, source, locale: null, target: "json" },
]);

export function parseArgs(args, inventory) {
  const [round, ...rest] = args;
  assert.match(round ?? "", /^w[1-9]\d*$/, "round must be wN");
  assert.equal(round, `w${Number(round.slice(1))}`);
  assert.ok(Number.isSafeInteger(Number(round.slice(1))));
  const at = rest.indexOf("--group");
  if (at !== -1) {
    assert.equal(rest[at + 1], "localized-marketplace");
    assert.equal(rest.lastIndexOf("--group"), at, "duplicate --group");
    assert.ok(!rest.includes("--apps"), "--group cannot be combined with --apps");
    rest.splice(at, 2);
  }
  const options = catalogArgs(["c" + round.slice(1), ...rest], inventory);
  assert.ok(!options.runtimeVersions, "unexpected --runtime-versions");
  if (at !== -1) {
    options.group = "localized-marketplace";
    options.apps = selectedApps(options.group);
    assert.ok(options.apps.every((a) => Object.hasOwn(inventory, a)), "group adapter missing from inventory");
  }
  if (!options.checkOnly) {
    assert.equal(options.group, "localized-marketplace", "load requires --group localized-marketplace");
    assert.equal(options.passes, 3, "load requires three passes");
  }
  return { ...options, round };
}
// A phase as measured, with what the app could not serve under its profile (#1128): requests
// that failed (any answer but a 200) or timed out, and fixed-rate iterations k6 could not start,
// are the app's result, kept and marked (appOutcome), not a failed run. A summary that is
// missing or malformed, that sent nothing, in which no request succeeded, or in which a 200 had
// the wrong content type (a parity failure) is not a measurement.
export function readOutcome(summary) {
  const outcome = readLoadSummary(summary);
  assert.ok(outcome.failed < outcome.requests && summary.root_group.checks["marketplace status 200"].passes > 0, "no request succeeded: not a measurement");
  return outcome;
}
// Parse complete k6 evidence even for an app that stopped with no successful
// traffic. readOutcome adds the success requirement for numeric measurements.
export function readLoadSummary(summary) {
  const m = summary?.metrics;
  const metric = (name) => m?.[name]?.values ?? m?.[name];
  const requests = metric("http_reqs");
  const duration = metric("http_req_duration");
  const failures = metric("http_req_failed");
  const checks = metric("checks");
  assert.ok(Number.isSafeInteger(requests?.count) && requests.count > 0 && requests.rate > 0 && Number.isFinite(requests.rate), "load sent no requests");
  const iterations = metric("iterations"), vus = metric("vus_max");
  assert.ok(Number.isSafeInteger(iterations?.count) && iterations.count >= 0 && iterations.count <= requests.count, "load iteration/request counts disagree");
  assert.ok(["value", "min", "max"].every((k) => Number.isSafeInteger(vus?.[k]) && vus[k] > 0) && vus.min <= vus.value && vus.value <= vus.max, "load VU bounds malformed");
  assert.ok(requests.count - iterations.count <= vus.max, "load unfinished iterations exceed VUs");
  assert.ok(duration && metric("iteration_duration"), "load missing duration exports");
  for (const name of Object.keys(m).filter((n) => n === "iteration_duration" || n.startsWith("http_req_") && n !== "http_req_failed")) {
    const trend = metric(name);
    for (const k of ["avg", "p(50)", "p(95)", "p(99)", "max"]) assert.ok(Number.isFinite(trend?.[k]) && trend[k] >= 0, `load missing ${name} ${k}`);
    assert.ok(trend["p(50)"] <= trend["p(95)"] && trend["p(95)"] <= trend["p(99)"] && trend["p(99)"] <= trend.max && trend.avg <= trend.max, `load ${name} statistical bounds disagree`);
    // Every exported latency trend has at most one sample per HTTP request (or
    // completed iteration). Even one maximum must contribute to its mean.
    assert.ok(trend.avg * requests.count >= trend.max * (1 - 1e-12), `load ${name} mean cannot contain its maximum`);
    // For position k+f, the least sum compatible with q is the smaller of
    // (n-k)*q and (n-k-1)*q/f. Apply the same bound to max - sample for the
    // upper mean. Unknown tagged populations use the conservative limit 1-p.
    const count = name === "iteration_duration" ? iterations.count : !name.includes("{") ? requests.count : null;
    if (count === 0) assert.equal(trend.max, 0, "empty latency population has nonzero samples");
    const weight = (p) => {
      if (!count) return 1 - p;
      const position = p * (count - 1), k = Math.floor(position), f = position - k;
      return Math.min(count - k, f > 0 ? (count - k - 1) / f : Infinity) / count;
    };
    const rounding = trend.max * 1e-12;
    for (const [key, p] of [["p(50)", 0.5], ["p(95)", 0.95], ["p(99)", 0.99]]) {
      assert.ok(trend.avg + rounding >= weight(p) * trend[key] && trend.avg <= trend.max - weight(1 - p) * (trend.max - trend[key]) + rounding, `load ${name} mean/quantile feasibility disagrees`);
    }
  }
  const failedRate = failures?.value ?? failures?.rate;
  assert.ok(Number.isFinite(failedRate) && failedRate >= 0 && failedRate <= 1, "load missing failure rate");
  const named = summary.root_group?.checks ?? {};
  const status = named["marketplace status 200"], kind = named["marketplace content type"];
  assert.deepEqual(Object.keys(named).sort(), ["marketplace content type", "marketplace status 200"], "load checks missing/extra by name");
  assert.ok(!summary.root_group.groups?.length, "unexpected nested load checks");
  assert.ok([status, kind, checks, failures].every((c) => Number.isSafeInteger(c?.passes) && c.passes >= 0 && Number.isSafeInteger(c?.fails) && c.fails >= 0 && Number.isSafeInteger(c.passes + c.fails)), "load rate/check sample counts missing");
  const statusCount = status.passes + status.fails, kindCount = kind.passes + kind.fails;
  // The native script does one HTTP request, then these two checks in order,
  // then completes its iteration. Only unfinished iterations can lack checks.
  assert.ok(iterations.count <= kindCount && kindCount <= statusCount && statusCount <= requests.count, "load per-request check coverage disagrees with iterations");
  assert.equal(checks.passes, status.passes + kind.passes, "aggregate check passes disagree with named checks");
  assert.equal(checks.fails, status.fails + kind.fails, "aggregate check failures disagree with named checks");
  assert.ok(checks.passes + checks.fails > 0, "load checks missing");
  const ratio = (actual, expected) => Number.isFinite(actual) && Math.abs(actual - expected) <= 1e-12;
  assert.ok(ratio(checks.value ?? checks.rate, checks.passes / (checks.passes + checks.fails)), "aggregate check rate disagrees with samples");
  // RateSink 'passes' counts true samples: for http_req_failed that means failures.
  assert.equal(failures.passes + failures.fails, requests.count, "HTTP failure sample coverage disagrees with requests");
  assert.ok(ratio(failedRate, failures.passes / requests.count), "HTTP failure rate disagrees with samples");
  assert.equal(kind.fails, 0, "a 200 had the wrong content type under load: a parity failure, not an outcome");
  const droppedMetric = metric("dropped_iterations");
  const dropped = droppedMetric === undefined ? 0 : droppedMetric?.count;
  assert.ok(Number.isSafeInteger(dropped) && dropped >= 0, "load dropped iterations malformed");
  const failed = failures.passes;
  assert.ok(status.fails <= failed && status.passes <= requests.count - failed, "status check and failed requests disagree");
  return { requests: requests.count, rps: requests.rate, p50: duration["p(50)"], p95: duration["p(95)"], p99: duration["p(99)"],
    failed, failedRate, dropped, checksFailed: status.fails, appOutcome: failed > 0 || dropped > 0 || status.fails > 0 };
}
export function aggregate(runs) {
  return { ...catalogAggregate(runs),
    cpuAvgPct: spread(runs.map((r) => r.cpuAvgPct)),
    cpuMaxPct: spread(runs.map((r) => r.cpuMaxPct)),
    cpuPerRequestUsec: spread(runs.map((r) => r.cpuUsec / r.requests)),
    failedRate: spread(runs.map((r) => r.failedRate)),
    dropped: spread(runs.map((r) => r.dropped)),
    appOutcomes: runs.filter((r) => r.appOutcome).length };
}
// A pass's load phases in the order they run: warmup, then the measured phases.
export const loadPhases = ["warmup", ...phases];
// Whether the app's container stopped during a load phase, from its Docker State after the phase:
// it exited, or a process in it was killed for exceeding the 1 GiB limit (#1128). Either is the
// app's outcome under the profile, recorded, not a failed round. Null while it runs normally.
// exitCode is null when the container still runs after an OOM kill of one of its processes.
export function appStop(state, pass, phase) {
  assert.ok(loadPhases.includes(phase), `not a load phase: ${phase}`);
  assert.ok(Number.isSafeInteger(pass) && pass > 0, "a stop needs its pass");
  assert.ok(typeof state?.Running === "boolean" && typeof state.OOMKilled === "boolean", "app container state missing");
  if (state.Running && !state.OOMKilled) return null;
  assert.ok(state.Running || Number.isSafeInteger(state.ExitCode), "a stopped app container has no exit code");
  return { pass, phase, exitCode: state.Running ? null : state.ExitCode, oomKilled: state.OOMKilled };
}
// The stop that ended a profile's passes, or null. Only the last run of a profile can have one.
export const profileStop = (runs) => runs.find((r) => r.stopped)?.stopped ?? null;
const rotate = (xs, offset) => xs.slice(offset % xs.length).concat(xs.slice(0, offset % xs.length));
/**
 * The order a round measures in: each pass runs every profile for every app, the apps rotated
 * between passes. A profile whose app's container stopped in an earlier pass is yielded with that
 * stop as skip, so it runs no later pass (#1128); runsOf(app, key) is read as each entry is
 * reached, so a stop recorded during the round is seen by the passes after it.
 * @param {number} passes @param {string[]} apps @param {{key: string}[]} profiles
 * @param {(app: string, key: string) => object[]} runsOf the runs recorded so far
 */
export function* passPlan(passes, apps, profiles, runsOf) {
  for (let pass = 1; pass <= passes; pass++) for (const profile of profiles) for (const app of rotate(apps, Math.floor((pass - 1) * apps.length / passes))) {
    yield { pass, profile, app, skip: profileStop(runsOf(app, profile.key)) };
  }
}

// An app stop does not explain a sampler fault. Stderr, incomplete output and
// an unexpected client exit cannot establish why the stats stream failed.
const statsFaultMessage = (kind) => typeof kind === "string" && Object.hasOwn(statsInfrastructure, kind)
  ? statsInfrastructure[kind]
  : "docker stats sampler infrastructure failed";
const statsFaultMessages = new Set(Object.values(statsInfrastructure));
export function statsPhaseErrors(error) {
  if (!Array.isArray(error.errors)) return [{ step: "sampler", error: phaseFailure({ step: "sampler", error }), at: new Date().toISOString() }];
  return error.errors.map(({ kind, message, at }) => kind === "stats"
    ? { step: "stats", error: phaseFailure({ step: "stats", error: { message } }), at }
    : { step: "sampler", kind, error: new Error(statsFaultMessage(kind)), at });
}
// Earlier receipts flattened Node process errors without their syscall or code. Recognize
// the exact message shapes Node wrote for kill and spawn("docker"), not arbitrary stderr.
const legacyErrno = /^(kill|spawn docker) (?:E[A-Z0-9_]+|UNKNOWN|Unknown system error -\d+)(?![\s\S])/;
function statsDiagnostic({ step, error, kind }) {
  if (step !== "stats" && step !== "sampler") return null;
  if (kind !== undefined) return statsFaultMessage(kind);
  const message = error?.message ?? "";
  if (statsFaultMessages.has(message)) return message;
  const syscall = legacyErrno.exec(message)?.[1];
  if (syscall) return statsInfrastructure[syscall === "kill" ? "shutdown-signal" : "client-process"];
  if (step === "stats" && /exceeded its deadline/.test(message)) return statsInfrastructure.deadline;
  return step === "stats" ? "docker stats sample failed" : statsFaultMessage();
}
function phaseFailure(entry) {
  const message = statsDiagnostic(entry);
  return message === null ? entry.error : new Error(message);
}
// Docker actions on the app container that mean something other than the app ended it: the
// harness itself does none of these to the app during a phase (remove() runs after it).
const outsideActions = new Set(["kill", "stop", "start", "restart", "pause", "unpause"]);
/**
 * How a load phase ended, from what run.mjs saw after it (#1128). Returns the app's stop record
 * when its container stopped and nothing else explains it, null when the app ran through the
 * phase and nothing failed, and throws for anything that fails the round.
 * @param {object} seen
 * @param {number} seen.pass @param {string} seen.phase
 * @param {string} seen.phaseStart when the phase began (before its k6 container was created); the
 *   app must have stopped after it, or the stop belongs to the cold start or the gap between phases
 * @param {object|null} seen.app the app container's Docker State, null when it could not be read
 * @param {{step: string, kind?: string, error: Error, at: string}[]} [seen.errors] what failed during the phase, and when
 * @param {{name: string, startedAt: string, state: object|null}[]} [seen.sidecars] containers the
 *   phase depends on (the CPU counter sidecar, and the upstream for an API profile), with the
 *   StartedAt recorded when each was created; read only when the app stopped
 * @param {{action: string}[]} [seen.events] Docker events for the app container since phaseStart
 * @param {object|null} [seen.summary] the phase's k6 summary, when it was saved
 */
export function phaseEnd({ pass, phase, phaseStart, app, errors = [], sidecars, events, summary = null }) {
  const stop = app ? appStop(app, pass, phase) : null;
  if (!stop) {
    if (errors.length) throw phaseFailure(errors[0]);
    assert.ok(app, "app container state unavailable");
    assert.ok(sidecars === undefined && events === undefined, "healthy phase contains stop-only observations");
    return null;
  }
  sidecars ??= []; events ??= [];
  const harness = `during ${phase}, and the app container stopped: a harness failure, not the app's outcome`;
  const start = Date.parse(phaseStart);
  assert.ok(!Number.isNaN(start), "a stopped app needs its phase's start");
  for (const s of sidecars) assert.ok(s.state?.Running === true && s.state.StartedAt === s.startedAt, `${s.name} stopped or restarted ${harness}`);
  for (const s of sidecars) assert.ok(s.state.OOMKilled !== true && s.state.Restarting !== true && !s.state.Error && (s.state.ExitCode === undefined || s.state.ExitCode === 0), `${s.name} unhealthy ${harness}`);
  assert.ok(!app.Error, `Docker reported an error for the app container (${app.Error}) ${harness}`);
  const outside = events.find((e) => outsideActions.has(e.action));
  assert.ok(!outside, `Docker ${outside?.action} on the app container ${harness}`);
  // The stop must fall in the phase: an app that stopped after its cold start's first 200 but
  // before warmup, or between two phases, did not stop under this phase's load, and an outside
  // kill then is not in the phase's events. Both clocks are the Docker host's (run.mjs runs there).
  // An exited container says when by FinishedAt; one still running after an OOM kill only by
  // Docker's oom event.
  if (stop.exitCode === null) assert.ok(events.some((e) => e.action === "oom"), `the app container was OOM-killed with no oom event since ${phase} began: not shown to be under its load, so the round fails`);
  else {
    const finished = Date.parse(app.FinishedAt);
    assert.ok(!Number.isNaN(finished), "a stopped app container has no FinishedAt");
    assert.ok(finished >= start, `the app container stopped at ${app.FinishedAt}, before ${phase} began at ${phaseStart}: not under its load, so the round fails`);
  }
  if (errors.length) throw phaseFailure(errors[0]);
  // A 200 of the wrong content type before the app stopped is still a parity failure.
  const kind = summary?.root_group?.checks?.["marketplace content type"];
  assert.ok(!kind?.fails, `a 200 had the wrong content type under load before the app stopped (${kind?.fails}): a parity failure, not an outcome`);
  return stop;
}
/**
 * The reads after a load phase, in the order run.mjs makes them, for phaseEnd (#1128).
 * The app's State is read first. Its CPU counters are read again only while it runs: after a stop
 * they go with its container, so the read is skipped, not failed. The k6 summary is always copied.
 * The sidecars and the app's Docker events are read only when the app stopped.
 * @param {object} phase {pass, phase, phaseStart} as phaseEnd takes them
 * @param {{step: string, error: Error, at: string}[]} errors what failed during the phase; more are added
 * @param {object} read async readers: app() its State, counters() the CPU counters after the phase,
 *   summary() the k6 summary (copied and parsed), sidecars() as phaseEnd takes them, events() since phaseStart
 * @param {(error: {step: string, error: Error}) => void} [note] told each error when the app stopped
 * @returns {Promise<{after: object, seen: object}>} the counters after the phase, and phaseEnd's input
 */
export async function afterPhase({ pass, phase, phaseStart }, errors, read, note = () => {}) {
  const failed = (step, error) => errors.push({ step, error, at: new Date().toISOString() });
  let app = null;
  try { app = await read.app(); } catch (e) { failed("inspect", e); }
  const stopped = Boolean(app && (!app.Running || app.OOMKilled));
  let after = {};
  if (!stopped) { try { after = await read.counters(); } catch (e) { failed("counters", e); } }
  let summary = null;
  try { summary = await read.summary(); } catch (e) { failed("summary", e); }
  const seen = { pass, phase, phaseStart, app, errors, summary };
  if (stopped) {
    // Only when the app stopped: is everything else the phase depends on the same, still running?
    seen.sidecars = await read.sidecars();
    try { seen.events = await read.events(); } catch (e) { failed("events", e); }
    for (const e of errors) note(e);
  }
  return { after, seen };
}
// A stage's aggregate over the passes that measured it. A stage the profile's stop kept a pass
// from (the stopped phase and those after it in that pass, every phase of the passes after it)
// carries the stop record: the report's mark comes from it.
export function stageAggregate(runs, phase, asked) {
  const stop = profileStop(runs);
  const lost = stop && (stop.pass < asked || loadPhases.indexOf(phase) >= loadPhases.indexOf(stop.phase));
  return { ...aggregate(runs.filter((r) => r.phases[phase]).map((r) => r.phases[phase])), asked, stopped: lost ? { ...stop } : null };
}
// The single upstream's answers to record reads in a phase, from its counters before and after.
// Any but a 200 is the harness failing the app, not the app's outcome, so the run fails on it.
// A slow upstream answers 200s late; the report names it beside an outcome (busy upstream).
export function upstreamErrors(before, after, traffic) {
  for (const c of [before, after]) {
    assert.ok([200, 302, 503].includes(c?.status), "upstream control status missing");
    const totals = [];
    for (const field of ["answers", "requests"]) {
      const counters = c[field];
      assert.ok(counters && typeof counters === "object" && !Array.isArray(counters), "upstream counters missing");
      for (const [key, n] of Object.entries(counters)) {
        assert.ok(field === "answers" ? /^[1-5][0-9]{2}$/.test(key) : /^item_[1-9][0-9]*$/.test(key) && Number(key.slice(5)) <= 500, "bad upstream counter key");
        assert.ok(Number.isSafeInteger(n) && n >= 0, "bad upstream counter");
      }
      const total = Object.values(counters).reduce((sum, n) => sum + n, 0);
      assert.ok(Number.isSafeInteger(total), "bad upstream counter total"); totals.push(total);
    }
    // The upstream increments the record request and its answer synchronously,
    // before serving the next control GET. A held/unanswered read is not healthy.
    assert.equal(totals[0], totals[1], "upstream request/answer coverage disagrees");
  }
  assert.equal(before.status, after.status, "upstream control status changed during observations");
  for (const field of ["answers", "requests"]) for (const key of new Set([...Object.keys(before[field]), ...Object.keys(after[field])])) {
    assert.ok((after[field][key] ?? 0) >= (before[field][key] ?? 0), "upstream counters moved backwards");
  }
  if (traffic) {
    assert.equal(before.status, 200, "unhealthy upstream control status");
    const reads = (after.answers[200] ?? 0) - (before.answers[200] ?? 0);
    // Failed requests may also have reached the upstream.
    assert.ok(reads >= traffic.requests - traffic.failed, "API reads do not cover successful requests");
  }
  const statuses = new Set([...Object.keys(before.answers), ...Object.keys(after.answers)]);
  const moved = Object.fromEntries([...statuses].map((s) => [s, (after.answers[s] ?? 0) - (before.answers[s] ?? 0)]));
  assert.ok(Object.values(moved).every((n) => n >= 0), "upstream counters moved backwards");
  return Object.entries(moved).filter(([s]) => s !== "200").reduce((sum, [, n]) => sum + n, 0);
}
export function aggregateCold(runs) {
  return Object.fromEntries(["first200MsFromContainerStart", "successfulRequestMs"].map((key) => [key, spread(runs.map((r) => r.cold[key]))]));
}
export function cpuSettings(env) {
  return catalogCpuSettings(Object.fromEntries(["APP", "LOAD", "API"].map((role) => [`CATALOG_${role}_CPUS`, env[`MARKETPLACE_${role}_CPUS`]])));
}
export function imageProvenance(labels, commit, checkOnly) {
  const builtCommit = labels?.["run.corten.marketplace.commit"] ?? null;
  const builtDirty = labels?.["run.corten.marketplace.dirty"] !== "false";
  assert.ok(checkOnly || (builtCommit === commit && !builtDirty), "image was not built from a clean measured commit; use --build");
  return { builtCommit, builtDirty };
}
