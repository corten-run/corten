// Per-seed head/base change in user+kernel cycles from the dx shuffle rows (G groups).
import { readFileSync } from "node:fs";
const rows = readFileSync(process.argv[2], "utf8").trim().split("\n").map((l) => l.split(" "));
const cyc = new Map(); // tag -> {v, u, k}
for (const [tag, v, ev, val] of rows) {
  if (!tag.startsWith("G")) continue;
  const e = cyc.get(tag) ?? { v, u: 0, k: 0 }; if (ev === "cycles:u") e.u = +val; if (ev === "cycles:k") e.k = +val; cyc.set(tag, e);
}
const seeds = new Map();
for (const [tag, e] of cyc) {
  const [, g, r] = tag.match(/^(G\d+)-(\d+)-/);
  const s = seeds.get(g) ?? {}; (s[r] ??= {})[e.v.split("-")[0]] = e.u + e.k; seeds.set(g, s);
}
const all = [], bases = [], heads = [];
for (const [g, s] of seeds) {
  const ch = Object.values(s).map((p) => p.head / p.base - 1).sort((a, b) => a - b);
  const med = ch[1];
  all.push(med);
  const b = Object.values(s).map((p) => p.base), h = Object.values(s).map((p) => p.head);
  bases.push(b.reduce((a, c) => a + c) / b.length); heads.push(h.reduce((a, c) => a + c) / h.length);
  console.log(g, ch.map((x) => (100 * x).toFixed(2)).join(" "), "median", (100 * med).toFixed(2), "base", (b.reduce((a, c) => a + c) / 3).toFixed(0), "head", (h.reduce((a, c) => a + c) / 3).toFixed(0));
}
const sd = (a) => { const m = a.reduce((x, y) => x + y) / a.length; return Math.sqrt(a.reduce((x, y) => x + (y - m) ** 2, 0) / (a.length - 1)); };
const mean = (a) => a.reduce((x, y) => x + y) / a.length;
console.log("median-of-3 changes: mean", (100 * mean(all)).toFixed(2), "sd", (100 * sd(all)).toFixed(2));
console.log("base per-seed cost: rel sd", (100 * sd(bases) / mean(bases)).toFixed(2), "head rel sd", (100 * sd(heads) / mean(heads)).toFixed(2));
