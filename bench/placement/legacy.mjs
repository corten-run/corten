// Replay only. These are the bare-ID and sealed-v1 readers from fe86a7594f.
// In particular, don't pass their retained captures through the v2 HTTP parser.
import { join } from "node:path";
import { regularBytes, sha256, VERDICT } from "./answers.mjs";
import { headerField, problems } from "./mask.mjs";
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

function fieldValues(lines, name) {
  const out = [];
  const key = name.toLowerCase();
  for (const l of lines) {
    const field = headerField(l);
    if (field?.name === key) out.push(field.value);
  }
  return out;
}

const finalFields = (headers) => finalBlock(headers)?.lines.slice(1) ?? [];
const malformed = (name) => `${name}: malformed value in the final response`;

/**
 * Two starts of one binary: each masked header, with a stated range or without, differs between
 * them. "Can differ between starts" is read here as "did differ between the two starts the kit
 * made", so a header with a range that can differ and did not in these two is refused as well;
 * whether a range may instead be taken on the plan's word is the rule's to say, not this kit's.
 */
function starts(mask, one, two) {
  const why = [];
  const first = finalFields(one), second = finalFields(two);
  // The two starts run one binary, even when the plan masks no headers.
  if (fieldValues(first, "corten-shell")[0] !== fieldValues(second, "corten-shell")[0])
    why.push("corten-shell changed between two starts of one binary");
  for (const m of mask) {
    const a = fieldValues(first, m.header), b = fieldValues(second, m.header);
    if (a.includes(null) || b.includes(null)) why.push(malformed(m.header));
    else if (a.length !== 1 || b.length !== 1) why.push(`${m.header}: two starts sent it ${a.length} and ${b.length} times; a masked value is one each start sends once`);
    else if (a[0] === b[0]) why.push(`${m.header}: two starts of one binary both sent "${a[0]}"; only a value that differs between starts is masked${m.range === undefined ? "" : ". The kit shows that by the two starts it makes and does not take it on the plan's word, so a header with a range that can differ between starts and did not in these two stops the run here. The plan's author can leave it out of the mask, when this workload always sends that value (a placement whose answers then differ in it fails), or ask on the pull request whether the rule lets a range stand on the plan's word, which this kit does not do"}`);
  }
  return why;
}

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

// Old GETs can have just the summary. Parse the entire retained record:
// a damaged separator must not turn a sealed identity into an absent one.
export function replayStarts(dir, w, wire, run) {
  for (const file of ["verify/starts.txt", "verify.log"]) {
    let text;
    try { text = recordText(join(dir, file)); }
    catch (e) { if (e.code === "ENOENT") continue; throw e; }
    if (file === "verify.log") text = text.replace(/\nverify: \d+ placements answer as their unpadded binary\n$/, "\n");
    const summary = startLine(w.mask) + "\n";
    if (text === summary) continue;
    const record = text.slice(summary.length);
    const marker = /^(starts \S+|wire starts) [a-f0-9]{64} sha256 [a-f0-9]{64} [a-f0-9]{64}\n$/.exec(record);
    if (!text.startsWith(summary) || !marker || (!run && !wire) ||
        marker[1] !== (run ? "starts " + run : "wire starts"))
      refuse(`${run ? "sealed" : "bare"} run ID conflicts with evidence in ${file}: not the ordered mask proof` +
        (file === "verify.log" ? "; verify.log does not confirm the saved two-start mask proof" : ""));
  }
  if ((wire || run) && w.mask.length) maskedStarts(dir, w, wire, run);
}

function maskedStarts(dir, w, wire, run) {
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
const captureNames = ["A", "A-again", "B"];

const BODIES = /^body (\d+) bytes as received, sha256 ([0-9a-f]{16}) A and ([0-9a-f]{16}) B$/;

export function parseHandoff(seal) {
  let h;
  try { h = JSON.parse(seal.toString("utf8")); } catch { return null; }
  return h && [h.outcome, h.diff, h.bodies].every(v => typeof v === "string") &&
    [h.diff, h.bodies].every(d => /^[0-9a-f]{64}$/.test(d)) && seal.equals(sealOf(h)) ? h : null;
}

/**
 * What a comparison turns.sh made, and then stopped its servers after, left in dir, verified: the
 * line "<say>: handoff sha256 <hex>" it printed after that stop, once, in log (its output); the
 * handoff.json of that SHA-256, in the one form compare() writes (so no key twice, and nothing
 * else); diff.txt and bodies.txt of the SHA-256s it names; an outcome among allowed, with a
 * diff.txt empty for "same" and not for the others, and one body for "same". Returns
 * { outcome, diff, bodies: { line, bytes, a, b } }, diff diff.txt's bytes, or why not as a
 * string. Throws for a file that is not a regular file (code ENOTREG) or not there (lstat's error).
 */
export function handoff(dir, log, say, allowed, wire = null, { seal: placementSeal = null, placement = null, verification = null, status } = {}) {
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
  if (wire && status === 304) {
    const empty = sha256(Buffer.alloc(0)).slice(0, 16);
    if (Number(m[1]) !== 0 || m[2] !== empty || m[3] !== empty) return "the 304 comparison did not seal two empty bodies";
    if (!Array.isArray(h.headers304) || h.headers304.length !== captureNames.length
      || h.headers304.some(d => typeof d !== "string" || !/^[0-9a-f]{64}$/.test(d))) return "the comparison did not seal all three 304 headers";
    for (const [i, name] of captureNames.entries()) {
      const raw = regularBytes(join(dir, `${name}.raw-headers`));
      if (sha256(raw) !== h.headers304[i]) return `${name}'s headers do not match the 304 seal`;
      try { notModifiedLine(raw); checkedFinal(raw); } catch (e) { return `${name}: ${e.message}`; }
    }
  } else if (h.headers304 !== undefined) return "unexpected 304 header proof for this workload";
  return { outcome: h.outcome, diff, bodies: { line: m[0], bytes: Number(m[1]), a: m[2], b: m[3] } };
}

/** A saved comparison must have the same verdict as its post-stop handoff. */
export function checkedVerdict(dir, log, say, allowed, wire, binding) {
  const h = handoff(dir, log, say, allowed, wire, binding);
  if (typeof h === "string") refuse(h);
  if (!regularBytes(join(dir, "verdict.txt")).equals(Buffer.from(`${VERDICT[h.outcome]}\n`))) refuse(`${join(dir, "verdict.txt")} is not the verdict of the outcome turns.sh sealed, ${h.outcome}`);
  return h;
}

/** Read a completed placement's verdict and bodies against the plan's exact expected difference. */
export function checkedPlacement(dir, workload, wire, expected, identity, status) {
  const h = checkedVerdict(dir, regularBytes(join(dir, "confirmed.txt")).toString("utf8"),
    `turns: ${workload}`, [expected ? "expected" : "same"], wire, { ...identity, status });
  if (expected && !expected.equals(h.diff)) refuse("its sealed difference is not the plan's expected difference");
  return h;
}
