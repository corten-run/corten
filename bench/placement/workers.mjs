// App::per_core can fall back to the caller. Check the two real Linux workers
// outside perf's window, without putting a counter in the request path.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export function workers(dir, cpus, before) {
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
    seen[i] = { tid, start, ticks };
  }
  if (!seen[0] || !seen[1]) throw new Error("expected two per-core workers");
  const sample = { cpus, workers: seen };
  if (before) checkActivity(cpus, before, sample);
  return sample;
}

export function checkActivity(cpus, before, after) {
  for (const sample of [before, after]) {
    const pair = sample?.workers;
    if (sample?.cpus !== cpus || !Array.isArray(pair) || pair.length !== 2 ||
        !pair.every((w) => typeof w?.tid === "string" && /^[1-9]\d*$/.test(w.tid) &&
          typeof w.start === "string" && /^\d+$/.test(w.start) && Number.isSafeInteger(w.ticks) && w.ticks >= 0) ||
        pair[0].tid === pair[1].tid) throw new Error("invalid two-worker observation");
  }
  for (const [i, w] of before.workers.entries()) {
    const next = after.workers[i];
    if (w.tid !== next.tid || w.start !== next.start || next.ticks <= w.ticks)
      throw new Error(`corten-core-${i} changed identity or recorded no CPU time`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [pid, cpus, before] = process.argv.slice(2);
  try {
    console.log(JSON.stringify(workers(`/proc/${pid}`, cpus, before && JSON.parse(before))));
  } catch (error) {
    console.error(`multiworker unavailable: ${error.message}`);
    process.exitCode = 1;
  }
}
