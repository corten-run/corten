import { spawnSync } from "node:child_process";
import { lstatSync, readFileSync, rmdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { BuildCustodyError, buildPendingMessage, claimBuild, hasPendingBuild, releaseBuild, takeBuildCustody } from "./build-custody.mjs";
import { HALT_BUILD_EXIT, PENDING_DIRECT_BUILD, roundDirectory, unfinishedBuildStart } from "./round.mjs";

/** @typedef {{here: string, repo: string, source: {commit: string, dirty: boolean}}} DiagnosticContext */

/** Run a public diagnostic under checkout custody; a build worker already holds custody. */
export async function directDiagnostic(/** @type {string} */ url,
  /** @type {(context: DiagnosticContext, args: string[], begin: () => void) => void | Promise<void>} */ run) {
  const here = dirname(fileURLToPath(url)), repo = join(here, "..", "..");
  const args = process.argv.slice(2), round = args[0] ?? "r1";
  if (!roundDirectory(round)) throw new Error("the round must be a single directory name using letters, digits, - or _ (r10)");
  const results = join(here, "results"), pending = join(results, round, PENDING_DIRECT_BUILD);
  let lock, token;
  try {
    lock = takeBuildCustody(repo);
    if (hasPendingBuild(results)) throw new BuildCustodyError(buildPendingMessage);
    const progressPath = join(here, `results-${round}.progress`);
    const progress = lstatSync(progressPath, { throwIfNoEntry: false }) ? readFileSync(progressPath, "utf8") : "";
    if ((progress.length && !progress.endsWith("\n")) || unfinishedBuildStart(progress) !== null) {
      throw new BuildCustodyError(buildPendingMessage);
    }
    const git = (/** @type {string[]} */ args) => spawnSync("git", args,
      { cwd: repo, env: fixtureGitEnv(), encoding: "utf8", timeout: 15_000 }).stdout?.trim() ?? "";
    const source = {
      commit: git(["rev-parse", "--short=8", "HEAD"]),
      dirty: git(["status", "--porcelain", "--", ".", ":!bench/fullstack/results"]) !== "",
    };
    await run({ here, repo, source }, args, () => { token ??= claimBuild(pending); });
    if (token && !process.exitCode) releaseBuild(pending, token);
  } catch (e) {
    if (!(e instanceof BuildCustodyError)) throw e;
    console.error(e.message);
    process.exitCode = HALT_BUILD_EXIT;
  } finally {
    if (lock !== undefined) rmdirSync(lock);
  }
}
