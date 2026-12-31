// Catalog Page producer for remote.mjs and the CI parity checks.
import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { appendFileSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, cpus as hostCpus, hostname, platform, release } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { catalogPeers } from "../fullstack/inventory.mjs";
import { sampleStats } from "./stats.mjs";
import { commandRunner, containerSetupTimeoutMs, failureReceipt, ownedContainer, pullChecker } from "./output.mjs";
import { readFailedCheck } from "./check-result.mjs";
import { describeK6, k6Image } from "../load-tool.mjs";
import { collectTimedPhase, failedPhaseState, verifyTimedContinuity, workerControlTimeoutMs } from "./timed.mjs";
import { apparatus, verifyControl, workerCommand } from "./apparatus.mjs";
import { admission, preflightCases } from "./preflight.mjs";
import { observeRuntime } from "./runtime-version.mjs";
import { verifyAttemptWindow } from "./record-attempt.mjs";
import { completeChecks, inspectCatalog } from "./report.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../..");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// The shared registry's pageApps is the inventory, not its BENCH_APPS/BENCH_TIER
// selection. Restore the caller's environment immediately after importing it.
const saved = Object.fromEntries(["BENCH_APPS", "BENCH_TIER"].map((key) => [key, process.env[key]]));
for (const key of Object.keys(saved)) delete process.env[key];
let inventory, contract, grouping, observations;
try {
  // Group contracts also import the registry: load them inside the same environment
  // boundary so ESM caching cannot capture a historical tier/subset inventory.
  contract = await import("./contract.mjs");
  grouping = await import("./group.mjs");
  inventory = (await import("../fullstack/apps.mjs")).pageApps;
  observations = await import("./raw.mjs");
}
finally { for (const [key, value] of Object.entries(saved)) { if (value === undefined) delete process.env[key]; else process.env[key] = value; } }
const { aggregate, cpuSettings, imageBuildTimeoutMs, probeCpu, leanApps, leanProfile, parseArgs, phases, sources,
  validateCatalog, verifyDocumentHeaderChecks, workload } = contract;
const { groupDescriptor, groupResultSchema, qualificationIdentity, timingPlan } = grouping;
const { containerEvidence, loggedReceipt, verifyFailedCheck, verifyCheckBoundary, checkBoundaryEvidence, imageCommandEvidence } = observations;
const options = parseArgs(process.argv.slice(2), inventory, catalogPeers);
const group = options.group === undefined ? null : groupDescriptor(options.group);
const effectiveLeanApps = contract.recordedLeanApps({ group, options });
assert.ok(options.checkOnly || group, "measurement requires --group catalog-page");
assert.ok(options.checkOnly || options.build, "measurement requires --build");
const plan = options.checkOnly ? [] : timingPlan(options);
const loadLayout = process.env.CATALOG_LOAD_LAYOUT;
if (loadLayout !== undefined) assert.equal(options.group, "catalog-page", "generator qualification requires the catalog-page group");
// Docker uses the host's online CPUs, not the runner's possibly narrower affinity.
const cpus = cpuSettings(process.env, loadLayout, {
  hostCpus: hostCpus().length || availableParallelism(), workers: group ? apparatus.workers : 1,
});
const probeCpus = probeCpu({ cpus, loadLayout });
const runId = `catalog-${options.round}-${randomBytes(5).toString("hex")}`;
const network = `${runId}-net`;
const label = "run.corten.catalog";
const folder = join(here, "results", options.round);
mkdirSync(join(here, "results"), { recursive: true });
// Atomic reservation: another invocation or an old failed run cannot be overwritten.
mkdirSync(folder);
const summary = { workload, round: options.round, runId, options, startedAt: new Date().toISOString(), complete: false, checksPassed: false, failures: [], cleanupFailures: [], apps: {}, host: { hostname: hostname(), platform: platform(), release: release() },
  scope: "catalog rendering/JSON load only; fullstack bytes, build-cost, instructions and browser-timing measurements are not ported",
  measurement: { cpus, appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20, encoding: "identity", fixedRate: options.rate,
    upstream: "single Node process, even with a two-CPU quota; high upstream CPU can limit API-mode throughput; closed-loop VUs alone do not prove app saturation",
    cpuWindow: "cgroup v2 usage_usec before/after docker start -a of k6; includes small Docker command/idle windows, not only HTTP handler CPU", coldClock: "Docker-host container StartedAt to first complete 200, not process exec",
    leanProfile: { name: leanProfile, apps: effectiveLeanApps } } };
summary.host.checkout = repo.replaceAll("\\", "/").replace(/\/$/, "");
if (loadLayout !== undefined) summary.measurement.loadLayout = loadLayout;
// Ungrouped runs header-check only the lean contenders (check.mjs); record that scope so
// reports never present the mixed run as a feature-parity comparison.
if (!group) summary.measurement.documentHeaders = { contract: groupDescriptor("catalog-page").documentHeaders, apps: [...effectiveLeanApps] };
if (group) Object.assign(summary, { schema: groupResultSchema, group,
  scope: "catalog-page group: page-only cold/warmup/load timing in both sources; native page AND JSON correctness gates retained; no browser timing, build-cost, bytes or instruction measurements" });
if (group) Object.assign(summary.measurement, { apparatus,
  upstream: "two fixed request workers plus coordinator in the unchanged two-CPU/512-MiB budget; no respawn; skew and aggregate headroom independently checked" });
const save = () => { writeFileSync(join(folder, "summary.json.tmp"), JSON.stringify(summary, null, 2)); renameSync(join(folder, "summary.json.tmp"), join(folder, "summary.json")); };
const log = (message) => { const line = `${new Date().toISOString()} ${message}`; console.log(line); appendFileSync(join(folder, "run.log"), `${line}\n`); };
const active = new Set();
const failedStarts = new Map();
let interrupted = false;
const runner = commandRunner({ cwd: repo, interrupted: () => interrupted });
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => { interrupted = true; runner.interrupt(); });
const command = runner.command;
function checkInterrupted() { if (interrupted) throw new Error("catalog run interrupted"); }
const docker = (args, opts) => command("docker", args, opts);
const inspect = async (name, cleanup = false) => JSON.parse(await docker(["inspect", name], { cleanup }))[0];
const fail = (app, source, stage, error) => {
  const failure = { app, source, stage, error: error.stack ?? String(error) };
  summary.failures.push(failure);
  if (app && summary.apps[app]) (summary.apps[app].failures ??= []).push(failure);
  log(`${app ?? "suite"} ${source ?? ""} ${stage} FAILED: ${error.message ?? error}`);
  save();
};
const owned = async (args, name, opts) => {
  active.add(name);
  await docker([args[0], "--name", name, "--label", `${label}=${runId}`, ...args.slice(1)], { timeout: containerSetupTimeoutMs, ...opts });
  return name;
};
const ownedByRun = (labels) => labels?.[label] === runId;
// A failed bounded command saves its receipt BEFORE owned cleanup removes the container.
// `verified` is the one ownership check that command relied on; the receipt never re-resolves the name.
// Saving and reporting it are best effort: they never replace or clear the failure itself.
async function saveReceipt(path, stage, name, error, verified, fresh = false) {
  try {
    if (typeof verified === "function") verified = await verified();
    writeFileSync(path, JSON.stringify(await failureReceipt(docker, { stage, container: name, error, verified, owned: ownedByRun, fresh }), null, 2));
    log(`${stage} failure receipt: ${path}`);
  } catch (e) { try { log(`${stage} failure receipt not saved: ${e?.message ?? e}`); } catch {} }
}
// Receipts cover these detached parity and preflight starts and the log collections below,
// not the measured cold-start create and start.
async function startApp(args, name, receipt) {
  try { return await owned(["run", "-d", ...args], name, { receipt: true }); }
  catch (e) {
    failedStarts.set(name, "pending");
    // Nothing checked this container before its start failed, so the receipt's check is the only
    // one, and its inspect snapshot is the receipt's state (`fresh`): nothing is inspected twice.
    await saveReceipt(receipt, "app start", name, e, () => ownedContainer((args) => docker(args, { cleanup: true, timeout: 10000 }), name, ownedByRun), true);
    throw e;
  }
}
// Logs come only from the container this run owns, by its immutable ID, never by a name
// another container could hold. Its one ownership check also binds the failure receipt, and a
// missing or foreign container gets a receipt with the refusal.
async function collectLogs(name, file, stage, opts = {}) {
  let found = { refusal: "not inspected" };
  try {
    found = await ownedContainer((args) => docker(args, { cleanup: opts.cleanup }), name, ownedByRun);
    if (!found.id) throw new Error(`refusing ${stage} from ${name}: ${found.refusal}${found.problem ? ` (${found.problem})` : ""}`);
    await docker(["logs", found.id], { file, capture: false, receipt: true, ...opts });
  } catch (e) { await saveReceipt(`${file}.failure.json`, stage, name, e, found); throw e; }
}
class CleanupUnconfirmed extends Error {
  constructor(stage, reason) { super(`${stage}: ${reason}; cleanup unconfirmed`); }
}
// Unlike the original startup/log receipt, new cleanup diagnostics never carry Docker text.
async function cleanupDocker(stage, args, opts) {
  try { return await docker(args, opts); }
  catch (error) {
    const exit = error?.exit;
    const reason = exit?.expired === true ? "deadline" : exit?.interrupted === true ? "interrupted"
      : Number.isInteger(exit?.code) && exit.code > 0 && exit.code <= 255 ? `exit ${exit.code}` : "command failed";
    throw new CleanupUnconfirmed(stage, reason);
  }
}
async function listedContainers(stage, call, filters) {
  const text = await call(["ps", "-a", "--no-trunc", ...filters.flatMap(filter => ["--filter", filter]), "--format", "{{.ID}}"]);
  const ids = text ? text.split(/\r?\n/) : [];
  if (!ids.every(id => /^[0-9a-f]{64}$/.test(id))) throw new CleanupUnconfirmed(stage, "container inventory did not return full IDs");
  return ids;
}
function cleanupWindow(deadline) {
  return (stage, args) => {
    const timeout = Math.floor(deadline - performance.now());
    if (timeout <= 0) throw new CleanupUnconfirmed(stage, "window expired");
    return cleanupDocker(stage, args, { cleanup: true, timeout });
  };
}
async function removeStartId(cleanup, name, id) {
  const stage = "failed app start inspect";
  let inspectFailure;
  const found = await ownedContainer(async args => {
    try { return await cleanup(stage, args); }
    catch (e) { inspectFailure = e; throw e; }
  }, name, ownedByRun, { id });
  if (!found.id) throw inspectFailure ?? new CleanupUnconfirmed(stage,
    found.refusal === "not owned by this run" ? "not owned by this run" : "ownership not confirmed");
  await cleanup("failed app start removal", ["rm", "-f", "-v", id]);
}
function recordStartCleanup(resource, e) {
  summary.cleanupFailures.push({ resource, error: e instanceof CleanupUnconfirmed ? e.message : "failed app start: cleanup unconfirmed" });
}
async function probeRuntimeImage(name, cidfile, { image, argv, ...opts }) {
  checkInterrupted(); // No create was sent, so there is nothing to reconcile.
  const [entrypoint, ...args] = argv;
  const unbound = () => Object.assign(new Error("runtime probe container not bound"), { code: "CATALOG_PROBE_UNBOUND" });
  try {
    let output, failure;
    try {
      output = await docker(["run", "--name", name, "--label", `${label}=${runId}`, "--cidfile", cidfile,
        "--pull=never", "--network=none", "--no-healthcheck", "--log-driver=none", "--cap-drop=ALL",
        // FrankenPHP's executable carries this file capability, even for its version command.
        ...(entrypoint === "frankenphp" ? ["--cap-add=NET_BIND_SERVICE"] : []), "--security-opt=no-new-privileges",
        // Docker can inject client-configured proxies even into a container with no network.
        ...["HTTP", "HTTPS", "NO", "FTP", "ALL"].flatMap(prefix => ["--env", `${prefix}_PROXY=`, "--env", `${prefix.toLowerCase()}_proxy=`]),
        "--cpus=1", "--memory=256m", "--pids-limit=256", "--entrypoint", entrypoint, image, ...args], opts);
    } catch (error) { failure = error; }
    let id;
    try { id = readFileSync(cidfile, "utf8").trim(); } catch { /* A failed start may not acknowledge an ID. */ }
    if (!/^[0-9a-f]{64}$/.test(id ?? "")) {
      failedStarts.set(name, "pending");
      await remove(name);
      throw failure ?? unbound();
    }
    const cleanup = cleanupWindow(performance.now() + 10_000);
    try {
      if (failure) throw failure;
      const found = await ownedContainer(args => cleanup("runtime version inspect", args), name, ownedByRun, { id });
      const info = found.info;
      if (!info || info.Image !== image || info.State?.Status !== "exited" || info.State.ExitCode !== 0) throw unbound();
      return output;
    } finally {
      try { await removeStartId(cleanup, name, id); }
      catch (error) {
        failedStarts.set(name, "blocked");
        recordStartCleanup(name, error);
        throw unbound();
      }
    }
  } finally { rmSync(cidfile, { force: true }); }
}
async function removeFailedStart(name) {
  const deadline = performance.now() + 10_000, cleanup = cleanupWindow(deadline);
  const lookup = "failed app start lookup";
  const filters = [`name=^/${name}$`, `label=${label}=${runId}`];
  // A client can settle before its daemon-side create appears. Only the removal of a
  // confirmed ID settles this attempt; an empty inventory is not proof it cannot land.
  for (;;) {
    const ids = await listedContainers(lookup, args => cleanup(lookup, args), filters);
    if (ids.length) {
      if (ids.length !== 1) throw new CleanupUnconfirmed(lookup, "container inventory did not return one exact candidate");
      return removeStartId(cleanup, name, ids[0]);
    }
    const left = deadline - performance.now();
    if (left <= 250) throw new CleanupUnconfirmed(lookup, "no owned container appeared");
    await sleep(Math.min(250, left - 250));
  }
}
async function sweepBlockedStarts() {
  if (![...failedStarts.values()].includes("blocked")) return;
  const stage = "failed app start label inventory", cleanup = cleanupWindow(performance.now() + 10_000);
  const text = await cleanup(stage, ["ps", "-a", "--no-trunc", "--filter", `label=${label}=${runId}`, "--format", "{{.ID}}\t{{.Names}}"]);
  const candidates = new Map();
  for (const row of text ? text.split(/\r?\n/) : []) {
    const match = /^([0-9a-f]{64})\t(\S+)$/.exec(row);
    if (!match) throw new CleanupUnconfirmed(stage, "invalid container inventory");
    const [, id, name] = match;
    if (failedStarts.get(name) !== "blocked") continue;
    if (candidates.has(name)) throw new CleanupUnconfirmed(stage, "ambiguous container inventory");
    candidates.set(name, id);
  }
  for (const [name, id] of candidates) {
    try { await removeStartId(cleanup, name, id); }
    catch (e) { recordStartCleanup(name, e); }
  }
}
async function remove(name) {
  if (failedStarts.get(name) === "pending") {
    try {
      await removeFailedStart(name);
      failedStarts.set(name, "removed");
    } catch (e) {
      failedStarts.set(name, "blocked");
      recordStartCleanup(name, e);
    }
    active.delete(name); // Unresolved starts go through the label sweep, never name-based teardown.
    return;
  }
  // A failed create might not have created anything. A collision is never ours to stop.
  const list = await docker(["ps", "-a", "--filter", `name=^/${name}$`, "--format", "{{.ID}}"], { cleanup: true });
  if (list) {
    const info = await inspect(name, true);
    assert.equal(info.Config.Labels?.[label], runId, `refusing cleanup of unowned ${name}`);
    await docker(["rm", "-f", info.Id], { cleanup: true });
  }
  active.delete(name);
}
// One startup log per failed start, so each receipt's bytes and hash describe its own file.
const startupAttempts = new Map();
async function portOf(name) {
  const info = await inspect(name);
  const port = info.NetworkSettings.Ports["8080/tcp"]?.[0]?.HostPort;
  if (!info.State.Running || !port) {
    const attempt = (startupAttempts.get(name) ?? 0) + 1;
    startupAttempts.set(name, attempt);
    const file = join(folder, `${name}-startup-${attempt}.log`);
    await collectLogs(name, file, "startup logs");
    throw new Error(`${name}: native startup failed; state=${JSON.stringify(info.State)}\n${readFileSync(file, "utf8")}`);
  }
  return `http://127.0.0.1:${port}`;
}
const fixtureDir = join(here, "fixtures");
const nodeImage = observations.upstreamImage;
const mount = ["-v", `${join(repo, "bench")}:/bench:ro`];
const upstreamName = `${runId}-upstream`;
const cpuName = `${runId}-cpu`;
const apiBase = `http://${upstreamName}:8080`;
let upstreamBase;
async function upstreamControl(value) {
  const response = await fetch(`${upstreamBase}/__catalog/${value?.observation ? "observe" : "control"}`, { method: value === undefined ? "GET" : "POST",
    ...(value === undefined ? {} : { headers: { "Content-Type": "application/json" }, body: JSON.stringify(value) }), signal: AbortSignal.timeout(workerControlTimeoutMs) });
  assert.equal(response.status, 200, "upstream worker administration failed");
  return response.json();
}
function appArgs(name, source, image) {
  const app = name.slice(`${runId}-`.length);
  return ["--network", network, ...cpus.app.args, "--memory", "1g", "-p", "127.0.0.1::8080",
    "-v", `${fixtureDir}:/fixtures:ro`, "-e", `CATALOG_SOURCE=${source}`, "-e", "CATALOG_FIXTURE_PATH=/fixtures/catalog.json",
    "-e", `API_BASE=${apiBase}`, "-e", "PORT=8080", "-e", `HOSTS=${name},localhost,127.0.0.1`,
    ...(leanApps.includes(app) ? ["-e", `PROFILE=${leanProfile}`] : []), image];
}
async function ready(base) {
  const deadline = Date.now() + options.startupTimeout * 1000;
  let last = "no response";
  while (Date.now() < deadline) {
    if (interrupted) throw new Error("interrupted");
    try {
      const response = await fetch(`${base}/catalog/record_1`, { redirect: "manual", signal: AbortSignal.timeout(1000) });
      await response.arrayBuffer();
      if (response.status === 200) return;
      last = `HTTP ${response.status}`;
    } catch (e) { last = e.message; }
    await sleep(100);
  }
  throw new Error(`not ready in ${options.startupTimeout}s: ${last}`);
}
async function coldStart(name, source, target, image, raw) {
  await owned(["create", ...appArgs(name, source, image)], name);
  const probe = `${name}-probe`;
  const path = "/catalog/record_1";
  try {
    await owned(["run", "-d", "--network", network, ...probeCpus.args, "--memory", "256m", ...mount, nodeImage, "node", "/bench/catalog/cold.mjs", `http://${name}:8080`, path, String(options.startupTimeout)], probe);
    const deadline = Date.now() + 10000;
    while (!(await docker(["logs", probe])).includes("catalog-probe-ready")) {
      if (Date.now() > deadline) throw new Error("cold sidecar did not become ready");
      await sleep(50);
    }
    await docker(["start", name], { timeout: containerSetupTimeoutMs });
    const exit = await docker(["wait", probe], { timeout: (options.startupTimeout + 5) * 1000 });
    const output = await docker(["logs", probe]);
    writeFileSync(join(raw, "cold.log"), output);
    assert.equal(exit, "0", `cold probe: ${output}`);
    const result = JSON.parse(output.split("\n").findLast((line) => line.startsWith("{")));
    const info = await inspect(name);
    if (contract.wideLayout(loadLayout)) {
      const observed = await inspect(probe);
      const client = containerEvidence(observed);
      assert.match(client.id, /^[a-f0-9]{64}$/);
      assert.ok(!timedIds.has(client.id), "cold probe container reused");
      timedIds.add(client.id);
      assert.equal(client.runId, runId);
      assert.equal(observed.Name, `/${probe}`);
      assert.equal(client.imageId, summary.tools.upstream.imageId);
      assert.deepEqual(observed.Config.Cmd, ["node", "/bench/catalog/cold.mjs", `http://${name}:8080`, path, String(options.startupTimeout)]);
      assert.equal(client.quotaNanoCpus, probeCpus.quota * 1e9, "cold probe quota differs");
      assert.equal(client.cpuset, probeCpus.cpuset, "cold probe affinity differs");
      assert.equal(client.memoryBytes, 256 * 2 ** 20);
      assert.ok(Date.parse(client.startedAt) <= Date.parse(info.State.StartedAt)
        && Date.parse(observed.State.FinishedAt) >= Date.parse(result.first200At), "cold probe lifetime differs");
    }
    assert.equal(result.path, path);
    assert.ok(Date.parse(info.State.StartedAt) >= previous.finishedAt, "cold app started before the previous phase finished");
    const ms = Date.parse(result.first200At) - Date.parse(info.State.StartedAt);
    assert.ok(ms >= 0 && ms <= options.startupTimeout * 1000, "invalid Docker-host cold clock");
    const cold = { ...result, first200MsFromContainerStart: ms, containerStartedAt: info.State.StartedAt, clock: "Docker host wall clock; container start, not process exec; polling interval 10ms", measuredBeforeReadinessOrWarmup: true };
    writeFileSync(join(raw, "cold.json"), JSON.stringify(cold, null, 2));
    return cold;
  } finally { await remove(probe); }
}
async function cpu(containers) {
  const ids = await Promise.all(containers.map(async (name) => [name, (await inspect(name)).Id]));
  const usage = JSON.parse(await docker(["exec", cpuName, "node", "/bench/catalog/cgroup.mjs", ...ids.map(([, id]) => id)], { timeout: 15000 }));
  return { ids: Object.fromEntries(ids), values: Object.fromEntries(ids.map(([name, id]) => { assert.ok(Number.isSafeInteger(usage[id]), "missing CPU counter"); return [name, usage[id]]; })) };
}
const timedIds = new Set(), participants = [];
let previous = {}, lastCheck;
async function load(subject, raw) {
  try {
    const observed = await collectTimedPhase({ summary, raw, docker, owned, inspect, remove, cpu, sampleStats, cpus, mount,
      k6Image, upstreamControl, previous }, subject);
    assert.equal(observed.upstreamId, lastCheck.upstream.Id, "upstream replaced after checks");
    if (!previous.workerEvidence) {
      assert.deepEqual(verifyControl(lastCheck.workerAfter), verifyControl(observed.workerEvidence.before), "worker identity changed after correctness");
      assert.equal(observed.workerEvidence.before.epoch, lastCheck.workerAfter.epoch + 1, "preflight reset epoch missing");
    }
    assert.ok(!timedIds.has(observed.loadId), "load container reused");
    timedIds.add(observed.loadId);
    participants.push(...observed.participants);
    previous = observed;
    return observed;
  } catch (error) {
    try {
      const failed = failedPhaseState((key) => JSON.parse(readFileSync(join(raw, key), "utf8")), subject.phase);
      if (failed) previous = failed;
    } catch { /* A failure before the boundary is saved has no continuity state. */ }
    throw error;
  }
}

let suiteStage = "suite";
try {
  save();
  summary.commit = await command("git", ["rev-parse", "HEAD"]);
  summary.dirty = (await command("git", ["status", "--porcelain"])).length > 0;
  summary.host.docker = await docker(["version", "--format", "{{.Server.Version}}"]);
  summary.host.node = process.version;
  const fixture = readFileSync(join(fixtureDir, "catalog.json"));
  const catalog = validateCatalog(JSON.parse(fixture));
  const generated = (await import("./fixtures.mjs")).records();
  assert.deepEqual(catalog, generated, "generated fixture is stale: run node bench/catalog/fixtures.mjs");
  summary.fixtureSha256 = createHash("sha256").update(fixture).digest("hex");
  if (group) summary.targetFailures = [];
  writeFileSync(join(folder, "fixture.json"), fixture);
  for (const app of options.apps) {
    const entry = summary.apps[app] = { label: (inventory[app] ?? catalogPeers[app]).label, image: `cb-catalog-${app}`, checks: {}, runs: {}, phases: {} };
    if (options.runtimeVersions) entry.runtimeObservation = { status: "unavailable", reason: "fixture-parity-not-complete" };
    try {
      if (options.build) {
        log(`building ${app}`);
        const context = app === "corten" ? repo : join(repo, "bench/fullstack/apps", app);
        const dockerfile = app === "corten" ? join(here, "corten/Dockerfile") : join(context, "Dockerfile");
        await docker(["build", "-t", entry.image, "-f", dockerfile, ...(app === "corten" ? ["--build-arg", "CATALOG_LEAN=1"] : []), context], { timeout: imageBuildTimeoutMs, file: join(folder, `build-${app}.log`) });
      }
      const image = JSON.parse(await docker(["image", "inspect", entry.image]))[0];
      assert.match(image.Id, /^sha256:[0-9a-f]{64}$/);
      assert.ok(Number.isSafeInteger(image.Size) && image.Size > 0, "missing app image size");
      entry.imageId = image.Id;
      entry.imageBytes = image.Size;
      entry.imageExecution = imageCommandEvidence(image);
      writeFileSync(join(folder, `image-${app}.json`), JSON.stringify({ imageId: image.Id, imageBytes: image.Size,
        commit: summary.commit, built: options.build, execution: entry.imageExecution }, null, 2));
    } catch (e) { fail(app, null, "build/image", e); }
    save();
  }
  await docker(["network", "create", "--label", `${label}=${runId}`, network]);
  summary.networkCreated = true;
  suiteStage = "upstream preparation";
  await owned(["create", "--pull=missing", "--network", network, ...cpus.api.args, "--memory", "512m", "-p", "127.0.0.1::8080", ...mount,
    "-v", `${fixtureDir}:/fixtures:ro`, nodeImage, ...(group ? workerCommand : ["node", "/bench/catalog/upstream.mjs"])], upstreamName,
    { timeout: 10 * 60 * 1000, file: join(folder, "prepare-upstream.log"), capture: false });
  suiteStage = "upstream startup";
  await docker(["start", upstreamName], { timeout: containerSetupTimeoutMs });
  const upstreamImageId = (await inspect(upstreamName)).Image;
  const upstreamImageInfo = JSON.parse(await docker(["image", "inspect", upstreamImageId]))[0];
  assert.equal(upstreamImageInfo.Id, upstreamImageId);
  summary.tools = { upstream: { image: nodeImage, imageId: upstreamImageId, execution: imageCommandEvidence(upstreamImageInfo) } };
  const upstream = await portOf(upstreamName);
  upstreamBase = upstream;
  const upstreamDeadline = Date.now() + 20000;
  while (true) {
    try { const response = await fetch(`${upstream}/health`, { signal: AbortSignal.timeout(1000) }); await response.text(); if (response.ok) break; } catch {}
    if (Date.now() > upstreamDeadline) throw new Error("catalog upstream did not start");
    await sleep(100);
  }
  suiteStage = "suite";
  const version = JSON.parse(readFileSync(join(repo, "package.json"), "utf8")).devDependencies["@playwright/test"];
  assert.match(version, /^\d+\.\d+\.\d+$/, "Playwright must have a pinned image-compatible version");
  const checkerImage = `mcr.microsoft.com/playwright:v${version}-noble`;
  let checker;
  try { checker = JSON.parse(await docker(["image", "inspect", checkerImage]))[0]; }
  catch {
    await pullChecker(docker, checkerImage, join(folder, "pull-checker.log"));
    checker = JSON.parse(await docker(["image", "inspect", checkerImage]))[0];
  }
  summary.tools.checker = { image: checkerImage, imageId: checker.Id, execution: imageCommandEvidence(checker), isolation: "owned PID namespace/cgroup; force-removed in finally, independent of Node/browser process groups" };
  writeFileSync(join(folder, "tools.json"), JSON.stringify(summary.tools, null, 2));
    for (const source of sources) for (const app of options.apps) {
      // No await between admission and startApp dispatch. An in-flight start still goes through its finally.
      checkInterrupted();
      const entry = summary.apps[app];
      if (!entry.imageId) continue;
      const name = `${runId}-${app}`;
      if (failedStarts.get(name) === "blocked") continue;
      const out = join(folder, source, app);
      const checkContainer = `${name}-check`;
      mkdirSync(out, { recursive: true });
      try {
        log(`checking ${app} ${source}`);
        await startApp(appArgs(name, source, entry.imageId), name, join(out, "app-start.failure.json"));
        const base = await portOf(name);
        await ready(base);
        // Chromium starts a separate process group. A host Node/group kill cannot
        // reliably reap it, so timeout cleanup removes its entire owned PID namespace.
        // Share ONLY the app's network namespace, not its PID namespace: loopback
        // stays a trustworthy browser origin without disabling security features.
        const workerBefore = group ? await upstreamControl() : undefined;
        await owned(["create", "--network", `container:${name}`, ...probeCpus.args, "--memory", "2g", "--shm-size", "1g", "-v", `${repo}:/repo:ro`, "-v", `${out}:/results`,
          "-e", "PLAYWRIGHT_BROWSERS_PATH=/ms-playwright", checker.Id, "node", "/repo/bench/catalog/check.mjs", "http://127.0.0.1:8080", source, apiBase,
          "/results/checks.json", ...(leanApps.includes(app) ? [app] : [])], checkContainer);
        let checkerFailure, boundary;
        try { await docker(["start", "-a", checkContainer], { timeout: 15 * 60 * 1000, file: join(out, "checks.log") }); }
        catch (error) { checkerFailure = error; }
        finally {
          try {
            boundary = { checker: checkBoundaryEvidence(await inspect(checkContainer)), runtime: checkBoundaryEvidence(await inspect(name)), upstream: checkBoundaryEvidence(await inspect(upstreamName)),
              exit: checkerFailure ? checkerFailure.exit : { code: 0, signal: null, expired: false, interrupted: false },
              ...(group ? { workerBefore, workerAfter: await upstreamControl() } : {}) };
            writeFileSync(join(out, "checker.json"), JSON.stringify(boundary, null, 2));
          } finally { await remove(checkContainer); }
        }
        let checked;
        if (checkerFailure) {
          checked = readFailedCheck(join(out, "checks.json.failure.json"), checkerFailure, (failure) => {
            verifyFailedCheck(failure, source); verifyCheckBoundary(boundary, summary, app, source, true);
            verifyAttemptWindow(failure, { startedAt: Date.parse(boundary.checker.State.StartedAt), finishedAt: Date.parse(boundary.checker.State.FinishedAt) });
          });
          writeFileSync(join(out, "checks.json"), JSON.stringify(checked, null, 2));
        } else checked = JSON.parse(readFileSync(join(out, "checks.json"), "utf8"));
        if (!checked.failure && leanApps.includes(app)) verifyDocumentHeaderChecks(checked.documentHeaders, catalog, source);
        if (group) {
          if (!checked.failure) {
            verifyCheckBoundary(boundary, summary, app, source, false);
            assert.ok(completeChecks(checked, source), "incomplete functional checks");
            assert.deepEqual(loggedReceipt(readFileSync(join(out, "checks.log"), "utf8")), checked, "checker stdout receipt differs");
          }
          if (lastCheck) {
            assert.equal(lastCheck.upstream.Id, boundary.upstream.Id, "upstream replaced between checks");
            assert.deepEqual(verifyControl(lastCheck.workerAfter), verifyControl(workerBefore), "worker changed between checks");
            assert.equal(workerBefore.epoch, lastCheck.workerAfter.epoch, "worker check epoch changed between checkers");
          }
          lastCheck = boundary;
          previous.finishedAt = Date.parse(boundary.checker.State.FinishedAt);
          participants.push({ id: boundary.upstream.Id, lifetime: { restarts: boundary.upstream.RestartCount, state: boundary.upstream.State } });
          checked.qualification = qualificationIdentity(group, app, source, entry.imageId);
          writeFileSync(join(out, "qualification.json"), JSON.stringify(checked, null, 2));
        }
        entry.checks[source] = checked;
        if (!checked.failure) {
          assert.equal(checked.jsonRecords, 500, "incomplete JSON checks");
          assert.equal(checked.profiles.length, 8, "incomplete browser profiles");
          if (options.runtimeVersions && source === "fixture") {
            entry.runtimeObservation = await observeRuntime(
              (probe) => probeRuntimeImage(`${name}-version`, join(out, ".runtime-version.cid"), probe), { app, image: entry.imageId });
          }
        }
      } catch (e) { fail(app, source, "checks", e); }
      finally {
        if (active.has(checkContainer)) await remove(checkContainer);
        try { await collectLogs(name, join(out, "app.log"), "app logs"); } catch (e) { fail(app, source, "app logs", e); }
        await remove(name);
      }
      save();
    }
  const targetFailed = Object.values(summary.apps).some((entry) => Object.values(entry.checks).some((check) => check.failure));
  summary.checksPassed = summary.failures.length === 0 && !targetFailed;
  if (targetFailed) summary.timingDisposition = "gated-functional";
  save();
  if (summary.failures.length) throw new Error("parity failed; no app will be load-tested");
  if (summary.checksPassed && !options.checkOnly) {
    summary.tools.k6 = await describeK6(docker, ["--label", `${label}=${runId}`], { pullLog: join(folder, "pull-k6.log") });
    summary.tools.k6Execution = imageCommandEvidence(JSON.parse(await docker(["image", "inspect", summary.tools.k6.imageId]))[0]);
    writeFileSync(join(folder, "tools.json"), JSON.stringify(summary.tools, null, 2));
    await owned(["run", "-d", "--network", "none", "--cpus", "1", ...(probeCpus.cpuset ? ["--cpuset-cpus", probeCpus.cpuset] : []), "--memory", "128m", "--cgroupns=host", "-v", "/sys/fs/cgroup:/sys/fs/cgroup:ro", ...mount,
      nodeImage, "node", "-e", "setInterval(() => {}, 1000)"], cpuName);
    for (const subject of preflightCases) {
      checkInterrupted();
      const name = `${runId}-corten`, raw = join(folder, "preflight", subject.source);
      mkdirSync(raw, { recursive: true });
      try {
        await startApp(appArgs(name, subject.source, summary.apps.corten.imageId), name, join(raw, "app-start.failure.json"));
        await ready(await portOf(name));
        const instance = containerEvidence(await inspect(name));
        assert.ok(!timedIds.has(instance.id), "preflight app reused");
        timedIds.add(instance.id);
        writeFileSync(join(raw, "container.json"), JSON.stringify(instance, null, 2));
        for (const phase of ["warmup", "sat256"]) {
          const timedSubject = { ...subject, phase, seconds: phase === "warmup" ? options.warmup : options.duration, instance };
          log(`apparatus preflight corten ${subject.source} ${phase}`);
          admission(summary, await load(timedSubject, raw));
        }
      } finally { await remove(name); }
    }
    const containers = (await docker(["ps", "-a", "--filter", `name=^/${runId}-corten$`, "--format", "{{.ID}}"])).split("\n").filter(Boolean);
    assert.equal(containers.length, 0, "preflight app remains");
    summary.apparatusPreflight = "passed";
    for (const { app, pass, source, target, ...profile } of plan) {
      const entry = summary.apps[app];
      const name = `${runId}-${app}`;
      const key = `${source}-${target}`;
      const raw = join(folder, source, app, `p${pass}-${target}`);
      mkdirSync(raw);
      const run = { pass, complete: false, phases: {} };
      run.evidence = { app, ...profile, source, target, imageId: entry.imageId };
      (entry.runs[key] ??= []).push(run);
      try {
        log(`cold ${app} ${source} ${target} pass ${pass}`);
        run.cold = await coldStart(name, source, target, entry.imageId, raw);
        previous.finishedAt = Date.parse(run.cold.first200At);
        const instance = containerEvidence(await inspect(name));
        assert.equal(instance.startedAt, run.cold.containerStartedAt);
        assert.ok(!timedIds.has(instance.id), "timed app reused across runs");
        timedIds.add(instance.id);
        writeFileSync(join(raw, "container.json"), JSON.stringify(instance, null, 2));
        log(`warmup ${app} ${source} ${target} pass ${pass}`);
        run.warmup = (await load({ app, source, target, phase: "warmup", seconds: options.warmup, instance }, raw)).metrics;
        for (const phase of phases) {
          log(`${app} ${source} ${target} ${phase} pass ${pass}`);
          run.phases[phase] = (await load({ app, source, target, phase, seconds: options.duration, instance }, raw)).metrics;
          if (run.phases[phase].outcome === "failed") summary.targetFailures.push({ app, source, target, pass, phase,
            failed: run.phases[phase].failed, timeouts: run.phases[phase].timeouts, httpErrors: run.phases[phase].httpErrors, dropped: run.phases[phase].dropped });
          save();
        }
        run.complete = true;
        run.outcome = phases.some((phase) => run.phases[phase].outcome === "failed") ? "failed" : "passed";
      } catch (e) { run.failed = e.message; fail(app, source, `load ${target} pass ${pass}`, e); }
      finally {
        try { await collectLogs(name, join(raw, "app.log"), "app logs"); } catch (e) { fail(app, source, "app logs", e); }
        await remove(name);
      }
      for (const phase of phases) {
        const runs = entry.runs[key].filter((r) => r.phases[phase]).map((r) => r.phases[phase]);
        (entry.phases[key] ??= {})[phase] = { ...aggregate(runs), asked: options.passes };
      }
      save();
    }
    verifyTimedContinuity(participants);
  }
  summary.complete = summary.checksPassed && summary.failures.length === 0 && !(summary.targetFailures?.length);
  if (group && !options.checkOnly) summary.attemptComplete = summary.failures.length === 0
    && (targetFailed || Object.values(summary.apps).every((entry) => Object.values(entry.runs).every((runs) => runs.length === options.passes && runs.every((r) => r.complete))));
} catch (e) { fail(null, null, suiteStage, e); }
finally {
  if (group && summary.tools?.upstream) {
    try { await collectLogs(upstreamName, join(folder, "upstream.log"), "upstream logs", { cleanup: true }); }
    catch (e) { fail(null, null, "upstream logs", e); summary.complete = false; summary.attemptComplete = false; }
  }
  for (const name of [...active].reverse()) {
    try { await remove(name); } catch (e) { summary.cleanupFailures.push({ resource: name, error: e.message }); }
  }
  if (failedStarts.size) {
    try { await sweepBlockedStarts(); } catch (e) { recordStartCleanup(runId, e); }
  }
  try {
    const found = await docker(["network", "ls", "--filter", `name=^${network}$`, "--format", "{{.ID}}"], { cleanup: true });
    if (found) {
      const info = JSON.parse(await docker(["network", "inspect", network], { cleanup: true }))[0];
      assert.equal(info.Labels?.[label], runId, "refusing unowned network cleanup");
      await docker(["network", "rm", info.Id], { cleanup: true });
    }
  } catch (e) { summary.cleanupFailures.push({ resource: network, error: e.message }); }
  try {
    const inventory = "final container inventory";
    const containers = failedStarts.size
      ? await listedContainers(inventory, args => cleanupDocker(inventory, args, { cleanup: true }), [`label=${label}=${runId}`])
      : (await docker(["ps", "-a", "--filter", `label=${label}=${runId}`, "--format", "{{.ID}}"], { cleanup: true })).split("\n").filter(Boolean);
    const networks = (await docker(["network", "ls", "--filter", `label=${label}=${runId}`, "--format", "{{.ID}}"], { cleanup: true })).split("\n").filter(Boolean);
    writeFileSync(join(folder, "cleanup.json"), JSON.stringify({ runId, containers, networks }, null, 2));
    if (failedStarts.size && containers.length) throw new CleanupUnconfirmed(inventory, "owned containers remain");
    assert.deepEqual(containers, [], "owned containers remain");
    assert.deepEqual(networks, [], "owned networks remain");
  } catch (e) { summary.cleanupFailures.push({ resource: runId, error: e.message }); }
  if (group) {
    try {
      summary.commitAfter = await command("git", ["rev-parse", "HEAD"], { cleanup: true });
      summary.dirtyAfter = (await command("git", ["status", "--porcelain"], { cleanup: true })).length > 0;
      assert.equal(summary.commitAfter, summary.commit, "HEAD changed during catalog group run");
      assert.equal(summary.dirtyAfter, false, "tree dirty after catalog group run");
      assert.equal(summary.dirty, false, "tree dirty before catalog group run");
    } catch (e) { summary.complete = false; fail(null, null, "tree provenance", e); }
  }
  summary.finishedAt = new Date().toISOString();
  summary.complete &&= !interrupted && summary.cleanupFailures.length === 0;
  if (summary.attemptComplete !== undefined) summary.attemptComplete &&= !interrupted && summary.cleanupFailures.length === 0 && summary.failures.length === 0;
  if (summary.attemptComplete) {
    try { assert.ok(inspectCatalog(summary, summary.commit).attemptComplete, "incomplete Catalog Page summary"); }
    catch (e) { summary.complete = false; summary.attemptComplete = false; fail(null, null, "summary", e); }
  }
  save();
}
log(`${workload} ${options.round}: ${summary.complete ? "PASS" : "FAIL"}; ${join(folder, "summary.json")}`);
if (!summary.complete) process.exitCode = 1;
