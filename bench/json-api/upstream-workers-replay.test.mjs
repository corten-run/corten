// json-api-producer/v4: the payload upstream on fixed workers. Synthetic evidence only.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import test from "node:test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { descriptor, runtimeContext, scheduledProducerMarker, scheduledProducerSchema, upstreamCommand, upstreamWorkerApparatus,
  upstreamWorkerProducerMarker, upstreamWorkerProducerSchema } from "./contract.mjs";
import { replayTimedRun, readTimedPhase } from "./evidence.mjs";
import { productionFixture } from "./production-fixtures.mjs";
import { deriveProductionPhase, producerProvenance, verifyProducer, verifyProducerSources } from "./production.mjs";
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
});

test("a commit with the fixed-worker launcher requires v4, with every producer source and the recorded apparatus", (t) => {
  const root = temporary(t, "json-upstream-policy-"), noHooks = join(root, "empty-hooks"); mkdirSync(noHooks);
  const git = (...args) => execFileSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
    "-c", "commit.gpgsign=false", "-c", `core.hooksPath=${noHooks}`, ...args], { cwd: root, env: fixtureGitEnv(),
    timeout: 5000, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  git("init", "-q");
  const producer = producerProvenance(upstreamWorkerProducerSchema), dir = join(root, dirname(scheduledProducerMarker));
  mkdirSync(dir, { recursive: true });
  for (const name of Object.keys(producerProvenance(scheduledProducerSchema).sources))
    writeFileSync(join(dir, name), readFileSync(new URL(name, import.meta.url)));
  git("add", "--", "bench/json-api"); git("commit", "-qm", "scheduled producer");
  const scheduled = git("rev-parse", "HEAD");
  assert.equal(producerPolicyAtCommit(scheduled, root), scheduledProducerSchema);
  assert.throws(() => verifyProducerAtCommit(producer, scheduled, root), /cannot read measured JSON producer file: upstream-workers\.mjs/);
  writeFileSync(join(root, upstreamWorkerProducerMarker), readFileSync(new URL("./upstream-workers.mjs", import.meta.url)));
  git("add", "--", "bench/json-api"); git("commit", "-qm", "fixed upstream workers");
  const pooled = git("rev-parse", "HEAD");
  assert.equal(producerPolicyAtCommit(pooled, root), upstreamWorkerProducerSchema);
  verifyProducerAtCommit(producer, pooled, root);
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
