import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { deploymentSha256 } from "./deployments.mjs";

test("deployment digests order object keys and reject non-JSON values", () => {
  assert.equal(deploymentSha256({ a: 1, b: 2 }), deploymentSha256({ b: 2, a: 1 }));
  for (const bad of [undefined, NaN, Infinity, { value: undefined }]) assert.throws(() => deploymentSha256(bad));
});

test("both Laravel recipes pin the PHP 8.6 base, the PEAR installer and mbstring", () => {
  const base = "dunglas/frankenphp:1.14.1-php8.6-trixie@sha256:73beb7cdadacdd8bfd1872de5c73ae8c7511a75fd07d98127ec1ac1a4560e9fe";
  const pear = [];
  for (const suite of ["fullstack", "live"]) {
    const recipe = readFileSync(new URL(`../${suite}/apps/laravel/Dockerfile`, import.meta.url), "utf8");
    const lines = recipe.split(/\r?\n/);
    const from = lines.flatMap((line, index) => line.startsWith("FROM ") ? [index] : []);
    assert.equal(lines[from[0]], `FROM ${base} AS ${suite === "fullstack" ? "php-tools" : "tools"}`, suite);
    if (suite === "fullstack") assert.deepEqual(from.slice(2).map((index) => lines[index]), ["FROM php-tools AS tools", "FROM tools"]);
    // Join each RUN instruction's continuation lines so the check sees the whole command.
    const runs = lines.slice(from[0] + 1, from[1]).join("\n").split(/\n(?=[A-Z]+ )/)
      .filter((instruction) => instruction.startsWith("RUN ")).map((instruction) => instruction.replace(/\\\n/g, " "));
    const install = runs.find((run) => run.includes("install-php-extensions "));
    assert.ok(install, `${suite}: install-php-extensions`);
    const extensions = install.slice(install.indexOf("install-php-extensions ")).split("&&")[0].trim().split(/\s+/);
    assert.ok(extensions.includes("mbstring"), `${suite}: install mbstring`);
    const url = install.match(/https:\/\/raw\.githubusercontent\.com\/pear\/pearweb_phars\/[0-9a-f]{40}\/install-pear-nozlib\.phar/)?.[0];
    const sha = install.match(/echo "([0-9a-f]{64})  \/tmp\/install-pear\.phar" \| sha256sum -c -/)?.[1];
    assert.ok(url && sha, `${suite}: pinned PEAR installer and checksum`);
    assert.ok(install.indexOf(url) < install.indexOf("install-php-extensions "), `${suite}: PEAR before extensions`);
    pear.push([url, sha]);
  }
  assert.deepEqual(pear[1], pear[0], "both recipes pin the same PEAR installer");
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
  const builder = "golang:1.27.5-alpine3.25@sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa";
  for (const [suite, stage] of [["fullstack", "tools"], ["live", "build"]]) {
    const app = new URL(`../${suite}/apps/gin/`, import.meta.url);
    const recipe = readFileSync(new URL("Dockerfile", app), "utf8");
    assert.equal(recipe.split(/\r?\n/).find((line) => line.startsWith("FROM ")), `FROM ${builder} AS ${stage}`, suite);
    const mod = readFileSync(new URL("go.mod", app), "utf8");
    assert.match(mod, /^go 1\.27\.5\r?$/m, suite);
    assert.match(mod, /^\s*golang\.org\/x\/net v0\.65\.0(?: \/\/ indirect)?\r?$/m, suite);
  }
});
