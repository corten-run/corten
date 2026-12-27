import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { inspect } from "node:util";
import { assertSameEvidence, describeK6, ImagePinRefusal, k6Image, k6Platform, k6Provenance, k6Version, verifyK6Provenance, withoutLead } from "./load-tool.mjs";
import { leadSeconds, seriesOf, timedSeries } from "./load-lead.js";
import { readLoad } from "./catalog/contract.mjs";

const image = { Id: `sha256:${"a".repeat(64)}`, RepoDigests: [k6Image], Os: "linux", Architecture: "amd64" };
const versionOutput = "k6 v2.4.0 (commit/dd9395906d, go1.27.3, linux/amd64)";

test("the selected production release resolves to one platform and a verified executable", () => {
  assert.equal(k6Version, "2.4.0");
  assert.equal(k6Platform, "linux/amd64");
  assert.match(k6Image, /^grafana\/k6@sha256:[a-f0-9]{64}$/);
  assert.deepEqual(k6Provenance(image, versionOutput + "\n"), {
    image: k6Image, imageId: image.Id, repoDigests: [k6Image], platform: k6Platform, version: k6Version, versionOutput,
  });
  for (const changed of [{ Id: "latest" }, { Architecture: "arm64" }, { RepoDigests: [] }]) {
    assert.throws(() => k6Provenance({ ...image, ...changed }, versionOutput));
  }
  for (const output of ["", "k6 v2.3.0", "k6 v2.4.0-rc1", "other v2.4.0"]) assert.throws(() => k6Provenance(image, output));
});

test("resolution pulls a missing immutable image and probes its resolved ID without a network", async () => {
  const calls = [];
  let first = true;
  const tool = await describeK6(async (args) => {
    calls.push(args);
    if (args[0] === "image") { if (first) { first = false; throw new Error("missing"); } return JSON.stringify([image]); }
    return args[0] === "run" ? versionOutput : "pulled";
  }, ["--label", "test=owned"]);
  assert.equal(tool.imageId, image.Id);
  assert.deepEqual(calls, [["image", "inspect", k6Image], ["pull", k6Image], ["image", "inspect", k6Image],
    ["run", "--rm", "--network", "none", "--label", "test=owned", image.Id, "version"]]);
  await assert.rejects(describeK6(async () => { throw new Error("offline"); }), /offline/);
  await assert.rejects(describeK6(async (args) => args[0] === "image" ? JSON.stringify([image]) : "k6 v1.8.2"), /selected release/);
});

test("saved tool provenance replays the exact pin, platform and executable version", () => {
  const value = k6Provenance(image, versionOutput);
  verifyK6Provenance(value);
  for (const field of Object.keys(value)) {
    const absent = { ...value }; delete absent[field];
    assert.throws(() => verifyK6Provenance(absent), field);
  }
  for (const change of [{ version: "2.3.0" }, { versionOutput: "k6 v2.3.0" },
    { platform: "linux/arm64" }, { repoDigests: [] }, { extra: true }]) {
    assert.throws(() => verifyK6Provenance({ ...value, ...change }));
  }
});

test("a saved k6 image other than the pin is refused by the pin and hint, never by the saved text", () => {
  const value = k6Provenance(image, versionOutput), saved = "grafana/k6:SAVED-IMAGE-CANARY", commit = "c".repeat(40);
  verifyK6Provenance(value, { verb: "verify", commit });
  const changed = { ...value, image: saved };
  const pin = (message) => (e) => e instanceof ImagePinRefusal && e.code === "BENCH_IMAGE_PIN" && e.message === message && !inspect(e).includes(saved);
  assert.throws(() => verifyK6Provenance(changed, { verb: "verify", commit }),
    pin(`retained k6 image is not this checkout's pin ${k6Image}; verify from a checkout of the measured commit ${commit}`));
  assert.throws(() => verifyK6Provenance(changed, { verb: "verify", commit: `${saved} ${commit}` }),
    pin(`retained k6 image is not this checkout's pin ${k6Image}; verify from a checkout of its measured commit`), "an unchecked commit is not named");
  assert.throws(() => verifyK6Provenance(changed), pin(`retained k6 image is not this checkout's pin ${k6Image}`), "no replay, no hint");
});

test("a saved k6 provenance that differs other than by its pin is refused naming the field, never the saved text", () => {
  const value = k6Provenance(image, versionOutput), saved = "SAVED-TEXT-CANARY";
  for (const [change, field] of [[{ extra: saved }, "(unexpected field)"], [{ SAVEDKEYCANARY: 1 }, "(unexpected field)"], [{ [`${saved} key`]: 1 }, "(unexpected field)"],
    [{ imageId: saved }, "imageId"], [{ repoDigests: [saved] }, "repoDigests"], [{ versionOutput: `k6 v2.3.0 ${saved}` }, "versionOutput"],
    [{ versionOutput: ` ${versionOutput} ${saved}` }, "versionOutput"], [{ version: `2.4.0 ${saved}` }, "version"]]) {
    assert.throws(() => verifyK6Provenance({ ...value, ...change }, { verb: "verify", commit: "c".repeat(40) }), (e) => !(e instanceof ImagePinRefusal)
      && e.message === `retained k6 provenance differs at ${field}` && !inspect(e).includes(saved), field);
  }
  assertSameEvidence({ a: [1, { b: saved }] }, { a: [1, { b: saved }] }, "unused");
  assert.throws(() => assertSameEvidence({ a: { b: saved } }, { a: { b: "other" } }, "differs", "", ["a", "b"]), (e) => e.message === "differs at a.b" && !inspect(e).includes(saved));
  assert.throws(() => assertSameEvidence([saved], ["other"], "differs", "list"), (e) => e.message === "differs at list" && !inspect(e).includes(saved));
  assert.throws(() => assertSameEvidence({ a: undefined }, {}, "differs", "", ["a"]), (e) => e.message === "differs at a", "an absent field is not an undefined one");
});

test("a saved key is never printed, however field-like, even when both operands are saved", () => {
  const canary = "SAVEDKEYCANARY";
  const refused = (actual, expected, at, known = ["tool"]) => assert.throws(() => assertSameEvidence(actual, expected, "differs", "", known),
    (e) => e.message === `differs at ${at}` && !inspect(e).includes(canary), at);
  refused({ [canary]: 1 }, {}, "(unexpected field)");
  refused({}, { [canary]: 1 }, "(unexpected field)", []);
  refused({ [canary]: 1 }, { [canary]: 2 }, "(unnamed field)");
  refused({ tool: { [canary]: 1 } }, { tool: { [canary]: 2 } }, "tool.(unnamed field)");
  refused({ tool: { [canary]: { deeper: 1 } } }, { tool: {} }, "tool.(unexpected field)");
  refused({ a: { b: 1 } }, { a: { b: 2 } }, "(unnamed field)", []);
  assertSameEvidence({ [canary]: { b: 1 } }, { [canary]: { b: 1 } }, "unused");
  const provenance = k6Provenance(image, versionOutput);
  assert.throws(() => verifyK6Provenance({ ...provenance, [canary]: 1 }), (e) => e.message === "retained k6 provenance differs at (unexpected field)" && !inspect(e).includes(canary));
});

test("the counter and three group runners import the shared pin", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  for (const file of ["fullstack/count.mjs", "catalog/run.mjs", "marketplace/run.mjs", "json-api/contract.mjs"]) {
    const source = readFileSync(join(here, file), "utf8");
    assert.match(source, /(?:import|export) \{[^}]*k6Image[^}]*\} from "\.\.?\/load-tool.mjs"/);
    assert.doesNotMatch(source, /grafana\/k6:/);
  }
});

test("a closed phase is read as its timed scenario alone, with rates over the run less the lead-in", () => {
  // A 23 s run: 3 s of lead-in, whose 4 requests are in the whole-run series, then 200 timed ones.
  const saved = { root_group: { checks: {} }, metrics: {
    http_reqs: { count: 204, rate: 204 / 23 }, http_req_duration: { avg: 50, max: 3000 }, http_req_waiting: { avg: 50, max: 3000 },
    "http_req_duration{expected_response:true}": { avg: 50, max: 3000 }, http_req_failed: { passes: 5, fails: 199, value: 5 / 204 },
    iterations: { count: 203, rate: 203 / 23 }, iteration_duration: { avg: 50, max: 3000 }, data_sent: { count: 9, rate: 9 / 23 },
    vus_max: { value: 4, min: 4, max: 4 }, checks: { passes: 199, fails: 1, value: 199 / 200 }, catalog_successes: { count: 199, rate: 199 / 23 }, catalog_timeouts: { count: 0, rate: 0 },
    [seriesOf("http_reqs", "catalog")]: { count: 200, rate: 200 / 23 }, [seriesOf("http_req_duration", "catalog")]: { avg: 9, max: 20 },
    [seriesOf("http_req_failed", "catalog")]: { passes: 1, fails: 199, value: 1 / 200, thresholds: { "rate==0": true } },
    [seriesOf("iterations", "catalog")]: { count: 200, rate: 200 / 23 }, [seriesOf("iteration_duration", "catalog")]: { avg: 9, max: 20 },
    [seriesOf("dropped_iterations", "catalog")]: { count: 0, rate: 0 },
  } }, before = structuredClone(saved);
  const { metrics, root_group } = withoutLead(saved, "catalog");
  assert.deepEqual(saved, before, "the saved summary is not changed"); assert.equal(root_group, saved.root_group);
  assert.deepEqual(Object.keys(metrics).sort(), [...timedSeries, "vus_max", "checks", "catalog_successes", "catalog_timeouts"].sort());
  assert.equal(metrics.http_reqs.count, 200); assert.ok(Math.abs(metrics.http_reqs.rate - 10) < 1e-12);
  assert.ok(Math.abs(metrics.catalog_successes.rate - 199 / 20) < 1e-12);
  assert.deepEqual(metrics.http_req_duration, { avg: 9, max: 20 });
  assert.deepEqual(metrics.http_req_failed, { passes: 1, fails: 199, value: 1 / 200, thresholds: { "rate==0": true } });
  assert.deepEqual([metrics.dropped_iterations, metrics.catalog_timeouts, metrics.checks], [{ count: 0, rate: 0 }, { count: 0, rate: 0 }, saved.metrics.checks]);
  for (const name of timedSeries) {
    const missing = structuredClone(saved); delete missing.metrics[seriesOf(name, "catalog")];
    assert.throws(() => withoutLead(missing, "catalog"), new RegExp(`no timed ${name}`));
  }
  assert.throws(() => withoutLead(saved, "marketplace"), /no timed http_reqs/);
  const short = structuredClone(saved); short.metrics[seriesOf("http_reqs", "catalog")].rate = 200 / leadSeconds;
  assert.throws(() => withoutLead(short, "catalog"), /within the lead-in/);
  assert.throws(() => withoutLead(null, "catalog"), /metrics missing/);
});

// Explicit opt-in: short protocol/summary probes against a synthetic local HTTP server,
// not adapter qualification, a benchmark, or performance evidence.
test("actual pinned image runs the suites' load scripts with readable legacy summaries", { skip: process.env.K6_IMAGE_CHECK !== "1", timeout: 120_000 }, async () => {
  const labels = ["--label", "agent.owner=codex", "--label", "agent.task=corten-bench-refresh-load-tools"];
  const docker = (args, options = {}) => {
    const r = spawnSync("docker", args, { encoding: "utf8", timeout: options.timeout ?? 30_000, windowsHide: true });
    assert.equal(r.status, 0, r.error?.message ?? r.stderr);
    return r.stdout;
  };
  const tool = await describeK6(docker, labels);
  assert.equal(tool.version, k6Version);
  const dir = mkdtempSync(join(tmpdir(), "corten-load-tool-"));
  const bench = dirname(fileURLToPath(import.meta.url));
  const sockets = new Map(); // each connection's request paths
  const server = createServer((req, res) => { sockets.get(req.socket).push(req.url); res.setHeader("Content-Type", req.headers.accept === "application/json" ? "application/json" : "text/html"); res.end("{}"); });
  server.on("connection", (socket) => sockets.set(socket, []));
  await new Promise((resolve) => server.listen(0, "0.0.0.0", resolve));
  try {
    // Use async Docker clients while the server answers requests in this process.
    const { execFile } = await import("node:child_process");
    const base = `http://${process.platform === "linux" ? "127.0.0.1" : "host.docker.internal"}:${server.address().port}`;
    for (const [i, script] of ["fullstack/ssr-load.js", "catalog/load.js", "marketplace/load.js", "json-api/load.js"].entries()) {
      const args = ["run", "--rm", ...labels, ...(process.platform === "linux" ? ["--network", "host"] : []),
        "-v", `${bench}:/bench:ro`, "-v", `${dir}:/out`, "-e", `BASE=${base}`, "-e", "TARGET=json", "-e", "PAYLOAD=catalog-v1",
        "-e", "MODE=closed", "-e", "VUS=8", "-e", "DURATION=1s",
        ...(script === "marketplace/load.js" ? ["-e", "ACCEPT_ENCODING=gzip, deflate, br, zstd"] : ["-e", "LOCALE=en-US"]), tool.imageId,
        "run", "--quiet", "--summary-export", `/out/${i}.json`, `/bench/${script}`];
      sockets.clear();
      await new Promise((resolve, reject) => execFile("docker", args, { timeout: 30_000, windowsHide: true }, (error, stdout, stderr) => error ? reject(new Error(`${script}: ${error.message}\n${stderr}`)) : resolve(stdout)));
      const raw = JSON.parse(readFileSync(join(dir, `${i}.json`), "utf8"));
      const scenario = { "catalog/load.js": "catalog", "marketplace/load.js": "marketplace" }[script];
      const metrics = readLoad(scenario ? withoutLead(raw, scenario) : raw);
      if (scenario) {
        // The timed scenario runs on the lead-in's connections and opens none of its own.
        assert.equal(sockets.size, 8, script);
        for (const [first, ...timed] of sockets.values()) assert.ok(first === "/health/live" && timed.length > 0 && !timed.includes(first), script);
      }
      assert.ok(metrics.requests > 0, script);
      assert.equal(metrics.failed, 0, script);
      // The paired counter uses the flattened summary shape directly.
      assert.ok(raw.metrics.http_reqs.count > 0, script);
      assert.ok(Number.isFinite(raw.metrics.http_req_duration["p(99)"]), script);
    }
  } finally {
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
    rmSync(dir, { recursive: true, force: true });
  }
});
