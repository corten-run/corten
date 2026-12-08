// Build cost: what it takes to get each app from a clean checkout to its production build, and to
// build it again after a one-line change to its item page's view, run in containers on a fixed
// number of cores. For each app:
// 1. Its toolchain image with its source copied in (the app's own build context and .dockerignore,
//    as its image's build has).
// 2. Dependencies: its Dockerfile's dependency layer (npm install, dotnet restore, mix deps.get
//    and deps.compile, Drogon's own build, ...; for Rust, `cargo fetch`, since its Dockerfiles
//    fetch and compile in one step), which downloads them, so its time depends on the network.
// 3. Clean build: its Dockerfile's build step on that tree (for Rust, this compiles every
//    dependency too, which the other ecosystems mostly install built).
// 4. Rebuild: the same build again after the edit in builds.mjs, on the tree the clean build left,
//    so with whatever cache the tool keeps (cargo's target/, .next/cache, _build, obj); `runs`
//    times, each from the same clean-built tree. A cargo rebuild that compiled nothing fails.
// Only Corten's clean build runs with cargo's --timings, which records when each crate starts and
// ends.
// 5. For an app whose development loop compiles the whole program after each save (`dev` in
//    builds.mjs: the Rust, Go and C++ apps; Corten's `corten dev` runs `cargo build`): its
//    development build clean, then again after the same edit, `runs` times.
// 6. Disk: what the dependency step, the production build and the development build each wrote
//    (the container's own layer; for Rust, mostly target/).
// 7. For the Rust apps, after the above is saved (a failure here costs only these): the editor's
//    loop, `cargo check --all-targets` clean, then again after the edit, `runs` times (what
//    rust-analyzer runs for its diagnostics on save), and the tests compiled without running them
//    (`cargo test --no-run`) from the dependencies, then again after the edit. For an app whose
//    recipe lists other kinds of edit (Corten's: a handler's body, a type the pages share, a
//    `messages!` entry, a route added), the development rebuild after each.
// 8. With BENCH_BUILD_SCALE (vCPU sets, as `1-2,0-7`), the clean production build again on each,
//    for the apps in BENCH_BUILD_SCALE_APPS (default corten and axum-maud, the anchor); and for
//    those that build with cargo, the development build clean and after the edit linked by mold
//    instead of the toolchain's default linker, with the linker each build used.
// 9. For Corten's card-market: cargo's per-crate timings of the clean build, and rustc's passes
//    and macro expansion statistics for the app's crate alone (-Ztime-passes and -Zmacro-stats,
//    nightly-only flags allowed on stable with RUSTC_BOOTSTRAP=1, for this diagnosis only).
// 10. After the app's results are saved: docker-rebuild.mjs (its own `docker build` after the edit
//    with BuildKit's cache warm) for the apps in BENCH_DOCKER_REBUILD_APPS (default corten and
//    axum-maud), and rust-analyzer.mjs (the language server's own latency) for the Rust apps, each
//    writing a file of its own in the round's folder.
// Each step runs in a container of its own, so its CPU time and memory are its own: wall time,
// CPU-seconds (the container's cgroup counter: the work, whatever the core count) and the peak of
// its processes' memory (sampled five times a second, without the page cache).
// Usage: node build.mjs <round> [apps=all] [runs=3]
// BENCH_BUILD_CPUS pins the builds to those cores (droplet.mjs: 1-4); otherwise to the host's
// first four, the vCPUs of a standard CI runner. Pinned, not a CPU quota, so `nproc` and Node's
// `availableParallelism()` see four, as on the runner; Node's `os.cpus()` still lists every core
// of the host (README, caveat 14). Each step may use 12 GiB of memory (less on a smaller host), so
// a runaway build is stopped before it takes the machine. Results merge into results/<round>/build.json
// only with the same recorded inputs. Needs Docker with cgroup v2.
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { closeSync, existsSync, fsyncSync, lstatSync, mkdirSync, mkdtempSync, openSync, readFileSync, renameSync, rmdirSync, rmSync, unlinkSync, writeFileSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { tier, viaEdge } from "./apps.mjs";
import { acceptBuild, BuildCustodyError, hasPendingBuild, ROUND_BUILD_ARG, takeBuildCustody } from "./build-custody.mjs";
import { buildImageId, buildRow, cargoBuilds, changeOf, contextOf, crateCost, median, oomKills, readStep, recipes, rustcPasses, sourceDockerfile, stepScript, timingUnits, touchThen } from "./builds.mjs";
import { HALT_BUILD_EXIT, JOURNALED_BUILD_ARG, PENDING_DIRECT_BUILD, journalOwnsBuild, roundDirectory, unfinishedBuildStart } from "./round.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..");
const args = process.argv.slice(2);
const journaled = args.at(-1) === JOURNALED_BUILD_ARG;
const handedOff = journaled || args.at(-1) === ROUND_BUILD_ARG;
if (handedOff) args.pop();
const [round = "r1", appsArg = Object.keys(recipes).join(","), runsArg = "3"] = args;
if (!roundDirectory(round)) throw new Error("the round must be a single directory name using letters, digits, - or _ (r10)");
const runs = Number(runsArg);
if (!Number.isSafeInteger(runs) || runs < 1) throw new Error("runs must be a positive integer");
const git = (/** @type {string[]} */ args, { timeout = 15_000, env = fixtureGitEnv() } = {}) => {
  const r = spawnSync("git", args, { cwd: repo, env, encoding: "utf8", timeout });
  if (r.status !== 0) throw new Error("Could not read the build checkout");
  return r.stdout.trim();
};
const checkout = () => {
  // The older standalone droplet launcher unpacks a working-tree archive without .git.
  if (!existsSync(join(repo, ".git"))) return null;
  const commit = git(["rev-parse", "--verify", "HEAD"]);
  if (!/^[a-f0-9]{40}$/.test(commit)) throw new Error("Could not identify the build checkout commit");
  if (git(["status", "--porcelain", "--untracked-files=no"])) throw new Error("Build from a checkout without tracked changes");
  return commit;
};
const scaleCores = (process.env.BENCH_BUILD_SCALE ?? "").split(",").map((c) => c.trim()).filter(Boolean);
const scaleApps = (process.env.BENCH_BUILD_SCALE_APPS ?? "corten,axum-maud").split(",");
const dockerRebuildApps = (process.env.BENCH_DOCKER_REBUILD_APPS ?? "corten,axum-maud").split(",");
const hour = 3_600_000;
// An attached Docker client can forward SIGTERM and keep waiting. Stop the client at its
// deadline, then remove the owned container explicitly by ID.
const docker = (/** @type {string[]} */ args, /** @type {{ input?: string, timeout?: number }=} */ options = {}) => {
  const killSignal = args[0] === "start" || args[0] === "rm" ? "SIGKILL" : "SIGTERM";
  return spawnSync("docker", args, { encoding: "utf8", maxBuffer: 256 * 2 ** 20, timeout: options.timeout ?? hour, killSignal, input: options.input });
};
const must = (/** @type {string[]} */ args, /** @type {{ input?: string, timeout?: number }=} */ options) => {
  const r = docker(args, options);
  if (r.status !== 0) throw new Error(`docker ${args.slice(0, 3).join(" ")}: ${(r.stderr || r.error?.message || "").trim().slice(-2000)}`);
  return r.stdout;
};
const resultsRoot = join(here, "results");
const buildDir = join(resultsRoot, round);
const outFile = join(buildDir, "build.json");
const pending = join(buildDir, PENDING_DIRECT_BUILD);
const progressFile = join(here, `results-${round}.progress`);
const pendingMessage = "build container custody is unresolved; reconcile the pending round on its original Docker host before continuing";

function syncDirectory(/** @type {string} */ path) {
  if (process.platform === "win32") return;
  const dir = openSync(path, "r");
  try { fsyncSync(dir); } catch (e) { if (!["EINVAL", "ENOTSUP"].includes(/** @type {NodeJS.ErrnoException} */ (e).code ?? "")) throw e; }
  finally { closeSync(dir); }
}

// The unattended runner already holds an unfinished, boot-bound journal for the app. Otherwise
// claim this round exclusively, before changing Docker or build.json. A killed client or
// uncertain Docker reply leaves this marker, not just a failure message in a result row.
function claimBuild() {
  if (hasPendingBuild(resultsRoot)) throw new UnconfirmedBuildContainer(pendingMessage);
  const progress = lstatSync(progressFile, { throwIfNoEntry: false }) ? readFileSync(progressFile, "utf8") : "";
  if (journaled) {
    let boot = null;
    try { boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(); } catch {}
    if (!journalOwnsBuild(progress, boot, appsArg)) throw new UnconfirmedBuildContainer("build is not bound to this boot's unattended journal");
  } else if ((progress.length && !progress.endsWith("\n")) || unfinishedBuildStart(progress) !== null) {
    throw new UnconfirmedBuildContainer(pendingMessage);
  }
  if (handedOff) {
    acceptBuild(repo, round, appsArg);
    return null;
  }
  mkdirSync(buildDir, { recursive: true });
  const token = `direct-build/v1 ${randomUUID()}\n`;
  let fd;
  try { fd = openSync(pending, "wx"); }
  catch (e) {
    if (/** @type {NodeJS.ErrnoException} */ (e).code === "EEXIST") throw new UnconfirmedBuildContainer(pendingMessage);
    throw e;
  }
  try { writeFileSync(fd, token); fsyncSync(fd); } finally { closeSync(fd); }
  syncDirectory(buildDir);
  syncDirectory(resultsRoot);
  syncDirectory(here);
  return token;
}

function releaseBuild(/** @type {string} */ token) {
  if (readFileSync(pending, "utf8") !== token) throw new UnconfirmedBuildContainer(pendingMessage);
  unlinkSync(pending);
  syncDirectory(buildDir);
}

// Read source identity under checkout custody. These are the conditions this runner can compare,
// not a build-context or host evidence seal.
function readInputs() {
  const commit = checkout(), stamp = join(here, ".build-source");
  const uploadSha256 = commit === null && existsSync(stamp) ? readFileSync(stamp, "utf8").trim() : null;
  if (uploadSha256 !== null && !/^[a-f0-9]{64}$/.test(uploadSha256)) throw new Error("Invalid build source upload stamp");
  const info = (/** @type {string} */ field) =>
    spawnSync("docker", ["info", "--format", `{{.${field}}}`], { encoding: "utf8" }).stdout.trim();
  const hostCores = Number(info("NCPU"));
  const cores = process.env.BENCH_BUILD_CPUS ?? `0-${Math.min(4, hostCores || 4) - 1}`;
  const hostMemory = Number(info("MemTotal"));
  const memoryCap = Math.min(12 * 2 ** 30, (hostMemory || 16 * 2 ** 30) - 2 * 2 ** 30);
  // The layer sizes come from overlay2 on the classic store or overlayfs on containerd's.
  const storage = info("Driver") || "unknown";
  return { commit, uploadSha256, ...(commit === null ? {} : { contextSource: "git-archive/v1" }),
    stepImages: "docker-image-id/v1", tier, viaEdge, runs, cores, memoryCap, storage, scaleCores, scaleApps, dockerRebuildApps };
}
/** Existing rows must not silently be mixed with a different invocation's inputs. */
const load = (/** @type {ReturnType<typeof readInputs>} */ inputs) => {
  if (!existsSync(outFile)) return {};
  let saved;
  try { saved = JSON.parse(readFileSync(outFile, "utf8")); } catch {
    throw new Error("The saved build results cannot be read; use a new round name");
  }
  if (!saved || typeof saved !== "object" || Array.isArray(saved) ||
      Object.values(saved).some((row) => !isDeepStrictEqual(row?.inputs, inputs))) {
    throw new Error("The saved round has missing or different build inputs; use a new round name");
  }
  if (Object.keys(saved).length && inputs.commit === null && inputs.uploadSha256 === null) {
    throw new Error("The saved round has no source identity; use a new round name");
  }
  return saved;
};
/** @type {ReturnType<typeof load>} */
let out;
// Written after every step, through a file synced and then renamed into place, so a call stopped
// partway (or a kernel panic) keeps the steps it finished and never leaves half a file.
const save = () => {
  mkdirSync(dirname(outFile), { recursive: true });
  const fd = openSync(`${outFile}.tmp`, "w");
  try { writeSync(fd, JSON.stringify(out, null, 1)); fsyncSync(fd); } finally { closeSync(fd); }
  renameSync(`${outFile}.tmp`, outFile);
  // The rename is the directory's to keep. Windows cannot fsync a directory handle (EPERM), and
  // some mounts refuse it; the results are saved either way.
  syncDirectory(buildDir);
};
let scratch = "";
const pins = (/** @type {string} */ cores, /** @type {number} */ memoryCap) =>
  ["--cpuset-cpus", cores, "--memory", String(memoryCap)];

// Source and (where separate) tools-stage contexts must come from the recorded commit. Docker
// still applies each context's own .dockerignore. Creating the snapshot is outside all timings.
function snapshot(/** @type {string[]} */ names, /** @type {string | null} */ commit) {
  if (commit === null) return repo;
  const root = join(scratch, "source"), archive = join(scratch, "source.tar");
  const paths = [...new Set(names.flatMap((name) => {
    const stage = recipes[name].stage;
    return stage ? [contextOf(name), stage] : [contextOf(name)];
  }))];
  mkdirSync(root);
  // Even without --worktree-attributes, archive reads the Git directory's info/attributes.
  // Give it a new repository with only the original object directory available to read.
  const archiveGit = join(scratch, "git"), empty = join(scratch, "empty");
  writeFileSync(empty, "");
  const archiveBase = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toUpperCase() !== "GIT_ATTR_SOURCE"));
  const env = fixtureGitEnv({ GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: empty,
    GIT_ATTR_NOSYSTEM: "1", GIT_NO_REPLACE_OBJECTS: "1" }, archiveBase);
  git(["init", "--bare", "--object-format=sha1", "--template=", archiveGit], { env });
  const objects = git(["rev-parse", "--path-format=absolute", "--git-path", "objects"]);
  const archiveEnv = { ...env, GIT_OBJECT_DIRECTORY: objects };
  git([`--git-dir=${archiveGit}`, "-c", `core.attributesFile=${empty}`, "archive", "--format=tar",
    `--output=${archive}`, commit, "--", ...(paths.includes(".") ? [] : paths)], { timeout: 120_000, env: archiveEnv });
  const tarEnv = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toUpperCase() !== "TAR_OPTIONS"));
  const r = spawnSync("tar", ["-xf", archive, "-C", root], { env: tarEnv, encoding: "utf8", timeout: 120_000 });
  if (r.status !== 0) throw new Error("Could not extract the committed build contexts");
  rmSync(archive);
  return root;
}

/**
 * Runs one measured step in a new container from `image`: writes `files` (container path to
 * contents) into it first, then copies `take` (container path to host path) out after, and
 * commits it as `commit` when given, with what the step wrote to disk (`diskBytes`, the container's
 * own layer, the same in either of Docker's image stores). `cores` pins it to other cores than
 * the steps' own.
 * @param {string} name
 * @param {string} image
 * @param {string} command
 * @param {{ cores: string, memoryCap: number }} inputs
 * @param {{ files?: Record<string, string>, take?: Record<string, string>, commit?: string, cores?: string }=} options
 */
function step(name, image, command, { cores, memoryCap }, { files = {}, take = {}, commit, cores: on } = {}) {
  const inputImageId = buildImageId(image);
  const pinned = pins(on || cores, memoryCap);
  const receipt = withBuildContainer(name, inputImageId, stepScript(command), pinned, (container) => {
    for (const [path, text] of Object.entries(files)) {
      const local = join(scratch, "edit");
      writeFileSync(local, text);
      must(["cp", local, `${container}:${path}`]);
    }
    const started = docker(["start", "-a", container], { timeout: 2 * hour });
    const output = started.stdout ?? "";
    const result = readStep(output);
    if (started.status !== 0 || !result) {
      const kills = oomKills(output);
      const killed = kills ? `, its processes killed ${kills} times for passing the ${(memoryCap / 2 ** 30).toFixed(1)} GiB memory cap` : "";
      const reason = started.error ? ` (${started.error.message})` : "";
      throw new Error(`${name} failed${killed}${reason}:\n${(output + (started.stderr ?? "")).trim().slice(-4000)}`);
    }
    for (const [path, local] of Object.entries(take)) must(["cp", `${container}:${path}`, local]);
    let diskBytes, outputImageId;
    if (commit) {
      const written = Number(docker(["container", "inspect", "--size", "-f", "{{.SizeRw}}", container]).stdout.trim());
      if (written > 0) diskBytes = written;
      outputImageId = buildImageId(must(["commit", container, commit]));
    }
    return { ...result, inputImageId, ...(diskBytes === undefined ? {} : { diskBytes }), ...(outputImageId === undefined ? {} : { outputImageId }) };
  });
  console.log(name, `${(receipt.ms / 1000).toFixed(1)} s, ${receipt.cpuS} CPU-s, ${receipt.peakMiB} MiB`);
  return receipt;
}

/**
 * Docker's name is for inspection, never authority to use or remove a container.
 * @template T
 * @param {string} name
 * @param {string} image
 * @param {string} command
 * @param {string[]} pinned
 * @param {(id: string) => T} run
 */
function withBuildContainer(name, image, command, pinned, run) {
  const dockerName = `bb-${name}`;
  const created = docker(["create", "--pull=never", "--name", dockerName, ...pinned, image, "bash", "-c", command]);
  const id = created.stdout?.trim() ?? "";
  if (created.status !== 0 || !/^[a-f0-9]{64}$/.test(id)) {
    throw new UnconfirmedBuildContainer(`Docker build container creation unconfirmed: ${dockerName}`);
  }
  let cause;
  try {
    return run(id);
  } catch (e) {
    cause = e;
    throw e;
  } finally {
    if (docker(["rm", "-f", "-v", id], { timeout: 30_000 }).status !== 0) {
      throw new UnconfirmedBuildContainer(`Docker build container cleanup unconfirmed: ${id}`, cause);
    }
  }
}

class UnconfirmedBuildContainer extends Error {
  constructor(/** @type {string} */ message, /** @type {unknown} */ cause = undefined) {
    super(message +
      (cause instanceof Error ? `\nOriginal failure: ${cause.message}` : ""), { cause });
  }
}

/** Install mold outside timing, but inherit the exact dependency image of the comparison. */
/** @param {string} name @param {string} deps @param {string} tag @param {string[]} pinned */
function moldImage(name, deps, tag, pinned) {
  return withBuildContainer(name, deps, "apt-get update -qq && apt-get install -y -qq mold > /dev/null", pinned, (id) => {
    must(["start", "-a", id], { timeout: hour });
    return buildImageId(must(["commit", "--change", 'ENV RUSTFLAGS="-C linker-features=-lld -C link-arg=-fuse-ld=mold"', id, tag]));
  });
}

/** Identify the linker from .comment on a successfully inspected development build. */
function linker(/** @type {string} */ name, /** @type {string} */ image) {
  const command = "set -e; files=$(find target/debug -maxdepth 1 -type f -executable); for f in $files; do readelf -p .comment \"$f\"; done";
  const out = withBuildContainer(name, image, command, [], (id) => must(["start", "-a", id], { timeout: 30_000 }));
  return /\bmold\b/.test(out) ? "mold" : /Linker: LLD/.test(out) ? "lld" : "another";
}

/** The runs' median wall time, CPU-seconds and peak memory, and each run. */
const summary = (/** @type {{ ms: number, cpuS: number, peakMiB: number }[]} */ list) => ({
  ms: median(list.map((r) => r.ms)),
  cpuS: median(list.map((r) => r.cpuS)),
  peakMiB: median(list.map((r) => r.peakMiB)),
  runs: list,
});

function build(/** @type {string} */ name, /** @type {string} */ source, /** @type {ReturnType<typeof readInputs>} */ inputs) {
  const r = recipes[name];
  const sourceTag = `bb-${name}:src-${randomUUID()}`;
  const tag = (/** @type {string} */ what) => what === "src" ? sourceTag : `bb-${name}:${what}`;
  const context = join(source, contextOf(name));
  const editPath = `${r.workdir}/${r.edit}`;
  const change = changeOf(name);
  // The copied file's time is the host's; touched in the container, it is newer than the last
  // build by the container's clock, which cargo and make compare it with.
  const again = (/** @type {string} */ command) => touchThen(editPath, command);
  /** A rebuild that compiled nothing did not see the edit, and its time would be a no-op's. */
  const rebuilt = (/** @type {ReturnType<typeof step>} */ result, /** @type {string} */ what) => {
    if (cargoBuilds(r) && !result.compiled?.length) throw new Error(`${name}: ${what} compiled nothing after the edit`);
    return result;
  };
  // An earlier call stopped partway leaves this app's images; its results are measured again.
  const images = ["src", "deps", "built", "dev", "checked", "tested", "mold", "mold-dev"];
  for (const what of images) if (what !== "src") docker(["rmi", "-f", tag(what)]);
  /** @type {Record<string, any>} */
  const { cores, memoryCap, storage } = inputs;
  const entry = { inputs, cpus: `cores ${cores}`, memoryCap, storage, measuredAt: new Date().toISOString(), complete: false };
  out[name] = entry;
  /** Records one finished step's result and saves it at once. */
  const keep = (/** @type {string} */ key, /** @type {unknown} */ value) => { entry[key] = value; save(); return value; };
  const imagesByStage = new Map();
  const image = (stage) => {
    const id = imagesByStage.get(stage);
    if (!id) throw new Error("The build image stage has no completed receipt");
    return id;
  };
  const measure = (label, from, command, { saveAs, ...options } = {}) => {
    const receipt = step(`${name}-${label}`, image(from), command, inputs, { ...options, commit: saveAs && tag(saveAs) });
    if (saveAs) imagesByStage.set(saveAs, receipt.outputImageId);
    return receipt;
  };
  let cleanupUnconfirmed = false;
  try {
    const original = readFileSync(join(context, r.edit), "utf8");
    if (original.split(change.from).length !== 2) throw new Error(`${name}: ${r.edit} does not have exactly one ${change.from}`);
    const edited = { [editPath]: original.replace(change.from, change.to) };
    if (r.stage) must(["build", "-q", "--target", "tools", "-t", r.tools, join(source, r.stage)]);
    must(["build", "-q", "-t", sourceTag, "-f", "-", context], { input: sourceDockerfile(name) });
    // Older Buildx can print a config digest that the containerd store cannot run by ID.
    imagesByStage.set("src", buildImageId(must(["image", "inspect", "--format", "{{.Id}}", sourceTag])));
    const d = keep("deps", measure("deps", "src", r.deps, { saveAs: "deps" }));
    const timingsFile = join(scratch, `${name}-timings.html`);
    // An app with no build step (builds.mjs) records none: its server runs the source as written.
    const command = r.build;
    const b = command === undefined ? keep("build", null) : keep("build", measure("build", "deps", r.timings ? `${command} --timings` : command, {
      saveAs: "built",
      take: r.timings ? { [`${r.workdir}/target/cargo-timings/cargo-timing.html`]: timingsFile } : {},
    }));
    // Dependencies and build together: what a clean checkout costs, the network included.
    keep("clean", b ? { ms: d.ms + b.ms, cpuS: +(d.cpuS + b.cpuS).toFixed(1) } : { ms: d.ms, cpuS: d.cpuS });
    const rebuilds = [];
    if (command === undefined) keep("rebuild", null);
    else for (let i = 0; i < runs; i += 1) {
      rebuilds.push(rebuilt(measure(`rebuild-${i + 1}`, "built", again(command), { files: edited }), "the rebuild"));
      keep("rebuild", summary(rebuilds));
    }
    if (r.dev) {
      const dev = keep("dev", { clean: measure("dev", "deps", r.dev, { saveAs: "dev" }) });
      const devRebuilds = [];
      for (let i = 0; i < runs; i += 1) {
        devRebuilds.push(rebuilt(measure(`dev-rebuild-${i + 1}`, "dev", again(r.dev), { files: edited }), "the dev rebuild"));
        keep("dev", { ...dev, rebuild: summary(devRebuilds) });
      }
    }
    // What the dependency step, the production build and the development build each wrote.
    keep("disk", { depsBytes: d.diskBytes ?? null, buildBytes: b?.diskBytes ?? null, devBytes: entry.dev?.clean.diskBytes ?? null });
    keep("complete", true);
    // The editor's and the tests' loops and the other kinds of edit, after the rest is saved, each
    // group apart, so a failure costs only its own group (`loopsFailed` says which and why).
    /** Runs one group, recording its failure without stopping the others. */
    const apart = (/** @type {string} */ group, /** @type {() => void} */ run) => {
      try { run(); } catch (e) {
        if (e instanceof UnconfirmedBuildContainer) throw e;
        keep("loopsFailed", { ...entry.loopsFailed, [group]: e instanceof Error ? e.message.slice(0, 2000) : String(e) });
        console.log(`${name} ${group}: ${entry.loopsFailed[group]}`);
      }
    };
    // Other kinds of edit, each from the clean development build.
    if (r.dev) for (const e of r.edits ?? []) apart(e.kind, () => {
      const text = readFileSync(join(context, e.edit), "utf8");
      if (text.split(e.from).length !== 2) throw new Error(`${name}: ${e.edit} does not have exactly one ${e.from}`);
      const path = `${r.workdir}/${e.edit}`;
      const kind = e.kind.replace(/\W+/g, "-");
      const list = [];
      for (let i = 0; i < runs; i += 1) {
        list.push(rebuilt(measure(`dev-${kind}-${i + 1}`, "dev", touchThen(path, r.dev), { files: { [path]: text.replace(e.from, e.to) } }), `the dev rebuild after the ${e.kind} edit`));
        keep("edits", { ...entry.edits, [e.kind]: summary(list) });
      }
    });
    // The tests built from the dependencies alone, as the editor's check is: every app's the same
    // way, whatever its development build sets (cargo-leptos's debug builds use other cfgs).
    if (r.test) apart("test", () => {
      const clean = keep("test", { clean: measure("test", "deps", r.test, { saveAs: "tested" }) });
      const list = [];
      for (let i = 0; i < runs; i += 1) {
        list.push(rebuilt(measure(`test-rebuild-${i + 1}`, "tested", again(r.test), { files: edited }), "the test build"));
        keep("test", { ...clean, rebuild: summary(list) });
      }
    });
    if (r.check) apart("check", () => {
      const clean = keep("check", { clean: measure("check", "deps", r.check, { saveAs: "checked" }) });
      const list = [];
      for (let i = 0; i < runs; i += 1) {
        list.push(rebuilt(measure(`check-again-${i + 1}`, "checked", again(r.check), { files: edited }), "the check"));
        keep("check", { ...clean, again: summary(list) });
      }
    });
    if (scaleCores.length && scaleApps.includes(name) && r.build !== undefined) try {
      // The clean build on other core sets, and for cargo the development loop linked by mold.
      for (const on of scaleCores) keep("scale", { ...entry.scale, [on]: measure(`build-on-${on}`, "deps", /** @type {string} */ (r.build), { cores: on }) });
      if (r.dev && cargoBuilds(r)) {
        // Installing mold is not timed: it is a step in the image, before the measured ones. Since
        // Rust 1.90 the default linker here is rust-lld, which `linker-features=-lld` turns off.
        imagesByStage.set("mold", moldImage(`${name}-mold-setup`, image("deps"), tag("mold"), pins(cores, memoryCap)));
        const clean = measure("mold-dev", "mold", r.dev, { saveAs: "mold-dev" });
        // The linker each development build used, from the names linkers write into a binary's
        // .comment section (mold's "mold", LLD's "Linker: LLD"): the mold build's must be mold's,
        // and the default's is recorded, since the toolchain image follows the latest Rust.
        if (linker(`${name}-mold-linker`, image("mold-dev")) !== "mold") throw new Error(`${name}: the development build was not linked by mold`);
        keep("linkers", { dev: linker(`${name}-dev-linker`, image("dev")), mold: "mold" });
        const list = [];
        for (let i = 0; i < runs; i += 1) {
          list.push(rebuilt(measure(`mold-dev-rebuild-${i + 1}`, "mold-dev", again(r.dev), { files: edited }), "the mold dev rebuild"));
          keep("mold", { clean, rebuild: summary(list) });
        }
      }
    } catch (e) {
      if (e instanceof UnconfirmedBuildContainer) throw e;
      keep("scaleFailed", e instanceof Error ? e.message.slice(0, 2000) : String(e));
      console.log(`${name} scaling: ${entry.scaleFailed}`);
    }
    // Diagnostics, which a change to cargo's or rustc's output could break, after the rest is saved.
    if (r.timings) try {
      keep("crates", crateCost(timingUnits(readFileSync(timingsFile, "utf8")), r.timings.own));
      const log = join(scratch, `${name}-rustc.txt`);
      // The app's crate built again with its passes and macro statistics written out. cargo counts
      // RUSTC_BOOTSTRAP in every crate's fingerprint, so this compiles the dependencies again too:
      // the step's own time is not a rebuild's; only the passes (the app's crate) are read. Their
      // total is the crate's own compile time, which in r14 matched --timings' (37.8 s and 37.9 s).
      const command = touchThen(r.timings.touch, `RUSTC_BOOTSTRAP=1 cargo rustc --release -p ${r.timings.bin} --bin ${r.timings.bin} -- -Ztime-passes -Zmacro-stats > /tmp/rustc.txt 2>&1`);
      keep("rustcStep", measure("rustc", "built", command, { take: { "/tmp/rustc.txt": log } }));
      keep("rustc", rustcPasses(readFileSync(log, "utf8")));
    } catch (e) {
      if (e instanceof UnconfirmedBuildContainer) throw e;
      keep("diagnosticsFailed", e instanceof Error ? e.message.slice(0, 2000) : String(e));
      console.log(`${name} diagnostics: ${entry.diagnosticsFailed}`);
    }
  } catch (e) {
    // The steps that finished stay; the entry says which one failed.
    if (e instanceof UnconfirmedBuildContainer) {
      cleanupUnconfirmed = true;
      try { keep("failed", e.message.slice(0, 2000)); }
      catch { console.error("Could not save the unconfirmed build container state"); }
      throw e;
    }
    keep("failed", e instanceof Error ? e.message.slice(0, 2000) : String(e));
    console.log(`${name}: ${entry.failed}`);
  } finally {
    if (!cleanupUnconfirmed) for (const what of images) docker(["rmi", "-f", tag(what)]);
  }
  save();
  // The Docker and editor loops, scripts of their own run after this app's results are saved, so
  // a failure there costs none of them: its own `docker build` with BuildKit's cache warm, for the
  // apps in BENCH_DOCKER_REBUILD_APPS (default the anchors, corten and axum-maud), and
  // rust-analyzer's latency for the Rust apps.
  // An app whose own build failed would fail these too.
  if (!entry.failed && dockerRebuildApps.includes(name)) spawnSync(process.execPath, [join(here, "docker-rebuild.mjs"), round, name, String(runs)], { stdio: "inherit" });
  if (!entry.failed && r.ra) spawnSync(process.execPath, [join(here, "rust-analyzer.mjs"), round, name], { stdio: "inherit" });
}
/** @type {string | undefined} */
let custody;
try {
  const names = appsArg.split(",");
  for (const name of names) if (!Object.hasOwn(recipes, name)) throw new Error(`no build recipe for ${name}`);
  if (!handedOff) custody = takeBuildCustody(repo);
  const token = claimBuild();
  let inputs, source;
  try {
    inputs = readInputs();
    out = load(inputs);
    scratch = mkdtempSync(join(tmpdir(), "corten-build-"));
    source = snapshot(names, inputs.commit);
  } catch (e) {
    if (token !== null) releaseBuild(token);
    throw e;
  }
  for (const name of names) build(name, source, inputs);
  if (token !== null) releaseBuild(token);
} catch (e) {
  if (!(e instanceof UnconfirmedBuildContainer || e instanceof BuildCustodyError)) throw e;
  console.error(e.message);
  process.exitCode = HALT_BUILD_EXIT;
} finally {
  if (custody !== undefined) rmdirSync(custody);
  try { if (scratch) rmSync(scratch, { recursive: true, force: true }); }
  catch (e) {
    if (process.exitCode !== HALT_BUILD_EXIT) throw e;
    console.error("Could not remove the build scratch directory");
  }
}
for (const [name, e] of Object.entries(out ?? {})) console.log(buildRow(name, e));
