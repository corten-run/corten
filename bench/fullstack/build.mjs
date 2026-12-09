// Standalone build-cost entry point. Load build-worker.mjs and its recipes only under custody.
import { lstatSync, mkdtempSync, readFileSync, rmdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { acceptBuild, BuildCustodyError, buildInvocation, hasPendingBuild, takeBuildCustody } from "./build-custody.mjs";
import { archiveBuildTree, buildWorkerFiles, readBuildSource, readUploadStamp } from "./build-source.mjs";
import { HALT_BUILD_EXIT, journalOwnsBuild, roundDirectory, unfinishedBuildStart } from "./round.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const checkout = join(here, "..", "..");
const { args: [round = "r1", app], journaled, handedOff } = buildInvocation();
if (!roundDirectory(round)) throw new Error("the round must be a single directory name using letters, digits, - or _ (r10)");
const pending = "build container custody is unresolved; reconcile the pending round on its original Docker host before continuing";
/** @type {string | undefined} */
let custody;
/** @type {string | undefined} */
let staged;
/** @type {(() => void) | undefined} */
let finishHandoff;
let enteredWorker = false;
try {
  if (!handedOff) custody = takeBuildCustody(checkout);
  if (hasPendingBuild(join(here, "results"))) throw new BuildCustodyError(pending);
  const progressPath = join(here, `results-${round}.progress`);
  const progress = lstatSync(progressPath, { throwIfNoEntry: false }) ? readFileSync(progressPath, "utf8") : "";
  if (journaled) {
    let boot = null;
    try { boot = readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim(); } catch {}
    if (!journalOwnsBuild(progress, boot, app)) throw new BuildCustodyError("build is not bound to this boot's unattended journal");
  } else if ((progress.length && !progress.endsWith("\n")) || unfinishedBuildStart(progress) !== null) {
    throw new BuildCustodyError(pending);
  }
  if (handedOff) finishHandoff = acceptBuild(checkout, round, app);
  const generation = lstatSync(checkout, { bigint: true });
  const source = readBuildSource(checkout, here);
  // A normal Git switch leaves the directory in place. Stage the worker and recipes by
  // commit, not by path in that checkout. Its Docker contexts will use the same commit.
  let worker;
  if (source.commit === null) worker = await import("./build-worker.mjs");
  else {
    staged = mkdtempSync(join(tmpdir(), "corten-build-recipes-"));
    const tree = archiveBuildTree(checkout, staged, source.commit, buildWorkerFiles);
    if (buildWorkerFiles.some((file) => !lstatSync(join(tree, file), { throwIfNoEntry: false })?.isFile())) {
      throw new BuildCustodyError("committed build worker files are missing or redirected");
    }
    worker = await import(pathToFileURL(join(tree, "bench/fullstack/build-worker.mjs")).href);
  }
  const current = lstatSync(checkout, { bigint: true, throwIfNoEntry: false });
  if (!generation.isDirectory() || !current?.isDirectory() || current.dev !== generation.dev || current.ino !== generation.ino) {
    throw new BuildCustodyError("build checkout was replaced while its recipes were loading");
  }
  if (source.commit === null) {
    let stamp;
    try { stamp = readUploadStamp(here); } catch { /* A now-unreadable stamp is a custody refusal. */ }
    if (stamp !== source.uploadSha256) throw new BuildCustodyError("build upload stamp changed while its recipes were loading");
  }
  enteredWorker = true;
  worker.runBuild(here, source, finishHandoff);
} catch (e) {
  if (!(e instanceof BuildCustodyError)) throw e;
  console.error(e.message);
  process.exitCode = HALT_BUILD_EXIT;
} finally {
  try {
    try {
      if (staged !== undefined) rmSync(staged, { recursive: true, force: true });
      // A failure while binding the source cannot have started a Docker build.
      if (!enteredWorker && process.exitCode !== HALT_BUILD_EXIT) finishHandoff?.();
    }
    catch (e) {
      if (process.exitCode !== HALT_BUILD_EXIT) throw e;
      console.error("Could not remove the staged build recipes");
    }
  } finally {
    try { if (custody !== undefined) rmdirSync(custody); }
    catch (e) {
      if (process.exitCode !== HALT_BUILD_EXIT) throw e;
      console.error("Could not release the standalone build checkout lock");
    }
  }
}
