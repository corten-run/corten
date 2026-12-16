// Replay only. These are the bare-ID and sealed-v1 readers from fe86a7594f.
// In particular, don't pass their retained captures through the v2 HTTP parser.
import { join } from "node:path";
import { answerReader, regularBytes, sha256 } from "./answers.mjs";
import { headerField, problems, startFields } from "./mask.mjs";
import { Refusal } from "./records.mjs";
import { answerProof } from "./request.mjs";

export const decodeRecord = (file, bytes) => bytes.toString("utf8");
export const recordText = (file, bytes = regularBytes(file)) => decodeRecord(file, bytes);
export const placementLines = bytes => bytes.toString("utf8").replace(/\n$/, "").split("\n");
export const parseRecord = text => JSON.parse(text);
export const recordJson = (file, bytes) => JSON.parse(recordText(file, bytes));

const refuse = (why) => { throw new Refusal(why); };
const replyFile = (prefix, replies, i) => replies === 1 ? prefix : `${prefix}.${i + 1}`;
const MAX_304_HEADERS = 64 * 1024;

function wireHeaderLines(raw) {
  const at = raw.indexOf("\r\n\r\n");
  if (at < 0 || at + 4 !== raw.length) throw new Error("expected one CRLF-terminated wire header block");
  const lines = raw.toString("latin1", 0, at).split("\r\n");
  if (lines.some(line => /[\r\n]/.test(line))) throw new Error("wire header lines must end in CRLF");
  return lines;
}

/** The same header-ended 304 check is used at capture and when reading the sealed headers. */
function notModifiedLine(raw) {
  if (raw.length > MAX_304_HEADERS) throw new Error("304 headers exceed 64 KiB");
  const at = raw.indexOf("\r\n\r\n");
  if (at < 0) throw new Error("incomplete 304 headers");
  const [line, ...fields] = wireHeaderLines(raw.subarray(0, at + 4));
  if (!/^HTTP\/1\.[01] 304(?: |$)/.test(line)) throw new Error("expected HTTP/1.x 304");
  if (at + 4 !== raw.length) throw new Error("received more bytes than the declared 304 headers");
  const lengths = fields.filter(h => /^content-length:/i.test(h));
  // wrk can wait for a nonzero representation length even though 304 has no content.
  if (lengths.length > 1 || lengths.some(h => !/^content-length:[ \t]*0[ \t]*$/i.test(h))
    || fields.some(h => /^transfer-encoding:/i.test(h))) throw new Error("the 304 workload requires no transfer coding or nonzero representation length");
  return line;
}

const STATUS = /^HTTP\/[0-9.]+ (\d{3})(?: |$)/;

function finalBlock(headers) {
  const lines = headers.split(/\r?\n/), s = span(lines);
  return s && { line: lines[s.at], code: s.code, lines: lines.slice(s.at, s.end) };
}

function span(lines) {
  for (let at = 0; ;) {
    const code = STATUS.exec(lines[at] ?? "")?.[1];
    if (code === undefined) return null;
    let end = at + 1;
    while (end < lines.length && lines[end] !== "") end++;
    if (!code.startsWith("1") || !STATUS.test(lines[end + 1] ?? "")) return { at, end, code };
    at = end + 1;
  }
}

const fields = headers => (finalBlock(headers)?.lines.slice(1) ?? []).map(headerField).filter(Boolean);
const starts = (mask, one, two) => startFields(mask, fields(one), fields(two));

const shellPlaceholder = "{corten-shell-1}";
function checkedFinal(raw, body) {
  const b = finalBlock(raw.toString("latin1"));
  if (body?.includes(shellPlaceholder) || b?.lines.some(line => line.includes(shellPlaceholder)))
    refuse(`raw final headers or body contain the reserved shell placeholder ${shellPlaceholder}`);
  let key;
  for (const line of b?.lines ?? []) {
    const field = headerField(line);
    if (field?.name !== "corten-shell") continue;
    if (key || !/^[0-9a-f]{16}$/.test(field.value)) refuse("expected at most one corten-shell header with 16 lowercase hex digits");
    key = field.value;
  }
  if (key && b.lines.some(line => /^[ \t]/.test(line))) refuse("folded header in a final block containing corten-shell");
  return { line: b?.line ?? "", code: b?.code ?? null, key };
}

const startLine = (mask) => `two starts of base: every header the plan masks differs between them (${mask.map((m) => m.header).join(", ") || "none masked"})`;
function startManifest(replies, status) {
  const keys = replies.map(({ raw, body }, i) => {
    try { wireHeaderLines(raw); } catch (e) { refuse(`reply ${i + 1}: ${e.message}`); }
    const { key, code } = checkedFinal(raw, body);
    if (code !== String(status)) refuse(`reply ${i + 1} does not have the planned status ${status}`);
    return key;
  });
  if (new Set(keys).size > 1) refuse("corten-shell changed between replies in one start");
  const slots = replies.map(({ raw, body }) => [raw.toString("base64"), sha256(body)]);
  return Buffer.from(JSON.stringify(slots) + "\n");
}
const startRecord = (wire, sums) => `wire starts ${wire.script} sha256 ${sums.join(" ")}`;
const sealedStartRecord = (run, w, sums) => `starts ${run} ${sha256(JSON.stringify(answerProof(w)))} sha256 ${sums.join(" ")}`;

function getStarts(mask, captures, status) {
  const bad = problems(mask);
  if (bad.length) refuse(`the plan's mask is not usable: ${bad.join("; ")}`);
  const [x, y] = captures.map(([file, sum]) => {
    const bytes = regularBytes(file);
    if (sha256(bytes) !== sum) refuse(`${file} is not the headers its start recorded`);
    const { code } = checkedFinal(bytes);
    if (status !== undefined && code !== String(status)) refuse(`${file} does not have the planned status ${status}`);
    return bytes.toString("latin1");
  });
  const why = starts(mask, x, y);
  if (why.length) refuse(why.join("; "));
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
      return { raw: regularBytes(`${at}.raw-headers`), body: regularBytes(`${at}.body`) };
    });
    if (!bytes.equals(startManifest(replies, w.status))) refuse(`${file} does not match the ordered headers and bodies in its start's captures`);
    return replies;
  });
  for (const [i, { raw, body }] of x.entries()) {
    if (!body.equals(y[i].body)) refuse(`reply ${i + 1}: two starts differ in their raw bodies`);
    const why = starts(w.mask, raw.toString("latin1"), y[i].raw.toString("latin1"));
    if (why.length) refuse(`reply ${i + 1}: ${why.join("; ")}`);
  }
}

export const runIdPattern = /^(?:sealed-v1-)?[0-9a-f-]{36}$/;

export function replayStarts(dir, w, wire, run) {
  if (!(wire || run) || !w.mask.length) return;
  const at = join(dir, "verify");
  const [line, record, tail, ...rest] = regularBytes(join(at, "starts.txt")).toString("utf8").split("\n");
  const sums = / sha256 ([a-f0-9]{64}) ([a-f0-9]{64})$/.exec(record ?? "")?.slice(1);
  if (!sums || line !== startLine(w.mask) || record !== (run ? sealedStartRecord(run, w, sums) : startRecord(wire, sums)) || tail !== "" || rest.length)
    refuse("starts.txt is not the ordered mask proof for this request");
  const logged = regularBytes(join(dir, "verify.log")).toString("utf8").split("\n").filter((l) => l.startsWith(run ? "starts " : "wire starts "));
  if (logged.length !== 1 || logged[0] !== record) refuse("verify.log does not confirm the saved two-start mask proof");
  const captures = sums.map((sum, i) => [join(at, `start-${i + 1}${wire ? "" : ".raw-headers"}`), sum]);
  if (wire) wireStarts(w, wire, captures);
  else getStarts(w.mask, captures, w.status);
}

const sealOf = ({ outcome, diff, bodies, wire, headers304, verification, placement }) => Buffer.from(`${JSON.stringify({ outcome, diff, bodies, wire, headers304, verification, placement })}\n`);
const validVerification = (v) => typeof v === "string" && /^sealed-v1-[0-9a-f-]{36} [0-9a-f]{64} (?:base|head)-p\d+ [0-9a-f]{64}$/.test(v);

function parseHandoff(seal) {
  let h;
  try { h = JSON.parse(seal.toString("utf8")); } catch { return null; }
  return h && [h.outcome, h.diff, h.bodies].every(v => typeof v === "string") &&
    [h.diff, h.bodies].every(d => /^[0-9a-f]{64}$/.test(d)) && seal.equals(sealOf(h)) ? h : null;
}

export const { handoff, checkedVerdict, checkedPlacement } = answerReader({
  parseHandoff, validVerification, recordText,
  checkRepeat: (_dir, _h, wire, status) => Boolean(wire && status === 304),
  check304(raw) { notModifiedLine(raw); checkedFinal(raw); },
});
