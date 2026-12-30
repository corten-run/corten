import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import fs, { existsSync } from "node:fs";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import test from "node:test";
import { isDeepStrictEqual } from "node:util";
import { gunzipSync } from "node:zlib";
import { nativePorts, scenarios, settingsFor, workloadFor } from "./native.mjs";
import { browserJourney, runLiveAdapters } from "./parity.mjs";
import { artifact } from "./fixtures.mjs";

const group = "recoverable-live", workload = workloadFor("native-feed");
const settings = settingsFor(group, "normal", "native-feed");
const page = await readFile(new URL("./apps/aspnet/wwwroot/index.html", import.meta.url), "utf8");

// Serve ASP.NET's checked-in client and its bounded normal correctness journey.
// The stub implements none of the recovery journeys.
async function fixture(t, app) {
  const client = await readFile(new URL("./apps/aspnet/wwwroot/client.js", import.meta.url));
  let stream, last;
  const resources = () => {
    const attached = Number(!!stream);
    return { subscriptions: attached, connections: attached, pendingTasks: attached, queueEvents: 0, queuePeak: 0,
      historyEvents: Math.min(last?.seq ?? 0, settings.historyLimit), historyPeak: Math.min(last?.seq ?? 0, settings.historyLimit),
      queueLimit: settings.queueLimit, historyLimit: settings.historyLimit };
  };
  const send = (kind, data) => stream?.write(`event: ${kind}\ndata: ${JSON.stringify(data)}\n\n`);
  const server = createServer(async (req, res) => {
    const body = async () => JSON.parse(Buffer.concat(await Array.fromAsync(req)));
    const json = (value, status = 200) => res.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(value));
    try {
      if (req.url === "/") return res.writeHead(200, { "Content-Type": "text/html" }).end(page);
      if (req.url === "/client.js") return res.writeHead(200, { "Content-Type": "text/javascript" }).end(client);
      if (req.url === "/parity/configure") {
        assert.deepEqual((await body()).initial, workload.initial);
        assert.equal(stream, undefined);
        last = undefined;
        return json({ configured: true, framework: app });
      }
      if (req.url === "/parity/resources") return json(resources());
      if (req.url === "/parity/snapshot") {
        assert.ok(stream && !last);
        return json({ through: 0, rows: workload.initial, work: { reads: 1, rows: workload.rowCount } });
      }
      if (req.url === "/parity/events?from=0") {
        assert.equal(stream, undefined);
        stream = res.writeHead(200, { "Content-Type": "text/event-stream" });
        res.on("close", () => { stream = undefined; });
        send("ready", { from: 0, status: "accepted", resources: resources() });
        return;
      }
      if (req.url === "/parity/publish") {
        const request = await body(), { event } = request;
        if (workload.events[last?.seq ?? 0] && isDeepStrictEqual(request, { event: workload.events[last?.seq ?? 0] })) {
          last = event; send("update", event);
        } else if (isDeepStrictEqual(request, { event: workload.cleanupProbe })) {
          assert.equal(stream, undefined);
        } else return json({}, 400);
        return json({ seq: event.seq, resources: resources() });
      }
      if (req.url === "/parity/control") {
        if (!isDeepStrictEqual(await body(), { action: "duplicate" })) return json({}, 501);
        assert.ok(last && stream); send("update", last); return json({});
      }
      res.writeHead(404).end();
    } catch (error) {
      res.writeHead(500).end(error.message);
    }
  });
  server.listen(0, "127.0.0.1");
  t.after(async () => { const closed = once(server, "close"); server.close(); server.closeAllConnections(); await closed; });
  await once(server, "listening");
  return "http://127.0.0.1:" + server.address().port;
}

const apps = "aspnet,corten", options = { group, requested: apps };
// A journey's saved observations, without the identity the runner adds.
const observed = (app, scenario) => {
  const { configuration, controls, capture, network, failures } = artifact(app, scenario);
  return { configuration, controls, capture, network, failures };
};
const stubBrowser = { async launch() { return { async close() {}, isConnected: () => true }; } };
async function runnerFixture(t) {
  const scratch = await mkdtemp(join(tmpdir(), "live-browser-lifetime-")), out = join(scratch, "results");
  t.after(async () => {
    const rel = relative(resolve(tmpdir()), resolve(scratch)); assert.ok(rel && rel !== ".." && !rel.startsWith(`..${sep}`));
    await rm(scratch, { recursive: true, force: true });
  });
  const images = new Map(), containers = new Map(), history = [];
  for (const [i, app] of apps.split(",").entries()) {
    const index = String(i + 1), id = index.repeat(64), image = `sha256:${id}`;
    images.set(nativePorts[app].image, { app, image, id, port: new URL(await fixture(t, app)).port });
  }
  const ok = (stdout = "") => ({ status: 0, signal: null, stdout });
  return { out, history, spawn(program, args) {
    assert.equal(program, "docker");
    if (args[0] === "build") {
      const entry = images.get(args[args.indexOf("-t") + 1]);
      entry.source = args.find((s) => s.startsWith("bench.live.source-sha256=")).split("=")[1]; return ok();
    }
    if (args[0] === "image" && args[1] === "inspect") {
      const { image, source } = images.get(args[2]);
      return source ? ok(JSON.stringify([{ Id: image, Config: { Labels: { "bench.live.source-sha256": source } } }])) : { status: 1 };
    }
    if (args[0] === "run") {
      const entry = [...images.values()].find((e) => e.image === args.at(-1));
      assert.equal(containers.size, 0, "previous owned container not removed");
      containers.set(entry.id, entry); history.push(`start:${entry.app}`); return ok(entry.id);
    }
    const entry = containers.get(args[0] === "rm" ? args.at(-1) : args[1]);
    assert.ok(entry, "unexpected or unowned Docker ID");
    if (args[0] === "inspect") return ok(JSON.stringify([{ Id: entry.id, Image: entry.image,
      State: { Running: true },
      Config: { Labels: { "agent.owner": "codex", "agent.task": "bench-parity-live" } },
      NetworkSettings: { Ports: { "8080/tcp": [{ HostPort: entry.port }] } },
      HostConfig: { NanoCpus: 1e9, Memory: 2 ** 30, MemorySwap: 2 ** 30 } }]));
    if (args[0] === "top") return ok("PID PPID COMMAND\n1001 1 fixture\n");
    if (args[0] === "rm") {
      assert.deepEqual(args, ["rm", "-f", "-v", entry.id]);
      history.push(`remove:${entry.app}`); containers.delete(entry.id); return ok();
    }
    assert.fail(`unexpected Docker command: ${args[0]}`);
  } };
}
const readArtifact = async (out, name) => JSON.parse(gunzipSync(await readFile(join(out, name))));

test("publish each app's journeys from fresh runner files", async (t) => {
  const { out, spawn } = await runnerFixture(t);
  assert.equal(await runLiveAdapters({ ...options, out }, { spawn, chromium: stubBrowser,
    async journey(_browser, _base, _workload, { scenario }, port) {
      if (port.directory === "aspnet" && scenario === "slow-reader") throw new Error("slow reader timed out");
      return observed(port.directory, scenario);
    } }), false, "a failed journey and unselected apps cannot pass the group");
  const scratch = dirname(out), published = join(scratch, "bench", "results");
  await mkdir(published, { recursive: true });
  await mkdir(join(scratch, "bench", "fullstack"));
  for (const path of ["results/publish.mjs", "results/README.md", "fullstack/inventory.mjs"]) {
    await copyFile(new URL("../" + path, import.meta.url), join(scratch, "bench", path));
  }
  const { commit, startedAt } = JSON.parse(await readFile(join(out, "plan.json")));
  await writeFile(join(scratch, "remote.json"), JSON.stringify({ group, commit, startedAt, size: "c-8", region: "sfo3", exitCode: 1 }));
  const { status, stderr } = spawnSync(process.execPath, [join(published, "publish.mjs"), group, scratch], { encoding: "utf8" });
  assert.equal(status, 0, stderr);
  const report = await readFile(join(published, group, "report.md"), "utf8");
  assert.match(report, /did not pass every journey/);
  assert.ok(report.includes("| corten | Pass | pass | pass | pass | pass | pass | pass |"), report);
  assert.ok(report.includes("| aspnet | Fail | pass | pass | pass | pass | pass | fail |"), report);
  assert.ok(report.includes("| phoenix | Not run | not run | not run | not run | not run | not run | not run |"), report);
});

for (const change of ["swapped journey", "omitted journey"]) {
  test(`withhold coverage on corruption before completion: ${change}`, async t => {
    const { out, spawn } = await runnerFixture(t);
    const write = fs.promises.writeFile;
    t.mock.method(fs.promises, "writeFile", async (file, bytes) => {
      if (file === join(out, "aspnet-artifacts.json")) {
        if (change === "omitted journey") {
          const manifest = JSON.parse(bytes);
          manifest.files.pop();
          bytes = JSON.stringify(manifest, null, 2);
        } else await copyFile(join(out, "aspnet-normal.json.gz"), join(out, "aspnet-disconnect.json.gz"));
      }
      return write(file, bytes);
    });
    syncBuiltinESMExports();
    t.after(() => { t.mock.restoreAll(); syncBuiltinESMExports(); });
    await assert.rejects(runLiveAdapters({ group, out, requested: "aspnet" }, { spawn, chromium: stubBrowser,
      journey: async (_browser, _base, _workload, { scenario }) => observed("aspnet", scenario) }), /Live output changed/);
    assert.ok(!existsSync(join(out, "coverage.json")));
  });
}

for (const returnedId of [true, false]) test(`timed-out launch with ${returnedId ? "an ID" : "no ID"} never starts a browser`, async t => {
  const { out, spawn, history } = await runnerFixture(t);
  let launched = false;
  const run = runLiveAdapters({ group, requested: returnedId ? "aspnet" : apps, out }, {
    spawn(program, args) {
      const result = spawn(program, args);
      if (args[0] === "run") return { ...result, stdout: returnedId ? result.stdout : "", error: new Error("launch timed out") };
      return result;
    },
    chromium: { launch() { launched = true; assert.fail("unconfirmed launch"); } },
  });
  if (returnedId) assert.equal(await run, false);
  else await assert.rejects(run, /launch timed out/);
  assert.equal(launched, false);
  assert.deepEqual(history, returnedId ? ["start:aspnet", "remove:aspnet"] : ["start:aspnet"]);
  const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(ledger.cells.find(c => c.app === "aspnet").parity, "failed");
  assert.equal(ledger.passed, false);
});

test("a journey from another instance cannot count for an app", async t => {
  const { out, spawn } = await runnerFixture(t);
  await runLiveAdapters({ group, requested: "aspnet", out }, { spawn, chromium: stubBrowser,
    async journey(_browser, _base, _input, { scenario }) {
      return { ...observed("aspnet", scenario),
        ...(scenario === "slow-reader" ? { provenance: { ...artifact().provenance, containerId: "3".repeat(64) } } : {}) };
    } });
  const failure = await readArtifact(out, "aspnet-slow-reader.json.gz");
  assert.match(failure.error, /qualification scenario provenance/);
  assert.equal(failure.summary, undefined);
  const cell = JSON.parse(await readFile(join(out, "coverage.json"))).cells.find(c => c.app === "aspnet");
  assert.equal(cell.parity, "failed");
  assert.deepEqual(cell.journeys, { ...Object.fromEntries(scenarios.map(s => [s, "passed"])), "slow-reader": "failed" });
});

test("cancellation during the final source scan keeps the completed journeys but refuses the round", async (t) => {
  const { out, spawn, history } = await runnerFixture(t);
  const stop = new AbortController();
  let finalScan = false;
  const readdir = fs.promises.readdir;
  t.mock.method(fs.promises, "readdir", async (directory, options) => {
    const entries = await readdir(directory, options);
    if (finalScan && String(directory).endsWith(join("apps", "aspnet"))) stop.abort(new Error("stopped during source scan"));
    return entries;
  });
  syncBuiltinESMExports();
  t.after(() => { t.mock.restoreAll(); syncBuiltinESMExports(); });
  await assert.rejects(runLiveAdapters({ group, requested: "aspnet", out }, {
    signal: stop.signal, spawn, chromium: { async launch() { return { async close() { history.push("close:browser"); } }; } },
    async journey(_browser, _base, _input, { scenario }) {
      finalScan = scenario === scenarios.at(-1);
      return observed("aspnet", scenario);
    },
  }), /stopped during source scan/);
  assert.deepEqual(history, ["start:aspnet", "close:browser", "remove:aspnet"]);
  const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(ledger.cancelled, true);
  assert.equal(ledger.passed, false);
  assert.equal(ledger.cells.find(c => c.app === "aspnet").parity, "passed");
});

// Each adapter now runs the full 1,044-event feed, not the 24-event smoke fixture.
test("live runner uses a fresh Chromium for the next adapter after a real disconnect", { timeout: 90000 }, async t => {
  // Existing hosted native-workload step sets this flag in the Playwright image.
  const hosted = process.env.MIXED_BROWSER_TESTS === "1";
  if (!hosted && !existsSync(new URL("../../node_modules/playwright/package.json", import.meta.url))) return t.skip("Playwright is not installed");
  const { chromium } = await import("playwright");
  if (!hosted && !existsSync(chromium.executablePath())) return t.skip("bundled Chromium is not installed");
  const { out, history, spawn } = await runnerFixture(t);
  const browsers = [], attempted = [];
  assert.equal(await runLiveAdapters({ ...options, out }, { spawn, signal: t.signal, chromium: { async launch(options) {
    assert.ok(browsers.every((b) => !b.isConnected()), "previous adapter retained its browser");
    const browser = await chromium.launch(options); browsers.push(browser); return browser;
  } }, async journey(browser, base, input, settings, port) {
    attempted.push(`${port.directory}:${settings.scenario}`);
    if (port.directory === "corten") {
      assert.ok(browser.isConnected());
      return observed("corten", settings.scenario);
    }
    const result = await browserJourney(browser, base, input, settings, port);
    await browser.close();
    return result;
  } }), false);
  assert.deepEqual(attempted, ["aspnet", "corten"].flatMap((app) => scenarios.map((scenario) => `${app}:${scenario}`)));
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet", "start:corten", "remove:corten"]);
  assert.equal(browsers.length, 2); assert.ok(browsers.every((b) => !b.isConnected()));
  const normal = await readArtifact(out, "aspnet-normal.json.gz");
  assert.equal(normal.schema, "native-live-evidence/v1"); assert.equal(normal.summary.appliedEffects, workload.eventCount);
  const failure = await readArtifact(out, "aspnet-disconnect.json.gz");
  assert.equal(failure.schema, "native-live-failure/v1");
  assert.deepEqual(failure.browserFailure, { stage: "new-context", disconnected: true });
  const { passed, cells } = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(passed, false);
  assert.deepEqual(["aspnet", "corten"].map((app) => cells.find(c => c.app === app).parity), ["failed", "passed"]);
});

test("production cancellation of the last readiness probe is not a startup failure", { timeout: 10000 }, async (t) => {
  const { out, history, spawn } = await runnerFixture(t);
  const stop = new AbortController(), reason = new Error("aborted during last readiness probe");
  let probes = 0;
  t.mock.timers.enable({ apis: ["setTimeout"] });
  t.mock.method(globalThis, "fetch", async (url, { signal }) => {
    assert.equal(new URL(url).pathname, "/parity/resources");
    setImmediate(() => t.mock.timers.tick(100)); // Release the wait after the probe.
    if (++probes < 150) return { ok: false };
    stop.abort(reason);
    signal.throwIfAborted();
  });
  await assert.rejects(runLiveAdapters({ ...options, out }, { spawn, signal: stop.signal,
    chromium: { launch: () => assert.fail("cancelled runner launched Chromium") } }), (error) => error === reason);
  assert.equal(probes, 150);
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]);
  await assert.rejects(readFile(join(out, "aspnet-failure.json")), { code: "ENOENT" });
  const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(ledger.cancelled, true); assert.equal(ledger.passed, false);
  assert.equal(ledger.cells.find(c => c.app === "aspnet").parity, "not-run");
  assert.equal(existsSync(join(out, "aspnet-artifacts.json")), false);
});

test("production cancellation during launch closes the browser and removes its owned container once", async (t) => {
  const { out, history, spawn } = await runnerFixture(t);
  const stop = new AbortController();
  let closed = 0;
  await assert.rejects(runLiveAdapters({ ...options, out }, { spawn, signal: stop.signal, chromium: { async launch() {
    stop.abort(new Error("aborted during launch"));
    return { async close() { closed++; } };
  } }, journey: () => assert.fail("cancelled runner started a scenario") }), /aborted during launch/);
  assert.equal(closed, 1);
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]);
  const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(ledger.cancelled, true); assert.equal(ledger.passed, false);
  assert.equal(ledger.cells.find(c => c.app === "aspnet").parity, "not-run");
  assert.equal(existsSync(join(out, "aspnet-artifacts.json")), false);
});

for (const stage of ["first journey", "nothing"]) test(`production cancellation after ${stage} keeps it and never retries`, async (t) => {
  const { out, history, spawn } = await runnerFixture(t);
  const stop = new AbortController(), attempts = [];
  let closed = 0;
  if (stage === "nothing") stop.abort(new Error("controlled stop"));
  await assert.rejects(runLiveAdapters({ ...options, out }, {
    spawn, signal: stop.signal, chromium: { async launch() { return { async close() { closed++; }, isConnected: () => closed === 0 }; } },
    async journey(_browser, _base, _input, { scenario }) {
      attempts.push(scenario);
      stop.abort(new Error("controlled stop"));
      return observed("aspnet", scenario);
    },
  }), /controlled stop/);
  const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
  assert.equal(ledger.cancelled, true); assert.equal(ledger.passed, false);
  if (stage === "nothing") {
    assert.deepEqual(history, []); assert.equal(closed, 0);
    assert.ok(ledger.cells.every(c => c.parity === "not-run"));
    return;
  }
  assert.deepEqual(attempts, ["normal"]);
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]); assert.equal(closed, 1);
  const [aspnet, corten] = ["aspnet", "corten"].map((app) => ledger.cells.find(c => c.app === app));
  assert.equal(aspnet.parity, "not-run"); assert.equal(corten.parity, "not-run");
  assert.deepEqual(aspnet.journeys, { normal: "passed" });
  const manifest = JSON.parse(await readFile(join(out, aspnet.artifact)));
  assert.deepEqual(manifest.files.map(f => f.file), ["aspnet-normal.json.gz"]);
  assert.equal((await readArtifact(out, "aspnet-normal.json.gz")).schema, "native-live-evidence/v1");
});
