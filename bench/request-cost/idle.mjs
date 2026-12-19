// Memory the probe holds for a connection that is open and idle: how much its resident memory
// grows for each of many connections. Needs Linux with taskset and libjemalloc.so.2 (README.md).
//
// Usage: node idle.mjs <probe binary> [--connections 5000] [--case pipeline] [--requests 1 | --silent]
//          [--addresses 1] [--cpu 0] [--port 8080] [--json] [--allocator] [--wait 1000]
//
// `--json` prints the run as a line of JSON in place of the sentence, for compare.mjs to read,
// once the probe has been stopped: a run that fails there has printed no reading. A case with
// `App::own_http1` on, given a probe built without that switch, is not run: the line says so
// (with `--json`, its `unsupported` holds the probe's word), and the run exits 0.
// Starts the probe (not under callgrind), opens the connections 64 at a time, sends one
// request of the case on each (or `--requests` of them, each after the answer before it) and
// reads its answer (`--silent`: sends nothing), waits a second with nothing sent (`--wait`, in
// milliseconds), and divides the growth of the process's resident memory (VmRSS) by the
// connections. It prints that growth in bytes and the page size (`getconf PAGESIZE`). With --allocator it also samples jemalloc and
// the serving thread; the gate decides on jemalloc live growth. The kernel's socket
// buffers are not the process's and are not counted. A run prints no figure when an answer was
// not the case's or did not come in 30 seconds, when the probe had closed a connection, when
// its open files did not grow by the number of connections, or when the reading ended more than
// five seconds after the first connection opened (IDLE_READ_WITHIN: past it, connections of
// Corten's own HTTP/1.1 may have freed their buffers). A `--wait` other than a second is a reading
// taken on purpose past that, which that check does not refuse: it prints the sentence alone, never
// `--json`, so no run of the plan reads it.
//
// One client address has ports for about 28,000 connections to the probe: `--addresses 16` opens
// them from 127.0.0.1 to 127.0.0.16, for 65,536. A bound address takes at most 4,096 of them. This process and the probe each need that many
// open files (`ulimit -n`).
import { readdirSync, readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { parseArgs } from "node:util";
import { spawnSync } from "node:child_process";
import { held, resident, timely } from "./figures.mjs";
import { Connection, WithoutOwnHttp1, connect, send, start } from "./probe.mjs";
import { cases, selectConnection, named } from "./requests.mjs";

const nativeConnection = process.env.REQUEST_COST_NATIVE === "1";
// How many connections are opened at a time (README.md, Idle memory).
const OPEN_AT_ONCE = 64;
selectConnection(nativeConnection);

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    connections: { type: "string", default: "5000" },
    case: { type: "string", default: "pipeline" },
    requests: { type: "string" },
    silent: { type: "boolean", default: false },
    addresses: { type: "string", default: "1" },
    cpu: { type: "string", default: "0" },
    port: { type: "string", default: "8080" },
    json: { type: "boolean", default: false },
    allocator: { type: "boolean", default: false },
    wait: { type: "string", default: "1000" },
  },
});
const [binary] = positionals;
if (!binary || positionals.length !== 1) throw new Error("usage: node idle.mjs <probe binary> [--connections 5000] [--case pipeline] [--requests 1 | --silent] [--addresses 1] [--cpu 0] [--port 8080] [--json] [--allocator] [--wait 1000]");
const whole = (/** @type {string} */ name, /** @type {string} */ text) => {
  if (!/^[1-9]\d*$/.test(text)) throw new Error(`--${name} takes a whole number above 0, not ${JSON.stringify(text)}`);
  return Number(text);
};
if (values.silent && values.requests !== undefined) throw new Error("--silent sends nothing: it takes no --requests");
const connections = whole("connections", values.connections);
const requests = whole("requests", values.requests ?? "1");
const addresses = whole("addresses", values.addresses);
const port = whole("port", values.port);
if (addresses > 254) throw new Error("--addresses takes at most 254");
// A client address bound for more connections than this opens them slowly as its ports fill:
// README.md, Idle memory.
const MOST_AN_ADDRESS = 4096;
const anAddress = Math.ceil(connections / addresses);
if (addresses > 1 && anAddress > MOST_AN_ADDRESS) throw new Error(`--addresses ${addresses} binds ${anAddress} connections to an address, more than ${MOST_AN_ADDRESS}: give --addresses ${Math.ceil(connections / MOST_AN_ADDRESS)} or more`);
const wait = whole("wait", values.wait);
// Any other wait is a reading past the mark, which `timely` would refuse and the plan never takes.
const onTime = wait === 1000;
if (!onTime && values.json) throw new Error("--wait other than 1000 is not a plan reading: it takes no --json");
const [name] = /** @type {[string]} */ (named(values.case));
const { configuration, hosts, own, accessLog, turnover } = /** @type {typeof cases[string]} */ (cases[name]);
if (turnover) throw new Error(`${name} closes after one request; it cannot measure an idle connection`);

// Resident memory moves a page at a time, so a difference of one page is the least a reading shows.
const pageSize = spawnSync("getconf", ["PAGESIZE"], { encoding: "utf8" });
const pageText = pageSize.stdout?.trim() ?? "";
const page = Number(pageText);
if (pageSize.status !== 0 || !/^[1-9]\d*$/.test(pageText) || !Number.isSafeInteger(page)) throw new Error("getconf PAGESIZE did not give the page size");

let probe;
try {
  probe = await start(binary, configuration, { cpu: values.cpu, port, hosts, own, accessLog, idleMemory: values.allocator });
} catch (error) {
  if (!(error instanceof WithoutOwnHttp1)) throw error;
  // A case with the switch on and a probe built without it: no reading, and no failure of the run.
  const of = { kind: values.allocator ? "idle-allocator" : "idle", case: name, requests: values.silent ? 0 : requests, connections, addresses, connection: nativeConnection ? "native" : "historical" };
  console.log(values.json ? JSON.stringify({ ...of, unsupported: error.message }) : `not run: ${error.message}`);
  process.exit(0);
}
const memory = () => resident(readFileSync(`/proc/${probe.pid}/status`, "utf8"));
const files = () => readdirSync(`/proc/${probe.pid}/fd`).length;
/** The run as JSON, printed after the probe has stopped. @type {string | undefined} */
let json;
try {
  // Warm the observer too, so its first use is not included in resident or allocator growth.
  if (values.allocator) await probe.memory();
  // Warm: the first connections and requests allocate what the probe keeps for all of them.
  for (let warm = 0; warm < 50; warm += 1) {
    const connection = await connect(name, port);
    await send(connection, name, 1);
    await connection.close();
  }
  await sleep(500);
  const before = memory();
  const open = files();
  const beforeAllocator = values.allocator ? await probe.memory() : undefined;
  const all = [];
  const began = performance.now();
  // OPEN_AT_ONCE openers take the connections in turn, each opening one, sending its requests and
  // reading the answers before taking the next. After a failure they take no more, and the run
  // fails once those already started have settled.
  let next = 0;
  /** @type {Error | undefined} */
  let failed;
  const opener = async () => {
    while (failed === undefined && next < connections) {
      const at = next;
      next += 1;
      // An address is bound only to spread the connections over more ports than one address has.
      const from = addresses > 1 ? `127.0.0.${1 + (at % addresses)}` : undefined;
      try {
        const connection = values.silent ? await Connection.open(port, from) : await connect(name, port, from);
        all.push(connection);
        if (!values.silent) await send(connection, name, requests);
      } catch (error) {
        failed ??= /** @type {Error} */ (error);
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(OPEN_AT_ONCE, connections) }, opener));
  if (failed !== undefined) {
    for (const connection of all) connection.socket.destroy();
    throw failed;
  }
  const seconds = (performance.now() - began) / 1000;
  const took = `${seconds.toFixed(1)} s`;
  await sleep(wait);
  const after = memory();
  const checkHeld = () => {
    const accepted = files() - open;
    const closed = all.filter((connection) => connection.closed).length;
    try {
      return held({ connections, before, after, closed, accepted });
    } catch (error) {
      throw new Error(`${/** @type {Error} */ (error).message} (they took ${took} to open)`);
    }
  };
  let bytes;
  let diagnostic;
  try {
    bytes = checkHeld();
    if (beforeAllocator) {
      const afterAllocator = await probe.memory();
      // A close during the sweep would put the two readings over different connections.
      checkHeld();
      if (onTime) timely((performance.now() - began) / 1000);
      const allocator = {
        live: afterAllocator.live - beforeAllocator.live,
        threadNet: afterAllocator.threadNet - beforeAllocator.threadNet,
        active: afterAllocator.active - beforeAllocator.active,
      };
      if (!Object.values(allocator).every(Number.isSafeInteger)) throw new Error("idle allocator growth exceeds safe integer range");
      diagnostic = { allocator, sweepNanos: [beforeAllocator.nanos, afterAllocator.nanos] };
    } else if (onTime) timely((performance.now() - began) / 1000);
  } finally {
    for (const connection of all) connection.socket.destroy();
  }
  const what = values.silent ? `sent nothing to the probe for ${name}` : `answered ${requests} ${name}`;
  // In JSON a connection that was sent nothing answered 0 requests. The growth and the page size
  // describe resident memory; only allocator live growth decides the gate.
  const measured = { kind: diagnostic ? "idle-allocator" : "idle", case: name, requests: values.silent ? 0 : requests, connections, addresses, connection: nativeConnection ? "native" : "historical", bytes, before, after, grown: after - before, page, seconds, ...diagnostic };
  if (values.json) json = JSON.stringify(measured);
  else {
    const waited = onTime ? "" : `, read ${wait} ms after the last answer`;
    const rss = `${bytes} bytes a connection (${connections} that ${what}, opened in ${took}${waited}; ${before} before, ${after} after, ${after - before} grown, in ${page}-byte pages)`;
    const allocator = diagnostic?.allocator;
    console.log(allocator ? `Observer on: ${rss}; allocator growth in bytes: ${allocator.live} live, ${allocator.threadNet} serving-thread net, ${allocator.active} active` : rss);
  }
} finally {
  await probe.stop();
}
if (json !== undefined) console.log(json);
