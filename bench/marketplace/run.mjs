// Marketplace-v2: official r17 onward; wN permits explicit development subsets/checks.
// node bench/marketplace/run.mjs r17 --build --passes 3
import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { hostname, platform, release } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterPhase, browserRowsSchema, cpuSettings, imageBuildTimeoutMs, imageProvenance, inventory, parseArgs, passPlan, phaseEnd, phases, profileEncoding, rawPassName, readLoadSummary, readOutcome, recordRuntimeObservations, resultSchema, sources, stageAggregate, statsPhaseErrors, timedProfilesFor, upstreamErrors } from "./run-contract.mjs";
import { locales, workload } from "./contract.mjs";
import { admitted, boundedFeatureProfile, boundedQualificationSettings, validateActiveQualification } from "./feature-contract.mjs";
import { validateMarketplace } from "./records.mjs";
import { commandRunner } from "../catalog/output.mjs";
import { sampleStats } from "../catalog/stats.mjs";
import { browserAcceptEncoding, containerReceipt, encodingSampleWindowMs, evidenceVersion, imageReceipt, loadCommand, nodeImage, readLoadWithCoding, runtimeObservationsFile, sourceTree, validateEncodingSamples } from "./raw-contract.mjs";
import { retainLoadEvidence } from "./load-evidence.mjs";
import { describeK6, k6Image } from "../load-tool.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../..");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const options = parseArgs(process.argv.slice(2), inventory);
const schema = options.browserRows ? browserRowsSchema : resultSchema;
const timedProfiles = timedProfilesFor(schema);
const cpus = cpuSettings(process.env);
const runId = `marketplace-${options.round}-${randomBytes(5).toString("hex")}`;
const network = `${runId}-net`;
const label = "run.corten.marketplace";
// One droplet's part of a split round (#816) writes results/<round>/d<k>; the collector merges them.
const folder = options.part ? join(here, "results", options.round, `d${options.part.index}`) : join(here, "results", options.round);
mkdirSync(dirname(folder), { recursive: true });
// Atomic reservation: another invocation or an old failed run cannot be overwritten.
mkdirSync(folder);
const summary = { schema, evidenceVersion, workload, round: options.round, runId, options, startedAt: new Date().toISOString(), complete: false, checksPassed: false, failures: [], cleanupFailures: [], apps: {}, host: { hostname: hostname(), platform: platform(), release: release() },
  scope: "marketplace-v2 rich localized rendering/JSON load only; fullstack bytes, build-cost, instructions and browser-timing measurements are not ported",
  measurement: { profiles: timedProfiles, cpus, appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20, encoding: options.browserRows ? "identity+browser" : "identity",
    ...(options.browserRows ? { browserAcceptEncoding } : {}), fixedRate: options.rate,
    upstream: "single Node process, even with a two-CPU quota; high upstream CPU can limit API-mode throughput; closed-loop VUs alone do not prove app saturation",
    cpuWindow: "cgroup v2 usage_usec before/after docker start -a of k6; includes small Docker command/idle windows, not only HTTP handler CPU", coldClock: "Docker-host container StartedAt to first complete 200, not process exec" } };
const save = () => { writeFileSync(join(folder, "summary.json.tmp"), JSON.stringify(summary, null, 2)); renameSync(join(folder, "summary.json.tmp"), join(folder, "summary.json")); };
const log = (message) => { const line = `${new Date().toISOString()} ${message}`; console.log(line); appendFileSync(join(folder, "run.log"), `${line}\n`); };
if (options.group) Object.assign(summary.measurement, { featureProfile: boundedFeatureProfile, qualificationSettings: boundedQualificationSettings });
const active = new Set();
const created = [], removed = [], images = {}, toolImages = {};
const retain = (path, value) => writeFileSync(path, JSON.stringify(value, null, 2));
const receipt = async (name) => containerReceipt(await inspect(name));
let tree;
let interrupted = false;
const { command, interrupt } = commandRunner({ cwd: repo, interrupted: () => interrupted, interruptMessage: "marketplace run interrupted" });
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => { interrupted = true; interrupt(); });
const docker = (args, opts) => command("docker", args, opts);
const inspect = async (name, cleanup = false) => JSON.parse(await docker(["inspect", name], { cleanup }))[0];
// The app's container stopped during a load phase: its outcome under the profile, not a failure.
class AppStopped extends Error {
  constructor(stop) {
    super(`app container ${stop.oomKilled ? "OOM-killed" : "exited"} during ${stop.phase} (exit ${stop.exitCode}, OOMKilled ${stop.oomKilled})`);
    this.stop = stop;
  }
}
const fail = (app, source, stage, error) => {
  const failure = { app, source, stage, error: error.stack ?? String(error) };
  summary.failures.push(failure);
  if (app && summary.apps[app]) (summary.apps[app].failures ??= []).push(failure);
  log(`${app ?? "suite"} ${source ?? ""} ${stage} FAILED: ${error.message ?? error}`);
  save();
};
const owned = async (args, name) => {
  active.add(name);
  await docker([args[0], "--name", name, "--label", `${label}=${runId}`, ...args.slice(1)]);
  const info = await inspect(name);
  created.push({ kind: "container", id: info.Id, name });
  // All runner-supplied mounts are binds; image-declared volumes are anonymous.
  for (const m of info.Mounts.filter((m) => m.Type === "volume")) {
    assert.match(m.Name, /^[a-f0-9]{64}$/);
    created.push({ kind: "volume", id: m.Name, name: m.Name });
  }
  return name;
};
async function remove(name) {
  // A failed create might not have created anything. A collision is never ours to stop.
  const list = await docker(["ps", "-a", "--filter", `name=^/${name}$`, "--format", "{{.ID}}"], { cleanup: true });
  if (list) {
    const info = await inspect(name, true);
    assert.equal(info.Config.Labels?.[label], runId, `refusing cleanup of unowned ${name}`);
    assert.equal(await docker(["rm", "-f", "-v", info.Id], { cleanup: true }), info.Id);
    removed.push({ kind: "container", id: info.Id, name });
    for (const m of info.Mounts.filter((m) => m.Type === "volume")) {
      assert.equal(await docker(["volume", "ls", "--filter", `name=^${m.Name}$`, "--format", "{{.Name}}"], { cleanup: true }), "", "anonymous volume survived container cleanup");
      removed.push({ kind: "volume", id: m.Name, name: m.Name });
    }
  }
  active.delete(name);
}
async function portOf(name) {
  const info = await inspect(name);
  const port = info.NetworkSettings.Ports["8080/tcp"]?.[0]?.HostPort;
  assert.ok(port, `${name}: no private host port`);
  return `http://127.0.0.1:${port}`;
}
const fixtureDir = join(here, "fixtures");
const mount = ["-v", `${join(repo, "bench")}:/bench:ro`];
const upstreamName = `${runId}-upstream`;
const cpuName = `${runId}-cpu`;
const apiBase = `http://${upstreamName}:8080`;
// StartedAt of the containers a load phase depends on, from when each was created: a stop of the
// app is its outcome only while they are still the same running containers (phaseEnd).
const startedAt = {};
let upstreamUrl = null;
async function upstreamCounters() {
  const response = await fetch(`${upstreamUrl}/__marketplace/control`, { signal: AbortSignal.timeout(5000) });
  assert.equal(response.status, 200, "upstream counters unavailable");
  return response.json();
}
function appArgs(name, source, image) {
  return ["--network", network, ...cpus.app.args, "--memory", "1g", "-p", "127.0.0.1::8080",
    "-v", `${fixtureDir}:/fixtures:ro`, "-e", `MARKETPLACE_SOURCE=${source}`, "-e", "MARKETPLACE_FIXTURE_PATH=/fixtures/marketplace.json",
    "-e", `API_BASE=${apiBase}`, "-e", "PORT=8080", "-e", `HOSTS=${name},localhost,127.0.0.1`,
    ...(options.group ? ["--ulimit", "nofile=65536:65536", "-e", `PROFILE=${boundedQualificationSettings.nativeProfile}`, "-e", `MAX_CONNECTIONS=${boundedQualificationSettings.maxConnections}`] : []), image];
}
async function ready(base) {
  const deadline = Date.now() + options.startupTimeout * 1000;
  let last = "no response";
  while (Date.now() < deadline) {
    if (interrupted) throw new Error("interrupted");
    try {
      const response = await fetch(`${base}/marketplace/en-US/item_1`, { redirect: "manual", signal: AbortSignal.timeout(1000) });
      await response.arrayBuffer();
      if (response.status === 200) return;
      last = `HTTP ${response.status}`;
    } catch (e) { last = e.message; }
    await sleep(100);
  }
  throw new Error(`not ready in ${options.startupTimeout}s: ${last}`);
}
async function encodingSample(app, source, checkedApp) {
  const binding = async () => {
    let i;
    try { i = JSON.parse(await docker(["inspect", checkedApp.id], { timeout: 5000 }))[0]; }
    catch { throw new Error("encoding sample app inspection failed"); }
    const port = i?.NetworkSettings?.Ports?.["8080/tcp"]?.[0];
    assert.ok(i?.Id === checkedApp.id && i.Image === checkedApp.imageId && i.Config?.Labels?.[label] === runId &&
      i.Config.Env?.includes(`MARKETPLACE_SOURCE=${source}`) && i.State?.Running && !i.State.OOMKilled &&
      i.State.StartedAt === checkedApp.state.StartedAt && !i.State.Restarting &&
      port?.HostIp === "127.0.0.1" && /^\d{1,5}$/.test(port.HostPort), "encoding sample app identity or private port differs");
    return { id: i.Id, startedAt: i.State.StartedAt, base: `http://127.0.0.1:${port.HostPort}` };
  };
  const { base } = await binding();
  const { sampleBrowserEncoding } = await import("./qualify.mjs");
  const startedAt = new Date().toISOString();
  const samples = await sampleBrowserEncoding({ base });
  const finishedAt = new Date().toISOString();
  assert.ok(Date.parse(finishedAt) >= Date.parse(startedAt) && Date.parse(finishedAt) - Date.parse(startedAt) <= encodingSampleWindowMs,
    "encoding sample window exceeded its bound");
  const after = await binding();
  assert.ok(after.base === base, "encoding sample private port changed");
  const checkedAfter = { appId: after.id, startedAt: after.startedAt, observedAt: new Date().toISOString() };
  assert.ok(checkedAfter.observedAt >= finishedAt, "encoding sample recheck clock moved backwards");
  validateEncodingSamples(samples);
  return { identity: { app, source, appId: checkedApp.id, imageId: checkedApp.imageId }, startedAt, finishedAt, checkedAfter, samples };
}
async function coldStart(name, source, target, image, raw) {
  await owned(["create", ...appArgs(name, source, image)], name);
  const probe = `${name}-probe`;
  const path = target === "json" ? "/api/marketplace/item_1" : `/marketplace/${locales[0]}/item_1`;
  try {
    await owned(["run", "-d", "--network", network, ...cpus.load.args, "--memory", "256m", ...mount, nodeImage, "node", "/bench/catalog/cold.mjs", `http://${name}:8080`, path, String(options.startupTimeout)], probe);
    retain(join(raw, "probe-container.json"), await receipt(probe));
    const deadline = Date.now() + 10000;
    while (!(await docker(["logs", probe])).includes("catalog-probe-ready")) {
      if (Date.now() > deadline) throw new Error("cold sidecar did not become ready");
      await sleep(50);
    }
    await docker(["start", name]);
    const exit = await docker(["wait", probe], { timeout: (options.startupTimeout + 5) * 1000 });
    const output = await docker(["logs", probe]);
    writeFileSync(join(raw, "cold.log"), output);
    assert.equal(exit, "0", `cold probe: ${output}`);
    const result = JSON.parse(output.split("\n").findLast((line) => line.startsWith("{")));
    const info = await inspect(name);
    retain(join(raw, "cold-container.json"), containerReceipt(info));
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
  return Object.fromEntries(ids.map(([name, id]) => { assert.ok(Number.isSafeInteger(usage[id]), "missing CPU counter"); return [name, usage[id]]; }));
}
async function load(name, profile, phase, seconds, raw, pass) {
  const { source, locale, target } = profile;
  const container = `${runId}-k6`;
  const env = [...(target === "page" ? ["-e", `LOCALE=${summary.currentLocale}`] : []), "-e", `BASE=http://${name}:8080`, "-e", `TARGET=${target}`, "-e", `DURATION=${seconds}s`, "-e", `MODE=${phase === "fixed" ? "fixed" : "closed"}`,
    "-e", `RATE=${options.rate}`, "-e", `VUS=${phase === "sat256" ? 256 : phase === "warmup" ? 32 : 64}`];
  const samples = phase === "warmup" ? [] : [name, ...(summary.currentSource === "api" ? [upstreamName] : [])];
  const reads = summary.currentSource === "api" ? await upstreamCounters() : null;
  // Before the k6 container exists: an app that stopped earlier stopped outside this phase (phaseEnd).
  const phaseStartMs = Date.now();
  let before = {};
  let sampler;
  let stats;
  // What failed during the phase, at which step and when: phaseEnd decides what the app's stop explains.
  const errors = [];
  const failed = (step, error) => errors.push({ step, error, at: new Date().toISOString() });
  let step = "k6";
  try {
    await owned(["create", "--network", network, ...cpus.load.args, "--memory", "2g", "--sysctl", "net.ipv4.ip_local_port_range=1024 65535", "--sysctl", "net.ipv4.tcp_tw_reuse=1", ...mount, ...env,
      k6Image, ...loadCommand(profile)], container);
    step = "cpu";
    before = samples.length ? await cpu(samples) : {};
    // Starting the sampler is not a stats read: a failure here is never explained by a stop.
    step = "sampler";
    sampler = samples.length ? sampleStats(samples, join(raw, `${phase}-stats.log`), seconds + 35) : null;
    step = "k6";
    await docker(["start", "-a", container], { timeout: (seconds + 25) * 1000, file: join(raw, `${phase}.log`) });
  } catch (e) { failed(step, e); }
  finally {
    // Retain sampler failures even when the app itself stopped under load.
    try { if (sampler) stats = await sampler.stop(); }
    catch (e) { for (const fault of statsPhaseErrors(e)) errors.push(fault); }
  }
  try {
    let appReceipt;
    const { after, seen } = await afterPhase({ pass, phase, phaseStart: new Date(phaseStartMs).toISOString() }, errors, {
      app: async () => { appReceipt = await receipt(name); return appReceipt.state; },
      counters: async () => (samples.length && Object.keys(before).length ? cpu(samples) : {}),
      // Preserve failed k6 summaries as well as stderr. An absent summary never passes.
      summary: () => retainLoadEvidence(docker, container, raw, phase),
      sidecars: () => Promise.all([cpuName, ...(reads ? [upstreamName] : [])].map(async (n) => ({ name: n, startedAt: startedAt[n], state: await inspect(n).then((i) => i.State, () => null) }))),
      events: async () => {
        const lines = await docker(["events", "--since", String(phaseStartMs / 1000), "--until", String(Date.now() / 1000), "--filter", "type=container", "--filter", `container=${name}`, "--format", "{{.Action}}|{{.TimeNano}}"]);
        return lines.split("\n").filter(Boolean).map((line) => ({ action: line.slice(0, line.lastIndexOf("|")), ms: Number(line.slice(line.lastIndexOf("|") + 1)) / 1e6 })).filter((e) => e.ms >= phaseStartMs);
      },
    }, (e) => log(`${name} ${phase}: ${e.step} failed in a phase with an app stop: ${String(e.error?.message ?? e.error).split("\n")[0]}`));
    const counters = Object.fromEntries(samples.filter((n) => before[n] !== undefined && after[n] !== undefined).map((n) => { assert.ok(after[n] >= before[n], "CPU counter moved backwards"); return [n, { usec: after[n] - before[n] }]; }));
    writeFileSync(join(raw, `${phase}-cpu.json`), JSON.stringify(counters, null, 2));
    const upstreamReads = reads ? { before: reads, after: await upstreamCounters() } : null;
    retain(join(raw, `${phase}-receipt.json`), { evidenceVersion,
      identity: { app: name.slice(runId.length + 1), source, locale, target, pass, phase, ...(options.browserRows ? { encoding: profileEncoding(profile) } : {}) },
      app: appReceipt, load: await receipt(container), cpu: await receipt(cpuName), upstream: reads ? await receipt(upstreamName) : null,
      before, after, upstreamReads, finishedAt: new Date().toISOString(),
      seen: { ...seen, summary: undefined, errors: seen.errors.map((e) => ({ ...e, error: String(e.error?.message ?? e.error) })) } });
    // Throws for a harness or parity failure, including one the app's stop does not explain (#1128).
    const stop = phaseEnd(seen);
    let coding;
    if (options.browserRows) ({ coding } = readLoadWithCoding(seen.summary, profile.encoding === "browser"));
    else readLoadSummary(seen.summary);
    if (stop) {
      // An upstream error answer may be what stopped the app: that stays the harness's failure.
      if (reads) {
        const upstream = upstreamErrors(upstreamReads.before, upstreamReads.after);
        assert.equal(upstream, 0, `the upstream answered ${upstream} record reads with an error during ${phase}, and the app stopped: a harness failure, not the app's outcome`);
      }
      throw new AppStopped(stop);
    }
    const metrics = readOutcome(seen.summary);
    if (coding) Object.assign(metrics, coding);
    if (reads) {
      const errors = upstreamErrors(upstreamReads.before, upstreamReads.after);
      assert.equal(errors, 0, `the upstream answered ${errors} record reads with an error during ${phase}: a harness failure, not the app's outcome`);
    }
    if (metrics.appOutcome) log(`${name} ${phase}: app outcome, ${metrics.failed} of ${metrics.requests} requests failed, ${metrics.dropped} iterations dropped, ${metrics.checksFailed} checks failed`);
    if (samples.length) {
      assert.ok(counters[name].usec > 0, "phase used no CPU");
      Object.assign(metrics, stats[name], { cpuUsec: counters[name].usec, perCpuSecond: metrics.requests / (counters[name].usec / 1e6), upstream: counters[upstreamName] ? { ...stats[upstreamName], cpuUsec: counters[upstreamName].usec,
        highCpu: stats[upstreamName].cpuAvgPct >= 80, interpretation: "single-process upstream; a busy API may be the throughput limit, not the app" } : null });
    }
    return metrics;
  } finally { await remove(container); }
}

try {
  save();
  summary.commit = await command("git", ["rev-parse", "HEAD"]);
  tree = sourceTree(summary.commit);
  summary.dirty = (await command("git", ["status", "--porcelain", "--untracked-files=normal"])).length > 0;
  assert.ok(options.checkOnly || !summary.dirty, "load runs require a clean committed checkout");
  summary.host.docker = await docker(["version", "--format", "{{.Server.Version}}"]);
  summary.host.node = process.version;
  const hostProbe = `${runId}-host`;
  let hostText;
  try {
    await owned(["create", "--network", "none", nodeImage, "sh", "-c", "uname -a; grep -m1 'model name' /proc/cpuinfo; cat /sys/devices/system/cpu/online"], hostProbe);
    hostText = await docker(["start", "-a", hostProbe]);
  } finally { await remove(hostProbe); }
  writeFileSync(join(folder, "host.txt"), hostText + "\n");
  summary.host.cpu = hostText.split("\n").find((line) => line.startsWith("model name"))?.split(":").slice(1).join(":").trim() ?? null;
  summary.host.onlineCpus = hostText.trim().split("\n").at(-1).trim();
  const fixture = readFileSync(join(fixtureDir, "marketplace.json"));
  writeFileSync(join(folder, "fixture.json"), fixture);
  const marketplace = validateMarketplace(JSON.parse(fixture));
  const generated = (await import("./fixtures.mjs")).records();
  assert.deepEqual(marketplace, generated, "generated fixture is stale: run node bench/marketplace/fixtures.mjs");
  summary.fixtureSha256 = createHash("sha256").update(fixture).digest("hex");
  for (const app of options.apps) {
    const entry = summary.apps[app] = { label: inventory[app].label, image: `cb-marketplace-${options.group ? "production-" : ""}${app}`, checks: {}, runs: {}, phases: {} };
    try {
      if (options.build) {
        log(`building ${app}`);
        const context = app === "corten" ? repo : join(repo, "bench/fullstack/apps", app);
        const dockerfile = app === "corten" ? join(here, "corten/Dockerfile") : join(context, app === "sveltekit" ? "Dockerfile.marketplace" : "Dockerfile");
        const buildCommit = await command("git", ["rev-parse", "HEAD"]);
        const buildDirty = (await command("git", ["status", "--porcelain"])).length > 0;
        await docker(["build", "--label", `run.corten.marketplace.commit=${buildCommit}`, "--label", `run.corten.marketplace.dirty=${buildDirty}`,
          ...(options.group ? ["--label", `run.corten.marketplace.profile=${boundedFeatureProfile}`, "--build-arg", `PROFILE=${boundedQualificationSettings.nativeProfile}`] : []),
          "-t", entry.image, "-f", dockerfile, context], { timeout: imageBuildTimeoutMs, file: join(folder, `build-${app}.log`) });
        assert.equal(await command("git", ["rev-parse", "HEAD"]), buildCommit, "HEAD changed during image build");
        assert.ok(buildDirty || !(await command("git", ["status", "--porcelain"])).length, "checkout became dirty during image build");
      }
      const image = JSON.parse(await docker(["image", "inspect", entry.image]))[0];
      images[app] = imageReceipt(image);
      retain(join(folder, "images.json"), images);
      Object.assign(entry, imageProvenance(image.Config.Labels, summary.commit, options.checkOnly));
      if (options.group) assert.equal(image.Config.Labels["run.corten.marketplace.profile"], boundedFeatureProfile, "image lacks the required feature profile; rebuild with --build");
      entry.imageId = image.Id;
      entry.imageBytes = image.Size;
    } catch (e) { fail(app, null, "build/image", e); }
    save();
  }
  await docker(["network", "create", "--label", `${label}=${runId}`, network]);
  const networkInfo = JSON.parse(await docker(["network", "inspect", network]))[0];
  created.push({ kind: "network", id: networkInfo.Id, name: network });
  retain(join(folder, "network.json"), { id: networkInfo.Id, name: network, owner: networkInfo.Labels?.[label] });
  summary.networkCreated = true;
  await owned(["run", "-d", "--network", network, ...cpus.api.args, "--memory", "512m", "-p", "127.0.0.1::8080", ...mount,
    "-v", `${fixtureDir}:/fixtures:ro`, nodeImage, "node", "/bench/marketplace/upstream.mjs"], upstreamName);
  const upstreamInfo = await inspect(upstreamName);
  retain(join(folder, "upstream-container.json"), containerReceipt(upstreamInfo));
  toolImages.upstream = imageReceipt(JSON.parse(await docker(["image", "inspect", upstreamInfo.Image]))[0]);
  startedAt[upstreamName] = upstreamInfo.State.StartedAt;
  summary.tools = { upstream: { image: nodeImage, imageId: upstreamInfo.Image } };
  const upstream = upstreamUrl = await portOf(upstreamName);
  const upstreamDeadline = Date.now() + 20000;
  while (true) {
    try { const response = await fetch(`${upstream}/health`, { signal: AbortSignal.timeout(1000) }); await response.text(); if (response.ok) break; } catch {}
    if (Date.now() > upstreamDeadline) throw new Error("marketplace upstream did not start");
    await sleep(100);
  }
  const version = JSON.parse(readFileSync(join(repo, "package.json"), "utf8")).devDependencies["@playwright/test"];
  assert.match(version, /^\d+\.\d+\.\d+$/, "Playwright must have a pinned image-compatible version");
  const checkerImage = `mcr.microsoft.com/playwright:v${version}-noble`;
  let checker;
  try { checker = JSON.parse(await docker(["image", "inspect", checkerImage]))[0]; }
  catch {
    await docker(["pull", checkerImage], { timeout: 10 * 60 * 1000, file: join(folder, "pull-checker.log") });
    checker = JSON.parse(await docker(["image", "inspect", checkerImage]))[0];
  }
  summary.tools.checker = { image: checkerImage, imageId: checker.Id, isolation: "owned PID namespace/cgroup; force-removed in finally, independent of Node/browser process groups" };
  toolImages.checker = imageReceipt(checker);
    for (const source of sources) for (const app of options.apps) {
      const entry = summary.apps[app];
      if (!entry.imageId) continue;
      const name = `${runId}-${app}`;
      const out = join(folder, source, app);
      const checkContainer = `${name}-check`;
      mkdirSync(out, { recursive: true });
      try {
        log(`checking ${app} ${source}`);
        if (options.group && source === "api") {
          // A failed diagnostic must not leave the shared upstream fault injected
          // for the next candidate. This resets isolation, not the app's failed result.
          const reset = await fetch(`${upstreamUrl}/__marketplace/control`, { method: "POST", headers: { connection: "close" }, body: "{}", signal: AbortSignal.timeout(5000) });
          assert.equal(reset.status, 200); await reset.arrayBuffer();
        }
        await owned(["run", "-d", ...appArgs(name, source, entry.imageId)], name);
        const base = await portOf(name);
        await ready(base);
        const checkedApp = await receipt(name);
        retain(join(out, "app-container.json"), checkedApp);
        if (options.group) {
          const qualificationContainer = `${name}-qualification`;
          try {
            await owned(["create", "--network", `container:${name}`, ...cpus.load.args, "--memory", "512m", "-v", `${repo}:/repo:ro`, "-v", `${out}:/results`,
              checker.Id, "node", "/repo/bench/marketplace/qualify.mjs", "http://127.0.0.1:8080", source, apiBase, "/results/qualification.json"], qualificationContainer);
            await docker(["start", "-a", qualificationContainer], { timeout: 8 * 60000, file: join(out, "qualification.log") });
            retain(join(out, "qualification-container.json"), await receipt(qualificationContainer));
            const q = validateActiveQualification(JSON.parse(readFileSync(join(out, "qualification.json"), "utf8")));
            assert.equal(q.source, source, "qualification came from a different source");
            (entry.qualification ??= {})[source] = q;
            if (!q.eligible) { log(`excluding ${app} ${source}: missing ${q.missing.join(", ")}`); save(); continue; }
          } finally { await remove(qualificationContainer); }
        }
        // Chromium starts a separate process group. A host Node/group kill cannot
        // reliably reap it, so timeout cleanup removes its entire owned PID namespace.
        // Share ONLY the app's network namespace, not its PID namespace: loopback
        // stays a trustworthy browser origin without disabling security features.
        await owned(["create", "--network", `container:${name}`, ...cpus.load.args, "--memory", "2g", "--shm-size", "1g", "-v", `${repo}:/repo:ro`, "-v", `${out}:/results`,
          "-e", "PLAYWRIGHT_BROWSERS_PATH=/ms-playwright", checker.Id, "node", "/repo/bench/marketplace/check.mjs", "http://127.0.0.1:8080", source, apiBase, "/results/checks.json"], checkContainer);
        try {
          await docker(["start", "-a", checkContainer], { timeout: 15 * 60 * 1000, file: join(out, "checks.log") });
          retain(join(out, "check-container.json"), await receipt(checkContainer));
        }
        finally { await remove(checkContainer); }
        const checked = JSON.parse(readFileSync(join(out, "checks.json"), "utf8"));
        entry.checks[source] = checked;
        assert.equal(checked.jsonRecords, 500, "incomplete JSON checks");
        assert.equal(checked.workload, workload);
        assert.equal(checked.source, source);
        assert.equal(checked.pages, 264);
        assert.ok(checked.profiles.every((p) => p.passed));
        if (source === "api") assert.deepEqual(checked.upstream, { readsPerRequest: 1, uncachedPage: true, uncachedJson: true, jsonReserialized: true, errors: true });
        assert.equal(checked.profiles.length, 12, "incomplete browser profiles");
        if (options.browserRows) {
          assert.ok(checkedApp.imageId === entry.imageId, "encoding sample app image differs from the selected image");
          const sample = await encodingSample(app, source, checkedApp);
          retain(join(out, "encoding-samples.json"), sample);
          (entry.encodingSamples ??= {})[source] = sample.samples;
        }
      } catch (e) { fail(app, source, "checks", e); }
      finally {
        if (active.has(checkContainer)) await remove(checkContainer);
        try { writeFileSync(join(out, "app.log"), await docker(["logs", name])); } catch (e) { fail(app, source, "app logs", e); }
        await remove(name);
      }
      save();
    }
  const measuredApps = options.group ? options.apps.filter((a) => admitted(summary.apps[a])) : options.apps;
  if (options.group) assert.ok(measuredApps.includes("corten") && measuredApps.length > 1, "no feature-qualified Corten/peer comparison; preserve exclusions, not a performance baseline");
  summary.checksPassed = summary.failures.length === 0;
  save();
  if (!summary.checksPassed) throw new Error("parity failed; no app will be load-tested");
  if (!options.checkOnly) {
    assert.equal(await command("git", ["rev-parse", "HEAD"]), summary.commit, "checkout moved during builds/checks");
    assert.equal(await command("git", ["status", "--porcelain"]), "", "checkout changed during builds/checks");
    summary.tools.k6 = await describeK6(docker, ["--label", `${label}=${runId}`, "--label", "agent.owner=codex", "--label", `agent.task=${runId}`], { pullLog: join(folder, "pull-k6.log") });
    const k6 = JSON.parse(await docker(["image", "inspect", summary.tools.k6.imageId]))[0];
    toolImages.k6 = { ...imageReceipt(k6), platform: summary.tools.k6.platform, version: summary.tools.k6.version, versionOutput: summary.tools.k6.versionOutput };
    retain(join(folder, "tools.json"), toolImages);
    save();
    await owned(["run", "-d", "--network", "none", "--cpus", "1", ...(cpus.load.cpuset ? ["--cpuset-cpus", cpus.load.cpuset] : []), "--memory", "128m", "--cgroupns=host", "-v", "/sys/fs/cgroup:/sys/fs/cgroup:ro", ...mount,
      nodeImage, "node", "-e", "setInterval(() => {}, 1000)"], cpuName);
    startedAt[cpuName] = (await inspect(cpuName)).State.StartedAt;
    retain(join(folder, "cpu-container.json"), await receipt(cpuName));
    // A profile in which the app's container stopped runs no later pass (#1128).
    for (const { pass, profile, app, skip } of passPlan(options.passes, measuredApps, timedProfiles, (a, k) => summary.apps[a].runs[k] ?? [])) {
      const { key, source, locale, target } = profile;
      const entry = summary.apps[app];
      if (skip) { log(`skipping ${app} ${source} ${target} pass ${pass}: its container stopped in pass ${skip.pass} during ${skip.phase}`); continue; }
      const name = `${runId}-${app}`;
      const raw = join(folder, source, app, rawPassName(schema, profile, pass));
      mkdirSync(raw);
      const run = { pass, locale, ...(options.browserRows ? { encoding: profileEncoding(profile) } : {}), startedAt: new Date().toISOString(), complete: false, phases: {} };
      (entry.runs[key] ??= []).push(run);
      summary.currentSource = source;
      summary.currentLocale = locale;
      try {
        log(`cold ${app} ${source} ${target} pass ${pass}`);
        run.cold = await coldStart(name, source, target, entry.imageId, raw);
        log(`warmup ${app} ${source} ${target} pass ${pass}`);
        run.warmup = await load(name, profile, "warmup", options.warmup, raw, pass);
        for (const phase of phases) {
          log(`${app} ${source} ${target} ${phase} pass ${pass}`);
          run.phases[phase] = await load(name, profile, phase, options.duration, raw, pass);
          save();
        }
        run.complete = true;
      } catch (e) {
        // The app's outcome, recorded with why; its later phases and passes of this profile do not run.
        if (e instanceof AppStopped) { run.stopped = e.stop; log(`${app} ${source} ${target} pass ${pass}: app outcome, ${e.message}; later phases and passes of this profile skipped`); }
        else { run.failed = e.message; fail(app, source, `load ${target} pass ${pass}`, e); }
      }
      finally {
        try { writeFileSync(join(raw, "app.log"), await docker(["logs", name])); } catch (e) { fail(app, source, "app logs", e); }
        await remove(name);
      }
      run.finishedAt = new Date().toISOString();
      for (const phase of phases) (entry.phases[key] ??= {})[phase] = stageAggregate(entry.runs[key], phase, options.passes);
      save();
    }
    if (recordRuntimeObservations && summary.failures.length === 0 && !interrupted) {
      const { captureRuntimeObservations } = await import("./runtime-observation-run.mjs");
      const observations = await captureRuntimeObservations(summary, docker);
      retain(join(folder, runtimeObservationsFile), observations);
      for (const [app, { observation }] of Object.entries(observations.apps)) summary.apps[app].runtimeObservation = observation;
    }
  }
  summary.finishedCommit = await command("git", ["rev-parse", "HEAD"]);
  summary.finishedDirty = (await command("git", ["status", "--porcelain"])).length > 0;
  retain(join(folder, "source.json"), { evidenceVersion, commit: summary.commit, tree, dirty: summary.dirty, finishedCommit: summary.finishedCommit, finishedDirty: summary.finishedDirty,
    ...(options.browserRows ? { browserRows: true } : {}) });
  if (!options.checkOnly) {
    assert.equal(summary.finishedCommit, summary.commit, "checkout moved during measurement");
    assert.equal(summary.finishedDirty, false, "checkout changed during measurement");
  }
  summary.complete = summary.failures.length === 0;
} catch (e) { fail(null, null, "suite", e); }
finally {
  const cleanupStartedAt = new Date().toISOString();
  for (const name of [...active].reverse()) {
    try { await remove(name); } catch (e) { summary.cleanupFailures.push({ resource: name, error: e.message }); }
  }
  try {
    const found = await docker(["network", "ls", "--filter", `name=^${network}$`, "--format", "{{.ID}}"], { cleanup: true });
    if (found) {
      const info = JSON.parse(await docker(["network", "inspect", network], { cleanup: true }))[0];
      assert.equal(info.Labels?.[label], runId, "refusing unowned network cleanup");
      assert.equal(await docker(["network", "rm", info.Id], { cleanup: true }), info.Id);
      removed.push({ kind: "network", id: info.Id, name: network });
    }
  } catch (e) { summary.cleanupFailures.push({ resource: network, error: e.message }); }
  try {
    const remaining = { containers: await docker(["ps", "-a", "--filter", `label=${label}=${runId}`, "--format", "{{.ID}}"], { cleanup: true }),
      networks: await docker(["network", "ls", "--filter", `label=${label}=${runId}`, "--format", "{{.ID}}"], { cleanup: true }) };
    retain(join(folder, "cleanup.json"), { evidenceVersion, runId, startedAt: cleanupStartedAt, finishedAt: new Date().toISOString(), created, removed, remaining });
    assert.deepEqual(remaining, { containers: "", networks: "" }, "owned resources survived cleanup");
  } catch (e) { summary.cleanupFailures.push({ resource: runId, error: e.message }); }
  delete summary.currentSource;
  delete summary.currentLocale;
  summary.finishedAt = new Date().toISOString();
  summary.complete &&= !interrupted && summary.cleanupFailures.length === 0;
  save();
}
log(`${workload} ${options.round}: ${summary.complete ? "PASS" : "FAIL"}; ${join(folder, "summary.json")}`);
if (!summary.complete) process.exitCode = 1;
