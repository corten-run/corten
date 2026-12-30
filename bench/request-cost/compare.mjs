// What a change costs a request against its base: the kit's figures for two builds as one table,
// held to the rule a counted change passes by (CONTRIBUTING.md, Pull requests, item 2.1, Counted).
// The hosted job runs it (.github/workflows/request-cost.yml); nothing here is that job's, so it
// reads two builds counted on a host of one's own as well (README.md, The hosted job).
//
// Usage: node compare.mjs --readings [--allocator | --part kept|turnover]
//          the runs to take on each build, a line each: the file a run's output goes to, then
//          the kit's script and its options (all but the probe's binary, --cpu and --port)
//        node compare.mjs <base's directory> <head's directory> [--description <file>] [--base <name>] [--head <name>]
//          the table and the verdict, in Markdown; --collection <receipt> requires the mode
//          written by job.sh, which names one observation only for matching verified probes
//        node compare.mjs <diagnostic directory from job.sh diagnose> --allocator
//          only the matched observer-on diagnostic report; an unfinished collection or missing
//          figures fail this command; the separate collection does not replace the gate's readings
//
// A build's directory holds what the kit printed with `--json`, a file a run, named as
// `--readings` names it; `answers/`, as `count.mjs --answers` wrote it; `own-http1`, the build's
// capability record, when present; beside a run that was
// refused or did not end, `<file>.refused`, a line each time saying why; and `unbuilt`, what the
// build said, when the probe did not build: a build with that file, empty or not, has no figure
// and no answer, whatever else its directory holds. A figure is read only from a run's whole
// output, of the case, depth, requests, connections and addresses asked for (`figure`): anything
// else is no figure. A build that was built may hold `sha256`, its probe's SHA-256 as job.sh
// writes it, 64 lowercase hex digits and a line feed; anything else there is no checksum.
// For local results this file is the caller's evidence, not checked against a binary.
//
// One binary: when both builds were built and their `sha256` are one checksum, base and head
// are the same probe, byte for byte, so nothing is compared. With the optional read-job receipt,
// report the one observed set and fail if it is incomplete. Without the receipt, report what
// the existing A/A readings would have said without applying that verdict to the change.
// Without both checksums, or with two, the builds are compared as below.
//
// The rule: no case's instruction count rises by more than +0.5% of base's, by the medians
// the kit gives; no case's exact allocation total rises, with a paced window for turnover.
// No idle reading rises,
// by `idleRise` (figures.mjs): the median of head's three growths of allocator live bytes
// is not above base's by more than the larger of base's
// three span and four pages, over at least as many connections as the page has bytes. The figures a
// connection are rounded and decide nothing. A reading with no figure on either build, an idle
// reading `idleRise` cannot decide (its six runs not of one page size, or 5,000 connections
// being fewer than a page has bytes), or a case either build gave no answer to, cannot be
// counted, which sends the change to the measured way as a rise does. But for one: if the base
// build records the switch absent and refused every switch-on reading and answer, those rows
// are not compared where head gave a valid figure or answer. A missing head result still fails
// the rule. One refusal on its own never establishes that the build cannot run the switch.
//
// `--description` is the pull request's description, read for the way the change is decided: its
// one line that is `Request path: counted` or `Request path: measured` with nothing after it
// but spaces and then the carriage return of a line that ends in one and a line feed
// (`declared`); with no such line, or more than one, it declares nothing. Exit status
// 1 when the rule does not hold and the description does not say `measured`, and when the probe
// did not build against head: a change declared measured is reported and never failed on its
// figures, and one that declares nothing fails only when the rule does not hold. If a build on
// either side ends with status 124 or 137 (`STOPPED`), the job fails and reports that nothing
// was compared, without attributing a cause. An ordinary head build failure takes precedence.
// Exit status 0 for one binary. Exit status 2 for arguments that are not these.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { allocatorTotals, isAllocatorCalls, nonRequestCalls, watchSweep } from "./allocations.mjs";
import { COUNTED, FLOOR_WORD, TURNOVER_ALLOCATION_PACE, WARM, checkIdleSample, idleRise, median, sent } from "./figures.mjs";
import { REFUSAL, answerConnection, builtNativeOnly, builtWithoutOwnHttp1 } from "./own-http1.mjs";
import { normalizedReleaseAnswer, releaseMarkers, sourceExpected } from "./release-differences.mjs";
import { casesFor, OFFER_REPLIES, postReadBounds, recorded, SERVER_ALONE_REFUSAL } from "./requests.mjs";
import { FEED_CLOSE_SEQUENCE, POST_CLOSE_SEQUENCE, REFUSAL_CLOSE_SEQUENCE } from "./split-reads.mjs";
import { discardPlan, DISCARD_SEQUENCE, witnessedTask } from "./abandoned-upload.mjs";
import { closingDrainPlan } from "./closing-drain.mjs";
import { resetPlan } from "./body-reset.mjs";
import { RESET_OWN_SEQUENCE, resetOwnPlan } from "./reset-own.mjs";
import { witnessedQuiet } from "./fin-reply.mjs";

/** Idle readings taken on each build, and the counts of a case `count.mjs` takes in a run. */
export const RUNS = 3;
/** The cases also counted with their requests written 16 at a time (README.md, The cases). */
const DEEP = ["pipeline", "get", "unstaged", "text", "pipeline-own"];
/**
 * The idle readings: each of `idle.mjs`'s lines under Running it, of its 5,000 connections from
 * one address, and the same three with `App::own_http1` on.
 */
const IDLE = [
  { name: "request", what: "after one request", options: [], of: { case: "pipeline", requests: 1 } },
  { name: "browser", what: "after three of a browser's requests", options: ["--case", "get-browser", "--requests", "3"], of: { case: "get-browser", requests: 3 } },
  { name: "silent", what: "before any byte", options: ["--silent"], of: { case: "pipeline", requests: 0 } },
  { name: "request-own", what: "after one request, own_http1 on", options: ["--case", "pipeline-own"], of: { case: "pipeline-own", requests: 1 } },
  { name: "browser-own", what: "after three of a browser's requests, own_http1 on", options: ["--case", "get-browser-own", "--requests", "3"], of: { case: "get-browser-own", requests: 3 } },
  { name: "silent-own", what: "before any byte, own_http1 on", options: ["--silent", "--case", "pipeline-own"], of: { case: "pipeline-own", requests: 0 } },
];
const SIDES = /** @type {const} */ (["base", "head"]);
/** What job.sh leaves in `unbuilt` when timeout returns an ambiguous status. */
export const STOPPED = /^the build ended with status (124|137) after \d+ s \(limit \d+ s\)$/;

/** The same observer-on readings in both commands, with distinct diagnostic files. @param {boolean} diagnostic */
function idleReadings(diagnostic, native = false) {
  return Array.from({ length: RUNS }, (_, at) => IDLE.map(({ name, what, options, of }) => ({
    file: `${diagnostic ? "idle-allocator" : "idle"}-${name}-${at + 1}.json`, script: /** @type {const} */ ("idle.mjs"),
    options: ["--json", "--allocator", ...options],
    expect: { kind: "idle-allocator", ...of, connections: 5000, addresses: 1, connection: native ? "native" : "historical" },
    what, run: at + 1,
  }))).flat();
}

/**
 * A built build's probe's SHA-256, as job.sh writes it, or undefined: anything other than a
 * readable file of 64 lowercase hex digits and a line feed is no checksum.
 * @param {string} directory
 */
function checksum(directory) {
  const at = join(directory, "sha256");
  try {
    if (!statSync(at, { throwIfNoEntry: false })?.isFile()) return undefined;
    const text = readFileSync(at, "utf8");
    return /^[0-9a-f]{64}\n$/.test(text) ? text.slice(0, 64) : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The runs the rule reads, in the order to take them: kept instructions, the five at a depth
 * of 16, kept allocations, each idle reading `RUNS` times, every other turnover allocation in
 * turnover-plan order, then turnover instructions and the remaining turnover allocations. The
 * allocation runs moved into kept do not need answer captures; job.sh captures the turnover
 * answers just before the first turnover reading in the runner's plan. Each is one run of a kit's
 * script for one case, so a run the kit refuses costs that case's figure alone. `expect` is what
 * the run's JSON must say it is of.
 * With `allocator`, only the separate observer-on idle runs, with no request-count work.
 * With `part`, only the corresponding hosted collection; the comparison still uses all readings.
 * @param {{ allocator?: boolean, native?: boolean, part?: "kept" | "turnover" }} [options]
 * @returns {{ file: string, script: "count.mjs" | "idle.mjs", options: string[], expect: Record<string, string | number> }[]}
 */
export function readings({ allocator = false, native = false, part } = {}) {
  if (part !== undefined && (allocator || (part !== "kept" && part !== "turnover"))) {
    throw new Error("use kept or turnover for an ordinary reading plan");
  }
  const cases = casesFor(native);
  const connection = { connection: native ? "native" : "historical" };
  const idle = idleReadings(allocator, native).map(({ file, script, options, expect }) => ({ file, script, options, expect }));
  if (allocator) return idle;
  const names = Object.keys(cases);
  const kept = names.filter((name) => !cases[name]?.turnover);
  const turnover = names.filter((name) => cases[name]?.turnover);
  // Keep the two hosted readers near the same size: move the first, third, fifth, ... turnover
  // allocation in plan order. This is deterministic, leaves every turnover instruction together,
  // and keeps the full (no-part) plan's run set unchanged.
  const keptTurnoverAllocations = new Set(turnover.filter((_, index) => index % 2 === 0));
  /** @param {string} name @param {"instructions" | "allocations"} kind @param {number} [depth]
   * @returns {ReturnType<typeof readings>[number]} */
  const count = (name, kind, depth = 1) => ({
    file: `${kind === "allocations" ? "allocations" : depth === 1 ? "count" : `count-${depth}`}-${name}.json`,
    script: "count.mjs",
    options: ["--json", ...(kind === "allocations" ? ["--allocations"] : depth === 1 ? [] : ["--depth", String(depth)]), "--cases", name],
    expect: { kind, case: name, depth, requests: sent(COUNTED, depth), ...connection },
  });
  const keptRuns = [
    ...kept.map((name) => count(name, "instructions")),
    ...DEEP.map((name) => count(name, "instructions", 16)),
    ...kept.map((name) => count(name, "allocations")),
    ...idle,
    ...turnover.filter((name) => keptTurnoverAllocations.has(name)).map((name) => count(name, "allocations")),
  ];
  const turnoverRuns = [
    ...turnover.map((name) => count(name, "instructions")),
    ...turnover.filter((name) => !keptTurnoverAllocations.has(name)).map((name) => count(name, "allocations")),
  ];
  return part === "kept" ? keptRuns : part === "turnover" ? turnoverRuns : [...keptRuns, ...turnoverRuns];
}

/**
 * What a run printed with `--json`, when it is the whole of the run asked for: one JSON object,
 * every field of `expect` as given, whole numbers where the kit measures whole numbers, and for
 * instructions `RUNS` counts that are their windows' own and whose median is the one stated.
 * Null for anything else, so a figure is never read out of part of a run's output.
 * @param {string} text @param {Record<string, string | number>} expect
 * @param {(why: string) => void} [refused] the reason for an explicit refusal @returns {any}
 */
export function figure(text, expect, refused) {
  let found;
  try {
    found = JSON.parse(text);
  } catch {
    return null;
  }
  if (found === null || typeof found !== "object" || Object.hasOwn(found, "unsupported") || Object.entries(expect).some(([key, value]) => found[key] !== value)) return null;
  const whole = (/** @type {unknown} */ n) => Number.isSafeInteger(n) && /** @type {number} */ (n) >= 0;
  const scenario = casesFor(expect.connection === "native")[String(expect.case)];
  const turnover = scenario?.turnover;
  const fin = scenario?.quiet || scenario?.replyAfterFin;
  const validPort = (/** @type {number} */ port) => Number.isSafeInteger(port) && port >= 1 && port <= 65535;
  const witnessed = (/** @type {any} */ reading) => {
    const refusal = reading.refusalClose;
    const connections = WARM + found.requests;
    if (turnover === "reset") {
      const receipt = reading.resetReads;
      return refusal === undefined && receipt?.case === expect.case && validPort(receipt.port) &&
        receipt.sequence === RESET_OWN_SEQUENCE && receipt.requestBytes === scenario.request(receipt.port).length &&
        receipt.connections === connections;
    }
    if (!scenario?.bodyReset && reading.resetReads !== undefined) return false;
    if (scenario?.parkedFin) {
      return refusal?.case === expect.case && validPort(refusal.port) &&
        refusal.close === REFUSAL_CLOSE_SEQUENCE && refusal.end === scenario.request(refusal.port).length &&
        refusal.drained === connections;
    }
    if (refusal !== undefined) return false;
    if (scenario?.configuration === "idle-feed") {
      const feed = reading.feedClose;
      return feed?.case === expect.case && validPort(feed.port) &&
        feed.sequence === FEED_CLOSE_SEQUENCE && feed.requestBytes === scenario.request(feed.port).length &&
        feed.connections === connections && feed.released?.warm === WARM && feed.released?.counted === found.requests;
    }
    const receipt = scenario?.stalledOffer ? reading.offerReads : scenario?.bodyReset ? reading.resetReads : scenario?.closingDrain ? reading.drainReads : scenario?.discardUpload ? reading.discardReads
      : fin ? reading.finReply : scenario?.afterPost ? reading.postReads : null;
    if (!scenario?.afterPost && !fin && !scenario?.discardUpload && !scenario?.closingDrain && !scenario?.bodyReset && !scenario?.stalledOffer) return true;
    if (receipt?.case !== expect.case || !validPort(receipt.port)) return false;
    if (scenario.discardUpload) {
      const { head, first, tail } = discardPlan(receipt.port);
      if (receipt.head !== head || receipt.first !== first || receipt.tail !== tail || receipt.connections !== connections) return false;
      if (expect.kind === "allocations") return receipt.sequence === undefined && receipt.warm === undefined && receipt.counted === undefined;
      return receipt.sequence === DISCARD_SEQUENCE && witnessedTask(receipt.warm, WARM) &&
        witnessedTask(receipt.counted, found.requests) && reading.serving === receipt.counted.serving &&
        reading.instructions === receipt.counted.instructions;
    }
    if (scenario.closingDrain) {
      const { head, tail } = closingDrainPlan(receipt.port);
      return receipt.head === head && receipt.tail === tail && receipt.connections === WARM + found.requests;
    }
    if (scenario.bodyReset) {
      const { head, first, sequence } = resetPlan(receipt.port);
      return receipt.sequence === sequence && receipt.head === head && receipt.first === first && receipt.connections === WARM + found.requests;
    }
    const request = scenario.request(receipt.port);
    if (scenario.stalledOffer) return receipt.requestBytes === request.length && receipt.replies === OFFER_REPLIES &&
      receipt.connections === WARM + found.requests && receipt.offers?.warm === WARM && receipt.offers?.counted === found.requests;
    if (fin) return receipt.requestBytes === request.length && receipt.connections === WARM + found.requests &&
      witnessedQuiet(receipt.bound?.warm, WARM, Boolean(scenario.quiet)) &&
      witnessedQuiet(receipt.bound?.counted, found.requests, Boolean(scenario.quiet));
    const { head, bodyEnd, end } = postReadBounds(request);
    if (scenario.own ? receipt.close !== POST_CLOSE_SEQUENCE || receipt.drained !== connections
      : Object.hasOwn(receipt, "close") || Object.hasOwn(receipt, "drained")) return false;
    return receipt.head === head && receipt.end === end && Array.isArray(receipt.starts) &&
      receipt.starts.length === connections && receipt.starts.every((/** @type {unknown} */ offset) => whole(offset) && Number(offset) < bodyEnd - head);
  };
  const swept = (/** @type {any} */ reading) => {
    const proof = watchSweep(reading.watchProfiles, found.requests);
    return proof?.valid && reading.watchFrees?.warm === proof.warm.watch && reading.watchFrees?.counted === proof.counted.watch ? proof.counted : null;
  };
  if (expect.kind === "allocations") {
    const wholeCalls = turnover || expect.case.startsWith("static-");
    const sound = ["allocations", "frees"].every((kind) => whole(found[kind]) && (!wholeCalls || (
      whole(found.serving?.[kind]) && whole(found.others?.[kind]) && found[kind] === found.serving[kind] + found.others[kind]
    )));
    if (!sound || found.allocations < found.requests || !witnessed(found)) return null;
    if (wholeCalls) {
      const serving = found.serving?.calls;
      if (!isAllocatorCalls(found.calls) || !isAllocatorCalls(serving)) return null;
      const total = allocatorTotals(found.calls);
      const servingTotal = allocatorTotals(serving);
      if (total.allocations !== found.allocations || total.frees !== found.frees ||
          servingTotal.allocations !== found.serving.allocations || servingTotal.frees !== found.serving.frees ||
          Object.entries(serving).some(([name, count]) => count > (found.calls[name] ?? 0))) return null;
      if (turnover) {
        if (found.pace?.batch !== TURNOVER_ALLOCATION_PACE.batch || found.pace?.pauseMs !== TURNOVER_ALLOCATION_PACE.pauseMs) return null;
        const sweep = swept(found);
        if (!sweep || (found.calls.free ?? 0) - (serving.free ?? 0) !== sweep.free) return null;
      }
      const why = nonRequestCalls(serving, found.calls, found.requests);
      if (why) {
        refused?.(why);
        return null;
      }
    }
    return found;
  }
  // An idle run's growth is its after less its before, stated as `grown` too, with the page size
  // it was read in: a run printed before they were has no figure, its growth not guessed from its
  // rounded `bytes`.
  if (expect.kind === "idle" || expect.kind === "idle-allocator") {
    // Resident memory is whole pages, so each reading of it is too, not only their difference.
    const paged = Number.isSafeInteger(found.page) && found.page > 0 && found.before % found.page === 0 && found.after % found.page === 0;
    const sound = Number.isSafeInteger(found.bytes) && whole(found.before) && whole(found.after) && found.grown === found.after - found.before && paged;
    if (!sound || found.bytes !== Math.round(found.grown / found.connections)) return null;
    if (expect.kind === "idle") {
      // Early observer-on receipts used "idle" too. They must never count as observer-off.
      return Object.hasOwn(found, "allocator") || Object.hasOwn(found, "sweepNanos") ? null : found;
    }
    const growth = found.allocator;
    const times = found.sweepNanos;
    return [growth?.live, growth?.threadNet, growth?.active].every(Number.isSafeInteger) &&
      Array.isArray(times) && times.length === 2 && times.every(whole) ? found : null;
  }
  const { counts, windows } = found;
  if (!Array.isArray(counts) || !Array.isArray(windows) || counts.length !== RUNS || windows.length !== RUNS || found.median !== median(counts)) return null;
  const sound = windows.every((window, at) => {
    if (!window || !whole(window.instructions) || window.instructions < found.requests || counts[at] !== Math.round(window.instructions / found.requests) || !Number.isFinite(window.seconds) || window.seconds < 0 || !whole(window.others) || !whole(window.threads)) return false;
    if (!witnessed(window)) return false;
    if (!turnover) return true;
    const sweep = swept(window);
    return whole(window.serving) && window.serving >= found.requests && (scenario?.discardUpload || window.instructions === window.serving + window.others) &&
      sweep !== null && sweep.instructions === window.others && sweep.threads === window.threads;
  });
  return sound ? found : null;
}

/**
 * The way a description says its change is decided, and the numbers of its declaration lines. A
 * declaration line is a line of the description's text, as written, that is
 * `Request path: counted` or `Request path: measured` from its first character with nothing
 * after it but spaces, and then the one carriage return of a line that ends in a carriage
 * return and a line feed, wherever it stands: no Markdown is read, so a line in an example, a
 * quote or a comment is one as well. The description declares a way only when it has exactly
 * one: with none, or more than one whether or not they agree, `way` is null.
 * @param {string} description @returns {{ way: "counted" | "measured" | null, lines: number[] }}
 */
export function declared(description) {
  const found = description.split("\n").flatMap((line, at) => {
    const way = /^Request path: (counted|measured) *\r?$/.exec(line)?.[1];
    return way ? [{ way: /** @type {"counted" | "measured"} */ (way), line: at + 1 }] : [];
  });
  return { way: found.length === 1 ? /** @type {typeof found[number]} */ (found[0]).way : null, lines: found.map(({ line }) => line) };
}

/** Whether a case's instructions rose by more than the budget, 0.5% of base's. @param {number} base @param {number} head */
export const over = (base, head) => (head - base) * 200 > base;

/** A file's lines that say something, each cut to what a table can hold. @param {string} at */
const lines = (at) => (existsSync(at) ? readFileSync(at, "utf8").split("\n").map((line) => line.trim().replace(/^Error: /, "").slice(0, 300)).filter(Boolean) : []);

/**
 * What the probe said when it could not run a case because the counted Corten lacks its
 * configuration, when a run's whole output is the JSON of the run asked for saying so: null for
 * anything else.
 * @param {string} text @param {Record<string, string | number>} expect @returns {string | null}
 */
export function unsupported(text, expect) {
  let found;
  try {
    found = JSON.parse(text);
  } catch {
    return null;
  }
  const scenario = casesFor(expect.connection === "native")[expect.case];
  const expected = scenario?.own === true ? REFUSAL : scenario?.configuration === "server-alone" ? SERVER_ALONE_REFUSAL : null;
  if (found === null || typeof found !== "object" || expected === null) return null;
  const keys = [...Object.keys(expect), "unsupported"];
  if (Object.keys(found).length !== keys.length || keys.some((key) => !Object.hasOwn(found, key))) return null;
  if (Object.entries(expect).some(([key, value]) => found[key] !== value)) return null;
  return found.unsupported === expected ? expected : null;
}

/**
 * What a run left in a build's directory: its figure, or why there is none, and why each attempt
 * that gave none did not; `unsupported`, what the probe said, when it could not run the case.
 * @param {string} directory @param {ReturnType<typeof readings>[number]} reading
 * @param {string} [digest] the diagnostic completion record's digest, or "-" for no receipt
 * @returns {{ figure: any, why: string, refused: string[], unsupported?: string }}
 */
function taken(directory, { file, expect }, digest) {
  const at = join(directory, file);
  const refused = lines(`${at}.refused`);
  if (!existsSync(at)) return { figure: null, why: refused.at(-1) ?? "the run left no output", refused };
  let text;
  if (expect.kind === "idle-allocator") {
    let bytes;
    try {
      bytes = readFileSync(at);
    } catch {
      return { figure: null, why: "the receipt could not be read", refused };
    }
    if (digest !== undefined && createHash("sha256").update(bytes).digest("hex") !== digest) {
      return { figure: null, why: "the receipt does not match the collection completion record", refused };
    }
    text = bytes.toString("utf8");
  } else {
    text = readFileSync(at, "utf8");
  }
  let invalid;
  const found = figure(text, expect, (why) => { invalid = why; });
  if (invalid) return { figure: null, why: invalid, refused: [...refused, invalid] };
  const without = found === null ? unsupported(text, expect) : null;
  if (without !== null) return { figure: null, why: without, refused, unsupported: without };
  const why = expect.kind === "idle-allocator" && digest !== undefined ? "the run did not give a whole observer-on reading with all allocator counters and sweep times"
    : expect.kind === "idle-allocator" && unpaged(text) ? "the run gives no page size or growth, as idle.mjs printed before them, and its growth is not guessed from its figure"
    : "the run's output is not the whole of the run asked for";
  return { figure: found, why: found === null ? why : "", refused };
}

/**
 * A case's capture: the bytes the case must get (empty for a silent close), or the probe's
 * exact refusal and no capture at all. A directory with both files has contradictory evidence.
 * @param {string} directory @param {string} name @param {import('./requests.mjs').Case | undefined} scenario @param {boolean} native
 * @returns {{ bytes: Buffer, why: string | null, unsupported?: string }}
 */
function captured(directory, name, scenario, native) {
  const file = join(directory, "answers", `${name}.http`);
  const refusal = join(directory, "answers", `${name}.unsupported`);
  const present = existsSync(file);
  const bytes = present ? readFileSync(file) : Buffer.alloc(0);
  const expected = scenario?.own === true ? REFUSAL : scenario?.configuration === "server-alone" ? SERVER_ALONE_REFUSAL : null;
  if (expected !== null && existsSync(refusal)) {
    if (present) return { bytes, why: "both a capture and a refusal" };
    if (readFileSync(refusal, "utf8") === `${expected}\n`) return { bytes, why: expected, unsupported: expected };
    return { bytes, why: "the refusal is not the probe's own line" };
  }
  try {
    if (!present || (bytes.length === 0 && scenario?.turnover !== "no-answer")) return { bytes, why: "no capture" };
    const { why } = recorded(name, bytes, scenario);
    if (why !== null) return { bytes, why };
    const binding = `${file}.connection`;
    if (!existsSync(binding) || readFileSync(binding, "utf8") !== answerConnection(native, bytes)) {
      return { bytes, why: `capture is not bound to the ${native ? "native" : "historical"} collection mode; recapture the answer` };
    }
    return { bytes, why: null };
  } catch (error) {
    return { bytes, why: /** @type {Error} */ (error).message };
  }
}

/** Whether a run's output is an idle run's JSON without a page size or a growth. @param {string} text */
function unpaged(text) {
  try {
    const found = JSON.parse(text);
    return found !== null && typeof found === "object" && ["idle", "idle-allocator"].includes(found.kind) && (!("page" in found) || !("grown" in found));
  } catch {
    return false;
  }
}

const whole = (/** @type {number} */ n) => n.toLocaleString("en-US");
const signed = (/** @type {number} */ n) => (n > 0 ? "+" : "") + whole(n);
const percent = (/** @type {number} */ base, /** @type {number} */ head, digits = 2) => {
  if (base === 0) return "";
  const text = (((head - base) / base) * 100).toFixed(digits);
  return `${head > base ? "+" : ""}${Number(text) === 0 ? text.replace("-", "") : text}%`;
};
/** Text as inline code, whatever it holds. @param {string} text */
const code = (text) => `\`${text.replaceAll("`", "'").replaceAll("|", "/")}\``;
const short = (/** @type {string} */ name) => (/^[0-9a-f]{40}$/.test(name) ? name.slice(0, 9) : name);
const table = (/** @type {string[]} */ head, /** @type {string[][]} */ rows) =>
  [`| ${head.join(" | ")} |`, `| ${head.map((_, column) => (column === 0 || column >= head.length - 3 ? "---" : "---:")).join(" | ")} |`, ...rows.map((row) => `| ${row.join(" | ")} |`)].join("\n");

/**
 * Report one finished collection of observer-on runs, without reading the gate's runs.
 * @param {string} directory
 */
export function allocatorReport(directory) {
  /** @type {string[]} */
  let record = [];
  try {
    record = readFileSync(join(directory, "complete"), "utf8").split("\n");
  } catch { /* missing or unreadable completion record */ }
  const [base, head, connection] = record;
  const explicit = connection === "historical" || connection === "native";
  const entries = record.slice(explicit ? 3 : 2);
  const plan = idleReadings(true, connection === "native");
  const slots = (/** @type {typeof plan} */ runs) => {
    if (![base, head].every((commit) => /^[0-9a-f]{40}$/.test(commit)) ||
        entries.length !== runs.length * SIDES.length + 1 || entries.at(-1) !== "") return null;
    const digests = runs.map(({ file }, run) => SIDES.map((side, at) => {
      const prefix = `${side} ${file} `;
      const entry = entries[run * SIDES.length + at];
      return entry.startsWith(prefix) ? entry.slice(prefix.length) : "";
    }));
    return digests.flat().every((digest) => /^(?:[0-9a-f]{64}|-)$/.test(digest)) ? digests : null;
  };
  const digests = explicit ? slots(plan) : null;
  if (!digests) {
    const earlier = plan.filter(({ expect }) => !casesFor(false)[expect.case]?.own);
    if (slots(earlier)) {
      return { markdown: `**Diagnostic plan mismatch.** The record lists the earlier switch-off plan (${entries.length - 1} receipt slots); this kit expects ${plan.length * SIDES.length}. Read it with the originating kit.\n`, status: 1 };
    }
    return { markdown: "**Incomplete diagnostic match.** No valid completion record from job.sh diagnose.\n", status: 1 };
  }
  const rows = [];
  const refused = [];
  let missing = false;
  for (const [runIndex, reading] of plan.entries()) {
    const pair = SIDES.map((side, at) => {
      const { figure: run, why, refused: attempts } = taken(join(directory, side), reading, digests[runIndex][at]);
      for (const attempt of attempts) refused.push(`- ${code(reading.file)} on ${side}: ${code(attempt)}`);
      if (!run) {
        missing = true;
        if (attempts.at(-1) !== why) refused.push(`- ${code(reading.file)} on ${side}: ${code(why)}`);
      }
      const growth = run?.allocator;
      rows.push([side, reading.what, String(reading.run), ...(run ? [run.page, run.grown, growth.live, growth.threadNet, growth.active].map(whole)
        : ["unavailable", "unavailable", "unavailable", "unavailable", "unavailable"])]);
      return run;
    });
    if (pair[0] && pair[1] && pair[0].page !== pair[1].page) {
      missing = true;
      refused.push(`- ${code(reading.file)}: base and head have different page sizes`);
    }
  }
  const markdown = [
    `## Idle allocator diagnostics: ${code(short(head))} and ${code(short(base))}`,
    missing ? "**Incomplete diagnostic match.**" : "**Every diagnostic pair is present.**",
    "Observer on. Each run used 5,000 connections from one address. The gate uses its own runs, not this diagnostic collection.",
    table(["Build", "Reading", "Run", "Page size", "Resident", "Jemalloc live", "Serving-thread net", "Jemalloc active"], rows),
    ...(refused.length ? ["### Diagnostic refusals", refused.join("\n")] : []),
  ].join("\n\n");
  return { markdown: `${markdown}\n`, status: missing ? 1 : 0 };
}

/**
 * The table and the verdict for two builds' directories (or one observed set from identical probes).
 * @param {string} base @param {string} head
 * @param {{ description?: string, names?: { base: string, head: string }, sourceCommits?: { base: string, head: string }, collection?: string, native?: boolean }} [given]
 *   Display names are distinct from the source commits used to select the exact answer.
 * @returns {{ markdown: string, status: 0 | 1, holds: boolean }}
 */
export function compare(base, head, { description = "", names = { base: "base", head: "head" }, sourceCommits, collection, native: askedNative = false } = {}) {
  const at = { base, head };
  const native = askedNative || SIDES.some((side) => builtNativeOnly(join(at[side], "own-http1")));
  if (native && SIDES.some((side) => builtWithoutOwnHttp1(join(at[side], "own-http1")))) {
    throw new Error("both probes must support the native connection for a native-only comparison");
  }
  const cases = casesFor(native);
  const runs = readings({ native });
  const namesOfCases = Object.keys(cases);
  const plan = Object.fromEntries(runs.map((reading) => [reading.file, reading]));
  /**
   * What a build that failed said last. The file being there is the failure, empty or not: such a
   * build has no figure and no answer, whatever else its directory holds, which is said of it once.
   */
  const failed = (/** @type {string} */ directory) => (existsSync(join(directory, "unbuilt")) ? (lines(join(directory, "unbuilt")).at(-1) ?? "the build left no word of why") : undefined);
  const unbuilt = { base: failed(base), head: failed(head) };
  const sums = { base: unbuilt.base === undefined ? checksum(base) : undefined, head: unbuilt.head === undefined ? checksum(head) : undefined };
  const oneBinary = sums.base === sums.head ? sums.base : undefined;
  const single = collection !== undefined && oneBinary !== undefined;
  if (collection !== undefined) {
    let expected = `pair ${sums.base ?? "unbuilt"} ${sums.head ?? "unbuilt"}\n`;
    if (single) {
      const capability = (/** @type {string} */ dir) => {
        const file = join(dir, "own-http1");
        return existsSync(file) ? readFileSync(file, "utf8") : null;
      };
      const recorded = capability(head);
      if ((recorded !== "with\n" && recorded !== "without\n" && recorded !== "native\n") || capability(base) !== recorded) {
        throw new Error("collection receipt requires matching valid HTTP/1 capability records");
      }
      expected = `single ${oneBinary} ${recorded}`;
    }
    if (collection !== expected || SIDES.some((side) => unbuilt[side] === undefined && sums[side] === undefined)) {
      throw new Error("collection receipt does not match the builds");
    }
  }
  const observed = single ? /** @type {const} */ (["head"]) : SIDES;
  /** What keeps the rule from holding, each a clause of the verdict. @type {string[]} */
  const against = SIDES.filter((side) => unbuilt[side] !== undefined).map((side) => `the probe did not build against ${side} (${code(/** @type {string} */ (unbuilt[side]))})`);
  const evidence = (/** @type {"base" | "head"} */ side) => {
    const built = unbuilt[side] === undefined;
    const figures = new Map(runs.map((reading) => [reading.file, built ? taken(at[side], reading) : { figure: null, why: "", refused: [], unsupported: undefined }]));
    const before = built && sourceCommits !== undefined ? sourceExpected(namesOfCases, sourceCommits[side], native) : new Map();
    const answers = new Map(namesOfCases.map((name) => {
      const expected = before.get(name) ?? cases[name];
      return [name, built ? captured(at[side], name, expected, native) : { bytes: Buffer.alloc(0), why: "no capture", unsupported: undefined }];
    }));
    const recorded = built && builtWithoutOwnHttp1(join(at[side], "own-http1"));
    const refused = (/** @type {boolean} */ turnover) => {
      const needs = (/** @type {string | number} */ name) => cases[name]?.own === true && Boolean(cases[name]?.turnover) === turnover;
      return runs.every(({ file, expect }) => !needs(expect.case) || figures.get(file)?.unsupported === REFUSAL) &&
        namesOfCases.every((name) => !needs(name) || answers.get(name)?.unsupported === REFUSAL);
    };
    const withoutKept = recorded && refused(false);
    const withoutTurnover = withoutKept && refused(true);
    if (recorded && !withoutTurnover) against.push(`${side}'s build records own_http1 absent but did not refuse every ${withoutKept ? "turnover " : ""}switch-on reading and answer`);
    return { figures, answers, withoutKept, withoutTurnover };
  };
  const builds = { base: single ? null : evidence("base"), head: evidence("head") };
  /** @type {string[]} */
  const refusals = [];
  /** Says what the builds that were built lack: `whys` is why, for each build that lacks it. @param {string} what @param {{ base?: string, head?: string }} whys */
  const lacks = (what, whys) => {
    const none = observed.filter((side) => whys[side] !== undefined && unbuilt[side] === undefined);
    if (none.length > 0) against.push(`${what} on ${none.join(" and ")} (${code(/** @type {string} */ (whys[/** @type {"base" | "head"} */ (none[0])]))})`);
  };
  // A missing capability excuses base's evidence, never head's. Decide whether to waive the
  // comparison only after the whole row's head evidence has been checked.
  const baseCannotRun = (/** @type {string | number} */ name) => (cases[name]?.own === true &&
    (cases[name]?.turnover ? builds.base?.withoutTurnover : builds.base?.withoutKept)) ||
    (cases[name]?.configuration === "server-alone" && [...runs.filter(({ expect }) => expect.case === name)].every(({ file }) => builds.base?.figures.get(file)?.unsupported === SERVER_ALONE_REFUSAL) &&
      builds.base?.answers.get(name)?.unsupported === SERVER_ALONE_REFUSAL);
  const uncompared = new Set();
  let missingHead = false;
  const waiveComparison = (/** @type {string} */ name, /** @type {boolean} */ headValid) => {
    if (!baseCannotRun(name)) return false;
    if (headValid) uncompared.add(name);
    else missingHead = true;
    return headValid;
  };
  /** Both builds' figures of a run. @param {string} file @param {string} what @returns {[any, any]} */
  const figuresFor = (file, what) => {
    const reading = /** @type {ReturnType<typeof readings>[number]} */ (plan[file]);
    const name = String(reading.expect.case);
    const found = { base: /** @type {ReturnType<typeof taken>} */ (builds.base?.figures.get(file)), head: /** @type {ReturnType<typeof taken>} */ (builds.head.figures.get(file)) };
    for (const side of observed) for (const reason of found[side].refused) refusals.push(`- ${code(file)} on ${side}: ${code(reason)}${found[side].figure === null ? "" : " (taken again, and counted)"}`);
    const none = observed.filter((side) => found[side].figure === null && (side !== "base" || !baseCannotRun(name)));
    lacks(`${what} has no figure`, Object.fromEntries(none.map((side) => [side, found[side].why])));
    return [found.base?.figure ?? null, found.head.figure];
  };

  const perConnection = (/** @type {string} */ name) => cases[name]?.afterPost || cases[name]?.stalledOffer;
  const labelFor = (/** @type {string} */ name) => perConnection(name) ? `${code(name)} (per connection)` : code(name);
  const instructions = [...namesOfCases.map((name) => ({ name, file: `count-${name}.json`, label: labelFor(name) })), ...DEEP.map((name) => ({ name, file: `count-16-${name}.json`, label: `${code(name)}, 16 at a time` }))].map(({ name, file, label }) => {
    const [b, h] = figuresFor(file, `${label}'s instructions`);
    const waived = waiveComparison(name, h !== null);
    // The counts, the longest window, and the most that threads other than the serving one ran in a window.
    const runs = (/** @type {any} */ side) => {
      if (!side) return "none";
      const seconds = Math.max(...side.windows.map((/** @type {any} */ window) => window.seconds)).toFixed(1);
      const most = side.windows.reduce((/** @type {any} */ most, /** @type {any} */ window) => (window.others > most.others ? window : most));
      const parts = cases[name]?.turnover ? `; serving + others per window; warm/count watch frees: ${side.windows.map((/** @type {any} */ w) => `${w.serving} + ${w.others}; ${w.watchFrees.warm}/${w.watchFrees.counted}`).join(", ")}` : "";
      const scope = cases[name]?.discardUpload ? "task only; thread totals for context; " : "";
      return `${side.counts.join(" ")} (${scope}${seconds} s; others ${most.others} in ${most.threads}${parts})`;
    };
    if (single) return [label, h ? whole(h.median) : "none", runs(h)];
    if (!b || !h) return [label, b ? whole(b.median) : "none", h ? whole(h.median) : "none", "", "", runs(b), runs(h), waived ? "not compared" : "no figure"];
    if (cases[name]?.bodyReset || cases[name]?.turnover === "reset") {
      const wide = SIDES.flatMap((side) => {
        const counts = (side === "base" ? b : h).counts;
        const span = Math.max(...counts) - Math.min(...counts);
        return over(b.median, b.median + span) ? [`${side}'s span ${whole(span)}`] : [];
      });
      if (wide.length) {
        against.push(`${label} is inconclusive: ${wide.join(" and ")} ${wide.length === 1 ? "exceeds" : "exceed"} the budget of ${whole(Math.floor(b.median / 200))} (+0.5%)`);
        return [label, whole(b.median), whole(h.median), "", "", runs(b), runs(h), "inconclusive: within-build spread"];
      }
    }
    const high = over(b.median, h.median);
    // The budget in instructions is the most a case may rise by: 0.5% of base's, rounded down.
    if (high) against.push(`${label} runs ${whole(h.median - b.median)} more instructions ${perConnection(name) ? "per connection" : "a request"} than base's ${whole(b.median)}, over the budget of ${whole(Math.floor(b.median / 200))} (+0.5%)`);
    return [label, whole(b.median), whole(h.median), signed(h.median - b.median), percent(b.median, h.median, 3), runs(b), runs(h), high ? "over the budget" : ""];
  });

  const allocations = namesOfCases.map((name) => {
    const [b, h] = figuresFor(`allocations-${name}.json`, `${code(name)}'s allocations`);
    const waived = waiveComparison(name, h !== null);
    const turnover = cases[name]?.turnover;
    const each = (/** @type {any} */ side) => !side ? "none" : (side.allocations / side.requests).toFixed(2);
    const calls = (/** @type {any} */ side) => {
      if (!side) return "none";
      const parts = turnover ? ` (allocations/frees: serving ${whole(side.serving.allocations)}/${whole(side.serving.frees)}, others ${whole(side.others.allocations)}/${whole(side.others.frees)}; warm/count watch frees ${side.watchFrees.warm}/${side.watchFrees.counted})` : "";
      return `${whole(side.allocations)} and ${whole(side.frees)} frees${parts}`;
    };
    if (single) return [labelFor(name), each(h), calls(h)];
    if (!b || !h) return [labelFor(name), each(b), each(h), "", "", calls(b), calls(h), waived ? "not compared" : "no figure"];
    const before = b.allocations;
    const after = h.allocations;
    const more = after - before;
    const difference = `in ${whole(h.requests)}`;
    if (more > 0) against.push(`${code(name)} makes ${whole(more)} more allocations ${difference} ${perConnection(name) ? "connections" : "requests"} (${whole(before)} to ${whole(after)})`);
    return [labelFor(name), each(b), each(h), `${signed(more)} ${difference}`, percent(before, after), calls(b), calls(h), more > 0 ? "rose" : ""];
  });

  // An idle reading is decided by its growths in bytes, not by the figures a connection, which
  // are rounded: `idleRise` is the rule, and a reading it cannot decide is not counted.
  const connections = /** @type {number} */ (/** @type {ReturnType<typeof readings>[number]} */ (plan["idle-request-1.json"]).expect.connections);
  /** Each idle run's record, as `idle.mjs` prints it on a host, with what decides: its before, after, growth and page size. */
  const records = /** @type {string[]} */ ([]);
  const mixedPages = (/** @type {number[]} */ pages) => `its runs read pages of ${pages.map(whole).join(" and ")} bytes, and the rule compares runs of one page size`;
  const idle = IDLE.map(({ name, what, of }) => {
    const runs = Array.from({ length: RUNS }, (_, at) => figuresFor(`idle-${name}-${at + 1}.json`, `idle memory ${what}, run ${at + 1},`));
    const reading = (/** @type {"base" | "head"} */ side, /** @type {0 | 1} */ column) => {
      const found = runs.map((run) => run[column]);
      for (const [at, run] of found.entries()) {
        if (run === null) continue;
        const did = run.requests === 0 ? `sent nothing to the probe for ${run.case}` : `answered ${run.requests} ${run.case}`;
        records.push(`${side}, ${what}, run ${at + 1}: ${run.allocator.live} live bytes; resident ${run.bytes} bytes a connection (${run.connections} that ${did}, from ${run.addresses} address; ${run.before} before, ${run.after} after, ${run.grown} grown, in ${run.page}-byte pages)`);
      }
      const shown = found.map((run) => (run === null ? "none" : `${whole(run.allocator.live)} (${whole(run.grown)})`)).join(" ");
      // A median of fewer than three is not the rule's. Each figure is already of the case,
      // connections and addresses asked for, with a whole observer-on reading.
      if (found.some((run) => run === null)) return { shown, sample: null };
      const growths = found.map((run) => /** @type {number} */ (run.allocator.live));
      const pages = [...new Set(found.map((run) => /** @type {number} */ (run.page)))];
      const page = /** @type {number} */ (pages[0]);
      let why = pages.length !== 1 ? mixedPages(pages) : null;
      if (why === null) {
        try {
          checkIdleSample(side, growths, page, connections);
        } catch (error) {
          why = /** @type {Error} */ (error).message;
        }
      }
      return { shown, sample: { growths, pages, page, middle: median(growths), why } };
    };
    const b = single ? null : reading("base", 0);
    const h = reading("head", 1);
    const show = (/** @type {number | undefined} */ n) => n === undefined ? "none" : whole(n);
    if (b === null) {
      if (h.sample?.why) against.push(`idle memory ${what} is not decided (${code(h.sample.why)})`);
      return [what, show(h.sample?.middle), h.shown, h.sample?.why ? "not decided" : ""];
    }
    const waived = waiveComparison(of.case, h.sample?.why === null);
    const start = [what, show(b.sample?.middle), show(h.sample?.middle)];
    if (waived) return [...start, "", "", "", b.shown, h.shown, "not compared"];
    if (!h.sample || (!b.sample && !baseCannotRun(of.case))) return [...start, "", "", "", b.shown, h.shown, "no figure"];
    const pages = [...new Set([...(b.sample?.pages ?? []), ...h.sample.pages])];
    const why = pages.length !== 1 ? mixedPages(pages) : b.sample?.why ?? h.sample.why;
    const difference = b.sample ? [signed(h.sample.middle - b.sample.middle), percent(b.sample.middle, h.sample.middle)] : ["", ""];
    if (why !== null) {
      against.push(`idle memory ${what} is not decided (${code(why)})`);
      return [...start, ...difference, "", b.shown, h.shown, "not decided"];
    }
    // The only way for a row with sound head evidence and no base sample to reach here is
    // ruled out above: it was either waived or had no figure.
    const bases = /** @type {NonNullable<typeof b.sample>} */ (b.sample);
    const { page, middle: high } = h.sample;
    const { rise, allowed, rose } = idleRise({ base: bases.growths, head: h.sample.growths, page, connections });
    if (rose) against.push(`idle memory ${what} rises: the median of head's growths, ${whole(high)} bytes over ${whole(connections)} connections, is above base's ${whole(bases.middle)} by ${whole(rise)}, more than the ${whole(allowed)} allowed (the larger of base's span and ${FLOOR_WORD} ${whole(page)}-byte pages)`);
    return [...start, ...difference, whole(allowed), b.shown, h.shown, rose ? "rose" : ""];
  });

  /** @type {Record<string, ReturnType<typeof releaseMarkers>> | undefined} */
  let markers;
  /**
   * Whether two answers differ in the build's own markers alone: every page names its runtime by a
   * hash, and its shell key covers that, so two builds' pages are never the same bytes. Anything
   * that cannot be read that way stays a difference.
   * @param {string} name @param {Buffer} base @param {Buffer} head
   */
  const onlyMarkers = (name, base, head) => {
    try {
      markers ??= { base: releaseMarkers(builds.base?.answers.get("page")?.bytes), head: releaseMarkers(builds.head.answers.get("page")?.bytes) };
      // Pages carry no import map any more, and one is no marker: with it, they are compared as sent.
      return markers.base.hash === null && markers.head.hash === null &&
        normalizedReleaseAnswer(name, base, markers.base).equals(normalizedReleaseAnswer(name, head, markers.head));
    } catch {
      return false;
    }
  };
  const answers = namesOfCases.map((name) => {
    const found = { base: /** @type {ReturnType<typeof captured>} */ (builds.base?.answers.get(name)), head: /** @type {ReturnType<typeof captured>} */ (builds.head.answers.get(name)) };
    const none = observed.filter((side) => found[side].why !== null && (side !== "base" || !baseCannotRun(name)));
    lacks(`${code(name)} has no answer`, Object.fromEntries(none.map((side) => [side, /** @type {string} */ (found[side].why).split("\n")[0]])));
    if (single) return { name, state: none.length === 0 ? "observed" : "none" };
    if (waiveComparison(name, found.head.why === null)) return { name, state: "uncompared" };
    if (none.length > 0) return { name, state: "none" };
    if (found.base.bytes.equals(found.head.bytes)) return { name, state: "same" };
    return { name, state: oneBinary === undefined && onlyMarkers(name, found.base.bytes, found.head.bytes) ? "marked" : "differ" };
  });
  const differ = answers.filter(({ state }) => state === "differ").map(({ name }) => code(name));
  const marked = answers.filter(({ state }) => state === "marked").map(({ name }) => code(name));
  const unread = answers.filter(({ state }) => state === "none").map(({ name }) => code(name));
  const compared = answers.filter(({ state }) => state !== "uncompared");
  const units = native ? `${compared.length} slots (${new Set(compared.map(({ name }) => cases[name])).size} distinct configurations)` : `${compared.length} cases`;
  const where = compared.length === answers.length ? `all ${units}` : `${units} both ran`;
  const captureRule = "with `Date` and non-static `ETag` masked";
  const answered = single ? unread.length > 0 ? `No answer was recorded in ${unread.join(", ")}.` : `One answer was recorded in each of the ${units}.` : (oneBinary === undefined ? [
    differ.length > 0 ? `The two builds answer differently in ${differ.join(", ")}: a count of two builds that answer differently compares two different jobs, which the review weighs.` : "",
    unread.length > 0 ? `No answer to compare in ${unread.join(", ")}.` : "",
    differ.length + unread.length === 0 ? `Both builds give the same answer, byte for byte ${captureRule}, in ${where}${marked.length > 0 ? ", but for the build's own hash in the pages named next" : ""}.` : "",
    marked.length > 0 ? `Compared without the build's own hash (the runtime's URL and the shell key): ${marked.join(", ")}.` : "",
  ] : [
    differ.length > 0 ? `Readings of the same binary recorded different answers in ${differ.join(", ")}.` : "",
    unread.length > 0 ? `One or both readings recorded no answer in ${unread.join(", ")}.` : "",
    differ.length + unread.length === 0 ? `Both readings recorded the same answer, byte for byte ${captureRule}, in ${where}.` : "",
  ]).filter(Boolean).join(" ");
  const notCompared =
    uncompared.size === 0
      ? ""
      : ` Not compared, so neither passed nor failed: ${[...uncompared].map(code).join(", ")}, which base's probe could not run (${code([...uncompared].some((name) => cases[name]?.configuration === "server-alone") ? SERVER_ALONE_REFUSAL : REFUSAL)})${missingHead ? ", only for rows and answers head completed" : ""}.`;

  const { way, lines: declaring } = declared(description);
  // What was read of the description, so that an author sees why a line did or did not count.
  const read =
    way !== null
      ? `Read from the description: \`Request path: ${way}\`, at line ${declaring[0]}.`
      : declaring.length === 0
        ? "Read from the description: no declaration line."
        : `Read from the description: ${declaring.length} declaration lines, at lines ${declaring.join(", ")}: a description holds one, so this one declares nothing.`;
  const holds = against.length === 0;
  const why = against.join("; ");
  const rule = "CONTRIBUTING.md (Pull requests, item 2.1)";
  const line = "exactly one line of its own in the description";
  /** @type {0 | 1} */
  let status = 0;
  let verdict;
  if (way === "counted" && holds) {
    verdict = `**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case ${uncompared.size === 0 ? "" : "compared "}its answer. ${read}`;
  } else if (way === "counted") {
    status = 1;
    verdict = `**Does not pass as counted:** ${why}. ${read} By ${rule} the change is then measured: the description says \`Request path: measured\`, gives what the measured way asks, and keeps these counts.`;
  } else if (way === "measured") {
    verdict = `**Declared measured: these counts are reported and decide nothing.** As counted they would ${holds ? "pass" : `not pass: ${why}`}. ${read}`;
  } else if (holds) {
    verdict = `**Would pass as counted.** ${read} Say the way on ${line}, \`Request path: counted\` or \`Request path: measured\` (${rule}).`;
  } else {
    status = 1;
    verdict = `**Does not pass as counted:** ${why}. ${read} By ${rule} such a change is measured: say \`Request path: measured\` on ${line}, and give what the measured way asks.`;
  }
  verdict += notCompared;
  const stopped = SIDES.flatMap((side) => {
    const reason = unbuilt[side];
    return reason !== undefined && STOPPED.test(reason) ? [`${side} (${code(reason)})`] : [];
  });
  if (unbuilt.head !== undefined && !STOPPED.test(unbuilt.head)) {
    status = 1;
    verdict += " The job fails whatever the description says: the probe is the kit's, and a change it no longer builds against changes it in the same pull request.";
  } else if (stopped.length > 0) {
    status = 1;
    verdict = `**Nothing compared:** no probe from ${stopped.join(" or ")}. GNU \`timeout\` returns 124 when it stops a command at its limit and 137 when it has to kill it. A command's own exit 124 or an unrelated KILL can give the same statuses. The elapsed seconds beside the limit give context, not proof of the cause; this verdict does not say the change broke the probe. ${read} The job fails whatever the description says and may be run again (README.md, The hosted job).`;
  }
  if (single) {
    status = holds ? 0 : 1;
    verdict = `**One binary: nothing compared.** The verified SHA-256 of both builds was ${code(/** @type {string} */ (oneBinary))}. Only head's probe was run. Its evidence is ${holds ? "complete" : `incomplete: ${why}`}. ${read}`;
  } else if (oneBinary !== undefined) {
    status = 0;
    verdict = `**One binary: nothing compared.** Base and head built the same probe, byte for byte (SHA-256 ${code(oneBinary)}), so any figures below are the runner's readings of one binary and decide nothing, whatever the description declares (README.md, The hosted job). As two builds the rule would ${holds ? "pass" : `not pass: ${why}`}. ${read}`;
  }

  const pairs = namesOfCases.filter((name) => cases[name]?.afterPost);
  const offers = namesOfCases.filter((name) => cases[name]?.stalledOffer);
  const markdown = [
    `## What a request costs: ${code(short(names.head))} against ${code(short(names.base))}`,
    verdict,
    ...(single ? ["The tables show one set of observed readings, not a comparison."] : oneBinary === undefined ? [] : ["The tables below show the available readings from two runs of one binary, not a comparison of two binaries."]),
    answered,
    "Static ETags are retained. Static 304 captures are header-only and require no `Content-Length`, stricter than [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6), which permits it.",
    ...(pairs.length > 0 ? [`For ${pairs.map(code).join(", ")}, the instructions and allocations are per connection and include both requests, not just the refusal.`] : []),
    ...(offers.length > 0 ? [`For ${offers.map(code).join(", ")}, the instructions and allocations are per connection and include all ${OFFER_REPLIES} requests, not just the offer.`] : []),
    "### Instructions per request or connection",
    table(single ? ["Case", "Observed median", "Counts"] : ["Case", "Base", "Head", "Difference", "Percent", "Base's counts", "Head's counts", "Rule"], instructions),
    "### Allocations per request or connection",
    table(single ? ["Case", "Observed allocations", "Calls"] : ["Case", "Base", "Head", "Difference", "Percent", "Base's calls", "Head's calls", "Rule"], allocations),
    "### Memory idle connections hold",
    `Each run's growth in allocator live bytes over its ${whole(connections)} connections, with resident growth in bytes in parentheses.${single ? "" : ` Only live growth decides: a rise is allowed up to the larger of base's three span and ${FLOOR_WORD} pages.`}`,
    table(single ? ["Reading", "Observed median", "Runs", "Rule"] : ["Reading", "Base's median", "Head's median", "Difference", "Percent", "Allowed", "Base's runs", "Head's runs", "Rule"], idle),
    "Each run, with what decides it (as `idle.mjs` prints a run on a host, and in its place in a description):",
    ["```text", ...records, "```"].join("\n"),
    ...(refusals.length > 0 ? ["### Runs that gave no figure", refusals.join("\n")] : []),
  ].join("\n\n");
  return { markdown: `${markdown}\n`, status, holds };
}

function main() {
  let parsed;
  try {
    parsed = parseArgs({ allowPositionals: true, options: { readings: { type: "boolean", default: false }, allocator: { type: "boolean", default: false }, part: { type: "string" }, description: { type: "string" }, base: { type: "string" }, head: { type: "string" }, collection: { type: "string" }, "source-commits": { type: "boolean" } } });
  } catch (error) {
    parsed = null;
    console.error(/** @type {Error} */ (error).message);
  }
  const usage = "usage: node compare.mjs --readings [--allocator] | node compare.mjs <base's directory> <head's directory> [--description <file>] [--base <name>] [--head <name>] [--collection <receipt>] [--source-commits] | node compare.mjs <diagnostic directory> --allocator; --readings may instead use --part kept|turnover";
  const part = parsed?.values.part;
  if (parsed?.values.readings && parsed.positionals.length === 0 && parsed.values.collection === undefined && !parsed.values["source-commits"] &&
      (part === undefined || (!parsed.values.allocator && (part === "kept" || part === "turnover")))) {
    for (const { file, script, options } of readings({ allocator: parsed.values.allocator, part })) console.log([file, script, ...options].join(" "));
    return;
  }
  const [base, head] = parsed?.positionals ?? [];
  const valid = parsed?.values.allocator
    ? parsed.positionals.length === 1 && !parsed.values["source-commits"] && [parsed.values.description, parsed.values.base, parsed.values.head, parsed.values.collection].every((value) => value === undefined)
    : head && parsed?.positionals.length === 2;
  if (!parsed || !base || !valid || parsed.values.readings || part !== undefined) {
    console.error(usage);
    process.exitCode = 2;
    return;
  }
  const { description, allocator, base: baseName, head: headName, collection: receipt } = parsed.values;
  const names = { base: baseName ?? "base", head: headName ?? "head" };
  const sourceCommits = parsed.values["source-commits"]
    ? { base: readFileSync(join(base, "commit"), "utf8").trim(), head: readFileSync(join(head, "commit"), "utf8").trim() }
    : undefined;
  if (receipt !== undefined && !existsSync(receipt)) {
    console.error("missing collection receipt");
    process.exitCode = 1;
    return;
  }
  const { markdown, status } = allocator ? allocatorReport(base)
    : compare(base, head, { description: description === undefined ? "" : readFileSync(description, "utf8"), names, sourceCommits,
      collection: receipt === undefined ? undefined : readFileSync(receipt, "utf8"), native: receipt === undefined && process.env.REQUEST_COST_NATIVE === "1" });
  process.stdout.write(markdown);
  process.exitCode = status;
}

// `import.meta.main` is Node 24.2's and 22.18's; before them, the script's own path.
if (import.meta.main ?? (process.argv[1] !== undefined && existsSync(process.argv[1]) && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url))) main();
