import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdtemp, rmdir } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { engineReader, observeResource, recordResource, startResources } from "./resources.mjs";
import { runOptions } from "./run-options.mjs";

const id = "a".repeat(64);
const other = "b".repeat(64);
const time = (second = 0, fraction = "") => `2026-12-01T12:00:${String(second).padStart(2, "0")}${fraction}Z`;
const first = time(0, ".000000020");
const base = `/containers/${id}`;
const inspect = (changes = {}) => ({
  Id: id, State: { Running: true, Restarting: false, Pid: 50, StartedAt: first, FinishedAt: "0001-01-01T00:00:00Z", ...changes },
});
const stats = (changes = {}) => ({
  id, read: time(0, ".000000021"), cpu_stats: { cpu_usage: { total_usage: 9 } },
  memory_stats: { usage: 30 }, pids_stats: { current: 2 }, ...changes,
});
function mock(rows, paths = []) {
  return async path => {
    paths.push(path);
    const row = rows.shift();
    if (row instanceof Error) throw row;
    return row;
  };
}

test("diagnostic and ordinary defaults are distinct, with an explicit filename in either mode", () => {
  const now = new Date(first);
  assert.deepEqual(runOptions({}, now), { observe: false, output: "failover-2026-12-01.json" });
  assert.deepEqual(runOptions({ resources: "1" }, now), { observe: true, output: "failover-resources-2026-12-01.json" });
  assert.deepEqual(runOptions({ out: "named.json" }, now), { observe: false, output: "named.json" });
  assert.deepEqual(runOptions({ resources: "1", out: "named.json" }, now), { observe: true, output: "named.json" });
  assert.throws(() => runOptions({ resources: undefined }, now), /resources=1/);
  assert.throws(() => runOptions({ resources: "0" }, now), /resources=1/);
});

test("brackets the one-shot Docker read by full ID and running epoch", async () => {
  const paths = [];
  const row = await observeResource(mock([inspect(), stats(), inspect()], paths), id);
  assert.deepEqual(paths, [`${base}/json`, `${base}/stats?stream=false&one-shot=true`, `${base}/json`]);
  assert.deepEqual(row, { status: "running", epoch: first, at: time(0, ".000000021"), cpuNs: 9, memoryBytes: 30, pids: 2 });
});

test("stopped and unavailable observations have no numeric resource readings", async () => {
  const paths = [];
  assert.deepEqual(await observeResource(mock([inspect({ Running: false })], paths), id), { status: "stopped" });
  assert.deepEqual(paths, [`${base}/json`]);
  for (const rows of [
    [{ ...inspect(), Id: other }], [inspect({ Restarting: true })], [inspect({ Pid: 0 })],
    [inspect({ StartedAt: "0001-01-01T00:00:00Z" })], [inspect({ StartedAt: "2026-02-30T00:00:00Z" })],
    [inspect(), stats(), inspect({ StartedAt: time(1) })],
    [inspect(), stats(), inspect({ Pid: 51 })], [inspect(), stats(), inspect({ Running: false })],
    [inspect(), stats(), inspect({ FinishedAt: time(1) })], [inspect(), stats(), { ...inspect(), Id: other }],
    [inspect(), stats({ read: time(0, ".000000019") }), inspect()],
    [inspect(), stats({ id: other }), inspect()], [inspect(), stats({ read: [time(1)] }), inspect()],
    [inspect(), stats({ memory_stats: {} }), inspect()],
    [inspect(), stats({ cpu_stats: { cpu_usage: { total_usage: Number.MAX_SAFE_INTEGER + 1 } } }), inspect()],
    [inspect(), stats({ pids_stats: { current: 0 } }), inspect()],
    [inspect(), new Error("private Docker response")],
  ]) {
    assert.deepEqual(await observeResource(mock(rows), id), { status: "unavailable" });
  }
  assert.deepEqual(await observeResource(mock([], paths), [id]), { status: "unavailable" });
  assert.equal(paths.length, 1);
});

const sample = (epoch, at, cpuNs, memoryBytes = 30, pids = 2) => ({ status: "running", epoch, at, cpuNs, memoryBytes, pids });
const empty = () => ({ stopped: 0, unavailable: 0, epochs: [] });

test("retains each epoch's observed deltas and peaks, never a total across restarts", () => {
  const node = empty(), second = time(4, ".000000000");
  for (const row of [
    sample(first, time(1), 9), { status: "unavailable" }, sample(first, time(3), 24, 45, 3),
    { status: "stopped" }, sample(second, time(5), 3, 15, 1),
    sample(first, time(6), 30, 999, 99), sample(second, time(5), 100, 999, 99),
  ]) recordResource(node, row);
  assert.deepEqual(node, { stopped: 1, unavailable: 3, epochs: [
    { startedAt: first, firstRead: time(1), lastRead: time(3), samples: 2, firstCpuNs: 9, lastCpuNs: 24,
      cpuDeltaNs: 15, counterReset: false, maxSampleMemoryBytes: 45, maxSamplePids: 3 },
    { startedAt: second, firstRead: time(5), lastRead: time(5), samples: 1, firstCpuNs: 3, lastCpuNs: 3,
      cpuDeltaNs: null, counterReset: false, maxSampleMemoryBytes: 15, maxSamplePids: 1 },
  ] });
});

test("a decreasing counter permanently invalidates its epoch's CPU delta", () => {
  const node = empty();
  for (const [i, counter] of [15, 19, 4, 25].entries()) recordResource(node, sample(first, time(i + 1), counter));
  assert.equal(node.epochs[0].counterReset, true);
  assert.equal(node.epochs[0].cpuDeltaNs, null);
  assert.equal(node.epochs[0].samples, 4);
});

test("retained epochs are bounded without rolling excess into an older epoch", () => {
  const node = empty();
  for (let i = 1; i <= 40; i++) recordResource(node, sample(time(i), time(i, ".9"), i));
  assert.equal(node.epochs.length, 32);
  assert.equal(node.epochs.at(-1).startedAt, time(32));
  assert.equal(node.unavailable, 8);
});

test("stop cancels and settles the active batch without accepting partial samples", async () => {
  for (const ids of [{}, { a: [id] }, { a: id.slice(0, 12) }, { a: id, b: id }]) {
    assert.throws(() => startResources(ids, () => assert.fail("read attempted")), /distinct full container IDs/);
  }
  let aborted = 0;
  const stop = startResources({ replica: id, database: other }, (path, signal) => {
    if (path.startsWith(base)) return Promise.resolve(inspect({ Running: false }));
    return new Promise((resolve, reject) => signal.addEventListener("abort", () => {
      aborted++;
      reject(signal.reason);
    }, { once: true }));
  });
  const result = await stop();
  assert.equal(aborted, 1);
  assert.deepEqual(result.nodes, { replica: { id, ...empty() }, database: { id: other, ...empty() } });
  assert.deepEqual(await stop(), result);
});

test("local socket reader rejects malformed, failed, oversized, and cancelled responses", { timeout: 4_000 }, async () => {
  const win = process.platform === "win32";
  const dir = win ? null : await mkdtemp(join(tmpdir(), "feed-resource-"));
  const socket = win ? `//./pipe/feed-resource-${randomUUID()}` : join(dir, "docker.sock");
  let onStall;
  const readyToCancel = new Promise(resolve => { onStall = resolve; });
  const server = createServer(({ url }, reply) => {
    if (url === "/ok") reply.end('{"value":4}');
    if (url === "/status") { reply.writeHead(404); reply.end("private"); }
    if (url === "/json") reply.end("private");
    if (url === "/large") reply.end(Buffer.alloc(1024 * 1024 + 1));
    if (url === "/stall") { reply.write("{"); onStall(); }
  });
  try {
    server.listen(socket);
    await once(server, "listening");
    const endpoint = `${win ? "npipe" : "unix"}://${socket}`;
    const read = engineReader(endpoint);
    assert.throws(() => engineReader([endpoint]), /local Docker socket/);
    assert.throws(() => engineReader("tcp://example.test:2375"), /local Docker socket/);
    assert.deepEqual(await read("/ok"), { value: 4 });
    for (const path of ["/status", "/json", "/large"]) {
      await assert.rejects(read(path), { message: "Docker resource read failed" });
    }
    const controller = new AbortController();
    const pending = assert.rejects(read("/stall", controller.signal), { message: "Docker resource read failed" });
    await readyToCancel;
    controller.abort();
    await pending;
  } finally {
    await new Promise(resolve => { server.close(resolve); server.closeAllConnections(); });
    if (dir) await rmdir(dir);
  }
});
