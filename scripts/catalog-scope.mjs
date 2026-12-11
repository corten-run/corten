// Exact paths only. Other workloads files can supply shared parity inputs.
const workloadFilesForCortenOnly = new Set(["README.md", "docs.mjs", "plan.mjs", "plan.test.mjs",
  "multicore/README.md", "multicore/topology.mjs", "multicore-topology.test.mjs",
  "CLOUD.md", "cloud-production.mjs", "droplet.mjs", "fleet.mjs", "fleet.test.mjs", "fleet-production.test.mjs",
  "fleet-pre-upload-tests.mjs", "fleet-provider-test-worker.mjs", "fleet-verify.mjs", "group-continuation.mjs",
  "ci.test.mjs", "cloud-account-diagnostics.test.mjs", "cloud-bootstrap.test.mjs", "cloud-bootstrap-execution.test.mjs",
  "cloud-control-controller.test.mjs", "cloud-controller.test.mjs",
  "cloud-failed-native.test.mjs", "cloud-fleet.test.mjs", "cloud-grouped-failure.test.mjs", "cloud-preplan-archive.test.mjs",
  "cloud-production.test.mjs", "cloud-provider-worker.test.mjs", "cloud-public-errors.test.mjs", "cloud-recovery.test.mjs",
  "cloud-setup-recovery.test.mjs"].map(name => "bench/workloads/" + name));
const fullstackStandaloneFiles = new Set(["README.md", "build.mjs", "droplet.mjs", "count-pairs.mjs", "count-perf.mjs",
  "count-pairs.test.mjs", "round.mjs", "round.test.mjs", "summarize.mjs"].map(name => "bench/fullstack/" + name));
// These tests are not Catalog driver inputs. Keep checks that build from the root context.
const liveTestsForCortenOnly = new Set([
  "bench/live/review.test.mjs", "bench/workloads/isolated/adapters/live-delivery.test.mjs",
  "bench/workloads/isolated/test-fixtures/live-campaign.mjs",
]);
const browserDOMVerifier = "bench/fullstack-browser/native-browser-dom.mjs";
const browserFilesForCortenOnly = new Set([browserDOMVerifier, "bench/fullstack-browser/native-responses.test.mjs",
  "bench/fullstack-browser/README.md", "bench/fullstack-browser/lifecycle-proof.test.mjs",
  "bench/fullstack-browser/LIFECYCLE.md"]);
// These exact files belong to separate Live builds or workload tests, not Catalog.
// Evidence and kernel still see all of them.
const notCatalogInputs = new Set([
  "bench/live/apps/leptos/Cargo.lock", "bench/live/apps/topcoat/Cargo.lock",
  "bench/live/apps/phoenix/mix.exs", "bench/live/apps/phoenix/mix.lock",
  "bench/live/apps/rails/Gemfile.lock", "bench/live/apps/rails/README.md",
  "bench/live/apps/laravel/composer.lock", "bench/live/apps/laravel/Dockerfile", "bench/live/apps/laravel/README.md",
  "bench/live/apps/laravel/test/inputs.mjs", "bench/workloads/deployments.test.mjs",
  "bench/workloads/cloud-account-settlement.test.mjs", "bench/workloads/cloud-account-settlement-fixture.mjs",
  "bench/workloads/isolated/host-lifetime-durability.test.mjs",
]);
const catalogShared = [".github/workflows/catalog.yml", "scripts/catalog-scope.mjs", "bench/load-tool.mjs",
  // The classic TypeScript compiler native replay's binding parser loads, and its package.
  "bench/typescript.mjs", "bench/package.json", "bench/package-lock.json",
  "bench/catalog", "bench/client-heavy", "bench/fullstack-browser", "bench/hardening",
  "bench/json-api", "bench/live", "bench/marketplace", "bench/mixed-production", "bench/workloads",
  // The catalog and marketplace checkers read these for every app.
  "bench/fullstack/apps/axum-maud/static/style.css", "bench/fullstack/apps/axum-maud/static/components.css",
];

export function selectCatalog(allApps, paths, { tooling, rustInputs, matches }) {
  if (paths === undefined) return { apps: allApps, json: true };
  const selected = new Set();
  let json = false;
  for (const path of paths) {
    if (notCatalogInputs.has(path)) continue;
    if (path === "scripts/catalog-leptos-tools.sh" || path === "scripts/ci-apparatus-tools.mjs") {
      selected.add("leptos");
    } else if (path === "scripts/ci-compiled-alert-network-events.py") {
      for (const peer of ["gin", "drogon", "topcoat", "leptos"]) selected.add(peer);
    } else if (path === "scripts/ci-compiled-alert-network-events.test.py") {
      selected.add("gin");
    } else if (path === "scripts/ci-docker-hub-mirror.sh" || path === "scripts/ci-docker-hub-mirror.mjs") {
      // A Corten parity selection starts the shared harness; the helper is not a JSON or app input.
      selected.add("corten");
    } else if (matches(path, rustInputs) || matches(path, ["bench/catalog/corten"])) {
      selected.add("corten");
    } else if (workloadFilesForCortenOnly.has(path) || fullstackStandaloneFiles.has(path) || browserFilesForCortenOnly.has(path)
      || liveTestsForCortenOnly.has(path)
      || path === "bench/catalog/README.md"
      || path === "bench/catalog/cleanup.test.mjs"
      || path === "bench/fullstack/server-refresh.md"
      || path === "bench/live/apps/corten/Cargo.lock" || path === "bench/marketplace/corten/Cargo.lock") {
      // Only Corten builds from the root context. Keep the harness and both JSON jobs.
      // The harness runs the cleanup test; neighboring Catalog files can be shared parity drivers.
      selected.add("corten");
      // The built Next.js parity test imports the Browser DOM verifier.
      if (path === browserDOMVerifier) selected.add("nextjs");
      json = true;
    } else if (matches(path, tooling) || matches(path, catalogShared)) {
      return { apps: allApps, json: true };
    } else if (path === "bench/fullstack/apps/ntex/Cargo.lock") {
      // ntex is a JSON API peer. Keep Catalog parity if it joins that matrix.
      if (allApps.includes("ntex")) selected.add("ntex");
      json = true;
    } else if (path.startsWith("bench/fullstack/apps/")) {
      const [, , , app, file] = path.split("/");
      if (!file || (app !== "aspnet-aot" && !allApps.includes(app))) return { apps: allApps, json: true };
      if (app === "aspnet-aot") json = true;
      else selected.add(app);
      // FastAPI's native and trace checks reuse the Express driver.
      if (path === "bench/fullstack/apps/express/check-native.mjs") selected.add("fastapi");
      // These Gin helpers also drive the other compiled apps' alert checks.
      if (/^bench\/fullstack\/apps\/gin\/(check-alerts|compiled-check|hydration-diagnostics)\.mjs$/.test(path)) {
        for (const peer of ["drogon", "topcoat", "leptos"]) selected.add(peer);
      }
    } else if (matches(path, ["bench/fullstack"])) {
      return { apps: allApps, json: true };
    }
  }
  return { apps: allApps.filter(app => selected.has(app)), json };
}
