import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { posix } from "node:path";
import { observeLoadLimits, verifyLoadLimits } from "../../catalog/cgroup.mjs";
import { processStat } from "../isolated/host-observation.mjs";
import { cpuRanges } from "../isolated/native-roles.mjs";

const idPattern = /^[a-f0-9]{64}$/;
const imagePattern = /^sha256:[a-f0-9]{64}$/;
const widths = [1, 2, 4, 8];
const cgroupRoot = "/sys/fs/cgroup";
const sampleMs = 2000;
const { join } = posix;

function expectedTopology({ id, image, vcpus, cpuset, memory, workers }) {
  assert.match(id, idPattern, "exact container ID required");
  assert.match(image, imagePattern, "exact expected image ID required");
  assert.ok(widths.includes(vcpus), "expected 1, 2, 4, or 8 vCPUs");
  assert.ok(typeof cpuset === "string" && cpuset.length <= 128, "expected CPU set required");
  const ranges = cpuRanges(cpuset);
  assert.ok(ranges.at(-1)[1] < 4096 && ranges.reduce((n, [a, b]) => n + b - a + 1, 0) === vcpus,
    "CPU set width must match the vCPU budget");
  assert.ok(Number.isSafeInteger(memory) && memory > 0, "expected aggregate memory bytes required");
  assert.ok(workers === 0 || workers === vcpus, "expected one process or one primary with a worker per vCPU");
}

function ids(values) {
  assert.ok(values.length > 0 && values.length <= 1024, "process or thread census outside its bounds");
  const result = values.map(value => {
    assert.match(value, /^[1-9]\d{0,9}$/, "invalid process or thread ID");
    return Number(value);
  });
  assert.equal(new Set(result).size, result.length, "duplicate process or thread ID");
  return result.sort((a, b) => a - b);
}

function field(status, key) {
  const entries = status.split("\n").filter(line => line.startsWith(`${key}:`));
  assert.equal(entries.length, 1, `missing or ambiguous ${key} in thread status`);
  return entries[0].slice(key.length + 1).trim();
}

function inspect(id, timeout = 10_000) {
  const format = '[{{json .Id}},{{json .Image}},{{json .RestartCount}},{{json .State.Pid}},{{json .State.Running}},{{json .State.StartedAt}},{{json .State.Paused}},{{json .State.Restarting}}]';
  return JSON.parse(execFileSync("docker", ["container", "inspect", "--format", format, id], {
    encoding: "utf8", timeout, maxBuffer: 4096, stdio: ["ignore", "pipe", "ignore"],
  }));
}

function requireUnfrozen(events) {
  assert.ok(typeof events === "string" && events.length <= 1024 && /^frozen 0$/m.test(events)
    && [...events.matchAll(/^frozen(?:\s|$)/gm)].length === 1, "app cgroup not observed unfrozen");
}

function live(stat, id) {
  return stat?.pid === id && !/[TtXxZ]/.test(stat.state);
}

// Untimed Linux control on the Docker host itself, not a replay or qualification verdict.
// The target is an already-running container. This probe never starts, stops or changes it.
export function observeTopology(expected, io = { inspect, read: p => readFileSync(p, "utf8"), list: readdirSync, observeCpu: observeLoadLimits }) {
  expectedTopology(expected);
  const { id, image, vcpus, cpuset, memory, workers } = expected;
  const allowed = cpuRanges(cpuset);
  const opening = io.inspect(id);
  const [container, imageId, restarts, pid, running, startedAt, paused, restarting] = opening;
  assert.ok(container === id && imageId === image && running === true && paused === false && restarting === false
    && restarts === 0 && Number.isSafeInteger(pid) && pid > 0
    && typeof startedAt === "string" && Number.isFinite(Date.parse(startedAt)),
    "live container identity differs from the expected image or attempt");
  const start = Date.now(), deadline = performance.now() + sampleMs;
  const observeCpu = () => {
    assert.ok(performance.now() < deadline, "multicore topology sample expired");
    const raw = io.observeCpu(id, pid);
    verifyLoadLimits(raw, id, { start, end: Date.now() + 1, quota: vcpus, cpuset, pid });
    requireUnfrozen(raw.eventsBefore);
    requireUnfrozen(raw.eventsAfter);
    return raw;
  };
  const cpu = observeCpu();
  const scope = join(cgroupRoot, cpu.path);
  const member = `0::${cpu.path}\n`;
  const capture = () => {
    assert.ok(performance.now() < deadline, "multicore topology sample expired");
    assert.equal(io.read(join(scope, "memory.max")).trim(), String(memory), "app hard memory limit differs");
    for (const { path } of cpu.quotas.slice(1, -1)) {
      assert.equal(io.read(join(cgroupRoot, path, "memory.max")).trim(), "max", "a parent cgroup applies a shared hard memory limit");
    }
    assert.ok(!io.list(scope, { withFileTypes: true }).some(entry => entry.isDirectory()), "nested app cgroups are not supported");
    const pids = ids(io.read(join(scope, "cgroup.procs")).trim().split(/\s+/));
    assert.equal(pids.length, workers + 1, "app process count differs from the expected topology");
    assert.ok(pids.includes(pid), "Docker primary missing from the app cgroup");
    const processes = pids.map(processId => {
      const proc = `/proc/${processId}`;
      const process = processStat(io.read(`${proc}/stat`));
      assert.ok(live(process, processId), "app process disappeared or is not live");
      assert.ok(processId === pid || process.parentPid === pid, "unexpected worker parent");
      assert.equal(io.read(`${proc}/cgroup`), member, "app process left its cgroup");
      const threads = ids(io.list(`${proc}/task`)).map(tid => {
        assert.ok(performance.now() < deadline, "multicore topology sample expired");
        const at = `${proc}/task/${tid}`, stat = processStat(io.read(`${at}/stat`)), status = io.read(`${at}/status`);
        assert.ok(live(stat, tid), "app thread disappeared or is not live");
        assert.equal(field(status, "Tgid"), String(processId), "thread does not belong to its process");
        assert.equal(io.read(`${at}/cgroup`), member, "app thread left its cgroup");
        assert.deepEqual(cpuRanges(field(status, "Cpus_allowed_list")), allowed, "thread affinity differs");
        return { tid, startTicks: stat.startTicks };
      });
      assert.ok(threads.some(thread => thread.tid === processId && thread.startTicks === process.startTicks), "main thread identity differs");
      return { pid: processId, startTicks: process.startTicks, comm: process.comm, threads };
    });
    const groupThreads = ids(io.read(join(scope, "cgroup.threads")).trim().split(/\s+/));
    assert.deepEqual(groupThreads, ids(processes.flatMap(p => p.threads.map(t => String(t.tid)))), "unaccounted thread in the app cgroup");
    requireUnfrozen(io.read(join(scope, "cgroup.events")));
    return processes;
  };
  const processes = capture();
  const closing = observeCpu();
  assert.equal(closing.path, cpu.path, "app cgroup changed during the sample");
  const remaining = Math.floor(deadline - performance.now());
  assert.ok(remaining > 0, "multicore topology sample expired");
  assert.deepEqual(io.inspect(id, remaining), opening, "container attempt changed during the sample");
  assert.deepEqual(capture(), processes, "app topology changed during the sample");
  assert.ok(performance.now() < deadline, "multicore topology sample expired");
  return { id, image, startedAt, vcpus, cpuset, memory, primary: pid, processes };
}

if (import.meta.main) {
  try {
    const args = process.argv.slice(2);
    assert.ok(process.platform === "linux" && args.length === 6,
      "use on the Linux Docker host: node topology.mjs <container-id> <image-id> <vcpus> <cpu-list> <memory-bytes> <worker-processes>");
    const [id, image, vcpus, cpuset, memory, workers] = args;
    for (const value of [vcpus, memory, workers]) assert.match(value, /^(0|[1-9]\d*)$/, "expected decimal integers");
    console.log(JSON.stringify(observeTopology({ id, image, vcpus: Number(vcpus), cpuset, memory: Number(memory), workers: Number(workers) })));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
