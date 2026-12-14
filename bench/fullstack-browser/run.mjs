import { execFile, execFileSync, spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs, promisify } from "node:util";
import { chromium } from "@playwright/test";
import { records as fixtureRecords, writeFixture } from "../marketplace/fixtures.mjs";
import { nativeBuildArchiveArgs } from "../mixed-production/build-context.mjs";
import { definition, selectedApps } from "../workloads/registry.mjs";
import { runJourney } from "./journey.mjs";

const repo = resolve(import.meta.dirname, "../..");
const apps = selectedApps("fullstack-browser");
const profiles = definition("fullstack-browser").cases;
const upstream = "node:26.15.0-trixie-slim@sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818";

export function options(args) {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: {
    build: { type: "boolean" }, out: { type: "string" }, apps: { type: "string" }, cases: { type: "string" },
  } });
  if (positionals.length !== 1 || !/^w[1-9]\d*$/.test(positionals[0]) || !values.build || !values.out)
    throw Error("Use wN --build --out new-directory [--apps a,b] [--cases key,key]");
  function select(list, all) {
    const chosen = list?.split(",") ?? all;
    if (new Set(chosen).size !== chosen.length || chosen.some(key => !all.includes(key)))
      throw Error("Unknown or duplicate app or case");
    return chosen;
  }
  return { out: resolve(values.out), apps: select(values.apps, apps), cases: select(values.cases, profiles.map(p => p.key)) };
}

const execute = promisify(execFile);
async function docker(...args) {
  try {
    const { stdout } = await execute("docker", args, { timeout: 30000, windowsHide: true });
    return stdout.trim();
  } catch (error) {
    throw Error(`Docker ${args[0]} ${error.killed ? "timed out" : "failed"}`);
  }
}

function build(app, commit, tag, labels) {
  const file = app === "corten" ? "bench/marketplace/corten/Dockerfile"
    : app === "sveltekit" ? "Dockerfile.marketplace" : "Dockerfile";
  const input = execFileSync("git", nativeBuildArchiveArgs(commit, app), { cwd: repo, maxBuffer: 256 * 1024 ** 2 });
  const result = spawnSync("docker", ["build", ...labels, "-t", tag, "-f", file, "-"],
    { input, stdio: ["pipe", "inherit", "inherit"], timeout: 3600000, windowsHide: true });
  if (result.status !== 0) throw Error("Docker build failed");
}

async function ready(id, path) {
  const port = await docker("inspect", "-f", '{{(index (index .NetworkSettings.Ports "8080/tcp") 0).HostPort}}', id);
  const base = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + 60000;
  do {
    try {
      const response = await fetch(base + path, { signal: AbortSignal.timeout(1000), redirect: "manual" });
      await response.arrayBuffer();
      if (response.status === 200) return base;
    } catch { /* The server may not be listening yet. */ }
    await delay(100);
  } while (Date.now() < deadline);
  throw Error("Server did not become ready in 60 seconds");
}

export function result(key, reason) {
  return reason ? { case: key, outcome: "failed", qualificationPassed: false, reason }
    : { case: key, outcome: "captured", qualificationPassed: true };
}

export function matrix(selected, cases) {
  return Object.fromEntries(apps.map(app => [app, profiles.map(({ key }) =>
    selected.includes(app) && cases.includes(key) ? { case: key, outcome: "not-run", qualificationPassed: false }
      : { case: key, outcome: "unsupported", qualificationPassed: false, reason: "Not selected" })]));
}

export function passed(cells) {
  return apps.every(app => profiles.every((profile, i) => {
    const cell = cells[app]?.[i];
    return cell?.case === profile.key && cell.outcome === "captured" && cell.qualificationPassed;
  }));
}

export async function run(args, task) {
  const { out: folder, apps: selected, cases } = options(args);
  mkdirSync(dirname(folder), { recursive: true });
  mkdirSync(folder);
  const records = fixtureRecords();
  writeFixture(join(folder, "marketplace.json"), JSON.stringify(records));
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
  const name = "browser-" + randomUUID();
  const runLabel = `run.corten.browser=${name}`;
  const labels = ["--label", runLabel, "--label", "agent.owner=codex", "--label", "agent.task=" + (task ?? name)];
  const cells = matrix(selected, cases);
  const summary = { commit, complete: false, qualificationPassed: false, browser: { version: null }, cells };
  function save() {
    const file = join(folder, "summary.json");
    writeFileSync(file + ".tmp", JSON.stringify(summary, null, 2) + "\n");
    renameSync(file + ".tmp", file);
  }
  let network, browser, interrupted = false;
  const interrupt = () => { interrupted = true; };
  const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
  const containers = new Set();
  async function remove(id) {
    await docker("rm", "-f", "-v", id);
    containers.delete(id);
  }
  async function create(port, memory, ...args) {
    const id = await docker("create", "--pull=never", ...labels, "--network", network,
      "--cpus", "1", "--memory", memory, "-p", port, "-v", `${folder}:/fixtures:ro`, ...args);
    if (!/^[a-f0-9]{64}$/.test(id)) throw Error("Missing Docker container ID");
    containers.add(id);
    try {
      await docker("start", id);
      return id;
    } catch (error) {
      await remove(id);
      throw error;
    }
  }
  // A create may have succeeded even when Docker never returned its ID.
  async function sweep(list, remove) {
    const ids = await docker(...list, "--no-trunc", "--filter", "label=" + runLabel);
    if (ids) await docker(...remove, ...ids.split(/\s+/));
  }
  save();
  for (const signal of signals) process.on(signal, interrupt);
  try {
    network = await docker("network", "create", ...labels, name);
    const source = await create("127.0.0.1::8080", "256m", "--name", name, "-v", `${import.meta.dirname}:/runner:ro`,
      upstream, "node", "/runner/upstream.mjs", "/fixtures/marketplace.json");
    await ready(source, "/marketplace/records/item_1");
    browser = await chromium.launch({ executablePath: chromium.executablePath(), headless: true,
      handleSIGINT: false, handleSIGTERM: false, handleSIGHUP: false,
      args: ["--enable-automation", "--disable-back-forward-cache"] });
    browser.on("disconnected", interrupt);
    summary.browser.version = browser.version();
    for (const app of selected) {
      if (interrupted) break;
      const tag = name + "-" + app;
      console.log("Building", app);
      try {
        build(app, commit, tag, labels);
      } catch {
        console.error(app, "image build failed");
        for (const [i, profile] of profiles.entries()) if (cases.includes(profile.key))
          cells[app][i].reason = "Image build failed";
        save();
        continue;
      }
      for (const [i, profile] of profiles.entries()) {
        if (interrupted) break;
        if (!cases.includes(profile.key)) continue;
        let id, started = false;
        try {
          // SvelteKit's CSRF origin is fixed in its production build.
          const port = app === "sveltekit" ? "127.0.0.1:8080:8080" : "127.0.0.1::8080";
          const host = `${tag}-${i}`;
          id = await create(port, "1g", "--name", host, "-e", `MARKETPLACE_SOURCE=${profile.source}`,
            "-e", "MARKETPLACE_FIXTURE_PATH=/fixtures/marketplace.json", "-e", `API_BASE=http://${name}:8080`,
            "-e", "PORT=8080", "-e", `HOSTS=${host},localhost,127.0.0.1`, tag);
          const base = await ready(id, `/marketplace/${profile.locale}/item_1`);
          await runJourney(browser, base, profile, records, () => { started = true; });
          cells[app][i] = result(profile.key);
        } catch (error) {
          const reason = error.message.split("\n")[0].slice(0, 200) || "Journey failed";
          if (started) cells[app][i] = result(profile.key, reason);
          else cells[app][i].reason = reason;
        } finally {
          save();
          if (id) await remove(id);
        }
        const row = cells[app][i];
        console.log(app, row.case, row.reason ?? row.outcome);
      }
    }
    summary.complete = !interrupted && Object.values(cells).flat().every(row => ["captured", "failed"].includes(row.outcome));
  } catch (error) {
    summary.error = error.message;
  } finally {
    browser?.off("disconnected", interrupt);
    for (const close of [
      () => browser?.close(),
      ...Array.from(containers, id => () => remove(id)),
      () => sweep(["ps", "-aq"], ["rm", "-f", "-v"]),
      () => network && docker("network", "rm", network),
      () => sweep(["network", "ls", "-q"], ["network", "rm"]),
      () => sweep(["image", "ls", "-q"], ["image", "rm"]),
    ]) {
      try { await close(); } catch (error) { summary.error ??= error.message; }
    }
    for (const signal of signals) process.off(signal, interrupt);
    if (interrupted) summary.complete = false;
    summary.qualificationPassed = summary.complete && !summary.error && passed(cells);
    save();
  }
  return summary;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const summary = await run(process.argv.slice(2));
    if (summary.error) console.error(summary.error);
    if (!summary.complete) console.error("Incomplete Browser matrix");
    if (!summary.qualificationPassed) process.exitCode = 1;
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
