import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { execFile, execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { EventEmitter, once } from "node:events";
import { closeSync, constants, fstatSync, lstatSync, mkdirSync, openSync, readFileSync, readdirSync, readlinkSync, renameSync, rmdirSync, statSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";
import { durable, readRegular, syncDirectory, tree } from "./evidence.mjs";
import { hostDurableWriter } from "./host-durable-writer.mjs";
import { hostTerminalClock, processIdentity, processRecordKey, terminalClockPolicy } from "./host-observation.mjs";
import { deploymentSha256 } from "../deployments.mjs";
import { ExecutableHelperUnsettled, executableIdentity, executableProofFailure, executableProofFailureMessage, executableReference, hashExecutableDescriptor, participantExecutables } from "./participant-executables.mjs";
import { browserContainers } from "../../fullstack-browser/contract.mjs";
import { commandCpuSet as boundCommandCpuSet, cpuRanges, cpuSetWithin, liveApplication, liveGroup, nativeControlPartition } from "./native-roles.mjs";
import { browserMonotonicMs, browserSealRefusal, publishBrowserTeardownSample, validBrowserSeal } from "./process.mjs";

const sha = (b) => createHash("sha256").update(b).digest("hex");
const serial = (v) => `${JSON.stringify(v)}\n`;
const fields = ["cgroup.procs", "cgroup.events", "cpu.stat", "cpu.max", "cpuset.cpus.effective", "memory.current", "memory.peak", "memory.max", "memory.events"];
const root = "/sys/fs/cgroup";
const sampleIntervalMs = 100, maximumSampleGapMs = 1000;
const browserTeardownReserveMs = 200, browserTeardownMarginMs = 50;
const browserStorageYieldMs = 50;
const browserDockerCaptureReserveMs = 50;
const observationOperations = new WeakMap();
const executableRecheckReasons = new WeakMap();
const executableSuccessors = new WeakMap();
const jsonExecutableMismatches = new WeakMap();
const inlineImages = new WeakMap();
const dockerExecutableOwners = new WeakMap();
const censusImage = (record) => record.executableRef ?? inlineImages.get(record);
function observing(operation, action) {
  try { return action(); }
  catch (error) {
    if (error && typeof error === "object" && !observationOperations.has(error)) observationOperations.set(error, operation);
    throw error;
  }
}
export { processIdentity, processRecordKey };
export { browserDockerGateEnv } from "./process.mjs";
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
function readGroup(path, keys = fields, directories, deadline) {
  const actual = join(root, path);
  const directory = lstatSync(actual);
  assert.ok(!directory.isSymbolicLink());
  directories?.push([actual, directory.dev, directory.ino]);
  const files = Object.fromEntries(keys.map((key) => {
    try { return [key, readFileSync(join(actual, key), "utf8")]; }
    catch (error) { if (error.code === "ENOENT") return [key, null]; throw error; }
  }));
  const current = files["memory.current"], peak = files["memory.peak"], count = /^\d+\n?$/;
  if (deadline !== undefined && typeof current === "string" && typeof peak === "string"
    && count.test(current) && count.test(peak) && BigInt(peak) < BigInt(current)) {
    // These kernel counters are not read atomically. Keep the original
    // current and allow only a fresh peak from the same directory.
    const checkDirectory = () => {
      // A late disappearance is not an opening scope miss.
      const observed = lstatSync(actual, { throwIfNoEntry: false });
      assert.ok(observed?.isDirectory() && !differentInode(directory, observed), "cgroup changed during memory peak read");
      assert.ok(performance.now() < deadline, "cgroup memory peak read exceeded the census deadline");
    };
    checkDirectory();
    const readback = readFileSync(join(actual, "memory.peak"), "utf8");
    checkDirectory();
    assert.ok(count.test(readback) && BigInt(readback) >= BigInt(current), "cgroup memory peak is invalid or below current");
    files["memory.peak"] = readback;
  }
  return { path, files };
}
const cpusetField = "cpuset.cpus.effective";
const effectiveCpuSet = (path) => readGroup(path, [cpusetField]).files[cpusetField]?.trim();

function scopeCpuSetMatches(groups, path, cpuset) {
  return groups?.find((g) => g.path === path)?.files[cpusetField]?.trim() === cpuset;
}

function participantCpuSetsWithin({ groups, processes }, root, cpuset) {
  // The root is checked exactly. Each process in a child has its own effective
  // set, which can be narrower but cannot include a CPU outside its role.
  const children = new Set(processes.map((p) => groupPath(p.cgroup)));
  children.delete(root);
  if (!children.size) return true;
  const effective = new Map(groups.map((g) => [g.path, g.files[cpusetField]]));
  return [...children].every((path) => {
    const actual = effective.get(path);
    return actual != null && cpuSetWithin(actual, cpuset);
  });
}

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
function parents(path, directories) {
  const values = [];
  for (;;) { values.push(readGroup(path, fields, directories)); if (path === "/") return values; path = posix.dirname(path); }
}
function effectiveControls(files) {
  const cpu = files["cpu.max"], cpus = files[cpusetField], memory = files["memory.max"];
  if (cpu !== null) assert.match(cpu, /^(max|[1-9]\d*) [1-9]\d*\n?$/);
  if (memory !== null) assert.match(memory, /^(max|0|[1-9]\d*)\n?$/);
  if (cpus !== null) cpuRanges(cpus);
  return cpu !== null && cpus !== null && memory !== null;
}
function executableLookup(at, executables) {
  const link = observing("executable-link", () => readlinkSync(`${at}/exe`));
  const inode = observing("executable-stat", () => statSync(`${at}/exe`));
  const { dev, ino, size, mtimeMs, ctimeMs } = inode;
  const key = `${link}:${dev}:${ino}:${size}:${mtimeMs}:${ctimeMs}`;
  let lookup = executables.get(key);
  if (!lookup) {
    const hash = observing("executable-hash", () => sha(readFileSync(`${at}/exe`)));
    lookup = { hash, link, dev, ino };
    executables.set(key, lookup);
  }
  return lookup;
}
function differentInode(opening, closing) {
  return opening.dev !== closing.dev || opening.ino !== closing.ino;
}
function executableMismatch(reason) {
  const error = new assert.AssertionError({ message: "executable differs between census bookends" });
  executableRecheckReasons.set(error, reason);
  return error;
}
function recheckExecutable(opening, closing) {
  if (opening.hash === closing.hash) return;
  // The same lookup key always returns the same digest. If file identity
  // and link agree, only the size/mtime/ctime part of the key can differ.
  throw executableMismatch(differentInode(opening, closing) ? "device-or-inode" : opening.link !== closing.link ? "link" : "metadata");
}
function openInlineExecutable(at, inline, fresh = false) {
  const path = `${at}/exe`, fd = observing("executable-capture", () => openSync(path, "r"));
  try {
    const identity = observing("executable-inline-coherence", () => executableIdentity(fd)), ref = executableReference(identity);
    const cached = fresh ? undefined : inline.attempt.get(ref) ?? inline.admitted.get(ref);
    const hash = cached ?? observing("executable-hash", () => hashExecutableDescriptor(fd, identity, inline.checkDeadline));
    const current = observing("executable-stat", () => statSync(path, { bigint: true }));
    observing("executable-inline-coherence", () => {
      assert.ok(current.isFile() && Object.keys(identity).every((key) => String(current[key]) === identity[key]),
        "executable no longer matches the opened descriptor");
    });
    inline.attempt.set(ref, hash);
    return { ref, hash, dev: identity.dev, ino: identity.ino, image: `${ref}:${hash}`,
      check() {
        observing("executable-inline-coherence", () => {
          assert.ok(executableReference(executableIdentity(fd)) === ref, "opened executable changed during census");
        });
      },
      checkHash() {
        if (cached === undefined) return; // This descriptor was already hashed at open.
        observing("executable-inline-coherence", () => {
          assert.ok(hashExecutableDescriptor(fd, identity, inline.checkDeadline) === hash, "opened executable digest changed");
        });
      },
      close() { closeSync(fd); },
    };
  } catch (error) {
    closeSync(fd);
    throw error;
  }
}
const openingScopeMisses = new WeakSet();
function scopeGroups(path, keys = fields, firstOpening = false, deadline) {
  const groups = [];
  function walk(current) {
    try { groups.push(observing("cgroup-read", () => readGroup(current, keys, undefined, deadline))); }
    catch (error) {
      if (firstOpening && current === path && error?.code === "ENOENT" && error.path === join(root, path))
        openingScopeMisses.add(error);
      throw error;
    }
    for (const entry of observing("cgroup-children", () => readdirSync(join(root, current), { withFileTypes: true }))) {
      observing("cgroup-child-type", () => assert.ok(!entry.isSymbolicLink()));
      if (entry.isDirectory()) walk(posix.join(current, entry.name));
    }
  }
  walk(path); return groups;
}
function membership(groups) {
  const seen = new Set();
  return groups.map((group) => [group.path, group.files["cgroup.procs"].trim().split("\n").filter(Boolean).map((pid) => {
    assert.match(pid, /^[1-9]\d*$/); assert.ok(!seen.has(pid)); seen.add(pid); return pid;
  }).sort()]).sort(([a], [b]) => a.localeCompare(b));
}
function sameProcess(record, identity, cgroup) {
  if (record.cgroup !== cgroup) return false;
  const observed = processIdentity(record.stat);
  return observed.pid === identity.pid && observed.startTicks === identity.startTicks;
}
// Field 4 follows the closing parenthesis of comm (which can itself contain ')').
function parentPid(stat) {
  const match = /^\d+ \(.*\) [A-Za-z] (\d+) /.exec(stat);
  assert.ok(match); return Number(match[1]);
}
function forkAnchor(previous, stat, closingStat, identity, cgroup, ref) {
  const ppid = parentPid(stat);
  if (ppid === identity.pid || parentPid(closingStat) !== ppid ||
    previous.some((p) => processIdentity(p.stat).pid === identity.pid)) return null;
  const parent = previous.find((p) => p.cgroup === cgroup && censusImage(p) === ref &&
    processIdentity(p.stat).pid === ppid);
  if (!parent) return null;
  const anchor = processIdentity(parent.stat);
  return BigInt(anchor.startTicks) <= BigInt(identity.startTicks) ? { identity: anchor, ref } : null;
}
function anchorSuccessor(error, previous, stat, closingStat, identity, cgroup, opening, closing, check) {
  const admitted = previous.some((p) => censusImage(p) === opening && sameProcess(p, identity, cgroup));
  const parent = admitted ? null : forkAnchor(previous, stat, closingStat, identity, cgroup, opening);
  if (admitted || parent) {
    check?.();
    executableSuccessors.set(error, { identity, cgroup, ref: closing, parent });
  }
}
function captureCensusProcess(pid, current, executables, pending, inline, previousProcesses, allowSuccessor, successor) {
  // A racing exit invalidates this entire census, never just this member.
  const at = `/proc/${pid}`, stat = observing("process-stat", () => readFileSync(`${at}/stat`, "utf8"));
  const identity = observing("process-identity", () => processIdentity(stat));
  const fresh = identity.pid === successor?.identity.pid || identity.pid === successor?.parent?.identity.pid;
  const openingInline = inline && openInlineExecutable(at, inline, fresh);
  try {
    const opening = pending ? null : openingInline ?? executableLookup(at, executables);
    const executable = pending ? observing("executable-capture", () => pending.capture(identity.pid)) : { executableSha256: opening.hash };
    const cgroup = observing("process-cgroup", () => readFileSync(`${at}/cgroup`, "utf8"));
    observing("process-membership", () => assert.equal(groupPath(cgroup), current));
    const type = observing("process-cmdline", () => processRole(readFileSync(`${at}/cmdline`).toString("utf8"), () => readlinkSync(`${at}/exe`)));
    const closingStat = observing("process-stat-recheck", () => readFileSync(`${at}/stat`, "utf8"));
    const rechecked = observing("process-stat-recheck", () => processIdentity(closingStat));
    if (successor?.parent && identity.pid === successor.identity.pid) observing("executable-recheck-successor", () => {
      assert.equal(parentPid(stat), successor.parent.identity.pid);
      assert.equal(parentPid(closingStat), successor.parent.identity.pid);
    });
    const recheckOperation = rechecked.pid !== identity.pid ? "process-pid-changed"
      : rechecked.startTicks !== identity.startTicks ? "process-start-changed" : "process-name-recheck";
    // Check the image before treating a name change as an ordinary name race.
    const censusRename = (openingInline || pending && previousProcesses) &&
      recheckOperation === "process-name-recheck" && rechecked.comm !== identity.comm;
    if (!censusRename) observing(recheckOperation, () => assert.deepEqual(rechecked, identity));
    if (pending) {
      try { observing(censusRename ? "executable-recheck-renamed" : "executable-recheck", () => pending.recheck(identity.pid, executable, observing)); }
      catch (error) {
        if (allowSuccessor && previousProcesses && observationOperations.get(error) === "executable-recheck-inode"
          && error.code === "ERR_ASSERTION" && error.expected === executable.executableIdentity && String(identity.pid) === pid)
          anchorSuccessor(error, previousProcesses, stat, closingStat, identity, cgroup, executable.executableRef,
            executableReference(error.actual), () => observing("executable-recheck-pin", () => pending.checkPinned(executable)));
        throw error;
      }
    } else if (openingInline) observing("executable-recheck", () => {
      const closing = openInlineExecutable(at, inline);
      try {
        openingInline.check();
        closing.check();
        if (closing.image === opening.image) return;
        const inodeChanged = differentInode(opening, closing), error = executableMismatch(inodeChanged ? "device-or-inode" : "metadata");
        const eligible = allowSuccessor && previousProcesses && !censusRename && inodeChanged && opening.hash !== closing.hash && String(identity.pid) === pid;
        if (eligible)
          anchorSuccessor(error, previousProcesses, stat, closingStat, identity, cgroup, opening.image, closing.image, () => {
            opening.checkHash();
            closing.checkHash();
            observing("executable-recheck-successor", () => {
              assert.ok(readFileSync(`${at}/cgroup`, "utf8") === cgroup, "executable successor cgroup changed");
              const currentStat = readFileSync(`${at}/stat`, "utf8");
              assert.ok(isDeepStrictEqual(processIdentity(currentStat), identity) && parentPid(currentStat) === parentPid(closingStat),
                "executable successor process changed");
            });
          });
        if (inodeChanged) jsonExecutableMismatches.set(error, { identity, cgroup,
          openingSha256: opening.hash, closingSha256: closing.hash,
          refusal: censusRename ? "name-changed" : opening.hash === closing.hash ? "same-bytes"
            : eligible ? "no-anchor" : "retry-unavailable" });
        throw error;
      } finally { closing.close(); }
    });
    else observing("executable-recheck", () => recheckExecutable(opening, executableLookup(at, executables)));
    if (censusRename) observing(recheckOperation, () => assert.deepEqual(rechecked, identity));
    const record = { stat, cgroup, ...executable, type }; // No environment or arbitrary arguments.
    if (openingInline) inlineImages.set(record, openingInline.image);
    return record;
  } finally { openingInline?.close(); }
}
function snapshotOnce(path, executables, pending, previousProcesses, allowSuccessor, successor, firstOpening, inline, deadline) {
  const groups = scopeGroups(path, fields, firstOpening, deadline), processes = [];
  const before = observing("snapshot-membership", () => membership(groups));
  for (const group of groups) {
    const current = group.path;
    for (const pid of group.files["cgroup.procs"].trim().split("\n").filter(Boolean)) {
      assert.match(pid, /^[1-9]\d*$/);
      processes.push(captureCensusProcess(pid, current, executables, pending, inline, previousProcesses, allowSuccessor, successor));
    }
  }
  const after = observing("snapshot-membership", () => membership(scopeGroups(path, ["cgroup.procs"])));
  observing("snapshot-membership-recheck", () => assert.deepEqual(after, before));
  return { at: Date.now(), groups, processes };
}
const retryPause = new Int32Array(new SharedArrayBuffer(4));
const processReads = new Set(["process-stat", "executable-link", "executable-stat", "executable-hash", "executable-capture",
  "process-cgroup", "process-cmdline", "process-stat-recheck", "executable-recheck"]);
const retriedEmptyCensuses = new WeakSet();
function snapshot(path, executables, pending, lastSampleAt = null, timing, previousProcesses, inline, gateDeadline = Infinity) {
  // Spend only the time left in the existing continuity window. A monotonic
  // deadline also bounds retries when the wall clock moves backwards.
  const remaining = lastSampleAt === null ? maximumSampleGapMs : maximumSampleGapMs - (Date.now() - lastSampleAt);
  const started = performance.now(), deadline = Math.min(gateDeadline, started + Math.max(0, Math.min(maximumSampleGapMs, remaining)));
  let race, successor, attempts = 0;
  for (;;) {
    if (gateDeadline !== Infinity) checkBrowserSampleDeadline(gateDeadline);
    const inlineRetry = inline && successor;
    if (inlineRetry) {
      const now = performance.now();
      if (now >= deadline) {
        Object.assign(timing, { censusMs: Math.round(now - started), attempts, retryDeadline: true });
        throw race;
      }
    }
    inline?.attempt.clear(); // Nothing from a refused census can seed its successor's lookup.
    attempts++;
    try {
      const attempt = () => {
        const observed = snapshotOnce(path, executables, pending, previousProcesses, timing && !successor, successor, attempts === 1,
          inlineRetry ? { ...inline, checkDeadline() { if (performance.now() >= deadline) throw race; } } : inline, deadline);
        if (successor) observing("executable-recheck-successor", () => {
          assert.ok(observed.processes.some((p) => censusImage(p) === successor.ref && sameProcess(p, successor.identity, successor.cgroup)));
          if (successor.parent) assert.ok(observed.processes.some((p) =>
            censusImage(p) === successor.parent.ref && sameProcess(p, successor.parent.identity, successor.cgroup)));
        });
        if (race && performance.now() > deadline) throw race;
        if (race && observed.processes.length === 0) retriedEmptyCensuses.add(observed);
        return observed;
      };
      return pending ? pending.transaction(attempt) : attempt();
    } catch (error) {
      const operation = observationOperations.get(error);
      const changed = error.code === "ERR_ASSERTION" && ["process-name-recheck", "snapshot-membership-recheck"].includes(operation);
      // ENOENT alone is not proof of exit. Only process reads are candidates;
      // success still requires a fresh, complete census and every bookend.
      const missing = ["ENOENT", "ESRCH"].includes(error.code) && processReads.has(operation);
      const ended = performance.now(), left = deadline - ended;
      const next = executableSuccessors.get(error);
      if (successor || (!changed && !missing && !next) || left <= 0) {
        if (timing) {
          Object.assign(timing, { censusMs: Math.round(ended - started), attempts });
          if (inline && (inlineRetry || next) && left <= 0) timing.retryDeadline = true;
        }
        throw inlineRetry && left <= 0 ? race : error;
      }
      race = error; successor = next;
      Atomics.wait(retryPause, 0, 0, Math.min(1, left));
    }
  }
}

function docker(args, deadline) {
  // A fixed local daemon endpoint, not DOCKER_HOST/config supplied by the archive.
  const stage = args[1] === "ls" ? "deadline-list" : "deadline-inspect";
  const timeout = deadline === undefined ? maximumSampleGapMs : Math.floor(deadline - performance.now());
  if (timeout < 1) throw new BrowserSampleDeadline(stage);
  try {
    const stdout = execFileSync("docker", ["--host", "unix:///var/run/docker.sock", ...args], {
      encoding: "utf8", timeout, ...(deadline === undefined ? {} : { killSignal: "SIGKILL" }), maxBuffer: 16 * 2 ** 20,
      env: { PATH: "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", HOME: "/root", LANG: "C.UTF-8" },
      stdio: ["ignore", "pipe", "ignore"], windowsHide: true,
    }).trim();
    if (deadline !== undefined) checkBrowserSampleDeadline(deadline, performance.now(), stage);
    return stdout;
  } catch (error) {
    if (deadline !== undefined && (error.code === "ETIMEDOUT" || performance.now() >= deadline)
      && !(error instanceof BrowserSampleDeadline)) throw new BrowserSampleDeadline(stage, undefined, { cause: error });
    throw error;
  }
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

/** Boundary sample for short native probes; no executable hashing in the timed window. */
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

/** Actual read-only Linux snapshot. Never reads a PID/path supplied by saved evidence. */
export function captureBrowserParticipant(id, executables = new Map(), pending, deadline, trackOwnership) {
  // A container's first process renames itself or execs its entrypoint just
  // after Docker reports it running. Only that identity churn on a container
  // Docker started within the continuity window is rechecked: the whole capture
  // is taken again. A closing name check can fail late in the first capture;
  // budget that recheck from the failure, not the opening inspect. Never
  // start outside the participant's one-second window or accept a different
  // process. An earlier caller deadline still bounds the Docker reads.
  const began = performance.now();
  let bound, failed, retryUntil;
  for (let attempts = 1; ; attempts++) {
    // The budget bounds when an attempt may start, so recheck it after each pause.
    if (failed && performance.now() >= retryUntil) throw failed;
    // Bind identity before the executable transaction commits: a rejected
    // capture must pin no executable.
    const capture = () => {
      const record = readBrowserParticipant(id, executables, pending, bound ? undefined : began, deadline, trackOwnership);
      if (bound) startupRecheck(record, bound, attempts);
      return record;
    };
    try {
      const record = pending ? pending.transaction(capture) : capture();
      if (bound) startupRechecks.set(record, { ...bound.diagnostic, attempts });
      return record;
    } catch (error) {
      if (error instanceof ClosingDockerExit) return error.record;
      const churn = error && typeof error === "object" ? startupChurn.get(error) : undefined;
      if (bound && error && typeof error === "object") startupAttempts.set(error, attempts);
      const failedAt = performance.now();
      if (!churn || bound && failedAt >= retryUntil) throw error;
      if (bound) startupRecheck({ container: { state: { Running: true, Pid: churn.pid, StartedAt: churn.startedAt } },
        kernel: { stat: churn.stat } }, bound, attempts);
      else {
        if (!justStarted(churn.startedAt)) throw error;
        const retryBegan = churn.diagnostic.stage === "process-name-close" ? failedAt : began;
        retryUntil = Math.min(retryBegan + startupRetryMs, began + maximumSampleGapMs);
        if (failedAt >= retryUntil) throw error;
      }
      bound ??= churn; failed = error;
      if (deadline !== undefined) checkBrowserSampleDeadline(deadline, performance.now() + 1);
      Atomics.wait(retryPause, 0, 0, 1);
    }
  }
}
const startupRetryMs = 250, startupWindowMs = maximumSampleGapMs;
const exitRecheckTargetMs = 70, exitRecheckDeadlineMs = 75;
const dockerZeroTime = "0001-01-01T00:00:00.000000000Z";
const startupChurn = new WeakMap(), startupAttempts = new WeakMap(), startupRechecks = new WeakMap();
// Unwind the executable transaction before returning a Docker-only sample.
class ClosingDockerExit extends Error {
  constructor(record) { super(); this.record = record; }
}
// A changed name inside the census is already retried by the census itself
// (`snapshot`, for every participant), so only an executable inode change reaches here.
const startupCensusOperations = new Set(["executable-recheck-inode"]);
function dockerUtcTime(value) {
  const match = typeof value === "string" && /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d{1,9}))?Z$/.exec(value);
  if (!match) return null;
  const time = `${match[1]}.${(match[2] ?? "").padEnd(9, "0")}Z`, at = Date.parse(time);
  // Date.parse normalizes an impossible calendar date (February 29 of a common
  // year becomes March 1); only a date that round-trips is evidence.
  return Number.isFinite(at) && new Date(at).toISOString().slice(0, 19) === match[1] ? time : null;
}
function justStarted(startedAt) {
  const time = dockerUtcTime(startedAt);
  if (!time) return false;
  const age = Date.now() - Date.parse(time);
  return age >= 0 && age <= startupWindowMs;
}
function stoppedDockerState(state, endedAt, earliest) {
  if ((state.Status !== "exited" && state.Status !== "removing") || state.Pid !== 0
    || ["Running", "Paused", "Restarting", "Dead"].some((key) => state[key] !== false)
    || typeof state.OOMKilled !== "boolean" || !Number.isSafeInteger(state.ExitCode) || state.ExitCode < 0) return false;
  const start = dockerUtcTime(state.StartedAt), finish = dockerUtcTime(state.FinishedAt);
  if (!start || !finish || start <= dockerZeroTime || finish < start) return false;
  // Docker's timestamps have nanoseconds, but the observation bounds have
  // milliseconds. A finish in the bound's last millisecond is still in it.
  const at = Date.parse(finish);
  return at >= earliest && at <= endedAt;
}
export function browserRemovalStopped({ restartCount, state }) {
  if (restartCount !== 0) return false;
  if (state.Status === "exited") return stoppedDockerState(state, Infinity, -Infinity);
  return state.Status === "created" && state.Pid === 0 && state.ExitCode === 0
    && ["Running", "Paused", "Restarting", "OOMKilled", "Dead"].every((key) => state[key] === false)
    && [state.StartedAt, state.FinishedAt].every((time) => /^0001-01-01T00:00:00(?:\.0+)?Z$/.test(time));
}
function canConfirmDockerExit({ state, restartCount }) {
  return state.Running === true && state.Status === "running" && state.Paused === false && state.Restarting === false
    && state.Dead === false && Number.isSafeInteger(restartCount) && restartCount >= 0;
}
function sameDockerExit(running, observed, startedAt, endedAt) {
  return observed.id === running.id && observed.imageId === running.imageId && observed.restartCount === running.restartCount
    && observed.state.StartedAt === running.state.StartedAt && stoppedDockerState(observed.state, endedAt, startedAt);
}
function confirmDockerExit(inspect, running, startedAt, began, deadline) {
  const { state } = running;
  for (let attempt = 0; attempt < 2; attempt++) {
    let observed;
    try { observed = inspect(true); }
    catch (error) {
      if (error instanceof BrowserSampleDeadline) throw error;
      return; // Keep the original proc gap.
    }
    const endedAt = Date.now();
    if (sameDockerExit(running, observed, startedAt, endedAt))
      return { startedAt, endedAt, container: observed, kernel: null };
    if (attempt || !isDeepStrictEqual(observed, running)) return;
    const start = dockerUtcTime(state.StartedAt);
    if (!start || start <= dockerZeroTime || Date.parse(start) > endedAt || dockerUtcTime(state.FinishedAt) !== dockerZeroTime
      || state.OOMKilled !== false || state.ExitCode !== 0) return;
    // Allow one pause for Docker to publish the exit. Charge the first two
    // inspects against it and never start the last inspect after an oversleep.
    const elapsed = performance.now() - began;
    if (elapsed >= exitRecheckDeadlineMs) return;
    if (elapsed < exitRecheckTargetMs) {
      if (deadline !== undefined) checkBrowserSampleDeadline(deadline, began + exitRecheckTargetMs, "deadline-inspect");
      Atomics.wait(retryPause, 0, 0, exitRecheckTargetMs - elapsed);
    }
    const woke = performance.now() - began;
    if (woke < exitRecheckTargetMs || woke >= exitRecheckDeadlineMs) return;
  }
}
function vanishedDockerScope(scope, directories, began) {
  const withinBudget = () => performance.now() - began < exitRecheckDeadlineMs;
  const sameAncestors = () => directories.every(([path, dev, ino]) => {
    if (!withinBudget()) return false;
    const directory = lstatSync(path, { throwIfNoEntry: false });
    return directory?.isDirectory() && directory.dev === dev && directory.ino === ino;
  });
  try {
    return sameAncestors() && withinBudget() && lstatSync(scope, { throwIfNoEntry: false }) === undefined
      && sameAncestors() && withinBudget();
  } catch { return false; } // Retain the original census fault.
}
function startupRecheck(record, bound, attempts) {
  try {
    const { state } = record.container;
    assert.ok(state.Running && record.kernel);
    assert.equal(state.Pid, bound.pid); assert.equal(state.StartedAt, bound.startedAt);
    const identity = processIdentity(record.kernel.stat);
    assert.equal(identity.pid, bound.pid); assert.equal(identity.startTicks, bound.startTicks);
  } catch (error) {
    if (error && typeof error === "object") { dockerParticipantStages.set(error, "startup-recheck"); startupAttempts.set(error, attempts); }
    throw error;
  }
}
function readBrowserParticipant(id, executables, pending, exitRecheckBegan, deadline, trackOwnership) {
  assert.equal(process.platform, "linux"); assert.match(id, containerId);
  const startedAt = Date.now();
  const inspect = (confirmingExit = false) => {
    const infos = JSON.parse(docker(["container", "inspect", id], deadline));
    if (confirmingExit) assert.ok(Array.isArray(infos));
    assert.equal(infos.length, 1);
    assert.equal(infos[0].Id, id);
    const state = containerState(infos[0]), labels = infos[0].Config?.Labels;
    if (trackOwnership)
      dockerExecutableOwners.set(state, labels?.["agent.owner"] === "codex" ? labels["agent.task"] : null);
    return state;
  };
  let stage = "inspect-open", container, stat, identity;
  try {
    container = inspect();
    if (!container.state.Running) return { startedAt, endedAt: Date.now(), container, kernel: null };
    stage = "container-pid";
    const pid = container.state.Pid;
    assert.ok(Number.isSafeInteger(pid) && pid > 0);
    stage = "process-identity-open";
    const at = `/proc/${pid}`;
    try { stat = readFileSync(`${at}/stat`, "utf8"); }
    catch (error) {
      // An exiting PID can vanish before Docker updates its running state.
      // Only the opening stat read can take this path, before any kernel evidence.
      if (exitRecheckBegan !== undefined && error?.code === "ENOENT" && canConfirmDockerExit(container)) {
        const stopped = confirmDockerExit(inspect, container, startedAt, exitRecheckBegan, deadline);
        if (stopped) return stopped;
      }
      throw error;
    }
    identity = processIdentity(stat);
    assert.equal(identity.pid, pid);
    stage = "process-cgroup-open";
    const cgroup = readFileSync(`${at}/cgroup`, "utf8"), path = groupPath(cgroup);
    participantGroup(path, id);
    stage = "kernel-census";
    const directories = exitRecheckBegan === undefined ? undefined : [];
    const ancestors = parents(posix.dirname(path), directories);
    let observed;
    try { observed = snapshot(path, executables, pending, null, undefined, undefined, undefined, deadline); }
    catch (error) {
      const scope = join(root, path);
      // Only the first opening scope miss can be confirmed as a stop. A
      // closing or retried miss cannot erase an inconsistent census.
      if (openingScopeMisses.has(error)
        && exitRecheckBegan !== undefined && canConfirmDockerExit(container)
        && performance.now() - exitRecheckBegan < exitRecheckDeadlineMs) {
        const stopped = confirmDockerExit(inspect, container, startedAt, exitRecheckBegan, deadline);
        if (stopped && vanishedDockerScope(scope, directories, exitRecheckBegan))
          throw new ClosingDockerExit({ ...stopped, endedAt: Date.now() });
      }
      throw error;
    }
    // The entry PID can exit after the opening stat. Empty PID walks alone
    // cannot settle the exit, nor can an empty retry after a failed census.
    if (observed.processes.length === 0 && !retriedEmptyCensuses.has(observed)
      && exitRecheckBegan !== undefined && canConfirmDockerExit(container)
      && observed.groups.every(({ files }) => files["cgroup.events"]?.split("\n")
        .filter((line) => /^populated(?:[ \t]|$)/.test(line)).join("\n") === "populated 0")
      && performance.now() - exitRecheckBegan < exitRecheckDeadlineMs) {
      const stopped = confirmDockerExit(inspect, container, startedAt, exitRecheckBegan, deadline);
      if (stopped) throw new ClosingDockerExit(stopped);
    }
    assert.ok(observed.processes.some((p) => processIdentity(p.stat).pid === pid));
    stage = "process-identity-close";
    const closing = processIdentity(readFileSync(`${at}/stat`, "utf8"));
    assert.equal(closing.pid, identity.pid); assert.equal(closing.startTicks, identity.startTicks);
    stage = "process-name-close";
    assert.equal(closing.comm, identity.comm);
    stage = "process-cgroup-close";
    assert.equal(readFileSync(`${at}/cgroup`, "utf8"), cgroup);
    stage = "inspect-close";
    const closingContainer = inspect(true);
    if (exitRecheckBegan !== undefined && closingContainer.state.Running === false && canConfirmDockerExit(container)) {
      const endedAt = Date.now();
      if (sameDockerExit(container, closingContainer, startedAt, endedAt))
        throw new ClosingDockerExit({ startedAt, endedAt, container: closingContainer, kernel: null });
    }
    assert.deepEqual(closingContainer, container, "Docker participant changed during kernel observation");
    if (trackOwnership) assert.ok(dockerExecutableOwners.get(closingContainer) === dockerExecutableOwners.get(container));
    stage = "boot-id";
    return { startedAt, endedAt: Date.now(), container,
      kernel: { bootId: readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(), stat, cgroup, ancestors, ...observed } };
  } catch (error) {
    if (error && typeof error === "object") {
      dockerParticipantStages.set(error, stage);
      const operation = observationOperations.get(error);
      if (identity && error.code === "ERR_ASSERTION" && (stage === "process-name-close"
        || stage === "kernel-census" && startupCensusOperations.has(operation))) startupChurn.set(error, {
        pid: identity.pid, startTicks: identity.startTicks, startedAt: container.state.StartedAt, stat,
        diagnostic: { stage, ...(stage === "kernel-census" ? { operation } : {}), code: "ERR_ASSERTION" } });
    }
    throw error;
  }
}
const dockerParticipantStages = new WeakMap();
const dockerGapCodes = new Set(["ENOENT", "ESRCH", "EACCES", "EPERM", "EIO", "ETIMEDOUT",
  "ENOSPC", "EDQUOT", "EMFILE", "ENFILE", "ERR_ASSERTION", "ERR_CHILD_PROCESS_STDIO_MAXBUFFER"]);
function dockerGapDiagnostic(error) {
  // Only a fixed stage and an allowlisted own code, never error text or child output.
  let code;
  try { code = Object.getOwnPropertyDescriptor(error, "code")?.value; }
  catch { /* Diagnostics must not replace a captured gap. */ }
  const stage = dockerParticipantStages.get(error) ?? "unknown", operation = observationOperations.get(error);
  const attempts = startupAttempts.get(error);
  return { stage, ...(stage === "kernel-census" && typeof operation === "string" ? { operation } : {}),
    code: dockerGapCodes.has(code) ? code : "unknown", ...(attempts ? { attempts } : {}) };
}
export const browserDockerGateChildFd = 4; // The isolated bootstrap's IPC occupies fd 3.

export function browserDockerGateIdentity(fd) {
  if (process.platform === "linux") try {
    const info = fstatSync(fd, { bigint: true });
    if (info.isFile() && info.uid === BigInt(process.getuid()) && info.nlink === 1n
      && (info.mode & 0o7777n) === 0o600n) return `${info.dev}:${info.ino}`;
  } catch { /* Report only the fixed refusal. */ }
  throw new Error("Browser Docker gate anchor unavailable");
}

export function reopenBrowserDockerGate({ fd, identity }) {
  let opened;
  try {
    // Reopen, not dup: independent open file descriptions must contend.
    if (!Number.isSafeInteger(fd) || fd < 3 || browserDockerGateIdentity(fd) !== identity) throw new Error();
    opened = openSync(`/proc/self/fd/${fd}`, constants.O_RDONLY | constants.O_NONBLOCK);
    if (browserDockerGateIdentity(opened) !== identity) throw new Error();
    return opened;
  } catch {
    if (opened !== undefined) closeSync(opened);
    throw new Error("Browser Docker gate anchor unavailable");
  }
}

const sampleDeadlineCodes = ["deadline-lock-wait", "deadline-list", "deadline-inspect", "deadline-post-capture"];
class BrowserSampleDeadline extends Error {
  constructor(code, message = "Browser sample continuity deadline exceeded", options) {
    super(message, options);
    this.code = code;
  }
}
function checkBrowserSampleDeadline(deadline, now = performance.now(), code = "deadline-post-capture") {
  if (now >= deadline) throw new BrowserSampleDeadline(code);
}

export function lockBrowserDocker(gate, removal = false, deadline, reserveMs = 0) {
  const fd = reopenBrowserDockerGate(gate);
  const timedOut = "Browser Docker gate acquisition timed out";
  const timeoutError = () => removal ? new Error(timedOut) : new BrowserSampleDeadline("deadline-lock-wait", timedOut);
  let acquired = false;
  try {
    const remaining = removal && deadline === undefined ? 2250 : deadline - performance.now();
    if (!Number.isFinite(remaining) || remaining < 1) throw timeoutError();
    const immediate = !removal && remaining - reserveMs < 1;
    const waitMs = Math.floor(remaining - (immediate ? 0 : reserveMs));
    const timing = immediate ? ["-n"] : ["-w", removal && deadline === undefined ? "2" : String(waitMs / 1000)];
    // flock exits after acquiring. The caller alone holds the lock until close.
    try {
      execFileSync("/usr/bin/flock", [removal ? "-x" : "-s", "-E", "75", ...timing, "0"], {
        stdio: [fd, "ignore", "ignore"], timeout: waitMs, killSignal: "SIGKILL",
      });
    } catch (error) {
      if (error.status === 75 || error.code === "ETIMEDOUT") throw timeoutError();
      throw new Error("Browser Docker gate acquisition failed");
    }
    if (deadline !== undefined && performance.now() >= deadline - (immediate ? 0 : reserveMs)) throw timeoutError();
    acquired = true;
    return () => closeSync(fd);
  } finally {
    if (!acquired) closeSync(fd);
  }
}

function browserDocker(excluded, executables, pending, noteGap, noteRecheck, deadline, trackOwnership, retiring, retired) {
  const list = () => {
    const ids = docker(["container", "ls", "-aq", "--no-trunc"], deadline).split("\n").filter(Boolean).sort();
    assert.equal(new Set(ids).size, ids.length); ids.forEach((id) => assert.match(id, containerId));
    return ids;
  };
  let inventory = list();
  if (retired?.size) assert.ok(!inventory.some((id) => retired.has(id)), "Browser Docker ID reappeared after removal");
  const participants = [], gaps = [];
  for (const id of inventory.filter((id) => !excluded.has(id))) {
    try {
      const record = captureBrowserParticipant(id, executables, pending, deadline, trackOwnership);
      if (id === retiring?.stopped.id) {
        const { container, kernel } = record;
        assert.ok(kernel === null && dockerExecutableOwners.get(container) === retiring.task);
        // The daemon can report removal in progress, but it must still describe
        // the exact stopped container the observer admitted.
        assert.equal(typeof container.state.Dead, "boolean");
        const state = container.state.Status === "removing"
          ? { ...container.state, Status: retiring.stopped.state.Status, Dead: false } : container.state;
        assert.deepEqual({ ...container, state }, retiring.stopped);
      }
      if (startupRechecks.has(record)) noteRecheck(startupRechecks.get(record));
      participants.push(record);
    }
    catch (error) {
      if (error instanceof BrowserSampleDeadline) throw error;
      if (id === retiring?.stopped.id && dockerParticipantStages.get(error) === "inspect-open"
        && error.status === 1 && !error.signal) {
        // One exact stopped ID may disappear between list and inspect. A fresh
        // all-container list must confirm it, with no other inventory change.
        const after = list();
        if (isDeepStrictEqual(after, inventory.filter((value) => value !== id))) {
          inventory = after;
          continue;
        }
      }
      gaps.push(id); noteGap(error);
    }
  }
  return { inventory, participants, gaps };
}

// Only committed samples contribute origins. A command-scope sighting or even
// one foreign/retained Docker origin makes the ref ineligible for early sealing.
export function browserExecutableOrigins() {
  const origins = new Map(), participants = new Map();
  let latest, commonProcesses, retirement, recurred = false;
  const wasPresent = () => latest.inventory.some((id) => retirement.ids.has(id)) || latest.participants.some(({ container }) =>
    retirement.images.has(container.imageId) || participants.get(container.id)?.task === retirement.task);
  function recheck() {
    assert.ok(latest && latest.gaps.length === 0 && !recurred, browserSealRefusal);
    assert.ok(!wasPresent(), browserSealRefusal);
    for (const ref of retirement.refs) {
      const seen = origins.get(ref);
      assert.ok(seen && [...seen].every((id) => retirement.owned.has(id) && participants.get(id)?.task === retirement.task), browserSealRefusal);
    }
  }
  return {
    observe(common, docker, owner = (container) => dockerExecutableOwners.get(container)) {
      latest = docker; commonProcesses = common;
      for (const { executableRef } of common) origins.set(executableRef, null);
      for (const { container, kernel } of docker.participants) {
        const { id, imageId } = container, task = owner(container) ?? null, before = participants.get(id);
        if (!before) participants.set(id, { imageId, task });
        else if (before.imageId !== imageId || before.task !== task) before.task = null;
        for (const process of kernel?.processes ?? []) {
          const { executableRef } = process;
          if (!origins.has(executableRef)) origins.set(executableRef, new Set());
          origins.get(executableRef)?.add(id);
        }
      }
      if (retirement && wasPresent()) recurred = true;
      return recurred;
    },
    select(task, images, containers) {
      assert.equal(retirement, undefined);
      const wanted = new Set(images), owned = new Set(containers), ids = new Set(owned);
      for (const [id, origin] of participants) if (wanted.has(origin.imageId) || origin.task === task) ids.add(id);
      const refs = [...origins].filter(([, seen]) => seen && [...seen].every((id) => {
        const origin = participants.get(id);
        return owned.has(id) && wanted.has(origin.imageId) && origin.task === task;
      })).map(([ref]) => ref);
      retirement = { task, images: wanted, ids, owned, refs };
      recheck();
      return refs;
    },
    onlyLeader(pid) { return commonProcesses?.length === 1 && processIdentity(commonProcesses[0].stat).pid === pid; },
    recheck,
  };
}

async function checkBrowserOriginalImages(task, images, signal) {
  if (!images.length) return;
  const stdout = await new Promise((resolve, reject) => {
    let result, failure;
    const child = execFile("docker", ["--host", "unix:///var/run/docker.sock", "image", "inspect", ...images], {
      encoding: "utf8", signal, killSignal: "SIGKILL", maxBuffer: 16 * 2 ** 20, windowsHide: true,
      env: { PATH: "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", HOME: "/root", LANG: "C.UTF-8" },
    }, (error, output) => { failure = error; result = output; });
    // execFile can call back on abort before this exact child and its pipes close.
    child.once("close", (status, reason) => {
      if (failure) reject(failure);
      else if (status !== 0 || reason || typeof result !== "string") reject(new Error(browserSealRefusal));
      else resolve(result);
    });
    // The supervisor's checkpoint/join timers own this wait, not the child pipes.
    child.unref();
    for (const pipe of [child.stdin, child.stdout, child.stderr]) pipe?.unref?.();
  });
  const infos = JSON.parse(stdout);
  assert.ok(Array.isArray(infos) && infos.length === images.length, browserSealRefusal);
  const expected = new Set(images);
  assert.ok(infos.every(({ Id, Config }) => expected.delete(Id) && Config?.Labels?.["agent.owner"] === "codex"
    && Config.Labels["agent.task"] === task), browserSealRefusal);
}

/** Own one fresh delegated child cgroup. Set only the bound command cpuset, never new quotas. */
export async function beginLifetime({ campaign, binding, invocation, directory, command, pid, signal, startupSignal, onFault, browserDockerGate }) {
  function checkStartup() {
    signal?.throwIfAborted(); startupSignal?.throwIfAborted();
  }
  checkStartup();
  assert.equal(process.platform, "linux"); assert.match(campaign, /^r[1-9]\d*-[a-f0-9]{16}$/);
  assert.ok(Number.isSafeInteger(command) && command >= 0);
  assert.ok(Number.isSafeInteger(pid) && pid > 0 && pid !== process.pid);
  const own = groupPath(readFileSync("/proc/self/cgroup", "utf8"));
  assert.equal(posix.basename(own), "supervisor", "owned unit must provide DelegateSubgroup=supervisor");
  const parent = posix.dirname(own);
  const round = campaign.slice(0, campaign.lastIndexOf("-"));
  assert.match(parent, new RegExp(`/corten-bench-groups-${round}-[a-f0-9]{16}\\.service$`), "worker must be in its owned delegated unit");
  assert.equal(readFileSync(join(root, parent, "cgroup.procs"), "utf8").trim(), "", "delegated unit root must have no internal processes");
  const controllers = readFileSync(join(root, parent, "cgroup.subtree_control"), "utf8").trim().split(/\s+/);
  assert.ok(["cpu", "cpuset", "memory"].every((key) => controllers.includes(key)), "required accounting controllers must be delegated and enabled");
  const browser = binding.request.group === "fullstack-browser";
  const browserSeal = browser && browserDockerGate && invocation === binding.execution?.invocation ? browserExecutableOrigins() : null;
  const sealSamples = browserSeal && new EventEmitter();
  const retired = browserSeal && new Set();
  const catalog = binding.request.group === "catalog-page";
  const executableCensus = catalog || terminalClockPolicy(binding, invocation, round, "prepare") === "preparation";
  const commandCpus = boundCommandCpuSet(binding);
  const liveCpus = commandCpus && liveGroup(binding.request.group) ? nativeControlPartition(binding).cpus : null;
  const captureDocker = browser || liveCpus !== null;
  assert.ok(!browserDockerGate || captureDocker, "Docker gate requires a Docker observer");
  const excluded = new Set(captureDocker ? docker(["container", "ls", "-aq", "--no-trunc"]).split("\n").filter(Boolean) : []);
  if (liveCpus) assert.equal(excluded.size, 0, "live worker requires a clean Docker inventory");
  for (const id of excluded) assert.match(id, containerId);
  const path = `${parent}/native-${command}-${randomBytes(8).toString("hex")}`;
  mkdirSync(join(root, path)); // Exclusive creation. Never adopt a saved or existing cgroup.
  let context, writer, pending = null, closed = false, timer, captureGate, retiring;
  const startupSignals = [...new Set([signal, startupSignal].filter(Boolean))];
  function releaseStartup() { for (const value of startupSignals) value.removeEventListener("abort", dispose); }
  function stopSampling() { if (browser) clearTimeout(timer); else clearInterval(timer); }
  function closeCaptureGate() {
    if (captureGate) { const { fd } = captureGate; captureGate = undefined; closeSync(fd); }
  }
  function dispose() {
    closed = true; stopSampling(); releaseStartup();
    try { closeCaptureGate(); }
    finally { try { pending?.close(); } finally { writer?.abort(); } }
  }
  for (const value of startupSignals) value.addEventListener("abort", dispose, { once: true });
  try {
    // The last sample runs after the supervisor closes its command log.
    if (browserDockerGate) captureGate = { ...browserDockerGate, fd: reopenBrowserDockerGate(browserDockerGate) };
    if (commandCpus) {
      writeFileSync(join(root, path, "cpuset.cpus"), commandCpus);
      assert.equal(effectiveCpuSet(path), commandCpus, "native command effective cpuset differs");
    }
    mkdirSync(directory, { mode: 0o700 });
    mkdirSync(join(directory, "processes"), { mode: 0o700 });
    context = { schema: "benchmark-isolated-host-lifetime/v1", campaign, group: binding.request.group,
    round: binding.request.round, commit: binding.request.commit, bindingSha256: deploymentSha256(binding), invocation,
    bootId: readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(), parent, path, command, leaderPid: pid,
    policy: commandCpus ? `bound-${browser ? "browser" : "native"}-command-cpuset; external exclusive-host ownership is separate`
      : "observed-inherited-native-defaults; external exclusive-host ownership is separate", ancestors: parents(parent),
    cpuInfo: readFileSync("/proc/cpuinfo", "utf8"), memoryInfo: readFileSync("/proc/meminfo", "utf8"),
    ...(captureDocker ? { dockerBaseline: [...excluded].sort() } : {}),
    ...(browser || commandCpus ? { leaderIdentity: processIdentity(readFileSync(`/proc/${pid}/stat`, "utf8")) } : {}) };
    durable(join(directory, "binding.json"), `${JSON.stringify(context, null, 2)}\n`);
    writer = hostDurableWriter(directory); await writer.ready();
    checkStartup();
  } catch (error) {
    // No bootstrap has been attached yet. Only this exclusively created empty
    // kernel child is removable; retained partial disk evidence is not deleted.
    dispose();
    if (!startupSignals.some((value) => value.aborted) && !writer?.state().pendingOwnership) rmdirSync(join(root, path));
    throw error;
  }
  const executables = new Map();
  // Build commands introduce CLI/plugin executables during live sampling.
  // Pin their images now and seal their bytes after the final sample.
  pending = captureDocker || commandCpus || executableCensus ? participantExecutables() : null;
  const inline = !pending && binding.request.group === "json-api" && terminalClockPolicy(binding, invocation, round, "timing") === "post-terminal"
    ? { admitted: new Map(), attempt: new Map() } : null;
  function admitInlineLookups() {
    if (inline) for (const [ref, hash] of inline.attempt) inline.admitted.set(ref, hash);
  }
  let samples = 0, observerError = null, attached = false, faultNotified = false;
  let firstDockerGap;
  function noteDockerGap(error) { firstDockerGap ??= dockerGapDiagnostic(error); }
  let dockerStartupRechecks;
  function noteDockerStartupRecheck(diagnostic) {
    dockerStartupRechecks ??= { count: 0, first: diagnostic }; dockerStartupRechecks.count++;
  }
  const observerFailures = { count: 0, first: null, last: null };
  let sampleOperation, lastSampleAt = null, lastSampleMono, previousCensusProcesses = executableCensus || inline ? [] : null;
  function notifyFault() {
    if (faultNotified) return;
    faultNotified = true;
    // Request cooperative shutdown without waiting for storage or replacing
    // the original observation/command failure evidence.
    try { onFault?.(); } catch { /* The observer remains failed closed. */ }
  }
  function failure(phase, error, timing) {
    // Retain fixed public codes only, never messages, stacks, paths or arbitrary
    // error properties. First/last plus a count bound disk and memory on failure.
    const deadlineCode = error instanceof BrowserSampleDeadline && sampleDeadlineCodes.includes(error.code) ? error.code : undefined;
    if (deadlineCode) error = error.cause ?? error;
    const proofFailure = phase === "executables" ? error : null;
    const code = deadlineCode ?? proofFailure?.code ?? (["ENOENT", "ESRCH", "EACCES", "EPERM", "EIO", "ENOSPC", "EDQUOT", "EMFILE", "ENFILE", "ERR_ASSERTION"].includes(error?.code) ? error.code : "unknown");
    const executableRecheckReason = executableRecheckReasons.get(error);
    const mismatch = phase === "interval" && timing?.attempts && jsonExecutableMismatches.get(error);
    let jsonExecutableRecheck;
    if (mismatch) {
      const { identity, cgroup, openingSha256, closingSha256, refusal } = mismatch, anchor = executableSuccessors.get(error);
      jsonExecutableRecheck = { refusal: timing.retryDeadline ? "retry-deadline" : refusal,
        anchor: anchor ? anchor.parent ? "parent" : "process" : null,
        processKey: sha(JSON.stringify([identity.pid, identity.startTicks, cgroup])), openingSha256, closingSha256,
        attempts: timing.attempts, censusMs: timing.censusMs };
    }
    const entry = { phase, operation: proofFailure?.operation ?? observationOperations.get(error) ?? sampleOperation, code,
      ...(executableRecheckReason ? { executableRecheckReason } : {}),
      ...(jsonExecutableRecheck ? { jsonExecutableRecheck } : {}),
      ...(proofFailure?.executableRef ? { executableRef: proofFailure.executableRef } : {}),
      at: Date.now(), samples, lastSampleAt, ...(catalog && timing?.attempts ? { catalogCensus: timing } : {}) };
    observerFailures.count++; observerFailures.first ??= entry; observerFailures.last = entry;
  }
  function finishFault(error) {
    observerError ??= "host-observation-gap";
    failure("finish", error);
  }
  function sample(timing, terminalGateDeadline) {
    const previous = lastSampleAt;
    let scope, captureStarted;
    const capture = browserSeal ? () => collectSample(timing, terminalGateDeadline, (processes, started) => {
      scope = processes; captureStarted = started;
    })
      : timing !== undefined || terminalGateDeadline !== undefined ? () => collectSample(timing, terminalGateDeadline) : collectSample;
    const observed = pending ? pending.transaction(capture) : capture();
    // Admission and capture commit precede notification: startup cancellation
    // may dispose the observer, but must not close an active transaction.
    const discontinuity = previous !== null && (observed.at < previous || observed.at - previous > maximumSampleGapMs);
    if (browserSeal) {
      if (browserSeal.observe(scope, observed.docker)) {
        observerError ??= "host-observation-gap";
        sampleOperation = "docker-inventory";
        failure(closed ? "finish" : "interval", new Error(browserSealRefusal));
      }
      sealSamples.emit("sample", discontinuity || !!observed.docker.gaps.length);
      if (!closed && !observerError && !faultNotified && !discontinuity && !observed.docker.gaps.length) {
        if (retiring && !observed.docker.inventory.includes(retiring.stopped.id)) {
          retired.add(retiring.stopped.id);
          retiring = undefined;
        }
        publishBrowserTeardownSample(captureGate.identity, ({ task, container, stop }) => {
          if (retiring) return false;
          const target = observed.docker.participants.find((p) => p.container.id === container
            && dockerExecutableOwners.get(p.container) === task);
          if (!target) return false;
          if (stop) {
            const grantedFrom = browserMonotonicMs(), now = performance.now();
            const reserve = Math.max(browserTeardownReserveMs, now - captureStarted + browserTeardownMarginMs);
            const remaining = Math.floor(captureStarted + maximumSampleGapMs - reserve - now);
            return remaining >= sampleIntervalMs && grantedFrom + remaining;
          }
          if (target.kernel !== null || !browserRemovalStopped(target.container)) return false;
          retiring = { task, stopped: target.container };
          return true;
        });
      }
    }
    if (discontinuity || observed.docker?.gaps.length) {
      if (closed && captureGate) {
        // Finish owns settlement. Do not abort the settled command through
        // onFault; retain the fault instead and leave external aborts fenced.
        if (observerError === null) {
          sampleOperation = discontinuity ? "sample-continuity" : "docker-inventory";
          finishFault(new Error("Browser terminal observation gap"));
        }
      } else notifyFault();
    }
  }
  function collectSample(timing, terminalGateDeadline, recordScope) {
    sampleOperation = "snapshot";
    if (writer.error) throw writer.error;
    let gateDeadline, observed, observedMono, processes;
    const initial = [], keys = new Set();
    const unlock = captureGate && observing("docker-gate", () => {
      // Stamp the combined sample under the same lock as Docker capture. A
      // removal completed during the wait must not be dated back into its live window.
      const now = performance.now();
      const wallElapsed = lastSampleAt === null ? 0 : Math.max(0, Date.now() - lastSampleAt);
      gateDeadline = terminalGateDeadline ?? Math.min(lastSampleMono ?? now, now - wallElapsed) + maximumSampleGapMs;
      // Only interval calls supply timing (including null). Browser intervals
      // can spend the reserve here, but the full capture still has this deadline.
      const reserve = terminalGateDeadline === undefined && !(browser && timing !== undefined);
      return lockBrowserDocker(captureGate, false, gateDeadline, reserve ? browserDockerCaptureReserveMs + browserStorageYieldMs : 0);
    });
    const captureStarted = recordScope && performance.now();
    try {
      observed = snapshot(path, executables, pending, lastSampleAt, timing, previousCensusProcesses, inline, gateDeadline);
      observedMono = captureGate ? performance.now() : undefined;
      if (gateDeadline !== undefined) checkBrowserSampleDeadline(gateDeadline, observedMono);
      if (commandCpus) assert.ok(scopeCpuSetMatches(observed.groups, path, commandCpus)
        && participantCpuSetsWithin(observed, path, commandCpus), "native command effective cpuset differs");
      processes = observed.processes;
      // Keep initial raw PID/start/executable/type observations once. Every live
      // sample independently re-reads those identities and records their references;
      // rapidly changing stat CPU fields are accounted by raw cgroup cpu.stat.
      sampleOperation = "process-record";
      observed.processes = processes.map((p) => {
        const key = processRecordKey(p);
        if (!writer.has(key) && !keys.has(key)) { initial.push({ key, value: serial(p) }); keys.add(key); }
        return key;
      });
      sampleOperation = "docker-inventory";
      if (captureDocker) observed.docker = browserDocker(excluded, executables, pending, noteDockerGap, noteDockerStartupRecheck,
        gateDeadline, browserSeal, retiring, retired);
    } catch (error) {
      // A failed capture can spend the continuity budget before reaching the
      // success-path deadline checks. Keep its diagnostic when reporting the gap.
      if (gateDeadline !== undefined && (sampleOperation === "snapshot" || sampleOperation === "docker-inventory")
        && !(error instanceof BrowserSampleDeadline) && performance.now() >= gateDeadline)
        throw new BrowserSampleDeadline("deadline-post-capture", undefined, { cause: error });
      throw error;
    } finally { unlock?.(); }
    if (liveCpus) for (const { kernel } of observed.docker.participants) if (kernel) {
      const path = groupPath(kernel.cgroup);
      assert.ok(scopeCpuSetMatches(kernel.groups, path, liveCpus.application)
        && participantCpuSetsWithin(kernel, path, liveCpus.application), "native live application effective cpuset differs");
    }
    sampleOperation = "sample-write";
    const bytes = serial(observed);
    if (gateDeadline !== undefined) observing("docker-inventory", () => checkBrowserSampleDeadline(gateDeadline));
    writer.enqueue(initial, bytes);
    admitInlineLookups();
    if (executableCensus || inline) previousCensusProcesses = processes;
    samples++; lastSampleAt = observed.at; lastSampleMono = observedMono;
    recordScope?.(processes, captureStarted);
    return observed;
  }
  // The fresh bootstrap still waits for IPC outside this empty command scope.
  // Hash its actual executable before sampling starts, not across the empty-to-
  // attached boundary. Attach independently rechecks the executable cache key.
  try {
    if (inline) {
      openInlineExecutable(`/proc/${pid}`, inline).close();
      // Warm only the digest cache. The bootstrap outside the attached scope
      // is not an admitted process and cannot anchor a transition.
      admitInlineLookups();
    } else executableLookup(`/proc/${pid}`, executables);
    sample(); checkStartup(); assert.equal(closed, false);
  }
  catch (error) {
    dispose();
    if (!writer.state().pendingOwnership) rmdirSync(join(root, path));
    throw error;
  }
  return Object.freeze({
    async attach(pid) {
      try {
        checkStartup(); assert.equal(closed, false);
        assert.equal(attached, false); assert.ok(Number.isSafeInteger(pid) && pid > 0 && pid !== process.pid);
        assert.equal(pid, context.leaderPid);
        if (context.leaderIdentity) assert.deepEqual(processIdentity(readFileSync(`/proc/${pid}/stat`, "utf8")), context.leaderIdentity);
        // Only the just-spawned bootstrap PID from the live supervisor, before its start message.
        writeFileSync(join(root, path, "cgroup.procs"), String(pid)); attached = true; sample();
        checkStartup(); assert.equal(closed, false);
        const tick = () => {
          const timing = executableCensus ? { entryGapMs: Date.now() - lastSampleAt } : inline ? {} : null;
          try {
            sample(timing);
          } catch (error) {
            observerError = "host-observation-gap"; failure("interval", error, timing);
            if (writer.error) stopSampling();
            notifyFault();
          }
        };
        if (browser) {
          // Repeating timers can keep synchronous Docker censuses back-to-back,
          // leaving the asynchronous writer behind even on a healthy filesystem.
          const capture = () => {
            if (closed) return;
            const startedAt = performance.now();
            tick();
            if (!closed && !writer.error) timer = setTimeout(capture,
              Math.max(browserStorageYieldMs, Math.ceil(sampleIntervalMs - (performance.now() - startedAt))));
          };
          timer = setTimeout(capture, sampleIntervalMs);
        } else timer = setInterval(tick, sampleIntervalMs);
        await writer.drain();
        checkStartup(); assert.equal(closed, false); releaseStartup();
      } catch (error) { dispose(); throw error; }
    },
    // Abandoned startup has no terminal proof. Pending I/O keeps its own FIFO
    // ownership until it returns; disposal never claims that it was interrupted.
    dispose,
    // Explicitly await appends in controls; enqueue/capture is not storage proof.
    drain() { return writer.drain(); },
    get pendingStorage() { return writer.settled; },
    async sealBrowserExecutables({ task, images, containers }, checkpointSignal) {
      const sealSignal = signal ? AbortSignal.any([signal, checkpointSignal]) : checkpointSignal;
      const check = () => {
        sealSignal.throwIfAborted();
        assert.ok(browserSeal && attached && !closed && !observerError && !firstDockerGap && !writer.error && excluded.size === 0
          && validBrowserSeal(task, images, containers), browserSealRefusal);
      };
      check();
      try {
        await checkBrowserOriginalImages(task, images, sealSignal);
        const [gap] = await once(sealSamples, "sample", { signal: sealSignal });
        check(); assert.ok(!gap && browserSeal.onlyLeader(pid), browserSealRefusal);
        const refs = browserSeal.select(task, images, containers);
        await pending.retire(refs, sealSignal, () => {
          check(); assert.ok(browserSeal.onlyLeader(pid), browserSealRefusal); browserSeal.recheck();
        });
      } catch (error) {
        if (!closed && error?.operation) failure("executables", error);
        throw error;
      }
    },
    async finish(result, retainTerminalClock = false, onSettled) {
      assert.equal(closed, false); closed = true; stopSampling(); releaseStartup();
      const abortContradictsResult = () => signal?.aborted && !result.cancelled && !result.forced;
      let empty = false;
      try {
        // A faulted interval can't renew its deadline. A settled command gets
        // at most one fresh gate budget for drain, including a deadline first
        // missed here. The original fault still disqualifies the observation.
        const drainDeadline = () => performance.now() + maximumSampleGapMs;
        const terminalGateDeadline = captureGate && observerError !== null ? drainDeadline() : undefined;
        try { sample(undefined, terminalGateDeadline); }
        catch (error) {
          if (!captureGate || !result.terminal || abortContradictsResult() || terminalGateDeadline !== undefined
            || !(error instanceof BrowserSampleDeadline)) throw error;
          finishFault(error);
          sample(undefined, drainDeadline());
        }
        sampleOperation = "terminal-empty";
        empty = readGroup(path).files["cgroup.events"].split("\n").includes("populated 0");
      }
      catch (error) { finishFault(error); }
      finally { closeCaptureGate(); }
      // Preserve the nonqualifying drain of an already-cancelled command, but
      // don't let a new abort during asynchronous finish seal an earlier result.
      const finalSignal = browser && !(signal?.aborted && (result.cancelled || result.forced)) ? signal : undefined;
      const finishAborted = () => finalSignal?.aborted || abortContradictsResult();
      let stored;
      try { stored = await writer.finish(); assert.equal(stored.samples, samples); }
      catch (error) { pending?.close(); throw error; }
      if (pending) {
        sampleOperation = "executable-hash-helper";
        try {
          const proof = browser ? await pending.finishBrowser(finalSignal) : pending.finish();
          sampleOperation = "executable-proof-publish";
          if (!browser || !finishAborted()) durable(join(directory, "executables.json"), serial(proof));
        } catch (error) {
          if (error instanceof ExecutableHelperUnsettled) throw error;
          assert.ok(!browser || !finishAborted(), "host observation cancelled during storage drain");
          observerError = "host-executable-proof-incomplete";
          failure("executables", executableProofFailure(error?.operation ?? sampleOperation, error, error?.executableRef));
        }
      }
      assert.ok(!finishAborted(), "host observation cancelled during storage drain");
      const terminal = result.terminal && empty;
      const terminalClock = retainTerminalClock && terminal && !result.cancelled && !result.forced && observerError === null
        ? hostTerminalClock() : undefined;
      const staged = join(directory, "terminal.pending.json"), published = join(directory, "terminal.json");
      let identity;
      try {
        durable(staged, `${JSON.stringify({ terminal, attached, empty, samples, observerError, observerFailures,
          ...(firstDockerGap ? { firstDockerGap } : {}),
          ...(dockerStartupRechecks ? { dockerStartupRechecks } : {}),
          command: result, bootId: readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(), ancestors: parents(parent),
          ...(terminalClock ? { terminalClock } : {}) }, null, 2)}\n`);
        identity = lstatSync(staged);
        assert.equal(lstatSync(published, { throwIfNoEntry: false }), undefined);
        renameSync(staged, published); syncDirectory(directory);
      } catch {
        const current = lstatSync(published, { throwIfNoEntry: false });
        // Withdraw only our own publication, never a substituted/foreign file.
        if (identity && current?.dev === identity.dev && current.ino === identity.ino
          && !lstatSync(staged, { throwIfNoEntry: false })) {
          try { renameSync(published, staged); syncDirectory(directory); } catch { /* Retain unproven ownership. */ }
        }
        throw new Error("host observation terminal storage incomplete");
      }
      if (empty) rmdirSync(join(root, path)); // Own empty child only; never recursive cleanup.
      if (terminal) onSettled?.(); // Descriptors have settled even if their proof failed.
      return tree(directory);
    },
  });
}

export function resolveParticipantExecutables(process, proof) {
  if (!Object.hasOwn(process, "executableRef")) return process;
  assert.equal(proof?.schema, "benchmark-participant-executables/v1");
  assert.ok(!Object.hasOwn(process, "executableSha256"));
  assert.equal(process.executableRef, executableReference(process.executableIdentity));
  const matches = proof.executables.filter((e) => e.ref === process.executableRef); assert.equal(matches.length, 1);
  const entry = matches[0];
  assert.deepEqual(Object.keys(entry).sort(), ["identity", "ref", "sha256"]);
  assert.deepEqual(entry.identity, process.executableIdentity); assert.match(entry.sha256, /^[a-f0-9]{64}$/);
  return { ...process, executableSha256: entry.sha256 };
}

/** Intrinsic replay of actual retained observations, not authentication of their origin. */
export function inspectLifetime(binding, invocation, directory, expected) {
  const before = tree(directory), read = (name) => JSON.parse(readRegular(join(directory, name)));
  const context = read("binding.json"), terminal = read("terminal.json");
  assert.equal(context.schema, "benchmark-isolated-host-lifetime/v1");
  assert.equal(context.bindingSha256, deploymentSha256(binding)); assert.deepEqual(context.invocation, invocation);
  for (const key of ["campaign", "command"]) assert.equal(context[key], expected[key]);
  assert.equal(context.leaderPid, expected.pid);
  assert.match(context.campaign, /^r[1-9]\d*-[a-f0-9]{16}$/);
  const round = context.campaign.slice(0, context.campaign.lastIndexOf("-"));
  assert.equal(posix.normalize(context.parent), context.parent);
  assert.ok(posix.isAbsolute(context.parent));
  assert.match(context.parent, new RegExp(`/corten-bench-groups-${round}-[a-f0-9]{16}\\.service$`));
  assert.match(context.path, new RegExp(`^${context.parent.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}/native-${expected.command}-[a-f0-9]{16}$`));
  assert.equal(context.group, binding.request.group); assert.equal(context.round, binding.request.round); assert.equal(context.commit, binding.request.commit);
  assert.equal(terminal.bootId, context.bootId); assert.equal(terminal.attached, true);
  assert.deepEqual(terminal.command, expected.result);
  if (terminal.observerError === "host-executable-proof-incomplete") {
    // Sealing is the final observer operation; a prior census fault remains
    // independently recorded in first. Only fixed proof diagnostics are printed.
    throw new Error(executableProofFailureMessage(terminal.observerFailures?.last));
  }
  const ancestorPaths = [];
  for (let p = context.parent; ; p = posix.dirname(p)) { ancestorPaths.push(p); if (p === "/") break; }
  assert.deepEqual(context.ancestors.map((g) => g.path), ancestorPaths);
  assert.deepEqual(terminal.ancestors.map((g) => g.path), ancestorPaths);
  for (let i = 0; i < ancestorPaths.length; i++) for (const field of ["cpu.max", "cpuset.cpus.effective", "memory.max"])
    assert.equal(terminal.ancestors[i].files[field], context.ancestors[i].files[field], "inherited resource controls changed");
  const samples = readRegular(join(directory, "samples.jsonl")).toString().trimEnd().split("\n").map((s) => JSON.parse(s));
  const executableProof = before.entries.some((e) => e.path === "executables.json") ? read("executables.json") : null;
  assert.equal(samples.length, terminal.samples); assert.ok(samples.length >= 3);
  let previous = -1, controlsComplete = true; const identities = new Map(), accounting = new Map(), records = new Map();
  const commandCpus = boundCommandCpuSet(binding);
  for (const sample of samples) {
    assert.ok(Number.isSafeInteger(sample.at) && sample.at >= previous);
    if (previous >= 0 && sample.at - previous > maximumSampleGapMs) controlsComplete = false;
    previous = sample.at;
    sample.processes = sample.processes.map((p) => {
      if (typeof p !== "string") return p.executableRef ? resolveParticipantExecutables(p, executableProof) : p;
      assert.match(p, /^[a-f0-9]{64}$/);
      if (!records.has(p)) {
        const record = read(`processes/${p}.json`);
        assert.equal(processRecordKey(record), p);
        records.set(p, record.executableRef ? resolveParticipantExecutables(record, executableProof) : record);
      }
      return records.get(p);
    });
    for (const participant of sample.docker?.participants ?? []) if (participant.kernel)
      participant.kernel.processes = participant.kernel.processes.map((p) => resolveParticipantExecutables(p, executableProof));
    const members = new Map(), groups = new Set();
    for (const group of sample.groups) {
      assert.ok(!groups.has(group.path)); groups.add(group.path);
      assert.ok(group.path === context.path || group.path.startsWith(context.path + "/"));
      assert.ok(!group.path.split("/").includes(".."));
      assert.deepEqual(Object.keys(group.files).sort(), [...fields].sort());
      for (const field of fields) assert.ok(group.files[field] === null || typeof group.files[field] === "string");
      if (!effectiveControls(group.files)) controlsComplete = false;
      if (!group.files["cpu.stat"] || !group.files["memory.current"] || !group.files["memory.peak"] || !group.files["memory.events"]) controlsComplete = false;
      else {
        assert.match(group.files["memory.current"], /^\d+\n?$/); assert.match(group.files["memory.peak"], /^\d+\n?$/);
        assert.ok(BigInt(group.files["memory.peak"].trim()) >= BigInt(group.files["memory.current"].trim()));
        const usage = /^usage_usec (\d+)$/m.exec(group.files["cpu.stat"]), oom = /^oom_kill (\d+)$/m.exec(group.files["memory.events"]);
        assert.ok(usage && oom);
        const last = accounting.get(group.path);
        if (last) {
          assert.ok(BigInt(usage[1]) >= last.cpu && BigInt(group.files["memory.peak"].trim()) >= last.peak);
          for (const field of ["cpu.max", "cpuset.cpus.effective", "memory.max"]) assert.equal(group.files[field], last.files[field]);
          if (oom[1] !== last.oom) controlsComplete = false;
        }
        accounting.set(group.path, { cpu: BigInt(usage[1]), peak: BigInt(group.files["memory.peak"].trim()), oom: oom[1], files: group.files });
      }
      for (const pid of group.files["cgroup.procs"].trim().split("\n").filter(Boolean)) {
        assert.match(pid, /^[1-9]\d*$/); assert.ok(!members.has(Number(pid))); members.set(Number(pid), group.path);
      }
    }
    assert.ok(sample.groups.some((g) => g.path === context.path));
    if (commandCpus && !scopeCpuSetMatches(sample.groups, context.path, commandCpus)) controlsComplete = false;
    const seen = new Set();
    for (const p of sample.processes) {
      const identity = processIdentity(p.stat); assert.ok(!seen.has(identity.pid)); seen.add(identity.pid);
      assert.equal(members.get(identity.pid), groupPath(p.cgroup)); assert.match(p.executableSha256, /^[a-f0-9]{64}$/);
      const key = `${identity.pid}:${identity.startTicks}`;
      identities.set(key, { ...identity, executableSha256: p.executableSha256, type: p.type });
    }
    assert.equal(seen.size, members.size);
    if (commandCpus && !participantCpuSetsWithin(sample, context.path, commandCpus)) controlsComplete = false;
  }
  assert.deepEqual(samples[0].processes, []);
  assert.ok(isDeepStrictEqual(tree(directory), before), "host lifetime evidence mutated during inspection");
  const empty = (sample) => sample.processes.length === 0 && sample.groups.every((g) =>
    g.files["cgroup.procs"].trim() === "" && (g.files["cgroup.events"] ?? "").split("\n").filter((s) => s.startsWith("populated ")).join("\n") === "populated 0");
  const checks = { accounting: controlsComplete, terminal: terminal.terminal === true && terminal.command.terminal === true,
    empty: terminal.empty === true && empty(samples[0]) && empty(samples.at(-1)),
    observer: terminal.observerError === null && (terminal.observerFailures === undefined || terminal.observerFailures.count === 0),
    unforced: !terminal.command.cancelled && !terminal.command.forced,
    leader: [...identities.values()].some((p) => p.pid === context.leaderPid) };
  const complete = Object.values(checks).every(Boolean);
  if (terminal.terminalClock !== undefined) {
    assert.ok(terminalClockPolicy(binding, invocation, round, expected.phase), "terminal clock not allowed for this invocation");
    assert.equal(terminal.terminalClock.bootId, context.bootId);
  }
  return { status: complete ? "verified" : "blocked", cleanupComplete: complete, context,
    samples, identities: [...identities.values()], manifestSha256: before.sha256, checks,
    ...(complete && terminal.terminalClock ? { terminalClock: terminal.terminalClock } : {}) };
}

export function inspectBrowserParticipants(subject, observation, cpus) {
  const removalModes = subject.schema === "native-browser-host-subject/v3";
  assert.ok(removalModes || subject.schema === "native-browser-host-subject/v2");
  return inspectContainerParticipants(subject, observation, cpus, browserContainers, { terminalClockAfterInspect: true, removalModes });
}

export function inspectLiveActors(binding, observation, tools, participants, windows) {
  assert.ok(liveGroup(binding.request.group));
  const { cpus } = nativeControlPartition(binding);
  if (observation.status !== "verified" || !observation.cleanupComplete) return false;
  const { context, samples } = observation;
  if (!Array.isArray(context.dockerBaseline) || context.dockerBaseline.length || !participants.length) return false;
  const leader = context.leaderIdentity;
  if (!leader || leader.pid !== context.leaderPid) return false;
  assert.deepEqual(Object.keys(tools).sort(), ["browser", "node"]);
  for (const hash of Object.values(tools)) assert.match(hash, /^[a-f0-9]{64}$/);
  if (samples.some((s) => !scopeCpuSetMatches(s.groups, context.path, cpus.browser)
    || !participantCpuSetsWithin(s, context.path, cpus.browser))) return false;
  const executionWindow = { startedAt: samples[0].at, endedAt: samples.at(-1).at };
  const byApp = new Map();
  let previousEnd = executionWindow.startedAt;
  for (const p of participants) {
    assert.equal(p.role, "application"); assert.ok(binding.selection.apps.includes(p.app) && !byApp.has(p.app));
    if (!p.window || p.window.startedAt < previousEnd || p.window.endedAt > executionWindow.endedAt) return false;
    previousEnd = p.window.endedAt;
    byApp.set(p.app, p);
  }
  if (!inspectContainerParticipants({ executionWindow, participants }, observation, cpus, { application: liveApplication })) return false;
  const observedBrowser = (s) => {
    const processes = s.processes.map((p) => ({ ...p, ...processIdentity(p.stat) }));
    return processes.some((p) => p.pid === leader.pid && p.startTicks === leader.startTicks && p.executableSha256 === tools.node)
      && processes.some((p) => p.type === "--type=renderer" && p.executableSha256 === tools.browser);
  };
  const observed = new Set(), previous = new Map();
  let lastSample = -1;
  for (const { app, startedAt, endedAt, renderer } of windows) {
    const p = byApp.get(app);
    if (!p || startedAt < p.window.startedAt || endedAt > p.window.endedAt || startedAt < (previous.get(app) ?? 0)) return false;
    if (!(Number.isSafeInteger(startedAt) && Number.isSafeInteger(endedAt) && endedAt > startedAt)) return false;
    previous.set(app, endedAt);
    const begin = renderer === null ? startedAt : renderer?.startedAt;
    const end = renderer === null ? endedAt : renderer?.endedAt;
    if (!(Number.isSafeInteger(begin) && Number.isSafeInteger(end) && begin >= startedAt && end <= endedAt && end > begin)) return false;
    const index = samples.findIndex((s, i) => i > lastSample && s.at >= begin && s.at < end
      && (renderer === null || observedBrowser(s))
      && s.docker.participants.some((r) => r.container.id === p.id && r.kernel?.at >= begin && r.kernel.at < end));
    if (index < 0) return false;
    lastSample = index;
    observed.add(app);
  }
  return byApp.size === observed.size;
}

function inspectContainerParticipants(subject, observation, cpus, containerBudgets, { terminalClockAfterInspect = false, removalModes = false } = {}) {
  assert.ok(Array.isArray(subject.participants));
  const ids = new Set(), { samples } = observation;
  const baseline = new Set(observation.context.dockerBaseline);
  assert.equal(baseline.size, observation.context.dockerBaseline.length);
  for (const id of baseline) assert.match(id, containerId);
  for (const p of subject.participants) {
    assert.match(p.id, containerId); assert.ok(!ids.has(p.id)); ids.add(p.id);
    assert.ok(!baseline.has(p.id));
  }
  for (let i = 0; i < samples.length; i++) {
    const sample = samples[i], d = sample.docker;
    if (!d) return false;
    assert.ok(Number.isSafeInteger(sample.at));
    if (i && (sample.at < samples[i - 1].at || sample.at - samples[i - 1].at > maximumSampleGapMs)) return false;
    assert.ok(Array.isArray(d.inventory) && Array.isArray(d.participants) && Array.isArray(d.gaps));
    const inventory = new Set(d.inventory), captured = new Set(), gaps = new Set(d.gaps);
    assert.equal(inventory.size, d.inventory.length); assert.equal(gaps.size, d.gaps.length);
    for (const id of inventory) {
      assert.match(id, containerId);
      if (!baseline.has(id) && !ids.has(id)) return false;
    }
    for (const r of d.participants) {
      const id = r.container.id; assert.match(id, containerId);
      assert.ok(!captured.has(id) && inventory.has(id) && !baseline.has(id)); captured.add(id);
      if (!ids.has(id)) return false;
      assert.ok(Number.isSafeInteger(r.startedAt) && Number.isSafeInteger(r.endedAt) && r.endedAt >= r.startedAt);
      if (sample.at > r.endedAt || r.startedAt - sample.at > maximumSampleGapMs
        || samples[i + 1] && samples[i + 1].at < r.endedAt) return false;
    }
    for (const id of gaps) { assert.match(id, containerId); assert.ok(inventory.has(id) && !baseline.has(id)); }
    if (gaps.size || [...inventory].some((id) => !baseline.has(id) && !captured.has(id))) return false;
  }
  for (const p of subject.participants) {
    assert.match(p.imageId, /^sha256:[a-f0-9]{64}$/);
    assert.ok(["application", "upstream", "artifact"].includes(p.role));
    if (cpus && p.role !== "artifact") assert.ok(Object.hasOwn(containerBudgets, p.role), "unexpected native container role");
    assert.equal(p.terminal.id, p.id); assert.equal(p.terminal.imageId, p.imageId);
    assert.equal(p.terminal.restartCount, 0);
    if (cpus && p.role !== "artifact") {
      const { cpu, memoryBytes } = containerBudgets[p.role], limits = p.terminal.limits;
      if (limits.CpusetCpus !== cpus[p.role] || limits.NanoCpus !== cpu * 1000000000 || limits.Memory !== memoryBytes) return false;
    }
    for (const key of ["Paused", "Restarting", "Dead"]) assert.equal(p.terminal.state[key], false);
    if (removalModes) {
      assert.ok(p.removal?.mode === "stopped" || p.removal?.mode === "forced");
      assert.ok(Number.isSafeInteger(p.removal.at) && p.removal.at >= (p.window?.endedAt ?? subject.executionWindow.startedAt)
        && p.removal.at <= subject.executionWindow.endedAt);
      const closing = samples.at(-1);
      if (!closing || closing.at < p.removal.at || closing.docker.inventory.includes(p.id)) return false;
    }
    const stoppedRemoval = removalModes && p.removal.mode === "stopped";
    if (p.window === null) {
      assert.equal(p.terminal.restartCount, 0);
      assert.equal(p.terminal.state.Status, "created");
      assert.equal(p.terminal.state.Running, false); assert.equal(p.terminal.state.Pid, 0);
      assert.equal(p.terminal.state.ExitCode, 0);
      for (const key of ["Paused", "Restarting", "OOMKilled", "Dead"]) assert.equal(p.terminal.state[key], false);
      for (const key of ["StartedAt", "FinishedAt"]) assert.match(p.terminal.state[key], /^0001-01-01T00:00:00(?:\.0+)?Z$/);
      let previousStatus, removalSeen = false, absentAfterArtifact = false, sawCreated = false;
      for (const r of samples.flatMap((s) => {
        const matches = s.docker?.participants.filter((r) => r.container.id === p.id) ?? [];
        return removalModes && !matches.length ? [null] : matches;
      })) {
        if (!r) {
          absentAfterArtifact ||= previousStatus !== undefined;
          previousStatus = undefined;
          continue;
        }
        if (removalModes) assert.ok(!absentAfterArtifact, "Browser Docker ID reappeared after removal");
        if (removalModes && r.startedAt > p.removal.at) return false;
        assert.equal(r.kernel, null); assert.equal(r.container.imageId, p.imageId); assert.equal(r.container.restartCount, 0);
        const { Status: status } = r.container.state;
        if (!removalModes) {
          assert.equal(status, "created");
          assert.equal(r.container.state.Dead, false);
        } else if (status === "removing") {
          if (previousStatus !== "created" && previousStatus !== "removing") return false;
          if (stoppedRemoval && !sawCreated) return false;
          assert.equal(typeof r.container.state.Dead, "boolean");
          removalSeen = true;
        } else if (status !== "created" || removalSeen || r.container.state.Dead !== false) return false;
        previousStatus = status;
        assert.equal(r.container.state.Running, false); assert.equal(r.container.state.Pid, 0);
        assert.equal(r.container.state.ExitCode, 0);
        for (const key of ["Paused", "Restarting", "OOMKilled"]) assert.equal(r.container.state[key], false);
        for (const key of ["StartedAt", "FinishedAt"]) assert.equal(r.container.state[key], p.terminal.state[key]);
        if (status === "created" && (!stoppedRemoval || r.endedAt <= p.removal.at)) sawCreated = true;
      }
      if (stoppedRemoval && !sawCreated) return false;
      continue; // Replayed stopped extraction or witnessed failed start, not an OS quota claim.
    }
    assert.notEqual(p.role, "artifact");
    const { startedAt, endedAt } = p.window;
    assert.ok(Number.isSafeInteger(startedAt) && Number.isSafeInteger(endedAt) && endedAt >= startedAt);
    assert.ok(startedAt >= subject.executionWindow.startedAt && endedAt <= subject.executionWindow.endedAt);
    if (p.terminal.state.Running) {
      assert.equal(p.terminal.state.Status, "running");
      assert.ok(Number.isSafeInteger(p.terminal.state.Pid) && p.terminal.state.Pid > 0);
    } else {
      assert.equal(p.terminal.state.Status, "exited"); assert.equal(p.terminal.state.Pid, 0);
    }
    const covering = samples.filter((s, i) => s.at >= startedAt && s.at <= endedAt
      || s.at <= startedAt && samples[i + 1]?.at >= startedAt
      || s.at >= endedAt && samples[i - 1]?.at <= endedAt);
    if (covering.length < 2 || covering.some((s) => !s.docker || s.docker.gaps.includes(p.id))) return false;
    const records = samples.flatMap((s) => {
      const matches = s.docker.participants.filter((r) => r.container.id === p.id);
      return removalModes && !matches.length ? [[s, null]] : matches.map((r) => [s, r]);
    });
    for (const s of samples.filter((s) => s.at >= startedAt && s.at <= endedAt))
      if (!s.docker.participants.some((r) => r.container.id === p.id)) return false;
    let identity, previousEnd = -1, phase = 0, sawExited = false, absentAfterStop = false;
    let stopped = p.terminal.state.Running ? undefined : p.terminal.state;
    const live = [], accounting = new Map(), ancestorControls = new Map();
    for (const [sample, r] of records) {
      if (!r) {
        if (stoppedRemoval && phase === 1 && !sample.docker.inventory.includes(p.id)) return false;
        if (phase === 2) absentAfterStop = true;
        continue;
      }
      if (removalModes) assert.ok(!absentAfterStop, "Browser Docker ID reappeared after removal");
      if (removalModes && r.startedAt > p.removal.at) return false;
      assert.ok(Number.isSafeInteger(r.startedAt) && Number.isSafeInteger(r.endedAt) && r.endedAt >= r.startedAt
        && r.startedAt >= previousEnd); previousEnd = r.endedAt;
      if (r.endedAt - r.startedAt > maximumSampleGapMs) return false;
      const c = r.container;
      assert.equal(c.imageId, p.imageId); assert.equal(c.restartCount, 0);
      const disposing = removalModes && sawExited && r.kernel === null && c.state.Status === "removing";
      const state = disposing && c.state.Dead === true ? { ...c.state, Dead: false } : c.state;
      for (const key of ["Paused", "Restarting", "Dead"]) assert.equal(state[key], false);
      if (r.kernel === null && c.state.Status === "created") {
        if (phase !== 0) return false;
        assert.equal(c.state.Running, false); assert.equal(c.state.Pid, 0); assert.equal(c.state.OOMKilled, false);
        assert.equal(c.state.ExitCode, 0);
        for (const key of ["StartedAt", "FinishedAt"]) assert.match(c.state[key], /^0001-01-01T00:00:00(?:\.0+)?Z$/);
        if (r.startedAt > startedAt + maximumSampleGapMs) return false;
        continue;
      }
      assert.equal(c.state.StartedAt, p.terminal.state.StartedAt);
      if (r.kernel === null) {
        if (phase === 0 || p.terminal.state.Running && r.startedAt <= endedAt) return false;
        if (stoppedRemoval && state.Status === "removing" && !sawExited) return false;
        assert.ok(stoppedDockerState(state, r.endedAt, live.at(-1).endedAt), "invalid stopped Docker observation");
        if (state.Status === "exited" && (!stoppedRemoval || r.endedAt <= p.removal.at)) sawExited = true;
        phase = 2;
        if (r.endedAt < endedAt - maximumSampleGapMs) return false;
        stopped ??= c.state;
        assert.ok(["ExitCode", "OOMKilled", "FinishedAt"].every((key) => c.state[key] === stopped[key]),
          "stopped Docker observations disagree");
        continue;
      }
      assert.ok(r.kernel && typeof r.kernel === "object" && !Array.isArray(r.kernel), "invalid Docker kernel observation");
      if (phase === 2) return false;
      phase = 1;
      assert.equal(c.state.Status, "running"); assert.equal(c.state.Running, true);
      const k = r.kernel, rootIdentity = processIdentity(k.stat), path = groupPath(k.cgroup);
      assert.equal(k.bootId, observation.context.bootId); participantGroup(path, p.id);
      assert.equal(rootIdentity.pid, c.state.Pid);
      if (p.terminal.state.Running) assert.equal(rootIdentity.pid, p.terminal.state.Pid);
      const currentIdentity = `${rootIdentity.pid}:${rootIdentity.startTicks}:${path}`;
      identity ??= currentIdentity; assert.equal(currentIdentity, identity);
      assert.ok(Number.isSafeInteger(k.at) && k.at >= r.startedAt && k.at <= r.endedAt);
      const ancestors = []; for (let at = posix.dirname(path); ; at = posix.dirname(at)) { ancestors.push(at); if (at === "/") break; }
      assert.deepEqual(k.ancestors.map((g) => g.path), ancestors);
      for (const g of k.ancestors) {
        // cgroup v2 exposes no cpu.max/memory.max on its actual root. Their
        // absence there is retained, not interpreted as child defaults or caps.
        if (!effectiveControls(g.files) && (g.path !== "/" || g.files["cpuset.cpus.effective"] === null)) return false;
        const controls = ["cpu.max", "cpuset.cpus.effective", "memory.max"].map((f) => g.files[f]);
        if (ancestorControls.has(g.path)) assert.deepEqual(controls, ancestorControls.get(g.path));
        ancestorControls.set(g.path, controls);
      }
      const groups = new Set(), members = new Map();
      for (const g of k.groups) {
        assert.ok(!groups.has(g.path)); groups.add(g.path);
        assert.ok(g.path === path || g.path.startsWith(`${path}/`)); assert.equal(posix.normalize(g.path), g.path);
        assert.deepEqual(Object.keys(g.files).sort(), [...fields].sort());
        for (const value of Object.values(g.files)) assert.ok(value === null || typeof value === "string");
        if (!effectiveControls(g.files)) return false;
        const cpu = /^usage_usec (\d+)$/m.exec(g.files["cpu.stat"] ?? ""), oom = /^oom_kill (\d+)$/m.exec(g.files["memory.events"] ?? "");
        if (!cpu || !oom || !g.files["memory.current"] || !g.files["memory.peak"]) return false;
        assert.match(g.files["memory.current"], /^\d+\n?$/); assert.match(g.files["memory.peak"], /^\d+\n?$/);
        const values = [BigInt(cpu[1]), BigInt(g.files["memory.peak"].trim()), BigInt(oom[1])];
        assert.ok(values[1] >= BigInt(g.files["memory.current"].trim()));
        const previous = accounting.get(g.path);
        if (previous) { values.forEach((v, i) => assert.ok(v >= previous.values[i]));
          for (const f of ["cpu.max", "cpuset.cpus.effective", "memory.max"]) assert.equal(g.files[f], previous.files[f]); }
        accounting.set(g.path, { values, files: g.files });
        for (const id of g.files["cgroup.procs"].trim().split("\n").filter(Boolean)) {
          assert.match(id, /^[1-9]\d*$/); assert.ok(!members.has(Number(id))); members.set(Number(id), g.path);
        }
      }
      assert.ok(groups.has(path));
      const seen = new Set();
      for (const process of k.processes) {
        const actual = processIdentity(process.stat); assert.ok(!seen.has(actual.pid)); seen.add(actual.pid);
        assert.equal(members.get(actual.pid), groupPath(process.cgroup)); assert.match(process.executableSha256, /^[a-f0-9]{64}$/);
        if (actual.pid === rootIdentity.pid) assert.deepEqual(actual, rootIdentity);
      }
      assert.equal(seen.size, members.size); assert.ok(seen.has(rootIdentity.pid));
      const controls = k.groups.find((g) => g.path === path).files, limits = p.terminal.limits;
      const [quota, period] = controls["cpu.max"].trim().split(" ");
      assert.ok(Number.isSafeInteger(limits.NanoCpus) && limits.NanoCpus > 0);
      assert.notEqual(quota, "max"); assert.equal(BigInt(quota) * 1000000000n, BigInt(limits.NanoCpus) * BigInt(period));
      assert.ok(Number.isSafeInteger(limits.Memory) && limits.Memory > 0);
      assert.equal(controls["memory.max"].trim(), String(limits.Memory));
      if (limits.CpusetCpus) assert.equal(controls["cpuset.cpus.effective"].trim(), limits.CpusetCpus);
      if (cpus && !participantCpuSetsWithin(k, path, cpus[p.role])) return false;
      live.push(r);
    }
    const lastLive = live.at(-1);
    if (stoppedRemoval && !sawExited) return false;
    if (!live.length || !live.some((r) => r.kernel.at >= startedAt && r.kernel.at <= endedAt)
      || live[0].startedAt > startedAt + maximumSampleGapMs
      || lastLive.endedAt < endedAt - maximumSampleGapMs) return false;
    // Browser ends its window at the recorded terminal receipt. Live
    // Delivery sets this boundary before it inspects the container.
    if (!p.terminal.state.Running)
      assert.ok(stoppedDockerState(p.terminal.state, terminalClockAfterInspect ? endedAt : Infinity, lastLive.endedAt),
        terminalClockAfterInspect ? "invalid Browser Docker terminal receipt" : "invalid Live Docker terminal receipt");
    for (let i = 1; i < live.length; i++) if (live[i].kernel.at > startedAt && live[i - 1].kernel.at < endedAt
      && live[i].kernel.at - live[i - 1].kernel.at > maximumSampleGapMs) return false;
  }
  return true;
}

export function composeHostProof(binding, native, observation) {
  const incomplete = { resources: "blocked", cleanupComplete: false, blockers: ["actual-host-subject-proof-incomplete"] };
  if (observation.status !== "verified") return incomplete;
  // Keep inherited cpu.max/memory.max; pinned placement is not a new quota.
  const group = binding.request.group, browser = group === "fullstack-browser";
  const commandCpus = boundCommandCpuSet(binding), browserCpus = browser && commandCpus && binding.resources.browserCpus;
  if (commandCpus && observation.samples.some((s) => !scopeCpuSetMatches(s.groups, observation.context.path, commandCpus)
      || !participantCpuSetsWithin(s, observation.context.path, commandCpus))) return incomplete;
  if (binding.request.group !== "client-heavy" && !browser) return { resources: native.resources,
    cleanupComplete: observation.cleanupComplete && native.cleanupComplete,
    blockers: native.resources === "verified" && native.cleanupComplete ? [] : incomplete.blockers,
    observationManifestSha256: observation.manifestSha256 };
  if (!native.hostSubject) return incomplete;
  const subject = native.hostSubject, { samples } = observation;
  assert.ok(Number.isFinite(subject.executionWindow.startedAt) && Number.isFinite(subject.executionWindow.endedAt));
  assert.ok(subject.executionWindow.startedAt <= subject.executionWindow.endedAt);
  assert.ok(samples[0].at <= subject.executionWindow.startedAt && samples.at(-1).at >= subject.executionWindow.endedAt);
  assert.match(subject.subjectSha256, /^[a-f0-9]{64}$/); assert.match(subject.filesSha256, /^[a-f0-9]{64}$/);
  if (browser) {
    if (subject.schema === "native-browser-host-subject/v3" && native.qualificationPassed
      && subject.participants.some((p) => p.removal?.mode !== "stopped")) return incomplete;
    for (const key of ["node", "browser", "lockSha256"]) assert.match(subject.toolIdentities[key], /^[a-f0-9]{64}$/);
    assert.equal(observation.context.leaderIdentity.pid, observation.context.leaderPid);
  }
  assert.ok(Array.isArray(subject.processWindows));
  if (!subject.processWindows.length && (browserCpus || !browser || native.qualificationPassed || native.outcomes.some((r) => r.outcome !== "failed"))) return incomplete;
  if (browser && (!native.cleanupComplete || !Array.isArray(observation.context.dockerBaseline)
    || !inspectBrowserParticipants(subject, observation, browserCpus))) return incomplete;
  const leader = observation.context.leaderIdentity;
  if (commandCpus && leader?.pid !== observation.context.leaderPid) return incomplete;
  for (const window of subject.processWindows) {
    assert.ok((browser ? ["browser"] : ["compiler", "browser"]).includes(window.kind));
    assert.ok(Number.isFinite(window.startedAt) && Number.isFinite(window.endedAt) && window.endedAt >= window.startedAt);
    assert.ok(window.startedAt >= subject.executionWindow.startedAt && window.endedAt <= subject.executionWindow.endedAt);
    const timedContainers = browserCpus ? [
      subject.participants.find((p) => p.role === "application" && p.app === window.app && p.case === window.case),
      subject.participants.find((p) => p.role === "upstream"),
    ] : [];
    if (timedContainers.some((p) => !p?.window || p.window.startedAt > window.startedAt || p.window.endedAt < window.endedAt)) return incomplete;
    const found = samples.some((s) => {
      if (s.at < window.startedAt || s.at > window.endedAt) return false;
      if (!timedContainers.every((p) => s.docker.participants.some((r) => r.container.id === p.id && r.kernel
        && r.kernel.at >= window.startedAt && r.kernel.at <= window.endedAt))) return false;
      const processes = s.processes.map((p) => ({ ...p, ...processIdentity(p.stat) }));
      const node = processes.some((p) => p.executableSha256 === subject.toolIdentities.node
        && (!(browser || commandCpus) || p.pid === leader.pid && p.startTicks === leader.startTicks));
      return node && (window.kind === "compiler" ? processes.some((p) => /^rustc/.test(p.comm))
        : processes.some((p) => p.executableSha256 === subject.toolIdentities.browser && p.type === "--type=renderer"));
    });
    if (!found) return incomplete;
  }
  return { resources: "verified", cleanupComplete: true, blockers: [], policy: browserCpus ? "observed-browser-cpu-partition"
    : commandCpus ? "observed-client-cpu-partition" : "actual-inherited-native-host-controls",
    nativeSubjectSha256: subject.subjectSha256, nativeFilesSha256: subject.filesSha256,
    observationManifestSha256: observation.manifestSha256 };
}
