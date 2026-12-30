import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { constants, zstdCompressSync, zstdDecompressSync } from "node:zlib";
import { Answers, casesFor, FILE_TAG, HSTS, prefill, recorded } from "./requests.mjs";

const cases = casesFor(false);

// Select historical answers from this released source, never as a fallback on a mismatch.
const V031 = "907da923b9088fde5f433be20d61613e41d91777";
// The 0.3.2 patch has the same server source and Hyper pins as 0.3.1.
const V032 = "124aafa8c937672c9bdc8f856751e51b8bb8a7ec";
// First commit with the encoded answer, also on the topic branch before the merge.
const COOKIE_PATH_ENCODING = "3821852f148ef42e227ea80e438f13a457247938";
const RAW_COOKIE_PATH = "a=1; Path=/caf\u00e9; SameSite=Lax; HttpOnly; Secure";
// First commit whose unstaged answers carry the policy's Strict-Transport-Security, also on the
// topic branch before the merge.
const UNSTAGED_HSTS = "5e35c6ef15e1042919b0864e59a730c5f28d74e1";
// First commit that answers a per-request tie of gzip and Brotli up to 16 KiB with gzip (#3226),
// also on the topic branch before its merges of main.
const REQUEST_GZIP_FIRST = "508317952bec6b14627b138865a986fa718ba1df";
const FILE_MATCH = "1683d7a4ada668264d2e90693a5f42d2d7d8bf93";
const FILE_REVALIDATE = "db2ee2c88b061a643b5a87ab2d4444242dad486c";
const wireChanges = {
  "prefill-f32": "f87898e654d979a219a98a7892468c02b29a5826",
  "prefill-f64": "36ff37162a58ec612c5213527c94d47ec57ad6ac",
  "options-star": "72b3003c35ac7788829633fc53b16482d49d26ab",
  "connect-tunnel": "72b3003c35ac7788829633fc53b16482d49d26ab",
  "connect-portless": "72b3003c35ac7788829633fc53b16482d49d26ab",
  "cookie-path": COOKIE_PATH_ENCODING,
  "static-match-range": FILE_MATCH,
  "static-stale-range": FILE_MATCH,
  "static-match-range-pass": FILE_MATCH,
  "static-match-unsatisfiable": FILE_MATCH,
  "static-304-zstd": FILE_REVALIDATE,
  "static-304-zstd-pass": FILE_REVALIDATE,
  "unstaged-hsts": UNSTAGED_HSTS,
  "pipeline-hsts": UNSTAGED_HSTS,
};
const OLD_404 = { status: 404, type: "application/problem+json", body: '{"title":"Not Found","status":404}' };
const change = (number, title) => ({ title, url: `https://github.com/corten-run/corten/pull/${number}` });
const targets = change(2635, "Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines");
const fileMatch = change(2752, "Honor If-Match before sending a static file or range");
const fileRevalidate = change(2786, "Keep the selected static validator on a 304");
const lateRange = {
  expected: {}, base: "206 with Content-Range in the file headers", candidate: "206 with Content-Range after finalization",
  reason: "The matching precondition and range now settle on the selected response; field order differs.", source: fileMatch,
};
const codedRevalidation = {
  expected: { fileTag: FILE_TAG }, base: "304 with the strong file tag", candidate: "304 with the weak file tag",
  reason: "The 304 now keeps the validator of the selected dynamic-zstd representation.", source: fileRevalidate,
};
const unstagedHsts = {
  expected: { hsts: null }, base: "200 without Strict-Transport-Security", candidate: `200 with Strict-Transport-Security: ${HSTS}`,
  reason: "An unstaged route's answer in an app that says hsts now carries the line its staged answers carry.",
  source: change(3219, "Send Strict-Transport-Security on unstaged answers and the floor's refusals"),
};
const prior = new Map([
  ["prefill-f32", {
    expected: { body: prefill(/<input type="number" name="gauge" value="335545\.09" min="0" max="1000000" step="0\.05">/) },
    base: "200; number input value 335545.09", candidate: "200; number input value 335545.10",
    reason: "The native prefill now stays on the submitted decimal grid.",
    source: change(2621, "Keep large f32 NumberField prefills on the exact step grid"),
  }],
  ["prefill-f64", {
    expected: { body: prefill(/<input type="number" name="amount" value="0" min="0\.35" max="10" step="1">/) },
    base: "200; number input value 0", candidate: "200; number input value 0.35",
    reason: "The native prefill now preserves the grid origin.",
    source: change(2531, "Keep server-rendered NumberField prefills on the finer minimum grid"),
  }],
  ["options-star", {
    expected: OLD_404, base: "404 problem+json", candidate: "204 with the server's Allow list",
    reason: "Server-wide OPTIONS is answered before routing.",
    source: targets,
  }],
  ["connect-tunnel", {
    expected: OLD_404, base: "404 problem+json", candidate: "501 Not implemented.",
    reason: "The server explicitly declines an authority-form tunnel request.",
    source: targets,
  }],
  ["connect-portless", {
    expected: OLD_404, base: "404 problem+json", candidate: "400 Bad request.",
    reason: "The server now requires a port in the authority target.",
    source: targets,
  }],
  ["cookie-path", {
    expected: { setCookie: RAW_COOKIE_PATH },
    base: "200; Path=/café (raw UTF-8)", candidate: "200; Path=/caf%C3%A9",
    reason: "A browser matches the cookie's path against its encoded request path byte for byte.",
    source: change(3075, "Percent-encode a cookie path as a browser requests it"),
  }],
  ["static-match-range", lateRange],
  ["static-stale-range", {
    expected: { status: 206, type: cases["static-range"].type, body: cases["static-range"].body },
    base: "206 with the exact file slice", candidate: "empty 412 with the file tag and no-store",
    reason: "A stale If-Match now refuses before the range can be sent.", source: fileMatch,
  }],
  ["static-match-range-pass", lateRange],
  ["static-match-unsatisfiable", {
    expected: {}, base: "empty 416 without Vary", candidate: "empty 416 with Vary: accept-encoding",
    reason: "A matching precondition now reaches the deferred 416 with the selected response's Vary field.", source: fileMatch,
  }],
  ["static-304-zstd", codedRevalidation],
  ["static-304-zstd-pass", codedRevalidation],
  ["unstaged-hsts", unstagedHsts],
  ["pipeline-hsts", unstagedHsts],
]);
const nativeRemoval = change(2959, "Serve every HTTP/1 connection with Corten's own connection and drop hyper as a runtime dependency");
const transport = new Map([
  ["empty-leading-lines", {
    base: "200 OK with 3 and the staged API headers", candidate: "empty 400 Bad Request before routing",
    reason: "Corten bounds the leading empty lines before routing, so the API does not add its headers or body.", source: nativeRemoval,
  }],
  ["long-method-head", {
    base: "empty 431 Request Header Fields Too Large", candidate: "empty 501 Not Implemented",
    reason: "Corten distinguishes an unfinished method that fills the head limit from a large head.", source: nativeRemoval,
  }],
  ["post-long-many-fields", {
    base: "kept POST 200 with 23, then empty 431", candidate: "same POST answer, then empty 501",
    reason: "Corten classifies the over-limit method before the fields beyond the head limit.", source: nativeRemoval,
  }],
  ["post-long-method-byte", {
    base: "kept POST 200 with 23, then empty 400", candidate: "same POST answer, then empty 501",
    reason: "Corten classifies the over-limit method before the invalid byte beyond the head limit.", source: nativeRemoval,
  }],
]);
const prefillChanges = {
  "prefill-f32": ["gauge", "335545.09", "335545.10"],
  "prefill-f64": ["amount", "0", "0.35"],
};
const targetStatus = {
  "options-star": "HTTP/1.1 204 No Content",
  "connect-tunnel": "HTTP/1.1 501 Not Implemented",
  "connect-portless": "HTTP/1.1 400 Bad Request",
};

/** Whether `commit` predates the commit that changed `name`'s answer in a paired pull request run. */
function predates(name, commit) {
  const changed = sourceChanges.get(name);
  assert.ok(changed, `${name}: no answer change selected by source history`);
  assert.match(commit, /^[0-9a-f]{40}$/, `${name} answer selection needs the full source commit`);
  const repo = ["--no-replace-objects", "-C", fileURLToPath(new URL(".", import.meta.url))];
  assert.equal(execFileSync("git", [...repo, "rev-parse", "--is-shallow-repository"], { encoding: "utf8" }).trim(),
    "false", `${name} answer selection requires complete source history`);
  const peeled = spawnSync("git", [...repo, "rev-parse", "--verify", "--quiet", `${commit}^{commit}`], { encoding: "utf8" });
  assert.ok(peeled.status === 0 && peeled.stdout.trim() === commit, `${name} answer selection needs a commit object, not a tag or tree`);
  const result = spawnSync("git", [...repo, "merge-base", "--is-ancestor", changed.commit, commit]);
  assert.ok(result.status === 0 || result.status === 1, `cannot establish ${name} source history`);
  return result.status === 1;
}

/** Hosted PR comparisons also use the measured commits, not the kit checkout or the observed bytes. */
export function hasHistoricalCookiePath(commit) {
  return predates("cookie-path", commit);
}

/** Whether `commit` predates gzip taking a tie with Brotli, so `json-compressed-own` is Brotli. */
export function hasHistoricalJsonCoding(commit) {
  return predates("json-compressed-own", commit);
}

/**
 * The answers a paired pull request run holds `commit`'s build to where they differ from the
 * cases', for the named cases whose answer changed at a known commit: chosen from source
 * history before either probe starts, never from a response.
 * @param {string[]} names @param {string} commit @param {boolean} native
 */
export function sourceExpected(names, commit, native = false) {
  return new Map(names.filter((name) => sourceChanges.has(name) && predates(name, commit))
    .map((name) => [name, /** @type {NonNullable<ReturnType<typeof sourceChanges.get>>} */ (sourceChanges.get(name)).before(native)]));
}

/** Select from source history, before starting either probe. */
export function historicalPlan(base, head, includes) {
  if (!includes(V031, base)) return { base: [], head: [] };
  const hasChange = (name, commit) => includes(wireChanges[name], commit);
  const old = (commit) => [...prior.keys()].filter((name) => !hasChange(name, commit));
  const selected = { base: old(base), head: old(head) };
  assert.ok(selected.head.every((name) => selected.base.includes(name)), "candidate predates a released wire change");
  if (selected.head.length) {
    // An unrelated branch is not proof that it retained the exact historical responses.
    assert.ok(includes(V031, head), "candidate without the expected wire changes does not descend from v0.3.1");
  }
  return selected;
}

export function differences(identity, mixed = false) {
  const changed = new Map(identity.historical.base.filter((name) => !identity.historical.head.includes(name))
    .map((name) => [name, prior.get(name)]));
  if (mixed && (identity.base === V031 || identity.base === V032)) {
    for (const [name, detail] of transport) changed.set(name, detail);
  }
  return changed;
}

/** A planned JSON read answered before gzip took the tie: the same rows, as Brotli. */
function brotliJson(native = false) {
  const row = casesFor(native)["json-compressed-own"];
  assert.ok(row && row.own && row.encoding === "gzip" && !row.turnover,
    "json-compressed-own: unexpected request shape for its pre-gzip answer");
  return { ...row, encoding: /** @type {const} */ ("br") };
}

// Ordinary pairs: a case whose answer changed at a commit, and the answer a build before it gives.
const sourceChanges = new Map([
  ["cookie-path", { commit: COOKIE_PATH_ENCODING, before: (/** @type {boolean} */ native) => historicalExpected("cookie-path", native) }],
  ["json-compressed-own", { commit: REQUEST_GZIP_FIRST, before: brotliJson }],
  ["unstaged-hsts", { commit: UNSTAGED_HSTS, before: (/** @type {boolean} */ native) => historicalExpected("unstaged-hsts", native) }],
  ["pipeline-hsts", { commit: UNSTAGED_HSTS, before: (/** @type {boolean} */ native) => historicalExpected("pipeline-hsts", native) }],
]);

export function historicalExpected(name, native = false) {
  const row = casesFor(native)[name];
  const turnover = name === "connect-tunnel" || name === "connect-portless" ? "close" : undefined;
  assert.ok(prior.has(name) && row && Boolean(row.own) === native && row.turnover === turnover && !row.afterPost && !row.before &&
    !row.split && !row.hosts && !row.accessLog, `${name}: unexpected request shape for this release oracle`);
  return { ...row, ...prior.get(name).expected };
}

export function releaseAnswer(identity, side, name, bytes, native = false, options) {
  const expected = identity.historical[side].includes(name) ? historicalExpected(name, native) : casesFor(native)[name];
  return recorded(name, bytes, expected, options);
}

const DOCUMENTS = new Set(["page", "page-prose", "page-public", "page-browser", "page-browser-own", "page-new-browser", "page-caller-browser", "page-304-browser", "page-caller-cookie", "page-layout", "prefill-f32-exact",
  "error-page", "error-page-private", "error-page-relayed", ...Object.keys(prefillChanges)]);
// Their shell key is not `page`'s: a handler that reads its `Caller` has the caller in the key, and
// the probe's error page and its layout that reads a count have layouts of their own.
const OWN_KEY = new Set(["page-new-browser", "page-caller-browser", "page-caller-cookie", "page-layout", "error-page", "error-page-private", "error-page-relayed"]);
// The level a page is compressed at per request (`ZSTD_LEVEL` in `crates/corten/src/compress.rs`).
const ZSTD = { params: { [constants.ZSTD_c_compressionLevel]: 1 } };
const POLICY = new Set(["text", "text-browser", "relay-client", "relay-unchecked", "relay-unchecked-post", "media", "media-stream", "json", "json-prose", "json-compressed-own", "rebuilt-json", "screen-json",
  "close", "close-own", "switch", "switch-own", ...DOCUMENTS,
  ...Object.keys(cases).filter((name) => name.startsWith("static-"))]);

function parts(bytes) {
  const end = bytes.indexOf("\r\n\r\n");
  assert.ok(end !== -1, "missing response head");
  return [bytes.latin1Slice(0, end), bytes.subarray(end + 4)];
}

function once(text, exact, replacement) {
  const at = text.indexOf(exact);
  assert.ok(at !== -1 && text.indexOf(exact, at + exact.length) === -1, "missing or duplicate response field");
  return text.slice(0, at) + replacement + text.slice(at + exact.length);
}

// The two case oracles already proved the status, framing, tag, file bytes and range.
// Ignore only the fields changed or moved by the named static-file change.
function staticRemainder(name, bytes, old) {
  const [head, body] = parts(bytes);
  const [status, ...fields] = head.split("\r\n");
  let kept = "\r\n" + fields.join("\r\n") + "\r\n";
  const omit = (field) => { kept = once(kept, `\r\n${field}\r\n`, "\r\n"); };
  if (name === "static-stale-range") {
    assert.equal(status, old ? "HTTP/1.1 206 Partial Content" : "HTTP/1.1 412 Precondition Failed");
    omit(`content-length: ${body.length}`);
    omit(`cache-control: ${old ? "no-cache" : "private, no-store"}`);
    omit("cross-origin-opener-policy: same-origin");
    if (old) {
      omit("content-type: text/vtt; charset=utf-8");
      omit("content-range: bytes 157-1180/3520");
    }
  } else if (name === "static-match-unsatisfiable") {
    if (!old) omit("vary: accept-encoding");
    assert.ok(!/^vary:/im.test(kept), "unexpected Vary field");
    // The deferred refusal reconstructs the header map; compare all remaining fields.
    kept = kept.split("\r\n").sort().join("\r\n");
  } else if (name.startsWith("static-304-zstd")) {
    omit(`etag: ${old ? "" : "W/"}${FILE_TAG}`);
    if (name.endsWith("-pass")) omit("cross-origin-opener-policy: same-origin");
  } else {
    omit("content-range: bytes 157-1180/3520");
  }
  // Only stale If-Match changes status (206 to 412).
  return name === "static-stale-range" ? kept : status + kept;
}

/** Compare the unaffected bytes after both side-specific response oracles have passed. */
export function verifyDeclaredDifference(name, base, head, markers) {
  try {
    assert.ok(!base.equals(head), "declared change was not observed");
    const prefill = prefillChanges[name];
    if (prefill) {
      const [field, before, after] = prefill;
      const normalize = (bytes, value, length = parts(bytes)[1].length) => {
        const [headers, body] = parts(bytes);
        return once(headers + "\r\n", `\r\ncontent-length: ${length}\r\n`, "\r\n") + "\r\n" +
          once(body.latin1Slice(), `name="${field}" value="${value}"`, `name="${field}" value="prefill"`);
      };
      if (normalize(base, before) === normalize(head, after)) return;
      // Normalizing keeps each side's framed length, less an import map it took out.
      const [a, b] = markers();
      const framed = (bytes, marks, value) => {
        const mapped = marks.hash ? `<script type="importmap">{"imports":{"corten":"${marks.asset}"}}</script>`.length : 0;
        return normalize(normalizedReleaseAnswer(name, bytes, marks, mapRemoved([a, b])), value, parts(bytes)[1].length - mapped);
      };
      assert.equal(framed(base, a, before), framed(head, b, after));
    } else if (name === "cookie-path") {
      const normalize = (bytes, value) => {
        const [head, body] = parts(bytes);
        const exact = Buffer.from(value).toString("latin1");
        return once(head + "\r\n", "\r\nset-cookie: " + exact + "\r\n", "\r\nset-cookie: path-change\r\n") +
          "\r\n" + body.latin1Slice();
      };
      assert.equal(normalize(base, RAW_COOKIE_PATH), normalize(head, cases[name].setCookie));
    } else if (wireChanges[name] === UNSTAGED_HSTS) {
      // Only the policy's line, added once; everything else, its place among the others too, is base's.
      assert.ok(!/^strict-transport-security:/im.test(parts(base)[0]), "base already sends the line");
      assert.equal(once(head.latin1Slice(), `\r\nstrict-transport-security: ${HSTS}\r\n`, "\r\n"), base.latin1Slice());
    } else if (name.startsWith("static-") && prior.has(name)) {
      const check = (left, right) => !left.equals(right) && staticRemainder(name, left, true) === staticRemainder(name, right, false);
      if (check(base, head)) return;
      const [a, b] = markers();
      const removed = mapRemoved([a, b]);
      assert.ok(check(normalizedReleaseAnswer(name, base, a, removed), normalizedReleaseAnswer(name, head, b, removed)));
    } else if (transport.has(name)) {
      const afterPost = cases[name].afterPost;
      const [oldStatus, newStatus] = name === "empty-leading-lines" ? ["200 OK", "400 Bad Request"]
        : [name === "post-long-method-byte" ? "400 Bad Request" : "431 Request Header Fields Too Large", "501 Not Implemented"];
      const unaffected = (bytes, old) => {
        const frames = new Answers().push(bytes);
        const [header, body] = parts(frames.at(-1));
        const [status, ...fields] = header.split("\r\n");
        assert.equal(status, `HTTP/1.1 ${old ? oldStatus : newStatus}`);
        let kept = "\r\n" + fields.join("\r\n") + "\r\n";
        if (name === "empty-leading-lines") {
          kept = once(kept, `\r\ncontent-length: ${body.length}\r\n`, "\r\n");
          if (old) {
            for (const field of [
              "content-type: text/plain; charset=utf-8",
              "content-security-policy: default-src 'none'; frame-ancestors 'none'",
              "x-content-type-options: nosniff",
              "referrer-policy: strict-origin-when-cross-origin",
              "x-frame-options: DENY",
              "cross-origin-opener-policy: same-origin",
              "cache-control: private, no-cache",
              "vary: accept-encoding",
            ]) kept = once(kept, `\r\n${field}\r\n`, "\r\n");
          }
        }
        return (afterPost ? frames[0].latin1Slice() : "") + kept;
      };
      assert.equal(unaffected(base, true), unaffected(head, false));
    } else {
      const unaffected = (bytes, old) => {
        const [header, body] = parts(bytes);
        const [status, ...fields] = header.split("\r\n");
        assert.equal(status, old ? "HTTP/1.1 404 Not Found" : targetStatus[name]);
        let kept = "\r\n" + fields.join("\r\n") + "\r\n";
        const options = name === "options-star";
        const changing = !old && options
          ? [`allow: ${cases[name].allow}`]
          : [`content-length: ${body.length}`, `content-type: ${old ? OLD_404.type : "text/plain; charset=utf-8"}`];
        if (old && options) changing.push("vary: accept-encoding");
        for (const field of changing) kept = once(kept, `\r\n${field}\r\n`, "\r\n");
        return kept;
      };
      assert.equal(unaffected(base, true), unaffected(head, false));
    }
  } catch (error) {
    if (error instanceof MarkerError) throw error;
    throw new Error(`${name}: response differs outside the declared wire change`);
  }
}

// Pages stopped carrying an inline import map, and `script-src` its hash: scripts import Corten's
// modules by URL. A release from before then is compared with a candidate after it as below.
export const IMPORT_MAP_REMOVED = {
  base: "pages carry an inline import map naming the runtime, allowed by its hash in script-src",
  candidate: "no import map and no hash in script-src; scripts import Corten's modules by URL",
  reason: "A strict script-src 'self' refuses an inline script; the map was the only one a page needed unless the app's policy lets scripts load from another host.",
  source: change(3364, "Serve scripts linked to Corten's modules by URL, with no import map"),
};

/**
 * Read the values that identify this build, not arbitrary values to ignore: the runtime's URL,
 * the shell key and, on a build whose pages still carry an import map, the map's hash.
 */
export function releaseMarkers(bytes) {
  const [head, body] = parts(bytes);
  const html = body.latin1Slice();
  const runtime = /<script type="module" src="(\/corten\/[0-9a-f]{12}\/corten\.js)"><\/script>/.exec(html);
  const shell = /^corten-shell: ([0-9a-f]{16})$/im.exec(head);
  assert.ok(runtime && shell, "page lacks its build markers");
  const map = `{"imports":{"corten":"${runtime[1]}"}}`;
  const mapped = html.includes(`<script type="importmap">${map}</script>`);
  assert.ok(mapped || !html.includes('<script type="importmap">'), "page has an import map other than the runtime's");
  const markers = { asset: runtime[1], shell: shell[1], hash: mapped ? createHash("sha256").update(map).digest("base64") : null };
  normalizedReleaseAnswer("page", bytes, markers);
  return markers;
}

/** A refusal of the pages' build markers themselves, which a comparison does not turn into its own. */
export class MarkerError extends Error {}

/** Whether a pair's markers are the map's removal: the release's pages have one, the candidate's not. */
export const mapRemoved = ([base, head]) => base.hash !== null && head.hash === null;

/**
 * Normalize only the verified build markers: the shell meta, the name of whom a layout's reads
 * found, the runtime's URL and, on a build with an import map, the map and its hash, which are taken out, so a release with the map and a
 * candidate without it compare equal when nothing else differs ([`IMPORT_MAP_REMOVED`]).
 */
export function normalizedReleaseAnswer(name, bytes, { asset, shell: pageShell, hash }, removed = false) {
  if (!POLICY.has(name)) return bytes;
  let [head, body] = parts(bytes);
  const fields = head.match(/^content-security-policy: [^\r\n]*$/gim);
  assert.ok(fields?.length === 1, "expected one Content-Security-Policy");
  const policy = fields[0];
  head = head.replace(/^content-security-policy: [^\r\n]*$/im, () =>
    once(policy, hash ? `script-src 'self' 'sha256-${hash}';` : "script-src 'self';", "script-src 'self';"));
  if (DOCUMENTS.has(name)) {
    const headers = head.match(/^corten-shell: [^\r\n]*$/gim);
    const own = OWN_KEY.has(name);
    const shell = own ? /^corten-shell: ([0-9a-f]{16})$/.exec(headers?.[0] ?? "")?.[1] : pageShell;
    assert.ok(headers?.length === 1 && headers[0] === `corten-shell: ${shell}`, "document shell differs from page");
    assert.ok(!own || shell !== pageShell, "a document with a key of its own has page's");
    head = head.replace(/^corten-shell: [^\r\n]*$/im, "corten-shell: build");
    // A revalidated page sends its shell key and no document.
    if (cases[name].status === 304) return Buffer.from(head + "\r\n\r\n", "latin1");
    const coded = cases[name].encoding === "zstd";
    if (coded) {
      // Two builds' keys compress to lengths a few bytes apart, so the length kept is what the
      // build sent beyond this Node's own zstd of the same document, with the frame's descriptor
      // (its fifth byte, which says which fields and checksum the frame has). A build that sends
      // more bytes for the document, or frames it otherwise, still differs. A Node whose zstd is
      // not Corten's gives both sides an offset, and may refuse a pair whose offsets are not equal.
      // Across the map's removal the document itself changes: then the decompressed body is compared
      // byte for byte and the case's oracle has proved the framing, so only that pair leaves both out.
      const sent = body.length;
      const frame = body[4];
      body = zstdDecompressSync(body, { maxOutputLength: 64 * 1024 });
      const over = removed ? "" : ` ${sent - zstdCompressSync(body, ZSTD).length} ${frame}`;
      head = once(head + "\r\n", `\r\ncontent-length: ${sent}\r\n`, `\r\ncontent-length: coded${over}\r\n`).slice(0, -2);
    }
    let html = body.latin1Slice();
    html = once(html, `<meta name="corten-shell" content="${shell}">`, '<meta name="corten-shell" content="build">');
    // Both this name and the shell key have the build's own key mixed in by XOR (`callers_key` in
    // `crates/corten/src/page.rs`), so what the two differ by is the page's and the visitor's alone.
    html = html.replace(/(?<=<meta name="corten-callers" content=")[0-9a-f]{16}(?=">)/, (callers) =>
      (BigInt(`0x${callers}`) ^ BigInt(`0x${shell}`)).toString(16).padStart(16, "0"));
    if (hash) {
      const tag = `<script type="importmap">{"imports":{"corten":"${asset}"}}</script>`;
      html = once(html, tag, "");
      if (!coded) head = once(head + "\r\n", `\r\ncontent-length: ${body.length}\r\n`, `\r\ncontent-length: ${body.length - tag.length}\r\n`).slice(0, -2);
    }
    html = once(html, `<script type="module" src="${asset}"></script>`, '<script type="module" src="runtime"></script>');
    body = Buffer.from(html, "latin1");
  }
  return Buffer.concat([Buffer.from(head + "\r\n\r\n", "latin1"), body]);
}
