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

test("Express candidate starts the whole cohort and refuses a lost worker", { timeout: 15_000 }, async () => {
  const dir = await mkdtemp(join(tmpdir(), "express-multicore-"));
  const fixture = join(dir, "server.mjs");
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
    child = spawn(process.execPath, [launcher, "json-api", "2"], { cwd: dir, stdio: ["ignore", "pipe", "pipe"], timeout: 9000 });
    exit = once(child, "close");
    let errors = "";
    child.stderr.on("data", data => { errors += data; });
    let ready, port;
    for await (const line of createInterface({ input: child.stdout })) {
      const row = JSON.parse(line);
      if (row.port) port = row.port;
      if (row.expressCluster) ready = row.expressCluster;
      if (port && ready) break;
    }
    assert.deepEqual(ready, { group: "json-api", workers: 2 });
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
    assert.match(errors, /Express cluster worker exited/);
  } finally {
    if (child?.exitCode === null && child.signalCode === null) child.kill();
    try { if (exit) await exit; }
    finally {
      await unlink(fixture).catch(error => { if (error.code !== "ENOENT") throw error; });
      await rmdir(dir);
    }
  }
});
