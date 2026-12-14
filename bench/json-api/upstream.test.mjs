import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { createServer as createHttpServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { observationMaxSeconds, observationSampleLimit, observationSlackSeconds, observationTickMs } from "../catalog/upstream-workers.mjs";
import { commandStopGraceMs, descriptor, loadConfig, loadTimeoutSlackMs, parseArgs, payloads, upstreamObservationTailMs, upstreamObserveRequestMs } from "./contract.mjs";
import { captureJson, readUpstreamSnapshot } from "./check.mjs";
import { verifyFunctional } from "./evidence.mjs";
import { capturePhase } from "./phase.mjs";

async function startUpstream(t, p) {
  const dir = mkdtempSync(join(tmpdir(), "json-workers-")), fixture = join(dir, "records.json");
  writeFileSync(fixture, JSON.stringify(p.records()));
  const listener = createServer().listen(0, "127.0.0.1");
  await once(listener, "listening");
  const port = listener.address().port;
  await new Promise((resolve) => listener.close(resolve));
  const child = fork(new URL("./upstream.mjs", import.meta.url), [p.path], {
    execArgv: ["--max-old-space-size=64"], env: { ...process.env, PORT: String(port), CATALOG_FIXTURE_PATH: fixture },
  });
  const done = once(child, "exit");
  t.after(async () => {
    child.kill(); await done;
    assert.equal(dirname(dir), tmpdir()); rmSync(dir, { recursive: true });
  });
  const [ready] = await Promise.race([once(child, "message"), done]);
  assert.equal(ready?.type, "catalog-ready");
  return { dir, ready, base: `http://127.0.0.1:${port}` };
}

for (const p of Object.values(payloads)) test(`${p.path} sums reads and finishes from both fixed workers`, { timeout: 15000 }, async (t) => {
  const records = p.records(), { ready, base } = await startUpstream(t, p), control = `${base}/__${p.path}/control`;
  const post = async (body, url = control) => {
    const r = await fetch(url, { method: "POST", body: JSON.stringify(body) });
    assert.equal(r.status, 200); return r.json();
  };
  const read = async (status, record) => {
    const r = await fetch(`${base}/${p.path}/records/${p.first}`, { redirect: "manual", headers: { Connection: "close" } });
    assert.equal(r.status, status);
    if (status === 302) assert.equal(r.headers.get("location"), "/marketplace/records/item_2");
    const body = await r.text();
    if (record) assert.deepEqual(JSON.parse(body), record);
  };
  const observe = control.replace("/control", "/observe");
  await post({ observation: "begin", seconds: 5 }, observe);
  await Promise.all(Array.from({ length: 24 }, () => read(200, records[p.first])));
  const snapshot = await readUpstreamSnapshot(control);
  const counts = snapshot.upstreamControl.workers.map(w => w.requests[p.first]);
  t.diagnostic(`worker reads: ${counts.join(" + ")} = ${snapshot.upstreamReads[p.first]}`);
  assert.ok(counts.every(n => n > 0)); assert.equal(counts[0] + counts[1], 24);
  assert.deepEqual(snapshot.upstreamReads, { [p.first]: 24 });
  assert.deepEqual(snapshot.upstreamResponses, { status: 200, completed: { 200: 24 }, aborted: 0 });
  const { processes } = await post({ observation: "end" }, observe);
  assert.deepEqual(processes.map(row => row.identity), ready.identities);
  const changed = { ...records[p.first], title: "changed" };
  await post({ record: changed, pretty: true });
  for (let i = 0; i < 4; i++) await read(200, changed);
  for (const status of p.errors) {
    await post({ status });
    for (let i = 0; i < 4; i++) await read(status);
    const result = await readUpstreamSnapshot(control);
    assert.deepEqual(result.upstreamReads, { [p.first]: 4 });
    assert.deepEqual(result.upstreamResponses, { status, completed: { [status]: 4 }, aborted: 0 });
  }
  await post({});
  assert.deepEqual((await readUpstreamSnapshot(control)).upstreamReads, {});
});

test("a k6 timeout and its stop end before the workers' own observation deadline", () => {
  // The workers' deadline starts when they take "begin", up to one request timeout before the
  // runner starts the k6 command. The command is stopped at its timeout and settles within one
  // stop grace (a second one covers Windows' taskkill wait). The runner sends "end" as soon as
  // it settles, without waiting for the CPU counter reads or sampler drains (the next test
  // checks the order). The request itself waits for the delayed ticks, bounded by its request
  // timeout. Otherwise the deadline exits the shared upstream, and every later cell of that
  // payload fails.
  const latestEndMs = upstreamObserveRequestMs + loadTimeoutSlackMs + 2 * commandStopGraceMs + upstreamObservationTailMs + upstreamObserveRequestMs;
  assert.ok(observationSlackSeconds * 1000 > latestEndMs, `${observationSlackSeconds} s deadline before a ${latestEndMs} ms end`);
  // The longest load the runner accepts still fits the workers' sample bound at their tick.
  assert.throws(() => parseArgs(["j1", "--group", "json-api", "--duration", String(observationMaxSeconds + 1)]), /--duration must be 1\.\.300/);
  assert.ok(1 + (observationMaxSeconds + observationSlackSeconds) * 1000 / observationTickMs + 1 <= observationSampleLimit);
  // The runner hands its stop grace to the command helper, which keeps its own default.
  const runner = readFileSync(new URL("./run.mjs", import.meta.url), "utf8");
  assert.ok(runner.includes("commands(repo, { pipeGrace: c.commandStopGraceMs })"), "run.mjs no longer passes the stop grace");
  assert.ok(runner.includes("AbortSignal.timeout(c.upstreamObserveRequestMs)"), "run.mjs no longer bounds the observe request");
  // The cold probe keeps both workers' receipts, and no functional check opts out of them.
  assert.ok(runner.includes("upstreamControl: { before: upstreamBefore.upstreamControl, after: upstreamAfter.upstreamControl }"), "run.mjs no longer keeps the cold worker receipts");
  assert.ok(!runner.includes("workers: false"), "run.mjs turned off a per-worker functional check");
});

test("the phase sends the end of the workers' observation without waiting for CPU counters or samplers", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "json-observe-order-"));
  t.after(() => { assert.equal(dirname(folder), tmpdir()); rmSync(folder, { recursive: true, force: true }); });
  mkdirSync(join(folder, "order"));
  const options = { duration: 1, warmup: 1, rate: 3 }, order = [];
  let counterReads = 0, saved;
  const io = {
    async observe() { return { participants: { load: { containerId: "a".repeat(64) } } }; },
    async counters() { order.push(counterReads++ ? "CPU after" : "CPU before"); return {}; },
    sample() { return { async stop() { order.push("sampler drained"); return { app: [], upstream: [] }; } }; },
    async workers(observation) { order.push(observation); return observation === "end" ? [] : undefined; },
    async execute() {
      order.push("k6 settled");
      throw Object.assign(new Error("command deadline"), { exit: { code: null, signal: "SIGKILL" }, clock: { startedAt: 1, finishedAt: 2 } });
    },
    async reads() { return {}; },
    async copy() { throw new Error("no command artifacts"); },
    write(path, raw) { saved = raw; return { path }; },
  };
  await assert.rejects(capturePhase({ folder, path: "order", stage: "sat64", config: loadConfig(options, "sat64"),
    expected: { source: "api" }, options, tools: { node: {}, k6: {} }, context: { workers: true }, io }), /command deadline/);
  assert.deepEqual(order.slice(0, 4), ["CPU before", "begin", "k6 settled", "end"]);
  assert.ok(order.indexOf("end") < order.indexOf("CPU after") && order.indexOf("end") < order.indexOf("sampler drained"));
  assert.deepEqual(saved.processes, []);
});

// Identities are native only on Linux. Elsewhere give each real process a native-shaped
// receipt keyed by its PID, so the same real control sequence checks on any host.
function nativeReceipts(events) {
  const native = (id) => ({ ...id, native: true, start: String(id.pid), boot: "b".repeat(36), cgroup: "0::/test" });
  return events.map((e) => {
    if (e.kind !== "control") return e;
    const body = JSON.parse(e.body);
    return { ...e, body: JSON.stringify({ ...body, coordinator: native(body.coordinator),
      workers: body.workers.map(w => ({ ...w, identity: native(w.identity) })) }) };
  });
}

test("the functional check reads each worker's receipt and exactly one epoch per control", { timeout: 60000 }, async (t) => {
  for (const profile of descriptor().cases) {
    const p = payloads[profile.payload], records = p.records(), { dir, base: upstream } = await startUpstream(t, p);
    // Test adapter only; it does not qualify any registry member.
    const app = createHttpServer(async (req, res) => {
      const id = req.url.slice(`/api/${p.path}/`.length);
      const send = (status, body) => { res.writeHead(status, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
      try {
        let record = records[id];
        if (profile.source === "api") {
          const response = await fetch(`${upstream}/${p.path}/records/${id}`, { redirect: "manual" });
          if (response.status === 404) { await response.arrayBuffer(); return send(404, {}); }
          if (!response.ok) { await response.arrayBuffer(); return send(502, {}); }
          record = await response.json();
        }
        return record ? send(200, record) : send(404, {});
      } catch { return send(502, {}); }
    });
    await new Promise((resolve) => app.listen(0, "127.0.0.1", resolve));
    t.after(() => new Promise((resolve) => { app.close(resolve); app.closeAllConnections(); }));
    const recordsPath = join(dir, "check-records.json"), rawPath = join(dir, "raw.jsonl");
    writeFileSync(recordsPath, JSON.stringify(records));
    const functional = await captureJson({ identity: profile, recordsPath, rawPath, base: `http://127.0.0.1:${app.address().port}`, upstream });
    const events = nativeReceipts(readFileSync(rawPath, "utf8").trim().split("\n").map((line) => JSON.parse(line)));
    const verify = (changed) => verifyFunctional(functional, changed, profile, records);
    assert.equal(verify(events), true, profile.key);
    const controls = events.flatMap((e, i) => e.kind === "control" ? [i] : []);
    const edit = (index, change) => {
      const changed = structuredClone(events), body = JSON.parse(changed[index].body);
      change(body); changed[index].body = JSON.stringify(body); return changed;
    };
    const epoch = (n) => (body) => { body.epoch += n; for (const w of body.workers) w.epoch += n; };
    // A control applied twice between two reads: every later answer is one epoch on.
    const skipped = structuredClone(events);
    for (const i of controls.slice(1)) skipped[i] = edit(i, epoch(1))[i];
    assert.throws(() => verify(skipped), /epoch skipped or repeated/, profile.key);
    assert.throws(() => verify(edit(controls.at(-1), epoch(-1))), /epoch skipped or repeated/, profile.key);
    assert.throws(() => verify(edit(controls.at(-1), (body) => { body.workers[1].epoch++; })), /worker controls disagree/, profile.key);
    assert.throws(() => verify(edit(controls.at(-1), (body) => { body.workers[0].identity.pid += 10; })), /workers changed/, profile.key);
    assert.throws(() => verify(edit(controls.at(-1), (body) => { body.workers[0].identity.native = false; })), /invalid upstream process identity/, profile.key);
    // Forged finishes and configurations in the right epoch: an abort, or another status.
    const forged = (body) => { body.workers[0].aborted = 7; };
    const unhealthy = (body) => { for (const row of [body, ...body.workers]) row.status = 503; };
    for (const i of [controls[0], controls.at(-1)]) {
      assert.throws(() => verify(edit(i, forged)), /did not finish its reads as expected/, profile.key);
      assert.throws(() => verify(edit(i, unhealthy)), /status or configuration differs from its control/, profile.key);
    }
    if (profile.source === "api") {
      // The coordinator's sum alone is not enough: a worker's receipt must add up to it.
      const read = controls.find((i) => events[i].method === "GET");
      assert.throws(() => verify(edit(read, (body) => { body.workers[0].requests = {}; body.workers[1].requests = {}; })), /worker counts disagree/, profile.key);
      assert.throws(() => verify(edit(read, forged)), /did not finish its reads as expected/, profile.key);
      assert.throws(() => verify(edit(read, unhealthy)), /status or configuration differs from its control/, profile.key);
      // Each worker's finishes carry the configured status, not just the right total.
      assert.throws(() => verify(edit(read, (body) => { for (const w of body.workers) w.completed = Object.fromEntries(Object.entries(w.completed).map(([, n]) => [503, n])); })),
        /did not finish its reads as expected/, profile.key);
    }
  }
});
