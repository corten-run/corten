import assert from "node:assert/strict";
import { lstatSync, readFileSync, readdirSync } from "node:fs";
import { join, posix } from "node:path";
import { processIdentity } from "./native-process.mjs";

const root = "/sys/fs/cgroup";

export { processIdentity };

export function processRole(cmdline, executablePath) {
  const argv = cmdline.split("\0");
  const role = argv.find((arg) => /^--type=(renderer|utility|zygote|gpu-process)$/.test(arg));
  if (role) return role;
  // Chromium's Linux zygote rewrites its child's argv as one space-joined
  // title beginning with the exact /proc/self/exe target (then NUL padding).
  // Recognize only the renderer switch in the first argument position.
  const title = argv[0];
  if (argv.length < 2 || argv.slice(1).some(Boolean) || !/ --type=renderer(?: |$)/.test(title)) return null;
  const path = executablePath();
  if (!posix.isAbsolute(path) || path.endsWith(" (deleted)") || !title.startsWith(path + " ")) return null;
  return /^--type=renderer(?: |$)/.test(title.slice(path.length + 1)) ? "--type=renderer" : null;
}

function groupPath(text) {
  const path = /^0::([^\n]+)\n?$/.exec(text)?.[1];
  assert.ok(path && posix.isAbsolute(path) && !path.split("/").includes("..")); return path;
}

function readGroup(path, keys) {
  const actual = join(root, path);
  assert.ok(!lstatSync(actual).isSymbolicLink());
  const files = Object.fromEntries(keys.map((key) => {
    try { return [key, readFileSync(join(actual, key), "utf8")]; }
    catch (error) { if (error.code === "ENOENT") return [key, null]; throw error; }
  }));
  return { path, files };
}

const cpusetField = "cpuset.cpus.effective";

const effectiveCpuSet = (path) => readGroup(path, [cpusetField]).files[cpusetField]?.trim();

export function requireNativeCommandCpuSet(cpuset) {
  assert.equal(process.platform, "linux", "isolated native work requires Linux cgroup v2");
  const path = groupPath(readFileSync("/proc/self/cgroup", "utf8"));
  assert.match(path, /\/corten-bench-groups-r[1-9]\d*-[a-f0-9]{16}\.service\/native-\d+-[a-f0-9]{16}$/,
    "isolated native work requires the delegated native command cgroup");
  assert.equal(effectiveCpuSet(path), cpuset, "native command effective cpuset differs");
}

export function requireNativeContainerCpuSet(info, cpuset) {
  const { Id: id, State: { Pid: pid, Running: running } } = info;
  assert.match(id, containerId); assert.ok(running && Number.isSafeInteger(pid) && pid > 0);
  const membership = `/proc/${pid}/cgroup`, cgroup = readFileSync(membership, "utf8"), path = groupPath(cgroup);
  participantGroup(path, id);
  assert.equal(effectiveCpuSet(path), cpuset, "native container effective cpuset differs");
  assert.equal(readFileSync(membership, "utf8"), cgroup, "native container left its cgroup");
}

export { requireNativeCommandCpuSet as requireBrowserCommandCpuSet, requireNativeContainerCpuSet as requireBrowserContainerCpuSet };

function scopeGroups(path, keys) {
  const groups = [];
  function walk(current) {
    groups.push(readGroup(current, keys));
    for (const entry of readdirSync(join(root, current), { withFileTypes: true })) {
      assert.ok(!entry.isSymbolicLink());
      if (entry.isDirectory()) walk(posix.join(current, entry.name));
    }
  }
  walk(path); return groups;
}

const containerId = /^[a-f0-9]{64}$/;

export function containerState(info) {
  assert.match(info.Id, containerId); assert.match(info.Image, /^sha256:[a-f0-9]{64}$/);
  return { id: info.Id, imageId: info.Image, restartCount: info.RestartCount,
    state: Object.fromEntries(["Status", "Pid", "Running", "Paused", "Restarting", "OOMKilled", "Dead", "ExitCode", "StartedAt", "FinishedAt"].map((k) => [k, info.State[k]])) };
}

function participantGroup(path, id) {
  assert.equal(posix.normalize(path), path);
  assert.ok(posix.isAbsolute(path) && !path.split("/").includes(".."));
  assert.ok([id, `docker-${id}.scope`].includes(posix.basename(path)), "Docker PID/cgroup namespace correspondence missing");
}

export function captureNativeCpuScope(info) {
  const { id, imageId, restartCount, state } = containerState(info);
  const { Pid, Running, StartedAt, FinishedAt } = state;
  assert.equal(restartCount, 0);
  if (!Running) {
    assert.equal(state.Status, "exited");
    return { id, imageId, startedAt: StartedAt, finishedAt: FinishedAt, atMs: Date.now() };
  }
  assert.ok(Number.isSafeInteger(Pid) && Pid > 0);
  const proc = "/proc/" + Pid;
  const startTicks = processIdentity(readFileSync(join(proc, "stat"), "utf8")).startTicks;
  const path = groupPath(readFileSync(join(proc, "cgroup"), "utf8"));
  participantGroup(path, id);
  const keys = ["cgroup.procs", cpusetField];
  const groups = scopeGroups(path, keys);
  assert.deepEqual(scopeGroups(path, keys), groups, "native CPU membership changed during the boundary sample");
  assert.equal(groupPath(readFileSync(join(proc, "cgroup"), "utf8")), path);
  assert.equal(processIdentity(readFileSync(join(proc, "stat"), "utf8")).startTicks, startTicks);
  return { id, imageId, startedAt: StartedAt, pid: Pid, startTicks, path, groups, atMs: Date.now() };
}
