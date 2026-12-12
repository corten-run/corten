// Reads the A/A of the least-of-three catalog count (16 pairs a target, one c-16 host, a Xeon
// Platinum 8280, kit and image at 25cc2268ca; the image against itself under a second ID, so the
// run's change is an A/A too) from its report.json and ledger:
//
//   node aa.mjs <report.json> [invocations.jsonl]
//
// For each target and comparison: the bound and swapped bound read from each invocation's least
// load (the count's reading), from its first load alone (the one-load reading before #2150) and
// from its median load, each with whether it is inside the default band less +1%; each side's
// slow loads (more than 10% above their own invocation's least) and slow invocations (a least
// more than 10% above the side's median least, read exactly); the change's slow-load split
// against its A/A's; where each invocation's least fell; and, from the ledger, each invocation's
// time. Bounds here are read in doubles, as a check of the report's, which count-pairs.mjs reads
// exactly from the whole counts; the slow readings are the ones count-pairs.mjs makes since
// #2150's review, which this run's kit did not yet print.
import { readFileSync } from "node:fs";

const [file, ledger] = process.argv.slice(2);
if (!file) {
  console.error("usage: node aa.mjs <report.json> [invocations.jsonl]");
  process.exit(2);
}
const report = JSON.parse(readFileSync(file, "utf8"));
const BAND = report.band, MARGIN = report.margin, SLOW_PCT = report.slowPct;
const cyc = (r) => r.userCyclesPerRequest + r.kernelCyclesPerRequest;
const median = (xs) => { const s = [...xs].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const signed = (x, d = 2) => (x == null ? "none" : `${x >= 0 ? "+" : ""}${(x * 100).toFixed(d)}%`);
const pts = (x) => `${x >= 0 ? "+" : ""}${(x * 100).toFixed(1)} points`;
/** The smallest j with P(Binomial(n, 1/2) >= j) <= 5%. */
function upperRank(n) {
  const c = [1];
  for (let k = 1; k <= n; k++) c[k] = (c[k - 1] * (n - k + 1)) / k;
  for (let j = 0; j <= n; j++) { let tail = 0; for (let k = j; k <= n; k++) tail += c[k]; if (tail / 2 ** n <= 0.05) return j; }
  return n + 1;
}
const inside = (b) => b - MARGIN >= BAND.low && b - MARGIN <= BAND.high;
/** Invocations whose least is more than SLOW_PCT% above the side's median least, exactly. */
function slowInvocations(leasts) {
  if (!leasts.length) return 0;
  const s = leasts.map(BigInt).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)), m = s.length >> 1;
  const twice = s.length % 2 ? 2n * s[m] : s[m - 1] + s[m];
  return s.filter((x) => x * 200n > twice * BigInt(100 + SLOW_PCT)).length;
}
const pick = { least: (rows) => Math.min(...rows.map(cyc)), "first load": (rows) => cyc(rows[0]), "median load": (rows) => median(rows.map(cyc)) };

const out = {};
for (const [target, t] of Object.entries(report.targets)) {
  out[target] = { "verdict as the run read it": t.reading.verdict, comparisons: {} };
  const slow = {};
  for (const [c, list] of Object.entries(t.pairs)) {
    const rec = list.filter((p) => p.recorded && p.loads?.base && p.loads?.head);
    const n = rec.length, j = upperRank(n), row = { pairs: n, rank: j };
    for (const [how, f] of Object.entries(pick)) {
      const up = rec.map((p) => f(p.loads.head.rows) / f(p.loads.base.rows) - 1).sort((a, b) => a - b);
      const down = rec.map((p) => f(p.loads.base.rows) / f(p.loads.head.rows) - 1).sort((a, b) => a - b);
      row[how] = { bound: signed(up[j - 1]), swapped: signed(down[j - 1]), resolved: inside(up[j - 1]) && inside(down[j - 1]), "per-pair change, median": signed(median(up)), least: signed(up[0]) };
    }
    const side = (s) => {
      const read = rec.map((p) => p.loads[s]);
      return { slow: read.reduce((a, l) => a + l.slow, 0), loads: read.reduce((a, l) => a + l.rows.length, 0), invocations: read.length, slowInvocations: slowInvocations(read.map((l) => cyc(l.rows[l.least]))) };
    };
    slow[c] = { base: side("base"), head: side("head") };
    const at = [0, 0, 0];
    for (const p of rec) for (const s of ["base", "head"]) at[p.loads[s].least] += 1;
    out[target].comparisons[c === "ab" ? "the change" : "its A/A"] = { ...row, slow: slow[c], "least on load 1, 2, 3": at };
  }
  const split = (c) => slow[c].head.slow / slow[c].head.loads - slow[c].base.slow / slow[c].base.loads;
  // Wider, compared exactly: |a/b| > |c/d| as |a|d > |c|b over whole counts.
  const frac = (c) => [BigInt(slow[c].head.slow * slow[c].base.loads - slow[c].base.slow * slow[c].head.loads), BigInt(slow[c].head.loads * slow[c].base.loads)];
  const abs = (x) => (x < 0n ? -x : x), [an, ad] = frac("ab"), [bn, bd] = frac("aa");
  out[target]["slow-load split, head less base"] = { "the change": pts(split("ab")), "its A/A": pts(split("aa")), "the change's wider": abs(an) * bd > abs(bn) * ad };
}
if (ledger) {
  const recs = new Map();
  for (const line of readFileSync(ledger, "utf8").split("\n").filter(Boolean)) { const r = JSON.parse(line); recs.set(r.name, { ...recs.get(r.name), ...r }); }
  const all = [...recs.values()], ended = all.filter((r) => r.ended != null);
  const times = ended.map((r) => (r.ended - r.started) / 1000).sort((a, b) => a - b);
  out.invocations = { started: all.length, ended: ended.length, "exit 0": ended.filter((r) => r.rc === 0).length, "seconds, median": median(times).toFixed(1), "seconds, least": times[0].toFixed(1), "seconds, most": times.at(-1).toFixed(1), "minutes, first start to last end": ((Math.max(...ended.map((r) => r.ended)) - Math.min(...all.map((r) => r.started))) / 60000).toFixed(1) };
}
console.log(JSON.stringify(out, null, 1));
