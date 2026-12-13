import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { payloads } from "./contract.mjs";
import { readUpstreamSnapshot } from "./check.mjs";

for (const p of Object.values(payloads)) test(`${p.path} sums reads and finishes from both fixed workers`, { timeout: 15000 }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "json-workers-")), fixture = join(dir, "records.json");
  const records = p.records();
  writeFileSync(fixture, JSON.stringify(records));
  const listener = createServer().listen(0, "127.0.0.1");
  await once(listener, "listening");
  const port = listener.address().port;
  await new Promise((resolve) => listener.close(resolve));
  const child = fork(new URL("./upstream.mjs", import.meta.url), [p.path], {
    execArgv: ["--max-old-space-size=64"], env: { ...process.env, PORT: String(port), CATALOG_FIXTURE_PATH: fixture },
  });
  const done = once(child, "exit");
  t.after(async () => {
    child.kill(); await done;
    assert.equal(dirname(dir), tmpdir()); rmSync(dir, { recursive: true });
  });
  const [ready] = await Promise.race([once(child, "message"), done]);
  assert.equal(ready?.type, "catalog-ready");
  const base = `http://127.0.0.1:${port}`, control = `${base}/__${p.path}/control`;
  const post = async (body, url = control) => {
    const r = await fetch(url, { method: "POST", body: JSON.stringify(body) });
    assert.equal(r.status, 200); return r.json();
  };
  const read = async (status, record) => {
    const r = await fetch(`${base}/${p.path}/records/${p.first}`, { redirect: "manual", headers: { Connection: "close" } });
    assert.equal(r.status, status);
    if (status === 302) assert.equal(r.headers.get("location"), "/marketplace/records/item_2");
    const body = await r.text();
    if (record) assert.deepEqual(JSON.parse(body), record);
  };
  const observe = control.replace("/control", "/observe");
  await post({ observation: "begin", seconds: 5 }, observe);
  await Promise.all(Array.from({ length: 24 }, () => read(200, records[p.first])));
  const snapshot = await readUpstreamSnapshot(control);
  const counts = snapshot.upstreamControl.workers.map(w => w.requests[p.first]);
  t.diagnostic(`worker reads: ${counts.join(" + ")} = ${snapshot.upstreamReads[p.first]}`);
  assert.ok(counts.every(n => n > 0)); assert.equal(counts[0] + counts[1], 24);
  assert.deepEqual(snapshot.upstreamReads, { [p.first]: 24 });
  assert.deepEqual(snapshot.upstreamResponses, { status: 200, completed: { 200: 24 }, aborted: 0 });
  const { processes } = await post({ observation: "end" }, observe);
  assert.deepEqual(processes.map(row => row.identity), ready.identities);
  const changed = { ...records[p.first], title: "changed" };
  await post({ record: changed, pretty: true });
  for (let i = 0; i < 4; i++) await read(200, changed);
  for (const status of p.errors) {
    await post({ status });
    for (let i = 0; i < 4; i++) await read(status);
    const result = await readUpstreamSnapshot(control);
    assert.deepEqual(result.upstreamReads, { [p.first]: 4 });
    assert.deepEqual(result.upstreamResponses, { status, completed: { [status]: 4 }, aborted: 0 });
  }
  await post({});
  assert.deepEqual((await readUpstreamSnapshot(control)).upstreamReads, {});
});
