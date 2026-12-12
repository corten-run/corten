// Reads a callgrind profile: the instructions it holds, and the calls its program makes into its
// allocator.

import { WARM } from "./figures.mjs";

/** Each successful hook adds one call, possibly zero requested bytes, and positive usable space.
 * @param {number[]} cut */
function validCut(cut) {
  if (!Array.isArray(cut) || cut.length !== 6 || !cut.every(n => Number.isSafeInteger(n) && n >= 0)) return false;
  for (const i of [0, 3]) {
    const calls = cut[i], requested = cut[i + 1], usable = cut[i + 2];
    if (usable < requested || usable < calls || (!calls && usable)) return false;
  }
  return true;
}

/** Native u64s: calls/requested/usable for serving then other threads, invalid-hook flag. @param {Buffer} bytes */
export function requestedSnapshot(bytes) {
  if (bytes.length !== 56) return null;
  const words = Array.from(new BigUint64Array(Uint8Array.from(bytes).buffer), Number);
  const cut = words.slice(0, 6);
  return words[6] === 0 && validCut(cut) ? cut : null;
}

/** Optional evidence; never part of allocation receipt admission.
 * @param {any} row an admitted allocation receipt @param {boolean} all include non-serving threads */
export function requestedPerRequest(row, all) {
  if (!Number.isSafeInteger(row?.requests) || row.requests < 1) return "no verified allocation window";
  const cuts = row.requestedBytes;
  if (!Array.isArray(cuts) || cuts.length !== 4 || !cuts.every(validCut)) return "missing or invalid byte counters";
  let requested = 0, usable = 0;
  for (const i of all ? [0, 3] : [0]) {
    for (const k of [i, i + 1, i + 2]) {
      if (cuts[0][k] !== cuts[1][k] || cuts[2][k] !== cuts[3][k]) return "counters moved during a dump";
      if (cuts[2][k] < cuts[1][k]) return "counters went backwards";
    }
    const calls = cuts[2][i] - cuts[1][i];
    const expected = all ? (i === 0 ? row.serving?.allocations : row.others?.allocations) : row.allocations;
    if (calls !== expected) return "observer and profile call totals differ";
    if (calls % row.requests !== 0) return "calls not a whole multiple";
    const bytes = cuts[2][i + 1] - cuts[1][i + 1];
    const rounded = cuts[2][i + 2] - cuts[1][i + 2];
    if (!calls && (bytes || rounded)) return "bytes without an allocation";
    if (rounded < bytes || rounded < calls) return "invalid usable size";
    if (bytes % row.requests !== 0 || rounded % row.requests !== 0) return "bytes not a whole multiple";
    requested += bytes;
    usable += rounded;
  }
  if (!Number.isSafeInteger(usable)) return "byte total outside safe integer range";
  return { requested: requested / row.requests, usable: usable / row.requests };
}

const ALLOCATES = new Set(["malloc", "calloc", "realloc", "posix_memalign", "aligned_alloc", "memalign", "mallocx", "rallocx"]);
const FREES = new Set(["free", "sdallocx", "dallocx"]);

/** The instructions a profile holds: its `totals` line, which callgrind writes last. @param {string} profile */
export function instructions(profile) {
  const first = /^totals:/m.exec(profile);
  if (!first) throw new Error("a profile without a totals line");
  const totals = /^totals: (\d+)\r?\n(?:\r?\n)*(?![\s\S])/.exec(profile.slice(first.index));
  if (!totals) throw new Error("a profile must have one complete terminal totals line");
  const count = Number(totals[1]);
  if (!Number.isSafeInteger(count)) throw new Error("a profile's instruction total is outside the safe integer range");
  return count;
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

/** A window requiring whole per-request calls has no figure with a non-multiple in either map.
 * @param {Record<string, number>} serving @param {Record<string, number>} all @param {number} requests */
export function nonRequestCalls(serving, all, requests) {
  for (const [scope, calls] of /** @type {const} */ ([["serving thread", serving], ["all threads", all]])) {
    for (const [name, count] of Object.entries(calls)) {
      if (count % requests !== 0) return `not a count: ${scope} ${name}: ${count} calls in ${requests} requests; something in the window was not per request`;
    }
  }
  return null;
}

/** @param {unknown} calls @returns {calls is Record<string, number>} */
export function isAllocatorCalls(calls) {
  return calls !== null && typeof calls === "object" && !Array.isArray(calls) && Object.entries(calls).every(([name, count]) =>
    (ALLOCATES.has(name) || FREES.has(name)) && Number.isSafeInteger(count) && count >= 0);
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
  const thread = Number(/^thread: (\d+)$/m.exec(profile)?.[1]);
  return { thread, instructions: instructions(profile), free: allocatorCalls(profile).calls.free ?? 0, watch: allocatorCalls(profile, clock).calls.free ?? 0 };
}

/** The same sweep rule for a new reading and a saved receipt. A missing profile is not proof.
 * @param {{ warm?: unknown, counted?: unknown } | undefined} profiles @param {number} requests */
export function watchSweep(profiles, requests) {
  const whole = (/** @type {unknown} */ n) => Number.isSafeInteger(n) && Number(n) >= 0;
  const sum = (/** @type {unknown} */ samples) => {
    if (!Array.isArray(samples)) return null;
    const totals = { instructions: 0, free: 0, watch: 0, matches: 0, thread: 0, threads: samples.length };
    const seen = new Set();
    for (const sample of samples) {
      if (!sample || ![sample.thread, sample.instructions, sample.free, sample.watch].every(whole) || sample.thread < 2 || seen.has(sample.thread) || sample.watch > sample.free || sample.free > sample.instructions) return null;
      seen.add(sample.thread);
      totals.instructions += sample.instructions;
      totals.free += sample.free;
      totals.watch += sample.watch;
      if (sample.watch > 0) {
        totals.matches += 1;
        totals.thread = sample.thread;
      }
    }
    return Object.values(totals).every(whole) ? totals : null;
  };
  const warm = sum(profiles?.warm);
  const counted = sum(profiles?.counted);
  if (!warm || !counted) return null;
  return { warm, counted, valid: warm.watch === WARM && counted.watch === requests && warm.matches === 1 && counted.matches === 1 && warm.thread === counted.thread };
}
