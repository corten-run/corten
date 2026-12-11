// Checks conformance.mjs's cells, what each column counts as doing its thing, the form reader,
// and that a stored round's rows are what its probes score now, without Docker.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { once } from "node:events";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { test } from "node:test";
import { capBelow, capHeld, errorOf, features, featuresOf, format, formBody, formOf, logLinesOf, parseAnswer, rowOf, scriptPolicyOf, securityOf, statusOf } from "./conformance.mjs";

const answer = (/** @type {number} */ status, /** @type {Record<string, string>} */ headers = {}, body = "x", ms = 5) => ({ status, headers, bodyLength: body.length, ms });
const secure = { "content-security-policy": "default-src 'none'; frame-ancestors 'none'", "x-content-type-options": "nosniff", "referrer-policy": "no-referrer", "cross-origin-opener-policy": "same-origin" };
const column = (/** @type {string} */ key) => {
  const f = features.find((f) => f.key === key);
  assert.ok(f, key);
  return f;
};
const meets = (/** @type {string} */ key, /** @type {Record<string, any>} */ o) => column(key).meets(column(key).cell(o));

test("security headers are all, none, or the ones missing; frame-ancestors counts for framing", () => {
  assert.equal(securityOf(answer(200, secure)), "all");
  assert.equal(securityOf(answer(200)), "none");
  assert.equal(securityOf(answer(200, { "x-content-type-options": "nosniff", "x-frame-options": "DENY" })), "missing csp, referrer, opener");
  assert.equal(securityOf(null), "no answer");
});

test("JSON security does not require a referrer header, but page security does", () => {
  const { "referrer-policy": _, ...withoutReferrer } = secure;
  const probe = answer(200, withoutReferrer);
  assert.ok(meets("jsonHeaders", { json: probe }));
  assert.equal(column("pageHeaders").cell({ page: probe }), "missing referrer");
  assert.equal(column("jsonHeaders").cell({ json: answer(200) }), "none");
  assert.equal(column("jsonHeaders").cell({ json: answer(200, { "x-content-type-options": "nosniff" }) }), "missing csp, frame, opener");
});

test("a CSP is strict unless it lets inline scripts run without a nonce or hash", () => {
  assert.equal(scriptPolicyOf(answer(200)), "no CSP");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'self'" })), "strict");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'self' 'unsafe-inline'" })), "inline allowed");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'unsafe-inline' 'nonce-abc'" })), "strict");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "img-src 'self'" })), "scripts unrestricted");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src *" })), "any host or scheme");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'self' data:" })), "any host or scheme");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "default-src https: 'unsafe-eval'" })), "any host or scheme");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'self' 'unsafe-eval'" })), "eval allowed");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src https://*.cdn.example" })), "any host or scheme");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "Script-Src 'self' 'unsafe-inline'" })), "inline allowed");
  assert.equal(scriptPolicyOf(answer(200, { "content-security-policy": "script-src 'self' https://cdn.example 'nonce-abc'" })), "strict");
});

test("an error is its status and format, and a failure says how it failed", () => {
  assert.equal(errorOf(answer(404, { "content-type": "application/problem+json" })), "404 problem+json");
  assert.equal(errorOf(answer(404, { "content-type": "text/html; charset=utf-8" })), "404 html");
  assert.equal(errorOf(answer(404, { "content-type": "text/html" }, "")), "404 empty");
  assert.equal(statusOf({ timedOut: true, ms: 45_000 }), "held 45 s");
  assert.equal(statusOf({ error: "ECONNRESET", ms: 3 }), "error ECONNRESET");
  assert.equal(statusOf({ error: "ECONNREFUSED", ms: 3 }), "error ECONNREFUSED");
  assert.equal(statusOf({ didNotStart: true, error: "no answer in 120 s", ms: 0 }), "did not start");
});

test("a missing item's JSON counts by its format alone, problem+json or json", () => {
  assert.ok(meets("json404", { json404: answer(404, { "content-type": "application/problem+json" }) }));
  assert.ok(meets("json404", { json404: answer(404, { "content-type": "application/json" }) }));
  assert.ok(!meets("json404", { json404: answer(404, { "content-type": "text/plain" }) }));
  assert.equal(column("json404").cell({ json404: answer(404, { "content-type": "application/json" }) }), "404 json");
});

test("caching counts when shared caches may not keep the answer: private or no-store, not public", () => {
  for (const c of ["private, no-cache", "no-cache, no-store", "max-age=0, private, must-revalidate", "private", "no-store"]) assert.ok(meets("pageCache", { page: answer(200, { "cache-control": c }) }), c);
  for (const c of ["public, no-cache", "no-cache", "max-age=60", "public, private"]) assert.ok(!meets("pageCache", { page: answer(200, { "cache-control": c }) }), c);
  assert.ok(!meets("jsonCache", { json: answer(200) }));
});

test("a deadline is any 5xx within 35 seconds, not an answer held until the probe gives up", () => {
  assert.equal(column("deadline").cell({ slow: answer(503, {}, "x", 10_100) }), "503 in 10.1 s");
  assert.ok(meets("deadline", { slow: answer(503, {}, "x", 10_100) }));
  assert.ok(meets("deadline", { slow: answer(504, {}, "x", 29_900) }));
  assert.ok(meets("deadline", { slow: answer(500, {}, "x", 30_500) }));
  assert.ok(!meets("deadline", { slow: answer(503, {}, "x", 36_000) }));
  assert.ok(!meets("deadline", { slow: answer(200, {}, "x", 1_000) }));
  assert.ok(!meets("deadline", { slow: { timedOut: true, ms: 45_000 } }));
  assert.equal(column("deadline").cell({ slow: { didNotStart: true, ms: 0 } }), "did not start");
});

test("readiness counts when its endpoint says not ready within 35 seconds while the item API hangs", () => {
  assert.equal(column("readyDown").cell({ readyPath: null }), "no readiness endpoint");
  assert.ok(!meets("readyDown", { readyPath: null }));
  assert.equal(column("readyDown").cell({ readyPath: "/readyz", readyDown: answer(503, {}, "x", 2_000) }), "/readyz 503 in 2.0 s");
  assert.ok(meets("readyDown", { readyPath: "/readyz", readyDown: answer(503, {}, "x", 2_000) }));
  assert.ok(!meets("readyDown", { readyPath: "/readyz", readyDown: answer(200, {}, "x", 2_000) }));
  assert.ok(!meets("readyDown", { readyPath: "/readyz", readyDown: { timedOut: true, ms: 45_000 } }));
});

test("liveness counts on any of the conventional paths that answers 200", () => {
  assert.ok(meets("live", { live: { ...answer(200), path: "/up" } }));
  assert.equal(column("live").cell({ live: null }), "none");
  assert.ok(!meets("live", { live: null }));
});

test("the form columns count any 4xx or 5xx as refused once the app took its own post, and a scripted form is not counted", () => {
  for (const key of ["crossSite", "bigBody"]) {
    for (const ownPost of [answer(303), answer(200)]) {
      assert.ok(meets(key, { ownPost, [key]: answer(403) }));
      assert.ok(meets(key, { ownPost, [key]: answer(413) }));
      assert.ok(meets(key, { ownPost, [key]: answer(500) }));
      assert.ok(!meets(key, { ownPost, [key]: answer(303) }));
      assert.equal(meets(key, { ownPost, [key]: { error: "ECONNRESET", ms: 3 } }), key === "bigBody");
      assert.equal(meets(key, { ownPost, [key]: { error: "EPIPE", ms: 3 } }), key === "bigBody");
      assert.ok(!meets(key, { ownPost, [key]: { error: "closed without an answer", ms: 3 } }));
      assert.ok(!meets(key, { ownPost, [key]: answer(200) }));
      assert.ok(!meets(key, { ownPost, [key]: { timedOut: true, ms: 30_000 } }));
    }
    // The page's own post refused (SvelteKit's origin check on the wrong Origin): a refusal says nothing.
    const row = rowOf({ pages: true, ownPost: answer(403), [key]: answer(403) });
    assert.equal(row[key], "n/a: its own post answered 403");
    assert.ok(!row.unmet.includes(key));
  }
  // Leptos's refusal of a form without its script: a redirect back with the error in serverfnerror.
  const fnError = { status: 302, headers: { serverfnerror: "/api/create_alert1" }, bodyLength: 37, ms: 4 };
  assert.equal(column("bigBody").cell({ ownPost: answer(302), bigBody: fnError, afterBig: answer(200) }), "302 serverfnerror");
  assert.ok(meets("bigBody", { ownPost: answer(302), bigBody: fnError, afterBig: answer(200) }));
  assert.ok(meets("crossSite", { ownPost: answer(302), crossSite: fnError }));
  assert.equal(column("crossSite").cell({ ownPost: fnError, crossSite: fnError }), "n/a: its own post answered 302 serverfnerror");
  // A reset on the 3 MiB post counts only while the app still serves the page after it.
  assert.ok(meets("bigBody", { ownPost: answer(200), bigBody: { error: "EPIPE", ms: 3 }, afterBig: answer(200) }));
  assert.equal(column("bigBody").cell({ ownPost: answer(200), bigBody: { error: "EPIPE", ms: 3 }, afterBig: { error: "ECONNREFUSED", ms: 1 } }), "error EPIPE, then the page error ECONNREFUSED");
  assert.ok(!meets("bigBody", { ownPost: answer(200), bigBody: answer(413), afterBig: { timedOut: true, ms: 10_000 } }));
  assert.ok(meets("bigBody", { ownPost: answer(200), bigBody: answer(413), afterBig: answer(200) }));
  assert.deepEqual(formOf('<form method="post" wire:submit.prevent="save"></form>', "/x"), { script: "wire:submit" });
  const row = rowOf({ pages: true, form: "n/a: phx-submit (sent by its script)" });
  assert.equal(row.crossSite, "n/a: phx-submit (sent by its script)");
  assert.ok(!row.unmet.includes("crossSite") && !row.unmet.includes("bigBody"));
});

test("an unknown Host counts when refused with a 4xx; HEAD counts as a 200 without a body", () => {
  assert.ok(meets("host", { badHost: answer(421) }));
  assert.ok(meets("host", { badHost: answer(400) }));
  assert.ok(!meets("host", { badHost: answer(200) }));
  assert.ok(meets("head", { head: answer(200, {}, "") }));
  assert.ok(!meets("head", { head: answer(405, {}, "") }));
});

test("an app without pages is not counted on the page columns", () => {
  const row = rowOf({ pages: false, json: answer(200, { ...secure, "cache-control": "private, no-cache" }) });
  for (const f of features.filter((f) => f.pages)) assert.equal(row[f.key], "n/a");
  assert.ok(!row.unmet.includes("pageHeaders"));
  assert.ok(!row.unmet.includes("jsonHeaders"));
  assert.ok(row.unmet.includes("live"));
});

test("compression counts br or gzip when br and gzip are asked, and gzip when only gzip is", () => {
  assert.ok(meets("jsonCompression", { jsonBr: answer(200, { "content-encoding": "br" }), jsonGzip: answer(200, { "content-encoding": "gzip" }) }));
  assert.ok(meets("jsonCompression", { jsonBr: answer(200, { "content-encoding": "gzip" }), jsonGzip: answer(200, { "content-encoding": "gzip" }) }));
  assert.ok(!meets("jsonCompression", { jsonBr: answer(200, { "content-encoding": "br" }), jsonGzip: answer(200) }));
  assert.ok(!meets("jsonCompression", { jsonBr: answer(200), jsonGzip: answer(200) }));
});

test("the form is the page's first that posts: where it posts, its encoding, hidden fields as given, others filled", () => {
  const html = `<form method="get" action="/search"><input name="q"></form>
    <form method="POST" action="?_action=alert" enctype="multipart/form-data"><input type="hidden" name="$ACTION_1:0" value="{&quot;id&quot;:1}">
    <input name="title" required><input type="email" name="email"><input type="number" name="target_price"><textarea name="note"></textarea><button type="submit">Go</button></form>`;
  const form = formOf(html, "/items/item_5");
  assert.ok(form && !("script" in form));
  assert.equal(form.path, "/items/item_5?_action=alert");
  assert.equal(form.multipart, true);
  assert.deepEqual(form.fields, [
    { name: "$ACTION_1:0", value: '{"id":1}', hidden: true },
    { name: "title", value: "a", hidden: false },
    { name: "email", value: "a@example.com", hidden: false },
    { name: "target_price", value: "1", hidden: false },
    { name: "note", value: "a", hidden: false },
  ]);
  const big = formBody(form, "BIG");
  assert.match(big.type, /^multipart\/form-data; boundary=/);
  assert.match(big.body, /name="title"\r\n\r\nBIG\r\n/);
  assert.match(big.body, /name="\$ACTION_1:0"\r\n\r\n\{"id":1\}\r\n/);
  assert.equal(formOf('<form method="post" action="/items/item_5"><input name="title"></form>', "/items/item_5")?.path, "/items/item_5");
  assert.equal(formBody(/** @type {any} */ (formOf('<form method=post><input type=hidden name=csrf value=t><input name=title></form>', "/items/item_5"))).body, "csrf=t&title=a");
  assert.deepEqual(formOf('<form method="post" wire:submit="save"><input name="title"></form>', "/x"), { script: "wire:submit" });
  assert.deepEqual(formOf('<form method="post" phx-submit="alert"></form>', "/x"), { script: "phx-submit" });
  // As a browser sends it: unchecked boxes and disabled fields left out, a select's chosen option, the typed field first.
  const choices = formOf('<form method="post"><input type="checkbox" name="off"><input type="checkbox" name="on" checked><input name="gone" disabled><select name="cond"><option value="nm">Near mint</option><option value="lp" selected>Light</option></select><input name="title"></form>', "/x");
  assert.ok(choices && !("script" in choices));
  assert.equal(formBody(choices).body, "on=on&cond=lp&title=a");
  assert.equal(formBody(choices, "BIG").body, "on=on&cond=lp&title=BIG");
  assert.equal(formOf('<form action="/search"><input name="q"></form>', "/x"), null);
});

test("an answer read from raw bytes gives its status, headers and the length after them", () => {
  const raw = Buffer.from("HTTP/1.1 413 Payload Too Large\r\nContent-Type: text/plain\r\nSet-Cookie: a=1\r\nset-cookie: b=2\r\n\r\ntoo big");
  assert.deepEqual(parseAnswer(raw), { status: 413, headers: { "content-type": "text/plain", "set-cookie": ["a=1", "b=2"] }, bodyLength: 7 });
  assert.equal(parseAnswer(Buffer.from("HTTP/1.1 200 OK\r\nX-A: 1"))?.bodyLength, 0);
  assert.equal(parseAnswer(Buffer.from("")), null);
  assert.equal(parseAnswer(Buffer.from("garbage\r\n\r\n")), null);
});

test("complete form POSTs can succeed or be refused, followed by successful GET and HEAD", async (t) => {
  const seen = [];
  const record = '{"id":"item_5"}';
  const server = createServer(async (req, res) => {
    let body = "";
    for await (const chunk of req.setEncoding("utf8")) body += chunk;
    seen.push([req.method, req.url, body, req.headers.connection]);
    const post = req.method === "POST";
    const refused = post && req.headers.origin !== "http://localhost";
    const response = post ? (refused ? "refused" : "saved") : record;
    res.writeHead(refused ? 403 : 200, {
      "Content-Type": post ? "text/plain" : "application/json",
      "Content-Length": Buffer.byteLength(response),
    });
    res.end(req.method === "HEAD" ? undefined : response);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => {
    server.close(resolve);
    server.closeAllConnections();
  }));
  const { port } = /** @type {import("node:net").AddressInfo} */ (server.address());
  const probe = (/** @type {Record<string, any>} */ request) => new Promise((resolve, reject) => {
    const child = execFile(process.execPath, [join(import.meta.dirname, "conform-probe.mjs")],
      { timeout: 5000, maxBuffer: 16 * 1024 }, (error, stdout) => {
        if (error) return reject(error);
        try { resolve(JSON.parse(stdout)); } catch (error) { reject(error); }
      });
    child.stdin.on("error", reject);
    child.stdin.end(JSON.stringify({ host: "127.0.0.1", port, timeoutMs: 2000, ...request }));
  });

  const submit = (/** @type {string} */ origin) => probe({
    method: "POST", path: "/form", headers: { host: "localhost", origin, "content-type": "application/x-www-form-urlencoded" },
    body: "email=a%40example.com&target_price=1",
  });
  const read = (/** @type {string} */ method) => probe({
    method, path: "/api/items/item_5", headers: { host: "localhost" }, keepBody: true,
  });
  const ownPost = await submit("http://localhost");
  const crossSite = await submit("https://other.invalid");
  const json = await read("GET");
  const head = await read("HEAD");
  assert.deepEqual([ownPost.status, crossSite.status, json.status, head.status], [200, 403, 200, 200]);
  assert.deepEqual([ownPost.bodyLength, crossSite.bodyLength, json.bodyLength, head.bodyLength], [5, 7, Buffer.byteLength(record), 0]);
  assert.equal(Buffer.from(json.body, "base64").toString("utf8"), record);
  assert.deepEqual(seen, [
    ["POST", "/form", "email=a%40example.com&target_price=1", "close"],
    ["POST", "/form", "email=a%40example.com&target_price=1", "close"],
    ["GET", "/api/items/item_5", "", "close"],
    ["HEAD", "/api/items/item_5", "", "close"],
  ]);
  const row = rowOf({ pages: true, tier: "matched", ownPost, crossSite, json, head });
  assert.deepEqual([row.crossSite, row.head], ["403", "200"]);
  for (const key of ["unfinishedHead", "connectionCap"]) assert.equal(row[key], "n/a: not probed");
});

// A round of the current format is scored as stored; an older one keeps each cell it had, and its
// unmet columns, plus the 64 KiB header where it was not refused (counted from format 2).
test("every stored round's rows are what its probes score now", () => {
  const results = join(import.meta.dirname, "results");
  for (const round of readdirSync(results)) {
    const file = join(results, round, "conformance.json");
    if (!existsSync(file)) continue;
    const stored = JSON.parse(readFileSync(file, "utf8"));
    for (const [app, r] of Object.entries(stored.results)) {
      if (!r.probes) continue;
      const row = rowOf(r.probes);
      if (stored.format === format) assert.deepEqual(row, r.row, `${round} ${app}`);
      else {
        for (const [key, cell] of Object.entries(r.row)) if (key !== "unmet") assert.equal(row[key], cell, `${round} ${app} ${key}`);
        const bigHead = features.find((f) => f.key === "bigHead");
        const unmet = [...r.row.unmet, ...(bigHead && !bigHead.meets(row.bigHead) ? ["bigHead"] : [])];
        assert.deepEqual([...row.unmet].sort(), unmet.sort(), `${round} ${app} unmet`);
      }
    }
  }
});

test("a failed read, the header limit and the log lines are scored from format 2's probes", () => {
  const ok = { status: 200, headers: {}, ms: 5 };
  const row = rowOf({ pages: true, page500: { status: 502, headers: { "content-type": "text/html; charset=utf-8" }, bodyLength: 900, ms: 4 }, json500: { status: 500, headers: { "content-type": "application/problem+json" }, bodyLength: 80, ms: 3 }, bigHead: { status: 431, headers: {}, ms: 2 }, logLines: logLinesOf(10, 30, 20), json: ok, page: ok });
  assert.equal(row.page500, "502 html");
  assert.equal(row.json500, "500 problem+json");
  assert.equal(row.bigHead, "431");
  assert.equal(row.logLines, "1");
  for (const key of ["page500", "json500", "bigHead", "logLines"]) assert.ok(!row.unmet.includes(key), key);
  const bare = rowOf({ pages: true, page500: { status: 500, headers: {}, bodyLength: 0, ms: 4 }, json500: { status: 500, headers: { "content-type": "text/plain" }, bodyLength: 5, ms: 3 }, bigHead: { status: 200, headers: {}, ms: 2 } });
  assert.deepEqual([bare.page500, bare.json500, bare.bigHead, bare.logLines], ["500 empty", "500 text/plain", "200", "n/a: not probed"]);
  for (const key of ["page500", "json500", "bigHead"]) assert.ok(bare.unmet.includes(key), key);
  assert.equal(rowOf({ pages: true, bigHead: { error: "ECONNRESET", ms: 2 } }).unmet.includes("bigHead"), false);
  assert.equal(logLinesOf(null, 4, 20), "unreadable");
});

test("archived matched-tier columns do not appear in a defaults row", () => {
  const matchedOnly = ["unfinishedHead", "connectionCap"];
  assert.deepEqual(featuresOf("defaults").filter((f) => matchedOnly.includes(f.key)), []);
  assert.deepEqual(featuresOf("matched").filter((f) => matchedOnly.includes(f.key)).map((f) => f.key), matchedOnly);
  assert.equal(featuresOf("matched").length, features.length);
  const row = rowOf({ pages: false });
  for (const key of matchedOnly) assert.ok(!(key in row), key);
});

test("archived connection-pressure rows distinguish a pass, failure and absent evidence", () => {
  const row = (/** @type {Record<string, any>} */ o) => rowOf({ pages: false, tier: "matched", ...o });
  const capped = { below: capBelow, belowHeld: 200, held: capHeld, whileHeld: null, afterRelease: 200, releaseMs: 40, afterwards: 200 };
  const closed = row({ unfinishedHead: { closedMs: 30_120 }, cap: capped });
  assert.equal(closed.unfinishedHead, "closed in 30.1 s");
  assert.equal(closed.connectionCap, "capped, then 200");
  for (const key of ["unfinishedHead", "connectionCap"]) assert.ok(!closed.unmet.includes(key), key);
  const open = row({ unfinishedHead: { timedOutMs: 45_010 }, cap: { ...capped, whileHeld: 200, afterRelease: null } });
  assert.equal(open.unfinishedHead, "held 45 s");
  assert.equal(open.connectionCap, `served with ${capHeld} held (200)`);
  for (const key of ["unfinishedHead", "connectionCap"]) assert.ok(open.unmet.includes(key), key);
  // Refused past the cap (closed, or never accepted) or still waiting when the probe gave up all count as capped.
  for (const afterRelease of ["closed", "refused", null]) {
    const c = row({ cap: { ...capped, afterRelease } }).connectionCap;
    assert.equal(c, "capped, then " + (afterRelease ?? "held"));
  }
  // Not answered below the cap (workers tied up, or a far lower cap), or not serving after: not the cap.
  const low = row({ cap: { ...capped, belowHeld: null } });
  assert.equal(low.connectionCap, `not served with ${capBelow} held`);
  assert.ok(low.unmet.includes("connectionCap"));
  const crashed = row({ cap: { ...capped, afterRelease: "closed", afterwards: null } });
  assert.equal(crashed.connectionCap, `stopped serving after ${capHeld} held`);
  assert.ok(crashed.unmet.includes("connectionCap"));
  // Fewer than 1,050 connected but at least 950 (the rest in a full accept queue) is a cap too.
  const queued = row({ cap: { ...capped, held: 1000, afterRelease: "refused" } });
  assert.equal(queued.connectionCap, "capped at 1000 connected, then refused");
  assert.ok(!queued.unmet.includes("connectionCap"));
  // Too few held to see a cap, a failed probe, or no probe at all: not counted, or an error.
  const unseen = row({ cap: { ...capped, held: 900 } });
  assert.equal(unseen.connectionCap, `n/a: held only ${capBelow} and 900 connections`);
  assert.ok(!unseen.unmet.includes("connectionCap"));
  assert.equal(row({ unfinishedHead: { error: "could not connect" } }).unfinishedHead, "error could not connect");
  assert.ok(row({ unfinishedHead: { error: "could not connect" } }).unmet.includes("unfinishedHead"));
  const missing = row({});
  assert.deepEqual([missing.unfinishedHead, missing.connectionCap], ["n/a: not probed", "n/a: not probed"]);
});
