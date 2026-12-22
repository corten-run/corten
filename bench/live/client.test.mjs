import assert from "node:assert/strict";
import http from "node:http";
import { test } from "node:test";
import { load } from "./client.mjs";

/** A live app of a few lines: `deliver` says how many times client `n` gets message `seq`. */
async function app(t, { deliver = () => 1, cut = () => false, holdMs = 0 } = {}) {
  const log = [], streams = new Map();
  let opened = 0;
  const send = ({ stream, n }, seq) => {
    const { body } = log[seq - 1];
    for (let i = 0; i < deliver(n, seq); i += 1) stream.write(`id: 1-${seq}\ndata: {"seq":${seq + 1000},"rows":[${body}]}\n\n`);
    if (cut(n, seq)) stream.destroy();
  };
  const server = http.createServer((req, res) => {
    const { pathname, searchParams } = new URL(req.url, "http://app");
    if (req.method === "POST") {
      let body = "";
      req.on("data", (chunk) => { body += chunk; }).on("end", () => {
        log.push({ body });
        assert.equal(JSON.parse(body).seq, log.length);
        for (const client of streams.values()) send(client, log.length);
        setTimeout(() => res.writeHead(204).end(), holdMs);
      });
    } else if (pathname === "/feed") {
      res.end(JSON.stringify({ epoch: "1", seq: log.length }));
    } else {
      const client = { stream: res, n: opened };
      opened += 1;
      res.writeHead(200, { "content-type": "text/event-stream" }).flushHeaders();
      if (searchParams.has("since")) for (let seq = Number(searchParams.get("since").split("-")[1]) + 1; seq <= log.length; seq += 1) send(client, seq);
      streams.set(res, client);
      res.on("close", () => streams.delete(res));
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  t.after(() => { server.closeAllConnections(); server.close(); });
  return `http://127.0.0.1:${server.address().port}`;
}

const settings = { transport: "sse", path: "/prices", clients: [4, 8], rate: 20, warm: 0.2, seconds: 1, threads: 2, backMs: 5000 };
let cpuMs = 0;
const stats = async () => ({ cpuMs: cpuMs += 100, memory: 1 });

test("every message to every client is counted once, and every client comes back", async (t) => {
  const { levels, reconnect } = await load({ base: await app(t), ...settings }, stats);
  assert.deepEqual(levels.map((l) => [l.clients, l.connected, l.missed, l.repeated, l.dropped, l.publishErrors]), [[4, 4, 0, 0, 0, 0], [8, 8, 0, 0, 0, 0]]);
  for (const { clients, published, deliveredPerSecond, cpuUsPerDelivery, delayMs } of levels) {
    assert.ok(published >= 15 && published <= 20, `${published} published`);
    assert.ok(Math.abs(deliveredPerSecond - clients * published) <= clients * 2, `${deliveredPerSecond} delivered/s`);
    assert.ok(Math.abs(cpuUsPerDelivery - 100_000 / (clients * published)) < 100_000 / (clients * published) * 0.15);
    assert.ok(delayMs.p50 > 0 && delayMs.p50 <= delayMs.p99 && delayMs.p99 < 1000);
  }
  assert.equal(reconnect.back, 8);
  assert.ok(reconnect.halfMs > 0 && reconnect.halfMs <= reconnect.allMs);
});

test("a message the app skips, repeats or drops a connection on is reported", async (t) => {
  // The first level's messages start after the warm-up's, which are at most four.
  const base = await app(t, { deliver: (n, seq) => seq === 10 ? n === 0 ? 0 : n === 1 ? 2 : 1 : 1, cut: (n, seq) => n === 2 && seq === 12 });
  const { levels: [level] } = await load({ base, ...settings, clients: [4] }, stats);
  assert.equal(level.repeated, 1);
  assert.equal(level.dropped, 1);
  assert.ok(level.missed > 1, "the skipped message and those sent while the dropped client was away");
});

test("a message the app holds up counts its wait", async (t) => {
  const { levels: [level] } = await load({ base: await app(t, { holdMs: 100 }), ...settings, clients: [4] }, stats);
  assert.ok(level.published <= 11, "the app answers half as fast as messages are due");
  assert.ok(level.delayMs.p99 > 300, `p99 ${level.delayMs.p99} ms`);
});

test("a Corten client resumes from its cursor and misses nothing", async (t) => {
  const { levels, reconnect } = await load({ base: await app(t), ...settings, transport: "feed", path: "/feed", clients: [4] }, stats);
  assert.equal(levels[0].missed, 0);
  assert.deepEqual([reconnect.back, reconnect.missed], [4, 0]);
});

test("clients that never come back are not a recovery time", async (t) => {
  let went = false;
  const base = await app(t, { deliver: (n) => n < 4 || (went = true) && n !== 5 ? 1 : 0 });
  const { reconnect } = await load({ base, ...settings, clients: [4], backMs: 1500 }, stats);
  assert.ok(went);
  assert.equal(reconnect.back, 3);
  assert.equal(reconnect.allMs, null);
});
