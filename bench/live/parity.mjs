import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, writeFile } from "node:fs/promises";
import { hostname, platform, release, arch, cpus } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { gzipSync } from "node:zlib";
import { liveCaptureSchema, liveContracts, validateLiveCapture } from "../workloads/live.mjs";
import { contractSha256, selectedApps } from "../workloads/registry.mjs";
import { coverage } from "../workloads/evidence.mjs";
import { inventory, nativePorts, scenarios, settingsFor, workloadFor } from "./native.mjs";
import { wireEvents, wireSnapshots, wireResumes, verifyWireCapture } from "./wire.mjs";
import { captureHttp, captureHtml } from "./native-http.mjs";
import { negativeRequests, verifyIdentity, verifyScenario } from "./admission.mjs";
import { inspectFormat, kernelCommand } from "./measurement.mjs";
import { verifyResources } from "./resources.mjs";
import { fanoutJourney, fanoutProfile, kernelObservation, verifyFanout, waitForFanoutDrain } from "./fanout.mjs";

const here = dirname(fileURLToPath(import.meta.url)), root = resolve(here, "../..");
const nativeInstanceFormat = '{"Id":{{json .Id}},"Image":{{json .Image}},"NetworkSettings":{"Ports":{{json .NetworkSettings.Ports}}}}';
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const taskLabel = "bench-parity-live";
export function inspectOwnedLiveContainer(docker, id) {
  assert.match(id, /^[a-f0-9]{64}$/, "native live application ID required");
  const [info, ...extra] = JSON.parse(docker(["inspect", id]));
  assert.ok(info && extra.length === 0);
  assert.equal(info.Id, id, "native live application changed");
  assert.equal(info.Config.Labels["agent.owner"], "codex");
  assert.equal(info.Config.Labels["agent.task"], taskLabel);
  return info;
}
export function removeOwnedLiveContainer(docker, id) {
  inspectOwnedLiveContainer(docker, id);
  docker(["rm", "-f", "-v", id]);
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function command(program, args, options = {}, spawn = spawnSync) {
  const result = spawn(program, args, { cwd: root, encoding: "utf8", timeout: 180000, maxBuffer: 16 * 1024 * 1024, ...options });
  // A sync timeout may still report exit zero if a descendant held a pipe.
  if (result.status !== 0 || result.error || result.signal != null) {
    const error = new Error(`${program} ${args.join(" ")}: ${result.error?.message ?? `exit ${result.status}`}\n${result.stderr?.slice(-12000) ?? ""}`);
    error.receipt = { program, args, status: result.status, signal: result.signal, error: result.error?.message,
      stdout: result.stdout, stderr: result.stderr };
    throw error;
  }
  return result.stdout.trim();
}
async function sources(directory, prefix = "") {
  const result = {};
  for (const e of (await readdir(directory, { withFileTypes: true })).sort((a, b) => a.name.localeCompare(b.name))) {
    if (["node_modules", "bin", "obj", "target"].includes(e.name)) continue;
    if (prefix === "test/" && ["receipts", "receipts-final"].includes(e.name)) continue;
    const name = prefix + e.name;
    if (e.isDirectory()) Object.assign(result, await sources(join(directory, e.name), name + "/"));
    else if (e.isFile()) result[name] = hash(await readFile(join(directory, e.name)));
  }
  return result;
}

export function select(group, requested) {
  assert.ok(Object.hasOwn(liveContracts, group), "unknown live group");
  const all = selectedApps(group), apps = requested === undefined ? all : requested.split(",");
  assert.ok(apps.length && new Set(apps).size === apps.length && apps.every((a) => all.includes(a)), "invalid, duplicate or unselected app");
  return apps;
}

export async function openAdapterBrowser(chromium, signal) {
  signal.throwIfAborted();
  const browser = await chromium.launch({ headless: true, handleSIGINT: false, handleSIGTERM: false, handleSIGHUP: false });
  let closing;
  const close = () => closing ??= browser.close();
  const cancel = () => { close().catch(() => {}); };
  signal.addEventListener("abort", cancel, { once: true });
  if (signal.aborted) cancel();
  return { browser, async close() {
    signal.removeEventListener("abort", cancel);
    await close();
  } };
}

export async function browserJourney(browser, base, workload, settings, port = {}) {
  let context, deadline, page, failure;
  let configuration;
  const controls = [];
  const network = [], failures = [], observations = [];
  try {
    context = await browser.newContext();
    deadline = setTimeout(() => { context.close().catch(() => {}); }, workload.eventCount > 24 ? 180000 : 45000);
    page = await context.newPage();
    page.setDefaultTimeout(15000);
    const cdp = await context.newCDPSession(page);
    await cdp.send("Network.enable");
    await cdp.send("Performance.enable");
    cdp.on("Network.eventSourceMessageReceived", (e) => network.push({ kind: "native-sse", ...e }));
    cdp.on("Network.webSocketFrameReceived", (e) => network.push({ kind: "native-websocket-received", ...e }));
    cdp.on("Network.webSocketFrameSent", (e) => network.push({ kind: "native-websocket-sent", ...e }));
    cdp.on("Network.webSocketCreated", (e) => network.push({ kind: "native-websocket-created", ...e }));
    cdp.on("Network.loadingFinished", (e) => network.push({ kind: "received-bytes", ...e }));
    captureHttp(page, network, observations, port.wire);
    page.on("pageerror", (e) => failures.push(e.message));
    const configured = await context.request.post(`${base}/parity/configure`, { data: { initial: workload.initial, queueLimit: settings.queueLimit, historyLimit: settings.historyLimit } });
    assert.equal(configured.status(), 200, "native configure failed");
    configuration = await configured.json();
    for (const request of negativeRequests(workload, settings.queueLimit > 2 ? "native-feed" : "bounded")) {
      const r = await context.request.post(`${base}/parity/publish`, { data: request });
      controls.push({ request, status: r.status(), body: await r.text() });
      assert.equal(r.status(), 400, "native batch accepted malformed/nonconsecutive work");
    }
    await page.goto(base, { waitUntil: "load" });
    await page.waitForFunction(() => !!window.liveApp);
    const call = (method, arg) => page.evaluate(async ({ method, arg }) => window.liveApp[method](arg), { method, arg });
    const waitThrough = async (through) => {
      await page.waitForFunction((n) => window.liveApp.through === n, through);
      await call("settle");
    };
    await call("setup", settings);
    let published = 0;
    const publish = async (deliver = true) => {
      await call("publish", workload.events[published++]);
      if (deliver) await waitThrough(published);
    };
    const publishMissed = async (count) => {
      // Keep each native HTTP request/ack, without a host/browser RPC per write.
      const events = workload.events.slice(published, published + count);
      await page.evaluate(async (events) => {
        if (events.length > 24) await window.liveApp.publishBatch(events);
        else for (const event of events) await window.liveApp.publish(event);
      }, events);
      published += count;
    };
    await publish();
    if (["disconnect", "missed-updates", "expired-cursor"].includes(settings.scenario)) {
      await call("disconnect");
      const missed = settings.scenario === "expired-cursor" ? settings.historyLimit + 2 : settings.scenario === "disconnect" ? 1 : 3;
      await publishMissed(missed);
      await call("reconnect"); await waitThrough(published);
    } else if (settings.scenario === "gap") {
      await call("drop", 2); await publish(false); await publish(false); await waitThrough(published);
    } else if (settings.scenario === "slow-reader") {
      await call("hold");
      await publishMissed(settings.queueLimit + 1);
      await waitThrough(published);
    }
    while (published < workload.eventCount) await publish();
    const duplicateCount = await page.evaluate(() => window.liveApp.records.filter((r) => r.kind === "event" && r.disposition === "duplicate").length);
    await call("duplicate");
    await page.waitForFunction((count) => window.liveApp.records.filter((r) => r.kind === "event" && r.disposition === "duplicate").length > count, duplicateCount);
    await call("settle"); await call("state"); await call("detach");
    await page.evaluate(async (event) => window.liveApp.publish(event, true), workload.cleanupProbe);
    await sleep(settings.cleanupObservationMs + 10);
    await call("released"); await call("state");
    await Promise.all(observations);
    assert.deepEqual(failures, [], "browser application errors");
    const capture = { schema: liveCaptureSchema, contract: liveContracts[settings.group], records: await page.evaluate(() => window.liveApp.records) };
    return { configuration, controls, capture, network, failures, html: await captureHtml(page, port.wire),
      browser: { version: browser.version(), userAgent: await page.evaluate(() => navigator.userAgent) },
      browserCosts: { performance: await cdp.send("Performance.getMetrics"), dom: await cdp.send("Memory.getDOMCounters") },
      costs: await page.evaluate(() => ({
        resources: performance.getEntriesByType("resource").map((r) => r.toJSON()),
        navigation: performance.getEntriesByType("navigation").map((r) => r.toJSON()),
      })) };
  } catch (error) {
    failure = error;
    error.evidence = { configuration, controls, capture: { schema: liveCaptureSchema, contract: liveContracts[settings.group],
      records: page ? await page.evaluate(() => window.liveApp?.records ?? []).catch(() => []) : [] }, network, failures,
      html: page ? await captureHtml(page, port.wire).catch(() => "") : "",
      ...(browser.isConnected?.() === false ? { browserFailure: { stage: context ? "journey" : "new-context", disconnected: true } } : {}) };
    throw error;
  } finally {
    clearTimeout(deadline);
    try { await context?.close(); }
    catch (error) {
      if (!failure) throw error;
      failure.evidence.contextCloseError = error.message;
    }
  }
}

export function verifyArtifact(artifact, expected) {
  assert.ok(nativePorts[expected.app], "no implemented native port for this app");
  assert.equal(artifact.schema, "native-live-evidence/v1");
  assert.equal(artifact.app, expected.app); assert.equal(artifact.group, expected.group);
  assert.equal(artifact.scenario, expected.scenario);
  assert.equal(artifact.provenance.contractSha256, contractSha256(expected.group));
  verifyIdentity(artifact.provenance);
  assert.match(artifact.provenance.imageId, /^sha256:[a-f0-9]{64}$/);
  const { profile } = artifact;
  assert.equal(profile, "native-feed");
  const port = nativePorts[expected.app];
  assert.deepEqual(artifact.settings, settingsFor(expected.group, expected.scenario, profile));
  assert.equal(artifact.provenance.nativePort, nativePorts[expected.app]?.transport);
  assert.deepEqual(artifact.provenance.container, { nanoCpus: 1000000000, memory: 1073741824, memorySwap: 1073741824 }, "unreviewed native deployment budget");
  assert.equal(artifact.configuration.framework, expected.app);
  if (port.wire === "laravel-livewire") {
    const inspected = JSON.parse(artifact.provenance.instance.stdout);
    assert.equal(inspected.Id, artifact.provenance.containerId);
    assert.equal(inspected.Image, artifact.provenance.imageId);
    const binding = inspected.NetworkSettings.Ports["8080/tcp"][0];
    assert.equal(binding.HostIp, "127.0.0.1");
    const origin = `http://127.0.0.1:${binding.HostPort}`;
    for (const record of artifact.network.filter(record => ["request", "response", "native-livewire-response"].includes(record.kind))) {
      assert.equal(new URL(record.url).origin, origin, "native HTTP origin differs from inspected container");
    }
    assert.deepEqual(artifact.provenance.instance.args, ["inspect", "--format", nativeInstanceFormat, artifact.provenance.containerId]);
    assert.equal(artifact.provenance.instance.status, 0);
  }
  assert.deepEqual(artifact.controls.map((r) => r.status), [400, 400, 400, 400], "negative native publication control missing");
  assert.deepEqual(artifact.controls.map((r) => r.request), negativeRequests(artifact.workload, profile), "negative native publication control requests differ");
  assert.equal(artifact.provenance.sourceSha256, hash(JSON.stringify(artifact.provenance.sourceHashes)));
  assert.equal(artifact.provenance.imageSourceSha256, artifact.provenance.sourceSha256, "image is not bound to the captured native sources");
  assert.deepEqual(artifact.workload, workloadFor(profile), "unreviewed workload");
  const summary = validateLiveCapture(artifact.workload, artifact.capture, artifact.settings);
  verifyScenario(artifact.capture.records, artifact.settings, wireResumes(artifact.network, port.wire));
  if (artifact.summary !== undefined) assert.deepEqual(artifact.summary, summary, "saved aggregate does not match raw capture");
  verifyWireCapture(artifact.network, artifact.capture.records, port.wire);
  const received = wireEvents(artifact.network, port.wire);
  assert.ok(received.length > 0, "missing native browser evidence");
  assert.deepEqual(artifact.capture.records.filter((r) => r.kind === "event").map((r) => r.event), received,
    "application receive trace differs from native browser stream");
  const writes = artifact.network.filter((r) => r.kind === "request" && new URL(r.url).pathname === "/parity/publish");
  assert.deepEqual(writes.flatMap((r) => {
    const input = JSON.parse(r.body);
    if (Object.hasOwn(input, "events")) {
      assert.ok(["expired-cursor", "slow-reader"].includes(artifact.scenario), "batch outside native fault setup");
      assert.equal(input.event, undefined); assert.ok(Array.isArray(input.events));
      assert.equal(input.events.length, artifact.scenario === "slow-reader" ? artifact.settings.queueLimit + 1 : artifact.settings.historyLimit + 2);
      return input.events;
    }
    return [input.event];
  }), [...artifact.workload.events, artifact.workload.cleanupProbe], "wrong native publication work");
  const snapshots = wireSnapshots(artifact.network, port.wire);
  assert.deepEqual(artifact.capture.records.filter((r) => r.kind === "snapshot").map(({ through, rows, work }) => ({ through, rows, work })), snapshots,
    "application snapshot trace differs from native HTTP bodies");
  const acks = artifact.network.filter((r) => r.kind === "response" && new URL(r.url).pathname === "/parity/publish");
  assert.deepEqual(acks.flatMap((r) => { assert.equal(r.status, 200); const body = JSON.parse(r.body);
    if (body.acks) return body.acks.map((a) => a.seq); return [body.seq];
  }), [...artifact.workload.events, artifact.workload.cleanupProbe].map((e) => e.seq), "missing raw publication acknowledgements");
  assert.deepEqual(artifact.failures, []);
  verifyResources(artifact.capture.records, artifact.network, port.wire);
  return summary;
}

export async function runLiveAdapters({ group, out, requested },
  { spawn = spawnSync, chromium, signal: testSignal, journey = browserJourney, fanout = fanoutJourney } = {}) {
  const profile = "native-feed";
  const apps = select(group, requested);
  const workload = workloadFor(profile);
  assert.ok(out, "output directory required");
  await mkdir(dirname(out), { recursive: true });
  await mkdir(out, { recursive: false }); // Evidence is never silently overwritten.
  const commit = command("git", ["rev-parse", "HEAD"]);
  const diff = command("git", ["diff", "HEAD", "--", "bench/live", "bench/recoverable-live",
    ":(exclude)bench/live/results", ":(exclude)bench/live/evidence",
    ":(exclude)bench/recoverable-live/results", ":(exclude)bench/recoverable-live/evidence"]);
  const roundId = basename(out);
  const code = { runner: hash(await readFile(fileURLToPath(import.meta.url))),
    oracle: hash(await readFile(join(here, "../workloads/live.mjs"))),
    native: hash(await readFile(join(here, "native.mjs"))), wire: hash(await readFile(join(here, "wire.mjs"))),
    fanout: hash(await readFile(join(here, "fanout.mjs"))), resources: hash(await readFile(join(here, "resources.mjs"))),
    admission: hash(await readFile(join(here, "admission.mjs"))), measurement: hash(await readFile(join(here, "measurement.mjs"))),
    nativeHttp: hash(await readFile(join(here, "native-http.mjs"))) };
  const plan = { schema: "native-live-plan/v2", group, round: roundId, startedAt: new Date().toISOString(), apps: selectedApps(group), requested: apps,
    profile, measurement: fanoutProfile,
    inventory: inventory(group), workload, scenarios: scenarios(group), settings: scenarios(group).map((s) => settingsFor(group, s, profile)),
    commit, diffSha256: hash(diff), code, contractSha256: contractSha256(group),
    environment: { hostname: hostname(), platform: platform(), release: release(), arch: arch(), cpus: cpus().length, node: process.version },
    budget: { appCpus: 1, appMemoryBytes: 1073741824, browsers: 1, clients: 1 },
    limits: ["bounded local correctness probe, not load qualification or comparative ranking", "slow native queue consumer, not TCP/network slow reader",
      "no authentication, multi-node or process-restart durability", "native process and application queue peaks; kernel socket memory is not measured",
      "browser application delivery waits for the active publisher acknowledgement; receivedAt and raw CDP record actual native arrival separately"] };
  await writeFile(join(out, "plan.json"), JSON.stringify(plan, null, 2));
  await writeFile(join(out, "source.diff.gz"), gzipSync(diff));
  const cells = [], outputs = [];
  let readyForLoad = false;
  const stop = new AbortController(), signal = testSignal ? AbortSignal.any([stop.signal, testSignal]) : stop.signal;
  const handlers = ["SIGINT", "SIGTERM", "SIGHUP"].map((name) => [name, () => stop.abort(new Error(`native live runner cancelled (${name})`))]);
  for (const [name, handler] of handlers) process.on(name, handler);
  try {
    chromium ??= (await import("playwright")).chromium;
    for (const app of apps) {
      signal.throwIfAborted();
      const port = nativePorts[app];
      if (!port) continue;
      const name = `parity-live-${randomUUID()}`, context = join(here, "apps", port.directory);
      let ownedId, launched;
      const docker = (args, options) => command("docker", args, options, spawn);
      const files = [], measurementFiles = [];
      let qualified = 0, scenarioFailures = 0, measurementFailures = 0, adapterError;
      try {
        const appSources = async () => port.rootContext ? {
          app: await sources(context), crates: await sources(join(root, "crates")),
          cargo: hash(await readFile(join(root, "Cargo.toml"))), lock: hash(await readFile(join(root, "Cargo.lock"))),
        } : sources(context);
        const sourceHashes = await appSources();
        signal.throwIfAborted();
        const sourceSha256 = hash(JSON.stringify(sourceHashes));
        command("docker", ["build", "--label", "agent.owner=codex", "--label", "agent.task=bench-parity-live",
          "--label", `bench.live.source-sha256=${sourceSha256}`, "-t", port.image,
          ...(port.dockerfile ? ["-f", join(context, port.dockerfile)] : []), port.rootContext ? root : context],
        { timeout: port.buildTimeoutMs ?? 300000 }, spawn);
        const built = JSON.parse(docker(["image", "inspect", port.image]))[0];
        const imageId = built.Id, imageSourceSha256 = built.Config.Labels?.["bench.live.source-sha256"];
        assert.equal(imageSourceSha256, sourceSha256, "stale/unbound native image");
        signal.throwIfAborted();
        ownedId = docker(["run", "-d", "--name", name, "--label", "agent.owner=codex", "--label", `agent.task=${taskLabel}`,
          "--cpus", "1", "--memory", "1g", "--memory-swap", "1g",
          "-p", "127.0.0.1::8080", imageId]);
        const inspect = inspectOwnedLiveContainer(docker, ownedId);
        assert.equal(inspect.Image, imageId);
        const hostPort = inspect.NetworkSettings.Ports["8080/tcp"][0].HostPort;
        const base = `http://127.0.0.1:${hostPort}`;
        let up = false;
        for (let i = 0; i < 150; i++) {
          signal.throwIfAborted();
          try { const r = await fetch(`${base}/parity/resources`, { signal: AbortSignal.any([signal, AbortSignal.timeout(1000)]) }); if (r.ok) { up = true; break; } } catch {}
          await sleep(100);
        }
        signal.throwIfAborted();
        assert.ok(up, "native app did not start within 15s");
        const provenance = { commit, diffSha256: hash(diff), code, contractSha256: contractSha256(group), sourceHashes, sourceSha256, imageSourceSha256,
          imageId, containerId: inspect.Id, nativePort: port.transport,
          ...(port.wire === "laravel-livewire" ? { instance: { args: ["inspect", "--format", nativeInstanceFormat, inspect.Id], status: 0,
            stdout: docker(["inspect", "--format", nativeInstanceFormat, inspect.Id]) } } : {}),
          processTopology: port.topology ?? "one application process; no broker, database or shared renderer",
          processInventory: docker(["top", ownedId, "-eo", "pid,ppid,comm"]), container: {
            nanoCpus: inspect.HostConfig.NanoCpus, memory: inspect.HostConfig.Memory, memorySwap: inspect.HostConfig.MemorySwap,
          } };
        launched = await openAdapterBrowser(chromium, signal);
        const { browser } = launched;
        signal.throwIfAborted();
        for (const scenario of scenarios(group)) {
          signal.throwIfAborted();
          const settings = settingsFor(group, scenario, profile), file = `${app}-${scenario}.json.gz`;
          let artifact;
          try {
            const observed = await journey(browser, base, workload, settings, port);
            artifact = { schema: "native-live-evidence/v1", profile, app, group, scenario, provenance, workload, settings, ...observed };
            assert.ok(isDeepStrictEqual(artifact.provenance, provenance), "qualification scenario provenance differs from the measured native instance");
            artifact.summary = verifyArtifact(artifact, { app, group, scenario });
            qualified++;
          } catch (error) {
            scenarioFailures++;
            console.error(`${app}/${scenario}: ${error.message}`);
            artifact = { ...artifact, ...error.evidence, schema: "native-live-failure/v1", profile, app, group, scenario, provenance, workload, settings, error: error.message };
            delete artifact.summary;
          }
          const bytes = gzipSync(JSON.stringify(artifact));
          await writeFile(join(out, file), bytes); files.push({ file, sha256: hash(bytes) });
        }
        signal.throwIfAborted();
        assert.deepEqual(await appSources(), sourceHashes, "native source changed during capture");
        assert.equal(inspectOwnedLiveContainer(docker, ownedId).Image, imageId);
        if (qualified === scenarios(group).length) {
          const kernelCounters = (id, phase) => {
            const capture = (args) => {
              const startedAt = performance.now(), stdout = docker(args), finishedAt = performance.now();
              return { request: { program: "docker", args }, stdout, status: 0, startedAt, finishedAt };
            };
            const instance = capture(["inspect", "--format", inspectFormat, provenance.containerId]);
            const receipt = { ...capture(["exec", provenance.containerId, "sh", "-c", kernelCommand(id, phase)]), instance };
            return { ...kernelObservation(receipt.stdout), receipt };
          };
          const settings = settingsFor(group, "normal", profile);
          for (const [index, clients] of fanoutProfile.clients.entries()) {
            signal.throwIfAborted();
            let a;
            const teardown = {};
            try {
              const observed = await fanout(browser, base, settings, clients, port, kernelCounters, teardown);
              a = { schema: "native-live-fanout/v4", profile: fanoutProfile, app, group, provenance, qualification: files,
                comparative: false, ...observed };
              assert.ok(!teardown.failure, "native fanout teardown refused");
              assert.equal(a.clients, clients, "wrong fan-out level");
              a.summary = verifyFanout(a, { app, group, provenance, qualification: files, settings, wire: port.wire });
            } catch (error) {
              measurementFailures++;
              a = { ...a, ...error.evidence, schema: "native-live-fanout-failure/v1", app, group, clients, provenance, qualification: files, error: error.message };
              delete a.summary;
              if (!browser.isConnected()) a.browserFailure = { stage: "fanout", disconnected: true };
              console.error(`${app}/fanout-${clients}: ${error.message}`);
            }

            let teardownFailure = teardown.failure;
            if (!teardownFailure && a.schema === "native-live-fanout-failure/v1"
              && index + 1 < fanoutProfile.clients.length && !signal.aborted) {
              teardownFailure = await waitForFanoutDrain(base, settings.maxCleanupMs, signal, teardown.deadline);
            }
            if (teardownFailure) a.teardownFailure = teardownFailure;
            const file = `${app}-fanout-${clients}.json.gz`, bytes = gzipSync(JSON.stringify(a));
            await writeFile(join(out, file), bytes); measurementFiles.push({ file, sha256: hash(bytes) });
            if (teardownFailure) {
              if (!signal.aborted) stop.abort(new Error("native fanout teardown refused"));
              signal.throwIfAborted();
            }
          }
        }
        signal.throwIfAborted();
        assert.deepEqual(await appSources(), sourceHashes, "native source changed during measurement");
      } catch (error) {
        if (!signal.aborted || error !== signal.reason) adapterError = error;
        if (error.receipt?.args[0] === "run") {
          // A timed-out client can still have printed the created container's ID.
          // Without it, do not start another app beside a possible survivor.
          const id = error.receipt.stdout?.trim();
          if (!/^[a-f0-9]{64}$/.test(id)) throw error;
          ownedId = id;
        }
      } finally {
        try {
          // Finalize completed case files even if the next boundary observed
          // cancellation. Unattempted cases do not get synthetic artifacts.
          const artifact = files.length ? `${app}-artifacts.json` : undefined;
          const measurementArtifact = measurementFiles.length ? `${app}-measurements.json` : undefined;
          outputs.push(...files, ...measurementFiles);
          for (const [file, manifest] of [[artifact, { app, group, files }],
            [measurementArtifact, { app, group, profile: fanoutProfile, files: measurementFiles }]]) {
            if (!file) continue;
            const bytes = JSON.stringify(manifest, null, 2);
            await writeFile(join(out, file), bytes);
            outputs.push({ file, sha256: hash(bytes) });
          }
          if (adapterError) await writeFile(join(out, `${app}-failure.json`), JSON.stringify({ app, error: adapterError.message, receipt: adapterError.receipt }, null, 2));
          const parity = scenarioFailures || adapterError ? "failed" : qualified === scenarios(group).length ? "passed" : "not-run";
          const measurement = measurementFailures || (adapterError && measurementFiles.length) ? "failed"
            : measurementFiles.length === fanoutProfile.clients.length ? "complete" : "not-run";
          cells.push({ app, case: group === "live-delivery" ? "delivery" : "recovery", implementation: "implemented", parity, measurement,
            ...(artifact ? { artifact } : {}), ...(measurementArtifact ? { measurementArtifact } : {}),
            reason: artifact ? `${qualified}/${scenarios(group).length} bounded native browser journeys passed; no load qualification`
              : adapterError?.message ?? "Cancelled before first scenario" });
        } finally {
          try { await launched?.close(); }
          finally { if (ownedId) removeOwnedLiveContainer(docker, ownedId); }
        }
      }
    }
    signal.throwIfAborted();
    readyForLoad = cells.length === plan.apps.length && cells.every((r) => r.parity === "passed" && r.measurement === "complete");
  } finally {
    for (const [name, handler] of handlers) process.off(name, handler);
    const rows = inventory(group).map((entry) => cells.find((c) => c.app === entry.app) ?? {
      app: entry.app, case: group === "live-delivery" ? "delivery" : "recovery", implementation: entry.implementation,
      parity: "not-run", measurement: "not-run", reason: signal.aborted && apps.includes(entry.app) && nativePorts[entry.app]
        ? "Cancelled before adapter started" : entry.reason,
    });
    // Check the bytes behind the rows, without running the browser validators twice.
    for (const { file, sha256 } of outputs) {
      assert.equal(hash(await readFile(join(out, file))), sha256, "Live output changed: " + file);
    }
    const ledger = coverage(group, rows);
    if (signal.aborted) {
      ledger.cancelled = true;
      readyForLoad = false;
    }
    ledger.readyForLoad = readyForLoad;
    const pending = join(out, "coverage.json.tmp");
    await writeFile(pending, JSON.stringify(ledger, null, 2));
    await rename(pending, join(out, "coverage.json"));
  }
  return readyForLoad;
}

const passCount = 5;

// One container and browser are one sample, however many updates they carry, so a round repeats
// the whole group. Each pass starts with a different app, so none always runs first.
export async function runPasses(group, out, runPass = runLiveAdapters) {
  const apps = selectedApps(group), passes = Array.from({ length: passCount }, (_, i) => `pass-${i + 1}`);
  await mkdir(dirname(out), { recursive: true });
  await mkdir(out, { recursive: false });
  const complete = [];
  let readyForLoad = false;
  try {
    for (const [i, pass] of passes.entries()) {
      complete.push(await runPass({ group, out: join(out, pass), requested: [...apps.slice(i), ...apps.slice(0, i)].join(",") }));
    }
    readyForLoad = complete.every(Boolean);
  } finally {
    // Name every planned pass, so one that failed or never ran is reported and not dropped.
    await writeFile(join(out, "coverage.json"), JSON.stringify({ group, readyForLoad, passes }, null, 2));
  }
  return readyForLoad;
}

export async function runRound(group, args) {
  const delivery = group === "live-delivery";
  assert.ok(delivery || group === "recoverable-live");
  assert.deepEqual(args, ["remote", ...(delivery ? ["--group", group] : []), "--build", "--profile", "native-feed", "--measure"],
    "use node bench/remote.mjs --group " + group);
  return runPasses(group, resolve(here, delivery ? "results/parity/remote" : "../recoverable-live/results/remote"));
}
