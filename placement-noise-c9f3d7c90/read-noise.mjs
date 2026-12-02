import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const text = (path) => readFileSync(path, 'utf8');
const mean = (xs) => xs.reduce((sum, x) => sum + x, 0) / xs.length;
const sorted = (xs) => [...xs].sort((a, b) => a - b);
const median = (xs) => {
  const s = sorted(xs);
  return (s[Math.floor((s.length - 1) / 2)] + s[Math.floor(s.length / 2)]) / 2;
};
const variance = (xs) => {
  const avg = mean(xs);
  return xs.reduce((sum, x) => sum + (x - avg) ** 2, 0) / (xs.length - 1);
};
const sd = (xs) => Math.sqrt(variance(xs));
const pct = (x) => `${(100 * x).toFixed(3)}%`;
const fmt = (x) => x.toFixed(2);
const span = (xs, format = pct) => `[${xs.map(format).join(', ')}]`;
const draws = 4000;

// Resample whole placements, or whole common pad pairs for the repeated blocks.
function intervals(items, statistic) {
  let state = 20261130;
  function index(n) {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return Math.floor((((t ^ (t >>> 14)) >>> 0) / 4294967296) * n);
  }
  const sampled = Array.from({ length: draws }, () => statistic(items.map(() => items[index(items.length)])));
  return sampled[0].map((_, i) => {
    const s = sorted(sampled.map((row) => row[i]));
    return [s[Math.floor(draws * 0.025)], s[Math.ceil(draws * 0.975) - 1]];
  });
}

function readPairs(file) {
  const [header, ...rows] = text(file).trimEnd().split(/\r?\n/);
  assert.equal(header, 'pair,version,requests,cycles_u,cycles_k,instructions_u,L1_icache_load_misses_u', file);
  assert(rows.length > 0 && rows.length % 2 === 0, `unpaired turn: ${file}`);
  const pairs = [];
  for (let i = 0; i < rows.length; i += 2) {
    const pair = {};
    for (const row of rows.slice(i, i + 2)) {
      const [id, side, ...counts] = row.split(',');
      assert.equal(id, String(i / 2 + 1), `noncontiguous pair in ${file}`);
      assert(['base', 'head'].includes(side) && !pair[side], `invalid side: ${row}`);
      assert(counts.length === 5 && counts.every((c) => /^[1-9]\d*$/.test(c) && Number.isSafeInteger(+c)), `invalid count: ${row}`);
      const [requests, user, kernel, instr] = counts.map(Number);
      pair[side] = { user: user / requests, kernel: kernel / requests, total: (user + kernel) / requests, instr: instr / requests, requests };
    }
    const { base: a, head: b } = pair;
    pairs.push({
      total: b.total / a.total - 1, user: b.user / a.user - 1, kernel: b.kernel / a.kernel - 1, instr: b.instr / a.instr - 1,
      userPart: (b.user - a.user) / a.total, kernelPart: (b.kernel - a.kernel) / a.total,
      share: a.kernel / a.total, headShare: b.kernel / b.total, baseRequests: a.requests,
    });
  }
  return pairs;
}

const changes = (p) => p.pairs.map((x) => x.total);
const medians = (ps) => ps.map((p) => median(changes(p)));
function pairSpread(ps) {
  return Math.sqrt(mean(ps.map((p) => {
    const xs = changes(p), mid = median(xs);
    return xs.reduce((sum, x) => sum + (x - mid) ** 2, 0) / (xs.length - 1);
  })));
}
function contributions(ps) {
  let uu = 0, kk = 0, uk = 0;
  for (const { pairs } of ps) {
    const u = mean(pairs.map((p) => p.userPart)), k = mean(pairs.map((p) => p.kernelPart));
    for (const p of pairs) {
      const x = p.userPart - u, y = p.kernelPart - k, n = pairs.length - 1;
      uu += x * x / n; kk += y * y / n; uk += x * y / n;
    }
  }
  const total = uu + kk + 2 * uk;
  return [(uu + uk) / total, (kk + uk) / total, 2 * uk / total];
}

function describe(label, groups, { seconds, wall } = {}) {
  const ps = groups.flat(), per = ps.every((p) => p.duration !== undefined) ? mean(ps.map((p) => p.duration)) : null;
  const s = sd(medians(ps)), [ci] = intervals(groups, (xs) => [sd(medians(xs.flat()))]);
  const pairs = ps.flatMap((p) => p.pairs), r = ps[0].pairs.length;
  assert(ps.every((p) => p.pairs.length === r), 'mixed R');
  const [u, k, cross] = contributions(ps);
  const baseK = mean(pairs.map((p) => p.share)), headK = mean(pairs.map((p) => p.headShare));
  console.log(`${label}: K=${ps.length} observations, ${groups.length} pad pairs, R=${r}, turn seconds=${seconds ?? 'unavailable'}`);
  console.log(`  measured median of medians ${pct(median(medians(ps)))}; SD ${pct(s)}, estimated bootstrap 95% ${span(ci)}; within-placement pair spread ${pct(pairSpread(ps))}`);
  console.log(`  measured mean cycles shares kernel/user: A ${pct(baseK)}/${pct(1 - baseK)}, B ${pct(headK)}/${pct(1 - headK)}; within-pair variance assigned user/kernel ${pct(u)}/${pct(k)} (cross term ${pct(cross)}, split equally)`);
  console.log(`  measured placement-median SD user ${pct(sd(ps.map((p) => median(p.pairs.map((x) => x.user)))))}; kernel ${pct(sd(ps.map((p) => median(p.pairs.map((x) => x.kernel)))))}; user instructions ${pct(sd(ps.map((p) => median(p.pairs.map((x) => x.instr)))))}`);
  const cost = wall === undefined ? null : wall / ps.length;
  console.log(`  measured mean host-seconds/placement: ${per === null ? 'unavailable (no placement.txt)' : fmt(per)} placement records; ${cost === null ? 'unavailable' : fmt(cost)} including block overhead`);
  const normalized = (sec) => `${pct(s * Math.sqrt(sec / 3600))}, estimated bootstrap 95% ${span(ci.map((v) => v * Math.sqrt(sec / 3600)))}`;
  if (per !== null) console.log(`  estimated spread per host-hour (turn-only SD/sqrt(placements/hour)): ${normalized(per)}`);
  if (cost !== null) console.log(`  estimated spread per host-hour (overhead included): ${normalized(cost)}`);
  return { s, cost };
}

// For each placement and r, enumerate all r-subsets without replacement. The expected across-pad
// sample variance for independent subset draws is Var_i(E[X_i]) + mean_i(Var[X_i]).
function subsetMoments(xs) {
  const rs = Array.from({ length: xs.length }, () => []);
  for (let mask = 1; mask < 2 ** xs.length; ++mask) {
    const set = xs.filter((_, i) => mask & (1 << i));
    rs[set.length - 1].push(median(set));
  }
  return rs.map((ms) => {
    const m = mean(ms);
    return { m, v: mean(ms.map((x) => (x - m) ** 2)) };
  });
}
function profile(placements) {
  return placements[0].map((_, i) => variance(placements.map((p) => p[i].m)) + mean(placements.map((p) => p[i].v)));
}
function fit(vs, first = 1) {
  const xs = vs.map((_, i) => 1 / (i + first)), xm = mean(xs), ym = mean(vs);
  const w = xs.reduce((sum, x, i) => sum + (x - xm) * (vs[i] - ym), 0) / xs.reduce((sum, x) => sum + (x - xm) ** 2, 0);
  const p = ym - w * xm;
  if (p < 0) return [0, xs.reduce((sum, x, i) => sum + x * vs[i], 0) / xs.reduce((sum, x) => sum + x * x, 0), p];
  if (w < 0) return [ym, 0, p];
  return [p, w, p];
}
function decompose(ps) {
  const r = ps[0].pairs.length;
  assert(r === 8, 'historical decomposition expects eight recorded pairs');
  const data = ps.map((p) => {
    const xs = changes(p);
    return { moments: subsetMoments(xs), first: median(xs.slice(0, 4)), last: median(xs.slice(4)) };
  });
  const getFit = (items) => {
    const variances = profile(items.map((x) => x.moments));
    const [p, w, raw] = fit(variances);
    const [tailP, tailW] = fit(variances.slice(3), 4);
    const left = mean(items.map((x) => x.first)), right = mean(items.map((x) => x.last));
    const cov = items.reduce((sum, x) => sum + (x.first - left) * (x.last - right), 0) / (items.length - 1);
    return [Math.sqrt(p), Math.sqrt(w / r), p / (p + w / r), cov, raw, tailP / (tailP + tailW / r)];
  };
  const [p, w, frac, cov, raw, tailFrac] = getFit(data), [pci, wci, fci, cci, , tailCi] = intervals(data, getFit);
  const pp2 = (x) => `${(1e4 * x).toFixed(2)} pp^2`;
  console.log(`  estimated all-subset SD(R=1..8): ${profile(data.map((x) => x.moments)).map((x) => pct(Math.sqrt(x))).join(' ')}`);
  console.log(`  estimated P+W/R: sqrt(P) ${pct(p)} ${span(pci)}, sqrt(W/8) ${pct(w)} ${span(wci)}, R=8 persistent fraction ${pct(frac)} ${span(fci)} (unconstrained P ${pp2(raw)}; R=4..8 fit gives fraction ${pct(tailFrac)} ${span(tailCi)})`);
  console.log(`  measured first-four/last-four median covariance: ${pp2(cov)}; estimated bootstrap 95% ${span(cci, pp2)}`);
  const earlyIndex = ps[0].pairs.map((_, i) => sd(ps.map((p) => p.pairs[i].total)));
  const firstTwo = ps.flatMap((p) => changes(p).slice(0, 2));
  const laterSix = ps.flatMap((p) => changes(p).slice(2));
  const earlyAbs = median(firstTwo.map(Math.abs)), lateAbs = median(laterSix.map(Math.abs));
  const firstRequests = ps.map(({ pairs }) => pairs[0].baseRequests / median([2, 4, 6].map((i) => pairs[i].baseRequests)) - 1);
  const contrast = (sample) => median(sample.map((p) => {
    const xs = changes(p).map(Math.abs);
    return mean(xs.slice(0, 2)) - mean(xs.slice(2));
  }));
  console.log(`  measured SD by pair index 1..8: ${earlyIndex.map(pct).join(' ')}; median |change| pairs 1-2 ${pct(earlyAbs)} vs 3-8 ${pct(lateAbs)}; paired median mean-|change| contrast ${pct(contrast(ps))}, estimated bootstrap 95% ${span(intervals(ps, (x) => [contrast(x)])[0])}`);
  console.log(`  measured pair 1 A throughput vs later odd pairs (same turn order), median change ${pct(median(firstRequests))}`);
}

function readPilot(results) {
  const r = JSON.parse(text(join(results, 'plan', 'resolved.json')));
  assert(r.part === 'pilot' && !r.dry && !r.balancedPhase && r.sides.join() === 'base', `not an ordinary measured pilot: ${results}`);
  assert.equal(r.schedule.length, r.K, 'pilot schedule has wrong length');
  assert.match(text(join(results, 'progress.log')), /^RUN-ENDED complete:/m, `incomplete pilot: ${results}`);
  let previousEnd = -Infinity;
  const ps = r.schedule.map(({ i, seq, comparison }, index) => {
    assert.equal(seq, index + 1, 'bad schedule sequence');
    assert.equal(comparison, `pilot-${r.workload}`);
    const dir = join(results, comparison, `p${String(i).padStart(3, '0')}`);
    const record = text(join(dir, 'placement.txt'));
    assert.match(record, new RegExp(`^seq ${seq}\\r?$`, 'm'));
    const pick = (key) => Date.parse(new RegExp(`^${key} (\\S+Z)\\r?$`, 'm').exec(record)?.[1]);
    const start = pick('started'), end = pick('ended');
    assert(start >= previousEnd && end > start, `invalid placement timing: ${dir}`);
    previousEnd = end;
    const pairs = readPairs(join(dir, `counts-${r.workload}.csv`));
    assert.equal(pairs.length, r.R, `wrong R: ${dir}`);
    const p = r.P[i - 1], q = r.Q[i - 1];
    for (const [side, pad] of [['A', p], ['B', q]]) assert.match(record, new RegExp(`^${side} base-p${pad} [a-f0-9]{64}\\r?$`, 'm'));
    return { id: `${p}/${q}`, pairs, duration: (end - start) / 1000 };
  });
  assert.equal(new Set(ps.map((p) => p.id)).size, r.K, 'repeated/missing pad pair within a block');
  return { r, ps };
}

function readRun(root) {
  const status = text(join(root, 'status'));
  const ordered = ['normal-a', 'fast-a', 'fast-b', 'normal-b'];
  const complete = [...status.matchAll(/^BLOCK-END (\S+) (\d+) \S+\r?$/gm)];
  const blocks = [];
  for (const [, label, secs] of complete) {
    assert.equal(label, ordered[blocks.length], 'block order differs or a block is repeated');
    const results = join(root, label, 'results');
    const { r, ps } = readPilot(results);
    const wall = +secs;
    assert(wall >= ps.reduce((sum, p) => sum + p.duration, 0), `wall time below placement time: ${label}`);
    const report = text(join(results, 'report.md'));
    describe(label, ps.map((p) => [p]), { seconds: r.seconds, wall });
    for (const line of report.split(/\r?\n/).filter((l) => /lag-1|Spearman|zero .*interval/i.test(l))) console.log(`  kit: ${line}`);
    blocks.push({ label, r, ps, wall });
  }
  assert(complete.length === ordered.length && /^NOISE-ENDED 0 \S+ complete\r?\nALL-ENDED\s*$/.test(status.slice(status.lastIndexOf('NOISE-ENDED '))), 'run incomplete: no pooled variant comparison');
  const shapes = ['normal', 'fast'].map((shape) => {
    const [a, b] = blocks.filter((x) => x.label.startsWith(shape));
    assert(a.r.R === b.r.R && a.r.seconds === b.r.seconds, 'inconsistent variant settings');
    return { shape, a, b, byPad: [a, b].map((x) => new Map(x.ps.map((p) => [p.id, p]))) };
  });
  const ids = [...shapes[0].byPad[0].keys()];
  for (const shape of shapes) for (const map of shape.byPad) assert(map.size === ids.length && ids.every((id) => map.has(id)), 'variants do not share the pad pairs');
  const matched = ids.map((id) => shapes.map((s) => s.byPad.map((m) => m.get(id))));
  const runs = shapes.map(({ shape, a, b }, i) => describe(shape, matched.map((x) => x[i]), { seconds: a.r.seconds, wall: a.wall + b.wall }));
  const [normal, fast] = runs;
  const scale = Math.sqrt(fast.cost / normal.cost), ratio = fast.s / normal.s;
  const firstFourRatio = (xs) => sd(medians(xs.flatMap((x) => x[1]))) /
    sd(xs.flatMap((x) => x[0].map((p) => median(changes(p).slice(0, 4)))));
  const [ci, sameRCi] = intervals(matched, (xs) => {
    const spread = (i) => sd(medians(xs.flatMap((x) => x[i])));
    return [spread(1) / spread(0), firstFourRatio(xs)];
  });
  console.log(`fast/normal: measured raw SD ratio ${fmt(ratio)}, estimated bootstrap 95% ${span(ci, fmt)}; estimated equal-host-hour ratio ${fmt(ratio * scale)}, 95% ${span(ci.map((x) => x * scale), fmt)} (fixed observed costs)`);
  console.log(`same-R diagnostic (fast vs first four of normal, not a separately timed shape): measured SD ratio ${fmt(firstFourRatio(matched))}, estimated bootstrap 95% ${span(sameRCi, fmt)}`);
}

function readArchive(root, seconds) {
  let comparisons = 0;
  for (const part of readdirSync(root, { withFileTypes: true }).filter((e) => e.isDirectory()).sort((a, b) => a.name.localeCompare(b.name))) {
    const results = join(root, part.name, 'results');
    if (!existsSync(results)) continue;
    for (const comp of readdirSync(results, { withFileTypes: true }).filter((e) => e.isDirectory() && /^(pilot|aa)-/.test(e.name))) {
      const workload = comp.name.replace(/^(pilot|aa)-/, ''), dir = join(results, comp.name);
      const ps = readdirSync(dir).filter((name) => /^p\d+$/.test(name)).sort().map((id) => ({ id, pairs: readPairs(join(dir, id, `counts-${workload}.csv`)) }));
      describe(`${part.name}/${comp.name} (counts-only archive; turn length declared, not measured)`, ps.map((p) => [p]), { seconds });
      if (comp.name.startsWith('pilot-')) decompose(ps);
      comparisons++;
    }
  }
  assert(comparisons > 0, 'no A/A counts found');
}

try {
  const [mode, root, extra, ...rest] = process.argv.slice(2);
  if (!root || rest.length || (extra !== undefined && mode !== '--archive')) throw new Error('usage: node read-noise.mjs --run <run dir> | --pilot <results dir> | --archive <counts root> [declared turn seconds]');
  if (mode === '--archive') readArchive(root, extra);
  else if (mode === '--pilot') {
    const { r, ps } = readPilot(root);
    describe(`${r.name}/${basename(root)}`, ps.map((p) => [p]), { seconds: r.seconds });
  } else if (mode === '--run') readRun(root);
  else throw new Error(`unknown mode ${mode}`);
} catch (e) {
  console.error(`read-noise: ${e.message}`);
  process.exitCode = 1;
}
