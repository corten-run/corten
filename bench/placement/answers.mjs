// answers.mjs: the answers of a placement's two binaries, captured, checked, compared and kept,
// and each recorded turn's perf and wrk output read, for turns.sh and verify.sh (README.md,
// What it checks, Answers). Node does what the shell cannot do
// safely: it creates every file it writes new (O_CREAT|O_EXCL, which on Linux, where the kit runs,
// follows no link, dangling or not, so anything already at its path, a link to /dev/null
// included, fails it), hashes the bytes captured and seals them, and reads perf's and wrk's output.
// For the original single GET, an answer is captured by curl once (curl's own
// Accept and User-Agent left out unless the plan's lines have one, no configuration file, no
// proxy, its URL taken literally (no globbing, and no dot segment removed: the path is the
// request target as the plan gives it, as wrk sends it under get.lua), 10 s), its header lines as
// curl writes them (-D), an interim 1xx response's
// included, and its body as received, straight into files this process has just created and
// holds open; its status is the final response's, as curl reports it and as the status line of
// the final response's block it wrote says (mask.mjs, finalBlock). The headers' difference is the
// system diff's, run once, on the masked headers' files, through those descriptors, under timeout
// of its own (10 s, KILL 2 s later), so neither curl (--max-time 10) nor diff outlives a stop of
// this process by more than its own bound. Raw captures are unchanged; only comparisons
// across distinct binary digests replace the build-specific shell key (comparisonBytes).
// Repeated replies on one server must also have the same original key.
// For an explicit method, body or batch, request.mjs sends one declared write on one socket,
// with the same bytes used by the generated wrk script. Each reply's headers and body are kept.
//
//   node answers.mjs wire <say> <plan.json> <workload> <request.lua> <effective status> <effective path> <headers> <mask> [server CPUs]
//       checks the script against the plan; prints "yes" for a declarative request, otherwise
//       checks the effective GET inputs and prints its ordered headers for the timed turns
//   node answers.mjs compare-wire <say> <answers dir> <A port> <B port> <plan.json> <workload> <request.lua> <expect or empty>
//   node answers.mjs compare-get <say> <answers dir> <A port> <B port> <plan.json> <workload> <request.lua> <status> <path> <header snapshot SHA-256> <mask> <expect or empty>
//   node answers.mjs start-wire <say> <port> <plan.json> <workload> <request.lua> <out prefix>
//   node answers.mjs starts-wire <say> <plan.json> <workload> <request.lua> <prefix> <SHA-256> <prefix> <SHA-256> [run]
//   node answers.mjs start-get <say> <port> <plan.json> <workload> <request.lua> <out prefix>
//   node answers.mjs starts-get <say> <plan.json> <workload> <request.lua> <raw headers> <SHA-256> <raw headers> <SHA-256> [run]
//       as compare/start/starts below, but check all ordered replies; start-wire also writes
//       <out prefix>.headers.json (ordered headers and raw body digests), bound by its SHA-256
//   node answers.mjs compare <say> <answers dir> <A port> <B port> <path> <headers.txt> <status> <mask.json> [<expect>]
//       A's answer twice and B's once, each of the planned status. Writes <name>.raw-headers,
//       .body and .headers (masked) for A, A-again and B, then diff.txt, bodies.txt and
//       handoff.json, and prints "<same|expected|differ> <SHA-256 of handoff.json>". Exit 1,
//       saying why, for anything else.
//   node answers.mjs start <say> <port> <path> <headers.txt> <status> <out prefix>
//       one answer, of the planned status; writes <out prefix>.raw-headers and .body and prints
//       the SHA-256 of the two digests, headers then body
//   node answers.mjs starts <say> <mask.json> <raw headers> <SHA-256> <raw headers> <SHA-256> [<status>]
//       two starts as captured: identical bodies, every masked header differs (mask.mjs)
//   node answers.mjs verified <say> <answers dir> <turns log> <turns say> [<status> [<mask.json>] | <plan.json> <workload> <request.lua>]
//       a placement turns.sh passed: prints "<verdict>; <bodies line>" from what handoff() verifies
//       The compare modes take --binaries <A SHA-256> <B SHA-256> unless the digests
//       come from --verification. Without a pair the shell keys compare raw.
//       verified requires (and the compare modes accept) --verification <sealed-v2 run, A digest,
//       padded binary name, B digest, as one space-separated argument> for an untimed verification.
//   node answers.mjs turn <say> <perf output> <wrk output> <events> <pair> <version> <raw log> <csv> [<worker CPUs> <placement>]
//       appends the turn's two outputs, byte for byte, to the raw log and then, when they hold
//       exactly one complete RESULT line of decimal counts with no error and each event once in a
//       complete row, a count above zero at 100%, its row to the CSV
//   node answers.mjs put <say> <file> [<text>]
//       creates file, holding text and a newline, or nothing
// <say> starts each line this prints when it fails ("turns: <workload>", say).
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, closeSync, constants, fstatSync, lstatSync, openSync, readSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { finalBlock, headerField, problems, startFields, statedFields } from "./mask.mjs";
import { decodeRecord, parseRecord, Refusal } from "./records.mjs";
import { answerProof, checkGetInputs, checkScript, headerBytes, readBatch, requestProblems, wireProof, wireReply, wireStatusProblem } from "./request.mjs";

/** A failure this module says as it is, with no stack. */
export { decodeRecord, parseRecord, Refusal };
const refuse = (why) => { throw new Refusal(why); };
export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

const replyFile = (prefix, replies, i) => replies === 1 ? prefix : `${prefix}.${i + 1}`;

async function captureWire(port, request, status, prefix) {
  const bad = requestProblems(request), statusProblem = wireStatusProblem(request, status);
  if (statusProblem) bad.push(statusProblem);
  if (bad.length) refuse(bad.join("; "));
  let replies;
  try { replies = await readBatch(port, request); } catch (e) { refuse(e.message); }
  for (const [i, r] of replies.entries()) {
    const at = replyFile(prefix, replies.length, i);
    create(`${at}.raw-headers`, r.raw);
    create(`${at}.body`, r.body);
  }
  return replies;
}

const KINDS = [["isFIFO", "a FIFO"], ["isDirectory", "a directory"], ["isSymbolicLink", "a symbolic link"], ["isSocket", "a socket"], ["isBlockDevice", "a block device"], ["isCharacterDevice", "a character device"]];

/** Every byte of the file open at fd, from its start, whatever offset the descriptor is at. */
function whole(fd) {
  const out = Buffer.alloc(fstatSync(fd).size);
  for (let at = 0; at < out.length;) { const n = readSync(fd, out, at, out.length - at, at); if (n === 0) return out.subarray(0, at); at += n; }
  return out;
}

/**
 * The bytes of a file the kit left, read only when it is a regular file of its own: never
 * through a link, and a FIFO or a device is never opened, so no read of one can hold the reader.
 * Throws an error with code ENOTREG for anything else, and lstat's when it is not there.
 */
export function regularBytes(file) {
  const not = (s) => { const e = new Error(`${file} is ${KINDS.find(([k]) => s[k]())?.[1] ?? "something else"}, not a regular file, so it is not read`); e.code = "ENOTREG"; return e; };
  const s = lstatSync(file);
  if (!s.isFile()) throw not(s);
  // Opened without following a link and without waiting, so one put in its place since is refused, not read.
  const fd = openSync(file, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0));
  try {
    const f = fstatSync(fd);
    if (!f.isFile()) throw not(f);
    return whole(fd);
  } finally { closeSync(fd); }
}

export function recordText(file, bytes = regularBytes(file)) {
  return decodeRecord(file, bytes);
}

export function recordJson(file, bytes) {
  return parseRecord(recordText(file, bytes), file);
}

export function placementLines(bytes) {
  const lines = recordText("placement.txt", bytes).split("\n");
  if (lines.pop() !== "") throw new Error("placement.txt lacks its final newline");
  return lines;
}

/** Creates file, which must not be there in any form (on Linux a link, dangling or not, included), and returns its descriptor, open to read and write. */
function createFd(file) {
  try { return openSync(file, "wx+"); } catch (e) {
    return refuse(e.code === "EEXIST" ? `${file} cannot be written as a new file: something is there before the check made it` : `${file} cannot be written: ${e.message}`);
  }
}

/** Creates file, which must not be there in any form, with bytes, once. */
export function create(file, bytes) {
  const fd = createFd(file);
  try { writeFileSync(fd, bytes); } catch (e) { refuse(`${file} cannot be written: ${e.message}`); } finally { closeSync(fd); }
}

/** A plan's header lines, "Name: value" each, from its headers.txt. */
export function headerLines(text) {
  const lines = text.split("\n").map((l) => l.replace(/\r$/, "")).filter((l) => l !== "");
  for (const l of lines) if (!/^[A-Za-z0-9-]+:/.test(l)) refuse(`the request's header line "${l.slice(0, 80)}" is not "Name: value"`);
  return lines;
}

/**
 * Runs command with args, its standard input closed, its descriptors 1, 3 and up those given
 * (null: a pipe for its standard output), killed through its handle past bound ms. Resolves to
 * { code, signal, late, out, err }: out and err its standard output (when piped) and error, as bytes.
 */
function run(command, args, { out = null, fds = [], bound, env }) {
  return new Promise((resolve) => {
    const child = spawn(command, args, { stdio: ["ignore", out ?? "pipe", "pipe", ...fds], env });
    const said = [], errs = [];
    let late = false, failed = null;
    const timer = setTimeout(() => { late = true; child.kill("SIGKILL"); }, bound);
    child.stdout?.on("data", (c) => said.push(c));
    child.stderr.on("data", (c) => errs.push(c));
    child.on("error", (e) => { failed = e; });
    child.on("close", (code, signal) => { clearTimeout(timer); resolve({ code, signal, late, failed, out: Buffer.concat(said), err: Buffer.concat(errs) }); });
  });
}
const tools = () => ({ PATH: process.env.PATH ?? "", LC_ALL: "C" });
const brief = (err) => err.toString("latin1").trim().split("\n").at(-1)?.slice(0, 200) ?? "";

/**
 * One answer of 127.0.0.1:port to the workload's request, captured by curl, once, the one request
 * turns.sh's and verify.sh's checks share: Host and the plan's header lines, and curl's own
 * Accept and User-Agent left out unless those lines have one, with --disable (no .curlrc),
 * --noproxy '*', --globoff (no {a,b} or [1-2] makes it two requests), --path-as-is (no /./ or
 * /../ is removed, so /root/../target is asked for as that, not as /target) and --max-time 10:
 * the request target is the plan's path, byte for byte. A path curl would still rewrite (a
 * fragment, #..., which it never sends) is refused before any request. curl writes the header lines (-D), every response's (an interim 1xx's
 * included), and the body into <prefix>.raw-headers and <prefix>.body, which this process creates
 * new first and hands curl as its descriptors 3 and 4, so what it captured is in those very files,
 * whatever is put at their paths since; its standard output is the final response's status alone
 * (-w). Resolves to { raw, body, status, line }: the bytes as curl wrote them, the final status
 * and the status line of raw's final response block (mask.mjs, finalBlock), which must state it.
 */
export async function capture(port, path, lines, prefix, { bound = 15000 } = {}) {
  if (!/^\/[\x21-\x7e]*$/.test(path) || path.includes("#")) refuse(`the request's path ${JSON.stringify(path.slice(0, 80))} is not one curl sends as it is: a path from /, of printable ASCII, with no fragment (#)`);
  const has = (name) => lines.some((l) => l.toLowerCase().startsWith(`${name}:`));
  const args = ["--disable", "--noproxy", "*", "--globoff", "--path-as-is", "-sS", "--max-time", "10", "-D", "/dev/fd/3", "-o", "/dev/fd/4", "-w", "%{http_code}",
    ...(has("accept") ? [] : ["-H", "Accept:"]), ...(has("user-agent") ? [] : ["-H", "User-Agent:"]),
    ...lines.flatMap((l) => ["-H", l]), `http://127.0.0.1:${port}${path}`];
  const head = createFd(`${prefix}.raw-headers`);
  try {
    const body = createFd(`${prefix}.body`);
    try {
      const r = await run("curl", args, { fds: [head, body], bound, env: tools() });
      if (r.failed) refuse(`curl could not be run: ${r.failed.message}`);
      if (r.late) refuse(`no whole answer on ${port} within ${bound / 1000} s: curl was stopped`);
      if (r.code !== 0) refuse(`the answer on ${port} could not be taken whole: curl ended with ${r.signal ?? `status ${r.code}`}${r.err.length ? ` (${brief(r.err)})` : ""}`);
      const raw = whole(head), bytes = whole(body), status = r.out.toString("latin1");
      const block = checkedFinal(raw, bytes), { line, code } = block;
      if (!/^[1-9]\d{2}$/.test(status)) refuse(`curl reported no final status for the answer on ${port}: ${JSON.stringify(status.slice(0, 40))}`);
      if (code !== status) refuse(`curl reported the final status ${status} on ${port}, and the status line of the final response it wrote, ${JSON.stringify(line.slice(0, 80))}, does not say so (${prefix}.raw-headers)`);
      return { raw, body: bytes, status, line, block };
    } finally { closeSync(body); }
  } finally { closeSync(head); }
}

// Reserve a same-length marker outside the key alphabet. A literal occurrence
// could otherwise compare equal to a key the kit replaced.
const shellPlaceholder = "{corten-shell-1}";
function checkedFinal(raw, body, status, wire = false) {
  const block = wire ? wireReply(raw, body, status === 304).block : finalBlock(raw.toString("latin1"), { body, status });
  if (wire && status !== undefined && block.code !== String(status)) refuse("the final response does not have the planned status " + status);
  return checkedShell(block, body);
}

function checkedShell(block, body) {
  if (body?.includes(shellPlaceholder) || block.line.includes(shellPlaceholder) ||
      block.fields.some(field => field.value.includes(shellPlaceholder)))
    refuse(`raw final headers or body contain the reserved shell placeholder ${shellPlaceholder}`);
  let key;
  for (const field of block.fields) {
    if (field.name !== "corten-shell") continue;
    if (key || !/^[0-9a-f]{16}$/.test(field.value)) refuse("expected at most one corten-shell header with 16 lowercase hex digits");
    key = field.value;
  }
  return { ...block, key };
}

const startLine = (mask) => `two starts of base: every header the plan masks differs between them (${mask.map((m) => m.header).join(", ") || "none masked"})`;
function checkStart(mask, fields, slot = "") {
  const why = statedFields(mask, fields);
  if (why.length) refuse(slot + why.join("; "));
}

function startManifest(replies, status, mask) {
  const keys = replies.map(({ block, body }, i) => {
    const { key, code } = checkedShell(block, body);
    if (code !== String(status)) refuse(`reply ${i + 1} does not have the planned status ${status}`);
    checkStart(mask, block.fields, `reply ${i + 1}: `);
    return key;
  });
  if (new Set(keys).size > 1) refuse("corten-shell changed between replies in one start");
  const slots = replies.map(({ raw, body }) => [raw.toString("base64"), sha256(body)]);
  return Buffer.from(JSON.stringify(slots) + "\n");
}
const startRecord = (wire, sums) => `wire starts ${wire.script} sha256 ${sums.join(" ")}`;
export const runIdPattern = /^sealed-v2-[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;
export const validStartRun = (run) => typeof run === "string" && runIdPattern.test(run);
const legacyHint = "run-id: this run predates sealed-v2; replay it with report.mjs --legacy for main's checks";
export function v2Run(dir) {
  const id = recordText(join(dir, "run-id"));
  if (!id.startsWith("sealed-v2-")) refuse(legacyHint);
  if (!id.endsWith("\n") || !validStartRun(id.slice(0, -1))) refuse("run-id is not a run's id");
  return id.slice(0, -1);
}
const sealedStartRecord = (run, w, sums) => `starts ${run} ${sha256(JSON.stringify(answerProof(w)))} sha256 ${sums.join(" ")}`;

// Fixed-width digests keep the header/body boundary in the one seal verify.sh saves.
function getStartDigest(raw, body) {
  return sha256(sha256(raw) + sha256(body));
}

function getStarts(mask, captures, status) {
  const bad = problems(mask);
  if (bad.length) refuse(`the plan's mask is not usable: ${bad.join("; ")}`);
  const [x, y] = captures.map(([file, sum]) => {
    if (!file.endsWith(".raw-headers")) refuse("expected a GET start's .raw-headers file");
    const raw = regularBytes(file);
    const body = regularBytes(file.slice(0, -".raw-headers".length) + ".body");
    if (getStartDigest(raw, body) !== sum) refuse(`${file} does not match what its start recorded`);
    const { fields, code } = checkedFinal(raw, body, status);
    return { fields, code, body };
  });
  if (x.code !== y.code) refuse("two starts differ in their final status");
  if (!x.body.equals(y.body)) refuse("two starts differ in their raw bodies");
  const why = startFields(mask, x.fields, y.fields);
  if (why.length) refuse(why.join("; "));
  for (const start of [x, y]) checkStart(mask, start.fields);
}

// Re-read the original slot captures in order. The hash given by start-wire binds the
// manifest, and the manifest must still be exactly what the retained slot files give.
function wireStarts(w, wire, captures) {
  const bad = problems(w.mask);
  if (bad.length) refuse(`the plan's mask is not usable: ${bad.join("; ")}`);
  const [x, y] = captures.map(([prefix, sum]) => {
    const file = `${prefix}.headers.json`, bytes = regularBytes(file);
    if (sha256(bytes) !== sum) refuse(`${file} is not the manifest its start recorded`);
    const replies = Array.from({ length: wire.replies }, (_, i) => {
      const at = replyFile(prefix, wire.replies, i);
      try { return wireReply(regularBytes(`${at}.raw-headers`), regularBytes(`${at}.body`), w.status === 304); }
      catch (e) { refuse(`reply ${i + 1}: ${e.message}`); }
    });
    if (!bytes.equals(startManifest(replies, w.status, w.mask))) refuse(`${file} does not match the ordered headers and bodies in its start's captures`);
    return replies;
  });
  for (const [i, { block, body }] of x.entries()) {
    if (!body.equals(y[i].body)) refuse(`reply ${i + 1}: two starts differ in their raw bodies`);
    const why = startFields(w.mask, block.fields, y[i].block.fields);
    if (why.length) refuse(`reply ${i + 1}: ${why.join("; ")}`);
  }
}

export const verificationSummary = n => `verify: ${n} placements answer as their unpadded binary`;

/** Recheck both starts for every v2 workload, including an empty mask. */
export function replayStarts(dir, w, wire, run, verified) {
  const at = join(dir, "verify");
  const saved = recordText(join(at, "starts.txt"));
  const sums = / sha256 ([a-f0-9]{64}) ([a-f0-9]{64})\n$/.exec(saved)?.slice(1);
  if (!validStartRun(run) || !sums || saved !== startLine(w.mask) + "\n" + sealedStartRecord(run, w, sums) + "\n")
    refuse("verify/starts.txt is not the ordered mask proof for this request");
  if (recordText(join(dir, "verify.log")) !== saved + verificationSummary(verified) + "\n")
    refuse("verify.log does not confirm the saved two-start mask proof and verification count for this sealed run ID");
  const captures = sums.map((sum, i) => [join(at, `start-${i + 1}${wire ? "" : ".raw-headers"}`), sum]);
  if (wire) wireStarts(w, wire, captures);
  else getStarts(w.mask, captures, w.status);
}

// A relink changes the executable hash in the key. Match page.rs's exact bytes
// wherever they occur, without interpreting HTML. Latin1 keeps one character per byte.
const shellTag = key => `<meta name="corten-shell" content="${key}">`;
function comparisonBody(body, key) {
  if (!key) return body;
  return Buffer.from(body.toString("latin1").replaceAll(shellTag(key), shellTag(shellPlaceholder)), "latin1");
}

/**
 * An answer's comparison bytes: replace only the final shell key and its matching meta
 * value before comparing or digesting. For the headers, each line's own CR before its
 * LF taken off, every Date line left out, each well-formed line of a header the plan masks in the final
 * response's block (mask.mjs, finalBlock) "<name>: <masked>", and every other byte as it is (no
 * whitespace folded, every line kept, however many). An interim 1xx response's block is part of
 * them, and so are any chunked trailers curl wrote after the final block, with no header masked
 * in either: the mask's checks show that a masked header differs between starts in the final
 * block alone (mask.mjs), and nothing shows it may differ in an interim block or a trailer. So an
 * answer sent with early hints differs from one sent without, and from one whose early hints
 * differ, even in a header the plan masks.
 */
export function comparisonBytes(raw, body, mask, normalize = true) {
  return comparedBlock(checkedFinal(raw, body), body, mask, normalize);
}

function comparedBlock({ lines, fields, at, end, key }, body, mask, normalize) {
  const names = new Set(mask.map((m) => m.header.toLowerCase())), out = [];
  for (const [i, line] of lines.entries()) {
    const field = i > at && i < end ? fields[i - at - 1] : headerField(line);
    if (field?.name === "date") continue;
    let text = line;
    if (i > at && i < end) {
      if (normalize && field.name === "corten-shell") text = line.replace(key, shellPlaceholder);
      if (names.has(field.name)) text = field.name + ": <masked>";
    }
    out.push(text + "\n");
  }
  return { headers: Buffer.from(out.join(""), "latin1"), body: normalize ? comparisonBody(body, key) : body, key };
}

/**
 * The system diff of the two files open at a and b, reading them through its descriptors 3 and 4,
 * under timeout of its own: seconds, and KILL 2 s later. That bound is timeout's, not this
 * process's, so it holds when this process is stopped first (as its caller's timeout stops it);
 * this process's own, later, is a last resort. timeout runs in the foreground, in this process's
 * group, so a signal to the group reaches diff too.
 */
const diffRun = (a, b, seconds) => run("timeout", ["--foreground", "-k", "2", String(seconds), "diff", "/dev/fd/3", "/dev/fd/4"], { fds: [a, b], bound: (seconds + 5) * 1000, env: tools() });

/**
 * The system diff's difference of the two files open at a and b, in its normal format, run once,
 * reading those very files through its descriptors 3 and 4: { same, text }. Fails unless diff
 * says 0 or 1 and its output agrees with that and with the bytes compared (x and y).
 */
async function difference(a, b, x, y, seconds) {
  const r = await diffRun(a, b, seconds);
  if (r.failed) refuse(`diff could not be run: ${r.failed.message}`);
  const late = r.late || r.code === 124 || r.code === 137;
  if (late || r.code === null || r.code > 1) refuse(`diff could not compare the two answers' headers (${late ? `not within ${seconds} s` : r.signal ?? `status ${r.code}`}${r.err.length ? `: ${brief(r.err)}` : ""})`);
  if ((r.code === 0) !== x.equals(y)) refuse(`diff found the two answers' headers ${r.code === 0 ? "the same" : "different"}, and they are not`);
  if ((r.code === 0) !== (r.out.length === 0)) refuse(r.code === 0 ? "diff reported that the two answers' headers are the same and printed a difference" : "diff reported that the two answers' headers differ and printed no difference: missing evidence");
  return { same: r.code === 0, text: r.out };
}

/** The verdict turns.sh publishes for an outcome that passes. */
export const VERDICT = { same: "answers: same", expected: "answers: differ only as the plan's expected difference says" };

/** The one form of a handoff: these keys in this order, as JSON.stringify writes them, and a newline. */
const sealOf = ({ outcome, diff, bodies, wire, headers304, verification, placement, repeat }) => Buffer.from(`${JSON.stringify({ outcome, diff, bodies, wire, headers304, verification, placement, repeat })}\n`);
const validVerification = (v) => typeof v === "string" && /^sealed-v2-[0-9a-f-]{36} [0-9a-f]{64} (?:base|head)-p\d+ [0-9a-f]{64}$/.test(v);
const captureNames = ["A", "A-again", "B"];

// Use the same slot boundaries and comparison bytes for capture and replay.
function comparison(replies, mask, normalize) {
  const headers = [], bodies = [];
  for (const [i, { block, body }] of replies.entries()) {
    if (replies.length > 1) {
      headers.push(Buffer.from(`reply ${i + 1}:\n`));
      bodies.push(Buffer.from(`${body.length}\n`));
    }
    const bytes = comparedBlock(block, body, mask, normalize);
    headers.push(bytes.headers);
    bodies.push(bytes.body);
  }
  return { headers: Buffer.concat(headers), body: Buffer.concat(bodies) };
}

function bodyRecord(A, B, acrossPadsKey) {
  const da = sha256(A), db = sha256(B);
  const line = A.equals(B) ? `bodies same: ${A.length} bytes, sha256 ${da}` : `bodies differ: ${A.length} and ${B.length} bytes, sha256 ${da} and ${db}`;
  // After raw equality only: a pad's key must not break the comparison across
  // placements when base and head happened to link identically. diff.txt stays raw.
  const across = acrossPadsKey ? sha256(comparisonBody(A, acrossPadsKey)) : null;
  const bodies = Buffer.from(`body ${A.length} bytes as received, sha256 ${(across ?? da).slice(0, 16)} A and ${(across ?? db).slice(0, 16)} B\n`);
  return { bodies, line };
}

function parseHandoff(seal) {
  const text = decodeRecord("handoff.json", seal);
  let h;
  try { h = parseRecord(text, "handoff.json"); } catch { return null; }
  return h && [h.outcome, h.diff, h.bodies].every(v => typeof v === "string") &&
    [h.diff, h.bodies].every(d => /^[0-9a-f]{64}$/.test(d)) && sealOf(h).equals(seal) ? h : null;
}

/**
 * A's answer twice and B's once, compared, kept and sealed (the usage above): { outcome, seal },
 * the SHA-256 of handoff.json. dir must hold none of the files it writes. expect: the plan's
 * expected difference, as bytes, and expected, its file (for diff to show a difference from it).
 * say: where it writes a difference that is not expected, and how one differs from the expected
 * one (stderr). diffSeconds: diff's own bound.
 */
export async function compare({ dir, ports: [aport, bport], binaries, path, lines, request = null, status, mask, expect = null, expected = null, verification, placement, proof = request ? wireProof(request) : undefined, say = (t) => process.stderr.write(t), diffSeconds = 10 }) {
  const why = problems(mask);
  if (why.length) refuse(`the plan's mask is not usable: ${why.join("; ")}`);
  if (verification) {
    const [, a, , b] = verification.split(" ");
    binaries = [a, b];
  }
  if (binaries !== undefined && (!Array.isArray(binaries) || binaries.length !== 2 ||
    !binaries.every(d => typeof d === "string" && /^[0-9a-f]{64}$/.test(d))))
    refuse("invalid binary digests");
  const normalize = binaries !== undefined && binaries[0] !== binaries[1];
  const answers = {}, open = [], headers304 = status === 304 ? [] : undefined;
  const keys = new Map(), originalBodies = [], repeat = [];
  try {
    for (const [i, name] of captureNames.entries()) {
      const port = i === 2 ? bport : aport;
      const at = join(dir, name);
      const replies = request ? await captureWire(port, request, status, at) : [await capture(port, path, lines, at)];
      if (headers304) headers304.push(sha256(replies[0].raw));
      const many = replies.length > 1;
      for (const [i, { block, body, status: got, line }] of replies.entries()) {
        const slot = many ? ` reply ${i + 1}` : "";
        if (got !== String(status)) refuse(`${line} from ${name === "B" ? "B" : "A"}${slot} on ${port} (${at}${many ? `.${i + 1}` : ""}.raw-headers), not status ${status}`);
        const out = statedFields(mask, block.fields);
        if (out.length) refuse(`an answer fails the plan's header mask: ${name}${slot}: ${out.join("; ")}`);
        if (request) replies[i].block = checkedShell(block, body);
        const { key } = replies[i].block;
        // The executable cannot change between A and A-again, or within a batch.
        if (keys.has(port) && keys.get(port) !== key)
          refuse(`corten-shell changed between replies on port ${port}`);
        keys.set(port, key);
        if (name === "A") originalBodies.push(body);
        if (name === "A-again" && !originalBodies[i].equals(body))
          refuse(`two answers of A differ in their bodies: ${join(dir, "A*.body")}`);
      }
      // A 304 already seals all three header dumps and requires empty bodies.
      if (!headers304) repeat.push(replies.map(r => [sha256(r.raw), sha256(r.body)]));
      else if (name !== "B") repeat.push([sha256(keys.get(port) ?? "")]);
      const { headers, body } = comparison(replies, mask, normalize);
      const fd = createFd(`${at}.headers`);
      open.push(fd);
      writeFileSync(fd, headers);
      answers[name] = { headers, body, fd };
    }
    const { A, B } = answers, again = answers["A-again"];
    if (!A.headers.equals(again.headers)) refuse(`two answers of A differ in their headers after the mask: ${join(dir, "A*.headers")}`);
    const headers = await difference(A.fd, B.fd, A.headers, B.headers, diffSeconds), same = A.body.equals(B.body);
    const { bodies, line } = bodyRecord(A.body, B.body, !normalize && binaries && headers.same && same && keys.get(aport));
    // The difference: diff's output and then the bodies line, or nothing when neither differs.
    // These bytes alone are compared with the expected difference and written, once, as diff.txt.
    const text = headers.same && same ? Buffer.alloc(0) : Buffer.concat([headers.text, Buffer.from(`${line}\n`)]);
    const fd = createFd(join(dir, "diff.txt"));
    open.push(fd);
    writeFileSync(fd, text);
    create(join(dir, "bodies.txt"), bodies);
    let outcome;
    if (expect !== null) {
      if (!text.equals(expect)) {
        // Shown as diff shows it, the expected difference against this one; only said, never read.
        let shown = null;
        try { shown = openSync(expected, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0)); } catch { /* nothing to show it from */ }
        if (shown !== null) try { if (fstatSync(shown).isFile()) say((await diffRun(shown, fd, diffSeconds)).out); } finally { closeSync(shown); }
        refuse("the answers differ other than as the plan's expected difference says");
      }
      outcome = "expected";
    } else outcome = text.length === 0 ? "same" : "differ";
    if (outcome === "differ") say(text);
    const seal = sealOf({ outcome, diff: sha256(text), bodies: sha256(bodies), wire: proof, headers304, verification, placement, repeat });
    create(join(dir, "handoff.json"), seal);
    return { outcome, seal: sha256(seal) };
  } finally { for (const fd of open) closeSync(fd); }
}

const BODIES = /^body (\d+) bytes as received, sha256 ([0-9a-f]{16}) A and ([0-9a-f]{16}) B$/;

function checkRepeat(dir, h, wire, status, captures) {
  if (h.repeat === undefined) return "the repeat proof does not match this run's seal version";
  // A bodyless 304 repeats its key, not its Date. Standalone verified can
  // omit the status; a saved 304 must still have the header proof.
  const count = wire?.replies ?? 1;
  const is304 = status === undefined ? h.headers304 !== undefined : status === 304;
  if (!Array.isArray(h.repeat) || h.repeat.length !== (is304 ? 2 : captureNames.length) ||
      h.repeat.some(row => !Array.isArray(row) || row.length !== count ||
        (!is304 && row.some(pair => !Array.isArray(pair) || pair.length !== 2))))
    return "the comparison did not seal all repeat answers";
  const [first, again] = h.repeat;
  if (first.some((d, i) => is304 ? d !== again[i] : d[1] !== again[i][1])) return "the sealed repeat answers differ";
  const keys = new Map();
  let finalStatus = status;
  for (const [sideIndex, name] of captureNames.entries()) {
    for (let i = 0; i < count; i++) {
      const prefix = replyFile(join(dir, name), count, i), file = prefix + ".body";
      const body = regularBytes(file);
      if (is304) {
        if (body.length) return `${file} must be empty for a 304`;
        continue; // Check the sealed headers and repeated keys below.
      }
      try {
        const raw = regularBytes(prefix + ".raw-headers");
        const block = checkedFinal(raw, body, finalStatus, wire?.replies);
        const { code, key } = block;
        if (code === "304") return "missing 304 header proof";
        if (finalStatus === undefined) finalStatus = code;
        const side = name === "B" ? "B" : "A";
        if (keys.has(side) && keys.get(side) !== key) return "corten-shell changed between replies of " + side;
        keys.set(side, key);
        const [headDigest, bodyDigest] = h.repeat[sideIndex][i];
        if (sha256(raw) !== headDigest) return `${prefix}.raw-headers does not match the repeat seal`;
        if (sha256(body) !== bodyDigest) return `${file} does not match the repeat seal`;
        captures[sideIndex].push({ block, body });
      } catch (e) { return name + ": " + e.message; }
    }
  }
  if (is304) {
    if (count !== 1) return "a 304 requires a single reply";
  }
  return is304;
}

function check304(raw, wire, h, i, captures) {
  const body = Buffer.alloc(0), block = checkedFinal(raw, body, 304, wire?.replies);
  if (i < 2 && sha256(block.key ?? "") !== h.repeat[i][0]) throw new Error("corten-shell key does not match the repeat seal");
  captures[i].push({ block, body });
}

// Check the normal diff's edits against both byte strings. Replay needs no
// external diff tool and does not choose among equivalent edit scripts.
function matchesHeaders(a, b, diff) {
  if (a.equals(b)) return diff === "";
  const left = a.toString("latin1").split("\n"), right = b.toString("latin1").split("\n");
  const lines = diff.split("\n");
  let i = 0, j = 0, k = 0;
  while (k < lines.length - 1) {
    const m = /^(\d+)(?:,(\d+))?([acd])(\d+)(?:,(\d+))?$/.exec(lines[k++]);
    if (!m) return false;
    const [, x, xx = x, op, y, yy = y] = m;
    const startA = Number(x) - (op === "a" ? 0 : 1), startB = Number(y) - (op === "d" ? 0 : 1);
    if (startA < i || startA - i !== startB - j || +xx < +x || +yy < +y ||
        +xx >= left.length || +yy >= right.length || (op === "a" && m[2]) || (op === "d" && m[5])) return false;
    while (i < startA) if (left[i++] !== right[j++]) return false;
    while (i < +xx) if (lines[k++] !== "< " + left[i++]) return false;
    if (op === "c" && lines[k++] !== "---") return false;
    while (j < +yy) if (lines[k++] !== "> " + right[j++]) return false;
  }
  return lines[k] === "" && left.slice(i).join("\n") === right.slice(j).join("\n");
}

function checkRelations(captures, mask, binaries, diff, bodies) {
  const normalize = binaries && binaries[0] !== binaries[1];
  for (const replies of captures) for (const { block } of replies) {
    const why = statedFields(mask, block.fields);
    if (why.length) return why.join("; ");
  }
  const [A, again, B] = captures.map(replies => comparison(replies, mask, normalize));
  if (!A.headers.equals(again.headers) || captures[0].some(({ body }, i) => !body.equals(captures[1][i].body)))
    return "two answers of A differ after masking";
  const same = A.headers.equals(B.headers) && A.body.equals(B.body);
  if (same !== (diff.length === 0)) return "the saved A and B contradict the sealed verdict";
  const record = bodyRecord(A.body, B.body, same && binaries && !normalize && captures[0][0].block.key);
  if (!bodies.equals(record.bodies)) return "bodies.txt does not describe the saved answers";
  if (!same) {
    const text = diff.toString("latin1"), tail = record.line + "\n";
    if (!text.endsWith(tail) || !matchesHeaders(A.headers, B.headers, text.slice(0, -tail.length)))
      return "diff.txt does not describe the saved answers";
  }
}

// The receipt envelope is common. Each reader supplies its own exact seal
// format, response checks and text decoder; no evidence selects the reader.
/**
 * What a comparison turns.sh made, and then stopped its servers after, left in dir, verified: the
 * line "<say>: handoff sha256 <hex>" it printed after that stop, once, in log (its output); the
 * handoff.json of that SHA-256, in the one form compare() writes (so no key twice, and nothing
 * else); diff.txt and bodies.txt of the SHA-256s it names; an outcome among allowed, with a
 * diff.txt empty for "same" and not for the others, and one body for "same". Returns
 * { outcome, diff, bodies: { line, bytes, a, b } }, diff diff.txt's bytes, or why not as a
 * string. Throws for a file that is not a regular file (code ENOTREG) or not there (lstat's error).
 */
function readHandoff({ parseHandoff, validVerification, checkRepeat, check304, checkRelations }, dir, log, say, allowed, wire = null, { seal: placementSeal = null, placement = null, verification = null, status, mask = [], binaries } = {}) {
  const said = log.split("\n").filter((l) => l.startsWith(`${say}: handoff `));
  if (said.length !== 1 || !/^[0-9a-f]{64}$/.test(said[0].slice(-64)) || said[0] !== `${say}: handoff sha256 ${said[0].slice(-64)}`) return `turns.sh did not say once, after its stop, which handoff its comparison sealed (${said.length} such lines)`;
  if (placementSeal !== null && placementSeal !== said[0].slice(-64)) return "the confirmed handoff is not the placement's recorded answer seal";
  const seal = regularBytes(join(dir, "handoff.json"));
  if (sha256(seal) !== said[0].slice(-64)) return `${join(dir, "handoff.json")} is not the handoff turns.sh said it sealed`;
  const h = parseHandoff(seal);
  if (!h) return `${join(dir, "handoff.json")} is not a handoff the kit writes`;
  if ((h.verification === undefined ? null : h.verification) !== verification || (h.verification !== undefined && !validVerification(h.verification))) return "the handoff does not name this run's verification binary pair";
  if ((h.placement === undefined ? null : h.placement) !== placement || (h.placement !== undefined && !/^[0-9a-f]{64}$/.test(h.placement))) return "the handoff does not name this run's placement";
  if (h.wire !== undefined ? !wire || JSON.stringify(h.wire) !== JSON.stringify(wire) : wire !== null)
    return wire?.get ? "the comparison did not seal the plan's GET inputs" :
      wire?.settings ? "the comparison did not seal the declared wire inputs, status and mask" : "the comparison did not seal the declared wire request and reply count";
  if (!allowed.includes(h.outcome)) return `the comparison sealed the outcome ${JSON.stringify(h.outcome)}, not ${allowed.join(" or ")}`;
  const diff = regularBytes(join(dir, "diff.txt")), bodies = regularBytes(join(dir, "bodies.txt"));
  if (sha256(diff) !== h.diff) return `${join(dir, "diff.txt")} is not the difference the comparison sealed`;
  if (sha256(bodies) !== h.bodies) return `${join(dir, "bodies.txt")} is not the bodies line the comparison sealed`;
  const text = bodies.toString("latin1"), m = text.endsWith("\n") ? BODIES.exec(text.slice(0, -1)) : null;
  if (!m) return `${join(dir, "bodies.txt")} is not a bodies line the kit writes`;
  if ((h.outcome === "same") !== (diff.length === 0) || (h.outcome === "same" && m[2] !== m[3])) return `the comparison sealed the outcome ${h.outcome} with a difference that does not say so`;
  const captures = captureNames.map(() => []);
  const is304 = checkRepeat(dir, h, wire, status, captures);
  if (typeof is304 === "string") return is304;
  if (is304) {
    const empty = sha256(Buffer.alloc(0)).slice(0, 16);
    if (Number(m[1]) !== 0 || m[2] !== empty || m[3] !== empty) return "the 304 comparison did not seal two empty bodies";
    if (!Array.isArray(h.headers304) || h.headers304.length !== captureNames.length
      || h.headers304.some(d => typeof d !== "string" || !/^[0-9a-f]{64}$/.test(d))) return "the comparison did not seal all three 304 headers";
    for (const [i, name] of captureNames.entries()) {
      const raw = regularBytes(join(dir, `${name}.raw-headers`));
      if (sha256(raw) !== h.headers304[i]) return `${name}'s headers do not match the 304 seal`;
      try { check304(raw, wire, h, i, captures); } catch (e) { return `${name}: ${e.message}`; }
    }
  } else if (h.headers304 !== undefined) return "unexpected 304 header proof for this workload";
  if (checkRelations) {
    if (verification) {
      const [, a, , b] = verification.split(" ");
      binaries = [a, b];
    }
    const why = checkRelations(captures, mask, binaries, diff, bodies);
    if (why) return why;
    if (!log.endsWith("\n") || (placement && log !== said[0] + "\n"))
      return "incomplete or unexpected handoff confirmation";
    if (verification && log !== said[0] + "\n") {
      const [verdict, confirmation, done, end, ...rest] = log.split("\n");
      const workload = say.slice("turns: ".length);
      if (verdict !== VERDICT[h.outcome] || confirmation !== said[0] ||
          !done?.startsWith(workload + ": done, ") || !done.endsWith(`/counts-${workload}.csv`) || end !== "" || rest.length)
        return "unexpected verification log";
    }
  }
  return { outcome: h.outcome, diff, bodies: { line: m[0], bytes: Number(m[1]), a: m[2], b: m[3] } };
}

export function answerReader(reader) {
  const handoff = (...args) => readHandoff(reader, ...args);
  /** A saved comparison must have the same verdict as its post-stop handoff. */
  function checkedVerdict(dir, log, say, allowed, wire, binding) {
    const h = handoff(dir, log, say, allowed, wire, binding);
    if (typeof h === "string") refuse(h);
    if (!regularBytes(join(dir, "verdict.txt")).equals(Buffer.from(`${VERDICT[h.outcome]}\n`))) refuse(`${join(dir, "verdict.txt")} is not the verdict of the outcome turns.sh sealed, ${h.outcome}`);
    return h;
  }

  /** Read a completed placement's verdict and bodies against the plan's exact expected difference. */
  function checkedPlacement(dir, workload, wire, expected, identity, status, mask) {
    const h = checkedVerdict(dir, reader.recordText(join(dir, "confirmed.txt")),
      `turns: ${workload}`, [expected ? "expected" : "same"], wire, { ...identity, status, mask });
    if (expected && !expected.equals(h.diff)) refuse("its sealed difference is not the plan's expected difference");
    return h;
  }
  return { handoff, checkedVerdict, checkedPlacement };
}

export const { handoff, checkedVerdict, checkedPlacement } = answerReader({
  parseHandoff, validVerification, checkRepeat, check304, checkRelations, recordText,
});

/**
 * A recorded turn's perf and wrk output, as bytes: { requests, values } (each count as perf wrote
 * it), or throws a Refusal saying why it is not a turn to record. at: "pair <pair> <version>".
 * Only complete rows are read: perf's output must end with a newline, and a counter's
 * percentage is perf's own "100.00" (or "100"), as a string, not any number that reads as 100.
 */
export function turn(perf, wrk, events, at) {
  const text = (b) => b.toString("latin1");
  const lines = text(wrk).split("\n"), last = lines.pop();
  if (last.startsWith("RESULT")) refuse(`wrk's RESULT line in ${at} is not complete: ${JSON.stringify(last.slice(0, 120))}`);
  const results = lines.filter((l) => l.startsWith("RESULT"));
  if (results.length !== 1) refuse(`${results.length === 0 ? "no RESULT line" : `${results.length} RESULT lines`} from wrk in ${at}`);
  const r = /^RESULT (\d+) (\d+) (\d+) (\d+) (\d+) (\d+)$/.exec(results[0]);
  if (!r) refuse(`wrk's RESULT line in ${at} is not six decimal counts: ${JSON.stringify(results[0].slice(0, 120))}`);
  if (r.slice(2).some((c) => BigInt(c) !== 0n)) refuse(`errors in ${at}: requests ${r[1]}, connect ${r[2]}, read ${r[3]}, write ${r[4]}, status ${r[5]}, timeout ${r[6]}`);
  if (BigInt(r[1]) === 0n) refuse(`no requests in ${at}`);
  const all = text(perf).split("\n"), cut = all.pop();
  if (cut !== "") refuse(`perf's output in ${at} does not end with a complete row: ${JSON.stringify(cut.slice(0, 120))}`);
  const rows = all.map((l) => l.split(",")), values = [];
  for (const e of events.split(",")) {
    // perf names a cache event without its :u (L1-icache-load-misses), though it counts user space only.
    const bare = e.replace(/:u$/, ""), mine = rows.filter((f) => f[2] === e || f[2] === bare);
    if (mine.length !== 1) refuse(`${e} not reported once in ${at}: ${JSON.stringify(text(perf).slice(0, 400))}`);
    const [v, , , , pct] = mine[0];
    if (!/^\d+$/.test(v) || BigInt(v) === 0n) refuse(`unusable counter ${e} in ${at} (not a count above zero): ${JSON.stringify(v)}`);
    if (pct !== "100.00" && pct !== "100") refuse(`counter not at 100% in ${at}: ${e} ${JSON.stringify(pct ?? null)}`);
    values.push(v);
  }
  return { requests: r[1], values };
}

export function workerCpus(plan, w) {
  return w.secondCpu === undefined ? undefined : [plan.host.cpus.server, w.secondCpu].sort((a, b) => a - b);
}

async function main([mode, say, ...a]) {
  const usage = () => { console.error("usage: node answers.mjs <mode> <say> ... (see the file header for the modes)"); process.exit(2); };
  // The plan's files, read only as regular files of their own, so none can hold this process.
  const json = (f) => { try { return recordJson(f); } catch (e) { return refuse(`${f} cannot be read: ${e.message}`); } };
  const lines = (f) => { let t; try { t = new TextDecoder("utf-8", { fatal: true }).decode(regularBytes(f)); } catch (e) { refuse(`${f} cannot be read as UTF-8 header lines: ${e.message}`); } return headerLines(t); };
  const status = (s) => (/^\d{3}$/.test(s) ? Number(s) : refuse(`the planned status ${JSON.stringify(s)} is not a status`));
  const port = (p) => (/^\d+$/.test(p) && Number(p) > 0 && Number(p) < 65536 ? Number(p) : refuse(`${JSON.stringify(p)} is not a port`));
  const planned = (file, name, script) => {
    const plan = json(file), w = plan?.workloads?.find((w) => w.name === name);
    if (!w) refuse("the plan has no such workload");
    if (!Number.isInteger(w.status) || w.status < 100 || w.status > 599) refuse("invalid planned status");
    const bad = wireStatusProblem(w.request ?? {}, w.status);
    if (bad) refuse(bad);
    try { return { w, plan, wire: checkScript(w.request, regularBytes(script)) }; } catch (e) { refuse(e.message); }
  };
  const plannedGet = (w, st, path, headers, mask) => {
    try { checkGetInputs(w, path, status(st), headers, regularBytes(mask)); } catch (e) { refuse(e.message); }
  };
  const expected = (f) => {
    if (f) try { return regularBytes(f); } catch (e) { refuse(`the plan's expected difference, ${f}, cannot be read: ${e.message}`); }
    return null;
  };
  if (!say) usage();
  try {
    let verification, placement, binaries;
    if (["compare", "compare-wire", "compare-get"].includes(mode) && a.at(-3) === "--binaries")
      binaries = a.splice(-3).slice(1);
    if (["compare", "compare-wire", "compare-get", "verified"].includes(mode) && a.at(-2) === "--verification") {
      verification = a.splice(-2)[1];
      if (!validVerification(verification) || !validStartRun(verification.split(" ")[0])) refuse(`invalid verification binary pair; ${legacyHint}`);
    } else if (["compare", "compare-wire", "compare-get"].includes(mode) && a.at(-2) === "--placement") {
      placement = a.splice(-2)[1];
      if (!/^[0-9a-f]{64}$/.test(placement)) refuse("invalid placement identity digest");
    }
    if (mode === "wire" && (a.length === 7 || a.length === 8)) {
      const [file, name, script, st, path, headers, mask, cpus] = a, { w, wire, plan } = planned(file, name, script);
      if (cpus !== undefined && (w.secondCpu !== undefined || cpus.includes(",")) && cpus !== workerCpus(plan, w)?.join(","))
        refuse("multiworker unavailable: server CPUs differ from the plan");
      const bad = wireStatusProblem(w.request, w.status, true);
      if (bad) refuse(bad);
      if (wire) {
        if (w.request.countStatus !== undefined && status(st) !== w.status) refuse("effective status differs from the counted status");
        process.stdout.write("yes\n");
      } else {
        plannedGet(w, st, path, regularBytes(headers), mask);
        process.stdout.write(headerBytes(w.request));
      }
    } else if (mode === "compare-get" && a.length === 11) {
      const [dir, ap, bp, file, name, script, st, path, headersSha, mask, expect] = a, { w, wire } = planned(file, name, script);
      if (wire) refuse("compare-get needs an ordinary GET");
      const headers = headerBytes(w.request);
      if (sha256(headers) !== headersSha) refuse("effective GET headers differ from the plan");
      plannedGet(w, st, path, headers, mask);
      const r = await compare({ dir, ports: [port(ap), port(bp)], binaries, path: w.request.path, lines: w.request.headers, status: w.status, mask: w.mask, expect: expected(expect), expected: expect || null, verification, placement, proof: answerProof(w) });
      process.stdout.write(`${r.outcome} ${r.seal}\n`);
    } else if (mode === "compare-wire" && a.length === 7) {
      const [dir, ap, bp, file, name, script, expect] = a, { w, wire } = planned(file, name, script);
      if (!wire) refuse("compare-wire needs a declarative request");
      const r = await compare({ dir, ports: [port(ap), port(bp)], binaries, request: w.request, status: w.status, mask: w.mask, expect: expected(expect), expected: expect || null, verification, placement, proof: answerProof(w) });
      process.stdout.write(`${r.outcome} ${r.seal}\n`);
    } else if (mode === "compare" && (a.length === 7 || a.length === 8)) {
      const [dir, ap, bp, path, headers, st, mask, expect = ""] = a;
      const r = await compare({ dir, ports: [port(ap), port(bp)], binaries, path, lines: lines(headers), status: status(st), mask: json(mask), expect: expected(expect), expected: expect || null, verification, placement });
      process.stdout.write(`${r.outcome} ${r.seal}\n`);
    } else if (["start", "start-get"].includes(mode) && a.length === 5) {
      const [p, path, headers, st, prefix] = a;
      const get = mode === "start-get" ? planned(path, headers, st) : null;
      if (get?.wire) refuse("start-get needs an ordinary GET");
      const wanted = get ? get.w.status : status(st);
      const r = await capture(port(p), get ? get.w.request.path : path, get ? get.w.request.headers : lines(headers), prefix);
      if (r.status !== String(wanted)) refuse(`${r.line} on ${p} (${prefix}.raw-headers), not status ${wanted}: an answer of another status is no evidence for the plan's mask`);
      if (get) checkStart(get.w.mask, r.block.fields);
      process.stdout.write(`${getStartDigest(r.raw, r.body)}\n`);
    } else if (mode === "start-wire" && a.length === 5) {
      const [p, file, name, script, prefix] = a, { w, wire } = planned(file, name, script);
      if (!wire) refuse("start-wire needs a declarative request");
      const replies = await captureWire(port(p), w.request, w.status, prefix);
      for (const [i, r] of replies.entries()) if (r.status !== String(w.status))
        refuse(`${r.line} on ${p}, reply ${i + 1}, not status ${w.status}: an answer of another status is no evidence for the plan's mask`);
      const manifest = startManifest(replies, w.status, w.mask);
      create(`${prefix}.headers.json`, manifest);
      process.stdout.write(`${sha256(manifest)}\n`);
    } else if (mode === "starts-wire" && (a.length === 7 || a.length === 8)) {
      const [file, name, script, one, s1, two, s2, run] = a, { w, wire } = planned(file, name, script);
      if (!wire) refuse("starts-wire needs a declarative request");
      if (run !== undefined && !validStartRun(run)) refuse("invalid two-start run ID");
      wireStarts(w, wire, [[one, s1], [two, s2]]);
      process.stdout.write(`${startLine(w.mask)}\n${run ? sealedStartRecord(run, w, [s1, s2]) : startRecord(wire, [s1, s2])}\n`);
    } else if ((mode === "starts" && [5, 6].includes(a.length)) || (mode === "starts-get" && [7, 8].includes(a.length))) {
      const [one, s1, two, s2, extra] = a.slice(mode === "starts" ? 1 : 3);
      const get = mode === "starts-get" ? planned(...a.slice(0, 3)) : null;
      const run = get ? extra : undefined;
      if (get?.wire) refuse("starts-get needs an ordinary GET");
      if (run !== undefined && !validStartRun(run)) refuse("invalid two-start run ID");
      const mask = get ? get.w.mask : json(a[0]);
      const wanted = get ? get.w.status : extra === undefined ? undefined : status(extra);
      getStarts(mask, [[one, s1], [two, s2]], wanted);
      process.stdout.write(`${startLine(mask)}\n${run ? sealedStartRecord(run, get.w, [s1, s2]) + "\n" : ""}`);
    } else if (mode === "verified" && [3, 4, 5, 6].includes(a.length)) {
      if (!verification) refuse(`verified requires a sealed-v2 verification pair and repeat proof; ${legacyHint}`);
      const [dir, log, turns, ...plan] = a, workload = plan.length === 3 ? planned(...plan).w : null;
      const wanted = workload ? workload.status : plan.length ? status(plan[0]) : undefined;
      const mask = plan.length === 2 ? json(plan[1]) : workload?.mask;
      const h = checkedVerdict(dir, recordText(log), turns, ["same", "expected"],
        workload ? answerProof(workload) : null, { verification, status: wanted, mask });
      process.stdout.write(`${VERDICT[h.outcome]}; ${h.bodies.line}\n`);
    } else if (mode === "turn" && (a.length === 7 || a.length === 9)) {
      const [perfFile, wrkFile, events, pair, version, raw, csv, cpus, scope] = a, perf = regularBytes(perfFile), wrk = regularBytes(wrkFile);
      appendFileSync(raw, Buffer.concat([Buffer.from(`## pair ${pair} ${version}\n`), perf, wrk]));
      const t = turn(perf, wrk, events, `pair ${pair} ${version}`);
      if (cpus !== undefined) {
        const { checkTurn } = await import("./workers.mjs");
        const bytes = regularBytes(`${perfFile}.tools.log`);
        try { checkTurn(bytes, cpus, `${scope} ${pair} ${version}`, Number(t.requests)); }
        catch (e) { refuse(`multiworker unavailable: ${e.message}`); }
        // The placement's counts seal covers this digest in its own ordered row.
        t.values.push(sha256(bytes));
      }
      appendFileSync(csv, `${pair},${version},${t.requests},${t.values.join(",")}\n`);
    } else if (mode === "put" && (a.length === 1 || a.length === 2)) create(a[0], a.length === 2 ? `${a[1]}\n` : "");
    else usage();
  } catch (e) {
    console.error(`${say}: ${e instanceof Refusal || e?.code === "ENOTREG" || e?.code === "ENOENT" ? e.message : e?.stack ?? e}`);
    process.exit(1);
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await main(process.argv.slice(2));
