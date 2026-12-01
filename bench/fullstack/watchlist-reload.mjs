// A standalone Watchlist dev-loop diagnostic, not part of any timed workload or ranking.
import { execFileSync } from "node:child_process";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { observeSave, replaceProbeSource, saveAndWaitForReady, withProbeLock } from "./reload-probe.mjs";

const [portArg, runsArg = "3", ...extra] = process.argv.slice(2);
if (!/^\d{1,5}$/.test(portArg ?? "") || Number(portArg) < 1 || Number(portArg) > 65535 ||
    !/^(?:[1-9]|1\d|20)$/.test(runsArg) || extra.length) {
  throw new Error("Usage: node bench/fullstack/watchlist-reload.mjs <local dev port> [runs, 1–20]");
}

const root = fileURLToPath(new URL("../../", import.meta.url));
const git = (...argv) => execFileSync("git", argv, { cwd: root, encoding: "utf8", timeout: 5000 }).trim();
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
  git("diff", "--quiet", commit, "--", relative);
  if (!lstatSync(file).isFile()) throw new Error("The Watchlist source must be a regular file");
  const original = readFileSync(file);
  const heading = "Watchlist";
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
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    let generation = 0;
    const subscriptions = new WeakMap();
    page.on("framenavigated", (frame) => { if (frame === page.mainFrame()) generation += 1; });
    page.on("request", (request) => {
      if (request.url() === `${url}corten/dev` && request.frame() === page.mainFrame()) {
        subscriptions.set(request, generation);
      }
    });
    // The old document also reconnects after the rebuild. That response triggers the reload;
    // it cannot prove that the newly loaded document is ready to see the following edit.
    const live = (/** @type {number} */ previous) => page.waitForResponse((res) =>
      (subscriptions.get(res.request()) ?? 0) > previous && res.status() === 200 &&
      res.headers()["content-type"]?.startsWith("text/event-stream") === true, { timeout: timeoutMs });
    const [, initial] = await Promise.all([live(generation), page.goto(url, { timeout: timeoutMs })]);
    if (initial?.status() !== 200 || page.url() !== url) throw new Error("The original Watchlist page did not load");
    let before = heading;
    for (let run = 1; run <= Number(runsArg); run += 1) {
      const after = `${heading} reload sample ${run}`;
      const bytes = Buffer.from(parts.join(`<h1>"${after}"</h1>`), "utf8");
      // Wait for the replacement document to subscribe before starting the next edit; this
      // readiness check is outside the observed time of both edits.
      const elapsedMs = await saveAndWaitForReady(
        live(generation),
        (write) => observeSave(page, { before, after, save: write, timeoutMs }),
        () => save(bytes),
      );
      result.push(elapsedMs);
      before = after;
    }
  } finally {
    try {
      if (!readFileSync(file).equals(original)) save(original);
    } finally {
      await browser.close();
    }
  }
  return {
    commit, app: "watchlist", browser: browser.version(), phase: "warm-dev",
    endpoint: "/", observation: "host save start to Playwright-visible heading", timeoutMs, samplesMs: result,
  };
});
console.log(JSON.stringify(receipt, null, 2));
