import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { allApps, catalogPeers } from "../fullstack/inventory.mjs";
import { contractSha256, definition, registrySchema, selectedApps } from "../workloads/registry.mjs";
import { parseArgs, sources } from "./contract.mjs";
import { groupDescriptor, timingPlan } from "./group.mjs";
import { inspectCatalog, renderCatalog } from "./report.mjs";
import { workerRound } from "./workers-fixture.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const inventory = Object.fromEntries(Object.entries({ ...allApps, ...catalogPeers }).filter(([, app]) => app.pages !== false));
const names = ["corten", "aspnet", "express", "fastapi", "axum-maud", "drogon", "gin", "proa"];
const sample = workerRound().summary;
const result = () => structuredClone(sample);

test("explicit catalog-page selection is exactly the registry eight, not a default or subset", () => {
  const descriptor = groupDescriptor("catalog-page");
  assert.deepEqual(descriptor.apps, names);
  assert.deepEqual(descriptor.apps, selectedApps("catalog-page"));
  assert.deepEqual(descriptor.cases, definition("catalog-page").cases);
  assert.equal(descriptor.registrySchema, registrySchema);
  assert.equal(descriptor.contractSha256, contractSha256("catalog-page"));
  assert.deepEqual(descriptor.targets, ["page"]);
  assert.deepEqual(descriptor.sources, sources);
  assert.deepEqual(descriptor.correctnessTargets, ["page", "json"]);
  assert.deepEqual(parseArgs(["c1", "--group", "catalog-page"], inventory).apps, names);
  assert.throws(() => timingPlan(parseArgs(["c1"], inventory)), /catalog-page/);
  assert.equal(parseArgs(["c1", "--check-only"], Object.fromEntries(Object.entries(allApps).filter(([, a]) => a.pages !== false))).apps.length, 20);
  assert.deepEqual(parseArgs(["c1", "--check-only", "--apps", "gin"], inventory).apps, ["gin"]);
  descriptor.apps.pop();
  assert.deepEqual(groupDescriptor("catalog-page").apps, names, "caller mutation cannot change selection");
});

test("group CLI rejects other/missing/duplicate groups, overrides and incomplete native inventories", () => {
  for (const args of [
    ["--group"], ["--group", "json-api"], ["--group", "catalog-page", "--group", "catalog-page"],
    ["--group", "catalog-page", "--apps", "corten"], ["--apps", "corten", "--group", "catalog-page"],
  ]) assert.throws(() => parseArgs(["c1", ...args], inventory), args.join(" "));
  const incomplete = { ...inventory }; delete incomplete.fastapi;
  assert.throws(() => parseArgs(["c1", "--group", "catalog-page"], incomplete), /requires every registry app/);
});

test("the consumed timing plan covers both sources and every pass, with no JSON cold/warmup/load timing", () => {
  const options = parseArgs(["c1", "--group", "catalog-page"], inventory);
  const plan = timingPlan(options);
  assert.equal(plan.length, 8 * 2 * 3);
  assert.equal(new Set(plan.map((p) => `${p.app}:${p.key}:${p.pass}`)).size, 48);
  for (const app of names) for (const source of sources) for (const pass of [1, 2, 3]) {
    assert.deepEqual(plan.filter((p) => p.app === app && p.source === source && p.pass === pass),
      [{ app, pass, ...definition("catalog-page").cases.find((c) => c.source === source) }]);
  }
  assert.ok(plan.every((p) => p.target === "page" && p.payload === "catalog-v1" && p.locale === null));
  assert.throws(() => timingPlan({ ...options, apps: ["corten"] }), /exact registry apps/);
  const runner = readFileSync(join(here, "run.mjs"), "utf8");
  assert.match(runner, /timingPlan\(options\)/);
  assert.match(runner, /for \(const \{ app, pass, source, target, \.\.\.profile \} of plan\)/);
  assert.match(runner, /coldStart\(name, source, target,/);
  assert.ok(runner.includes('load({ app, source, target, phase: "warmup"'));
  assert.ok(runner.includes("load({ app, source, target, phase, seconds: options.duration"));
});

test("complete group evidence reports only eight apps and page columns, disclosing stronger native gates", () => {
  const report = inspectCatalog(result(), "a".repeat(40));
  assert.equal(report.baseline, true);
  assert.deepEqual(Object.keys(report.apps), names);
  assert.deepEqual(Object.keys(report.apps.corten), ["fixture-page", "api-page"]);
  const markdown = renderCatalog(report);
  assert.match(markdown, /catalog-page/);
  assert.ok(markdown.includes(contractSha256("catalog-page")));
  assert.match(markdown, /page AND JSON; JSON is not timed/);
  assert.match(markdown, /Document header contract: `catalog-document-headers\/v1`/);
  assert.ok(markdown.includes(`After-run commit: \`${"a".repeat(40)}\`; tree dirty after run: false.`));
  assert.match(markdown, /Memory page successful req\/s \| HTTP page successful req\/s/);
  assert.doesNotMatch(markdown, /Memory JSON req\/s|HTTP JSON req\/s/);
});

test("a group requires clean unchanged after-run HEAD/tree provenance", () => {
  for (const change of [
    (s) => { delete s.commitAfter; }, (s) => { delete s.dirtyAfter; },
    (s) => { s.commitAfter = "c".repeat(40); }, (s) => { s.dirtyAfter = true; },
    (s) => { s.commitAfter = "not a commit"; }, (s) => { s.dirtyAfter = "false"; },
  ]) {
    const s = result(); change(s);
    assert.equal(inspectCatalog(s).baseline, false);
  }
});

test("cold evidence cannot exceed the runner startup timeout", () => {
  for (const timeout of [undefined, 0, -1, "120", NaN]) {
    const s = result(); s.options.startupTimeout = timeout;
    assert.equal(inspectCatalog(s).baseline, false);
  }
  const s = result();
  const cold = s.apps.corten.runs["fixture-page"][0].cold;
  cold.first200MsFromContainerStart = s.options.startupTimeout * 1000 + 1;
  cold.first200At = new Date(Date.parse(cold.containerStartedAt) + cold.first200MsFromContainerStart).toISOString();
  assert.equal(inspectCatalog(s).baseline, false);
});

test("runner captures after-run provenance after cleanup and makes provenance failures unsuccessful", () => {
  const runner = readFileSync(join(here, "run.mjs"), "utf8");
  const capture = runner.indexOf('summary.commitAfter = await command("git", ["rev-parse", "HEAD"], { cleanup: true })');
  assert.ok(capture > runner.indexOf('await docker(["network", "rm", info.Id]'), "capture follows owned resource cleanup");
  assert.ok(runner.includes('summary.dirtyAfter = (await command("git", ["status", "--porcelain"], { cleanup: true })).length > 0'));
  assert.match(runner.slice(capture), /assert\.equal\(summary\.commitAfter, summary\.commit,/);
  assert.match(runner.slice(capture), /assert\.equal\(summary\.dirtyAfter, false,/);
  assert.match(runner.slice(capture), /catch \(e\) \{ summary\.complete = false; fail\(null, null, "tree provenance", e\); \}/);
});

test("group aggregates must exactly rederive from every saved phase and requested pass count", () => {
  for (const change of [
    (s) => { delete s.apps.corten.phases; },
    (s) => { delete s.apps.corten.phases["fixture-page"]; },
    (s) => { delete s.apps.corten.phases["fixture-page"].fixed; },
    (s) => { delete s.apps.corten.phases["fixture-page"].fixed.perCpuSecond; },
    (s) => { s.apps.corten.phases["fixture-page"].fixed.perCpuSecond.median *= 2; },
    (s) => { s.apps.corten.phases["fixture-page"].fixed.rps.min = 1; },
    (s) => { s.apps.corten.phases["fixture-page"].sat64.cpuUsec.max = 1; },
    (s) => { s.apps.gin.phases["api-page"].sat256.memMaxMiB.median = 999; },
    (s) => { s.apps.corten.phases["fixture-page"].fixed.asked = 3; },
    (s) => { s.apps.corten.phases["fixture-page"].fixed.passes = 3; },
    (s) => { s.apps.corten.phases["fixture-page"].fixed.extra = 1; },
    (s) => { s.apps.corten.runs["fixture-page"][0].phases.fixed.perCpuSecond *= 2; },
  ]) {
    const s = result(); change(s);
    assert.equal(inspectCatalog(s).baseline, false);
  }
  for (const change of [
    (s) => { s.apps.corten.phases["fixture-page"].warmup = {}; },
    (s) => { s.apps.corten.phases["fixture-json"] = {}; },
    (s) => { s.apps.corten.phases["other-page"] = {}; },
  ]) { const s = result(); change(s); assert.throws(() => inspectCatalog(s)); }
});

test("group rejects schema downgrades, changed contracts, duplicate/wrong selection and extra app evidence", () => {
  for (const change of [
    (s) => { delete s.schema; }, (s) => { delete s.group; }, (s) => { delete s.options.group; },
    (s) => { s.schema = "catalog-group-results/v2"; }, (s) => { s.group.contractSha256 = "0".repeat(64); },
    (s) => { s.group.cases[0].payload = "marketplace-v2"; }, (s) => { s.group.targets.push("json"); },
    (s) => { s.group.sources = ["fixture", "fixture"]; }, (s) => { s.options.apps[1] = "corten"; },
    (s) => { s.options.apps.pop(); }, (s) => { s.apps.nextjs = s.apps.corten; },
  ]) { const s = result(); change(s); assert.throws(() => inspectCatalog(s)); }
});

test("wrong app/source/target/payload/image and duplicate pass/profile evidence cannot certify a group", () => {
  for (const change of [
    (s) => { s.apps.corten.checks.other = s.apps.corten.checks.api; },
    (s) => { s.apps.corten.checks.api = structuredClone(s.apps.corten.checks.fixture); },
    (s) => { s.apps.corten.checks.fixture.qualification.app = "gin"; },
    (s) => { s.apps.corten.checks.api.qualification.targets = ["page", "page"]; },
    (s) => { s.apps.corten.runs["fixture-json"] = s.apps.corten.runs["fixture-page"]; },
    (s) => { s.apps.corten.runs["other-page"] = []; },
    (s) => { s.apps.corten.runs["fixture-page"].push(s.apps.corten.runs["fixture-page"][0]); },
    (s) => { s.apps.corten.runs["fixture-page"][0].evidence.app = "gin"; },
    (s) => { s.apps.corten.runs["fixture-page"][0].evidence.source = "api"; },
    (s) => { s.apps.corten.runs["fixture-page"][0].evidence.target = "json"; },
    (s) => { s.apps.corten.runs["fixture-page"][0].evidence.payload = "marketplace-v2"; },
    (s) => { s.apps.corten.runs["fixture-page"][0].evidence.imageId = `sha256:${"c".repeat(64)}`; },
    (s) => { delete s.apps.corten.imageId; },
    (s) => { s.apps.corten.runs["fixture-page"][0].cold.path = "/api/catalog/record_1"; },
    (s) => { s.apps.corten.phases = { "fixture-json": {} }; },
  ]) { const s = result(); change(s); assert.throws(() => inspectCatalog(s)); }
  const s = result();
  s.apps.corten.checks.fixture.profiles[1] = s.apps.corten.checks.fixture.profiles[0];
  assert.equal(inspectCatalog(s).baseline, false);
});

test("missing evidence and unsuccessful non-sat64 phases stay incomplete despite aggregate success flags", () => {
  for (const change of [
    (s) => { delete s.apps.gin; },
    (s) => { delete s.apps.corten.checks.api; }, (s) => { delete s.apps.corten.checks.api.qualification; },
    (s) => { s.apps.corten.checks.api.upstream.uncachedJson = false; },
    (s) => { delete s.apps.corten.runs["api-page"]; }, (s) => { s.apps.corten.runs["api-page"].pop(); },
    (s) => { delete s.apps.corten.runs["fixture-page"][0].evidence; },
    (s) => { delete s.apps.corten.runs["fixture-page"][0].cold; },
    (s) => { s.apps.corten.runs["fixture-page"][0].cold.first200MsFromContainerStart = -1; },
    (s) => { delete s.apps.corten.runs["fixture-page"][0].warmup; },
    (s) => { delete s.apps.corten.runs["fixture-page"][0].phases.fixed; },
    (s) => { s.apps.corten.runs["fixture-page"][0].phases.sat256.failed = 1; },
    (s) => { s.apps.corten.runs["fixture-page"][0].phases.fixed.cpuUsec = 0; },
    (s) => { s.options.checkOnly = true; }, (s) => { s.dirty = true; },
  ]) {
    const s = result(); change(s);
    assert.equal(inspectCatalog(s).baseline, false);
  }
});

test("strict report CLI accepts complete group evidence and rejects missing evidence without Docker", () => {
  const folder = mkdtempSync(join(tmpdir(), "catalog-group-report-"));
  const file = join(folder, "summary.json");
  const run = () => spawnSync(process.execPath, [join(here, "report.mjs"), file, "--require-complete", "--commit", "a".repeat(40)],
    { encoding: "utf8", windowsHide: true, timeout: 10000 });
  try {
    writeFileSync(file, JSON.stringify(result()));
    const complete = run(); assert.equal(complete.status, 0, complete.stderr);
    assert.match(complete.stdout, /\*\*COMPLETE\*\*/);
    for (const change of [
      (s) => { delete s.apps.gin.runs["api-page"]; }, (s) => { s.dirtyAfter = true; },
      (s) => { s.commitAfter = "c".repeat(40); },
      (s) => { s.apps.corten.phases["fixture-page"].fixed.perCpuSecond.median = 999; },
    ]) {
      const s = result(); change(s);
      writeFileSync(file, JSON.stringify(s));
      const partial = run(); assert.equal(partial.status, 1, partial.stderr);
      assert.match(partial.stdout, /FAILED OR INCOMPLETE/);
    }
  } finally {
    assert.equal(dirname(folder), join(tmpdir(), "."), "cleanup remains in the task temp directory");
    rmSync(folder, { recursive: true, force: true });
  }
});
