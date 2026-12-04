import assert from "node:assert/strict";
import test from "node:test";
import { runClock } from "./alert-probe-run.mjs";
import { captureRuntimeObservations } from "./runtime-observation-run.mjs";
import { runtimeObservationsSchema, verifyRuntimeObservations } from "./raw-contract.mjs";

const id = (digit) => `sha256:${digit.repeat(64)}`;
const at = (second) => `2026-12-04T00:00:0${second}.000Z`;
const commit = "a".repeat(40), runId = "marketplace-r84-bbbbbbbbbb";
const summary = { commit, runId, options: { apps: ["nextjs", "corten"] }, apps: {
  nextjs: { imageId: id("1") }, corten: { imageId: id("2") },
} };
const window = { lastRunEnd: at(1), cleanupStart: at(5) };
const fixture = { schema: runtimeObservationsSchema, commit, runId, startedAt: at(2), finishedAt: at(4), apps: {
  nextjs: { imageId: id("1"), observation: { status: "observed", imageId: id("1"), engine: "node", version: "26.13.1" } },
  corten: { imageId: id("2"), observation: { status: "unavailable", reason: "no-runtime-probe" } },
} };
const verify = (row, bounds = window) => verifyRuntimeObservations(row, summary, bounds);

test("binds normalized installed versions and unavailable rows to the round and exact images", () => {
  assert.deepEqual(verify(fixture), fixture.apps);
  const unavailable = structuredClone(fixture);
  unavailable.apps.nextjs.observation = { status: "unavailable", reason: "probe-deadline" };
  assert.deepEqual(verify(unavailable), unavailable.apps);
});

test("refuses an unbound receipt, image, or inventory without echoing stored values", () => {
  const canary = "RuntimePrivateCanary";
  for (const change of [
    row => { row.schema = canary; },
    row => { row.commit = canary; },
    row => { row.runId = canary; },
    row => { row.apps[canary] = {}; },
    row => { delete row.apps.corten; },
    row => { row.apps.nextjs.imageId = id("3"); },
    row => { row.apps.nextjs.observation.imageId = id("3"); },
    row => { row.apps.nextjs.observation.version = canary; },
    row => { row.apps.nextjs.observation.raw = canary; },
    row => { row.apps.corten.observation = { ...fixture.apps.nextjs.observation, imageId: id("2") }; },
  ]) {
    const row = structuredClone(fixture); change(row);
    assert.throws(() => verify(row), error => error.code === "ERR_ASSERTION" && !error.message.includes(canary));
  }
});

test("requires canonical observation times between the last load and final cleanup", () => {
  assert.deepEqual(verify({ ...fixture, startedAt: at(1), finishedAt: at(5) }), fixture.apps);
  for (const change of [
    { startedAt: at(0) }, { startedAt: at(5) }, { finishedAt: at(6) },
    { startedAt: [at(2)] }, { finishedAt: "2026-12-04T00:00:04Z" },
  ]) assert.throws(() => verify({ ...fixture, ...change }), /must follow load and precede final cleanup/);
  assert.throws(() => verify(fixture, { ...window, lastRunEnd: null }), /must follow load and precede final cleanup/);
});

function probeDocker({ otherImage = false, lateCreate = false, missingCreate = false, failedRemoval = false, attachError } = {}) {
  const containerId = "c".repeat(64), calls = [];
  let resource, waiting, now = 0, creates = 0;
  const docker = async (args, options) => {
    calls.push({ args, options }); now += 10;
    const [cmd, command] = args;
    if (cmd === "create") {
      const first = ++creates === 1;
      const labels = Object.fromEntries(args.flatMap((arg, index) =>
        args[index - 1] === "--label" ? [arg.split("=")] : []));
      const row = { Id: first ? containerId : "d".repeat(64), Image: otherImage ? id("3") : args.at(-2),
        Config: { Labels: labels }, State: { Status: "created" } };
      if (first && lateCreate) { waiting = row; throw new Error("PrivateCanary lost response"); }
      if (first && missingCreate) throw new Error("PrivateCanary no response");
      resource = row;
      return row.Id;
    }
    if (cmd === "ps") {
      if (waiting) { resource = waiting; waiting = undefined; }
      const filter = args[args.indexOf("--filter") + 1];
      const matches = filter === `id=${resource?.Id}` || Object.entries(resource?.Config.Labels ?? {}).some(([k, v]) => filter === `label=${k}=${v}`);
      return resource && matches ? resource.Id : "";
    }
    if (cmd === "network" && command === "ls") return "";
    if (cmd === "container" && command === "inspect") {
      assert.equal(args[2], resource.Id);
      return JSON.stringify([resource]);
    }
    if (cmd === "start" && command === "-a") {
      assert.equal(args[2], resource.Id);
      resource.State = { Status: "exited", ExitCode: attachError ? 1 : 0 };
      if (attachError) throw attachError;
      return "v26.13.1";
    }
    if (cmd === "rm") {
      assert.deepEqual(args, ["rm", "-f", "-v", resource.Id]);
      if (failedRemoval) throw new Error("PrivateCanary removal denied");
      const gone = resource.Id;
      resource = undefined;
      return gone;
    }
    assert.fail("unexpected runtime probe command");
  };
  const times = [at(2), at(4)];
  const clock = runClock({ total: 45, reserve: 20, now: () => now, sleep: async (ms) => { now += ms; } });
  return { calls, containerId, exists: () => !!resource,
    capture: (input = summary) => captureRuntimeObservations(input, docker, { clock, stamp: () => times.shift() }) };
}

test("capture starts the immutable image privately, bounds stdout, and settles only its own probe", async () => {
  const p = probeDocker(), receipt = await p.capture();
  assert.deepEqual(receipt, fixture);
  assert.deepEqual(verify(receipt), receipt.apps);
  assert.equal(p.exists(), false);
  const create = p.calls[0].args;
  for (const flag of ["--pull=never", "--network=none", "--log-driver=none", "--cap-drop=ALL", "agent.owner=codex", "https_proxy="]) {
    assert.ok(create.includes(flag), flag);
  }
  assert.deepEqual(create.slice(-4), ["--entrypoint", "node", id("1"), "--version"]);
  assert.equal(p.calls.filter(({ args }) => args[0] === "create").length, 1);
  const [{ options }] = p.calls.filter(({ args }) => args[0] === "start");
  assert.equal(options.timeout, 10000); assert.equal(options.maxStdoutBytes, 4096);
  assert.ok(p.calls.filter(({ args }) => args[0] === "rm").every(({ options }) => options.cleanup === true));

  const nativeOnly = probeDocker();
  const native = await nativeOnly.capture({ ...summary, options: { apps: ["corten"] } });
  assert.deepEqual(native.apps, { corten: fixture.apps.corten });
  assert.equal(nativeOnly.calls.length, 0);
});

test("a different image is not started; failed attach classifies without keeping its output", async () => {
  const mismatch = probeDocker({ otherImage: true });
  assert.equal((await mismatch.capture()).apps.nextjs.observation.reason, "unbound-image");
  assert.equal(mismatch.calls.some(({ args }) => args[0] === "start"), false);
  assert.equal(mismatch.exists(), false);

  const failed = probeDocker({ attachError: Object.assign(new Error("PrivateCanary"), { exit: { expired: true } }) });
  const receipt = await failed.capture();
  assert.equal(receipt.apps.nextjs.observation.reason, "probe-deadline");
  assert.doesNotMatch(JSON.stringify(receipt), /PrivateCanary/);
  assert.equal(failed.exists(), false);
});

test("a late create is reconciled before returning; uncertain create or removal withholds the receipt", async () => {
  const late = probeDocker({ lateCreate: true });
  assert.equal((await late.capture()).apps.nextjs.observation.reason, "probe-failed");
  assert.equal(late.exists(), false);
  assert.ok(late.calls.some(({ args }) => args.includes("label=run.corten.marketplace.runtime.create=" + runId + "-1")));
  for (const p of [probeDocker({ missingCreate: true }), probeDocker({ failedRemoval: true })]) {
    await assert.rejects(p.capture(), { message: "Marketplace runtime probe cleanup unconfirmed" });
  }
});

test("an unconfirmed probe removal stops before another app starts, and teardown still runs", async () => {
  const p = probeDocker({ failedRemoval: true,
    attachError: Object.assign(new Error("PrivateCanary"), { exit: { expired: true } }) });
  const input = { ...summary, options: { apps: ["nextjs", "nuxt"] }, apps: {
    nextjs: summary.apps.nextjs, nuxt: { imageId: id("3") },
  } };
  await assert.rejects(p.capture(input), { message: "Marketplace runtime probe cleanup unconfirmed" });
  assert.equal(p.calls.filter(({ args }) => args[0] === "create").length, 1);
  assert.equal(p.calls.filter(({ args }) => args[0] === "start").length, 1);
  assert.ok(p.calls.filter(({ args }) => args[0] === "rm").length > 1, "teardown retries owned removal");
});

test("the next probe waits for an unacknowledged create to be reconciled", async () => {
  const input = { ...summary, options: { apps: ["nextjs", "nuxt"] }, apps: {
    nextjs: summary.apps.nextjs, nuxt: { imageId: id("3") },
  } };
  const late = probeDocker({ lateCreate: true });
  const receipt = await late.capture(input);
  const operations = late.calls.filter(({ args }) => ["create", "start", "rm"].includes(args[0]));
  assert.deepEqual(operations.map(({ args }) => args[0]), ["create", "rm", "create", "start", "rm"]);
  assert.equal(operations[1].args[3], late.containerId);
  assert.equal(receipt.apps.nextjs.observation.reason, "probe-failed");
  assert.equal(receipt.apps.nuxt.observation.status, "observed");
  assert.equal(late.exists(), false);

  const missing = probeDocker({ missingCreate: true });
  await assert.rejects(missing.capture(input), { message: "Marketplace runtime probe cleanup unconfirmed" });
  assert.equal(missing.calls.filter(({ args }) => args[0] === "create").length, 1);
  assert.equal(missing.calls.some(({ args }) => args[0] === "start"), false);
});
