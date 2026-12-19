// plan.mjs: reads a placement run's plan file and writes what the other scripts run from.
//   node plan.mjs <plan.json>
//       checks the plan and prints what it declares for each part and workload: K, R, the rank
//       of the bound, the pad lists and their phases, the seed
//   node plan.mjs <plan.json> <pilot|gated> <workload> <work dir> [--sized-from <results dir>]
//       also writes <work dir>/plan/ for build.sh, verify.sh, run.sh and report.mjs
// README.md lists the plan's fields; one it does not list is refused. A new PR workload's K names
// a fixed class, in a new plan ("plan": 2) its shuffled class unless a side has code aligned
// beyond 16 bytes (PLAN_VERSIONS). A legacy or standing workload's K can instead be "pilot",
// the smallest K at which the sizing check passes from that workload's pilot under this same plan
// file and the same files it names by path, whose results --sized-from names
// (docs/design.md#choice-placement-runs, "How many placements"); or a number, with the plan's
// sizedFrom saying which A/A it was sized from. With a number, --sized-from names results of this
// kit that hold that A/A: the check is made at that K itself and its setup compared with this
// plan's (the request, the start command, the load, the mask, the build command and the build's
// environment, the probe and the request script). Without it nothing checks the number, and the
// report says so in every reading.
// The files the plan names by path (the probe and expected answer) and the kit's request script are
// listed with each file's SHA-256 in <work dir>/plan/inputs.sha256; the list's own SHA-256 is
// printed with what the plan declares, kept with the results and checked by build.sh, run.sh and
// report.mjs, since the plan file's SHA-256 covers the paths and not what is at them. A symbolic
// link in the probe's directory is refused, and so is a probe directory that is itself one.
// DRYRUN=1 in the environment marks the work directory a dry run, a test of the scripts that is
// read for nothing, with DRY_K (6) placements, DRY_R (2) pairs and DRY_TURN (1) second turns.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, resolve as path } from "node:path";
import { fileURLToPath } from "node:url";
import { recordJson, regularBytes, v2Run, workerCpus } from "./answers.mjs";
import { problems as maskProblems } from "./mask.mjs";
import { linkSeeds, seedsText, SHUFFLE_GLOB, shuffled } from "./links.mjs";
import { balancedPads, coverage, pads, problems as padProblems } from "./pads.mjs";
import { declarative, headerBytes, maskBytes, requestProblems, requestScript, wireStatusProblem } from "./request.mjs";
import { comparisons, lines, PARTS, schedule } from "./schedule.mjs";
import { MARGIN, PR_MARGIN, marginLabel, ord, upperRank } from "./stats.mjs";

const here = dirname(fileURLToPath(import.meta.url));
/** The counters every turn reads (item 2: user and kernel cycles, user instructions, user L1 instruction-cache misses). */
export const EVENTS = "cycles:u,cycles:k,instructions:u,L1-icache-load-misses:u";
/** The K's pads.mjs builds lists for; fewer than 5 placements have no rank for the bound. */
export const K_MIN = 5, K_MAX = 254;
// docs/design.md#choice-placement-runs. These class names pin K for replay; add a new name to change a size.
// A name ending in "-shuffled" also links each placement in a shuffled order (links.mjs).
export const PR_PLACEMENTS = Object.freeze({ ordinary: 23, delay: 51, pipeline: 33, brotli: 80, "ordinary-shuffled": 53, "pipeline-shuffled": 62, "delay-shuffled": 82 });
const fixedClass = (k) => typeof k === "string" && Object.hasOwn(PR_PLACEMENTS, k);
/**
 * The plan versions this kit reads. A plan 2 reads a class that has a shuffled one with pads alone
 * only where a side has code aligned beyond 16 bytes (build.sh and report.mjs refuse it otherwise,
 * from record-<side>.json); a plan 1, declared before the shuffled classes, keeps the class it
 * declared.
 */
export const PLAN_VERSIONS = Object.freeze([1, 2]);
/**
 * Why a plan 1 is not one this kit takes, or null. One that declares a fixed PR class on a base
 * whose own kit already has plan 2 (its bench/placement/plan.mjs names PLAN_VERSIONS, which
 * plan 2 brought) was written after plan 2 and is a new plan. The base's tree decides, not its
 * history, so a shallow clone with the base fetched and a squash or rebase merge read alike. A
 * base without that file has no kit and the plan stands; a base whose commit, tree or file git
 * cannot read (one not fetched, or a partial clone that cannot fetch the file) is refused, since
 * nothing then says the plan is an old one. A plan 1 of numbers or "pilot" alone, as the
 * standing trend's, is not held to it. `replay` words the refusal for results already run, whose
 * plan cannot change without breaking its recorded digest; `repo` is the checkout git reads.
 */
export function planOneProblem(plan, { replay = false, repo = here } = {}) {
  if (plan.plan !== 1 || !plan.workloads.some((w) => fixedClass(w.K))) return null;
  const git = (...args) => spawnSync("git", ["-C", repo, ...args], { encoding: "utf8", maxBuffer: 1 << 26 });
  const unreadable = () => `"plan": 1 with a fixed PR class, and this checkout cannot read its base (${plan.base}), so nothing shows it was declared before plan 2: ${replay ? "fetch the plan's base commit" : 'fetch the base, or declare "plan": 2'}`;
  if (typeof plan.base !== "string" || !/^[0-9a-f]{40}$/.test(plan.base) || git("cat-file", "-e", `${plan.base}^{commit}`).status !== 0) return unreadable();
  const entry = git("ls-tree", "--full-tree", plan.base, "--", "bench/placement/plan.mjs");
  if (entry.status !== 0) return unreadable();
  const blob = entry.stdout.match(/^\d+ blob ([0-9a-f]{40,64})\t/)?.[1];
  if (!blob) return null;
  const kit = git("cat-file", "blob", blob);
  if (kit.status !== 0) return unreadable();
  return kit.stdout.includes("PLAN_VERSIONS")
    ? `"plan": 1 with a fixed PR class, on a base (${plan.base}) whose kit already has plan 2: ${replay ? "this kit does not read such results" : 'a new plan is "plan": 2'}`
    : null;
}
/** Whether a plan's workload is read with pads alone where a shuffled class exists for it. */
export const padsAloneClass = (plan, k) => plan.plan >= 2 && fixedClass(k) && !shuffled(k) && fixedClass(`${k}-shuffled`);
/** The thresholds a plan can declare for a workload: its margin and a smallest worthwhile reduction. */
export const THRESHOLDS = ["margin", "reduction"];

const int = (x, low) => Number.isInteger(x) && x >= low;
const relative = (p) => typeof p === "string" && p !== "" && !isAbsolute(p) && !p.startsWith("-") && !p.split(/[\\/]/).includes("..") && !/\s/.test(p);
const printable = (s) => typeof s === "string" && /^[\x20-\x7e]*$/.test(s);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** A plan's fields. One that is not among them is refused: a misspelled field is not one left out. */
const FIELDS = {
  plan: ["plan", "name", "base", "head", "probe", "host", "load", "R", "placementSeconds", "pilot", "workloads"],
  probe: ["dir", "tree", "toolchain", "env", "build", "binary", "start"],
  host: ["split", "cpuModel", "cpus"], "host.cpus": ["server", "load", "driver"], load: ["threads", "connections", "seconds"], pilot: ["K", "why"],
  workload: ["name", "declared", "request", "status", "mask", "K", "retry", "sizedFrom", "seed", "reads", "reduction", "recordsSpread", "balancedPhase", "phaseFrom", "start", "secondCpu", "expect"],
  request: ["path", "headers", "method", "body", "chunked", "batch", "next", "script", "countStatus"],
};
const unknown = (o, kind, at) => (o !== null && typeof o === "object" && !Array.isArray(o) ? Object.keys(o).filter((k) => !FIELDS[kind].includes(k)).map((k) => `${at}: "${k}" is not a field of a plan`) : []);

/** Why a plan is not usable, or [] when it is. */
export function problems(plan, { historical = false } = {}) {
  const why = [], bad = (x) => why.push(x);
  if (!PLAN_VERSIONS.includes(plan?.plan)) return ['"plan": 2 is missing: not a plan this kit reads (a plan declared before the shuffled classes is "plan": 1)'];
  why.push(...unknown(plan, "plan", "the plan"), ...unknown(plan.probe, "probe", "probe"), ...unknown(plan.host, "host", "host"), ...unknown(plan.host?.cpus, "host.cpus", "host.cpus"), ...unknown(plan.load, "load", "load"), ...unknown(plan.pilot, "pilot", "pilot"));
  if (!/^[a-z0-9-]+$/.test(plan.name ?? "")) bad("name: lowercase letters, digits and hyphens");
  for (const side of ["base", "head"]) if (!/^[0-9a-f]{40}$/.test(plan[side] ?? "")) bad(`${side}: a full commit id. A plan that does not name the commits it reads, the change's base and head, is not declared (CONTRIBUTING.md, Pull requests, item 2)`);
  const p = plan.probe ?? {};
  if (!relative(p.dir)) bad("probe.dir: a path from the plan file to the probe's crate");
  if (!Array.isArray(p.tree) || !p.tree.length || !p.tree.every(relative)) bad("probe.tree: the paths of the repository the probe builds from");
  if (!/^[0-9a-z.-]+$/.test(p.toolchain ?? "")) bad("probe.toolchain: the Rust toolchain's name");
  if (!printable(p.build) || !p.build) bad("probe.build: the command that builds the probe");
  if (!relative(p.binary) || !/(^|\/)probe$/.test(p.binary)) bad("probe.binary: the built binary under the target directory, named probe");
  if (typeof p.env !== "object" || p.env === null || Object.entries(p.env).some(([k, v]) => !/^[A-Z_][A-Z0-9_]*$/.test(k) || !printable(v) || ["PATH", "CARGO_TARGET_DIR", "LINK_CAPTURE", "RUSTUP_TOOLCHAIN", "PLACEMENT_KIT"].includes(k))) bad("probe.env: the build's environment, names to text, without the variables the kit sets");
  const startOk = (s) => printable(s) && s.includes("$BIN") && s.includes("$PORT");
  if (!startOk(p.start)) bad("probe.start: the command that serves $BIN on $PORT");
  const c = plan.host?.cpus ?? {}, cpus = [c.server, ...(Array.isArray(c.load) ? c.load : [undefined]), c.driver];
  if (!cpus.every((x) => int(x, 0)) || new Set(cpus).size !== cpus.length) bad("host.cpus: server, load (a list) and driver, CPUs of their own");
  if (plan.host?.split !== undefined && plan.host.split !== true) bad("host.split: true for a split plan, or absent");
  const cpuModel = plan.host?.cpuModel;
  if (plan.host?.split === true) {
    if (!printable(cpuModel) || !cpuModel || cpuModel !== cpuModel.trim()) bad("host.cpuModel: a split plan needs one exact CPU model");
  } else if (cpuModel !== null && (!printable(cpuModel) || !cpuModel)) bad("host.cpuModel: the CPU model the run needs, or null");
  const l = plan.load ?? {};
  if (!int(l.threads, 1) || !int(l.connections, 1) || !int(l.seconds, 1)) bad("load: wrk's threads and connections and a turn's seconds");
  if (!int(plan.R, 1)) bad("R: recorded pairs per placement");
  if (!int(plan.placementSeconds, 1)) bad("placementSeconds: the time limit of a placement");
  if (plan.pilot !== undefined) {
    if (!int(plan.pilot?.K, 30) || plan.pilot.K > K_MAX) bad(`pilot.K: from 30 to ${K_MAX}`);
    else if (plan.pilot.K !== 100 && !(printable(plan.pilot.why) && plan.pilot.why.trim())) bad("pilot.why: why a K other than 100 serves");
  }
  const names = new Set();
  if (!Array.isArray(plan.workloads) || !plan.workloads.length) bad("workloads: at least one");
  else for (const w of plan.workloads) {
    const n = /^[a-z]+$/.test(w?.name ?? "") ? w.name : null, at = `workload ${n ?? JSON.stringify(w?.name)}`;
    if (!n || names.has(n)) { bad(`${at}: a name of lowercase letters, used once`); continue; }
    names.add(n);
    why.push(...unknown(w, "workload", at), ...unknown(w.request, "request", `${at}: request`));
    if (!(printable(w.declared) && w.declared.trim())) bad(`${at}: declared, what the plan says of the workload before the run`);
    const r = w.request ?? {};
    // Old plans can contain several workloads; a sibling's opaque script need not prevent
    // replay of a known GET. The report still refuses the selected workload if it used one.
    const { script, ...request } = r;
    why.push(...requestProblems(historical && relative(script) ? request : r).map((x) => `${at}: ${x}`));
    const statusProblem = wireStatusProblem(r, w.status, !historical);
    if (!int(w.status, 100) || w.status > 599) bad(`${at}: status`);
    else if (statusProblem) bad(`${at}: status: ${statusProblem}`);
    const fixed = fixedClass(w.K);
    if (plan.plan === 2 && !fixed) bad(`${at}: K: a plan 2 takes a fixed PR class; a number or "pilot" is a standing or trend plan's, which stays "plan": 1`);
    else if (!fixed && w.K !== "pilot" && !(int(w.K, K_MIN) && w.K <= K_MAX)) bad(`${at}: K, from ${K_MIN} to ${K_MAX} or "pilot", or a fixed PR class (${Object.keys(PR_PLACEMENTS).join(", ")})`);
    if (fixed && (plan.R !== 4 || l.seconds !== 3 || l.threads !== 2 || l.connections !== 64 || plan.pilot !== undefined || w.balancedPhase || w.recordsSpread)) bad(`${at}: a fixed PR class needs R = 4 and 3 s turns of wrk -t2 -c64, with no pilot, balanced blocks or standing spread`);
    if (w.retry !== undefined && (!fixed || w.retry !== true)) bad(`${at}: retry: true or absent, and only with a fixed PR class`);
    if (fixed && plan.host?.split !== true && cpuModel !== null) bad(`${at}: a fixed PR class on one host records the CPU model after assignment; use host.cpuModel: null`);
    if (fixed && (!Array.isArray(w.reads) || !w.reads.includes("margin"))) bad(`${at}: a fixed PR class reads the margin`);
    if (w.K === "pilot" && plan.pilot === undefined) bad(`${at}: K is "pilot" and the plan has no pilot`);
    if (fixed || w.K === "pilot" ? w.sizedFrom !== undefined : !(printable(w.sizedFrom) && w.sizedFrom.trim())) bad(`${at}: sizedFrom, which eligible A/A a K given as a number was sized from (where it is kept, its run and its comparison), and only with such a K`);
    if (!int(w.seed, 0)) bad(`${at}: seed, of the order its placements run in`);
    why.push(...maskProblems(w.mask).map((x) => `${at}: ${x}`));
    if (w.reduction !== null && !(typeof w.reduction === "number" && w.reduction > 0 && w.reduction < 1)) bad(`${at}: reduction, the smallest worthwhile reduction as a fraction, or null`);
    if (!Array.isArray(w.reads) || !w.reads.length || new Set(w.reads).size !== w.reads.length || !w.reads.every((t) => THRESHOLDS.includes(t))) bad(`${at}: reads, the thresholds this run reads across placements: "margin", "reduction" or both`);
    else if (w.reads.includes("reduction") && typeof w.reduction !== "number") bad(`${at}: reads the reduction and declares none`);
    if (typeof w.recordsSpread !== "boolean") bad(`${at}: recordsSpread, whether the plan declares that the run's A/A records a placement spread for the workload: true or false`);
    if (w.balancedPhase !== undefined && w.balancedPhase !== true) bad(`${at}: balancedPhase: true or absent`);
    if (w.balancedPhase && w.recordsSpread) bad(`${at}: balancedPhase cannot record the spread of individual placements`);
    if (w.phaseFrom !== undefined && (w.balancedPhase !== true || typeof w.phaseFrom !== "string" || !/^[0-9a-f]{64}$/.test(w.phaseFrom))) bad(`${at}: phaseFrom must be the ordinary pilot record's SHA-256, and only with balancedPhase`);
    if (w.secondCpu !== undefined) {
      if (!Number.isSafeInteger(w.secondCpu) || w.secondCpu < 0 || cpus.includes(w.secondCpu))
        bad(`${at}: secondCpu must be a CPU distinct from server, load and driver`);
      if (declarative(r) || w.status !== 200) bad(`${at}: two workers need a single ordinary GET with status 200`);
      if (l.threads !== 2 || l.connections !== 64 || c.load?.length !== 2)
        bad(`${at}: two workers need wrk -t2 -c64 on two load CPUs`);
    } else if (!historical && n === "multiworker") bad(`${at}: missing secondCpu`);
    if (w.start !== undefined && !startOk(w.start)) bad(`${at}: start`);
    if (w.expect !== undefined && !relative(w.expect)) bad(`${at}: expect, a path from the plan file`);
  }
  return why;
}

/**
 * What one part of a plan runs for one workload. K is the part's: the pilot's, the workload's
 * number or fixed class, or the K given for a workload whose K is "pilot".
 * A fixed-class retry uses 1.5 times its class K, rounded up. dry: { K, R, seconds } or null.
 * lists: the pad lists for a K, pads.mjs's unless a test gives its own.
 */
export function resolve(plan, part, workload, { K: given, dry = null, lists } = {}) {
  const w = plan.workloads.find((x) => x.name === workload);
  if (!PARTS.includes(part) || !w) throw new Error(`no part ${part} or workload ${workload} in the plan`);
  if (part === "pilot" && plan.pilot === undefined) throw new Error("the plan has no pilot");
  const declared = part === "pilot" ? plan.pilot.K : w.K;
  const fixed = fixedClass(declared);
  const K = dry ? dry.K : fixed ? Math.ceil(PR_PLACEMENTS[declared] * (w.retry ? 1.5 : 1)) : declared === "pilot" ? given : declared;
  if (!int(K, K_MIN) || K > K_MAX) throw new Error(`${workload}: K is ${K}: ${declared === "pilot" ? "a workload sized from its pilot needs that pilot's results (--sized-from)" : `not from ${K_MIN} to ${K_MAX}`}`);
  const { balancedPhase, phaseFrom } = w;
  if (balancedPhase && !dry && !phaseFrom) throw new Error(`${workload}: balancedPhase requires phaseFrom, the ordinary pilot record's SHA-256`);
  const { P, Q } = (lists ?? (balancedPhase ? balancedPads : pads))(K), rule = padProblems(P, Q, balancedPhase), rank = upperRank(K);
  if (rule.length || P.length !== (balancedPhase ? 4 * K : K)) throw new Error(`${workload}: the pad lists for K = ${K} miss the fourth point's rule: ${rule.join("; ") || "wrong number of placements"}`);
  const R = dry ? dry.R : plan.R, seconds = dry ? dry.seconds : plan.load.seconds;
  return {
    ...(w.secondCpu !== undefined && { workerCpus: workerCpus(plan, w) }),
    name: plan.name, part, workload, dry, K, declaredK: declared, sizedFrom: w.sizedFrom ?? null, R, seconds, seed: w.seed, rank, lowerRank: K + 1 - rank, P, Q, coverage: coverage(P, Q),
    ...(balancedPhase ? { balancedPhase, ...(phaseFrom ? { phaseFrom } : {}) } : {}),
    ...(fixed && { fixedK: declared, margin: PR_MARGIN, ...(w.retry && { retry: true }) }),
    ...(fixed && shuffled(declared) && { linkOrder: "shuffled", linkSeeds: linkSeeds(w.seed, P, Q) }),
    ...(padsAloneClass(plan, declared) && { padsAlone: true }),
    sides: part === "pilot" ? ["base"] : ["base", "head"], comparisons: comparisons(part, workload), schedule: schedule(part, workload, K, w.seed, balancedPhase),
    base: plan.base, head: plan.head, reduction: w.reduction, reads: w.reads, recordsSpread: w.recordsSpread, declared: w.declared,
  };
}

/** The thresholds a workload's plan declares, each as read by this run or left as one build read it. */
export function thresholds(r) {
  const out = [`the margin (${marginLabel(r.margin ?? MARGIN)}, no floor): ${r.reads.includes("margin") ? "read by this run" : "not read by this run, so it stays as one build read it"}`];
  if (r.reduction != null) out.push(`a smallest worthwhile reduction of ${(100 * r.reduction).toFixed(2)}%: ${r.reads.includes("reduction") ? "read by this run" : "not read by this run, so it stays as one build read it"}`);
  return out;
}

/** What a part declares, as the lines a pull request's plan lists. */
export function declaration(r) {
  const c = r.coverage, unit = r.balancedPhase ? "block" : "placement";
  return [
    `${r.part} ${r.workload}${r.dry ? " (DRY RUN: a test of the scripts, read for nothing)" : ""}: K = ${r.K} ${r.balancedPhase ? `balanced-phase blocks (${r.P.length} placements per comparison)` : "placements"}${r.dry || r.part === "pilot" ? "" : r.fixedK ? ` (fixed PR class: ${r.fixedK}${r.retry ? ", predeclared retry" : ""})` : r.declaredK === "pilot" ? " (from the pilot, by the sizing rule)" : ` (the plan's number, which it says was sized from: ${r.sizedFrom})`}, R = ${r.R} recorded pairs each${r.balancedPhase ? " placement" : ""} after one that is not, ${r.seconds} s turns; comparisons ${r.comparisons.join(" and ")}`,
    ...(r.workerCpus ? [`two per-core workers pinned together to CPUs ${r.workerCpus.join(",")}`] : []),
    ...(r.part === "pilot" ? [`a pilot: an A/A of the base read only for the spread of its ${unit} medians, to size K; it reads no threshold`] : [`thresholds: ${thresholds(r).join("; ")}`, `the A/A ${r.recordsSpread ? "records a placement spread for the workload, if it is complete and resolves" : "records no placement spread"}`]),
    `the bound is the ${ord(r.rank)} smallest of the ${r.K} ${unit} medians, the lower bound the ${ord(r.lowerRank)}; the order is drawn from seed ${r.seed}`,
    `pads p (${r.balancedPhase ? "the first side of both comparisons" : "base and head in the change, the A/A's first side"}): ${r.P.join(" ")}`,
    `pads q (${r.balancedPhase ? "the second side of both comparisons" : "the A/A's second side"}): ${r.Q.join(" ")}`,
    `${2 * r.P.length} distinct sizes from ${Math.min(...r.P, ...r.Q)} to ${Math.max(...r.P, ...r.Q)} bytes; p by 64-byte-line phase (0, 16, 32, 48): ${c.P.line.join(", ")}, by quarter of a page: ${c.P.pageQuarters.join(", ")}; q: ${c.Q.line.join(", ")} and ${c.Q.pageQuarters.join(", ")}`,
    `the pairs: ${c.linePairCombos} ordered combinations of the line phases of p and q; q - p mod 4096 takes ${c.distinctDiffs} distinct values, ${c.diffQuarters.join(", ")} by quarter of a page (${r.balancedPhase ? "one per quarter per block" : `at least ${Math.floor(r.K / 8)} asked in each`})`,
    ...(r.linkOrder ? [`link order: shuffled; each placement's link is LLD's order for --shuffle-sections=${SHUFFLE_GLOB}=<its pad's link seed> after the pad, base and head sharing a pad's seed; link seeds from seed ${r.seed} and each pad size (links.mjs), listed in plan/link-seeds.txt, SHA-256 ${seedsText(r.linkSeeds).sha256}`] : []),
    ...(r.padsAlone ? [`link order: pads alone, which a plan 2 reads only where a side has an input section of .text aligned beyond 16 bytes; build.sh and report.mjs refuse it where neither side has one, and ${r.fixedK}-shuffled reads such a workload`] : []),
    ...(r.phaseFrom ? [`ordinary pilot record SHA-256: ${r.phaseFrom}`] : []),
  ];
}

/**
 * What a workload's A/A is read on beside the host and the probe's files: what a K given as a
 * number is compared by with the A/A it was sized from. The build command and the build's
 * environment are among it, since they make the binary as the probe's source does.
 */
export const setup = (plan, w) => ({ workerCpus: workerCpus(plan, w), request: w.request, start: w.start ?? plan.probe.start, load: plan.load, mask: w.mask, build: plan.probe.build, env: Object.fromEntries(Object.entries(plan.probe.env).sort()) });

// Every file under a directory, by its path from it. A symbolic link is refused: the list holds
// files by what they hold, and what a link points at lies outside what the plan names by path.
const under = (dir, at = "") => readdirSync(join(dir, at), { withFileTypes: true }).flatMap((e) => {
  if (e.isDirectory()) return under(dir, `${at}${e.name}/`);
  if (!e.isFile()) throw new Error(`probe/${at}${e.name}: ${e.isSymbolicLink() ? "a symbolic link" : "neither a file nor a directory"}, which the list of inputs does not take: it lists the probe's files by what they hold, and what a link points at lies outside what the plan names by path. Put the file itself in the probe's directory`);
  return [`${at}${e.name}`];
});
/**
 * The inputs, as a work directory and a results directory hold them: every file of
 * the probe (probe/...), the request script (plan/request.lua) and the expected answer
 * (plan/expect.txt, or null). text: a line a file, "<sha256>  <path>", sorted by path, as
 * `sha256sum -c` reads it; sha256: the SHA-256 of that text. A symbolic link in the probe, or a
 * probe directory that is itself one, is refused. script may be the generated bytes before save.
 */
export function inputs(probe, script, expect) {
  if (existsSync(probe) && lstatSync(probe).isSymbolicLink()) throw new Error(`${probe}: the probe's directory is itself a symbolic link, which the list of inputs does not take: name the directory that holds the probe's files`);
  const files = [...(existsSync(probe) ? under(probe).map((f) => [`probe/${f}`, join(probe, f)]) : []), ["plan/request.lua", script], ...(expect ? [["plan/expect.txt", expect]] : [])].sort((a, b) => (a[0] < b[0] ? -1 : 1));
  const odd = files.find(([name]) => !/^[\x21-\x5b\x5d-\x7e]+$/.test(name));
  if (odd) throw new Error(`${odd[0]}: a file's name the list of inputs cannot hold (white space, a backslash or a character outside ASCII)`);
  const text = files.map(([name, at]) => `${createHash("sha256").update(Buffer.isBuffer(at) ? at : regularBytes(at)).digest("hex")}  ${name}\n`).join("");
  return { sha256: createHash("sha256").update(text).digest("hex"), files: files.length, text };
}
/** The line that declares them. */
export const inputsLine = (i) => `inputs: sha256 ${i.sha256} over the ${i.files} files the plan names by path (the probe's, the request script${/  plan\/expect\.txt\n/.test(i.text) ? ", the expected answer" : ""}), each listed with its own`;

/**
 * The line turns.sh ends a non-empty answers/diff.txt with, after the headers' diff: for two
 * bodies that differ their lengths and SHA-256s, and for one body its length and SHA-256.
 */
export const BODIES = /^bodies (differ: \d+ and \d+ bytes, sha256 [0-9a-f]{64} and [0-9a-f]{64}|same: \d+ bytes, sha256 [0-9a-f]{64})$/;
/**
 * Why an expected difference's text is not one turns.sh can write, or null. It is the headers'
 * diff, if any, and then exactly one bodies line as BODIES gives it, ended by a newline: a
 * difference without one (in the headers alone, written before the kit bound the shared body)
 * would hold a placement to no body, and one of another form, such as the lengths alone or a
 * digest cut short, can never be matched, so the placement would fail after its build. A
 * "bodies same" line follows the headers' diff alone: turns.sh writes nothing when neither the
 * headers nor the bodies differ, so one standing by itself can never be matched either.
 */
export function expectProblem(text) {
  const lines = text.split("\n"), last = lines.at(-2) ?? "";
  if (text.endsWith("\n") && BODIES.test(last) && lines.filter((l) => l.startsWith("bodies ")).length === 1) {
    if (last.startsWith("bodies same: ") && !lines.slice(0, -2).some((l) => l !== "")) return `is a "bodies same" line alone, which turns.sh writes only after the headers' diff (when neither the headers nor the bodies differ, it writes nothing, and no expected difference is needed): record the difference again with this kit`;
    return null;
  }
  const odd = lines.find((l) => l.startsWith("bodies ") && !BODIES.test(l));
  return `does not end with one bodies line as turns.sh writes it, "bodies differ: <A> and <B> bytes, sha256 <A's> and <B's>" or "bodies same: <N> bytes, sha256 <its>", each SHA-256 in full (${odd !== undefined ? `its line "${odd.slice(0, 120)}" is neither` : text === "" ? "it is empty" : !lines.some((l) => l.startsWith("bodies ")) ? "it has no bodies line" : "its bodies line is not its only one, or not its last line ended by a newline"}): record the difference again with this kit`;
}

export const quote = (s) => `'${String(s).replace(/'/g, "'\\''")}'`;

export function dryRun(env) {
  if (env.DRYRUN !== "1") return null;
  const n = (k, d) => (env[k] === undefined ? d : Number(env[k]));
  const dry = { K: n("DRY_K", 6), R: n("DRY_R", 2), seconds: n("DRY_TURN", 1) };
  if (!int(dry.K, K_MIN) || dry.K > K_MAX || !int(dry.R, 1) || !int(dry.seconds, 1)) throw new Error(`DRY_K (from ${K_MIN}), DRY_R and DRY_TURN must be whole numbers`);
  return dry;
}

async function main(argv) {
  const option = (name) => {
    const at = argv.indexOf(name);
    if (at < 0) return null;
    const [, value] = argv.splice(at, 2);
    if (!value || value.startsWith("--") || argv.includes(name)) throw new Error(`${name} needs one results directory`);
    return value;
  };
  const sizedFrom = option("--sized-from"), phaseFrom = option("--phase-from"), retryFrom = option("--retry-from");
  const [file, part, workload, work] = argv;
  if (!file || (argv.length !== 4 && (argv.length !== 1 || sizedFrom || phaseFrom || retryFrom))) throw new Error("usage: node plan.mjs <plan.json> [<pilot|gated> <workload> <work dir> [--sized-from <results dir>] [--phase-from <ordinary pilot results dir>] [--retry-from <first run results dir>]]");
  const bytes = readFileSync(file), plan = recordJson(file, bytes), why = problems(plan);
  if (!why.length) why.push(...[planOneProblem(plan)].filter(Boolean));
  if (why.length) throw new Error(`${file} is not a usable plan:\n  ${why.join("\n  ")}`);
  const sha = createHash("sha256").update(bytes).digest("hex"), dry = dryRun(process.env);
  console.log(`plan ${plan.name}, sha256 ${sha}: base ${plan.base}, head ${plan.head}`);
  const from = (p) => path(dirname(file), p);
  const named = (w) => {
    const at = { probe: from(plan.probe.dir), expect: w.expect ? from(w.expect) : null };
    for (const f of Object.values(at)) if (f && !existsSync(f)) throw new Error(`${f}: named by the plan and not there`);
    const odd = at.expect && expectProblem(readFileSync(at.expect, "utf8"));
    if (odd) throw new Error(`${at.expect}, the workload's expected difference: ${odd}`);
    if (existsSync(join(at.probe, "Cargo.lock"))) throw new Error(`${join(at.probe, "Cargo.lock")}: the probe's directory holds a Cargo.lock, and build.sh puts each side's own there`);
    const script = requestScript(w.request);
    return { ...at, script, list: inputs(at.probe, script, at.expect) };
  };
  if (argv.length === 1) {
    for (const w of plan.workloads) {
      for (const p of plan.pilot === undefined ? ["gated"] : PARTS) {
        if (p === "gated" && w.K === "pilot" && !dry) { console.log(`gated ${w.name}: K from the pilot, the smallest from ${K_MIN} to ${K_MAX}${w.balancedPhase ? " balanced-phase blocks" : ""} at which the sizing check passes; its pad lists are pads.mjs's for that K`); continue; }
        console.log(declaration(resolve(plan, p, w.name, { dry })).join("\n"));
      }
      console.log(`${w.name}: ${inputsLine(named(w).list)}`);
    }
    return;
  }
  const w = plan.workloads.find((x) => x.name === workload);
  if (!w) throw new Error(`the plan has no workload ${workload}`);
  if (/\s/.test(path(work))) throw new Error("the work directory's path has white space in it");
  if (sizedFrom !== null && part !== "gated") throw new Error("--sized-from names what a gated part's K is sized from; a pilot is sized from nothing");
  if (fixedClass(w.K) && sizedFrom !== null) throw new Error("a fixed PR class does not take --sized-from");
  if (w.balancedPhase && !dry && part === "gated" && sizedFrom === null) throw new Error("a balanced-phase gated run needs --sized-from with results of a balanced-phase A/A");
  if (retryFrom && (!w.retry || dry || part !== "gated")) throw new Error("--retry-from is only for a non-dry fixed-class retry");
  if (w.retry && !dry && !retryFrom) throw new Error("a fixed-class retry needs its first run's results (--retry-from)");
  const src = named(w), list = src.list;
  let retryAdmission;
  for (const [flag, source] of [["--retry-from", retryFrom], ["--phase-from", phaseFrom], ["--sized-from", sizedFrom]]) {
    if (source) try { v2Run(source); } catch (e) { throw new Error(`${flag} requires a sealed-v2 run: ${e.message}`); }
  }
  if (retryFrom) {
    const { admitRetry } = await import("./report.mjs");
    retryAdmission = admitRetry(retryFrom, plan, w, list.sha256);
    console.log(`fixed-class retry admission: first run ${retryAdmission.run}, report SHA-256 ${retryAdmission.report}`);
  }
  let admitted;
  if (w.balancedPhase && !dry) {
    if (!w.phaseFrom || !phaseFrom) throw new Error("balancedPhase needs the ordinary pilot record's SHA-256 in phaseFrom and its results directory in --phase-from");
    const { admitPhase } = await import("./report.mjs");
    admitted = admitPhase(phaseFrom, plan, w, list);
    console.log(`balanced-phase admission: ordinary pilot ${admitted.run}, record SHA-256 ${admitted.record}`);
  } else if (phaseFrom) throw new Error("--phase-from is only for a non-dry balanced-phase part");
  let K, sized = null;
  if (sizedFrom !== null && !dry) {
    const { sizing } = await import("./report.mjs");
    sized = sizing(sizedFrom, w.K === "pilot" ? undefined : w.K, { balancedPhase: Boolean(w.balancedPhase) });
    console.log(sized.lines.join("\n"));
    if (sized.refused) throw new Error(`${sizedFrom} is not a run's results this kit reads`);
    if (sized.workload !== workload || sized.R !== plan.R) throw new Error(`${sizedFrom} holds workload ${sized.workload} at R = ${sized.R}, not ${workload} at R = ${plan.R}`);
    if (w.K === "pilot" && sized.plan !== sha) throw new Error(`${sizedFrom} was run under plan ${sized.plan}, not this plan file: the pilot and the gated run are two parts of one plan`);
    if (w.K === "pilot" && sized.inputs.sha256 !== list.sha256) throw new Error(`${sizedFrom} was run on inputs ${sized.inputs.sha256}, and this plan's are now ${list.sha256}: the probe, the request script or the expected answer changed since the pilot, and the two parts are one plan`);
    if (w.K !== "pilot") {
      // An A/A read under another plan sizes this one only on this plan's setup (the expected
      // answer is the change's own, so it is left out of the comparison).
      const less = (text) => text.replace(/^.*  plan\/expect\.txt\n/m, ""), mine = setup(plan, w);
      const other = [...Object.keys(mine).filter((k) => !same(mine[k], sized.setup[k])), ...(less(sized.inputs.text) === less(list.text) ? [] : ["probe or request script"])];
      if (other.length) throw new Error(`${sizedFrom} was read on another setup than this plan's: its ${other.join(", ")} differ${other.length > 1 ? "" : "s"}`);
    }
    if (!sized.ok) throw new Error(w.K === "pilot" ? `${sizedFrom} sizes no K for ${workload}: the workload is not read across placements under this plan` : `${sizedFrom} does not pass K = ${w.K} for ${workload}: the plan takes no K the sizing check does not allow`);
    K = sized.K;
  }
  const r = resolve(plan, part, workload, { K, dry });
  const repo = execFileSync("git", ["-C", here, "rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
  const out = join(path(work), "plan");
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, "plan.json"), bytes);
  writeFileSync(join(out, "schedule.txt"), lines(r.schedule));
  writeFileSync(join(out, "headers.txt"), headerBytes(w.request));
  writeFileSync(join(out, "mask.json"), maskBytes(w.mask));
  writeFileSync(join(out, "request.lua"), src.script);
  if (src.expect) copyFileSync(src.expect, join(out, "expect.txt"));
  if (r.linkOrder) writeFileSync(join(out, "link-seeds.txt"), seedsText(r.linkSeeds).text);
  writeFileSync(join(out, "inputs.sha256"), list.text);
  writeFileSync(join(out, "build-env.sh"), Object.entries(plan.probe.env).map(([k, v]) => `export ${k}=${quote(v)}\n`).join(""));
  writeFileSync(join(out, "resolved.json"), JSON.stringify({ ...r, plan: sha, inputs: list.sha256, sized: sized && { from: sized.run, K: sized.K, models: sized.models, counts: sized.counts, model: sized.model, ...(r.balancedPhase ? { balancedPhase: true } : {}) }, ...setup(plan, w), host: plan.host, status: w.status, placementSeconds: plan.placementSeconds, phaseAdmission: admitted, retryAdmission }, null, 1) + "\n");
  const c = plan.host.cpus, vars = {
    KIT: here, REPO: repo, WORK: path(work), PLAN_SHA: sha, INPUTS_SHA: list.sha256, SIZED_MODEL: sized?.model ?? "", NAME: plan.name, PART: part, W: workload, DRY: dry ? 1 : 0, K: r.K, R: r.R, TURN: r.seconds, SEED: r.seed,
    PADS_P: r.P.join(" "), PADS_Q: r.Q.join(" "), SIDES: r.sides.join(" "), CMPS: r.comparisons.join(" "), BASE: plan.base, HEAD: plan.head,
    TOOLCHAIN: plan.probe.toolchain, BUILD: plan.probe.build, BINARY: plan.probe.binary, TREE: plan.probe.tree.join(" "), PROBE: from(plan.probe.dir),
    START: w.start ?? plan.probe.start, REQ_PATH: w.request.path, STATUS: w.status, EXPECT: w.expect ? join(out, "expect.txt") : "", EVENTS,
    CPU_SERVER: r.workerCpus?.join(",") ?? c.server, CPU_LOAD: c.load.join(","), CPU_DRIVER: c.driver, CPU_MODEL: plan.host.cpuModel ?? "", SPLIT_HOSTS: plan.host.split ? 1 : 0,
    WRK_T: plan.load.threads, WRK_C: plan.load.connections, PLACEMENT_SECONDS: plan.placementSeconds,
    // The host's, not the plan's (README.md, What is this host's alone): turns.sh's two servers' ports.
    PORT_A: 18081, PORT_B: 18082,
    ...(r.balancedPhase ? { PADS_HEAD: r.Q.join(" ") } : {}),
    // build.sh links pad n in LLD's shuffled order for its seed: "n:seed ...".
    ...(r.linkOrder ? { LINK_SEEDS: r.linkSeeds.map(([n, s]) => `${n}:${s}`).join(" ") } : {}),
    // build.sh refuses a plan 2's class of pads alone where neither side has code aligned beyond 16 bytes.
    ...(r.padsAlone ? { PADS_ALONE: 1 } : {}),
    ...(admitted ? { PHASE_MODEL: admitted.cpuModel, PHASE_SHA: createHash("sha256").update(readFileSync(join(out, "resolved.json"))).digest("hex") } : {}),
  };
  writeFileSync(join(out, "resolved.sh"), Object.entries(vars).map(([k, v]) => `${k}=${quote(v)}\n`).join(""));
  console.log(declaration(r).join("\n"));
  console.log(inputsLine(list));
  if (part === "gated" && !dry && !sized && !r.fixedK) console.log(`K = ${r.K} is not checked by the kit: no --sized-from names results of this kit to check it from, and the report says so in every reading`);
  console.log(`written: ${out}`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main(process.argv.slice(2)).catch((e) => { console.error(`plan.mjs: ${e.message}`); process.exit(1); });
}
