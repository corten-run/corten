// Run from the parent's verified stdin bytes, with a fresh Node loader.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

async function main() {
  const [app, imageId, containerId, manifest] = process.argv.slice(2);
  const sources = JSON.parse(manifest);
  const paths = ["bench/live/runtime-observations.mjs", "bench/catalog/runtime-version.mjs", "bench/catalog/apparatus.mjs"];
  const urls = paths.map((path) => pathToFileURL(resolve(path)).href);
  const pending = new Map(urls.map((url, i) => [url, sources[paths[i]]]));
  registerHooks({
    load(url, context, next) {
      if (url.startsWith("node:")) return next(url, context);
      assert.ok(pending.has(url), "Unexpected Live runtime module");
      const source = readFileSync(new URL(url));
      assert.ok(createHash("sha256").update(source).digest("hex") === pending.get(url), "Live runtime module source changed");
      pending.delete(url);
      return { format: "module", source, shortCircuit: true };
    },
  });
  const { observeLiveRuntime } = await import(urls[0]);
  assert.equal(pending.size, 0, "Missing Live runtime module");
  const docker = (args, options) => spawnSync("docker", args, { ...options, encoding: "utf8" });
  const row = await observeLiveRuntime(app, { imageId, containerId }, {
    inspect(id) {
      const response = docker(["inspect", id], { timeout: 5000, maxBuffer: 256 * 1024, killSignal: "SIGKILL" });
      if (response.error || response.status !== 0 || response.signal !== null) return;
      const rows = JSON.parse(response.stdout);
      const info = rows[0], labels = info?.Config?.Labels;
      if (rows.length === 1 && labels?.["agent.owner"] === "codex" && labels?.["agent.task"] === "bench-parity-live") return info;
    },
    exec: docker,
  });
  process.stdout.write(JSON.stringify(row));
}

try { await main(); }
catch { process.exitCode = 1; }
