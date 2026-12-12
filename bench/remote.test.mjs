import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { resolve, sep } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { command, destroy, job, oldIds, options, plan, run, transport } from "./remote.mjs";

import { options as clientHeavyOptions } from "./client-heavy/contract.mjs";

const sha = "0".repeat(40);
const apiError = (detail) => Object.assign(new Error("doctl failed"), { stdout: JSON.stringify({ errors: [{ detail }] }) });
const gone = (id) => apiError(`GET https://api.digitalocean.com/v2/droplets/${id}: 404 (request "r") The resource you were accessing could not be found.`);
const fakeClock = (t) => {
  t.mock.timers.enable({ apis: ["Date"], now: at });
  return async (ms) => t.mock.timers.tick(ms);
};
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
  ["hardening", "hardening", "c-8", "w1", "/repo/bench/hardening/results/w1", "summary.json"],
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
    assert.equal(p.run.includes("--pace-api-warmup"), group === "json-api");
    if (group === "client-heavy") {
      assert.deepEqual(p.run.slice(3), ["--profile", "client-heavy-comparison-v1", "--out", path]);
      assert.match(job(p), /'--profile' 'client-heavy-comparison-v1'/);
      assert.equal(clientHeavyOptions(p.run.slice(2)).invocation.effective.profile, "client-heavy-comparison-v1");
    }
    const wire = transport(p, "192.0.2.10");
    assert.match(wire.pack.at(-1), new RegExp(`^tar -czf /root/corten-bench/results\\.tgz -C '${path}' \\.$`));
    assert.deepEqual(wire.results.slice(-2), ["root@192.0.2.10:/root/corten-bench/results.tgz", `${p.output}/.upload/results.tgz`]);
    assert.deepEqual(wire.unpack, ["tar", "-xzf", `${p.output}/.upload/results.tgz`, "-C", `${p.output}/results`]);
    assert.match(wire.start.at(-1), /^nohup bash .*run\.log.*&$/);
  }
});

test("SSH uses independent connections and the guest reaps unresponsive clients", () => {
  const p = plan(options(["--group", "json-api"]), sha, at);
  const wire = transport(p, "192.0.2.10");
  for (const args of Object.values(wire).filter(([bin]) => bin === "ssh" || bin === "scp")) {
    for (const flag of ["ControlPath=none", "ServerAliveInterval=15", "ServerAliveCountMax=2"]) {
      assert.equal(args[args.indexOf(flag) - 1], "-o", flag);
    }
  }
  assert.ok(job(p).includes(String.raw`cloud-init status --wait
printf 'ClientAliveInterval 30\nClientAliveCountMax 2\n' > /etc/ssh/sshd_config.d/00-corten-bench.conf
/usr/sbin/sshd -t
systemctl reload ssh.service
`));
});

test("a command deadline kills the direct child and waits for it to close", async () => {
  await assert.rejects(command([process.execPath, "-e", "setTimeout(() => process.exit(13), 2_000)"],
    { timeout: 100 }), { message: /failed \(timeout\)$/, code: null, timedOut: true });
});

test("JSON API paces its warmups once, and not on a runner that predates the option", async (t) => {
  const count = (run) => run.filter((arg) => arg === "--pace-api-warmup").length;
  assert.equal(count(plan(options(["--group", "json-api"]), sha, at).run), 1);
  assert.equal(count(plan(options(["--group", "json-api", "--", "--pace-api-warmup"]), sha, at).run), 1);
  assert.equal(count(plan({ ...options(["--group", "json-api"]), paceApiWarmup: false }, sha, at).run), 0);
  const log = t.mock.method(console, "log", () => {});
  for (const supported of [true, false]) {
    await run(options(["--group", "json-api", "--ssh-key", "42", "--dry-run"]), new AbortController().signal,
      async ([bin, ...args]) => {
        assert.equal(bin, "git");
        if (args.includes("grep")) {
          assert.deepEqual(args.slice(-3), [sha, "--", "bench/json-api/contract.mjs"]);
          if (!supported) throw Object.assign(new Error("git failed (1)"), { code: 1 });
          return "";
        }
        return sha;
      });
    const out = log.mock.calls.map((call) => call.arguments[0]).join("\n");
    log.mock.resetCalls();
    assert.equal(out.includes("--pace-api-warmup"), supported);
  }
  const probe = (code) => async ([bin, ...args]) => {
    if (args.includes("grep")) throw Object.assign(new Error(`git failed (${code})`), { code });
    return sha;
  };
  await assert.rejects(run(options(["--group", "json-api", "--ssh-key", "42", "--dry-run"]),
    new AbortController().signal, probe(128)), { message: "git failed (128)" });
  await assert.rejects(run(options(["--group", "json-api", "--ssh-key", "42", "--dry-run", "--", "--pace-api-warmup"]),
    new AbortController().signal, probe(1)), { message: /not supported by the JSON API runner/ });
});

test("explicit layout overrides, timed groups and safe passthrough", () => {
  const p = plan(options(["--group", "json-api", "--size", "c-16", "--region", "sfo3"]), sha, at);
  assert.deepEqual(p.run.slice(0, 5), ["env", "JSON_API_APP_CPUS=1", "JSON_API_API_CPUS=2-3",
    "JSON_API_LOAD_LAYOUT=json-c16-generator-v1", "JSON_API_LOAD_CPUS=4-15"]);
  assert.ok(p.run.includes("--pace-api-warmup"));
  assert.equal(p.region, "sfo3");
  assert.ok(!p.run.includes("--check-only"));
  assert.deepEqual(plan(options(["--group", "catalog-page"]), sha, at).run.slice(0, 5), ["env", "CATALOG_APP_CPUS=1",
    "CATALOG_API_CPUS=2-3", "CATALOG_LOAD_LAYOUT=c32-generator-v1", "CATALOG_LOAD_CPUS=4-27"]);
  assert.deepEqual(plan(options(["--group", "mixed-production"]), sha, at).run, ["env", "MIXED_PRODUCTION_APP_CPUS=1",
    "MIXED_PRODUCTION_API_CPUS=2-3", "MIXED_PRODUCTION_LOAD_CPUS=4-7", "node", "bench/mixed-production/run.mjs", "w1", "--build", "--measure"]);
  assert.deepEqual(plan(options(["--group", "live-delivery"]), sha, at).run.slice(-3), ["--profile", "native-feed", "--measure"]);
  assert.throws(() => options(["--group", "json-api", "--receipts", "x.json"]), /Unknown option/);
  assert.throws(() => options(["--group", "hardening", "--", "--out", "/tmp/elsewhere"]), /output/);
  for (const args of [["--part", "1/2"], ["--part=1/2"]]) {
    assert.throws(() => options(["--group", "localized-marketplace", "--", ...args]), /complete group/);
  }
  assert.throws(() => options(["--cleanup", "--age-hours", "0"]), /positive/);
  assert.throws(() => options(["--cleanup", "--age-hours", "1", "--context", ""]), /context/);
  const client = ["--group", "client-heavy"];
  const explicit = plan(options([...client, "--", "--profile", "client-heavy-comparison-v1"]), sha, at);
  assert.deepEqual(explicit.run, plan(options(client), sha, at).run);
  assert.throws(() => options([...client, "--", "--profile", "other"]), /client-heavy-comparison-v1/);
});

test("dry-run prints SSH, SCP, create and exact-ID deletion without executing those programs", async (t) => {
  const log = t.mock.method(console, "log", () => {});
  for (const [group, layout] of [["json-api", "c-32"], ["fullstack-browser", "c-8"]]) {
    const context = group === "json-api" ? "default" : "bench";
    const o = options(["--group", group, "--ssh-key", "42", "--dry-run",
      ...(context === "default" ? [] : ["--context", context])]);
    await run(o, new AbortController().signal, ([bin, ...args]) => {
      assert.equal(bin, "git");
      if (args.includes("grep")) return "";
      assert.ok(args.includes("rev-parse"));
      return sha;
    });
    const out = log.mock.calls.map((call) => call.arguments[0]).join("\n");
    log.mock.resetCalls();
    assert.match(out, new RegExp(`'--size' '${layout}' '--region' 'sfo2' '--ssh-keys' '42'`));
    assert.match(out, /'--tag-name' 'corten-bench-remote'/);
    assert.match(out, /'ssh'.*nohup/);
    assert.match(out, /'scp'.*run\.log/);
    assert.match(out, /'delete' '<id>' '--force'\r?\n'doctl'.* 'get' '<id>'/);
    const commands = out.split("\n").filter((line) => line.startsWith("'doctl'"));
    assert.equal(commands.length, 4);
    assert.ok(commands.every((line) => line.startsWith("'doctl' '--context' '" + context + "' ")));
  }
});

for (const cancel of [false, true]) {
  test(cancel ? "Ctrl-C during create waits for the ID and cleans up without starting SSH" :
    "poll connection loss retries and preserves the runner's status and files before cleanup", async (t) => {
    const controller = new AbortController(), calls = [];
    const root = resolve(repo, "bench/results-remote"), rootExisted = existsSync(root);
    const start = "2026-12-10T01:02:03Z", end = "2026-12-10T01:03:04Z";
    let output, polls = 0, copies = 0, deleted = false;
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
        if (args[0] === "-xzf") {
          assert.equal(readFileSync(resolve(repo, args[1]), "utf8"), "complete");
          writeFileSync(resolve(repo, args.at(-1), "summary.json"), "{}");
        }
        return "";
      }
      calls.push(bin);
      if (bin === "doctl") {
        assert.deepEqual(args.slice(0, 2), ["--context", "default"]);
        const [, , , , verb, name] = args;
        if (verb === "create") {
          assert.equal(opts.detached, true);
          if (cancel) controller.abort();
          return JSON.stringify([{ id: 7, name }]);
        }
        assert.equal(name, "7");
        if (verb === "delete") { deleted = true; return ""; }
        assert.equal(verb, "get");
        if (deleted) throw gone(7);
        return JSON.stringify([{ id: 7, status: "active", networks: { v4: [{ type: "public", ip_address: "192.0.2.1" }] } }]);
      }
      if (bin === "ssh" && args.at(-1).includes("then cat")) {
        assert.equal(opts.timeout, 20_000);
        assert.equal(opts.signal, controller.signal);
        if (++polls === 1) throw Object.assign(new Error("disconnected"), { code: 255 });
        if (polls === 2) throw Object.assign(new Error("timed out"), { code: null, timedOut: true });
        return `1 ${start} ${end}`;
      }
      if (bin === "scp") {
        const target = args.at(-1);
        if (target.endsWith("/run.log")) writeFileSync(resolve(repo, target), "output");
        if (target.endsWith("/.upload/results.tgz")) {
          assert.equal(deleted, false);
          if (++copies === 1) {
            writeFileSync(resolve(repo, target), "partial");
            throw Object.assign(new Error("copy timed out"), { timedOut: true });
          }
          writeFileSync(resolve(repo, target), "complete");
        }
      }
      return "";
    };
    const result = run(options(["--group", "fullstack-browser", "--ssh-key", "42"]),
      controller.signal, invoke, async (ms) => assert.equal(ms, copies ? 5_000 : 30_000));
    if (cancel) {
      await assert.rejects(result, { name: "AbortError" });
      assert.ok(calls.every((call) => call === "doctl"));
    } else {
      assert.equal(await result, 1);
      assert.equal(polls, 3);
      assert.equal(copies, 2);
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

for (const listFails of [false, true]) {
  test(listFails ? "unavailable create recovery prints the exact name and account list command" :
    "failed create polls past empty lists and removes every exact-name match", async (t) => {
    const pause = fakeClock(t);
    const log = t.mock.method(console, "error", () => {});
    const root = resolve(repo, "bench/results-remote"), rootExisted = existsSync(root);
    const output = resolve(root, "2026-12-10T010203-456Z-hardening-0000000000");
    assert.ok(!existsSync(output));
    const controller = new AbortController();
    const deleted = [], gets = [];
    let name, lists = 0;
    t.after(() => {
      if (existsSync(output)) rmSync(output, { recursive: true });
      if (!rootExisted && existsSync(root)) rmdirSync(root);
    });
    const o = options(["--group", "hardening", "--ssh-key", "42", "--context", "bench"]);
    await assert.rejects(run(o, controller.signal, async ([bin, ...args], opts) => {
      if (bin === "git") return args.includes("rev-parse") ? sha : "";
      if (bin === "tar") return "";
      assert.equal(bin, "doctl");
      assert.deepEqual(args.slice(0, 4), ["--context", "bench", "compute", "droplet"]);
      assert.equal(opts.detached, true);
      const [verb, value] = args.slice(4);
      if (verb === "create") {
        name = value;
        controller.abort();
        throw new Error("create timed out");
      }
      if (verb === "list") {
        assert.deepEqual(args.slice(5), ["--output", "json"]);
        lists++;
        if (listFails || lists === 2) throw new Error("list failed");
        const other = { name: name + "-other", id: 8, tags: ["corten-bench-remote"] };
        return JSON.stringify(lists < 3 ? [other] : lists < 6
          ? [other, { name, id: 7 }] : [other, { name, id: 7 }, { name, id: 9 }]);
      }
      if (verb === "delete") { deleted.push(value); return ""; }
      assert.equal(verb, "get");
      gets.push(value);
      throw gone(value);
    }, pause), /create not acknowledged/);
    assert.ok(lists >= 6);
    assert.equal(Date.now() - +at, 180_000);
    assert.deepEqual(deleted, listFails ? [] : ["7", "9"]);
    assert.deepEqual(gets, deleted);
    const messages = log.mock.calls.flatMap(({ arguments: args }) => args).join("\n");
    if (listFails) {
      assert.ok(messages.includes(name));
      assert.match(messages, /'doctl' '--context' 'bench' 'compute' 'droplet' 'list'/);
    } else assert.equal(messages, "");
    assert.ok(!existsSync(resolve(output, ".upload")));
  });
}

test("retirement retries DELETE while the exact ID is present and stops at a JSON GET 404", async (t) => {
  const pause = fakeClock(t);
  const calls = [];
  await destroy({ context: "bench" }, "7", async (args) => {
    assert.deepEqual(args.slice(0, 5), ["doctl", "--context", "bench", "compute", "droplet"]);
    calls.push(args.slice(5, 7).join(" "));
    if (calls.length === 1) throw new Error("DELETE timed out");
    if (calls.length === 4) throw gone(7);
    return JSON.stringify([{ id: 7 }]);
  }, pause);
  assert.deepEqual(calls, ["delete 7", "get 7", "delete 7", "get 7"]);
});

test("retirement resends DELETE even if the first GET cannot establish presence", async (t) => {
  const pause = fakeClock(t);
  let deletes = 0;
  await destroy({ context: "bench" }, "7", async (args) => {
    if (args.includes("delete")) {
      if (++deletes === 1) throw new Error("DELETE timed out");
      return "";
    }
    if (deletes < 2) throw new Error("GET timed out");
    throw gone(7);
  }, pause);
  assert.equal(deletes, 2);
});

test("retirement ignores non-JSON, wrong-ID, wrong-method and non-404 errors, then prints the exact delete command at deadline", async (t) => {
  const pause = fakeClock(t);
  const lookalikes = [
    Object.assign(new Error("not JSON"), { stderr: "GET https://api.digitalocean.com/v2/droplets/7: 404" }),
    gone(8),
    apiError("DELETE https://api.digitalocean.com/v2/droplets/7: 404"),
    apiError("GET https://api.digitalocean.com/v2/droplets/7: 401 (request \"404\")"),
    apiError("failed GET https://api.digitalocean.com/v2/droplets/7: 404"),
  ];
  let gets = 0;
  await assert.rejects(destroy({ context: "bench" }, "7", async (args) => {
    if (args.includes("get")) throw lookalikes[gets++ % lookalikes.length];
  }, pause), /droplet 7.*'doctl' '--context' 'bench' 'compute' 'droplet' 'delete' '7' '--force'/s);
  assert.ok(gets >= lookalikes.length);
});
