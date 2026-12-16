import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { deploymentSha256 } from "./deployments.mjs";

test("deployment digests order object keys and reject non-JSON values", () => {
  assert.equal(deploymentSha256({ a: 1, b: 2 }), deploymentSha256({ b: 2, a: 1 }));
  for (const bad of [undefined, NaN, Infinity, { value: undefined }]) assert.throws(() => deploymentSha256(bad));
});

test("both Laravel recipes pin the PHP 8.6 base and install mbstring", () => {
  const base = "dunglas/frankenphp:1.14.1-php8.6-trixie@sha256:73beb7cdadacdd8bfd1872de5c73ae8c7511a75fd07d98127ec1ac1a4560e9fe";
  for (const suite of ["fullstack", "live"]) {
    const recipe = readFileSync(new URL(`../${suite}/apps/laravel/Dockerfile`, import.meta.url), "utf8");
    const lines = recipe.split(/\r?\n/);
    const from = lines.flatMap((line, index) => line.startsWith("FROM ") ? [index] : []);
    assert.equal(lines[from[0]], `FROM ${base} AS ${suite === "fullstack" ? "php-tools" : "tools"}`, suite);
    if (suite === "fullstack") assert.deepEqual(from.slice(2).map((index) => lines[index]), ["FROM php-tools AS tools", "FROM tools"]);
    const install = lines.slice(from[0] + 1, from[1]).find((line) => /^(RUN|  &&) install-php-extensions /.test(line));
    assert.ok(install?.trim().split(/\s+/).includes("mbstring"), `${suite}: install mbstring`);
  }
});

test("Live Rails uses the reviewed Ruby image", () => {
  const recipe = readFileSync(new URL("../live/apps/rails/Dockerfile", import.meta.url), "utf8");
  assert.ok(recipe.includes("ruby:4.0.10-slim@sha256:"));
});

test("both Phoenix recipes pin the images for the advertised OTP patch and release OS", () => {
  // The Elixir tag names only the OTP major; the digest distinguishes patch releases.
  const expected = [
    "FROM elixir:1.20.5-otp-29@sha256:d1bb8fde23a55a659c2059417ce4ad099e3efc95e8b444315f5874877fccd02e AS tools",
    "FROM debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0",
  ];
  for (const suite of ["fullstack", "live"]) {
    const recipe = readFileSync(new URL(`../${suite}/apps/phoenix/Dockerfile`, import.meta.url), "utf8");
    assert.deepEqual(recipe.split(/\r?\n/).filter((line) => /^FROM (elixir|debian):/.test(line)), expected, suite);
  }
});

test("both Gin recipes and modules use the reviewed Go builder and x/net version", () => {
  const builder = "golang:1.27.5-alpine3.25@sha256:116c17d8c68fa18fe4d06e6701246279c4640780f2b45d91282fa33b3bc8e3b1";
  for (const [suite, stage] of [["fullstack", "tools"], ["live", "build"]]) {
    const app = new URL(`../${suite}/apps/gin/`, import.meta.url);
    const recipe = readFileSync(new URL("Dockerfile", app), "utf8");
    assert.equal(recipe.split(/\r?\n/).find((line) => line.startsWith("FROM ")), `FROM ${builder} AS ${stage}`, suite);
    const mod = readFileSync(new URL("go.mod", app), "utf8");
    assert.match(mod, /^go 1\.27\.5\r?$/m, suite);
    assert.match(mod, /^\s*golang\.org\/x\/net v0\.65\.0(?: \/\/ indirect)?\r?$/m, suite);
  }
});
