// Standalone build and saved image receipt cases, registered by round.test.mjs.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative, resolve } from "node:path";
import { test } from "node:test";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { PENDING_DIRECT_BUILD } from "./round.mjs";

/** The relative module files `entry` imports, itself included, followed through every file they import. */
export function importClosure(/** @type {string} */ entry) {
  const seen = new Set();
  const visit = (/** @type {string} */ file) => {
    if (seen.has(file)) return;
    seen.add(file);
    for (const [, spec] of readFileSync(file, "utf8").matchAll(/^\s*import\s+(?:[^"']*?\s+from\s+)?["'](\.{1,2}\/[^"']+)["']/gm)) visit(resolve(dirname(file), spec));
    for (const [, spec] of readFileSync(file, "utf8").matchAll(/\bimport\(["'](\.{1,2}\/[^"']+)["']\)/g)) visit(resolve(dirname(file), spec));
  };
  visit(entry);
  return [...seen];
}

test("standalone build rounds refuse to mix source commits or build budgets", () => {
  const root = mkdtempSync(join(tmpdir(), "build-round-"));
  try {
    const checkout = resolve(import.meta.dirname, "../..");
    const extract = join(root, "extracted");
    const temp = join(root, "scratch");
    mkdirSync(temp);
    const source = join(import.meta.dirname, "build.mjs");
    for (const file of [...importClosure(source),
      ...importClosure(join(import.meta.dirname, "docker-rebuild.mjs")),
      ...importClosure(join(import.meta.dirname, "rust-analyzer.mjs")),
      join(import.meta.dirname, "apps/fastapi/Dockerfile"),
      join(import.meta.dirname, "apps/fastapi/templates/item.html"),
      join(import.meta.dirname, "apps/fastapi/.dockerignore"),
      join(import.meta.dirname, "apps/gin/Dockerfile"),
      join(import.meta.dirname, "apps/gin/views.templ"),
      join(checkout, "examples/card-market/src/views/alert.rs"),
      join(import.meta.dirname, "apps/express/Dockerfile"),
      join(import.meta.dirname, "apps/express/views/item.ejs")]) {
      const copy = join(root, relative(checkout, file));
      mkdirSync(dirname(copy), { recursive: true });
      copyFileSync(file, copy);
    }
    const gitEnv = fixtureGitEnv();
    const git = (/** @type {string[]} */ args) => {
      const r = spawnSync("git", args, { cwd: root, env: gitEnv, encoding: "utf8", timeout: 10_000 });
      assert.equal(r.status, 0, r.stderr);
      return r.stdout.trim();
    };
    git(["init", "-q"]);
    git(["add", "."]);
    const commit = ["-c", "user.name=Build fixture", "-c", "user.email=build@example.invalid",
      "-c", "commit.gpgsign=false", "commit", "-qm"];
    git([...commit, "initial inputs"]);
    // These are deliberately not versioned and must not change the archived Docker inputs.
    writeFileSync(join(root, ".git/info/attributes"), "bench/fullstack/apps/fastapi/.dockerignore export-ignore\n");
    const globalAttributes = join(root, "global-attributes");
    const globalConfig = join(root, "global-config");
    writeFileSync(globalAttributes, "bench/fullstack/apps/gin/Dockerfile export-ignore\n");
    git(["config", "--file", globalConfig, "core.attributesFile", globalAttributes]);
    // Load the real CLI with fake Docker: nothing can build or remove a real image.
    const fakeDocker = "data:text/javascript;base64," + Buffer.from(`
      import { createHash } from "node:crypto";
      import { appendFileSync, existsSync, lstatSync, readFileSync } from "node:fs";
      import fs from "node:fs";
      import { syncBuiltinESMExports } from "node:module";
      import { basename, dirname, join } from "node:path";
      import { spawn, spawnSync } from "node:child_process";
      import { mock } from "node:test";
      const rmSync = fs.rmSync;
      if (process.env.BUILD_REBUILD_MODE === "rebuild-torn-save") {
        const write = fs.writeFileSync;
        fs.writeFileSync = (path, data, options) => {
          if (typeof path === "string" && basename(path) === "docker-rebuild.json") {
            write(path, String(data).slice(0, 7), options);
            process.exit(72);
          }
          return write(path, data, options);
        };
        syncBuiltinESMExports();
      }
      if (process.env.BUILD_LOST_IMAGE) {
        fs.rmSync = (path, options) => {
          rmSync(path, options);
          if (basename(path).startsWith("corten-build-recipes-")) {
            throw new Error("fixture recipe cleanup failure");
          }
        };
        syncBuiltinESMExports();
      }
      const originalEndpoint = "unix:///fixture-original.sock";
      const otherEndpoint = "unix:///fixture-other.sock";
      let builder, volume, container, builds = 0, currentEndpoint = originalEndpoint, replaced = false;
      const ok = (stdout = "") => ({ status: 0, stdout, stderr: "" });
      const refuse = () => ({ status: 1, stdout: "", stderr: "fixture Docker rebuild failure" });
      mock.module("node:child_process", { exports: { spawn, spawnSync(command, args, options) {
        if (command === "git" && args[0] === "status" && process.env.BUILD_GIT_STATUS_FAIL) {
          return { status: null, error: new Error("private fixture Git failure"), stdout: "", stderr: "" };
        }
        if (command === "tar" && Object.keys(options.env).some(key => key.toUpperCase() === "TAR_OPTIONS")) {
          throw new Error("Extraction inherited TAR_OPTIONS");
        }
        if (command === "tar" && process.env.BUILD_TAR_FAIL) {
          appendFileSync(process.env.BUILD_TRACE, "tar scratch: " + dirname(args.at(-1)) + "\\n");
          return { status: 2, stdout: "", stderr: "fixture extraction failure" };
        }
        if (command === process.execPath && args[0] === "--input-type=module" &&
            ["docker-rebuild.mjs", "rust-analyzer.mjs"].includes(basename(args[3]))) {
          return spawnSync(command, ["--experimental-test-module-mocks", "--import", process.env.BUILD_FAKE, ...args], options);
        }
        if (command !== "docker") return spawnSync(command, args, options);
        appendFileSync(process.env.BUILD_TRACE, args[0] + "\\n");
        if (process.env.BUILD_INFO_FAIL && args[0] === "info") {
          if (options.timeout !== 30_000 || options.killSignal !== "SIGKILL") throw new Error("docker info needs its own bound");
          return { status: null, error: new Error("fixture docker info deadline"), stdout: "", stderr: "" };
        }
        if (process.env.BUILD_LOST_IMAGE && args[0] === "build") {
          return { status: null, signal: "SIGTERM", stdout: "", stderr: "" };
        }
        if (args[0] === "buildx" && args[1] === "version") return ok("fixture buildx");
        if (args[0] === "context" && args[1] === "inspect") return ok(
          process.env.BUILD_REBUILD_MODE === "rebuild-remote" ? "ssh://fixture.invalid" : currentEndpoint);
        if (args[0] === "info" && args.at(-1) === "{{.ID}}") {
          return ok(!replaced && (options.env.DOCKER_HOST || currentEndpoint) === originalEndpoint ? "fixture-original" : "fixture-other");
        }
        if (options?.env?.BUILDX_CONFIG && ["buildx", "container", "volume", "exec"].includes(args[0])) {
          const config = options.env.BUILDX_CONFIG;
          const mode = process.env.BUILD_REBUILD_MODE;
          const command = args.slice(0, 2).join(" ");
          if (!lstatSync(config).isDirectory()) throw new Error("missing private Buildx configuration");
          if ((options.env.DOCKER_HOST || currentEndpoint) !== originalEndpoint || replaced) {
            appendFileSync(process.env.BUILD_TRACE, "other daemon " + command + "\\n");
            if (["container ls", "volume ls"].includes(command)) return ok();
            throw new Error("operation on another daemon: " + command);
          }
          switch (command) {
            case "buildx create": {
              if (container || volume) throw new Error("previous builder resources were not removed");
              const name = args[args.indexOf("--name") + 1];
              const token = args.find(arg => arg.startsWith("env.CORTEN_REBUILD_OWNER="))?.split("=")[1];
              if (name !== "bb-dr-" + token || builder?.config === config || args.includes("--bootstrap") ||
                  args.at(-1) !== originalEndpoint || options.env.DOCKER_HOST !== originalEndpoint) {
                throw new Error("expected a fresh private registration before bootstrap");
              }
              const node = "buildx_buildkit_" + name + "0";
              const id = createHash("sha256").update(name).digest("hex");
              builder = { name, node, id, config, token };
              appendFileSync(process.env.BUILD_TRACE, "create " + name + " " + id + "\\n");
              return mode === "rebuild-unacknowledged" ? refuse() : ok();
            }
            case "volume create": {
              if (args.at(-1) !== builder.node + "_state" ||
                  !args.includes("org.corten.rebuild.owner=" + builder.token)) throw new Error("expected the owned state volume");
              volume = { Name: args.at(-1), Driver: "local", Scope: "local",
                Labels: { "org.corten.rebuild.owner": builder.token }, CreatedAt: "fixture time" };
              if (mode === "rebuild-interrupted") {
                appendFileSync(process.env.BUILD_TRACE, "allocated " + volume.Name + "\\n");
                process.exit(73);
              }
              return ok(volume.Name);
            }
            case "buildx inspect":
              if (args.at(-1) !== builder.name || !volume || config !== builder.config || !args.includes("--bootstrap")) {
                throw new Error("expected bootstrap of the exact registration with its volume");
              }
              container = { Id: builder.id, Name: "/" + builder.node, State: { Running: true, StartedAt: "2026-12-09T03:00:00.001Z" },
                Config: { Env: ["CORTEN_REBUILD_OWNER=" + builder.token] },
                Mounts: [{ Destination: "/var/lib/buildkit", Type: "volume", Name: volume.Name }] };
              return ok();
            case "container ls": return mode === "rebuild-list-refused" ? refuse() : ok(container?.Id);
            case "volume ls": return ok(volume?.Name);
            case "container inspect":
              if (args.at(-1) !== container?.Id) throw new Error("expected inspection by exact container ID");
              return ok(JSON.stringify(container));
            case "volume inspect":
              if (args.at(-1) !== volume?.Name) throw new Error("expected inspection of the exact state volume");
              return ok(JSON.stringify(volume));
            case "buildx build":
              if (args[args.indexOf("--builder") + 1] !== builder.name || config !== builder.config) throw new Error("wrong build registration");
              builds += 1;
              if (process.env.BUILD_SWITCH_TO) {
                const view = readFileSync(join(args.at(-1), "views/item.ejs"), "utf8");
                appendFileSync(process.env.BUILD_TRACE, "diagnostic context from " + /fixture-context-[AB]/.exec(view)?.[0] + "\\n");
              }
              if (mode === "rebuild-client-timeout") return { ...ok("private-buildx-CANARY"),
                error: Object.assign(new Error("private-buildx-CANARY"), { code: "ETIMEDOUT" }) };
              if (mode === "rebuild-client-signal") return { ...ok("private-buildx-CANARY"), status: null, signal: "SIGKILL" };
              if (mode === "rebuild-client-wrapper-1") return { ...refuse(), stderr: "private-buildx-CANARY", signal: null };
              if (mode === "rebuild-client-wrapper-255") return { ...ok(), status: 255, signal: null };
              if (mode === "rebuild-client-wrapper-143") return { ...ok(), status: 143, signal: null };
              if (mode === "rebuild-context-switched") { currentEndpoint = otherEndpoint; return ok(); }
              if (mode === "rebuild-daemon-replaced") return ok();
              if (mode === "rebuild-later-failure") return builds < 3 ? ok("#1 [1/1] RUN fixture\\n") : refuse();
              if (mode === "rebuild-restarted") {
                container.State.StartedAt = "2026-12-09T03:00:00.002Z";
                return ok("#1 [1/1] RUN fixture\\n");
              }
              if (mode === "rebuild-counter-regressed") return ok("#1 [1/1] RUN fixture\\n");
              if (mode === "rebuild-complete") return ok("#1 [1/1] RUN fixture\\n");
              if (mode === "rebuild-settled") return ok("#1 [1/1] COPY private-buildx-CANARY\\n");
              if (["rebuild-uncertain", "switch-test", "rebuild-cpu-unreadable", "rebuild-cpu-refused"].includes(mode)) return ok();
              throw new Error("unexpected measured Buildx call in " + mode);
            case "container rm":
              if (args.at(-1) !== container?.Id) throw new Error("expected removal by exact container ID");
              appendFileSync(process.env.BUILD_TRACE, "rm " + container.Id + "\\n");
              if (mode === "rebuild-uncertain") return refuse();
              container = undefined;
              return ok();
            case "volume rm":
              if (container || args.at(-1) !== volume?.Name || args.includes("--force")) throw new Error("unsafe state volume removal");
              appendFileSync(process.env.BUILD_TRACE, "removed volume " + volume.Name + "\\n");
              volume = undefined;
              return ok();
            default:
              if (args[0] === "exec" && args[1] === container?.Id) {
                if (mode === "rebuild-daemon-replaced" && builds) replaced = true;
                if (mode === "rebuild-restarted") return ok(builds ? "usage_usec 100\\n" : "usage_usec 1\\n");
                if (mode === "rebuild-counter-regressed") return ok(builds ? "usage_usec 1\\n" : "usage_usec 100\\n");
                if (mode === "rebuild-cpu-unreadable") return ok("private-buildx-CANARY\\n");
                if (mode === "rebuild-cpu-refused") return { ...refuse(), stdout: "private-buildx-CANARY", stderr: "private-buildx-CANARY" };
                return ok("usage_usec 1\\n");
              }
              throw new Error("unexpected private Docker command " + command);
          }
        }
        if (args[0] === "buildx") throw new Error("unexpected non-private Buildx command");
        if (args[0] === "run") return { status: 0, stdout: "a".repeat(64) + "\\n", stderr: "" };
        if (args[0] === "rm" && process.env.BUILD_RA_REMOVE_FAIL) {
          appendFileSync(process.env.BUILD_TRACE, "remove " + args.at(-1) + "\\n");
          return { status: 1, stdout: "", stderr: "fixture container removal failure" };
        }
        if (args[0] === "exec") return { status: 1, stdout: "", stderr: "fixture rust-analyzer setup failure" };
        if (process.env.BUILD_SWITCH_TO && args[0] === "build" && args.some(arg => arg.startsWith("bb-express:src-"))) {
          const view = readFileSync(join(args.at(-1), "views/item.ejs"), "utf8");
          appendFileSync(process.env.BUILD_TRACE, "context from " + /fixture-context-[AB]/.exec(view)?.[0] + "\\n");
        }
        if (process.env.BUILD_SWITCH_TO && args[0] === "create") {
          const recipe = /fixture-recipe-[AB]/.exec(args.at(-1))?.[0];
          if (recipe) appendFileSync(process.env.BUILD_TRACE, "recipe from " + recipe + "\\n");
        }
        if (args[0] === "build" && args.some(arg => arg.startsWith("bb-fastapi:src-"))) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "fastapi context: tracked=" + existsSync(join(context, "templates/item.html")) +
            " untracked=" + existsSync(join(context, "templates/untracked-note.txt")) +
            " ignore=" + existsSync(join(context, ".dockerignore")) + "\\n");
        }
        if (args[0] === "build" && args.some(arg => arg.startsWith("bb-corten:src-"))) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "root context: " + existsSync(join(context, "examples/card-market/src/views/alert.rs")) +
            " local git: " + existsSync(join(context, ".git")) + "\\n");
        }
        if (args[0] === "build" && args.includes("--target") && args.includes("bb-tools-gin")) {
          const context = args.at(-1);
          appendFileSync(process.env.BUILD_TRACE, "tools stage: Dockerfile=" + existsSync(join(context, "Dockerfile")) +
            " untracked=" + existsSync(join(context, "untracked-tool-note.txt")) + "\\n");
        }
        const info = { "{{.NCPU}}": "8", "{{.MemTotal}}": "17179869184", "{{.Driver}}": "overlayfs" };
        const imageId = (tag) => "sha256:" + createHash("sha256").update(tag).digest("hex") + "\\n";
        const stdout = args[0] === "info" ? info[args[2]] :
          args[0] === "build" ? imageId(args[args.indexOf("-t") + 1]) :
          args[0] === "image" && args[1] === "inspect" ? imageId(args.at(-1)) :
          args[0] === "create" ? createHash("sha256").update(args[args.indexOf("--name") + 1]).digest("hex") + "\\n" :
          args[0] === "commit" ? imageId(args[2]) :
          args[0] === "start" ? "BENCH ms 100\\nBENCH cpuUsec 100000\\nBENCH anonPeakBytes 1048576\\n" :
          args[0] === "container" ? "1024" : "";
        if (stdout === undefined) throw new Error("Unexpected Docker info probe");
        return { status: 0, stdout, stderr: "" };
      } } });
    `).toString("base64");
    const trace = join(root, "calls.txt");
    const result = join(root, "bench/fullstack/results/local-test/build.json");
    const run = (/** @type {string} */ app, /** @type {string} */ cores = "0-3", directory = root, failTar = false,
      /** @type {string} */ round = "local-test", /** @type {string} */ switchTo = "") => {
      writeFileSync(trace, "");
      return spawnSync(process.execPath, ["--experimental-test-module-mocks", "--import", fakeDocker,
        join(directory, relative(checkout, source)), round, app, "2"], {
        cwd: directory, encoding: "utf8", timeout: 15_000,
        env: { ...gitEnv, GIT_CONFIG_GLOBAL: globalConfig, GIT_ATTR_SOURCE: "HEAD",
          BENCH_TIER: "defaults", BENCH_EDGE: "", BENCH_APPS: "corten,fastapi,express",
          BENCH_BUILD_CPUS: cores, BENCH_BUILD_SCALE: "", BUILD_TRACE: trace, BUILD_FAKE: fakeDocker,
          BENCH_DOCKER_REBUILD_APPS: round === "switch-test" ? "express" : round.startsWith("rebuild-") ? "fastapi" : "",
          BUILD_REBUILD_MODE: round, BUILD_INFO_FAIL: round === "info-timeout" ? "1" : "",
          TMPDIR: temp, TEMP: temp, TMP: temp,
          TAR_OPTIONS: "--exclude=item.html", BUILD_TAR_FAIL: failTar ? "1" : "", BUILD_SWITCH_TO: switchTo,
          BUILD_LOST_IMAGE: round === "lost-image" ? "1" : "" },
      });
    };
    const interrupted = run("fastapi", "0-3", root, false, "lost-image");
    assert.equal(interrupted.status, 4, interrupted.stderr);
    assert.match(interrupted.stderr, /unconfirmed/);
    assert.match(interrupted.stderr, /Could not remove the staged build recipes/);
    assert.doesNotMatch(readFileSync(trace, "utf8"), /^(?:create|start)$/m);
    const interruptedMark = join(root, "bench/fullstack/results/lost-image", PENDING_DIRECT_BUILD);
    assert.ok(existsSync(interruptedMark), "keep custody when the client did not confirm completion");
    rmSync(interruptedMark); // The interrupted build was a mock, with no real Docker work to reconcile.
    const infoFailed = run("fastapi", "0-3", root, false, "info-timeout");
    assert.equal(infoFailed.status, 1, infoFailed.stderr);
    assert.match(infoFailed.stderr, /Could not read Docker host NCPU/);
    assert.equal(readFileSync(trace, "utf8"), "info\n");
    assert.ok(!existsSync(join(root, "bench/fullstack/results/info-timeout", PENDING_DIRECT_BUILD)));
    writeFileSync(join(root, "bench/fullstack/apps/fastapi/templates/untracked-note.txt"), "local notes\n");
    writeFileSync(join(root, "bench/fullstack/apps/gin/untracked-tool-note.txt"), "local stage notes\n");
    const first = run("fastapi");
    assert.equal(first.status, 0, first.stderr);
    assert.match(readFileSync(trace, "utf8"), /fastapi context: tracked=true untracked=false ignore=true/);
    assert.equal(JSON.parse(readFileSync(result, "utf8")).fastapi.complete, true);
    assert.equal(JSON.parse(readFileSync(result, "utf8")).fastapi.inputs.contextSource, "git-archive/v1");
    const initial = readFileSync(result, "utf8");
    const incompatible = (/** @type {ReturnType<typeof run>} */ r) => {
      assert.equal(r.status, 1, r.stderr);
      assert.match(r.stderr, /different build inputs; use a new round name/);
      assert.doesNotMatch(readFileSync(trace, "utf8"), /\b(?:rmi|build|create|start)\b/);
    };
    incompatible(run("express", "2-5"));
    assert.equal(readFileSync(result, "utf8"), initial);
    const prior = JSON.parse(initial);
    delete prior.fastapi.inputs.contextSource;
    writeFileSync(result, JSON.stringify(prior));
    incompatible(run("express"));
    assert.equal(readFileSync(result, "utf8"), JSON.stringify(prior));
    writeFileSync(result, initial);
    const missingContext = run("drogon");
    assert.equal(missingContext.status, 1, missingContext.stderr);
    assert.match(missingContext.stderr, /Could not read the build checkout/);
    assert.doesNotMatch(readFileSync(trace, "utf8"), /\b(?:rmi|build|create|start)\b/);
    assert.equal(readFileSync(result, "utf8"), initial);
    const extractFailure = run("express", "0-3", root, true);
    assert.equal(extractFailure.status, 1, extractFailure.stderr);
    assert.match(extractFailure.stderr, /Could not extract the committed build contexts/);
    const extractTrace = readFileSync(trace, "utf8");
    assert.doesNotMatch(extractTrace, /^(?:rmi|build|create|start)$/m);
    const failedScratch = /^tar scratch: (.+)$/m.exec(extractTrace)?.[1];
    assert.ok(failedScratch && !existsSync(failedScratch), "failed extraction must remove its scratch directory");
    assert.equal(readFileSync(result, "utf8"), initial);
    const staged = run("corten,gin");
    assert.equal(staged.status, 0, staged.stderr);
    assert.match(readFileSync(trace, "utf8"), /root context: true local git: false/);
    assert.match(readFileSync(trace, "utf8"), /tools stage: Dockerfile=true untracked=false/);
    writeFileSync(result, initial);
    const compatible = run("express");
    assert.equal(compatible.status, 0, compatible.stderr);
    const together = readFileSync(result, "utf8");
    assert.deepEqual(Object.keys(JSON.parse(together)), ["fastapi", "express"]);
    git([...commit, "other checkout", "--allow-empty"]);
    incompatible(run("fastapi"));
    assert.equal(readFileSync(result, "utf8"), together);
    const legacy = JSON.stringify({ fastapi: { complete: true } });
    writeFileSync(result, legacy);
    incompatible(run("express"));
    assert.equal(readFileSync(result, "utf8"), legacy);
    writeFileSync(result, "{");
    const malformed = run("express");
    assert.equal(malformed.status, 1, malformed.stderr);
    assert.match(malformed.stderr, /saved build results cannot be read/);
    assert.equal(readFileSync(result, "utf8"), "{");
    const view = "bench/fullstack/apps/express/views/item.ejs";
    const input = join(root, view);
    const clean = readFileSync(input);
    writeFileSync(input, Buffer.concat([clean, Buffer.from("\n")]));
    const dirty = run("express");
    assert.equal(dirty.status, 1, dirty.stderr);
    assert.match(dirty.stderr, /checkout without tracked changes/);
    assert.equal(readFileSync(trace, "utf8"), "");
    // An extracted launcher tree need not contain Git metadata, even under another checkout.
    for (const file of [...importClosure(source).map((f) => relative(checkout, f)), view,
      "bench/fullstack/apps/fastapi/templates/item.html"]) {
      const dest = join(extract, file);
      mkdirSync(dirname(dest), { recursive: true });
      copyFileSync(join(checkout, file), dest);
    }
    const archiveRun = run("express", "0-3", extract);
    assert.equal(archiveRun.status, 0, archiveRun.stderr);
    const archiveResult = join(extract, relative(root, result));
    const unbound = readFileSync(archiveResult, "utf8");
    assert.equal(JSON.parse(unbound).express.inputs.commit, null);
    assert.equal(Object.hasOwn(JSON.parse(unbound).express.inputs, "contextSource"), false);
    const unboundResume = run("fastapi", "0-3", extract);
    assert.equal(unboundResume.status, 1, unboundResume.stderr);
    assert.match(unboundResume.stderr, /no source identity/);
    assert.equal(readFileSync(archiveResult, "utf8"), unbound);

    const stamp = join(extract, "bench/fullstack/.build-source");
    writeFileSync(archiveResult, "{}");
    writeFileSync(stamp, "a".repeat(64) + "\n");
    const firstApp = run("fastapi", "0-3", extract);
    assert.equal(firstApp.status, 0, firstApp.stderr);
    const nextApp = run("express", "0-3", extract);
    assert.equal(nextApp.status, 0, nextApp.stderr);
    const bound = readFileSync(archiveResult, "utf8");
    assert.equal(JSON.parse(bound).express.inputs.uploadSha256, "a".repeat(64));
    writeFileSync(stamp, "b".repeat(64) + "\n");
    incompatible(run("express", "0-3", extract));
    assert.equal(readFileSync(archiveResult, "utf8"), bound);

    // Switch revisions while A's recipe module is evaluating. A directory-identity check
    // alone cannot distinguish A's loaded recipe from B's clean checkout and HEAD.
    const recipePath = "bench/fullstack/builds.mjs";
    const diagnosticPath = "bench/fullstack/docker-rebuild.mjs";
    const diagnosticBody = readFileSync(join(root, diagnosticPath), "utf8") + `
      if (process.env.BUILD_SWITCH_TO) (await import("node:fs")).appendFileSync(process.env.BUILD_TRACE, "diagnostic source A\\n");
    `;
    const fixtureRecipe = readFileSync(join(root, recipePath), "utf8") + `
      import { spawnSync as switchFixture } from "node:child_process";
      if (process.env.BUILD_SWITCH_TO) {
        const r = switchFixture("git", ["checkout", "--quiet", "--detach", process.env.BUILD_SWITCH_TO],
          { cwd: process.cwd(), encoding: "utf8", timeout: 5_000 });
        if (r.status !== 0) throw new Error("could not switch fixture revision: " + r.stderr);
      }
      recipes.express.deps = "echo fixture-recipe-A";
    `;
    writeFileSync(join(root, recipePath), fixtureRecipe);
    writeFileSync(input, Buffer.concat([clean, Buffer.from("\nfixture-context-A\n")]));
    writeFileSync(join(root, diagnosticPath), diagnosticBody);
    git(["add", recipePath, diagnosticPath, view]);
    git([...commit, "fixture A"]);
    const a = git(["rev-parse", "HEAD"]);
    writeFileSync(join(root, recipePath), fixtureRecipe.replace("fixture-recipe-A", "fixture-recipe-B"));
    writeFileSync(input, Buffer.concat([clean, Buffer.from("\nfixture-context-B\n")]));
    writeFileSync(join(root, diagnosticPath), diagnosticBody.replace("diagnostic source A", "diagnostic source B"));
    git(["add", recipePath, diagnosticPath, view]);
    git([...commit, "fixture B"]);
    const b = git(["rev-parse", "HEAD"]);
    git(["checkout", "--quiet", "--detach", a]);
    const identity = lstatSync(root, { bigint: true });
    const switched = run("express", "0-3", root, false, "switch-test", b);
    assert.equal(switched.status, 0, switched.stderr);
    assert.equal(git(["rev-parse", "HEAD"]), b, "the fixture really changed the checked-out commit");
    assert.equal(lstatSync(root, { bigint: true }).ino, identity.ino, "the checkout directory was not replaced");
    const paired = JSON.parse(readFileSync(join(root, "bench/fullstack/results/switch-test/build.json"), "utf8")).express;
    assert.equal(paired.inputs.commit, a, "the result must name the revision of its loaded recipe");
    assert.equal(paired.complete, true);
    const observed = readFileSync(trace, "utf8");
    assert.match(observed, /context from fixture-context-A/);
    assert.match(observed, /recipe from fixture-recipe-A/);
    assert.match(observed, /diagnostic source A/);
    assert.match(observed, /diagnostic context from fixture-context-A/);
    assert.doesNotMatch(observed, /diagnostic source B/);
    assert.doesNotMatch(observed, /fixture-(?:context|recipe)-B/);
    const diagnosed = JSON.parse(readFileSync(join(root, "bench/fullstack/results/switch-test/docker-rebuild.json"), "utf8")).express;
    assert.equal(diagnosed.commit, a.slice(0, 8));
    assert.equal(diagnosed.dirty, false);
    for (const [round, expected, count, removed, volumes] of /** @type {const} */ ([
      ["rebuild-list-refused", 0, 0, 0, 0],
      ["rebuild-complete", 0, 3, 3, 3], ["rebuild-settled", 0, 1, 1, 1],
      ["rebuild-context-switched", 0, 1, 1, 1], ["rebuild-daemon-replaced", 4, 1, 0, 0],
      ["rebuild-later-failure", 4, 1, 0, 0],
      ["rebuild-restarted", 0, 1, 1, 1], ["rebuild-counter-regressed", 0, 1, 1, 1],
      ["rebuild-cpu-unreadable", 0, 1, 1, 1], ["rebuild-cpu-refused", 0, 1, 1, 1],
      ["rebuild-uncertain", 4, 1, 1, 0], ["rebuild-unacknowledged", 4, 1, 0, 0],
      ["rebuild-client-timeout", 4, 1, 0, 0], ["rebuild-client-signal", 4, 1, 0, 0],
      ["rebuild-client-wrapper-1", 4, 1, 0, 0],
      ["rebuild-client-wrapper-255", 4, 1, 0, 0], ["rebuild-client-wrapper-143", 4, 1, 0, 0],
    ])) {
      const rebuild = run("fastapi", "0-3", root, false, round);
      assert.equal(rebuild.status, expected, `${round}: ${rebuild.stderr}`);
      const calls = readFileSync(trace, "utf8");
      assert.doesNotMatch(calls, /^other daemon /m);
      const owned = [...calls.matchAll(/^create (bb-dr-[a-f0-9-]+) ([a-f0-9]{64})$/gm)];
      assert.equal(owned.length, count, calls);
      assert.equal(new Set(owned.map(([, name]) => name)).size, count);
      assert.deepEqual(calls.match(/^rm [a-f0-9]{64}$/gm) ?? [],
        owned.slice(0, removed).map(([, , id]) => "rm " + id), "remove only by acknowledged container ID");
      assert.deepEqual(calls.match(/^removed volume .+$/gm) ?? [],
        owned.slice(0, volumes).map(([, name]) => "removed volume buildx_buildkit_" + name + "0_state"));
      const marker = join(root, "bench/fullstack/results", round, PENDING_DIRECT_BUILD);
      assert.equal(existsSync(marker), expected === 4);
      const builderNote = join(dirname(dirname(marker)), `.docker-rebuild-${round}.pending.json`);
      assert.equal(existsSync(builderNote), expected === 4, "retain only an unsettled builder note");
      const rows = JSON.parse(readFileSync(join(dirname(marker), "docker-rebuild.json"), "utf8"));
      assert.equal(rows.fastapi.complete, round === "rebuild-complete");
      if (round === "rebuild-later-failure") {
        assert.ok(rows.fastapi.cold, "retain the completed cold build");
        assert.equal(rows.fastapi.kept.runs.length, 1, "retain the completed warm build");
        assert.equal(rows.fastapi.imported, undefined);
        assert.match(rows.fastapi.error, /completion unconfirmed.*daemon resources retained/);
      }
      if (round === "rebuild-settled" || round === "rebuild-context-switched" || round === "rebuild-uncertain") {
        assert.match(rows.fastapi.error, /ran no RUN step/, "the build exited zero before measurement validation failed");
      }
      if (round === "rebuild-cpu-unreadable") assert.match(rows.fastapi.error, /^no usage_usec in the builder's cpu\.stat$/);
      if (round === "rebuild-cpu-refused") assert.match(rows.fastapi.error, /^builder CPU counter read failed$/);
      // Builder and Docker output never reaches a saved row or the run's output.
      assert.doesNotMatch(JSON.stringify(rows) + rebuild.stdout + rebuild.stderr, /private-buildx-CANARY/);
      if (round === "rebuild-uncertain") assert.match(rows.fastapi.error, /removal unconfirmed/);
      if (round === "rebuild-daemon-replaced") assert.match(rows.fastapi.error, /Engine identity changed or is unconfirmed/);
      if (round.startsWith("rebuild-client-")) {
        assert.match(rows.fastapi.error, /completion unconfirmed.*daemon resources retained/);
        const outcome = round === "rebuild-client-timeout" ? "client timeout" : round === "rebuild-client-signal"
          ? "client signal SIGKILL" : "client exit " + round.split("-").at(-1);
        assert.ok(rows.fastapi.error.endsWith(`(${outcome})`), `saved diagnostic should name ${outcome}`);
        assert.ok((rebuild.stdout + rebuild.stderr).includes(outcome), `run output should name ${outcome}`);
        assert.equal(rows.fastapi.cold, undefined, "no partial measured build from an unacknowledged command");
      }
      if (round === "rebuild-restarted" || round === "rebuild-counter-regressed") {
        assert.match(rows.fastapi.error, round === "rebuild-restarted" ? /builder start changed/ : /CPU counter went backwards/);
        assert.equal(rows.fastapi.cold, undefined, "invalid CPU measurements are not retained");
      }
      if (round === "rebuild-list-refused") assert.match(rows.fastapi.error, /builder preflight refused before registration/);
      if (expected === 4) {
        assert.match(rebuild.stderr, /Docker rebuild builder custody unconfirmed/);
        assert.match(rebuild.stderr, /Docker rebuild custody unconfirmed for fastapi/);
        const retained = readdirSync(temp).filter((name) => name.startsWith("corten-docker-rebuild-"));
        assert.equal(retained.length, 1);
        assert.equal(readdirSync(join(temp, retained[0])).filter((name) => name.startsWith("buildx-")).length, 1);
        rmSync(join(temp, retained[0]), { recursive: true }); // All daemon resources were mocked.
        rmSync(marker);
        rmSync(builderNote);
      }
    }
    const remoteRound = join(root, "bench/fullstack/results/rebuild-remote");
    const remoteOutput = join(remoteRound, "docker-rebuild.json");
    const oldDiagnostic = { complete: true, cold: { ms: 1 }, kept: { ms: 2 }, imported: { ms: 3 } };
    const tornRound = join(dirname(remoteRound), "rebuild-torn-save");
    const tornOutput = join(tornRound, "docker-rebuild.json");
    const oldBytes = JSON.stringify({ fastapi: oldDiagnostic, express: oldDiagnostic });
    mkdirSync(tornRound, { recursive: true });
    writeFileSync(tornOutput, oldBytes);
    const torn = run("fastapi", "0-3", root, false, "rebuild-torn-save");
    assert.equal(torn.status, 4, torn.stderr);
    assert.equal(readFileSync(tornOutput, "utf8"), oldBytes, "a partial staged write cannot destroy completed rows");
    assert.doesNotMatch(readFileSync(trace, "utf8"), /^create bb-dr-/m);
    rmSync(join(tornRound, PENDING_DIRECT_BUILD)); // No real Docker work.
    mkdirSync(remoteRound, { recursive: true });
    writeFileSync(remoteOutput, JSON.stringify({ fastapi: oldDiagnostic, express: oldDiagnostic }));
    const remoteBuild = run("fastapi", "0-3", root, false, "rebuild-remote");
    assert.equal(remoteBuild.status, 0, remoteBuild.stderr);
    assert.ok(!existsSync(join(remoteRound, PENDING_DIRECT_BUILD)), "read-only refusal leaves no parent custody");
    const savedRemoteBuild = JSON.parse(readFileSync(join(remoteRound, "build.json"), "utf8"));
    assert.ok(savedRemoteBuild.fastapi.clean, "the primary build remains saved");
    const { fastapi: remoteDiagnostic, express: otherDiagnostic } = JSON.parse(readFileSync(remoteOutput, "utf8"));
    assert.equal(remoteDiagnostic.complete, false);
    assert.match(remoteDiagnostic.error, /confirmed local Unix socket or Windows named pipe/);
    for (const kind of ["cold", "kept", "imported"]) assert.equal(remoteDiagnostic[kind], undefined);
    assert.deepEqual(otherDiagnostic, oldDiagnostic);
    assert.doesNotMatch(readFileSync(trace, "utf8"), /^create bb-dr-|^volume$|^buildx$/m);
    const direct = (/** @type {string} */ file, /** @type {string} */ app, /** @type {string} */ round,
      /** @type {Record<string, string>} */ extra = {}) => {
      writeFileSync(trace, "");
      return spawnSync(process.execPath, ["--experimental-test-module-mocks", "--import", fakeDocker,
        join(root, "bench/fullstack", file), round, app, "1"], { cwd: root, encoding: "utf8", timeout: 15_000,
        env: { ...gitEnv, BUILD_TRACE: trace, TMPDIR: temp, TEMP: temp, TMP: temp, ...extra } });
    };
    const gitFailure = direct("docker-rebuild.mjs", "fastapi", "direct-git-failed", { BUILD_GIT_STATUS_FAIL: "1" });
    assert.equal(gitFailure.status, 4, gitFailure.stderr);
    assert.match(gitFailure.stderr, /could not read the diagnostic Git source/);
    assert.doesNotMatch(gitFailure.stderr, /private fixture/);
    assert.equal(readFileSync(trace, "utf8"), "", "a failed Git read cannot start a diagnostic");
    assert.ok(!existsSync(join(root, "bench/fullstack/results/direct-git-failed", PENDING_DIRECT_BUILD)));
    const remote = direct("docker-rebuild.mjs", "fastapi", "direct-remote", { BUILD_REBUILD_MODE: "rebuild-remote" });
    assert.notEqual(remote.status, 0);
    assert.match(remote.stderr, /Docker rebuild needs a confirmed local Unix socket or Windows named pipe/);
    assert.equal(readFileSync(trace, "utf8"), "context\n", "an unsupported socket must not reach the Engine");
    assert.ok(!existsSync(join(root, "bench/fullstack/results/direct-remote", PENDING_DIRECT_BUILD)));
    const failed = direct("docker-rebuild.mjs", "fastapi", "direct-rebuild", { BUILD_REBUILD_MODE: "rebuild-uncertain" });
    assert.equal(failed.status, 1, failed.stderr);
    assert.match(failed.stderr, /Docker rebuild builder custody unconfirmed/);
    const pending = join(root, "bench/fullstack/results/direct-rebuild", PENDING_DIRECT_BUILD);
    assert.match(readFileSync(pending, "utf8"), /^direct-build\/v1 /);
    const blocked = direct("rust-analyzer.mjs", "corten", "direct-other");
    assert.equal(blocked.status, 4, blocked.stderr);
    assert.equal(readFileSync(trace, "utf8"), "", "the other direct diagnostic cannot pass the pending custody marker");
    rmSync(pending); // There was no real Docker work.
    rmSync(join(dirname(dirname(pending)), ".docker-rebuild-direct-rebuild.pending.json"));
    const settled = direct("rust-analyzer.mjs", "corten", "direct-ra-settled");
    assert.equal(settled.status, 0, settled.stderr);
    assert.ok(!existsSync(join(root, "bench/fullstack/results/direct-ra-settled", PENDING_DIRECT_BUILD)));
    const ra = direct("rust-analyzer.mjs", "corten", "direct-ra-uncertain", { BUILD_RA_REMOVE_FAIL: "1" });
    assert.equal(ra.status, 1, ra.stderr);
    assert.match(ra.stderr, /rust-analyzer Docker work unconfirmed/);
    assert.match(readFileSync(trace, "utf8"), /^remove a{64}$/m);
    const raPending = join(root, "bench/fullstack/results/direct-ra-uncertain", PENDING_DIRECT_BUILD);
    assert.match(readFileSync(raPending, "utf8"), /^direct-build\/v1 /);
    rmSync(raPending); // There was no real Docker work.

    const interruptedRound = join(root, "bench/fullstack/results/direct-rebuild-interrupted");
    const interruptedOutput = join(interruptedRound, "docker-rebuild.json");
    const decoy = join(temp, "corten-docker-rebuild-decoy", "buildx-decoy");
    mkdirSync(decoy, { recursive: true });
    mkdirSync(interruptedRound, { recursive: true });
    writeFileSync(interruptedOutput, JSON.stringify({ fastapi: oldDiagnostic, express: oldDiagnostic }));
    const interruptedRebuild = direct("docker-rebuild.mjs", "fastapi", "direct-rebuild-interrupted",
      { BUILD_REBUILD_MODE: "rebuild-interrupted" });
    assert.equal(interruptedRebuild.status, 73, interruptedRebuild.stderr);
    const calls = readFileSync(trace, "utf8");
    const [, name] = /^create (bb-dr-[a-f0-9-]+) [a-f0-9]{64}$/m.exec(calls) ?? [];
    const container = `buildx_buildkit_${name}0`;
    const volume = container + "_state";
    assert.ok(calls.endsWith(`\nallocated ${volume}\n`), "interrupted after volume creation, before bootstrap");
    const note = JSON.parse(readFileSync(join(dirname(interruptedRound), ".docker-rebuild-direct-rebuild-interrupted.pending.json"), "utf8"));
    const { config, ...binding } = note;
    assert.deepEqual(binding, { schema: "docker-rebuild-pending/v1", round: "direct-rebuild-interrupted", app: "fastapi",
      endpoint: "unix:///fixture-original.sock", engine: "fixture-original", name, container, volume, token: name.slice(6) });
    assert.match(basename(config), /^buildx-/);
    assert.equal(dirname(dirname(config)), temp);
    assert.ok(lstatSync(config).isDirectory());
    assert.notEqual(config, decoy);
    assert.ok(lstatSync(decoy).isDirectory());
    assert.match(readFileSync(join(interruptedRound, PENDING_DIRECT_BUILD), "utf8"), /^direct-build\/v1 /);
    const afterInterruption = JSON.parse(readFileSync(interruptedOutput, "utf8"));
    assert.equal(afterInterruption.fastapi.complete, false, "a rerun has already replaced its old completed result");
    for (const kind of ["cold", "kept", "imported"]) assert.equal(afterInterruption.fastapi[kind], undefined);
    assert.deepEqual(afterInterruption.express, oldDiagnostic);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("summary refuses a marked build whose saved image chain breaks", () => {
  const root = mkdtempSync(join(tmpdir(), "build-replay-"));
  try {
    const source = join(import.meta.dirname, "summarize.mjs");
    const bench = resolve(import.meta.dirname, "..");
    for (const file of importClosure(source)) {
      const copy = join(root, relative(bench, file));
      mkdirSync(dirname(copy), { recursive: true });
      copyFileSync(file, copy);
    }
    const dir = join(root, "fullstack", "results", "r1");
    mkdirSync(dir, { recursive: true });
    const file = join(dir, "build.json"), summary = join(dir, "summary.json");
    const id = (digit) => `sha256:${digit.repeat(64)}`;
    const costs = { ms: 10, cpuS: 0.1, peakMiB: 4 };
    const step = (input, output) => ({ ...costs, inputImageId: id(input), ...(output === undefined ? {} : { outputImageId: id(output) }) });
    const gin = {
      inputs: { stepImages: "docker-image-id/v1", runs: 1 }, complete: true,
      deps: step("1", "2"), build: step("2", "3"), clean: costs,
      rebuild: { ...costs, runs: [step("3")] },
      dev: { clean: step("2", "4"), rebuild: { ...costs, runs: [step("4")] } },
    };
    const run = () => spawnSync(process.execPath, [join(root, relative(bench, source)), "r1"], {
      encoding: "utf8", timeout: 15_000, env: { ...process.env, BENCH_TIER: "defaults", BENCH_APPS: "corten,gin" },
    });
    writeFileSync(file, JSON.stringify({ gin }));
    const good = run();
    assert.equal(good.status, 0, good.stderr);
    const kept = readFileSync(summary, "utf8");
    assert.deepEqual(JSON.parse(kept).build, { gin });
    for (const bad of [
      { ...gin, build: step("5", "3") },
      { ...gin, rebuild: { ...gin.rebuild, runs: [costs] } },
    ]) {
      writeFileSync(file, JSON.stringify({ gin: bad }));
      const refused = run();
      assert.equal(refused.status, 1, refused.stdout);
      assert.match(refused.stderr, /saved build image receipts are invalid/i);
      assert.equal(readFileSync(summary, "utf8"), kept);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
