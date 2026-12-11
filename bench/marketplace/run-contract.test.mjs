import assert from "node:assert/strict";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { browserRowsSchema, rawPassName, timedProfilesFor, v3Schema, v4Schema, v5Schema } from "./run-contract.mjs";
import { loadCommand, readLoadWithCoding } from "./raw-contract.mjs";
import * as marketplaceContract from "./run-contract.mjs";
import { afterPhase, appStop, cpuSettings, imageProvenance, inventory, parseArgs, passPlan, phaseEnd, profileStop, readLoadSummary, readOutcome, resultSchema, roundIdentity, stageAggregate, statsPhaseErrors, timedProfiles, upstreamErrors } from "./run-contract.mjs";
test("only HTTP-source app containers receive the outbound socket settings", () => {
  const setup = { name: "mkt-app", network: "mkt-net", cpus: cpuSettings({}),
    fixtureDir: "/round/fixtures", apiBase: "http://mkt-upstream:8080", image: "image-id", group: null };
  for (const group of [null, "localized-marketplace"]) {
    const fixture = marketplaceContract.appArgs({ ...setup, source: "fixture", group });
    const api = marketplaceContract.appArgs({ ...setup, source: "api", group });
    assert.ok(!fixture.includes("--sysctl"));
    assert.equal(api.at(-1), setup.image);
    const at = api.indexOf("--sysctl");
    assert.deepEqual(api.slice(at, at + 4), ["--sysctl", "net.ipv4.ip_local_port_range=1024 65535", "--sysctl", "net.ipv4.tcp_tw_reuse=1"]);
    api.splice(at, 4);
    assert.deepEqual(api, fixture.map(arg => arg === "MARKETPLACE_SOURCE=fixture" ? "MARKETPLACE_SOURCE=api" : arg));
  }
});

test("versioned round namespace and safe defaults", () => {
  assert.match(inventory.nextjs.label, /Pages Router/);
  assert.doesNotMatch(inventory.phoenix.label, /LiveView/);
  assert.doesNotMatch(inventory.laravel.label, /Livewire/);
  assert.deepEqual(parseArgs(["w1"], { corten: {} }).apps, ["corten"]);
  assert.equal(parseArgs(["w1"], {}).passes, 3);
  assert.equal(parseArgs(["r17"], inventory).apps.length, 20);
  assert.equal(parseArgs(["r18", "--build"], inventory).round, "r18");
  assert.throws(() => parseArgs(["r17"], { corten: {} }));
  assert.deepEqual(roundIdentity("r999"), { kind: "official", number: 999 });
  for (const round of [undefined, "r1", "r16", "r0", "r017", "r17x", "r17.0", "r17\n", "r17 ", "r-17", "r9007199254740992", "w9007199254740992", "c1", "m1", "w0", "w01"]) assert.throws(() => parseArgs([round], {}));
  for (const flags of [["--apps", "corten"], ["--passes", "1"], ["--passes", "5"], ["--check-only"]]) assert.throws(() => parseArgs(["r17", ...flags], inventory));
  assert.equal(parseArgs(["w1", "--apps", "corten", "--passes", "1", "--check-only"], inventory).checkOnly, true);
  assert.throws(() => parseArgs(["w1", "--apps", "absent"], { corten: {} }));
});

test("rotate locales in four current profiles; never reinterpret the eight historical profiles", () => {
  assert.equal(resultSchema, "marketplace-results/v6");
  assert.equal(timedProfilesFor(resultSchema), timedProfiles);
  assert.equal(timedProfiles.length, 4);
  assert.equal(new Set(timedProfiles.map((p) => p.key)).size, 4);
  assert.throws(() => timedProfilesFor("unknown"));
  for (const source of ["fixture", "api"]) {
    for (const schema of [v3Schema, v4Schema, v5Schema]) {
      assert.equal(timedProfilesFor(schema).length, 8);
      assert.deepEqual(timedProfilesFor(schema).filter((p) => p.source === source && p.target === "page").map((p) => p.locale), ["en-US", "fr-FR", "de-DE"]);
    }
    assert.deepEqual(timedProfiles.filter((p) => p.source === source && p.target === "page"), [{ key: `${source}-rotating-page`, source, locale: "rotating", target: "page" }]);
    assert.deepEqual(timedProfiles.filter((p) => p.source === source && p.target === "json"), [{ key: `${source}-neutral-json`, source, locale: null, target: "json" }]);
  }
});
test("browser rows are a valueless whole-group opt-in; v6 identity paths and argv stay exact", () => {
  const args = ["r17", "--group", "localized-marketplace"];
  const ordinary = parseArgs(args, inventory), marked = parseArgs([...args, "--browser-rows"], inventory);
  assert.equal(Object.hasOwn(ordinary, "browserRows"), false);
  assert.deepEqual(marked, { ...ordinary, browserRows: true });
  for (const flags of [["--part", "1/2", "--browser-rows"], ["--browser-rows", "false"], ["--browser-rows=false"],
    ["--browser-rows", "--browser-rows"], ["--rate", "--browser-rows", "150"]]) assert.throws(() => parseArgs([...args, ...flags], inventory));
  for (const flags of [["--browser-rows"], ["--group", "production", "--browser-rows"], ["--group", "localized-marketplace", "--check-only", "--browser-rows"]])
    assert.throws(() => parseArgs(["w1", ...flags], inventory), /whole localized-marketplace/);
  const profiles = timedProfilesFor(browserRowsSchema);
  assert.deepEqual(profiles.map((p) => p.key), ["fixture-rotating-page", "fixture-neutral-json", "api-rotating-page", "api-neutral-json",
    "fixture-rotating-page-browser", "fixture-neutral-json-browser", "api-rotating-page-browser", "api-neutral-json-browser"]);
  assert.equal(rawPassName(resultSchema, profiles[0], 1), "p1-rotating-page");
  assert.equal(rawPassName(browserRowsSchema, profiles[0], 1), "p1-rotating-page-identity");
  assert.equal(rawPassName(browserRowsSchema, profiles[7], 3), "p3-neutral-json-browser");
  assert.deepEqual(loadCommand(profiles[0]), ["run", "--quiet", "--summary-export", "/tmp/marketplace-summary.json", "/bench/marketplace/load.js"]);
  assert.equal(loadCommand(profiles[7]).at(-1), "/bench/marketplace/load-browser.js");
});

test("browser counters partition HTTP 200s, never failures; unknown names do not echo", () => {
  const s = k6({ http_req_failed: { passes: 5, fails: 95, value: 0.05 }, checks: { passes: 195, fails: 5, value: 0.975 },
    marketplace_coding_zstd: { type: "counter", values: { count: 90, rate: 9 } },
    marketplace_coding_identity: { count: 3, rate: 0.3 }, marketplace_coding_unsupported: { count: 2, rate: 0.2 } }, { status: [95, 5] });
  const read = (raw) => readLoadWithCoding(raw, true);
  assert.deepEqual(read(s), { traffic: readLoadSummary(s),
    coding: { codingCounts: { identity: 3, gzip: 0, deflate: 0, br: 0, zstd: 90, unsupported: 2 }, unobserved200s: 0 } });
  assert.throws(() => readLoadWithCoding(s, false), /unexpected response coding metric/);
  for (const [count, error] of [[91, /exceed HTTP 200s/], [89, /do not cover checked HTTP 200s/], [-1, /invalid response coding count/],
    [1.5, /invalid response coding count/], [Number.MAX_SAFE_INTEGER, /invalid response coding total/]]) {
    const bad = structuredClone(s);
    bad.metrics.marketplace_coding_zstd.values.count = count;
    assert.throws(() => read(bad), error);
  }
  for (const metric of [{ count: 90 }, { count: 90, rate: -1 }, { values: null, count: 90, rate: 9 }]) {
    const bad = structuredClone(s);
    bad.metrics.marketplace_coding_zstd = metric;
    assert.throws(() => read(bad), /invalid response coding counter/);
  }
  assert.throws(() => read({ ...s, metrics: { ...s.metrics, marketplace_coding_zstd: { type: "gauge", values: { count: 90, rate: 9 } } } }), /wrong response coding metric type/);
  const canary = "PrivateEncodingCanary";
  s.metrics[`marketplace_coding_${canary}`] = { count: 0, rate: 0 };
  assert.throws(() => read(s), { message: "unexpected response coding metric" });
});

test("only unchecked successful requests within the VU-bounded unfinished work can lack a coding", () => {
  const raw = k6({
    iterations: { count: 98, rate: 9.8 },
    http_req_failed: { value: 0.01 },
    checks: { passes: 197, fails: 1 },
    marketplace_coding_br: { count: 98, rate: 9.8 },
  }, { status: [98, 1], kind: [99, 0] });
  const read = (summary) => readLoadWithCoding(summary, true);
  const { traffic, coding } = read(raw);
  assert.equal(traffic.failed, 1);
  assert.deepEqual(coding, { codingCounts: { identity: 0, gzip: 0, deflate: 0, br: 98, zstd: 0, unsupported: 0 }, unobserved200s: 1 });
  // The last 200 can have emitted its coding just before the cutoff prevented its check.
  raw.metrics.marketplace_coding_br = { count: 99, rate: 9.9 };
  assert.equal(read(raw).coding.unobserved200s, 0);
  // Two unfinished requests are not a blanket allowance: one was already checked as a failure.
  raw.metrics.marketplace_coding_br = { count: 97, rate: 9.7 };
  assert.throws(() => read(raw), /do not cover checked HTTP 200s/);
  delete raw.metrics.marketplace_coding_br;
  assert.throws(() => read(raw), /do not cover checked HTTP 200s/);
  raw.metrics.marketplace_coding_br = { count: 98, rate: 9.8 };
  const named = raw.root_group.checks;
  named["marketplace status 200"].passes++;
  raw.metrics.checks = { passes: 198, fails: 1, value: 198 / 199 };
  assert.throws(() => read(raw), /do not cover checked HTTP 200s/, "a checked but unfinished 200 also needs coding");
  raw.metrics.vus_max = { value: 1, min: 1, max: 1 };
  assert.throws(() => read(raw), /unfinished iterations exceed VUs/);
  raw.metrics.vus_max = { value: 10, min: 10, max: 10 };
  named["marketplace status 200"].passes++;
  assert.throws(() => read(raw), /check coverage disagrees/, "v7 cannot bypass the ordinary checker");
  const stopped = k6({ http_req_failed: { value: 1 }, checks: { passes: 100, fails: 100 } }, { status: [0, 100] });
  assert.deepEqual(read(stopped).coding, { codingCounts: { identity: 0, gzip: 0, deflate: 0, br: 0, zstd: 0, unsupported: 0 }, unobserved200s: 0 });
  assert.throws(() => readOutcome(stopped), /no request succeeded/, "all-failed load is still evidence only for a stop");
});
test("v2 CPU placement ignores catalog environment and rejects overlapping roles", () => {
  assert.equal(cpuSettings({ CATALOG_APP_CPUS: "0" }).app.cpuset, null);
  assert.equal(cpuSettings({ MARKETPLACE_APP_CPUS: "0" }).app.cpuset, "0");
  assert.throws(() => cpuSettings({ MARKETPLACE_APP_CPUS: "0", MARKETPLACE_LOAD_CPUS: "0-3" }));
});

test("load rejects dirty-built or unproven images even at the same HEAD", () => {
  const commit = "a".repeat(40), labels = { "run.corten.marketplace.commit": commit, "run.corten.marketplace.dirty": "false" };
  assert.deepEqual(imageProvenance(labels, commit, false), { builtCommit: commit, builtDirty: false });
  for (const dirty of ["true", undefined]) assert.throws(() => imageProvenance({ ...labels, "run.corten.marketplace.dirty": dirty }, commit, false));
  assert.throws(() => imageProvenance(labels, "b".repeat(40), false));
  assert.equal(imageProvenance({}, commit, true).builtDirty, true);
});
test("legacy selection cannot silently reduce the twenty-app default", () => {
  const child = spawnSync(process.execPath, ["--input-type=module", "-e", `import { inventory, parseArgs } from ${JSON.stringify(new URL("./run-contract.mjs", import.meta.url).href)}; console.log(parseArgs(['w1'], inventory).apps.length);`], { env: { ...process.env, BENCH_APPS: "corten", BENCH_TIER: "matched" }, encoding: "utf8" });
  assert.equal(child.status, 0, child.stderr);
  assert.equal(child.stdout.trim(), "20");
});

function k6(metrics = {}, { status = [100, 0], kind = [100, 0] } = {}) {
  const check = ([passes, fails]) => ({ passes, fails });
  const latency = { avg: 1, "p(50)": 1, "p(95)": 2, "p(99)": 3, max: 4 };
  const native = { http_reqs: { count: 100, rate: 10 }, iterations: { count: 100, rate: 10 }, vus_max: { value: 10, min: 10, max: 10 },
    http_req_duration: latency, iteration_duration: latency, http_req_failed: { passes: 0, fails: 100, value: 0 }, checks: { passes: 200, fails: 0, value: 1 }, ...metrics };
  if (metrics.http_req_failed) {
    const failed = Math.round(metrics.http_req_failed.value * 100);
    native.http_req_failed = { passes: failed, fails: 100 - failed, ...metrics.http_req_failed };
  }
  if (metrics.checks) native.checks = { value: metrics.checks.passes / (metrics.checks.passes + metrics.checks.fails), ...metrics.checks };
  return { metrics: native,
    root_group: { checks: { "marketplace status 200": check(status), "marketplace content type": check(kind) } } };
}
test("what an app fails to serve is its outcome; a summary that is not a measurement still fails (#1128)", () => {
  assert.deepEqual(readOutcome(k6()), { requests: 100, rps: 10, p50: 1, p95: 2, p99: 3, failed: 0, failedRate: 0, dropped: 0, checksFailed: 0, appOutcome: false });
  const modern = { ...k6(), metrics: Object.fromEntries(Object.entries(k6().metrics).map(([key, values]) => [key, { values }])) };
  assert.equal(readOutcome(modern).requests, 100);
  const timedOut = readOutcome(k6({ http_req_failed: { value: 0.25 }, checks: { passes: 175, fails: 25 } }, { status: [75, 25] }));
  assert.equal(timedOut.failed, 25); assert.equal(timedOut.checksFailed, 25); assert.equal(timedOut.appOutcome, true);
  // a request cut off at the phase's end may have its failure and not its check
  assert.equal(readOutcome(k6({ http_req_failed: { value: 0.25 }, iterations: { count: 99, rate: 9.9 }, checks: { passes: 174, fails: 24 } }, { status: [75, 24], kind: [99, 0] })).checksFailed, 24);
  const behind = readOutcome(k6({ dropped_iterations: { count: 40 } }));
  assert.equal(behind.dropped, 40); assert.equal(behind.appOutcome, true);
  for (const s of [null, {}, k6({ http_reqs: { count: 0, rate: 0 } }), k6({ http_req_duration: { avg: 1, "p(50)": 1, "p(95)": 2, "p(99)": null, max: 4 } }),
    k6({ http_req_failed: {} }), k6({ checks: undefined }), k6({ http_req_failed: { value: 1 }, checks: { passes: 100, fails: 100 } }, { status: [0, 100] }), k6({ dropped_iterations: { count: -1 } }),
    // a 200 of the wrong kind is a parity failure; the status check must agree with the failures
    k6({ checks: { passes: 190, fails: 10 } }, { kind: [90, 10] }), k6({}, { status: [99, 1] }), k6({ http_req_failed: { value: 0.1 } }, { status: [100, 0] }), { ...k6(), root_group: undefined }]) assert.throws(() => readOutcome(s));
});
test("the load script has no thresholds, so a phase an app cannot serve does not stop the later ones (#1128)", () => {
  const script = readFileSync(new URL("./load.js", import.meta.url), "utf8");
  assert.doesNotMatch(script, /^\s*thresholds\s*:/m);
  assert.match(script, /http\.setResponseCallback\(http\.expectedStatuses\(200\)\)/);
});
test("complete stopped traffic parses without successful requests, but never without the full k6 schema", () => {
  const raw = k6({ http_req_failed: { value: 1 }, checks: { passes: 100, fails: 100 } }, { status: [0, 100] });
  assert.equal(readLoadSummary(raw).failed, 100);
  assert.throws(() => readOutcome(raw), /no request succeeded/);
  for (const edit of [
    (v) => { delete v.metrics.http_req_duration; },
    (v) => { delete v.metrics.http_req_failed; },
    (v) => { delete v.metrics.checks; },
    (v) => { delete v.root_group; },
    (v) => { delete v.root_group.checks["marketplace status 200"]; },
    (v) => { delete v.root_group.checks["marketplace content type"]; },
    (v) => { v.root_group.checks["marketplace content type"].fails = 1; },
  ]) { const v = structuredClone(raw); edit(v); assert.throws(() => readLoadSummary(v)); }
});

test("native k6 accounting reconciles every named check, aggregate, rate sample and unfinished iteration", () => {
  for (const [label, edit] of [
    ["sparse checks", (v) => { v.metrics.checks = { passes: 1, fails: 0, value: 1 }; for (const c of Object.values(v.root_group.checks)) c.passes = 0; v.root_group.checks["marketplace status 200"].passes = 1; }],
    ["aggregate failures", (v) => { v.metrics.checks = { passes: 0, fails: 200, value: 0 }; }],
    ["aggregate passes", (v) => { v.metrics.checks.passes--; }],
    ["aggregate rate", (v) => { v.metrics.checks.value = 0.5; }],
    ["failure sample count", (v) => { v.metrics.http_req_failed.fails--; }],
    ["failure sample rate", (v) => { v.metrics.http_req_failed.value = 0.5; }],
    ["extra iterations", (v) => { v.metrics.iterations.count++; }],
    ["unchecked completed iteration", (v) => { v.root_group.checks["marketplace content type"].passes--; v.metrics.checks.passes--; }],
    ["cutoff exceeds VUs", (v) => { v.metrics.iterations.count = 1; }],
    ["missing iterations", (v) => { delete v.metrics.iterations; }],
    ["missing VU bound", (v) => { delete v.metrics.vus_max; }],
    ["extra check", (v) => { v.root_group.checks.other = { passes: 1, fails: 0 }; }],
  ]) { const v = k6(); edit(v); assert.throws(() => readLoadSummary(v), undefined, label); }
  // One interrupted failed request lacks both checks; another can be cut off
  // between the status and content checks. No percentage-of-traffic allowance.
  const cutoff = k6({ iterations: { count: 99, rate: 9.9 }, checks: { passes: 199, fails: 0 } }, { kind: [99, 0] });
  assert.equal(readLoadSummary(cutoff).requests, 100);
  cutoff.metrics.http_req_failed = { passes: 1, fails: 99, value: 0.01 };
  assert.throws(() => readLoadSummary(cutoff), /status check/);
});

test("all native latency exports obey ordering and statistical bounds, not just reported percentiles", () => {
  for (const name of ["http_req_duration", "iteration_duration", "http_req_waiting", "http_req_duration{expected_response:true}"]) {
    for (const edit of [
      (v) => { v.max = 0; v.avg = 10000; },
      (v) => { v["p(50)"] = 3; v["p(95)"] = 2; },
      (v) => { v["p(95)"] = 4; v["p(99)"] = 3; },
      (v) => { v["p(99)"] = 5; },
      (v) => { v.avg = 5; },
      (v) => { v.avg = 0; },
    ]) {
      const v = k6(); v.metrics[name] = { ...v.metrics.http_req_duration }; edit(v.metrics[name]);
      assert.throws(() => readLoadSummary(v), /statistical bounds|mean cannot contain/, name);
    }
  }
  const zero = k6(); for (const name of ["http_req_duration", "iteration_duration"]) for (const key of Object.keys(zero.metrics[name])) zero.metrics[name][key] = 0;
  assert.equal(readLoadSummary(zero).p99, 0);
});

test("nonnegative k6 linear quantiles constrain the mean for every latency export", () => {
  for (const name of ["http_req_duration", "iteration_duration", "http_req_waiting", "http_req_duration{expected_response:true}"]) {
    for (const trend of [
      { avg: 1, "p(50)": 100, "p(95)": 100, "p(99)": 100, max: 100 },
      { avg: 50, "p(50)": 1, "p(95)": 1, "p(99)": 1, max: 100 },
    ]) {
      const v = k6(); v.metrics[name] = trend;
      assert.throws(() => readLoadSummary(v), /mean\/quantile feasibility/, name);
    }
  }
  // Construct real nonnegative sample histories, including small-sample linear
  // interpolation and skewed tails, rather than prescribing arbitrary stats.
  for (const samples of [[100], [0, 100], [0, 0, 100], [0, 100, 100], Array(2249).fill(0).concat(100)]) {
    const q = (p) => { const i = (samples.length - 1) * p, f = Math.floor(i); return samples[f] + (samples[Math.ceil(i)] - samples[f]) * (i - f); };
    const v = k6(); v.metrics.http_reqs.count = samples.length; v.metrics.iterations.count = samples.length;
    v.metrics.http_req_failed.fails = samples.length; v.metrics.checks.passes = samples.length * 2;
    for (const c of Object.values(v.root_group.checks)) c.passes = samples.length;
    const trend = { avg: samples.reduce((a, b) => a + b, 0) / samples.length, "p(50)": q(0.5), "p(95)": q(0.95), "p(99)": q(0.99), max: samples.at(-1) };
    v.metrics.http_req_duration = trend; v.metrics.iteration_duration = trend;
    assert.equal(readLoadSummary(v).requests, samples.length);
  }
  const boundary = k6();
  boundary.metrics.http_req_duration = { avg: 50, "p(50)": 100, "p(95)": 100, "p(99)": 100, max: 100 };
  assert.throws(() => readLoadSummary(boundary), /mean\/quantile feasibility/);
});
test("an upstream error answer during a phase is counted, so the run fails on it", () => {
  const counts = (answers) => ({ status: 200, answers, requests: { item_1: Object.values(answers).reduce((sum, n) => sum + n, 0) } });
  assert.equal(upstreamErrors(counts({ 200: 10 }), counts({ 200: 50 })), 0);
  assert.equal(upstreamErrors(counts({ 200: 10, 503: 1 }), counts({ 200: 50, 503: 3, 404: 1 })), 3);
  for (const [a, b] of [[counts({ 200: 10 }), counts({ 200: 9 })], [{}, counts({})], [counts({ 200: -1 }), counts({ 200: 1 })]]) assert.throws(() => upstreamErrors(a, b));
});
test("an app container that exits or is OOM-killed during a load phase is a recorded stop, with why (#1128)", () => {
  assert.equal(appStop({ Running: true, OOMKilled: false, ExitCode: 0 }, 1, "sat64"), null);
  assert.deepEqual(appStop({ Running: false, OOMKilled: true, ExitCode: 137 }, 2, "sat256"), { pass: 2, phase: "sat256", exitCode: 137, oomKilled: true });
  assert.deepEqual(appStop({ Running: false, OOMKilled: false, ExitCode: 1 }, 1, "warmup"), { pass: 1, phase: "warmup", exitCode: 1, oomKilled: false });
  // a process killed at the limit while the container keeps running is a stop too
  assert.deepEqual(appStop({ Running: true, OOMKilled: true, ExitCode: 0 }, 3, "fixed"), { pass: 3, phase: "fixed", exitCode: null, oomKilled: true });
  for (const [state, pass, phase] of [[undefined, 1, "fixed"], [{ Running: "false", OOMKilled: false, ExitCode: 1 }, 1, "fixed"], [{ Running: false, OOMKilled: false }, 1, "fixed"],
    [{ Running: false, OOMKilled: false, ExitCode: 1 }, 1, "cold"], [{ Running: false, OOMKilled: false, ExitCode: 1 }, 0, "fixed"]]) assert.throws(() => appStop(state, pass, phase));
});
test("a stop ends its profile: each stage that lost a pass to it carries the stop, the others do not (#1128)", () => {
  const m = { requests: 10, rps: 10, p50: 1, p95: 1, p99: 1, cpuUsec: 1e6, perCpuSecond: 10, memAvgMiB: 1, memMaxMiB: 1, cpuAvgPct: 100, cpuMaxPct: 100, failedRate: 0, dropped: 0, appOutcome: false };
  const full = (pass) => ({ pass, phases: { fixed: m, sat64: m, sat256: m } });
  const stopped = (pass, phase, ran) => ({ pass, phases: Object.fromEntries(ran.map((p) => [p, m])), stopped: { pass, phase, exitCode: 137, oomKilled: true } });
  const view = (runs) => Object.fromEntries(["fixed", "sat64", "sat256"].map((p) => { const a = stageAggregate(runs, p, 3); return [p, [a.passes, a.stopped?.phase ?? null]]; }));
  assert.deepEqual(view([full(1), full(2), full(3)]), { fixed: [3, null], sat64: [3, null], sat256: [3, null] });
  assert.deepEqual(view([full(1), full(2), stopped(3, "sat256", ["fixed", "sat64"])]), { fixed: [3, null], sat64: [3, null], sat256: [2, "sat256"] });
  assert.deepEqual(view([full(1), stopped(2, "sat64", ["fixed"])]), { fixed: [2, "sat64"], sat64: [1, "sat64"], sat256: [1, "sat64"] });
  assert.deepEqual(view([stopped(1, "warmup", [])]), { fixed: [0, "warmup"], sat64: [0, "warmup"], sat256: [0, "warmup"] });
  assert.equal(stageAggregate([stopped(1, "warmup", [])], "fixed", 3).rps, null, "a stage with no measured pass has no number");
  assert.equal(profileStop([full(1)]), null);
  assert.deepEqual(profileStop([full(1), stopped(2, "fixed", [])]), { pass: 2, phase: "fixed", exitCode: 137, oomKilled: true });
});
test("a phase ends in the app's stop only when nothing else the phase depends on changed or failed (#1128)", () => {
  const phaseStart = "2026-01-01T00:00:01.000Z", finished = "2026-01-01T00:00:10.000Z", after = "2026-01-01T00:00:12.000Z", before = "2026-01-01T00:00:05.000Z";
  const exited = { Running: false, OOMKilled: true, ExitCode: 137, Error: "", FinishedAt: finished };
  const alive = (name, startedAt = "2026-01-01T00:00:00Z") => ({ name, startedAt, state: { Running: true, StartedAt: startedAt } });
  const sidecars = [alive("cpu"), alive("upstream")];
  const error = (step, message, at = after) => ({ step, error: new Error(message), at });
  const seen = (more = {}) => ({ pass: 2, phase: "sat64", phaseStart, app: exited, sidecars, events: [{ action: "oom" }, { action: "die" }], errors: [], summary: null, ...more });
  const stop = { pass: 2, phase: "sat64", exitCode: 137, oomKilled: true };
  // the app running normally: no stop, and any error still fails the round
  assert.equal(phaseEnd({ pass: 1, phase: "fixed", app: { Running: true, OOMKilled: false } }), null);
  assert.throws(() => phaseEnd({ pass: 1, phase: "fixed", app: { Running: true, OOMKilled: false }, errors: [error("k6", "k6 timeout")] }), /k6 timeout/);
  assert.throws(() => phaseEnd({ pass: 1, phase: "fixed", app: null, errors: [error("inspect", "no such container")] }), /no such container/);
  // the container stopped and the sidecars are the same running containers: the app's outcome
  assert.deepEqual(phaseEnd(seen()), stop);
  // a process OOM-killed in a container that kept running, with Docker's oom event in the phase
  const runningOom = { Running: true, OOMKilled: true, ExitCode: 0, Error: "" };
  assert.deepEqual(phaseEnd(seen({ app: runningOom })), { ...stop, exitCode: null });
  const content = (fails) => ({ root_group: { checks: { "marketplace status 200": { passes: 90, fails: 10 }, "marketplace content type": { passes: 90, fails } } } });
  assert.deepEqual(phaseEnd(seen({ summary: content(0) })), stop);
  for (const [change, message] of [
    // restarted: running again, with a StartedAt other than the one recorded at creation
    [{ sidecars: [{ name: "cpu", startedAt: "2026-01-01T00:00:00Z", state: { Running: true, StartedAt: "2026-01-01T00:00:09Z" } }, alive("upstream")] }, /cpu stopped or restarted/],
    [{ sidecars: [alive("cpu"), { name: "upstream", startedAt: "2026-01-01T00:00:00Z", state: { Running: false, StartedAt: "2026-01-01T00:00:00Z" } }] }, /upstream stopped or restarted/],
    [{ sidecars: [{ name: "cpu", startedAt: "2026-01-01T00:00:00Z", state: null }] }, /cpu stopped or restarted/],
    [{ sidecars: [{ ...alive("cpu"), state: { ...alive("cpu").state, OOMKilled: true } }] }, /cpu unhealthy/],
    [{ sidecars: [{ ...alive("upstream"), state: { ...alive("upstream").state, Error: "daemon error" } }] }, /upstream unhealthy/],
    [{ sidecars: [{ ...alive("cpu"), state: { ...alive("cpu").state, Restarting: true } }] }, /cpu unhealthy/],
    [{ sidecars: [{ ...alive("cpu"), state: { ...alive("cpu").state, ExitCode: 137 } }] }, /cpu unhealthy/],
    [{ events: [{ action: "kill" }, { action: "die" }] }, /Docker kill on the app container/],
    [{ app: { ...exited, Error: "daemon shutdown" } }, /Docker reported an error/],
    // stopped before the phase began (after the cold start's first 200, or between phases): not
    // under this phase's load, and an outside kill then would not be in the phase's events
    [{ phaseStart: "2026-01-01T00:00:11.000Z" }, /before sat64 began/],
    [{ phaseStart: undefined }, /needs its phase's start/],
    // OOM-killed while the container kept running, with no oom event since the phase began
    [{ app: runningOom, events: [] }, /no oom event/],
    // errors the stop does not explain still fail the round
    [{ errors: [error("k6", "docker start -a: timeout after 40000 ms")] }, /timeout/],
    [{ errors: [error("k6", "docker create: exit 125")] }, /exit 125/],
    [{ errors: [error("summary", "no such file")] }, /no such file/],
    [{ errors: [error("stats", "stats sampler exceeded its deadline")] }, /deadline/],
    [{ errors: [error("stats", "docker stats client pipes did not close within the stop grace")] }, /pipes did not close/],
    // Time is not proof that the app's exit caused a client or sample failure.
    [{ errors: [error("stats", "invalid docker memory value --")] }, /^Error: docker stats sample failed$/],
    [{ errors: [error("stats", "docker stats stopped early: 1")] }, /^Error: docker stats sample failed$/],
    // a stats error from before the app finished, such as a sample that did not parse
    [{ errors: [error("stats", "Unexpected token } in JSON", before)] }, /^Error: docker stats sample failed$/],
    // the sampler failing to stop or save, which carries no per-error time
    [{ errors: [error("sampler", "EACCES: permission denied")] }, /^Error: docker stats sampler infrastructure failed$/],
    // the CPU counter read before k6 started, even when it failed after the app finished: the
    // app stopped before any load, which is not an outcome under the phase
    [{ errors: [error("cpu", "missing CPU counter")] }, /missing CPU counter/],
    // a container still running after an OOM kill explains no stats error
    [{ app: runningOom, errors: [error("stats", "bad sample")] }, /^Error: docker stats sample failed$/],
    // a 200 of the wrong content type before the crash is a parity failure
    [{ summary: content(3) }, /wrong content type/],
  ]) assert.throws(() => phaseEnd(seen(change)), message);
});
test("capture records only fixed sampler diagnostics", () => {
  const raw = new Error("CAPTURESTATSCANARY");
  assert.equal(statsPhaseErrors(raw)[0].error.message, "docker stats sampler infrastructure failed");
  const at = "2026-01-01T00:00:00.000Z";
  const faults = statsPhaseErrors({ errors: [
    { kind: "stats", message: raw.message, at },
    { kind: "client-stderr", message: raw.message, at },
  ] });
  assert.deepEqual(faults.map(({ step, error, at: time }) => [step, error.message, time]), [
    ["stats", "docker stats sample failed", at],
    ["sampler", "docker stats client wrote to stderr", at],
  ]);
});
test("after a phase run.mjs skips the CPU read when the app stopped and reads the sidecars only then (#1128)", async () => {
  const phase = { pass: 1, phase: "fixed", phaseStart: "2026-01-01T00:00:01.000Z" };
  const k6 = { root_group: { checks: { "marketplace content type": { passes: 5, fails: 0 } } } };
  const reader = (app, more = {}) => {
    const calls = [];
    const call = (name, value) => async () => { calls.push(name); if (value instanceof Error) throw value; return value; };
    return { calls, read: { app: call("app", app), counters: call("counters", { app: 2 }), summary: call("summary", k6),
      sidecars: call("sidecars", [{ name: "cpu", startedAt: "s", state: { Running: true, StartedAt: "s" } }]), events: call("events", [{ action: "die" }]), ...more } };
  };
  const running = reader({ Running: true, OOMKilled: false });
  const ran = await afterPhase(phase, [], running.read);
  assert.deepEqual(running.calls, ["app", "counters", "summary"], "a running app's counters are read; nothing about a stop is");
  assert.deepEqual(ran.after, { app: 2 });
  assert.equal(phaseEnd(ran.seen), null);
  assert.equal(ran.seen.summary, k6, "the phase's numbers come from the summary afterPhase read");

  const exited = { Running: false, OOMKilled: false, ExitCode: 1, Error: "", FinishedAt: "2026-01-01T00:00:10.000Z" };
  // the counters reader would fail on a dead container: after a stop it is not called at all
  const dead = reader(exited, { counters: async () => { throw new Error("counters read after a stop"); } });
  const noted = [];
  const stats = { step: "stats", error: new Error("docker stats stopped early: 1"), at: "2026-01-01T00:00:12.000Z" };
  const stopped = await afterPhase(phase, [stats], dead.read, (e) => noted.push(e.step));
  assert.deepEqual(dead.calls, ["app", "summary", "sidecars", "events"]);
  assert.deepEqual(stopped.after, {});
  assert.deepEqual(noted, ["stats"], "each error is logged as the app stopped");
  assert.throws(() => phaseEnd(stopped.seen), /^Error: docker stats sample failed$/);
  const cleanStop = await afterPhase(phase, [], reader(exited).read);
  assert.deepEqual(phaseEnd(cleanStop.seen), { pass: 1, phase: "fixed", exitCode: 1, oomKilled: false });

  // the same stop, but before the phase began: a failure, not the app's outcome
  const early = await afterPhase({ ...phase, phaseStart: "2026-01-01T00:00:11.000Z" }, [], reader(exited).read);
  assert.throws(() => phaseEnd(early.seen), /before fixed began/);
  // failed reads are errors the stop does not explain
  for (const [step, more] of [["events", { events: async () => { throw new Error("events failed"); } }], ["summary", { summary: async () => { throw new Error("no summary"); } }]]) {
    const r = await afterPhase(phase, [], reader(exited, more).read);
    assert.equal(r.seen.errors.at(-1).step, step);
    assert.throws(() => phaseEnd(r.seen), step === "events" ? /events failed/ : /no summary/);
  }
  // an app whose State could not be read is a failure, with its counters still read
  const lost = reader(new Error("no such container"));
  const unread = await afterPhase(phase, [], lost.read);
  assert.deepEqual(lost.calls, ["app", "counters", "summary"]);
  assert.throws(() => phaseEnd(unread.seen), /no such container/);
});
test("a round runs no later pass of a profile whose app's container stopped, and every other one as before (#1128)", () => {
  const runs = {};
  const order = [];
  for (const { pass, profile, app, skip } of passPlan(3, ["a", "b", "c"], [{ key: "p" }, { key: "q" }], (a, k) => runs[`${a}/${k}`] ?? [])) {
    order.push(`${pass}${profile.key}${app}${skip ? `-skip${skip.pass}` : ""}`);
    if (skip) continue;
    // b's container stops during pass 1 of profile p
    (runs[`${app}/${profile.key}`] ??= []).push({ pass, ...(pass === 1 && app === "b" && profile.key === "p" ? { stopped: { pass, phase: "sat64", exitCode: 137, oomKilled: true } } : {}) });
  }
  assert.deepEqual(order, ["1pa", "1pb", "1pc", "1qa", "1qb", "1qc", "2pb-skip1", "2pc", "2pa", "2qb", "2qc", "2qa", "3pc", "3pa", "3pb-skip1", "3qc", "3qa", "3qb"]);
  assert.equal(runs["b/p"].length, 1);
  assert.equal(runs["b/q"].length, 3, "the app's other profiles keep their passes");
});
