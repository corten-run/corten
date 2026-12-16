// mask.mjs: the header values a plan masks when two answers are compared (the placement plan's
// first point, CONTRIBUTING.md#pull-requests): "only the header values the plan names masked,
// each one that differs between two starts of one binary (a keyed `ETag`). A header value the
// workload's cost depends on, as `kept`'s depends on `Age`, is masked for that comparison only if
// it can differ between starts, and is then checked separately against the value or range the
// plan states, not accepted as any number." So every masked header, with a stated range or
// without, must be shown to differ between two starts of one binary, and one with a range is then
// also held to it in every answer. A plan cannot mask a body. The kit handles the shell key
// separately (answers.mjs, comparisonBytes). A mask is the workload's `mask`
// in the plan, a list of { "header": name } with an optional "range": [low, high] (numbers, low
// under high). The kit takes a range and no single value: a header that two starts must send
// differently cannot also be one stated value in every answer. Both checks read the final
// response's header block alone (finalBlock, below): an interim 1xx response's (early hints, say) are
// no evidence for the answer's own, so a masked header an interim block sends and the final one
// does not is sent 0 times, and neither are the chunked trailers curl writes after the final
// block's blank line. The comparison masks a header within the final block alone, the block these
// checks read, and compares an interim block and the trailers with no header masked, though, as
// in the final block, with each line's CR before its LF taken off and every Date line left out
// (answers.mjs, comparisonBytes).
//   node mask.mjs starts <mask.json> <headers> <headers>  two starts of one binary: exit 1 unless
//                                                       each masked header was sent once by both
//                                                       and differs
//   node mask.mjs stated <mask.json> <headers>...       check masked values and any stated ranges
// <headers> is a response's header lines as curl -D saves them.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Refusal } from "./records.mjs";

/** Why a mask is not usable, or [] when it is. */
export function problems(mask) {
  if (!Array.isArray(mask)) return ["mask is not a list"];
  const why = [], seen = new Set();
  for (const m of mask) {
    const name = typeof m?.header === "string" ? m.header.toLowerCase() : "";
    if (!/^[a-z0-9-]+$/.test(name)) { why.push(`mask: ${JSON.stringify(m?.header)} is not a header name`); continue; }
    if (name === "date") why.push("mask: Date is left out of every comparison and is not masked");
    if (name === "corten-shell") why.push("mask: corten-shell is checked as a build key, not masked");
    if (seen.has(name)) why.push(`mask: ${name} is named twice`);
    seen.add(name);
    if (Object.keys(m).some((k) => k !== "header" && k !== "range")) why.push(`mask: ${name} has a field other than header and range`);
    if (m.range !== undefined && (!Array.isArray(m.range) || m.range.length !== 2 || !m.range.every(Number.isFinite) || m.range[0] >= m.range[1])) why.push(`mask: ${name}'s range is not [low, high] with low under high: a header that differs between two starts takes more than one value`);
  }
  return why;
}

// An upgrade can leave opaque bytes before another HTTP block in curl's
// body file. A status-like substring alone is not a response. Use the same
// status and field grammar, including for a standalone interim block.
const statusLine = /HTTP\/1\.([01]) ([1-5]\d\d)(?: [\t\x20-\x7e\x80-\xff]*)?$/;
function switchedResponse(body) {
  const lines = body.toString("latin1").split("\r\n");
  let inBlock = false;
  for (const line of lines.slice(0, -1)) {
    if (inBlock) {
      if (!line) return true;
      try { checkedField(line); continue; }
      catch (e) { if (!(e instanceof Refusal)) throw e; }
    }
    inBlock = statusLine.test(line);
  }
  return false;
}

// curl -D writes complete CRLF blocks, then just the trailer fields (no
// second blank line). Never use an interim block as an answer at EOF.
export function finalBlock(headers, { status, body, wire = false } = {}) {
  const lines = headers.split("\r\n");
  if (lines.pop() !== "") throw new Refusal("missing final blank line or incomplete trailer (expected CRLF)");
  if (lines.some(line => /[\r\n]/.test(line))) throw new Refusal("header lines must end in CRLF");
  for (let at = 0; ;) {
    const line = lines[at];
    // Both curl and the declared reader accept a line ending at the code.
    const match = statusLine.exec(line);
    if (match?.index !== 0) throw new Refusal("expected a complete HTTP/1.0 or HTTP/1.1 status line for the final response or an interim block");
    const [, minor, code] = match;
    const end = lines.indexOf("", at + 1);
    if (end < 0) throw new Refusal("the response headers lack a terminating blank line");
    const fields = lines.slice(at + 1, end).map(checkedField);
    const lengths = fieldValues(fields, "content-length");
    const codings = fieldValues(fields, "transfer-encoding");
    if (code.startsWith("1")) {
      // Tolerate a single zero on curl upgrades. It never frames the switched stream.
      if (wire || codings.length || (lengths.length && (code !== "101" || lengths.length !== 1 || lengths[0] !== "0")))
        throw new Refusal("unexpected switch, wire interim response or framing on an interim response");
      if (code !== "101") {
        at = end + 1;
        continue;
      }
      if (body && switchedResponse(body)) throw new Refusal("unexpected HTTP response after a switch");
    }
    if (status !== undefined && code !== String(status)) throw new Refusal("the final response does not have the planned status " + status);
    if (lengths.length > 1 || (lengths.length && (!/^\d+$/.test(lengths[0]) || codings.length)))
      throw new Refusal("invalid or duplicate Content-Length or conflicting transfer coding");
    if (codings.length && (wire || minor === "0" || codings.length !== 1 || !/^chunked$/i.test(codings[0])))
      throw new Refusal("unsupported GET transfer coding");
    if (code === "204" || code === "304") {
      if (code === "204" && (codings.length || lengths.length))
        throw new Refusal("204 forbids Content-Length and transfer coding");
      // wrk can wait for content even when a 304 length describes the representation.
      if (wire && (codings.length || (lengths.length && lengths[0] !== "0")))
        throw new Refusal("the 304 workload requires no transfer coding or nonzero representation length");
      if (body?.length) throw new Refusal("the body must be empty for a " + code);
    } else {
      if (wire && !lengths.length) throw new Refusal("each reply must have one Content-Length and no transfer coding");
      if (code !== "101" && body && lengths.length && Number(lengths[0]) !== body.length)
        throw new Refusal("Content-Length does not match the body");
    }
    if (end + 1 < lines.length) {
      if (!codings.length || code === "304") throw new Refusal("unexpected bytes after the final header block");
      for (const trailer of lines.slice(end + 1)) {
        const { name } = checkedField(trailer);
        if (name === "content-length" || name === "transfer-encoding") throw new Refusal("framing in a trailer");
      }
    }
    return { line, code, fields, lines, at, end };
  }
}

function checkedField(line) {
  if (/^[ \t]/.test(line)) throw new Refusal("folded header is not supported");
  const field = headerField(line);
  if (!field || !/^[!#$%&'*+.^_\x60|~0-9a-z-]+$/.test(field.name) || field.value === null)
    throw new Refusal("malformed HTTP header or trailer");
  return field;
}

/** A header line without its line ending. A named line with an invalid value keeps its name. */
export function headerField(line) {
  const colon = line.indexOf(":");
  if (colon < 1) return null;
  const name = line.slice(0, colon).toLowerCase(), raw = line.slice(colon + 1);
  const value = /[\x00-\x08\x0a-\x1f\x7f]/.test(raw) ? null : raw.replace(/^[ \t]+|[ \t]+$/g, "");
  return { name, value };
}

/** The values of a final header, in order. */
export function values(headers, name) {
  return fieldValues(finalBlock(headers).fields, name);
}

function fieldValues(fields, name) {
  const key = name.toLowerCase();
  return fields.filter(field => field.name === key).map(field => field.value);
}

/**
 * Two starts of one binary: each masked header, with a stated range or without, differs between
 * them. "Can differ between starts" is read here as "did differ between the two starts the kit
 * made", so a header with a range that can differ and did not in these two is refused as well;
 * whether a range may instead be taken on the plan's word is the rule's to say, not this kit's.
 */
export function starts(mask, one, two) {
  let first, second;
  try { first = finalBlock(one).fields; second = finalBlock(two).fields; }
  catch (e) { return [e.message]; }
  return startFields(mask, first, second);
}

export function startFields(mask, first, second) {
  const why = [];
  // The two starts run one binary, even when the plan masks no headers.
  if (fieldValues(first, "corten-shell")[0] !== fieldValues(second, "corten-shell")[0])
    why.push("corten-shell changed between two starts of one binary");
  for (const m of mask) {
    const a = fieldValues(first, m.header), b = fieldValues(second, m.header);
    if (a.includes(null) || b.includes(null)) why.push(`${m.header}: malformed value in the final response`);
    else if (a.length !== 1 || b.length !== 1) why.push(`${m.header}: two starts sent it ${a.length} and ${b.length} times; a masked value is one each start sends once`);
    else if (a[0] === b[0]) why.push(`${m.header}: two starts of one binary both sent "${a[0]}"; only a value that differs between starts is masked${m.range === undefined ? "" : ". The kit shows that by the two starts it makes and does not take it on the plan's word, so a header with a range that can differ between starts and did not in these two stops the run here. The plan's author can leave it out of the mask, when this workload always sends that value (a placement whose answers then differ in it fails), or ask on the pull request whether the rule lets a range stand on the plan's word, which this kit does not do"}`);
  }
  return why;
}

/** An answer's masked values must be well-formed; a ranged header must also be sent once, within its range. */
export function stated(mask, headers) {
  let fields;
  try { fields = finalBlock(headers).fields; } catch (e) { return [e.message]; }
  return statedFields(mask, fields);
}

export function statedFields(mask, fields) {
  const why = [];
  for (const m of mask) {
    const v = fieldValues(fields, m.header);
    if (m.range === undefined) continue;
    if (v.length !== 1) { why.push(`${m.header}: sent ${v.length} times, not once`); continue; }
    if (!(/^-?\d+(\.\d+)?$/.test(v[0]) && Number(v[0]) >= m.range[0] && Number(v[0]) <= m.range[1])) why.push(`${m.header}: "${v[0]}", not a number from ${m.range[0]} to ${m.range[1]}`);
  }
  return why;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [mode, file, ...rest] = process.argv.slice(2);
  const text = (f) => readFileSync(f, "latin1");
  const end = (why) => { for (const w of why) console.error(`mask.mjs: ${w}`); process.exit(why.length ? 1 : 0); };
  if (!["starts", "stated"].includes(mode) || !file || (mode === "starts" && rest.length !== 2)) { console.error("usage: node mask.mjs starts <mask.json> <headers> <headers> | stated <mask.json> <headers>..."); process.exit(2); }
  const mask = JSON.parse(readFileSync(file, "utf8"));
  const bad = problems(mask);
  if (bad.length) end(bad);
  if (mode === "starts") end(starts(mask, text(rest[0]), text(rest[1])));
  else end(rest.flatMap((f) => stated(mask, text(f)).map((w) => `${f}: ${w}`)));
}
