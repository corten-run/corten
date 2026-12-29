import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { parse as parseYaml } from "yaml";
import { imageBuildTimeoutMs as catalogBuildTimeoutMs } from "../catalog/contract.mjs";
import { imageBuildTimeoutMs as marketplaceBuildTimeoutMs } from "../marketplace/run-contract.mjs";
import { nativeDeployment } from "../mixed-production/source-audit.mjs";

const repo = fileURLToPath(new URL("../..", import.meta.url));

const rustDockerfiles = [
  "bench/fullstack/apps/axum-maud/Dockerfile",
  "bench/fullstack/apps/leptos/Dockerfile",
  "bench/fullstack/apps/topcoat/Dockerfile",
  "bench/catalog/corten/Dockerfile",
  "bench/live/apps/corten/Dockerfile",
  "bench/marketplace/corten/Dockerfile",
  "bench/live/apps/corten/Dockerfile.parity",
  "bench/live/apps/leptos/Dockerfile",
  "bench/live/apps/topcoat/Dockerfile",
];

/** Comparison apps, which take a release the day it is out (CONTRIBUTING.md, Comparison apps). */
const comparisonDockerfiles = [
  ...rustDockerfiles.filter((file) => !file.includes("/corten/")),
  "bench/fullstack/apps/ntex/Dockerfile",
  "bench/fullstack/apps/proa/Dockerfile",
];

/** Docker's logical instruction lines, without comments or continuation whitespace. */
const instructionsOf = (/** @type {string} */ text) => text.replace(/\r/g, "").split("\n")
  .filter((line) => !/^\s*#/.test(line)).join("\n").replace(/\\\n/g, " ").replace(/[ \t]+/g, " ")
  .split("\n").map((line) => line.trim()).filter(Boolean);

/** The mount options, before the command of a RUN instruction. */
const mountsOf = (/** @type {string} */ line) => [...line.matchAll(/--mount=(\S+)/g)]
  .map((match) => Object.fromEntries(match[1].split(",").map((option) => option.split("="))));

for (const file of rustDockerfiles) {
  test(`${file}: the target cache has an explicit locked id`, () => {
    const targets = instructionsOf(readFileSync(join(repo, file), "utf8")).flatMap(mountsOf)
      .filter((mount) => mount.type === "cache" && mount.target?.endsWith("/target"));
    assert.equal(targets.length, 1, "one target cache per app image");
    assert.ok(targets[0].id, "the target cache has no id");
    assert.doesNotMatch(targets[0].id, /^[a-z][a-z0-9_-]*-target$/, "the id cannot collide with a generated app's <name>-target");
    assert.equal(targets[0].sharing, "locked", "builds of the same app take turns");
  });
}

for (const file of new Set([...rustDockerfiles, ...comparisonDockerfiles])) {
  test(`${file}: cargo shares its whole home, including the package-cache lock`, () => {
    let home;
    let runs = 0;
    for (const line of instructionsOf(readFileSync(join(repo, file), "utf8"))) {
      if (line.startsWith("FROM ")) home = undefined;
      if (line.startsWith("ENV ")) home = /(?:^| )CARGO_HOME=(\S+)/.exec(line)?.[1] ?? home;
      if (!line.startsWith("RUN ") || !/\bcargo (?:install|build|leptos)\b/.test(line)) continue;
      runs += 1;
      const mounts = mountsOf(line);
      assert.ok(!mounts.some((mount) => /\/usr\/local\/(?:cargo|rustup)(?:\/|$)/.test(mount.target)), "do not cache only the registry or hide the installed tools/toolchain");
      const cargo = mounts.filter((mount) => mount.type === "cache" && mount.target === "/var/cache/cargo");
      assert.equal(cargo.length, 1, "mount the whole cargo home");
      // What a comparison app's build leaves in this home never reaches one of Corten's builds.
      assert.equal(cargo[0].id ?? cargo[0].target, comparisonDockerfiles.includes(file) ? "bench-comparison.cargo" : "/var/cache/cargo",
        "one downloaded-crate cache for comparison apps, and another for Corten's");
      assert.equal(cargo[0].sharing ?? "shared", "shared", "Cargo's own package-cache lock coordinates downloads");
      assert.equal(/\bCARGO_HOME=(\S+) cargo\b/.exec(line)?.[1] ?? home, "/var/cache/cargo", "cargo uses the mounted home");
      if (/\bcargo install\b/.test(line)) assert.match(line, / --root \/usr\/local\/cargo(?: |$)/, "installed CLI binaries stay in the tools image, outside the cache mount");
    }
    assert.ok(runs > 0, "the build's cargo commands were checked");
  });
}

// A comparison app takes a release the day it is out (CONTRIBUTING.md, Comparison apps), and what a
// build leaves in a cache reaches every build that mounts it. A mount without an id has its target's.
test("no comparison app shares a build cache with a Corten build", () => {
  const corten = new Set(), comparison = new Map();
  const files = ["bench", "examples"].flatMap((folder) => readdirSync(join(repo, folder), { recursive: true, encoding: "utf8" })
    .map((file) => `${folder}/${file.replaceAll("\\", "/")}`))
    .filter((file) => /\/(?:[\w-]+\.)?Dockerfile(?:\.\w+)?$/.test(file) && !/\/(?:node_modules|target)\/|\.dockerignore$/.test(file));
  for (const file of [...files, "crates/corten-cli/template/Dockerfile"]) {
    for (const mount of instructionsOf(readFileSync(join(repo, file), "utf8")).flatMap(mountsOf).filter((mount) => mount.type === "cache")) {
      const id = mount.id ?? mount.target;
      if (/^bench\/(?:fullstack|live)\/apps\/(?!corten\/)/.test(file)) comparison.set(id, file);
      else corten.add(id);
    }
  }
  assert.ok(corten.size > 0 && comparison.size > 0, "both kinds of image were found");
  for (const [id, file] of comparison) assert.ok(!corten.has(id), `${file} shares ${id} with a Corten build`);
});

test("unrelated Rust app images never share a target cache id", () => {
  const ids = new Map();
  for (const file of rustDockerfiles) {
    for (const mount of instructionsOf(readFileSync(join(repo, file), "utf8")).flatMap(mountsOf)
      .filter((mount) => mount.type === "cache" && mount.target?.endsWith("/target"))) {
      const id = mount.id ?? mount.target;
      assert.ok(!ids.has(id), `${file} shares ${id} with ${ids.get(id)}`);
      ids.set(id, file);
    }
  }
});

test("server recipes use the refreshed production toolchain", () => {
  const python = "python:3.15.3-slim@sha256:0f67aa500f18586fe4e9bb124c4431661e28e5254fddab76027fc8b8fc751b8a";
  const maven = "maven:3.10-eclipse-temurin-27@sha256:d83a21e811015316979636601b39ad091a98b3dd544268e4ebb3521401daa6b4";
  for (const [name, expected] of Object.entries({ spring: maven, django: python, fastapi: python })) {
    const dockerfile = readFileSync(join(repo, "bench/fullstack/apps", name, "Dockerfile"), "utf8");
    const image = /^FROM (\S+)/m.exec(dockerfile)?.[1];
    assert.equal(image, expected, name);
    assert.match(image, /@sha256:[a-f0-9]{64}$/, `${name}: immutable image required`);
  }
});

test("Spring's Catalog and Mixed recipes use the same pinned base images", () => {
  const images = (file) => [...readFileSync(join(repo, "bench/fullstack/apps/spring", file), "utf8")
    .matchAll(/^FROM (\S+)/gm)].map(([, image]) => image);
  const catalog = images("Dockerfile");
  assert.equal(catalog.length, 2);
  assert.deepEqual(images("Dockerfile.mixed"), catalog);
  for (const image of catalog) assert.match(image, /@sha256:[a-f0-9]{64}$/);
});

test("ASP.NET production images and Catalog checks use the same pinned SDK", () => {
  const [aspnet, aot, live] = ["fullstack/apps/aspnet", "fullstack/apps/aspnet-aot", "live/apps/aspnet"]
    .map((app) => instructionsOf(readFileSync(join(repo, "bench", app, "Dockerfile"), "utf8"))
      .filter((line) => line.startsWith("FROM ")));
  const sdk = "mcr.microsoft.com/dotnet/sdk:11.0.101@sha256:2a660309f71c98a08ed4f643fa97af262918c1ceb692121c05b08ad9b5e36e01";
  assert.match(sdk, /^mcr\.microsoft\.com\/dotnet\/sdk:11\.0\.101@sha256:[0-9a-f]{64}$/);
  for (const recipe of [aspnet, aot, live]) {
    assert.equal(recipe.length, 2);
    assert.equal(recipe[0], `FROM ${sdk} AS build`);
  }
  assert.match(aspnet[1], /^FROM mcr\.microsoft\.com\/dotnet\/aspnet:11\.0\.1@sha256:[0-9a-f]{64}$/);
  assert.equal(aspnet[1], live[1]);
  assert.match(aot[1], /^FROM mcr\.microsoft\.com\/dotnet\/runtime-deps:11\.0\.1@sha256:[0-9a-f]{64}$/);
  const workflow = parseYaml(readFileSync(join(repo, ".github/workflows/catalog.yml"), "utf8"));
  for (const [app, job, name] of [
    ["aspnet", "parity", "Test native Razor alert persistence and render failures"],
    ["aspnet-aot", "json-aot", "Test reflection-disabled native record sources"],
  ]) {
    const step = workflow.jobs[job].steps.find((step) => step.name === name);
    assert.ok(step, `${app}: native CI test required`);
    const images = step.run.match(/mcr\.microsoft\.com\/dotnet\/sdk:\S+/g);
    assert.deepEqual(images, [sdk], `${app}: native CI and production SDK differ`);
  }
});

test("JavaScript images install the locked dependencies before building", () => {
  for (const name of ["astro", "express", "nuxt", "react-router", "sveltekit", "tanstack-start"]) {
    const lines = instructionsOf(readFileSync(join(repo, "bench/fullstack/apps", name, "Dockerfile"), "utf8"));
    const npm = lines.filter(line => line.startsWith("RUN ")).flatMap(line => line.slice(4).split(" && "));
    const expected = ["npm ci --no-audit --no-fund"];
    if (name !== "express") expected.push("npm run build");
    if (["astro", "react-router", "sveltekit"].includes(name)) expected.push("npm prune --omit=dev");
    assert.deepEqual(npm, expected, name);
  }
});

const phoenixOtpStamp = `elixir -e 'File.cp!(Path.join([to_string(:code.root_dir()), "releases", System.otp_release(), "OTP_VERSION"]), "_build/prod/rel/item_page/releases/OTP_VERSION")'`;

test("Phoenix stamps the release with the builder's OTP version immediately after mix release", () => {
  const text = readFileSync(join(repo, "bench/fullstack/apps/phoenix/Dockerfile"), "utf8");
  const expected = [
    "RUN mix deps.get --only prod",
    "RUN mix deps.compile",
    "RUN mix compile && mix esbuild.install --if-missing && mix assets.deploy && mix release && " + phoenixOtpStamp,
  ];
  const setup = ["RUN mix local.hex --force && mix local.rebar --force"];
  for (const [index, source] of [
    text,
    text.replace(phoenixOtpStamp, phoenixOtpStamp.replace("File.cp!", "File.write!")),
    text.replace("mix release", "CORTEN_TEST_RELEASE").replace(phoenixOtpStamp, "mix release").replace("CORTEN_TEST_RELEASE", phoenixOtpStamp),
    text.replace(phoenixOtpStamp, phoenixOtpStamp + " && mix release"),
    text.replace("FROM debian:", "FROM build AS rebuilt\nRUN mix compile && mix release --overwrite\nFROM debian:"),
    text.replace("FROM debian:", "FROM build AS assets\nRUN mix assets.deploy\nFROM debian:"),
  ].entries()) {
    const lines = instructionsOf(source);
    const start = lines.indexOf("FROM tools AS build");
    const end = lines.findIndex((line, i) => i > start && line.startsWith("FROM "));
    assert.ok(start >= 0 && end > start);
    const commands = lines.slice(start, end).filter(line => line.startsWith("RUN "));
    const outside = lines.filter((line, i) => (i < start || i >= end) && /^RUN .*\bmix\b/i.test(line));
    if (index === 0) assert.deepEqual([commands, outside], [expected, setup]);
    else assert.notDeepEqual([commands, outside], [expected, setup]);
  }
});

const nextImageInstall = /^timeout --verbose --kill-after=10s 10m (npm ci --no-audit --no-fund) --fetch-timeout=60000 --loglevel=http$/;
const nextInstallInputs = ["WORKDIR /app", "ENV NEXT_TELEMETRY_DISABLED=1", "COPY package.json package-lock.json ./"];
const springImageMaven = /^timeout --verbose --kill-after=(\d+[smh]?) (\d+[smh]?) mvn -B ([\w:.=-]+(?: [\w:.=-]+)*)$/;

function checkNextInstall(/** @type {string[]} */ lines) {
  const install = lines.findIndex((line) => line.startsWith("RUN ") && nextImageInstall.test(line.slice(4)));
  assert.ok(install >= 0, "expected the exact Next.js image install with no RUN mount");
  assert.ok(install < lines.indexOf("COPY . .") && install < lines.indexOf("RUN npm run build"),
    "expected the Next.js image install before app source and build");
  assert.equal(lines.filter((line) => /^RUN .*\bnpm ci\b/.test(line)).length, 1);
  // Inspect raw instructions including RUN mounts.
  // No source, npm configuration, or extra ENV/ARG can reach the logged install.
  assert.match(lines[0], /^FROM \S+ AS build$/);
  assert.deepEqual(lines.slice(1, install), nextInstallInputs, "expected only the Next.js install inputs");
}

test("Next.js bounds the locked image install before copying app source or building", () => {
  const lines = instructionsOf(readFileSync(join(repo, "bench/fullstack/apps/nextjs/Dockerfile"), "utf8"));
  checkNextInstall(lines);
  const manifestCopy = nextInstallInputs.at(-1);
  assert.throws(() => checkNextInstall(lines.filter((line) => line !== manifestCopy)), /only the Next.js install inputs/);
  assert.throws(() => checkNextInstall(lines.map((line) => line === manifestCopy ? "COPY . ." : line)), /before app source and build/);
  assert.throws(() => checkNextInstall(lines.map((line) => line.replace(/^RUN timeout /, "RUN --mount=type=bind,target=/app timeout "))),
    /exact Next.js image install with no RUN mount/);
});

// Maven's retries of a 429 or 503 are per request (.mvn/maven.config), and a cold Spring build makes
// hundreds of them, so every Maven run in the image and in hosted CI also has its own positive bound,
// which ends inside the image build or step that directly contains it, with time left to report the
// transfer it stopped on (#1763). The parity job's timeout-minutes also covers the sum of Spring's
// bounded steps and image builds in it. These checks guard against accidental changes, not against a
// deliberately adversarial rewrite such as a shell function that shadows timeout or a Docker call
// spelled another way.
const springRetries = [
  "-Daether.transport.http.retryHandler.count=4",
  "-Daether.transport.http.retryHandler.interval=10000",
  "-Daether.transport.http.retryHandler.intervalMax=40000",
];
// Maven Central is reached through Google's public mirror of it (#1763): Central rate limited hosted
// runners past every bounded retry. maven.config names the app's own settings by Maven's root
// directory, so the transport proof's copies, run with -f from another directory, each read their
// own, and its strict checksums fail a download whose bytes do not match the checksum the mirror
// serves, or that has none. The coordinates and versions Maven resolves are unchanged; only the
// host is.
const springSettings = "--settings=${session.rootDirectory}/.mvn/settings.xml";
const springConfig = [...springRetries, springSettings, "--strict-checksums"];
const springMirror = { id: "google-maven-central", mirrorOf: "central", url: "https://maven-central.storage-download.googleapis.com/maven2/" };
const springInstallInputs = ["WORKDIR /src", "COPY pom.xml ./", "COPY .mvn ./.mvn"];
const springTestBuild = "docker build --target build -t cb-spring-tests bench/fullstack/apps/spring";
const springTestMaven = /^docker run --rm --cpus 2 --memory 2g --mount type=volume,source=cb-spring-m2,target=\/root\/\.m2 cb-spring-tests timeout --verbose --kill-after=(\d+[smh]?) (\d+[smh]?) mvn -B test$/;
const springProofMaven = /^timeout --verbose --kill-after=(\d+[smh]?) "\$maven_seconds" mvn -B -f "\$project\/pom\.xml" "-Dtest=\$suite" -DfailIfNoTests=true test "\$@" \|\| status=1$/;

const springProofProbes = [
  "run_probe mvc MarketplaceDisconnectHttpTest || result=1",
  "run_probe webflux WebFluxDisconnectHttpTest -Dscope=test dependency:tree || result=1",
];

/**
 * How many times a Dockerfile or script names a word, past comment lines, quotes and backslashes:
 * alone or by path, never inside a longer name such as the .mvn directory.
 */
function wordCount(/** @type {string} */ text, /** @type {string} */ word) {
  const plain = text.replace(/\r/g, "").split("\n").filter((line) => !/^\s*#/.test(line)).join("\n").replace(/["'\\]/g, "");
  return plain.match(new RegExp(`(?<![\\w.])${word}(?![\\w.])`, "g"))?.length ?? 0;
}

/** Seconds in a timeout(1) duration: a number with an optional s, m or h, above zero (0 disables it). */
function durationSeconds(/** @type {string} */ value) {
  const match = /^(\d+)([smh]?)$/.exec(value);
  assert.ok(match, `unexpected duration ${value}`);
  const seconds = Number(match[1]) * ({ "": 1, s: 1, m: 60, h: 3600 })[/** @type {"" | "s" | "m" | "h"} */ (match[2])];
  assert.ok(seconds > 0, `duration ${value} is not positive, so it bounds nothing`);
  return seconds;
}

/** A step's timeout-minutes, in seconds. */
function stepSeconds(/** @type {{ "timeout-minutes"?: unknown }} */ step) {
  const minutes = step["timeout-minutes"];
  assert.ok(Number.isInteger(minutes) && Number(minutes) > 0, `step timeout-minutes ${minutes} is not a positive integer`);
  return Number(minutes) * 60;
}

/**
 * A shell script's commands as sh runs them: a comment line dropped (it never continues), a line
 * ending in a backslash joined to the next, runs of spaces made one.
 */
function shellCommandsOf(/** @type {string} */ text) {
  /** @type {string[]} */
  const commands = [];
  let continued = false;
  for (const raw of text.replace(/\r/g, "").split("\n")) {
    // A backslash continues the line only as its last character, as in the shell: one followed by a
    // space escapes the space and ends the command there.
    const joins = raw.endsWith("\\");
    const line = raw.replace(/[ \t]+/g, " ").trim();
    if (!continued && line.startsWith("#")) continue;
    const body = joins ? line.slice(0, -1).trim() : line;
    if (continued) commands[commands.length - 1] = `${commands.at(-1)} ${body}`.trim();
    else commands.push(body);
    continued = joins;
  }
  return commands.filter(Boolean);
}

/**
 * Spring's Maven runs in its Dockerfile, in order: each RUN (in any case) that is exactly one Maven
 * command under a positive bound and kill grace. The Dockerfile names mvn only in those, and they are
 * the dependency and package commands in order: none added, none missing.
 */
function springMavenRuns(/** @type {string} */ dockerfile) {
  const maven = instructionsOf(dockerfile).filter((line) => /^run /i.test(line)).flatMap((line) => {
    const bounded = springImageMaven.exec(line.slice(4));
    return bounded ? [{ args: bounded[3], seconds: durationSeconds(bounded[2]) + durationSeconds(bounded[1]) }] : [];
  });
  assert.equal(wordCount(dockerfile, "mvn"), maven.length, "spring: its Dockerfile runs Maven outside one exact positive bound");
  assert.deepEqual(maven.map((m) => m.args), ["dependency:go-offline", "package -DskipTests"],
    "spring: its Dockerfile must run its two Maven commands one for one and in order");
  return maven;
}

/** Seconds Spring's image can spend in Maven: each RUN's bound plus its kill grace, as the Dockerfile has them. */
const springMavenSeconds = (/** @type {string} */ dockerfile) => springMavenRuns(dockerfile).reduce((sum, run) => sum + run.seconds, 0);

/** The longest a single request can wait between retries under Resolver 2's Apache transport. */
function springRequestWaitSeconds(/** @type {string[]} */ lines) {
  const value = (/** @type {string} */ key) => {
    const line = lines.find((l) => l.startsWith(`-Daether.transport.http.retryHandler.${key}=`));
    assert.ok(line, `maven.config sets no ${key}`);
    return Number(line.split("=")[1]);
  };
  const [count, interval, max] = [value("count"), value("interval"), value("intervalMax")];
  // Retry n waits Retry-After, or else n * interval; a wait above intervalMax, or n above count, stops.
  let linear = 0;
  for (let n = 1; n <= count && n * interval <= max; n++) linear += n * interval;
  return Math.max(linear, count * max) / 1000;
}

/**
 * Spring's Maven settings past their header (the XML declaration and one comment), byte for byte:
 * one mirror, of Central only, at Google's URL, and nothing else. Exact text rather than a parse,
 * so no XML form (a CDATA, a namespace prefix, a space in a tag, an element such as `blocked` or
 * `mirrorOfLayouts`) can change what Maven does and still pass.
 */
const springSettingsBody = `<settings xmlns="http://maven.apache.org/SETTINGS/1.2.0"
          xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
          xsi:schemaLocation="http://maven.apache.org/SETTINGS/1.2.0 https://maven.apache.org/xsd/settings-1.2.0.xsd">
  <mirrors>
    <mirror>
      <id>${springMirror.id}</id>
      <name>Google's mirror of Maven Central</name>
      <mirrorOf>${springMirror.mirrorOf}</mirrorOf>
      <url>${springMirror.url}</url>
    </mirror>
  </mirrors>
</settings>
`;

/**
 * Spring's .mvn: maven.config's lines exactly (retries, the app's settings and strict checksums),
 * and settings that are an XML declaration, one comment of printable ASCII, tabs and newlines with
 * no markup, no `--` and no closing `-` (so XML 1.0 reads it as one comment), then exactly
 * `springSettingsBody`: one mirror, of Central only, at Google's URL, and nothing else. Only CRLF
 * line ends are read as LF: a bare CR is kept, so it fails the comparison instead of being dropped
 * from text an XML reader would see as a line break.
 */
function checkSpringMaven(/** @type {string[]} */ config, /** @type {string} */ settings) {
  assert.deepEqual(config, springConfig, "Spring's maven.config changed: its retries, its settings or its strict checksums");
  const text = settings.replace(/\r\n/g, "\n");
  const head = /^<\?xml version="1\.0" encoding="UTF-8"\?>\n<!--([\t\n\x20-\x3B=?-~]*)-->\n/.exec(text);
  assert.ok(head && !head[1].includes("--") && !head[1].endsWith("-"), "Spring's Maven settings do not start with their declaration and one plain comment");
  assert.equal(text.slice(head[0].length), springSettingsBody,
    "Spring's Maven reaches Central other than through Google's mirror alone, or its settings declare more than its mirror");
}

function checkSpringInstall(/** @type {string[]} */ lines, inputs = springInstallInputs) {
  const install = lines.findIndex((line) => line.startsWith("RUN ") && springImageMaven.exec(line.slice(4))?.[3] === "dependency:go-offline");
  assert.ok(install >= 0, "expected the exact bounded Spring dependency download with no RUN mount");
  assert.equal(lines.filter((line) => /^RUN .*\bdependency:go-offline\b/.test(line)).length, 1);
  assert.match(lines[0], /^FROM \S+ AS build$/);
  assert.deepEqual(lines.slice(1, install), inputs, "expected only the Spring dependency inputs");
}

/** Seconds the native Spring test step can spend in Maven: the test stage's image build, then its one bounded test run. */
function springTestStepSeconds(/** @type {{ run: string }} */ step, /** @type {number} */ imageSeconds) {
  const commands = shellCommandsOf(step.run);
  const maven = commands.filter((command) => springTestMaven.test(command));
  assert.equal(maven.length, 1, "the native Spring tests run Maven outside one exact positive bound");
  const tests = /** @type {RegExpExecArray} */ (springTestMaven.exec(maven[0]));
  assert.equal(wordCount(step.run, "mvn"), 1, "the native Spring test step runs Maven in more than its one bounded command");
  assert.deepEqual(commands, [springTestBuild, maven[0]], "the native Spring test step runs only its test-stage build, then its bounded tests");
  return imageSeconds + durationSeconds(tests[2]) + durationSeconds(tests[1]);
}

/**
 * The transport proof's Maven runs: how many, and each one's bound and kill grace. The script names
 * mvn only in its one bounded command, inside run_probe, and calls run_probe only as its two probes.
 * The bound is a variable, set once to a positive number before the first probe and read only by
 * the Maven command, so no later assignment, export or second setting can change it.
 */
function springProof(/** @type {string} */ script) {
  const commands = shellCommandsOf(script);
  const maven = commands.filter((command) => springProofMaven.test(command));
  assert.equal(maven.length, 1, "the proof runs Maven outside its exact positive bound");
  const run = /** @type {RegExpExecArray} */ (springProofMaven.exec(maven[0]));
  assert.equal(wordCount(script, "mvn"), 1, "the proof runs Maven in more than its one bounded command");
  assert.deepEqual(commands.filter((command) => wordCount(command, "run_probe") > 0), ["run_probe() {", ...springProofProbes],
    "the proof names run_probe only in its definition and its two probes");
  const settings = commands.filter((command) => command !== maven[0] && command.includes("maven_seconds"));
  assert.equal(settings.length, 1, "the proof sets maven_seconds once and reads it only in its Maven command");
  const bound = /^maven_seconds=(\d+)$/.exec(settings[0]);
  assert.ok(bound, `the proof sets maven_seconds other than to a number: ${settings[0]}`);
  assert.ok(commands.indexOf(settings[0]) < commands.indexOf(springProofProbes[0]), "the proof sets maven_seconds before its first probe");
  // Each copy builds with the app's .mvn, so its Maven retries each 429 or 503, reaches Central through
  // Google's mirror and checks checksums strictly, as the image does.
  for (const mode of ["mvc", "webflux"]) {
    const copy = `cp -R "$app/.mvn" "$work/${mode}/"`;
    assert.ok(commands.includes(copy) && commands.indexOf(copy) < commands.indexOf(springProofProbes[0]),
      `the proof copies .mvn into its ${mode} project before its first probe`);
  }
  return { runs: springProofProbes.length, bound: durationSeconds(bound[1]), seconds: durationSeconds(bound[1]) + durationSeconds(run[1]) };
}

/** The proof step runs Maven only through the proof script, never directly, and runs that script once. */
function checkSpringProofStep(/** @type {{ run: string }} */ step) {
  const commands = shellCommandsOf(step.run);
  assert.equal(wordCount(step.run, "mvn"), 0, "the proof step runs Maven outside the proof script");
  assert.equal(wordCount(step.run, "build"), 0, "the proof step builds an image");
  assert.equal(wordCount(step.run, "timeout"), 0, "the proof step bounds its run outside the proof script's own limits");
  assert.deepEqual(commands.filter((command) => wordCount(command, "run.sh") > 0), ["exec sh /proof/run.sh /src /evidence"],
    "the proof step runs the proof script exactly once");
}

/**
 * Whether the shared Catalog and Marketplace launcher (bench/catalog/output.mjs) stops a command at
 * the timeout its caller passed: one deadline timer, on the parameter as given, never reassigned.
 * Its command function sets two timers, that deadline and the pipe release a stop arms, and no other.
 */
function launcherForwards(/** @type {string} */ source) {
  const start = source.indexOf("async function command("), end = source.indexOf("\n  return { command,", start);
  const body = start >= 0 && end > start ? source.slice(start, end) : "";
  return (source.match(/async function command\(binary, args, \{ timeout = \d+, /g) ?? []).length === 1 &&
    (body.match(/\bsetTimeout\(/g) ?? []).length === 2 && body.split("release = setTimeout(() => {").length === 2 &&
    body.split('timer = setTimeout(() => stop("deadline"), timeout);').length === 2 &&
    (source.match(/(?<![\w.])timeout\s*(?:[-+*/%]|\?\?|\|\||&&)?=(?!=)/g) ?? []).length === 1;
}

/** Whether a runner builds images in one docker build call, bounded by its contract's imageBuildTimeoutMs. */
function buildCallUses(/** @type {string} */ runner) {
  const calls = runner.split('await docker(["build",');
  return calls.length === 2 && (runner.match(/"build"/g) ?? []).length === 1 &&
    runner.split('const docker = (args, opts) => command("docker", args, opts);').length === 2 && /^[^;]*?\], \{ timeout: imageBuildTimeoutMs, file: join\(folder, `build-\$\{app\}\.log`\) \}\);/.test(calls[1]);
}

/**
 * Runners that build Spring's Dockerfile outside the shared check-only runners: the exact call that
 * sets each one's build deadline, how many `"build"` arguments its source writes (one build call; the
 * hardening evidence check repeats its arguments; the others build once), that deadline in seconds, the line that passes the deadline on to the process (the
 * hardening check gets its Docker from the shared owned-container recorder, not checked here), and
 * an edit that shortens the deadline.
 * @type {{ runner: string, call: string, builds: number, seconds: number, forward: string, shorter: [string, string] }[]}
 */
const otherSpringBuilds = [
  { runner: "bench/mixed-production/run.mjs", call: '"-t", tag, "-f", deployment?.dockerfile ?? context.dockerfile, "-"], { timeout: 20 * 60 * 1000, file: join(folder, `${app}-build.log`), input: context.input });',
    builds: 1, seconds: 20 * 60, forward: 'docker = (args, opts) => io.command("docker", args, opts);', shorter: ["20 * 60 * 1000", "15 * 60 * 1000"] },
  { runner: "bench/hardening/evidence.mjs", call: "await docker(args, { input: context.input, settleOnInterrupt: true, timeout: 20 * 60 * 1000, file: log, receipt: command });",
    builds: 2, seconds: 20 * 60, forward: "", shorter: ["20 * 60 * 1000", "15 * 60 * 1000"] },
  { runner: "bench/json-api/run.mjs", call: '{ timeout: 60 * 60 * 1000, file: join(folder, `build-${app}-${payload}.log`) });',
    builds: 1, seconds: 60 * 60, forward: 'const docker = (args, opts) => command("docker", args, opts);', shorter: ["60 * 60 * 1000", "15 * 60 * 1000"] },
];

/** Whether a runner builds images in its known calls only, with its deadline written and passed on as expected. */
function buildDeadlineIs(/** @type {string} */ source, /** @type {typeof otherSpringBuilds[number]} */ build) {
  return source.split(build.call).length === 2 && (source.match(/"build"/g) ?? []).length === build.builds &&
    (build.forward === "" || source.split(build.forward).length === 2);
}

/**
 * Whether a parity step's `if` runs it for Spring, for the forms catalog.yml uses: `always()`,
 * `matrix.app == '<app>'` (or `!=`) and `contains(fromJSON('[...]'), matrix.app)`, joined by `&&`.
 * A matrix term false for Spring decides the condition; any other form fails rather than guess.
 * Names compare as Actions compares strings, ignoring case, so `!= 'Spring'` skips Spring. An `||`
 * outside parentheses and quotes fails, since then a false term no longer decides the condition.
 */
function runsForSpring(/** @type {string | undefined} */ condition) {
  if (condition === undefined) return true;
  /** @type {string[]} */
  const terms = [];
  let depth = 0, from = 0, quoted = false;
  for (let i = 0; i < condition.length; i++) {
    if (condition[i] === "'") quoted = !quoted;
    else if (quoted) continue;
    else if (condition[i] === "(") depth += 1;
    else if (condition[i] === ")") { depth -= 1; if (depth < 0) break; }
    else if (depth === 0 && condition.startsWith("||", i)) assert.fail(`cannot tell whether a parity step runs for Spring: if: ${condition}`);
    else if (depth === 0 && condition.startsWith(" && ", i)) { terms.push(condition.slice(from, i)); from = i + 4; }
  }
  assert.ok(depth === 0 && !quoted, `cannot tell whether a parity step runs for Spring: if: ${condition}`);
  terms.push(condition.slice(from));
  /** @type {string[]} */
  const unknown = [];
  for (const term of terms.map((t) => t.trim())) {
    const app = /^matrix\.app (==|!=) '([\w-]+)'$/.exec(term);
    const listed = /^contains\(fromJSON\('(\[[^']*\])'\), matrix\.app\)$/.exec(term);
    const spring = (/** @type {unknown} */ name) => typeof name === "string" && name.toLowerCase() === "spring";
    const runs = app ? spring(app[2]) === (app[1] === "==") : listed ? JSON.parse(listed[1]).some(spring) : term === "always()" ? true : undefined;
    if (runs === false) return false;
    if (runs === undefined) unknown.push(term);
  }
  assert.equal(unknown.length, 0, `cannot tell whether a parity step runs for Spring: if: ${condition}`);
  return true;
}

const springTestStepName = "Test native Spring alert persistence and source boundaries";

/**
 * Spring's bounded work in the parity job against the job's timeout-minutes, both in seconds: each
 * step whose `if` runs it for Spring at its own timeout-minutes, and each shared runner step that
 * builds images (`--build`) for Spring at the image's Maven runs with their kill grace. Fails when
 * the job's timeout would not cover them, or a build step's own timeout would not cover its Maven.
 */
function springParity(/** @type {string} */ workflowText, /** @type {number} */ imageSeconds) {
  const job = parseYaml(workflowText).jobs.parity;
  // A run step, or an action step with its own timeout (an action with none, such as an upload, runs
  // inside the time the sum leaves for the rest of the job).
  /** @type {{ name?: string, id?: string, if?: string, run?: string, "timeout-minutes"?: unknown }[]} */
  const steps = job.steps.filter((/** @type {{ if?: string, run?: string, "timeout-minutes"?: unknown }} */ step) =>
    (step.run || step["timeout-minutes"] !== undefined) && runsForSpring(step.if));
  const builds = steps.filter((step) => /^node bench\/(catalog|marketplace)\/run\.mjs .*--build\b/.test(step.run ?? ""));
  assert.deepEqual(builds.map((step) => (step.run ?? "").split(" ")[1]).sort(), ["bench/catalog/run.mjs", "bench/marketplace/run.mjs"],
    "the parity job builds Spring's image once in each shared runner");
  for (const step of builds) {
    if (step["timeout-minutes"] !== undefined) assert.ok(imageSeconds <= stepSeconds(step), `${step.name}: its timeout stops before the image's Maven runs can`);
  }
  // A step with its own condition or its own timeout is counted at that timeout; one with neither
  // runs inside the time the sum leaves for the rest of the job.
  const own = steps.filter((step) => (step.if !== undefined || step["timeout-minutes"] !== undefined) && !builds.includes(step));
  assert.ok(own.some((step) => step.name === springTestStepName) && own.some((step) => step.id === "spring_proof"),
    "the parity job runs Spring's test and proof steps for Spring");
  const spent = own.reduce((sum, step) => sum + stepSeconds(step), 0) + builds.length * imageSeconds;
  const limit = stepSeconds(job);
  assert.ok(spent <= limit, `the parity job's ${limit / 60} minutes do not cover Spring's bounded steps and image builds (${spent} s)`);
  return limit - spent;
}

/** The parity job's Spring test and proof steps. */
function springSteps(/** @type {string} */ workflowText) {
  const steps = parseYaml(workflowText).jobs.parity.steps;
  const testStep = steps.find((/** @type {{ name?: string }} */ step) => step.name === springTestStepName);
  const proofStep = steps.find((/** @type {{ id?: string }} */ step) => step.id === "spring_proof");
  assert.ok(testStep && proofStep, "the parity job has the Spring test and proof steps");
  return { testStep, proofStep };
}

test("Spring bounds each Maven run inside the image build or step that contains it", () => {
  const spring = join(repo, "bench/fullstack/apps/spring");
  const dockerfile = readFileSync(join(spring, "Dockerfile"), "utf8");
  const lines = instructionsOf(dockerfile);
  checkSpringInstall(lines);
  assert.throws(() => checkSpringInstall(lines.filter((line) => line !== "COPY .mvn ./.mvn")), /only the Spring dependency inputs/);
  assert.throws(() => checkSpringInstall(lines.map((line) => line.replace(" mvn -B dependency:go-offline", " mvn -B -q dependency:go-offline"))), /exact bounded Spring/);
  // Every Maven run in the image is bounded; the budget below is the sum of what the Dockerfile sets.
  const image = springMavenSeconds(dockerfile);

  const config = readFileSync(join(spring, ".mvn/maven.config"), "utf8").split("\n").filter(Boolean);
  checkSpringMaven(config, readFileSync(join(spring, ".mvn/settings.xml"), "utf8"));
  const request = springRequestWaitSeconds(config);
  assert.equal(request, 160, "one request waits at most 4 * 40 s, or 10 + 20 + 30 + 40 s without Retry-After");
  assert.equal(springRequestWaitSeconds(["-Daether.transport.http.retryHandler.count=6",
    "-Daether.transport.http.retryHandler.interval=10000", "-Daether.transport.http.retryHandler.intervalMax=300000"]), 1800);

  // The image build: each check-only runner gives an image an hour, and Maven takes at most half of it.
  for (const [runner, timeoutMs] of /** @type {[string, number][]} */ ([
    ["bench/catalog/run.mjs", catalogBuildTimeoutMs], ["bench/marketplace/run.mjs", marketplaceBuildTimeoutMs]])) {
    assert.ok(buildCallUses(readFileSync(join(repo, runner), "utf8")), `${runner}: its one image build is not bounded by imageBuildTimeoutMs`);
    assert.ok(image + 30 * 60 <= timeoutMs / 1000, `${runner}: Spring's bounded Maven runs leave under 30 minutes of its build`);
  }
  const catalogRunner = readFileSync(join(repo, "bench/catalog/run.mjs"), "utf8");
  for (const to of ["{ timeout: imageBuildTimeoutMs / 4, file:", "{ timeout: 60 * 60 * 1000 / 4, file:", "{ timeout: 60 * 60 * 1000, file:"]) {
    assert.ok(!buildCallUses(catalogRunner.replace("{ timeout: imageBuildTimeoutMs, file:", to)), `accepted ${to}`);
  }
  assert.ok(!buildCallUses(catalogRunner.replace('await docker(["build",', 'await docker(["build", "--quiet"]);\n        await docker(["build",')), "accepted a second build call");
  // The Docker rebuild benchmark stops each measured build at rebuildTimeoutMs (20 minutes); the
  assert.ok(!buildCallUses(catalogRunner.replace('await docker(["build",', 'await docker(["image", "build", "."], { timeout: 15 * 60 * 1000 });\n        await docker(["build",')), "accepted a docker image build call");
  assert.ok(!buildCallUses(catalogRunner.replace('const docker = (args, opts) => command("docker", args, opts);', 'const docker = (args, opts) => command("docker", args, { ...opts, timeout: 15 * 60 * 1000 });')), "accepted a clamped docker wrapper");
  // Both runners' command comes from the shared launcher, which keeps the timeout it was given.
  const launcher = readFileSync(join(repo, "bench/catalog/output.mjs"), "utf8");
  assert.ok(launcherForwards(launcher), "bench/catalog/output.mjs: its command does not stop at the caller's timeout as given");
  const signature = /async function command\(binary, args, \{ timeout = \d+, [^\n]*\{\n/.exec(launcher)?.[0] ?? "";
  assert.ok(signature, "the launcher's command signature moved");
  for (const clamped of [
    launcher.replace('setTimeout(() => stop("deadline"), timeout);', 'setTimeout(() => stop("deadline"), Math.min(timeout, 15 * 60_000));'),
    launcher.replace(signature, `${signature}    timeout = Math.min(timeout, 15 * 60_000);\n`),
    launcher.replace(signature, `${signature}    timeout ??= 15 * 60_000;\n`),
    launcher.replace('timer = setTimeout(() => stop("deadline"), timeout);', 'timer = setTimeout(() => stop("deadline"), timeout);\n    setTimeout(() => stop("deadline"), 15 * 60_000);'),
  ]) assert.ok(!launcherForwards(clamped), "accepted a clamped launcher timeout or a second deadline");
  // Mixed Production, the hardening evidence check and JSON API build the default image under their
  // own deadlines. Mixed Production must also cover the WebFlux override under the same deadline.
  for (const build of otherSpringBuilds) {
    const source = readFileSync(join(repo, build.runner), "utf8");
    assert.ok(buildDeadlineIs(source, build), `${build.runner}: its image build deadline moved, is not passed on, or it builds another image`);
    assert.ok(image < build.seconds, `${build.runner}: Spring's bounded Maven runs outlast its build deadline`);
    assert.ok(!buildDeadlineIs(source.replace(build.call, build.call.replace(...build.shorter)), build), `${build.runner}: accepted a shorter deadline`);
    assert.ok(!buildDeadlineIs(`${source}\nawait docker(["image", "build", "."]);`, build), `${build.runner}: accepted a second build`);
    if (build.forward) assert.ok(!buildDeadlineIs(source.replace(build.forward, build.forward.replace("opts", "{ ...opts, timeout: 15 * 60 * 1000 }").replace("${limit * 60} bash", "900 bash")), build), `${build.runner}: accepted a clamped deadline`);
    if (build.runner === "bench/mixed-production/run.mjs") {
      assert.equal(source.split("const deployment = nativeDeployment(options, app);").length, 2, "Mixed Production must select the native deployment for each app");
      assert.ok(!buildDeadlineIs(source.replace("deployment?.dockerfile ?? context.dockerfile", "context.dockerfile"), build), "accepted a build that ignores the native Dockerfile override");
      const override = nativeDeployment({ springDeployment: "spring-webflux" }, "spring")?.dockerfile;
      assert.equal(override, "Dockerfile.mixed", "Mixed Production's Spring WebFlux deployment must select its own Dockerfile");
      const mixedDockerfile = readFileSync(join(spring, override), "utf8");
      const mixedLines = instructionsOf(mixedDockerfile);
      const mixedInputs = springInstallInputs.with(1, "COPY mixed/pom.xml ./pom.xml");
      checkSpringInstall(mixedLines, mixedInputs);
      assert.throws(() => checkSpringInstall(mixedLines.filter((line) => line !== "COPY .mvn ./.mvn"), mixedInputs), /only the Spring dependency inputs/);
      assert.ok(springMavenSeconds(mixedDockerfile) < build.seconds, "Spring WebFlux's bounded Maven runs outlast the Mixed Production build deadline");
    }
  }

  const { testStep, proofStep } = springSteps(readFileSync(join(repo, ".github/workflows/catalog.yml"), "utf8"));
  // The native test step builds the test stage (both of the image's Maven runs) and runs the tests,
  // so their bounds stop before the step's own, with a minute left for pulling images.
  assert.ok(springTestStepSeconds(testStep, image) + 60 <= stepSeconds(testStep), "the native test step outlasts its build's and tests' Maven bounds");

  // The parity job's 95 minutes cover Spring's test (30) and proof (12) steps, both shared runners'
  // Maven build bounds (18m20s each), and the conditional Marketplace fixture step (1).
  // That leaves 15m20s for setup, Catalog fixtures, the rest of the builds, and the checks.
  const workflowText = readFileSync(join(repo, ".github/workflows/catalog.yml"), "utf8").replace(/\r/g, "");
  assert.equal(springParity(workflowText, image), 15 * 60 + 20);
  const marketplaceFixtures = "      - run: node bench/marketplace/fixtures.mjs\n        if: matrix.app != 'proa'\n";
  const fixtureLimit = "        timeout-minutes: 1\n";
  assert.ok(workflowText.includes(marketplaceFixtures + fixtureLimit));
  assert.throws(() => springParity(workflowText.replace(marketplaceFixtures + fixtureLimit, marketplaceFixtures), image), /not a positive integer/);
  assert.ok(workflowText.includes("\n    timeout-minutes: 95\n"), "the parity job's timeout moved");
  assert.throws(() => springParity(workflowText.replace("\n    timeout-minutes: 95\n", "\n    timeout-minutes: 75\n"), image), /do not cover Spring's/);
  const proofLimit = "        timeout-minutes: 12\n";
  assert.ok(workflowText.includes(proofLimit), "the proof step's timeout moved");
  assert.throws(() => springParity(workflowText.replace(proofLimit, "        timeout-minutes: 30\n"), image), /do not cover Spring's/);
  assert.throws(() => springParity(workflowText.replace(proofLimit, ""), image), /not a positive integer/);
  // A step counts only when its condition runs it for Spring; a build step's own timeout covers its Maven.
  const catalogBuild = "      - name: Build and verify both catalog sources\n        run:";
  const springTestIf = `      - name: ${springTestStepName}\n        if: matrix.app == 'spring'\n`;
  const proofIf = "        id: spring_proof\n        if: matrix.app == 'spring'\n";
  const parityCheckout = "    steps:\n      - uses: actions/checkout@v7\n      - uses: actions/setup-node@v7\n        with:\n          node-version-file: .node-version\n      - run: npm ci --no-audit --no-fund\n      - run: node bench/catalog/fixtures.mjs\n";
  const routerIf = "        if: always() && matrix.app == 'react-router' && (steps.marketplace.outcome == 'success' || steps.marketplace.outcome == 'failure')\n";
  assert.ok(workflowText.split(parityCheckout).length === 2 && workflowText.includes(routerIf), "the parity job's checkout or the React Router probe's condition moved");
  assert.ok(workflowText.includes(catalogBuild) && workflowText.includes(springTestIf) && workflowText.includes(proofIf), "the Catalog build, Spring test or proof step moved");
  // Actions ignores case, so these still run the proof for spring and leave the sum as it is.
  for (const to of ["        id: spring_proof\n        if: matrix.app == 'Spring'\n", "        id: spring_proof\n        if: contains(fromJSON('[\"SPRING\"]'), matrix.app)\n"]) {
    assert.equal(springParity(workflowText.replace(proofIf, to), image), 15 * 60 + 20, `refused ${to.trim()}`);
  }
  for (const [from, to, refusal] of /** @type {[string, string, RegExp][]} */ ([
    [catalogBuild, catalogBuild.replace("\n        run:", "\n        if: matrix.app == 'gin'\n        run:"), /once in each shared runner/],
    [springTestIf, springTestIf.replace("==", "!="), /runs Spring's test and proof steps/],
    [proofIf, proofIf.replace("== 'spring'", "!= 'Spring'"), /runs Spring's test and proof steps/],
    [proofIf, proofIf.replace("matrix.app == 'spring'", "contains(fromJSON('[\"gin\"]'), matrix.app)"), /runs Spring's test and proof steps/],
    [catalogBuild, catalogBuild.replace("\n        run:", "\n        timeout-minutes: 15\n        run:"), /stops before the image's Maven runs can/],
    [catalogBuild, catalogBuild.replace("\n        run:", "\n        if: matrix.app == 'spring' || matrix.app == 'gin'\n        run:"), /cannot tell whether/],
    [catalogBuild, catalogBuild.replace("\n        run:", "\n        if: matrix.app == 'gin' && always() || matrix.app == 'spring'\n        run:"), /cannot tell whether/],
    [parityCheckout, parityCheckout.replace("@v7\n", "@v7\n        timeout-minutes: 20\n"), /do not cover Spring's/],
    [routerIf, routerIf.replace("&& (steps.marketplace.outcome == 'success' || steps.marketplace.outcome == 'failure')", "&& )steps.marketplace.outcome == 'success' || steps.marketplace.outcome == 'failure'("), /cannot tell whether/],
    [springTestIf, `      - name: Extra\n        timeout-minutes: 20\n        run: "true"\n${springTestIf}`, /do not cover Spring's/],
  ])) assert.throws(() => springParity(workflowText.replace(from, to), image), refusal, `accepted ${to}`);

  // The transport proof: two Maven runs, each with its own bound, and two minutes to report, inside the step.
  checkSpringProofStep(proofStep);
  const proof = springProof(readFileSync(join(spring, "transport-proof/run.sh"), "utf8"));
  assert.ok(request < proof.bound, "one throttled request fits a proof run");
  assert.ok(proof.runs * proof.seconds + 2 * 60 <= stepSeconds(proofStep), "both proof runs and two minutes to report fit the step");

  // Both steps name the same Maven volume.
  const volume = "type=volume,source=cb-spring-m2,target=/root/.m2";
  assert.ok(testStep.run.includes(`--mount ${volume}`) && proofStep.run.includes(`--mount ${volume}`));
});

test("Spring's Maven bound checks refuse a zero, an unbounded or extra run, a bound in a comment and a reassigned bound", () => {
  const spring = join(repo, "bench/fullstack/apps/spring");
  const dockerfile = readFileSync(join(spring, "Dockerfile"), "utf8").replace(/\r/g, "");
  const pkg = "RUN timeout --verbose --kill-after=10s 3m mvn -B package -DskipTests";
  const offline = "RUN timeout --verbose --kill-after=10s 15m mvn -B dependency:go-offline";
  springMavenRuns(dockerfile);
  for (const [from, to, refusal] of /** @type {[string, string, RegExp][]} */ ([
    ["15m mvn -B dependency:go-offline", "0m mvn -B dependency:go-offline", /not positive/],
    ["--kill-after=10s 3m", "--kill-after=0s 3m", /not positive/],
    [pkg, `${pkg} && mvn -q -B package -DskipTests`, /outside one exact positive bound/],
    [pkg, `${pkg}; mvn -q -B package -DskipTests`, /outside one exact positive bound/],
    [pkg, "RUN mvn -q -B package -DskipTests", /outside one exact positive bound/],
    [offline, `# ${offline}\nRUN mvn -B dependency:go-offline`, /outside one exact positive bound/],
    [pkg, `${pkg}\n${pkg}`, /one for one/],
    [`${pkg}\n`, "", /one for one/],
    [pkg, "RUN timeout --verbose --kill-after=10s 3m mvn -B -o package -DskipTests", /one for one/],
    [pkg, `${pkg}\nrun mvn -B help:active-profiles`, /outside one exact positive bound/],
    [pkg, `${pkg}\nrun timeout --verbose --kill-after=10s 3m mvn -B help:active-profiles`, /one for one/],
    [pkg, `${pkg}\nRUN timeout --verbose --kill-after=10s 3m "mvn" -B help:active-profiles`, /outside one exact positive bound/],
  ])) {
    assert.ok(dockerfile.includes(from), `Spring's Dockerfile no longer has ${from}`);
    assert.throws(() => springMavenRuns(dockerfile.replace(from, to)), refusal, `accepted ${to}`);
  }

  const workflow = readFileSync(join(repo, ".github/workflows/catalog.yml"), "utf8").replace(/\r/g, "");
  const image = springMavenSeconds(dockerfile);
  const tests = "            cb-spring-tests timeout --verbose --kill-after=10s 10m mvn -B test\n";
  springTestStepSeconds(springSteps(workflow).testStep, image);
  for (const [to, refusal] of /** @type {[string, RegExp][]} */ ([
    [`            cb-spring-tests mvn -B test\n          # ${tests.trim()}\n`, /outside one exact positive bound/],
    ["            cb-spring-tests timeout --verbose --kill-after=10s 0 mvn -B test\n", /not positive/],
    ["            cb-spring-tests timeout --verbose --kill-after=0s 10m mvn -B test\n", /not positive/],
    ["            cb-spring-tests timeout --verbose --kill-after=10s 10m mvn -B test # timeout 1m\n", /outside one exact positive bound/],
    [`${tests}          docker run --rm cb-spring-tests mvn -B test\n`, /more than its one bounded command/],
    [`${tests}          docker run --rm cb-spring-tests "mvn" -B help:active-profiles\n`, /more than its one bounded command/],
    [`${tests}          docker image build --target build -t cb-spring-tests bench/fullstack/apps/spring\n`, /only its test-stage build, then its bounded tests/],
    [`${tests}          echo built\n`, /only its test-stage build, then its bounded tests/],
  ])) {
    assert.ok(workflow.includes(tests), "the native Spring test command moved");
    assert.throws(() => springTestStepSeconds(springSteps(workflow.replace(tests, to)).testStep, image), refusal, `accepted ${to}`);
  }
  // A space after the backslash ends the command there in the shell, so the image is a separate command.
  const joined = `target=/root/.m2 \\\n${tests}`;
  assert.ok(workflow.includes(joined), "the native Spring test command's continuation moved");
  assert.throws(() => springTestStepSeconds(springSteps(workflow.replace(joined, `target=/root/.m2 \\ \n${tests}`)).testStep, image), /outside one exact positive bound|only its test-stage build, then its bounded tests/);
  const proofExec = "                exec sh /proof/run.sh /src /evidence\n";
  checkSpringProofStep(springSteps(workflow).proofStep);
  assert.ok(workflow.includes(proofExec), "the proof step's script call moved");
  for (const extra of ["mvn -B verify", "\"mvn\" -B verify"]) {
    assert.throws(() => checkSpringProofStep(springSteps(workflow.replace(proofExec, `                ${extra}\n${proofExec}`)).proofStep),
      /outside the proof script/, `accepted ${extra}`);
  }
  assert.ok(workflow.includes("\n          docker run --rm --cpus 2 --memory 2g \\\n            --mount \"type=bind,source=$PWD/bench/fullstack/apps/spring/transport-proof"), "the proof step's launch moved");
  assert.throws(() => checkSpringProofStep(springSteps(workflow.replace("\n          docker run --rm --cpus 2 --memory 2g \\\n            --mount \"type=bind,source=$PWD/bench/fullstack/apps/spring/transport-proof", "\n          timeout --kill-after=10s 4m docker run --rm --cpus 2 --memory 2g \\\n            --mount \"type=bind,source=$PWD/bench/fullstack/apps/spring/transport-proof")).proofStep),
    /outside the proof script's own limits/, "accepted an outer timeout on the proof");
  assert.throws(() => checkSpringProofStep(springSteps(workflow.replace(proofExec, `                docker build --target build -t cb-spring-tests bench/fullstack/apps/spring\n${proofExec}`)).proofStep),
    /builds an image/, "accepted an image build in the proof step");
  for (const extra of ["sh /proof/run.sh /src /evidence-2", "\"sh\" \"/proof/run.sh\" /src /evidence-2"]) {
    assert.throws(() => checkSpringProofStep(springSteps(workflow.replace(proofExec, `                ${extra}\n${proofExec}`)).proofStep),
      /exactly once/, `accepted ${extra}`);
  }

  const script = readFileSync(join(spring, "transport-proof/run.sh"), "utf8").replace(/\r/g, "");
  const proofMaven = '    timeout --verbose --kill-after=10s "$maven_seconds" mvn -B -f "$project/pom.xml" "-Dtest=$suite" -DfailIfNoTests=true test "$@" || status=1\n';
  const assignment = "maven_seconds=270\n";
  const probe = `${springProofProbes[0]}\n`;
  assert.deepEqual(springProof(script), { runs: 2, bound: 270, seconds: 280 });
  for (const [from, to, refusal] of /** @type {[string, string, RegExp][]} */ ([
    [assignment, "maven_seconds=0\n", /not positive/],
    [proofMaven, proofMaven.replace("--kill-after=10s", "--kill-after=0s"), /not positive/],
    [assignment, `${assignment}maven_seconds=5000\n`, /sets maven_seconds once/],
    [assignment, `${assignment}${assignment}`, /sets maven_seconds once/],
    [assignment, `${assignment}export maven_seconds=5000\n`, /sets maven_seconds once/],
    [proofMaven, `    maven_seconds=5000\n${proofMaven}`, /sets maven_seconds once/],
    [assignment, "maven_seconds=$((270 * 20))\n", /other than to a number/],
    [proofMaven, `    # ${proofMaven.trim()}\n    mvn -B -f "$project/pom.xml" "-Dtest=$suite" -DfailIfNoTests=true test "$@" || status=1\n`, /outside its exact positive bound/],
    [proofMaven, `    # ${proofMaven.trim()}\n    mvn \\\n      -B -f "$project/pom.xml" "-Dtest=$suite" -DfailIfNoTests=true test "$@" || status=1\n`, /outside its exact positive bound/],
    [proofMaven, proofMaven.replace("|| status=1", "|| status=1 # 270 s"), /outside its exact positive bound/],
    [proofMaven, `${proofMaven}    mvn -B -f "$project/pom.xml" dependency:tree\n`, /more than its one bounded command/],
    [proofMaven, `${proofMaven}    "mvn" -B -f "$project/pom.xml" dependency:tree\n`, /more than its one bounded command/],
    [probe, `${probe.trimEnd()} || run_probe webflux WebFluxDisconnectHttpTest || result=1\n`, /only in its definition and its two probes/],
    [probe, `${probe}run_probe webflux WebFluxDisconnectHttpTest || result=1\n`, /only in its definition and its two probes/],
    ['cp -R "$app/.mvn" "$work/mvc/"\n', "", /copies \.mvn into its mvc project/],
    ['cp -R "$app/.mvn" "$work/webflux/"\n', "", /copies \.mvn into its webflux project/],
  ])) {
    assert.ok(script.includes(from), `the proof no longer has ${from.trim()}`);
    assert.throws(() => springProof(script.replace(from, to)), refusal, `accepted ${to.trim()}`);
  }
});

test("Spring reaches Central only through Google's mirror, and fails a checksum mismatch", () => {
  const spring = join(repo, "bench/fullstack/apps/spring");
  const config = readFileSync(join(spring, ".mvn/maven.config"), "utf8").replace(/\r\n/g, "\n");
  const settings = readFileSync(join(spring, ".mvn/settings.xml"), "utf8").replace(/\r\n/g, "\n");
  const lines = (/** @type {string} */ text) => text.split("\n").filter(Boolean);
  checkSpringMaven(lines(config), settings);
  const mirror = settings.slice(settings.indexOf("    <mirror>"), settings.indexOf("</mirror>\n") + "</mirror>\n".length);
  assert.ok(mirror.startsWith("    <mirror>") && mirror.endsWith("</mirror>\n"), "Spring's mirror moved");
  for (const [from, to] of /** @type {[string, string][]} */ ([
    [mirror, ""],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>*</mirrorOf>"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>central,*</mirrorOf>"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>google</mirrorOf>"],
    ["<id>google-maven-central</id>", "<id>central</id>"],
    ["https://maven-central.storage-download.googleapis.com/maven2/", "https://repo.maven.apache.org/maven2/"],
    ["https://maven-central.storage-download.googleapis.com/maven2/", "http://maven-central.storage-download.googleapis.com/maven2/"],
    [mirror, `${mirror}${mirror.replace("google-maven-central", "second").replace(">central<", ">*<")}`],
    [mirror, `<!-- ${mirror} -->`],
    ["</mirrors>", "</mirrors>\n  <profiles><profile><id>more</id><repositories><repository><id>more</id><url>https://example.com/maven2/</url></repository></repositories></profile></profiles>"],
    ["</mirrors>", "</mirrors>\n  <proxies><proxy><host>proxy.example.com</host></proxy></proxies>"],
    ["<name>Google's mirror of Maven Central</name>", "<name><![CDATA[<!--]]></name><blocked>true</blocked><!-- end -->"],
    ["<mirror>", "<mirror >"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>central</mirrorOf>\n      <s:blocked xmlns:s=\"http://maven.apache.org/SETTINGS/1.2.0\">true</s:blocked>"],
    ["<mirrors>", "<mirrors>\n    <!-- <mirror> -->"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>central</mirrorOf>\n      <blocked>true</blocked>"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>central</mirrorOf>\n      <mirrorOfLayouts>!default</mirrorOfLayouts>"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>central</mirrorOf>\n      <layout>legacy</layout>"],
    ["<mirrorOf>central</mirrorOf>", "<mirrorOf>cent\rral</mirrorOf>"],
    ["  <mirrors>\n", "  <mirrors>\r"],
    ["<!--\n", "<!--\u0000\n"],
    ["\n-->\n", "\n--->\n"],
    ["\n-->\n", "\n -->\n<!-- x -->\n"],
  ])) {
    assert.ok(settings.includes(from), `Spring's Maven settings no longer have ${from.trim()}`);
    assert.throws(() => checkSpringMaven(lines(config), settings.replace(from, to)), /through Google's mirror alone|declaration and one plain comment/, `accepted ${to.trim()}`);
  }
  for (const [from, to] of /** @type {[string, string][]} */ ([
    ["--strict-checksums\n", ""],
    ["--strict-checksums\n", "--lax-checksums\n"],
    ["--strict-checksums\n", "--strict-checksums\n--lax-checksums\n"],
    [`${springSettings}\n`, ""],
    [`${springSettings}\n`, "--settings=.mvn/settings.xml\n"],
    [`${springSettings}\n`, `${springSettings}\n--global-settings=${"${session.rootDirectory}"}/.mvn/global.xml\n`],
    ["-Daether.transport.http.retryHandler.count=4\n", ""],
  ])) {
    assert.ok(config.includes(from), `Spring's maven.config no longer has ${from.trim()}`);
    assert.throws(() => checkSpringMaven(lines(config.replace(from, to)), settings), /maven\.config changed/, `accepted ${to.trim() || "no line"}`);
  }
});
