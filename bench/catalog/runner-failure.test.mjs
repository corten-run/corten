import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import test from "node:test";
import { pullChecker } from "./output.mjs";
import { checkerImage, upstreamImage } from "./raw.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../..");
// The fake daemon's immutable container ID for a name.
const idOf = (name) => createHash("sha256").update(name).digest("hex");
const cleanupCanary = "synthetic-private-daemon-stderr";

for (const [index, mode] of ["cached", "absent", "wrong platform", "daemon error", "registry error", "start error", "prepare timeout",
  "app start stall", "app start held", "app logs stall", "app logs receipt unwritable", "startup logs stall twice", "app logs replaced",
  "late app create", "late app create absent", "late app create foreign name", "late app create foreign ID",
  "late app create different ID", "late app create malformed listing", "late app create stalled lookup", "late app create lookup refused",
  "late app create broken name filter", "late app create broken name filter foreign", "late app create broken name filter renamed",
  "late app create broken name filter other", "late app create broken name filter sweep failed",
  "late app create removal refused", "late app create final inventory failed"].entries()) {
  test(`runner upstream image: ${mode}`, () => run(mode, index));
}

test("successful runner gives container setup two minutes without extending checks or cleanup", (t) => t.diagnostic(run("success", 80)));
for (const [index, pull] of ["resumes", "times out twice", "denied"].entries()) {
  test(`cold Playwright pull: ${pull}`, () => run("success", 94 + index, false, pull));
}
test("a timed-out checker pull never retries a surviving client or hides a log error", async () => {
  const stopped = { expired: true, code: null, signal: "SIGTERM" };
  for (const detail of [{ exit: { ...stopped, signal: null } }, { outputError: "ENOSPC" }, { outputCloseError: "EIO" }]) {
    const error = Object.assign(new Error("pull timed out"), { exit: stopped }, detail);
    let calls = 0;
    await assert.rejects(pullChecker(async () => { calls++; throw error; }, checkerImage), e => e === error);
    assert.equal(calls, 1);
  }
});
test("opt-in runtime observation adds only its isolated image probe and cleanup", (t) => {
  const ordinary = run("success", 85);
  const observed = run("success", 86, true);
  assert.equal(observed, ordinary, "all commands besides the version probe stay identical");
  t.diagnostic(ordinary);
});
for (const [index, scenario] of ["wrong image", "oversized output", "missing acknowledgement", "hex name fallback"].entries()) {
  test("runtime observation refuses " + scenario, () => run("success", 87 + index, scenario));
}
test("interrupt before runtime probe dispatch does not reconcile an unstarted container", () => run("success", 91, "interrupt before probe"));
for (const [index, scenario] of ["interrupt after probe acknowledgement", "interrupt without probe acknowledgement"].entries()) {
  test(scenario + " reaps only the owned probe without saving output", () => run("success", 92 + index, scenario));
}
for (const [i, mode] of ["interrupt before parity", "interrupt during parity start"].entries()) {
  test(mode, () => run(mode, 81 + i));
}

test("upstream logs take the same single ownership check as every other log collection", () => {
  const source = readFileSync(join(here, "run.mjs"), "utf8");
  assert.ok(source.includes('try { await collectLogs(upstreamName, join(folder, "upstream.log"), "upstream logs", { cleanup: true }); }'));
  assert.doesNotMatch(source, /inspect\(upstreamName, true\)/, "no separate refusal before the receipt path");
});

// A real local client stands in for one Docker command: the deadline is shortened, but the
// runner's own helper, receipt and cleanup run unchanged. `at` lists which of the matching
// commands stall, counted from zero.
const logsStall = { command: "logs", source: "api", receipt: "api/gin/app.log.failure.json", stage: "app logs", ms: 1500, at: [0],
  script: (name, pidFile, n) => `process.stdout.write('[GIN] ${n} 200 | GET /catalog/record_1\\n'.repeat(2000));setInterval(()=>{},1000)` };
const stalls = {
  "app start stall": { command: "run", source: "fixture", receipt: "fixture/gin/app-start.failure.json", stage: "checks", ms: 1500, at: [0],
    script: (name) => `console.log(${JSON.stringify(name)});setInterval(()=>{},1000)` },
  // The client prints the ID and exits 0, but a detached process it started still holds its pipes.
  "app start held": { command: "run", source: "fixture", receipt: "fixture/gin/app-start.failure.json", stage: "checks", ms: 2500, held: true, at: [0],
    script: (name, pidFile) => {
      const holder = `require('fs').writeFileSync(${JSON.stringify(pidFile)},String(process.pid));setTimeout(()=>{},30000)`;
      return `const c=require('child_process').spawn(process.execPath,['-e',${JSON.stringify(holder)}],{detached:true,stdio:['ignore','inherit','inherit']});c.unref();console.log(${JSON.stringify(name)})`;
    } },
  "app logs stall": logsStall,
  // Neither the receipt nor its log line can be written; the original failure must survive.
  "app logs receipt unwritable": { ...logsStall, unwritable: true },
  // Both sources' apps stop after starting, and both startup log collections stall. The app
  // logs collected in between (the second matching command) do not.
  "startup logs stall twice": { ...logsStall, source: null, stage: "checks", startup: true, at: [0, 2] },
  // While the logs of container A stall, A is removed and B takes its name and this run's label.
  "app logs replaced": { ...logsStall, replace: true },
};

function run(mode, index, runtimeVersions = false, pull = null) {
  const round = `c${Date.now()}${process.pid}${index}`;
  const folder = join(here, "results", round);
  const scratch = mkdtempSync(join(tmpdir(), "catalog-runner-errors-"));
  const hook = join(scratch, "docker.mjs");
  const timers = join(scratch, "upstream-timers.json");
  const journal = join(scratch, "docker-journal.json");
  const holder = join(scratch, "holder.pid");
  const late = mode.startsWith("late app create");
  const stall = stalls[mode] ?? (late ? { command: "run", source: "fixture", ms: 800, at: [0], script: () => "setInterval(()=>{},1000)" } : null);
  // Exercise the real runner's artifacts, gating and cleanup with external commands
  // and readiness replaced. No fake negative receipt makes the browser assertion pass.
  writeFileSync(hook, `
import cp from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import { EventEmitter } from 'node:events';
import { PassThrough } from 'node:stream';
import { syncBuiltinESMExports } from 'node:module';
import { records } from ${JSON.stringify(pathToFileURL(join(here, "fixtures.mjs")).href)};
const spawn = cp.spawn, read = fs.readFileSync, write = fs.writeFileSync, append = fs.appendFileSync, containers = new Map();
const imageId = 'sha256:' + 'a'.repeat(64);
const upstreamImage = ${JSON.stringify(upstreamImage)}, mode = ${JSON.stringify(mode)}, cleanupCanary = ${JSON.stringify(cleanupCanary)};
const runtimeVersions = ${JSON.stringify(runtimeVersions)};
const pull = ${JSON.stringify(pull)}, checkerImage = ${JSON.stringify(checkerImage)};
let pulls = 0, pullDeadline;
const stall = ${JSON.stringify(stall ? { command: stall.command, source: stall.source, ms: stall.ms, at: stall.at, startup: !!stall.startup, unwritable: !!stall.unwritable,
  replace: !!stall.replace } : null)};
const stallScript = ${stall ? stall.script.toString() : "null"};
const holder = ${JSON.stringify(holder)};
const journal = [], stallDeadlines = [], commandDeadlines = [];
const late = ${late}, variation = mode.slice('late app create'.length).trim();
const fullId = /^[0-9a-f]{64}$/;
const now = performance.now.bind(performance);
let matched = 0, stallTimer = false, lateName, lookups = 0, dockerCommand, advance = 0, stallLookup = false;
if (late || mode.startsWith('interrupt') || runtimeVersions === 'interrupt before probe')
  Object.defineProperty(performance, 'now', { value: () => now() + advance });
// A replaced container keeps its name but gets a new immutable ID.
const idOf = name => createHash('sha256').update(name + (containers.get(name)?.replaced ? '#replaced' : '')).digest('hex');
// Docker resolves a container by its name or its ID.
const resolve = key => containers.has(key) ? key : [...containers.keys()].find(name => idOf(name) === key);
const localPlatform = mode === 'wrong platform' ? 'linux/arm64' : ['absent', 'registry error'].includes(mode) ? null : 'linux/amd64';
const deadlines = [], setTimer = globalThis.setTimeout;
let upstreamCommand;
globalThis.setTimeout = (callback, ms, ...args) => {
  if (dockerCommand) {
    commandDeadlines.push(ms); dockerCommand = false;
    if (journal.at(-1)[0] === 'pull') pullDeadline = callback;
  }
  if (stallLookup) { ms = 100; stallLookup = false; }
  if (stallTimer) { stallDeadlines.push(ms); ms = stall.ms; stallTimer = false; }
  if (upstreamCommand) {
    deadlines.push([upstreamCommand, ms]);
    if (upstreamCommand === 'create' && mode === 'prepare timeout') ms = 100;
    upstreamCommand = undefined;
  }
  return setTimer(callback, ms, ...args);
};
process.on('exit', () => {
  fs.writeFileSync(${JSON.stringify(timers)}, JSON.stringify(deadlines));
  fs.writeFileSync(${JSON.stringify(journal)}, JSON.stringify({ journal, stallDeadlines, commandDeadlines }));
});
let network, runId;
if (mode === 'interrupt before parity') fs.writeFileSync = (path, ...args) => {
  const result = write(path, ...args);
  if (String(path).endsWith('tools.json')) process.emit('SIGINT');
  return result;
};
fs.readFileSync = (path, ...args) => {
  const normalized = String(path).replaceAll('\\\\', '/');
  if (normalized.endsWith('/bench/catalog/fixtures/catalog.json')) return Buffer.from(JSON.stringify(records()));
  const result = read(path, ...args);
  if (runtimeVersions === 'interrupt before probe' && normalized.endsWith('/fixture/nextjs/checks.json')) process.emit('SIGINT');
  return result;
};
if (stall?.unwritable) {
  const denied = () => Object.assign(new Error('EACCES: permission denied, open'), { code: 'EACCES' });
  fs.writeFileSync = (path, ...args) => { if (String(path).endsWith('.failure.json')) throw denied(); return write(path, ...args); };
  fs.appendFileSync = (path, data, ...args) => { if (String(data).includes('failure receipt')) throw denied(); return append(path, data, ...args); };
}
globalThis.fetch = async () => ({ status: 200, ok: true, text: async () => '{}', arrayBuffer: async () => new ArrayBuffer(0) });
const info = name => {
  const row = containers.get(name), running = !row.probe && (mode === 'success' || row.source !== 'fixture') && !name.endsWith('-check') && !(stall?.startup && name.endsWith('-gin'));
  return { Id: idOf(name), Name: '/' + name, Image: row.image ?? imageId, Path: 'node', Args: [], RestartCount: 0, Mounts: [],
    State: { Running: running, Status: running ? 'running' : 'exited', ExitCode: running || row.probe ? 0 : 1 },
    Config: { Labels: { 'run.corten.catalog': row.foreign ? 'foreign-owner' : runId }, Env: [], Entrypoint: null, Cmd: [] }, HostConfig: {},
    NetworkSettings: { Networks: { [network]: {} }, Ports: running ? { '8080/tcp': [{ HostPort: '18480' }] } : {} } };
};
cp.spawn = (binary, args, options) => {
  if (!['docker', 'git'].includes(binary)) return spawn(binary, args, options);
  if (binary === 'docker') { journal.push(args); dockerCommand = true; }
  if (stall && binary === 'docker' && args[0] === stall.command) {
    const name = stall.command === 'run' ? args[2] : resolve(args[1]);
    const source = stall.command === 'run' ? args.find(a => a.startsWith('CATALOG_SOURCE='))?.split('=')[1] : containers.get(resolve(name))?.source;
    if (name === runId + '-gin' && (stall.source === null || source === stall.source) && stall.at.includes(matched++)) {
      stallTimer = true;
      if (late) {
        lateName = name;
        if (variation === 'foreign name') containers.set(name, { source, foreign: true });
      }
      else if (stall.command === 'run') containers.set(name, { source }); // The daemon created it; its client stalls.
      if (stall.replace) containers.get(name).replaced = true;
      return spawn(process.execPath, ['-e', stallScript(name, holder, matched)], options);
    }
  }
  if (lateName && variation === 'stalled lookup' && lookups === 1 && args[0] === 'ps' && args.includes('name=^/' + lateName + '$')) {
    lookups++;
    stallLookup = true;
    return spawn(process.execPath, ['-e', 'setInterval(()=>{},1000)'], options);
  }
  const child = new EventEmitter(); child.stdout = new PassThrough(); child.stderr = new PassThrough(); child.kill = () => {};
  if (binary === 'docker' && ['create', 'start', 'run'].includes(args[0]) && args.includes(runId + '-upstream')) upstreamCommand = args[0];
  if (upstreamCommand === 'create' && mode === 'prepare timeout') {
    containers.set(runId + '-upstream', {}); // The daemon created it, but its client stalls.
    return spawn(process.execPath, ['-e', 'setTimeout(() => console.log("uninterrupted client exit"), 5000)'], options);
  }
  queueMicrotask(() => {
    let output = '', error = '', code = 0;
    if (binary === 'git') {
      if (args[0] === 'rev-parse') output = 'b'.repeat(40);
      else if (args[0] !== 'status') throw Error('unhandled fake Git command');
    } else if (args[0] === 'version') output = 'test';
    else if (args[0] === 'image' && args[1] === 'inspect') {
      output = JSON.stringify([{ Id: imageId, Size: 1, Config: { Entrypoint: null, Cmd: [] } }]);
      if (args[2] === upstreamImage) { code = 1; error = 'unexpected separate image lookup'; }
      if (pull && args[2] === checkerImage && !pulls) code = 1;
    } else if (args[0] === 'pull' && args[1] === checkerImage) {
      child.stdout.write('attempt ' + ++pulls + '\\n');
      if (pull === 'denied') { code = 1; error = 'registry denied'; }
      else if (pulls === 1 || pull === 'times out twice') pullDeadline();
    } else if (args[0] === 'network') {
      if (args[1] === 'create') { network = args.at(-1); runId = network.slice(0, -4); }
      else if (args[1] === 'ls') output = network ? network : '';
      else if (args[1] === 'inspect') output = JSON.stringify([{ Id: network, Labels: { 'run.corten.catalog': runId } }]);
      else if (args[1] === 'rm') network = null;
    } else if (args[0] === 'run' && args.includes('--cidfile')) {
      const name = args[args.indexOf('--name') + 1], cid = args[args.indexOf('--cidfile') + 1], id = idOf(name);
      if (name !== runId + '-nextjs-version' || containers.has(name)) throw Error('expected a new probe container');
      if (runtimeVersions === 'hex name fallback') containers.set(id, { probe: true, foreign: true });
      else containers.set(name, { probe: true, image: runtimeVersions === 'wrong image' ? 'sha256:' + 'b'.repeat(64) : imageId });
      if (!['missing acknowledgement', 'interrupt without probe acknowledgement'].includes(runtimeVersions)) write(cid, id);
      if (runtimeVersions === 'oversized output') {
        // A valid suffix would parse if the runner returned trimmed or truncated stdout.
        child.stdout.write(' '.repeat(4090));
        child.stdout.write(' '.repeat(8));
      }
      if (['interrupt after probe acknowledgement', 'interrupt without probe acknowledgement'].includes(runtimeVersions)) {
        child.stdout.write('synthetic-private-probe-stdout');
        child.stderr.write('synthetic-private-probe-stderr');
        process.emit('SIGINT');
      }
      output = 'v26.13.1';
    } else if (['run', 'create'].includes(args[0])) {
      const name = args[args.indexOf('--name') + 1];
      if (name === lateName || containers.has(name)) {
        if (name === lateName) containers.set(name, { source: 'fixture' });
        code = 125; error = 'container name already in use';
      } else {
        containers.set(name, { source: args.find(a => a.startsWith('CATALOG_SOURCE='))?.split('=')[1],
          results: args.find(a => a.endsWith(':/results'))?.slice(0, -':/results'.length) }); output = idOf(name);
      }
      if (mode === 'interrupt during parity start' && name === runId + '-gin') process.emit('SIGINT');
      if (name.endsWith('-upstream')) {
        const platform = args.includes('--platform') ? args[args.indexOf('--platform') + 1] : process.env.DOCKER_DEFAULT_PLATFORM;
        if (args[0] !== 'create' || !args.includes('--pull=missing') || !args.includes(upstreamImage)
            || args[args.indexOf('--network') + 1] !== network || !args.includes('run.corten.catalog=' + runId)) {
          code = 1; error = 'expected owned platform-aware create of the pinned upstream';
        } else if (mode === 'daemon error') {
          code = 1; error = 'daemon lost the create response'; // Created, but not acknowledged.
        } else if (localPlatform !== platform) {
          if (mode === 'registry error') { containers.delete(name); code = 1; error = 'registry denied the pinned image pull'; }
          else error = 'pulled pin for ' + platform;
        }
      }
    } else if (args[0] === 'inspect') {
      const name = resolve(args.at(-1));
      if (name) {
        const row = info(name);
        if (name === lateName && fullId.test(args.at(-1))) {
          if (variation === 'foreign ID' || variation === 'broken name filter foreign') {
            containers.get(name).foreign = true;
            row.Config.Labels['run.corten.catalog'] = 'foreign-owner';
          }
          if (variation === 'different ID') row.Id = 'f'.repeat(64);
          if (variation === 'broken name filter renamed') row.Name = '/' + runId + '-other';
        }
        output = JSON.stringify([row]);
      } else { code = 1; error = 'Error: No such container: ' + args.at(-1); }
    } else if (args[0] === 'events') {
      const id = args[args.indexOf('--filter') + 1].slice('container='.length);
      output = JSON.stringify({ Type: 'container', Action: 'create', Actor: { ID: id, Attributes: { name: resolve(id) } }, time: Math.floor(Number(args[2])) + 60 });
    }
    else if (args[0] === 'start' && args[1] === runId + '-upstream' && containers.has(args[1])) {
      if (mode === 'start error') { code = 1; error = 'failed to start upstream process'; }
    } else if (args[0] === 'start' && mode === 'success') {
      const results = containers.get(args.at(-1)).results;
      write(results + '/checks.json', JSON.stringify({ jsonRecords: 500, profiles: Array(8).fill({}) }));
    } else if (args[0] === 'start') { code = 1; error = 'AssertionError: desktop-light js=false record_1: article styles at 0'; }
    else if (args[0] === 'logs') { if (containers.get(resolve(args[1])).source === 'fixture') error = 'open /fixtures/catalog.json: permission denied'; }
    else if (args[0] === 'ps') {
      const filter = args.find(a => a.startsWith('name='));
      // Expose any reconciliation of an unstarted app without waiting ten real seconds for it.
      if ((mode.startsWith('interrupt') || runtimeVersions === 'interrupt before probe') && filter
          && ![...containers.keys()].some(n => filter === 'name=^/' + n + '$')) advance += 10001;
      const owned = args.includes('label=run.corten.catalog=' + runId);
      const attempt = lateName && filter === 'name=^/' + lateName + '$';
      if (attempt && ++lookups === 1 && ['absent', 'foreign name', 'stalled lookup'].includes(variation))
        advance = variation === 'stalled lookup' ? 7000 : 10001;
      if (attempt && lookups === 2 && !['absent', 'foreign name', 'stalled lookup'].includes(variation))
        containers.set(lateName, { source: 'fixture' });
      output = [...containers.keys()].filter(name => (!filter || filter === 'name=^/' + name + '$') && (!owned || !containers.get(name).foreign))
        .map(name => args.at(-1).includes('{{.Names}}') ? idOf(name) + '\\t' + name : args.includes('--no-trunc') ? idOf(name) : name).join('\\n');
      const sweep = !filter && owned && args.at(-1).includes('{{.Names}}');
      if (sweep && variation.startsWith('broken name filter')) advance += 4000;
      if (sweep && variation.endsWith('sweep failed')) { code = 45; error = cleanupCanary; }
      if (((attempt && lookups >= 2) || sweep) && variation === 'malformed listing') output += '\\nshortid';
      if (attempt && variation.startsWith('broken name filter')) {
        containers.set(lateName, { source: 'fixture' }); // The label inventory can see it.
        if (variation.endsWith('other')) containers.set(runId + '-other', {});
        code = 42; error = cleanupCanary;
      }
      if (attempt && lookups === 2 && variation === 'lookup refused') {
        containers.get(lateName).foreign = true; // The failing query printed the now-foreign ID.
        code = 42; error = cleanupCanary;
      }
      if (!filter && owned && variation === 'final inventory failed') { code = 43; error = cleanupCanary; }
    } else if (args[0] === 'rm') {
      const name = resolve(args.at(-1));
      if (name && name === lateName && variation === 'removal refused') { code = 44; error = cleanupCanary; }
      else {
        containers.delete(name);
        if (name === lateName && args.includes('-v')) lateName = undefined;
      }
    }
    else throw Error('unhandled fake Docker command: ' + args.join(' '));
    child.stdout.end(output); child.stderr.end(error); child.exitCode = code; child.signalCode = null; child.emit('close', code, null);
  });
  return child;
};
syncBuiltinESMExports();
`);
  try {
    const apps = mode.startsWith("interrupt") ? "gin,nextjs" : mode === "success" ? "nextjs" : "gin";
    const result = spawnSync(process.execPath, ["--import", pathToFileURL(hook).href, join(here, "run.mjs"), round, "--apps", apps, "--check-only",
      ...(runtimeVersions ? ["--runtime-versions"] : [])], {
      cwd: repo, encoding: "utf8", windowsHide: true, timeout: 15000, env: { ...process.env, DOCKER_DEFAULT_PLATFORM: "linux/amd64" },
    });
    const fallback = runtimeVersions === "hex name fallback";
    const probeInterrupted = typeof runtimeVersions === "string" && runtimeVersions.startsWith("interrupt ");
    assert.equal(result.status, mode === "success" && !fallback && !probeInterrupted && (!pull || pull === "resumes") ? 0 : 1, result.stderr + result.stdout);
    const summary = JSON.parse(readFileSync(join(folder, "summary.json"), "utf8"));
    const trace = JSON.parse(readFileSync(journal, "utf8"));
    if (pull) {
      const attempts = trace.journal.flatMap((args, i) => args[0] === "pull" ? [[...args, trace.commandDeadlines[i]]] : []);
      assert.deepEqual(attempts, Array(pull === "denied" ? 1 : 2).fill(["pull", checkerImage, 600_000]));
      assert.equal(readFileSync(join(folder, "pull-checker.log"), "utf8"), pull === "denied" ? "attempt 1\nregistry denied" : "attempt 1\nattempt 2\n");
      assert.equal(summary.complete, pull === "resumes");
      if (pull === "resumes") assert.equal(summary.apps.nextjs.checks.api.jsonRecords, 500);
      else assert.match(summary.failures[0].error, pull === "denied" ? /registry denied/ : /timeout after 600000 ms/);
      return;
    }
    if (mode.startsWith("interrupt")) return verifyInterrupt(mode, summary, folder, trace.journal);
    if (probeInterrupted) {
      assert.equal(summary.complete, false);
      assert.ok(summary.failures.some(({ error }) => /interrupt/i.test(error)));
      assert.equal(summary.apps.nextjs.checks.fixture.jsonRecords, 500, "fixture parity reached the probe");
      assert.deepEqual(summary.apps.nextjs.runtimeObservation, { status: "unavailable", reason: "probe-failed" });
      assert.deepEqual(summary.cleanupFailures, []);
      const name = `${summary.runId}-nextjs-version`, containerId = idOf(name);
      const dispatched = runtimeVersions !== "interrupt before probe";
      assert.equal(trace.journal.filter(args => args.includes("--cidfile")).length, dispatched ? 1 : 0);
      assert.equal(trace.journal.filter(args => args[0] === "ps" && args.includes(`name=^/${name}$`)).length,
        runtimeVersions === "interrupt without probe acknowledgement" ? 1 : 0, "only an unacknowledged dispatch needs look-up");
      const removals = trace.journal.flatMap((args, i) => args[0] === "rm" && [containerId, name].includes(args.at(-1)) ? [i] : []);
      assert.equal(removals.length, dispatched ? 1 : 0);
      if (dispatched) {
        const [removed] = removals;
        assert.deepEqual(trace.journal.slice(removed - 1, removed + 1), [
          ["inspect", "--type", "container", containerId], ["rm", "-f", "-v", containerId],
        ]);
      }
      assert.equal(existsSync(join(folder, "fixture", "nextjs", ".runtime-version.cid")), false);
      assert.deepEqual(JSON.parse(readFileSync(join(folder, "cleanup.json"), "utf8")), { runId: summary.runId, containers: [], networks: [] });
      for (const published of [JSON.stringify(summary), readFileSync(join(folder, "run.log"), "utf8"), result.stdout, result.stderr]) {
        assert.doesNotMatch(published, /synthetic-private-probe-/);
      }
      return;
    }
    if (mode === "success") {
      assert.equal(summary.complete, !fallback);
      if (fallback) assert.match(summary.cleanupFailures[0]?.error, /ownership|not owned/);
      else assert.deepEqual(summary.cleanupFailures, []);
      assert.equal(trace.journal.length, trace.commandDeadlines.length);
      const probe = trace.journal.flatMap((args, index) => args.includes("--cidfile") ? [index] : []);
      const image = "sha256:" + "a".repeat(64), name = summary.runId + "-nextjs-version", containerId = idOf(name);
      assert.equal(probe.length, runtimeVersions ? 1 : 0);
      assert.ok(!trace.journal.some(args => args[0] === "exec"));
      if (typeof runtimeVersions === "string") {
        assert.deepEqual(summary.apps.nextjs.runtimeObservation, { status: "unavailable", reason:
          runtimeVersions === "oversized output" ? "probe-output-limit" : "unbound-image" });
        assert.equal(trace.journal.some(args => args[0] === "rm" && args.at(-1) === containerId), !fallback);
        assert.ok(!trace.journal.some(args => args[0] === "rm" && args.at(-1) === idOf(containerId)));
        assert.equal(existsSync(join(folder, "fixture", "nextjs", ".runtime-version.cid")), false);
        return;
      } else if (runtimeVersions) {
        const [index] = probe;
        assert.deepEqual(summary.apps.nextjs.runtimeObservation, { status: "observed", imageId: image, engine: "node", version: "26.13.1" });
        assert.deepEqual(trace.journal.slice(index, index + 4), [
          ["run", "--name", name, "--label", "run.corten.catalog=" + summary.runId, "--cidfile", join(folder, "fixture", "nextjs", ".runtime-version.cid"),
            "--pull=never", "--network=none", "--no-healthcheck", "--log-driver=none", "--cap-drop=ALL", "--security-opt=no-new-privileges",
            "--env", "HTTP_PROXY=", "--env", "http_proxy=", "--env", "HTTPS_PROXY=", "--env", "https_proxy=",
            "--env", "NO_PROXY=", "--env", "no_proxy=", "--env", "FTP_PROXY=", "--env", "ftp_proxy=", "--env", "ALL_PROXY=", "--env", "all_proxy=",
            "--cpus=1", "--memory=256m", "--pids-limit=256", "--entrypoint", "node", image, "--version"],
          ["inspect", "--type", "container", containerId], ["inspect", "--type", "container", containerId], ["rm", "-f", "-v", containerId],
        ]);
        assert.equal(trace.commandDeadlines[index], 10_000);
        assert.ok(trace.commandDeadlines.slice(index + 1, index + 4).every(limit => limit > 0 && limit <= 10_000));
        trace.journal.splice(index, 4);
        trace.commandDeadlines.splice(index, 4);
      } else {
        assert.equal(Object.hasOwn(summary.options, "runtimeVersions"), false);
        assert.equal(Object.hasOwn(summary.apps.nextjs, "runtimeObservation"), false);
      }
      assert.ok(trace.journal.every(args => !args.includes("--no-trunc")));
      // Only setup, the upstream image pull and the attached browser checks exceed 30 s.
      const longer = trace.journal.flatMap(([command], i) => trace.commandDeadlines[i] === 30_000 ? [] : [[command, trace.commandDeadlines[i]]]);
      assert.deepEqual(longer, [
        ["create", 600_000], ["start", 120_000],
        ["run", 120_000], ["create", 120_000], ["start", 900_000], // fixture
        ["run", 120_000], ["create", 120_000], ["start", 900_000], // API
      ]);
      let normalized = JSON.stringify([trace.journal, trace.commandDeadlines]);
      for (const suffix of ["upstream", "nextjs", "nextjs-check"]) normalized = normalized.replaceAll(idOf(`${summary.runId}-${suffix}`), `ID_${suffix}`);
      normalized = normalized.replaceAll(summary.runId, "RUN_ID").replaceAll(round, "ROUND");
      return `${trace.journal.length} Docker calls, argv and timeout SHA-256 ${createHash("sha256").update(normalized).digest("hex")}`;
    }
    if (late) return verifyLateCreate(mode, summary, folder, trace);
    const createFailed = ["daemon error", "registry error", "prepare timeout"].includes(mode);
    assert.deepEqual(JSON.parse(readFileSync(timers, "utf8")), createFailed ? [["create", 600000]] : [["create", 600000], ["start", 120000]]);
    const preparation = readFileSync(join(folder, "prepare-upstream.log"), "utf8");
    assert.equal(summary.complete, false);
    assert.deepEqual(summary.apps.gin.checks, {}); assert.deepEqual(summary.apps.gin.runs, {});
    assert.deepEqual(summary.cleanupFailures, []);
    assert.deepEqual(JSON.parse(readFileSync(join(folder, "cleanup.json"), "utf8")), { runId: summary.runId, containers: [], networks: [] });
    if (createFailed || mode === "start error") {
      assert.equal(summary.failures.length, 1);
      assert.equal(summary.failures[0].stage, createFailed ? "upstream preparation" : "upstream startup");
      const nativeError = { "daemon error": /daemon lost the create response/, "registry error": /registry denied the pinned image pull/,
        "prepare timeout": /timeout after 600000 ms/, "start error": /failed to start upstream process/ }[mode];
      assert.match(summary.failures[0].error, nativeError);
      if (mode === "prepare timeout") assert.doesNotMatch(preparation, /uninterrupted client exit/);
      if (createFailed && mode !== "prepare timeout") assert.match(preparation, nativeError);
      assert.equal(summary.tools, undefined);
      return;
    }
    if (mode === "cached" || stall) assert.doesNotMatch(preparation, /pulled pin/);
    else assert.match(preparation, /pulled pin for linux\/amd64/);
    assert.equal(summary.tools.upstream.image, upstreamImage);
    const failure = (source) => {
      const found = summary.failures.find((f) => f.app === "gin" && f.source === source && f.stage === "checks");
      assert.ok(found, JSON.stringify(summary.failures)); return found.error;
    };
    if (!stall?.startup) {
      assert.match(failure("api"), /AssertionError: desktop-light js=false record_1: article styles at 0\nFailed-check evidence unavailable or invalid: ENOENT/);
      if (stall?.command !== "run") assert.match(failure("fixture"), /native startup failed.*\nopen \/fixtures\/catalog.json: permission denied/);
    }
    assert.equal(summary.checksPassed, false);
    if (stall?.startup) verifyStartupStalls(stall, summary, folder, trace);
    else if (stall?.unwritable) verifyUnwritable(summary, folder, trace);
    else if (stall?.replace) verifyReplaced(summary, folder, trace);
    else if (stall) verifyStall(stall, summary, folder, trace);
  } finally {
    if (existsSync(holder)) try { process.kill(Number(readFileSync(holder, "utf8"))); } catch {}
    assert.equal(dirname(folder), join(here, "results")); rmSync(folder, { recursive: true, force: true });
    assert.equal(dirname(scratch), tmpdir()); rmSync(scratch, { recursive: true, force: true });
  }
}

function verifyInterrupt(mode, summary, folder, journal) {
  const dispatched = mode === "interrupt during parity start";
  const name = `${summary.runId}-gin`, id = idOf(name);
  assert.equal(summary.complete, false);
  assert.equal(summary.checksPassed, false);
  assert.ok(summary.failures.some(row => /interrupt/i.test(row.error)));
  assert.equal(summary.failures.some(row => row.app && !(dispatched && row.app === "gin" && row.source === "fixture")), false,
    "only a dispatched cell may have failures");
  assert.deepEqual(summary.cleanupFailures, []);
  assert.deepEqual(JSON.parse(readFileSync(join(folder, "cleanup.json"))), { runId: summary.runId, containers: [], networks: [] });
  for (const [source, app] of [["fixture", "gin"], ["fixture", "nextjs"], ["api", "gin"], ["api", "nextjs"]])
    assert.equal(existsSync(join(folder, source, app)), dispatched && app === "gin" && source === "fixture");
  assert.equal(journal.filter(args => args[0] === "run" && args.some(arg => arg.startsWith("CATALOG_SOURCE="))).length, dispatched ? 1 : 0);
  const lookups = journal.filter(args => args[0] === "ps" && args.includes("--no-trunc")).flat().filter(arg => arg.startsWith("name="));
  assert.deepEqual(lookups, dispatched ? [`name=^/${name}$`] : [], "never reconcile an unstarted name");
  if (dispatched) {
    const receipt = JSON.parse(readFileSync(join(folder, "fixture/gin/app-start.failure.json")));
    assert.equal(receipt.exit.interrupted, true);
    assert.equal(receipt.lifetime.stopped, "interrupt");
    const removal = journal.findIndex(args => args[0] === "rm" && args.at(-1) === id);
    assert.ok(removal > 0);
    assert.deepEqual(journal[removal - 1], ["inspect", "--type", "container", id]);
    assert.deepEqual(journal[removal], ["rm", "-f", "-v", id]);
  }
}

function verifyLateCreate(mode, summary, folder, { journal, stallDeadlines, commandDeadlines }) {
  const name = `${summary.runId}-gin`, id = idOf(name);
  assert.deepEqual(stallDeadlines, [120000]);
  assert.equal(summary.complete, false);
  const receipt = JSON.parse(readFileSync(join(folder, "fixture/gin/app-start.failure.json"), "utf8"));
  assert.equal(receipt.exit.expired, true);
  assert.equal(receipt.lifetime.stdout.bytes, 0);
  assert.equal(receipt.lifetime.stderr.bytes, 0);
  const refusal = mode.endsWith("foreign name") ? "not owned by this run" : "not inspected";
  assert.equal(receipt.refusal, refusal);
  assert.equal(receipt.inspect, null);
  assert.equal(receipt.events, null);
  assert.match(summary.failures.find(row => row.source === "fixture" && row.stage === "checks").error, /timeout after 120000 ms/);
  const logs = JSON.parse(readFileSync(join(folder, "fixture/gin/app.log.failure.json"), "utf8"));
  assert.equal(logs.refusal, refusal);
  assert.equal(logs.id, null);
  assert.equal(logs.events, null);
  assert.equal(existsSync(join(folder, "api/gin/app-start.failure.json")), false, "the added API create must not collide with the old one");
  const api = journal.findIndex(args => args[0] === "run" && args.includes(name) && args.includes("CATALOG_SOURCE=api"));
  const removal = journal.findIndex(args => args[0] === "rm" && args.at(-1) === id);
  const failed = {
    "late app create absent": /no owned container appeared/,
    "late app create foreign name": /no owned container appeared/,
    "late app create foreign ID": /not owned by this run/,
    "late app create different ID": /not owned by this run/,
    "late app create malformed listing": /inventory did not return full IDs/,
    "late app create stalled lookup": /^failed app start lookup: deadline; cleanup unconfirmed$/,
    "late app create lookup refused": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create broken name filter": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create broken name filter foreign": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create broken name filter renamed": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create broken name filter other": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create broken name filter sweep failed": /^failed app start lookup: exit 42; cleanup unconfirmed$/,
    "late app create removal refused": /^failed app start removal: exit 44; cleanup unconfirmed$/,
    "late app create final inventory failed": /^final container inventory: exit 43; cleanup unconfirmed$/,
  }[mode];
  const sweepOwned = mode.endsWith("broken name filter") || mode.endsWith("other");
  const attemptedRemoval = !failed || sweepOwned || mode.endsWith("removal refused") || mode.endsWith("final inventory failed");
  const canReuse = !failed || mode.endsWith("final inventory failed");
  if (attemptedRemoval) {
    assert.ok(removal > 0);
    assert.deepEqual(journal[removal - 1], ["inspect", "--type", "container", id]);
    assert.deepEqual(journal[removal], ["rm", "-f", "-v", id]);
  } else assert.equal(removal, -1);
  if (canReuse) assert.ok(api > removal, "remove the late fixture by ID before reusing the name for API");
  else {
    assert.equal(api, -1, "never reuse the name of an unresolved create");
    assert.deepEqual(journal.filter(args => args[0] === "rm").map(args => args.at(-1)).sort(),
      [idOf(`${summary.runId}-upstream`), ...(sweepOwned ? [id] : mode.endsWith("removal refused") ? [id, id] : [])].sort());
    assert.equal(journal.some(args => args[0] === "logs" && args.at(-1) === id), false);
  }
  assert.ok(journal.every(args => args[0] !== "rm" || /^[0-9a-f]{64}$/.test(args.at(-1))));
  assert.equal(journal.some(args => args[0] === "inspect" && args.at(-1) === "shortid"), false);
  if (/malformed listing|lookup refused|sweep failed/.test(mode))
    assert.equal(journal.some(args => args[0] === "inspect" && args.at(-1) === id), false);
  assert.equal(journal.some(args => args[0] === "events"), false);
  const lookups = journal.flatMap((args, i) => args[0] === "ps" && args.includes("--no-trunc") && args.includes(`name=^/${name}$`) ? [commandDeadlines[i]] : []);
  assert.ok(lookups.length && lookups.every(ms => ms > 0 && ms <= 10000));
  if (mode.endsWith("absent") || mode.endsWith("foreign name")) assert.equal(lookups.length, 1);
  if (mode.endsWith("stalled lookup")) {
    assert.equal(lookups.length, 2);
    assert.ok(lookups[1] > 0 && lookups[1] <= 3000, "the second lookup gets the remaining budget only");
  }
  if (mode.includes("broken name filter")) {
    assert.equal(lookups.length, 1, "do not repeat the broken name filter");
    const inspection = journal.findIndex(args => args[0] === "inspect" && args.at(-1) === id);
    const networkRemoval = journal.findIndex(args => args[0] === "network" && args[1] === "rm");
    const inventories = journal.flatMap((args, i) => args[0] === "ps" && args.includes(`label=run.corten.catalog=${summary.runId}`) && !args.some(a => a.startsWith("name=")) ? [i] : []);
    assert.equal(inventories.length, 2);
    assert.ok(inventories[0] < networkRemoval && inventories[1] > networkRemoval);
    assert.deepEqual(journal[inventories[0]], ["ps", "-a", "--no-trunc", "--filter", `label=run.corten.catalog=${summary.runId}`, "--format", "{{.ID}}\t{{.Names}}"]);
    if (!mode.endsWith("sweep failed")) {
      assert.ok(inventories[0] < inspection && inspection < networkRemoval, "verify the candidate before network teardown");
      assert.ok(commandDeadlines[inspection] > 0 && commandDeadlines[inspection] <= 6000, "inspect shares the label inventory's budget");
    }
    if (sweepOwned) {
      assert.ok(removal < networkRemoval);
      assert.ok(commandDeadlines[removal] > 0 && commandDeadlines[removal] <= commandDeadlines[inspection]);
      assert.equal(summary.cleanupFailures.length, mode.endsWith("other") ? 2 : 1, "retain the initial refusal despite later cleanup");
    } else assert.match(summary.cleanupFailures[1]?.error ?? "", mode.endsWith("sweep failed")
      ? /^failed app start label inventory: exit 45; cleanup unconfirmed$/ : /not owned by this run/);
  }
  assert.ok(!JSON.stringify(summary).includes(cleanupCanary), "new cleanup failures must not publish daemon stderr");
  if (failed) assert.match(summary.cleanupFailures[0]?.error ?? "", failed);
  else assert.deepEqual(summary.cleanupFailures, []);
  if (mode.endsWith("final inventory failed")) {
    assert.equal(existsSync(join(folder, "cleanup.json")), false, "no invented empty inventory after a failed query");
  } else {
    const containers = mode.endsWith("other") ? [idOf(`${summary.runId}-other`)] : /different ID|renamed|malformed listing|removal refused|sweep failed/.test(mode) ? [id] : [];
    assert.deepEqual(JSON.parse(readFileSync(join(folder, "cleanup.json"), "utf8")), { runId: summary.runId, containers, networks: [] });
    if (containers.length) assert.match(summary.cleanupFailures.at(-1).error, /owned containers remain/);
  }
}

function verifyStall(stall, summary, folder, { journal, stallDeadlines }) {
  const name = `${summary.runId}-gin`, id = idOf(name);
  const timeout = stall.command === "run" ? 120_000 : 30_000;
  assert.deepEqual(stallDeadlines, [timeout]);
  const found = summary.failures.filter((f) => f.app === "gin" && f.source === stall.source && f.stage === stall.stage);
  assert.equal(found.length, 1, JSON.stringify(summary.failures));
  // Logs are read by the owned container's immutable ID, not its name.
  assert.match(found[0].error, new RegExp(stall.command === "run" ? `docker run --name ${name}` : `docker logs ${id}:`));
  // The fake shortens only the timer; the runner still reports its configured bound.
  assert.match(found[0].error, new RegExp(`timeout after ${timeout} ms`));
  const receipt = JSON.parse(readFileSync(join(folder, stall.receipt), "utf8"));
  assert.equal(receipt.schema, "catalog-command-failure/v1");
  assert.equal(receipt.container, name);
  assert.deepEqual(receipt.exit, { code: receipt.exit.code, signal: receipt.exit.signal, expired: true, interrupted: false });
  const life = receipt.lifetime;
  assert.equal(life.command[0], "docker"); assert.equal(life.timeoutMs, timeout); assert.equal(life.stopped, "deadline");
  assert.ok(life.stdout.bytes > 0 && life.stdout.firstMs !== null && life.stdout.lastMs <= life.stoppedMs, "output preceded the stall");
  assert.ok(life.stoppedMs >= stall.ms - 100, "stopped at the deadline");
  if (stall.held) {
    assert.match(found[0].error, /timeout after 120000 ms; the client exited 0 at \d+ ms but its output stayed open/);
    assert.equal(life.exitCode, 0); assert.ok(life.exitMs < life.stoppedMs, "the client exited before the deadline");
    assert.ok(life.releasedMs >= life.stoppedMs && life.settledMs >= life.releasedMs, "the runner stopped reading the held pipes");
  } else {
    assert.ok(life.exitMs >= life.stoppedMs && life.closeMs >= life.exitMs && life.settledMs >= life.closeMs, "the client ran until stopped");
    assert.equal(life.releasedMs, null);
  }
  assert.deepEqual(receipt.diagnosticErrors, []);
  assert.equal(receipt.refusal, null); assert.equal(receipt.inspect.id, id);
  assert.equal(typeof receipt.inspect.state.running, "boolean");
  assert.equal(receipt.events.total, 1); assert.equal(receipt.events.recent[0].action, "create");
  if (stall.command === "logs") {
    const bytes = readFileSync(join(folder, "api/gin/app.log"));
    assert.ok(bytes.length > 0);
    assert.deepEqual(life.file, { offset: 0, bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") });
    assert.equal(life.stdout.bytes, bytes.length);
  } else assert.equal(life.file, null);
  // The receipt is taken while the container still exists, before owned cleanup removes it.
  // Both sources reuse the app name, so look for the removal that follows the probes.
  const find = (from, match) => { const i = journal.slice(from).findIndex(match); return i < 0 ? -1 : from + i; };
  const state = find(0, (args) => ["inspect", "--type", "container", name].every((arg, i) => args[i] === arg));
  const events = find(0, (args) => args[0] === "events" && args.includes(`container=${id}`));
  // remove() deletes by the inspected ID.
  const removal = find(Math.max(state, events), (args) => args[0] === "rm" && args.at(-1) === id);
  assert.ok(state >= 0 && events >= 0 && removal > Math.max(state, events), JSON.stringify(journal));
  assert.equal(journal.filter((args) => args[0] === "events").length, 1, "exactly one receipt was taken");
  // The receipt still reuses its one ownership check. Teardown independently checks the full ID.
  if (stall.command === "run") {
    assert.equal(journal.slice(0, events).some(args => args[0] === "inspect" && args.at(-1) === id), false);
    assert.deepEqual(journal[removal - 1], ["inspect", "--type", "container", id]);
  }
  if (stall.command === "logs") {
    const logs = journal.filter((args) => args[0] === "logs");
    assert.ok(logs.length > 0 && logs.every((args) => /^[0-9a-f]{64}$/.test(args[1])), JSON.stringify(logs));
  }
}

// Neither a receipt write nor its log line replaces the timeout that failed the collection.
function verifyUnwritable(summary, folder, { stallDeadlines }) {
  assert.deepEqual(stallDeadlines, [30000]);
  const found = summary.failures.filter((f) => f.app === "gin" && f.source === "api" && f.stage === "app logs");
  assert.equal(found.length, 1, JSON.stringify(summary.failures));
  assert.match(found[0].error, new RegExp(`^Error: docker logs ${idOf(`${summary.runId}-gin`)}: timeout after 30000 ms`));
  assert.equal(existsSync(join(folder, "api/gin/app.log.failure.json")), false);
  assert.doesNotMatch(readFileSync(join(folder, "run.log"), "utf8"), /failure receipt/);
}

// The receipt describes the container whose logs were read, A, by its ID; it neither reads B,
// which took the name and label meanwhile, nor queries events once A is gone.
function verifyReplaced(summary, folder, { journal, stallDeadlines }) {
  const name = `${summary.runId}-gin`, a = idOf(name), b = createHash("sha256").update(`${name}#replaced`).digest("hex");
  assert.deepEqual(stallDeadlines, [30000]);
  const found = summary.failures.filter((f) => f.app === "gin" && f.source === "api" && f.stage === "app logs");
  assert.equal(found.length, 1, JSON.stringify(summary.failures));
  assert.match(found[0].error, new RegExp(`^Error: docker logs ${a}: timeout after 30000 ms`));
  const bytes = readFileSync(join(folder, "api/gin/app.log")), text = readFileSync(join(folder, "api/gin/app.log.failure.json"), "utf8");
  const receipt = JSON.parse(text);
  assert.ok(!text.includes(b), "nothing of the replacement");
  const logs = journal.findLastIndex((args) => args[0] === "logs" && args[1] === a);
  assert.deepEqual(journal[logs + 1], ["inspect", "--type", "container", a], "the receipt's only probe is the verified ID");
  assert.equal(journal.filter((args) => args[0] === "events").length, 0, "no events once the verified container is gone");
  assert.equal(receipt.container, name); assert.equal(receipt.id, a);
  assert.equal(receipt.refusal, "verified container gone"); assert.equal(receipt.inspect, null); assert.equal(receipt.events, null);
  assert.deepEqual(receipt.diagnosticErrors, ["inspect: docker inspect --type container: exit 1"]);
  assert.deepEqual(receipt.lifetime.file, { offset: 0, bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") });
  // Cleanup then removes the replacement, which carries this run's label, by its own ID.
  assert.ok(journal.slice(logs + 2).some((args) => args[0] === "rm" && args.at(-1) === b), JSON.stringify(journal.slice(logs)));
}

// Two startup log collections for one reused container name keep two logs and two receipts,
// each matching its own file.
function verifyStartupStalls(stall, summary, folder, { journal, stallDeadlines }) {
  const name = `${summary.runId}-gin`;
  assert.deepEqual(stallDeadlines, [30000, 30000]);
  for (const [attempt, source] of [[1, "fixture"], [2, "api"]]) {
    const found = summary.failures.filter((f) => f.app === "gin" && f.source === source && f.stage === "checks");
    assert.equal(found.length, 1, JSON.stringify(summary.failures));
    assert.match(found[0].error, new RegExp(`docker logs ${idOf(name)}: timeout after 30000 ms`));
    const log = join(folder, `${name}-startup-${attempt}.log`), bytes = readFileSync(log);
    assert.ok(bytes.toString().startsWith(`[GIN] ${attempt === 1 ? 1 : 3} 200`), "each attempt's log holds only its own output");
    const receipt = JSON.parse(readFileSync(`${log}.failure.json`, "utf8"));
    assert.equal(receipt.stage, "startup logs"); assert.equal(receipt.container, name);
    assert.deepEqual(receipt.lifetime.file, { offset: 0, bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") });
    assert.equal(receipt.inspect.id, idOf(name)); assert.equal(receipt.inspect.state.running, false);
  }
  assert.equal(journal.filter((args) => args[0] === "events").length, 2, "one receipt per failed attempt");
}
