import assert from "node:assert/strict";
import test from "node:test";
import { observeTopology } from "./multicore/topology.mjs";

const id = "a".repeat(64), image = `sha256:${"b".repeat(64)}`;
const path = `/system.slice/docker-${id}.scope`, scope = `/sys/fs/cgroup${path}`, member = `0::${path}\n`;
const memory = 2 ** 30, pid = 190;

function fixture(vcpus = 2, workers = 0) {
  const cpuset = vcpus === 1 ? "4" : `4-${3 + vcpus}`;
  const expected = { id, image, vcpus, cpuset, memory, workers };
  const opening = [id, image, 0, pid, true, "2026-12-04T20:00:00Z"];
  const pids = Array.from({ length: workers + 1 }, (_, i) => pid + i), tids = [];
  const files = new Map([
    [`${scope}/memory.max`, `${memory}\n`],
    ["/sys/fs/cgroup/system.slice/memory.max", "max\n"],
    [`${scope}/cgroup.procs`, `${pids.join("\n")}\n`],
  ]);
  const lists = new Map([[scope, [{ isDirectory: () => false }]]]);
  const rawCpu = { mount: "32 19 0:28 / /sys/fs/cgroup rw - cgroup2 cgroup rw", path, pid,
    membershipBefore: member, membershipAfter: member, eventsBefore: "populated 1\n", eventsAfter: "populated 1\n",
    effectiveCpus: cpuset,
    quotas: [{ path, cpuMax: `${vcpus * 100000} 100000\n` }, { path: "/system.slice", cpuMax: "max 100000\n" }, { path: "/", cpuMax: null }],
  };
  function stat(tid, parent, ticks = 456) {
    return `${tid} (server) S ${Array.from({ length: 49 }, (_, i) => i === 0 ? parent : i === 18 ? ticks : 0).join(" ")}\n`;
  }
  for (const p of pids) {
    const base = `/proc/${p}`, parent = p === pid ? 10 : pid;
    files.set(`${base}/stat`, stat(p, parent));
    files.set(`${base}/cgroup`, member);
    lists.set(`${base}/task`, [String(p), String(1000 + p)]);
    for (const tid of [p, p + 1000]) {
      tids.push(tid);
      const task = `${base}/task/${tid}`;
      files.set(`${task}/stat`, stat(tid, parent));
      files.set(`${task}/status`, `Name:\tserver\nTgid:\t${p}\nCpus_allowed_list:\t${cpuset}\n`);
      files.set(`${task}/cgroup`, member);
    }
  }
  files.set(`${scope}/cgroup.threads`, `${tids.join("\n")}\n`);
  const io = {
    inspect(requested) { assert.equal(requested, id); return [...opening]; },
    observeCpu(requested, process) {
      assert.equal(requested, id); assert.equal(process, pid);
      const now = Date.now();
      return { ...structuredClone(rawCpu), startedAt: now, finishedAt: now };
    },
    read(name) { assert.ok(files.has(name), "unexpected test file"); return files.get(name); },
    list(name) { assert.ok(lists.has(name), "unexpected test directory"); return lists.get(name); },
  };
  return { expected, opening, rawCpu, files, lists, io, stat };
}

test("accepts one process and cluster primary plus workers across all four app widths", () => {
  for (const n of [1, 2, 4, 8]) for (const workers of [0, n]) {
    const f = fixture(n, workers), observed = observeTopology(f.expected, f.io);
    assert.equal(observed.primary, pid);
    assert.equal(observed.image, image);
    assert.equal(observed.processes.length, workers + 1);
    assert.ok(observed.processes.every(process => process.threads.length === 2));
  }
});

for (const [label, change, refusal] of [
  ["wrong image", f => { f.opening[1] = `sha256:${"c".repeat(64)}`; }, /identity differs/],
  ["wrong CPU count", f => { f.expected.cpuset = "4"; }, /CPU set width/],
  ["kernel quota is not the requested budget", f => { f.rawCpu.quotas[0].cpuMax = "100000 100000\n"; }, /quota differs/],
  ["parent CPU ceiling", f => { f.rawCpu.quotas[1].cpuMax = "100000 100000\n"; }, /parent quota restricts/],
  ["delegated root with its own bandwidth control", f => { f.rawCpu.quotas[2].cpuMax = "max 100000\n"; }, /root unexpectedly has cpu.max/],
  ["looser memory cap", f => f.files.set(`${scope}/memory.max`, "max\n"), /aggregate app memory/],
  ["parent memory ceiling", f => f.files.set("/sys/fs/cgroup/system.slice/memory.max", "2147483648\n"), /parent cgroup/],
  ["nested app cgroup", f => f.lists.set(scope, [{ isDirectory: () => true }]), /nested app cgroups/],
  ["unaccounted process", f => f.files.set(`${scope}/cgroup.procs`, `${pid}\n300\n`), /app process count/],
  ["wrong worker parent", f => f.files.set(`/proc/${pid + 1}/stat`, f.stat(pid + 1, 10)), /worker parent/],
  ["thread on a wrong CPU", f => f.files.set(`/proc/${pid}/task/${1000 + pid}/status`, `Tgid:\t${pid}\nCpus_allowed_list:\t4-6\n`), /thread affinity/],
  ["unaccounted thread", f => f.files.set(`${scope}/cgroup.threads`, `${f.files.get(`${scope}/cgroup.threads`)}1500\n`), /unaccounted thread/],
  ["main thread reused", f => f.files.set(`/proc/${pid}/task/${pid}/stat`, f.stat(pid, 10, 789)), /main thread identity/],
]) {
  test(`refuses ${label}`, () => {
    const f = fixture(2, label === "wrong worker parent" ? 2 : 0);
    change(f);
    assert.throws(() => observeTopology(f.expected, f.io), refusal);
  });
}

test("refuses a kernel-valid CPU scope rebound to a different container attempt", () => {
  const f = fixture();
  let reads = 0;
  f.io.inspect = () => reads++ ? [...f.opening.slice(0, 5), "2026-12-04T20:00:30Z"] : f.opening;
  assert.throws(() => observeTopology(f.expected, f.io), /attempt changed/);
});

test("refuses a replacement thread between otherwise valid samples", () => {
  const f = fixture();
  const thread = `/proc/${pid}/task/${1000 + pid}/stat`, read = f.io.read;
  let reads = 0;
  f.io.read = name => name === thread && reads++ ? f.stat(1000 + pid, 10, 789) : read(name);
  assert.throws(() => observeTopology(f.expected, f.io), /topology changed/);
});
