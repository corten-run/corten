// Standalone warm development diagnostic, not an official workload or ranking.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { arch, platform } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { expectedShelf, fixturePath, heading, pair, pairOrder, sourceEdit, verifyShelf, withPairedSaves } from "./paired-reload-input.mjs";
import { bounded, linkedProbeGit, observeSave, probeHeadings, probeSourcePath, watchDevStream, withProbeBrowser, withProbeLock } from "./reload-probe.mjs";

const [cortenPort, nextPort, runsArg = "4", ...extra] = process.argv.slice(2);
const isPort = (/** @type {string | undefined} */ arg) => /^\d{1,5}$/.test(arg ?? "") && Number(arg) > 0 && Number(arg) <= 65535;
if (!isPort(cortenPort) || !isPort(nextPort) || Number(cortenPort) === Number(nextPort) ||
    !/^(?:[2-9]|1\d|20)$/.test(runsArg) || Number(runsArg) % 2 !== 0 || extra.length) {
  throw new Error("Usage: node bench/fullstack/paired-reload.mjs <Corten loopback port> <Next.js loopback port> [even runs per app, 2–20]");
}

const root = fileURLToPath(new URL("../../", import.meta.url));
const git = linkedProbeGit(root);
const timeoutMs = 60_000;
const locale = "en-US";
const sampleHeading = probeHeadings(heading);
const nextConfig = "bench/fullstack/apps/nextjs/tsconfig.json";
const nextLock = "bench/fullstack/apps/nextjs/package-lock.json";
const sha256 = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");
const receipt = await withProbeLock(join(root, ".paired-reload"), async (owned) => {
  const commit = git(["rev-parse", "HEAD"]);
  const tracked = (/** @type {string} */ path) => {
    const file = probeSourcePath(root, path);
    const bytes = readFileSync(file);
    if (git(["hash-object", `--path=${path}`, "--stdin"], bytes) !== git(["rev-parse", `${commit}:${path}`])) {
      throw new Error(`The captured probe input ${path} differs from the committed source`);
    }
    return { file, bytes };
  };
  const fixture = tracked(fixturePath).bytes;
  const shelf = expectedShelf(fixture);
  // Next dev may rewrite its TypeScript config at startup. Capture its effective bytes,
  // not the committed version, and refuse a rewrite while collecting samples.
  const toolInputs = () => ({
    cargoLock: sha256(tracked("Cargo.lock").bytes),
    nextLock: sha256(tracked(nextLock).bytes),
    nextTypeScriptConfig: sha256(readFileSync(probeSourcePath(root, nextConfig))),
  });
  const tools = toolInputs();
  const source = pair.map((input, index) => {
    const { file, bytes: original } = tracked(input.path);
    const port = Number(index === 0 ? cortenPort : nextPort);
    const path = () => {
      if (probeSourcePath(root, input.path) !== file) throw new Error("The linked checkout moved; leaving the source alone");
      return file;
    };
    return {
      input, url: `http://127.0.0.1:${port}/`,
      ...sourceEdit(input, original, path, owned),
    };
  });

  const browser = await chromium.launch({ timeout: timeoutMs });
  const samples = await withProbeBrowser(browser, timeoutMs, async (open) => {
    const sites = [];
    for (const app of source) {
      const page = await open({ locale, serviceWorkers: "block" });
      // Keep fixture assets from either browser page from introducing external network work.
      await bounded(() => page.route("**/*", (route) => new URL(route.request().url()).origin === app.url.slice(0, -1)
        ? route.continue() : route.abort()), timeoutMs, "Installing the local network rule timed out");
      const stream = app.input.app === "corten" ? await watchDevStream(page, `${app.url}corten/dev`, timeoutMs) : undefined;
      const initial = await page.goto(app.url, { timeout: timeoutMs });
      if (initial?.status() !== 200 || page.url() !== app.url) throw new Error(`${app.input.app} did not load its home page`);
      await verifyShelf(page, shelf, app.input.app, timeoutMs);
      await stream?.readyInitial(heading, sampleHeading(0));
      sites.push({ ...app, page, stream, before: heading });
    }
    const measure = async (/** @type {typeof sites[number]} */ site, /** @type {number} */ run) => {
      const after = sampleHeading(run);
      const ms = await observeSave(site.page, {
        before: site.before, after, timeoutMs, stream: site.stream, save: () => site.save(after),
      });
      site.before = after;
      return ms;
    };
    const rows = [];
    return withPairedSaves(source[0], source[1], async () => {
      for (const site of sites) await measure(site, 0);
      for (const site of sites) await verifyShelf(site.page, shelf, site.input.app, timeoutMs);
      for (let run = 1; run <= Number(runsArg); run += 1) {
        for (const input of pairOrder(run)) {
          const site = sites.find((site) => site.input === input);
          if (!site) throw new Error("Missing dev site for this sample");
          rows.push({ run, app: input.app, ms: await measure(site, run) });
        }
      }
      // Detect an outside edit after the last timed sample; do not report shifted inputs.
      if (git(["rev-parse", "HEAD"]) !== commit || !tracked(fixturePath).bytes.equals(fixture) ||
          JSON.stringify(toolInputs()) !== JSON.stringify(tools)) {
        throw new Error("The checkout, fixture, or build inputs changed during the probe");
      }
      for (const site of sites) await verifyShelf(site.page, shelf, site.input.app, timeoutMs);
      return rows;
    });
  });
  return {
    commit, phase: "warm-dev", endpoint: "/", locale, browser: browser.version(), node: process.version,
    host: { platform: platform(), arch: arch() },
    fixture: { declaredPath: fixturePath, checkoutSha256: sha256(fixture), observedShelf: shelf },
    toolInputSha256: tools,
    inputs: pair.map(({ app, path }) => ({ app, path })), timeoutMs, warmupEditsPerApp: 1,
    browserNetwork: "HTTP requests restricted to app origin; service workers and HTTP cache disabled; native dev streams enabled",
    observation: "host save start to Playwright-visible heading in the original tab",
    samples,
  };
});
console.log(JSON.stringify(receipt, null, 2));
