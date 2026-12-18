// Peak resident memory of the probe with many idle connections and then some active ones, for
// corten-run/corten#3435 (lending idle connections' buffers). Copy it into bench/request-cost of
// a checkout whose kit it uses, and run it as idle.mjs is run:
//
//   REQUEST_COST_NATIVE=1 node bench/request-cost/mixed.mjs <probe binary> [--cpu 3] [--port 8080]
//
// It starts the probe as idle.mjs does (case pipeline-own, jemalloc preloaded), warms it, opens
// 5,000 connections with one request each and leaves them idle for 10 seconds (past the 6-second
// mark at which a connection lends its buffers to its thread), then opens 5,000 more with one
// request each and reads the peak resident memory (VmHWM) at once, before those could lend. It
// prints one line of JSON: the resident memory before the first set, after the wait, and the peak
// after the second set, in bytes, and the growths from before the first set.
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { parseArgs } from "node:util";
import { connect, send, start } from "./probe.mjs";
import { cases, selectConnection, named } from "./requests.mjs";

selectConnection(process.env.REQUEST_COST_NATIVE === "1");
const { values, positionals } = parseArgs({ allowPositionals: true, options: { cpu: { type: "string", default: "0" }, port: { type: "string", default: "8080" }, idle: { type: "string", default: "5000" }, active: { type: "string", default: "5000" }, wait: { type: "string", default: "10000" } } });
const [binary] = positionals;
const port = Number(values.port), idle = Number(values.idle), active = Number(values.active), wait = Number(values.wait);
const [name] = /** @type {[string]} */ (named("pipeline-own"));
const { configuration, hosts, own, accessLog } = /** @type {typeof cases[string]} */ (cases[name]);
const probe = await start(binary, configuration, { cpu: values.cpu, port, hosts, own, accessLog });
const status = () => readFileSync(`/proc/${probe.pid}/status`, "utf8");
const field = (/** @type {string} */ key) => { const found = new RegExp(`^${key}:\\s+(\\d+) kB$`, "m").exec(status()); if (!found) throw new Error(`no ${key}`); return Number(found[1]) * 1024; };
const opened = [];
const open = async (/** @type {number} */ count) => { for (let at = 0; at < count; at += 1) { const connection = await connect(name, port); await send(connection, name, 1); opened.push(connection); } };
try {
  for (let warm = 0; warm < 50; warm += 1) { const connection = await connect(name, port); await send(connection, name, 1); await connection.close(); }
  await sleep(500);
  const before = field("VmRSS");
  const began = performance.now();
  await open(idle);
  const idleSeconds = (performance.now() - began) / 1000;
  await sleep(wait);
  const waited = field("VmRSS");
  const second = performance.now();
  await open(active);
  const activeSeconds = (performance.now() - second) / 1000;
  const peak = field("VmHWM"), after = field("VmRSS");
  if (opened.some((connection) => connection.closed)) throw new Error("the probe closed a connection");
  console.log(JSON.stringify({ binary: binary.split("/").pop(), idle, active, waitMs: wait, before, waited, peak, after, idleGrowth: waited - before, peakGrowth: peak - before, idleSeconds, activeSeconds }));
} finally {
  for (const connection of opened) connection.socket.destroy();
  await probe.stop();
}