import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";

import { parseStatsSample, summarizeSamples } from "../catalog/stats.mjs";
import { maxStatsSamples } from "./raw-contract.mjs";

function cpuSet(value) {
  assert.match(value, /^\d+(?:-\d+)?(?:,\d+(?:-\d+)?)*$/, "invalid observed CPU inventory");
  const used = new Set();
  for (const part of value.split(",")) {
    const [first, last = first] = part.split("-").map(Number);
    assert.ok(Number.isSafeInteger(first) && first >= 0 && last >= first && last <= 4095, "invalid observed CPU range");
    for (let i = first; i <= last; i++) { assert.ok(!used.has(i), "duplicate observed CPU"); used.add(i); }
  }
  return used;
}
function cpuBudget(c, milliseconds, onlineCpus) {
  const cores = c.cpuset ? cpuSet(c.cpuset).size : onlineCpus.size, period = c.cpuPeriod || 100000;
  const quota = c.nanoCpus ? c.nanoCpus / 1e9 * period : c.cpuQuota;
  const usec = (milliseconds + 2) * 1000;
  // Two truncated wall-clock endpoints, two partial CFS periods, and a
  // conservative whole period per CPU for non-expiring local runtime slices.
  return Math.min(cores * usec, quota * (Math.ceil(usec / period) + 1) + cores * period) + 2;
}

// Keep the metric export and the engine's own denominator, not a duration
// inferred from those metrics or the configured scenario duration.
export async function retainLoadEvidence(docker, container, folder, phase) {
  for (const [remote, local] of [["summary", `${phase}.json`], ["clock", `${phase}-clock.json`]]) {
    const path = join(folder, local);
    await docker(["cp", `${container}:/tmp/marketplace-${remote}.json`, path]);
    assert.ok(statSync(path).size <= 32 * 2 ** 20, "load evidence exceeds file limit");
  }
  return JSON.parse(readFileSync(join(folder, `${phase}.json`), "utf8"));
}

export function validateLoadExecution({ load, summary, clock, start, end, seconds, stop, events, app, upstream, stats, before, after, lastCpu, raw, phase, cpus, online }) {
  assert.equal(load.state.Running, false); assert.equal(load.state.OOMKilled, false); assert.equal(load.state.ExitCode, 0);
  const began = Date.parse(load.state.StartedAt), finished = Date.parse(load.state.FinishedAt);
  assert.ok(began >= start && finished <= end && finished >= began, "k6 execution outside phase window");
  assert.deepEqual(Object.keys(clock), ["testRunDurationMs"]);
  const elapsed = clock.testRunDurationMs;
  // Date.parse truncates Docker's sub-ms timestamps. The engine clock includes
  // graceful completion, but excludes Docker startup/teardown. Never use the
  // configured duration as the counter rate's denominator.
  assert.ok(Number.isFinite(elapsed) && elapsed >= seconds * 1000 - 1e-6 && elapsed <= finished - began + 2, "k6 engine duration truncated/outside container window");
  const metrics = summary.metrics;
  const requests = metrics?.http_reqs?.values ?? metrics?.http_reqs;
  assert.ok(requests?.count > 0, "invalid k6 request counter/rate");
  // Both exports use k6 TestRunDuration. Only float64 division/JSON rounding
  // differs, not scheduling jitter (which is already in the engine clock).
  for (const [name, raw] of Object.entries(metrics)) {
    const counter = raw?.values ?? raw;
    if (counter?.count === undefined) {
      assert.ok(raw?.type !== "counter" && !["http_reqs", "iterations", "dropped_iterations", "data_sent", "data_received"].includes(name), `missing k6 ${name} counter`);
      continue;
    }
    assert.ok(Number.isSafeInteger(counter.count) && counter.count >= 0 && Number.isFinite(counter.rate) && counter.rate >= 0, `invalid k6 ${name} counter/rate`);
    const expected = counter.count / (elapsed / 1000);
    assert.ok(Math.abs(counter.rate - expected) <= Math.max(expected, counter.rate) * 1e-12, `k6 ${name} count/rate differs from engine elapsed clock`);
  }
  const metric = (name) => metrics[name]?.values ?? metrics[name];
  const maximum = metric("vus_max"), iterations = metric("iterations");
  for (const name of Object.keys(metrics).filter((n) => n === "iteration_duration" || n.startsWith("http_req_") && n !== "http_req_failed")) {
    const trend = metric(name);
    // Durations are measured within engine execution, including graceful stop.
    assert.ok(Number.isFinite(trend?.max) && trend.max <= elapsed + Math.max(1e-6, elapsed * 1e-12), `k6 ${name} latency exceeds engine elapsed`);
    if (maximum && !name.includes("{")) {
      const count = name === "iteration_duration" ? iterations?.count : requests.count;
      assert.ok(Number.isFinite(trend.avg) && count * trend.avg <= maximum.max * elapsed * (1 + 1e-12), `k6 ${name} duration work exceeds VU execution capacity`);
    }
  }
  if (metric("http_req_duration") && metric("iteration_duration") && iterations) {
    const http = metric("http_req_duration"), iteration = metric("iteration_duration");
    const unfinished = requests.count - iterations.count;
    assert.ok(http.avg * requests.count <= (iteration.avg * iterations.count + unfinished * http.max) * (1 + 1e-12), "HTTP duration work exceeds completed/unfinished iteration work");
    if (unfinished === 0) assert.ok(http.max <= iteration.max + Math.max(1e-6, iteration.max * 1e-12), "HTTP maximum exceeds completed iteration maximum");
  }
  if (load.env) {
    assert.ok(maximum?.max <= (load.env.MODE === "fixed" ? 1000 : Number(load.env.VUS)), "k6 VUs exceed native scenario limit");
    const dropped = metric("dropped_iterations")?.count ?? 0;
    if (load.env.MODE !== "fixed") assert.equal(dropped, 0, "closed VU scenario cannot drop scheduled iterations");
    else {
      // The executor truncates 1s/rate to whole nanoseconds, starts at slot 0,
      // and cannot schedule beyond the engine's total elapsed window. Using
      // that wider window (not just the configured duration) allows real jitter.
      const tick = Math.floor(1e9 / Number(load.env.RATE));
      assert.ok(Number.isSafeInteger(tick) && tick > 0, "invalid native arrival-rate tick");
      const slots = Math.floor(Math.ceil(elapsed * 1e6 + 1) / tick) + 1;
      assert.ok(Number.isSafeInteger(requests.count + dropped) && requests.count + dropped <= slots, "k6 requests/drops exceed execution schedule capacity");
    }
  }
  if (!app) return; // The standalone k6 producer test has no app or sidecars.
  const onlineCpus = cpuSet(online);
  for (const [c, role, memory] of [[app, "app", 1024], [load, "load", 2048], [upstream, "api", 512]]) {
    if (!c) continue;
    const { quota, cpuset } = cpus[role];
    assert.equal(c.memoryBytes, memory * 2 ** 20, "container memory limit differs");
    assert.equal(c.cpuset, cpuset ?? "", "container CPU placement differs");
    if (cpuset) for (const n of cpuSet(cpuset)) assert.ok(onlineCpus.has(n), "CPU placement outside online inventory");
    assert.ok(c.nanoCpus === quota * 1e9 && c.cpuPeriod === 0 && c.cpuQuota === 0 ||
      c.nanoCpus === 0 && Number.isSafeInteger(c.cpuPeriod) && c.cpuPeriod >= 1000 && c.cpuPeriod <= 1000000 &&
      Number.isSafeInteger(c.cpuQuota) && c.cpuQuota / c.cpuPeriod === quota, "container CPU quota differs");
    assert.ok(!c.state.Error && !c.state.Restarting, "container error or restart");
  }
  let terminal = Infinity;
  if (stop) {
    assert.ok(events.every((e) => e.ms >= start && e.ms <= end), "Docker events outside phase window");
    if (stop.exitCode === null) {
      assert.ok(events.some((e) => e.action === "oom" && e.ms >= began && e.ms <= finished), "app OOM is outside generator execution");
    } else {
      const at = Date.parse(app.state.FinishedAt);
      assert.ok(at >= began && at <= finished, "app stop is outside generator execution");
      // A millisecond sample must not make a sub-millisecond exit look earlier.
      terminal = at + Number(/\.\d{3}\d*[1-9]/.test(app.state.FinishedAt));
    }
  }
  if (phase === "warmup") return;
  assert.ok(stats, "missing phase statistics");
  const path = join(raw, `${phase}-stats.log`);
  assert.ok(statSync(path).size <= 32 * 2 ** 20 && statSync(path + ".json").size <= 32 * 2 ** 20, "stats exceed file limit");
  const { samples } = JSON.parse(readFileSync(path + ".json", "utf8"));
  const participants = [app, upstream].filter(Boolean);
  const text = readFileSync(path, "utf8");
  assert.ok(text.endsWith("\n"), "truncated stats log");
  const history = text.trim().split("\n").filter((line) => line.trim()).map(parseStatsSample);
  assert.ok(history.every((p) => participants.some((c) => c.name === p.name)), "unexpected stats participant");
  for (const c of participants) {
    const { name } = c;
    const rows = samples[name], observed = history.filter((p) => p.name === name);
    assert.ok(rows.length > 0 && rows.length <= maxStatsSamples && rows.length === observed.length, "invalid stats sample count");
    const expected = c === app ? 1024 : 512;
    let last = start;
    for (const [i, { t, cpu, mem }] of rows.entries()) {
      const sample = observed[i];
      assert.ok(Number.isSafeInteger(t) && t >= last && t <= end, "invalid stats clock");
      assert.ok(cpu === sample.cpu && mem === sample.mem, "stats history differs from Docker");
      assert.ok(cpu <= onlineCpus.size * 100 + 0.005, "sampled CPU exceeds physical host capacity");
      const zero = c === app && t >= terminal && cpu === 0 && mem === 0;
      assert.ok((zero && sample.limit.mib === 0) || Math.abs(sample.limit.mib - expected) <= sample.limit.rounding + 1e-12, "wrong memory limit");
      assert.ok(zero || mem > 0 && mem <= expected + sample.usage.rounding + 1e-12, "invalid memory sample");
      last = t;
    }
    assert.deepEqual(stats[name], summarizeSamples(rows), "stats aggregate differs from raw history");
    const since = Date.parse(c.state.StartedAt);
    assert.ok(before[name] >= 0 && before[name] <= cpuBudget(c, began - since, onlineCpus), "invalid CPU counter before load");
    assert.ok(before[name] >= (lastCpu.get(c.id) ?? 0), "cumulative CPU counter rewound between phases");
    lastCpu.set(c.id, after[name] ?? before[name]);
    if (!stop) {
      assert.ok(last - rows[0].t >= Math.max(0, seconds - 5) * 1000, "truncated stats coverage");
      assert.ok(after[name] > before[name] && after[name] <= cpuBudget(c, end - since, onlineCpus), "invalid CPU counter after load");
      assert.ok(after[name] - before[name] <= cpuBudget(c, end - start, onlineCpus), "CPU delta exceeds phase capacity");
    }
  }
}
