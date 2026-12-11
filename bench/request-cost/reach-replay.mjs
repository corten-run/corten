// Recollects instruction-only diagnostics. Never writes the verified verdict inputs.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { readings } from "./compare.mjs";
import { pairFor, readEvidence } from "./reach-report.mjs";
const [builds, joined, out, keptCpu, turnoverCpu] = process.argv.slice(2);
if (!builds || !joined || !out || !/^\d+$/.test(keptCpu ?? "") || !/^\d+$/.test(turnoverCpu ?? "")) throw new Error("usage: reach-replay.mjs BUILDS JOINED OUT KEPT_CPU TURNOVER_CPU");
const pair = pairFor(builds, joined, path => ({ ...probeChecksum(path) }));
mkdirSync(out);
if (pair.unavailable) {
  console.log(pair.unavailable);
} else {
  for (const side of ["base", "head"]) mkdirSync(join(out, side));
  const { commits, native } = pair;
  const timing = await Promise.all([["kept", keptCpu, 8080], ["turnover", turnoverCpu, 8081]].map(async ([part, cpu, port]) => {
    const groups = readings({ native, part }).filter(row => row.expect.kind === "instructions");
    const started = performance.now();
    let refused = false;
    const sample = part === "kept" ? "get" : "close-own";
    const controls = {};
    for (const [i, side] of ["base", "head"].entries()) {
      const binary = join(builds, "bin", commits[i]);
      const env = { ...process.env, REQUEST_COST_SOURCE_COMMIT: commits[i], REQUEST_COST_NATIVE: native ? "1" : "0" };
      const sampleBefore = i === 0;
      const plain = async () => {
        const began = performance.now();
        let counts = null;
        const status = await collect([binary, "--json", "--cpu", cpu, "--port", port, "--cases", sample], env, row => { counts = row.windows?.map(window => window.instructions) ?? null; });
        controls[side] = { seconds: (performance.now() - began) / 1000, instructions: counts, status };
      };
      if (sampleBefore) await plain();
      for (const depth of [1, 16]) {
        const subset = groups.filter(row => row.expect.depth === depth && readEvidence(joined, `${side}/${row.file}`));
        if (!subset.length) continue;
        const slots = new Map(subset.map(row => [row.expect.case, row.file]));
        const status = await collect([binary, "--json", "--reach", "--cpu", cpu, "--port", port, "--depth", depth, "--cases", [...slots.keys()].join(",")], env, row => {
          const file = slots.get(row.case);
          if (file) writeFileSync(join(out, side, file), JSON.stringify(row) + "\n", { flag: "wx" });
        });
        refused ||= status !== 0;
      }
      if (!sampleBefore) await plain();
    }
    const comparison = Object.fromEntries(Object.entries(controls).map(([side, control]) => {
      const replay = readEvidence(out, `${side}/count-${sample}.json`);
      const row = replay ? JSON.parse(replay) : null;
      const instructions = row?.windows?.map(window => window.instructions) ?? null;
      return [side, { ...control, replaySeconds: row?.reachSeconds ?? null, replayInstructions: instructions, exactlyEqual: Boolean(instructions && control.instructions && JSON.stringify(instructions) === JSON.stringify(control.instructions)) }];
    }));
    const result = { part, seconds: (performance.now() - started) / 1000, refused, sample, comparison };
    console.log(`Reach replay timing: ${JSON.stringify(result)}`);
    return result;
  }));
  writeFileSync(join(out, "timing.json"), JSON.stringify(timing) + "\n");
}

async function collect(args, env, row) {
  const child = spawn(process.execPath, [countPath(), ...args], { env, stdio: ["ignore", "pipe", "inherit"] });
  const exit = new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (status, signal) => resolve(status ?? signal));
  });
  for await (const line of createInterface({ input: child.stdout, crlfDelay: Infinity })) row(JSON.parse(line));
  return await exit;
}

function countPath() { return fileURLToPath(new URL("count.mjs", import.meta.url)); }

function probeChecksum(path) {
  return { sha256: createHash("sha256").update(readFileSync(path)).digest("hex") };
}