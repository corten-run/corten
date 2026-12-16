// App::per_core can fall back to the caller. Check the two real Linux workers
// and read the probe's two single-writer counts outside perf's window.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as strict from "./records.mjs";

export function workers(dir, cpus, served) {
  const tasks = join(dir, "task");
  const [a, b] = cpus.split(",").map(Number);
  const allowed = b === a + 1 ? `${a}-${b}` : cpus;
  const read = (tid, file) => readFileSync(tid ? join(tasks, tid, file) : join(dir, file), "utf8");
  function checkMask(tid, name) {
    const mask = /^Cpus_allowed_list:[ \t]*(\S+)$/m.exec(read(tid, "status"))?.[1];
    if (mask !== allowed) throw new Error(`${name} is not pinned to CPUs ${cpus}`);
  }
  checkMask(null, "server");
  const seen = [];
  for (const tid of readdirSync(tasks)) {
    const name = read(tid, "comm").trimEnd();
    if (!name.startsWith("corten-core-")) continue;
    const i = ["corten-core-0", "corten-core-1"].indexOf(name);
    if (i < 0 || seen[i]) throw new Error("unexpected or duplicate per-core worker");
    checkMask(tid, name);
    // /proc stat fields 14, 15 and 22: user ticks, system ticks and start time.
    const stat = read(tid, "stat").split(" ");
    const ticks = Number(stat[13]) + Number(stat[14]), start = stat[21];
    if (stat[0] !== tid || stat[1] !== `(${name})` || ![stat[13], stat[14], start].every((x) => /^\d+$/.test(x)) || !Number.isSafeInteger(ticks))
      throw new Error(`invalid CPU accounting for ${name}`);
    seen[i] = { tid, start, ticks, served: served[i] };
  }
  if (!seen[0] || !seen[1]) throw new Error("expected two per-core workers");
  return { cpus, workers: seen };
}

export function checkTurn(bytes, cpus, slot, requests, { decodeRecord, parseRecord } = strict) {
  const lines = decodeRecord(slot, bytes).split("\n");
  if (lines.length !== 4 || lines[3]) throw new Error("missing two-worker observations");
  if (lines[0] !== slot) throw new Error("worker observations belong to another turn");
  const before = parseRecord(lines[1], slot), after = parseRecord(lines[2], slot);
  for (const sample of [before, after]) {
    const pair = sample?.workers;
    if (sample?.cpus !== cpus || !Array.isArray(pair) || pair.length !== 2 ||
        !pair.every((w) => typeof w?.tid === "string" && /^[1-9]\d*$/.test(w.tid) &&
          typeof w.start === "string" && /^\d+$/.test(w.start) && Number.isSafeInteger(w.ticks) && w.ticks >= 0 &&
          Number.isSafeInteger(w.served) && w.served >= 0) ||
        pair[0].tid === pair[1].tid) throw new Error("invalid two-worker observation");
  }
  // A fresh server sees no counted request except wrk's. At shutdown each
  // non-pipelined connection can have one request without a counted reply.
  // Charge all such requests against each worker's lower bound in turn.
  const total = after.workers[0].served + after.workers[1].served;
  const excess = total - requests;
  if (!Number.isSafeInteger(requests) || requests <= 0 || !Number.isSafeInteger(total) ||
      before.workers.some((w) => w.served !== 0) || excess < 0 || excess > 64)
    throw new Error("worker counts disagree with wrk");
  for (const [i, w] of before.workers.entries()) {
    const next = after.workers[i];
    if (next.served - excess < Math.ceil(requests / 10))
      throw new Error(`corten-core-${i} did not prove a 10% request share`);
    if (w.tid !== next.tid || w.start !== next.start || next.ticks <= w.ticks)
      throw new Error(`corten-core-${i} changed identity or recorded no CPU time`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [pid, cpus, port] = process.argv.slice(2);
  try {
    const counts = execFileSync("curl", ["--disable", "--noproxy", "*", "-fsS", "--max-time", "1",
      "-w", " %{http_code}", `http://127.0.0.1:${port}/workers`], { encoding: "utf8", maxBuffer: 1024, timeout: 2000 });
    const match = /^(\d+) (\d+) 200$/.exec(counts);
    if (!match) throw new Error("invalid worker counts");
    console.log(JSON.stringify(workers(`/proc/${pid}`, cpus, match.slice(1).map(Number))));
  } catch (error) {
    console.error(`multiworker unavailable: ${error.message}`);
    process.exitCode = 1;
  }
}
