// Reads a callgrind profile: the instructions it holds, and the calls its program makes into its
// allocator.

import { WARM } from "./figures.mjs";

const ALLOCATES = new Set(["malloc", "calloc", "realloc", "posix_memalign", "aligned_alloc", "memalign", "mallocx", "rallocx"]);
const FREES = new Set(["free", "sdallocx", "dallocx"]);

/** The instructions a profile holds: its `totals` line, which callgrind writes last. @param {string} profile */
export function instructions(profile) {
  const totals = /^totals: (\d+)$/m.exec(profile);
  if (!totals) throw new Error("a profile without a totals line");
  return Number(totals[1]);
}

/**
 * Calls into the allocator from outside it: allocations (malloc, calloc, realloc and the aligned
 * forms), frees, and each function's own count. A call jemalloc makes to itself is not one. The
 * profile is one written with `--compress-strings=no`, so every line names its function in full.
 * @param {string} profile @param {(caller: string) => boolean} [from] only calls from a matching function
 */
export function allocatorCalls(profile, from) {
  /** @type {Record<string, number>} */
  const calls = {};
  let object = "";
  let caller = "";
  /** @type {string | null} */
  let callee = null;
  for (const line of profile.split("\n")) {
    if (line.startsWith("ob=")) object = line.slice(3).trim();
    else if (line.startsWith("fn=")) caller = line.slice(3).trim();
    else if (line.startsWith("cfn=")) callee = line.slice(4).trim();
    else if (line.startsWith("calls=")) {
      if (callee === null) throw new Error(`a calls line without the function called: ${line}`);
      // A function callgrind saw call itself is named again with `'2`.
      const name = /** @type {string} */ (callee.split("'")[0]);
      // The allocator is the library's file, wherever the program was built.
      if (!/(^|\/)libjemalloc[^/]*$/.test(object) && (ALLOCATES.has(name) || FREES.has(name)) && (!from || from(caller))) {
        calls[name] = (calls[name] ?? 0) + Number(line.slice(6).trim().split(/\s+/)[0]);
      }
      callee = null;
    }
  }
  return { ...allocatorTotals(calls), calls };
}

/** @param {Record<string, number>} calls */
export function allocatorTotals(calls) {
  const total = (/** @type {Set<string>} */ names) => Object.entries(calls).reduce((sum, [name, count]) => sum + (names.has(name) ? count : 0), 0);
  return { allocations: total(ALLOCATES), frees: total(FREES) };
}

/** Evidence from one non-serving profile. Callgrind does not identify which object a call frees.
 * @param {string} profile */
export function watchProfile(profile) {
  const clock = (/** @type {string} */ fn) => /\bcorten::watch::Clock>?::(?:start|tick)\b/.test(fn);
  return { instructions: instructions(profile), free: allocatorCalls(profile).calls.free ?? 0, watch: allocatorCalls(profile, clock).calls.free ?? 0 };
}

/** The same sweep rule for a new reading and a saved receipt. A missing profile is not proof.
 * @param {{ warm?: unknown, counted?: unknown } | undefined} profiles @param {number} requests */
export function watchSweep(profiles, requests) {
  const whole = (/** @type {unknown} */ n) => Number.isSafeInteger(n) && Number(n) >= 0;
  const sum = (/** @type {unknown} */ samples) => {
    if (!Array.isArray(samples)) return null;
    const totals = { instructions: 0, free: 0, watch: 0, matches: 0, threads: samples.length };
    for (const sample of samples) {
      if (!sample || ![sample.instructions, sample.free, sample.watch].every(whole) || sample.watch > sample.free || sample.free > sample.instructions) return null;
      totals.instructions += sample.instructions;
      totals.free += sample.free;
      totals.watch += sample.watch;
      if (sample.watch > 0) totals.matches += 1;
    }
    return Object.values(totals).every(whole) ? totals : null;
  };
  const warm = sum(profiles?.warm);
  const counted = sum(profiles?.counted);
  if (!warm || !counted) return null;
  return { warm, counted, valid: warm.watch === WARM && counted.watch === requests && warm.matches === 1 && counted.matches === 1 };
}
