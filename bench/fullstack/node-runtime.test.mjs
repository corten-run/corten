import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const repo = new URL("../../", import.meta.url);
const trixie = "node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e";
const alpine = "node:26.15.1-alpine3.25@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33";
const source = (path) => readFileSync(new URL(path, repo), "utf8");
const nodeStages = (file) => [...source(file).matchAll(/^FROM (node:\S+)/gm)].map((match) => match[1]);

test("CI and refreshed application stages use the verified Node runtime", () => {
  assert.equal(source(".node-version").trim(), "26.15.1");
  for (const file of ["bench/fullstack/apps/express/Dockerfile", "bench/live/apps/express/Dockerfile",
    "bench/live/apps/laravel/Dockerfile"]) {
    assert.deepEqual(nodeStages(file), [trixie], file);
  }
});

test("Browser app stages and the Marketplace upstream use the verified Node images", () => {
  const apps = ["astro", "nextjs", "nuxt", "react-router", "sveltekit", "tanstack-start"];
  const files = [...apps.map((app) => `bench/fullstack/apps/${app}/Dockerfile`),
    "bench/fullstack/apps/sveltekit/Dockerfile.marketplace"];
  for (const file of files) assert.deepEqual(nodeStages(file), [trixie, trixie], file);
  assert.deepEqual(nodeStages("bench/fullstack/apps/laravel/Dockerfile"),
    ["node:26.15.1-trixie@sha256:92161bd46fb90ae229ff170d73c37f231bb152f52d2264b72b8ac5d00c760f21"]);
  const file = "bench/fullstack-browser/run.mjs";
  assert.deepEqual(source(file).match(/\bnode:\d[^"'\s]*/g), [trixie], file);
});

test("eligible benchmark helpers use exact stable image digests", () => {
  const files = ["bench/catalog/raw.mjs", "bench/catalog/cleanup.test.mjs", "bench/json-api/contract.mjs",
    "bench/marketplace/raw-contract.mjs",
    ".github/workflows/benchmark-evidence.yml", "bench/deployments/express-bun/pins.json",
    "bench/fullstack/apps/django/qualify-production.mjs", "examples/listings-feed/bench/run.mjs"];
  for (const file of files) {
    const images = [...source(file).matchAll(/\bnode:\d[^"'\s]*/g)].map((match) => match[0]);
    assert.ok(images.length > 0, file);
    for (const image of images) assert.ok([trixie, alpine].includes(image), `${file}: ${image}`);
  }
});
