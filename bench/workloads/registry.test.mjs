import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import test from "node:test";
import { contractSha256, definition, groupNames, groups, retainedFamilies, selectedApps, standaloneDiagnostics, validateInventory } from "./registry.mjs";
import { coverage } from "./evidence.mjs";
import { resultSchema, timedProfilesFor, v5Schema } from "../marketplace/run-contract.mjs";
import { groupApps, scheduledGroup } from "../marketplace/groups.mjs";
import { parseDropletArgs, remoteFiles, nightly } from "../marketplace/droplet-contract.mjs";

test("approved membership is independent of current qualification and includes every adapter", () => {
  assert.equal(validateInventory(), true);
  assert.equal(groupNames.length, 9);
  const expected = {
    "catalog-page": ["corten", "aspnet", "express", "fastapi", "axum-maud", "drogon", "gin", "proa"],
    "json-api": ["corten", "aspnet", "fastapi", "express", "spring", "axum-maud", "drogon", "gin", "aspnet-aot", "ntex"],
    "localized-marketplace": ["corten", "nextjs", "aspnet", "django", "topcoat", "leptos", "gin", "drogon"],
    "mixed-production": ["corten", "aspnet", "spring", "django", "express", "fastapi", "topcoat", "gin", "drogon"],
    "fullstack-browser": ["corten", "nextjs", "nuxt", "react-router", "rails", "laravel", "sveltekit", "astro", "tanstack-start", "leptos"],
    "client-heavy": ["corten", "react", "vue", "solid", "svelte", "remix"],
    "live-delivery": ["corten", "aspnet", "express", "phoenix", "rails", "gin", "drogon", "leptos"],
    "recoverable-live": ["corten", "phoenix", "rails", "laravel", "aspnet", "leptos", "topcoat"],
    hardening: ["corten", "aspnet", "spring", "nextjs", "django", "express", "gin", "drogon", "topcoat"],
  };
  for (const name of groupNames) {
    assert.deepEqual(selectedApps(name), expected[name]);
    assert.deepEqual(coverage(name).apps, expected[name]);
    assert.equal(coverage(name).contractSha256, contractSha256(name));
    assert.match(contractSha256(name), /^[a-f0-9]{64}$/);
    assert.equal(coverage(name).cells.length, expected[name].length * definition(name).cases.length);
    if (!["catalog-page", "json-api"].includes(name)) assert.ok(!selectedApps(name).includes("axum-maud"));
  }
  assert.throws(() => selectedApps("winners"));
  assert.throws(() => groups["catalog-page"].popular.pop());
});

test("hardening keeps both deployments and cannot reuse the old pressure workload's evidence", () => {
  assert.notEqual(contractSha256("hardening"), "651c5f73eda0cc5030fc80e85d6ead2b0021ed36161830a08dc8410e387bd33c");
  assert.deepEqual(definition("hardening").cases.map(c => c.key), ["direct", "deployed-edge"]);
  const capabilities = definition("hardening").capabilities;
  for (const required of ["bounded-client-deadline", "bounded-request-limit", "dependency-recovery"]) assert.ok(capabilities.includes(required), required);
  for (const retired of ["slow-headers-bodies-readers", "oversized-requests"]) assert.ok(!capabilities.includes(retired), retired);
});

test("locale/source/target work is explicit, numeric JSON is not repeated under locales", () => {
  const group = "localized-marketplace", d = definition(group);
  const nativeCases = (schema) => timedProfilesFor(schema).map((p) => ({ ...p, payload: "marketplace-v2", key: `marketplace-v2-${p.key}` }));
  assert.equal(d.nativeResultSchema, resultSchema);
  assert.deepEqual(d.cases, nativeCases(resultSchema));
  assert.deepEqual(d.parityCases, nativeCases(v5Schema));
  const measured = { app: "corten", case: "marketplace-v2-api-rotating-page", implementation: "implemented", parity: "passed",
    measurement: "complete", reason: "synthetic test", artifact: "raw.json" };
  const ledger = coverage(group, [measured]);
  assert.equal(ledger.cells.length, selectedApps(group).length * 4);
  assert.ok(ledger.cells.includes(measured));
  assert.throws(() => coverage(group, [{ ...measured, case: "marketplace-v2-api-fr-FR-page" }]), /unknown case/);
  const json = definition("json-api").cases;
  assert.equal(json.length, 4);
  assert.equal(new Set(json.map((c) => c.payload)).size, 2);
  assert.ok(json.every((c) => c.locale === null && c.target === "json"));
  assert.ok(!selectedApps("catalog-page").includes("aspnet-aot"));
  assert.equal(definition("fullstack-browser").cases.length, 24);
});

test("failures, unsupported and unimplemented cells remain selected, never become zero results", () => {
  const name = "catalog-page", key = definition(name).cases[0].key;
  const row = { app: "corten", case: key, implementation: "implemented", parity: "failed", measurement: "not-run", reason: "wrong fields" };
  for (const parity of ["failed", "unsupported", "not-run"]) {
    const ledger = coverage(name, [{ ...row, parity }]);
    assert.deepEqual(ledger.apps, selectedApps(name));
    assert.equal(ledger.cells[0].parity, parity);
    assert.equal(ledger.cells[0].metrics, undefined);
  }
  assert.throws(() => coverage(name, [{ ...row, measurement: "complete", artifact: "raw.json" }]));
  assert.throws(() => coverage(name, [{ ...row, metrics: { rps: 0 } }]));
  assert.throws(() => coverage(name, [row, row]));
  assert.throws(() => coverage(name, [{ ...row, app: "nextjs" }]));
  assert.throws(() => coverage(name, [{ ...row, case: "invented" }]));
  assert.throws(() => coverage(name, [{ ...row, implementation: "unknown", parity: "passed" }]));
  const complete = { ...row, parity: "passed", measurement: "complete", artifact: "raw.json" };
  for (const rps of [NaN, Infinity, -1]) assert.throws(() => coverage(name, [{ ...complete, metrics: { rps } }]), /invalid metric/);
  assert.equal(coverage(name, [{ ...complete, metrics: { rps: 1 } }]).cells[0].metrics.rps, 1);
});

test("every auxiliary family remains backed by its original entry point", () => {
  const cortenOnly = [
    "cost-under-load",
    "default-cost",
    "distributed-failover",
    "distributed-reliability",
    "render-allocation-and-json-cost",
    "tcp-nodelay",
    "watchlist-save-to-reload",
  ];
  const expected = {
    "browser-readiness-actions": "bench/fullstack/browser.mjs",
    "clean-incremental-dev-build": "bench/fullstack/build.mjs",
    "client-runtime": "bench/browser/README.md",
    "cold-efficiency-latency": "bench/marketplace/run.mjs",
    "cost-under-load": "bench/fullstack/cost-under-load.mjs",
    "default-cost": "bench/fullstack/cost-by-default.mjs",
    "distributed-failover": "examples/listings-feed/bench/failover.mjs",
    "distributed-reliability": "examples/listings-feed/bench/run.mjs",
    "docker-rebuild": "bench/fullstack/docker-rebuild.mjs",
    "editor-diagnostics": "bench/fullstack/rust-analyzer.mjs",
    "hardware-instructions": "bench/fullstack/count.mjs",
    "html-css-js-wasm-bytes": "bench/fullstack/bytes.mjs",
    "render-allocation-and-json-cost": "examples/card-market/src/app.rs",
    "save-to-reload": undefined,
    "tcp-nodelay": "bench/nodelay/README.md",
    "test-build-disk-core-scaling": "bench/fullstack/build.mjs",
    "watchlist-save-to-reload": "bench/fullstack/watchlist-reload.mjs",
  };
  assert.deepEqual(retainedFamilies.map((f) => f.id).sort(), Object.keys(expected).sort());
  assert.deepEqual(retainedFamilies.filter((f) => f.scope === "corten-only").map((f) => f.id).sort(), cortenOnly);
  for (const family of retainedFamilies) {
    assert.equal(family.entry, expected[family.id], family.id);
    if (family.entry === undefined) {
      assert.equal(family.status, "not-implemented", family.id);
      assert.ok(family.reason, family.id);
    } else {
      assert.notEqual(family.status, "not-implemented", family.id);
      assert.ok(existsSync(new URL(`../../${family.entry}`, import.meta.url)), family.id);
    }
  }
  const rust = retainedFamilies.find((f) => f.id === "render-allocation-and-json-cost");
  assert.equal(rust.kind, "ignored-rust-tests");
  assert.deepEqual(rust.tests, ["render_cost", "read_cost"]);
  assert.equal(retainedFamilies.find((f) => f.id === "save-to-reload").reason,
    "No matched cross-framework save-to-reload harness exists; see the separate Watchlist diagnostic.",
    "preserve the serialized group receipt; standalone coverage is separate");
  const [paired] = standaloneDiagnostics;
  assert.equal(paired.id, "paired-save-to-reload");
  assert.deepEqual(paired.apps, ["corten", "nextjs"]);
  assert.ok(existsSync(new URL(`../../${paired.entry}`, import.meta.url)));
});

test("explicit marketplace integration preserves old reservations and propagates exact approved selection", () => {
  assert.deepEqual(groupApps("production"), ["corten", "nextjs", "aspnet", "fastapi", "express", "topcoat", "leptos"]);
  assert.equal(scheduledGroup("r21"), "production", "do not change live automation through a new registry");
  const flags = ["r21", "--detach", "--ssh-key", "42", "--state-dir", "control", "--group", "localized-marketplace"];
  assert.equal(parseDropletArgs(flags).group, "localized-marketplace");
  const s = { round: "r21", workload: "marketplace-v2", name: "corten-marketplace-r21", unit: "corten-marketplace-r21.service",
    tag: "corten-marketplace-run-0123456789abcdef", commit: "a".repeat(40), options: nightly,
    group: "localized-marketplace", apps: selectedApps("localized-marketplace") };
  assert.deepEqual(groupApps(s.group), s.apps);
  assert.match(remoteFiles(s)["job.sh"], / --group localized-marketplace\n/);
});
