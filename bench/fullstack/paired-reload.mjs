// Standalone warm development diagnostic, not an official workload or ranking.
import { arch, platform } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { expectedShelf, fixturePath, heading, pair, pairedToolVersions, pairOrder, sourceEdit, verifyShelf, withPairedCheckout, withPairedSaves } from "./paired-reload-input.mjs";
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
const receipt = await withProbeLock(join(root, ".paired-reload"), (owned) => withPairedCheckout(root, git, async (inputs) => {
  const { commit, tracked, fixture, fixtureSha256, tools } = inputs;
  const versions = pairedToolVersions(root, tracked, process.version);
  const shelf = expectedShelf(fixture);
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
      for (const site of sites) await verifyShelf(site.page, shelf, site.input.app, timeoutMs);
      return rows;
    });
  });
  const afterVersions = pairedToolVersions(root, tracked, process.version);
  if (JSON.stringify(versions) !== JSON.stringify(afterVersions)) {
    throw new Error("The paired reload toolchain changed during sampling");
  }
  return {
    commit, phase: "warm-dev", endpoint: "/", locale, browser: browser.version(), node: process.version,
    host: { platform: platform(), arch: arch() },
    fixture: { declaredPath: fixturePath, checkoutSha256: fixtureSha256, observedShelf: shelf },
    toolInputSha256: tools,
    probeToolVersions: versions,
    inputs: pair.map(({ app, path }) => ({ app, path })), timeoutMs, warmupEditsPerApp: 1,
    browserNetwork: "HTTP requests restricted to app origin; service workers and HTTP cache disabled; native dev streams enabled",
    observation: "host save start to Playwright-visible heading in the original tab",
    samples,
  };
}));
console.log(JSON.stringify(receipt, null, 2));
