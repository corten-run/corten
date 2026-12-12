// The margin of the catalog count's slow-load rule (#2150, #3221), resampled.
//
//   node margin.mjs <the #3013 count's report.json> [runs=20000] [seed=2150]
//
// The rule: a count goes to the maintainer when its change's slow-load difference, `head` less
// `base`, exceeds its own A/A's by more than a margin, both in slow loads (counted against each
// invocation's own least, as count-pairs.mjs counts them) over each side's 3n loads. Loads are
// drawn as resample.mjs (under evidence/catalog-least-of-three) draws them: each recorded load of
// the #3013 count over its image's median, independently, from the target's own loads or, with a
// set slow share, from its core (at most 10% above) or its slow loads (more). Under no change all
// four sides draw alike; a change draws the head of the change from a share 10 or 20 points
// higher. For each pair count, target and share this prints the 95th and 99th percentiles of the
// excess (change's difference less the A/A's, in loads), the share of runs referred at each
// margin, and, for the margin chosen, the share referred with no change and with a change.
// Every figure is an estimate from one host's loads. Each cell has its own stream from the seed.
import { readFileSync } from "node:fs";

const [file, runsArg = "20000", seedArg = "2150"] = process.argv.slice(2);
if (!file) {
  console.error("usage: node margin.mjs <report.json> [runs=20000] [seed=2150]");
  process.exit(2);
}
const RUNS = Number(runsArg), SEED = Number(seedArg), SLOW = 0.1;
const report = JSON.parse(readFileSync(file, "utf8"));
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
const median = (xs) => { const s = [...xs].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const pct = (x) => `${(x * 100).toFixed(1)}%`;

const cyc = (r) => r.userCyclesPerRequest + r.kernelCyclesPerRequest;
const pools = {};
for (const [target, t] of Object.entries(report.targets)) {
  const loads = [];
  for (const [c, list] of Object.entries(t.pairs)) for (const p of list.filter((x) => x.recorded)) for (const s of ["base", "head"]) loads.push({ image: c === "ab" && s === "head" ? "head" : "base", v: cyc(p.rows[s]) });
  const m = { base: median(loads.filter((l) => l.image === "base").map((l) => l.v)), head: median(loads.filter((l) => l.image === "head").map((l) => l.v)) };
  pools[target] = loads.map((l) => l.v / m[l.image]);
}
function drawer(pool, share) {
  if (share == null) return (r) => pool[Math.floor(r() * pool.length)];
  const core = pool.filter((x) => x <= 1 + SLOW), slow = pool.filter((x) => x > 1 + SLOW);
  return (r) => (r() < share ? slow[Math.floor(r() * slow.length)] : core[Math.floor(r() * core.length)]);
}
/** A side of n invocations of three loads: its slow loads, each against its own invocation's least. */
function side(r, draw, n) {
  let slow = 0;
  for (let i = 0; i < n; i++) {
    const a = draw(r), b = draw(r), c = draw(r), least = Math.min(a, b, c) * (1 + SLOW);
    slow += (a > least) + (b > least) + (c > least);
  }
  return slow;
}
/** The excess of one run, in loads: (change head - change base) - (A/A head - A/A base). */
function excesses(target, n, share, headShare = share) {
  const r = stream(), draw = drawer(pools[target], share), head = drawer(pools[target], headShare);
  const out = new Int32Array(RUNS);
  for (let i = 0; i < RUNS; i++) out[i] = side(r, head, n) - side(r, draw, n) - (side(r, draw, n) - side(r, draw, n));
  return out;
}
const quantile = (xs, q) => { const s = Int32Array.from(xs).sort(); return s[Math.min(s.length - 1, Math.ceil(q * s.length) - 1)]; };
const above = (xs, m) => xs.reduce((k, x) => k + (x > m), 0) / xs.length;

const SHARES = [null, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
const label = (s) => (s == null ? "own loads" : `${Math.round(s * 100)}% slow`);
const out = { runs: RUNS, seed: SEED, noChange: {} };
// 1. No change: the excess's percentiles, and its spread over sqrt(n), at 16, 30 and 100 pairs.
const worst = {};
for (const n of [16, 30, 100]) {
  out.noChange[`${n} pairs`] = {};
  worst[n] = 0;
  for (const target of ["page", "json"]) for (const s of SHARES) {
    const x = excesses(target, n, s);
    const p95 = quantile(x, 0.95);
    // The least whole margin that refers at most 5% of runs here.
    let m = 0;
    while (above(x, m) > 0.05) m++;
    worst[n] = Math.max(worst[n], m);
    out.noChange[`${n} pairs`][`${target}, ${label(s)}`] = { "95th percentile": p95, "99th percentile": quantile(x, 0.99), "least margin for at most 5%": m, "that over sqrt(pairs)": (m / Math.sqrt(n)).toFixed(2) };
  }
  out.noChange[`${n} pairs`]["least margin for at most 5% at every share"] = worst[n];
}
// 2. The margin: 2.5 sqrt(pairs) loads, rounded up, and how it refers with no change and with a change.
const marginOf = (n) => Math.ceil(2.5 * Math.sqrt(n));
out.margin = { rule: "refer when the excess is more than ceil(2.5 sqrt(pairs)) slow loads", "16 pairs": marginOf(16), "30 pairs": marginOf(30), "100 pairs": marginOf(100) };
out.referred = {};
for (const n of [16, 30, 100]) {
  const m = marginOf(n), rows = {};
  for (const target of ["page", "json"]) for (const s of SHARES) {
    const row = { "no change": pct(above(excesses(target, n, s), m)) };
    const base = s ?? (target === "page" ? 0.2 : 0.275);
    for (const up of [0.1, 0.2]) if (base + up <= 0.9) row[`slow share +${Math.round(up * 100)} points`] = pct(above(excesses(target, n, s ?? base, base + up), m));
    rows[`${target}, ${label(s)}`] = row;
  }
  out.referred[`${n} pairs, margin ${m}`] = rows;
}
console.log(JSON.stringify(out, null, 1));
