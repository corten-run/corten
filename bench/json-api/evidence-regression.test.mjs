// Reviewer regressions. Synthetic evidence and local test adapters are not native admission.
import assert from "node:assert/strict";
import test from "node:test";
import { createServer } from "node:http";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { catalogServer } from "../catalog/upstream.mjs";
import { marketplaceServer } from "../marketplace/upstream.mjs";
import { descriptor, loadConfig, participantReceipt, payloads, runtimeContext, runtimeReceipt } from "./contract.mjs";
import { functionalVerifier, verifyPriming } from "./evidence.mjs";
import { captureJson } from "./check.mjs";
import { functional, observations, result, runtimeInfo, workerControl } from "./test-fixtures.mjs";

test("priming must reach both workers and reset the same pair before the first cold probe", () => {
  const before = workerControl({ epoch: 8 }), reset = workerControl({ epoch: 9 });
  const one = workerControl({ epoch: 8, requests: { record_1: 3 }, completed: { 200: 3 } });
  const both = structuredClone(one);
  both.requests = { record_1: 5 };
  Object.assign(both.workers[1], { requests: { record_1: 2 }, completed: { 200: 2 } });
  assert.deepEqual(verifyPriming(before, both, reset), [3, 2]);
  assert.throws(() => verifyPriming(before, one, reset), /each upstream worker/);
  assert.throws(() => verifyPriming(one, both, reset), /not empty/);
  assert.throws(() => verifyPriming(before, both, one), /not empty/);
  assert.throws(() => verifyPriming(before, both, before), /missing upstream reset/);
  assert.throws(() => verifyPriming(workerControl({ epoch: 7 }), both, reset), /reset during priming/);
  const replacement = structuredClone(reset);
  replacement.workers[0].identity.pid = 42;
  assert.throws(() => verifyPriming(before, both, replacement), /changed after priming/);
  both.workers[1].completed = { 200: 1 };
  assert.throws(() => verifyPriming(before, both, reset), /each upstream worker/);
});

test("prepared functional replay preserves exact, reformatted and typed complete-record checks", () => {
  for (const profile of descriptor().cases) {
    const records = payloads[profile.payload].records(), events = observations(profile, records), summary = functional(profile, records);
    const verify = functionalVerifier(profile, records), index = events.findIndex((e) => e.kind === "application");
    assert.equal(verify(summary, events), true);
    const body = JSON.parse(events[index].body);
    const formatted = structuredClone(events);
    formatted[index].body = JSON.stringify(Object.fromEntries(Object.entries(body).reverse()), null, 2);
    assert.equal(verify(summary, formatted), true, `${profile.key}: formatting and object-key order are not contract requirements`);
    for (const mutate of [
      (e) => { e[index].body = JSON.stringify({ ...body, extra: true }); },
      (e) => { const value = { ...body }; delete value.title; e[index].body = JSON.stringify(value); },
      (e) => { e[index].body = JSON.stringify({ ...body, id: "wrong" }); },
      (e) => { e[index].body = JSON.stringify({ ...body, title: 42 }); },
      (e) => { e[index].body = "not JSON"; },
      (e) => { e[index].type = "text/html"; },
      (e) => { e[index].status = 500; },
      (e) => { e.at(-1).body = "not JSON"; },
    ]) { const changed = structuredClone(events); mutate(changed); assert.throws(() => verify(summary, changed)); }
    const id = Object.keys(records)[0]; records[id].title = "caller changed expected record";
    assert.equal(verify(summary, events), true, "prepared expected bytes cannot drift when caller mutates its records");
    assert.throws(() => verify({ ...summary, recordsSha256: "0".repeat(64) }, events));
  }
});

test("missing fixture mount/unrelated API/matched profile cannot produce an accepted runtime receipt", () => {
  const e = result(), expected = e.summary.apps.corten.checks[descriptor().cases[0].key].identity;
  const info = { Id: "e".repeat(64), Image: expected.imageId,
    Config: { Env: ["CATALOG_SOURCE=fixture", "CATALOG_FIXTURE_PATH=/fixtures/catalog.json", "API_BASE=http://unrelated:8080", "PROFILE=matched"] },
    HostConfig: { Memory: 2 ** 30, NanoCpus: 1e9, CpusetCpus: "" }, Mounts: [] };
  assert.throws(() => runtimeReceipt(info, expected));
});

test("observed app receipts independently reject mount, profile, source, routing and ownership drift in all four cases", () => {
  const e = result();
  for (const profile of descriptor().cases) {
    const expected = e.summary.apps.corten.checks[profile.key].identity, context = runtimeContext(e.summary, profile);
    const info = runtimeInfo(expected, context); assert.ok(runtimeReceipt(info, expected, context));
    for (const mutate of [
      (i) => { i.Mounts = []; }, (i) => { i.Mounts[0].RW = true; }, (i) => { i.Mounts[0].Source = "/unrelated"; },
      (i) => { i.Mounts.push({ ...i.Mounts[0], Destination: "/fixtures/catalog.json" }); },
      (i) => { i.Config.Env[3] = "PROFILE=matched"; }, (i) => { i.Config.Env[2] = "API_BASE=http://unrelated:8080"; },
      (i) => { i.Config.Env.push(i.Config.Env[0]); }, (i) => { i.Name = "/unrelated"; },
      (i) => { i.Config.Labels["run.corten.json-api"] = "other-run"; }, (i) => { i.NetworkSettings.Networks = { other: {} }; },
    ]) { const bad = structuredClone(info); mutate(bad); assert.throws(() => runtimeReceipt(bad, expected, context)); }
  }
});

test("upstream/load/probe runtime receipts independently check actual identity, source mounts, CPU, memory and commands", () => {
  const e = result(), profile = descriptor().cases[0], expected = e.summary.apps.corten.checks[profile.key].identity;
  const context = { ...runtimeContext(e.summary, profile), load: loadConfig(e.summary.options, "fixed") };
  for (const role of ["upstream", "load", "probe"]) {
    const info = runtimeInfo(expected, context, role); assert.ok(participantReceipt(info, expected, context, role));
    for (const mutate of [
      (i) => { i.Id = ""; }, (i) => { i.Image = "sha256:" + "9".repeat(64); }, (i) => { i.Name = "/unrelated"; },
      (i) => { i.HostConfig.Memory *= 2; }, (i) => { i.HostConfig.NanoCpus /= 2; }, (i) => { i.HostConfig.CpusetCpus = "99"; },
      (i) => { i.Mounts = []; }, (i) => { i.Mounts[0].RW = true; }, (i) => { i.Config.Cmd = ["unrelated"]; },
      (i) => { i.NetworkSettings.Networks = { other: {} }; },
    ]) { const bad = structuredClone(info); mutate(bad); assert.throws(() => participantReceipt(bad, expected, context, role)); }
    if (role === "load") {
      for (let i = 0; i < info.Config.Env.length; i++) {
        const bad = structuredClone(info); bad.Config.Env[i] = bad.Config.Env[i].split("=")[0] + "=wrong";
        assert.throws(() => participantReceipt(bad, expected, context, role));
      }
    }
  }
});

test("no runtime role can hide unexpected executable, root, source or volume overlays", () => {
  const e = result(), profile = descriptor().cases[0], expected = e.summary.apps.corten.checks[profile.key].identity;
  const context = { ...runtimeContext(e.summary, profile), load: loadConfig(e.summary.options, "fixed") };
  for (const role of ["app", "upstream", "load", "probe"]) for (const destination of ["/", "/app", "/usr/bin", "/repo", "/tmp"])
    for (const type of ["bind", "volume", "tmpfs"]) {
      const info = runtimeInfo(expected, context, role);
      info.Mounts.push({ Type: type, Source: "/unrelated/override", Destination: destination, RW: true });
      assert.throws(() => role === "app" ? runtimeReceipt(info, expected, context) : participantReceipt(info, expected, context, role),
        `${role}: ${type} ${destination}`);
    }
});

test("fixture functional capture rejects an adapter that secretly fetches 501 upstream records", { timeout: 120000 }, async () => {
  const folder = mkdtempSync(join(tmpdir(), "json-fixture-hidden-api-"));
  const listen = async (s) => { await new Promise((r) => s.listen(0, "127.0.0.1", r)); return `http://127.0.0.1:${s.address().port}`; };
  const close = async (s) => { await new Promise((r) => { s.close(r); s.closeAllConnections(); }); };
  try {
    for (const profile of descriptor().cases.filter((p) => p.source === "fixture")) {
      const p = payloads[profile.payload], records = p.records(), up = profile.payload === "catalog-v1" ? catalogServer(records) : marketplaceServer(records);
      const upstream = await listen(up);
      const app = createServer(async (req, res) => {
        const id = req.url.slice(`/api/${p.path}/`.length);
        try {
          const r = await fetch(`${upstream}/${p.path}/records/${id}`);
          res.writeHead(r.status, { "Content-Type": "application/json" }); res.end(JSON.stringify(await r.json()));
        } catch { res.writeHead(502, { "Content-Type": "application/json" }); res.end("{}"); }
      });
      try {
        const base = await listen(app), recordsPath = join(folder, "records.json"), rawPath = join(folder, "raw.jsonl");
        writeFileSync(recordsPath, JSON.stringify(records));
        await assert.rejects(captureJson({ identity: profile, recordsPath, rawPath, base, upstream }), /fixture.*upstream|upstream.*fixture/i);
        const counts = await (await fetch(`${upstream}/__${p.path}/control`)).json();
        assert.equal(Object.values(counts.requests).reduce((a, b) => a + b, 0), 501);
        const events = readFileSync(rawPath, "utf8").trim().split("\n").map(JSON.parse);
        assert.ok(events.some((e) => e.kind === "control" && e.method === "GET"), "retain failing upstream observation");
      } finally { await close(app); await close(up); }
    }
  } finally { rmSync(folder, { recursive: true, force: true }); }
});
