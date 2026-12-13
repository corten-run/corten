import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { definition, selectedApps } from "../workloads/registry.mjs";
import { appArgs, buildPlan, cpuSettings, descriptor, loadConfig, parseArgs, route, runtimeContext, runtimeReceipt, scheduledProducerSchema, summarizeResourceWindow, timedSchema, timingPlan, verifyRuntime } from "./contract.mjs";
import { result, runtimeInfo } from "./test-fixtures.mjs";
import { executeMatrix } from "./matrix.mjs";
import { producerProvenance, verifyProducer } from "./production.mjs";

const here = dirname(fileURLToPath(import.meta.url));
test("Docker resource statistics need usable samples at both edges, not a cadence", () => {
  const early = { t: 1000, cpu: 20, mem: 8 }, late = { t: 29000, cpu: 40, mem: 10 };
  const padding = [{ t: -1, cpu: 100, mem: 100 }, { t: 30001, cpu: 200, mem: 200 }, { t: 100, cpu: 0, mem: 0 }];
  const rows = [late, ...padding, early, { ...early }];
  assert.deepEqual(summarizeResourceWindow(rows, 0, 30000), {
    samples: 3, cpuAvgPct: 80 / 3, cpuMaxPct: 40, memAvgMiB: 26 / 3, memMaxMiB: 10,
  });
  assert.equal(rows[0], late, "the recorded rows are not changed");
  for (const insufficient of [[], padding, [early], [late]])
    assert.throws(() => summarizeResourceWindow(insufficient, 0, 30000), /do not cover timed window/);
  assert.throws(() => summarizeResourceWindow([early, { ...late, cpu: -1 }], 0, 30000), /invalid CPU\/memory sample/);
});

test("explicit registry JSON selection includes ten native apps, four cases and both distinct ASP.NET rows", () => {
  const group = descriptor(), options = parseArgs(["j1", "--group", "json-api"]);
  assert.deepEqual(options.apps, ["corten", "aspnet", "fastapi", "express", "spring", "axum-maud", "drogon", "gin", "aspnet-aot", "ntex"]);
  assert.deepEqual(options.apps, selectedApps("json-api")); assert.deepEqual(group.cases, definition("json-api").cases);
  assert.equal(group.cases.length, 4); assert.ok(group.cases.every((p) => p.target === "json" && p.locale === null));
  for (const args of [["j1"], ["c1", "--group", "json-api"], ["j01", "--group", "json-api"],
    ["j1", "--group", "catalog-page"], ["j1", "--group", "json-api", "--apps", "corten"],
    ["j1", "--group", "json-api", "--group", "json-api"], ["j1", "--group", "json-api", "--passes", "2"],
    ["j1", "--group", "json-api", "--duration", "301"]]) assert.throws(() => parseArgs(args));
  const child = spawnSync(process.execPath, [join(here, "run.mjs"), "j1"], { encoding: "utf8", windowsHide: true, timeout: 10000,
    env: { ...process.env, BENCH_APPS: "corten", BENCH_TIER: "matched" } });
  assert.equal(child.status, 1); assert.match(child.stderr, /explicit --group/);
});

test("observed runtime binds source, payload, image and CPU independently of functional checks", () => {
  const evidence = result(), profile = descriptor().cases[0], checked = evidence.summary.apps.corten.checks[profile.key], expected = checked.identity;
  const context = runtimeContext(evidence.summary, profile), info = runtimeInfo(expected, context);
  assert.equal(runtimeReceipt(info, expected, context).quota, 1);
  for (const mutate of [
    (i) => { i.Config.Env[0] = "CATALOG_SOURCE=api"; }, (i) => { i.Image = "another image"; },
    (i) => { i.HostConfig.NanoCpus = 2e9; }, (i) => { i.HostConfig.Memory = 2 ** 31; },
  ]) { const bad = structuredClone(info); mutate(bad); assert.throws(() => runtimeReceipt(bad, expected, context)); }
});

const upstreamSysctls = { "net.ipv4.ip_local_port_range": "1024 65535", "net.ipv4.tcp_tw_reuse": "1" };
const socketPolicy = "wide-ports-tcp-tw-reuse-v1";

test("only HTTP-upstream app creation sets the same two socket overrides for every adapter and payload", () => {
  const options = parseArgs(["j1", "--group", "json-api"]);
  for (const { profile } of timingPlan(options)) {
    const input = { name: "test", profile, imageId: "immutable", network: "owned", upstream: "http://owned-api:8080", fixtures: "/test", cpus: cpuSettings({}) };
    const prefix = profile.payload === "catalog-v1" ? "catalog" : "marketplace";
    const stock = ["--network", "owned", ...input.cpus.app.args, "--memory", "1g", "-p", "127.0.0.1::8080",
      "-v", "/test:/fixtures:ro", "-e", `${prefix.toUpperCase()}_SOURCE=${profile.source}`, "-e", `${prefix.toUpperCase()}_FIXTURE_PATH=/fixtures/${prefix}.json`,
      "-e", "API_BASE=http://owned-api:8080", "-e", "PROFILE=", "-e", "PORT=8080", "-e", "HOSTS=test,localhost,127.0.0.1", "immutable"];
    const expected = profile.source === "api" ? [...stock.slice(0, -1),
      "--sysctl", "net.ipv4.ip_local_port_range=1024 65535", "--sysctl", "net.ipv4.tcp_tw_reuse=1", stock.at(-1)] : stock;
    assert.deepEqual(appArgs(input), expected);
  }
});

test("scheduled app inspect and replay require exactly the marked socket policy", () => {
  const legacy = result().summary;
  const summary = { ...legacy, schema: timedSchema, producer: { ...producerProvenance(scheduledProducerSchema), appUpstreamSockets: socketPolicy } };
  for (const profile of descriptor().cases) {
    const expected = summary.apps.corten.checks[profile.key].identity;
    const context = runtimeContext(summary, profile);
    const info = runtimeInfo(expected, context);
    const api = profile.source === "api";
    const sysctls = api ? upstreamSysctls : {};
    info.HostConfig.Sysctls = api ? sysctls : null;
    const receipt = runtimeReceipt(info, expected, context);
    assert.deepEqual(receipt.configuration.sysctls, sysctls);
    verifyRuntime(JSON.parse(JSON.stringify(receipt)), expected, context);
    const wrong = { ...upstreamSysctls, "net.ipv4.tcp_tw_reuse": "0" };
    const bad = api ? [undefined, {}, null, [], { "net.ipv4.tcp_tw_reuse": "1" }, wrong,
      { ...upstreamSysctls, "net.ipv4.ip_local_port_range": "32768 60999" },
      { ...upstreamSysctls, "net.ipv4.tcp_fin_timeout": "10" }] : [[], upstreamSysctls];
    for (const value of bad) {
      assert.throws(() => runtimeReceipt({ ...info, HostConfig: { ...info.HostConfig, Sysctls: value } }, expected, context), /runtime.*sysctls/);
      assert.throws(() => verifyRuntime({ ...receipt, configuration: { ...receipt.configuration, sysctls: value } }, expected, context), /runtime.*sysctls/);
    }
    const oldContext = runtimeContext(legacy, profile);
    const oldReceipt = runtimeReceipt(runtimeInfo(expected, oldContext), expected, oldContext);
    assert.ok(!Object.hasOwn(oldReceipt.configuration, "sysctls"));
    verifyRuntime(oldReceipt, expected, oldContext);
  }
});

test("producer provenance cannot omit or change the app socket policy at the same scheduled source", () => {
  const producer = producerProvenance(scheduledProducerSchema);
  assert.equal(producer.appUpstreamSockets, socketPolicy);
  assert.match(producer.sources["contract.mjs"], /^[0-9a-f]{64}$/);
  verifyProducer(producer);
  const { appUpstreamSockets, ...unmarked } = producer;
  assert.throws(() => verifyProducer(unmarked), /timed producer/);
  assert.throws(() => verifyProducer({ ...producer, appUpstreamSockets: "different" }), /timed producer/);
  const legacy = producerProvenance();
  assert.ok(!Object.hasOwn(legacy, "appUpstreamSockets") && !Object.hasOwn(legacy.sources, "contract.mjs"));
  verifyProducer(legacy);
});

test("the previously readable unmarked scheduled runner keeps its stock receipt shape", () => {
  const producer = producerProvenance(scheduledProducerSchema);
  delete producer.appUpstreamSockets;
  for (const name of ["contract.mjs", "upstream.mjs", "check.mjs", "../catalog/upstream-workers.mjs"]) delete producer.sources[name];
  const previous = "51666369108b3e4db5c1d8e155ed0444334c25b9ecc297ffbfea194e6de7aca8";
  producer.sources["run.mjs"] = previous;
  producer.sources["phase.mjs"] = "3cb7f04e8aede863040db6940c5f94df98149aaa673d2a1b113fc0644cd9ef78";
  producer.sources["load-resource-capture.mjs"] = "fd8a50fc8665b0d234c43d86607d0c403cd0fe156c007aaeb05c90c4f7dd0f30";
  producer.sources["load-resource-proof.mjs"] = "3f82c686d5343d8dab64148eed57155dd4388489d8cc4ce10625f5600db1fa70";
  verifyProducer(producer);
  assert.throws(() => verifyProducer({ ...producer, sources: { ...producer.sources, "load-resource-capture.mjs": "a".repeat(64) } }), /timed producer/);
  assert.throws(() => verifyProducer({ ...producer, sources: { ...producer.sources, "run.mjs": "a".repeat(64) } }), /timed producer/);
  assert.throws(() => verifyProducer({ ...producer, appUpstreamSockets: socketPolicy }), /timed producer/);
  const legacy = result().summary, profile = descriptor().cases.find((p) => p.source === "api");
  const expected = legacy.apps.corten.checks[profile.key].identity;
  const context = runtimeContext({ ...legacy, schema: timedSchema, producer }, profile);
  const info = runtimeInfo(expected, context);
  const receipt = runtimeReceipt(info, expected, context);
  assert.ok(!Object.hasOwn(receipt.configuration, "sysctls"));
  verifyRuntime(receipt, expected, context);
});

test("timing plan covers every native app, payload and source without any HTML timing", () => {
  const options = parseArgs(["j1", "--group", "json-api"]), plan = timingPlan(options);
  assert.equal(plan.length, 10 * 4 * 3);
  assert.equal(new Set(plan.map((p) => `${p.app}:${p.profile.key}:${p.pass}`)).size, 120);
  for (const item of plan) {
    assert.deepEqual(item.stages, ["cold", "warmup", "fixed", "sat64", "sat256"]);
    assert.ok(route(item.profile).startsWith("/api/"));
    const args = appArgs({ name: "test", profile: item.profile, imageId: "immutable", network: "owned", upstream: "http://owned-api:8080", fixtures: "/test", cpus: cpuSettings({}) });
    assert.ok(args.includes(`${item.profile.payload === "catalog-v1" ? "CATALOG" : "MARKETPLACE"}_SOURCE=${item.profile.source}`));
    assert.equal(args.at(-1), "immutable"); assert.ok(!args.includes("PROFILE=matched"));
  }
  assert.notEqual(buildPlan("aspnet", "catalog-v1").context, buildPlan("aspnet-aot", "catalog-v1").context);
  assert.match(buildPlan("corten", "catalog-v1").dockerfile, /bench\/catalog\/corten/);
  assert.match(buildPlan("corten", "marketplace-v2").dockerfile, /bench\/marketplace\/corten/);
  assert.deepEqual(["warmup", "fixed", "sat64", "sat256"].map((p) => loadConfig(options, p).vus), [32, 64, 64, 256]);
  assert.throws(() => timingPlan({ ...options, apps: ["corten"] }));
  const cpus = cpuSettings({ CATALOG_APP_CPUS: "7", BENCH_APP_CPUS: "8" }); assert.equal(cpus.app.cpuset, null);
  assert.throws(() => cpuSettings({ JSON_API_APP_CPUS: "0", JSON_API_LOAD_CPUS: "0" }));
  const load = readFileSync(join(here, "load.js"), "utf8");
  assert.ok(load.includes('"/api/catalog/record_"') && load.includes('"/api/marketplace/item_"'));
  assert.ok(!/browser|text\/html|FormData/.test(load));
});

test("opt-in pacing changes only API warmup, not the timed phases or the fixture warmup", () => {
  const args = ["j1", "--group", "json-api"];
  const legacy = parseArgs(args), paced = parseArgs([...args, "--pace-api-warmup"]);
  assert.ok(!Object.hasOwn(legacy, "paceApiWarmup"));
  assert.equal(paced.paceApiWarmup, true);
  for (const source of ["api", "fixture"]) {
    for (const phase of ["warmup", "fixed", "sat64", "sat256"]) {
      const old = loadConfig(legacy, phase, source);
      assert.deepEqual(loadConfig(paced, phase, source), phase === "warmup" && source === "api"
        ? { ...old, minIterationDuration: "214ms" } : old);
    }
  }
  assert.throws(() => loadConfig(paced, "warmup"), /source/);
});

test("app order rotates deterministically across passes while every explicit profile keeps a complete matrix", async () => {
  for (const passes of [1, 3, 5]) {
    const options = parseArgs(["j1", "--group", "json-api", "--passes", String(passes)]), before = structuredClone(options);
    const plan = timingPlan(options), group = descriptor();
    assert.deepEqual(timingPlan(options), plan); assert.deepEqual(options, before);
    assert.equal(plan.length, group.apps.length * group.cases.length * passes);
    assert.equal(new Set(plan.map((p) => `${p.app}:${p.profile.key}:${p.pass}`)).size, plan.length);
    for (let pass = 1; pass <= passes; pass++) {
      const offset = Math.floor((pass - 1) * group.apps.length / passes);
      const expected = group.apps.slice(offset).concat(group.apps.slice(0, offset));
      assert.deepEqual(plan.filter((item) => item.pass === pass).map((item) => item.profile.key),
        group.cases.flatMap((profile) => group.apps.map(() => profile.key)));
      for (const profile of group.cases) {
        const items = plan.filter((item) => item.pass === pass && item.profile.key === profile.key);
        assert.deepEqual(items.map((item) => item.app), expected);
        assert.ok(items.every((item) => JSON.stringify(item.profile) === JSON.stringify(profile)));
      }
    }
    const measured = [];
    await executeMatrix(options, { prepare: async () => {}, check: async () => true, gate: async () => {},
      measure: async (item) => measured.push(item), failure: async (...args) => assert.fail(JSON.stringify(args)) }, plan);
    assert.deepEqual(measured, plan, "native execution consumes exactly the rotated plan");
    const wrong = structuredClone(plan); [wrong[0], wrong[1]] = [wrong[1], wrong[0]];
    await assert.rejects(executeMatrix(options, {}, wrong), /effective timing plan differs/);
  }
  const runner = readFileSync(join(here, "run.mjs"), "utf8");
  assert.match(runner, /timingPlan: c\.timingPlan\(options\)/);
  assert.match(runner, /\}, summary\.timingPlan\)/, "runner consumes the plan recorded in its summary");
});

test("fake native operations execute the full matrix, and missing builds or failed functional checks block all timing", async () => {
  const options = parseArgs(["j1", "--group", "json-api", "--passes", "1"]);
  for (const fault of [null, "missing-aot", "build-failed", "functional-failed", "check-only"]) {
    const seen = [], failures = [];
    const io = {
      prepare: async (app, payload) => { seen.push(["prepare", app, payload]); if ((fault === "missing-aot" && app === "aspnet-aot") || (fault === "build-failed" && app === "spring")) throw Error("implementation absent"); },
      check: async (app, profile) => { seen.push(["check", app, profile.key]); if (fault === "functional-failed" && app === "gin") return false;
        if (fault === "missing-aot" && app === "aspnet-aot") throw Error("endpoint absent"); return true; },
      gate: async (qualified) => seen.push(["gate", qualified]), measure: async (item) => seen.push(["measure", item]),
      failure: async (...args) => failures.push(args),
    };
    await executeMatrix({ ...options, checkOnly: fault === "check-only" }, io);
    assert.equal(seen.filter(([op]) => op === "prepare").length, 20);
    assert.equal(seen.filter(([op]) => op === "check").length, 40, "failures do not filter selected rows");
    assert.equal(seen.filter(([op]) => op === "measure").length, fault === null ? 40 : 0);
    if (fault === null) assert.ok(seen.findIndex(([op]) => op === "measure") > seen.findIndex(([op]) => op === "gate"));
    if (fault === "missing-aot") assert.equal(failures.length, 6);
  }
});

test("JSON API accepts a timed build and rejects the retired audit option", () => {
  const args = ["j1", "--group", "json-api", "--build"];
  const options = parseArgs(args);
  assert.equal(options.build, true);
  assert.equal(options.checkOnly, false);
  assert.throws(() => parseArgs([...args, "--receipts", "old.json"]), /unknown option/i);
});
