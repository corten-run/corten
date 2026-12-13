// json-api-producer/v4: the payload upstream on fixed workers. Synthetic evidence only.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import test from "node:test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { cpuSettings, cpusetSize, descriptor, payloads, requireUpstreamWorkerCpus, runtimeContext, scheduledProducerMarker, scheduledProducerSchema,
  upstreamCommand, upstreamWorkerApparatus, upstreamWorkerProducerMarker, upstreamWorkerProducerSchema } from "./contract.mjs";
import { replayTimedRun, readTimedPhase, verifyCold, verifyFunctional } from "./evidence.mjs";
import { observations } from "./test-fixtures.mjs";
import { productionFixture } from "./production-fixtures.mjs";
import { deriveProductionPhase, producerProvenance, producerSourcePath, verifyProducer, verifyProducerSources } from "./production.mjs";
import { commandSlackSeconds, upstreamObservationExtraSeconds } from "./phase.mjs";
import { inspectJson, producerPolicyAtCommit, verifyProducerAtCommit } from "./report.mjs";

const head = () => execFileSync("git", ["--no-replace-objects", "rev-parse", "HEAD"], { encoding: "utf8", timeout: 5000 }).trim();
function temporary(t, prefix) {
  const folder = mkdtempSync(join(tmpdir(), prefix));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  return folder;
}
const group = descriptor(), app = group.apps[0], api = group.cases.find((p) => p.source === "api"), fixture = group.cases.find((p) => p.source === "fixture");
// Rederive one saved phase of one cell, after `mutate` changes its raw receipt.
function rederive(f, profile, stage, mutate = () => {}) {
  const run = f.summary.apps[app].runs[profile.key][0], saved = stage === "warmup" ? run.warmup : run.phases[stage];
  const { raw, stream } = readTimedPhase(saved, stage, f.load);
  mutate(raw);
  return deriveProductionPhase(raw, run.identity, stage, f.summary.options, f.summary.tools, runtimeContext(f.summary, profile),
    { stream, priorTailUnobserved: false });
}
const setWorker = (raw, pct) => {
  const rows = raw.upstreamProcesses.processes[1].samples;
  for (let n = 1; n < rows.length; n++) rows[n].cpuUsec = rows[n - 1].cpuUsec + Math.round((rows[n].wallMs - rows[n - 1].wallMs) * 10 * pct);
};

test("v4 replays fixed upstream workers: summed reads, one epoch and a container bound of 80% of its quota", async (t) => {
  const folder = temporary(t, "json-upstream-workers-"), commit = head();
  // 150% of one core: over the single-process bound, under two workers' 160%.
  const f = await productionFixture(folder, { pooled: true, commit, upstreamCpu: () => 150, workerCpu: () => 70 });
  assert.deepEqual(f.summary.failures, []);
  assert.equal(f.summary.producer.schema, upstreamWorkerProducerSchema);
  assert.deepEqual(f.summary.producer.upstream, upstreamWorkerApparatus);
  verifyProducer(f.summary.producer);
  const context = runtimeContext(f.summary, api), run = f.summary.apps[app].runs[api.key][0];
  assert.equal(context.upstreamWorkers, true);
  assert.deepEqual(f.load(run.cold.raw).participants.upstream.configuration.command, upstreamCommand("catalog", true));
  const out = replayTimedRun(run, run.identity, f.summary.options, f.load, f.summary.tools, context);
  for (const phase of Object.values(out.phases)) {
    assert.ok(phase.observationComplete, phase.incompleteReasons.join());
    assert.ok(Math.abs(phase.upstream.processPeakPct["worker-1"] - 70) < 0.01);
    assert.equal(phase.upstream.cpuMaxPct, 150);
  }
  assert.equal(f.load(f.summary.apps[app].runs[fixture.key][0].phases.sat256.raw).upstreamProcesses, undefined,
    "fixture phases read no upstream and sample no upstream process");
  // Strict replay reads the producer at the checkout's commit, as the scheduled controls do.
  const report = inspectJson(f.summary, { load: f.load, commit });
  assert.deepEqual(report.warnings, []);
  assert.equal(report.baseline, true);
  assert.equal(report.apps[app][api.key].timedOutcome, "passed");
});

test("v4 fences each upstream process and the container, sampled and counted", async (t) => {
  const folder = temporary(t, "json-upstream-fence-");
  const f = await productionFixture(folder, { pooled: true, cells: [`${app}/${api.key}`, `${app}/${fixture.key}`] });
  assert.deepEqual(rederive(f, api, "sat256").incompleteReasons, []);
  const reasons = (mutate) => rederive(f, api, "sat256", mutate).incompleteReasons;
  assert.deepEqual(reasons((raw) => setWorker(raw, 79.9)), []);
  // One busy worker is not excused by an idle sibling or an idle container.
  assert.deepEqual(reasons((raw) => setWorker(raw, 80)), ["upstream-worker-lacks-observed-headroom"]);
  assert.deepEqual(reasons((raw) => { for (const s of raw.samples.upstream) s.cpu = 159.9; }), []);
  assert.deepEqual(reasons((raw) => { raw.samples.upstream[1].cpu = 160; }), ["upstream-container-lacks-observed-headroom"]);
  assert.deepEqual(reasons((raw) => { raw.samples.upstream.push({ t: raw.after.at - 1, cpu: 160, mem: 8 }); }),
    ["upstream-container-lacks-observed-headroom"], "a delayed busy row still vetoes headroom");
  assert.deepEqual(reasons((raw) => { raw.counters.upstream.after = raw.counters.upstream.before + Math.ceil(raw.clock.k6DurationMs * 10 * 160); }),
    ["counted-upstream-container-lacks-observed-headroom"]);
  assert.throws(() => rederive(f, api, "warmup", (raw) => setWorker(raw, 85)), /warmup apparatus\/source observation incomplete/);
});

test("v4 refuses worker receipts that do not sum, reset mid-phase, change or are missing", async (t) => {
  const folder = temporary(t, "json-upstream-refusals-");
  const f = await productionFixture(folder, { pooled: true, cells: [`${app}/${api.key}`, `${app}/${fixture.key}`] });
  for (const [label, profile, mutate, pattern] of [
    ["one more read in a worker", api, (raw) => { raw.after.upstreamWorkers.workers[1].requests.synthetic = (raw.after.upstreamWorkers.workers[1].requests.synthetic ?? 0) + 1; },
      /sum of worker counters/],
    ["one fewer finished response", api, (raw) => { raw.settledWorkers.workers[0].responses.completed[200]--; }, /sum of worker observers/],
    ["a reset during the phase", api, (raw) => { for (const s of [raw.after.upstreamWorkers, raw.settledWorkers]) { s.epoch++; for (const w of s.workers) w.epoch++; } },
      /epoch changed during phase/],
    ["a replaced worker", api, (raw) => { raw.after.upstreamWorkers.workers[1].identity.pid = 999; }, /workers changed during phase/],
    ["a missing settled receipt", api, (raw) => { delete raw.settledWorkers; }, /receipts missing/],
    ["no process samples", api, (raw) => { delete raw.upstreamProcesses; }, /process observation differs from producer schema/],
    ["a process absent from the receipt", api, (raw) => { raw.upstreamProcesses.processes[2].identity.pid = 999; }, /process identity differs/],
    ["samples on a fixture phase", fixture, (raw) => { raw.upstreamProcesses = { processes: [] }; }, /process observation differs from producer schema/],
  ]) assert.throws(() => rederive(f, profile, "sat256", mutate), pattern, label);
  // The same processes in the same epoch through the whole run: a consistent reset between phases is refused.
  const run = structuredClone(f.summary.apps[app].runs[api.key][0]);
  const raw = f.load(run.phases.sat64.raw);
  for (const s of [raw.before.upstreamWorkers, raw.after.upstreamWorkers, raw.settledWorkers]) { s.epoch = 7; for (const w of s.workers) w.epoch = 7; }
  run.phases.sat64.raw = f.put(raw);
  assert.throws(() => replayTimedRun(run, run.identity, f.summary.options, f.load, f.summary.tools, runtimeContext(f.summary, api),
    { collectMetricMismatch: true }), /replaced or reset between phases/);
});

test("v3 evidence keeps the single-process upstream and its 80% bound", async (t) => {
  const folder = temporary(t, "json-upstream-v3-");
  const f = await productionFixture(folder, { scheduled: true, cells: [`${app}/${api.key}`], upstreamCpu: (stage) => stage === "sat256" ? 80 : 10 });
  assert.equal(f.summary.producer.schema, scheduledProducerSchema);
  const context = runtimeContext(f.summary, api), run = f.summary.apps[app].runs[api.key][0];
  assert.equal(context.upstreamWorkers, undefined);
  assert.deepEqual(f.load(run.cold.raw).participants.upstream.configuration.command, upstreamCommand("catalog", false));
  assert.deepEqual(run.phases.sat256.metrics.incompleteReasons, ["single-process-upstream-lacks-observed-headroom"]);
  assert.equal(run.phases.sat256.metrics.upstream.processPeakPct, undefined);
  assert.throws(() => rederive(f, api, "sat64", (raw) => { raw.settledWorkers = {}; }), /differ from producer schema/);
  assert.throws(() => rederive(f, api, "sat64", (raw) => { raw.upstreamProcesses = {}; }), /differs from producer schema/);
  // Its cold probe carries no worker receipts, and may not gain them.
  const cold = f.load(run.cold.raw);
  assert.ok(verifyCold(cold, run.identity, f.summary.options, context));
  assert.throws(() => verifyCold({ ...cold, upstreamWorkers: {} }, run.identity, f.summary.options, context), /differ from producer schema/);
});

test("a commit with the fixed-worker launcher requires v4, with every producer source and the recorded apparatus", (t) => {
  const root = temporary(t, "json-upstream-policy-"), noHooks = join(root, "empty-hooks"); mkdirSync(noHooks);
  const git = (...args) => execFileSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
    "-c", "commit.gpgsign=false", "-c", `core.hooksPath=${noHooks}`, ...args], { cwd: root, env: fixtureGitEnv(),
    timeout: 30000, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  git("init", "-q");
  const producer = producerProvenance(upstreamWorkerProducerSchema), dir = join(root, dirname(scheduledProducerMarker));
  mkdirSync(dir, { recursive: true });
  for (const name of Object.keys(producerProvenance(scheduledProducerSchema).sources))
    writeFileSync(join(dir, name), readFileSync(new URL(name, import.meta.url)));
  git("add", "--", "bench/json-api"); git("commit", "-qm", "scheduled producer");
  const scheduled = git("rev-parse", "HEAD");
  assert.equal(producerPolicyAtCommit(scheduled, root), scheduledProducerSchema);
  assert.throws(() => verifyProducerAtCommit(producer, scheduled, root), /cannot read measured JSON producer file: upstream-workers\.mjs/);
  // The pool's own servers are named by repository path, beside the json-api sources.
  assert.deepEqual(Object.keys(producer.sources).filter((name) => name.includes("/")),
    ["bench/catalog/upstream-workers.mjs", "bench/catalog/upstream.mjs", "bench/marketplace/upstream.mjs"]);
  for (const name of Object.keys(producer.sources)) {
    const target = join(root, producerSourcePath(name)); mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, readFileSync(new URL(`../../${producerSourcePath(name)}`, import.meta.url)));
  }
  git("add", "--", "bench"); git("commit", "-qm", "fixed upstream workers");
  const pooled = git("rev-parse", "HEAD");
  assert.equal(producerPolicyAtCommit(pooled, root), upstreamWorkerProducerSchema);
  verifyProducerAtCommit(producer, pooled, root);
  writeFileSync(join(root, "bench/marketplace/upstream.mjs"), "different server\n");
  git("add", "--", "bench"); git("commit", "-qm", "substituted server");
  assert.throws(() => verifyProducerAtCommit(producer, git("rev-parse", "HEAD"), root), /differs from measured commit: bench\/marketplace\/upstream\.mjs/);
  assert.throws(() => verifyProducerSources({ ...producer, upstream: { ...upstreamWorkerApparatus, workers: 3 } }, () => null, "measured"),
    /upstream worker apparatus differs/);
  assert.throws(() => verifyProducerSources({ ...producerProvenance(scheduledProducerSchema), upstream: upstreamWorkerApparatus }, () => null, "measured"),
    /upstream worker apparatus differs/);
  const missing = structuredClone(producer); delete missing.upstream;
  assert.throws(() => verifyProducer(missing), /differ from verifier/);
  writeFileSync(join(root, upstreamWorkerProducerMarker), "different launcher\n");
  git("add", "--", "bench/json-api"); git("commit", "-qm", "substituted launcher");
  assert.throws(() => verifyProducerAtCommit(producer, git("rev-parse", "HEAD"), root), /differs from measured commit: upstream-workers\.mjs/);
});

test("v4 needs one CPU per fixed worker: the runner refuses a narrower pin and replay refuses its evidence", async (t) => {
  for (const [pin, size] of [[undefined, null], ["2-3", 2], ["2,5", 2], ["2-5", 4]]) {
    assert.equal(cpusetSize(cpuSettings({ JSON_API_API_CPUS: pin }).api.cpuset), size);
    requireUpstreamWorkerCpus(cpuSettings({ JSON_API_API_CPUS: pin }).api);
  }
  // Two workers sharing CPU 2 would each sit near half a core and the container near 100%.
  for (const pin of ["2", "7"]) assert.throws(() => requireUpstreamWorkerCpus(cpuSettings({ JSON_API_API_CPUS: pin }).api),
    /JSON_API_API_CPUS must name at least 2 CPUs/);
  assert.throws(() => requireUpstreamWorkerCpus({ ...cpuSettings({}).api, quota: 1 }), /quota differs/);
  const folder = temporary(t, "json-upstream-pins-");
  const f = await productionFixture(folder, { pooled: true, cells: [`${app}/${api.key}`, `${app}/${fixture.key}`] });
  const narrow = (identity) => ({ ...identity, cpus: { ...identity.cpus, api: cpuSettings({ JSON_API_API_CPUS: "2" }).api } });
  for (const profile of [api, fixture]) {
    const run = f.summary.apps[app].runs[profile.key][0], { raw, stream } = readTimedPhase(run.phases.sat64, "sat64", f.load);
    assert.throws(() => deriveProductionPhase({ ...raw, identity: narrow(raw.identity) }, narrow(run.identity), "sat64", f.summary.options,
      f.summary.tools, runtimeContext(f.summary, profile), { stream }), /JSON_API_API_CPUS must name at least 2 CPUs/);
  }
});

test("v4 gives the workers' observation longer than the load command's timeout", () => {
  // phase.mjs begins the observation before it starts the load command; the workers end it
  // 25 s after the length given, and accept at most 325 s, enough for the longest phase.
  assert.ok(upstreamObservationExtraSeconds >= 15);
  assert.ok(300 + upstreamObservationExtraSeconds <= 325);
  assert.equal(commandSlackSeconds, 25);
  // The pooled fixture's load command also refuses a phase whose observation would end
  // first (production-fixtures.mjs), so every pooled fixture here checks capturePhase.
});

test("v4 functional checks and cold probes recheck every worker receipt", async (t) => {
  const folder = temporary(t, "json-upstream-functional-");
  const f = await productionFixture(folder, { pooled: true, cells: [`${app}/${api.key}`] });
  const records = payloads[api.payload].records(), checked = f.summary.apps[app].checks[api.key];
  const events = f.load(checked.raw).events, verify = (list) => verifyFunctional(checked.functional, list, api, records, { pooled: true });
  assert.equal(verify(events), true);
  const counters = events.flatMap((e, i) => e.kind === "control" && e.method === "GET" ? [i] : []);
  const edit = (index, change) => {
    const copy = structuredClone(events), body = JSON.parse(copy[index].body); change(body); copy[index].body = JSON.stringify(body); return copy;
  };
  assert.throws(() => verify(edit(counters[0], (b) => { b.workers[1].requests.extra = 1; })), /sum of worker counters/);
  assert.throws(() => verify(edit(counters[0], (b) => { delete b.workers; })), /receipts missing/);
  assert.throws(() => verify(edit(counters[1], (b) => { b.workers[0].identity.pid = 999; })), /functional upstream workers replaced/);
  assert.throws(() => verify(edit(counters[1], (b) => { b.epoch = 1; for (const w of b.workers) w.epoch = 1; })), /did not reach every worker/);
  // v3 functional evidence carries no worker receipts and is read as before.
  assert.equal(verifyFunctional(checked.functional, observations(api, records), api, records), true);

  const run = f.summary.apps[app].runs[api.key][0], context = runtimeContext(f.summary, api), cold = f.load(run.cold.raw);
  assert.ok(verifyCold(cold, run.identity, f.summary.options, context));
  for (const [mutate, pattern] of [
    [(c) => { c.upstreamWorkers.after.workers[0].requests.extra = 1; }, /sum of worker counters/],
    [(c) => { c.upstreamWorkers.after.epoch++; for (const w of c.upstreamWorkers.after.workers) w.epoch++; }, /changed during cold probe/],
    [(c) => { delete c.upstreamWorkers; }, /receipts missing/],
  ]) { const bad = structuredClone(cold); mutate(bad); assert.throws(() => verifyCold(bad, run.identity, f.summary.options, context), pattern); }
});
