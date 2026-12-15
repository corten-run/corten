// One HTTP/1.1 batch template for the answer check and wrk. The existing single GET
// keeps its curl capture and get.lua (including wrk's original static request path).
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import net from "node:net";
import { Answers, chunkedBody } from "../request-cost/requests.mjs";

const MAX_BATCH = 256, MAX_REQUEST = 1024 * 1024, MAX_ANSWERS = 16 * 1024 * 1024;
const MAX_304_HEADERS = 64 * 1024;
const FRAMING = /^(?:content-length|transfer-encoding|connection|upgrade|expect):/i;
const getScript = new URL("./get.lua", import.meta.url);
const exact304 = (r) => r.countStatus === 304 && r.method === "GET" && r.body === undefined && r.chunked === undefined;

/** Explicit method, body, chunk sizes or batch opts into the shared wire definition. */
export const declarative = (r) => r.method !== undefined || r.body !== undefined || r.chunked !== undefined || r.batch !== undefined;

const finalWithBody = (status) => Number.isInteger(status) && status >= 200 && status <= 599 && ![204, 205, 304].includes(status);
export const wireStatusProblem = (r, status, timed = false) => timed && status === 304 && !exact304(r)
  ? "a timed exact 304 needs an explicit GET, no body and request.countStatus set to 304"
  : timed && status >= 400 && status <= 599 && r.countStatus === undefined
  ? "a timed refusal needs request.countStatus set to its exact status"
  : r.countStatus !== undefined && r.countStatus !== status
  ? "request.countStatus must match the workload status"
  : declarative(r) && !finalWithBody(status) && !(status === 304 && exact304(r))
  ? "a declarative request needs a final status that allows content or an exact 304"
  : null;

function countedStatusProblem(r) {
  if (r.countStatus === undefined) return null;
  if (r.countStatus === 304 && !exact304(r)) return "an exact 304 requires an explicit GET without a request body";
  if (r.countStatus === 304 && (!Array.isArray(r.headers) ||
    !r.headers.some(h => typeof h === "string" && /^(?:if-none-match|if-modified-since): *\S/i.test(h))))
    return "an exact 304 requires If-None-Match or If-Modified-Since";
  if (r.countStatus !== 304 && (!Number.isInteger(r.countStatus) || r.countStatus < 400 || r.countStatus > 599))
    return "invalid request.countStatus: expected 304 or an integer from 400 to 599";
  // wrk reconnects on Connection: close without counting the remaining pipelined requests as errors.
  return r.batch === undefined || r.batch === 1 ? null : "request.countStatus requires one request per write";
}

export function requestProblems(r) {
  const why = [];
  if (typeof r.path !== "string" || !/^\/[\x21-\x7e]*$/.test(r.path) || /['"\\#]/.test(r.path)) why.push("request.path, from /, of printable ASCII, with no quote, backslash or fragment (#)");
  const headers = Array.isArray(r.headers) && r.headers.every((h) => typeof h === "string" && /^[\x20-\x7e]*$/.test(h) && /^[A-Za-z0-9-]+: ?\S/.test(h));
  if (!headers) why.push('request.headers, each "Name: value"');
  if (r.script !== undefined) why.push("request.script is opaque: declare method, body and batch in the plan instead");
  const counted = countedStatusProblem(r);
  if (counted) why.push(counted);
  if (!declarative(r)) return why;
  if (r.method !== undefined && (typeof r.method !== "string" || !/^[A-Z]{1,32}$/.test(r.method) || /^(HEAD|CONNECT)$/.test(r.method))) why.push("request.method: uppercase method other than HEAD or CONNECT");
  const text = typeof r.body === "string" && r.body.isWellFormed();
  if (r.body !== undefined && !text) why.push("request.body: UTF-8 text");
  if (r.chunked !== undefined) {
    if (r.body === undefined) why.push("request.chunked requires request.body");
    if (!Array.isArray(r.chunked) || !r.chunked.length || r.chunked.includes(undefined) || r.chunked.some((n) => !Number.isSafeInteger(n) || n < 1))
      why.push("request.chunked: a nonempty list of positive integer byte sizes");
    else if (text && r.chunked.reduce((bytes, n) => bytes + n, 0) !== Buffer.byteLength(r.body))
      why.push("request.chunked sizes must add up to the UTF-8 byte length of request.body");
  }
  if (r.batch !== undefined && (!Number.isInteger(r.batch) || r.batch < 1 || r.batch > MAX_BATCH)) why.push(`request.batch: an integer from 1 to ${MAX_BATCH}`);
  if (headers && (r.headers.some((h) => FRAMING.test(h)) || r.headers.filter((h) => /^host:/i.test(h)).length > 1)) why.push("request.headers: at most one Host, and no framing or connection headers in a declarative request");
  if (!why.length) {
    const t = template(r);
    if ((t.before.length + t.after.length + (t.port ? 5 : 0)) * t.count > MAX_REQUEST) why.push("the request batch exceeds 1 MiB");
  }
  return why;
}

// If Host is not supplied, interpolate only the destination port. Use UTF-8 bytes
// for framing, not the count of JS characters. No other bytes depend on the port.
function template(r) {
  const body = Buffer.from(r.body ?? "", "utf8");
  const host = r.headers.some((h) => /^host:/i.test(h));
  const before = Buffer.from(`${r.method ?? "GET"} ${r.path} HTTP/1.1\r\n${host ? "" : "Host: 127.0.0.1:"}`);
  const fields = [...r.headers];
  if (r.chunked !== undefined) fields.push("Transfer-Encoding: chunked");
  else if (r.body !== undefined) fields.push(`Content-Length: ${body.length}`);
  const head = Buffer.from([...(host ? [] : [""]), ...fields, "", ""].join("\r\n"));
  const after = Buffer.concat([head, r.chunked === undefined ? body : chunkedBody(body, r.chunked)]);
  return { before, after, port: !host, count: r.batch ?? 1 };
}

export function wireBytes(r, port) {
  const t = template(r);
  const one = Buffer.concat([t.before, Buffer.from(t.port ? String(port) : ""), t.after]);
  return Buffer.concat(Array(t.count).fill(one));
}

// Lua's decimal byte escapes preserve the body verbatim, including NUL and multibyte text.
const lua = (bytes) => `"${Array.from(bytes, (b) => b >= 32 && b <= 126 && b !== 34 && b !== 92
  ? String.fromCharCode(b) : `\\${String(b).padStart(3, "0")}`).join("")}"`;

export function requestScript(r) {
  let get;
  if (r.countStatus === undefined) get = readFileSync(getScript);
  else {
    const counted = countedStatusProblem(r);
    if (counted) throw new Error(counted);
    get = exact304(r) ? readFileSync(new URL("./not-modified.lua", import.meta.url))
      : Buffer.from(readFileSync(new URL("./refusal.lua", import.meta.url), "utf8").replace("EXPECTED_STATUS", String(r.countStatus)));
  }
  if (!declarative(r)) return get;
  const { before, after, port, count } = template(r);
  return Buffer.concat([get, Buffer.from(
    `\nlocal batch = (${lua(before)}${port ? ' .. assert(os.getenv("PLACEMENT_REQUEST_PORT"))' : ""} .. ${lua(after)}):rep(${count})\n` +
    "request = function() return batch end\n",
  )]);
}

/** The expected capture proof, in the same field order as written in handoff.json. */
export function wireProof(r) {
  return declarative(r) ? { script: createHash("sha256").update(requestScript(r)).digest("hex"), replies: r.batch ?? 1 } : null;
}

export const headerBytes = (r) => Buffer.from(r.headers.map((h) => `${h}\n`).join(""));
export const maskBytes = (mask) => Buffer.from(JSON.stringify(mask) + "\n");

/** The ordinary GET uses argv and files in addition to the checked Lua script. */
export function checkGetInputs(w, path, status, headers, mask) {
  if (path !== w.request.path) throw new Error("effective GET path differs from the plan");
  if (status !== w.status) throw new Error("effective GET status differs from the plan");
  if (!headers.equals(headerBytes(w.request))) throw new Error("effective GET headers differ from the plan");
  if (!mask.equals(maskBytes(w.mask))) throw new Error("effective GET mask differs from the plan");
}

/** The planned comparison's proof; the unplanned historical GET has none. */
export function answerProof(w) {
  const wire = wireProof(w.request);
  if (wire) return { ...wire, settings: createHash("sha256").update(JSON.stringify([w.status, w.mask])).digest("hex") };
  return { get: createHash("sha256")
    .update(JSON.stringify([w.request.path, w.status, w.request.headers, w.mask]))
    .update("\n").update(requestScript(w.request)).digest("hex") };
}

/** Bind the executable wrk input to the known GET or the declared template. */
export function checkScript(r, script) {
  const why = requestProblems(r);
  if (why.length) throw new Error(why.join("; "));
  if (!script.equals(requestScript(r))) throw new Error("request.lua is not the kit's script for the declared request");
  return wireProof(r);
}

// A wire reply has one block. A bare LF must not give the mask reader an
// earlier end of headers than the length-framed reader saw.
export function wireHeaderLines(raw) {
  const at = raw.indexOf("\r\n\r\n");
  if (at < 0 || at + 4 !== raw.length) throw new Error("expected one CRLF-terminated wire header block");
  const lines = raw.toString("latin1", 0, at).split("\r\n");
  if (lines.some(line => /[\r\n]/.test(line))) throw new Error("wire header lines must end in CRLF");
  return lines;
}

/** The same header-ended 304 check is used at capture and when reading the sealed headers. */
export function notModifiedLine(raw) {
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

// Curl also accepts close-delimited bodies and saves chunked content already
// decoded. The socket reader needs a length to separate replies in the batch.
export function checkFraming(lines, body, { curl = false } = {}) {
  const lengths = lines.filter(h => /^content-length:/i.test(h));
  const codings = lines.filter(h => /^transfer-encoding:/i.test(h));
  if (curl && !lengths.length) {
    if (!codings.length || (codings.length === 1 && /^transfer-encoding:[ \t]*chunked[ \t]*$/i.test(codings[0]))) return;
    throw new Error("unsupported GET transfer coding");
  }
  if (lengths.length !== 1 || codings.length) throw new Error("each reply must have one Content-Length and no transfer coding");
  const length = /^content-length:[ \t]*(\d+)[ \t]*$/i.exec(lengths[0]);
  if (!length || Number(length[1]) !== body.length) throw new Error("Content-Length does not match the body");
}

export function wireReply(raw, body) {
  const lines = wireHeaderLines(raw), line = lines[0];
  const status = /^HTTP\/1\.[01] ([2-5]\d\d)(?: |$)/.exec(line)?.[1];
  if (!finalWithBody(Number(status))) throw new Error("each reply must be a final HTTP/1.x response whose status allows content");
  checkFraming(lines, body);
  return { raw, body, status, line };
}

/** One socket, one write, and exactly one declared batch (or a single header-ended 304). */
export function readBatch(port, r, bound = 10_000) {
  return new Promise((resolve, reject) => {
    const socket = net.createConnection({ host: "127.0.0.1", port, noDelay: true });
    const parser = new Answers(), replies = [], wanted = r.batch ?? 1;
    let received = 0, complete = 0, settled = false, head = Buffer.alloc(0);
    const end = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      socket.destroy();
      if (error) reject(new Error(`the answer batch on ${port}: ${error}`));
      else resolve(replies);
    };
    const timer = setTimeout(() => end(`received ${replies.length} of ${wanted} whole replies within ${bound / 1000} s`), bound);
    socket.on("error", () => end("connection failed"));
    socket.on("close", () => end(`connection closed after ${replies.length} of ${wanted} whole replies`));
    socket.once("connect", () => socket.write(wireBytes(r, port)));
    socket.on("data", (chunk) => {
      received += chunk.length;
      if (received > MAX_ANSWERS) return end("replies exceed 16 MiB");
      if (exact304(r)) {
        if (received > MAX_304_HEADERS) return end("304 headers exceed 64 KiB");
        const from = Math.max(0, head.length - 3);
        head = Buffer.concat([head, chunk], received);
        if (head.indexOf("\r\n\r\n", from) < 0) return;
        let line;
        try { line = notModifiedLine(head); } catch (e) { return end(e.message); }
        replies.push({ raw: head, body: head.subarray(received), status: "304", line });
        return end();
      }
      let frames;
      try { frames = parser.push(chunk); } catch { return end("each reply must have Content-Length framing"); }
      for (const frame of frames) {
        const at = frame.indexOf("\r\n\r\n") + 4, raw = frame.subarray(0, at), body = frame.subarray(at);
        try { replies.push(wireReply(raw, body)); } catch (e) { return end(e.message); }
        complete += frame.length;
      }
      if (replies.length >= wanted) {
        if (replies.length !== wanted || complete !== received) end("received more bytes than the declared reply batch");
        else end();
      }
    });
  });
}
