// answers.mjs on its own: the one request turns.sh's and verify.sh's checks send, captured by
// curl into files created new, an answer of another status refused, each answer taken from the
// bytes curl wrote alone, its header lines compared as they are (whitespace and every line), the
// difference the system diff's, every file created new (a link put in its place first refused),
// the handoff the trend and verify.sh read a comparison by, and a recorded turn's perf and wrk
// output. The handoff and the turns on every platform; the captures on Linux, with curl, diff
// and timeout, and servers of its own.
import assert from "node:assert/strict";
import { execFile, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createServer as tcp } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { cases } from "../request-cost/requests.mjs";
import * as legacy from "./legacy.mjs";
import { capture, checkedVerdict, compare, comparisonBytes, create, handoff, Refusal, replayStarts, sha256, turn } from "./answers.mjs";
import { finalBlock, problems as maskProblems, starts, stated } from "./mask.mjs";
import { problems } from "./plan.mjs";
import { checkScript, headerBytes, maskBytes, readBatch, requestProblems, requestScript, wireBytes, wireProof } from "./request.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const tmp = realpathSync(mkdtempSync(join(tmpdir(), "placement-answers-")));
after(() => rmSync(tmp, { recursive: true, force: true }));
let made = 0;
const fresh = () => { const d = join(tmp, `a-${++made}`); mkdirSync(d); return d; };
const LINUX = { skip: process.platform === "linux" && spawnSync("sh", ["-c", "command -v curl && command -v diff && command -v timeout"]).status === 0 ? false : "needs Linux with curl, diff and timeout" };

test("planned GET preflight refuses mismatched effective inputs and returns only the verified headers", () => {
  const d = fresh(), plan = join(d, "plan.json"), script = join(d, "request.lua"), headers = join(d, "headers.txt"), mask = join(d, "mask.json");
  const goodHeaders = "Accept: text/plain\nX-Probe: exact\\value\n", goodMask = '[{"header":"x-nonce"}]\n';
  const args = [plan, "plain", script, "200", "/page?view=small", headers, mask];
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "plain", status: 200, request: {
    path: args[4], headers: goodHeaders.trimEnd().split("\n"),
  }, mask: JSON.parse(goodMask) }] }));
  writeFileSync(script, requestScript({ path: args[4], headers: [] }));
  writeFileSync(headers, goodHeaders);
  writeFileSync(mask, goodMask);
  const run = (argv = args) => spawnSync(process.execPath, [join(here, "answers.mjs"), "wire", "control", ...argv], { encoding: "utf8" });
  const refuse = (field, argv) => {
    const r = run(argv);
    assert.equal(r.status, 1, r.stderr);
    assert.equal(r.stdout, "");
    assert.match(r.stderr, new RegExp(`effective GET ${field} differ`));
  };
  const yes = run();
  assert.equal(yes.status, 0, yes.stderr);
  assert.equal(yes.stdout, goodHeaders);
  refuse("path", args.with(4, "/elsewhere"));
  refuse("status", args.with(3, "418"));
  writeFileSync(headers, goodHeaders.trimEnd().split("\n").reverse().join("\n") + "\n");
  refuse("headers");
  writeFileSync(headers, goodHeaders);
  writeFileSync(mask, "[]\n");
  refuse("mask");
});

/** A server on a port of its own: answer(q, s) answers each request. Resolves to { port, asked, close }. */
async function serving(answer) {
  const asked = [];
  const s = createServer((q, r) => { asked.push({ url: q.url, names: q.rawHeaders.filter((_, i) => i % 2 === 0) }); answer(q, r); });
  await new Promise((done) => s.listen(0, "127.0.0.1", done));
  return { port: s.address().port, asked, close: () => new Promise((done) => { s.closeAllConnections(); s.close(done); }) };
}
/** A server that answers every request with exactly the bytes of head (its status and header lines, CRLF each) and body. */
async function raw(head, body = "aaaa") {
  return responding(head + `content-length: ${body.length}\r\nconnection: close\r\n\r\n${body}`);
}
async function responding(bytes) {
  const s = tcp((c) => { let got = Buffer.alloc(0); c.on("data", (d) => { got = Buffer.concat([got, d]); if (got.includes("\r\n\r\n")) c.end(bytes, "latin1"); }); c.on("error", () => {}); });
  await new Promise((done) => s.listen(0, "127.0.0.1", done));
  return { port: s.address().port, close: () => new Promise((done) => s.close(done)) };
}
const plain = (body, more = {}) => (q, s) => { s.setHeader("content-type", "text/plain"); for (const [k, v] of Object.entries(more)) s.setHeader(k, v); s.end(body); };
const refused = (p, word) => p.then(() => assert.fail(`not refused (${word})`), (e) => { assert.ok(e instanceof Refusal, e?.stack); assert.ok(e.message.includes(word), e.message); });
const compared = (ports, more = {}) => compare({ dir: fresh(), ports, path: "/page", lines: [], status: 200, mask: [], say: () => {}, ...more });

const POST = { method: "POST", path: "/root/../page?x=1", headers: ["Content-Type: text/plain"], body: "é\0", batch: 3 };

const firstKey = "0123456789abcdef", nextKey = "fedcba9876543210";
const placeholder = "{corten-shell-1}", zeros = "0000000000000000";
const masked = (raw, mask) => comparisonBytes(raw, Buffer.alloc(0), mask).headers;
const meta = (key) => `<meta name="corten-shell" content="${key}">`;
const document = (key) => `<html><head>${meta(key)}</head><body></body></html>`;
const shell = (key) => `Corten-Shell:\t${key} \r\n`;
const reply = (fields, bytes) => {
  const { headers, body } = comparisonBytes(Buffer.from(`HTTP/1.1 200 OK\r\n${fields}\r\n`), Buffer.from(bytes, "latin1"), []);
  return { headers, body };
};

test("only the final shell key and its matching meta value compare alike across builds", () => {
  const page = (key) => reply(shell(key), `\xff${document(key)}\0`);
  const a = page(firstKey);
  assert.deepEqual(a, page(nextKey));
  assert.equal(a.headers.toString(), `HTTP/1.1 200 OK\nCorten-Shell:\t${placeholder} \n\n`);
  assert.deepEqual(a.body, Buffer.from(`\xff${document(placeholder)}\0`, "latin1"));
  assert.notDeepEqual(a, reply(shell(firstKey).replace("\t", " "), `\xff${document(firstKey)}\0`));
  assert.notDeepEqual(a, reply(shell(firstKey), `\xfe${document(firstKey)}\0`));
  assert.deepEqual(reply(shell(firstKey), firstKey), reply(shell(nextKey), firstKey));
  assert.notDeepEqual(reply(shell(firstKey), firstKey), reply(shell(nextKey), nextKey));
  assert.deepEqual(reply("", "\xff\0"), { headers: Buffer.from("HTTP/1.1 200 OK\n\n"), body: Buffer.from([255, 0]) });
  const raw = Buffer.from(`HTTP/1.1 103 Early Hints\r\n${shell(firstKey)}\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n${shell(nextKey)}\r\n${shell(firstKey)}`);
  const { headers } = comparisonBytes(raw, Buffer.from(document(nextKey)), []);
  assert.equal(headers.toString(), raw.toString().replaceAll("\r", "").replace(nextKey, placeholder));
});

test("a literal zero tag cannot stand for either answer's key or swap places with it", () => {
  assert.deepEqual(reply(shell(zeros), meta(zeros)), reply(shell(firstKey), meta(firstKey)));
  assert.notDeepEqual(reply(shell(firstKey), meta(firstKey)), reply(shell(nextKey), meta(zeros)));
  assert.notDeepEqual(reply(shell(firstKey), meta(zeros)), reply(shell(nextKey), meta(nextKey)));
  assert.notDeepEqual(reply(shell(firstKey), meta(firstKey) + meta(zeros)), reply(shell(nextKey), meta(zeros) + meta(nextKey)));
});

test("the reserved shell placeholder is refused anywhere in the raw final block or body", () => {
  assert.equal(placeholder.length, 16);
  for (const header of ["", shell(firstKey)]) {
    assert.throws(() => reply(header, `before${placeholder}after`), /reserved.*placeholder/);
    assert.throws(() => reply(header, meta(placeholder)), /reserved.*placeholder/);
    assert.throws(() => reply(header + `Date: ${placeholder}\r\n`, ""), /reserved.*placeholder/);
  }
  const raw = `HTTP/1.1 103 Early Hints\r\nX: ${placeholder}\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nX: ${placeholder}\r\n`;
  assert.equal(masked(Buffer.from(raw), []).toString(), raw.replaceAll("\r", ""));
});

test("a duplicate or malformed final shell header refuses the answer", () => {
  assert.match(maskProblems([{ header: "Corten-Shell" }]).join("; "), /corten-shell/);
  for (const bad of ["", firstKey.slice(1), firstKey + "0", firstKey.toUpperCase(), "g".repeat(16)]) {
    assert.throws(() => reply(shell(bad), ""), /corten-shell/);
  }
  assert.throws(() => reply(shell(firstKey) + shell(firstKey).toLowerCase(), meta(firstKey)), /corten-shell/);
  for (const space of [" ", "\t"]) assert.throws(() => reply(shell(firstKey) + space + "extra\r\n", ""), /folded header/);
});

test("only exact copies of the answer's own shell tag change, regardless of surrounding bytes", () => {
  const copies = (key) => `<script>const x = "</head>"</script>${meta(key)}<template>${meta(key)}</template>`;
  assert.deepEqual(reply(shell(firstKey), copies(firstKey)), reply(shell(nextKey), copies(nextKey)));
  assert.equal(reply(shell(firstKey), copies(firstKey)).body.toString(), copies(placeholder));
  for (const body of ["<!-- <head> -->", "<!doctype html><html><body>", meta(nextKey),
    meta(firstKey).replace("content=", "value="), meta(firstKey).replaceAll('"', "'")]) {
    assert.equal(reply(shell(firstKey), body).body.toString(), body);
  }
  assert.equal(reply("", document(firstKey)).body.toString(), document(firstKey));
});

test("moving, adding, dropping or mismatching a shell tag on one side still differs", () => {
  const a = reply(shell(firstKey), document(firstKey)), tag = meta(nextKey);
  for (const body of [
    `<html><head></head><body>${tag}</body></html>`,
    document(nextKey).replace(tag, tag + tag),
    document(nextKey).replace(tag, ""),
    document(firstKey),
  ]) assert.notDeepEqual(a, reply(shell(nextKey), body), body);
});

test("A cannot change its shell key between requests even when its meta tag agrees", LINUX, async (t) => {
  let count = 0;
  const a = await serving((q, s) => {
    const key = count++ ? nextKey : firstKey;
    plain(document(key), { "corten-shell": key })(q, s);
  });
  const b = await serving(plain(document(nextKey), { "corten-shell": nextKey }));
  t.after(a.close);
  t.after(b.close);
  const dir = fresh();
  await refused(compared([a.port, b.port], { dir }), "corten-shell");
  assert.equal(count, 2);
  assert.equal(existsSync(join(dir, "handoff.json")), false);
});

test("A cannot change its raw body to a literal zero tag under the same header", LINUX, async (t) => {
  let count = 0;
  const a = await serving((q, s) => {
    plain(document(count++ ? zeros : firstKey), { "corten-shell": firstKey })(q, s);
  });
  t.after(a.close);
  await refused(compared([a.port, a.port]), "differ in their bodies");
});

test("only different executable digests allow different shell keys for GET or a declared batch", LINUX, async (t) => {
  const servers = await Promise.all([firstKey, nextKey].map(key => serving(plain(document(key), { "corten-shell": key }))));
  for (const server of servers) t.after(server.close);
  for (const request of [null, { path: "/page", headers: [], batch: 2 }]) {
    const dir = fresh(), ports = servers.map(s => s.port);
    const a = sha256("first"), b = sha256("second");
    for (const binaries of [[a, a], undefined]) {
      const raw = fresh();
      assert.equal((await compared(ports, { dir: raw, request, binaries })).outcome, "differ");
      const diff = readFileSync(join(raw, "diff.txt"), "utf8");
      assert.ok(diff.includes(firstKey) && diff.includes(nextKey) && diff.includes("bodies differ:"));
      const bytes = document(firstKey);
      assert.ok(diff.includes(sha256(request ? `${bytes.length}\n${bytes}`.repeat(2) : bytes)));
    }
    const result = await compared(ports, { dir, request, binaries: [a, b] });
    assert.equal(result.outcome, "same");
    writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
    const replay = () => checkedVerdict(dir, `turns: plain: handoff sha256 ${result.seal}\n`,
      "turns: plain", ["same"], request && wireProof(request), { status: 200, binaries: [a, b] });
    assert.equal(replay().outcome, "same");
    writeFileSync(join(dir, request ? "A-again.2.body" : "A-again.body"), document(nextKey));
    assert.throws(replay, /repeat seal/);
    const body = document(placeholder), bytes = request ? `${body.length}\n${body}`.repeat(2) : body;
    const digest = sha256(bytes).slice(0, 16);
    assert.equal(readFileSync(join(dir, "bodies.txt"), "utf8"), `body ${bytes.length} bytes as received, sha256 ${digest} A and ${digest} B\n`);
    const same = fresh();
    assert.equal((await compared([ports[0], ports[0]], { dir: same, request, binaries: [a, a] })).outcome, "same");
    assert.ok(readFileSync(join(same, "A.headers")).includes(firstKey));
    assert.deepEqual(readFileSync(join(same, "bodies.txt")), readFileSync(join(dir, "bodies.txt")));
    assert.equal(readFileSync(join(dir, request ? "B.2.body" : "B.body"), "utf8"), document(nextKey));
    assert.ok(readFileSync(join(dir, request ? "B.2.raw-headers" : "B.raw-headers")).includes(nextKey));
  }
});

test("only a well-formed final header value can be hidden by the mask", () => {
  const head = (age, extra = "") => `HTTP/1.1 200 OK\r\nAge:\t${age} \r\n${extra}\r\n`;
  const one = head(1), two = head(2);
  const plain = [{ header: "age" }], ranged = [{ header: "age", range: [0, 3] }];
  for (const mask of [plain, ranged]) {
    const hide = (raw) => masked(Buffer.from(raw, "latin1"), mask);
    assert.deepEqual(starts(mask, one, two), []);
    assert.deepEqual(stated(mask, one), []);
    assert.deepEqual(hide(one), hide(two));
    for (const byte of ["\r", "\x00", "\x7f"]) {
      const malformed = head(2, `aGe: a${byte}b\r\n`);
      assert.match(starts(mask, one, malformed).join(), /malformed|CRLF/);
      assert.match(stated(mask, malformed).join(), /malformed|CRLF/);
      assert.throws(() => hide(malformed), /malformed|CRLF/);
    }
    const elsewhere = `HTTP/1.1 103 Early Hints\r\nAge: a\rb\r\n\r\n${one}Age: c\rd\r\n`;
    assert.match(stated(mask, elsewhere).join(), /CRLF/);
    assert.throws(() => hide(elsewhere), /CRLF/);
  }
});
const CHUNKED = { ...POST, chunked: [1, 2] };
const frame = (body, { status = "200 OK", age = 2 } = {}) =>
  Buffer.concat([Buffer.from(`HTTP/1.1 ${status}\r\nContent-Length: ${Buffer.byteLength(body)}\r\nAge: ${age}\r\n\r\n`), Buffer.from(body)]);

// No reply is released before all requests arrive on the same socket. wrk may
// send many batches on it, but the fixture never waits for another connection.
async function batchServer(t, respond, request = POST) {
  const requests = [], sockets = new Set();
  const server = tcp((socket) => {
    sockets.add(socket);
    socket.on("error", () => {});
    socket.on("close", () => sockets.delete(socket));
    let pending = Buffer.alloc(0);
    const length = wireBytes(request, server.address().port).length;
    socket.on("data", (d) => {
      pending = Buffer.concat([pending, d]);
      while (pending.length >= length) {
        requests.push(pending.subarray(0, length));
        pending = pending.subarray(length);
        respond(socket);
      }
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  t.after(() => new Promise((done) => { for (const s of sockets) s.destroy(); server.close(done); }));
  return { port: server.address().port, requests };
}

test("HTTP/1.0 declarative POST replies work at capture and replay", LINUX, async t => {
  const head = "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\n";
  const server = await batchServer(t, socket => socket.end((head + "ok").repeat(POST.batch)));
  const dir = fresh(), ports = [server.port, server.port];
  const { seal } = await compare({ dir, ports, request: POST, status: 200, mask: [] });
  writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
  const replay = () => checkedVerdict(dir, "turns: post: handoff sha256 " + seal + "\n",
    "turns: post", ["same"], wireProof(POST), { status: 200 });
  assert.equal(replay().outcome, "same");
  const slot = join(dir, "A-again.2.raw-headers");
  writeFileSync(slot, head.replace("Content-Length", shell(firstKey) + "Content-Length"));
  assert.throws(replay, /corten-shell/);
  writeFileSync(slot, head.replace("2\r\n", "3\r\n"));
  assert.throws(replay, /Content-Length/);
});

test("wire batches refuse folded shell fields", async t => {
  for (const space of [" ", "\t"]) {
    const head = `HTTP/1.1 200 OK\r\n${shell(firstKey)}${space}extra\r\nContent-Length: 0\r\n\r\n`;
    const s = await batchServer(t, socket => socket.end(head.repeat(POST.batch)));
    await refused(compared([s.port, s.port], { request: POST }), "folded header");
  }
});

for (const wire of [true, false]) test("a single planned start checks its final Age before sealing: " + (wire ? "wire" : "GET"), wire ? {} : LINUX, async t => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua");
  const request = wire ? POST : { path: "/", headers: [] };
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "age", request, status: 200, mask: [{ header: "Age", range: [1, 3] }] }] }));
  writeFileSync(script, requestScript(request));
  const bad = frame("ok", { age: 4 });
  const server = wire ? await batchServer(t, socket => socket.end(Buffer.concat([frame("ok"), frame("ok"), bad])))
    : await responding(bad.toString());
  if (!wire) t.after(server.close);
  const args = [join(here, "answers.mjs"), wire ? "start-wire" : "start-get", "verify", String(server.port), plan, "age", script, join(dir, "start")];
  const result = await new Promise(done => execFile(process.execPath, args, (e, out, err) => done({ status: e?.code ?? 0, out, err })));
  assert.deepEqual([result.status, result.out], [1, ""]);
  assert.match(result.err, /not a number from 1 to 3/);
});

test("the wire mask proof rejects a changing shell key within one start, at capture and replay", async (t) => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua"), prefix = join(dir, "start");
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "post", request: POST, status: 200, mask: [] }] }));
  writeFileSync(script, requestScript(POST));
  const heads = [firstKey, firstKey, nextKey].map(key => `HTTP/1.1 200 OK\r\n${shell(key)}Content-Length: 0\r\n\r\n`);
  const server = await batchServer(t, socket => socket.end(heads.join("")));
  const cli = join(here, "answers.mjs");
  const start = [cli, "start-wire", "verify", String(server.port), plan, "post", script, prefix];
  const captured = await new Promise(done => execFile(process.execPath, start, (e, out, err) => done({ status: e?.code ?? 0, err })));
  assert.equal(captured.status, 1);
  assert.match(captured.err, /corten-shell/);
  const manifest = JSON.stringify(heads.map(h => [Buffer.from(h).toString("base64"), sha256("")])) + "\n";
  writeFileSync(`${prefix}.headers.json`, manifest);
  const slot = [prefix, sha256(manifest)];
  const replay = spawnSync(process.execPath, [cli, "starts-wire", "verify", plan, "post", script, ...slot, ...slot], { encoding: "utf8" });
  assert.equal(replay.status, 1);
  assert.match(replay.stderr, /corten-shell/);
});

test("the two wire starts must agree on raw bodies at each slot, not across slots", async (t) => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua"), cli = join(here, "answers.mjs");
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "post", request: POST, status: 200, mask: [] }] }));
  writeFileSync(script, requestScript(POST));
  const start = async (name, key, tag) => {
    const prefix = join(dir, name);
    const wire = ["one", "two", meta(tag)].map(b => `HTTP/1.1 200 OK\r\n${key ? shell(key) : ""}Content-Length: ${b.length}\r\n\r\n${b}`).join("");
    const s = await batchServer(t, socket => socket.end(wire));
    const args = [cli, "start-wire", "verify", String(s.port), plan, "post", script, prefix];
    const sum = await new Promise((resolve, reject) => execFile(process.execPath, args, (e, out) => e ? reject(e) : resolve(out.trim())));
    return [prefix, sum];
  };
  const a = await start("a", firstKey, firstKey), b = await start("b", firstKey, firstKey);
  const check = other => spawnSync(process.execPath, [cli, "starts-wire", "verify", plan, "post", script, ...a, ...other], { encoding: "utf8" });
  assert.equal(check(b).status, 0);
  for (const [name, key, tag, reason] of [
    ["body", firstKey, nextKey, /reply 3: .*bodies/],
    ["both", nextKey, nextKey, /corten-shell/],
    ["key", nextKey, firstKey, /corten-shell/],
    ["absent", null, firstKey, /corten-shell/],
  ]) {
    const changed = check(await start(name, key, tag));
    assert.equal(changed.status, 1);
    assert.match(changed.stderr, reason);
  }
  for (const [prefix] of [a, b]) writeFileSync(`${prefix}.2.body`, "new");
  assert.match(check(b).stderr, /ordered.*captures/);
});

test("a POST batch sends the declared target, headers and byte-counted body before any reply", async (t) => {
  const s = await batchServer(t, (socket) => {
    const [a, b, c] = ["first", "second", "third"].map((x) => frame(x));
    socket.write(a.subarray(0, 12));
    socket.end(Buffer.concat([a.subarray(12), b, c]));
  });
  const replies = await readBatch(s.port, POST, 1500);
  const one = Buffer.from(`POST /root/../page?x=1 HTTP/1.1\r\nHost: 127.0.0.1:${s.port}\r\nContent-Type: text/plain\r\nContent-Length: 3\r\n\r\né\0`);
  assert.deepEqual(s.requests, [Buffer.concat([one, one, one])]);
  assert.deepEqual(replies.map((r) => r.body.toString()), ["first", "second", "third"]);
});

test("the verifier sends chunked batches with sizes in UTF-8 bytes and still reads length-framed replies", async (t) => {
  const s = await batchServer(t, (socket) => socket.end(Buffer.concat([frame("1"), frame("2"), frame("3")])), CHUNKED);
  const one = `POST /root/../page?x=1 HTTP/1.1\r\nHost: 127.0.0.1:${s.port}\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n\xc3\r\n2\r\n\xa9\0\r\n0\r\n\r\n`;
  const replies = await readBatch(s.port, CHUNKED, 1500);
  assert.deepEqual(s.requests, [Buffer.from(one.repeat(3), "latin1")]);
  assert.deepEqual(replies.map((r) => r.body.toString()), ["1", "2", "3"]);
});

test("a declared chunked request matches the request-cost case on both switch settings", () => {
  const port = 8123;
  const request = {
    method: "POST", path: "/baseline11?a=1&b=2", headers: [`Host: localhost:${port}`, "Content-Type: text/plain"],
    body: "123456789123456789", chunked: Array(18).fill(1),
  };
  for (const name of ["post-chunked", "post-chunked-own"]) assert.deepEqual(wireBytes(request, port), cases[name].request(port), name);
});

test("a standalone POST and a 16-deep GET can be declared independently", async (t) => {
  const post = { path: "/post", headers: ["Host: example.test"], method: "POST", body: "ok" };
  const postServer = await batchServer(t, (socket) => socket.end(frame("posted")), post);
  assert.equal((await readBatch(postServer.port, post, 1500))[0].body.toString(), "posted");
  assert.equal(postServer.requests[0].toString(), "POST /post HTTP/1.1\r\nHost: example.test\r\nContent-Length: 2\r\n\r\nok");
  const get = { path: "/deep", headers: [], batch: 16 };
  const bodies = Array.from({ length: 16 }, (_, i) => String(i + 1));
  const getServer = await batchServer(t, (socket) => socket.end(Buffer.concat(bodies.map((b) => frame(b)))), get);
  assert.deepEqual((await readBatch(getServer.port, get, 1500)).map((r) => r.body.toString()), bodies);
  assert.equal(getServer.requests[0].toString(), `GET /deep HTTP/1.1\r\nHost: 127.0.0.1:${getServer.port}\r\n\r\n`.repeat(16));
});

test("a next GET alternates with the request in each write, and every reply of the pairs is read in order", async (t) => {
  const pair = { path: "/api/json", headers: ["Accept: */*"], batch: 2, next: { path: "/page", headers: ["Host: example.test"] } };
  const bodies = ["a1", "b1", "a2", "b2"];
  const s = await batchServer(t, (socket) => socket.end(Buffer.concat(bodies.map((b) => frame(b)))), pair);
  assert.deepEqual((await readBatch(s.port, pair, 1500)).map((r) => r.body.toString()), bodies);
  const one = `GET /api/json HTTP/1.1\r\nHost: 127.0.0.1:${s.port}\r\nAccept: */*\r\n\r\nGET /page HTTP/1.1\r\nHost: example.test\r\n\r\n`;
  assert.equal(s.requests[0].toString(), one.repeat(2));
  assert.equal(wireProof(pair).replies, 4);
  assert.equal(wireProof({ path: "/api/json", headers: [], next: { path: "/page", headers: [] } }).replies, 2);
  // The script wrk sends writes the same bytes as the check.
  const lua = requestScript(pair).toString();
  assert.match(lua, /local batch = \("GET \/api\/json HTTP\/1\.1\\013\\010Host: 127\.0\.0\.1:" \.\. assert\(os\.getenv\("PLACEMENT_REQUEST_PORT"\)\) \.\. "\\013\\010Accept: \*\/\*\\013\\010\\013\\010" \.\. "GET \/page HTTP\/1\.1\\013\\010" \.\. "Host: example\.test\\013\\010\\013\\010"\):rep\(2\)/);
});

test("a next GET is declared as a path and headers alone, never with a counted status", () => {
  const base = { path: "/api/json", headers: [] };
  for (const [next, extra, reason] of [
    [{ path: "/page", headers: [], method: "POST" }, {}, /request\.next: \{ path, headers \}/],
    [[], {}, /request\.next: \{ path, headers \}/],
    [{ path: "page", headers: [] }, {}, /request\.next: request\.path/],
    [{ path: "/page", headers: ["Content-Length: 0"] }, {}, /request\.next\.headers: at most one Host/],
    [{ path: "/page", headers: ["Host: a", "Host: b"] }, {}, /request\.next\.headers: at most one Host/],
    [{ path: "/page", headers: [] }, { countStatus: 404 }, /requires one request per write/],
  ]) assert.match(requestProblems({ ...base, ...extra, next }).join("; "), reason, JSON.stringify(next));
  assert.deepEqual(requestProblems({ ...base, batch: 16, next: { path: "/page", headers: ["Accept: text/html"] } }), []);
});

test("a batch with a missing, truncated, or unsupported reply cannot pass", async (t) => {
  for (const [last, reason] of [
    [Buffer.alloc(0), /closed after 2 of 3/],
    [frame("last").subarray(0, -1), /closed after 2 of 3/],
    [Buffer.from("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nx\r\n0\r\n\r\n"), /must have Content-Length/],
  ]) {
    const s = await batchServer(t, (socket) => socket.end(Buffer.concat([frame("first"), frame("second"), last])));
    await assert.rejects(readBatch(s.port, POST, 1500), reason);
  }
});

test("declarative captures refuse no-content statuses at admission and when returned", async (t) => {
  const unused = await batchServer(t, (socket) => socket.end());
  for (const status of [100, 101, 103, 204, 205, 304])
    await refused(compared([unused.port, unused.port], { request: POST, status }), "needs a final status that allows content");
  assert.deepEqual(unused.requests, []);

  const get = { path: "/cached", headers: [], batch: 1 };
  const switched = await batchServer(t, socket => socket.end("HTTP/1.1 101 Switching Protocols\r\nContent-Length: 0\r\n\r\n"), get);
  await assert.rejects(readBatch(switched.port, get, 1500), /switch/);
  const cached = await batchServer(t, (socket) => socket.end("HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\n\r\n"), get);
  await assert.rejects(readBatch(cached.port, get, 1500), /status allows content/);
  assert.equal(cached.requests.length, 1);
});

test("expected differences and masks still bind every slot, including a reversed pair and the last reply", LINUX, async (t) => {
  const serve = (bodies, details = []) => batchServer(t, (socket) => socket.end(Buffer.concat(bodies.map((x, i) => frame(x, details[i])))));
  const a = await serve(["same", "one", "two"]), b = await serve(["same", "two", "one"], [{ age: 3 }, { age: 3 }, { age: 3 }]);
  const mask = [{ header: "Age", range: [1, 4] }], dir = fresh();
  const difference = await compared([a.port, b.port], { dir, request: POST, mask });
  assert.equal(difference.outcome, "differ");
  const log = `turns: plain: handoff sha256 ${difference.seal}\n`, proof = wireProof(POST);
  assert.match(handoff(dir, log, "turns: plain", ["differ"]), /did not seal the declared wire request/);
  assert.match(handoff(dir, log, "turns: plain", ["differ"], { ...proof, replies: 1 }), /did not seal the declared wire request/);
  const { diff: expect } = handoff(dir, log, "turns: plain", ["differ"], proof, { mask });
  assert.equal(expect.toString(), `bodies differ: 16 and 16 bytes, sha256 ${sha256("4\nsame3\none3\ntwo")} and ${sha256("4\nsame3\ntwo3\none")}\n`);
  assert.equal(readFileSync(join(dir, "B.3.body"), "utf8"), "one");
  assert.equal((await compared([a.port, b.port], { request: POST, mask, expect })).outcome, "expected");
  const changed = await serve(["same", "two", "new"]);
  await refused(compared([a.port, changed.port], { request: POST, mask, expect }), "other than as the plan's expected difference says");
  const badStatus = await serve(["same", "one", "two"], [{}, {}, { status: "500 Failed" }]);
  await refused(compared([a.port, badStatus.port], { request: POST, mask }), "B reply 3");
  const badAge = await serve(["same", "one", "two"], [{}, {}, { age: 5 }]);
  await refused(compared([a.port, badAge.port], { request: POST, mask }), "B reply 3");
  const same = await compared([a.port, a.port], { request: POST, mask });
  assert.equal(same.outcome, "same");
});

const PAIRS = { path: "/api/json", headers: [], batch: 2, next: { path: "/page", headers: ["Accept: text/html"] } };
for (const [framing, request] of [["length-framed POST", POST], ["chunked POST", CHUNKED], ["alternating GET", PAIRS]]) {
  test(`real wrk sends exactly the generated ${framing} batch bytes on loopback`, { skip: !process.env.PLACEMENT_TEST_WRK }, async (t) => {
    const replies = Array.from({ length: wireProof(request).replies }, (_, i) => frame(String(i + 1)));
    const s = await batchServer(t, (socket) => socket.write(Buffer.concat(replies)), request);
    const script = join(fresh(), "request.lua");
    writeFileSync(script, requestScript(request));
    const { stdout } = await new Promise((resolve, reject) => execFile(process.env.PLACEMENT_TEST_WRK,
      ["-t1", "-c1", "-d1s", "-s", script, `http://127.0.0.1:${s.port}${request.path}`],
      { env: { ...process.env, PLACEMENT_REQUEST_PORT: String(s.port) }, timeout: 5000 },
      (error, stdout, stderr) => error ? reject(new Error(`${error.message}\n${stdout}\n${stderr}`)) : resolve({ stdout })));
    assert.match(stdout, /^RESULT [1-9]\d* 0 0 0 0 0$/m);
    assert.ok(s.requests.length > 1);
    assert.ok(s.requests.every((r) => r.equals(wireBytes(request, s.port))));
  });
}

test("the one request: Host and the plan's header lines alone, none of curl's own (no User-Agent or Accept), and the answer as curl wrote it", LINUX, async (t) => {
  const s = await serving(plain("aaaa", { "x-one": "1" }));
  t.after(s.close);
  const dir = fresh(), bare = await capture(s.port, "/page", [], join(dir, "bare"));
  const given = await capture(s.port, "/page?x=1", ["X-Plan: 1", "User-Agent: the plan's"], join(dir, "given"));
  assert.deepEqual(s.asked.map((a) => [a.url, a.names.map((n) => n.toLowerCase()).sort().join(",")]), [["/page", "host"], ["/page?x=1", "host,user-agent,x-plan"]]);
  assert.equal(bare.body.toString(), "aaaa");
  assert.match(bare.raw.toString("latin1"), /^HTTP\/1\.1 200 OK\r\n[^]*x-one: 1\r\n[^]*\r\n\r\n$/i);
  // The files curl wrote are the bytes returned.
  assert.deepEqual([readFileSync(join(dir, "bare.raw-headers")), readFileSync(join(dir, "bare.body"))], [bare.raw, bare.body]);
  assert.equal(given.body.toString(), "aaaa");
});

test("the one request goes to the path as written: curl globs nothing, so /{a,b} or /p[1-2] is one request, not two whose bodies are joined", LINUX, async (t) => {
  const s = await serving((q, r) => plain(`<${q.url}>`)(q, r));
  t.after(s.close);
  for (const path of ["/{a,b}", "/p[1-2]"]) {
    s.asked.length = 0;
    const r = await capture(s.port, path, [], join(fresh(), "x"));
    assert.deepEqual(s.asked.map((a) => a.url), [path], path);
    assert.equal(r.body.toString(), `<${path}>`);
  }
});

test("the one request's target is the plan's path byte for byte: curl removes no dot segment, so /root/../target is asked for as that, not as /target", LINUX, async (t) => {
  const s = await serving((q, r) => plain(`<${q.url}>`)(q, r));
  t.after(s.close);
  for (const path of ["/root/../target", "/a/./b", "/a/b/..", "/.."]) {
    s.asked.length = 0;
    const r = await capture(s.port, path, [], join(fresh(), "x"));
    assert.deepEqual(s.asked.map((a) => a.url), [path], path);
    assert.equal(r.body.toString(), `<${path}>`);
  }
  // Two servers that answer alike at /target and differently at the target the plan names: had
  // curl asked both for /target, the comparison would have sealed "same".
  const at = (body) => (q, r) => plain(q.url === "/target" ? "same" : body)(q, r);
  const a = await serving(at("aaaa")), b = await serving(at("bbbb"));
  t.after(a.close);
  t.after(b.close);
  const dir = fresh(), r = await compare({ dir, ports: [a.port, b.port], path: "/root/../target", lines: [], status: 200, mask: [], say: () => {} });
  assert.equal(r.outcome, "differ");
  assert.deepEqual([...a.asked, ...b.asked].map((x) => x.url), Array(3).fill("/root/../target"));
  assert.ok(readFileSync(join(dir, "diff.txt"), "latin1").endsWith(`sha256 ${sha256("aaaa")} and ${sha256("bbbb")}\n`));
});

test("a path curl would still rewrite, one with a fragment, is refused before any request", LINUX, async (t) => {
  const s = await serving(plain("aaaa"));
  t.after(s.close);
  const dir = fresh();
  await refused(capture(s.port, "/page#top", [], join(dir, "x")), "with no fragment (#)");
  assert.deepEqual(s.asked, []);
  assert.ok(!existsSync(join(dir, "x.raw-headers")));
});

test("a masked header's stated range is held by the final response's header lines alone: an interim 103's Age neither stands in for a final one nor is checked", LINUX, async (t) => {
  const mask = [{ header: "age", range: [0, 3] }];
  // Age in the 103 alone: the final 200 sends none, which is not once.
  const hinted = await raw("HTTP/1.1 103 Early Hints\r\nAge: 1\r\n\r\nHTTP/1.1 200 OK\r\n");
  t.after(hinted.close);
  await refused(compare({ dir: fresh(), ports: [hinted.port, hinted.port], path: "/page", lines: [], status: 200, mask, say: () => {} }), "an answer fails the plan's header mask: A: age: sent 0 times, not once");
  // Age in the final 200, within the range, and an interim 103 that sends one out of it: the
  // final one is held to the range, and the interim block stays in the headers compared, its Age
  // unmasked: only the final block's is shown to differ between starts.
  const final = await raw("HTTP/1.1 103 Early Hints\r\nAge: 9\r\n\r\nHTTP/1.1 200 OK\r\nAge: 2\r\n");
  t.after(final.close);
  const dir = fresh();
  assert.equal((await compare({ dir, ports: [final.port, final.port], path: "/page", lines: [], status: 200, mask, say: () => {} })).outcome, "same");
  assert.ok(readFileSync(join(dir, "A.headers"), "latin1").startsWith("HTTP/1.1 103 Early Hints\nAge: 9\n\nHTTP/1.1 200 OK\nage: <masked>\n"));
});

test("status-shaped fields refuse and valid chunked trailers are no evidence for the mask", LINUX, async (t) => {
  const mask = [{ header: "age", range: [0, 3] }];
  // Even if curl accepts this line, it is not a field.
  const embedded = await raw("HTTP/1.1 200 OK\r\nAge: 99\r\nHTTP/1.1 200 : x\r\nAge: 2\r\n");
  t.after(embedded.close);
  await refused(capture(embedded.port, "/page", [], join(fresh(), "x")), "malformed");
  await refused(compare({ dir: fresh(), ports: [embedded.port, embedded.port], path: "/page", lines: [], status: 200, mask, say: () => {} }), "malformed");
  // A chunked answer whose trailers curl writes after the final block's blank line, kept in the
  // headers compared and read by neither mask check.
  const chunked = async (head, trailers) => {
    const s = tcp((c) => { let got = Buffer.alloc(0); c.on("data", (d) => { got = Buffer.concat([got, d]); if (got.includes("\r\n\r\n")) c.end(`HTTP/1.1 200 OK\r\n${head}transfer-encoding: chunked\r\nconnection: close\r\n\r\n4\r\naaaa\r\n0\r\n${trailers}\r\n`, "latin1"); }); c.on("error", () => {}); });
    await new Promise((done) => s.listen(0, "127.0.0.1", done));
    t.after(() => new Promise((done) => s.close(done)));
    return s.address().port;
  };
  for (const trailers of ["Age: 2\r\n", "HTTP/1.1 200 : x\r\nAge: 2\r\n"]) {
    const port = await chunked("", trailers), dir = fresh();
    await refused(compare({ dir, ports: [port, port], path: "/page", lines: [], status: 200, mask, say: () => {} }), trailers.startsWith("HTTP") ? "malformed" : "an answer fails the plan's header mask: A: age: sent 0 times, not once");
    assert.ok(readFileSync(join(dir, "A.raw-headers"), "latin1").endsWith(`\r\n\r\n${trailers}`), trailers);
  }
  const port = await chunked("Age: 2\r\n", "Age: 9\r\n"), dir = fresh();
  assert.equal((await compare({ dir, ports: [port, port], path: "/page", lines: [], status: 200, mask, say: () => {} })).outcome, "same");
  const kept = readFileSync(join(dir, "A.headers"), "latin1");
  assert.ok(kept.startsWith("HTTP/1.1 200 OK\nage: <masked>\n") && kept.endsWith("\n\nAge: 9\n"), kept);
});

test("GET starts compare raw bodies at capture and replay, and seal both originals", LINUX, async t => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua"), cli = join(here, "answers.mjs");
  const w = { name: "plain", request: { path: "/page", headers: [] }, status: 200, mask: [] };
  const run = "sealed-v2-0f8fad5b-d9cb-469f-a165-70867728950e";
  writeFileSync(plan, JSON.stringify({ workloads: [w] }));
  writeFileSync(script, requestScript(w.request));
  const at = join(dir, "verify");
  mkdirSync(at);
  const start = async (i, body) => {
    const s = await raw("HTTP/1.1 200 OK\r\n" + shell(firstKey), body);
    t.after(s.close);
    const prefix = join(at, `start-${i}`);
    const args = [cli, "start-get", "verify", String(s.port), plan, w.name, script, prefix];
    const sum = await new Promise((resolve, reject) => execFile(process.execPath, args, (e, out) => e ? reject(e) : resolve(out.trim())));
    return [`${prefix}.raw-headers`, sum];
  };
  const a = await start(1, "\xff\0"), b = await start(2, "\xff\0"), c = await start(3, "\xfe\0");
  const check = other => spawnSync(process.execPath, [cli, "starts-get", "verify", plan, w.name, script, ...a, ...other, run], { encoding: "utf8" });
  const pass = check(b);
  assert.equal(pass.status, 0, pass.stderr);
  const replay = text => {
    writeFileSync(join(at, "starts.txt"), text);
    writeFileSync(join(dir, "verify.log"), text + "verify: 0 placements answer as their unpadded binary\n");
    replayStarts(dir, w, null, run, 0);
  };
  replay(pass.stdout);
  const fail = check(c);
  assert.equal(fail.status, 1, fail.stdout);
  assert.match(fail.stderr, /two starts differ in their raw bodies/);
  writeFileSync(join(at, "start-2.body"), Buffer.from([254, 0]));
  assert.throws(() => replay(pass.stdout.replace(b[1] + "\n", c[1] + "\n")), /two starts differ in their raw bodies/);
  writeFileSync(join(at, "start-1.body"), Buffer.from([254, 0]));
  assert.throws(() => replay(pass.stdout), /its start recorded/);
  assert.match(check(b).stderr, /its start recorded/);
});

function getSlot(prefix, raw) {
  const file = `${prefix}.raw-headers`;
  if (raw !== undefined) {
    writeFileSync(file, raw);
    writeFileSync(`${prefix}.body`, "");
  }
  const digest = ext => sha256(readFileSync(`${prefix}.${ext}`));
  return [file, sha256(digest("raw-headers") + digest("body"))];
}

test("two GET starts require the same raw key or no key even without a mask", () => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua");
  const request = { path: "/page", headers: [] };
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "plain", request, status: 200, mask: [] }] }));
  writeFileSync(script, requestScript(request));
  const check = (one, two) => {
    const slots = [one, two].flatMap((key, i) => {
      return getSlot(join(dir, `start-${i}`), "HTTP/1.1 200 OK\r\n" + (key ? shell(key) : "") + "\r\n");
    });
    return spawnSync(process.execPath, [join(here, "answers.mjs"), "starts-get", "verify", plan, "plain", script, ...slots], { encoding: "utf8" });
  };
  for (const key of [null, firstKey]) assert.equal(check(key, key).status, 0);
  for (const pair of [[firstKey, nextKey], [firstKey, null], [null, nextKey]]) {
    const result = check(...pair);
    assert.equal(result.status, 1);
    assert.match(result.stderr, /corten-shell/);
  }
});

test("each HTTP/1.x block has its own version; only a chunked HTTP/1.1 final can have trailers", () => {
  const hints = "HTTP/1.1 103 Early Hints\r\n\r\n", ok = "HTTP/1.1 200 OK\r\n\r\n";
  const chunked = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
  for (const headers of [
    hints, hints + "HTTP/1.1 20", hints + "HTTP/1.1 200x\r\n\r\n",
    hints.slice(0, -2) + ok, hints.replace("103", "101") + ok,
    hints.replace("1.1", "1.2") + ok, hints + ok.replace("1.1", "2"), chunked.replace("1.1", "1.0"),
    ok + ok, ok + hints, ok + "Age: 2\r\n", ok + "garbage", chunked + ok,
    chunked + "Age: 2", chunked + "Age: 2\r\n\r\n", chunked + "Content-Length: 2\r\n",
    ...[" X: y", "\tfold", "X: a\nb", "X: a\rb", "X : y", "X: \0", "No-Colon"].flatMap(field =>
      [hints.slice(0, -2) + field + "\r\n\r\n" + ok, ok.slice(0, -2) + field + "\r\n\r\n", chunked + field + "\r\n"]),
    ...["Content-Length: 0", "Transfer-Encoding: chunked"].map(field => hints.slice(0, -2) + field + "\r\n\r\n" + ok),
    ...["Content-Length: 2", "content-length: 3", "Transfer-Encoding: chunked"].map(field =>
      "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n" + field + "\r\n\r\n"),
  ]) {
    assert.throws(() => finalBlock(headers), Refusal, headers);
    assert.ok(stated([], headers).length && starts([], ok, headers).length, headers);
  }
  assert.equal(finalBlock(hints + "HTTP/1.1 200 \r\n\r\n").code, "200");
  assert.equal(finalBlock("HTTP/1.1 100\r\n\r\n" + hints + "HTTP/1.1 200\r\n\r\n").code, "200");
  assert.equal(finalBlock(hints + "HTTP/1.0 200 \r\n\r\n").code, "200");
  assert.equal(finalBlock(hints.replace("1.1", "1.0") + chunked + "X-End: yes\r\n").code, "200");
  assert.equal(finalBlock(hints + chunked + "X-End: yes\r\n").code, "200");
});

test("bodyless GETs refuse body bytes; only exact wire 304 restricts representation metadata", () => {
  for (const version of ["1.0", "1.1"]) for (const code of [204, 304]) {
    const head = "HTTP/" + version + " " + code + " \r\n";
    assert.equal(finalBlock(head + "\r\n").code, String(code));
    assert.throws(() => comparisonBytes(Buffer.from(head + "\r\n"), Buffer.from("x"), []), /empty/);
    for (const field of ["Content-Length: 1", "Transfer-Encoding: chunked", "Content-Length: 0\r\nContent-Length: 0"])
      assert.throws(() => finalBlock(head + field + "\r\n\r\n", { wire: true }), Refusal);
    if (code === 304) {
      assert.equal(finalBlock(head + "Content-Length: 23\r\n\r\n").code, "304");
      assert.throws(() => finalBlock(head + "Content-Length: 23\r\n\r\n", { body: Buffer.alloc(23) }), /empty/);
    }
    const zero = head + "Content-Length: 0\r\n\r\n";
    if (code === 304) assert.equal(finalBlock(zero).code, "304");
    else assert.throws(() => finalBlock(zero), /Content-Length/);
  }
});

test("a switch ends the HTTP blocks, even when curl puts a second response in the body", () => {
  const head = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n";
  const hints = "HTTP/1.1 103 Early Hints\r\n\r\n";
  assert.equal(finalBlock(hints + head, { status: 101 }).code, "101");
  const framed = line => head.replace("\r\n\r\n", "\r\n" + line + "\r\n\r\n");
  assert.equal(finalBlock(framed("Content-Length: 0"), { body: Buffer.of(0x88, 2, 3, 232) }).code, "101");
  for (const field of ["Content-Length: 1", "Content-Length: 0\r\nContent-Length: 0", "Transfer-Encoding: chunked"])
    assert.throws(() => finalBlock(framed(field)), /framing/);
  assert.throws(() => finalBlock(head, { wire: true }), /switch/);
  assert.throws(() => finalBlock(head, { status: 200 }), /planned status/);
  for (const opaque of ["HTTP/1.1 200 OK\r\n", "HTTP/1.1 200 OK\r\nnot a field\r\n\r\n", "HTTP/1.1 200\r\nX: \0\r\n\r\n"]) {
    assert.equal(finalBlock(head, { body: Buffer.from(opaque) }).code, "101");
    assert.throws(() => finalBlock(head, { body: Buffer.from(opaque + "HTTP/1.1 200\r\nX: ok\r\n\r\n") }), /switch/);
  }
  for (const extra of [head, hints, "HTTP/1.0 200\r\n\r\n"]) {
    assert.throws(() => finalBlock(head + extra), Refusal);
    assert.throws(() => comparisonBytes(Buffer.from(head), Buffer.from(extra), []), /switch/);
    assert.throws(() => finalBlock(head, { body: Buffer.concat([Buffer.of(0x88, 2, 3, 232), Buffer.from(extra)]) }), /switch/);
  }
});

test("ordinary curl GET and declared replies retain their HTTP/1.x status and framing coverage", LINUX, async t => {
  const request = { method: "GET", path: "/page", headers: [] };
  for (const version of ["1.0", "1.1"]) {
    for (const status of [200, 206, 302, 404, 503]) {
      const response = "HTTP/" + version + " " + status + "\r\nContent-Length: 2\r\n\r\nok";
      const s = await responding(response);
      t.after(s.close);
      const get = await capture(s.port, request.path, [], join(fresh(), "get"));
      const [wire] = await readBatch(s.port, request);
      for (const reply of [get, wire]) {
        assert.equal(reply.status, String(status));
        assert.equal(reply.body.toString(), "ok");
      }
    }
  }
  const ok = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
  for (const [response, status, body] of [
    ["HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\n" + ok, 200, "ok"],
    ["HTTP/1.1 204 No Content\r\n\r\n", 204, ""],
    ["HTTP/1.1 205 Reset Content\r\nContent-Length: 0\r\n\r\n", 205, ""],
    ["HTTP/1.1 304 Not Modified\r\nContent-Length: 23\r\n\r\n", 304, ""],
    ["HTTP/1.0 200 OK\r\n\r\nok", 200, "ok"],
    ["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\nX-End: yes\r\n\r\n", 200, "ok"],
  ]) {
    const s = await responding(response);
    t.after(s.close);
    const get = await capture(s.port, request.path, [], join(fresh(), "get"));
    assert.equal(get.status, String(status));
    assert.equal(get.body.toString(), body);
    await assert.rejects(readBatch(s.port, request, 1500));
  }
});

test("curl cannot seal a lone 103 or a 103 followed by a partial status line", LINUX, async t => {
  const cli = join(here, "answers.mjs"), args = [join(here, "example/plan.json"), "plain", join(here, "get.lua")];
  for (const suffix of ["", "HTTP/1.1 20"]) {
    const response = "HTTP/1.1 103 Early Hints\r\n\r\n" + suffix;
    const s = await responding(response);
    t.after(s.close);
    const dir = fresh(), prefix = join(dir, "start");
    const start = await new Promise(resolve => execFile(process.execPath,
      [cli, "start-get", "verify", String(s.port), ...args, prefix],
      (e, out) => resolve([e?.code, out])));
    assert.deepEqual(start, [1, ""]);
    await assert.rejects(compared([s.port, s.port], { dir }), Refusal);
    assert.ok(!existsSync(join(dir, "handoff.json")));
    // curl may itself discard a partial line. Replay the exact damaged bytes, resealed.
    const slot = getSlot(join(dir, "damaged"), response);
    const check = spawnSync(process.execPath, [cli, "starts-get", "verify", ...args, ...slot, ...slot], { encoding: "utf8" });
    assert.deepEqual([check.status, check.stdout], [1, ""]);
  }
});

test("GET capture and replay need the final blank line, not an interim one or EOF", LINUX, async t => {
  const cli = join(here, "answers.mjs"), args = [join(here, "example/plan.json"), "plain", join(here, "get.lua")];
  const hints = "HTTP/1.1 103 Early Hints\r\n\r\n", ok = "HTTP/1.1 200 OK\r\n";
  for (const [response, valid] of [
    [ok + "Content-Length: 0\r\n", false],
    [hints + ok + "Connection: close\r\n", false],
    [ok + "Connection: close\r\n\r\nok", true],
    ["HTTP/1.0 200 \r\nConnection: close\r\n\r\nok", true],
    [hints + "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nok", true],
    [hints + ok + "Transfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\nX-End: yes\r\n\r\n", true],
  ]) {
    const s = await responding(response);
    t.after(s.close);
    const prefix = join(fresh(), "start");
    const start = await new Promise(done => execFile(process.execPath,
      [cli, "start-get", "verify", String(s.port), ...args, prefix],
      (e, out, err) => done({ status: e?.code ?? 0, out, err })));
    const slot = getSlot(prefix);
    const replay = spawnSync(process.execPath, [cli, "starts-get", "verify", ...args, ...slot, ...slot], { encoding: "utf8" });
    const dir = fresh(), comparison = compared([s.port, s.port], { dir });
    if (valid) {
      assert.equal(start.status, 0, start.err);
      assert.equal(start.out.trim(), slot[1]);
      assert.equal(readFileSync(prefix + ".body", "utf8"), "ok");
      assert.equal(replay.status, 0, replay.stderr);
      const { seal } = await comparison;
      assert.equal(handoff(dir, `turns: plain: handoff sha256 ${seal}\n`, "turns: plain", ["same"]).outcome, "same");
    } else {
      await refused(comparison, "blank line");
      assert.ok(!existsSync(join(dir, "handoff.json")));
      assert.deepEqual([start.status, start.out, replay.status, replay.stdout], [1, "", 1, ""]);
      assert.match(start.err, /blank line/);
      assert.match(replay.stderr, /blank line/);
    }
  }
});

test("GET startup refuses duplicate, malformed and folded shell headers at capture and replay", LINUX, async t => {
  const dir = fresh(), plan = join(dir, "plan.json"), script = join(dir, "request.lua"), cli = join(here, "answers.mjs");
  const request = { path: "/page", headers: [] };
  writeFileSync(plan, JSON.stringify({ workloads: [{ name: "plain", request, status: 200, mask: [] }] }));
  writeFileSync(script, requestScript(request));
  for (const fields of [shell(firstKey).repeat(2), shell("bad"), shell(firstKey) + " extra\r\n", shell(firstKey) + "\textra\r\n"]) {
    const s = await raw("HTTP/1.1 200 OK\r\n" + fields);
    t.after(s.close);
    const prefix = join(fresh(), "start");
    const args = [cli, "start-get", "verify", String(s.port), plan, "plain", script, prefix];
    const capture = await new Promise(done => execFile(process.execPath, args, (e, out, err) => done({ status: e?.code ?? 0, err })));
    assert.equal(capture.status, 1);
    // Some curl versions unfold before writing -D. In that case the saved
    // shell value itself is invalid; the reader must reject the same bytes.
    const saved = readFileSync(prefix + ".raw-headers", "latin1");
    const reason = /\r\n[ \t]/.test(saved) ? /folded header/ : /corten-shell/;
    assert.match(capture.err, reason);
    const slot = getSlot(prefix);
    const replay = spawnSync(process.execPath, [cli, "starts-get", "verify", plan, "plain", script, ...slot, ...slot], { encoding: "utf8" });
    assert.equal(replay.status, 1);
    assert.match(replay.stderr, reason);
  }
});

test("two starts' proof of the mask reads each start's final response alone: an Age only interim 103s send, differing, does not show the final one differs", () => {
  const dir = fresh(), mask = join(dir, "mask.json"), early = (n, last = "") => `HTTP/1.1 103 Early Hints\r\nAge: ${n}\r\n\r\nHTTP/1.1 200 OK\r\n${last}content-type: text/plain\r\n\r\n`;
  writeFileSync(mask, JSON.stringify([{ header: "age", range: [0, 3] }]));
  const starts = (one, two) => {
    const slots = [one, two].flatMap((raw, i) => getSlot(join(dir, `start-${i}`), raw));
    return spawnSync(process.execPath, [join(here, "answers.mjs"), "starts", "verify", mask, ...slots], { encoding: "utf8" });
  };
  const no = starts(early(1), early(2));
  assert.equal(no.status, 1, no.stdout);
  assert.ok(no.stderr.includes("verify: age: two starts sent it 0 and 0 times"), no.stderr);
  const yes = starts(early(1, "Age: 1\r\n"), early(1, "Age: 2\r\n"));
  assert.equal(yes.status, 0, yes.stderr);
  assert.ok(yes.stdout.includes("every header the plan masks differs between them (age)"), yes.stdout);
});

test("the mask hides a header in the final block alone: two binaries whose 103s preload different stylesheets, their final Link differing as two starts showed, do not compare the same", LINUX, async (t) => {
  const mask = [{ header: "link" }];
  const hinted = (css, n) => `HTTP/1.1 103 Early Hints\r\nLink: </${css}.css>; rel=preload\r\n\r\nHTTP/1.1 200 OK\r\nLink: <${n}>\r\ncontent-type: text/plain\r\n`;
  // The final Link differs between two starts, so the startup check takes it as masked.
  assert.deepEqual(starts(mask, `${hinted("a", 1)}\r\n`, `${hinted("a", 2)}\r\n`), []);
  const a = await raw(hinted("a", 1)), b = await raw(hinted("b", 2)), again = await raw(hinted("a", 2));
  t.after(a.close);
  t.after(b.close);
  t.after(again.close);
  const dir = fresh(), said = [], r = await compare({ dir, ports: [a.port, b.port], path: "/page", lines: [], status: 200, mask, say: (x) => said.push(String(x)) });
  assert.equal(r.outcome, "differ");
  const diff = readFileSync(join(dir, "diff.txt"), "latin1");
  assert.match(diff, /^< Link: <\/a\.css>; rel=preload$/m);
  assert.match(diff, /^> Link: <\/b\.css>; rel=preload$/m);
  assert.ok(!/^[<>] link: <masked>$/m.test(diff), diff);
  assert.ok(diff.endsWith(`bodies same: 4 bytes, sha256 ${sha256("aaaa")}\n`), diff);
  assert.deepEqual(said, [diff]);
  // The same 103 and a final Link that differs only as masked: the same.
  assert.equal((await compare({ dir: fresh(), ports: [a.port, again.port], path: "/page", lines: [], status: 200, mask, say: () => {} })).outcome, "same");
});

test("the final response's status is the answer's, an interim 1xx's header lines kept and compared: 103 then 503 refused as 103, 103 then 200 accepted as 200", LINUX, async (t) => {
  const hinted = (code) => (q, s) => { s.writeEarlyHints({ link: "</a.css>; rel=preload" }); s.statusCode = code; plain("aaaa")(q, s); };
  const busy = await serving(hinted(503)), ok = await serving(hinted(200)), none = await serving(plain("aaaa"));
  t.after(busy.close);
  t.after(ok.close);
  t.after(none.close);
  await refused(compared([busy.port, busy.port], { status: 103 }), "HTTP/1.1 503 Service Unavailable from A");
  const dir = fresh(), r = await compared([ok.port, ok.port], { dir });
  assert.equal(r.outcome, "same");
  assert.match(readFileSync(join(dir, "A.headers"), "latin1"), /^HTTP\/1\.1 103 Early Hints\nLink: <\/a\.css>; rel=preload\n\nHTTP\/1\.1 200 OK\n/);
  // Early hints are part of the headers compared: an answer sent with them differs from one sent without.
  assert.equal((await compared([ok.port, none.port])).outcome, "differ");
  // A start too, run as verify.sh runs it.
  const headers = join(dir, "headers.txt");
  writeFileSync(headers, "");
  const start = (port, st, prefix) => new Promise((done) => execFile(process.execPath, [join(here, "answers.mjs"), "start", "verify", String(port), "/page", headers, st, join(dir, prefix)], (e, stdout, stderr) => done({ status: e?.code ?? 0, stdout, stderr })));
  const no = await start(busy.port, "103", "start-busy");
  assert.equal(no.status, 1, no.stderr);
  assert.ok(no.stderr.includes("verify: HTTP/1.1 503 Service Unavailable on "), no.stderr);
  const yes = await start(ok.port, "200", "start-ok");
  assert.equal(yes.status, 0, yes.stderr);
  assert.equal(yes.stdout, `${getSlot(join(dir, "start-ok"))[1]}\n`);
});

test("a diff that stalls is gone within its own bound after the timeout around answers.mjs has stopped it", LINUX, async (t) => {
  const s = await serving(plain("aaaa"));
  t.after(s.close);
  const stub = fresh(), pidFile = join(stub, "diff.pid");
  // The stand-in ends by itself (a sleep of 30 s) if the bound under test fails to end it: the
  // test sends it no signal, since by then its number need no longer name it.
  writeFileSync(join(stub, "diff"), `#!/bin/sh\necho $$ >'${pidFile}'\nexec sleep 30\n`, { mode: 0o755 });
  const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
  let pid = 0;
  const code = `import(${JSON.stringify(new URL("./answers.mjs", import.meta.url).href)}).then((m) => m.compare({ dir: ${JSON.stringify(fresh())}, ports: [${s.port}, ${s.port}], path: "/page", lines: [], status: 200, mask: [], say: () => {}, diffSeconds: 5 }))`;
  // As turns.sh runs answers.mjs, with an environment of PATH alone, but stopped at 2 s, before diff's own 5 s.
  const wrapper = spawn("timeout", ["--foreground", "-k", "1", "2", process.execPath, "-e", code], { env: { PATH: `${stub}:${process.env.PATH}` }, stdio: "ignore" });
  const status = await new Promise((done) => wrapper.on("close", done));
  assert.equal(status, 124, "answers.mjs ended before the timeout around it");
  pid = Number(readFileSync(pidFile, "utf8"));
  assert.ok(alive(pid), "the stand-in diff was not running when answers.mjs was stopped");
  const by = Date.now() + 8000;
  while (alive(pid) && Date.now() < by) await new Promise((done) => setTimeout(done, 100));
  assert.ok(!alive(pid), "the stand-in diff outlived answers.mjs past its own bound");
});

test("the one request goes to 127.0.0.1 itself, whatever proxy the environment names", LINUX, async (t) => {
  const target = await serving(plain("target")), proxy = await serving(plain("proxy"));
  t.after(target.close);
  t.after(proxy.close);
  const url = `http://127.0.0.1:${proxy.port}`, env = { ...process.env, http_proxy: url, HTTP_PROXY: url, ALL_PROXY: url, all_proxy: url, NO_PROXY: "", no_proxy: "" };
  const code = `import(${JSON.stringify(new URL("./answers.mjs", import.meta.url).href)}).then(async (m) => process.stdout.write((await m.capture(${target.port}, "/page", [], ${JSON.stringify(join(fresh(), "x"))})).body))`;
  const child = spawn(process.execPath, ["-e", code], { env, stdio: ["ignore", "pipe", "pipe"] });
  let out = "", err = "";
  child.stdout.on("data", (d) => { out += d; });
  child.stderr.on("data", (d) => { err += d; });
  const status = await new Promise((done) => child.on("close", done));
  assert.equal(status, 0, err);
  assert.equal(out, "target");
  assert.deepEqual(proxy.asked, []);
});

test("an answer of another status than the plan's is refused, by the comparison and by a start, kept as received but never mask evidence", LINUX, async (t) => {
  // Two 503s that differ in a header the plan masks: no evidence that the header varies in the answer the plan asks for.
  let n = 0;
  const s = await serving((q, r) => { r.statusCode = 503; r.setHeader("x-nonce", String(++n)); r.end("busy"); });
  t.after(s.close);
  const dir = fresh(), headers = join(dir, "headers.txt");
  await refused(compare({ dir, ports: [s.port, s.port], path: "/page", lines: [], status: 200, mask: [{ header: "x-nonce" }], say: () => {} }), "HTTP/1.1 503 Service Unavailable from A");
  assert.ok(existsSync(join(dir, "A.raw-headers")) && !existsSync(join(dir, "A-again.raw-headers")) && !existsSync(join(dir, "diff.txt")) && !existsSync(join(dir, "handoff.json")));
  writeFileSync(headers, "");
  // Run as verify.sh runs it, as a command of its own (and not waited for in this process, whose server answers it).
  const start = await new Promise((done) => execFile(process.execPath, [join(here, "answers.mjs"), "start", "verify", String(s.port), "/page", headers, "200", join(dir, "start-1")], (e, stdout, stderr) => done({ status: e?.code ?? 0, stdout, stderr })));
  assert.equal(start.status, 1, start.stderr);
  assert.ok(start.stderr.includes("verify: HTTP/1.1 503 Service Unavailable on ") && start.stderr.includes("an answer of another status is no evidence for the plan's mask"), start.stderr);
  assert.equal(start.stdout, "");
});

test("a comparison takes every fact from the answers curl wrote, once each: the difference, the lengths, the SHA-256s and the kept bodies", LINUX, async (t) => {
  const a = await serving(plain("aaaa", { "x-side": "a" })), b = await serving(plain("bbbb", { "x-side": "b" }));
  t.after(a.close);
  t.after(b.close);
  const dir = fresh(), said = [];
  const r = await compare({ dir, ports: [a.port, b.port], path: "/page", lines: [], status: 200, mask: [], say: (x) => said.push(x) });
  assert.equal(r.outcome, "differ");
  assert.deepEqual([a.asked.length, b.asked.length], [2, 1], "each answer is one request");
  const diff = readFileSync(join(dir, "diff.txt"), "utf8"), bodies = readFileSync(join(dir, "bodies.txt"), "utf8");
  assert.match(diff, /^(\d+)c\1\n< x-side: a\n---\n> x-side: b\nbodies differ: 4 and 4 bytes, sha256 [0-9a-f]{64} and [0-9a-f]{64}\n$/);
  assert.ok(diff.endsWith(`sha256 ${sha256("aaaa")} and ${sha256("bbbb")}\n`), diff);
  assert.equal(bodies, `body 4 bytes as received, sha256 ${sha256("aaaa").slice(0, 16)} A and ${sha256("bbbb").slice(0, 16)} B\n`);
  assert.deepEqual(["A", "A-again", "B"].map((x) => readFileSync(join(dir, `${x}.body`), "utf8")), ["aaaa", "aaaa", "bbbb"]);
  assert.equal(sha256(readFileSync(join(dir, "handoff.json"))), r.seal);
  const repeat = ["A", "A-again", "B"].map(name => [[sha256(readFileSync(join(dir, name + ".raw-headers"))),
    sha256(name === "B" ? "bbbb" : "aaaa")]]);
  assert.equal(readFileSync(join(dir, "handoff.json"), "utf8"), `${JSON.stringify({ outcome: "differ", diff: sha256(diff), bodies: sha256(bodies), repeat })}\n`);
  assert.equal(handoff(dir, `turns: plain: handoff sha256 ${r.seal}\n`, "turns: plain", ["differ"]).outcome, "differ");
  assert.equal(Buffer.concat(said.map((x) => Buffer.from(x))).toString(), diff);
  // The difference is the system diff's, of the masked headers' files.
  assert.equal(diff.slice(0, diff.indexOf("bodies differ")), spawnSync("diff", [join(dir, "A.headers"), join(dir, "B.headers")], { encoding: "utf8" }).stdout);
  // That difference expected: the same answers pass, and a third body of B's length does not.
  const held = await compared([a.port, b.port], { expect: Buffer.from(diff) });
  assert.equal(held.outcome, "expected");
  const c = await serving(plain("cccc", { "x-side": "b" }));
  t.after(c.close);
  await refused(compared([a.port, c.port], { expect: Buffer.from(diff) }), "the answers differ other than as the plan's expected difference says");
  // The same answers, masked headers that differ included, leave an empty difference.
  let n = 0;
  const m = await serving((q, s) => plain("aaaa", { etag: String(++n) })(q, s));
  t.after(m.close);
  const same = fresh(), sealed = await compare({ dir: same, ports: [m.port, m.port], path: "/page", lines: [], status: 200, mask: [{ header: "ETag" }], say: () => {} });
  assert.equal(sealed.outcome, "same");
  assert.equal(readFileSync(join(same, "diff.txt"), "utf8"), "");
  assert.ok(readFileSync(join(same, "A.headers"), "utf8").includes("etag: <masked>\n"));
});

test("header lines are compared as curl wrote them: whitespace that differs, and a difference after the thousandth line, are differences", LINUX, async (t) => {
  // Both read as "X-Test: alpha" once a client parses them, as Node's does.
  const tab = await raw("HTTP/1.1 200 OK\r\nX-Test:\t alpha  \r\n"), bare = await raw("HTTP/1.1 200 OK\r\nX-Test: alpha\r\n");
  t.after(tab.close);
  t.after(bare.close);
  const one = fresh(), r = await compare({ dir: one, ports: [tab.port, bare.port], path: "/page", lines: [], status: 200, mask: [], say: () => {} });
  assert.equal(r.outcome, "differ");
  assert.ok(readFileSync(join(one, "diff.txt"), "latin1").startsWith("2c2\n< X-Test:\t alpha  \n---\n> X-Test: alpha\n"), readFileSync(join(one, "diff.txt"), "latin1"));
  // 1,001 header lines, the last of which differs.
  const many = (last) => `HTTP/1.1 200 OK\r\n${Array.from({ length: 1000 }, (_, i) => `x-${i}: ${i}\r\n`).join("")}x-last: ${last}\r\n`;
  const x = await raw(many("a")), y = await raw(many("b"));
  t.after(x.close);
  t.after(y.close);
  const two = fresh();
  assert.equal((await compare({ dir: two, ports: [x.port, y.port], path: "/page", lines: [], status: 200, mask: [], say: () => {} })).outcome, "differ");
  assert.ok(readFileSync(join(two, "diff.txt"), "latin1").startsWith("1002c1002\n< x-last: a\n---\n> x-last: b\n"));
});

test("the difference is the system diff's: B,A,B against A,A,B is one change, as diff prints it", LINUX, async (t) => {
  const x = await raw("HTTP/1.1 200 OK\r\nx: B\r\nx: A\r\nx: B\r\n"), y = await raw("HTTP/1.1 200 OK\r\nx: A\r\nx: A\r\nx: B\r\n");
  t.after(x.close);
  t.after(y.close);
  const dir = fresh();
  await compare({ dir, ports: [x.port, y.port], path: "/page", lines: [], status: 200, mask: [], say: () => {} });
  const diff = readFileSync(join(dir, "diff.txt"), "latin1");
  assert.ok(diff.startsWith("2c2\n< x: B\n---\n> x: A\nbodies same: "), diff);
});

test("a header byte that is not UTF-8 is kept as received, in the headers, the difference and the expected difference it is held to", LINUX, async (t) => {
  const x = await raw("HTTP/1.1 200 OK\r\nx-name: cafe\r\n"), y = await raw("HTTP/1.1 200 OK\r\nx-name: caf\xe9\r\n");
  t.after(x.close);
  t.after(y.close);
  const dir = fresh();
  await compare({ dir, ports: [x.port, y.port], path: "/page", lines: [], status: 200, mask: [], say: () => {} });
  const diff = readFileSync(join(dir, "diff.txt"));
  assert.ok(diff.includes(Buffer.from("> x-name: caf\xe9\n", "latin1")), diff.toString("latin1"));
  assert.equal((await compared([x.port, y.port], { expect: diff })).outcome, "expected");
});

test("an answer cut short, or one never sent within the bound, fails the capture rather than reading as an answer", LINUX, async (t) => {
  const cut = await serving((q, s) => { s.setHeader("content-length", "10"); s.write("aaaa"); setTimeout(() => s.socket.destroy(), 20); });
  t.after(cut.close);
  await refused(capture(cut.port, "/page", [], join(fresh(), "cut")), `the answer on ${cut.port} could not be taken whole: curl ended with status 18`);
  const hang = await serving(() => {});
  t.after(hang.close);
  await refused(capture(hang.port, "/page", [], join(fresh(), "hang"), { bound: 300 }), "no whole answer on");
});

// Something put at diff.txt as B answers, after every other file but before diff.txt is made:
// no check of the path comes before the create, which is itself exclusive (O_CREAT|O_EXCL, wx),
// so nothing is written through a link, to /dev/null (which takes every write and stays empty)
// or to the expected difference, and the comparison fails. A capture's own files likewise.
test("something put at diff.txt or a capture's files just before the comparison makes them, a link to /dev/null or to the expected difference or a file, is refused and never written through", LINUX, async (t) => {
  const a = await serving(plain("aaaa"));
  t.after(a.close);
  const expected = join(fresh(), "expect.txt"), want = `bodies differ: 4 and 4 bytes, sha256 ${sha256("aaaa")} and ${sha256("bbbb")}\n`;
  writeFileSync(expected, want);
  const puts = [["devnull", (f) => symlinkSync("/dev/null", f)], ["expected", (f) => symlinkSync(expected, f)], ["file", (f) => writeFileSync(f, "")], ["dangling", (f) => symlinkSync(join(tmp, "nowhere", "diff.txt"), f)]];
  for (const [name, put] of puts) {
    const dir = fresh();
    const b = await serving((q, s) => { put(join(dir, "diff.txt")); plain("bbbb")(q, s); });
    t.after(b.close);
    await refused(compare({ dir, ports: [a.port, b.port], path: "/page", lines: [], status: 200, mask: [], expect: Buffer.from(want), say: () => {} }), `${join(dir, "diff.txt")} cannot be written as a new file: something is there before the check made it`);
    assert.equal(readFileSync(expected, "utf8"), want, `${name}: the expected difference was written through the link`);
    assert.ok(!existsSync(join(dir, "handoff.json")) && !existsSync(join(dir, "bodies.txt")), name);
    const early = fresh();
    put(join(early, "A.body"));
    await refused(capture(a.port, "/page", [], join(early, "A")), `${join(early, "A.body")} cannot be written as a new file`);
    assert.equal(readFileSync(expected, "utf8"), want, `${name}: the expected difference was written through a capture`);
  }
  const there = fresh();
  writeFileSync(join(there, "x"), "there");
  assert.throws(() => create(join(there, "x"), "y"), (e) => e instanceof Refusal && e.message.includes("cannot be written as a new file"));
  assert.equal(readFileSync(join(there, "x"), "utf8"), "there");
});

/** A comparison's files, sealed as compare() seals them, and the handoff line turns.sh prints for them. */
function sealed({ outcome = "same", diff = "", bodies = `body 4 bytes as received, sha256 ${"1".repeat(16)} A and ${"1".repeat(16)} B\n`, form = (h) => `${JSON.stringify(h)}\n` } = {}) {
  const dir = fresh();
  writeFileSync(join(dir, "diff.txt"), diff);
  writeFileSync(join(dir, "bodies.txt"), bodies);
  const seal = form({ outcome, diff: sha256(diff), bodies: sha256(bodies) });
  writeFileSync(join(dir, "handoff.json"), seal);
  return { dir, log: `answers: same\nturns: plain: handoff sha256 ${sha256(seal)}\n` };
}

test("replay checks every header edit in the expected difference, not just that B differs", () => {
  const a = "HTTP/1.1 200 OK\r\nX-Old: 1\r\nX-Keep: k\r\n\r\n";
  const b = "HTTP/1.1 200 OK\r\nX-Keep: k\r\nX-New: 2\r\nX-Also: 3\r\n\r\n";
  const hash = sha256("aaaa"), short = hash.slice(0, 16);
  const diff = `2d1\n< X-Old: 1\n3a3,4\n> X-New: 2\n> X-Also: 3\nbodies same: 4 bytes, sha256 ${hash}\n`;
  for (const last of [b, b.replace("X-New: 2", "X-New: 4")]) {
    const heads = [a, a, last], repeat = heads.map(raw => [[sha256(raw), hash]]);
    const { dir, log } = sealed({ outcome: "expected", diff,
      bodies: `body 4 bytes as received, sha256 ${short} A and ${short} B\n`,
      form: h => JSON.stringify({ ...h, repeat }) + "\n" });
    for (const [i, name] of ["A", "A-again", "B"].entries()) {
      writeFileSync(join(dir, name + ".raw-headers"), heads[i]);
      writeFileSync(join(dir, name + ".body"), "aaaa");
    }
    const result = handoff(dir, log, "turns: plain", ["expected"]);
    if (last === b) assert.equal(result.outcome, "expected", String(result));
    else assert.match(result, /diff.txt does not describe/);
  }
});

const verification = `sealed-v2-0f8fad5b-d9cb-469f-a165-70867728950e ${sha256("base")} base-p320 ${sha256("pad")}`;
function verifyStandalone(dir, seal) {
  const log = join(dir, "turns.log");
  writeFileSync(log, "turns: plain: handoff sha256 " + seal + "\n");
  writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
  return spawnSync(process.execPath, [join(here, "answers.mjs"), "verified", "verify", dir, log, "turns: plain", "--verification", verification], { encoding: "utf8" });
}

test("standalone verified requires one final status across all three captures without a plan", LINUX, async t => {
  const s = await raw("HTTP/1.1 200 OK\r\n");
  t.after(s.close);
  const dir = fresh(), { seal } = await compared([s.port, s.port], { dir, verification });
  assert.equal(verifyStandalone(dir, seal).status, 0);
  const path = join(dir, "handoff.json"), original = readFileSync(path);
  for (const [i, name] of ["A", "A-again", "B"].entries()) {
    const file = join(dir, name + ".raw-headers"), saved = readFileSync(file, "latin1");
    const changed = saved.replace("200 OK", "503 Busy");
    writeFileSync(file, changed);
    // Reseal the capture so the status check itself must catch the mismatch.
    const h = JSON.parse(original);
    h.repeat[i][0][0] = sha256(changed);
    const bytes = JSON.stringify(h) + "\n";
    writeFileSync(path, bytes);
    const result = verifyStandalone(dir, sha256(bytes));
    assert.equal(result.status, 1, result.stdout);
    assert.match(result.stderr, /status/);
    writeFileSync(file, saved);
  }
  writeFileSync(path, original);
});

test("ordinary 304 transfer coding is checked on capture, comparison and standalone replay", LINUX, async t => {
  const head = (version, coding) => "HTTP/" + version + " 304 Not Modified\r\nTransfer-Encoding: " + coding + "\r\n\r\n";
  const good = head("1.1", "chunked"), s = await responding(good);
  t.after(s.close);
  const dir = fresh(), { seal } = await compared([s.port, s.port], { dir, status: 304, verification });
  assert.equal(verifyStandalone(dir, seal).status, 0);
  const handoff = JSON.parse(readFileSync(join(dir, "handoff.json")));
  for (const bad of [head("1.0", "chunked"), head("1.1", "???")]) {
    const other = await responding(bad);
    t.after(other.close);
    await refused(capture(other.port, "/", [], join(fresh(), "bad")), "transfer coding");
    await refused(compared([other.port, other.port], { status: 304 }), "transfer coding");
    writeFileSync(join(dir, "B.raw-headers"), bad);
    handoff.headers304[2] = sha256(bad);
    const bytes = JSON.stringify(handoff) + "\n";
    writeFileSync(join(dir, "handoff.json"), bytes);
    const result = verifyStandalone(dir, sha256(bytes));
    assert.equal(result.status, 1);
    assert.match(result.stderr, /transfer coding/);
  }
});

test("standalone verified requires a sealed-v2 pair", () => {
  const { dir, log } = sealed();
  const file = join(dir, "turns.log");
  writeFileSync(file, log);
  writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
  writeFileSync(join(dir, "A.body"), "aaaa");
  writeFileSync(join(dir, "A-again.body"), "bbbb");
  const r = spawnSync(process.execPath, [join(here, "answers.mjs"), "verified", "verify", dir, file, "turns: plain"], { encoding: "utf8" });
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stderr, /sealed-v2 verification pair/);
});

test("standalone verified cannot select legacy replay with an explicit v1 pair", () => {
  const pair = `sealed-v1-0f8fad5b-d9cb-469f-a165-70867728950e ${sha256("base")} base-p320 ${sha256("pad")}`;
  const { dir, log } = sealed({ form: h => JSON.stringify({ ...h, verification: pair }) + "\n" });
  const file = join(dir, "turns.log");
  writeFileSync(file, log);
  writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
  const r = spawnSync(process.execPath, [join(here, "answers.mjs"), "verified", "verify", dir, file, "turns: plain", "--verification", pair], { encoding: "utf8" });
  assert.equal(r.status, 1, r.stdout);
  assert.match(r.stderr, /invalid verification binary pair/);
});

test("replay checks the raw A and A-again bodies against each other and the handoff", () => {
  const header = sha256("HTTP/1.1 200 OK\r\n\r\n");
  const a = [header, sha256("aaaa")], b = [header, sha256("bbbb")];
  const verify = (repeat, first, again, check = checkedVerdict) => {
    const digest = sha256(first).slice(0, 16);
    const s = sealed({ bodies: `body 4 bytes as received, sha256 ${digest} A and ${digest} B\n`, form: h => JSON.stringify({ ...h, repeat }) + "\n" });
    writeFileSync(join(s.dir, "verdict.txt"), "answers: same\n");
    writeFileSync(join(s.dir, "A.body"), first);
    writeFileSync(join(s.dir, "A-again.body"), again);
    writeFileSync(join(s.dir, "B.body"), first);
    for (const name of ["A", "A-again", "B"]) writeFileSync(join(s.dir, name + ".raw-headers"), "HTTP/1.1 200 OK\r\n\r\n");
    return check(s.dir, s.log, "turns: plain", ["same"], null, { status: 200 });
  };
  assert.equal(verify(undefined, "aaaa", "bbbb", legacy.checkedVerdict).outcome, "same"); // Historical handoff.
  assert.equal(verify([[a], [a], [a]], "aaaa", "aaaa").outcome, "same");
  assert.throws(() => verify([[a], [a], [a]], "aaaa", "bbbb"), /repeat/);
  assert.throws(() => verify([[a], [b], [a]], "aaaa", "bbbb"), /repeat/);
  assert.throws(() => verify([[a], [a], [a]], "bbbb", "bbbb"), /repeat/);
  for (const malformed of [null, [], [[a]], [[a], [a]], [[a], [a, b], [a]], [[a], [a], [null]]])
    assert.throws(() => verify(malformed, "aaaa", "aaaa"), /repeat/);
});

test("a handoff binds the outcome, diff.txt and bodies.txt: a regular file put in place of any of them, or another outcome, is refused", () => {
  const { handoff } = legacy;
  const ok = sealed(), one = "1".repeat(16);
  assert.deepEqual(handoff(ok.dir, ok.log, "turns: plain", ["same"]), { outcome: "same", diff: Buffer.alloc(0), bodies: { line: `body 4 bytes as received, sha256 ${one} A and ${one} B`, bytes: 4, a: one, b: one } });
  const has = (r, word) => { assert.equal(typeof r, "string", JSON.stringify(r)); assert.ok(r.includes(word), r); };
  has(handoff(ok.dir, ok.log, "turns: plain", ["differ"]), 'sealed the outcome "same", not differ');
  for (const [file, text, word] of [["diff.txt", "1c1\n< a\n---\n> b\nbodies same: 4 bytes, sha256 x\n", "is not the difference the comparison sealed"], ["bodies.txt", `body 4 bytes as received, sha256 ${"2".repeat(16)} A and ${"2".repeat(16)} B\n`, "is not the bodies line the comparison sealed"], ["handoff.json", '{"outcome":"same","diff":"x","bodies":"y"}\n', "is not the handoff turns.sh said it sealed"]]) {
    const s = sealed();
    writeFileSync(join(s.dir, file), text);
    has(handoff(s.dir, s.log, "turns: plain", ["same"]), word);
  }
  // A handoff named twice, not at all, or by another workload's line is no handoff.
  has(handoff(ok.dir, `${ok.log}${ok.log}`, "turns: plain", ["same"]), "(2 such lines)");
  has(handoff(ok.dir, "answers: same\n", "turns: plain", ["same"]), "(0 such lines)");
  has(handoff(ok.dir, ok.log.replace("plain", "other"), "turns: plain", ["same"]), "(0 such lines)");
  // An outcome the files do not say, sealed consistently: "same" with a difference, a difference with none, "same" with two bodies.
  const forged = sealed({ outcome: "same", diff: "1c1\n< a\n---\n> b\nbodies same: 4 bytes, sha256 x\n" });
  has(handoff(forged.dir, forged.log, "turns: plain", ["same"]), "with a difference that does not say so");
  const empty = sealed({ outcome: "differ" });
  has(handoff(empty.dir, empty.log, "turns: plain", ["differ"]), "with a difference that does not say so");
  const two = sealed({ bodies: `body 4 bytes as received, sha256 ${one} A and ${"2".repeat(16)} B\n` });
  has(handoff(two.dir, two.log, "turns: plain", ["same"]), "with a difference that does not say so");
  const odd = sealed({ bodies: "body 4 bytes\n" });
  has(handoff(odd.dir, odd.log, "turns: plain", ["same"]), "is not a bodies line the kit writes");
  // A handoff in any other form than the one the kit writes, a key twice (JSON.parse keeps the
  // last, so the first would never be read), other spacing or order, is no handoff, though the line names its bytes.
  for (const form of [(h) => `{"outcome":"differ","outcome":"${h.outcome}","diff":"${h.diff}","bodies":"${h.bodies}"}\n`, (h) => `${JSON.stringify(h, null, 1)}\n`, (h) => `${JSON.stringify({ diff: h.diff, outcome: h.outcome, bodies: h.bodies })}\n`, (h) => JSON.stringify(h)]) {
    const s = sealed({ form });
    has(handoff(s.dir, s.log, "turns: plain", ["same"]), "is not a handoff the kit writes");
  }
  // diff.txt's bytes come back as they are, not as text.
  const bytes = Buffer.from("1c1\n< x: cafe\n---\n> x: caf\xe9\nbodies same: 4 bytes, sha256 x\n", "latin1"), kept = sealed({ outcome: "differ", diff: bytes });
  assert.deepEqual(handoff(kept.dir, kept.log, "turns: plain", ["differ"]).diff, bytes);
});

const RESULT = "RESULT 100 0 0 0 0 0\n", PERF = "12345,,cycles:u,1000,100.00,,\n";
const REVALIDATE = { method: "GET", path: "/asset", headers: ['If-None-Match: "v1"'], countStatus: 304 };

test("a new 304 workload binds an exact, bodyless single GET without invalidating historical plans", () => {
  const plan = JSON.parse(readFileSync(join(here, "example/plan.json")));
  const w = plan.workloads[0];
  w.status = 304;
  assert.deepEqual(problems(plan, { historical: true }), []);
  assert(problems(plan).some(x => x.includes("exact 304")));
  w.request = REVALIDATE;
  assert.deepEqual(problems(plan), []);
  assert.equal(checkScript(REVALIDATE, requestScript(REVALIDATE)).replies, 1);
  for (const patch of [{ method: undefined }, { method: "POST" }, { body: "" }, { batch: 2 }]) {
    w.request = { ...REVALIDATE, ...patch };
    assert(problems(plan).length);
  }
  for (const headers of [[], ['If-Match: "v1"']]) {
    w.request = { ...REVALIDATE, headers };
    assert(problems(plan).some(x => x.includes("requires If-None-Match or If-Modified-Since")));
  }
  w.request = { ...REVALIDATE, headers: ["If-Modified-Since: Tue, 01 Dec 2026 00:00:00 GMT"] };
  assert.deepEqual(problems(plan), []);
  w.request = REVALIDATE;
  w.status = 200;
  assert(problems(plan).some(x => x.includes("must match")));
});

test("the 304 wire capture ends at the complete headers and refuses inputs wrk cannot count", async t => {
  const head = "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\n\r\n";
  const s = await batchServer(t, socket => {
    socket.write(head.slice(0, -2));
    socket.end(head.slice(-2));
  }, REVALIDATE);
  const [reply] = await readBatch(s.port, REVALIDATE, 1500);
  assert.equal(reply.status, "304");
  assert.equal(reply.raw.toString(), head);
  assert.equal(reply.body.length, 0);
  assert.deepEqual(s.requests, [wireBytes(REVALIDATE, s.port)]);
  const old = await batchServer(t, socket => socket.end(head.replace("1.1", "1.0")), REVALIDATE);
  assert.equal((await readBatch(old.port, REVALIDATE, 1500))[0].status, "304");
  const other = await batchServer(t, socket => socket.end(frame("200 body")), REVALIDATE);
  await assert.rejects(readBatch(other.port, REVALIDATE, 1500), /expected HTTP\/1\.x 304/);
  const short = await batchServer(t, socket => socket.end(head.slice(0, -2)), REVALIDATE);
  await assert.rejects(readBatch(short.port, REVALIDATE, 1500), /connection closed after 0 of 1 whole replies/);
  const length = await batchServer(t, socket => socket.end(head.replace("ETag:", "Content-Length: 4096\r\nETag:")), REVALIDATE);
  await assert.rejects(readBatch(length.port, REVALIDATE, 1500), /nonzero representation length/);
});

const splitBlock = status => `HTTP/1.1 ${status} OK\r\nContent-Length: 0\r\n${shell(firstKey)}X: a\n\n${shell(nextKey)}\r\n`;
for (const [status, request] of [[200, POST], [304, REVALIDATE]]) {
  test(`a wire ${status} cannot hide a second shell header behind a bare LF boundary`, async t => {
    const s = await batchServer(t, socket => socket.end(splitBlock(status).repeat(request.batch ?? 1)), request);
    await assert.rejects(readBatch(s.port, request, 1500), /CRLF/);
  });
}

test("304 saved comparison replay requires empty bodies and three actual 304 header blocks", () => {
  const wire = wireProof(REVALIDATE), empty = sha256("").slice(0, 16);
  const good = "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\n\r\n";
  const duplicate = good.replace("\r\n\r\n", "\r\n" + shell(firstKey).repeat(2) + "\r\n");
  const other = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
  for (const { bytes, head, proof, error } of [
    { bytes: 0, head: good, proof: good },
    { bytes: 4, head: good, proof: good, error: /did not seal two empty bodies/ },
    { bytes: 0, head: good, error: /did not seal all three 304 headers/ },
    { bytes: 0, head: other, proof: good, error: /B's headers do not match the 304 seal/ },
    { bytes: 0, head: duplicate, proof: duplicate, error: /B: .*corten-shell/ },
    { bytes: 0, head: splitBlock(304), proof: splitBlock(304), error: /B: .*CRLF/ },
    { bytes: 0, head: other, proof: other, error: /B: expected HTTP\/1\.x 304/ },
  ]) {
    const body = bytes ? sha256("body").slice(0, 16) : empty;
    const headers304 = proof === undefined ? undefined : [sha256(good), sha256(good), sha256(proof)];
    const s = sealed({ bodies: `body ${bytes} bytes as received, sha256 ${body} A and ${body} B\n`,
      form: h => `${JSON.stringify({ ...h, wire, headers304 })}\n` });
    for (const name of ["A", "A-again", "B"]) writeFileSync(join(s.dir, `${name}.raw-headers`), name === "B" ? head : good);
    writeFileSync(join(s.dir, "verdict.txt"), "answers: same\n");
    const verify = () => legacy.checkedVerdict(s.dir, s.log, "turns: plain", ["same"], wire, { status: 304 });
    if (error) assert.throws(verify, error);
    else assert.equal(verify().bodies.bytes, 0);
  }
});

test("omitting the standalone status cannot turn a 304 into an empty-body repeat", () => {
  const empty = sha256(""), repeat = Array(3).fill([[sha256("HTTP/1.0 304 Not Modified\r\n" + shell(firstKey) + "\r\n"), empty]]);
  const s = sealed({ form: h => JSON.stringify({ ...h, repeat }) + "\n" });
  for (const name of ["A", "A-again", "B"]) {
    writeFileSync(join(s.dir, name + ".body"), "");
    writeFileSync(join(s.dir, name + ".raw-headers"), "HTTP/1.0 304 Not Modified\r\n" + shell(firstKey) + "\r\n");
  }
  assert.match(handoff(s.dir, s.log, "turns: plain", ["same"], null), /missing 304 header proof/);
});

for (const wire of [null, wireProof(REVALIDATE)]) test("replay checks both 304 keys independently of Date and B: " + (wire ? "wire" : "standalone"), () => {
  const empty = sha256("").slice(0, 16);
  const verify = (key, repeat, check = checkedVerdict) => {
    const heads = [firstKey, key, nextKey].map((k, i) =>
      `HTTP/1.1 304 Not Modified\r\nDate: Mon, 14 Dec 2026 00:00:0${i} GMT\r\n${k ? shell(k) : ""}\r\n`);
    const s = sealed({ bodies: `body 0 bytes as received, sha256 ${empty} A and ${empty} B\n`,
      form: h => JSON.stringify({ ...h, wire: wire ?? undefined, headers304: heads.map(sha256), repeat }) + "\n" });
    for (const [i, name] of ["A", "A-again", "B"].entries()) writeFileSync(join(s.dir, `${name}.raw-headers`), heads[i]);
    if (repeat) for (const name of ["A", "A-again", "B"]) writeFileSync(join(s.dir, `${name}.body`), "");
    writeFileSync(join(s.dir, "verdict.txt"), "answers: same\n");
    return check(s.dir, s.log, "turns: plain", ["same"], wire, { status: 304, binaries: [sha256("a"), sha256("b")] });
  };
  const pair = key => [[sha256(firstKey)], [sha256(key)]];
  if (wire) assert.equal(verify(nextKey, undefined, legacy.checkedVerdict).outcome, "same"); // Historical handoff.
  assert.equal(verify(firstKey, pair(firstKey)).outcome, "same");
  for (const key of [nextKey, ""]) {
    assert.throws(() => verify(key, pair(firstKey)), /repeat/);
    assert.throws(() => verify(key, pair(key)), /repeat/);
  }
});

for (const key of ["", firstKey]) test(`a captured 304 seals the repeat ${key ? "with" : "without"} a shell key`, LINUX, async t => {
  const s = await batchServer(t, socket => socket.end(`HTTP/1.1 304 Not Modified\r\nETag: "v1"\r\n${key ? shell(key) : ""}\r\n`), REVALIDATE);
  const dir = fresh(), ports = [s.port, s.port];
  const result = await compare({ dir, ports, request: REVALIDATE, status: 304, mask: [], say: () => {} });
  assert.deepEqual(JSON.parse(readFileSync(join(dir, "handoff.json"))).repeat, [[sha256(key)], [sha256(key)]]);
  writeFileSync(join(dir, "verdict.txt"), "answers: same\n");
  const replay = () => checkedVerdict(dir, `turns: plain: handoff sha256 ${result.seal}\n`, "turns: plain", ["same"], wireProof(REVALIDATE), { status: 304 });
  assert.equal(replay().bodies.bytes, 0);
  for (const name of ["A", "A-again"]) {
    const file = join(dir, `${name}.body`);
    writeFileSync(file, "x");
    assert.throws(replay, /\.body.*empty/);
    rmSync(file);
    assert.throws(replay, /\.body/);
    writeFileSync(file, "");
  }
  assert.equal(replay().outcome, "same");
  assert.deepEqual(s.requests, Array(3).fill(wireBytes(REVALIDATE, s.port)));
});

test("wrk counts only 304 replies in an exact revalidation workload", {
  skip: process.env.CORTEN_TEST_WRK !== "1" && "set CORTEN_TEST_WRK=1 on a host with wrk",
}, async () => {
  const dir = fresh(), script = join(dir, "request.lua");
  for (const other of [304, 200, 404, "transfer-encoding"]) {
    // Exercise Lua's header gate on a delivered callback, not wrk's HTTP parser on the wire.
    const callback = other === "transfer-encoding" ? `
local ordinary_response = response
function response(status, headers, body)
    headers["Transfer-Encoding"] = "chunked"
    ordinary_response(status, headers, body)
end
` : "";
    writeFileSync(script, requestScript(REVALIDATE) + callback);
    let n = 0;
    const s = await serving((_, res) => {
      ++n;
      const status = n === 5 && typeof other === "number" ? other : 304;
      const fields = status !== 304 || n % 2 === 0 ? { "Content-Length": "0" } : {};
      res.writeHead(status, fields);
      res.end();
    });
    try {
      const output = await new Promise((resolve, reject) => execFile("wrk",
        ["-t2", "-c4", "-d1s", "-s", script, `http://127.0.0.1:${s.port}/asset`],
        { timeout: 10000, env: { ...process.env, PLACEMENT_REQUEST_PORT: String(s.port) } },
        (err, stdout) => err ? reject(err) : resolve(Buffer.from(stdout))));
      assert(n > 5);
      assert(s.asked.every(q => q.url === "/asset" && q.names.includes("If-None-Match")));
      if (other === 304) assert(Number(turn(Buffer.from(PERF), output, "cycles:u", "loopback").requests) > 5);
      else assert.throws(() => turn(Buffer.from(PERF), output, "cycles:u", "loopback"),
        /errors in loopback: requests [1-9]\d*, connect 0, read 0, write 0, status [1-9]\d*, timeout 0$/);
    } finally { await s.close(); }
  }
});

test("an error workload must bind its exact timed status; ordinary GET scripts stay byte-identical", () => {
  const plan = JSON.parse(readFileSync(join(here, "example/plan.json")));
  const w = plan.workloads[0], r = w.request, original = readFileSync(join(here, "get.lua"));
  const dir = fresh(), saved = join(dir, "plan.json"), lua = join(dir, "request.lua");
  const headers = join(dir, "headers.txt"), mask = join(dir, "mask.json");
  const admit = (script, status) => {
    writeFileSync(saved, JSON.stringify(plan));
    writeFileSync(lua, script);
    writeFileSync(headers, headerBytes(r));
    writeFileSync(mask, maskBytes(w.mask));
    return spawnSync(process.execPath, [join(here, "answers.mjs"), "wire", "start", saved, w.name, lua, status, r.path, headers, mask], { encoding: "utf8" });
  };
  assert.deepEqual(requestScript(r), original);
  w.status = 404;
  assert(problems(plan).some(x => x.includes("needs request.countStatus")));
  assert.deepEqual(problems(plan, { historical: true }), []);
  assert.match(admit(original, "404").stderr, /needs request.countStatus/);
  r.countStatus = 404;
  assert.deepEqual(problems(plan), []);
  assert.throws(() => checkScript(r, original), /not the kit's script/);
  const exact = requestScript(r);
  assert.equal(admit(exact, "404").status, 0);
  assert.match(admit(exact, "200").stderr, /effective GET status differs/);
  assert.equal(checkScript(r, exact), null); // No change to the pre-turn single GET capture.
  r.batch = 1;
  assert.deepEqual(problems(plan), []);
  assert.equal(admit(requestScript(r), "404").status, 0);
  r.batch = 2;
  assert(problems(plan).some(x => x.includes("one request per write")));
  assert.match(admit(exact, "404").stderr, /one request per write/);
  assert.throws(() => requestScript(r), /one request per write/);
  delete r.batch;
  r.countStatus = 500;
  assert(problems(plan).some(x => x.includes("must match")));
  assert.throws(() => checkScript(r, exact), /not the kit's script/);
  for (const invalid of [200, 600, 404.5, "404", null]) {
    r.countStatus = invalid;
    assert(problems(plan).length);
    assert.throws(() => requestScript(r), /invalid request.countStatus/);
  }
});

test("a closing refusal is only one reply to a two-request batch", async (t) => {
  const r = { path: "/", headers: [], batch: 2 };
  const s = await batchServer(t, socket => socket.end("HTTP/1.1 404 Not Found\r\nContent-Length: 1\r\nConnection: close\r\n\r\n3"), r);
  await assert.rejects(readBatch(s.port, r), /connection closed after 1 of 2 whole replies/);
  assert.deepEqual(s.requests, [wireBytes(r, s.port)]);
  assert.doesNotThrow(() => requestScript(r));
  assert.throws(() => requestScript({ ...r, countStatus: 404 }), /one request per write/);
});

test("wrk distinguishes the expected refusal from another error or an unexpected success", {
  skip: process.env.CORTEN_TEST_WRK !== "1" && "set CORTEN_TEST_WRK=1 on a host with wrk",
}, async () => {
  const dir = fresh(), script = join(dir, "request.lua");
  writeFileSync(script, requestScript({ path: "/", headers: [], countStatus: 404 }));
  for (const other of [404, 500, 200]) {
    let n = 0;
    const s = await serving((_, res) => {
      res.writeHead(++n === 5 ? other : 404, { "Content-Length": "1" });
      res.end("3");
    });
    try {
      const output = await new Promise((resolve, reject) => execFile("wrk",
        ["-t2", "-c4", "-d1s", "-s", script, `http://127.0.0.1:${s.port}/`], { timeout: 10000 },
        (err, stdout) => err ? reject(err) : resolve(Buffer.from(stdout))));
      assert(n > 5);
      if (other === 404) assert(Number(turn(Buffer.from(PERF), output, "cycles:u", "loopback").requests) > 5);
      else assert.throws(() => turn(Buffer.from(PERF), output, "cycles:u", "loopback"), /errors in loopback/);
    } finally { await s.close(); }
  }
});
test("a turn is recorded only from exactly one complete RESULT line of decimal counts and each event once, a count above zero at 100%", () => {
  const ok = (perf, wrk, events = "cycles:u") => turn(Buffer.from(perf, "latin1"), Buffer.from(wrk, "latin1"), events, "pair 1 base");
  const no = (perf, wrk, word, events) => assert.throws(() => ok(perf, wrk, events), (e) => e instanceof Refusal && e.message.includes(word), `${word}: ${JSON.stringify([perf, wrk])}`);
  assert.deepEqual(ok(PERF, RESULT), { requests: "100", values: ["12345"] });
  assert.deepEqual(ok("7,,L1-icache-load-misses,9,100,,\n", RESULT, "L1-icache-load-misses:u"), { requests: "100", values: ["7"] });
  assert.deepEqual(ok(`# started\n\0\n${PERF}`, `noise\n${RESULT}`), { requests: "100", values: ["12345"] });
  // Two incomplete RESULT lines, which joined would make six counts; one cut short at the end; none.
  no(PERF, "RESULT 100 0 0\nRESULT 0 0 0\n", "2 RESULT lines");
  no(PERF, "RESULT 100 0 0 0 0 0", "is not complete");
  no(PERF, `${RESULT}RESULT 1`, "is not complete");
  no(PERF, "", "no RESULT line");
  for (const r of ["RESULT 100 0 0 0 0\n", "RESULT 1e3 0 0 0 0 0\n", "RESULT 100 0 0 0 0 0 \n", "RESULT 100\t0 0 0 0 0\n", "RESULT 100 0 0 0 0 0\r\n"]) no(PERF, r, "is not six decimal counts");
  no(PERF, "RESULT 100 0 1 0 0 0\n", "errors in pair 1 base");
  no(PERF, "RESULT 0 0 0 0 0 0\n", "no requests in pair 1 base");
  // A percentage that is not one, or not 100; a count that is not one, or zero; an event twice or not at all.
  for (const pct of ["100oops", "99.99", "100.01", "", "1e2", "+100", "100 ", "0x64", "99.99999999999999999", "100.000", "100.0"]) no(PERF.replace("100.00", pct), RESULT, "counter not at 100%");
  // A row that does not end with a newline is not a complete row, however it ends.
  no("12345,,cycles:u,1000,100", RESULT, "does not end with a complete row");
  no(`${PERF}12345,,cycles:u,1000,100`, RESULT, "does not end with a complete row");
  for (const v of ["0", "12a", "<not counted>", "-1", ""]) no(PERF.replace("12345", v), RESULT, "unusable counter");
  no(`${PERF}${PERF}`, RESULT, "not reported once");
  no("", RESULT, "not reported once");
});

test("a turn's perf and wrk output go to the raw log byte for byte, a NUL included, and its row to the CSV only when it is one to record", () => {
  const dir = fresh(), perf = join(dir, "turn.perf"), wrk = join(dir, "turn.wrk"), raw = join(dir, "raw.log"), csv = join(dir, "counts.csv");
  const run = (p, w) => { writeFileSync(perf, p); writeFileSync(wrk, w); return spawnSync(process.execPath, [join(here, "answers.mjs"), "turn", "turns: plain", perf, wrk, "cycles:u", "1", "base", raw, csv], { encoding: "utf8" }); };
  const odd = Buffer.from(`# \0 \xff\n${PERF}`, "latin1"), good = run(odd, RESULT);
  assert.equal(good.status, 0, good.stderr);
  assert.deepEqual(readFileSync(raw), Buffer.concat([Buffer.from("## pair 1 base\n"), odd, Buffer.from(RESULT)]));
  assert.equal(readFileSync(csv, "utf8"), "1,base,100,12345\n");
  const bad = run(PERF.replace("100.00", "100oops"), RESULT);
  assert.equal(bad.status, 1);
  assert.ok(bad.stderr.includes("turns: plain: counter not at 100% in pair 1 base: cycles:u"), bad.stderr);
  assert.equal(readFileSync(csv, "utf8"), "1,base,100,12345\n", "a row was recorded for a turn that is not one");
});

test("two CPU-active workers must both serve wrk before the turn and its digest are recorded", () => {
  const dir = fresh(), perf = join(dir, "turn.perf"), wrk = join(dir, "turn.wrk"), csv = join(dir, "counts.csv");
  writeFileSync(perf, PERF);
  writeFileSync(wrk, RESULT);
  const scope = "a".repeat(64);
  const sample = (ticks, counts) => JSON.stringify({ cpus: "2,3", workers: counts.map((served, i) =>
    ({ tid: String(i + 1), start: "123", ticks, served })) });
  const record = (counts) => {
    const log = `${scope} 1 base\n${sample(0, [0, 0])}\n${sample(10, counts)}\n`;
    writeFileSync(perf + ".tools.log", log);
    const result = spawnSync(process.execPath, [join(here, "answers.mjs"), "turn", "turns: multiworker",
      perf, wrk, "cycles:u", "1", "base", join(dir, "raw.log"), csv, "2,3", scope], { encoding: "utf8" });
    return { ...result, log };
  };
  const idle = record([100, 0]);
  assert.equal(idle.status, 1);
  assert.match(idle.stderr, /multiworker unavailable: corten-core-1 did not prove a 10% request share/);
  assert.ok(!existsSync(csv));
  const both = record([70, 30]);
  assert.equal(both.status, 0, both.stderr);
  assert.equal(readFileSync(csv, "utf8"), `1,base,100,12345,${sha256(both.log)}\n`);
});

test("masked: Date left out, each masked header's line its name and <masked>, whatever case it was sent in, and every other byte as received", () => {
  const raw = Buffer.from("HTTP/1.1 200 OK\r\nDate: x\r\nETag: 1\r\netag: 2\r\nx-a:\t1 \r\nx-b: caf\xe9\r\n\r\n", "latin1");
  assert.deepEqual(masked(raw, [{ header: "etag" }]), Buffer.from("HTTP/1.1 200 OK\netag: <masked>\netag: <masked>\nx-a:\t1 \nx-b: caf\xe9\n\n", "latin1"));
});

test("masked: a masked header is hidden in the final response's block alone, never in an interim 1xx block or a trailer after the final block, so two answers whose early hints differ in it differ", () => {
  const mask = [{ header: "link" }];
  const raw = (css, n, trailer) => Buffer.from(`HTTP/1.1 103 Early Hints\r\nLink: </${css}.css>; rel=preload\r\nDate: x\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nLink: <${n}>\r\nDate: y\r\n\r\nLink: ${trailer}\r\n`, "latin1");
  assert.deepEqual(masked(raw("a", 1, "t1"), mask), Buffer.from("HTTP/1.1 103 Early Hints\nLink: </a.css>; rel=preload\n\nHTTP/1.1 200 OK\nTransfer-Encoding: chunked\nlink: <masked>\n\nLink: t1\n", "latin1"));
  assert.ok(!masked(raw("a", 1, "t"), mask).equals(masked(raw("b", 1, "t"), mask)), "103s that differ in a masked header compared the same");
  assert.ok(!masked(raw("a", 1, "t1"), mask).equals(masked(raw("a", 1, "t2"), mask)), "trailers that differ in a masked header compared the same");
  assert.ok(masked(raw("a", 1, "t"), mask).equals(masked(raw("a", 2, "t"), mask)), "final blocks that differ only in a masked header compared different");
  // Two interim blocks: both left as sent.
  const two = Buffer.from("HTTP/1.1 100 Continue\r\nLink: 0\r\n\r\nHTTP/1.1 103 Early Hints\r\nLink: 1\r\n\r\nHTTP/1.1 200 OK\r\nLink: 2\r\n\r\n", "latin1");
  assert.deepEqual(masked(two, mask), Buffer.from("HTTP/1.1 100 Continue\nLink: 0\n\nHTTP/1.1 103 Early Hints\nLink: 1\n\nHTTP/1.1 200 OK\nlink: <masked>\n\n", "latin1"));
});
