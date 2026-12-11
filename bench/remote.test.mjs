import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { resolve, sep } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { destroy, job, oldIds, options, plan, run, transport } from "./remote.mjs";

const sha = "0".repeat(40);
const at = new Date("2026-12-10T01:02:03.456Z");
const repo = fileURLToPath(new URL("..", import.meta.url));
const cases = [
  ["json-api", "json-api", "c-32", "j1", "/repo/bench/json-api/results/j1", "summary.json"],
  ["catalog-page", "catalog", "c-32", "c1", "/repo/bench/catalog/results/c1", "summary.json"],
  ["localized-marketplace", "marketplace", "c-8", "w1", "/repo/bench/marketplace/results/w1", "summary.json"],
  ["fullstack-browser", "fullstack-browser", "c-8", "w1", "/results", "summary.json"],
  ["live-delivery", "live", "c-8", "remote", "/repo/bench/live/results/parity/remote", "coverage.json"],
  ["recoverable-live", "recoverable-live", "c-8", "remote", "/repo/bench/recoverable-live/results/remote", "coverage.json"],
  ["mixed-production", "mixed-production", "c-8", "w1", "/repo/bench/mixed-production/results/w1", "summary.json"],
  ["hardening", "hardening", "c-8", "remote", "/repo/bench/hardening/results/remote", "summary.json"],
  ["client-heavy", "client-heavy", "c-8", "remote", "/results", "result.json"],
];

test("every group selects its standalone entry point, round, placement and result directory", () => {
  for (const [group, dir, size, round, result, summary] of cases) {
    const p = plan(options(["--group", group]), sha, at, "12345678");
    const path = `/root/corten-bench${result}`;
    assert.deepEqual(p.run.slice(p.run.indexOf("node"), p.run.indexOf("node") + 3), ["node", `bench/${dir}/run.mjs`, round]);
    assert.deepEqual([p.size, p.region, p.result, p.summary], [size, "sfo2", path, summary]);
    assert.match(p.output, new RegExp(`^bench/results-remote/2026-12-10T010203-456Z-${group}-0{10}$`));
    assert.equal(p.run.includes("--out"), result === "/results" || group === "hardening");
    assert.equal(p.run.includes("--build"), group !== "client-heavy");
    const wire = transport(p, "192.0.2.10");
    assert.match(wire.pack.at(-1), new RegExp(`^tar -czf /root/corten-bench/results\\.tgz -C '${path}' \\.$`));
    assert.deepEqual(wire.results.slice(-2), ["root@192.0.2.10:/root/corten-bench/results.tgz", `${p.output}/.upload/results.tgz`]);
    assert.deepEqual(wire.unpack, ["tar", "-xzf", `${p.output}/.upload/results.tgz`, "-C", `${p.output}/results`]);
    assert.match(wire.start.at(-1), /^nohup bash .*run\.log.*&$/);
  }
});

test("explicit layout overrides, timed groups and safe passthrough", () => {
  const p = plan(options(["--group", "json-api", "--size", "c-16", "--region", "sfo3"]), sha, at);
  assert.deepEqual(p.run.slice(0, 5), ["env", "JSON_API_APP_CPUS=1", "JSON_API_API_CPUS=2-3",
    "JSON_API_LOAD_LAYOUT=json-c16-generator-v1", "JSON_API_LOAD_CPUS=4-15"]);
  assert.equal(p.region, "sfo3");
  assert.ok(!p.run.includes("--check-only"));
  assert.deepEqual(plan(options(["--group", "catalog-page"]), sha, at).run.slice(0, 5), ["env", "CATALOG_APP_CPUS=1",
    "CATALOG_API_CPUS=2-3", "CATALOG_LOAD_LAYOUT=c32-generator-v1", "CATALOG_LOAD_CPUS=4-27"]);
  assert.ok(plan(options(["--group", "mixed-production"]), sha, at).run.includes("--measure"));
  assert.deepEqual(plan(options(["--group", "live-delivery"]), sha, at).run.slice(-3), ["--profile", "native-feed", "--measure"]);
  assert.throws(() => options(["--group", "json-api", "--receipts", "x.json"]), /Unknown option/);
  assert.throws(() => options(["--group", "hardening", "--", "--out", "/tmp/elsewhere"]), /output/);
  assert.throws(() => options(["--cleanup", "--age-hours", "0"]), /positive/);
});

test("dry-run prints SSH, SCP, create and exact-ID deletion without executing those programs", async (t) => {
  const log = t.mock.method(console, "log", () => {});
  for (const [group, layout] of [["json-api", "c-32"], ["fullstack-browser", "c-8"]]) {
    const o = options(["--group", group, "--ssh-key", "42", "--dry-run"]);
    await run(o, new AbortController().signal, ([bin, ...args]) => {
      assert.equal(bin, "git");
      assert.ok(args.includes("rev-parse"));
      return sha;
    });
    const out = log.mock.calls.map((call) => call.arguments[0]).join("\n");
    log.mock.resetCalls();
    assert.match(out, new RegExp(`'--size' '${layout}' '--region' 'sfo2' '--ssh-keys' '42'`));
    assert.match(out, /'--tag-name' 'corten-bench-remote'/);
    assert.match(out, /'ssh'.*nohup/);
    assert.match(out, /'scp'.*run\.log/);
    assert.match(out, /'delete' '<id>' '--force'\r?\n'doctl' 'compute' 'droplet' 'get' '<id>'/);
  }
});

for (const cancel of [false, true]) {
  test(cancel ? "Ctrl-C during create waits for the ID and cleans up without starting SSH" :
    "poll connection loss retries and preserves the runner's status and files before cleanup", async (t) => {
    const controller = new AbortController(), calls = [];
    const root = resolve(repo, "bench/results-remote"), rootExisted = existsSync(root);
    const start = "2026-12-10T01:02:03Z", end = "2026-12-10T01:03:04Z";
    let output, polls = 0, deleted = false;
    t.after(() => {
      if (output) rmSync(output, { recursive: true });
      if (!rootExisted && existsSync(root)) rmdirSync(root);
    });
    const invoke = async ([bin, ...args], opts) => {
      if (bin === "git") {
        if (args.includes("rev-parse")) return sha;
        if (args.includes("archive")) {
          const file = args.find((arg) => arg.startsWith("--output=")).slice("--output=".length);
          const selected = resolve(repo, file, "../..");
          assert.ok(selected.startsWith(root + sep));
          output = selected;
        }
        return "";
      }
      if (bin === "tar") {
        // The fake unpack stands in for the host's packed results archive.
        if (args[0] === "-xzf") writeFileSync(resolve(repo, args.at(-1), "summary.json"), "{}");
        return "";
      }
      calls.push(bin);
      if (bin === "doctl") {
        const [, , verb, name] = args;
        if (verb === "create") {
          assert.deepEqual(opts, { detached: true });
          if (cancel) controller.abort();
          return JSON.stringify([{ id: 7, name }]);
        }
        assert.equal(name, "7");
        if (verb === "delete") { deleted = true; return ""; }
        assert.equal(verb, "get");
        if (deleted) throw Object.assign(new Error("gone"), { stderr: "GET https://api.digitalocean.com/v2/droplets/7: 404" });
        return JSON.stringify([{ id: 7, status: "active", networks: { v4: [{ type: "public", ip_address: "192.0.2.1" }] } }]);
      }
      if (bin === "ssh" && args.at(-1).includes("then cat")) {
        if (++polls === 1) throw Object.assign(new Error("disconnected"), { code: 255 });
        return `1 ${start} ${end}`;
      }
      if (bin === "scp") {
        const target = args.at(-1);
        if (target.endsWith("/run.log")) writeFileSync(resolve(repo, target), "output");
      }
      return "";
    };
    const result = run(options(["--group", "fullstack-browser", "--ssh-key", "42"]),
      controller.signal, invoke, async (ms) => assert.equal(ms, 30_000));
    if (cancel) {
      await assert.rejects(result, { name: "AbortError" });
      assert.ok(calls.every((call) => call === "doctl"));
    } else {
      assert.equal(await result, 1);
      assert.equal(polls, 2);
      const receipt = JSON.parse(readFileSync(resolve(output, "remote.json")));
      assert.deepEqual([receipt.startedAt, receipt.endedAt, receipt.exitCode, receipt.summary], [start, end, 1, "results/summary.json"]);
    }
    assert.ok(deleted);
    assert.ok(!existsSync(resolve(output, ".upload")));
  });
}

test("cleanup selects only old droplets with the exact tag", () => {
  const created_at = "2026-12-09T00:00:00Z", tags = ["corten-bench-remote"];
  assert.deepEqual(oldIds([{ id: 1, tags, created_at }, { id: 2, tags: ["corten-bench"], created_at },
    { id: 3, tags, created_at: at.toISOString() }, { id: 4, tags, created_at: "unknown" },
    { id: 5, tags: "corten-bench-remote-not", created_at }], +at), ["1"]);
});

test("retirement waits for a GET 404 naming the deleted ID, not a different ID or an auth error", async () => {
  const calls = [];
  const replies = [null, "GET https://api.digitalocean.com/v2/droplets/8: 404 (request id)",
    "GET https://api.digitalocean.com/v2/droplets/7: 401 (request id)",
    "GET https://api.digitalocean.com/v2/droplets/7: 404 (request id)"];
  await destroy({ context: "bench" }, "7", async (args) => {
    calls.push(args);
    const stderr = replies.shift();
    if (stderr) throw Object.assign(new Error("provider replied"), { stderr });
  }, async () => {});
  assert.equal(calls.length, 4);
  assert.deepEqual(calls[0], ["doctl", "--context", "bench", "compute", "droplet", "delete", "7", "--force"]);
  assert.ok(calls.slice(1).every((call) => call.slice(-4).join(" ") === "get 7 --output json"));
});

test("retirement reads doctl's JSON error, which --output json writes to stdout", async () => {
  // Shape observed from doctl for a deleted droplet: exit 1, empty stderr, JSON on stdout.
  const stdout = JSON.stringify({ errors: [{ detail:
    "GET https://api.digitalocean.com/v2/droplets/7: 404 (request \"r\") The resource you were accessing could not be found." }] });
  let gets = 0;
  await destroy({}, "7", async (args) => {
    if (args.includes("get")) { gets++; throw Object.assign(new Error("doctl failed (1)"), { stdout, stderr: "" }); }
  }, async () => { throw new Error("should not wait"); });
  assert.equal(gets, 1);
});
