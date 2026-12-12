// The margin of the catalog count's slow-load rule (#2150, #3221), resampled, without the A/A.
//
//   node margin.mjs <the #3013 count's report.json> [runs=20000] [seed=2150]
//
// The rule: a count goes to the maintainer when its change's slow loads, `head` less `base`,
// exceed a margin. Slow loads are counted against each invocation's own least, as count-pairs.mjs
// counts them, over each side's 3n loads. The A/A takes no part: under no change its difference
// and the change's both centre on 0, so subtracting it only adds its spread. Loads are drawn as
// resample.mjs (under evidence/catalog-least-of-three) draws them: each recorded load of the
// #3013 count over its image's median, independently, from the target's own loads or, with a set
// slow share, from its core (at most 10% above) or its slow loads (more). Under no change both
// sides draw alike; a change draws its head from a share 10 or 20 points higher. Only 16, 30 and
// 100 pairs are resampled. For each, target and share this prints the 95th and 99th percentiles
// of the change's difference with no change, the least whole margin that keeps the share referred
// at or under 5%, and, at the margin chosen, the share referred with no change and with a change:
// from each target's own share (20% `page`, 27.5% `json`, its own loads' share of slow loads past
// 10%), and from set shares of 20% to 70%. Every figure is an estimate from one host's loads.
// Each cell has its own stream from the seed.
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
// Each target's own share of loads more than 10% above its image's median.
const ownShare = Object.fromEntries(Object.entries(pools).map(([t, p]) => [t, p.filter((x) => x > 1 + SLOW).length / p.length]));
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
/** The change's slow loads of one run, `head` less `base`, in loads. */
function changes(target, n, share, headShare = share) {
  const r = stream(), base = drawer(pools[target], share), head = drawer(pools[target], headShare);
  const out = new Int32Array(RUNS);
  for (let i = 0; i < RUNS; i++) out[i] = side(r, head, n) - side(r, base, n);
  return out;
}
const quantile = (xs, q) => { const s = Int32Array.from(xs).sort(); return s[Math.min(s.length - 1, Math.ceil(q * s.length) - 1)]; };
const above = (xs, m) => xs.reduce((k, x) => k + (x > m), 0) / xs.length;

const PAIRS = [16, 30, 100];
const SHARES = [null, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
const label = (s) => (s == null ? "own loads" : `${Math.round(s * 100)}% slow`);
const out = { runs: RUNS, seed: SEED, "own share": Object.fromEntries(Object.entries(ownShare).map(([t, s]) => [t, pct(s)])), noChange: {} };
// 1. No change: the difference's percentiles and the least margin for at most 5%, over sqrt(n).
for (const n of PAIRS) {
  const rows = {};
  let worst = 0;
  for (const target of ["page", "json"]) for (const s of SHARES) {
    const x = changes(target, n, s);
    let m = 0;
    while (above(x, m) > 0.05) m++;
    worst = Math.max(worst, m);
    rows[`${target}, ${label(s)}`] = { "95th percentile": quantile(x, 0.95), "99th percentile": quantile(x, 0.99), "least margin for at most 5%": m, "that over sqrt(pairs)": (m / Math.sqrt(n)).toFixed(2) };
  }
  rows["least margin for at most 5% at every share"] = worst;
  rows["that over sqrt(pairs)"] = (worst / Math.sqrt(n)).toFixed(2);
  out.noChange[`${n} pairs`] = rows;
}
// 2. The margin chosen, and how it refers with no change and with a change.
const C = 1.75;
const marginOf = (n) => Math.ceil(C * Math.sqrt(n));
out.margin = { rule: `refer when the change's slow loads, head less base, are more than ceil(${C} sqrt(pairs))`, ...Object.fromEntries(PAIRS.map((n) => [`${n} pairs`, marginOf(n)])) };
out.referred = {};
for (const n of PAIRS) {
  const m = marginOf(n), rows = {};
  for (const target of ["page", "json"]) for (const s of SHARES) {
    const row = { "no change": pct(above(changes(target, n, s), m)) };
    // A rise is drawn at set shares: from the target's own share for its own loads.
    const from = s ?? ownShare[target];
    for (const up of [0.1, 0.2]) if (from + up <= 0.9 + 1e-9) row[`slow share +${Math.round(up * 100)} points from ${pct(from)}`] = pct(above(changes(target, n, from, from + up), m));
    rows[`${target}, ${label(s)}`] = row;
  }
  out.referred[`${n} pairs, margin ${m}`] = rows;
}
console.log(JSON.stringify(out, null, 1));
