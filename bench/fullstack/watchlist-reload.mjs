// A standalone Watchlist dev-loop diagnostic, not part of any timed workload or ranking.
import { execFileSync } from "node:child_process";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { observeSave, probeHeadings, replaceProbeSource, watchDevStream, withProbeLock, withProbePage } from "./reload-probe.mjs";

const [portArg, runsArg = "3", ...extra] = process.argv.slice(2);
if (!/^\d{1,5}$/.test(portArg ?? "") || Number(portArg) < 1 || Number(portArg) > 65535 ||
    !/^(?:[1-9]|1\d|20)$/.test(runsArg) || extra.length) {
  throw new Error("Usage: node bench/fullstack/watchlist-reload.mjs <local dev port> [runs, 1–20]");
}

const root = fileURLToPath(new URL("../../", import.meta.url));
/** @param {string[]} argv @param {Buffer} [input] */
const gitOutput = (argv, input) =>
  execFileSync("git", argv, { cwd: root, encoding: "utf8", timeout: 5000, input }).trim();
const git = (...argv) => gitOutput(argv);
// Require a linked checkout, not the operator's primary checkout.
if (realpathSync(git("rev-parse", "--show-toplevel")) !== realpathSync(root) ||
    git("rev-parse", "--path-format=absolute", "--git-dir") ===
    git("rev-parse", "--path-format=absolute", "--git-common-dir")) {
  throw new Error("Use a dedicated linked worktree for the temporary source edit");
}
const relative = "examples/watchlist/src/home.rs";
const file = join(root, relative);
const lock = join(dirname(file), ".watchlist-reload");

const receipt = await withProbeLock(lock, async () => {
  const commit = git("rev-parse", "HEAD");
  if (!lstatSync(file).isFile()) throw new Error("The Watchlist source must be a regular file");
  const original = readFileSync(file);
  // Check the bytes we will edit, not an earlier read of the worktree. Git applies the path's
  // clean conversions (including checkout line endings) before comparing with the committed blob.
  if (gitOutput(["hash-object", `--path=${relative}`, "--stdin"], original) !== git("rev-parse", `${commit}:${relative}`)) {
    throw new Error("The captured Watchlist source differs from the committed source");
  }
  const heading = "Watchlist";
  const sampleHeading = probeHeadings(heading);
  const line = `<h1>"${heading}"</h1>`;
  const parts = original.toString("utf8").split(line);
  if (parts.length !== 2) throw new Error("The Watchlist source must contain exactly one original heading");
  let current = original;
  const save = (/** @type {Buffer} */ bytes) => {
    replaceProbeSource(lock, file, current, bytes);
    current = bytes;
  };

  const url = `http://127.0.0.1:${Number(portArg)}/`;
  const result = [];
  const timeoutMs = 60_000;
  const browser = await chromium.launch({ timeout: timeoutMs });
  await withProbePage(browser, timeoutMs, async (page) => {
    try {
      const stream = watchDevStream(page, `${url}corten/dev`, timeoutMs);
      const initial = await page.goto(url, { timeout: timeoutMs });
      if (initial?.status() !== 200 || page.url() !== url) throw new Error("The original Watchlist page did not load");
      await stream.readyInitial(heading, sampleHeading(1));
      let before = heading;
      for (let run = 1; run <= Number(runsArg); run += 1) {
        const after = sampleHeading(run);
        const bytes = Buffer.from(parts.join(`<h1>"${after}"</h1>`), "utf8");
        const elapsedMs = await observeSave(page, { before, after, timeoutMs, stream, save: () => save(bytes) });
        result.push(elapsedMs);
        before = after;
      }
    } finally {
      if (!readFileSync(file).equals(original)) save(original);
    }
  });
  return {
    commit, app: "watchlist", browser: browser.version(), phase: "warm-dev",
    endpoint: "/", observation: "host save start to Playwright-visible heading", timeoutMs, samplesMs: result,
  };
});
console.log(JSON.stringify(receipt, null, 2));
