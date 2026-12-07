import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { createHash } from "node:crypto";
import { cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { registerHooks } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import { gzipSync, gunzipSync } from "node:zlib";
import { liveRuntimeBinding, liveRuntimeSources, runLiveAdapters, runRuntimeProbe, verifyArtifact } from "./parity.mjs";
import { observeLiveRuntime } from "./runtime-observations.mjs";
import { verifyRound } from "./verify.mjs";
import { verifyFanout } from "./fanout.mjs";

const retained = new URL("./evidence/native-fanout/", import.meta.url);
const artifact = async (name, base = retained) => JSON.parse(gunzipSync(await readFile(new URL(`${name}.json.gz`, base))));
const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

test("a legacy Live round cannot acquire version observations", async () => {
  const directory = await mkdtemp(join(tmpdir(), "live-runtime-"));
  const save = (file, value) => writeFile(join(directory, file), JSON.stringify(value));
  try {
    await cp(new URL("./evidence/review-v3-express/", import.meta.url), directory, { recursive: true });
    const plan = JSON.parse(await readFile(join(directory, "plan.json")));
    const { provenance: { imageId, containerId } } = JSON.parse(gunzipSync(await readFile(join(directory, "express-normal.json.gz"))));
    const original = await verifyRound(directory);
    assert.deepEqual(original.passed, ["express"]);
    assert.equal(Object.hasOwn(original, "runtimeObservations"), false);
    const apps = { express: { imageId, containerId, observation: { status: "observed", imageId, engine: "node", version: "24.22.2" } } };
    const file = "runtime-observations.json";
    const sources = Object.fromEntries(liveRuntimeSources.map((path) => [path, "a".repeat(64)]));
    const receipt = { schema: "native-live-runtime-observations/v1", group: plan.group, round: plan.round, commit: plan.commit, sources, apps };
    await save(file, receipt);
    await assert.rejects(verifyRound(directory), /unrequested Live runtime observations/);
    const marked = { ...plan, runtimeObservations: true, runtimeObservationSources: sources };
    marked.code = { ...plan.code, runtimeObservations: liveRuntimeBinding(marked) };
    await save("plan.json", marked);
    await assert.rejects(verifyRound(directory), /native scenario code differs from the plan/);
    await save("plan.json", { ...marked, isolated: true });
    await assert.rejects(verifyRound(directory), /isolated Live runtime observations differ from the bound sources/);
  } finally { await rm(directory, { recursive: true, force: true }); }
});

test("isolated Live observations require a full built native-feed measurement before Docker or output", async () => {
  const valid = { group: "live-delivery", isolated: true, runtimeObservations: true, profile: "native-feed", build: true, measure: true };
  for (const change of [{ profile: "bounded" }, { build: false }, { measure: false }, { requested: "express" }, { group: "json-api" }]) {
    await assert.rejects(runLiveAdapters({ ...valid, ...change }, { spawn() { assert.fail("must not start a command"); } }),
      /isolated Live runtime observations require a full built native-feed measurement/);
  }
});

async function runtimeProbeInputs() {
  const bytes = await Promise.all(liveRuntimeSources.map((path) => readFile(new URL(`../../${path}`, import.meta.url))));
  return { entry: bytes[0], sources: Object.fromEntries(liveRuntimeSources.map((path, i) =>
    [path, createHash("sha256").update(bytes[i]).digest("hex")])) };
}

test("the standalone runtime child ignores ambient loaders and refuses a changed source digest", async () => {
  const probe = await runtimeProbeInputs();
  let parentLoads = 0;
  const hooks = registerHooks({ load(url, context, next) {
    if (url.includes("/bench/catalog/runtime-version.mjs")) { parentLoads++; assert.fail("unexpected parent parser load"); }
    return next(url, context);
  } });
  const before = process.env.NODE_OPTIONS;
  try {
    process.env.NODE_OPTIONS = "--import=data:text/javascript,throw%20new%20Error('unexpected%20runtime%20preload')";
    assert.throws(() => runRuntimeProbe("corten", binding, { ...probe,
      sources: { ...probe.sources, "bench/catalog/runtime-version.mjs": "0".repeat(64) },
    }), /could not run with the recorded source/);
    assert.deepEqual(runRuntimeProbe("corten", binding, probe), {
      ...binding, observation: { status: "unavailable", reason: "no-runtime-probe" },
    });
    assert.equal(parentLoads, 0);
  } finally {
    hooks.deregister();
    if (before === undefined) delete process.env.NODE_OPTIONS;
    else process.env.NODE_OPTIONS = before;
  }
});

const containerId = "a".repeat(64), imageId = `sha256:${"b".repeat(64)}`;
const binding = { containerId, imageId };
const running = { Id: containerId, Image: imageId, State: { Running: true } };

test("the real Live probe child execs only an owned instance and rechecks ownership afterward", async () => {
  const probe = await runtimeProbeInputs();
  const labels = { "agent.owner": "codex", "agent.task": "bench-parity-live" };
  const owned = { ...running, Config: { Labels: labels } };
  const foreign = (key) => ({ ...owned, Config: { Labels: { ...labels, [key]: "unrelated" } } });
  for (const [initial, final, expected, calls] of [
    [owned, owned, { status: "observed", engine: "node", version: "24.22.2", imageId }, ["inspect", "exec", "inspect"]],
    [foreign("agent.owner"), owned, { status: "unavailable", reason: "unbound-image" }, ["inspect"]],
    [foreign("agent.task"), owned, { status: "unavailable", reason: "unbound-image" }, ["inspect"]],
    [owned, foreign("agent.task"), { status: "unavailable", reason: "unbound-image" }, ["inspect", "exec", "inspect"]],
  ]) {
    // An explicit test preload replaces only Docker I/O, not the entry or parser.
    const preload = `
      import assert from "node:assert/strict";
      import cp from "node:child_process";
      import { syncBuiltinESMExports } from "node:module";
      const actual = [];
      cp.spawnSync = (program, args, options) => {
        assert.equal(program, "docker");
        actual.push(args[0]);
        const inspect = args[0] === "inspect";
        assert.deepEqual(args, inspect ? ["inspect", ${JSON.stringify(containerId)}]
          : ["exec", ${JSON.stringify(containerId)}, "node", "--version"]);
        assert.equal(options.timeout, inspect ? 5000 : 10000);
        assert.equal(options.maxBuffer, inspect ? 256 * 1024 : 4096);
        assert.equal(options.killSignal, "SIGKILL");
        return { status: 0, signal: null, stdout: inspect ? JSON.stringify([actual.length === 1
          ? ${JSON.stringify(initial)} : ${JSON.stringify(final)}]) : "v24.22.2\\n" };
      };
      syncBuiltinESMExports();
      process.on("exit", () => assert.deepEqual(actual, ${JSON.stringify(calls)}));
    `;
    const row = runRuntimeProbe("express", binding, probe, (program, args, options) =>
      spawnSync(program, [`--import=data:text/javascript,${encodeURIComponent(preload)}`, ...args], options));
    assert.deepEqual(row, { ...binding, observation: expected });
  }
});

test("observe Phoenix from the running Live release, not the Catalog release", async () => {
  const stages = [];
  const row = await observeLiveRuntime("phoenix", binding, {
    inspect(id) { stages.push("inspect"); assert.equal(id, containerId); return running; },
    exec(args, options) {
      stages.push("exec");
      assert.deepEqual(args.slice(0, 4), ["exec", containerId, "/app/bin/native_live", "eval"]);
      assert.match(args[4], /\/app\/releases\/OTP_VERSION/);
      assert.deepEqual(options, { timeout: 10_000, maxBuffer: 4096, killSignal: "SIGKILL" });
      return { status: 0, signal: null, stdout: "unrecorded warning\ncorten-runtime: 1.20.5 29 17.1.1 29.1.3\n" };
    },
  });
  assert.deepEqual(stages, ["inspect", "exec", "inspect"]);
  assert.deepEqual(row, { ...binding, observation: { status: "observed", imageId,
    engine: "elixir", version: "1.20.5", otpMajor: "29", erts: "17.1.1", otpBuild: "29.1.3" } });
});

test("bound probe failures keep only fixed reasons, and compiled apps need no probe", async () => {
  const assertReason = async (app, inspect, exec, reason) =>
    assert.deepEqual(await observeLiveRuntime(app, binding, { inspect, exec }), {
      ...binding, observation: { status: "unavailable", reason },
    });
  const never = () => { assert.fail("must not inspect or exec"); };
  const ok = { status: 0, signal: null, stdout: "v24.22.2\n" };
  await assertReason("corten", never, never, "no-runtime-probe");
  await assertReason("express", () => ({ ...running, State: { Running: false } }), never, "unbound-image");
  await assertReason("express", () => running, () => ({ ...ok, error: { code: "ETIMEDOUT" } }), "probe-deadline");
  await assertReason("express", () => running, () => ({ ...ok, error: { code: "ENOBUFS" } }), "probe-output-limit");
  await assertReason("express", () => running, () => ({ ...ok, stdout: "x".repeat(4097) }), "probe-output-limit");
  await assertReason("express", () => running, () => ({ ...ok, signal: "SIGKILL" }), "probe-failed");
  await assertReason("express", () => running, () => ({ ...ok, stdout: "untrusted version" }), "unrecognized-version");
  let checks = 0;
  await assertReason("express", () => ++checks === 1 ? running : { ...running, Image: `sha256:${"c".repeat(64)}` },
    () => ok, "unbound-image");
  assert.equal(checks, 2);
});

async function measured() {
  const base = new URL("./evidence/review-v3-express/", import.meta.url);
  const a = await artifact("express-fanout-4", base), normal = await artifact("express-normal", base);
  const qualification = JSON.parse(await readFile(new URL("express-artifacts.json", base), "utf8")).files;
  return { a, expected: { app: "express", group: "live-delivery", provenance: normal.provenance, qualification, settings: normal.settings } };
}

async function rejectMixedProvenance(mutate) {
  const parent = resolve(tmpdir()), directory = await mkdtemp(join(parent, "live-review-test-"));
  try {
    await cp(retained, directory, { recursive: true });
    const slow = await artifact("express-slow-reader");
    await mutate(slow.provenance);
    verify(slow); // Valid on its own does not qualify the other instance's measurements.
    const bytes = gzipSync(JSON.stringify(slow)), manifestFile = join(directory, "express-artifacts.json");
    const manifest = JSON.parse(await readFile(manifestFile, "utf8"));
    manifest.files[1].sha256 = createHash("sha256").update(bytes).digest("hex");
    await writeFile(join(directory, manifest.files[1].file), bytes);
    await writeFile(manifestFile, JSON.stringify(manifest));
    const measurementsFile = join(directory, "express-measurements.json");
    const measurements = JSON.parse(await readFile(measurementsFile, "utf8"));
    for (const file of measurements.files) {
      const measured = await artifact(file.file.replace(".json.gz", ""));
      measured.qualification = manifest.files;
      const bytes = gzipSync(JSON.stringify(measured));
      await writeFile(join(directory, file.file), bytes);
      file.sha256 = createHash("sha256").update(bytes).digest("hex");
    }
    await writeFile(measurementsFile, JSON.stringify(measurements));
    await assert.rejects(verifyRound(directory), /qualification.*provenance/);
  } finally {
    assert.ok(directory.startsWith(parent + sep) && directory.includes("live-review-test-"));
    await rm(directory, { recursive: true, force: true });
  }
}

test("review: reject a qualification scenario borrowed from another retained build and instance", async () => {
  await rejectMixedProvenance(async (p) => {
    const older = await artifact("express-slow-reader", new URL("./evidence/native-delivery/", import.meta.url));
    for (const field of ["sourceHashes", "sourceSha256", "imageSourceSha256", "imageId", "containerId"]) p[field] = older.provenance[field];
  });
});

for (const field of ["containerId", "topology", "processInventory"]) test(`review: qualification binds full ${field} provenance`, async () => {
  await rejectMixedProvenance((p) => { p[field] = field === "containerId" ? "f".repeat(64)
    : field === "processInventory" ? "PID PPID COMMAND\n999 1 native" : "another native instance"; });
});

test("review: raw HTTP baseline and released resource leaks cannot borrow the trace's zero counters", async () => {
  const a = await artifact("express-normal");
  let changed = 0;
  for (const r of a.network.filter((r) => r.kind === "response" && new URL(r.url).pathname === "/parity/resources")) {
    const body = JSON.parse(r.body);
    if (body.subscriptions === 0) {
      body.subscriptions = body.connections = body.pendingTasks = 1; r.body = JSON.stringify(body); changed++;
    }
  }
  assert.equal(changed, 3);
  assert.throws(() => verify(a), /resource/);
});

test("review: fan-out must observe quiescence after the cleanup acknowledgement, not detach", async () => {
  const { a, expected } = await measured(), publisher = a.browsers[0];
  const probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const before = publisher.timeOrigin + probe.at;
  const end = Math.max(...a.browsers.map((b) => b.timeOrigin + b.records.at(-1).at));
  for (const b of a.browsers) for (const r of b.records) if (b.timeOrigin + r.at >= before) r.at = end - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
});

for (const [name, change] of [
  ["raw publication resource counter", (a) => {
    const r = a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/publish"));
    const body = JSON.parse(r.body); body.resources.pendingTasks++; r.body = JSON.stringify(body);
  }],
  ["raw native ready counter", (a) => {
    const r = a.network.find((r) => r.kind === "native-sse" && r.eventName === "ready");
    const body = JSON.parse(r.data); body.resources.pendingTasks++; r.data = JSON.stringify(body);
  }],
  ["raw native saturation peak", (a) => {
    const r = a.network.find((r) => r.kind === "native-sse" && r.eventName === "overflow");
    const body = JSON.parse(r.data); body.resources.queuePeak--; r.data = JSON.stringify(body);
  }],
  ["extra unrecorded raw resource response", (a) => {
    a.network.push(structuredClone(a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/resources"))));
  }],
  ["raw resource buffer inventory", (a) => {
    const r = a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/resources"));
    const body = JSON.parse(r.body); body.hiddenBuffer = 1; r.body = JSON.stringify(body);
  }],
]) test(`review: bind ${name} to the resource trace`, async () => {
  const a = await artifact("express-slow-reader"); change(a);
  assert.throws(() => verify(a), /resource/);
});

test("review: bind every native-feed batch saturation acknowledgement", async () => {
  const a = await artifact("corten-slow-reader", new URL("./evidence/native-feed-corten/", import.meta.url));
  const r = a.network.find((r) => r.kind === "response" && r.body?.includes('"acks":'));
  const body = JSON.parse(r.body); body.acks.find((r) => r.resources.queuePeak > 0).resources.queuePeak = 0;
  r.body = JSON.stringify(body);
  assert.throws(() => verify(a), /resource/);
});

for (const reader of [0, 1, 2, 3]) test(`review: reader ${reader} needs its own post-acknowledgement observation`, async () => {
  const { a, expected } = await measured(), b = a.browsers[reader];
  const publisher = a.browsers[0], probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const end = publisher.timeOrigin + probe.at + 149;
  for (const r of b.records) if (b.timeOrigin + r.at > end) r.at = end - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
});

test("review: late final state cannot substitute for a late raw zero-resource observation", async () => {
  const { a, expected } = await measured(), publisher = a.browsers[0];
  const probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const b = a.browsers[3], before = publisher.timeOrigin + probe.at;
  for (const r of b.records) if (b.timeOrigin + r.at > before && r.kind !== "state") r.at = before - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
});

test("review: measured reader resources cannot borrow an application zero over a raw leak", async () => {
  const { a, expected } = await measured();
  const r = a.browsers[3].network.filter((r) => r.kind === "response" && r.url.endsWith("/parity/resources")).at(-1);
  const body = JSON.parse(r.body); body.pendingTasks = 1; r.body = JSON.stringify(body);
  assert.throws(() => verifyFanout(a, expected), /resource/);
});

for (const scenario of ["normal", "disconnect", "missed-updates", "gap"]) test(`review: retain unqualified old Corten ${scenario} capture without upgrading controls`, async () => {
  const a = await artifact(`corten-${scenario}`, new URL("../recoverable-live/evidence/native-recovery-timing-limit/", import.meta.url));
  assert.equal(a.schema, "native-live-evidence/v1");
  assert.throws(() => verify(a), /negative native publication control missing/);
});
