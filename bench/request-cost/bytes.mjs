// A separate Linux diagnostic. Its collector never writes a gated receipt.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { allocatorCalls, requestedPerRequest } from "./allocations.mjs";
import { COUNTED } from "./figures.mjs";
import { counted } from "./probe.mjs";
import { selectConnection } from "./requests.mjs";

const names = ["get", "post"];
const sha = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");
const [mode, ...args] = process.argv.slice(2);
if (mode === "--window") {
  const [binary, name, cpu, port, scratch, connection] = args;
  assert.ok(names.includes(name));
  selectConnection(connection === "native");
  const window = await counted(binary, name, { cpu, port: Number(port), depth: 1, scratch, requestedBytes: true });
  const { allocations } = allocatorCalls(window.profile);
  assert.ok(allocations >= COUNTED && window.answer);
  const bytes = requestedPerRequest({ requests: COUNTED, allocations, requestedBytes: window.cuts }, false);
  console.log(JSON.stringify({ bytes, answer: sha(window.answer) }));
} else {
  const [base, head, cpu, port = "8080"] = [mode, ...args];
  assert.ok(base && head && /^\d+$/.test(cpu), "usage: node bytes.mjs BASE_PROBE HEAD_PROBE CPU [PORT]");
  const capabilities = [base, head].map(binary => readFileSync(`${binary}.own-http1`, "utf8"));
  assert.ok(capabilities.every(c => ["with\n", "without\n", "native\n"].includes(c)));
  const native = capabilities.includes("native\n");
  assert.ok(!native || !capabilities.includes("without\n"), "no shared connection mode");
  const single = sha(readFileSync(base)) === sha(readFileSync(head));
  assert.ok(!single || capabilities[0] === capabilities[1], "identical probes with different capabilities");
  console.log("### Requested allocator bytes per request (separate diagnostic)\n");
  console.log(single ? "| Case | Observed bytes |\n| --- | ---: |" :
    "| Case | Base bytes | Head bytes | Difference |\n| --- | ---: | ---: | ---: |");
  for (const name of names) {
    const rows = (single ? [head] : [base, head]).map(binary => {
      const scratch = mkdtempSync(join(tmpdir(), "request-cost-bytes-"));
      try {
        // GNU timeout signals its whole group. Kill it at once: the worker could exit on TERM
        // before a later kill reaches Valgrind or the dump helper.
        const run = spawnSync("timeout", ["--signal=KILL", "15", process.execPath, fileURLToPath(import.meta.url),
          "--window", binary, name, cpu, port, scratch, native ? "native" : "historical"], { encoding: "utf8" });
        if (run.status !== 0) return { bytes: "window failed or timed out" };
        return JSON.parse(run.stdout);
      } finally {
        rmSync(scratch, { recursive: true, force: true });
      }
    });
    const cells = rows.map(r => typeof r.bytes === "number" ? String(r.bytes) : `refused: ${r.bytes}`);
    if (!single) {
      const [b, h] = rows;
      const delta = h.bytes - b.bytes;
      cells.push(!rows.every(r => typeof r.bytes === "number") ? "no comparable figures" :
        b.answer !== h.answer ? "answers differ" : (delta > 0 ? "+" : "") + delta);
    }
    console.log(`| \`${name}\` | ${cells.join(" | ")} |`);
  }
}
