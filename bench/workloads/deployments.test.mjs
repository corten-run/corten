import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { deploymentSha256 } from "./deployments.mjs";

test("deployment digests order object keys and reject non-JSON values", () => {
  assert.equal(deploymentSha256({ a: 1, b: 2 }), deploymentSha256({ b: 2, a: 1 }));
  for (const bad of [undefined, NaN, Infinity, { value: undefined }]) assert.throws(() => deploymentSha256(bad));
});

test("both Laravel recipes pin the PHP 8.6 base, the PEAR installer and mbstring", () => {
  const base = "dunglas/frankenphp:1.14.3-php8.6-trixie@sha256:277a8773f66749cf56f64d645ac9277797dd9c7c7cc728f4c66eee5bc860143e";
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

test("the Fullstack Laravel recipe rebuilds the Livewire release its lock installs", () => {
  const app = new URL("../fullstack/apps/laravel/", import.meta.url);
  const recipe = readFileSync(new URL("Dockerfile", app), "utf8");
  const lock = JSON.parse(readFileSync(new URL("composer.lock", app), "utf8"));
  const { reference } = lock.packages.find(({ name }) => name === "livewire/livewire").source;
  assert.ok(recipe.includes(`https://github.com/livewire/livewire.git ${reference} `), "fetched commit");
  assert.ok(recipe.includes(`test "$(git rev-parse HEAD)" = ${reference} `), "checked commit");
});

test("Live Rails uses the reviewed Ruby image", () => {
  const recipe = readFileSync(new URL("../live/apps/rails/Dockerfile", import.meta.url), "utf8");
  assert.ok(recipe.includes("ruby:4.0.10-slim@sha256:"));
});

test("both Phoenix recipes pin the images for the advertised OTP patch and release OS", () => {
  // The Elixir tag names only the OTP major; the digest distinguishes patch releases.
  const expected = [
    "FROM elixir:1.20.5-otp-29@sha256:236299437b11381a951b01fb245507e3cd183e387b06096184aef3ded823b854 AS tools",
    "FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979",
  ];
  for (const suite of ["fullstack", "live"]) {
    const recipe = readFileSync(new URL(`../${suite}/apps/phoenix/Dockerfile`, import.meta.url), "utf8");
    assert.deepEqual(recipe.split(/\r?\n/).filter((line) => /^FROM (elixir|debian):/.test(line)), expected, suite);
  }
});

test("the Gin recipe and module use the reviewed Go builder and x/net version", () => {
  const builder = "golang:1.27.5-alpine3.25@sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa";
  const app = new URL("../fullstack/apps/gin/", import.meta.url);
  const recipe = readFileSync(new URL("Dockerfile", app), "utf8");
  assert.equal(recipe.split(/\r?\n/).find((line) => line.startsWith("FROM ")), `FROM ${builder} AS tools`);
  const mod = readFileSync(new URL("go.mod", app), "utf8");
  assert.match(mod, /^go 1\.27\.5\r?$/m);
  assert.match(mod, /^\s*golang\.org\/x\/net v0\.65\.0(?: \/\/ indirect)?\r?$/m);
});
