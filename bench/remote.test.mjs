import assert from "node:assert/strict";
import { execFile, execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, sep } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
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
  ["live-delivery", "live", "c-8", "remote", "/repo/bench/live/results/remote", "summary.json"],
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
    assert.equal(p.run.includes("--build"), !["live-delivery", "recoverable-live", "client-heavy"].includes(group));
    assert.equal(p.run.includes("--pace-api-warmup"), group === "json-api");
    // Browser hosts keep Docker interfaces IPv4-only, before Docker creates any of them.
    const browser = ["fullstack-browser", "recoverable-live", "client-heavy"].includes(group), script = job(p);
    assert.doesNotMatch(script.slice(0, script.indexOf("set -euo pipefail")), /\bnode\b/);
    assert.match(script, /node -e '[^']*process\.version[^']*process\.arch .*require\("node:os"\)\.cpus\(\)\[0\]\?\.model/);
    assert.equal(script.includes("sysctl -qw net.ipv6.conf.default.disable_ipv6=1"), browser);
    if (browser) assert.ok(script.indexOf("disable_ipv6") < script.indexOf("apt-get install"));
    if (group === "client-heavy") {
      assert.deepEqual(p.run.slice(3), ["--profile", "client-heavy-comparison-v1", "--out", path]);
      assert.match(job(p), /'--profile' 'client-heavy-comparison-v1'/);
      assert.equal(clientHeavyOptions(p.run.slice(2)).invocation.effective.profile, "client-heavy-comparison-v1");
    }
    const wire = transport(p, "192.0.2.10");
    assert.match(wire.pack.at(-1), new RegExp(`^tar -czf /root/corten-bench/results\\.tgz -C '${path}' \\.$`));
    assert.deepEqual(wire.results.slice(-2), ["root@192.0.2.10:/root/corten-bench/results.tgz", `${p.output}/.upload/results.tgz`]);
    assert.deepEqual(wire.unpack, ["tar", "-xzf", `${p.output}/.upload/results.tgz`, "-C", `${p.output}/results`]);
    assert.match(wire.start.at(-1), /; nohup bash .*run\.log.*&$/);
  }
});

test("the guest logs its Node version even when the optional CPU record cannot be written", (t) => {
  const root = mkdtempSync(resolve(repo, "remote-version-test-"));
  t.after(() => rmSync(root, { recursive: true }));
  const cwd = resolve(root, "repo"), cpu = resolve(root, "cpu");
  mkdirSync(cwd);
  const script = job(plan(options(["--group", "fullstack-browser"]), sha, at));
  const version = /^node -e '([^']+)'$/m.exec(script)[1];
  const log = () => execFileSync(process.execPath, ["-e", version], { cwd, encoding: "utf8" }).trim();
  mkdirSync(cpu);
  assert.equal(log(), process.version);
  rmdirSync(cpu);
  assert.equal(log(), process.version);
  assert.equal(readFileSync(cpu, "utf8").split(" ")[0], process.arch);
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

test("a start sent again neither runs the job twice nor clears its log", { skip: process.platform === "win32" }, async (t) => {
  const root = mkdtempSync(resolve(tmpdir(), "corten-remote-start-"));
  t.after(() => rmSync(root, { recursive: true }));
  const p = plan(options(["--group", "json-api"]), sha, at);
  const here = (text) => text.replaceAll("/root/corten-bench", root);
  // The guest's own wrapper, around a stand-in for the group's setup and run.
  const [wrapper] = here(job(p)).split("set -euo pipefail\n");
  writeFileSync(resolve(root, "job.sh"), wrapper + `echo ran >> ${root}/runs\necho logged\nsleep 0.3\n`);
  // In the foreground, so that every wrapper has ended before its files are read.
  const command = here(transport(p, "192.0.2.10").start.at(-1)).replace(/ &$/, "");
  const start = () => promisify(execFile)("bash", ["-c", command], { timeout: 10_000 });
  await Promise.all([start(), start(), start()]);
  const files = () => ["runs", "run.log", "status"].map((file) => readFileSync(resolve(root, file), "utf8"));
  const ended = files();
  assert.deepEqual(ended.slice(0, 2), ["ran\n", "logged\n"]);
  assert.match(ended[2], /^0 /);
  // After the job has ended, also across a reboot, a repeat changes nothing.
  await start();
  assert.deepEqual(files(), ended);
  // A job that died without a status is refused. While a process of it lives, a repeat changes nothing.
  rmSync(resolve(root, "status"));
  await assert.rejects(start(), { code: 1, stderr: "The job died before it wrote a status\n" });
  const alive = spawn("flock", [resolve(root, "lock"), "sh", "-c", "echo; read line"], { stdio: ["pipe", "pipe", "inherit"] });
  const closed = once(alive, "close");
  try {
    await once(alive.stdout, "data");
    await start();
  } finally {
    alive.stdin.end();
    await closed;
  }
  assert.deepEqual([...ended.slice(0, 2), false], [...["runs", "run.log"].map((file) => readFileSync(resolve(root, file), "utf8")),
    existsSync(resolve(root, "status"))]);
});

for (const [name, failures, error, cancel] of [
  ["is sent again after a lost connection and a timeout", [{ code: 255 }, { code: null, timedOut: true }]],
  ["that is never acknowledged deletes the droplet", Array(6).fill({ code: null, timedOut: true }), /start not acknowledged/],
  ["that is cancelled while it waits deletes the droplet", [{ code: 255 }], /aborted/, "wait"],
  ["that is cancelled while it is sent deletes the droplet", [{ code: null }], /aborted/, "send"],
  ["that the guest refuses is not sent again", [{ code: 127 }], /start not acknowledged/],
]) {
  test(`a start ${name}`, async (t) => {
    const tick = fakeClock(t);
    const root = resolve(repo, "bench/results-remote"), rootExisted = existsSync(root);
    const output = resolve(repo, plan(options(["--group", "hardening"]), sha, at).output);
    assert.ok(!existsSync(output));
    t.after(() => {
      rmSync(output, { recursive: true });
      if (!rootExisted && existsSync(root)) rmdirSync(root);
    });
    const waits = [], stop = new AbortController();
    let host, startedAt, starts = 0, polls = 0, deleted = false;
    const invoke = async ([bin, ...args], { timeout } = {}) => {
      if (bin === "git") return args.includes("rev-parse") ? sha : "";
      if (bin === "doctl") {
        const [verb, target] = args.slice(4);
        if (verb === "create") host = { id: 7, name: target, tags: ["corten-bench-remote"], status: "active",
          networks: { v4: [{ type: "public", ip_address: "192.0.2.1" }] } };
        if (verb === "delete") deleted = true;
        if (deleted && verb === "get") throw gone(7);
        return deleted ? "" : JSON.stringify([host]);
      }
      if (bin !== "ssh") return "";
      if (args.at(-1).includes("nohup")) {
        assert.equal(timeout, 20_000);
        // Whichever start arrives, a launcher that dies now can still wait out the guest's limit and grace.
        const receipt = JSON.parse(readFileSync(resolve(output, "remote.json"), "utf8"));
        assert.equal(receipt.startedAt, startedAt ??= receipt.startedAt);
        assert.ok(receipt.pollUntil >= Date.now() + timeout + plan(options(["--group", "hardening"]), sha, at).hours * 3_600_000 + 30_000);
        const failure = failures[starts++];
        if (failure?.timedOut) await tick(timeout);
        if (cancel === "send") stop.abort();
        if (failure) throw Object.assign(new Error("start not acknowledged"), failure);
      }
      if (args.at(-1).includes("then cat")) {
        polls++;
        return "0 2026-12-10T01:02:03Z 2026-12-10T01:03:04Z";
      }
      return "";
    };
    const pause = async (ms, _, opts) => {
      waits.push(ms);
      if (cancel === "wait") stop.abort();
      opts?.signal?.throwIfAborted();
      await tick(ms);
    };
    const result = run(options(["--group", "hardening", "--ssh-key", "42"]), stop.signal, invoke, pause);
    if (error) await assert.rejects(result, error);
    else assert.equal(await result, 0);
    assert.equal(starts, error ? failures.length : failures.length + 1);
    assert.deepEqual(waits, Array(cancel === "wait" ? 1 : starts - 1).fill(10_000));
    assert.equal(polls, error ? 0 : 1);
    assert.ok(deleted);
  });
}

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
  for (const [group, dir] of [["live-delivery", "live"], ["recoverable-live", "recoverable-live"]])
    assert.deepEqual(plan(options(["--group", group]), sha, at).run, ["node", `bench/${dir}/run.mjs`, "remote"]);
  assert.throws(() => options(["--group", "json-api", "--receipts", "x.json"]), /Unknown option/);
  assert.throws(() => options(["--group", "hardening", "--", "--out", "/tmp/elsewhere"]), /output/);
  for (const args of [["--part", "1/2"], ["--part=1/2"]]) {
    assert.throws(() => options(["--group", "localized-marketplace", "--", ...args]), /complete group/);
  }
  assert.throws(() => options(["--cleanup", "--age-hours", "0"]), /positive/);
  assert.throws(() => options(["--cleanup", "--age-hours", "1", "--context", ""]), /context/);
  assert.deepEqual({ ...options(["--collect", "output"]) }, { collect: "output" });
  for (const flags of [["--group", "json-api"], ["--cleanup"], ["--context", "bench"], ["--dry-run"], ["--"]])
    assert.throws(() => options(["--collect", "output", ...flags]), /Usage/);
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

const separators = { CR: "\r", LF: "\n", "line separator": "\u2028" };
for (const mode of ["normal", "interrupted", "late", "cancel", "copy fails", "unpack fails", "save fails", "cancel unpack",
  ...Object.keys(separators)]) {
  const cancel = mode === "cancel", late = mode === "late", interrupted = mode === "interrupted" || late;
  const retry = mode.endsWith(" fails"), cancelUnpack = mode === "cancel unpack";
  test(separators[mode] ? `a CPU model with a ${mode} cannot block download and cleanup` :
    cancel ? "Ctrl-C during create waits for the ID and cleans up without starting SSH" :
    cancelUnpack ? "Ctrl-C during unpack still retires the droplet" :
    retry ? `when ${mode}, the launcher keeps the host and files for --collect` :
    late ? "an expired collector checks status once and only retires after collecting a finished run" :
    interrupted ? "collect after the launcher disappears preserves the same receipt and files before exact-ID cleanup" :
    "poll connection loss retries and preserves the runner's status and files before cleanup", async (t) => {
    const tick = fakeClock(t);
    const errors = t.mock.method(console, "error", () => {});
    const controller = new AbortController(), resumed = new AbortController(), calls = [];
    const root = resolve(repo, "bench/results-remote"), rootExisted = existsSync(root);
    const start = "2026-12-10T01:02:03Z", end = "2026-12-10T01:03:04Z";
    const context = cancel ? "default" : "bench";
    const ip = "192.0.2.1";
    const pollUntil = +at + (8 * 60 + 1) * 60_000;
    let output, name, polls = 0, copies = 0, deleted = false;
    const atPoll = Promise.withResolvers();
    t.after(() => {
      if (output) rmSync(output, { recursive: true });
      if (!rootExisted && existsSync(root)) rmdirSync(root);
    });
    const invoke = async ([bin, ...args], opts) => {
      const recovering = opts.signal === resumed.signal;
      if (bin === "git") {
        assert.ok(!recovering);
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
          // A directory in the way makes the next receipt save fail after a complete download.
          if (!recovering && mode === "save fails") mkdirSync(resolve(output, "remote.json.tmp"));
          if (!recovering && (mode === "unpack fails" || cancelUnpack)) {
            if (cancelUnpack) controller.abort();
            throw new Error("incomplete extraction");
          }
        }
        return "";
      }
      calls.push(bin);
      if (bin === "doctl") {
        assert.deepEqual(args.slice(0, 2), ["--context", context]);
        const [, , , , verb, target] = args;
        if (verb === "create") {
          assert.ok(!recovering);
          name = target;
          assert.equal(opts.detached, true);
          if (cancel) controller.abort();
          return JSON.stringify([{ id: 7, name }]);
        }
        assert.equal(target, "7");
        if (verb === "delete") {
          const saved = JSON.parse(readFileSync(resolve(output, "remote.json")));
          if (!cancel && !cancelUnpack) assert.equal(saved.summary, "results/summary.json");
          deleted = true;
          return "";
        }
        assert.equal(verb, "get");
        if (deleted) {
          assert.ok(existsSync(resolve(output, ".upload")));
          throw gone(7);
        }
        if (interrupted && !recovering) {
          const saved = JSON.parse(readFileSync(resolve(output, "remote.json")));
          assert.deepEqual([saved.dropletId, saved.name, saved.context], ["7", name, context]);
        }
        return JSON.stringify([{ id: 7, name, tags: ["corten-bench-remote"], status: "active",
          networks: { v4: [{ type: "public", ip_address: ip }] } }]);
      }
      if (bin === "ssh" && args.at(-1).includes("mkdir -p")) {
        assert.ok(!recovering);
        writeFileSync(resolve(output, ".upload/known_hosts"), "pinned key");
      }
      if (bin === "ssh" && args.at(-1).includes("nohup")) {
        assert.ok(!recovering);
        const saved = JSON.parse(readFileSync(resolve(output, "remote.json")));
        // Before acknowledgment the deadline also covers sending the start again.
        assert.deepEqual([saved.ip, saved.pollUntil], [ip, pollUntil + 3 * 60_000]);
      }
      if (bin === "ssh" && args.at(-1).includes("then cat")) {
        assert.equal(opts.timeout, 20_000);
        if (interrupted && !recovering) {
          atPoll.resolve();
          return new Promise(() => {}); // The old process never runs another step, including finally.
        }
        assert.equal(opts.signal, recovering ? resumed.signal : controller.signal);
        if (recovering) {
          assert.ok(args.includes("StrictHostKeyChecking=yes") && args.includes("GlobalKnownHostsFile=none"));
          const knownHosts = args.find((arg) => arg.startsWith("UserKnownHostsFile=")).split("=")[1];
          assert.equal(readFileSync(resolve(repo, knownHosts), "utf8"), "pinned key");
        }
        polls++;
        if (!late && polls === 1) throw Object.assign(new Error("disconnected"), { code: 255 });
        if (!late && polls === 2) throw Object.assign(new Error("timed out"), { code: null, timedOut: true });
        const suffix = separators[mode] ? separators[mode] + "unexpected" : "";
        return `1 ${start} ${end}` + (late ? "" : "\nCPU x64 Intel(R) Xeon(R) Gold 6548N" + suffix);
      }
      if (bin === "scp") {
        const target = args.at(-1);
        if (target.endsWith("/corten-bench/")) assert.ok(!recovering);
        if (target.endsWith("/run.log")) writeFileSync(resolve(repo, target), "output");
        if (target.endsWith("/.upload/results.tgz")) {
          assert.equal(deleted, false);
          if (++copies === 1 || (mode === "copy fails" && !recovering)) {
            writeFileSync(resolve(repo, target), "partial");
            throw Object.assign(new Error("copy timed out"), { timedOut: true });
          }
          writeFileSync(resolve(repo, target), "complete");
        }
      }
      return "";
    };
    const pause = async (ms) => {
      assert.equal(ms, copies ? 5_000 : 30_000);
      await tick(ms);
    };
    let result = run(options(["--group", "fullstack-browser", "--ssh-key", "42", "--context", context]),
      controller.signal, invoke, pause);
    if (retry) {
      await assert.rejects(result, mode === "save fails" ? { code: /^E/ } : /could not download results/);
      if (mode === "save fails") rmdirSync(resolve(output, "remote.json.tmp"));
      assert.equal(deleted, false);
      const relativeOutput = plan(options(["--group", "fullstack-browser"]), sha, at).output;
      assert.ok(errors.mock.calls.some(({ arguments: args }) => args.join(" ").includes(
        `node bench/remote.mjs --collect ${relativeOutput}`)));
      assert.equal(JSON.parse(readFileSync(resolve(output, "remote.json"))).exitCode, null);
      assert.equal(readFileSync(resolve(output, ".upload/results.tgz"), "utf8"), mode === "copy fails" ? "partial" : "complete");
      result = run(options(["--collect", output]), resumed.signal, invoke, pause);
    }
    if (interrupted) {
      await Promise.race([atPoll.promise, result]);
      const saved = JSON.parse(readFileSync(resolve(output, "remote.json")));
      assert.deepEqual([saved.dropletId, saved.name, saved.ip, saved.exitCode], ["7", name, ip, null]);
      assert.equal(deleted, false);
      const opts = options(["--collect", output]);
      const preflight = [];
      await assert.rejects(run(opts, resumed.signal, async (args, settings) => {
        preflight.push(args);
        const [host] = JSON.parse(await invoke(args, settings));
        return JSON.stringify([{ ...host, name: name + "-other" }]);
      }, pause), /identity does not match/);
      assert.deepEqual(preflight, [["doctl", "--context", context, "compute", "droplet", "get", "7", "--output", "json"]]);
      if (late) {
        await tick(pollUntil - +at + 1);
        const expiredCalls = [];
        await assert.rejects(run(opts, resumed.signal, async (args, settings) => {
          expiredCalls.push(args[0]);
          if (args[0] === "ssh" && args.at(-1).includes("then cat")) return "running";
          return invoke(args, settings);
        }, async () => assert.fail("expired collection must not wait")), /wall-clock limit/);
        assert.deepEqual(expiredCalls, ["doctl", "ssh"]);
        assert.deepEqual(JSON.parse(readFileSync(resolve(output, "remote.json"))), saved);
      }
      assert.equal(deleted, false);
      result = run(opts, resumed.signal, invoke, pause);
    }
    if (cancel) {
      await assert.rejects(result, { name: "AbortError" });
      assert.ok(calls.every((call) => call === "doctl"));
    } else if (cancelUnpack) {
      await assert.rejects(result);
      assert.equal(errors.mock.calls.length, 0);
    } else {
      assert.equal(await result, 1);
      assert.equal(polls, late ? 1 : retry ? 4 : 3);
      assert.equal(copies, retry ? 3 : 2);
      const receipt = JSON.parse(readFileSync(resolve(output, "remote.json")));
      assert.deepEqual(receipt, { group: "fullstack-browser", commit: sha, size: "c-8", region: "sfo2",
        name, context, dropletId: "7", ip, startedAt: start, endedAt: end, exitCode: 1,
        summary: "results/summary.json", pollUntil,
        ...(late || separators[mode] ? {} : { cpuModel: "Intel(R) Xeon(R) Gold 6548N", architecture: "x64" }) });
      assert.equal(readFileSync(resolve(output, "run.log"), "utf8"), "output");
      assert.equal(readFileSync(resolve(output, "results/summary.json"), "utf8"), "{}");
      assert.deepEqual(readdirSync(output).sort(), ["remote.json", "results", "run.log"]);
    }
    assert.ok(deleted);
    assert.ok(!existsSync(resolve(output, ".upload")));
  });
}

test("publication keeps the measured host, including when regenerated without the download", (t) => {
  const dir = mkdtempSync(resolve(repo, "remote-publish-test-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const published = resolve(dir, "bench/results"), download = resolve(dir, "download");
  mkdirSync(published, { recursive: true });
  mkdirSync(resolve(dir, "bench/fullstack"));
  mkdirSync(resolve(download, "results"), { recursive: true });
  for (const path of ["bench/results/publish.mjs", "bench/results/README.md", "bench/fullstack/inventory.mjs"])
    copyFileSync(resolve(repo, path), resolve(dir, path));
  const gold = "Intel(R) Xeon(R) Gold 6548N", platinum = "Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz";
  const check = (group, hardware, result, cpuModel, architecture) => {
    const run = { group, commit: sha, size: "c-8", region: "sfo2", startedAt: at.toISOString(), exitCode: 1 };
    writeFileSync(resolve(download, "remote.json"), JSON.stringify({ ...run, ...hardware, name: "private-name", ip: "192.0.2.1" }));
    const file = group === "client-heavy" ? "result.json" : "summary.json";
    writeFileSync(resolve(download, "results", file), JSON.stringify(result));
    const publish = (...args) => execFileSync(process.execPath, [resolve(published, "publish.mjs"), group, ...args]);
    publish(download);
    const read = (file) => readFileSync(resolve(published, group, file), "utf8");
    const files = () => ["run.json", "summary.json", "report.md"].map(read);
    const before = files(), expected = { ...run, cpuModel, architecture };
    assert.deepEqual(JSON.parse(before[0]), expected);
    assert.deepEqual(JSON.parse(before[1]).run, expected);
    assert.ok(before[2].includes("Host: `c-8` (sfo2), CPU: `" + cpuModel + "`, architecture: `" + architecture + "`"));
    assert.doesNotMatch(before.join(""), /private-name|192\.0\.2\.1/);
    publish();
    assert.deepEqual(files(), before);
  };
  const browser = { commit: sha, cells: {}, browser: { version: "1.2.3" } };
  check("fullstack-browser", { cpuModel: gold, architecture: "x64" }, browser, gold, "x86_64");
  check("fullstack-browser", { cpuModel: platinum, architecture: "x64" }, browser, platinum, "x86_64");
  check("fullstack-browser", {}, browser, "unknown", "unknown");
  check("fullstack-browser", { cpuModel: "private-name", architecture: "192.0.2.1" }, browser, "unknown", "unknown");
  check("fullstack-browser", { cpuModel: gold + " private-name", architecture: "x64" }, browser, "unknown", "x86_64");
  check("fullstack-browser", { cpuModel: gold + "\nprivate-name", architecture: "arm64" }, browser, "unknown", "aarch64");
  const client = { schema: "client-heavy-native/v4", provenance: { commit: sha, cpu: gold },
    effectiveWorkload: { rowCount: 100, largeRowCount: 1000 }, selectedApps: [], collection: {} };
  check("client-heavy", {}, client, gold, "unknown");
  check("client-heavy", { cpuModel: platinum }, client, "unknown", "unknown");
  const level = (clients, delay, memory) => ({ clients, published: 200, publishErrors: 0, deliveredPerSecond: clients * 10,
    delayMs: { p50: delay, p99: delay * 2 }, cpuPercent: 40, cpuUsPerDelivery: 4, memory, missed: 1, repeated: 0, dropped: 0, clientThreadBusy: 0.25 });
  const live = (delay, allMs) => ({ idleMemory: 1, levels: [level(1000, delay, 2 ** 20), level(10_000, delay * 3, 2 ** 20 + 9000 * 2048)],
    reconnect: { clients: 10_000, back: allMs ? 10_000 : 4000, halfMs: allMs && 300, allMs, missed: 20_000 } });
  check("live-delivery", { cpuModel: gold, architecture: "x64" }, { commit: sha, settings: { rate: 10, seconds: 20, clients: [1000, 10_000] },
    passes: [{ corten: live(1, 700), gin: live(2, null) }, { corten: live(3, 900), gin: { error: "private-name crashed" } }] }, gold, "x86_64");
  const report = readFileSync(resolve(published, "live-delivery/report.md"), "utf8");
  for (const row of ["corten | 100000 [100000–100000] | 6.0 [3.0–9.0]", "gin | 100000 (1/2) | 6.0 (1/2)", "corten | 2.0 [2.0–2.0] |",
    "corten | 10000 [10000–10000] | 300 [300–300] | 800 [700–900] | 2.0 [2.0–2.0]", "gin | 4000 (1/2) | never | never |"])
    assert.ok(report.includes("| " + row), row + "\n" + report);

  // A compact run predating both fields must still match its own summary, not a different host.
  const group = "fullstack-browser", out = resolve(published, group);
  const summary = JSON.parse(readFileSync(resolve(out, "summary.json")));
  delete summary.run.cpuModel;
  delete summary.run.architecture;
  writeFileSync(resolve(out, "run.json"), JSON.stringify(summary.run));
  writeFileSync(resolve(out, "summary.json"), JSON.stringify(summary));
  const regenerate = () => execFileSync(process.execPath, [resolve(published, "publish.mjs"), group], { stdio: "pipe" });
  regenerate();
  assert.match(readFileSync(resolve(out, "report.md"), "utf8"), /CPU: `unknown`, architecture: `unknown`/);
  writeFileSync(resolve(out, "run.json"), JSON.stringify({ ...summary.run, cpuModel: platinum }));
  assert.throws(regenerate, /compact summary does not belong/);
});

test("collect refuses mismatched group or commit, and settles only a complete folder on exact-ID 404", async (t) => {
  const output = mkdtempSync(resolve(repo, "remote-collect-test-"));
  t.after(() => rmSync(output, { recursive: true }));
  const upload = resolve(output, ".upload"), results = resolve(output, "results");
  mkdirSync(upload);
  writeFileSync(resolve(upload, "known_hosts"), "pinned key");
  const receipt = { group: "json-api", commit: sha, name: `corten-bench-json-api-${sha.slice(0, 10)}-12345678`,
    dropletId: "7", ip: "192.0.2.1", context: "bench", pollUntil: +at, exitCode: 2 };
  const save = (changes = {}) => writeFileSync(resolve(output, "remote.json"), JSON.stringify({ ...receipt, ...changes }));
  const calls = [];
  const collect = () => run(options(["--collect", output]), new AbortController().signal, async (args) => {
    calls.push(args);
    assert.deepEqual(args, ["doctl", "--context", "bench", "compute", "droplet", "get", "7", "--output", "json"]);
    throw gone(7);
  });
  for (const changes of [{ group: "catalog-page" }, { commit: "a".repeat(40) }]) {
    save(changes);
    await assert.rejects(collect(), /name/);
  }
  assert.equal(calls.length, 0);
  save();
  await assert.rejects(collect(), /gone.*results.*lost/i);
  mkdirSync(results);
  save({ exitCode: null });
  await assert.rejects(collect(), /gone.*results.*lost/i);
  assert.ok(existsSync(upload));
  save();
  assert.equal(await collect(), 2);
  assert.ok(!existsSync(upload));
  assert.equal(await collect(), 2); // Already cleaned up, including the SSH host key.
  assert.deepEqual(JSON.parse(readFileSync(resolve(output, "remote.json"))), receipt);
  assert.equal(calls.length, 4);
});

test("collect keeps an earlier saved success until a status arrives, then a failed unpack replaces it", async (t) => {
  const output = mkdtempSync(resolve(repo, "remote-collect-test-"));
  t.after(() => rmSync(output, { recursive: true }));
  const upload = resolve(output, ".upload"), results = resolve(output, "results");
  mkdirSync(upload);
  mkdirSync(results);
  writeFileSync(resolve(upload, "known_hosts"), "pinned key");
  writeFileSync(resolve(results, "summary.json"), "{}");
  const name = `corten-bench-json-api-${sha.slice(0, 10)}-12345678`, ip = "192.0.2.1";
  writeFileSync(resolve(output, "remote.json"), JSON.stringify({ group: "json-api", commit: sha, name, dropletId: "7", ip,
    context: "bench", pollUntil: Date.now() - 1, exitCode: 0, summary: "results/summary.json" }));
  let present = true, deleted = false, reachable = false;
  const collect = () => run(options(["--collect", output]), new AbortController().signal, async ([bin, ...args]) => {
    if (bin === "doctl") {
      if (args.includes("delete")) deleted = true;
      if (!present) throw gone(7);
      return JSON.stringify([{ id: 7, name, tags: ["corten-bench-remote"], status: "active",
        networks: { v4: [{ type: "public", ip_address: ip }] } }]);
    }
    if (bin === "ssh" && args.at(-1).includes("then cat")) {
      if (!reachable) throw Object.assign(new Error("disconnected"), { code: 255 });
      return "0 2026-12-10T01:02:03Z 2026-12-10T01:03:04Z";
    }
    if (bin === "scp" && args.at(-1).endsWith("/.upload/results.tgz")) writeFileSync(resolve(repo, args.at(-1)), "complete");
    if (bin === "tar" && args[0] === "-xzf") {
      writeFileSync(resolve(repo, args.at(-1), "summary.json"), "{");
      throw new Error("incomplete extraction");
    }
    return "";
  }, async () => assert.fail("an expired collector checks status once"));
  await assert.rejects(collect(), /wall-clock limit/);
  assert.equal(JSON.parse(readFileSync(resolve(output, "remote.json"))).exitCode, 0);
  assert.equal(readFileSync(resolve(results, "summary.json"), "utf8"), "{}");
  reachable = true;
  await assert.rejects(collect(), /could not download results/);
  assert.equal(deleted, false);
  assert.equal(JSON.parse(readFileSync(resolve(output, "remote.json"))).exitCode, null);
  assert.ok(existsSync(resolve(upload, "results.tgz")));
  present = false;
  await assert.rejects(collect(), /gone.*results.*lost/i);
  assert.ok(existsSync(upload));
});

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
