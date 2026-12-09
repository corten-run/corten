import assert from "node:assert/strict";
import test from "node:test";
import { observePilotCgroups } from "./multicore/pilot-cgroups.mjs";

const run = "catalog-r17-0123456789";
const ids = ["a", "b", "c"].map(char => char.repeat(64));
const roles = ["application", "upstream", "generator"];
const startedAt = "2026-12-09T00:00:00.000Z";
const now = Date.parse(startedAt) + 1000;
const mib = 2 ** 20;

function fixture(width, change = {}) {
  const cpus = [width === 1 ? "24" : "24-31", "2-3", "4-23"];
  const quotas = [width, 2, 20];
  const memory = [1024, 512, 2048].map(n => n * mib);
  const paths = ids.map(id => `/system.slice/docker-${id}.scope`);
  let inspections = 0, placement = 0;
  const calls = [];
  const io = {
    now: () => change.now?.() ?? now,
    tick: () => change.elapsed?.() ?? 0,
    inspect(requested, timeout) {
      assert.deepEqual(requested, ids);
      assert.ok(timeout > 0 && timeout <= 2000);
      calls.push("inspect");
      const rows = ids.map((id, i) => ({
        id, image: `sha256:${id}`, name: `/${run}-${["corten", "upstream", "k6"][i]}`,
        owner: run, pid: 100 + i, startedAt, running: true, paused: false, restarting: false,
        oomKilled: false, restarts: 0, cpuQuota: quotas[i] * 1e9, cpuset: cpus[i], memory: memory[i],
      }));
      change.inspect?.(rows, ++inspections);
      return rows;
    },
    read(path) {
      if (path === "/sys/devices/system/cpu/online") { placement++; return "0-31\n"; }
      const cpu = /^\/sys\/devices\/system\/cpu\/cpu(\d+)\/topology\/thread_siblings_list$/.exec(path)?.[1];
      if (cpu !== undefined) return change.sibling?.(cpu, placement) ?? `${cpu}\n`;
      if (path === "/sys/fs/cgroup/system.slice/memory.max") return change.parentMemory ?? "max\n";
      const member = /^\/proc\/(10[0-2])\/cgroup$/.exec(path);
      if (member) {
        const i = Number(member[1]) - 100;
        return change.membership?.(i) ?? `0::${paths[i]}\n`;
      }
      const events = paths.findIndex(cgroup => path === `/sys/fs/cgroup${cgroup}/cgroup.events`);
      if (events >= 0) return change.events?.(events) ?? "populated 1\nfrozen 0\n";
      const i = paths.findIndex(cgroup => path === `/sys/fs/cgroup${cgroup}/memory.max`);
      assert.ok(i >= 0, "unexpected read");
      return change.memory?.(i) ?? `${memory[i]}\n`;
    },
    observeCpu(id, pid) {
      const i = ids.indexOf(id), path = paths[i];
      calls.push(roles[i]);
      assert.equal(pid, 100 + i);
      const sample = {
        startedAt: now, finishedAt: now, pid, path,
        mount: "41 20 0:32 / /sys/fs/cgroup rw - cgroup2 cgroup rw",
        membershipBefore: `0::${path}\n`, membershipAfter: `0::${path}\n`,
        eventsBefore: "populated 1\nfrozen 0\n", eventsAfter: "populated 1\nfrozen 0\n",
        effectiveCpus: `${cpus[i]}\n`,
        quotas: [{ path, cpuMax: `${quotas[i] * 100_000} 100000\n` },
          { path: "/system.slice", cpuMax: "max 100000\n" }, { path: "/", cpuMax: null }],
      };
      change.sample?.(sample, i);
      return sample;
    },
  };
  return { io, calls };
}

for (const width of [1, 8]) test(`the ${width}-vCPU pilot checks all three exact live cgroups`, () => {
  const { io, calls } = fixture(width);
  const proof = observePilotCgroups(width, run, ids, io);
  assert.deepEqual(calls, ["inspect", ...roles, "inspect"]);
  assert.equal(proof.applicationVcpus, width);
  assert.deepEqual(Object.keys(proof.participants), roles);
  assert.equal(proof.participants.application.cpuset, width === 1 ? "24" : "24-31");
  assert.equal(proof.participants.upstream.cpuQuota, 2e9);
  assert.equal(proof.participants.generator.cpuQuota, 20e9);
  assert.equal(proof.participants.generator.image, `sha256:${ids[2]}`);
  assert.equal(proof.participants.generator.memoryLimits[0].maximum, String(2048 * mib));
  assert.equal(proof.placement.roleCpus.application.length, 8);
});

test("wrong widths and ambiguous ID sets refuse before Docker", () => {
  const { io, calls } = fixture(1);
  assert.throws(() => observePilotCgroups(4, run, ids, io), /1 or 8/);
  assert.throws(() => observePilotCgroups(1, run, ["named-app", ...ids.slice(1)], io), /exact container IDs/);
  assert.throws(() => observePilotCgroups(1, run, [ids[0], ids[0], ids[2]], io), /exact container IDs/);
  assert.throws(() => observePilotCgroups(1, "other", ids, io), /Catalog run ID/);
  assert.deepEqual(calls, []);
});

test("a foreign, wrong-role, misconfigured or unhealthy opening refuses before cgroup reads", () => {
  for (const change of [
    row => { row.owner = "other"; }, row => { row.name = `/${run}-k6`; },
    row => { row.cpuQuota = 2e9; }, row => { row.memory = 512 * mib; },
    row => { row.cpuset = "25"; }, row => { row.paused = true; }, row => { row.oomKilled = true; },
    row => { row.restarts = 1; }, row => { row.startedAt = "unknown"; },
    row => { row.startedAt = "2026-12-09T00:01:00.000Z"; },
  ]) {
    const { io, calls } = fixture(1, { inspect: rows => change(rows[0]) });
    assert.throws(() => observePilotCgroups(1, run, ids, io), /application container does not match/);
    assert.deepEqual(calls, ["inspect"]);
  }
});

test("Docker configuration cannot hide effective CPU, shared quotas, frozen cgroups or wrong hard memory", () => {
  for (const change of [
    { sample: (s, i) => { if (i === 2) s.effectiveCpus = "4-22\n"; }, role: "generator" },
    { sample: (s, i) => { if (i === 1) s.quotas[1].cpuMax = "1000000 100000\n"; }, role: "upstream" },
    { sample: (s, i) => { if (i === 1) s.quotas[0].cpuMax = "100000 100000\n"; }, role: "upstream" },
    { sample: (s, i) => { if (i === 0) s.eventsAfter = "populated 1\nfrozen 1\n"; }, role: "application" },
    { parentMemory: "4294967296\n", role: "application" },
    { memory: i => i === 2 ? "max\n" : undefined, role: "generator" },
  ]) {
    const { io } = fixture(8, change);
    assert.throws(() => observePilotCgroups(8, run, ids, io), new RegExp(`${change.role} pilot cgroup differs`));
  }
});

test("CPU topology or the exact attempt changing during observation refuses", () => {
  const swapped = { inspect: (rows, n) => { if (n === 2) rows[2].pid++; } };
  assert.throws(() => observePilotCgroups(1, run, ids, fixture(1, swapped).io), /container attempts changed/);
  const sibling = (cpu, turn) => turn >= 3 && (cpu === "24" || cpu === "25") ? "24-25\n" : undefined;
  assert.throws(() => observePilotCgroups(1, run, ids, fixture(1, { sibling }).io), /CPU placement changed/);
});

test("memory must be read before the closing PID membership observation", () => {
  let moved = false;
  const { io } = fixture(1, {
    memory: i => { if (i === 0) moved = true; },
    membership: i => i === 0 && moved ? "0::/system.slice/other.scope\n" : undefined,
  });
  assert.throws(() => observePilotCgroups(1, run, ids, io), error =>
    /application pilot cgroup differs/.test(error.message) && /PID cgroup membership differs/.test(error.cause?.message));
});

test("the cgroup must still be unfrozen after memory is read", () => {
  const { io } = fixture(1, { events: i => i === 0 ? "populated 1\nfrozen 1\n" : undefined });
  assert.throws(() => observePilotCgroups(1, run, ids, io), error =>
    /application pilot cgroup differs/.test(error.message) && /not observed unfrozen/.test(error.cause?.message));
});

test("a wall-clock rollback does not admit a sample older than the container", () => {
  const earlier = Date.parse(startedAt) - 10;
  let reads = 0;
  const { io } = fixture(1, {
    now: () => { reads++; return reads >= 2 && reads <= 5 ? earlier : now; },
    sample: s => { s.startedAt = earlier; s.finishedAt = earlier; },
  });
  assert.throws(() => observePilotCgroups(1, run, ids, io), error =>
    /application pilot cgroup differs/.test(error.message) && /outside active lifetime/.test(error.cause?.message));
});

test("the closing Docker command is not started after the observation bound", () => {
  let elapsed = 0;
  const { io, calls } = fixture(1, {
    elapsed: () => elapsed,
    sample: (_, i) => { if (i === 2) elapsed = 2000; },
  });
  assert.throws(() => observePilotCgroups(1, run, ids, io), /pilot observation expired/);
  assert.deepEqual(calls, ["inspect", ...roles]);
});
