import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const repo = new URL("../../", import.meta.url);
const trixie = "node:26.14.0-trixie-slim@sha256:0266f6c9d930c7e62881a56f737231ea23fc02b0e96703da0784a09032f71389";
const alpine = "node:26.14.0-alpine3.25@sha256:454d0b047f8c94058fee4e5c4c05c6ff84eb61989321c334cbb6f343f295a9eb";
const browserTrixie = "node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067";
const source = (path) => readFileSync(new URL(path, repo), "utf8");
const nodeStages = (file) => [...source(file).matchAll(/^FROM (node:\S+)/gm)].map((match) => match[1]);

test("CI and refreshed application stages use the verified Node runtime", () => {
  assert.equal(source(".node-version").trim(), "26.14.0");
  for (const file of ["bench/fullstack/apps/express/Dockerfile", "bench/live/apps/express/Dockerfile",
    "bench/live/apps/laravel/Dockerfile"]) {
    assert.deepEqual(nodeStages(file), [trixie], file);
  }
});

test("Browser-related app stages retain their Node pins pending an exact asset comparison", () => {
  const apps = ["astro", "nextjs", "nuxt", "react-router", "sveltekit", "tanstack-start"];
  const files = [...apps.map((app) => `bench/fullstack/apps/${app}/Dockerfile`),
    "bench/fullstack/apps/sveltekit/Dockerfile.marketplace"];
  for (const file of files) assert.deepEqual(nodeStages(file), [browserTrixie, browserTrixie], file);
  assert.deepEqual(nodeStages("bench/fullstack/apps/laravel/Dockerfile"),
    ["node:26.13.1-trixie@sha256:f8e5d4bb28fa55c74f1345166a082a10b7c68f22304350c1ce0d18358ae94996"]);
  for (const file of ["bench/fullstack-browser/run.mjs", "bench/fullstack-browser/native-controls.test.mjs"]) {
    assert.deepEqual(source(file).match(/\bnode:\d[^"'\s]*/g), [browserTrixie], file);
  }
});

test("eligible benchmark helpers use exact stable image digests", () => {
  const files = ["bench/catalog/raw.mjs", "bench/catalog/cleanup.test.mjs", "bench/json-api/contract.mjs",
    "bench/marketplace/raw-contract.mjs", "bench/live/run.mjs", "bench/nodelay/run.mjs",
    ".github/workflows/benchmark-evidence.yml", "bench/deployments/express-bun/pins.json",
    "bench/fullstack/apps/django/qualify-production.mjs", "examples/listings-feed/bench/run.mjs",
    ...["alloc-faults", "conform", "flood-memory", "harden", "run-all"].map((name) => `bench/fullstack/${name}.mjs`)];
  for (const file of files) {
    const images = [...source(file).matchAll(/\bnode:\d[^"'\s]*/g)].map((match) => match[0]);
    assert.ok(images.length > 0, file);
    for (const image of images) assert.ok([trixie, alpine].includes(image), `${file}: ${image}`);
  }
});
