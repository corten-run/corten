import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, readFileSync, rmSync, truncateSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { runInNewContext } from "node:vm";
import childProcess, { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { retainLoadEvidence, validateLoadExecution } from "./load-evidence.mjs";
import { containerReceipt, imageReceipt, loadEnvironment, sourceTree, k6Image, nodeImage, validateLocaleCounters } from "./raw-contract.mjs";
import { acceptEncoding, appUpstreamSysctls, cpuSettings, loadPhases, readLoadSummary, readOutcome, timedProfiles } from "./run-contract.mjs";

import { inspect } from "node:util";
import { EventEmitter } from "node:events";
import { syncBuiltinESMExports } from "node:module";
import { PassThrough } from "node:stream";
import { sampleStats, summarizeSamples } from "../catalog/stats.mjs";
import * as lead from "../load-lead.js";
import { withoutLead } from "../load-tool.mjs";

// Execute the producer's actual k6 callback, mocking only the k6 runtime imports
// and Docker transport. Do not substitute the synthetic saved-folder generator.
function producer(env = { TARGET: "page", LOCALE: "rotating" }) {
  const source = readFileSync(new URL("./load.js", import.meta.url), "utf8")
    .replace('import http from "k6/http";', "").replace('import { check } from "k6";', "")
    .replace('import exec from "k6/execution";', "").replace('import { Counter } from "k6/metrics";', "")
    .replace('import { connectScenario, leadSeconds, openConnection, timedThresholds } from "../load-lead.js";', "")
    .replace("export const options", "const options").replace("export function handleSummary", "function handleSummary")
    .replace("export function connect", "function connect")
    .replace("export default function ()", "function iteration()");
  const scenario = {}, calls = [], headers = [];
  const callbacks = runInNewContext(`${source}\n({handleSummary, iteration, connect, options});`, {
    __ENV: { MODE: "fixed", BASE: "http://app", RATE: "150", DURATION: "15s", VUS: "64", ACCEPT_ENCODING: acceptEncoding, ...env },
    exec: { scenario }, check() {}, ...lead, Counter: class {
      constructor(name) { this.name = name; }
      add(n) { calls.push([this.name, n]); }
    },
    http: { expectedStatuses: () => {}, setResponseCallback: () => {}, get(url, params) { calls.push(url); headers.push(params.headers); return { status: 503 }; } },
  });
  return { ...callbacks, calls, headers, scenario };
}

test("producer marks the selected page before its only GET, by scenario iteration rather than VU or response status", () => {
  const page = producer(), json = producer({ TARGET: "json" });
  for (const index of [5, 0, 7, 3, 11]) {
    const locale = ["en-US", "fr-FR", "de-DE"][index % 3];
    page.scenario.iterationInTest = index; page.iteration();
    assert.deepEqual(page.calls.shift(), [`marketplace_locale_${locale.replace("-", "_")}`, 1]);
    assert.match(page.calls.shift(), new RegExp(`^http://app/marketplace/${locale}/item_[0-9]+$`));
    assert.deepEqual(page.calls, []);
    json.scenario.iterationInTest = index; json.iteration();
    assert.match(json.calls.shift(), /^http:\/\/app\/api\/marketplace\/item_[0-9]+$/); assert.deepEqual(json.calls, []);
  }
  for (const env of [{ TARGET: "page" }, { TARGET: "page", LOCALE: "en-US" }, { TARGET: "json", LOCALE: "" }, { TARGET: "json", LOCALE: "rotating" }]) {
    assert.throws(() => producer(env), /locale/i);
  }
});

test("a closed phase opens each user's connection before its timed scenario; a fixed-rate phase has no lead-in", () => {
  const fixed = producer(), closed = producer({ TARGET: "page", LOCALE: "rotating", MODE: "closed", VUS: "256", DURATION: "60s" });
  const plain = (value) => JSON.parse(JSON.stringify(value));
  assert.deepEqual(plain(fixed.options.thresholds), {});
  assert.deepEqual(plain(fixed.options.scenarios), { marketplace: { executor: "constant-arrival-rate", rate: 150, timeUnit: "1s", duration: "15s", preAllocatedVUs: 200, maxVUs: 1000, gracefulStop: "10s" } });
  assert.deepEqual(plain(closed.options.scenarios), {
    connect: { executor: "per-vu-iterations", exec: "connect", vus: 256, iterations: 1, maxDuration: "3s", gracefulStop: "0s" },
    marketplace: { executor: "constant-vus", vus: 256, duration: "60s", startTime: "3s", gracefulStop: "10s" } });
  assert.deepEqual(plain(closed.options.thresholds), Object.fromEntries(["http_reqs", "http_req_duration", "http_req_failed", "iterations", "iteration_duration", "dropped_iterations"]
    .map((name) => [`${name}{scenario:marketplace}`, []])), "each exports one series and limits nothing");
  closed.connect();
  assert.deepEqual(closed.calls, ["http://app/health/live"], "no locale is counted");
});

test("every page and JSON request offers a browser's Accept-Encoding", () => {
  assert.equal(acceptEncoding, "gzip, deflate, br, zstd");
  for (const target of ["page", "json"]) {
    const load = producer(target === "page" ? { TARGET: "page", LOCALE: "rotating" } : { TARGET: "json" });
    load.scenario.iterationInTest = 0; load.iteration();
    assert.equal(load.headers.length, 1);
    assert.equal(load.headers[0]["Accept-Encoding"], acceptEncoding);
    assert.ok(!Object.keys(load.headers[0]).some((name) => /^if-/i.test(name)), "no validators");
  }
  assert.throws(() => producer({ TARGET: "json", ACCEPT_ENCODING: "" }), /ACCEPT_ENCODING/);
});

test("the Docker receipt keeps every k6 control run.mjs compares, for every profile and phase", () => {
  const s = { options: { warmup: 10, duration: 15, rate: 150 } };
  for (const profile of timedProfiles) for (const phase of loadPhases) {
    const expected = loadEnvironment(s, profile, phase, "marketplace-w1-app");
    const inspected = { Id: "k6", Name: "/k6", Image: "sha256:k6", Config: { Image: k6Image, Cmd: null, Entrypoint: ["k6"], Labels: {},
      Env: [...Object.entries(expected).map(([key, value]) => `${key}=${value}`), "PATH=/usr/bin", "K6_UNRELATED=1"] },
      State: {}, HostConfig: {}, Mounts: [] };
    assert.deepEqual(containerReceipt(inspected).env, expected, `${profile.key} ${phase}`);
  }
});

test("real producer callback and copy path retain k6 engine elapsed, including graceful completion and sub-ms clocks", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "marketplace-load-test-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const { handleSummary } = producer(), count = 1500;
  for (const nanoseconds of [14999999999, 15000000001, 15137123456, 24999999999]) {
    // k6's CounterSink.Format uses duration.Seconds(); handleSummary exports
    // float64(duration)/float64(time.Millisecond). Keep their independent math.
    const elapsed = nanoseconds / 1e6;
    const counter = (count) => ({ count, rate: count / (nanoseconds / 1e9) });
    const legacy = { metrics: { http_reqs: counter(count), iterations: counter(count - 1), dropped_iterations: counter(0), data_received: counter(12345), data_sent: counter(6789) } };
    const outputs = { "/tmp/marketplace-summary.json": JSON.stringify(legacy), ...handleSummary({ state: { testRunDurationMs: elapsed } }) };
    const calls = [];
    const docker = async (args) => {
      calls.push(args);
      assert.equal(args[0], "cp"); assert.ok(args[1].startsWith("native-k6:"));
      const content = outputs[args[1].slice("native-k6:".length)]; assert.equal(typeof content, "string"); writeFileSync(args[2], content);
    };
    const summary = await retainLoadEvidence(docker, "native-k6", folder, "fixed");
    assert.deepEqual(calls, [
      ["cp", "native-k6:/tmp/marketplace-summary.json", join(folder, "fixed.json")],
      ["cp", "native-k6:/tmp/marketplace-clock.json", join(folder, "fixed-clock.json")],
    ]);
    const clock = JSON.parse(readFileSync(join(folder, "fixed-clock.json")));
    assert.deepEqual(clock, { testRunDurationMs: elapsed }); assert.deepEqual(summary, legacy);
    const start = Date.parse("2026-01-01T00:00:00.000Z"), end = start + Math.ceil(elapsed) + 1500;
    const load = { state: { Running: false, OOMKilled: false, ExitCode: 0,
      StartedAt: "2026-01-01T00:00:00.123456789Z", FinishedAt: new Date(start + Math.ceil(elapsed) + 777).toISOString() } };
    const evidence = { load, summary, clock, start, end, seconds: 15 };
    validateLoadExecution(evidence);
    const rate = summary.metrics.http_reqs.rate;
    summary.metrics.http_reqs.rate = 1e9; assert.throws(() => validateLoadExecution(evidence), /count\/rate/); summary.metrics.http_reqs.rate = rate;
    for (const name of ["iterations", "dropped_iterations", "data_received", "data_sent"]) {
      const original = summary.metrics[name];
      for (const bad of [{ ...original, rate: 1e9 }, { ...original, count: -1 }, { rate: original.rate }]) {
        summary.metrics[name] = bad; assert.throws(() => validateLoadExecution(evidence), /counter|count\/rate/, name);
      }
      summary.metrics[name] = original;
    }
    for (const bad of [14997, elapsed + 2000, "15000", null, Infinity]) assert.throws(() => validateLoadExecution({ ...evidence, clock: { testRunDurationMs: bad } }));
    assert.throws(() => validateLoadExecution({ ...evidence, clock: {} }));
  }
  await assert.rejects(retainLoadEvidence(async (args) => { if (args[1].includes("clock")) throw new Error("missing raw clock"); }, "native-k6", folder, "fixed"), /missing raw clock/);
});

test("execution bounds conserve arrival slots and latency work without rejecting valid drops or cutoff work", (t) => {
  const elapsed = 15137.123456, counter = (count) => ({ count, rate: count / (elapsed / 1000) });
  const original = {
    load: { env: { MODE: "fixed", RATE: "150", VUS: "64" }, state: { Running: false, OOMKilled: false, ExitCode: 0,
      StartedAt: "2026-01-01T00:00:00.100Z", FinishedAt: "2026-01-01T00:00:16Z" } },
    summary: { metrics: { http_reqs: counter(2250), iterations: counter(2250), vus_max: { max: 200 },
      http_req_duration: { avg: 1, max: 4 }, iteration_duration: { avg: 1, max: 4 } } },
    clock: { testRunDurationMs: elapsed }, start: Date.parse("2026-01-01T00:00:00Z"), end: Date.parse("2026-01-01T00:00:17Z"), seconds: 15,
  };
  validateLoadExecution(original);
  for (const edit of [
    (v) => { v.summary.metrics.dropped_iterations = counter(1e9); },
    (v) => { v.summary.metrics.http_reqs = counter(1e9); v.summary.metrics.iterations = counter(1e9); },
    (v) => { v.summary.metrics.http_req_duration.max = 1e9; },
    (v) => { v.summary.metrics.iteration_duration.max = 1e9; },
    (v) => { v.summary.metrics.http_req_waiting = { avg: 1, max: 1e9 }; },
    (v) => { v.summary.metrics["http_req_duration{expected_response:true}"] = { avg: 1, max: 1e9 }; },
    (v) => { v.summary.metrics.http_req_duration = { avg: 2000, max: 2000 }; },
    (v) => { v.summary.metrics.iteration_duration = { avg: 2000, max: 2000 }; },
    (v) => { v.summary.metrics.http_req_duration.avg = 2; },
    (v) => { v.summary.metrics.http_req_duration.max = 5; },
  ]) { const v = structuredClone(original); edit(v); assert.throws(() => validateLoadExecution(v), /capacity|elapsed|iteration/); }
  const raw = mkdtempSync(join(tmpdir(), "marketplace-stats-"));
  t.after(() => rmSync(raw, { recursive: true, force: true }));
  const log = join(raw, "fixed-stats.log");
  const samples = Array.from({ length: 31 }, (_, i) => ({ t: original.start + 500 + 450 * i, cpu: 100, mem: 102.9 }));
  const row = JSON.stringify({ Name: "app", CPUPerc: "100%", MemUsage: "102.9MiB / 1GiB" }) + "\n";
  writeFileSync(log, row.repeat(samples.length));
  writeFileSync(log + ".json", JSON.stringify({ samples: { app: samples } }));
  const limits = { cpuQuota: 0, cpuPeriod: 0, cpuset: "" };
  const observed = { ...original, raw, phase: "fixed", online: "0-7", cpus: cpuSettings({}), lastCpu: new Map(),
    load: { ...original.load, ...limits, memoryBytes: 2 ** 31, nanoCpus: 4e9 },
    app: { ...limits, id: "first", name: "app", memoryBytes: 2 ** 30, nanoCpus: 1e9, state: { StartedAt: "2025-12-31T23:59:59Z" } },
    stats: { app: summarizeSamples(samples) }, before: { app: 100 }, after: { app: 15000100 } };
  validateLoadExecution(observed);
  assert.throws(() => validateLoadExecution(observed), /rewound/);
  observed.lastCpu.clear();
  const stopped = { ...observed, phase: "warmup", stop: { exitCode: null }, events: [{ action: "oom", ms: original.start + 500 }] };
  validateLoadExecution(stopped);
  for (const ms of [original.start + 10, original.end - 10]) {
    assert.throws(() => validateLoadExecution({ ...stopped, events: [{ action: "oom", ms }] }), /outside generator/);
  }
  for (const edit of [
    (v) => { v.load.memoryBytes = 2 ** 30; },
    (v) => { v.load.nanoCpus = 1e9; },
    (v) => { v.load.cpuset = "0"; },
    (v) => { v.cpus.load.cpuset = v.load.cpuset = "8-11"; },
    (v) => { v.app.cpuset = "1"; },
    (v) => { delete v.stats; },
    (v) => { v.stats.app.memAvgMiB = 103; },
    (v) => { v.before.app = -1; },
    (v) => { v.after.app = 90000000; },
    (v) => { v.app.state.StartedAt = v.load.state.FinishedAt; },
  ]) { const v = structuredClone(observed); edit(v); assert.throws(() => validateLoadExecution(v)); }
  for (const display of [row.repeat(30), row.repeat(31).replace("100%", "99%"), row.repeat(31).replace("1GiB", "512MiB")]) {
    writeFileSync(log, display);
    assert.throws(() => validateLoadExecution(observed));
  }
  writeFileSync(log, row.repeat(31));
  writeFileSync(log + ".json", JSON.stringify({ samples: { app: samples.map((s) => ({ ...s, t: samples[0].t })) } }));
  assert.throws(() => validateLoadExecution(observed), /truncated stats coverage/);
  truncateSync(log, 32 * 2 ** 20 + 1);
  assert.throws(() => validateLoadExecution(observed), /stats exceed/);
  const capacity = structuredClone(original);
  capacity.summary.metrics.http_reqs = counter(1500); capacity.summary.metrics.iterations = counter(1500);
  capacity.summary.metrics.dropped_iterations = counter(750); validateLoadExecution(capacity);
  const cutoff = structuredClone(original);
  cutoff.summary.metrics.iterations = counter(2249); cutoff.summary.metrics.http_req_duration.avg = 1.001;
  validateLoadExecution(cutoff);
  // Boundary slots use the executor's integer-nanosecond tick, not an arbitrary
  // percentage, and allow slot zero plus 1 ns clock conversion rounding.
  const tick = Math.floor(1e9 / 150), slots = Math.floor(Math.ceil(elapsed * 1e6 + 1) / tick) + 1;
  const edge = structuredClone(original); edge.summary.metrics.dropped_iterations = counter(slots - 2250);
  validateLoadExecution(edge); edge.summary.metrics.dropped_iterations = counter(slots - 2249);
  assert.throws(() => validateLoadExecution(edge), /schedule capacity/);
});

test("locale selection evidence distinguishes normal graceful completion from interrupted VUs at cutoff", () => {
  const replay = (counts, requests, completed, elapsed, vus = 2) => {
    const metrics = { http_reqs: { count: requests }, iterations: { count: completed }, vus_max: { max: vus } };
    ["en_US", "fr_FR", "de_DE"].forEach((locale, i) => {
      if (counts[i] !== undefined) metrics[`marketplace_locale_${locale}`] = { count: counts[i] };
    });
    validateLocaleCounters({ target: "page", locale: "rotating" }, metrics, elapsed, 15, { MODE: "closed" });
  };
  replay([1], 1, 1, 15100);
  replay([2, 2, 1], 5, 5, 23000);
  assert.throws(() => replay([1, 2, 2], 5, 5, 23000), /rotation/);
  assert.throws(() => replay([2, 2, 1], 4, 4, 23000), /differ from HTTP/);
  replay([2, 2, 1], 4, 3, 25001); // two VUs still active; one HTTP sample absent
  replay([1, 2, 1], 4, 3, 25001); // fifth index selected; one earlier VU never counted
  assert.throws(() => replay([2, 2, 1], 4, 2, 25001), /exceeds active VUs/);
  assert.throws(() => replay([1, 1, 1], 4, 2, 25001), /cover HTTP/);
});

// Both images must already be cached; no pulls, external networking or ports.
test("pinned real k6 producer exports replayable elapsed against an isolated HTTP mock", { skip: process.env.MARKETPLACE_PRODUCER_MOCK !== "1" }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "marketplace-k6-mock-"));
  const prefix = `marketplace-producer-mock-${randomBytes(5).toString("hex")}`, created = [];
  const docker = async (args) => execFileSync("docker", args, { encoding: "utf8", timeout: 40000, maxBuffer: 2 ** 20, windowsHide: true }).trim();
  t.after(async () => {
    try {
      const errors = [];
      for (const name of created.reverse()) try { await docker(["rm", "-f", "-v", name]); } catch (e) { errors.push(e); }
      assert.equal(errors.length, 0, errors.map((e) => e.message).join("\n"));
    }
    finally { rmSync(folder, { recursive: true, force: true }); }
  });
  const create = async (name, args) => {
    const id = await docker(["create", "--pull=never", "--name", name, "--label", "agent.owner=codex", "--label", "agent.task=corten-bench-marketplace-raw-proof", ...args]);
    created.push(id); return id;
  };
  const mock = await create(`${prefix}-http`, ["--network", "none", "--cpus", "1", "--memory", "128m", nodeImage, "node", "-e",
    "require('http').createServer((q,r)=>setTimeout(()=>{r.statusCode=q.url.startsWith('/failed/')?503:200;r.setHeader('Content-Type','text/html');r.end('<html>mock</html>')},200)).listen(8080,'127.0.0.1')"]);
  await docker(["start", mock]);
  await docker(["exec", mock, "node", "-e", "fetch('http://127.0.0.1:8080').then(r=>{if(!r.ok)process.exit(1)})"]);
  for (const phase of ["served", "failed", "closed"]) {
    const start = Date.now(), closed = phase === "closed";
    const load = await create(`${prefix}-k6-${phase}`, ["--network", `container:${mock}`, "--cpus", "4", "--memory", "2g", "-v", `${resolve("bench")}:/bench:ro`,
      ...Object.entries({ TARGET: "page", MODE: closed ? "closed" : "fixed", BASE: `http://127.0.0.1:8080/${phase}`, LOCALE: "rotating", RATE: "150", VUS: "64", DURATION: "15s", ACCEPT_ENCODING: acceptEncoding }).flatMap(([k, v]) => ["-e", `${k}=${v}`]),
      k6Image, "run", "--quiet", "--summary-export", "/tmp/marketplace-summary.json", "/bench/marketplace/load.js"]);
    await docker(["start", "-a", load]);
    const exported = await retainLoadEvidence(docker, load, folder, phase), summary = closed ? withoutLead(exported, "marketplace") : exported;
    const clock = JSON.parse(readFileSync(join(folder, `${phase}-clock.json`)));
    if (closed) {
      assert.equal(exported.metrics.http_reqs.count - summary.metrics.http_reqs.count, 64, "one lead-in request a user");
      clock.testRunDurationMs -= lead.leadSeconds * 1000;
    }
    const receipt = containerReceipt(JSON.parse(await docker(["inspect", load]))[0]);
    validateLoadExecution({ load: receipt, summary, clock, start, end: Date.now(), seconds: 15 });
    const traffic = readLoadSummary(summary);
    validateLocaleCounters({ target: "page", locale: "rotating" }, summary.metrics, clock.testRunDurationMs, 15, receipt.env);
    assert.equal(traffic.failed, phase === "failed" ? traffic.requests : 0);
    if (phase === "failed") assert.throws(() => readOutcome(summary), /no request succeeded/);
    else assert.equal(readOutcome(summary).failed, 0);
    assert.ok(clock.testRunDurationMs > 15000, "mock's in-flight requests should require real graceful completion");
    t.diagnostic(`measured ${phase} mock only: count=${summary.metrics.http_reqs.count}, iterations=${summary.metrics.iterations.count}, VUsMax=${summary.metrics.vus_max.max}, failureSamples=${JSON.stringify(summary.metrics.http_req_failed)}, checkSamples=${JSON.stringify(summary.metrics.checks)}, rate=${summary.metrics.http_reqs.rate}, engineMs=${clock.testRunDurationMs}, dockerMs=${Date.parse(receipt.state.FinishedAt) - Date.parse(receipt.state.StartedAt)}`);
  }
});

test("marketplace Docker projections retain omitted optional defaults as null without replacing commands", () => {
  for (const command of [{ Entrypoint: ["k6"] }, { Entrypoint: ["k6"], Cmd: null }, { Cmd: ["node"] }, { Entrypoint: null, Cmd: ["node"] }]) {
    const image = { Config: command }, container = { Name: "/synthetic", Config: { ...command, Env: [] }, HostConfig: {}, Mounts: [] };
    for (const receipt of [imageReceipt(image), containerReceipt(container)]) {
      const saved = JSON.parse(JSON.stringify(receipt));
      assert.equal(Object.hasOwn(saved, "cmd"), true); assert.equal(Object.hasOwn(saved, "entrypoint"), true);
      assert.deepEqual(saved.cmd, command.Cmd ?? null); assert.deepEqual(saved.entrypoint, command.Entrypoint ?? null);
    }
  }
  for (const Config of [undefined, null, [], "malformed", false, true, 0, 42]) {
    assert.throws(() => imageReceipt({ Config }), /image configuration missing/);
  }
  assert.throws(() => containerReceipt({ Name: "/synthetic" }));
  for (const Cmd of ["node", ["node\0evil"], [1]]) {
    assert.deepEqual(imageReceipt({ Config: { Cmd } }).cmd, Cmd, "malformed values must not normalize to an empty default");
  }
});

test("Docker receipts observe only the two app socket settings, without filling in defaults", () => {
  const container = { Name: "/synthetic", Config: { Env: ["MARKETPLACE_SOURCE=api"] }, HostConfig: {}, Mounts: [] };
  assert.deepEqual(containerReceipt(container).appUpstreamSysctls, {});
  container.HostConfig.Sysctls = { ...appUpstreamSysctls, "net.ipv4.tcp_tw_reuse": "2", arbitrary: "not retained" };
  assert.deepEqual(containerReceipt(container).appUpstreamSysctls, { ...appUpstreamSysctls, "net.ipv4.tcp_tw_reuse": "2" });
  container.Config.Env = ["MARKETPLACE_SOURCE=fixture"];
  assert.deepEqual(containerReceipt(container).appUpstreamSysctls, { ...appUpstreamSysctls, "net.ipv4.tcp_tw_reuse": "2" });
  container.HostConfig.Sysctls = { arbitrary: "not retained" };
  assert.equal(Object.hasOwn(containerReceipt(container), "appUpstreamSysctls"), false);
});
test("the stats sampler rejects malformed terminal displays and keeps the original rows", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "marketplace-raw-test-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const child = () => {
    const fake = new EventEmitter();
    fake.stdout = new PassThrough(); fake.stderr = new PassThrough();
    fake.kill = (signal) => { setImmediate(() => fake.emit("close", null, signal)); return true; };
    return fake;
  };
  let fake;
  const spawn = t.mock.method(childProcess, "spawn", () => fake);
  syncBuiltinESMExports();
  try {
    for (const [i, [cpu, memory, refusal, malformed]] of [
      ["0.00%", "0B / 0B"],
      ["0.00% invalid", "0B / 0B", /invalid Docker CPU display/],
      ["0.00%", "0B / 0..0B", /invalid Docker memory display/],
      [null, null, /invalid Docker stats sample JSON/, "CAPTURESTATSCANARY"],
    ].entries()) {
      fake = child();
      const file = join(folder, `row-${i}.log`), sampler = sampleStats(["app"], file, 10);
      const line = "  " + (malformed ?? JSON.stringify({ Name: "app", CPUPerc: cpu, MemUsage: memory })) + " \n";
      fake.stdout.write(line);
      if (refusal) {
        await assert.rejects(sampler.stop(), (error) => refusal.test(error.message) && (!malformed || !inspect(error).includes(malformed)));
        assert.throws(() => readFileSync(`${file}.json`), { code: "ENOENT" });
      } else assert.deepEqual((await sampler.stop()).app, { samples: 1, cpuAvgPct: 0, cpuMaxPct: 0, memAvgMiB: 0, memMaxMiB: 0 });
      assert.equal(readFileSync(file, "utf8"), line);
    }
  } finally { spawn.mock.restore(); syncBuiltinESMExports(); }
});

test("source lookup ignores inherited Git redirects/config and never admits an absent local object", () => {
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const expected = sourceTree(commit);
  const edits = { GIT_DIR: "does-not-exist", GIT_WORK_TREE: "does-not-exist", GIT_REPLACE_REF_BASE: "refs/hostile/", GIT_CONFIG_COUNT: "1", GIT_CONFIG_KEY_0: "core.bare", GIT_CONFIG_VALUE_0: "true" };
  const before = Object.fromEntries(Object.keys(edits).map((k) => [k, process.env[k]]));
  try { Object.assign(process.env, edits); assert.equal(sourceTree(commit), expected); assert.throws(() => sourceTree("f".repeat(40))); }
  finally { for (const [k, v] of Object.entries(before)) { if (v === undefined) delete process.env[k]; else process.env[k] = v; } }
});
