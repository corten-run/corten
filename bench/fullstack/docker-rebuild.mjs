// Each app's own `docker build` (its Dockerfile, cache mounts and all) after the item page's edit,
// with BuildKit's cache warm, as CI with a cache builds it:
//   node docker-rebuild.mjs <round> [apps=all] [runs=3]
// Each app gets a builder of its own (`docker buildx create --driver docker-container`), pinned
// to BENCH_BUILD_CPUS (otherwise the host's first four, as build.mjs) with build.mjs's memory cap,
// since BuildKit takes no core pinning itself. On it:
// 1. Cold: the image built once with nothing cached, base images pulled included (so the network
//    is in it), exporting its layer cache (`--cache-to type=local,mode=max`, its export and
//    compression in the time too).
// 2. Kept: `runs` builds on that builder, each after the edit (the button's title, with the run's
//    number, so each changes the file from what the one before it built): its layers and its
//    cache mounts (cargo's target/, npm's cache) are there, as on a CI runner that keeps its
//    builder or a developer's machine.
// 3. Imported: `runs` builds after the same edits, each on a new builder given only the layer
//    cache step 1 exported (`--cache-from`), as a hosted runner restoring a cache gets: BuildKit
//    exports no cache mount, so a step after the source's COPY starts with an empty one, and the
//    new builder may pull the base images again.
// Every build resolves the Dockerfile's syntax image and base tags over the network. Each writes
// only to BuildKit's cache (`--output type=cacheonly`), so no image export or load is in its
// time. Wall time, the builder container's CPU time (its cgroup's usage_usec before and after),
// and for cargo the crates it compiled. A build after the edit that ran no step fails, since its
// time would be a cache hit's. The edit is made in a copy of the app's build context, from
// the build worker's snapshot or, when run directly, this checkout's working tree.
// Results merge into results/<round>/docker-rebuild.json.
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { syncDirectory } from "./build-custody.mjs";
import { directDiagnostic } from "./build-diagnostic.mjs";
import { compiledIn, contextOf, copyFilter, dockerfileOf, median, ranARun, ranSteps, rebuildTimeoutMs, recipes, runChange } from "./builds.mjs";
import { RebuildCommandUnsettled, RebuildCustodyError, UnsupportedRebuildEndpoint, pinRebuildDocker, rebuildDockerOutput, runRebuildCommand, withRebuildBuilder } from "./docker-rebuild-builder.mjs";
import { rebuildPendingNote } from "./round.mjs";

/** @typedef {import("./docker-rebuild-builder.mjs").Docker} Docker
 * @typedef {{name: string, id: string, verify: () => void}} Builder */

export function runDiagnostic(/** @type {import("./build-diagnostic.mjs").DiagnosticContext} */ { here, repo, source },
  /** @type {string[]} */ args, begin = () => {}) {
  const [round = "r1", appsArg = Object.keys(recipes).join(","), runsArg = "3"] = args;
  const runs = Number(runsArg);
  if (!Number.isInteger(runs) || runs < 1) throw new Error("runs is a whole number, 1 or more");
  const apps = appsArg.split(",");
  for (const name of apps) if (!recipes[name]) throw new Error(`no build recipe for ${name}`);
  const minute = 60_000;
  // Each command ends well inside build.mjs's call limit (90 minutes), so a hang fails this
  // script's app, not the call: a build may take 20 minutes, anything else 10. An app's seven builds
  // together could still pass it at worst, which stops the call as any other.
  const results = join(here, "results"), roundDir = join(results, round);
  const outFile = join(roundDir, "docker-rebuild.json");
  // Private local reconciliation data, outside the round's report and raw archive.
  const pending = join(results, rebuildPendingNote(round));
  if (lstatSync(pending, { throwIfNoEntry: false })) {
    throw new Error("Docker rebuild has an unreconciled builder note for this round");
  }
  /** @type {Record<string, any>} */
  const out = existsSync(outFile) ? JSON.parse(readFileSync(outFile, "utf8")) : {};
  const save = () => {
    mkdirSync(roundDir, { recursive: true });
    const stage = mkdtempSync(join(results, ".rebuild-save-"));
    try {
      const file = join(stage, "docker-rebuild.json");
      writeFileSync(file, JSON.stringify(out, null, 1), { flush: true });
      renameSync(file, outFile);
      syncDirectory(roundDir);
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  };
  const preflight = () => {
    const daemon = pinRebuildDocker();
    const query = (/** @type {string[]} */ args) => runRebuildCommand("docker", args, 10 * minute, daemon.env).stdout.trim();
    const hostCores = Number(query(["info", "--format", "{{.NCPU}}"]));
    const cores = process.env.BENCH_BUILD_CPUS ?? `0-${Math.min(4, hostCores || 4) - 1}`;
    const hostMemory = Number(query(["info", "--format", "{{.MemTotal}}"]));
    const memoryCap = Math.min(12 * 2 ** 30, (hostMemory || 16 * 2 ** 30) - 2 * 2 ** 30);
    const buildx = query(["buildx", "version"]);
    return { daemon, hostCores, cores, memoryCap, buildx };
  };
  let checked;
  try { checked = preflight(); }
  catch (cause) {
    // Only read-only Docker queries have run. Record a settled diagnostic refusal so a
    // worker can finish its already-saved build, without reusing an older diagnostic row.
    const error = cause instanceof UnsupportedRebuildEndpoint ? cause.message :
      "Docker rebuild preflight could not confirm the Engine or Buildx";
    for (const name of apps) out[name] = { ...source, measuredAt: new Date().toISOString(), complete: false, error };
    save();
    console.error(error);
    return false;
  }
  const { daemon, hostCores, cores, memoryCap, buildx } = checked;
  // What the root's .dockerignore leaves out anyway, and what is large and never in a context.
  const skip = new Set([".git", "node_modules", "target", "tmp", "results"]);

  /** @param {Docker} docker @param {string} id */
  const usec = (docker, id) => {
    // Saved rows and logs get fixed text, never what the builder or Docker returned.
    let stat;
    try { stat = docker(["exec", id, "cat", "/sys/fs/cgroup/cpu.stat"]); }
    catch (cause) {
      const Failure = cause instanceof RebuildCommandUnsettled ? RebuildCommandUnsettled : Error;
      throw new Failure("builder CPU counter read failed", { cause });
    }
    const m = /^usage_usec (\d+)$/m.exec(stat);
    if (!m) throw new Error("no usage_usec in the builder's cpu.stat");
    const value = Number(m[1]);
    if (!Number.isSafeInteger(value)) throw new Error("builder CPU counter is not a safe integer");
    return value;
  };
  /** One measured build of `dockerfile` in `context`, with extra buildx arguments.
   * @param {Builder} builder @param {Docker} must @param {string} context @param {string} dockerfile
   * @param {string[]} extra @param {boolean} mustRun */
  const build = ({ name, id, verify }, must, context, dockerfile, extra, mustRun) => {
    verify();
    const c = usec(must, id);
    const s = Date.now();
    let output;
    try {
      output = must(["buildx", "build", "--builder", name, "--progress", "plain", "--output", "type=cacheonly", "-f", dockerfile, ...extra, context], rebuildTimeoutMs);
    } catch (cause) {
      if (cause instanceof RebuildCommandUnsettled) {
        const outcome = cause.buildOutcome ?? "client outcome unavailable";
        throw new RebuildCustodyError([cause], `BuildKit builder ${name}: build completion unconfirmed; daemon resources retained (${outcome})`, { cause });
      }
      throw cause;
    }
    const ms = Date.now() - s;
    const after = usec(must, id);
    verify();
    if (after < c) throw new Error("builder CPU counter went backwards");
    const cpuS = +((after - c) / 1e6).toFixed(1);
    const ran = ranSteps(output);
    if (mustRun && !ranARun(ran)) throw new Error(`a build after the edit ran no RUN step (it ran ${ran.length} other steps)`);
    const compiled = compiledIn(output);
    return { ms, cpuS, ran: ran.length, ...(compiled.length ? { compiled } : {}) };
  };
  const summary = (/** @type {{ ms: number, cpuS: number, ran: number, compiled?: string[] }[]} */ list) => ({ ms: median(list.map((r) => r.ms)), cpuS: median(list.map((r) => r.cpuS)), runs: list });

  begin();
  const scratch = mkdtempSync(join(tmpdir(), "corten-docker-rebuild-"));
  /** @param {string} app @param {(builder: Builder, docker: Docker) => void} work */
  const rebuildWith = (app, work) => {
    const config = mkdtempSync(join(scratch, "buildx-"));
    let failure, saved;
    try {
      const env = { ...daemon.env, BUILDX_CONFIG: config };
      const docker = (/** @type {string[]} */ args, timeout = 10 * minute) => {
        const output = runRebuildCommand("docker", args, timeout, env);
        return rebuildDockerOutput(args, output);
      };
      withRebuildBuilder(docker, daemon, cores, memoryCap, (plan) => {
        const bytes = JSON.stringify({ schema: "docker-rebuild-pending/v1", round, app, endpoint: daemon.endpoint, engine: daemon.id, config, ...plan });
        writeFileSync(pending, bytes, { flag: "wx", mode: 0o600, flush: true });
        syncDirectory(results);
        saved = bytes;
      }, (builder) => work(builder, docker));
    } catch (e) {
      failure = { error: e };
      throw e;
    } finally {
      if (!(failure?.error instanceof RebuildCustodyError)) {
        if (saved !== undefined) try {
          if (readFileSync(pending, "utf8") !== saved) throw new Error("pending builder note changed");
          unlinkSync(pending);
          syncDirectory(results);
        } catch (cause) {
          throw new RebuildCustodyError(failure ? [failure.error, cause] : [cause], "builder note release unconfirmed",
            { cause: failure?.error ?? cause });
        }
        rmSync(config, { recursive: true, force: true });
      }
    }
  };
  for (const name of apps) {
    const r = recipes[name];
    const ctx = join(scratch, name);
    const cache = join(scratch, `${name}-cache`);
    const relContext = contextOf(name);
    const context = join(ctx, relContext);
    const dockerfile = join(ctx, dockerfileOf(name));
    const editFile = join(context, r.edit);
    /** @type {Record<string, any>} */
    const entry = { cores, memoryCap, hostCores, buildx, ...source, measuredAt: new Date().toISOString(), complete: false };
    out[name] = entry;
    const keep = (/** @type {string} */ key, /** @type {unknown} */ value) => { entry[key] = value; save(); return value; };
    try {
      // The context as it is on disk, with its Dockerfile when that is outside it (card-market's is
      // inside the repository root, its context).
      const left = relContext === "." ? new Set([...skip, "bench"]) : skip;
      cpSync(join(repo, relContext), context, { recursive: true, filter: copyFilter(join(repo, relContext), left) });
      if (!existsSync(dockerfile)) cpSync(join(repo, dockerfileOf(name)), dockerfile);
      const original = readFileSync(editFile, "utf8");
      const at = (/** @type {number} */ i) => {
        const { from, to } = runChange(name, i);
        if (original.split(from).length !== 2) throw new Error(`${name}: ${r.edit} does not have exactly one ${from}`);
        writeFileSync(editFile, original.replace(from, to));
      };
      // Do not leave the previous completed result on disk once Docker mutation can start.
      save();
      rebuildWith(name, (kept, docker) => {
        keep("cold", build(kept, docker, context, dockerfile, ["--cache-to", `type=local,dest=${cache},mode=max`], false));
        console.log(name, "cold", JSON.stringify(entry.cold));
        const keptRuns = [];
        for (let i = 1; i <= runs; i += 1) {
          at(i);
          keptRuns.push(build(kept, docker, context, dockerfile, [], true));
          console.log(name, `kept ${i}`, JSON.stringify(keptRuns.at(-1)));
          keep("kept", summary(keptRuns));
        }
      });
      const importedRuns = [];
      for (let i = 1; i <= runs; i += 1) {
        at(runs + i);
        rebuildWith(name, (fresh, docker) => {
          importedRuns.push(build(fresh, docker, context, dockerfile, ["--cache-from", `type=local,src=${cache}`], true));
          console.log(name, `imported ${i}`, JSON.stringify(importedRuns.at(-1)));
          keep("imported", summary(importedRuns));
        });
      }
      keep("complete", true);
    } catch (e) {
      if (e instanceof RebuildCustodyError) {
        console.error(`Docker rebuild builder custody unconfirmed: ${e.message}; kept ${scratch}`);
        process.exitCode = 1;
      }
      keep("error", e instanceof Error ? e.message : String(e));
      console.log(`${name} failed: ${entry.error}`);
    } finally {
      if (!process.exitCode) {
        rmSync(ctx, { recursive: true, force: true });
        rmSync(cache, { recursive: true, force: true });
      }
    }
    if (process.exitCode) break;
  }
  if (!process.exitCode) rmSync(scratch, { recursive: true, force: true });
}

if (import.meta.main) await directDiagnostic(import.meta.url, (context, args, begin) => {
  if (runDiagnostic(context, args, begin) === false) process.exitCode = 1;
});
