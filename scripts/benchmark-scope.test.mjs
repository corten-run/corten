import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, globSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build } from "esbuild";
import { parse } from "yaml";
import { teardownReserve } from "../bench/marketplace/alert-probe-run.mjs";
import { sourceRoots } from "../bench/workloads/isolated/contract.mjs";
import { catalogScopeInputs, eventPaths, mainPushBase, selectEvidence, selectKernel, selectRequestCost } from "./benchmark-scope.mjs";
import { selectCatalog } from "./catalog-scope.mjs";
import { LIMIT, LIST, run as checkBenchSize } from "./bench-size.mjs";
import { canReuseRust, catalogReuseFiles, reusedSteps } from "./ci-rust-scope.mjs";
import { runExampleSmoke } from "./ci-example-scope.mjs";
import { fixtureGitEnv } from "./fixture-git.mjs";
import { selectApparatusTools, selectLeptosTools } from "./ci-apparatus-tools.mjs";

const root = new URL("../", import.meta.url);
const workflow = parse(readFileSync(new URL(".github/workflows/catalog.yml", root), "utf8"));
const allApps = JSON.parse(workflow.jobs.scope.env.PARITY_APPS);
const packageScripts = JSON.parse(readFileSync(new URL("package.json", root), "utf8")).scripts;
const selectScope = (apps, paths) => selectCatalog(apps, paths, catalogScopeInputs);

for (const [name, paths, apps, json] of [
  ["framework only", ["crates/corten/src/lib.rs", "Cargo.toml", "Cargo.lock"], ["corten"], false],
  ["standalone catalog app", ["bench/catalog/corten/src/main.rs"], ["corten"], false],
  ["one app", ["bench/fullstack/apps/nextjs/page.tsx", "bench/fullstack/apps/nextjs/package.json"], ["nextjs"], false],
  ["framework and one app", ["crates/corten/src/lib.rs", "bench/fullstack/apps/rails/app.rb"], ["corten", "rails"], false],
  ["shared harness", ["bench/catalog/upstream.mjs"], allApps, true],
  ["shared trace harness", ["bench/fullstack/native-trace-cost.mjs"], allApps, true],
  ["shared trace harness tests", ["bench/fullstack/native-trace-cost.test.mjs"], allApps, true],
  ["shared checker styles", ["bench/fullstack/apps/axum-maud/static/style.css"], allApps, true],
  ["bench classic compiler package", ["bench/package-lock.json"], allApps, true],
  ["bench classic compiler entry", ["bench/typescript.mjs"], allApps, true],
  ["Express driver used by FastAPI", ["bench/fullstack/apps/express/check-native.mjs"], ["fastapi", "express"], false],
  ["Express app without shared driver changes", ["bench/fullstack/apps/express/package.json"], ["express"], false],
  ["compiled alert helper", ["bench/fullstack/apps/gin/check-alerts.mjs"], ["leptos", "topcoat", "gin", "drogon"], false],
  ["compiled alert host observer", ["scripts/ci-compiled-alert-network-events.py"], ["leptos", "topcoat", "gin", "drogon"], false],
  ["compiled alert host observer test", ["scripts/ci-compiled-alert-network-events.test.py"], ["gin"], false],
  ...["src/main.rs", "src/hosts.rs", "tests/check-parity.mjs", "tests/marketplace.json"]
    .map((path) => [`Topcoat parity input: ${path}`, [`bench/fullstack/apps/topcoat/${path}`], ["topcoat"], false]),
  ["workflow edit", [".github/workflows/catalog.yml"], allApps, true],
  ["scope selector edit", ["scripts/benchmark-scope.mjs"], allApps, true],
  ["scope test only", ["scripts/benchmark-scope.test.mjs"], [], false],
  ["scope test and one app", ["scripts/benchmark-scope.test.mjs", "bench/fullstack/apps/rails/app.rb"], ["rails"], false],
  ["docs only", ["docs/design.md", "CHANGELOG.md"], [], false],
  ["JSON-only app", ["bench/fullstack/apps/aspnet-aot/Program.cs"], [], true],
  ["unknown app directory", ["bench/fullstack/apps/newapp/catalog.test.mjs"], allApps, true],
  ["file directly in the apps directory", ["bench/fullstack/apps/express"], allApps, true],
  ["main push or manual dispatch", undefined, allApps, true],
]) {
  test(name, () => assert.deepEqual(selectScope(allApps, paths), { apps, json }));
}

test("the ntex lock runs JSON checks without unrelated Catalog adapters", () => {
  const lock = "bench/fullstack/apps/ntex/Cargo.lock";
  const paths = [lock, "changelog.d/branch-i2554-ntex-ahash-1.md"];
  assert.deepEqual(selectScope(allApps, paths), { apps: [], json: true });
  assert.equal(selectEvidence(paths), true);
  assert.equal(selectKernel(paths), true);
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/Gemfile.lock"]),
    { apps: ["rails"], json: true });
  assert.deepEqual(selectScope([...allApps, "ntex"], paths), { apps: ["ntex"], json: true });
  for (const shared of [lock + ".bak", "bench/fullstack/apps/newapp/Cargo.lock", "bench/catalog/upstream.mjs"]) {
    assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true }, shared);
  }
});

test("Proa changes select the real hosted check-only runner, not unrelated Catalog or JSON jobs", () => {
  const folder = "bench/fullstack/apps/proa/";
  const gin = "bench/fullstack/apps/gin/go.sum";
  const steps = workflow.jobs.parity.steps;
  // Recognize the shared invocation with or without the one supported Phoenix option.
  const checkOnly = 'node bench/catalog/run.mjs c1 --apps ${{ matrix.app }} --build --check-only';
  const withVersions = `${checkOnly} ` + "${{ matrix.app == 'phoenix' && '--runtime-versions' || '' }}";
  const isCheckOnly = (run) => run === checkOnly || run === withVersions;
  const catalog = steps.find(({ run }) => isCheckOnly(run));
  assert.ok(catalog);
  assert.ok(!isCheckOnly(`${catalog.run} || true`));
  assert.ok(!isCheckOnly(catalog.run.replace("--check-only", "--check-only-other")));
  assert.ok(!isCheckOnly(catalog.run.replace("--check-only", "")));
  assert.ok(!isCheckOnly(catalog.run.replace("${{ matrix.app }}", "proa")));
  assert.equal(catalog.if, undefined, "both Proa and existing adapters run Catalog");
  const marketplace = steps.find(({ id }) => id === "marketplace");
  assert.match(marketplace?.run, /bench\/marketplace\/run\.mjs/);
  for (const step of [marketplace, steps.find(({ run }) => run === "node bench/marketplace/fixtures.mjs")]) {
    assert.equal(step?.if, "matrix.app != 'proa'", "only the Catalog-only row skips Marketplace");
  }
  for (const app of ["proa", "gin"]) {
    const entries = parityEntries(app);
    assert.ok(entries.includes("bench/catalog/run.mjs"));
    assert.equal(entries.includes("bench/marketplace/run.mjs"), app === "gin");
    assert.equal(entries.includes("bench/marketplace/fixtures.mjs"), app === "gin");
  }
  for (const file of ["Cargo.toml", "Cargo.lock", "Dockerfile", "src/main.rs"]) {
    const path = folder + file;
    assert.deepEqual(selectScope(allApps, [path]), { apps: ["proa"], json: false });
    assert.deepEqual(selectScope(allApps, [path, gin]), { apps: ["gin", "proa"], json: false });
    assert.equal(selectEvidence([path]), true);
    assert.equal(selectKernel([path]), true);
  }
  for (const path of ["bench/catalog/upstream.mjs", "bench/fullstack/apps/unknown/Cargo.lock"]) {
    assert.deepEqual(selectScope(allApps, [folder + "Cargo.lock", path]), { apps: allApps, json: true });
  }
});

// Every Catalog and Evidence job sets up Node from this file, so a pin bump alone has to run them
// all on the new Node, not pass their scope jobs and skip the rest.
test("a Node pin bump alone runs every Catalog app, both JSON jobs and both Evidence selections", () => {
  const files = new Set(["catalog.yml", "benchmark-evidence.yml"].flatMap(name =>
    Object.values(parse(readFileSync(new URL(`.github/workflows/${name}`, root), "utf8")).jobs)
      .flatMap(job => job.steps ?? []).map(step => step.with?.["node-version-file"]).filter(Boolean)));
  assert.deepEqual([...files], [".node-version"]);
  for (const path of files) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: allApps, json: true }, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
});

test("the Live Phoenix Mix inputs do not select unrelated Catalog builds", () => {
  const live = ["bench/live/apps/phoenix/mix.exs", "bench/live/apps/phoenix/mix.lock"];
  const catalog = ["bench/fullstack/apps/phoenix/mix.exs", "bench/fullstack/apps/phoenix/mix.lock"];
  for (const path of live) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: [], json: false }, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  assert.deepEqual(selectScope(allApps, [...live, ...catalog]), { apps: ["phoenix"], json: false });
  const refresh = [...live, ...catalog, "bench/fullstack/server-refresh.md", "changelog.d/branch-bench-phoenix-bandit-1.md"];
  assert.deepEqual(selectScope(allApps, refresh), { apps: ["corten", "phoenix"], json: true });
  for (const path of ["bench/live/apps/phoenix/mix.lock.bak", "bench/live/apps/phoenix/Dockerfile",
    "bench/live/apps/newapp/mix.lock", "bench/live/parity.mjs"]) {
    assert.deepEqual(selectScope(allApps, [...live, path]), { apps: allApps, json: true }, path);
  }
});

test("the Live Laravel Composer lock does not select unrelated Catalog builds", () => {
  const live = "bench/live/apps/laravel/composer.lock";
  const catalog = "bench/fullstack/apps/laravel/composer.lock";
  const refresh = [live, catalog, "bench/fullstack/server-refresh.md", "changelog.d/branch-bench-laravel-packages-1.md"];
  assert.deepEqual(selectScope(allApps, refresh), { apps: ["corten", "laravel"], json: true });
  assert.deepEqual(selectScope(allApps, [live]), { apps: [], json: false });
  assert.deepEqual(selectScope(allApps, [live, catalog]), { apps: ["laravel"], json: false });
  assert.equal(selectEvidence([live]), true);
  assert.equal(selectKernel([live]), true);
  for (const path of [`${live}.bak`, "bench/live/apps/laravel/composer.json",
    "bench/live/apps/newapp/composer.lock", "bench/workloads/deployments.mjs"]) {
    assert.deepEqual(selectScope(allApps, [live, path]), { apps: allApps, json: true }, path);
  }
});

test("the Django, Laravel and Nuxt patch refresh does not rebuild unrelated Catalog apps", () => {
  const live = "bench/live/apps/laravel";
  const testPath = "bench/workloads/deployments.test.mjs";
  const outsideCatalog = [`${live}/Dockerfile`, `${live}/README.md`, `${live}/test/inputs.mjs`, testPath];
  // The parity-relevant paths from the exact security refresh, including its guides.
  const changed = ["bench/fullstack/README.md", "bench/fullstack/apps/django/requirements.txt",
    "bench/fullstack/apps/laravel/Dockerfile", "bench/fullstack/apps/nuxt/package-lock.json",
    "bench/fullstack/server-refresh.md", ...outsideCatalog, "changelog.d/branch-i2685-bench-patches-1.md"];
  assert.deepEqual(selectScope(allApps, changed), { apps: ["corten", "django", "laravel", "nuxt"], json: true });
  for (const path of outsideCatalog) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: [], json: false }, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  assert.deepEqual(selectScope(allApps, ["bench/fullstack/apps/laravel/Dockerfile"]), { apps: ["laravel"], json: false });
  for (const path of [`${live}/Dockerfile.parity`, `${live}/wire.mjs`, `${live}/test/inputs.test.mjs`,
    "bench/live/apps/newapp/Dockerfile", "bench/workloads/deployments.mjs", `${testPath}.bak`]) {
    assert.deepEqual(selectScope(allApps, [...changed, path]), { apps: allApps, json: true }, path);
  }
});

test("fleet controller changes keep the harness, Corten build, JSON and evidence checks", () => {
  // First-parent diff of the stopped-sibling census fix at 63e7c3314.
  const controllers = ["CLOUD.md", "cloud-production.mjs", "droplet.mjs", "fleet-production.test.mjs",
    "fleet-provider-test-worker.mjs", "fleet-verify.mjs", "group-continuation.mjs"].map(name => "bench/workloads/" + name);
  const paths = [...controllers, "changelog.d/pr-1944-1.md"];
  const preUploadTests = "bench/workloads/fleet-pre-upload-tests.mjs";
  // First-parent diff of the attempt-lock diagnostic at 8178187f5.
  const attemptLock = ["CLOUD.md", "fleet.mjs", "fleet.test.mjs"].map(name => "bench/workloads/" + name);
  const expected = { apps: ["corten"], json: true };
  assert.deepEqual(selectScope(allApps, paths), expected);
  assert.deepEqual(selectScope(allApps, [...paths, preUploadTests]), expected);
  assert.deepEqual(selectScope(allApps, attemptLock), expected);
  for (const path of new Set([...controllers, ...attemptLock, preUploadTests])) {
    assert.deepEqual(selectScope(allApps, [path]), expected);
    assert.equal(selectEvidence([path]), true);
    assert.equal(selectKernel([path]), true);
  }
  assert.deepEqual(selectScope(allApps, [...paths, ...attemptLock, "bench/fullstack/apps/rails/app.rb"]), { apps: ["corten", "rails"], json: true });
  for (const path of ["bench/workloads/registry.mjs", "bench/workloads/cloud-new.mjs", "bench/workloads/fleet.test.mjs.bak", `${preUploadTests}.bak`]) {
    assert.deepEqual(selectScope(allApps, [path, ...paths, ...attemptLock]), { apps: allApps, json: true });
  }
});

test("the Catalog guide keeps its evidence checks and cannot hide a shared checker or adapter", () => {
  const guide = "bench/catalog/README.md";
  assert.deepEqual(selectScope(allApps, [guide]), { apps: ["corten"], json: true });
  assert.equal(selectEvidence([guide]), true);
  assert.equal(selectKernel([guide]), true);
  for (const neighbor of ["bench/catalog/check.mjs", "bench/catalog/new/README.md"]) {
    for (const paths of [[guide, neighbor], [neighbor, guide]]) {
      assert.deepEqual(selectScope(allApps, paths), { apps: allApps, json: true });
    }
  }
  assert.deepEqual(selectScope(allApps, [guide, "bench/fullstack/apps/gin/Dockerfile"]),
    { apps: allApps.filter(app => app === "corten" || app === "gin"), json: true });
});

test("the Catalog Docker cleanup test stays in the harness without unrelated adapter builds", () => {
  const fixture = "bench/catalog/cleanup.test.mjs";
  const paths = [fixture, "bench/catalog/README.md", "changelog.d/branch-catalog-fixture-failure-1.md"];
  assert.deepEqual(selectScope(allApps, [fixture]), { apps: ["corten"], json: true });
  assert.deepEqual(selectScope(allApps, paths), { apps: ["corten"], json: true });
  assert.equal(selectEvidence([fixture]), true);
  assert.equal(selectKernel([fixture]), true);
  assert.ok(workflow.jobs.harness.steps.some(step => step.env?.CATALOG_DOCKER_TESTS === "1"
    && step.run?.endsWith("node --test bench/catalog/*.test.mjs")));
  assert.ok(globSync("bench/catalog/*.test.mjs", { cwd: fileURLToPath(root) })
    .some(path => path.replaceAll("\\", "/") === fixture));
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/app.rb"]),
    { apps: ["corten", "rails"], json: true });
  for (const shared of ["bench/catalog/run.mjs", fixture + ".bak", "bench/catalog/new.test.mjs"]) {
    for (const order of [[...paths, shared], [shared, ...paths]]) {
      assert.deepEqual(selectScope(allApps, order), { apps: allApps, json: true }, shared);
    }
  }
});

test("the workload guide, generator and read-only planner keep Corten and JSON checks only", () => {
  const paths = ["README.md", "docs.mjs", "plan.mjs", "plan.test.mjs"].map(name => `bench/workloads/${name}`);
  const guideChange = [...paths, "changelog.d/branch-i1321-evidence-index-1.md"];
  for (const change of [...paths.map(path => [path]), guideChange]) {
    assert.deepEqual(selectScope(allApps, change), { apps: ["corten"], json: true }, change.join(", "));
    assert.equal(selectEvidence(change), true);
    assert.equal(selectKernel(change), true);
  }
  assert.match(packageScripts["check:workloads"], /(?:^| )bench\/workloads\/\*\.test\.mjs(?: |$)/);
  assert.deepEqual(selectScope(allApps, [...guideChange, "bench/fullstack/apps/astro/package-lock.json"]),
    { apps: ["corten", "astro"], json: true });
  for (const shared of ["bench/workloads/registry.mjs", "bench/workloads/run.mjs", "bench/workloads/plan.mjs.bak", "bench/workloads/docs.mjs.bak",
    "bench/workloads/other/plan.test.mjs", "scripts/benchmark-scope.mjs"]) {
    assert.deepEqual(selectScope(allApps, [...guideChange, shared]), { apps: allApps, json: true }, shared);
  }
});

test("the multicore guide and standalone checker keep Corten and JSON parity without rebuilding unrelated apps", () => {
  const guide = "bench/workloads/multicore/README.md";
  const checker = "bench/workloads/multicore/topology.mjs";
  const checkerTest = "bench/workloads/multicore-topology.test.mjs";
  const paths = [guide, checker, checkerTest, "changelog.d/branch-i2775-topology-scope-1.md"];
  for (const change of [[guide], [checker], [checkerTest], paths]) {
    assert.deepEqual(selectScope(allApps, change), { apps: ["corten"], json: true });
    assert.equal(selectEvidence(change), true);
    assert.equal(selectKernel(change), true);
    assert.equal(selectRequestCost(change), false);
  }
  assert.match(packageScripts["check:workloads"], /(?:^| )bench\/workloads\/\*\.test\.mjs(?: |$)/);
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/gin/Dockerfile"]),
    { apps: ["corten", "gin"], json: true });
  for (const shared of ["bench/workloads/multicore/express.mjs", guide + ".bak", checker + ".bak", checkerTest + ".bak"]) {
    assert.deepEqual(selectScope(allApps, [shared]), { apps: allApps, json: true });
    assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true });
  }
});

test("known controller and CI tests keep their workload checks without building unrelated Catalog apps", () => {
  const tests = ["account-diagnostics", "bootstrap", "bootstrap-execution", "control-controller", "controller", "failed-native", "fleet", "grouped-failure",
    "preplan-archive", "production", "provider-worker", "public-errors", "recovery", "setup-recovery"]
    .map(name => `bench/workloads/cloud-${name}.test.mjs`);
  tests.push("bench/workloads/ci.test.mjs");
  const expected = { apps: ["corten"], json: true };
  const withdrawal = ["bench/workloads/CLOUD.md", "bench/workloads/cloud-fleet.test.mjs", "bench/workloads/droplet.mjs", "changelog.d/pr-2265-1.md"];
  assert.deepEqual(selectScope(allApps, withdrawal), expected);
  for (const path of tests) {
    assert.equal(globSync(path, { cwd: fileURLToPath(root) }).length, 1, path);
    assert.deepEqual(selectScope(allApps, [path]), expected, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  assert.match(packageScripts["check:workloads"], /(?:^| )bench\/workloads\/\*\.test\.mjs(?: |$)/);
  assert.deepEqual(selectScope(allApps, [...tests, "bench/fullstack/apps/rails/app.rb"]), { apps: ["corten", "rails"], json: true });
  for (const shared of ["cloud-production.test.mjs.bak", "cloud-future.test.mjs", "isolated/bootstrap.mjs", "cloud-provider-engine.mjs"])
    assert.deepEqual(selectScope(allApps, [...tests, "bench/workloads/" + shared]), { apps: allApps, json: true });
});

test("the standalone paired counter does not select unrelated Catalog parity builds", () => {
  const paths = ["README.md", "count-pairs.mjs", "count-perf.mjs", "count-pairs.test.mjs", "round.test.mjs"]
    .map(name => "bench/fullstack/" + name);
  const expected = { apps: ["corten"], json: true };
  for (const path of paths) {
    assert.deepEqual(selectScope(allApps, [path]), expected, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
    if (path.endsWith(".test.mjs")) assert.ok(packageScripts.check.split(" ").includes(path), path);
  }
  assert.deepEqual(selectScope(allApps, [...paths, "changelog.d/branch-catalog-count-preflight-1.md"]), expected);
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/app.rb"]), { apps: ["corten", "rails"], json: true });
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/native-trace-cost.mjs"]), { apps: allApps, json: true });
});

test("standalone Fullstack build and droplet tooling keep Corten parity and the evidence gates", () => {
  const paths = ["bench/fullstack/build.mjs", "bench/fullstack/droplet.mjs"];
  const expected = { apps: ["corten"], json: true };
  for (const path of paths) {
    assert.deepEqual(selectScope(allApps, [path]), expected, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
    assert.deepEqual(selectScope(allApps, [path + ".bak"]), { apps: allApps, json: true }, path);
  }
  assert.deepEqual(selectScope(allApps, paths), expected);
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/astro/package-lock.json"]),
    { apps: ["corten", "astro"], json: true });
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/check-app.mjs"]), { apps: allApps, json: true });
});

test("the standalone Fullstack round resume change keeps Corten, JSON and the evidence gates", () => {
  const round = "bench/fullstack/round.mjs";
  const resume = [round, "bench/fullstack/README.md", "bench/fullstack/droplet.mjs", "bench/fullstack/round.test.mjs",
    "changelog.d/branch-i2202-standalone-resume-log-1.md"];
  const expected = { apps: ["corten"], json: true };
  for (const paths of [[round], resume]) {
    assert.deepEqual(selectScope(allApps, paths), expected);
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
    assert.equal(selectRequestCost(paths), false);
  }
  assert.deepEqual(selectScope(allApps, [...resume, "bench/fullstack/apps/astro/package-lock.json"]),
    { apps: ["corten", "astro"], json: true });
  for (const shared of ["bench/fullstack/check-app.mjs", round + ".bak"])
    assert.deepEqual(selectScope(allApps, [...resume, shared]), { apps: allApps, json: true });
});

test("a standalone Fullstack summary change keeps Corten parity, JSON and the evidence gates", () => {
  const summary = "bench/fullstack/summarize.mjs";
  const roundTest = "bench/fullstack/round.test.mjs";
  const reportChange = [summary, roundTest, "bench/fullstack/README.md",
    "changelog.d/branch-i1321-browser-heap-1.md"];
  for (const paths of [[summary], reportChange]) {
    assert.deepEqual(selectScope(allApps, paths), { apps: ["corten"], json: true });
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
    assert.equal(selectRequestCost(paths), false);
  }
  assert.ok(packageScripts.check.split(" ").includes(roundTest));
  assert.deepEqual(selectScope(allApps, [...reportChange, "bench/fullstack/apps/astro/package-lock.json"]),
    { apps: ["corten", "astro"], json: true });
  assert.deepEqual(selectScope(allApps, [...reportChange, "bench/fullstack/check-app.mjs"]),
    { apps: allApps, json: true });
  assert.deepEqual(selectScope(allApps, [summary + ".bak"]), { apps: allApps, json: true });
});

test("the server refresh note keeps Corten, JSON and the affected apps without widening their scope", () => {
  const note = "bench/fullstack/server-refresh.md";
  assert.deepEqual(selectScope(allApps, [note]), { apps: ["corten"], json: true });
  assert.deepEqual(selectScope(allApps, [note, "bench/fullstack/apps/django/requirements.txt", "bench/fullstack/apps/fastapi/requirements.txt"]),
    { apps: allApps.filter(app => ["corten", "django", "fastapi"].includes(app)), json: true });
  assert.equal(selectKernel([note]), true);
  assert.equal(selectEvidence([note]), true);
  for (const shared of [note + ".bak", "bench/fullstack/run.mjs", "package.json"])
    assert.deepEqual(selectScope(allApps, [note, shared]), { apps: allApps, json: true });
});

test("only Corten consumes its Live and Marketplace Cargo locks; shared inputs still select every app", () => {
  for (const dir of ["bench/live/apps/corten", "bench/marketplace/corten"]) {
    const lock = `${dir}/Cargo.lock`;
    assert.deepEqual(selectScope(allApps, [lock]), { apps: ["corten"], json: true });
    assert.equal(selectKernel([lock]), true);
    assert.equal(selectEvidence([lock]), true);
    assert.deepEqual(selectScope(allApps, [lock, "bench/fullstack/apps/rails/Gemfile.lock"]), { apps: ["corten", "rails"], json: true });
    for (const shared of [`${dir}/Cargo.toml`, `${lock}.bak`, "bench/marketplace/corten/tests/deadline-contract.mjs"]) {
      assert.deepEqual(selectScope(allApps, [lock, shared]), { apps: allApps, json: true });
    }
  }
});

test("only the Catalog locks for Leptos and Topcoat select their Catalog adapters", () => {
  const liveLocks = ["leptos", "topcoat"].map(app => {
    const lock = `bench/live/apps/${app}/Cargo.lock`;
    const catalogLock = `bench/fullstack/apps/${app}/Cargo.lock`;
    assert.deepEqual(selectScope(allApps, [lock]), { apps: [], json: false });
    assert.equal(selectEvidence([lock]), true);
    assert.equal(selectKernel([lock]), true);
    assert.deepEqual(selectScope(allApps, [lock, catalogLock]), { apps: [app], json: false });
    for (const shared of [`bench/live/apps/${app}/Cargo.toml`, lock + ".bak", "bench/live/run.mjs"]) {
      assert.deepEqual(selectScope(allApps, [lock, shared]), { apps: allApps, json: true });
    }
    return lock;
  });
  // The complete Catalog selection for the pin-projection dependency refresh.
  const refresh = ["Cargo.lock", "bench/catalog/corten/Cargo.lock", "bench/fullstack/apps/axum-maud/Cargo.lock",
    "bench/fullstack/apps/leptos/Cargo.lock", "bench/fullstack/apps/topcoat/Cargo.lock",
    "bench/fullstack/server-refresh.md", "bench/live/apps/corten/Cargo.lock", ...liveLocks,
    "bench/marketplace/corten/Cargo.lock", "bench/nodelay/app/Cargo.lock",
    "changelog.d/branch-pin-project-lock-refresh-1.md"];
  assert.deepEqual(selectScope(allApps, refresh),
    { apps: ["corten", "leptos", "topcoat", "axum-maud"], json: true });
});

test("the Live Rails lock and guide do not select Catalog builds", () => {
  const live = ["bench/live/apps/rails/Gemfile.lock", "bench/live/apps/rails/README.md"];
  const catalogLock = "bench/fullstack/apps/rails/Gemfile.lock";
  for (const path of live) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: [], json: false }, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  assert.deepEqual(selectScope(allApps, [...live, catalogLock]), { apps: ["rails"], json: false });
  for (const path of ["bench/live/parity.mjs", "bench/live/apps/rails/Gemfile",
    "bench/live/apps/rails/README.md.bak", "bench/live/apps/newapp/Gemfile.lock"]) {
    assert.deepEqual(selectScope(allApps, [...live, path]), { apps: allApps, json: true }, path);
  }
  // The complete Catalog selection for the Puma refresh.
  const refresh = [...live, catalogLock, "bench/fullstack/server-refresh.md", "changelog.d/branch-bench-puma-refresh-1.md"];
  assert.deepEqual(selectScope(allApps, refresh), { apps: ["corten", "rails"], json: true });
});

test("Live-only review and campaign tests keep Corten and JSON parity without rebuilding other Catalog adapters", () => {
  const review = "bench/live/review.test.mjs";
  const adapterTest = "bench/workloads/isolated/adapters/live-delivery.test.mjs";
  const fixture = "bench/workloads/isolated/test-fixtures/live-campaign.mjs";
  const paths = [review, adapterTest, fixture];
  const expected = { apps: ["corten"], json: true };
  for (const path of paths) {
    assert.equal(globSync(path, { cwd: fileURLToPath(root) }).length, 1, path);
    assert.deepEqual(selectScope(allApps, [path]), expected, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
    assert.deepEqual(selectScope(allApps, [path + ".bak"]), { apps: allApps, json: true }, path);
  }
  assert.ok(packageScripts["check:groups:host"].split(" ").includes(review));
  const core = packageScripts["check:groups:evidence:core"].split(" ");
  assert.ok(core.includes("bench/workloads/isolated/adapters/*.test.mjs"));
  assert.ok(core.includes("bench/workloads/isolated/campaign.test.mjs"));
  assert.deepEqual(selectScope(allApps, paths), expected);
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/Gemfile.lock"]),
    { apps: ["corten", "rails"], json: true });
  for (const shared of ["bench/live/parity.mjs", "bench/workloads/isolated/adapters/live-delivery.mjs",
    "bench/workloads/registry.mjs"]) {
    assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true }, shared);
  }
});

test("cloud-account settlement tests keep workload coverage without selecting Catalog builds", () => {
  const paths = ["bench/workloads/cloud-account-settlement.test.mjs", "bench/workloads/cloud-account-settlement-fixture.mjs"];
  for (const path of paths) {
    assert.equal(globSync(path, { cwd: fileURLToPath(root) }).length, 1, path);
    assert.deepEqual(selectScope(allApps, [path]), { apps: [], json: false }, path);
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  assert.match(packageScripts["check:workloads"], /(?:^| )bench\/workloads\/\*\.test\.mjs(?: |$)/);
  assert.deepEqual(selectScope(allApps, [...paths, "changelog.d/branch-i2665-account-clock-1.md"]), { apps: [], json: false });
  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/app.rb"]), { apps: ["rails"], json: false });
  for (const shared of ["bench/workloads/cloud-account.mjs", paths[1] + ".bak"]) {
    assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true }, shared);
  }
});

test("the isolated host durability test keeps its own checks without selecting Catalog", () => {
  const path = "bench/workloads/isolated/host-lifetime-durability.test.mjs";
  const paths = [path, "changelog.d/branch-i2795-durable-sample-prefix-1.md"];
  assert.ok(existsSync(new URL(path, root)));
  assert.deepEqual(selectScope(allApps, paths), { apps: [], json: false });
  assert.equal(selectEvidence(paths), true);
  assert.equal(selectKernel(paths), true);
  assert.ok(packageScripts["check:groups:evidence:core"].split(" ").includes(path));
  const kernelDriver = readFileSync(new URL("scripts/benchmark-kernel-ci.sh", root), "utf8");
  assert.ok(kernelDriver.split(/\s+/).includes(path));

  assert.deepEqual(selectScope(allApps, [...paths, "bench/fullstack/apps/rails/app.rb"]),
    { apps: ["rails"], json: false });
  const jsonInput = "bench/fullstack/apps/aspnet-aot/Dockerfile";
  assert.ok(existsSync(new URL(jsonInput, root)));
  for (const changes of [[...paths, jsonInput], [jsonInput, ...paths]]) {
    assert.deepEqual(selectScope(allApps, changes), { apps: [], json: true });
  }
  for (const shared of ["bench/workloads/isolated/host-lifetime.mjs", `${path}.bak`]) {
    assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true }, shared);
  }
});

test("Catalog always starts its scope job and gates parity and JSON on the selected inputs", () => {
  assert.equal(workflow.on.pull_request, null);
  assert.deepEqual(workflow.on.push, { branches: ["main"] });
  const { scope, harness, parity, "json-harness": jsonHarness, "json-aot": jsonAot } = workflow.jobs;
  assert.equal(scope.if, undefined);
  assert.equal(harness.if, "needs.scope.outputs.apps != '[]' || needs.scope.outputs.json == 'true'");
  assert.equal(parity.if, "needs.scope.outputs.apps != '[]'");
  assert.equal(jsonHarness.if, "needs.scope.outputs.json == 'true'");
  assert.equal(jsonAot.if, jsonHarness.if);
});

test("the Actions lookup gets a read-only token in the benchmark scope jobs and the CI base step", () => {
  for (const [name, mode] of [["catalog.yml", "catalog"], ["benchmark-evidence.yml", "evidence"]]) {
    const { permissions, jobs } = parse(readFileSync(new URL(`.github/workflows/${name}`, root), "utf8"));
    assert.deepEqual(permissions, { contents: "read" });
    assert.deepEqual(jobs.scope.permissions, { contents: "read", actions: "read" });
    assert.equal(jobs.scope.if, undefined);
    assert.equal(jobs.scope.steps.find(step => step.uses?.startsWith("actions/checkout")).with["fetch-depth"], 0);
    const step = jobs.scope.steps.find(step => step.run === `node scripts/benchmark-scope.mjs ${mode}-cumulative-v1`);
    assert.deepEqual(step.env, { GITHUB_TOKEN: "${{ github.event_name == 'push' && github.token || '' }}" });
  }
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const release = parse(readFileSync(new URL(".github/workflows/release.yml", root), "utf8"));
  const { smoke } = ci.jobs;
  assert.deepEqual(ci.permissions, { contents: "read" });
  assert.deepEqual(smoke.permissions, { contents: "read", actions: "read" });
  assert.deepEqual(release.permissions, ci.permissions);
  assert.deepEqual(release.jobs.checks.permissions, smoke.permissions);
  assert.equal(ci.on.workflow_dispatch.inputs.base.required, false);
  assert.equal(ci.on.workflow_dispatch.inputs.base.type, "string");
  assert.equal(ci.on.workflow_dispatch.inputs.candidate.type, "string");
  const step = smoke.steps.find(step => step.name === "The bench size check's base");
  assert.deepEqual(step.env, { PUSH_BEFORE: "${{ github.event.before }}",
    DISPATCH_BASE: "${{ inputs.base }}",
    DISPATCH_ADMISSION: "${{ needs.main-tip.result }}",
    GITHUB_TOKEN: "${{ github.event_name == 'push' && github.ref == 'refs/heads/main' && github.token || '' }}" });
  assert.match(step.run, /base=\$\(git rev-parse 'HEAD\^1'\) ;;/);
  assert.match(step.run, /if \[ "\$GITHUB_REF" = refs\/heads\/main \]; then\s+base=\$\(node scripts\/benchmark-scope.mjs ci-base-cumulative-v1\) \|\| exit 1\s+else\s+base=\$PUSH_BEFORE/);
  assert.match(step.run, /workflow_dispatch\)[^]*git merge-base --is-ancestor "\$DISPATCH_BASE" "\$GITHUB_SHA"[^]*base=\$DISPATCH_BASE/);
});

test("patch preflight only reads and checks the candidate around the ordinary CI verdicts", () => {
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const admission = ci.jobs["main-tip"];
  const verdict = ci.jobs["patch-preflight"];
  const validate = admission.steps.findIndex(step => step.name === "Validate direct CI dispatch inputs");
  const checkoutPatch = admission.steps.findIndex(step => step.uses?.startsWith("actions/checkout@"));
  assert.ok(validate >= 0 && validate < checkoutPatch, "reject bad input before checkout");
  assert.equal(admission.steps[validate].if, "github.event_name == 'workflow_dispatch'");
  assert.deepEqual(admission.steps[validate].env, {
    DISPATCH_BASE: "${{ inputs.base }}", PATCH_SHA: "${{ inputs.candidate }}",
  });
  const ancestry = admission.steps.findIndex(step => step.name === "Verify the dispatch base is an earlier main ancestor");
  assert.ok(validate < ancestry && ancestry < checkoutPatch, "verify the main base before heavy jobs");
  assert.equal(admission.steps[ancestry].if, "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'");
  assert.deepEqual(admission.steps[ancestry].env, {
    DISPATCH_BASE: "${{ inputs.base }}", GH_TOKEN: "${{ github.token }}",
  });
  assert.deepEqual(verdict.needs, ["main-tip", "rust", "msrv", "browser"]);
  for (const check of ["rust", "msrv", "browser"]) {
    assert.ok(verdict.steps[0].run.includes('test "${{ needs.' + check + '.result }}" = success'), check);
  }
  assert.deepEqual(ci.permissions, { contents: "read" });
  for (const job of [admission, verdict]) {
    assert.match(job.if, /github\.event_name == 'workflow_dispatch'/);
    assert.match(job.if, /github\.workflow_ref == format\('\{0\}\/\.github\/workflows\/ci\.yml@\{1\}'/);
    assert.equal(job.environment, undefined);
    assert.equal(job.permissions, undefined);
    const checkout = job.steps.find(step => step.uses?.startsWith("actions/checkout@"));
    assert.deepEqual(checkout.with, { ref: "${{ github.sha }}", "persist-credentials": false });
    const verify = job.steps.find(step => step.run === "bash scripts/ci-patch-tip.sh");
    assert.deepEqual(verify.env, { PATCH_SHA: "${{ inputs.candidate }}" });
  }
  assert.match(verdict.if, /startsWith\(github\.ref, 'refs\/heads\/patch\/'\)/);
  for (const step of admission.steps.filter(step => step.uses?.startsWith("actions/checkout@") ||
    step.run === "bash scripts/ci-patch-tip.sh")) {
    assert.equal(step.if, "github.event_name == 'workflow_dispatch' && startsWith(github.ref, 'refs/heads/patch/')");
  }
});

test("direct CI dispatch refuses missing, conflicting and unsupported inputs before the matrix", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, () => {
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = ci.jobs["main-tip"].steps.find(step => step.name === "Validate direct CI dispatch inputs");
  const main = "refs/heads/main";
  const patch = "refs/heads/patch/1.2.3";
  const base = "a".repeat(40);
  const candidate = "b".repeat(40);
  for (const [ref, givenBase, givenCandidate, error] of [
    [main, base, "", undefined],
    [patch, "", candidate, undefined],
    [main, "", "", "Dispatch on main"],
    [main, "not-a-sha", "", "Dispatch on main"],
    [main, candidate, "", "Dispatch on main"],
    [main, base, candidate, "Dispatch on main"],
    [patch, "", "", "Dispatch on patch/X.Y.Z"],
    [patch, base, candidate, "Dispatch on patch/X.Y.Z"],
    [patch, "", base, "The dispatch SHA does not match"],
    ["refs/heads/patch/not-a-version", "", candidate, "Dispatch CI only"],
    ["refs/heads/feature", base, "", "Dispatch CI only"],
    ["refs/tags/patch/1.2.3", "", candidate, "Dispatch CI only"],
  ]) {
    const result = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", run], {
      env: { ...process.env, GITHUB_REF: ref, GITHUB_SHA: candidate, DISPATCH_BASE: givenBase,
        PATCH_SHA: givenCandidate },
      encoding: "utf8", timeout: 5_000,
    });
    assert.ifError(result.error);
    assert.equal(result.status, error ? 1 : 0, result.stdout + result.stderr);
    assert.equal(error ? result.stdout.includes(`::error::${error}`) : result.stdout === "", true,
      result.stdout);
  }
});

test("manual CI dispatch checks main ancestry before the matrix without a full checkout", {
  skip: process.platform === "win32" && "requires Linux Bash and GNU timeout",
}, t => {
  const { cwd, env, write } = fixture(t, { cumulative: false });
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = ci.jobs["main-tip"].steps.find(step => step.name === "Verify the dispatch base is an earlier main ancestor");
  const bin = join(cwd, "bin");
  write("bin/gh", `#!/usr/bin/env bash
set -eu
[[ "$1" == api && "$2" == "repos/example/repo/compare/$DISPATCH_BASE...$GITHUB_SHA?per_page=1" ]]
[[ "$3" == --jq && "$4" == '[.status,.base_commit.sha,.merge_base_commit.sha] | @tsv' ]]
printf '%s\\n' "$FIXTURE_COMPARISON"
exit "$FIXTURE_STATUS"
`);
  execFileSync("chmod", ["+x", join(bin, "gh")]);
  const base = "a".repeat(40);
  const head = "b".repeat(40);
  for (const [given, comparison, result, expected] of [
    [base, `ahead\t${base}\t${base}`, 0, 0],
    [base, `diverged\t${base}\t${"c".repeat(40)}`, 0, 1],
    [base, `behind\t${base}\t${head}`, 0, 1],
    ["0".repeat(40), "", 1, 1],
    [base, `ahead\t${head}\t${base}`, 0, 1],
    [base, `ahead\t${base}\t${head}`, 0, 1],
    [base, `ahead\t${base}\t${base}`, 1, 1],
  ]) {
    const checked = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", run], {
      cwd, env: { ...env, PATH: `${bin}:${env.PATH}`, GITHUB_REPOSITORY: "example/repo", GITHUB_SHA: head,
        DISPATCH_BASE: given, FIXTURE_COMPARISON: comparison, FIXTURE_STATUS: String(result) },
      encoding: "utf8", timeout: 5_000,
    });
    assert.ifError(checked.error);
    assert.equal(checked.status, expected, checked.stderr + checked.stdout);
    assert.equal(checked.stdout, expected ? "::error::Cannot verify base as a commit strictly before the dispatched main commit.\n" : "");
  }
});

test("only direct PRs share a cancellable ref group; an older main run cannot cancel the tip", () => {
  for (const [file, name, isolated] of [["ci.yml", "CI", "ci-run-"], ["catalog.yml", "Catalog Contract", ""],
    ["benchmark-evidence.yml", "Benchmark Evidence", "benchmark-evidence-run-"]]) {
    const { concurrency, on } = parse(readFileSync(new URL(`.github/workflows/${file}`, root), "utf8"));
    const repo = "example/repo";
    function group(event_name, ref, run_id, { caller = file, workflow = name, run_attempt = "1" } = {}) {
      const github = { event_name, ref, run_id, run_attempt, workflow, repository: repo,
        workflow_ref: `${repo}/.github/workflows/${caller}@${ref}` };
      // Evaluate just the syntax these expressions use, like probeRuns below.
      const evaluate = (_, expression) => {
        const js = expression.replaceAll("==", "===").replace(/github\.(\w+)/g, (_, key) => {
          assert.ok(Object.hasOwn(github, key), key);
          return JSON.stringify(github[key]);
        });
        assert.match(js, /^(?:"[\w ./@-]+"|'[\w ./@{}-]+'|startsWith|format|===|&&|\|\||[(),\s])+$/);
        const format = (template, value) => template.replace("{0}", value);
        return Function("startsWith", "format", `return ${js}`)((text, prefix) => text.startsWith(prefix), format);
      };
      const key = concurrency.group.replace(/\$\{\{ (.*?) \}\}/g, evaluate);
      const cancel = evaluate(.../^\$\{\{ (.*?) \}\}$/.exec(concurrency["cancel-in-progress"]));
      return [key, cancel];
    }
    const main = "refs/heads/main";
    const pr = "refs/pull/27/merge";
    assert.deepEqual(on.push, { branches: ["main"] });
    assert.deepEqual(group("push", main, "1"), [`${name}-${isolated}1`, false]);
    assert.deepEqual(group("push", main, "2"), [`${name}-${isolated}2`, false]);
    assert.deepEqual(group("push", main, "1", { run_attempt: "2" }), [`${name}-${isolated}1`, false]);
    assert.deepEqual(group("pull_request", pr, "3"), [`${name}-${pr}`, true]);
    assert.deepEqual(group("pull_request", pr, "3", { run_attempt: "2" }), group("pull_request", pr, "3"));
    assert.ok(Object.hasOwn(on, "workflow_dispatch"));
    assert.deepEqual(group("workflow_dispatch", main, "4"), [`${name}-${isolated}4`, false]);
    assert.equal(Object.hasOwn(on, "workflow_call"), file !== "catalog.yml");
    if (Object.hasOwn(on, "workflow_call")) {
      // Calls report the caller's event and workflow file, even if it has the same display name.
      const call = { caller: "caller.yml" };
      assert.deepEqual(group("push", main, "5", call), [`${name}-${isolated}5`, false]);
      assert.deepEqual(group("pull_request", pr, "6", call), [`${name}-${isolated}6`, false]);
      assert.deepEqual(group("push", "refs/tags/v1.0.0", "7", { caller: "release.yml", workflow: "Release" }), [`Release-${isolated}7`, false]);
    }
  }
});

test("a first direct main push or manual CI dispatch checks admission before heavy work", () => {
  const initial = "github.event_name == 'push' && github.ref == 'refs/heads/main' && github.run_attempt == '1'";
  const read = (file) => parse(readFileSync(new URL(`.github/workflows/${file}`, root), "utf8")).jobs;
  const direct = (file) => ` && github.workflow_ref == format('{0}/.github/workflows/${file}@refs/heads/main', github.repository)`;
  const ci = read("ci.yml");
  assert.equal(ci["main-tip"].if,
    "github.workflow_ref == format('{0}/.github/workflows/ci.yml@{1}', github.repository, github.ref)" +
    ` && ((${initial}) || github.event_name == 'workflow_dispatch')`);
  assert.equal(ci["main-tip"].steps[0].name, "Stop a superseded main push");
  assert.equal(ci["main-tip"].steps[0].if, "github.event_name == 'push'");
  const admit = "(needs.main-tip.result == 'success' || needs.main-tip.result == 'skipped')";
  for (const [name, job] of Object.entries(ci)) {
    if (name === "main-tip" || name === "patch-preflight" || name === "rust-pr-scope") continue;
    assert.ok([job.needs].flat().includes("main-tip"), name);
    const expected = (name === "rust" || name === "browser" ? "always()" : "!cancelled()") + " && " + admit;
    if (name === "rust-checks" || name === "rust-release") {
      assert.equal(job.if.split(" && !(")[0], expected, name);
    } else {
      assert.equal(job.if, expected, name);
    }
  }
  for (const [file, condition] of [["catalog.yml", initial], ["benchmark-evidence.yml", initial + direct("benchmark-evidence.yml")]]) {
    const jobs = read(file);
    const [first] = jobs.scope.steps;
    assert.equal(first.name, "Stop a superseded main push");
    assert.equal(first.if, condition);
    assert.equal(first.run, ci["main-tip"].steps[0].run);
    for (const [name, job] of Object.entries(jobs)) {
      if (name === "scope") continue;
      assert.ok([job.needs].flat().includes("scope"), name);
      let condition = job.if;
      if (file === "benchmark-evidence.yml" && name === "evidence") {
        // Tooling availability is not admission. Only this job bypasses implicit success,
        // and it must still stop on cancellation or a non-successful scope result.
        const admitEvidence = "${{ !cancelled() && needs.scope.result == 'success' && ";
        assert.ok(condition.startsWith(admitEvidence), name);
        condition = condition.slice(admitEvidence.length);
      }
      assert.doesNotMatch(condition, /always\(|failure\(|cancelled\(|success\(/, name);
    }
  }
});

const longGateName = "Run the full HTTP/1.1 differential gate";
const longTestName = "tests::h1_fuzz::own_and_hyper_answer_every_stream_of_a_long_run_alike";
const seedsGateName = "Run the HTTP/1.1 differential gate at more seeds";
const seedsTestName = "tests::h1_fuzz::own_and_hyper_answer_every_stream_alike_at_more_seeds";

function rustWorkflow() {
  return parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8")).jobs;
}

test("required rust includes the long release gate unless verified scope accounts for it", () => {
  const { rust, "rust-release": release } = rustWorkflow();
  assert.ok(rust.needs.includes("rust-release"));
  assert.ok(rust.needs.includes("rust-pr-scope"));
  assert.equal(rust.steps[0].env.RELEASE, "${{ needs.rust-release.result }}");
  assert.equal(rust.steps[0].env.SCOPE, "${{ needs.rust-pr-scope.result }}");
  assert.equal(rust.steps[0].env.DECISION, "${{ needs.rust-pr-scope.outputs.rust }}");
  const jobs = rustWorkflow();
  assert.equal(jobs["rust-pr-scope"].if, "github.event_name == 'pull_request' && " +
    "(startsWith(github.head_ref, 'codex/prose-') || startsWith(github.head_ref, 'codex/bench-input-') " +
    "|| startsWith(github.head_ref, 'codex/request-cost-') || startsWith(github.head_ref, 'codex/catalog-scope-')) && " +
    "github.workflow_ref == format('{0}/.github/workflows/ci.yml@{1}', github.repository, github.ref)");
  const scope = jobs["rust-pr-scope"].steps;
  assert.equal(scope[2].if, "steps.base.outputs.ready == 'true'");
  assert.equal(scope[2].with["node-version-file"], "${{ runner.temp }}/corten-rust-node-version");
  assert.equal(scope[3].if, "steps.base.outputs.ready == 'true'");
  assert.match(scope[3].run, /node "\$RUNNER_TEMP\/corten-rust-scope\.mjs"/);
  for (const lane of [jobs["rust-checks"], release]) {
    assert.ok(lane.needs.includes("rust-pr-scope"));
    assert.match(lane.if, /!\(github.event_name == 'pull_request' && needs.rust-pr-scope.result == 'success' && \(needs.rust-pr-scope.outputs.rust == 'prose-only' \|\| needs.rust-pr-scope.outputs.rust == 'bench-inputs-only'/);
  }
  assert.match(scope[3].run, /request-cost-only\)\s+echo "rust=\$decision" >> "\$GITHUB_OUTPUT"/);
  assert.match(scope[3].run, /prose-only\|bench-inputs-only\|catalog-scope-only\)\s+echo "rust=\$decision" >> "\$GITHUB_OUTPUT"/);
  assert.match(release.if, /\|\| needs\.rust-pr-scope\.outputs\.rust == 'request-cost-only' \|\| needs\.rust-pr-scope\.outputs\.rust == 'catalog-scope-only'\)\)$/);
  assert.match(jobs["rust-checks"].if, /\|\| needs\.rust-pr-scope\.outputs\.rust == 'catalog-scope-only'\)\)$/);
  assert.doesNotMatch(jobs["rust-checks"].if, /request-cost-only/);
  assert.equal(release["continue-on-error"], undefined);
  const index = release.steps.findIndex(step => step.name === longGateName);
  assert.ok(index > 0);
  assert.equal(release.steps[index - 1].run, "cargo test --locked --release --workspace --all-features");
  const step = release.steps[index];
  assert.equal(step.if, undefined);
  assert.equal(step["continue-on-error"], undefined);
  assert.equal(step.shell, "bash");
  for (const word of [longTestName, "--exact", "--ignored"]) {
    assert.ok(step.run.split(/\s+/).includes(word), word);
  }
});

test("the required Rust check accepts only the skipped lanes accounted for by verified PR reuse", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, () => {
  const { rust } = rustWorkflow();
  for (const [EVENT, SCOPE, DECISION, CHECKS, RELEASE, status] of [
    ["pull_request", "success", "bench-inputs-only", "skipped", "skipped", 0],
    ["pull_request", "success", "prose-only", "skipped", "skipped", 0],
    ["pull_request", "success", "bench-inputs-only", "skipped", "failure", 1],
    ["pull_request", "success", "bench-inputs-only", "success", "skipped", 1],
    ["pull_request", "failure", "bench-inputs-only", "skipped", "skipped", 1],
    ["pull_request", "success", "run", "skipped", "skipped", 1],
    ["pull_request", "success", "run", "success", "success", 0],
    ["push", "success", "bench-inputs-only", "skipped", "skipped", 1],
    ["pull_request", "success", "catalog-scope-only", "skipped", "skipped", 0],
    ["pull_request", "success", "catalog-scope-only", "success", "skipped", 1],
    ["pull_request", "success", "catalog-scope-only", "skipped", "failure", 1],
    ["pull_request", "failure", "catalog-scope-only", "skipped", "skipped", 1],
    ["push", "success", "catalog-scope-only", "skipped", "skipped", 1],
    ["pull_request", "success", "request-cost-only", "success", "skipped", 0],
    ["pull_request", "success", "request-cost-only", "skipped", "skipped", 1],
    ["pull_request", "success", "request-cost-only", "success", "failure", 1],
    ["pull_request", "success", "request-cost-only", "success", "cancelled", 1],
    ["pull_request", "failure", "request-cost-only", "success", "skipped", 1],
    ["push", "success", "request-cost-only", "success", "skipped", 1],
    ["workflow_dispatch", "success", "request-cost-only", "success", "skipped", 1],
  ]) {
    const run = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", rust.steps[0].run], {
      env: { ...process.env, EVENT, SCOPE, DECISION, CHECKS, RELEASE }, encoding: "utf8", timeout: 10_000,
    });
    assert.equal(run.status, status, run.error ?? `${EVENT}:${SCOPE}:${DECISION}:${CHECKS}:${RELEASE}: ${run.stdout}${run.stderr}`);
  }
});

test("the long release gate fails closed on missing tests, missing reports and Cargo failures", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, t => {
  const dir = mkdtempSync(join(tmpdir(), "corten-h1-long-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  writeFileSync(join(dir, "cargo"), `#!/bin/bash
for name in H1_FUZZ_ONLY H1_FUZZ_SEED H1_FUZZ_STREAMS; do
  if [[ -v $name ]]; then
    printf 'Cargo inherited %s\\n' "$name" >&2
    exit 97
  fi
done
if [[ -v CALLS ]]; then
  printf '%s\\n' "$*" >> "$CALLS"
fi
# The run without --all-features answers with DEFAULT_* where a case sets them.
if [[ " $* " != *" --all-features "* ]]; then
  SUMMARY=\${DEFAULT_SUMMARY-$SUMMARY} REPORT=\${DEFAULT_REPORT-$REPORT} STATUS=\${DEFAULT_STATUS-$STATUS}
fi
printf '%s\\n' "$SUMMARY" "$REPORT"
exit "$STATUS"
`, { mode: 0o755 });
  const { rust, "rust-release": release } = rustWorkflow();
  const gate = release.steps.find(step => step.name === longGateName);
  const run = (/** @type {string} */ script, /** @type {NodeJS.ProcessEnv} */ env) =>
    spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", script], {
      env: { ...process.env, ...env }, encoding: "utf8", timeout: 10_000,
    });
  const pass = "test result: ok. 1 passed; 0 failed; 0 ignored;";
  const report = "H1 FUZZ seed=20261124 streams=252454";
  for (const [SUMMARY, REPORT, STATUS, want] of /** @type {[string, string, string, number][]} */ ([
    [pass, report, "0", 0],
    ["test result: ok. 0 passed; 0 failed; 0 ignored;", report, "0", 1],
    ["test result: ok. 0 passed; 0 failed; 1 ignored;", report, "0", 1],
    [`${pass}\n${pass}`, report, "0", 1],
    [pass, "not a gate report", "0", 1],
    [pass, report, "101", 101],
  ])) {
    const result = run(gate.run, {
      PATH: `${dir}:${process.env.PATH}`, RUNNER_TEMP: dir, SUMMARY, REPORT, STATUS,
      H1_FUZZ_ONLY: "0", H1_FUZZ_SEED: "1", H1_FUZZ_STREAMS: "1",
    });
    assert.equal(result.status, want, result.error ?? result.stdout + result.stderr);
  }
  // The totals are pinned for each feature set, so the step runs the gate twice: in the release
  // suite's all-feature build, then corten-run alone with its default features, and either run
  // failing, or missing its test or report, fails the step.
  const calls = join(dir, "calls");
  const passing = run(gate.run, {
    PATH: `${dir}:${process.env.PATH}`, RUNNER_TEMP: dir, CALLS: calls, SUMMARY: pass, REPORT: report, STATUS: "0",
  });
  assert.equal(passing.status, 0, passing.error ?? passing.stdout + passing.stderr);
  const invoked = readFileSync(calls, "utf8").trim().split("\n").map(line => line.split(" "));
  assert.equal(invoked.length, 2, JSON.stringify(invoked));
  for (const args of invoked) {
    for (const word of ["test", "--locked", "--release", "--lib", longTestName, "--exact", "--ignored"]) {
      assert.ok(args.includes(word), `${word} in ${args.join(" ")}`);
    }
  }
  assert.ok(invoked[0].includes("--workspace") && invoked[0].includes("--all-features"), invoked[0].join(" "));
  assert.ok(invoked[1].includes("-p") && invoked[1].includes("corten-run"), invoked[1].join(" "));
  assert.ok(!invoked[1].includes("--all-features") && !invoked[1].includes("--workspace"), invoked[1].join(" "));
  for (const [DEFAULT_SUMMARY, DEFAULT_REPORT, DEFAULT_STATUS, want] of /** @type {[string, string, string, number][]} */ ([
    ["test result: ok. 0 passed; 0 failed; 1 ignored;", report, "0", 1],
    [pass, "not a gate report", "0", 1],
    [pass, "H1 FUZZ seed=1 streams=252454", "0", 1],
    [pass, `${report}\n${report}`, "0", 1],
    [pass, report, "101", 101],
  ])) {
    const result = run(gate.run, {
      PATH: `${dir}:${process.env.PATH}`, RUNNER_TEMP: dir, SUMMARY: pass, REPORT: report, STATUS: "0",
      DEFAULT_SUMMARY, DEFAULT_REPORT, DEFAULT_STATUS,
    });
    assert.equal(result.status, want, result.error ?? `${DEFAULT_SUMMARY} ${DEFAULT_REPORT}: ${result.stdout}${result.stderr}`);
  }
  for (const EVENT of ["pull_request", "push", "workflow_dispatch"]) {
    for (const SCOPE of ["success", "failure", "cancelled", "skipped"]) {
      for (const [CHECKS, RELEASE] of [["success", "success"], ["success", "failure"], ["skipped", "skipped"],
        ["skipped", "success"], ["cancelled", "skipped"]]) {
        for (const DECISION of ["", "prose-only"]) {
          const env = { EVENT, SCOPE, DECISION, CHECKS, RELEASE };
          const reuse = EVENT === "pull_request" && SCOPE === "success" && DECISION === "prose-only";
          const expected = reuse ? CHECKS === "skipped" && RELEASE === "skipped" : CHECKS === "success" && RELEASE === "success";
          assert.equal(run(rust.steps[0].run, env).status, expected ? 0 : 1, JSON.stringify(env));
        }
      }
    }
  }
  // The gate at more seeds, behind the long one, requires one report for each of its nine seeds,
  // each seed once and of the streams the test sends at each, as h1_fuzz.rs declares them.
  const fuzz = readFileSync(new URL("crates/corten/src/tests/h1_fuzz.rs", root), "utf8");
  const declared = /const MORE_SEEDS: \[u64; 9\] = \[([^\]]+)\];/.exec(fuzz);
  const atEach = /const AT_MORE_SEEDS: usize = ([\d_]+);/.exec(fuzz);
  assert.ok(declared && atEach, "MORE_SEEDS and AT_MORE_SEEDS in h1_fuzz.rs");
  const moreSeeds = declared[1].split(",").map(seed => seed.trim().replaceAll("_", "")).filter(Boolean);
  const streams = atEach[1].replaceAll("_", "");
  assert.equal(moreSeeds.length, 9);
  const seedsIndex = release.steps.findIndex(step => step.name === seedsGateName);
  assert.equal(seedsIndex, release.steps.indexOf(gate) + 1);
  const seeds = release.steps[seedsIndex];
  assert.equal(seeds.if, undefined);
  assert.equal(seeds["continue-on-error"], undefined);
  assert.equal(seeds.shell, "bash");
  for (const word of [seedsTestName, "--exact", "--ignored"]) {
    assert.ok(seeds.run.split(/\s+/).includes(word), word);
  }
  assert.ok(seeds.run.includes(`printf '%s ${streams}\\n' ${moreSeeds.join(" ")} | sort`), "the step's seeds");
  const reports = (/** @type {string[]} */ seeds, count = streams) =>
    seeds.map(seed => `H1 FUZZ seed=${seed} streams=${count} same=6980 listed=20 failed=0`).join("\n");
  const all = reports(moreSeeds);
  for (const [SUMMARY, REPORT, STATUS, want] of /** @type {[string, string, string, number][]} */ ([
    [pass, all, "0", 0],
    [pass, reports([...moreSeeds].reverse()), "0", 0],
    [pass, reports(moreSeeds.slice(1)), "0", 1],
    [pass, `${all}\n${reports(["4"])}`, "0", 1],
    [pass, reports(moreSeeds.map(() => "1")), "0", 1],
    [pass, reports([...moreSeeds.slice(1), "2"]), "0", 1],
    [pass, reports([...moreSeeds.slice(1), "4"]), "0", 1],
    [pass, reports(moreSeeds, String(Number(streams) - 1)), "0", 1],
    [pass, `${reports(moreSeeds.slice(1))}\n${reports(["1"], `${streams}0`)}`, "0", 1],
    ["test result: ok. 0 passed; 0 failed; 1 ignored;", all, "0", 1],
    [`${pass}\n${pass}`, all, "0", 1],
    [pass, all, "101", 101],
  ])) {
    const result = run(seeds.run, {
      PATH: `${dir}:${process.env.PATH}`, RUNNER_TEMP: dir, SUMMARY, REPORT, STATUS,
      H1_FUZZ_ONLY: "0", H1_FUZZ_SEED: "1", H1_FUZZ_STREAMS: "1",
    });
    assert.equal(result.status, want, result.error ?? result.stdout + result.stderr);
  }
});

const layoutStepName = "Report staged request future sizes";

test("the layout report reuses the required release library harness", () => {
  const steps = rustWorkflow()["rust-release"].steps;
  const index = steps.findIndex(step => step.name === layoutStepName);
  assert.ok(index > steps.findIndex(step => step.name === longGateName) && index > 0);
  const step = steps[index];
  assert.equal(step.if, undefined);
  assert.equal(step["continue-on-error"], undefined);
  assert.equal(step.env.PR_HEAD, '${{ github.event.pull_request.head.sha }}');
  assert.match(step.run, /cargo test --locked --release --workspace --all-features --lib -- \\\n\s+router::tests::staged_page_future_sizes --exact --nocapture --format terse/);
});

test("the layout summary binds one passing size report to the checked tree", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, t => {
  const { cwd, env, git, write, commit } = fixture(t);
  write("checked");
  const checked = commit();
  const tree = git("rev-parse", "HEAD^{tree}").trim();
  const pr = "ab".repeat(20);
  assert.notEqual(pr, checked);
  writeFileSync(join(cwd, "cargo"), '#!/bin/bash\nprintf "%s\\n" "$REPORT" "$RESULT" >&2\nexit "$STATUS"\n', { mode: 0o755 });
  writeFileSync(join(cwd, "rustc"), '#!/bin/bash\nprintf "%s\\n" "rustc mocked" "host: x86_64-unknown-linux-gnu"\n', { mode: 0o755 });
  const step = rustWorkflow()["rust-release"].steps.find(step => step.name === layoutStepName);
  const pass = "test result: ok. 1 passed; 0 failed; 0 ignored;";
  const report = "stage future: 2280 bytes; handler future: 760 bytes; request: 240 bytes";
  const summary = join(cwd, "summary.md");
  for (const [RESULT, REPORT, STATUS, PR_HEAD, want] of /** @type {[string, string, string, string, number][]} */ ([
    [pass, report, "0", pr, 0],
    [pass, report, "0", "", 0],
    ["test result: ok. 0 passed; 0 failed; 0 ignored;", report, "0", pr, 1],
    [`${pass}\n${pass}`, report, "0", pr, 1],
    [pass, `${report}\n${report}`, "0", pr, 1],
    [pass, report.replace("2280", "unknown"), "0", pr, 1],
    [pass, report, "101", pr, 101],
  ])) {
    writeFileSync(summary, "");
    const result = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", step.run], {
      cwd, env: { ...env, PATH: `${cwd}:${process.env.PATH}`, RUNNER_TEMP: cwd,
        GITHUB_STEP_SUMMARY: summary, REPORT, RESULT, STATUS, PR_HEAD },
      encoding: "utf8", timeout: 10_000,
    });
    assert.equal(result.status, want, result.error ?? result.stdout + result.stderr);
    const saved = readFileSync(summary, "utf8");
    if (want !== 0) {
      assert.equal(saved, "");
      continue;
    }
    for (const value of [report, checked, tree, "rustc mocked", "x86_64-unknown-linux-gnu", "--all-features"]) {
      assert.ok(saved.includes(value), value);
    }
    assert.equal(saved.includes(pr), PR_HEAD !== "");
  }
});

test("the main-tip Bash step checks the newer push and stops the older push even if it arrives last", {
  skip: process.platform === "win32" && "requires Linux Bash and GNU timeout",
}, t => {
  const { cwd, env, git, write, commit } = fixture(t);
  write("older");
  const older = commit();
  write("newer");
  const newer = commit();
  const server = join(cwd, "server");
  mkdirSync(join(server, "example"), { recursive: true });
  git("clone", "--quiet", "--bare", cwd, join(server, "example", "repo.git"));
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = ci.jobs["main-tip"].steps[0];
  for (const [GITHUB_SHA, GITHUB_REPOSITORY, status, message] of [
    [newer, "example/repo", 0, /^$/],
    [older, "example/repo", 1, /::notice::Main has moved/],
    [newer, "example/unavailable", 0, /::warning::Could not read the live main tip/],
  ]) {
    const result = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", run], {
      cwd, env: { ...env, GITHUB_SERVER_URL: pathToFileURL(server).href, GITHUB_REPOSITORY, GITHUB_SHA },
      encoding: "utf8", timeout: 25_000,
    });
    assert.equal(result.status, status, result.error ?? result.stderr);
    assert.match(result.stdout, message);
  }
});

test("CI dispatch validates its explicit main ancestor and checks the whole patch, like a new release tag", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, t => {
  const { cwd, env, git, write, commit } = fixture(t);
  const ancestor = commit();
  write("on-main");
  const head = commit();
  git("tag", "-a", "tip", "-m", "tip", head);
  const tipTag = git("rev-parse", "refs/tags/tip");
  git("switch", "--quiet", "--detach", ancestor);
  write("off-main");
  const unrelated = commit();
  git("switch", "--quiet", "main");
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = ci.jobs.smoke.steps.find(step => step.name === "The bench size check's base");
  const zero = "0".repeat(40);
  for (const [event, ref, base, expected, admission = "success"] of [
    ["workflow_dispatch", "refs/heads/main", ancestor, ancestor],
    ["workflow_dispatch", "refs/heads/main", unrelated],
    ["workflow_dispatch", "refs/heads/main", head],
    ["workflow_dispatch", "refs/heads/main", tipTag],
    ["workflow_dispatch", "refs/heads/main", "not-a-sha"],
    ["workflow_dispatch", "refs/heads/main", ""],
    ["workflow_dispatch", "refs/tags/main", ancestor],
    ["workflow_dispatch", "refs/heads/other", ancestor],
    ["workflow_dispatch", "refs/heads/patch/1.2.3", "", zero],
    ["workflow_dispatch", "refs/heads/patch/1.2.3", "", undefined, "skipped"],
    ["workflow_dispatch", "refs/heads/patch/1.2.3", ancestor],
    ["push", "refs/tags/v1.0.0", zero, zero],
  ]) {
    const output = join(cwd, "github-env");
    write("github-env", "");
    const result = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", run], {
      cwd, env: { ...env, GITHUB_ENV: output, GITHUB_EVENT_NAME: event, GITHUB_REF: ref,
        GITHUB_SHA: head, DISPATCH_BASE: base, DISPATCH_ADMISSION: admission, PUSH_BEFORE: base },
      encoding: "utf8", timeout: 25_000,
    });
    assert.equal(result.status, expected ? 0 : 1, result.error ?? result.stderr);
    assert.equal(readFileSync(output, "utf8"), expected ? `CORTEN_BENCH_SIZE_BASE=${expected}\n` : "");
  }
});

test("patch preflight refuses a wrong checkout, stale event or patch ref that moves between checks", {
  skip: process.platform === "win32" && "requires Linux Bash and GNU timeout",
}, t => {
  const { cwd, env, git, write, commit } = fixture(t);
  const base = commit();
  write("candidate");
  const candidate = commit();
  const ref = "refs/heads/patch/1.2.3";
  git("branch", "patch/1.2.3", candidate);
  const server = join(cwd, "server");
  mkdirSync(join(server, "example"), { recursive: true });
  const remote = join(server, "example", "repo.git");
  git("clone", "--quiet", "--bare", cwd, remote);
  const script = fileURLToPath(new URL("scripts/ci-patch-tip.sh", root));
  const run = (/** @type {NodeJS.ProcessEnv} */ overrides = {}) => spawnSync("bash", [script], {
    cwd,
    env: { ...env, PATCH_SHA: candidate, GITHUB_SHA: candidate, GITHUB_REF: ref,
      GITHUB_SERVER_URL: pathToFileURL(server).href, GITHUB_REPOSITORY: "example/repo", ...overrides },
    encoding: "utf8", timeout: 25_000,
  });
  const check = (/** @type {NodeJS.ProcessEnv} */ overrides, /** @type {number} */ status, /** @type {RegExp} */ message) => {
    const result = run(overrides);
    assert.equal(result.status, status, result.error ?? result.stdout + result.stderr);
    assert.match(result.stdout, message);
  };
  check({}, 0, new RegExp(`patch/1\\.2\\.3 at ${candidate}`));
  check({ PATCH_SHA: "" }, 1, /full commit SHA/);
  check({ GITHUB_REF: "refs/tags/patch/1.2.3" }, 1, /patch\/X\.Y\.Z branch/);
  check({ GITHUB_SHA: base }, 1, /dispatch SHA/);
  check({ GITHUB_REPOSITORY: "example/missing" }, 1, /read the live patch tip/);
  git("switch", "--quiet", "--detach", base);
  check({}, 1, /checkout does not match/);
  git("switch", "--quiet", "--detach", candidate);
  git("--git-dir", remote, "update-ref", ref, base, candidate);
  check({}, 1, /patch branch moved/);
});

async function localImports(entries, cwd = fileURLToPath(root)) {
  const { metafile } = await build({
    absWorkingDir: cwd, entryPoints: entries.flatMap(pattern => {
      const files = globSync(pattern, { cwd });
      assert.ok(files.length > 0, "no entry points for " + pattern);
      return files;
    }), bundle: true, platform: "node", format: "esm", packages: "external", write: false,
    // Keep the install path used by the checkout even when it links to a shared install.
    preserveSymlinks: true, outdir: "unused", metafile: true, logLevel: "silent",
  });
  // The bench package's installed files are its lock's, which must select the harness itself.
  return [...new Set(Object.keys(metafile.inputs).filter(path => !path.startsWith("node_modules/"))
    .map(path => path.startsWith("bench/node_modules/") ? "bench/package-lock.json" : path))];
}

test("linked installs leave the bench lock and repository inputs in scope", async (t) => {
  const temp = mkdtempSync(join(tmpdir(), "corten-scope-imports-"));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const cwd = join(temp, "checkout");
  mkdirSync(join(cwd, "bench"), { recursive: true });
  for (const [logical, target] of [["node_modules", "root-install"], ["bench/node_modules", "bench-install"]]) {
    const install = join(temp, target);
    mkdirSync(install);
    writeFileSync(join(install, "dep.mjs"), "export {};\n");
    symlinkSync(install, join(cwd, logical), process.platform === "win32" ? "junction" : "dir");
  }
  writeFileSync(join(cwd, "node_modules-helper.mjs"), "export {};\n");
  writeFileSync(join(cwd, "entry.mjs"), 'import "./node_modules/dep.mjs"; import "./bench/node_modules/dep.mjs"; import "./node_modules-helper.mjs";\n');
  assert.deepEqual((await localImports(["entry.mjs"], cwd)).sort(), ["bench/package-lock.json", "entry.mjs", "node_modules-helper.mjs"]);
});

test("Browser DOM verifier changes retain their Next.js parity consumer without rebuilding other peers", () => {
  const verifier = "bench/fullstack-browser/native-browser-dom.mjs";
  const browserOnly = ["bench/fullstack-browser/native-responses.test.mjs", "bench/fullstack-browser/README.md"];
  assert.deepEqual(selectScope(allApps, [verifier]), { apps: ["corten", "nextjs"], json: true });
  for (const path of browserOnly) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: ["corten"], json: true }, path);
  }
  for (const path of [verifier, ...browserOnly]) {
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectKernel([path]), true, path);
  }
  const laravel = [
    "bench/fullstack/apps/laravel/composer.lock", "bench/live/apps/laravel/composer.lock",
    "bench/fullstack/README.md", "bench/fullstack/server-refresh.md", verifier, ...browserOnly,
  ];
  assert.equal(allApps.filter(app => ["corten", "nextjs", "laravel"].includes(app)).length, 3);
  const expected = { apps: allApps.filter(app => ["corten", "nextjs", "laravel"].includes(app)), json: true };
  for (const paths of [laravel, laravel.toReversed()]) {
    assert.deepEqual(selectScope(allApps, paths), expected);
    for (const shared of [`${verifier}.bak`, "bench/fullstack-browser/native-responses.mjs", "bench/fullstack-browser/run.mjs"]) {
      assert.deepEqual(selectScope(allApps, [...paths, shared]), { apps: allApps, json: true }, shared);
    }
  }
});

test("Browser lifecycle fixture and guide keep Evidence without all Catalog adapter builds", () => {
  const fixture = "bench/fullstack-browser/lifecycle-proof.test.mjs";
  const guide = "bench/fullstack-browser/LIFECYCLE.md";
  assert.ok(packageScripts["check:groups:evidence:browser"].split(/\s+/).includes(fixture));
  for (const paths of [[fixture], [guide], [fixture, guide]]) {
    assert.deepEqual(selectScope(allApps, paths), { apps: ["corten"], json: true }, paths.join(", "));
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
  }
  for (const neighbor of ["bench/fullstack-browser/lifecycle.mjs", fixture + ".bak"]) {
    assert.deepEqual(selectScope(allApps, [fixture, guide, neighbor]), { apps: allApps, json: true }, neighbor);
  }
});

test("every local module used by the Catalog harness starts the harness", async () => {
  const patterns = workflow.jobs.harness.steps.flatMap(({ name, run }) => {
    // Playwright's image takes its tag from package.json, which is shared tooling.
    if (!run || name === "Playwright's image" || run.startsWith("npm ci ") || run.startsWith("npm --prefix bench ci ")) return [];
    // The mirror shell entry and its sudo environment are checked below; trace its Node module.
    if (run.includes("scripts/ci-docker-hub-mirror.sh")) return ["scripts/ci-docker-hub-mirror.mjs"];
    // A browser check runs the same command in that image.
    const local = run.replace(/^\$\{PLAYWRIGHT(?:_WITH_DOCKER)?:\?\} /, "");
    const command = local === "npm run check:marketplace" ? packageScripts["check:marketplace"] : local;
    assert.match(command, /^node (?:--test )?bench\//, "trace new harness commands here");
    return command.replace(/^node (?:--test )?/, "").split(" ");
  });
  for (const input of await localImports(patterns)) {
    const { apps, json } = selectScope(allApps, [input]);
    assert.ok(apps.length > 0 || json, "harness input not selected: " + input);
  }
  assert.ok(selectScope(allApps, ["package.json"]).apps.length > 0, "Playwright's image tag input not selected");
});

test("Catalog configures its hosted Docker Hub mirror before the browser container uses the runner daemon", () => {
  const { harness } = workflow.jobs;
  const shell = "scripts/ci-docker-hub-mirror.sh";
  const setups = harness.steps.filter(({ run }) => run?.includes(shell));
  assert.equal(setups.length, 1, "the harness needs one mirror setup");
  const [setup] = setups;
  assert.equal(setup.run, `sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" CI="$CI" /bin/bash ${shell} "$(command -v node)"`);
  assert.equal(setup["continue-on-error"], undefined);
  assert.equal(setup.if, undefined);
  const steps = harness.steps;
  const node = steps.findIndex(({ uses }) => uses?.startsWith("actions/setup-node@"));
  const image = steps.findIndex(({ name }) => name === "Playwright's image");
  assert.ok(node >= 0 && node < steps.indexOf(setup) && steps.indexOf(setup) < image);
  assert.match(steps[image].run, /(?:^|\s)-v \/var\/run\/docker\.sock:\/var\/run\/docker\.sock(?:\s|$)/);
  for (const path of [shell, "scripts/ci-docker-hub-mirror.mjs"]) {
    assert.deepEqual(selectScope(allApps, [path]), { apps: ["corten"], json: false }, path);
    assert.equal(selectKernel([path]), true, path);
  }
});

test("Catalog jobs whose replay parses bindings install the bench package's classic compiler", () => {
  for (const job of ["harness", "json-harness"]) {
    const runs = workflow.jobs[job].steps.map(({ run }) => run);
    const install = runs.indexOf("npm --prefix bench ci --no-audit --no-fund");
    assert.ok(install > runs.indexOf("npm ci --no-audit --no-fund") && runs.indexOf("npm ci --no-audit --no-fund") >= 0, job);
    assert.ok(runs.slice(install + 1).some((run) => run?.startsWith("node ") || run?.startsWith("npm run ")), job);
  }
});

function parityEntries(app) {
  return [...new Set(workflow.jobs.parity.steps.flatMap(({ if: condition, run, "working-directory": directory }) => {
    if (!run) return [];
    const command = run.replaceAll("${{ matrix.app }}", app);
    const entries = directory
      ? [...command.matchAll(/^[ \t]*(?:node[ \t]+([^\r\n]*)|npm exec --call 'node[ \t]+([^'\r\n]*)'[ \t]*$)/gm)]
        .flatMap(([, direct, throughNpm]) => [...(direct ?? throughNpm).matchAll(/(?:^|\s)([\w./-]+\.mjs)(?=\s|$)/g)]
          .map(([, path]) => posix.join(directory.replaceAll("${{ matrix.app }}", app), path)))
      : [...command.matchAll(/(?:^|\s)(bench\/[^\s]+\.mjs)(?=\s|$)/g)].map(([, path]) => path);
    if (!entries.length || !condition) return entries;
    // A diagnostic that also runs after an earlier step failed: its app selection is the same.
    const selection = /^always\(\) && (matrix\.app == '[^']+') && \((?:steps\.[\w-]+\.outcome == '(?:success|failure)'(?: \|\| )?)+\)$/.exec(condition)?.[1] ?? condition;
    const single = /^matrix\.app (==|!=) '([^']+)'$/.exec(selection);
    if (single) return (single[1] === "==") === (single[2] === app) ? entries : [];
    const multiple = /^contains\(fromJSON\('([^']+)'\), matrix\.app\)$/.exec(selection);
    assert.ok(multiple, "trace new parity condition: " + condition);
    return JSON.parse(multiple[1]).includes(app) ? entries : [];
  }))];
}

test("every local module used by Catalog parity selects each consuming matrix app", async () => {
  const nextApp = "bench/fullstack/apps/nextjs/";
  assert.ok(parityEntries("nextjs").includes(nextApp + "production.test.mjs"),
    "trace the app-relative test that imports the Browser DOM verifier");
  const missing = [];
  for (const app of allApps) {
    const entries = parityEntries(app);
    assert.ok(entries.length > 0, "no parity entries for " + app);
    // The Next.js test executes these as child entry points rather than importing them.
    if (app === "nextjs") entries.push(nextApp + "server.mjs", nextApp + "production-fixture-upstream.mjs");
    for (const input of await localImports(entries)) {
      if (!selectScope(allApps, [input]).apps.includes(app)) missing.push(`${app}: ${input}`);
    }
  }
  assert.deepEqual(missing, [], "unselected Catalog parity inputs");
});

// The probe step's condition, for one matrix app and gate outcome. Only the expression's own
// operators and these three operands are allowed; anything new must be traced here.
function probeRuns(condition, app, gate) {
  const js = condition.replaceAll("always()", "true").replaceAll("matrix.app", JSON.stringify(app))
    .replaceAll("steps.marketplace.outcome", JSON.stringify(gate)).replaceAll("==", "===");
  assert.match(js, /^(?:true|"[\w-]+"|'[\w-]+'|===|&&|\|\||[()\s])+$/, "trace new probe condition: " + condition);
  return Function(`return ${js}`)();
}

function probeStep() {
  const steps = workflow.jobs.parity.steps;
  const gate = steps.findIndex((step) => step.id === "marketplace");
  const probe = steps.findIndex((step) => step.run?.includes("bench/marketplace/alert-probe-run.mjs"));
  const upload = steps.findIndex((step) => step.uses?.startsWith("actions/upload-artifact"));
  // The results directory, named once in the script and passed to the runner as "$results".
  const results = /^\s*results=(\S+)$/m.exec(steps[probe].run)?.[1] ?? /alert-probe-run\.mjs \S+ \d+ (\S+)/.exec(steps[probe].run)?.[1];
  return { steps, gate, probe, upload, results, ...steps[probe] };
}

test("the React Router alert probe diagnoses a failed gate without hiding it, and ends inside its step", () => {
  const { steps, gate, probe, upload, results, if: condition, run, env, "timeout-minutes": minutes } = probeStep();
  assert.ok(gate >= 0 && gate < probe && probe < upload);
  // A failed gate fails the job. Only these optional cache transport/setup steps may
  // fail without failing the job; cache verification and all parity gates are strict.
  assert.equal(workflow.jobs.parity["continue-on-error"], undefined);
  assert.deepEqual(steps.filter(step => step["continue-on-error"] !== undefined)
    .map(step => [step.id, step["continue-on-error"]]), ["leptos-tools", "leptos-download", "leptos-builder",
    "leptos-seed", "leptos-export", "leptos-upload"].map(id => [id, true]));
  // It runs for React Router after the gate passed or failed, and not after cancellation or a skip.
  for (const app of allApps) for (const outcome of ["success", "failure", "cancelled", "skipped"])
    assert.equal(probeRuns(condition, app, outcome), app === "react-router" && ["success", "failure"].includes(outcome), `${app} ${outcome}`);
  // The only way past it without the probe is a gate that failed before building the image; how the
  // step tells that apart from a failed image check is run below.
  assert.equal(env.GATE, "${{ steps.marketplace.outcome }}");
  // Its receipts and diagnostics upload whatever the outcome.
  const node = run.trim().split("\n").at(-1).trim();
  assert.match(node, /^node bench\/marketplace\/alert-probe-run\.mjs cb-marketplace-react-router \d+ "\$results" /);
  assert.ok(results);
  assert.equal(steps[upload].if, "always()");
  assert.ok(steps[upload].with.path.split("\n").includes(`${results}/`));
  // The image check is bounded (its timeout plus the kill grace), and with Node's own deadline and
  // half a minute for Node to start and exit, ends inside the step timeout. The deadline is longer
  // than the cleanup it reserves plus one source's budget.
  const deadline = Number(/--deadline (\d+)/.exec(node)?.[1]), budget = Number(/--budget (\d+)/.exec(node)?.[1]);
  const [, kill, limit] = /\btimeout -k (\d+) (\d+) docker image inspect\b/.exec(run) ?? [];
  const check = Number(kill) + Number(limit);
  assert.ok(check > 0, "the image check must be bounded by timeout -k");
  assert.ok(check + deadline + 30 <= minutes * 60, `the ${check} s image check and --deadline ${deadline} must leave half a minute of the ${minutes}-minute step timeout`);
  assert.ok(deadline > teardownReserve + budget, `--deadline ${deadline} must leave the cleanup reserve and one probe budget`);
});

// The step's script under bash as Actions runs it (`bash -e`), with stub `docker` and `node` on
// PATH: bash itself off Windows, WSL's bash on Windows when it is installed.
function stepShell() {
  const wsl = process.platform === "win32";
  const present = wsl ? spawnSync("wsl.exe", ["-e", "bash", "-c", "true"], { timeout: 30_000 }) : spawnSync("bash", ["-c", "true"]);
  if (present.status !== 0) return null;
  const path = wsl ? (p) => p.replace(/^([A-Za-z]):[\\/]/, (_, drive) => `/mnt/${drive.toLowerCase()}/`).replaceAll("\\", "/") : (p) => p;
  return (script, results, { gate, docker }) => {
    const dir = mkdtempSync(join(tmpdir(), "probe-step-"));
    try {
      const bin = join(dir, "bin");
      mkdirSync(bin);
      writeFileSync(join(bin, "docker"), [
        "#!/bin/sh", 'echo "docker $*" >> calls.log', 'echo preflight-canary.example', 'echo PREFLIGHTSECOND >&2', 'case "$FAKE_DOCKER" in',
        "  present) echo sha256:0123 ;;",
        '  absent) echo "Error response from daemon: No such image: cb-marketplace-react-router:latest" >&2; exit 1 ;;',
        '  error) echo "Error response from daemon: Bad Gateway" >&2; exit 1 ;;',
        "  hang) exec sleep 30 ;;", "esac", ""].join("\n"), { mode: 0o755 });
      writeFileSync(join(bin, "node"), '#!/bin/sh\necho "node $*" >> calls.log\n', { mode: 0o755 });
      writeFileSync(join(dir, "step.sh"), script);
      const command = ["env", "-i", `PATH=${path(bin)}:/usr/bin:/bin`, `GATE=${gate}`, `FAKE_DOCKER=${docker}`, "bash", "-e", path(join(dir, "step.sh"))];
      const started = Date.now();
      const run = spawnSync(wsl ? "wsl.exe" : command[0], wsl ? ["-e", ...command] : command.slice(1), { cwd: dir, encoding: "utf8", timeout: 60_000 });
      const read = (file) => { try { return readFileSync(join(dir, file), "utf8"); } catch { return null; } };
      return { status: run.status, output: run.stdout + run.stderr, ms: Date.now() - started,
        calls: (read("calls.log") ?? "").split("\n").filter(Boolean), preflight: read(join(results, "preflight.log")) };
    // WSL can hold the directory for a moment after its bash exits.
    } finally { rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); }
  };
}
const shell = stepShell();

test("the probe step skips only an image the failed gate did not build, and fails on a failed or stalled image check", { skip: !shell && "no bash to run the step" }, () => {
  const { run, results } = probeStep();
  // The stalled check runs with a one-second bound in place of the step's, which the test above reads.
  const short = run.replace(/\btimeout -k \d+ \d+ docker/, "timeout -k 1 1 docker");
  for (const [gate, docker, status, commands, preflight] of [
    ["success", "error", 0, ["node"], null],
    ["failure", "present", 0, ["docker", "node"], null],
    ["failure", "absent", 0, ["docker"], null],
    ["failure", "error", 1, ["docker"], 1],
    ["failure", "hang", 1, ["docker"], 124],
  ]) {
    const outcome = shell(docker === "hang" ? short : run, results, { gate, docker });
    const what = `gate ${gate}, image check ${docker}: ${outcome.output}`;
    assert.equal(outcome.status, status, what);
    assert.deepEqual(outcome.calls.map((call) => call.split(" ")[0]), commands, what);
    if (commands.includes("node")) assert.match(outcome.calls.at(-1), new RegExp(` ${results} .*--deadline \\d+$`), what);
    if (preflight) assert.equal(outcome.preflight, `docker image inspect cb-marketplace-react-router: exit ${preflight} (124 is a timeout)\n`, what);
    else assert.equal(outcome.preflight, null, what);
    assert.doesNotMatch([outcome.output, outcome.preflight].join("\n"), /preflight-canary|PREFLIGHTSECOND|Bad Gateway/);
    if (docker === "hang") assert.ok(outcome.ms < 20_000, `the stalled check ended after ${outcome.ms} ms`);
  }
});

test("Evidence covers every real source-custody root and its descendants", () => {
  for (const path of sourceRoots) {
    assert.equal(selectEvidence([path]), true, path);
    assert.equal(selectEvidence([path + "/new file"]), true, path);
  }
  for (const path of [".github/workflows/benchmark-evidence.yml", ".gitattributes", "docs/new-link.md", "crates/corten/src/lib.rs"]) {
    assert.equal(selectEvidence([path]), true, path);
  }
  assert.equal(selectEvidence(["CHANGELOG.md", "examples/watchlist/src/main.rs", "docs-other/file"]), false);
  assert.equal(selectEvidence(undefined), true);
});

test("native kernel controls run for fixture and tooling inputs, not portable source custody alone", () => {
  const watchlist = "scripts/smoke/page-writes.mjs";
  assert.equal(selectEvidence([watchlist]), true);
  assert.equal(selectKernel([watchlist]), false);
  for (const path of ["bench/workloads/isolated/bootstrap.mjs", "scripts/benchmark-kernel-ci.sh",
    "scripts/benchmark-ssh-ingress-ci.sh", "scripts/ci-docker-hub-mirror.sh", "scripts/ci-docker-hub-mirror.mjs",
    "scripts/benchmark-scope.mjs", "scripts/smoke-other/new-helper.mjs",
    ".github/workflows/benchmark-evidence.yml", "package-lock.json"]) {
    assert.equal(selectKernel([path]), true, path);
    assert.equal(selectKernel([watchlist, path]), true, path);
  }
  for (const path of ["crates/corten/src/lib.rs", "Cargo.toml", "Cargo.lock", "docs/design.md"]) {
    assert.equal(selectKernel([path]), false, path);
  }
  assert.equal(selectKernel(undefined), true);
});

test("the Request Cost reader and its test need portable evidence, not a kernel fixture", () => {
  const reader = "scripts/request-cost-record.mjs", unit = "scripts/contributor/request-cost-record.test.mjs";
  for (const paths of [[reader], [unit], [reader, unit, "CONTRIBUTING.md"]]) {
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), false);
    assert.equal(selectKernel([...paths, "scripts/benchmark-kernel-ci.sh"]), true);
  }
  assert.equal(selectKernel(["scripts/contributor/another-tool.test.mjs"]), true);
});

function kernelEntries(read = path => readFileSync(new URL(path, root), "utf8")) {
  const steps = parse(read(".github/workflows/benchmark-evidence.yml")).jobs.kernel.steps;
  const commands = steps.map(step => step.run ?? "").join("\n");
  const shells = [...new Set(Array.from(commands.matchAll(/\b((?:scripts|bench)\/[\w/.-]+\.sh)\b/g), match => match[1]))];
  assert.ok(shells.length, "no kernel shell entries");
  const script = [commands, ...shells.map(path =>
    read(path).replaceAll("$here/", path.slice(0, path.lastIndexOf("/") + 1)))].join("\n");
  // Read Node arguments and inline imports, including the generated unit's test path.
  const paths = [...script.matchAll(/(?:^|[\s"'`])(?:\$checkout\/|\.\/)?([\w/.$\-{}]+\.mjs)(?=[\s"'`;&|()<>]|$)/g)]
    .map(([, path]) => path);
  assert.ok(paths.length > 0, "no kernel Node entries");
  const entries = paths.flatMap(path => {
    if (!path.includes("$")) return path;
    const suites = /^\s*for suite in ([\w -]+); do$/m.exec(script);
    const branch = /const file = suite === '([\w-]+)' \? '[^']+\.mjs'/.exec(script);
    assert.ok(suites && branch && path.includes("${suite}"), "trace new kernel unit path: " + path);
    const values = suites[1].split(/\s+/);
    assert.ok(values.length > 1 && values.includes(branch[1]), "trace new kernel suite branches");
    return values.filter(suite => suite !== branch[1]).map(suite => path.replaceAll("${suite}", suite));
  });

  // The process launcher passes bootstrap as argv, not as an import. Bootstrap imports
  // dispatcher-child, whose argv targets (and the directly spawned fixtures) are in the tests.
  const spawned = ["bench/workloads/isolated/bootstrap.mjs"];
  for (const entry of new Set(entries)) {
    const source = readFileSync(new URL(entry, root), "utf8");
    for (const [, path] of source.matchAll(/["']((?:bench\/|\.\/)[\w/.-]*(?:dispatcher-fixtures|test-fixtures)\/[\w/.-]+\.mjs)["']/g)) {
      spawned.push(path.startsWith("./") ? new URL(path, new URL(entry, root)).href.slice(root.href.length) : path);
    }
  }
  return { shells, modules: [...new Set([...entries, ...spawned])] };
}

test("the native input guard sees a module before a shell command terminator", () => {
  const helper = "scripts/smoke/parts.unit.test.mjs";
  const { modules } = kernelEntries(path => readFileSync(new URL(path, root), "utf8") +
    (path === "scripts/benchmark-ssh-ingress-ci.sh" ? `\nif true; then "$node" ${helper}; fi\n` : ""));
  assert.ok(modules.includes(helper));
  assert.equal(selectKernel([helper]), false);
});

test("every local module used by native kernel controls selects the kernel job", async () => {
  const { shells, modules } = kernelEntries();
  const inputs = [...shells, ...await localImports(modules)];
  assert.deepEqual(inputs.filter(input => !selectKernel([input])).sort(), [], "unselected native kernel inputs");
});

function writeWorkflow(write, file) {
  const path = `.github/workflows/${file}`;
  write(path, readFileSync(new URL(path, root), "utf8"));
}

function fixture(t, { cumulative = true } = {}) {
  const cwd = mkdtempSync(join(tmpdir(), "corten-benchmark-scope-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  // Git's environment for the fixture, in process and for the scope script: the caller's GIT_DIR and the like would
  // choose another repository.
  const env = fixtureGitEnv();
  const git = (...args) => execFileSync("git", [
    "-c", "core.autocrlf=false", "-c", "user.name=Catalog Fixture", "-c", "user.email=fixture@example.invalid",
    "-c", "commit.gpgsign=false", ...args,
  ], { cwd, encoding: "utf8", env }).trim();
  git("init", "-q", "-b", "main");
  const write = (path, text = "fixture\n") => {
    const file = join(cwd, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  };
  if (cumulative) for (const file of ["ci.yml", "catalog.yml", "benchmark-evidence.yml"]) writeWorkflow(write, file);
  const commit = () => {
    git("add", ".");
    git("commit", "-qm", "fixture");
    return git("rev-parse", "HEAD");
  };
  const rename = (from, to) => {
    mkdirSync(dirname(join(cwd, to)), { recursive: true });
    renameSync(join(cwd, from), join(cwd, to));
  };
  const merge = head => {
    git("switch", "--quiet", "main");
    git("merge", "--quiet", "--no-ff", "--no-edit", head);
    return git("rev-parse", "HEAD");
  };
  return { cwd, env, git, write, commit, rename, merge };
}

const prEvent = GITHUB_SHA => ({ GITHUB_EVENT_NAME: "pull_request", GITHUB_SHA });

test("Rust CI's actual scope steps do not execute a candidate's selector or read its Node pin", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, t => {
  const { cwd, env, git, write, commit, merge } = fixture(t);
  const selector = "scripts/ci-rust-scope.mjs";
  const nodeVersion = readFileSync(new URL(".node-version", root), "utf8");
  write(".node-version", nodeVersion);
  const missingTool = commit();
  write(selector, readFileSync(new URL("./ci-rust-scope.mjs", import.meta.url), "utf8"));
  const base = commit();
  git("switch", "--quiet", "--detach", base);
  write("bench/workloads/multicore/README.md");
  write(selector, 'console.log("prose-only");\n');
  write(".node-version", "different\n");
  const head = commit();
  const merged = merge(head);
  const [, prepare, , decide] = rustWorkflow()["rust-pr-scope"].steps;
  const out = join(cwd, "out");
  const run = (script, PR_BASE) => {
    const result = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", script], {
      cwd, env: { ...env, ...prEvent(merged), GITHUB_HEAD_REF: "codex/prose-fixture", PR_BASE, PR_HEAD: head, PR_BASE_REF: "main", GITHUB_TOKEN: "fixture",
        RUNNER_TEMP: cwd, GITHUB_OUTPUT: out },
      encoding: "utf8", timeout: 10_000,
    });
    assert.equal(result.status, 0, result.error ?? result.stdout + result.stderr);
  };
  write("out", "");
  run(prepare.run, missingTool);
  assert.equal(readFileSync(out, "utf8"), "");
  run(prepare.run, base);
  assert.equal(readFileSync(out, "utf8"), "ready=true\n");
  assert.equal(readFileSync(join(cwd, "corten-rust-node-version"), "utf8"), nodeVersion.replace(/\r\n/g, "\n"));
  write("out", "");
  run(decide.run, base);
  assert.equal(readFileSync(out, "utf8"), "");
});

test("Rust CI reuses only a green exact main base for an audited prose diff", async t => {
  const { cwd, git, write, commit, rename, merge } = fixture(t);
  const guide = "bench/workloads/multicore/README.md";
  const note = "changelog.d/pr-123-1.md";
  const code = "crates/corten/src/lib.rs";
  write(code);
  const base = commit();
  const plan = change => {
    git("switch", "--quiet", "--detach", base);
    write(guide);
    change();
    const head = commit();
    const merged = merge(head);
    git("switch", "--quiet", "--detach", merged);
    git("branch", "-f", "main", base);
    return fixtureGitEnv({
      ...prEvent(merged), GITHUB_HEAD_REF: "codex/prose-fixture", PR_BASE: base, PR_HEAD: head, PR_BASE_REF: "main",
      GITHUB_API_URL: "https://api.example.invalid", GITHUB_REPOSITORY: "example/project",
      GITHUB_TOKEN: "fixture-token",
    });
  };
  const pure = plan(() => write(note));
  const verified = { head_sha: base, head_branch: "main", event: "push", status: "completed", conclusion: "success" };
  const answer = runs => (/** @type {URL} */ url) => {
    assert.equal(url.pathname, "/repos/example/project/actions/workflows/ci.yml/runs");
    assert.deepEqual(Object.fromEntries(url.searchParams), { branch: "main", event: "push", head_sha: base, status: "success" });
    return Promise.resolve(Response.json({ workflow_runs: runs }));
  };
  assert.equal(await canReuseRust(pure, cwd, answer([verified])), true);
  for (const unproved of [{ ...verified, head_sha: pure.PR_HEAD }, { ...verified, event: "pull_request" },
    { ...verified, head_branch: "topic" }, { ...verified, conclusion: "failure" }, { ...verified, status: "in_progress" }]) {
    assert.equal(await canReuseRust(pure, cwd, answer([unproved])), false);
  }
  assert.equal(await canReuseRust(pure, cwd, async () => Response.json({ workflow_runs: {} })), false);
  assert.equal(await canReuseRust(pure, cwd, async () => new Response("", { status: 503 })), false);
  for (const overrides of [{ PR_BASE: pure.PR_HEAD }, { PR_HEAD: base }, { GITHUB_SHA: base },
    { PR_BASE_REF: "other" }, { GITHUB_EVENT_NAME: "workflow_dispatch" }, { GITHUB_TOKEN: "" }]) {
    let called = false;
    assert.equal(await canReuseRust({ ...pure, ...overrides }, cwd, async () => {
      called = true;
      return Response.json({});
    }), false);
    assert.equal(called, false);
  }
  for (const change of [() => write(code, "changed\n"), () => write(".github/workflows/ci.yml", "changed\n"),
    () => rename(code, note), () => write("README.md")]) {
    const mixed = plan(change);
    let called = false;
    assert.equal(await canReuseRust(mixed, cwd, async () => {
      called = true;
      return Response.json({});
    }), false);
    assert.equal(called, false);
  }
});

test("Rust reuse for standalone adapter pins requires an audited app group and a verified base", async t => {
  const { cwd, git, write, commit, merge } = fixture(t);
  const astro = "bench/fullstack/apps/astro/";
  const nuxt = "bench/fullstack/apps/nuxt/";
  const svelte = "bench/fullstack/apps/sveltekit/";
  const react = "bench/fullstack/apps/react-router/";
  const tanstack = "bench/fullstack/apps/tanstack-start/";
  const fastapi = "bench/fullstack/apps/fastapi/";
  const django = "bench/fullstack/apps/django/";
  const gin = "bench/fullstack/apps/gin/";
  const python = [fastapi + "requirements.txt", django + "requirements.txt", django + "requirements-matched.txt"];
  const go = [gin + "go.mod", gin + "go.sum"];
  const fastapiReadme = fastapi + "README.md";
  const djangoGuide = django + "production.md";
  const liveGin = "bench/live/apps/gin/go.sum";
  const manifest = astro + "package.json";
  const lock = astro + "package-lock.json";
  const guide = "bench/fullstack/README.md";
  const refresh = "bench/fullstack/server-refresh.md";
  const pair = [react + "package.json", react + "package-lock.json", tanstack + "package.json", tanstack + "package-lock.json"];
  const route = tanstack + "src/routes/index.tsx";
  for (const app of [astro, nuxt, svelte, react, tanstack]) for (const name of ["package.json", "package-lock.json"]) write(app + name);
  for (const path of [...python, ...go, fastapiReadme, djangoGuide, liveGin]) write(path);
  for (const path of [guide, refresh, route, "package.json", "package-lock.json", "bench/package-lock.json", "Cargo.lock", ".node-version"]) write(path);
  const base = commit();
  const plan = (paths, applyMode, branch = "codex/bench-input-fixture") => {
    git("switch", "--quiet", "--detach", base);
    for (const path of paths) write(path, "changed\n");
    git("add", ".");
    if (applyMode) applyMode();
    git("commit", "-qm", "candidate");
    const head = git("rev-parse", "HEAD");
    const merged = merge(head);
    git("switch", "--quiet", "--detach", merged);
    git("branch", "-f", "main", base);
    return fixtureGitEnv({ ...prEvent(merged), GITHUB_HEAD_REF: branch, PR_BASE: base, PR_HEAD: head, PR_BASE_REF: "main",
      GITHUB_API_URL: "https://api.example.invalid", GITHUB_REPOSITORY: "example/project", GITHUB_TOKEN: "fixture-token" });
  };
  const makeExecutable = path => {
    chmodSync(join(cwd, path), 0o755);
    git("update-index", "--chmod=+x", path);
    assert.match(git("ls-files", "--stage", "--", path), /^100755 /);
  };
  const verified = { head_sha: base, head_branch: "main", event: "push", status: "completed", conclusion: "success" };
  const green = async (/** @type {URL} */ url) => {
    assert.equal(url.searchParams.get("head_sha"), base);
    return Response.json({ workflow_runs: [verified] });
  };
  for (const paths of [[manifest, lock, refresh, "changelog.d/pr-123-1.md"], [nuxt + "package-lock.json", refresh],
    [svelte + "package.json", svelte + "package-lock.json", guide],
    [react + "package-lock.json", refresh], [tanstack + "package.json", refresh],
    [...pair, refresh, "changelog.d/pr-123-1.md"],
    [python[0], fastapiReadme, refresh, "changelog.d/pr-123-1.md"],
    [python[1]], [python[2], djangoGuide, refresh, "changelog.d/pr-123-1.md"], python.slice(1),
    [go[0]], [...go, refresh, "changelog.d/pr-123-1.md"]]) {
    assert.equal(await canReuseRust(plan(paths), cwd, green), true, paths.join(", "));
  }
  const pure = plan(pair);
  assert.equal(await canReuseRust(pure, cwd, async () => Response.json({ workflow_runs: [] })), false);
  const pythonOnly = plan([python[0], fastapiReadme, refresh]);
  assert.equal(await canReuseRust(pythonOnly, cwd, async () => Response.json({
    workflow_runs: [{ ...verified, head_sha: "a".repeat(40) }],
  })), false);
  for (const [paths, change, branch] of [
    [[manifest, nuxt + "package-lock.json"]], [[refresh]], [[manifest, "bench/fullstack/other.md"]],
    [[manifest, "bench/workloads/multicore/README.md"]], [[manifest, astro + "src/App.astro"]], [[manifest, guide]],
    [[manifest, "bench/fullstack/apps/nextjs/package.json"]],
    [[python[0], python[2]]], [[python[2], go[0]]], [[go[1], manifest]], [[...pair, python[0]]],
    [[fastapiReadme, refresh]], [[djangoGuide]], [[python[0], djangoGuide]], [[python[2], fastapiReadme]],
    [[python[0], guide]], [[go[0], djangoGuide]], [[liveGin]], [[go[1], liveGin]],
    [[python[0], fastapi + "app/main.py"]], [[python[2], django + "Dockerfile"]],
    [[...go, gin + "unused/go.sum"]], [[go[0]], () => makeExecutable(go[0])],
    [[...pair, manifest]], [[...pair, guide]], [[...pair, route]],
    [[...pair, ".node-version"]],
    [pair, () => makeExecutable(react + "package-lock.json")],
    ...["package.json", "package-lock.json", "bench/package-lock.json", "Cargo.lock", ".node-version",
      ".github/workflows/ci.yml", "crates/corten/src/lib.rs", "scripts/build-js.mjs"].map(path => [[manifest, path]]),
    [[lock], () => makeExecutable(lock)],
    [[lock], () => {
      if (process.platform === "win32") git("update-index", "--cacheinfo", `120000,${git("rev-parse", `:${lock}`)},${lock}`);
      else {
        rmSync(join(cwd, lock));
        symlinkSync("package.json", join(cwd, lock));
        git("add", lock);
      }
    }],
    [[lock], () => { rmSync(join(cwd, lock)); git("update-index", "--force-remove", lock); }],
    [[manifest], undefined, "codex/prose-fixture"], [[manifest], undefined, "codex/ordinary-fixture"],
  ]) {
    const env = plan(paths, change, branch);
    let called = false;
    assert.equal(await canReuseRust(env, cwd, async url => { called = true; return green(url); }), false, paths.join(", "));
    assert.equal(called, false, paths.join(", "));
  }
});

test("standalone Python and Gin pins retain their own Catalog parity and Evidence", () => {
  const notes = ["bench/fullstack/server-refresh.md", "changelog.d/pr-123-1.md"];
  for (const [app, inputs, guide] of [
    ["fastapi", ["requirements.txt"], "README.md"],
    ["django", ["requirements.txt", "requirements-matched.txt"], "production.md"],
    ["gin", ["go.mod", "go.sum"]],
  ]) {
    const prefix = `bench/fullstack/apps/${app}/`;
    const pins = inputs.map(file => prefix + file);
    assert.ok(allApps.includes(app));
    for (const pin of pins) {
      assert.deepEqual(selectScope(allApps, [pin]), { apps: [app], json: false }, pin);
      assert.equal(selectEvidence([pin]), true, pin);
      assert.equal(selectKernel([pin]), true, pin);
    }
    const paths = [...pins, ...(guide ? [prefix + guide] : []), ...notes];
    assert.deepEqual(selectScope(allApps, paths),
      { apps: allApps.filter(name => name === "corten" || name === app), json: true });
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
  }
});

test("React Router and TanStack package edits retain their own Catalog parity and Evidence", () => {
  const react = "bench/fullstack/apps/react-router/package-lock.json";
  const tanstack = "bench/fullstack/apps/tanstack-start/package-lock.json";
  const notes = ["bench/fullstack/server-refresh.md", "changelog.d/pr-123-1.md"];
  for (const [inputs, expected] of [[[react], ["react-router"]], [[tanstack], ["tanstack-start"]],
    [[react, tanstack], ["react-router", "tanstack-start"]]]) {
    const paths = [...inputs, ...notes];
    assert.deepEqual(selectScope(allApps, inputs), { apps: allApps.filter(app => expected.includes(app)), json: false });
    assert.deepEqual(selectScope(allApps, paths),
      { apps: allApps.filter(app => app === "corten" || expected.includes(app)), json: true });
    assert.equal(selectEvidence(inputs), true);
    assert.equal(selectKernel(inputs), true);
  }
});

test("Request Cost reuse needs an audited collector diff and the exact base's completed release steps", async t => {
  const { cwd, git, write, commit } = fixture(t);
  const files = ["allocations.mjs", "allocations.test.mjs", "compare.mjs", "compare.test.mjs",
    "count.mjs", "probe.mjs", "probe.test.mjs", "requests.mjs", "requests.test.mjs", "run.test.mjs",
    "test-answer.mjs"].map(name => `bench/request-cost/${name}`);
  for (const p of files) write(p);
  const base = commit();
  const plan = (paths, edit = () => {}) => {
    git("switch", "--quiet", "--detach", base);
    for (const p of paths) write(p, "changed\n");
    edit();
    const head = commit();
    const merged = git("commit-tree", `${head}^{tree}`, "-p", base, "-p", head, "-m", "fixture merge");
    git("switch", "--quiet", "--detach", merged);
    return fixtureGitEnv({ ...prEvent(merged), GITHUB_HEAD_REF: "codex/request-cost-fixture",
      PR_BASE: base, PR_HEAD: head, PR_BASE_REF: "main", GITHUB_API_URL: "https://api.example.invalid",
      GITHUB_REPOSITORY: "example/project", GITHUB_TOKEN: "fixture-token" });
  };
  const passed = { status: "completed", conclusion: "success" };
  const run = { ...passed, id: 123, run_attempt: 2, head_sha: base, head_branch: "main", event: "push" };
  const steps = ["Run cargo test --locked --release --workspace --all-features", longGateName, seedsGateName]
    .map(name => ({ ...passed, name }));
  const job = { ...passed, name: "rust-release", head_sha: base, run_id: 123, run_attempt: 2, steps };
  const note = "changelog.d/pr-123-1.md";
  const candidate = plan([...files, note]);
  const jobs = (entries = [job], total_count = entries.length, recorded = run) => async (/** @type {URL} */ url) => {
    if (url.pathname.endsWith("/workflows/ci.yml/runs")) {
      assert.equal(url.searchParams.get("head_sha"), base);
      return Response.json({ workflow_runs: [recorded] });
    }
    assert.equal(url.pathname, "/repos/example/project/actions/runs/123/attempts/2/jobs");
    assert.equal(url.searchParams.get("per_page"), "100");
    return Response.json({ total_count, jobs: entries });
  };
  assert.ok(files.every(path => selectRequestCost([path])));
  assert.equal(await canReuseRust(candidate, cwd, jobs()), true);
  for (const unproved of [jobs([]), jobs([job], 101), jobs([job, job]), jobs([job], 1, { ...run, id: "123" }),
    jobs([{ ...job, run_attempt: 1 }]), jobs([{ ...job, conclusion: "skipped" }]),
    jobs([{ ...job, head_sha: candidate.PR_HEAD }]), jobs([{ ...job, steps: steps.slice(1) }]),
    jobs([{ ...job, steps: [steps[0], { ...steps[1], conclusion: "skipped" }, steps[2]] }])]) {
    assert.equal(await canReuseRust(candidate, cwd, unproved), false);
  }
  for (const env of [{ ...candidate, GITHUB_EVENT_NAME: "push" },
    { ...candidate, GITHUB_EVENT_NAME: "workflow_dispatch" }, { ...candidate, GITHUB_HEAD_REF: "codex/ordinary" },
    plan([note]), ...["docs/design.md", "bench/request-cost/README.md", "bench/request-cost/unknown.mjs",
      "bench/request-cost/probe/src/main.rs", "bench/request-cost/job.sh", "Cargo.lock", ".github/workflows/ci.yml",
      "crates/corten/src/lib.rs"].map(path => plan([files[0], path])),
    plan([files[0]], () => renameSync(join(cwd, files[1]), join(cwd, "bench/request-cost/moved.mjs")))]) {
    git("switch", "--quiet", "--detach", env.GITHUB_SHA);
    let called = false;
    assert.equal(await canReuseRust(env, cwd, async () => { called = true; return Response.json({}); }), false);
    assert.equal(called, false);
  }
});

test("Catalog selector reuse needs an audited selector diff and both Rust jobs' steps on the exact base", async t => {
  const { cwd, git, write, commit } = fixture(t);
  const files = ["scripts/catalog-scope.mjs", "scripts/benchmark-scope.mjs", "scripts/benchmark-scope.test.mjs",
    "bench/catalog/README.md"];
  for (const p of [...files, "scripts/ci-rust-scope.mjs", "scripts/ci-example-scope.mjs"]) write(p);
  const base = commit();
  const plan = (paths, edit = () => {}) => {
    git("switch", "--quiet", "--detach", base);
    for (const p of paths) write(p, "changed\n");
    edit();
    const head = commit();
    const merged = git("commit-tree", `${head}^{tree}`, "-p", base, "-p", head, "-m", "fixture merge");
    git("switch", "--quiet", "--detach", merged);
    return fixtureGitEnv({ ...prEvent(merged), GITHUB_HEAD_REF: "codex/catalog-scope-fixture",
      PR_BASE: base, PR_HEAD: head, PR_BASE_REF: "main", GITHUB_API_URL: "https://api.example.invalid",
      GITHUB_REPOSITORY: "example/project", GITHUB_TOKEN: "fixture-token" });
  };
  const passed = { status: "completed", conclusion: "success" };
  const run = { ...passed, id: 321, run_attempt: 1, head_sha: base, head_branch: "main", event: "push" };
  const job = (name, stepNames) => ({ ...passed, name, head_sha: base, run_id: 321, run_attempt: 1,
    steps: ["Set up job", ...stepNames, "Complete job"].map(step => ({ ...passed, name: step })) });
  // Every step that runs a command, as GitHub names it, except the toolchain install and the
  // release size report, which the job's own conclusion covers, as it does `uses:` steps.
  // A new or renamed step forces a choice.
  const workflow = rustWorkflow();
  const install = "Run rustup toolchain install stable --profile minimal --component clippy,rustfmt,llvm-tools && rustup default stable";
  const excluded = { "rust-checks": [install], "rust-release": [install, "Report staged request future sizes"] };
  const all = jobName => workflow[jobName].steps.filter(step => step.run).map(step => step.name ?? `Run ${step.run.trim()}`);
  for (const [jobName, names] of Object.entries(excluded)) {
    assert.deepEqual(names.filter(name => all(jobName).includes(name)), names, jobName);
  }
  const named = jobName => all(jobName).filter(name => !excluded[jobName].includes(name));
  // A reused step must run, and fail its job, on every base push.
  for (const jobName of Object.keys(excluded)) {
    for (const step of workflow[jobName].steps) {
      assert.equal(step.if, undefined, `${jobName}: ${step.name ?? step.run}`);
      assert.equal(step["continue-on-error"], undefined, `${jobName}: ${step.name ?? step.run}`);
    }
  }
  assert.deepEqual(reusedSteps, { "rust-checks": named("rust-checks"), "rust-release": named("rust-release") });
  const checks = job("rust-checks", named("rust-checks"));
  const release = job("rust-release", named("rust-release"));
  const respond = (entries = [checks, release]) => async (/** @type {URL} */ url) => {
    if (url.pathname.endsWith("/workflows/ci.yml/runs")) {
      assert.equal(url.searchParams.get("head_sha"), base);
      return Response.json({ workflow_runs: [run] });
    }
    assert.equal(url.pathname, "/repos/example/project/actions/runs/321/attempts/1/jobs");
    return Response.json({ total_count: entries.length, jobs: entries });
  };
  const note = "changelog.d/branch-catalog-scope-fixture-1.md";
  for (const paths of [[files[0], note], [files[1]], [files[3]], [...files, note]]) {
    assert.equal(await canReuseRust(plan(paths), cwd, respond()), true, paths.join(","));
  }
  const candidate = plan([...files, note]);
  const without = (entry, name) => ({ ...entry, steps: entry.steps.filter(step => step.name !== name) });
  const skipped = (entry, name) => ({ ...entry,
    steps: entry.steps.map(step => step.name === name ? { ...step, conclusion: "skipped" } : step) });
  for (const unproved of [respond([release]), respond([checks]),
    respond([without(checks, "Run cargo clippy --workspace --all-features --all-targets -- -D warnings"), release]),
    respond([skipped(checks, "Verify the matching workspace crates from their package tarballs"), release]),
    respond([checks, without(release, "Run the HTTP/1.1 differential gate at more seeds")]),
    respond([{ ...checks, conclusion: "failure" }, release]), respond([checks, { ...release, run_attempt: 2 }])]) {
    assert.equal(await canReuseRust(candidate, cwd, unproved), false);
  }
  // A mixed change, a scope tool, a new file, a move, a note alone or another lane's branch runs both jobs.
  for (const env of [{ ...candidate, GITHUB_HEAD_REF: "codex/ordinary" }, { ...candidate, GITHUB_EVENT_NAME: "push" },
    plan([note]), ...["crates/corten/src/lib.rs", "Cargo.lock", ".github/workflows/ci.yml", "scripts/ci-rust-scope.mjs",
      "scripts/ci-example-scope.mjs", "bench/catalog/run.mjs", "docs/design.md", "jsconfig.json"]
      .map(path => plan([files[0], path])),
    plan([files[0]], () => renameSync(join(cwd, files[2]), join(cwd, "scripts/moved.test.mjs")))]) {
    git("switch", "--quiet", "--detach", env.GITHUB_SHA);
    let called = false;
    assert.equal(await canReuseRust(env, cwd, async () => { called = true; return Response.json({}); }), false);
    assert.equal(called, false);
  }
});

test("no Rust job input reads a file the Catalog selector lane may change", () => {
  const files = execFileSync("git", ["ls-files", "-z", "--", "*.rs", "*Cargo.toml", "jsconfig.json"],
    { cwd: fileURLToPath(root), encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }).split("\0").filter(Boolean);
  assert.ok(files.length > 100 && files.includes("jsconfig.json"));
  // A name check, not a proof: each path's last two parts, so a relative reach such as
  // ../../catalog/README.md is caught too. A path assembled from pieces would need review.
  const names = catalogReuseFiles.map(path => path.split("/").slice(-2).join("/"));
  for (const file of files) {
    const text = readFileSync(new URL(file, root), "utf8");
    for (const name of names) assert.ok(!text.includes(name), `${file} names ${name}`);
  }
  const { include } = JSON.parse(readFileSync(new URL("jsconfig.json", root), "utf8"));
  assert.deepEqual(include.filter(glob => /^(scripts|bench)\//.test(glob)), ["scripts/typecheck-fixture.js"]);
});

test("Rust reuse refuses a tracked tree with no audited file change beneath it", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  const lock = "bench/fullstack/apps/astro/package-lock.json";
  write(lock);
  const base = commit();
  git("switch", "--quiet", "--detach", base);
  write(lock, "changed\n");
  const files = commit();
  const treeWith = input => execFileSync("git", ["mktree"], { cwd, env, input, encoding: "utf8" }).trim();
  const empty = treeWith("");
  const tree = treeWith(`${git("ls-tree", files)}\n040000 tree ${empty}\tfixture-empty\n`);
  const head = git("commit-tree", tree, "-p", base, "-m", "head with an additional tree");
  const merged = git("commit-tree", tree, "-p", base, "-p", head, "-m", "fixture two-parent merge");
  git("switch", "--quiet", "--detach", merged);
  assert.match(git("diff-tree", "-r", "-t", "--raw", base, merged), / A\s+fixture-empty/);
  const event = { ...env, ...prEvent(merged), GITHUB_HEAD_REF: "codex/bench-input-fixture", PR_BASE: base, PR_HEAD: head, PR_BASE_REF: "main",
    GITHUB_API_URL: "https://api.example.invalid", GITHUB_REPOSITORY: "example/project", GITHUB_TOKEN: "fixture-token" };
  let queried = false;
  assert.equal(await canReuseRust(event, cwd, async () => { queried = true; return new Response(); }), false);
  assert.equal(queried, false);
});

test("Browser workload fixtures and apparatus skip only exact test drivers in a verified PR merge", t => {
  const { cwd, env, git, write, commit, rename, merge } = fixture(t);
  const driver = "scripts/smoke/without-js.mjs";
  const companion = "scripts/smoke/without-js.unit.test.mjs";
  const fixtureInput = "bench/workloads/fixture.mjs";
  write(driver);
  const fork = commit();
  write(fixtureInput);
  commit();

  const script = fileURLToPath(new URL("./ci-workload-scope.mjs", import.meta.url));
  const scope = (event, worktree = cwd) => execFileSync(process.execPath, [script], {
    cwd: worktree, env: fixtureGitEnv(event), encoding: "utf8",
  }).trim();
  const current = () => ({
    ...prEvent(git("rev-parse", "HEAD")),
    CORTEN_BENCH_SIZE_BASE: git("rev-parse", "HEAD^1"),
  });
  git("switch", "--quiet", "--detach", fork);
  write(driver, "new driver\n");
  write(companion);
  write("changelog.d/branch-driver-1.md");
  const topic = commit();
  assert.equal(scope(current()), "run", "a non-merge checkout");
  merge(topic);
  const event = current();
  assert.equal(scope(event), "skip", "base-only workload change is not in the PR diff");
  const clone = mkdtempSync(join(tmpdir(), "corten-apparatus-checkout-"));
  t.after(() => rmSync(clone, { recursive: true, force: true }));
  const copy = depth => execFileSync("git", ["clone", "--quiet", "--depth", depth, pathToFileURL(cwd).href, depth],
    { cwd: clone, env, encoding: "utf8" });
  copy("1");
  copy("2");
  assert.equal(scope(event, join(clone, "1")), "run", "checkout missing the parents");
  assert.equal(scope(event, join(clone, "2")), "skip", "apparatus shallow checkout with both parents");
  assert.equal(scope({ ...event, GITHUB_EVENT_NAME: "push", GITHUB_REF: "refs/heads/main" }), "run");
  assert.equal(scope({ ...event, GITHUB_EVENT_NAME: "push", GITHUB_REF: "refs/tags/v1.0.0" }), "run");
  assert.equal(scope({ ...event, GITHUB_EVENT_NAME: "workflow_dispatch" }), "run");
  assert.equal(scope({ ...event, GITHUB_SHA: topic }), "run", "checkout does not match the event");
  assert.equal(scope({ ...event, CORTEN_BENCH_SIZE_BASE: topic }), "run", "second parent is not the tested base");
  assert.equal(scope({ ...event, CORTEN_BENCH_SIZE_BASE: "" }), "run", "unavailable base");

  git("switch", "--quiet", "--detach", "main");
  rename(fixtureInput, "crates/corten/src/tests/h1_fuzz.rs");
  merge(commit());
  assert.equal(scope(current()), "run", "moving a workload fixture cannot hide its deletion");

  git("switch", "--quiet", "--detach", "main");
  write(companion, "only a companion\n");
  merge(commit());
  assert.equal(scope(current()), "run", "companion without its driver");

  for (const [path, allowed] of [
    ["examples/ui-gallery/smoke/dialog.mjs", true],
    ["crates/corten/src/tests/h1_fuzz.rs", true],
    ["scripts/smoke/without-js.test.mjs", false],
    ["bench/marketplace/check.test.mjs", false],
    ["bench/fullstack-browser/runner.test.mjs", false],
    ["crates/corten/src/router.rs", false],
    [".github/workflows/ci.yml", false],
    ["changelog.d/not-a-fragment.md", false],
  ]) {
    git("switch", "--quiet", "--detach", "main");
    write(path, "changed\n");
    // The two allowed drivers work on their own; an unknown path is not hidden by an allowed one.
    if (!allowed) write(driver, path);
    merge(commit());
    assert.equal(scope(current()), allowed ? "skip" : "run", path);
  }

  git("switch", "--quiet", "--detach", "main");
  write("changelog.d/pr-1-1.md");
  merge(commit());
  assert.equal(scope(current()), "run", "changelog-only change");

  git("switch", "--quiet", "--detach", "main");
  git("commit", "--quiet", "--allow-empty", "-m", "empty topic");
  merge(git("rev-parse", "HEAD"));
  assert.equal(scope(current()), "run", "empty change");
});

test("Browser CI scopes the workload suite, retaining its Python requirement and the other host checks", () => {
  const workflow = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const steps = Object.values(workflow.jobs).find(job => job.strategy?.matrix?.include?.some(group => group.group === "benchmark-checks")).steps;
  const index = steps.findIndex(step => step.name === "Benchmark workload fixtures");
  const [ordinary, workload, remaining] = steps.slice(index - 1, index + 2);
  for (const step of [ordinary, workload, remaining]) assert.equal(step.if, "contains(env.PARTS, ' npm-check ')");
  assert.equal(ordinary.run, "npm run check");
  assert.match(workload.run, /decision=\$\(node scripts\/ci-workload-scope\.mjs\) \|\| decision=run\nif \[ "\$decision" = skip \]; then/);
  assert.match(workload.run, /else\n[^\n]*\n  CORTEN_REQUIRE_PYTHON=1 npm run check:workloads\nfi/);
  for (const check of ["check:groups:host", "bench/load-tool.test.mjs", "bench/fullstack/load-tool.test.mjs",
    "bench/marketplace", "bench/client-heavy/verify.test.mjs", 'echo npm-check >> "$RUNNER_TEMP/ran"']) {
    assert.ok(remaining.run.includes(check), check);
  }
});

test("example browser groups omit only audited placement changes in the verified PR merge", async t => {
  const { cwd, env, git, write, commit, rename, merge } = fixture(t);
  const audited = ["bench/placement/model.mjs", "bench/placement/pilot.mjs", "bench/placement/stats.test.mjs", "bench/placement/README.md",
    "bench/placement/run.sh", "bench/placement/trend.test.mjs", "bench/placement/turn-tools.mjs", "bench/placement/turns.sh",
    "bench/placement/verify.test.mjs"];
  // The header-mask PR has this complete placement-only diff, not just a guide or test change.
  const headerMask = ["bench/placement/README.md", "bench/placement/answers.mjs",
    "bench/placement/answers.test.mjs", "bench/placement/mask.mjs", "changelog.d/branch-i2199-placement-mask-fields-1.md"];
  const note = "changelog.d/branch-placement-1.md";
  const current = () => ({ ...env, ...prEvent(git("rev-parse", "HEAD")),
    EXAMPLE_PR_BASE: git("rev-parse", "HEAD^1"), EXAMPLE_PR_HEAD: git("rev-parse", "HEAD^2") });
  for (const file of audited) write(file);
  const fork = commit();
  write("examples/watchlist/src/main.rs");
  commit();
  git("switch", "--quiet", "--detach", fork);
  for (const file of [...audited, note]) write(file, "topic\n");
  const topic = commit();
  merge(topic);
  const event = current();
  assert.equal(await runExampleSmoke(event, cwd), false, "base-only example change is not the PR diff");
  const script = fileURLToPath(new URL("./ci-example-scope.mjs", import.meta.url));
  assert.equal(execFileSync(process.execPath, [script], { cwd, env: event, encoding: "utf8" }).trim(), "skip");

  const clone = mkdtempSync(join(tmpdir(), "corten-example-checkout-"));
  t.after(() => rmSync(clone, { recursive: true, force: true }));
  for (const depth of ["1", "2"]) {
    execFileSync("git", ["clone", "--quiet", "--depth", depth, pathToFileURL(cwd).href, depth], { cwd: clone, env });
    assert.equal(await runExampleSmoke(event, join(clone, depth)), depth === "1", `fetch depth ${depth}`);
  }
  for (const overrides of [
    { EXAMPLE_PR_BASE: topic }, { EXAMPLE_PR_HEAD: event.EXAMPLE_PR_BASE }, { EXAMPLE_PR_HEAD: undefined }, { GITHUB_SHA: topic },
    { GITHUB_EVENT_NAME: "workflow_dispatch" }, { GITHUB_EVENT_NAME: "push", GITHUB_REF: "refs/tags/v1.0.0" },
    { GITHUB_EVENT_NAME: "push", GITHUB_REF: "refs/heads/main" },
  ]) assert.equal(await runExampleSmoke({ ...event, ...overrides }, cwd), true);

  git("switch", "--quiet", "--detach", "main");
  for (const path of headerMask) write(path, "header-mask change\n");
  merge(commit());
  assert.equal(await runExampleSmoke(current(), cwd), false, "the complete header-mask change is placement-only");

  git("switch", "--quiet", "--detach", "main");
  for (const path of headerMask) write(path, "header-mask change\n");
  write("examples/watchlist/src/main.rs", "same PR also changes an example\n");
  merge(commit());
  assert.equal(await runExampleSmoke(current(), cwd), true, "the same placement change does not hide an example edit");

  git("switch", "--quiet", "--detach", "main");
  rename("bench/placement/turn-tools.mjs", "scripts/smoke/placement.mjs");
  merge(commit());
  assert.equal(await runExampleSmoke(current(), cwd), true, "rename out of the allowlist");

  git("switch", "--quiet", "--detach", "main");
  rename("scripts/smoke/placement.mjs", "bench/placement/turn-tools.mjs");
  merge(commit());
  assert.equal(await runExampleSmoke(current(), cwd), true, "rename into the allowlist still removes a shared path");

  for (const path of ["examples/watchlist/src/main.rs", "scripts/smoke.mjs", "crates/corten/src/lib.rs",
    ".github/workflows/ci.yml", ".node-version", "package-lock.json", "bench/placement/serve.mjs", "bench/placement/turn-tools.mjs.bak",
    "changelog.d/not-a-fragment.md"]) {
    git("switch", "--quiet", "--detach", "main");
    write(path, "mixed change\n");
    write(audited[0], "audited change\n");
    merge(commit());
    assert.equal(await runExampleSmoke(current(), cwd), true, path);
  }
  git("switch", "--quiet", "--detach", "main");
  write(note);
  merge(commit());
  assert.equal(await runExampleSmoke(current(), cwd), true, "changelog without an audited placement edit");
});

test("the workflow wires example omission only to the example jobs and accounts for omitted checks", () => {
  const { jobs } = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { steps } = jobs.smoke;
  const example = steps.find(step => step.id === "example-scope");
  assert.equal(example.if, undefined, "preflight is not a conditional smoke part");
  assert.equal(example.env.EXAMPLE_GROUP, "${{ matrix.group }}");
  assert.equal(example.env.EXAMPLE_PR_BASE, "${{ github.event.pull_request.base.sha }}");
  assert.equal(example.env.EXAMPLE_PR_HEAD, "${{ github.event.pull_request.head.sha }}");
  assert.equal(example.env.EXAMPLE_PR_BASE_REF, "${{ github.event.pull_request.base.ref }}");
  assert.equal(example.env.GITHUB_TOKEN, "${{ github.event_name == 'pull_request' && github.token || '' }}");
  assert.deepEqual(jobs.smoke.permissions, { contents: "read", actions: "read" });
  assert.match(example.run, /tooling=\(\.github\/workflows\/ci\.yml scripts\/ci-example-scope\.mjs scripts\/benchmark-scope\.mjs scripts\/ci-rust-scope\.mjs\)/);
  assert.match(example.run, /decision=\$\(node scripts\/ci-example-scope\.mjs\) \|\| decision=run/);
  const guarded = ["Playwright's image", "watchlist", "watchlist under corten dev",
    "card-market", "ui-gallery", "corten-site", "seller-desk", "deck-builder", "auction-room", "listings-feed"];
  assert.deepEqual(steps.filter(step => step.if?.includes("steps.example-scope.outputs.decision != 'skip'")).map(step => step.name), guarded);
  const ignored = readFileSync(new URL(".dockerignore", root), "utf8").trim().split(/\r?\n/);
  assert.ok(ignored.includes("bench") && !ignored.some(line => line.trimStart().startsWith("!")), "root example builds exclude bench");
  const recipes = new Set();
  for (const step of steps.filter(step => guarded.includes(step.name))) {
    for (const match of step.run.matchAll(/docker build[^\n]* -f (examples\/[a-z-]+\/Dockerfile) /g)) {
      recipes.add(match[1]);
      assert.ok(!existsSync(new URL(`${match[1]}.dockerignore`, root)), `example context inherits .dockerignore: ${match[1]}`);
    }
  }
  assert.deepEqual([...recipes].sort(), ["auction-room", "card-market", "corten-site", "deck-builder", "listings-feed",
    "seller-desk", "ui-gallery", "watchlist"].map(app => `examples/${app}/Dockerfile`));
  const verdict = steps.at(-1);
  assert.equal(verdict.env.EXAMPLE_DECISION, "${{ steps.example-scope.outputs.decision }}");
  const firefox = jobs.smoke.strategy.matrix.include.find(group => group.group === "firefox-feeds");
  assert.equal(firefox.parts, "watchlist-firefox auction-room listings-feed listings-resources");
  const resourceTest = "node --test examples/listings-feed/bench/resources.test.mjs";
  const resource = steps.find(step => step.run?.includes(resourceTest));
  assert.equal(resource.if, "contains(env.PARTS, ' listings-resources ')");
  assert.equal(resource.run.trim(), `${resourceTest}\necho listings-resources >> "$RUNNER_TEMP/ran"`);
  assert.match(verdict.run, /if \[ "\$EXAMPLE_DECISION" = skip \]; then[^]*chromium-examples\|webkit-gallery\) test ! -e "\$RUNNER_TEMP\/ran" ;;/);
  assert.match(verdict.run, /firefox-feeds\) test "\$\(cat "\$RUNNER_TEMP\/ran"\)" = listings-resources ;;/);
});

test("the hosted Gallery shares only the app network and records success after cleanup", {
  skip: process.platform === "win32" && "requires Linux Bash and GNU timeout",
}, t => {
  const { jobs } = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const steps = jobs.smoke.steps;
  const image = steps.find(step => step.name === "Playwright's image");
  const gallery = steps.find(step => step.name === "ui-gallery");
  assert.match(image.run, /echo "PLAYWRIGHT_IMAGE=\$image" >> "\$GITHUB_ENV"/);
  const dir = mkdtempSync(join(tmpdir(), "corten-gallery-scope-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const put = (name, body) => writeFileSync(join(dir, name), `#!/bin/sh\n${body}\n`, { mode: 0o700 });
  put("docker", `printf '%s\\n' "$*" >> "$RUNNER_TEMP/docker"
case "$1:$2" in
  build:-f) ;;
  run:-d) echo "$GALLERY_ID" ;;
  inspect:--format) test "$4" = "$GALLERY_ID" && echo "$GALLERY_IP" ;;
  run:--rm) exit "$BROWSER_STATUS" ;;
  rm:-f) test "$4" = "$GALLERY_ID" && exit "$REMOVE_STATUS" ;;
  *) exit 90 ;;
esac`);
  put("curl", `printf '%s\\n' "$*" >> "$RUNNER_TEMP/curl"`);
  const id = "a".repeat(64);
  for (const [name, galleryId, ip, browser, remove, result] of [
    ["success", id, "172.17.0.2", 0, 0, 0],
    ["bad-id", "not-an-id", "172.17.0.2", 0, 0, 1],
    ["no-address", id, "", 0, 0, 1],
    ["browser-error", id, "172.17.0.2", 47, 0, 47],
    ["cleanup-error", id, "172.17.0.2", 0, 48, 48],
    ["browser-and-cleanup-error", id, "172.17.0.2", 47, 48, 47],
  ]) {
    const cwd = join(dir, name);
    mkdirSync(cwd);
    const run = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", gallery.run], {
      cwd, timeout: 8000, encoding: "utf8", env: { ...process.env, PATH: `${dir}:${process.env.PATH}`,
        PWD: cwd, RUNNER_TEMP: cwd, PLAYWRIGHT_IMAGE: "gallery-test-browser", GALLERY_ID: galleryId,
        GALLERY_IP: ip, BROWSER_STATUS: `${browser}`, REMOVE_STATUS: `${remove}` },
    });
    assert.ifError(run.error);
    assert.equal(run.status, result, `${name}: ${run.stderr}`);
    const calls = readFileSync(join(cwd, "docker"), "utf8").trim().split("\n");
    assert.equal(calls[1], "run -d --network bridge corten-ui-gallery");
    const runsBrowser = galleryId === id && !!ip;
    assert.equal(calls.length, galleryId !== id ? 2 : runsBrowser ? 5 : 4, name);
    if (galleryId === id) {
      assert.equal(calls[2], `inspect --format {{(index .NetworkSettings.Networks "bridge").IPAddress}} ${id}`, name);
      assert.equal(calls.at(-1), `rm -f -v ${id}`, name);
    }
    if (runsBrowser) {
      assert.equal(calls[3], `run --rm --network container:${id} --ipc host -v ${cwd}:/src -w /src `
        + "-e SMOKE_LAN=http://172.17.0.2:8080 gallery-test-browser node examples/ui-gallery/smoke.mjs http://localhost:8080", name);
      assert.match(readFileSync(join(cwd, "curl"), "utf8"), / http:\/\/172\.17\.0\.2:8080\/\n$/);
    } else assert.ok(!existsSync(join(cwd, "curl")), name);
    assert.equal(existsSync(join(cwd, "ran")), result === 0, name);
    assert.equal(run.stdout.includes("::warning::Gallery container cleanup failed"), browser !== 0 && remove !== 0, name);
  }
});

test("Gin-only example smoke reuse requires every example step on the exact main base attempt", async t => {
  const { cwd, env, git, write, commit, rename, merge } = fixture(t, { cumulative: false });
  const gin = "bench/fullstack/apps/gin/go.sum";
  const note = "bench/fullstack/server-refresh.md";
  const nuxt = "bench/fullstack/apps/nuxt/package-lock.json";
  for (const path of [gin, note, nuxt]) write(path);
  const base = commit();
  const topic = () => git("switch", "--quiet", "--detach", base);
  topic();
  write(gin, "one new dependency\n");
  write(note, "the dependency refresh\n");
  write("changelog.d/branch-gin-refresh-1.md");
  const head = commit();
  const candidate = merge(head);
  const event = {
    ...env, ...prEvent(candidate), EXAMPLE_PR_BASE: base, EXAMPLE_PR_HEAD: head, EXAMPLE_PR_BASE_REF: "main",
    GITHUB_HEAD_REF: "codex/bench-input-gin-refresh", GITHUB_API_URL: "https://api.example.invalid",
    GITHUB_REPOSITORY: "corten-run/corten", GITHUB_TOKEN: "test-token",
  };
  const success = { status: "completed", conclusion: "success" };
  const run = { ...success, id: 7, run_attempt: 2, event: "push", head_branch: "main", head_sha: base };
  const job = (group, names) => ({
    ...success, name: `smoke (${group})`, run_id: run.id, run_attempt: run.run_attempt, head_sha: base,
    steps: [...names, "The group accounted for each of its parts"].map(name => ({ ...success, name })),
  });
  const jobs = [
    job("chromium-examples", ["watchlist", "card-market", "seller-desk", "deck-builder"]),
    job("firefox-feeds", ["watchlist", "auction-room", "listings-feed", "Listings Feed resource fixtures"]),
    job("webkit-gallery", ["watchlist", "watchlist under corten dev", "ui-gallery", "corten-site"]),
  ];
  let calls = 0;
  const api = ({ getRun = run, getJobs = jobs, count = getJobs.length } = {}) => async (url, options) => {
    calls++;
    assert.equal(options.redirect, "error");
    if (url.pathname.endsWith("/workflows/ci.yml/runs")) {
      assert.equal(url.searchParams.get("head_sha"), base);
      return Response.json({ workflow_runs: [getRun] });
    }
    assert.match(url.pathname, /\/actions\/runs\/7\/attempts\/2\/jobs$/);
    return Response.json({ jobs: getJobs, total_count: count });
  };
  assert.equal(await runExampleSmoke(event, cwd, api()), false);
  assert.equal(calls, 2);
  const [chromium, firefox, webkit] = jobs;
  const missingStep = { ...firefox, steps: firefox.steps.slice(1) };
  const skippedStep = { ...firefox,
    steps: firefox.steps.map(step => step.name === "auction-room" ? { ...step, conclusion: "skipped" } : step) };
  for (const proof of [
    { getRun: { ...run, head_sha: head } },
    { getJobs: [chromium, missingStep, webkit] },
    { getJobs: [chromium, skippedStep, webkit] },
    { getJobs: [chromium, firefox, { ...webkit, run_attempt: 1 }] },
    { getJobs: [chromium, firefox, { ...webkit, head_sha: head }] },
    { getJobs: [chromium, firefox, webkit, webkit] },
    { count: 4 },
  ]) assert.equal(await runExampleSmoke(event, cwd, api(proof)), true);
  assert.equal(await runExampleSmoke(event, cwd, async () => Response.error()), true);
  calls = 0;
  for (const override of [{ EXAMPLE_PR_BASE_REF: "patch/0.3.1" }, { GITHUB_TOKEN: "" },
    { GITHUB_HEAD_REF: "codex/gin-refresh" }, { EXAMPLE_PR_HEAD: base }]) {
    assert.equal(await runExampleSmoke({ ...event, ...override }, cwd, api()), true);
  }
  for (const [paths, change] of [
    [[nuxt]], [[gin, nuxt]], [[note]], [[gin, "scripts/smoke.mjs"]],
    [[], () => {
      chmodSync(join(cwd, gin), 0o755);
      git("update-index", "--chmod=+x", gin);
      assert.match(git("diff", "--cached", "--summary"), /^mode change 100644 => 100755 /);
    }],
    [[gin], () => {
      rename(gin, "bench/fullstack/apps/gin/go.mod");
      git("add", ".");
    }],
  ]) {
    topic();
    git("branch", "-f", "main", base);
    for (const path of paths) write(path, "different content\n");
    git("add", ".");
    change?.();
    git("commit", "-qm", "out-of-scope input");
    assert.equal(git("status", "--porcelain"), "", "the committed fixture must match its worktree");
    const otherHead = git("rev-parse", "HEAD");
    assert.equal(await runExampleSmoke({
      ...event, ...prEvent(merge(otherHead)), EXAMPLE_PR_HEAD: otherHead,
    }, cwd, api()), true);
  }
  assert.equal(calls, 0, "out-of-scope candidates never ask for API proof");
});

test("the example scope step trusts only unchanged tooling and never omits another group", {
  skip: process.platform === "win32" && "requires Linux Bash",
}, t => {
  const { cwd, env, git, write, commit, merge } = fixture(t, { cumulative: false });
  const { jobs } = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = jobs.smoke.steps.find(step => step.id === "example-scope");
  const files = ["ci-example-scope.mjs", "benchmark-scope.mjs", "ci-rust-scope.mjs"];
  write("bench/placement/pilot.mjs");
  const noTooling = commit();
  for (const file of files) write(`scripts/${file}`, readFileSync(new URL(file, import.meta.url), "utf8"));
  commit();
  const topic = () => git("switch", "--quiet", "--detach", "main");
  const output = join(cwd, "output");
  const invoke = (head, overrides = {}) => {
    const shell = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", `
      node() { printf 'executed\\n' >&2; "$FIXTURE_NODE" "$@"; }
      ${run}`], {
      cwd, env: { ...env, ...prEvent(git("rev-parse", "HEAD")), EXAMPLE_PR_BASE: git("rev-parse", "HEAD^1"), EXAMPLE_PR_HEAD: head,
        EXAMPLE_GROUP: "chromium-examples", GITHUB_OUTPUT: output, FIXTURE_NODE: process.execPath, ...overrides },
      encoding: "utf8", timeout: 10_000,
    });
    assert.equal(shell.status, 0, shell.error ?? shell.stderr);
    return { executed: shell.stderr.includes("executed\n"), decision: readFileSync(output, "utf8").trim() };
  };
  const check = (head, overrides, decision, executed = false) => {
    write("output", "");
    assert.deepEqual(invoke(head, overrides), { executed, decision });
    rmSync(output);
  };

  topic();
  for (const file of ["README.md", "run.sh", "trend.test.mjs", "turn-tools.mjs", "turns.sh", "verify.test.mjs"]) {
    write(`bench/placement/${file}`, "placement-only\n");
  }
  write("changelog.d/branch-turn-deadlines-1.md", "- Reviewed standalone placement change.\n");
  const positive = commit();
  merge(positive);
  for (const group of ["chromium-examples", "firefox-feeds", "webkit-gallery"]) {
    check(positive, { EXAMPLE_GROUP: group }, "decision=skip", true);
  }
  check(positive, { EXAMPLE_GROUP: "benchmark-apparatus" }, "");
  check(positive, { EXAMPLE_PR_BASE: noTooling }, "decision=run");
  const resource = jobs.smoke.steps.find(step => step.name === "Listings Feed resource fixtures");
  const verdict = jobs.smoke.steps.at(-1);
  const verifyFirefox = run => spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", run], {
    cwd: fileURLToPath(root), env: { ...env, RUNNER_TEMP: cwd, EXAMPLE_DECISION: "skip", SMOKE_GROUP: "firefox-feeds",
      FIXTURE_NODE: process.execPath }, encoding: "utf8", timeout: 10_000,
  });
  const missing = verifyFirefox(verdict.run);
  assert.equal(missing.status, 1, missing.error ?? missing.stdout + missing.stderr);
  const retained = verifyFirefox(`node() { "$FIXTURE_NODE" "$@"; }\n${resource.run}\n${verdict.run}`);
  assert.equal(retained.status, 0, retained.error ?? retained.stdout + retained.stderr);
  assert.equal(readFileSync(join(cwd, "ran"), "utf8"), "listings-resources\n");
  assert.match(retained.stdout, /Skipped firefox-feeds browser tests/);
  write("ran", "listings-resources\nlistings-feed\n");
  const extra = verifyFirefox(verdict.run);
  assert.equal(extra.status, 1, extra.error ?? extra.stdout + extra.stderr);
  rmSync(join(cwd, "ran"));
  for (const file of files) {
    const path = `scripts/${file}`;
    write(path, 'console.log("skip");\n');
    check(positive, {}, "decision=run");
    git("restore", "--", path); // Restore only the file written above in this private Git fixture.
  }
  for (const file of files) {
    topic();
    const path = `scripts/${file}`;
    write(path, 'console.log("skip");\n');
    const changed = commit();
    merge(changed);
    check(changed, {}, "decision=run");
  }
});

test("Browser CI accounts for a scoped apparatus omission without marking skipped parts as run", () => {
  const { jobs } = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { steps, strategy } = jobs.smoke;
  const apparatus = strategy.matrix.include.find(group => group.group === "benchmark-apparatus");
  assert.equal(apparatus.parts, "marketplace-oracle group-apparatus");
  const checkout = steps.find(step => step.uses?.startsWith("actions/checkout@"));
  assert.match(checkout.with["fetch-depth"], /github\.event_name == 'pull_request' && '2'/);
  const gate = steps.find(step => step.id === "apparatus-scope");
  assert.equal(gate.if, "contains(env.PARTS, ' group-apparatus ')");
  assert.equal(gate.env.CORTEN_BENCH_SIZE_BASE, "${{ github.event.pull_request.base.sha }}");
  assert.match(gate.run, /decision=\$\(node scripts\/ci-workload-scope\.mjs\) \|\| decision=run/);
  assert.match(gate.run, /if \[ "\$decision" = skip \]; then\n  echo "decision=skip" >> "\$GITHUB_OUTPUT"/);
  const install = steps.find(step => step.name === "Install the browser check dependencies");
  assert.ok(steps.indexOf(install) > steps.indexOf(gate));
  assert.equal(install.if, undefined);
  assert.equal(install.env.APPARATUS_DECISION, "${{ steps.apparatus-scope.outputs.decision }}");
  assert.equal(install.env.EXAMPLE_DECISION, "${{ steps.example-scope.outputs.decision }}");
  assert.equal(install.run.trim(), 'if [ "$APPARATUS_DECISION" != skip ] && [ "$EXAMPLE_DECISION" != skip ]; then\n  npm ci\nfi');
  const omitted = ["npm --prefix bench ci", "Playwright's image", "Marketplace browser oracle", "Native workload group apparatus"];
  for (const name of omitted) {
    const step = steps.find(step => (step.name ?? step.run) === name);
    assert.ok(steps.indexOf(step) > steps.indexOf(gate), name);
    assert.match(step.if, /steps\.apparatus-scope\.outputs\.decision != 'skip'/, name);
  }
  const verdict = steps.at(-1);
  assert.equal(verdict.env.APPARATUS_DECISION, "${{ steps.apparatus-scope.outputs.decision }}");
  assert.match(verdict.run, /if \[ "\$APPARATUS_DECISION" = skip \]; then\n  test "\$PARTS" = " marketplace-oracle group-apparatus "\n  test ! -e "\$RUNNER_TEMP\/ran"/);
  assert.match(verdict.run, /fi\nwant=.*\nran=\$\(sort "\$RUNNER_TEMP\/ran"\)\n.*\ntest "\$want" = "\$ran"/);
  assert.deepEqual(jobs.browser.needs, ["main-tip", "smoke"]);
  assert.match(jobs.browser.steps.at(-1).run, /test "\$\{\{ needs\.smoke\.result \}\}" = success/);
});

const key = "a".repeat(64);
const repository = "corten-run/corten";
const repositoryId = 12;
const run = {
  id: 29, run_attempt: 2, path: ".github/workflows/benchmark-evidence.yml",
  event: "push", head_branch: "main", status: "completed", conclusion: "success",
  repository: { id: repositoryId }, head_repository: { id: repositoryId }, head_sha: "b".repeat(40),
};
const artifact = {
  id: 41, name: `evidence-git-v1-${key}-2`, digest: `sha256:${"c".repeat(64)}`,
  expired: false, size_in_bytes: 13446789,
  workflow_run: { id: run.id, head_branch: "main", head_sha: run.head_sha,
    repository_id: repositoryId, head_repository_id: repositoryId },
};

function stub(runs, listing, first = [], find = assert.fail) {
  const calls = [];
  const select = (hash = key) => selectApparatusTools(async (endpoint, query) => {
    calls.push({ endpoint, query });
    if (endpoint === `repos/${repository}/actions/artifacts`) return { artifacts: first };
    if (endpoint.includes("/workflows/")) return { workflow_runs: runs };
    if (/\/runs\/\d+$/.test(endpoint)) return find(endpoint);
    return listing(endpoint);
  }, repository, repositoryId, hash);
  return { calls, select };
}

const single = value => ({ total_count: 1, artifacts: [value] });
const verifiedArtifact = { artifact: artifact.id, run: run.id, sha256: artifact.digest.slice(7) };

test("Catalog can only seed the Leptos tools stage from an exact successful Catalog push on main", async () => {
  const producer = { ...run, path: ".github/workflows/catalog.yml", run_attempt: 1 };
  const cache = { ...artifact, name: `catalog-leptos-tools-v1-${key}-1` };
  const select = async (workflowRun, candidate) => selectLeptosTools(async (endpoint, query) => {
    if (endpoint.endsWith("/actions/artifacts")) {
      assert.equal(query.name, cache.name);
      return { artifacts: [candidate] };
    }
    if (endpoint.endsWith(`/actions/runs/${producer.id}`)) return workflowRun;
    assert.match(endpoint, /\/workflows\/catalog\.yml\/runs$/);
    return { workflow_runs: [] };
  }, repository, repositoryId, key);
  assert.deepEqual(await select(producer, cache), verifiedArtifact);
  for (const wrong of [run, { ...producer, event: "pull_request" },
    { ...producer, event: "workflow_dispatch" }, { ...producer, conclusion: "failure" },
    { ...producer, head_repository: { id: repositoryId + 1 } }]) {
    assert.equal(await select(wrong, cache), null);
  }
  assert.equal(await select(producer, artifact), null, "Evidence tool bytes may not seed Catalog");
  assert.equal(await select(producer, { ...cache, expired: true }), null);
});

test("Leptos tools helper changes keep native Leptos parity without fanning out", () => {
  for (const path of ["scripts/catalog-leptos-tools.sh", "scripts/ci-apparatus-tools.mjs"]) {
    assert.deepEqual(selectScope(["corten", "leptos", "gin"], [path]), { apps: ["leptos"], json: false });
    assert.equal(selectEvidence([path]), true);
    assert.equal(selectKernel([path]), true);
  }
});

test("Leptos tools reuse remains an optional prelude to both production image builds", () => {
  const { steps } = workflow.jobs.parity;
  const lookup = steps.find(step => step.id === "leptos-tools");
  const download = steps.find(step => step.id === "leptos-download");
  const verify = steps.find(step => step.id === "leptos-verify");
  const builder = steps.find(step => step.id === "leptos-builder");
  const seed = steps.find(step => step.id === "leptos-seed");
  const use = steps.find(step => step.id === "leptos-use");
  const catalog = steps.find(step => step.name === "Build and verify both catalog sources");
  const marketplace = steps.find(step => step.id === "marketplace");
  const exportTools = steps.find(step => step.id === "leptos-export");
  const uploadTools = steps.find(step => step.id === "leptos-upload");
  const cleanup = steps.find(step => step.name === "Remove the private Leptos builder");
  for (const step of [lookup, download, verify, builder, seed, use, exportTools, uploadTools, cleanup]) {
    assert.match(step.if, /^(?:always\(\) && )?matrix\.app == 'leptos' && /, step.name);
  }
  assert.equal(lookup.if, "matrix.app == 'leptos' && vars.CATALOG_LEPTOS_TOOLS_CACHE != 'false' && " +
    "(github.event_name == 'pull_request' || (github.event_name == 'push' && github.ref == 'refs/heads/main'))");
  assert.equal(download.with["artifact-ids"], "${{ steps.leptos-tools.outputs.artifact }}");
  assert.equal(download.with["run-id"], "${{ steps.leptos-tools.outputs.run }}");
  assert.equal(download.with["skip-decompress"], true);
  assert.equal(verify.if, "matrix.app == 'leptos' && steps.leptos-download.outcome == 'success'");
  assert.equal(verify["continue-on-error"], undefined);
  assert.match(verify.run, /catalog-leptos-tools\.sh verify /);
  assert.match(builder.if, /steps\.leptos-verify\.outcome == 'success'/);
  assert.equal(seed.if, "matrix.app == 'leptos' && steps.leptos-verify.outcome == 'success' && steps.leptos-builder.outcome == 'success'");
  assert.match(seed.run, /catalog-leptos-tools\.sh seed /);
  assert.equal(seed["continue-on-error"], true);
  const selectedBuilder = (builderStatus, downloadStatus, seedStatus, app = "leptos") => {
    const expression = use.if.replaceAll("matrix.app", JSON.stringify(app))
      .replaceAll("steps.leptos-builder.outcome", JSON.stringify(builderStatus))
      .replaceAll("steps.leptos-download.outcome", JSON.stringify(downloadStatus))
      .replaceAll("steps.leptos-seed.outcome", JSON.stringify(seedStatus));
    assert.match(expression, /^(?:"[\w-]+"|'[\w-]+'|==|!=|&&|\|\||[()\s])+$/);
    return Function("return " + expression)();
  };
  assert.equal(selectedBuilder("success", "success", "failure"), false, "use the ordinary builder after an import failure");
  assert.equal(selectedBuilder("failure", "success", "skipped"), false, "use the ordinary builder after a startup failure");
  assert.equal(selectedBuilder("success", "success", "success"), true);
  assert.equal(selectedBuilder("success", "success", "success", "spring"), false);
  assert.equal(selectedBuilder("success", "skipped", "skipped"), true, "cold main can fill its private builder");
  assert.equal(catalog.if, undefined);
  assert.equal(marketplace.if, "matrix.app != 'proa'");
  for (const step of [catalog, marketplace]) assert.match(step.run, /--build --check-only/);
  assert.ok(steps.indexOf(verify) < steps.indexOf(seed) && steps.indexOf(seed) < steps.indexOf(catalog));
  assert.ok(steps.indexOf(marketplace) < steps.indexOf(exportTools));
  assert.match(exportTools.if, /github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'/);
  assert.match(exportTools.if, /steps\.leptos-use\.outcome == 'success' && steps\.leptos-seed\.outputs\.cache != 'hit'/);
  assert.match(cleanup.if, /^always\(\) && matrix\.app == 'leptos' && steps\.leptos-builder\.outcome/);
  assert.match(cleanup.run, /catalog-leptos-tools\.sh remove /);
});

test("the Leptos cache keeps verification failures strict and reports completed seed vertices", {
  skip: process.platform !== "linux" || spawnSync("jq", ["--version"]).status !== 0 ? "requires Linux Bash and jq" : false,
}, t => {
  const temp = mkdtempSync(join(tmpdir(), "catalog-tools-"));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const bin = join(temp, "bin");
  const download = join(temp, "download");
  const cache = join(temp, "import");
  const calls = join(temp, "calls");
  const script = fileURLToPath(new URL("./catalog-leptos-tools.sh", import.meta.url));
  const sha = (text) => createHash("sha256").update(text).digest("hex");
  const blob = "blob\n";
  const layer = { digest: "sha256:" + sha(blob), size: Buffer.byteLength(blob) };
  const descriptors = JSON.stringify({ schemaVersion: 2, config: layer, layers: [layer] }) + "\n";
  const manifest = { digest: "sha256:" + sha(descriptors), size: Buffer.byteLength(descriptors) };
  mkdirSync(bin);
  mkdirSync(download);
  writeFileSync(join(download, "fixture.zip"), "known fixture bytes");
  writeFileSync(join(bin, "unzip"), '#!/bin/bash\nset -eu\necho unzip >> "$CALLS"\n' +
    'mkdir -p "$4/blobs/sha256"\nprintf "%s\\n" "$INDEX" > "$4/index.json"\nprintf "%s\\n" "$LAYOUT" > "$4/oci-layout"\n' +
    'printf "%s" "$DESCRIPTORS" > "$4/blobs/sha256/$MANIFEST"\n' +
    'if test "$OMIT_BLOB" = 0; then printf "%s" "$BLOB_BODY" > "$4/blobs/sha256/$BLOB"; fi\n', { mode: 0o755 });
  writeFileSync(join(bin, "docker"), '#!/bin/bash\nprintf "%s\\n" "$*" >> "$CALLS"\nprintf "%s\\n" "$EVENTS"\nexit "$DOCKER_STATUS"\n', { mode: 0o755 });
  const invoke = (args, env = {}) => spawnSync("bash", [script, ...args], {
    cwd: fileURLToPath(root), encoding: "utf8", timeout: 5000,
    env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, CALLS: calls, MANIFEST: manifest.digest.slice(7),
      BLOB: layer.digest.slice(7), BLOB_BODY: blob, OMIT_BLOB: "0",
      INDEX: JSON.stringify({ schemaVersion: 2, manifests: [manifest] }), DESCRIPTORS: descriptors,
      LAYOUT: '{"imageLayoutVersion":"1.0.0"}', EVENTS: "", DOCKER_STATUS: "0", ...env },
  });
  const refused = invoke(["verify", download, "0".repeat(64), cache]);
  assert.equal(refused.status, 1, refused.stderr);
  assert.match(refused.stderr, /archive digest does not match/);
  assert.throws(() => readFileSync(calls), { code: "ENOENT" });
  const digest = sha("known fixture bytes");
  const bad = invoke(["verify", download, digest, join(temp, "bad")], { LAYOUT: "invalid" });
  assert.notEqual(bad.status, 0);
  assert.equal(readFileSync(calls, "utf8"), "unzip\n");
  const incomplete = invoke(["verify", download, digest, join(temp, "incomplete")], { OMIT_BLOB: "1" });
  assert.notEqual(incomplete.status, 0);
  assert.match(incomplete.stderr, /missing cache blob or incorrect size/);
  const corrupt = invoke(["verify", download, digest, join(temp, "corrupt")], { BLOB_BODY: "fake\n" });
  assert.notEqual(corrupt.status, 0);
  assert.match(corrupt.stderr, /cache blob digest does not match its descriptor/);
  assert.equal(readFileSync(calls, "utf8"), "unzip\nunzip\nunzip\n");
  const accepted = invoke(["verify", download, digest, cache]);
  assert.equal(accepted.status, 0, accepted.stderr);
  const expectedCalls = "unzip\n".repeat(4);
  assert.equal(readFileSync(calls, "utf8"), expectedCalls);
  const trace = join(temp, "seed.jsonl");
  const seed = (env) => invoke(["seed", "private", cache, trace], env);
  const lost = seed({ DOCKER_STATUS: "70" });
  assert.equal(lost.status, 70, lost.stderr);
  assert.equal(lost.stdout, "");
  assert.match(lost.stderr, /use the normal build/);
  assert.equal(readFileSync(calls, "utf8"), expectedCalls + "buildx build --builder private --platform linux/amd64 --progress rawjson " +
    "--file bench/fullstack/apps/leptos/Dockerfile --target tools --cache-from type=local,src=" + cache + " " +
    "--output type=cacheonly bench/fullstack/apps/leptos\n");
  const tool = { name: "[tools 2/2] RUN CARGO_HOME=/tmp cargo install cargo-leptos --locked", completed: "2026-12-04T03:04:05Z",
    inputs: ["sha256:" + "a".repeat(64)] };
  const transfer = { ...tool, inputs: undefined };
  for (const [vertex, outcome] of [[{ ...tool, cached: true }, "hit"], [tool, "miss"],
    [{ ...tool, cached: true, completed: null }, "unobserved"],
    [{ ...tool, cached: true, name: "[tools 1/2] RUN rustup target add wasm32-unknown-unknown" }, "unobserved"]]) {
    const result = seed({ EVENTS: JSON.stringify({ vertexes: [transfer, vertex] }) });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout.trim(), outcome);
  }
});

test("Leptos cleanup requires a successful lookup and removes only its exact builder", {
  skip: process.platform !== "linux" ? "requires Linux Bash" : false,
}, t => {
  const temp = mkdtempSync(join(tmpdir(), "catalog-tools-cleanup-"));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const calls = join(temp, "calls");
  const script = fileURLToPath(new URL("./catalog-leptos-tools.sh", import.meta.url));
  writeFileSync(join(temp, "docker"), '#!/bin/bash\nprintf "%s\\n" "$*" >> "$CALLS"\n' +
    'case "$2" in ls) printf "%s\\n" "$BUILDERS"; exit "$LS_STATUS";; rm) exit "$RM_STATUS";; esac\n', { mode: 0o755 });
  const remove = (listing, lookup = "0", deletion = "0") => {
    writeFileSync(calls, "");
    const result = spawnSync("bash", [script, "remove", "private"], {
      cwd: fileURLToPath(root), encoding: "utf8", timeout: 5000,
      env: { ...process.env, PATH: `${temp}:${process.env.PATH}`, CALLS: calls, BUILDERS: listing,
        LS_STATUS: lookup, RM_STATUS: deletion },
    });
    return { status: result.status, stderr: result.stderr, calls: readFileSync(calls, "utf8") };
  };
  const ls = "buildx ls --format {{.Name}}\n";
  assert.deepEqual(remove("private-other"), { status: 0, stderr: "", calls: ls });
  assert.deepEqual(remove("private-other\nprivate"), { status: 0, stderr: "", calls: ls + "buildx rm private\n" });
  assert.deepEqual(remove("private", "0", "70"), { status: 70, stderr: "", calls: ls + "buildx rm private\n" });
  assert.deepEqual(remove("private", "70"), { status: 1,
    stderr: "Could not confirm whether the private Leptos builder remains.\n", calls: ls });
});

test("only a successful same-repository main push can supply the immutable artifact ID", async () => {
  const { calls, select } = stub([run], () => single(artifact));
  assert.deepEqual(await select(), verifiedArtifact);
  assert.deepEqual(calls, [
    { endpoint: `repos/${repository}/actions/artifacts`,
      query: { name: `evidence-git-v1-${key}-1`, per_page: "20" } },
    { endpoint: `repos/${repository}/actions/workflows/benchmark-evidence.yml/runs`,
      query: { branch: "main", event: "push", status: "success", per_page: "4" } },
    { endpoint: `repos/${repository}/actions/runs/${run.id}/artifacts`,
      query: { name: artifact.name, per_page: "1" } },
  ]);
});

test("a PR, dispatch, fork, off-main, different workflow or unsuccessful run cannot seed reuse", async () => {
  for (const change of [
    { event: "pull_request" }, { event: "workflow_dispatch" }, { head_repository: { id: 5 } },
    { repository: { id: 5 } }, { head_branch: "topic" }, { path: ".github/workflows/ci.yml" },
    { status: "in_progress" }, { conclusion: "failure" }, { run_attempt: 0 }, { id: "29" },
    { head_sha: [run.head_sha] },
  ]) {
    const { calls, select } = stub([{ ...run, ...change }], () => assert.fail("artifact queried"));
    assert.equal(await select(), null, JSON.stringify(change));
    assert.equal(calls.length, 2);
  }
});

test("mismatched, expired and ambiguous artifacts cannot supply a download", async () => {
  for (const change of [
    { name: "evidence-git-2" }, { name: `evidence-git-v1-${key}-1` }, { expired: true },
    { digest: "sha256:garbage" }, { id: "41" },
    ...[{ id: 22 }, { head_branch: "topic" }, { head_sha: "d".repeat(40) },
      { repository_id: 13 }, { head_repository_id: 13 }].map(change =>
      ({ workflow_run: { ...artifact.workflow_run, ...change } })),
  ]) {
    assert.equal(await stub([run], () => single({ ...artifact, ...change })).select(), null);
  }
  assert.equal(await stub([run], () => ({ total_count: 2, artifacts: [artifact] })).select(), null);
});

test("the bounded rerun lookup can skip a nonmatching newer attempt", async () => {
  const { calls, select } = stub([{ ...run, id: 51 }, run, run, run, run], endpoint =>
    endpoint.endsWith("/29/artifacts") ? single(artifact) : { total_count: 0, artifacts: [] });
  assert.deepEqual(await select(), verifiedArtifact);
  assert.equal(calls.length, 4);
  const bounded = stub(Array(6).fill(run), () => ({ total_count: 0, artifacts: [] }));
  assert.equal(await bounded.select(), null);
  assert.equal(bounded.calls.length, 6);
  const invalid = stub([], assert.fail);
  assert.equal(await invalid.select([key]), null);
  assert.equal(invalid.calls.length, 0);
});

test("the first-attempt artifact lookup is independent of newer runs that never built tools", async () => {
  const exportOf = (id, origin = {}) => ({ ...artifact, id, name: `evidence-git-v1-${key}-1`,
    workflow_run: { ...artifact.workflow_run, ...origin } });
  const { calls, select } = stub(Array(10).fill({ ...run, id: 99, run_attempt: 1 }), assert.fail,
    [exportOf(11, { head_branch: "pr" }), exportOf(12, { id: 70 }), exportOf(13), exportOf(14)],
    endpoint => endpoint.endsWith("/70") ? { ...run, id: 70, event: "pull_request", run_attempt: 1 }
      : { ...run, run_attempt: 1 });
  assert.deepEqual(await select(), { ...verifiedArtifact, artifact: 13 });
  assert.deepEqual(calls.map(({ endpoint }) => endpoint.replace(`repos/${repository}/actions/`, "")),
    ["artifacts", "runs/70", "runs/29"]);
  const earlierAttempt = stub([], assert.fail, [exportOf(13)], () => run);
  assert.equal(await earlierAttempt.select(), null, "a successful rerun does not certify the earlier attempt");
});

test("PR artifacts cannot hide the recent main export from the fallback lookup", async () => {
  const main = { ...run, run_attempt: 1 };
  const mainArtifact = { ...artifact, name: `evidence-git-v1-${key}-1` };
  const prArtifact = { ...mainArtifact, workflow_run: { ...mainArtifact.workflow_run, head_branch: "pr" } };
  const { calls, select } = stub([main], () => single(mainArtifact), Array(20).fill(prArtifact));
  assert.deepEqual(await select(), verifiedArtifact);
  assert.deepEqual(calls.map(({ endpoint }) => endpoint.replace(`repos/${repository}/actions/`, "")),
    ["artifacts", "workflows/benchmark-evidence.yml/runs", "runs/29/artifacts"]);
});

test("Browser CI skips the artifact lookup when forced cold and never supplies an unsuccessful download to Docker", () => {
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  assert.equal(ci.on.workflow_dispatch.inputs.cold_apparatus_tools.type, "boolean");
  const { steps, permissions } = ci.jobs.smoke;
  assert.deepEqual(permissions, { contents: "read", actions: "read" });
  const base = steps.find(step => step.id === "apparatus-base");
  assert.match(base.if, /contains\(env\.PARTS, ' group-apparatus '\).*decision != 'skip'/);
  assert.doesNotMatch(base.run, /input-key/);
  assert.match(base.run, /sha256:\[0-9a-f\]\{64\}/);
  const selection = steps.find(step => step.id === "apparatus-install");
  assert.match(selection.if, /!\(github\.event_name == 'workflow_dispatch' && inputs\.cold_apparatus_tools\)/);
  assert.match(selection.run, /if ! key=\$\(bash scripts\/benchmark-evidence-tools\.sh input-key "\$PLAYWRIGHT_BASE"\); then\n[^\n]*\n  exit 0/);
  const download = steps.find(step => step.id === "apparatus-download");
  assert.equal(download.with["run-id"], "${{ steps.apparatus-install.outputs.run }}");
  assert.equal(download.with["artifact-ids"], "${{ steps.apparatus-install.outputs.artifact }}");
  assert.equal(download.with["digest-mismatch"], "error");
  const assemble = steps.find(step => step.name === "Assemble the browser benchmark apparatus tools");
  assert.equal(assemble.env.INSTALL_DOWNLOAD, "${{ steps.apparatus-download.outcome }}");
  assert.match(assemble.run, /if \[ "\$INSTALL_DOWNLOAD" = success \]; then[\s\S]+GIT_TOOLING=git-reused[^\n]+\nelse\n[\s\S]+docker build "\$\{flags\[@\]\}" \./);
});

test("the actual apparatus assembly shell uses a good download, but never a failed or skipped one", {
  skip: process.platform !== "linux" && "requires Linux Bash",
}, t => {
  const ci = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { run } = ci.jobs.smoke.steps.find(step => step.name === "Assemble the browser benchmark apparatus tools");
  const dir = mkdtempSync(join(tmpdir(), "corten-apparatus-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "apparatus-git"));
  const invoke = outcome => spawnSync("bash", ["--noprofile", "--norc", "-e", "-c",
    `timeout() { printf '<%s>\\n' "$@"; }\ndocker() { printf '<docker>\\n'; printf '<%s>\\n' "$@"; }\n${run}`], {
    env: { ...process.env, INSTALL_DOWNLOAD: outcome, INSTALL_RUN: "29", RUNNER_TEMP: dir,
      PLAYWRIGHT_BASE: `mcr.microsoft.com/playwright@sha256:${key}` }, encoding: "utf8",
  });
  const early = invoke("success");
  assert.notEqual(early.status, 0, early.error);
  assert.doesNotMatch(early.stdout, /<docker>/);
  writeFileSync(join(dir, "apparatus-git", "git-install.tar.gz"), "fake install");
  const warm = invoke("success");
  assert.equal(warm.status, 0, warm.stderr);
  assert.match(warm.stdout, /<2m>\n<docker>/);
  assert.match(warm.stdout, /<GIT_TOOLING=git-reused>/);
  for (const outcome of ["failure", "skipped"]) {
    const cold = invoke(outcome);
    assert.equal(cold.status, 0, cold.stderr);
    assert.match(cold.stdout, /<docker>\n<build>/);
    assert.doesNotMatch(cold.stdout, /(?:git-reused|apparatus-git)/);
  }
});

test("Browser CI conditions still account for every part at the aggregate gate", () => {
  const { jobs } = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { steps, strategy } = jobs.smoke;
  const grouped = strategy.matrix.include.flatMap(group => group.parts.split(" ")).sort();
  assert.ok(grouped.length > 0);
  assert.deepEqual([...new Set(grouped)], grouped, "no part is in two groups");
  // The hosted yq/grep verdict accepts lowercase, quoted PARTS tokens only.
  const partTokens = condition => [...condition.matchAll(/' ([a-z-]+) '/g)].map(match => match[1]);
  const conditioned = steps.filter(step => step.if != null);
  assert.deepEqual(conditioned.filter(step => !partTokens(step.if).length), [], "no unnamed conditions");
  assert.deepEqual([...new Set(conditioned.flatMap(step => partTokens(step.if)))].sort(), grouped);
});

test("the hosted browser aggregate shell rejects an unnamed conditional step", {
  skip: process.platform === "win32" && "requires hosted Bash and yq",
}, t => {
  if (process.env.GITHUB_ACTIONS !== "true" && spawnSync("yq", ["--version"]).status !== 0) return t.skip("requires hosted yq");
  const text = readFileSync(new URL(".github/workflows/ci.yml", root), "utf8");
  const { jobs } = parse(text);
  const { cwd, env, write } = fixture(t, { cumulative: false });
  const invoke = yaml => {
    write(".github/workflows/ci.yml", yaml);
    return spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", jobs.browser.steps[1].run], {
      cwd, env, encoding: "utf8", timeout: 10_000,
    });
  };
  const good = invoke(text);
  assert.equal(good.status, 0, good.error ?? good.stdout + good.stderr);
  const marker = "        id: example-scope\n";
  assert.ok(text.includes(marker));
  const bad = invoke(text.replace(marker, `${marker}        if: matrix.group == 'chromium-examples'\n`));
  assert.equal(bad.status, 1, bad.error ?? bad.stdout + bad.stderr);
  assert.match(bad.stdout, /steps with a condition that names no part: Scope the example browser tests/);
});

test("PR diff excludes base-only changes and includes both sides of an app rename without an API lookup", async t => {
  const { cwd, env: gitEnv, git, write, commit, rename, merge } = fixture(t);
  const before = "bench/fullstack/apps/rails/old file";
  const after = "bench/fullstack/apps/nextjs/new file";
  write(before);
  const fork = commit();
  write("bench/catalog/upstream.mjs");
  commit();
  git("switch", "--quiet", "--detach", fork);
  rename(before, after);
  const event = prEvent(merge(commit()));
  const paths = await eventPaths(event, cwd, gitEnv, { workflow: "catalog", fetchRuns: assert.fail });
  assert.deepEqual(paths.sort(), [after, before]);

  const script = fileURLToPath(new URL("./benchmark-scope.mjs", import.meta.url));
  const output = join(cwd, "output");
  const env = fixtureGitEnv({ ...event, GITHUB_OUTPUT: output, PARITY_APPS: workflow.jobs.scope.env.PARITY_APPS });
  for (const command of ["catalog-cumulative-v1", "evidence-cumulative-v1"]) {
    execFileSync(process.execPath, [script, command], { cwd, env });
  }
  assert.equal(readFileSync(output, "utf8"), 'apps=["nextjs","rails"]\njson=false\nrun=true\nkernel=true\n');
});

test("a base-side rename scopes the edited file where parity actually tests it", async t => {
  const { cwd, env, git, write, commit, rename, merge } = fixture(t);
  const before = "bench/fullstack/apps/express/driver.mjs";
  const after = "bench/workloads/driver.mjs";
  write(before);
  const fork = commit();
  rename(before, after);
  const base = commit();
  git("switch", "--quiet", "--detach", fork);
  write(before, "edited on PR\n");
  const head = commit();
  const merged = merge(head);
  assert.equal(git("diff", "--name-only", base + "..." + head), before);
  const paths = await eventPaths(prEvent(merged), cwd, env);
  assert.deepEqual(paths, [after]);
  assert.deepEqual(selectScope(allApps, paths), { apps: allApps, json: true });
});

for (const [name, paths, run] of [
  ["the framework", ["crates/corten/src/router.rs"], true],
  ["the macros", ["docs/guide/views.md", "crates/corten-macros/src/lib.rs"], true],
  ["the feed", ["crates/corten-feed/src/lib.rs"], true],
  ["the feed's protocol", ["crates/corten-protocol/src/lib.rs"], true],
  ["a locked version", ["Cargo.lock"], true],
  ["the workspace's manifest", ["Cargo.toml"], true],
  ["the kit's probe", ["bench/request-cost/probe/src/main.rs"], true],
  ["the kit's request cases", ["bench/request-cost/requests.mjs"], true],
  ["the kit's request sender", ["bench/request-cost/probe.mjs"], true],
  ["the kit's answer comparison", ["bench/request-cost/compare.mjs"], true],
  ["the job", [".github/workflows/request-cost.yml"], true],
  ["the scope script", ["scripts/benchmark-scope.mjs"], true],
  ["the Node pin", [".node-version"], true],
  ["what an archive of a commit holds", [".gitattributes"], true],
  ["what an archive holds of a directory", ["README.md", "crates/.gitattributes"], true],
  ["what an archive holds of a crate's directory", ["crates/corten-cli/src/.gitattributes"], true],
  ["an event with no diff to read", undefined, true],
  ["what no request is built from", ["README.md", "docs/design.md", "CONTRIBUTING.md", "package.json", "examples/card-market/src/main.rs",
    "crates/corten-cli/src/main.rs", "crates/corten-ui/src/lib.rs", "crates/corten-cluster/src/lib.rs", "crates/corten-macros.md",
    "bench/fullstack/count.mjs", "bench/request-costs/README.md", ".github/workflows/ci.yml", "examples/watchlist/Cargo.toml",
    ".cargo/config.toml", "docs/gitattributes", "docs/x.gitattributes"], false],
]) {
  test(`Request Cost ${run ? "counts" : "skips"} ${name}`, () => assert.equal(selectRequestCost(paths), run));
}

test("Request Cost's scope reads a pull request's merge against its first parent, not what the base alone changed", t => {
  const { cwd, git, write, commit, merge } = fixture(t);
  write("initial");
  const fork = commit();
  write("crates/corten/src/lib.rs");
  commit();
  const script = fileURLToPath(new URL("./benchmark-scope.mjs", import.meta.url));
  const output = join(cwd, "output");
  const scope = (from, path) => {
    git("switch", "--quiet", "--detach", from);
    write(path);
    writeFileSync(output, "");
    const env = fixtureGitEnv({ ...prEvent(merge(commit())), GITHUB_OUTPUT: output });
    execFileSync(process.execPath, [script, "request-cost"], { cwd, env });
    return readFileSync(output, "utf8");
  };
  // The base changed the framework after the fork; the pull request changed a guide.
  assert.equal(scope(fork, "docs/guide/views.md"), "run=false\n");
  assert.equal(scope("main", "crates/corten-macros/src/lib.rs"), "run=true\n");
});

test("Catalog policy alone selects full parity but does not run Request Cost", t => {
  const script = fileURLToPath(new URL("./benchmark-scope.mjs", import.meta.url));
  const scope = paths => {
    const { cwd, git, write, commit, merge } = fixture(t);
    const output = join(cwd, "scope-output");
    write("initial");
    const base = commit();
    git("switch", "--quiet", "--detach", base);
    for (const path of paths) write(path);
    const event = prEvent(merge(commit()));
    writeFileSync(output, "");
    const env = fixtureGitEnv({ ...event, GITHUB_OUTPUT: output, PARITY_APPS: JSON.stringify(allApps) });
    for (const command of ["catalog-cumulative-v1", "request-cost"]) {
      execFileSync(process.execPath, [script, command], { cwd, env });
    }
    return readFileSync(output, "utf8");
  };
  const catalogPolicy = "scripts/catalog-scope.mjs";
  const parity = `apps=${JSON.stringify(allApps)}\njson=true\n`;
  assert.equal(scope([catalogPolicy]), `${parity}run=false\n`);
  for (const path of ["scripts/benchmark-scope.mjs", ".github/workflows/request-cost.yml", "crates/corten/src/lib.rs", "bench/catalog/.gitattributes"]) {
    assert.equal(scope([catalogPolicy, path]), `${parity}run=true\n`, path);
  }
  assert.equal(selectEvidence([catalogPolicy]), true);
  assert.equal(selectKernel([catalogPolicy]), true);
});

test("Request Cost does not load the Catalog policy module", t => {
  const { cwd, write, commit, merge } = fixture(t);
  write("initial");
  commit();
  write("scripts/catalog-scope.mjs", 'throw new Error("Catalog module must not load here");\n');
  const event = prEvent(merge(commit()));
  const source = new URL("./benchmark-scope.mjs", import.meta.url);
  const script = join(cwd, "scripts", "benchmark-scope.mjs");
  const output = join(cwd, "output");
  // Use the actual entry point next to a Catalog module that refuses at load time.
  writeFileSync(script, readFileSync(source));
  const env = fixtureGitEnv({ ...event, GITHUB_OUTPUT: output, PARITY_APPS: JSON.stringify(allApps) });
  execFileSync(process.execPath, [script, "request-cost"], { cwd, env });
  assert.equal(readFileSync(output, "utf8"), "run=false\n");
  const catalog = spawnSync(process.execPath, [script, "catalog-cumulative-v1"], { cwd, env, encoding: "utf8" });
  assert.equal(catalog.status, 1);
  assert.match(catalog.stderr, /Catalog module must not load here/);
});

test("Request Cost pairs two disjoint reads and requires one verdict, even when a prerequisite fails", (t) => {
  const source = readFileSync(new URL(".github/workflows/request-cost.yml", root), "utf8");
  const requestCost = parse(source);
  assert.deepEqual(requestCost.on, { pull_request: null });
  assert.deepEqual(requestCost.permissions, { contents: "read" });
  assert.deepEqual(Object.keys(requestCost.jobs), ["prepare", "read", "request-cost"]);
  const { prepare, read, "request-cost": verdict } = requestCost.jobs;
  for (const job of [prepare, read, verdict]) {
    assert.equal(job.permissions, undefined);
    const checkout = job.steps.find(step => step.uses?.startsWith("actions/checkout@"));
    assert.deepEqual(checkout.with, { "fetch-depth": 0, "persist-credentials": false });
    for (const step of job.steps) for (const value of Object.values(step.env ?? {})) {
      // GitHub admits status functions in `if`, not in `env`.
      assert.doesNotMatch(value, /\b(?:always|cancelled|failure|success)\s*\(/);
    }
  }
  assert.deepEqual(prepare.outputs, { run: "${{ steps.scope.outputs.run }}", rustc: "${{ steps.build.outputs.rustc }}" });
  const scope = prepare.steps.findIndex(step => step.run === "node scripts/benchmark-scope.mjs request-cost");
  assert.deepEqual(prepare.steps.slice(0, scope + 1).map(step => [step.uses?.split("@")[0] ?? step.id, step.if]),
    [["actions/checkout", undefined], ["actions/setup-node", undefined], ["scope", undefined]]);
  assert.deepEqual(prepare.steps.slice(scope + 1).map(step => step.if), [
    "steps.scope.outputs.run != 'true' && steps.scope.outputs.run != 'false'", ...Array(3).fill("steps.scope.outputs.run == 'true'"),
  ]);
  assert.match(prepare.steps[scope + 1].run, /\nexit 1\n$/);
  const buildStep = prepare.steps.at(-2);
  assert.equal(buildStep.id, "build");
  assert.match(buildStep.run, /^version=\$\(rustc \+stable --version\)$/m);
  assert.match(buildStep.run, /^node bench\/request-cost\/shards\.mjs compiler "\$version" > \/dev\/null$/m);
  assert.match(buildStep.run, /^printf 'rustc=%s\\n' "\$version" >> "\$GITHUB_OUTPUT"$/m);
  assert.match(buildStep.run, /^bash bench\/request-cost\/job\.sh build "\$RUNNER_TEMP\/request-cost"$/m);
  assert.deepEqual([read.needs, read.if, read.strategy],
    ["prepare", "needs.prepare.outputs.run == 'true'", { "fail-fast": false, matrix: { part: ["kept", "turnover"] } }]);
  assert.match(read.steps[0].run, /^echo "STOP_AT=\$\(\(\$\(date \+%s\) \+ 2160\)\)" >> "\$GITHUB_ENV"$/);
  assert.deepEqual(read.steps.at(-2).env, { PART: "${{ matrix.part }}" });
  const collect = read.steps.at(-2).run;
  assert.match(collect, /^node bench\/request-cost\/shards\.mjs restore "\$builds"$/m);
  assert.match(collect, /^bash bench\/request-cost\/job\.sh read "\$builds" "\$cpu" --reuse-identical --part "\$PART"$/m);
  assert.match(collect, /^node bench\/request-cost\/shards\.mjs seal "\$builds" "\$PART" /m);
  assert.deepEqual([verdict.needs, verdict.if, verdict.steps[0].if], [["prepare", "read"], "${{ always() }}", "${{ !cancelled() }}"]);
  assert.deepEqual(verdict.steps[0].env, {
    PREPARE_RESULT: "${{ needs.prepare.result }}", PLAN_RUN: "${{ needs.prepare.outputs.run }}", READ_RESULT: "${{ needs.read.result }}",
  });
  assert.equal(verdict.steps[0].id, "prerequisites");
  assert.ok(verdict.steps.slice(1, -2).every(step => step.if === "${{ success() && !cancelled() && needs.prepare.outputs.run == 'true' }}"));
  const attempt = "${{ github.run_id }}-${{ github.run_attempt }}";
  const upload = job => job.steps.find(step => step.uses?.startsWith("actions/upload-artifact@"));
  const download = job => job.steps.filter(step => step.uses?.startsWith("actions/download-artifact@"));
  const build = `request-cost-build-${attempt}`;
  assert.equal(upload(prepare).with.name, build);
  assert.equal(download(read)[0].with.name, build);
  assert.equal(upload(read).with.name, `request-cost-evidence-${attempt}-` + "${{ matrix.part }}");
  assert.deepEqual(download(verdict).map(step => step.with.name),
    [build, `request-cost-evidence-${attempt}-kept`, `request-cost-evidence-${attempt}-turnover`]);
  assert.ok([...download(read), ...download(verdict)].every(step =>
    step.uses === "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333"
    && !("run-id" in step.with) && !("merge-multiple" in step.with)));
  const compare = verdict.steps.at(-3);
  const report = compare.run;
  assert.equal(compare.id, "compare");
  assert.deepEqual(compare.env, { BUILD_RUSTC: "${{ needs.prepare.outputs.rustc }}" });
  assert.match(report, /^node bench\/request-cost\/shards\.mjs compiler "\$BUILD_RUSTC" > \/dev\/null$/m);
  assert.match(report, /^build_seconds=\$\(node bench\/request-cost\/shards\.mjs build-seconds "\$builds"\)$/m);
  assert.ok(report.indexOf("shards.mjs build-seconds") < report.indexOf("shards.mjs assemble"));
  assert.ok(report.indexOf("shards.mjs assemble") < report.indexOf("compare.mjs"));
  assert.match(report, /^node bench\/request-cost\/compare\.mjs .* --collection "\$joined\/collection" --source-commits >/m);
  assert.match(report, /^ +echo "Run \$GITHUB_RUN_ID, attempt \$GITHUB_RUN_ATTEMPT, on /m);
  assert.match(report, /Build seconds: \$build_seconds\./);
  assert.match(report, /^ +printf 'Compiler: %s\.\\n' "\$BUILD_RUSTC"$/m);
  assert.match(report, /^echo "Request Cost SHA-256: /m);
  assert.doesNotMatch(source, /secrets\.|github\.token|GITHUB_TOKEN/);
  assert.ok(report.includes(`jq -r '.pull_request.body // ""' "$GITHUB_EVENT_PATH"`));
  const complete = verdict.steps.at(-2);
  assert.equal(complete.if, "${{ always() }}");
  assert.deepEqual(complete.env, {
    PREREQUISITES_RESULT: "${{ steps.prerequisites.outcome }}",
    PLAN_RUN: "${{ needs.prepare.outputs.run }}", COMPARE_RESULT: "${{ steps.compare.outcome }}",
  });
  const cancelled = verdict.steps.at(-1);
  assert.equal(cancelled.if, "${{ cancelled() }}");
  assert.match(cancelled.run, /\nexit 1\n$/);

  // Run the actual prerequisite script, including the two passing outcomes and false
  // scope combined with failed preparation. No GitHub, runner toolchain or artifacts needed.
  if (process.platform === "linux") {
    const dir = mkdtempSync(join(tmpdir(), "corten-request-cost-verdict-"));
    t.after(() => rmSync(dir, { recursive: true, force: true }));
    const summary = join(dir, "summary");
    for (const [prep, plan, result, status] of [
      ["success", "true", "success", 0], ["success", "false", "skipped", 0],
      ["failure", "false", "skipped", 1], ["success", "true", "failure", 1],
      ["success", "true", "skipped", 1], ["success", "true", "cancelled", 1],
      ["success", "false", "success", 1], ["success", "", "skipped", 1],
    ]) {
      writeFileSync(summary, "");
      const run = spawnSync("bash", ["-eu", "-c", verdict.steps[0].run], {
        encoding: "utf8", timeout: 5_000,
        env: { ...process.env, PREPARE_RESULT: prep, PLAN_RUN: plan, READ_RESULT: result, GITHUB_STEP_SUMMARY: summary },
      });
      assert.equal(run.status, status, `${prep}:${plan}:${result}`);
      assert.equal(readFileSync(summary, "utf8").startsWith("Not counted"), status === 0 && plan === "false");
    }
    for (const [prep, plan, compare, status] of [
      ["success", "false", "skipped", 0], ["success", "true", "success", 0],
      ["success", "true", "skipped", 1], ["success", "true", "cancelled", 1],
      ["success", "true", "failure", 1], ["failure", "false", "skipped", 1],
      ["skipped", "false", "skipped", 1], ["skipped", "true", "skipped", 1],
      ["cancelled", "true", "skipped", 1], ["", "true", "success", 1],
    ]) {
      const run = spawnSync("bash", ["-eu", "-c", complete.run], {
        encoding: "utf8", timeout: 5_000,
        env: { ...process.env, PREREQUISITES_RESULT: prep, PLAN_RUN: plan, COMPARE_RESULT: compare },
      });
      assert.equal(run.status, status, `${prep}:${plan}:${compare}`);
    }
    assert.equal(spawnSync("bash", ["-eu", "-c", cancelled.run], { encoding: "utf8", timeout: 5_000 }).status, 1);
  }
});

function pushEvent(GITHUB_SHA, file, PUSH_BEFORE) {
  const GITHUB_REF = "refs/heads/main";
  const GITHUB_REPOSITORY = "example/repo";
  return { GITHUB_EVENT_NAME: "push", GITHUB_SHA, GITHUB_REF, GITHUB_REPOSITORY, PUSH_BEFORE,
    GITHUB_WORKFLOW_REF: `${GITHUB_REPOSITORY}/.github/workflows/${file}@${GITHUB_REF}`,
    GITHUB_API_URL: "https://api.example.invalid", GITHUB_TOKEN: "fixture-token" };
}

const successfulPush = head_sha => ({ event: "push", head_branch: "main", status: "completed", conclusion: "success", head_sha });
const successfulDispatch = head_sha => ({ ...successfulPush(head_sha), event: "workflow_dispatch" });
const workflowRuns = (...runs) => Response.json({ workflow_runs: runs });

test("the main-scope rollout selects every Catalog and Evidence job despite legacy green pushes", async t => {
  const { cwd, env, write, commit } = fixture(t, { cumulative: false });
  for (const [mode, file] of [["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
    write(`.github/workflows/${file}`, `# Legacy scope\n        run: node scripts/benchmark-scope.mjs ${mode}\n`);
  }
  const legacy = commit();
  for (const file of ["catalog.yml", "benchmark-evidence.yml"]) writeWorkflow(write, file);
  const head = commit();
  for (const [workflow, file] of [["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
    const paths = await eventPaths(pushEvent(head, file, legacy), cwd, env, {
      workflow, fetchRuns: () => workflowRuns(successfulPush(legacy)),
    });
    assert.equal(paths, undefined);
    assert.deepEqual(selectScope(allApps, paths), { apps: allApps, json: true });
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
  }
});

test("CI checks a deleted oversized blob since its last successful main push", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  write(LIST, "# grandfathered\n");
  const success = commit();
  const path = "bench/r2/run.log";
  write(path, Buffer.alloc(LIMIT + 1, 97));
  const superseded = commit();
  git("rm", path);
  const head = commit();
  git("update-ref", "refs/remotes/origin/main", head);
  const event = pushEvent(head, "ci.yml", superseded);
  const workflow = "ci-base";
  const { base } = await mainPushBase(event, cwd, env, { workflow, fetchRuns: url => {
    assert.equal(url.pathname, "/repos/example/repo/actions/workflows/ci.yml/runs");
    return workflowRuns(successfulPush(success));
  } });
  assert.equal(base, success);
  // Neither the previous tip nor the already-updated origin/main range reads the added blob.
  assert.deepEqual(checkBenchSize(cwd, { head, base: superseded, env }).problems, []);
  assert.deepEqual(checkBenchSize(cwd, { head, base: "0".repeat(40), env }).problems, []);
  const wanted = new RegExp(`bench/r2/run\\.log: .* from commit ${superseded},`);
  assert.match(checkBenchSize(cwd, { head, base, env }).problems[0], wanted);
});

test("CI base lookup failure emits one actionable error and no base, even with a usable previous tip", t => {
  const { cwd, env, write, commit } = fixture(t);
  write("initial");
  const before = commit();
  write("second");
  const head = commit();
  const event = pushEvent(head, "ci.yml", before);
  const script = fileURLToPath(new URL("./benchmark-scope.mjs", import.meta.url));
  const mock = source => `--import=data:text/javascript,${encodeURIComponent("globalThis.fetch = " + source)}`;
  const forbidden = '() => new Response("untrusted body", { status: 403 })';
  for (const [extra, reason, response] of [
    [{ GITHUB_TOKEN: "" }, "the GitHub Actions API token is missing", forbidden],
    [{}, "the GitHub Actions API returned HTTP 403", forbidden],
    [{}, "none of the most recent 100 successful main runs is an available earlier ancestor with cumulative coverage", '() => Response.json({ workflow_runs: [] })'],
  ]) {
    const result = spawnSync(process.execPath, [mock(response), script, "ci-base-cumulative-v1"], {
      cwd, env: { ...env, ...event, ...extra }, encoding: "utf8",
    });
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.stdout, "");
    assert.equal(result.stderr.trim(),
      `::error::Could not find a cumulative main CI base: ${reason}. Rerun after a transient lookup failure, or dispatch CI on main with an explicitly verified ancestor as base.`);
  }
});

test("a legacy-green CI push cannot hide a deleted blob from an earlier unchecked push", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  write(LIST, "# grandfathered\n");
  const checked = commit();
  const path = "bench/r2/run.log";
  write(path, Buffer.alloc(LIMIT + 1, 97));
  const added = commit();
  git("rm", path);
  const cancelled = commit();
  write(".github/workflows/ci.yml", "          # base=$(node scripts/benchmark-scope.mjs ci-base-cumulative-v1) || exit 1\n          base=$PUSH_BEFORE\n");
  const legacy = commit();
  writeWorkflow(write, "ci.yml");
  const head = commit();
  const event = pushEvent(head, "ci.yml", legacy);
  const lookup = (...runs) => mainPushBase(event, cwd, env, { workflow: "ci-base", fetchRuns: () => workflowRuns(...runs) });
  const failed = { ...successfulPush(cancelled), conclusion: "cancelled" };
  assert.match((await lookup(successfulPush(legacy), failed)).reason, /with cumulative coverage/);
  assert.deepEqual(checkBenchSize(cwd, { head: legacy, base: cancelled, env }).problems, []);
  const { base } = await lookup(successfulPush(legacy), failed, successfulPush(checked));
  assert.equal(base, checked);
  assert.match(checkBenchSize(cwd, { head, base, env }).problems[0], new RegExp(`bench/r2/run\\.log: .* from commit ${added},`));
});

test("a push to main scopes Catalog and Evidence from each last successful run, including superseded paths", async t => {
  const { cwd, env, write, commit } = fixture(t);
  write("initial");
  const base = commit();
  const app = "bench/fullstack/apps/rails/app.rb";
  write(app);
  const superseded = commit();
  write("unrelated");
  const head = commit();
  for (const [workflow, file] of [["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
    const event = pushEvent(head, file, superseded); // The old base would miss app.
    let calls = 0;
    const paths = await eventPaths(event, cwd, env, { workflow, fetchRuns: async (url, options) => {
      calls++;
      assert.equal(url.origin, event.GITHUB_API_URL);
      assert.equal(url.pathname, `/repos/${event.GITHUB_REPOSITORY}/actions/workflows/${file}/runs`);
      assert.deepEqual(Object.fromEntries(url.searchParams), { branch: "main", event: "push", status: "success", per_page: "100" });
      assert.equal(options.headers.Authorization, "Bearer fixture-token");
      return workflowRuns(successfulPush(base));
    } });
    assert.equal(calls, 1);
    assert.deepEqual(paths, [app, "unrelated"]);
    assert.deepEqual(selectScope(allApps, paths), { apps: ["rails"], json: false });
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
  }
});

test("a missing, failed or non-ancestor main run lookup selects everything", async t => {
  const { cwd, env, write, commit } = fixture(t);
  write("initial");
  const base = commit();
  write("unrelated");
  const head = commit();
  write("later");
  const later = commit();
  for (const [label, fetchRuns] of [
    ["no successful runs", () => workflowRuns()],
    ["failed run", () => workflowRuns({ ...successfulPush(base), conclusion: "failure" })],
    ["cancelled run", () => workflowRuns({ ...successfulPush(base), conclusion: "cancelled" })],
    ["manual run", () => workflowRuns(successfulDispatch(base))],
    ["HTTP error", () => new Response(null, { status: 403 })],
    ["network error", () => { throw new Error("request refused"); }],
    ["malformed response", () => new Response("not JSON")],
    ["malformed SHA", () => workflowRuns(successfulPush([base]))],
    ["missing commit", () => workflowRuns(successfulPush("a".repeat(40)))],
    ["non-ancestor commit", () => workflowRuns(successfulPush(later))],
    ["same commit", () => workflowRuns(successfulPush(head))],
  ]) {
    for (const [workflow, file] of [["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
      const paths = await eventPaths(pushEvent(head, file, base), cwd, env, { workflow, fetchRuns });
      assert.equal(paths, undefined, label);
      assert.deepEqual(selectScope(allApps, paths), { apps: allApps, json: true }, label);
      assert.equal(selectEvidence(paths), true, label);
      assert.equal(selectKernel(paths), true, label);
    }
  }
});

test("CI can use a successful dispatch on the rewritten main line as the next push base", async t => {
  const { cwd, env, git, write, commit } = fixture(t, { cumulative: false });
  write("initial");
  const fork = commit();
  write("old-tip");
  const oldTip = commit();
  git("switch", "--quiet", "--detach", fork);
  write("new-line");
  const legacy = commit();
  writeWorkflow(write, "ci.yml");
  const dispatched = commit();
  write("after-dispatch");
  const head = commit();
  const event = pushEvent(head, "ci.yml", dispatched);
  const workflow = "ci-base";
  const unavailable = await mainPushBase(event, cwd, env, { workflow, fetchRuns: () => workflowRuns(
    successfulPush(oldTip), successfulPush(legacy), { ...successfulDispatch(dispatched), head_branch: "topic" },
    { ...successfulDispatch(dispatched), conclusion: "failure" },
  ) });
  assert.match(unavailable.reason, /none of the most recent 100/);
  const recovered = await mainPushBase(event, cwd, env, { workflow, fetchRuns: url => {
    assert.deepEqual(Object.fromEntries(url.searchParams), { branch: "main", status: "success", per_page: "100" });
    return workflowRuns(successfulPush(oldTip), successfulDispatch(dispatched));
  } });
  assert.deepEqual(recovered, { base: dispatched });
});

test("an older run skips invalid, same-head and newer successes and picks the first strict ancestor within 100 rows", async t => {
  const { cwd, env, write, commit } = fixture(t);
  write("earliest");
  const earliest = commit();
  write("latest-ancestor");
  const ancestor = commit();
  write("rerun-head");
  const head = commit();
  write("newer-success");
  const newer = commit();
  const ignored = [successfulPush(newer), successfulPush(head), successfulPush("a".repeat(40))];
  for (const [workflow, file] of [["ci-base", "ci.yml"], ["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
    const event = pushEvent(head, file, ancestor);
    const lookup = (...runs) => mainPushBase(event, cwd, env, { workflow, fetchRuns: () => workflowRuns(...runs) });
    assert.deepEqual(await lookup(...ignored, successfulPush(ancestor), successfulPush(earliest)), { base: ancestor });
    const late = Array.from({ length: 99 }, () => successfulPush(head));
    assert.deepEqual(await lookup(...late, successfulPush(ancestor)), { base: ancestor });
    assert.match((await lookup(...late, successfulPush(head), successfulPush(ancestor))).reason, /none of the most recent 100/);
  }
});

test("a rewrite still scopes safely if a checked ancestor remains, without using the previous tip", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  write("initial");
  const base = commit();
  write("old-tip");
  const oldTip = commit();
  git("switch", "--quiet", "--detach", base);
  write("new-tip");
  const head = commit();
  const options = { workflow: "catalog", fetchRuns: () => workflowRuns(successfulPush(base)) };
  for (const before of [oldTip, "0".repeat(40)]) {
    const event = pushEvent(head, "catalog.yml", before);
    assert.deepEqual(await eventPaths(event, cwd, env, options), ["new-tip"]);
  }
  assert.deepEqual(await eventPaths(pushEvent(head, "catalog.yml", base), cwd, env, options), ["new-tip"]);
});

test("the main-push union includes a restored app path and a path introduced only by a merge", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  const app = "bench/fullstack/apps/rails/app.rb";
  write(app, "original");
  const base = commit();
  git("switch", "--quiet", "-c", "topic");
  write("topic");
  const topic = commit();
  git("switch", "--quiet", "main");
  write(app, "changed");
  commit();
  write(app, "original");
  const before = commit();
  git("merge", "--quiet", "--no-ff", "--no-commit", topic);
  const resolution = "bench/fullstack/apps/express/file with spaces.mjs";
  write(resolution);
  const head = commit();
  assert.deepEqual(git("diff", "--name-only", base, head).split(/\r?\n/), [resolution, "topic"]);
  const paths = await eventPaths(pushEvent(head, "catalog.yml", before), cwd, env, {
    workflow: "catalog", fetchRuns: () => workflowRuns(successfulPush(base)),
  });
  assert.deepEqual(paths, [resolution, app, "topic"]);
  assert.deepEqual(selectScope(allApps, paths), { apps: ["rails", "express"], json: false });
});

test("scope runs all jobs if main fast-forwards through a merge's second parent", async t => {
  const { cwd, env, git, write, commit } = fixture(t);
  const path = "bench/fullstack/apps/rails/app.rb";
  write(path, "old");
  const fork = commit();
  write(path, "checked");
  const base = commit();
  git("switch", "--quiet", "-c", "topic", fork);
  write("notes.txt");
  commit();
  git("merge", "--quiet", "--no-ff", "-s", "ours", "--no-edit", base);
  const head = git("rev-parse", "HEAD");
  git("switch", "--quiet", "main");
  git("merge", "--quiet", "--ff-only", head);
  assert.equal(git("rev-parse", "HEAD^2"), base);
  assert.match(git("diff", "--name-only", base, head), /rails\/app\.rb/);
  for (const [workflow, file] of [["catalog", "catalog.yml"], ["evidence", "benchmark-evidence.yml"]]) {
    assert.equal(await eventPaths(pushEvent(head, file, base), cwd, env, {
      workflow, fetchRuns: () => workflowRuns(successfulPush(base)),
    }), undefined);
  }
});

test("stale topics and their merges do not rescope main paths already in the checked base", async t => {
  const { cwd, env, git, write, commit, merge } = fixture(t);
  write("initial");
  const fork = commit();
  const imported = "bench/catalog/already-checked.mjs";
  write(imported);
  const main = commit();
  const notImported = "bench/json-api/also-already-checked.mjs";
  write(notImported);
  const base = commit();
  git("switch", "--quiet", "-c", "topic", fork);
  write("docs/topic.md");
  commit();
  git("merge", "--quiet", "--no-ff", "--no-commit", main);
  const resolution = "bench/fullstack/apps/rails/merge-only.rb";
  write(resolution);
  const head = merge(commit());
  const paths = await eventPaths(pushEvent(head, "catalog.yml", base), cwd, env, {
    workflow: "catalog", fetchRuns: () => workflowRuns(successfulPush(base)),
  });
  assert.deepEqual(paths, [resolution, "docs/topic.md"]);
  assert.deepEqual(selectScope(allApps, paths), { apps: ["rails"], json: false });
});

test("manual and called workflows do not look up a main push base", async t => {
  const { cwd, env, write, commit } = fixture(t);
  write("initial");
  const head = commit();
  const event = pushEvent(head, "benchmark-evidence.yml");
  let calls = 0;
  const options = { workflow: "evidence", fetchRuns: () => { calls++; return workflowRuns(); } };
  assert.equal(await eventPaths({ ...event, GITHUB_EVENT_NAME: "workflow_dispatch" }, cwd, env, options), undefined);
  assert.equal(await eventPaths(pushEvent(head, "caller.yml"), cwd, env, options), undefined);
  assert.equal(calls, 0);
});

test("PR and multi-commit push diffs see inputs beyond the hosted path-filter limit", async t => {
  const { cwd, env, git, write, commit, merge } = fixture(t);
  write("initial");
  const base = commit();
  git("switch", "--quiet", "--detach", base);
  for (let i = 0; i < 301; i++) write("aaa-unrelated/" + i);
  const input = "bench/fullstack/native-trace-cost.mjs";
  write(input);
  const before = commit();
  write("zzz-unrelated");
  const head = commit();
  const events = [prEvent(merge(head)), pushEvent(head, "benchmark-evidence.yml", before)];
  for (const event of events) {
    const paths = await eventPaths(event, cwd, env, { workflow: "evidence", fetchRuns: () => workflowRuns(successfulPush(base)) });
    assert.equal(paths.length, 303);
    assert.equal(paths[301], input);
    assert.deepEqual(selectScope(allApps, paths), { apps: allApps, json: true });
    assert.equal(selectEvidence(paths), true);
    assert.equal(selectKernel(paths), true);
  }
});

// The benchmark gates run on the framework CI's Node line and the release workflow's artifact
// pin, so moving either is one edit and a literal Node or tag cannot drift back in. Each job that
// needs Node or uploads evidence is named, so dropping its step fails instead of falling back to
// the runner's default Node or losing that job's artifacts.
const toolchainJobs = {
  "catalog.yml": { node: ["scope", "harness", "parity", "json-harness", "json-aot"], upload: ["parity", "json-aot"] },
  "benchmark-evidence.yml": { node: ["scope", "evidence-tools", "evidence", "kernel"], upload: ["evidence-tools"] },
  "request-cost.yml": { node: ["prepare", "read", "request-cost"], upload: ["prepare", "read"] },
};

test("Benchmark Evidence names its Git artifact by build inputs and attempt, and reuses it by immutable ID", () => {
  const workflow = parse(readFileSync(new URL(".github/workflows/benchmark-evidence.yml", root), "utf8"));
  const producer = workflow.jobs["evidence-tools"];
  const upload = producer.steps.find((step) => step.id === "upload");
  const download = workflow.jobs.evidence.steps.find((step) => step.id === "download");
  assert.equal(upload.if, "steps.export.outcome == 'success'");
  assert.equal(upload.with.name, "evidence-git-v1-${{ steps.export.outputs.input_key }}-${{ github.run_attempt }}");
  assert.equal(producer.outputs.artifact, "${{ steps.upload.outputs.artifact-id }}");
  assert.equal(download.with["artifact-ids"], "${{ needs.evidence-tools.outputs.artifact }}");
  assert.equal(download.with.name, undefined);
});

test("The Git tools key changes only with the declared build inputs", { skip: process.platform !== "linux" }, (t) => {
  const folder = mkdtempSync(join(tmpdir(), "corten-evidence-tool-key-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const script = "scripts/benchmark-evidence-tools.sh";
  const apt = "bench/fullstack/apps/aspnet-aot/apt-update.sh";
  const recipe = "bench/workloads/test-tools.Dockerfile";
  const inputs = [script, apt, "scripts/benchmark-evidence-git.sh", recipe,
    ".github/workflows/benchmark-evidence.yml", `${recipe}.dockerignore`, "package-lock.json"];
  for (const file of inputs) {
    mkdirSync(dirname(join(folder, file)), { recursive: true });
    writeFileSync(join(folder, file), readFileSync(new URL(file, root)));
  }
  const base = `mcr.microsoft.com/playwright@sha256:${"a".repeat(64)}`;
  const key = (image) => execFileSync("bash", [script, "input-key", image],
    { cwd: folder, encoding: "utf8", timeout: 5000 }).trim();
  const original = key(base);
  assert.match(original, /^[a-f0-9]{64}$/);
  assert.notEqual(key(base.replace(/a$/, "b")), original);
  assert.equal(spawnSync("bash", [script, "input-key", base.replace(/a$/, "z")],
    { cwd: folder, timeout: 5000 }).status, 1);
  for (const input of inputs) {
    const target = join(folder, input);
    const bytes = readFileSync(target);
    writeFileSync(target, Buffer.concat([bytes, Buffer.from("\n")]));
    assert.notEqual(key(base), original, input);
    writeFileSync(target, bytes);
  }
  writeFileSync(join(folder, "unrelated.txt"), "not an input");
  assert.equal(key(base), original);
  const dockerfile = readFileSync(join(folder, recipe), "utf8");
  assert.ok(dockerfile.includes(`COPY ${apt} /tmp/update-apt.sh`));
  assert.match(dockerfile, /&& sh \/tmp\/update-apt\.sh \\\r?\n +&& apt-get .* install /);
});

function assertToolchain(workflows, pin) {
  for (const [name, required] of Object.entries(toolchainJobs)) {
    const jobs = workflows[name].jobs;
    for (const job of [...required.node, ...required.upload]) assert.ok(jobs[job], `${name} has no job ${job}`);
    for (const [job, { steps = [] }] of Object.entries(jobs)) {
      const node = steps.filter((step) => step.uses?.startsWith("actions/setup-node@"));
      const uploads = steps.filter((step) => step.uses?.startsWith("actions/upload-artifact@"));
      if (required.node.includes(job)) assert.ok(node.length > 0, `${name} ${job} sets up no Node`);
      if (required.upload.includes(job)) assert.ok(uploads.length > 0, `${name} ${job} uploads no artifact`);
      for (const step of node) {
        assert.equal(step.with?.["node-version-file"], ".node-version", `${name} ${job}`);
        assert.equal(step.with?.["node-version"], undefined, `${name} ${job}`);
      }
      for (const step of uploads) assert.equal(step.uses, pin, `${name} ${job}`);
    }
  }
}

test("Catalog, Benchmark Evidence and Request Cost take Node from .node-version and upload-artifact from release.yml's pin", () => {
  const read = (name) => parse(readFileSync(new URL(`.github/workflows/${name}`, root), "utf8"));
  const pins = new Set(Object.values(read("release.yml").jobs).flatMap((job) => job.steps ?? [])
    .map((step) => step.uses).filter((uses) => uses?.startsWith("actions/upload-artifact@")));
  assert.equal(pins.size, 1);
  const [pin] = pins;
  assert.match(pin, /^actions\/upload-artifact@[0-9a-f]{40}$/);
  const workflows = Object.fromEntries(Object.keys(toolchainJobs).map((name) => [name, read(name)]));
  assertToolchain(workflows, pin);

  // Each mutation leaves the rest of the workflow passing, so only the named job's gap fails.
  const without = (name, job, prefix) => {
    const copy = structuredClone(workflows);
    const steps = copy[name].jobs[job].steps;
    copy[name].jobs[job].steps = steps.filter((step) => !step.uses?.startsWith(prefix));
    assert.ok(copy[name].jobs[job].steps.length < steps.length);
    return copy;
  };
  const edit = (name, job, prefix, change) => {
    const copy = structuredClone(workflows);
    change(copy[name].jobs[job].steps.find((step) => step.uses?.startsWith(prefix)));
    return copy;
  };
  for (const [workflowSet, message] of [
    [without("catalog.yml", "parity", "actions/setup-node@"), /catalog\.yml parity sets up no Node/],
    [without("catalog.yml", "json-aot", "actions/upload-artifact@"), /catalog\.yml json-aot uploads no artifact/],
    [without("benchmark-evidence.yml", "kernel", "actions/setup-node@"), /benchmark-evidence\.yml kernel sets up no Node/],
    [without("benchmark-evidence.yml", "evidence-tools", "actions/setup-node@"), /benchmark-evidence\.yml evidence-tools sets up no Node/],
    [without("benchmark-evidence.yml", "evidence-tools", "actions/upload-artifact@"), /benchmark-evidence\.yml evidence-tools uploads no artifact/],
    [edit("catalog.yml", "json-harness", "actions/setup-node@", (step) => { step.with = { "node-version": 24 }; }), /catalog\.yml json-harness/],
    [edit("benchmark-evidence.yml", "evidence", "actions/setup-node@", (step) => { step.with["node-version"] = 26; }), /benchmark-evidence\.yml evidence/],
    [edit("catalog.yml", "json-aot", "actions/upload-artifact@", (step) => { step.uses = "actions/upload-artifact@v6"; }), /catalog\.yml json-aot/],
  ]) {
    assert.throws(() => assertToolchain(workflowSet, pin), message);
  }
});
