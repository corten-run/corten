// Advisory evidence only. The ordinary comparator still decides answers and all three costs.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { figure, readings } from "./compare.mjs";
import { differences, image } from "./reach.mjs";

const sides = /** @type {const} */ (["base", "head"]);
/** @typedef {typeof sides[number]} Side */
/** @typedef {import('./reach.mjs').Reach} Reach */
/** @typedef {{ file: string, sequence: number[] }} Hit */
/** @typedef {{ counts: number[], median: number, windows: (Omit<Reach, 'functions'> | null)[] }} Observation */
/** @typedef {{ file: string, name: string, depth: number, base: Observation | null, head: Observation | null, baseSpan: number | null, movement: number | null, changedExtents: number, status: string }} Row */
const nat = (/** @type {number} */ n) => Number.isSafeInteger(n) && n >= 0;

/** @param {any} reach @param {number} instructions @param {number} size @returns {Reach | null} */
export function validatedReach(reach, instructions, size) {
  if (!reach || !nat(reach.outside) || !nat(reach.unknown) || !nat(reach.mapped) || !reach.mapped ||
      reach.mapped + reach.outside + reach.unknown !== instructions || !Array.isArray(reach.functions) ||
      !reach.functions.length || reach.functions.some((/** @type {number} */ i, /** @type {number} */ at) => !nat(i) || i >= size || (at && reach.functions[at - 1] >= i))) return null;
  return reach;
}

/** @param {string} directory @param {string} file */
function read(directory, file) {
  try { return readFileSync(join(directory, file), "utf8"); }
  catch (error) { if (/** @type {NodeJS.ErrnoException} */ (error).code !== "ENOENT") throw error; return ""; }
}

/** @param {string} builds @param {string} joined */
export function report(builds, joined) {
  const began = performance.now();
  const collection = read(joined, "collection").trimEnd();
  const pair = /^pair ([a-f0-9]{64}) ([a-f0-9]{64})$/.exec(collection);
  if (!pair) return { unavailable: collection.startsWith("single ") ? "One verified binary was counted; no two-build reach map." : "No distinct built pair." };
  const commits = sides.map((side) => read(joined, `${side}/commit`).trimEnd());
  const images = commits.map((commit, i) => {
    if (!/^[a-f0-9]{40}$/.test(commit)) throw new Error("reach needs full source commits");
    const probe = image(join(builds, "bin", commit));
    if (probe.sha256 !== pair[i + 1]) throw new Error("reach probe does not match its build checksum");
    return probe;
  });
  const native = sides.some((side) => read(joined, `${side}/own-http1`) === "native\n");
  const mapped = mapCases(images, native, (side, file) => read(joined, `${side}/${file}`));
  return {
    probes: Object.fromEntries(sides.map((side, i) => [side, { commit: commits[i], sha256: images[i].sha256 }])),
    connection: native ? "native" : "historical", ...mapped, seconds: (performance.now() - began) / 1000,
  };
}

/** @param {import('./reach.mjs').Image[]} images @param {boolean} native @param {(side: Side, file: string) => string} receipt */
export function mapCases(images, native, receipt) {
  const changed = differences(images[0].code, images[1].code);
  const changedIds = sides.map((side) => {
    /** @type {Map<number, number>} */
    const ids = new Map();
    for (const [index, change] of changed.entries()) {
      const id = change[side];
      if (id !== undefined) ids.set(id, index);
    }
    return ids;
  });
  const reaches = images.map(() => /** @type {Map<number, Hit[]>} */ (new Map()));
  /** @type {Row[]} */
  const cases = [];
  for (const { file, expect } of readings({ native })) {
    if (expect.kind !== "instructions") continue;
    const changedHere = new Set();
    const [base, head] = sides.map((side, i) => {
      const found = figure(receipt(side, file), expect);
      if (!found) return null;
      const map = new Map();
      const windows = found.windows.map((/** @type {{ instructions: number, reach?: unknown }} */ window, /** @type {number} */ index) => {
        const observed = found.probeSha256 === images[i].sha256 ? validatedReach(window.reach, window.instructions, images[i].code.length) : null;
        if (!observed) return null;
        const { functions, ...costs } = observed;
        for (const id of functions) {
          if (!map.has(id)) map.set(id, []);
          map.get(id).push(index + 1);
        }
        return costs;
      });
      for (const [id, sequence] of map) {
        const change = changedIds[i].get(id);
        if (change === undefined) continue;
        changedHere.add(change);
        if (!reaches[i].has(id)) reaches[i].set(id, []);
        reaches[i].get(id)?.push({ file, sequence });
      }
      return { counts: found.counts, median: found.median, windows };
    });
    const baseSpan = base ? Math.max(...base.counts) - Math.min(...base.counts) : null;
    const movement = base && head ? head.median - base.median : null;
    const status = !base || !head ? "missing figure" : [...base.windows, ...head.windows].some((w) => w === null) ? "missing reach" :
      changedHere.size ? "different code ran" : [...base.windows, ...head.windows].some((w) => w?.unknown) ? "unattributed instructions" : "no different code observed";
    cases.push({ file, name: String(expect.case), depth: Number(expect.depth), base, head, baseSpan, movement, changedExtents: changedHere.size, status });
  }
  const code = changed.map((change) => ({ status: change.status, ...Object.fromEntries(sides.flatMap((side, i) => {
    const id = change[side];
    return id === undefined ? [] : [[side, { ...images[i].code[id], reached: reaches[i].get(id) ?? [] }]];
  })) }));
  return { cases, code };
}

/** @param {ReturnType<typeof report>} value */
export function summary(value) {
  if (value.unavailable) return value.unavailable;
  const changed = value.code ?? [], cases = value.cases ?? [];
  const statuses = ["changed", "added", "removed", "unmatched"].map((status) => `${changed.filter((entry) => entry.status === status).length} ${status}`).join(", ");
  const seen = cases.filter((row) => row.changedExtents > 0).length;
  const incomplete = cases.filter(({ base, head }) => !base || !head || [...base.windows, ...head.windows].some((w) => !w || w.unknown)).length;
  return `${statuses} extents in the probe ELFs. Different bytes were observed in ${seen} of ${cases.length} instruction rows; ${incomplete} rows have missing or unattributed evidence. The map does not waive a miss.`;
}

if (import.meta.main) {
  const [builds, joined, ...rest] = process.argv.slice(2);
  if (!builds || !joined || rest.length) throw new Error("usage: reach-report.mjs <build directory> <joined readings>");
  const result = report(builds, joined);
  console.error(summary(result));
  console.log(JSON.stringify(result, null, 2));
}
