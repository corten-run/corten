// Local, opt-in native execution only. No collector, cloud, nightly or publishing code.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { appendFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync, unlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { hostname, platform, release } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { browserContainers, browserCpus, candidates, emptyCells, evidenceEpochMs, parseOptions, publishPort, retainedFamilies, settings, sha256, validateTargets } from "./contract.mjs";
import { records as fixtureRecords, writeFixture } from "../marketplace/fixtures.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";
import { runJourney } from "./journey.mjs";
import { nativeBuildArgs } from "./build.mjs";
import { exportBrowserCaptures } from "./capture.mjs";
import { cleanupObserved } from "./document-navigation.mjs";
import { recordSchema, retainCell, saveSummary, stageSummary } from "./cell-records.mjs";
import { bindingArtifactFromImage } from "./binding-image.mjs";
import { EvidenceStore } from "./native-evidence.mjs";
import { captureSource, captureBuildContext, captureTools } from "./native-source.mjs";
import { ExecutionLedger, participantSnapshot, participantLimitsMatch, collectDockerInventory } from "./native-execution.mjs";
import { readRegular } from "../workloads/isolated/evidence.mjs";
import { browserDockerGateChildFd, browserDockerGateEnv, browserDockerGateIdentity, browserRemovalStopped, containerState, lockBrowserDocker,
  requireBrowserCommandCpuSet, requireBrowserContainerCpuSet } from "../workloads/isolated/host-lifetime.mjs";
import { browserMonotonicMs, browserSealRefusal, requestBrowserExecutableSeal,
  requestBrowserTeardownSlot } from "../workloads/isolated/process.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
export async function commandResult(binary, args, { timeout = 30000, log = null, input = null } = {}) {
  const child = spawn(binary, args, { cwd: repo, windowsHide: true, stdio: [input === null ? "ignore" : "pipe", "pipe", "pipe"] });
  let stdout = "", stderr = "", timedOut = false, spawnError = false;
  child.stdout.on("data", (s) => { if (log) appendFileSync(log, s); stdout = (stdout + s).slice(-8 * 1024 * 1024); });
  child.stderr.on("data", (s) => { if (log) appendFileSync(log, s); stderr = (stderr + s).slice(-8192); });
  const timer = setTimeout(() => { timedOut = true; child.kill("SIGKILL"); }, timeout);
  try {
    if (input !== null) { child.stdin.on("error", () => {}); child.stdin.end(input); }
    const { code, signal } = await new Promise((accept) => {
      child.on("error", () => { spawnError = true; }); child.on("close", (code, signal) => accept({ code, signal }));
    });
    return { code, signal, timedOut, spawnError, stdout: stdout.trim(), stderr };
  } finally { clearTimeout(timer); }
}
export async function command(binary, args, timeout = 30000, log = null, input = null) {
  const result = await commandResult(binary, args, { timeout, log, input });
  if (result.timedOut || result.spawnError || result.signal || result.code !== 0) {
    const error = new Error(`${binary} ${args[0]}: ${result.timedOut ? "timed out" : `exit ${result.code}`} ${result.stderr}`);
    error.receipt = result; throw error;
  }
  return result.stdout;
}
const docker = (args) => command("docker", args);
const inspect = async (id) => JSON.parse(await docker(["inspect", id]))[0];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
class BrowserIsolationError extends Error {}
const browserTeardownUnsettled = "Browser Docker teardown not acknowledged";
export function captureLiveInputs(store, source) {
  return source.files.map((file) => {
    const body = readRegular(join(repo, file.path)), text = body.toString("utf8");
    assert.ok(sha256(body) === file.sha256 || Buffer.from(text).equals(body)
      && sha256(text.replaceAll("\r\n", "\n")) === file.sha256, "Live executable input differs from immutable source");
    return { path: file.path, body: store.blob(body), canonicalSha256: file.sha256 };
  });
}
export function imageEvidence(info, commit) {
  const labels = info.Config?.Labels ?? {};
  const builtCommit = labels["run.corten.browser.commit"] ?? labels["run.corten.marketplace.commit"] ?? null;
  const builtDirty = labels["run.corten.browser.dirty"] ?? labels["run.corten.marketplace.dirty"] ?? null;
  return { id: info.Id, repoDigests: info.RepoDigests ?? [], created: info.Created, architecture: info.Architecture, os: info.Os,
    builtCommit, builtDirty, imageSourceVerified: builtCommit === commit && builtDirty === "false",
    buildContextSha256: labels["run.corten.browser.context-sha256"] ?? null };
}
// The isolated host sampler and Docker timestamps both use host wall time.
const executionTime = (isolated) => isolated ? Date.now() : evidenceEpochMs();

export class OwnedDocker {
  #retainedTeardownId;
  #terminalRecorded = new Set();
  constructor(task, ledger = null, isolated = false, browserDockerGate) {
    this.task = task; this.ledger = ledger; this.isolated = isolated; this.containers = new Set(); this.images = new Set(); this.network = null;
    this.browserDockerGate = browserDockerGate;
    this.participants = new Map(); this.volumes = new Map(); this.imageIds = new Map();
  }
  record(event) { return this.ledger?.append({ ...event, at: executionTime(this.isolated) }); }
  async acknowledged(operation, meta, args) {
    const retainCreateId = (stdout) => {
      if (operation !== "create" || !/^[a-f0-9]{64}$/.test(stdout ?? "")) return null;
      this.containers.add(stdout); this.participants.set(stdout, { role: meta.role, app: meta.app, case: meta.case });
      return stdout;
    };
    try {
      const stdout = await docker(args);
      if (operation === "create") {
        assert.match(stdout, /^[a-f0-9]{64}$/);
        retainCreateId(stdout);
      }
      this.record({ event: "command", operation, ...meta, id: operation === "create" ? stdout : meta.id, code: 0 });
      return stdout;
    } catch (error) {
      const r = error.receipt;
      // A failed/interrupting create can still return the original full ID.
      // Register it before interpreting the exit or attempting any readback.
      const createdId = retainCreateId(r?.stdout);
      if (r && !r.timedOut && !r.spawnError && !r.signal && Number.isInteger(r.code))
        this.record({ event: "command", operation, ...meta, id: createdId ?? meta.id ?? null, code: r.code });
      throw error;
    }
  }
  async participant(id, phase, verify, read = docker) {
    const meta = this.participants.get(id), info = JSON.parse(await read(["inspect", id]))[0];
    verify?.(info);
    const image = JSON.parse(await read(["image", "inspect", info.Image]))[0];
    const snapshot = participantSnapshot(info, image);
    this.record({ event: "participant", phase, ...meta, snapshot });
    this.volumes.set(id, snapshot.mounts.filter((m) => m.type === "volume").map((m) => m.volume));
    if (this.isolated && meta.role !== "artifact" && phase !== "terminal") {
      try {
        assert.ok(participantLimitsMatch(snapshot, meta.role, true), "Docker resources differ");
        if (phase === "running") requireBrowserContainerCpuSet(info, browserCpus[meta.role]);
      } catch (error) { throw new BrowserIsolationError(`${meta.role}: ${error.message}`, { cause: error }); }
    }
    return info;
  }
  get labels() { return ["--label", "agent.owner=codex", "--label", `agent.task=${this.task}`]; }
  async createNetwork() {
    const name = `${this.task}-net`;
    this.network = await docker(["network", "create", ...this.labels, name]);
    this.record({ event: "created", kind: "network", id: this.network, owned: true });
    return name;
  }
  async create(name, args, image, commandArgs = [], meta = { role: "upstream", app: null, case: null }) {
    if (this.#retainedTeardownId) throw new BrowserIsolationError(browserTeardownUnsettled);
    // Register the ID before start. A failed start is still cleaned up; a name
    // collision never registers someone else's container for removal.
    const id = await this.acknowledged("create", { ...meta, id: null }, ["create", "--pull=never", "--name", name, ...this.labels, ...args, image, ...commandArgs]);
    if (this.ledger) await this.participant(id, "created");
    return id;
  }
  async start(name, args, image, commandArgs = [], meta) {
    const id = await this.create(name, args, image, commandArgs, meta);
    await this.acknowledged("start", { ...this.participants.get(id), id }, ["start", id]);
    if (this.ledger) await this.participant(id, "running");
    return id;
  }
  async copy(id, destination) {
    return this.acknowledged("copy", { ...this.participants.get(id), id }, ["cp", `${id}:/app/.next/static`, destination]);
  }
  async inventories(scope) {
    if (!this.ledger) return;
    for (const kind of ["container", "network", "image", "volume"])
      this.record({ event: "inventory", ...await collectDockerInventory((args) => commandResult("docker", args), kind, this.task, scope) });
  }
  async remove(id, unpaced = false) {
    assert.ok(this.containers.has(id), "refusing cleanup of an unowned container");
    if (this.#retainedTeardownId) throw new BrowserIsolationError(browserTeardownUnsettled);
    const stoppedRemoval = this.browserDockerGate && !unpaced;
    const ordinaryDeadline = stoppedRemoval ? browserMonotonicMs() + 30000 : undefined;
    const unsettled = () => new BrowserIsolationError(browserTeardownUnsettled);
    const acknowledgedTeardown = async (args, { deadline = browserMonotonicMs() + 30000, takeLock, allowFailure = false } = {}) => {
      let timer, closed = true, release;
      try {
        const timeout = deadline - browserMonotonicMs();
        if (timeout < 1) throw unsettled();
        const closing = commandResult("docker", args, { timeout }).finally(() => {
          closed = true;
          release?.();
        });
        closed = false;
        const ack = await Promise.race([closing,
          new Promise((_, reject) => { timer = setTimeout(() => reject(unsettled()), timeout); })]);
        if (browserMonotonicMs() >= deadline || ack.timedOut || ack.spawnError || ack.signal || (!allowFailure && ack.code !== 0))
          throw unsettled();
        return ack;
      } finally {
        clearTimeout(timer);
        // The caller still owns the slot after a clean inspect, but a refusal
        // must not release it while that same CLI is still open.
        if (!closed) release = takeLock?.();
      }
    };
    const teardownInspect = async (options) => JSON.parse((await acknowledgedTeardown(["inspect", id], options)).stdout)[0];
    let info, observationError, removed;
    try { info = await (this.browserDockerGate ? teardownInspect({ deadline: ordinaryDeadline }) : inspect(id)); } catch (error) { observationError = error; }
    if (this.browserDockerGate && !info)
      throw new BrowserIsolationError("Browser Docker container unavailable before stop", { cause: observationError });
    const checkOwner = (info) => {
      assert.equal(info.Id, id);
      assert.equal(info.Config.Labels["agent.task"], this.task); assert.equal(info.Config.Labels["agent.owner"], "codex");
    };
    const recordTerminal = async (verify, read) => {
      if (!this.ledger || this.#terminalRecorded.has(id)) return;
      await this.participant(id, "terminal", verify, read);
      this.#terminalRecorded.add(id);
    };
    if (stoppedRemoval) {
      // Until this removal is acknowledged, failure must not fall back to
      // force-removing an instance that the observer did not authorize.
      this.#retainedTeardownId = id;
      const unconfirmed = (cause) => new BrowserIsolationError("Browser Docker stopped-container identity unconfirmed", { cause });
      const prove = async (check) => {
        try { return await check(); }
        catch (cause) { throw unconfirmed(cause); }
      };
      const before = await prove(() => {
        checkOwner(info);
        return containerState(info);
      });
      const sameInstance = (next) => {
        checkOwner(next);
        const saved = containerState(next);
        assert.deepEqual([saved.imageId, saved.restartCount, saved.state.StartedAt],
          [before.imageId, before.restartCount, before.state.StartedAt]);
        return saved;
      };
      const owned = (next) => {
        const saved = sameInstance(next);
        assert.ok(browserRemovalStopped(saved), "Browser Docker container not stopped");
        return saved;
      };
      const slot = async (options) => {
        try { return await requestBrowserTeardownSlot(this.task, id, { ...options, deadline: ordinaryDeadline }); }
        catch (error) { throw new BrowserIsolationError(error.message, { cause: error }); }
      };
      // Keep the terminal receipt at the end of the observed live work, as
      // with forced removal. Image receipt I/O must not extend live coverage
      // past the stop that the observer independently witnesses.
      let terminal = before;
      try {
        await recordTerminal((next) => {
          try {
            terminal = sameInstance(next);
            if (terminal.state.Running) assert.equal(terminal.state.Pid, before.state.Pid);
            else assert.ok(browserRemovalStopped(terminal));
          } catch (cause) { throw unconfirmed(cause); }
        }, async (args) => (await acknowledgedTeardown(args, { deadline: ordinaryDeadline })).stdout);
      } catch (cause) {
        if (cause instanceof BrowserIsolationError) throw cause;
        throw new BrowserIsolationError("Browser Docker terminal receipt unavailable", { cause });
      }
      if (terminal.state.Running) {
        const deadline = Math.min(await slot({ stop: true }), ordinaryDeadline);
        let unlock;
        try { unlock = lockBrowserDocker(this.browserDockerGate, true, performance.now() + (deadline - browserMonotonicMs())); }
        catch (error) { throw new BrowserIsolationError(error.message, { cause: error }); }
        const takeLock = () => { const release = unlock; unlock = undefined; return release; };
        try {
          // Bind the slot to the very same instance immediately before
          // dispatch. A fresh startup in the same Docker ID is not this case.
          const latest = await teardownInspect({ deadline, takeLock });
          const live = await prove(() => sameInstance(latest));
          if (live.state.Running) {
            await prove(() => assert.deepEqual(live, terminal));
            await acknowledgedTeardown(["stop", "--time", "0", id], { deadline, takeLock });
          }
        } finally { unlock?.(); }
      }
      const stopped = await prove(async () => owned(await teardownInspect({ deadline: ordinaryDeadline })));
      await slot();
      await prove(async () => assert.deepEqual(owned(await teardownInspect({ deadline: ordinaryDeadline })), stopped));
      // No force and no sampler lock: Docker itself must refuse a live target.
      removed = await acknowledgedTeardown(["rm", "-v", id], { deadline: ordinaryDeadline });
    } else {
      if (info) checkOwner(info);
      // Already-failed invocation or standalone cleanup. The live observer
      // still fences forced removal, and a missing terminal receipt fails replay.
      let unlock = this.browserDockerGate && lockBrowserDocker(this.browserDockerGate, true);
      const takeLock = () => { const release = unlock; unlock = undefined; return release; };
      try {
        try { if (info) await recordTerminal(); } catch (error) { observationError = error; }
        const args = ["rm", "-f", "-v", id];
        if (this.browserDockerGate) {
          this.#retainedTeardownId = id;
          removed = await acknowledgedTeardown(args, { takeLock, allowFailure: true });
        } else removed = await commandResult("docker", args);
      } finally { unlock?.(); }
    }
    if (!removed.timedOut && !removed.spawnError && !removed.signal && Number.isInteger(removed.code))
      this.record({ event: "remove", kind: "container", id, code: removed.code,
        ...(this.isolated && { mode: stoppedRemoval ? "stopped" : "forced" }) });
    assert.ok(!removed.timedOut && !removed.spawnError && !removed.signal && removed.code === 0, "Owned Docker removal not acknowledged");
    this.containers.delete(id); this.#terminalRecorded.delete(id);
    if (this.#retainedTeardownId === id) this.#retainedTeardownId = undefined;
    await this.inventories("all");
    if (observationError) throw observationError;
  }
  async cleanup(seal, unpaced = false) {
    const errors = [];
    const finish = async () => {
      try { await this.inventories("all"); await this.inventories("owned"); } catch (error) { errors.push(error.message); }
      return errors;
    };
    for (const id of [...this.containers]) {
      if (this.#retainedTeardownId) break;
      try { await this.remove(id, unpaced); } catch (e) {
        errors.push(e.message);
        if (!this.#retainedTeardownId && !unpaced && e instanceof BrowserIsolationError && this.containers.has(id)) {
          // The attempt already failed. Still try the existing exact-ID cleanup
          // when a faulted observer can no longer grant a slot.
          unpaced = true;
          try { await this.remove(id, true); } catch (failure) { errors.push(failure.message); }
        }
      }
    }
    if (this.#retainedTeardownId) {
      // A late daemon effect is possible even after CLI close. Keep custody
      // instead of retrying the removal or mutating the remaining resources.
      if (!errors.includes(browserTeardownUnsettled)) errors.push(browserTeardownUnsettled);
      return finish();
    }
    if (this.network) try {
      const info = JSON.parse(await docker(["network", "inspect", this.network]))[0];
      assert.equal(info.Labels["agent.task"], this.task);
      await docker(["network", "rm", this.network]);
      this.record({ event: "remove", kind: "network", id: this.network, code: 0 }); this.network = null;
    } catch (e) { errors.push(e.message); }
    let removeImages = true;
    if (seal) try {
      assert.equal(this.containers.size, 0);
      await seal(this.task, [...new Set(this.imageIds.values())], [...this.participants.keys()]);
    } catch { errors.push(browserSealRefusal); removeImages = false; }
    // Keep the original IDs and run the final label inventories even when the
    // checkpoint refuses. Removing image layers could invalidate pinned inodes.
    if (removeImages) for (const tag of this.images) try {
      const originalId = this.imageIds.get(tag);
      if (originalId) {
        const removed = await commandResult("docker", ["image", "rm", originalId]);
        if (!removed.timedOut && !removed.spawnError && !removed.signal && Number.isInteger(removed.code))
          this.record({ event: "remove", kind: "image", id: originalId, code: removed.code });
        assert.ok(!removed.timedOut && !removed.spawnError && !removed.signal && removed.code === 0, "Owned image removal not acknowledged");
        continue;
      }
      const found = await docker(["image", "ls", "--quiet", "--filter", `reference=${tag}`]);
      if (found) {
        const image = JSON.parse(await docker(["image", "inspect", tag]))[0];
        assert.equal(image.Config.Labels["agent.task"], this.task);
        await docker(["image", "rm", tag]);
        this.record({ event: "remove", kind: "image", id: image.Id, code: 0 });
      }
    } catch (e) { errors.push(e.message); }
    return finish();
  }
}
export function browserDockerLimits(role, isolated) {
  assert.ok(Object.hasOwn(browserContainers, role), "not a timed browser container role");
  const { cpu, memoryBytes } = browserContainers[role];
  return ["--cpus", String(cpu), "--memory", String(memoryBytes), ...(isolated ? ["--cpuset-cpus", browserCpus[role]] : [])];
}
async function address(id) {
  const info = await inspect(id);
  const port = info.NetworkSettings.Ports["8080/tcp"]?.[0]?.HostPort;
  assert.ok(port, "container's private host port missing"); return `http://127.0.0.1:${port}`;
}
async function ready(base, path, interrupted) {
  const end = evidenceEpochMs() + settings.startupTimeoutMs;
  let reason = "no response";
  while (evidenceEpochMs() < end) {
    if (interrupted()) throw new Error("interrupted");
    try {
      const r = await fetch(base + path, { signal: AbortSignal.timeout(1000), redirect: "manual" }); await r.arrayBuffer();
      if (r.status === 200) return;
      reason = `HTTP ${r.status}`;
    } catch { reason = "connection failed"; }
    await sleep(100);
  }
  throw new Error(`startup deadline: ${reason}`);
}

// Aggregate only after native/harness cleanup and unchanged-oracle export. A
// selected subset completing is not a complete-group qualification.
export function groupQualificationPassed(summary, reports, readCell = (cell) => cell, { interrupted = false, events = [] } = {}) {
  if (interrupted || summary.options?.isolated === true
    && events.some((e) => e.event === "remove" && e.kind === "container" && e.mode !== "stopped")) return false;
  const empty = (value) => Array.isArray(value) && value.length === 0;
  const fullRegistry = (value) => value && Object.keys(value).length === candidates.length && candidates.every((app) => Object.hasOwn(value, app));
  const profiles = summary.effectivePlan?.cases;
  if (summary.complete !== true || summary.code?.dirty !== false || !empty(summary.failures) || !empty(summary.cleanupFailures)
    || !Array.isArray(profiles) || !profiles.length || new Set(profiles.map((p) => p.key)).size !== profiles.length
    || !fullRegistry(summary.cells) || !fullRegistry(reports)
    || summary.browser?.engine !== "chromium" || !summary.browser.version || !summary.browser.playwright
    || !/^[a-f0-9]{64}$/.test(summary.browser.executableSha256 ?? "")) return false;
  return candidates.every((app) => {
    const image = summary.images?.[app], cells = summary.cells[app], report = reports[app], validation = report?.validation;
    if (image?.imageSourceVerified !== true || image.builtCommit !== summary.code.commit || image.builtDirty !== "false"
      || !Array.isArray(cells) || cells.length !== profiles.length || !empty(report?.diagnostics)
      || validation?.functionalPassed !== true || validation.app !== app || validation.planSha256 !== summary.effectivePlan.sha256
      || !Array.isArray(validation.cases) || validation.cases.length !== profiles.length) return false;
    return profiles.every((profile) => {
      const matches = cells.filter((cell) => cell.case === profile.key), checked = validation.cases.filter((cell) => cell.case === profile.key);
      if (matches.length !== 1 || checked.length !== 1) return false;
      const cell = readCell(matches[0], app), e = cell.evidence;
      return cell.outcome === "captured" && cell.qualificationPassed === true
        && e?.functionalChecksPassed === true && e.domChecksPassed === true && empty(e.failures) && empty(e.gaps)
        && cleanupObserved(e) && e.cleanup?.contextClosed === true && e.provenance?.stillSameProcess === true
        && checked[0].outcome === "captured" && checked[0].functionalPassed === true;
    });
  });
}

export async function launchNativeChromium(chromium) {
  const executable = chromium.executablePath();
  // Playwright otherwise launches Headless Shell, not the executable we record.
  const browser = await chromium.launch({ headless: true, executablePath: executable,
    args: ["--enable-automation", "--disable-back-forward-cache"] });
  return { browser, executable };
}

export async function run(args) {
  const options = Array.isArray(args) ? parseOptions(args) : args;
  assert.match(options.round ?? "", /^w[1-9]\d*$/);
  const identity = process.env[browserDockerGateEnv];
  const browserDockerGate = identity === undefined ? undefined : { fd: browserDockerGateChildFd, identity };
  if (browserDockerGate) assert.ok(options.isolated && browserDockerGateIdentity(browserDockerGate.fd) === identity,
    "Browser Docker gate anchor unavailable");
  if (options.isolated) requireBrowserCommandCpuSet(browserCpus.browser);
  const targets = options.targets ? validateTargets(JSON.parse(readFileSync(resolve(options.targets), "utf8")))
    : Object.fromEntries(candidates.map((app) => [app, { image: `cb-marketplace-${app}` }]));
  for (const target of Object.values(targets)) target.readback ??= { path: "/api/alerts" };
  const records = fixtureRecords(), plan = createBrowserPlan({ records });
  assert.ok(options.cases === null || options.cases.every((key) => plan.cases.some((p) => p.key === key)), "unknown case key");
  const folder = resolve(options.out);
  // Atomic reservation. Never overwrite an earlier failed/partial result.
  mkdirSync(dirname(folder), { recursive: true });
  mkdirSync(folder, { recursive: false });
  const task = `browser-${randomUUID().slice(0, 12)}`;
  const commit = await command("git", ["rev-parse", "HEAD"]);
  const dirty = await command("git", ["status", "--porcelain", "--untracked-files=normal"]);
  const summary = { schema: recordSchema, group: "fullstack-browser", startedAt: new Date(executionTime(options.isolated)).toISOString(), task, effectivePlan: plan, settings,
    code: { commit, dirty: Boolean(dirty), status: dirty,
      runnerFiles: Object.fromEntries(readdirSync(here).filter((p) => p.endsWith(".mjs")).sort().map((p) => [p, sha256(readFileSync(join(here, p)))])),
      runnerDiffSha256: sha256(await command("git", ["diff", "HEAD", "--", "bench/fullstack-browser"])) },
    host: { hostname: hostname(), platform: platform(), release: release(), node: process.version },
    fixtureSha256: sha256(JSON.stringify(records)), targetsSha256: sha256(JSON.stringify(targets)),
    options, images: {}, builds: {}, bindingArtifacts: {}, browser: null, cells: emptyCells(plan), complete: false, qualificationPassed: false, readyForLoad: false,
    retainedFamilies: retainedFamilies.map((f) => ({ ...f, outcome: "not-run", reason: "Retained; not replaced by native browser diagnostics" })),
    limits: ["No comparative result until all selected native capabilities and exact-image source provenance pass",
      "Browser-primitive resource observations do not invent framework ownership or probes into destroyed realms",
      "No load, production HTTP, repeated timing, build, CPU, memory or instruction qualification"], cleanupFailures: [], failures: [] };
  const save = () => saveSummary(folder, summary);
  save();
  const store = new EvidenceStore(folder), ledger = new ExecutionLedger(store, { task, commit, startedAt: executionTime(options.isolated),
    monotonicStartedAt: options.isolated ? evidenceEpochMs() : undefined, removalModes: options.isolated === true });
  const readCell = (cell) => cell.evidence === null ? cell : { ...cell, evidence: store.readJSON(cell.evidence) };
  const owned = new OwnedDocker(task, ledger, options.isolated, browserDockerGate);
  const native = summary.native = { schema: "native-browser-run/v2", source: null, sourceBinding: null, inputsBefore: null, inputsAfter: null,
    toolsBefore: null, toolsAfter: null, execution: null, targets: store.record("targets", targets), contexts: [], browserTerminal: null, manifest: null };
  const observation = { store, contexts: native.contexts, byContext: new Map(), byRequest: new Map(), round: options.round };
  let source;
  let browser, interrupted = false;
  const interrupt = () => { interrupted = true; };
  process.on("SIGINT", interrupt); process.on("SIGTERM", interrupt);
  try {
    const narrow = captureSource(store, commit); native.source = store.record("source", narrow);
    const { captureSources } = await import("../workloads/isolated/contract.mjs");
    source = captureSources(commit); native.sourceBinding = store.record("source-binding", source);
    native.inputsBefore = store.record("inputs-before", captureLiveInputs(store, source));
    writeFixture(join(folder, "marketplace.json"), JSON.stringify(records));
    if (options.build) for (const app of options.apps) {
      if (interrupted) throw new Error("interrupted");
      const before = await sourceSnapshot();
      assert.equal(await command("git", ["rev-parse", "HEAD"]), commit, "HEAD changed before native image build");
      assert.equal(await command("git", ["status", "--porcelain", "--untracked-files=normal"]), dirty, "checkout changed before native image build");
      const build = nativeBuildArgs({ app, repo, task, commit, dirty: Boolean(dirty), snapshot: before });
      owned.images.add(build.tag);
      const entry = summary.builds[app] = { image: build.tag, dockerfile: build.dockerfile, context: build.context, commit, dirty: Boolean(dirty), sourceSnapshot: before, passed: false };
      try {
        const context = captureBuildContext(store, commit, app);
        entry.nativeContext = store.record(`build-${app}`, context);
        const input = readFileSync(join(folder, context.body.path));
        const identityPath = join(folder, `build-${app}.iid`);
        assert.ok(!existsSync(identityPath), "Build identity path already exists");
        const archiveArgs = [...build.args.slice(0, -3), "--label", `run.corten.browser.context-sha256=${context.body.sha256}`, "--iidfile", identityPath, "-f", context.dockerfile, "-"];
        console.log(`building native ${app}`);
        const built = await commandResult("docker", archiveArgs, { timeout: 60 * 60 * 1000, log: join(folder, `build-${app}.log`), input });
        let originalId = null, identityError = null;
        if (existsSync(identityPath)) {
          try {
            assert.ok(lstatSync(identityPath).size <= 80, "Unbounded Docker image identity");
            originalId = readRegular(identityPath).toString("utf8").trim(); assert.match(originalId, /^sha256:[a-f0-9]{64}$/);
          } catch (error) { identityError = error; originalId = null; }
          finally { unlinkSync(identityPath); }
        }
        entry.originalImageId = originalId;
        if (originalId) owned.imageIds.set(build.tag, originalId);
        if (!built.timedOut && !built.spawnError && !built.signal && Number.isInteger(built.code))
          owned.record({ event: "command", operation: "build", role: "artifact", app, case: null, id: originalId, code: built.code });
        if (identityError) throw identityError;
        assert.ok(!built.timedOut && !built.spawnError && !built.signal && built.code === 0, "Native immutable-context build not acknowledged");
        assert.ok(originalId, "Successful build original image ID unavailable");
        owned.record({ event: "created", kind: "image", id: originalId, owned: true });
        assert.equal(await command("git", ["rev-parse", "HEAD"]), commit, "HEAD changed during native image build");
        assert.equal(await sourceSnapshot(), before, "source changed during native image build");
        targets[app] = { ...targets[app], image: build.tag };
        const builtImage = JSON.parse(await docker(["image", "inspect", build.tag]))[0];
        assert.equal(builtImage.Id, originalId, "Built tag no longer names the original image");
        entry.passed = true;
      } catch (e) {
        entry.error = e.message;
        for (const cell of summary.cells[app]) if (!options.cases || options.cases.includes(cell.case)) Object.assign(cell, { outcome: "failed", reason: `native build failed: ${e.message}` });
      }
      save();
    }
    const network = await owned.createNetwork();
    const upstreamImage = JSON.parse(await docker(["image", "inspect", "node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067"]))[0];
    owned.record({ event: "created", kind: "image", id: upstreamImage.Id, owned: false });
    summary.upstreamImage = imageEvidence(upstreamImage, commit);
    const upstreamName = `${task}-upstream`;
    const upstream = await owned.start(upstreamName, ["--network", network, ...browserDockerLimits("upstream", options.isolated), "-p", "127.0.0.1::8080",
      "-v", `${here}:/runner:ro`, "-v", `${folder}:/fixtures:ro`], upstreamImage.Id, ["node", "/runner/upstream.mjs", "/fixtures/marketplace.json"]);
    const upstreamBase = await address(upstream);
    await ready(upstreamBase, "/__browser/counters", () => interrupted);
    const counters = async () => {
      const r = await fetch(upstreamBase + "/__browser/counters", { signal: AbortSignal.timeout(5000) }); assert.equal(r.status, 200); return r.json();
    };
    const { chromium } = await import("@playwright/test");
    if (options.isolated) requireBrowserCommandCpuSet(browserCpus.browser);
    const { browser: launched, executable } = await launchNativeChromium(chromium);
    browser = launched;
    native.toolsBefore = store.record("tools-before", captureTools(store, { browserExecutable: executable }));
    browser.on("disconnected", () => { if (native.browserTerminal) native.browserTerminal.disconnectedAt = evidenceEpochMs(); });
    summary.browser = { engine: "chromium", version: browser.version(), playwright: JSON.parse(readFileSync(createRequire(import.meta.url).resolve("@playwright/test/package.json"))).version,
      executable, executableSha256: sha256(readFileSync(executable)), launch: { headless: true }, scope: "Local Playwright Chromium, no external browser service" };
    for (const app of candidates) {
      if (!options.apps.includes(app) || !targets[app]) continue;
      if (options.build && !summary.builds[app]?.passed) continue;
      let image;
      try {
        image = JSON.parse(await docker(["image", "inspect", targets[app].image]))[0];
        summary.images[app] = { ...imageEvidence(image, commit), sourceTreeSha256: sha256(await command("git", ["ls-tree", "-r", "HEAD", "--", app === "corten" ? "bench/marketplace/corten" : `bench/fullstack/apps/${app}`])) };
        if (app === "nextjs") {
          try { summary.bindingArtifacts[app] = await bindingArtifactFromImage(command, { imageId: image.Id, sourceCommit: commit, task, owned }); }
          catch (error) {
            if (error instanceof BrowserIsolationError) throw error;
            summary.images[app].bindingArtifactError = error.message;
          }
        }
      } catch (e) {
        if (e instanceof BrowserIsolationError) throw e;
        for (const cell of summary.cells[app]) if (!options.cases || options.cases.includes(cell.case)) Object.assign(cell, { outcome: "failed", reason: e.message });
        save(); continue;
      }
      for (const profile of plan.cases) {
        if (options.cases && !options.cases.includes(profile.key)) continue;
        if (interrupted) throw new Error("interrupted");
        let id;
        const index = summary.cells[app].findIndex((c) => c.case === profile.key);
        const contextStart = native.contexts.length;
        try {
          const name = `${task}-${app}-${plan.cases.indexOf(profile)}`;
          id = await owned.start(name, ["--network", network, ...browserDockerLimits("application", options.isolated), "-p", publishPort(app),
            "-v", `${folder}:/fixtures:ro`, "-e", `MARKETPLACE_SOURCE=${profile.source}`, "-e", "MARKETPLACE_FIXTURE_PATH=/fixtures/marketplace.json",
            "-e", `API_BASE=http://${upstreamName}:8080`, "-e", "PORT=8080", "-e", `HOSTS=${name},localhost,127.0.0.1`], image.Id, [], { role: "application", app, case: profile.key });
          const base = await address(id);
          const before = await inspect(id);
          await ready(base, profile.steps[0].path, () => interrupted);
          const caseStartedAt = executionTime(options.isolated);
          const monotonicStartedAt = options.isolated ? evidenceEpochMs() : undefined;
          const cell = await runJourney({ browser, app, base, profile, records, readback: targets[app].readback, counters,
            bindingArtifact: summary.bindingArtifacts[app] ?? null, observation: { ...observation, app, case: profile.key, source: profile.source } });
          const monotonicWindow = options.isolated ? { startedAt: monotonicStartedAt, endedAt: evidenceEpochMs() } : undefined;
          owned.record({ event: "browser-window", app, case: profile.key, startedAt: caseStartedAt, endedAt: executionTime(options.isolated),
            ...(monotonicWindow && { monotonicWindow }) });
          const after = await inspect(id);
          cell.evidence.provenance = { containerId: id, imageId: before.Image, startedAt: before.State.StartedAt, source: profile.source,
            stillSameProcess: after.State.Running && before.State.StartedAt === after.State.StartedAt && before.RestartCount === after.RestartCount,
            configuration: { cpus: 1, memoryBytes: 2 ** 30, marketplaceSource: profile.source, fixtureSha256: summary.fixtureSha256 } };
          if (!cell.evidence.provenance.stillSameProcess) { cell.evidence.failures.push("App stopped/restarted during journey"); cell.outcome = "failed"; }
          if (!summary.images[app].imageSourceVerified) {
            cell.evidence.gaps.push("Image lacks matching clean source-commit labels; immutable image identity is captured, source correspondence is unverified");
            cell.qualificationPassed = false;
            if (cell.outcome === "captured") cell.outcome = "unsupported";
          }
          summary.cells[app][index] = retainCell(store, app, index, cell);
          console.log(`${app} ${profile.key}: ${cell.outcome}; ${cell.evidence.steps.length} real actions; qualification=${cell.qualificationPassed}`);
        } catch (e) {
          if (e instanceof BrowserIsolationError) throw e;
          summary.cells[app][index] = { case: profile.key, outcome: "failed", reason: e.message, qualificationPassed: false, evidence: null };
        }
        finally {
          try {
            if (id) try { await owned.remove(id, interrupted); } catch (e) {
              summary.cleanupFailures.push(e.message);
              if (e instanceof BrowserIsolationError) throw e;
            }
            save();
          } finally {
            // The browser is private to the run. Check every context even if
            // the journey, post-journey inspect, or evidence write failed.
            if (browser.contexts().length || native.contexts.slice(contextStart).some((r) => r.absentAfter !== true))
              throw new BrowserIsolationError("Browser context closure unconfirmed; refusing another case");
          }
        }
      }
    }
    summary.complete = true;
  } catch (e) { summary.failures.push(e.message); }
  finally {
    try {
      let browserClosed = !browser;
      if (browser) try {
        native.browserTerminal = { closeStartedAt: evidenceEpochMs(), contextsBefore: browser.contexts().map((c) => observation.byContext.get(c)?.id ?? null), disconnectedAt: null, closeCompletedAt: null, connectedAfter: null };
        await browser.close(); native.browserTerminal.closeCompletedAt = evidenceEpochMs(); native.browserTerminal.connectedAfter = browser.isConnected();
        browserClosed = native.browserTerminal.connectedAfter === false;
      } catch (e) { summary.cleanupFailures.push(e.message); }
      summary.cleanupFailures.push(...await owned.cleanup(browserDockerGate && (browserClosed ? requestBrowserExecutableSeal : () => { throw new Error(browserSealRefusal); }),
        interrupted || summary.failures.length > 0 || summary.cleanupFailures.length > 0));
      let qualificationReports;
      try {
        const exported = exportBrowserCaptures(summary, records, readCell), captureDir = join(folder, "captures"); mkdirSync(captureDir);
        for (const [app, capture] of Object.entries(exported.captures)) writeFileSync(join(captureDir, `${app}.json`), JSON.stringify(capture, null, 2) + "\n");
        writeFileSync(join(captureDir, "manifest.json"), JSON.stringify(exported.manifest, null, 2) + "\n");
        summary.strictCaptureExport = { manifest: "captures/manifest.json", functionalPassed: Object.values(exported.manifest.reports).every((report) => report.validation.functionalPassed), readyForLoad: false };
        qualificationReports = exported.manifest.reports;
      } catch (error) { summary.failures.push(`Strict capture export: ${error.message}`); }
      summary.qualificationPassed = groupQualificationPassed(summary, qualificationReports, readCell, { interrupted, events: ledger.value.events });
      try {
        if (source) native.inputsAfter = store.record("inputs-after", captureLiveInputs(store, source));
        if (summary.browser) native.toolsAfter = store.record("tools-after", captureTools(store, { browserExecutable: summary.browser.executable }));
        const monotonicEndedAt = options.isolated ? evidenceEpochMs() : undefined;
        native.execution = ledger.finish({ endedAt: executionTime(options.isolated), monotonicEndedAt }); native.manifest = store.seal();
      } catch (error) { summary.failures.push(`Native evidence seal: ${error.message}`); summary.qualificationPassed = false; }
      // Export, sealing and the summary write are synchronous. Let the loop poll
      // for signals and supervisor IPC even if this continuation started in the poll phase.
      const settle = () => new Promise((resolve) => setImmediate(() => setImmediate(resolve)));
      const recordInterrupt = () => {
        if (!interrupted || summary.failures.includes("Browser run interrupted")) return false;
        summary.failures.push("Browser run interrupted"); summary.qualificationPassed = false; return true;
      };
      await settle(); recordInterrupt();
      summary.finishedAt = new Date(executionTime(options.isolated)).toISOString();
      // Stage the complete bytes, then check once more for a cancellation that
      // arrived while they were written. That last event-loop check is the
      // cancellation cutoff: a signal after it cannot reach the summary, so it
      // fails the command instead of being dropped.
      let publish = stageSummary(folder, summary);
      await settle();
      if (recordInterrupt()) publish = stageSummary(folder, summary);
      publish();
      await settle();
      if (interrupted && !summary.failures.includes("Browser run interrupted"))
        throw new Error("Browser run interrupted after its summary was published; summary.json records the run as it finished");
    } finally {
      process.off("SIGINT", interrupt); process.off("SIGTERM", interrupt);
    }
  }
  return summary;
}
async function sourceSnapshot() {
  const untracked = (await command("git", ["ls-files", "--others", "--exclude-standard"])).split("\n").filter(Boolean);
  return sha256(JSON.stringify({ diff: await command("git", ["diff", "HEAD"]),
    untracked: untracked.map((p) => [p, sha256(readFileSync(join(repo, p)))]) }));
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const summary = await run(process.argv.slice(2));
    // Failed/unsupported/partial matrices are not successful qualifications.
    if (!summary.qualificationPassed || summary.cleanupFailures.length) process.exitCode = 1;
  } catch (e) { console.error(e.message); process.exitCode = 1; }
}
