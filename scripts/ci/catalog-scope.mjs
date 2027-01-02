// Exact paths only. Other workloads files can supply shared parity inputs.
const workloadFilesForCortenOnly = new Set(["README.md", "ci.test.mjs"].map(name => "bench/workloads/" + name));
const fullstackStandaloneFiles = new Set(["README.md", "count-pairs.mjs", "count-perf.mjs",
  "count-pairs.test.mjs"].map(name => "bench/fullstack/" + name));
// These tests are not Catalog driver inputs. Keep checks that build from the root context.
const liveTestsForCortenOnly = new Set(["bench/live/review.test.mjs"]);
const browserFilesForCortenOnly = new Set(["bench/fullstack-browser/README.md", "bench/fullstack-browser/runner.test.mjs"]);
const standaloneCortenCargo = new Set([
  "bench/live/apps/corten/Cargo.toml", "bench/live/apps/corten/Cargo.lock",
  "bench/marketplace/corten/Cargo.toml", "bench/marketplace/corten/Cargo.lock",
]);
// These exact files belong to separate Live builds or workload tests, not Catalog.
// Evidence and kernel still see all of them.
const notCatalogInputs = new Set([
  "bench/live/apps/leptos/Cargo.lock", "bench/live/apps/topcoat/Cargo.lock",
  "bench/live/apps/phoenix/mix.exs", "bench/live/apps/phoenix/mix.lock",
  "bench/live/apps/rails/Gemfile.lock", "bench/live/apps/rails/README.md",
  "bench/live/apps/laravel/composer.lock", "bench/live/apps/laravel/Dockerfile", "bench/live/apps/laravel/README.md",
  "bench/live/apps/laravel/test/inputs.mjs", "bench/workloads/deployments.test.mjs",
]);
const catalogShared = [".github/workflows/catalog.yml", "scripts/ci/catalog-scope.mjs", "bench/load-tool.mjs", "bench/load-lead.js",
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
    if (path === "scripts/ci/catalog-leptos-tools.sh" || path === "scripts/ci/apparatus-tools.mjs") {
      selected.add("leptos");
    } else if (path === "scripts/ci/compiled-alert-network-events.py") {
      for (const peer of ["gin", "drogon", "topcoat", "leptos"]) selected.add(peer);
    } else if (path === "scripts/ci/compiled-alert-network-events.test.py") {
      selected.add("gin");
    } else if (path === "scripts/ci/docker-hub-mirror.sh" || path === "scripts/ci/docker-hub-mirror.mjs") {
      // A Corten parity selection starts the shared harness; the helper is not a JSON or app input.
      selected.add("corten");
    } else if (matches(path, rustInputs) || matches(path, ["bench/catalog/corten"])) {
      selected.add("corten");
    } else if (workloadFilesForCortenOnly.has(path) || fullstackStandaloneFiles.has(path) || browserFilesForCortenOnly.has(path)
      || liveTestsForCortenOnly.has(path)
      || path === "bench/catalog/README.md"
      || path === "bench/catalog/cleanup.test.mjs"
      || path === "bench/fullstack/server-refresh.md"
      || standaloneCortenCargo.has(path)) {
      // Only Corten builds from the root context. Keep the harness and both JSON jobs.
      // The harness runs the cleanup test; neighboring Catalog files can be shared parity drivers.
      selected.add("corten");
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
      // This Next.js test file covers the alert forms of all six JavaScript apps.
      if (path === "bench/fullstack/apps/nextjs/alerts-boundary.test.mjs") {
        for (const peer of ["nuxt", "react-router", "sveltekit", "astro", "tanstack-start"]) selected.add(peer);
      }
    } else if (matches(path, ["bench/fullstack"])) {
      return { apps: allApps, json: true };
    }
  }
  return { apps: allApps.filter(app => selected.has(app)), json };
}
