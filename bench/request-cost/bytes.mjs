// A separate Linux diagnostic. Its collector never writes a gated receipt.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from "node:fs";
import { constants, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { allocatorCalls, requestedPerRequest } from "./allocations.mjs";
import { COUNTED } from "./figures.mjs";
import { counted } from "./probe.mjs";
import { selectConnection } from "./requests.mjs";

const names = ["get", "post"];
const sha = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");

/** @param {string[]} args @param {string} scratch @param {AbortSignal} interrupt */
async function measure(args, scratch, interrupt) {
  const stop = AbortSignal.any([AbortSignal.timeout(15_000), interrupt]);
  const result = join(scratch, "result");
  const fd = openSync(result, "wx");
  let child;
  try {
    child = spawn(process.execPath, [fileURLToPath(import.meta.url), "--window", ...args], {
      detached: true, stdio: ["ignore", fd, "ignore"],
    });
  } finally {
    closeSync(fd);
  }
  let failed = false;
  child.once("error", () => { failed = true; });
  // A result file leaves no inherited output pipe that could hold settlement open.
  const ended = new Promise(resolve => child.once("close", resolve));
  const killGroup = () => {
    const { pid, exitCode, signalCode } = child;
    // Only signal the group created by detached spawn, while its leader is still ours.
    if (pid === undefined || pid <= 1 || pid === process.pid || exitCode !== null || signalCode !== null) return;
    try {
      process.kill(-pid, "SIGKILL");
    } catch (error) {
      if ((/** @type {NodeJS.ErrnoException} */ (error)).code !== "ESRCH") throw error;
    }
  };
  if (stop.aborted) killGroup();
  else stop.addEventListener("abort", killGroup, { once: true });
  try {
    const status = await ended;
    if (stop.aborted || failed || status !== 0) return { bytes: "window failed or timed out" };
    return JSON.parse(readFileSync(result, "utf8"));
  } finally {
    stop.removeEventListener("abort", killGroup);
  }
}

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
  assert.equal(process.platform, "linux", "the byte diagnostic needs Linux process groups");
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
  const interrupt = new AbortController();
  const signals = /** @type {const} */ (["SIGHUP", "SIGINT", "SIGTERM"]);
  const abort = (/** @type {typeof signals[number]} */ signal) => {
    if (interrupt.signal.aborted) return;
    interrupt.abort();
    process.exitCode = 128 + constants.signals[signal];
  };
  for (const signal of signals) process.on(signal, abort);
  try {
    cases: for (const name of names) {
      const rows = [];
      for (const binary of single ? [head] : [base, head]) {
        const scratch = mkdtempSync(join(tmpdir(), "request-cost-bytes-"));
        try {
          rows.push(await measure([binary, name, cpu, port, scratch, native ? "native" : "historical"], scratch, interrupt.signal));
        } finally {
          rmSync(scratch, { recursive: true, force: true });
        }
        if (interrupt.signal.aborted) break cases;
      }
      const cells = rows.map(r => typeof r.bytes === "number" ? String(r.bytes) : `refused: ${r.bytes}`);
      if (!single) {
        const [b, h] = rows;
        const delta = h.bytes - b.bytes;
        cells.push(!rows.every(r => typeof r.bytes === "number") ? "no comparable figures" :
          b.answer !== h.answer ? "answers differ" : (delta > 0 ? "+" : "") + delta);
      }
      console.log(`| \`${name}\` | ${cells.join(" | ")} |`);
    }
  } finally {
    for (const signal of signals) process.off(signal, abort);
  }
}
