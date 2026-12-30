// node --test bench/request-cost/compare.test.mjs
// The comparison against two builds' directories written here as the kit's scripts print with
// --json: what passes, what does not, what a declaration changes, and what is said of a run with
// no figure. Nothing is counted, so these run anywhere; run.test.mjs holds what the kit really
// prints against the reader here.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { RUNS, STOPPED, allocatorReport, compare, declared, figure, over, readings } from "./compare.mjs";
import { WARM, median } from "./figures.mjs";
import { REFUSAL } from "./own-http1.mjs";
import * as release from "./release.mjs";
import { differences, hasHistoricalCookiePath, hasHistoricalJsonCoding, historicalPlan, IMPORT_MAP_REMOVED, releaseAnswer, sourceExpected, verifyDeclaredDifference } from "./release-differences.mjs";
import { HSTS, cases, casesFor, postReadBounds, SERVER_ALONE_REFUSAL } from "./requests.mjs";
import { assembleShards, buildSeconds, compilerVersion, restoreProbes, sealShard } from "./shards.mjs";
import { FEED_CLOSE_SEQUENCE, POST_CLOSE_SEQUENCE, REFUSAL_CLOSE_SEQUENCE } from "./split-reads.mjs";
import { discardPlan, DISCARD_SEQUENCE } from "./abandoned-upload.mjs";
import { closingDrainPlan } from "./closing-drain.mjs";
import { checkBodyResets, resetPlan } from "./body-reset.mjs";
import { RESET_OWN_SEQUENCE, resetOwnPlan } from "./reset-own.mjs";
import { answer } from "./test-answer.mjs";

const CASES = Object.keys(cases).length;
/** The cases counted 16 at a time, and the idle readings, each taken RUNS times on a build. */
const DEEPS = 5;
const READINGS = 6;

test("hosted Request Cost requires a complete stable compiler line and both build timings", (t) => {
  const version = "rustc 1.100.1 (20ddd0171 2026-11-25)";
  assert.equal(compilerVersion(version), version);
  for (const bad of ["", "rustc ", "rustc mocked", "rustc 1.100.1", version + "\r", version + "\n", version + "\nextra"]) {
    assert.throws(() => compilerVersion(bad), /expected a stable compiler version/);
  }

  const builds = mkdtempSync(join(tmpdir(), "request-cost-build-timing-"));
  t.after(() => rmSync(builds, { recursive: true, force: true }));
  const path = join(builds, "seconds");
  assert.throws(() => buildSeconds(builds), /not a regular evidence path: seconds/);
  const timing = "build base 12\nbuild head 0\n";
  writeFileSync(path, timing);
  assert.equal(buildSeconds(builds), "build base 12, build head 0");
  for (const bad of ["", "build base 12\n", "build head 0\nbuild base 12\n", timing + "\n", timing + "answers 5\n"]) {
    writeFileSync(path, bad);
    assert.throws(() => buildSeconds(builds), /invalid build timing/);
  }
});

const kit = dirname(fileURLToPath(import.meta.url));
const names = Object.keys(cases);
/** What each run's JSON must say it is of, by its file. */
const expect = Object.fromEntries(readings().map((reading) => [reading.file, reading.expect]));
const diagnosticPlan = readings({ allocator: true });
const observed = { allocator: { live: 0, threadNet: -1, active: 4096 }, sweepNanos: [123, 456] };

/** A diagnostic fixture separate from the original runs, but using their settings.
 * @param {{ base: string, head: string }} runs
 */
function diagnostics(runs) {
  const directory = join(dirname(runs.base), "diagnostics");
  const sides = /** @type {const} */ (["base", "head"]);
  for (const side of sides) mkdirSync(join(directory, side), { recursive: true });
  const observer = (/** @type {"base" | "head"} */ side, /** @type {string} */ file, changes = {}) => {
    const rss = JSON.parse(readFileSync(join(runs[side], file.replace("idle-allocator-", "idle-")), "utf8"));
    writeFileSync(join(directory, side, file), JSON.stringify({ ...rss, kind: "idle-allocator", ...observed, ...changes }));
  };
  const complete = (plan = diagnosticPlan) => {
    const entries = plan.flatMap(({ file }) => sides.map((side) => {
      const at = join(directory, side, file);
      const digest = existsSync(at) ? createHash("sha256").update(readFileSync(at)).digest("hex") : "-";
      return `${side} ${file} ${digest}`;
    }));
    writeFileSync(join(directory, "complete"), ["a".repeat(40), "b".repeat(40), "historical", ...entries, ""].join("\n"));
  };
  const seed = () => {
    for (const side of sides) for (const { file } of diagnosticPlan) observer(side, file);
  };
  return { directory, observer, complete, seed };
}

/**
 * A build's figures: three counts a case, allocations and frees in the case's requests, three runs
 * an idle reading, each its growth in pages, and the page size the idle runs were read in.
 */
const figures = () => ({
  count: Object.fromEntries(names.map((name, at) => [name, [20_000 + at, 20_000 + at, 20_001 + at]])),
  deep: { pipeline: [9_000, 9_000, 9_000], get: [15_000, 15_001, 15_000], unstaged: [10_000, 10_000, 10_000], text: [9_500, 9_500, 9_500], "pipeline-own": [8_000, 8_000, 8_000] },
  allocations: Object.fromEntries(names.map((name) => [name, [16_000, 16_000]])),
  idle: { request: [10_279, 10_281, 10_280], browser: [11_108, 11_108, 11_109], silent: [3_224, 3_227, 3_225], "request-own": [9_064, 9_065, 9_064], "browser-own": [9_258, 9_258, 9_259], "silent-own": [2_782, 2_783, 2_782] },
  page: 4_096,
});

/**
 * A run's line of JSON as the kit prints it: `count.mjs` for counts, a pair of calls, or an idle
 * run's growth in pages of `page` bytes.
 * @param {string} file @param {number[] | number} measured
 */
function printed(file, measured, page = 4_096, native = false) {
  const of = /** @type {Record<string, any>} */ ({ ...expect[file], connection: native ? "native" : "historical" });
  const scenario = casesFor(native)[of.case];
  const turnover = scenario?.turnover;
  const watchFrees = { warm: 240, counted: of.requests };
  const watchProfiles = {
    warm: [{ thread: 2, instructions: 24_243, free: 244, watch: 240 }],
    counted: [{ thread: 2, instructions: 100_243, free: of.requests, watch: of.requests }],
  };
  const port = 8080;
  const { head, end } = scenario?.afterPost ? postReadBounds(scenario.request(port)) : { head: 0, end: 0 };
  const connections = WARM + of.requests;
  const post = scenario?.afterPost ? { postReads: {
    case: of.case, port, head, end, starts: Array(connections).fill(0),
    ...(scenario.own && { close: POST_CLOSE_SEQUENCE, drained: connections }),
  } } : {};
  const bound = (/** @type {number} */ n) => ({ armed: n, fired: scenario?.quiet ? n : 0 });
  const fin = scenario?.quiet || scenario?.replyAfterFin ? { finReply: { case: of.case, port, requestBytes: scenario.request(port).length,
    connections: WARM + of.requests, bound: { warm: bound(WARM), counted: bound(of.requests) } } } : {};
  const discard = scenario?.discardUpload ? { discardReads: { case: of.case, port, ...discardPlan(port), connections: WARM + of.requests } } : {};
  const drain = scenario?.closingDrain ? { drainReads: { case: of.case, port, ...closingDrainPlan(port), connections: WARM + of.requests } } : {};
  const reset = turnover === "reset" ? { resetReads: { case: of.case, port, ...resetOwnPlan(port), connections } } : scenario?.bodyReset ? { resetReads: { case: of.case, port, ...resetPlan(port), connections: WARM + of.requests } } : {};
  const offer = scenario?.stalledOffer ? { offerReads: { case: of.case, port, requestBytes: scenario.request(port).length,
    replies: 16, connections: WARM + of.requests, offers: { warm: WARM, counted: of.requests } } } : {};
  const feed = scenario?.configuration === "idle-feed" ? { feedClose: {
    case: of.case, port, requestBytes: scenario.request(port).length, sequence: FEED_CLOSE_SEQUENCE,
    connections: WARM + of.requests, released: { warm: WARM, counted: of.requests },
  } } : {};
  const refusal = scenario?.parkedFin ? { refusalClose: {
    case: of.case, port, end: scenario.request(port).length, close: REFUSAL_CLOSE_SEQUENCE, drained: connections,
  } } : {};
  if (of.kind === "instructions") {
    const counts = /** @type {number[]} */ (measured);
    const others = turnover ? 100_243 : 243;
    const windows = counts.map((each) => {
      const instructions = each * of.requests;
      const serving = scenario?.discardUpload ? instructions + 500_000 : instructions - others;
      const sample = (n) => ({ polls: n * 6, armed: n, fired: n, serving, instructions });
      const task = discard.discardReads && { discardReads: { ...discard.discardReads,
        sequence: DISCARD_SEQUENCE, warm: sample(WARM), counted: sample(of.requests) } };
      return { instructions, seconds: turnover ? 2.2 : 0.9, others, threads: 1, ...(turnover && { serving, watchFrees, watchProfiles }), ...post, ...refusal, ...feed, ...fin, ...task, ...drain, ...reset, ...offer };
    });
    return JSON.stringify({ ...of, counts, median: median(counts), windows }) + "\n";
  }
  if (of.kind === "allocations") {
    const [allocations, frees] = /** @type {[number, number]} */ (measured);
    const otherFrees = turnover ? Math.min(1000, frees) : 0;
    const split = (turnover || of.case.startsWith("static-")) && {
      serving: { allocations, frees: frees - otherFrees, calls: { malloc: allocations, free: frees - otherFrees } },
      others: { allocations: 0, frees: otherFrees },
      ...(turnover && { watchFrees, watchProfiles, pace: { batch: 160, pauseMs: 1250 } }),
    };
    return JSON.stringify({ ...of, allocations, frees, calls: { free: frees, malloc: allocations }, ...split, ...post, ...refusal, ...feed, ...fin, ...discard, ...drain, ...reset, ...offer }) + "\n";
  }
  const grown = /** @type {number} */ (measured) * page;
  // Resident memory is whole pages, so the reading before is one too, in either page size.
  const before = Math.ceil(7_577_600 / page) * page;
  return JSON.stringify({ ...of, bytes: Math.round(grown / of.connections), before, after: before + grown, grown, page, seconds: 0.6, ...observed, allocator: { ...observed.allocator, live: grown } }) + "\n";
}

/** @param {string} file @param {Buffer} bytes @param {boolean} native */
function bindAnswer(file, bytes, native = false) {
  writeFileSync(`${file}.connection`, `${native ? "native" : "historical"} ${createHash("sha256").update(bytes).digest("hex")}\n`);
}

/**
 * A directory with two builds' runs, each a file as `readings` names it, and their answers.
 * `edit` changes the figures before they are written; a figure set to null leaves no file.
 * @param {import("node:test").TestContext} t
 * @param {(base: ReturnType<typeof figures>, head: ReturnType<typeof figures>) => void} [edit]
 * @param {string[]} [nativeSides]
 * @param {boolean} [bindAnswers]
 */
function builds(t, edit = () => {}, nativeSides = [], bindAnswers = true) {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-compare-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const [base, head] = [figures(), figures()];
  edit(base, head);
  for (const [side, build] of /** @type {const} */ ([["base", base], ["head", head]])) {
    const at = join(directory, side);
    mkdirSync(join(at, "answers"), { recursive: true });
    const native = nativeSides.includes(side);
    for (const name of names) {
      const file = join(at, "answers", `${name}.http`);
      const bytes = answer(name, native);
      writeFileSync(file, bytes);
      if (bindAnswers) bindAnswer(file, bytes, native);
    }
    const write = (/** @type {string} */ file, /** @type {number[] | number | null} */ measured) => measured !== null && writeFileSync(join(at, file), printed(file, measured, build.page, native));
    for (const [name, counts] of Object.entries(build.count)) write(`count-${name}.json`, counts);
    for (const [name, counts] of Object.entries(build.deep)) write(`count-16-${name}.json`, counts);
    for (const [name, calls] of Object.entries(build.allocations)) write(`allocations-${name}.json`, calls);
    for (const [name, runs] of Object.entries(build.idle)) runs.forEach((bytes, run) => write(`idle-${name}-${run + 1}.json`, bytes));
  }
  return { base: join(directory, "base"), head: join(directory, "head") };
}

const counting = "Request path: counted\n";
const measuring = "Request path: measured\n";
/** What a verdict says it read of `counting`, and of `measuring`. */
const readCounted = "Read from the description: `Request path: counted`, at line 1.";
const readMeasured = "Read from the description: `Request path: measured`, at line 1.";
/** The verdict's line of a table. @param {string} markdown */
const verdict = (markdown) => /** @type {string} */ (markdown.split("\n").find((line) => line.startsWith("**")));

const STATIC_HISTORICAL = ["static-match-range", "static-stale-range", "static-match-range-pass",
  "static-match-unsatisfiable", "static-304-zstd", "static-304-zstd-pass"];
const HSTS_HISTORICAL = ["unstaged-hsts", "pipeline-hsts"];
const HISTORICAL = ["prefill-f32", "prefill-f64", "options-star", "connect-tunnel", "connect-portless", "cookie-path", ...STATIC_HISTORICAL,
  ...HSTS_HISTORICAL];
const RELEASE = { tag: "v0.3.1", base: "907da923b9088fde5f433be20d61613e41d91777", head: "a".repeat(40),
  kit: "b".repeat(40), historical: { base: HISTORICAL, head: [] } };
const { releaseReadings, releaseReport } = release;
const legacy = (name) => {
  if (name === "cookie-path") return Buffer.from(answer(name).toString("utf8").replace("/caf%C3%A9", "/caf\u00e9"));
  if (HSTS_HISTORICAL.includes(name)) {
    return Buffer.from(answer(name).toString("latin1").replace(`strict-transport-security: ${HSTS}\r\n`, ""), "latin1");
  }
  if (name === "static-stale-range") return answer("static-range");
  if (name === "static-match-unsatisfiable") {
    return Buffer.from(answer(name).toString("latin1").replace("vary: accept-encoding\r\n", ""), "latin1");
  }
  if (name.startsWith("static-304-zstd")) {
    return Buffer.from(answer(name).toString("latin1").replace("etag: W/", "etag: "), "latin1");
  }
  if (name === "static-match-range" || name === "static-match-range-pass") {
    const wire = answer(name).toString("latin1");
    const field = "content-range: bytes 157-1180/3520\r\n";
    return Buffer.from(wire.replace(field, "").replace("content-type:", field + "content-type:"), "latin1");
  }
  if (!name.startsWith("prefill-")) {
    const body = '{"title":"Not Found","status":404}';
    return Buffer.from(`HTTP/1.1 404 Not Found\r\ncontent-type: application/problem+json\r\ncontent-length: ${body.length}\r\n${name.startsWith("connect-") ? "connection: close\r\n" : ""}vary: accept-encoding\r\ndate: -\r\n\r\n${body}`);
  }
  const [head, doc] = answer(name).toString("latin1").split("\r\n\r\n");
  const body = name === "prefill-f32" ? doc.replace('value="335545.10"', 'value="335545.09"') : doc.replace('value="0.35"', 'value="0"');
  return Buffer.from(`${head.replace(/content-length: \d+/, `content-length: ${body.length}`)}\r\n\r\n${body}`, "latin1");
};

/** `json-compressed-own` as a build before gzip took the tie sends it: the same rows as Brotli, framed by its own length. */
function brotliJson(native = false) {
  const wire = answer("json-compressed-own", native);
  const end = wire.indexOf("\r\n\r\n");
  const body = zlib.brotliCompressSync(zlib.gunzipSync(wire.subarray(end + 4)));
  const fields = wire.latin1Slice(0, end).replace("content-encoding: gzip", "content-encoding: br")
    .replace(/content-length: \d+/, `content-length: ${body.length}`);
  return Buffer.concat([Buffer.from(fields + "\r\n\r\n", "latin1"), body]);
}

function releaseBuilds(t, { baseOwn = false, headOwn = true, headNative = false, baseGet = null, headGet = null,
  sameProbe = false, identity = RELEASE, beforeAnswers = () => {}, afterDigests = () => {} } = {}) {
  const paths = builds(t, undefined, headNative ? (baseOwn ? ["base", "head"] : ["head"]) : [], false);
  const mixed = headNative && !baseOwn;
  const changes = differences(identity, mixed);
  const root = dirname(paths.base);
  const bin = join(root, "bin");
  mkdirSync(bin);
  for (const side of ["base", "head"]) {
    const built = Buffer.from(sameProbe ? "same probe" : side);
    const capability = side === "head" && headNative ? "native\n" : (side === "base" ? baseOwn : headOwn) ? "with\n" : "without\n";
    writeFileSync(join(bin, identity[side]), built);
    writeFileSync(join(bin, identity[side] + ".own-http1"), capability);
    writeFileSync(join(paths[side], "commit"), identity[side] + "\n");
    writeFileSync(join(paths[side], "own-http1"), capability);
    writeFileSync(join(paths[side], "sha256"), createHash("sha256").update(built).digest("hex") + "\n");
  }
  for (const side of ["base", "head"]) {
    for (const name of identity.historical[side]) writeFileSync(join(paths[side], "answers", name + ".http"), legacy(name));
  }
  for (const name of changes.keys()) {
    if (name === "empty-leading-lines") {
      const staged = ["content-type: text/plain; charset=utf-8", "content-security-policy: default-src 'none'; frame-ancestors 'none'",
        "x-content-type-options: nosniff", "referrer-policy: strict-origin-when-cross-origin", "x-frame-options: DENY",
        "cross-origin-opener-policy: same-origin", "cache-control: private, no-cache", "vary: accept-encoding"];
      const wire = answer(name).toString("latin1").replace("\r\ndate:", `\r\n${staged.join("\r\n")}\r\ndate:`);
      writeFileSync(join(paths.base, "answers", name + ".http"), wire, "latin1");
    }
    if (name.startsWith("connect-")) {
      const extra = name === "connect-tunnel" ? "content-type: text/plain; charset=utf-8\r\n" : "";
      const captured = answer(name).toString("latin1").replace("\r\ndate:", `\r\n${extra}vary: accept-encoding\r\ndate:`);
      writeFileSync(join(paths.head, "answers", name + ".http"), captured, "latin1");
    }
    for (const { file } of readings().filter(({ expect }) => expect.case === name)) {
      for (const side of ["base", "head"]) unlinkSync(join(paths[side], file));
    }
  }
  for (const [side, own] of [["base", baseOwn], ["head", headOwn]]) {
    if (own) continue;
    for (const name of Object.keys(cases).filter((name) => cases[name].own)) {
      unlinkSync(join(paths[side], "answers", name + ".http"));
      writeFileSync(join(paths[side], "answers", name + ".unsupported"), REFUSAL + "\n");
      for (const { file, expect: shape } of readings().filter(({ expect }) => expect.case === name)) {
        writeFileSync(join(paths[side], file), JSON.stringify({ ...shape, unsupported: REFUSAL }));
      }
    }
  }
  if (baseGet) writeFileSync(join(paths.base, "count-get.json"), printed("count-get.json", baseGet));
  if (headGet) writeFileSync(join(paths.head, "count-get.json"), printed("count-get.json", headGet));
  beforeAnswers(paths);
  const { collectionId } = release.beginReleaseReadings(root, identity);
  const historic = [...changes.keys()];
  const groups = [
    ["historical", historic],
    ["kept", names.filter((name) => !historic.includes(name) && !cases[name].turnover)],
    ["turnover", names.filter((name) => !historic.includes(name) && cases[name].turnover)],
  ];
  for (const [group, names] of groups) {
    for (const [side, own] of [["base", baseOwn], ["head", headOwn]]) {
      const digests = names.map((name) => {
        const file = name + (cases[name].own && !own ? ".unsupported" : ".http");
        return `${collectionId} ${file} ${createHash("sha256").update(readFileSync(join(paths[side], "answers", file))).digest("hex")}`;
      });
      afterDigests(paths, side, group, digests, collectionId);
      release.recordReleaseAnswers(root, identity, side, group, collectionId, digests);
    }
  }
  const record = join(root, "release-readings");
  const rows = releaseReadings(identity, { native: headNative, mixed }).flatMap(({ file }) => ["base", "head"].map((side) => {
    const sum = createHash("sha256").update(readFileSync(join(paths[side], file))).digest("hex");
    return `${collectionId} ${side} ${file} ${sum}\n`;
  }));
  writeFileSync(record, rows.join(""), { flag: "a" });
  return { root, ...paths, collectionId, seal: () => release.sealRelease(root, identity, collectionId) };
}

test("only a release can pair a hyper-only tag with a native-only candidate", (t) => {
  const at = releaseBuilds(t, { headNative: true });
  at.seal();
  const report = release.sealedReleaseReport(at.root, RELEASE);
  assert.match(report.connectionComparison, /tag on hyper.*candidate on Corten's native connection/);
  assert.ok(report.casesCompared.includes("get"));
  assert.ok(report.notCompared.some((row) => row.case === "get-own" && row.unavailable?.join() === "base"));
  assert.ok(report.notCompared.some((row) => row.case === "long-method-head" && row.answers?.length === 2));
  assert.throws(() => compare(at.base, at.head), /both probes must support the native connection/);
  const extraHeader = releaseBuilds(t, { headNative: true, beforeAnswers({ head }) {
    const at = join(head, "answers", "post-long-many-fields.http");
    writeFileSync(at, readFileSync(at, "utf8").replace("\r\ndate:", "\r\nx-example: unexpected\r\ndate:"));
  } });
  assert.throws(() => extraHeader.seal(), /post-long-many-fields: response differs outside the declared wire change/);
});

test("the exact v0.3.2 patch keeps the checked mixed-transport differences", (t) => {
  const identity = { ...RELEASE, tag: "v0.3.2", base: "124aafa8c937672c9bdc8f856751e51b8bb8a7ec" };
  const changed = ["empty-leading-lines", "long-method-head", "post-long-many-fields", "post-long-method-byte"];
  assert.deepEqual([...differences(identity, true).keys()], [...HISTORICAL, ...changed]);
  assert.deepEqual([...differences(identity).keys()], HISTORICAL);
  assert.deepEqual([...differences({ ...identity, base: "c".repeat(40) }, true).keys()], HISTORICAL);

  const at = releaseBuilds(t, { identity, headNative: true });
  at.seal();
  const report = release.sealedReleaseReport(at.root, identity);
  assert.ok(report.casesCompared.includes("get"));
  for (const name of ["cookie-path", ...changed]) {
    assert.ok(report.notCompared.some((row) => row.case === name && row.answers?.length === 2), name);
    assert.ok(!report.readings.some(({ file }) => file === `count-${name}.json`), name);
  }
  const unrelated = releaseBuilds(t, { identity, headNative: true, beforeAnswers({ head }) {
    const file = join(head, "answers", "cookie-path.http");
    writeFileSync(file, readFileSync(file, "utf8").replace("date:", "x-other: different\r\ndate:"));
  } });
  assert.throws(unrelated.seal, /cookie-path: response differs outside the declared wire change/);
});

test("an ordinary pair selects the cookie answer on each side of the encoding commit", (t) => {
  const { base, head } = builds(t);
  const git = (...args) => {
    const result = spawnSync("git", args, { cwd: kit, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const merge = "56ace22c0f66a7cddbd0d1943eb67ae388fde2d7";
  const prior = git("rev-parse", merge + "^1");
  const topic = git("rev-parse", merge + "^2");
  assert.equal(hasHistoricalCookiePath(prior), true);
  assert.equal(hasHistoricalCookiePath(topic), false);
  assert.equal(hasHistoricalCookiePath(merge), false);
  assert.throws(() => hasHistoricalCookiePath("0".repeat(40)), /needs a commit object/);
  assert.throws(() => hasHistoricalCookiePath(git("rev-parse", prior + "^{tree}")), /needs a commit object/);
  // An annotated tag of a pre-encoding commit peels to it in merge-base, so it must be refused by identity.
  const tag = spawnSync("git", ["hash-object", "-t", "tag", "-w", "--stdin"], { cwd: kit, encoding: "utf8",
    input: `object ${prior}\ntype commit\ntag cookie-path-probe\ntagger Probe <probe@example.invalid> 0 +0000\n\nprobe\n` });
  assert.equal(tag.status, 0, tag.stderr);
  assert.throws(() => hasHistoricalCookiePath(tag.stdout.trim()), /needs a commit object/);
  const save = (dir, bytes, name = "cookie-path") => {
    const file = join(dir, "answers", `${name}.http`);
    writeFileSync(file, bytes);
    bindAnswer(file, bytes, false);
  };
  const compareHeads = (b, h) => compare(base, head, { sourceCommits: { base: b, head: h } });
  // Every commit here predates the unstaged hsts line and gzip taking a tie, so both sides give
  // those rows' old answers and each is held to its Brotli planned JSON.
  for (const dir of [base, head]) for (const name of HSTS_HISTORICAL) save(dir, legacy(name), name);
  for (const side of [base, head]) save(side, brotliJson(), "json-compressed-own");
  save(base, legacy("cookie-path"));
  const crossed = compareHeads(prior, topic);
  assert.equal(crossed.status, 0, crossed.markdown);
  writeFileSync(join(base, "commit"), prior + "\n");
  writeFileSync(join(head, "commit"), topic + "\n");
  const cli = spawnSync(process.execPath, [join(kit, "compare.mjs"), base, head, "--source-commits"], { encoding: "utf8" });
  assert.equal(cli.status, 0, cli.stderr);
  assert.equal(cli.stdout, crossed.markdown);
  assert.ok(crossed.markdown.includes("The two builds answer differently in `cookie-path`"));
  assert.match(compareHeads(merge, merge).markdown, /cookie-path.*wrong or duplicate Set-Cookie/);
  save(head, legacy("cookie-path"));
  assert.equal(compareHeads(prior, prior).status, 0);
  assert.match(compareHeads(prior, topic).markdown, /cookie-path.*wrong or duplicate Set-Cookie/);
});

test("an ordinary pair selects the unstaged hsts answers on each side of the commit that added the line", (t) => {
  const { base, head } = builds(t);
  const git = (...args) => {
    const result = spawnSync("git", args, { cwd: kit, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const merge = "a09ef9220b8de41d035e8ecd86dfe93e3f10662f";
  const prior = git("rev-parse", merge + "^1");
  const topic = git("rev-parse", merge + "^2");
  assert.deepEqual([...sourceExpected(["get", ...HSTS_HISTORICAL, "cookie-path"], prior).keys()], HSTS_HISTORICAL);
  assert.deepEqual([...sourceExpected(HSTS_HISTORICAL, topic).keys()], []);
  assert.deepEqual([...sourceExpected(HSTS_HISTORICAL, merge).keys()], []);
  assert.deepEqual([...sourceExpected(["get", "unstaged"], prior).keys()], []);
  assert.throws(() => sourceExpected(HSTS_HISTORICAL, "0".repeat(40)), /needs a commit object/);
  const save = (dir, name, bytes) => {
    const file = join(dir, "answers", `${name}.http`);
    writeFileSync(file, bytes);
    bindAnswer(file, bytes, false);
  };
  const compareHeads = (b, h) => compare(base, head, { sourceCommits: { base: b, head: h } });
  // Both commits also predate gzip taking a tie, so each side is held to its Brotli planned JSON.
  for (const dir of [base, head]) save(dir, "json-compressed-own", brotliJson());
  for (const name of HSTS_HISTORICAL) save(base, name, legacy(name));
  const crossed = compareHeads(prior, merge);
  assert.equal(crossed.status, 0, crossed.markdown);
  assert.ok(crossed.markdown.includes("The two builds answer differently in `unstaged-hsts`, `pipeline-hsts`:"), crossed.markdown);
  assert.match(compareHeads(merge, merge).markdown, /unstaged-hsts.*wrong or duplicate Strict-Transport-Security/);
  for (const name of HSTS_HISTORICAL) save(head, name, legacy(name));
  assert.equal(compareHeads(prior, prior).status, 0);
  assert.match(compareHeads(prior, merge).markdown, /pipeline-hsts.*wrong or duplicate Strict-Transport-Security/);
});

test("the declared unstaged hsts change allows only the policy's one added line", () => {
  const markers = () => [{}, {}];
  for (const name of HSTS_HISTORICAL) {
    const old = legacy(name), current = answer(name);
    const edit = (bytes, from, to) => Buffer.from(bytes.toString("latin1").replace(from, to), "latin1");
    const line = `strict-transport-security: ${HSTS}\r\n`;
    assert.doesNotThrow(() => verifyDeclaredDifference(name, old, current, markers));
    for (const [base, head] of [
      [current, current],
      [old, edit(current, line, line + line)],
      [old, edit(current, HSTS, `${HSTS}; preload`)],
      [old, edit(current, line, `${line}x-other: 1\r\n`)],
      [edit(old, "\r\ndate:", "\r\nx-other: 1\r\ndate:"), current],
      [old, edit(current, line, "")],
    ]) {
      assert.throws(() => verifyDeclaredDifference(name, base, head, markers), /outside the declared wire change/, name);
    }
  }
});

test("an ordinary pair selects the planned JSON coding on each side of gzip taking the tie", (t) => {
  const name = "json-compressed-own";
  const { base, head } = builds(t, undefined, ["base", "head"]);
  writeFileSync(join(base, "own-http1"), "native\n");
  writeFileSync(join(head, "own-http1"), "native\n");
  const git = (...args) => {
    const result = spawnSync("git", args, { cwd: kit, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  // The commit that made gzip take the tie, and the merge that brought it together with main's planned reads.
  const first = "508317952bec6b14627b138865a986fa718ba1df";
  const merge = "24076c30f2e26a91e9b69512aafb252d7dc03d19";
  const prior = git("rev-parse", first + "^");
  const main = git("rev-parse", merge + "^2");
  assert.equal(hasHistoricalJsonCoding(prior), true);
  assert.equal(hasHistoricalJsonCoding(main), true);
  assert.equal(hasHistoricalJsonCoding(first), false);
  assert.equal(hasHistoricalJsonCoding(merge), false);
  assert.throws(() => hasHistoricalJsonCoding("0".repeat(40)), /json-compressed-own answer selection needs a commit object/);
  assert.throws(() => hasHistoricalJsonCoding(git("rev-parse", main + "^{tree}")), /needs a commit object/);
  // Each case is selected from its own commit: a pre-gzip build may still be past the cookie change.
  assert.deepEqual([...sourceExpected(["cookie-path", name, "get"], main, true).keys()], [name]);
  assert.deepEqual([...sourceExpected(["cookie-path", name, "get"], merge, true).keys()], []);
  assert.equal(sourceExpected([name], main, true).get(name)?.encoding, "br");
  const brotli = brotliJson(true);
  const save = (dir, bytes) => {
    const file = join(dir, "answers", `${name}.http`);
    writeFileSync(file, bytes);
    bindAnswer(file, bytes, true);
  };
  const compareHeads = (b, h) => compare(base, head, { sourceCommits: { base: b, head: h } });
  save(base, brotli);
  const crossed = compareHeads(main, merge);
  assert.equal(crossed.status, 0, crossed.markdown);
  assert.ok(crossed.markdown.includes("The two builds answer differently in `json-compressed-own`"), crossed.markdown);
  assert.ok(!crossed.markdown.includes("`json-compressed-own` has no answer"), crossed.markdown);
  assert.match(compareHeads(merge, merge).markdown, /json-compressed-own.*Content-Encoding br, not gzip/);
  save(head, brotli);
  const before = compareHeads(main, main);
  assert.equal(before.status, 0, before.markdown);
  assert.ok(!before.markdown.includes("`json-compressed-own` has no answer"), before.markdown);
  assert.match(compareHeads(main, merge).markdown, /json-compressed-own.*Content-Encoding br, not gzip/);
});

test("a mixed release counts matching historical answers while excluding both kinds of wire change", (t) => {
  const identity = { ...RELEASE, historical: { base: HISTORICAL, head: ["prefill-f32"] } };
  const at = releaseBuilds(t, { identity, headNative: true });
  at.seal();
  const report = release.sealedReleaseReport(at.root, identity);
  const preserved = report.readings.find(({ file }) => file === "count-prefill-f32.json");
  assert.ok(preserved?.base?.median > 0 && preserved?.head?.median > 0);
  assert.ok(report.casesCompared.includes("prefill-f32"));
  for (const name of ["prefill-f64", "options-star", "connect-tunnel", "connect-portless", "empty-leading-lines",
    "long-method-head", "post-long-many-fields", "post-long-method-byte"]) {
    assert.ok(report.notCompared.some((row) => row.case === name && row.answers?.length === 2), name);
    assert.ok(!report.readings.some(({ file }) => file === `count-${name}.json`), name);
  }
  const receipt = join(at.head, "count-prefill-f32.json");
  const reading = JSON.parse(readFileSync(receipt, "utf8"));
  assert.equal(reading.connection, "native");
  writeFileSync(receipt, JSON.stringify({ ...reading, connection: "historical" }));
  assert.throws(at.seal, /head count-prefill-f32\.json: no whole figure/);
});

test("ordinary switchable pairs reject missing or mixed collection modes", (t) => {
  const { base, head } = builds(t);
  for (const side of [base, head]) writeFileSync(join(side, "own-http1"), "with\n");
  assert.equal(compare(base, head).status, 0);
  for (const mode of ["native", undefined]) {
    const row = JSON.parse(printed("count-get.json", [20_000, 20_000, 20_001]));
    writeFileSync(join(head, "count-get.json"), JSON.stringify({ ...row, connection: mode }));
    const found = compare(base, head);
    assert.equal(found.status, 1);
    assert.match(found.markdown, /`get` .*no figure/);
  }
});

test("a native-only verdict distinguishes answer slots from configurations", (t) => {
  const { base, head } = builds(t, undefined, ["base", "head"]);
  writeFileSync(join(base, "own-http1"), "with\n");
  writeFileSync(join(head, "own-http1"), "native\n");
  const found = compare(base, head);
  assert.equal(found.status, 0, found.markdown);
  assert.match(found.markdown, /all 145 slots \(123 distinct configurations\)/);
});

test("a manual comparison refuses an answer left by the other collection mode", (t) => {
  for (const native of [true, false]) {
    const { base, head } = builds(t, undefined, native ? ["base", "head"] : []);
    for (const side of [base, head]) writeFileSync(join(side, "own-http1"), "with\n");
    const options = { native, description: counting };
    assert.equal(compare(base, head, options).status, 0);

    const file = join(base, "answers", "get.http");
    // This header is not singled out by the GET oracle, but the saved bytes must still match.
    const stale = Buffer.from(answer("get", !native).toString("latin1").replace("\r\ndate:", "\r\nx-other-mode: 1\r\ndate:"), "latin1");
    writeFileSync(file, stale);
    const refused = () => {
      const found = compare(base, head, options);
      assert.equal(found.status, 1);
      assert.match(found.markdown, /`get` has no answer on base .*capture is not bound to the .* collection mode/);
    };
    refused(); // The old answer alone, left beside the new mode's record.
    bindAnswer(file, stale, !native);
    refused(); // The old answer and its own record.
    rmSync(`${file}.connection`);
    refused(); // A capture from before the mode was recorded.
  }
});

test("history distinguishes a patch, a mixed successor, and a main-line candidate before any response", () => {
  const { base, head } = RELEASE;
  const includes = (kind) => (marker, commit) => marker === base ? commit === base || kind !== "main"
    : commit === head && (kind === "main" || (kind === "mixed" && marker.startsWith("f87898e654")));
  assert.deepEqual(historicalPlan(base, head, includes("patch")), { base: HISTORICAL, head: HISTORICAL });
  assert.deepEqual(historicalPlan(base, head, includes("mixed")), { base: HISTORICAL, head: HISTORICAL.slice(1) });
  assert.deepEqual(historicalPlan(base, head, includes("main")), RELEASE.historical);
  assert.throws(() => historicalPlan(base, head, (_marker, commit) => commit === base), /candidate predates/);
  assert.throws(() => historicalPlan(base, head, (marker, commit) => marker === base && commit === base), /does not descend/);
});

test("the release plan selects exact answers without changing the ordinary oracle", () => {
  assert.deepEqual([...differences(RELEASE).keys()], HISTORICAL);
  assert.deepEqual(releaseReadings(RELEASE), readings().filter(({ expect }) => !HISTORICAL.includes(expect.case)));
  const patch = { ...RELEASE, historical: { base: HISTORICAL, head: HISTORICAL } };
  assert.deepEqual(releaseReadings(patch), readings());
  const newer = { ...RELEASE, base: "c".repeat(40), historical: { base: [], head: [] } };
  assert.deepEqual(releaseReadings(newer), readings());
  for (const name of HISTORICAL.filter((name) => !name.startsWith("static-"))) {
    const old = legacy(name);
    assert.notEqual(releaseAnswer(newer, "base", name, old).why, null);
    assert.equal(releaseAnswer(RELEASE, "base", name, old).why, null);
    assert.equal(releaseAnswer(RELEASE, "head", name, answer(name)).why, null);
    assert.notEqual(releaseAnswer(RELEASE, "head", name, old).why, null);
    assert.equal(releaseAnswer(patch, "head", name, old).why, null);
    assert.notEqual(releaseAnswer(patch, "head", name, answer(name)).why, null);
    assert.notEqual(releaseAnswer(RELEASE, "base", name, answer(name)).why, null);
    assert.notEqual(releaseAnswer(patch, "head", name, Buffer.concat([old, Buffer.from("x")])).why, null);
  }
});

test("a declared static field move does not allow a changed reason phrase", () => {
  for (const name of ["static-match-range", "static-match-range-pass"]) {
    const current = answer(name);
    const old = legacy(name);
    const markers = () => [{}, {}];
    const otherReason = (bytes) => Buffer.from(bytes.toString("latin1").replace("206 Partial Content", "206 Other Reason"), "latin1");
    assert.doesNotThrow(() => verifyDeclaredDifference(name, old, current, markers));
    assert.throws(() => verifyDeclaredDifference(name, current, otherReason(current), markers), /outside the declared wire change/);
    assert.throws(() => verifyDeclaredDifference(name, old, otherReason(current), markers), /outside the declared wire change/);
  }
});

test("the declared stale range status change requires both exact reason phrases", () => {
  const name = "static-stale-range";
  const old = legacy(name), current = answer(name);
  const markers = () => [{}, {}];
  const withReason = (bytes) => Buffer.from(bytes.latin1Slice().replace(/^(HTTP\/1\.1 \d+) [^\r\n]+/, "$1 Other Reason"), "latin1");
  assert.doesNotThrow(() => verifyDeclaredDifference(name, old, current, markers));
  assert.throws(() => verifyDeclaredDifference(name, withReason(old), current, markers), /outside the declared wire change/);
  assert.throws(() => verifyDeclaredDifference(name, old, withReason(current), markers), /outside the declared wire change/);
});

test("the release seals the source-selected static differences without counting them", (t) => {
  const identity = { ...RELEASE, tag: "v0.3.2", base: "124aafa8c937672c9bdc8f856751e51b8bb8a7ec" };
  const at = releaseBuilds(t, { identity, headNative: true });
  at.seal();
  const report = release.sealedReleaseReport(at.root, identity);
  assert.deepEqual(report.notCompared.filter((row) => row.case.startsWith("static-")).map((row) => row.case),
    Object.keys(cases).filter((name) => STATIC_HISTORICAL.includes(name)));
  for (const name of STATIC_HISTORICAL) {
    assert.ok(!report.readings.some(({ file }) => file === `count-${name}.json` || file === `allocations-${name}.json`), name);
  }
  for (const name of ["static-stale-range", "static-304-zstd", "static-304-zstd-pass"]) {
    assert.ok(releaseAnswer(identity, "head", name, legacy(name), true).why, name);
    assert.ok(releaseAnswer(identity, "base", name, answer(name)).why, name);
  }
  for (const name of ["static-get", "static-range", "static-304-identity", "static-304-identity-pass"]) {
    assert.ok(report.casesCompared.includes(name), name);
    assert.ok(report.readings.some(({ file }) => file === `allocations-${name}.json`), name);
  }
  const extra = releaseBuilds(t, { identity, headNative: true, beforeAnswers({ base }) {
    const path = join(base, "answers", "static-stale-range.http");
    writeFileSync(path, readFileSync(path, "latin1").replace("date:", "x-unexpected: 1\r\ndate:"), "latin1");
  } });
  assert.throws(() => extra.seal(), /static-stale-range: response differs outside the declared wire change/);
});

test("a compatible patch seals, replays and counts the cases that keep the old answers", (t) => {
  const identity = { ...RELEASE, historical: { base: HISTORICAL, head: HISTORICAL } };
  const at = releaseBuilds(t, { identity, headOwn: false });
  at.seal();
  const report = release.sealedReleaseReport(at.root, identity);
  assert.deepEqual(report.casesCompared.filter((name) => HISTORICAL.includes(name)),
    names.filter((name) => HISTORICAL.includes(name)));
  for (const name of HISTORICAL) {
    const expected = readings().filter(({ expect }) => expect.case === name);
    assert.ok(expected.length);
    for (const { file } of expected) assert.ok(report.readings.some((row) => row.file === file && row.base && row.head));
  }
  assert.throws(() => release.sealedReleaseReport(at.root, RELEASE), /different builds/);
  assert.throws(() => releaseBuilds(t, {
    identity, headOwn: false, beforeAnswers: ({ head }) => writeFileSync(join(head, "answers", "prefill-f32.http"), answer("prefill-f32")),
  }), /head prefill-f32: not the body/);
});

test("a published maintenance-branch tag and a newer main candidate bind as exact separate commits", (t) => {
  const at = mkdtempSync(join(tmpdir(), "request-cost-release-pair-"));
  t.after(() => rmSync(at, { recursive: true, force: true }));
  const checkout = join(at, "bench", "request-cost");
  mkdirSync(checkout, { recursive: true });
  for (const file of readdirSync(kit).filter((file) => file.endsWith(".mjs"))) {
    copyFileSync(join(kit, file), join(checkout, file));
  }
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")));
  const run = (program, args) => spawnSync(program, args, { cwd: at, env, encoding: "utf8" });
  const git = (...args) => {
    const result = run("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args]);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trimEnd();
  };
  const commit = (message) => {
    git("commit", "--allow-empty", "-qm", message);
    return git("rev-parse", "HEAD");
  };
  git("init", "-qb", "main");
  git("add", "bench");
  const common = commit("fork point");
  git("switch", "-qc", "maintenance");
  const base = commit("patch release");
  git("tag", "v0.3.1", base);
  git("switch", "-q", "main");
  const head = commit("candidate on main");
  const bind = (candidate) => run(process.execPath, [join(checkout, "release.mjs"), "pair", "v0.3.1", candidate]);
  const result = bind(head);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), { tag: "v0.3.1", base, head, kit: head, historical: { base: [], head: [] } });
  const out = join(at, "builds");
  const bin = join(out, "bin");
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(out, "release-pair.json"), result.stdout);
  const expectedPins = [];
  for (const [side, commit, capability] of [["base", base, "without"], ["head", head, "with"]]) {
    const files = join(out, side);
    const sum = createHash("sha256").update(side).digest("hex");
    mkdirSync(files);
    writeFileSync(join(bin, commit), side);
    writeFileSync(join(bin, `${commit}.own-http1`), `${capability}\n`);
    writeFileSync(join(files, "commit"), `${commit}\n`);
    writeFileSync(join(files, "sha256"), `${sum}\n`);
    writeFileSync(join(files, "own-http1"), `${capability}\n`);
    expectedPins.push(`${side} ${commit} ${sum} ${capability} 0`);
  }
  const begin = run(process.execPath, [join(checkout, "release.mjs"), "begin", out]);
  assert.equal(begin.status, 0, begin.stderr);
  const [collectionId, ...pins] = begin.stdout.trim().split("\n");
  assert.match(collectionId, /^[0-9a-f-]{36}$/);
  assert.equal(JSON.parse(readFileSync(join(out, "release-answers"), "utf8")).collectionId, collectionId);
  assert.deepEqual(pins, expectedPins);
  assert.match(bind(common).stderr, /the candidate predates the release branch/);
  assert.match(bind(base).stderr, /the candidate is the release itself/);
  writeFileSync(join(checkout, "untracked.mjs"), "");
  assert.match(bind(head).stderr, /commit the kit before collecting release evidence/);
});

test("the release report keeps every equivalent reading and explains exclusions with exact answers", (t) => {
  const at = releaseBuilds(t);
  const report = releaseReport(at.root, RELEASE);
  assert.equal(report.base, RELEASE.base);
  assert.equal(report.head, RELEASE.head);
  assert.ok(report.casesCompared.includes("get"));
  assert.ok(report.casesCompared.includes("prefill-f32-exact"));
  assert.equal(report.notCompared.find((row) => row.case === "connect-tunnel").answers.length, 2);
  assert.deepEqual(report.notCompared.find((row) => row.case === "get-own").unavailable, ["base"]);
  assert.equal(report.readings.length, releaseReadings(RELEASE).length);
  assert.equal(report.readings.find((row) => row.file === "count-get-own.json").base, null);
  assert.ok(report.readings.find((row) => row.file === "count-get-own.json").head.median > 0);
});

test("release comparisons refuse missing counts, changed probe identity and unexplained wire differences", (t) => {
  const at = releaseBuilds(t);
  const reading = join(at.head, "count-get.json");
  const observed = readFileSync(reading);
  unlinkSync(reading);
  assert.throws(() => releaseReport(at.root, RELEASE), /count-get\.json/);
  writeFileSync(reading, Buffer.concat([observed, Buffer.from("failed")]));
  assert.throws(() => releaseReport(at.root, RELEASE), /head count-get\.json: no whole figure/);
  writeFileSync(reading, observed);
  const binary = join(at.root, "bin", RELEASE.head);
  writeFileSync(binary, "replacement");
  assert.throws(() => releaseReport(at.root, RELEASE), /head probe checksum changed/);
  writeFileSync(binary, "head");
  const different = releaseBuilds(t, { beforeAnswers({ base }) {
    writeFileSync(join(base, "answers", "get.http"), answer("get").toString().replace("\r\ndate", "\r\nx-example: changed\r\ndate"));
  } });
  assert.throws(() => releaseReport(different.root, RELEASE), /get: unexplained wire difference/);
  assert.throws(() => releaseBuilds(t, { beforeAnswers({ base }) {
    writeFileSync(join(base, "answers", "options-star.http"), answer("options-star"));
  } }), /base options-star: not a 404/);
});

test("the release candidate cannot lose the tag's own HTTP/1 capability", (t) => {
  assert.throws(() => releaseBuilds(t, { baseOwn: true, headOwn: false }), /candidate lost native HTTP\/1 support/);
});

test("a sealed release binds figures and answers to their exact probe", (t) => {
  const at = releaseBuilds(t, { headGet: [21_000, 21_000, 21_001] });
  const slot = join(at.head, "count-get.json");
  const get = join(at.head, "answers", "get.http");
  const counted = readFileSync(slot);
  copyFileSync(join(at.base, "count-get.json"), slot);
  assert.throws(at.seal, /head count-get\.json: does not match the collection record/);
  writeFileSync(slot, counted);
  at.seal();
  const check = () => release.sealedReleaseReport(at.root, RELEASE);
  assert.equal(check().readings.find(({ file }) => file === "count-get.json").overTwoPercent, true);
  copyFileSync(join(at.base, "count-get.json"), slot);
  assert.throws(check, /head count-get\.json: does not match the collection record/);
  writeFileSync(slot, counted);
  writeFileSync(get, readFileSync(get, "latin1").replace("date: -", "date: after sealing"), "latin1");
  assert.throws(check, /head get\.http: does not match the answer record/);
  const journal = join(at.root, "release-answers");
  const sum = createHash("sha256").update(readFileSync(get)).digest("hex");
  writeFileSync(journal, readFileSync(journal, "utf8").replace(/^([0-9a-f-]{36} head kept get\.http )[0-9a-f]{64}$/m, `$1${sum}`));
  assert.throws(check, /release seal does not match the accepted bytes/);
});

test("an answer replaced before sealing cannot pass as the other build's equivalent answer", (t) => {
  const at = releaseBuilds(t, { beforeAnswers({ head }) {
    const file = join(head, "answers", "get.http");
    writeFileSync(file, readFileSync(file, "latin1").replace("\r\ndate:", "\r\nx-example: changed\r\ndate:"), "latin1");
  } });
  copyFileSync(join(at.base, "answers", "get.http"), join(at.head, "answers", "get.http"));
  assert.throws(at.seal, /head get\.http: does not match the answer record/);
  assert.ok(!existsSync(join(at.root, "release-complete")));
});

test("repeat instruction counts that disagree on the same binary are not regressions or silent equivalence", (t) => {
  const identity = { ...RELEASE, base: "c".repeat(40), historical: { base: [], head: [] } };
  for (const [base, head, inconsistent] of [
    [20_000, 21_000, true], [21_000, 20_000, true], [20_000, 20_400, undefined], [20_000, 20_000, undefined],
  ]) {
    const at = releaseBuilds(t, { baseOwn: true, sameProbe: true, identity, baseGet: [base, base, base], headGet: [head, head, head] });
    const report = releaseReport(at.root, identity);
    const get = report.readings.find(({ file }) => file === "count-get.json");
    assert.equal(report.sameProbe, true);
    assert.equal(get.sameProbeInconsistent, inconsistent);
    assert.equal(get.overTwoPercent, undefined);
  }
});

test("a file replaced between capture and recording cannot supply a fresh digest", (t) => {
  for (const [group, file, pattern] of [
    ["kept", "get.http", /head get\.http: does not match the capture digest/],
    ["historical", "options-star.http", /head options-star\.http: does not match the capture digest/],
  ]) {
    assert.throws(() => releaseBuilds(t, { afterDigests(paths, side, phase) {
      if (side !== "head" || phase !== group) return;
      const target = join(paths.head, "answers", file);
      writeFileSync(target, readFileSync(target, "latin1").replace("\r\ndate:", "\r\nx-example: replacement\r\ndate:"), "latin1");
    } }), pattern);
  }
});

test("an old capture cannot join a second collection even if both journal headers changed", (t) => {
  assert.throws(() => releaseBuilds(t, { afterDigests(paths, side, group) {
    if (side !== "base" || group !== "historical") return;
    for (const name of ["release-readings", "release-answers"]) {
      const file = join(dirname(paths.base), name);
      const header = JSON.parse(readFileSync(file, "utf8"));
      header.collectionId = "11111111-1111-4111-8111-111111111111";
      writeFileSync(file, JSON.stringify(header) + "\n");
    }
  } }), /answer record is for a different collection/);
});

test("release sealing refuses an incomplete, duplicated or foreign collection record", (t) => {
  const at = releaseBuilds(t);
  const path = join(at.root, "release-readings");
  const [header, first, second, ...rest] = readFileSync(path, "utf8").split("\n");
  const { seal } = at;
  writeFileSync(path, [header, first, ...rest].join("\n"));
  assert.throws(seal, /release collection does not cover the exact plan/);
  writeFileSync(path, [header, first, first, ...rest].join("\n"));
  assert.throws(seal, /does not match the collection record/);
  const foreign = JSON.parse(header);
  foreign.probes.head.sha256 = foreign.probes.base.sha256;
  writeFileSync(path, [JSON.stringify(foreign), first, second, ...rest].join("\n"));
  assert.throws(seal, /release collection is for different builds/);
  writeFileSync(path, [header, first, second, ...rest].join("\n"));
  seal();
});

test("release sealing refuses missing, duplicate, wrong-side, wrong-group or foreign-probe answer records", (t) => {
  const at = releaseBuilds(t);
  const path = join(at.root, "release-answers");
  const journal = readFileSync(path, "utf8");
  const [header, first, second, ...rest] = journal.split("\n");
  const { seal } = at;
  unlinkSync(path);
  assert.throws(seal, /release-answers/);
  for (const [lines, reason] of [
    [[header, first, ...rest], /answer record does not cover the exact plan/],
    [[header, first, first, ...rest], /does not match the answer record/],
    [[header, first.replace(/ base /, " head "), second, ...rest], /does not match the answer record/],
    [[header, first.replace(/ historical /, " kept "), second, ...rest], /does not match the answer record/],
    [[header, first, second, first, ...rest], /answer record does not cover the exact plan/],
  ]) {
    writeFileSync(path, lines.join("\n"));
    assert.throws(seal, reason);
  }
  const foreign = JSON.parse(header);
  foreign.probes.head.sha256 = foreign.probes.base.sha256;
  writeFileSync(path, [JSON.stringify(foreign), first, second, ...rest].join("\n"));
  assert.throws(seal, /answer record is for different builds/);
  assert.throws(() => release.recordReleaseAnswers(at.root, RELEASE, "head", "kept", at.collectionId, []), /answer record is for different builds/);
  writeFileSync(path, journal);
  for (const extra of ["unknown.http", "get.unsupported"]) {
    const file = join(at.head, "answers", extra);
    writeFileSync(file, "unexpected");
    assert.throws(seal, /head: answer files do not match the exact plan/);
    unlinkSync(file);
  }
  for (const [name, pattern] of [
    ["options-star.http", /base options-star\.http: does not match the answer record/],
    ["get-own.unsupported", /base get-own\.unsupported: does not match the answer record/],
  ]) {
    const file = join(at.base, "answers", name);
    const before = readFileSync(file);
    writeFileSync(file, Buffer.concat([before, Buffer.from("\n")]));
    assert.throws(seal, pattern);
    writeFileSync(file, before);
  }
  seal();
});

test("a release cannot mix complete readings and captures from different runs of the same probes", (t) => {
  const old = releaseBuilds(t);
  const next = releaseBuilds(t, { headGet: [20_500, 20_500, 20_500] });
  copyFileSync(join(old.root, "release-answers"), join(next.root, "release-answers"));
  assert.throws(next.seal, /answer record is for a different collection/);
});

test("a release cannot splice a reading and its journal row from a different run of the same probes", (t) => {
  const old = releaseBuilds(t, { headGet: [20_500, 20_500, 20_500] });
  const next = releaseBuilds(t);
  const reading = "count-get.json";
  const slot = (line) => line.includes(`head ${reading} `);
  const oldRows = readFileSync(join(old.root, "release-readings"), "utf8").split("\n");
  const path = join(next.root, "release-readings");
  const rows = readFileSync(path, "utf8").split("\n");
  const earlier = oldRows.find(slot);
  assert.ok(earlier && rows.some(slot));
  copyFileSync(join(old.head, reading), join(next.head, reading));
  writeFileSync(path, rows.map((row) => slot(row) ? earlier : row).join("\n"));
  assert.throws(next.seal, /head count-get\.json: does not match the collection record/);
});

test("identical binaries cannot supply the two incompatible historical answers", (t) => {
  const at = releaseBuilds(t, { baseOwn: true, sameProbe: true });
  assert.throws(at.seal, /identical probes cannot prove declared wire differences/);
});

test("a reading omitted for a historical wire difference cannot appear in a release", (t) => {
  const at = releaseBuilds(t);
  const file = "count-options-star.json";
  writeFileSync(join(at.head, file), printed(file, [20_000, 20_000, 20_000]));
  assert.throws(at.seal, /head count-options-star\.json: outside the release plan/);
});

test("intentional release wire differences cannot hide unrelated headers or body content", (t) => {
  const header = (text) => text.replace("\r\ndate:", "\r\nx-example: unexpected\r\ndate:");
  for (const [name, change] of [
    ...[...differences(RELEASE).keys()].map((name) => [name, header]),
    ["prefill-f32", (text) => text.replace('lang="en"', 'lang="de"')],
  ]) {
    const at = releaseBuilds(t, { beforeAnswers({ head }) {
      const file = join(head, "answers", `${name}.http`);
      const actual = readFileSync(file, "latin1");
      const changed = change(actual);
      assert.notEqual(changed, actual);
      writeFileSync(file, changed, "latin1");
    } });
    assert.throws(() => releaseReport(at.root, RELEASE), /outside the declared wire change/);
  }
});

// `page-browser` is zstd: its page is marked and compressed again, the head's with a checksum
// when `worse` (four more bytes on the wire for the same page). A page that reads its caller has
// a key of its own, and the two sides' keys compress to different lengths.
// So has the error page, whose layout is not `page`'s.
const callerKeys = { base: "afceb4cd0505dee5", head: "bd54ccaffcaab2fc" };
const errorKeys = { base: "d63b55dc6f405d06", head: "5a1e0c7b94d2f683" };
// And the page whose layout reads data, which also names whom the read found, by the same build key.
const layoutKeys = { base: "3f0b7c1d5e6a9284", head: "81c4d2e6f7093b5a" };
const callers = (shell) => (BigInt(`0x${shell}`) ^ 0x0123456789abcdefn).toString(16).padStart(16, "0");
function markPages(paths, alter = (text) => text, mapped = ["base", "head"], worse = false, altered = "page", keys = callerKeys) {
  for (const [side, digit] of [["base", "a"], ["head", "b"]]) {
    const asset = `/corten/${digit.repeat(12)}/corten.js`;
    const pageShell = digit.repeat(16);
    const map = JSON.stringify({ imports: { corten: asset } });
    const hash = createHash("sha256").update(map).digest("base64");
    const withMap = mapped.includes(side);
    for (const name of ["page", "page-prose", "error-page", "error-page-private", "error-page-relayed", "prefill-f32", "prefill-f64", "page-browser", "page-browser-own", "page-caller-browser", "page-304-browser", "page-caller-cookie", "page-layout"]) {
      const shell = name.startsWith("page-caller-") ? keys[side] : name === "page-layout" ? layoutKeys[side] : name.startsWith("error-page") ? errorKeys[side] : pageShell;
      const buildMarkers = `<meta name="corten-shell" content="${shell}">${withMap ? `<script type="importmap">${map}</script>` : ""}<script type="module" src="${asset}"></script>`;
      const file = join(paths[side], "answers", `${name}.http`);
      // A build without the switch refuses the own-connection case.
      if (!existsSync(file)) continue;
      const raw = readFileSync(file);
      const end = raw.indexOf("\r\n\r\n");
      const head = raw.latin1Slice(0, end);
      const coded = name.startsWith("page-browser") || name === "page-caller-browser";
      const page = (coded ? zlib.zstdDecompressSync(raw.subarray(end + 4)) : raw.subarray(end + 4)).latin1Slice()
        .replace(`content="${"0".repeat(16)}"`, () => `content="${callers(shell)}"`);
      const html = page.includes("</head>") ? page.replace("</head>", `${buildMarkers}</head>`)
        : page.replace("<!DOCTYPE html>", `<!DOCTYPE html>${buildMarkers}`);
      const checksum = { params: { [zlib.constants.ZSTD_c_compressionLevel]: 1, [zlib.constants.ZSTD_c_checksumFlag]: worse && side === "head" ? 1 : 0 } };
      const body = coded ? zlib.zstdCompressSync(Buffer.from(html, "latin1"), checksum).latin1Slice() : html;
      const scripts = withMap ? `script-src 'self' 'sha256-${hash}';` : "script-src 'self';";
      // A revalidated page has the same two lines and no document.
      const sent = name === "page-304-browser" ? "" : body;
      const captured = `${head.replace(/content-length: \d+/, `content-length: ${body.length}`)}\r\ncorten-shell: ${shell}\r\ncontent-security-policy: default-src 'none'; ${scripts}\r\n\r\n${sent}`;
      writeFileSync(file, side === "head" && name === altered ? alter(captured) : captured, "latin1");
    }
  }
}

test("release comparisons normalize only build markers proved by each side's page", (t) => {
  // `mapped` names the sides whose pages carry an import map, as builds did before scripts
  // imported Corten's modules by URL.
  const at = releaseBuilds(t, { beforeAnswers: markPages });
  const report = releaseReport(at.root, RELEASE);
  const marked = ["page", "page-prose", "error-page", "error-page-private", "error-page-relayed", "page-browser", "page-caller-browser", "page-304-browser", "page-caller-cookie", "page-layout"];
  assert.deepEqual(report.buildMarkerDifferences.map((row) => row.case), marked);
  assert.equal(report.importMap, undefined);
  // The same document but for the caller's key, and yet a different length on the wire.
  const sent = ["base", "head"].map((side) => /content-length: (\d+)/.exec(readFileSync(join(at[side], "answers", "page-caller-browser.http"), "latin1"))[1]);
  assert.notEqual(sent[0], sent[1]);
  // A release with the import map and a candidate without it: the declared change, and the pages
  // compare equal once the map, its hash and the length it took are out.
  const unmapped = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, undefined, ["base"]) });
  const removed = releaseReport(unmapped.root, RELEASE);
  assert.deepEqual(removed.buildMarkerDifferences.map((row) => row.case), marked);
  assert.deepEqual(removed.importMap, IMPORT_MAP_REMOVED);
  // Not the other way round: a candidate that brings a map back is not the declared change.
  const remapped = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, undefined, ["head"]) });
  assert.throws(() => releaseReport(remapped.root, RELEASE), /import map its release's do not/);
  // A zstd page keeps its encoded length but across the map's removal: a candidate that sends the
  // same page in more bytes is a wire difference, with the map on both sides or on neither.
  for (const mapped of [["base", "head"], []]) {
    const worse = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, undefined, mapped, true) });
    assert.throws(() => releaseReport(worse.root, RELEASE), /page-browser: unexplained wire difference/);
  }
  // The same page in as many bytes, in a frame with another descriptor (its unused bit set).
  const reframed = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
    const at = text.indexOf("\r\n\r\n") + 8;
    return text.slice(0, at) + String.fromCharCode(text.charCodeAt(at) | 0x10) + text.slice(at + 1);
  }, undefined, false, "page-browser") });
  assert.throws(() => releaseReport(reframed.root, RELEASE), /page-browser: unexplained wire difference/);
  // A layout's reads that found someone else on the candidate.
  const other = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
    const changed = text.replace(callers(layoutKeys.head), "cccccccccccccccc");
    assert.notEqual(changed, text);
    return changed;
  }, undefined, false, "page-layout") });
  assert.throws(() => releaseReport(other.root, RELEASE), /page-layout: unexplained wire difference/);
  // The own connection's compressed page is compared the same way when both builds have it.
  const both = releaseReport(releaseBuilds(t, { baseOwn: true, beforeAnswers: markPages }).root, RELEASE);
  assert.ok(both.buildMarkerDifferences.some((row) => row.case === "page-browser-own"));
  // A caller's key is its document's own, and is not the page's: a header that names another key,
  // a document that does, or a caller's page keyed as a page with no caller is a wire difference.
  for (const alter of [
    (text) => text.replace(`corten-shell: ${callerKeys.head}`, "corten-shell: cccccccccccccccc"),
    (text) => text.replace(`content="${callerKeys.head}"`, 'content="cccccccccccccccc"'),
    (text) => text.replace("default-src 'none'", "default-src 'self'"),
  ]) {
    const altered = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
      const changed = alter(text);
      assert.notEqual(changed, text);
      return changed;
    }, undefined, false, "page-caller-cookie") });
    assert.throws(() => releaseReport(altered.root, RELEASE), /page-caller-cookie: unexplained wire difference/);
  }
  for (const alter of [
    (text) => text.replaceAll(errorKeys.head, "b".repeat(16)),
    (text) => text.replace(`content="${errorKeys.head}"`, 'content="cccccccccccccccc"'),
  ]) {
    const altered = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
      const changed = alter(text);
      assert.notEqual(changed, text);
      return changed;
    }, undefined, false, "error-page-private") });
    assert.throws(() => releaseReport(altered.root, RELEASE), /error-page-private: unexplained wire difference/);
  }
  const shared = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, undefined, undefined, false, "page", { ...callerKeys, head: "b".repeat(16) }) });
  assert.throws(() => releaseReport(shared.root, RELEASE), /page-caller-(browser|cookie): unexplained wire difference/);
  for (const alter of [
    // A hash left in script-src, or the map's tag left in the page, is not the change.
    (text) => text.replace("script-src 'self';", "script-src 'self' 'sha256-left';"),
    (text) => {
      const tag = '<script type="importmap">{"imports":{}}</script>';
      return text.replace("<script type=\"module\"", `${tag}<script type="module"`)
        .replace(/content-length: (\d+)/, (_, length) => `content-length: ${Number(length) + tag.length}`);
    },
  ]) {
    const altered = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
      const changed = alter(text);
      assert.notEqual(changed, text);
      return changed;
    }, ["base"]) });
    assert.throws(() => releaseReport(altered.root, RELEASE), /page: (unexplained wire difference|.*import map)/);
  }
  const identity = { ...RELEASE, base: "c".repeat(40), historical: { base: [], head: [] } };
  const identical = releaseBuilds(t, { baseOwn: true, sameProbe: true, identity, beforeAnswers: markPages });
  assert.throws(identical.seal, /page: identical probes produced different answers/);
  for (const alter of [
    (text) => text.replace("default-src 'none'", "default-src 'self'"),
    (text) => text.replace(/'sha256-[^']+'/, "'sha256-wrong'"),
    (text) => text.replace('content="bbbbbbbbbbbbbbbb"', 'content="cccccccccccccccc"'),
    (text) => text.replace(/src="\/corten\/b{12}/, 'src="/corten/cccccccccccc'),
    (text) => text.replace("<!DOCTYPE html>", "<!DOCTYPE html> ").replace(/content-length: (\d+)/, (_, length) => `content-length: ${Number(length) + 1}`),
  ]) {
    const altered = releaseBuilds(t, { beforeAnswers: (paths) => markPages(paths, (text) => {
      const changed = alter(text);
      assert.notEqual(changed, text);
      return changed;
    }) });
    assert.throws(() => releaseReport(altered.root, RELEASE), /page: unexplained wire difference/);
  }
});

test("the runs to take are every case's instructions, five at a depth of 16, every case's allocations and six idle readings three times", () => {
  const all = readings();
  assert.equal(all.length, CASES + DEEPS + CASES + READINGS * RUNS);
  assert.equal(RUNS, 3);
  for (const name of ["page-prose", "media", "media-stream", "json", "json-prose", "json-value", "rebuilt-json", "screen-json", "post-chunked", "post-chunked-own", "get-10", "get-10-own", "get-log", "get-10-log-own", "idle-feed-own", "switch", "switch-own", "close", "close-own"]) {
    const runs = all.filter(({ expect }) => expect.case === name).map(({ file, expect }) => [file, expect.kind, expect.depth, expect.requests]);
    assert.deepEqual(runs.toSorted((a, b) => a[0].localeCompare(b[0])), [
      [`count-${name}.json`, "instructions", 1, 1000],
      [`allocations-${name}.json`, "allocations", 1, 1000],
    ].toSorted((a, b) => a[0].localeCompare(b[0])));
  }
  assert.deepEqual(all[0], { file: "count-get.json", script: "count.mjs", options: ["--json", "--cases", "get"], expect: { kind: "instructions", case: "get", depth: 1, requests: 1000, connection: "historical" } });
  assert.deepEqual(all.filter(({ options }) => options.includes("--depth")).map(({ file, options, expect: of }) => [file, options.join(" "), of.requests]), [
    ["count-16-pipeline.json", "--json --depth 16 --cases pipeline", 992],
    ["count-16-get.json", "--json --depth 16 --cases get", 992],
    ["count-16-unstaged.json", "--json --depth 16 --cases unstaged", 992],
    ["count-16-text.json", "--json --depth 16 --cases text", 992],
    ["count-16-pipeline-own.json", "--json --depth 16 --cases pipeline-own", 992],
  ]);
  const kept = names.filter((name) => !cases[name]?.turnover);
  const turnover = names.filter((name) => cases[name]?.turnover);
  assert.deepEqual(all.filter(({ options }) => options.includes("--allocations")).map(({ options }) => options.at(-1)).sort(), [...kept, ...turnover].sort());
  // An idle reading's three runs are not one after another: the other readings are between them.
  const idle = all.filter(({ script }) => script === "idle.mjs");
  assert.deepEqual(idle.map(({ file, options }) => `${file} ${options.join(" ")}`), [1, 2, 3].flatMap((run) => [`idle-request-${run}.json --json --allocator`, `idle-browser-${run}.json --json --allocator --case get-browser --requests 3`, `idle-silent-${run}.json --json --allocator --silent`, `idle-request-own-${run}.json --json --allocator --case pipeline-own`, `idle-browser-own-${run}.json --json --allocator --case get-browser-own --requests 3`, `idle-silent-own-${run}.json --json --allocator --silent --case pipeline-own`]));
  assert.deepEqual(diagnosticPlan, idle.map(({ file, script, options, expect: of }) => ({
    file: file.replace("idle-", "idle-allocator-"), script, options, expect: { ...of, kind: "idle-allocator" },
  })));
  assert.deepEqual(all.slice(-(turnover.length + Math.floor(turnover.length / 2))).map(({ file }) => file), [
    ...turnover.map((name) => `count-${name}.json`),
    ...turnover.filter((_, index) => index % 2 !== 0).map((name) => `allocations-${name}.json`),
  ]);
  const moved = Math.ceil(turnover.length / 2);
  const turnoverPartRuns = turnover.length + Math.floor(turnover.length / 2);
  assert.equal(all.at(-turnoverPartRuns - 1)?.file, `allocations-${turnover[2 * moved - 2]}.json`);
  assert.equal(all.at(-(turnoverPartRuns + moved) - 1)?.file, "idle-silent-own-3.json");
  // No two runs write one file, and none names the probe, its CPU or its port: the caller's.
  assert.equal(new Set(all.map(({ file }) => file)).size, all.length);
  assert.ok(all.every(({ options }) => !options.some((option) => option === "--cpu" || option === "--port")));
  const lines = spawnSync(process.execPath, [join(kit, "compare.mjs"), "--readings"], { encoding: "utf8" });
  assert.equal(lines.status, 0, lines.stderr);
  assert.deepEqual(lines.stdout.trimEnd().split("\n"), all.map(({ file, script, options }) => [file, script, ...options].join(" ")));
});

test("the two hosted parts are disjoint and reconstruct the unchanged full plan", () => {
  const all = readings();
  const kept = readings({ part: "kept" });
  const turnover = readings({ part: "turnover" });
  const turnoverNames = names.filter((name) => cases[name]?.turnover);
  const moved = new Set(turnoverNames.filter((_, index) => index % 2 === 0));
  assert.deepEqual([...kept, ...turnover], all);
  assert.equal(new Set([...kept, ...turnover].map(({ file }) => file)).size, all.length);
  assert.ok(kept.some(({ script }) => script === "idle.mjs"));
  assert.ok(kept.every(({ expect: { case: name }, script, options }) => script === "idle.mjs" || !cases[name]?.turnover || options.includes("--allocations")));
  assert.deepEqual(kept.filter(({ expect: { case: name }, options }) => cases[name]?.turnover && options.includes("--allocations")).map(({ expect: { case: name } }) => name), [...moved]);
  assert.ok(turnover.length > 0 && turnover.every(({ expect: { case: name }, script, options }) => script === "count.mjs" && cases[name]?.turnover && (!options.includes("--allocations") || !moved.has(name))));
  // 267 is the current larger part: 251 kept runs of its own plus 16 moved allocations. A larger
  // part would silently undo this rebalance instead of making a future plan change explicit.
  assert.ok(Math.max(kept.length, turnover.length) <= 267);
  for (const [part, plan] of [["kept", kept], ["turnover", turnover]]) {
    const r = spawnSync(process.execPath, [join(kit, "compare.mjs"), "--readings", "--part", part], { encoding: "utf8" });
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(r.stdout.trimEnd().split("\n"), plan.map(({ file, script, options }) => [file, script, ...options].join(" ")));
  }
  for (const args of [["--readings", "--part", "other"], ["--readings", "--allocator", "--part", "kept"], ["base", "head", "--part", "turnover"]]) {
    const r = spawnSync(process.execPath, [join(kit, "compare.mjs"), ...args], { encoding: "utf8" });
    assert.equal(r.status, 2, args.join(" "));
    assert.equal(r.stdout, "");
  }
});

test("every retained post-body window proves the receive boundaries on all its own connections", () => {
  const name = "post-long-many-fields";
  const other = "post-long-many-fields-own";
  const port = 8080;
  const { head, end } = postReadBounds(cases[name].request(port));
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    const windows = run.windows ?? [run];
    const complete = windows.map((window) => window.postReads);
    for (const window of windows) delete window.postReads;
    assert.equal(figure(JSON.stringify(run), expect[file]), null, file + ": no proof");
    for (const [i, window] of windows.entries()) window.postReads = complete[i];
    assert.notEqual(figure(JSON.stringify(run), expect[file]), null, file + ": complete");
    const last = windows.at(-1);
    const original = last.postReads;
    for (const wrong of [
      null, { ...original, case: other }, { ...original, port: 0 }, { ...original, head: head + 1 },
      { ...original, end: end - 1 }, { ...original, starts: original.starts.slice(1) },
      { ...original, starts: [...original.starts.slice(1), 400] }, { ...original, starts: [...original.starts.slice(1), null] },
    ]) {
      last.postReads = wrong;
      assert.equal(figure(JSON.stringify(run), expect[file]), null, file + ": incomplete or unbound");
    }
  }
});

test("own post-body counts must all prove the current close sequence without changing the allocation gate", () => {
  for (const name of ["post-long-many-fields-own", "post-long-method-byte-own"]) {
    for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
      const run = JSON.parse(printed(file, measured));
      const last = run.windows?.at(-1) ?? run;
      const good = last.postReads;
      assert.notEqual(figure(JSON.stringify(run), expect[file]), null, file);
      const { close, drained, ...legacy } = good;
      for (const wrong of [legacy, { ...good, close: "another-sequence/v1" }, { ...good, drained: drained - 1 }, { ...good, drained: String(drained) }]) {
        last.postReads = wrong;
        assert.equal(figure(JSON.stringify(run), expect[file]), null, file);
      }
      last.postReads = good;
      if (file.startsWith("allocations-")) {
        run.calls.malloc++;
        run.serving.calls.malloc++;
        run.serving.allocations++;
        run.allocations++;
        assert.equal(figure(JSON.stringify(run), expect[file]), null, "a single extra malloc still refuses");
      }
    }
  }
});

test("a reset figure needs a failed read on every warm and counted socket", () => {
  for (const [file, measured] of [["count-reset-own.json", [20_000, 20_000, 20_002]], ["allocations-reset-own.json", [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.notEqual(figure(JSON.stringify(run), expect[file]), null);
    const last = run.windows?.at(-1) ?? run;
    const bodyFile = file.replace("reset-own", "body-reset-own");
    const bodyRun = JSON.parse(printed(bodyFile, measured));
    const body = bodyRun.windows?.at(-1) ?? bodyRun;
    const correct = last.resetReads;
    [last.resetReads, body.resetReads] = [body.resetReads, last.resetReads];
    assert.equal(figure(JSON.stringify(run), expect[file]), null, "an upload reset cannot witness a head read");
    assert.equal(figure(JSON.stringify(bodyRun), expect[bodyFile]), null, "a head reset cannot witness an upload prefix");
    last.resetReads = { ...correct, connections: correct.connections - 1 };
    assert.equal(figure(JSON.stringify(run), expect[file]), null);
    delete last.resetReads;
    assert.equal(figure(JSON.stringify(run), expect[file]), null);
  }
});

for (const name of ["quiet-timeout-own", "quiet-timeout-10-own", "half-close-reply-own"]) test(`every retained ${name} count proves EOF and the expected timer branch`, () => {
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.ok(figure(JSON.stringify(run), expect[file]), file + ": complete");
    const last = (run.windows ?? [run]).at(-1);
    const receipt = last.finReply;
    const { warm, counted } = receipt.bound;
    for (const wrong of [undefined, { ...receipt, case: "close-own" }, { ...receipt, port: 80 },
      { ...receipt, port: "8080" }, { ...receipt, requestBytes: receipt.requestBytes - 1 }, { ...receipt, connections: receipt.connections - 1 },
      { ...receipt, bound: undefined }, { ...receipt, bound: { warm: counted, counted: warm } },
      { ...receipt, bound: { warm: { ...warm, fired: warm.fired === 0 ? warm.armed : 0 }, counted } },
      { ...receipt, bound: { warm, counted: { ...counted, armed: counted.armed - 1 } } },
      { ...receipt, bound: { warm, counted: { ...counted, fired: counted.fired === 0 ? counted.armed : 0 } } }]) {
      last.finReply = wrong;
      assert.equal(figure(JSON.stringify(run), expect[file]), null, file + ": incomplete or unbound");
    }
  }
});

test("every idle feed window requires the parked FIN and one release per connection in each dump", () => {
  for (const file of ["count-idle-feed-own.json", "allocations-idle-feed-own.json"]) {
    const run = JSON.parse(printed(file, file.startsWith("count") ? [40_000, 40_001, 40_000] : [30_000, 30_000]));
    assert.ok(figure(JSON.stringify(run), expect[file]));
    const last = (run.windows ?? [run]).at(-1);
    const proof = last.feedClose;
    assert.equal(proof.sequence, "idle-feed-fin/v2");
    for (const wrong of [undefined, { ...proof, case: "close-own" }, { ...proof, port: 80 },
      { ...proof, sequence: "held-fin/v1" }, { ...proof, connections: 1239 }, { ...proof, requestBytes: 0 },
      { ...proof, released: undefined }, { ...proof, released: { warm: 239, counted: 1001 } },
      { ...proof, released: { warm: 240, counted: 999 } }]) {
      last.feedClose = wrong;
      assert.equal(figure(JSON.stringify(run), expect[file]), null);
    }
  }
});

test("every retained abandoned-upload count binds the cap and staged reads for the entire window", () => {
  const name = "abandoned-upload-cap-own";
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.ok(figure(JSON.stringify(run), expect[file]), file + ": complete");
    const last = (run.windows ?? [run]).at(-1);
    const receipt = last.discardReads;
    for (const wrong of [undefined, { ...receipt, case: "half-close-reply-own" }, { ...receipt, port: 80 },
      { ...receipt, port: "8080" }, { ...receipt, head: receipt.head - 1 }, { ...receipt, first: 2 },
      { ...receipt, tail: receipt.tail - 1 }, { ...receipt, connections: receipt.connections - 1 }]) {
      last.discardReads = wrong;
      assert.equal(figure(JSON.stringify(run), expect[file]), null, file + ": incomplete or unbound");
    }
  }
});

test("each upload instruction count needs the new task scope, not a prior whole-thread count", () => {
  const file = "count-abandoned-upload-cap-own.json";
  const run = JSON.parse(printed(file, [20_000, 20_000, 20_002]));
  for (const window of run.windows) {
    const receipt = window.discardReads;
    const { warm, counted } = receipt;
    for (const wrong of [{ sequence: undefined }, { sequence: "other" }, { warm: undefined }, { counted: undefined },
      { warm: { ...warm, polls: warm.polls + 1 } }, { warm: { ...warm, armed: 0 } },
      { counted: { ...counted, fired: 0 } }, { counted: { ...counted, serving: counted.serving - 1 } },
      { counted: { ...counted, instructions: counted.instructions + 1 } }]) {
      window.discardReads = { ...receipt, ...wrong };
      assert.equal(figure(JSON.stringify(run), expect[file]), null);
    }
    window.discardReads = receipt;
  }
  const first = run.windows[0];
  first.instructions = first.serving + first.others;
  run.counts[0] = Math.round(first.instructions / run.requests);
  run.median = median(run.counts);
  assert.equal(figure(JSON.stringify(run), expect[file]), null);
});

test("the upload task still fails over +0.5% on the new base", (t) => {
  const name = "abandoned-upload-cap-own";
  const { base, head } = builds(t, (before, after) => {
    before.count[name] = [20_000, 20_000, 20_000];
    after.count[name] = [20_101, 20_101, 20_101];
  });
  const result = compare(base, head, { description: counting });
  assert.equal(result.status, 1);
  assert.match(result.markdown, /task only; thread totals for context/);
  assert.match(verdict(result.markdown), /abandoned-upload-cap-own` runs 101 more instructions/);
});

test("every retained closing-drain reading witnesses its exact queued pipeline on the entire window", () => {
  const name = "closing-drain-own";
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.ok(figure(JSON.stringify(run), expect[file]), file + ": complete");
    const last = (run.windows ?? [run]).at(-1);
    const receipt = last.drainReads;
    for (const wrong of [undefined, { ...receipt, case: "close-own" }, { ...receipt, port: 80 }, { ...receipt, port: "8080" },
      { ...receipt, head: receipt.head - 1 }, { ...receipt, tail: receipt.tail - 1 }, { ...receipt, connections: receipt.connections - 1 }]) {
      last.drainReads = wrong;
      assert.equal(figure(JSON.stringify(run), expect[file]), null, file + ": incomplete or unbound");
    }
  }
});

test("every body reset reading binds its warm and counted connections to the request prefix", () => {
  const name = "body-reset-own";
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.ok(figure(JSON.stringify(run), expect[file]));
    for (const reading of run.windows ?? [run]) {
      const receipt = reading.resetReads;
      for (const wrong of [undefined, { ...receipt, case: "close-own" }, { ...receipt, port: 80 },
        { ...receipt, sequence: undefined }, { ...receipt, sequence: "parked-upload-reset/v1" },
        { ...receipt, sequence: "parked-upload-reset/v2" },
        { ...receipt, sequence: "parked-upload-reset/v3" },
        { ...receipt, sequence: "parked-upload-reset/v4" },
        { ...receipt, sequence: "other" },
        { ...receipt, head: receipt.head - 1 }, { ...receipt, first: 0 }, { ...receipt, connections: receipt.connections - 1 }]) {
        reading.resetReads = wrong;
        assert.equal(figure(JSON.stringify(run), expect[file]), null);
      }
      reading.resetReads = receipt;
    }
  }
});

test("every reset-own reading binds the parked sequence and request", () => {
  for (const file of ["count-reset-own.json", "allocations-reset-own.json"]) {
    const run = JSON.parse(printed(file, file.startsWith("count") ? [20_000, 20_000, 20_002] : [16_000, 16_000]));
    for (const reading of run.windows ?? [run]) {
      const receipt = reading.resetReads;
      for (const wrong of [undefined, { ...receipt, case: "close-own" }, { ...receipt, port: 80 },
        { ...receipt, sequence: undefined }, { ...receipt, sequence: "parked-reset-own/v0" }, { ...receipt, sequence: "parked-reset-own/v1" },
        { ...receipt, requestBytes: receipt.requestBytes - 1 }, { ...receipt, connections: receipt.connections - 1 }]) {
        reading.resetReads = wrong;
        assert.equal(figure(JSON.stringify(run), expect[file]), null);
      }
      reading.resetReads = receipt;
      assert.equal(receipt.sequence, RESET_OWN_SEQUENCE);
    }
  }
});

test("a body reset spread above the counted budget is inconclusive on either side", (t) => {
  const name = "body-reset-own", file = `count-${name}.json`;
  const { base, head } = builds(t, (before, after) => {
    before.count[name] = [41_745, 41_181, 41_471];
    after.count[name] = [41_400, 41_400, 41_400];
  });
  let report = compare(base, head, { description: counting });
  assert.equal(report.status, 1, "an apparent saving cannot pass on noisy base windows");
  assert.match(verdict(report.markdown), /`body-reset-own` is inconclusive: base's span 564 exceeds the budget of 207/);
  assert.match(report.markdown, /^\| `body-reset-own` \| 41,471 \| 41,400 \|\s*\|\s*\| 41745 41181 41471 \([^\n]+ \| 41400 41400 41400 \([^\n]+ \| inconclusive: within-build spread \|$/m);

  writeFileSync(join(base, file), printed(file, [40_000, 39_900, 40_100]));
  writeFileSync(join(head, file), printed(file, [40_500, 40_000, 40_300]));
  report = compare(base, head, { description: counting });
  assert.equal(report.status, 1);
  assert.match(verdict(report.markdown), /`body-reset-own` is inconclusive: head's span 500 exceeds the budget of 200/);
  assert.doesNotMatch(verdict(report.markdown), /runs 300 more instructions/);
  report = compare(base, head, { description: measuring });
  assert.equal(report.status, 0);
  assert.equal(report.holds, false, "measured declarations still report the counted decision");

  writeFileSync(join(head, file), printed(file, [40_201, 40_300, 40_401]));
  report = compare(base, head, { description: counting });
  assert.match(verdict(report.markdown), /`body-reset-own` runs 300 more instructions/);
  writeFileSync(join(head, file), printed(file, [40_100, 40_200, 40_301]));
  report = compare(base, head, { description: counting });
  assert.equal(report.status, 1, "head's higher median does not enlarge the base budget");
  assert.match(verdict(report.markdown), /`body-reset-own` is inconclusive: head's span 201 exceeds the budget of 200/);
  writeFileSync(join(head, file), printed(file, [40_100, 40_200, 40_300]));
  writeFileSync(join(base, "count-reset-own.json"), printed("count-reset-own.json", [40_500, 40_000, 40_300]));
  writeFileSync(join(head, "count-reset-own.json"), printed("count-reset-own.json", [40_300, 40_300, 40_300]));
  assert.equal(compare(base, head, { description: counting }).status, 1, "reset-own spread is inconclusive too");
  assert.match(verdict(compare(base, head, { description: counting }).markdown), /`reset-own` is inconclusive: base's span 500 exceeds the budget of 201/);
});

test("the stalled-offer figure needs a bound wire receipt and one offer per warm and counted connection", () => {
  const name = "stalled-offer-own";
  for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
    const run = JSON.parse(printed(file, measured));
    assert.ok(figure(JSON.stringify(run), expect[file]));
    for (const reading of run.windows ?? [run]) {
      const receipt = reading.offerReads;
      for (const wrong of [undefined, { ...receipt, case: "body-reset-own" }, { ...receipt, port: 80 },
        { ...receipt, requestBytes: receipt.requestBytes - 1 }, { ...receipt, replies: 15 },
        { ...receipt, connections: receipt.connections - 1 }, { ...receipt, offers: { warm: 239, counted: 1000 } },
        { ...receipt, offers: { warm: 240, counted: 1001 } }]) {
        reading.offerReads = wrong;
        assert.equal(figure(JSON.stringify(run), expect[file]), null);
      }
      reading.offerReads = receipt;
    }
  }
});

test("standalone refusal figures need the parked FIN receipt in every window; the limits still apply", (t) => {
  const names = ["empty-leading-lines-own", "long-method-head-own", "short-method-head-own", "many-request-fields-own"];
  assert.deepEqual(Object.keys(cases).filter((name) => cases[name].parkedFin).sort(), names.toSorted());
  for (const name of names) {
    for (const [file, measured] of [[`count-${name}.json`, [20_000, 20_000, 20_002]], [`allocations-${name}.json`, [16_000, 16_000]]]) {
      const run = JSON.parse(printed(file, measured));
      const last = run.windows?.at(-1) ?? run;
      const good = last.refusalClose;
      assert.notEqual(figure(JSON.stringify(run), expect[file]), null, file);
      for (const wrong of [
        undefined, { ...good, case: "close-own" }, { ...good, port: "8080" }, { ...good, port: 65536 },
        { ...good, close: POST_CLOSE_SEQUENCE }, { ...good, close: "parked-fin/v1" },
        { ...good, end: good.end - 1 }, { ...good, drained: WARM },
      ]) {
        last.refusalClose = wrong;
        assert.equal(figure(JSON.stringify(run), expect[file]), null, file);
      }
    }
  }
  const { base, head } = builds(t, (before, after) => {
    before.count[names[0]] = [14_070, 14_070, 14_070];
    after.count[names[0]] = [14_141, 14_141, 14_141];
    after.allocations[names[0]] = [17_000, 17_000];
  });
  const report = compare(base, head, { description: counting });
  assert.equal(report.holds, false);
  assert.match(report.markdown, /runs 71 more instructions a request than base's 14,070, over the budget of 70/);
  assert.match(report.markdown, /makes 1,000 more allocations in 1,000 requests/);
});

test("post-body differences are reported per connection, not per one of its requests", (t) => {
  const name = "post-long-many-fields";
  const { base, head } = builds(t, (_, build) => {
    build.count[name] = [30_000, 30_100, 30_200];
    build.allocations[name] = [17_000, 17_000];
  });
  const report = compare(base, head, { description: counting });
  assert.match(report.markdown, /\x60post-long-many-fields\x60 \(per connection\) runs [\d,]+ more instructions per connection/);
  assert.match(report.markdown, /\x60post-long-many-fields\x60 makes 1,000 more allocations in 1,000 connections/);
});

test("a figure is a run's whole JSON, of the run asked for: cut short, of another run or with a number the kit could not have measured, it is none", () => {
  for (const [file, measured] of /** @type {[string, number[] | number][]} */ ([["count-get.json", [18_987, 18_990, 18_986]], ["count-16-text.json", [9_500, 9_500, 9_501]], ["allocations-post.json", [16_004, 15_000]], ["idle-browser-2.json", 11_108], ["idle-silent-1.json", -3]])) {
    const text = printed(file, measured);
    const of = /** @type {Record<string, any>} */ (expect[file]);
    assert.deepEqual(figure(text, of), JSON.parse(text), file);
    // Cut anywhere, it is no figure: neither the first sample, nor a number that had more digits.
    for (let length = 0; length < text.length - 1; length += 1) assert.equal(figure(text.slice(0, length), of), null, `${file} cut to ${length}`);
    // Whole, and of another run: each thing a run is asked for, by turns.
    for (const key of Object.keys(of)) assert.equal(figure(text, { ...of, [key]: typeof of[key] === "number" ? of[key] + 1 : "other" }), null, `${file} of another ${key}`);
    assert.equal(figure(text + text, of), null, "two runs' output");
  }
  const count = /** @type {Record<string, any>} */ (expect["count-get.json"]);
  const changed = (/** @type {(found: any) => void} */ change) => {
    const found = JSON.parse(printed("count-get.json", [20_000, 21_000, 21_000]));
    change(found);
    return figure(JSON.stringify(found), count);
  };
  assert.equal(changed(() => {})?.median, 21_000);
  // A median that is not the counts', counts that are not the windows', and fewer than three.
  assert.equal(changed((found) => (found.median = 20_000)), null);
  assert.equal(changed((found) => (found.counts = [21_000, 21_000, 21_000])), null);
  assert.equal(changed((found) => [found.counts.pop(), found.windows.pop()]), null);
  assert.equal(changed((found) => (found.windows[1].others = null)), null);
  assert.equal(changed((found) => (found.windows[2].seconds = "0.9")), null);
  const calls = /** @type {Record<string, any>} */ (expect["allocations-get.json"]);
  assert.equal(figure(JSON.stringify({ ...calls, allocations: 16_000 }), calls), null);
  assert.equal(figure(JSON.stringify({ ...calls, allocations: 16_000.5, frees: 1 }), calls), null);
  assert.equal(figure(JSON.stringify({ ...calls, allocations: 999, frees: 999 }), calls), null);
  const turnoverCount = "count-switch.json";
  const counted = JSON.parse(printed(turnoverCount, [20_000, 20_000, 20_000]));
  assert.ok(figure(JSON.stringify(counted), /** @type {any} */ (expect[turnoverCount])));
  for (const watchFrees of [undefined, { warm: 0, counted: 1000 }, { warm: 240, counted: 999 }, { warm: 240, counted: 1240 }]) {
    const [first, ...rest] = counted.windows;
    const wrong = { ...counted, windows: [{ ...first, watchFrees }, ...rest] };
    assert.equal(figure(JSON.stringify(wrong), /** @type {any} */ (expect[turnoverCount])), null);
  }
  delete counted.windows[0].serving;
  assert.equal(figure(JSON.stringify(counted), /** @type {any} */ (expect[turnoverCount])), null);
  const turnoverCalls = "allocations-switch.json";
  const split = JSON.parse(printed(turnoverCalls, [16_000, 15_000]));
  assert.ok(figure(JSON.stringify(split), /** @type {any} */ (expect[turnoverCalls])));
  const unproven = { ...split };
  delete unproven.watchFrees;
  assert.equal(figure(JSON.stringify(unproven), /** @type {any} */ (expect[turnoverCalls])), null);
  split.others.frees -= 1;
  split.serving.frees += 1;
  assert.equal(figure(JSON.stringify(split), /** @type {any} */ (expect[turnoverCalls])), null);
  // An idle run of 40 connections, of 5,000 from two addresses (`--addresses 2`), of another
  // case, of requests where none were to be sent, and one whose bytes are not its own growth
  // over its connections.
  const idle = /** @type {Record<string, any>} */ (expect["idle-silent-1.json"]);
  const run = JSON.parse(printed("idle-silent-1.json", 3_225));
  assert.ok(figure(JSON.stringify(run), idle));
  assert.equal(figure(JSON.stringify({ ...run, connections: 40 }), idle), null);
  assert.equal(figure(JSON.stringify({ ...run, addresses: 2 }), idle), null);
  assert.equal(figure(JSON.stringify({ ...run, case: "get-browser" }), idle), null);
  assert.equal(figure(JSON.stringify({ ...run, requests: 1 }), idle), null);
  assert.equal(figure(JSON.stringify({ ...run, bytes: 2_000 }), idle), null);
  // A growth that is not its after less its before, and a page size that is not one; and a run
  // without either, as idle.mjs printed before them, whose growth is not guessed from its bytes.
  assert.equal(figure(JSON.stringify({ ...run, grown: run.grown + 4_096 }), idle), null);
  // A growth of whole pages between readings that are not whole pages, which no VmRSS gives.
  assert.equal(figure(JSON.stringify({ ...run, before: 1, after: 1 + run.grown }), idle), null);
  assert.equal(figure(JSON.stringify({ ...run, before: run.before + 1, after: run.after + 1 }), idle), null);
  for (const page of [0, -4_096, 4_096.5, "4096", 2 ** 53, null]) assert.equal(figure(JSON.stringify({ ...run, page }), idle), null, String(page));
  const { grown, page, ...old } = run;
  for (const before of [old, { ...old, grown }, { ...old, page }]) assert.equal(figure(JSON.stringify(before), idle), null, JSON.stringify(before));
  for (const text of ["", "null", "[]", "2641", "2641 bytes a connection (5000 that sent nothing, opened in 0.6 s; 1 before, 2 after)\n"]) assert.equal(figure(text, idle), null, text);
});

test("the way is declared by exactly one line that is the declaration and nothing else, wherever it stands", () => {
  // First and last; and in an example's fence, a comment and under a quoted line, for no Markdown is read.
  assert.deepEqual(declared("Request path: measured"), { way: "measured", lines: [1] });
  assert.deepEqual(declared("What changed.\n\n## Measurements\n\nRequest path: counted\n"), { way: "counted", lines: [5] });
  assert.deepEqual(declared("An example:\n\n```\nRequest path: measured\n```\n"), { way: "measured", lines: [4] });
  assert.deepEqual(declared("<!--\nRequest path: measured\n-->\n"), { way: "measured", lines: [2] });
  assert.deepEqual(declared("> The job says:\nRequest path: counted\n"), { way: "counted", lines: [2] });
  // As a browser's form sends a description, with spaces left at the line's end and without.
  assert.deepEqual(declared("What changed.\r\nRequest path: measured  \r\n\r\n## Checks\r\n"), { way: "measured", lines: [2] });
  assert.deepEqual(declared("Request path: counted\r\n"), { way: "counted", lines: [1] });
  // None; and more than one, the same or not.
  assert.deepEqual(declared(""), { way: null, lines: [] });
  assert.deepEqual(declared("Request path: counted\n\nRequest path: counted\n"), { way: null, lines: [1, 3] });
  assert.deepEqual(declared("Request path: counted\n\n```\nRequest path: measured\n```\n"), { way: null, lines: [1, 4] });
  // Not a declaration line: words after it, anything before it, and any other spelling.
  for (const line of [
    "Request path: counted, as the job says",
    "Request path: counted <!-- the kit's page says why -->",
    "Request path: counted\t",
    // A carriage return that is not the one before the line feed: before a space, or with another.
    "Request path: counted\r ",
    "Request path: counted\r \r",
    "Request path: counted\r\r",
    " Request path: counted",
    "> Request path: measured",
    "- Request path: measured",
    "own: `Request path: counted` or `Request path: measured`.",
    "request path: counted",
    "Request path: Counted",
    "Request path:  counted",
    "Request path: neither",
  ]) {
    assert.deepEqual(declared(`${line}\n`), { way: null, lines: [] }, line);
  }
});

test("the budget is more than 0.5% of base's instructions, and a rise of exactly that is inside it", () => {
  assert.equal(over(20_000, 20_100), false);
  assert.equal(over(20_000, 20_101), true);
  // 0.5% of 18,987 is 94.9: 94 more is inside, 95 is over.
  assert.equal(over(18_987, 18_987 + 94), false);
  assert.equal(over(18_987, 18_987 + 95), true);
  // By the whole count, where a percentage of three places would read both as +0.500%.
  assert.equal(over(221_809, 221_809 + 1_109), false);
  assert.equal(over(221_809, 221_809 + 1_110), true);
  assert.equal(over(18_987, 18_000), false);
  assert.equal(over(18_987, 18_987), false);
});

test("a change inside the budget passes as counted, and the table gives every run's figure", (t) => {
  const { base, head } = builds(t, (_, build) => {
    // +0.5% exactly on one case, and fewer on another.
    build.count.get = [20_100, 20_100, 20_101];
    build.count.post = [19_000, 19_001, 19_000];
  });
  const { markdown, status, holds } = compare(base, head, { description: counting, names: { base: "a".repeat(40), head: "b".repeat(40) } });
  assert.deepEqual([status, holds], [0, true]);
  assert.match(markdown, /^## What a request costs: `bbbbbbbbb` against `aaaaaaaaa`$/m);
  assert.equal(verdict(markdown), `**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case its answer. ${readCounted}`);
  assert.match(markdown, /^### Instructions per request or connection$/m);
  assert.match(markdown, /^### Allocations per request or connection$/m);
  assert.ok(markdown.split("\n").includes(`Both builds give the same answer, byte for byte with \`Date\` and non-static \`ETag\` masked, in all ${CASES} cases.`), markdown);
  assert.match(markdown, /Static ETags are retained\. Static 304 captures are header-only and require no `Content-Length`/);
    assert.match(markdown, /For `post-long-many-fields`, `post-long-method-byte`, `post-long-many-fields-own`, `post-long-method-byte-own`, the instructions and allocations are per connection and include both requests/);
  // Each count, the longest window's seconds and the most the other threads ran in a window.
  assert.ok(markdown.includes("| `get` | 20,000 | 20,100 | +100 | +0.500% | 20000 20000 20001 (0.9 s; others 243 in 1) | 20100 20100 20101 (0.9 s; others 243 in 1) |  |"), markdown);
  assert.ok(markdown.includes("| `post` | 20,001 | 19,000 | -1,001 | -5.005% | 20001 20001 20002 (0.9 s; others 243 in 1) | 19000 19001 19000 (0.9 s; others 243 in 1) |  |"), markdown);
  assert.ok(markdown.includes("| `get`, 16 at a time | 15,000 | 15,000 | 0 | 0.000% | 15000 15001 15000 "), markdown);
  assert.ok(markdown.includes("| `page-browser` | 16.00 | 16.00 | 0 in 1,000 | 0.00% | 16,000 and 16,000 frees | 16,000 and 16,000 frees |  |"), markdown);
  // Each run's growth in bytes, its rounded figure a connection after it, and what base allows.
  assert.ok(markdown.includes("| after one request | 42,106,880 | 42,106,880 | 0 | 0.00% | 16,384 | 42,102,784 (42,102,784) 42,110,976 (42,110,976) 42,106,880 (42,106,880) | 42,102,784 (42,102,784) 42,110,976 (42,110,976) 42,106,880 (42,106,880) |  |"), markdown);
  assert.ok(markdown.split("\n").some((line) => line.endsWith("a rise is allowed up to the larger of base's three span and four pages.")), markdown);
  // A row a case and a row a reading, and no section for runs with no figure when all gave one.
  assert.equal(markdown.split("\n").filter((line) => line.startsWith("| `") || /^\| (after|before) /.test(line)).length, CASES + DEEPS + CASES + READINGS);
  // Each idle run is given whole, with its before, after, growth and page size, which decide.
  const record = markdown.split("\n").filter((line) => /^(base|head), .*, run [1-3]: /.test(line));
  assert.equal(record.length, 2 * READINGS * 3, markdown);
  assert.ok(record.includes("base, after one request, run 2: 42110976 live bytes; resident 8422 bytes a connection (5000 that answered 1 pipeline, from 1 address; 7577600 before, 49688576 after, 42110976 grown, in 4096-byte pages)"), record.join("\n"));
  assert.doesNotMatch(markdown, /no figure|over the budget|\brose\b|not decided/);
  assert.match(markdown, /Only live growth decides/);
});

test("the explicit allocator report shows both builds' matching diagnostic runs; the gate never reads them", (t) => {
  const { base, head } = builds(t);
  const { directory, observer, complete, seed } = diagnostics({ base, head });
  const required = compare(base, head, { description: counting });
  assert.equal(required.status, 0);
  seed();
  for (let n = 1; n <= 3; n += 1) {
    const file = `idle-allocator-request-${n}.json`;
    observer("base", file, { allocator: { live: n, threadNet: -n, active: 0 } });
    observer("head", file, { allocator: { live: 1_000_000 * n, threadNet: n, active: -4096 * n } });
  }
  complete();
  assert.deepEqual(compare(base, head, { description: counting }), required);
  const read = allocatorReport(directory);
  assert.equal(read.status, 0);
  assert.match(read.markdown, /^## Idle allocator diagnostics: `bbbbbbbbb` and `aaaaaaaaa`/);
  assert.match(read.markdown, /Observer on/);
  assert.match(read.markdown, /\| Resident \| Jemalloc live \| Serving-thread net \| Jemalloc active \|/);
  assert.equal(read.markdown.split("\n").filter((line) => /^\| (?:base|head) \|/.test(line)).length, 2 * READINGS * RUNS);
  assert.match(read.markdown, /\| base \| after one request \| 1 \| 4,096 \| 42,102,784 \| 1 \| -1 \| 0 \|/);
  assert.match(read.markdown, /\| head \| after one request \| 1 \| 4,096 \| 42,102,784 \| 1,000,000 \| 1 \| -4,096 \|/);
  // The diagnostic report requires no answers or instruction/allocation figures.
  unlinkSync(join(base, "count-get.json"));
  unlinkSync(join(base, "idle-request-1.json"));
  const cli = spawnSync(process.execPath, [join(kit, "compare.mjs"), directory, "--allocator"], { encoding: "utf8" });
  assert.equal(cli.status, 0, cli.stderr);
  assert.equal(cli.stdout, read.markdown);
});

test("allocator diagnostics refuse valid same-case receipts moved between the base and head slots", (t) => {
  const { directory, observer, complete, seed } = diagnostics(builds(t));
  const file = "idle-allocator-request-1.json";
  seed();
  observer("head", file, { allocator: { ...observed.allocator, live: 17 } });
  complete();
  assert.equal(allocatorReport(directory).status, 0);

  const base = join(directory, "base", file);
  const head = join(directory, "head", file);
  const originalBase = readFileSync(base);
  const originalHead = readFileSync(head);
  writeFileSync(base, originalHead);
  writeFileSync(head, originalBase);
  const swapped = allocatorReport(directory);
  assert.equal(swapped.status, 1);
  for (const side of ["base", "head"]) {
    assert.ok(swapped.markdown.includes(`${file}\` on ${side}: \`the receipt does not match`));
  }

  // Even a byte change that leaves the parsed figure identical fails readback.
  writeFileSync(base, originalBase);
  writeFileSync(head, Buffer.concat([originalHead, Buffer.from("\n")]));
  assert.equal(allocatorReport(directory).status, 1);
  writeFileSync(head, originalHead);
  assert.equal(allocatorReport(directory).status, 0);
});

test("the counted rule reads allocator live bytes, not resident growth or another allocator counter", (t) => {
  const { base, head } = builds(t);
  for (const side of [base, head]) for (const { file } of readings().filter(r => r.script === "idle.mjs")) {
    const at = join(side, file), row = JSON.parse(readFileSync(at, "utf8"));
    row.kind = "idle-allocator";
    const rss = side === base ? 0 : 100 * row.page;
    row.grown = rss;
    row.after = row.before + rss;
    row.bytes = Math.round(rss / row.connections);
    row.allocator = { live: 123, threadNet: rss, active: rss };
    row.sweepNanos = [1, 1];
    writeFileSync(at, JSON.stringify(row));
  }
  assert.equal(compare(base, head, { description: counting }).holds, true);
  for (const delta of [16384, 16385]) {
    for (const n of [1, 2, 3]) {
      const at = join(head, `idle-request-${n}.json`), row = JSON.parse(readFileSync(at, "utf8"));
      row.allocator.live = 123 + delta;
      writeFileSync(at, JSON.stringify(row));
    }
    assert.equal(compare(base, head, { description: counting }).holds, delta === 16384);
  }
});

test("missing or wrong-mode allocator receipts cannot count, even with valid RSS", (t) => {
  const { base, head } = builds(t);
  const write = (/** @type {string} */ run, /** @type {object} */ fields) => {
    const original = JSON.parse(printed("idle-request-1.json", 10_280));
    writeFileSync(run, JSON.stringify({ ...original, ...fields }));
  };
  const check = () => {
    const { status, holds, markdown } = compare(base, head, { description: counting });
    assert.deepEqual([status, holds], [1, false]);
    assert.match(verdict(markdown), /idle memory after one request, run 1, has no figure/);
  };
  for (const fields of [{ kind: "idle", ...observed }, { allocator: {} }, { allocator: null }, { sweepNanos: null }]) {
    write(join(head, "idle-request-1.json"), fields);
    check();
  }
  for (const dir of [base, head]) for (const { file } of readings().filter(({ script }) => script === "idle.mjs")) {
    const at = join(dir, file);
    writeFileSync(at, JSON.stringify({ ...JSON.parse(readFileSync(at, "utf8")), kind: "idle", allocator: undefined, sweepNanos: undefined }));
  }
  check();
  // A/A still compares no binaries, but cannot report the missing observation as a passing reading.
  sums({ base, head }, SUM + "\n", SUM + "\n");
  const aa = compare(base, head, { description: counting });
  assert.deepEqual([aa.status, aa.holds], [0, false]);
  assert.match(verdict(aa.markdown), /One binary: nothing compared.*would not pass:.*has no figure/);
});

test("a retained 18-slot diagnostic record reports the older plan, not incomplete current readings", (t) => {
  const { directory, observer, complete } = diagnostics(builds(t));
  const earlier = diagnosticPlan.filter(({ expect }) => !cases[expect.case]?.own);
  assert.equal(earlier.length * 2, 18);
  for (const { file } of earlier) for (const side of /** @type {const} */ (["base", "head"])) observer(side, file);
  complete(earlier);
  const old = allocatorReport(directory);
  assert.equal(old.status, 1);
  assert.match(old.markdown, /Diagnostic plan mismatch.*18 receipt slots.*36.*originating kit/);
  assert.doesNotMatch(old.markdown, /Incomplete diagnostic match|Every diagnostic pair is present/);

  // The same length alone does not identify an earlier plan.
  complete([earlier[1], earlier[0], ...earlier.slice(2)]);
  const reordered = allocatorReport(directory);
  assert.equal(reordered.status, 1);
  assert.match(reordered.markdown, /Incomplete diagnostic match/);
});

test("requested diagnostics refuse missing, wrong-mode, mismatched or incomplete probe evidence", (t) => {
  const { base, head } = builds(t);
  const { directory, observer, complete, seed } = diagnostics({ base, head });
  const check = (/** @type {RegExp} */ why) => {
    const read = allocatorReport(directory);
    assert.equal(read.status, 1, read.markdown);
    assert.match(read.markdown, /Incomplete diagnostic match/);
    assert.match(read.markdown, why);
    assert.equal(compare(base, head, { description: counting }).status, 0);
  };
  check(/No valid completion record/);
  complete();
  check(/left no output/);
  seed();
  const file = "idle-allocator-request-1.json";
  for (const fields of [
    { kind: "idle" },
    { requests: 3 },
    { sweepNanos: undefined },
    { allocator: undefined },
    { allocator: null, sweepNanos: null },
    { allocator: { ...observed.allocator, live: "9000" } },
    { sweepNanos: [123] },
    { sweepNanos: [123, -1] },
  ]) {
    observer("head", file, fields);
    complete();
    check(/whole observer-on reading/);
  }
  observer("head", file, { page: 2048 });
  complete();
  check(/different page sizes/);
  unlinkSync(join(directory, "head", file));
  writeFileSync(join(directory, "head", `${file}.refused`), "Error: no allocator sample\n");
  complete();
  check(/head: `no allocator sample`/);
  const cli = spawnSync(process.execPath, [join(kit, "compare.mjs"), directory, "--allocator"], { encoding: "utf8" });
  assert.equal(cli.status, 1, cli.stderr);
  assert.match(cli.stdout, /Incomplete diagnostic match/);
});

test("one case over the budget does not pass as counted, and the verdict names it and the measured way", (t) => {
  const { base, head } = builds(t, (_, build) => {
    build.count.unstaged = [20_104, 20_104, 20_105];
  });
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.equal(verdict(markdown), `**Does not pass as counted:** \`unstaged\` runs 101 more instructions a request than base's 20,003, over the budget of 100 (+0.5%). ${readCounted} By CONTRIBUTING.md (Pull requests, item 2.1) the change is then measured: the description says \`Request path: measured\`, gives what the measured way asks, and keeps these counts.`);
  assert.equal(markdown.match(/\| over the budget \|/g)?.length, 1);
  // At a depth of 16 a case is held to the budget as well.
  const deep = builds(t, (_, build) => {
    build.deep.text = [9_548, 9_548, 9_548];
  });
  const at16 = compare(deep.base, deep.head, { description: counting });
  assert.equal(at16.status, 1);
  assert.match(at16.markdown, /`text`, 16 at a time runs 48 more instructions a request than base's 9,500, over the budget of 47 \(\+0\.5%\)\. Read from the description: `Request path: counted`, at line 1\. By /);
});

for (const [before, after] of [[24_000, 23_000], [23_000, 24_000], [23_000, 23_000]]) {
  test(`turnover allocations compare ${before} to ${after} exactly`, (t) => {
    const { base, head } = builds(t, (b, h) => {
      b.allocations["close-own"] = [before, 23_000];
      h.allocations["close-own"] = [after, 23_000];
    });
    const report = compare(base, head, { description: counting });
    const rose = after > before;
    assert.deepEqual([report.status, report.holds], [rose ? 1 : 0, !rose], verdict(report.markdown));
    const row = report.markdown.split("\n").find((line) => line.startsWith("| `close-own` |") && line.includes("allocations/frees: serving"));
    assert.ok(row);
    const columns = row.split("|").map((part) => part.trim());
    assert.equal(columns.at(-2), rose ? "rose" : "");
    assert.deepEqual(columns.slice(2, 4), [before, after].map((n) => (n / 1000).toFixed(2)));
    if (rose) {
      const whole = (/** @type {number} */ n) => n.toLocaleString("en-US");
      assert.ok(verdict(report.markdown).includes(`\`close-own\` makes ${whole(after - before)} more allocations in 1,000 requests (${whole(before)} to ${whole(after)})`));
    }
  });
}

for (const side of /** @type {const} */ (["base", "head"])) {
  for (const [call, kind] of /** @type {const} */ ([["realloc", "allocations"], ["sdallocx", "frees"]])) {
    test(`a turnover allocation receipt with one extra ${call} on ${side} has no figure`, (t) => {
      const dirs = builds(t);
      const file = "allocations-close-own.json";
      const text = printed(file, [23_000, 23_000]);
      assert.ok(figure(text, expect[file]));
      const reading = JSON.parse(text);
      // The other thread's calls offset this one modulo 1,000: only the serving split
      // can show that neither allocator function was called a whole number per request.
      reading.serving.calls[call] = 1;
      reading.serving[kind] += 1;
      reading.others[kind] += 999;
      reading.calls[call] = 1000;
      reading[kind] += 1000;
      writeFileSync(join(dirs[side], file), JSON.stringify(reading));
      assert.equal(figure(JSON.stringify(reading), expect[file]), null);
      const report = compare(dirs.base, dirs.head, { description: counting });
      assert.deepEqual([report.status, report.holds], [1, false]);
      assert.ok(report.markdown.includes(`| \`close-own\` | ${side === "base" ? "none | 16.00" : "16.00 | none"} |`));
      assert.match(verdict(report.markdown), new RegExp(`allocations has no figure on ${side}.*${call}.*1 calls.*1000 requests.*not per request`));
    });
  }
}

test("a turnover allocation receipt requires whole multiples on all threads", () => {
  const file = "allocations-close.json";
  const reading = JSON.parse(printed(file, [26_000, 26_000]));
  for (const extra of [1000, 1]) {
    reading.calls.malloc = reading.allocations = 26_000 + extra;
    reading.others.allocations = extra;
    const reasons = /** @type {string[]} */ ([]);
    const found = figure(JSON.stringify(reading), expect[file], (why) => reasons.push(why));
    if (extra === 1000) {
      assert.equal(found?.allocations, 27_000);
      assert.deepEqual(reasons, []);
    } else {
      assert.equal(found, null);
      assert.match(reasons.join("\n"), /all threads malloc: 26001 calls in 1000 requests/);
    }
  }
});

test("static allocation receipts need whole serving and all-thread call maps", () => {
  for (const name of Object.keys(cases).filter((name) => name.startsWith("static-"))) {
    const file = `allocations-${name}.json`;
    const good = JSON.parse(printed(file, [1000, 0]));
    const check = (value) => figure(JSON.stringify(value), expect[file]);
    assert.ok(check(good), name);
    const { serving, others, ...missing } = good;
    assert.equal(check(missing), null, name);
    assert.equal(check({ ...good, allocations: 1001, calls: { malloc: 1001 }, others: { ...others, allocations: 1 } }), null, name);
    assert.equal(check({ ...good, allocations: 2000, calls: { malloc: 2000 },
      serving: { ...serving, allocations: 1001, calls: { malloc: 1001 } }, others: { ...others, allocations: 999 } }), null, name);
  }
});

test("a turnover receipt cannot move all matching counted frees to a different thread", () => {
  for (const [file, measured] of /** @type {const} */ ([["count-switch.json", [20_000, 20_000, 20_000]], ["allocations-switch.json", [16_000, 16_000]]])) {
    const run = JSON.parse(printed(file, [...measured]));
    const window = run.windows?.[0] ?? run;
    window.watchProfiles.counted[0].thread = 3;
    assert.equal(figure(JSON.stringify(run), expect[file]), null, file);
  }
});

for (const [what, pace] of /** @type {const} */ ([
  ["without a pace", undefined],
  ["with another batch size", { batch: 159, pauseMs: 1250 }],
  ["with another pause", { batch: 160, pauseMs: 1249 }],
])) {
  test(`a turnover allocation receipt ${what} is refused`, () => {
    const file = "allocations-switch.json";
    const run = printed(file, [16_000, 16_000]);
    assert.ok(figure(run, expect[file]));
    assert.equal(figure(JSON.stringify({ ...JSON.parse(run), pace }), expect[file]), null);
  });
}

test("a turnover allocation receipt cannot use other allocator calls in place of clock frees", () => {
  const file = "allocations-switch.json";
  const run = JSON.parse(printed(file, [16_000, 16_000]));
  run.calls.free = 0;
  run.calls.sdallocx = run.frees;
  assert.equal(figure(JSON.stringify(run), expect[file]), null);
});

test("a turnover instruction receipt with proof cannot have zero other-thread instructions", () => {
  const file = "count-switch.json";
  const run = JSON.parse(printed(file, [20_000, 20_000, 20_000]));
  run.windows[0].serving = run.windows[0].instructions;
  run.windows[0].others = 0;
  assert.equal(figure(JSON.stringify(run), expect[file]), null);
});

test("a turnover receipt cannot combine proof from more than one clock profile", () => {
  const file = "count-switch.json";
  const run = JSON.parse(printed(file, [20_000, 20_000, 20_000]));
  run.windows[0].threads = 2;
  run.windows[0].watchProfiles.counted = [{ instructions: 50_000, free: 500, watch: 500 }, { instructions: 50_243, free: 500, watch: 500 }];
  assert.equal(figure(JSON.stringify(run), expect[file]), null);
});

test("an allocation more does not pass, however few they are among the requests and however the instructions read", (t) => {
  // Four more in a thousand requests: 16.00 a request on both builds, to two places.
  const { base, head } = builds(t, (_, build) => {
    build.allocations.post = [16_004, 16_000];
    build.count.post = [19_000, 19_000, 19_000];
  });
  const { markdown, status } = compare(base, head, { description: counting });
  assert.equal(status, 1);
  assert.match(verdict(markdown), /^\*\*Does not pass as counted:\*\* `post` makes 4 more allocations in 1,000 requests \(16,000 to 16,004\)\. /);
  assert.ok(markdown.includes("| `post` | 16.00 | 16.00 | +4 in 1,000 | +0.03% | 16,000 and 16,000 frees | 16,004 and 16,000 frees | rose |"), markdown);
  // Frees alone are not the rule's, and fewer allocations pass.
  const other = builds(t, (_, build) => {
    build.allocations.text = [16_000, 18_000];
    build.allocations.get = [15_999, 15_999];
  });
  assert.equal(compare(other.base, other.head, { description: counting }).status, 0);
});

test("idle memory is decided by growths in bytes: four pages over base's agreeing three pass, five pages fail, and more than a span of base's over four pages fails", (t) => {
  // Base's three agree, 15,335 pages, 62,812,160 bytes over 5,000 connections (12,562 a
  // connection), and head's are four pages more (62,828,544, 12,566): 16,384 bytes, which are
  // allowed.
  const agreeing = (/** @type {ReturnType<typeof figures>} */ build, /** @type {number} */ pages) => (build.idle.browser = [pages, pages, pages]);
  const four = builds(t, (base, head) => [agreeing(base, 15_335), agreeing(head, 15_339)]);
  const page = compare(four.base, four.head, { description: counting });
  assert.deepEqual([page.status, page.holds], [0, true], page.markdown);
  assert.match(verdict(page.markdown), /^\*\*Passes as counted\.\*\*/);
  assert.ok(page.markdown.includes("| after three of a browser's requests | 62,812,160 | 62,828,544 | +16,384 | +0.03% | 16,384 | 62,812,160 (62,812,160) 62,812,160 (62,812,160) 62,812,160 (62,812,160) | 62,828,544 (62,828,544) 62,828,544 (62,828,544) 62,828,544 (62,828,544) |  |"), page.markdown);
  // One, two and three pages more (4,096, 8,192 and 12,288 bytes) are under the four allowed.
  for (const [pages, row] of /** @type {const} */ ([[1, "| 62,812,160 | 62,816,256 | +4,096 | +0.01% | 16,384 |"], [2, "| 62,812,160 | 62,820,352 | +8,192 | +0.01% | 16,384 |"], [3, "| 62,812,160 | 62,824,448 | +12,288 | +0.02% | 16,384 |"]])) {
    const under = builds(t, (base, head) => [agreeing(base, 15_335), agreeing(head, 15_335 + pages)]);
    const found = compare(under.base, under.head, { description: counting });
    assert.deepEqual([found.status, found.holds], [0, true], found.markdown);
    assert.ok(found.markdown.includes(`| after three of a browser's requests ${row}`), found.markdown);
  }
  // Five pages more, whose figures round as the four pages' did (12,562 to 12,566), are a rise:
  // 20,480 bytes.
  const five = builds(t, (base, head) => [agreeing(base, 15_334), agreeing(head, 15_339)]);
  const pages = compare(five.base, five.head, { description: counting });
  assert.deepEqual([pages.status, pages.holds], [1, false]);
  assert.match(verdict(pages.markdown), /^\*\*Does not pass as counted:\*\* idle memory after three of a browser's requests rises: the median of head's growths, 62,828,544 bytes over 5,000 connections, is above base's 62,808,064 by 20,480, more than the 16,384 allowed \(the larger of base's span and four 4,096-byte pages\)\. /);
  assert.ok(pages.markdown.includes("| after three of a browser's requests | 62,808,064 | 62,828,544 | +20,480 | +0.03% | 16,384 | 62,808,064 (62,808,064) 62,808,064 (62,808,064) 62,808,064 (62,808,064) | 62,828,544 (62,828,544) 62,828,544 (62,828,544) 62,828,544 (62,828,544) | rose |"), pages.markdown);
  // A span of base's over four pages still governs. Base's runs after one request span 6 pages
  // (24,576 bytes) about a median of 10,280 pages: head's median 7 pages above is a rise, 6
  // above is not, whatever head's highest run.
  const wide = (/** @type {ReturnType<typeof figures>} */ build) => (build.idle.request = [10_277, 10_283, 10_280]);
  const more = builds(t, (base, head) => {
    wide(base);
    head.idle.request = [10_287, 10_290, 10_270];
  });
  const rises = compare(more.base, more.head, { description: counting });
  assert.equal(rises.status, 1);
  assert.match(verdict(rises.markdown), /^\*\*Does not pass as counted:\*\* idle memory after one request rises: the median of head's growths, 42,135,552 bytes over 5,000 connections, is above base's 42,106,880 by 28,672, more than the 24,576 allowed \(the larger of base's span and four 4,096-byte pages\)\. /);
  const less = builds(t, (base, head) => {
    wide(base);
    head.idle.request = [10_286, 10_400, 10_270];
    head.idle.silent = [2_000, 2_000, 2_000];
  });
  const stays = compare(less.base, less.head, { description: counting });
  assert.equal(stays.status, 0, stays.markdown);
  assert.ok(stays.markdown.includes("| after one request | 42,106,880 | 42,131,456 | +24,576 | +0.06% | 24,576 | "), stays.markdown);
  // Base's runs span 2 pages, under the four: the four are allowed, so 4 above passes and 5 does not.
  const narrow = builds(t, (_, head) => {
    head.idle.request = [10_284, 10_400, 10_270];
  });
  const under = compare(narrow.base, narrow.head, { description: counting });
  assert.equal(under.status, 0, under.markdown);
  assert.ok(under.markdown.includes("| after one request | 42,106,880 | 42,123,264 | +16,384 | +0.04% | 16,384 | "), under.markdown);
  const over = builds(t, (_, head) => {
    head.idle.request = [10_285, 10_400, 10_270];
  });
  const past = compare(over.base, over.head, { description: counting });
  assert.equal(past.status, 1);
  assert.match(verdict(past.markdown), /is above base's 42,106,880 by 20,480, more than the 16,384 allowed \(the larger of base's span and four 4,096-byte pages\)\. /);
});

test("an idle reading over fewer connections than its page has bytes, or of two page sizes, is not decided and never passes", (t) => {
  // 65,536-byte pages over the hosted job's 5,000 connections: four pages are 52 bytes a
  // connection, a step the gate does not let pass unseen, so no reading is decided.
  const large = builds(t, (base, head) => {
    base.page = 65_536;
    head.page = 65_536;
  });
  for (const description of [counting, "", measuring]) {
    const { markdown, status, holds } = compare(large.base, large.head, { description });
    assert.deepEqual([status, holds], [description === measuring ? 0 : 1, false], description);
    assert.doesNotMatch(verdict(markdown), /Passes|Would pass|would pass\./, description);
    for (const what of ["after one request", "after three of a browser's requests", "before any byte"]) {
      assert.ok(verdict(markdown).includes(`idle memory ${what} is not decided (\`not a gate reading: four 65536-byte pages over 5000 connections are more than four bytes a connection; open at least 65536\`)`), `${what}\n${markdown}`);
    }
    assert.equal(markdown.match(/\| not decided \|$/gm)?.length, READINGS, markdown);
  }
  // Base read in 4,096-byte pages and head in 65,536-byte ones: two page sizes are not one reading.
  const mixed = builds(t, (_, head) => {
    head.page = 65_536;
    head.idle.request = [643, 643, 643];
  });
  const both = compare(mixed.base, mixed.head, { description: counting });
  assert.equal(both.status, 1);
  assert.ok(verdict(both.markdown).includes("idle memory after one request is not decided (`its runs read pages of 4,096 and 65,536 bytes, and the rule compares runs of one page size`)"), both.markdown);
});

test("an idle run printed without its page size and growth is no figure: its growth is not guessed from its rounded figure", (t) => {
  // Head's runs are base's, which would pass, written as idle.mjs printed them before the page
  // size and the growth: bytes, before and after alone.
  const { base, head } = builds(t);
  for (let run = 1; run <= RUNS; run += 1) {
    const file = `idle-request-${run}.json`;
    const { grown, page, ...old } = JSON.parse(printed(file, /** @type {number} */ (figures().idle.request[run - 1])));
    writeFileSync(join(head, file), JSON.stringify(old) + "\n");
  }
  const why = "(`the run gives no page size or growth, as idle.mjs printed before them, and its growth is not guessed from its figure`)";
  for (const description of [counting, ""]) {
    const { markdown, status, holds } = compare(base, head, { description });
    assert.deepEqual([status, holds], [1, false], description);
    assert.ok(verdict(markdown).includes(`idle memory after one request, run 1, has no figure on head ${why}`), markdown);
    assert.ok(markdown.includes("| after one request | 42,106,880 | none |  |  |  | 42,102,784 (42,102,784) 42,110,976 (42,110,976) 42,106,880 (42,106,880) | none none none | no figure |"), markdown);
  }
});

test("a run with no figure on one build cannot be counted, and why each attempt gave none is given", (t) => {
  const refusal = "Error: not a count: 1 other threads ran 50000 instructions in a window of 0.9 s, where the clock's ticks explain 600 at most; the first thread ran 18987000, and a count reads it alone\n";
  const { base, head } = builds(t, (_, build) => {
    build.count.get = null;
    build.idle.browser = [11_108, null, 11_109];
  });
  // Refused and, taken again, ended with an ambiguous status; and a run with no error of the kit's.
  const ended = "the reading ended with status 124 after 120 s (limit 120 s)";
  writeFileSync(join(head, "count-get.json.refused"), `${refusal}Error: ${ended}\n`);
  writeFileSync(join(head, "idle-browser-2.json.refused"), "Killed\nnot attempted, the job's time for readings was spent\n");
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.ok(verdict(markdown).startsWith(`**Does not pass as counted:** \`get\`'s instructions has no figure on head (\`${ended}\`); idle memory after three of a browser's requests, run 2, has no figure on head (\`not attempted, the job's time for readings was spent\`). ${readCounted} By CONTRIBUTING.md (Pull requests, item 2.1) the change is then measured`), markdown);
  assert.ok(markdown.includes("| `get` | 20,000 | none |  |  | 20000 20000 20001 (0.9 s; others 243 in 1) | none | no figure |"), markdown);
  // No median of two runs: the rule's is of three.
  assert.ok(markdown.includes("| after three of a browser's requests | 45,498,368 | none |  |  |  | 45,498,368 (45,498,368) 45,498,368 (45,498,368) 45,502,464 (45,502,464) | 45,498,368 (45,498,368) none 45,502,464 (45,502,464) | no figure |"), markdown);
  assert.ok(markdown.includes(`### Runs that gave no figure\n\n- \`count-get.json\` on head: \`${refusal.trim().slice(7)}\`\n- \`count-get.json\` on head: \`${ended}\`\n- \`idle-browser-2.json\` on head: \`Killed\`\n- \`idle-browser-2.json\` on head: \`not attempted, the job's time for readings was spent\`\n`), markdown);
});

test("a run refused once and counted when taken again is counted, and the refusal is still given", (t) => {
  const { base, head } = builds(t);
  writeFileSync(join(base, "idle-silent-2.json.refused"), "Error: not a measurement: the probe had closed 3 of the 5000 connections (they took 31.0 s to open)\n");
  const { markdown, status } = compare(base, head, { description: counting });
  assert.equal(status, 0);
  assert.match(markdown, /^\*\*Passes as counted\.\*\*/m);
  assert.ok(markdown.includes("### Runs that gave no figure\n\n- `idle-silent-2.json` on base: `not a measurement: the probe had closed 3 of the 5000 connections (they took 31.0 s to open)` (taken again, and counted)\n"), markdown);
});

test("output that is not the whole of the run its file is named for is no figure, on either build, and never a pass", (t) => {
  const whole = builds(t);
  const cut = (/** @type {string} */ side, /** @type {string} */ file, /** @type {(text: string) => string} */ change) => writeFileSync(join(side, file), change(printed(file, file.startsWith("idle") ? 10_280 : file.startsWith("allocations") ? [16_000, 16_000] : [20_000, 20_000, 20_001])));
  // Cut after its first count on base, after its frees' name on head, and before its last brace.
  cut(whole.base, "count-get.json", (text) => text.slice(0, text.indexOf(",20000")));
  cut(whole.head, "allocations-text.json", (text) => text.slice(0, text.indexOf("frees") + 7));
  cut(whole.head, "idle-request-2.json", (text) => text.trimEnd().slice(0, -1));
  // Whole, and of another run: 40 connections, and the silent reading where a request was asked.
  cut(whole.base, "idle-request-1.json", (text) => text.replace('"connections":5000', '"connections":40'));
  cut(whole.head, "idle-request-3.json", (text) => text.replace('"requests":1', '"requests":0'));
  // The sentence the kit prints for people, which reads as a figure and is not the JSON.
  writeFileSync(join(whole.base, "count-16-pipeline.json"), "pipeline            9000      9000      9000      0.9       243 in 1  9000 9000 9000\n");
  for (const description of [counting, "", measuring]) {
    const { markdown, status, holds } = compare(whole.base, whole.head, { description });
    assert.deepEqual([status, holds], [description === measuring ? 0 : 1, false], description);
    assert.doesNotMatch(verdict(markdown), /Passes|Would pass|would pass\./);
    const not = "(`the run's output is not the whole of the run asked for`)";
    for (const clause of [`\`get\`'s instructions has no figure on base ${not}`, `\`pipeline\`, 16 at a time's instructions has no figure on base ${not}`, `\`text\`'s allocations has no figure on head ${not}`, `idle memory after one request, run 1, has no figure on base ${not}`, `run 2, has no figure on head ${not}`, `run 3, has no figure on head ${not}`]) assert.ok(verdict(markdown).includes(clause), `${clause}\n${markdown}`);
    assert.ok(markdown.includes("| after one request | none | none |  |  |  | none 42,110,976 (42,110,976) 42,106,880 (42,106,880) | 42,102,784 (42,102,784) none none | no figure |"), markdown);
  }
  // A run that left nothing on both builds.
  const { base, head } = builds(t, (build, other) => {
    build.allocations.text = null;
    other.allocations.text = null;
  });
  const none = compare(base, head, { description: counting });
  assert.equal(none.status, 1);
  assert.ok(verdict(none.markdown).includes(`\`text\`'s allocations has no figure on base and head (\`the run left no output\`). ${readCounted} By`), none.markdown);
  assert.ok(none.markdown.includes("| `text` | none | none |  |  | none | none | no figure |"), none.markdown);
});

test("a probe that did not build is said once: against base it leaves the change uncounted, against head it fails the job", (t) => {
  const { base, head } = builds(t);
  const empty = mkdtempSync(join(tmpdir(), "request-cost-compare-"));
  t.after(() => rmSync(empty, { recursive: true, force: true }));
  writeFileSync(join(empty, "unbuilt"), "   Compiling probe v0.0.0\nerror[E0599]: no method named `kept_answers` found for struct `App`\nerror: could not compile `probe` (bin \"probe\") due to 1 previous error\n");
  const said = "the probe did not build against base (`error: could not compile 'probe' (bin \"probe\") due to 1 previous error`)";
  const counted = compare(empty, head, { description: counting });
  assert.equal(counted.status, 1);
  assert.equal(verdict(counted.markdown), `**Does not pass as counted:** ${said}. ${readCounted} By CONTRIBUTING.md (Pull requests, item 2.1) the change is then measured: the description says \`Request path: measured\`, gives what the measured way asks, and keeps these counts.`);
  assert.equal(counted.markdown.match(/\| no figure \|$/gm)?.length, CASES + DEEPS + CASES + READINGS);
  assert.ok(counted.markdown.split("\n").includes(`No answer to compare in ${names.map((name) => `\`${name}\``).join(", ")}.`));
  const measured = compare(empty, head, { description: measuring });
  assert.deepEqual([measured.status, measured.holds], [0, false]);
  assert.equal(verdict(measured.markdown), `**Declared measured: these counts are reported and decide nothing.** As counted they would not pass: ${said}. ${readMeasured}`);
  // Against head the job fails though the change is declared measured; what the built base lacks is still said.
  rmSync(join(base, "count-get.json"));
  const broken = compare(base, empty, { description: measuring });
  assert.equal(broken.status, 1);
  assert.equal(verdict(broken.markdown), `**Declared measured: these counts are reported and decide nothing.** As counted they would not pass: ${said.replace("base", "head")}; \`get\`'s instructions has no figure on base (\`the run left no output\`). ${readMeasured} The job fails whatever the description says: the probe is the kit's, and a change it no longer builds against changes it in the same pull request.`);
  // A build with nothing in its directory and no word of why lacks every figure and every answer.
  rmSync(join(empty, "unbuilt"));
  assert.equal(verdict(compare(base, empty, { description: counting }).markdown).match(/ has no (figure|answer) on (base and )?head /g)?.length, CASES + DEEPS + CASES + READINGS * RUNS + CASES);
  // The file being there is the failure: empty, and beside every figure and answer of a build
  // that ran all the same, it leaves that build none.
  const whole = builds(t);
  writeFileSync(join(whole.base, "unbuilt"), "");
  const marked = compare(whole.base, whole.head, { description: counting });
  assert.equal(marked.status, 1);
  assert.ok(verdict(marked.markdown).startsWith(`**Does not pass as counted:** the probe did not build against base (\`the build left no word of why\`). ${readCounted} By `), marked.markdown);
  assert.equal(marked.markdown.match(/\| no figure \|$/gm)?.length, CASES + DEEPS + CASES + READINGS);
  assert.doesNotMatch(marked.markdown, /^\| `get` \| 20,000 /m);
  writeFileSync(join(whole.head, "unbuilt"), "");
  assert.equal(compare(whole.base, whole.head, { description: measuring }).status, 1);
});

test("a change declared measured is reported and never failed on its figures", (t) => {
  const { base, head } = builds(t, (_, build) => {
    build.count.page = [30_000, 30_000, 30_000];
    build.allocations.page = [20_000, 20_000];
    build.idle.silent = [11_000, 11_000, 11_000];
  });
  const { markdown, status, holds } = compare(base, head, { description: measuring });
  assert.deepEqual([status, holds], [0, false]);
  assert.equal(verdict(markdown), `**Declared measured: these counts are reported and decide nothing.** As counted they would not pass: \`page\` runs 9,994 more instructions a request than base's 20,006, over the budget of 100 (+0.5%); \`page\` makes 4,000 more allocations in 1,000 requests (16,000 to 20,000); idle memory before any byte rises: the median of head's growths, 45,056,000 bytes over 5,000 connections, is above base's 13,209,600 by 31,846,400, more than the 16,384 allowed (the larger of base's span and four 4,096-byte pages). ${readMeasured}`);
  const inside = builds(t);
  assert.equal(verdict(compare(inside.base, inside.head, { description: measuring }).markdown), `**Declared measured: these counts are reported and decide nothing.** As counted they would pass. ${readMeasured}`);
  // The one line is the declaration where it stands, an example's fence as well: the verdict says where it was read.
  const fenced = compare(base, head, { description: "What changed.\n\n```\nRequest path: measured\n```\n" });
  assert.equal(fenced.status, 0);
  assert.ok(verdict(fenced.markdown).endsWith(" Read from the description: `Request path: measured`, at line 4."), fenced.markdown);
});

test("a description that declares no way fails only when the rule does not hold, and is told what was read and the line to add", (t) => {
  const inside = builds(t);
  const one = "exactly one line of its own in the description";
  // The line inside a sentence is no declaration line.
  const passes = compare(inside.base, inside.head, { description: "What changed and why. The job reads `Request path: counted` from a line of its own.\n" });
  assert.equal(passes.status, 0);
  assert.equal(verdict(passes.markdown), `**Would pass as counted.** Read from the description: no declaration line. Say the way on ${one}, \`Request path: counted\` or \`Request path: measured\` (CONTRIBUTING.md (Pull requests, item 2.1)).`);
  const high = builds(t, (_, build) => {
    build.count.get = [21_000, 21_000, 21_000];
  });
  // No description at all has no line; one that says the line and quotes it whole in an example
  // has two, and so has one that says both ways.
  const none = "no declaration line.";
  const two = (/** @type {number[]} */ ...at) => `2 declaration lines, at lines ${at.join(", ")}: a description holds one, so this one declares nothing.`;
  for (const [description, read] of /** @type {[string | undefined, string][]} */ ([
    [undefined, none],
    ["", none],
    ["Request path: measured\n\nThe line is written so:\n\n```\nRequest path: measured\n```\n", two(1, 6)],
    ["Request path: counted\nRequest path: measured\n", two(1, 2)],
  ])) {
    const fails = compare(high.base, high.head, { description });
    assert.equal(fails.status, 1);
    assert.equal(verdict(fails.markdown), `**Does not pass as counted:** \`get\` runs 1,000 more instructions a request than base's 20,000, over the budget of 100 (+0.5%). Read from the description: ${read} By CONTRIBUTING.md (Pull requests, item 2.1) such a change is measured: say \`Request path: measured\` on ${one}, and give what the measured way asks.`);
  }
});

test("pages that differ in the build's own hash alone are the same answer, and any other difference is still named", (t) => {
  const marked = (/** @type {Parameters<typeof markPages>[1]} */ alter, /** @type {string[] | undefined} */ mapped = []) => {
    const both = builds(t);
    markPages(both, alter, mapped);
    for (const side of [both.base, both.head]) {
      for (const file of readdirSync(join(side, "answers")).filter((name) => name.endsWith(".http"))) {
        bindAnswer(join(side, "answers", file), readFileSync(join(side, "answers", file)));
      }
    }
    const { status, markdown } = compare(both.base, both.head, { description: counting });
    assert.equal(status, 0, markdown);
    return markdown;
  };
  const same = marked();
  assert.doesNotMatch(same, /The two builds answer differently/);
  assert.match(same, /Compared without the build's own hash \(the runtime's URL and the shell key\): `page`, `page-prose`, .*`page-browser`/);
  const word = marked((text) => text.replace("\r\ncorten-shell:", "\r\nx-more: 1\r\ncorten-shell:"));
  assert.match(word, /The two builds answer differently in `page`/);
  assert.match(same, /in all \d+ cases, but for the build's own hash in the pages named next\./);
  // Pages carry no import map any more: one on either side, or on both, is compared as sent.
  for (const mapped of [["base"], ["head"], ["base", "head"]]) assert.match(marked(undefined, mapped), /The two builds answer differently in `page`, `page-prose`/);
});

test("builds that answer differently are said to and fail nothing; a case either build gave no whole answer to is not a pass", (t) => {
  const differ = builds(t);
  const post = join(differ.head, "answers", "post.http");
  const changed = Buffer.from(answer("post").latin1Slice().replace("date: -", "date: -\r\nvary: accept"), "latin1");
  writeFileSync(post, changed);
  bindAnswer(post, changed);
  const said = compare(differ.base, differ.head, { description: counting });
  assert.equal(said.status, 0);
  assert.match(said.markdown, /^\*\*Passes as counted\.\*\*.*\n\nThe two builds answer differently in `post`: a count of two builds that answer differently compares two different jobs, which the review weighs\.$/m);
  // No capture, an empty one on both builds (which are the same bytes), one cut short, and another case's.
  const { base, head } = builds(t);
  rmSync(join(base, "answers", "page.http"));
  // Identical page bytes on both builds do not qualify the public case without its policy.
  for (const side of [base, head]) writeFileSync(join(side, "answers", "page-public.http"), answer("page"));
  for (const side of [base, head]) writeFileSync(join(side, "answers", "text.http"), "");
  writeFileSync(join(head, "answers", "page-browser.http"), answer("page-browser").subarray(0, -9));
  writeFileSync(join(head, "answers", "post.http"), answer("pipeline"));
  // A head that says two bytes follow, and the one of them the case's body is; and a whole
  // answer with more after it.
  writeFileSync(join(base, "answers", "get.http"), "HTTP/1.1 200 OK\r\nContent-Length: 2\r\ndate: -\r\n\r\n3");
  writeFileSync(join(base, "answers", "pipeline.http"), Buffer.concat([answer("pipeline"), answer("pipeline")]));
  const not = "(`not one whole answer and no more`)";
  for (const description of [counting, "", measuring]) {
    const { markdown, status, holds } = compare(base, head, { description });
    assert.deepEqual([status, holds], [description === measuring ? 0 : 1, false], description);
    for (const clause of ["`post` has no answer on head (`not the body of post: \"ok\"`)", "`text` has no answer on base and head (`no capture`)", "`page` has no answer on base (`no capture`)", `\`page-browser\` has no answer on head ${not}`, `\`get\` has no answer on base ${not}`, `\`pipeline\` has no answer on base ${not}`]) assert.ok(verdict(markdown).includes(clause), `${clause}\n${markdown}`);
    assert.ok(verdict(markdown).includes("`page-public` has no answer on base and head (`not the public page's Cache-Control`)"));
    assert.match(markdown, /^No answer to compare in `get`, `post`, `pipeline`, `text`, `page`, `page-public`, `page-browser`\.$/m);
  }
});

test("silent refusal needs a present, empty capture on both builds", (t) => {
  const { base, head } = builds(t);
  assert.equal(compare(base, head, { description: counting }).status, 0);
  const missing = join(base, "answers", "unsendable-head-own.http");
  rmSync(missing);
  const absent = compare(base, head, { description: counting });
  assert.equal(absent.status, 1);
  assert.match(verdict(absent.markdown), /`unsendable-head-own` has no answer on base \(`no capture`\)/);
  writeFileSync(missing, "");
  writeFileSync(join(head, "answers", "unsendable-head-own.http"), answer("close-own"));
  const nonempty = compare(base, head, { description: counting });
  assert.equal(nonempty.status, 1);
  assert.match(verdict(nonempty.markdown), /`unsendable-head-own` has no answer on head \(`expected no answer bytes`\)/);
});

test("the comparison requires one OPTIONS answer and the declared CONNECT status", (t) => {
  const { base, head } = builds(t);
  assert.equal(compare(base, head, { description: counting }).status, 0);
  writeFileSync(join(head, "answers", "options-star.http"), Buffer.concat([answer("options-star"), Buffer.from("extra")]));
  writeFileSync(join(base, "answers", "connect-tunnel-own.http"), answer("connect-tunnel-own").latin1Slice().replace("501 Not Implemented", "400 Bad Request"), "latin1");
  const { status, markdown } = compare(base, head, { description: counting });
  assert.equal(status, 1);
  assert.match(verdict(markdown), /`options-star` has no answer on head \(`not one whole answer and no more`\)/);
  assert.match(verdict(markdown), /`connect-tunnel-own` has no answer on base \(`not a 501: HTTP\/1\.1 400 Bad Request`\)/);
});

test("matching public pages with Age on both builds are not unkept readings", (t) => {
  const { base, head } = builds(t);
  const kept = answer("page-public").latin1Slice().replace("date: -", "Age: 0\r\ndate: -");
  for (const side of [base, head]) writeFileSync(join(side, "answers", "page-public.http"), kept, "latin1");
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.ok(verdict(markdown).includes("`page-public` has no answer on base and head (`a kept public page (Age header)`)"));
});

test("matching mistakes in escaped prose cannot qualify a counted comparison", (t) => {
  const { base, head } = builds(t);
  for (const name of ["page-prose", "json-prose"]) {
    const wrong = answer(name).latin1Slice().replace("Hale", "Dale");
    for (const side of [base, head]) writeFileSync(join(side, "answers", `${name}.http`), wrong, "latin1");
  }
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  for (const name of ["page-prose", "json-prose"]) assert.ok(verdict(markdown).includes(`\`${name}\` has no answer on base and head (\`not the body`));
});

test("matching off-grid prefills cannot qualify a counted comparison", (t) => {
  const { base, head } = builds(t);
  const wrong = answer("prefill-f32").latin1Slice().replace('value="335545.10"', 'value="335545.09"');
  for (const side of [base, head]) writeFileSync(join(side, "answers", "prefill-f32.http"), wrong, "latin1");
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.match(verdict(markdown), /`prefill-f32` has no answer on base and head/);
});

/** A valid transport answer whose probe document is changed for a negative control.
 * @param {(html: string) => string} change */
function changedPrefill(change) {
  const wire = answer("prefill-f32").latin1Slice();
  const split = wire.indexOf("\r\n\r\n");
  const body = change(wire.slice(split + 4));
  const head = wire.slice(0, split).replace(/content-length: \d+/, `content-length: ${body.length}`);
  return `${head}\r\n\r\n${body}`;
}

test("a correct-looking second main cannot qualify an off-grid prefill", (t) => {
  const { base, head } = builds(t);
  const decoy = changedPrefill((body) => {
    const first = body.slice(body.indexOf("<main"), body.indexOf("</body>"));
    return body.replace(first, first.replace('value="335545.10"', 'value="335545.09"') + first);
  });
  for (const side of [base, head]) {
    writeFileSync(join(side, "answers", "prefill-f32.http"), decoy, "latin1");
  }
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.match(verdict(markdown), /`prefill-f32` has no answer on base and head/);
});

test("input text inside an unterminated attribute cannot qualify a prefill", (t) => {
  const { base, head } = builds(t);
  for (const broken of [
    changedPrefill((html) => html.replace("<main>", "<main data-x='>")),
    changedPrefill((html) => html.replace("</title>", "</title><meta data-x='>")),
    changedPrefill((html) => html.replace("</title>", "</title><script data-x='></script>")),
  ]) {
    for (const side of [base, head]) writeFileSync(join(side, "answers", "prefill-f32.http"), broken, "latin1");
    const { markdown, status, holds } = compare(base, head, { description: counting });
    assert.deepEqual([status, holds], [1, false]);
    assert.match(verdict(markdown), /`prefill-f32` has no answer on base and head/);
  }
});

test("equal screen captures with a non-JSON type cannot qualify a comparison", (t) => {
  const { base, head } = builds(t);
  const wrong = answer("screen-json").latin1Slice().replace("application/json", "text/plain");
  for (const side of [base, head]) writeFileSync(join(side, "answers", "screen-json.http"), wrong, "latin1");
  const { markdown, status, holds } = compare(base, head, { description: counting });
  assert.deepEqual([status, holds], [1, false]);
  assert.ok(verdict(markdown).includes("`screen-json` has no answer on base and head (`expected a single Content-Type of application/json`)"));
});

test("screen counters cannot qualify a missing capture or two matching wrongly encoded captures", (t) => {
  const { base, head } = builds(t);
  for (const wrong of [true, false]) {
    for (const side of [base, head]) {
      const file = join(side, "answers", "screen-json.http");
      if (wrong) writeFileSync(file, answer("screen-json").latin1Slice().replace("date: -", "Content-Encoding: gzip, br\r\ndate: -"), "latin1");
      else rmSync(file);
    }
    const { markdown, status, holds } = compare(base, head, { description: counting });
    assert.deepEqual([status, holds], [1, false]);
    assert.ok(verdict(markdown).includes(`\`screen-json\` has no answer on base and head (\`${wrong ? "expected one Content-Encoding coding" : "no capture"}\`)`));
    assert.match(markdown, /^\| `screen-json` \| [\d,]+ \| [\d,]+ \|/m);
    assert.match(markdown, /^\| `screen-json` \| 16\.00 \| 16\.00 \|/m);
  }
});

/** What a probe built without its own-http1 feature says when asked for the switch. */
const WITHOUT = "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1";
const OWNED = names.filter((name) => cases[name]?.own === true);
/** Writes, in place of each run and answer of a case with own_http1 on, what the kit writes when the build's probe cannot run it. @param {string} at */
function without(at) {
  writeFileSync(join(at, "own-http1"), "without\n");
  for (const { file, expect: of } of readings()) if (cases[of.case]?.own === true) writeFileSync(join(at, file), `${JSON.stringify({ ...of, unsupported: WITHOUT })}\n`);
  for (const name of OWNED) {
    rmSync(join(at, "answers", `${name}.http`));
    writeFileSync(join(at, "answers", `${name}.unsupported`), `${WITHOUT}\n`);
  }
}

test("turnover evidence cannot take away the waiver for kept connections on a legacy base", (t) => {
  const { base, head } = builds(t);
  without(base);
  const keptRows = (/** @type {string} */ markdown) => markdown.split("\n").filter((row) => {
    const name = /^\| `([^`]+-own)`/.exec(row)?.[1];
    return name === undefined ? /^\| [^|]+own_http1 on \|/.test(row) : !cases[name]?.turnover;
  });
  const both = compare(base, head, { description: counting });
  const kept = keptRows(both.markdown);
  assert.ok(kept.length > 0 && kept.every((row) => row.endsWith("| not compared |")));

  rmSync(join(base, "answers", "switch-own.unsupported"));
  rmSync(join(base, "count-switch-own.json"));
  writeFileSync(join(base, "allocations-close-own.json"), printed("allocations-close-own.json", [20_000, 20_000]));
  const broken = compare(base, head, { description: counting });
  assertMiss(broken, counting);
  assert.deepEqual(keptRows(broken.markdown), kept);
  assert.match(verdict(broken.markdown), /`switch-own` has no answer on base/);
});

test("a case with own_http1 on that base's probe could not run is not compared, and neither passes nor fails; one head's could not run is no figure", (t) => {
  // Head's rows with the switch on over the budget, up in allocations and up in idle memory: none is compared.
  const { base, head } = builds(t, (_, build) => {
    build.count["get-own"] = [30_000, 30_000, 30_000];
    build.allocations["post-own"] = [20_000, 16_000];
    build.idle["silent-own"] = [9_000, 9_000, 9_000];
  });
  without(base);
  const list = OWNED.map((name) => `\`${name}\``).join(", ");
  for (const description of [counting, "", measuring]) {
    const { markdown, status, holds } = compare(base, head, { description });
    assert.deepEqual([status, holds], [0, true], description);
    assert.ok(verdict(markdown).endsWith(` Not compared, so neither passed nor failed: ${list}, which base's probe could not run (\`${WITHOUT}\`).`), markdown);
  }
  const { markdown } = compare(base, head, { description: counting });
  assert.ok(verdict(markdown).startsWith(`**Passes as counted.** No case's instruction count rises by more than +0.5% of base's, no case's allocations rise, idle memory does not rise, and both builds gave every case compared its answer. ${readCounted} Not compared`), markdown);
  assert.ok(markdown.includes("| `get-own` | none | 30,000 |  |  | none | 30000 30000 30000 (0.9 s; others 243 in 1) | not compared |"), markdown);
  assert.ok(markdown.includes("| `pipeline-own`, 16 at a time | none | 8,000 |  |  | none | 8000 8000 8000 (0.9 s; others 243 in 1) | not compared |"), markdown);
  assert.ok(markdown.includes("| `post-own` | none | 20.00 |  |  | none | 20,000 and 16,000 frees | not compared |"), markdown);
  assert.ok(markdown.includes("| before any byte, own_http1 on | none | 36,864,000 |  |  |  | none none none | 36,864,000 (36,864,000) 36,864,000 (36,864,000) 36,864,000 (36,864,000) | not compared |"), markdown);
  // Every row of a case with the switch on, the one at a depth of 16 and the three idle readings, and no other.
  assert.equal(markdown.match(/\| not compared \|$/gm)?.length, OWNED.length + 1 + OWNED.length + 3);
  assert.ok(markdown.includes(`Both builds give the same answer, byte for byte with \`Date\` and non-static \`ETag\` masked, in ${CASES - OWNED.length} cases both ran.`), markdown);
  assert.doesNotMatch(markdown, /no figure|over the budget|\| rose \||not decided/);
  // Head's probe could not run what base's ran: no figure, which cannot be counted, as any other.
  const lost = builds(t);
  without(lost.head);
  // Neither build can run the switch: base's refusal still cannot supply figures for head.
  const neither = builds(t);
  without(neither.base);
  without(neither.head);
  for (const run of [lost, neither]) {
    for (const description of [counting, "", measuring]) {
      const fails = compare(run.base, run.head, { description });
      assertMiss(fails, description);
      assert.ok(verdict(fails.markdown).includes(`\`get-own\`'s instructions has no figure on head (\`${WITHOUT}\`)`), fails.markdown);
      assert.ok(verdict(fails.markdown).includes(`\`get-own\` has no answer on head (\`${WITHOUT}\`)`), fails.markdown);
      assert.doesNotMatch(fails.markdown, /not compared/);
    }
  }
  // Only a case with the switch on is one a build may not run, and only in the probe's own words
  // and as the whole of the run asked for: anything else is no figure, and no answer.
  const other = builds(t);
  writeFileSync(join(other.base, "count-get.json"), `${JSON.stringify({ ...expect["count-get.json"], unsupported: WITHOUT })}\n`);
  writeFileSync(join(other.base, "count-get-own.json"), `${JSON.stringify({ ...expect["count-get-own.json"], unsupported: "the probe would rather not" })}\n`);
  writeFileSync(join(other.base, "count-unstaged-own.json"), `${JSON.stringify({ ...expect["count-unstaged-own.json"], unsupported: WITHOUT, counts: [1] })}\n`);
  writeFileSync(join(other.base, "allocations-post-own.json"), `${JSON.stringify({ ...expect["allocations-post-own.json"], depth: 16, unsupported: WITHOUT })}\n`);
  rmSync(join(other.base, "answers", "pipeline.http"));
  writeFileSync(join(other.base, "answers", "pipeline.unsupported"), `${WITHOUT}\n`);
  const refused = compare(other.base, other.head, { description: counting });
  assert.equal(refused.status, 1);
  const not = "(`the run's output is not the whole of the run asked for`)";
  for (const clause of [`\`get\`'s instructions has no figure on base ${not}`, `\`get-own\`'s instructions has no figure on base ${not}`, `\`unstaged-own\`'s instructions has no figure on base ${not}`, `\`post-own\`'s allocations has no figure on base ${not}`, "`pipeline` has no answer on base (`no capture`)"]) {
    assert.ok(verdict(refused.markdown).includes(clause), `${clause}\n${refused.markdown}`);
  }
  assert.doesNotMatch(refused.markdown, /not compared/);
});

/** @param {ReturnType<typeof compare>} result @param {string} description */
function assertMiss({ markdown, status, holds }, description) {
  assert.deepEqual([status, holds], [description === measuring ? 0 : 1, false], `${description}\n${verdict(markdown)}`);
  assert.match(verdict(markdown), description === measuring ? /As counted they would not pass:/ : /^\*\*Does not pass as counted:/);
}

test("a base without the switch cannot hide a missing or invalid head reading or answer", (t) => {
  const { base, head } = builds(t);
  without(base);
  // The reviewer's missing count, capture and one idle sample, plus malformed head evidence.
  for (const file of ["count-get-own.json", "answers/get-own.http", "idle-silent-own-2.json"]) rmSync(join(head, file));
  writeFileSync(join(head, "allocations-post-own.json"), "{}");
  writeFileSync(join(head, "answers/post-own.http"), answer("pipeline"));
  for (const description of [counting, "", measuring]) {
    const result = compare(base, head, { description });
    assertMiss(result, description);
    for (const clause of ["`get-own`'s instructions has no figure on head", "`get-own` has no answer on head", "idle memory before any byte, own_http1 on, run 2, has no figure on head", "`post-own`'s allocations has no figure on head", "`post-own` has no answer on head"]) {
      assert.ok(verdict(result.markdown).includes(clause), `${clause}\n${verdict(result.markdown)}`);
    }
    assert.match(result.markdown, /^\| before any byte, own_http1 on \|.*\| no figure \|$/m);
  }
});

test("a base without Router::of leaves server-alone unavailable, not a comparison result", (t) => {
  const { base, head } = builds(t);
  for (const { file, expect: of } of readings().filter(({ expect: reading }) => reading.case === "server-alone-get")) {
    writeFileSync(join(base, file), `${JSON.stringify({ ...of, unsupported: SERVER_ALONE_REFUSAL })}\n`);
  }
  rmSync(join(base, "answers", "server-alone-get.http"));
  rmSync(join(base, "answers", "server-alone-get.http.connection"));
  writeFileSync(join(base, "answers", "server-alone-get.unsupported"), `${SERVER_ALONE_REFUSAL}\n`);
  const result = compare(base, head, { description: counting });
  assert.deepEqual([result.status, result.holds], [0, true]);
  assert.match(verdict(result.markdown), /Not compared, so neither passed nor failed: `server-alone-get`/);
  assert.match(result.markdown, /^\| `server-alone-get` \|.*\| not compared \|$/m);
});

test("every switch-on row validates head's evidence the same way with or without a capable base", (t) => {
  const idle = ["after one request", "after three of a browser's requests", "before any byte"].map((what) => `${what}, own_http1 on`);
  const figures = readings().filter(({ expect: of }) => cases[of.case]?.own);
  const tableRows = (/** @type {string} */ markdown) => markdown.split("\n").filter((line) => /^\| (?:`[^`]+-own`|.*own_http1 on \|)/.test(line));
  const rule = (/** @type {string} */ row) => row.split("|").at(-2)?.trim();
  const { base } = builds(t);
  const absent = builds(t).base;
  without(absent);
  for (const state of ["valid", "missing", "malformed", "wrong case", "refused", "mixed pages", "large pages", "two samples", "resident only", "missing live"]) {
    const { head } = builds(t);
    const samplesOnly = ["mixed pages", "large pages", "two samples", "resident only", "missing live"].includes(state);
    for (const { file, expect: of } of figures) {
      const at = join(head, file);
      if (state === "missing" || (state === "two samples" && of.kind === "idle-allocator" && file.endsWith("-2.json"))) rmSync(at);
      else if (state === "malformed") writeFileSync(at, "{");
      else if (state === "wrong case") writeFileSync(at, printed(file, of.kind === "instructions" ? [20_000, 20_000, 20_000] : of.kind === "allocations" ? [16_000, 16_000] : 10, 4_096).replace(`"case":"${of.case}"`, '"case":"other"'));
      else if (state === "refused") writeFileSync(at, `${JSON.stringify({ ...of, unsupported: WITHOUT })}\n`);
      else if (state === "two samples" && of.kind === "instructions") writeFileSync(at, printed(file, [20_000, 20_000]));
      else if (of.kind === "idle-allocator" && (state === "large pages" || (state === "mixed pages" && file.endsWith("-2.json")))) writeFileSync(at, printed(file, 10, 65_536));
      else if (of.kind === "idle-allocator" && file.endsWith("-2.json") && (state === "resident only" || state === "missing live")) {
        const run = JSON.parse(readFileSync(at, "utf8"));
        if (state === "resident only") {
          run.kind = "idle";
          delete run.allocator;
          delete run.sweepNanos;
        } else delete run.allocator.live;
        writeFileSync(at, JSON.stringify(run));
      }
    }
    for (const name of OWNED) {
      const at = join(head, "answers", `${name}.http`);
      if (state === "missing" || state === "refused") rmSync(at);
      if (state === "malformed") writeFileSync(at, cases[name]?.turnover === "no-answer" ? "H" : answer(name).subarray(0, -1));
      if (state === "wrong case") writeFileSync(at, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
      if (state === "refused") writeFileSync(join(head, "answers", `${name}.unsupported`), `${WITHOUT}\n`);
    }
    for (const description of [counting, measuring, ""]) {
      const waived = compare(absent, head, { description });
      const ordinary = compare(base, head, { description });
      const context = `${state}, ${description.trim() || "no declaration"}`;
      const rows = tableRows(waived.markdown);
      const usual = tableRows(ordinary.markdown);
      assert.equal(rows.length, OWNED.length * 2 + 1 + idle.length, context);
      for (const [at, row] of rows.entries()) {
        const what = row.split("|")[1]?.trim();
        const isIdle = idle.some((label) => label === what);
        const isCount = at < OWNED.length + 1;
        const expected = state === "valid" || (samplesOnly && !isIdle && !(state === "two samples" && isCount))
          ? "not compared"
          : isIdle && (state === "mixed pages" || state === "large pages") ? "not decided" : "no figure";
        assert.equal(rule(row), expected, `${context}: ${row}`);
        assert.equal(rule(/** @type {string} */ (usual[at])), expected === "not compared" ? "" : expected, context);
        if (expected === "not decided") {
          const why = state === "mixed pages" ? "its runs read pages of 4,096 and 65,536 bytes, and the rule compares runs of one page size" : "not a gate reading: four 65536-byte pages over 5000 connections are more than four bytes a connection; open at least 65536";
          assert.ok(verdict(waived.markdown).includes(`idle memory ${what} is not decided (\`${why}\`)`), `${context}: ${verdict(waived.markdown)}`);
        }
      }
      const quoted = OWNED.map((name) => `\`${name}\``);
      if (state === "valid" || samplesOnly) {
        assert.ok(waived.markdown.includes(`in ${CASES - OWNED.length} cases both ran.`), context);
        assert.doesNotMatch(waived.markdown, /No answer to compare/);
      } else {
        for (const result of [waived, ordinary]) {
          assert.ok(result.markdown.includes(`No answer to compare in ${quoted.join(", ")}.`), context);
          for (const name of quoted) assert.ok(verdict(result.markdown).includes(`${name} has no answer on head`), context);
        }
      }
      for (const result of [waived, ordinary]) {
        if (state === "valid") assert.deepEqual([result.status, result.holds], [0, true], context);
        else assertMiss(result, description);
      }
    }
  }
});

test("a refusal among figures and answers is not a capability and cannot hide a head rise", (t) => {
  const { base, head } = builds(t, (_, build) => {
    build.count["get-own"] = [30_000, 30_000, 30_000];
  });
  // The reviewer's lone refusal, with the valid answer and all other readings still present.
  writeFileSync(join(base, "count-get-own.json"), `${JSON.stringify({ ...expect["count-get-own.json"], unsupported: WITHOUT })}\n`);
  for (const description of [counting, "", measuring]) {
    const result = compare(base, head, { description });
    assertMiss(result, description);
    assert.match(verdict(result.markdown), /`get-own`'s instructions has no figure on base/);
    assert.doesNotMatch(result.markdown, /not compared/);
  }
  // Another row still has two figures and must be decided by the usual budget.
  writeFileSync(join(head, "count-post-own.json"), printed("count-post-own.json", [30_000, 30_000, 30_000]));
  assert.match(verdict(compare(base, head).markdown), /`post-own` runs .* over the budget/);
});

test("only the build record and every exact refusal together establish the absent capability", (t) => {
  const { base, head } = builds(t);
  without(base);
  const record = join(base, "own-http1");
  const capture = join(base, "answers", "pipeline-own.http");
  const refusal = join(base, "answers", "pipeline-own.unsupported");
  const idle = join(base, "idle-silent-own-2.json");
  const sample = `${JSON.stringify({ ...expect["idle-silent-own-2.json"], unsupported: WITHOUT })}\n`;
  for (const [breakEvidence, restore] of /** @type {[() => void, () => void][]} */ ([
    [() => rmSync(record), () => writeFileSync(record, "without\n")],
    [() => writeFileSync(record, "with\n"), () => writeFileSync(record, "without\n")],
    [() => writeFileSync(capture, answer("pipeline-own")), () => rmSync(capture)],
    [() => writeFileSync(refusal, `${WITHOUT}\nunexpected\n`), () => writeFileSync(refusal, `${WITHOUT}\n`)],
    [() => rmSync(idle), () => writeFileSync(idle, sample)],
    [() => writeFileSync(idle, sample.replace(WITHOUT, "NO own_http1: other")), () => writeFileSync(idle, sample)],
  ])) {
    breakEvidence();
    for (const description of [counting, "", measuring]) {
      const result = compare(base, head, { description });
      assertMiss(result, description);
      assert.doesNotMatch(result.markdown, /not compared/);
    }
    restore();
  }
});

const SUM = "e59d3e11".padEnd(64, "0");
const OTHER = "0e1f2a3b".padEnd(64, "9");
/** Writes each build's `sha256` as job.sh does, or leaves none where it is null. @param {{ base: string, head: string }} at @param {string | null} base @param {string | null} head */
function sums(at, base, head) {
  for (const [side, text] of /** @type {const} */ ([["base", base], ["head", head]])) {
    if (text === null) rmSync(join(at[side], "sha256"), { force: true });
    else writeFileSync(join(at[side], "sha256"), text);
  }
}

test("a single verified observation reports only the head readings, and fails on missing evidence", (t) => {
  const at = builds(t);
  sums(at, `${SUM}\n`, `${SUM}\n`);
  for (const side of [at.base, at.head]) writeFileSync(join(side, "own-http1"), "with\n");
  // A base file must not be mistaken for a second observation or fill a missing head row.
  rmSync(join(at.base, "answers", "get.http"));
  const options = { description: measuring, collection: `single ${SUM} with\n` };
  const single = compare(at.base, at.head, options);
  assert.deepEqual([single.status, single.holds], [0, true]);
  assert.match(single.markdown, /Only head's probe was run\. Its evidence is complete\./);
  assert.match(single.markdown, /^\| Case \| Observed median \| Counts \|$/m);
  assert.match(single.markdown, /^\| `get` \| 20,000 \|/m);
  assert.doesNotMatch(single.markdown, /As two builds|Base's counts|Base's runs|^base,|Difference/mi);

  rmSync(join(at.head, "allocations-get.json"));
  rmSync(join(at.head, "idle-silent-1.json"));
  rmSync(join(at.head, "answers", "get.http"));
  const incomplete = compare(at.base, at.head, options);
  assert.deepEqual([incomplete.status, incomplete.holds], [1, false]);
  assert.match(incomplete.markdown, /Its evidence is incomplete: .*allocations has no figure on head.*idle memory .* has no figure on head.*`get` has no answer on head/);
});

function hostedPair(t, single = false, id = { run: "123", attempt: "2", merge: "a".repeat(40), base: "b".repeat(40), head: "c".repeat(40) }) {
  const at = builds(t);
  const root = dirname(at.base);
  const hash = (text) => createHash("sha256").update(text).digest("hex");
  const probes = ["probe", single ? "probe" : "other probe"];
  mkdirSync(join(root, "bin"));
  for (const [i, side] of ["base", "head"].entries()) {
    writeFileSync(join(at[side], "commit"), id[side] + "\n");
    writeFileSync(join(at[side], "sha256"), hash(probes[i]) + "\n");
    writeFileSync(join(at[side], "own-http1"), "with\n");
    writeFileSync(join(root, "bin", id[side]), probes[i]);
    writeFileSync(join(root, "bin", id[side] + ".own-http1"), "with\n");
  }
  const collection = single ? `single ${hash(probes[0])} with\n` : `pair ${probes.map(hash).join(" ")}\n`;
  writeFileSync(join(root, "collection"), collection);
  writeFileSync(join(root, "seconds"), "build base 6\nbuild head 5\nanswers 2\nreadings 1\n");
  const artifacts = { kept: join(root, "kept-artifact"), turnover: join(root, "turnover-artifact") };
  const seal = () => {
    for (const [i, part] of ["kept", "turnover"].entries()) {
      const plan = readings({ part }).map(({ file, script, options }) => [file, script, ...options].join(" "));
      writeFileSync(join(root, "readings"), plan.join("\n") + "\n");
      sealShard(root, part, artifacts[part], id, { cpu: i, model: `test CPU ${i}`, valgrind: "valgrind-test", node: process.version });
    }
  };
  const out = join(root, "assembled");
  return { at, root, id, out, artifacts, collection, seal };
}

test("the two hosted artifacts reproduce the ordinary verdict without mixing probes or CPUs", (t) => {
  for (const single of [false, true]) {
    const { at, root, id, out, artifacts, collection, seal } = hostedPair(t, single);
    restoreProbes(root, id);
    seal();
    assembleShards(root, artifacts, out, id);
    const options = { description: counting, collection };
    const expected = compare(at.base, at.head, options);
    assert.equal(expected.status, 0);
    assert.deepEqual(compare(join(out, "base"), join(out, "head"), options), expected);
    assert.equal(existsSync(join(out, "base", "answers", "get.http")), !single);
    assert.deepEqual(JSON.parse(readFileSync(join(out, "runners.json"), "utf8")).map((r) => [r.part, r.cpu]), [["kept", 0], ["turnover", 1]]);
  }
});

test("the hosted commands agree on the exact merge, pair and attempt", { skip: process.platform !== "linux" }, (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "request-cost-hosted-checkout-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const tools = join(cwd, "tools");
  mkdirSync(tools);
  writeFileSync(join(tools, "valgrind"), "#!/bin/sh\nprintf '%s\\n' 'fixture-valgrind'\n", { mode: 0o755 });
  const env = fixtureGitEnv({ PATH: tools + ":" + process.env.PATH, GITHUB_RUN_ID: "123", GITHUB_RUN_ATTEMPT: "2" });
  // Only stops a command that hangs. Sealing copies hundreds of small files, which took more than
  // 10 s on a busy disk.
  const run = (program, args, vars = {}) => {
    const result = spawnSync(program, args, { cwd, env: { ...env, ...vars }, encoding: "utf8", timeout: 60_000 });
    assert.ifError(result.error);
    return result;
  };
  const git = (...args) => {
    const result = run("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args]);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  const commit = (message) => {
    git("commit", "--allow-empty", "-qm", message);
    return git("rev-parse", "HEAD");
  };
  git("init", "-qb", "main");
  const base = commit("fork point");
  git("switch", "-qc", "change");
  const head = commit("PR head");
  git("switch", "-q", "main");
  const firstParent = commit("main advanced");
  git("merge", "--no-ff", "--no-edit", "change");
  const merge = git("rev-parse", "HEAD");
  assert.notEqual(base, firstParent);
  const { root, out, artifacts, collection } = hostedPair(t, false, { run: "123", attempt: "2", merge, base, head });
  const shard = (args, vars = {}) => run(process.execPath, [join(kit, "shards.mjs"), ...args], { GITHUB_SHA: merge, ...vars });
  const wrong = shard(["restore", root], { GITHUB_SHA: head });
  assert.equal(wrong.status, 1);
  assert.match(wrong.stderr, /checkout differs from hosted merge commit/);
  const restore = shard(["restore", root]);
  assert.equal(restore.status, 0, restore.stderr);
  for (const part of /** @type {const} */ (["kept", "turnover"])) {
    const plan = readings({ part }).map(({ file, script, options }) => [file, script, ...options].join(" ")).join("\n");
    writeFileSync(join(root, "readings"), plan + "\n");
    const seal = shard(["seal", root, part, artifacts[part], "0"]);
    assert.equal(seal.status, 0, seal.stderr);
  }
  const args = ["assemble", root, artifacts.kept, artifacts.turnover, out];
  const stale = shard(args, { GITHUB_RUN_ATTEMPT: "3" });
  assert.equal(stale.status, 1);
  assert.match(stale.stderr, /shard receipt or evidence does not match/);
  assert.equal(existsSync(out), false);
  const assembled = shard(args);
  assert.equal(assembled.status, 0, assembled.stderr);
  const verdict = compare(join(out, "base"), join(out, "head"), { description: counting, collection });
  assert.equal(verdict.status, 0, verdict.markdown);
});

test("hosted assembly refuses missing, swapped, stale, or changed shard evidence before producing a verdict", (t) => {
  const { root, id, out, artifacts, seal } = hostedPair(t);
  seal();
  assert.throws(() => assembleShards(root, { ...artifacts, turnover: join(root, "missing") }, out, id), /cannot read a shard receipt/);
  assert.throws(() => assembleShards(root, { ...artifacts, turnover: artifacts.kept }, out, id), /does not match/);
  assert.throws(() => assembleShards(root, artifacts, out, { ...id, attempt: "3" }), /does not match/);
  assert.throws(() => assembleShards(root, artifacts, out, { ...id, merge: "d".repeat(40) }), /does not match/);
  const foreign = join(artifacts.turnover, "head", "count-get.json");
  writeFileSync(foreign, "unlisted");
  assert.throws(() => assembleShards(root, artifacts, out, id), /unexpected shard artifact entry/);
  unlinkSync(foreign);
  const expected = join(artifacts.kept, "head", "count-get.json");
  writeFileSync(expected, "substitute a figure");
  assert.throws(() => assembleShards(root, artifacts, out, id), /does not match/);
  unlinkSync(expected);
  assert.throws(() => assembleShards(root, artifacts, out, id), /does not match/);
  assert.equal(existsSync(out), false);
});

test("a different verified probe pair cannot reuse already sealed hosted artifacts", (t) => {
  const { at, root, id, out, artifacts, seal } = hostedPair(t);
  seal();
  const replacement = "different verified probe";
  writeFileSync(join(root, "bin", id.head), replacement);
  writeFileSync(join(at.head, "sha256"), createHash("sha256").update(replacement).digest("hex") + "\n");
  restoreProbes(root, id);
  assert.throws(() => assembleShards(root, artifacts, out, id), /does not match/);
  assert.equal(existsSync(out), false);
});

test("an unbuilt head cannot contribute readings but still receives the ordinary failure report", (t) => {
  const { at, root, id, out, artifacts, seal } = hostedPair(t);
  const collection = `pair ${readFileSync(join(at.base, "sha256"), "utf8").trim()} unbuilt\n`;
  unlinkSync(join(at.head, "sha256"));
  writeFileSync(join(at.head, "unbuilt"), "fixture failed to build\n");
  writeFileSync(join(root, "collection"), collection);
  seal();
  assembleShards(root, artifacts, out, id);
  assert.equal(existsSync(join(out, "head", "count-get.json")), false);
  const result = compare(join(out, "base"), join(out, "head"), { description: counting, collection });
  assert.equal(result.status, 1);
  assert.match(result.markdown, /fixture failed to build/);
});

test("hosted assembly cannot turn a reading absent at collection time into a counted pass", (t) => {
  const { at, root, id, out, artifacts, collection, seal } = hostedPair(t);
  unlinkSync(join(at.head, "allocations-quiet-timeout-own.json"));
  seal();
  assembleShards(root, artifacts, out, id);
  const result = compare(join(out, "base"), join(out, "head"), { description: counting, collection });
  assert.equal(result.status, 1);
  assert.match(verdict(result.markdown), /quiet-timeout-own.*allocations has no figure on head/);
});

test("a body-reset syscall refusal survives hosted evidence sealing and leaves no figure", async (t) => {
  const { at, root, id, out, artifacts, collection, seal } = hostedPair(t);
  const file = "count-body-reset-own.json";
  const refused = `${file}.refused`;
  const reason = "body reset trace has an unsupported syscall at warmup entry 1: sys_accept4 (43), args [dec:1, hex:10, hex:1, dec:6]; expected accept4";
  const row = "SYSCALL[7,1](43) sys_accept4 ( 3, 0x1ffefeddb0, 0x0, 526336 ) [sync] --> Success(0x4)";
  await assert.rejects(checkBodyResets([row], { head: 37, first: 1, connections: 1 }), error => {
    assert.ok(error instanceof Error);
    assert.equal(error.message, reason);
    // job.sh saves the first Error: line and discards the failed reading.
    writeFileSync(join(at.head, refused), `${error}\n`);
    unlinkSync(join(at.head, file));
    return true;
  });
  seal();
  assert.equal(readFileSync(join(artifacts.turnover, "head", refused), "utf8"), `Error: ${reason}\n`);
  assembleShards(root, artifacts, out, id);
  const result = compare(join(out, "base"), join(out, "head"), { description: counting, collection });
  assert.deepEqual([result.status, result.holds], [1, false]);
  assert.match(verdict(result.markdown), /body-reset-own.*instructions has no figure on head/);
  assert.ok(result.markdown.includes(`- \`${file}\` on head: \`${reason}\`\n`));
  assert.doesNotMatch(result.markdown, /1ffefeddb0/);
});

test("hosted restoration and sealing require the exact probe bytes and the requested plan", (t) => {
  const { root, id, artifacts } = hostedPair(t);
  const binary = join(root, "bin", id.head);
  writeFileSync(binary, "different bytes");
  assert.throws(() => restoreProbes(root, id), /probe checksum differs/);
  writeFileSync(binary, "other probe");
  writeFileSync(join(root, "readings"), "wrong plan\n");
  assert.throws(() => sealShard(root, "kept", artifacts.kept, id, { cpu: 0, model: "test", valgrind: "valgrind-test", node: process.version }), /wrong plan/);
  assert.equal(existsSync(artifacts.kept), false);
});

test("a single-observation receipt cannot change the verdict for different, failed, or unverified builds", (t) => {
  const at = builds(t);
  const collection = `single ${SUM} with\n`;
  for (const head of [`${OTHER}\n`, null, `${SUM}\n\n`]) {
    sums(at, `${SUM}\n`, head);
    assert.throws(() => compare(at.base, at.head, { collection }), /receipt does not match the builds/);
  }
  sums(at, `${SUM}\n`, `${SUM}\n`);
  for (const side of [at.base, at.head]) writeFileSync(join(side, "own-http1"), "with\n");
  assert.throws(() => compare(at.base, at.head, { collection: `${collection}\n` }), /receipt does not match/);
  writeFileSync(join(at.head, "unbuilt"), "build failed\n");
  assert.throws(() => compare(at.base, at.head, { collection }), /receipt does not match/);
});

test("a single receipt requires both valid saved capabilities, bound to the original reading", (t) => {
  const at = builds(t);
  sums(at, `${SUM}\n`, `${SUM}\n`);
  const collection = `single ${SUM} with\n`;
  const base = join(at.base, "own-http1");
  const head = join(at.head, "own-http1");
  writeFileSync(base, "with\n");
  assert.throws(() => compare(at.base, at.head, { collection }), /matching valid HTTP\/1 capability records/);
  writeFileSync(head, "without\n");
  assert.throws(() => compare(at.base, at.head, { collection }), /matching valid HTTP\/1 capability records/);
  writeFileSync(base, "without\n");
  assert.throws(() => compare(at.base, at.head, { collection }), /receipt does not match/);
  for (const file of [base, head]) writeFileSync(file, "with\n\n");
  assert.throws(() => compare(at.base, at.head, { collection }), /matching valid HTTP\/1 capability records/);
});

test("the hosted report CLI refuses a missing or replaced collection receipt without a legacy verdict", (t) => {
  const at = builds(t);
  sums(at, `${SUM}\n`, `${SUM}\n`);
  for (const side of [at.base, at.head]) writeFileSync(join(side, "own-http1"), "with\n");
  const receipt = join(dirname(at.base), "collection");
  const run = () => spawnSync(process.execPath, [join(kit, "compare.mjs"), at.base, at.head, "--collection", receipt], { encoding: "utf8" });
  writeFileSync(receipt, `single ${SUM} with\n`);
  assert.equal(run().status, 0);
  rmSync(join(at.head, "allocations-get.json"));
  const incomplete = run();
  assert.equal(incomplete.status, 1);
  assert.match(incomplete.stdout, /Its evidence is incomplete/);
  rmSync(receipt);
  const missing = run();
  assert.deepEqual([missing.status, missing.stdout, missing.stderr], [1, "", "missing collection receipt\n"]);
  writeFileSync(receipt, `pair ${SUM} ${SUM}\n`);
  const replaced = run();
  assert.equal(replaced.status, 1);
  assert.equal(replaced.stdout, "");
  assert.match(replaced.stderr, /collection receipt does not match/);
});

test("the pair receipt preserves a distinct-build regression and refuses changed or unverified hashes", (t) => {
  const at = builds(t, (_, head) => { head.count.page = [30_000, 30_000, 30_000]; });
  sums(at, `${SUM}\n`, `${OTHER}\n`);
  const ordinary = compare(at.base, at.head);
  assert.equal(ordinary.status, 1);
  const collection = `pair ${SUM} ${OTHER}\n`;
  assert.deepEqual(compare(at.base, at.head, { collection }), ordinary);
  sums(at, `${SUM}\n`, `${"3".repeat(64)}\n`);
  assert.throws(() => compare(at.base, at.head, { collection }), /receipt does not match/);
  sums(at, `${SUM}\n`, null);
  assert.throws(() => compare(at.base, at.head, { collection }), /receipt does not match/);
  writeFileSync(join(at.head, "unbuilt"), "build failed\n");
  assert.deepEqual(compare(at.base, at.head, { collection: `pair ${SUM} unbuilt\n` }), compare(at.base, at.head));
});

test("base and head that are one binary pass under any declaration, whatever their figures, and say nothing was compared", (t) => {
  const inside = builds(t);
  const missing = builds(t, (_, build) => {
    build.count.page = [30_000, 30_000, 30_000];
    build.allocations.page = [20_000, 20_000];
    build.idle.silent = [11_000, 11_000, 11_000];
    build.count.text = null;
  });
  for (const at of [inside, missing]) sums(at, `${SUM}\n`, `${SUM}\n`);
  const post = join(missing.head, "answers", "post.http");
  const changed = Buffer.from(answer("post").latin1Slice().replace("date: -", "date: -\r\nvary: accept"), "latin1");
  writeFileSync(post, changed);
  bindAnswer(post, changed);
  rmSync(join(missing.head, "answers", "get.http"));
  const one = "**One binary: nothing compared.** Base and head built the same probe, byte for byte (SHA-256 `" + SUM + "`), so any figures below are the runner's readings of one binary and decide nothing, whatever the description declares (README.md, The hosted job). As two builds the rule would ";
  for (const [description, read] of /** @type {[string, string][]} */ ([[counting, readCounted], [measuring, readMeasured], ["", "Read from the description: no declaration line."]])) {
    const passes = compare(inside.base, inside.head, { description });
    assert.deepEqual([passes.status, passes.holds], [0, true], description);
    assert.equal(verdict(passes.markdown), `${one}pass. ${read}`);
    assert.match(passes.markdown, /^Both readings recorded the same answer,/m);
    // What would miss as two builds is still read, as an A/A of the runner, and fails nothing.
    const would = compare(missing.base, missing.head, { description });
    assert.deepEqual([would.status, would.holds], [0, false], description);
    assert.ok(verdict(would.markdown).startsWith(`${one}not pass: \`text\`'s instructions has no figure on head (\`the run left no output\`); \`page\` runs 9,994 more instructions a request than base's 20,006,`), would.markdown);
    assert.ok(verdict(would.markdown).endsWith(`more than the 16,384 allowed (the larger of base's span and four 4,096-byte pages); \`get\` has no answer on head (\`no capture\`). ${read}`), would.markdown);
    assert.match(would.markdown, /^The tables below show the available readings from two runs of one binary, not a comparison of two binaries\.$/m);
    assert.match(would.markdown, /^Readings of the same binary recorded different answers in `post`\. One or both readings recorded no answer in `get`\.$/m);
    assert.doesNotMatch(would.markdown, /compares two different jobs|No answer to compare/);
    assert.match(would.markdown, /^\| `page` \| 20,006 \| 30,000 \| \+9,994 /m);
  }
});

test("two checksums, or one missing or not a checksum on either build, are compared as two binaries, exactly as with none", (t) => {
  const high = builds(t, (_, build) => {
    build.count.get = [21_000, 21_000, 21_000];
  });
  const inside = builds(t);
  /** The markdown with no checksum on either build. */
  const plain = Object.fromEntries([counting, measuring, ""].flatMap((description) => [[`high ${description}`, compare(high.base, high.head, { description })], [`inside ${description}`, compare(inside.base, inside.head, { description })]]));
  for (const [base, head] of /** @type {[string | null, string | null][]} */ ([
    [`${SUM}\n`, `${OTHER}\n`],
    [`${SUM}\n`, null],
    [null, `${SUM}\n`],
    [`${SUM.toUpperCase()}\n`, `${SUM.toUpperCase()}\n`],
    [SUM, SUM],
    [`${SUM.slice(1)}\n`, `${SUM.slice(1)}\n`],
    [`${SUM}  /builds/bin/probe\n`, `${SUM}  /builds/bin/probe\n`],
    [`${SUM}\n\n`, `${SUM}\n\n`],
    ["\n", "\n"],
    ["", ""],
  ])) {
    for (const [name, at] of /** @type {const} */ ([["high", high], ["inside", inside]])) {
      sums(at, base, head);
      for (const description of [counting, measuring, ""]) {
        const found = compare(at.base, at.head, { description });
        assert.deepEqual(found, plain[`${name} ${description}`], `${name} ${JSON.stringify([base, head, description])}`);
      }
    }
  }
  // A build that did not build has no checksum, whatever its directory holds beside `unbuilt`.
  sums(high, `${SUM}\n`, `${SUM}\n`);
  writeFileSync(join(high.base, "unbuilt"), "the build failed, error: could not compile the probe\n");
  assert.ok(verdict(compare(high.base, high.head, { description: counting }).markdown).startsWith("**Does not pass as counted:** the probe did not build against base"));
  rmSync(join(high.base, "unbuilt"));
  writeFileSync(join(high.head, "unbuilt"), "the build failed, error: could not compile the probe\n");
  assert.equal(compare(high.base, high.head, { description: measuring }).status, 1);
});

for (const unusable of ["a directory", "unreadable"]) {
  const skip = unusable === "unreadable" && (process.platform !== "linux" || process.getuid?.() === 0) && "needs unprivileged Linux";
  test(`sha256 that is ${unusable} does not establish one binary or fail the comparison`, { skip }, (t) => {
    const at = builds(t);
    const expected = compare(at.base, at.head, { description: counting });
    for (const [good, bad] of /** @type {const} */ ([["base", "head"], ["head", "base"]])) {
      const file = join(at[bad], "sha256");
      writeFileSync(join(at[good], "sha256"), `${SUM}\n`);
      if (unusable === "a directory") mkdirSync(file);
      else {
        writeFileSync(file, `${SUM}\n`);
        chmodSync(file, 0o000);
      }
      assert.deepEqual(compare(at.base, at.head, { description: counting }), expected);
      rmSync(file, { recursive: true });
      rmSync(join(at[good], "sha256"));
    }
  });
}

const stopped124 = "the build ended with status 124 after 0 s (limit 420 s)";
const stopped137 = "the build ended with status 137 after 430 s (limit 420 s)";
const compileError = "the build failed, error: could not compile the probe";

test("a build on either side with an ambiguous timeout status compared nothing under any declaration", (t) => {
  for (const record of [stopped124, stopped137]) assert.ok(STOPPED.test(record));
  for (const record of [compileError, stopped124.replace("124", "125")]) assert.ok(!STOPPED.test(record));
  const explanation = "GNU `timeout` returns 124 when it stops a command at its limit and 137 when it has to kill it. A command's own exit 124 or an unrelated KILL can give the same statuses. The elapsed seconds beside the limit give context, not proof of the cause; this verdict does not say the change broke the probe.";
  for (const [base, head] of /** @type {const} */ ([[stopped124, null], [null, stopped137], [stopped124, stopped137]])) {
    const at = builds(t);
    if (base) writeFileSync(join(at.base, "unbuilt"), `${base}\n`);
    if (head) writeFileSync(join(at.head, "unbuilt"), `${head}\n`);
    const sides = [base && `base (\`${base}\`)`, head && `head (\`${head}\`)`].filter(Boolean).join(" or ");
    for (const [description, read] of /** @type {[string, string][]} */ ([[counting, readCounted], [measuring, readMeasured], ["", "Read from the description: no declaration line."]])) {
      const { markdown, status } = compare(at.base, at.head, { description });
      assert.equal(status, 1, description);
      assert.equal(verdict(markdown), `**Nothing compared:** no probe from ${sides}. ${explanation} ${read} The job fails whatever the description says and may be run again (README.md, The hosted job).`);
    }
  }
});

test("an ordinary head build failure still decides the verdict when base has an ambiguous timeout status", (t) => {
  const at = builds(t);
  writeFileSync(join(at.base, "unbuilt"), `${stopped124}\n`);
  writeFileSync(join(at.head, "unbuilt"), `${compileError}\n`);
  const { markdown, status } = compare(at.base, at.head, { description: measuring });
  assert.equal(status, 1);
  assert.match(verdict(markdown), /^\*\*Declared measured:.*the probe did not build against head \(`the build failed, error: could not compile the probe`\).*a change it no longer builds against/);
});

test("compare.mjs prints the table and exits by the verdict, and refuses arguments that are not two directories", (t) => {
  const { base, head } = builds(t, (_, build) => {
    build.count.text = [25_000, 25_000, 25_000];
  });
  const description = join(dirname(base), "description.md");
  const run = (/** @type {string[]} */ ...args) => spawnSync(process.execPath, [join(kit, "compare.mjs"), ...args], { encoding: "utf8" });
  const written = `What changed.\r\n\r\n${counting}`;
  writeFileSync(description, written);
  const failed = run(base, head, "--description", description, "--base", "c9666dc96", "--head", "the change");
  assert.equal(failed.status, 1, failed.stderr);
  assert.equal(failed.stdout, compare(base, head, { description: written, names: { base: "c9666dc96", head: "the change" } }).markdown);
  assert.match(failed.stdout, /^## What a request costs: `the change` against `c9666dc96`\n\n\*\*Does not pass as counted:\*\* `text` runs .* Read from the description: `Request path: counted`, at line 3\. By /);
  writeFileSync(description, measuring);
  assert.equal(run(base, head, "--description", description).status, 0);
  assert.equal(run(base, base, "--description", description).status, 0);
  // With no description, the change declares nothing.
  assert.equal(run(base, head).status, 1);
  assert.equal(run(base, base).status, 0);
  for (const args of [[], [base], [base, head, head], [base, head, "--readings"], [base, head, "--budget", "1"],
    [base, head, "--allocator"], [base, "--allocator", "--description", description], [base, "--allocator", "--head", "a different build"]]) {
    const refused = run(...args);
    assert.equal(refused.status, 2, args.join(" "));
    assert.match(refused.stderr, /usage: node compare\.mjs --readings \[--allocator\] \| node compare\.mjs <base's directory> <head's directory>/);
    assert.equal(refused.stdout, "");
  }
});
