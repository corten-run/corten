import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { captureLocalRuntime, runtimeObservationCli } from "./observe-runtime.mjs";
import { collectMixedRuntimeReceipt, verifyMixedRuntimeReceipt } from "./runtime-observations.mjs";

const commit = "a".repeat(40);
const imageId = "sha256:" + "b".repeat(64);
const otherImageId = "sha256:" + "c".repeat(64);

function round() {
  const built = { id: imageId, buildCommit: commit, buildDirty: "false" };
  return {
    schema: "mixed-native-run/v1", group: "mixed-production", round: "w7", runId: "mixed-w7-12345678",
    inventory: ["django", "fastapi", "corten", "spring"],
    options: { build: false, measure: false, apps: ["django", "fastapi", "corten"] },
    finishedAt: "2026-12-07T00:00:00.000Z", cleanupFailures: [],
    provenance: { commit, dirty: "", nativeSource: { kind: "checkout", commit, dirty: false } },
    apps: {
      django: { selected: true, image: built },
      fastapi: { selected: true },
      corten: { selected: true, image: { ...built, id: otherImageId } },
      spring: { selected: false },
    },
  };
}

test("Mixed observations probe only the selected, bound runtime image", async () => {
  const summary = round(), calls = [];
  const receipt = await collectMixedRuntimeReceipt(summary, (app, probe, source) => {
    calls.push([app, probe, source]);
    return "Python 3.15.2";
  });
  assert.deepEqual(calls, [["django", { image: imageId, argv: ["python", "--version"], timeout: 10_000, maxStdoutBytes: 4096 }, commit]]);
  assert.deepEqual(receipt, {
    schema: "mixed-native-runtime-observations/v1", group: "mixed-production", round: "w7", runId: "mixed-w7-12345678", commit,
    apps: {
      django: { imageId, observation: { status: "observed", imageId, engine: "python", version: "3.15.2" } },
      fastapi: { imageId: null, observation: { status: "unavailable", reason: "unbound-image" } },
      corten: { imageId: otherImageId, observation: { status: "unavailable", reason: "no-runtime-probe" } },
    },
  });
  assert.deepEqual(verifyMixedRuntimeReceipt(receipt, summary), receipt.apps);
});

test("Mixed observations do not persist unrecognized command output", async () => {
  const receipt = await collectMixedRuntimeReceipt(round(), () => "Python 3.15.2\nprivate output");
  assert.deepEqual(receipt.apps.django.observation, { status: "unavailable", reason: "unrecognized-version" });
  assert.ok(!JSON.stringify(receipt).includes("private output"));
});

test("Mixed capture validates the full selection and build binding before the first probe", async () => {
  for (const mutate of [
    s => { s.provenance.dirty = " M runner"; },
    s => { s.provenance.nativeSource.commit = "d".repeat(40); },
    s => { s.options.build = true; },
    s => { s.options.measure = true; },
    s => { delete s.finishedAt; },
    s => { s.cleanupFailures.push({ name: "owned-participant" }); },
    s => { s.options.apps.push("django"); },
    s => { s.apps.spring.selected = true; },
    s => { s.apps.corten.image.buildDirty = "true"; },
    s => { s.apps.corten.image.buildCommit = "d".repeat(40); },
    s => { s.apps.corten.image.id = "corten:mutable"; },
  ]) {
    const summary = round();
    mutate(summary);
    let calls = 0;
    await assert.rejects(collectMixedRuntimeReceipt(summary, () => { calls++; }), /Mixed runtime observation/);
    assert.equal(calls, 0);
  }
});

test("Mixed replay refuses transplanted, unbound or non-normalized observations", async () => {
  const summary = round();
  const receipt = await collectMixedRuntimeReceipt(summary, () => "Python 3.15.2");
  assert.throws(() => verifyMixedRuntimeReceipt(receipt, { ...summary, runId: "mixed-w7-87654321" }),
    /Mixed runtime observation round or inventory differs/);
  for (const mutate of [
    r => { r.round = "w8"; },
    r => { r.commit = "d".repeat(40); },
    r => { r.apps.spring = r.apps.django; },
    r => { delete r.apps.corten; },
    r => { r.apps.django.imageId = otherImageId; },
    r => { r.apps.django.observation.imageId = otherImageId; },
    r => { r.apps.django.observation.raw = "private output"; },
    r => { r.apps.django.observation.engine = "ruby"; },
    r => { r.apps.fastapi.observation = { status: "observed", imageId: null, engine: "python", version: "3.15.2" }; },
    r => { r.apps.fastapi.observation.reason = "probe-failed"; },
  ]) {
    const changed = structuredClone(receipt);
    mutate(changed);
    assert.throws(() => verifyMixedRuntimeReceipt(changed, summary), /Mixed runtime observation/);
  }
});

function dockerFixture({ buildCommit = commit, preStartImage = imageId, refuseRemove = false,
  foreign = false, lateCreate = false } = {}) {
  const id = "e".repeat(64), calls = [];
  let present = false, labels, started = false;
  async function docker(argv, options) {
    calls.push([argv, options]);
    if (argv[0] === "image") {
      assert.deepEqual(argv, ["image", "inspect", imageId]);
      return JSON.stringify([{ Id: imageId, Config: { Labels: {
        "run.corten.marketplace.commit": buildCommit, "run.corten.marketplace.dirty": "false",
      } } }]);
    }
    if (argv[0] === "create") {
      assert.ok(!present);
      present = true;
      labels = Object.fromEntries(argv.flatMap((arg, i) => arg === "--label" ? [argv[i + 1].split("=")] : []));
      if (foreign) labels["run.corten.mixed-production.runtime-probe"] = "another-owner";
      if (lateCreate) throw new Error("private create message");
      return id;
    }
    if (argv[0] === "container" && argv[1] === "inspect") {
      assert.ok(present);
      assert.equal(argv[2], id);
      return JSON.stringify([{ Id: id, Image: preStartImage, Config: { Labels: labels },
        State: started ? { Status: "exited", ExitCode: 0 } : { Status: "created" } }]);
    }
    if (argv[0] === "start") {
      assert.ok(present);
      assert.deepEqual(argv, ["start", "-a", id]);
      started = true;
      return "Python 3.15.2";
    }
    if (argv[0] === "ps") return present ? id : "";
    if (argv[0] === "network" && argv[1] === "ls") return "";
    if (argv[0] === "rm") {
      assert.deepEqual(argv, ["rm", "-f", "-v", id]);
      assert.equal(options.cleanup, true);
      if (refuseRemove) throw new Error("private remove message");
      present = false;
      return id;
    }
    assert.fail("unexpected Docker operation");
  }
  return { calls, docker, get present() { return present; } };
}

test("local capture uses a bounded, offline version-only start and cleans up its exact ID", async () => {
  const fixture = dockerFixture();
  const receipt = await captureLocalRuntime(round(), fixture.docker);
  assert.equal(receipt.apps.django.observation.version, "3.15.2");
  const [[create, createOptions]] = fixture.calls.filter(([argv]) => argv[0] === "create");
  for (const flag of ["--pull=never", "--network=none", "--no-healthcheck", "--log-driver=none", "--cap-drop=ALL",
    "--security-opt=no-new-privileges", "agent.owner=codex", "HTTP_PROXY=", "https_proxy="]) assert.ok(create.includes(flag));
  assert.deepEqual(create.slice(-4), ["--entrypoint", "python", imageId, "--version"]);
  assert.ok(createOptions.timeout <= 5_000);
  const [[, startOptions]] = fixture.calls.filter(([argv]) => argv[0] === "start");
  assert.ok(startOptions.timeout <= 10_000);
  assert.equal(startOptions.maxStdoutBytes, 4096);
  assert.equal(fixture.present, false);
});

test("local capture refuses an unrelated image before create and a mismatched participant before start", async () => {
  const mismatch = dockerFixture({ buildCommit: "d".repeat(40) });
  const receipt = await captureLocalRuntime(round(), mismatch.docker);
  assert.deepEqual(receipt.apps.django.observation, { status: "unavailable", reason: "unbound-image" });
  assert.deepEqual(mismatch.calls.map(([argv]) => argv[0]), ["image"]);
  const wrong = dockerFixture({ preStartImage: otherImageId });
  const participant = await captureLocalRuntime(round(), wrong.docker);
  assert.deepEqual(participant.apps.django.observation, { status: "unavailable", reason: "unbound-image" });
  assert.ok(!wrong.calls.some(([argv]) => argv[0] === "start"));
  assert.equal(wrong.present, false);
});

test("local capture reconciles a late owned create but refuses to start or delete a foreign container", async () => {
  const late = dockerFixture({ lateCreate: true });
  const receipt = await captureLocalRuntime(round(), late.docker);
  assert.deepEqual(receipt.apps.django.observation, { status: "unavailable", reason: "probe-failed" });
  assert.equal(late.present, false);
  assert.ok(!late.calls.some(([argv]) => argv[0] === "start"));
  const foreign = dockerFixture({ foreign: true });
  await assert.rejects(captureLocalRuntime(round(), foreign.docker), /cleanup unconfirmed/);
  assert.ok(!foreign.calls.some(([argv]) => argv[0] === "start" || argv[0] === "rm"));
});

test("absence on a replacement daemon at the same address cannot confirm probe removal", async () => {
  const original = dockerFixture(), cleanup = [];
  await assert.rejects(captureLocalRuntime(round(), (argv, opts) => {
    if (!opts.cleanup) return original.docker(argv, opts);
    cleanup.push(argv);
    assert.ok(argv[0] === "ps" || argv[0] === "network" && argv[1] === "ls");
    return "";
  }), /cleanup unconfirmed/);
  assert.ok(cleanup.length > 0);
  assert.equal(original.present, true);
});

test("the standalone CLI saves one sidecar, verifies without Docker, and does not overwrite", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "mixed-runtime-test-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const folder = join(dir, "w7"), summary = JSON.stringify(round());
  mkdirSync(folder);
  const source = join(folder, "summary.json"), receipt = join(folder, "runtime-observations.json");
  writeFileSync(source, summary);
  const windowsPipe = "npipe:////./pipe/corten-test", linuxSocket = "unix:///run/docker-corten-test.sock";
  const failed = dockerFixture({ refuseRemove: true });
  const io = (fixture, endpoint = windowsPipe) => ({ command(binary, args, opts) {
    assert.equal(binary, "docker");
    if (args[0] === "context") return endpoint;
    assert.deepEqual(args.slice(0, 2), ["--host", endpoint]);
    return fixture.docker(args.slice(2), opts);
  } });
  const remote = dockerFixture();
  await assert.rejects(runtimeObservationCli(["w7"], { folderRoot: dir, io: io(remote, "ssh://example.invalid") }),
    /local Docker endpoint/);
  assert.equal(remote.calls.length, 0);
  await assert.rejects(runtimeObservationCli(["w7"], { folderRoot: dir, io: io(failed) }), /cleanup unconfirmed/);
  assert.equal(existsSync(receipt), false);
  const interrupted = dockerFixture();
  const signal = io(interrupted);
  Object.defineProperty(signal, "interrupted", { get: () => interrupted.calls.some(([argv]) => argv[0] === "start") });
  await assert.rejects(runtimeObservationCli(["w7"], { folderRoot: dir, io: signal }), /interrupted/);
  assert.equal(interrupted.present, false);
  assert.equal(existsSync(receipt), false);
  const changed = dockerFixture(), replacement = JSON.stringify({ ...round(), runId: "mixed-w7-87654321" });
  const readChanged = io(changed);
  await assert.rejects(runtimeObservationCli(["w7"], { folderRoot: dir, io: { command(binary, args, opts) {
    if (args[2] === "start") writeFileSync(source, replacement);
    return readChanged.command(binary, args, opts);
  } } }), /summary changed during capture/);
  assert.equal(changed.present, false);
  assert.equal(readFileSync(source, "utf8"), replacement);
  assert.equal(existsSync(receipt), false);
  writeFileSync(source, summary);
  const fixture = dockerFixture();
  const extraDaemon = dockerFixture();
  let ambient = linuxSocket, resolutions = 0;
  await runtimeObservationCli(["w7"], { folderRoot: dir, io: { async command(binary, args, opts) {
    assert.equal(binary, "docker");
    if (args[0] === "context") { resolutions++; return ambient; }
    const host = args[0] === "--host" ? args[1] : ambient;
    const operation = args[0] === "--host" ? args.slice(2) : args;
    if (opts.cleanup) ambient = windowsPipe;
    return (host === linuxSocket ? fixture : extraDaemon).docker(operation, opts);
  } } });
  assert.equal(resolutions, 1);
  assert.equal(fixture.present, false);
  assert.equal(extraDaemon.calls.length, 0);
  const saved = readFileSync(receipt, "utf8");
  assert.equal(JSON.parse(saved).apps.django.observation.version, "3.15.2");
  assert.equal(readFileSync(source, "utf8"), summary);
  const noDocker = { command() { assert.fail("Docker not needed"); } };
  await runtimeObservationCli(["w7", "--verify"], { folderRoot: dir, io: noDocker });
  await assert.rejects(runtimeObservationCli(["w7"], { folderRoot: dir, io: noDocker }), /already exists/);
  assert.equal(readFileSync(receipt, "utf8"), saved);
  await assert.rejects(runtimeObservationCli(["../w7"], { folderRoot: dir, io: noDocker }), /local wN/);
});
