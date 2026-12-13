import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { mountSourceHash } from "./execution-inputs.mjs";
import { nativeDeployment } from "./source-audit.mjs";

const hash = (value) => createHash("sha256").update(value).digest("hex");
const digest = (value) => hash(JSON.stringify(value));
const same = (a, b) => assert.ok(isDeepStrictEqual(a, b), "execution evidence differs");
const containerId = /^[a-f0-9]{64}$/, imageId = /^sha256:[a-f0-9]{64}$/;
const label = "run.corten.mixed-production";
const safeName = /^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,254}$/;
const sources = ["fixture", "api"];
const nullable = (value) => value === undefined ? null : value;

class ParticipantSetupError extends Error {}
export function participantSetupCause(error) {
  return error instanceof ParticipantSetupError ? error.message : undefined;
}

export async function createAttachedParticipant({ own, docker }, name, args) {
  const id = await own(["create", ...args], name);
  assert.ok(typeof id === "string" && containerId.test(id), "attached participant requires the full create ID");
  return (options) => docker(["start", "-a", id], options);
}

export function bindExecutionParticipant(participants, context, observed) {
  const matches = participants.filter((p) => Object.entries(context).every(([key, value]) => p[key] === value));
  assert.equal(matches.length, 1, "native participant lifecycle missing or ambiguous");
  const actual = matches[0]; same([observed.id, observed.imageId], [actual.id, actual.imageId]);
  if (actual.restartCount === 0) same(observed.startedAt, actual.state.StartedAt);
  return actual.restartCount === 0 && actual.state.Running && actual.state.ExitCode === 0 && !actual.state.Restarting
    && !actual.state.OOMKilled && !actual.state.Dead
    && actual.state.Paused === (["calibration", "steady"].includes(context.stage) && context.role === "app");
}

export function executionWorkerCompleted(participants, context, exitCode) {
  const matches = participants.filter((p) => Object.entries(context).every(([key, value]) => p[key] === value));
  assert.equal(matches.length, 1, "native worker lifecycle missing or ambiguous");
  const { state, restartCount } = matches[0], start = Date.parse(state.StartedAt), finish = Date.parse(state.FinishedAt);
  return state.Status === "exited" && !state.Running && !state.Paused && !state.Restarting && !state.OOMKilled && !state.Dead
    && state.ExitCode === exitCode && restartCount === 0 && start >= 0 && finish >= start;
}

export function executionContext(name, summary) {
  for (const app of summary.inventory) for (const source of sources) {
    const variants = [
      ["functional", null, `${summary.runId}-${app}-${source}`, ["app", "upstream", "capture"], ["", "-upstream", "-capture"]],
      ["qualification", null, `${summary.runId}-q-${app}-${source}`, ["app", "upstream", "qualificationWorker"], ["", "-up", "-worker"]],
      ["calibration", 0, `${summary.runId}-calibration-0-${app}-${source}`, ["app", "upstream", "load"], ["", "-up", "-worker"]],
      ...Array.from({ length: summary.options.passes }, (_, i) => ["steady", i + 1, `${summary.runId}-steady-${i + 1}-${app}-${source}`, ["app", "upstream", "load"], ["", "-up", "-worker"]]),
    ];
    for (const [stage, pass, base, roles, suffixes] of variants) for (const [index, role] of roles.entries())
      if (name === base + suffixes[index]) return { stage, pass, app, source, role };
  }
  if (name === `${summary.runId}-measurement-cpu`) return { stage: "measurement", pass: null, app: null, source: null, role: "cpuReader" };
  throw new Error("unknown native participant");
}

function expectation(context, summary) {
  const { stage, pass, app, source, role } = context;
  if (role === "cpuReader") return { image: summary.tools.nodeImage, nanoCpus: 1e9, cpuset: "", memory: 128 * 2 ** 20,
    cmd: ["node", "-e", "setInterval(() => {}, 1000)"], network: "none" };
  const functional = stage === "functional", cpu = functional ? { quota: role === "app" ? 1 : 2, cpuset: null }
    : summary.timing?.cpus?.[role === "app" ? "app" : role === "upstream" ? "api" : "load"];
  assert.ok(cpu, "participant CPU policy unavailable");
  const base = functional ? `${summary.runId}-${app}-${source}` : stage === "qualification" ? `${summary.runId}-q-${app}-${source}`
    : `${summary.runId}-${stage}-${pass}-${app}-${source}`;
  const worker = ["capture", "qualificationWorker", "load"].includes(role);
  let cmd = null;
  if (role === "upstream") cmd = ["node", functional ? "bench/mixed-production/upstream.mjs"
    : stage === "qualification" ? "bench/marketplace/upstream.mjs" : "bench/mixed-production/load-upstream.mjs"];
  if (worker) cmd = ["node", `bench/mixed-production/${role === "capture" ? "worker" : role === "load" ? "load-worker" : "qualify-worker"}.mjs`,
    functional ? `/out/${app}/${source}/settings.json` : stage === "qualification" ? `/out/measurement/${app}/${source}/qualification/settings.json`
      : `/out/measurement/${app}/${source}/${stage}-${pass}/settings.json`];
  return { image: role === "app" ? summary.apps[app]?.image?.id : role === "upstream" ? summary.tools.nodeImage : summary.tools.browserImage,
    nanoCpus: cpu.quota * 1e9, cpuset: cpu.cpuset ?? "", memory: role === "upstream" ? 512 * 2 ** 20 : role === "load" ? 2 ** 31 : 2 ** 30,
    shmSize: ["capture", "load"].includes(role) ? 512 * 2 ** 20 : null,
    network: worker ? `container:${base}` : `${summary.runId}-net`, cmd };
}

// Only public, bounded contract configuration is serialized. No command text,
// arbitrary environment, Docker errors, cookies or control tokens are retained.
export function executionParticipant(info, image, deployment = null) {
  const env = [];
  for (const entry of info.Config?.Env ?? []) {
    const at = entry.indexOf("="); assert.ok(at > 0);
    const key = entry.slice(0, at), value = entry.slice(at + 1);
    if (deployment?.settings && key === "DJANGO_SETTINGS_MODULE") {
      env.push([key, value === deployment.settings ? value : { sha256: hash(value) }]);
      continue;
    }
    if (!new Set(["MARKETPLACE_SOURCE", "PROFILE", "PLAYWRIGHT_BROWSERS_PATH"]).has(key)) continue;
    const allowed = key === "MARKETPLACE_SOURCE" ? sources.includes(value) : key === "PROFILE" ? ["", "matched"].includes(value) : value === "/ms-playwright";
    env.push([key, allowed ? value : { sha256: hash(value) }]);
  }
  const state = info.State ?? {}, host = info.HostConfig ?? {};
  return { id: nullable(info.Id), name: nullable(info.Name?.replace(/^\//, "")), imageId: nullable(info.Image),
    owner: { run: nullable(info.Config?.Labels?.[label]), agent: nullable(info.Config?.Labels?.["agent.owner"]), task: nullable(info.Config?.Labels?.["agent.task"]) },
    restartCount: nullable(info.RestartCount),
    state: Object.fromEntries(["Status", "Running", "Paused", "Restarting", "OOMKilled", "Dead", "Pid", "ExitCode", "StartedAt", "FinishedAt"].map((key) => [key, nullable(state[key])])),
    limits: Object.fromEntries(["NanoCpus", "CpuQuota", "CpuPeriod", "CpusetCpus", "Memory", "MemorySwap", "ShmSize", "PidsLimit"].map((key) => [key, nullable(host[key])])),
    networkMode: nullable(host.NetworkMode), env,
    commandSha256: info.Config ? digest({ entrypoint: info.Config.Entrypoint ?? null, cmd: info.Config.Cmd ?? null }) : null,
    cmdSha256: info.Config ? digest(info.Config.Cmd ?? null) : null,
    entrypointSha256: info.Config ? digest(info.Config.Entrypoint ?? null) : null,
    image: { id: nullable(image?.Id), commandSha256: image?.Config ? digest({ entrypoint: image.Config.Entrypoint ?? null, cmd: image.Config.Cmd ?? null }) : null,
      entrypointSha256: image?.Config ? digest(image.Config.Entrypoint ?? null) : null },
    mounts: (info.Mounts ?? []).map((mount) => ({ type: nullable(mount.Type), destination: nullable(mount.Destination), readOnly: !mount.RW,
      volume: mount.Type === "volume" ? nullable(mount.Name) : null, sourceSha256: typeof mount.Source === "string" ? mountSourceHash(mount.Source) : null }))
      .sort((a, b) => a.destination.localeCompare(b.destination, "en")) };
}

const lines = (raw) => raw === "" ? [] : raw.split(/\r?\n/);
function list(raw, type) {
  assert.equal(typeof raw, "string"); assert.ok(Buffer.byteLength(raw) <= 1024 * 1024);
  const rows = lines(raw);
  assert.ok(rows.every((row) => (type === "volume" ? safeName : type === "image" ? imageId : containerId).test(row)), "invalid Docker inventory");
  assert.equal(new Set(rows).size, rows.length, "duplicate Docker inventory");
  return rows;
}

export function createExecutionEvidence({ summary, docker }) {
  const attempted = new Set(), pending = new Set(), volumes = new Set();
  const originalIds = new Map(), removals = new Map(), originalNetworks = new Map(), created = new Map();
  const participants = summary.participants = {}, terminals = [];
  const query = async (args, type = "container") => {
    try { return list(await docker(args, { cleanup: true }), type); }
    catch { return null; }
  };
  const inspect = async (name, phase, id) => {
    try {
      const containers = JSON.parse(await docker(["inspect", "--type", "container", id], { cleanup: true }));
      assert.ok(Array.isArray(containers) && containers.length === 1);
      const [info] = containers, labels = info.Config?.Labels;
      same([info.Id, labels?.[label], labels?.["agent.owner"], labels?.["agent.task"]], [id, summary.runId, "codex", summary.runId]);
      const actualName = info.Name?.replace(/^\//, "");
      assert.ok(typeof actualName === "string" && safeName.test(actualName));
      if (phase === "created" || !created.has(name)) same(actualName, name);
      const images = JSON.parse(await docker(["image", "inspect", info.Image], { cleanup: true }));
      assert.ok(Array.isArray(images) && images.length === 1); same(images[0].Id, info.Image);
      const context = executionContext(name, summary);
      const value = executionParticipant(info, images[0], context.role === "app" ? nativeDeployment(summary.options, context.app) : null);
      const attached = value.mounts.filter((m) => m.type === "volume").map((m) => m.volume);
      assert.ok(attached.every((v) => typeof v === "string" && safeName.test(v)));
      if (phase === "created") {
        created.set(name, value);
        participants[name] = { ...executionContext(name, summary), id, imageId: value.imageId, removed: false };
      }
      for (const volume of attached) volumes.add(volume);
      return value;
    } catch { return null; }
  };
  const absentContainer = (id) => query(["ps", "-a", "--no-trunc", "--filter", `id=${id}`, "--format", "{{.ID}}"]);
  const volumeQueries = async (names = volumes) => {
    let absent = true;
    for (const name of names) {
      const rows = await query(["volume", "ls", "--filter", `name=^${name.replaceAll(".", "\\.")}$`, "--format", "{{.Name}}"], "volume");
      if (rows?.length !== 0) absent = false;
    }
    return absent;
  };
  const create = async (name, operation) => {
    executionContext(name, summary); assert.ok(!attempted.has(name)); attempted.add(name); pending.add(name);
    let result, cause;
    try { result = await operation(); } catch { cause = "docker-create-command-failed"; }
    if (!cause && (typeof result !== "string" || !containerId.test(result))) cause = "docker-create-id-unavailable";
    if (!cause) originalIds.set(name, result);
    const ids = await query(["ps", "-a", "--no-trunc", "--filter", `name=^/${name}$`, "--format", "{{.ID}}"]);
    if (cause) throw new ParticipantSetupError(cause);
    if (ids?.length !== 1 || ids[0] !== result) throw new ParticipantSetupError("docker-create-name-unconfirmed");
    if (!await inspect(name, "created", result)) throw new ParticipantSetupError("docker-create-inspection-failed");
    return result;
  };
  return {
    create,
    async own(name, args) {
      const detached = args[0] === "run";
      assert.ok(detached ? args[1] === "-d" : args[0] === "create", "expected detached run or create");
      const id = await create(name, () => docker(["create", "--name", name, "--label", `${label}=${summary.runId}`,
        "--label", "agent.owner=codex", "--label", `agent.task=${summary.runId}`, ...args.slice(detached ? 2 : 1)]));
      // Bind the create receipt before start so a failed start cannot strand an unacknowledged ID.
      if (detached) try { await docker(["start", id]); }
      catch { throw new ParticipantSetupError("docker-start-command-failed"); }
      return id;
    },
    pendingNames: () => [...pending].reverse(),
    async remove(name) {
      executionContext(name, summary);
      if (!attempted.has(name)) return null;
      if (removals.has(name)) return removals.get(name);
      // This lifecycle records one terminal inspection/removal, not retries with new identities.
      pending.delete(name);
      const removal = (async () => {
        const id = originalIds.get(name);
        assert.ok(containerId.test(id ?? ""), "refusing cleanup without original create ID");
        const p = await inspect(name, "terminal", id); assert.ok(p && p.id === id, "container ownership or terminal inspection unavailable");
        let raw = null;
        try { const receipt = await docker(["rm", "-f", "-v", p.id], { cleanup: true }); same(receipt, p.id); raw = receipt; }
        catch { /* Record only the fixed failure code, never Docker stderr. */ }
        const containers = await absentContainer(p.id);
        const volumesAbsent = await volumeQueries(new Set(p.mounts.filter((m) => m.type === "volume").map((m) => m.volume)));
        assert.ok(raw !== null, "owned container removal failed");
        assert.ok(containers?.length === 0 && volumesAbsent, "owned container or volume absence unconfirmed");
        if (created.has(name)) Object.assign(participants[name], { startedAt: p.state.StartedAt, finishedAt: p.state.FinishedAt,
          status: p.state.Status, exitCode: p.state.ExitCode, oomKilled: p.state.OOMKilled, restartCount: p.restartCount, removed: true });
        // The kernel mount smoke exercises ownership and removal only. A group
        // must also bind its actual launch policy before returning any result.
        if (!summary.executionMounts) return p;
        const context = executionContext(name, summary), { role, source, app } = context;
        const first = created.get(name);
        const expected = expectation(participants[name], summary);
        same([p.id, p.name, p.imageId, p.limits, p.networkMode, p.env, p.commandSha256, p.mounts],
          [first.id, first.name, first.imageId, first.limits, first.networkMode, first.env, first.commandSha256, first.mounts]);
        assert.match(p.imageId, imageId);
        same(p.imageId, expected.image);
        same([p.limits.NanoCpus, p.limits.Memory, p.limits.CpusetCpus], [expected.nanoCpus, expected.memory, expected.cpuset]);
        if (expected.shmSize) same(p.limits.ShmSize, expected.shmSize);
        assert.ok(p.entrypointSha256 && p.commandSha256);
        same(p.entrypointSha256, p.image.entrypointSha256);
        if (expected.cmd === null) same(p.commandSha256, p.image.commandSha256);
        else same(p.cmdSha256, digest(expected.cmd));
        if (role === "app") {
          const deployment = nativeDeployment(summary.options, app), env = new Map(p.env);
          same(env.size, p.env.length);
          same(env.get("MARKETPLACE_SOURCE"), source);
          same(env.get("PROFILE"), summary.options.profile === "matched" ? "matched" : "");
          if (deployment) {
            same(p.commandSha256, digest({ entrypoint: deployment.entrypoint, cmd: deployment.command }));
            if (deployment.settings) same(env.get("DJANGO_SETTINGS_MODULE"), deployment.settings);
          }
        }
        const wanted = role === "app" ? [["/fixtures", summary.executionMounts.output, true]]
          : [["/src", summary.executionMounts.source, true], ["/src/node_modules", summary.executionMounts.dependencies, true], ["/out", summary.executionMounts.output, false],
            ...(role === "cpuReader" ? [["/sys/fs/cgroup", mountSourceHash("/sys/fs/cgroup"), true]] : [])];
        same(p.mounts.filter((m) => m.type === "bind").map((m) => [m.destination, m.sourceSha256, m.readOnly]).sort(), wanted.sort());
        if (expected.network.startsWith("container:")) {
          const parent = originalIds.get(expected.network.slice(10));
          assert.ok(parent); same(p.networkMode, `container:${parent}`);
        } else same(p.networkMode, expected.network);
        const state = p.state, exited = role === "capture" || role === "qualificationWorker";
        assert.ok(Number.isSafeInteger(state.Pid) && (exited ? state.Pid === 0 : state.Pid > 0));
        assert.ok(Date.parse(state.StartedAt) > 0 && Date.parse(state.StartedAt) <= Date.now());
        assert.ok(["Running", "Paused", "Restarting", "Dead", "OOMKilled"].every((key) => typeof state[key] === "boolean"));
        terminals.push({ ...context, id, imageId: p.imageId, state, restartCount: p.restartCount });
        if (exited) {
          const rejected = role === "qualificationWorker" && summary.timing.cells[app][source].qualification?.eligible === false;
          assert.ok(executionWorkerCompleted(terminals, context, rejected ? 1 : 0), "native worker did not complete");
        } else {
          const observed = participants[name];
          same(state.Status, state.Paused ? "paused" : "running");
          assert.ok(bindExecutionParticipant(terminals, context, { id: observed.id, imageId: observed.imageId,
            startedAt: observed.observedStart ?? state.StartedAt }), "native participant failed");
        }
        return p;
      })();
      removals.set(name, removal); return removal;
    },
    async networkCreated(name, id) {
      assert.ok(containerId.test(id) && !originalNetworks.has(name)); originalNetworks.set(name, id);
      try {
        const info = JSON.parse(await docker(["network", "inspect", id], { cleanup: true }))[0];
        same([info.Id, info.Name, info.Labels?.[label]], [id, name, summary.runId]);
      } catch { throw new Error("network inspection unavailable"); }
    },
    async removeNetwork(name) {
      const id = originalNetworks.get(name); assert.ok(containerId.test(id ?? ""), "network cleanup requires original create ID");
      const info = JSON.parse(await docker(["network", "inspect", id], { cleanup: true }))[0];
      same([info.Id, info.Name, info.Labels?.[label]], [id, name, summary.runId]);
      try { const raw = await docker(["network", "rm", info.Id], { cleanup: true });
        assert.ok([name, info.Id].includes(raw)); }
      catch { throw new Error("network cleanup failed"); }
      same(await query(["network", "ls", "--no-trunc", "--filter", `id=${info.Id}`, "--format", "{{.ID}}"]), []);
      originalNetworks.delete(name);
    },
    async removeImage(tag) {
      assert.ok(safeName.test(tag) && tag.startsWith(summary.runId + "-"));
      const ids = await query(["image", "ls", "--no-trunc", "--filter", `reference=${tag}`, "--format", "{{.ID}}"], "image");
      assert.ok(ids && ids.length <= 1, "image inventory unavailable");
      if (ids.length) {
        let info;
        try {
          info = JSON.parse(await docker(["image", "inspect", tag], { cleanup: true }))[0];
          same([info.Id, info.Config?.Labels?.["agent.task"], info.Config?.Labels?.["agent.owner"]], [ids[0], summary.runId, "codex"]);
        } catch { throw new Error("owned image inspection unavailable"); }
        try { const raw = await docker(["image", "rm", tag], { cleanup: true });
          // Docker returns only the removed native tag and immutable image IDs.
          assert.ok(raw.split(/\r?\n/).every((line) => line === `Untagged: ${tag}:latest` || line === `Untagged: ${tag}` || /^Deleted: sha256:[a-f0-9]{64}$/.test(line)));
        } catch { throw new Error("image cleanup failed"); }
      }
      same(await query(["image", "ls", "--no-trunc", "--filter", `reference=${tag}`, "--format", "{{.ID}}"], "image"), []);
    },
    async seal() {
      assert.equal(originalNetworks.size, 0);
      assert.ok(await volumeQueries(), "owned volumes remain");
      for (const [type, args, format] of [["container", ["ps", "-a", "--no-trunc"], "{{.ID}}"], ["network", ["network", "ls", "--no-trunc"], "{{.ID}}"],
        ["image", ["image", "ls", "--no-trunc"], "{{.ID}}"], ["volume", ["volume", "ls"], "{{.Name}}"]])
        same(await query([...args, "--filter", `label=${type === "image" ? "agent.task" : label}=${summary.runId}`, "--format", format], type), []);
      assert.equal(new Set(originalIds.values()).size, attempted.size);
      assert.equal(terminals.length, attempted.size, "incomplete participant inspection");
      for (const name of attempted) {
        const first = created.get(name), p = await removals.get(name);
        assert.ok(first && p && participants[name]?.removed, "missing initial or terminal participant");
      }
      if (summary.complete && summary.timing?.complete && summary.timing.timedApps.length === summary.inventory.length) {
        // Functional, qualification, calibration and each pass have three participants per source.
        assert.equal(attempted.size, 1 + summary.inventory.length * 2 * 3 * (3 + summary.options.passes));
      }
    },
  };
}
