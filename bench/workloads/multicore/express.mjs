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
const terminated = new Set(), killed = new Set();
let stopping = false, escalation, verdict = 0;
const startup = setTimeout(() => stop(1, "Express cluster startup deadline expired"), 30_000);

function signalWorkers(signal, sent) {
  for (const worker of workers) {
    if (worker.process.kill(signal)) sent.add(worker);
  }
}

function stop(code, message) {
  // A crash outranks an interruption; either outranks a clean stop. Teardown starts once.
  if ((code === 1 && verdict !== 1) || (code === 130 && verdict === 0)) {
    process.exitCode = verdict = code;
    console.error(message);
  }
  if (stopping) return;
  stopping = true;
  clearTimeout(startup);
  if (workers.size === 0) return;
  signalWorkers("SIGTERM", terminated);
  escalation = setTimeout(() => signalWorkers("SIGKILL", killed), 2_000);
}

const interrupt = () => stop(130, "Express cluster interrupted");
process.on("SIGTERM", () => stop(0));
process.on("SIGINT", interrupt);
cluster.on("exit", (worker, code, signal) => {
  workers.delete(worker);
  const termSent = terminated.delete(worker), killSent = killed.delete(worker);
  // A terminal interrupt can reach the worker before the primary observes it.
  if (code === null && signal === "SIGINT") interrupt();
  else if (!(code === null && ((signal === "SIGTERM" && termSent) || (signal === "SIGKILL" && killSent)))) {
    stop(1, "Express cluster worker exited");
  }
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
