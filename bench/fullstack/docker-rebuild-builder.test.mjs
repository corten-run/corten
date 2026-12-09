import assert from "node:assert/strict";
import test from "node:test";
import { runRebuildCommand, withRebuildBuilder } from "./docker-rebuild-builder.mjs";

test("accepts both output streams only after the rebuild command completes", () => {
  assert.deepEqual(runRebuildCommand(process.execPath, ["-e", 'process.stdout.write("out"); process.stderr.write("err");'], 3000),
    { stdout: "out", stderr: "err" });
});

test("refuses partial rebuild output when the exited client left a pipe open", () => {
  const fixture = `
    const { spawn } = require("node:child_process");
    const writer = spawn(process.execPath, ["-e", ${JSON.stringify(`
      process.stdout.on("error", () => process.exit(0));
      setInterval(() => process.stdout.write("."), 50);
      setTimeout(() => process.exit(0), 4500);
    `)}], { detached: true, stdio: ["ignore", "inherit", "ignore"] });
    writer.unref();
    process.stdout.write("partial rebuild");
  `;
  const start = performance.now();
  assert.throws(() => runRebuildCommand(process.execPath, ["-e", fixture], 1000),
    (error) => error.cause?.code === "ETIMEDOUT" && /\npartial rebuild/.test(error.message));
  assert.ok(performance.now() - start < 3500, "returned before the fixture's own deadline");
});

test("bounds a rebuild client that handles SIGTERM without exiting", { skip: process.platform === "win32" }, () => {
  const fixture = 'process.on("SIGTERM", () => {}); process.stdout.write("ready"); setTimeout(() => {}, 4500);';
  const start = performance.now();
  assert.throws(() => runRebuildCommand(process.execPath, ["-e", fixture], 1000),
    (error) => error.cause?.code === "ETIMEDOUT" && /\nready/.test(error.message));
  assert.ok(performance.now() - start < 3500, "returned before the fixture's own deadline");
});

test("kept and imported builds get separate builders and never remove before creation", () => {
  const calls = [];
  const docker = (args) => calls.push(args);
  const run = (name) => { calls.push(["build", name]); return name; };
  const kept = withRebuildBuilder(docker, "1-4", 123, run);
  const imported = withRebuildBuilder(docker, "1-4", 123, run);
  assert.notEqual(kept, imported);
  assert.deepEqual(calls, [kept, imported].flatMap((name) => [
    ["buildx", "create", "--name", name, "--driver", "docker-container", "--driver-opt", "cpuset-cpus=1-4", "--driver-opt", "memory=123"],
    ["buildx", "inspect", "--bootstrap", name],
    ["build", name],
    ["buildx", "rm", "-f", name],
  ]));
});

test("an unacknowledged creation never bootstraps, builds, or removes by name", () => {
  const calls = [];
  const collision = new Error("builder exists");
  assert.throws(() => withRebuildBuilder((args) => {
    calls.push(args);
    throw collision;
  }, "1-4", 123, () => assert.fail("unconfirmed builder ran")), (error) => {
    assert.match(error.message, /creation unconfirmed; no removal attempted/);
    assert.equal(error.cause, collision);
    return true;
  });
  assert.deepEqual(calls.map((args) => args[1]), ["create"]);
});

test("a failed bootstrap still removes its acknowledged builder", () => {
  const calls = [];
  const denied = new Error("bootstrap timed out");
  assert.throws(() => withRebuildBuilder((args) => {
    calls.push(args);
    if (args[1] === "inspect") throw denied;
  }, "1-4", 123, () => assert.fail("builder did not boot")), (error) => {
    assert.match(error.message, /bootstrap failed/);
    assert.equal(error.cause, denied);
    return true;
  });
  assert.deepEqual(calls.map((args) => args[1]), ["create", "inspect", "rm"]);
  assert.equal(calls[1].at(-1), calls[0][3]);
  assert.equal(calls[2].at(-1), calls[0][3]);
});

test("failed removal prevents a successful return and preserves an earlier failure when present", () => {
  const primary = new Error("build failed");
  const refusal = new Error("remove timed out");
  for (const failed of [false, true]) {
    assert.throws(() => withRebuildBuilder((args) => {
      if (args[1] === "rm") throw refusal;
    }, "1-4", 123, () => {
      if (failed) throw primary;
      return "passed";
    }), (error) => {
      assert.match(error.message, /removal unconfirmed/);
      if (failed) {
        assert.match(error.message, /^build failed;/);
        assert.equal(error.cause, primary);
        assert.equal(error.errors[0], primary);
        assert.equal(error.errors[1].cause, refusal);
      } else {
        assert.equal(error.cause, refusal);
      }
      return true;
    });
  }
});
