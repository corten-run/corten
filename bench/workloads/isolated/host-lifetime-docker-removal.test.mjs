import assert from "node:assert/strict";
import childProcess, { spawnSync } from "node:child_process";
import { EventEmitter } from "node:events";
import { chmodSync, closeSync, linkSync, mkdtempDisposableSync, openSync, unlinkSync, writeFileSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import test from "node:test";
import { browserCpus, evidenceEpochMs } from "../../fullstack-browser/contract.mjs";
import { EvidenceStore, openEvidence } from "../../fullstack-browser/native-evidence.mjs";
import { ExecutionLedger, replayExecution } from "../../fullstack-browser/native-execution.mjs";
import { groupQualificationPassed, OwnedDocker, run } from "../../fullstack-browser/run.mjs";
import { nativeAttemptCells, replayPrerequisite } from "../../fullstack-browser/verify.mjs";
import { removeOwnedLiveContainer } from "../../live/parity.mjs";
import { definition } from "../registry.mjs";
import { browserDockerGateChildFd, browserDockerGateEnv, browserDockerGateIdentity, composeHostProof, inspectBrowserParticipants,
  lockBrowserDocker, reopenBrowserDockerGate } from "./host-lifetime.mjs";
import { browserMonotonicMs, supervise, waitForBrowserTeardownSample } from "./process.mjs";
import { fixture, stat } from "./test-fixtures/host-lifetime-observer.mjs";

const linux = { skip: process.platform !== "linux" };

async function externalRemoval(t, gate, group = true) {
  let faults = 0;
  const f = await fixture(t, [], group, () => { faults++; }, 0, false, null, gate);
  const id = "a".repeat(64), other = "b".repeat(64), image = "sha256:" + "c".repeat(64);
  const pid = 5000, scope = `/system.slice/docker-${id}.scope`, zero = "0001-01-01T00:00:00Z";
  const state = { Status: "created", Pid: 0, Running: false, Paused: false, Restarting: false,
    Dead: false, OOMKilled: false, ExitCode: 0, StartedAt: zero, FinishedAt: zero };
  const running = { ...state, Status: "running", Pid: pid, Running: true, StartedAt: new Date(f.clock).toISOString() };
  const row = (Id, State) => ({ Id, Image: image, RestartCount: 0, State });
  let present = true, removeAfterList = false;
  const calls = [];
  f.docker = (argv) => {
    assert.deepEqual(argv.slice(0, 3), ["--host", "unix:///var/run/docker.sock", "container"]);
    const args = argv.slice(3); calls.push(args);
    if (args[0] === "ls") {
      assert.deepEqual(args, ["ls", "-aq", "--no-trunc"]);
      const listing = present ? [id, other] : [other];
      if (removeAfterList) present = false;
      return listing.join("\n");
    }
    assert.equal(args.length, 2);
    assert.equal(args[0], "inspect");
    if (args[1] === other) return JSON.stringify([row(other, state)]);
    assert.equal(args[1], id);
    // A Docker CLI nonzero exit has status, not an allowlisted OS error code.
    if (!present) throw Object.assign(new Error("PRIVATE_DOCKER_DIAGNOSTIC"), { status: 1 });
    return JSON.stringify([row(id, running)]);
  };
  f.override = (path) => {
    if (path === `/proc/${pid}/cgroup`) return `0::${scope}\n`;
    if (path === `/proc/${pid}/stat`) return stat(pid);
    if (path === `/sys/fs/cgroup${scope}/cgroup.procs`) return `${pid}\n`;
    if (path === `/sys/fs/cgroup${scope}/cgroup.events`) return "populated 1\n";
    if (group !== true && path === `/sys/fs/cgroup${scope}/cpuset.cpus.effective`) return "1\n";
  };
  const tick = async () => { f.clock += 100; await f.tick(); };

  for (let i = 0; i < 80; i++) await tick();
  const live = f.samples().slice(2);
  assert.equal(live.length, 80);
  for (const { docker } of live) {
    assert.deepEqual(docker.inventory, [id, other]);
    assert.deepEqual(docker.gaps, []);
    assert.equal(docker.participants[0].container.id, id);
    assert.equal(docker.participants[0].kernel.stat, stat(pid));
  }
  assert.equal(faults, 0);

  calls.length = 0; removeAfterList = true;
  await tick();
  assert.deepEqual(calls, [["ls", "-aq", "--no-trunc"], ["inspect", id], ["inspect", other]]);
  assert.equal(faults, 1);
  const failed = f.samples().at(-1).docker;
  assert.deepEqual(failed.inventory, [id, other]);
  assert.deepEqual(failed.gaps, [id]);
  assert.deepEqual(failed.participants.map((r) => r.container.id), [other]);

  removeAfterList = false;
  await tick();
  const next = f.samples().at(-1).docker;
  assert.deepEqual(next.inventory, [other]);
  assert.deepEqual(next.gaps, []);
  assert.deepEqual(next.participants.map((r) => r.container.id), [other]);
  const proof = await f.finish();
  assert.equal(faults, 1);
  assert.deepEqual(f.terminal.firstDockerGap, { stage: "inspect-open", code: "unknown" });
  assert.equal(f.terminal.observerError, null);
  assert.equal(f.terminal.observerFailures.count, 0);
  assert.doesNotMatch(JSON.stringify(f.terminal), /PRIVATE_DOCKER_DIAGNOSTIC/);
  assert.equal(proof.status, "verified", "command scope evidence is sound independently of the Docker gap");
  if (group === true) assert.equal(inspectBrowserParticipants({ schema: "native-browser-host-subject/v2",
    participants: [{ id }, { id: other }] }, proof), false);
}

test("unbound: listed browser container removed before inspect remains a gap after a clean nonempty census", (t) => externalRemoval(t));
test("bound: removal outside the gate still fails closed and a later inventory cannot erase it", linux, (t) =>
  externalRemoval(t, anchor(t).gate));

const id = "a".repeat(64), task = "browser-abcdef";
function anchor(t) {
  const directory = mkdtempDisposableSync(join(tmpdir(), "browser-docker-gate-"));
  const path = join(directory.path, "command.log"), fd = openSync(path, "wx", 0o600);
  const gate = { fd, identity: browserDockerGateIdentity(fd) };
  let closed = false;
  const close = () => { if (!closed) { closed = true; closeSync(fd); } };
  t.after(() => { try { close(); } finally { directory.remove(); } });
  return { gate, path, close };
}

function probe(gate, mode = "-x") {
  const fd = reopenBrowserDockerGate(gate);
  try {
    const result = spawnSync("/usr/bin/flock", [mode, "-n", "-E", "75", "0"], {
      stdio: [fd, "ignore", "ignore"], timeout: 1000, killSignal: "SIGKILL",
    });
    assert.ifError(result.error); assert.equal(result.signal, null);
    return result.status;
  } finally { closeSync(fd); }
}

async function browserSealFixture(t) {
  const { gate } = anchor(t), f = await fixture(t, [], true, undefined, 0, false, null, gate);
  const task = "browser-01234567-abc", image = "sha256:" + "b".repeat(64), pid = 5000, scope = `/system.slice/docker-${id}.scope`;
  const labels = { "agent.owner": "codex", "agent.task": task };
  let present = true;
  f.nextPid = pid;
  const zeroTime = "0001-01-01T00:00:00Z";
  const state = { Status: "created", Pid: 0, Running: false, Paused: false, Restarting: false,
    Dead: false, OOMKilled: false, ExitCode: 0, StartedAt: zeroTime, FinishedAt: zeroTime };
  f.docker = (argv) => argv[3] === "ls" ? present ? id : ""
    : JSON.stringify([{ Id: id, Image: image, State: state, RestartCount: 0, Config: { Labels: labels } }]);
  f.override = (path) => {
    if (path === `/proc/${pid}/cgroup`) return `0::${scope}\n`;
    if (path === `/sys/fs/cgroup${scope}/cgroup.procs`) return `${pid}\n`;
    if (path === `/sys/fs/cgroup${scope}/cgroup.events`) return "populated 1\n";
  };
  const tick = async () => { f.clock += 100; await f.tick(); };
  await tick();
  assert.equal(f.samples().at(-1).docker.participants[0].kernel, null);
  Object.assign(state, { Status: "running", Pid: pid, Running: true, StartedAt: new Date(f.clock).toISOString() });
  await tick();
  const sampled = f.samples().at(-1).docker.participants[0].kernel.processes[0];
  assert.ok(!f.reads.some((path) => path === `/proc/${pid}/mountinfo`), "the timed observation does not classify storage mounts");
  present = false;
  return { gate, f, task, image, labels, sampled, tick };
}

function imageInspectionChild() {
  return Object.assign(new EventEmitter(), { unref() {} });
}

test("Browser checkpoint waits for image inspect close after its abort callback", { ...linux, timeout: 15000 }, async (t) => {
  const { f, task, image } = await browserSealFixture(t), child = imageInspectionChild();
  const controller = new AbortController();
  let result;
  t.mock.method(childProcess, "execFile", (_file, _args, options, callback) => {
    options.signal.addEventListener("abort", () => callback(new Error("image inspect aborted")), { once: true });
    return child;
  });
  syncBuiltinESMExports();
  const running = f.seal({ task, images: [image], containers: [id] }, controller.signal).catch((error) => { result = error; });
  try {
    controller.abort();
    await new Promise(setImmediate);
    assert.equal(result, undefined, "callback rejection is not child closure");
  } finally { child.emit("close", null, "SIGKILL"); await running; }
  assert.equal(result?.message, "image inspect aborted");
});

for (const mode of ["EMFILE", "ENFILE", "pending input"]) {
  test(`Browser hash helper joins close after ${mode}`, { ...linux, timeout: 15000 }, async (t) => {
    const { f, task, image, labels, tick } = await browserSealFixture(t);
    const controller = new AbortController(), child = imageInspectionChild();
    t.mock.method(childProcess, "execFile", (_file, _args, _options, callback) => {
      const inspect = imageInspectionChild();
      queueMicrotask(() => { callback(null, JSON.stringify([{ Id: image, Config: { Labels: labels } }])); inspect.emit("close", 0, null); });
      return inspect;
    });
    const { promise: started, resolve: startedRead } = Promise.withResolvers();
    const hasPipes = mode === "pending input";
    let kills = 0, closed = false, failure;
    child.pid = hasPipes ? 5001 : undefined;
    child.stdin = child.stdout = null;
    child.kill = (signal) => { assert.equal(signal, "SIGKILL"); kills++; return true; };
    if (hasPipes) {
      child.stdin = new PassThrough(); child.stdout = new PassThrough();
      child.stdin.unref = child.stdout.unref = () => {};
      child.stdin.end = () => { startedRead(); }; // The input write has not drained.
    }
    const spawnMock = t.mock.method(childProcess, "spawn", () => {
      if (!hasPipes) queueMicrotask(() => {
        // Capture the missing handler as a test failure rather than an uncaught
        // asynchronous error terminating the whole test file.
        if (child.listenerCount("error")) child.emit("error", Object.assign(new Error("spawn refused"), { code: mode }));
        startedRead();
      });
      return child;
    });
    syncBuiltinESMExports();
    const finished = f.seal({ task, images: [image], containers: [id] }, controller.signal)
      .then(() => { closed = true; }, (error) => { closed = true; failure = error; });
    try {
      await new Promise(setImmediate); await tick(); await started;
      if (hasPipes) {
        controller.abort();
        assert.equal(kills, 1);
        assert.equal(child.stdin.destroyed, true);
      } else assert.ok(child.listenerCount("error"), "spawn failure must have an error listener even with no pipes");
      await Promise.resolve(); assert.equal(closed, false);
    } finally {
      child.emit("close", 1, null);
      try { await finished; }
      finally { spawnMock.mock.restore(); syncBuiltinESMExports(); }
    }
    assert.equal(failure?.operation, "executable-hash-helper");
    if (!hasPipes) assert.equal(failure.code, mode);
  });
}

test("official Browser checkpoint hashes off the census gate and leaves periodic samples live", { ...linux, timeout: 15000 }, async (t) => {
  const { gate, f, task, image, labels, sampled, tick } = await browserSealFixture(t);
  t.mock.method(childProcess, "execFile", (file, args, _options, callback) => {
    assert.equal(file, "docker"); assert.deepEqual(args, ["--host", "unix:///var/run/docker.sock", "image", "inspect", image]);
    const child = imageInspectionChild();
    queueMicrotask(() => { callback(null, JSON.stringify([{ Id: image, Config: { Labels: labels } }])); child.emit("close", 0, null); });
    return child;
  });
  const spawn = childProcess.spawn;
  const { promise: helperDone, resolve: entered } = Promise.withResolvers(), { promise: release, resolve: letReturn } = Promise.withResolvers();
  const unreferenced = new Set();
  t.mock.method(childProcess, "spawn", (...args) => {
    const child = spawn(...args), emit = child.emit;
    if (args[1]?.[1] === "--hash-open-executables") {
      for (const [name, handle] of Object.entries({ process: child, stdin: child.stdin, stdout: child.stdout })) {
        const unref = handle.unref;
        handle.unref = function () { unreferenced.add(name); return unref.call(this); };
      }
      child.emit = function (event, ...values) {
        if (event !== "close") return emit.call(this, event, ...values);
        entered(); release.then(() => emit.call(this, event, ...values)); return true;
      };
    }
    return child;
  });
  syncBuiltinESMExports();
  let acknowledged = false;
  const seal = f.seal({ task, images: [image], containers: [id] }, AbortSignal.timeout(5000)).then(() => { acknowledged = true; });
  try {
    await new Promise(setImmediate);
    assert.equal(acknowledged, false, "must wait for a fresh ordinary sample");
    await tick(); await Promise.race([helperDone, seal]);
    assert.equal(acknowledged, false); assert.equal(probe(gate), 0);
    assert.deepEqual(unreferenced, new Set(["process", "stdin", "stdout"]));
    const before = f.samples().length;
    for (let i = 0; i < 12; i++) await tick();
    assert.equal(f.samples().length - before, 12); assert.equal(acknowledged, false);
  } finally { letReturn(); await seal; }
  f.unlinkNextExecutable();
  assert.equal((await f.finish()).status, "verified");
  assert.ok(f.proof().executables.some((entry) => entry.ref === sampled.executableRef));
});

for (const mismatch of ["owner", "task", "id"]) {
  test(`Browser checkpoint does not retire a pin with the wrong original image ${mismatch}`, linux, async (t) => {
    const { f, task, image, labels, sampled, tick } = await browserSealFixture(t);
    const info = { Id: image, Config: { Labels: { ...labels } } };
    if (mismatch === "id") info.Id = "sha256:" + "c".repeat(64);
    else info.Config.Labels[`agent.${mismatch}`] = "foreign";
    t.mock.method(childProcess, "execFile", (_file, _args, _options, callback) => {
      const child = imageInspectionChild();
      queueMicrotask(() => { callback(null, JSON.stringify([info])); child.emit("close", 0, null); });
      return child;
    });
    syncBuiltinESMExports();
    await Promise.all([
      assert.rejects(f.seal({ task, images: [image], containers: [id] }, AbortSignal.timeout(5000)),
        { message: "Browser executable cleanup checkpoint unconfirmed" }),
      new Promise(setImmediate).then(tick),
    ]);
    // Unlinking an unretired descriptor must still fail the strict final seal.
    f.unlinkNextExecutable();
    await assert.rejects(f.finish(), { message: `host-executable-proof-incomplete: executable-hash-before: identity-ctime (${sampled.executableRef})` });
  });
}

for (const accepted of [false, true]) test(`Browser image removal requires a positive checkpoint (${accepted})`, async (t) => {
  const task = "browser-01234567-abc", image = "sha256:" + "b".repeat(64), operations = [], records = [];
  const owned = new OwnedDocker(task, { append: (event) => records.push(event) });
  let imagePresent = true;
  owned.containers.add(id); owned.participants.set(id, {}); owned.images.add("original-tag"); owned.imageIds.set("original-tag", image);
  owned.network = "original-network";
  owned.remove = async (value) => { operations.push(["container", value]); owned.containers.delete(value); };
  const replacement = t.mock.method(childProcess, "spawn", (file, args) => {
    assert.equal(file, "docker");
    if (!args.includes("ls") && args[0] !== "ps") operations.push(args);
    if (args[0] === "image" && args[1] === "rm") imagePresent = false;
    const child = new EventEmitter(); child.stdout = new PassThrough(); child.stderr = new PassThrough();
    queueMicrotask(() => {
      child.stdout.end(args[1] === "inspect" ? JSON.stringify([{ Labels: { "agent.task": task } }])
        : args[0] === "image" && imagePresent ? image : "");
      child.stderr.end(); child.emit("close", 0, null);
    });
    return child;
  });
  syncBuiltinESMExports();
  try {
    const errors = await owned.cleanup(async (...args) => {
      operations.push(args);
      if (!accepted) throw new Error("untrusted detail");
    });
    assert.deepEqual(operations, [["container", id], ["network", "inspect", "original-network"], ["network", "rm", "original-network"],
      [task, [image], [id]], ...(accepted ? [["image", "rm", image]] : [])]);
    assert.deepEqual(records.find(({ kind, scope }) => kind === "image" && scope === "owned")?.ids, accepted ? [] : [image]);
    assert.deepEqual(errors, accepted ? [] : ["Browser executable cleanup checkpoint unconfirmed"]);
  } finally { replacement.mock.restore(); syncBuiltinESMExports(); }
});

for (const group of ["live-delivery", "recoverable-live"]) {
  test(`${group}: the 100 ms census fences an exact owned removal and keeps its terminal anchor`, linux, async (t) => {
    const { gate, close } = anchor(t), peer = reopenBrowserDockerGate(gate);
    t.after(() => closeSync(peer));
    const runnerGate = { ...gate, fd: peer };
    let faults = 0, present = true;
    const f = await fixture(t, [], group, () => { faults++; }, 0, false, null, gate);
    assert.equal(f.intervalMs, 100, "Live keeps the interval timer");
    const zero = "0001-01-01T00:00:00Z";
    const info = { Id: id, Image: "sha256:" + "b".repeat(64), RestartCount: 0,
      Config: { Labels: { "agent.owner": "codex", "agent.task": "bench-parity-live" } },
      State: { Status: "created", Pid: 0, Running: false, Paused: false, Restarting: false,
        Dead: false, OOMKilled: false, ExitCode: 0, StartedAt: zero, FinishedAt: zero } };
    const json = JSON.stringify([info]);
    f.docker = (argv) => {
      const [operation, target] = argv.slice(3);
      if (operation === "ls") {
        const listed = present ? id : "";
        // Attempt the competing exclusive operation after the list took its view.
        if (listed && probe(runnerGate) === 0) present = false;
        return listed;
      }
      assert.equal(target, id);
      assert.equal(probe(runnerGate), 75, "inspect still owns the census lock");
      assert.ok(present);
      return json;
    };
    f.clock += 100; await f.tick();
    assert.deepEqual(f.samples().at(-1).docker.inventory, [id]);
    assert.deepEqual(f.samples().at(-1).docker.gaps, []);
    const calls = [], docker = (args) => {
      calls.push(args);
      assert.deepEqual(args, ["inspect", id]);
      assert.equal(probe(gate), 0, "ownership inspection is outside the gate");
      return json;
    };
    removeOwnedLiveContainer(docker, id, runnerGate, (binary, args, options) => {
      calls.push(args);
      assert.equal(binary, "docker");
      assert.equal(probe(gate, "-s"), 75, "exclusive lock held through the synchronous call");
      assert.equal(options.killSignal, "SIGKILL");
      assert.equal(options.timeout, 180000);
      present = false;
      return { status: 0, signal: null, stdout: "" };
    });
    assert.deepEqual(calls, [["inspect", id], ["rm", "-f", "-v", id]]);
    assert.equal(probe(gate), 0, "lock released after command settlement");
    close();
    assert.equal((await f.finish()).status, "verified");
    assert.deepEqual(f.samples().at(-1).docker.inventory, []);
    assert.equal(faults, 0);
  });

  test(`${group}: removal outside the gate leaves a gap after a clean census`, linux, (t) =>
    externalRemoval(t, anchor(t).gate, group));

  test(`${group}: a late terminal Docker census blocks replay even after a clean drain`, linux, async (t) => {
    const { gate } = anchor(t);
    const f = await fixture(t, [], group, undefined, 0, false, null, gate);
    f.clock += 100; await f.tick();
    const previous = f.samples().at(-1).at, lists = [], budgets = [];
    f.flock = (_args, options, acquire) => { budgets.push(options.timeout); return acquire(); };
    f.docker = (args) => {
      assert.deepEqual(args.slice(3), ["ls", "-aq", "--no-trunc"]);
      lists.push(f.clock - previous);
      if (lists.length === 1) f.clock += 201;
      return "";
    };
    f.clock = previous + 800;
    const proof = await f.finish();
    assert.equal(f.terminal.terminal, true);
    assert.equal(f.terminal.empty, true);
    assert.equal(f.removed, true);
    assert.deepEqual({ status: proof.status, observer: proof.checks.observer, cleanupComplete: proof.cleanupComplete,
      error: f.terminal.observerError, faults: f.terminal.observerFailures.count, lists, budgets },
    { status: "blocked", observer: false, cleanupComplete: false, error: "host-observation-gap", faults: 1,
      lists: [800, 1001], budgets: [100, 1000] });
    assert.equal(proof.checks.terminal, true);
    assert.equal(proof.checks.empty, true);
  });
}

test("a gated Live removal refuses a synchronous timeout even with exit status zero", linux, (t) => {
  const { gate } = anchor(t);
  const inspect = () => JSON.stringify([{ Id: id, Config: { Labels: {
    "agent.owner": "codex", "agent.task": "bench-parity-live",
  } } }]);
  const timeout = Object.assign(new Error("synchronous removal timed out"), { code: "ETIMEDOUT" });
  assert.throws(() => removeOwnedLiveContainer(inspect, id, gate, (program, args, options) => {
    assert.equal(program, "docker");
    assert.deepEqual(args, ["rm", "-f", "-v", id]);
    assert.equal(options.killSignal, "SIGKILL");
    assert.equal(probe(gate, "-s"), 75);
    return { status: 0, signal: null, error: timeout, stdout: "", stderr: "" };
  }), (error) => error.receipt?.status === 0 && error.receipt.error === timeout.message);
  assert.equal(probe(gate), 0, "failed removal released the lock after settlement");
});

function fakeDocker(t, reply) {
  const spawn = childProcess.spawn;
  t.mock.method(childProcess, "spawn", (binary, args, ...rest) => {
    if (binary === process.execPath && args[1] === "--hash-open-executables") return spawn(binary, args, ...rest);
    assert.equal(binary, "docker");
    const child = new EventEmitter();
    child.stdout = new PassThrough(); child.stderr = new PassThrough(); child.kill = () => true;
    const response = reply(args, child);
    if (response) {
      const [output, code = 0] = response;
      setImmediate(() => { child.stdout.end(output); child.stderr.end(); child.emit("close", code, null); });
    }
    return child;
  });
  syncBuiltinESMExports();
  t.after(() => { t.mock.restoreAll(); syncBuiltinESMExports(); });
}

const removalTask = "browser-01234567-abc";
const removalInfo = {
  Id: id, Image: "sha256:" + "b".repeat(64), RestartCount: 0,
  Config: { Labels: { "agent.owner": "codex", "agent.task": removalTask } },
  State: { Status: "exited", Running: false, Pid: 0, Paused: false, Dead: false, Restarting: false,
    OOMKilled: false, ExitCode: 137, StartedAt: "2025-01-01T00:00:00Z", FinishedAt: "2025-01-01T00:00:01Z" },
};

test("r212: slow exact stopped-container removal keeps the census running and confirms absence", linux, async (t) => {
  const { gate } = anchor(t), f = await fixture(t, [], true, undefined, 0, false, null, gate);
  const { promise: waiting, resolve: waited } = Promise.withResolvers();
  const { promise: removing, resolve: removeStarted } = Promise.withResolvers();
  const startedAt = f.samples().at(-1).at;
  let present = true, race = false, running = true, child, removed = false, phase = "exited", recorded = false;
  const whileRunning = { ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: 5000 } };
  f.docker = (args) => {
    const [op, target] = args.slice(3);
    if (op === "ls") {
      const listed = present ? id : "";
      if (race) present = false;
      return listed;
    }
    assert.equal(target, id);
    if (!present) throw Object.assign(new Error("test lost the listed ID"), { status: 1 });
    return JSON.stringify([{ ...removalInfo, State: { ...removalInfo.State, Status: phase, Dead: phase === "removing" } }]);
  };
  process.connected = true;
  t.after(() => { delete process.connected; delete process.send; });
  process.send = ({ type, id, task, container, stop }) => {
    assert.equal(type, "browser-teardown-slot");
    if (stop) {
      assert.equal(running, true);
      process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, deadline: browserMonotonicMs() + 500 });
      return;
    }
    assert.equal(running, false);
    const unregister = waitForBrowserTeardownSample(gate.identity, { task, container },
      () => process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true }));
    t.after(unregister);
    waited();
  };
  fakeDocker(t, (args, cli) => {
    if (args[0] === "inspect") {
      return [JSON.stringify([running ? whileRunning : removalInfo])];
    }
    if (args[0] === "stop") {
      assert.deepEqual(args, ["stop", "--time", "0", id]);
      assert.ok(recorded, "terminal receipt I/O completed while the container was still running");
      assert.equal(probe(gate, "-s"), 75, "a PID/cgroup sample cannot overlap the stop");
      running = false;
      return [""];
    }
    assert.deepEqual(args, ["rm", "-v", id]);
    assert.equal(probe(gate), 0);
    phase = "removing"; child = cli; removeStarted();
  });
  const events = [];
  const owned = new OwnedDocker(removalTask, { append(event) { events.push(event); } }, true, gate);
  owned.participant = async (target, phase, verify) => {
    assert.equal(target, id); assert.equal(phase, "terminal");
    verify(whileRunning);
    await new Promise((resolve) => setImmediate(resolve));
    assert.ok(running);
    recorded = true;
  };
  owned.inventories = async () => {};
  owned.containers.add(id);
  const removal = owned.remove(id).then(() => { removed = true; });
  await waiting;
  assert.equal(child, undefined, "no removal before a fresh clean sample");
  f.clock += 100; await f.tick();
  await removing;
  try {
    for (let i = 0; i < 7; i++) { f.clock += 200; await f.tick(); }
    assert.ok(f.samples().at(-1).at - startedAt >= 1500);
    assert.equal(f.samples().at(-1).docker.participants[0].container.state.Status, "removing");
    assert.equal(f.samples().at(-1).docker.participants[0].container.state.Dead, true);
    assert.equal(removed, false);
    race = true;
    f.clock += 100; await f.tick();
    assert.deepEqual(f.samples().at(-1).docker, { inventory: [], participants: [], gaps: [] });
  } finally {
    child.stdout.end(); child.stderr.end(); child.emit("close", 0, null);
    await removal;
  }
  assert.equal(owned.containers.size, 0);
  assert.deepEqual(events.map(({ at: _at, ...event }) => event), [{ event: "remove", kind: "container", id, code: 0, mode: "stopped" }]);
  assert.equal((await f.finish()).status, "verified", JSON.stringify(f.terminal.observerFailures));
});

test("a failed pre-dispatch inspect does not strand other owned Docker resources", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate), other = "e".repeat(64);
  owned.containers.add(id); owned.containers.add(other);
  let initial = true;
  const removals = [];
  fakeDocker(t, (args) => {
    if (args[0] === "inspect") {
      if (initial) { initial = false; return ["", 1]; }
      return [JSON.stringify([{ ...removalInfo, Id: args[1] }])];
    }
    assert.deepEqual(args.slice(0, 3), ["rm", "-f", "-v"]);
    removals.push(args[3]);
    return [""];
  });
  await assert.rejects(owned.remove(id), /container unavailable before stop/);
  assert.deepEqual(removals, []);
  assert.deepEqual(await owned.cleanup(undefined, true), []);
  assert.deepEqual(removals, [id, other]);
  assert.equal(owned.containers.size, 0);
});

test("failed-run cleanup requires a fresh ownership inspect before forced removal", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  owned.containers.add(id);
  const calls = [];
  fakeDocker(t, (args) => {
    calls.push(args);
    return args[0] === "inspect" ? ["", 1] : [""];
  });
  await assert.rejects(owned.remove(id), /unavailable before stop/);
  const failures = await owned.cleanup(undefined, true);
  assert.deepEqual(calls, [["inspect", id], ["inspect", id]]);
  assert.deepEqual(failures, ["Browser Docker container unavailable before stop"]);
  assert.equal(owned.containers.has(id), true);
});

test("failed-run cleanup does not force-remove from a late ownership inspect", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate), calls = [];
  owned.containers.add(id);
  const { promise: entered, resolve: enter } = Promise.withResolvers();
  let elapsed = 0n;
  const clock = process.hrtime.bigint;
  t.mock.method(process.hrtime, "bigint", () => clock() + elapsed);
  fakeDocker(t, (args, child) => {
    calls.push(args);
    if (args[0] === "inspect") enter(child);
    else return [""];
  });
  const refused = assert.rejects(owned.remove(id, true), /container unavailable before stop/);
  const child = await entered;
  elapsed = 31000000000n;
  child.stdout.end(JSON.stringify([removalInfo])); child.stderr.end(); child.emit("close", 0, null);
  await refused;
  assert.deepEqual(calls, [["inspect", id]]);
  assert.equal(owned.containers.has(id), true);
  assert.equal(probe(gate), 0);
});

for (const pending of ["container", "image"])
test(`ordinary teardown refuses an unclosed terminal ${pending} inspect before any stop or removal`, linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, { append() { assert.fail("unexpected receipt"); } }, true, gate);
  owned.containers.add(id);
  const { promise: entered, resolve: enter } = Promise.withResolvers();
  const calls = [];
  t.mock.timers.enable({ apis: ["setTimeout"] });
  fakeDocker(t, (args, child) => {
    calls.push(args);
    if (calls.length === 1 || calls.length === 2 && pending === "image") return [JSON.stringify([removalInfo])];
    enter(child);
  });
  const removing = owned.remove(id);
  const child = await entered;
  const settled = removing.then(() => "unexpected success", (error) => error.message);
  t.mock.timers.tick(30000);
  try {
    const outcome = await Promise.race([settled, new Promise((resolve) => setImmediate(() => resolve("still waiting for Docker close")))]);
    assert.match(outcome, /teardown not acknowledged/);
    assert.equal(owned.containers.has(id), true);
    assert.deepEqual(calls, [["inspect", id], ["inspect", id], ...(pending === "image" ? [["image", "inspect", removalInfo.Image]] : [])]);
    assert.equal(probe(gate), 0, "terminal observation must stay outside the census lock");
  } finally {
    child.stdout.end(""); child.stderr.end(); child.emit("close", 0, null);
    await settled;
  }
});

for (const timerFired of [false, true])
test(`failed-run cleanup never retries a late force-removal (timeout callback ran: ${timerFired})`, linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate), other = "e".repeat(64);
  owned.containers.add(id); owned.containers.add(other);
  const mutations = [], events = [];
  owned.record = (event) => events.push(event);
  const { promise: dispatched, resolve: dispatch } = Promise.withResolvers();
  let kills = 0, late = false;
  const monotonic = process.hrtime.bigint;
  t.mock.method(process.hrtime, "bigint", () => monotonic() + (late ? 31000000000n : 0n));
  if (timerFired) t.mock.timers.enable({ apis: ["setTimeout"] });
  fakeDocker(t, (args, child) => {
    if (args[0] === "inspect") return [JSON.stringify([{ ...removalInfo, Id: args[1] }])];
    mutations.push(args);
    if (mutations.length !== 1) return [""];
    child.kill = (signal) => { assert.equal(signal, "SIGKILL"); kills++; return true; };
    dispatch(child);
  });
  const first = assert.rejects(owned.remove(id, true), /(?:removal|teardown) not acknowledged/);
  const child = await dispatched;
  if (timerFired) {
    late = true;
    t.mock.timers.tick(30000);
    assert.equal(kills, 1);
  }
  assert.equal(probe(gate, "-s"), 75, "the gate is held until the force-removal CLI closes");
  late = true;
  child.stdout.end(); child.stderr.end(); child.emit("close", 0, null);
  await first;
  assert.equal(probe(gate), 0);
  const failures = await owned.cleanup(undefined, true);
  assert.deepEqual(mutations, [["rm", "-f", "-v", id]]);
  assert.deepEqual(events, []);
  assert.deepEqual([...owned.containers], [id, other]);
  assert.deepEqual(failures, ["Browser Docker teardown not acknowledged"]);
});

test("a clean stopped-container observation never grants another task's removal", linux, async (t) => {
  const { gate } = anchor(t);
  const f = await fixture(t, [], true, undefined, 0, false, null, gate);
  f.docker = (args) => args[3] === "ls" ? id : JSON.stringify([removalInfo]);
  let granted = false;
  t.after(waitForBrowserTeardownSample(gate.identity, { task: "browser-76543210-cba", container: id }, () => { granted = true; }));
  f.clock += 100; await f.tick();
  assert.equal(f.samples().at(-1).docker.participants[0].container.id, id);
  assert.equal(granted, false);
  assert.equal((await f.finish()).status, "verified");
});

test("the Browser observer refuses an admitted ID reappearing after confirmed absence", linux, async (t) => {
  const { gate } = anchor(t);
  let present = true, granted = false, faults = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.docker = (args) => args[3] === "ls" ? present ? id : "" : JSON.stringify([removalInfo]);
  t.after(waitForBrowserTeardownSample(gate.identity, { task: removalTask, container: id }, () => { granted = true; }));
  const tick = async () => { f.clock += 100; await f.tick(); };
  await tick();
  assert.equal(granted, true);
  present = false;
  await tick();
  assert.deepEqual(f.samples().at(-1).docker.inventory, []);
  assert.equal(faults, 0);
  present = true;
  await tick();
  present = false;
  assert.equal(faults, 1, "reappearance faults even when the exact ID is still exited");
  await f.finish();
  assert.equal(f.terminal.observerError, "host-observation-gap");
});

test("changed state after removal admission aborts isolation before another create", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  const calls = [];
  owned.containers.add(id);
  let admitted = false;
  process.connected = true;
  process.send = ({ id, stop }) => {
    assert.equal(stop, false);
    admitted = true;
    process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true });
  };
  t.after(() => { delete process.connected; delete process.send; });
  fakeDocker(t, (args) => {
    calls.push(args);
    assert.deepEqual(args, ["inspect", id]);
    return [JSON.stringify([{ ...removalInfo, RestartCount: admitted ? 1 : 0 }])];
  });
  await assert.rejects(owned.remove(id), (error) => error.constructor.name === "BrowserIsolationError"
    && error.message === "Browser Docker stopped-container identity unconfirmed");
  await assert.rejects(owned.start("next-case", [], removalInfo.Image), /teardown not acknowledged/);
  assert.deepEqual(await owned.cleanup(undefined, true), ["Browser Docker teardown not acknowledged"]);
  assert.equal(owned.containers.has(id), true);
  assert.deepEqual(calls, Array.from({ length: 3 }, () => ["inspect", id]));
});

for (const [label, spends, observerMs, passed] of [
  ["before cutoff", [0, 14000, 14000], 1000, true],
  ["two stopped-state inspections exceed cutoff", [0, 16000, 16000], 1, false],
  ["observation reaches cutoff", [0, 29000], 1000, false],
  ["initial inspect and stop slot exceed cutoff", [29500, 500], 0, false],
])
test(`ordinary teardown uses one deadline: ${label}`, linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  owned.containers.add(id);
  let clock = 1000, inspect = 0;
  const sent = [], running = spends[0] !== 0;
  t.mock.method(process.hrtime, "bigint", () => BigInt(clock) * 1000000n);
  process.connected = true;
  process.send = ({ id, stop }) => {
    assert.equal(stop, running);
    clock += observerMs;
    process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, ...(stop && { deadline: clock + 700 }) });
  };
  t.after(() => { delete process.connected; delete process.send; });
  fakeDocker(t, (args) => {
    sent.push([args[0], clock - 1000]);
    if (args[0] === "inspect") {
      clock += spends[inspect++] ?? 0;
      return [JSON.stringify([running ? { ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: 5000 } } : removalInfo])];
    }
    // Nothing is sent to a daemon; fail closed even on the old runner.
    if (args[0] === "stop") return ["", 1];
    assert.deepEqual(args, ["rm", "-v", id]);
    return [""];
  });
  if (passed) {
    await owned.remove(id);
    assert.deepEqual(sent, [["inspect", 0], ["inspect", 0], ["inspect", 15000], ["rm", 29000]]);
    assert.equal(owned.containers.has(id), false);
  } else {
    const result = await owned.remove(id).then(() => null, (error) => error);
    assert.ok(sent.every(([op]) => op === "inspect"), JSON.stringify(sent));
    assert.match(result?.message ?? "", /stopped-container (identity unconfirmed|observation unavailable)|teardown not acknowledged/);
    assert.equal(owned.containers.has(id), true);
  }
});

test("the stop slot rechecks the running instance before it can send a stop", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  owned.containers.add(id);
  let slot = false, inspectedUnderLock = false;
  process.connected = true;
  process.send = ({ id, stop }) => {
    assert.equal(stop, true);
    slot = true;
    process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, deadline: browserMonotonicMs() + 700 });
  };
  t.after(() => { delete process.connected; delete process.send; });
  fakeDocker(t, (args) => {
    assert.deepEqual(args, ["inspect", id], "the replacement PID is never stopped or removed");
    if (slot) {
      assert.equal(probe(gate, "-s"), 75);
      inspectedUnderLock = true;
    }
    return [JSON.stringify([{ ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: slot ? 6000 : 5000 } }])];
  });
  await assert.rejects(owned.remove(id), /stopped-container identity unconfirmed/);
  assert.ok(inspectedUnderLock);
  assert.equal(probe(gate), 0);
  assert.deepEqual(await owned.cleanup(undefined, true), ["Browser Docker teardown not acknowledged"]);
  assert.equal(owned.containers.has(id), true);
});

test("a refused removal slot cannot fall back to force-removing a replacement", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  const running = (pid) => ({ ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: pid } });
  let info = running(5000);
  const mutations = [];
  owned.containers.add(id);
  process.connected = true;
  process.send = ({ id, stop }) => {
    if (stop) process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, deadline: browserMonotonicMs() + 700 });
    else {
      assert.equal(info.State.Status, "exited");
      info = { ...running(6000), RestartCount: 1 };
      process.emit("message", { type: "browser-teardown-slot-ack", id, ok: false });
    }
  };
  t.after(() => { delete process.connected; delete process.send; });
  fakeDocker(t, (args) => {
    if (args[0] === "inspect") return [JSON.stringify([info])];
    mutations.push(args);
    if (args[0] === "stop") info = removalInfo;
    return [""];
  });
  await assert.rejects(owned.remove(id), /stopped-container observation unavailable/);
  const cleanup = await owned.cleanup(undefined, true);
  assert.deepEqual(mutations, [["stop", "--time", "0", id]], "cleanup must not force-remove PID 6000");
  assert.equal(info.State.Pid, 6000);
  assert.equal(owned.containers.has(id), true);
  assert.deepEqual(cleanup, ["Browser Docker teardown not acknowledged"]);
});

test("a stop lock cutoff cannot fall back to force-removing a replacement", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate);
  const running = (pid) => ({ ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: pid } });
  let info = running(5000), unlock;
  const mutations = [];
  owned.containers.add(id);
  process.connected = true;
  process.send = ({ id, stop }) => {
    assert.equal(stop, true);
    unlock = lockBrowserDocker(gate, true);
    process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, deadline: browserMonotonicMs() + 200 });
  };
  t.after(() => { delete process.connected; delete process.send; });
  fakeDocker(t, (args) => {
    if (args[0] === "inspect") return [JSON.stringify([info])];
    mutations.push(args);
    return [""];
  });
  try { await assert.rejects(owned.remove(id), /gate acquisition timed out/); }
  finally { unlock?.(); }
  info = { ...running(6000), RestartCount: 1 };
  const cleanup = await owned.cleanup(undefined, true);
  assert.deepEqual(mutations, [], "cleanup must not force-remove PID 6000");
  assert.equal(owned.containers.has(id), true);
  assert.deepEqual(cleanup, ["Browser Docker teardown not acknowledged"]);
});

test("a stop-slot inspect cutoff keeps the census lock until the CLI closes", linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate), calls = [];
  const running = { ...removalInfo, State: { ...removalInfo.State, Status: "running", Running: true, Pid: 5000 } };
  const { promise: entered, resolve: enter } = Promise.withResolvers();
  owned.containers.add(id);
  process.connected = true;
  process.send = ({ id, stop }) => {
    assert.equal(stop, true);
    process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true, deadline: browserMonotonicMs() + 700 });
  };
  t.after(() => { delete process.connected; delete process.send; });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  fakeDocker(t, (args, child) => {
    calls.push(args);
    if (calls.length === 2) enter(child);
    else return [JSON.stringify([running])];
  });
  const refused = assert.rejects(owned.remove(id), /teardown not acknowledged/);
  const child = await entered;
  try {
    assert.equal(probe(gate, "-s"), 75);
    t.mock.timers.tick(700);
    await refused;
    assert.equal(probe(gate, "-s"), 75, "a cutoff is not child closure");
  } finally {
    child.stdout.end(); child.stderr.end(); child.emit("close", null, "SIGKILL");
    await new Promise(setImmediate);
  }
  assert.equal(probe(gate), 0);
  assert.deepEqual(calls, [["inspect", id], ["inspect", id]]);
  assert.equal(owned.containers.has(id), true);
});

for (const op of ["stop", "rm"]) test(`a late successful Docker ${op} acknowledgement is not recorded or retried`, linux, async (t) => {
  const { gate } = anchor(t), owned = new OwnedDocker(removalTask, null, true, gate), calls = [], records = [];
  owned.containers.add(id);
  owned.record = (event) => records.push(event);
  const clock = process.hrtime.bigint;
  let late = false;
  t.mock.method(process.hrtime, "bigint", () => clock() + (late ? 31000000000n : 0n));
  process.connected = true;
  process.send = ({ id, stop }) => process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true,
    ...(stop && { deadline: browserMonotonicMs() + 500 }) });
  t.after(() => { delete process.connected; delete process.send; });
  const { promise: entered, resolve: enter } = Promise.withResolvers();
  fakeDocker(t, (args, child) => {
    calls.push(args[0]);
    if (args[0] === "inspect") return [JSON.stringify([{ ...removalInfo, State: op === "stop"
      ? { ...removalInfo.State, Status: "running", Running: true, Pid: 5000 } : removalInfo.State }])];
    assert.equal(args[0], op);
    enter(child);
  });
  const rejected = assert.rejects(owned.remove(id), /teardown not acknowledged/);
  const child = await entered;
  late = true;
  child.stdout.end(); child.stderr.end(); child.emit("close", 0, null);
  await rejected;
  assert.deepEqual(records, []);
  assert.equal(owned.containers.has(id), true);
  await assert.rejects(owned.remove(id, true), /teardown not acknowledged/);
  assert.deepEqual(calls, op === "stop" ? ["inspect", "inspect", "stop"] : ["inspect", "inspect", "inspect", "rm"]);
  assert.equal(probe(gate), 0);
});

test("the Browser census fences exact removal across list and inspect; terminal census keeps its own anchor", linux, async (t) => {
  const { gate, close } = anchor(t), peer = reopenBrowserDockerGate(gate);
  t.after(() => closeSync(peer));
  const runnerGate = { ...gate, fd: peer };
  const zero = "0001-01-01T00:00:00Z";
  const info = { Id: id, Image: "sha256:" + "b".repeat(64), RestartCount: 0,
    Config: { Labels: { "agent.task": task, "agent.owner": "codex" } },
    State: { Status: "created", Pid: 0, Running: false, Paused: false, Restarting: false,
      Dead: false, OOMKilled: false, ExitCode: 0, StartedAt: zero, FinishedAt: zero } };
  let faults = 0, present = true, race = false;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  const events = [], calls = [];
  f.docker = (argv) => {
    const [command, target] = argv.slice(3);
    calls.push(command);
    if (command === "ls") {
      const listed = present ? id : "";
      if (race && listed) {
        // Emulate the competing remove exactly after the list took its view.
        // Without the observer gate this changes the ID before inspect.
        if (probe(runnerGate) === 0) present = false;
        assert.equal(probe(runnerGate, "-s"), 0);
      }
      return listed;
    }
    assert.equal(target, id);
    if (!present) throw Object.assign(new Error("PRIVATE_DOCKER_DIAGNOSTIC"), { status: 1 });
    assert.equal(probe(runnerGate), 75, "inspect must still have the shared lock");
    return JSON.stringify([info]);
  };
  fakeDocker(t, (args) => {
    if (args[0] === "inspect") {
      assert.deepEqual(args, ["inspect", id]);
      assert.equal(probe(runnerGate), 0, "the runner must not lock its ownership inspect");
      return [JSON.stringify([info])];
    }
    assert.deepEqual(args, ["rm", "-f", "-v", id]);
    assert.equal(probe(runnerGate, "-s"), 75, "the exact remove must have the exclusive lock");
    setImmediate(() => assert.equal(probe(runnerGate, "-s"), 75, "the lock must survive until command close"));
    present = false;
    return [""];
  });
  race = true; f.clock += 100; await f.tick();
  assert.equal(faults, 0);
  assert.deepEqual(calls, ["ls", "inspect"]);
  assert.deepEqual(f.samples().at(-1).docker.gaps, []);
  assert.deepEqual(f.samples().at(-1).docker.inventory, [id]);
  const owned = new OwnedDocker(task, null, true, runnerGate);
  owned.record = (event) => events.push(event);
  owned.containers.add(id);
  await owned.remove(id, true); // Exercise the lock independently of the sample-slot control above.
  assert.deepEqual(events, [{ event: "remove", kind: "container", id, code: 0, mode: "forced" }]);
  assert.equal(owned.containers.size, 0);
  assert.equal(probe(runnerGate), 0);
  close(); // The real supervisor closes the writer before taking the final sample.
  const proof = await f.finish();
  assert.equal(proof.status, "verified");
  assert.deepEqual(f.samples().at(-1).docker.inventory, []);
  assert.equal(f.terminal.firstDockerGap, undefined);
  assert.equal(faults, 0);
});

test("strict Browser replay accepts an exact removal released after the soft cutoff", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, present = true;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  const base = f.clock, pid = 5000, scope = `/system.slice/docker-${id}.scope`, imageId = "sha256:" + "b".repeat(64);
  const state = { Status: "running", Pid: pid, Running: true, Paused: false, Restarting: false,
    Dead: false, OOMKilled: false, ExitCode: 0, StartedAt: new Date(base + 50).toISOString(), FinishedAt: "0001-01-01T00:00:00Z" };
  f.docker = (argv) => {
    if (argv[3] === "ls") return present ? id : "";
    assert.deepEqual(argv.slice(3), ["inspect", id]); assert.equal(present, true);
    return JSON.stringify([{ Id: id, Image: imageId, RestartCount: 0, State: state }]);
  };
  f.override = (path) => {
    if (path === `/proc/${pid}/cgroup`) return `0::${scope}\n`;
    if (path === `/sys/fs/cgroup${scope}/cgroup.procs`) return `${pid}\n`;
    if (path === `/sys/fs/cgroup${scope}/cgroup.events`) return "populated 1\n";
    if (path === `/sys/fs/cgroup${scope}/cpu.max`) return "100000 100000\n";
    if (path === `/sys/fs/cgroup${scope}/memory.max`) return "1073741824\n";
  };
  f.clock = base + 100; await f.tick();
  const terminalAt = base + 1001, releasedAt = terminalAt + 5;
  let unlock = lockBrowserDocker(gate, true);
  f.flock = (_args, options, acquire) => {
    assert.equal(probe(gate, "-s"), 75);
    if (releasedAt >= f.clock + options.timeout) {
      // The real flock must fail while the exclusive holder is still in place.
      try { return acquire(); } finally { f.clock += options.timeout; }
    }
    f.clock = releasedAt; present = false; unlock(); unlock = undefined;
    return acquire();
  };
  try { f.clock = base + 800; await f.tick(); }
  finally { unlock?.(); delete f.flock; }
  assert.equal(faults, 0, "the interval must not refuse at the soft cutoff");
  f.clock = base + 1050;
  const proof = await f.finish();
  const subject = { schema: "native-browser-host-subject/v2", executionWindow: { startedAt: base, endedAt: f.clock },
    participants: [{ id, imageId, role: "application", window: { startedAt: base + 50, endedAt: terminalAt },
      terminal: { id, imageId, restartCount: 0, state, limits: { NanoCpus: 1e9, Memory: 2 ** 30, CpusetCpus: "" } } }] };
  assert.equal(proof.status, "verified");
  assert.equal(inspectBrowserParticipants(subject, proof), true, "post-removal absence must not be backdated into the running window");
  const absent = proof.samples.at(-2);
  assert.equal(absent.at, releasedAt); assert.deepEqual(absent.docker.inventory, []);
  absent.at = base + 800;
  assert.equal(inspectBrowserParticipants(subject, proof), false, "the reader still refuses absence before the terminal receipt");
  assert.equal(faults, 0);
});

test("a Browser sample waits past 200 ms within its budget and stamps the actual capture", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  const previous = f.samples().at(-1).at, listedAt = [];
  f.docker = () => { listedAt.push(f.clock); return ""; };
  let unlock = lockBrowserDocker(gate, true);
  try {
    f.clock += 100;
    f.override = () => {
      assert.equal(probe(gate), 75, "the cgroup census must already hold the shared gate");
      f.clock += 25; f.override = () => {};
    };
    f.flock = (args, options, acquire) => {
      const wait = 350;
      assert.equal(probe(gate, "-s"), 75);
      assert.deepEqual(args, ["-s", "-E", "75", "-w", "0.9", "0"]);
      assert.equal(options.timeout, 900);
      assert.ok(wait < options.timeout);
      f.clock += wait; unlock(); unlock = undefined;
      return acquire();
    };
    await f.tick();
  } finally { unlock?.(); delete f.flock; }
  assert.deepEqual(listedAt, [previous + 475]);
  assert.equal(f.samples().at(-1).at, previous + 475);
  assert.equal(faults, 0);
  const following = f.clock + 50;
  f.clock = following; await f.tick();
  assert.equal(f.samples().at(-1).at, following);
  assert.equal((await f.finish()).status, "verified");
  assert.equal(faults, 0);
});

for (const group of [true, "live-delivery", "recoverable-live"]) test(`${group === true ? "Browser" : group}: contention exhausts the gate budget; a fresh terminal capture proves drain but keeps the gap`, linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0;
  const f = await fixture(t, [], group, () => { faults++; }, 0, false, null, gate);
  const previous = f.samples().at(-1).at;
  f.docker = () => { lists++; return ""; };
  const unlock = lockBrowserDocker(gate, true);
  let attempt;
  f.flock = (args, options, acquire) => {
    attempt = [args, options.timeout];
    try { return acquire(); } finally { f.clock += options.timeout; }
  };
  try { f.clock += 650; await f.tick(); }
  finally { unlock(); delete f.flock; }
  const budget = group === true ? 350 : 250;
  assert.deepEqual(attempt, [["-s", "-E", "75", "-w", String(budget / 1000), "0"], budget]);
  const faultAt = previous + 650 + budget;
  assert.equal(f.clock, faultAt);
  assert.equal(lists, 0); assert.equal(faults, 1);
  f.clock += 200; // Command close is outside the old periodic continuity window.
  f.flock = (args, options, acquire) => {
    assert.deepEqual(args, ["-s", "-E", "75", "-w", "1", "0"]);
    assert.equal(options.timeout, 1000);
    return acquire();
  };
  const proof = await f.finish();
  delete f.flock;
  assert.equal(lists, 1);
  assert.equal(f.samples().at(-1).at, faultAt + 200);
  assert.equal(f.terminal.empty, true); assert.equal(f.terminal.terminal, true);
  assert.equal(f.removed, true);
  assert.equal(proof.status, "blocked");
  assert.equal(proof.cleanupComplete, false);
  assert.equal(proof.checks.empty, true); assert.equal(proof.checks.terminal, true);
  assert.equal(proof.checks.accounting, false); assert.equal(proof.checks.observer, false);
  assert.equal(faults, 1);
  assert.equal(f.terminal.observerError, "host-observation-gap");
  assert.equal(f.terminal.observerFailures.count, 1);
  assert.deepEqual(f.terminal.observerFailures.first, {
    phase: "interval", operation: "docker-gate", code: "deadline-lock-wait", at: faultAt, samples: 2, lastSampleAt: previous,
  });
});

for (const mode of ["healthy", "late", "contended", "exhausted"]) {
  test(`Browser terminal gate: ${mode}`, linux, async (t) => {
    const { gate } = anchor(t), stop = new AbortController();
    let faults = 0, lists = 0, settled = 0;
    const f = await fixture(t, [], true, () => { faults++; stop.abort(); }, 0, false, null, gate, stop.signal);
    f.clock += 100; await f.tick();
    const previous = f.samples().at(-1).at;
    const healthy = mode === "healthy", contended = mode === "contended", exhausted = mode === "exhausted";
    f.clock += healthy ? 100 : contended ? 650 : 1001; // No interval fires before finish.
    const attempts = [];
    let unlock = (contended || exhausted) ? lockBrowserDocker(gate, true) : undefined;
    f.docker = () => { lists++; return ""; };
    f.flock = (args, options, acquire) => {
      attempts.push([args, options.timeout]);
      try { return acquire(); }
      finally {
        if (unlock) f.clock += options.timeout;
        if (contended && unlock) { unlock(); unlock = undefined; }
      }
    };
    let proof;
    try { proof = await f.finish(true, () => { settled++; }); }
    finally { unlock?.(); delete f.flock; }
    const attempt = (ms) => [["-s", "-E", "75", "-w", String(ms / 1000), "0"], ms];
    assert.deepEqual(attempts, healthy ? [attempt(800)] : contended ? [attempt(250), attempt(1000)] : [attempt(1000)]);
    assert.equal(lists, exhausted ? 0 : 1);
    assert.equal(f.terminal.empty, !exhausted); assert.equal(f.terminal.terminal, !exhausted);
    assert.equal(Boolean(f.removed), !exhausted); assert.equal(settled, exhausted ? 0 : 1);
    assert.equal(f.terminal.command.success, true);
    assert.equal(faults, 0); assert.equal(stop.signal.aborted, false);
    assert.equal(proof.status, healthy ? "verified" : "blocked");
    if (healthy) {
      assert.equal(f.terminal.observerFailures.count, 0);
      assert.deepEqual(f.terminal.terminalClock, { bootId: "boot", uptime: "10.20 0.00\n",
        ticksPerSecond: 100, monoNs: "10200000000" });
      assert.deepEqual(proof.terminalClock, f.terminal.terminalClock);
      return;
    }
    assert.equal(f.terminal.observerError, "host-observation-gap");
    assert.equal(f.terminal.observerFailures.count, exhausted ? 2 : 1);
    assert.deepEqual(f.terminal.observerFailures.first, {
      phase: "finish", operation: "docker-gate", code: "deadline-lock-wait", at: previous + (contended ? 900 : 1001),
      samples: 3, lastSampleAt: previous,
    });
    if (exhausted) assert.equal(f.terminal.observerFailures.last.at, previous + 2001);
    assert.equal(f.samples().at(-1).at, exhausted ? previous : f.clock);
    assert.equal(Object.hasOwn(f.terminal, "terminalClock"), false);
    assert.equal(proof.checks.observer, false);
    assert.equal(proof.checks.terminal, !exhausted); assert.equal(proof.checks.empty, !exhausted);
    assert.equal(proof.checks.accounting, mode !== "late");
    assert.equal(proof.cleanupComplete, false);
    assert.deepEqual(composeHostProof({}, {}, proof), { resources: "blocked", cleanupComplete: false,
      blockers: ["actual-host-subject-proof-incomplete"] });
  });
}

test("Browser terminal gate: an independent abort still fences drain publication", linux, async (t) => {
  const { gate } = anchor(t), stop = new AbortController();
  let faults = 0, settled = 0;
  const f = await fixture(t, [], true, () => { faults++; stop.abort(); }, 0, false, null, gate, stop.signal);
  f.clock += 100; await f.tick();
  f.clock += 1001;
  f.docker = () => { stop.abort(); return ""; };
  await assert.rejects(f.finish(true, () => { settled++; }), /host observation cancelled during storage drain/);
  assert.equal(faults, 0); assert.equal(stop.signal.aborted, true);
  assert.equal(f.hasTerminal(), false); assert.equal(f.removed, undefined); assert.equal(settled, 0);
});

test("a free Browser interval gate at 950 ms gets only the remaining 50 ms", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  const previous = f.samples().at(-1).at;
  f.docker = () => { lists++; return ""; };
  f.flock = (args, options, acquire) => {
    assert.deepEqual(args, ["-s", "-E", "75", "-w", "0.05", "0"]);
    assert.equal(options.timeout, 50);
    // Let the fake clock drive the budget, independent of host scheduling.
    options.timeout = 1000;
    return acquire();
  };
  f.clock += 950; await f.tick();
  delete f.flock;
  assert.equal(lists, 1); assert.equal(faults, 0);
  assert.equal(f.samples().at(-1).at, previous + 950);
  assert.equal((await f.finish()).status, "verified");
});

test("an expired gate budget cannot be renewed by moving the wall clock backwards", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0, attempts = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.clock += 100; await f.tick();
  f.docker = () => { lists++; return ""; };
  f.flock = (_args, _options, acquire) => { attempts++; return acquire(); };
  f.clock += 1000; f.wallOffset = -900;
  await f.tick();
  assert.equal(attempts, 0);
  assert.equal(lists, 0);
  assert.equal(faults, 1);
  assert.notEqual((await f.finish()).status, "verified");
  assert.equal(f.terminal.observerFailures.first.operation, "docker-gate");
});

test("cgroup capture cannot spend past the deadline after acquiring a free gate", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.clock += 100; await f.tick();
  const previous = f.samples().at(-1).at;
  f.docker = () => { lists++; return ""; };
  f.flock = (args, options, acquire) => {
    assert.equal(args.includes("-w"), true); assert.equal(options.timeout, 50);
    options.timeout = 1000; // The fake clock drives the budget, not host scheduling.
    return acquire();
  };
  f.override = () => { f.clock += 51; f.override = () => {}; };
  f.clock += 950; await f.tick();
  delete f.flock;
  assert.equal(lists, 0); assert.equal(faults, 1); assert.equal(probe(gate), 0);
  assert.equal(f.samples().at(-1).at, previous);
  const proof = await f.finish();
  assert.equal(proof.status, "blocked"); assert.equal(proof.checks.empty, true);
  assert.equal(f.terminal.observerFailures.first.operation, "snapshot");
});

for (const phase of ["interval", "finish"]) {
  test(`Browser ${phase} discards a Docker census that finishes after the sample deadline`, linux, async (t) => {
    const { gate } = anchor(t);
    let faults = 0, settled = 0;
    const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
    f.clock += 100; await f.tick();
    const previous = f.samples().at(-1).at;
    const commands = [];
    let unlock;
    if (phase === "interval") {
      unlock = lockBrowserDocker(gate, true);
      f.flock = (_args, options, acquire) => {
        assert.equal(options.timeout, 900);
        assert.equal(probe(gate, "-s"), 75);
        f.clock = previous + 906; unlock(); unlock = undefined;
        return acquire();
      };
    }
    f.docker = (argv, options) => {
      const command = argv[3]; commands.push([command, options?.timeout]);
      if (commands.length === 1) {
        assert.equal(command, "ls");
        if (phase === "finish") { f.clock += 950; return ""; }
        f.clock += 40; return id;
      }
      if (command === "inspect") {
        assert.equal(argv[4], id);
        f.clock += 55;
        return JSON.stringify([{ Id: id, Image: "sha256:" + "b".repeat(64), RestartCount: 0,
          State: { Status: "created", Pid: 0, Running: false } }]);
      }
      return ""; // Only the terminal drain can now observe the empty scope.
    };
    f.clock += 100;
    if (phase === "interval") {
      try { await f.tick(); }
      finally { unlock?.(); delete f.flock; }
    }
    const faultAt = previous + (phase === "interval" ? 1001 : 1050);
    const proof = await f.finish(true, () => { settled++; });

    assert.equal(proof.status, "blocked", "the early cgroup timestamp cannot qualify a late census");
    assert.equal(proof.cleanupComplete, false);
    assert.equal(proof.checks.terminal, true); assert.equal(proof.checks.empty, true);
    assert.equal(proof.checks.observer, false);
    assert.equal(f.terminal.observerFailures.count, 1);
    assert.deepEqual(f.terminal.observerFailures.first, { phase, operation: "docker-inventory", code: phase === "interval" ? "deadline-inspect" : "deadline-list",
      at: faultAt, samples: 3, lastSampleAt: previous });
    assert.deepEqual(f.samples().slice(-2).map(({ at }) => at), [previous, faultAt]);
    assert.deepEqual(f.samples().at(-1).docker, { inventory: [], participants: [], gaps: [] });
    assert.equal(f.removed, true); assert.equal(settled, 1);
    assert.equal(faults, phase === "interval" ? 1 : 0);
    assert.equal(Object.hasOwn(f.terminal, "terminalClock"), false);
    assert.deepEqual(commands, phase === "interval" ? [["ls", 94], ["inspect", 54], ["ls", 1000]]
      : [["ls", 900], ["ls", 1000]]);
  });
}

for (const mode of ["success", "churn", "at-deadline", "exhausted", "malformed", "unbound", "abort", "cancelled", "forced"]) {
  test(`Browser final cgroup capture: ${mode}`, linux, async (t) => {
    const gate = mode === "unbound" ? undefined : anchor(t).gate;
    const stop = new AbortController();
    const acceptedCancellation = mode === "cancelled" || mode === "forced";
    const command = acceptedCancellation ? { terminal: true, code: null, signal: mode === "forced" ? "SIGKILL" : "SIGTERM",
      cancelled: mode === "cancelled", forced: mode === "forced", success: false, error: null } : undefined;
    let faults = 0, settled = 0, reads = 0;
    const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate, stop.signal);
    f.clock += 100; await f.tick();
    const previous = f.samples().at(-1).at, budgets = [];
    f.flock = (_args, options, acquire) => { budgets.push(options.timeout); return acquire(); };
    let lists = 0;
    f.docker = () => { lists++; return ""; };
    f.clock += 100;
    const beforeCapture = () => { f.override = (path) => {
      if (path !== `/sys/fs/cgroup${f.scope}/cgroup.procs`) return;
      reads++;
      if (reads === 1 && mode === "malformed") return "invalid\n";
      if (reads === 2 || (mode === "exhausted" && reads === 4)) {
        f.clock += reads === 4 ? 1001 : mode === "at-deadline" ? 900 : 901;
        if (mode === "abort" || acceptedCancellation) stop.abort();
        // Opening census and real scope stay empty; only the bookend races.
        return mode === "success" ? "" : "5000\n";
      }
    }; };
    const finished = f.finish(true, () => { settled++; }, { beforeCapture, command });
    if (mode === "abort") {
      await assert.rejects(finished, /host observation cancelled during storage drain/);
      assert.equal(f.hasTerminal(), false); assert.equal(f.removed, undefined);
      assert.deepEqual(budgets, [800]); assert.equal(reads, 2); assert.equal(lists, 0);
      assert.equal(faults, 0); assert.equal(settled, 0);
      return;
    }
    const proof = await finished;
    const drained = acceptedCancellation || ["success", "churn", "at-deadline"].includes(mode);
    const second = drained || mode === "exhausted";
    assert.equal(proof.status, "blocked"); assert.equal(proof.cleanupComplete, false);
    assert.equal(proof.checks.observer, false);
    assert.equal(proof.checks.unforced, !acceptedCancellation);
    assert.deepEqual(f.terminal.observerFailures.first, { phase: "finish",
      operation: mode === "success" ? "snapshot" : mode === "malformed" ? "snapshot-membership" : "snapshot-membership-recheck",
      code: gate && mode !== "malformed" ? "deadline-post-capture" : "ERR_ASSERTION",
      at: previous + (mode === "malformed" ? 100 : mode === "at-deadline" ? 1000 : 1001), samples: 3, lastSampleAt: previous });
    assert.equal(f.terminal.observerFailures.count, mode === "exhausted" ? 2 : 1);
    if (mode === "exhausted") assert.equal(f.terminal.observerFailures.last.at, previous + 2002);
    assert.equal(f.samples().at(-1).at, drained ? f.clock : previous);
    assert.equal(proof.checks.terminal, drained); assert.equal(proof.checks.empty, drained);
    assert.equal(Boolean(f.removed), drained); assert.equal(settled, drained ? 1 : 0);
    assert.deepEqual(budgets, gate ? (second ? [800, 1000] : [800]) : []);
    assert.equal(reads, drained ? 5 : mode === "exhausted" ? 4 : mode === "malformed" ? 1 : 2);
    assert.equal(lists, drained ? 1 : 0); assert.equal(faults, 0);
    assert.equal(Object.hasOwn(f.terminal, "terminalClock"), false);
  });
}

for (const elapsed of [899, 901]) test(`Browser final malformed Docker inventory after ${elapsed} ms`, linux, async (t) => {
  const { gate } = anchor(t);
  const f = await fixture(t, [], true, undefined, 0, false, null, gate);
  f.clock += 100; await f.tick();
  const previous = f.samples().at(-1).at, budgets = [];
  f.clock += 100;
  f.docker = (_argv, { timeout }) => {
    budgets.push(timeout);
    if (budgets.length === 1) { f.clock += elapsed; return "MALFORMED_INVENTORY"; }
    return "";
  };
  const proof = await f.finish();
  const drained = elapsed === 901;
  assert.equal(proof.status, "blocked"); assert.equal(proof.checks.empty, drained);
  assert.equal(Boolean(f.removed), drained);
  assert.deepEqual(f.terminal.observerFailures.first, { phase: "finish", operation: "docker-inventory", code: drained ? "deadline-list" : "ERR_ASSERTION",
    at: previous + 100 + elapsed, samples: 3, lastSampleAt: previous });
  assert.deepEqual(budgets, drained ? [900, 1000] : [900]);
});

test("Browser finish does not renew a terminal drain that also misses its deadline", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, settled = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.clock += 100; await f.tick();
  const previous = f.samples().at(-1).at, commands = [];
  f.docker = (argv, options) => {
    const command = argv[3]; commands.push([command, options.timeout, options.killSignal]);
    if (commands.length === 1) return id;
    if (command === "inspect") {
      f.clock += options.timeout;
      throw Object.assign(new Error("PRIVATE_DOCKER_TIMEOUT"), { code: "ETIMEDOUT" });
    }
    f.clock += 1001;
    return "";
  };
  f.clock += 100;
  const proof = await f.finish(true, () => { settled++; });

  assert.deepEqual(commands, [["ls", 900, "SIGKILL"], ["inspect", 900, "SIGKILL"], ["ls", 1000, "SIGKILL"]]);
  assert.equal(f.samples().at(-1).at, previous);
  assert.equal(f.terminal.observerFailures.count, 2);
  assert.deepEqual(f.terminal.observerFailures.first, { phase: "finish", operation: "docker-inventory", code: "deadline-inspect",
    at: previous + 1000, samples: 3, lastSampleAt: previous });
  assert.equal(f.terminal.observerFailures.last.at, previous + 2001);
  assert.equal(proof.status, "blocked"); assert.equal(proof.cleanupComplete, false);
  assert.equal(proof.checks.terminal, false); assert.equal(proof.checks.empty, false);
  assert.equal(f.removed, undefined); assert.equal(settled, 0); assert.equal(faults, 0);
  assert.equal(Object.hasOwn(f.terminal, "terminalClock"), false);
});

test("a lock returned at the monotonic deadline is released without listing", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.clock += 100; await f.tick();
  f.docker = () => { lists++; return ""; };
  f.flock = (_args, options, acquire) => {
    assert.equal(options.timeout, 900);
    const result = acquire();
    f.clock += options.timeout;
    return result;
  };
  f.clock += 100; await f.tick();
  delete f.flock;
  assert.equal(probe(gate), 0);
  assert.equal(lists, 0);
  assert.equal(faults, 1);
  assert.notEqual((await f.finish()).status, "verified");
  assert.equal(f.terminal.observerFailures.first.operation, "docker-gate");
});

test("a non-contention flock failure refuses the Browser interval without retry", linux, async (t) => {
  const { gate } = anchor(t);
  let faults = 0, lists = 0, attempts = 0;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  const previous = f.samples().at(-1).at;
  f.docker = () => { lists++; return ""; };
  const statuses = [];
  f.flock = (args, _options, acquire) => {
    attempts++;
    args[0] = "--invalid-option"; // Real flock fails for a reason other than contention.
    try { return acquire(); }
    catch (error) { statuses.push(error.status); throw error; }
  };
  f.clock += 100;
  try { await f.tick(); }
  finally { delete f.flock; }
  assert.equal(attempts, 1);
  assert.equal(statuses.length, 1);
  assert.ok(Number.isInteger(statuses[0]) && statuses[0] !== 0 && statuses[0] !== 75);
  assert.equal(faults, 1); assert.equal(lists, 0); assert.equal(probe(gate), 0);
  assert.equal(f.samples().at(-1).at, previous);
  const proof = await f.finish();
  assert.equal(proof.status, "blocked"); assert.equal(proof.checks.empty, true);
  assert.deepEqual(f.terminal.observerFailures.first, {
    phase: "interval", operation: "docker-gate", code: "unknown", at: previous + 100, samples: 2, lastSampleAt: previous,
  });
});

test("the isolated bootstrap passes the pinned descriptor to the runner without changing stdin", linux, async (t) => {
  const { gate, path } = anchor(t), entry = join(path, "..", "entry.mjs");
  const source = new URL("./host-lifetime.mjs", import.meta.url).href;
  writeFileSync(entry, `
    import assert from "node:assert/strict";
    import { spawnSync } from "node:child_process";
    import { readFileSync, writeSync } from "node:fs";
    import { lockBrowserDocker } from ${JSON.stringify(source)};
    assert.equal(readFileSync(0, "utf8"), "");
    const gate = { fd: ${browserDockerGateChildFd}, identity: process.env[${JSON.stringify(browserDockerGateEnv)}] };
    assert.throws(() => writeSync(gate.fd, "must not reach the command log"), { code: "EBADF" });
    assert.throws(() => lockBrowserDocker(gate, false, performance.now() + 250), /acquisition timed out/);
    assert.equal(spawnSync("/usr/bin/readlink", ["/proc/self/fd/" + gate.fd]).status, 1, "ordinary children must not inherit the anchor");
    console.log("contended");
  `);
  const readOnly = reopenBrowserDockerGate(gate), unlock = lockBrowserDocker(gate, true);
  let output = "";
  try {
    const result = await supervise({ executable: "node", argv: [entry], shell: false }, {
      cwd: process.cwd(), env: { [browserDockerGateEnv]: gate.identity }, browserDockerFd: readOnly,
      log(bytes) { output += bytes; },
    }, { readyMs: 15000, runMs: 15000, stopMs: 2000, killMs: 1000 });
    assert.equal(result.success, true, `${JSON.stringify(result)}\n${output}`);
    assert.equal(output.trim(), "contended");
  } finally { unlock(); closeSync(readOnly); }
});

test("missing, substituted, writable-by-others and unlinked gate anchors refuse", linux, (t) => {
  const { gate, path, close } = anchor(t);
  const other = anchor(t);
  for (const invalid of [{ ...gate, fd: 0 }, { ...gate, fd: other.gate.fd }, { ...gate, identity: undefined }])
    assert.throws(() => lockBrowserDocker(invalid), { message: "Browser Docker gate anchor unavailable" });
  chmodSync(path, 0o622);
  assert.throws(() => lockBrowserDocker(gate), /anchor unavailable/);
  chmodSync(path, 0o600);
  const alias = path + ".alias"; linkSync(path, alias);
  assert.throws(() => lockBrowserDocker(gate), /anchor unavailable/);
  unlinkSync(alias); unlinkSync(path);
  assert.throws(() => lockBrowserDocker(gate), /anchor unavailable/);
  close();
  assert.throws(() => lockBrowserDocker(gate), /anchor unavailable/);
});

test("the runner refuses a malformed or nonisolated binding before native work", async (t) => {
  const old = process.env[browserDockerGateEnv];
  t.after(() => { if (old === undefined) delete process.env[browserDockerGateEnv]; else process.env[browserDockerGateEnv] = old; });
  process.env[browserDockerGateEnv] = "";
  await assert.rejects(run({ round: "w1", isolated: false }), /anchor unavailable/);
  await assert.rejects(run({ round: "w1", isolated: true }), /anchor unavailable/);
});

test("runner lock refusals never run or acknowledge rm, and keep ownership for cleanup", linux, async (t) => {
  const { gate } = anchor(t), calls = [], records = [];
  const owned = new OwnedDocker(task, null, true, gate);
  owned.containers.add(id); owned.record = (r) => records.push(r);
  let labels = { "agent.task": task, "agent.owner": "codex" };
  fakeDocker(t, (args) => {
    calls.push(args);
    assert.deepEqual(args, ["inspect", id]);
    return [JSON.stringify([{ Id: id, Config: { Labels: labels } }])];
  });
  const exec = childProcess.execFileSync;
  let error, attempted = 0, fd;
  t.mock.method(childProcess, "execFileSync", (file, args, options) => {
    if (file !== "/usr/bin/flock") return exec(file, args, options);
    attempted++;
    assert.deepEqual(args, ["-x", "-E", "75", "-w", "2", "0"]);
    assert.equal(options.timeout, 2250); assert.equal(options.killSignal, "SIGKILL");
    fd = options.stdio[0];
    throw Object.assign(new Error("PRIVATE_FLOCK_DIAGNOSTIC"), error);
  });
  syncBuiltinESMExports();
  await assert.rejects(owned.remove("foreign", true), /unowned container/);
  labels = { ...labels, "agent.task": "foreign" };
  await assert.rejects(owned.remove(id, true));
  assert.equal(attempted, 0);
  labels["agent.task"] = task;
  for (const [cause, message] of [[{ code: "ENOENT" }, "failed"], [{ status: 1 }, "failed"], [{ signal: "SIGKILL" }, "failed"],
    [{ code: "ETIMEDOUT" }, "timed out"], [{ status: 75 }, "timed out"]]) {
    error = cause;
    await assert.rejects(owned.remove(id, true), { message: `Browser Docker gate acquisition ${message}` });
    assert.equal(owned.containers.has(id), true);
    assert.throws(() => browserDockerGateIdentity(fd), /anchor unavailable/);
  }
  assert.equal(attempted, 5); assert.equal(calls.length, 6); assert.deepEqual(records, []);
});

test("a bound runner releases the gate but retains custody after an unsuccessful rm", linux, async (t) => {
  const { gate } = anchor(t), records = [], calls = [];
  const owned = new OwnedDocker(task, null, true, gate);
  owned.containers.add(id); owned.record = (event) => records.push(event);
  fakeDocker(t, (args) => {
    calls.push(args);
    if (args[0] === "inspect")
      return [JSON.stringify([{ Id: id, Config: { Labels: { "agent.task": task, "agent.owner": "codex" } } }])];
    assert.deepEqual(args, ["rm", "-f", "-v", id]); assert.equal(probe(gate, "-s"), 75);
    return ["", 1];
  });
  await assert.rejects(owned.remove(id, true), /Owned Docker removal not acknowledged/);
  assert.equal(owned.containers.has(id), true); assert.equal(probe(gate), 0);
  await assert.rejects(owned.remove(id, true), /Browser Docker teardown not acknowledged/);
  assert.equal(owned.containers.has(id), true); assert.equal(probe(gate), 0);
  assert.deepEqual(calls, [["inspect", id], ["rm", "-f", "-v", id]]);
  assert.deepEqual(records.map(({ code }) => code), [1]);
});

test("a refused removal gate leaves no duplicate terminal receipt after exact cleanup retry", linux, async (t) => {
  const { gate } = anchor(t), calls = [], cleanupFailures = [];
  const folder = mkdtempDisposableSync(join(tmpdir(), "browser-removal-ledger-"));
  t.after(() => folder.remove());
  const store = new EvidenceStore(folder.path), commit = "d".repeat(40), app = "nextjs";
  const { key, source } = definition("fullstack-browser").cases[0];
  const ledger = new ExecutionLedger(store, { task, commit, startedAt: Date.now(), monotonicStartedAt: evidenceEpochMs(), removalModes: true });
  const owned = new OwnedDocker(task, ledger, true, gate);
  const image = { Id: "sha256:" + "b".repeat(64), Config: { Entrypoint: ["node"], Cmd: ["server.mjs"] } };
  const info = { Id: id, Name: "/synthetic-source", Image: image.Id, RestartCount: 0, Mounts: [],
    Config: { ...image.Config, Env: [`MARKETPLACE_SOURCE=${source}`], Labels: { "agent.owner": "codex", "agent.task": task } },
    State: { Status: "created", Running: false, Paused: false, Restarting: false, OOMKilled: false,
      Dead: false, Pid: 0, ExitCode: 0, StartedAt: "", FinishedAt: "" },
    HostConfig: { NanoCpus: 1e9, CpuQuota: 0, CpuPeriod: 0, CpusetCpus: browserCpus.application,
      Memory: 1024 ** 3, MemorySwap: 2 * 1024 ** 3, ShmSize: 64 * 1024 ** 2, PidsLimit: null, NetworkMode: "bridge" } };
  let present = true;
  fakeDocker(t, (args) => {
    calls.push(args);
    if (args[0] === "create") return [id];
    if (args[0] === "start") return ["", 1];
    if (args[0] === "inspect") return [JSON.stringify([info])];
    if (args[1] === "inspect") { assert.deepEqual(args, ["image", "inspect", image.Id]); return [JSON.stringify([image])]; }
    if (args[0] === "rm") {
      assert.deepEqual(args, ["rm", "-f", "-v", id]);
      assert.equal(probe(gate, "-s"), 75); assert.equal(present, true);
      present = false; return [""];
    }
    assert.ok(args[0] === "ps" || ["network", "image", "volume"].includes(args[0]) && args[1] === "ls");
    return [args[0] === "ps" && present ? id : ""];
  });
  await assert.rejects(owned.start(task, [], image.Id, [], { role: "application", app, case: key }), /docker start: exit 1/);
  const unlock = lockBrowserDocker(gate, true);
  const exec = childProcess.execFileSync;
  const contender = t.mock.method(childProcess, "execFileSync", (file, args, options) =>
    exec(file, file === "/usr/bin/flock" ? ["-x", "-n", "-E", "75", "0"] : args, options));
  syncBuiltinESMExports();
  try { await owned.remove(id, true); } catch (e) { cleanupFailures.push(e.message); }
  finally { contender.mock.restore(); syncBuiltinESMExports(); unlock(); }
  assert.deepEqual(cleanupFailures, ["Browser Docker gate acquisition timed out"]);
  assert.equal(owned.containers.has(id), true);
  assert.equal(calls.some(([command]) => command === "rm"), false);
  cleanupFailures.push(...await owned.cleanup(undefined, true));
  assert.deepEqual(calls.filter(([command]) => command === "rm"), [["rm", "-f", "-v", id]]);
  assert.equal(owned.containers.has(id), false);

  const ref = ledger.finish({ endedAt: Date.now(), monotonicEndedAt: evidenceEpochMs() }); store.seal();
  const reader = openEvidence(folder.path);
  const execution = replayExecution(reader, ref, { isolated: true });
  const events = reader.json(ref).events;
  assert.equal(events.filter(({ phase }) => phase === "terminal").length, 1);
  const removals = events.filter(({ event }) => event === "remove");
  assert.equal(removals.length, 1);
  assert.deepEqual(execution.participants[0].removal, { mode: "forced", at: removals[0].at });
  const missingMode = structuredClone(reader.json(ref));
  delete missingMode.events.find(({ event }) => event === "remove").mode;
  assert.throws(() => replayExecution({ json: () => missingMode }, ref, { isolated: true }));
  assert.equal(execution.cleanupComplete, true); assert.deepEqual(execution.blocked, []);
  reader.finish();
  const cell = { case: key, outcome: "failed", qualificationPassed: false, evidence: null };
  const summary = { complete: true, code: { dirty: false }, failures: [], cleanupFailures,
    options: { apps: [app], cases: [key], build: false }, cells: { [app]: [cell] }, images: { [app]: { id: image.Id } } };
  const derived = replayPrerequisite(cell, app, summary, execution, new Set());
  const [disposition] = nativeAttemptCells([{ app, case: key, outcome: cell.outcome, derived, blocked: execution.blocked }], summary);
  assert.equal(disposition.disposition, "observed-prerequisite-failure");
  assert.equal(disposition.qualificationPassed, false);
  assert.equal(groupQualificationPassed(summary), false);
});

test("an unacknowledged Docker removal retains the exact ID at its own timeout and does not retry", linux, async (t) => {
  const { gate } = anchor(t), records = [], signals = [];
  const owned = new OwnedDocker(removalTask, null, true, gate);
  owned.containers.add(id); owned.record = (event) => records.push(event);
  // All preceding mock operations are instant on the teardown clock.
  const clock = t.mock.method(process.hrtime, "bigint", () => 1000000000n);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  process.connected = true;
  process.send = ({ id }) => process.emit("message", { type: "browser-teardown-slot-ack", id, ok: true });
  t.after(() => { delete process.connected; delete process.send; });
  const { promise: entered, resolve: enter } = Promise.withResolvers();
  fakeDocker(t, (args, child) => {
    if (args[0] === "inspect") return [JSON.stringify([removalInfo])];
    assert.deepEqual(args, ["rm", "-v", id]);
    assert.equal(probe(gate), 0);
    child.kill = (signal) => { signals.push(signal); return true; };
    enter(child);
  });
  let failure;
  const rejected = owned.remove(id).catch((error) => { failure = error; });
  const child = await entered;
  try {
    t.mock.timers.tick(29999);
    assert.deepEqual(signals, []);
    t.mock.timers.tick(1);
    assert.deepEqual(signals, ["SIGKILL"]);
    assert.equal(probe(gate), 0);
    child.emit("exit", null, "SIGKILL");
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(failure?.message, "Browser Docker teardown not acknowledged");
    assert.equal(owned.containers.has(id), true);
    assert.deepEqual(records, []);
    await assert.rejects(owned.remove(id, true), { message: failure.message });
    assert.deepEqual(await owned.cleanup(), [failure.message]);
  } finally {
    child.stdout.end(); child.stderr.end(); child.emit("close", null, "SIGKILL");
    await rejected;
    await new Promise((resolve) => setImmediate(resolve));
  }
  assert.equal(probe(gate, "-s"), 0);
  assert.deepEqual(records, []);
  assert.equal(owned.containers.has(id), true);
  await assert.rejects(owned.remove(id, true), { message: failure.message });

  t.mock.timers.reset();
  clock.mock.restore();
  delete process.connected; delete process.send;
  let faults = 0, present = true;
  const f = await fixture(t, [], true, () => { faults++; }, 0, false, null, gate);
  f.docker = (args) => {
    if (args[3] === "ls") {
      if (!present) return "";
      present = false; // The daemon finishes the remove after CLI close, just after list.
      return id;
    }
    assert.deepEqual(args.slice(3), ["inspect", id]);
    throw Object.assign(new Error("PRIVATE_LATE_DAEMON_DIAGNOSTIC"), { status: 1 });
  };
  f.clock += 100; await f.tick();
  assert.deepEqual(f.samples().at(-1).docker.gaps, [id]);
  const proof = await f.finish();
  assert.equal(faults, 1);
  assert.deepEqual(f.terminal.firstDockerGap, { stage: "inspect-open", code: "unknown" });
  assert.equal(inspectBrowserParticipants({ schema: "native-browser-host-subject/v2", participants: [{ id }] }, proof), false);
});
