import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { once } from "node:events";
import fs, { closeSync, existsSync, lstatSync, mkdtempDisposableSync, openSync, readFileSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { gunzipSync, gzipSync } from "node:zlib";
import { fanoutJourney, waitForFanoutDrain } from "./fanout.mjs";
import { portFor, settingsFor, workloadFor } from "./native.mjs";
import { browserJourney, liveRuntimeBinding, liveRuntimeSources, runLiveAdapters } from "./parity.mjs";
import { verifyRound } from "./verify.mjs";
import { browserDockerGateChildFd, browserDockerGateEnv, browserDockerGateIdentity } from "../workloads/isolated/host-lifetime.mjs";
import { liveActorCpus } from "../workloads/isolated/native-roles.mjs";

const group = "live-delivery", workload = workloadFor();
const settings = settingsFor(group, "normal");
const pages = {
  express: '<title>Express fixture</title><table><tbody id="rows"></tbody></table><output id="effects">0</output><script src="/client.js"></script>',
  aspnet: await readFile(new URL("./apps/aspnet/wwwroot/index.html", import.meta.url), "utf8"),
};

// Serve the checked-in clients and their bounded normal correctness journey.
// The stub implements neither slow-reader recovery nor timing.
async function fixture(t, app) {
  const client = await readFile(new URL(`./apps/${app}/${app === "aspnet" ? "wwwroot/" : ""}client.js`, import.meta.url));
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
      if (req.url === "/") return res.writeHead(200, { "Content-Type": "text/html" }).end(pages[app]);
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

const apps = "aspnet,express", options = { group, requested: apps, profile: "bounded" };
async function runnerFixture(t, measured) {
  const scratch = await mkdtemp(join(tmpdir(), "live-browser-lifetime-")), out = join(scratch, "evidence");
  t.after(async () => {
    const rel = relative(resolve(tmpdir()), resolve(scratch)); assert.ok(rel && rel !== ".." && !rel.startsWith(`..${sep}`));
    await rm(scratch, { recursive: true, force: true });
  });
  const images = new Map(), containers = new Map(), history = [];
  for (const [i, app] of apps.split(",").entries()) {
    const index = String(i + 1), id = index.repeat(64), image = `sha256:${id}`;
    const native = measured?.app === app ? measured : undefined;
    images.set(portFor(app).image, native ? { app, id: native.provenance.containerId, image: native.provenance.imageId,
      port: new URL(native.host.base).port, top: native.provenance.processInventory }
      : { app, image, id, port: new URL(await fixture(t, app)).port });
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
    if (args[0] === "top") return ok(entry.top ?? "PID PPID COMMAND\n1001 1 fixture\n");
    if (args[0] === "rm") {
      assert.deepEqual(args, ["rm", "-f", "-v", entry.id]);
      history.push(`remove:${entry.app}`); containers.delete(entry.id); return ok();
    }
    assert.fail(`unexpected Docker command: ${args[0]}`);
  } };
}
const readArtifact = async (out, name) => JSON.parse(gunzipSync(await readFile(join(out, name))));
const savedExpress = async (name) => JSON.parse(gunzipSync(await readFile(new URL(
  `./evidence/review-v3-express/express-${name}.json.gz`, import.meta.url))));

for (const cancel of [false, true]) test(cancel ? "cancellation during the final Live source scan skips the runtime command"
  : "standalone runtime observations follow Live journeys and fanout before owned teardown", async (t) => {
  const { app, provenance, host } = await savedExpress("fanout-1");
  const { out, spawn, history } = await runnerFixture(t, { app, provenance, host });
  t.mock.method(globalThis, "fetch", async () => Response.json({ connections: 0, subscriptions: 0 }));
  const stop = new AbortController();
  let finalScan = false;
  if (cancel) {
    const readdir = fs.promises.readdir;
    t.mock.method(fs.promises, "readdir", async (directory, options) => {
      const entries = await readdir(directory, options);
      if (finalScan && String(directory).endsWith(join("apps", "express"))) {
        stop.abort(new Error("stopped during source scan"));
      }
      return entries;
    });
    syncBuiltinESMExports();
    t.after(() => { t.mock.restoreAll(); syncBuiltinESMExports(); });
  }
  const browser = { isConnected: () => true, async close() { history.push("close:browser"); } };
  const run = runLiveAdapters({ ...options, requested: "express", out, measure: true, runtimeObservations: true }, {
    signal: stop.signal,
    chromium: { async launch() { return browser; } },
    spawn(program, args, invocation) {
      if (program !== process.execPath) return spawn(program, args);
      const { imageId, containerId } = provenance;
      assert.deepEqual(args.slice(0, -1), ["--input-type=module", "-", "express", imageId, containerId]);
      assert.equal(invocation.timeout, 25_000); assert.equal(invocation.maxBuffer, 8192);
      assert.equal(invocation.env.NODE_DISABLE_COMPILE_CACHE, "1");
      assert.equal(Object.keys(invocation.env).some((key) => key.toUpperCase() === "NODE_OPTIONS"), false);
      assert.equal(JSON.parse(args.at(-1))[liveRuntimeSources[0]], createHash("sha256").update(invocation.input).digest("hex"));
      history.push("version:express");
      return { status: 0, signal: null, stdout: JSON.stringify({ imageId, containerId,
        observation: { status: "observed", imageId, engine: "node", version: "24.22.2" } }) };
    },
    async journey(_browser, _base, _input, { scenario }) {
      const { app, group, scenario: _name, provenance, workload, settings, schema, profile, ...observed } = await savedExpress(scenario);
      history.push(`journey:${scenario}`);
      return observed;
    },
    async fanout(_browser, _base, _settings, clients) {
      history.push(`fanout:${clients}`);
      finalScan = cancel && clients === 4;
      throw new Error("synthetic measured cell failure");
    },
  });
  if (cancel) await assert.rejects(run, /stopped during source scan/);
  else await run;
  const plan = JSON.parse(await readFile(join(out, "plan.json"), "utf8"));
  for (const path of liveRuntimeSources) {
    const bytes = await readFile(new URL(`../../${path}`, import.meta.url));
    assert.equal(plan.runtimeObservationSources[path], createHash("sha256").update(bytes).digest("hex"));
  }
  assert.deepEqual(history, ["start:express", ...plan.scenarios.map((s) => `journey:${s}`),
    ...plan.measurement.clients.map((n) => `fanout:${n}`),
    ...(cancel ? [] : ["version:express"]), "close:browser", "remove:express"]);
  const { imageId, containerId } = provenance;
  assert.deepEqual((await verifyRound(out)).runtimeObservations, { express: { imageId, containerId,
    observation: cancel ? { status: "unavailable", reason: "capture-not-completed" }
      : { status: "observed", imageId, engine: "node", version: "24.22.2" } } });
  if (cancel) return;

  const file = join(out, "runtime-observations.json"), planFile = join(out, "plan.json");
  const receipt = JSON.parse(await readFile(file));
  for (const change of [
    (bad) => { bad.round = "other"; },
    (bad) => { bad.commit = "f".repeat(40); },
    (bad) => { bad.sources[liveRuntimeSources[1]] = "b".repeat(64); },
    (bad) => { delete bad.sources[liveRuntimeSources[2]]; },
    (bad) => { delete bad.apps.express; },
    (bad) => { bad.apps.rails = bad.apps.express; },
    (bad) => { bad.apps.express.containerId = "f".repeat(64); },
    (bad) => { bad.apps.express.imageId = bad.apps.express.observation.imageId = `sha256:${"f".repeat(64)}`; },
    (bad) => { bad.apps.express.observation.stdout = "must not be kept"; },
    (bad) => { bad.apps.express.observation = { status: "unavailable", reason: "capture-not-completed" }; },
  ]) {
    const bad = structuredClone(receipt); change(bad);
    await writeFile(file, JSON.stringify(bad));
    await assert.rejects(verifyRound(out), /Live runtime observation/);
  }
  await rm(file);
  await assert.rejects(verifyRound(out), /missing Live runtime observations/);

  // Matching replacements in both documents still have to agree with the saved journeys.
  const substituted = { ...receipt, sources: { ...receipt.sources, [liveRuntimeSources[1]]: "b".repeat(64) } };
  await writeFile(file, JSON.stringify(substituted));
  const rebound = { ...plan, runtimeObservationSources: substituted.sources };
  await writeFile(planFile, JSON.stringify(rebound));
  await assert.rejects(verifyRound(out), /Live runtime observation plan binding differs/);
  rebound.code.runtimeObservations = liveRuntimeBinding(rebound);
  await writeFile(planFile, JSON.stringify(rebound));
  await assert.rejects(verifyRound(out), /native scenario code differs from the plan/);
});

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
    const result = await browserJourney(browser, base, input, settings, port);
    if (port.directory === "aspnet" && settings.scenario === "normal") await browser.close();
    return result;
  } }), false);
  assert.deepEqual(attempted, ["aspnet:normal", "aspnet:slow-reader", "express:normal", "express:slow-reader"]);
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet", "start:express", "remove:express"]);
  assert.equal(browsers.length, 2); assert.ok(browsers.every((b) => !b.isConnected()));
  for (const app of apps.split(",")) {
    const a = await readArtifact(out, `${app}-normal.json.gz`);
    assert.equal(a.schema, "native-live-evidence/v1"); assert.equal(a.summary.appliedEffects, workload.eventCount);
  }
  const failure = await readArtifact(out, "aspnet-slow-reader.json.gz");
  assert.equal(failure.schema, "native-live-failure/v1");
  assert.deepEqual(failure.browserFailure, { stage: "new-context", disconnected: true });
  const replay = await verifyRound(out);
  assert.equal(replay.readyForLoad, false);
  assert.equal(replay.inspected.length, 4); assert.deepEqual(replay.unqualified, []);
});

test("native fanout drain aborts a stalled fetch at its deadline without retrying", async (t) => {
  let calls = 0, aborted = false;
  t.mock.method(globalThis, "fetch", async (_url, { signal }) => {
    calls++;
    return new Promise((_, reject) => {
      const watchdog = setTimeout(() => reject(new Error("probe did not abort")), 1500);
      signal.addEventListener("abort", () => {
        aborted = true; clearTimeout(watchdog); reject(signal.reason);
      }, { once: true });
    });
  });
  const run = new AbortController();
  assert.equal(await waitForFanoutDrain("http://127.0.0.1:1", 100, run.signal), "timeout");
  assert.equal(calls, 1);
  assert.equal(aborted, true);
  assert.equal(run.signal.aborted, false);
});

for (const mode of ["drained", "close-reject", "shared-budget", "timeout", "late-zero", "fetch", "body-fetch", "malformed",
  "invalid-json", "unavailable", "redirect"]) {
  test(`failed native fanout teardown: ${mode}`, async (t) => {
    const { app, group, provenance, qualification, schema, profile, ...measured } = await savedExpress("fanout-1");
    const { out, history, spawn } = await runnerFixture(t, { app, provenance, host: measured.host });
    const events = [], attached = { connections: 2, subscriptions: 2, pendingTasks: 2, queueEvents: 0,
      queuePeak: 0, historyEvents: 0, historyPeak: 0, queueLimit: settings.queueLimit, historyLimit: settings.historyLimit };
    let current, active = false, closed = 0, polls = 0, offset = 0;
    let contextId = 0, closing = 0, teardownNow;
    const sibling = Promise.withResolvers();
    const now = performance.now.bind(performance);
    t.mock.method(performance, "now", () => teardownNow ?? now() + offset);
    t.mock.method(globalThis, "fetch", async (target, options) => {
      const path = new URL(target).pathname;
      if (path === "/parity/configure") {
        events.push(`configure:${current}:${active ? 400 : 200}`);
        return Response.json({}, { status: active ? 400 : 200 });
      }
      assert.equal(path, "/parity/resources");
      if (!current) return Response.json({}); // Startup.
      if (mode === "close-reject" && closing) {
        events.push("drain:premature");
        active = false;
        sibling.resolve();
        return Response.json({ connections: 0, subscriptions: 0 });
      }
      if (closed !== 2) {
        events.push(`attach:${current}`);
        return Response.json(attached);
      }
      events.push(`drain:${++polls}`);
      assert.equal(options.redirect, "manual");
      if (mode === "fetch") throw new Error("unsaved fixture fetch details");
      if (mode === "body-fetch") return new Response(new ReadableStream({
        start(controller) { controller.error(new TypeError("unsaved fixture body details")); },
      }));
      if (mode === "malformed") return Response.json({ connections: 0, subscriptions: "0" });
      if (mode === "invalid-json") return new Response('{"connections":0,"subscriptions":');
      if (mode === "unavailable") return Response.json({}, { status: 503 });
      if (mode === "redirect") return Response.redirect("http://127.0.0.1:1/not-resources");
      if (mode === "timeout" || mode === "late-zero") offset = settings.maxCleanupMs + 1;
      if (mode === "shared-budget") teardownNow += 1001;
      if (mode === "late-zero" || mode === "shared-budget" || (mode === "drained" && polls === 3)) {
        active = false;
        return Response.json({ connections: 0, subscriptions: 0 });
      }
      if (mode === "drained") return Response.json({ connections: polls === 1 ? 0 : 1, subscriptions: polls === 1 ? 1 : 0 });
      return Response.json(attached);
    });
    let launched = true;
    const browser = { isConnected: () => launched, async close() { launched = false; }, async newContext() {
      const id = ++contextId, page = new EventEmitter();
      Object.assign(page, { setDefaultTimeout() {}, async content() { return ""; }, async waitForFunction() {},
        async goto() { if (current === 4) throw new Error("fixture ended final cell"); },
        async evaluate(_fn, arg) {
          if (arg?.seq) {
            if (mode === "shared-budget") teardownNow = now();
            if (mode !== "close-reject") throw new Error("fixture publisher failed");
            assert.equal(arg.seq, 1);
            offset = 650; // Next offered event is refused at the real lag gate.
          }
          if (arg?.queueLimit) active = true;
          return [];
        } });
      return { async newPage() { return page; }, async close() {
        if (current === 2 && mode === "close-reject") {
          closing++;
          events.push(`close:${id}`);
          if (id === 1) throw new Error("unsaved context close details");
          await sibling.promise;
          events.push("sibling:closed");
          return;
        }
        if (current === 2 && ++closed === 2) {
          if (mode === "shared-budget") teardownNow += settings.maxCleanupMs - 1000;
          events.push("closed:2");
        }
      }, async newCDPSession() {
        return { on() {}, async send() { return { targetInfo: { targetId: "fixture", browserContextId: "fixture" } }; } };
      } };
    } };
    const run = runLiveAdapters({ ...options, requested: "express", out, measure: true }, {
      spawn, chromium: { async launch() { return browser; } },
      async journey(_browser, _base, _input, { scenario }) {
        const { app, group, scenario: _name, provenance, workload, settings, schema, profile, ...observed } = await savedExpress(scenario);
        return observed;
      },
      fanout(browser, base, settings, clients, port, _kernel, renderer, teardown) {
        current = clients; events.push(`attempt:${clients}`);
        if (clients === 1) return measured;
        return fanoutJourney(browser, base, settings, clients, port, () => ({ receipt: { startedAt: now() } }), renderer, teardown);
      },
    });
    if (mode === "close-reject") {
      // The second close remains pending after the first rejects. Allow it to
      // finish only if the probe was wrongly called, or on test teardown.
      t.after(() => sibling.resolve());
    }
    if (mode === "drained") assert.equal(await run, false);
    else await assert.rejects(run, /native fanout teardown refused/);
    assert.deepEqual(history, ["start:express", "remove:express"]);
    assert.equal(launched, false);
    assert.deepEqual(events, ["attempt:1", "attempt:2", "configure:2:200", "attach:2",
      ...(mode === "close-reject" ? ["close:1", "close:2"] : ["closed:2", "drain:1"]),
      ...(mode === "drained" ? ["drain:2", "drain:3", "attempt:4", "configure:4:200"] : [])]);
    assert.equal((await readArtifact(out, "express-fanout-1.json.gz")).schema, "native-live-fanout/v3");
    const failed = await readArtifact(out, "express-fanout-2.json.gz");
    assert.equal(failed.error, mode === "close-reject" ? "native publisher behind offered rate" : "fixture publisher failed");
    assert.equal(failed.schema, "native-live-fanout-failure/v1");
    assert.ok(!Object.hasOwn(failed, "summary"));
    const replay = await verifyRound(out);
    assert.equal(replay.readyForLoad, false);
    assert.deepEqual(replay.passed, ["express"]);
    assert.deepEqual(replay.measured, []);
    assert.deepEqual(replay.unqualified, []);
    if (mode === "close-reject") {
      assert.equal(failed.publisherLag.sequence, 2);
      assert.ok(failed.publisherLag.lagMs > 500);
      assert.equal(failed.browsers.length, 2);
      assert.doesNotMatch(JSON.stringify(failed), /unsaved context close details/);
    }
    if (mode === "drained") {
      assert.equal(failed.teardownFailure, undefined);
      assert.equal((await readArtifact(out, "express-fanout-4.json.gz")).error, "fixture ended final cell");
    } else {
      assert.equal(failed.teardownFailure, { "close-reject": "context-close", "shared-budget": "timeout", "late-zero": "timeout", "body-fetch": "fetch",
        "invalid-json": "malformed", redirect: "unavailable" }[mode] ?? mode);
      assert.equal(replay.cancelled, true);
      assert.deepEqual(replay.notAttempted.express, { scenarios: [], clients: [4] });
      assert.equal(existsSync(join(out, "express-fanout-4.json.gz")), false);
    }
  });
}

for (const [name, clients, cancelled, refusal] of [
  ["later retained cell", 2, true, /fanout evidence follows teardown refusal/],
  ["uncancelled terminal cell", 4, false, /fanout teardown refusal requires cancellation/],
]) test(`saved fanout teardown refuses ${name}`, async (t) => {
  const { app, provenance, host } = await savedExpress("fanout-1");
  const { out, spawn } = await runnerFixture(t, { app, provenance, host });
  t.mock.method(globalThis, "fetch", async () => Response.json({ connections: 0, subscriptions: 0 }));
  const browser = { isConnected: () => true, async close() {} };
  await runLiveAdapters({ ...options, requested: "express", out, measure: true }, {
    spawn, chromium: { async launch() { return browser; } },
    async journey(_browser, _base, _input, { scenario }) {
      const { app, group, scenario: _name, provenance, workload, settings, schema, profile, ...observed } = await savedExpress(scenario);
      return observed;
    },
    async fanout() { throw new Error("fixture publisher failed"); },
  });
  assert.equal((await verifyRound(out)).readyForLoad, false);
  const manifestPath = join(out, "express-measurements.json"), coveragePath = join(out, "coverage.json");
  const manifest = JSON.parse(await readFile(manifestPath)), ledger = JSON.parse(await readFile(coveragePath));
  const file = manifest.files.find(({ file }) => file === `express-fanout-${clients}.json.gz`);
  const artifact = await readArtifact(out, file.file);
  const bytes = gzipSync(JSON.stringify({ ...artifact, teardownFailure: "context-close" }));
  await writeFile(join(out, file.file), bytes);
  file.sha256 = createHash("sha256").update(bytes).digest("hex");
  if (cancelled) ledger.cancelled = true;
  await writeFile(manifestPath, JSON.stringify(manifest));
  await writeFile(coveragePath, JSON.stringify(ledger));
  await assert.rejects(verifyRound(out), refusal);
  if (!cancelled) {
    await writeFile(coveragePath, JSON.stringify({ ...ledger, cancelled: true }));
    const stopped = await verifyRound(out);
    assert.equal(stopped.cancelled, true);
    assert.equal(stopped.readyForLoad, false);
    assert.deepEqual(stopped.measured, []);
  }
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
  const replay = await verifyRound(out);
  assert.equal(replay.cancelled, true); assert.equal(replay.readyForLoad, false);
  assert.deepEqual(replay.notAttempted.aspnet, { scenarios: ["normal", "slow-reader"], clients: [] });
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
  const replay = await verifyRound(out);
  assert.equal(replay.cancelled, true); assert.equal(replay.readyForLoad, false);
  assert.deepEqual(replay.notAttempted.aspnet, { scenarios: ["normal", "slow-reader"], clients: [] });
});

const gatedRemovalTest = "isolated Live adapter holds the inherited gate during exact owned removal";
test(gatedRemovalTest, { skip: process.platform !== "linux", timeout: 65000 }, async (t) => {
  const child = "CORTEN_LIVE_GATE_TEST_CHILD";
  if (process.env[child] !== "1") {
    const scratch = mkdtempDisposableSync(join(tmpdir(), "live-docker-gate-"));
    t.after(() => scratch.remove());
    const anchor = join(scratch.path, "command.log");
    await writeFile(anchor, "", { flag: "wx", mode: 0o600 });
    const fd = openSync(anchor, "r");
    try {
      // Keep fd 4 in the test process itself, not a test-runner grandchild.
      const stdio = ["ignore", "pipe", "pipe", "ignore"];
      stdio[browserDockerGateChildFd] = fd;
      const env = { ...process.env, TMPDIR: scratch.path, [child]: "1", [browserDockerGateEnv]: browserDockerGateIdentity(fd) };
      delete env.NODE_TEST_CONTEXT;
      delete env.NODE_TEST_WORKER_ID;
      const result = spawnSync(process.execPath, ["--test", "--test-isolation=none", "--test-name-pattern",
        "^" + gatedRemovalTest + "$", fileURLToPath(import.meta.url)], {
        env, stdio, encoding: "utf8", timeout: 60000, killSignal: "SIGKILL",
      });
      assert.ifError(result.error);
      assert.equal(result.status, 0, result.stdout + result.stderr);
    } finally { closeSync(fd); }
    return;
  }

  const { out, history, spawn } = await runnerFixture(t);
  const id = "1".repeat(64), pid = 4242;
  const commandScope = "/system.slice/corten-bench-groups-r1-1234567890abcdef.service/native-0-0123456789abcdef";
  const appScope = "/system.slice/docker-" + id + ".scope";
  const cpusets = new Map([[commandScope, liveActorCpus.browser], [appScope, liveActorCpus.application]]);
  const read = readFileSync, stat = lstatSync;
  t.mock.method(fs, "readFileSync", (path, ...args) => {
    if (path === "/proc/self/cgroup") return "0::" + commandScope + "\n";
    if (path === "/proc/" + pid + "/cgroup") return "0::" + appScope + "\n";
    for (const [scope, cpus] of cpusets) if (path === "/sys/fs/cgroup" + scope + "/cpuset.cpus.effective") return cpus + "\n";
    return read(path, ...args);
  });
  t.mock.method(fs, "lstatSync", (path, ...args) => [...cpusets.keys()].some((scope) => path === "/sys/fs/cgroup" + scope)
    ? stat(dirname(out)) : stat(path, ...args));
  syncBuiltinESMExports();
  t.after(() => { t.mock.restoreAll(); syncBuiltinESMExports(); });

  const probe = () => {
    // Open independently; a dup of fd 4 would share its open file description.
    const peer = openSync("/proc/self/fd/" + browserDockerGateChildFd, "r");
    try {
      const result = spawnSync("/usr/bin/flock", ["-s", "-n", "-E", "75", "0"],
        { stdio: [peer, "ignore", "ignore"], timeout: 2000, killSignal: "SIGKILL" });
      assert.ifError(result.error);
      assert.equal(result.signal, null);
      return result.status;
    } finally { closeSync(peer); }
  };
  assert.equal(probe(), 0, "peer must be able to acquire the gate before the adapter runs");
  const stop = new AbortController(), reason = new Error("cancel at browser launch");
  await assert.rejects(runLiveAdapters({ group, out, requested: "aspnet", profile: "native-feed", isolated: true, measure: true }, {
    signal: stop.signal, chromium: { async launch() { stop.abort(reason); return { async close() {} }; } },
    journey: () => assert.fail("cancelled runner started a scenario"),
    spawn(program, args) {
      if (args[0] === "rm") {
        assert.deepEqual(args, ["rm", "-f", "-v", id]);
        assert.equal(probe(), 75, "peer acquired a shared lock during exact owned removal");
      }
      const result = spawn(program, args);
      if (args[0] === "inspect") {
        const [info] = JSON.parse(result.stdout);
        info.HostConfig.CpusetCpus = liveActorCpus.application;
        info.State = { Status: "running", Running: true, Pid: pid };
        result.stdout = JSON.stringify([info]);
      }
      return { ...result, signal: null };
    },
  }), (error) => error === reason);
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]);
  assert.equal(probe(), 0, "peer must be able to acquire the gate after the adapter settles");
});

for (const [stage, runtimeObservations] of [
  ["scenario", false], ["fanout", false], ["fanout-lag", false],
  ["scenario", true], ["fanout", true], ["fanout-final-teardown", true], ["empty", true],
]) test(runtimeObservations ? `Live runtime replay refuses observations after cancellation at ${stage}`
  : `production cancellation retains completed ${stage} prefix and never retries`, async (t) => {
  const { out, history, spawn } = await runnerFixture(t);
  const stop = new AbortController(), attempts = [];
  const publisherLag = { sequence: 2, lagMs: 500.25, previousSendMs: 500.25 };
  let closed = 0;
  if (stage === "empty") stop.abort(new Error("controlled stop"));
  if (stage === "fanout-final-teardown") {
    t.mock.method(globalThis, "fetch", async () => Response.json({ connections: 0, subscriptions: 0 }));
  }
  await assert.rejects(runLiveAdapters({ ...options, out, measure: stage.startsWith("fanout"), runtimeObservations }, {
    spawn, signal: stop.signal, chromium: { async launch() { return { async close() { closed++; }, isConnected: () => closed === 0 }; } },
    async journey(_browser, _base, _input, settings, port) {
      assert.equal(port.directory, "aspnet");
      attempts.push(settings.scenario);
      const bytes = await readFile(new URL(`./evidence/native-delivery/aspnet-${settings.scenario}.json.gz`, import.meta.url));
      const { schema, profile, app, group, scenario, provenance, workload, settings: savedSettings, ...observed } = JSON.parse(gunzipSync(bytes));
      if (stage === "scenario") stop.abort(new Error("controlled stop"));
      return observed;
    },
    fanout(_browser, _base, _settings, clients, _port, _kernel, _renderer, teardown) {
      attempts.push(clients);
      if (stage === "fanout-final-teardown") {
        if (clients === 4) teardown.failure = "context-close";
        throw new Error("synthetic fanout failure");
      }
      stop.abort(new Error("controlled stop"));
      if (stage === "fanout-lag") throw Object.assign(new Error("native publisher behind offered rate"), { evidence: { publisherLag } });
      throw new Error("synthetic in-flight fanout failed");
    },
  }), stage === "fanout-final-teardown" ? /native fanout teardown refused/ : /controlled stop/);
  const replay = await verifyRound(out);
  assert.equal(replay.cancelled, true); assert.equal(replay.readyForLoad, false);
  if (runtimeObservations) {
    const file = join(out, "runtime-observations.json"), receipt = JSON.parse(await readFile(file));
    const { provenance: { imageId, containerId } } = await readArtifact(
      stage === "empty" ? fileURLToPath(new URL("./evidence/native-delivery/", import.meta.url)) : out, "aspnet-normal.json.gz");
    const invented = { imageId, containerId, observation: { status: "observed", imageId, engine: "dotnet",
      netCoreInstalled: "99.88.77", aspNetCoreInstalled: "99.88.77" } };
    if (stage === "empty") {
      assert.deepEqual(history, []); assert.equal(closed, 0);
      assert.deepEqual(replay.runtimeObservations, {});
      const planFile = join(out, "plan.json"), plan = JSON.parse(await readFile(planFile));
      receipt.sources[liveRuntimeSources[1]] = "b".repeat(64);
      plan.runtimeObservationSources = receipt.sources;
      plan.code.runtimeObservations = liveRuntimeBinding(plan);
      await writeFile(planFile, JSON.stringify(plan));
      await writeFile(file, JSON.stringify(receipt));
      assert.deepEqual((await verifyRound(out)).runtimeObservations, {});
    } else assert.deepEqual(replay.runtimeObservations, { aspnet: { imageId, containerId,
      observation: { status: "unavailable", reason: "capture-not-completed" } } });
    receipt.apps.aspnet = invented;
    await writeFile(file, JSON.stringify(receipt));
    await assert.rejects(verifyRound(out), /Live runtime observation (round or inventory differs|differs from the retained work)/);
    if (stage === "empty") return;
    if (stage === "fanout-final-teardown") {
      assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]); assert.equal(closed, 1);
      assert.deepEqual(attempts, ["normal", "slow-reader", 1, 2, 4]);
      assert.equal((await readArtifact(out, "aspnet-fanout-4.json.gz")).teardownFailure, "context-close");
      assert.equal(replay.inspected.length, 5);
      assert.equal(replay.notAttempted.aspnet, undefined);
      return;
    }
  }
  assert.deepEqual(history, ["start:aspnet", "remove:aspnet"]); assert.equal(closed, 1);
  assert.deepEqual(attempts, stage === "scenario" ? ["normal"] : ["normal", "slow-reader", 1]);
  assert.deepEqual(replay.unqualified, []);
  assert.deepEqual(replay.notAttempted.express, { scenarios: ["normal", "slow-reader"], clients: [] });
  assert.equal((await readArtifact(out, "aspnet-normal.json.gz")).schema, "native-live-evidence/v1");
  if (stage === "scenario") {
    assert.deepEqual(replay.inspected, ["aspnet-normal.json.gz"]);
    assert.deepEqual(replay.notAttempted.aspnet, { scenarios: ["slow-reader"], clients: [] });
  } else {
    const failed = await readArtifact(out, "aspnet-fanout-1.json.gz");
    assert.equal(failed.schema, "native-live-fanout-failure/v1");
    assert.ok(!Object.hasOwn(failed, "summary"));
    assert.deepEqual(replay.measured, []);
    if (stage === "fanout-lag") {
      assert.equal(failed.error, "native publisher behind offered rate");
      assert.deepEqual(failed.publisherLag, publisherLag);
    } else assert.ok(!Object.hasOwn(failed, "publisherLag"));
    assert.deepEqual(replay.notAttempted.aspnet, { scenarios: [], clients: [2, 4] });
    assert.equal(replay.inspected.length, 3);
  }
});
