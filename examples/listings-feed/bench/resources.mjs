// Optional, local resource evidence for Listings Feed. Docker CLI display rows can be
// stale across stop/start. Bind raw counter reads to the same running epoch on both sides.
import { get } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";

const fullId = value => typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
const counter = value => Number.isSafeInteger(value) && value >= 0;
const maxEpochs = 32;
const intervalMs = 1_000, deadlineMs = 2_000;

export function engineReader(endpoint) {
  const address = process.platform === "win32" ? /^npipe:\/\/(\/\/\.\/pipe\/[\w.-]+)$/ : /^unix:\/\/(\/(?!\/)[^\0\r\n]+)$/;
  const socketPath = typeof endpoint === "string" && address.exec(endpoint)?.[1];
  if (!socketPath) throw new Error("resource observations require a local Docker socket");
  return (path, signal) => new Promise((resolve, reject) => {
    const fail = () => reject(new Error("Docker resource read failed"));
    const request = get({ socketPath, path, signal }, response => {
      if (response.statusCode !== 200) { response.destroy(); fail(); return; }
      const chunks = [];
      let bytes = 0;
      response.on("data", chunk => {
        bytes += chunk.length;
        if (bytes > 1024 * 1024) { response.destroy(); fail(); }
        else chunks.push(chunk);
      });
      response.on("error", fail);
      response.on("end", () => {
        if (!response.complete) { fail(); return; }
        try { resolve(JSON.parse(Buffer.concat(chunks, bytes))); }
        catch { fail(); }
      });
    });
    request.on("error", fail);
  });
}

function timestamp(value) {
  const match = typeof value === "string" && /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d{1,9}))?Z$/.exec(value);
  if (!match) return null;
  const date = new Date(`${match[1]}Z`);
  if (!Number.isFinite(+date) || date.toISOString().slice(0, 19) !== match[1]) return null;
  return `${match[1]}.${(match[2] ?? "").padEnd(9, "0")}Z`;
}

const unavailable = { status: "unavailable" };

export async function observeResource(read, id, signal) {
  if (!fullId(id)) return unavailable;
  const container = `/containers/${id}`;
  try {
    const before = await read(`${container}/json`, signal);
    if (before?.Id !== id) return unavailable;
    const state = before?.State;
    if (state?.Running === false) return { status: "stopped" };
    if (state?.Running !== true || state.Restarting !== false || !counter(state.Pid) || state.Pid === 0) return unavailable;
    const epoch = timestamp(state.StartedAt);
    if (!epoch || epoch.startsWith("0001-")) return unavailable;
    const stats = await read(`${container}/stats?stream=false&one-shot=true`, signal);
    const after = await read(`${container}/json`, signal);
    const ended = after?.State;
    if (after?.Id !== id || ended?.Running !== true || ended.Restarting !== false
        || ended.Pid !== state.Pid || timestamp(ended.StartedAt) !== epoch || ended.FinishedAt !== state.FinishedAt) return unavailable;
    const at = timestamp(stats?.read), cpuNs = stats?.cpu_stats?.cpu_usage?.total_usage;
    const memoryBytes = stats?.memory_stats?.usage, pids = stats?.pids_stats?.current;
    if (stats?.id !== id || !at || at < epoch || !counter(cpuNs) || !counter(memoryBytes) || !counter(pids) || pids === 0) return unavailable;
    return { status: "running", epoch, at, cpuNs, memoryBytes, pids };
  } catch { return unavailable; }
}

export function recordResource(node, row) {
  if (row.status === "stopped") { node.stopped += 1; return; }
  if (row.status !== "running") { node.unavailable += 1; return; }
  const epoch = node.epochs.at(-1);
  if (epoch && (row.epoch < epoch.startedAt || row.at <= epoch.lastRead)) { node.unavailable += 1; return; }
  if (epoch?.startedAt !== row.epoch) {
    if (node.epochs.length === maxEpochs) { node.unavailable += 1; return; }
    node.epochs.push({ startedAt: row.epoch, firstRead: row.at, lastRead: row.at, samples: 1,
      firstCpuNs: row.cpuNs, lastCpuNs: row.cpuNs, cpuDeltaNs: null, counterReset: false,
      maxSampleMemoryBytes: row.memoryBytes, maxSamplePids: row.pids });
    return;
  }
  epoch.lastRead = row.at;
  epoch.samples += 1;
  epoch.counterReset ||= row.cpuNs < epoch.lastCpuNs;
  epoch.lastCpuNs = row.cpuNs;
  epoch.cpuDeltaNs = epoch.counterReset ? null : row.cpuNs - epoch.firstCpuNs;
  epoch.maxSampleMemoryBytes = Math.max(epoch.maxSampleMemoryBytes, row.memoryBytes);
  epoch.maxSamplePids = Math.max(epoch.maxSamplePids, row.pids);
}

// No independent timer or promise outlives stop(). A cancelled final read does not
// create samples outside the caller's requested observation window.
export function startResources(ids, read) {
  const entries = Object.entries(ids);
  if (!entries.length || entries.some(([, id]) => !fullId(id))
      || new Set(entries.map(([, id]) => id)).size !== entries.length) throw new Error("resource observations require distinct full container IDs");
  const nodes = Object.fromEntries(entries.map(([name, id]) => [name, { id, stopped: 0, unavailable: 0, epochs: [] }]));
  const controller = new AbortController(), signal = controller.signal;
  const startedAt = new Date().toISOString();
  let stoppedAt;
  const done = (async () => {
    while (!signal.aborted) {
      const deadline = AbortSignal.any([signal, AbortSignal.timeout(deadlineMs)]);
      const rows = await Promise.all(entries.map(([, id]) => observeResource(read, id, deadline)));
      if (signal.aborted) break;
      for (const [index, [name]] of entries.entries()) recordResource(nodes[name], rows[index]);
      try { await sleep(intervalMs, undefined, { signal }); }
      catch (error) { if (!signal.aborted) throw error; }
    }
  })();
  return async () => {
    stoppedAt ??= new Date().toISOString();
    controller.abort();
    await done;
    return { startedAt, stoppedAt, intervalMs, nodes };
  };
}
