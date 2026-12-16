// layout.mjs: a placement's functions against its side's unpadded binary (the placement plan's
// first point, CONTRIBUTING.md, Pull requests, item 2):
//   node layout.mjs <unpadded binary> <placement> <pad bytes> [--second]
// Reads both binaries' defined function symbols (nm) and .text's start (readelf). The placement
// passes when it holds exactly the unpadded binary's functions and the pad, the pad at the start
// of .text, every function named once in each binary moved by exactly the pad's size, and every
// pair of those that are neighbours at distinct addresses in the unpadded binary still next to
// each other in order. A ThinLTO suffix (".llvm.<n>") is not part of a name. With --second, for a
// run with code aligned beyond 16 bytes: both pads are among the placement's functions and the
// shift is not asked, since map.mjs's check stands in for it. A name defined more than once in a
// binary (local functions of one name) has no one address to compare and is left out of the shift
// and the order; the count of them is printed. With --shuffled <link seed>, for a placement linked
// in LLD's shuffled order (links.mjs): it holds exactly the unpadded binary's functions and the pad,
// the pad at the start of .text and every other function after it, each function at the same
// address mod 16 (its place in a 16-byte step, which a section aligned to 16 keeps wherever it
// lies), and at most half of the unpadded binary's neighbours still next to each other in order,
// so the order is not the unshuffled one; the shift is not asked. Prints the counts and a last
// line of JSON; exits 1 with each reason the placement fails.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export const PADS = ["corten_layout_pad", "corten_layout_pad2"];

/** nm's defined function symbols: name -> address, null for a name defined more than once. */
export function symbols(nm) {
  const seen = new Map();
  for (const l of nm.split("\n")) {
    const m = /^([0-9a-f]+) [tTwW] (.+)$/.exec(l);
    if (!m) continue;
    const name = m[2].replace(/\.llvm\.\d+$/, "");
    seen.set(name, seen.has(name) ? null : parseInt(m[1], 16));
  }
  return seen;
}

/** .text's address in readelf -SW's output. */
export function textStart(readelf) {
  const m = /\]\s+\.text\s+\S+\s+([0-9a-f]+)\s/.exec(readelf);
  if (!m) throw new Error("no .text in readelf's sections");
  return parseInt(m[1], 16);
}

/**
 * fa, fb: symbols() of the unpadded binary and of the placement; text: the placement's .text start.
 * shuffle: the link seed of a placement linked in a shuffled order, or null.
 */
export function compare(fa, fb, text, pad, second = false, shuffle = null) {
  if (shuffle != null && second) throw new Error("a shuffled link order takes no second pad");
  const pads = second ? PADS : PADS.slice(0, 1), why = [];
  const onlyA = [...fa.keys()].filter((n) => !fb.has(n)), onlyB = [...fb.keys()].filter((n) => !fa.has(n));
  if (onlyA.length) why.push(`${onlyA.length} functions only in the unpadded binary: ${onlyA.slice(0, 3).join(", ")}`);
  if (onlyB.sort().join() !== [...pads].sort().join()) why.push(`only in the placement: ${onlyB.join(", ") || "nothing"}, not ${pads.join(" and ")}`);
  if (fb.get(PADS[0]) !== text) why.push("the pad is not at the start of .text");
  const both = [];
  for (const [name, at] of fa) { const bt = fb.get(name); if (at != null && bt != null) both.push({ name, at, bt }); }
  const exact = both.filter((f) => f.bt - f.at === pad).length;
  if (!second && shuffle == null && exact !== both.length) why.push(`${both.length - exact} of ${both.length} functions moved by other than the pad's ${pad} bytes`);
  const step = both.filter((f) => (((f.bt - f.at) % 16) + 16) % 16 === 0).length, before = both.filter((f) => f.bt < text + pad).length;
  if (shuffle != null) {
    if (step !== both.length) why.push(`${both.length - step} of ${both.length} functions not at their unpadded address mod 16`);
    if (before) why.push(`${before} functions lie before the end of the pad`);
  }
  const byA = [...both].sort((x, y) => x.at - y.at);
  const rankB = new Map([...both].sort((x, y) => x.bt - y.bt).map((f, i) => [f.name, i]));
  let neighbours = 0, kept = 0;
  for (let i = 1; i < byA.length; i++) {
    if (byA[i].at === byA[i - 1].at) continue;
    neighbours++;
    if (rankB.get(byA[i].name) - rankB.get(byA[i - 1].name) === 1) kept++;
  }
  if (shuffle == null ? kept !== neighbours : 2 * kept > neighbours) why.push(`neighbours still next to each other in order: ${kept} of ${neighbours}${shuffle == null ? "" : ", more than half: not a shuffled order"}`);
  // Names defined more than once have no one address to compare: they are counted, not checked.
  const repeated = [...fa].filter(([name, at]) => at == null || fb.get(name) === null).length;
  return { ok: why.length === 0, why, pad, second, ...(shuffle != null && { shuffle, step }), functions: both.length, repeated, exact, neighbours, neighboursKept: kept, onlyA, onlyB };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const args = process.argv.slice(2), second = args.includes("--second");
  const s = args.indexOf("--shuffled"), shuffle = s < 0 ? null : Number(args.splice(s, 2)[1]);
  const [a, b, padArg] = args.filter((x) => x !== "--second"), pad = Number(padArg);
  if (!a || !b || !Number.isInteger(pad) || (shuffle !== null && (!Number.isInteger(shuffle) || shuffle < 1 || second))) { console.error("usage: node layout.mjs <unpadded binary> <placement> <pad bytes> [--second | --shuffled <link seed>]"); process.exit(2); }
  const nm = (bin) => symbols(execFileSync("nm", ["--defined-only", bin], { encoding: "utf8", maxBuffer: 1 << 28 }));
  const r = compare(nm(a), nm(b), textStart(execFileSync("readelf", ["-SW", b], { encoding: "utf8" })), pad, second, shuffle);
  console.log(`functions in both: ${r.functions}; names defined more than once in a binary, left out of the shift and the order: ${r.repeated}; moved by exactly the pad: ${r.exact}${second ? " (not asked: the map's check stands in)" : shuffle != null ? ` (not asked: link order shuffled with seed ${shuffle}); at their unpadded address mod 16: ${r.step}` : ""}; neighbours kept: ${r.neighboursKept} of ${r.neighbours}; only in the placement: ${r.onlyB.join(", ")}`);
  console.log("JSON " + JSON.stringify({ ...r, onlyA: r.onlyA.length }));
  for (const w of r.why) console.error(`layout.mjs: ${w}`);
  process.exit(r.ok ? 0 : 1);
}
