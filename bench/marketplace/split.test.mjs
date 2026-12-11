import assert from "node:assert/strict";
import { test } from "node:test";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { runtimeEngine } from "../catalog/apparatus.mjs";
import { summarizeSamples } from "../catalog/stats.mjs";
import { locales, workload } from "./contract.mjs";
import { records } from "./fixtures.mjs";
import { groupApps, groupNames } from "./groups.mjs";
import { boundedFeatureProfile, boundedQualificationSettings, featureProfile, produceBoundedQualification, qualification, qualificationSettings } from "./feature-contract.mjs";
import { boundedQualificationProbes, qualificationProbes } from "./qualification-fixture.mjs";
import { appStop, cpuSettings, inventory, maxDroplets, parseArgs, parsePart, partName, phases, resultSchema, sources, splitApps, splitSubject, stageAggregate, timedProfilesFor, v5Schema } from "./run-contract.mjs";
import { report, validateSummary } from "./report.mjs";
import { compare } from "./compare.mjs";
import { betweenDroplets, cleanOutcome, mergeParts, outcomeFields } from "./split.mjs";
import { evidenceVersion } from "./raw-contract.mjs";

const commit = "a".repeat(40), group = "production";
const qualified = (historical = false, missingCsp = false) => Object.fromEntries(sources.map((source) => {
  const probes = historical ? qualificationProbes() : boundedQualificationProbes(source);
  if (missingCsp) delete probes.page.headers["content-security-policy"];
  return [source, historical ? qualification(probes, source) : produceBoundedQualification(probes, source)];
}));
// Excluded by its raw qualification: not timed, so no runs or aggregates.
const exclude = (a, historical = false) => Object.assign(a, { qualification: qualified(historical, true), runs: {}, phases: {} });
// A whole round of a named group shaped like run.mjs writes it: candidate i serves 1000 + 37i +
// pass requests per phase, and every candidate qualified on both sources.
function full(round = "r17", g = group, schema = resultSchema) {
  const timedProfiles = timedProfilesFor(schema);
  const historical = schema === v5Schema;
  const apps = groupApps(g);
  const s = { schema, workload, round, runId: `marketplace-${round}-0000000000`, commit, dirty: false, complete: true, checksPassed: true,
    failures: [], cleanupFailures: [], finishedCommit: commit, finishedDirty: false,
    startedAt: "2026-01-01T00:00:00.000Z", finishedAt: "2026-01-01T01:00:00.000Z", options: { round, build: true, apps, checkOnly: false, ...nightly, startupTimeout: 120, group: g }, apps: {},
    host: { cpu: "Synthetic CPU", onlineCpus: "0-7", platform: "test", release: "test", node: "test", docker: "test" }, tools: Object.fromEntries(["upstream", "checker", "k6"].map((k) => [k, { imageId: `sha256:${"b".repeat(64)}` }])),
    fixtureSha256: createHash("sha256").update(JSON.stringify(records())).digest("hex"), measurement: { profiles: timedProfiles, upstream: "Synthetic test only", cpuWindow: "Not measured", coldClock: "Synthetic test only", cpus: cpuSettings({}), encoding: "identity", fixedRate: 150, appMemoryBytes: 2 ** 30, upstreamMemoryBytes: 512 * 2 ** 20, featureProfile: historical ? featureProfile : boundedFeatureProfile, qualificationSettings: historical ? qualificationSettings : boundedQualificationSettings } };
  apps.forEach((app, i) => {
    const a = s.apps[app] = { label: app, image: `cb-marketplace-production-${app}`, imageId: `sha256:${"b".repeat(64)}`, builtCommit: commit, builtDirty: false, checks: {}, runs: {}, phases: {}, qualification: qualified(historical) };
    for (const source of sources) {
      a.checks[source] = { workload, source, jsonRecords: 500, pages: 264, profiles: locales.flatMap((locale) => [false, true].flatMap((javaScriptEnabled) => [false, true].map((mobile) => ({ locale, javaScriptEnabled, mobile, passed: true })))),
        upstream: source === "api" ? { readsPerRequest: 1, uncachedPage: true, uncachedJson: true, jsonReserialized: true, errors: true } : null };
      for (const { key, locale, target } of timedProfiles.filter((p) => p.source === source)) {
        const warmup = { requests: 1000, rps: 1000, p50: 1, p95: 2, p99: 3, failed: 0, failedRate: 0, dropped: 0, checksFailed: 0, appOutcome: false };
        a.runs[key] = [1, 2, 3].map((pass) => {
          const stats = { cpuUsec: 1000000, samples: 3, cpuAvgPct: 100, cpuMaxPct: 110, memAvgMiB: 10, memMaxMiB: 11 };
          const n = 1000 + 37 * i + pass;
          return { pass, locale, complete: true, startedAt: "2026-01-01T00:01:00.000Z", finishedAt: "2026-01-01T00:03:00.000Z",
            cold: { containerStartedAt: "2026-01-01T00:02:00.000Z", first200At: "2026-01-01T00:02:01.000Z", first200MsFromContainerStart: 1000, measuredBeforeReadinessOrWarmup: true, path: target === "json" ? "/api/marketplace/item_1" : `/marketplace/${locale === "rotating" ? "en-US" : locale}/item_1`, attempts: 1, bytes: 100, successfulRequestMs: 1 },
            warmup, phases: Object.fromEntries(phases.map((p) => [p, { ...warmup, ...stats, requests: n, rps: n, perCpuSecond: n, upstream: source === "api" ? { ...stats, cpuAvgPct: 50, highCpu: false } : null }])) };
        });
        a.phases[key] = Object.fromEntries(phases.map((p) => [p, stageAggregate(a.runs[key], p, 3)]));
      }
    }
  });
  return s;
}
// One app's numbers on a faster or slower machine: f times the requests in every phase.
function scale(a, f) {
  for (const [key, runs] of Object.entries(a.runs)) {
    for (const run of runs) for (const p of Object.values(run.phases)) { p.requests = Math.round(p.requests * f); p.rps = p.requests; p.perCpuSecond = p.requests / (p.cpuUsec / 1e6); }
    a.phases[key] = Object.fromEntries(phases.map((p) => [p, stageAggregate(runs, p, 3)]));
  }
}
// Droplet k's part of a group round split n ways, as run.mjs --group g --part k/n writes it:
// its share of the candidates, each qualified, the ones in excluded not timed.
function part(k, n, { round = "r17", g = group, cortenScale = 1, excluded = [], schema = resultSchema } = {}) {
  const s = full(round, g, schema), share = splitApps(g, n)[k - 1];
  s.options = { ...s.options, apps: share, part: { index: k, of: n } };
  s.apps = Object.fromEntries(share.map((app) => [app, s.apps[app]]));
  s.runId = `marketplace-${round}-d${k}`;
  s.host = { ...s.host, cpu: `Synthetic CPU d${k}` };
  if (k > 1) s.finishedAt = `2026-01-01T01:00:0${k}.000Z`;
  if (cortenScale !== 1) scale(s.apps.corten, cortenScale);
  for (const app of excluded) exclude(s.apps[app], schema === v5Schema);
  return validateSummary(s);
}
// The app's container stopped in this pass and phase: the run keeps the phases before it, and no
// later pass of the profile ran, as run.mjs records it.
function stopRuns(a, key, pass, phase) {
  const runs = a.runs[key];
  runs.length = pass;
  const run = runs[pass - 1];
  run.complete = false;
  run.phases = Object.fromEntries(phases.slice(0, phases.indexOf(phase)).map((p) => [p, run.phases[p]]));
  run.stopped = appStop({ Running: false, OOMKilled: true, ExitCode: 137 }, pass, phase);
  for (const p of phases) a.phases[key][p] = stageAggregate(runs, p, 3);
}
const merged = (n, options = {}) => validateSummary(mergeParts(options.round ?? "r17", Array.from({ length: n }, (_, i) => part(i + 1, n, i === 1 ? options : { round: options.round }))));

test("the split runtime report counts distinct adapters and points to each part's image observations", () => {
  const parts = [part(1, 2), part(2, 2)];
  for (const p of parts) {
    for (const [app, a] of Object.entries(p.apps)) {
      a.runtimeObservation = { status: "unavailable", reason: runtimeEngine(app) ? "probe-failed" : "no-runtime-probe" };
    }
  }
  const next = parts.find(({ apps }) => apps.nextjs).apps.nextjs;
  next.runtimeObservation = { status: "observed", imageId: next.imageId, engine: "node", version: "26.13.1" };
  const summary = validateSummary(mergeParts("r17", parts));
  assert.match(report(summary), new RegExp(`Runtime evidence: 1/${groupApps(group).length} distinct candidate adapters`));
  assert.match(report(summary), /runtime-observations\.json` in each native part/);
  delete parts[1].apps.corten.runtimeObservation;
  assert.throws(() => mergeParts("r17", parts), /split parts differ in runtime evidence/);
});

for (const schema of [v5Schema, resultSchema]) test(`${schema} split keeps a part's representable memory mean without claiming native receipts`, () => {
  const parts = [part(1, 2, { schema }), part(2, 2, { schema })];
  for (const p of parts) p.evidenceVersion = evidenceVersion;
  const upstream = parts[1].apps.corten.runs["api-neutral-json"][0].phases.sat64.upstream;
  const { samples, memAvgMiB, memMaxMiB } = summarizeSamples(Array(31).fill({ cpu: 50, mem: 100.9 }));
  assert.ok(memAvgMiB > memMaxMiB);
  Object.assign(upstream, { samples, memAvgMiB, memMaxMiB });
  parts.forEach(validateSummary);
  const summary = mergeParts("r17", parts);
  assert.equal(summary.evidenceVersion, undefined);
  assert.equal(summary.split.parts[1].corten.runs["api-neutral-json"][0].phases.sat64.upstream.memAvgMiB, memAvgMiB);
  assert.match(report(summary), /split across 2 droplets/);
  upstream.memAvgMiB = 100.90000000000005;
  assert.throws(() => validateSummary(summary), /missing\/invalid measurement/);
});

test("a split gives every droplet Corten and each other candidate of its group to exactly one droplet, in the group's order", () => {
  assert.equal(splitSubject, "corten");
  for (const g of groupNames) {
    const candidates = groupApps(g);
    assert.equal(maxDroplets(g), candidates.length - 1);
    for (let n = 2; n <= maxDroplets(g); n++) {
      const shares = splitApps(g, n);
      assert.equal(shares.length, n);
      for (const share of shares) {
        assert.ok(share.includes("corten"));
        assert.deepEqual(share, candidates.filter((app) => share.includes(app)), "the group's order");
      }
      for (const app of candidates.filter((a) => a !== "corten")) assert.equal(shares.filter((s) => s.includes(app)).length, 1, app);
      assert.deepEqual([...new Set(shares.flat())].sort(), [...candidates].sort(), "no app outside the group, none left out");
    }
  }
  // No second anchor: axum-maud is on no production droplet, and in the full qualification group
  // it is one candidate on one droplet like any other.
  assert.ok(!splitApps("production", 3).flat().includes("axum-maud"));
  assert.equal(splitApps("production-qualify", 4).filter((s) => s.includes("axum-maud")).length, 1);
  assert.deepEqual(splitApps("production", 2), [["corten", "nextjs", "fastapi", "topcoat"], ["corten", "aspnet", "express", "leptos"]]);
  for (const n of [0, 1, maxDroplets(group) + 1, 2.5, "2"]) assert.throws(() => splitApps(group, n));
  assert.throws(() => splitApps(undefined, 2), /named group/);
  assert.throws(() => splitApps("production-performant", 3 + 1));
  assert.deepEqual(parsePart("2/3"), { index: 2, of: 3 });
  for (const bad of ["4/3", "0/3", "1/1", "2", "a/b", " 1/2", { index: 1, of: 2, extra: true }]) assert.throws(() => parsePart(bad));
  assert.equal(partName("r17", { index: 2, of: 3 }), "r17-d2"); assert.equal(partName("r17", null), "r17");
});

test("run.mjs --part measures one droplet's share of a named group, and only with --group", () => {
  const options = parseArgs(["r17", "--group", group, "--part", "2/3", "--build", "--passes", "3"], inventory);
  assert.deepEqual(options.apps, splitApps(group, 3)[1]); assert.deepEqual(options.part, { index: 2, of: 3 }); assert.equal(options.group, group); assert.equal(options.build, true);
  assert.deepEqual(parseArgs(["r17", "--part", "1/2", "--group", group], inventory).apps, splitApps(group, 2)[0]);
  assert.equal(parseArgs(["r17", "--group", group, "--build"], inventory).part, undefined);
  assert.ok(!("part" in parseArgs(["r17", "--group", group], inventory)), "a whole round's options are unchanged");
  for (const args of [["r17", "--part", "2/3"], ["r17", "--group", group, "--part", "2/3", "--apps", "corten"], ["r17", "--group", group, "--part", "4/3"], ["r17", "--group", group, "--part", "2/7"],
    ["r17", "--group", group, "--part", "1/2", "--part", "1/2"], ["r17", "--group", group, "--part"]]) assert.throws(() => parseArgs(args, inventory), args.join(" "));
});

test("droplets' parts merge into one round of the group, each candidate from its own droplet, Corten on every droplet", () => {
  const parts = [part(1, 2), part(2, 2)];
  const s = validateSummary(mergeParts("r17", parts));
  assert.deepEqual(Object.keys(s.apps), groupApps(group));
  assert.deepEqual(s.options.apps, groupApps(group)); assert.equal(s.options.group, group);
  assert.equal(s.apps.corten, parts[0].apps.corten);
  assert.equal(s.apps.nextjs, parts[0].apps.nextjs); assert.equal(s.apps.leptos, parts[1].apps.leptos);
  assert.deepEqual(s.split.parts.map((p) => p.host.cpu), ["Synthetic CPU d1", "Synthetic CPU d2"]);
  assert.equal(s.split.parts[1].corten, parts[1].apps.corten);
  assert.ok(!("axum-maud" in s.apps) && s.split.parts.every((p) => !("anchors" in p)), "no second anchor");
  assert.equal(s.finishedAt, parts[1].finishedAt); assert.equal(s.options.part, undefined);
  for (const [k, change] of [[2, (v) => { v.commit = "d".repeat(40); }], [2, (v) => { v.options.duration = 60; }], [2, (v) => { v.options.part = { index: 1, of: 2 }; }], [2, (v) => { v.measurement = { ...v.measurement, encoding: "gzip" }; }],
    [2, (v) => { v.options.group = "production-popular"; }], [1, (v) => { delete v.apps.topcoat; }]]) {
    const bad = structuredClone(parts); change(bad[k - 1]); assert.throws(() => mergeParts("r17", bad));
  }
  assert.throws(() => mergeParts("r18", parts));
  assert.throws(() => mergeParts("r17", [parts[0]]), "one part is not a split");
  for (const change of [(v) => { v.split.parts[1].apps.pop(); }, (v) => { delete v.split.parts[1].corten; }, (v) => { v.split.parts[0].host = { ...v.split.parts[0].host, cpu: "other" }; },
    (v) => { v.split.parts[1].corten.phases["fixture-rotating-page"].sat64.rps.median++; }, (v) => { v.split.parts[1].startedAt = "2025-12-31T00:00:00.000Z"; }, (v) => { v.options.part = { index: 1, of: 2 }; },
    (v) => { delete v.apps.leptos; }, (v) => { v.options.apps = v.options.apps.slice(0, 4); }, (v) => { delete v.options.group; }, (v) => { v.schema = "marketplace-results/v4"; }]) {
    const bad = structuredClone(s); change(bad); assert.throws(() => validateSummary(bad));
  }
  assert.throws(() => validateSummary({ ...parts[1], apps: { ...parts[1].apps, aspnet: undefined } }));
});

test("bounded split parts merge only with the same qualification contract", () => {
  const archived = [part(1, 2, { schema: v5Schema }), part(2, 2, { schema: v5Schema })];
  const active = structuredClone(archived);
  for (const s of active) {
    s.measurement.featureProfile = boundedFeatureProfile;
    s.measurement.qualificationSettings = boundedQualificationSettings;
    for (const a of Object.values(s.apps)) a.qualification = Object.fromEntries(sources.map((source) =>
      [source, produceBoundedQualification(boundedQualificationProbes(source), source)]));
    validateSummary(s);
  }
  assert.throws(() => mergeParts("r17", [active[0], archived[1]]), /measurement differs/);
  const mergedActive = structuredClone(mergeParts("r17", active));
  assert.match(report(mergedActive), /^Connection-flood resistance: not measured\.$/m);
  mergedActive.split.parts[1].corten.qualification.api = archived[1].apps.corten.qualification.api;
  assert.throws(() => validateSummary(mergedActive));
});

test("every candidate is accounted for once, timed when admitted and kept with its evidence when excluded", () => {
  // d2 excludes aspnet on its raw qualification: it is not timed, and the merge keeps its evidence.
  const s = merged(2, { excluded: ["aspnet"] });
  assert.deepEqual(s.apps.aspnet.runs, {}); assert.deepEqual(s.apps.aspnet.qualification.api.missing.length > 0, true);
  const text = report(s);
  assert.match(text, /^\| Candidate \| Droplet \| Result \| Missing required work \|$/m);
  assert.match(text, /^\| aspnet \| r17-d2 \| excluded, not timed \| fixture: .+; api: .+ \|$/m);
  assert.match(text, /^\| corten \| r17-d1 \| admitted \| none \|$/m); assert.match(text, /^\| corten \| r17-d2 \| admitted \| none \|$/m);
  assert.doesNotMatch(text, /^\| aspnet \| r17-d2 \| \d/m, "an excluded candidate has no measured row");
  assert.match(text, /^Group: production\. Measured adapters: corten, nextjs, fastapi, express, topcoat, leptos\./m);
  // Evidence that does not match its raw probes, or an excluded candidate with runs, is refused.
  const forged = structuredClone(s); forged.apps.aspnet.qualification.api.eligible = true;
  assert.throws(() => validateSummary(forged));
  const timed = structuredClone(s); timed.apps.aspnet.runs = structuredClone(s.apps.nextjs.runs); timed.apps.aspnet.phases = structuredClone(s.apps.nextjs.phases);
  assert.throws(() => validateSummary(timed), /excluded candidate/);
  const noEvidence = structuredClone(s); delete noEvidence.apps.aspnet.qualification;
  assert.throws(() => validateSummary(noEvidence));
});

test("a part that did not finish clean does not merge, and the reader checks each part's outcome again", () => {
  const bad = [["complete", false], ["checksPassed", false], ["failures", ["leptos: build failed"]], ["cleanupFailures", ["leptos: container left"]],
    ["dirty", true], ["finishedCommit", "d".repeat(40)], ["finishedDirty", true]];
  for (const [key, value] of bad) {
    const d2 = structuredClone(part(2, 2)); d2[key] = value;
    assert.throws(() => mergeParts("r17", [part(1, 2), d2]), new RegExp(`^AssertionError.*d2's ${key} is .*: an unfinished or failed part does not merge`), key);
    // A merged summary whose part was edited afterwards is refused by the reader.
    const s = structuredClone(merged(2)); s.split.parts[1][key] = value;
    assert.throws(() => validateSummary(s), new RegExp(`d2's ${key} contradicts a finished, clean round`), key);
  }
  const s = merged(2);
  for (const p of s.split.parts) assert.deepEqual(Object.fromEntries(outcomeFields.map((key) => [key, p[key]])), cleanOutcome(commit));
  const missing = structuredClone(s); delete missing.split.parts[1].complete;
  assert.throws(() => validateSummary(missing), /d2: unexpected part fields/);
});

test("a split round's parts ran together, each its own run", () => {
  const d1 = part(1, 2);
  // d2 ran four days after d1 finished: not droplets started together.
  // Every time in it moves, so the part is consistent in itself.
  const late = validateSummary(JSON.parse(JSON.stringify(part(2, 2)).replaceAll("2026-01-01T", "2026-01-05T")));
  assert.throws(() => validateSummary(mergeParts("r17", [d1, late])), /a part started after another finished: the droplets did not run together/);
  const shared = structuredClone(part(2, 2)); shared.runId = d1.runId;
  assert.throws(() => validateSummary(mergeParts("r17", [d1, shared])), /two parts share a runId/);
  assert.match(report(merged(2)), /^This round ran on 2 droplets started together./m);
});

test("a ratio with a stopped stage on either side, its droplet's Corten or its own, is -", () => {
  const s = structuredClone(merged(2)), key = "fixture-rotating-page";
  stopRuns(s.split.parts[1].corten, key, 2, "sat64"); // d2's Corten
  stopRuns(s.apps.nextjs, key, 3, "sat256"); // a candidate on d1
  validateSummary(s);
  const text = report(s), start = text.indexOf("## Rotating pages (en-US/fr-FR/de-DE)\n");
  const rows = text.slice(start, text.indexOf("### HTTP source", start)).split("\n");
  const stopped = (a) => phases.filter((p) => a.phases[key][p].stopped).length;
  const dashes = (prefix) => rows.filter((l) => l.startsWith(prefix) && l.endsWith("| - | - |")).length;
  assert.equal(stopped(s.split.parts[1].corten), 3); assert.equal(stopped(s.apps.nextjs), 1);
  // Every stage d2's Corten stopped in: each d2 row, Corten's own included, has no ratio.
  for (const app of ["corten", "aspnet", "express", "leptos"]) assert.equal(rows.filter((l) => l.startsWith(`| ${app}`) && l.includes("| r17-d2 |") && l.endsWith("| - | - |")).length, 3, app);
  // d1's Corten ran all three passes: only nextjs's own stopped stage loses its ratio.
  assert.equal(dashes("| nextjs"), 1); assert.equal(dashes("| fastapi"), 0);
  assert.equal(rows.filter((l) => l.startsWith("| corten | r17-d1 |") && l.endsWith("| 1.00 | 1.00 |")).length, 3);
});

test("a part whose peers are all excluded is no comparison: it fails alone and in the merge", () => {
  const lone = { excluded: ["aspnet", "express", "leptos"] };
  assert.throws(() => part(2, 2, lone), /feature-qualified Corten and peer/);
  // Built past the part's own check, the merge still refuses it.
  const d2 = part(2, 2); for (const app of lone.excluded) exclude(d2.apps[app]);
  assert.throws(() => validateSummary(mergeParts("r17", [part(1, 2), d2])), /d2 needs a feature-qualified Corten and peer: a part whose peers are all excluded is no comparison/);
  // So does a droplet whose own Corten is excluded.
  const d1 = part(1, 2); exclude(d1.apps.corten);
  assert.throws(() => validateSummary(mergeParts("r17", [d1, part(2, 2)])));
});

test("the group reader keeps its whole-inventory check for a single host and takes no arbitrary subset", () => {
  // A whole round's candidates are its whole group; a share of them is a part, only with its part.
  const subset = full(); subset.options.apps = splitApps(group, 2)[0]; subset.apps = Object.fromEntries(subset.options.apps.map((a) => [a, subset.apps[a]]));
  assert.throws(() => validateSummary(subset));
  const wrongShare = structuredClone(part(1, 2)); wrongShare.options.part = { index: 2, of: 2 };
  assert.throws(() => validateSummary(wrongShare));
  const ungrouped = structuredClone(part(1, 2, { schema: v5Schema })); delete ungrouped.options.group; ungrouped.schema = "marketplace-results/v4";
  for (const app of Object.values(ungrouped.apps)) delete app.qualification;
  assert.throws(() => validateSummary(ungrouped), /named group/);
  validateSummary(full());
  assert.match(report(full()), /^# Marketplace v2 r17$/m);
});

test("a merged round prints every droplet's Corten in every table, with each candidate's ratio to its own Corten", () => {
  const text = report(merged(2));
  assert.match(text, /^# Marketplace v2 r17 \(split across 2 droplets\)$/m);
  assert.match(text, /CPU: d1 Synthetic CPU d1 \(online CPUs 0-7\); d2 Synthetic CPU d2 \(online CPUs 0-7\)\./);
  assert.match(text, /on its own droplet before that droplet's load/);
  const tables = text.split("\n").filter((l) => l.startsWith("| Framework |"));
  assert.equal(tables.length, 4 * 4);
  for (const header of tables) assert.match(header, /^\| Framework \| Droplet \|/);
  for (const header of tables.filter((h) => h.includes("req/s |"))) assert.match(header, /req\/s ratio to Corten \| CPU us\/request ratio to Corten \|$/);
  // Measured rows; the Feature Qualification table has one more row for each droplet's Corten.
  for (const droplet of ["r17-d1", "r17-d2"]) assert.equal(text.split("\n").filter((l) => l.startsWith(`| corten | ${droplet} |`) && !l.includes("admitted")).length, 4 * 4, droplet);
  assert.equal(text.split("\n").filter((l) => l.startsWith("| nextjs |") && !l.includes("admitted")).length, 4 * 4);
  // axum-maud is outside the production group: listed as omitted, never a row or an anchor.
  assert.match(text, /^Omitted adapters: .*axum-maud/m);
  assert.doesNotMatch(text, /^\| axum-maud|anchor/m);
  // Corten is 1.00 of itself; leptos (group index 6) serves about 1224 to Corten's 1002.
  assert.match(text, /^\| corten \| r17-d2 \|.* \| 1\.00 \| 1\.00 \|$/m);
  assert.match(text, /^\| leptos \| r17-d2 \|.* \| 1\.22 \| 0\.82 \|$/m);
  assert.match(text, /^## Between droplets$/m);
  assert.match(text, /^\| r17-d2 \| Synthetic CPU d2 \| 0-7 \| corten, aspnet, express, leptos \|$/m);
  assert.match(text, /^Flagged: none\. Corten's numbers on no two droplets differ by more than the noise in any of the 24 stages\.$/m);
  const part2 = report(part(2, 3));
  assert.match(part2, /^# Marketplace v2 r17 part d2 of 3$/m);
  assert.match(part2, /This part qualifies its share of the group's candidates \(corten, aspnet, topcoat\)/);
  assert.doesNotMatch(part2, /Droplet|Between droplets/);
  assert.doesNotMatch(report(full()), /Droplet|Between droplets|ratio to Corten|This part/);
});

test("droplets are flagged where Corten's own numbers differ beyond the noise", () => {
  const faster = merged(2, { cortenScale: 1.2 });
  const check = betweenDroplets(faster);
  // Corten is 20% faster on d2: its req/s and its CPU per request differ in every stage.
  assert.equal(check.flagged.length, 24);
  assert.ok(check.flagged.every((r) => r.differ.length === 1 && r.differ[0].join() === "1,2"));
  const text = report(faster);
  assert.match(text, /^Flagged: 24 of 24 stages \(d1 and d2 differ\)\.$/m);
  assert.match(text, /^\| fixture-rotating-page \| sat64 \| req\/s \| 1002\.00 \[1001\.00-1003\.00\] \| 1202\.00 \[1201\.00-1204\.00\] \| d1 and d2 differ \|$/m);
  // Each candidate's ratio uses its own droplet's Corten, so d2's are lower against the faster Corten.
  assert.match(text, /^\| leptos \| r17-d2 \|.* \| 1\.02 \| /m);
  const even = betweenDroplets(merged(2));
  assert.equal(even.flagged.length, 0);
  // With three droplets each pair that differs is named.
  const three = validateSummary(mergeParts("r17", [part(1, 3), part(2, 3), part(3, 3, { cortenScale: 1.5 })]));
  assert.match(report(three), /^Flagged: 24 of 24 stages \(d1 and d3 differ; d2 and d3 differ\)\.$/m);
});

test("split parts retain their historical matrix and cannot merge across the rotation boundary", () => {
  const old = [part(1, 2, { schema: v5Schema }), part(2, 2, { schema: v5Schema })];
  const summary = validateSummary(mergeParts("r17", old));
  assert.equal(betweenDroplets(summary).stages.length, 8 * 3 * 2);
  assert.match(report(summary), /^\| api-de-DE-page \| sat256 \| req\/s \|/m);
  assert.throws(() => mergeParts("r17", [old[0], part(2, 2)]), /schema differs/);
  assert.throws(() => mergeParts("r17", [part(1, 2), old[1]]), /schema differs/);
});

test("a split round compares only with one split the same way, droplet by droplet", () => {
  const now = merged(2, { round: "r18" }), then = merged(2);
  const same = compare(now, then, { unchangedApps: ["nextjs", "leptos"] });
  assert.equal(same.compatible, true, same.warnings.join("\n"));
  assert.equal(same.rows.find((r) => r.app === "corten").metrics.rps.percentChange, 0);
  // Corten's rows are d1's and each reference's are its own droplet's: said once, and on each row.
  assert.equal(same.warnings.filter((w) => /^Split across 2 droplets: Corten's rows are d1's, .*cohort context mixes droplets/.test(w)).length, 1);
  for (const rows of [same.rows, same.cold]) assert.deepEqual([...new Set(rows.map((r) => `${r.app}@d${r.droplet}`))], ["corten@d1", "nextjs@d1", "leptos@d2"]);
  // With every unchanged reference on d1 beside Corten, or none, the cohort mixes no droplets:
  // the warning still says Corten's rows are d1's, and no more.
  for (const unchangedApps of [["nextjs"], []]) {
    const d1 = compare(now, then, { unchangedApps });
    assert.equal(d1.compatible, true, d1.warnings.join("\n"));
    assert.deepEqual(d1.warnings.filter((w) => w.startsWith("Split")), ["Split across 2 droplets: Corten's rows are d1's, and each reference adapter's rows are from its own droplet (each row's droplet)."], unchangedApps.join());
  }
  const whole = compare(full("r18"), full(), { unchangedApps: ["nextjs"] });
  assert.equal(whole.compatible, true, whole.warnings.join("\n"));
  assert.ok(whole.rows.every((r) => !("droplet" in r)) && whole.cold.every((r) => !("droplet" in r)) && !whole.warnings.some((w) => w.startsWith("Split")));
  for (const [current, baseline] of [[now, full()], [full("r18"), then], [merged(3, { round: "r18" }), then]]) {
    const result = compare(current, baseline);
    assert.equal(result.compatible, false); assert.ok(result.warnings.some((w) => w.startsWith("Incompatible droplet split")), result.warnings.join("\n"));
  }
  const otherCpu = structuredClone(now); otherCpu.split.parts[1].host.cpu = "Other CPU";
  assert.equal(compare(otherCpu, then).compatible, false);
  // A candidate admitted in the baseline and excluded now changes the admitted set: no deltas.
  const lost = merged(2, { round: "r18", excluded: ["aspnet"] });
  const loss = compare(lost, then);
  assert.equal(loss.compatible, false); assert.equal(loss.qualificationLosses[0].app, "aspnet");
  // Qualification is the feature contract, not a machine's numbers: a loss is named even against
  // a single-host baseline, which the split's shape keeps from any delta.
  const across = compare(lost, full());
  assert.equal(across.compatible, false); assert.deepEqual(across.qualificationLosses.map((l) => l.app), ["aspnet"]);
  assert.ok(across.warnings.some((w) => w.startsWith("Incompatible droplet split")), across.warnings.join("\n"));
  // Droplets on mixed CPU models compare only with a baseline mixed the same way, droplet by droplet.
  const mixed = (s, d1, d2) => { const v = structuredClone(s); v.split.parts[0].host.cpu = v.host.cpu = d1; v.split.parts[1].host.cpu = d2; return validateSummary(v); };
  const x8168 = "Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz", x8280 = "Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz";
  assert.equal(compare(mixed(now, x8168, x8280), mixed(then, x8168, x8280)).compatible, true);
  const swapped = compare(mixed(now, x8280, x8168), mixed(then, x8168, x8280));
  assert.equal(swapped.compatible, false); assert.ok(swapped.warnings.some((w) => w.startsWith("Incompatible")), swapped.warnings.join("\n"));
  const piece = compare(part(1, 2, { round: "r18" }), then);
  assert.equal(piece.compatible, false); assert.match(piece.warnings.join("\n"), /current is one droplet's part of a split round, not a round/);
});

// A fake DigitalOcean account and droplets for the split launcher: each droplet k answers SSH at
// 192.0.2.k, runs its unit until finish(k), and serves the archive a part's job would pack.
