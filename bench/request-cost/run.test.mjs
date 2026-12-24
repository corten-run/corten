// node --test bench/request-cost/run.test.mjs
// count.mjs and idle.mjs run whole, with stand-ins on PATH for taskset, valgrind and
// callgrind_control and stand-in.mjs for the probe: which dump a count reads, what its window
// holds, and what makes a run print no figure. idle.mjs runs with stand-in-status.mjs preloaded,
// so it reads the stand-in's resident memory from the status the stand-in writes and a test knows
// each reading, and its open files from /proc. The stand-ins are shell scripts and idle.mjs reads
// /proc, so these run on Linux with sh and are skipped elsewhere; the refusals of an option run
// anywhere.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import net from "node:net";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import test from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as compare from "./compare.mjs";
import { WARM } from "./figures.mjs";
import { counted } from "./probe.mjs";
import { REFUSAL } from "./own-http1.mjs";
import { cases, postReadBounds, unexpected } from "./requests.mjs";
import { FEED_CLOSE_SEQUENCE, POST_CLOSE_SEQUENCE, REFUSAL_CLOSE_SEQUENCE } from "./split-reads.mjs";
import { discardPlan, DISCARD_SEQUENCE } from "./abandoned-upload.mjs";
import { closingDrainPlan } from "./closing-drain.mjs";
import { resetPlan } from "./body-reset.mjs";
import { RESET_OWN_SEQUENCE, resetOwnPlan } from "./reset-own.mjs";
import { answer } from "./test-answer.mjs";

const kit = dirname(fileURLToPath(import.meta.url));
const linux = process.platform === "linux" && spawnSync("sh", ["-c", "true"]).status === 0;
const skip = !linux && "needs Linux and sh";

/** A directory with the stand-ins, each a script that runs stand-in.mjs, and one for their notes. */
function standIns() {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-test-"));
  const quoted = (/** @type {string} */ text) => `'${text.replaceAll("'", "'\\''")}'`;
  const run = `exec ${quoted(process.execPath)} ${quoted(join(kit, "stand-in.mjs"))}`;
  const scripts = {
    // taskset -c <cpu> <command>: notes the CPU and becomes the command, as taskset does.
    taskset: 'printf \'%s %s\\n\' "$1" "$2" > "$STAND_IN/held-to"\nshift 2\nexec "$@"',
    valgrind: `${run} "$@"`,
    callgrind_control: `${run} control "$@"`,
    probe: `${run} "$@"`,
    // getconf PAGESIZE: the page size a test asks for (4096 unless STAND_IN_PAGE says). Asked for
    // anything else, it answers nothing; with STAND_IN_PAGE=fail it prints a page size and fails.
    getconf: '[ "$#" = 1 ] && [ "$1" = PAGESIZE ] || exit 2\nif [ "$STAND_IN_PAGE" = fail ]; then echo 4096; exit 1; fi\nprintf \'%s\\n\' "${STAND_IN_PAGE:-4096}"',
  };
  for (const [name, script] of Object.entries(scripts)) {
    writeFileSync(join(directory, name), `#!/bin/sh\n${script}\n`);
    chmodSync(join(directory, name), 0o755);
  }
  const env = { ...process.env, PATH: `${directory}${delimiter}${process.env.PATH}`, STAND_IN: directory };
  const notes = (/** @type {string} */ name) => JSON.parse(readFileSync(join(directory, name), "utf8"));
  return { directory, env, probe: join(directory, "probe"), notes, remove: () => rmSync(directory, { recursive: true, force: true }) };
}

/**
 * A port nothing listens on, below the ports Linux gives a socket that asks for any (32768 and
 * up): the other test files' servers ask for any, and one could be given a port found free here
 * before the stand-in listens on it.
 */
async function free() {
  for (;;) {
    const port = 20000 + Math.floor(Math.random() * 10000);
    const server = net.createServer();
    server.listen(port, "127.0.0.1");
    const [event] = await Promise.race([once(server, "listening").then(() => ["listening"]), once(server, "error").then(() => ["error"])]);
    if (event === "error") continue;
    await new Promise((resolve) => server.close(resolve));
    return port;
  }
}

/**
 * `counted` for a case with the stand-ins in this process's environment, and what they noted.
 * @param {string} name @param {number} depth @param {Record<string, string>} [asked] the stand-in's variables
 */
async function counting(name, depth, asked = {}) {
  const stand = standIns();
  const before = { ...process.env };
  Object.assign(process.env, stand.env, asked);
  try {
    const window = await counted(stand.probe, name, { cpu: "3", port: await free(), depth, scratch: stand.directory });
    return { window, started: stand.notes("started.json"), parts: stand.notes("parts.json"), waits: /** @type {number[]} */ (stand.notes("waits.json")), connections: stand.notes("connections.json"), taskset: readFileSync(join(stand.directory, "held-to"), "utf8") };
  } finally {
    for (const key of Object.keys(process.env)) if (!(key in before)) delete process.env[key];
    Object.assign(process.env, before);
    stand.remove();
  }
}

/** The head of the case's request to `port`, as the stand-in notes it. @param {string} name @param {number} port */
function sent(name, port) {
  return cases[name].request(port).toString("latin1").replace(/\r\n\r\n$/, "");
}

/**
 * Requires the line an idle run over 40 connections printed for `what` (`answered 1 pipeline`),
 * whole: the readings the counted gate decides by, its growth after less before, and its figure
 * that growth over the connections. With `requests`, the readings are the stand-in's: 10,440 kB
 * before (10,240 and a 4,096-byte page each of the 50 warm connections left behind), and two
 * pages more after for each connection and one for each request on it.
 * @param {string} stdout @param {string} what @param {{ page?: number, requests?: number }} [expected]
 */
function printedWhole(stdout, what, { page = 4096, requests } = {}) {
  const line = new RegExp(`^(-?\\d+) bytes a connection \\(40 that ${what}, opened in \\d+\\.\\d s; (\\d+) before, (\\d+) after, (-?\\d+) grown, in ${page}-byte pages\\)$`, "m").exec(stdout);
  assert.ok(line, stdout);
  const [, figure, before, after, grown] = line.map(Number);
  assert.equal(grown, after - before);
  assert.equal(figure, Math.round(grown / 40));
  if (requests !== undefined) assert.deepEqual([before, after, grown, figure], standInReadings(requests), stdout);
}

/**
 * The stand-in's before, after, growth and figure over 40 connections that each sent `requests`.
 * @param {number} requests @returns {number[]}
 */
function standInReadings(requests) {
  const before = (10_240 + 4 * 50) * 1024;
  const grown = 40 * (2 + requests) * 4096;
  return [before, before + grown, grown, grown / 40];
}

/**
 * A script of the kit run with the stand-ins and stand-in-status.mjs preloaded, so that idle.mjs
 * reads the stand-in's status; with `{ preload: false }` it is run as on a host.
 * @param {string} script @param {string[]} args @param {Record<string, string>} [asked] @param {{ preload?: boolean, capability?: string, imports?: string[], timeout?: number }} [how]
 */
async function running(script, args, asked = {}, { preload = true, capability, imports = [], timeout } = {}) {
  const stand = standIns();
  try {
    if (capability !== undefined) writeFileSync(`${stand.probe}.own-http1`, `${capability}\n`);
    const port = await free();
    const loaded = preload ? [pathToFileURL(join(kit, "stand-in-status.mjs")).href, ...imports] : imports;
    const run = spawnSync(process.execPath, [...loaded.flatMap((file) => ["--import", file]), join(kit, script), stand.probe, "--cpu", "3", "--port", String(port), ...args], { env: { ...stand.env, ...asked }, encoding: "utf8", timeout });
    // The request heads each connection to the probe sent, which the stand-in notes as it stops.
    const noted = join(stand.directory, "connections.json");
    const connections = existsSync(noted) ? /** @type {string[][]} */ (JSON.parse(readFileSync(noted, "utf8"))) : null;
    const started = existsSync(join(stand.directory, "started.json"));
    const startup = started ? stand.notes("started.json") : null;
    return { ...run, port, started, mallocConf: startup?.MALLOC_CONF, observer: startup?.PROBE_IDLE_MEMORY ?? null, byteObserver: startup?.byteObserver ?? null, own: startup?.PROBE_OWN_HTTP1 ?? null, accessLog: startup?.PROBE_ACCESS_LOG ?? null, connections };
  } finally {
    stand.remove();
  }
}

test("the historical release oracle cannot be used for strict pipelining", () => {
  const result = spawnSync(process.execPath, [join(kit, "count.mjs"), "unused-probe", "--strict-pipelining",
    "--historical-v031", "get-own", "--json"], { encoding: "utf8", timeout: 5_000 });
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /--historical-v031 cannot be combined with --strict-pipelining/);
  assert.equal(result.stdout, "");
});

test("release turnover capture and counting require the selected historical answer", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-historical-turnover-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const name = "connect-tunnel";
  const caseArgs = ["--cases", name];
  const historical = ["--historical-v031", name];
  const capture = ["--answers", directory, "--answer-digests", "capture"];
  const reading = ["--reps", "1", "--json"];
  const old = { STAND_IN_CONNECT: "old" };
  const current = { STAND_IN_CONNECT: "current" };
  const path = join(directory, `${name}.http`);

  const captured = await running("count.mjs", [...caseArgs, ...historical, ...capture], old);
  assert.equal(captured.status, 0, captured.stderr);
  const bytes = readFileSync(path);
  assert.match(bytes.latin1Slice(), /^HTTP\/1\.1 404 Not Found/);
  assert.equal(captured.stdout, `capture ${name}.http ${createHash("sha256").update(bytes).digest("hex")}\n`);
  assert.deepEqual(captured.connections?.map((rows) => rows.length), [1, 1, 1]);

  const wrongCapture = await running("count.mjs", [...caseArgs, ...historical, ...capture], current);
  assert.equal(wrongCapture.status, 1, wrongCapture.stderr);
  assert.equal(wrongCapture.stdout, "");
  assert.equal(existsSync(path), false);
  for (const { options, fixture } of [{ options: historical, fixture: current }, { options: [], fixture: old }]) {
    const wrongCount = await running("count.mjs", [...caseArgs, ...options, ...reading], fixture);
    assert.equal(wrongCount.status, 1, wrongCount.stderr);
    assert.equal(wrongCount.stdout, "");
  }
  for (const mode of ["historical", "native"]) {
    const native = mode === "native";
    const counted = await running("count.mjs", [...caseArgs, ...historical, ...reading],
      { ...old, REQUEST_COST_NATIVE: native ? "1" : "0" }, { capability: native ? "native" : "without" });
    assert.equal(counted.status, 0, counted.stderr);
    assert.equal(counted.own, native ? "1" : null);
    const receipt = JSON.parse(counted.stdout);
    assert.equal(receipt.case, name);
    assert.equal(receipt.connection, mode);
  }
  const stock = await running("count.mjs", [...caseArgs, ...capture], current);
  assert.equal(stock.status, 0, stock.stderr);
  assert.match(readFileSync(path, "latin1"), /^HTTP\/1\.1 501 Not Implemented/);
});

test("strict pipelining readings are distinct and require the probe to acknowledge the setting", { skip }, async () => {
  const options = ["--strict-pipelining", "--cases", "pipeline-own", "--depth", "16", "--json"];
  const measured = await running("count.mjs", options);
  assert.equal(measured.status, 0, measured.stderr);
  assert.equal(measured.own, "1");
  assert.equal(JSON.parse(measured.stdout).case, "pipeline-own-strict");
  const refused = await running("count.mjs", options, { STAND_IN_IGNORE_STRICT: "1" });
  assert.equal(refused.status, 1, refused.stderr);
  assert.match(refused.stderr, /did not acknowledge own_http1=on strict_pipelining=on/);
  assert.equal(refused.stdout, "");
});

test("strict count refusals name the mode in text for both kinds of count", { skip }, async () => {
  const options = ["--strict-pipelining", "--cases", "get-own"];
  for (const args of [options, [...options, "--allocations"]]) {
    const run = await running("count.mjs", args, { STAND_IN_NO_OWN: "1" }, { capability: "without" });
    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /^get-own \(strict\) +not run: NO own_http1:/m);
  }
});

test("strict captures and digests do not replace stock answers or refusals", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const at = (/** @type {string} */ file) => join(directory, file);
  const options = ["--answers", directory, "--cases", "pipeline-own", "--answer-digests", "capture"];
  const stock = await running("count.mjs", options);
  assert.equal(stock.status, 0, stock.stderr);
  const answer = readFileSync(at("pipeline-own.http"));
  const digest = createHash("sha256").update(answer).digest("hex");
  assert.equal(stock.stdout, `capture pipeline-own.http ${digest}\n`);
  writeFileSync(at("pipeline-own.unsupported"), "stock refusal\n");
  writeFileSync(at("pipeline-own-strict.unsupported"), "old strict refusal\n");
  const strictOptions = [...options, "--strict-pipelining"];
  const strict = await running("count.mjs", strictOptions);
  assert.equal(strict.status, 0, strict.stderr);
  assert.equal(strict.stdout, `capture pipeline-own-strict.http ${digest}\n`);
  assert.deepEqual(readFileSync(at("pipeline-own-strict.http")), answer);
  assert.equal(existsSync(at("pipeline-own-strict.unsupported")), false);

  const refused = await running("count.mjs", strictOptions, { STAND_IN_NO_OWN: "1" }, { capability: "without" });
  assert.equal(refused.status, 0, refused.stderr);
  const refusal = readFileSync(at("pipeline-own-strict.unsupported"), "utf8");
  assert.match(refusal, /^NO own_http1:/);
  assert.equal(refused.stdout, `capture pipeline-own-strict.unsupported ${createHash("sha256").update(refusal).digest("hex")}\n`);
  assert.equal(existsSync(at("pipeline-own-strict.http")), false);
  assert.deepEqual(readFileSync(at("pipeline-own.http")), answer);
  assert.equal(readFileSync(at("pipeline-own.unsupported"), "utf8"), "stock refusal\n");
});

test("count.mjs emits no reset figure if the first counted connection has no reset read", { skip }, async () => {
  const run = await running("count.mjs", ["--cases", "reset-own", "--json", "--reps", "1"], { STAND_IN_MISSING_RESET: String(WARM + 1) });
  assert.equal(run.status, 1, run.stderr);
  assert.match(run.stderr, new RegExp(`trace does not prove a reset after the complete request on connection ${WARM + 1}\\b`));
  assert.equal(run.stdout, "");
});

test("reusing an answers directory cannot keep selected captures after a failed screen document control", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const options = ["--answers", directory, "--cases"];
  const first = await running("count.mjs", [...options, "screen-json,text,get"]);
  assert.equal(first.status, 0, first.stderr);
  const file = (/** @type {string} */ name) => join(directory, `${name}.http`);
  for (const name of ["screen-json", "text", "get"]) assert.equal(unexpected(name, readFileSync(file(name))), null);
  const unselected = readFileSync(file("get"));

  const fixed = { STAND_IN_FIXED_JSON: "1" };
  const retry = await running("count.mjs", [...options, "screen-json,text"], fixed);
  assert.equal(retry.status, 1, retry.stderr);
  assert.match(retry.stderr, /screen-json document control: expected a single Content-Type of text\/html/);
  assert.equal(existsSync(file("screen-json")), false);
  assert.equal(unexpected("text", readFileSync(file("text"))), null);
  assert.deepEqual(readFileSync(file("get")), unselected);
  // job.sh still attempts these independent readings: their requests have the JSON Accept.
  for (const reading of compare.readings().filter(({ expect }) => expect.case === "screen-json")) {
    const run = await running(reading.script, reading.options, fixed);
    assert.equal(run.status, 0, run.stderr);
    assert.ok(compare.figure(run.stdout, reading.expect));
  }
  assert.equal(existsSync(file("screen-json")), false);
});

test("OPTIONS captures reject old answers and bytes after the final 204 without skipping other cases", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const options = ["--answers", directory, "--cases", "options-star,get"];
  const file = join(directory, "options-star.http");
  const old = await running("count.mjs", options);
  assert.equal(old.status, 1, old.stderr);
  assert.match(old.stderr, /not a 204: HTTP\/1\.1 404/);
  assert.equal(existsSync(file), false);
  assert.equal(unexpected("get", readFileSync(join(directory, "get.http"))), null);

  const sound = await running("count.mjs", options, { STAND_IN_OPTIONS: "valid" });
  assert.equal(sound.status, 0, sound.stderr);
  assert.equal(unexpected("options-star", readFileSync(file)), null);

  const extra = await running("count.mjs", options, { STAND_IN_OPTIONS: "trailing" });
  assert.equal(extra.status, 1, extra.stderr);
  assert.match(extra.stderr, /bytes after the last answer/);
  assert.equal(existsSync(file), false);
  assert.equal(unexpected("get", readFileSync(join(directory, "get.http"))), null);
});

test("cookie captures require the exact path for the measured source", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const options = ["--answers", directory, "--cases", "cookie-path"];
  const merge = "56ace22c0f66a7cddbd0d1943eb67ae388fde2d7";
  const earlier = spawnSync("git", ["rev-parse", merge + "^1"], { cwd: kit, encoding: "utf8" });
  assert.equal(earlier.status, 0, earlier.stderr);
  const file = join(directory, "cookie-path.http");
  const raw = { REQUEST_COST_SOURCE_COMMIT: earlier.stdout.trim(), STAND_IN_COOKIE_PATH: "raw" };
  const old = await running("count.mjs", options, raw);
  assert.equal(old.status, 0, old.stderr);
  assert.ok(readFileSync(file).includes(Buffer.from("/caf\u00e9")));
  const wrong = await running("count.mjs", options, { ...raw, REQUEST_COST_SOURCE_COMMIT: merge });
  assert.equal(wrong.status, 1, wrong.stderr);
  assert.match(wrong.stderr, /cookie-path: wrong or duplicate Set-Cookie/);
  assert.equal(existsSync(file), false);
  const current = await running("count.mjs", options, { REQUEST_COST_SOURCE_COMMIT: merge });
  assert.equal(current.status, 0, current.stderr);
  assert.ok(readFileSync(file).includes(Buffer.from("/caf%C3%A9")));
});

test("a kept count prints no figure if the server sends extra bytes after the client's FIN", { skip }, async () => {
  const args = ["--cases", "options-star", "--reps", "1", "--json"];
  const sound = await running("count.mjs", args, { STAND_IN_OPTIONS: "valid" });
  assert.equal(sound.status, 0, sound.stderr);
  assert.equal(JSON.parse(sound.stdout).case, "options-star");

  const extra = await running("count.mjs", args, { STAND_IN_OPTIONS: "trailing" });
  assert.equal(extra.status, 1, extra.stderr);
  assert.equal(extra.stdout, "");
  assert.match(extra.stderr, /bytes after the last answer/);
});

/**
 * A module that ends a capture's 10 s deadline early: half a second after the stand-in adds a line
 * to `file`, by which it says it stalled. A capture that does not stall keeps its 10 s, so one that
 * must succeed has them however slowly the stand-in starts.
 * @param {string} file
 */
function stalledClock(file) {
  return `data:text/javascript,${encodeURIComponent(`
    import { existsSync, readFileSync } from "node:fs";
    const stalls = () => existsSync(${JSON.stringify(file)}) ? readFileSync(${JSON.stringify(file)}, "utf8").length : 0;
    const timeout = AbortSignal.timeout.bind(AbortSignal);
    AbortSignal.timeout = (ms) => {
      if (ms !== 10000) return timeout(ms);
      const before = stalls();
      const early = new AbortController();
      const watch = setInterval(() => {
        if (stalls() === before) return;
        clearInterval(watch);
        setTimeout(() => early.abort(), 500).unref();
      }, 20).unref();
      return AbortSignal.any([early.signal, timeout(ms)]);
    };
  `)}`;
}

test("an OPTIONS capture that stalls after the client's FIN expires without skipping a kept case", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const file = join(directory, "options-star.http");
  const fin = join(directory, "options.fin");
  writeFileSync(file, "stale");
  const run = await running("count.mjs", ["--answers", directory, "--cases", "options-star,get"],
    { STAND_IN_OPTIONS: "stall", STAND_IN_OPTIONS_FIN: fin }, { imports: [stalledClock(fin)], timeout: 60_000 });
  assert.ifError(run.error);
  assert.equal(run.status, 1, run.stderr);
  assert.match(run.stderr, /options-star: capture did not finish within 10 s/);
  // The capture's own deadline ended it, not the stand-in, which would have said so.
  assert.equal(readFileSync(fin, "utf8"), "3 replies before FIN\n");
  assert.equal(existsSync(file), false);
  assert.equal(unexpected("get", readFileSync(join(directory, "get.http"))), null);
});

test("a failed turnover capture leaves fresh kept captures and switch-on refusals", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const at = (/** @type {string} */ file) => join(directory, file);
  for (const file of ["switch.http", "get.http", "get-own.http", "switch-own.http"]) writeFileSync(at(file), "stale");
  const run = await running("count.mjs", ["--answers", directory, "--cases", "switch,get,get-own,switch-own"],
    { STAND_IN_BAD_TURNOVER: "1", STAND_IN_NO_OWN: "1" }, { capability: "without" });
  assert.equal(run.status, 1, run.stderr);
  assert.match(run.stderr, /switch: not a 101/);
  assert.equal(unexpected("get", readFileSync(at("get.http"))), null);
  for (const name of ["get-own", "switch-own"]) {
    assert.equal(readFileSync(at(`${name}.unsupported`), "utf8"),
      "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1\n");
  }
  assert.deepEqual(readdirSync(directory).sort(), ["get-own.unsupported", "get.http", "get.http.connection", "switch-own.unsupported"]);
});

test("the answer batch captures kept cases first and bounds all four stalled turnover captures", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const answers = join(directory, "answers");
  const log = join(directory, "starts");
  const stalls = join(directory, "stalls");
  const turnover = ["switch", "close", "switch-own", "close-own"];
  // The text must still name 10 s, and the outer timeout is a backstop if the startup or stop
  // paths are unbounded: two captures left to the kit's next bound, 30 s or more, reach it.
  const clock = stalledClock(stalls);
  for (const stall of ["eof", "startup", "stop"]) {
    writeFileSync(log, "");
    writeFileSync(stalls, "");
    const run = await running("count.mjs", ["--answers", answers, "--cases", "switch,close,get,switch-own,close-own,get-handed-own"],
      { STAND_IN_HUNG_TURNOVER: stall, STAND_IN_STALLS: stalls, STAND_IN_CAPTURE_LOG: log }, { imports: [clock], timeout: 60_000 });
    assert.ifError(run.error);
    assert.equal(run.status, 1, run.stderr);
    assert.deepEqual(readFileSync(log, "utf8").trim().split("\n"), ["api off", "api on", "switch off", "switch off", "switch on", "switch on"], stall);
    assert.equal(readFileSync(stalls, "utf8"), `${stall}\n`.repeat(turnover.length));
    for (const name of turnover) assert.ok(run.stderr.includes(`${name}: capture did not finish within 10 s`), `${stall}: ${run.stderr}`);
    assert.deepEqual(readdirSync(answers).sort(), ["get-handed-own.http", "get-handed-own.http.connection", "get.http", "get.http.connection"], stall);
    for (const name of ["get", "get-handed-own"]) assert.equal(unexpected(name, readFileSync(join(answers, `${name}.http`))), null);
  }
});

test("probe startup leaves no readiness timer after READY or an early child exit", { skip }, () => {
  const stand = standIns();
  try {
    const script = `
      import { start } from ${JSON.stringify(new URL("./probe.mjs", import.meta.url).href)};
      try {
        const probe = await start(process.argv[1], "api", { cpu: "3", port: 0, idleMemory: true });
        await probe.stop();
        console.log("stopped after READY");
      } catch (error) {
        console.error(error);
        process.exitCode = 1;
      }
    `;
    const run = () => spawnSync(process.execPath, ["--input-type=module", "-e", script, stand.probe], {
      env: stand.env, encoding: "utf8", timeout: 5000,
    });

    // A real child that stays alive for stop(), with its own bound if the caller fails.
    writeFileSync(stand.probe, "#!/bin/sh\nprintf 'READY api on 0\\n' >&2\nexec sleep 2\n");
    const ready = run();
    assert.ifError(ready.error);
    assert.equal(ready.status, 0, ready.stderr);
    assert.equal(ready.stdout.trim(), "stopped after READY");

    writeFileSync(stand.probe, "#!/bin/sh\nprintf 'observer startup refused\\n' >&2\nexit 42\n");
    const failed = run();
    assert.match(failed.stderr, /Error: the probe stopped before it was ready:[\s\S]*observer startup refused/);
    assert.ifError(failed.error);
    assert.equal(failed.status, 1, failed.stderr);
    assert.equal(failed.stdout, "");
  } finally {
    stand.remove();
  }
});

test("a count is the first thread's dump of the 1,000 requests after the 240, on the one connection, before it closes", { skip }, async () => {
  const { window, started, parts, waits, taskset } = await counting("get", 1);
  assert.equal(waits.length, 2);
  assert.ok(waits.every((wait) => wait < 1_000), `kept-connection dump waits: ${waits} ms`);
  // 1,000 requests at the stand-in's 1,000 instructions each and its 600: no connection opened or
  // closed in the window, which either would add millions for.
  assert.equal(window.serving, 1_000_600);
  assert.match(window.profile, /^part: 2$/m);
  assert.match(window.profile, /^thread: 1$/m);
  assert.deepEqual([window.others, window.threads], [243, 1]);
  assert.ok(window.seconds > 0 && window.seconds < 30, `${window.seconds} s`);
  // The stand-in's own account: the two dumps, and what was left when it was stopped.
  assert.deepEqual(parts, [
    { requests: 240, opened: 1, closed: 0, mostInARead: 1 },
    { requests: 1000, opened: 0, closed: 0, mostInARead: 1 },
    { requests: 0, opened: 0, closed: 1, mostInARead: 0 },
  ]);
  // Held to the CPU asked for, under callgrind with a file a thread, with the allocator's settings.
  assert.equal(taskset, "-c 3\n");
  assert.deepEqual(started.options.filter((/** @type {string} */ option) => !option.startsWith("--callgrind-out-file=")), ["--tool=callgrind", "--separate-threads=yes", "--compress-strings=no", "--compress-pos=no"]);
  assert.equal(started.configuration, "api");
  assert.equal(started.PROBE_IDLE_MEMORY, null);
  assert.deepEqual([started.LD_PRELOAD, started.MALLOC_CONF, started.PROBE_ALLOCATOR], ["libjemalloc.so.2", "background_thread:false,tcache_max:524288", "jemalloc"]);
});

test("only counted reset probes disable page decay", { skip }, async (t) => {
  const out = mkdtempSync(join(tmpdir(), "reset-answer-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const normal = "background_thread:false,tcache_max:524288";
  for (const [name, options, expected] of [
    ["body-reset-own", ["--reps", "1"], normal + ",dirty_decay_ms:-1,muzzy_decay_ms:-1"],
    ["body-reset-own", ["--allocations"], normal + ",dirty_decay_ms:-1,muzzy_decay_ms:-1"],
    ["body-reset-own", ["--answers", out], normal],
    ["reset-own", ["--reps", "1"], normal + ",dirty_decay_ms:-1,muzzy_decay_ms:-1"],
    ["reset-own", ["--allocations"], normal + ",dirty_decay_ms:-1,muzzy_decay_ms:-1"],
    ["reset-own", ["--answers", out], normal],
  ]) {
    const run = await running("count.mjs", ["--cases", name, ...options], { STAND_IN_NO_OWN: "1" }, { capability: "without" });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(run.mallocConf, expected);
  }
});

test("json-value alone is counted with a larger thread cache, which jemalloc must accept", { skip }, async (t) => {
  assert.deepEqual(Object.keys(cases).filter((name) => cases[name]?.wideCache), ["json-value"]);
  const out = mkdtempSync(join(tmpdir(), "json-value-answer-"));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  const normal = "background_thread:false,tcache_max:524288";
  for (const [name, options, expected] of /** @type {[string, string[], string][]} */ ([
    ["json-value", ["--reps", "1"], normal + ",abort_conf:true,tcache_nslots_small_min:1024,tcache_nslots_small_max:1024"],
    ["json-value", ["--allocations"], normal + ",abort_conf:true,tcache_nslots_small_min:1024,tcache_nslots_small_max:1024"],
    ["json-value", ["--answers", out], normal],
    ["post", ["--reps", "1"], normal],
  ])) {
    const run = await running("count.mjs", ["--cases", name, ...options]);
    assert.equal(run.status, 0, run.stderr);
    assert.equal(run.mallocConf, expected, `${name} ${options[0]}`);
  }
});

test("a gated body-reset dump disables page decay without inheriting the byte hook", { skip }, async () => {
  for (const options of [["--reps", "1"], ["--allocations"]]) {
    const run = await running("count.mjs", ["--cases", "body-reset-own", "--json", ...options], {
      STAND_IN_BODY_RESET: "1", STAND_IN_REFUSE_BYTE_PROBE: "1", PROBE_REQUESTED_BYTES: "must-not-be-inherited",
    }, { capability: "with", timeout: 35_000 });
    assert.ifError(run.error);
    assert.equal(run.byteObserver, false);
    assert.equal(run.mallocConf, "background_thread:false,tcache_max:524288,dirty_decay_ms:-1,muzzy_decay_ms:-1");
    assert.equal(run.status, 0, run.stderr);
    const receipt = JSON.parse(run.stdout);
    const window = options[0] === "--allocations" ? receipt : receipt.windows[0];
    assert.equal(receipt.case, "body-reset-own");
    assert.equal(receipt.requests, 1000);
    assert.deepEqual(window.resetReads, { case: "body-reset-own", port: run.port,
      ...resetPlan(run.port), connections: WARM + receipt.requests });
    assert.deepEqual(window.watchFrees, { warm: WARM, counted: receipt.requests });
    assert.ok(!Object.hasOwn(window, "requestedBytes"));
  }
});

test("turnover counts one opened and closed connection per request and keeps warm-up outside the window", { skip }, async () => {
  const { window, started, parts, waits, connections } = await counting("switch-own", 1);
  assert.equal(started.configuration, "switch");
  assert.equal(started.PROBE_OWN_HTTP1, "1");
  assert.equal(window.serving, 110_001_000_600);
  assert.deepEqual([window.others, window.threads], [100_243, 1]);
  assert.deepEqual(window.watchFrees, { warm: 240, counted: 1000 });
  assert.equal(waits.length, 2);
  assert.ok(waits.every((wait) => wait >= 1_200), `turnover dump waits: ${waits} ms`);
  assert.deepEqual(parts, [
    { requests: 240, opened: 240, closed: 240, mostInARead: 1 },
    { requests: 1000, opened: 1000, closed: 1000, mostInARead: 1 },
    { requests: 0, opened: 0, closed: 0, mostInARead: 0 },
  ]);
  assert.deepEqual(connections, Array.from({ length: 1240 }, () => [sent("switch-own", Number(started.port))]));
});

for (const [phase, why] of /** @type {const} */ ([
  ["warm", /warm-up 0 \(profiles: 0\), expected 240 \(profiles: 1\); counted 1240 \(profiles: 1\), expected 1000 \(profiles: 1\)/],
  ["counted", /warm-up 240 \(profiles: 1\), expected 240 \(profiles: 1\); counted 0 \(profiles: 0\), expected 1000 \(profiles: 1\)/],
])) {
  test(`turnover refuses a late ${phase} sweep in either kind of reading`, { skip }, async () => {
    for (const options of [["--reps", "1"], ["--allocations"]]) {
      const run = await running("count.mjs", ["--cases", "close", "--json", ...options], { STAND_IN_DELAY_WATCHES: phase });
      assert.equal(run.status, 1, run.stderr || run.stdout);
      assert.match(run.stderr, why);
      assert.equal(run.stdout, "");
    }
  });
}

test("turnover refuses a short warm-up proof even when the counted total matches", { skip }, async () => {
  await assert.rejects(counting("close", 1, { STAND_IN_WATCH_PROFILE: "short warm" }),
    /warm-up 239 \(profiles: 1\), expected 240 \(profiles: 1\); counted 1000 \(profiles: 1\), expected 1000 \(profiles: 1\)/);
});

test("turnover does not count another function's free on another thread as a clock free", { skip }, async () => {
  const { window } = await counting("close", 1, { STAND_IN_WATCH_PROFILE: "unrelated thread", STAND_IN_THIRD: "50000" });
  assert.deepEqual(window.watchFrees, { warm: 240, counted: 1000 });
});

test("turnover refuses matching frees split across two non-serving profiles", { skip }, async () => {
  await assert.rejects(counting("close", 1, { STAND_IN_WATCH_PROFILE: "split", STAND_IN_THIRD: "50000" }),
    /warm-up 240 \(profiles: 1\), expected 240 \(profiles: 1\); counted 1000 \(profiles: 2\), expected 1000 \(profiles: 1\)/);
});

test("turnover refuses matching frees from a different thread in the counted dump", { skip }, async () => {
  await assert.rejects(counting("close", 1, { STAND_IN_WATCH_PROFILE: "moved" }),
    /matched thread IDs: warm-up 2, counted 3; expected the same thread/);
});

test("turnover counts a different kind of free from a clock function and refuses the excess", { skip }, async () => {
  await assert.rejects(counting("close", 1, { STAND_IN_WATCH_PROFILE: "clock lookalike" }),
    /warm-up 240 \(profiles: 1\), expected 240 \(profiles: 1\); counted 1001 \(profiles: 1\), expected 1000 \(profiles: 1\)/);
});

test("manual counters continue after turnover failures and report them after the remaining cases", { skip }, async () => {
  for (const options of [["--reps", "1"], ["--allocations"]]) {
    const run = await running("count.mjs", ["--cases", "close,get,switch", "--json", ...options], { STAND_IN_BAD_TURNOVER: "1" });
    assert.equal(run.status, 1, run.stderr);
    assert.equal(JSON.parse(run.stdout).case, "get");
    assert.match(run.stderr, /turnover (instruction|allocation) counts failed:\nclose:.*\n[\s\S]*\nswitch:/);
  }
});

test("the kit lists Python for both the byte diagnostic and its Linux tests", () => {
  const guide = readFileSync(join(kit, "README.md"), "utf8").replaceAll("\r\n", "\n");
  for (const section of [guide.split("## Which tool")[0], guide.split("## Tests\n")[1]]) {
    assert.match(section.replace(/\s+/g, " "), /(?:byte|allocator)[^.]*Python 3|Python 3[^.]*byte/i);
  }
});

test("incomplete byte results refuse both comparisons without losing later windows", { skip }, async t => {
  const stand = standIns();
  t.after(stand.remove);
  const head = join(stand.directory, "head");
  writeFileSync(head, "different");
  for (const binary of [stand.probe, head]) writeFileSync(`${binary}.own-http1`, "with\n");
  const answer = "a".repeat(64);
  const bytes = { requested: 96, usable: 128 };
  const results = {
    get: { bytes: { requested: 96 } },
    post: { bytes: { requested: 96, usable: 64 }, answer },
    "get-browser": { bytes },
    "post-absolute": { bytes, answer: "z".repeat(64) },
    "get-10-own": { bytes: { ...bytes, requested: -1 }, answer },
    json: { bytes: { ...bytes, usable: 128.5 }, answer },
  };
  writeFileSync(join(stand.directory, "python3"), `#!/bin/sh
case "\${12}" in
${Object.entries(results).map(([name, result]) => `  ${name}) echo '${JSON.stringify(result)}' ;;`).join("\n")}
  static-range) echo '{"bytes":' ;;
  static-stale-range) echo '${JSON.stringify({ bytes, answer })}' ;;
esac
`, { mode: 0o755 });
  const run = spawnSync(process.execPath, [join(kit, "bytes.mjs"), stand.probe, head, "3"], { env: stand.env, encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout.match(/no comparable figures/g)?.length, 14, run.stdout);
  assert.equal(run.stdout.match(/unavailable:/g)?.length, 28);
  assert.match(run.stdout, /\| `static-stale-range` \| 96 \| 96 \| 0 \| 128 \| 128 \| 0 \|/);
});

test("byte comparisons require canonical integers and unique fields before rounding or key loss", { skip }, t => {
  const stand = standIns();
  t.after(stand.remove);
  const head = join(stand.directory, "head");
  writeFileSync(head, "different");
  for (const binary of [stand.probe, head]) writeFileSync(`${binary}.own-http1`, "with\n");
  const answer = "a".repeat(64);
  writeFileSync(join(stand.directory, "python3"), `#!/bin/sh
case "\${12}" in
  get) bytes='"requested":1e-400,"usable":128' ;;
  post) bytes='"requested":96.0000000000000001,"usable":128' ;;
  get-browser) bytes='"requested":-1,"requested":96,"usable":128' ;;
  post-absolute) bytes='"requested":96,"usable":1.28e2' ;;
  get-10-own) bytes='"requested":96,"usable":0,"usable":128' ;;
  json) bytes='"requested":-0,"usable":128' ;;
  static-range) bytes='"requested":96,"usable":128.0000000000000001' ;;
  static-stale-range) bytes='"requested":0,"usable":128' ;;
esac
echo '{"bytes":{'"$bytes"'},"answer":"${answer}"}'
`, { mode: 0o755 });
  const run = spawnSync(process.execPath, [join(kit, "bytes.mjs"), stand.probe, head, "3"], { env: stand.env, encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout.match(/no comparable figures/g)?.length, 14, run.stdout);
  assert.equal(run.stdout.match(/unavailable: invalid window result/g)?.length, 28);
  assert.match(run.stdout, /\| `static-stale-range` \| 0 \| 0 \| 0 \| 128 \| 128 \| 0 \|/);
});

test("separate byte windows read the probe's counter file; their failure leaves gated output and status alone", { skip }, async t => {
  const stand = standIns();
  t.after(stand.remove);
  const base = stand.probe, head = join(stand.directory, "head");
  writeFileSync(head, readFileSync(base, "utf8") + "# distinct build\n", { mode: 0o755 });
  for (const probe of [base, head]) writeFileSync(`${probe}.own-http1`, "with\n");
  const port = String(await free());
  const report = (/** @type {Record<string, string>} */ env) => spawnSync(process.execPath,
    [join(kit, "bytes.mjs"), base, head, "3", port], { env: { ...stand.env, ...env }, encoding: "utf8" });
  const positive = report({});
  assert.equal(positive.status, 0, positive.stderr);
  const names = ["get", "post", "get-browser", "post-absolute", "get-10-own", "json", "static-range", "static-stale-range"];
  for (const name of names) {
    const cells = name.startsWith("static-") ? "112 | 112 | 0 | 160 | 160 | 0" : "96 | 96 | 0 | 128 | 128 | 0";
    assert.ok(positive.stdout.includes(`| \`${name}\` | ${cells} |`), positive.stdout);
  }
  const mismatch = report({ STAND_IN_OTHER_MALLOCS: "2000" });
  assert.equal(mismatch.status, 0, mismatch.stderr);
  assert.equal(mismatch.stdout.match(/unavailable: observer and profile call totals differ/g)?.length, 8, mismatch.stdout);
  assert.equal(mismatch.stdout.match(/no comparable figures/g)?.length, 4);
  const fault = { STAND_IN_REFUSE_BYTE_PROBE: "1", PROBE_REQUESTED_BYTES: "must-not-be-inherited" };
  const failed = report(fault);
  assert.equal(failed.status, 0, failed.stderr);
  assert.equal(failed.stdout.match(/no comparable figures/g)?.length, names.length * 2);
  assert.doesNotMatch(failed.stdout, /\| 0 \|/);
  // A stand-in that refuses whenever the hook is requested must still produce the exact
  // ordinary JSON, or the original gated refusal when its allocation profile is bad.
  for (const bad of [false, true]) {
    const options = ["--allocations", "--json", "--cases", "get"];
    const env = bad ? { STAND_IN_FEWER_MALLOCS: "1" } : {};
    const plain = await running("count.mjs", options, env);
    const checked = await running("count.mjs", options, { ...env, ...fault });
    assert.equal(plain.status, bad ? 1 : 0, plain.stderr);
    assert.equal(checked.byteObserver, false, "the allocation window requested the byte hook");
    assert.deepEqual([checked.status, checked.stdout, checked.stderr], [plain.status, plain.stdout, plain.stderr]);
    if (!bad) assert.doesNotMatch(checked.stdout, /requestedBytes|usableBytes/);
  }
  const instruction = await running("count.mjs", ["--reps", "1", "--json", "--cases", "get"], fault);
  assert.equal(instruction.byteObserver, false, "the instruction window requested the byte hook");
  assert.equal(instruction.status, 0, instruction.stderr);
  assert.equal(instruction.stderr, "");
  const { kind, counts, windows: [{ seconds, ...window }] } = JSON.parse(instruction.stdout);
  assert.equal(kind, "instructions");
  assert.deepEqual(counts, [1001]);
  assert.deepEqual(window, { instructions: 1_000_600, others: 243, threads: 1 });
  assert.ok(seconds > 0);
});

// The longest a run with a stalled window may take: its 15 s deadline, then every other case's own
// reading, which took 5 to 9 s more on the machines it was seen on.
const STALLED = 60_000;

/** @param {import("node:test").TestContext} t */
function stalledByteWindow(t) {
  const stand = standIns();
  t.after(stand.remove);
  writeFileSync(`${stand.probe}.own-http1`, "with\n");
  // Stall only the first window. The helper ignores TERM, but has its own bound if the test fails,
  // past STALLED: a helper that ended by itself would read as one the deadline killed.
  writeFileSync(join(stand.directory, "taskset"), `#!/bin/sh
if [ ! -e "$STAND_IN/first" ]; then
  : > "$STAND_IN/first"
  exec "$FIXTURE_NODE" "$STAND_IN/term-resistant.mjs"
fi
shift 2
exec "$@"
`);
  writeFileSync(join(stand.directory, "term-resistant.mjs"), `
import { writeFileSync } from "node:fs";
process.on("SIGTERM", () => {});
setTimeout(() => process.exit(0), ${STALLED + 30_000});
writeFileSync(process.env.STAND_IN + "/helper-pid", String(process.pid));
`);
  return { ...stand, env: { ...stand.env, FIXTURE_NODE: process.execPath }, helperPid: join(stand.directory, "helper-pid") };
}

/** @param {string} file */
async function waitForPid(file, limit = performance.now() + 5000) {
  // The helper creates the file before writing its PID.
  while (performance.now() < limit) {
    if (existsSync(file)) {
      const pid = readFileSync(file, "utf8").trim();
      if (/^[1-9]\d*$/.test(pid)) return pid;
    }
    await sleep(10);
  }
  assert.fail("the byte helper did not publish a valid PID before the deadline");
}

/** @param {string} file */
function assertHelperStopped(file) {
  const pid = readFileSync(file, "utf8");
  assert.match(pid, /^[1-9]\d*$/);
  assert.throws(() => readFileSync(`/proc/${pid}/stat`), { code: "ENOENT" });
}

test("the byte deadline kills a TERM-resistant helper when its window stalls", { skip }, async t => {
  const stand = stalledByteWindow(t);
  const run = spawnSync(process.execPath, [join(kit, "bytes.mjs"), stand.probe, stand.probe, "3", String(await free())], {
    env: stand.env, encoding: "utf8", timeout: STALLED,
  });
  assert.ifError(run.error);
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stdout, /\| `get` \| unavailable: window failed or timed out \| unavailable: window failed or timed out \|/);
  assert.match(run.stdout, /\| `post` \| 96 \| 128 \|/);
  assertHelperStopped(stand.helperPid);
});

// Only the first supervisor watches the cue. It runs the real window on its
// main thread and signals itself, never a PID looked up by the test.
/** @param {ReturnType<typeof standIns>} stand @param {string} action @param {string} [report] */
async function controlledWindow(stand, action, report = "bytes.mjs") {
  const fixture = join(stand.directory, "supervisor.py");
  writeFileSync(fixture, `
import os, runpy, signal, sys, threading, time

def on_cue():
    while not os.path.exists(os.path.join(os.environ["STAND_IN"], "cue")):
        time.sleep(0.01)
    action = os.environ["SUPERVISOR_ACTION"]
    if action == "exit":
        os._exit(0)
    signal.raise_signal(getattr(signal, action))

threading.Thread(target=on_cue, daemon=True).start()
sys.argv.pop(0)
runpy.run_path(sys.argv[0], run_name="__main__")
`);
  // Observe the actual exit in the supervisor's parent. A refused
  // window alone cannot distinguish the requested death from a timeout.
  const observer = join(stand.directory, "observe.mjs");
  writeFileSync(observer, `
import commands from "node:child_process";
import { renameSync, writeFileSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
const start = performance.now();
const spawn = commands.spawn;
commands.spawn = (command, args, options) => {
  commands.spawn = spawn;
  syncBuiltinESMExports();
  // The syscall report starts Python through taskset.
  args.splice(args.indexOf("-I") + 1, 0, ${JSON.stringify(fixture)});
  const child = spawn(command, args, options);
  child.once("exit", (code, signal) => {
    const elapsed = performance.now() - start;
    // Renamed into place, so the test never reads a partly written record.
    writeFileSync(process.env.STAND_IN + "/exit.part", JSON.stringify({ pid: child.pid, code, signal, elapsed, at: Date.now() }));
    renameSync(process.env.STAND_IN + "/exit.part", process.env.STAND_IN + "/exit.json");
  });
  return child;
};
syncBuiltinESMExports();
`);
  return spawn(process.execPath, ["--import", pathToFileURL(observer).href, join(kit, report), stand.probe, stand.probe, "3", String(await free())], {
    env: { ...stand.env, SUPERVISOR_ACTION: action }, stdio: ["ignore", "pipe", "inherit"],
  });
}

/** @param {string} pid @returns {string | undefined} the state of a process that is still running */
function liveState(pid) {
  // An outer subreaper can retain a dead orphan until it calls wait().
  let stat;
  try {
    stat = readFileSync(`/proc/${pid}/stat`, "utf8");
  } catch (error) {
    if (["ENOENT", "ESRCH"].includes(/** @type {NodeJS.ErrnoException} */ (error).code ?? "")) return undefined;
    throw error;
  }
  const state = stat[stat.lastIndexOf(")") + 2];
  return state === "Z" || state === "X" ? undefined : state;
}

// Supervisor death must stop its window promptly. The grace runs from the
// supervisor's recorded exit and ends long before the stalled helper's own
// exit. Termination counts only when it is seen before the grace ends,
// so a late poll cannot accept a window that merely outlived the supervisor.
/** @param {string[]} pids @param {number} died wall-clock exit time @param {number} grace */
async function assertTerminatedWithin(pids, died, grace) {
  const limit = died + grace;
  for (;;) {
    const alive = pids.map(pid => [pid, liveState(pid)]).filter(([, state]) => state);
    const seen = Date.now();
    assert.ok(seen <= limit, `${alive.length ? `surviving ${alive.map(([pid, state]) => `PID ${pid} (state ${state})`).join(", ")}` : "termination not seen"} ${grace} ms after the supervisor died`);
    if (!alive.length) return;
    await sleep(10);
  }
}

/** @param {string} pid */
const parentPid = pid => readFileSync(`/proc/${pid}/status`, "utf8").match(/^PPid:\s+(\d+)$/m)?.[1] ?? "";

/** @param {ReturnType<typeof standIns>} stand @param {string} owner @param {string} death @param {string[]} children */
async function checkSupervisorDeath(stand, owner, death, children) {
  writeFileSync(join(stand.directory, "cue"), "");
  const exit = join(stand.directory, "exit.json");
  const observed = performance.now() + 10_000;
  while (!existsSync(exit) && performance.now() < observed) await sleep(10);
  const { pid, code, signal, elapsed, at } = stand.notes("exit.json");
  assert.equal(pid, Number(owner));
  assert.deepEqual([code, signal], death === "exit" ? [0, null] : [null, death]);
  assert.ok(elapsed < 10_000, `supervisor exited after ${elapsed} ms, too close to the window deadline`);
  await assertTerminatedWithin(children, at, 5000);
}

/** @param {import("node:test").TestContext} t */
function stalledTrace(t) {
  const stand = standIns();
  t.after(stand.remove);
  writeFileSync(`${stand.probe}.own-http1`, "with\n");
  // Hold only the first real trace, well beyond the observation grace.
  writeFileSync(stand.probe, `#!/usr/bin/env python3
import json, os, signal
signal.alarm(30)
if not os.path.exists(__file__ + ".ids"):
    tracer = next(line.split()[1] for line in open("/proc/self/status") if line.startswith("TracerPid:"))
    with open(__file__ + ".tmp", "w") as out:
        json.dump([str(os.getpid()), tracer], out)
    os.rename(__file__ + ".tmp", __file__ + ".ids")
    signal.pause()
`);
  return { ...stand, env: { ...stand.env, TMPDIR: stand.directory } };
}

/** @param {ReturnType<typeof standIns>} stand @param {number | undefined} driver */
async function traceProcesses(stand, driver) {
  const limit = performance.now() + 5000;
  while (!existsSync(stand.probe + ".ids") && performance.now() < limit) await sleep(10);
  const [probe, tracer] = stand.notes("probe.ids");
  assert.ok(Number(tracer) > 1);
  const owner = parentPid(tracer);
  assert.equal(parentPid(owner), String(driver));
  return { owner, tracer, probe };
}

test("syscall supervisor death before attach stops the stopped child and closes stderr", { skip }, t => {
  const stand = standIns();
  t.after(stand.remove);
  // Hold strace between the initial child stop and attaching with EXITKILL.
  writeFileSync(join(stand.directory, "strace"), `#!/usr/bin/env python3
import os, signal, sys
child = os.fork()
if not child:
    os.kill(os.getpid(), signal.SIGSTOP)
    os._exit(1)
_, status = os.waitpid(child, os.WUNTRACED)
assert os.WSTOPSIG(status) == signal.SIGSTOP
print(os.getpid(), child, file=sys.stderr, flush=True)
signal.pause()
`, { mode: 0o755 });
  // An outer subreaper can clean up even a permanently stopped orphan on
  // failure. Only signal direct children, never IDs from the fixture's output.
  const result = spawnSync("python3", ["-I", "-c", `
import ctypes, os, select, signal, subprocess, sys
assert ctypes.CDLL(None).prctl(36, 1, 0, 0, 0) == 0  # PR_SET_CHILD_SUBREAPER
owner = subprocess.Popen([sys.executable, "-I", sys.argv[1], "unused", "probe"],
                         stdin=subprocess.PIPE, stderr=subprocess.PIPE)
try:
    assert select.select([owner.stderr], [], [], 5)[0]
    tracer, child = map(int, owner.stderr.readline().split())
    assert "TracerPid:\\t0\\n" in open(f"/proc/{child}/status").read()
    owner.kill()
    assert owner.wait(timeout=5) == -signal.SIGKILL
    # Node's close event also needs EOF, not just the supervisor's exit.
    assert select.select([owner.stderr], [], [], 5)[0], "orphan still holds stderr"
    assert not owner.stderr.read(1)
    assert os.waitpid(tracer, 0)[1] == signal.SIGKILL
    assert os.waitpid(child, 0)[1] == signal.SIGKILL
finally:
    while True:
        children = open("/proc/thread-self/children").read().split()
        if not children:
            break
        for pid in children:
            os.kill(int(pid), signal.SIGKILL)
        os.wait()
`, join(kit, "trace-probe.py")], { env: stand.env, encoding: "utf8", timeout: 20_000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
});

test("the syscall guard signals only a group it leads, on a Unix socket", { skip }, async () => {
  // A harness in its own session stands for whoever might run the guard
  // directly: refusals must leave it alive, and only its own group is at risk.
  const run = spawn("python3", ["-I", "-c", `
import os, signal, socket, subprocess, sys
def pair():
    held, peer = socket.socketpair()
    held.settimeout(5)
    return held, peer
def guard(stdin, own):
    return subprocess.Popen([sys.executable, "-I", sys.argv[1], "--guard"], stdin=stdin,
                            start_new_session=own).wait(timeout=5)
assert os.getpgrp() == os.getpid()
for own in (False, True):
    assert guard(subprocess.DEVNULL, own) == 1
    with socket.socket() as foreign:
        assert guard(foreign, own) == 1
# Inherited group, end of the run: an unchecked guard kills this harness.
held, peer = pair()
with peer:
    proc = subprocess.Popen([sys.executable, "-I", sys.argv[1], "--guard"], stdin=peer)
assert held.recv(1) == b""
held.close()
assert proc.wait(timeout=5) == 1
held, peer = pair()
with held:
    with peer:
        proc = subprocess.Popen([sys.executable, "-I", sys.argv[1], "--guard"], stdin=peer,
                                start_new_session=True)
    assert held.recv(1) == b"r"
    held.sendall(b"d")
    assert proc.wait(timeout=5) == 0
held, peer = pair()
with peer:
    proc = subprocess.Popen([sys.executable, "-I", sys.argv[1], "--guard"], stdin=peer,
                            start_new_session=True)
assert held.recv(1) == b"r"
held.close()
assert proc.wait(timeout=5) == -signal.SIGKILL
print("alive")
`, join(kit, "trace-probe.py")], { detached: true, stdio: ["ignore", "pipe", "pipe"] });
  let out = "";
  run.stdout.setEncoding("utf8").on("data", text => { out += text; });
  run.stderr.setEncoding("utf8").on("data", text => { out += text; });
  const [status, signal] = await once(run, "close");
  assert.deepEqual([status, signal], [0, null], out);
  assert.equal(out, "alive\n");
});

const skipTrace = skip || spawnSync("strace", ["-f", "-q", "--kill-on-exit", "-o", "/dev/null", "true"]).status !== 0;
for (const death of /** @type {const} */ (["SIGKILL", "SIGTERM"])) {
  test(`syscall Node driver ${death} stops the supervisor, tracer and probe`, { skip: skipTrace }, async t => {
    const stand = stalledTrace(t);
    const run = spawn(process.execPath, [join(kit, "syscalls.mjs"), stand.probe, stand.probe, "3", String(await free())], {
      env: stand.env, stdio: "ignore",
    });
    const ended = once(run, "exit").then(status => ({ status, at: Date.now() }));
    try {
      const { owner, tracer, probe } = await traceProcesses(stand, run.pid);
      const sent = Date.now();
      assert.ok(run.kill(death)); // Our direct child, not a sampled PID.
      const { status, at } = await ended;
      assert.deepEqual(status, death === "SIGTERM" ? [143, null] : [null, death]);
      assert.ok(at - sent < 5000);
      await assertTerminatedWithin([owner, tracer, probe], at, 5000);
    } finally {
      if (run.exitCode === null && run.signalCode === null) run.kill("SIGKILL");
      await ended;
    }
  });
}

for (const death of /** @type {const} */ (["SIGKILL", "SIGTERM", "exit"])) {
  test(`syscall supervisor ${death} leaves neither tracer nor probe alive and refuses the window`, { skip: skipTrace }, async t => {
    const stand = stalledTrace(t);
    const run = await controlledWindow(stand, death, "syscalls.mjs");
    const ended = once(run, "close");
    let stdout = "";
    run.stdout.setEncoding("utf8").on("data", text => { stdout += text; });
    try {
      const { owner, tracer, probe } = await traceProcesses(stand, run.pid);
      await checkSupervisorDeath(stand, owner, death, [tracer, probe]);
      assert.deepEqual(await ended, [0, null]);
      assert.match(stdout, /\| observed \| `get` \| unavailable /);
      assert.match(stdout, /\| observed \| `post` \|/);
    } finally {
      if (run.exitCode === null && run.signalCode === null) run.kill("SIGTERM");
      await ended;
    }
  });

  test(`byte supervisor ${death} leaves neither driver nor probe alive and refuses the window`, { skip }, async t => {
    const stand = stalledByteWindow(t);
    const run = await controlledWindow(stand, death);
    const ended = once(run, "close");
    let stdout = "";
    run.stdout.setEncoding("utf8").on("data", text => { stdout += text; });
    try {
      const probe = await waitForPid(stand.helperPid);
      const driver = parentPid(probe);
      const owner = parentPid(driver);
      assert.equal(parentPid(owner), String(run.pid));
      await checkSupervisorDeath(stand, owner, death, [driver, probe]);
      assert.deepEqual(await ended, [0, null]);
      assert.match(stdout, /\| `get` \| unavailable: [a-z ]+ \| unavailable: [a-z ]+ \|/);
      assert.match(stdout, /\| `post` \| 96 \| 128 \|/);
    } finally {
      if (run.exitCode === null && run.signalCode === null) run.kill("SIGTERM");
      await ended;
    }
  });
}

test("the byte deadline also bounds a stopped Python supervisor and reaps the window before continuing", { skip }, async t => {
  const stand = stalledByteWindow(t);
  const run = await controlledWindow(stand, "SIGSTOP");
  const ended = once(run, "close");
  let stdout = "";
  run.stdout.setEncoding("utf8").on("data", text => { stdout += text; });
  const children = (/** @type {number|string} */ pid) => readFileSync(`/proc/${pid}/task/${pid}/children`, "utf8").trim();
  try {
    const started = performance.now();
    const probe = await waitForPid(stand.helperPid, started + 5000);
    const supervisor = children(run.pid);
    assert.match(supervisor, /^[1-9]\d*$/);
    const driver = children(supervisor);
    assert.match(driver, /^[1-9]\d*$/);
    assert.equal(children(driver), probe);
    writeFileSync(join(stand.directory, "cue"), "");
    const stopped = () => /^State:\s+T /m.test(readFileSync(`/proc/${supervisor}/status`, "utf8"));
    while (!stopped() && performance.now() - started < 10_000) await sleep(10);
    assert.ok(stopped(), "supervisor did not stop before the deadline");
    while (!stdout.includes("| `get` |") && performance.now() - started < 17_500) await sleep(50);
    assert.match(stdout, /\| `get` \| unavailable: window failed or timed out/);
    for (const pid of [supervisor, driver]) assert.ok(!existsSync(`/proc/${pid}`));
    assertHelperStopped(stand.helperPid);
    assert.deepEqual(await ended, [0, null]);
    assert.match(stdout, /\| `post` \| 96 \| 128 \|/);
  } finally {
    if (run.exitCode === null && run.signalCode === null) run.kill("SIGTERM");
    await ended;
  }
});

test("an unresponsive supervisor cannot ignore byte report interruption", { skip }, async t => {
  const stand = stalledByteWindow(t);
  writeFileSync(join(stand.directory, "python3"), `#!/bin/sh
exec "$FIXTURE_NODE" "$STAND_IN/term-resistant.mjs"
`, { mode: 0o755 });
  const run = spawn(process.execPath, [join(kit, "bytes.mjs"), stand.probe, stand.probe, "3"], {
    env: stand.env, stdio: "ignore",
  });
  const ended = once(run, "close");
  try {
    await waitForPid(stand.helperPid);
    const start = performance.now();
    assert.ok(run.kill("SIGTERM"));
    assert.deepEqual(await ended, [143, null]);
    assert.ok(performance.now() - start < 3000);
    assertHelperStopped(stand.helperPid);
  } finally {
    if (run.exitCode === null && run.signalCode === null) run.kill("SIGTERM");
    await ended;
  }
});

test("interrupting the byte report kills the active group without starting another window", { skip }, async t => {
  const stand = stalledByteWindow(t);
  const python = spawnSync("python3", ["-I", "-c", "import sys; print(sys.executable)"], { encoding: "utf8" });
  assert.equal(python.status, 0, python.stderr);
  symlinkSync(python.stdout.trim(), join(stand.directory, "python3"));
  const run = spawn(process.execPath, [join(kit, "bytes.mjs"), stand.probe, stand.probe, "3", String(await free())], {
    env: { ...stand.env, PATH: stand.directory, TMPDIR: stand.directory }, stdio: ["ignore", "pipe", "inherit"], timeout: STALLED,
  });
  const ended = once(run, "close");
  let stdout = "";
  run.stdout.setEncoding("utf8").on("data", text => { stdout += text; });
  try {
    await waitForPid(stand.helperPid);
    assert.ok(run.kill("SIGTERM"));
    assert.deepEqual(await ended, [143, null]);
    assert.doesNotMatch(stdout, /\| `(?:get|post)` \|/);
    assertHelperStopped(stand.helperPid);
    assert.ok(!readdirSync(stand.directory).some(name => name.startsWith("request-cost-bytes-")));
  } finally {
    if (run.exitCode === null && run.signalCode === null) run.kill("SIGTERM");
    await ended;
  }
});

test("turnover figures include the other threads' instructions, allocations and frees", { skip }, async () => {
  const asked = { STAND_IN_THIRD: "50000" };
  const run = await running("count.mjs", ["--cases", "close", "--json", "--reps", "1"], asked);
  assert.equal(run.status, 0, run.stderr);
  const { windows: [{ instructions, serving, others, threads, watchFrees }], counts, median } = JSON.parse(run.stdout);
  assert.deepEqual([instructions, serving, others, threads], [110_001_150_843, 110_001_000_600, 150_243, 2]);
  assert.deepEqual(watchFrees, { warm: 240, counted: 1000 });
  assert.deepEqual([counts, median], [[110_001_151], 110_001_151]);

  const calls = await running("count.mjs", ["--cases", "close", "--json", "--allocations"], { ...asked, STAND_IN_REQUIRE_PACE: "160" });
  assert.equal(calls.status, 0, calls.stderr);
  assert.deepEqual(JSON.parse(calls.stdout), {
    kind: "allocations", case: "close", depth: 1, requests: 1000, connection: "historical", allocations: 17_000, frees: 1000,
    calls: { malloc: 17_000, free: 1000 }, serving: { allocations: 16_000, frees: 0, calls: { malloc: 16_000 } }, others: { allocations: 1000, frees: 1000 },
    watchFrees: { warm: 240, counted: 1000 },
    watchProfiles: {
      warm: [{ thread: 2, instructions: 24_243, free: 244, watch: 240 }, { thread: 3, instructions: 50_000, free: 0, watch: 0 }],
      counted: [{ thread: 2, instructions: 100_243, free: 1000, watch: 1000 }, { thread: 3, instructions: 50_000, free: 0, watch: 0 }],
    },
    pace: { batch: 160, pauseMs: 1250 },
  });

  await assert.rejects(counting("get", 1, { ...asked, STAND_IN_OTHERS: "100243" }), /not a count: 2 other threads ran 150243 instructions/);
  await assert.rejects(counting("close", 1, { STAND_IN_THREAD: "2" }), /the probe's first thread ran 0 instructions for 1000 requests, so it did not serve them/);
});

// Observe each 1.25 s wait in the counter, before or after dump 1, without measuring network gaps.
// Shorten the waits, but leave time for the stand-in's 100 ms sweep before each dump.
const paceClock = `data:text/javascript,${encodeURIComponent(`
  import { appendFileSync, existsSync, readFileSync } from "node:fs";
  import { syncBuiltinESMExports } from "node:module";
  import { join } from "node:path";
  import timers from "node:timers/promises";
  const wait = timers.setTimeout;
  timers.setTimeout = (ms, ...args) => {
    if (ms !== 1250) return wait(ms, ...args);
    if (process.env.PACE_LOG) {
      const parts = join(process.env.STAND_IN, "parts.json");
      appendFileSync(process.env.PACE_LOG, (existsSync(parts) ? JSON.parse(readFileSync(parts)).length : 0) + "\\n");
    }
    return wait(180, ...args);
  };
  syncBuiltinESMExports();
`)}`;

test("the batch pause is absent from turnover warm-up and instructions and from kept windows", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-pace-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const log = join(directory, "waits");
  for (const name of ["close", "get", "get-handed-own"]) {
    for (const mode of ["instructions", "allocations"]) {
      writeFileSync(log, "");
      const run = await running("count.mjs", ["--cases", name, "--json", ...(mode === "allocations" ? ["--allocations"] : ["--reps", "1"])],
        { PACE_LOG: log }, { imports: [paceClock] });
      assert.equal(run.status, 0, run.stderr);
      const waits = readFileSync(log, "utf8").trim().split("\n").filter(Boolean).map(Number);
      // A turnover window settles before each dump. Only the allocation window has six pauses
      // after dump 1; both kept modes use the same send path and never wait between batches.
      const expected = name === "close" ? [0, ...Array(mode === "allocations" ? 7 : 1).fill(1)] : [];
      assert.deepEqual(waits, expected, `${name} ${mode}`);
    }
  }
});

test("a produced static allocation reading requires whole multiples on the serving and all threads", { skip }, async () => {
  const args = ["--cases", "static-range", "--json", "--allocations"];
  const whole = await running("count.mjs", args, { STAND_IN_OTHER_MALLOCS: "1000" });
  assert.equal(whole.status, 0, whole.stderr);
  const reading = JSON.parse(whole.stdout);
  assert.deepEqual(reading.calls, { malloc: 17_000 });
  assert.deepEqual(reading.serving.calls, { malloc: 16_000 });
  for (const [env, refusal] of [
    [{ STAND_IN_OTHER_MALLOCS: "1" }, /all threads malloc: 16001 calls in 1000 requests/],
    [{ STAND_IN_GROWS: "probe" }, /serving thread realloc: 1 calls in 1000 requests/],
  ]) {
    const uneven = await running("count.mjs", args, env);
    assert.equal(uneven.status, 1, uneven.stderr || uneven.stdout);
    assert.equal(uneven.stdout, "");
    assert.match(uneven.stderr, refusal);
  }
});

test("a produced turnover allocation reading requires whole multiples on all threads", { skip }, async () => {
  const args = ["--cases", "close", "--json", "--allocations"];
  const options = { imports: [paceClock] };
  const whole = await running("count.mjs", args, { STAND_IN_OTHER_MALLOCS: "1000" }, options);
  assert.equal(whole.status, 0, whole.stderr);
  const { calls, serving, watchFrees } = JSON.parse(whole.stdout);
  assert.deepEqual(calls, { malloc: 17_000, free: 1000 });
  assert.deepEqual(serving.calls, { malloc: 16_000 });
  assert.deepEqual(watchFrees, { warm: 240, counted: 1000 });
  const uneven = await running("count.mjs", args, { STAND_IN_OTHER_MALLOCS: "1" }, options);
  assert.equal(uneven.status, 1, uneven.stderr || uneven.stdout);
  assert.equal(uneven.stdout, "");
  assert.match(uneven.stderr, /all threads malloc: 16001 calls in 1000 requests/);
});

/** Seed a complete counted comparison before running just the close allocation window.
 * @param {string} at */
function seedReadings(at) {
  mkdirSync(join(at, "answers"));
  for (const name of Object.keys(cases)) {
    const file = join(at, "answers", `${name}.http`);
    const bytes = answer(name);
    writeFileSync(file, bytes);
    writeFileSync(`${file}.connection`, `historical ${createHash("sha256").update(bytes).digest("hex")}\n`);
  }
  const sweep = { watchFrees: { warm: 240, counted: 1000 }, watchProfiles: {
    warm: [{ thread: 2, instructions: 24_243, free: 240, watch: 240 }], counted: [{ thread: 2, instructions: 100_243, free: 1000, watch: 1000 }],
  } };
  for (const { file, expect } of compare.readings()) {
    const scenario = cases[expect.case];
    const turnover = scenario?.turnover;
    const frees = turnover ? 1000 : 0;
    const instructions = 1000 * expect.requests;
    const port = 8080;
    const { head, end } = scenario?.afterPost ? postReadBounds(scenario.request(port)) : { head: 0, end: 0 };
    const post = scenario?.afterPost ? { postReads: {
      case: expect.case, port, head, end, starts: Array(WARM + expect.requests).fill(0),
      ...(scenario.own && { close: POST_CLOSE_SEQUENCE, drained: WARM + expect.requests }),
    } } : {};
    const bound = (/** @type {number} */ n) => ({ armed: n, fired: scenario?.quiet ? n : 0 });
    const fin = scenario?.quiet || scenario?.replyAfterFin ? { finReply: {
      case: expect.case, port, requestBytes: scenario.request(port).length, connections: WARM + expect.requests,
      bound: { warm: bound(WARM), counted: bound(expect.requests) },
    } } : {};
    const task = (n) => ({ instructions, serving: instructions + 100_000, polls: 6 * n, armed: n, fired: n });
    const discard = scenario?.discardUpload ? { discardReads: {
      case: expect.case, port, ...discardPlan(port), connections: WARM + expect.requests,
      ...(expect.kind === "instructions" && { sequence: DISCARD_SEQUENCE, warm: task(WARM), counted: task(expect.requests) }),
    } } : {};
    const drain = scenario?.closingDrain ? { drainReads: {
      case: expect.case, port, ...closingDrainPlan(port), connections: WARM + expect.requests,
    } } : {};
    const reset = turnover === "reset" ? { resetReads: {
      case: expect.case, port, ...resetOwnPlan(port), connections: WARM + expect.requests, sequence: RESET_OWN_SEQUENCE,
    } } : scenario?.bodyReset ? { resetReads: {
      case: expect.case, port, ...resetPlan(port), connections: WARM + expect.requests,
    } } : {};
    const offer = scenario?.stalledOffer ? { offerReads: {
      case: expect.case, port, requestBytes: scenario.request(port).length, replies: 16,
      connections: WARM + expect.requests, offers: { warm: WARM, counted: expect.requests },
    } } : {};
    const feed = scenario?.configuration === "idle-feed" ? { feedClose: {
      case: expect.case, port, requestBytes: scenario.request(port).length, sequence: FEED_CLOSE_SEQUENCE,
      connections: WARM + expect.requests, released: { warm: WARM, counted: expect.requests },
    } } : {};
    const refusal = scenario?.parkedFin ? { refusalClose: {
      case: expect.case, port, end: scenario.request(port).length, close: REFUSAL_CLOSE_SEQUENCE, drained: WARM + expect.requests,
    } } : {};
    const witnesses = { ...post, ...refusal, ...feed, ...fin, ...discard, ...drain, ...reset, ...offer };
    const receipt = expect.kind === "allocations" ? { allocations: 16_000, frees, calls: { malloc: 16_000, free: frees }, ...((turnover || expect.case.startsWith("static-")) && {
      serving: { allocations: 16_000, frees: 0, calls: { malloc: 16_000 } }, others: { allocations: 0, frees },
    }), ...(turnover && { ...sweep, pace: { batch: 160, pauseMs: 1250 } }), ...witnesses } : expect.kind === "instructions" ? { counts: [1000, 1000, 1000], median: 1000, windows: Array(3).fill({
      instructions, seconds: 1, others: turnover ? 100_243 : 243, threads: 1, ...(turnover && { serving: scenario?.discardUpload ? task(expect.requests).serving : instructions - 100_243, ...sweep }), ...witnesses,
    }) } : { page: 4096, before: 4096, after: 8192, grown: 4096, bytes: 1, allocator: { live: 4096, threadNet: 0, active: 4096 }, sweepNanos: [1, 2] };
    writeFileSync(join(at, file), JSON.stringify({ ...expect, ...receipt }));
  }
}

test("the seeded retry baseline passes the comparison before a reading is lost", (t) => {
  const at = mkdtempSync(join(tmpdir(), "request-cost-seed-"));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  seedReadings(at);
  const control = compare.compare(at, at, { description: "Request path: counted" });
  assert.deepEqual([control.status, control.holds], [0, true], control.markdown);
});

for (const [growing, exhaust] of /** @type {const} */ ([["base", false], ["head", false], ["head", true]])) {
  test(`job.sh ${exhaust ? "exhausts the retry for" : "retries"} a produced turnover reading with one extra realloc on ${growing}`, { skip }, async (t) => {
    const stand = standIns();
    t.after(stand.remove);
    const builds = join(stand.directory, "builds");
    const bin = join(builds, "bin");
    mkdirSync(bin, { recursive: true });
    for (const side of ["base", "head"]) {
      mkdirSync(join(builds, side));
      writeFileSync(join(builds, side, "commit"), `${side}\n`);
      const binary = join(bin, side);
      copyFileSync(stand.probe, binary);
      if (exhaust) {
        writeFileSync(binary, `# ${side}\n`, { flag: "a" });
        writeFileSync(join(builds, side, "sha256"), `${createHash("sha256").update(readFileSync(binary)).digest("hex")}\n`);
        seedReadings(join(builds, side));
      }
    }
    const { script, options, file, expect } = compare.readings().find((reading) => reading.file === "allocations-close.json") ?? assert.fail("no close allocation reading");
    const counted = () => compare.compare(join(builds, "base"), join(builds, "head"), { description: "Request path: counted" });
    const control = exhaust ? counted() : null;
    const port = await free();
    copyFileSync(join(kit, "job.sh"), join(stand.directory, "job.sh"));
    writeFileSync(join(stand.directory, "requests.mjs"), 'export const cases = { close: { turnover: "close" } };\n');
    writeFileSync(join(stand.directory, "compare.mjs"), `console.log(${JSON.stringify([file, script, ...options].join(" "))});\n`);
    writeFileSync(join(stand.directory, "count.mjs"), `import ${JSON.stringify(paceClock)};
      process.argv.push("--port", ${JSON.stringify(String(port))}, "--cases", "close");
      await import(${JSON.stringify(new URL("count.mjs", import.meta.url).href)});\n`);
    const run = spawnSync("bash", [join(stand.directory, "job.sh"), "read", builds, "3"], {
      env: { ...stand.env, STOP_AT: String(Math.floor(Date.now() / 1000) + 60), [exhaust ? "STAND_IN_GROWS" : "STAND_IN_GROWS_ONCE"]: growing }, encoding: "utf8",
    });
    assert.equal(run.status, 0, run.stderr);
    const reason = "Error: not a count: serving thread realloc: 1 calls in 1000 requests; something in the window was not per request";
    assert.equal(readFileSync(join(builds, growing, `${file}.refused`), "utf8"), `${reason}\n`.repeat(exhaust ? 2 : 1));
    assert.match(run.stdout, new RegExp(`${growing} allocations-close\\.json, attempt 2`));
    if (control) {
      assert.deepEqual([control.status, control.holds], [0, true], control.markdown);
      assert.ok(!existsSync(join(builds, growing, file)));
      const refused = counted();
      assert.deepEqual([refused.status, refused.holds], [1, false]);
      assert.match(refused.markdown, /^\*\*Does not pass as counted:\*\* `close`'s allocations has no figure on head/m);
      assert.equal(refused.markdown.split("\n").filter((line) => line === `- \`${file}\` on head: \`${reason.slice(7)}\``).length, 2);
      assert.match(refused.markdown, /^\| `close` \| 16\.00 \| none \|.*\| no figure \|$/m);
      const unaffected = (/** @type {string} */ markdown) => markdown.split("\n").filter((line) => line.startsWith("| ") && !line.startsWith("| `close` | 16.00 |"));
      assert.deepEqual(unaffected(refused.markdown), unaffected(control.markdown));
      return;
    }
    for (const side of ["base", "head"]) {
      const receipt = readFileSync(join(builds, side, file), "utf8");
      assert.equal(compare.figure(receipt, expect)?.allocations, 16_000, receipt);
      assert.deepEqual(JSON.parse(receipt).serving.calls, { malloc: 16_000 });
      if (side !== growing) assert.ok(!existsSync(join(builds, side, `${file}.refused`)));
    }
  });
}

test("the handed GET sends one POST before both dumps and counts only GETs on that connection", { skip }, async () => {
  const { window, started, parts, connections } = await counting("get-handed-own", 1);
  assert.equal(started.PROBE_OWN_HTTP1, "1");
  assert.equal(window.serving, 1_000_600);
  assert.deepEqual(parts, [
    { requests: 241, opened: 1, closed: 0, mostInARead: 1 },
    { requests: 1000, opened: 0, closed: 0, mostInARead: 1 },
    { requests: 0, opened: 0, closed: 1, mostInARead: 0 },
  ]);
  const port = Number(started.port);
  const post = `POST /baseline11?a=1&b=2 HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Type: text/plain\r\nContent-Length: 2`;
  assert.deepEqual(connections, [[post, ...Array(1240).fill(sent("get", port))]]);
});

test("the handed case captures the GET answer, not the first POST's answer", { skip }, async (t) => {
  const answers = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(answers, { recursive: true, force: true }));
  const run = await running("count.mjs", ["--cases", "get-handed-own", "--answers", answers]);
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.own, "1");
  const post = cases.post.request(run.port).latin1Slice().split("\r\n\r\n", 1)[0];
  assert.deepEqual(run.connections, [[post, ...Array(3).fill(sent("get", run.port))]]);
  assert.equal(readFileSync(join(answers, "get-handed-own.http"), "latin1"), "HTTP/1.1 200 OK\r\ncontent-length: 1\r\ndate: -\r\n\r\n3");
});

test("the HTTP/1.0 and access-log cases count requests on one kept connection", { skip }, async () => {
  for (const name of ["get", "get-10", "get-10-own", "get-log", "get-10-log-own"]) {
    const { window, started, parts, connections } = await counting(name, 1, { PROBE_ACCESS_LOG: "ignored" });
    assert.equal(started.PROBE_OWN_HTTP1, name.endsWith("-own") ? "1" : null);
    assert.equal(started.PROBE_ACCESS_LOG, name.includes("-log") ? "1" : null);
    assert.equal(window.serving, 1_000_600);
    assert.deepEqual(parts, [
      { requests: 240, opened: 1, closed: 0, mostInARead: 1 },
      { requests: 1000, opened: 0, closed: 0, mostInARead: 1 },
      { requests: 0, opened: 0, closed: 1, mostInARead: 0 },
    ]);
    assert.deepEqual(connections, [Array(1240).fill(sent(name, Number(started.port)))]);
  }
});

test("answer captures and idle runs apply the log setting of the named case", { skip }, async (t) => {
  const answers = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(answers, { recursive: true, force: true }));
  for (const name of ["get", "get-log", "get-10-log-own"]) {
    const log = name === "get" ? null : "1";
    const capture = await running("count.mjs", ["--cases", name, "--answers", answers], { PROBE_ACCESS_LOG: "ignored" });
    assert.equal(capture.status, 0, capture.stderr);
    assert.equal(capture.accessLog, log);
    assert.equal(unexpected(name, readFileSync(join(answers, `${name}.http`))), null);
    const idle = await running("idle.mjs", ["--case", name, "--connections", "4"], { PROBE_ACCESS_LOG: "ignored" });
    assert.equal(idle.status, 0, idle.stderr);
    assert.equal(idle.accessLog, log);
  }
});

test("at a depth both the 240 and the 1,000 are written that many at a time, in whole batches", { skip }, async () => {
  const { window, parts, started } = await counting("text", 7);
  assert.equal(window.serving, 994_600);
  assert.equal(started.configuration, "pages");
  assert.deepEqual([parts[0].requests, parts[1].requests], [238, 994]);
  assert.ok(parts[0].mostInARead > 1 && parts[1].mostInARead > 1, "the requests came one at a time");
});

test("a window the first thread did not serve in is not a count", { skip }, async () => {
  await assert.rejects(counting("get", 1, { STAND_IN_THREAD: "2" }), /not a count: the probe's first thread ran 0 instructions for 1000 requests, so it did not serve them \(1 other threads ran 1000600\)/);
});

test("a window where another thread ran more than the clock's ticks is not a count", { skip }, async () => {
  await assert.rejects(counting("get", 1, { STAND_IN_OTHERS: "50000" }), /not a count: 1 other threads ran 50000 instructions in a window of \d+\.\d s, where the clock's ticks explain \d+ at most; the first thread ran 1000600/);
  // What the clock runs in the ticks a window can hold is let through, and reported.
  const { window } = await counting("get", 1, { STAND_IN_OTHERS: "600" });
  assert.deepEqual([window.serving, window.others, window.threads], [1_000_600, 600, 1]);
  // Every other thread's file is read: a third thread's work refuses the window by itself, and
  // is in the sum when the window is let through.
  await assert.rejects(counting("get", 1, { STAND_IN_THIRD: "50000" }), /not a count: 2 other threads ran 50243 instructions in a window of \d+\.\d s/);
  const three = await counting("get", 1, { STAND_IN_OTHERS: "300", STAND_IN_THIRD: "200" });
  assert.deepEqual([three.window.serving, three.window.others, three.window.threads], [1_000_600, 500, 2]);
});

test("a dump that callgrind_control did not make the probe write is an error, though the control exits 0", { skip }, async () => {
  await assert.rejects(counting("get", 1, { STAND_IN_DEAF_AFTER: "0" }), /callgrind_control did not make the probe write dump 1/);
  await assert.rejects(counting("get", 1, { STAND_IN_DEAF_AFTER: "1" }), /callgrind_control did not make the probe write dump 2/);
});

test("a run whose dumps were not written prints no figure from the dumps of the run before it", { skip }, async () => {
  // The control works for the first of two counts and reaches nothing for the second.
  const run = await running("count.mjs", ["--cases", "get", "--reps", "2"], { STAND_IN_DEAF_AFTER: "2" });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /callgrind_control did not make the probe write dump 1/);
  assert.doesNotMatch(run.stdout, /^get/m);
});

test("count.mjs prints each case's count to the nearest instruction, its window's seconds and the other threads' instructions", { skip }, async () => {
  const run = await running("count.mjs", ["--cases", "get,pipeline", "--reps", "2"]);
  assert.equal(run.status, 0, run.stderr);
  const [header, get, pipeline] = run.stdout.trimEnd().split("\n").map((line) => line.trim().split(/\s{2,}/));
  assert.deepEqual(header, ["case", "median", "least", "most", "seconds", "other threads", "counts"]);
  // 1,000,600 over 1,000 is 1,000.6: 1,001, not 1,000.
  assert.deepEqual([get?.slice(0, 4), get?.slice(5)], [["get", "1001", "1001", "1001"], ["243 in 1", "1001 1001"]]);
  assert.match(String(get?.[4]), /^\d+\.\d$/);
  assert.deepEqual(pipeline?.slice(0, 4), ["pipeline", "1001", "1001", "1001"]);
});

test("a case of an app that answers to any host starts the probe with HOSTS=*, and the others with no HOSTS whatever the caller's holds", { skip }, async () => {
  const any = await counting("unstaged-any-last", 1);
  assert.equal(any.started.HOSTS, "*");
  assert.equal(any.started.configuration, "api");
  assert.equal(any.window.serving, 1_000_600);
  const named = await counting("get", 1, { HOSTS: "shop.example" });
  assert.equal(named.started.HOSTS, null);
  const set = await counting("get-any", 1, { HOSTS: "shop.example" });
  assert.equal(set.started.HOSTS, "*");
});

test("a case with own_http1 on starts the probe with PROBE_OWN_HTTP1=1, and the others without it whatever the caller's holds", { skip }, async () => {
  const own = await counting("unstaged-any-long-own", 1);
  assert.deepEqual([own.started.PROBE_OWN_HTTP1, own.started.HOSTS, own.started.configuration], ["1", "*", "api"]);
  assert.equal(own.window.serving, 1_000_600);
  // Cases the stand-in answers, with the switch on and off.
  for (const name of ["get", "get-own", "pipeline-own", "get-any", "text", "rebuilt-json"]) {
    const { started } = await counting(name, 1, { PROBE_OWN_HTTP1: "1" });
    assert.equal(started.PROBE_OWN_HTTP1, cases[name]?.own ? "1" : null, name);
  }
});

test("switch-on counts require a probe to acknowledge the mode, not just answer HTTP", { skip }, async () => {
  const legacy = { STAND_IN_READY_MODE: "legacy" };
  const off = await running("count.mjs", ["--json", "--cases", "get"], legacy);
  assert.equal(off.status, 0, off.stderr);
  assert.match(off.stdout, /"median":1001/);
  for (const mode of ["legacy", "off"]) {
    const on = await running("count.mjs", ["--json", "--cases", "get-own"], { STAND_IN_READY_MODE: mode });
    assert.equal(on.status, 1, on.stdout);
    assert.equal(on.stdout, "");
    assert.match(on.stderr, /did not acknowledge own_http1=on/);
  }
  const wrong = await running("count.mjs", ["--json", "--cases", "get"], { STAND_IN_READY_MODE: "on" });
  assert.equal(wrong.status, 1, wrong.stdout);
  assert.match(wrong.stderr, /did not acknowledge own_http1=off/);
});

test("a probe built without the switch runs no case with own_http1 on, which each script says and goes on, exiting 0", { skip }, async () => {
  const word = "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1";
  const asked = { STAND_IN_NO_OWN: "1" };
  const record = { capability: "without" };
  const text = await running("count.mjs", ["--cases", "get-own,get", "--reps", "1"], asked, record);
  assert.equal(text.status, 0, text.stderr);
  const [, own, get] = text.stdout.trimEnd().split("\n");
  assert.equal(own, `${"get-own".padEnd(14)}not run: ${word}`);
  assert.match(String(get), /^get\s+1001\s+1001\s+1001\s/);
  // As compare.mjs reads it: the run asked for, and what the probe said, in place of a figure.
  const plan = Object.fromEntries(compare.readings().map((reading) => [reading.file, reading]));
  for (const file of ["count-get-own.json", "count-16-pipeline-own.json", "allocations-post-own.json", "idle-request-own-1.json", "idle-browser-own-1.json", "idle-silent-own-1.json"]) {
    const { script, options, expect } = /** @type {ReturnType<typeof compare.readings>[number]} */ (plan[file]);
    const run = await running(script, options, asked, record);
    assert.equal(run.status, 0, `${file}: ${run.stderr}`);
    assert.match(run.stdout, /^\{.*\}\n$/, file);
    assert.equal(compare.figure(run.stdout, expect), null, file);
    assert.equal(compare.unsupported(run.stdout, expect), word, file);
  }
  // A probe that has the switch is counted as any other.
  const has = await running("count.mjs", ["--json", "--cases", "get-own"]);
  assert.equal(has.status, 0, has.stderr);
  assert.equal(compare.figure(has.stdout, /** @type {any} */ (plan["count-get-own.json"]).expect)?.median, 1001);
  // --answers writes what the probe said in the place of the case's answer, and the other answers.
  const answers = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  try {
    const run = await running("count.mjs", ["--cases", "pipeline-own,pipeline", "--answers", answers], asked, record);
    assert.equal(run.status, 0, run.stderr);
    assert.deepEqual(readdirSync(answers).sort(), ["pipeline-own.unsupported", "pipeline.http", "pipeline.http.connection"]);
    assert.equal(readFileSync(join(answers, "pipeline-own.unsupported"), "utf8"), `${word}\n`);
  } finally {
    rmSync(answers, { recursive: true, force: true });
  }
});

test("an unexpected refusal line, status, switch request or build record fails the run", { skip }, async () => {
  const asked = { STAND_IN_NO_OWN: "1" };
  for (const [name, environment, capability] of /** @type {[string, Record<string, string>, string | undefined][]} */ ([
    ["get-own", asked, undefined],
    ["get-own", asked, "with"],
    ["get-own", { ...asked, STAND_IN_EXIT: "0" }, "without"],
    ["get-own", { ...asked, STAND_IN_EXIT: "2" }, "without"],
    ["get-own", { ...asked, STAND_IN_REFUSAL: "NO own_http1: not the refusal" }, "without"],
    ["get", { ...asked, STAND_IN_REFUSES_OFF: "1" }, "without"],
  ])) {
    const run = await running("count.mjs", ["--json", "--cases", name], environment, { capability });
    assert.equal(run.status, 1, `${name}: ${run.stdout}\n${run.stderr}`);
    assert.equal(run.stdout, "");
    assert.match(run.stderr, /the probe stopped before it was ready/);
  }
  const ready = await running("count.mjs", ["--json", "--cases", "get-own"], {}, { capability: "without" });
  assert.equal(ready.status, 1, ready.stdout);
  assert.match(ready.stderr, /said READY.*build record says without/);
});

test("a build without own HTTP/1 refuses the switch even for a feature-gated probe mode", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const name = "half-close-reply-own";
  const args = ["--cases", name, "--answers", directory];
  const asked = { STAND_IN_NO_OWN: "1" };
  const artifact = join(directory, `${name}.unsupported`);
  const refusal = await running("count.mjs", args, asked, { capability: "without" });
  assert.equal(refusal.status, 0, refusal.stderr);
  assert.equal(readFileSync(artifact, "utf8"), `${REFUSAL}\n`);
  for (const invalid of [
    { ...asked, STAND_IN_REFUSAL: "NO own_http1: different text" },
    { ...asked, STAND_IN_EXIT: "2" },
    {},
  ]) {
    const run = await running("count.mjs", args, invalid, { capability: "without" });
    assert.equal(run.status, 1, run.stdout);
    assert.equal(existsSync(artifact), false);
  }
});

test("answer digest output is opt-in and covers both the captured bytes and the exact switch refusal", { skip }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const options = ["--answers", directory, "--cases", "get,get-own"];
  const plain = await running("count.mjs", options, { STAND_IN_NO_OWN: "1" }, { capability: "without" });
  assert.equal(plain.status, 0, plain.stderr);
  assert.equal(plain.stdout, "");
  const binding = join(directory, "get.http.connection");
  const sha = () => createHash("sha256").update(readFileSync(join(directory, "get.http"))).digest("hex");
  assert.equal(readFileSync(binding, "utf8"), `historical ${sha()}\n`);
  const native = await running("count.mjs", ["--answers", directory, "--cases", "get"], { REQUEST_COST_NATIVE: "1" });
  assert.equal(native.status, 0, native.stderr);
  assert.equal(native.own, "1");
  assert.equal(readFileSync(binding, "utf8"), `native ${sha()}\n`);
  const collectionId = "11111111-1111-4111-8111-111111111111";
  const recorded = await running("count.mjs", [...options, "--answer-digests", collectionId], { STAND_IN_NO_OWN: "1" }, { capability: "without" });
  assert.equal(recorded.status, 0, recorded.stderr);
  const expected = ["get.http", "get-own.unsupported"].map((file) =>
    `${collectionId} ${file} ${createHash("sha256").update(readFileSync(join(directory, file))).digest("hex")}\n`).join("");
  assert.equal(recorded.stdout, expected);
  assert.equal(existsSync(binding), false);
});

test("a repeated answer capture clears all artifacts of selected cases before any probe starts", { skip }, async (t) => {
  const answers = mkdtempSync(join(tmpdir(), "request-cost-answers-"));
  t.after(() => rmSync(answers, { recursive: true, force: true }));
  const capture = (/** @type {string} */ names, /** @type {Record<string, string>} */ environment = {}, /** @type {string} */ capability = "with") =>
    running("count.mjs", ["--cases", names, "--answers", answers], environment, { capability });
  const files = () => readdirSync(answers).sort();
  assert.equal((await capture("get,pipeline-own,get-own")).status, 0);
  assert.deepEqual(files(), ["get-own.http", "get-own.http.connection", "get.http", "get.http.connection", "pipeline-own.http", "pipeline-own.http.connection"]);
  assert.equal((await capture("pipeline-own,get-own", { STAND_IN_NO_OWN: "1" }, "without")).status, 0);
  assert.deepEqual(files(), ["get-own.unsupported", "get.http", "get.http.connection", "pipeline-own.unsupported"]);
  assert.equal((await capture("pipeline-own")).status, 0);
  assert.deepEqual(files(), ["get-own.unsupported", "get.http", "get.http.connection", "pipeline-own.http", "pipeline-own.http.connection"]);
  // A failure at the first selected case does not leave a later case's old artifact behind.
  assert.equal((await capture("pipeline-own,get-own", { STAND_IN_NO_OWN: "1" })).status, 1);
  assert.deepEqual(files(), ["get.http", "get.http.connection"]);
});

test("count.mjs widens the case's column for a name longer than it, and keeps it 14 for the rest", { skip }, async () => {
  const run = await running("count.mjs", ["--cases", "get,unstaged-any-last", "--reps", "1"]);
  assert.equal(run.status, 0, run.stderr);
  const [header, get, last] = run.stdout.trimEnd().split("\n");
  assert.equal(header?.indexOf("median"), 19 + 4);
  assert.match(String(get), /^get {16}\s+1001\s/);
  assert.match(String(last), /^unstaged-any-last  \s+1001\s/);
  assert.equal(get?.indexOf("1001"), last?.indexOf("1001"));
  const short = await running("count.mjs", ["--cases", "get", "--reps", "1"]);
  assert.equal(short.stdout.split("\n")[0]?.indexOf("median"), 14 + 4);
});

test("count.mjs takes a depth of 240, the whole of the requests before the counted ones", { skip }, async () => {
  const run = await running("count.mjs", ["--cases", "pipeline", "--reps", "1", "--depth", "240"]);
  assert.equal(run.status, 0, run.stderr);
  // 960 are counted: 960,600 over 960.
  assert.match(run.stdout, /^pipeline\s+1001\s+1001\s+1001\s/m);
});

test("count.mjs --allocations prints calls a request, and no figure for a dump with fewer allocations than requests", { skip }, async () => {
  const run = await running("count.mjs", ["--cases", "get", "--allocations"]);
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stdout, /^get\s+16\.00\s+0\.00\s+malloc=16\.00$/m);
  const fewer = await running("count.mjs", ["--cases", "get", "--allocations"], { STAND_IN_FEWER_MALLOCS: "1" });
  assert.equal(fewer.status, 1);
  assert.match(fewer.stderr, /get: the profile holds 999 allocations for 1000 requests/);
  assert.doesNotMatch(fewer.stdout, /^get/m);
});

test("idle.mjs prints a figure when the probe's open files grew by the connections, counted from after the warm ones closed", { skip }, async () => {
  // The invocation without --allocator does not inherit the idle observer or depend on a reply.
  const run = await running("idle.mjs", ["--connections", "40"], { PROBE_IDLE_MEMORY: "1", STAND_IN_SWEEP_FRAME: "missing" });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.observer, null);
  printedWhole(run.stdout, "answered 1 pipeline", { requests: 1 });
  // Without the preload it reads the process's own status in /proc, as on a host, though STAND_IN
  // names the directory the stand-in wrote its status in: idle.mjs has no way to read another.
  const own = await running("idle.mjs", ["--connections", "40"], {}, { preload: false });
  assert.equal(own.status, 0, own.stderr);
  printedWhole(own.stdout, "answered 1 pipeline");
  assert.notEqual(Number(/; (\d+) before,/.exec(own.stdout)?.[1]), standInReadings(1)[0], own.stdout);
});

test("idle.mjs prints the case and the requests an active run sent", { skip }, async () => {
  const run = await running("idle.mjs", ["--connections", "40", "--case", "get-browser", "--requests", "3"]);
  assert.equal(run.status, 0, run.stderr);
  printedWhole(run.stdout, "answered 3 get-browser", { requests: 3 });
  // The 50 warm connections sent the case once each, then the 40 sent it 3 times each.
  const request = sent("get-browser", run.port);
  assert.deepEqual(run.connections?.filter((heads) => heads.length), [...Array(50).fill([request]), ...Array(40).fill([request, request, request])]);
});

test("idle.mjs names the case a silent run's probe was set up and warmed for", { skip }, async () => {
  for (const name of ["text", "pipeline"]) {
    const run = await running("idle.mjs", ["--connections", "40", "--silent", "--case", name]);
    assert.equal(run.status, 0, run.stderr);
    printedWhole(run.stdout, `sent nothing to the probe for ${name}`, { requests: 0 });
    // The 50 warm connections sent the case once each, and the 40 nothing.
    assert.deepEqual(run.connections?.filter((heads) => heads.length), Array(50).fill([sent(name, run.port)]), name);
  }
});

test("idle.mjs prints the page size getconf gives, and starts nothing without a whole one", { skip }, async () => {
  const large = await running("idle.mjs", ["--connections", "40"], { STAND_IN_PAGE: "65536" });
  assert.equal(large.status, 0, large.stderr);
  printedWhole(large.stdout, "answered 1 pipeline", { page: 65536, requests: 1 });
  for (const page of ["fail", "4096.5", "0", "4k", "9007199254740992", "9".repeat(310)]) {
    const run = await running("idle.mjs", ["--connections", "40"], { STAND_IN_PAGE: page });
    assert.equal(run.status, 1, `page ${JSON.stringify(page)}`);
    assert.match(run.stderr, /getconf PAGESIZE did not give the page size/);
    assert.doesNotMatch(run.stdout, /bytes a connection/);
    assert.equal(run.started, false, `page ${JSON.stringify(page)} started the probe`);
  }
});

test("idle.mjs prints no figure when a connection's answer is not the case's", { skip }, async () => {
  // The 50 warm requests are answered; the 21st of the 40 connections gets a 404.
  const run = await running("idle.mjs", ["--connections", "40"], { STAND_IN_NOT_FOUND_FROM: "71" });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /pipeline: not a 200: HTTP\/1\.1 404 Not Found/);
  assert.doesNotMatch(run.stdout, /bytes a connection/);
});

test("each switch-on idle gate workload starts the allocator observer without dropping the switch", { skip }, async () => {
  for (const name of ["request-own", "browser-own", "silent-own"]) {
    const reading = compare.readings().find(({ file }) => file === `idle-${name}-1.json`);
    assert.ok(reading);
    const args = [...reading.options, "--connections", "40"];
    const expect = { ...reading.expect, connections: 40 };
    const run = await running(reading.script, args);
    assert.equal(run.status, 0, run.stderr);
    assert.deepEqual([run.own, run.observer], ["1", "1"]);
    assert.ok(compare.figure(run.stdout, expect), run.stdout);
    const refused = await running(reading.script, args, { STAND_IN_NO_OWN: "1" }, { capability: "without" });
    assert.equal(refused.status, 0, refused.stderr);
    assert.equal(compare.figure(refused.stdout, expect), null);
    assert.match(String(compare.unsupported(refused.stdout, expect)), /^NO own_http1:/);
  }
});

test("idle.mjs skips unrelated logs and reads an observer frame split across writes", { skip }, async () => {
  const run = await running("idle.mjs", ["--connections", "40", "--json", "--allocator"], { STAND_IN_SWEEP_LOG: "1", STAND_IN_SWEEP_FRAME: "split" });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.observer, "1");
  const { kind, allocator, sweepNanos } = JSON.parse(run.stdout);
  assert.equal(kind, "idle-allocator");
  assert.deepEqual(allocator, { live: 4920, threadNet: -120, active: 163840 });
  assert.deepEqual(sweepNanos, [246_002, 246_003]);
});

for (const [ending, error] of /** @type {const} */ ([
  ["eof", /the probe did not give an idle allocator sample/],
  ["cr", /the probe did not give an idle allocator sample/],
  ["missing", /the probe did not give an idle allocator sample/],
  ["oversized", /the probe gave an invalid idle allocator sample/],
])) {
  test(`idle.mjs refuses a final observer frame with ${ending} and stops the probe`, { skip }, async () => {
    const run = await running("idle.mjs", ["--connections", "40", "--json", "--allocator"], { STAND_IN_SWEEP_FRAME: ending });
    assert.equal(run.status, 1, run.stderr || run.stdout);
    assert.match(run.stderr, error);
    assert.equal(run.stdout, "");
    assert.equal(run.connections?.length, 90); // The probe's SIGTERM handler ran.
  });
}

test("idle.mjs refuses an invalid observer frame even when a valid frame follows", { skip }, async () => {
  const run = await running("idle.mjs", ["--connections", "40", "--json", "--allocator"], { STAND_IN_SWEEP_LOG: "1", STAND_IN_BAD_SWEEP: "3" });
  assert.equal(run.status, 1, run.stderr);
  assert.match(run.stderr, /the probe gave an invalid idle allocator sample/);
  assert.equal(run.stdout, "");
});

test("idle.mjs prints no figure when the final allocator sweep loses a connection", { skip }, async () => {
  const run = await running("idle.mjs", ["--connections", "40", "--json", "--allocator"], { STAND_IN_CLOSE_ON_SWEEP: "3" });
  assert.equal(run.status, 1, run.stderr || run.stdout);
  assert.match(run.stderr, /not a measurement: the probe (?:had closed 1 of the 40 connections|held 39 more open files for 40 connections)/);
  assert.equal(run.stdout, "");
});

test("each kind of run compare.mjs asks for is one the kit takes, and its --json is what was measured, the whole figure compare.mjs reads", { skip }, async () => {
  const plan = Object.fromEntries([...compare.readings(), ...compare.readings({ allocator: true })].map((reading) => [reading.file, reading]));
  const take = async (/** @type {string} */ file, /** @type {string[]} */ more = [], asked = {}, /** @type {Record<string, string>} */ environment = {}) => {
    const { script, options, expect } = /** @type {ReturnType<typeof compare.readings>[number]} */ (plan[file]);
    const run = await running(script, [...options, ...more], environment);
    assert.equal(run.status, 0, `${file}: ${run.stderr}`);
    // One line, and nothing of the table printed for people.
    assert.match(run.stdout, /^\{.*\}\n$/, file);
    const connections = run.connections?.map((heads) => heads.map((head) => head.replaceAll(`:${run.port}`, ":<port>")));
    return { text: run.stdout, expect, found: compare.figure(run.stdout, { ...expect, ...asked }), connections };
  };
  const count = (await take("count-get.json")).found;
  assert.deepEqual([count.median, count.counts, count.windows.map((/** @type {any} */ window) => [window.instructions, window.others, window.threads])], [1001, [1001, 1001, 1001], Array(3).fill([1_000_600, 243, 1])]);
  assert.ok(count.windows.every((/** @type {any} */ window) => window.seconds > 0 && window.seconds < 30));
  // 992 requests are counted at a depth of 16: 992,600 over them.
  const deep = (await take("count-16-pipeline.json")).found;
  assert.deepEqual([deep.depth, deep.requests, deep.windows[0].instructions, deep.median], [16, 992, 992_600, 1001]);
  // The calls themselves, not calls a request.
  const calls = (await take("allocations-get.json")).found;
  assert.deepEqual([calls.requests, calls.allocations, calls.frees, calls.calls], [1000, 16_000, 0, { malloc: 16_000 }]);
  // The stand-in's 40 connections are a whole run of 40, and not the reading of 5,000 asked for.
  for (const [file, requests] of /** @type {const} */ ([["idle-request-1.json", 1], ["idle-browser-1.json", 3], ["idle-silent-1.json", 0]])) {
    const { text, expect, found, connections } = await take(file, ["--connections", "40"], { connections: 40 });
    // The growth and the page size the gate decides by, beside the rounded figure.
    const [before, after, grown, bytes] = standInReadings(requests);
    assert.deepEqual([found.requests, found.connections, found.before, found.after, found.grown, found.page, found.bytes], [requests, 40, before, after, grown, 4096, bytes], file);
    assert.equal(found.kind, "idle-allocator", file);
    assert.deepEqual(found.allocator, { live: 4920, threadNet: -120, active: 163840 }, file);
    assert.equal(compare.figure(text, expect), null, file);
    const diagnostic = await take(file.replace("idle-", "idle-allocator-"), ["--connections", "40"], { connections: 40 });
    assert.equal(diagnostic.found.kind, "idle-allocator", file);
    assert.deepEqual(diagnostic.found.allocator, { live: 4920, threadNet: -120, active: 163840 }, file);
    assert.deepEqual(diagnostic.found.sweepNanos, [246_002, 246_003], file);
    assert.deepEqual(diagnostic.connections, connections, file);
    assert.deepEqual(compare.figure(diagnostic.text, { ...expect, connections: 40 }), diagnostic.found, file);
  }
  // The page size getconf gives is the one the JSON carries. Its resident memory is still the
  // stand-in's, in 4,096-byte pages: the printed JSON is read here, and the 65,536-byte rule is
  // tested on figures of its own.
  const large = await take("idle-silent-1.json", ["--connections", "40"], { connections: 40 }, { STAND_IN_PAGE: "65536" });
  assert.equal(JSON.parse(large.text).page, 65536);
});

test("an option that would give a figure of something else is refused before anything is started", () => {
  const refused = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {RegExp} */ why) => {
    const run = spawnSync(process.execPath, [join(kit, script), "no-such-probe", ...args], { encoding: "utf8" });
    assert.equal(run.status, 1, `${script} ${args.join(" ")}`);
    assert.match(run.stderr, why);
    assert.equal(run.stdout, "");
  };
  refused("count.mjs", ["--depth", "241"], /--depth takes at most 240/);
  refused("count.mjs", ["--depth", "0"], /--depth takes a whole number above 0/);
  refused("count.mjs", ["--allocations", "--reps", "2"], /--reps is for instruction counts/);
  refused("count.mjs", ["--answers", "answers", "--reps", "2"], /--reps is for instruction counts/);
  refused("count.mjs", ["--answers", "answers", "--depth", "2"], /--answers sends its requests one at a time/);
  refused("count.mjs", ["--answers", "answers", "--json"], /--json is of a count/);
  refused("count.mjs", ["--answer-digests", "11111111-1111-4111-8111-111111111111"], /--answer-digests requires --answers/);
  refused("count.mjs", ["--cases", "get,pages"], /no case "pages"/);
  for (const name of ["switch", "close"]) {
    refused("idle.mjs", ["--case", name], new RegExp(`${name} closes after one request; it cannot measure an idle connection`));
  }
  refused("idle.mjs", ["--silent", "--requests", "3"], /--silent sends nothing/);
  refused("idle.mjs", ["--addresses", "255"], /--addresses takes at most 254/);
  refused("idle.mjs", ["--connections", "65536", "--addresses", "8"], /--addresses 8 binds 8192 connections to an address, more than 4096: give --addresses 16 or more/);
});
