import assert from "node:assert/strict";
import test from "node:test";
import { rebuildDockerOutput, runRebuildCommand, withRebuildBuilder } from "./docker-rebuild-builder.mjs";

test("accepts both output streams only after the rebuild command completes", () => {
  assert.deepEqual(runRebuildCommand(process.execPath, ["-e", 'process.stdout.write("out"); process.stderr.write("err");'], 3000),
    { stdout: "out", stderr: "err" });
});

test("a partial Docker inventory with warnings never counts as proof of absence", () => {
  for (const kind of ["container", "volume"]) for (const action of ["ls", "inspect"]) {
    assert.throws(() => rebuildDockerOutput([kind, action], { stdout: "", stderr: "UntrustedWarningCanary" }),
      { message: "Docker resource query returned warnings" });
  }
  assert.equal(rebuildDockerOutput(["volume", "ls"], { stdout: "", stderr: "" }), "");
  assert.equal(rebuildDockerOutput(["buildx", "build"], { stdout: "output", stderr: "progress" }), "outputprogress");
});
test("refuses partial rebuild output when the exited client left a pipe open", () => {
  const fixture = `
    const { spawn } = require("node:child_process");
    require("node:fs").writeSync(1, "partial rebuild");
    const writer = spawn(process.execPath, ["-e", ${JSON.stringify(`
      process.stdout.on("error", () => process.exit(0));
      setInterval(() => process.stdout.write("."), 50);
      setTimeout(() => process.exit(0), 4500);
    `)}], { detached: true, stdio: ["ignore", "inherit", "ignore"] });
    writer.unref();
  `;
  const start = performance.now();
  assert.throws(() => runRebuildCommand(process.execPath, ["-e", fixture], 1500),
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

const id = "a".repeat(64), foreign = "b".repeat(64);
const endpoint = "unix:///fixture.sock";

function engine(hooks = {}) {
  const calls = [], state = { name: "", containerName: "", volumeName: "", volume: null, node: null, owner: "" };
  const docker = (args, timeout) => {
    calls.push(args);
    const [kind, action] = args, key = `${kind} ${action}`;
    if (kind !== "buildx") assert.equal(timeout, 30_000);
    if (hooks[key]) return hooks[key](state, args);
    switch (key) {
      case "buildx create": {
        state.name = args[3];
        state.containerName = `/buildx_buildkit_${state.name}0`;
        state.volumeName = `${state.containerName.slice(1)}_state`;
        state.owner = args.at(-2).split("=")[1];
        assert.deepEqual(args.slice(2), ["--name", state.name, "--driver", "docker-container",
          "--driver-opt", "cpuset-cpus=1-4", "--driver-opt", "memory=123", "--driver-opt", `env.CORTEN_REBUILD_OWNER=${state.owner}`, endpoint]);
        return state.name;
      }
      case "volume create":
        assert.deepEqual(args.slice(2), ["--driver", "local", "--label", `org.corten.rebuild.owner=${state.owner}`, state.volumeName]);
        state.volume = { Name: state.volumeName, Driver: "local", Scope: "local", CreatedAt: "2026-12-09T03:00:00Z", Labels: { "org.corten.rebuild.owner": state.owner } };
        return state.volumeName;
      case "buildx inspect":
        assert.deepEqual(args.slice(2), ["--bootstrap", state.name]);
        state.node = { Id: id, Name: state.containerName, State: { Running: true, StartedAt: "2026-12-09T03:00:00.123456789Z" },
          Config: { Env: [`CORTEN_REBUILD_OWNER=${state.owner}`] },
          Mounts: [{ Destination: "/var/lib/buildkit", Type: "volume", Name: state.volumeName }] };
        return "";
      case "container ls": {
        const filter = args[args.indexOf("--filter") + 1];
        if (!state.node) return "";
        return filter === `id=${state.node.Id}` || filter === `name=^${state.node.Name}$` ? state.node.Id : "";
      }
      case "volume ls":
        return state.volume ? state.volumeName : "";
      case "volume inspect":
        assert.equal(args.at(-1), state.volumeName);
        return JSON.stringify(state.volume);
      case "container inspect":
        assert.equal(args.at(-1), state.node.Id);
        return JSON.stringify(state.node);
      case "container rm":
        assert.deepEqual(args.slice(2), ["--force", "--volumes", id]);
        state.node = null;
        return id;
      case "volume rm":
        assert.deepEqual(args.slice(2), [state.volumeName]);
        state.volume = null;
        return state.volumeName;
      default: return assert.fail(`unexpected command ${key}`);
    }
  };
  return { calls, state, with: (run, savePlan = () => {}, verify = () => {}) =>
    withRebuildBuilder(docker, { endpoint, verify }, "1-4", 123, savePlan, run) };
}
const removals = (calls) => calls.filter((args) => args[1] === "rm").map((args) => args[0]);
const forbiddenBuild = () => assert.fail("builder did not prove its ownership");

test("kept and imported builds get separate registrations, owned nodes and state volumes", () => {
  const positive = () => {
    const f = engine();
    const name = f.with((builder) => {
      assert.equal(builder.id, id);
      builder.verify();
      return builder.name;
    });
    assert.equal(f.state.node, null);
    assert.equal(f.state.volume, null);
    assert.deepEqual(removals(f.calls), ["container", "volume"]);
    return name;
  };
  assert.notEqual(positive(), positive());
});

test("a name collision or unacknowledged registration never bootstraps or deletes", () => {
  const collision = engine({ "container ls": () => foreign });
  assert.throws(() => collision.with(forbiddenBuild), /preflight refused before registration/);
  assert.deepEqual(collision.calls.map((args) => args.slice(0, 2)), [["container", "ls"]]);
  const missing = engine({ "buildx create": () => { throw new Error("registration timed out"); } });
  assert.throws(() => missing.with(forbiddenBuild), /creation unconfirmed/);
  assert.deepEqual(removals(missing.calls), []);
  assert.equal(missing.calls.at(-1)[1], "create");
});

test("a refused plan save cannot register or create a daemon resource", () => {
  const f = engine();
  assert.throws(() => f.with(forbiddenBuild, () => { throw new Error("note write failed"); }), /builder note save unconfirmed; no registration attempted/);
  assert.deepEqual(f.calls.map((args) => args.slice(0, 2)), [["container", "ls"], ["volume", "ls"]]);
});

test("a duplicate or foreign state volume never reaches bootstrap or removal", () => {
  const malformed = engine({ "volume ls": () => "repeated\nrepeated" });
  assert.throws(() => malformed.with(forbiddenBuild), /preflight refused before registration/);
  assert.ok(!malformed.calls.some(([kind]) => kind === "buildx"));
  for (const changes of [{ Labels: {} }, { Driver: "foreign-driver" }, { Scope: "global" }]) {
    const changed = engine({ "volume inspect": ({ volume }) => JSON.stringify({ ...volume, ...changes }) });
    assert.throws(() => changed.with(forbiddenBuild), /ownership unconfirmed/);
    assert.ok(!changed.calls.some(([kind, action]) => kind === "buildx" && action === "inspect"));
    assert.deepEqual(removals(changed.calls), []);
  }
});

test("unconfirmed bootstrap retains daemon resources for operator cleanup", () => {
  const f = engine({ "buildx inspect": () => { throw new Error("bootstrap timed out"); } });
  assert.throws(() => f.with(forbiddenBuild), /daemon resources retained/);
  assert.ok(f.state.volume);
  assert.deepEqual(removals(f.calls), []);
});

test("a name taken or an Engine replaced while state is created never reaches bootstrap", () => {
  const created = (state) => {
    state.volume = { Name: state.volumeName, Driver: "local", Scope: "local", CreatedAt: "2026-12-09T03:00:00Z",
      Labels: { "org.corten.rebuild.owner": state.owner } };
    return state.volumeName;
  };
  const taken = engine({ "volume create": (state) => {
    state.node = { Id: foreign, Name: state.containerName };
    return created(state);
  } });
  assert.throws(() => taken.with(forbiddenBuild), /bootstrap or ownership unconfirmed; daemon resources retained/);
  const replaced = engine({ "volume create": created });
  assert.throws(() => replaced.with(forbiddenBuild, () => {}, () => {
    if (replaced.state.volume) throw new Error("fixture Engine replaced");
  }), /bootstrap or ownership unconfirmed; daemon resources retained/);
  for (const f of [taken, replaced]) {
    assert.ok(!f.calls.some(([kind, action]) => kind === "buildx" && action === "inspect"));
    assert.deepEqual(removals(f.calls), []);
    assert.ok(f.state.volume);
  }
});

test("wrong mount or marker refuses the build and never deletes a daemon resource", () => {
  for (const changes of [{ Config: { Env: ["CORTEN_REBUILD_OWNER=unrelated"] } }, { Mounts: [] }]) {
    const f = engine({ "container inspect": ({ node }) => JSON.stringify({ ...node, ...changes }) });
    assert.throws(() => f.with(forbiddenBuild), /ownership unconfirmed/);
    assert.deepEqual(removals(f.calls), []);
  }
});

test("uses no replacement container for measurement or cleanup", () => {
  const f = engine();
  assert.throws(() => f.with((builder) => {
    f.state.node.Id = foreign;
    builder.verify();
  }), { message: /^builder container changed; .*removal unconfirmed/ });
  assert.deepEqual(removals(f.calls), []);
  assert.equal(f.state.node.Id, foreign);
  assert.ok(f.state.volume);
});

test("a missing node does not hide retained state, and a rebound state is not removed", () => {
  const owned = engine();
  owned.with(() => { owned.state.node = null; });
  assert.deepEqual(removals(owned.calls), ["volume"]);
  const changed = engine();
  assert.throws(() => changed.with(() => {
    changed.state.node = null;
    changed.state.volume.Labels = {};
  }), /removal unconfirmed/);
  assert.deepEqual(removals(changed.calls), []);
  const renamed = engine();
  assert.throws(() => renamed.with(() => { renamed.state.node.Name = "/renamed"; }), /removal unconfirmed/);
  assert.deepEqual(removals(renamed.calls), []);
});

test("an unconfirmed daemon removal prevents success and preserves the first failure", () => {
  const primary = new Error("build failed");
  const refusal = new Error("remove timed out");
  const f = engine({ "container rm": () => { throw refusal; } });
  assert.throws(() => f.with(() => { throw primary; }), (error) => {
    assert.match(error.message, /^build failed; .*removal unconfirmed/);
    assert.equal(error.cause, primary);
    assert.equal(error.errors[0], primary);
    assert.equal(error.errors[1].cause.cause, refusal);
    return true;
  });
  for (const key of ["container rm", "volume rm"]) {
    const stillPresent = engine({ [key]: () => "acknowledged" });
    assert.throws(() => stillPresent.with(() => "passed"), /removal unconfirmed/);
    assert.ok(stillPresent.state.volume);
  }
});
