// node --test bench/request-cost/requests.test.mjs
import assert from "node:assert/strict";
import { copyFileSync, mkdtempSync, readFileSync, rmdirSync, unlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { pathToFileURL } from "node:url";
import zlib from "node:zlib";
import { Answers, CONTINUE, FILE_TAG, HSTS, OWN, cases, countCases, masked, named, recorded, screenDocument, unexpected, unexpectedScreenDocument, VALUE_DOCUMENT, VALUE_RECORDS, VALUE_WIRE } from "./requests.mjs";
import { answer as standIn } from "./test-answer.mjs";

test("saved static file replies bind the full tag, selected range, bytes and bodyless status", async () => {
  const { answer: fixture } = await import("./test-answer.mjs");
  for (const name of Object.keys(cases).filter((key) => key.startsWith("static-"))) {
    const bytes = fixture(name);
    const saved = recorded(name, bytes);
    assert.equal(saved.why, null, name);
    assert.equal(recorded(name, saved.bytes).why, null, name);
    const wire = bytes.toString("latin1");
    const changed = name === "static-match-unsatisfiable" ? wire.replace("*/3520", "*/3521") : wire.replace(FILE_TAG, '"-"');
    assert.ok(recorded(name, Buffer.from(changed, "latin1")).why, name);
    const addField = (field) => Buffer.from(wire.replace("\r\ndate:", () => `\r\n${field}\r\ndate:`), "latin1");
    assert.match(recorded(name, addField("Accept-Ranges: bytes")).why, /unexpected Accept-Ranges/, name);
    if (wire.startsWith("HTTP/1.1 206")) {
      const end = wire.indexOf("\r\n\r\n") + 4;
      const shifted = String(cases["static-get"].body).slice(68, 1092);
      assert.equal(shifted.length, wire.length - end);
      assert.match(recorded(name, Buffer.from(wire.slice(0, end) + shifted, "latin1")).why, /not the body/, name);
      assert.match(recorded(name, Buffer.from(wire.replace("157-1180", "158-1181"), "latin1")).why, /wrong Content-Range/, name);
    }
    if (wire.startsWith("HTTP/1.1 304")) {
      assert.ok(recorded(name, Buffer.concat([bytes, Buffer.from("x")])).why);
      assert.ok(unexpected(name, Buffer.from(wire.replace("vary:", "content-length: 0\r\nvary:"))));
      assert.match(recorded(name, addField("Connection: keep-alive, CLOSE")).why, /unexpected Connection: close/, name);
      assert.match(recorded(name, addField("X-Probe: a\x00b")).why, /invalid response header byte/, name);
    }
  }
});

test("a static 304 requires one IMF-fixdate before masking and accepts the saved mask", async () => {
  const { answer: fixture } = await import("./test-answer.mjs");
  const name = "static-304-identity";
  const wire = fixture(name).latin1Slice();
  const withDate = (field) => Buffer.from(wire.replace("date: -\r\n", field), "latin1");
  const live = withDate("Date:Sun, 06 Nov 1994 08:49:37 GMT\r\n");
  assert.equal(unexpected(name, live), null);
  const saved = recorded(name, live, undefined, { live: true });
  assert.equal(saved.why, null);
  assert.match(saved.bytes.latin1Slice(), /\r\nDate: -\r\n/);
  assert.equal(recorded(name, saved.bytes).why, null);
  for (const date of ["", "date: \r\n", "date: -\r\ndate: -\r\n", "date: not-an-http-date\r\n",
    "date: Sunday, 06-Nov-94 08:49:37 GMT\r\n", "date: Sun, 31 Nov 1994 08:49:37 GMT\r\n"]) {
    assert.match(unexpected(name, withDate(date)), /Date/);
    assert.match(recorded(name, withDate(date)).why, /Date/);
  }
  assert.match(unexpected(name, fixture(name)), /Date/);
  assert.match(recorded(name, fixture(name), undefined, { live: true }).why, /Date/);
});

test("a static 206 retains Vary before masking", async () => {
  const { answer: fixture } = await import("./test-answer.mjs");
  const missingVary = Buffer.from(fixture("static-range").latin1Slice().replace("vary: accept-encoding\r\n", ""), "latin1");
  assert.match(recorded("static-range", missingVary).why, /Vary/);
});

test("the static range occurs at exactly one offset in the fixture", () => {
  const file = String(cases["static-get"].body);
  const slice = String(cases["static-range"].body);
  assert.equal(file.indexOf(slice), 157);
  assert.equal(file.lastIndexOf(slice), 157);
});

test("response fields require one exact encoded cookie path or raw UTF-8 redirect target", () => {
  for (const [name, status, field, value, body] of [
    ["cookie-path", "200 OK", "Set-Cookie", "a=1; Path=/caf%C3%A9; SameSite=Lax; HttpOnly; Secure", "1"],
    ["redirect-target", "301 Moved Permanently", "Location", "/caf\u00e9?city=Z\u00fcrich", ""],
  ]) {
    const start = `HTTP/1.1 ${status}\r\nContent-Length: ${body.length}\r\n`;
    const line = `${field}: ${value}\r\n`;
    const response = (/** @type {string} */ fields, /** @type {BufferEncoding} */ encoding = "utf8") =>
      Buffer.from(start + fields + "\r\n" + body, encoding);
    const right = response(line);
    assert.equal(unexpected(name, right), null);
    assert.deepEqual(recorded(name, right), { bytes: right, why: null });
    assert.equal(unexpected(name, response(line.replace(": ", ":\r\n "))), "invalid response header field name");
    const wrongBytes = name === "cookie-path"
      ? [response(line.replace("%C3%A9", "\u00e9")), response(line.replace("%C3%A9", "%c3%a9")),
        response(line.replace("%C3%A9", "%25C3%25A9"))]
      : [response(line, "latin1"), response(line.replace("\u00e9", "%C3%A9")), response(line.replace("\u00e9", "\u00c3\u00a9"))];
    for (const wrong of [response(""), response(line + line), ...wrongBytes]) {
      assert.equal(unexpected(name, wrong), `wrong or duplicate ${field}`);
      assert.equal(recorded(name, wrong).why, `wrong or duplicate ${field}`);
    }
    const reason = "not one whole Content-Length answer and no more";
    for (const wrong of [response(line + `Content-Length: ${body.length}\r\n`),
      response(line + "Transfer-Encoding: chunked\r\n")]) {
      assert.equal(unexpected(name, wrong), reason);
      assert.equal(recorded(name, wrong).why, reason);
    }
    const missing = Buffer.from(`HTTP/1.1 ${status}\r\n${line}\r\n${body}`);
    assert.equal(unexpected(name, missing), reason);
    assert.throws(() => recorded(name, missing), /^Error: an answer without Content-Length:/);
  }
});

test("an hsts case requires the policy's one Strict-Transport-Security, and a case told none refuses one", () => {
  for (const [name, body] of [["unstaged-hsts", "3"], ["pipeline-hsts", "ok"]]) {
    const response = (/** @type {string} */ fields) => Buffer.from(`HTTP/1.1 200 OK\r\nContent-Length: ${body.length}\r\n${fields}\r\n${body}`);
    const line = `Strict-Transport-Security: ${HSTS}\r\n`;
    assert.equal(unexpected(name, response(line)), null, name);
    assert.equal(unexpected(name, response(line.toLowerCase().replace(HSTS.toLowerCase(), HSTS))), null, name);
    for (const wrong of [response(""), response(line + line), response(`Strict-Transport-Security: ${HSTS}; preload\r\n`),
      response("Strict-Transport-Security: max-age=31536000\r\n"), response("Strict-Transport-Security: max-age=60; includeSubDomains\r\n")]) {
      assert.equal(unexpected(name, wrong), "wrong or duplicate Strict-Transport-Security", name);
    }
    const none = { ...cases[name], hsts: null };
    assert.equal(unexpected(name, response(""), none), null, name);
    assert.equal(unexpected(name, response(line), none), "unexpected Strict-Transport-Security", name);
  }
  // The cases without hsts do not look at the line.
  assert.equal(cases.unstaged.hsts, undefined);
  assert.equal(cases.pipeline.hsts, undefined);
});

test("the placement kit can load the one hashed request module without its neighbors", async t => {
  const dir = mkdtempSync(join(tmpdir(), "placement-request-module-"));
  const file = join(dir, "requests.mjs");
  copyFileSync(new URL("./requests.mjs", import.meta.url), file);
  t.after(() => { unlinkSync(file); rmdirSync(dir); });
  const copied = await import(pathToFileURL(file).href);
  assert.equal(copied.chunkedBody(Buffer.from("a"), [1]).toString(), "1\r\na\r\n0\r\n\r\n");
  for (const [name, scenario] of Object.entries(cases)) {
    assert.deepEqual(copied.cases[name].request(8123), scenario.request(8123), name);
  }
});

test("pipelined counts omit split, turnover and HTTP/1.0 cases and refuse them when named", () => {
  assert.deepEqual(countCases(undefined, 1), Object.keys(cases));
  const notPipelined = /^(?:(?:switch|close|connect-tunnel|connect-portless|get-10|empty-leading-lines|(?:long|short)-method-head|post-long-(?:many-fields|method-byte)|many-request-fields)(?:-own)?|get-10-log-own|unsendable-head-own|reset-own|quiet-timeout(?:-10)?-own|idle-feed-own|half-close-reply-own|abandoned-upload-cap-own|closing-drain-own|body-reset-own|stalled-offer-own|tunnel-own)$/;
  assert.deepEqual(countCases(undefined, 16), Object.keys(cases).filter((name) => !name.includes("-split") && !notPipelined.test(name)));
  for (const name of ["get-10", "get-10-own", "get-10-log-own"]) {
    assert.throws(() => countCases(`get,${name}`, 16), /does not pipeline HTTP\/1\.0/);
  }
  for (const name of ["unstaged-any-long-split", "unstaged-any-long-split-own"]) {
    assert.throws(() => countCases(`get,${name}`, 16), /one split head at a time/);
  }
  for (const name of ["switch", "switch-own", "close", "close-own", "quiet-timeout-own", "quiet-timeout-10-own", "idle-feed-own", "half-close-reply-own", "abandoned-upload-cap-own", "closing-drain-own", "body-reset-own", "stalled-offer-own", "tunnel-own"]) {
    assert.throws(() => countCases(`get,${name}`, 16), /one request per connection/);
  }
});

const answer = (/** @type {string} */ body, more = "", status = "200 OK") => Buffer.from(`HTTP/1.1 ${status}\r\ncontent-length: ${Buffer.byteLength(body, "latin1")}\r\n${more}\r\n${body}`, "latin1");

for (const [field, why] of [["Connection: close", /unexpected Connection: close/], ["Transfer-Encoding: chunked", /Content-Length/]]) {
  test(`reset-own refuses ${field} on its length-framed kept answer`, () => {
    const bytes = answer("3", `${field}\r\n`);
    assert.match(String(unexpected("reset-own", bytes)), why);
    assert.match(String(recorded("reset-own", bytes).why), why);
  });
}

test("only a single opening SSE chunk, without the final chunk, is an idle feed capture", () => {
  const name = "idle-feed-own";
  const live = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\ndate: Sun, 13 Dec 2026 16:20:50 GMT\r\n\r\nD\r\nretry: 1000\n\n\r\n";
  const saved = recorded(name, Buffer.from(live), undefined, { live: true });
  assert.equal(saved.why, null);
  assert.equal(recorded(name, saved.bytes).why, null);
  assert.ok(recorded(name, saved.bytes, undefined, { live: true }).why);
  for (const wrong of [live.slice(0, -1), live + "0\r\n\r\n", live + "3\r\n:\n\n\r\n", live.replace("1000", "1001"),
    live.replace("200 OK", "204 No Content"), live.replace("event-stream", "plain"), live.replace("chunked", "gzip"),
    ...["content-length: 13", "content-encoding: gzip", "connection: close", "transfer-encoding: chunked",
      "content-type: text/event-stream", "bad field: x"].map(line => live.replace("date:", line + "\r\ndate:"))]) {
    assert.ok(recorded(name, Buffer.from(wrong)).why);
  }
});

test("the successful reply after a half-close is a single plain 200 without Connection: close", () => {
  const name = "half-close-reply-own";
  const type = "content-type: text/plain; charset=utf-8\r\n";
  assert.equal(recorded(name, answer("waited", type)).why, null);
  assert.match(recorded(name, answer("waited", type + "connection: close\r\n")).why ?? "", /unexpected Connection/);
  assert.match(recorded(name, answer("waited", type + "content-length: 6\r\n")).why ?? "", /not one whole/);
  assert.match(recorded(name, answer("waited", type, "503 Service Unavailable")).why ?? "", /not a 200/);
  assert.ok(recorded(name, answer("not it", type)).why);
});

test("the closing-drain reply rejects a malformed framing field", () => {
  const name = "closing-drain-own";
  const fields = "content-type: text/plain; charset=utf-8\r\nconnection: close\r\n";
  assert.equal(recorded(name, answer("ok", fields)).why, null);
  assert.match(recorded(name, answer("ok", fields + "Transfer-Encoding : chunked\r\n")).why ?? "", /invalid response header field name/);
});

test("the new reply cases refuse control bytes before masking a saved date", () => {
  const type = "content-type: text/plain; charset=utf-8\r\n";
  const close = "connection: close\r\n";
  const final = (/** @type {string} */ date) => answer("", close + "cache-control: private, no-store\r\n" + date, "503 Service Unavailable");
  const builders = {
    "closing-drain-own": (/** @type {string} */ date) => answer("ok", type + close + date),
    "half-close-reply-own": (/** @type {string} */ date) => answer("waited", type + date),
    "abandoned-upload-cap-own": (/** @type {string} */ date) => Buffer.concat([Buffer.from(CONTINUE), final(date)]),
    "stalled-offer-own": (/** @type {string} */ date) => Buffer.concat(Array.from({ length: 16 }, (_, i) => answer(String(i + 1), type + (i === 7 ? date : "")))),
  };
  for (const [name, capture] of Object.entries(builders)) {
    const good = recorded(name, capture("Date:\tThu, 03 Dec 2026 12:00:00 GMT\r\n"));
    assert.equal(good.why, null, name);
    for (const control of ["\x00", "\x0c", "\x7f"]) {
      const bad = capture(`Date: Thu, 03 Dec 2026${control} 12:00:00 GMT\r\n`);
      const refused = recorded(name, bad);
      assert.match(refused.why ?? "", /invalid response header byte/, name);
      assert.deepEqual(refused.bytes, bad, name);
      assert.notDeepEqual(refused.bytes, good.bytes, name);
    }
  }
});

test("an abandoned upload capture must retain its exact 100 and one bodyless private 503", () => {
  const name = "abandoned-upload-cap-own";
  const headers = "connection: close\r\ncache-control: private, no-store\r\n";
  const prefix = Buffer.from(CONTINUE);
  const final = answer("", headers, "503 Service Unavailable");
  const complete = Buffer.concat([prefix, final]);
  assert.deepEqual(recorded(name, complete), { why: null, bytes: complete });
  assert.match(recorded(name, final).why ?? "", /exact 100 Continue/);
  assert.match(recorded(name, Buffer.concat([prefix, answer("", "connection: close\r\n", "503 Service Unavailable")])).why ?? "", /Cache-Control/);
  assert.match(recorded(name, Buffer.concat([prefix, answer("x", headers, "503 Service Unavailable")])).why ?? "", /not the body/);
  assert.match(recorded(name, Buffer.concat([complete, final])).why ?? "", /not one whole answer/);
  assert.throws(() => recorded(name, Buffer.concat([prefix, complete])), /without Content-Length/);
});

test("the body reset capture allows only the interim reply", () => {
  const name = "body-reset-own";
  const interim = Buffer.from("HTTP/1.1 100 Continue\r\n\r\n");
  assert.equal(recorded(name, interim).why, null);
  for (const wrong of [Buffer.alloc(0), interim.subarray(0, -1), Buffer.concat([interim, answer("")])]) {
    assert.match(recorded(name, wrong).why ?? "", /not one exact 100 Continue before the reset/);
  }
});

test("the stalled offer capture has sixteen ordered answers and no more", () => {
  const name = "stalled-offer-own";
  const answers = Array.from({ length: 16 }, (_, i) => answer(String(i + 1), "Content-Type: text/plain; charset=utf-8\r\nDate: now\r\n"));
  const full = Buffer.concat(answers);
  const good = recorded(name, full);
  assert.equal(good.why, null);
  assert.equal(good.bytes.latin1Slice(), full.latin1Slice().replaceAll("Date: now", "Date: -"));
  for (const wrong of [full.subarray(0, -1), Buffer.concat([...answers, answers[0]]), Buffer.concat([full, Buffer.from("extra")])]) {
    assert.match(recorded(name, wrong).why ?? "", /expected 16 complete answers and no more/);
  }
  assert.match(recorded(name, Buffer.concat([answers[1], answers[0], ...answers.slice(2)])).why ?? "", /answer 1: not the body/);
});

test("prose answers keep four long descriptions and escape the label for each format", async () => {
  const { answer: fixture } = await import("./test-answer.mjs");
  const json = fixture("json-prose").latin1Slice().split("\r\n\r\n")[1];
  assert.ok(json);
  const descriptions = /** @type {string[]} */ (JSON.parse(json));
  assert.deepEqual(descriptions.map(text => Buffer.byteLength(text)), [189, 182, 183, 182]);
  assert.ok(json.includes('\\\"Hale & Sons\\\"'));
  const paragraphs = descriptions.map(text => `<p>${text.replace('"Hale & Sons"', "&quot;Hale &amp; Sons&quot;")}</p>`).join("");
  const page = `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Items</title></head><body><main><h1>Items</h1>${paragraphs}</main></body></html>`;
  for (const [name, body, type, wrong] of /** @type {const} */ ([
    ["page-prose", page, "text/html; charset=utf-8", page.replace("&amp;", "&")],
    ["json-prose", json, "application/json", json.replace(" & ", " &amp; ")],
  ])) {
    const headers = `Content-Type: ${type}\r\n`;
    assert.equal(unexpected(name, answer(body, headers)), null);
    assert.match(String(unexpected(name, answer(wrong, headers))), /not the body/);
    assert.match(String(unexpected(name, answer(body.replace("even.", "even!"), headers))), /not the body/);
    assert.match(String(unexpected(name, answer(body))), /Content-Type/);
  }
});

test("prefill cases require HTML with the exact value and rendered bounds", () => {
  const html = "Content-Type: text/html; charset=utf-8\r\n";
  for (const [name, field, value, min, max, step, wrong] of [
    ["prefill-f32", "gauge", "335545.10", "0", "1000000", "0.05", "335545.09"],
    ["prefill-f32-exact", "gauge", "335545.25", "0", "1000000", "0.05", "335545.24"],
    ["prefill-f64", "amount", "0.35", "0.35", "10", "1", "0.3"],
  ]) {
    const body = `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Number field prefill</title><meta name="corten-scripts" content="/assets/scripts/"><script type="module" src="/assets/corten.js"></script></head><body><main><label>Amount<input type="number" name="${field}" value="${value}" min="${min}" max="${max}" step="${step}"></label></main></body></html>`;
    assert.equal(unexpected(name, answer(body, html)), null);
    assert.match(String(unexpected(name, answer(body.replace(`value="${value}"`, `value="${wrong}"`), html))), /not the body/);
    assert.match(String(unexpected(name, answer(body.replace(`step="${step}"`, 'step="any"'), html))), /not the body/);
    assert.match(String(unexpected(name, answer(body))), /Content-Type/);
  }
});

test("a connection's bytes are split into answers wherever a read ends", () => {
  const two = Buffer.concat([answer("3"), answer("ok")]);
  for (let cut = 1; cut < two.length; cut += 1) {
    const answers = new Answers();
    const whole = [...answers.push(two.subarray(0, cut)), ...answers.push(two.subarray(cut))];
    assert.deepEqual(whole.map(String), [String(answer("3")), String(answer("ok"))], `cut at ${cut}`);
  }
});

test("a read that ends inside an answer gives nothing until the rest comes", () => {
  const answers = new Answers();
  const bytes = answer("spec ok");
  assert.deepEqual(answers.push(bytes.subarray(0, bytes.length - 1)), []);
  assert.equal(answers.push(bytes.subarray(bytes.length - 1)).length, 1);
});

test("an answer's length is its Content-Length whatever the header's case, and a body may hold a blank line", () => {
  const answers = new Answers();
  const bytes = Buffer.from("HTTP/1.1 200 OK\r\nContent-Length:  6 \r\n\r\na\r\n\r\nb", "latin1");
  assert.deepEqual(answers.push(Buffer.concat([bytes, bytes])).map(String), [String(bytes), String(bytes)]);
});

test("an answer without Content-Length is refused, not waited for", () => {
  assert.throws(() => new Answers().push(Buffer.from("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")), /without Content-Length/);
});

test("204 ends at its head and cannot declare framing", () => {
  const empty = Buffer.from("HTTP/1.1 204 No Content\r\nAllow: GET, HEAD, OPTIONS\r\n\r\n");
  const full = answer("3");
  const pair = Buffer.concat([empty, full]);
  for (let cut = 1; cut < pair.length; cut += 1) {
    const answers = new Answers();
    assert.deepEqual([...answers.push(pair.subarray(0, cut)), ...answers.push(pair.subarray(cut))], [empty, full], `cut at ${cut}`);
  }
  for (const field of ["Content-Length: 0", "Transfer-Encoding: chunked", "content-length:"]) {
    assert.throws(() => new Answers().push(Buffer.from(`HTTP/1.1 204 No Content\r\n${field}\r\n\r\n`)), /204 cannot frame HTTP content/);
  }
  assert.throws(() => new Answers().push(Buffer.from("HTTP/1.1 204 No Content\r\nContent-Length : 0\r\n\r\n")), /invalid response header field name/);
  assert.match(String(unexpected("get", empty)), /not a 200/);
});

test("OPTIONS * requires a whole bodyless 204 with exactly the probe's methods", () => {
  const options = (/** @type {string} */ fields, body = "") => Buffer.from(`HTTP/1.1 204 No Content\r\n${fields}\r\n${body}`);
  const allow = "Allow: GET, HEAD, POST, OPTIONS\r\n";
  for (const name of ["options-star", "options-star-own"]) {
    assert.match(String(unexpected(name, answer(""))), /not a 204/);
    assert.equal(unexpected(name, options(allow)), null);
    assert.match(String(unexpected(name, options(""))), /Allow/);
    assert.match(String(unexpected(name, options(allow + allow))), /Allow/);
    assert.match(String(unexpected(name, options("Allow: GET, HEAD, OPTIONS\r\n"))), /Allow/);
    assert.match(String(unexpected(name, options(allow + "Content-Length: 0\r\n"))), /cannot frame/);
    assert.match(String(unexpected(name, options(allow + "Content-Length : 0\r\n"))), /invalid response header field name/);
    assert.match(String(unexpected(name, options(allow + "Transfer-Encoding: chunked\r\n"))), /cannot frame/);
    assert.match(String(unexpected(name, options(allow, "unexpected body"))), /content/);
  }
});

test("CONNECT over ordinary HTTP requires the exact refusal, not any non-success status", () => {
  for (const name of ["connect-tunnel", "connect-tunnel-own"]) {
    assert.equal(unexpected(name, answer("Not implemented.", "Connection: close\r\n", "501 Not Implemented")), null);
    assert.match(String(unexpected(name, answer("Not implemented.", "", "501 Not Implemented"))), /Connection: close/);
    assert.match(String(unexpected(name, answer("Not implemented.", "Content-Length : 0\r\n", "501 Not Implemented"))), /invalid response header field name/);
    assert.match(String(unexpected(name, answer("Not implemented.", "", "400 Bad Request"))), /not a 501/);
    assert.match(String(unexpected(name, answer("different", "Connection: close\r\n", "501 Not Implemented"))), /not the body/);
  }
});

test("an open tunnel is a 200 with no framing, its own bytes behind it", () => {
  const sent = (/** @type {string} */ fields = "", status = "200 OK", bytes = "open") => Buffer.from(`HTTP/1.1 ${status}\r\n${fields}date: today\r\n\r\n${bytes}`);
  const masks = Buffer.from("HTTP/1.1 200 OK\r\ndate: -\r\n\r\nopen");
  assert.deepEqual(recorded("tunnel-own", sent()), { bytes: masks, why: null });
  assert.match(String(recorded("tunnel-own", sent("Content-Length: 4\r\n")).why), /cannot frame/);
  assert.match(String(recorded("tunnel-own", sent("Transfer-Encoding: chunked\r\n")).why), /cannot frame/);
  assert.match(String(recorded("tunnel-own", sent("Connection: close\r\n")).why), /unexpected Connection/);
  assert.match(String(recorded("tunnel-own", sent("", "501 Not Implemented")).why), /not a 200/);
  // The head alone does not show that the tunnel's work was given the stream.
  assert.match(String(recorded("tunnel-own", sent("", "200 OK", "")).why), /not the body/);
  assert.match(String(recorded("tunnel-own", sent("", "200 OK", "open?")).why), /not the body/);
});

test("masking replaces the date and the tag and nothing else", () => {
  const sent = answer("ok", "date: Wed, 25 Nov 2026 00:00:00 GMT\r\nETag: \"abc\"\r\nvary: accept-encoding\r\n");
  assert.equal(String(masked(sent)), "HTTP/1.1 200 OK\r\ncontent-length: 2\r\ndate: -\r\nETag: -\r\nvary: accept-encoding\r\n\r\nok");
  // A body that looks like a header line is left as it is.
  const body = answer("date: today\r\n");
  assert.equal(String(masked(body)), String(body));
});

test("saved quiet-timeout captures keep the selected HTTP version and connection fields", () => {
  const headers = "content-length: 0\r\ncache-control: private, no-store\r\n";
  const old = Buffer.from(`HTTP/1.0 503 Service Unavailable\r\n${headers}\r\n`);
  const current = Buffer.from(`HTTP/1.1 503 Service Unavailable\r\n${headers}connection: close\r\n\r\n`);
  assert.deepEqual(recorded("quiet-timeout-10-own", old), { bytes: old, why: null });
  assert.deepEqual(recorded("quiet-timeout-own", current), { bytes: current, why: null });
  assert.match(String(recorded("quiet-timeout-10-own", current).why), /not a 503/);
  assert.match(String(recorded("quiet-timeout-own", old).why), /not a 503/);
  const wronglyClosed = Buffer.from(String(current).replace("HTTP/1.1", "HTTP/1.0"));
  assert.match(String(recorded("quiet-timeout-10-own", wronglyClosed).why), /unexpected Connection field/);
});

test("an HTTP/1.1 quiet timeout may follow one FIN probe; HTTP/1.0 and a second probe may not", () => {
  const headers = "content-length: 0\r\ncache-control: private, no-store\r\n";
  const current = Buffer.from(`HTTP/1.1 503 Service Unavailable\r\n${headers}connection: close\r\n\r\n`);
  const probed = Buffer.concat([Buffer.from(CONTINUE), current]);
  assert.equal(recorded("quiet-timeout-own", probed).why, null);
  assert.equal(String(recorded("quiet-timeout-own", probed).bytes), CONTINUE + String(masked(current)));
  assert.equal(recorded("quiet-timeout-own", Buffer.concat([Buffer.from(CONTINUE), probed])).why, "more than one 100 Continue before the 503");
  const old = Buffer.from(`HTTP/1.0 503 Service Unavailable\r\n${headers}\r\n`);
  assert.equal(recorded("quiet-timeout-10-own", Buffer.concat([Buffer.from(CONTINUE), old])).why, "a 100 Continue sent to an HTTP/1.0 request");
});

test("a capture expected to be silent is held to the expectation it is given, not the named case's", () => {
  const empty = Buffer.alloc(0);
  assert.deepEqual(recorded("unsendable-head-own", empty), { bytes: empty, why: null });
  assert.equal(recorded("unsendable-head-own", Buffer.from("HTTP/1.1 200 OK\r\n\r\n")).why, "expected no answer bytes");
  const silent = { ...cases["unsendable-head-own"] };
  assert.deepEqual(recorded("get", empty, silent), { bytes: empty, why: null });
  assert.equal(recorded("get", Buffer.from("x"), silent).why, "expected no answer bytes");
});

test("a post-body capture keeps both complete answers in order and masks only their own heads", () => {
  const name = "post-long-many-fields";
  const first = answer("23", "Date: first\r\nETag: \"post\"\r\n");
  const second = answer("", "Connection: close\r\nDate: second\r\nETag: \"refused\"\r\n", "431 Request Header Fields Too Large");
  const join = (/** @type {Buffer[]} */ ...frames) => Buffer.concat(frames);
  assert.deepEqual(recorded(name, join(first, second)), { bytes: join(masked(first), masked(second)), why: null });
  for (const raw of [first, second, join(first, second, first), join(first, second.subarray(0, -1)), join(first, second, Buffer.from("tail"))]) {
    assert.match(String(recorded(name, raw).why), /expected two complete answers and no more/);
  }
  assert.match(String(recorded(name, join(second, first)).why), /first answer.*not a 200/);
  assert.match(String(recorded(name, join(answer("3"), second)).why), /first answer.*not the body/);
  assert.match(String(recorded(name, join(answer("23", "Connection: close\r\n"), second)).why), /first answer.*unexpected Connection: close/);
  assert.match(String(recorded(name, join(answer("23", "Content-Length: 2\r\n"), second)).why), /first answer.*Content-Length/);
  assert.match(String(recorded(name, join(answer("23", "Transfer-Encoding: chunked\r\n"), second)).why), /first answer.*Content-Length/);
  assert.match(String(recorded(name, join(first, answer("", "Connection: close\r\n", "501 Not Implemented"))).why), /not a 431/);
  for (const [name, status] of [["post-long-method-byte", "400 Bad Request"], ["post-long-method-byte-own", "501 Not Implemented"]]) {
    assert.equal(recorded(name, join(first, answer("", "Connection: close\r\n", status))).why, null);
    assert.match(String(recorded(name, join(first, second)).why), /not a (400|501)/);
  }
});

test("standalone head cases check exact status, body, framing and connection field", () => {
  const close = "Connection: close\r\n";
  const expected = [
    ["empty-leading-lines", "200 OK", "3"],
    ["empty-leading-lines-own", "400 Bad Request", ""],
    ["long-method-head", "431 Request Header Fields Too Large", ""],
    ["long-method-head-own", "501 Not Implemented", ""],
    ["short-method-head", "431 Request Header Fields Too Large", ""],
    ["short-method-head-own", "431 Request Header Fields Too Large", ""],
    ["many-request-fields", "431 Request Header Fields Too Large", ""],
    ["many-request-fields-own", "431 Request Header Fields Too Large", ""],
  ];
  for (const [name, status, body] of expected) {
    const sent = answer(body, close, status);
    const wrong = (/** @type {string} */ bytes) => unexpected(name, Buffer.from(bytes, "latin1"));
    assert.equal(unexpected(name, sent), null, name);
    assert.match(String(unexpected(name, answer(body, close, "404 Not Found"))), /not a \d+/, name);
    assert.match(String(unexpected(name, answer(body + "x", close, status))), /not the body/, name);
    assert.match(String(unexpected(name, answer(body, "", status))), /Connection: close/, name);
    assert.match(String(wrong(sent.latin1Slice().replace(close, close + close))), /Connection: close/, name);
    assert.match(String(wrong(sent.latin1Slice().replace(close, close + "Transfer-Encoding: chunked\r\n"))), /Content-Length/, name);
    assert.match(String(wrong(sent.latin1Slice() + sent.latin1Slice())), /Content-Length/, name);
    assert.throws(() => countCases(name, 16), /one request per connection/, name);
  }
  const fields = "Content-Type: text/plain; charset=utf-8\r\nConnection: close\r\n";
  for (const name of ["connect-portless", "connect-portless-own"]) {
    assert.equal(unexpected(name, answer("Bad request.", fields, "400 Bad Request")), null);
    assert.match(String(unexpected(name, answer("Bad request.", fields + "Connection: keep-alive, CLOSE\r\n", "400 Bad Request"))), /single Connection: close/);
    assert.match(String(unexpected(name, answer("Not implemented.", fields, "501 Not Implemented"))), /not a 400/);
    assert.match(String(unexpected(name, answer("Bad request.", fields + "Content-Length: 12\r\n", "400 Bad Request"))), /Content-Length/);
  }
});

test("a cookie patch and a page with a layout read carry the mark of the work they count", () => {
  const patch = standIn("patch-cookie").latin1Slice();
  const says = "corten-cookies: changed\r\n";
  assert.equal(unexpected("patch-cookie", Buffer.from(patch, "latin1")), null);
  for (const instead of ["", "corten-cookies: same\r\n", says + says]) {
    assert.equal(unexpected("patch-cookie", Buffer.from(patch.replace(says, instead), "latin1")), "the answer does not say it changed a cookie");
  }
  const page = standIn("page-layout").latin1Slice();
  assert.equal(unexpected("page-layout", Buffer.from(page, "latin1")), null);
  // The blanks a page keeps where no read looked for a caller.
  const blank = page.replace(/(?<=corten-callers" content=")[0-9a-f]{16}/, " ".repeat(16));
  assert.notEqual(blank, page);
  assert.match(String(unexpected("page-layout", Buffer.from(blank, "latin1"))), /not the body of page-layout/);
});

test("each case is its request, byte for byte, to its configuration", () => {
  const host = "Host: localhost:8123\r\n";
  const browser =
    "User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0\r\n" +
    "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\n" +
    "Accept-Language: en-US,en;q=0.5\r\n" +
    "Accept-Encoding: gzip, deflate, br, zstd\r\n" +
    "Sec-Fetch-Dest: document\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Site: none\r\n";
  const expected = {
    get: ["api", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    post: ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "post-absolute": ["api", `POST http://localhost:8123/baseline11?a=1&b=2 HTTP/1.1\r\n${host}Origin: http://localhost:8123\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    unstaged: ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    pipeline: ["api", `GET /pipeline HTTP/1.1\r\n${host}\r\n`],
    text: ["pages", `GET /text HTTP/1.1\r\n${host}\r\n`],
    page: ["pages", `GET /page HTTP/1.1\r\n${host}\r\n`],
    "page-prose": ["prose", `GET /prose HTTP/1.1\r\n${host}\r\n`],
    "page-public": ["public-page", `GET /page HTTP/1.1\r\n${host}\r\n`],
    "error-page": ["error-pages", `GET /failure HTTP/1.1\r\n${host}\r\n`],
    "error-page-private": ["error-pages", `GET /private-failure HTTP/1.1\r\n${host}\r\n`],
    "error-page-relayed": ["error-pages", `GET /relayed-failure HTTP/1.1\r\n${host}\r\n`],
    "prefill-f32": ["prefills", `GET /prefill-f32 HTTP/1.1\r\n${host}\r\n`],
    "prefill-f32-exact": ["prefills", `GET /prefill-f32-exact HTTP/1.1\r\n${host}\r\n`],
    "prefill-f64": ["prefills", `GET /prefill-f64 HTTP/1.1\r\n${host}\r\n`],
    "get-browser": ["api", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}${browser}\r\n`],
    "text-browser": ["pages", `GET /text HTTP/1.1\r\n${host}${browser}\r\n`],
    "page-browser": ["pages", `GET /page HTTP/1.1\r\n${host}${browser}\r\n`],
    "page-new-browser": ["new-pages", `GET /page HTTP/1.1\r\n${host}${browser}\r\n`],
    "page-caller-browser": ["caller-page", `GET /page HTTP/1.1\r\n${host}${browser}Cookie: session=1\r\n\r\n`],
    "page-304-browser": ["pages", `GET /page HTTP/1.1\r\n${host}${browser}If-None-Match: *\r\n\r\n`],
    "page-caller-cookie": ["caller-page", `GET /page/cookie HTTP/1.1\r\n${host}Cookie: session=1\r\n\r\n`],
    "patch-cookie": ["cost-patch", `POST /patch HTTP/1.1\r\n${host}Cookie: theme=dark\r\nCorten: action\r\nContent-Type: text/plain\r\nContent-Length: 0\r\n\r\n`],
    "page-layout": ["cost-layout", `GET /page HTTP/1.1\r\n${host}Cookie: session=1\r\n\r\n`],
    "get-any": ["api", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`, "*"],
    "unstaged-any": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`, "*"],
    "get-any-last": ["api", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${browser}${host}\r\n`, "*"],
    "unstaged-any-last": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\n${browser}${host}\r\n`, "*"],
    "unstaged-any-name": ["api", "GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: shop-2.example-cdn.region-9.example.test:8123\r\n\r\n", "*"],
    "unstaged-any-long": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: ${"a".repeat(4095)}_:8123\r\n\r\n`, "*"],
    "unstaged-any-encoded": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: ${"a".repeat(4093)}%4a:8123\r\n\r\n`, "*"],
    "unstaged-any-short": ["api", "GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: a.test:8123\r\n\r\n", "*"],
    "unstaged-subdomain": ["api", "GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: seller-desk.localhost:8123\r\n\r\n"],
    "get-ip": ["api", "GET /baseline11?a=1&b=2 HTTP/1.1\r\nHost: 127.0.0.1:8123\r\n\r\n"],
    "get-ip-other": ["api", "GET /baseline11?a=1&b=2 HTTP/1.1\r\nHost: 10.0.0.7:8123\r\n\r\n"],
    "unstaged-fields": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\n${host}X-Request-Id: 4bf92f3577b34da6\r\nTraceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01\r\n\r\n`],
    "unstaged-hsts": ["api-hsts", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "pipeline-hsts": ["api-hsts", `GET /pipeline HTTP/1.1\r\n${host}\r\n`],
    media: ["answers", `GET /media HTTP/1.1\r\n${host}\r\n`],
    "media-stream": ["answers", `GET /media-stream HTTP/1.1\r\n${host}\r\n`],
    json: ["answers", `GET /json HTTP/1.1\r\n${host}\r\n`],
    "json-prose": ["prose", `GET /json-prose HTTP/1.1\r\n${host}\r\n`],
    "json-read-host": ["json-read", `GET /read/7 HTTP/1.1\r\n${host}\r\n`],
    "json-read-curl": ["json-read", `GET /read/7 HTTP/1.1\r\n${host}User-Agent: curl/8.23.0\r\nAccept: */*\r\n\r\n`],
    "json-read-nginx": ["json-read", `GET /read/7 HTTP/1.1\r\n${host}X-Forwarded-For: 192.0.2.7\r\nUser-Agent: curl/8.23.0\r\nAccept: */*\r\n\r\n`],
    ...Object.fromEntries([
      ["node", ""],
      ["node-auth", "Authorization: Bearer probe\r\n"],
      ["node-apikey", "X-Api-Key: probe\r\n"],
    ].map(([client, more]) => [`json-read-${client}`, ["json-read",
      `GET /read/7 HTTP/1.1\r\n${host}Connection: keep-alive\r\nAccept: */*\r\nAccept-Language: *\r\nSec-Fetch-Mode: cors\r\nUser-Agent: node\r\nAccept-Encoding: gzip, deflate\r\n${more}\r\n`]])),
    ...Object.fromEntries([
      ["browser", "*/*", "gzip, deflate, br, zstd", "u=0", ""],
      ["corten", "application/json", "gzip, deflate, br, zstd", "u=4", ""],
      ["identity", "application/json", "identity", "u=4", ""],
      ["browser-cookie", "*/*", "gzip, deflate, br, zstd", "u=0", "Cookie: probe=1\r\n"],
    ].map(([client, accept, encoding, priority, more]) => [`json-read-${client}`, ["json-read", `GET /read/7 HTTP/1.1\r\n${host}` +
      `User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0\r\nAccept: ${accept}\r\nAccept-Language: en-US\r\nAccept-Encoding: ${encoding}\r\n` +
      `Referer: http://localhost:8123/\r\nConnection: keep-alive\r\nSec-Fetch-Dest: empty\r\nSec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nPriority: ${priority}\r\n${more}\r\n`]])),
    "json-read-api-key": ["json-read", `GET /read/7 HTTP/1.1\r\n${host}User-Agent: curl/8.23.0\r\nAccept: */*\r\nX-Api-Key: probe\r\n\r\n`],
    "json-read-wide": ["json-read", `GET /read/7 HTTP/1.1\r\n${host}User-Agent: curl/8.23.0\r\nAccept: */*\r\nAccept-Language: en\r\n` +
      `Cache-Control: no-cache\r\nPragma: no-cache\r\nReferer: http://localhost/\r\nPriority: u=4\r\nSec-Fetch-Dest: empty\r\n` +
      `Sec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-User: ?1\r\nSec-CH-UA: "Chromium"\r\n` +
      `Sec-CH-UA-Mobile: ?0\r\nSec-CH-UA-Platform: "Windows"\r\nX-Forwarded-For: 192.0.2.7\r\n\r\n`],
    ...Object.fromEntries([
      ["json-write", ""],
      ["json-write-origin", "Origin: http://localhost:8123\r\n"],
      ["json-write-cross-site", "Origin: https://elsewhere.test\r\n"],
      ["json-write-cookie", "Cookie: probe=1\r\n"],
      ["json-write-api-key", "User-Agent: curl/8.23.0\r\nAccept: */*\r\n", "X-Api-Key: probe\r\n"],
      ["json-write-browser", "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0\r\n" +
        "Accept: */*\r\nAccept-Language: en-US\r\nAccept-Encoding: gzip, deflate, br, zstd\r\nReferer: http://localhost:8123/\r\n",
      "Origin: http://localhost:8123\r\nConnection: keep-alive\r\nCookie: probe=1\r\nSec-Fetch-Dest: empty\r\n" +
        "Sec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nPriority: u=0\r\n"],
    ].map(([name, field, after = ""]) => [name, ["json-read",
      `POST /read/sum/7 HTTP/1.1\r\n${host}${field}Content-Type: application/json\r\nContent-Length: 2\r\n${after}\r\n20`]])),
    "json-value": ["json-value", `POST /value/count HTTP/1.1\r\n${host}Content-Type: application/json\r\nContent-Length: 7295\r\n\r\n${VALUE_WIRE}`],
    "post-fields": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}X-Request-Id: 4bf92f3577b34da6\r\nTraceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "post-api-key": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}User-Agent: curl/8.23.0\r\nAccept: */*\r\nContent-Type: text/plain\r\nContent-Length: 2\r\nX-Api-Key: probe\r\n\r\n20`],
    "post-coding": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Accept-Encoding: gzip, deflate\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "cookie-path": ["response-fields", `GET /cookie-path HTTP/1.1\r\n${host}\r\n`],
    "redirect-target": ["response-fields", `GET /redirect-target HTTP/1.1\r\n${host}\r\n`],
    "rebuilt-json": ["rebuilt", `GET /rebuilt-json HTTP/1.1\r\n${host}\r\n`],
    "static-get": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}\r\n`],
    "static-range": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}Range: bytes=157-1180\r\n\r\n`],
    "static-match-range": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}Range: bytes=157-1180\r\nIf-Match: "0f7aa279888e1555"\r\n\r\n`],
    "static-stale-range": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}Range: bytes=157-1180\r\nIf-Match: "stale"\r\n\r\n`],
    "static-match-range-pass": ["static-pass", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}Range: bytes=157-1180\r\nIf-Match: "0f7aa279888e1555"\r\n\r\n`],
    "static-match-unsatisfiable": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}Range: bytes=4096-\r\nIf-Match: "0f7aa279888e1555"\r\n\r\n`],
    "static-304-identity": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}If-None-Match: "0f7aa279888e1555"\r\n\r\n`],
    "static-304-identity-pass": ["static-pass", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}If-None-Match: "0f7aa279888e1555"\r\n\r\n`],
    "static-304-zstd": ["static", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}If-None-Match: W/"0f7aa279888e1555"\r\nAccept-Encoding: zstd\r\n\r\n`],
    "static-304-zstd-pass": ["static-pass", `GET /assets/000000000000/track.vtt HTTP/1.1\r\n${host}If-None-Match: W/"0f7aa279888e1555"\r\nAccept-Encoding: zstd\r\n\r\n`],
    "screen-json": ["screen", `GET /listing HTTP/1.1\r\n${host}Accept: application/json\r\n\r\n`],
    "post-chunked": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n` +
      "1\r\n1\r\n1\r\n2\r\n1\r\n3\r\n1\r\n4\r\n1\r\n5\r\n1\r\n6\r\n1\r\n7\r\n1\r\n8\r\n1\r\n9\r\n".repeat(2) + "0\r\n\r\n"],
    "post-chunked-extensions": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n` +
      Array.from("123456789123456789", (digit) => `1 \t;probe=sample\r\n${digit}\r\n`).join("") + "0 \t;probe=sample\r\n\r\n"],
    "get-10": ["api", `GET /baseline11?a=1&b=2 HTTP/1.0\r\n${host}Connection: keep-alive\r\n\r\n`],
    "options-star": ["api", `OPTIONS * HTTP/1.1\r\n${host}\r\n`],
    "connect-tunnel": ["api", `CONNECT localhost:8123 HTTP/1.1\r\n${host}Connection: close\r\n\r\n`, "close"],
    "connect-portless": ["api", `CONNECT localhost HTTP/1.1\r\n${host}Connection: close\r\n\r\n`, "close"],
    "empty-leading-lines": ["api", `${"\r\n".repeat(34)}GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Connection: close\r\n\r\n`, "close"],
    "long-method-head": ["short-head", "A".repeat(300), "close"],
    "short-method-head": ["short-head", `${"A".repeat(20)} /${"x".repeat(278)}`, "close"],
    "post-long-many-fields": ["short-head", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 400\r\n\r\n${" ".repeat(398)}20\r\n${"A".repeat(298)} / HTTP/1.1\r\n${host}${Array.from({ length: 101 }, (_, i) => `x-${i}: 1\r\n`).join("")}\r\n`, "close", "after-post"],
    "post-long-method-byte": ["short-head", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 400\r\n\r\n${" ".repeat(398)}20\r\n${"A".repeat(298)}\x01 / HTTP/1.1\r\n\r\n`, "close", "after-post"],
    "many-request-fields": ["api", `GET / HTTP/1.1\r\n${host}${Array.from({ length: 100 }, (_, i) => `x-${i}: 1\r\n`).join("")}\r\n`, "close"],
    "unstaged-any-long-split": ["api", `GET /unstaged11?a=1&b=2 HTTP/1.1\r\nHost: ${"a".repeat(4095)}_:8123\r\n\r\n`, "*"],
    close: ["switch", `GET /socket HTTP/1.1\r\n${host}Connection: close\r\n\r\n`, "close"],
    switch: ["switch", `GET /socket HTTP/1.1\r\n${host}Connection: upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n`, "switch"],
    "get-log": ["api", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`, "log"],
  };
  // The cases with App::own_http1 on, last: each the request of its case with the switch off.
  const own = ["get", "post", "unstaged", "pipeline", "get-browser", "page-browser", "unstaged-any-long", "unstaged-any-long-split", "post-chunked", "post-chunked-extensions", "close", "switch", "get-10", "options-star", "connect-tunnel", "connect-portless", "empty-leading-lines", "long-method-head", "short-method-head", "post-long-many-fields", "post-long-method-byte", "many-request-fields"];
  assert.deepEqual(OWN, own);
  const all = {
    ...expected,
    ...Object.fromEntries(own.map((name) => [`${name}-own`, [...expected[/** @type {keyof typeof expected} */ (name)], "own"]])),
    "json-compressed-own": ["planned-json", `GET /json/50?m=1 HTTP/1.1\r\n${host}Accept-Encoding: gzip, br\r\n\r\n`, "own"],
    "get-handed-own": [...expected.get, "own", "post"],
    "get-10-log-own": [...expected["get-10"], "own", "log"],
    "reset-own": [...expected.get, "reset", "own"],
    "unsendable-head-own": ["unsendable-head", `GET /unsendable-head HTTP/1.1\r\n${host}\r\n`, "no-answer", "own"],
    "quiet-timeout-own": ["quiet", `GET /wait HTTP/1.1\r\n${host}\r\n`, "close", "fin-1.1", "own"],
    "quiet-timeout-10-own": ["quiet", `GET /wait HTTP/1.0\r\n${host}\r\n`, "close", "fin-1.0", "own"],
    "idle-feed-own": ["idle-feed", `GET /feed HTTP/1.1\r\n${host}\r\n`, "close", "own"],
    "half-close-reply-own": ["fin-reply", `GET /wait HTTP/1.1\r\n${host}\r\n`, "close", "fin-before-reply", "own"],
    "abandoned-upload-cap-own": ["discard", `POST /discard HTTP/1.1\r\n${host}Content-Length: 32768\r\nExpect: 100-continue\r\n\r\nx${"y".repeat(24 * 1024)}`, "close", "discard-upload", "own"],
    "closing-drain-own": ["switch", `GET /socket HTTP/1.1\r\n${host}Connection: close\r\n\r\n${`GET /socket HTTP/1.1\r\n${host}\r\n`.repeat(128)}`, "close", "closing-drain", "own"],
    "tunnel-own": ["tunnel", `CONNECT localhost:8123 HTTP/1.1\r\n${host}\r\n`, "tunnel", "own"],
    "body-reset-own": ["api", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 400\r\nExpect: 100-continue\r\n\r\n `, "close", "body-reset", "own"],
    "stalled-offer-own": ["stalled-offer", Array.from({ length: 16 }, (_, i) => `GET /unstaged11?a=${i + 1} HTTP/1.1\r\n${host}\r\n`).join(""), "close", "stalled-offer", "own"],
    "text-planned": ["planned-text", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "text-planned-cookie": ["planned-text", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Cookie: probe=1\r\n\r\n`],
    "words-deadline": ["words-api", `GET /wait?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "words-compression": ["words-api", `GET /coded?a=1&b=2 HTTP/1.1\r\n${host}Accept-Encoding: gzip, deflate, br, zstd\r\n\r\n`],
    "words-origins": ["words-cors", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "words-write": ["words-write", `POST /baseline11?a=1&b=2 HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "words-error-pages": ["words-pages", `GET /text HTTP/1.1\r\n${host}\r\n`],
    "relay-client": ["relay", `GET /old HTTP/1.1\r\n${host}\r\n`],
    "relay-unchecked": ["relay", `GET /left/account/orders HTTP/1.1\r\n${host}Cookie: session=1\r\n\r\n`],
    "relay-unchecked-post": ["relay", `POST /left/account/orders HTTP/1.1\r\n${host}Cookie: session=1\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "server-tower-get": ["server-tower", `GET /pipeline HTTP/1.1\r\n${host}\r\n`],
    "server-router-get": ["server-router", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "server-app-get": ["server-app", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "server-alone-get": ["server-alone", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "floor-get": ["server-floor", `GET /pipeline HTTP/1.1\r\n${host}\r\n`],
    "floor-post": ["server-floor", `POST /pipeline HTTP/1.1\r\n${host}Content-Type: text/plain\r\nContent-Length: 2\r\n\r\n20`],
    "layer-get": ["api-layer", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
    "middleware-get": ["api-middleware", `GET /baseline11?a=1&b=2 HTTP/1.1\r\n${host}\r\n`],
  };
  assert.deepEqual(
    Object.fromEntries(
      Object.entries(cases).map(([name, { configuration, hosts, own, accessLog, request, before, afterPost, turnover, quiet, replyAfterFin, discardUpload, closingDrain, bodyReset, stalledOffer }]) => [name, [configuration, request(8123).latin1Slice(), ...(hosts === undefined ? [] : [hosts]), ...(turnover ? [turnover] : []), ...(quiet ? [`fin-${quiet}`] : []), ...(replyAfterFin ? ["fin-before-reply"] : []), ...(discardUpload ? ["discard-upload"] : []), ...(closingDrain ? ["closing-drain"] : []), ...(bodyReset ? ["body-reset"] : []), ...(stalledOffer ? ["stalled-offer"] : []), ...(afterPost ? ["after-post"] : []), ...(own ? ["own"] : []), ...(before ? [before] : []), ...(accessLog ? ["log"] : [])]]),
    ),
    all,
  );
  assert.deepEqual(Object.keys(cases), Object.keys(all));
  for (const name of own) {
    const { own: on, ...rest } = /** @type {typeof cases[string]} */ (cases[`${name}-own`]);
    assert.equal(on, true, name);
    const changed = name === "empty-leading-lines" ? { status: 400, body: "" }
      : ["long-method-head", "post-long-many-fields", "post-long-method-byte"].includes(name) ? { status: 501, body: "" } : {};
    const parked = ["empty-leading-lines", "long-method-head", "short-method-head", "many-request-fields"].includes(name);
    assert.deepEqual(rest, { ...cases[name], ...changed, ...(parked && { parkedFin: true }) }, name);
  }
  // The names other than `localhost`: 40 bytes, 4,096 whose last is the only one not a letter,
  // 4,096 whose last three are its only percent-encoded byte, 6, fewer than the 8 read in line,
  // and one under `localhost` whose part before it is 11 bytes, between the 8 and 16 read in line.
  const name = (/** @type {string} */ name) => /^Host: (.*):8123$/m.exec(cases[name]?.request(8123).latin1Slice() ?? "")?.[1] ?? "";
  assert.equal(name("unstaged-any-name").length, 40);
  assert.equal(name("unstaged-any-long").length, 4096);
  assert.equal(name("unstaged-any-long").replace(/^a+/, ""), "_");
  assert.equal(name("unstaged-any-encoded").length, 4096);
  assert.equal(name("unstaged-any-encoded").replace(/^a+/, ""), "%4a");
  assert.equal(name("unstaged-any-short"), "a.test");
  assert.equal(name("unstaged-subdomain"), "seller-desk.localhost");
  assert.equal(name("unstaged-subdomain").slice(0, -".localhost".length).length, 11);
  // An app with Corten's default names, which answers to a name under `localhost`.
  assert.equal(cases["unstaged-subdomain"]?.hosts, undefined);
  // The IPv4 loopback address and an address on a private network, to the same app.
  assert.equal(name("get-ip"), "127.0.0.1");
  assert.equal(cases["get-ip"]?.hosts, undefined);
  assert.equal(name("get-ip-other"), "10.0.0.7");
  assert.equal(cases["get-ip-other"]?.hosts, undefined);
  // Host last of eight: seven browser lines before it.
  assert.equal(cases["get-any-last"]?.request(8123).latin1Slice().split("\r\n").slice(1, -2).indexOf("Host: localhost:8123"), 7);
});

test("turnover answers distinguish HTTP framing from the exact post-101 bytes", () => {
  const head = "HTTP/1.1 101 Switching Protocols\r\nconnection: Upgrade\r\nUpgrade: WebSocket\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n";
  for (const name of ["switch", "switch-own"]) {
    const check = (/** @type {string} */ bytes) => unexpected(name, Buffer.from(bytes, "latin1"));
    assert.equal(check(head + "\r\n\x88\x00"), null);
    assert.match(String(check(head)), /whole answer head/);
    assert.match(String(check(head.replace("101", "200") + "\r\n\x88\x00")), /not a 101/);
    assert.match(String(check(head.replace("connection: Upgrade", "connection: close") + "\r\n\x88\x00")), /Connection: upgrade/);
    assert.match(String(check(head.replace("Upgrade: WebSocket", "Upgrade: other") + "\r\n\x88\x00")), /Upgrade: websocket/);
    assert.match(String(check(head.replace("s3pPL", "A3pPL") + "\r\n\x88\x00")), /Sec-WebSocket-Accept/);
    assert.match(String(check(head + "sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n\x88\x00")), /duplicate Sec-WebSocket-Accept/);
    assert.match(String(check(head + "Content-Length: 2\r\n\r\n\x88\x00")), /cannot frame HTTP content/);
    assert.match(String(check(head + "sEc-WeBsOcKeT-pRoToCoL: chat\r\n\r\n\x88\x00")), /unsolicited Sec-WebSocket-Protocol/);
    assert.match(String(check(head + "Sec-WebSocket-Extensions: permessage-deflate\r\n\r\n\x88\x00")), /unsolicited Sec-WebSocket-Extensions/);
    assert.match(String(check(head + "Sec-WebSocket-Extensions:\r\n\r\n\x88\x00")), /unsolicited Sec-WebSocket-Extensions/);
    for (const bytes of ["", "\x88", "\x88\x01", "\x88\x00x"]) assert.match(String(check(head + "\r\n" + bytes)), /not the body/);
  }
  for (const name of ["close", "close-own"]) {
    const reply = answer("ok", "Connection: Close\r\n");
    assert.equal(unexpected(name, reply), null);
    assert.match(String(unexpected(name, answer("ok"))), /Connection: close/);
    assert.match(String(unexpected(name, reply.subarray(0, -1))), /whole Content-Length answer/);
    assert.match(String(unexpected(name, Buffer.concat([reply, reply]))), /whole Content-Length answer/);
  }
});

test("a kept HTTP/1.0 answer must keep the connection and frame the byte 3 by length", () => {
  const head = "HTTP/1.0 200 OK\r\nConnection: Keep-Alive\r\nContent-Length: 1\r\n";
  for (const name of ["get-10", "get-10-own", "get-10-log-own"]) {
    const check = (/** @type {string} */ bytes) => unexpected(name, Buffer.from(bytes, "latin1"));
    assert.equal(check(head + "\r\n3"), null);
    assert.match(String(check(head)), /whole answer head/);
    assert.match(String(check(head.replace("HTTP/1.0", "HTTP/1.1") + "\r\n3")), /not a 200/);
    assert.match(String(check(head.replace("200 OK", "404 Not Found") + "\r\n3")), /not a 200/);
    for (const connection of ["", "Connection: close\r\n", "Connection: keep-alive, close\r\n", "Connection: keep-alive\r\nConnection: keep-alive\r\n"]) {
      assert.match(String(check(head.replace("Connection: Keep-Alive\r\n", connection) + "\r\n3")), /Connection: keep-alive/);
    }
    for (const length of ["", "Content-Length: 2\r\n", "Content-Length: 1\r\nContent-Length: 1\r\n", "Content-Length: 1\r\nTransfer-Encoding: chunked\r\n"]) {
      assert.match(String(check(head.replace("Content-Length: 1\r\n", length) + "\r\n3")), /whole Content-Length answer/);
    }
    assert.match(String(check(head + "\r\n4")), /not the body/);
  }
});

test("the value case's body is JSON of no fixed shape that fits one of the connection's reads with its head", () => {
  const document = JSON.parse(VALUE_DOCUMENT);
  assert.ok(Array.isArray(document));
  assert.equal(document.length, VALUE_RECORDS);
  assert.equal(cases["json-value"]?.body, String(VALUE_RECORDS));
  // The request carries the document's UTF-8 bytes, and its Content-Length counts them.
  assert.deepEqual(Buffer.from(VALUE_WIRE, "latin1"), Buffer.from(VALUE_DOCUMENT, "utf8"));
  assert.ok(VALUE_WIRE.length > VALUE_DOCUMENT.length, "text beyond ASCII");
  assert.equal(VALUE_WIRE.length, 7295);
  // Head and body together within what a kept connection's read is offered (`READ`, read from
  // crates/corten/src/h1.rs so a change to it fails here), with the longest port, so no body is
  // taken in two reads.
  const h1 = readFileSync(new URL("../../crates/corten/src/h1.rs", import.meta.url), "utf8");
  const read = Number(/^const READ: usize = (\d+);$/m.exec(h1)?.[1]);
  assert.equal(read, 8192, "the README's figure");
  const request = /** @type {(port: number) => Buffer} */ (cases["json-value"]?.request)(65535);
  assert.ok(request.length <= read, String(request.length));
  const depth = (/** @type {unknown} */ value) => value !== null && typeof value === "object"
    ? 1 + Math.max(0, ...Object.values(value).map(depth)) : 0;
  assert.equal(depth(document), 8);
  for (const kind of ['\\"', "\\\\", "\\t", "\\u0007", "null", "true", "false", ".25", "-1.5", "東京", "é"]) assert.ok(VALUE_DOCUMENT.includes(kind), kind);
});

test("a list of cases is refused when it names one that is not a case", () => {
  assert.deepEqual(named("get,page-browser"), ["get", "page-browser"]);
  assert.throws(() => named("get,pages"), /no case "pages"/);
  assert.throws(() => named("toString"), /no case "toString"/);
});

test("Media and typed JSON answers have the specified bytes and media type", () => {
  for (const [name, body, type] of /** @type {const} */ ([["media", "ok", "application/octet-stream"], ["media-stream", "st", "application/octet-stream"], ["json", "42", "application/json"], ["rebuilt-json", "42", "application/json"]])) {
    const header = `Content-Type: ${type}\r\n`;
    assert.equal(unexpected(name, answer(body, header)), null);
    assert.match(String(unexpected(name, answer("no", header))), /body/);
    assert.match(String(unexpected(name, answer(body, "Content-Type: text/plain\r\n"))), /Content-Type/);
  }
});

test("the value case's answer is the record count as JSON, and nothing else", () => {
  const type = "Content-Type: application/json\r\n";
  assert.equal(unexpected("json-value", answer(String(VALUE_RECORDS), type)), null);
  for (const wrong of [String(VALUE_RECORDS - 1), String(VALUE_RECORDS + 1), "0", "35", `"${VALUE_RECORDS}"`, ""]) {
    assert.match(String(unexpected("json-value", answer(wrong, type))), /body/, wrong);
  }
  assert.match(String(unexpected("json-value", answer(String(VALUE_RECORDS), "Content-Type: text/plain\r\n"))), /Content-Type/);
});
test("each Media case rejects the other handler's answer", () => {
  for (const [name, other] of /** @type {const} */ ([["media", "media-stream"], ["media-stream", "media"]])) {
    const { body, type } = /** @type {typeof cases[string]} */ (cases[other]);
    assert.match(String(unexpected(name, answer(String(body), `Content-Type: ${type}\r\n`))), /body/);
  }
});

test("the screen must negotiate its listing, not return a fixed document or fixed JSON", () => {
  const json = '{"title":"Listing","data":{"name":"Ashen"}}';
  const doc = '<!DOCTYPE html><html lang="en"><head><title>Listing</title></head><body><main>Ashen</main></body></html>';
  const type = "Content-Type: application/json\r\n";
  const html = answer(doc, "Content-Type: text/html; charset=utf-8\r\n");
  assert.equal(screenDocument(8123).latin1Slice(), "GET /listing HTTP/1.1\r\nHost: localhost:8123\r\n\r\n");
  assert.equal(unexpectedScreenDocument(html), null);
  assert.match(String(unexpectedScreenDocument(answer(json, type))), /Content-Type/);
  assert.match(String(unexpectedScreenDocument(answer(json, "Content-Type: text/html; charset=utf-8\r\n"))), /body/);
  assert.equal(unexpected("screen-json", answer(json, type)), null);
  assert.match(String(unexpected("screen-json", html)), /Content-Type/);
  assert.match(String(unexpected("screen-json", answer(doc, type))), /body/);
  assert.match(String(unexpected("screen-json", answer(json.replace("Ashen", "Other"), type))), /body/);
  assert.match(String(unexpected("screen-json", answer(json, type, "201 Created"))), /not a 200/);
  for (const headers of ["", "content-type: text/plain\r\n", type + type.toLowerCase(), type + " extra\r\n"]) {
    assert.match(String(unexpected("screen-json", answer(json, headers))), /single Content-Type/);
  }
});

test("unencoded means no Content-Encoding field, and compressed means one zstd coding", () => {
  const plain = '{"title":"Listing","data":{"name":"Ashen"}}';
  const json = "Content-Type: application/json\r\n";
  const page = "<!DOCTYPE html><tr><td>119</td><td>A row of the page, about as long as a row of a listing is</td><td>833</td></tr></table></main></body></html>";
  const coded = zlib.zstdCompressSync(Buffer.from(page)).latin1Slice();
  const zstd = "Content-Encoding: zstd\r\n";
  assert.equal(unexpected("screen-json", answer(plain, json)), null);
  assert.equal(unexpected("page-browser", answer(coded, zstd)), null);
  for (const fields of ["Content-Encoding: gzip, br\r\n", "Content-Encoding:\t\r\n", zstd + zstd.toLowerCase(), zstd + " br\r\n", "Content-Encoding: zstd,br\r\n"]) {
    assert.match(String(unexpected("screen-json", answer(plain, json + fields))), /Content-Encoding/);
    assert.match(String(unexpected("page-browser", answer(coded, fields))), /Content-Encoding/);
  }
});

test("the planned JSON case requires a framed gzip response and the exact decoded rows", () => {
  const name = "json-compressed-own";
  const body = String(cases[name]?.body);
  const coding = "Content-Encoding: gzip\r\n";
  const fields = `Content-Type: application/json\r\nVary: accept-encoding\r\n${coding}`;
  const gzip = (/** @type {string} */ text) => zlib.gzipSync(Buffer.from(text)).latin1Slice();
  const br = (/** @type {string} */ text) => zlib.brotliCompressSync(Buffer.from(text)).latin1Slice();
  assert.equal(unexpected(name, answer(gzip(body), fields)), null);
  assert.match(String(unexpected(name, answer(gzip(body), fields.replace("Vary: accept-encoding\r\n", "")))), /Vary/);
  assert.match(String(unexpected(name, answer(body, fields.replace(coding, "")))), /Content-Encoding none, not gzip/);
  assert.match(String(unexpected(name, answer(gzip(body.replace('"marker":1', '"marker":0')), fields))), /not the body/);
  assert.match(String(unexpected(name, answer(body, fields))), /not a gzip body/);
  // gzip took the tie in #3226; Brotli is that change's earlier answer, not this case's.
  const brotli = fields.replace(coding, "Content-Encoding: br\r\n");
  assert.match(String(unexpected(name, answer(br(body), brotli))), /^Content-Encoding br, not gzip$/);
  // A build that predates the change is held to Brotli, chosen from its commit (release-differences.mjs).
  const before = { ...cases[name], encoding: /** @type {const} */ ("br") };
  assert.equal(unexpected(name, answer(br(body), brotli), before), null);
  assert.match(String(unexpected(name, answer(gzip(body), fields), before)), /^Content-Encoding gzip, not br$/);
  assert.match(String(unexpected(name, answer(body, brotli), before)), /not a br body/);
});

test("an answer is the case's only as a 200 with the case's body and encoding", () => {
  const row = (/** @type {number} */ n) => `<tr><td>${n}</td><td>A row of the page, about as long as a row of a listing is</td><td>${n * 7}</td></tr>`;
  const page = `<!DOCTYPE html><html lang="en"><head></head><body><main><h1>Items</h1><table>${row(118)}${row(119)}</table></main></body></html>`;
  const zstd = (/** @type {string} */ text) => zlib.zstdCompressSync(Buffer.from(text, "latin1")).latin1Slice();
  for (const [name, body] of Object.entries({
    get: "3",
    "get-log": "3",
    post: "23",
    "post-absolute": "23",
    "post-fields": "23",
    "post-api-key": "23",
    "post-coding": "23",
    "post-chunked": "123456789123456792",
    "post-chunked-own": "123456789123456792",
    "post-chunked-extensions": "123456789123456792",
    "post-chunked-extensions-own": "123456789123456792",
    unstaged: "3",
    pipeline: "ok",
    text: "ok",
    page,
    "get-browser": "3",
    "text-browser": "ok",
    "get-any": "3",
    "unstaged-any": "3",
    "get-any-last": "3",
    "unstaged-any-last": "3",
    "unstaged-any-name": "3",
    "unstaged-any-long": "3",
    "unstaged-any-encoded": "3",
    "unstaged-any-short": "3",
    "unstaged-subdomain": "3",
    "get-ip": "3",
    "get-ip-other": "3",
    "unstaged-fields": "3",
    "get-own": "3",
    "post-own": "23",
    "unstaged-own": "3",
    "pipeline-own": "ok",
    "get-browser-own": "3",
    "unstaged-any-long-own": "3",
    "get-handed-own": "3",
    "unstaged-any-long-split": "3",
    "unstaged-any-long-split-own": "3",
  })) {
    assert.equal(unexpected(name, answer(body)), null, name);
    assert.match(String(unexpected(name, answer(body, "", "404 Not Found"))), /^not a 200: HTTP\/1\.1 404 Not Found$/, name);
    assert.match(String(unexpected(name, answer(body, "", "2000 OK"))), /^not a 200/, name);
    assert.match(String(unexpected(name, answer(body, "Content-Encoding: zstd\r\n"))), /^Content-Encoding zstd, not none$/, name);
    assert.match(String(unexpected(name, answer(`${body} `))), /^not the body of /, name);
  }
  // The compressed page is the page once decompressed: not another page, not what only begins as zstd does.
  assert.equal(unexpected("page-public", answer(page, "Cache-Control: public, max-age=60\r\n")), null);
  assert.equal(unexpected("page-public", answer(page, "Cache-Control: public, max-age=60\r\naGe: 0\r\n")), "a kept public page (Age header)");
  for (const policy of ["", "Cache-Control: private, no-cache\r\n", "Cache-Control: public, max-age=60\r\nCache-Control: private\r\n"]) {
    assert.match(String(unexpected("page-public", answer(page, policy))), /Cache-Control/);
  }
  const failed = '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Error</title></head><body><main><p>error</p></main></body></html>';
  for (const name of ["error-page", "error-page-private", "error-page-relayed"]) {
    const sent = (fields) => unexpected(name, answer(failed, `content-type: text/html; charset=utf-8\r\n${fields}`, "500 Internal Server Error"));
    assert.equal(sent("cache-control: private, no-cache\r\n"), null, name);
    for (const fields of ["", "cache-control: public, max-age=60\r\n", "cache-control: private\r\n", "cache-control: private, no-cache\r\ncache-control: private, no-cache\r\n"]) {
      assert.equal(sent(fields), "wrong Cache-Control", `${name}: ${fields}`);
    }
  }
  assert.equal(unexpected("page-browser", answer(zstd(page), "content-encoding: zstd\r\n")), null);
  assert.equal(unexpected("page-browser-own", answer(zstd(page), "content-encoding: zstd\r\n")), null);
  assert.match(String(unexpected("page-browser-own", answer(page))), /^Content-Encoding none, not zstd$/);
  assert.match(String(unexpected("page-browser", answer(zstd(page)))), /^Content-Encoding none, not zstd$/);
  assert.match(String(unexpected("page-browser", answer(zstd(page), "content-encoding: br\r\n"))), /^Content-Encoding br, not zstd$/);
  assert.match(String(unexpected("page-browser", answer(page, "content-encoding: zstd\r\n"))), /^not a zstd body: /);
  assert.match(String(unexpected("page-browser", answer("\x28\xb5\x2f\xfd\x00\x58", "content-encoding: zstd\r\n"))), /^not a zstd body: /);
  assert.match(String(unexpected("page-browser", answer(zstd(page.replace(row(119), "")), "content-encoding: zstd\r\n"))), /^not the body of page-browser: "<!DOCTYPE html>/);
  // The sum, not a digit of it, and the page to its last row.
  assert.match(String(unexpected("post", answer("3"))), /^not the body of post: "3"$/);
  assert.match(String(unexpected("page", answer(page.replace(row(119), "")))), /^not the body of page/);
  assert.match(String(unexpected("page", answer(`<html>${page}`))), /^not the body of page/);
});
