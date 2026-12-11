// Instructions and allocations a request costs the probe, counted by callgrind over HTTP/1.0 or HTTP/1.1.
// Needs Linux with valgrind, taskset and libjemalloc.so.2 (README.md).
//
// Usage: node count.mjs <probe binary> [--cases get,post,...] [--depth 1] [--reps 3] [--cpu 0] [--port 8080]
//          instructions a request: each case's median, least and most of `reps` counts, how many
//          seconds the longest of their windows lasted, and the most that threads other than the
//          serving one ran in a window, as "<instructions> in <threads>"
//        node count.mjs <probe binary> --allocations [--cases ...] [--depth 1] [--cpu 0] [--port 8080]
//          allocations and frees a request
//        node count.mjs <probe binary> --answers <directory> [--cases ...] [--cpu 0] [--port 8080]
//          each case's answer as sent, its Date and ETag masked, to compare two builds' bytes
//        `--json` with either of the first two prints, in place of the table, a line of JSON a
//          case: what was measured, unrounded (each window's instructions, the allocator's calls
//          and the requests they are over), for compare.mjs to read
//        `--json --reach` includes the probe's reach from each counted instruction dump.
//        A case whose name ends in `-own` is sent with `App::own_http1` on (requests.mjs, `OWN`).
//
// A count is one run of the probe under callgrind: any uncounted first request, 240 warm-up
// requests, then the 1,000 that are counted. Kept cases use one connection (or write `--depth`
// at a time); turnover cases include accept and close. Post-body turnover cases send a pair
// on each connection and report the cost per connection, not per individual request.
// Each window has a callgrind dump before those 1,000 and one after (`counted` in probe.mjs).
// Kept cases count the serving thread alone and refuse work off it beyond the clock's ticks.
// Turnover cases count all threads, including the clock forgetting closed connections. A run
// where the first thread did not serve is always refused. Some work is done once a second, so a
// longer window counts a little more a request: the seconds are printed to compare (README.md).
// `--allocations` reads the calls into the allocator from the same kind of dump.
// A case with `App::own_http1` on, given a probe built without that switch (build.sh), is not
// run: its line says so (with `--json`, its JSON's `unsupported` holds the probe's word, and with
// `--answers` a file `<case>.unsupported` does), and the other cases are counted.
// With `--answer-digests COLLECTION_ID`, the answer writer also prints each file's capture digest.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { allocatorCalls, nonRequestCalls } from "./allocations.mjs";
import { COUNTED, WARM, each, median, sent } from "./figures.mjs";
import { answerConnection } from "./own-http1.mjs";
import { WithoutOwnHttp1, checkFileRepresentation, connect, counted, send, sendEach, start } from "./probe.mjs";
import { hasHistoricalCookiePath, historicalExpected } from "./release-differences.mjs";
import { image, windowReach } from "./reach.mjs";
import { cases, countCases, recorded, screenDocument, selectConnection, unexpectedScreenDocument } from "./requests.mjs";

const nativeConnection = process.env.REQUEST_COST_NATIVE === "1";
selectConnection(nativeConnection);

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    cases: { type: "string" },
    depth: { type: "string", default: "1" },
    reps: { type: "string" },
    cpu: { type: "string", default: "0" },
    port: { type: "string", default: "8080" },
    allocations: { type: "boolean", default: false },
    answers: { type: "string" },
    "answer-digests": { type: "string" },
    "historical-v031": { type: "string" },
    "strict-pipelining": { type: "boolean", default: false },
    reach: { type: "boolean", default: false },
    json: { type: "boolean", default: false },
  },
});
const [binary] = positionals;
if (!binary || positionals.length !== 1) throw new Error("usage: node count.mjs <probe binary> [--cases a,b] [--depth 1] [--reps 3] [--cpu 0] [--port 8080] [--allocations | --answers <directory>]");
const whole = (/** @type {string} */ name, /** @type {string} */ text) => {
  if (!/^[1-9]\d*$/.test(text)) throw new Error(`--${name} takes a whole number above 0, not ${JSON.stringify(text)}`);
  return Number(text);
};
const depth = whole("depth", values.depth);
const strict = values["strict-pipelining"];
if (strict && values["historical-v031"] !== undefined) {
  throw new Error("--historical-v031 cannot be combined with --strict-pipelining");
}
const names = countCases(values.cases ?? (strict ? "get-own,pipeline-own" : undefined), depth);
if (strict && names.some((name) => name !== "get-own" && name !== "pipeline-own")) {
  throw new Error("--strict-pipelining takes only get-own and pipeline-own");
}
// The paired collectors select from source history, never from a response.
const historical = new Map((values["historical-v031"]?.split(",") ?? []).map((name) => [name, historicalExpected(name, nativeConnection)]));
const source = process.env.REQUEST_COST_SOURCE_COMMIT;
if (source !== undefined && names.includes("cookie-path") && hasHistoricalCookiePath(source)) {
  historical.set("cookie-path", historicalExpected("cookie-path", nativeConnection));
}
// The 240 requests before the counted ones are written `depth` at a time too: above 240 none would be.
if (depth > WARM) throw new Error(`--depth takes at most ${WARM}`);
if (values.reps !== undefined && (values.allocations || values.answers !== undefined)) throw new Error("--reps is for instruction counts: --allocations and --answers read one run");
if (values.answers !== undefined && depth !== 1) throw new Error("--answers sends its requests one at a time: it takes no --depth");
if (values.answers !== undefined && values.json) throw new Error("--json is of a count: --answers writes files");
if (values["answer-digests"] !== undefined && values.answers === undefined) throw new Error("--answer-digests requires --answers");
if (values.reach && (!values.json || values.allocations || values.answers !== undefined)) throw new Error("--reach requires --json instruction counts");
const reps = whole("reps", values.reps ?? "3");
const port = whole("port", values.port);
const cpu = values.cpu;
const CAPTURE_MS = 10_000;
// The case's column: 14 wide, as it was before any case's name was longer, or the longest's and two.
const label = (/** @type {string} */ name) => strict ? `${name} (strict)` : cases[name]?.afterPost || cases[name]?.stalledOffer ? `${name} (per connection)` : name;
const caseName = (/** @type {string} */ name) => strict ? `${name}-strict` : name;
const width = Math.max(14, ...names.map((name) => label(name).length + 2));

const scratch = mkdtempSync(join(tmpdir(), "request-cost-"));
try {
  if (values.answers !== undefined) await answers(values.answers);
  else if (values.allocations) await allocations();
  else await count();
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

async function count() {
  const row = (/** @type {(string | number)[]} */ [name, middle, least, most, seconds, others, ...counts]) =>
    String(name).padEnd(width) + [middle, least, most].map((n) => String(n).padStart(10)).join("") + String(seconds).padStart(9) + String(others).padStart(15) + "  " + counts.join(" ");
  if (!values.json) console.log(row(["case", "median", "least", "most", "seconds", "other threads", "counts"]));
  // One validated index for every case in this invocation, not one readelf per row.
  const executable = values.reach ? image(binary, { normalize: false }) : undefined;
  await forCases(names, "instruction counts", async (name) => {
    const began = performance.now();
    const windows = [];
    const reach = executable && ((/** @type {string[]} */ profiles, /** @type {number} */ instructions, /** @type {string[]} */ maps) => {
      try { return windowReach(executable, profiles, instructions, maps); }
      catch (error) {
        console.error(`Reach unavailable: ${error instanceof Error ? error.message : String(error)}`);
        return null;
      }
    });
    try {
      for (let rep = 0; rep < reps; rep += 1) windows.push(await counted(binary, name, { cpu, port, depth, strict, scratch, reach, expected: historical.get(name) }));
    } catch (error) {
      if (!(error instanceof WithoutOwnHttp1)) throw error;
      unsupported("instructions", name, error);
      return;
    }
    const turnover = cases[name]?.turnover;
    const readings = windows.map(({ serving, seconds, others, threads, reach, startupReach, startupInstructions, watchFrees, watchProfiles, postReads, refusalClose, finReply, discardReads, drainReads, resetReads, offerReads }) => ({
      instructions: turnover ? serving + others : serving, seconds, others, threads, ...(reach !== undefined && { reach, startupReach, startupInstructions }), ...(turnover && { serving, watchFrees, watchProfiles }),
      ...(postReads && { postReads }), ...(refusalClose && { refusalClose }),
      ...(finReply && { finReply }), ...(discardReads && { discardReads }), ...(drainReads && { drainReads }),
      ...(resetReads && { resetReads }), ...(offerReads && { offerReads }),
    }));
    const counts = readings.map(({ instructions }) => Math.round(each(instructions, depth)));
    // The longest window, and the most the other threads ran in one, with how many they were.
    const seconds = Math.max(...windows.map((window) => window.seconds)).toFixed(1);
    const most = windows.reduce((a, b) => (b.others > a.others ? b : a));
    const measured = { ...of("instructions", name), counts, median: median(counts), windows: readings, ...(executable && { probeSha256: executable.sha256, extentSha256: executable.extentSha256, reachSeconds: (performance.now() - began) / 1000 }) };
    const split = turnover ? ` (serving + others per window; warm/count watch frees: ${windows.map(({ serving, others, watchFrees }) => `${serving} + ${others}; ${watchFrees?.warm}/${watchFrees?.counted}`).join(", ")})` : "";
    const human = row([label(name), median(counts), Math.min(...counts), Math.max(...counts), seconds, `${most.others} in ${most.threads}`, ...counts]) + split;
    if (values.reach) console.error(human);
    console.log(values.json ? JSON.stringify(measured) : human);
  }, values.reach);
}

/** What a line of `--json` opens with: the run it is of. @param {string} kind @param {string} name */
function of(kind, name) {
  return { kind, case: caseName(name), depth, requests: sent(COUNTED, depth), connection: nativeConnection ? "native" : "historical" };
}

/** Says that the probe could not run a case, which has no figure. @param {string} kind @param {string} name @param {Error} error */
function unsupported(kind, name, error) {
  console.log(values.json ? JSON.stringify({ ...of(kind, name), unsupported: error.message }) : `${label(name).padEnd(width)}not run: ${error.message}`);
}

async function allocations() {
  const two = (/** @type {number} */ count) => each(count, depth).toFixed(2);
  if (!values.json) console.log("case".padEnd(width) + "allocations".padStart(12) + "frees".padStart(10) + "  calls");
  await forCases(names, "allocation counts", async (name) => {
    let window;
    try {
      window = await counted(binary, name, { cpu, port, depth, strict, scratch, allocations: true, expected: historical.get(name) });
    } catch (error) {
      if (!(error instanceof WithoutOwnHttp1)) throw error;
      unsupported("allocations", name, error);
      return;
    }
    const serving = allocatorCalls(window.profile);
    const turnover = cases[name]?.turnover;
    const wholeCalls = turnover || name.startsWith("static-");
    const requests = sent(COUNTED, depth);
    const others = { allocations: 0, frees: 0 };
    const calls = { ...serving.calls };
    for (const profile of window.otherProfiles) {
      const found = allocatorCalls(profile);
      others.allocations += found.allocations;
      others.frees += found.frees;
      for (const [call, count] of Object.entries(found.calls)) calls[call] = (calls[call] ?? 0) + count;
    }
    const refusal = wholeCalls && nonRequestCalls(serving.calls, calls, requests);
    if (refusal) throw new Error(refusal);
    const allocations = serving.allocations + others.allocations;
    const frees = serving.frees + others.frees;
    // Every case allocates for each request: fewer means the profile is not of the requests.
    if (allocations < requests) throw new Error(`${name}: the profile holds ${allocations} allocations for ${requests} requests`);
    const { watchFrees, watchProfiles, pace, postReads, refusalClose, finReply, discardReads, drainReads, resetReads, offerReads } = window;
    const measured = { ...of("allocations", name), allocations, frees, calls, ...(wholeCalls && { serving, others }), ...(turnover && { watchFrees, watchProfiles, pace }),
      ...(postReads && { postReads }), ...(refusalClose && { refusalClose }),
      ...(finReply && { finReply }), ...(discardReads && { discardReads }), ...(drainReads && { drainReads }),
      ...(resetReads && { resetReads }), ...(offerReads && { offerReads }) };
    const byCall = Object.entries(calls).sort().map(([call, count]) => `${call}=${two(count)}`).join(" ");
    const unit = postReads || offerReads ? "connection" : "request";
    const split = turnover ? ` (${allocations} allocation calls in ${measured.requests} ${unit}s; allocations/frees per ${unit}: serving ${two(serving.allocations)}/${two(serving.frees)}, others ${two(others.allocations)}/${two(others.frees)}; warm/count watch frees: ${watchFrees?.warm}/${watchFrees?.counted})` : "";
    console.log(values.json ? JSON.stringify(measured) : label(name).padEnd(width) + two(allocations).padStart(12) + two(frees).padStart(10) + "  " + byCall + split);
  });
}

/** @param {string[]} selected @param {string} what @param {(name: string) => Promise<void>} take */
async function forCases(selected, what, take, captureAll = false) {
  const failed = [];
  for (const name of selected) {
    try {
      await take(name);
    } catch (error) {
      if ((!captureAll && !cases[name]?.turnover) || selected.length === 1) throw error;
      failed.push(`${name}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  if (failed.length) throw new Error(`${captureAll ? "" : "turnover "}${what} failed:\n${failed.join("\n")}`);
}

async function answers(/** @type {string} */ directory) {
  mkdirSync(directory, { recursive: true });
  // If a probe refuses or stops early, no old answer may stand in for a selected case.
  for (const name of names) {
    for (const suffix of ["http.connection", "http", "unsupported"]) rmSync(join(directory, `${caseName(name)}.${suffix}`), { force: true });
  }
  // Preserve the order within each group, but leave every kept capture before a turnover
  // capture can spend time waiting for a probe or its EOF.
  const ordered = [...names.filter((name) => !cases[name]?.turnover), ...names.filter((name) => cases[name]?.turnover)];
  await forCases(ordered, "captures", (name) => capture(directory, name), true);
}

/** @param {string} directory @param {string} file @param {Buffer | string} bytes */
function writeAnswer(directory, file, bytes) {
  const path = join(directory, file);
  writeFileSync(path, bytes);
  if (values["answer-digests"] !== undefined) {
    console.log(`${values["answer-digests"]} ${file} ${createHash("sha256").update(bytes).digest("hex")}`);
  } else if (file.endsWith(".http")) {
    writeFileSync(`${path}.connection`, answerConnection(nativeConnection, bytes));
  }
}

/** @param {string} directory @param {string} name */
async function capture(directory, name) {
  const { configuration, hosts, own, accessLog, turnover } = /** @type {typeof cases[string]} */ (cases[name]);
  const expected = historical.get(name);
  const deadline = AbortSignal.timeout(CAPTURE_MS);
  let probe;
  try {
    probe = await start(binary, configuration, { cpu, port, hosts, own, strict, accessLog, deadline });
    let bytes;
    if (turnover) {
      bytes = await sendEach(name, port, 3, CAPTURE_MS, {
        deadline, check: expected && ((caseName, answer) => recorded(caseName, answer, expected)),
      });
    } else {
      const connection = await connect(name, port, undefined, deadline);
      try {
        if (name.startsWith("static-304-")) await checkFileRepresentation(connection, name, port);
        if (name === "screen-json") {
          connection.write(screenDocument(port));
          const wrong = unexpectedScreenDocument(await connection.answer());
          if (wrong) throw new Error(`screen-json document control: ${wrong}`);
        }
        bytes = await send(connection, name, 3, 1, undefined, expected);
        await connection.finishAnswers();
      } finally {
        connection.socket.destroy();
      }
    }
    await probe.stop();
    deadline.throwIfAborted();
    writeAnswer(directory, `${caseName(name)}.http`, bytes);
  } catch (error) {
    if (deadline.aborted) throw new Error(`capture did not finish within ${CAPTURE_MS / 1000} s`);
    if (!(error instanceof WithoutOwnHttp1)) throw error;
    writeAnswer(directory, `${caseName(name)}.unsupported`, `${error.message}\n`);
  } finally {
    await probe?.stop();
  }
}
