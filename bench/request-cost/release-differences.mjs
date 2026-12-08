import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { zstdDecompressSync } from "node:zlib";
import { cases, prefill, recorded } from "./requests.mjs";

// Only the response observed on this exact published commit, never a fallback on a mismatch.
const V031 = "907da923b9088fde5f433be20d61613e41d91777";
const wireChanges = {
  "prefill-f32": "f87898e654d979a219a98a7892468c02b29a5826",
  "prefill-f64": "36ff37162a58ec612c5213527c94d47ec57ad6ac",
  "options-star": "72b3003c35ac7788829633fc53b16482d49d26ab",
  "connect-tunnel": "72b3003c35ac7788829633fc53b16482d49d26ab",
  "connect-portless": "72b3003c35ac7788829633fc53b16482d49d26ab",
};
const OLD_404 = { status: 404, type: "application/problem+json", body: '{"title":"Not Found","status":404}' };
const change = (number, title) => ({ title, url: `https://github.com/corten-run/corten/pull/${number}` });
const targets = change(2635, "Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines");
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

export function differences(identity) {
  return new Map(identity.historical.base.filter((name) => !identity.historical.head.includes(name))
    .map((name) => [name, prior.get(name)]));
}

export function historicalExpected(name) {
  const row = cases[name];
  const turnover = name === "connect-tunnel" || name === "connect-portless" ? "close" : undefined;
  assert.ok(prior.has(name) && row && !row.own && row.turnover === turnover && !row.afterPost && !row.before && !row.split &&
    !row.hosts && !row.accessLog, `${name}: unexpected request shape for this release oracle`);
  return { ...row, ...prior.get(name).expected };
}

export function releaseAnswer(identity, side, name, bytes) {
  return recorded(name, bytes, identity.historical[side].includes(name) ? historicalExpected(name) : cases[name]);
}

const DOCUMENTS = new Set(["page", "page-public", "page-browser", "page-browser-own", "prefill-f32-exact", ...Object.keys(prefillChanges)]);
const POLICY = new Set(["text", "text-browser", "media", "media-stream", "json", "rebuilt-json", "screen-json",
  "close", "close-own", "switch", "switch-own", ...DOCUMENTS]);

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
      const [a, b] = markers();
      assert.equal(normalize(normalizedReleaseAnswer(name, base, a), before, parts(base)[1].length),
        normalize(normalizedReleaseAnswer(name, head, b), after, parts(head)[1].length));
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
  } catch {
    throw new Error(`${name}: response differs outside the declared wire change`);
  }
}

/** Read the three values that identify this build, not arbitrary values to ignore. */
export function releaseMarkers(bytes) {
  const [head, body] = parts(bytes);
  const html = body.latin1Slice();
  const map = /<script type="importmap">(\{"imports":\{"corten":"(\/corten\/[0-9a-f]{12}\/corten\.js)"\}\})<\/script>/.exec(html);
  const shell = /^corten-shell: ([0-9a-f]{16})$/im.exec(head);
  assert.ok(map && shell, "page lacks its build markers");
  const markers = { asset: map[2], shell: shell[1], hash: createHash("sha256").update(map[1]).digest("base64") };
  normalizedReleaseAnswer("page", bytes, markers);
  return markers;
}

/** Normalize only the verified import-map hash, and the exact shell meta and two runtime URLs. */
export function normalizedReleaseAnswer(name, bytes, { asset, shell, hash }) {
  if (!POLICY.has(name)) return bytes;
  let [head, body] = parts(bytes);
  const fields = head.match(/^content-security-policy: [^\r\n]*$/gim);
  assert.ok(fields?.length === 1, "expected one Content-Security-Policy");
  const policy = fields[0];
  head = head.replace(/^content-security-policy: [^\r\n]*$/im, () =>
    once(policy, `script-src 'self' 'sha256-${hash}';`, "script-src 'self' 'import-map-hash';"));
  if (DOCUMENTS.has(name)) {
    const headers = head.match(/^corten-shell: [^\r\n]*$/gim);
    assert.ok(headers?.length === 1 && headers[0] === `corten-shell: ${shell}`, "document shell differs from page");
    head = head.replace(/^corten-shell: [^\r\n]*$/im, "corten-shell: build");
    // The retained header still proves the original encoded length, not the expanded body's.
    if (cases[name].encoding === "zstd") body = zstdDecompressSync(body, { maxOutputLength: 64 * 1024 });
    let html = body.latin1Slice();
    html = once(html, `<meta name="corten-shell" content="${shell}">`, '<meta name="corten-shell" content="build">');
    html = once(html, `<script type="importmap">{"imports":{"corten":"${asset}"}}</script>`, '<script type="importmap">{"imports":{"corten":"runtime"}}</script>');
    html = once(html, `<script type="module" src="${asset}"></script>`, '<script type="module" src="runtime"></script>');
    body = Buffer.from(html, "latin1");
  }
  return Buffer.concat([Buffer.from(head + "\r\n\r\n", "latin1"), body]);
}
