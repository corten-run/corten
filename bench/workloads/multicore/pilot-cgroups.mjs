import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { observeLoadLimits, verifyLoadLimits } from "../../catalog/cgroup.mjs";
import { checkCatalogPlacement } from "./host-placement.mjs";

const containerId = /^[a-f0-9]{64}$/;
const imageId = /^sha256:[a-f0-9]{64}$/;
const runId = /^catalog-[a-z][a-z0-9-]{0,40}-[a-f0-9]{10}$/;
const masks = { housekeeping: "0-1", upstream: "2-3", generator: "4-23", application: "24-31" };
const roleNames = ["application", "upstream", "generator"];
const memoryMiB = [1024, 512, 2048];
const sampleMs = 2000;
const fields = {
  id: ".Id", image: ".Image", name: ".Name", owner: '(index .Config.Labels "run.corten.catalog")',
  pid: ".State.Pid", startedAt: ".State.StartedAt", running: ".State.Running", paused: ".State.Paused",
  restarting: ".State.Restarting", oomKilled: ".State.OOMKilled", restarts: ".RestartCount",
  cpuQuota: ".HostConfig.NanoCpus", cpuset: ".HostConfig.CpusetCpus", memory: ".HostConfig.Memory",
};
const format = "{" + Object.entries(fields).map(([key, value]) => `"${key}":{{json ${value}}}`).join(",") + "}";

function inspect(ids, timeout) {
  return execFileSync("docker", ["--host", "unix:///var/run/docker.sock", "container", "inspect", "--format", format, ...ids],
    { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout, maxBuffer: 8192 }).trimEnd().split("\n").map(JSON.parse);
}

const host = {
  inspect, read: path => readFileSync(path, "utf8"), observeCpu: observeLoadLimits,
  now: () => Date.now(), tick: () => performance.now(),
};

function readParticipant(row, id, name, run, quota, cpuset, memory, now, role) {
  assert.ok(row && row.id === id && typeof row.image === "string" && imageId.test(row.image)
    && typeof row.name === "string" && name.test(row.name) && row.owner === run
    && Number.isSafeInteger(row.pid) && row.pid > 0 && typeof row.startedAt === "string" && Date.parse(row.startedAt) <= now
    && row.running === true && row.paused === false && row.restarting === false && row.oomKilled === false && row.restarts === 0
    && row.cpuQuota === quota * 1e9 && row.cpuset === cpuset && row.memory === memory,
  `${role} container does not match the exact live pilot role`);
  return Object.fromEntries(Object.keys(fields).map(key => [key, row[key]]));
}

function observeCgroup(io, row, start, quota, role) {
  try {
    const check = evidence => verifyLoadLimits(evidence, row.id, {
      start: Math.max(start, Date.parse(row.startedAt)), end: io.now() + 1, quota, cpuset: row.cpuset, pid: row.pid,
    });
    const cpu = io.observeCpu(row.id, row.pid);
    check(cpu);
    const memoryLimits = cpu.quotas.slice(0, -1).map(({ path }, i) => {
      const maximum = io.read(`/sys/fs/cgroup${path}/memory.max`).trim();
      assert.equal(maximum, i === 0 ? String(row.memory) : "max", "hard memory limit or ancestry differs");
      return { path, maximum };
    });
    // Close the same membership and event checks after reading the hard-memory limits.
    const cpuEvidence = { ...cpu, eventsAfter: io.read(`/sys/fs/cgroup${cpu.path}/cgroup.events`),
      membershipAfter: io.read(`/proc/${row.pid}/cgroup`), finishedAt: io.now() };
    assert.ok(cpuEvidence.finishedAt >= cpu.finishedAt, "pilot cgroup clock moved backward");
    check(cpuEvidence);
    for (const events of [cpu.eventsBefore, cpu.eventsAfter, cpuEvidence.eventsAfter]) {
      assert.ok(/^frozen 0$/m.test(events) && [...events.matchAll(/^frozen(?:\s|$)/gm)].length === 1, "cgroup is not observed unfrozen");
    }
    return { cpuEvidence, memoryLimits };
  } catch (cause) {
    throw new Error(`${role} pilot cgroup differs or could not be observed`, { cause });
  }
}

// An untimed, read-only observation on the pilot's Docker host, not a launch or replay verdict.
export function observePilotCgroups(width, run, ids, io = host) {
  assert.ok(width === 1 || width === 8, "Catalog pilot requires 1 or 8 application vCPUs");
  assert.ok(typeof run === "string" && runId.test(run), "expected a Catalog run ID");
  assert.ok(Array.isArray(ids) && ids.length === 3 && new Set(ids).size === 3
    && ids.every(id => typeof id === "string" && containerId.test(id)), "three distinct exact container IDs required");
  const deadline = io.tick() + sampleMs;
  const remaining = () => {
    const ms = Math.floor(deadline - io.tick());
    assert.ok(ms > 0, "Catalog pilot observation expired");
    return ms;
  };
  // The run alphabet excludes regexp metacharacters other than a literal hyphen.
  const names = [new RegExp(`^/${run}-(?!upstream$|k6$)[a-z0-9][a-z0-9-]{0,39}$`),
    new RegExp(`^/${run}-upstream$`), new RegExp(`^/${run}-k6$`)];
  const quotas = [width, 2, 20];
  const cpus = [width === 1 ? "24" : masks.application, masks.upstream, masks.generator];
  const participants = () => {
    const rows = io.inspect(ids, remaining()), now = io.now();
    assert.ok(Array.isArray(rows) && rows.length === 3, "pilot container inspection inventory differs");
    return roleNames.map((role, i) => readParticipant(rows[i], ids[i], names[i], run, quotas[i], cpus[i],
      memoryMiB[i] * 2 ** 20, now, role));
  };
  const opening = participants(), start = io.now(), placement = checkCatalogPlacement(masks, io.read);
  const observed = Object.fromEntries(roleNames.map((role, i) => {
    remaining();
    return [role, { ...opening[i], ...observeCgroup(io, opening[i], start, quotas[i], role) }];
  }));
  assert.ok(isDeepStrictEqual(checkCatalogPlacement(masks, io.read), placement), "pilot CPU placement changed");
  assert.ok(isDeepStrictEqual(participants(), opening), "pilot container attempts changed during observation");
  remaining();
  return { applicationVcpus: width, placement, participants: observed };
}

if (import.meta.main) {
  try {
    const [width, run, ...ids] = process.argv.slice(2);
    assert.ok(process.platform === "linux" && (width === "1" || width === "8") && ids.length === 3,
      "use on the Linux guest: node pilot-cgroups.mjs <1|8> <catalog-run-id> <app-id> <upstream-id> <k6-id>");
    console.log(JSON.stringify(observePilotCgroups(Number(width), run, ids)));
  } catch (error) {
    console.error(error.code === "ERR_ASSERTION" || error.cause
      ? error.message.split("\n")[0] : "Catalog pilot host observation could not be read");
    process.exitCode = 1;
  }
}
