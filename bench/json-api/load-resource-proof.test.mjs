import assert from "node:assert/strict";
import test from "node:test";
import { inspect } from "node:util";
import { acquireLoadResources, clockDelta, LoadProcessAbsentBeforeRead, LoadProcessExited, LoadResourceLifetimeEnded, loadResourceCaptureSchema, loadResourceFirstSlot, loadResourceInterval, pairedLoadClock, replayLoadResources, replayScheduledLoadResources } from "./load-resource-proof.mjs";

const id = "a".repeat(64), pid = 42, path = `/system.slice/docker-${id}.scope`;
const mount = "36 27 0:29 / /sys/fs/cgroup rw,nosuid,nodev,noexec,relatime - cgroup2 cgroup rw";
const epoch = Date.parse("2026-11-24T23:00:00Z"), stamp = (ms) => new Date(epoch + ms).toISOString();
const stat = (ticks = "1234", state = "S") => `${pid} (a name with ) a paren) ${state} ${Array(18).fill(0).join(" ")} ${ticks} 0\n`;
function capture(sequence, edits = {}) {
  const slot = 100 + sequence * 1000, clocks = [slot + 1, slot + 3], calls = [];
  let member = 0, tick = 0, proc = 0, group = 0, mounted = 0, live = 0, openProc = false, openGroup = false;
  const source = {
    clock() {
      assert.ok(!openProc && !openGroup);
      const n = clocks.shift(); calls.push("clock");
      if (edits.clock) return edits.clock();
      return { at: epoch + n, monotonic: n + (!clocks.length ? edits.clockStep ?? 0 : 0) };
    },
    withProcess(value, body) {
      assert.equal(value, pid); openProc = true;
      try { return body({
        identity() { return proc++ && edits.processObject || "1:2"; },
        read(name) {
          assert.ok(openProc); calls.push(name);
          if (name === "stat" && edits.statFault?.(tick)) { tick++; throw edits.statFault(tick - 1); }
          if (name === "stat") return tick++ ? edits.statAfter ?? stat() : edits.statBefore ?? stat();
          assert.equal(name, "cgroup");
          return `0::${member++ ? edits.pathAfter ?? path : edits.pathBefore ?? path}\n`;
        },
      }); } finally { openProc = false; }
    },
    withGroup(parts, body) {
      assert.ok(openProc && !openGroup); openGroup = true;
      assert.deepEqual(parts, path.slice(1).split("/"));
      try { return body({
        mount() { return mounted++ ? edits.mountAfter ?? mount : edits.mountBefore ?? mount; },
        identity() { return group++ && edits.groupObject || "3:4"; },
        read(name) {
          assert.ok(openGroup); calls.push(name);
          if (edits.groupFault?.[name]) throw edits.groupFault[name];
          if (name === "cgroup.events") return live++ ? edits.eventsAfter ?? "populated 1\nfrozen 0\n" : "populated 1\nfrozen 0\n";
          if (name === "cpu.stat") return edits.cpu ?? `usage_usec ${1000 + sequence * 250000}\nuser_usec 10\n`;
          if (name === "memory.current") return edits.memory ?? "10485760\n";
          assert.equal(name, "memory.stat");
          return edits.file ?? "anon 1024\ninactive_file 2097152\n";
        },
      }); } finally { openGroup = false; }
    },
  };
  const row = acquireLoadResources({ id, pid, sequence }, source);
  assert.deepEqual(calls, ["clock", "stat", "cgroup", "cgroup.events", "cpu.stat", "memory.current", "memory.stat", "cgroup.events", "stat", "cgroup", "clock"]);
  return row;
}
function fixture(terminalMs = 3500) {
  return { id, pid, startedAt: stamp(0), finishedAt: stamp(terminalMs), memoryBytes: 32 * 2 ** 20, quota: 4,
    plan: { firstAt: epoch + 100, count: 4 } };
}
const samples = () => Array.from({ length: 4 }, (_, i) => capture(i));

test("a descheduled clock read is resampled without allowing an actual clock step", () => {
  const previous = { at: epoch, monotonic: 0 };
  // Date.now read at +10 ms, then a pause before reading performance.now.
  assert.throws(() => clockDelta(previous, { at: epoch + 10, monotonic: 18 }), /clock discontinuity/);
  const walls = [epoch + 10, epoch + 20], monotonic = [10, 18, 20, 20.25];
  const next = pairedLoadClock(() => walls.shift(), () => monotonic.shift());
  assert.deepEqual(next, { at: epoch + 20, monotonic: 20.25 });
  assert.equal(clockDelta(previous, next), 21_000_000n);

  const stepped = [30, 30.25];
  assert.throws(() => clockDelta(next, pairedLoadClock(() => epoch + 50, () => stepped.shift())), /clock discontinuity/);
  let count = 0;
  assert.throws(() => pairedLoadClock(() => epoch + 10 * (count - 1), () => 10 * count++), /clock pairing unavailable/);
  assert.equal(count, 6);
});

test("an accepted bracket preserves a clock step the original two reads would reject", () => {
  const pair = (wall, ...monotonic) => pairedLoadClock(() => wall, () => monotonic.shift());
  const start = pair(epoch, 0, 1);
  assert.equal(clockDelta(start, pair(epoch + 9, 10.75, 10.75)), 10_000_000n);
  // The original readings differ by 2.25 ms. Recentering the first endpoint
  // would bring the same stepped clock below the existing 2 ms ceiling.
  assert.throws(() => clockDelta(start, pair(epoch + 12, 10.75, 10.75)), /clock discontinuity/);
});

test("the first acquisition cannot discard a clock step when retrying a wide bracket", () => {
  const first = (actual) => {
    const wall = [epoch, epoch + actual], monotonic = [0, 8, 8, 8.25];
    return pairedLoadClock(() => wall.shift(), () => monotonic.shift());
  };
  assert.deepEqual(first(8), { at: epoch + 8, monotonic: 8.25 });
  assert.throws(() => first(58), /clock discontinuity/);
  assert.throws(() => first(-42), /clock discontinuity/);
});

test("a retried closing read cannot hide a step between the opening and closing reads", () => {
  const sample = (wideAt, endAt) => {
    const wall = [epoch, epoch + wideAt, epoch + endAt];
    const monotonic = [1000, 1000, 1010, 1018, 1020.5, 1021];
    return capture(0, { clock: () => pairedLoadClock(() => wall.shift(), () => monotonic.shift()) });
  };
  const { begin, end } = sample(13, 21);
  assert.equal(JSON.stringify({ begin, end }), JSON.stringify({
    begin: { at: epoch, monotonic: 1000 }, end: { at: epoch + 21, monotonic: 1021 },
  }));
  // The accepted close is within 2 ms, but the discarded one cannot be:
  // its wall clock moved 21 ms while its monotonic bracket allows at most 18 ms.
  assert.throws(() => sample(21, 23), /clock discontinuity/);
});

test("a wall step cannot escape one endpoint of a neighboring acquisition after a retry", () => {
  function row(sequence, wall, mono) {
    return capture(sequence, { clock: () => pairedLoadClock(() => epoch + wall.shift(), () => mono.shift()) });
  }
  const previous = row(0, [101, 102, 111], [101, 101, 102, 110, 111, 111]);
  const next = (step) => row(1, [1101 + step, 1103 + step], [1101, 1101, 1103, 1104]);
  assert.equal(loadResourceInterval(previous, next(0)).delta, 250_000);
  assert.throws(() => loadResourceInterval(previous, next(3)), /clock discontinuity/);
  const saved = JSON.parse(JSON.stringify([previous, next(3)]));
  assert.equal(loadResourceInterval(...saved).delta, 250_000);
  // The next opening still agrees with the wider close, but the next closing
  // reading exceeds its range even though the retained point is within 2 ms.
  const earlier = row(0, [100, 101, 111], [100, 100, 102, 110, 111, 111]);
  const later = (step) => row(1, [1101, 1103 + step], [1101, 1101, 1103, 1104]);
  assert.equal(loadResourceInterval(earlier, later(0)).delta, 250_000);
  assert.throws(() => loadResourceInterval(earlier, later(3)), /clock discontinuity/);
  assert.equal(loadResourceInterval(...JSON.parse(JSON.stringify([earlier, later(3)]))).delta, 250_000);
});

test("saved load resource identities refuse mismatches without quoting the changed cgroup path", () => {
  const secret = "SAVEDCGROUPCANARY", changed = `/${secret}${path}`;
  const rows = samples();
  rows[1].after.path = changed;
  const safe = (message) => (error) => error.message === message && !inspect(error).includes(secret);
  assert.throws(() => replayLoadResources(rows, fixture()), safe("load process/cgroup identity or population changed during acquisition"));
  rows[1].before.path = changed;
  assert.throws(() => replayLoadResources(rows, fixture()), safe("load process/cgroup identity changed between acquisitions"));
});

test("delayed transport retains all fully in-lifetime acquisitions, including the CPU anchor's memory", () => {
  const rows = samples(), bounds = fixture(), steady = replayLoadResources(rows, bounds);
  const received = rows.map((row) => ({ deliveredAfterExit: stamp(3620), row: JSON.parse(JSON.stringify(row)) }));
  assert.deepEqual(replayLoadResources(received.map(({ row }) => row), bounds), steady);
  assert.deepEqual(steady, { samples: 4, cpuIntervals: 3, memMaxBytes: 8 * 2 ** 20,
    cpuMaxPctUpper: 250000 / 9970, loadHasHeadroom: true });
  rows[0].memoryCurrent += 2 ** 20;
  assert.equal(replayLoadResources(rows, bounds).memMaxBytes, 9 * 2 ** 20);
  rows[1].usageUsec = rows[0].usageUsec + 4 * 80 * 9970;
  rows[2].usageUsec = rows[3].usageUsec = rows[1].usageUsec;
  assert.equal(replayLoadResources(rows, bounds).cpuMaxPctUpper, 320);
  assert.equal(replayLoadResources(rows, bounds).loadHasHeadroom, false);
  rows.slice(1).forEach((row) => { row.usageUsec--; });
  assert.equal(replayLoadResources(rows, bounds).loadHasHeadroom, true);
});

test("nanosecond lifetime contains the complete acquisition, not merely its start or receipt", () => {
  const rows = samples(), bounds = fixture();
  assert.throws(() => replayLoadResources(rows, { ...bounds, startedAt: stamp(101).replace("Z", "000001Z") }), /outside container lifetime/);
  assert.throws(() => replayLoadResources(rows, { ...bounds, finishedAt: stamp(3103).replace("Z", "999999Z") }), /outside container lifetime/);
  assert.equal(replayLoadResources(rows, { ...bounds, finishedAt: stamp(3104) }).samples, 4);
  const late = samples();
  for (const x of [late[3].begin, late[3].end]) { x.at += 600; x.monotonic += 600; }
  assert.throws(() => replayLoadResources(late, bounds), /outside container lifetime/);
});

test("all scheduled observations and both coverage edges are mandatory", () => {
  const rows = samples(), bounds = fixture();
  assert.throws(() => replayLoadResources(rows.slice(1), bounds), /missing or extra/);
  assert.throws(() => replayLoadResources([rows[0], rows[0], ...rows.slice(2)], bounds), /duplicate, missing or unordered/);
  assert.throws(() => replayLoadResources(rows.toReversed(), bounds), /duplicate, missing or unordered/);
  assert.throws(() => replayLoadResources(rows, { ...bounds, plan: { ...bounds.plan, firstAt: epoch + 110 } }), /outside scheduled slot/);
  assert.throws(() => replayLoadResources(rows, { ...bounds, startedAt: stamp(-4900) }), /uncovered load resource start/);
  assert.throws(() => replayLoadResources(rows, fixture(8102)), /uncovered load resource finish/);
  const overlap = samples();
  overlap[0].end = { at: epoch + 1099, monotonic: 1099 };
  overlap[1].begin = { at: epoch + 1100, monotonic: 1100 };
  assert.throws(() => replayLoadResources(overlap, bounds), /overlapping/);
});

test("six probe samples cover a nine-second participant, not twelve seconds", () => {
  const rows = Array.from({ length: 6 }, (_, i) => capture(i));
  const bounds = fixture(9000);
  bounds.plan.count = rows.length;
  assert.equal(replayLoadResources(rows, bounds).samples, 6);
  assert.throws(() => replayLoadResources(rows, { ...bounds, finishedAt: stamp(12000) }),
    /uncovered load resource finish/);
});

test("scheduled resource replay derives mandatory slots from Docker, not the submitted count", () => {
  const start = stamp(0).replace("Z", "000001Z");
  const life = { containerId: id, startedAt: start, finishedAt: stamp(5500) };
  const budget = { memoryBytes: 32 * 2 ** 20, quota: 4 };
  assert.equal(loadResourceFirstSlot(start), epoch + 1001);
  const rows = Array.from({ length: 5 }, (_, i) => {
    const row = capture(i);
    for (const clock of [row.begin, row.end]) { clock.at += 901; clock.monotonic += 901; }
    return row;
  });
  const captureEvidence = { schema: loadResourceCaptureSchema, live: { id, pid, startedAt: start }, rows };
  const replay = (r, overrides = {}) => replayScheduledLoadResources({ ...captureEvidence, rows: r }, { ...life, ...overrides }, budget);
  assert.throws(() => replay(rows.slice(0, 4), { finishedAt: [life.finishedAt] }), /RFC3339 nanosecond event timestamp required/);
  assert.equal(replay(rows.slice(0, 4)).samples, 4, "terminal partial slot without a sample");
  assert.equal(replay(rows).samples, 5, "terminal partial slot with a complete bracket");
  assert.throws(() => replay(rows.slice(0, 3)), /scheduled load resource coverage/);
  assert.throws(() => replay(rows.slice(1)), /duplicate, missing or unordered/);
  assert.throws(() => replay(rows, { finishedAt: stamp(5001) }), /scheduled load resource coverage/);
  assert.throws(() => replay(rows, { finishedAt: stamp(5002) }), /outside container lifetime/);
  assert.throws(() => replay(rows, { containerId: "b".repeat(64) }), /live resource observation differs/);
  assert.throws(() => replay(rows, { startedAt: stamp(0) }), /live resource observation differs/);
});

test("missing, zero, at-budget, reset, and inconsistent clock evidence cannot qualify", () => {
  for (const [edits, message] of [
    [{ cpu: "user_usec 10\n" }, /missing\/malformed.*usage_usec/],
    [{ cpu: "usage_usec 1\nusage_usec 2\n" }, /missing\/malformed.*usage_usec/],
    [{ memory: "" }, /missing\/malformed.*memory.current/],
    [{ file: "anon 1024\n" }, /missing\/malformed.*inactive_file/],
    [{ eventsAfter: "populated 1\npopulated 0\n" }, /not populated/],
    [{ clockStep: 20 }, /clock discontinuity/],
  ]) assert.throws(() => capture(0, edits), message);
  const zero = [capture(0, { memory: "0\n" }), ...samples().slice(1)];
  for (const x of [zero[0].begin, zero[0].end]) { x.at += 386; x.monotonic += 386; }
  assert.throws(() => replayLoadResources(zero, fixture()), /memory missing\/at budget/);
  assert.throws(() => replayLoadResources(samples(), { ...fixture(), memoryBytes: 8 * 2 ** 20 }), /memory missing\/at budget/);
  const rows = samples();
  rows[1].usageUsec = 0;
  assert.throws(() => replayLoadResources(rows, fixture()), /reset CPU counter/);
  const idle = samples(); idle.forEach((r) => { r.usageUsec = 1000; });
  assert.equal(replayLoadResources(idle, fixture()).cpuMaxPctUpper, 0, "zero CPU delta is a real idle interval");
});

test("a read is excused only when the same process ended during it", () => {
  const fault = (code) => Object.assign(new Error(`synthetic ${code}`), { code });
  const exited = (error) => error instanceof LoadProcessExited && error.processObject === "1:2" && error.startTicks === "1234";
  const zombie = stat("1234", "Z"), removed = fault("ENODEV"), unpopulated = "populated 0\n";
  assert.throws(() => capture(0, { statAfter: zombie }), exited, "exit after the counters were read");
  for (const statAfter of [zombie, stat("1234", "X")]) {
    assert.throws(() => capture(0, { groupFault: { "cpu.stat": removed }, statAfter }), exited, "cgroup removed");
    assert.throws(() => capture(0, { eventsAfter: unpopulated, statAfter }), exited, "cgroup emptied");
  }
  for (const code of ["ENOENT", "ESRCH"])
    assert.throws(() => capture(0, { groupFault: { "memory.stat": removed }, statFault: (n) => n === 1 && fault(code) }), exited, "process reaped");
  // The process is alive, is another process, or cannot be judged: the first failure stands.
  for (const edits of [{ statAfter: stat() }, { statAfter: stat("1235", "Z") }, { statFault: (n) => n === 1 && fault("EIO") }]) {
    assert.throws(() => capture(0, { groupFault: { "cpu.stat": removed }, ...edits }), (error) => error === removed);
    assert.throws(() => capture(0, { eventsAfter: unpopulated, ...edits }), (error) => error.constructor === LoadResourceLifetimeEnded);
  }
  // An exit does not excuse a counter that was read and is wrong.
  assert.throws(() => capture(0, { cpu: "user_usec 10\n", statAfter: zombie }), /missing\/malformed.*usage_usec/);
  for (const code of ["ENOENT", "ESRCH"])
    assert.throws(() => capture(0, { statFault: (n) => n === 0 && fault(code) }), LoadProcessAbsentBeforeRead);
  assert.throws(() => capture(0, { statFault: (n) => n === 0 && fault("EIO") }), /synthetic EIO/);
});

test("refuses PID reuse, process movement, cgroup replacement and an unrelated container", () => {
  for (const [edits, message] of [
    [{ statAfter: stat("1235") }, /identity or population changed/],
    [{ statBefore: stat("1234", "Z") }, /process identity unavailable/],
    [{ processObject: "1:3" }, /identity or population changed/],
    [{ pathAfter: `/other/${id}` }, /identity or population changed/],
    [{ pathBefore: "/system.slice/" + "b".repeat(64) }, /exact container/],
    [{ pathBefore: `/system.slice/../${id}` }, /invalid load cgroup path/],
    [{ groupObject: "3:5" }, /identity or population changed/],
    [{ mountBefore: mount.replace(" / /sys", " /private /sys") }, /full cgroup v2 mount/],
    [{ mountAfter: mount.replace("36 27", "38 27") }, /identity or population changed/],
  ]) assert.throws(() => capture(0, edits), message);
  assert.throws(() => replayLoadResources(samples(), { ...fixture(), id: "b".repeat(64) }), /exact container/);
  assert.throws(() => replayLoadResources(samples(), { ...fixture(), pid: 43 }), /identity or population missing/);
  const numericTicks = samples();
  numericTicks[0].before.startTicks = numericTicks[0].after.startTicks = 1234;
  assert.throws(() => replayLoadResources(numericTicks, fixture()), /identity or population missing/);
  for (const identity of [{ startTicks: "1235" }, { groupObject: "3:5" }, { path: `/other/${id}` }]) {
    const rows = samples();
    Object.assign(rows[1].before, identity); Object.assign(rows[1].after, identity);
    assert.throws(() => replayLoadResources(rows, fixture()), /changed between acquisitions/);
  }
});
