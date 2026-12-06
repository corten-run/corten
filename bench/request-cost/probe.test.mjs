// node --test bench/request-cost/probe.test.mjs
// The client against a stand-in server; it needs no probe.
import assert from "node:assert/strict";
import { once } from "node:events";
import net from "node:net";
import test from "node:test";
import { mkdtempSync, appendFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Connection, send, sendEach } from "./probe.mjs";
import { cases, postReadBounds } from "./requests.mjs";
import { checkPostReads, checkRefusalClose, checkSplitReads, followReads, POST_CLOSE_SEQUENCE, REFUSAL_CLOSE_SEQUENCE } from "./split-reads.mjs";

test("the live trace waits for a complete successful receive on the accepted descriptor", async () => {
  const dir = mkdtempSync(join(tmpdir(), "split-reads-"));
  const path = join(dir, "trace");
  writeFileSync(path, "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0xa)\n" +
    "SYSCALL[7,1](45) sys_recvfrom ( 8, 0x20, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x1)\n" +
    "SYSCALL[7,1](45) sys_recvfrom ( 10, 0x20, 128, 0, 0x0, 0x0 ) --> [async] ...\nSYSCALL[7,1](45) ... [async] --> Success(0x");
  const reads = followReads(path);
  try {
    const waiting = reads.through(37, 1000);
    appendFileSync(path, "25)\n");
    await waiting;
    await assert.rejects(reads.through(38, 10), /read 37 bytes, expected 38/);
    await assert.rejects(reads.through(36, 10), /across the split/);
  } finally {
    reads.close();
    rmSync(dir, { recursive: true });
  }
});

test("reset evidence requires ECONNRESET on the accepted socket after the request", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "reset-reads-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, "trace");
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0x4)";
  const recv = (result, fd = 4, size = 128) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x123, ${size}, 0, 0x0, 0x0 ) [sync] --> ${result}`;
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const close = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const reset = recv("Failure(0x68)");
  const whole = recv("Success(0x4)");
  for (const [label, ok, body] of [
    ["reset", true, [whole, recv("Failure(0xb)"), reset]],
    ["EOF", false, [whole, recv("Success(0x0)")]],
    ["other descriptor", false, [whole, recv("Failure(0x68)", 8)]],
    ["timeout", false, [whole, recv("Failure(0x6e)")]],
    ["missing", false, [whole]],
    ["malformed errno", false, [whole, recv("Failure(0x68not-an-errno)")]],
    ["impossible length", false, [recv("Success(0x4)", 4, 1), reset]],
    ["EOF before reset", false, [whole, recv("Success(0x0)"), reset]],
    ["shut-write before reset", false, [whole, shut, reset]],
  ]) await t.test(label, async () => {
    writeFileSync(path, [accept, ...body, close, ""].join("\n"));
    const reads = followReads(path, true, "reset");
    try {
      const observed = reads.resetClosed(1, 4, AbortSignal.timeout(500));
      if (ok) {
        await observed;
        await assert.rejects(reads.resetClosed(1, 5, AbortSignal.timeout(500)), /does not prove a reset/);
      } else await assert.rejects(observed, label === "malformed errno" ? /malformed syscall result/ : /does not prove a reset/);
    } finally { reads.close(); }
  });
});

test("reads may divide a piece but never cross a cut or omit a request", async () => {
  const reads = (/** @type {number[]} */ sizes) => ["SYSCALL[7,1](288) sys_accept4 ( 3, 0x123, 0x234, 526336 ) [sync] --> Success(0x4)", ...sizes.flatMap((n) => [
    "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x123, 128, 0, 0x0, 0x0 ) --> [async] ...",
    `SYSCALL[7,1](45) ... [async] --> Success(0x${n.toString(16)})`,
  ])];
  await checkSplitReads(reads([2, 1, 2, 3, 2]), [3, 5], 2);
  await assert.rejects(checkSplitReads(reads([4, 1]), [3, 5], 1), /across the split at 3/);
  await assert.rejects(checkSplitReads(reads([3]), [3, 5], 1), /0 of 1/);
});

test("post-body evidence binds a read behind the head to every serial socket", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x123, 0x234, 526336 ) [sync] --> Success(0x4)";
  const recv = (/** @type {number} */ n, fd = 4) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x123, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x${n.toString(16)})`;
  const trace = (...sizes) => [accept, recv(7, 8), ...sizes.map((n) => recv(n))];
  const plan = { head: 4, bodyEnd: 8, end: 13, connections: 2 };
  // The accepted descriptor can be reused after the first connection ends.
  assert.deepEqual(await checkPostReads([...trace(2, 2, 1, 8), ...trace(4, 9)], plan), { head: 4, end: 13, starts: [1, 0] });
  await assert.rejects(checkPostReads([...trace(5, 8), ...trace(4, 9)], plan), /crosses the planned cut on connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 4, 5), ...trace(4, 9)], plan), /through the tail of connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 8), ...trace(4, 9)], plan), /through the tail of connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 9), ...trace(4, 10)], plan), /crosses the planned cut on connection 2/);
  await assert.rejects(checkPostReads(trace(4, 9), plan), /accepted 1 of 2/);
  await assert.rejects(checkPostReads([...trace(4, 9), ...trace(4, 9), ...trace(4, 9)], plan), /more than 2 connections/);
});

test("a held FIN needs the first post-shutdown read to wait and the same socket to read EOF", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x1, 0x2, 526336 ) [sync] --> Success(0x4)";
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const recv = (/** @type {string} */ result, size = 128, fd = 4) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x1, ${size}, 0, 0x0, 0x0 ) [sync] --> ${result}`;
  const ready = [accept, recv("Success(0x4)"), recv("Success(0x9)")];
  const waiting = recv("Failure(0xb)", 1);
  const eof = recv("Success(0x0)");
  const closed = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const reuse = "SYSCALL[7,1](41) sys_socket ( 2, 1, 0 ) [sync] --> Success(0x4)";
  const plan = { head: 4, bodyEnd: 8, end: 13, connections: 2, heldFin: true };
  const good = [...ready, shut, waiting, eof, closed];
  assert.deepEqual(await checkPostReads([...good, reuse, recv("Success(0x1)"), ...good], plan),
    { head: 4, end: 13, starts: [0, 0], close: POST_CLOSE_SEQUENCE, drained: 2 });
  for (const bad of [
    [...ready, waiting, shut, eof, closed],
    [...ready, shut.replace("4, 1", "8, 1"), waiting, eof, closed],
    [...ready, shut, recv("Failure(0xb)", 1, 8), eof, closed],
    [...ready, shut, recv("Success(0x0)", 1), waiting, closed],
    [...ready, shut, waiting, closed],
    [...ready, shut, waiting, closed, reuse, shut, eof, closed],
    [...ready, shut, waiting, recv("Success(0x0)", 0), closed],
    [...ready, shut, waiting, eof, closed.replace("4 )", "8 )")],
  ]) {
    await assert.rejects(checkPostReads([...good, ...bad], plan), /waiting read and then FIN on connection 2/);
  }
  const dir = mkdtempSync(join(tmpdir(), "post-close-"));
  const path = join(dir, "trace");
  writeFileSync(path, ready.slice(0, 2).join("\n") + "\n");
  const live = followReads(path, true, true);
  try {
    await live.through(4, 100);
    appendFileSync(path, [ready[2], shut, waiting].join("\n"));
    const expired = (/** @type {Error} */ error) => ["AbortError", "TimeoutError"].includes(error.name);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expired);
    appendFileSync(path, "\n");
    await live.waitingForFin(1, AbortSignal.timeout(100));
    appendFileSync(path, eof + "\n");
    await assert.rejects(live.drained(1, AbortSignal.timeout(12)), expired);
    appendFileSync(path, closed + "\n");
    await live.drained(1, AbortSignal.timeout(100));
    await assert.rejects(live.waitingForFin(2, AbortSignal.timeout(12)), expired);
  } finally {
    live.close();
    rmSync(dir, { recursive: true });
  }
});

test("standalone refusal counts need a serving reactor turn before EOF, on every serial socket", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x1, 0x2, 526336 ) [sync] --> Success(0x4)";
  const read = "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x1, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x12)";
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const waiting = "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x1, 1, 0, 0x0, 0x0 ) [sync] --> Failure(0xb)";
  const park = "SYSCALL[7,1](232) sys_epoll_wait ( 3, 0xabc, 1024, 35 ) --> [async] ...";
  const ready = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const timeout = ready.replace("0x1", "0x0");
  const eof = read.replace("0x12", "0x0");
  const closed = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const request = [accept, read, shut];
  const good = [...request, waiting, park, ready, eof, closed];
  const plan = { end: 18, connections: 2 };
  const stillWaiting = waiting.replace("1, 0,", "4096, 0,");
  const twoReadyPolls = [...request, waiting, stillWaiting, park, ready.replace("0x1", "0x2"), stillWaiting, park, ready, eof, closed];
  assert.deepEqual(await checkRefusalClose([...good, ...twoReadyPolls], plan),
    { end: 18, close: REFUSAL_CLOSE_SEQUENCE, drained: 2 });
  // An observed timeout and a later completed poll do not identify what woke the reactor.
  assert.deepEqual(await checkRefusalClose([...good, ...request, waiting, park, timeout, park, ready, eof, closed], plan),
    { end: 18, close: REFUSAL_CLOSE_SEQUENCE, drained: 2 });
  for (const bad of [
    [accept, shut, waiting, park, ready, read, eof, closed],
    [...request, waiting, park, timeout, park, eof, closed],
    [...request, waiting, park, park, ready, eof, closed],
    [...request, waiting, park, eof, ready, closed],
    [...request, waiting, park, ready.replace("(232)", "(281)"), eof, closed],
    [...request, waiting, park, ready.replace("Success(0x1)", "Failure(0x4)"), eof, closed],
    [...request, waiting, park, eof, closed],
    [park, ...request, waiting, eof, closed],
    [...request, park, waiting, eof, closed],
    [...request, waiting, eof, park, closed],
    [...request, waiting, park.replace(",1]", ",2]"), eof, closed],
    [...request, waiting, park.replace("35 )", "0x0 )"), eof, closed],
    [...request, waiting.replace("( 4,", "( 9,"), park, eof, closed],
    [...request, waiting, park, eof.replace("( 4,", "( 9,"), closed],
    [...request, waiting, park, eof],
    [accept, shut, waiting, park, eof, closed],
    [...request, waiting, park, accept, eof, closed],
  ]) {
    await assert.rejects(checkRefusalClose([...good, ...bad], plan), /does not prove the request, reactor turn and FIN on connection 2/);
  }
  await assert.rejects(checkRefusalClose(good, plan), /accepted 1 of 2/);

  const dir = mkdtempSync(join(tmpdir(), "refusal-close-"));
  const trace = join(dir, "trace");
  writeFileSync(trace, [...request, waiting, park.replace("35 )", "0 )")].join("\n") + "\n");
  const live = followReads(trace, true, "parked");
  try {
    const expires = (/** @type {Error} */ error) => ["AbortError", "TimeoutError"].includes(error.name);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, park);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, "\n");
    await live.waitingForFin(1, AbortSignal.timeout(100));
    appendFileSync(trace, ready + "\n" + eof + "\n");
    await assert.rejects(live.drained(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, closed + "\n");
    await live.drained(1, AbortSignal.timeout(100));
    appendFileSync(trace, [...request, eof, park, closed].join("\n") + "\n");
    await assert.rejects(live.waitingForFin(2, AbortSignal.timeout(100)), /does not prove a reactor turn with held FIN/);
  } finally {
    live.close();
    rmSync(dir, { recursive: true });
  }
});

test("the live post turnover holds the body until its own head is read, then records both replies", async (t) => {
  const name = "post-long-many-fields";
  const make = /** @type {typeof cases[string]} */ (cases[name]).request;
  const sockets = new Set();
  const server = net.createServer((socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    const local = make(/** @type {number} */ (socket.localPort));
    const { head } = postReadBounds(local);
    let bytes = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      bytes = Buffer.concat([bytes, chunk]);
      if (bytes.length === head) {
        assert.deepEqual(bytes, local.subarray(0, head));
        server.emit("head");
      }
      if (bytes.length < local.length) return;
      assert.deepEqual(bytes, local);
      socket.end(ok("23") + ok("", "Connection: close\r\n", "431 Request Header Fields Too Large"));
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of sockets) socket.destroy(); server.close(resolve); }));
  const port = /** @type {net.AddressInfo} */ (server.address()).port;
  const got = await sendEach(name, port, 3, 1500, {
    async headRead() { await once(server, "head", { signal: AbortSignal.timeout(1200) }); },
  });
  assert.equal(got.latin1Slice(), (ok("23") + ok("", "Connection: close\r\n", "431 Request Header Fields Too Large")).replaceAll("date: now", "date: -"));
});

const ok = (/** @type {string} */ body, more = "", status = "200 OK") => `HTTP/1.1 ${status}\r\ncontent-length: ${body.length}\r\ndate: now\r\n${more}\r\n${body}`;

test("quiet timeout receives the complete request and FIN before checking the versioned 503", async (t) => {
  const sockets = new Set();
  const received = [];
  let reply = "";
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    let request = "";
    socket.on("data", (bytes) => { request += bytes.latin1Slice(); });
    socket.on("end", () => {
      received.push(request);
      socket.end(reply);
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => {
    for (const socket of sockets) socket.destroy();
    server.close();
  });
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const policy = "Cache-Control: private, no-store\r\n";
  const full = ok("", `Connection: close\r\n${policy}`, "503 Service Unavailable");
  const old = ok("", policy, "503 Service Unavailable").replace("HTTP/1.1", "HTTP/1.0");
  for (const [name, answer] of [["quiet-timeout-own", full], ["quiet-timeout-10-own", old]]) {
    assert.ok(name && answer);
    reply = answer;
    assert.equal((await sendEach(name, port, 1, 1500)).latin1Slice(), answer.replace("date: now", "date: -"));
    assert.equal(received.pop(), cases[name]?.request(port).latin1Slice());
  }
  reply = old;
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /not a 503/);
  reply = old.replace(policy, `Connection: close\r\n${policy}`);
  await assert.rejects(sendEach("quiet-timeout-10-own", port, 1, 1500), /unexpected Connection field/);
  reply = full.replace(policy, "");
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /Cache-Control/);
  reply = ok("x", `Connection: close\r\n${policy}`, "503 Service Unavailable");
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /not the body/);
});

/**
 * A server that answers each GET it reads with `answer(n)`, n counting from 0 over the
 * connection, and notes how many requests each read brought.
 * @param {(n: number) => string | null} answer null closes the connection instead
 */
async function standIn(answer) {
  /** @type {number[]} */
  const reads = [];
  const server = net.createServer((socket) => {
    let unread = "";
    let n = 0;
    socket.on("data", (chunk) => {
      unread += chunk.latin1Slice();
      const requests = unread.split("\r\n\r\n");
      unread = /** @type {string} */ (requests.pop());
      reads.push(requests.length);
      for (const _ of requests) {
        const next = answer(n++);
        if (next === null) return void socket.destroy();
        socket.write(Buffer.from(next, "latin1"));
      }
    });
    socket.on("error", () => {});
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = /** @type {net.AddressInfo} */ (server.address()).port;
  return { port, reads, close: () => new Promise((resolve) => server.close(resolve)) };
}

/** `send` to a stand-in that answers as `answer` says. */
async function sending(/** @type {(n: number) => string | null} */ answer, /** @type {string} */ name, /** @type {number} */ count, depth = 1) {
  const server = await standIn(answer);
  const connection = await Connection.open(server.port);
  try {
    return { first: await send(connection, name, count, depth), reads: server.reads };
  } finally {
    connection.socket.destroy();
    await server.close();
  }
}
const total = (/** @type {number[]} */ reads) => reads.reduce((sum, read) => sum + read, 0);

test("send writes every request, one after each answer, and gives the first answer masked", async () => {
  const { first, reads } = await sending(() => ok("3"), "get", 12);
  assert.equal(total(reads), 12);
  assert.equal(Math.max(...reads), 1);
  assert.equal(String(first), "HTTP/1.1 200 OK\r\ncontent-length: 1\r\ndate: -\r\n\r\n3");
});

test("turnover sends one request per socket and receives the bytes through server EOF", async (t) => {
  const received = [];
  let connections = 0;
  const reply = Buffer.from("HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\ndate: now\r\n\r\n\x88\x00", "latin1");
  const live = new Set();
  let mode = "complete";
  const server = net.createServer((socket) => {
    connections += 1;
    live.add(socket);
    socket.on("error", () => {});
    socket.on("close", () => live.delete(socket));
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.includes("\r\n\r\n")) return;
      received.push(request);
      request = "";
      socket.write(reply.subarray(0, -1));
      setImmediate(() => {
        if (mode === "complete") socket.end(reply.subarray(-1));
        else if (mode === "short") socket.end();
        else socket.write(reply.subarray(-1));
      });
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of live) socket.destroy(); server.close(resolve); }));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const got = await sendEach("switch", port, 3, 1500);
  assert.equal(connections, 3);
  assert.deepEqual(received, Array(3).fill(cases.switch?.request(port).latin1Slice()));
  assert.equal(got.latin1Slice(), reply.latin1Slice().replace("date: now", "date: -"));
  mode = "short";
  await assert.rejects(sendEach("switch", port, 1, 1500), /not the body/);
  mode = "held";
  await assert.rejects(sendEach("switch", port, 1, 150), /did not close/);
});

test("a reset turnover reads each kept answer before sending RST", async (t) => {
  let replies = 0;
  const resets = [];
  let body = "3";
  const server = net.createServer((socket) => {
    resets.push(once(socket, "close").catch((error) => error.code));
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.endsWith("\r\n\r\n")) return;
      assert.equal(request, cases["reset-own"]?.request(/** @type {number} */ (socket.localPort)).latin1Slice());
      replies++;
      socket.write(ok(body));
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  await sendEach("reset-own", port, 3, 1500);
  assert.equal(replies, 3);
  assert.deepEqual(await Promise.all(resets), Array(3).fill("ECONNRESET"));
  body = "4";
  await assert.rejects(sendEach("reset-own", port, 1, 1500), /not the body/);
});

test("a silent turnover requires clean server EOF and rejects any reply byte", async (t) => {
  const name = "unsendable-head-own";
  const received = [];
  let mode = "empty";
  const server = net.createServer((socket) => {
    socket.on("error", () => {});
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.includes("\r\n\r\n")) return;
      received.push(request);
      if (mode === "empty") socket.end();
      else if (mode === "partial") socket.end("H");
      else if (mode === "reset") socket.resetAndDestroy();
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  assert.deepEqual(await sendEach(name, port, 3, 1500), Buffer.alloc(0));
  assert.deepEqual(received, Array(3).fill(cases[name]?.request(port).latin1Slice()));
  mode = "partial";
  await assert.rejects(sendEach(name, port, 1, 1500), /expected no answer bytes/);
  mode = "reset";
  await assert.rejects(sendEach(name, port, 1, 1500), /ECONNRESET|did not close cleanly/);
  mode = "held";
  await assert.rejects(sendEach(name, port, 1, 150), /did not close/);
});

test("send writes whole batches of the depth, each after the answers to the one before", async () => {
  const { reads } = await sending(() => ok("ok"), "pipeline", 10, 4);
  assert.equal(total(reads), 8);
  assert.ok(Math.max(...reads) <= 4, `a read brought ${Math.max(...reads)} requests`);
});

test("an empty queue sampled before arrival is not a read", async () => {
  const server = await standIn(() => null);
  const connection = await Connection.open(server.port);
  try {
    connection.write(Buffer.from("abc"));
    const samples = ["0 0 bytes_received:2", "0 0 bytes_received:3", "3 0 bytes_received:3", "0 0 bytes_received:3"];
    await connection.waitForRead(async () => {
      assert.ok(samples.length, "read after the drain");
      return `ESTAB ${samples.shift()}`;
    });
    assert.deepEqual(samples, []);
  } finally {
    connection.socket.destroy();
    await server.close();
  }
});

test("the long head in pieces waits for a read before each next write", async () => {
  for (const name of ["unstaged-any-long-split", "unstaged-any-long-split-own"]) {
    const connection = new Connection(new net.Socket(), 8123);
    const writes = /** @type {Buffer[]} */ ([]);
    const readAt = /** @type {number[]} */ ([]);
    connection.write = (bytes) => { writes.push(bytes); };
    connection.waitForRead = async () => { readAt.push(Buffer.concat(writes).length); };
    connection.answer = async () => Buffer.from(ok("3"));
    await send(connection, name, 1);
    const whole = /** @type {typeof cases[string]} */ (cases["unstaged-any-long"]).request(8123);
    assert.deepEqual(Buffer.concat(writes), whole);
    assert.deepEqual(readAt, [37, 2048, whole.length - 2]);
    assert.deepEqual(writes.map((piece) => piece.length), [37, 2011, whole.length - 2050, 2]);
    assert.equal(writes[3]?.latin1Slice(), "\r\n");
    await assert.rejects(send(connection, name, 2, 2), /one split head at a time/);
    connection.socket.destroy();
  }
});

test("send refuses an answer that is not the case's", async () => {
  await assert.rejects(sending((n) => (n === 5 ? ok("3", "", "404 Not Found") : ok("3")), "get", 12), /get: not a 200: HTTP\/1\.1 404 Not Found/);
  await assert.rejects(sending((n) => (n === 5 ? ok("4") : ok("3")), "get", 12), /get: not the body of get: "4"/);
  await assert.rejects(sending(() => ok("3", "content-encoding: zstd\r\n"), "get", 12), /get: Content-Encoding zstd, not none/);
});

test("send refuses an answer of another length than the first", async () => {
  await assert.rejects(sending((n) => (n === 5 ? ok("3", "x-more: 1\r\n") : ok("3")), "get", 12), /an answer of another length than the first/);
});

test("an answer that never comes because the server closed is an error, not a wait", async () => {
  await assert.rejects(sending((n) => (n === 2 ? null : ok("3")), "get", 12), /the probe closed the connection|ECONNRESET/);
});

test("an answer that never comes, the connection still open, is an error once nothing has come for the connection's patience", async () => {
  const server = await standIn((n) => (n === 2 ? "" : ok("3")));
  const connection = await Connection.open(server.port);
  connection.patience = 150;
  // A client that waits without end must fail this test, not keep it waiting: after 5 seconds
  // the socket is destroyed, which ends the wait with another error than the one expected.
  const bound = setTimeout(() => connection.socket.destroy(), 5000);
  try {
    await assert.rejects(send(connection, "get", 12), /no answer from the probe in 0\.15 s/);
    assert.equal(connection.closed, false);
  } finally {
    clearTimeout(bound);
    connection.socket.destroy();
    await server.close();
  }
});
