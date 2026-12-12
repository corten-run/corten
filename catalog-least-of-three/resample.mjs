// Resampled estimates for the catalog count read from the least of three loads (#2150).
//
//   node resample.mjs <the #3013 count's report.json> [runs=20000] [seed=2150]
//
// Reads the one-load catalog count of #3013 (248 invocations, one c-16 host, a Xeon Platinum
// 8168, kit at 8acda93d09): each recorded load's user plus kernel cycles a request over its own
// image's median (`base` in the change's base side and both A/A sides, `head` in the change's head
// side), 120 a target. Simulated runs draw loads from those 120 with replacement, independently
// (the re-read found a slow load a transient of one load). A comparison is n pairs; a pair's change
// is head / base - 1; its bound the j-th smallest (j the smallest rank with
// P(Binomial(n, 1/2) >= j) <= 5%), its swapped bound the j-th smallest base / head - 1. A bound less
// +1% inside -2.98% to +3.33% is inside the band, as count-pairs.mjs reads it. An A/A resolves
// when both its bounds are inside; a run reads a miss where its A/A resolves and its change's bound
// less +1% is above +3.33%. Every figure it prints is an estimate from one host's loads, not a
// measurement, but `measured`, which reads that count's loads as they were. Each cell has its own
// stream from the seed, so a cell's figures do not depend on the others. Node 22 or later; 20,000
// runs take about ten minutes.
import { readFileSync } from "node:fs";

const [file, runsArg = "20000", seedArg = "2150"] = process.argv.slice(2);
if (!file) {
  console.error("usage: node resample.mjs <report.json> [runs=20000] [seed=2150]");
  process.exit(2);
}
const RUNS = Number(runsArg), SEED = Number(seedArg);
const BAND = { low: -0.0298, high: 0.0333 }, MARGIN = 0.01, SLOW = 0.1;
const report = JSON.parse(readFileSync(file, "utf8"));

/** mulberry32: a small seeded generator, so each figure is the same on every run. */
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
let cell = 0;
const stream = () => rng(SEED * 1000 + ++cell);

/** The smallest j with P(Binomial(n, 1/2) >= j) <= 5%, as count-pairs.mjs ranks. */
function upperRank(n) {
  const c = [1];
  for (let k = 1; k <= n; k++) c[k] = (c[k - 1] * (n - k + 1)) / k;
  const total = 2 ** n;
  for (let j = 0; j <= n; j++) {
    let tail = 0;
    for (let k = j; k <= n; k++) tail += c[k];
    if (tail / total <= 0.05) return j;
  }
  return n + 1;
}
const median = (xs) => { const s = [...xs].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const inside = (b) => b - MARGIN >= BAND.low && b - MARGIN <= BAND.high;
const pct = (x, d = 1) => `${(x * 100).toFixed(d)}%`;
const signed = (x, d = 2) => `${x >= 0 ? "+" : ""}${(x * 100).toFixed(d)}%`;

/** A comparison's bound and swapped bound from its pairs' two readings. */
function bounds(base, head) {
  const n = base.length, j = upperRank(n);
  const up = base.map((b, i) => head[i] / b - 1).sort((a, b) => a - b);
  const down = base.map((b, i) => b / head[i] - 1).sort((a, b) => a - b);
  return { bound: up[j - 1], swapped: down[j - 1] };
}

// The loads: user plus kernel cycles a request over their image's median, recorded pairs only.
const cyc = (r) => r.userCyclesPerRequest + r.kernelCyclesPerRequest;
const pools = {}, measured = {};
for (const [target, t] of Object.entries(report.targets)) {
  const loads = [];
  for (const [c, list] of Object.entries(t.pairs)) for (const p of list.filter((x) => x.recorded)) for (const s of ["base", "head"]) loads.push({ image: c === "ab" && s === "head" ? "head" : "base", v: cyc(p.rows[s]), row: p.rows[s] });
  const byImage = { base: median(loads.filter((l) => l.image === "base").map((l) => l.v)), head: median(loads.filter((l) => l.image === "head").map((l) => l.v)) };
  const pooled = median(loads.map((l) => l.v));
  const rel = loads.map((l) => l.v / byImage[l.image]);
  pools[target] = rel;
  // User and kernel cycles of each load over their image's medians, and their Pearson r.
  const part = (k) => { const xs = loads.map((l) => l.row[k]); const m = { base: median(xs.filter((_, i) => loads[i].image === "base")), head: median(xs.filter((_, i) => loads[i].image === "head")) }; return xs.map((x, i) => x / m[loads[i].image]); };
  const u = part("userCyclesPerRequest"), kc = part("kernelCyclesPerRequest");
  const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length, mu = mean(u), mk = mean(kc);
  const r = u.reduce((s, x, i) => s + (x - mu) * (kc[i] - mk), 0) / Math.sqrt(u.reduce((s, x) => s + (x - mu) ** 2, 0) * kc.reduce((s, x) => s + (x - mk) ** 2, 0));
  // The change's pairs past the bound's +4.33% (+3.33% and the +1% margin), and how many of them are a slow head load against a base one not slow.
  const ab = t.pairs.ab.filter((p) => p.recorded).map((p) => ({ change: cyc(p.rows.head) / cyc(p.rows.base) - 1, headSlow: cyc(p.rows.head) / byImage.head > 1 + SLOW, baseSlow: cyc(p.rows.base) / byImage.base > 1 + SLOW }));
  const past = ab.filter((p) => p.change > BAND.high + MARGIN);
  measured[target] = {
    loads: loads.length,
    "more than 10% above their image's median": rel.filter((x) => x > 1 + SLOW).length,
    "more than 5% below their image's median": rel.filter((x) => x < 0.95).length,
    "largest above their image's median": signed(Math.max(...rel) - 1, 1),
    "largest above the target's pooled median": signed(Math.max(...loads.map((l) => l.v)) / pooled - 1, 1),
    "Pearson r, kernel cycles with user cycles": r.toFixed(3),
    "the change's pairs past +4.33%": past.length,
    "of those, a slow head load against a base load not slow": past.filter((p) => p.headSlow && !p.baseSlow).length,
  };
}

/** A draw of one load from a pool, or, with `share`, from its core (at most 10% above) or its slow loads (more). */
function drawer(pool, share) {
  if (share == null) return (r) => pool[Math.floor(r() * pool.length)];
  const core = pool.filter((x) => x <= 1 + SLOW), slow = pool.filter((x) => x > 1 + SLOW);
  return (r) => (r() < share ? slow[Math.floor(r() * slow.length)] : core[Math.floor(r() * core.length)]);
}
/** One invocation: k loads; its reading by `how` (least, first, median); its slow loads against its least. */
function invocation(r, draw, k, how, scale = 1, extra = null) {
  const loads = Array.from({ length: k }, () => { let v = draw(r) * scale; if (extra && r() < extra.share) v *= 1 + extra.cost; return v; });
  const least = Math.min(...loads);
  const value = how === "least" ? least : how === "first" ? loads[0] : median(loads);
  return { value, least, slow: loads.filter((x) => x > least * (1 + SLOW)).length, loads: k, median: median(loads) };
}
/** One comparison of n pairs. */
function comparison(r, draw, n, k, how, headScale = 1, extra = null) {
  const base = [], head = [];
  for (let i = 0; i < n; i++) { base.push(invocation(r, draw, k, how)); head.push(invocation(r, draw, k, how, headScale, extra)); }
  return { base, head, ...bounds(base.map((x) => x.value), head.map((x) => x.value)) };
}
const resolved = (c) => inside(c.bound) && inside(c.swapped);
/** A side's invocations whose least is more than 10% above the side's median least. */
const slowLeast = (side) => { const m = median(side.map((x) => x.least)); return side.filter((x) => x.least > m * (1 + SLOW)).length; };
const slowShare = (side) => side.reduce((s, x) => s + x.slow, 0) / side.reduce((s, x) => s + x.loads, 0);

/** A cell: the A/A not resolved, and a run read a miss with the head scaled by `scale`. */
function cellOf(target, { n = 30, k = 1, how = "first", scale = 1, share = null, extra = null } = {}) {
  const r = stream(), draw = drawer(pools[target], share);
  let unresolved = 0, miss = 0;
  for (let i = 0; i < RUNS; i++) {
    const aa = comparison(r, draw, n, k, how);
    const change = comparison(r, draw, n, k, how, scale, extra);
    if (!resolved(aa)) unresolved++;
    else if (change.bound - MARGIN > BAND.high) miss++;
  }
  return { unresolved: unresolved / RUNS, miss: miss / RUNS };
}

const out = { runs: RUNS, seed: SEED, measured };

// 0. Exact, not resampled: at `page`'s pooled slow share, 24 of 120, the chance that ten or more of
// a comparison's 30 head loads are slow, P(Binomial(30, 0.2) >= 10).
{
  const choose = (n, k) => { let c = 1; for (let i = 1; i <= k; i++) c = (c * (n - k + i)) / i; return c; };
  let tail = 0;
  for (let k = 10; k <= 30; k++) tail += choose(30, k) * 0.2 ** k * 0.8 ** (30 - k);
  out.binomial = { "P(Binomial(30, 0.2) >= 10)": tail.toFixed(4) };
}

// 1. The table: one load, the least of three, the median of three, one load at 100 pairs.
const readings = { "one load": { k: 1, how: "first" }, "least of three": { k: 3, how: "least" }, "median of three": { k: 3, how: "median" }, "one load, 100 pairs": { k: 1, how: "first", n: 100 } };
out.table = {};
for (const [name, o] of Object.entries(readings)) {
  const page = cellOf("page", o), json = cellOf("json", o);
  out.table[name] = {
    "page A/A not resolved": pct(page.unresolved), "page no-change miss": pct(page.miss),
    "page miss at +3%": pct(cellOf("page", { ...o, scale: 1.03 }).miss, 0), "page miss at +5%": pct(cellOf("page", { ...o, scale: 1.05 }).miss, 1),
    "json A/A not resolved": pct(json.unresolved), "json no-change miss": pct(json.miss),
  };
}

// 2. At a set share of slow loads: the A/A not resolved read from the least of three and of five;
// the slow loads the report counts (against each invocation's least), which stays under half; and
// the invocations whose least is itself more than 10% above its side's median least.
out.byShare = {};
for (const target of ["page", "json"]) {
  out.byShare[target] = {};
  for (const share of [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]) {
    const r = stream(), draw = drawer(pools[target], share);
    let unresolved = 0, reported = 0, slowInv = 0, sides = 0, over = { 3: 0, 4: 0, 5: 0 };
    for (let i = 0; i < RUNS; i++) {
      const aa = comparison(r, draw, 30, 3, "least");
      if (!resolved(aa)) unresolved++;
      for (const side of [aa.base, aa.head]) {
        sides++;
        reported += slowShare(side);
        const s = slowLeast(side);
        slowInv += s / side.length;
        for (const t of Object.keys(over)) if (s > Number(t)) over[t]++;
      }
    }
    const five = cellOf(target, { k: 5, how: "least", share });
    out.byShare[target][pct(share, 0)] = {
      "A/A not resolved, least of three": pct(unresolved / RUNS), "A/A not resolved, least of five": pct(five.unresolved),
      "slow loads reported (against the invocation's least)": pct(reported / sides),
      "invocations whose least is >10% above the side's median least": pct(slowInv / sides),
      "a side of 30 with more than 3 such": pct(over[3] / sides), "more than 4": pct(over[4] / sides), "more than 5": pct(over[5] / sides),
    };
  }
}

// 2b. A whole run of 30 pairs of both targets at a set share: how often more than one in eight of
// its recorded invocations (240: two targets, two comparisons, two sides) have a least more than
// 10% above their side's median least, and how often an A/A of either target does not resolve.
out.byShareRun = {};
for (const share of [0.2, 0.3, 0.4, 0.5, 0.6, 0.7]) {
  const r = stream(), draws = { page: drawer(pools.page, share), json: drawer(pools.json, share) };
  let fired = 0, unresolved = 0, total = 0;
  for (let i = 0; i < RUNS; i++) {
    let slowInv = 0, inv = 0, bad = false;
    for (const target of ["page", "json"]) {
      const aa = comparison(r, draws[target], 30, 3, "least"), change = comparison(r, draws[target], 30, 3, "least");
      if (!resolved(aa)) bad = true;
      for (const side of [aa.base, aa.head, change.base, change.head]) { slowInv += slowLeast(side); inv += side.length; }
    }
    total += slowInv / inv;
    if (slowInv * 8 > inv) fired++;
    if (bad) unresolved++;
  }
  out.byShareRun[pct(share, 0)] = { "such invocations, mean share of a run's": pct(total / RUNS), "runs with more than one in eight": pct(fired / RUNS), "runs with an A/A not resolved": pct(unresolved / RUNS) };
}

// 3. The pool's own share (no set share): the same counts, and how often the change's slow-load
// split (head's share less base's) is wider than its A/A's under no change, at 16, 30 and 100 pairs.
out.splitRule = {};
for (const target of ["page", "json"]) {
  out.splitRule[target] = {};
  for (const n of [16, 30, 100]) {
    const r = stream(), draw = drawer(pools[target]);
    let wider = 0, over3 = 0, sides = 0, slowInv = 0;
    for (let i = 0; i < RUNS; i++) {
      const aa = comparison(r, draw, n, 3, "least"), change = comparison(r, draw, n, 3, "least");
      const split = (c) => Math.abs(slowShare(c.head) - slowShare(c.base));
      if (split(change) > split(aa)) wider++;
      for (const side of [aa.base, aa.head, change.base, change.head]) { sides++; const s = slowLeast(side); slowInv += s / side.length; if (s / side.length > 1 / 8) over3++; }
    }
    out.splitRule[target][`${n} pairs`] = { "change's split wider than its A/A's, no change": pct(wider / RUNS), "slow invocations, mean share": pct(slowInv / sides), "a side above one in eight": pct(over3 / sides) };
  }
  // A change that moves the slow share from 25% to 50% of loads and nothing else, 30 and 100 pairs.
  for (const n of [30, 100]) {
    const r = stream(), lo = drawer(pools[target], 0.25), hi = drawer(pools[target], 0.5);
    let wider = 0, miss = 0, bound = 0;
    for (let i = 0; i < RUNS; i++) {
      const aa = comparison(r, lo, n, 3, "least");
      const base = [], head = [];
      for (let p = 0; p < n; p++) { base.push(invocation(r, lo, 3, "least")); head.push(invocation(r, hi, 3, "least")); }
      const change = { base, head, ...bounds(base.map((x) => x.value), head.map((x) => x.value)) };
      const split = (c) => Math.abs(slowShare(c.head) - slowShare(c.base));
      if (split(change) > split(aa)) wider++;
      if (resolved(aa) && change.bound - MARGIN > BAND.high) miss++;
      bound += change.bound;
    }
    out.splitRule[target][`slow share 25% to 50%, ${n} pairs`] = { "split wider than its A/A's": pct(wider / RUNS), "read a miss": pct(miss / RUNS), "mean bound": signed(bound / RUNS) };
  }
}

// 4. What the least hides. (a) A cost of +5% (under 10%, so no load it hits is slow by it) in a
// share q of the head's loads: the mean bound read from one load and from the least of three, at
// 30 and 100 pairs. (b) A wider core: the least of three normal draws sits 0.85 standard deviations
// below their middle (the expected least of three standard normals is -3 / (2 sqrt(pi))).
out.intermittent = {};
for (const target of ["page"]) {
  for (const n of [30, 100]) {
    for (const q of [0.25, 0.5, 0.75, 0.9, 1]) {
      const row = {};
      for (const [name, o] of [["one load", { k: 1, how: "first" }], ["least of three", { k: 3, how: "least" }]]) {
        const r = stream(), draw = drawer(pools[target]);
        let shift = 0;
        for (let i = 0; i < RUNS / 4; i++) {
          // The same draws with and without the cost: the bound's shift is the cost's alone.
          const s = Math.floor(r() * 2 ** 32);
          const withCost = comparison(rng(s), draw, n, o.k, o.how, 1, { share: q, cost: 0.05 });
          const without = comparison(rng(s), draw, n, o.k, o.how, 1, { share: q, cost: 0 });
          shift += withCost.bound - without.bound;
        }
        row[name] = signed(shift / (RUNS / 4));
      }
      out.intermittent[`${target}, ${n} pairs, +5% in ${pct(q, 0)} of loads`] = row;
    }
  }
}
{
  const r = stream();
  let sum = 0;
  const N = RUNS * 10;
  const normal = () => { let u = 0, v = 0; while (u === 0) u = r(); v = r(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v); };
  for (let i = 0; i < N; i++) sum += Math.min(normal(), normal(), normal());
  out.leastOfThreeNormals = { simulated: (sum / N).toFixed(3), exact: (-3 / (2 * Math.sqrt(Math.PI))).toFixed(3) };
}
console.log(JSON.stringify(out, null, 1));
