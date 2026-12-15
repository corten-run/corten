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
// response's header block alone (final, below): an interim 1xx response's (early hints, say) are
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

const STATUS = /^HTTP\/[0-9.]+ (\d{3})(?: |$)/;

/**
 * The final response's block of headers as curl -D saves them: { line, code, lines, terminated },
 * its status line, status, lines and whether its own blank line was received, or
 * null when headers do not start with a status line. A block starts with a status line, at the
 * start of headers or right after the blank line that ends an interim 1xx block, and ends at its
 * own blank line; the first block whose status is not 1xx (or the last, when no block follows a
 * 1xx one) is the final one. A line inside a block that reads like a status line is one of its
 * header lines, and whatever curl writes after the final block's blank line (a chunked response's
 * trailers) belongs to no block, even a trailer that reads like a status line.
 */
export function finalBlock(headers) {
  const lines = headers.split(/\r?\n/), s = span(lines);
  // The empty string after the last LF is not itself a line: the blank line needs its own LF.
  return s && { line: lines[s.at], code: s.code, lines: lines.slice(s.at, s.end), terminated: s.end < lines.length - 1 };
}

/**
 * Where the final response's block is (finalBlock) among headers' lines, split at each LF:
 * { at, end }, the index of its status line and of the line that ends it (its blank line, or one
 * past the last line), or null when headers do not start with a status line.
 */
export function finalLines(headers) {
  const s = span(headers.split(/\r?\n/));
  return s && { at: s.at, end: s.end };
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

/** The final response's header lines (finalBlock), one per line; none when headers start with no status line. */
export function final(headers) {
  return finalBlock(headers)?.lines.join("\n") ?? "";
}

/** A header line without its line ending. A named line with an invalid value keeps its name. */
export function headerField(line) {
  const colon = line.indexOf(":");
  if (colon < 1) return null;
  const name = line.slice(0, colon).toLowerCase(), raw = line.slice(colon + 1);
  const value = /[\x00-\x08\x0a-\x1f\x7f]/.test(raw) ? null : raw.replace(/^[ \t]+|[ \t]+$/g, "");
  return { name, value };
}

/** The values a response's header lines give a header, in order; null for a malformed value. */
export function values(headers, name) {
  return fieldValues(headers.split(/\r?\n/), name);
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
export function starts(mask, one, two) {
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

/** An answer's masked values must be well-formed; a ranged header must also be sent once, within its range. */
export function stated(mask, headers) {
  if (!mask.length) return [];
  const why = [];
  const fields = finalFields(headers);
  for (const m of mask) {
    const v = fieldValues(fields, m.header);
    if (v.includes(null)) { why.push(malformed(m.header)); continue; }
    if (m.range === undefined) continue;
    if (v.length !== 1) { why.push(`${m.header}: sent ${v.length} times, not once`); continue; }
    if (!(/^-?\d+(\.\d+)?$/.test(v[0]) && Number(v[0]) >= m.range[0] && Number(v[0]) <= m.range[1])) why.push(`${m.header}: "${v[0]}", not a number from ${m.range[0]} to ${m.range[1]}`);
  }
  return why;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [mode, file, ...rest] = process.argv.slice(2);
  const text = (f) => readFileSync(f, "utf8");
  const end = (why) => { for (const w of why) console.error(`mask.mjs: ${w}`); process.exit(why.length ? 1 : 0); };
  if (!["starts", "stated"].includes(mode) || !file || (mode === "starts" && rest.length !== 2)) { console.error("usage: node mask.mjs starts <mask.json> <headers> <headers> | stated <mask.json> <headers>..."); process.exit(2); }
  const mask = JSON.parse(text(file));
  const bad = problems(mask);
  if (bad.length) end(bad);
  if (mode === "starts") end(starts(mask, text(rest[0]), text(rest[1])));
  else end(rest.flatMap((f) => stated(mask, text(f)).map((w) => `${f}: ${w}`)));
}
