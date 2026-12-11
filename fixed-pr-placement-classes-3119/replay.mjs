import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

if (process.argv.length !== 3) throw new Error('usage: node replay.mjs <placement kit directory>');
const kit = pathToFileURL(resolve(process.argv[2]) + '/');
const { boundedScanNormal, boundedScanSmoothed, failRateNormal, failRateSmoothed, sd } = await import(new URL('model.mjs', kit));
const { DRAWS, SEED, LIMIT, eligibility } = await import(new URL('pilot.mjs', kit));
const { across, median } = await import(new URL('stats.mjs', kit));
const read = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'));
const pilots = read('pilots.json'), gates = read('gates.json');
const margin = 0.02, ordered = (rows, col) => [...rows].sort((a, b) => a[col] - b[col]);
const paired = (p, col) => ordered(p.placements, col).map(([, , a, b]) => [a, b]);
const samples = pilots.map((p) => {
  const samples = paired(p, 0), e = eligibility({ complete: true, medians: paired(p, 1).map(([a]) => a) });
  assert.equal(e.eligible, p.eligible, `pilot ${p.id}`);
  if (e.eligible) assert.deepEqual(e.models, p.models, `pilot ${p.id}`);
  return { ...p, samples, spread: sd(samples.map(([a]) => a)) };
});
console.log({ pilots: pilots.length, gates: gates.length, ineligible: pilots.filter((p) => !p.eligible).length });
for (const cohort of ['ordinary', 'pipeline', 'delay', 'brotli']) {
  const all = samples.filter((p) => p.cohort === cohort), eligible = all.filter((p) => p.eligible && p.R === 4);
  const modelScans = eligible.map(({ models, samples, spread }) => models.map((model) => model === 'normal'
    ? boundedScanNormal(spread, DRAWS, SEED, LIMIT, margin)
    : boundedScanSmoothed(samples, DRAWS, SEED, LIMIT, margin)));
  const passes = (scan, K) => scan.every((f) => Math.round(f(K).rate * DRAWS) <= LIMIT);
  const firstPasses = modelScans.map((scan) => {
    for (let K = 5; K <= 254; K++) if (passes(scan, K)) return K;
    throw new Error(`${cohort} pilot did not size a K`);
  });
  let K = Math.max(...firstPasses);
  while (K <= 254 && !modelScans.every((scan) => passes(scan, K))) K++;
  assert.ok(K <= 254);
  const counts = eligible.flatMap(({ samples, spread, models }) => models.map((m) => Math.round(DRAWS * (m === 'normal'
    ? failRateNormal(K, spread, DRAWS, SEED, DRAWS, margin)
    : failRateSmoothed(samples, K, DRAWS, SEED, DRAWS, margin)).rate)));
  const turnMinutes = eligible.map((p) => 2 * K * p.turnSeconds / p.samples.length / 60);
  console.log({ cohort, pilots: all.length, eligible: eligible.length, K, maxFailures: Math.max(...counts), turnMinutes: [Math.min(...turnMinutes), Math.max(...turnMinutes)] });
}

const prefix = (rows, total, minutes) => rows.slice(0, Math.floor(minutes * 60 / (total / rows.length)));
const bounds = (rows, c) => across(rows.map((r) => r[c]));
const aa = (rows) => {
  const a = bounds(rows, 0).bound, b = bounds(rows, 1).bound;
  return a == null || b == null ? null : Math.max(a, b);
};
for (const minutes of [20, 30, 45, 60, 90, Infinity]) {
  const prefixes = gates.map((g) => prefix(g.pairs, g.turnSeconds, minutes));
  const full = prefixes.map(aa).filter((v) => v != null);
  const halfWidths = prefixes.filter((p) => aa(p) != null).map((p) => {
    const { bound, lower, median } = bounds(p, 2);
    return Math.max(bound - median, median - lower);
  });
  const controls = pilots.map((p) => aa(prefix(paired(p, 1), 2 * p.turnSeconds, minutes))).filter((v) => v != null);
  console.log({ minutes, gates: { under1: full.filter((v) => v < 0.01).length, under2: full.filter((v) => v < margin).length, median: median(full), maxHalfWidth: Math.max(...halfWidths) }, pilots: { under2: controls.filter((v) => v < margin).length, median: median(controls), worst: Math.max(...controls) } });
}
