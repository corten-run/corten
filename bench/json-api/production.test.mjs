import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import test from 'node:test';
import { inspectJson, recheckSavedPhases, renderJson } from './report.mjs';
import { descriptor, runtimeContext, loadConfig, deriveLoad, timingPlan, scheduledProducerSchema, upstreamObservationTailMs } from './contract.mjs';
import { appendFileSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { gateFunctionalFixture, productionFixture, phaseFixture } from './production-fixtures.mjs';
import { deriveProductionPhase } from './production.mjs';
import { capturePhase, withPhaseCleanup } from './phase.mjs';
import { readFixedStreamSync } from './fixed-stream.mjs';
import { loadResourceCaptureSchema } from './load-resource-proof.mjs';
import { writer, reader } from './artifacts.mjs';
import { deriveTimedObservation, timedCaseProjection } from './timed-outcomes.mjs';
import { joinWorkers, replayTimedRun, verifyAggregates, verifyCold } from './evidence.mjs';
import { isDeepStrictEqual } from 'node:util';

test('production v2 dispatch retains missing matrix cells instead of rejecting the schema', () => {
  const group = descriptor();
  const report = inspectJson({ schema: 'json-api-results/v2', group, options: { apps: group.apps, group: 'json-api', round: 'j1', passes: 1 }, round: 'j1' }, { load() { throw new Error('missing'); } });
  assert.equal(report.attemptComplete, false);
  assert.deepEqual(Object.keys(report.apps), group.apps);
  for (const rows of Object.values(report.apps)) for (const row of Object.values(rows)) {
    assert.equal(row.projection.cells.length, 1);
    assert.equal(row.projection.cells[0].phases.fixed.state, 'missing');
  }
});

test('scheduled replay requires app sysctls, both upstream workers and per-process headroom', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-scheduled-socket-replay-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const group = descriptor(), app = group.apps[0], profile = group.cases.find(p => p.source === 'api');
  const commit = execFileSync('git', ['--no-replace-objects', 'rev-parse', 'HEAD'], { encoding: 'utf8', timeout: 5000 }).trim();
  const f = await productionFixture(folder, { scheduled: true, commit });
  assert.deepEqual(f.summary.failures, []);
  const entry = f.summary.apps[app], run = entry.runs[profile.key][0];
  const context = runtimeContext(f.summary, profile);
  const replay = (pass) => replayTimedRun(pass, run.identity, f.summary.options, f.load, f.summary.tools, context);
  const expected = { 'net.ipv4.ip_local_port_range': '1024 65535', 'net.ipv4.tcp_tw_reuse': '1' };
  const receipts = [[['cold'], f.load(run.cold.raw).runtime]];
  for (const [stage, saved] of [['warmup', run.warmup], ...Object.entries(run.phases)]) {
    const raw = f.load(saved.raw);
    for (const side of ['before', 'after']) receipts.push([[stage, side], raw[side].runtime]);
  }
  assert.equal(receipts.length, 9);
  for (const [label, runtime] of receipts) assert.deepEqual(runtime.configuration.sysctls, expected, label.join('/'));
  const out = replay(run);
  assert.ok(out.window);
  const previous = out.window.lastWorkers;
  const next = structuredClone(previous);
  next.control.workers[0].identity.pid += 10;
  assert.throws(() => joinWorkers(previous, next), /worker changed between cases/);
  assert.throws(() => joinWorkers(previous, { ...previous, samples: out.window.firstWorkers.samples }), /counters reset/);
  assert.deepEqual(Object.keys(out.phases), ['fixed', 'sat64', 'sat256']);
  assert.ok(Object.values(out.phases).every(p => p.observationComplete && p.targetOutcome === 'passed'));
  const api = f.load(run.phases.sat64.raw);
  const derive = raw => deriveProductionPhase(raw, run.identity, 'sat64', f.summary.options, f.summary.tools, context);
  api.samples.upstream[0].cpu = 120;
  assert.equal(derive(api).observationComplete, true, 'two workers can use more than one core');
  // The second pair precedes a tick at +1570 ms merged with its 230 ms tail.
  for (const pair of [[620, 1150], [360, 830]]) {
    const delayed = structuredClone(api);
    const ticks = delayed.processes[1].samples;
    const stop = delayed.command.clock.finishedAt + upstreamObservationTailMs;
    delayed.after.at = stop + 10;
    delayed.settledAt = stop + 20;
    for (const [i, afterExit] of [...pair, upstreamObservationTailMs].entries()) {
      const row = ticks.at(i - 3), at = delayed.command.clock.finishedAt + afterExit;
      for (const key of ['beginNs', 'endNs']) row[key] = String(Number(row[key]) + (at - row.wallMs) * 1e6);
      row.wallMs = at;
    }
    assert.ok(stop - ticks.at(-2).wallMs >= 250, 'Catalog must retain the second delayed tick');
    assert.equal(derive(delayed).observationComplete, true);
  }
  for (const change of [
    r => { r.samples.upstream[0].cpu = 160; },
    r => { r.samples.upstream.push({ t: r.after.at, cpu: 160, mem: 8 }); },
    r => { r.counters.upstream.after = r.counters.upstream.before + r.clock.k6DurationMs * 1600; },
    r => { // 370 ms of CPU in as little as 410 ms between reads, not 500 ms.
      const rows = r.processes[1].samples;
      rows[2].endNs = String(Number(rows[2].beginNs) + 90000000);
      for (const row of rows.slice(3)) row.cpuUsec = rows[2].cpuUsec + 370000;
    },
    ...[0, 1, 2].map(i => r => {
      const rows = r.processes[i].samples;
      for (const s of rows.slice(3)) s.cpuUsec = rows[2].cpuUsec + 425000; // 85% for 500 ms, then idle
    }),
    r => { for (const s of r.processes[2].samples) s.cpuUsec = Math.round((s.wallMs - r.command.clock.startedAt) / 3900 * r.clock.k6DurationMs * 800); },
  ]) {
    const busy = structuredClone(api); change(busy);
    assert.match(derive(busy).incompleteReasons.join(','), /lacks-observed-headroom/);
  }
  for (const change of [
    r => r.processes.pop(), r => r.processes[1].samples.shift(),
    r => { for (const row of r.processes[1].samples) row.cpuUsec = 100; },
    r => { for (const row of r.processes[1].samples.slice(0, -1)) row.cpuUsec = 100; },
    r => { // Only the first tick after startup differs from the later flat readings.
      const rows = r.processes[1].samples;
      for (const row of rows.slice(2)) row.cpuUsec = rows[1].cpuUsec + 1;
    },
    r => { for (const row of r.processes[1].samples) row.cpuUsec = row.wallMs <= r.command.clock.finishedAt ? 100 : 101; },
    r => { // First advance is at 2600 ms, indistinguishable from an update after exit.
      const rows = r.processes[1].samples;
      for (const row of rows.slice(5, 8)) {
        row.wallMs += 100;
        for (const key of ['beginNs', 'endNs']) row[key] = String(Number(row[key]) + 100000000);
      }
      for (const row of rows) row.cpuUsec = row.wallMs < r.command.clock.finishedAt ? 100 : 101;
    },
    r => { // Still a valid 300 ms last interval, but 100 ms short of the observation tail.
      const row = r.processes[1].samples.at(-1);
      row.wallMs -= 100;
      for (const key of ['beginNs', 'endNs']) row[key] = String(Number(row[key]) - 100000000);
    },
    r => r.processes[2].samples.splice(-2, 1), // terminal sample alone could hide an in-load peak
    r => { // Removing the busy tick would turn 85% then idle into an apparent 42.5%.
      const rows = r.processes[1].samples;
      for (const s of rows.slice(3)) s.cpuUsec = rows[2].cpuUsec + 425000;
      rows.splice(3, 1);
    },
    r => { r.processes[2].identity.pid++; },
    r => { r.after.upstreamControl.workers[1].requests.synthetic = 1; },
    r => { r.settledControl.workers[0].completed[200]--; },
    r => { r.before.participants.upstream.configuration.command.pop(); },
  ]) {
    const bad = structuredClone(api); change(bad);
    assert.throws(() => derive(bad));
  }
  const borrowed = structuredClone(api);
  borrowed.after.upstreamControl.workers[0].completed[200]--;
  borrowed.after.upstreamControl.workers[1].completed[200] = 1;
  assert.match(derive(borrowed).incompleteReasons.join(','), /upstream-not-observed/);
  const changed = structuredClone(run), shifted = f.load(changed.phases.fixed.raw);
  for (const control of [shifted.before.upstreamControl, shifted.after.upstreamControl, shifted.settledControl]) {
    control.epoch++;
    for (const w of control.workers) w.epoch++;
  }
  changed.phases.fixed.raw = f.put(shifted);
  assert.throws(() => replay(changed), /upstream workers changed between phases/);
  // The cold probe keeps each worker's receipt, on the processes and epoch the warmup joins.
  const epochOn = control => { control.epoch++; for (const w of control.workers) w.epoch++; };
  for (const [change, message] of [
    [r => { delete r.upstreamControl; }, /cold upstream worker receipts missing/],
    [r => { epochOn(r.upstreamControl.after); }, /upstream coordinator changed/],
    [r => { epochOn(r.upstreamControl.before); epochOn(r.upstreamControl.after); }, /upstream coordinator changed/],
    [r => { r.upstreamControl.after.workers[1].identity.pid += 10; }, /worker changed between cases/],
    [r => { r.upstreamControl.after.workers[0].requests = {}; }, /worker counts disagree/],
    [r => { r.upstreamControl.before = structuredClone(r.upstreamControl.after); }, /cold upstream worker reads or status differ/],
    // Forged finishes in the same epoch: an abort, a 503 status, or a read that never finished with 200.
    [r => { r.upstreamControl.after.workers[0].aborted = 7; }, /cold upstream worker did not finish its reads with 200/],
    [r => { for (const c of [r.upstreamControl.after, ...r.upstreamControl.after.workers]) c.status = 503; }, /cold upstream worker reads or status differ/],
    [r => { const w = r.upstreamControl.after.workers.find(w => w.completed[200]); w.completed = { 503: w.completed[200] }; },
      /cold upstream worker did not finish its reads with 200/],
    [r => { r.upstreamControl.before.configuration = r.upstreamControl.after.configuration = 'f'.repeat(64);
      for (const w of [...r.upstreamControl.before.workers, ...r.upstreamControl.after.workers]) w.configuration = 'f'.repeat(64); }, /upstream not reset/],
  ]) {
    const pass = structuredClone(run), cold = f.load(pass.cold.raw);
    change(cold); pass.cold.raw = f.put(cold);
    assert.throws(() => replay(pass), message);
  }
  // A read still pending at the first boundary, from an earlier phase in the same epoch, may
  // finish with 200 or abort during the probe; nothing else may finish, and no more than it.
  // Checked on the cold observation alone, since an earlier read would also move the warmup join.
  const pending = (r, after, i = 1) => {
    const id = Object.keys(r.upstreamControl.after.requests)[0];
    for (const at of ['before', 'after']) {
      const c = r.upstreamControl[at], w = c.workers[i];
      c.requests = { ...c.requests, [id]: (c.requests[id] ?? 0) + 1 }; w.requests = { ...w.requests, [id]: (w.requests[id] ?? 0) + 1 };
      r.upstreamReads[at] = c.requests;
    }
    after(r.upstreamControl.after.workers[i]);
  };
  const coldCheck = (r) => verifyCold(r, run.identity, f.summary.options, context);
  assert.ok(coldCheck(f.load(run.cold.raw)));
  for (const [change, passes] of [
    [r => pending(r, () => {}), true],
    [r => pending(r, a => { a.completed = { ...a.completed, 200: (a.completed[200] ?? 0) + 1 }; }), true],
    [r => pending(r, a => { a.aborted++; }), true],
    [r => pending(r, a => { a.completed = { ...a.completed, 200: (a.completed[200] ?? 0) + 2 }; }), false],
    [r => pending(r, a => { a.aborted++; a.completed = { ...a.completed, 200: (a.completed[200] ?? 0) + 1 }; }), false],
    [r => pending(r, a => { a.completed = { ...a.completed, 503: 1 }; }), false],
    // On the worker that served the probe: one of its reads aborts while the earlier one stays pending.
    [r => pending(r, a => { assert.ok(a.completed[200] >= 1); a.completed = { ...a.completed, 200: a.completed[200] - 1 }; if (!a.completed[200]) delete a.completed[200]; a.aborted++; }, 0), false],
  ]) {
    const cold = f.load(run.cold.raw); change(cold);
    if (passes) assert.ok(coldCheck(cold));
    else assert.throws(() => coldCheck(cold), /cold upstream worker did not finish its reads with 200/);
  }
  for (const field of ['cpuUsec', 'beginNs']) {
    const pass = structuredClone(run), reset = f.load(pass.phases.fixed.raw);
    const samples = reset.processes[1].samples, origin = Number(samples[0][field]);
    for (const s of samples) {
      if (field === 'cpuUsec') s.cpuUsec -= origin;
      else { s.beginNs = String(Number(s.beginNs) - origin); s.endNs = String(Number(s.endNs) - origin); }
    }
    pass.phases.fixed.raw = f.put(reset);
    assert.throws(() => replay(pass), /upstream process counters reset or windows overlap/);
  }
  const report = inspectJson(f.summary, { load: f.load, commit });
  assert.deepEqual(report.warnings, []);
  assert.equal(report.attemptComplete, true);
  assert.equal(report.baseline, true);
  assert.equal(report.apps[app][profile.key].timedOutcome, 'passed');

  const stopped = structuredClone(f.summary), stoppedRun = stopped.apps[app].runs[profile.key][0];
  const warmup = f.load(stoppedRun.warmup.raw);
  warmup.captureErrors = ['resource sample order/gap differs'];
  warmup.samples.app.unshift({ ...warmup.samples.app[0] });
  stoppedRun.warmup = { raw: f.put(warmup), metrics: null };
  stoppedRun.complete = false;
  stoppedRun.phases = {};
  const diagnose = () => recheckSavedPhases(stopped, f.load).rows.filter(r => r.app === app && r.case === profile.key);
  assert.deepEqual(diagnose().map(r => r.state), ['passed', 'missing', 'missing', 'missing']);
  assert.equal(inspectJson(stopped, { load: f.load, commit }).baseline, false);
  warmup.captureErrors.push('failed resource capture');
  stoppedRun.warmup.raw = f.put(warmup);
  assert.match(diagnose()[0].reason, /capture recorded apparatus errors/);
  warmup.captureErrors.pop();
  warmup.files.summary.sha256 = '0'.repeat(64);
  stoppedRun.warmup.raw = f.put(warmup);
  assert.match(diagnose()[0].reason, /raw byte digest differs/);

  for (const [[stage, side]] of receipts) {
    const pass = structuredClone(run);
    const saved = stage === 'cold' || stage === 'warmup' ? pass[stage] : pass.phases[stage];
    const raw = f.load(saved.raw);
    delete (side ? raw[side] : raw).runtime.configuration.sysctls;
    saved.raw = f.put(raw);
    assert.throws(() => replay(pass), /runtime app namespace sysctls differ/, [stage, side].filter(Boolean).join('/'));
  }
});

test('production full official matrix retains normal99, continues and independently replays saved outcomes', async (t) => {
  const stage = (label) => { if (process.env.JSON_V2_STAGE_LOG) appendFileSync(process.env.JSON_V2_STAGE_LOG, `${Date.now()} ${label}\n`); };
  stage('fixture-start');
  const folder = mkdtempSync(join(tmpdir(), 'json-v2-production-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const group = descriptor(), failure = { app: group.apps[0], key: group.cases[1].key, pass: 2, phase: 'fixed', responses: ['ok', 'http429', 'http503'] };
  const f = await productionFixture(folder, { failure, passes: 3 });
  stage('fixture-done');
  assert.equal(f.captured.length, group.apps.length * group.cases.length * 3 * 4);
  assert.equal(f.captured.filter(c => c.code === 99).length, 1);
  const report = inspectJson(f.summary, { load: f.load });
  stage('negative-report-done');
  assert.equal(report.warnings.length, 0, report.warnings.slice(0, 4).join('\n'));
  assert.equal(report.attemptComplete, true); assert.equal(report.baseline, false);
  assert.equal(report.outcomes.find(o => o.app === failure.app).outcome, 'failed');
  const row = report.apps[failure.app][failure.key];
  assert.equal(row.comparisonEligible, null);
  assert.equal(row.projection.byPhase.fixed.failedPasses.join(','), '2');
  assert.equal(row.projection.byPhase.fixed.ranges.failed.max, 2);
  assert.equal(row.projection.byPhase.fixed.ranges.failed.min, 0);
  assert.equal(row.projection.cells.length, 3);
  assert.equal(row.projection.cells[1].phases.sat256.state, 'passed');
  assert.match(renderJson(report), /Timed Outcomes/);

  const entry = f.summary.apps[failure.app], run = entry.runs[failure.key][1], saved = run.phases.fixed;
  const raw = f.load(saved.raw), profile = group.cases[1];
  const context = runtimeContext(f.summary, profile), stream = f.load.stream(raw.eventStream);
  const derive = (r, st = stream) => deriveProductionPhase(r, run.identity, 'fixed', f.summary.options, f.summary.tools, context, { stream: st });
  for (const [name, mutate] of [
    ['bad99 mismatch', r => r.command.exit.code = 0], ['I/O fault', r => r.command.ioErrors.push('disk write')],
    ['abnormal', r => r.command.exit.signal = 'SIGTERM'], ['expired', r => r.command.exit.expired = true],
    ['stderr truncation', r => r.command.stderrBytes = 67], ['recorded capture fault', r => r.captureErrors.push('sampler')],
    ['source runtime', r => r.before.runtime.source = 'fixture'], ['load execution', r => r.after.participants.load.configuration.args.push('override')],
    ['load budget', r => r.before.participants.load.quota = 1], ['missing generator resources', r => delete r.samples.load],
    ['generator memory at budget', r => r.samples.load[0].mem = 2048],
    ['invalid memory', r => r.samples.app[0].mem = -1], ['counter missing', r => delete r.counters.app],
    ['counter decrease', r => r.counters.upstream.after = 0], ['lifetime OOM', r => r.after.liveness.app.oomKilled = true],
    ['lifetime restart', r => r.after.liveness.upstream.restartCount = 1], ['lifetime start', r => r.after.liveness.load.startedAt = '2026-11-18T00:00:00Z'],
    ['tail read', r => r.upstreamReads.settled = { synthetic: 99 }], ['missing settle clock', r => delete r.settledAt],
    ['API below successful reads', r => { r.upstreamReads.after = r.after.upstreamReads = r.upstreamReads.settled = r.upstreamReads.before; }],
    ['API unexplained extra reads', r => { const after = { ...r.upstreamReads.before, extra: 9 }; r.upstreamReads.after = r.after.upstreamReads = r.upstreamReads.settled = after; }],
    ['raw receipt', r => r.events.sha256 = 'f'.repeat(64)], ['raw stdout count', r => r.command.stdoutBytes++],
  ]) { const bad = structuredClone(raw); mutate(bad); assert.throws(() => derive(bad), undefined, name); }
  stage('raw-negatives-done');
  const batched = structuredClone(raw), sample = batched.samples.app[0];
  batched.samples.app.push({ ...sample, mem: 1024 }, { ...sample, t: batched.before.at - 1, mem: 2048 });
  assert.equal(derive(batched).targetOutcome, 'failed', 'resource cadence must not hide failed requests');
  assert.equal(derive(batched).memMaxMiB, 1024);
  for (const mutate of [r => r.samples.load[0].cpu = 320, r => r.samples.upstream[0].cpu = 80,
    r => r.counters.upstream.after = r.counters.upstream.before + 1000000]) {
    const busy = structuredClone(raw); mutate(busy); const observed = derive(busy);
    assert.equal(observed.observationComplete, false); assert.equal(observed.targetOutcome, null);
  }
  // Preserve the fixed stream but give this synthetic wrapper a longer
  // lifetime so multiple independently required load slots fit inside it.
  const scheduled = structuredClone(raw), start = scheduled.command.clock.startedAt, finish = start + 4500;
  const live = scheduled.after.liveness.load;
  live.finishedAt = new Date(finish).toISOString();
  scheduled.command.clock.finishedAt = finish;
  scheduled.after.at = finish + 10;
  scheduled.settledAt = finish + 20;
  delete scheduled.samples.load;
  const participant = { pid: 42, processObject: '1:2', startTicks: '1234', path: `/system.slice/docker-${live.containerId}.scope`,
    mount: '36 27 0:29 / /sys/fs/cgroup rw - cgroup2 cgroup rw', groupObject: '3:4', populated: true };
  scheduled.loadResources = { schema: loadResourceCaptureSchema, live: { id: live.containerId, pid: 42, startedAt: live.startedAt },
    rows: Array.from({ length: 3 }, (_, sequence) => {
      const at = start + 1050 + sequence * 1000;
      return { sequence, begin: { at, monotonic: at - start }, end: { at, monotonic: at - start },
        before: participant, after: participant, usageUsec: sequence * 100000, memoryCurrent: 9 * 2 ** 20, inactiveFile: 2 ** 20 };
    }) };
  const deriveScheduled = (r) => deriveProductionPhase(r, run.identity, 'fixed', f.summary.options, f.summary.tools,
    { ...context, producerSchema: scheduledProducerSchema }, { stream });
  const updated = deriveScheduled(scheduled), legacy = derive(raw);
  assert.equal(updated.failed, legacy.failed);
  assert.equal(updated.cpuUsec, legacy.cpuUsec);
  assert.equal(updated.apparatus.load.memMaxBytes, 8 * 2 ** 20);
  assert.equal(updated.apparatus.load.loadHasHeadroom, true);
  assert.throws(() => derive(scheduled), /apparatus resource samples/);
  assert.throws(() => deriveScheduled(raw), /apparatus resource samples/);
  for (const [mutate, message] of [
    [(r) => delete r.loadResources, /load resource evidence differs/],
    [(r) => r.loadResources.rows.pop(), /scheduled load resource coverage/],
    [(r) => r.loadResources.live.startedAt = new Date(start + 1000).toISOString(), /live resource observation differs/],
    [(r) => { const life = r.after.liveness.load; life.finishedAt = [life.finishedAt]; }, /load finish clock invalid/],
    [(r) => { const life = r.after.liveness.load; life.startedAt = [life.startedAt]; }, /participant start clock missing/],
  ]) { const bad = structuredClone(scheduled); mutate(bad); assert.throws(() => deriveScheduled(bad), message); }
  const busy = structuredClone(scheduled);
  busy.loadResources.rows[1].usageUsec = busy.loadResources.rows[2].usageUsec = 3_200_000;
  assert.ok(deriveScheduled(busy).incompleteReasons.includes('load-generator-with-added-stock-output-lacks-observed-headroom'));
  const incomplete = structuredClone(raw);
  const readKey = 'synthetic';
  --incomplete.upstreamReads.after[readKey];
  --incomplete.after.upstreamReads[readKey];
  --incomplete.upstreamReads.settled[readKey];
  --incomplete.after.upstreamResponses.completed[200];
  --incomplete.settledResponses.completed[200];
  const missingRead = derive(incomplete);
  assert.equal(missingRead.targetOutcome, null);
  assert.ok(missingRead.incompleteReasons.includes('failed-API-request-without-observed-upstream-completion'));

  // An actual disk writer/reader also replays the full stream, not a saved reduction.
  const put = writer(folder), disk = reader(folder), diskRef = put('phase.json', raw);
  assert.equal(derive(disk(diskRef), disk.stream(raw.eventStream)).failed, 2);
  assert.throws(() => disk.stream({ path: raw.eventStream.path }), /reference/);
  assert.throws(() => disk.stream({ ...raw.eventStream, path: '../outside' }), /unsafe/);
  assert.throws(() => disk.stream({ ...raw.eventStream, receipt: { ...raw.events, events: raw.events.events + 1 } }), /receipt differs/);
  stage('disk-controls-done');

  const drop = phaseFixture('fixed', ['ok', 'ok'], raw.command.clock.startedAt - Date.parse('2026-11-17T00:00:00Z'), 1), dropped = structuredClone(raw), dropFile = join(folder, 'drops.jsonl');
  writeFileSync(dropFile, drop.bytes()); const dropStream = readFixedStreamSync(dropFile);
  dropped.k6 = drop.summary; dropped.clock = drop.clock; dropped.command = { ...drop.command, stdoutBytes: dropStream.receipt.bytes };
  dropped.events = dropStream.receipt;
  const reads = { ...dropped.upstreamReads.before, synthetic: (dropped.upstreamReads.before.synthetic ?? 0) + 2 };
  dropped.upstreamReads.after = dropped.after.upstreamReads = dropped.upstreamReads.settled = reads;
  const unattributed = derive(dropped, dropStream);
  assert.equal(unattributed.observationComplete, false); assert.equal(unattributed.targetOutcome, null);
  assert.match(unattributed.incompleteReasons.join(','), /monotonic-last-offer/);
  stage('drop-control-done');

  const savedProjection = entry.projections[failure.key];
  const forgedProjection = structuredClone(savedProjection); forgedProjection.cells[1].phases.fixed.requests++;
  const projection = timedCaseProjection(entry.runs[failure.key].map(r => ({ pass: r.pass,
    phases: Object.fromEntries(Object.entries(r.phases).map(([key, value]) => [key, value.metrics])) })), 3);
  assert.ok(isDeepStrictEqual(projection, savedProjection), 'saved projection must independently derive');
  assert.ok(!isDeepStrictEqual(projection, forgedProjection), 'forged projection cannot match derivation');
  entry.aggregates[failure.key].fixed.passes++;
  assert.throws(() => verifyAggregates(entry.aggregates[failure.key], entry.runs[failure.key], 3), /aggregate differs/);
  entry.aggregates[failure.key].fixed.passes--;
  const tailRef = run.tail, tail = f.load(tailRef); tail.after = { extra: 1 }; run.tail = f.put(tail);
  assert.throws(() => replayTimedRun(run, run.identity, f.summary.options, f.load, f.summary.tools, context), /teardown/); run.tail = tailRef;
  const rawRef = saved.raw, truncated = structuredClone(raw); delete truncated.files.clock;
  saved.raw = f.put(truncated);
  assert.throws(() => replayTimedRun(run, run.identity, f.summary.options, f.load, f.summary.tools, context), /auxiliary byte references/);
  saved.raw = rawRef;
  const stderrPath = join(folder, raw.files.stderr.path), stderr = readFileSync(stderrPath);
  writeFileSync(stderrPath, 'unretained stderr fault');
  assert.throws(() => replayTimedRun(run, run.identity, f.summary.options, f.load, f.summary.tools, context), /raw byte length differs/);
  writeFileSync(stderrPath, stderr);
  assert.throws(() => deriveLoad(raw, run.identity, 'fixed', f.summary.options, f.summary.tools, context), /container identity/);
  // Identically serialized fixture bodies have independent artifact paths/mutations.
  const a = f.put({ marker: 1 }), b = f.put({ marker: 1 });
  assert.notEqual(a.path, b.path); f.artifacts.set(a.path, JSON.stringify({ marker: 2 }));
  assert.equal(f.load(b).marker, 1); assert.throws(() => f.load(a), /digest/);
});

test('production healthy full roster and explicit missing passes use saved-replay report gates', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-v2-positive-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const f = await productionFixture(folder);
  const healthy = inspectJson(f.summary, { load: f.load });
  assert.equal(healthy.baseline, true, healthy.warnings.slice(0, 4).join('\n'));
  assert.deepEqual(healthy.comparisonEligibleApps, descriptor().apps);
  f.summary.options.passes = 3; f.summary.timingPlan = timingPlan(f.summary.options);
  f.summary.attemptComplete = false; f.summary.complete = false;
  const partial = inspectJson(f.summary, { load: f.load });
  assert.equal(partial.attemptComplete, false);
  for (const rows of Object.values(partial.apps)) for (const row of Object.values(rows)) {
    assert.equal(row.projection.cells.length, 3);
    assert.equal(row.projection.cells[2].phases.fixed.state, 'missing');
    assert.equal(row.projection.byPhase.fixed.present, 1);
    assert.ok(row.projection.cells[0].phases.fixed.requests > 0);
  }
  // Existing functional-negative policy still gates ALL v2 timings globally.
  gateFunctionalFixture(f, "corten", f.summary.group.cases[0]);
  const gated = inspectJson(f.summary, { load: f.load });
  assert.equal(gated.attemptComplete, true, gated.warnings.slice(0, 3).join('\n')); assert.equal(gated.baseline, false);
});

test('paced API warmup replays only with matching raw config and inspected container environment', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-v2-pace-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const group = descriptor(), app = group.apps[0];
  const profiles = group.cases.filter(p => p.payload === 'catalog-v1');
  const f = await productionFixture(folder, { paceApiWarmup: true, cells: profiles.map(p => `${app}/${p.key}`) });
  assert.equal(f.captured.length, 8);
  for (const profile of profiles) {
    const entry = f.summary.apps[app], run = entry.runs[profile.key][0];
    const raw = f.load(run.warmup.raw), context = runtimeContext(f.summary, profile);
    const replay = r => deriveProductionPhase(r, run.identity, 'warmup', f.summary.options, f.summary.tools, context);
    assert.deepEqual(replay(raw), run.warmup.metrics);
    const pace = profile.source === 'api' ? '214ms' : undefined;
    assert.equal(raw.config.minIterationDuration, pace);
    assert.equal(raw.before.participants.load.configuration.env.K6_MIN_ITERATION_DURATION, pace);
    assert.equal(f.load(run.phases.sat64.raw).config.minIterationDuration, undefined);
    assert.throws(() => replay({ ...raw, config: { ...raw.config, minIterationDuration: '1ms' } }), /configuration differs/);
    raw.before.participants.load.configuration.env.K6_MIN_ITERATION_DURATION = 'UNTRUSTED_PACE';
    raw.after.participants.load.configuration.env.K6_MIN_ITERATION_DURATION = 'UNTRUSTED_PACE';
    assert.throws(() => replay(raw), { message: 'load iteration pacing differs' });
  }
  const report = inspectJson(f.summary, { load: f.load });
  assert.match(renderJson(report), /API warmup: paced/);
});

test('paced warmup enforces its maximum request count in the native reader and strict report', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-v2-pace-bound-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const group = descriptor(), app = group.apps[0], profile = group.cases.find(p => p.source === 'api');
  const f = await productionFixture(folder, { paceApiWarmup: true, cells: [`${app}/${profile.key}`] });
  const run = f.summary.apps[app].runs[profile.key][0], initial = f.load(run.warmup.raw);
  assert.equal(initial.clock.k6DurationMs, 1001);
  const withRequests = (n, elapsed = initial.clock.k6DurationMs) => {
    const raw = structuredClone(initial);
    raw.command.clock.finishedAt += elapsed - raw.clock.k6DurationMs;
    raw.clock.k6DurationMs = elapsed;
    for (const key of ['http_reqs', 'iterations', 'json_started', 'json_ok'])
      Object.assign(raw.k6.metrics[key], { count: n, rate: n * 1000 / elapsed });
    for (const [key, { values }] of Object.entries(raw.clock.metrics)) {
      if (key === 'json_started' || key === 'json_ok') values.count = n;
      values.rate = values.count * 1000 / elapsed;
    }
    raw.k6.metrics.checks.passes = n * 2; raw.k6.metrics.http_req_failed.fails = n;
    for (const row of Object.values(raw.k6.root_group.checks)) row.passes = n;
    return raw;
  };
  const derive = raw => deriveTimedObservation(raw, 'warmup', f.summary.options, { source: profile.source });
  assert.equal(derive(withRequests(160)).requests, 160); // 32 immediate starts plus four paced starts each.
  const tooMany = withRequests(161);
  assert.throws(() => derive(tooMany), { message: 'paced warmup exceeded its request bound' });
  assert.equal(derive(withRequests(225, 1648)).requests, 225); // No recorded stop separates execution from drain.
  assert.equal(derive(withRequests(256, 1648)).requests, 256);
  const drainTooMany = withRequests(257, 1648);
  assert.throws(() => derive(drainTooMany), { message: 'paced warmup exceeded its request bound' });
  const legacy = structuredClone(tooMany);
  delete legacy.config.minIterationDuration;
  assert.equal(deriveTimedObservation(legacy, 'warmup', { ...f.summary.options, paceApiWarmup: undefined }, { source: profile.source }).requests, 161);
  // Rebind both retained native files so replay reaches the count check rather than a hash/byte mismatch.
  const save = writer(folder);
  for (const [name, value] of [['summary', drainTooMany.k6], ['clock', drainTooMany.clock]]) {
    const ref = save(`paced-${name}.json`, value);
    drainTooMany.files[name] = { ...ref, bytes: readFileSync(join(folder, ref.path)).length };
  }
  run.warmup.raw = f.put(drainTooMany);
  const report = inspectJson(f.summary, { load: f.load });
  const warning = `${app} ${profile.key} timing pass 1: paced warmup exceeded its request bound`;
  assert.ok(report.warnings.includes(warning), report.warnings.find(w => w.startsWith(`${app} ${profile.key} timing pass 1`)));
  assert.equal(report.baseline, false);
});

test('production capture saves abnormal, I/O and bad99 evidence before rejecting, never target blame', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-v2-capture-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const f = phaseFixture('sat64'), options = { duration: 1, warmup: 1, rate: 3 }, saved = new Map();
  for (const kind of ['I/O', 'abnormal', 'bad99', 'copy', 'sampler']) {
    const path = kind.replace('/', '-'); mkdirSync(join(folder, path));
    const err = new Error(kind); err.exit = { code: 2, signal: null, expired: false, interrupted: false }; err.clock = f.command.clock; err.ioErrors = kind === 'I/O' ? ['write'] : [];
    const io = { now: () => f.command.clock.finishedAt, reads: async () => ({}), counters: async () => ({}), observe: async () => ({}),
      write(path, value) { saved.set(path, value); return { path }; },
      sample() { return { async stop() { if (kind === 'sampler') throw err; return {}; } }; },
      async execute() { if (['I/O', 'abnormal'].includes(kind)) throw err; return { ...f.command, exit: { ...f.command.exit, code: 99 }, stdoutBytes: 0 }; },
      async copy(source, target) { if (kind === 'copy') throw err; writeFileSync(target, JSON.stringify(source.includes('summary') ? f.summary : f.clock)); } };
    await assert.rejects(capturePhase({ folder, path, stage: 'sat64', config: loadConfig(options, 'sat64'), expected: {}, options, tools: { node: {}, k6: {} }, context: {}, io }), error => {
      const raw = saved.get(error.phase?.raw.path);
      assert.ok(raw?.captureErrors.length > 0); assert.equal(error.phase.metrics, null); assert.equal(raw.targetOutcome, undefined);
      if (kind === 'bad99') assert.match(error.message, /exit\/threshold mismatch/);
      return true;
    });
  }
});

test('phase joins both samplers before saving a native command failure', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-load-join-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  mkdirSync(join(folder, 'joined'));
  const options = { duration: 1, warmup: 1, rate: 3 }, loadId = 'a'.repeat(64);
  const commandFailure = new Error('command deadline\ncommand stderr is not a receipt field');
  let result, appStopped = false, loadStopped = false, stopRequested = false;
  const sampled = { schema: loadResourceCaptureSchema, live: null, rows: [] };
  const io = {
    async observe() { return { participants: { load: { containerId: loadId } } }; },
    async counters() { return {}; },
    sample() { return { async stop() { appStopped = true; throw new Error('app stats failed'); } }; },
    sampleLoad(id) {
      assert.equal(id, loadId);
      return { requestStop() { stopRequested = true; }, async stop() { loadStopped = true; return { capture: sampled }; } };
    },
    async execute({ onExit }) {
      onExit();
      assert.ok(stopRequested && !loadStopped, "child exit requests stop without waiting for the samplers or pipes");
      throw commandFailure;
    },
    async reads() { return {}; },
    async copy() { throw new Error('no command artifacts'); },
    write(path, raw) {
      assert.ok(appStopped && loadStopped);
      result = raw;
      return { path };
    },
  };
  await assert.rejects(capturePhase({ folder, path: 'joined', stage: 'sat64', config: loadConfig(options, 'sat64'),
    expected: {}, options, tools: { node: {}, k6: {} }, context: {}, io }), /^Error: native command: command deadline$/);
  assert.deepEqual(result.captureErrors, ['native command: command deadline', 'app stats failed',
    'load capture lacks the exact clean terminal lifetime', 'no command artifacts']);
  assert.equal(result.loadResources, sampled);
});

test('load sampler failure retains the acquired prefix, terminal observation, k6 summary and clock', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-load-failure-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  mkdirSync(join(folder, 'partial'));
  const options = { duration: 1, warmup: 1, rate: 3 }, loadId = 'a'.repeat(64), f = phaseFixture('sat64');
  const capture = { schema: loadResourceCaptureSchema, live: { id: loadId, pid: 42 }, rows: [{ sequence: 0 }] };
  const before = { participants: { load: { containerId: loadId } } }, after = { liveness: { load: { containerId: loadId, status: 'exited' } } };
  const order = [];
  let result, observations = 0, counterReads = 0;
  const io = {
    async observe() { return observations++ ? after : before; },
    async counters() { order.push(counterReads++ ? 'CPU after' : 'CPU before'); return {}; },
    sample() { return { async stop() { return { app: [], upstream: [] }; } }; },
    sampleLoad(id) {
      assert.equal(id, loadId);
      return { requestStop() { order.push('request load stop'); }, async stop() {
        await new Promise(setImmediate);
        order.push('load terminal inspect settled');
        return { capture, error: new Error('invalid CPU counter') };
      } };
    },
    async execute({ onExit }) { onExit(); return { ...f.command, exit: { ...f.command.exit, code: 99 }, stdoutBytes: 0 }; },
    async reads() { return {}; },
    async copy(path, target) { writeFileSync(target, JSON.stringify(path.includes('summary') ? f.summary : f.clock)); },
    write(path, raw) { result = raw; return { path }; },
  };
  await assert.rejects(capturePhase({ folder, path: 'partial', stage: 'sat64', config: loadConfig(options, 'sat64'),
    expected: {}, options, tools: { node: {}, k6: {} }, context: {}, io }), (error) => {
    assert.match(error.message, /invalid CPU counter/);
    assert.equal(error.phase.metrics, null);
    return true;
  });
  assert.equal(result.after, after);
  assert.deepEqual(order, ['CPU before', 'request load stop', 'CPU after', 'load terminal inspect settled']);
  assert.equal(result.command.exit.code, 99);
  assert.equal(result.loadResources, capture);
  assert.deepEqual(result.k6, f.summary);
  assert.deepEqual(result.clock, f.clock);
  assert.deepEqual(Object.keys(result.files).sort(), ['clock', 'stderr', 'stdout', 'summary']);
  assert.deepEqual(result.captureErrors, ['invalid CPU counter']);
});

test('a terminal read failure retains known and unresolved load sampler faults', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-load-double-failure-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  const options = { duration: 1, warmup: 1, rate: 3 }, loadId = 'a'.repeat(64), f = phaseFixture('sat64');
  const capture = { schema: loadResourceCaptureSchema, live: { id: loadId, pid: 42 }, rows: [{ sequence: 0 }] };
  for (const [path, fault] of [
    ['known', { error: new Error('invalid CPU counter') }],
    ['unresolved', { missed: { error: new Error('missing scheduled load acquisition') } }],
  ]) {
    mkdirSync(join(folder, path));
    let result, counterCalls = 0;
    const io = {
      async observe() { return { participants: { load: { containerId: loadId } } }; },
      async counters() { if (counterCalls++) throw new Error('terminal counters failed'); return {}; },
      sample() { return { async stop() { return {}; } }; },
      sampleLoad() { return { async stop() { return { capture, ...fault }; } }; },
      async execute() { return { ...f.command, stdoutBytes: 0 }; },
      write(file, raw) { result = raw; return { path: file }; },
    };
    await assert.rejects(capturePhase({ folder, path, stage: 'sat64', config: loadConfig(options, 'sat64'),
      expected: {}, options, tools: { node: {}, k6: {} }, context: {}, io }), /terminal counters failed/);
    assert.equal(result.loadResources, capture);
    assert.equal(result.command.exit.code, f.command.exit.code);
    assert.deepEqual(result.captureErrors, [(fault.error ?? fault.missed.error).message, 'terminal counters failed']);
  }
});

test('a cleanup failure cannot replace a phase receipt, but still fails an otherwise successful phase', async () => {
  const captured = Object.assign(new Error('capture failure'), { phase: { raw: { path: 'saved.json' }, metrics: null } });
  const cleanup = new Error('owned load removal failed'), recorded = [];
  const remove = async () => { throw cleanup; };
  const record = (error) => recorded.push(error);
  await assert.rejects(withPhaseCleanup(async () => { throw captured; }, remove, record), (error) => error === captured);
  await assert.rejects(withPhaseCleanup(async () => true, remove, record), (error) => error === cleanup);
  assert.deepEqual(recorded, [cleanup, cleanup]);
  assert.equal(await withPhaseCleanup(async () => 'passed', async () => {}, record), 'passed');
});

test('distinct matching fault text and a failed receipt write preserve every causal error', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'json-receipt-write-fault-'));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  mkdirSync(join(folder, 'fault'));
  const options = { duration: 1, warmup: 1, rate: 3 }, loadId = 'a'.repeat(64), saveFault = new Error('no space to save');
  let counters = 0, saved;
  const io = {
    async observe() { return { participants: { load: { containerId: loadId } } }; },
    async counters() { if (counters++) throw new Error('read failed'); return {}; },
    sample() { return { async stop() { return {}; } }; },
    sampleLoad() { return { async stop() { return { capture: {}, error: new Error('read failed') }; } }; },
    async execute() { throw new Error('native clock expired'); },
    write(file, raw) { saved = raw; throw saveFault; },
  };
  await assert.rejects(capturePhase({ folder, path: 'fault', stage: 'sat64', config: loadConfig(options, 'sat64'),
    expected: {}, options, tools: { node: {}, k6: {} }, context: {}, io }), (error) => {
    assert.ok(error instanceof AggregateError);
    assert.equal(error.errors[1], saveFault);
    assert.deepEqual(saved.captureErrors, ['native command: native clock expired', 'read failed', 'read failed']);
    assert.match(error.message, /native clock expired; read failed; read failed; phase receipt write: no space to save/);
    return true;
  });
});
