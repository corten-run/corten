// Optional launcher mounted into the existing Express image for scaling qualification only.
// The app, its middleware and the ordinary single-process image command do not change.
import cluster from "node:cluster";
import { resolve } from "node:path";

const [group, size, ...extra] = process.argv.slice(2);
if (!["catalog-page", "json-api"].includes(group) || !["1", "2", "4", "8"].includes(size) || extra.length) {
  throw new Error("use: node express.mjs <catalog-page|json-api> <1|2|4|8>");
}
const count = Number(size);
cluster.schedulingPolicy = cluster.SCHED_RR;
cluster.setupPrimary({ exec: resolve("server.mjs"), args: [], execArgv: [] });

const workers = new Set(), listening = new Set();
let stopping = false, escalation;
const startup = setTimeout(() => stop(1, "Express cluster startup deadline expired"), 30_000);

function stop(code, message) {
  if (stopping) return;
  stopping = true;
  clearTimeout(startup);
  process.exitCode = code;
  if (message) console.error(message);
  if (workers.size === 0) return;
  for (const worker of workers) worker.process.kill("SIGTERM");
  escalation = setTimeout(() => {
    for (const worker of workers) worker.process.kill("SIGKILL");
  }, 2_000);
}

process.once("SIGTERM", () => stop(0));
process.once("SIGINT", () => stop(0));
cluster.on("exit", (worker) => {
  workers.delete(worker);
  if (!stopping) stop(1, "Express cluster worker exited");
  if (workers.size === 0) clearTimeout(escalation);
});
cluster.on("listening", (worker) => {
  if (stopping || !workers.has(worker) || listening.has(worker)) return;
  listening.add(worker);
  if (listening.size === count) {
    clearTimeout(startup);
    console.log(JSON.stringify({ expressCluster: { group, workers: count } }));
  }
});

try {
  for (let i = 0; i < count; i++) {
    const worker = cluster.fork();
    workers.add(worker);
    worker.on("error", () => stop(1, "Express cluster worker could not start"));
  }
} catch {
  stop(1, "Express cluster worker could not start");
}
