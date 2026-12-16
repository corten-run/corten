// The standalone report and the trend read the same placement receipts.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import * as strict from "./answers.mjs";
import { regularBytes, sha256 } from "./answers.mjs";
import { sides } from "./schedule.mjs";

export const placementName = (i) => `p${String(i).padStart(3, "0")}`;

export function unexpectedPlacements(dir, count) {
  const want = new Set(Array.from({ length: count }, (_, i) => placementName(i + 1)));
  return (existsSync(dir) ? readdirSync(dir) : []).filter((name) => !want.has(name));
}

export function binaryDigests(dir, { recordText } = strict) {
  const shas = new Map();
  for (const line of recordText(join(dir, "sha256.txt")).trim().split("\n")) {
    if (recordText === strict.recordText && !/^\S+ [0-9a-f]{64} \d+ bytes$/.test(line))
      throw new Error("malformed binary digest in sha256.txt");
    const [name, sha] = line.split(" ");
    if (recordText === strict.recordText && shas.has(name)) throw new Error(`duplicate binary name in sha256.txt: ${name}`);
    shas.set(name, sha);
  }
  return shas;
}

const shaPattern = /^[0-9a-f]{64}$/;
const utcSecond = (text) => /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(text) &&
  Number.isFinite(Date.parse(text)) && new Date(text).toISOString() === text.replace(/Z$/, ".000Z");

export function verificationRecord(dir, binary, workload, wire, shas, run = null, status, { recordText, checkedVerdict } = strict, mask = []) {
  const side = binary.replace(/-p\d+$/, "");
  const a = shas.get(side), b = shas.get(binary);
  if (run && (!shaPattern.test(a ?? "") || !shaPattern.test(b ?? ""))) throw new Error("no SHA-256 in sha256.txt for the verification pair");
  const verification = run ? `${run} ${a} ${binary} ${b}` : null;
  const answers = join(dir, "verify", binary, "answers");
  const log = recordText(join(dir, "verify", `${binary}.log`));
  const verdict = checkedVerdict(answers, log, `turns: ${workload}`, ["same"], wire, { verification, status, mask });
  if (recordText === strict.recordText) {
    const confirmation = log.split("\n").find(line => line.startsWith(`turns: ${workload}: handoff `));
    if (recordText(join(answers, "confirmed.txt")) !== confirmation + "\n")
      throw new Error("confirmed.txt does not match the verified handoff");
  }
  return verdict;
}

export function placementRecord(dir, { comparison: c, i, seq }, resolved, { run, plan, shas, sealed }, { placementLines } = strict) {
  const { workload: w, P, Q, balancedPhase } = resolved;
  const [A, B] = sides(c, i, P, Q, balancedPhase);
  const bytes = regularBytes(join(dir, "placement.txt"));
  const got = placementLines(bytes);
  for (const b of [A, B]) if (!shas.has(b)) throw new Error(`${b}: not in sha256.txt`);
  if (sealed) for (const b of [A, B]) if (!shaPattern.test(shas.get(b) ?? "")) throw new Error(`${b}: no SHA-256 in sha256.txt`);
  const head = [`comparison ${c} placement ${i} workload ${w}`, `A ${A} ${shas.get(A)}`, `B ${B} ${shas.get(B)}`, `run ${run}`, `plan ${plan}`, `seq ${seq}`];
  const off = head.findIndex((line, j) => got[j] !== line);
  if (off >= 0) throw new Error(`placement.txt line ${off + 1} is "${got[off] ?? ""}", not "${head[off]}"`);
  const started = /^started (\S+Z)$/.exec(got[6] ?? ""), ended = /^ended (\S+Z)$/.exec(got[sealed ? 9 : 7] ?? "");
  if (got.length !== (sealed ? 10 : 8) || !started || !ended) throw new Error("placement.txt has no started and ended lines: its pairs were not all in");
  if (sealed && (!utcSecond(started[1]) || !utcSecond(ended[1]))) throw new Error("placement.txt has no valid UTC start and end instants");
  const seal = sealed ? /^answers sha256 ([0-9a-f]{64})$/.exec(got[7] ?? "")?.[1] : null;
  const counts = sealed ? /^counts sha256 ([0-9a-f]{64})$/.exec(got[8] ?? "")?.[1] : null;
  if (sealed && !seal) throw new Error("placement.txt did not record its answer seal");
  if (sealed && !counts) throw new Error("placement.txt did not record its counts seal");
  const placement = sealed ? sha256(head.join("\n") + "\n") : null;
  return { A, B, binaries: [shas.get(A), shas.get(B)], bytes, seal, placement, counts, started: started[1], ended: ended[1], seq, c, i };
}

// The digest is not an attestation: it binds the closed CSV to its slot and answer handoff.
export function checkedCounts(file, { placement, seal, counts }) {
  const bytes = regularBytes(file);
  if (counts && sha256(`placement-counts/v1\n${placement}\n${seal}\n${sha256(bytes)}\n`) !== counts) throw new Error("the counts file is not the placement's recorded counts");
  return bytes;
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
