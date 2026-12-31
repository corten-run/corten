import { execFileSync } from "node:child_process";
import { eventPaths } from "../benchmark-scope.mjs";

// These are framework or example test drivers, not workload or browser apparatus inputs.
const watchlistNoJs = "scripts/smoke/without-js.mjs";
const watchlistNoJsTests = "scripts/smoke/without-js.unit.test.mjs";
const unrelatedWorkloadTests = new Set([
  "crates/corten/src/tests/h1_fuzz.rs",
  "examples/ui-gallery/smoke/dialog.mjs",
  watchlistNoJs,
]);
const changeNote = /^changelog\.d\/(?:pr-[1-9]\d*|branch-[a-z0-9]+(?:-[a-z0-9]+)*)-[1-9]\d*\.md$/;

async function runWorkloadFixtures(env) {
  const { GITHUB_EVENT_NAME, GITHUB_SHA, CORTEN_BENCH_SIZE_BASE } = env;
  if (GITHUB_EVENT_NAME !== "pull_request") return true;
  try {
    const [head, first, second, extra] = execFileSync("git", ["rev-list", "--parents", "-n", "1", "HEAD"], {
      env, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
    }).trim().split(" ");
    if (head !== GITHUB_SHA || first !== CORTEN_BENCH_SIZE_BASE || !second || extra) return true;
    const paths = await eventPaths(env);
    const hasWatchlistDriver = paths.includes(watchlistNoJs);
    return !paths.some(path => unrelatedWorkloadTests.has(path)) ||
      !paths.every(path => unrelatedWorkloadTests.has(path) || changeNote.test(path) ||
        (hasWatchlistDriver && path === watchlistNoJsTests));
  } catch {
    return true;
  }
}

console.log(await runWorkloadFixtures(process.env) ? "run" : "skip");
