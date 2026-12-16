// The plan file, the mask and the report, on results made here as run.sh leaves them: the words
// a workload is reported in (CONTRIBUTING.md, Pull requests, item 2) and what is refused.
import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { capture, compare, replayStarts } from "./answers.mjs";
import { readMap, record } from "./map.mjs";
import { finalBlock, problems as maskProblems, starts, stated, values } from "./mask.mjs";
import { gauss, rng } from "./model.mjs";
import { pads } from "./pads.mjs";
import { LIMIT } from "./pilot.mjs";
import { declaration, EVENTS, inputs, problems, resolve } from "./plan.mjs";
import { phaseDiagnostic, replay304Counts, report, sizing } from "./report.mjs";
import { answerProof, wireProof } from "./request.mjs";
import { schedule, shuffled, sides } from "./schedule.mjs";
import { reading } from "./trend.mjs";
import { checkTurn, workers } from "./workers.mjs";
import { readPilot } from "./size.mjs";

const legacyReport = dir => report(dir, { legacy: true });
const here = dirname(fileURLToPath(import.meta.url));
const EXAMPLE = JSON.parse(readFileSync(join(here, "example", "plan.json"), "utf8"));
const plan = (change = () => {}) => { const p = structuredClone(EXAMPLE); change(p); return p; };
const tmp = mkdtempSync(join(tmpdir(), "placement-report-"));
after(() => rmSync(tmp, { recursive: true, force: true }));
const has = (why, word) => assert.ok(why.some((w) => w.includes(word)), `no "${word}" in: ${why.join(" | ") || "nothing"}`);

const multi = join(here, "multiworker", "plan.json");
test("multiworker selects a separate CPU pair, ordinary change and own A/A, never a weekly default", () => {
  const p = JSON.parse(readFileSync(multi));
  assert.deepEqual(problems(p), []);
  const w = p.workloads[0], r = resolve(p, "gated", "multiworker");
  assert.deepEqual([r.workerCpus, r.K, r.R, r.comparisons], [[2, 3], 23, 4, ["aa-multiworker", "change-multiworker"]]);
  for (const c of r.comparisons) assert.equal(r.schedule.filter((s) => s.comparison === c).length, 23);
  p.workloads.push({ ...w, name: "other", secondCpu: undefined });
  assert.equal(resolve(p, "gated", "other").workerCpus, undefined);
  const trend = JSON.parse(readFileSync(join(here, "trend", "plan.json"))).plan;
  assert.deepEqual(trend.workloads.map((w) => [w.name, w.secondCpu]), [["plain", undefined], ["unstaged", undefined]]);
  for (const cpu of [undefined, null, -1, 1.5, "3", [3], 2, 4, 5, 7]) {
    w.secondCpu = cpu;
    has(problems(p), "secondCpu");
  }
  w.secondCpu = 0;
  assert.deepEqual(problems(p), []);
  assert.deepEqual(resolve(p, "gated", w.name).workerCpus, [0, 2]);
  w.request.batch = 2;
  has(problems(p), "single ordinary GET");
  delete w.request.batch;
  p.load.connections = 1;
  has(problems(p), "two workers need");
});

test("the resolved multiworker turn cannot drop or substitute its second CPU", () => {
  const work = join(tmp, "multiworker"), dir = join(work, "plan");
  const result = spawnSync(process.execPath, [join(here, "plan.mjs"), multi, "gated", "multiworker", work], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /two per-core workers pinned together to CPUs 2,3/);
  assert.match(readFileSync(join(dir, "resolved.sh"), "utf8"), /^CPU_SERVER='2,3'$/m);
  const wire = (cpus) => spawnSync(process.execPath, [join(here, "answers.mjs"), "wire", "test", join(dir, "plan.json"),
    "multiworker", join(dir, "request.lua"), "200", "/unstaged", join(dir, "headers.txt"), join(dir, "mask.json"), cpus], { encoding: "utf8" });
  assert.equal(wire("2,3").status, 0);
  for (const cpu of ["2", "2,4"]) {
    const bad = wire(cpu);
    assert.equal(bad.status, 1);
    assert.match(bad.stderr, /multiworker unavailable/);
  }
});

for (const [workload, file, missing, message] of [
  ["multiworker", multi, 3, "multiworker unavailable: no CPU 3 to pin to"],
  ["plain", join(here, "example", "plan.json"), 2, "no CPU 2 to pin to"],
]) test(`run refuses an unavailable CPU for ${workload} before perf`, { skip: process.platform !== "linux" }, () => {
  const work = join(tmp, "clipped-" + workload), bin = join(work, "bin");
  const env = { ...process.env, DRYRUN: "1", PATH: `${bin}:${process.env.PATH}` };
  const part = workload === "plain" ? "pilot" : "gated";
  const made = spawnSync(process.execPath, [join(here, "plan.mjs"), file, part, workload, work], { env, encoding: "utf8" });
  assert.equal(made.status, 0, made.stderr);
  const r = JSON.parse(readFileSync(join(work, "plan", "resolved.json")));
  mkdirSync(bin);
  writeFileSync(join(bin, "built-for.txt"), `plan ${r.plan} inputs ${r.inputs} part ${r.part} workload ${workload} K ${r.K} dry 1\n`);
  writeFileSync(join(bin, "taskset"), `#!/bin/sh\n[ "$2" != ${missing} ]\n`, { mode: 0o755 });
  const run = spawnSync("sh", [join(here, "run.sh"), work], { env, encoding: "utf8", timeout: 10000 });
  assert.equal(run.status, 1, run.stderr);
  assert.equal(run.stdout, `RUN-ENDED refused: ${message}\nALL-DONE\n`);
  assert.ok(!existsSync(join(work, "results")));
});

test("a fallback, clipped CPU mask, idle or replaced worker gives no turn", () => {
  const root = join(tmp, "proc"), tasks = join(root, "task");
  mkdirSync(tasks, { recursive: true });
  const status = (dir, mask) => writeFileSync(join(dir, "status"), `Cpus_allowed_list:\t${mask}\n`);
  status(root, "2-3");
  const task = (n, ticks, mask = "2-3", start = 123) => {
    const tid = String(30 + n), dir = join(tasks, tid), name = `corten-core-${n}`;
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "comm"), name + "\n");
    status(dir, mask);
    writeFileSync(join(dir, "stat"), [tid, `(${name})`, "S", ...Array(10).fill(0), ticks, 0, ...Array(6).fill(0), start, 0].join(" "));
  };
  const check = (served = [0, 0]) => workers(root, "2,3", served);
  task(0, 1);
  assert.throws(() => check(), /expected two/);
  task(1, 2, "2");
  assert.throws(() => check(), /not pinned/);
  task(1, 2);
  const before = check();
  const turn = (served = [500, 500], slot = "slot 1 base") => checkTurn(
    Buffer.from(`slot 1 base\n${JSON.stringify(before)}\n${JSON.stringify(check(served))}\n`), "2,3", slot, 1000);
  task(0, 10);
  assert.throws(() => turn(), /no CPU time/);
  task(1, 10, "2-3", 456);
  assert.throws(() => turn(), /changed identity/);
  task(1, 10);
  turn();
  assert.throws(() => turn([1000, 0]), /10% request share/); // Both live and CPU-active.
  assert.throws(() => turn([99, 901]), /10% request share/);
  turn([100, 900]);
  turn([164, 900]);
  assert.throws(() => turn([163, 901]), /10% request share/);
  assert.throws(() => turn([165, 900]), /disagree/);
  assert.throws(() => turn([500, 499]), /disagree/);
  assert.throws(() => turn(undefined, "slot 1 head"), /another turn/);
  before.workers[0].served = 1;
  assert.throws(() => turn(), /disagree/);
  status(root, "2");
  assert.throws(() => check(), /server is not pinned/);
});

test("304 replay reconstructs the counted rows from its exact sequence of raw turns", () => {
  const perf = "11,,cycles:u,1000,100.00,,\n22,,cycles:k,1000,100.00,,\n33,,instructions:u,1000,100.00,,\n44,,L1-icache-load-misses,1000,100.00,,\n";
  const order = ["w1 base", "w1 head", "1 base", "1 head", "2 head", "2 base"];
  const raw = order.map((h, i) => `## pair ${h}\n${perf}RESULT ${100 + i} 0 0 0 0 0\n`).join("");
  const csv = Buffer.from("pair,version,requests,cycles_u,cycles_k,instructions_u,L1_icache_load_misses_u\n"
    + "1,base,102,11,22,33,44\n1,head,103,11,22,33,44\n2,head,104,11,22,33,44\n2,base,105,11,22,33,44\n");
  const run = (log, rows = csv) => replay304Counts(Buffer.from(log), rows, 2);
  assert.doesNotThrow(() => run(raw));
  assert.throws(() => run(raw.replace("RESULT 103 0 0 0 0 0", "RESULT 103 0 0 0 1 0")), /status 1/);
  assert.throws(() => run(raw.replace("RESULT 103", "RESULT 113")), /do not reproduce/);
  assert.throws(() => run(raw.replace("## pair 2 head", "## pair 2 base")), /out of order/);
  assert.throws(() => run(raw.slice(0, raw.lastIndexOf("## pair"))), /missing its exact set of turns/);
  assert.throws(() => run(raw, Buffer.from(csv.toString().replace("1,head,103", "1,head,113"))), /do not reproduce/);
});

test("the example plan is usable, and each field that is not is named", () => {
  assert.deepEqual(problems(EXAMPLE), []);
  const bad = (change, word) => has(problems(plan(change)), word);
  assert.deepEqual(problems({}), ['"plan": 2 is missing: not a plan this kit reads (a plan declared before the shuffled classes is "plan": 1)']);
  bad((p) => { p.base = "29c349018"; }, "base: a full commit id");
  bad((p) => { p.probe.binary = "release/server"; }, "named probe");
  bad((p) => { p.probe.start = "$BIN 8080"; }, "probe.start");
  bad((p) => { p.probe.env.PATH = "/x"; }, "probe.env");
  bad((p) => { p.probe.dir = "../probe"; }, "probe.dir");
  bad((p) => { p.host.cpus.driver = 2; }, "CPUs of their own");
  bad((p) => { p.R = 0; }, "R: recorded pairs");
  bad((p) => { p.pilot.K = 60; }, "pilot.why: why a K other than 100 serves");
  bad((p) => { p.pilot.K = 20; }, "pilot.K: from 30 to 254");
  bad((p) => { delete p.pilot; }, 'K is "pilot" and the plan has no pilot');
  bad((p) => { p.workloads[0].K = 4; }, 'K, from 5 to 254 or "pilot"');
  bad((p) => { p.workloads[0].K = 255; }, 'K, from 5 to 254 or "pilot"');
  bad((p) => { p.workloads[0].name = "Plain"; }, "a name of lowercase letters");
  bad((p) => { p.workloads.push(p.workloads[0]); }, "used once");
  bad((p) => { p.workloads[0].declared = " "; }, "declared");
  bad((p) => { p.workloads[0].request.headers = ["Accept-Encoding"]; }, 'each "Name: value"');
  // A fragment is refused: curl drops it and wrk 4.1.0 sends it, so the answers and the load would ask for different targets.
  bad((p) => { p.workloads[0].request.path = "/page#top"; }, "request.path, from /, of printable ASCII, with no quote, backslash or fragment (#)");
  bad((p) => { p.workloads[0].mask = [{ header: "Date" }]; }, "Date is left out of every comparison");
  bad((p) => { p.workloads[0].reduction = 2; }, "reduction");
  bad((p) => { delete p.workloads[0].seed; }, "seed");
  bad((p) => { delete p.head; }, "head: a full commit id. A plan that does not name the commits it reads, the change's base and head, is not declared");
  bad((p) => { p.workloads[0].reads = []; }, "reads, the thresholds this run reads across placements");
  bad((p) => { p.workloads[0].reads = ["margin", "floor"]; }, "reads, the thresholds this run reads across placements");
  bad((p) => { p.workloads[0].reads = ["margin", "reduction"]; }, "reads the reduction and declares none");
  bad((p) => { delete p.workloads[0].recordsSpread; }, "recordsSpread");
  assert.deepEqual(problems(plan((p) => { p.pilot = { K: 60, why: "the setup's last pilot spread 0.6%" }; p.workloads[0].reduction = 0.02; })), []);
  // A K given as a number says which A/A it was sized from; a K from the pilot has nothing to say.
  bad((p) => { p.workloads[0].K = 30; }, "sizedFrom, which eligible A/A a K given as a number was sized from");
  bad((p) => { p.workloads[0].sizedFrom = "the last run's A/A"; }, "and only with such a K");
  assert.deepEqual(problems(plan((p) => { p.workloads[0].K = 30; p.workloads[0].sizedFrom = "aa-plain of run 0f8fad5b, under the tag evidence/x"; })), []);
  // A field the kit does not read is refused: a misspelled field is not a field left out.
  bad((p) => { p.extra = 1; }, 'the plan: "extra" is not a field of a plan');
  bad((p) => { p.probe.environment = {}; }, 'probe: "environment" is not a field of a plan');
  bad((p) => { p.host.cpu = "x"; }, 'host: "cpu" is not a field of a plan');
  bad((p) => { p.host.cpus.spare = 9; }, 'host.cpus: "spare" is not a field of a plan');
  bad((p) => { p.load.duration = 3; }, 'load: "duration" is not a field of a plan');
  bad((p) => { p.pilot.reason = "x"; }, 'pilot: "reason" is not a field of a plan');
  bad((p) => { p.workloads[0].starts = "$BIN $PORT"; }, 'workload plain: "starts" is not a field of a plan');
  bad((p) => { p.workloads[0].expects = "expect.txt"; }, 'workload plain: "expects" is not a field of a plan');
  bad((p) => { p.workloads[0].request.methd = "POST"; }, 'workload plain: request: "methd" is not a field of a plan');
  bad((p) => { p.workloads[0].request.method = "HEAD"; }, "request.method");
  bad((p) => { p.workloads[0].request.body = ["ok"]; }, "request.body: UTF-8 text");
  bad((p) => { p.workloads[0].request.batch = 257; }, "request.batch");
  for (const status of [103, 204, 205])
    bad((p) => { p.workloads[0].request.batch = 2; p.workloads[0].status = status; }, "status that allows content");
  const revalidates = (p) => { p.workloads[0].status = 304; };
  bad(revalidates, "timed exact 304");
  assert.deepEqual(problems(plan(revalidates), { historical: true }), []);
  bad((p) => { p.workloads[0].request.batch = 3; p.workloads[0].request.headers = ["Connection: close"]; }, "no framing or connection headers");
  bad((p) => { p.workloads[0].request.body = "b".repeat(4096); p.workloads[0].request.batch = 256; }, "exceeds 1 MiB");
  bad((p) => { p.workloads[0].mask = [{ header: "age", value: "3" }]; }, "age has a field other than header and range");
});

test("a split plan requires an exact CPU model without changing older plans", () => {
  for (const cpuModel of [null, undefined, "", " ", " Model "])
    has(problems(plan((p) => { p.host.split = true; p.host.cpuModel = cpuModel; })), "host.cpuModel: a split plan needs one exact CPU model");
  has(problems(plan((p) => { p.host.split = false; })), "host.split: true for a split plan, or absent");
  assert.deepEqual(problems(plan((p) => { p.host.split = true; p.host.cpuModel = "Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz"; })), []);
  assert.deepEqual(problems(plan((p) => { p.host.cpuModel = null; })), []);
  assert.deepEqual(problems(plan((p) => { p.host.cpuModel = "Xeon"; })), []);
});

test("a chunked plan declares every body byte and cannot supply its own framing", () => {
  const usable = { method: "POST", path: "/post", headers: [], body: "é\0", chunked: [1, 2], batch: 3 };
  const withRequest = (request) => problems(plan((p) => { p.workloads[0].request = request; }));
  assert.deepEqual(withRequest(usable), []);
  has(withRequest({ ...usable, method: undefined, body: undefined, batch: undefined }), "request.chunked requires request.body");
  for (const header of ["cOnTeNt-LeNgTh: 3", "TRANSFER-ENCODING: chunked"])
    has(withRequest({ ...usable, headers: [header] }), "no framing or connection headers");
  for (const chunked of [true, [], [0, 3], [-1, 4], [1.5, 1.5], [Number.MAX_SAFE_INTEGER + 1], [, 3], ["1", 2]])
    has(withRequest({ ...usable, chunked }), "request.chunked: a nonempty list of positive integer byte sizes");
  for (const chunked of [[1, 1], [3, 1]])
    has(withRequest({ ...usable, chunked }), "request.chunked sizes must add up to the UTF-8 byte length of request.body");
  has(withRequest({ ...usable, batch: 257 }), "request.batch: an integer from 1 to 256");
  // The plain body would fit; its chunk framing makes the wire batch too large.
  has(withRequest({ ...usable, body: "a".repeat(4000), chunked: Array(4000).fill(1), batch: 64 }), "the request batch exceeds 1 MiB");
});

test("a part's numbers come from the plan: K, the rank, the pad lists, the order", () => {
  const pilot = resolve(EXAMPLE, "pilot", "plain");
  assert.deepEqual([pilot.K, pilot.R, pilot.seconds, pilot.rank, pilot.lowerRank, pilot.sides, pilot.comparisons], [100, 8, 3, 59, 42, ["base"], ["pilot-plain"]]);
  assert.equal(pilot.schedule.length, 100);
  // A workload sized from its pilot has no K until that pilot gives one.
  assert.throws(() => resolve(EXAMPLE, "gated", "plain"), /needs that pilot's results/);
  const gated = resolve(EXAMPLE, "gated", "plain", { K: 69 });
  assert.deepEqual([gated.K, gated.declaredK, gated.rank, gated.sides, gated.comparisons, gated.schedule.length], [69, "pilot", 42, ["base", "head"], ["aa-plain", "change-plain"], 138]);
  assert.equal(new Set([...gated.P, ...gated.Q]).size, 138);
  const lines = declaration(gated);
  assert.ok(lines[0].includes("K = 69 placements (from the pilot, by the sizing rule), R = 8 recorded pairs"));
  assert.ok(lines[3].startsWith("the bound is the 42nd smallest of the 69 placement medians, the lower bound the 28th"));
  // A dry run's numbers replace the plan's and are marked.
  const dry = resolve(EXAMPLE, "gated", "plain", { dry: { K: 6, R: 2, seconds: 1 } });
  assert.deepEqual([dry.K, dry.R, dry.seconds], [6, 2, 1]);
  assert.ok(declaration(dry)[0].includes("DRY RUN"));
  assert.throws(() => resolve(EXAMPLE, "gated", "other"));
  assert.throws(() => resolve(plan((p) => { delete p.pilot; p.workloads[0].K = 30; }), "pilot", "plain"), /no pilot/);
  // A number for K is declared with what the plan says it was sized from.
  assert.ok(declaration(resolve(plan((p) => { p.workloads[0].K = 30; p.workloads[0].sizedFrom = "aa-plain of run 0f8fad5b"; }), "gated", "plain"))[0].includes("K = 30 placements (the plan's number, which it says was sized from: aa-plain of run 0f8fad5b), R = 8"));
  // Lists that miss the fourth point's rule are refused, whatever made them.
  const twice = (K) => { const { P, Q } = pads(K); return { P, Q: [P[1], ...Q.slice(1)] }; };
  assert.throws(() => resolve(EXAMPLE, "pilot", "plain", { lists: twice }), /the pad lists for K = 100 miss the fourth point's rule: a size repeats/);
});

test("the mask: only named headers, each differing between two starts, one with a range held to it as well", () => {
  const one = "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nETag: W/\"abc\"\r\nage: 3\r\n\r\n", two = one.replace("abc", "def");
  assert.deepEqual(values(one, "etag"), ['W/"abc"']);
  assert.deepEqual(starts([{ header: "etag" }], one, two), []);
  has(starts([{ header: "etag" }], one, one), "only a value that differs between starts is masked");
  has(starts([{ header: "x-key" }], one, two), "sent it 0 and 0 times");
  // A value the cost depends on is masked only if it differs between starts too, and is then
  // checked against the plan's range, not accepted as any number.
  has(starts([{ header: "age", range: [0, 3] }], one, two), 'age: two starts of one binary both sent "3"; only a value that differs between starts is masked');
  assert.deepEqual(starts([{ header: "age", range: [0, 3] }], one, one.replace("age: 3", "age: 2")), []);
  assert.deepEqual(stated([{ header: "age", range: [0, 3] }], one), []);
  has(stated([{ header: "age", range: [0, 2] }], one), '"3", not a number from 0 to 2');
  has(stated([{ header: "age", range: [0, 3] }], one.replace("age: 3", "age: soon")), '"soon", not a number from 0 to 3');
  has(stated([{ header: "age", range: [0, 3] }], "HTTP/1.1 200 OK\r\n\r\n"), "sent 0 times, not once");
  // An interim 1xx response's header lines are no evidence for the answer's own: both checks read the final response's alone.
  const hinted = (early, last) => `HTTP/1.1 103 Early Hints\r\n${early}\r\nHTTP/1.1 200 OK\r\n${last}content-type: text/html\r\n\r\n`;
  has(stated([{ header: "age", range: [0, 3] }], hinted("age: 1\r\n", "")), "sent 0 times, not once");
  assert.deepEqual(stated([{ header: "age", range: [0, 3] }], hinted("age: 9\r\n", "age: 2\r\n")), []);
  has(starts([{ header: "age", range: [0, 3] }], hinted("age: 1\r\n", ""), hinted("age: 2\r\n", "")), "sent it 0 and 0 times");
  assert.deepEqual(starts([{ header: "etag" }], hinted("", 'ETag: "a"\r\n'), hinted("", 'ETag: "b"\r\n')), []);
  // Status lines are not fields, even among curl's chunked trailers.
  const embedded = "HTTP/1.1 200 OK\r\nAge: 99\r\nHTTP/1.1 200 : x\r\nAge: 2\r\ncontent-length: 4\r\n\r\n";
  has(stated([{ header: "age", range: [0, 3] }], embedded), "malformed");
  has(starts([{ header: "age", range: [0, 3] }], embedded, embedded.replace("Age: 2", "Age: 1")), "malformed");
  const trailed = (head, trailers) => `HTTP/1.1 200 OK\r\n${head}Transfer-Encoding: chunked\r\n\r\n${trailers}`;
  has(stated([{ header: "age", range: [0, 3] }], trailed("", "Age: 2\r\n")), "age: sent 0 times, not once");
  has(stated([{ header: "age", range: [0, 3] }], trailed("", "HTTP/1.1 200 : x\r\nAge: 2\r\n")), "malformed");
  assert.deepEqual(stated([{ header: "age", range: [0, 3] }], trailed("Age: 2\r\n", "Age: 9\r\n")), []);
  has(starts([{ header: "age", range: [0, 3] }], trailed("", "Age: 1\r\n"), trailed("", "Age: 2\r\n")), "sent it 0 and 0 times");
  assert.deepEqual(finalBlock(trailed("", "Age: 2\r\n")).fields, [{ name: "transfer-encoding", value: "chunked" }]);
  assert.equal(finalBlock(hinted("age: 9\r\n", "age: 2\r\n")).line, "HTTP/1.1 200 OK");
  assert.throws(() => finalBlock("age: 2\r\n\r\n"), /status line/);
  has(maskProblems([{ header: "age", range: [3, 0] }]), "range");
  // A range of one value could never hold a header that two starts send differently.
  has(maskProblems([{ header: "age", range: [0, 0] }]), "age's range is not [low, high] with low under high");
  assert.deepEqual(maskProblems([{ header: "age", range: [0, 1] }]), []);
  // A header with a range that did not differ in these two starts is refused in words that say
  // what the kit takes "can differ" to mean and what the plan's author can do; one without a
  // range has nothing more to be told.
  const [ranged] = starts([{ header: "age", range: [0, 3] }], one, two), [plain] = starts([{ header: "etag" }], one, one);
  for (const word of ["The kit shows that by the two starts it makes and does not take it on the plan's word", "that can differ between starts and did not in these two stops the run here", "The plan's author can leave it out of the mask", "or ask on the pull request whether the rule lets a range stand on the plan's word"]) assert.ok(ranged.includes(word), word);
  assert.ok(plain.endsWith("only a value that differs between starts is masked"), plain);
  // One stated value cannot differ between two starts, so the kit takes a range alone.
  has(maskProblems([{ header: "age", value: "3" }]), "a field other than header and range");
  has(maskProblems([{ header: "etag" }, { header: "ETag" }]), "named twice");
  assert.deepEqual(maskProblems([]), []);
});

// Results as run.sh leaves them, for a plan with K = 5 and R = 2 (the bound is the 5th of 5, the
// largest placement median, and the lower bound the smallest) and a pilot of 30. change(c, i) is
// the change every pair of placement i of comparison c shows: a number, for user and kernel
// cycles alike, or { u, k } for each. sizedFrom: results given to plan.mjs as --sized-from; dry:
// the dry run's variables (DRY_K and the others); model: the host's CPU model.
const row = (at, size, align, rest) => `${at.toString(16)} ${at.toString(16)} ${size.toString(16)} ${align} ${rest}`;
const MAP = (align, late = ".text.crc") => [row(0x1000, 0x400, 64, ".text"), row(0x1000, 0x40, 16, "        /usr/lib/Scrt1.o:(.text)"), row(0x1000, 0, 1, "                _start"),
  row(0x1040, 0x100, align, "        /t/out/libc.a(compress.o):(.text.fill)"), row(0x1040, 0, 1, "                fill"), row(0x1140, 0x20, 16, `        /t/out/libc.a(crc.o):(${late})`), row(0x1140, 0, 1, "                crc"),
  row(0x3000, 0x40, 8, ".data")].join("\n") + "\n";
let made = 0;
const PROBE = "fn main() {}\n";
const numbered = (edit = () => {}) => (p) => { p.R = 2; p.workloads[0].K = 5; p.workloads[0].sizedFrom = "an A/A made up for a test"; p.pilot = { K: 30, why: "made up for a test" }; edit(p); };
function results({ part = "gated", change = () => 0, edit = () => {}, align = 16, map = MAP(align), touch = () => {}, sizedFrom = null, phaseFrom = null, retryFrom = null, refused = null, dry = null, model = "Made-up CPU", runId = RUN } = {}) {
  const dir = join(tmp, `run-${++made}`), work = join(dir, "work"), res = join(work, "results");
  mkdirSync(join(dir, "probe", "src"), { recursive: true });
  writeFileSync(join(dir, "probe", "src", "main.rs"), PROBE);
  const input = plan(numbered(edit)), workload = input.workloads[0].name;
  writeFileSync(join(dir, "plan.json"), JSON.stringify(input, null, 1));
  const env = { ...process.env, ...(dry ? { DRYRUN: "1", ...dry } : {}) };
  if (!dry) delete env.DRYRUN;
  const made_ = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), part, workload, work,
    ...(sizedFrom ? ["--sized-from", sizedFrom] : []), ...(phaseFrom ? ["--phase-from", phaseFrom] : []), ...(retryFrom ? ["--retry-from", retryFrom] : [])], { encoding: "utf8", env });
  if (refused) {
    assert.equal(made_.status, 1, made_.stderr);
    assert.match(made_.stderr, refused);
    assert.ok(!existsSync(work));
    return;
  }
  assert.equal(made_.status, 0, made_.stderr);
  const r = JSON.parse(readFileSync(join(work, "plan", "resolved.json"), "utf8")), second = align > 16;
  cpSync(join(work, "plan"), join(res, "plan"), { recursive: true });
  cpSync(join(dir, "probe"), join(res, "probe"), { recursive: true });
  const put = (f, text) => { mkdirSync(dirname(join(res, f)), { recursive: true }); writeFileSync(join(res, f), text); };
  if (dry) put("DRYRUN", "DRY RUN: a test of the scripts, read for nothing\n");
  put("run-id", `${runId}\n`);
  put("schedule.txt", readFileSync(join(work, "plan", "schedule.txt")));
  put("host-id.txt", `model ${model}\nmicrocode 0x1\nkernel 6.12.0\nos Debian GNU/Linux 13 (trixie)\n`);
  const sha = (name) => Buffer.from(name.padEnd(32, ".")).toString("hex"), used = new Set();
  for (const c of r.comparisons) for (let i = 1; i <= r.P.length; i++) for (const b of sides(c, i, r.P, r.Q, r.balancedPhase)) used.add(b);
  put("sha256.txt", [...r.sides, ...used].map((b) => `${b} ${sha(b)} 1000 bytes\n`).join(""));
  put(join("verify", "verdicts.txt"), [...used].map((b) => `${b} as ${b.replace(/-p\d+$/, "")}: answers: same; body 6077 bytes as received\n`).join(""));
  for (const side of r.sides) { put(join("maps", `${side}.map.gz`), gzipSync(map)); put(`record-${side}.json`, JSON.stringify(record(readMap(map))) + "\n"); }
  for (const b of used) {
    const pad = Number(b.replace(/^.*-p/, ""));
    put(join("layout", `${b}.txt`), `functions in both: 2\nJSON ${JSON.stringify({ ok: true, pad, second })}\n`);
    if (second) put(join("layout", `${b}-map.txt`), `.text: 3 input sections\nJSON ${JSON.stringify({ ok: true, pad, second: 48 })}\n`);
  }
  if (second) put("second-pads.txt", [...used].map((b) => { const pad = Number(b.replace(/^.*-p/, "")); return `${b}: first pad ${pad} (mod 64: ${pad % 64}), second pad 48, .data at 0x3040; .data's offset in a 64-byte line with each size: 16:32 32:48 48:0 64:16\n`; }).join(""));
  const t = (n) => new Date(Date.UTC(2026, 10, 24, 12, 0, 0) + 1000 * n).toISOString().replace(/\.\d+Z$/, "Z");
  for (const s of r.schedule) {
    const [A, B] = sides(s.comparison, s.i, r.P, r.Q, r.balancedPhase), p = join(s.comparison, `p${String(s.i).padStart(3, "0")}`), x = change(s.comparison, s.i, A, B);
    put(join(p, "placement.txt"), [`comparison ${s.comparison} placement ${s.i} workload ${workload}`, `A ${A} ${sha(A)}`, `B ${B} ${sha(B)}`, `run ${runId}`, `plan ${r.plan}`, `seq ${s.seq}`, `started ${t(100 * s.seq)}`, `ended ${t(100 * s.seq + 90)}`].join("\n") + "\n");
    put(join(p, "answers", "verdict.txt"), "answers: same\n");
    const u = typeof x === "number" ? x : x.u, k_ = typeof x === "number" ? x : x.k;
    const line = (pair, version, on) => `${pair},${version},100000,${Math.round(3e9 * (1 + on * u))},${Math.round(1e9 * (1 + on * k_))},9000000000,2000000\n`;
    put(join(p, `counts-${workload}.csv`), "pair,version,requests,cycles_u,cycles_k,instructions_u,L1_icache_load_misses_u\n" + Array.from({ length: r.R }, (_, k) => (k % 2 ? line(k + 1, "head", 1) + line(k + 1, "base", 0) : line(k + 1, "base", 0) + line(k + 1, "head", 1))).join(""));
  }
  touch(res, put, r);
  return res;
}
const near = (got, want) => assert.ok(Math.abs(got - want) < 1e-6, `${got} is not ${want}`);
/** What follows every reading of a K the kit did not check, as these made-up plans' K = 5 is not. */
const U = "; K not checked by the kit";
// The order the pilot's 30 placements run in, and 30 medians of a spread (in hundredths of a
// percent a step), shuffled over it: alike over time and centred on zero, so eligible.
const ORDER = schedule("pilot", "plain", 30, EXAMPLE.workloads[0].seed).map((s) => s.i), MIX = shuffled(30, rng(11));
const even = (step = 1) => (c, i) => (step * (MIX[ORDER.indexOf(i)] - 15.5)) / 10000;
/** The same medians rising through the run, the k-th placement run showing (k - 15.5) steps: not alike over time. */
const DRIFT = (c, i) => (ORDER.indexOf(i) - 14.5) / 10000;
/** Thirty normal draws at a spread and a K where one kept model's count passes and the other's does not. */
const SPLIT = { seed: 3, sd: 0.004, K: 7, passes: [false, true] };

test("pass: the change's bound under +1% and the A/A resolved in both readings", () => {
  const r = legacyReport(results({ change: (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : 0.002 + i / 1000) }));
  assert.equal(r.exit, 0);
  assert.deepEqual([r.json.gated.resolution, r.json.gated.margin, r.json.gated.reading], ["resolved", "meets +1%", `pass${U}`]);
  // A/A medians -0.2% to +0.2%: bounds +0.2% as recorded and (1 / 0.998 - 1) with the labels swapped.
  near(r.json.gated.aaBound, 0.002);
  near(r.json.gated.aaBoundSwapped, 1 / 0.998 - 1);
  near(r.json.gated.aaMin, -0.002);
  near(r.json.gated.changeBound, 0.007);
  near(r.json.gated.changeMedian, 0.005);
  for (const word of ["| change-plain | 5 of 5 | +0.50% | +0.70% |", "A/A: **resolved**", "The margin is +1% with no floor.", "the plan declares no reduction for this workload, so none is read", "this A/A records no placement spread", "## Code aligned beyond 16 bytes", "Neither side has such a section", "the 5th smallest of the 5 placement medians and the lower bound the 1st", "cycles, kernel", "L1 instruction-cache misses, user"]) assert.ok(r.md.includes(word), word);
  assert.ok(!r.md.includes("DRY RUN"));
  // Nothing checked this plan's K, a number: no reading is a bare pass, and report.json says so.
  for (const word of ["`plain`: **pass; K not checked by the kit** (meets +1%).", "| **meets +1%; K not checked by the kit** |", "K = 5 is the plan's number, which the plan says was sized from: an A/A made up for a test. **The kit did not check it**"]) assert.ok(r.md.includes(word), word);
  assert.ok(!/\*\*(pass|meets \+1%)\*\*/.test(r.md));
  assert.deepEqual([r.json.sized, r.json.sizedFrom], [null, "an A/A made up for a test"]);
  // The split is reported as cycles are: user and kernel move alike in these made-up counts.
  near(r.json["change-plain"].measures["cycles, user"].recorded.bound, 0.007);
  near(r.json["change-plain"].measures["instructions, user"].recorded.bound, 0);
});

const fixed = (K = "ordinary") => (p) => {
  p.R = 4;
  p.load = { threads: 2, connections: 64, seconds: 3 };
  p.host.cpuModel = null;
  delete p.pilot;
  Object.assign(p.workloads[0], { K, reads: ["margin"], recordsSpread: false });
  delete p.workloads[0].sizedFrom;
};

function workerResults() {
  const runId = `sealed-v1-${RUN}`;
  const edit = (p) => { delete p.pilot; Object.assign(p, JSON.parse(readFileSync(multi))); };
  const hash = (b) => createHash("sha256").update(b).digest("hex");
  return results({ edit, runId, change: (c) => c === "aa-multiworker" ? 0.001 : 0.005, touch(res, put, r) {
    const proof = answerProof(JSON.parse(readFileSync(multi)).workloads[0]);
    const shas = new Map(readFileSync(join(res, "sha256.txt"), "utf8").trim().split("\n").map((l) => l.split(" ")));
    for (const [b, sha] of shas) if (b.includes("-p")) {
      const side = b.replace(/-p\d+$/, "");
      put(join("verify", `${b}.log`), sameHandoff(put, join("verify", b, "answers"), proof, undefined,
        `${runId} ${shas.get(side)} ${b} ${sha}`, undefined, r.workload));
    }
    for (const s of r.schedule) {
      const p = join(s.comparison, `p${String(s.i).padStart(3, "0")}`);
      const receipt = join(p, "placement.txt"), file = join(p, `counts-${r.workload}.csv`);
      const original = readFileSync(join(res, receipt), "utf8");
      const scope = hash(original.split("\n").slice(0, 6).join("\n") + "\n");
      const confirmed = sameHandoff(put, join(p, "answers"), proof, undefined, undefined, scope, r.workload);
      put(join(p, "answers", "confirmed.txt"), confirmed);
      const [header, ...rows] = readFileSync(join(res, file), "utf8").trim().split("\n");
      const csv = [header + ",workers_sha256", ...rows.map((row, i) => {
        const [pair, side] = row.split(","), id = 100 + 100 * s.seq + 2 * i;
        const sample = (ticks) => JSON.stringify({ cpus: r.workerCpus.join(","), workers: [0, 1].map((j) =>
          ({ tid: String(id + j), start: String(id), ticks, served: ticks ? 50000 : 0 })) });
        const log = `${scope} ${pair} ${side}\n${sample(0)}\n${sample(100)}\n`;
        put(join(p, `turn-${pair}-${side}.perf.tools.log`), log);
        return row + "," + hash(log);
      })].join("\n") + "\n";
      put(file, csv);
      const answer = confirmed.trim().slice(-64);
      const counts = hash(`placement-counts/v1\n${scope}\n${answer}\n${hash(csv)}\n`);
      put(receipt, original.replace(/^ended /m, `answers sha256 ${answer}\ncounts sha256 ${counts}\nended `));
    }
  } });
}

test("multiworker reads process counts per request with its own two-direction A/A", () => {
  const dir = workerResults();
  refusedMarker(dir, "--legacy");
  const r = legacyReport(dir);
  assert.equal(r.exit, 0, r.md);
  assert.match(r.md, /Two per-core workers share CPUs 2, 3/);
  assert.match(r.md, /Figures are per request/);
  near(r.json.gated.aaBound, 0.001);
  near(r.json.gated.aaBoundSwapped, 1 / 1.001 - 1);
  near(r.json.gated.changeBound, 0.005);
  const log = (p, turn) => join(dir, "aa-multiworker", p, `turn-${turn}.perf.tools.log`);
  const target = log("p001", "1-base"), saved = readFileSync(target, "utf8");
  for (const other of [log("p001", "1-head"), log("p001", "2-base"), log("p002", "1-base")]) {
    const foreign = readFileSync(other, "utf8");
    assert.notEqual(foreign, saved);
    writeFileSync(target, foreign);
    const swapped = legacyReport(dir);
    assert.equal(swapped.exit, 1);
    assert.equal(swapped.json.gated.aaBound, null);
    assert.match(swapped.md, /worker observations do not match the sealed turn/);
  }
  writeFileSync(target, saved.replace('"ticks":100', '"ticks":101'));
  assert.match(legacyReport(dir).md, /worker observations do not match the sealed turn/);
  writeFileSync(target, "");
  assert.match(legacyReport(dir).md, /worker observations do not match the sealed turn/);
  writeFileSync(target, saved);
  assert.equal(legacyReport(dir).exit, 0);
  writeFileSync(join(dir, "run-id"), RUN + "\n");
  assert.match(legacyReport(dir).md, /two workers require sealed placement counts/);
  const file = join(dir, "plan", "resolved.json");
  writeFileSync(file, JSON.stringify({ ...JSON.parse(readFileSync(file)), workerCpus: [2] }));
  assert.match(legacyReport(dir).md, /workerCpus is not what plan.mjs gives/);
});

test("fixed PR classes pin K, the measured load and the +2% margin without pilot sizing", () => {
  for (const [kind, K] of Object.entries({ ordinary: 23, delay: 51, pipeline: 33, brotli: 80 })) {
    const p = plan(fixed(kind));
    assert.deepEqual(problems(p), []);
    const gated = resolve(p, "gated", "plain", { K: 5 });
    assert.deepEqual([gated.K, gated.fixedK, gated.margin, gated.schedule.length], [K, kind, 0.02, 2 * K]);
    assert.match(declaration(gated).join("\n"), /the margin \(\+2%, no floor\)/);
    assert.throws(() => resolve(p, "pilot", "plain"), /no pilot/);
    p.workloads[0].retry = true;
    assert.deepEqual(problems(p), []);
    const retry = resolve(p, "gated", "plain");
    assert.deepEqual([retry.K, retry.retry, retry.margin], [Math.ceil(1.5 * K), true, 0.02]);
    assert.match(declaration(retry).join("\n"), /predeclared retry/);
  }
  for (const K of ["other", "constructor", ["ordinary"]]) has(problems(plan(fixed(K))), "a fixed PR class");
  const refuse = (edit, reason) => has(problems(plan((p) => { fixed()(p); edit(p); })), reason);
  refuse((p) => { p.R = 3; }, "needs R = 4");
  refuse((p) => { p.workloads[0].retry = false; }, "retry: true or absent");
  has(problems(plan((p) => { p.workloads[0].retry = true; })), "only with a fixed PR class");
  refuse((p) => { p.load.seconds = 2; }, "3 s turns");
  refuse((p) => { p.host.cpuModel = "Xeon"; }, "host.cpuModel: null");
  refuse((p) => { p.pilot = { K: 100 }; }, "no pilot");
  refuse((p) => { p.workloads[0].sizedFrom = "another run"; }, "only with such a K");
  refuse((p) => { p.workloads[0].balancedPhase = true; }, "balanced blocks");
  refuse((p) => { p.workloads[0].recordsSpread = true; }, "standing spread");
  refuse((p) => { p.workloads[0].reads = ["reduction"]; p.workloads[0].reduction = 0.01; }, "reads the margin");
});

test("fixed K reports the user equivalent, enforces both upper bounds, and fails closed on tampering", () => {
  const edit = fixed();
  const read = (change, touch) => legacyReport(results({ edit, change, touch }));
  const pass = read(() => 0.015);
  assert.deepEqual([pass.json.K, pass.json.sized, pass.json.gated.fixedK, pass.json.gated.reading], [23, null, "ordinary", "pass"]);
  near(pass.json.gated.userEquivalent, 0.02 / 0.75);
  assert.equal(pass.json.gated.aaDiagnostics.K, 23);
  assert.match(pass.md, /Same-run A\/A pilot diagnostics \(not a second gate\)/);
  for (const text of ["lag-1 autocorrelation", "Spearman's correlation", "zero inside", "Shapiro-Wilk", "Anderson-Darling"]) has([pass.md], text);
  // A persistent A/A shift below the margin can fail the eligibility screen without vetoing a pass.
  const screened = read((c) => c === "aa-plain" ? 0.01 : 0);
  assert.equal(screened.json.gated.aaDiagnostics.eligible, false);
  assert.equal(screened.json.gated.reading, "pass");
  assert.match(pass.md, /of total cycles is \+2\.67% of base's user cycles if kernel cycles stay fixed/);
  assert.equal(pass.json.gated.shadowCurtailment.checks.aaSwappedMargin.threshold, 0.02);
  assert.equal(read((c) => c === "aa-plain" ? 0 : 0.021).json.gated.margin, "misses +2%");
  for (const aa of [0.021, -0.021]) {
    const not = read((c) => c === "aa-plain" ? aa : -0.05);
    assert.equal(not.json.gated.reading, "not resolved");
  }
  const tampered = read(() => 0, (dir, put, r) => put(join("plan", "resolved.json"), JSON.stringify({ ...r, margin: 0.01 })));
  assert.equal(tampered.exit, 2);
  has(tampered.json.refused, "resolved.json's margin is not what plan.mjs gives");
});

test("a fixed class cannot pass with an incomplete A/A even when the change is complete", () => {
  const r = legacyReport(results({ edit: fixed(), change: () => 0, touch: (dir) => {
    rmSync(join(dir, "aa-plain", "p001", "placement.txt"));
  } }));
  assert.equal(r.exit, 1);
  assert.deepEqual(r.json.complete, { "aa-plain": false, "change-plain": true });
  assert.deepEqual([r.json.gated.aaBound, r.json.gated.aaBoundSwapped], [null, null]);
  assert.equal(r.json.gated.aaDiagnostics.eligible, false);
  assert.equal(r.json.gated.margin, "the A/A has no bound: does not pass");
});

test("a fixed-class retry requires the complete matching first run and records its report digest", () => {
  const edit = (p) => { fixed()(p); p.workloads[0].retry = true; };
  const unresolved = (c) => c === "aa-plain" ? 0.03 : 0;
  results({ edit, refused: /needs its first run's results/ });
  const pass = freshResults({ edit: fixed() });
  results({ edit, retryFrom: pass, refused: /A\/A must read "not resolved"/ });
  const first = freshResults({ edit: fixed(), change: unresolved, runId: RUN });
  results({ edit: (p) => { edit(p); p.workloads[0].seed++; }, retryFrom: first, refused: /match the first run's plan and inputs/ });
  const retry = freshResults({ edit, retryFrom: first, change: unresolved });
  const replay = report(retry);
  assert.equal(replay.exit, 0);
  assert.match(replay.md, /K = 35 is the retry size for PR class ordinary \(class K = 23\)/);
  const digest = spawnSync(process.execPath, [join(here, "report.mjs"), "--recompute-digest", first], { encoding: "utf8" });
  assert.equal(digest.status, 0, digest.stderr);
  assert.deepEqual(replay.json.gated.retryAdmission, { run: `sealed-v2-${RUN}`, report: digest.stdout.trim() });
  assert.equal(recompute(retry).status, 0);
  results({ edit, retryFrom: retry, refused: /A\/A must read "not resolved"/ });
  rmSync(join(first, "change-plain", "p001", "placement.txt"));
  results({ edit, retryFrom: first, refused: /first run must be complete/ });
  const path = join(retry, "plan", "resolved.json");
  const saved = JSON.parse(readFileSync(path, "utf8"));
  delete saved.retryAdmission;
  writeFileSync(path, JSON.stringify(saved));
  has(report(retry).json.refused, "no usable first report digest");
});

test("shadow curtailment waits for the late placement that can flip the margin", () => {
  const seed = 3;
  const edit = (p) => { p.workloads[0].K = 8; p.workloads[0].seed = seed; };
  const order = schedule("gated", "plain", 8, seed)
    .filter((s) => s.comparison === "change-plain").map((s) => s.i);
  assert.notEqual(order.at(-1), 8, "the late placement must not also be last in index order");
  const change = (last) => (c, i) => c === "aa-plain" ? 0 : i === order[0] ? 0.02 : i === order.at(-1) ? last : 0;
  const miss = legacyReport(results({ edit, change: change(0.02) }));
  const pass = legacyReport(results({ edit, change: change(0) }));
  for (const [r, holds, gate] of [[miss, false, "misses +1%"], [pass, true, "meets +1%"]]) {
    assert.equal(r.exit, 0);
    assert.equal(r.json.gated.margin, gate);
    assert.equal(r.json["change-plain"].placements.length, 8);
    const shadow = r.json.gated.shadowCurtailment;
    assert.equal(shadow.settledAt, 8);
    assert.deepEqual(shadow.outcomes, { resolution: 7, margin: 8 });
    assert.deepEqual(shadow.checks.aaRecordedMargin, { rank: 7, operator: "<", threshold: 0.01, turn: 7, holds: true, verdictSettled: false });
    assert.deepEqual(shadow.checks.changeMargin, { rank: 7, operator: "<", threshold: 0.01, turn: 8, holds, verdictSettled: true });
    assert.match(r.md, /Fixed-K curtailment \(shadow only\)/);
    assert.match(r.md, /The A\/A resolution and declared gate outcomes were fixed after paired placement 8 of 8 \(resolution: 7; margin: 8\) if the remaining placements are valid\./);
  }
  const incomplete = legacyReport(results({ edit, change: change(0), touch: (res) => {
    rmSync(join(res, "change-plain", `p${String(order.at(-1)).padStart(3, "0")}`, "placement.txt"));
  } }));
  assert.equal(incomplete.exit, 1);
  assert.equal(incomplete.json.gated.shadowCurtailment, undefined);
});

test("the shadow report includes reduction rows only when the run reads the reduction", () => {
  const read = (reads) => legacyReport(results({
    edit: (p) => Object.assign(p.workloads[0], { reads, reduction: 0.02 }),
    change: (c) => c === "change-plain" ? -0.03 : 0,
  }));
  const both = read(["margin", "reduction"]), margin = read(["margin"]);
  for (const r of [both, margin]) assert.equal(r.exit, 0);

  const reductionChecks = (r) => Object.fromEntries(
    Object.entries(r.json.gated.shadowCurtailment.checks).filter(([name]) => name.endsWith("Reduction")),
  );
  const check = (rank, operator) => ({ rank, operator, threshold: -0.02, turn: 5, holds: true, verdictSettled: true });
  assert.deepEqual(reductionChecks(both), {
    aaRecordedReduction: check(1, ">"),
    aaSwappedReduction: check(1, ">"),
    changeReduction: check(5, "<="),
  });
  assert.equal(both.json.gated.shadowCurtailment.outcomes.reduction, 5);
  assert.deepEqual(reductionChecks(margin), {});
  assert.deepEqual(margin.json.gated.shadowCurtailment.outcomes, { resolution: 5, margin: 5 });
  for (const label of ["A/A as recorded", "A/A labels swapped", "Change"]) {
    const row = `| ${label}: reduction |`;
    assert.ok(both.md.includes(row), row);
    assert.ok(!margin.md.includes(row), row);
  }
});

test("an undeclared workload keeps the fixture's resolution, schedule and non-shadow reports byte for byte", () => {
  // Keep the original compiler label in this byte fixture when the runnable example advances.
  const res = results({ edit: (p) => { p.probe.toolchain = "1.100.0"; },
    change: (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : 0.002 + i / 1000) });
  const r = legacyReport(res), sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const legacy = join(res, "plan", "mask.sed");
  assert.equal(existsSync(legacy), false, "a new plan writes only the JSON mask");
  writeFileSync(legacy, "s/^.*$/not an answer/\n");
  assert.deepEqual(legacyReport(res), r, "a saved plan's unused sed file does not change its report");
  const pilot = resolve(EXAMPLE, "pilot", "plain");
  const md = r.md.replace(/^## Fixed-K curtailment \(shadow only\)\n[\s\S]*?(?=^## )/m, "");
  const json = structuredClone(r.json);
  delete json.gated.shadowCurtailment;
  assert.deepEqual([
    sha(declaration(pilot).join("\n")), sha(readFileSync(join(res, "plan", "resolved.json"))), sha(readFileSync(join(res, "schedule.txt"))),
    sha(md), sha(JSON.stringify(json, null, 1) + "\n"),
  ], [
    "fc3e5ea5a30cf90d1cbb40833cf408376a59d28398321acfcc5eff645fa636e2",
    "74f1d745e5d53956053c0f8c0d9a50aaf4a20607e0c81dc03189a029783c488e",
    "fa2881393196f9917a868cca6cef937f74968fe372ccf6f62e553ef98a02ca38",
    "9117ffd8a82f6e8971ca33562e4939a62fb21c6edcbc1810b38e7f441aa8810a",
    "90e8c6e1ed1c5ef71b3dd969f1e736d50495266c2a6376dcccb91b4481df22ae",
  ]);
});

test("miss: the change's bound at or above +1% with a resolved A/A", () => {
  const r = legacyReport(results({ change: (c, i) => (c === "change-plain" && i === 4 ? 0.012 : 0) }));
  assert.equal(r.exit, 0);
  assert.deepEqual([r.json.gated.margin, r.json.gated.reading], ["misses +1%", `miss${U}`]);
  assert.ok(r.md.includes(`\`plain\`: **miss${U}**`));
});

test("the gate is user and kernel cycles together: a change that lowers one and raises the other", () => {
  // User cycles (3 of every 4) fall 2% and kernel cycles rise 12%: +1.50% a request in every
  // placement, a miss, though user cycles alone would pass.
  const r = legacyReport(results({ change: (c) => (c === "change-plain" ? { u: -0.02, k: 0.12 } : 0) }));
  near(r.json.gated.changeBound, 0.015);
  assert.deepEqual([r.json.gated.margin, r.json.gated.reading], ["misses +1%", `miss${U}`]);
  near(r.json["change-plain"].measures["cycles, user"].recorded.bound, -0.02);
  near(r.json["change-plain"].measures["cycles, kernel"].recorded.bound, 0.12);
});

test("not resolved: an A/A bound at or above +1% in either reading, whatever the change's bound", () => {
  const up = legacyReport(results({ change: (c, i) => (c === "aa-plain" ? (i === 2 ? 0.015 : 0) : -0.05) }));
  assert.deepEqual([up.json.gated.resolution, up.json.gated.margin, up.json.gated.reading], ["not resolved", "not resolved: does not pass", `not resolved${U}`]);
  assert.ok(up.md.includes(`\`plain\`: **not resolved${U}**`));
  // A list that ran faster lowers the recorded bound and raises the swapped one.
  const down = legacyReport(results({ change: (c, i) => (c === "aa-plain" ? (i === 2 ? -0.015 : 0) : -0.05) }));
  near(down.json.gated.aaBound, 0);
  near(down.json.gated.aaBoundSwapped, 1 / 0.985 - 1);
  assert.equal(down.json.gated.reading, `not resolved${U}`);
});

test("no bound: a placement that failed leaves its comparison without one, and nothing passes", () => {
  // A placement whose pairs were not all in has no "ended" line and half its rows.
  const cut = (c) => (res, put) => { put(join(c, "p003", "placement.txt"), readFileSync(join(res, c, "p003", "placement.txt"), "utf8").replace(/ended .*\n$/, "")); };
  const change = legacyReport(results({ touch: cut("change-plain") }));
  assert.equal(change.exit, 1);
  assert.deepEqual([change.json.gated.margin, change.json.gated.reading, change.json.gated.changeBound], ["no bound: does not pass", `no bound${U}`, null]);
  assert.ok(change.md.includes("**change-plain has no bound** (4 of 5 placements read; none is rerun, replaced or dropped)"));
  const aa = legacyReport(results({ touch: cut("aa-plain") }));
  assert.deepEqual([aa.json.gated.resolution, aa.json.gated.margin, aa.json.gated.reading], ["no bound", "the A/A has no bound: does not pass", `no bound${U}`]);
  // Fewer than R valid pairs; a placement that never ran; counts that are not this kit's.
  const short = legacyReport(results({ touch: (res, put) => { put(join("change-plain", "p001", "counts-plain.csv"), readFileSync(join(res, "change-plain", "p001", "counts-plain.csv"), "utf8").split("\n").slice(0, 3).join("\n") + "\n"); } }));
  has(short.json.problems["change-plain"], "p001: pairs 1, not 1..2");
  const gone = legacyReport(results({ touch: (res) => rmSync(join(res, "aa-plain", "p005"), { recursive: true }) }));
  has(gone.json.problems["aa-plain"], "p005: no placement.txt");
  const other = legacyReport(results({ touch: (res, put) => put(join("change-plain", "p002", "answers", "verdict.txt"), "answers: differ\n") }));
  has(other.json.problems["change-plain"], "p002: its two binaries' answers were not compared and passed");
  assert.equal(other.json.gated.reading, `no bound${U}`);
  // A row read twice, a counter that counted nothing, and a placement another run left.
  const csv = join("change-plain", "p004", "counts-plain.csv"), rows = (res) => readFileSync(join(res, csv), "utf8").split("\n");
  const twice = legacyReport(results({ touch: (res, put) => { const l = rows(res); put(csv, [...l.slice(0, 2), l[1], ...l.slice(2)].join("\n")); } }));
  has(twice.json.problems["change-plain"], "p004: pair 1 base: 2 rows");
  assert.equal(twice.json.gated.changeBound, null);
  for (const column of [2, 3, 4, 5, 6]) {
    const zero = legacyReport(results({ touch: (res, put) => { const l = rows(res); l[1] = l[1].split(",").map((v, j) => (j === column ? "0" : v)).join(","); put(csv, l.join("\n")); } }));
    has(zero.json.problems["change-plain"], "p004: unusable row 1,base,");
    assert.deepEqual([zero.exit, zero.json.gated.reading], [1, `no bound${U}`]);
  }
  const txt = join("aa-plain", "p002", "placement.txt");
  const left = legacyReport(results({ touch: (res, put) => put(txt, readFileSync(join(res, txt), "utf8").replace("run 0f8fad5b", "run 1f8fad5b")) }));
  has(left.json.problems["aa-plain"], 'p002: placement.txt line 4 is "run 1f8fad5b-d9cb-469f-a165-70867728950e", not "run 0f8fad5b-d9cb-469f-a165-70867728950e"');
  assert.equal(left.json.gated.resolution, "no bound");
});

test("no bound at K = 30: 29 placements have a rank, and an incomplete comparison still has no bound", () => {
  const thirty = (p) => { p.workloads[0].K = 30; };
  const whole = legacyReport(results({ edit: thirty, change: (c, i) => (c === "aa-plain" ? 0 : i / 10000) }));
  // The 20th smallest of 30 changes of 0.01% to 0.30%.
  near(whole.json.gated.changeBound, 0.002);
  assert.equal(whole.json.gated.reading, `pass${U}`);
  const r = legacyReport(results({ edit: thirty, change: (c, i) => (c === "aa-plain" ? 0 : i / 10000), touch: (res) => rmSync(join(res, "change-plain", "p030"), { recursive: true }) }));
  assert.equal(r.exit, 1);
  assert.deepEqual([r.json.gated.changeBound, r.json.gated.margin, r.json.gated.reading], [null, "no bound: does not pass", `no bound${U}`]);
  for (const m of Object.values(r.json["change-plain"].measures)) assert.deepEqual([m.recorded.bound, m.recorded.lower, m.swapped.bound, m.swapped.lower], [null, null, null, null]);
  for (const word of ["**change-plain has no bound** (29 of 30 placements read; none is rerun, replaced or dropped)", "| change-plain | 29 of 30 | +0.15% | none |", `\`plain\`: **no bound${U}** (no bound: does not pass).`]) assert.ok(r.md.includes(word), word);
  // The A/A incomplete: nothing resolves, whatever the change's bound.
  const aa = legacyReport(results({ edit: thirty, touch: (res) => rmSync(join(res, "aa-plain", "p001"), { recursive: true }) }));
  assert.deepEqual([aa.json.gated.aaBound, aa.json.gated.aaBoundSwapped, aa.json.gated.resolution, aa.json.gated.reading], [null, null, "no bound", `no bound${U}`]);
});

test("the benefit side is read only when the plan declares a reduction", () => {
  const edit = (p) => { p.workloads[0].reduction = 0.02; p.workloads[0].reads = ["margin", "reduction"]; };
  const won = legacyReport(results({ edit, change: (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : -0.03 + i / 1000) }));
  assert.equal(won.json.gated.win, `reduction established${U}`);
  assert.ok(won.md.includes("a smallest worthwhile reduction of 2.00%: the change's bound -2.50% against -2.00%"));
  assert.ok(won.md.includes(`with the labels swapped: **reduction established${U}**.`));
  assert.equal(legacyReport(results({ edit, change: (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : -0.024 + i / 1000) })).json.gated.win, `reduction not established${U}`);
  assert.equal(legacyReport(results({ edit, change: (c, i) => (c === "aa-plain" ? (i === 1 ? -0.021 : 0) : -0.04) })).json.gated.win, `not resolved: no win${U}`);
});

test("code aligned beyond 16 bytes: each side's sections and list, and every placement's second pad", () => {
  const r = legacyReport(results({ align: 32 }));
  assert.equal(r.exit, 0);
  for (const word of ["| `.text.fill` | 32 | libc.a(compress.o) |", "| `crc` | libc.a(crc.o) |", "1 aligned beyond 16 bytes, the first after 1 sections; 2 symbols from it on", "Every placement has a second pad", "- head-p320: first pad 320 (mod 64: 0), second pad 48, .data at 0x3040;"]) assert.ok(r.md.includes(word), word);
  assert.equal(r.json.secondPads.length, 15);
  assert.deepEqual(r.json.records.head.aligned, [{ section: ".text.fill", archive: "libc.a", member: "compress.o", align: 32 }]);
  // Without the second pads' lines and map checks nothing is read.
  const none = legacyReport(results({ align: 32, touch: (res) => rmSync(join(res, "second-pads.txt")) }));
  assert.equal(none.exit, 2);
  has(none.json.refused, "no second-pads.txt");
  has(legacyReport(results({ align: 32, touch: (res) => rmSync(join(res, "layout", "base-p320-map.txt")) })).json.refused, "base-p320: no second pad's line with a passing map check");
});

test("refused: results a failed, misconfigured or altered run could leave", () => {
  const refused = (opts, word) => { const r = legacyReport(results(opts)); assert.equal(r.exit, 2, word); has(r.json.refused, word); assert.ok(r.md.startsWith("# Refused")); };
  refused({ touch: (res) => rmSync(join(res, "run-id")) }, "no run-id in the results");
  refused({ touch: (res, put) => put("schedule.txt", readFileSync(join(res, "schedule.txt"), "utf8").split("\n").reverse().join("\n")) }, "schedule.txt is not the seeded order");
  refused({ touch: (res, put) => put(join("plan", "plan.json"), readFileSync(join(res, "plan", "plan.json"), "utf8").replace('"R": 2', '"R": 3')) }, "resolved.json was written for plan");
  refused({ touch: (res, put) => { const f = join("plan", "resolved.json"), j = JSON.parse(readFileSync(join(res, f), "utf8")); j.P[0] += 16; put(f, JSON.stringify(j)); } }, "resolved.json's P is not what plan.mjs gives");
  refused({ touch: (res, put) => put(join("verify", "verdicts.txt"), readFileSync(join(res, "verify", "verdicts.txt"), "utf8").replace(/^head-p320 .*\n/m, "")) }, "head-p320: not verified to answer as its unpadded binary");
  refused({ touch: (res, put) => put(join("layout", "base-p320.txt"), 'JSON {"ok":false,"pad":320,"second":false}\n') }, "base-p320: no passing layout check");
  refused({ touch: (res, put) => put(join("layout", "base-p320.txt"), 'JSON {"ok":true,"pad":336,"second":false}\n') }, "base-p320: no passing layout check for a pad of 320 bytes");
  refused({ touch: (res) => rmSync(join(res, "maps", "head.map.gz")) }, "head: no unpadded map or no record from it");
  refused({ touch: (res, put) => put("record-base.json", '{"inputs":4,"alignments":{"16":4},"aligned":[],"sectionsBefore":4,"list":[]}\n') }, "record-base.json is not what its map gives");
  refused({ touch: (res, put) => put("DRYRUN", "DRY RUN\n") }, "do not agree on whether this is a dry run");
  // What the plan names by path is kept with the results and is what plan.mjs listed: a probe
  // edited, a file added to it or left out, and another request script are each refused.
  const other = "are not the files plan.mjs resolved";
  refused({ touch: (res, put) => put(join("probe", "src", "main.rs"), PROBE + "// edited\n") }, other);
  refused({ touch: (res, put) => put(join("probe", "build.rs"), PROBE) }, other);
  refused({ touch: (res) => rmSync(join(res, "probe"), { recursive: true }) }, other);
  refused({ touch: (res, put) => put(join("plan", "request.lua"), "wrk.method = \"POST\"\n") }, other);
  refused({ touch: (res, put) => put(join("plan", "expect.txt"), "1c1\n") }, other);
  refused({ touch: (res) => rmSync(join(res, "plan", "request.lua")) }, `no ${join("plan", "request.lua")} in the results`);
  // A side whose map shows it has no reading across placements.
  refused({ map: MAP(128) }, "has no reading across placements: 1 input sections of .text are aligned beyond 64 bytes");
  refused({ align: 32, map: MAP(32, ".text._ZN3crc3crc17h0123456789abcdefE") }, "is named for a Rust-mangled symbol and lies at or after the first section aligned beyond 16 bytes");
  // Two placements whose turns overlap did not run one after another.
  refused({ touch: (res, put, r) => { const s = r.schedule[1], f = join(s.comparison, `p${String(s.i).padStart(3, "0")}`, "placement.txt"); put(f, readFileSync(join(res, f), "utf8").replace(/started \S+/, "started 2026-11-24T12:01:45Z")); } }, "the placements did not run one after another");
});

test("new plans refuse opaque scripts; replay cannot qualify a historical custom workload", () => {
  const opaque = (p) => { p.workloads[0].request.script = "post.lua"; };
  has(problems(plan(opaque)), "request.script is opaque");
  const dir = results({ touch: (res, put) => {
    const planFile = join("plan", "plan.json"), resolved = join("plan", "resolved.json");
    const p = JSON.parse(readFileSync(join(res, planFile))), r = JSON.parse(readFileSync(join(res, resolved)));
    const sha = (b) => createHash("sha256").update(b).digest("hex");
    opaque(p);
    const script = join("plan", "request.lua");
    put(script, 'wrk.method = "POST"\n');
    put(planFile, JSON.stringify(p));
    put(resolved, JSON.stringify({ ...r, plan: sha(JSON.stringify(p)), inputs: inputs(join(res, "probe"), join(res, script), null).sha256 }));
  } });
  const got = legacyReport(dir);
  assert.equal(got.exit, 2);
  has(got.json.refused, "request.script is opaque");
});

function sameHandoff(put, dir, proof, digest = "1".repeat(16), verification, placement, workload = "plain", reply) {
  const sha = (b) => createHash("sha256").update(b).digest("hex");
  const repeat = reply?.repeat ? [] : undefined;
  if (reply) {
    digest = sha(reply.body).slice(0, 16);
    for (const [i, name] of ["A", "A-again", "B"].entries()) {
      const raw = reply.heads?.[i] ?? reply.raw;
      put(join(dir, name + ".body"), reply.body);
      put(join(dir, name + ".raw-headers"), raw);
      if (!reply.ordinary304) repeat?.push([[sha(raw), sha(reply.body)]]);
      else if (i < 2) repeat?.push([sha("")]);
    }
  }
  const bodies = `body ${reply?.body.length ?? 12} bytes as received, sha256 ${digest} A and ${digest} B\n`;
  const headers304 = reply?.ordinary304 ? Array(3).fill(sha(reply.raw)) : undefined;
  const seal = JSON.stringify({ outcome: "same", diff: sha(""), bodies: sha(bodies), wire: proof, headers304, verification, placement, repeat }) + "\n";
  for (const [file, data] of [["bodies.txt", bodies], ["diff.txt", ""], ["handoff.json", seal], ["verdict.txt", "answers: same\n"]]) put(join(dir, file), data);
  return `turns: ${workload}: handoff sha256 ${sha(seal)}\n`;
}

test("the runner records distinct machines and boots without exposing raw machine IDs", (t) => {
  const probe = spawnSync("sh", ["-c", "command -v sha256sum"], { timeout: 5000 });
  if (process.platform !== "linux" && probe.status !== 0) return t.skip("requires sh and sha256sum");
  assert.equal(probe.status, 0, String(probe.error ?? probe.stderr));
  const source = readFileSync(join(here, "run.sh"), "utf8").replaceAll("\r\n", "\n");
  const record = source.match(/^record_host_id\(\) \{\n[\s\S]*?^\}/m)?.[0];
  assert.ok(record, "run.sh must write a host identity");
  const firstMachine = "a".repeat(32), secondMachine = "b".repeat(32);
  const firstBoot = "12345678-9abc-def0-1234-56789abcdef0", secondBoot = "12345678-9abc-def0-1234-56789abcdef1";
  const fixtures = [
    [firstMachine, firstBoot], [firstMachine, secondBoot], [secondMachine, firstBoot],
    ["missing", firstBoot], [firstMachine, "missing"],
    ["invalid", firstBoot], [firstMachine, "invalid"],
    ["g" + firstMachine.slice(1), firstBoot], [firstMachine, firstBoot.replace("-", "a")],
    ["0".repeat(32), firstBoot],
  ];
  const got = spawnSync("sh", ["-u", "-c", `
cat() {
    case "$1" in
        /etc/machine-id) [ "$fixture_machine" != missing ] && printf '%s\\n' "$fixture_machine" ;;
        /proc/sys/kernel/random/boot_id) [ "$fixture_boot" != missing ] && printf '%s\\n' "$fixture_boot" ;;
        *) return 1 ;;
    esac
}
awk() { printf '%s\\n' 0x1; }
uname() { printf '%s\\n' fixture-kernel; }
${record}
while [ "$#" -gt 0 ]; do
    fixture_machine=$1 fixture_boot=$2
    record_host_id 'Same CPU model'
    printf 'exit %s\\n' "$?"
    shift 2
done
`, "sh", ...fixtures.flat()], { encoding: "utf8", timeout: 60000 });
  assert.equal(got.status, 0, String(got.error ?? got.stderr));
  const receipts = fixtures.slice(0, 3).map(([machine, boot]) => {
    const id = createHash("sha256").update(`corten-placement/v1\n${machine}\n`).digest("hex");
    return `model Same CPU model\nmicrocode 0x1\nkernel fixture-kernel\nmachine-id ${id}\nboot-id ${boot}\nexit 0\n`;
  });
  assert.equal(got.stdout.replaceAll("\r\n", "\n").replace(/^os .*\n/gm, ""), receipts.join("") + "exit 1\n".repeat(fixtures.length - receipts.length));
});

test("the placement writer does not finish a receipt for changed binary bytes", (t) => {
  const probe = spawnSync("sh", ["-c", "command -v sha256sum"], { timeout: 5000 });
  if (process.platform !== "linux" && probe.status !== 0) return t.skip("requires sh and sha256sum");
  assert.equal(probe.status, 0, String(probe.error ?? probe.stderr));
  // Exercise run.sh's actual placement boundary without starting a server or taking a count.
  const source = readFileSync(join(here, "run.sh"), "utf8").replaceAll("\r\n", "\n");
  const production = source.slice(source.indexOf("nth() {"), source.indexOf('say "== run $RUN_ID'));
  assert.match(production, /^nth\(\).*\none\(\)/s);
  for (const mode of ["unchanged", "changed-before", "changed-during"]) {
    const work = mkdtempSync(join(tmp, "placement-writer-"));
    const bin = join(work, "bin"), res = join(work, "results"), placement = join(res, "p001");
    mkdirSync(bin); mkdirSync(res);
    const sha = data => createHash("sha256").update(data).digest("hex");
    const original = "base bytes\n", other = "head bytes\n";
    writeFileSync(join(bin, "base-p16"), mode === "changed-before" ? "changed bytes\n" : original);
    writeFileSync(join(bin, "head-p16"), other);
    const manifest = `base-p16 ${sha(original)} 11 bytes\nhead-p16 ${sha(other)} 11 bytes\n`;
    for (const root of [bin, res]) writeFileSync(join(root, "sha256.txt"), manifest);
    const result = spawnSync("sh", ["-u", "-s", "--", work.replaceAll("\\", "/"), mode], {
      encoding: "utf8", timeout: 15000,
      input: `
root=$1
mode=$2
B=$root/bin RES=$root/results
W=plain PADS_P=16 PADS_Q=32 RUN_ID=fixture PLAN_SHA=fixture R=1
EXPECT= CPU_DRIVER=0 PLACEMENT_SECONDS=10 KIT=unavailable
# Stand in for the placement child; record only that the runner dispatched it.
timeout() {
    printf '%s\\n' ran >"$root/dispatched"
    printf '%s\\n' 'header' 'a' 'b' >"$RES/p001/counts-plain.csv"
    printf '%s\\n' "answers sha256 ${"0".repeat(64)}" >>"$RES/p001/placement.txt"
    if [ "$mode" = changed-during ]; then printf '%s\\n' later >"$B/head-p16"; fi
}
${production}
one change-plain 1 "$RES/p001" 1
`,
    });
    const receipt = join(placement, "placement.txt");
    const saved = existsSync(receipt) ? readFileSync(receipt, "utf8") : "";
    assert.equal(result.status, mode === "unchanged" ? 0 : 1, `${mode}: ${result.error ?? result.stderr}`);
    assert.equal(existsSync(join(work, "dispatched")), mode !== "changed-before", mode);
    assert.equal(/^ended /m.test(saved), mode === "unchanged", saved);
    if (mode !== "unchanged") assert.match(result.stderr, /build digest mismatch/, mode);
  }
});

function sealedGet(v2, masked = true, header = "x-nonce", options = {}) {
  const at = join("change-plain", "p001", "answers");
  const runId = `sealed-v${v2 ? 2 : 1}-${options.runId ?? RUN}`;
  const reply = options.reply || v2 ? {
    body: "hello world!", raw: "HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\n", ...options.reply, repeat: v2,
  } : undefined;
  const bins = new Set();
  const hash = (b) => createHash("sha256").update(b).digest("hex");
  const headers = (nonce, status = "200 OK", key = "0123456789abcdef") =>
    `HTTP/1.1 ${status}\r\n${header}: ${nonce}\r\n${key ? "corten-shell: " + key + "\r\n" : ""}\r\n`;
  const head1 = headers(1), head2 = headers(2);
  let firstReceipt;
  let starts;
  const dir = results({ ...options, runId, edit: (p) => {
    options.edit?.(p);
    if (masked) p.workloads[0].mask = [{ header }];
  }, touch: (res, put, r) => {
    const plan = JSON.parse(readFileSync(join(res, "plan", "plan.json")));
    // Only legacy replay admits an ordinary GET 304. Fresh plans require exact wire 304.
    if (reply?.ordinary304) {
      plan.workloads[0].status = r.status = 304;
      r.plan = hash(JSON.stringify(plan));
      put("plan/plan.json", JSON.stringify(plan));
      put("plan/resolved.json", JSON.stringify(r));
    }
    const proof = answerProof(plan.workloads[0]);
    const sum = v2 ? raw => hash(hash(raw) + hash(options.reply?.body ?? "ok")) : hash;
    starts = (one, two, run = runId) => `two starts of base: every header the plan masks differs between them (${masked ? header : "none masked"})\nstarts ${run} ${hash(JSON.stringify(proof))} sha256 ${sum(one)} ${sum(two)}\n`;
    put(join("verify", "start-1.raw-headers"), head1);
    put(join("verify", "start-2.raw-headers"), head2);
    if (v2) for (const i of [1, 2]) put(join("verify", `start-${i}.body`), "ok");
    put(join("verify", "starts.txt"), starts(head1, head2));
    put("verify.log", starts(head1, head2));
    for (const s of r.schedule) {
      for (const b of sides(s.comparison, s.i, r.P, r.Q, r.balancedPhase)) bins.add(b);
      const path = join(s.comparison, `p${String(s.i).padStart(3, "0")}`, "answers");
      const receipt = join(path, "..", "placement.txt");
      const original = readFileSync(join(res, receipt), "utf8").replace(/^plan .+$/m, "plan " + r.plan);
      const scope = hash(original.split("\n").slice(0, 6).join("\n") + "\n");
      const confirmed = sameHandoff(put, path, proof, undefined, undefined, scope, "plain", reply);
      put(join(path, "confirmed.txt"), confirmed);
      const answer = confirmed.trim().slice(-64);
      const csv = readFileSync(join(res, path, "..", "counts-plain.csv"));
      const counts = hash(`placement-counts/v1\n${scope}\n${answer}\n${hash(csv)}\n`);
      firstReceipt ??= receipt;
      put(receipt, original.replace(/^ended /m, `answers sha256 ${answer}\ncounts sha256 ${counts}\nended `));
    }
    const sha = (name) => Buffer.from(name.padEnd(32, ".")).toString("hex");
    for (const b of bins) {
      const side = b.replace(/-p\d+$/, "");
      put(join("verify", `${b}.log`), sameHandoff(put, join("verify", b, "answers"), proof, undefined, `${runId} ${sha(side)} ${b} ${sha(b)}`, undefined, "plain", reply));
    }
    if (v2) verificationLines(res, put, bins);
    options.touch?.(res, put, r);
  } });
  return { dir, at, runId, bins, hash, headers, head1, head2, firstReceipt, starts };
}

function verificationLines(res, put, bins) {
  put("verify.log", readFileSync(join(res, "verify/starts.txt"), "utf8") + verificationSummary(bins.size));
  for (const b of bins) put(join("verify", b, "answers/confirmed.txt"), readFileSync(join(res, "verify", b + ".log")));
  put("verify/verdicts.txt", [...bins].map(b =>
    `${b} as ${b.split("-")[0]}: answers: same; ${readFileSync(join(res, "verify", b, "answers/bodies.txt"))}`).join(""));
}

const verificationSummary = n => `verify: ${n} placements answer as their unpadded binary\n`;

// The ordinary K=5 gated fixture verifies ten base pads and five head pads.
function replaceStarts(dir, text, v2 = true) {
  writeFileSync(join(dir, "verify/starts.txt"), text);
  writeFileSync(join(dir, "verify.log"), text + (v2 ? verificationSummary(15) : ""));
}

// Run both readers on exactly the same evidence, without letting either
// reader's report.json become input to the other. No checkout or network.
function originalReader() {
  const base = "fe86a7594ff4608433e8be10a6b515c72d15d45e";
  const root = join(tmp, "original"), kit = join(root, "bench", "placement");
  mkdirSync(root);
  const git = (...args) => spawnSync("git", args, { cwd: join(here, "../.."), env: { ...process.env, GIT_NO_LAZY_FETCH: "1" } });
  if (git("cat-file", "-e", base).status !== 0) return null;
  const archive = git("archive", base, "bench/placement/*.mjs", "bench/placement/*.lua", ":!*.test.mjs", "bench/request-cost/requests.mjs");
  assert.equal(archive.status, 0, String(archive.error ?? archive.stderr));
  const untar = spawnSync("tar", ["-xf", "-", "-C", root], { input: archive.stdout });
  assert.equal(untar.status, 0, String(untar.error ?? untar.stderr));
  return kit;
}

const originalKit = originalReader();
function differential(t, label, dir, exit = 0) {
  if (!originalKit) return;
  const file = join(dir, "report.json");
  const read = root => {
    const run = (...args) => spawnSync(process.execPath, [join(root, "report.mjs"), ...(root === here ? ["--legacy"] : []), ...args, dir]);
    const digest = run("--recompute-digest"), r = run();
    assert.equal(r.status, exit, label + ": " + r.stderr + r.stdout.toString().slice(0, 500));
    if (root === here) for (const result of [r, digest]) assert.match(result.stderr.toString(), /main's legacy checks/);
    const json = readFileSync(file);
    rmSync(file);
    assert.equal(digest.status, exit, label + ": " + digest.stderr);
    assert.equal(digest.stdout.toString(), exit ? "" : createHash("sha256").update(json).digest("hex") + "\n");
    return { md: r.stdout, json, digest: digest.stdout.toString().trim() };
  };
  const original = read(originalKit);
  assert.deepEqual(read(here), original, label);
  t.diagnostic(`${label}: ${exit}/${exit} ${original.digest || "no digest"}`);
}

test("legacy differential against fe86a7594f", t => {
  if (!originalKit) return t.skip("requires the pre-v2 Git tree");
  const check = (...args) => differential(t, ...args);
  check("bare GET", results());
  check("v1 unmasked", sealedGet(false, false).dir);
  const diagnostic = sealedGet(false).dir, log = join(diagnostic, "verify.log");
  writeFileSync(log, "unrelated diagnostic\n" + readFileSync(log));
  check("v1 with a diagnostic before the verification log", diagnostic);
  const sha = join(diagnostic, "sha256.txt");
  writeFileSync(sha, "base wrong\n" + readFileSync(sha));
  check("v1 with a shadowed binary digest", diagnostic);
  for (const [label, dir] of [["bare", results()], ["v1", sealedGet(false, false).dir]]) {
    const file = join(dir, "run-id"), id = readFileSync(file, "utf8").trim();
    for (const [name, ending] of [["CRLF", "\r\n"], ["no newline", ""]]) {
      writeFileSync(file, id + ending);
      check(label + " " + name, dir);
    }
  }
  const loose = sealedGet(false, false);
  const resolved = join(loose.dir, "plan/resolved.json");
  writeFileSync(resolved, readFileSync(resolved, "utf8").replace("{", '{"K":-1,'));
  writeFileSync(join(loose.dir, "host-id.txt"), Buffer.concat([readFileSync(join(loose.dir, "host-id.txt")), Buffer.of(255)]));
  writeFileSync(join(loose.dir, "progress.log"), `== run ${loose.runId}: old format`);
  writeFileSync(join(loose.dir, "host.txt"), "legacy host description\n");
  check("v1 duplicate key, invalid UTF-8 and old logs", loose.dir);
  check("v1 workers", workerResults());
  const post = { method: "POST", path: "/post", headers: [], body: "pre\uFEFFpost" };
  check("v1 POST U+FEFF", sealedGet(false, false, undefined, { edit: p => { p.workloads[0].request = post; } }).dir);
  const get = (label, head, tail = "\r\n", status = 200, body = "ok", remove = false) => {
    const header = n => head + "x-nonce: " + n + "\r\n" + tail;
    const { dir, at, starts } = sealedGet(false, true, "x-nonce", {
      edit: p => { p.workloads[0].status = status; }, reply: { raw: header(3), body },
    });
    for (const i of [1, 2]) {
      writeFileSync(join(dir, `verify/start-${i}.raw-headers`), header(i));
      writeFileSync(join(dir, `verify/start-${i}.body`), body);
    }
    for (const f of ["verify/starts.txt", "verify.log"]) writeFileSync(join(dir, f), starts(header(1), header(2)));
    if (remove) rmSync(join(dir, at, "A-again.raw-headers"));
    check(label, dir);
  };
  const ok = "HTTP/1.1 200 OK\r\n", second = ok + "Content-Length: 0\r\n\r\n";
  const upgrade = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n";
  const close = Buffer.of(0x88, 2, 3, 232);
  get("v1 HTTP/1.0", "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n");
  get("v1 switch", upgrade, "\r\n", 101, close);
  get("v1 switch CL0", upgrade + "Content-Length: 0\r\n", "\r\n", 101, close);
  get("v1 interims", "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\n" + ok);
  get("v1 close", ok + "Connection: close\r\n");
  get("v1 trailers", ok + "Transfer-Encoding: chunked\r\n", "\r\nX-End: yes\r\n");
  get("v1 no reason", "HTTP/1.1 200\r\n");
  get("v1 unterminated", ok, "");
  get("v1 HTTP/1.0 chunked", "HTTP/1.0 200 OK\r\nTransfer-Encoding: chunked\r\n");
  get("v1 length mismatch", ok + "Content-Length: 3\r\n");
  get("v1 204 CL0", "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n", "\r\n", 204, "");
  get("v1 switch second", upgrade, "\r\n", 101, second);
  get("v1 switch second missing header", upgrade, "\r\n", 101, second, true);
  const bare = results({ edit: p => { p.workloads[0].status = 101; }, touch(res, put) {
    const at = "change-plain/p001/answers";
    sameHandoff(put, at, undefined, undefined, undefined, undefined, "plain", { raw: upgrade + "\r\n", body: second });
  } });
  check("bare switch second", bare);
  const old = sealedGet(false);
  writeFileSync(join(old.dir, "verify/start-2.raw-headers"), old.head1);
  check("v1 broken seal", old.dir, 2);
});

function freshResults(options) {
  const runId = options.part === "pilot" ? RUN : "0f8fad5b-d9cb-469f-a165-70867728950f";
  return sealedGet(true, false, undefined, { runId, ...options }).dir;
}

for (const v2 of [false, true]) test(`sealed GET v${v2 ? 2 : 1} checks its own verification, placement and mask seals`, () => {
  const { dir, at, runId, bins, hash, headers, head1, head2, firstReceipt, starts } = sealedGet(v2);
  const marked = report(dir, { legacy: !v2 });
  assert.equal(marked.exit, 0, marked.md);
  assert.match(marked.md, /Replay checked the original two-start GET mask proof/);
  assert.doesNotMatch(marked.md, /original GET mask check is not replayed/);
  const put = (file, value) => writeFileSync(join(dir, file), value);
  const planFile = (file) => join("plan", file);
  const tamper = (file, bytes, message) => {
    const original = readFileSync(join(dir, file));
    put(file, bytes);
    try {
      const r = report(dir, { legacy: !v2 });
      assert.equal(r.exit, 2);
      has(r.json.refused, message);
    } finally { put(file, original); }
  };
  tamper(planFile("headers.txt"), "Accept-Encoding: identity\n", "effective GET headers differ");
  tamper(planFile("mask.json"), '[{"header":"x-other"}]\n', "effective GET mask differs");
  tamper(planFile("resolved.json"), JSON.stringify({ ...JSON.parse(readFileSync(join(dir, planFile("resolved.json")))), status: 418 }), "effective GET status differs");
  const maskProof = join("verify", "starts.txt");
  tamper(maskProof, "", "not the ordered mask proof");
  if (v2) tamper(join("verify", "start-2.body"), "no", "its start recorded");
  const headerFile = join("verify", "start-2.raw-headers");
  for (const [second, run, message] of [
    [head1, runId, "two starts"],
    [headers(2, "201 Created"), runId, "does not have the planned status 200"],
    [headers(2).replace("\r\n\r\n", "\r\ncorten-shell: 0123456789abcdef\r\n\r\n"), runId, "corten-shell"],
    [headers(2, "200 OK", "fedcba9876543210"), runId, "corten-shell"],
    [headers(2, "200 OK", null), runId, "corten-shell"],
    [head2, runId.slice(0, -1) + (runId.endsWith("a") ? "b" : "a"), "not the ordered mask proof"],
  ]) {
    put(headerFile, second);
    replaceStarts(dir, starts(head1, second, run), v2);
    try { const r = report(dir, { legacy: !v2 }); assert.equal(r.exit, 2); has(r.json.refused, message); }
    finally { put(headerFile, head2); replaceStarts(dir, starts(head1, head2), v2); }
  }
  tamper("verify.log", "", "does not confirm the saved two-start mask proof");
  put("host.txt", `run sealed-v${v2 ? 1 : 2}-${RUN}\n`);
  if (v2) refusedMarker(dir, "host.txt");
  else assert.equal(legacyReport(dir).exit, 0);
  rmSync(join(dir, "host.txt"));
  const other = join("change-plain", "p002", "answers");
  const receiptFile = join(at, "..", "placement.txt");
  const receipt = readFileSync(join(dir, receiptFile), "utf8");
  const files = ["handoff.json", "confirmed.txt", "bodies.txt", "diff.txt", "verdict.txt"];
  const answerBytes = files.map((f) => readFileSync(join(dir, at, f)));
  for (const f of files) put(join(at, f), readFileSync(join(dir, other, f)));
  const donorReceipt = readFileSync(join(dir, other, "..", "placement.txt"), "utf8");
  put(receiptFile, receipt.replace(/^(?:answers|counts) sha256 .+$/gm, (line) =>
    donorReceipt.split("\n").find((x) => x.startsWith(line.split(" ")[0] + " sha256 "))));
  const wrongSlot = report(dir, { legacy: !v2 });
  for (const [i, f] of files.entries()) put(join(at, f), answerBytes[i]);
  put(receiptFile, receipt);
  const countsFile = join(at, "..", "counts-plain.csv");
  const counts = readFileSync(join(dir, countsFile), "utf8");
  put(countsFile, counts.replace(/^(1,head,\d+,)(\d+)/m, (_, prefix, counter) => prefix + (Number(counter) + 1000)));
  assert.notEqual(readFileSync(join(dir, countsFile), "utf8"), counts, "changed one valid count");
  const wrongCounts = report(dir, { legacy: !v2 });
  put(countsFile, counts);
  assert.deepEqual([wrongSlot.exit, wrongCounts.exit], [1, 1]);
  has(wrongSlot.json.problems["change-plain"], "does not name this run's placement");
  has(wrongCounts.json.problems["change-plain"], "not the placement's recorded counts");
  const reportFile = join(dir, "report.json");
  const saved = JSON.stringify(report(dir, { legacy: !v2 }).json, null, 1) + "\n";
  put("report.json", saved);
  const verified = recompute(dir, !v2);
  assert.equal(verified.status, 0, verified.stderr);
  assert.equal(verified.stdout.trim(), createHash("sha256").update(saved).digest("hex"));
  const tampered = JSON.parse(saved);
  tampered.gated.changeBound = 0.07;
  put("report.json", JSON.stringify(tampered, null, 1) + "\n");
  const rechecked = recompute(dir, !v2);
  assert.equal(rechecked.status, 0, rechecked.stderr);
  assert.equal(rechecked.stdout, verified.stdout);
  const tamperedBytes = readFileSync(reportFile);
  assert.equal(JSON.parse(tamperedBytes).gated.changeBound, 0.07);
  assert.notEqual(createHash("sha256").update(tamperedBytes).digest("hex"), verified.stdout.trim());
  const donor = [...bins].find((b) => b.startsWith("head-p")), target = [...bins].find((b) => b.startsWith("base-p"));
  const targetLog = join("verify", `${target}.log`), targetHandoff = join("verify", target, "answers", "handoff.json");
  const targetBodies = join("verify", target, "answers", "bodies.txt");
  const savedLog = readFileSync(join(dir, targetLog)), savedHandoff = readFileSync(join(dir, targetHandoff)), savedBodies = readFileSync(join(dir, targetBodies));
  const mixed = JSON.parse(savedHandoff);
  if (v2) {
    delete mixed.repeat;
    put(join("verify", target, "answers", "A-again.body"), "hello world?");
  } else {
    mixed.repeat = [[hash("hello world!")], [hash("hello world!")]];
    for (const name of ["A", "A-again"]) put(join("verify", target, "answers", `${name}.body`), "hello world!");
  }
  const seal = JSON.stringify(mixed) + "\n";
  put(targetHandoff, seal);
  put(targetLog, `turns: plain: handoff sha256 ${hash(seal)}\n`);
  const mismatch = report(dir, { legacy: !v2 });
  assert.equal(mismatch.exit, 2);
  has(mismatch.json.refused, v2 ? `${target}: the repeat proof does not match this run's seal version` : "not a handoff the kit writes");
  if (v2) put(join("verify", target, "answers", "A-again.body"), "hello world!");
  // Bodies, verdict, and difference are identical. Moving just a genuine donor seal and its
  // matching stop confirmation must fail on the binary pair, not on incidental body bytes.
  put(targetLog, readFileSync(join(dir, "verify", `${donor}.log`)));
  put(targetHandoff, readFileSync(join(dir, "verify", donor, "answers", "handoff.json")));
  put(targetBodies, readFileSync(join(dir, "verify", donor, "answers", "bodies.txt")));
  const transplanted = report(dir, { legacy: !v2 });
  assert.equal(transplanted.exit, 2);
  has(transplanted.json.refused, `${target}: the handoff does not name this run's verification binary pair`);
  put(targetLog, savedLog);
  put(targetHandoff, savedHandoff);
  put(targetBodies, savedBodies);
  const original = readFileSync(join(dir, firstReceipt), "utf8");
  put(firstReceipt, original.replace(/^started \S+/m, "started 2026-04-31T12:00:00Z"));
  const impossible = report(dir, { legacy: !v2 });
  assert.equal(impossible.exit, 1);
  has(Object.values(impossible.json.problems).flat(), "no valid UTC start and end instants");
  put(firstReceipt, original);
  const verdict = join(dir, at, "verdict.txt");
  writeFileSync(verdict, "answers: differ only as the plan's expected difference says\n");
  const changed = report(dir, { legacy: !v2 });
  assert.equal(changed.exit, 1);
  has(changed.json.problems["change-plain"], "is not the verdict of the outcome");
  put(join(at, "confirmed.txt"), sameHandoff(put, at, undefined, "2".repeat(16)));
  const copied = report(dir, { legacy: !v2 });
  assert.equal(copied.exit, 1, "a consistent donor handoff cannot replace the placement's confirmation");
  has(copied.json.problems["change-plain"], "not the placement's recorded answer seal");
  for (const [i, f] of files.entries()) put(join(at, f), answerBytes[i]);
  const id = join(dir, "run-id");
  writeFileSync(id, `${RUN}\n`);
  const downgraded = report(dir);
  assert.equal(downgraded.exit, 2);
  has(downgraded.json.refused, "predates sealed-v2");
  writeFileSync(id, `${runId}\n`);
  put(receiptFile, receipt.replace(runId, RUN));
  const mismatchId = report(dir, { legacy: !v2 });
  assert.equal(mismatchId.exit, 1);
  has(mismatchId.json.problems["change-plain"], `placement.txt line 4 is "run ${RUN}", not "run ${runId}"`);
  put(receiptFile, receipt);
  writeFileSync(verdict, "answers: same\n");
  rmSync(join(dir, at, "confirmed.txt"));
  const missing = report(dir, { legacy: !v2 });
  assert.equal(missing.exit, 1);
  has(missing.json.problems["change-plain"], "confirmed.txt");
  writeFileSync(id, `sealed-v3-${RUN}\n`);
  has(report(dir).json.refused, "run-id");
  assert.equal(legacyReport(results()).exit, 0);
});

function recompute(dir, legacy = false) {
  return spawnSync(process.execPath, [join(here, "report.mjs"), "--recompute-digest", ...(legacy ? ["--legacy"] : []), dir], { encoding: "utf8" });
}

function refusedMarker(dir, file, legacy = false) {
  const r = report(dir, { legacy }), d = recompute(dir, legacy);
  assert.deepEqual([r.exit, d.status, d.stdout], [2, 2, ""], file);
  has(r.json.refused.map(why => why.replaceAll("\\", "/")), file.replaceAll("\\", "/"));
}

test("a refused CLI replay preserves conflicting report bytes across repeated reads", () => {
  const { dir, runId, at } = sealedGet(true, false);
  const file = join(dir, "report.json");
  const cli = () => spawnSync(process.execPath, [join(here, "report.mjs"), dir]);
  assert.equal(cli().status, 0);
  const saved = readFileSync(file, "utf8");
  for (const conflict of [saved.replace(runId, runId.replace("v2", "v1")), "{"]) {
    writeFileSync(file, conflict);
    for (let i = 0; i < 2; i++) {
      assert.equal(cli().status, 2);
      assert.equal(readFileSync(file, "utf8"), conflict);
      refusedMarker(dir, "report.json");
    }
  }
  writeFileSync(file, saved);
  assert.deepEqual([cli().status, recompute(dir).status], [0, 0]);
  rmSync(join(dir, at, "B.body"));
  assert.deepEqual([cli().status, recompute(dir).status], [1, 1]);
  assert.equal(readFileSync(file, "utf8"), saved);
});

test("a fixed class read with pads alone says so, and a plan 2 may only where a side has code aligned beyond 16 bytes", () => {
  const old = sealedGet(true, false, undefined, { edit: fixed() }).dir, r = report(old);
  assert.equal(r.exit, 0, r.md);
  assert.match(r.md, /\nLink order: pads alone\. Each placement is its side's link with its pad first, every function's neighbours as in the unpadded link; a plan 1, declared before ordinary-shuffled, keeps the class it declared\.\n/);
  assert.equal(r.json.linkOrder, undefined);
  // The fixture's sides have no code aligned beyond 16 bytes, so a plan 2 may not read ordinary.
  const two = sealedGet(true, false, undefined, { edit: (p) => { fixed()(p); p.plan = 2; } }).dir;
  has(report(two).json.refused ?? [], "plan.json is a plan 2 and reads ordinary with pads alone");
});

test("duplicate binary digest entries cannot shadow an earlier digest", () => {
  const { dir } = sealedGet(true, false);
  const file = join(dir, "sha256.txt"), saved = readFileSync(file, "utf8");
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  for (const row of [saved.split("\n")[0], "base " + "0".repeat(64) + " 1000 bytes"]) {
    writeFileSync(file, row + "\n" + saved);
    refusedMarker(dir, "sha256.txt");
  }
});

test("v2 checks every saved final status even when the body still matches", () => {
  const { dir, at, bins } = sealedGet(true, false);
  for (const [dest, exit] of [[at, 1], [join("verify", [...bins][0], "answers"), 2]]) {
    for (const name of ["A", "A-again", "B"]) {
      const file = join(dir, dest, name + ".raw-headers"), saved = readFileSync(file, "utf8");
      writeFileSync(file, saved.replace("200 OK", "503 Busy"));
      const r = report(dir), d = recompute(dir);
      assert.deepEqual([r.exit, d.status, d.stdout], [exit, exit, ""]);
      has(exit === 1 ? r.json.problems["change-plain"] : r.json.refused, "planned status");
      writeFileSync(file, saved);
    }
  }
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
});

function progress(dir, id) {
  const { part, workload, plan } = JSON.parse(readFileSync(join(dir, "plan", "resolved.json")));
  return `== run ${id}: ${part} ${workload}, plan ${plan}; verify start 07:13:16\n`;
}

test("direct replay, report and digest check unmasked v2 GET bodies too", () => {
  const { dir, runId } = sealedGet(true, false);
  const w = JSON.parse(readFileSync(join(dir, "plan", "plan.json"))).workloads[0];
  replayStarts(dir, w, null, runId, 15);
  assert.equal(report(dir).exit, 0);
  assert.equal(recompute(dir).status, 0);
  writeFileSync(join(dir, "verify", "start-2.body"), "no");
  assert.throws(() => replayStarts(dir, w, null, runId, 15), /its start recorded/);
  refusedMarker(dir, "its start recorded");
});

test("v2 replay refuses an ordinary GET 304 without the planned exact status count", () => {
  const head = (fields, version = "1.1") => "HTTP/" + version + " 304 Not Modified\r\n" + fields + "\r\n\r\n";
  const valid = head("Transfer-Encoding: chunked");
  for (const raw of [valid, head("Content-Length: 23", "1.0"), head("Transfer-Encoding: ???"), head("Transfer-Encoding: chunked", "1.0")]) {
    const { dir, starts } = sealedGet(true, false, undefined, { reply: { raw, body: "", ordinary304: true } });
    const save = header => {
      for (const i of [1, 2]) {
        writeFileSync(join(dir, "verify/start-" + i + ".raw-headers"), header);
        writeFileSync(join(dir, "verify/start-" + i + ".body"), "");
      }
      for (const file of ["verify/starts.txt", "verify.log"]) writeFileSync(join(dir, file), starts(header, header));
    };
    save(raw);
    refusedMarker(dir, "timed exact 304");
  }
});

test("a v1 GET start proves the 204 mask, not the absence of a length field", () => {
  const { dir, starts } = sealedGet(false, true, "x-nonce", { edit: p => { p.workloads[0].status = 204; } });
  const heads = [1, 2].map(i => `HTTP/1.1 204 No Content\r\nx-nonce: ${i}\r\nContent-Length: 0\r\n\r\n`);
  for (const i of [1, 2]) writeFileSync(join(dir, `verify/start-${i}.raw-headers`), heads[i - 1]);
  for (const file of ["verify/starts.txt", "verify.log"]) writeFileSync(join(dir, file), starts(...heads));
  assert.deepEqual([legacyReport(dir).exit, recompute(dir, true).status], [0, 0]);
  assert.throws(() => finalBlock(heads[0], { body: Buffer.alloc(0) }), /204 forbids/);
});

for (const v2 of [false, true]) for (const length of ["", "Content-Length: 0\r\n"])
test(`masked WebSocket GET starts and handoffs replay under ${v2 ? "v2" : "v1"}${length ? " with length zero" : ""}`, async t => {
  const lines = ["Connection: Upgrade", "Upgrade: websocket", "Sec-WebSocket-Version: 13", "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ=="];
  const header = n => "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n" +
    length + "Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\nx-nonce: " + n + "\r\n\r\n";
  const close = Buffer.of(0x88, 2, 3, 232); // Close, 1000.
  const data = Buffer.from("HTTP/1.1 200 OK\r\nnot a field\r\n\r\n");
  const body = length ? Buffer.concat([Buffer.of(0x81, data.length), data, close]) : close;
  const { dir, at, runId, starts, hash } = sealedGet(v2, true, "x-nonce", {
    edit: p => Object.assign(p.workloads[0], { status: 101, request: { path: "/socket", headers: lines } }),
    reply: { heads: [3, 4, 5].map(header), body },
  });
  const prefix = i => join(dir, "verify", "start-" + i);
  const save = proof => {
    replaceStarts(dir, proof, v2);
  };
  const heads = [header(1), header(2)];
  if (process.platform === "linux") {
    let n = 0;
    const server = createServer(socket => {
      let request = "";
      socket.on("data", chunk => {
        request += chunk;
        if (!request.includes("\r\n\r\n")) return;
        assert.ok(request.startsWith("GET /socket HTTP/1.1\r\n") && lines.every(line => request.includes(line + "\r\n")));
        socket.end(Buffer.concat([Buffer.from(header(++n)), body]));
      });
    });
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    t.after(() => new Promise(resolve => server.close(resolve)));
    const port = server.address().port, cli = join(here, "answers.mjs");
    const args = [join(dir, "plan/plan.json"), "plain", join(dir, "plan/request.lua")], slots = [];
    for (const i of [1, 2]) {
      const out = join(dir, "curl-" + i);
      const sum = await new Promise((resolve, reject) => execFile(process.execPath,
        [cli, "start-get", "verify", String(port), ...args, out], (e, text) => e ? reject(e) : resolve(text.trim())));
      assert.deepEqual(readFileSync(out + ".body"), body);
      assert.equal(readFileSync(out + ".raw-headers", "latin1"), header(i));
      slots.push(out + ".raw-headers", sum);
    }
    // Fresh writers emit v2 only. Reconstruct v1's header-only record below.
    const checked = spawnSync(process.execPath, [cli, "starts-get", "verify", ...args, ...slots, ...(v2 ? [runId] : [])], { encoding: "utf8" });
    assert.equal(checked.status, 0, checked.stderr);
    if (v2) assert.equal(checked.stdout, starts(...heads));
    const dest = join(dir, at), saved = JSON.parse(readFileSync(join(dest, "handoff.json")));
    const captured = mkdtempSync(join(tmp, "switch-"));
    await compare({ dir: captured, ports: [port, port], path: "/socket", lines, status: 101,
      mask: [{ header: "x-nonce" }], proof: saved.wire, placement: saved.placement });
    const actual = JSON.parse(readFileSync(join(captured, "handoff.json")));
    if (!v2) delete actual.repeat;
    assert.deepEqual(actual, saved);
    for (const name of ["A", "A-again", "B"]) for (const ext of [".raw-headers", ".body"])
      cpSync(join(captured, name + ext), join(dest, name + ext));
  }
  for (const i of [1, 2]) {
    writeFileSync(prefix(i) + ".raw-headers", header(i));
    writeFileSync(prefix(i) + ".body", body);
  }
  save(starts(...heads));
  const good = report(dir, { legacy: !v2 });
  assert.equal(good.exit, 0, good.md);
  assert.equal(recompute(dir, !v2).stdout.trim(), hash(JSON.stringify(good.json, null, 1) + "\n"));
  const extra = header(2) + "HTTP/1.1 200 OK\r\n\r\n";
  writeFileSync(prefix(2) + ".raw-headers", extra);
  save(starts(header(1), extra));
  refusedMarker(dir, v2 ? "after the final header block" : "planned status 101", !v2);
  writeFileSync(prefix(2) + ".raw-headers", header(2));
  save(starts(...heads));
  const again = join(dir, at, "A-again.raw-headers");
  const original = readFileSync(again);
  writeFileSync(again, extra);
  assert.deepEqual([report(dir, { legacy: !v2 }).exit, recompute(dir, !v2).status], v2 ? [1, 1] : [0, 0]);
  if (!v2) return;
  for (const file of ["A.raw-headers", "A-again.raw-headers", "B.raw-headers"]) {
    const path = join(dir, at, file);
    writeFileSync(again, original);
    const bytes = readFileSync(path);
    rmSync(path);
    const d = recompute(dir);
    assert.deepEqual([report(dir).exit, d.status, d.stdout], [1, 1, ""]);
    writeFileSync(path, bytes);
  }
  // The switch check diagnoses a second response before the digest mismatch.
  const b = join(dir, at, "B.body"), raw = join(dir, at, "B.raw-headers");
  writeFileSync(b, Buffer.concat([body, Buffer.from("HTTP/1.1 200 OK\r\n\r\n")]));
  has(report(dir).json.problems["change-plain"], "after a switch");
  assert.equal(recompute(dir).status, 1);
  rmSync(raw);
  assert.deepEqual([report(dir).exit, recompute(dir).status], [1, 1]);
  writeFileSync(raw, header(5));
  writeFileSync(b, body);
  assert.equal(report(dir).exit, 0);
  const changed = Buffer.from([0x88, 2, 3, 233]);
  writeFileSync(prefix(2) + ".body", changed);
  save(starts(...heads).replace(hash(hash(header(2)) + hash(body)), hash(hash(header(2)) + hash(changed))));
  refusedMarker(dir, "two starts differ in their raw bodies");
  writeFileSync(prefix(2) + ".body", body);
  save(starts(...heads));
  writeFileSync(join(dir, at, "A-again.body"), changed);
  const r = report(dir), d = recompute(dir);
  assert.deepEqual([r.exit, d.status, d.stdout], [1, 1, ""]);
  has(r.json.problems["change-plain"], "repeat seal");
});

for (const v2 of [false, true]) test("HTTP/1.0 masked GET starts replay with " + (v2 ? "body" : "legacy header-only") + " seals", async t => {
  const { dir, starts } = sealedGet(v2);
  const header = n => "HTTP/1.0 200 OK\r\nx-nonce: " + n + "\r\nContent-Length: 2\r\n\r\n";
  const heads = [header(1), header(2)];
  if (process.platform === "linux") {
    let n = 0;
    const server = createServer(socket => socket.once("data", () => socket.end(header(++n) + "ok")));
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    t.after(() => new Promise(resolve => server.close(resolve)));
    for (const [i, expected] of heads.entries()) {
      const prefix = join(dir, "curl-" + i);
      const { raw, body } = await capture(server.address().port, "/private", [], prefix);
      assert.equal(raw.toString("latin1"), expected);
      assert.equal(body.toString(), "ok");
      heads[i] = raw;
    }
  }
  const save = (one, two) => {
    writeFileSync(join(dir, "verify/start-1.raw-headers"), one);
    writeFileSync(join(dir, "verify/start-2.raw-headers"), two);
    replaceStarts(dir, starts(one, two), v2);
  };
  save(...heads);
  assert.deepEqual([report(dir, { legacy: !v2 }).exit, recompute(dir, !v2).status], [0, 0]);
  if (!v2) return;
  save("HTTP/1.1 103 \r\n\r\n" + header(1), header(2).replace("Content-Length: 2", "Connection: close"));
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  for (const [field, why] of [["Content-Length: 3", "Content-Length"], ["Transfer-Encoding: chunked", "transfer coding"]]) {
    save(header(1), header(2).replace("Content-Length: 2", field));
    refusedMarker(dir, why);
  }
});

test("resealed 200 GET starts check the final length against the captured body", () => {
  const { dir, starts } = sealedGet(true, false);
  const raw = field => "HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 200 OK\r\n" + field + "\r\n\r\n";
  const first = raw("Content-Length: 2");
  const save = second => {
    writeFileSync(join(dir, "verify/start-1.raw-headers"), first);
    writeFileSync(join(dir, "verify/start-2.raw-headers"), second);
    replaceStarts(dir, starts(first, second));
  };
  for (const field of ["Content-Length: 2", "Connection: close", "Transfer-Encoding: chunked"]) {
    save(raw(field));
    assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  }
  for (const field of ["Content-Length: 3", "Content-Length: 1", "Content-Length: 2\r\nTransfer-Encoding: chunked"]) {
    save(raw(field));
    refusedMarker(dir, "Content-Length");
  }
});

test("report and digest refuse a missing final blank line in either GET start or any handoff answer", () => {
  const { dir, starts, at } = sealedGet(true, false);
  const incomplete = "HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n";
  const complete = incomplete + "\r\n";
  const save = (one, two) => {
    writeFileSync(join(dir, "verify/start-1.raw-headers"), one);
    writeFileSync(join(dir, "verify/start-2.raw-headers"), two);
    replaceStarts(dir, starts(one, two));
  };
  save(incomplete, complete);
  refusedMarker(dir, "blank line");
  save(complete, incomplete.trimEnd());
  refusedMarker(dir, "blank line");
  save(complete, complete);
  assert.equal(report(dir).exit, 0);
  for (const name of ["A", "A-again", "B"]) {
    const file = join(dir, at, name + ".raw-headers"), original = readFileSync(file);
    writeFileSync(file, incomplete);
    const r = report(dir), d = recompute(dir);
    assert.deepEqual([r.exit, d.status, d.stdout], [1, 1, ""]);
    has(r.json.problems["change-plain"], "blank line");
    writeFileSync(file, original);
  }
});

for (const [file, changed] of [
  ["A-again.raw-headers", "HTTP/1.1 200 OK\r\nConnection: close\r\nX-Test: extra\r\n\r\n"],
  ["B.body", ""],
]) test("v2 refuses a changed close-delimited capture: " + file, () => {
  const { dir, at, bins } = sealedGet(true, false, undefined, { reply: { raw: "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n" } });
  assert.equal(report(dir).exit, 0);
  for (const [path, exit] of [[at, 1], [join("verify", [...bins][0], "answers"), 2]]) {
    const target = join(dir, path, file), original = readFileSync(target);
    writeFileSync(target, changed);
    const r = report(dir), d = recompute(dir);
    assert.deepEqual([r.exit, d.status, d.stdout], [exit, exit, ""]);
    has(exit === 1 ? r.json.problems["change-plain"] : r.json.refused, file);
    writeFileSync(target, original);
  }
});

test("v2 GET handoffs recheck the original shell key even with a matching body seal", () => {
  const { dir, at, bins } = sealedGet(true, false);
  for (const [path, exit] of [[at, 1], [join("verify", [...bins][0], "answers"), 2]]) {
    const file = join(dir, path, "A-again.raw-headers");
    const original = readFileSync(file);
    writeFileSync(file, "HTTP/1.0 200 OK\r\nCorten-Shell: 0123456789abcdef\r\nContent-Length: 12\r\n\r\n");
    const r = report(dir), d = recompute(dir);
    assert.deepEqual([r.exit, d.status, d.stdout], [exit, exit, ""]);
    has(exit === 1 ? r.json.problems["change-plain"] : r.json.refused, "corten-shell");
    writeFileSync(file, original);
  }
});

test("a GET handoff needs its planned final response after Early Hints, on placement and verification replay", async t => {
  const hints = "HTTP/1.1 103 Early Hints\r\nLink: </a>\r\n\r\n";
  const ok = "HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\n";
  const { dir, at, bins } = sealedGet(true, false, undefined, { reply: { raw: hints + ok } });
  const paths = [at, join("verify", [...bins][0], "answers")];
  if (process.platform === "linux") {
    const server = createServer(socket => socket.once("data", () => socket.end(hints + ok + "hello world!")));
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    t.after(() => new Promise(resolve => server.close(resolve)));
    const port = server.address().port;
    for (const path of paths) {
      const dest = join(dir, path), saved = readFileSync(join(dest, "handoff.json"));
      const { wire, verification, placement } = JSON.parse(saved);
      const capture = mkdtempSync(join(tmp, "hints-"));
      await compare({ dir: capture, ports: [port, port], path: "/private", lines: [], status: 200,
        mask: [], proof: wire, verification, placement });
      assert.deepEqual(readFileSync(join(capture, "handoff.json")), saved);
      cpSync(capture, dest, { recursive: true });
    }
  }
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  const results = [];
  for (const path of paths) {
    const file = join(dir, path, "A-again.raw-headers");
    assert.equal(readFileSync(file, "latin1"), hints + ok);
    for (const suffix of ["", "HTTP/1.1 20", ok.replace("200", "503")]) {
      writeFileSync(file, hints + suffix);
      const r = report(dir), d = recompute(dir);
      results.push([r.exit, d.status, d.stdout]);
    }
    writeFileSync(file, hints + ok);
  }
  assert.deepEqual(results, [...Array(3).fill([1, 1, ""]), ...Array(3).fill([2, 2, ""])]);
});

test("replay reads the masked x-run-id as a header name, not a run identity", () => {
  const { dir } = sealedGet(true, true, "x-run-id");
  const r = report(dir);
  assert.equal(r.exit, 0, r.md);
  assert.equal(recompute(dir).status, 0);
});

test("host environment paths and free text are not generation records", () => {
  const { dir, runId } = sealedGet(true, false);
  const before = report(dir);
  assert.equal(before.exit, 0, before.md);
  writeFileSync(join(dir, "host.txt"), `every server's environment is PATH=/run/current-system/sw/bin\nrun ${runId}\n`);
  assert.equal(report(dir).exit, 0);
  writeFileSync(join(dir, "report.md"), `Previous run sealed-v1-${RUN}\n`);
  assert.deepEqual(report(dir), before);
  assert.equal(recompute(dir).status, 0);
});

for (const [name, field] of [["A-again", "raw-headers"], ["B", "raw-headers"], ["B", "body"]])
test(`v2 consistency: resealed ${name}.${field} contradicts same`, () => {
  const heads = [1, 2, 3].map(n => `HTTP/1.1 200 OK\r\nx-nonce: ${n}\r\n\r\n`);
  const { dir, bins, hash } = sealedGet(true, true, "x-nonce", { reply: { heads } });
  assert.equal(report(dir).exit, 0);
  const bin = [...bins][0], at = join(dir, "verify", bin, "answers");
  const file = join(at, "handoff.json"), h = JSON.parse(readFileSync(file));
  const i = name === "B" ? 2 : 1;
  const changed = field === "body" ? "other answer" : heads[i].replace("\r\n\r\n", "\r\nX-Test: extra\r\n\r\n");
  writeFileSync(join(at, name + "." + field), changed);
  h.repeat[i][0][field === "body" ? 1 : 0] = hash(changed);
  writeFileSync(file, JSON.stringify(h) + "\n");
  writeFileSync(join(dir, "verify", bin + ".log"), `turns: plain: handoff sha256 ${hash(readFileSync(file))}\n`);
  refusedMarker(dir, bin);
});

test("retained evidence: checked sizing cannot replace an unchecked plan", () => {
  const dir = freshResults({}), pilot = freshResults({ part: "pilot", change: even() });
  const checked = freshResults({ sizedFrom: pilot });
  const unchecked = report(dir);
  assert.equal(unchecked.json.gated.reading, "pass; K not checked by the kit");
  const save = (file, bytes) => writeFileSync(join(dir, file), bytes);
  const replace = file => save(file, readFileSync(join(checked, file)));
  save("report.json", JSON.stringify(unchecked.json));
  save("report.md", unchecked.md);
  assert.equal(report(dir).exit, 0);
  replace("plan/resolved.json");
  refusedMarker(dir, "report.json");
  const good = report(checked);
  save("report.json", JSON.stringify(good.json));
  refusedMarker(dir, "resolved.sh");
  replace("plan/resolved.sh");
  refusedMarker(dir, "report.md");
  save("report.md", good.md);
  assert.equal(report(dir).exit, 0);
  save("report.json", JSON.stringify({ ...good.json, gated: unchecked.json.gated }));
  refusedMarker(dir, "report.json");
  save("report.json", JSON.stringify(good.json));
  save("host.txt", `plan ${good.json.plan}, inputs ${good.json.inputs}: part gated, workload plain, K=6 placements, R=2 recorded pairs each\nrun ${good.json.run}\n`);
  refusedMarker(dir, "host.txt");
});

test("retained evidence: verification count and each binary's own confirmation are required", () => {
  const { dir, bins } = sealedGet(true, false);
  const log = join(dir, "verify.log"), starts = readFileSync(join(dir, "verify/starts.txt"), "utf8");
  const summary = verificationSummary(bins.size);
  assert.equal(report(dir).exit, 0);
  for (const suffix of [verificationSummary(bins.size + 1), "", summary + summary]) {
    writeFileSync(log, starts + suffix);
    refusedMarker(dir, "verify.log");
  }
  writeFileSync(log, starts + summary);
  const [file, donor] = [...bins].map(b => join(dir, "verify", b, "answers/confirmed.txt"));
  const line = readFileSync(file, "utf8");
  for (const bytes of [line + line, line.slice(0, -1), readFileSync(donor)]) {
    writeFileSync(file, bytes);
    refusedMarker(dir, "confirmed.txt");
  }
  rmSync(file);
  refusedMarker(dir, "confirmed.txt");
});

test("retained evidence: conflicting build markers and another dry run's page refuse", () => {
  const { dir, runId } = sealedGet(true, false, undefined, { dry: {} });
  const { plan, inputs, K } = JSON.parse(readFileSync(join(dir, "plan/resolved.json")));
  const built = join(dir, "built-for.txt"), page = join(dir, "report.md");
  const prefix = `plan ${plan} inputs ${inputs} part gated workload plain K ${K} dry `;
  const { md } = report(dir);
  writeFileSync(page, md);
  writeFileSync(built, prefix + "1\n");
  assert.equal(report(dir).exit, 0);
  writeFileSync(built, prefix + "0\n" + prefix + "1\n");
  refusedMarker(dir, "built-for.txt");
  writeFileSync(built, prefix + "1\n");
  writeFileSync(page, md.replace(runId, runId.slice(0, -1) + "f"));
  refusedMarker(dir, "report.md");
});

test("retained evidence: the Run paragraph's K is the run's K in both places it is stated, however the page is spaced", () => {
  const { dir } = sealedGet(true, false);
  const { K } = JSON.parse(readFileSync(join(dir, "plan/resolved.json")));
  const page = join(dir, "report.md"), { md } = report(dir);
  const size = `. K = ${K} placements, R = `, bound = ` smallest of the ${K} placement medians`;
  assert.ok(md.includes(size) && md.includes(bound));
  writeFileSync(page, md);
  assert.equal(report(dir).exit, 0);
  for (const changed of [
    md.replace(size, `. K = ${K + 1} placements, R = `),
    md.replace(bound, ` smallest of the ${K + 1} placement medians`),
    md.replace(size, size + `K = ${K}, `),
    md.replace(bound, ` smallest of the  ${K + 1} placement medians`),
    md.replace(bound, `\nsmallest of the ${K + 1} placement medians`),
    md.replace(bound, ` smallest of the ${K} placement medians and the smallest of the ${K} placement medians`),
    md.replace(size, `. K = ${K + 1} placements, R = 2. K = ${K} placements, R = `),
    md.replace("; CPU ", `. K = ${K + 1} placements, R = 2; CPU `),
    md.replace(" every turn on a freshly started binary", ` every turn on a freshly started binary, K  = ${K + 1}`),
    "\n" + md.replace(size, `. K = ${K + 1} placements, R = `),
    " " + md.replace(size, `. K = ${K + 1} placements, R = `),
    md.replace(/^# .*$/m, "").replace(size, `. K = ${K + 1} placements, R = `),
    "# Refused: these results are not read\n\n" + md.split("\n").find(l => l.startsWith("Run ")) + "\n",
    md.replace("of the turn.\n", `of the turn.\nThis run used K = ${K + 1} placements, R = 2.\n`),
    md.replace("of the turn.\n", `of the turn.\nThe bound is the 2nd smallest of the ${K + 1} placement medians.\n`),
    md.replace(/^# .*\n\n/, "").replace("Run ", "Run\t").replace(size, `. K = ${K + 1} placements, R = `),
    // A second Run paragraph for another run, before or after the kit's own.
    md.replace("\n\nRun ", `\n\n${md.split("\n").find(l => l.startsWith("Run ")).replace(/sealed-v2-[0-9a-f-]+/, "sealed-v2-11111111-2222-4333-8444-555555555555").replace(size, `. K = ${K + 1} placements, R = `)}\n\nRun `),
    md + `\nRun  sealed-v2-11111111-2222-4333-8444-555555555555,\tplan sha256 0, K = ${K + 1} placements.\n`,
    md + `\n> Run sealed-v2-11111111-2222-4333-8444-555555555555 used K = ${K + 1} placements.\n`,
    md + `\n- Run sealed-v2-11111111-2222-4333-8444-555555555555 used K = ${K + 1} placements.\n`,
    // A contradictory Run line straight under the heading, with no blank line between, or with
    // its ID wrapped to the next line, beside the untouched paragraph; and CRLF blank lines.
    md.replace(/^(# .*)\n\n/, (_, h) => `${h}\n${md.split("\n").find(l => l.startsWith("Run ")).replace(size, `. K = ${K + 1} placements, R = `)}\n\n`),
    md.replace(/^(# .*)\n\n/, (_, h) => `${h}\nRun\n${md.split("\n").find(l => l.startsWith("Run ")).slice(4).replace(size, `. K = ${K + 1} placements, R = `)}\n\n`),
    md.replace("\n\nRun ", `\r\n\r\n${md.split("\n").find(l => l.startsWith("Run ")).replace(size, `. K = ${K + 1} placements, R = `)}\r\n\r\nRun `),
    // A quoted statement whose ID is on the next quoted line, and one set off by bare CRs.
    md + `\n> Run\n> ${md.split("\n").find(l => l.startsWith("Run ")).slice(4).replace(size, `. K = ${K + 1} placements, R = `)}\n`,
    md + `\r\r${md.split("\n").find(l => l.startsWith("Run ")).replace(size, `. K = ${K + 1} placements, R = `)}\r`,
    // Under a heading, in a table cell or in emphasis.
    ...["## ", "| ", "**", "_"].map(open => md + `\n${open}${md.split("\n").find(l => l.startsWith("Run ")).replace(size, `. K = ${K + 1} placements, R = `)}\n`),
    // Emphasis or code around the word Run alone.
    ...["**Run**", "_Run_", "`Run`", "~~Run~~"].map(word => md + `\n${md.split("\n").find(l => l.startsWith("Run ")).replace(/^Run/, word).replace(size, `. K = ${K + 1} placements, R = `)}\n`),
    // The same, wrapped by a Markdown soft break after the ID, after plan or after sha256.
    ...[",\nplan sha256 ", ", plan\nsha256 ", ", plan sha256\n", "\n, plan sha256 ", " , plan sha256 ", "; plan sha256 "].map(wrap => {
      const run = md.split("\n").find(l => l.startsWith("Run "));
      return md.replace("\n\nRun ", `\n\n${run.replace(", plan sha256 ", wrap).replace(size, `. K = ${K + 1} placements, R = `)}\n\nRun `);
    }),
  ]) {
    writeFileSync(page, changed);
    refusedMarker(dir, "report.md");
  }
});

test("retained evidence: a plan whose declared text cites a run as a Run paragraph does still reads", () => {
  const cite = "Run sealed-v2-11111111-2222-4333-8444-555555555555, plan sha256 " + "0".repeat(64) + ", pilot-plain, stored in ./previous/results";
  const { dir } = sealedGet(true, false, undefined, { edit: p => { p.workloads[0].declared = `${p.workloads[0].declared ?? "the plain workload"}; sized from ${cite}`; } });
  const { exit, md, json } = report(dir);
  assert.equal(exit, 0, JSON.stringify(json.refused));
  assert.ok(md.includes(cite));
  writeFileSync(join(dir, "report.md"), md);
  assert.equal(report(dir).exit, 0);
});

test("retained evidence: a pilot's own page, which names its run again in the sizing line, reads", () => {
  const { dir } = sealedGet(true, false, undefined, { part: "pilot" });
  const { exit, md, json } = report(dir);
  assert.notEqual(exit, 2, JSON.stringify(json.refused));
  const runId = readFileSync(join(dir, "run-id"), "utf8").trim();
  assert.ok(md.split(runId).length > 2, "the pilot page names its run more than once");
  writeFileSync(join(dir, "report.md"), md);
  assert.equal(report(dir).exit, exit);
});

test("retained evidence: report.md free text that names no run and has no heading is not a report", () => {
  const { dir } = sealedGet(true, false);
  for (const note of ["#1234: pending comparison\n", "Run cancelled before measurement.\n", ""]) {
    writeFileSync(join(dir, "report.md"), note);
    assert.equal(report(dir).exit, 0, note);
  }
});

test("retained evidence: a host's CPU text that reads like K does not refuse the kit's own page", () => {
  const { dir } = sealedGet(true, false, undefined, { edit: p => {
    p.host.cpuModel = "Model K = 99";
    p.host.split = true;
  } });
  const host = join(dir, "host-id.txt");
  writeFileSync(host, readFileSync(host, "utf8").replace("Made-up CPU", "Model K = 99"));
  const { exit, md, json } = report(dir);
  assert.equal(exit, 0, JSON.stringify(json.refused));
  writeFileSync(join(dir, "report.md"), md);
  assert.equal(report(dir).exit, 0);
});

test("retained evidence: standalone sizing refuses a dry comparison", () => {
  const dir = freshResults({ dry: {} });
  assert.throws(() => readPilot(join(dir, "aa-plain")), /a dry run sizes nothing/);
});

test("v2 consistency: no retained dry witness can turn into a measurement", () => {
  const { dir, runId } = sealedGet(true, false, undefined, {
    dry: { DRY_K: "5", DRY_R: "2", DRY_TURN: String(EXAMPLE.load.seconds) },
  });
  const host = join(dir, "host.txt"), saved = join(dir, "report.json"), plan = join(dir, "plan/resolved.json");
  writeFileSync(host, `run ${runId}\nDRY RUN: read for nothing\n`);
  const dry = report(dir);
  assert.equal(dry.json.dry, true);
  writeFileSync(saved, JSON.stringify(dry.json));
  assert.equal(report(dir).exit, 0);
  rmSync(join(dir, "DRYRUN"));
  writeFileSync(plan, JSON.stringify({ ...JSON.parse(readFileSync(plan)), dry: null }));
  refusedMarker(dir, "report.json");
  rmSync(saved);
  refusedMarker(dir, "host.txt");
  rmSync(host);
  refusedMarker(dir, "resolved.sh");
  rmSync(join(dir, "plan/resolved.sh"));
  writeFileSync(join(dir, "built-for.txt"), "plan test inputs test part gated workload plain K 5 dry 1\n");
  refusedMarker(dir, "built-for.txt");
  rmSync(join(dir, "built-for.txt"));
  writeFileSync(join(dir, "report.md"), dry.md);
  refusedMarker(dir, "report.md");
});

test("v2 consistency: unique host keys and one nonempty CPU matching the plan", () => {
  for (const split of [false, true]) {
    const { dir } = sealedGet(true, false, undefined, { edit: p => {
      p.host.cpuModel = split ? "Made-up CPU" : "CPU";
      if (split) p.host.split = true;
    } });
    assert.equal(report(dir).exit, 0);
    const file = join(dir, "host-id.txt"), saved = readFileSync(file, "utf8");
    for (const bad of ["model wrong\n" + saved, saved + "os other\n", saved.replace("Made-up CPU", ""),
      saved.replace("Made-up CPU", split ? "Made-up CPU suffix" : "other")]) {
      writeFileSync(file, bad);
      refusedMarker(dir, "host-id.txt");
    }
  }
});

for (const wire of [false, true]) test(`v2 consistency: range on both ${wire ? "wire" : "GET"} starts`, () => {
  const request = wire ? { path: "/", headers: [], batch: 2 } : EXAMPLE.workloads[0].request;
  const w = { request, mask: [{ header: "Age", range: [1, 3] }], status: 200 };
  const { dir, hash, runId } = sealedGet(true, false, undefined, { edit: p => Object.assign(p.workloads[0], w) });
  const proof = answerProof(w), put = (f, data) => writeFileSync(join(dir, f), data);
  for (const [x, y] of [[1, 3], [0, 3], [1, 4]]) {
    const args = [join(dir, "plan/plan.json"), "plain", join(dir, "plan/request.lua")];
    const sums = [x, y].map((age, i) => {
      const prefix = "verify/start-" + (i + 1);
      const slots = Array.from({ length: wire ? 2 : 1 }, (_, j) => {
        const at = prefix + (wire ? "." + (j + 1) : "");
        const raw = `HTTP/1.1 200 OK\r\nAge: ${wire && !j ? i + 1 : age}\r\nContent-Length: 2\r\n\r\n`;
        put(at + ".raw-headers", raw);
        put(at + ".body", "ok");
        return [Buffer.from(raw).toString("base64"), hash("ok")];
      });
      const manifest = JSON.stringify(slots) + "\n";
      if (wire) put(prefix + ".headers.json", manifest);
      const sum = wire ? hash(manifest) : hash(hash(Buffer.from(slots[0][0], "base64")) + hash("ok"));
      args.push(join(dir, prefix) + (wire ? "" : ".raw-headers"), sum);
      return sum;
    });
    const proofText = "two starts of base: every header the plan masks differs between them (Age)\n" +
      `starts ${runId} ${hash(JSON.stringify(proof))} sha256 ${sums.join(" ")}\n`;
    replaceStarts(dir, proofText);
    const cli = spawnSync(process.execPath, [join(here, "answers.mjs"), wire ? "starts-wire" : "starts-get", "test", ...args, runId], { encoding: "utf8" });
    const replay = () => replayStarts(dir, w, wire ? proof : null, runId, 15);
    if (x && y === 3) {
      assert.equal(cli.stdout, proofText, cli.stderr);
      replay();
    } else {
      assert.equal(cli.status, 1);
      assert.match(cli.stderr, /not a number from 1 to 3/);
      assert.throws(replay, /not a number from 1 to 3/);
    }
  }
});

for (const kind of ["verdict", "layout", "log", "confirmation"])
test("v2 consistency: complete unique terminated " + kind, () => {
  const { dir, at, bins } = sealedGet(true, false);
  const bin = [...bins][0];
  const file = join(dir, { verdict: "verify/verdicts.txt", layout: `layout/${bin}.txt`,
    log: `verify/${bin}.log`, confirmation: join(at, "confirmed.txt") }[kind]);
  const saved = readFileSync(file, "utf8");
  assert.equal(report(dir).exit, 0);
  const bad = [saved.slice(0, -1), saved + saved];
  if (kind === "verdict") bad.push(saved.replace(/answers: same;.*/, "answers: same;"), saved.replace("body 12", "body 13"));
  if (kind === "layout") bad.push(saved + 'JSON {"ok":false}\n');
  if (kind === "log") {
    const prefix = "answers: same\n" + saved + "plain: done, ";
    writeFileSync(file, prefix + "work/counts-plain.csv\n");
    assert.equal(report(dir).exit, 0);
    bad.push(prefix + "\n", prefix + "work/counts-plain.csv\nother\n");
  }
  if (kind === "confirmation") bad.push(saved + "other\n");
  for (const text of bad) {
    writeFileSync(file, text);
    const exit = kind === "confirmation" ? 1 : 2, d = recompute(dir);
    assert.deepEqual([report(dir).exit, d.status, d.stdout], [exit, exit, ""]);
  }
});

test("a v2 sizing record needs a distinct source and passing counts for its K and kept models", () => {
  const { dir, runId } = sealedGet(true, false);
  const path = join(dir, "plan/resolved.json"), saved = JSON.parse(readFileSync(path));
  assert.equal(report(dir).json.gated.reading, "pass; K not checked by the kit");
  const count = { model: "smoothed", failing: 10000, rank: 5 };
  const sized = { from: runId.slice(0, -1) + "f", model: "Made-up CPU", K: 5, models: ["smoothed"], counts: [count] };
  const save = fields => writeFileSync(path, JSON.stringify({ ...saved, sized: { ...sized, ...fields } }));
  for (const bad of [
    { from: runId, counts: [] }, { from: runId }, { K: 6 }, { counts: [] },
    { models: ["normal", "smoothed"] }, { models: ["normal"], counts: [{ ...count, model: "normal" }] },
    { counts: [{ ...count, model: "normal" }] }, { counts: [{ ...count, rank: 4 }] },
    ...[-1, 0.5, "0", 10001].map(failing => ({ counts: [{ ...count, failing }] })),
  ]) {
    save(bad);
    refusedMarker(dir, "plan/resolved.json");
  }
  save({});
  setSizedModel(dir, sized.model);
  assert.equal(report(dir).json.gated.reading, "pass");
});

function setSizedModel(dir, model) {
  const file = join(dir, "plan/resolved.sh");
  writeFileSync(file, readFileSync(file, "utf8").replace(/^SIZED_MODEL=.*$/m, `SIZED_MODEL='${model}'`));
}

test("replay checks decoded sizing, phase and retry references and the saved report's own run", () => {
  const { dir, runId } = sealedGet(true, false);
  const file = "plan/resolved.json", path = join(dir, file);
  const saved = JSON.parse(readFileSync(path)), other = runId.replace("v2", "v1");
  const sized = { model: "Made-up CPU", K: 5, models: ["smoothed"], counts: [{ model: "smoothed", failing: 0, rank: 5 }], from: runId.slice(0, -1) + "f" };
  const save = fields => writeFileSync(path, JSON.stringify({ ...saved, ...fields }).replace("sealed-", "\\u0073ealed-"));
  save({ sized });
  setSizedModel(dir, sized.model);
  assert.equal(report(dir).exit, 0);
  save({ sized: { ...sized, from: other } });
  refusedMarker(dir, file);
  save({ sized: { ...sized, from: [sized.from] } });
  refusedMarker(dir, file);
  for (const run of [other, RUN]) for (const field of ["phaseAdmission", "retryAdmission"]) {
    save({ [field]: { run } });
    refusedMarker(dir, file);
  }
  save({});
  setSizedModel(dir, "");
  const json = report(dir).json;
  for (const fields of [{ run: sized.from }, { sized: { ...sized, from: other } }, { gated: { retryAdmission: { run: other } } }]) {
    writeFileSync(join(dir, "report.json"), JSON.stringify({ ...json, ...fields }));
    refusedMarker(dir, "report.json");
  }
});

for (const file of ["plan/resolved.json", "report.json"]) test(`${file} refuses duplicate decoded identity keys`, () => {
  const { dir, runId } = sealedGet(true, false);
  const path = join(dir, file), other = runId.replace("v2", "v1");
  const original = file === "report.json" ? report(dir).json : JSON.parse(readFileSync(path));
  const json = JSON.stringify({ ...original, phaseAdmission: { run: runId }, note: '}{ "run": "not a key"' });
  writeFileSync(path, json.replace('"run":', '"r\\u0075n":'));
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  writeFileSync(path, json.replace('"run":', `"r\\u0075n":"${other}","run":`));
  refusedMarker(dir, file);
});

test("v2 parsed records refuse noncanonical separators and encodings", () => {
  const { dir, runId, head1, head2, starts } = sealedGet(true, false);
  const proof = starts(head1, head2), field = runId;
  for (const [file, text, label] of [
    ["verify/starts.txt", proof, field],
    ["verify.log", proof + verificationSummary(15), field],
    ["host.txt", `run ${runId}\n`, runId],
    ["progress.log", progress(dir, runId), runId],
    ["run-id", runId + "\n", runId],
  ]) {
    const path = join(dir, file);
    for (const bad of [text.replace(label, " " + label), "\uFEFF" + text,
      Buffer.from(text, "utf16le"), Buffer.concat([Buffer.from(text), Buffer.from([0xff])])]) {
      writeFileSync(path, bad);
      refusedMarker(dir, file);
    }
    writeFileSync(path, text);
  }
  assert.equal(report(dir).exit, 0);
});


test("unmasked v2 GET replay and digest require matching run identities", () => {
  const { dir, runId, head1, head2, starts } = sealedGet(true, false);
  const other = `sealed-v1-${RUN}`;
  const markers = (id) => ({
    "verify/starts.txt": starts(head1, head2, id),
    "verify.log": starts(head1, head2, id) + verificationSummary(15),
    "host.txt": `run ${id}\n`,
    "progress.log": progress(dir, id),
  });
  const put = (file, value) => writeFileSync(join(dir, file), value);
  const original = markers(runId);
  for (const [file, value] of Object.entries(original)) put(file, value);
  const before = report(dir);
  assert.equal(before.exit, 0, before.md);
  assert.equal(recompute(dir).status, 0);
  for (const [file, value] of Object.entries(markers(other))) {
    put(file, value);
    refusedMarker(dir, file);
    put(file, original[file]);
  }
  put("progress.log", original["progress.log"] + markers(other)["progress.log"]);
  refusedMarker(dir, "progress.log");
  put("progress.log", original["progress.log"]);
  put("verify.log", original["verify.log"] + "wire starts request.lua sha256 old\n");
  refusedMarker(dir, "verify.log");
});

test("a shortened placement receipt alone leaves a sealed comparison without a bound or digest", () => {
  const { dir, firstReceipt } = sealedGet(true, false);
  const path = join(dir, firstReceipt);
  const original = readFileSync(path, "utf8");
  writeFileSync(path, original.replace(/^(answers|counts) sha256 .+\n/gm, ""));
  const r = report(dir), digest = recompute(dir);
  assert.deepEqual([r.exit, digest.status, digest.stdout], [1, 1, ""]);
  has(Object.values(r.json.problems).flat(), "placement.txt has no started and ended lines");
});

test("a bare run ID and eight-line receipts cannot hide a sealed GET run", () => {
  const { dir, runId, at, bins } = sealedGet(true);
  const original = report(dir);
  assert.equal(original.exit, 0, original.md);
  const put = (file, value) => writeFileSync(join(dir, file), value);
  put(join(at, "A-again.body"), "other answer");
  put("run-id", RUN + "\n");
  const { schedule } = JSON.parse(readFileSync(join(dir, "plan", "resolved.json")));
  const damage = path => {
    const file = join(path, "answers", "handoff.json");
    put(file, "\uFEFF" + readFileSync(join(dir, file), "utf8"));
  };
  for (const bin of bins) damage(join("verify", bin));
  for (const { comparison, i } of schedule) {
    const file = join(comparison, `p${String(i).padStart(3, "0")}`, "placement.txt");
    damage(dirname(file));
    const receipt = readFileSync(join(dir, file), "utf8");
    put(file, receipt.replace(runId, RUN).replace(/^(answers|counts) sha256 .+\n/gm, ""));
  }
  refusedMarker(dir, "predates sealed-v2");
  for (const file of ["verify/starts.txt", "verify.log"]) {
    const text = readFileSync(join(dir, file), "utf8");
    put(file, text.replace("starts " + runId, "starts" + runId));
    refusedMarker(dir, "predates sealed-v2");
    put(file, Buffer.from(text, "utf16le"));
    refusedMarker(dir, "predates sealed-v2");
    rmSync(join(dir, file));
  }
  put("report.json", `{"run":"${runId}","run":"${RUN}"}`);
  refusedMarker(dir, "predates sealed-v2");
  assert.equal(legacyReport(dir).exit, 0, "only an explicit legacy read accepts main's gaps");
});

test("legacy is explicit, refuses v2 and never changes a saved report on refusal", () => {
  for (const dir of [results(), sealedGet(false).dir]) {
    refusedMarker(dir, "--legacy");
    assert.equal(legacyReport(dir).exit, 0);
    assert.throws(() => readPilot(join(dir, "aa-plain")), /--legacy/);
    assert.equal(readPilot(join(dir, "aa-plain"), { legacy: true }).length, 5);
  }
  const { dir } = sealedGet(true);
  const file = join(dir, "report.json"), saved = JSON.stringify(report(dir).json);
  writeFileSync(file, saved);
  refusedMarker(dir, "--legacy", true);
  const cli = spawnSync(process.execPath, [join(here, "report.mjs"), "--legacy", dir]);
  assert.equal(cli.status, 2);
  assert.equal(readFileSync(file, "utf8"), saved);
  const aa = join(dir, "aa-plain");
  assert.throws(() => readPilot(aa, { legacy: true }), /sealed-v2/);
  assert.equal(readPilot(aa).length, 5);
  writeFileSync(join(aa, "p001", "answers", "A-again.body"), "tampered");
  assert.throws(() => readPilot(aa), /complete sealed-v2/);
});

test("declarative replay checks the generated script and sealed batch count for both stages", t => {
  const request = { path: "/post", headers: ["Content-Type: text/plain"], method: "POST", body: "ok", batch: 3 };
  const wire = wireProof(request), edit = (p) => { p.workloads[0].request = request; };
  const dir = (mode) => results({ edit, touch: (res, put, r) => {
    const bins = new Set();
    for (const s of r.schedule) {
      for (const b of sides(s.comparison, s.i, r.P, r.Q)) bins.add(b);
      const d = join(s.comparison, `p${String(s.i).padStart(3, "0")}`, "answers");
      if (mode === "missing" && s.comparison === "change-plain" && s.i === 1) continue;
      put(join(d, "confirmed.txt"), sameHandoff(put, d, wire));
    }
    for (const b of bins) put(join("verify", `${b}.log`), sameHandoff(put, join("verify", b, "answers"), mode === "old" ? undefined : wire));
  } });
  const saved = dir(), valid = legacyReport(saved);
  differential(t, "bare POST batch", saved);
  assert.equal(valid.exit, 0, valid.md);
  assert.deepEqual(valid.json.wire, wire);
  assert.match(valid.md, /generated POST request: 3 replies in order/);
  const missing = legacyReport(dir("missing"));
  assert.equal(missing.exit, 1);
  has(missing.json.problems["change-plain"], "confirmed.txt");
  const old = legacyReport(dir("old"));
  assert.equal(old.exit, 2);
  has(old.json.refused, "did not seal the declared wire request and reply count");
});

// Rebuild both start seals from the supplied captures, independently of the answer handoffs.
function wireStartPair(put, runId, wire, headers, body = "") {
  const sha = bytes => createHash("sha256").update(bytes).digest("hex");
  const sums = headers.map((raw, i) => {
    const prefix = `verify/start-${i + 1}`;
    const manifest = JSON.stringify([[Buffer.from(raw).toString("base64"), sha(body)]]) + "\n";
    put(`${prefix}.raw-headers`, raw);
    put(`${prefix}.body`, body);
    put(`${prefix}.headers.json`, manifest);
    return sha(manifest);
  });
  const starts = "two starts of base: every header the plan masks differs between them (none masked)\n" +
    `starts ${runId} ${sha(JSON.stringify(wire))} sha256 ${sums.join(" ")}\n`;
  put("verify/starts.txt", starts);
  put("verify.log", starts + (runId.startsWith("sealed-v2-") ? verificationSummary(15) : ""));
}

test("resealed 200 declarative starts require exactly one length matching the body and no transfer coding", async t => {
  const request = { method: "POST", path: "/post", headers: [], body: "ok" };
  const wire = answerProof({ request, status: 200, mask: [] });
  const { dir, runId } = sealedGet(true, false, undefined, { edit: p => { p.workloads[0].request = request; } });
  const put = (file, bytes) => writeFileSync(join(dir, file), bytes);
  const raw = fields => "HTTP/1.1 200 OK\r\n" + fields + "\r\n";
  const length = "Content-Length: 2\r\n";
  const save = fields => wireStartPair(put, runId, wire, [raw(length), raw(fields)], "ok");
  const old = raw(length).replace("1.1", "1.0");
  wireStartPair(put, runId, wire, [old, old], "ok");
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  const resolved = join(dir, "plan/resolved.json"), original = readFileSync(resolved);
  writeFileSync(resolved, JSON.stringify({ ...JSON.parse(original), status: 503 }));
  refusedMarker(dir, "resolved.json status");
  writeFileSync(resolved, original);
  wireStartPair(put, runId, wire, [old, old.replace(length, "Connection: close\r\n")], "ok");
  refusedMarker(dir, "Content-Length");
  save(length);
  assert.deepEqual([report(dir).exit, recompute(dir).status], [0, 0]);
  for (const fields of ["Content-Length: 3\r\n", "Content-Length: 1\r\n", "", length + length, length + "Transfer-Encoding: chunked\r\n"])
    await t.test(fields.trim().replaceAll("\r\n", ", ") || "missing length", () => {
      save(fields);
      refusedMarker(dir, "Content-Length");
    });
});

test("planning and wire validation refuse malformed POST text before it can become U+FFFD", () => {
  const request = { method: "POST", path: "/post", headers: [], body: "pre\uFFFDpost" };
  const wire = answerProof({ request, status: 200, mask: [] });
  const raw = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n";
  const { dir } = sealedGet(true, false, undefined, {
    edit: p => { p.workloads[0].request = request; },
    touch: (res, put) => wireStartPair(put, readFileSync(join(res, "run-id"), "utf8").trim(), wire, [raw, raw], "ok"),
  });
  const file = join(dir, "plan/plan.json"), bytes = readFileSync(file);
  const check = () => spawnSync(process.execPath, [join(here, "answers.mjs"), "wire", "test", file, "plain",
    join(dir, "plan/request.lua"), "200", "/post", join(dir, "plan/headers.txt"), join(dir, "plan/mask.json")], { encoding: "utf8" });
  assert.deepEqual([check().status, report(dir).exit, recompute(dir).status], [0, 0, 0]);
  const at = bytes.indexOf("\uFFFD"), work = join(dir, "new-work");
  assert.ok(at > 0);
  for (const bad of [Buffer.concat([bytes.subarray(0, at), Buffer.of(0xff), bytes.subarray(at + 3)]),
    Buffer.concat([Buffer.from("\uFEFF"), bytes]), Buffer.concat([bytes, Buffer.of(0)])]) {
    writeFileSync(file, bad);
    const input = join(dir, "plan.json");
    writeFileSync(input, bad);
    const fresh = spawnSync(process.execPath, [join(here, "plan.mjs"), input, "gated", "plain", work], { encoding: "utf8" });
    const checked = check();
    assert.deepEqual([fresh.status, checked.status, existsSync(work)], [1, 1, false]);
    for (const result of [fresh, checked]) assert.match(result.stderr, /UTF-8 without a BOM or NUL/);
    refusedMarker(dir, "UTF-8 without a BOM or NUL");
  }
});

for (const v2 of [false, true]) test(`v${v2 ? 2 : 1} declarative POST preserves interior U+FEFF through planning, report and digest`, () => {
  const request = { method: "POST", path: "/post", headers: [], body: "pre\uFEFFpost" };
  const wire = answerProof({ request, status: 200, mask: [] });
  const raw = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n";
  const { dir } = sealedGet(v2, false, undefined, {
    edit: p => { p.workloads[0].request = request; },
    touch: (res, put) => wireStartPair(put, readFileSync(join(res, "run-id"), "utf8").trim(), wire, [raw, raw], "ok"),
  });
  const replay = report(dir, { legacy: !v2 }), digest = recompute(dir, !v2);
  assert.deepEqual([replay.exit, digest.status], [0, 0], replay.md);
  assert.deepEqual(replay.json.wire, wireProof(request));
  assert.match(digest.stdout.trim(), /^[0-9a-f]{64}$/);
});

for (const version of ["legacy", "v1", "v2", "v2 missing repeat"]) test(`an exact 304 report with ${version} seals requires original headers and successful raw turns`, async t => {
  const marked = version !== "legacy", v2 = version.startsWith("v2");
  const request = { method: "GET", path: "/asset", headers: ['If-None-Match: "v1"'], countStatus: 304 };
  const sha = b => createHash("sha256").update(b).digest("hex");
  const rawHeaders = "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\n\r\n";
  const keyed = key => rawHeaders.replace("\r\n\r\n", "\r\ncorten-shell: " + key + "\r\n\r\n");
  const first = "0123456789abcdef", other = "fedcba9876543210";
  let verificationDir;
  const empty = sha("").slice(0, 16), bodies = `body 0 bytes as received, sha256 ${empty} A and ${empty} B\n`;
  const runId = marked ? `sealed-v${v2 ? 2 : 1}-${RUN}` : RUN;
  const digest = name => Buffer.from(name.padEnd(32, ".")).toString("hex");
  const wire = marked ? answerProof({ request, status: 304, mask: [] }) : wireProof(request);
  const evidence = (put, a, { verification, placement } = {}) => {
    const missing = version === "v2 missing repeat" && a === join("change-plain", "p001", "answers");
    if (verification) verificationDir = a;
    const heads = ["A", "A-again", "B"].map((name, i) => {
      const raw = v2 ? keyed(i === 2 || (missing && i === 1) ? other : first) : rawHeaders;
      put(join(a, `${name}.raw-headers`), raw);
      if (v2) put(join(a, `${name}.body`), "");
      return sha(raw);
    });
    const repeat = v2 && !missing ? [[sha(first)], [sha(first)]] : undefined;
    const seal = JSON.stringify({ outcome: "same", diff: sha(""), bodies: sha(bodies),
      wire, headers304: heads, verification, placement, repeat }) + "\n";
    for (const [file, text] of [["bodies.txt", bodies], ["diff.txt", ""], ["handoff.json", seal], ["verdict.txt", "answers: same\n"]]) put(join(a, file), text);
    return sha(seal);
  };
  const dir = results({ runId,
    edit: p => { Object.assign(p.workloads[0], { request, status: 304 }); },
    touch: (res, put, r) => {
      if (v2) wireStartPair(put, runId, wire, [rawHeaders, rawHeaders]);
      const bins = new Set();
      for (const { comparison, i } of r.schedule) {
        for (const b of sides(comparison, i, r.P, r.Q)) bins.add(b);
        const p = join(comparison, `p${String(i).padStart(3, "0")}`), a = join(p, "answers");
        const file = join(p, "placement.txt"), record = readFileSync(join(res, file), "utf8");
        const placement = marked ? sha(record.split("\n").slice(0, 6).join("\n") + "\n") : undefined;
        const answer = evidence(put, a, { placement });
        put(join(a, "confirmed.txt"), `turns: plain: handoff sha256 ${answer}\n`);
        const csv = readFileSync(join(res, p, "counts-plain.csv"));
        if (marked) {
          const counts = sha(`placement-counts/v1\n${placement}\n${answer}\n${sha(csv)}\n`);
          put(file, record.replace(/^ended /m, `answers sha256 ${answer}\ncounts sha256 ${counts}\nended `));
        }
        const rows = csv.toString("utf8").trimEnd().split("\n").slice(1);
        const raw = [rows[0].replace(/^1,/, "w1,"), rows[1].replace(/^1,/, "w1,"), ...rows].map(row => {
          const [pair, version, requests, ...counts] = row.split(",");
          const perf = EVENTS.split(",").map((event, j) => `${counts[j]},,${event},1000,100.00,,\n`).join("");
          return `## pair ${pair} ${version}\n${perf}RESULT ${requests} 0 0 0 0 0\n`;
        }).join("");
        put(join(p, "raw-plain.log"), raw);
      }
      for (const b of bins) {
        const side = b.replace(/-p\d+$/, "");
        const verification = marked ? `${runId} ${digest(side)} ${b} ${digest(b)}` : undefined;
        const seal = evidence(put, join("verify", b, "answers"), { verification });
        put(join("verify", `${b}.log`), `turns: plain: handoff sha256 ${seal}\n`);
      }
      if (v2) verificationLines(res, put, bins);
    },
  });
  const good = report(dir, { legacy: !v2 });
  if (!v2) differential(t, `${version} exact 304`, dir);
  if (version === "v2 missing repeat") {
    assert.equal(good.exit, 1);
    has(good.json.problems["change-plain"], "p001: the repeat proof does not match this run's seal version");
    return;
  }
  assert.equal(good.exit, 0, good.md);
  const p = join(dir, "change-plain", "p001"), header = join(p, "answers", "B.raw-headers"), raw = join(p, "raw-plain.log");
  if (v2) {
    assert.equal(recompute(dir).status, 0);
    const put = (file, bytes) => writeFileSync(join(dir, file), bytes);
    for (const [path, exit] of [[join("change-plain", "p001", "answers"), 1], [verificationDir, 2]]) {
      const file = join(path, "A-again.raw-headers");
      put(file, keyed(other));
      const replay = report(dir), d = recompute(dir);
      assert.deepEqual([replay.exit, d.status, d.stdout], [exit, exit, ""]);
      has(exit === 1 ? replay.json.problems["change-plain"] : replay.json.refused, "304 seal");
      put(file, keyed(first));
    }
    for (const [label, body, second, why] of [
      ["identical nonempty bodies", "x", rawHeaders, "must be empty for a 304"],
      ["second declares Content-Length: 1", "", rawHeaders.replace("ETag:", "Content-Length: 1\r\nETag:"), "nonzero representation length"],
    ]) await t.test(`resealed 304 starts: ${label}`, () => {
      wireStartPair(put, runId, wire, [rawHeaders, second], body);
      refusedMarker(dir, why);
    });
    wireStartPair(put, runId, wire, [rawHeaders, rawHeaders]);
    for (const name of ["A", "A-again", "B"]) {
      const file = join(p, "answers", `${name}.body`);
      writeFileSync(file, "x");
      const changed = report(dir), digest = recompute(dir);
      assert.deepEqual([changed.exit, digest.status, digest.stdout], [1, 1, ""]);
      has(changed.json.problems["change-plain"], `${name}.body`);
      rmSync(file);
      const missing = report(dir), absent = recompute(dir);
      assert.deepEqual([missing.exit, absent.status, absent.stdout], [1, 1, ""]);
      has(missing.json.problems["change-plain"], `${name}.body`);
      writeFileSync(file, "");
    }
  }
  writeFileSync(header, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
  const changed = report(dir, { legacy: !v2 });
  assert.equal(changed.exit, 1);
  has(changed.json.problems["change-plain"], "headers do not match the 304 seal");
  writeFileSync(header, v2 ? keyed(other) : rawHeaders);
  writeFileSync(raw, readFileSync(raw, "utf8").replace("RESULT 100000 0 0 0 0 0", "RESULT 100000 0 0 0 1 0"));
  const failed = report(dir, { legacy: !v2 });
  assert.equal(failed.exit, 1);
  has(failed.json.problems["change-plain"], "status 1");
});

test("masked declarative replay requires the two original captures and checks their last slot", t => {
  const request = { path: "/batch", headers: [], batch: 3 }, wire = wireProof(request);
  const mask = [{ header: "X-Nonce" }];
  const sha = (b) => createHash("sha256").update(b).digest("hex");
  const dir = (mode) => results({
    edit: (p) => { Object.assign(p.workloads[0], { request, mask }); },
    touch: (_res, put, r) => {
      const bodies = `body 9 bytes as received, sha256 ${"1".repeat(16)} A and ${"1".repeat(16)} B\n`;
      const seal = JSON.stringify({ outcome: "same", diff: sha(""), bodies: sha(bodies), wire }) + "\n";
      const log = `turns: plain: handoff sha256 ${sha(seal)}\n`;
      const confirmed = (d) => {
        for (const [file, data] of [["bodies.txt", bodies], ["diff.txt", ""], ["handoff.json", seal], ["verdict.txt", "answers: same\n"]])
          put(join(d, file), data);
      };
      const bins = new Set();
      for (const { comparison, i } of r.schedule) {
        for (const b of sides(comparison, i, r.P, r.Q)) bins.add(b);
        const d = join(comparison, `p${String(i).padStart(3, "0")}`, "answers");
        confirmed(d);
        put(join(d, "confirmed.txt"), log);
      }
      for (const b of bins) {
        confirmed(join("verify", b, "answers"));
        put(join("verify", `${b}.log`), log);
      }
      if (mode === "absent") return;
      const sums = [1, 2].map((start) => {
        const prefix = join("verify", `start-${start}`);
        const heads = [1, 2, 3].map((slot) => {
          const value = mode === "stable" && slot === 3 ? "same" : `${start}-${slot}`;
          const key = mode === "changed-key" && start === 2 ? "fedcba9876543210" : "0123456789abcdef";
          const field = mode === "missing-key" && start === 2 ? "" : `corten-shell: ${key}\r\n`;
          const extra = mode === "bare-lf" && slot === 3 ? "X: a\n\n" + field : "";
          const raw = Buffer.from(`HTTP/1.1 200 OK\r\nContent-Length: 1\r\nX-Nonce: ${value}\r\n${field}${extra}\r\n`);
          if (!(mode === "missing-slot" && start === 2 && slot === 3)) put(`${prefix}.${slot}.raw-headers`, raw);
          const body = mode === "changed-body" && start === 2 && slot === 3 ? "x" : String(slot);
          put(`${prefix}.${slot}.body`, mode === "substituted" ? "y" : body);
          return [raw.toString("base64"), sha(body)];
        });
        const manifest = JSON.stringify(heads) + "\n";
        put(`${prefix}.headers.json`, manifest);
        return sha(manifest);
      });
      const marked = `wire starts ${wire.script} sha256 ${sums.join(" ")}\n`;
      const proof = "two starts of base: every header the plan masks differs between them (X-Nonce)\n" + marked;
      put(join("verify", "starts.txt"), proof);
      put("verify.log", mode === "unlogged" ? "" : proof);
    },
  });
  const saved = dir(), valid = legacyReport(saved);
  differential(t, "bare masked wire", saved);
  assert.equal(valid.exit, 0, valid.md);
  assert.match(valid.md, /checked the original two-start mask proof at every reply position/);
  for (const [mode, wanted] of [["absent", "starts.txt"], ["missing-slot", "start-2.3.raw-headers"], ["unlogged", "verify.log"],
    ["stable", "reply 3: X-Nonce: two starts"], ["changed-body", "reply 3: two starts differ in their raw bodies"],
    ["changed-key", "corten-shell"], ["missing-key", "corten-shell"], ["bare-lf", "CRLF"],
    ["substituted", "does not match the ordered headers and bodies"]]) {
    const refused = legacyReport(dir(mode));
    assert.equal(refused.exit, 2, refused.md);
    has(refused.json.refused, wanted);
  }
  const legacy = legacyReport(results({ edit: (p) => { p.workloads[0].mask = mask; } }));
  assert.equal(legacy.exit, 0, legacy.md);
  assert.match(legacy.md, /original GET mask check is not replayed/);
});

test("a pilot is read for its spread and sizes a K only when it is eligible", () => {
  // Medians by run order, the k-th placement run showing (k - 15.5) hundredths of a percent: not
  // alike over time, so it sizes nothing.
  const drifting = report(freshResults({ part: "pilot", change: DRIFT }));
  assert.equal(drifting.exit, 0);
  assert.ok(drifting.md.includes("A pilot is read only for this spread"));
  assert.equal(drifting.json.pilot.sizing.ok, false);
  assert.ok(drifting.md.includes("an A/A that is not eligible sizes nothing"));
  assert.ok(drifting.md.includes("30 of 30 placements read. Placement medians: median +0.00%, standard deviation 0.09%"));
  // The same medians in a shuffled order are eligible; the check at a K is made at that K itself.
  const pilot = freshResults({ part: "pilot", change: even() });
  const at = sizing(pilot, 5);
  assert.ok(at.lines.some((l) => l.startsWith("eligible: yes")), at.lines.join("\n"));
  assert.deepEqual([at.ok, at.K, at.workload, at.R, at.model], [true, 5, "plain", 2, "Made-up CPU"]);
  assert.ok(at.counts.every((m) => m.failing === 0 && m.rank === 5));
  assert.ok(at.lines.at(-1).startsWith("K = 5: failing draws of 200000 (seed 1983) against at most 10000:"));
  assert.equal(sizing(pilot, 4).ok, false);
  // As the command an author runs: the same lines, and exit 0 only when the K passes.
  const command = (...args) => spawnSync(process.execPath, [join(here, "pilot.mjs"), ...args], { encoding: "utf8" });
  const ran = command(pilot, "5");
  assert.deepEqual([ran.status, ran.stdout, ran.stderr], [0, at.lines.join("\n") + "\n", ""]);
  assert.equal(command(pilot, "4").status, 1);
  assert.deepEqual([command().status, command().stdout], [2, ""]);
  // An incomplete A/A, and results that are refused, size nothing.
  assert.equal(sizing(freshResults({ part: "pilot", change: even(), touch: (res) => rmSync(join(res, "pilot-plain", "p007"), { recursive: true }) }), 5).ok, false);
  assert.equal(sizing(freshResults({ part: "pilot", touch: (res) => rmSync(join(res, "run-id")) }), 5).ok, false);
});

test("sizing refuses a directory in place of a saved evidence file", () => {
  const pilot = results({ part: "pilot", touch: (res) => {
    const id = join(res, "run-id");
    rmSync(id);
    mkdirSync(id);
  } });
  const result = report(pilot);
  assert.equal(result.exit, 2);
  assert.match(result.json.refused[0], /run-id is a directory, not a regular file/);
  const lines = ["sizing: these results are refused:", `  ${result.json.refused[0]}`];
  assert.deepEqual(sizing(pilot, 5), { ok: false, refused: true, lines });
  const cli = spawnSync(process.execPath, [join(here, "pilot.mjs"), pilot, "5"], { encoding: "utf8" });
  assert.deepEqual([cli.status, cli.stdout, cli.stderr], [1, lines.join("\n") + "\n", ""]);
});

const balanced = (p) => { p.workloads[0].balancedPhase = true; };
const phase = (bin) => Number(bin.split("-p")[1]) % 64;
const PHASE_RUN = "12345678-9abc-def0-1234-56789abcdef0";
function phaseSource(make = freshResults) {
  return make({ part: "pilot", runId: PHASE_RUN, edit: (p) => { p.pilot = { K: 100 }; }, change: (_c, _i, A, B) => (phase(B) - phase(A)) / 200 });
}
// Recreate the declared digest from the saved input bytes, without calling the diagnostic.
function phaseHash(dir) {
  const read = (...p) => readFileSync(join(dir, ...p)), sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const { K } = JSON.parse(read("plan", "resolved.json"));
  const host = Object.fromEntries(read("host-id.txt").toString().trimEnd().split("\n").map((l) => l.split(/ (.*)/).slice(0, 2)));
  const records = Array.from({ length: K }, (_, i) => {
    const place = ["pilot-plain", `p${String(i + 1).padStart(3, "0")}`];
    return [sha(read(...place, "placement.txt")), sha(read(...place, "counts-plain.csv"))];
  });
  return sha(JSON.stringify(["phase-pilot/v1", sha(read("plan", "plan.json")), sha(read("plan", "inputs.sha256")), read("run-id").toString().trim(), host, records]));
}

test("balanced-phase is per workload and its gated reading is sized from a block pilot", () => {
  has(problems(plan((p) => { p.workloads[0].balancedPhase = false; })), "balancedPhase: true or absent");
  has(problems(plan((p) => { balanced(p); p.workloads[0].recordsSpread = true; })), "cannot record the spread of individual placements");
  const two = plan((p) => { p.workloads.push({ ...p.workloads[0], name: "other" }); balanced(p); });
  assert.deepEqual(resolve(two, "pilot", "other").P, pads(100).P);
  assert.throws(() => resolve(two, "pilot", "plain"), /requires phaseFrom/);
  const phaseFrom = phaseSource(freshResults), digest = phaseHash(phaseFrom);
  const admitted = (p) => { balanced(p); p.workloads[0].phaseFrom = digest; };
  const pilot = freshResults({ part: "pilot", edit: admitted, phaseFrom, change: (c, i, A, B) => even()(c, Math.ceil(i / 4)) + (phase(B) - phase(A)) / 500 });
  const z = sizing(pilot, 6);
  assert.equal(z.ok, true, z.lines.join("\n"));
  assert.match(z.lines[0], /30 of 30 blocks read/);
  assert.equal(sizing(pilot, 6, { balancedPhase: false }).refused, true);
  assert.equal(sizing(freshResults({ part: "pilot" }), 6, { balancedPhase: true }).refused, true);
  const replay = spawnSync(process.execPath, [join(here, "report.mjs"), pilot, "--phase-from", phaseFrom], { encoding: "utf8" });
  assert.equal(replay.status, 0, replay.stderr || replay.stdout);
  assert.match(replay.stdout, /Admission re-verified by this replay/);
  const pilotPage = { md: replay.stdout, json: JSON.parse(readFileSync(join(pilot, "report.json"))) };
  assert.deepEqual([pilotPage.json.K, pilotPage.json["pilot-plain"].blocks.length, pilotPage.json["pilot-plain"].placements.length], [30, 30, 120]);
  near(pilotPage.json.pilot.sd, Math.sqrt(30 * 31 / 12) / 10000);
  assert.deepEqual(pilotPage.json.phaseAdmission, {
    record: digest, run: `sealed-v2-${PHASE_RUN}`, plan: JSON.parse(readFileSync(join(phaseFrom, "plan", "resolved.json"))).plan,
    cpuModel: "Made-up CPU", eligible: true, noSizeThrough: 254,
    counts: [7, 6, 6, 6, 7, 6, 6, 6, 7, 6, 6, 6, 7, 6, 6, 6], explained: 1,
    reverified: true, review: pilotPage.json.phaseAdmission.review,
  });
  for (const text of [/maintainer approved/, /published before.*first turn/, /no prior binding/]) assert.match(pilotPage.md, text);
  const saved = join(pilot, "plan", "resolved.json"), original = readFileSync(saved), without = JSON.parse(original);
  delete without.phaseAdmission;
  writeFileSync(saved, JSON.stringify(without));
  try { has(report(pilot).json.refused, "no usable ordinary pilot admission"); } finally { writeFileSync(saved, original); }

  const edit = (p) => { admitted(p); p.workloads[0].K = 6; };
  const run = (touch) => freshResults({ edit, phaseFrom, sizedFrom: pilot, touch, change: (c, i, A, B) => (phase(B) - phase(A)) / 500 + (c === "change-plain" ? Math.ceil(i / 4) / 1000 : 0) });
  const dir = run(), got = report(dir);
  assert.equal(got.exit, 0, got.md);
  assert.deepEqual([got.json.balancedPhase, got.json.K, got.json.gated.reading], [true, 6, "pass"]);
  assert.equal(got.json.gated.shadowCurtailment, undefined);
  near(got.json.gated.aaBound, 0); near(got.json.gated.aaBoundSwapped, 0);
  near(got.json.gated.changeBound, 0.006);
  assert.match(got.md, /K = 6 blocks \(24 placements per comparison\)/);
  assert.match(got.md, /Same pad phase on both sides.*diagnostic only/);
  assert.match(reading(0.02, "plain", { report: got.json, expect: { ...got.json, from: got.json.sized.from } }).text, /K = 6 blocks, A\/A resolved/);
  assert.deepEqual(got.json["change-plain"].phases.map((p) => p.phase), [0, 16, 32, 48]);
  const phaseZero = got.json["change-plain"].phases[0].measures["cycles, user and kernel"];
  near(phaseZero.a, 40000);
  // Of the six placements with a B phase of zero, two are matched to A at phase zero
  // (rotations 0), two to A at 48 (rotation 1), and one each to A at 32 and 16.
  near(phaseZero.median, (-0.061 - 0.028) / 2);
  assert.match(readFileSync(join(dir, "plan", "resolved.sh"), "utf8"), /PADS_HEAD='/);
  rmSync(join(dir, "aa-plain", "p005"), { recursive: true });
  const incomplete = report(dir);
  assert.equal(incomplete.exit, 1);
  has(incomplete.json.problems["aa-plain"], "block 2: incomplete (missing valid placements 5)");
  assert.deepEqual([incomplete.json["aa-plain"].blocks.length, incomplete.json.gated.aaBound, incomplete.json.gated.aaBoundSwapped, incomplete.json.gated.resolution, incomplete.json.gated.reading], [5, null, null, "no bound", "no bound"]);
  assert.throws(() => phaseDiagnostic(pilot), /ordinary non-dry pilot/);
  const s = spawnSync(process.execPath, [join(here, "size.mjs"), join(pilot, "pilot-plain")], { encoding: "utf8" });
  assert.equal(s.status, 1);
  assert.match(s.stderr, /use pilot\.mjs on the balanced-phase results directory/);
  rmSync(join(pilot, "pilot-plain", "p005"), { recursive: true });
  assert.equal(sizing(pilot, 6).ok, false);
  assert.equal(report(pilot).json["pilot-plain"].blocks.length, 29);
});

test("balanced-phase admission binds the actual eligible, unsizeable ordinary pilot", () => {
  const pilot = phaseSource(), digest = phaseHash(pilot);
  const ran = spawnSync(process.execPath, [join(here, "report.mjs"), "--phase-diagnostic", pilot], { encoding: "utf8" });
  assert.equal(ran.status, 0, ran.stderr);
  assert.match(ran.stdout, /eligible ordinary pilot, no K through 254/);
  assert.match(ran.stdout, /100\.00%; follows phase: yes/);
  assert.ok(ran.stdout.includes(`record SHA-256: ${digest}`));
  assert.equal(existsSync(join(pilot, "report.json")), false);

  const dir = join(tmp, "phase-admission"), file = join(dir, "plan.json"), work = join(dir, "work");
  mkdirSync(join(dir, "probe", "src"), { recursive: true });
  writeFileSync(join(dir, "probe", "src", "main.rs"), PROBE);
  const env = { ...process.env }; delete env.DRYRUN;
  const refuse = (expected, { from = pilot, hash = digest, edit = () => {}, name = "plain" } = {}) => {
    writeFileSync(file, JSON.stringify(plan(numbered((p) => { balanced(p); if (hash !== null) p.workloads[0].phaseFrom = hash; edit(p); }))));
    const r = spawnSync(process.execPath, [join(here, "plan.mjs"), file, "pilot", name, work, ...(from ? ["--phase-from", from] : [])], { encoding: "utf8", env });
    assert.equal(r.status, 1, r.stderr || r.stdout);
    assert.match(r.stderr, expected);
    assert.ok(!existsSync(join(work, "plan")));
  };
  refuse(/needs the ordinary pilot record/, { from: null, hash: null });
  refuse(/needs the ordinary pilot record/, { from: null });
  refuse(/does not match phaseFrom/, { hash: "a".repeat(64) });
  refuse(/workload plain, R = 2, not plain, R = 3/, { edit: (p) => { p.R = 3; } });
  refuse(/workload plain, R = 2, not other, R = 2/, { name: "other", edit: (p) => { p.workloads[0].name = "other"; } });
  refuse(/different setup: request, load/, { edit: (p) => { p.load.connections = 128; p.workloads[0].request.path = "/other"; } });
  const csv = join(pilot, "pilot-plain", "p001", "counts-plain.csv"), original = readFileSync(csv);
  writeFileSync(csv, original.toString().replace("3000000000", "3000000001"));
  try { refuse(/complete pilot/); } finally { writeFileSync(csv, original); }
  for (const [change, why] of [[DRIFT, /not eligible/], [even(), /sizes K = 5/], [even(250), /does not meet the positive line-phase screen/]]) {
    const from = freshResults({ part: "pilot", change });
    refuse(why, { from, hash: phaseHash(from) });
  }
});

test("replay labels the saved admission and rejects a pilot citing itself", () => {
  const digest = "a".repeat(64);
  const dir = freshResults({ part: "pilot", edit: (p) => { balanced(p); p.workloads[0].phaseFrom = digest; }, dry: { DRY_K: "30", DRY_R: "2", DRY_TURN: "3" } });
  rmSync(join(dir, "DRYRUN"));
  const shell = join(dir, "plan", "resolved.sh");
  writeFileSync(shell, readFileSync(shell, "utf8").replace(/^DRY='1'$/m, "DRY='0'"));
  const file = join(dir, "plan", "resolved.json"), saved = JSON.parse(readFileSync(file));
  saved.dry = null;
  const a = { record: digest, run: "sealed-v2-12345678-9abc-def0-1234-56789abcdef0", plan: "b".repeat(64), cpuModel: "Made-up CPU", eligible: true, noSizeThrough: 254, counts: Array(16).fill(6), explained: 0.8, reverified: true };
  const save = (fields) => writeFileSync(file, JSON.stringify({ ...saved, phaseAdmission: { ...a, ...fields } }));
  save({});
  const offline = report(dir);
  assert.equal(offline.exit, 0, offline.md);
  assert.equal(offline.json.phaseAdmission.reverified, false);
  assert.match(offline.md, /Admission as recorded at resolution \(not re-verified by this replay\)/);
  assert.doesNotMatch(offline.md, /Admission checked/);
  save({ run: `sealed-v1-${RUN}` });
  refusedMarker(dir, "plan/resolved.json");
  for (const fields of [{ run: `sealed-v2-${RUN}` }, { plan: saved.plan }]) {
    save(fields);
    const self = report(dir);
    assert.equal(self.exit, 2, self.md);
    has(self.json.refused, "admission cites the run itself or its own plan");
  }
  save({ run: [RUN] });
  has(report(dir).json.refused, "no usable ordinary pilot admission");
  save({});
  const ordinary = freshResults({ part: "pilot", change: even() });
  const replay = spawnSync(process.execPath, [join(here, "report.mjs"), dir, "--phase-from", ordinary], { encoding: "utf8" });
  assert.equal(replay.status, 2, replay.stderr || replay.stdout);
  assert.match(replay.stdout, /does not match phaseFrom/);
});

test("a reduction-only balanced pass also warns about a phase above margin", () => {
  const edit = (p) => { balanced(p); Object.assign(p.workloads[0], { reads: ["reduction"], reduction: 0.02 }); };
  const dir = results({ edit, dry: { DRY_K: "5" }, change: (c, _i, _A, B) => c === "aa-plain" ? 0 : phase(B) === 0 ? 0.05 : -0.05 });
  const got = legacyReport(dir);
  assert.equal(got.exit, 0, got.md);
  assert.equal(got.json.gated.margin, "not read");
  assert.equal(got.json.gated.win, `reduction established${U}`);
  near(got.json.gated.changeBound, -0.025);
  assert.equal(got.json.gated.phasesAtOrAboveMargin?.[0]?.phase, 0);
  assert.match(got.md, /A CPU-cost win:?.*reduction established.*\n- \*\*Phase diagnostic:\*\* the block verdict passes.*0 bytes \(\+5\.00%\)/);
});

test("a passing balanced block keeps the verdict and warns about a phase above margin", () => {
  const dir = results({ edit: balanced, dry: { DRY_K: "5" }, change: (c, _i, _A, B) => c === "aa-plain" ? 0 : phase(B) === 0 ? 0.05 : -0.02 });
  const got = legacyReport(dir);
  assert.equal(got.exit, 0, got.md);
  assert.equal(got.json.phaseAdmission, undefined);
  assert.equal(got.json.gated.margin, "meets +1%");
  near(got.json.gated.changeBound, -0.0025);
  const [warning] = got.json.gated.phasesAtOrAboveMargin;
  assert.equal(warning.phase, 0);
  near(warning.median, 0.05);
  assert.match(got.md, /The margin, `plain`:.*\n- \*\*Phase diagnostic:\*\* the block verdict passes.*0 bytes \(\+5\.00%\)/);
});

test("a K passes only under each model kept: one model's count over the limit refuses it", () => {
  // Thirty medians from a normal draw, in a shuffled order: eligible, normality not rejected, so
  // both models are kept. At this K the two models' counts lie on either side of the limit.
  const z = Array.from({ length: 30 }, ((u) => () => gauss(u))(rng(SPLIT.seed)));
  const res = freshResults({ part: "pilot", change: (c, i) => SPLIT.sd * z[MIX[ORDER.indexOf(i)] - 1] });
  const at = sizing(res, SPLIT.K);
  assert.ok(at.lines.some((l) => l.startsWith("eligible: yes")), at.lines.join("\n"));
  assert.deepEqual(at.models, ["normal", "smoothed"]);
  assert.deepEqual(at.counts.map((m) => m.failing <= LIMIT), SPLIT.passes, JSON.stringify(at.counts));
  assert.equal(at.ok, false);
  assert.ok(at.lines.at(-1).endsWith("does not pass; the plan takes no K the models do not allow"));
});

test("a dry run says what it is on its page and sizes nothing", () => {
  // A dry pilot of 30 placements whose medians would size a K if it were a run.
  const dry = freshResults({ part: "pilot", dry: { DRY_K: "30" }, change: even() });
  const s = sizing(dry, 5);
  assert.deepEqual([s.ok, s.K, s.counts, s.lines.at(-1)], [false, null, null, "a dry run sizes nothing"]);
  const page = report(dry);
  assert.ok(page.md.includes("**DRY RUN: a test of the scripts, read for nothing. No figure below is a measurement of anything.**"));
  assert.deepEqual([page.json.dry, page.json.pilot.sizing.ok, page.json.pilot.sizing.K], [true, false, null]);
  assert.ok(page.md.includes("- a dry run sizes nothing"));
  // A dry gated part: its K is the dry run's, and nothing checked it.
  const gated = report(freshResults({ dry: {} }));
  for (const word of ["**DRY RUN: a test of the scripts, read for nothing.", "K = 6 is the dry run's, not one the plan declares or the sizing check passed.", `\`plain\`: **pass${U}**`]) assert.ok(gated.md.includes(word), word);
  assert.deepEqual([gated.json.dry, gated.json.K, gated.json.sized], [true, 6, null]);
  assert.equal(gated.json.gated.shadowCurtailment, undefined);
});

const RUN = "0f8fad5b-d9cb-469f-a165-70867728950e";
/** A plan in two parts: the workload's K is the pilot's to give. */
const sized = (p) => { p.workloads[0].K = "pilot"; delete p.workloads[0].sizedFrom; };

for (const version of ["bare", "v1"]) {
  const legacy = options => version === "bare" ? results(options) : sealedGet(false, false, undefined, options).dir;
  test(`a fresh plan refuses an eligible ${version} retry source before writing work`, () => {
    const retryFrom = legacy({ edit: fixed(), change: c => c === "aa-plain" ? 0.03 : 0 });
    assert.equal(legacyReport(retryFrom).json.gated.resolution, "not resolved");
    assert.equal(recompute(retryFrom, true).status, 0);
    results({ edit: p => { fixed()(p); p.workloads[0].retry = true; }, retryFrom, refused: /--retry-from.*sealed-v2/ });
  });

  test(`a fresh plan refuses an eligible ${version} phase source before writing work`, () => {
    const phaseFrom = phaseSource(legacy);
    results({ part: "pilot", edit: p => { balanced(p); p.workloads[0].phaseFrom = phaseHash(phaseFrom); },
      phaseFrom, refused: /--phase-from.*sealed-v2/ });
  });
}

test("a fresh plan refuses an eligible legacy sizing pilot before writing work", () => {
  const options = { part: "pilot", edit: sized, change: even() };
  for (const pilot of [results(options), sealedGet(false, false, undefined, options).dir]) {
    assert.equal(sizing(pilot, undefined, { legacy: true }).K, 5);
    results({ edit: sized, sizedFrom: pilot, refused: /--sized-from.*sealed-v2/ });
  }
});

test("a plan in two parts: the gated part takes its K from its pilot, and its readings carry no note", () => {
  const pilot = freshResults({ part: "pilot", edit: sized, change: even() });
  const res = freshResults({ edit: sized, sizedFrom: pilot, change: (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : 0.002 + i / 1000) });
  const saved = JSON.parse(readFileSync(join(res, "plan", "resolved.json"), "utf8"));
  assert.deepEqual([saved.K, saved.declaredK, saved.sized.K, saved.sized.from, saved.sized.model, saved.sized.models], [5, "pilot", 5, `sealed-v2-${RUN}`, "Made-up CPU", ["normal", "smoothed"]]);
  assert.ok(readFileSync(join(res, "plan", "resolved.sh"), "utf8").includes("SIZED_MODEL='Made-up CPU'\n"));
  const r = report(res);
  assert.equal(r.exit, 0);
  assert.deepEqual([r.json.gated.reading, r.json.sized.K, r.json.sized.from, r.json.sizedFrom], ["pass", 5, `sealed-v2-${RUN}`, null]);
  for (const word of ["`plain`: **pass** (meets +1%).", `K = 5 is the smallest at which the sizing check passes from run sealed-v2-${RUN}: normal 0 failing draws of 200000, smoothed 0 failing draws of 200000, against at most 10000.`]) assert.ok(r.md.includes(word), word);
  assert.ok(!r.md.includes("not checked by the kit") && !r.md.includes("did not check"));
  // A K given as a number, checked at that K itself from an A/A of this kit on the plan's setup.
  const aa = freshResults({ part: "pilot", change: even() });
  const checked = report(freshResults({ sizedFrom: aa }));
  assert.deepEqual([checked.json.gated.reading, checked.json.sized.K, checked.json.sizedFrom], ["pass", 5, "an A/A made up for a test"]);
  assert.ok(checked.md.includes(`K = 5 is the plan's number (which it says was sized from: an A/A made up for a test), checked at that K itself from run sealed-v2-${RUN}: normal 0 failing draws`));
  // The A/A was read on one CPU model and the run is on another: not the A/A's setup.
  const moved = report(freshResults({ edit: sized, sizedFrom: pilot, model: "Another CPU" }));
  assert.equal(moved.exit, 2);
  has(moved.json.refused, 'K was checked from an A/A read on "Made-up CPU", and this run\'s host is "Another CPU"');
});

test("--sized-from: each result that does not size this plan's K is refused in its own words", () => {
  const env = { ...process.env };
  delete env.DRYRUN;
  let n = 0;
  // plan.mjs on a plan made here as the results above are, on their probe unless another is given.
  const resolved = (edit, from, { probe = PROBE, part = "gated", workload = "plain" } = {}) => {
    const dir = join(tmp, `sized-${++n}`);
    mkdirSync(join(dir, "probe", "src"), { recursive: true });
    writeFileSync(join(dir, "probe", "src", "main.rs"), probe);
    writeFileSync(join(dir, "plan.json"), JSON.stringify(plan(numbered(edit)), null, 1));
    const r = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), ...(part ? [part, workload, join(dir, "work")] : []), ...(from ? ["--sized-from", from] : [])], { encoding: "utf8", env });
    return { status: r.status, out: r.stdout, err: r.stderr, written: existsSync(join(dir, "work", "plan")) };
  };
  const refused = (r, word) => { assert.equal(r.status, 1, r.out); assert.ok(r.err.includes(word), `no "${word}" in: ${r.err}`); assert.equal(r.written, false, word); };
  const taken = (r, ...words) => { assert.equal(r.status, 0, r.err); for (const w of words) assert.ok(r.out.includes(w), `no "${w}" in: ${r.out}`); assert.equal(r.written, true); };
  const pilot = freshResults({ part: "pilot", edit: sized, change: even() });

  // A plan in two parts: the pilot, eligible, under this plan file and on the files it names.
  taken(resolved(sized, pilot), "K = 5, the smallest from 5 to 254 at which every kept model's count of failing draws is at most 10000 of 200000", "gated plain: K = 5 placements (from the pilot, by the sizing rule), R = 2", "inputs: sha256 ");
  refused(resolved(sized), "plain: K is undefined: a workload sized from its pilot needs that pilot's results (--sized-from)");
  refused(resolved((p) => { sized(p); p.workloads[0].declared = "the same workload in other words"; }, pilot), "not this plan file: the pilot and the gated run are two parts of one plan");
  refused(resolved((p) => { sized(p); p.R = 3; }, pilot), "holds workload plain at R = 2, not plain at R = 3");
  refused(resolved(sized, pilot, { probe: PROBE + "// edited since the pilot\n" }), "the probe, the request script or the expected answer changed since the pilot, and the two parts are one plan");
  refused(resolved(sized, freshResults({ part: "pilot", edit: sized, change: DRIFT })), "sizes no K for plain: the workload is not read across placements under this plan");
  refused(resolved(sized, freshResults({ part: "pilot", edit: sized, change: even(), touch: (res) => rmSync(join(res, "pilot-plain", "p007"), { recursive: true }) })), "sizes no K for plain");
  refused(resolved(sized, freshResults({ part: "pilot", edit: sized, touch: (res) => rmSync(join(res, "run-id")) })), "--sized-from requires a sealed-v2 run");
  refused(resolved(sized, pilot, { part: "pilot" }), "a pilot is sized from nothing");
  // A pilot of one workload sizes that workload alone, though another of the same plan file is
  // read on the same files: the plan and its inputs are one, and the workload is not.
  const two = (p) => { sized(p); p.workloads.push({ ...p.workloads[0], name: "other", seed: p.workloads[0].seed + 1 }); };
  const ofPlain = freshResults({ part: "pilot", edit: two, change: even() });
  taken(resolved(two, ofPlain), "gated plain: K = 5 placements (from the pilot, by the sizing rule)");
  refused(resolved(two, ofPlain, { workload: "other" }), "holds workload plain at R = 2, not other at R = 2");

  // A K given as a number: checked at that K itself from an A/A of this kit, on this plan's
  // setup; without one, resolved and said to be unchecked.
  const aa = freshResults({ part: "pilot", change: even() }), same = () => {};
  taken(resolved(same, aa), "K = 5: failing draws of 200000 (seed 1983) against at most 10000: normal 0 (the 5th), smoothed 0 (the 5th): passes", "(the plan's number, which it says was sized from: an A/A made up for a test)");
  assert.ok(!resolved(same, aa).out.includes("not checked by the kit"));
  taken(resolved(same), "K = 5 is not checked by the kit: no --sized-from names results of this kit to check it from");
  // The same medians forty times as wide: K = 5 does not pass.
  refused(resolved(same, freshResults({ part: "pilot", change: even(40) })), "does not pass K = 5 for plain: the plan takes no K the sizing check does not allow");
  // An A/A read under another plan sizes this one only on this plan's setup.
  const setup = (edit, word, probe) => refused(resolved(edit, aa, { probe }), `was read on another setup than this plan's: its ${word}`);
  setup((p) => { p.workloads[0].secondCpu = 3; }, "workerCpus differs");
  setup((p) => { p.load.connections = 128; }, "load differs");
  setup((p) => { p.workloads[0].start = "$BIN $PORT other"; }, "start differs");
  setup((p) => { p.probe.start = "$BIN $PORT other"; }, "start differs");
  setup((p) => { p.workloads[0].request.headers = ["Accept-Encoding: gzip"]; }, "request differs");
  setup((p) => { p.workloads[0].mask = [{ header: "etag" }]; }, "mask differs");
  // The build command and the build's environment make the binary as the probe's source does.
  setup((p) => { p.probe.build = "cargo build --release --locked"; }, "build differs");
  setup((p) => { p.probe.env.RUSTFLAGS = "-C target-cpu=native"; }, "env differs");
  setup((p) => { delete p.probe.env.ZSTD_SYS_USE_PKG_CONFIG; }, "env differs");
  // The environment is compared by name, whatever order the two plans write it in; everything
  // else as written, so the same load with its fields in another order is another setup.
  const flags = (...names) => (p) => { p.probe.env = Object.fromEntries(names.map((k) => [k, "1"])); };
  const flagged = freshResults({ part: "pilot", change: even(), edit: flags("ZSTD_SYS_USE_PKG_CONFIG", "A_FLAG") });
  taken(resolved(flags("A_FLAG", "ZSTD_SYS_USE_PKG_CONFIG"), flagged), "K = 5: failing draws of 200000 (seed 1983) against at most 10000:", "passes");
  setup((p) => { const { threads, connections, seconds } = p.load; p.load = { seconds, connections, threads }; }, "load differs");
  setup(same, "probe or request script differs", PROBE + "// another probe\n");
  setup((p) => { p.load.threads = 4; p.workloads[0].request.path = "/unstaged"; }, "request, load differ");
  // What a plan declares before any part is resolved includes the inputs' digest.
  taken({ ...resolved(sized, null, { part: null }), written: true }, "pilot plain: K = 30 placements, R = 2", "plain: inputs: sha256 ");
});

test("the inputs: every file the plan names by path, listed with its SHA-256 as sha256sum reads it", () => {
  const res = results(), list = readFileSync(join(res, "plan", "inputs.sha256"), "utf8");
  const sha = (text) => createHash("sha256").update(text).digest("hex");
  assert.equal(list, `${sha(readFileSync(join(here, "get.lua")))}  plan/request.lua\n${sha(PROBE)}  probe/src/main.rs\n`);
  const saved = JSON.parse(readFileSync(join(res, "plan", "resolved.json"), "utf8"));
  assert.equal(saved.inputs, sha(list));
  assert.ok(readFileSync(join(res, "plan", "resolved.sh"), "utf8").includes(`INPUTS_SHA='${sha(list)}'\n`));
  const r = legacyReport(res);
  assert.equal(r.json.inputs, sha(list));
  assert.ok(r.md.includes(`plan sha256 ${saved.plan}, inputs sha256 ${sha(list)} (the 2 files the plan names by path`));
  // The list is of the files as they are, sorted by path, with the expected answer when there is one.
  const got = inputs(join(res, "probe"), join(res, "plan", "request.lua"), join(res, "run-id"));
  assert.deepEqual([got.files, got.text], [3, `${sha(RUN + "\n")}  plan/expect.txt\n${list}`]);
  // A probe's directory with a Cargo.lock of its own is refused: build.sh puts each side's there.
  const dir = join(tmp, "locked");
  mkdirSync(join(dir, "probe"), { recursive: true });
  writeFileSync(join(dir, "probe", "Cargo.lock"), "");
  writeFileSync(join(dir, "plan.json"), JSON.stringify(plan(numbered())));
  const env = { ...process.env };
  delete env.DRYRUN;
  const locked = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), "gated", "plain", join(dir, "work")], { encoding: "utf8", env });
  assert.equal(locked.status, 1);
  assert.ok(locked.stderr.includes("the probe's directory holds a Cargo.lock"), locked.stderr);
});

test("the expected difference: it ends with one bodies line with the SHA-256s in full, whether the bodies differ or not, and any other is refused before anything is written", () => {
  const dir = join(tmp, "expected"), env = { ...process.env };
  delete env.DRYRUN;
  mkdirSync(join(dir, "probe", "src"), { recursive: true });
  writeFileSync(join(dir, "probe", "src", "main.rs"), PROBE);
  writeFileSync(join(dir, "plan.json"), JSON.stringify(plan(numbered((p) => { p.workloads[0].expect = "expect.txt"; }))));
  const resolve_ = (text, work) => { writeFileSync(join(dir, "expect.txt"), text); return spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), "gated", "plain", join(dir, work)], { encoding: "utf8", env }); };
  const headers = "5c5\n< corten-shell: 618f\n---\n> corten-shell: c21c\n", digests = `sha256 ${"a".repeat(64)} and ${"b".repeat(64)}`;
  const differ = `bodies differ: 6124 and 6124 bytes, ${digests}`, same = `bodies same: 6124 bytes, sha256 ${"a".repeat(64)}`;
  for (const [work, text] of [["bodies", `${headers}${differ}\n`], ["body-only", `bodies differ: 6124 and 6125 bytes, ${digests}\n`], ["headers", `${headers}${same}\n`]]) {
    const r = resolve_(text, work);
    assert.equal(r.status, 0, r.stderr);
    assert.equal(readFileSync(join(dir, work, "plan", "expect.txt"), "utf8"), text);
  }
  // What turns.sh cannot write is refused, since the placement would fail after its build: the
  // lengths alone (the kit's line before it bound the bodies' digests), a digest cut short, a
  // difference in the headers with no bodies line (which binds no body), a bodies line that is
  // not the last or not the only one, and a file with no difference at all.
  const why = "does not end with one bodies line as turns.sh writes it";
  for (const [work, text] of [
    ["lengths", `${headers}bodies differ: 6124 and 6124 bytes\n`],
    ["short", `${headers}bodies differ: 6124 and 6124 bytes, sha256 ${"a".repeat(16)} and ${"b".repeat(16)}\n`],
    ["short-same", `${headers}bodies same: 6124 bytes, sha256 ${"a".repeat(16)}\n`],
    ["header-only", headers],
    ["not-last", `${same}\n${headers}`],
    ["two", `${headers}${same}\n${same}\n`],
    ["unended", `${headers}${same}`],
    ["empty", ""],
  ]) {
    const r = resolve_(text, work);
    assert.equal(r.status, 1, `${work}: ${r.stderr}`);
    assert.ok(r.stderr.includes(`expect.txt, the workload's expected difference: ${why}`) && r.stderr.includes("record the difference again with this kit"), `${work}: ${r.stderr}`);
    assert.equal(existsSync(join(dir, work)), false);
  }
  // A "bodies same" line alone is one turns.sh never writes: it writes that line only after the
  // headers' diff, and nothing when neither the headers nor the bodies differ.
  for (const [work, text] of [["same-alone", `${same}\n`], ["same-after-blank", `\n${same}\n`]]) {
    const r = resolve_(text, work);
    assert.equal(r.status, 1, `${work}: ${r.stderr}`);
    assert.ok(r.stderr.includes(`expect.txt, the workload's expected difference: is a "bodies same" line alone, which turns.sh writes only after the headers' diff`) && r.stderr.includes("record the difference again with this kit"), `${work}: ${r.stderr}`);
    assert.equal(existsSync(join(dir, work)), false);
  }
});

test("the inputs: a file name the list cannot hold and a symbolic link are refused, each in its own words", () => {
  const dir = join(tmp, "odd"), probe = join(dir, "probe"), script = join(here, "get.lua");
  mkdirSync(join(probe, "src"), { recursive: true });
  writeFileSync(join(probe, "src", "main.rs"), PROBE);
  assert.equal(inputs(probe, script, null).files, 2);
  // sha256sum reads a line a file, so a name with white space in it has no line.
  writeFileSync(join(probe, "two words.rs"), PROBE);
  assert.throws(() => inputs(probe, script, null), /^Error: probe\/two words\.rs: a file's name the list of inputs cannot hold \(white space, a backslash or a character outside ASCII\)$/);
  rmSync(join(probe, "two words.rs"));
  // A link is not a file of the probe: what it points at lies outside what the plan names. A
  // link to a directory is made as a junction where the system asks a right for any other.
  const link = (target, at, type) => { try { symlinkSync(target, at, type); return true; } catch (e) { if (process.platform === "win32" && e.code === "EPERM") return false; throw e; } };
  const words = (name) => new RegExp(`^Error: probe/${name}: a symbolic link, which the list of inputs does not take: it lists the probe's files by what they hold`);
  if (link(join(probe, "src", "main.rs"), join(probe, "build.rs"), "file")) {
    assert.throws(() => inputs(probe, script, null), words("build\\.rs"));
    rmSync(join(probe, "build.rs"));
  }
  mkdirSync(join(dir, "else"));
  writeFileSync(join(dir, "else", "config.toml"), "[build]\nrustflags = [\"-C\", \"target-cpu=native\"]\n");
  symlinkSync(join(dir, "else"), join(probe, ".cargo"), "junction");
  assert.throws(() => inputs(probe, script, null), words("\\.cargo"));
  symlinkSync(join(dir, "else"), join(probe, "src", "deep"), "junction");
  rmSync(join(probe, ".cargo"));
  assert.throws(() => inputs(probe, script, null), words("src/deep"));
  rmSync(join(probe, "src", "deep"));
  assert.equal(inputs(probe, script, null).files, 2);
  // A probe directory that is itself a link gets one refusal, from plan.mjs, before anything is written.
  symlinkSync(probe, join(dir, "linked"), "junction");
  assert.throws(() => inputs(join(dir, "linked"), script, null), /the probe's directory is itself a symbolic link, which the list of inputs does not take/);
  writeFileSync(join(dir, "plan.json"), JSON.stringify(plan(numbered((p) => { p.probe.dir = "linked"; }))));
  const env = { ...process.env };
  delete env.DRYRUN;
  const r = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), "gated", "plain", join(dir, "work")], { encoding: "utf8", env });
  assert.equal(r.status, 1);
  assert.ok(r.stderr.includes("the probe's directory is itself a symbolic link") && r.stderr.trim().split("\n").length === 1, r.stderr);
  assert.equal(existsSync(join(dir, "work")), false);
});

test("each threshold the plan declares is stated on its own, and the spread only as the plan declares", () => {
  const quiet = (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : -0.03 + i / 1000);
  // The margin stayed as one build read it; this run reads the reduction alone.
  const win = legacyReport(results({ change: quiet, edit: (p) => { p.workloads[0].reduction = 0.02; p.workloads[0].reads = ["reduction"]; } }));
  assert.deepEqual([win.json.gated.margin, win.json.gated.reading, win.json.gated.win], ["not read", "not read", `reduction established${U}`]);
  assert.ok(win.md.includes("- The margin, `plain`: not read by this run: it stays as one build read it, whatever this run reads."));
  assert.ok(win.md.includes("| the margin is not read |"));
  // The reduction stayed as one build read it; this run reads the margin alone.
  const margin = legacyReport(results({ change: quiet, edit: (p) => { p.workloads[0].reduction = 0.02; } }));
  assert.deepEqual([margin.json.gated.reading, margin.json.gated.win], [`pass${U}`, "not read"]);
  assert.ok(margin.md.includes("- A CPU-cost win, a smallest worthwhile reduction of 2.00%: not read by this run"));
  // An A/A records a spread only if its plan says so before the run, and only complete and resolved.
  const records = (p) => { p.workloads[0].recordsSpread = true; };
  const kept = legacyReport(results({ change: quiet, edit: records }));
  assert.equal(kept.json.gated.recordsSpread, true);
  assert.ok(kept.md.includes("the plan declares that this A/A records a placement spread for the workload. It is complete and resolved, so it gives -0.20% to +0.20%, which is recorded only by a pull request that changes the Choice."));
  assert.ok(legacyReport(results({ edit: records, change: (c, i) => (c === "aa-plain" && i === 1 ? 0.02 : 0) })).md.includes("It is not a complete, resolved A/A, so it records none."));
  assert.ok(legacyReport(results({ change: quiet })).md.includes("the plan declares that this A/A records no placement spread, so it records none whatever it read."));
  // The declaration a plan's pull request lists says the same before the run.
  const lines = declaration(resolve(plan((p) => { p.workloads[0].reduction = 0.02; p.workloads[0].K = 30; p.workloads[0].sizedFrom = "an A/A made up for a test"; }), "gated", "plain"));
  assert.equal(lines[1], "thresholds: the margin (+1%, no floor): read by this run; a smallest worthwhile reduction of 2.00%: not read by this run, so it stays as one build read it");
  assert.equal(lines[2], "the A/A records no placement spread");
});

test("the trend reads a gated part's report.json as it is written: the change's lower bound against its own threshold", () => {
  // At K = 5 the lower bound is the smallest placement median and the bound the largest.
  const pilot = freshResults({ part: "pilot", edit: sized, change: even() });
  const from = (low) => (c, i) => (c === "aa-plain" ? (i - 3) / 1000 : low + (i - 1) / 1000);
  // What a run holds its report to is here what the test itself knows, not what the report
  // says: the plan file it wrote, the plan's two commits, and the K and the run id the pilot's
  // own report gives.
  const p = report(pilot).json, K = p.pilot.sizing.K, run = p.run;
  const of = (res, more) => ({ plan: createHash("sha256").update(readFileSync(join(res, "..", "..", "plan.json"))).digest("hex"), base: EXAMPLE.base, head: EXAMPLE.head, dry: false, K, from: run, ...more });
  // A pilot's report as a run takes it: a pilot part's of the plan, complete, and a dry one's too.
  assert.deepEqual([p.part, p.workload, p.plan, p.dry, p.exit, p.pilot.sizing.ok, K, run], ["pilot", "plain", of(pilot).plan, false, 0, true, 5, `sealed-v2-${RUN}`]);
  const d = report(freshResults({ part: "pilot", edit: sized, dry: {}, change: even() })).json;
  assert.deepEqual([d.part, d.dry, d.exit, d.pilot.sizing.ok], ["pilot", true, 0, false]);
  const read = (opts, more = {}) => { const res = freshResults(opts); return reading(0.02, "plain", { report: report(res).json, expect: of(res, more) }); };
  const pass = read({ edit: sized, sizedFrom: pilot, change: from(0.003) });
  assert.deepEqual([pass.state, pass.text], ["pass", "+0.30% to +0.70%, median +0.50%, K = 5, A/A resolved"]);
  near(pass.lower, 0.003);
  near(pass.bound, 0.007);
  near(pass.median, 0.005);
  // The kit's margin reads the bound against +1%; the trend reads the lower bound against its
  // threshold. A bound over the threshold with a lower bound under it is not a rise shown.
  assert.deepEqual(read({ edit: sized, sizedFrom: pilot, change: from(0.017) }).text, "+1.70% to +2.10%, median +1.90%, K = 5, A/A resolved");
  assert.equal(read({ edit: sized, sizedFrom: pilot, change: from(0.017) }).state, "pass");
  const past = read({ edit: sized, sizedFrom: pilot, change: from(0.021) });
  assert.deepEqual([past.state, past.text], ["past", "+2.10% to +2.50%, median +2.30%, K = 5, A/A resolved"]);
  // Not read, each for its own reason: an A/A that did not resolve, a comparison without all
  // its placements, a K nothing checked, a dry run, results the kit refuses, and a report of
  // another plan, commit or K than the run's, or a pilot's.
  const not = (opts, text, more) => { const r = read(opts, more); assert.equal(r.state, "not read", text); assert.ok(r.text.startsWith(text), `${r.text} does not start with ${text}`); };
  const incomplete = "the gated part is not complete: a comparison without all its placements has no bound";
  not({ edit: sized, sizedFrom: pilot, change: (c, i) => (c === "aa-plain" ? (i === 2 ? 0.015 : 0) : 0.05) }, "the A/A did not resolve (bounds +1.50% and ");
  not({ edit: sized, sizedFrom: pilot, change: from(0.05), touch: (res, put) => { const f = join("change-plain", "p003", "placement.txt"); put(f, readFileSync(join(res, f), "utf8").replace(/ended .*\n$/, "")); } }, incomplete);
  not({ edit: sized, sizedFrom: pilot, change: from(0.05), touch: (res) => rmSync(join(res, "aa-plain", "p001"), { recursive: true }) }, incomplete);
  not({ change: from(0.05) }, "K was not checked by the kit");
  not({ dry: {}, change: from(0.05) }, "the report is a dry run's, and this run is not one");
  not({ dry: {}, change: from(0.05) }, "DRY RUN, read for nothing (+5.00% to +5.", { dry: true });
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "the report is not a dry run's, and this run is one", { dry: true });
  not({ edit: sized, sizedFrom: pilot, touch: (res) => rmSync(join(res, "run-id")) }, "the kit refused the results: no run-id in the results");
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "the report is of another plan than this run's", { plan: "0".repeat(64) });
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "the report is of another base than this run's", { base: "0".repeat(40) });
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "the report is of another head than this run's", { head: "0".repeat(40) });
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "K = 5 is not the K this run's pilot sized", { K: 6 });
  not({ edit: sized, sizedFrom: pilot, change: from(0.05) }, "K = 5 is not the K this run's pilot sized", { from: "another run's pilot" });
  not({ part: "pilot", edit: sized, change: even() }, "the report is not a gated part's of this workload");
});
