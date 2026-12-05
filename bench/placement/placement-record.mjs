// The standalone report and the trend read the same placement receipts.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { regularBytes } from "./answers.mjs";
import { sides } from "./schedule.mjs";

export const placementName = (i) => `p${String(i).padStart(3, "0")}`;

export function unexpectedPlacements(dir, count) {
  const want = new Set(Array.from({ length: count }, (_, i) => placementName(i + 1)));
  return (existsSync(dir) ? readdirSync(dir) : []).filter((name) => !want.has(name));
}

export function binaryDigests(dir) {
  const shas = new Map();
  for (const line of regularBytes(join(dir, "sha256.txt")).toString("utf8").trim().split("\n")) {
    const [name, sha] = line.split(" ");
    shas.set(name, sha);
  }
  return shas;
}

export function placementRecord(dir, { comparison: c, i, seq }, resolved, { run, plan, shas, sealed }) {
  const { workload: w, P, Q, balancedPhase } = resolved;
  const [A, B] = sides(c, i, P, Q, balancedPhase);
  const bytes = regularBytes(join(dir, "placement.txt"));
  const got = bytes.toString("utf8").replace(/\n$/, "").split("\n");
  for (const b of [A, B]) if (!shas.has(b)) throw new Error(`${b}: not in sha256.txt`);
  if (sealed) for (const b of [A, B]) if (!/^[0-9a-f]{64}$/.test(shas.get(b) ?? "")) throw new Error(`${b}: no SHA-256 in sha256.txt`);
  const head = [`comparison ${c} placement ${i} workload ${w}`, `A ${A} ${shas.get(A)}`, `B ${B} ${shas.get(B)}`, `run ${run}`, `plan ${plan}`, `seq ${seq}`];
  const off = head.findIndex((line, j) => got[j] !== line);
  if (off >= 0) throw new Error(`placement.txt line ${off + 1} is "${got[off] ?? ""}", not "${head[off]}"`);
  const started = /^started (\S+Z)$/.exec(got[6] ?? ""), ended = /^ended (\S+Z)$/.exec(got[sealed ? 8 : 7] ?? "");
  if (got.length !== (sealed ? 9 : 8) || !started || !ended) throw new Error("placement.txt has no started and ended lines: its pairs were not all in");
  const seal = sealed ? /^answers sha256 ([0-9a-f]{64})$/.exec(got[7] ?? "")?.[1] : null;
  if (sealed && !seal) throw new Error("placement.txt did not record its answer seal");
  return { A, B, bytes, seal, started: started[1], ended: ended[1], seq, c, i };
}

export function placementOrderError(times) {
  times.sort((a, b) => a.seq - b.seq);
  for (let j = 0; j < times.length; j++) {
    const t = times[j], previous = times[j - 1];
    if (t.ended < t.started) return `${t.c} p${t.i}: ended before it started`;
    if (previous && previous.ended > t.started) return `${t.c} p${t.i} (seq ${t.seq}) started before ${previous.c} p${previous.i} (seq ${previous.seq}) ended: the placements did not run one after another`;
  }
  return null;
}
