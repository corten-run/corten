// Standalone Fullstack perf and count cases, registered by round.test.mjs.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { EventEmitter } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";
import { acknowledgments, countRow, measurePerfCounts, parsePerCpuCounts, parsePerfCounts, passEvents, perfCountArgs, perfProbeArgs, PROBE_SETS, probeVerdict, runBounded, selectedCpus, UnconfirmedPerf } from "./count-perf.mjs";

test("count.mjs has perf watch the app's pinned cores on a bench host, and every core elsewhere", () => {
  const cpus = (/** @type {Record<string, string>} */ env) => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify([a.countCpus, a.appCpus]))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...process.env, BENCH_APP_CPUS: "", ...env } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  // The cores perf watches are the ones Docker pins the app to.
  assert.deepEqual(cpus({ BENCH_APP_CPUS: "1" }), [["-C", "1"], ["--cpuset-cpus", "1"]]);
  assert.deepEqual(cpus({ BENCH_APP_CPUS: "1-2" }), [["-C", "1-2"], ["--cpuset-cpus", "1-2"]]);
  assert.deepEqual(cpus({})[0], ["-a"]);
});

test("count.mjs counts user and kernel instructions in two perf sessions, never in one (#2151)", () => {
  // Each session starts with its events disabled and takes enable and disable on its control
  // descriptor, acknowledging each, so a count knows perf counted over its whole load (#2183).
  const control = ["--delay=-1", "--control=fd:3,4"];
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("main")), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e",
    "cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u",
    "-G", "app.scope,app.scope,app.scope,app.scope",
  ]);
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("main", true)), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e", "instructions:u", "-G", "app.scope",
  ]);
  assert.deepEqual(perfCountArgs(["-C", "1"], "app.scope", passEvents("kernel")), [
    "stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", ...control, "-e", "instructions:k", "-G", "app.scope",
  ]);
  // The kernel pass already counts its one event: retrying it "with instructions only" is the same set.
  assert.deepEqual(passEvents("kernel", true), ["instructions:k"]);
  // Every set a count or its probe gives perf holds at most one of the two, and a list that holds both is refused.
  for (const set of [passEvents("main"), passEvents("main", true), passEvents("kernel"), ...PROBE_SETS]) {
    assert.ok(!(set.includes("instructions:u") && set.includes("instructions:k")), set.join(","));
  }
  assert.deepEqual(PROBE_SETS, [["instructions:u"], ["instructions:k"], passEvents("main")]);
  for (const both of [["instructions:u", "instructions:k"], ["instructions:k", "cycles:u", "instructions:u"]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", both), /instructions:u and instructions:k in one session/);
    assert.throws(() => perfProbeArgs(["-C", "1"], both), /instructions:u and instructions:k in one session/);
  }
  // The list is checked as perf reads it once joined: an entry that holds a comma is two events.
  for (const joined of [["instructions:u,instructions:k"], ["cycles:u,cycles:k", "instructions:u,instructions:k"], ["instructions:k, instructions:u"]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", joined), /instructions:u and instructions:k in one session/, joined.join("|"));
    assert.throws(() => perfProbeArgs(["-C", "1"], joined), /instructions:u and instructions:k in one session/, joined.join("|"));
  }
  // Anything but the three sets a count gives perf, exactly as it gives them, is refused.
  for (const other of [["instructions:u "], [" instructions:k"], ["instructions:u", "cycles:k"], ["cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u"], [...passEvents("main")].reverse(), [], ["instructions:u", "instructions:u"], "instructions:u", [1]]) {
    assert.throws(() => perfCountArgs(["-C", "1"], "app.scope", /** @type {any} */ (other)), /not one of the event sets a count gives it|not a list of event names/, JSON.stringify(other));
    assert.throws(() => perfProbeArgs(["-C", "1"], /** @type {any} */ (other)), /not one of the event sets a count gives it|not a list of event names/, JSON.stringify(other));
  }
  for (const set of PROBE_SETS) assert.doesNotThrow(() => perfProbeArgs(["-C", "1"], set));
  assert.throws(() => passEvents("both"), /unknown perf pass/);
  // The probe asks for a row a CPU (-A) as the count does, so it sees each row named as the count will (#2232).
  assert.deepEqual(perfProbeArgs(["-C", "1"], ["instructions:k"]), ["stat", "-C", "1", "-A", "-x", ",", "--log-fd", "1", "-e", "instructions:k", "--", "sleep", "1"]);
});

test("perf's CPUs are every CPU or a CPU list, so nothing else (another -e) reaches its arguments in a count or a probe", () => {
  // The positive forms: every CPU, one CPU, a range, a list of both.
  for (const cpus of [["-a"], ["-C", "1"], ["-C", "1-2"], ["-C", "0,2-3,7"]]) {
    assert.deepEqual(perfCountArgs(cpus, "app.scope", passEvents("kernel")).slice(1, 1 + cpus.length), cpus);
    assert.deepEqual(perfProbeArgs(cpus, ["instructions:k"]).slice(1, 1 + cpus.length), cpus);
  }
  // A CPU argument that carries another event, or anything but those forms, is refused before perf runs.
  for (const cpus of [
    ["-C", "1", "-e", "instructions:u"], ["-a", "-e", "instructions:u"], ["-e", "instructions:u"], ["-C", "1 -e instructions:u"],
    ["-C", "1,-e"], ["-C", "-e"], ["-C", ""], ["-C"], [], ["-C", "1", "-C", "2"], ["--cpu=1"], "-a", ["-C", 1], ["-a", "-a"],
  ]) {
    assert.throws(() => perfCountArgs(/** @type {any} */ (cpus), "app.scope", passEvents("kernel")), /not -a or -C with a CPU list/, JSON.stringify(cpus));
    assert.throws(() => perfProbeArgs(/** @type {any} */ (cpus), ["instructions:k"]), /not -a or -C with a CPU list/, JSON.stringify(cpus));
  }
});

// Constructed count rows, with the default cache name captured on perf 6.8.12 with -A (#2232).
const mainText = (cacheEvent = "L1-icache-load-misses [cpu]") => [
  "# started on bench host",
  "CPU1,12345,,instructions:u,app.scope,60000,100.00,",
  "CPU1,5678,,cycles:u,app.scope,60000,100.00,",
  "CPU1,0,,cycles:k,app.scope,60000,100.00,",
  `CPU1,87,,${cacheEvent},app.scope,60000,100.00,`,
].join("\n");
const userInstructions = "CPU1,12345,,instructions:u,app.scope,60000,100.00,";
const kernelInstructions = "CPU1,1234,,instructions:k,app.scope,60000,100.00,";
const pass = (text, requests = 10, failed = 0) => ({ counts: parsePerCpuCounts(text, [1]), requests, failed });
/** measurePerfCounts over perf rows of CPU 1, the CPU these counts give perf. */
const measure = (/** @type {any} */ collect, /** @type {any} */ warn, /** @type {any} */ expected = {}) => measurePerfCounts(collect, warn, { cpus: [1], ...expected });

test("count.mjs reads each count over its own pass's load", () => {
  // The two aliases captured on perf 6.8.12, with and without -A, and the name as asked (constructed).
  for (const cacheEvent of ["L1-icache-load-misses [cpu]", "L1-icache-load-misses", "L1-icache-load-misses:u"]) {
    assert.deepEqual(countRow(pass(mainText(cacheEvent)), pass(kernelInstructions)), {
      requests: 10, failed: 0, kernelPass: { requests: 10, failed: 0 }, userPerRequest: 1235, kernelPerRequest: 123,
      userCyclesPerRequest: 568, kernelCyclesPerRequest: 0, userL1iMissesPerRequest: 9,
      perfRunningPct: { "instructions:u": 100, "instructions:k": 100, "cycles:u": 100, "cycles:k": 100, "L1-icache-load-misses:u": 100 },
      perfDiagnostics: {},
    });
  }
  // Kernel instructions are divided by the kernel pass's requests, the rest by the main pass's.
  const row = countRow(pass(mainText(), 10, 1), pass(kernelInstructions, 2, 0));
  assert.deepEqual([row.requests, row.failed, row.kernelPass, row.userPerRequest, row.kernelPerRequest], [10, 1, { requests: 2, failed: 0 }, 1235, 617]);
});

test("a count's events are summed over each CPU perf was given, and kept only when every one of them counted with full coverage", () => {
  // perf 6.1's rows a CPU (`-A -x , -G`), as it printed them for a cgroup that ran on CPU 0 alone:
  // CPU 1's counter never ran, and perf still prints 100.00 for it, as its own total read 100% too.
  const real = [
    "CPU0,2166251060,,instructions:u,pt,900798000,100.00,,",
    "CPU1,<not counted>,,instructions:u,pt,0,100.00,,",
  ].join("\n");
  // Perf given CPU 0 alone: its one row, counted.
  assert.deepEqual(parsePerCpuCounts(real.split("\n")[0], [0]).get("instructions:u"), { count: 2166251060, runningPct: 100, error: null });
  assert.deepEqual(parsePerCpuCounts(real, [0, 1]).get("instructions:u"), { count: null, runningPct: 100, error: "CPU 1: <not counted>" });
  // Each CPU's count is summed; the percentage is the lowest CPU's.
  const two = (/** @type {string} */ second) => `CPU0,100,,instructions:k,app.scope,5000,100.00,,\n${second}`;
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,100.00,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 100, error: null });
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,40.00,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 40, error: null });
  for (const [text, cpus, error] of [
    // A CPU with a count and no running time, one with no row, one perf was not given, one twice.
    [two("CPU1,0,,instructions:k,app.scope,0,100.00,,"), [0, 1], "CPU 1: no running time, so perf is not shown to have counted there"],
    [two(""), [0, 1], "no row for CPU 1"],
    [two("CPU2,23,,instructions:k,app.scope,7000,100.00,,"), [0, 1], "a row for CPU 2, which perf was not given"],
    [two("CPU0,23,,instructions:k,app.scope,7000,100.00,,"), [0], "two rows for CPU 0"],
    // Counts whose sum is not exact.
    [two(`CPU1,${2 ** 53},,instructions:k,app.scope,7000,100.00,,`), [0, 1], "its CPUs' counts sum past 2^53 - 1"],
    // A percentage past 100, which the lowest of the CPUs' would otherwise read as 100, on either CPU.
    [two("CPU1,23,,instructions:k,app.scope,7000,101.00,,"), [0, 1], "CPU 1: running percentage 101.00 is outside 0 to 100"],
    [`CPU0,100,,instructions:k,app.scope,5000,100.01,,\nCPU1,23,,instructions:k,app.scope,7000,100.00,,`, [0, 1], "CPU 0: running percentage 100.01 is outside 0 to 100"],
    [two(`CPU1,23,,instructions:k,app.scope,7000,${"9".repeat(400)},,`), [0, 1], `CPU 1: running percentage ${"9".repeat(400)} is outside 0 to 100`],
    // Read from its digits, not its conversion: a hair above 100, or below it, converts to exactly 100.
    [two("CPU1,23,,instructions:k,app.scope,7000,100.000000000000001,,"), [0, 1], "CPU 1: running percentage 100.000000000000001 is outside 0 to 100"],
    [two("CPU1,23,,instructions:k,app.scope,7000,0100.0000000000000001,,"), [0, 1], "CPU 1: running percentage 0100.0000000000000001 is outside 0 to 100"],
    [two("CPU1,23,,instructions:k,app.scope,7000,99.99999999999999999,,"), [0, 1], "CPU 1: running percentage 99.99999999999999999 is below 100 but converts to 100"],
  ]) assert.equal(parsePerCpuCounts(/** @type {string} */ (text), /** @type {number[]} */ (cpus)).get("instructions:k")?.error, error, String(text));
  // The controls: exactly 100 however it is written, and a percentage below 100 kept as such.
  for (const text of ["100", "100.00", "0100.000", "100.000000000000000000"]) assert.deepEqual(parsePerCpuCounts(two(`CPU1,23,,instructions:k,app.scope,7000,${text},,`), [0, 1]).get("instructions:k"), { count: 123, runningPct: 100, error: null }, text);
  assert.deepEqual(parsePerCpuCounts(two("CPU1,23,,instructions:k,app.scope,7000,99.99,,"), [0, 1]).get("instructions:k"), { count: 123, runningPct: 99.99, error: null });
  // A total (no CPU column) is not a count's row at all.
  assert.equal(parsePerCpuCounts("123,,instructions:k,app.scope,7000,100.00,,", [1]).get("instructions:k"), undefined);
  // The row a count keeps from such a CPU is none: the counter is unusable and named.
  const row = countRow({ counts: parsePerCpuCounts(real.replaceAll("instructions:u", "instructions:k").replaceAll(",pt,", ",app.scope,"), [0, 1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(real.replaceAll("instructions:u", "instructions:k"), [0, 1]), requests: 10, failed: 0 });
  assert.equal(row.kernelPerRequest, null);
  assert.equal(row.perfDiagnostics["instructions:k"], "CPU 1: <not counted>");
});

// perf 6.8.12's rows under the count's own arguments (`-A -x , --log-fd 1 --delay=-1
// --control=fd:3,4 -e <set> -G <cgroup>` once an event, enabled and disabled on its control
// descriptor), captured for a cgroup that ran a loop on CPU 1. In this capture perf 6.8.12 omits the
// cache event's modifier and, with -A, adds its PMU's name in brackets (#2232).
const capturedMain = [
  "CPU1,3377767514,,cycles:u,system.slice/fix2232-load.scope,1003410720,100.00,,",
  "CPU1,10411677,,cycles:k,system.slice/fix2232-load.scope,1003410720,100.00,,",
  "CPU1,9950791311,,instructions:u,system.slice/fix2232-load.scope,1003410720,100.00,2.95,insn per cycle",
  "CPU1,168544,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,100.00,,",
].join("\n");
const capturedKernel = "CPU1,5867300,,instructions:k,system.slice/fix2232-load.scope,1002123385,100.00,,";
// The same, given CPUs 0 and 1: the cgroup never ran on CPU 0, so its counters never ran.
const capturedTwoCpus = [
  "CPU0,<not counted>,,cycles:u,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,3384523830,,cycles:u,system.slice/fix2232-load.scope,1005516174,100.00,,",
  "CPU0,<not counted>,,cycles:k,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,10837258,,cycles:k,system.slice/fix2232-load.scope,1005516174,100.00,,",
  "CPU0,<not counted>,,instructions:u,system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,9939947865,,instructions:u,system.slice/fix2232-load.scope,1005516174,100.00,2.94,insn per cycle",
  "CPU0,<not counted>,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,0,100.00,,",
  "CPU1,173282,,L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1005516174,100.00,,",
].join("\n");

test("a count reads perf's instruction-cache row by the name perf prints it with -A, and no other name (#2232)", async () => {
  const l1i = "L1-icache-load-misses:u";
  assert.deepEqual(parsePerCpuCounts(capturedMain, [1]).get(l1i), { count: 168544, runningPct: 100, error: null });
  const row = countRow({ counts: parsePerCpuCounts(capturedMain, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
  assert.deepEqual([row.userL1iMissesPerRequest, row.userPerRequest, row.kernelPerRequest, row.perfRunningPct[l1i], row.perfDiagnostics], [16854, 995079131, 586730, 100, {}]);
  // Through both passes, as count.mjs reads them.
  const measured = await measure((p) => ({ text: p === "main" ? capturedMain : capturedKernel, summary: countSummary(10) }), assert.fail);
  assert.equal(measured.userL1iMissesPerRequest, 16854);
  // None of these names is read as the event the kit asked for.
  for (const other of [
    "L1-icache-load-misses [cpu_core]", // constructed; v6.8 uses the slash form for hybrid PMUs
    "cpu_core/L1-icache-load-misses/", // v6.8 source: "%s/%s/"
    "cpu/L1-icache-load-misses/u", // captured on perf 6.8.12 when asked by this name
    "L1-dcache-load-misses [cpu]", "L1-icache-loads [cpu]", // other events, using v6.8's bracket form
  ]) {
    const text = capturedMain.replace("L1-icache-load-misses [cpu]", other);
    assert.equal(parsePerCpuCounts(text, [1]).get(l1i), undefined, other);
    const kept = countRow({ counts: parsePerCpuCounts(text, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
    assert.equal(kept.userL1iMissesPerRequest, null, other);
    assert.equal(kept.perfDiagnostics[l1i], "no perf row", other);
  }
  // 7e5996294's guarantee holds for the row read so: a CPU it was given that did not count, a CPU
  // with no row (CPU 0's dropped from the capture), a row with no running percentage (CPU 1's
  // emptied), and a CPU given the event twice, bare and with its PMU's name.
  assert.equal(parsePerCpuCounts(capturedTwoCpus, [0, 1]).get(l1i)?.error, "CPU 0: <not counted>");
  const noRow = capturedTwoCpus.split("\n").filter((l) => !l.startsWith("CPU0,<not counted>,,L1-icache")).join("\n");
  assert.equal(parsePerCpuCounts(noRow, [0, 1]).get(l1i)?.error, "no row for CPU 0");
  const noPct = capturedMain.replace("L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,100.00", "L1-icache-load-misses [cpu],system.slice/fix2232-load.scope,1003410720,");
  const unpct = countRow({ counts: parsePerCpuCounts(noPct, [1]), requests: 10, failed: 0 }, { counts: parsePerCpuCounts(capturedKernel, [1]), requests: 10, failed: 0 });
  assert.equal(unpct.userL1iMissesPerRequest, null);
  assert.equal(unpct.perfDiagnostics[l1i], "missing or invalid perf running percentage");
  const twice = `${capturedMain}\nCPU1,168544,,L1-icache-load-misses,system.slice/fix2232-load.scope,1003410720,100.00,,`;
  assert.equal(parsePerCpuCounts(twice, [1]).get(l1i)?.error, "two rows for CPU 1");
});

test("a count's CPUs are -C's list or every online CPU, and a count with none to read runs no load", async () => {
  assert.deepEqual(selectedCpus(["-C", "1"], undefined), [1]);
  assert.deepEqual(selectedCpus(["-C", "0,2-3,7"], undefined), [0, 2, 3, 7]);
  assert.deepEqual(selectedCpus(["-a"], "0-3\n"), [0, 1, 2, 3]);
  for (const [cpus, online] of [[["-a"], undefined], [["-a"], ""], [["-a"], "0-x"], [["-C", "3-1"], undefined], [["-C", "0-999999"], undefined], [["-C", "1", "-e", "x"], undefined]]) {
    assert.throws(() => selectedCpus(cpus, online), /cannot tell which CPUs perf counts on|not -a or -C with a CPU list/, JSON.stringify([cpus, online]));
  }
  for (const expected of [undefined, {}, { cpus: [] }, { cpus: ["1"] }]) {
    let ran = false;
    await assert.rejects(measurePerfCounts(() => { ran = true; return {}; }, assert.fail, /** @type {any} */ (expected)), /not a list of CPU numbers/);
    assert.equal(ran, false);
  }
});

test("perf's acknowledgments are bound to its commands: one to each, in order, and no other", async () => {
  // perf 6.1's "ack\n\0" for each command, however its bytes arrive.
  const fine = acknowledgments(1000);
  const enabled = fine.command();
  fine.data("ac");
  fine.data("k\n");
  assert.equal(await enabled, "ack");
  const disabled = fine.command();
  fine.data("\0ack\n\0");
  assert.equal(await disabled, "ack");
  fine.end();
  assert.equal(fine.error(), null);
  // Two acknowledgments after enable and none after disable: a fault, whether they come together or apart.
  for (const apart of [false, true]) {
    const two = acknowledgments(50);
    const first = two.command();
    if (apart) { two.data("ack\n\0"); await new Promise((r) => setTimeout(r, 5)); two.data("ack\n\0"); } else two.data("ack\n\0ack\n\0");
    assert.equal(await first, "ack");
    assert.match(String(two.error()), /perf acknowledged 2 commands where it had been given 1/);
    assert.equal(await two.command(), "fault");
  }
  // An acknowledgment before its command, or one too many after the last.
  const early = acknowledgments(50);
  early.data("ack\n\0");
  assert.match(String(early.error()), /acknowledged 1 commands where it had been given 0/);
  const late = acknowledgments(50);
  const one = late.command();
  late.data("ack\n\0");
  assert.equal(await one, "ack");
  late.data("ack\n\0");
  late.end();
  assert.match(String(late.error()), /acknowledged 2 commands where it had been given 1/);
  // None within the bound, perf ending first, or anything else on the descriptor.
  const silent = acknowledgments(30);
  assert.equal(await silent.command(), "timeout");
  const ended = acknowledgments(1000);
  const waiting = ended.command();
  ended.end();
  assert.equal(await waiting, "closed");
  assert.equal(ended.error(), null);
  const other = acknowledgments(1000);
  const asked = other.command();
  other.data("nack\n");
  assert.equal(await asked, "fault");
  assert.match(String(other.error()), /perf wrote "nack" on its acknowledgment descriptor/);
  const cut = acknowledgments(1000);
  const cutAsked = cut.command();
  cut.data("ac");
  cut.end();
  assert.equal(await cutAsked, "closed");
  assert.match(String(cut.error()), /perf left "ac" on its acknowledgment descriptor/);
  // Part of a line written before a command is given cannot answer it, however the rest arrives:
  // "ack\n\0ac" during enable, then disable, then "k\n\0" is a fault, not an ack for both.
  const split = acknowledgments(1000);
  const splitEnable = split.command();
  split.data("ack\n\0ac");
  assert.equal(await splitEnable, "ack");
  const splitDisable = split.command();
  split.data("k\n\0");
  assert.equal(await splitDisable, "fault");
  assert.match(String(split.error()), /perf wrote "\\u0000ac" on its acknowledgment descriptor before command 2 was given/);
  // The control: the NUL after an "ack\n", alone or split from it, is no fragment.
  const nul = acknowledgments(1000);
  const nulEnable = nul.command();
  nul.data("ack\n");
  assert.equal(await nulEnable, "ack");
  nul.data("\0");
  const nulDisable = nul.command();
  nul.data("ack\n\0");
  assert.equal(await nulDisable, "ack");
  nul.end();
  assert.equal(nul.error(), null);
  // One command at a time.
  const busy = acknowledgments(30);
  const pending = busy.command();
  assert.throws(() => busy.command(), /still waiting/);
  await pending;
});

test("the summary says which load each key's kernel instructions are from: a second load, the same load, or both across its runs", () => {
  const here = import.meta.dirname;
  const round = `kernel-load-test-${process.pid}-${Date.now()}`;
  const dir = join(here, "results", round);
  mkdirSync(dir);
  try {
    const run = (/** @type {boolean} */ second) => ({ requests: 5000, failed: 0, ...(second ? { kernelPass: { requests: 5000, failed: 0 } } : {}), userPerRequest: 75000, kernelPerRequest: 26000 });
    writeFileSync(join(dir, "instructions.json"), JSON.stringify({ "corten/page": [run(true), run(true), run(true)], "corten/json": [run(false), run(false), run(false)], "corten/page/api": [run(false), run(true), run(true)] }));
    const result = spawnSync(process.execPath, [join(here, "summarize.mjs"), round], { encoding: "utf8", windowsHide: true, timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten" } });
    assert.equal(result.status, 0, result.stderr);
    const summary = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
    assert.deepEqual(Object.fromEntries(Object.entries(summary.instructions).map(([k, v]) => [k, /** @type {any} */ (v).kernelLoad])), { "corten/page": "second", "corten/json": "same", "corten/page/api": "mixed" });
    const lines = result.stdout.split("\n");
    assert.ok(lines.some((l) => l.startsWith("| corten/page |") && l.includes("kernel over a second load")), result.stdout);
    assert.ok(lines.some((l) => l.startsWith("| corten/json |") && l.includes("kernel over the same load") && !l.includes("second")), result.stdout);
    assert.ok(lines.some((l) => l.startsWith("| corten/page/api |") && l.includes("kernel over the same load in some runs, a second in others")), result.stdout);
    assert.ok(!result.stdout.includes("kernel over its second"), result.stdout);
  } finally {
    assert.equal(dirname(dir), join(here, "results"));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the Fullstack summary distinguishes unavailable browser heap from a measured zero", () => {
  const here = import.meta.dirname;
  const dir = mkdtempSync(join(here, "results", "browser-heap-test-"));
  const round = relative(join(here, "results"), dir);
  try {
    const heap = (/** @type {string} */ profile, /** @type {unknown[]} */ values) =>
      values.map((jsHeapUsedMB) => ({ profile, app: "corten", sortWorked: true, jsHeapUsedMB }));
    writeFileSync(join(dir, "browser.json"), JSON.stringify([
      ...heap("missing", [undefined, null, "12.4", -1]),
      ...heap("zero", [0]),
      ...heap("partial", [null, null, null, null, 2.26]),
    ]));
    const result = spawnSync(process.execPath, [join(here, "summarize.mjs"), round], { encoding: "utf8", windowsHide: true, timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten" } });
    assert.equal(result.status, 0, result.stderr);
    const { browser } = JSON.parse(readFileSync(join(dir, "summary.json"), "utf8"));
    assert.equal(browser["missing/corten"].heapMB.med, null);
    assert.equal(browser["missing/corten"].n, 4);
    assert.equal(browser["zero/corten"].heapMB.med, 0);
    assert.equal(browser["partial/corten"].heapMB.med, 2.3);
    assert.match(result.stdout, /^\| missing\/corten \|.*\| heap unavailable \| ok \|/m);
    assert.match(result.stdout, /^\| zero\/corten \|.*\| heap 0 MB \| ok \|/m);
  } finally {
    assert.equal(dirname(dir), join(here, "results"));
    rmSync(dir, { recursive: true, force: true });
  }
});

test("count.mjs keeps instructions when optional perf events are unavailable", () => {
  const main = pass([userInstructions, "CPU1,<not supported>,,cycles:u,app.scope,0,100.00,", "CPU1,<not counted>,,cycles:k,app.scope,0,100.00,"].join("\n"));
  assert.deepEqual(JSON.parse(JSON.stringify(countRow(main, pass(kernelInstructions)))), {
    requests: 10, failed: 0, kernelPass: { requests: 10, failed: 0 }, userPerRequest: 1235, kernelPerRequest: 123,
    userCyclesPerRequest: null, kernelCyclesPerRequest: null, userL1iMissesPerRequest: null,
    perfRunningPct: { "instructions:u": 100, "instructions:k": 100, "cycles:u": 100, "cycles:k": 100, "L1-icache-load-misses:u": null },
    perfDiagnostics: {
      "cycles:u": "CPU 1: <not supported>", "cycles:k": "CPU 1: <not counted>", "L1-icache-load-misses:u": "no perf row",
    },
  });
});

function countSummary(count, failed = 0, checksFailed = 0) {
  return { metrics: {
    http_reqs: { count },
    http_req_failed: { passes: failed },
    checks: { passes: count - checksFailed, fails: checksFailed },
  } };
}

test("count.mjs runs the main pass, then the kernel pass, and reads a pass's own events only", async () => {
  const calls = [];
  const row = await measure((p, instructionsOnly) => {
    calls.push([p, instructionsOnly]);
    // A row of the other pass's event in a pass's output is not read from it.
    return p === "main"
      ? { text: `${mainText()}\nCPU1,999,,instructions:k,app.scope,60000,100.00,`, summary: countSummary(10) }
      : { text: `${kernelInstructions}\nCPU1,1,,cycles:u,app.scope,60000,100.00,`, summary: countSummary(10) };
  }, assert.fail);
  assert.deepEqual(calls, [["main", false], ["kernel", false]]);
  assert.equal(row.kernelPerRequest, 123);
  assert.equal(row.userCyclesPerRequest, 568);
});

test("count.mjs records partial and missing optional coverage without reporting usable counts", async () => {
  const row = await measure((p, instructionsOnly) => {
    assert.equal(instructionsOnly, false);
    return p === "kernel" ? { text: kernelInstructions, summary: countSummary(10) } : { text: [
      userInstructions,
      "CPU1,5678,,cycles:u,app.scope,60000,8.00,",
      "CPU1,1200,,cycles:k,app.scope,60000,100.00,",
      "CPU1,87,,L1-icache-load-misses [cpu],app.scope,60000,,",
    ].join("\n"), summary: countSummary(10) };
  }, assert.fail);
  assert.equal(row.userCyclesPerRequest, null);
  assert.equal(row.kernelCyclesPerRequest, 120);
  assert.equal(row.userL1iMissesPerRequest, null);
  assert.equal(row.perfRunningPct["cycles:u"], 8);
  assert.equal(row.perfRunningPct["L1-icache-load-misses:u"], null);
  assert.match(row.perfDiagnostics["cycles:u"], /8% of enabled time/);
  assert.match(row.perfDiagnostics["L1-icache-load-misses:u"], /missing or invalid/);
});

test("count.mjs retries partial user instruction coverage without optional events, then rejects if still partial", async () => {
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  const warnings = [];
  const calls = [];
  const collect = (p, instructionsOnly) => {
    calls.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(instructionsOnly ? 10 : 20) };
  };
  const row = await measure(collect, (message) => warnings.push(message));
  assert.deepEqual(calls, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.requests, 10);
  assert.equal(row.failed, 0);
  assert.equal(row.userPerRequest, 1235);
  assert.equal(row.kernelPerRequest, 123);
  assert.equal(row.perfRunningPct["instructions:u"], 100);
  assert.equal(warnings.length, 1);
  assert.match(warnings[0], /instructions:u: perf ran 12\.5% .*retrying with instructions only/);
  const after = [];
  await assert.rejects(
    measure((p, instructionsOnly) => { after.push([p, instructionsOnly]); return { text: instructionsOnly ? partial.split("\n")[1] : partial, summary: countSummary(10) }; }, () => {}),
    /instructions-only perf failed: instructions:u: perf ran 12\.5%/,
  );
  // A failed main pass leaves the kernel pass unrun.
  assert.deepEqual(after, [["main", false], ["main", true]]);
});

test("count.mjs does not retry away failures in the first load", async () => {
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  for (const [failed, checksFailed] of [[9, 9], [0, 2]]) {
    const attempts = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      return {
        text: instructionsOnly ? userInstructions : partial,
        summary: instructionsOnly ? countSummary(5000) : countSummary(5000, failed, checksFailed),
      };
    }, assert.fail), new RegExp(`first load had ${failed} HTTP request failures and ${checksFailed} failed status checks`));
    assert.deepEqual(attempts, [["main", false]]);
  }
});

test("count.mjs does not retry the kernel pass: an unusable kernel instructions count or failures in its load reject the count", async () => {
  for (const [kernel, error] of [
    [{ text: kernelInstructions.replace("60000,100.00", "60000,50.00"), summary: countSummary(10) }, /kernel instructions' perf failed: instructions:k: perf ran 50%/],
    [{ text: "", error: "perf did not count the full load: no answer", summary: countSummary(10) }, /kernel instructions' perf failed: perf did not count the full load: no answer/],
    // A load that ran is whole before its counts are read.
    [{ text: kernelInstructions, summary: countSummary(0) }, /kernel instructions' load is not whole: 0 requests, not 10/],
    [{ text: "", error: "perf did not count the full load: exit 1", summary: countSummary(10, 3, 0) }, /kernel instructions' load had 3 HTTP request failures and 0 failed status checks/],
  ]) {
    const attempts = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      return p === "main" ? { text: mainText(), summary: countSummary(10) } : kernel;
    }, assert.fail), error);
    assert.deepEqual(attempts, [["main", false], ["kernel", false]]);
  }
});

test("a count is returned only when both loads are whole: as many requests as the count makes, none failed in the kernel load, a status check a request, every total given", async () => {
  const run = (/** @type {any} */ main, /** @type {any} */ kernel, expected = { requests: 10 }) => measure((p) => (p === "main" ? { text: mainText(), summary: main } : { text: kernelInstructions, summary: kernel }), assert.fail, expected);
  // Both whole: the row.
  assert.equal((await run(countSummary(10), countSummary(10))).kernelPerRequest, 123);
  for (const [main, kernel, why] of [
    // 4,999 requests in the kernel load, with or without failures, where the first load made 5,000.
    [countSummary(5000), countSummary(4999), /kernel instructions' load is not whole: 4999 requests, not 5000/],
    [countSummary(5000), countSummary(4999, 3, 3), /kernel instructions' load is not whole: 4999 requests, not 5000/],
    // Failures in a whole kernel load: its count is not kept.
    [countSummary(5000), countSummary(5000, 2, 0), /kernel instructions' load had 2 HTTP request failures and 0 failed status checks across 5000 requests, so its count is not kept/],
    [countSummary(5000), countSummary(5000, 0, 1), /kernel instructions' load had 0 HTTP request failures and 1 failed status checks/],
    // The first load short of the count's requests.
    [countSummary(4999), countSummary(5000), /first load is not whole: 4999 requests, not 5000/],
    // A total missing or not a whole number, or checks that do not add up to the requests.
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, checks: { passes: 5000, fails: 0 } } }, /kernel instructions' load is not whole: its k6 summary gives no failed/],
    [{ metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: 0 }, checks: { fails: 0 } } }, countSummary(5000), /first load is not whole: its k6 summary gives no checksPassed/],
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: "0" }, checks: { passes: 5000, fails: 0 } } }, /kernel instructions' load is not whole: its k6 summary gives no failed/],
    [countSummary(5000), { metrics: { http_reqs: { count: 5000 }, http_req_failed: { passes: 0 }, checks: { passes: 4000, fails: 0 } } }, /kernel instructions' load is not whole: 4000 passed and 0 failed status checks across 5000 requests/],
  ]) await assert.rejects(run(main, kernel, { requests: 5000 }), why);
  // Without an expected count, the kernel load must still match the first load's requests.
  await assert.rejects(run(countSummary(10), countSummary(9), {}), /kernel instructions' load is not whole: 9 requests, not 10/);
});

test("a first load whose status checks failed where its requests did not is not kept, since its row records only the requests", async () => {
  const run = (/** @type {any} */ main) => measure((p) => (p === "main" ? { text: mainText(), summary: main } : { text: kernelInstructions, summary: countSummary(5000) }), assert.fail, { requests: 5000 });
  for (const [failed, checksFailed] of [[0, 1], [0, 5000], [2, 3]]) {
    await assert.rejects(run(countSummary(5000, failed, checksFailed)), new RegExp(`^Error: the first load had ${checksFailed} failed status checks where ${failed} of its 5000 requests failed, so its count is not kept$`), `${failed}/${checksFailed}`);
  }
  // The controls: no failure, and failures each of which is a failed request, are recorded in the row as before.
  assert.equal((await run(countSummary(5000))).failed, 0);
  assert.equal((await run(countSummary(5000, 2, 2))).failed, 2);
});

test("a first load that ran is whole before it is repeated: a counter error does not buy a load short of its requests a repeat", async () => {
  // 4,999 requests, no failures, and user instructions crowded out: refused, not repeated.
  const partial = mainText().replace("60000,100.00", "60000,12.50");
  const attempts = [];
  await assert.rejects(measure((p, instructionsOnly) => {
    attempts.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(5000) };
    return instructionsOnly ? { text: userInstructions, summary: countSummary(5000) } : { text: partial, summary: countSummary(4999) };
  }, () => {}, { requests: 5000 }), /first load is not whole: 4999 requests, not 5000/);
  assert.deepEqual(attempts, [["main", false]]);
  // A repeat that ran is whole too.
  const repeated = [];
  await assert.rejects(measure((p, instructionsOnly) => {
    repeated.push([p, instructionsOnly]);
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(instructionsOnly ? 4999 : 5000) };
  }, () => {}, { requests: 5000 }), /first load's repeat is not whole: 4999 requests, not 5000/);
  assert.deepEqual(repeated, [["main", false], ["main", true]]);
  // The control: a whole first load with the same counter error is repeated and kept.
  const kept = [];
  const row = await measure((p, instructionsOnly) => {
    kept.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(5000) };
    return { text: instructionsOnly ? userInstructions : partial, summary: countSummary(5000) };
  }, () => {}, { requests: 5000 });
  assert.deepEqual(kept, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.requests, 5000);
});

test("a perf not seen to end stops the count at once: no retry, no next pass, and an UnconfirmedPerf the caller stops the host for", async () => {
  const noAnswer = { text: "", error: "perf did not count the full load: no answer", unconfirmed: true, summary: countSummary(10) };
  for (const [stuck, calls, retried] of [
    [(p, i) => p === "main" && !i, [["main", false]], false],
    // In the repeat of the first load, after a fault the retry is for.
    [(p, i) => p === "main" && i, [["main", false], ["main", true]], true],
    [(p) => p === "kernel", [["main", false], ["kernel", false]], false],
  ]) {
    const attempts = [];
    const warnings = [];
    await assert.rejects(measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      if (stuck(p, instructionsOnly)) return noAnswer;
      // The first try of the first load has unusable user instructions, so a repeat would follow.
      if (p === "main" && !instructionsOnly && retried) return { text: mainText().replace("60000,100.00", "60000,12.50"), summary: countSummary(10) };
      return p === "main" ? { text: instructionsOnly ? userInstructions : mainText(), summary: countSummary(10) } : { text: kernelInstructions, summary: countSummary(10) };
    }, (m) => warnings.push(m)), (e) => e instanceof UnconfirmedPerf && /no answer; no further count runs on this host/.test(e.message));
    assert.deepEqual(attempts, calls);
  }
  // A collect that throws it (count.mjs's, whose perf did not exit even when killed) stops the count the same way.
  const thrown = [];
  await assert.rejects(measure((p, i) => { thrown.push([p, i]); throw new UnconfirmedPerf("perf did not count the full load: no answer"); }, assert.fail), UnconfirmedPerf);
  assert.deepEqual(thrown, [["main", false]]);
});

test("count.mjs falls back to user instructions when an optional event makes perf abort before any load ran", async () => {
  for (const summary of [undefined, countSummary(0)]) {
    const attempts = [];
    const warnings = [];
    const row = await measure((p, instructionsOnly) => {
      attempts.push([p, instructionsOnly]);
      if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
      return instructionsOnly
        ? { text: userInstructions, summary: countSummary(10) }
        : { text: "", error: "event syntax error: L1-icache-load-misses:u", ranLoad: false, summary };
    }, (message) => warnings.push(message));
    assert.deepEqual(attempts, [["main", false], ["main", true], ["kernel", false]]);
    assert.deepEqual(warnings, ["event syntax error: L1-icache-load-misses:u; retrying with instructions only"]);
    assert.equal(row.userPerRequest, 1235);
    assert.equal(row.kernelPerRequest, 123);
    assert.equal(row.userCyclesPerRequest, null);
    assert.equal(row.perfDiagnostics["cycles:u"], "no perf row");
  }
  // A collect that says no load ran with no error of its own still fails that attempt, and is repeated.
  const attempts = [];
  const row = await measure((p, instructionsOnly) => {
    attempts.push([p, instructionsOnly]);
    if (p === "kernel") return { text: kernelInstructions, summary: countSummary(10) };
    return instructionsOnly ? { text: userInstructions, summary: countSummary(10) } : { text: mainText(), ranLoad: false };
  }, () => {});
  assert.deepEqual(attempts, [["main", false], ["main", true], ["kernel", false]]);
  assert.equal(row.userPerRequest, 1235);
});

test("the probe refuses a set perf cannot count or does not answer for, and notes main's whole set the count falls back from", () => {
  // Constructed rows a CPU (-A, no cgroup), with the cache name captured on perf 6.8.12.
  const shown = (/** @type {string} */ e) => (e === "L1-icache-load-misses:u" ? "L1-icache-load-misses [cpu]" : e);
  const counted = (names) => ({ status: 0, signal: null, stdout: names.map((e) => `CPU1,1000,,${shown(e)},1000000,100.00,,`).join("\n"), stderr: "" });
  for (const names of PROBE_SETS) assert.deepEqual(probeVerdict(names, counted(names)), { refuse: null, note: null });
  // A required event not counted (a counter the VM does not expose still exits 0), a nonzero exit, no answer.
  assert.match(probeVerdict(["instructions:k"], { status: 0, stdout: "CPU1,<not supported>,,instructions:k,0,100.00,,", stderr: "" }).refuse, /gave no count for instructions:k/);
  assert.match(probeVerdict(["instructions:u"], { status: 1, stdout: "", stderr: "perf_event_open failed" }).refuse, /exited 1: perf_event_open failed/);
  assert.match(probeVerdict(["instructions:u"], { status: null, signal: "SIGKILL", stdout: "", stderr: "", error: "did not finish within 30 s" }).refuse, /did not finish within 30 s/);
  // An optional event of main's whole set may be unusable, as in a count.
  const main = passEvents("main");
  assert.deepEqual(probeVerdict(main, { status: 0, stdout: "CPU1,1000,,instructions:u,1,100.00,,\nCPU1,<not supported>,,cycles:k,0,100.00,,", stderr: "" }), { refuse: null, note: null });
  // main's whole set failing by itself is what the count repeats its first load for; one that
  // did not answer within its bound is refused, as any set is.
  const failed = probeVerdict(main, { status: 129, stdout: "", stderr: "event syntax error: 'L1-icache-load-misses:u'" });
  assert.equal(failed.refuse, null);
  assert.match(failed.note, /exited 129: event syntax error.*the count goes on with the events it reads, and repeats its first load with instructions:u alone where that is unusable/);
  assert.match(probeVerdict(main, { status: null, stdout: "", stderr: "", error: "no answer: it did not finish within 30 s" }).refuse, /no answer/);
});

test("the probe reads each CPU's row by the names a count reads, notes for a round and refuses for count-pairs.mjs an event a count would not read (#2232)", () => {
  // perf 6.8.12's probe output with -A on CPU 1, each set as count.mjs gives it (captured).
  const captured = {
    "instructions:u": "CPU1,9876399085,,instructions:u,1001211953,100.00,,",
    "instructions:k": "CPU1,5921134,,instructions:k,1001364859,100.00,,",
    [passEvents("main").join(",")]: [
      "CPU1,3369019072,,cycles:u,1001547691,100.00,,",
      "CPU1,10993968,,cycles:k,1001551530,100.00,,",
      "CPU1,9924163428,,instructions:u,1001541331,100.00,2.95,insn per cycle",
      "CPU1,189026,,L1-icache-load-misses [cpu],1001534115,100.00,,",
    ].join("\n"),
  };
  const out = (/** @type {string} */ stdout) => ({ status: 0, signal: null, stdout, stderr: "" });
  for (const every of [false, true]) {
    for (const names of PROBE_SETS) assert.deepEqual(probeVerdict(names, out(`${captured[names.join(",")]}\n`), every), { refuse: null, note: null }, names.join(","));
  }
  // main's whole set with its cache row under a name a count does not read (another PMU's, as perf
  // 6.8 to 6.12 print one, or perf 6.13's form, from their source; edited from the capture), or with
  // its cache event <not supported> (edited from the capture): a round's count goes on, recording no
  // L1i, so its probe notes it; count-pairs.mjs needs every event, so its probe refuses it.
  const main = passEvents("main");
  for (const [row, why] of [
    ["L1-icache-load-misses [armv8_pmuv3_0]", `printed a row for "L1-icache-load-misses [armv8_pmuv3_0]", which a count does not read as an event of the set`],
    ["cpu/L1-icache-load-misses/", `printed a row for "cpu/L1-icache-load-misses/", which a count does not read as an event of the set`],
  ]) {
    const text = captured[main.join(",")].replace("L1-icache-load-misses [cpu]", row);
    const diagnostic = `perf stat -e ${main.join(",")} ${why}; use a host whose perf prints a recognized row, or capture the probe output to check a new alias`;
    assert.deepEqual(probeVerdict(main, out(text)), { refuse: null, note: `${diagnostic}; the count goes on with the events it reads, and repeats its first load with instructions:u alone where that is unusable` }, row);
    assert.deepEqual(probeVerdict(main, out(text), true), { refuse: diagnostic, note: null }, row);
  }
  const unsupported = captured[main.join(",")].replace("CPU1,189026,,L1-icache-load-misses [cpu]", "CPU1,<not supported>,,L1-icache-load-misses [cpu]");
  assert.deepEqual(probeVerdict(main, out(unsupported)), { refuse: null, note: null });
  assert.deepEqual(probeVerdict(main, out(unsupported), true), { refuse: `perf stat -e ${main.join(",")} gave no count for L1-icache-load-misses:u: CPU 1: <not supported>`, note: null });
  // No row at all for an event the set holds, under EVERY_EVENT: refused (CPU 1's cycles:k row dropped).
  assert.match(String(probeVerdict(main, out(captured[main.join(",")].split("\n").filter((l) => !l.includes("cycles:k")).join("\n")), true).refuse), /gave no count for cycles:k: no row for it$/);
  // In v6.8 source a hybrid PMU uses "%s/%s/": a required event under that name is refused too.
  assert.match(String(probeVerdict(["instructions:u"], out("CPU1,9876399085,,cpu_core/instructions:u/,1001211953,100.00,,")).refuse), /printed a row for "cpu_core\/instructions:u\/"/);
  // A required event that did not count on one of its CPUs gave no count, naming that CPU (CPU 1's
  // row from the kernel set's probe, captured; CPU 0's edited, in the form of the <not counted>
  // rows a captured count printed, less their cgroup).
  assert.equal(probeVerdict(["instructions:k"], out("CPU0,<not counted>,,instructions:k,0,100.00,,\nCPU1,5921134,,instructions:k,1001364859,100.00,,")).refuse, "perf stat -e instructions:k gave no count for instructions:k: CPU 0: <not counted>");
  // perf's totals with no CPU column (main's whole set probed without -A, captured) are no rows a
  // count reads: instructions:u has none, a note for a round; under EVERY_EVENT the set's first
  // event, cycles:u, already has none and refuses it.
  const totals = [
    "3371703422,,cycles:u,1001713984,100.00,,",
    "11014109,,cycles:k,1001713188,100.00,,",
    "9875347976,,instructions:u,1001701573,100.00,2.93,insn per cycle",
    "175727,,L1-icache-load-misses,1001692230,100.00,,",
  ].join("\n");
  assert.match(String(probeVerdict(main, out(totals)).note), /gave no count for instructions:u: no row for it/);
  assert.match(String(probeVerdict(main, out(totals), true).refuse), /gave no count for cycles:u: no row for it$/);
  // A row with no event name is skipped, as a count skips it (perf writes a second metric of an event so in CSV; constructed).
  assert.deepEqual(probeVerdict(["instructions:u"], out(`${captured["instructions:u"]}\nCPU1,,,,,,0.50,frontend cycles idle`), true), { refuse: null, note: null });
  // The probe reads names and counts only: not one row a CPU, nor running times, which the count checks (parsePerCpuCounts).
});

test("a bounded run kills a command past its bound and gives up one that does not exit, instead of waiting it out", async () => {
  const node = (code, options) => runBounded(process.execPath, ["-e", code], options);
  const ok = await node("process.stdout.write('1000,,instructions:u,1,100.00,,')");
  assert.deepEqual([ok.status, ok.answered, ok.cleanup, ok.error, ok.stdout], [0, true, "confirmed", undefined, "1000,,instructions:u,1,100.00,,"]);
  const slow = await node("setTimeout(() => {}, 60000)", { timeoutMs: 200, graceMs: 5000 });
  assert.equal(slow.answered, true);
  assert.equal(slow.cleanup, "confirmed");
  assert.match(slow.error, /did not finish within 0\.2 s/);
  // A process that a kill does not end (here: one whose kill is never delivered) is given up after
  // the grace, with no answer, and the run settles.
  const started = Date.now();
  const signalled = [];
  const stuck = await runBounded("stuck", [], { timeoutMs: 100, graceMs: 100, group: true, signalGroup: (pid, signal) => signalled.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4242, kill: () => true, unref: () => {}, stdout: null, stderr: null });
    return child;
  } });
  assert.equal(stuck.answered, false);
  assert.equal(stuck.cleanup, "unconfirmed");
  assert.match(stuck.error, /no answer: it did not finish within 0\.1 s and had not exited 0\.1 s after it was killed/);
  // Its group was killed while its leader was not reaped.
  assert.deepEqual(signalled, [[4242, "SIGKILL"]]);
  assert.ok(Date.now() - started < 5000);
  // Unconfirmed cleanup refuses the probe, main's whole set included.
  assert.match(probeVerdict(passEvents("main"), stuck).refuse, /no answer/);
  const missing = await runBounded("no-such-perf-command-i2151", []);
  assert.ok(missing.error, "a command that cannot start is an error, not a count");
  assert.equal(missing.cleanup, "confirmed");
});

test("a bounded run never signals a group whose leader was reaped, and gives up output a process it started holds open as cleanup unconfirmed", async () => {
  // The leader exits (reaped) at once while something it started holds its output: no group signal
  // at the bound, nor ever, and the run settles a grace after the exit, cleanup unconfirmed.
  const signalled = [];
  const started = Date.now();
  const held = await runBounded("leader", [], { timeoutMs: 150, graceMs: 300, group: true, signalGroup: (pid, signal) => signalled.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4343, kill: () => assert.fail("no kill after the leader exited"), unref: () => {}, stdout: null, stderr: null });
    setTimeout(() => child.emit("exit", 0, null), 10);
    return child;
  } });
  assert.deepEqual(signalled, []);
  assert.deepEqual([held.status, held.answered, held.cleanup], [0, true, "unconfirmed"]);
  assert.match(held.error, /cleanup unconfirmed: its output stayed open 0\.3 s after it exited 0, so a process it started may still run/);
  assert.ok(Date.now() - started < 2000);
  assert.match(probeVerdict(["instructions:u"], held).refuse, /cleanup unconfirmed/);
  // A real exit's code, read once the leader is reaped, also stops the bound's signal (exitCode set, no exit event yet).
  const quiet = [];
  await runBounded("reaped", [], { timeoutMs: 50, graceMs: 50, group: true, signalGroup: (pid, signal) => quiet.push([pid, signal]), start: () => {
    const child = /** @type {any} */ (new EventEmitter());
    Object.assign(child, { pid: 4444, exitCode: 0, signalCode: null, kill: () => assert.fail("no kill"), unref: () => {}, stdout: null, stderr: null });
    return child;
  } });
  assert.deepEqual(quiet, []);
});

/**
 * Whether process `pid` is gone: no such process, or one that has exited but that its parent has
 * not reaped yet (a zombie, as in a container whose init does not reap) or is reaping now. Linux's
 * /proc says which, and elsewhere ps's process state. On Linux that is the state of the process's
 * main thread, so a process whose main thread exited while others run reads as gone; the processes
 * this is asked about are single-threaded children or Node processes, which keep theirs. The
 * process can be reaped between the signal check and the read, so a stat file that is no longer
 * there (ENOENT, or ESRCH from a read of one just gone), and a ps that finds no such process, read
 * as gone; any other failure is thrown.
 * @param {number} pid
 * @param {{ signal?: (pid: number, signal: 0) => unknown, read?: (path: string) => string, ps?: (pid: number) => { status: number | null, stdout?: string | null, stderr?: string | null, error?: Error }, platform?: string }} [steps]
 */
function processGone(pid, {
  signal = (p, s) => process.kill(p, s),
  read = (path) => readFileSync(path, "utf8"),
  ps = (p) => spawnSync("ps", ["-o", "stat=", "-p", String(p)], { encoding: "utf8" }),
  platform = process.platform,
} = {}) {
  try { signal(pid, 0); } catch (error) {
    if (error?.code === "ESRCH") return true;
    throw error;
  }
  if (platform === "linux") {
    let stat;
    try { stat = read(`/proc/${pid}/stat`); } catch (error) {
      if (error?.code === "ENOENT" || error?.code === "ESRCH") return true;
      throw error;
    }
    // The state follows the command name's closing parenthesis; the name may hold ") Z" itself.
    // Z is a zombie; X (x on old kernels) is one its parent is reaping, before its PID goes.
    return "ZXx".includes(stat[stat.lastIndexOf(")") + 2]);
  }
  const answer = ps(pid);
  if (answer.error) throw answer.error;
  const state = (answer.stdout ?? "").trim();
  // ps exits 1 and prints nothing when it finds no such process.
  if (answer.status === 1 && state === "" && (answer.stderr ?? "").trim() === "") return true;
  assert.equal(answer.status, 0, `ps -p ${pid} failed: ${answer.stderr ?? ""}`);
  return /^Z/.test(state);
}

test("a process reaped between the signal check and the stat read reads as gone, and a live one does not", () => {
  const failure = (code) => Object.assign(new Error(code), { code });
  const alive = () => true;
  const vanished = (code) => () => { throw failure(code); };
  // The race: the signal finds the zombie, its parent reaps it, then the read finds no stat file.
  assert.equal(processGone(4242, { signal: alive, read: vanished("ENOENT"), platform: "linux" }), true);
  assert.equal(processGone(4242, { signal: alive, read: vanished("ESRCH"), platform: "linux" }), true);
  // Any other read failure is not evidence the process is gone.
  assert.throws(() => processGone(4242, { signal: alive, read: vanished("EACCES"), platform: "linux" }), /EACCES/);
  // A zombie is gone; a running or sleeping process is not.
  assert.equal(processGone(4242, { signal: alive, read: () => "4242 (node) Z 1 4242 4242 0 -1", platform: "linux" }), true);
  // One its parent is reaping, between the zombie and the PID going, is gone too.
  for (const state of ["X", "x"])
    assert.equal(processGone(4242, { signal: alive, read: () => `4242 (sleep) ${state} 1 7 1 0 -1`, platform: "linux" }), true, state);
  for (const state of ["R", "S", "D"])
    assert.equal(processGone(4242, { signal: alive, read: () => `4242 (a (b) Z) ${state} 1 4242 4242 0 -1`, platform: "linux" }), false, state);
  // No such process at the signal check is gone before any read.
  assert.equal(processGone(4242, { signal: vanished("ESRCH"), read: () => assert.fail("no read"), platform: "linux" }), true);
  // A process the test may not signal still exists: that is an error, not gone.
  assert.throws(() => processGone(4242, { signal: vanished("EPERM"), read: () => assert.fail("no read"), platform: "linux" }), /EPERM/);
  // Elsewhere: ps finding no such process is gone, a zombie is gone, a running process is not, and
  // a ps that fails some other way is an error.
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 1, stdout: "", stderr: "" }), platform: "darwin" }), true);
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 0, stdout: "Z+\n" }), platform: "darwin" }), true);
  assert.equal(processGone(4242, { signal: alive, ps: () => ({ status: 0, stdout: "Ss\n" }), platform: "darwin" }), false);
  assert.throws(() => processGone(4242, { signal: alive, ps: () => ({ status: 1, stdout: "", stderr: "ps: illegal option\n" }), platform: "darwin" }), /illegal option/);
  assert.throws(() => processGone(4242, { signal: alive, ps: () => ({ status: null, error: failure("ENOENT") }), platform: "darwin" }), /ENOENT/);
});

test("a running process, read through the real /proc or ps, is not gone", { skip: process.platform === "win32" && "reads /proc or ps" }, () => {
  assert.equal(processGone(process.pid), false);
});

test("on POSIX a bounded run kills the probe's whole group at its bound, and does not wait out a descendant that holds its output after the leader exits", { skip: process.platform === "win32" && "process groups are POSIX" }, async () => {
  // A leader and the child it started, both in its group, both sleeping past the bound: both are killed.
  const killed = await runBounded(process.execPath, ["-e", "const c = require('node:child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 60000)'], { stdio: ['ignore', 'inherit', 'inherit'] }); console.log(c.pid); setTimeout(() => {}, 60000);"], { timeoutMs: 1000, graceMs: 3000 });
  assert.equal(killed.cleanup, "confirmed", killed.error);
  assert.equal(killed.signal, "SIGKILL");
  const descendant = Number(killed.stdout.trim());
  assert.ok(descendant > 0, killed.stdout);
  // Gone, or a zombie its new parent has not reaped yet. The run settles when the last copy of its
  // output closes, which a dying process does before it becomes a zombie, so the child is given 2 s
  // to get there: far less than the minute it would sleep if the group kill had missed it.
  // The first reading of it gone stands: a number reused after that is another process.
  const until = performance.now() + 2000;
  let gone = processGone(descendant);
  while (!gone && performance.now() < until) {
    await new Promise((done) => setTimeout(done, 10));
    gone = processGone(descendant);
  }
  assert.ok(gone, `the leader's child ${descendant} still runs 2 s after the run settled`);
  // A leader that exits 0 at once while a self-bounded child holds its stdout: given up a grace after
  // the exit, not when the child ends, and the group is not signalled after the leader was reaped.
  const started = Date.now();
  const left = await runBounded(process.execPath, ["-e", "require('node:child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 4000)'], { stdio: ['ignore', 'inherit', 'inherit'] }).unref(); process.exit(0);"], { timeoutMs: 500, graceMs: 1000 });
  assert.deepEqual([left.status, left.answered, left.cleanup], [0, true, "unconfirmed"]);
  assert.match(left.error, /cleanup unconfirmed/);
  assert.ok(Date.now() - started < 3500, `settled after ${Date.now() - started} ms`);
});
test("the counter rejects an unknown target before starting the benchmark", () => {
  const result = spawnSync(process.execPath, ["count.mjs", "target-test", "1", "corten", "page,typo"], {
    cwd: import.meta.dirname, encoding: "utf8",
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /unknown target "typo"; expected page or json/);
  assert.equal(result.stdout, "");
});
