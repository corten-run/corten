// Run with Node and the path to bench/placement from the kit that added blocks.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const kit = resolve(process.argv[2] ?? 'bench/placement');
const load = (file) => import(pathToFileURL(join(kit, file)).href);
const { readPairs } = await load('report.mjs');
const { block, median, phaseEffect, placement, sd } = await load('stats.mjs');
const { failing } = await load('pilot.mjs');
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const read = (...path) => readFileSync(join(here, ...path), 'utf8');
const pct = (x) => (100 * x).toFixed(2) + '%';
const phases = [0, 16, 32, 48];

for (const line of read('files.sha256').trimEnd().split('\n')) {
  assert.equal(sha(readFileSync(join(here, line.slice(66)))), line.slice(0, 64), line);
}
console.log('Retrospective, not eligible to size K or clear a refusal.\n');
console.log('| Pilot | Coding | Placement SD | Phase predictor | Blocks | Block SD | K=50 normal failures | K=50 smoothed failures | Median placement seconds |');
console.log('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
for (const [name, coding] of [['gzbr-pilot', 'br'], ['gzbr-pilot-2', 'br'], ['zstd-pilot', 'zstd'], ['plain-pilot', 'identity']]) {
  const w = name.split('-')[0], compare = `pilot-${w}`, plan = read(name, 'plan', 'plan.json');
  const { R } = JSON.parse(plan), run = read(name, 'run-id').trim();
  const schedule = read(name, 'schedule.txt').trim().split('\n');
  assert.equal(schedule.length, 100);
  const cells = new Map(), medians = [], seconds = [];
  for (let i = 1; i <= schedule.length; i++) {
    const dir = [name, compare, `p${String(i).padStart(3, '0')}`];
    const [header, A, B, id, hash, order, start, end] = read(...dir, 'placement.txt').trim().split('\n');
    const pad = (s, side) => Number(new RegExp(`^${side} base-p([0-9]+) [0-9a-f]{64}$`).exec(s)?.[1]);
    const a = pad(A, 'A') % 64, b = pad(B, 'B') % 64;
    assert.ok(phases.includes(a) && phases.includes(b));
    assert.equal(header, `comparison ${compare} placement ${i} workload ${w}`);
    assert.equal(id, `run ${run}`);
    assert.equal(hash, `plan ${sha(plan)}`);
    const seq = Number(/^seq (\d+)$/.exec(order)?.[1]);
    assert.equal(schedule[seq - 1], `${seq} ${compare} ${i}`);
    const duration = (Date.parse(end.slice(6)) - Date.parse(start.slice(8))) / 1000;
    assert.ok(start.startsWith('started ') && end.startsWith('ended ') && duration > 0);
    seconds.push(duration);
    for (const side of ['A', 'B']) {
      const raw = read(...dir, 'answers', `${side}.raw-headers`);
      assert.equal(/^content-encoding: (\w+)/im.exec(raw)?.[1] ?? 'identity', coding);
    }
    const pairs = readPairs(join(here, ...dir, `counts-${w}.csv`));
    assert.deepEqual(pairs.map((p) => p.pair), Array.from({ length: R }, (_, j) => String(j + 1)));
    const costs = ['base', 'head'].map((side) => pairs.map((p) => {
      const t = p[side];
      return (t.cycles_u + t.cycles_k) / t.requests;
    }));
    medians.push({ a, b, median: placement(...costs).median });
    const key = `${(b - a + 64) % 64}/${a}`;
    if (!cells.has(key)) cells.set(key, []);
    cells.get(key).push(costs);
  }
  // Within each rotation, zip its four phase cells by placement index. No costs choose a pad.
  const blocks = phases.flatMap((rotation) => {
    const lists = phases.map((phase) => cells.get(`${rotation}/${phase}`));
    return Array.from({ length: Math.min(...lists.map((xs) => xs.length)) }, (_, i) => {
      const r = block(lists.map((xs) => xs[i]));
      return [r.median, r.swapped];
    });
  });
  const counts = failing(blocks, ['normal', 'smoothed'], 50);
  console.log(`| ${name} | ${coding} | ${pct(sd(medians.map((p) => p.median)))} | ${pct(phaseEffect(medians).explained)} | ${blocks.length} | ${pct(sd(blocks.map((p) => p[0])))} | ${counts[0].failing} | ${counts[1].failing} | ${median(seconds)} |`);
}
