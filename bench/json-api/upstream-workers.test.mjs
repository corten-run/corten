import assert from "node:assert/strict";
import test from "node:test";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer, request } from "node:http";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { records as catalogRecords } from "../catalog/fixtures.mjs";
import { records as marketplaceRecords } from "../marketplace/fixtures.mjs";
import { readUpstreamSnapshot } from "./check.mjs";
import { upstreamCommand, upstreamWorkerApparatus } from "./contract.mjs";
import { upstreamProcessPeaks, verifyUpstreamWorkers } from "./production.mjs";
import { poolIds, processObservation, workerPool } from "./production-fixtures.mjs";

const here = dirname(fileURLToPath(import.meta.url)), repo = join(here, "../..");
const payloads = { catalog: { records: catalogRecords, first: "record_1", env: "CATALOG_FIXTURE_PATH" },
  marketplace: { records: marketplaceRecords, first: "item_1", env: "MARKETPLACE_FIXTURE_PATH" } };
// Portable test processes are not native evidence; this stands in the identity fields a Linux host records.
const nativeIds = (pool) => ({ ...pool, coordinator: native(pool.coordinator), workers: pool.workers.map((w) => ({ ...w, identity: native(w.identity) })) });
const native = (id) => ({ ...id, start: String(id.pid), boot: "00000000-0000-4000-8000-000000000000", cgroup: "0::/synthetic", native: true });

async function start(t, path, workers) {
  const folder = mkdtempSync(join(here, ".u3253-workers-"));
  const fixture = join(folder, `${path}.json`); writeFileSync(fixture, JSON.stringify(payloads[path].records()));
  const listener = createServer(); listener.listen(0, "127.0.0.1"); await once(listener, "listening");
  const port = listener.address().port; await new Promise((resolve) => listener.close(resolve));
  // The runner's command, with its preloaded observer, against a local fixture.
  const [, ...flags] = upstreamCommand(path, true);
  const args = [...flags.slice(0, -3), join(here, "upstream-workers.mjs"), path, String(workers)];
  const child = spawn(process.execPath, args, { cwd: repo, windowsHide: true, stdio: ["ignore", "pipe", "pipe", "ipc"],
    env: { ...process.env, PORT: String(port), [payloads[path].env]: fixture, NODE_OPTIONS: `--import=${pathToFileURL(join(here, "upstream-observer.mjs")).href}` } });
  let output = ""; const keep = (b) => { output = (output + b).slice(-16000); };
  child.stdout.on("data", keep); child.stderr.on("data", keep);
  const done = new Promise((resolve) => child.on("close", (code, signal) => resolve({ code, signal })));
  const ready = new Promise((resolve, reject) => {
    child.on("message", (m) => { if (m.type === `${path}-ready`) resolve(m); }); child.on("error", reject);
    done.then(() => reject(new Error(`upstream exited before readiness: ${output}`)));
  });
  const deadline = setTimeout(() => child.kill(), 15000);
  t.after(async () => {
    if (child.exitCode === null && child.signalCode === null) child.kill();
    await done; clearTimeout(deadline);
    assert.equal(dirname(folder), here); rmSync(folder, { recursive: true, force: true });
  });
  const base = `http://127.0.0.1:${port}`;
  const read = (target, value) => new Promise((resolve, reject) => {
    const req = request({ hostname: "127.0.0.1", port, path: target, agent: false, method: value === undefined ? "GET" : "POST",
      headers: { Connection: "close" }, timeout: 5000 }, (res) => {
      let body = ""; res.setEncoding("utf8"); res.on("data", (s) => { body += s; });
      res.on("end", () => resolve({ code: res.statusCode, body, headers: res.headers })); res.on("error", reject);
    });
    req.on("timeout", () => req.destroy(new Error("request deadline"))); req.on("error", reject);
    req.end(value === undefined ? undefined : JSON.stringify(value));
  });
  const identities = (await ready).identities;
  const post = async (value, route = "control") => { const r = await read(`/__${path}/${route}`, value); assert.equal(r.code, 200, output); return JSON.parse(r.body); };
  const snapshot = () => readUpstreamSnapshot(`${base}/__${path}/control`);
  return { identities, read, post, snapshot, done, record: (id = payloads[path].first) => read(`/${path}/records/${id}`) };
}

for (const path of ["catalog", "marketplace"]) {
  test(`${path} JSON upstream workers sum each worker's reads and finished responses and reset them in one epoch`, { timeout: 20000 }, async (t) => {
    const p = await start(t, path, upstreamWorkerApparatus.workers), first = payloads[path].first;
    assert.equal(p.identities.length, upstreamWorkerApparatus.workers + 1);
    await p.post({});
    const empty = await p.snapshot();
    assert.deepEqual([empty.upstreamReads, empty.upstreamResponses], [{}, { completed: {}, aborted: 0, status: 200 }]);
    assert.equal(empty.upstreamWorkers.epoch, 1);
    assert.deepEqual(verifyUpstreamWorkers(nativeIds(empty.upstreamWorkers), empty.upstreamReads, empty.upstreamResponses).map((id) => id.pid),
      p.identities.map((id) => id.pid));
    for (let i = 0; i < 12; i++) assert.equal((await p.record()).code, 200);
    const counted = await p.snapshot();
    assert.deepEqual(counted.upstreamReads, { [first]: 12 });
    assert.deepEqual(counted.upstreamResponses, { completed: { 200: 12 }, aborted: 0, status: 200 });
    assert.ok(counted.upstreamWorkers.workers.every((w) => w.requests[first] > 0), "every worker must serve reads");
    verifyUpstreamWorkers(nativeIds(counted.upstreamWorkers), counted.upstreamReads, counted.upstreamResponses);
    const skewed = structuredClone(nativeIds(counted.upstreamWorkers)); skewed.workers[0].requests[first]++;
    assert.throws(() => verifyUpstreamWorkers(skewed, counted.upstreamReads, counted.upstreamResponses), /sum of worker counters/);
    const unfinished = structuredClone(nativeIds(counted.upstreamWorkers)); unfinished.workers[1].responses.completed[200]--;
    assert.throws(() => verifyUpstreamWorkers(unfinished, counted.upstreamReads, counted.upstreamResponses), /sum of worker observers/);
    if (process.platform === "linux") verifyUpstreamWorkers(counted.upstreamWorkers, counted.upstreamReads, counted.upstreamResponses);
    else assert.throws(() => verifyUpstreamWorkers(counted.upstreamWorkers, counted.upstreamReads, counted.upstreamResponses), /portable/);

    assert.equal((await p.read(`/__${path}/control`, { status: 500 })).code, 400);
    assert.equal((await p.snapshot()).upstreamWorkers.epoch, 1, "a refused control must not start an epoch");
    await p.post({ status: 503 });
    assert.equal((await p.record()).code, 503);
    const failing = await p.snapshot();
    assert.equal(failing.upstreamWorkers.epoch, 2);
    assert.deepEqual(failing.upstreamReads, { [first]: 1 }, "the epoch must reset every worker's reads");
    assert.deepEqual(failing.upstreamResponses, { completed: { 503: 1 }, aborted: 0, status: 503 }, "and every worker's observer");
    assert.ok(failing.upstreamWorkers.workers.every((w) => w.status === 503 && w.epoch === 2));
    if (path === "marketplace") {
      await p.post({ status: 302 });
      for (let i = 0; i < 4; i++) assert.equal((await p.record()).code, 302);
      assert.deepEqual(JSON.parse((await p.read("/__marketplace/control")).body).answers, { 302: 4 });
    }
    await p.post({});
    const reset = await p.snapshot();
    assert.deepEqual([reset.upstreamReads, reset.upstreamResponses.completed], [{}, {}]);
    assert.ok(reset.upstreamWorkers.workers.every((w) => Object.keys(w.requests).length === 0 && Object.keys(w.responses.completed).length === 0));

    // An observation the workers could not finish is refused before any process takes it.
    for (const seconds of [0, 326, 1.5, "1"]) assert.equal((await p.read(`/__${path}/observe`, { observation: "begin", seconds })).code, 400);
    assert.equal((await p.read(`/__${path}/observe`, { observation: "pause" })).code, 400);
    await p.post({ observation: "begin", seconds: 325 }, "observe");
    await p.post({ observation: "end" }, "observe");
    await p.post({ observation: "begin", seconds: 1 }, "observe");
    for (let i = 0; i < 4; i++) await p.record();
    await new Promise((resolve) => setTimeout(resolve, 600));
    const observed = await p.post({ observation: "end" }, "observe");
    assert.deepEqual(observed.processes.map((process) => process.identity.role), ["coordinator", "worker-1", "worker-2"]);
    assert.ok(observed.processes.every((process) => process.samples.length >= 2));
    assert.deepEqual((await p.snapshot()).upstreamReads, { [first]: 4 }, "an observation changes no control state");
  });
}

test("the worker count is the launcher's argument; evidence admits only the recorded apparatus", { timeout: 20000 }, async (t) => {
  const p = await start(t, "catalog", 3);
  assert.deepEqual(p.identities.map((id) => id.role), ["coordinator", "worker-1", "worker-2", "worker-3"]);
  await p.post({});
  for (let i = 0; i < 9; i++) await p.record();
  const counted = await p.snapshot();
  assert.deepEqual(counted.upstreamReads, { record_1: 9 });
  assert.equal(counted.upstreamWorkers.workers.length, 3);
  assert.throws(() => verifyUpstreamWorkers(nativeIds(counted.upstreamWorkers), counted.upstreamReads, counted.upstreamResponses), /receipts missing/);
});

test("a lost JSON upstream worker stops the container's coordinator without a replacement", { timeout: 20000 }, async (t) => {
  const p = await start(t, "marketplace", 2), state = await p.snapshot();
  process.kill(state.upstreamWorkers.workers[1].identity.pid);
  assert.equal((await p.done).code, 1);
});

test("worker receipts refuse a mixed epoch, status, identity or process", () => {
  const reads = { item_1: 3 }, responses = { status: 200, completed: { 200: 3 }, aborted: 0 };
  const pool = workerPool(reads, responses, "marketplace-v2");
  assert.equal(verifyUpstreamWorkers(pool, reads, responses).length, 3);
  for (const [label, mutate, pattern] of [
    ["epoch", (p) => { p.workers[1].epoch = 2; }, /epoch/],
    ["status", (p) => { p.workers[0].status = 503; }, /status/],
    ["configuration", (p) => { p.workers[1].configuration = "f".repeat(64); }, /configuration/],
    ["role", (p) => { p.workers[1].identity.role = "worker-3"; }, /roles/],
    ["pid", (p) => { p.workers[1].identity.pid = p.workers[0].identity.pid; }, /overlap/],
    ["cgroup", (p) => { p.workers[1].identity.cgroup = "0::/other"; }, /different boots or cgroup views/],
    ["portable", (p) => { p.coordinator.native = false; }, /portable/],
    ["count", (p) => { p.workers[0].requests.item_1 = -1; }, /counter/],
    ["aborted", (p) => { p.workers[1].responses.aborted = 1; }, /observers/],
  ]) {
    const changed = structuredClone(pool); mutate(changed);
    assert.throws(() => verifyUpstreamWorkers(changed, reads, responses), pattern, label);
  }
});

test("process samples give each process's busiest interval and must cover the load", () => {
  const ids = poolIds("catalog-v1"), clock = { startedAt: 1_000_000, finishedAt: 1_003_000 };
  const peaks = upstreamProcessPeaks(processObservation(ids, clock, 70), ids, clock.startedAt, clock.finishedAt);
  assert.deepEqual(Object.keys(peaks), ["coordinator", "worker-1", "worker-2"]);
  assert.ok(Math.abs(peaks["worker-1"] - 70) < 0.01 && peaks.coordinator === 0 && peaks["worker-2"] === 0);
  for (const [label, mutate, pattern] of [
    ["late start", (o) => { o.processes[1].samples.shift(); }, /cover the load/],
    ["early end", (o) => { o.processes[2].samples.pop(); }, /cover the load/],
    ["identity", (o) => { o.processes[1].identity = ids[2]; }, /identity differs/],
    ["missing process", (o) => { o.processes.pop(); }, /observations missing/],
    ["reversed", (o) => { o.processes[1].samples[3].cpuUsec = 0; }, /reversed/],
    ["gap", (o) => { o.processes[0].samples.splice(1, 5); }, /gap/],
    ["clock", (o) => { o.processes[0].samples[2].wallMs += 300; }, /contradict/],
  ]) {
    const observation = processObservation(ids, clock, 70); mutate(observation);
    assert.throws(() => upstreamProcessPeaks(observation, ids, clock.startedAt, clock.finishedAt), pattern, label);
  }
});
