// A separate Linux diagnostic. Its collector never writes a gated receipt.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from "node:fs";
import { constants, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { allocatorCalls, nonRequestCalls, requestedPerRequest } from "./allocations.mjs";
import { COUNTED } from "./figures.mjs";
import { counted } from "./probe.mjs";
import { selectConnection } from "./requests.mjs";

const names = ["get", "post", "get-browser", "post-absolute", "get-10-own", "json", "static-range", "static-stale-range"];
const supervisor = fileURLToPath(new URL("./byte-window.py", import.meta.url));
const sha = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");

/** @param {string} file */
function readWindow(file) {
  const invalid = { bytes: "invalid window result" };
  try {
    const raw = readFileSync(file, "utf8");
    const result = JSON.parse(raw);
    // JSON.parse rounds numbers and keeps only the last of duplicate keys.
    // Accept only the producer's one JSON.stringify line, including its LF.
    if (raw !== JSON.stringify(result) + "\n") return invalid;
    if (typeof result?.answer !== "string" || !/^[0-9a-f]{64}$/.test(result.answer) ||
        Object.keys(result).length !== 2) return invalid;
    const { bytes } = result;
    if (typeof bytes === "string") return /^[a-z ]{1,80}$/.test(bytes) ? result : invalid;
    if (!Number.isSafeInteger(bytes?.requested) || bytes.requested < 0 ||
        !Number.isSafeInteger(bytes.usable) || bytes.usable < 1 || bytes.usable < bytes.requested ||
        Object.keys(bytes).length !== 2) return invalid;
    return result;
  } catch {
    return invalid;
  }
}

/** @param {string[]} args @param {string} scratch @param {AbortSignal} interrupt */
async function measure(args, scratch, interrupt) {
  const stop = AbortSignal.any([AbortSignal.timeout(15_000), interrupt]);
  const result = join(scratch, "result");
  const fd = openSync(result, "wx");
  let child;
  try {
    const driver = ["python3", "-I", supervisor, "--exec", "leader", process.execPath, fileURLToPath(import.meta.url), "--window", ...args];
    child = spawn("python3", ["-I", supervisor, ...driver], {
      detached: true, stdio: ["pipe", fd, "ignore"],
    });
  } finally {
    closeSync(fd);
  }
  let failed = false;
  child.once("error", () => { failed = true; });
  // A result file leaves no inherited output pipe that could hold settlement open.
  const ended = new Promise(resolve => child.once("close", resolve));
  let escalation;
  const cancel = () => {
    if (escalation || !child.pid || child.exitCode !== null || child.signalCode !== null) return;
    child.stdin.destroy();
    // Prefer a clean reap. Forced death propagates down the window via
    // PR_SET_PDEATHSIG; never address a group by its former leader's PID.
    child.kill("SIGCONT");
    escalation = setTimeout(() => child.kill("SIGKILL"), 250);
  };
  child.stdin.on("error", () => { failed = true; cancel(); });
  if (stop.aborted) cancel();
  else stop.addEventListener("abort", cancel, { once: true });
  try {
    const status = await ended;
    if (stop.aborted || failed || status !== 0) return { bytes: "window failed or timed out" };
    return readWindow(result);
  } finally {
    clearTimeout(escalation);
    stop.removeEventListener("abort", cancel);
  }
}

const [mode, ...args] = process.argv.slice(2);
if (mode === "--window") {
  const [binary, name, cpu, port, scratch, connection] = args;
  assert.ok(names.includes(name));
  selectConnection(connection === "native");
  const window = await counted(binary, name, { cpu, port: Number(port), depth: 1, scratch, allocations: true, requestedBytes: true });
  const serving = allocatorCalls(window.profile);
  const all = name.startsWith("static-");
  const calls = { ...serving.calls };
  let other = 0;
  for (const profile of window.otherProfiles) {
    const found = allocatorCalls(profile);
    other += found.allocations;
    for (const [call, n] of Object.entries(found.calls)) calls[call] = (calls[call] ?? 0) + n;
  }
  if (all) assert.equal(nonRequestCalls(serving.calls, calls, COUNTED), null);
  const allocations = serving.allocations + other;
  assert.ok(allocations >= COUNTED && window.answer);
  const bytes = requestedPerRequest({ requests: COUNTED, allocations, serving, others: { allocations: other }, requestedBytes: window.cuts }, all);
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
  console.log("### Requested and jemalloc usable (size-class) bytes per request (report only)\n");
  console.log(single ? "| Case | Requested | Usable |\n| --- | ---: | ---: |" :
    "| Case | Base requested | Head requested | Difference | Base usable | Head usable | Difference |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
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
      const cells = ["requested", "usable"].flatMap(key => {
        const values = rows.map(r => typeof r.bytes === "string" ? `unavailable: ${r.bytes}` : r.bytes[key]);
        if (single) return values;
        if (!values.every(Number.isSafeInteger)) return [...values, "no comparable figures"];
        if (rows[0].answer !== rows[1].answer) return [...values, "answers differ"];
        const delta = values[1] - values[0];
        return [...values, (delta > 0 ? "+" : "") + delta];
      });
      console.log(`| \`${name}\` | ${cells.join(" | ")} |`);
    }
  } finally {
    for (const signal of signals) process.off(signal, abort);
  }
}
