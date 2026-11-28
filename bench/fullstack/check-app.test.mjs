import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";

// Run the CLI, including its synchronous exit hook, with no Docker or network access.
async function fake(mode) {
  const { default: child } = await import("node:child_process");
  const { syncBuiltinESMExports } = await import("node:module");
  const ids = ["a".repeat(64), "b".repeat(64)];
  const labels = new Map();
  let index = 0, checking = false;
  if (mode.startsWith("unready")) {
    let now = 0;
    Date.now = () => (now += 120_001);
  }
  const result = (status, stdout = "") => ({ status, stdout, stderr: "" });
  child.spawnSync = (cmd, args, options) => {
    if (cmd === "node") { checking = true; return result(mode === "bad-parity" ? 1 : 0); }
    if (cmd !== "docker" || !options.timeout) throw Error("unbounded or unexpected command");
    const op = args[0], id = args.at(-1);
    console.log("call " + JSON.stringify([op, id]));
    if (op === "network") return result(0);
    if (op === "create") {
      const slot = index++;
      if (mode === "missing-docker") return { status: null, stdout: null, stderr: null, error: { code: "ENOENT" } };
      if (mode === "collision" && slot === 1) return { ...result(125), stderr: "Container name privateCanary already in use" };
      if (mode === "unacknowledged") return result(0, "fsw-corten");
      const label = args[args.indexOf("--label") + 1];
      if (!/^run\.corten\.fullstack\.review=.+$/.test(label)) throw Error("missing owner label");
      labels.set(ids[slot], label.split("=")[1]);
      return result(0, ids[slot]);
    }
    if (!ids.includes(id)) throw Error("operation without a full ID");
    if (op === "container" && args[1] === "inspect") {
      if (mode === "unready-foreign" && index === 2 && id === ids[0]) return result(0, id + " different-owner");
      if (mode === "replacement" && checking && id === ids[0]) return result(1);
      if ((mode === "foreign" || mode === "foreign-keep") && id === ids[0]) return result(0, id + " different-owner");
      if (mode === "wrong-id" && id === ids[0]) return result(0, ids[1] + " " + labels.get(id));
      return result(0, id + " " + labels.get(id));
    }
    if (op === "start") return mode === "failed-start" ? { ...result(1), stderr: "privateCanary: port is already allocated" } : result(0);
    if (op === "logs") return mode === "unready-log-error"
      ? { ...result(1), stderr: "privateDaemonCanary" } : result(0, "privateAppCanary");
    if (op === "rm" && args.join(" ") === "rm -f -v " + id) return result(mode === "failed-remove" ? 1 : 0);
    throw Error("unexpected Docker operation");
  };
  syncBuiltinESMExports();
  globalThis.fetch = async (url) => {
    const path = new URL(url).pathname;
    if (path.includes("does-not-exist")) return new Response("", { status: 404 });
    if (path.startsWith("/api/")) return Response.json({});
    return new Response('<a href="/items/item_5">item</a>');
  };
  process.argv = ["node", "check-app.mjs", "nuxt", "corten", ...(mode.endsWith("keep") ? ["keep"] : [])];
  delete process.env.BENCH_APPS;
  delete process.env.BENCH_TIER;
  await import(process.env.CHECK_APP);
}

for (const [mode, code, removed] of [
  ["normal", 0, [0, 1]], ["keep", 0, []], ["collision", 1, [0]], ["replacement", 1, [1]],
  ["unacknowledged", 1, []], ["missing-docker", 1, []], ["foreign", 1, []], ["wrong-id", 1, []], ["failed-start", 1, [0]],
  ["failed-remove", 1, [0, 1]], ["bad-parity", 1, [0, 1]], ["unready", 1, [0, 1]], ["unready-foreign", 1, [1]],
  ["unready-log-error", 1, [0, 1]], ["unready-keep", 1, []],
  ["foreign-keep", 1, []],
]) {
  test("fullstack app review containers: " + mode, () => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", `await (${fake})(${JSON.stringify(mode)})`], {
      encoding: "utf8", timeout: 10_000, env: { ...process.env, CHECK_APP: new URL("check-app.mjs", import.meta.url).href },
    });
    assert.equal(r.status, code, r.stdout + r.stderr);
    const calls = r.stdout.split(/\r?\n/).filter(l => l.startsWith("call ")).map(l => JSON.parse(l.slice(5)));
    const ids = ["a".repeat(64), "b".repeat(64)];
    assert.deepEqual(calls.filter(([op]) => op === "rm").map(([, id]) => id), removed.map(i => ids[i]));
    if (["unacknowledged", "foreign", "wrong-id"].includes(mode)) assert.ok(!calls.some(([op]) => op === "start"));
    if (mode === "replacement" || mode === "failed-remove") assert.match(r.stderr, /removal not confirmed/);
    if (mode === "collision" || mode === "unacknowledged") assert.match(r.stderr, /create not acknowledged/);
    if (mode === "collision") assert.match(r.stderr, /container name already in use/);
    if (mode === "wrong-id" || mode === "foreign") assert.match(r.stderr, /ownership not confirmed; start refused/);
    if (mode === "missing-docker") assert.match(r.stderr, /Docker executable not found/);
    if (mode === "failed-start") assert.match(r.stderr, /host port already in use/);
    assert.doesNotMatch(r.stderr, /privateCanary/);
    assert.doesNotMatch(r.stdout + r.stderr, /private(?:App|Daemon)Canary/);
    assert.ok(!calls.some(([op]) => op === "logs"));
    if (mode.startsWith("unready")) assert.match(r.stderr, /did not answer in 120 s/);
    if (mode === "unready-keep") assert.ok(r.stderr.includes("docker logs " + ids[0]));
    if (mode.endsWith("keep")) assert.match(r.stderr, /keep: inspect containers with label run\.corten\.fullstack\.review=[0-9a-f-]+/);
    if (code === 0 || mode === "failed-remove") assert.match(r.stdout, /parity checks passed/);
    if (mode === "failed-remove") assert.doesNotMatch(r.stdout, /all passed/);
  });
}
