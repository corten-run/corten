import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { commands } from "../json-api/process.mjs";
import { dockerJson, ownedResources, runClock } from "../marketplace/alert-probe-run.mjs";
import { collectMixedRuntimeReceipt, verifyMixedRuntimeReceipt } from "./runtime-observations.mjs";

const owner = "run.corten.mixed-production.runtime-probe";
const root = fileURLToPath(new URL("./results/", import.meta.url));
const repo = fileURLToPath(new URL("../../", import.meta.url));
const file = "runtime-observations.json";
const commandBound = 5_000;
const unbound = () => Object.assign(new Error("Mixed runtime observation image not bound"), { code: "CATALOG_PROBE_UNBOUND" });
const localEndpoint = /^(?:unix:\/\/\/[a-zA-Z0-9_./-]+|npipe:\/\/\/\/\.\/pipe\/[a-zA-Z0-9_.-]+)$/;

class CleanupUnconfirmed extends Error {
  constructor(runId) { super(`Mixed runtime observation cleanup unconfirmed for ${runId}`); }
}

export async function captureLocalRuntime(summary, docker, { clock = () => runClock({
  total: 45, reserve: 20, now: () => performance.now(),
}) } = {}) {
  let cleanupFailure;
  const receipt = await collectMixedRuntimeReceipt(summary, async (_app, { image, argv, timeout, maxStdoutBytes }, commit) => {
    if (cleanupFailure) throw unbound();
    const [entrypoint, ...args] = argv;
    let info;
    try {
      const rows = dockerJson(await docker(["image", "inspect", image], { timeout: commandBound }), "runtime image inspect");
      if (Array.isArray(rows) && rows.length === 1) [info] = rows;
    } catch (error) {
      if (error?.exit?.expired === true || error?.code === "CATALOG_STDOUT_LIMIT") throw error;
      throw unbound();
    }
    if (info?.Id !== image || info.Config?.Labels?.["run.corten.marketplace.commit"] !== commit
        || info.Config.Labels["run.corten.marketplace.dirty"] !== "false") throw unbound();

    const runId = `mixed-version-${randomBytes(12).toString("hex")}`;
    const removed = new Set();
    const resources = ownedResources({
      owner, runId, clock: clock(), timeout: commandBound,
      labels: ["--label", "agent.owner=codex", "--label", `agent.task=${runId}`],
      describe: () => "Docker operation failed",
      docker: async (command, opts) => {
        const output = await docker(command, command[0] === "start" ? { ...opts, maxStdoutBytes } : opts);
        if (command[0] === "rm" && command[3] === output) removed.add(output);
        return output;
      },
    });
    try {
      const id = await resources.container([
        "--pull=never", "--network=none", "--no-healthcheck", "--log-driver=none", "--cap-drop=ALL",
        ...(entrypoint === "frankenphp" ? ["--cap-add=NET_BIND_SERVICE"] : []), "--security-opt=no-new-privileges",
        ...["HTTP", "HTTPS", "NO", "FTP", "ALL"].flatMap(key => ["--env", `${key}_PROXY=`, "--env", `${key.toLowerCase()}_proxy=`]),
        "--cpus=1", "--memory=256m", "--pids-limit=256", "--entrypoint", entrypoint, image, ...args,
      ], runId);
      if ((await resources.inspect(id)).Image !== image) throw unbound();
      const output = await resources.attach(id, timeout);
      const after = await resources.inspect(id);
      if (after.Image !== image || after.State?.Status !== "exited" || after.State.ExitCode !== 0) throw unbound();
      if (Buffer.byteLength(output) > maxStdoutBytes) throw { code: "CATALOG_STDOUT_LIMIT" };
      return output;
    } finally {
      try {
        const record = await resources.teardown();
        // Empty listings cannot prove deletion: the same local socket can
        // now reach a replacement daemon. This probe never uses --rm.
        if (!record.complete || record.remaining?.containers !== 0 || record.remaining.networks !== 0
            || [...record.created, ...record.recovered].some(({ id }) => !removed.has(id))
            || record.unacknowledged.length && removed.size === 0) throw unbound();
      } catch {
        cleanupFailure = new CleanupUnconfirmed(runId);
        throw unbound();
      }
    }
  });
  if (cleanupFailure) throw cleanupFailure;
  return receipt;
}

export async function runtimeObservationCli(args, { folderRoot = root, io } = {}) {
  const [round, mode] = args;
  assert.ok(typeof round === "string" && /^w[1-9]\d*$/.exec(round)?.[0] === round
    && (args.length === 1 || args.length === 2 && mode === "--verify"), "use a local wN round, optionally with --verify");
  const folder = join(folderRoot, round);
  const summaryPath = join(folder, "summary.json");
  const source = readFileSync(summaryPath, "utf8"), summary = JSON.parse(source);
  assert.ok(summary?.round === round, "Mixed runtime observation round differs from the local path");
  const path = join(folder, file);
  if (mode === "--verify") {
    verifyMixedRuntimeReceipt(JSON.parse(readFileSync(path, "utf8")), summary);
    return;
  }

  assert.ok(!existsSync(path), "Mixed runtime observation already exists");
  const local = io ?? commands(repo);
  try {
    // Reading the context is local metadata, not a daemon request. Do not
    // re-resolve it between create and cleanup, or use a remote transport.
    const endpoint = await local.command("docker", ["context", "inspect", "--format", "{{.Endpoints.docker.Host}}"],
      { timeout: commandBound, maxStdoutBytes: 4096, maxStderrBytes: 4096 });
    assert.ok(typeof endpoint === "string" && localEndpoint.exec(endpoint)?.[0] === endpoint,
      "Mixed runtime observation requires a local Docker endpoint");
    const receipt = await captureLocalRuntime(summary, async (argv, opts) => {
      try {
        return await local.command("docker", ["--host", endpoint, ...argv], { maxStdoutBytes: 65_536, maxStderrBytes: 4096, ...opts });
      } catch (error) {
        if (error?.ioErrors?.[0] === "stdout byte cap exceeded; capture incomplete") throw { code: "CATALOG_STDOUT_LIMIT" };
        throw error;
      }
    });
    assert.ok(!local.interrupted, "Mixed runtime observation interrupted");
    assert.ok(readFileSync(summaryPath, "utf8") === source, "Mixed runtime observation summary changed during capture");
    writeFileSync(path, JSON.stringify(receipt, null, 2) + "\n", { flag: "wx" });
  } finally {
    if (!io) local.dispose();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { await runtimeObservationCli(process.argv.slice(2)); }
  catch (error) {
    console.error(error instanceof CleanupUnconfirmed ? error.message
      : "Mixed runtime observation failed: check the local round, image binding, output path and Docker cleanup.");
    process.exitCode = 1;
  }
}
