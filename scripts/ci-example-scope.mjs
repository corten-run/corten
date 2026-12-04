import { execFileSync } from "node:child_process";
import { eventPaths } from "./benchmark-scope.mjs";

// Placement analysis and its test/guide are not inputs to the examples or their smoke drivers.
// Keep this exact: an unfamiliar neighbor can be a shared build or runtime input.
const placementAnalysis = new Set([
  "bench/placement/model.mjs",
  "bench/placement/pilot.mjs",
  "bench/placement/stats.test.mjs",
  "bench/placement/README.md",
]);
const changeNote = /^changelog\.d\/(?:pr-[1-9]\d*|branch-[a-z0-9]+(?:-[a-z0-9]+)*)-[1-9]\d*\.md$/;

/** @param {NodeJS.ProcessEnv} env @param {string} [cwd] */
export async function runExampleSmoke(env, cwd) {
  const { GITHUB_EVENT_NAME, GITHUB_SHA, EXAMPLE_PR_BASE, EXAMPLE_PR_HEAD } = env;
  if (GITHUB_EVENT_NAME !== "pull_request") return true;
  try {
    const [merge, base, head, extra] = execFileSync("git", ["rev-list", "--parents", "-n", "1", "HEAD"], {
      cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
    }).trim().split(" ");
    if (!base || !head || extra || merge !== GITHUB_SHA || base !== EXAMPLE_PR_BASE || head !== EXAMPLE_PR_HEAD) return true;
    const paths = await eventPaths(env, cwd, env);
    return !paths?.some(path => placementAnalysis.has(path)) ||
      !paths.every(path => placementAnalysis.has(path) || changeNote.test(path));
  } catch {
    return true;
  }
}

if (import.meta.main) console.log(await runExampleSmoke(process.env) ? "run" : "skip");
