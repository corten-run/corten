// Instructions a request costs on a connection that comes back after waiting, before or past the
// mark at which an idle connection of Corten's own HTTP/1.1 gives up its buffers, for
// corten-run/corten#3435. Copy it into bench/request-cost of a checkout whose kit it uses, and run
// it as count.mjs is run:
//
//   REQUEST_COST_NATIVE=1 node bench/request-cost/returning.mjs <probe binary> [--cpu 3] [--port 8080]
//     [--connections 100] [--wait 9000]
//
// It starts the probe under callgrind as count.mjs does (case pipeline-own, jemalloc preloaded),
// warms it with 20 connections of one request each, opens `--connections` with one request each,
// leaves them idle for `--wait` milliseconds, dumps, sends one more request on each (one at a
// time, each after the answer before it), and dumps again. It prints one line of JSON: the serving
// thread's instructions in that window over the requests, and its allocator calls a request.
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { parseArgs } from "node:util";
import { allocatorCalls, instructions } from "./allocations.mjs";
import { connect, send, start } from "./probe.mjs";
import { cases, selectConnection, named } from "./requests.mjs";

selectConnection(process.env.REQUEST_COST_NATIVE === "1");
const { values, positionals } = parseArgs({ allowPositionals: true, options: { cpu: { type: "string", default: "3" }, port: { type: "string", default: "8080" }, connections: { type: "string", default: "100" }, wait: { type: "string", default: "9000" } } });
const [binary] = positionals;
const port = Number(values.port), count = Number(values.connections), wait = Number(values.wait);
const [name] = /** @type {[string]} */ (named("pipeline-own"));
const { configuration, hosts, own, accessLog } = /** @type {typeof cases[string]} */ (cases[name]);
const directory = mkdtempSync(join(tmpdir(), "returning-"));
const out = join(directory, "callgrind");
const probe = await start(binary, configuration, { cpu: values.cpu, port, hosts, own, accessLog, callgrind: { out, options: ["--separate-threads=yes", "--compress-strings=no", "--compress-pos=no"] } });
const written = (/** @type {number} */ part) => readdirSync(directory).filter((file) => new RegExp(`^callgrind\\.${part}-\\d+$`).test(file));
const dump = (/** @type {number} */ part) => {
  execFileSync("callgrind_control", ["-d", String(probe.pid)], { stdio: "ignore" });
  if (written(part).length === 0) throw new Error(`no dump ${part}`);
};
const opened = [];
try {
  for (let warm = 0; warm < 20; warm += 1) { const connection = await connect(name, port); await send(connection, name, 1); await connection.close(); }
  for (let at = 0; at < count; at += 1) { const connection = await connect(name, port); await send(connection, name, 1); opened.push(connection); }
  await sleep(wait);
  dump(1);
  for (const connection of opened) await send(connection, name, 1);
  dump(2);
  if (opened.some((connection) => connection.closed)) throw new Error("the probe closed a connection");
  const profile = readFileSync(join(directory, "callgrind.2-01"), "latin1");
  const serving = instructions(profile);
  const { allocations, frees, calls } = allocatorCalls(profile);
  console.log(JSON.stringify({ binary: binary.split("/").pop(), connections: count, waitMs: wait, serving, perRequest: serving / count, allocations: allocations / count, frees: frees / count, calls }));
} finally {
  for (const connection of opened) connection.socket.destroy();
  await probe.stop();
  rmSync(directory, { recursive: true, force: true });
}
