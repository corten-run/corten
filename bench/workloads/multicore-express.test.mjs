import assert from "node:assert/strict";
import { once } from "node:events";
import { execFile, spawn } from "node:child_process";
import { mkdtemp, rmdir, unlink, writeFile } from "node:fs/promises";
import { get } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { test } from "node:test";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";

const launcher = fileURLToPath(new URL("./multicore/express.mjs", import.meta.url));
const exec = promisify(execFile);

test("Express multicore only admits the two stateless workload groups and exact CPU profiles", async () => {
  for (const args of [["recoverable-live", "2"], ["catalog-page", "02"], ["json-api", "3"], ["json-api", "2", "extra"]]) {
    await assert.rejects(exec(process.execPath, [launcher, ...args], { timeout: 5000 }),
      error => error.code === 1 && error.stderr.includes("use: node express.mjs") && !error.stdout);
  }
});

async function checkCohort(mode) {
  const dir = await mkdtemp(join(tmpdir(), "express-multicore-"));
  const fixture = join(dir, "server.mjs");
  const preload = join(dir, "shutdown.mjs");
  const workerInterrupt = mode === "worker-first-interrupt" || mode === "worker-only-interrupt";
  let child, exit;
  try {
    await writeFile(fixture, `
      import { createServer } from "node:http";
      const server = createServer((req, res) => {
        if (req.url === "/exit") { process.exit(17); }
        res.end(String(process.pid));
      });
      server.listen(0, "127.0.0.1", () => console.log(JSON.stringify({ port: server.address().port })));
      setTimeout(() => process.exit(18), 6500).unref();
    `);
    const hooks = [], ownGroup = mode === "interrupt" && process.platform !== "win32";
    let trigger;
    if (mode === "clean-shutdown" || mode === "late-interrupt" || (mode === "interrupt" && !ownGroup)) {
      const signals = mode === "clean-shutdown" ? ["SIGTERM"] : mode === "late-interrupt" ? ["SIGTERM", "SIGINT"] : ["SIGINT"];
      trigger = `let listening = 0; cluster.on("listening", () => {
        if (++listening === 2) setImmediate(() => {
          for (const signal of ${JSON.stringify(signals)}) {
            if (!process.emit(signal)) throw new Error("shutdown signal was not handled");
          }
        });
      });`;
    } else if (mode === "crash-during-shutdown" || mode === "crash-during-interrupt") {
      const signal = mode === "crash-during-shutdown" ? "SIGTERM" : "SIGINT";
      trigger = `cluster.prependOnceListener("exit", () => {
        if (!process.emit("${signal}")) throw new Error("shutdown was not handled");
        console.log(JSON.stringify({ shutdownDelivered: true }));
      });`;
    } else if (workerInterrupt) {
      const notifyPrimary = mode === "worker-first-interrupt"
        ? 'if (!process.emit("SIGINT")) throw new Error("primary did not handle interrupt");' : "";
      trigger = `let listening = 0; cluster.on("listening", (worker) => {
        if (++listening === 2) setImmediate(() => {
          cluster.once("exit", (exited, code, signal) => {
            if (exited !== worker || code !== null || signal !== "SIGINT") throw new Error("worker did not interrupt");
            ${notifyPrimary}
            console.log(JSON.stringify({ workerInterruptedFirst: true }));
          });
          if (!worker.process.kill("SIGINT")) throw new Error("worker did not accept interrupt");
        });
      });`;
    }
    if (trigger) {
      await writeFile(preload, 'import cluster from "node:cluster";\n' + trigger);
      hooks.push("--import", "./shutdown.mjs");
    }
    child = spawn(process.execPath, [...hooks, launcher, "json-api", "2"],
      { cwd: dir, stdio: ["ignore", "pipe", "pipe"], timeout: 9000, detached: ownGroup });
    exit = once(child, "close");
    let errors = "", output = "";
    child.stderr.on("data", data => { errors += data; });
    child.stdout.on("data", data => { output += data; });
    let ready, port;
    for await (const line of createInterface({ input: child.stdout })) {
      const row = JSON.parse(line);
      if (row.port) port = row.port;
      if (row.expressCluster) ready = row.expressCluster;
      if (port && ready) break;
    }
    assert.deepEqual(ready, { group: "json-api", workers: 2 });
    if (mode === "clean-shutdown") {
      assert.deepEqual(await exit, [0, null]);
      assert.equal(errors, "");
      return;
    }
    if (workerInterrupt || ["interrupt", "late-interrupt"].includes(mode)) {
      if (ownGroup) {
        assert.equal(child.exitCode, null);
        assert.equal(child.signalCode, null);
        process.kill(-child.pid, "SIGINT");
      }
      assert.deepEqual(await exit, [130, null]);
      assert.equal(errors.trim(), "Express cluster interrupted");
      if (workerInterrupt) assert.match(output, /"workerInterruptedFirst":true/);
      return;
    }
    const request = path => new Promise((resolve, reject) => {
      const req = get({ host: "127.0.0.1", port, path, agent: false, signal: AbortSignal.timeout(1500) }, res => {
        let body = "";
        res.setEncoding("utf8").on("data", data => { body += data; });
        res.on("end", () => resolve(body));
        res.on("error", reject);
      });
      req.on("error", reject);
    });
    const served = new Set();
    for (let i = 0; served.size < 2 && i < 16; i++) {
      const pid = await request("/pid");
      assert.match(pid, /^[1-9]\d*$/);
      served.add(pid);
    }
    assert.equal(served.size, 2);
    await assert.rejects(request("/exit"), { code: "ECONNRESET" });
    assert.deepEqual(await exit, [1, null]);
    if (mode !== "crash") assert.match(output, /"shutdownDelivered":true/);
    assert.match(errors, /Express cluster worker exited/);
  } finally {
    if (child?.exitCode === null && child.signalCode === null) child.kill();
    try { if (exit) await exit; }
    finally {
      for (const path of [fixture, preload]) {
        await unlink(path).catch(error => { if (error.code !== "ENOENT") throw error; });
      }
      await rmdir(dir);
    }
  }
}

test("Express candidate starts the whole cohort and refuses a lost worker", { timeout: 15_000 }, () => checkCohort("crash"));
test("Express worker crash remains a failure when shutdown starts before the exit callback",
  { timeout: 15_000 }, () => checkCohort("crash-during-shutdown"));
test("Express candidate accepts requested shutdown of the whole cohort", { timeout: 15_000 }, () => checkCohort("clean-shutdown"));
test("Express candidate reports interruption as cancellation, not a worker crash",
  { timeout: 15_000 }, () => checkCohort("interrupt"));
test("Express cancellation does not depend on the primary observing SIGINT first",
  { timeout: 15_000 }, () => checkCohort("worker-first-interrupt"));
test("Express worker-only SIGINT cancels the candidate without a primary signal",
  { timeout: 15_000 }, () => checkCohort("worker-only-interrupt"));
test("Express interrupt upgrades a pending clean stop",
  { timeout: 15_000 }, () => checkCohort("late-interrupt"));
test("Express worker crash takes precedence over interruption",
  { timeout: 15_000 }, () => checkCohort("crash-during-interrupt"));
